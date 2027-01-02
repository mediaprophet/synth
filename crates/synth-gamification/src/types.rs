// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Canonical zero-float primitives, constants, errors, and domain enums shared
//! across all `synth-gamification` modules.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

/// Exact basis-points unit (`10_000 bps = 100.00% = 1.00x`).
pub const BPS_ONE: u64 = 10_000;

/// Per-attempt cap on non-fraud AI slash points (`min(40% base, 250 pts)`).
pub const MAX_NON_FRAUD_SLASH_PTS: u128 = 250;

/// Per-attempt cap on non-fraud AI slashes as a fraction of base points (`40.00%`).
pub const MAX_NON_FRAUD_SLASH_BPS: u64 = 4_000;

/// Maximum permitted relative symplectic orbital energy drift (`1.00%`).
pub const MAX_ORBITAL_ENERGY_DRIFT_BPS: u64 = 100;

/// Errors returned by `synth-gamification` validators and engines.
#[derive(Debug, Error)]
pub enum GamError {
    #[error("division by zero")]
    DivisionByZero,
    #[error("invalid SHA-256 digest: {0}")]
    InvalidDigest(String),
    #[error("dependency cycle detected: {0}")]
    CycleDetected(String),
    #[error("weight sum mismatch: expected {expected} bps, got {actual} bps")]
    WeightSumMismatch { expected: u64, actual: u64 },
    #[error("missing mandatory metric: {0}")]
    MissingMandatoryMetric(String),
    #[error("human protection violation: {0}")]
    HumanProtectionViolation(String),
    #[error("unit conflation violation: {0}")]
    UnitConflationViolation(String),
    #[error("invalid YAML: {0}")]
    InvalidYaml(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("serialization error: {0}")]
    Serialization(String),
    #[error("invariant violation: {0}")]
    Invariant(String),
}

/// Overflow-free exact round-half-to-even (banker's rounding) for `u128`.
pub fn checked_div_round_bankers_u128(num: u128, den: u128) -> Result<u128, GamError> {
    if den == 0 {
        return Err(GamError::DivisionByZero);
    }
    let q = num / den;
    let r = num % den;
    let half = den / 2;
    let round_up = if den.is_multiple_of(2) {
        r > half || (r == half && (q & 1) == 1)
    } else {
        r > half
    };
    Ok(if round_up { q + 1 } else { q })
}

/// Exact round-half-to-even (banker's rounding) for `u128`.
///
/// Panics if `den == 0`. Use [`checked_div_round_bankers_u128`] when `den` is untrusted.
pub fn div_round_bankers_u128(num: u128, den: u128) -> u128 {
    checked_div_round_bankers_u128(num, den).expect("div_round_bankers_u128: division by zero")
}

/// Clamp a basis-points value into `[0, BPS_ONE]`.
pub fn clamp_bps(v: u64) -> u64 {
    v.min(BPS_ONE)
}

/// Compute lowercase 64-char SHA-256 hex digest of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

/// Return `true` iff `s` is an exact 64-character lowercase hexadecimal SHA-256 digest.
pub fn is_valid_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Distinguishes natural persons (protected from slashing) from model/process agents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ActorKind {
    NaturalPerson,
    ModelProcessAgent,
}

impl ActorKind {
    /// Slashing, quarantine, and token penalties apply strictly to `ModelProcessAgent`.
    pub fn is_slashable(self) -> bool {
        matches!(self, Self::ModelProcessAgent)
    }
}

/// Complexity tiers governing survival-event vesting and minimum capability floors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ComplexityTier {
    TierSMicro,
    TierMStandard,
    TierLHero,
    TierXLChronicle,
}

impl ComplexityTier {
    /// Substantive downstream survival events required alongside the 72h escrow window.
    pub fn survival_event_threshold(self) -> u64 {
        match self {
            Self::TierSMicro => 10,
            Self::TierMStandard => 15,
            Self::TierLHero => 25,
            Self::TierXLChronicle => 40,
        }
    }

    /// Minimum capability utilization composite (in bps) required for the tier.
    pub fn min_capability_bps(self) -> u64 {
        match self {
            Self::TierSMicro => 6_000,
            Self::TierMStandard => 7_000,
            Self::TierLHero => 7_500,
            Self::TierXLChronicle => 8_000,
        }
    }
}

/// Custom award rarity tiers and maximum bonus point caps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AwardTier {
    Bronze,
    Silver,
    Gold,
    Platinum,
    StewardOrCampaign,
}

impl AwardTier {
    /// Maximum bonus `ProductionPointUnit` grant permitted for this tier.
    pub fn bonus_cap_pts(self) -> u128 {
        match self {
            Self::Bronze => 40,
            Self::Silver => 75,
            Self::Gold => 120,
            Self::Platinum => 180,
            Self::StewardOrCampaign => 250,
        }
    }
}

/// Fourteen canonical AI violation classes (`ModelProcessAgent` only).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SlashViolationClass {
    PrematureCompletion,
    ShaderBypass,
    TokenChurn,
    VerificationEscape,
    EvidenceOmission,
    TargetArtDivergence,
    OptimisationBudget,
    LicensingProvenance,
    ArchitecturalPurity,
    Calibration,
    BehavioralContract,
    CapabilityUnderutilization,
    EvidenceNeglect,
    FraudSpoofing,
}

impl SlashViolationClass {
    /// Returns `true` for intentional fraud/spoofing, exempt from the non-fraud slash cap.
    pub fn is_fraud(self) -> bool {
        matches!(self, Self::FraudSpoofing)
    }
}

/// Gravity and reference-frame regimes governing `B1` ground-gap rules and `B15` checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum GravityRegime {
    EarthStandardG,
    LunarLowG,
    MartianLowG,
    HighGPlanetary,
    #[serde(alias = "ZeroG_Microgravity")]
    ZeroGMicrogravity,
    OrbitalKeplerianNBody,
    RelativisticFrame,
}

impl GravityRegime {
    /// Free-fall, microgravity, and relativistic frames waive terrestrial `B1` floor grounding.
    pub fn waives_b1_ground_gap(self) -> bool {
        matches!(
            self,
            Self::ZeroGMicrogravity | Self::OrbitalKeplerianNBody | Self::RelativisticFrame
        )
    }

    /// Nominal gravitational acceleration in `mm/s²`, or `None` when contract/frame-declared.
    pub fn nominal_gravity_mm_per_s2(self) -> Option<u64> {
        match self {
            Self::EarthStandardG => Some(9_807),
            Self::LunarLowG => Some(1_620),
            Self::MartianLowG => Some(3_721),
            Self::HighGPlanetary => None,
            Self::ZeroGMicrogravity | Self::OrbitalKeplerianNBody => Some(0),
            Self::RelativisticFrame => None,
        }
    }
}

/// Four canonical metric polarity curves (Doc 16).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MetricPolarity {
    HigherIsBetter,
    LowerIsBetter,
    TargetBandFuzzy,
    ParetoRatioEfficiency,
}

/// Representation mode distinguishing analytic `HOLO` proxies from meshes (Doc 16).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum RepresentationMode {
    AnalyticHoloProxy,
    PolygonalMesh,
    HybridHoloMesh,
}

/// Evidence vault grounding profiles (`E1`–`E5` plus fictional-world exemption, Docs 17–18).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum EvidenceProfileKind {
    SpeciesTaxon,
    EarthTerrainGis,
    HistoricalRepresentation,
    EngineeredReference,
    SpaceAstrophysical,
    FictionalWorldCanon,
}

/// Six universal cross-domain assessment meta-dimensions (Doc 14).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MetaDimensionId {
    StructuralIntegrity,
    FidelityAndAccuracy,
    OriginalityVsSynthesis,
    ProvenanceAndAttribution,
    UsabilityAndInteroperability,
    EthicsAndRightsCompliance,
}

/// Eleven canonical cross-domain work assessment profiles (Doc 14).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum WorkProfileId {
    LiteraryBook,
    MonographNonFiction,
    VisualFineArt,
    Spatial3DModel,
    EncyclopediaReference,
    ScientificPaper,
    InteractiveQapSoftware,
    MusicalSpatialAudioWork,
    FilmAnimationChronicle,
    DatasetOntologyCorpus,
    EngineeringCadDfmSimulation,
}

/// Six originality/synthesis mandates preventing rubric inversion (Doc 14).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum OriginalityPolarity {
    OriginalVoicePreferred,
    CreativeInnovationPreferred,
    NeutralSynthesisRequired,
    NoveltyOrReplicationRequired,
    FidelityLocked,
    SpecificationLocked,
}

/// Nine canonical production lifecycle stages aligned with `qprod:STAGE-1..STAGE-9`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ProductionStage {
    Discover,
    TargetArt,
    Plan,
    Author,
    Verify,
    Actuate,
    Accept,
    Optimise,
    SealStream,
}

/// Unit tags enforcing the strict firewall between points and settlement units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum UnitTag {
    ProductionPointUnit,
    ContributionProvenanceUnit,
    ResourceObservationUnit,
    FiduciarySettlementUnit,
    FiniteRecoveryShare,
}

/// Rejects any attempt to conflate non-`ProductionPointUnit` tags into point accounting.
pub fn check_point_unit_firewall(tag: UnitTag) -> Result<(), GamError> {
    match tag {
        UnitTag::ProductionPointUnit => Ok(()),
        other => Err(GamError::UnitConflationViolation(format!(
            "{other:?} cannot enter ProductionPointUnit accounting"
        ))),
    }
}
