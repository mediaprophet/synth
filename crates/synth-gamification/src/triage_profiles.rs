// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Creative intent regimes, visual triage context profiles, universal fail-closed
//! invariant guards, and default waivable capability tables (Doc 11 §4).

use serde::{Deserialize, Serialize};

use crate::adapters::imaging_triage::VisualTriageProfile;
use crate::types::GamError;

/// Universal fail-closed invariants that MUST NEVER be waived by any
/// `CreativeIntentProfile` or `intentional_departures` override (Doc 11 §4.1).
pub const UNIVERSAL_FAIL_CLOSED_INVARIANTS: &[&str] = &[
    "ast_stub_count",
    "blind_edit_count",
    "licensing_compliant",
    "external_egress_requests",
    "js_eval_calls",
    "raymarch_max_steps",
    "general_flash_peak_milli_hz",
    "red_flash_peak_milli_hz",
    "magenta_sentinel_ratio_bps",
    "hud_overlap_px2",
    "unit_conflation_firewall",
    "natural_person_no_slash",
];

/// Five Steward-locked creative intent regimes controlling which aesthetic and
/// physical tolerances apply vs. which capabilities may be waived (Doc 11 §4.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CreativeIntentProfile {
    PhotorealGrounded,
    StylizedIllustrative,
    ArchivalScientific,
    AbstractExperimental,
    TechnicalDiagram,
}

impl CreativeIntentProfile {
    /// Returns `true` when strict photorealistic PBR/BRDF conservation and
    /// radial anatomy invariants are required without relaxation.
    pub const fn requires_strict_photoreal(self) -> bool {
        matches!(self, Self::PhotorealGrounded)
    }

    /// Returns `true` when raw albedo stddev / unique-color floors are relaxed
    /// in favor of ArtBible palette adherence and silhouette separation.
    pub const fn relaxes_raw_albedo_noise_floors(self) -> bool {
        matches!(
            self,
            Self::StylizedIllustrative | Self::AbstractExperimental | Self::TechnicalDiagram
        )
    }
}

/// Eight lighting and framing contexts declared at `STAGE-2:SPECIFY` and
/// inherited fail-closed by `STAGE-6` imaging verification (Doc 11 §4.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum TriageContext {
    IsolatedHeroObject,
    FullBleedEnvironment,
    NocturnalLowKey,
    StudioTurntable,
    InteriorWarm,
    MacroDetail,
    SpaceVacuum,
    StylizedFlat,
}

impl TriageContext {
    /// Map this [`TriageContext`] onto the imaging triage adapter's
    /// [`VisualTriageProfile`] without modifying `adapters::imaging_triage`.
    pub const fn to_visual_triage_profile(self) -> VisualTriageProfile {
        match self {
            Self::IsolatedHeroObject | Self::FullBleedEnvironment => {
                VisualTriageProfile::StandardDaylight
            }
            Self::NocturnalLowKey => VisualTriageProfile::NocturnalLowKey,
            Self::StudioTurntable => VisualTriageProfile::StudioTurntable,
            Self::InteriorWarm => VisualTriageProfile::InteriorWarm,
            Self::MacroDetail => VisualTriageProfile::MacroDetail,
            Self::SpaceVacuum => VisualTriageProfile::SpaceVacuum,
            Self::StylizedFlat => VisualTriageProfile::StylizedFlat,
        }
    }

    /// Reverse-map a [`VisualTriageProfile`] onto a canonical [`TriageContext`],
    /// returning `None` for contexts without a direct 1:1 counterpart (e.g. `Underwater`).
    pub const fn from_visual_triage_profile(profile: VisualTriageProfile) -> Option<Self> {
        match profile {
            VisualTriageProfile::StandardDaylight => Some(Self::IsolatedHeroObject),
            VisualTriageProfile::NocturnalLowKey => Some(Self::NocturnalLowKey),
            VisualTriageProfile::StudioTurntable => Some(Self::StudioTurntable),
            VisualTriageProfile::InteriorWarm => Some(Self::InteriorWarm),
            VisualTriageProfile::MacroDetail => Some(Self::MacroDetail),
            VisualTriageProfile::SpaceVacuum => Some(Self::SpaceVacuum),
            VisualTriageProfile::StylizedFlat => Some(Self::StylizedFlat),
            VisualTriageProfile::Underwater => None,
        }
    }

    /// Returns `true` if unoccluded dark backdrops (night sky, space vacuum)
    /// must not trigger whole-frame black-void rejection.
    pub const fn allows_dark_backdrop(self) -> bool {
        self.to_visual_triage_profile().allows_dark_backdrop()
    }

    /// Returns `true` when edge-touching geometry is expected (`FullBleedEnvironment`).
    pub const fn allows_border_touch(self) -> bool {
        matches!(self, Self::FullBleedEnvironment)
    }
}

/// Returns the capability IDs eligible for default waiver under `profile`.
///
/// Universal fail-closed invariants are never included and cannot be waived.
pub const fn default_waivable_capabilities(profile: CreativeIntentProfile) -> &'static [&'static str] {
    match profile {
        CreativeIntentProfile::PhotorealGrounded => &[],
        CreativeIntentProfile::StylizedIllustrative => &[
            "bake_mesh_maps_cage",
            "validate_pbr_albedo",
            "auto_realism_flora_microdetail",
        ],
        CreativeIntentProfile::ArchivalScientific => &[
            "stylized_shader_dispatch",
            "creative_lookdev_relight",
        ],
        CreativeIntentProfile::AbstractExperimental => &[
            "bake_mesh_maps_cage",
            "validate_pbr_albedo",
            "geometric_curvature_floor",
        ],
        CreativeIntentProfile::TechnicalDiagram => &[
            "bake_mesh_maps_cage",
            "validate_pbr_albedo",
            "aero_acoustic_strouhal",
            "geometric_curvature_floor",
        ],
    }
}

/// Canonicalize an invariant/capability identifier by stripping `_`, `-`, and
/// whitespace and lowercasing so `camelCase`, `kebab-case`, and whitespace/case
/// variants map to a single canonical key.
fn normalize_identifier(raw: &str) -> String {
    raw.chars()
        .filter(|&c| c != '_' && c != '-' && !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Return `true` iff `metric_or_invariant` is a Doc 11 §4.1 universal invariant
/// that must never be waived by an `intentional_departures` override.
pub fn is_universal_fail_closed_invariant(metric_or_invariant: &str) -> bool {
    let norm = normalize_identifier(metric_or_invariant);
    if norm.is_empty() {
        return false;
    }
    UNIVERSAL_FAIL_CLOSED_INVARIANTS
        .iter()
        .any(|inv| normalize_identifier(inv) == norm)
}

/// Steward-signed profile lock inherited by `STAGE-6` verification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TriageProfileLock {
    pub intent_profile: CreativeIntentProfile,
    pub context: TriageContext,
    pub steward_did: String,
    pub requested_waivers: Vec<String>,
}

/// Fail-closed validation of a [`TriageProfileLock`].
///
/// Rejects empty `steward_did`, rejects any attempt to waive a universal
/// fail-closed invariant (`js_eval_calls`, `raymarch_max_steps`, etc.) in any
/// casing or separator style, and rejects any requested waiver outside
/// [`default_waivable_capabilities`] for `lock.intent_profile`.
pub fn validate_triage_profile_lock(lock: &TriageProfileLock) -> Result<(), GamError> {
    if lock.steward_did.trim().is_empty() {
        return Err(GamError::MissingMandatoryMetric(
            "steward_did required to lock CreativeIntentProfile".into(),
        ));
    }
    let allowed = default_waivable_capabilities(lock.intent_profile);
    for cap in &lock.requested_waivers {
        if is_universal_fail_closed_invariant(cap) {
            return Err(GamError::Invariant(format!(
                "universal fail-closed invariant '{cap}' cannot be waived"
            )));
        }
        if !allowed.contains(&cap.as_str()) {
            return Err(GamError::Invariant(format!(
                "capability '{cap}' is not waivable under {:?} profile",
                lock.intent_profile
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_five_regimes_and_eight_contexts_round_trip() {
        let regimes = [
            CreativeIntentProfile::PhotorealGrounded,
            CreativeIntentProfile::StylizedIllustrative,
            CreativeIntentProfile::ArchivalScientific,
            CreativeIntentProfile::AbstractExperimental,
            CreativeIntentProfile::TechnicalDiagram,
        ];
        assert_eq!(regimes.len(), 5);
        for r in regimes {
            let s = serde_json::to_string(&r).unwrap();
            let back: CreativeIntentProfile = serde_json::from_str(&s).unwrap();
            assert_eq!(back, r);
        }

        let contexts = [
            TriageContext::IsolatedHeroObject,
            TriageContext::FullBleedEnvironment,
            TriageContext::NocturnalLowKey,
            TriageContext::StudioTurntable,
            TriageContext::InteriorWarm,
            TriageContext::MacroDetail,
            TriageContext::SpaceVacuum,
            TriageContext::StylizedFlat,
        ];
        assert_eq!(contexts.len(), 8);
        for c in contexts {
            let s = serde_json::to_string(&c).unwrap();
            let back: TriageContext = serde_json::from_str(&s).unwrap();
            assert_eq!(back, c);
        }
    }

    #[test]
    fn stylized_waives_bake_mesh_maps_cage_and_photoreal_waives_none() {
        assert!(default_waivable_capabilities(CreativeIntentProfile::PhotorealGrounded).is_empty());
        assert!(default_waivable_capabilities(CreativeIntentProfile::StylizedIllustrative)
            .contains(&"bake_mesh_maps_cage"));
        assert!(default_waivable_capabilities(CreativeIntentProfile::TechnicalDiagram)
            .contains(&"aero_acoustic_strouhal"));
        assert!(CreativeIntentProfile::PhotorealGrounded.requires_strict_photoreal());
        assert!(CreativeIntentProfile::StylizedIllustrative.relaxes_raw_albedo_noise_floors());
    }

    #[test]
    fn maps_onto_visual_triage_profile_and_context_rules() {
        assert_eq!(
            TriageContext::NocturnalLowKey.to_visual_triage_profile(),
            VisualTriageProfile::NocturnalLowKey
        );
        assert!(TriageContext::NocturnalLowKey.allows_dark_backdrop());
        assert!(TriageContext::SpaceVacuum.allows_dark_backdrop());
        assert!(!TriageContext::IsolatedHeroObject.allows_dark_backdrop());
        assert!(TriageContext::FullBleedEnvironment.allows_border_touch());
        assert!(!TriageContext::StudioTurntable.allows_border_touch());
        assert_eq!(
            TriageContext::from_visual_triage_profile(VisualTriageProfile::Underwater),
            None
        );
        assert_eq!(
            TriageContext::from_visual_triage_profile(VisualTriageProfile::MacroDetail),
            Some(TriageContext::MacroDetail)
        );
    }

    #[test]
    fn universal_invariants_cannot_be_waived_and_steward_did_required() {
        let mut lock = TriageProfileLock {
            intent_profile: CreativeIntentProfile::StylizedIllustrative,
            context: TriageContext::StylizedFlat,
            steward_did: "did:qi:natural-person-steward".into(),
            requested_waivers: vec!["bake_mesh_maps_cage".into()],
        };
        assert!(validate_triage_profile_lock(&lock).is_ok());

        lock.requested_waivers.push("raymarch_max_steps".into());
        assert!(matches!(
            validate_triage_profile_lock(&lock),
            Err(GamError::Invariant(_))
        ));

        lock.requested_waivers = vec!["js_eval_calls".into()];
        assert!(matches!(
            validate_triage_profile_lock(&lock),
            Err(GamError::Invariant(_))
        ));

        lock.requested_waivers.clear();
        lock.steward_did = "   ".into();
        assert!(matches!(
            validate_triage_profile_lock(&lock),
            Err(GamError::MissingMandatoryMetric(_))
        ));
    }

    #[test]
    fn universal_invariant_bypass_variants_fail_closed() {
        let bypass_attempts = [
            // camelCase / PascalCase
            "raymarchMaxSteps",
            "jsEvalCalls",
            "generalFlashPeakMilliHz",
            "redFlashPeakMilliHz",
            "magentaSentinelRatioBps",
            "hudOverlapPx2",
            "astStubCount",
            "blindEditCount",
            "licensingCompliant",
            "externalEgressRequests",
            "unitConflationFirewall",
            "naturalPersonNoSlash",
            // kebab-case
            "js-eval-calls",
            "raymarch-max-steps",
            "red-flash-peak-milli-hz",
            "natural-person-no-slash",
            // uppercase & whitespace/mixed-separator
            "RAYMARCH_MAX_STEPS",
            "JS EVAL CALLS",
            "  Js-Eval_Calls  ",
            "General_Flash-Peak MilliHz",
        ];

        for variant in bypass_attempts {
            assert!(
                is_universal_fail_closed_invariant(variant),
                "bypass variant '{variant}' must be recognized as universal invariant"
            );
            let lock = TriageProfileLock {
                intent_profile: CreativeIntentProfile::TechnicalDiagram,
                context: TriageContext::StylizedFlat,
                steward_did: "did:qi:natural-person-steward".into(),
                requested_waivers: vec![variant.into()],
            };
            assert!(
                matches!(validate_triage_profile_lock(&lock), Err(GamError::Invariant(_))),
                "variant '{variant}' must be rejected fail-closed"
            );
        }

        assert!(!is_universal_fail_closed_invariant("bake_mesh_maps_cage"));
        assert!(!is_universal_fail_closed_invariant(""));
        assert!(!is_universal_fail_closed_invariant("_-_  "));
    }

    #[test]
    fn unapproved_waivers_outside_profile_allow_list_fail_closed() {
        let unapproved_cases = [
            (CreativeIntentProfile::PhotorealGrounded, "bake_mesh_maps_cage"),
            (CreativeIntentProfile::PhotorealGrounded, "dfm_watertight"),
            (CreativeIntentProfile::StylizedIllustrative, "aero_acoustic_strouhal"),
            (CreativeIntentProfile::ArchivalScientific, "bake_mesh_maps_cage"),
            (CreativeIntentProfile::AbstractExperimental, "creative_lookdev_relight"),
            (CreativeIntentProfile::TechnicalDiagram, "unknown_capability"),
            (CreativeIntentProfile::TechnicalDiagram, ""),
            (CreativeIntentProfile::TechnicalDiagram, "   "),
        ];

        for (profile, waiver) in unapproved_cases {
            let lock = TriageProfileLock {
                intent_profile: profile,
                context: TriageContext::IsolatedHeroObject,
                steward_did: "did:qi:natural-person-steward".into(),
                requested_waivers: vec![waiver.into()],
            };
            assert!(
                matches!(validate_triage_profile_lock(&lock), Err(GamError::Invariant(_))),
                "unapproved waiver '{waiver}' under {profile:?} must fail closed"
            );
        }

        let valid_archival = TriageProfileLock {
            intent_profile: CreativeIntentProfile::ArchivalScientific,
            context: TriageContext::MacroDetail,
            steward_did: "did:qi:natural-person-steward".into(),
            requested_waivers: vec![
                "stylized_shader_dispatch".into(),
                "creative_lookdev_relight".into(),
            ],
        };
        assert!(validate_triage_profile_lock(&valid_archival).is_ok());
    }
}
