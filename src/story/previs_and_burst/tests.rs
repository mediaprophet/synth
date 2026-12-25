// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use crate::providers::external_http::decode_openexr2_scanline_rgba;
use crate::story::bible_and_script::sync_fountain_and_vibe_script;
use crate::story::previs_gpu::{inspect_png_chunks, GuidePoseSkl2Document};
use crate::story::project::init_story_project;
use serde_json::{json, Value};
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};
use std::sync::Arc;
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

fn unique_tmp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!(
        "synth_previs_burst_{label}_{}_{nanos}",
        std::process::id()
    ))
}

fn setup_two_scene_project(root: &Path) {
    let dir_str = root.to_string_lossy().to_string();
    init_story_project(&json!({
        "project_dir": dir_str,
        "slug": "previs-burst-real",
        "title": "Previs & Burst Verification",
        "fps": 24,
        "license_spdx": "CC-BY-NC-ND-4.0"
    }))
    .expect("init story project");

    let fountain = "\
EXT. CREEK BANK - DAY

NARRATOR
Riparian eucalypts cool summer stream temperatures.

EXT. CANOPY RIDGE - DUSK

NARRATOR
Volunteers plant native sedges along the gravel bar.
";
    sync_fountain_and_vibe_script(&json!({
        "project_dir": dir_str,
        "fountain_source": fountain
    }))
    .expect("sync script");
}

fn read_http_request(stream: &mut std::net::TcpStream) -> (String, Vec<u8>) {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let mut header_end = None;
    let mut content_length = 0usize;

    loop {
        let n = stream.read(&mut chunk).unwrap_or(0);
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
        if header_end.is_none() {
            if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                let h_end = pos + 4;
                header_end = Some(h_end);
                let headers_str = String::from_utf8_lossy(&buf[..pos]);
                for line in headers_str.lines() {
                    if let Some((k, v)) = line.split_once(':') {
                        if k.trim().eq_ignore_ascii_case("Content-Length") {
                            content_length = v.trim().parse::<usize>().unwrap_or(0);
                        }
                    }
                }
            }
        }
        if let Some(h_end) = header_end {
            if buf.len() >= h_end + content_length {
                break;
            }
        }
    }

    let h_end = header_end.unwrap_or(buf.len());
    let headers = String::from_utf8_lossy(&buf[..h_end]).to_string();
    let body_end = (h_end + content_length).min(buf.len());
    (headers, buf[h_end..body_end].to_vec())
}

#[test]
fn test_compile_local_previs_emits_real_3d_exr_skl2_pose_and_png_contact_sheet() {
    let tmp = unique_tmp_dir("real_previs");
    setup_two_scene_project(&tmp);
    let dir_str = tmp.to_string_lossy().to_string();

    let prev1 = compile_local_previs(&json!({ "project_dir": dir_str }))
        .expect("compile_local_previs succeeds");
    assert_eq!(prev1["rebuilt_dirty_shots"], 2);
    assert_eq!(prev1["cached_unchanged_shots"], 0);
    assert_eq!(prev1["render_width"], 320);
    assert_eq!(prev1["render_height"], 180);

    // 1. Verify binary 3D .10d Z-buffered OpenEXR guide (not a flat 16x9 ramp)
    let exr_bytes = fs::read(tmp.join("previs/guides/shot_001_aov6.exr")).expect("guide exr");
    let decoded = decode_openexr2_scanline_rgba(&exr_bytes).expect("decode guide exr");
    assert_eq!((decoded.width, decoded.height), (320, 180));
    assert!(decoded.channels.iter().any(|c| c == "DepthZ"));
    assert!(decoded.channels.iter().any(|c| c == "NormalOctX"));

    let guide_meta: Value = serde_json::from_slice(
        &fs::read(tmp.join("previs/guides/shot_001_aov6.json")).expect("guide json"),
    )
    .expect("parse guide json");
    assert!(guide_meta["distinct_depth_bins"].as_u64().unwrap() >= 8);
    assert!(guide_meta["distinct_normal_octants"].as_u64().unwrap() >= 4);
    assert!(guide_meta["triangles_clipped_and_drawn"].as_u64().unwrap() > 0);
    assert!(guide_meta["ellipsoids_drawn"].as_u64().unwrap() > 0);

    // 2. Verify 17-joint SKL2 PGA pose JSON
    let skl2_doc: GuidePoseSkl2Document = serde_json::from_slice(
        &fs::read(tmp.join("previs/guides/shot_001_guide_pose_skl2.json")).expect("skl2 json"),
    )
    .expect("parse skl2 json");
    assert_eq!(skl2_doc.joint_count_per_actor, 17);
    assert!(!skl2_doc.frames.is_empty());
    assert_eq!(skl2_doc.frames[0].actors[0].joints.len(), 17);
    assert!(tmp.join("previs/guide_pose_skl2.json").is_file());

    // 3. Verify real multi-panel binary PNG storyboard contact sheet (CRC + DEFLATE + Adler-32)
    let png_bytes =
        fs::read(tmp.join("previs/storyboard_contact_sheet.png")).expect("contact sheet png");
    let (pw, ph, chunks) = inspect_png_chunks(&png_bytes).expect("valid PNG DEFLATE & Adler-32");
    assert!(pw > 400 && ph > 150);
    assert_eq!(chunks, vec![*b"IHDR", *b"IDAT", *b"IEND"]);

    // 4. Verify BLAKE3 dirty-shot cache on repeat previs run
    let prev2 = compile_local_previs(&json!({ "project_dir": dir_str }))
        .expect("repeat compile_local_previs succeeds");
    assert_eq!(prev2["cached_unchanged_shots"], 2);
    assert_eq!(prev2["rebuilt_dirty_shots"], 0);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn test_dispatch_story_burst_loopback_http_and_blake3_zero_dollar_cache_hit() {
    let tmp = unique_tmp_dir("http_burst");
    setup_two_scene_project(&tmp);
    let dir_str = tmp.to_string_lossy().to_string();
    compile_local_previs(&json!({ "project_dir": dir_str })).expect("previs");

    // Serve real 3D OpenEXR guide bytes over loopback HTTP
    let exr1 = fs::read(tmp.join("previs/guides/shot_001_aov6.exr")).unwrap();
    let exr2 = fs::read(tmp.join("previs/guides/shot_002_aov6.exr")).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let hits = Arc::new(AtomicUsize::new(0));
    let hits_bg = hits.clone();

    let handle = thread::spawn(move || {
        for payload in [exr1, exr2] {
            let (mut stream, _) = listener.accept().unwrap();
            hits_bg.fetch_add(1, AtomicOrdering::SeqCst);
            let _ = read_http_request(&mut stream);
            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: image/x-exr\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                payload.len()
            );
            stream.write_all(hdr.as_bytes()).unwrap();
            stream.write_all(&payload).unwrap();
        }
    });

    let consent_path = tmp.join("loopback_disclosure_consent.qecp");
    let signed_override =
        crate::providers::scrubber::tests::make_signed_test_disclosure_override(
            "Custodian-approved loopback render verification",
            "qecp:attestation:loopback-01",
        );
    fs::write(
        &consent_path,
        signed_override.qecp_consent_wire.as_ref().unwrap(),
    )
    .unwrap();

    let burst_res = dispatch_story_burst(&json!({
        "project_dir": dir_str,
        "provider": "colab_wave_v3_profile_a1",
        "endpoint_url": format!("http://127.0.0.1:{port}"),
        "require_auth": false,
        "max_budget_aud": 10.0,
        "disclosure_override": {
            "human_signed_reason": "Custodian-approved loopback render verification",
            "custodian_attestation_id": "qecp:attestation:loopback-01",
            "qecp_consent_file": consent_path.to_string_lossy().to_string()
        }
    }))
    .expect("HTTP external burst succeeds");

    handle.join().unwrap();
    assert_eq!(hits.load(AtomicOrdering::SeqCst), 2);
    assert_eq!(burst_res["admission_mode"], "http_external_burst");
    assert_eq!(burst_res["remote_burst_executed"], true);
    assert_eq!(burst_res["network_requests_made"], 2);
    assert_eq!(burst_res["promoted_shots"], 2);

    // Second call hits Blake3ShotCache at $0.00 with zero network requests
    let cached_res = dispatch_story_burst(&json!({
        "project_dir": dir_str,
        "provider": "colab_wave_v3_profile_a1",
        "endpoint_url": format!("http://127.0.0.1:{port}"),
        "require_auth": false,
        "max_budget_aud": 0.0
    }))
    .expect("Blake3ShotCache hit succeeds at $0.00");
    assert_eq!(cached_res["admission_mode"], "blake3_shot_cache");
    assert_eq!(cached_res["cached_shot_hits"], 2);
    assert_eq!(cached_res["network_requests_made"], 0);
    assert_eq!(cached_res["quoted_cost_aud"], 0.0);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn test_dispatch_story_burst_inbound_exr_dir_rejects_strobe_and_admits_clean() {
    use etalon_render::studio_story::studio_previs::{
        encode_openexr2_aov6_guides, PrevisPixelGuide64,
    };

    let tmp = unique_tmp_dir("inbound_exr");
    setup_two_scene_project(&tmp);
    let dir_str = tmp.to_string_lossy().to_string();
    compile_local_previs(&json!({ "project_dir": dir_str })).expect("previs");

    // 1. Strobe sequence derived from real 3D previs pixels inside inbound_exr_dir must fail closed
    let guide1_bytes = fs::read(tmp.join("previs/guides/shot_001_aov6.exr")).unwrap();
    let guide1 = decode_openexr2_scanline_rgba(&guide1_bytes).unwrap();
    let sw = 32u32;
    let sh = 18u32;
    let step_x = (guide1.width / sw).max(1) as usize;
    let step_y = (guide1.height / sh).max(1) as usize;

    let strobe_dir = tmp.join("inbound_strobe");
    fs::create_dir_all(strobe_dir.join("shot_001")).unwrap();
    fs::create_dir_all(strobe_dir.join("shot_002")).unwrap();
    for f in 0..12 {
        let gain = if f % 2 == 0 { 0.03f32 } else { 4.2f32 };
        let mut px = Vec::with_capacity((sw * sh) as usize);
        for y in 0..(sh as usize) {
            for x in 0..(sw as usize) {
                let src = guide1.rgba_pixels[(y * step_y) * (guide1.width as usize) + (x * step_x)];
                px.push(PrevisPixelGuide64::from_raw_aov(
                    [src[0] * gain, src[1] * gain, src[2] * gain, 1.0],
                    3.0,
                    [0.0, 0.0, 1.0],
                    [0.0, 0.0],
                    1,
                    1.0,
                    1,
                    1,
                    false,
                ));
            }
        }
        let exr = encode_openexr2_aov6_guides(sw, sh, &px).unwrap();
        fs::write(strobe_dir.join(format!("shot_001/frame_{f:03}.exr")), &exr).unwrap();
        fs::write(strobe_dir.join(format!("shot_002/frame_{f:03}.exr")), &exr).unwrap();
    }
    let strobe_err = dispatch_story_burst(&json!({
        "project_dir": dir_str,
        "provider": "local_sanctuary_gpu",
        "inbound_exr_dir": strobe_dir.to_string_lossy()
    }))
    .expect_err("strobe inbound EXRs must fail closed in QuarantineAdmissionGate");
    assert!(strobe_err.contains("QuarantineAdmissionGate"));

    // 2. Clean inbound OpenEXRs from real 3D previs passes QuarantineAdmissionGate cleanly
    let clean_dir = tmp.join("inbound_clean");
    fs::create_dir_all(clean_dir.join("shot_001")).unwrap();
    fs::create_dir_all(clean_dir.join("shot_002")).unwrap();
    fs::copy(
        tmp.join("previs/guides/shot_001_aov6.exr"),
        clean_dir.join("shot_001/frame_000.exr"),
    )
    .unwrap();
    fs::copy(
        tmp.join("previs/guides/shot_002_aov6.exr"),
        clean_dir.join("shot_002/frame_000.exr"),
    )
    .unwrap();

    let ok = dispatch_story_burst(&json!({
        "project_dir": dir_str,
        "provider": "local_sanctuary_gpu",
        "inbound_exr_dir": clean_dir.to_string_lossy()
    }))
    .expect("clean inbound EXRs admitted");
    assert_eq!(ok["admission_mode"], "inbound_exr_quarantine");
    assert_eq!(ok["promoted_shots"], 2);
    assert!(tmp.join("renders/shot_001/frame_000.exr").is_file());
    assert!(tmp.join("renders/shot_002/frame_000.exr").is_file());

    let _ = fs::remove_dir_all(&tmp);
}
