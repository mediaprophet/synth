// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Eight zero-decay human craft discipline tracks, 6-tier monotonic mastery
//! progression, natural-person protection invariants, and verified negative
//! finding accounting (Doc 10). Zero floating-point arithmetic is permitted.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::types::{div_round_bankers_u128, is_valid_sha256_hex, ActorKind, GamError, BPS_ONE};

pub const MAX_NEGATIVE_FINDING_CREDIT_PTS: u128 = 40;
pub const MAX_NEGATIVE_FINDINGS_PER_OBJECTIVE_PTS: u128 = 80;
pub const NEGATIVE_FINDING_SHARE_BPS: u64 = 2_500;
pub const OBJECTIVE_NEGATIVE_CAP_BPS: u64 = 5_000;

/// Eight parallel, zero-decay human craft discipline tracks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CraftTrackId {
    TrackResearchProvenance,
    TrackVisualDirection,
    TrackSpatialGeometry,
    TrackSpectralLookDev,
    TrackKineticsAcoustics,
    TrackOntologySystems,
    TrackPerformanceCraft,
    TrackEditorialScholarship,
}

impl CraftTrackId {
    pub const ALL: [CraftTrackId; 8] = [
        Self::TrackResearchProvenance,
        Self::TrackVisualDirection,
        Self::TrackSpatialGeometry,
        Self::TrackSpectralLookDev,
        Self::TrackKineticsAcoustics,
        Self::TrackOntologySystems,
        Self::TrackPerformanceCraft,
        Self::TrackEditorialScholarship,
    ];

    pub fn curie(self) -> &'static str {
        match self {
            Self::TrackResearchProvenance => "synthg:TrackResearchOntology",
            Self::TrackVisualDirection => "synthg:TrackLookDevTargetArt",
            Self::TrackSpatialGeometry => "synthg:TrackHoloGeometry",
            Self::TrackSpectralLookDev => "synthg:TrackSpectralShaders",
            Self::TrackKineticsAcoustics => "synthg:TrackAcousticsKinetics",
            Self::TrackOntologySystems => "synthg:TrackSystemsOptimisation",
            Self::TrackPerformanceCraft => "synthg:TrackStewardshipReview",
            Self::TrackEditorialScholarship => "synthg:TrackEditorialScholarship",
        }
    }
}

/// Six-tier zero-decay mastery curve derived monotonically from cumulative points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MasteryTier {
    Apprentice,
    Practitioner,
    Artisan,
    SeniorCraftsperson,
    Master,
    Fellow,
}

impl MasteryTier {
    pub fn min_pts(self) -> u128 {
        match self {
            Self::Apprentice => 0,
            Self::Practitioner => 500,
            Self::Artisan => 2_000,
            Self::SeniorCraftsperson => 6_000,
            Self::Master => 15_000,
            Self::Fellow => 35_000,
        }
    }

    pub fn from_progress_pts(pts: u128) -> Self {
        if pts >= 35_000 { Self::Fellow }
        else if pts >= 15_000 { Self::Master }
        else if pts >= 6_000 { Self::SeniorCraftsperson }
        else if pts >= 2_000 { Self::Artisan }
        else if pts >= 500 { Self::Practitioner }
        else { Self::Apprentice }
    }

    pub fn next_tier(self) -> Option<Self> {
        match self {
            Self::Apprentice => Some(Self::Practitioner),
            Self::Practitioner => Some(Self::Artisan),
            Self::Artisan => Some(Self::SeniorCraftsperson),
            Self::SeniorCraftsperson => Some(Self::Master),
            Self::Master => Some(Self::Fellow),
            Self::Fellow => None,
        }
    }

    /// Live "Next-Tier Delta" hint: `(next_tier, remaining_pts)`.
    pub fn pts_to_next_tier(pts: u128) -> Option<(Self, u128)> {
        Self::from_progress_pts(pts)
            .next_tier()
            .map(|next| (next, next.min_pts().saturating_sub(pts)))
    }
}

/// Per-track zero-decay standing inside a [`HumanCraftProfile`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackStanding {
    pub progress_pts: u128,
    pub tier: MasteryTier,
    pub verified_objectives: u64,
}

impl Default for TrackStanding {
    fn default() -> Self {
        Self { progress_pts: 0, tier: MasteryTier::Apprentice, verified_objectives: 0 }
    }
}

/// Non-coercive, zero-slash, zero-quarantine craft profile for a `NaturalPerson`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HumanCraftProfile {
    pub contributor_id: String,
    pub actor: ActorKind,
    pub tracks: BTreeMap<CraftTrackId, TrackStanding>,
    pub clean_handoff_count: u64,
    pub negative_findings_count: u64,
    pub research_integrity_credit_pts: u128,
}

impl HumanCraftProfile {
    /// Construct a validated craft profile strictly for [`ActorKind::NaturalPerson`].
    pub fn new(contributor_id: impl Into<String>, actor: ActorKind) -> Result<Self, GamError> {
        let contributor_id = contributor_id.into();
        if actor != ActorKind::NaturalPerson {
            return Err(GamError::Invariant("HumanCraftProfile requires ActorKind::NaturalPerson".into()));
        }
        if contributor_id.trim().is_empty() {
            return Err(GamError::Invariant("HumanCraftProfile contributor_id must not be empty".into()));
        }
        let tracks = CraftTrackId::ALL.into_iter().map(|t| (t, TrackStanding::default())).collect();
        Ok(Self {
            contributor_id,
            actor,
            tracks,
            clean_handoff_count: 0,
            negative_findings_count: 0,
            research_integrity_credit_pts: 0,
        })
    }

    /// Re-verify human-agency and non-decay invariants (e.g. after deserialization).
    pub fn validate(&self) -> Result<(), GamError> {
        if self.actor != ActorKind::NaturalPerson {
            return Err(GamError::Invariant("HumanCraftProfile requires ActorKind::NaturalPerson".into()));
        }
        if self.contributor_id.trim().is_empty() {
            return Err(GamError::Invariant("HumanCraftProfile contributor_id must not be empty".into()));
        }
        for (track, standing) in &self.tracks {
            if standing.tier < MasteryTier::from_progress_pts(standing.progress_pts) {
                return Err(GamError::Invariant(format!(
                    "track {track:?} tier {:?} violates zero-decay invariant for {} pts",
                    standing.tier, standing.progress_pts
                )));
            }
        }
        Ok(())
    }

    pub fn standing(&self, track: CraftTrackId) -> TrackStanding {
        self.tracks.get(&track).copied().unwrap_or_default()
    }

    pub fn total_progress_pts(&self) -> u128 {
        self.tracks.values().fold(0u128, |acc, s| acc.saturating_add(s.progress_pts))
    }
}

/// Award progress points on one human craft track with saturating arithmetic and
/// strictly monotonic (zero-decay) tier upgrades.
pub fn award_track_progress(
    profile: &mut HumanCraftProfile,
    track: CraftTrackId,
    delta_pts: u128,
) -> Result<MasteryTier, GamError> {
    profile.validate()?;
    let standing = profile.tracks.entry(track).or_default();
    standing.progress_pts = standing.progress_pts.saturating_add(delta_pts);
    if delta_pts > 0 {
        standing.verified_objectives = standing.verified_objectives.saturating_add(1);
    }
    let computed = MasteryTier::from_progress_pts(standing.progress_pts);
    if computed > standing.tier {
        standing.tier = computed;
    }
    Ok(standing.tier)
}

/// Closed 6-class SHACL enum for reproducible negative findings (`VerifiedNegativeFindingShape`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum NegativeHypothesisClass {
    ShaderPrecisionLimit,
    PhysicalInfeasibility,
    LicensingIncompatibility,
    MemoryBoundExceeded,
    BiologicalTaxonConflict,
    NumericalInstability,
}

/// Verified negative research or engineering finding (Doc 10 §4.3).
/// Grants `<= 40` `ResearchIntegrityCredit` points to human contributors and `0` AI league pts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerifiedNegativeFinding {
    pub finding_id: String,
    pub objective_id: String,
    pub author_id: String,
    pub attester_id: String,
    pub attester_actor: ActorKind,
    pub hypothesis_sha256: String,
    pub hypothesis_class: NegativeHypothesisClass,
    pub research_integrity_credit_pts: u128,
    pub ai_league_pts: u128,
}

impl VerifiedNegativeFinding {
    /// Compute capped `ResearchIntegrityCredit` (`min(25% * base_pts, 40)`).
    pub fn compute_credit_pts(objective_base_pts: u128) -> u128 {
        if objective_base_pts >= 160 {
            return MAX_NEGATIVE_FINDING_CREDIT_PTS;
        }
        div_round_bankers_u128(
            objective_base_pts * (NEGATIVE_FINDING_SHARE_BPS as u128),
            BPS_ONE as u128,
        )
        .min(MAX_NEGATIVE_FINDING_CREDIT_PTS)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn new(
        finding_id: impl Into<String>,
        objective_id: impl Into<String>,
        author_id: impl Into<String>,
        attester_id: impl Into<String>,
        attester_actor: ActorKind,
        hypothesis_sha256: impl Into<String>,
        hypothesis_class: NegativeHypothesisClass,
        objective_base_pts: u128,
    ) -> Result<Self, GamError> {
        let finding = Self {
            finding_id: finding_id.into(),
            objective_id: objective_id.into(),
            author_id: author_id.into(),
            attester_id: attester_id.into(),
            attester_actor,
            hypothesis_sha256: hypothesis_sha256.into(),
            hypothesis_class,
            research_integrity_credit_pts: Self::compute_credit_pts(objective_base_pts),
            ai_league_pts: 0,
        };
        finding.validate()?;
        Ok(finding)
    }

    /// Validate human attester, digest, non-self attestation, `<= 40` cap, and 0 AI pts.
    pub fn validate(&self) -> Result<(), GamError> {
        if self.attester_actor != ActorKind::NaturalPerson {
            return Err(GamError::Invariant(
                "VerifiedNegativeFinding requires ActorKind::NaturalPerson attester".into(),
            ));
        }
        if [&self.finding_id, &self.objective_id, &self.author_id, &self.attester_id]
            .iter()
            .any(|s| s.trim().is_empty())
        {
            return Err(GamError::Invariant("VerifiedNegativeFinding identifiers must not be empty".into()));
        }
        if self.author_id.trim().eq_ignore_ascii_case(self.attester_id.trim()) {
            return Err(GamError::Invariant(
                "VerifiedNegativeFinding requires independent non-self attestation".into(),
            ));
        }
        if !is_valid_sha256_hex(&self.hypothesis_sha256) {
            return Err(GamError::InvalidDigest(self.hypothesis_sha256.clone()));
        }
        if self.research_integrity_credit_pts > MAX_NEGATIVE_FINDING_CREDIT_PTS {
            return Err(GamError::Invariant(format!(
                "research_integrity_credit_pts {} exceeds cap {}",
                self.research_integrity_credit_pts, MAX_NEGATIVE_FINDING_CREDIT_PTS
            )));
        }
        if self.ai_league_pts != 0 {
            return Err(GamError::Invariant(
                "VerifiedNegativeFinding must grant zero AI league points".into(),
            ));
        }
        Ok(())
    }

    /// Credit `ResearchIntegrityCredit` to the matching `NaturalPerson` craft profile.
    pub fn apply_to_profile(&self, profile: &mut HumanCraftProfile) -> Result<u128, GamError> {
        self.validate()?;
        profile.validate()?;
        if !profile.contributor_id.trim().eq_ignore_ascii_case(self.author_id.trim()) {
            return Err(GamError::Invariant(
                "VerifiedNegativeFinding author_id does not match profile contributor_id".into(),
            ));
        }
        profile.research_integrity_credit_pts = profile
            .research_integrity_credit_pts
            .saturating_add(self.research_integrity_credit_pts);
        profile.negative_findings_count = profile.negative_findings_count.saturating_add(1);
        Ok(self.research_integrity_credit_pts)
    }
}

/// Enforce `HACK-09` anti-farming rules across findings on one objective:
/// max 1 finding per `NegativeHypothesisClass` and total `<= min(50% base, 80)`.
pub fn validate_objective_negative_findings(
    objective_base_pts: u128,
    findings: &[VerifiedNegativeFinding],
) -> Result<u128, GamError> {
    let mut seen_classes = BTreeSet::new();
    let mut total_pts = 0u128;
    for finding in findings {
        finding.validate()?;
        if !seen_classes.insert(finding.hypothesis_class) {
            return Err(GamError::Invariant(format!(
                "duplicate negative finding class {:?} on objective {}",
                finding.hypothesis_class, finding.objective_id
            )));
        }
        total_pts = total_pts.saturating_add(finding.research_integrity_credit_pts);
    }
    let obj_cap = if objective_base_pts >= 160 {
        MAX_NEGATIVE_FINDINGS_PER_OBJECTIVE_PTS
    } else {
        div_round_bankers_u128(
            objective_base_pts * (OBJECTIVE_NEGATIVE_CAP_BPS as u128),
            BPS_ONE as u128,
        )
        .min(MAX_NEGATIVE_FINDINGS_PER_OBJECTIVE_PTS)
    };
    Ok(total_pts.min(obj_cap))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::sha256_hex;

    #[test]
    fn craft_profile_rejects_model_agent_and_tracks_all_eight_disciplines() {
        assert_eq!(CraftTrackId::ALL.len(), 8);
        assert!(matches!(HumanCraftProfile::new("a", ActorKind::ModelProcessAgent), Err(GamError::Invariant(_))));
        assert!(matches!(HumanCraftProfile::new("   ", ActorKind::NaturalPerson), Err(GamError::Invariant(_))));

        let mut profile = HumanCraftProfile::new("did:qi:alice", ActorKind::NaturalPerson).unwrap();
        assert_eq!(profile.tracks.len(), 8);
        for track in CraftTrackId::ALL {
            assert_eq!(profile.standing(track).tier, MasteryTier::Apprentice);
            assert!(track.curie().starts_with("synthg:Track"));
        }

        profile.actor = ActorKind::ModelProcessAgent;
        assert!(matches!(
            award_track_progress(&mut profile, CraftTrackId::TrackSpatialGeometry, 100),
            Err(GamError::Invariant(_))
        ));
    }

    #[test]
    fn mastery_curve_is_zero_decay_monotonic_and_saturating() {
        let mut p = HumanCraftProfile::new("did:qi:bob", ActorKind::NaturalPerson).unwrap();
        let t = CraftTrackId::TrackSpectralLookDev;

        assert_eq!(award_track_progress(&mut p, t, 499).unwrap(), MasteryTier::Apprentice);
        assert_eq!(MasteryTier::pts_to_next_tier(499), Some((MasteryTier::Practitioner, 1)));
        assert_eq!(award_track_progress(&mut p, t, 1).unwrap(), MasteryTier::Practitioner);
        assert_eq!(award_track_progress(&mut p, t, 1_500).unwrap(), MasteryTier::Artisan);
        assert_eq!(award_track_progress(&mut p, t, 4_000).unwrap(), MasteryTier::SeniorCraftsperson);
        assert_eq!(award_track_progress(&mut p, t, 9_000).unwrap(), MasteryTier::Master);
        assert_eq!(award_track_progress(&mut p, t, 20_000).unwrap(), MasteryTier::Fellow);
        assert_eq!(MasteryTier::pts_to_next_tier(35_000), None);

        // Zero delta never decays tier; u128::MAX saturates safely.
        assert_eq!(award_track_progress(&mut p, t, 0).unwrap(), MasteryTier::Fellow);
        assert_eq!(award_track_progress(&mut p, t, u128::MAX).unwrap(), MasteryTier::Fellow);
        assert_eq!(p.standing(t).progress_pts, u128::MAX);
        assert_eq!(p.total_progress_pts(), u128::MAX);
    }

    #[test]
    fn craft_track_curies_match_canonical_n3_iris_verbatim() {
        let expected = [
            (CraftTrackId::TrackResearchProvenance, "synthg:TrackResearchOntology"),
            (CraftTrackId::TrackVisualDirection, "synthg:TrackLookDevTargetArt"),
            (CraftTrackId::TrackSpatialGeometry, "synthg:TrackHoloGeometry"),
            (CraftTrackId::TrackSpectralLookDev, "synthg:TrackSpectralShaders"),
            (CraftTrackId::TrackKineticsAcoustics, "synthg:TrackAcousticsKinetics"),
            (CraftTrackId::TrackOntologySystems, "synthg:TrackSystemsOptimisation"),
            (CraftTrackId::TrackPerformanceCraft, "synthg:TrackStewardshipReview"),
            (CraftTrackId::TrackEditorialScholarship, "synthg:TrackEditorialScholarship"),
        ];
        assert_eq!(CraftTrackId::ALL.len(), expected.len());
        let mut seen_curies = BTreeSet::new();
        for (idx, (track, curie)) in expected.iter().enumerate() {
            assert_eq!(CraftTrackId::ALL[idx], *track);
            assert_eq!(track.curie(), *curie);
            assert!(seen_curies.insert(track.curie()));
        }
    }

    #[test]
    fn verified_negative_finding_enforces_cap_digest_and_zero_ai_league_pts() {
        let h = sha256_hex(b"raymarch-precision-limit");
        let f = VerifiedNegativeFinding::new(
            "nf-1", "obj-4", "did:qi:carol", "did:qi:steward", ActorKind::NaturalPerson,
            h.clone(), NegativeHypothesisClass::ShaderPrecisionLimit, 1_000,
        ).unwrap();
        assert_eq!(f.research_integrity_credit_pts, 40);
        assert_eq!(f.ai_league_pts, 0);

        let mut bad_cap = f.clone();
        bad_cap.research_integrity_credit_pts = 41;
        assert!(matches!(bad_cap.validate(), Err(GamError::Invariant(_))));

        let mut bad_ai = f.clone();
        bad_ai.ai_league_pts = 1;
        assert!(matches!(bad_ai.validate(), Err(GamError::Invariant(_))));

        let ai_attester = VerifiedNegativeFinding::new(
            "nf-ai", "obj-4", "did:qi:carol", "did:qi:model-agent", ActorKind::ModelProcessAgent,
            h.clone(), NegativeHypothesisClass::NumericalInstability, 100,
        );
        assert!(matches!(ai_attester, Err(GamError::Invariant(_))));

        let empty_att = VerifiedNegativeFinding::new(
            "nf-empty", "obj-4", "did:qi:carol", "   ", ActorKind::NaturalPerson,
            h.clone(), NegativeHypothesisClass::NumericalInstability, 100,
        );
        assert!(matches!(empty_att, Err(GamError::Invariant(_))));

        let self_att = VerifiedNegativeFinding::new(
            "nf-2", "obj-4", "did:qi:Carol", " did:qi:carol ", ActorKind::NaturalPerson,
            h, NegativeHypothesisClass::NumericalInstability, 100,
        );
        assert!(matches!(self_att, Err(GamError::Invariant(_))));
        let bad_hash = VerifiedNegativeFinding::new(
            "nf-3", "obj-4", "did:qi:carol", "did:qi:steward", ActorKind::NaturalPerson,
            "bad", NegativeHypothesisClass::MemoryBoundExceeded, 100,
        );
        assert!(matches!(bad_hash, Err(GamError::InvalidDigest(_))));

        let mut profile = HumanCraftProfile::new("did:qi:carol", ActorKind::NaturalPerson).unwrap();
        let mut forged_ai = f.clone();
        forged_ai.attester_actor = ActorKind::ModelProcessAgent;
        assert!(matches!(forged_ai.validate(), Err(GamError::Invariant(_))));
        assert!(matches!(forged_ai.apply_to_profile(&mut profile), Err(GamError::Invariant(_))));
        assert!(matches!(validate_objective_negative_findings(1_000, &[forged_ai]), Err(GamError::Invariant(_))));

        assert_eq!(f.apply_to_profile(&mut profile).unwrap(), 40);
        assert_eq!(profile.research_integrity_credit_pts, 40);
        assert_eq!(profile.negative_findings_count, 1);

        let f2 = VerifiedNegativeFinding::new(
            "nf-4", "obj-4", "did:qi:carol", "did:qi:steward", ActorKind::NaturalPerson,
            sha256_hex(b"taxon"), NegativeHypothesisClass::BiologicalTaxonConflict, 1_000,
        ).unwrap();
        let f3 = VerifiedNegativeFinding::new(
            "nf-5", "obj-4", "did:qi:carol", "did:qi:steward", ActorKind::NaturalPerson,
            sha256_hex(b"mem"), NegativeHypothesisClass::MemoryBoundExceeded, 1_000,
        ).unwrap();
        assert_eq!(validate_objective_negative_findings(1_000, &[f.clone(), f2, f3]).unwrap(), 80);
        assert!(matches!(validate_objective_negative_findings(1_000, &[f.clone(), f]), Err(GamError::Invariant(_))));
    }
}
