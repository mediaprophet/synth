// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::tests::{make_clean_openexr_frame, TempDirGuard};
use super::*;
use crate::providers::scrubber::tests::make_signed_test_disclosure_override;
use crate::providers::scrubber::ExplicitExternalDisclosureOverride;
use crate::providers::{BurstShotSpec, QuarantineAdmissionGate};
use etalon_render::studio_story::studio_previs::{
    encode_openexr2_aov6_guides, PrevisPixelGuide64, SANCTUARY_POSE_BIT31,
};
use std::fs;
use std::net::TcpListener;

#[test]
fn d_sanctuary_taint_and_budget_ceiling_and_disclosure_override_fail_closed_with_zero_network() {
    let tmp = TempDirGuard::new("synth_wp_r8_03_gates");
    let renders_dir = tmp.path.join("renders");
    let quarantine_dir = tmp.path.join("quarantine");

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();

    let cred_vault = CredentialVault::with_keyring(
        None,
        Box::new(InMemoryKeyringBackend::default()),
        false,
    )
    .with_env_override("SYNTH_BURST_GATE_TEST_API_KEY", "secret_never_sent_42");

    let adapter = HttpExternalBurstAdapter::new(
        HttpExternalBurstConfig {
            provider_id: "gate_test".to_string(),
            endpoint_url: format!("http://127.0.0.1:{port}"),
            env_var_hint: None,
            require_auth: true,
            capabilities: AdapterCapabilities::full_aov6_provider("gate_test", true, 0.25, 1.0),
            license_regime: ProviderLicenseRegime::CommercialBurstZeroRetention,
            timeout_secs: 2,
        },
        cred_vault,
    )
    .unwrap();

    let disclosure = make_signed_test_disclosure_override(
        "Human approved storyboard burst",
        "qecp:attestation:g01",
    );

    // 1. TaintedLocalOnly MUST fail closed even with ExplicitExternalDisclosureOverride
    let tainted_shot = BurstShotSpec {
        shot_id: "shot_tainted".to_string(),
        duration_flicks: 705_600_000,
        shot_recipe_blake3: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
            .to_string(),
        sanctuary_tainted_local_only: true,
        guide_exr_path: None,
    };
    let err_taint = adapter
        .dispatch_burst(&BurstDispatchRequest {
            shot: &tainted_shot,
            prompt: "Private journal scene",
            conditioning_images: &[],
            available_conditioning: ConditioningInputsAvailability::full_previs(),
            disclosure_override: Some(&disclosure),
            renders_dir: &renders_dir,
            quarantine_dir: &quarantine_dir,
            max_budget_aud: 100.0,
            max_colab_cu: 100.0,
            fps: 24.0,
        })
        .expect_err("TaintedLocalOnly must ALWAYS fail closed");
    assert!(err_taint.contains("permission_denied"));

    // 2. Non-tainted shot without ExplicitExternalDisclosureOverride MUST fail closed
    let clean_shot = BurstShotSpec {
        shot_id: "shot_clean".to_string(),
        duration_flicks: 705_600_000 * 4, // 4s = $1.00 AUD / 4.0 CU
        shot_recipe_blake3: "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
            .to_string(),
        sanctuary_tainted_local_only: false,
        guide_exr_path: None,
    };
    let err_no_override = adapter
        .dispatch_burst(&BurstDispatchRequest {
            shot: &clean_shot,
            prompt: "Public landscape",
            conditioning_images: &[],
            available_conditioning: ConditioningInputsAvailability::full_previs(),
            disclosure_override: None,
            renders_dir: &renders_dir,
            quarantine_dir: &quarantine_dir,
            max_budget_aud: 100.0,
            max_colab_cu: 100.0,
            fps: 24.0,
        })
        .expect_err("Missing ExplicitExternalDisclosureOverride must fail closed");
    assert!(err_no_override.contains("ExplicitExternalDisclosureOverride"));

    // 2b. Unsigned ExplicitExternalDisclosureOverride (missing qecp_consent_wire) MUST fail closed
    let mut unsigned_disclosure = ExplicitExternalDisclosureOverride::new(
        "Unsigned external render attempt",
        "qecp:attestation:unsigned",
        1_700_000_000,
    );
    unsigned_disclosure.qecp87_signature_hex = Some("deadbeefcafebabe".to_string());
    let err_unsigned = adapter
        .dispatch_burst(&BurstDispatchRequest {
            shot: &clean_shot,
            prompt: "Public landscape",
            conditioning_images: &[],
            available_conditioning: ConditioningInputsAvailability::full_previs(),
            disclosure_override: Some(&unsigned_disclosure),
            renders_dir: &renders_dir,
            quarantine_dir: &quarantine_dir,
            max_budget_aud: 100.0,
            max_colab_cu: 100.0,
            fps: 24.0,
        })
        .expect_err("Unsigned ExplicitExternalDisclosureOverride must fail closed");
    assert!(err_unsigned.contains("qecp_consent_wire"));

    // 3. Budget ceiling enforcement ($1.00 quoted > $0.50 ceiling) fails closed before network
    let err_budget = adapter
        .dispatch_burst(&BurstDispatchRequest {
            shot: &clean_shot,
            prompt: "Public landscape",
            conditioning_images: &[],
            available_conditioning: ConditioningInputsAvailability::full_previs(),
            disclosure_override: Some(&disclosure),
            renders_dir: &renders_dir,
            quarantine_dir: &quarantine_dir,
            max_budget_aud: 0.50,
            max_colab_cu: 10.0,
            fps: 24.0,
        })
        .expect_err("Budget ceiling must fail closed");
    assert!(err_budget.contains("BurstBudgetGovernor"));

    // 4. Non-loopback plaintext HTTP rejected fail-closed
    let err_http_remote =
        HttpExternalBurstConfig::validate_endpoint_url("http://api.example.com/v1");
    assert!(err_http_remote.is_err());

    assert!(
        listener.accept().is_err(),
        "Zero network connections permitted when blocked by Sanctuary, Disclosure, or Budget gates"
    );
}

#[test]
fn e_credential_vault_redacts_debug_and_detects_wellfair_vault_tamper() {
    let tmp = TempDirGuard::new("synth_wp_r8_03_vault");
    let vault_path = tmp.path.join("wellfair.wfvault");
    let wf = WellFairVaultHandle::open_with_master_key(&vault_path, "wf-id", [0x77u8; 32])
        .unwrap();
    let secret_val = "super_secret_provider_token_XYZ_777";
    wf.store_secret("provider_x", secret_val).unwrap();

    let disk_bytes = fs::read(&vault_path).unwrap();
    assert!(
        !disk_bytes
            .windows(secret_val.len())
            .any(|w| w == secret_val.as_bytes()),
        "Encrypted WellFair vault on disk must never contain plaintext secret"
    );

    let vault = CredentialVault::with_keyring(
        Some(wf),
        Box::new(InMemoryKeyringBackend::default()),
        false,
    )
    .with_env_override("BACKUP_ENV", "env_secret_ABC_999");

    let resolved = vault.resolve("provider_x", None).unwrap();
    assert_eq!(resolved.secret.expose_str().unwrap(), secret_val);
    let debug_vault = format!("{vault:?}");
    let debug_resolved = format!("{resolved:?}");
    let debug_secret = format!("{:?}", resolved.secret);
    let display_secret = format!("{}", resolved.secret);
    assert!(!debug_vault.contains(secret_val));
    assert!(!debug_vault.contains("env_secret_ABC_999"));
    assert!(!debug_resolved.contains(secret_val));
    assert_eq!(debug_secret, "[REDACTED]");
    assert_eq!(display_secret, "[REDACTED]");

    // Wrong master key & ciphertext tampering fail closed
    let wrong_wf =
        WellFairVaultHandle::open_with_master_key(&vault_path, "wf-id", [0x11u8; 32]).unwrap();
    assert!(wrong_wf.load_secret("provider_x").is_err());

    let mut tampered = disk_bytes;
    let last = tampered.len() - 1;
    tampered[last] ^= 0x01;
    fs::write(&vault_path, tampered).unwrap();
    let wf_reopen =
        WellFairVaultHandle::open_with_master_key(&vault_path, "wf-id", [0x77u8; 32]).unwrap();
    assert!(wf_reopen.load_secret("provider_x").is_err());
}

#[test]
fn f_conditioning_degradation_matrix_computes_explicit_policies() {
    let mut caps = AdapterCapabilities::full_aov6_provider("limited_video_api", true, 0.20, 0.0);
    caps.supports_depth_z = false;
    caps.supports_optical_flow = false;
    caps.supports_pose_mask = false;

    let policy = ConditioningDegradationMatrix::evaluate(
        &caps,
        &ConditioningInputsAvailability::full_previs(),
    );
    assert_eq!(
        policy.fidelity_tier,
        ConditioningFidelityTier::BeautyOnlyFallback
    );
    assert_eq!(
        policy.temporal_consistency_mode,
        TemporalConsistencyMode::LocalOklabReharmonizeRequired
    );
    assert_eq!(policy.pose_lock_mode, PoseLockMode::UnconstrainedPose);
    assert!(policy.requires_extra_local_qc_oklab_pass);
    assert!(!policy.allow_dispatch_without_explicit_ack);
    assert!(policy.dropped_channels.contains(&"DepthZ".to_string()));
    assert!(policy.dropped_channels.contains(&"OpticalFlow".to_string()));
    assert!(policy.dropped_channels.contains(&"PoseMask".to_string()));
    assert!(policy.estimated_fidelity_score < 0.30);
}

#[test]
fn g_quarantine_rejects_non_finite_depth_and_sanctuary_bit31_pose_openexr_fail_closed() {
    let tmp = TempDirGuard::new("synth_wp_r8_03_exr_aux_gate");
    let renders_dir = tmp.path.join("renders");
    let quarantine_dir = tmp.path.join("quarantine");

    let clean_px = PrevisPixelGuide64::from_raw_aov(
        [0.2, 0.2, 0.2, 1.0],
        3.0,
        [0.0, 0.0, 1.0],
        [0.0, 0.0],
        1,
        1.0,
        101,
        202,
        false,
    );

    // 1. Inbound OpenEXR with DepthZ = f32::NAN (clean finite RGBA!) MUST fail closed
    let mut depth_nan_px = vec![clean_px; 16];
    depth_nan_px[5].depth_normal_octa[0] = f32::NAN;
    let depth_nan_exr = encode_openexr2_aov6_guides(4, 4, &depth_nan_px).unwrap();
    let shot_depth_nan = BurstShotSpec {
        shot_id: "shot_depth_nan".to_string(),
        duration_flicks: 705_600_000,
        shot_recipe_blake3: "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"
            .to_string(),
        sanctuary_tainted_local_only: false,
        guide_exr_path: None,
    };
    let err_depth_nan = QuarantineAdmissionGate::admit_inbound_openexr_frames(
        &shot_depth_nan,
        &[depth_nan_exr],
        &quarantine_dir,
        &renders_dir,
        24.0,
    )
    .expect_err("Inbound OpenEXR with DepthZ=NaN must be rejected fail-closed");
    assert!(err_depth_nan.contains("non_finite_aux_samples=1"));
    assert!(!renders_dir.join("shot_depth_nan").exists());

    // 2. Inbound OpenEXR with NormalOctX = f32::INFINITY MUST fail closed
    let mut normal_inf_px = vec![clean_px; 16];
    normal_inf_px[3].depth_normal_octa[1] = f32::INFINITY;
    let normal_inf_exr = encode_openexr2_aov6_guides(4, 4, &normal_inf_px).unwrap();
    let err_normal_inf = QuarantineAdmissionGate::admit_inbound_openexr_frames(
        &shot_depth_nan,
        &[normal_inf_exr],
        &quarantine_dir,
        &renders_dir,
        24.0,
    )
    .expect_err("Inbound OpenEXR with NormalOctX=Inf must be rejected fail-closed");
    assert!(err_normal_inf.contains("non_finite_aux_samples=1"));

    // 3. Inbound OpenEXR with PoseMask bit-31 set (numeric >= SANCTUARY_POSE_BIT31 as f32) MUST fail closed
    let mut pose_numeric_px = vec![clean_px; 16];
    pose_numeric_px[2].motion_pose_mask[2] = (SANCTUARY_POSE_BIT31 | 7) as f32;
    let pose_numeric_exr = encode_openexr2_aov6_guides(4, 4, &pose_numeric_px).unwrap();
    let shot_pose = BurstShotSpec {
        shot_id: "shot_pose_bit31".to_string(),
        duration_flicks: 705_600_000,
        shot_recipe_blake3: "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd"
            .to_string(),
        sanctuary_tainted_local_only: false,
        guide_exr_path: None,
    };
    let err_pose_numeric = QuarantineAdmissionGate::admit_inbound_openexr_frames(
        &shot_pose,
        &[pose_numeric_exr],
        &quarantine_dir,
        &renders_dir,
        24.0,
    )
    .expect_err("Inbound OpenEXR with numeric PoseMask bit-31 must be rejected fail-closed");
    assert!(err_pose_numeric.contains("SANCTUARY_POSE_BIT31"));
    assert!(!renders_dir.join("shot_pose_bit31").exists());

    // 4. Inbound OpenEXR with PoseMask bit-31 set via bit-packed f32::from_bits MUST fail closed
    let mut pose_bits_px = vec![clean_px; 16];
    pose_bits_px[4].motion_pose_mask[2] = f32::from_bits(SANCTUARY_POSE_BIT31 | 7);
    let pose_bits_exr = encode_openexr2_aov6_guides(4, 4, &pose_bits_px).unwrap();
    let err_pose_bits = QuarantineAdmissionGate::admit_inbound_openexr_frames(
        &shot_pose,
        &[pose_bits_exr],
        &quarantine_dir,
        &renders_dir,
        24.0,
    )
    .expect_err("Inbound OpenEXR with bit-packed PoseMask bit-31 must be rejected fail-closed");
    assert!(err_pose_bits.contains("SANCTUARY_POSE_BIT31"));
    assert!(!renders_dir.join("shot_pose_bit31").exists());

    let _ = make_clean_openexr_frame(4, 4, 0.2);
}
