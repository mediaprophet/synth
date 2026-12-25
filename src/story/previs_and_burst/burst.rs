// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use etalon_render::studio_story::gate_story_v3::evaluate_harding_itur_bt1702_sequence;
use etalon_render::studio_story::studio_previs::{decode_openexr2_header_channels, OPENEXR_MAGIC};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

use crate::providers::external_http::{
    decode_openexr2_scanline_rgba, AdapterCapabilities, Blake3ShotCache, BurstDispatchRequest,
    ConditioningImagePayload, ConditioningInputsAvailability,
    ExternalBurstAdapter as HttpExternalBurstTrait, HttpExternalBurstAdapter,
    HttpExternalBurstConfig, ProviderLicenseRegime,
};
use crate::providers::{
    resolve_burst_adapter, BurstBudgetGovernor, BurstShotSpec, PromotedShotArtifact,
    QuarantineAdmissionGate, SanctuaryScrubberGate,
};
use crate::story::previs_gpu::STORYBOARD_CONTACT_SHEET_FILENAME;
use crate::story::project::load_project_config;

use super::burst_helpers::{
    build_credential_vault_from_args, collect_inbound_exr_frames, is_loopback_endpoint_url,
    parse_disclosure_override,
};
use super::previs::PrevisShotGuideDescriptor;

pub fn dispatch_story_burst(args: &Value) -> Result<Value, String> {
    let dir_str = args
        .get("project_dir")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing `project_dir`".to_string())?;
    let root = Path::new(dir_str);
    let cfg = load_project_config(root)?;

    let pm_raw = fs::read_to_string(root.join("previs/previs_manifest.json"))
        .map_err(|e| format!("read previs_manifest.json failed (run previs first): {e}"))?;
    let pm_val: Value = serde_json::from_str(&pm_raw).map_err(|e| e.to_string())?;
    let shots: Vec<PrevisShotGuideDescriptor> = serde_json::from_value(
        pm_val
            .get("shots")
            .cloned()
            .unwrap_or_else(|| Value::Array(Vec::new())),
    )
    .map_err(|e| e.to_string())?;

    let provider = args
        .get("provider")
        .or_else(|| args.get("target"))
        .and_then(Value::as_str)
        .unwrap_or("colab_wave_v3_profile_a1");
    let dry_run = args
        .get("dry_run")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let max_budget_aud = args
        .get("max_budget_aud")
        .and_then(Value::as_f64)
        .unwrap_or(25.0);
    let max_colab_cu = args
        .get("max_colab_cu")
        .and_then(Value::as_f64)
        .unwrap_or(50.0);

    let adapter = resolve_burst_adapter(provider);
    let burst_specs: Vec<BurstShotSpec> = shots
        .iter()
        .map(|s| BurstShotSpec {
            shot_id: s.shot_id.clone(),
            duration_flicks: s.duration_flicks,
            shot_recipe_blake3: s.shot_recipe_blake3.clone(),
            sanctuary_tainted_local_only: s.sanctuary_tainted_local_only,
            guide_exr_path: Some(PathBuf::from(&s.guide_openexr_path)),
        })
        .collect();

    // 1. Fail-closed Sanctuary gate before cache, quote, or network egress
    SanctuaryScrubberGate::verify_egress_permitted(adapter.as_ref(), &burst_specs)?;

    // 2. BLAKE3 $0.00 shot cache lookup & verification
    let renders_dir = root.join("renders");
    let quarantine_dir = root.join("bursts/quarantine");
    let shot_cache = Blake3ShotCache::new(&renders_dir);
    let fps = cfg.default_fps as f32;

    let mut promoted: Vec<PromotedShotArtifact> = Vec::new();
    let mut uncached_specs: Vec<BurstShotSpec> = Vec::new();
    let mut cached_shot_hits = 0usize;

    for spec in &burst_specs {
        if let Some(hit) = shot_cache.lookup(spec)? {
            let mut frames_rgba = Vec::with_capacity(hit.frame_paths.len());
            for fp in &hit.frame_paths {
                let bytes = fs::read(fp).map_err(|e| e.to_string())?;
                frames_rgba.push(decode_openexr2_scanline_rgba(&bytes)?.rgba_pixels);
            }
            let report = evaluate_harding_itur_bt1702_sequence(&frames_rgba, fps, 3.0);
            if !report.finite_clean || !report.harding_safe {
                return Err(format!(
                    "QuarantineAdmissionGate rejected cached shot `{}`: flash={:.2} Hz (limit < 3.0 Hz), nan_inf_pixels={}",
                    spec.shot_id, report.max_flash_hz, report.nan_or_inf_pixels
                ));
            }
            cached_shot_hits += 1;
            promoted.push(PromotedShotArtifact {
                shot_id: spec.shot_id.clone(),
                promoted_exr_paths: hit.frame_paths,
                harding_report: report,
            });
        } else {
            uncached_specs.push(spec.clone());
        }
    }

    // 3. BurstBudgetGovernor quote & ceiling enforcement across uncached shots ($0.00 for cache hits)
    let quote = BurstBudgetGovernor::quote_and_enforce(
        adapter.as_ref(),
        &uncached_specs,
        max_budget_aud,
        max_colab_cu,
    )?;

    if dry_run {
        return Ok(json!({
            "status": "dry_run_quote",
            "provider": adapter.provider_id(),
            "shot_count": shots.len(),
            "cached_shot_hits": cached_shot_hits,
            "uncached_shots": uncached_specs.len(),
            "total_duration_seconds": quote.total_duration_seconds,
            "quoted_cost_aud": quote.quoted_cost_aud,
            "quoted_colab_cu": quote.quoted_colab_cu,
            "sanctuary_scrubber_gate": "passed",
        }));
    }

    if let Some(flash_hz) = args
        .get("simulated_inbound_flash_hz")
        .and_then(Value::as_f64)
    {
        if !flash_hz.is_finite() || flash_hz < 0.0 || flash_hz >= 3.0 {
            return Err(format!(
                "QuarantineAdmissionGate rejected inbound burst: measured strobe {flash_hz:.2} Hz exceeds < 3.0 Hz ITU-R BT.1702 Harding limit"
            ));
        }
    }

    let endpoint_url = args
        .get("endpoint_url")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);
    let inbound_exr_dir = args
        .get("inbound_exr_dir")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);
    let require_remote_endpoint = args
        .get("require_remote_endpoint")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let mut network_requests_made = 0usize;
    let mut remote_burst_executed = false;
    let admission_mode: &str;

    if uncached_specs.is_empty() {
        admission_mode = "blake3_shot_cache";
    } else if let Some(url) = endpoint_url {
        if !adapter.is_external_egress() && !is_loopback_endpoint_url(&url) {
            return Err(
                "SanctuaryScrubberGate permission_denied: local_sanctuary_gpu refuses non-loopback endpoint_url"
                    .to_string(),
            );
        }
        let (aud_rate, cu_rate) = adapter.rates_per_second();
        let license_regime = if !adapter.is_external_egress() {
            ProviderLicenseRegime::LocalSanctuaryInalienable
        } else if provider.starts_with("colab") {
            ProviderLicenseRegime::CloudColabWorkspaceIsolated
        } else {
            ProviderLicenseRegime::CommercialBurstZeroRetention
        };
        let env_var_hint = args
            .get("env_var_hint")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned)
            .or_else(|| {
                if provider.starts_with("colab") {
                    Some("SYNTH_COLAB_TOKEN".to_string())
                } else {
                    None
                }
            });
        let require_auth = args
            .get("require_auth")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let timeout_secs = args
            .get("timeout_secs")
            .and_then(Value::as_u64)
            .unwrap_or(60);

        let cred_vault = build_credential_vault_from_args(args)?;
        let http_adapter = HttpExternalBurstAdapter::new(
            HttpExternalBurstConfig {
                provider_id: provider.to_string(),
                endpoint_url: url,
                env_var_hint,
                require_auth,
                capabilities: AdapterCapabilities::full_aov6_provider(
                    provider,
                    adapter.is_external_egress(),
                    aud_rate,
                    cu_rate,
                ),
                license_regime,
                timeout_secs,
            },
            cred_vault,
        )?;
        let disclosure_override = parse_disclosure_override(args)?;
        let any_tainted = burst_specs.iter().any(|s| s.sanctuary_tainted_local_only);
        let contact_sheet_path = root.join("previs").join(STORYBOARD_CONTACT_SHEET_FILENAME);
        let shared_png_cond = if !any_tainted && contact_sheet_path.is_file() {
            fs::read(&contact_sheet_path).ok().map(|bytes| {
                vec![ConditioningImagePayload {
                    role: "storyboard_contact_sheet".to_string(),
                    media_type: "image/png".to_string(),
                    label: STORYBOARD_CONTACT_SHEET_FILENAME.to_string(),
                    bytes,
                }]
            })
        } else {
            None
        };
        let cond_slice: &[ConditioningImagePayload] =
            shared_png_cond.as_deref().unwrap_or(&[]);

        for spec in &uncached_specs {
            let available_conditioning = spec
                .guide_exr_path
                .as_ref()
                .filter(|p| p.is_file())
                .and_then(|p| fs::read(p).ok())
                .and_then(|b| decode_openexr2_header_channels(&b).ok())
                .map(|(_, _, ch)| ConditioningInputsAvailability::from_exr_channels(&ch))
                .unwrap_or_else(ConditioningInputsAvailability::full_previs);

            let prompt = format!(
                "Project `{}` shot `{}` optical conditioning render",
                cfg.slug, spec.shot_id
            );
            let res = http_adapter.dispatch_burst(&BurstDispatchRequest {
                shot: spec,
                prompt: &prompt,
                conditioning_images: cond_slice,
                available_conditioning,
                disclosure_override: disclosure_override.as_ref(),
                renders_dir: &renders_dir,
                quarantine_dir: &quarantine_dir,
                max_budget_aud,
                max_colab_cu,
                fps,
            })?;
            network_requests_made += res.network_requests_made;
            if res.network_requests_made > 0 {
                remote_burst_executed = true;
            }
            promoted.push(res.promoted_artifact);
        }
        admission_mode = "http_external_burst";
    } else if let Some(inbound_dir) = inbound_exr_dir {
        for spec in &uncached_specs {
            let raw_frames = collect_inbound_exr_frames(&inbound_dir, &spec.shot_id)?;
            let art = QuarantineAdmissionGate::admit_inbound_openexr_frames(
                spec,
                &raw_frames,
                &quarantine_dir,
                &renders_dir,
                fps,
            )?;
            shot_cache.record_promoted(spec, &art.promoted_exr_paths)?;
            promoted.push(art);
        }
        admission_mode = "inbound_exr_quarantine";
    } else if require_remote_endpoint {
        return Err(format!(
            "External burst provider `{provider}` requires `endpoint_url` or `inbound_exr_dir`"
        ));
    } else {
        for spec in &uncached_specs {
            let guide_path = spec.guide_exr_path.as_ref().ok_or_else(|| {
                format!(
                    "Shot `{}` missing `guide_openexr_path` for local OpenEXR quarantine admission",
                    spec.shot_id
                )
            })?;
            if !guide_path.is_file() {
                return Err(format!(
                    "Rendered OpenEXR guide `{}` not found for shot `{}` (run previs or supply endpoint_url/inbound_exr_dir)",
                    guide_path.display(),
                    spec.shot_id
                ));
            }
            let guide_bytes = fs::read(guide_path).map_err(|e| e.to_string())?;
            if guide_bytes.len() < 4 || guide_bytes[0..4] != OPENEXR_MAGIC {
                return Err(format!(
                    "Guide `{}` is not a valid OpenEXR 2.0 binary file",
                    guide_path.display()
                ));
            }
            let art = QuarantineAdmissionGate::admit_inbound_openexr_frames(
                spec,
                &[guide_bytes],
                &quarantine_dir,
                &renders_dir,
                fps,
            )?;
            shot_cache.record_promoted(spec, &art.promoted_exr_paths)?;
            promoted.push(art);
        }
        admission_mode = if adapter.is_external_egress() {
            "local_previs_guide_quarantine"
        } else {
            "local_sanctuary_gpu_quarantine"
        };
    }

    Ok(json!({
        "status": "ok",
        "provider": adapter.provider_id(),
        "admission_mode": admission_mode,
        "remote_burst_executed": remote_burst_executed,
        "network_requests_made": network_requests_made,
        "cached_shot_hits": cached_shot_hits,
        "promoted_shots": promoted.len(),
        "promoted_exr_frames": promoted.iter().map(|p| p.promoted_exr_paths.len()).sum::<usize>(),
        "quoted_cost_aud": quote.quoted_cost_aud,
        "quoted_colab_cu": quote.quoted_colab_cu,
        "quarantine_harding_gate": "passed",
    }))
}
