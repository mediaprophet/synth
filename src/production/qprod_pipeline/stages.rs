// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

//! 9-stage `qprod:*` (`STAGE-1:DISCOVER` .. `STAGE-9:SEAL-STREAM`) state machine
//! and persisted ledger for Webizen AI Synth (v1.9 Nomenclature §9.2 & Lexicon §5.3).

use qualia_core_db::bundle::CommonsMaturityTier;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// Canonical ledger schema identifier.
pub const QPROD_LEDGER_SCHEMA: &str = "qprod.pipeline-ledger/v1.9";
/// Canonical v1.9 production ontology namespace.
pub const QPROD_NAMESPACE_IRI: &str = "https://ns.civics.au/qualiadb/production#";

/// Anti-dissociative v1.9 subject classification for production runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SubjectKind {
    #[serde(rename = "CharacterizedForm")]
    CharacterizedForm,
    #[serde(rename = "CharacterizedPlace")]
    CharacterizedPlace,
    #[serde(rename = "Chronicle")]
    Chronicle,
    #[serde(rename = "Weave")]
    Weave,
    #[serde(rename = "EngineeredTwin")]
    EngineeredTwin,
}

impl SubjectKind {
    /// Human-readable v1.9 anti-dissociative label.
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::CharacterizedForm => "Characterized Form",
            Self::CharacterizedPlace => "Characterized Place",
            Self::Chronicle => "Chronicle",
            Self::Weave => "Weave",
            Self::EngineeredTwin => "Engineered Twin",
        }
    }

    /// Canonical v1.9 short code (`STEM-E`, `STEP`, `HMC`, `CTH`, `EngineeredTwin`).
    pub const fn short_code(self) -> &'static str {
        match self {
            Self::CharacterizedForm => "STEM-E",
            Self::CharacterizedPlace => "STEP",
            Self::Chronicle => "HMC",
            Self::Weave => "CTH",
            Self::EngineeredTwin => "EngineeredTwin",
        }
    }

    /// Parse strictly v1.9 anti-dissociative subject kinds.
    pub fn parse_v19(raw: &str) -> Result<Self, String> {
        let norm = raw.trim().to_ascii_lowercase().replace(['_', ' '], "-");
        match norm.as_str() {
            "characterized-form" | "characterizedform" | "stem-e" => Ok(Self::CharacterizedForm),
            "characterized-place" | "characterizedplace" | "step" => Ok(Self::CharacterizedPlace),
            "chronicle" | "hmc" => Ok(Self::Chronicle),
            "weave" | "cth" => Ok(Self::Weave),
            "engineered-twin" | "engineeredtwin" => Ok(Self::EngineeredTwin),
            other => Err(format!(
                "Unsupported subject kind '{other}'. Use v1.9 anti-dissociative terms: Characterized Form (STEM-E), Characterized Place (STEP), Chronicle (HMC), Weave (CTH), or Engineered Twin."
            )),
        }
    }
}

impl fmt::Display for SubjectKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.display_label())
    }
}

/// Canonical 9-stage `qprod:*` production pipeline enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum QprodStage {
    #[serde(rename = "STAGE-1:DISCOVER")]
    Stage1Discover = 1,
    #[serde(rename = "STAGE-2:SPECIFY")]
    Stage2Specify = 2,
    #[serde(rename = "STAGE-3:PLAN")]
    Stage3Plan = 3,
    #[serde(rename = "STAGE-4:CRAFT")]
    Stage4Craft = 4,
    #[serde(rename = "STAGE-5:SUBSTANTIATE")]
    Stage5Substantiate = 5,
    #[serde(rename = "STAGE-6:ACTUATE")]
    Stage6Actuate = 6,
    #[serde(rename = "STAGE-7:ACCEPT")]
    Stage7Accept = 7,
    #[serde(rename = "STAGE-8:DERIVE")]
    Stage8Derive = 8,
    #[serde(rename = "STAGE-9:SEAL-STREAM")]
    Stage9SealAndStream = 9,
}

impl QprodStage {
    /// All nine stages in normative order.
    pub const ALL: [QprodStage; 9] = [
        Self::Stage1Discover,
        Self::Stage2Specify,
        Self::Stage3Plan,
        Self::Stage4Craft,
        Self::Stage5Substantiate,
        Self::Stage6Actuate,
        Self::Stage7Accept,
        Self::Stage8Derive,
        Self::Stage9SealAndStream,
    ];

    /// 1-based stage ordinal (`1..=9`).
    pub const fn ordinal(self) -> u8 {
        self as u8
    }

    /// Canonical v1.9 stage code (`STAGE-1:DISCOVER` .. `STAGE-9:SEAL-STREAM`).
    pub const fn code(self) -> &'static str {
        match self {
            Self::Stage1Discover => "STAGE-1:DISCOVER",
            Self::Stage2Specify => "STAGE-2:SPECIFY",
            Self::Stage3Plan => "STAGE-3:PLAN",
            Self::Stage4Craft => "STAGE-4:CRAFT",
            Self::Stage5Substantiate => "STAGE-5:SUBSTANTIATE",
            Self::Stage6Actuate => "STAGE-6:ACTUATE",
            Self::Stage7Accept => "STAGE-7:ACCEPT",
            Self::Stage8Derive => "STAGE-8:DERIVE",
            Self::Stage9SealAndStream => "STAGE-9:SEAL-STREAM",
        }
    }

    /// Canonical `qprod:*` ontology class CURIE.
    pub const fn curie(self) -> &'static str {
        match self {
            Self::Stage1Discover => "qprod:Stage1Discover",
            Self::Stage2Specify => "qprod:Stage2Specify",
            Self::Stage3Plan => "qprod:Stage3Plan",
            Self::Stage4Craft => "qprod:Stage4Craft",
            Self::Stage5Substantiate => "qprod:Stage5Substantiate",
            Self::Stage6Actuate => "qprod:Stage6Actuate",
            Self::Stage7Accept => "qprod:Stage7Accept",
            Self::Stage8Derive => "qprod:Stage8Derive",
            Self::Stage9SealAndStream => "qprod:Stage9SealAndStream",
        }
    }

    /// Next sequential stage in the pipeline, if any.
    pub const fn next(self) -> Option<Self> {
        match self {
            Self::Stage1Discover => Some(Self::Stage2Specify),
            Self::Stage2Specify => Some(Self::Stage3Plan),
            Self::Stage3Plan => Some(Self::Stage4Craft),
            Self::Stage4Craft => Some(Self::Stage5Substantiate),
            Self::Stage5Substantiate => Some(Self::Stage6Actuate),
            Self::Stage6Actuate => Some(Self::Stage7Accept),
            Self::Stage7Accept => Some(Self::Stage8Derive),
            Self::Stage8Derive => Some(Self::Stage9SealAndStream),
            Self::Stage9SealAndStream => None,
        }
    }

    /// Parse a canonical code or short name into [`QprodStage`].
    pub fn parse_code(raw: &str) -> Result<Self, String> {
        let up = raw.trim().to_ascii_uppercase();
        match up.as_str() {
            "STAGE-1:DISCOVER" | "DISCOVER" | "1" => Ok(Self::Stage1Discover),
            "STAGE-2:SPECIFY" | "SPECIFY" | "2" => Ok(Self::Stage2Specify),
            "STAGE-3:PLAN" | "PLAN" | "3" => Ok(Self::Stage3Plan),
            "STAGE-4:CRAFT" | "CRAFT" | "4" => Ok(Self::Stage4Craft),
            "STAGE-5:SUBSTANTIATE" | "SUBSTANTIATE" | "5" => Ok(Self::Stage5Substantiate),
            "STAGE-6:ACTUATE" | "ACTUATE" | "6" => Ok(Self::Stage6Actuate),
            "STAGE-7:ACCEPT" | "ACCEPT" | "7" => Ok(Self::Stage7Accept),
            "STAGE-8:DERIVE" | "DERIVE" | "8" => Ok(Self::Stage8Derive),
            "STAGE-9:SEAL-STREAM" | "SEAL-STREAM" | "SEAL" | "9" => Ok(Self::Stage9SealAndStream),
            _ => Err(format!(
                "Unknown qprod stage '{raw}'. Expected STAGE-1:DISCOVER .. STAGE-9:SEAL-STREAM."
            )),
        }
    }
}

impl fmt::Display for QprodStage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

/// Stage-2 specification brief required before entering `STAGE-4:CRAFT`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpecifyBrief {
    pub brief_uri: String,
    pub summary: String,
    pub authored_by: String,
}

/// Stage-3 parcel & composition blueprint required before entering `STAGE-4:CRAFT`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanBlueprint {
    pub blueprint_uri: String,
    #[serde(default)]
    pub planned_parcels: Vec<String>,
    pub authored_by: String,
}

/// Immutable audit entry for a stage transition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StageTransitionRecord {
    pub from: QprodStage,
    pub to: QprodStage,
    pub actor: String,
    pub note: String,
    pub recorded_at_unix_s: u64,
}

/// Persisted 9-stage `qprod:*` production pipeline ledger.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QprodPipelineLedger {
    pub schema: String,
    pub chronicle_did: String,
    pub title: String,
    pub subject_kind: SubjectKind,
    pub current_stage: QprodStage,
    pub target_maturity: CommonsMaturityTier,
    pub specify_brief: Option<SpecifyBrief>,
    pub plan_blueprint: Option<PlanBlueprint>,
    pub acceptance_passed: bool,
    pub acceptance_digest_sha256: Option<String>,
    pub sealed_hmc_path: Option<String>,
    pub sealed_hmc_sha256: Option<String>,
    pub safeguard_halt_reason: Option<String>,
    pub history: Vec<StageTransitionRecord>,
}

fn unix_now_s() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

impl QprodPipelineLedger {
    /// Initialize a new production ledger at `STAGE-1:DISCOVER`.
    pub fn init(
        chronicle_did: impl Into<String>,
        title: impl Into<String>,
        subject_kind: SubjectKind,
        target_maturity: CommonsMaturityTier,
    ) -> Result<Self, String> {
        let did = chronicle_did.into().trim().to_string();
        let title_str = title.into().trim().to_string();
        if did.is_empty() {
            return Err("chronicle_did must not be empty".into());
        }
        if title_str.is_empty() {
            return Err("title must not be empty".into());
        }
        Ok(Self {
            schema: QPROD_LEDGER_SCHEMA.to_string(),
            chronicle_did: did,
            title: title_str,
            subject_kind,
            current_stage: QprodStage::Stage1Discover,
            target_maturity,
            specify_brief: None,
            plan_blueprint: None,
            acceptance_passed: false,
            acceptance_digest_sha256: None,
            sealed_hmc_path: None,
            sealed_hmc_sha256: None,
            safeguard_halt_reason: None,
            history: Vec::new(),
        })
    }

    /// Attach or update the Stage-2 specification brief.
    pub fn record_specify_brief(&mut self, brief: SpecifyBrief) -> Result<(), String> {
        if brief.brief_uri.trim().is_empty() || brief.summary.trim().is_empty() {
            return Err("STAGE-2:SPECIFY brief requires non-empty brief_uri and summary".into());
        }
        self.specify_brief = Some(brief);
        Ok(())
    }

    /// Attach or update the Stage-3 parcel blueprint.
    pub fn record_plan_blueprint(&mut self, blueprint: PlanBlueprint) -> Result<(), String> {
        if blueprint.blueprint_uri.trim().is_empty() {
            return Err("STAGE-3:PLAN blueprint requires non-empty blueprint_uri".into());
        }
        self.plan_blueprint = Some(blueprint);
        Ok(())
    }

    /// Engage a non-destructive safeguard halt on the pipeline, preventing further transitions.
    pub fn engage_safeguard_halt(&mut self, reason: impl Into<String>) -> Result<(), String> {
        let r = reason.into().trim().to_string();
        if r.is_empty() {
            return Err("safeguard_halt reason must not be empty".into());
        }
        self.safeguard_halt_reason = Some(r);
        Ok(())
    }

    /// Enforce ordered v1.9 stage progression to `target`.
    pub fn advance_to(
        &mut self,
        target: QprodStage,
        actor: impl Into<String>,
        note: impl Into<String>,
    ) -> Result<(), String> {
        if let Some(reason) = &self.safeguard_halt_reason {
            return Err(format!(
                "Pipeline is paused under safeguard_halt: {reason}"
            ));
        }

        let expected = self.current_stage.next().ok_or_else(|| {
            format!(
                "Pipeline is already at terminal stage {}",
                self.current_stage.code()
            )
        })?;
        if target != expected {
            return Err(format!(
                "Ordered stage violation: cannot jump from {} to {} (next required stage is {})",
                self.current_stage.code(),
                target.code(),
                expected.code()
            ));
        }

        if target == QprodStage::Stage4Craft {
            if self.specify_brief.is_none() {
                return Err(
                    "Cannot enter STAGE-4:CRAFT without a recorded STAGE-2:SPECIFY brief".into(),
                );
            }
            if self.plan_blueprint.is_none() {
                return Err(
                    "Cannot enter STAGE-4:CRAFT without a recorded STAGE-3:PLAN blueprint".into(),
                );
            }
        }

        if matches!(
            target,
            QprodStage::Stage8Derive | QprodStage::Stage9SealAndStream
        ) && !self.acceptance_passed
        {
            return Err(format!(
                "Cannot enter {} without passing STAGE-7:ACCEPT gate",
                target.code()
            ));
        }

        let from = self.current_stage;
        self.current_stage = target;
        self.history.push(StageTransitionRecord {
            from,
            to: target,
            actor: actor.into(),
            note: note.into(),
            recorded_at_unix_s: unix_now_s(),
        });
        Ok(())
    }

    /// Advance by exactly one stage along the canonical 9-stage sequence.
    pub fn advance_next(
        &mut self,
        actor: impl Into<String>,
        note: impl Into<String>,
    ) -> Result<QprodStage, String> {
        let next = self.current_stage.next().ok_or_else(|| {
            format!(
                "Pipeline is already at terminal stage {}",
                self.current_stage.code()
            )
        })?;
        self.advance_to(next, actor, note)?;
        Ok(next)
    }

    /// Save the ledger as pretty-printed UTF-8 JSON.
    pub fn save_json(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed creating ledger directory: {e}"))?;
            }
        }
        let data = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed serializing qprod ledger JSON: {e}"))?;
        std::fs::write(path, data.as_bytes())
            .map_err(|e| format!("Failed writing qprod ledger '{}': {e}", path.display()))
    }

    /// Load a persisted ledger from UTF-8 JSON.
    pub fn load_json(path: &Path) -> Result<Self, String> {
        let raw = std::fs::read_to_string(path)
            .map_err(|e| format!("Failed reading qprod ledger '{}': {e}", path.display()))?;
        serde_json::from_str(&raw)
            .map_err(|e| format!("Invalid qprod ledger JSON '{}': {e}", path.display()))
    }

    /// Render a deterministic UTF-8 `yaml-ld-q42` v2 representation of this ledger.
    pub fn to_yaml_ld_q42(&self) -> String {
        let mut out = String::new();
        out.push_str("# QualiaDB v1.9 qprod Pipeline Ledger (yaml-ld-q42)\n");
        out.push_str(&format!("\"@context\": \"{}\"\n", QPROD_NAMESPACE_IRI));
        out.push_str(&format!("schema: \"{}\"\n", self.schema));
        out.push_str(&format!("chronicle_did: \"{}\"\n", self.chronicle_did));
        out.push_str(&format!("title: \"{}\"\n", self.title.replace('"', "\\\"")));
        out.push_str(&format!(
            "subject_kind: \"{}\"\n",
            self.subject_kind.display_label()
        ));
        out.push_str(&format!(
            "subject_code: \"{}\"\n",
            self.subject_kind.short_code()
        ));
        out.push_str(&format!("current_stage: \"{}\"\n", self.current_stage.code()));
        out.push_str(&format!(
            "current_stage_curie: \"{}\"\n",
            self.current_stage.curie()
        ));
        out.push_str(&format!(
            "target_maturity: \"{}\"\n",
            self.target_maturity.as_canonical_tag()
        ));
        out.push_str(&format!("acceptance_passed: {}\n", self.acceptance_passed));
        if let Some(ref digest) = self.acceptance_digest_sha256 {
            out.push_str(&format!("acceptance_digest_sha256: \"{digest}\"\n"));
        }
        if let Some(ref hmc) = self.sealed_hmc_path {
            out.push_str(&format!("sealed_hmc_path: \"{}\"\n", hmc.replace('\\', "/")));
        }
        if let Some(ref sha) = self.sealed_hmc_sha256 {
            out.push_str(&format!("sealed_hmc_sha256: \"{sha}\"\n"));
        }
        if let Some(ref halt) = self.safeguard_halt_reason {
            out.push_str(&format!(
                "safeguard_halt_reason: \"{}\"\n",
                halt.replace('"', "\\\"")
            ));
        }
        out.push_str(&format!("transition_count: {}\n", self.history.len()));
        out
    }

    /// Write the `yaml-ld-q42` v2 companion view of this ledger.
    pub fn save_yaml_ld_q42(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed creating yaml-ld-q42 directory: {e}"))?;
            }
        }
        std::fs::write(path, self.to_yaml_ld_q42().as_bytes())
            .map_err(|e| format!("Failed writing yaml-ld-q42 '{}': {e}", path.display()))
    }
}
