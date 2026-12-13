use qualia_core_db::story_bible::{
    audit_story_bible_zero_heap, compile_concept_dag_to_q42_volume, AudiencePresetKind,
    AudienceProportionalityClaim, CausalConceptNode, ConceptDagCompilerNode, EpistemicTrack,
    StoryBibleViolation, StoryLicenseRegime, StoryProjectAuditInput, StoryViolationCode,
    FLICKS_PER_SECOND, STORY_BRANCH_A_GRAPH, STORY_BRANCH_B_GRAPH,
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
    #[serde(default)]
    pub byte_span: Option<[usize; 2]>,
    #[serde(default)]
    pub line_number: Option<usize>,
    #[serde(default)]
    pub qudt_unit_iri: Option<String>,
    #[serde(default)]
    pub branch: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UncertainResidualRecord {
    pub line_number: usize,
    pub byte_span: [usize; 2],
    pub raw_statement: String,
    pub reason: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CausalConceptDagDocument {
    pub schema: String,
    pub project_did: String,
    pub claims: Vec<IngestedClaimRecord>,
    #[serde(default)]
    pub rejected_uncertain_residuals: Vec<UncertainResidualRecord>,
}

pub fn parse_license_regime(spdx: &str) -> StoryLicenseRegime {
    let up = spdx.trim().to_ascii_uppercase();
    if up == "CC-BY-NC-ND-4.0" {
        StoryLicenseRegime::QualiaAuthorMoralRightsCcByNcNd4
    } else if up == "PC-PAYDOWN-1.0" {
        StoryLicenseRegime::PermissiveCommonsPaydown1
    } else if matches!(
        up.as_str(),
        "CC0-1.0" | "CC-BY-4.0" | "MIT" | "APACHE-2.0" | "BSD-3-CLAUSE"
    ) {
        StoryLicenseRegime::UpstreamPermissiveOpen
    } else if up.contains("GPL") || up.contains("BY-SA") {
        StoryLicenseRegime::IncompatibleCopyleftContamination
    } else {
        StoryLicenseRegime::UnattributedOrUnknown
    }
}

pub fn parse_track(track: &str) -> EpistemicTrack {
    match track.trim().to_ascii_lowercase().as_str() {
        "empirical" => EpistemicTrack::Empirical,
        "allegorical" => EpistemicTrack::Allegorical,
        "cultural" | "cultural_tradition" | "culturaltradition" => {
            EpistemicTrack::CulturalTradition
        }
        "fictional" => EpistemicTrack::Fictional,
        _ => EpistemicTrack::Promotional,
    }
}

fn parse_audience_preset(name: &str) -> Result<AudiencePresetKind, String> {
    match name.trim().to_ascii_lowercase().as_str() {
        "early_childhood" | "earlychildhood" => Ok(AudiencePresetKind::EarlyChildhood),
        "citizen_explainer" | "citizenexplainer" | "citizen" => {
            Ok(AudiencePresetKind::CitizenExplainer)
        }
        "practitioner_technician" | "practitionertechnician" | "practitioner" => {
            Ok(AudiencePresetKind::PractitionerTechnician)
        }
        "executive_brief" | "executivebrief" | "executive" => {
            Ok(AudiencePresetKind::ExecutiveBrief)
        }
        "trauma_safe" | "traumasafe" => Ok(AudiencePresetKind::TraumaSafe),
        other => Err(format!(
            "unknown audience preset `{other}` (expected EarlyChildhood, Citizen_Explainer, Practitioner_Technician, Executive_Brief, or Trauma_Safe)"
        )),
    }
}

fn extract_claims_from_source_document(
    doc_text: &str,
    default_track: &str,
    default_spdx: &str,
    default_citation: Option<&str>,
) -> (Vec<IngestedClaimRecord>, Vec<UncertainResidualRecord>) {
    let mut claims = Vec::new();
    let mut residuals = Vec::new();
    let mut byte_cursor = 0usize;

    for (line_idx, raw_line) in doc_text.split_inclusive('\n').enumerate() {
        let start = byte_cursor;
        let end = start + raw_line.len();
        byte_cursor = end;
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let clean = trimmed
            .trim_start_matches('-')
            .trim_start_matches('*')
            .trim();
        if clean.is_empty() {
            continue;
        }

        let lower = clean.to_ascii_lowercase();
        if lower.contains("[uncertain]") || lower.contains("[unverified]") || clean.ends_with('?') {
            residuals.push(UncertainResidualRecord {
                line_number: line_idx + 1,
                byte_span: [start, end],
                raw_statement: clean.to_string(),
                reason: "Uncertain or interrogative claim isolated to RejectedUncertainResiduals"
                    .to_string(),
            });
            continue;
        }

        let is_quant = clean.chars().any(|c| c.is_ascii_digit());
        let qudt_unit = if lower.contains(" k") || lower.contains("kelvin") || lower.contains("°c")
        {
            Some("http://qudt.org/vocab/unit/K".to_string())
        } else if lower.contains("m3/s") || lower.contains("l/s") {
            Some("http://qudt.org/vocab/unit/M3-PER-SEC".to_string())
        } else if is_quant {
            Some("http://qudt.org/vocab/unit/UNITLESS".to_string())
        } else {
            None
        };

        let branch = if lower.contains("[branch:b]") || lower.contains("counterfactual") {
            Some("B".to_string())
        } else if lower.contains("[branch:a]") {
            Some("A".to_string())
        } else {
            None
        };

        let inline_cite = clean
            .split_whitespace()
            .find(|tok| {
                tok.starts_with("https://") || tok.starts_with("http://") || tok.starts_with("urn:")
            })
            .map(|s| {
                s.trim_matches(|c: char| c == ')' || c == ']' || c == ',' || c == '.')
                    .to_string()
            })
            .or_else(|| default_citation.map(ToOwned::to_owned));

        let idx = claims.len() + 1;
        let parent_ids = if idx > 1 && branch.as_deref() == Some("B") {
            vec!["Claim_001".to_string()]
        } else {
            Vec::new()
        };

        claims.push(IngestedClaimRecord {
            id: format!("Claim_{idx:03}"),
            statement: clean.to_string(),
            track: default_track.to_string(),
            spdx_license: default_spdx.to_string(),
            citation_uri: inline_cite,
            mandatory_core_causal: idx == 1,
            quantitative_claim: is_quant,
            sanctuary_tainted_local_only: lower.contains("[sanctuary]")
                || lower.contains("[selfhood]"),
            parent_ids,
            byte_span: Some([start, end]),
            line_number: Some(line_idx + 1),
            qudt_unit_iri: qudt_unit,
            branch,
        });
        if claims.len() >= 64 {
            break;
        }
    }
    (claims, residuals)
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

pub fn to_q42_compiler_concepts(claims: &[IngestedClaimRecord]) -> Vec<ConceptDagCompilerNode> {
    claims
        .iter()
        .take(64)
        .map(|c| {
            let iri = if c.id.contains(':') {
                c.id.clone()
            } else {
                format!("urn:qualia:story:concept:{}", c.id)
            };
            let parent_iris = c
                .parent_ids
                .iter()
                .map(|p| {
                    if p.contains(':') {
                        p.clone()
                    } else {
                        format!("urn:qualia:story:concept:{p}")
                    }
                })
                .collect();
            let branch_graph_iri = match c.branch.as_deref() {
                Some("A") | Some("a") => Some(STORY_BRANCH_A_GRAPH.to_string()),
                Some("B") | Some("b") => Some(STORY_BRANCH_B_GRAPH.to_string()),
                _ => None,
            };
            ConceptDagCompilerNode {
                concept_iri: iri,
                parent_iris,
                citation_iri: c.citation_uri.clone().filter(|s| s.contains(':')),
                qudt_unit_iri: c.qudt_unit_iri.clone(),
                branch_graph_iri,
                license: parse_license_regime(&c.spdx_license),
                track: parse_track(&c.track),
                mandatory_core_causal: c.mandatory_core_causal,
                sanctuary_tainted: c.sanctuary_tainted_local_only,
            }
        })
        .collect()
}

pub fn ingest_story_sources(args: &Value) -> Result<Value, String> {
    let dir_str = args
        .get("project_dir")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing `project_dir`".to_string())?;
    let root = Path::new(dir_str);
    let cfg = load_project_config(root)?;

    let (claims, residuals) = if let Some(raw_claims) = args.get("claims") {
        let parsed: Vec<IngestedClaimRecord> = serde_json::from_value(raw_claims.clone())
            .map_err(|e| format!("invalid `claims`: {e}"))?;
        (parsed, Vec::new())
    } else if let Some(src_path) = args.get("source_path").and_then(Value::as_str) {
        let text = fs::read_to_string(src_path)
            .map_err(|e| format!("read `--source {src_path}` failed: {e}"))?;
        let track = args
            .get("episteme")
            .and_then(Value::as_str)
            .unwrap_or("Empirical");
        let cite = args.get("default_citation_uri").and_then(Value::as_str);
        extract_claims_from_source_document(&text, track, &cfg.license_spdx, cite)
    } else if let Some(src_text) = args.get("source_text").and_then(Value::as_str) {
        let track = args
            .get("episteme")
            .and_then(Value::as_str)
            .unwrap_or("Empirical");
        let cite = args.get("default_citation_uri").and_then(Value::as_str);
        extract_claims_from_source_document(src_text, track, &cfg.license_spdx, cite)
    } else {
        return Err("missing `claims` array or `--source <path>`".to_string());
    };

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

    let tainted_count = claims
        .iter()
        .filter(|c| c.sanctuary_tainted_local_only)
        .count();

    // Seal genuine binary unified Q42RangeVolume (`sources/concept_dag.q42`)
    let project_iri = format!("urn:qualia:story:project:{}", cfg.slug);
    let q42_nodes = to_q42_compiler_concepts(&claims);
    let (q42_bytes, q42_receipt) =
        compile_concept_dag_to_q42_volume(&project_iri, &q42_nodes, tainted_count > 0)
            .map_err(|e| format!("compile binary sources/concept_dag.q42 failed: {e}"))?;
    let q42_path = root.join("sources/concept_dag.q42");
    fs::write(&q42_path, &q42_bytes).map_err(|e| e.to_string())?;

    if !residuals.is_empty() {
        fs::write(
            root.join("sources/rejected_uncertain_residuals.json"),
            serde_json::to_vec_pretty(&residuals).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
    }

    let doc = CausalConceptDagDocument {
        schema: "synth.story-concept-dag/v2".to_string(),
        project_did: cfg.project_did,
        claims,
        rejected_uncertain_residuals: residuals,
    };
    let dag_path = root.join("sources/concept_dag.json");
    fs::write(
        &dag_path,
        serde_json::to_vec_pretty(&doc).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    Ok(json!({
        "status": "ok",
        "concept_dag_path": dag_path.to_string_lossy(),
        "concept_dag_q42_path": q42_path.to_string_lossy(),
        "concept_dag_q42_quins": q42_receipt.quin_count,
        "ingested_claim_count": doc.claims.len(),
        "rejected_uncertain_residuals": doc.rejected_uncertain_residuals.len(),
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
    let dag: CausalConceptDagDocument = serde_json::from_str(&dag_raw)
        .map_err(|e| format!("parse concept_dag.json failed: {e}"))?;

    let preset_str = args
        .get("preset")
        .or_else(|| args.get("profile"))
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
        let codes_str = codes.join(", ");
        return Err(format!(
            "audience adaptation `{preset_str}` failed SHACL proportionality / duty-of-care audit: {codes_str} (bounds: wpm={min_wpm}..{max_wpm}, quant_permille={min_q_pm}..{max_q_pm})"
        ));
    }

    let profile_doc = json!({
        "schema": "synth.story-audience-profile/v2",
        "preset": preset_str,
        "pacing_wpm": pacing_wpm,
        "max_flash_hz": f64::from(max_flash_millihz) / 1000.0,
        "retained_concept_mask_u64": retained_mask,
        "retained_claim_count": retained_mask.count_ones(),
        "duty_of_care_shader": "OUT-05",
    });
    let slug = preset_str.to_ascii_lowercase();
    let out_path = root.join(format!("bible/audience_{slug}.json"));
    let payload = serde_json::to_vec_pretty(&profile_doc).map_err(|e| e.to_string())?;
    fs::write(&out_path, payload).map_err(|e| e.to_string())?;

    Ok(
        json!({ "status": "ok", "audience_profile_path": out_path.to_string_lossy(), "profile": profile_doc }),
    )
}
