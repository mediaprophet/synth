// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::keyring::DEFAULT_KEYRING_SERVICE;
use super::tests::{make_clean_openexr_frame, read_http_request_raw, TempDirGuard};
use super::*;
use crate::providers::scrubber::tests::make_signed_test_disclosure_override;
use crate::providers::{BurstShotSpec, QuarantineAdmissionGate};
use etalon_render::studio_story::studio_previs::{
    encode_openexr2_aov6_guides, PrevisPixelGuide64,
};
use serde_json::json;
use std::io::Write;
use std::net::TcpListener;
use std::thread;

#[test]
fn c_quarantine_rejects_6hz_strobe_nan_corrupt_exr_and_http_500_fail_closed() {
    let tmp = TempDirGuard::new("synth_wp_r8_03_quarantine");
    let renders_dir = tmp.path.join("renders");
    let quarantine_dir = tmp.path.join("quarantine");

    // Build 12-frame 12 Hz strobe OpenEXR sequence (alternating 0.02 and 0.92 luma at 24 fps)
    let strobe_b64: Vec<String> = (0..12)
        .map(|f| {
            let luma = if f % 2 == 0 { 0.02 } else { 0.92 };
            base64_encode(&make_clean_openexr_frame(8, 8, luma))
        })
        .collect();
    let strobe_json = serde_json::to_vec(&json!({ "frames_exr_base64": strobe_b64 })).unwrap();

    // Serve 3 sequential responses: (1) 12 Hz strobe EXRs, (2) corrupt non-EXR bytes, (3) HTTP 500
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = thread::spawn(move || {
        for step in 0..3 {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = read_http_request_raw(&mut stream);
            match step {
                0 => {
                    let hdr = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        strobe_json.len()
                    );
                    stream.write_all(hdr.as_bytes()).unwrap();
                    stream.write_all(&strobe_json).unwrap();
                }
                1 => {
                    let bad = b"NOT_AN_OPENEXR_BINARY_PAYLOAD";
                    let hdr = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        bad.len()
                    );
                    stream.write_all(hdr.as_bytes()).unwrap();
                    stream.write_all(bad).unwrap();
                }
                _ => {
                    let msg = b"upstream overloaded";
                    let hdr = format!(
                        "HTTP/1.1 500 Internal Server Error\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        msg.len()
                    );
                    stream.write_all(hdr.as_bytes()).unwrap();
                    stream.write_all(msg).unwrap();
                }
            }
        }
    });

    let keyring = InMemoryKeyringBackend::default();
    keyring.insert(DEFAULT_KEYRING_SERVICE, "quarantine_test", "kr_tok_test_88");
    let cred_vault = CredentialVault::with_keyring(None, Box::new(keyring), false);
    let adapter = HttpExternalBurstAdapter::new(
        HttpExternalBurstConfig {
            provider_id: "quarantine_test".to_string(),
            endpoint_url: format!("http://127.0.0.1:{port}"),
            env_var_hint: None,
            require_auth: true,
            capabilities: AdapterCapabilities::full_aov6_provider(
                "quarantine_test",
                true,
                0.10,
                0.20,
            ),
            license_regime: ProviderLicenseRegime::CommercialBurstZeroRetention,
            timeout_secs: 5,
        },
        cred_vault,
    )
    .unwrap();

    let disclosure =
        make_signed_test_disclosure_override("Quarantine test", "qecp:attestation:q01");

    let shot_strobe = BurstShotSpec {
        shot_id: "shot_strobe".to_string(),
        duration_flicks: 705_600_000,
        shot_recipe_blake3: "111122223333444455556666777788889999aaaabbbbccccddddeeeeffff0001"
            .to_string(),
        sanctuary_tainted_local_only: false,
        guide_exr_path: None,
    };
    let err_strobe = adapter
        .dispatch_burst(&BurstDispatchRequest {
            shot: &shot_strobe,
            prompt: "Lightning",
            conditioning_images: &[],
            available_conditioning: ConditioningInputsAvailability::full_previs(),
            disclosure_override: Some(&disclosure),
            renders_dir: &renders_dir,
            quarantine_dir: &quarantine_dir,
            max_budget_aud: 5.0,
            max_colab_cu: 5.0,
            fps: 24.0,
        })
        .expect_err("strobe OpenEXR must be rejected by QuarantineAdmissionGate");
    assert!(err_strobe.contains("QuarantineAdmissionGate"));
    assert!(!renders_dir.join("shot_strobe").exists());

    let err_corrupt = adapter
        .dispatch_burst(&BurstDispatchRequest {
            shot: &shot_strobe,
            prompt: "Corrupt",
            conditioning_images: &[],
            available_conditioning: ConditioningInputsAvailability::full_previs(),
            disclosure_override: Some(&disclosure),
            renders_dir: &renders_dir,
            quarantine_dir: &quarantine_dir,
            max_budget_aud: 5.0,
            max_colab_cu: 5.0,
            fps: 24.0,
        })
        .expect_err("non-OpenEXR binary must fail closed");
    assert!(err_corrupt.contains("OpenEXR"));

    let err_http = adapter
        .dispatch_burst(&BurstDispatchRequest {
            shot: &shot_strobe,
            prompt: "Server 500",
            conditioning_images: &[],
            available_conditioning: ConditioningInputsAvailability::full_previs(),
            disclosure_override: Some(&disclosure),
            renders_dir: &renders_dir,
            quarantine_dir: &quarantine_dir,
            max_budget_aud: 5.0,
            max_colab_cu: 5.0,
            fps: 24.0,
        })
        .expect_err("HTTP 500 must fail closed");
    assert!(err_http.contains("500"));

    // Direct QuarantineAdmissionGate NaN-pixel OpenEXR rejection
    let mut nan_px = vec![
        PrevisPixelGuide64::from_raw_aov(
            [0.2, 0.2, 0.2, 1.0],
            3.0,
            [0.0, 0.0, 1.0],
            [0.0, 0.0],
            1,
            1.0,
            1,
            1,
            false,
        );
        16
    ];
    nan_px[0].beauty_proxy_rgba[0] = f32::NAN;
    let nan_exr = encode_openexr2_aov6_guides(4, 4, &nan_px).unwrap();
    let err_nan = QuarantineAdmissionGate::admit_inbound_openexr_frames(
        &shot_strobe,
        &[nan_exr],
        &quarantine_dir,
        &renders_dir,
        24.0,
    )
    .expect_err("NaN OpenEXR pixel must be rejected in quarantine");
    assert!(err_nan.contains("nan_inf_pixels=1"));

    handle.join().unwrap();
}
