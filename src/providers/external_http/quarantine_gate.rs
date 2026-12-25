// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::openexr_decode::decode_openexr2_scanline_rgba;
use crate::providers::{BurstShotSpec, PromotedShotArtifact, QuarantineAdmissionGate};
use etalon_render::studio_story::gate_story_v3::evaluate_harding_itur_bt1702_sequence;
use std::fs;
use std::path::Path;

impl QuarantineAdmissionGate {
    /// Stage raw inbound binary `OpenEXR 2.0` frames into `quarantine_dir`, decode and verify
    /// OpenEXR scanline integrity + `< 3.0 Hz` ITU-R BT.1702 Harding flash + `NaN`/Inf cleanliness
    /// across all beauty and auxiliary channels + `SANCTUARY_POSE_BIT31` quarantine denial, and
    /// atomically promote verified frames into `renders_dir/{shot_id}/frame_XXX.exr`.
    pub fn admit_inbound_openexr_frames(
        shot: &BurstShotSpec,
        raw_frames: &[Vec<u8>],
        quarantine_dir: &Path,
        renders_dir: &Path,
        fps: f32,
    ) -> Result<PromotedShotArtifact, String> {
        if raw_frames.is_empty() {
            return Err("QuarantineAdmissionGate rejected empty inbound burst payload".to_string());
        }
        fs::create_dir_all(quarantine_dir).map_err(|e| e.to_string())?;
        fs::create_dir_all(renders_dir).map_err(|e| e.to_string())?;

        let mut q_paths = Vec::with_capacity(raw_frames.len());
        let mut decoded_rgba = Vec::with_capacity(raw_frames.len());
        let mut expected_dims: Option<(u32, u32)> = None;

        for (idx, frame_bytes) in raw_frames.iter().enumerate() {
            let q_path = quarantine_dir.join(format!("{}_f{idx:03}.exr", shot.shot_id));
            fs::write(&q_path, frame_bytes).map_err(|e| e.to_string())?;
            q_paths.push(q_path);

            let decoded = match decode_openexr2_scanline_rgba(frame_bytes) {
                Ok(d) => d,
                Err(e) => {
                    for p in &q_paths {
                        let _ = fs::remove_file(p);
                    }
                    return Err(format!(
                        "QuarantineAdmissionGate rejected malformed OpenEXR frame {idx} for `{}`: {e}",
                        shot.shot_id
                    ));
                }
            };
            if decoded.has_sanctuary_bit31_pose {
                for p in &q_paths {
                    let _ = fs::remove_file(p);
                }
                return Err(format!(
                    "QuarantineAdmissionGate permission_denied: inbound OpenEXR frame {idx} for `{}` contains unmasked SANCTUARY_POSE_BIT31 natural-person pixels",
                    shot.shot_id
                ));
            }
            if decoded.non_finite_aux_samples > 0 {
                for p in &q_paths {
                    let _ = fs::remove_file(p);
                }
                return Err(format!(
                    "QuarantineAdmissionGate rejected inbound OpenEXR frame {idx} for `{}`: non_finite_aux_samples={}",
                    shot.shot_id, decoded.non_finite_aux_samples
                ));
            }
            match expected_dims {
                Some(dims) if dims != (decoded.width, decoded.height) => {
                    for p in &q_paths {
                        let _ = fs::remove_file(p);
                    }
                    return Err(format!(
                        "QuarantineAdmissionGate rejected inconsistent frame dimensions for `{}`",
                        shot.shot_id
                    ));
                }
                None => expected_dims = Some((decoded.width, decoded.height)),
                _ => {}
            }
            decoded_rgba.push(decoded.rgba_pixels);
        }

        let report = evaluate_harding_itur_bt1702_sequence(&decoded_rgba, fps, 3.0);
        if !report.finite_clean || !report.harding_safe {
            for p in &q_paths {
                let _ = fs::remove_file(p);
            }
            return Err(format!(
                "QuarantineAdmissionGate rejected inbound burst for `{}`: flash={:.2} Hz (limit < 3.0 Hz), nan_inf_pixels={}",
                shot.shot_id, report.max_flash_hz, report.nan_or_inf_pixels
            ));
        }

        let shot_render_dir = renders_dir.join(&shot.shot_id);
        fs::create_dir_all(&shot_render_dir).map_err(|e| e.to_string())?;
        let mut promoted_exr_paths = Vec::with_capacity(q_paths.len());
        for (idx, q_path) in q_paths.into_iter().enumerate() {
            let dest = shot_render_dir.join(format!("frame_{idx:03}.exr"));
            let tmp = shot_render_dir.join(format!("frame_{idx:03}.exr.tmp"));
            fs::copy(&q_path, &tmp).map_err(|e| e.to_string())?;
            fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
            let _ = fs::remove_file(&q_path);
            promoted_exr_paths.push(dest);
        }

        Ok(PromotedShotArtifact {
            shot_id: shot.shot_id.clone(),
            promoted_exr_paths,
            harding_report: report,
        })
    }
}
