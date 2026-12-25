// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::orchestrator_helpers::resolve_monotonic_qc_gates;
use super::tests_exr_10d::{
    make_textured_aov6_exr, setup_project_base, unique_tmp_dir, write_previs_manifest,
};
use super::*;
use crate::story::audio_pipeline::{
    measure_bs1770_4_lufs_and_true_peak, read_wav_48khz_f32, write_wav_pcm24, AudioBufferF32,
};
use crate::story::breakdown_cube::AssetCategory;
use crate::story::epub_and_pdfx4::{verify_c2pa_21_jumbf_store, C2PA_JUMBF_UUID};
use crate::story::previs_gpu::build_holographic_v2_proxy_10d;
use crate::story::video_cmaf_muxer::{parse_isobmff_boxes, validate_cmaf_init_and_media_segment};
use serde_json::json;
use std::fs;

#[test]
fn real_wav_mastering_cmaf_abr_pdfx4_artwork_c2pa_jumbf_and_fail_closed_qc_work() {
    let tmp = unique_tmp_dir("full_round9_wiring");
    setup_project_base(&tmp, "round9-wiring");
    write_previs_manifest(&tmp, &["shot_001", "shot_002"]);

    fs::create_dir_all(tmp.join("renders/shot_001")).unwrap();
    fs::create_dir_all(tmp.join("renders/shot_002")).unwrap();
    let exr_s1 = make_textured_aov6_exr(64, 36, [0.18, 0.22, 0.24], 3.0);
    let exr_s2 = make_textured_aov6_exr(64, 36, [0.22, 0.21, 0.20], 4.5);
    fs::write(tmp.join("renders/shot_001/frame_000.exr"), &exr_s1).unwrap();
    fs::write(tmp.join("renders/shot_002/frame_000.exr"), &exr_s2).unwrap();

    fs::create_dir_all(tmp.join("assets/locations")).unwrap();
    let stage = build_holographic_v2_proxy_10d(
        "assets/locations/creek_stage.10d",
        AssetCategory::LocationStage,
        "5555555555555555555555555555555555555555555555555555555555555555",
    )
    .unwrap();
    fs::write(tmp.join("assets/locations/creek_stage.10d"), &stage).unwrap();

    // Real WAV stems in audio/: dialogue + music ducked under dialogue & mastered via BS.1770-4
    fs::create_dir_all(tmp.join("audio")).unwrap();
    let sr = 48_000u32;
    let frames = (sr as usize) * 2;
    let mut dlg_pcm = vec![0.0f32; frames * 2];
    let mut mus_pcm = vec![0.0f32; frames * 2];
    for f in 0..frames {
        let t = (f as f64) / f64::from(sr);
        let m = (core::f64::consts::TAU * 220.0 * t).sin() as f32 * 0.20;
        mus_pcm[f * 2] = m;
        mus_pcm[f * 2 + 1] = m;
        if f > sr as usize / 4 && f < (sr as usize * 3) / 2 {
            let d = (core::f64::consts::TAU * 360.0 * t).sin() as f32 * 0.30;
            dlg_pcm[f * 2] = d;
            dlg_pcm[f * 2 + 1] = d;
        }
    }
    let dlg_wav = write_wav_pcm24(&AudioBufferF32::new(sr, 2, dlg_pcm).unwrap()).unwrap();
    let mus_wav = write_wav_pcm24(&AudioBufferF32::new(sr, 2, mus_pcm).unwrap()).unwrap();
    fs::write(tmp.join("audio/shot_001_dialogue.wav"), &dlg_wav).unwrap();
    fs::write(tmp.join("audio/music_bed.wav"), &mus_wav).unwrap();

    // Fail-closed QC override guard: out-of-spec caller telemetry must NEVER be ignored or bypass
    let err_bad_lufs = assemble_story_master(&json!({
        "project_dir": tmp.to_string_lossy(),
        "integrated_lufs": -14.0
    }))
    .expect_err("out-of-spec caller integrated_lufs must fail closed");
    assert!(err_bad_lufs.contains("EBU R128"));

    let err_bad_dbtp = assemble_story_master(&json!({
        "project_dir": tmp.to_string_lossy(),
        "true_peak_dbtp": -0.2
    }))
    .expect_err("out-of-spec caller true_peak_dbtp must fail closed");
    assert!(err_bad_dbtp.contains("EBU R128"));

    // Unknown embodiment must fail closed instead of emitting stub JSON manifest
    let err_unknown_emb = assemble_story_master(&json!({
        "project_dir": tmp.to_string_lossy(),
        "embodiments": ["nonexistent_stub_embodiment"]
    }))
    .expect_err("unknown embodiment must fail closed");
    assert!(err_unknown_emb.contains("unsupported delivery embodiment"));

    // Full assembly
    let res = assemble_story_master(&json!({ "project_dir": tmp.to_string_lossy() }))
        .expect("full Round 9 assembly succeeds");
    assert_eq!(res["audio_source_mode"], "ingested_wav_stems");
    assert_eq!(res["ingested_wav_stem_count"], 2);
    assert!(res["cmaf_segment_count"].as_u64().unwrap() >= 2);

    // Verify mastered WAV & QAC v1 outputs exist and satisfy BS.1770-4 EBU R128
    let master_wav = fs::read(tmp.join("exports/master_audio.wav")).unwrap();
    let decoded_wav = read_wav_48khz_f32(&master_wav).unwrap();
    let meas = measure_bs1770_4_lufs_and_true_peak(&decoded_wav).unwrap();
    assert!((meas.integrated_lufs - (-23.0)).abs() <= 0.6);
    assert!(meas.true_peak_dbtp <= -1.0);
    let master_qac = fs::read(tmp.join("exports/master_audio.qac")).unwrap();
    assert_eq!(&master_qac[0..8], b"qac\0\0\0\0\0");

    // Verify real multi-variant ISO-BMFF CMAF init + segments + HLS v7 + DASH MPD
    let hdr_init = fs::read(tmp.join("exports/cmaf/av1_hdr10_pq/init.mp4")).unwrap();
    let hdr_seg1 = fs::read(tmp.join("exports/cmaf/av1_hdr10_pq/seg_0001.m4s")).unwrap();
    let sdr_init = fs::read(tmp.join("exports/cmaf/av1_sdr_bt709/init.mp4")).unwrap();
    let sdr_seg1 = fs::read(tmp.join("exports/cmaf/av1_sdr_bt709/seg_0001.m4s")).unwrap();
    let hdr_rep = validate_cmaf_init_and_media_segment(&hdr_init, &hdr_seg1).unwrap();
    let sdr_rep = validate_cmaf_init_and_media_segment(&sdr_init, &sdr_seg1).unwrap();
    assert_eq!(hdr_rep.init.width, 64);
    assert_eq!(hdr_rep.init.height, 36);
    assert!(hdr_rep.init.color.is_hdr10_pq());
    assert_eq!(sdr_rep.init.color.transfer_characteristics, 1);
    assert!(!parse_isobmff_boxes(&hdr_init).unwrap().is_empty());

    let m3u8 = fs::read_to_string(tmp.join("exports/cmaf/master.m3u8")).unwrap();
    assert!(m3u8.contains("VIDEO-RANGE=PQ"));
    assert!(m3u8.contains("VIDEO-RANGE=SDR"));
    assert!(m3u8.contains("variant_av1_hdr10_pq.m3u8"));
    let mpd = fs::read_to_string(tmp.join("exports/cmaf/manifest.mpd")).unwrap();
    assert!(mpd.contains("urn:mpeg:mpegB:cicp:TransferCharacteristics"));
    assert!(mpd.contains("SegmentTimeline"));

    // Verify PDF/X-4 embeds REAL 64x36 master_frames artwork (not empty &[] 128x72 fallback) + FOGRA39 ICC
    let pdf_bytes = fs::read(tmp.join("exports/round9-wiring_graphic_novel_pdfx4.pdf")).unwrap();
    assert!(pdf_bytes.starts_with(b"%PDF-1.6"));
    assert!(pdf_bytes.windows(b"/Width 64 /Height 36".len()).any(|w| w == b"/Width 64 /Height 36"));
    assert!(pdf_bytes.windows(b"/ColorSpace /DeviceCMYK".len()).any(|w| w == b"/ColorSpace /DeviceCMYK"));
    assert!(pdf_bytes.windows(b"/OutputConditionIdentifier (FOGRA39)".len()).any(|w| w == b"/OutputConditionIdentifier (FOGRA39)"));
    assert!(pdf_bytes.windows(4).any(|w| w == b"acsp"));

    // Verify binary C2PA 2.1 JUMBF store exists and passes QECP-87 cryptographic verification
    let jumbf_bytes = fs::read(tmp.join("exports/c2pa_provenance.jumbf")).unwrap();
    let master_exr = fs::read(tmp.join("exports/round9-wiring_master_hdr16f.exr")).unwrap();
    let verified = verify_c2pa_21_jumbf_store(&jumbf_bytes, Some(&master_exr), None)
        .expect("verify binary c2pa_provenance.jumbf against master EXR");
    assert_eq!(verified.c2pa_uuid, C2PA_JUMBF_UUID);

    let mut tampered_exr = master_exr.clone();
    tampered_exr[8] ^= 0xFF;
    assert!(verify_c2pa_21_jumbf_store(&jumbf_bytes, Some(&tampered_exr), None).is_err());

    // Verify monotonic QC gate resolver prevents caller overrides from weakening failing measurements
    let (f_no_weaken, l_no_weaken, d_no_weaken) = resolve_monotonic_qc_gates(
        4.5,
        Some(0.5),
        -16.5,
        Some(-23.0),
        -0.3,
        Some(-2.5),
    );
    assert_eq!(f_no_weaken, 4.5);
    assert_eq!(l_no_weaken, -16.5);
    assert_eq!(d_no_weaken, -0.3);

    let _ = fs::remove_dir_all(&tmp);
}
