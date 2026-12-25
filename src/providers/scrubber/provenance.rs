// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::story_bible::{SignedVoiceConsentVaultEntry, CONSENT_SCOPE_EXTERNAL_BURST};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RedactionCounts {
    pub paths_redacted: usize,
    pub emails_redacted: usize,
    pub ipv4_redacted: usize,
    pub tokens_redacted: usize,
    pub natural_person_dids_redacted: usize,
}

impl RedactionCounts {
    pub fn total(&self) -> usize {
        self.paths_redacted
            + self.emails_redacted
            + self.ipv4_redacted
            + self.tokens_redacted
            + self.natural_person_dids_redacted
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScrubbedPayload {
    pub scrubbed_text: String,
    pub counts: RedactionCounts,
    pub original_blake3_hex: String,
    pub scrubbed_blake3_hex: String,
    pub audit_blake3_hex: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExplicitExternalDisclosureOverride {
    pub human_signed_reason: String,
    pub custodian_attestation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub natural_person_did: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qecp87_signature_hex: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qecp_consent_wire: Option<Vec<u8>>,
    pub approved_at_unix: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisclosureAuditReceipt {
    pub custodian_attestation_id: String,
    pub approved_at_unix: u64,
    pub qecp_cryptographically_verified: bool,
    pub disclosure_audit_blake3: String,
}

impl ExplicitExternalDisclosureOverride {
    pub fn new(
        human_signed_reason: impl Into<String>,
        custodian_attestation_id: impl Into<String>,
        approved_at_unix: u64,
    ) -> Self {
        Self {
            human_signed_reason: human_signed_reason.into(),
            custodian_attestation_id: custodian_attestation_id.into(),
            natural_person_did: None,
            qecp87_signature_hex: None,
            qecp_consent_wire: None,
            approved_at_unix,
        }
    }

    pub fn with_qecp_consent_wire(mut self, qecp_consent_wire: Vec<u8>) -> Self {
        self.qecp_consent_wire = Some(qecp_consent_wire);
        self
    }

    pub fn validate_egress(
        &self,
        sanctuary_tainted_local_only: bool,
    ) -> Result<DisclosureAuditReceipt, String> {
        if sanctuary_tainted_local_only {
            return Err(
                "SanctuaryScrubberGate permission_denied: Sphere::Selfhood TaintedLocalOnly data is strictly blocked from external egress even with ExplicitExternalDisclosureOverride"
                    .to_string(),
            );
        }

        let reason = self.human_signed_reason.trim();
        if reason.is_empty()
            || matches!(
                reason.to_ascii_lowercase().as_str(),
                "none" | "n/a" | "null" | "placeholder"
            )
        {
            return Err(
                "ExplicitExternalDisclosureOverride rejected: non-empty human_signed_reason is required"
                    .to_string(),
            );
        }

        let attestation = self.custodian_attestation_id.trim();
        if attestation.is_empty()
            || matches!(
                attestation.to_ascii_lowercase().as_str(),
                "none" | "n/a" | "null" | "placeholder"
            )
        {
            return Err(
                "ExplicitExternalDisclosureOverride rejected: non-empty custodian_attestation_id / QECP attestation ID is required"
                    .to_string(),
            );
        }

        let wire = self.qecp_consent_wire.as_deref().ok_or_else(|| {
            "ExplicitExternalDisclosureOverride rejected: mandatory QECP-87 signed qecp_consent_wire is required"
                .to_string()
        })?;
        let decoded = SignedVoiceConsentVaultEntry::decode_slice(wire).map_err(|e| {
            format!("ExplicitExternalDisclosureOverride QECP consent decode failed: {e:?}")
        })?;
        let now_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(self.approved_at_unix);
        let claim = decoded.verify_to_consent_claim_zero_heap(
            now_unix,
            CONSENT_SCOPE_EXTERNAL_BURST,
            None,
        );
        if !claim.qecp_ed25519_verified || !claim.qecp_ml_dsa_87_verified {
            return Err(
                "ExplicitExternalDisclosureOverride rejected: CNSA 2.0 QECP-87 dual signature verification failed"
                    .to_string(),
            );
        }
        if claim.consent_revoked {
            return Err(
                "ExplicitExternalDisclosureOverride rejected: QECP external-burst consent grant is revoked, expired, or missing CONSENT_SCOPE_EXTERNAL_BURST"
                    .to_string(),
            );
        }

        let mut h = blake3::Hasher::new_derive_key("qualia:synth:story:external-disclosure:v1");
        h.update(&(reason.len() as u32).to_le_bytes());
        h.update(reason.as_bytes());
        h.update(&(attestation.len() as u32).to_le_bytes());
        h.update(attestation.as_bytes());
        h.update(&self.approved_at_unix.to_le_bytes());
        h.update(&[1u8]);

        Ok(DisclosureAuditReceipt {
            custodian_attestation_id: attestation.to_string(),
            approved_at_unix: self.approved_at_unix,
            qecp_cryptographically_verified: true,
            disclosure_audit_blake3: h.finalize().to_hex().to_string(),
        })
    }
}

pub fn enforce_external_disclosure_gate(
    sanctuary_tainted_local_only: bool,
    override_opt: Option<&ExplicitExternalDisclosureOverride>,
) -> Result<DisclosureAuditReceipt, String> {
    if sanctuary_tainted_local_only {
        return Err(
            "SanctuaryScrubberGate permission_denied: Sphere::Selfhood TaintedLocalOnly data is strictly blocked from external egress"
                .to_string(),
        );
    }
    let ov = override_opt.ok_or_else(|| {
        "SanctuaryScrubberGate permission_denied: ExplicitExternalDisclosureOverride required before non-tainted external egress"
            .to_string()
    })?;
    ov.validate_egress(false)
}
