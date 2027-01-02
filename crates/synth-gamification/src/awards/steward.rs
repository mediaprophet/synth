// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! QECP-87 (`Ed25519 + ML-DSA-87`) hybrid Steward Commendation gate enforcing
//! natural-person authority, zero self-attestation, and dual-signature presence.

use serde::{Deserialize, Serialize};

use super::eval::compute_grant_issuance_digest;
use super::guards::validate_league_steward_binding;
use super::{
    clamp_award_bonus_pts, push_len_str, push_opt_str, AwardArchetype, AwardGrant, AwardScope,
    CustomAwardDefinition, GrantStatus,
};
use crate::types::{
    check_point_unit_firewall, is_valid_sha256_hex, sha256_hex, ActorKind, GamError, UnitTag,
};

const STEWARD_PAYLOAD_DOMAIN_TAG: &[u8] = b"synthg:StewardCommendation:qecp87:v1\0";

/// Verification result confirming both Ed25519 and ML-DSA-87 components of a
/// QECP-87 hybrid signature were checked and present.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Qecp87SignaturePresence {
    pub ed25519_present_and_valid: bool,
    pub ml_dsa_87_present_and_valid: bool,
}

impl Qecp87SignaturePresence {
    /// True iff both hybrid signature components are present and valid.
    pub fn is_fully_verified(self) -> bool {
        self.ed25519_present_and_valid && self.ml_dsa_87_present_and_valid
    }
}

/// Cryptographic verifier interface for QECP-87 (`Ed25519 + ML-DSA-87`) steward signatures.
pub trait StewardSignatureVerifier {
    fn verify_qecp87(
        &self,
        steward_did: &str,
        payload_digest_sha256: &str,
        qecp87_sig_hex: &str,
    ) -> Result<Qecp87SignaturePresence, GamError>;
}

/// Request to issue a discretionary `StewardCommendation` award.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StewardCommendationRequest {
    pub grant_id: String,
    pub award: CustomAwardDefinition,
    pub unit_tag: UnitTag,
    pub steward_actor: ActorKind,
    pub steward_did: String,
    pub recipient_id: String,
    pub recipient_actor: ActorKind,
    pub rationale: String,
    pub supporting_artifact_sha256: Option<String>,
    pub qecp87_sig_hex: String,
    pub objective_base_points: Option<u128>,
    pub prior_bundle_awarded_pts: u128,
    pub prior_league_delta_bonus_pts: u128,
    pub timestamp_unix: u64,
}

fn is_valid_even_lower_hex(s: &str) -> bool {
    !s.is_empty()
        && s.len().is_multiple_of(2)
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Compute canonical SHA-256 payload digest signed by a steward under QECP-87.
pub fn steward_commendation_payload_digest(
    award_definition_digest_sha256: &str,
    steward_did: &str,
    recipient_id: &str,
    rationale: &str,
    supporting_artifact_sha256: Option<&str>,
    timestamp_unix: u64,
) -> String {
    let mut buf = Vec::with_capacity(256);
    buf.extend_from_slice(STEWARD_PAYLOAD_DOMAIN_TAG);
    push_len_str(&mut buf, award_definition_digest_sha256);
    push_len_str(&mut buf, steward_did.trim());
    push_len_str(&mut buf, recipient_id.trim());
    push_len_str(&mut buf, rationale.trim());
    push_opt_str(&mut buf, supporting_artifact_sha256);
    buf.extend_from_slice(&timestamp_unix.to_be_bytes());
    sha256_hex(&buf)
}

/// Issue a `StewardCommendation` strictly under QECP-87 natural-person authority.
///
/// Rejects fail-closed if:
/// - `unit_tag != UnitTag::ProductionPointUnit`,
/// - `steward_actor != ActorKind::NaturalPerson` (`GamError::HumanProtectionViolation`),
/// - `steward_did` or `recipient_id` is empty, or `steward_did == recipient_id` (case-insensitive),
/// - `qecp87_sig_hex` is malformed or `verifier` reports missing Ed25519 / ML-DSA-87 component,
/// - `award.archetype != AwardArchetype::StewardCommendation` or fails validation.
pub fn grant_steward_commendation(
    req: &StewardCommendationRequest,
    verifier: &dyn StewardSignatureVerifier,
) -> Result<AwardGrant, GamError> {
    check_point_unit_firewall(req.unit_tag)?;
    req.award.validate()?;
    if req.award.archetype != AwardArchetype::StewardCommendation {
        return Err(GamError::Invariant(format!(
            "grant_steward_commendation requires StewardCommendation archetype, got {:?}",
            req.award.archetype
        )));
    }
    if req.steward_actor != ActorKind::NaturalPerson {
        return Err(GamError::HumanProtectionViolation(
            "StewardCommendation must be signed by a NaturalPerson, not a ModelProcessAgent"
                .into(),
        ));
    }
    let steward_trimmed = req.steward_did.trim();
    let recipient_trimmed = req.recipient_id.trim();
    if steward_trimmed.is_empty()
        || recipient_trimmed.is_empty()
        || req.grant_id.trim().is_empty()
        || req.rationale.trim().is_empty()
    {
        return Err(GamError::Invariant(
            "grant_id, steward_did, recipient_id, and rationale must not be empty".into(),
        ));
    }
    if steward_trimmed.eq_ignore_ascii_case(recipient_trimmed) {
        return Err(GamError::Invariant(
            "self-attestation forbidden: steward_did must differ from recipient_id".into(),
        ));
    }
    if req.award.scope == AwardScope::EcosystemLeague {
        validate_league_steward_binding(&req.award, steward_trimmed)?;
    }
    if !req.award.recipient_kind.permits(req.recipient_actor) {
        return Err(GamError::Invariant(format!(
            "recipient actor {:?} not permitted by {:?}",
            req.recipient_actor, req.award.recipient_kind
        )));
    }
    if let Some(art_sha) = req.supporting_artifact_sha256.as_deref() {
        if !is_valid_sha256_hex(art_sha) {
            return Err(GamError::InvalidDigest(format!(
                "supporting_artifact_sha256 invalid: {art_sha}"
            )));
        }
    }
    if !is_valid_even_lower_hex(&req.qecp87_sig_hex) {
        return Err(GamError::InvalidDigest(
            "qecp87_sig_hex must be non-empty even-length lowercase hex".into(),
        ));
    }

    let def_digest = req.award.definition_digest_sha256()?;
    let payload_digest = steward_commendation_payload_digest(
        &def_digest,
        steward_trimmed,
        recipient_trimmed,
        &req.rationale,
        req.supporting_artifact_sha256.as_deref(),
        req.timestamp_unix,
    );
    let presence = verifier.verify_qecp87(steward_trimmed, &payload_digest, &req.qecp87_sig_hex)?;
    if !presence.is_fully_verified() {
        return Err(GamError::Invariant(format!(
            "QECP-87 verification incomplete: ed25519={}, ml_dsa_87={}",
            presence.ed25519_present_and_valid, presence.ml_dsa_87_present_and_valid
        )));
    }

    let points_awarded = clamp_award_bonus_pts(
        req.award.rarity_tier,
        req.award.scope,
        req.award.archetype,
        req.award.bonus_points,
        req.objective_base_points,
        req.prior_bundle_awarded_pts,
        req.prior_league_delta_bonus_pts,
    )?;

    let mut grant = AwardGrant {
        grant_id: req.grant_id.clone(),
        award_id: req.award.id.clone(),
        award_definition_digest_sha256: def_digest,
        archetype: req.award.archetype,
        scope: req.award.scope,
        tier_granted: req.award.rarity_tier,
        recipient_id: recipient_trimmed.to_owned(),
        recipient_actor: req.recipient_actor,
        unit_tag: req.unit_tag,
        points_awarded,
        substantiating_proof_bundle_digest: None,
        steward_did: Some(steward_trimmed.to_owned()),
        qecp87_sig_digest_sha256: Some(sha256_hex(req.qecp87_sig_hex.as_bytes())),
        qualified_artifact_sha256: req.supporting_artifact_sha256.clone(),
        initial_status: GrantStatus::Active,
        status: GrantStatus::Active,
        granted_at_unix: req.timestamp_unix,
        revocable_on_regression: req.award.revocable_on_regression,
        receipt_sha256: String::new(),
    };
    grant.receipt_sha256 = compute_grant_issuance_digest(&grant);
    Ok(grant)
}
