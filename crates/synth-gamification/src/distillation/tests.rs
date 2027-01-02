// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use crate::types::sha256_hex;

fn d(label: &str) -> String {
    sha256_hex(label.as_bytes())
}

fn valid_pair() -> ContrastivePair {
    ContrastivePair {
        pair_id: "pair-holo-001".into(),
        domain: LeagueDomain::GeometryHolo,
        chosen_artifact_sha256: d("chosen-artifact"),
        rejected_artifact_sha256: d("rejected-artifact"),
        chosen_score_bps: 9_150,
        rejected_score_bps: 4_200,
        capability_delta_reasons: vec![
            "ShaderBypassViolation avoided".into(),
            "geometricCurvatureScoreBps: 9150 vs 4200".into(),
        ],
        provenance_digest_sha256: d("provenance-chain"),
    }
}

#[test]
fn exports_valid_deterministic_dpo_jsonl_roundtrip() {
    assert_eq!(export_dpo_jsonl(&[]).unwrap(), "");

    let p1 = valid_pair();
    let p2 = ContrastivePair {
        pair_id: "pair-ont-002".into(),
        domain: LeagueDomain::OntologyKnowledge,
        chosen_artifact_sha256: d("chosen-ont"),
        rejected_artifact_sha256: d("rejected-ont"),
        chosen_score_bps: 8_800,
        rejected_score_bps: 5_000,
        capability_delta_reasons: vec!["Zero OWL primitives; clean N3/SHACL pass".into()],
        provenance_digest_sha256: d("prov-ont"),
    };

    let jsonl = export_dpo_jsonl(&[p1.clone(), p2]).unwrap();
    let lines: Vec<&str> = jsonl.lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(jsonl.ends_with('\n'));

    // Every line deserializes directly back to ContrastivePair AND exposes metadata.
    let decoded: ContrastivePair = serde_json::from_str(lines[0]).unwrap();
    assert_eq!(decoded, p1);

    let val: serde_json::Value = serde_json::from_str(lines[0]).unwrap();
    assert_eq!(val["schema"], DPO_PAIR_SCHEMA);
    assert_eq!(val["score_margin_bps"], 4_950);
    assert_eq!(val["pair_digest_sha256"], pair_digest_sha256(&p1));
    assert!(is_valid_sha256_hex(val["pair_digest_sha256"].as_str().unwrap()));

    // Deterministic output across runs.
    let jsonl_again = export_dpo_jsonl(&[p1, decoded_second()]).unwrap();
    assert_eq!(jsonl, jsonl_again);
}

fn decoded_second() -> ContrastivePair {
    ContrastivePair {
        pair_id: "pair-ont-002".into(),
        domain: LeagueDomain::OntologyKnowledge,
        chosen_artifact_sha256: d("chosen-ont"),
        rejected_artifact_sha256: d("rejected-ont"),
        chosen_score_bps: 8_800,
        rejected_score_bps: 5_000,
        capability_delta_reasons: vec!["Zero OWL primitives; clean N3/SHACL pass".into()],
        provenance_digest_sha256: d("prov-ont"),
    }
}

#[test]
fn rejects_ties_inversions_and_out_of_range_scores() {
    let mut tie = valid_pair();
    tie.rejected_score_bps = tie.chosen_score_bps;
    assert!(matches!(export_dpo_jsonl(&[tie]), Err(GamError::Invariant(_))));

    let mut inverted = valid_pair();
    inverted.chosen_score_bps = 3_000;
    inverted.rejected_score_bps = 6_000;
    assert!(matches!(export_dpo_jsonl(&[inverted]), Err(GamError::Invariant(_))));

    let mut over = valid_pair();
    over.chosen_score_bps = BPS_ONE + 1;
    assert!(matches!(export_dpo_jsonl(&[over]), Err(GamError::Invariant(_))));
}

#[test]
fn rejects_malformed_or_identical_digests_and_duplicate_pair_ids() {
    let mut bad_chosen = valid_pair();
    bad_chosen.chosen_artifact_sha256 = "DEAD".into();
    assert!(matches!(export_dpo_jsonl(&[bad_chosen]), Err(GamError::InvalidDigest(_))));

    let mut bad_rejected = valid_pair();
    bad_rejected.rejected_artifact_sha256 = d("x").to_ascii_uppercase();
    assert!(matches!(export_dpo_jsonl(&[bad_rejected]), Err(GamError::InvalidDigest(_))));

    let mut bad_prov = valid_pair();
    bad_prov.provenance_digest_sha256 = "0".repeat(63);
    assert!(matches!(export_dpo_jsonl(&[bad_prov]), Err(GamError::InvalidDigest(_))));

    let mut self_pair = valid_pair();
    self_pair.rejected_artifact_sha256 = self_pair.chosen_artifact_sha256.clone();
    assert!(matches!(export_dpo_jsonl(&[self_pair]), Err(GamError::Invariant(_))));

    let p = valid_pair();
    assert!(matches!(export_dpo_jsonl(&[p.clone(), p]), Err(GamError::Invariant(_))));
}

#[test]
fn blocks_secret_leakage_without_echoing_secret_material() {
    let samples = [
        format!("leaked {}{} in prompt", "sk-", "1234567890abcdefghijklmnop"),
        format!("key {}{}", "AIzaSy", "DUMMY1234567890abcdefghijklmno"),
        format!("{}{}", "ghp_", "1234567890abcdefGHIJKL"),
        format!("{}{}", "AKIA", "IOSFODNN7EXAMPLE"),
        format!("{}PRIVATE KEY-----", "-----BEGIN "),
        format!("Bearer {}.{}.{}", "eyJhbGciOiJIUzI1NiJ9", "abcdef12", "sig345678"),
        "api_key=super_secret_value_123".to_string(),
        "password: mysecretpassword".to_string(),
        "secret_token=\"xyz987654321\"".to_string(),
        format!("{}{}", "hf_", "abcdefghijklmnopqrstuvwxyz"),
        format!("{}{}", "xoxb-", "123456789012-abc"),
    ];
    for leaked in &samples {
        let mut p = valid_pair();
        p.capability_delta_reasons = vec![leaked.clone()];
        let err = export_dpo_jsonl(&[p]).expect_err("must reject secret");
        let msg = err.to_string();
        assert!(!msg.contains(leaked.as_str()), "error message must not echo secret");
        assert!(msg.contains("secret leakage blocked"), "unexpected error: {msg}");
    }

    // Secret in pair_id is also blocked.
    let mut p_id = valid_pair();
    p_id.pair_id = format!("pair-{}{}", "sk-", "1234567890abcdefghijklmnop");
    assert!(export_dpo_jsonl(&[p_id]).is_err());

    // Benign prose mentioning metrics/tokens must NOT false-positive.
    let mut benign = valid_pair();
    benign.capability_delta_reasons = vec![
        "token_economy_bps: 8500 vs 4100".into(),
        "missing api_key check in legacy script".into(),
        "net_score_pts delta +120 after shader pass".into(),
        "task-1234567890abcdef completed cleanly".into(),
    ];
    assert!(export_dpo_jsonl(&[benign]).is_ok());
}

#[test]
fn w5_dist_01_catches_expanded_secret_patterns_without_echoing() {
    let jwt_head = "eyJhbGciOiJIUzI1NiJ9";
    let samples = [
        format!("stripe live {}{}", "sk_live_", "51ABCdefGHIjklMNOpqr"),
        format!("stripe test {}{}", "sk_test_", "51ABCdefGHIjklMNOpqr"),
        format!("gitlab {}{}", "glpat-", "1234567890abcdefGHIJ"),
        format!("aws_secret_access_key={}{}", "wJalrXUtnFEMI", "/K7MDENG/bPxRfiCYEXAMPLEKEY"),
        format!("access_key: {}_PLACEHOLDER_VALUE", "AKIA"),
        "session_token=sess_abcdef1234567890".to_string(),
        "bearer x bearer RealSecretToken1234567890".to_string(),
        format!("callback?token={jwt_head}.abcdef12.sig345678"),
    ];
    for leaked in &samples {
        let mut p = valid_pair();
        p.capability_delta_reasons = vec![leaked.clone()];
        let err = export_dpo_jsonl(&[p]).expect_err("must reject expanded secret pattern");
        let msg = err.to_string();
        assert!(!msg.contains(leaked.as_str()), "error message must not echo secret");
        assert!(
            !msg.contains("RealSecretToken1234567890")
                && !msg.contains("wJalrXUtnFEMI")
                && !msg.contains(jwt_head),
            "error message must not echo secret fragment"
        );
        assert!(
            msg.contains("secret leakage blocked"),
            "unexpected error: {msg}"
        );
    }

    // Benign underscore-prefixed token count must NOT false-positive on "token".
    let mut benign = valid_pair();
    benign.capability_delta_reasons = vec![
        "max_token: 100000".into(),
        "prompt_tokens: 240000".into(),
        "bearer token validation passed".into(),
    ];
    assert!(export_dpo_jsonl(&[benign]).is_ok());
}

#[test]
fn arena_bridge_gate_covers_all_five_forge_gates() {
    assert_eq!(ArenaBridgeGate::ALL.len(), 5);
    for gate in ArenaBridgeGate::ALL {
        assert!(!gate.enforces().is_empty());
    }
}
