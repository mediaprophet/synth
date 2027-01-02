// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! CLI router for `synth gamification|mission|score|awards|league|bench|project|referee|audit-evidence|space-spectral`
//! (`GAM-WP11`). Zero floating-point arithmetic is permitted in any command handler.

use std::fs;
use std::path::Path;

use serde_json::{json, Value};
use synth_gamification::{
    arena_mechanics::{draw_stress_cards, evaluate_sealed_bid, pareto_bottleneck_axis_bps},
    awards::{AwardArchetype, DISCOVERY_MAX_BONUS_PTS, LEAGUE_BONUS_MAX_BPS, MAX_COMBINED_BUNDLE_AWARD_PTS},
    behavior_harness::evaluate_behavioral_suite,
    capability_audit::audit_capability_utilization,
    evidence_grounding::evaluate_evidence_grounding,
    guidance_card::evaluate_visual_similarity,
    league::ProvenanceLeague,
    logic_analysis::evaluate_logic_analysis,
    model::{compute_rollup_completion_bps, is_seal_ready, load_mission_yaml, topological_order_objectives},
    scorecard::{compute_attempt_delta, evaluate_delivery_scorecard, human_view_summary},
    scoring::compute_core_score,
    space_spectral_audit::{check_standpoint_allowed, evaluate_illuminant_sweep, evaluate_space_spectral_audit, IlluminantSample},
    sha256_hex, AwardTier,
};

const HELP_TEXT: &str = "\
Synth Gamification & Referee CLI (zero-float integer/bps):
  mission <status> <FILE.yaml>              Validate Mission DAG, Kahn order, rollup bps & seal readiness
  score <FILE.json>                         Compute unified 3-layer integer-bps score breakdown
  awards [list]                             List 9 award archetypes, tier caps & bundle/league ceilings
  league <FILE.json>                        Aggregate AI-only Provenance League standings (rejects NaturalPerson)
  bench <fingerprint|run|compare> [FILE]    Benchmark fingerprint, sealed-bid/stress-deck, or Pareto compare
  project <FILE.json>                       Evaluate unified 3-layer DeliveryScorecard & coaching view
  referee <guidance|behaviors|capability|logic|evidence|space-spectral> <FILE.json>
  audit-evidence <FILE.json>                Alias for `referee evidence <FILE.json>`
  space-spectral <FILE.json>                Alias for `referee space-spectral <FILE.json>`
";

/// Entry point invoked by `src/cli/mod.rs` for gamification commands.
pub fn run_gamification_cli(args: &[String]) -> Result<(), String> {
    let val = execute_gamification_cli(args)?;
    if let Some(help) = val.get("help").and_then(Value::as_str) {
        println!("{help}");
    } else {
        let rendered = serde_json::to_string_pretty(&val).map_err(|e| e.to_string())?;
        println!("{rendered}");
    }
    Ok(())
}

/// Pure, testable execution helper returning structured JSON output.
pub fn execute_gamification_cli(args: &[String]) -> Result<Value, String> {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Ok(json!({ "help": HELP_TEXT }));
    }
    let slice = if args[0] == "gamification" { &args[1..] } else { args };
    if slice.is_empty() || slice[0] == "--help" || slice[0] == "-h" {
        return Ok(json!({ "help": HELP_TEXT }));
    }
    let cmd = slice[0].as_str();
    let rest = &slice[1..];
    match cmd {
        "mission" => cmd_mission(rest),
        "score" => cmd_score(rest),
        "awards" => cmd_awards(rest),
        "league" => cmd_league(rest),
        "bench" => cmd_bench(rest),
        "project" => cmd_project(rest),
        "referee" => cmd_referee(rest),
        "audit-evidence" => cmd_evidence(rest),
        "space-spectral" => cmd_space_spectral(rest),
        other => Err(format!("unknown gamification command '{other}'. Run `synth gamification --help`")),
    }
}

fn read_json_file(path: &str) -> Result<Value, String> {
    let text = fs::read_to_string(Path::new(path))
        .map_err(|e| format!("failed to read '{path}': {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("invalid JSON in '{path}': {e}"))
}

fn require_arg<'a>(args: &'a [String], idx: usize, usage: &str) -> Result<&'a str, String> {
    args.get(idx)
        .map(String::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("Usage: {usage}"))
}

fn parse_req_u128(raw: &Value, key: &str) -> Result<u128, String> {
    let v = raw.get(key).ok_or_else(|| format!("missing required field '{key}'"))?;
    serde_json::from_value::<u128>(v.clone())
        .map_err(|e| format!("invalid '{key}': expected non-negative integer ({e})"))
}

fn push_lp_field(out: &mut Vec<u8>, label: &str, value: &str) {
    out.extend_from_slice(&(label.len() as u64).to_le_bytes());
    out.extend_from_slice(label.as_bytes());
    out.extend_from_slice(&(value.len() as u64).to_le_bytes());
    out.extend_from_slice(value.as_bytes());
}

fn cmd_mission(args: &[String]) -> Result<Value, String> {
    let (sub, file) = match args {
        [f] => ("status", f.as_str()),
        [s, f] => (s.as_str(), f.as_str()),
        _ => return Err("Usage: synth mission status <MISSION.q42.yaml>".to_owned()),
    };
    if sub != "status" {
        return Err(format!("unknown mission subcommand '{sub}' (expected status)"));
    }
    let yaml = fs::read_to_string(Path::new(file))
        .map_err(|e| format!("failed to read '{file}': {e}"))?;
    let mission = load_mission_yaml(&yaml).map_err(|e| e.to_string())?;
    let mut all_objectives = mission.objectives.clone();
    for scene in &mission.scenes {
        all_objectives.extend(scene.objectives.iter().cloned());
        for asset in &scene.assets {
            all_objectives.extend(asset.objectives.iter().cloned());
        }
    }
    let order = topological_order_objectives(&all_objectives).map_err(|e| e.to_string())?;
    let rollup_bps = compute_rollup_completion_bps(&all_objectives).map_err(|e| e.to_string())?;
    let seal_ready = is_seal_ready(&all_objectives);
    Ok(json!({
        "mission_id": mission.id,
        "title": mission.title,
        "objective_count": all_objectives.len(),
        "topological_order": order,
        "rollup_completion_bps": rollup_bps,
        "seal_ready": seal_ready,
    }))
}

fn cmd_score(args: &[String]) -> Result<Value, String> {
    let path = require_arg(args, 0, "synth score <SCORE_INPUT.json>")?;
    let input = serde_json::from_value(read_json_file(path)?).map_err(|e| e.to_string())?;
    let breakdown = compute_core_score(&input).map_err(|e| e.to_string())?;
    serde_json::to_value(breakdown).map_err(|e| e.to_string())
}

fn cmd_awards(args: &[String]) -> Result<Value, String> {
    if let Some(sub) = args.first() {
        if sub != "list" {
            return Err(format!("unknown awards subcommand '{sub}' (expected list)"));
        }
    }
    let archetypes: Vec<Value> = [
        AwardArchetype::MetricThreshold,
        AwardArchetype::BundleCompletion,
        AwardArchetype::ComparativeDelta,
        AwardArchetype::StreakConsistency,
        AwardArchetype::CrossStageCraft,
        AwardArchetype::ProgressiveLadder,
        AwardArchetype::RestorationStewardship,
        AwardArchetype::StewardCommendation,
        AwardArchetype::DiscoveryExploration,
    ]
    .into_iter()
    .map(|a| json!({ "archetype": a, "curie": a.curie() }))
    .collect();
    Ok(json!({
        "archetypes": archetypes,
        "tier_caps_pts": {
            "Bronze": AwardTier::Bronze.bonus_cap_pts(),
            "Silver": AwardTier::Silver.bonus_cap_pts(),
            "Gold": AwardTier::Gold.bonus_cap_pts(),
            "Platinum": AwardTier::Platinum.bonus_cap_pts(),
            "StewardOrCampaign": AwardTier::StewardOrCampaign.bonus_cap_pts(),
        },
        "max_combined_bundle_award_pts": MAX_COMBINED_BUNDLE_AWARD_PTS,
        "league_bonus_max_bps": LEAGUE_BONUS_MAX_BPS,
        "discovery_max_bonus_pts": DISCOVERY_MAX_BONUS_PTS,
    }))
}

fn cmd_league(args: &[String]) -> Result<Value, String> {
    let path = require_arg(args, 0, "synth league <ENTRIES.json>")?;
    let raw = read_json_file(path)?;
    let entries_val = raw.get("entries").unwrap_or(&raw);
    let entries: Vec<synth_gamification::league::LeagueEntry> =
        serde_json::from_value(entries_val.clone()).map_err(|e| e.to_string())?;
    let mut league = ProvenanceLeague::new();
    let mut standings = Vec::with_capacity(entries.len());
    for entry in entries {
        standings.push(league.record_league_entry(entry).map_err(|e| e.to_string())?);
    }
    Ok(json!({ "count": standings.len(), "standings": standings }))
}

fn cmd_bench(args: &[String]) -> Result<Value, String> {
    let sub = require_arg(args, 0, "synth bench <fingerprint|run|compare> [FILE.json]")?;
    match sub {
        "fingerprint" => {
            let gpu = args.get(1).map(String::as_str).unwrap_or("unspecified");
            let mut canonical = b"synth-bench-fp/v1\0".to_vec();
            push_lp_field(&mut canonical, "os", std::env::consts::OS);
            push_lp_field(&mut canonical, "arch", std::env::consts::ARCH);
            push_lp_field(&mut canonical, "gpu", gpu);
            Ok(json!({
                "schema": "synth.bench-fingerprint/v1",
                "os": std::env::consts::OS,
                "arch": std::env::consts::ARCH,
                "gpu": gpu,
                "fingerprint_sha256": sha256_hex(&canonical),
            }))
        }
        "run" => {
            let path = require_arg(args, 1, "synth bench run <BENCH_RUN.json>")?;
            let raw = read_json_file(path)?;
            let mut out = serde_json::Map::new();
            if let Some(offer_val) = raw.get("offer") {
                let offer = serde_json::from_value(offer_val.clone()).map_err(|e| e.to_string())?;
                let par = parse_req_u128(&raw, "par_tokens")?;
                let cum = parse_req_u128(&raw, "cumulative_tokens")?;
                let claimed = raw.get("claimed_complete").and_then(Value::as_bool).unwrap_or(true);
                let directed = raw.get("steward_directed_revision").and_then(Value::as_bool).unwrap_or(false);
                let outcome = match raw.get("outcome") {
                    Some(v) => serde_json::from_value(v.clone()).map_err(|e| e.to_string())?,
                    None => synth_gamification::arena_mechanics::SealedBidOutcome::Verified,
                };
                let eval = evaluate_sealed_bid(&offer, par, cum, claimed, directed, outcome)
                    .map_err(|e| e.to_string())?;
                out.insert("sealed_bid".into(), serde_json::to_value(eval).map_err(|e| e.to_string())?);
            }
            if let Some(seed) = raw.get("seed_sha256").and_then(Value::as_str) {
                let count = raw.get("stress_draw_count").and_then(Value::as_u64).unwrap_or(2) as usize;
                let cards = draw_stress_cards(seed, count).map_err(|e| e.to_string())?;
                out.insert("stress_cards".into(), serde_json::to_value(cards).map_err(|e| e.to_string())?);
            }
            if out.is_empty() {
                return Err("bench run JSON must contain 'offer' and/or 'seed_sha256'".to_owned());
            }
            Ok(Value::Object(out))
        }
        "compare" => {
            let path = require_arg(args, 1, "synth bench compare <COMPARE.json>")?;
            let raw = read_json_file(path)?;
            let mut out = serde_json::Map::new();
            if let Some(scores_val) = raw.get("axis_scores_bps") {
                let scores: Vec<u64> = serde_json::from_value(scores_val.clone()).map_err(|e| e.to_string())?;
                out.insert("pareto_bottleneck_axis_bps".into(), json!(pareto_bottleneck_axis_bps(&scores).map_err(|e| e.to_string())?));
            }
            if let (Some(pv), Some(cv)) = (raw.get("previous_scorecard"), raw.get("current_scorecard")) {
                let prev = serde_json::from_value(pv.clone()).map_err(|e| e.to_string())?;
                let curr = serde_json::from_value(cv.clone()).map_err(|e| e.to_string())?;
                out.insert("attempt_delta".into(), serde_json::to_value(compute_attempt_delta(&prev, &curr)).map_err(|e| e.to_string())?);
            }
            if out.is_empty() {
                return Err("bench compare JSON must contain 'axis_scores_bps' and/or scorecard pair".to_owned());
            }
            Ok(Value::Object(out))
        }
        other => Err(format!("unknown bench subcommand '{other}' (expected fingerprint|run|compare)")),
    }
}

fn cmd_project(args: &[String]) -> Result<Value, String> {
    let path = require_arg(args, 0, "synth project <SCORECARD_INPUT.json>")?;
    let raw = read_json_file(path)?;
    let input_val = raw.get("input").unwrap_or(&raw);
    let input = serde_json::from_value(input_val.clone()).map_err(|e| e.to_string())?;
    let prev: Option<synth_gamification::scorecard::DeliveryScorecard> = raw
        .get("previous_scorecard")
        .filter(|v| !v.is_null())
        .map(|v| serde_json::from_value(v.clone()))
        .transpose()
        .map_err(|e| e.to_string())?;
    let sc = evaluate_delivery_scorecard(&input, prev.as_ref()).map_err(|e| e.to_string())?;
    let coaching = (!sc.actor_kind.is_slashable()).then(|| human_view_summary(&sc));
    Ok(json!({ "scorecard": sc, "human_coaching_summary": coaching }))
}

fn cmd_referee(args: &[String]) -> Result<Value, String> {
    let sub = require_arg(
        args,
        0,
        "synth referee <guidance|behaviors|capability|logic|evidence|space-spectral> <FILE.json>",
    )?;
    let rest = &args[1..];
    match sub {
        "guidance" => {
            let raw = read_json_file(require_arg(rest, 0, "synth referee guidance <FILE.json>")?)?;
            let card = serde_json::from_value(raw.get("card").cloned().unwrap_or(Value::Null)).map_err(|e| e.to_string())?;
            let report = serde_json::from_value(raw.get("report").cloned().unwrap_or(Value::Null)).map_err(|e| e.to_string())?;
            serde_json::to_value(evaluate_visual_similarity(&card, &report).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
        }
        "behaviors" => {
            let raw = read_json_file(require_arg(rest, 0, "synth referee behaviors <FILE.json>")?)?;
            let suite = serde_json::from_value(raw).map_err(|e| e.to_string())?;
            serde_json::to_value(evaluate_behavioral_suite(&suite).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
        }
        "capability" => {
            let raw = read_json_file(require_arg(rest, 0, "synth referee capability <FILE.json>")?)?;
            let profile = serde_json::from_value(raw.get("profile").cloned().unwrap_or(Value::Null)).map_err(|e| e.to_string())?;
            let input = serde_json::from_value(raw.get("input").cloned().unwrap_or(Value::Null)).map_err(|e| e.to_string())?;
            serde_json::to_value(audit_capability_utilization(&profile, &input).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
        }
        "logic" => {
            let raw = read_json_file(require_arg(rest, 0, "synth referee logic <FILE.json>")?)?;
            let input = serde_json::from_value(raw).map_err(|e| e.to_string())?;
            serde_json::to_value(evaluate_logic_analysis(&input).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
        }
        "evidence" => cmd_evidence(rest),
        "space-spectral" => cmd_space_spectral(rest),
        other => Err(format!("unknown referee subcommand '{other}'")),
    }
}

fn cmd_evidence(args: &[String]) -> Result<Value, String> {
    let raw = read_json_file(require_arg(args, 0, "synth audit-evidence <FILE.json>")?)?;
    let profile = serde_json::from_value(raw.get("profile").cloned().unwrap_or(Value::Null)).map_err(|e| e.to_string())?;
    let input = serde_json::from_value(raw.get("input").cloned().unwrap_or(Value::Null)).map_err(|e| e.to_string())?;
    serde_json::to_value(evaluate_evidence_grounding(&profile, &input).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

fn cmd_space_spectral(args: &[String]) -> Result<Value, String> {
    let raw = read_json_file(require_arg(args, 0, "synth space-spectral <FILE.json>")?)?;
    let mode = match raw.get("mode") {
        None | Some(Value::Null) => "bundle",
        Some(v) => v.as_str().ok_or_else(|| "invalid 'mode': expected string".to_owned())?,
    };
    match mode {
        "standpoint_gate" => {
            let ep = serde_json::from_value(raw.get("epistemic_class").cloned().unwrap_or(Value::Null)).map_err(|e| e.to_string())?;
            let sp = serde_json::from_value(raw.get("standpoint").cloned().unwrap_or(Value::Null)).map_err(|e| e.to_string())?;
            check_standpoint_allowed(ep, sp).map_err(|e| e.to_string())?;
            Ok(json!({ "passed": true, "epistemic_class": ep, "standpoint": sp }))
        }
        "illuminant_sweep" => {
            let samples_val = raw.get("samples").ok_or_else(|| "missing required field 'samples'".to_owned())?;
            let samples: Vec<IlluminantSample> =
                serde_json::from_value(samples_val.clone()).map_err(|e| format!("invalid 'samples': {e}"))?;
            let emissive = match raw.get("declared_emissive") {
                None => false,
                Some(v) => v.as_bool().ok_or_else(|| "invalid 'declared_emissive': expected boolean".to_owned())?,
            };
            serde_json::to_value(evaluate_illuminant_sweep(&samples, emissive)).map_err(|e| e.to_string())
        }
        "bundle" => {
            let actor = serde_json::from_value(raw.get("actor").cloned().unwrap_or(Value::Null)).map_err(|e| e.to_string())?;
            let bundle = serde_json::from_value(raw.get("bundle").cloned().unwrap_or(Value::Null)).map_err(|e| e.to_string())?;
            serde_json::to_value(evaluate_space_spectral_audit(actor, &bundle).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
        }
        other => Err(format!("unknown space_spectral mode '{other}'")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn help_flags_and_awards_list_work() {
        let h = execute_gamification_cli(&["--help".into()]).unwrap();
        assert!(h["help"].as_str().unwrap().contains("mission"));
        let h2 = execute_gamification_cli(&["gamification".into(), "--help".into()]).unwrap();
        assert!(h2["help"].as_str().unwrap().contains("referee"));
        let awards = execute_gamification_cli(&["awards".into(), "list".into()]).unwrap();
        assert_eq!(awards["archetypes"].as_array().unwrap().len(), 9);
        assert_eq!(awards["tier_caps_pts"]["Gold"], 120);
        assert_eq!(awards["max_combined_bundle_award_pts"], 500);
    }

    #[test]
    fn bench_fingerprint_and_unknown_subcommand_fail_closed() {
        let fp = execute_gamification_cli(&["bench".into(), "fingerprint".into(), "RTX4090".into()]).unwrap();
        let hex = fp["fingerprint_sha256"].as_str().unwrap();
        assert_eq!(hex.len(), 64);
        assert!(hex.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)));
        assert!(execute_gamification_cli(&["bench".into(), "bogus".into()]).is_err());
        assert!(execute_gamification_cli(&["referee".into(), "bogus".into()]).is_err());
        assert!(execute_gamification_cli(&["gamification".into(), "nope".into()]).is_err());
    }

    #[test]
    fn score_cli_enforces_unit_firewall_and_natural_person_protection() {
        let mut ok_file = tempfile::NamedTempFile::new().unwrap();
        write!(ok_file, "{}", json!({
            "actor": "NaturalPerson",
            "unit_tag": "ProductionPointUnit",
            "base_points": 200,
            "quality_mult_bps": 10000,
            "capability_grade_cap_bps": null,
            "efficiency_ratio_bps": 10000,
            "capped_bonus_pts": 40,
            "slash_events": []
        })).unwrap();
        let res = execute_gamification_cli(&["score".into(), ok_file.path().to_string_lossy().into_owned()]).unwrap();
        assert_eq!(res["progress_pts"], 240);
        assert_eq!(res["slash_summary"]["total_penalty_pts"], 0);

        let mut bad_file = tempfile::NamedTempFile::new().unwrap();
        write!(bad_file, "{}", json!({
            "actor": "ModelProcessAgent",
            "unit_tag": "FiduciarySettlementUnit",
            "base_points": 200,
            "quality_mult_bps": 10000,
            "capability_grade_cap_bps": null,
            "efficiency_ratio_bps": 10000,
            "capped_bonus_pts": 0,
            "slash_events": []
        })).unwrap();
        assert!(execute_gamification_cli(&["score".into(), bad_file.path().to_string_lossy().into_owned()]).is_err());
    }

    #[test]
    fn mission_and_space_spectral_cli_validate_inputs() {
        let mut yaml = tempfile::NamedTempFile::new().unwrap();
        write!(yaml, "id: m-cli\ntitle: CLI Mission\nobjectives:\n  - id: obj-1\n    stage: Discover\n    weight_bps: 10000\n    base_points: 100\n    completion_bps: 10000\n    verified: true\n").unwrap();
        let res = execute_gamification_cli(&["mission".into(), "status".into(), yaml.path().to_string_lossy().into_owned()]).unwrap();
        assert_eq!(res["mission_id"], "m-cli");
        assert_eq!(res["rollup_completion_bps"], 10000);
        assert_eq!(res["seal_ready"], true);

        let mut sp_bad = tempfile::NamedTempFile::new().unwrap();
        write!(sp_bad, "{}", json!({
            "mode": "standpoint_gate",
            "epistemic_class": "VIS_ONLY",
            "standpoint": "LwirThermal"
        })).unwrap();
        assert!(execute_gamification_cli(&["space-spectral".into(), sp_bad.path().to_string_lossy().into_owned()]).is_err());
    }

    #[test]
    fn bench_run_rejects_bad_u128_tokens_and_accepts_valid_int() {
        let offer = r#"{"bid_id":"b1","bidder_actor":"ModelProcessAgent","bidder_id":"m1","bid_estimated_tokens":800,"bid_estimated_seconds":10,"bid_confidence_bps":8000}"#;
        for (par, cum) in [
            ("1000", "\"900\""), ("1000", "-1"), ("1000", "1.5"), ("1000", "null"),
            ("1000", "340282366920938463463374607431768211456"), ("\"1000\"", "900"),
            ("18446744073709551616", "900"),
        ] {
            let mut f = tempfile::NamedTempFile::new().unwrap();
            write!(f, "{{\"offer\":{offer},\"par_tokens\":{par},\"cumulative_tokens\":{cum}}}").unwrap();
            assert!(execute_gamification_cli(&["bench".into(), "run".into(), f.path().to_string_lossy().into_owned()]).is_err(), "expected error for par={par} cum={cum}");
        }
        let mut missing = tempfile::NamedTempFile::new().unwrap();
        write!(missing, "{{\"offer\":{offer},\"par_tokens\":1000}}").unwrap();
        assert!(execute_gamification_cli(&["bench".into(), "run".into(), missing.path().to_string_lossy().into_owned()]).is_err());
        let mut ok = tempfile::NamedTempFile::new().unwrap();
        write!(ok, "{{\"offer\":{offer},\"par_tokens\":1000,\"cumulative_tokens\":900}}").unwrap();
        let res = execute_gamification_cli(&["bench".into(), "run".into(), ok.path().to_string_lossy().into_owned()]).unwrap();
        assert_eq!(res["sealed_bid"]["overrun_detected"], false);
    }

    #[test]
    fn space_spectral_cli_illuminant_sweep_parity_and_errors() {
        let payload = json!({
            "mode": "illuminant_sweep",
            "declared_emissive": false,
            "samples": [
                {"illuminant": "SolarAM0_5778K", "bands": [{"wavelength_nm": 450, "incident_radiance_bps": 5000, "surface_reflectance_bps": 6000, "reflected_radiance_bps": 3000}], "measured_luminance_bps": 4200, "measured_blue_channel_bps": 3000},
                {"illuminant": "DaylightD65", "bands": [{"wavelength_nm": 450, "incident_radiance_bps": 4000, "surface_reflectance_bps": 6000, "reflected_radiance_bps": 2400}], "measured_luminance_bps": 3600, "measured_blue_channel_bps": 2400},
                {"illuminant": "NarrowBandSodium589nm", "bands": [{"wavelength_nm": 589, "incident_radiance_bps": 6000, "surface_reflectance_bps": 300, "reflected_radiance_bps": 180}], "measured_luminance_bps": 310, "measured_blue_channel_bps": 120}
            ]
        });
        let mut f = tempfile::NamedTempFile::new().unwrap();
        write!(f, "{payload}").unwrap();
        let cli_res = execute_gamification_cli(&["space-spectral".into(), f.path().to_string_lossy().into_owned()]).unwrap();
        let mcp_res = crate::mcp_full::gamification::dispatch_gamification_tool("synth_audit_space_spectral", &payload).unwrap().unwrap();
        assert_eq!(cli_res, mcp_res);
        assert_eq!(cli_res["mueller_passivity_passed"], true);
        assert_eq!(cli_res["illuminant_chromatic_response_passed"], true);

        let mut bad_bool = tempfile::NamedTempFile::new().unwrap();
        write!(bad_bool, "{}", json!({"mode": "illuminant_sweep", "declared_emissive": "no", "samples": []})).unwrap();
        assert!(execute_gamification_cli(&["space-spectral".into(), bad_bool.path().to_string_lossy().into_owned()]).is_err());
        let mut bad_mode = tempfile::NamedTempFile::new().unwrap();
        write!(bad_mode, "{}", json!({"mode": "unknown_mode"})).unwrap();
        assert!(execute_gamification_cli(&["space-spectral".into(), bad_mode.path().to_string_lossy().into_owned()]).is_err());
        let mut non_str_mode = tempfile::NamedTempFile::new().unwrap();
        write!(non_str_mode, "{}", json!({"mode": 42})).unwrap();
        assert!(execute_gamification_cli(&["space-spectral".into(), non_str_mode.path().to_string_lossy().into_owned()]).is_err());
    }
}
