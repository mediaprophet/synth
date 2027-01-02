// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Unit and adversarial regression tests for `adapters::synth_audit`.

use super::parse::parse_json_decimal_scaled_u64;
use super::*;
use crate::proof_bundle::{check_mandatory_fields_for_complete, PROLOG_SENTINEL_BUDGET_BYTES};
use crate::types::is_valid_sha256_hex;

fn passing_bundle() -> DeterministicProofBundle {
    DeterministicProofBundle {
        bundle_id: "b-1".into(),
        objective_id: "obj-1".into(),
        artifact_sha256: sha256_hex(b"ok"),
        provider_id: "prov-a".into(),
        claimed_complete: true,
        verified: true,
        holo_v2_section_present: true,
        raymarch_max_steps: Some(16),
        ring_budget_utilization_bps: Some(4_000),
        sentinel_peak_bytes: Some(PROLOG_SENTINEL_BUDGET_BYTES),
        zero_js_eval: true,
        sealed_digest_sha256: sha256_hex(b"old-seal"),
        ..Default::default()
    }
}

#[test]
fn decimal_parser_uses_bankers_rounding_and_rejects_invalid() {
    assert_eq!(parse_json_decimal_scaled_u64(&serde_json::json!(16.6665), 3).unwrap(), 16_666);
    assert_eq!(parse_json_decimal_scaled_u64(&serde_json::json!(16.6675), 3).unwrap(), 16_668);
    assert_eq!(parse_json_decimal_scaled_u64(&serde_json::json!(1.5e2), 1).unwrap(), 1_500);
    assert_eq!(parse_json_decimal_scaled_u64(&serde_json::json!(5e-4), 3).unwrap(), 0);
    assert!(parse_json_decimal_scaled_u64(&serde_json::json!(-1.0), 3).is_err());
    assert!(parse_json_decimal_scaled_u64(&serde_json::json!("16.0"), 3).is_err());
    assert!(parse_json_decimal_scaled_u64(&serde_json::json!(1e99), 3).is_err());
}

#[test]
fn parses_all_four_payload_shapes_and_round_trips() {
    let td = parse_ten_d_json(r#"{"has_holo_0x0306":true,"aref_records":4,"inst_records":12,"violations":["invalid_HOLO_raymarch_steps:19"]}"#).unwrap();
    assert!(td.holo_v2_present && td.holo_v2_checked && td.raymarch_max_steps == Some(19));
    assert_eq!(td.aref_dedup_instances, 12);
    assert!(td.has_failures());

    let pf = parse_preflight_json(r#"{"format":"QBDL","flags":1,"crc32c_valid":true,"violations":[],"embedded_violations":[]}"#).unwrap();
    assert_eq!(pf.qbdl_page_aligned, Some(true));
    assert!(!pf.has_failures());
    let zip_pf = parse_preflight_json(r#"{"format":"ZIP_HMC","valid":true,"violations":[]}"#).unwrap();
    assert_eq!(zip_pf.qbdl_page_aligned, Some(false));

    let cf = parse_conform_json(r#"{"conforms":false,"shex":{"conforms":false,"forbidden_iris":["owl:sameAs"],"diagnostics":[]},"forensic_defects":[{"code":"non-holographic-10d"}],"shacl":{"conforms":true,"violations":[]}}"#).unwrap();
    assert_eq!((cf.shex_violations, cf.n3_violations, cf.holo_v2_checked, cf.holo_v2_present), (1, 1, true, false));
    assert!(cf.has_failures());

    let web = parse_webizen_telemetry_json(r#"{"schema":"webizen.audit-telemetry/v1","gpu":{"adapter_name":"RTX 4090","is_software_fallback":false},"frames":{"sample_count":60,"p95_ms":16.666},"scene":{"cpu_skinning_fallback":false,"cpu_uploaded_vertices":0},"extra":{"vram_peak_bytes":1073741824,"external_requests":0}}"#).unwrap();
    assert_eq!((web.frame_time_p95_us, web.vram_peak_bytes, web.zero_egress_passed), (Some(16_666), Some(1_073_741_824), Some(true)));
    let rt: SynthAuditTelemetry = serde_json::from_str(&serde_json::to_string(&web).unwrap()).unwrap();
    assert_eq!(rt, web);
}

#[test]
fn js_eval_and_fallbacks_fail_closed_and_stay_sticky() {
    let mut bundle = passing_bundle();
    let bad = parse_webizen_telemetry_json(r#"{"schema":"webizen.audit-telemetry/v1","gpu":{"adapter_name":"SwiftShader","is_software_fallback":false},"frames":{"sample_count":0,"p95_ms":50.0},"scene":{"cpu_skinning_fallback":false,"cpu_uploaded_vertices":12},"extra":{"js_eval_calls":1}}"#).unwrap();
    assert!(bad.js_eval_detected && bad.software_rasterizer_fallback && bad.cpu_skinning_fallback);
    assert_eq!(bad.frame_time_p95_us, None);

    apply_to_proof_bundle(&bad, &mut bundle).unwrap();
    assert!(!bundle.zero_js_eval && !bundle.verified && bundle.sealed_digest_sha256.is_empty());
    assert!(is_valid_sha256_hex(&bundle.sub_proof_digests["synth_audit:webizen"]));
    assert!(check_mandatory_fields_for_complete(&bundle).is_err());

    let clean = SynthAuditTelemetry { source: Some(SynthAuditSource::Conform), ..Default::default() };
    apply_to_proof_bundle(&clean, &mut bundle).unwrap();
    assert!(!bundle.zero_js_eval);
    assert!(!bundle.verified);
}

#[test]
fn h_sa_1_missing_holo_fails_closed_stays_sticky_and_preserves_failure_digest() {
    let mut bundle = passing_bundle();
    let missing = parse_ten_d_json(r#"{"valid":true,"has_holo_0x0306":false,"violations":[]}"#).unwrap();
    assert!(missing.holo_v2_checked && !missing.holo_v2_present);
    assert!(missing.has_failures());

    apply_to_proof_bundle(&missing, &mut bundle).unwrap();
    assert!(!bundle.holo_v2_section_present);
    assert!(!bundle.verified);
    let fail_digest = bundle.sub_proof_digests["synth_audit:ten_d"].clone();
    assert!(is_valid_sha256_hex(&fail_digest));
    assert_eq!(bundle.sub_proof_digests["synth_audit:ten_d:failure"], fail_digest);
    assert_eq!(bundle.sub_proof_digests[HOLO_MISSING_DIGEST_KEY], fail_digest);

    // Passing retry (even if caller manually toggles bundle.verified) must not erase failure.
    bundle.verified = true;
    let passing = parse_ten_d_json(r#"{"valid":true,"has_holo_0x0306":true,"violations":[]}"#).unwrap();
    assert!(!passing.has_failures());
    apply_to_proof_bundle(&passing, &mut bundle).unwrap();
    assert!(!bundle.holo_v2_section_present);
    assert!(!bundle.verified);
    assert_eq!(bundle.sub_proof_digests["synth_audit:ten_d"], fail_digest);
    assert_eq!(bundle.sub_proof_digests["synth_audit:ten_d:failure"], fail_digest);
    assert_eq!(bundle.sub_proof_digests[HOLO_MISSING_DIGEST_KEY], fail_digest);
    assert!(is_valid_sha256_hex(&bundle.sub_proof_digests["synth_audit:ten_d:retry_passed"]));
    assert!(check_mandatory_fields_for_complete(&bundle).is_err());

    // Conform non-holographic-10d defect also makes holo_v2_section_present sticky-false.
    let mut b2 = passing_bundle();
    let cf = parse_conform_json(r#"{"conforms":false,"shex":{"conforms":true,"forbidden_iris":[],"diagnostics":[]},"forensic_defects":[{"code":"non-holographic-10d"}],"shacl":{"conforms":true,"violations":[]}}"#).unwrap();
    apply_to_proof_bundle(&cf, &mut b2).unwrap();
    assert!(!b2.holo_v2_section_present && !b2.verified);
    apply_to_proof_bundle(&passing, &mut b2).unwrap();
    assert!(!b2.holo_v2_section_present && !b2.verified);
}

#[test]
fn h_sa_2_corrupt_ten_d_and_hmc_preflight_reports_fail_closed() {
    let corrupt_10d = parse_ten_d_json(
        r#"{"valid":false,"has_holo_0x0306":true,"zeroed_metric_descriptor":true,"non_render_ratio":0.99,"violations":["invalid_HOLO_header_crc32c","invalid_HOLO_payload_crc32c"]}"#,
    ).unwrap();
    assert_eq!(corrupt_10d.report_valid, Some(false));
    assert_eq!(corrupt_10d.crc32c_valid, Some(false));
    assert!(corrupt_10d.zeroed_metric_descriptor);
    assert_eq!(corrupt_10d.non_render_ratio_bps, Some(9_900));
    assert_eq!(corrupt_10d.container_violations, 2);
    assert!(corrupt_10d.has_failures());

    let mut b1 = passing_bundle();
    apply_to_proof_bundle(&corrupt_10d, &mut b1).unwrap();
    assert!(!b1.verified);

    // Exact non_render_ratio ceiling catches values marginally above 0.15 without rounding down.
    let exact_ok = parse_ten_d_json(r#"{"valid":true,"has_holo_0x0306":true,"non_render_ratio":0.15,"violations":[]}"#).unwrap();
    assert_eq!(exact_ok.non_render_ratio_bps, Some(1_500));
    assert!(!exact_ok.has_failures());
    let just_over = parse_ten_d_json(r#"{"valid":true,"has_holo_0x0306":true,"non_render_ratio":0.150001,"violations":[]}"#).unwrap();
    assert_eq!(just_over.non_render_ratio_bps, Some(1_501));
    assert!(just_over.has_failures());

    // Tampered QBDL HmcReport fails closed even when alignment flag bit 1 is set.
    let tampered_hmc = parse_preflight_json(
        r#"{"format":"QBDL","flags":1,"valid":false,"crc32c_valid":false,"violations":["hmc_total_mismatch"],"embedded_violations":["a.10d: missing_HOLO_0x0306"],"uncooked_rasters":["huge.png"]}"#,
    ).unwrap();
    assert_eq!(tampered_hmc.report_valid, Some(false));
    assert_eq!(tampered_hmc.crc32c_valid, Some(false));
    assert_eq!(tampered_hmc.container_violations, 1);
    assert_eq!(tampered_hmc.embedded_violations, 1);
    assert_eq!(tampered_hmc.uncooked_rasters, 1);
    assert!(tampered_hmc.holo_v2_checked && !tampered_hmc.holo_v2_present);
    assert!(tampered_hmc.has_failures());

    let mut b2 = passing_bundle();
    apply_to_proof_bundle(&tampered_hmc, &mut b2).unwrap();
    assert!(!b2.verified && !b2.holo_v2_section_present);

    // Hygiene-only failure also fails closed.
    let hygiene_bad = parse_preflight_json(r#"{"valid":true,"hygiene_findings":[{"rule":"no-ascii"}]}"#).unwrap();
    assert_eq!(hygiene_bad.hygiene_findings, 1);
    assert!(hygiene_bad.has_failures());

    // Contradictory missing_HOLO_0x0306 overrides has_holo_0x0306: true.
    let contra_holo = parse_ten_d_json(r#"{"has_holo_0x0306":true,"violations":["missing_HOLO_0x0306"]}"#).unwrap();
    assert!(!contra_holo.holo_v2_present && contra_holo.has_failures());
}

#[test]
fn rejects_wrong_schema_empty_non_array_and_contradictory_payloads() {
    assert!(parse_webizen_telemetry_json(r#"{"schema":"wrong/v0","gpu":{},"frames":{},"scene":{}}"#).is_err());
    assert!(parse_preflight_json("").is_err());
    assert!(parse_preflight_json(r#"{"unrelated":123}"#).is_err());
    assert!(parse_ten_d_json(r#"{"has_holo_0x0306":true,"violations":"invalid_HOLO_header_crc32c"}"#).is_err());
    assert!(parse_preflight_json(r#"{"format":"QBDL","flags":1,"uncooked_rasters":"huge.png"}"#).is_err());
    assert!(parse_conform_json(r#"{"conforms":true,"shex":{"conforms":true,"forbidden_iris":"owl:sameAs","diagnostics":[]},"forensic_defects":[],"shacl":{"conforms":true,"violations":[]}}"#).is_err());
    let contra = parse_conform_json(r#"{"conforms":false,"shex":{"conforms":true,"forbidden_iris":[],"diagnostics":[]},"forensic_defects":[],"shacl":{"conforms":true,"violations":[]}}"#).unwrap();
    assert_eq!(contra.shacl_violations, 1);
    let bad_ext = parse_webizen_telemetry_json(r#"{"schema":"webizen.audit-telemetry/v1","gpu":{},"frames":{},"scene":{},"extra":{"zero_egress_passed":true,"external_requests":2}}"#).unwrap();
    assert_eq!(bad_ext.zero_egress_passed, Some(false));
    assert!(parse_webizen_telemetry_json(r#"{"schema":"webizen.audit-telemetry/v1","gpu":{},"frames":{},"scene":{},"extra":{"external_requests":"bad"}}"#).is_err());
}
