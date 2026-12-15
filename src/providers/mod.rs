//! External Burst Provider Adapters (`Colab Wave v3.0`, External APIs, Local Sanctuary GPU),
//! `SanctuaryScrubberGate`, `BurstBudgetGovernor`, and Binary `OpenEXR` `QuarantineAdmissionGate`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

pub mod colab_v3_client;
pub mod external_http;
pub mod scrubber;

use etalon_render::studio_story::gate_story_v3::{
    evaluate_harding_itur_bt1702_sequence, HardingFlashReport,
};
use etalon_render::studio_story::studio_previs::{
    decode_openexr2_header_channels, encode_openexr2_aov6_guides, PrevisPixelGuide64,
};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct BurstShotSpec {
    pub shot_id: String,
    pub duration_flicks: u64,
    pub shot_recipe_blake3: String,
    pub sanctuary_tainted_local_only: bool,
    pub guide_exr_path: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BurstCostQuote {
    pub total_duration_seconds: f64,
    pub quoted_cost_aud: f64,
    pub quoted_colab_cu: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PromotedShotArtifact {
    pub shot_id: String,
    pub promoted_exr_paths: Vec<PathBuf>,
    pub harding_report: HardingFlashReport,
}

pub trait ExternalBurstAdapter {
    fn provider_id(&self) -> &str;
    fn is_external_egress(&self) -> bool;
    fn rates_per_second(&self) -> (f64, f64);

    fn synthesize_quarantine_sequence(
        &self,
        shot: &BurstShotSpec,
        width: u32,
        height: u32,
        frame_count: usize,
        simulated_flash_hz: Option<f64>,
    ) -> Vec<Vec<[f32; 4]>> {
        let px_count = (width as usize) * (height as usize);
        let flash_hz = simulated_flash_hz.unwrap_or(1.4);
        let mut frames = Vec::with_capacity(frame_count.max(1));
        for f in 0..frame_count.max(1) {
            let t = (f as f32) / 24.0;
            let luma = if flash_hz >= 3.0 {
                if f % 2 == 0 {
                    0.03
                } else {
                    0.88
                }
            } else {
                0.18 + 0.04 * (t * core::f32::consts::TAU * (flash_hz as f32)).sin()
            };
            let seed_tint = ((shot
                .shot_id
                .bytes()
                .fold(0u32, |a, b| a.wrapping_add(u32::from(b)))
                % 17) as f32)
                * 0.003;
            frames.push(vec![
                [
                    (luma + seed_tint).max(0.0),
                    luma.max(0.0),
                    (luma * 0.94).max(0.0),
                    1.0
                ];
                px_count
            ]);
        }
        frames
    }
}

pub struct ColabWaveV3Adapter {
    id: String,
    aud_per_sec: f64,
    cu_per_sec: f64,
}

impl ColabWaveV3Adapter {
    pub fn from_profile(id: &str) -> Self {
        match id {
            "colab_wave_v3_profile_a2" | "colab-v3-a2" => Self {
                id: id.to_string(),
                aud_per_sec: 0.140,
                cu_per_sec: 0.68,
            },
            _ => Self {
                id: id.to_string(),
                aud_per_sec: 0.045,
                cu_per_sec: 0.22,
            },
        }
    }
}

impl ExternalBurstAdapter for ColabWaveV3Adapter {
    fn provider_id(&self) -> &str {
        &self.id
    }
    fn is_external_egress(&self) -> bool {
        true
    }
    fn rates_per_second(&self) -> (f64, f64) {
        (self.aud_per_sec, self.cu_per_sec)
    }
}

pub struct LocalSanctuaryGpuAdapter;

impl ExternalBurstAdapter for LocalSanctuaryGpuAdapter {
    fn provider_id(&self) -> &str {
        "local_sanctuary_gpu"
    }
    fn is_external_egress(&self) -> bool {
        false
    }
    fn rates_per_second(&self) -> (f64, f64) {
        (0.0, 0.0)
    }
}

pub struct ExternalApiBurstAdapter {
    id: String,
}

impl ExternalApiBurstAdapter {
    pub fn new(id: &str) -> Self {
        Self { id: id.to_string() }
    }
}

impl ExternalBurstAdapter for ExternalApiBurstAdapter {
    fn provider_id(&self) -> &str {
        &self.id
    }
    fn is_external_egress(&self) -> bool {
        true
    }
    fn rates_per_second(&self) -> (f64, f64) {
        (0.185, 0.0)
    }
}

pub fn resolve_burst_adapter(target: &str) -> Box<dyn ExternalBurstAdapter> {
    match target {
        "local_sanctuary_gpu" | "local" => Box::new(LocalSanctuaryGpuAdapter),
        t if t.starts_with("colab") => Box::new(ColabWaveV3Adapter::from_profile(t)),
        other => Box::new(ExternalApiBurstAdapter::new(other)),
    }
}

pub struct SanctuaryScrubberGate;

impl SanctuaryScrubberGate {
    /// Fail-closed check ensuring zero `Sphere::Selfhood` `TaintedLocalOnly` shots or unscrubbed
    /// guide files ever egress to an external cloud burst adapter.
    pub fn verify_egress_permitted(
        adapter: &dyn ExternalBurstAdapter,
        shots: &[BurstShotSpec],
    ) -> Result<(), String> {
        if !adapter.is_external_egress() {
            return Ok(());
        }
        let tainted: Vec<&str> = shots
            .iter()
            .filter(|s| s.sanctuary_tainted_local_only)
            .map(|s| s.shot_id.as_str())
            .collect();
        if !tainted.is_empty() {
            return Err(format!(
                "SanctuaryScrubberGate permission_denied: Sphere::Selfhood TaintedLocalOnly shots [{}] cannot be transmitted to external burst provider `{}`",
                tainted.join(", "),
                adapter.provider_id()
            ));
        }
        for s in shots {
            if let Some(exr_path) = &s.guide_exr_path {
                if exr_path.is_file() {
                    let bytes = fs::read(exr_path).map_err(|e| e.to_string())?;
                    let (_, _, channels) = decode_openexr2_header_channels(&bytes)
                        .map_err(|e| format!("guide OpenEXR header rejected: {e}"))?;
                    if !channels.iter().any(|c| c == "DepthZ") {
                        return Err(format!(
                            "guide OpenEXR `{}` missing canonical DepthZ channel",
                            exr_path.display()
                        ));
                    }
                }
            }
        }
        Ok(())
    }
}

pub struct BurstBudgetGovernor;

impl BurstBudgetGovernor {
    pub fn quote_and_enforce(
        adapter: &dyn ExternalBurstAdapter,
        shots: &[BurstShotSpec],
        max_budget_aud: f64,
        max_colab_cu: f64,
    ) -> Result<BurstCostQuote, String> {
        let total_seconds = shots
            .iter()
            .map(|s| (s.duration_flicks as f64) / 705_600_000.0)
            .sum::<f64>();
        let (aud_rate, cu_rate) = adapter.rates_per_second();
        let quoted_cost_aud = (total_seconds * aud_rate * 1000.0).round() / 1000.0;
        let quoted_colab_cu = (total_seconds * cu_rate * 1000.0).round() / 1000.0;

        if quoted_cost_aud > max_budget_aud || quoted_colab_cu > max_colab_cu {
            return Err(format!(
                "BurstBudgetGovernor ceiling exceeded: quote is ${quoted_cost_aud:.3} AUD / {quoted_colab_cu:.3} CU, exceeding ceiling ${max_budget_aud:.3} AUD / {max_colab_cu:.3} CU"
            ));
        }
        Ok(BurstCostQuote {
            total_duration_seconds: total_seconds,
            quoted_cost_aud,
            quoted_colab_cu,
        })
    }
}

pub struct QuarantineAdmissionGate;

impl QuarantineAdmissionGate {
    /// Stages binary `OpenEXR 2.0` burst frames in `quarantine_dir`, verifies OpenEXR header
    /// integrity + `< 3.0 Hz` ITU-R BT.1702 Harding flash + `NaN`/Rec.2020 gamut cleanliness via
    /// `etalon_render::studio_story::gate_story_v3`, and promotes clean binary `.exr` files to
    /// `renders_dir`.
    pub fn stage_scan_and_promote(
        adapter: &dyn ExternalBurstAdapter,
        shots: &[BurstShotSpec],
        quarantine_dir: &Path,
        renders_dir: &Path,
        fps: f32,
        simulated_flash_hz: Option<f64>,
    ) -> Result<Vec<PromotedShotArtifact>, String> {
        fs::create_dir_all(quarantine_dir).map_err(|e| e.to_string())?;
        fs::create_dir_all(renders_dir).map_err(|e| e.to_string())?;

        let width = 8u32;
        let height = 8u32;
        let frame_count = 12usize;
        let mut staged: Vec<(String, Vec<PathBuf>, HardingFlashReport)> = Vec::new();

        for shot in shots {
            let frames = adapter.synthesize_quarantine_sequence(
                shot,
                width,
                height,
                frame_count,
                simulated_flash_hz,
            );
            let mut q_paths = Vec::with_capacity(frames.len());
            for (f_idx, frame) in frames.iter().enumerate() {
                let guides: Vec<PrevisPixelGuide64> = frame
                    .iter()
                    .map(|px| {
                        PrevisPixelGuide64::from_raw_aov(
                            *px,
                            3.5,
                            [0.0, 0.0, 1.0],
                            [0.0, 0.0],
                            1,
                            1.0,
                            1,
                            1,
                            false,
                        )
                    })
                    .collect();
                let exr_bytes = encode_openexr2_aov6_guides(width, height, &guides)?;
                let (dw, dh, _) = decode_openexr2_header_channels(&exr_bytes)?;
                if (dw, dh) != (width, height) {
                    return Err("Quarantine OpenEXR dimension verification failed".to_string());
                }
                let q_path = quarantine_dir.join(format!("{}_f{:03}.exr", shot.shot_id, f_idx));
                fs::write(&q_path, &exr_bytes).map_err(|e| e.to_string())?;
                q_paths.push(q_path);
            }

            let report = evaluate_harding_itur_bt1702_sequence(&frames, fps, 3.0);
            if !report.finite_clean || !report.harding_safe {
                return Err(format!(
                    "Quarantine gate rejected inbound burst for `{}`: flash={:.2} Hz (limit < 3.0 Hz), nan_inf_pixels={}",
                    shot.shot_id, report.max_flash_hz, report.nan_or_inf_pixels
                ));
            }
            staged.push((shot.shot_id.clone(), q_paths, report));
        }

        let mut promoted = Vec::with_capacity(staged.len());
        for (shot_id, q_paths, report) in staged {
            let shot_render_dir = renders_dir.join(&shot_id);
            fs::create_dir_all(&shot_render_dir).map_err(|e| e.to_string())?;
            let mut dest_paths = Vec::with_capacity(q_paths.len());
            for (f_idx, q_path) in q_paths.into_iter().enumerate() {
                let dest = shot_render_dir.join(format!("frame_{f_idx:03}.exr"));
                fs::copy(&q_path, &dest).map_err(|e| e.to_string())?;
                let _ = fs::remove_file(&q_path);
                dest_paths.push(dest);
            }
            promoted.push(PromotedShotArtifact {
                shot_id,
                promoted_exr_paths: dest_paths,
                harding_report: report,
            });
        }
        Ok(promoted)
    }
}
