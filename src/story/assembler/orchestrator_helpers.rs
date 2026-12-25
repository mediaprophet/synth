// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use etalon_render::studio_story::studio_vfx_grade::{
    ciede2000_delta_e_linear_rgb, harmonize_shot_continuity_oklab,
};
use qualia_core_db::crypto::network::qecp::{
    encode_signed_bundle87, sign_qecp87_deterministic, verify_signed_bundle87, QecpProof87,
    QecpSecretKey87, QECP_BUNDLE87_WIRE_LEN,
};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

use super::exr_io::LoadedExrSequence;
use super::oklab_reframe::{
    compute_oklab_shot_stats_over_images, harmonize_frame_with_shot_stats, mean_rgb_frames,
};
use crate::story::bible_and_script::ParsedSceneAst;
use crate::story::epub_and_pdfx4::{
    build_c2pa_21_jumbf_store, verify_c2pa_21_jumbf_store, C2pa21AssertionInput, PdfX4PanelArtwork,
    C2PA_JUMBF_UUID,
};
use crate::story::previs_and_burst::PrevisShotGuideDescriptor;
use crate::story::project::StoryProjectConfig;

const C2PA_QECP_CTX: &[u8] = b"qualia:synth:story:c2pa-permissive-commons:v2.1";

pub(super) struct HarmonizedShotSequence {
    pub master_frames: Vec<Vec<[f32; 4]>>,
    pub shot_frame_offsets: Vec<usize>,
    pub shot_de00s: Vec<f64>,
    pub delta_e00: f64,
}

pub(super) fn harmonize_shot_sequence(
    exr_seq: &LoadedExrSequence,
    caller_delta_e00: Option<f64>,
) -> Result<HarmonizedShotSequence, String> {
    let ref_stats = compute_oklab_shot_stats_over_images(&exr_seq.shot_groups[0]);

    let ref_harmonized_0: Vec<Vec<[f32; 4]>> = if exr_seq.shot_groups[0].len() == 1 {
        vec![harmonize_shot_continuity_oklab(
            &exr_seq.shot_groups[0][0].rgba,
            &ref_stats,
            1.0,
        )]
    } else {
        exr_seq.shot_groups[0]
            .iter()
            .map(|img| img.rgba.clone())
            .collect()
    };
    let ref_mean_rgb = mean_rgb_frames(&ref_harmonized_0);

    let mut master_frames: Vec<Vec<[f32; 4]>> = Vec::with_capacity(exr_seq.total_frames.max(1) * 6);
    let mut shot_frame_offsets: Vec<usize> = Vec::with_capacity(exr_seq.shot_groups.len());
    let mut shot_de00s: Vec<f64> = Vec::with_capacity(exr_seq.shot_groups.len());
    let mut max_measured_de00 = 0.0f64;

    for (s_idx, shot_imgs) in exr_seq.shot_groups.iter().enumerate() {
        let harmonized_group: Vec<Vec<[f32; 4]>> = if s_idx == 0 {
            ref_harmonized_0.clone()
        } else if shot_imgs.len() == 1 {
            vec![harmonize_shot_continuity_oklab(
                &shot_imgs[0].rgba,
                &ref_stats,
                1.0,
            )]
        } else {
            let shot_stats = compute_oklab_shot_stats_over_images(shot_imgs);
            shot_imgs
                .iter()
                .map(|img| harmonize_frame_with_shot_stats(&img.rgba, &shot_stats, &ref_stats, 1.0))
                .collect()
        };

        let de00 = f64::from(ciede2000_delta_e_linear_rgb(
            ref_mean_rgb,
            mean_rgb_frames(&harmonized_group),
        ));
        if !de00.is_finite() {
            return Err("gate_story_v3 continuity check failed: non-finite CIEDE2000".to_string());
        }
        max_measured_de00 = max_measured_de00.max(de00);
        shot_frame_offsets.push(master_frames.len());
        shot_de00s.push(de00);

        if harmonized_group.len() == 1 {
            for _ in 0..6 {
                master_frames.push(harmonized_group[0].clone());
            }
        } else {
            master_frames.extend(harmonized_group);
        }
    }

    let delta_e00 = caller_delta_e00
        .map(|v| v.max(max_measured_de00))
        .unwrap_or(max_measured_de00);
    if !delta_e00.is_finite() || delta_e00 >= 1.2 {
        return Err(format!(
            "gate_story_v3 continuity check failed: cross-shot Oklab DeltaE00 {delta_e00:.2} >= 1.20 ceiling (STU-21)"
        ));
    }

    Ok(HarmonizedShotSequence {
        master_frames,
        shot_frame_offsets,
        shot_de00s,
        delta_e00,
    })
}

pub(super) fn build_pdfx4_panel_artwork_from_master(
    master_frames: &[Vec<[f32; 4]>],
    shot_frame_offsets: &[usize],
    shot_de00s: &[f64],
    width: usize,
    height: usize,
    scenes: &[ParsedSceneAst],
    shots: &[PrevisShotGuideDescriptor],
    title: &str,
) -> Vec<PdfX4PanelArtwork> {
    let mut panels = Vec::with_capacity(shot_frame_offsets.len().max(1));
    for (s_idx, &frame_off) in shot_frame_offsets.iter().enumerate() {
        let frame = &master_frames[frame_off.min(master_frames.len() - 1)];
        let scene_opt = scenes.get(s_idx);
        let shot_opt = shots.get(s_idx);
        let label = scene_opt
            .map(|sc| sc.heading.clone())
            .or_else(|| shot_opt.map(|sh| format!("{} - {}", sh.shot_id, sh.scene_id)))
            .unwrap_or_else(|| format!("{title} - PLATE {:02}", s_idx + 1));
        let de00 = shot_de00s.get(s_idx).copied().unwrap_or(0.0);
        let caption = scene_opt
            .and_then(|sc| {
                sc.dialogue_lines
                    .first()
                    .map(|(spk, line)| format!("{spk}: {line}"))
            })
            .unwrap_or_else(|| format!("Shot {} | Oklab DeltaE00={de00:.2} | Anchor92", s_idx + 1));

        let mut mean = [0.0f64; 3];
        for px in frame {
            mean[0] += f64::from(px[0].max(0.0));
            mean[1] += f64::from(px[1].max(0.0));
            mean[2] += f64::from(px[2].max(0.0));
        }
        let inv = 1.0 / (frame.len().max(1) as f64);
        let mr = (mean[0] * inv * 100.0) as f32;
        let mg = (mean[1] * inv * 100.0) as f32;
        let mb = (mean[2] * inv * 100.0) as f32;
        let luma = 0.2126 * mr + 0.7152 * mg + 0.0722 * mb;

        panels.push(PdfX4PanelArtwork {
            label,
            caption,
            width: width as u32,
            height: height as u32,
            rgba_linear: frame.clone(),
            chart_values: vec![mr.max(0.1), mg.max(0.1), mb.max(0.1), luma.max(0.1)],
        });
    }
    panels
}

pub(super) fn resolve_monotonic_qc_gates(
    measured_flash_hz: f64,
    caller_flash_hz: Option<f64>,
    measured_lufs: f64,
    caller_lufs: Option<f64>,
    measured_dbtp: f64,
    caller_dbtp: Option<f64>,
) -> (f64, f64, f64) {
    let eff_flash_hz = match caller_flash_hz {
        Some(v) if !v.is_finite() => v,
        Some(v) => v.max(measured_flash_hz),
        None => measured_flash_hz,
    };
    let eff_lufs = match caller_lufs {
        Some(v) => {
            if !v.is_finite() || (v - (-23.0)).abs() > (measured_lufs - (-23.0)).abs() {
                v
            } else {
                measured_lufs
            }
        }
        None => measured_lufs,
    };
    let eff_dbtp = match caller_dbtp {
        Some(v) if !v.is_finite() => v,
        Some(v) => measured_dbtp.max(v),
        None => measured_dbtp,
    };
    (eff_flash_hz, eff_lufs, eff_dbtp)
}

pub(super) struct SignedC2paOutputs {
    pub receipt_path: PathBuf,
    pub qecp_bundle_path: PathBuf,
    pub jumbf_path: PathBuf,
}

pub(super) fn sign_and_emit_c2pa_receipt(
    exports_dir: &Path,
    cfg: &StoryProjectConfig,
    seed_digest: &blake3::Hash,
    unsigned_claims: &Value,
    c2pa_bound_asset: Option<(Vec<u8>, String, String)>,
    master_qac_bytes: &[u8],
    master_qac_path: &Path,
) -> Result<SignedC2paOutputs, String> {
    let canonical_msg = serde_json::to_vec(unsigned_claims).map_err(|e| e.to_string())?;
    let claims_digest = blake3::hash(&canonical_msg);
    let (sk, pk) = QecpSecretKey87::derive_from_master_seed(
        seed_digest.as_bytes(),
        b"c2pa-story-receipt-signer",
    );
    let mut proof = QecpProof87::zeroed();
    sign_qecp87_deterministic(&sk, claims_digest.as_bytes(), C2PA_QECP_CTX, &mut proof)
        .map_err(|e| format!("QECP-87 C2PA receipt sign failed: {e:?}"))?;
    let mut bundle_wire = [0u8; QECP_BUNDLE87_WIRE_LEN];
    encode_signed_bundle87(&pk, &proof, &mut bundle_wire);
    let fp = pk.fingerprint32();
    verify_signed_bundle87(
        &bundle_wire,
        claims_digest.as_bytes(),
        C2PA_QECP_CTX,
        Some(&fp),
    )
    .map_err(|e| format!("QECP-87 C2PA receipt self-verify failed: {e:?}"))?;

    let qecp_bundle_path = exports_dir.join("c2pa_permissive_commons_receipt.qecp");
    fs::write(&qecp_bundle_path, &bundle_wire).map_err(|e| e.to_string())?;
    let bundle_blake3 = blake3::hash(&bundle_wire).to_hex().to_string();

    let (bound_bytes, bound_media_type, bound_asset_path) = c2pa_bound_asset.unwrap_or_else(|| {
        (
            master_qac_bytes.to_vec(),
            "application/vnd.qualia.qac".to_string(),
            master_qac_path.to_string_lossy().to_string(),
        )
    });
    let jumbf_spec = C2pa21AssertionInput {
        title: cfg.title.clone(),
        attribution: cfg.attribution.clone(),
        project_did: cfg.project_did.clone(),
        license_spdx: cfg.license_spdx.clone(),
        media_type: bound_media_type,
        generator: "Webizen AI Synth".to_string(),
        assertions_json: json!({
            "bound_asset_path": bound_asset_path,
            "claims": unsigned_claims,
        }),
    };
    let jumbf_bytes = build_c2pa_21_jumbf_store(&jumbf_spec, &bound_bytes, &sk)?;
    let verified_jumbf = verify_c2pa_21_jumbf_store(&jumbf_bytes, Some(&bound_bytes), Some(&pk))?;
    if verified_jumbf.c2pa_uuid != C2PA_JUMBF_UUID {
        return Err("C2PA 2.1 JUMBF self-verify returned unexpected UUID".to_string());
    }
    let jumbf_path = exports_dir.join("c2pa_provenance.jumbf");
    fs::write(&jumbf_path, &jumbf_bytes).map_err(|e| e.to_string())?;
    let jumbf_blake3 = blake3::hash(&jumbf_bytes).to_hex().to_string();

    let c2pa_receipt = json!({
        "schema": "synth.story-c2pa-pc-receipt/v2",
        "claims": unsigned_claims,
        "qecp87_signature": {
            "suite": "CNSA-2.0-Ed25519+ML-DSA-87",
            "claims_blake3": claims_digest.to_hex().to_string(),
            "bundle_path": qecp_bundle_path.to_string_lossy(),
            "bundle_bytes": QECP_BUNDLE87_WIRE_LEN,
            "bundle_blake3": bundle_blake3,
            "verified_dual_signature": true,
        },
        "c2pa_jumbf": {
            "path": jumbf_path.to_string_lossy(),
            "bytes": jumbf_bytes.len(),
            "blake3": jumbf_blake3,
            "bound_asset_path": bound_asset_path,
            "asset_blake3": verified_jumbf.asset_blake3_hex,
        },
        "gate_story_v3_passed": true,
        "wesl_pipeline": ["STU-06", "STU-15", "STU-21", "STU-24", "STU-27", "STU-28", "VEC-07", "VEC-12", "VEC-13", "VEC-22", "VEC-24", "OUT-01", "OUT-04", "OUT-05"],
    });
    let receipt_path = exports_dir.join("c2pa_permissive_commons_receipt.json");
    fs::write(
        &receipt_path,
        serde_json::to_vec_pretty(&c2pa_receipt).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    Ok(SignedC2paOutputs {
        receipt_path,
        qecp_bundle_path,
        jumbf_path,
    })
}
