// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Zero-float gamification, production benchmark, rubric scoring, evidence
//! grounding, and provenance league engine for Webizen AI Synth.

pub mod adapters;
pub mod arena_mechanics;
pub mod awards;
pub mod behavior_harness;
pub mod capability_audit;
pub mod coop;
pub mod distillation;
pub mod escrow;
pub mod evidence_grounding;
pub mod guidance_card;
pub mod league;
pub mod logic_analysis;
pub mod model;
pub mod progression;
pub mod proof_bundle;
pub mod scorecard;
pub mod scoring;
pub mod slashes;
pub mod space_spectral_audit;
pub mod studio_core;
pub mod studio_scorecard;
pub mod triage_profiles;
pub mod types;
pub mod work_rubrics;

pub use types::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bankers_rounding_exact_half_to_even() {
        assert_eq!(div_round_bankers_u128(0, 2), 0);
        assert_eq!(div_round_bankers_u128(1, 2), 0);
        assert_eq!(div_round_bankers_u128(3, 2), 2);
        assert_eq!(div_round_bankers_u128(5, 2), 2);
        assert_eq!(div_round_bankers_u128(7, 2), 4);
        assert_eq!(div_round_bankers_u128(25, 10), 2);
        assert_eq!(div_round_bankers_u128(35, 10), 4);
        assert_eq!(div_round_bankers_u128(2, 3), 1);
        assert_eq!(div_round_bankers_u128(1, 3), 0);
        // Overflow-free boundary checks at u128::MAX
        assert_eq!(div_round_bankers_u128(u128::MAX, u128::MAX), 1);
        assert_eq!(div_round_bankers_u128(u128::MAX - 1, u128::MAX), 1);
        assert_eq!(div_round_bankers_u128(u128::MAX, 1), u128::MAX);
        assert_eq!(div_round_bankers_u128(u128::MAX, 2), (u128::MAX / 2) + 1);
        assert!(matches!(
            checked_div_round_bankers_u128(1, 0),
            Err(GamError::DivisionByZero)
        ));
    }

    #[test]
    fn natural_person_never_slashable() {
        assert!(!ActorKind::NaturalPerson.is_slashable());
        assert!(ActorKind::ModelProcessAgent.is_slashable());
    }

    #[test]
    fn unit_tag_firewall_is_strict() {
        assert!(check_point_unit_firewall(UnitTag::ProductionPointUnit).is_ok());
        for forbidden in [
            UnitTag::ContributionProvenanceUnit,
            UnitTag::ResourceObservationUnit,
            UnitTag::FiduciarySettlementUnit,
            UnitTag::FiniteRecoveryShare,
        ] {
            assert!(matches!(
                check_point_unit_firewall(forbidden),
                Err(GamError::UnitConflationViolation(_))
            ));
        }
    }

    #[test]
    fn gravity_regimes_waiver_and_nominal_values() {
        assert!(!GravityRegime::EarthStandardG.waives_b1_ground_gap());
        assert!(!GravityRegime::LunarLowG.waives_b1_ground_gap());
        assert!(!GravityRegime::MartianLowG.waives_b1_ground_gap());
        assert!(!GravityRegime::HighGPlanetary.waives_b1_ground_gap());
        assert!(GravityRegime::ZeroGMicrogravity.waives_b1_ground_gap());
        assert!(GravityRegime::OrbitalKeplerianNBody.waives_b1_ground_gap());
        assert!(GravityRegime::RelativisticFrame.waives_b1_ground_gap());

        assert_eq!(GravityRegime::EarthStandardG.nominal_gravity_mm_per_s2(), Some(9_807));
        assert_eq!(GravityRegime::LunarLowG.nominal_gravity_mm_per_s2(), Some(1_620));
        assert_eq!(GravityRegime::MartianLowG.nominal_gravity_mm_per_s2(), Some(3_721));
        assert_eq!(GravityRegime::HighGPlanetary.nominal_gravity_mm_per_s2(), None);
        assert_eq!(GravityRegime::ZeroGMicrogravity.nominal_gravity_mm_per_s2(), Some(0));
        assert_eq!(GravityRegime::OrbitalKeplerianNBody.nominal_gravity_mm_per_s2(), Some(0));
        assert_eq!(GravityRegime::RelativisticFrame.nominal_gravity_mm_per_s2(), None);

        let parsed: GravityRegime = serde_json::from_str("\"ZeroG_Microgravity\"").unwrap();
        assert_eq!(parsed, GravityRegime::ZeroGMicrogravity);
    }

    #[test]
    fn sha256_hex_and_validation() {
        let empty = sha256_hex(b"");
        assert_eq!(
            empty,
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert!(is_valid_sha256_hex(&empty));
        assert!(!is_valid_sha256_hex(&empty.to_ascii_uppercase()));
        assert!(!is_valid_sha256_hex(&empty[..63]));
        assert!(!is_valid_sha256_hex(&format!("{empty}a")));
        assert!(!is_valid_sha256_hex(&format!("g{}", &empty[1..])));
    }

    #[test]
    fn tier_caps_and_thresholds() {
        assert_eq!(AwardTier::Bronze.bonus_cap_pts(), 40);
        assert_eq!(AwardTier::Silver.bonus_cap_pts(), 75);
        assert_eq!(AwardTier::Gold.bonus_cap_pts(), 120);
        assert_eq!(AwardTier::Platinum.bonus_cap_pts(), 180);
        assert_eq!(AwardTier::StewardOrCampaign.bonus_cap_pts(), 250);

        assert_eq!(ComplexityTier::TierSMicro.survival_event_threshold(), 10);
        assert_eq!(ComplexityTier::TierMStandard.survival_event_threshold(), 15);
        assert_eq!(ComplexityTier::TierLHero.survival_event_threshold(), 25);
        assert_eq!(ComplexityTier::TierXLChronicle.survival_event_threshold(), 40);

        assert_eq!(ComplexityTier::TierSMicro.min_capability_bps(), 6_000);
        assert_eq!(ComplexityTier::TierMStandard.min_capability_bps(), 7_000);
        assert_eq!(ComplexityTier::TierLHero.min_capability_bps(), 7_500);
        assert_eq!(ComplexityTier::TierXLChronicle.min_capability_bps(), 8_000);

        assert!(!SlashViolationClass::PrematureCompletion.is_fraud());
        assert!(!SlashViolationClass::EvidenceNeglect.is_fraud());
        assert!(SlashViolationClass::FraudSpoofing.is_fraud());
        assert_eq!(clamp_bps(12_500), BPS_ONE);
        assert_eq!(clamp_bps(4_200), 4_200);
    }
}
