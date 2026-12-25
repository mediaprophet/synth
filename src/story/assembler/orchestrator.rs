// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use etalon_render::studio_story::gate_story_v3::{
    embed_haar_dwt_anchor92_watermark, extract_haar_dwt_anchor92_watermark, verify_gate_story_v3,
    BroadcastQcConfig,
};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

use super::cmaf_av1::build_real_cmaf_abr_ladder;
use super::exr_io::{load_real_exr_shots, pixels_to_exr_bytes, sanitize_iri_slug};
use super::hmc_and_audio::{
    assemble_and_master_story_audio, ensure_companion_q42_volumes, pack_composed_story_hmc,
};
use super::oklab_reframe::reframe_vertical_9x16;
use super::orchestrator_helpers::{
    build_pdfx4_panel_artwork_from_master, harmonize_shot_sequence, resolve_monotonic_qc_gates,
    sign_and_emit_c2pa_receipt,
};
use super::stage_10d_loader::load_and_validate_10d_stages;
use crate::story::audio_pipeline::CANONICAL_SAMPLE_RATE_HZ;
use crate::story::bible_and_script::ParsedSceneAst;
use crate::story::epub_and_pdfx4::{
    build_epub3_with_smil_media_overlays, build_multipage_pdfx4_bytes,
};
use crate::story::previs_and_burst::PrevisShotGuideDescriptor;
use crate::story::project::load_project_config;
use crate::story::qac_emf_hmc::encode_story_style_emf_v4;

pub const ALL_DELIVERY_EMBODIMENTS: [&str; 6] = [
    "linear_master_av1_hevc_hdr16f",
    "abr_hls_dash_cmaf_ladder",
    "vertical_9_16_salience_reframe",
    "interactive_webgl2_14tu_hmc_companion",
    "epub3_media_overlays_accessible",
    "pdf_x4_cmyk_graphic_novel",
];

pub fn assemble_story_master(args: &Value) -> Result<Value, String> {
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

    let scenes: Vec<ParsedSceneAst> =
        fs::read_to_string(root.join("scripts/breakdown_schedule.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| v.get("scenes").cloned())
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default();

    // 1. Load REAL OpenEXR 2.0 frames from `renders/<shot_id>/*.exr` (or fallback `previs/guides/*_aov6.exr`)
    //    and run STU-21 Reinhard-Oklab cross-shot continuity harmonization + CIEDE2000 verification.
    let exr_seq = load_real_exr_shots(root, &shots)?;
    let master_w = exr_seq.width;
    let master_h = exr_seq.height;
    let ref_depth_z = exr_seq.shot_groups[0][0].depth_z.clone();
    let harmonized = harmonize_shot_sequence(
        &exr_seq,
        args.get("measured_cross_shot_delta_e00").and_then(Value::as_f64),
    )?;
    let mut master_frames = harmonized.master_frames;
    let shot_frame_offsets = harmonized.shot_frame_offsets;
    let shot_de00s = harmonized.shot_de00s;
    let delta_e00 = harmonized.delta_e00;

    // 2. Real BS.1770-4 / EBU R128 audio mastering (ingesting WAV stems if present or flick-exact J/L-cut timeline)
    let (mastered_audio, audio_source_mode, ingested_wav_stem_count) =
        assemble_and_master_story_audio(root, &shots, &scenes)?;
    let master_pcm = &mastered_audio.mastered_audio.samples;
    let master_qac_bytes = &mastered_audio.qac_v1_bytes;

    // 3. Real gate_story_v3 frame-sequence Harding (< 3.0 Hz) + BS.1770 (-23 LUFS) verification
    let qc_receipt = verify_gate_story_v3(
        &master_frames,
        master_pcm,
        2,
        CANONICAL_SAMPLE_RATE_HZ,
        &BroadcastQcConfig {
            fps: cfg.default_fps as f32,
            max_harding_flash_hz: 3.0,
            target_lufs: -23.0,
            lufs_tolerance_lu: 1.0,
            max_true_peak_dbtp: -1.0,
        },
    );
    let (eff_flash_hz, eff_lufs, eff_dbtp) = resolve_monotonic_qc_gates(
        f64::from(qc_receipt.harding.max_flash_hz),
        args.get("measured_max_flash_hz").and_then(Value::as_f64),
        f64::from(qc_receipt.audio.integrated_lufs),
        args.get("integrated_lufs").and_then(Value::as_f64),
        f64::from(qc_receipt.audio.true_peak_dbtp),
        args.get("true_peak_dbtp").and_then(Value::as_f64),
    );

    if !qc_receipt.harding.finite_clean || !eff_flash_hz.is_finite() || eff_flash_hz >= 3.0 {
        return Err(format!(
            "gate_story_v3 Harding flash check failed: {eff_flash_hz:.2} Hz >= 3.0 Hz ITU-R BT.1702 ceiling (STU-27 / OUT-05)"
        ));
    }
    if !eff_lufs.is_finite()
        || !eff_dbtp.is_finite()
        || (eff_lufs - (-23.0)).abs() > 1.0
        || eff_dbtp > -1.0
    {
        return Err(format!(
            "gate_story_v3 EBU R128 audio check failed: integrated_lufs={eff_lufs:.2} LUFS (target -23.0 +/- 1.0), true_peak={eff_dbtp:.2} dBTP (<= -1.0)"
        ));
    }

    // 4. Embed & verify STU-28 2D Haar DWT Anchor92 provenance watermark on master frame 0
    let seed_digest = blake3::hash(cfg.project_did.as_bytes());
    let wm_payload64 = u64::from_le_bytes(seed_digest.as_bytes()[0..8].try_into().unwrap());
    embed_haar_dwt_anchor92_watermark(
        master_w,
        master_h,
        &mut master_frames[0],
        wm_payload64,
        0.004,
    )?;
    let extracted_wm = extract_haar_dwt_anchor92_watermark(master_w, master_h, &master_frames[0])?;
    if extracted_wm != wm_payload64 {
        return Err(
            "STU-28 Haar DWT Anchor92 watermark round-trip verification failed".to_string(),
        );
    }

    let exports_dir = root.join("exports");
    fs::create_dir_all(&exports_dir).map_err(|e| e.to_string())?;
    let master_qac_path = exports_dir.join(format!("{}_master.qac", cfg.slug));
    fs::write(&master_qac_path, master_qac_bytes).map_err(|e| e.to_string())?;
    let master_audio_qac_path = exports_dir.join("master_audio.qac");
    fs::write(&master_audio_qac_path, master_qac_bytes).map_err(|e| e.to_string())?;
    let master_audio_wav_path = exports_dir.join("master_audio.wav");
    fs::write(&master_audio_wav_path, &mastered_audio.wav_pcm24_bytes)
        .map_err(|e| e.to_string())?;

    let requested_embodiments: Vec<String> = args
        .get("embodiments")
        .or_else(|| args.get("outputs"))
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(ToOwned::to_owned)
                .collect()
        })
        .unwrap_or_else(|| {
            ALL_DELIVERY_EMBODIMENTS
                .iter()
                .map(|s| (*s).to_string())
                .collect()
        });
    if requested_embodiments.is_empty() {
        return Err("fail-closed: `embodiments` list must not be empty".to_string());
    }

    let safe_slug = sanitize_iri_slug(&cfg.slug);
    let project_iri = format!("urn:qualia:story:project:{safe_slug}");
    let package_iri = format!("urn:qualia:story:package:{safe_slug}-hmc");
    let mut sealed_files = Vec::new();
    let mut composed_10d_stages = 0usize;
    let mut cmaf_segment_count = 0usize;
    let mut c2pa_bound_asset: Option<(Vec<u8>, String, String)> = None;

    for emb in &requested_embodiments {
        match emb.as_str() {
            "linear_master_av1_hevc_hdr16f" | "video" | "exr" => {
                let exr_bytes = pixels_to_exr_bytes(
                    master_w as u32,
                    master_h as u32,
                    &master_frames[0],
                    ref_depth_z.as_deref(),
                )?;
                let p = exports_dir.join(format!("{}_master_hdr16f.exr", cfg.slug));
                fs::write(&p, &exr_bytes).map_err(|e| e.to_string())?;
                let p_str = p.to_string_lossy().to_string();
                sealed_files.push(p_str.clone());
                c2pa_bound_asset = Some((exr_bytes, "image/x-exr".to_string(), p_str));
            }
            "abr_hls_dash_cmaf_ladder" | "cmaf" | "hls" => {
                let cmaf_dir = exports_dir.join("cmaf");
                fs::create_dir_all(&cmaf_dir).map_err(|e| e.to_string())?;
                let (m3u8_p, init_mp4, seg_count) = build_real_cmaf_abr_ladder(
                    &cmaf_dir,
                    master_w,
                    master_h,
                    cfg.default_fps,
                    &master_frames,
                )?;
                cmaf_segment_count = seg_count;
                let p_str = m3u8_p.to_string_lossy().to_string();
                sealed_files.push(p_str);
                if c2pa_bound_asset.is_none() {
                    c2pa_bound_asset = Some((
                        init_mp4,
                        "video/mp4".to_string(),
                        cmaf_dir.join("init.mp4").to_string_lossy().to_string(),
                    ));
                }
            }
            "vertical_9_16_salience_reframe" | "vertical" => {
                let (vw, vh, v_frame, v_depth) = reframe_vertical_9x16(
                    master_w,
                    master_h,
                    &master_frames[0],
                    ref_depth_z.as_deref(),
                    cfg.default_fps,
                );
                let v_exr = pixels_to_exr_bytes(vw, vh, &v_frame, v_depth.as_deref())?;
                let p = exports_dir.join(format!("{}_vertical_9x16.exr", cfg.slug));
                fs::write(&p, &v_exr).map_err(|e| e.to_string())?;
                let p_str = p.to_string_lossy().to_string();
                sealed_files.push(p_str.clone());
                if c2pa_bound_asset.is_none() {
                    c2pa_bound_asset = Some((v_exr, "image/x-exr".to_string(), p_str));
                }
            }
            "interactive_webgl2_14tu_hmc_companion" | "hmc" => {
                let (dag_q42, bible_q42) = ensure_companion_q42_volumes(root, &project_iri)?;
                let stages_10d =
                    load_and_validate_10d_stages(root, &cfg.project_did, &project_iri, &scenes)?;
                let style_emf = encode_story_style_emf_v4(5778, 78.4, 0.018)?;
                let (hmc_bytes, stage_count) = pack_composed_story_hmc(
                    &package_iri,
                    &project_iri,
                    &stages_10d,
                    &style_emf,
                    master_qac_bytes,
                    &bible_q42,
                    &dag_q42,
                )?;
                composed_10d_stages = stage_count;
                let p = exports_dir.join(format!("{}_plenum.hmc", cfg.slug));
                fs::write(&p, &hmc_bytes).map_err(|e| e.to_string())?;
                let p_str = p.to_string_lossy().to_string();
                sealed_files.push(p_str.clone());
                if c2pa_bound_asset.is_none() {
                    c2pa_bound_asset = Some((
                        hmc_bytes,
                        "application/vnd.qualia.hmc".to_string(),
                        p_str,
                    ));
                }
            }
            "epub3_media_overlays_accessible" | "epub3" | "epub" => {
                let epub_bytes = build_epub3_with_smil_media_overlays(
                    &cfg.slug,
                    &cfg.title,
                    &cfg.attribution,
                    &scenes,
                    master_qac_bytes,
                );
                let p = exports_dir.join(format!("{}_storybook.epub", cfg.slug));
                fs::write(&p, &epub_bytes).map_err(|e| e.to_string())?;
                let p_str = p.to_string_lossy().to_string();
                sealed_files.push(p_str.clone());
                if c2pa_bound_asset.is_none() {
                    c2pa_bound_asset = Some((
                        epub_bytes,
                        "application/epub+zip".to_string(),
                        p_str,
                    ));
                }
            }
            "pdf_x4_cmyk_graphic_novel" | "pdfx4" | "pdf" => {
                let digest_hex = seed_digest.to_hex().to_string();
                let artwork_panels = build_pdfx4_panel_artwork_from_master(
                    &master_frames,
                    &shot_frame_offsets,
                    &shot_de00s,
                    master_w,
                    master_h,
                    &scenes,
                    &shots,
                    &cfg.title,
                );
                let (pdf_bytes, pdf_summary) = build_multipage_pdfx4_bytes(
                    &cfg.title,
                    &cfg.attribution,
                    &scenes,
                    &artwork_panels,
                    &digest_hex,
                )?;
                if pdf_summary.image_xobject_count < artwork_panels.len()
                    || pdf_summary.max_measured_tac_pct > 300.01
                {
                    return Err(format!(
                        "fail-closed PDF/X-4 verification failed: xobjects={}, max_tac={:.2}%",
                        pdf_summary.image_xobject_count, pdf_summary.max_measured_tac_pct
                    ));
                }
                let p = exports_dir.join(format!("{}_graphic_novel_pdfx4.pdf", cfg.slug));
                fs::write(&p, &pdf_bytes).map_err(|e| e.to_string())?;
                let p_str = p.to_string_lossy().to_string();
                sealed_files.push(p_str.clone());
                if c2pa_bound_asset.is_none() {
                    c2pa_bound_asset = Some((
                        pdf_bytes,
                        "application/pdf".to_string(),
                        p_str,
                    ));
                }
            }
            other => {
                return Err(format!(
                    "fail-closed: unsupported delivery embodiment `{other}`; expected one of {:?}",
                    ALL_DELIVERY_EMBODIMENTS
                ));
            }
        }
    }

    // 5. Cryptographically sign C2PA 2.1 + Permissive Commons (PC-PAYDOWN-1.0) receipt & binary JUMBF with CNSA 2.0 QECP-87
    let total_flicks: u64 = shots.iter().map(|s| s.duration_flicks).sum();
    let master_qac_blake3 = blake3::hash(master_qac_bytes).to_hex().to_string();
    let master_wav_blake3 = blake3::hash(&mastered_audio.wav_pcm24_bytes).to_hex().to_string();
    let unsigned_claims = json!({
        "c2pa_version": "2.1",
        "project_did": cfg.project_did,
        "license_spdx": cfg.license_spdx,
        "permissive_commons_regime": "PC-PAYDOWN-1.0",
        "human_rights_grounding": ["UDHR_Art1", "UDHR_Art12", "UDHR_Art27_2", "ICESCR_Art15_1_c"],
        "attribution": cfg.attribution,
        "exr_source_mode": exr_seq.source_mode,
        "ingested_exr_frame_count": exr_seq.total_frames,
        "audio_source_mode": audio_source_mode,
        "ingested_wav_stem_count": ingested_wav_stem_count,
        "master_resolution": [master_w, master_h],
        "composed_10d_stages": composed_10d_stages,
        "cmaf_segment_count": cmaf_segment_count,
        "oklab_continuity_delta_e00": delta_e00,
        "harding_max_flash_hz": eff_flash_hz,
        "ebu_r128_integrated_lufs": eff_lufs,
        "ebu_r128_true_peak_dbtp": eff_dbtp,
        "haar_dwt_anchor92_watermark_u64": format!("{wm_payload64:#018x}"),
        "master_qac_path": master_qac_path.to_string_lossy(),
        "master_audio_qac_path": master_audio_qac_path.to_string_lossy(),
        "master_audio_wav_path": master_audio_wav_path.to_string_lossy(),
        "master_qac_blake3": master_qac_blake3,
        "master_audio_wav_blake3": master_wav_blake3,
        "sealed_embodiments": sealed_files,
    });
    let signed = sign_and_emit_c2pa_receipt(
        &exports_dir,
        &cfg,
        &seed_digest,
        &unsigned_claims,
        c2pa_bound_asset,
        master_qac_bytes,
        &master_qac_path,
    )?;

    Ok(json!({
        "status": "ok",
        "gate_story_v3": "passed",
        "receipt_path": signed.receipt_path.to_string_lossy(),
        "qecp87_bundle_path": signed.qecp_bundle_path.to_string_lossy(),
        "c2pa_jumbf_path": signed.jumbf_path.to_string_lossy(),
        "master_qac_path": master_qac_path.to_string_lossy(),
        "master_audio_qac_path": master_audio_qac_path.to_string_lossy(),
        "master_audio_wav_path": master_audio_wav_path.to_string_lossy(),
        "embodiment_count": requested_embodiments.len(),
        "sealed_embodiments": sealed_files,
        "oklab_continuity_delta_e00": delta_e00,
        "total_duration_flicks": total_flicks,
        "exr_source_mode": exr_seq.source_mode,
        "ingested_exr_frame_count": exr_seq.total_frames,
        "audio_source_mode": audio_source_mode,
        "ingested_wav_stem_count": ingested_wav_stem_count,
        "master_resolution": [master_w, master_h],
        "composed_10d_stages": composed_10d_stages,
        "cmaf_segment_count": cmaf_segment_count,
    }))
}
