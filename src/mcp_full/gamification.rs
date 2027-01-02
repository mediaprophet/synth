// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! MCP `AuthoringTool` definitions and fail-closed JSON dispatch handlers
//! exposing `synth-gamification` zero-float engines through `synth mcp` (`GAM-WP11`).

use std::collections::BTreeMap;

use qualia_mcp::authoring::{AuthoringTool, ToolError};
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{json, Value};
use synth_gamification::{
    arena_mechanics::{draw_stress_cards, evaluate_sealed_bid, pareto_bottleneck_axis_bps, SealedBidOffer, SealedBidOutcome},
    awards::{
        grant_steward_commendation, resolve_award_pack, AwardArchetype, AwardPack,
        CustomAwardDefinition, DuplicateIdPolicy, Qecp87SignaturePresence,
        StewardCommendationRequest, StewardSignatureVerifier, DISCOVERY_MAX_BONUS_PTS,
        LEAGUE_BONUS_MAX_BPS, MAX_COMBINED_BUNDLE_AWARD_PTS,
    },
    behavior_harness::{evaluate_behavioral_suite, BehavioralTestSuite},
    capability_audit::{audit_capability_utilization, CapabilityAuditInput, TaskCapabilityProfile},
    evidence_grounding::{evaluate_evidence_grounding, EvidenceGroundingInput, EvidenceVaultProfile},
    guidance_card::{evaluate_visual_similarity, VisualGuidanceCard, VisualSimilarityReport},
    league::{LeagueDomain, LeagueEntry, ProvenanceLeague},
    logic_analysis::{evaluate_logic_analysis, LogicAnalysisInput},
    model::{compute_rollup_completion_bps, is_seal_ready, load_mission_yaml, topological_order_objectives, validate_mission, Mission, ProductionObjective},
    scorecard::{compute_attempt_delta, evaluate_delivery_scorecard, human_view_summary, DeliveryScorecard, ScorecardEvaluationInput},
    scoring::{compute_core_score, ScoreInput},
    space_spectral_audit::{audit_standpoint_gate, check_standpoint_allowed, evaluate_illuminant_sweep, evaluate_space_spectral_audit, EmfEpistemicClass, IlluminantSample, ObserverStandpoint, SpectralRadianceProofBundle},
    sha256_hex, ActorKind, AwardTier, GamError, UnitTag,
};

pub const GAMIFICATION_TOOL_NAMES: &[&str] = &[
    "synth_mission_status", "synth_mission_score", "synth_awards_list",
    "synth_awards_grant_steward", "synth_league_standings", "synth_bench_fingerprint",
    "synth_bench_run", "synth_bench_compare", "synth_compare_guidance_card",
    "synth_verify_behaviors", "synth_project_scorecard", "synth_audit_capability_use",
    "synth_analyze_logic_scorecard", "synth_audit_evidence_grounding", "synth_audit_space_spectral",
];

struct FailClosedHostQecp87Verifier;

impl StewardSignatureVerifier for FailClosedHostQecp87Verifier {
    fn verify_qecp87(&self, _: &str, _: &str, _: &str) -> Result<Qecp87SignaturePresence, GamError> {
        Ok(Qecp87SignaturePresence { ed25519_present_and_valid: false, ml_dsa_87_present_and_valid: false })
    }
}

/// Map `synth_gamification::GamError` into structured fail-closed MCP `ToolError` codes.
pub fn gam_err_to_tool_error(err: GamError) -> ToolError {
    let code = match &err {
        GamError::HumanProtectionViolation(_) => "human_protection_violation",
        GamError::UnitConflationViolation(_) => "unit_conflation_violation",
        GamError::InvalidDigest(_) => "invalid_digest",
        GamError::CycleDetected(_) => "cycle_detected",
        GamError::WeightSumMismatch { .. } => "weight_sum_mismatch",
        GamError::MissingMandatoryMetric(_) => "missing_mandatory_metric",
        GamError::DivisionByZero => "division_by_zero",
        GamError::InvalidYaml(_) => "invalid_yaml",
        GamError::Io(_) => "io_error",
        GamError::Serialization(_) => "serialization_error",
        GamError::Invariant(_) => "invariant_violation",
    };
    ToolError::new(code, err.to_string())
}

fn open_schema(props: Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": props, "required": required, "additionalProperties": true })
}

fn parse_req<T: DeserializeOwned>(args: &Value, key: &str) -> Result<T, ToolError> {
    let raw = args.get(key).ok_or_else(|| ToolError::new("invalid_arguments", format!("missing required field '{key}'")))?;
    serde_json::from_value(raw.clone()).map_err(|e| ToolError::new("invalid_arguments", format!("invalid '{key}': {e}")))
}

fn parse_opt<T: DeserializeOwned>(args: &Value, key: &str) -> Result<Option<T>, ToolError> {
    args.get(key).filter(|v| !v.is_null()).map(|v| serde_json::from_value(v.clone())).transpose()
        .map_err(|e| ToolError::new("invalid_arguments", format!("invalid '{key}': {e}")))
}

fn parse_u128_default_zero(args: &Value, key: &str) -> Result<u128, ToolError> {
    match args.get(key) {
        None => Ok(0),
        Some(v) => serde_json::from_value::<u128>(v.clone())
            .map_err(|e| ToolError::new("invalid_arguments", format!("invalid '{key}': expected non-negative integer ({e})"))),
    }
}

fn push_lp_field(out: &mut Vec<u8>, label: &str, value: &str) {
    out.extend_from_slice(&(label.len() as u64).to_le_bytes());
    out.extend_from_slice(label.as_bytes());
    out.extend_from_slice(&(value.len() as u64).to_le_bytes());
    out.extend_from_slice(value.as_bytes());
}

fn to_json<T: Serialize>(val: &T) -> Result<Value, ToolError> {
    serde_json::to_value(val).map_err(|e| ToolError::new("serialization_error", e.to_string()))
}

fn collect_all_objectives(mission: &Mission) -> Vec<ProductionObjective> {
    let mut out = mission.objectives.clone();
    for scene in &mission.scenes {
        out.extend(scene.objectives.iter().cloned());
        for asset in &scene.assets { out.extend(asset.objectives.iter().cloned()); }
    }
    out
}

/// Shared summary of the 9 canonical award archetypes and integer bonus caps.
pub(crate) fn canonical_awards_summary() -> Value {
    let archetypes: Vec<Value> = [
        AwardArchetype::MetricThreshold, AwardArchetype::BundleCompletion, AwardArchetype::ComparativeDelta,
        AwardArchetype::StreakConsistency, AwardArchetype::CrossStageCraft, AwardArchetype::ProgressiveLadder,
        AwardArchetype::RestorationStewardship, AwardArchetype::StewardCommendation, AwardArchetype::DiscoveryExploration,
    ].into_iter().map(|a| json!({ "archetype": a, "curie": a.curie() })).collect();
    json!({
        "archetypes": archetypes,
        "tier_caps_pts": {
            "Bronze": AwardTier::Bronze.bonus_cap_pts(), "Silver": AwardTier::Silver.bonus_cap_pts(),
            "Gold": AwardTier::Gold.bonus_cap_pts(), "Platinum": AwardTier::Platinum.bonus_cap_pts(),
            "StewardOrCampaign": AwardTier::StewardOrCampaign.bonus_cap_pts(),
        },
        "max_combined_bundle_award_pts": MAX_COMBINED_BUNDLE_AWARD_PTS,
        "league_bonus_max_bps": LEAGUE_BONUS_MAX_BPS,
        "discovery_max_bonus_pts": DISCOVERY_MAX_BONUS_PTS,
    })
}

/// Return all 15 `AuthoringTool` definitions covering `GAM-WP11`.
pub fn gamification_authoring_tools() -> Vec<AuthoringTool> {
    let specs: [(&str, &str, Value); 15] = [
        ("synth_mission_status", "Validate a Mission DAG (yaml or mission), Kahn order, integer-bps rollup, and seal readiness.", open_schema(json!({"yaml":{"type":"string"},"mission":{"type":"object"}}), &[])),
        ("synth_mission_score", "Compute unified 3-layer integer-bps score with NaturalPerson immunity and ProductionPointUnit firewall.", open_schema(json!({"actor":{"type":"string"},"unit_tag":{"type":"string"},"base_points":{"type":"integer"}}), &["actor","unit_tag","base_points"])),
        ("synth_awards_list", "List the 9 canonical custom award archetypes, tier caps, or resolve a versioned AwardPack DAG.", open_schema(json!({"pack_id":{"type":"string"},"packs":{"type":"object"}}), &[])),
        ("synth_awards_grant_steward", "Validate and gate a QECP-87 natural-person StewardCommendation award (fail-closed without verified keyring).", open_schema(json!({"grant_id":{"type":"string"},"award":{"type":"object"},"steward_actor":{"type":"string"},"steward_did":{"type":"string"},"recipient_id":{"type":"string"}}), &["grant_id","award","unit_tag","steward_actor","steward_did","recipient_id","recipient_actor","rationale","qecp87_sig_hex","timestamp_unix"])),
        ("synth_league_standings", "Aggregate AI-only Provenance League standings across 7 domains / 7 indices (rejects NaturalPerson).", open_schema(json!({"entries":{"type":"array"},"domain":{"type":"string"},"base_weights_digest":{"type":"string"}}), &["entries"])),
        ("synth_bench_fingerprint", "Compute a deterministic lowercase SHA-256 benchmark environment fingerprint (zero floats).", open_schema(json!({"gpu_adapter_name":{"type":"string"},"gpu_backend":{"type":"string"},"viewport_px":{"type":"string"},"repo_shas":{"type":"string"}}), &[])),
        ("synth_bench_run", "Evaluate a bounded sealed-bid calibration contract (Rules 18a/18b) and optional stress-deck draw.", open_schema(json!({"offer":{"type":"object"},"par_tokens":{"type":"integer"},"cumulative_tokens":{"type":"integer"},"seed_sha256":{"type":"string"},"stress_draw_count":{"type":"integer"}}), &[])),
        ("synth_bench_compare", "Compute Pareto bottleneck axis bps and/or compare two sealed DeliveryScorecard attempts.", open_schema(json!({"axis_scores_bps":{"type":"array"},"previous_scorecard":{"type":"object"},"current_scorecard":{"type":"object"}}), &[])),
        ("synth_compare_guidance_card", "Evaluate a VisualSimilarityReport against a steward-locked VisualGuidanceCard (HACK-01).", open_schema(json!({"card":{"type":"object"},"report":{"type":"object"},"actor":{"type":"string"}}), &["card","report"])),
        ("synth_verify_behaviors", "Evaluate a deterministic B1-B15 behavioral simulation test suite and seal its proof bundle.", open_schema(json!({"bundle_id":{"type":"string"},"test_cases":{"type":"array"}}), &["bundle_id","objective_id","artifact_sha256","arena_id","arena_sha256","determinism_seed_hex","fixed_timestep_us","gravity_regime","actor_kind","claimed_complete","test_cases"])),
        ("synth_project_scorecard", "Evaluate a unified 3-layer DeliveryScorecard and emit non-punitive coaching summary for NaturalPerson.", open_schema(json!({"input":{"type":"object"},"previous_scorecard":{"type":"object"}}), &["input"])),
        ("synth_audit_capability_use", "Run Doc 15 Synth capability utilization auditor (HACK-03 dead-code spam, L0-L4 mastery).", open_schema(json!({"profile":{"type":"object"},"input":{"type":"object"}}), &["profile","input"])),
        ("synth_analyze_logic_scorecard", "Run the 12-engine formal logic analyzer (TargetBandFuzzy, SMT, LTL/CTL, Josang, Belnap, ATMS, NSGA-III).", open_schema(json!({"actor":{"type":"string"},"representation_mode":{"type":"string"}}), &["actor","representation_mode","fuzzy_bands","smt_proof","temporal_checks","opinions","max_uncertainty_bps","belnap_observations","atms_justifications","vaf_checks","deontic_gates","stit_checks","pareto_points"])),
        ("synth_audit_evidence_grounding", "Evaluate Doc 17 .q42 evidence vault binding, native-taxon ASP, Allen era overlap, and Rules 25a-25d / P7.", open_schema(json!({"profile":{"type":"object"},"input":{"type":"object"}}), &["profile","input"])),
        ("synth_audit_space_spectral", "Evaluate Doc 18 multi-gravity/vacuum SpectralRadianceProofBundle, VIS_ONLY standpoint firewall, or SPD sweep.", open_schema(json!({"mode":{"type":"string"},"actor":{"type":"string"},"bundle":{"type":"object"},"epistemic_class":{"type":"string"},"standpoint":{"type":"string"},"samples":{"type":"array"},"declared_emissive":{"type":"boolean"}}), &[])),
    ];
    specs.into_iter().map(|(n, d, s)| AuthoringTool { name: n.to_owned(), description: d.to_owned(), input_schema: s }).collect()
}

/// Dispatch any `GAM-WP11` MCP tool (accepting underscore or dotted aliases).
pub fn dispatch_gamification_tool(name: &str, args: &Value) -> Option<Result<Value, ToolError>> {
    let normalized = name.trim().to_ascii_lowercase().replace('.', "_");
    let res = match normalized.as_str() {
        "synth_mission_status" => handle_mission_status(args),
        "synth_mission_score" => serde_json::from_value::<ScoreInput>(args.clone())
            .map_err(|e| ToolError::new("invalid_arguments", format!("invalid ScoreInput: {e}")))
            .and_then(|i| compute_core_score(&i).map_err(gam_err_to_tool_error))
            .and_then(|b| to_json(&b)),
        "synth_awards_list" => handle_awards_list(args),
        "synth_awards_grant_steward" => handle_awards_grant_steward(args),
        "synth_league_standings" => handle_league_standings(args),
        "synth_bench_fingerprint" => handle_bench_fingerprint(args),
        "synth_bench_run" => handle_bench_run(args),
        "synth_bench_compare" => handle_bench_compare(args),
        "synth_compare_guidance_card" => handle_compare_guidance_card(args),
        "synth_verify_behaviors" => serde_json::from_value::<BehavioralTestSuite>(args.clone())
            .map_err(|e| ToolError::new("invalid_arguments", format!("invalid BehavioralTestSuite: {e}")))
            .and_then(|s| evaluate_behavioral_suite(&s).map_err(gam_err_to_tool_error))
            .and_then(|b| to_json(&b)),
        "synth_project_scorecard" => handle_project_scorecard(args),
        "synth_audit_capability_use" => (|| -> Result<Value, ToolError> {
            let p: TaskCapabilityProfile = parse_req(args, "profile")?;
            let i: CapabilityAuditInput = parse_req(args, "input")?;
            to_json(&audit_capability_utilization(&p, &i).map_err(gam_err_to_tool_error)?)
        })(),
        "synth_analyze_logic_scorecard" => serde_json::from_value::<LogicAnalysisInput>(args.clone())
            .map_err(|e| ToolError::new("invalid_arguments", format!("invalid LogicAnalysisInput: {e}")))
            .and_then(|i| evaluate_logic_analysis(&i).map_err(gam_err_to_tool_error))
            .and_then(|r| to_json(&r)),
        "synth_audit_evidence_grounding" => (|| -> Result<Value, ToolError> {
            let p: EvidenceVaultProfile = parse_req(args, "profile")?;
            let i: EvidenceGroundingInput = parse_req(args, "input")?;
            to_json(&evaluate_evidence_grounding(&p, &i).map_err(gam_err_to_tool_error)?)
        })(),
        "synth_audit_space_spectral" => handle_audit_space_spectral(args),
        _ => return None,
    };
    Some(res)
}

fn handle_mission_status(args: &Value) -> Result<Value, ToolError> {
    let mission: Mission = if let Some(yaml) = args.get("yaml").and_then(Value::as_str) {
        load_mission_yaml(yaml).map_err(gam_err_to_tool_error)?
    } else if args.get("mission").is_some() {
        let m: Mission = parse_req(args, "mission")?;
        validate_mission(&m).map_err(gam_err_to_tool_error)?;
        m
    } else {
        return Err(ToolError::new("invalid_arguments", "provide 'yaml' or 'mission'"));
    };
    let all = collect_all_objectives(&mission);
    let topo = topological_order_objectives(&all).map_err(gam_err_to_tool_error)?;
    let rollup = compute_rollup_completion_bps(&all).map_err(gam_err_to_tool_error)?;
    Ok(json!({ "mission_id": mission.id, "title": mission.title, "objective_count": all.len(), "topological_order": topo, "rollup_completion_bps": rollup, "seal_ready": is_seal_ready(&all) }))
}

fn handle_awards_list(args: &Value) -> Result<Value, ToolError> {
    if let (Some(pack_id), Some(packs_val)) = (args.get("pack_id").and_then(Value::as_str), args.get("packs")) {
        let registry: BTreeMap<String, AwardPack> = serde_json::from_value(packs_val.clone())
            .map_err(|e| ToolError::new("invalid_arguments", format!("invalid packs: {e}")))?;
        let r = resolve_award_pack(pack_id, &registry, DuplicateIdPolicy::FailClosed).map_err(gam_err_to_tool_error)?;
        return Ok(json!({ "root_pack_id": r.root_pack_id, "merge_order": r.merge_order, "awards": r.awards }));
    }
    Ok(canonical_awards_summary())
}

fn handle_awards_grant_steward(args: &Value) -> Result<Value, ToolError> {
    let req = StewardCommendationRequest {
        grant_id: parse_req(args, "grant_id")?, award: parse_req::<CustomAwardDefinition>(args, "award")?,
        unit_tag: parse_req::<UnitTag>(args, "unit_tag")?, steward_actor: parse_req::<ActorKind>(args, "steward_actor")?,
        steward_did: parse_req(args, "steward_did")?, recipient_id: parse_req(args, "recipient_id")?,
        recipient_actor: parse_req::<ActorKind>(args, "recipient_actor")?, rationale: parse_req(args, "rationale")?,
        supporting_artifact_sha256: parse_opt(args, "supporting_artifact_sha256")?,
        qecp87_sig_hex: parse_req(args, "qecp87_sig_hex")?, objective_base_points: parse_opt(args, "objective_base_points")?,
        prior_bundle_awarded_pts: parse_u128_default_zero(args, "prior_bundle_awarded_pts")?,
        prior_league_delta_bonus_pts: parse_u128_default_zero(args, "prior_league_delta_bonus_pts")?,
        timestamp_unix: parse_req(args, "timestamp_unix")?,
    };
    to_json(&grant_steward_commendation(&req, &FailClosedHostQecp87Verifier).map_err(gam_err_to_tool_error)?)
}

fn handle_league_standings(args: &Value) -> Result<Value, ToolError> {
    let entries: Vec<LeagueEntry> = parse_req(args, "entries")?;
    let mut league = ProvenanceLeague::new();
    let mut standings = Vec::with_capacity(entries.len());
    for entry in entries { standings.push(league.record_league_entry(entry).map_err(gam_err_to_tool_error)?); }
    if let Some(digest) = args.get("base_weights_digest").and_then(Value::as_str) {
        let domain: LeagueDomain = parse_req(args, "domain")?;
        return Ok(json!({ "standing": league.standing(digest, domain), "active_epoch_id": league.active_epoch_id() }));
    }
    Ok(json!({ "count": standings.len(), "standings": standings, "active_epoch_id": league.active_epoch_id() }))
}

fn handle_bench_fingerprint(args: &Value) -> Result<Value, ToolError> {
    let gpu = args.get("gpu_adapter_name").and_then(Value::as_str).unwrap_or("unspecified").trim();
    let backend = args.get("gpu_backend").and_then(Value::as_str).unwrap_or("unspecified").trim();
    let viewport = args.get("viewport_px").and_then(Value::as_str).unwrap_or("1280x720").trim();
    let repo_shas = args.get("repo_shas").and_then(Value::as_str).unwrap_or("local").trim();
    let mut canonical = b"synth-bench-fp/v1\0".to_vec();
    push_lp_field(&mut canonical, "os", std::env::consts::OS);
    push_lp_field(&mut canonical, "arch", std::env::consts::ARCH);
    push_lp_field(&mut canonical, "gpu", gpu);
    push_lp_field(&mut canonical, "backend", backend);
    push_lp_field(&mut canonical, "viewport", viewport);
    push_lp_field(&mut canonical, "shas", repo_shas);
    Ok(json!({ "schema": "synth.bench-fingerprint/v1", "os": std::env::consts::OS, "arch": std::env::consts::ARCH, "gpu_adapter_name": gpu, "gpu_backend": backend, "viewport_px": viewport, "repo_shas": repo_shas, "fingerprint_sha256": sha256_hex(&canonical) }))
}

fn handle_bench_run(args: &Value) -> Result<Value, ToolError> {
    let mut out = serde_json::Map::new();
    if args.get("offer").is_some() {
        let offer: SealedBidOffer = parse_req(args, "offer")?;
        let par: u128 = parse_req(args, "par_tokens")?;
        let cum: u128 = parse_req(args, "cumulative_tokens")?;
        let outcome = parse_opt::<SealedBidOutcome>(args, "outcome")?.unwrap_or(SealedBidOutcome::Verified);
        let eval = evaluate_sealed_bid(&offer, par, cum, args.get("claimed_complete").and_then(Value::as_bool).unwrap_or(true), args.get("steward_directed_revision").and_then(Value::as_bool).unwrap_or(false), outcome).map_err(gam_err_to_tool_error)?;
        out.insert("sealed_bid".into(), to_json(&eval)?);
    }
    if let Some(seed) = args.get("seed_sha256").and_then(Value::as_str) {
        let count = args.get("stress_draw_count").and_then(Value::as_u64).unwrap_or(2) as usize;
        out.insert("stress_cards".into(), to_json(&draw_stress_cards(seed, count).map_err(gam_err_to_tool_error)?)?);
    }
    if out.is_empty() { return Err(ToolError::new("invalid_arguments", "provide 'offer' and/or 'seed_sha256'")); }
    Ok(Value::Object(out))
}

fn handle_bench_compare(args: &Value) -> Result<Value, ToolError> {
    let mut out = serde_json::Map::new();
    if args.get("axis_scores_bps").is_some() {
        let scores: Vec<u64> = parse_req(args, "axis_scores_bps")?;
        out.insert("pareto_bottleneck_axis_bps".into(), json!(pareto_bottleneck_axis_bps(&scores).map_err(gam_err_to_tool_error)?));
    }
    if args.get("previous_scorecard").is_some() || args.get("current_scorecard").is_some() {
        let prev: DeliveryScorecard = parse_req(args, "previous_scorecard")?;
        let curr: DeliveryScorecard = parse_req(args, "current_scorecard")?;
        out.insert("attempt_delta".into(), to_json(&compute_attempt_delta(&prev, &curr))?);
    }
    if out.is_empty() { return Err(ToolError::new("invalid_arguments", "provide 'axis_scores_bps' and/or scorecard pair")); }
    Ok(Value::Object(out))
}

fn handle_compare_guidance_card(args: &Value) -> Result<Value, ToolError> {
    let card: VisualGuidanceCard = parse_req(args, "card")?;
    let report: VisualSimilarityReport = parse_req(args, "report")?;
    let actor = parse_opt::<ActorKind>(args, "actor")?.unwrap_or(ActorKind::ModelProcessAgent);
    let verdict = evaluate_visual_similarity(&card, &report).map_err(gam_err_to_tool_error)?;
    let violations = verdict.violation_classes_for(actor);
    Ok(json!({ "verdict": verdict, "actor": actor, "violations": violations }))
}

fn handle_project_scorecard(args: &Value) -> Result<Value, ToolError> {
    let input: ScorecardEvaluationInput = parse_req(args, "input")?;
    let prev: Option<DeliveryScorecard> = parse_opt(args, "previous_scorecard")?;
    let sc = evaluate_delivery_scorecard(&input, prev.as_ref()).map_err(gam_err_to_tool_error)?;
    let coaching = (!sc.actor_kind.is_slashable()).then(|| human_view_summary(&sc));
    Ok(json!({ "scorecard": sc, "human_coaching_summary": coaching }))
}

fn handle_audit_space_spectral(args: &Value) -> Result<Value, ToolError> {
    match args.get("mode").and_then(Value::as_str).unwrap_or("bundle") {
        "standpoint_gate" => {
            let ep: EmfEpistemicClass = parse_req(args, "epistemic_class")?;
            let sp: ObserverStandpoint = parse_req(args, "standpoint")?;
            if !args.get("return_verdict").and_then(Value::as_bool).unwrap_or(false) {
                check_standpoint_allowed(ep, sp).map_err(gam_err_to_tool_error)?;
            }
            let actor = parse_opt::<ActorKind>(args, "actor")?.unwrap_or(ActorKind::ModelProcessAgent);
            to_json(&audit_standpoint_gate(actor, ep, sp))
        }
        "illuminant_sweep" => {
            let samples: Vec<IlluminantSample> = parse_req(args, "samples")?;
            let emissive = args.get("declared_emissive").and_then(Value::as_bool).unwrap_or(false);
            to_json(&evaluate_illuminant_sweep(&samples, emissive))
        }
        "bundle" => to_json(&evaluate_space_spectral_audit(parse_req(args, "actor")?, &parse_req::<SpectralRadianceProofBundle>(args, "bundle")?).map_err(gam_err_to_tool_error)?),
        other => Err(ToolError::new("invalid_arguments", format!("unknown space_spectral mode '{other}'"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp_full::{comprehensive_protocol_limits, tool_trace, StandaloneSynthMcp};
    use qualia_mcp::authoring::AuthoringBackend;

    const SHA_A: &str = "1111111111111111111111111111111111111111111111111111111111111111";
    const SHA_B: &str = "2222222222222222222222222222222222222222222222222222222222222222";

    fn league_entry(actor: &str) -> Value {
        json!({ "attempt_id": "att-1", "actor": actor, "model_id": "builder-v1", "base_weights_digest": SHA_A, "prompt_sha256": SHA_B, "domain": "GeometryHolo", "epoch_id": "ep-1", "is_substantive": true, "net_score_pts": 1000, "total_tokens": 10000, "energy": { "MeasuredMilliJoules": 500 }, "violations": [], "indices": { "first_pass_accuracy_bps": 9000, "spec_adherence_bps": 9000, "optimisation_efficiency_bps": 8500, "verification_survival_bps": 9500, "remediation_economy_bps": 9000, "provenance_integrity_bps": 10000, "capability_mastery_bps": 9000 } })
    }

    #[test]
    fn catalogue_registers_all_15_tools_within_protocol_limits() {
        let tools = gamification_authoring_tools();
        assert_eq!(tools.len(), 15);
        let all = StandaloneSynthMcp::default().tools();
        assert!(all.len() <= comprehensive_protocol_limits().max_tools, "registered {} > max_tools {}", all.len(), comprehensive_protocol_limits().max_tools);
        for name in GAMIFICATION_TOOL_NAMES {
            assert!(!name.contains('.'));
            assert!(tools.iter().any(|t| t.name == *name));
            assert!(all.iter().any(|t| t.name == *name));
        }
    }

    #[test]
    fn valid_dispatch_dotted_aliases_and_tool_trace_recording() {
        let mut mcp = StandaloneSynthMcp::default();
        assert_eq!(mcp.call("synth.find", json!({"q": "xpbd"})).unwrap()["schema"], "synth.find/v1");
        let awards = mcp.call("synth.awards.list", json!({})).unwrap();
        assert_eq!(awards["archetypes"].as_array().unwrap().len(), 9);
        assert_eq!(awards["max_combined_bundle_award_pts"], 500);
        assert_eq!(mcp.call("synth_bench_fingerprint", json!({"gpu_adapter_name": "RX7900"})).unwrap()["fingerprint_sha256"].as_str().unwrap().len(), 64);
        assert_eq!(mcp.call("synth_mission_status", json!({"yaml": "id: m1\ntitle: T\nobjectives:\n  - id: o1\n    stage: Discover\n    weight_bps: 10000\n    base_points: 100\n    completion_bps: 10000\n    verified: true\n"})).unwrap()["seal_ready"], true);
        let score = mcp.call("synth_mission_score", json!({"actor": "NaturalPerson", "unit_tag": "ProductionPointUnit", "base_points": 500, "quality_mult_bps": 10000, "capability_grade_cap_bps": null, "efficiency_ratio_bps": 10000, "capped_bonus_pts": 40, "slash_events": [{"event_id": "se1", "attempt_id": "att1", "actor": "NaturalPerson", "violation_class": "ShaderBypass", "root_cause_key": "rc1", "raw_penalty_pts": 100, "quarantine_severe": false, "evidence_digest_sha256": SHA_A}]})).unwrap();
        assert_eq!(score["progress_pts"], 540);
        assert_eq!(score["slash_summary"]["total_penalty_pts"], 0);
        assert_eq!(score["slash_summary"]["rejected_human_slash_attempts"], 1);
        assert_eq!(mcp.call("synth_bench_run", json!({"seed_sha256": SHA_A, "stress_draw_count": 2})).unwrap()["stress_cards"].as_array().unwrap().len(), 2);
        assert_eq!(mcp.call("synth_bench_compare", json!({"axis_scores_bps": [9000, 7200, 8800]})).unwrap()["pareto_bottleneck_axis_bps"], 7200);
        let events = mcp.tool_trace_events();
        assert_eq!(events.len(), 7);
        assert!(tool_trace::verify_chain(events).is_ok());
        assert!(events[0].is_diagnostic_call && !events[0].discovery_hits.is_empty());
    }

    #[test]
    fn fail_closed_rejections_and_mr301_tool_trace_guards() {
        let mut mcp = StandaloneSynthMcp::default();
        assert_eq!(mcp.call("synth_mission_score", json!({"actor": "ModelProcessAgent", "unit_tag": "FiduciarySettlementUnit", "base_points": 100, "quality_mult_bps": 10000, "capability_grade_cap_bps": null, "efficiency_ratio_bps": 10000, "capped_bonus_pts": 0, "slash_events": []})).unwrap_err().code, "unit_conflation_violation");
        assert_eq!(mcp.call("synth_league_standings", json!({"entries": [league_entry("NaturalPerson")]})).unwrap_err().code, "human_protection_violation");
        assert_eq!(mcp.call("synth_league_standings", json!({"entries": [league_entry("ModelProcessAgent")]})).unwrap()["count"], 1);
        let vis_err = mcp.call("synth_audit_space_spectral", json!({"mode": "standpoint_gate", "epistemic_class": "VIS_ONLY", "standpoint": "LwirThermal"})).unwrap_err();
        assert_eq!(vis_err.code, "invariant_violation");
        assert!(vis_err.message.contains("VIS_ONLY_NON_VISIBLE_STANDPOINT_REJECTED"));
        assert_eq!(mcp.call("synth_audit_space_spectral", json!({"mode": "standpoint_gate", "epistemic_class": "VIS_ONLY", "standpoint": "HumanPhotopicD65"})).unwrap()["passed"], true);
        assert_eq!(mcp.call("synth_bench_run", json!({"seed_sha256": "BAD_HEX"})).unwrap_err().code, "invalid_digest");
        assert_eq!(mcp.call("synth_mission_status", json!({"yaml": "id: c\nobjectives:\n  - id: a\n    stage: Discover\n    weight_bps: 5000\n    base_points: 50\n    depends_on: [b]\n  - id: b\n    stage: Plan\n    weight_bps: 5000\n    base_points: 50\n    depends_on: [a]\n"})).unwrap_err().code, "cycle_detected");
        for t in ["synth_awards_grant_steward", "synth_audit_capability_use", "synth_analyze_logic_scorecard", "synth_audit_evidence_grounding", "synth_project_scorecard", "synth_compare_guidance_card", "synth_verify_behaviors"] {
            assert_eq!(mcp.call(t, json!({})).unwrap_err().code, "invalid_arguments", "expected invalid_arguments for {t}");
        }
        // M-R3-01: dot normalization + 4 Round-2 authoring tools + discovery aliases.
        for h in ["synth.produce.present", "synth.compile.q42", "synth.convert.3d", "synth.colab", "synth.qprod", "synth.cook.dag", "synth.upgrade.assets", "synth.h6.master.export", "synth.burst.offload", "synth.auto.realism", "synth_hero_materials", "synth.hero.materials", "synth_build_cotter_watercourse", "synth.build.cotter.watercourse", "synth_story_burst", "synth_story_assemble", "synth_story_init", "synth_story_script"] {
            assert!(tool_trace::is_authoring_host_call(h), "missing authoring host: {h}");
        }
        for d in ["synth.find", "synth.operations", "synth.ontology.morphisms", "synth.capabilities"] {
            assert!(tool_trace::is_discovery_tool(d), "missing discovery alias: {d}");
        }
        let mut rec = tool_trace::ToolTraceRecorder::new("sess-mr301");
        rec.record(tool_trace::ToolTraceEventInput { timestamp_unix_ms: 1, tool_name: "synth.produce.present".into(), host_kind: "synth_mcp".into(), is_diagnostic_call: true, schema_valid: true, input_origin_sha256: SHA_A.into(), output_handle_ids: vec![], discovery_query: Some("manifold".into()), discovery_hits: vec!["compile_10d_pbr".into()] }).unwrap();
        rec.record(tool_trace::ToolTraceEventInput { timestamp_unix_ms: 2, tool_name: "synth.find".into(), host_kind: "synth_mcp".into(), is_diagnostic_call: true, schema_valid: true, input_origin_sha256: SHA_B.into(), output_handle_ids: vec![], discovery_query: Some("manifold".into()), discovery_hits: vec!["compile_10d_pbr".into()] }).unwrap();
        assert_eq!(tool_trace::compute_discovery_hit_overlap(rec.events(), &["compile_10d_pbr"]), 0);
    }

    #[test]
    fn steward_prior_counters_strict_u128_and_fingerprint_no_collision() {
        let mut mcp = StandaloneSynthMcp::default();
        let fp1 = mcp.call("synth_bench_fingerprint", json!({"gpu_adapter_name": "a|backend=x", "gpu_backend": "y"})).unwrap();
        let fp2 = mcp.call("synth_bench_fingerprint", json!({"gpu_adapter_name": "a", "gpu_backend": "x|backend=y"})).unwrap();
        assert_ne!(fp1["fingerprint_sha256"], fp2["fingerprint_sha256"]);

        let base_award = json!({
            "id": "sc-1", "title": "Steward", "description": "desc", "archetype": "StewardCommendation",
            "recipient_kind": "NaturalPerson", "rarity_tier": "StewardOrCampaign", "scope": "ProjectWide",
            "unit_tag": "ProductionPointUnit", "bonus_points": 50, "repeatable": false,
            "revocable_on_regression": false, "authored_by_did": "did:qi:s",
            "criteria": {"require_verified_proof_bundle": true, "require_human_steward_signature": true}
        });
        let base_req = |extra: Option<(&str, Value)>| {
            let mut v = json!({
                "grant_id": "g1", "award": base_award, "unit_tag": "ProductionPointUnit",
                "steward_actor": "NaturalPerson", "steward_did": "did:qi:alice",
                "recipient_id": "did:qi:bob", "recipient_actor": "NaturalPerson",
                "rationale": "rigor", "qecp87_sig_hex": "deadbeef", "timestamp_unix": 1_800_000_000u64
            });
            if let Some((k, val)) = extra { v.as_object_mut().unwrap().insert(k.to_owned(), val); }
            v
        };
        for field in ["prior_bundle_awarded_pts", "prior_league_delta_bonus_pts"] {
            let overflow: Value = serde_json::from_str("340282366920938463463374607431768211456").unwrap();
            for bad in [json!("10"), json!(-1), json!(1.5), Value::Null, overflow] {
                let err = mcp.call("synth_awards_grant_steward", base_req(Some((field, bad.clone())))).unwrap_err();
                assert_eq!(err.code, "invalid_arguments", "{field}={bad} got {err:?}");
                assert!(err.message.contains(field));
            }
        }
        // Absent optional prior counters default to 0 and pass parsing (blocked downstream by fail-closed QECP-87 verifier).
        let absent_err = mcp.call("synth_awards_grant_steward", base_req(None)).unwrap_err();
        assert_eq!(absent_err.code, "invariant_violation");
        let valid_err = mcp.call("synth_awards_grant_steward", base_req(Some(("prior_bundle_awarded_pts", json!(25))))).unwrap_err();
        assert_eq!(valid_err.code, "invariant_violation");
    }
}
