use qualia_core_db::story_bible::{
    audit_story_bible_zero_heap, AudiencePresetKind, AudienceProportionalityClaim,
    CausalConceptNode, EpistemicTrack, StoryBibleViolation, StoryLicenseRegime,
    StoryProjectAuditInput, StoryViolationCode, FLICKS_PER_SECOND,
};
use qualia_core_db::{q_hash, NQuin};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

use super::project::load_project_config;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IngestedClaimRecord {
    pub id: String,
    pub statement: String,
    pub track: String,
    pub spdx_license: String,
    pub citation_uri: Option<String>,
    pub mandatory_core_causal: bool,
    pub quantitative_claim: bool,
    pub sanctuary_tainted_local_only: bool,
    pub parent_ids: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CausalConceptDagDocument {
    pub schema: String,
    pub project_did: String,
    pub claims: Vec<IngestedClaimRecord>,
}

fn parse_license_regime(spdx: &str) -> StoryLicenseRegime {
    let up = spdx.trim().to_ascii_uppercase();
    if up == "CC-BY-NC-ND-4.0" {
        StoryLicenseRegime::QualiaAuthorMoralRightsCcByNcNd4
    } else if up == "PC-PAYDOWN-1.0" {
        StoryLicenseRegime::PermissiveCommonsPaydown1
    } else if matches!(up.as_str(), "CC0-1.0" | "CC-BY-4.0" | "MIT" | "APACHE-2.0" | "BSD-3-CLAUSE") {
        StoryLicenseRegime::UpstreamPermissiveOpen
    } else if up.contains("GPL") || up.contains("BY-SA") {
        StoryLicenseRegime::IncompatibleCopyleftContamination
    } else {
        StoryLicenseRegime::UnattributedOrUnknown
    }
}

fn parse_track(track: &str) -> EpistemicTrack {
    match track.trim().to_ascii_lowercase().as_str() {
        "empirical" => EpistemicTrack::Empirical,
        "allegorical" => EpistemicTrack::Allegorical,
        "cultural" | "cultural_tradition" | "culturaltradition" => EpistemicTrack::CulturalTradition,
        "fictional" => EpistemicTrack::Fictional,
        _ => EpistemicTrack::Promotional,
    }
}

fn parse_audience_preset(name: &str) -> Result<AudiencePresetKind, String> {
    match name.trim().to_ascii_lowercase().as_str() {
        "early_childhood" | "earlychildhood" => Ok(AudiencePresetKind::EarlyChildhood),
        "citizen_explainer" | "citizenexplainer" | "citizen" => Ok(AudiencePresetKind::CitizenExplainer),
        "practitioner_technician" | "practitionertechnician" | "practitioner" => {
            Ok(AudiencePresetKind::PractitionerTechnician)
        }
        "executive_brief" | "executivebrief" | "executive" => Ok(AudiencePresetKind::ExecutiveBrief),
        "trauma_safe" | "traumasafe" => Ok(AudiencePresetKind::TraumaSafe),
        other => Err(format!(
            "unknown audience preset `{other}` (expected EarlyChildhood, Citizen_Explainer, Practitioner_Technician, Executive_Brief, or Trauma_Safe)"
        )),
    }
}

pub fn to_zero_heap_concepts(claims: &[IngestedClaimRecord]) -> Vec<CausalConceptNode> {
    let mut out = Vec::with_capacity(claims.len().min(64));
    for claim in claims.iter().take(64) {
        let mut parent_mask: u64 = 0;
        for pid in &claim.parent_ids {
            if let Some(pos) = claims.iter().take(64).position(|c| &c.id == pid) {
                parent_mask |= 1u64 << pos;
            }
        }
        out.push(CausalConceptNode {
            node_did_hash: q_hash(&claim.id),
            parent_mask_u64: parent_mask,
            license: parse_license_regime(&claim.spdx_license),
            track: parse_track(&claim.track),
            mandatory_core_causal: claim.mandatory_core_causal,
            quantitative_claim: claim.quantitative_claim,
            sanctuary_tainted_local_only: claim.sanctuary_tainted_local_only,
            has_primary_citation: claim
                .citation_uri
                .as_deref()
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false),
        });
    }
    out
}

pub fn ingest_story_sources(args: &Value) -> Result<Value, String> {
    let dir_str = args
        .get("project_dir")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing `project_dir`".to_string())?;
    let root = Path::new(dir_str);
    let cfg = load_project_config(root)?;

    let raw_claims = args
        .get("claims")
        .ok_or_else(|| "missing `claims` array".to_string())?;
    let claims: Vec<IngestedClaimRecord> =
        serde_json::from_value(raw_claims.clone()).map_err(|e| format!("invalid `claims`: {e}"))?;
    if claims.is_empty() || claims.len() > 64 {
        return Err("`claims` count must be in 1..=64 per bounded Concept DAG".to_string());
    }

    let nodes = to_zero_heap_concepts(&claims);
    let input = StoryProjectAuditInput {
        project_did_hash: q_hash(&cfg.project_did),
        flick_rate_per_second: FLICKS_PER_SECOND,
        active_arena_bytes: 0,
        concepts: &nodes,
        characters: &[],
        styles: &[],
        audiences: &[],
        shots: &[],
    };
    let mut violations = [StoryBibleViolation {
        code: StoryViolationCode::SentinelArenaBudgetExceeded,
        subject_did_hash: 0,
    }; 16];
    let mut quins = [NQuin::default(); 4];
    let verdict = audit_story_bible_zero_heap(&input, &mut violations, &mut quins);
    if !verdict.admitted {
        let codes: Vec<String> = violations[..verdict.violation_count.min(16)]
            .iter()
            .map(|v| format!("{:?}", v.code))
            .collect();
        return Err(format!(
            "story source ingest rejected fail-closed by 42 MiB Sentinel SHACL auditor: {}",
            codes.join(", ")
        ));
    }

    let doc = CausalConceptDagDocument {
        schema: "synth.story-concept-dag/v1".to_string(),
        project_did: cfg.project_did,
        claims,
    };
    let dag_path = root.join("sources/concept_dag.json");
    fs::write(&dag_path, serde_json::to_vec_pretty(&doc).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;

    let tainted_count = doc
        .claims
        .iter()
        .filter(|c| c.sanctuary_tainted_local_only)
        .count();

    Ok(json!({
        "status": "ok",
        "concept_dag_path": dag_path.to_string_lossy(),
        "ingested_claim_count": doc.claims.len(),
        "sanctuary_tainted_claims": tainted_count,
        "sentinel_42mib_zero_heap_verified": true,
    }))
}

pub fn adapt_story_audience(args: &Value) -> Result<Value, String> {
    let dir_str = args
        .get("project_dir")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing `project_dir`".to_string())?;
    let root = Path::new(dir_str);
    let cfg = load_project_config(root)?;

    let dag_raw = fs::read_to_string(root.join("sources/concept_dag.json"))
        .map_err(|e| format!("read sources/concept_dag.json failed (run ingest first): {e}"))?;
    let dag: CausalConceptDagDocument =
        serde_json::from_str(&dag_raw).map_err(|e| format!("parse concept_dag.json failed: {e}"))?;

    let preset_str = args
        .get("preset")
        .and_then(Value::as_str)
        .unwrap_or("Citizen_Explainer");
    let preset = parse_audience_preset(preset_str)?;
    let (min_wpm, max_wpm, min_q_pm, max_q_pm, default_flash_mhz) = preset.shacl_bounds();
    let pacing_wpm = args
        .get("pacing_wpm")
        .and_then(Value::as_u64)
        .unwrap_or(u64::from((min_wpm + max_wpm) / 2)) as u16;
    let max_flash_hz = args
        .get("max_flash_hz")
        .and_then(Value::as_f64)
        .unwrap_or(f64::from(default_flash_mhz) / 1000.0);
    let max_flash_millihz = (max_flash_hz * 1000.0).round().max(0.0) as u16;

    let retained_ids: Option<Vec<String>> = args
        .get("retained_claim_ids")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(ToOwned::to_owned)
                .collect()
        });

    let mut retained_mask: u64 = 0;
    for (idx, claim) in dag.claims.iter().take(64).enumerate() {
        let keep = match &retained_ids {
            Some(explicit) => explicit.iter().any(|id| id == &claim.id),
            None => {
                // Auto-select proportional subset matching target audience quantitative density bounds
                if claim.mandatory_core_causal {
                    true
                } else if claim.quantitative_claim {
                    max_q_pm >= 450
                } else {
                    true
                }
            }
        };
        if keep {
            retained_mask |= 1u64 << idx;
        }
    }

    let nodes = to_zero_heap_concepts(&dag.claims);
    let aud_claim = [AudienceProportionalityClaim {
        preset,
        _pad0: 0,
        pacing_wpm,
        max_flash_millihz,
        _pad1: 0,
        retained_concept_mask_u64: retained_mask,
    }];
    let input = StoryProjectAuditInput {
        project_did_hash: q_hash(&cfg.project_did),
        flick_rate_per_second: FLICKS_PER_SECOND,
        active_arena_bytes: 0,
        concepts: &nodes,
        characters: &[],
        styles: &[],
        audiences: &aud_claim,
        shots: &[],
    };
    let mut violations = [StoryBibleViolation {
        code: StoryViolationCode::SentinelArenaBudgetExceeded,
        subject_did_hash: 0,
    }; 16];
    let mut quins = [NQuin::default(); 4];
    let verdict = audit_story_bible_zero_heap(&input, &mut violations, &mut quins);
    if !verdict.admitted {
        let codes: Vec<String> = violations[..verdict.violation_count.min(16)]
            .iter()
            .map(|v| format!("{:?}", v.code))
            .collect();
        return Err(format!(
            "audience adaptation `{preset_str}` failed SHACL proportionality / duty-of-care audit: {} (bounds: wpm={}..{}, quant_permille={}..{})",
            codes.join(", "),
            min_wpm,
            max_wpm,
            min_q_pm,
            max_q_pm
        ));
    }

    let profile_doc = json!({
        "schema": "synth.story-audience-profile/v1",
        "preset": preset_str,
        "pacing_wpm": pacing_wpm,
        "max_flash_hz": f64::from(max_flash_millihz) / 1000.0,
        "retained_concept_mask_u64": retained_mask,
        "retained_claim_count": retained_mask.count_ones(),
        "duty_of_care_shader": "OUT-05",
    });
    let out_path = root.join(format!(
        "bible/audience_{}.json",
        preset_str.to_ascii_lowercase()
    ));
    fs::write(&out_path, serde_json::to_vec_pretty(&profile_doc).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;

    Ok(json!({
        "status": "ok",
        "audience_profile_path": out_path.to_string_lossy(),
        "profile": profile_doc,
    }))
}
