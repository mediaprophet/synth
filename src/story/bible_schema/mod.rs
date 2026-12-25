// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Webizen AI Synth — Volume I §4.2–4.4 Full Story Bible Schemas & Continuity State Ledger.
//!
//! Protects the moral and material interests of natural-person authors (UDHR Art. 27(2) /
//! ICESCR Art. 15(1)(c)) and enforces fail-closed human-dignity consent and continuity gates.

mod character_assets;
mod character_spec;
mod continuity_ledger;
mod digest_validation;
mod location_spec;
mod n3_emitter;
mod n3_sections;
mod style_spec;

#[cfg(test)]
mod tests;

pub use character_assets::{
    CharacterTurnaroundSheet, LabanEffortProfile, P64ModelPin, P64PinKind, VocalTimbreProfile,
};
pub use character_spec::CharacterBibleSpecV2;
pub use continuity_ledger::{
    ContinuityStateLedger, ContinuityViolation, ContinuityViolationCode, PropOwnershipState,
    SceneContinuitySnapshot, SceneLightingClock, WardrobeSurfaceState,
};
pub use digest_validation::{
    validate_blake3_hex, validate_hex_digest_64, validate_sha256_hex, BibleValidationIssue,
};
pub use location_spec::LocationChronotopeSpecV2;
pub use n3_emitter::{
    validate_and_emit_bible_v2_n3, BibleV2EmissionReport, StoryBibleV2Bundle,
};
pub use style_spec::{
    CubeLut3dRef, OklchChromophoreSwatch, OpticalLensKitSpec, RenderModalityV2,
    SonicDirectionQacSpec, StyleBibleSpecV2,
};
