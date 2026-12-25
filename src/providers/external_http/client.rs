// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::cache::Blake3ShotCache;
use super::codec::{base64_decode, base64_encode};
use super::endpoints::HttpExternalBurstConfig;
use super::keyring::CredentialVault;
use super::openexr_decode::decode_openexr2_scanline_rgba;
use super::policy::{
    AdapterCapabilities, BurstDispatchRequest, BurstDispatchResult, ConditioningDegradationMatrix,
    ConditioningInputsAvailability, CostQuote, ExternalBurstAdapter, ProviderLicenseRegime,
};
use crate::providers::scrubber::{
    enforce_external_disclosure_gate, scrub_outbound_prompt_and_paths, strip_image_metadata_chunks,
};
use crate::providers::{BurstShotSpec, PromotedShotArtifact, QuarantineAdmissionGate};
use etalon_render::studio_story::gate_story_v3::evaluate_harding_itur_bt1702_sequence;
use etalon_render::studio_story::studio_previs::{
    decode_openexr2_header_channels, OPENEXR_MAGIC,
};
use serde_json::{json, Value};
use std::fmt;
use std::fs;
use std::io::Read;
use std::time::Duration;

const FLICKS_PER_SECOND_F64: f64 = 705_600_000.0;
const MAX_BURST_RESPONSE_BYTES: u64 = 128 * 1024 * 1024;

pub struct HttpExternalBurstAdapter {
    config: HttpExternalBurstConfig,
    endpoint_url: String,
    credential_vault: CredentialVault,
}

impl fmt::Debug for HttpExternalBurstAdapter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpExternalBurstAdapter")
            .field("provider_id", &self.config.provider_id)
            .field("endpoint_url", &self.endpoint_url)
            .field("credential_vault", &self.credential_vault)
            .finish()
    }
}

impl HttpExternalBurstAdapter {
    pub fn new(
        config: HttpExternalBurstConfig,
        credential_vault: CredentialVault,
    ) -> Result<Self, String> {
        let endpoint_url = HttpExternalBurstConfig::validate_endpoint_url(&config.endpoint_url)?;
        Ok(Self {
            config,
            endpoint_url,
            credential_vault,
        })
    }

    fn dispatch_target_url(&self) -> String {
        let after_scheme = self
            .endpoint_url
            .split_once("://")
            .map(|(_, r)| r)
            .unwrap_or("");
        if after_scheme.contains('/') {
            self.endpoint_url.clone()
        } else {
            format!("{}/v1/burst/render", self.endpoint_url)
        }
    }
}

impl ExternalBurstAdapter for HttpExternalBurstAdapter {
    fn capabilities(&self) -> AdapterCapabilities {
        self.config.capabilities.clone()
    }

    fn license_regime(&self) -> ProviderLicenseRegime {
        self.config.license_regime.clone()
    }

    fn estimate_cost(
        &self,
        shot: &BurstShotSpec,
        cache: Option<&Blake3ShotCache>,
        available_inputs: &ConditioningInputsAvailability,
    ) -> Result<CostQuote, String> {
        if shot.sanctuary_tainted_local_only && self.config.capabilities.is_external_egress {
            return Err(format!(
                "SanctuaryScrubberGate permission_denied: Sphere::Selfhood TaintedLocalOnly shot `{}` cannot be quoted for external provider `{}`",
                shot.shot_id, self.config.provider_id
            ));
        }

        if let Some(shot_cache) = cache {
            if let Some(hit) = shot_cache.lookup(shot)? {
                return Ok(CostQuote::CachedBlake3Hit {
                    estimated_aud: 0.0,
                    cache_path: hit.cache_path,
                });
            }
        }

        let total_duration_seconds = (shot.duration_flicks as f64) / FLICKS_PER_SECOND_F64;
        let estimated_aud =
            ((total_duration_seconds * self.config.capabilities.rate_aud_per_second) * 1000.0)
                .round()
                / 1000.0;
        let estimated_colab_cu =
            ((total_duration_seconds * self.config.capabilities.rate_colab_cu_per_second)
                * 1000.0)
                .round()
                / 1000.0;
        let degradation_policy =
            ConditioningDegradationMatrix::evaluate(&self.config.capabilities, available_inputs);

        Ok(CostQuote::MeteredBurstQuote {
            total_duration_seconds,
            estimated_aud,
            estimated_colab_cu,
            degradation_policy,
        })
    }

    fn dispatch_burst(
        &self,
        req: &BurstDispatchRequest<'_>,
    ) -> Result<BurstDispatchResult, String> {
        // 1. Fail-closed Sanctuary & ExplicitExternalDisclosureOverride verification
        let caps = self.capabilities();
        let disclosure_receipt = if caps.is_external_egress {
            let receipt = enforce_external_disclosure_gate(
                req.shot.sanctuary_tainted_local_only,
                req.disclosure_override,
            )?;
            if let Some(guide_path) = &req.shot.guide_exr_path {
                if guide_path.is_file() {
                    let guide_bytes = fs::read(guide_path).map_err(|e| e.to_string())?;
                    let (_, _, channels) = decode_openexr2_header_channels(&guide_bytes)
                        .map_err(|e| format!("Guide OpenEXR header rejected: {e}"))?;
                    if !channels.iter().any(|c| c == "DepthZ") {
                        return Err(format!(
                            "Guide OpenEXR `{}` missing canonical DepthZ channel",
                            guide_path.display()
                        ));
                    }
                    let decoded_guide = decode_openexr2_scanline_rgba(&guide_bytes)?;
                    if decoded_guide.has_sanctuary_bit31_pose {
                        return Err(
                            "SanctuaryScrubberGate permission_denied: OpenEXR guide contains unmasked SANCTUARY_POSE_BIT31 natural-person pixels"
                                .to_string(),
                        );
                    }
                    if decoded_guide.non_finite_aux_samples > 0
                        || decoded_guide
                            .rgba_pixels
                            .iter()
                            .flatten()
                            .any(|v| !v.is_finite())
                    {
                        return Err(
                            "SanctuaryScrubberGate rejected OpenEXR guide with non-finite NaN/Inf pixel samples"
                                .to_string(),
                        );
                    }
                }
            }
            Some(receipt)
        } else {
            None
        };

        // 2. FR-API-03 BLAKE3 Shot Cache check ($0.00 cached hit skips network completely!)
        let shot_cache = Blake3ShotCache::new(req.renders_dir);
        if let Some(hit) = shot_cache.lookup(req.shot)? {
            let mut frames_rgba = Vec::with_capacity(hit.frame_paths.len());
            for fp in &hit.frame_paths {
                let bytes = fs::read(fp).map_err(|e| e.to_string())?;
                let decoded = decode_openexr2_scanline_rgba(&bytes)?;
                if decoded.has_sanctuary_bit31_pose || decoded.non_finite_aux_samples > 0 {
                    return Err(format!(
                        "Cached shot `{}` failed Sanctuary/finite auxiliary verification",
                        req.shot.shot_id
                    ));
                }
                frames_rgba.push(decoded.rgba_pixels);
            }
            let harding_report =
                evaluate_harding_itur_bt1702_sequence(&frames_rgba, req.fps, 3.0);
            if !harding_report.finite_clean || !harding_report.harding_safe {
                return Err(format!(
                    "Cached shot `{}` failed Harding/finite verification",
                    req.shot.shot_id
                ));
            }
            let degradation_policy =
                ConditioningDegradationMatrix::evaluate(&caps, &req.available_conditioning);
            return Ok(BurstDispatchResult {
                shot_id: req.shot.shot_id.clone(),
                provider_id: self.config.provider_id.clone(),
                status_tag: "CACHED_BLAKE3_HIT".to_string(),
                cost_quote: CostQuote::CachedBlake3Hit {
                    estimated_aud: 0.0,
                    cache_path: hit.cache_path,
                },
                promoted_artifact: PromotedShotArtifact {
                    shot_id: req.shot.shot_id.clone(),
                    promoted_exr_paths: hit.frame_paths,
                    harding_report,
                },
                scrub_audit_blake3: None,
                disclosure_audit_blake3: disclosure_receipt.map(|r| r.disclosure_audit_blake3),
                degradation_policy,
                network_requests_made: 0,
            });
        }

        // 3. Enforce budget ceiling BEFORE credential resolution or any network I/O
        let quote = self.estimate_cost(req.shot, None, &req.available_conditioning)?;
        let aud = quote.estimated_aud();
        let cu = quote.estimated_colab_cu();
        if !aud.is_finite()
            || !cu.is_finite()
            || !req.max_budget_aud.is_finite()
            || !req.max_colab_cu.is_finite()
            || aud > req.max_budget_aud
            || cu > req.max_colab_cu
        {
            return Err(format!(
                "BurstBudgetGovernor ceiling exceeded: quote is ${aud:.3} AUD / {cu:.3} CU, exceeding ceiling ${:.3} AUD / {:.3} CU",
                req.max_budget_aud, req.max_colab_cu
            ));
        }

        let degradation_policy = match &quote {
            CostQuote::MeteredBurstQuote {
                degradation_policy, ..
            } => degradation_policy.clone(),
            CostQuote::CachedBlake3Hit { .. } => {
                ConditioningDegradationMatrix::evaluate(&caps, &req.available_conditioning)
            }
        };

        // 4. FR-API-01 Outbound scrubbing of prompt & conditioning image metadata
        let scrubbed_prompt = scrub_outbound_prompt_and_paths(req.prompt);
        let mut scrubbed_images = Vec::with_capacity(req.conditioning_images.len());
        for img in req.conditioning_images {
            let clean_bytes = strip_image_metadata_chunks(&img.bytes)?;
            let clean_label = scrub_outbound_prompt_and_paths(&img.label);
            let b3 = blake3::hash(&clean_bytes).to_hex().to_string();
            scrubbed_images.push(json!({
                "role": img.role,
                "media_type": img.media_type,
                "label": clean_label.scrubbed_text,
                "blake3_hex": b3,
                "data_base64": base64_encode(&clean_bytes),
            }));
        }

        let payload = json!({
            "schema": "synth.external-burst-request/v1",
            "shot_id": req.shot.shot_id,
            "shot_recipe_blake3": req.shot.shot_recipe_blake3,
            "duration_flicks": req.shot.duration_flicks,
            "prompt": scrubbed_prompt.scrubbed_text,
            "scrub_audit_blake3": scrubbed_prompt.audit_blake3_hex,
            "license_regime": self.license_regime().spdx_or_policy_id(),
            "disclosure_audit_blake3": disclosure_receipt
                .as_ref()
                .map(|r| r.disclosure_audit_blake3.as_str()),
            "degradation_policy": degradation_policy,
            "conditioning_images": scrubbed_images,
        });
        let body_str = serde_json::to_string(&payload).map_err(|e| e.to_string())?;

        // 5. FR-API-06 Credential isolation (secret never logged or serialized)
        let resolved_cred = match self
            .credential_vault
            .resolve(&self.config.provider_id, self.config.env_var_hint.as_deref())
        {
            Ok(c) => Some(c),
            Err(e) if self.config.require_auth => return Err(e),
            Err(_) => None,
        };

        // 6. Real PQ-hybrid TLS / Loopback HTTP POST with zero redirects
        let timeout = Duration::from_secs(self.config.timeout_secs.max(1));
        let agent = crate::pq_tls::agent(
            timeout,
            0,
            "Webizen-AI-Synth/0.1 (+https://github.com/mediaprophet/synth)",
        );
        let url = self.dispatch_target_url();
        let mut http_req = agent
            .post(&url)
            .set("Content-Type", "application/json")
            .set("Accept", "image/x-exr, application/json");

        if let Some(cred) = &resolved_cred {
            let secret_str = cred.secret.expose_str()?;
            http_req = http_req.set("Authorization", &format!("Bearer {secret_str}"));
        }

        let resp = http_req.send_string(&body_str).map_err(|err| match err {
            ureq::Error::Status(code, _) => format!(
                "External burst HTTP request rejected with status {code} by provider `{}`",
                self.config.provider_id
            ),
            ureq::Error::Transport(t) => format!(
                "External burst HTTP transport error ({:?}) contacting provider `{}`",
                t.kind(),
                self.config.provider_id
            ),
        })?;
        drop(resolved_cred);

        let content_type = resp
            .header("Content-Type")
            .unwrap_or("application/octet-stream")
            .to_ascii_lowercase();
        let mut resp_bytes = Vec::new();
        resp.into_reader()
            .take(MAX_BURST_RESPONSE_BYTES + 1)
            .read_to_end(&mut resp_bytes)
            .map_err(|e| format!("Failed reading external burst HTTP response: {e}"))?;
        if resp_bytes.len() as u64 > MAX_BURST_RESPONSE_BYTES {
            return Err("External burst HTTP response exceeded 128 MiB budget".to_string());
        }

        let raw_frames = extract_openexr_frames_from_response(&content_type, &resp_bytes)?;

        // 7. QuarantineAdmissionGate scan, OpenEXR decode, Harding BT.1702 & promotion
        let promoted = QuarantineAdmissionGate::admit_inbound_openexr_frames(
            req.shot,
            &raw_frames,
            req.quarantine_dir,
            req.renders_dir,
            req.fps,
        )?;
        shot_cache.record_promoted(req.shot, &promoted.promoted_exr_paths)?;

        Ok(BurstDispatchResult {
            shot_id: req.shot.shot_id.clone(),
            provider_id: self.config.provider_id.clone(),
            status_tag: "PROMOTED_LIVE_BURST".to_string(),
            cost_quote: quote,
            promoted_artifact: promoted,
            scrub_audit_blake3: Some(scrubbed_prompt.audit_blake3_hex),
            disclosure_audit_blake3: disclosure_receipt.map(|r| r.disclosure_audit_blake3),
            degradation_policy,
            network_requests_made: 1,
        })
    }
}

fn extract_openexr_frames_from_response(
    content_type: &str,
    bytes: &[u8],
) -> Result<Vec<Vec<u8>>, String> {
    if bytes.len() >= 4 && bytes[0..4] == OPENEXR_MAGIC {
        return Ok(vec![bytes.to_vec()]);
    }
    if content_type.contains("json") || bytes.first() == Some(&b'{') {
        let v: Value = serde_json::from_slice(bytes)
            .map_err(|e| format!("Invalid JSON external burst response: {e}"))?;
        if let Some(arr) = v.get("frames_exr_base64").and_then(Value::as_array) {
            if arr.is_empty() {
                return Err(
                    "External burst JSON response contained empty frames_exr_base64".to_string(),
                );
            }
            let mut frames = Vec::with_capacity(arr.len());
            for (i, item) in arr.iter().enumerate() {
                let b64 = item
                    .as_str()
                    .ok_or_else(|| format!("frames_exr_base64[{i}] is not a string"))?;
                let decoded = base64_decode(b64)?;
                if decoded.len() < 4 || decoded[0..4] != OPENEXR_MAGIC {
                    return Err(format!(
                        "frames_exr_base64[{i}] is not a valid OpenEXR 2.0 binary payload"
                    ));
                }
                frames.push(decoded);
            }
            return Ok(frames);
        }
        if let Some(single) = v.get("frame_exr_base64").and_then(Value::as_str) {
            let decoded = base64_decode(single)?;
            if decoded.len() < 4 || decoded[0..4] != OPENEXR_MAGIC {
                return Err(
                    "frame_exr_base64 is not a valid OpenEXR 2.0 binary payload".to_string()
                );
            }
            return Ok(vec![decoded]);
        }
        return Err(
            "External burst JSON response missing frames_exr_base64 / frame_exr_base64".to_string(),
        );
    }
    Err("External burst HTTP response failed binary OpenEXR 2.0 validation".to_string())
}
