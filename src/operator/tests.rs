// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;

#[test]
fn biosphere_model_without_evidence_is_blocked() {
    let _lock = TEST_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    struct InputRootGuard(Option<String>);
    impl Drop for InputRootGuard {
        fn drop(&mut self) {
            match self.0.take() {
                Some(prev) => std::env::set_var("SYNTH_INPUT_ROOT", prev),
                None => std::env::remove_var("SYNTH_INPUT_ROOT"),
            }
        }
    }
    let _guard = InputRootGuard(std::env::var("SYNTH_INPUT_ROOT").ok());
    std::env::remove_var("SYNTH_INPUT_ROOT");

    let blocked = evaluate_rules(&RuleRequest {
        domain: Some("biosphere".into()),
        taxon: Some("corymbia-aparrerinja".into()),
        fiction: Some(false),
        action: Some("model".into()),
        evidence_q42: None,
    });
    assert!(!blocked.allowed);
    assert_eq!(blocked.code, "production_rule_blocked");
    assert!(blocked.require.iter().any(|s| s.contains("synth_compile_q42")));
}

#[test]
fn compile_q42_is_the_evidence_path() {
    let ok = evaluate_rules(&RuleRequest {
        domain: Some("biosphere".into()),
        action: Some("compile_q42".into()),
        ..RuleRequest::default()
    });
    assert!(ok.allowed);
    let ingest = evaluate_rules(&RuleRequest {
        domain: Some("biosphere".into()),
        action: Some("ingest".into()),
        ..RuleRequest::default()
    });
    assert!(ingest.allowed);
}

#[test]
fn fiction_is_not_gated() {
    let ok = evaluate_rules(&RuleRequest {
        domain: Some("biosphere".into()),
        fiction: Some(true),
        action: Some("produce".into()),
        ..RuleRequest::default()
    });
    assert!(ok.allowed);
}

#[test]
fn branding_assets_are_nonempty() {
    assert_eq!(branding::APP_DISPLAY_NAME, "Webizen AI Synth");
    assert_eq!(branding::APP_BUNDLE_ID, "au.webizen.synth");
    assert!(!branding::ICON_32_PNG.is_empty());
    assert!(!branding::ICON_PNG.is_empty());
    assert!(!branding::EMBLEM_SVG.is_empty());
    assert!(branding::asset("icon-32.png").is_some());
}

#[test]
fn toolkit_identity_names_the_app() {
    branding::claim_toolkit_identity();
    assert_eq!(std::env::var("AETHER_APP_TITLE").unwrap(), "Webizen AI Synth");
    assert_eq!(
        std::env::var("AETHER_PRODUCT_NAME").unwrap(),
        "Webizen AI Synth"
    );
}

#[test]
fn snapshot_names_ecopunk() {
    let snap = snapshot();
    assert_eq!(snap["app"], "Webizen AI Synth");
    assert_eq!(snap["encyclopedia"], "ecopunk");
    assert_eq!(snap["schema"], "synth.operator-status/v1");
    assert_eq!(snap["update"]["auto_replace"], false);
    assert!(snap["update"]["github"].is_null());
    assert_eq!(
        snap["update"]["signing"]["public_key_hex"],
        update::RELEASE_PUBLIC_KEY_HEX.trim()
    );
    assert!(snap["jobs"].is_object());
    assert_eq!(snap["jobs"]["schema"], "synth.jobs/v1");
}
