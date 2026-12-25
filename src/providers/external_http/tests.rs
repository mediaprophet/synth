// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use crate::providers::scrubber::tests::{
    build_test_jpeg_with_metadata, build_test_png_with_metadata,
    make_signed_test_disclosure_override,
};
use crate::providers::scrubber::verify_png_crc_integrity;
use crate::providers::BurstShotSpec;
use etalon_render::studio_story::studio_previs::{
    encode_openexr2_aov6_guides, PrevisPixelGuide64,
};
use serde_json::Value;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) struct TempDirGuard {
    pub(super) path: PathBuf,
}

impl TempDirGuard {
    pub(super) fn new(prefix: &str) -> Self {
        let stamp = format!(
            "{prefix}_{}_{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let path = std::env::temp_dir().join(stamp);
        fs::create_dir_all(&path).unwrap();
        Self { path }
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

pub(super) fn make_clean_openexr_frame(width: u32, height: u32, luma: f32) -> Vec<u8> {
    let mut px = Vec::with_capacity((width * height) as usize);
    for y in 0..height {
        for x in 0..width {
            let u = (x as f32 + 0.5) / (width as f32);
            let v = (y as f32 + 0.5) / (height as f32);
            px.push(PrevisPixelGuide64::from_raw_aov(
                [luma + 0.02 * u, luma + 0.01 * v, luma * 0.95, 1.0],
                3.2 + v,
                [0.0, 0.0, 1.0],
                [0.01, -0.005],
                1,
                0.98,
                101,
                202,
                false,
            ));
        }
    }
    encode_openexr2_aov6_guides(width, height, &px).unwrap()
}

pub(super) fn read_http_request_raw(stream: &mut std::net::TcpStream) -> (String, Vec<u8>) {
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
    let body = buf[h_end..body_end].to_vec();
    (headers, body)
}

#[test]
fn a_loopback_http_burst_strips_pii_paths_and_image_metadata_before_egress() {
    let tmp = TempDirGuard::new("synth_wp_r8_03_scrub");
    let renders_dir = tmp.path.join("renders");
    let quarantine_dir = tmp.path.join("quarantine");

    let (png_raw, expected_idat_zlib) = build_test_png_with_metadata();
    let jpeg_raw = build_test_jpeg_with_metadata();
    let exr_response = make_clean_openexr_frame(16, 9, 0.22);
    let exr_response_clone = exr_response.clone();

    let captured_headers = Arc::new(Mutex::new(String::new()));
    let captured_body = Arc::new(Mutex::new(Vec::<u8>::new()));
    let hit_count = Arc::new(AtomicUsize::new(0));

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let cap_h = captured_headers.clone();
    let cap_b = captured_body.clone();
    let hits = hit_count.clone();

    let handle = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        hits.fetch_add(1, AtomicOrdering::SeqCst);
        let (headers, body) = read_http_request_raw(&mut stream);
        *cap_h.lock().unwrap() = headers;
        *cap_b.lock().unwrap() = body;
        let resp_hdr = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: image/x-exr\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            exr_response_clone.len()
        );
        stream.write_all(resp_hdr.as_bytes()).unwrap();
        stream.write_all(&exr_response_clone).unwrap();
    });

    let vault_path = tmp.path.join("wellfair.wfvault");
    let wf = WellFairVaultHandle::open_with_master_key(&vault_path, "wf-local-01", [0x5Au8; 32])
        .unwrap();
    wf.store_secret("loopback_provider", "wf_secret_bearer_9999")
        .unwrap();
    let cred_vault = CredentialVault::with_keyring(
        Some(wf),
        Box::new(InMemoryKeyringBackend::default()),
        false,
    );

    let adapter = HttpExternalBurstAdapter::new(
        HttpExternalBurstConfig {
            provider_id: "loopback_provider".to_string(),
            endpoint_url: format!("http://127.0.0.1:{port}"),
            env_var_hint: None,
            require_auth: true,
            capabilities: AdapterCapabilities::full_aov6_provider(
                "loopback_provider",
                true,
                0.12,
                0.50,
            ),
            license_regime: ProviderLicenseRegime::CommercialBurstZeroRetention,
            timeout_secs: 5,
        },
        cred_vault,
    )
    .unwrap();

    let shot = BurstShotSpec {
        shot_id: "shot_001".to_string(),
        duration_flicks: 705_600_000, // 1.0 s
        shot_recipe_blake3: "a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2"
            .to_string(),
        sanctuary_tainted_local_only: false,
        guide_exr_path: None,
    };
    let disclosure = make_signed_test_disclosure_override(
        "Custodian-approved external render pass",
        "qecp:attestation:shot_001",
    );

    let res = adapter
        .dispatch_burst(&BurstDispatchRequest {
            shot: &shot,
            prompt: concat!(
                "Render C:\\Users\\Alice\\Private\\scene.vibe and /home/alice/key.pem ",
                "for alice@example.com at 10.42.8.9 using sk-proj-secret1234567890 ",
                "owner did:q42:person:alice-mercer"
            ),
            conditioning_images: &[
                ConditioningImagePayload {
                    role: "depth_preview".to_string(),
                    media_type: "image/png".to_string(),
                    label: "ref C:\\Users\\Alice\\depth.png".to_string(),
                    bytes: png_raw,
                },
                ConditioningImagePayload {
                    role: "style_ref".to_string(),
                    media_type: "image/jpeg".to_string(),
                    label: "style /home/alice/style.jpg".to_string(),
                    bytes: jpeg_raw,
                },
            ],
            available_conditioning: ConditioningInputsAvailability::full_previs(),
            disclosure_override: Some(&disclosure),
            renders_dir: &renders_dir,
            quarantine_dir: &quarantine_dir,
            max_budget_aud: 1.0,
            max_colab_cu: 2.0,
            fps: 24.0,
        })
        .expect("clean burst passes quarantine admission");

    handle.join().unwrap();
    assert_eq!(hit_count.load(AtomicOrdering::SeqCst), 1);
    assert_eq!(res.status_tag, "PROMOTED_LIVE_BURST");
    assert_eq!(res.network_requests_made, 1);
    assert_eq!(res.promoted_artifact.promoted_exr_paths.len(), 1);
    assert!(res.promoted_artifact.promoted_exr_paths[0].is_file());

    // Inspect exact HTTP headers & JSON body received by loopback server
    let req_headers = captured_headers.lock().unwrap().clone();
    assert!(req_headers.contains("Bearer wf_secret_bearer_9999"));
    let req_body: Value =
        serde_json::from_slice(&captured_body.lock().unwrap()).expect("valid JSON request");
    let sent_prompt = req_body["prompt"].as_str().unwrap();
    assert!(!sent_prompt.contains("C:\\Users\\Alice"));
    assert!(!sent_prompt.contains("/home/alice"));
    assert!(!sent_prompt.contains("alice@example.com"));
    assert!(!sent_prompt.contains("10.42.8.9"));
    assert!(!sent_prompt.contains("sk-proj-secret1234567890"));
    assert!(!sent_prompt.contains("did:q42:person:alice-mercer"));
    assert!(!req_body.to_string().contains("wf_secret_bearer_9999"));

    // Verify outbound PNG & JPEG arrived with zero EXIF/tEXt/iTXt/eXIf/COM and valid CRC/pixels
    let imgs = req_body["conditioning_images"].as_array().unwrap();
    assert!(!imgs[0]["label"].as_str().unwrap().contains("C:\\Users\\Alice"));
    let sent_png = base64_decode(imgs[0]["data_base64"].as_str().unwrap()).unwrap();
    let kept_chunks = verify_png_crc_integrity(&sent_png).unwrap();
    assert_eq!(kept_chunks, vec![*b"IHDR", *b"IDAT", *b"IEND"]);
    assert!(sent_png
        .windows(expected_idat_zlib.len())
        .any(|w| w == expected_idat_zlib.as_slice()));

    let sent_jpeg = base64_decode(imgs[1]["data_base64"].as_str().unwrap()).unwrap();
    assert!(!sent_jpeg.windows(4).any(|w| w == b"Exif"));
    assert!(!sent_jpeg.windows(7).any(|w| w == b"rig.cfg"));
    assert_eq!(&sent_jpeg[sent_jpeg.len() - 2..], &[0xFF, 0xD9]);
}

#[test]
fn b_blake3_shot_cache_hit_returns_zero_dollars_and_skips_network() {
    let tmp = TempDirGuard::new("synth_wp_r8_03_cache");
    let renders_dir = tmp.path.join("renders");
    let quarantine_dir = tmp.path.join("quarantine");
    fs::create_dir_all(renders_dir.join("shot_cached")).unwrap();

    let exr = make_clean_openexr_frame(8, 8, 0.25);
    let cached_file = renders_dir.join("shot_cached").join("frame_000.exr");
    fs::write(&cached_file, &exr).unwrap();

    let recipe = "f1e2d3c4b5a6f1e2d3c4b5a6f1e2d3c4b5a6f1e2d3c4b5a6f1e2d3c4b5a6f1e2";
    let shot = BurstShotSpec {
        shot_id: "shot_cached".to_string(),
        duration_flicks: 705_600_000 * 10, // 10 seconds -> would be $1.85 without cache!
        shot_recipe_blake3: recipe.to_string(),
        sanctuary_tainted_local_only: false,
        guide_exr_path: None,
    };
    let cache = Blake3ShotCache::new(&renders_dir);
    cache
        .record_promoted(&shot, std::slice::from_ref(&cached_file))
        .unwrap();

    // Bind a loopback TcpListener that MUST receive 0 connections
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();

    // Even with NO credentials in CredentialVault, cache hit succeeds at $0.00!
    let empty_vault = CredentialVault::with_keyring(
        None,
        Box::new(InMemoryKeyringBackend::default()),
        false,
    );
    let adapter = HttpExternalBurstAdapter::new(
        HttpExternalBurstConfig {
            provider_id: "cache_test_provider".to_string(),
            endpoint_url: format!("http://127.0.0.1:{port}"),
            env_var_hint: None,
            require_auth: true,
            capabilities: AdapterCapabilities::full_aov6_provider(
                "cache_test_provider",
                true,
                0.185,
                0.0,
            ),
            license_regime: ProviderLicenseRegime::CommercialBurstZeroRetention,
            timeout_secs: 2,
        },
        empty_vault,
    )
    .unwrap();

    let quote = adapter
        .estimate_cost(
            &shot,
            Some(&cache),
            &ConditioningInputsAvailability::full_previs(),
        )
        .unwrap();
    assert_eq!(quote.cache_tag(), "CACHED_BLAKE3_HIT");
    assert_eq!(quote.estimated_aud(), 0.0);
    assert!(matches!(
        quote,
        CostQuote::CachedBlake3Hit {
            estimated_aud,
            ref cache_path
        } if estimated_aud == 0.0 && cache_path == &cached_file
    ));

    let disclosure = make_signed_test_disclosure_override(
        "Verify cache hit skips network",
        "qecp:attestation:cache_01",
    );
    let dispatch = adapter
        .dispatch_burst(&BurstDispatchRequest {
            shot: &shot,
            prompt: "Calm sunlit forest",
            conditioning_images: &[],
            available_conditioning: ConditioningInputsAvailability::full_previs(),
            disclosure_override: Some(&disclosure),
            renders_dir: &renders_dir,
            quarantine_dir: &quarantine_dir,
            max_budget_aud: 0.01,
            max_colab_cu: 0.0,
            fps: 24.0,
        })
        .unwrap();

    assert_eq!(dispatch.status_tag, "CACHED_BLAKE3_HIT");
    assert_eq!(dispatch.network_requests_made, 0);
    assert_eq!(dispatch.cost_quote.estimated_aud(), 0.0);
    assert!(
        listener.accept().is_err(),
        "TcpListener must receive zero connections on CACHED_BLAKE3_HIT"
    );
}
