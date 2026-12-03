//! Turn 1D Directory-Gated Asset Readiness & Turn 8A `"My Agents"` Non-Vendor Provenance,
//! `.qar` Construct Cost Lineage, and Dual Licensing Regimes (`WP-NP-05`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

use qualia_cooperative_core::{
    div_round_bankers, ContractedAgentSupplyRecord, LicensingRegimeProfile, MAX_ROI_BPS,
    MIN_ROI_BPS,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const MY_AGENTS_PROVENANCE_SCHEMA: &str = "synth.my-agents.provenance/v1";

/// Turn 1D Social & Relational Directory readiness context gating hosted asset creation.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct DirectoryAssetReadinessContext {
    pub principal_natural_person_did: String,
    pub directory_entry_or_scope_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub social_or_guardianship_relation_ref: Option<String>,
    #[serde(default)]
    pub entity_contexts: Vec<String>,
    #[serde(default)]
    pub is_ephemeral_scratch: bool,
}

fn is_valid_did(did: &str) -> bool {
    let trimmed = did.trim();
    trimmed.starts_with("did:") && trimmed.len() > 4 && !trimmed.chars().any(char::is_whitespace)
}

/// Fail-closed Turn 1D Directory readiness gate before hosted end-user asset sealing.
pub fn validate_directory_asset_readiness(
    ctx: Option<&DirectoryAssetReadinessContext>,
    require_directory_gate: bool,
) -> Result<(), String> {
    if !require_directory_gate {
        return Ok(());
    }
    let Some(context) = ctx else {
        return Err("Directory readiness gate failed: Sanctuary Principal and active Directory relation/scope required before hosted asset creation".into());
    };
    if context.is_ephemeral_scratch {
        return Ok(());
    }
    if !is_valid_did(&context.principal_natural_person_did) {
        return Err("Directory readiness gate failed: principal_natural_person_did must be a non-empty `did:` identifier".into());
    }
    if context.directory_entry_or_scope_id.trim().is_empty() {
        return Err("Directory readiness gate failed: directory_entry_or_scope_id must name an active Directory relation, project, or topic scope".into());
    }
    Ok(())
}

/// Contracted `agent:software` instrument receipt acting strictly for a natural-person Principal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContractedAgentInstrumentReceipt {
    pub agent_software_id: String,
    pub supply_provider_entity_id: String,
    pub token_or_subscription_expense_cents: i64,
    pub energy_millijoules: u64,
    pub compute_seconds: u64,
    pub acts_for_principal_did: String,
}

/// `.qar` bitemporal construct attempt cost record (covers both employed and exploratory/unemployed attempts).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QarConstructAttemptCost {
    pub qar_digest: String,
    pub human_effort_minutes: u64,
    pub expense_cents: i64,
    pub energy_millijoules: u64,
    pub employed_in_final_asset: bool,
}

/// Cooperative work scope binding authored assets to Projects, Group Works, Civics Inquiries, or Foundational Tranches.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "scope_kind", rename_all = "snake_case")]
pub enum CooperativeWorkScopeKind {
    #[default]
    DefinedProject,
    GroupWork,
    TopicOrServicePatternInquiry {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target_statute_or_service_uri: Option<String>,
    },
    FoundationalBootstrappingTranche { tranche_id: String },
}

impl CooperativeWorkScopeKind {
    pub const fn rdf_class_iri(&self) -> &'static str {
        match self {
            Self::DefinedProject => "https://vocab.Burst.net.au/coop#DefinedProject",
            Self::GroupWork => "https://vocab.Burst.net.au/coop#GroupWork",
            Self::TopicOrServicePatternInquiry { .. } => "https://vocab.Burst.net.au/coop#TopicOrServicePatternInquiry",
            Self::FoundationalBootstrappingTranche { .. } => "https://vocab.Burst.net.au/coop#FoundationalBootstrappingTranche",
        }
    }
}

/// Dual commercial licensing regime (`WellfairFairnessRightsReview`-gated).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "regime", rename_all = "snake_case")]
pub enum ProvenanceLicensingRegime {
    SelfExtinguishingCommonsProfile {
        roi_multiplier_bps: u32,
        #[serde(default)]
        transitioned_to_commons: bool,
    },
    OngoingCommercialRoyaltyProfile {
        wellfair_fairness_rights_review_passed: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        wellfair_review_ref: Option<String>,
        #[serde(default)]
        royalty_rate_bps: u32,
        #[serde(default)]
        natural_person_humanitarian_exempt: bool,
    },
}

impl Default for ProvenanceLicensingRegime {
    fn default() -> Self {
        Self::SelfExtinguishingCommonsProfile {
            roi_multiplier_bps: MIN_ROI_BPS,
            transitioned_to_commons: false,
        }
    }
}

impl ProvenanceLicensingRegime {
    pub const fn profile_iri(&self) -> &'static str {
        match self {
            Self::SelfExtinguishingCommonsProfile { .. } => "https://ns.webcivics.net/permissive-commons/SelfExtinguishingCommonsProfile",
            Self::OngoingCommercialRoyaltyProfile { .. } => "https://ns.webcivics.net/permissive-commons/OngoingCommercialRoyaltyProfile",
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        match *self {
            Self::SelfExtinguishingCommonsProfile { roi_multiplier_bps, .. } => {
                if !(MIN_ROI_BPS..=MAX_ROI_BPS).contains(&roi_multiplier_bps) {
                    return Err(format!("Regime A roi_multiplier_bps ({roi_multiplier_bps}) outside SHACL cap [{MIN_ROI_BPS}..={MAX_ROI_BPS}]"));
                }
                Ok(())
            }
            Self::OngoingCommercialRoyaltyProfile { wellfair_fairness_rights_review_passed, royalty_rate_bps, .. } => {
                if !wellfair_fairness_rights_review_passed {
                    return Err("Regime B OngoingCommercialRoyaltyProfile requires wellfair_fairness_rights_review_passed == true".into());
                }
                if royalty_rate_bps > 10_000 {
                    return Err(format!("Regime B royalty_rate_bps ({royalty_rate_bps}) cannot exceed 10_000 bps"));
                }
                Ok(())
            }
        }
    }

    /// Integer obligation pool cap `T` in minor units (cents) computed via `div_round_bankers`.
    pub fn obligation_pool_cap_cents(&self, creation_cost_cents: i64) -> Result<i64, String> {
        self.validate()?;
        match *self {
            Self::SelfExtinguishingCommonsProfile { roi_multiplier_bps, transitioned_to_commons } => {
                if transitioned_to_commons {
                    return Ok(0);
                }
                Ok(div_round_bankers((creation_cost_cents.max(0) as i128) * (roi_multiplier_bps as i128), 10_000))
            }
            Self::OngoingCommercialRoyaltyProfile { .. } => {
                Err("Regime B OngoingCommercialRoyaltyProfile does not define a finite self-extinguishing pool cap".into())
            }
        }
    }

    pub const fn natural_person_fee_cents(&self, base_fee_cents: i64) -> i64 {
        match *self {
            Self::SelfExtinguishingCommonsProfile { .. } => 0,
            Self::OngoingCommercialRoyaltyProfile { natural_person_humanitarian_exempt, .. } => {
                if natural_person_humanitarian_exempt || base_fee_cents <= 0 { 0 } else { base_fee_cents }
            }
        }
    }

    pub const fn to_core_profile(&self) -> LicensingRegimeProfile {
        match *self {
            Self::SelfExtinguishingCommonsProfile { roi_multiplier_bps, transitioned_to_commons } => {
                LicensingRegimeProfile::SelfExtinguishingCommonsProfile { roi_multiplier_bps, transitioned_to_commons }
            }
            Self::OngoingCommercialRoyaltyProfile {
                wellfair_fairness_rights_review_passed,
                royalty_rate_bps,
                natural_person_humanitarian_exempt,
                ..
            } => LicensingRegimeProfile::OngoingCommercialRoyaltyProfile {
                fairness_rights_review_passed: wellfair_fairness_rights_review_passed,
                royalty_rate_bps,
                natural_person_humanitarian_exempt,
            },
        }
    }
}

/// Turn 8A `"My Agents"` asset provenance envelope binding natural-person Principal authorship,
/// contracted instrument receipts, full `.qar` R&D construct lineage, work scope, and licensing regime.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MyAgentsAssetProvenanceEnvelope {
    pub asset_id: String,
    pub principal_natural_person_did: String,
    #[serde(default)]
    pub attributed_to_dids: Vec<String>,
    #[serde(default)]
    pub contracted_software_agents: Vec<ContractedAgentInstrumentReceipt>,
    #[serde(default)]
    pub qar_construct_attempts: Vec<QarConstructAttemptCost>,
    #[serde(default)]
    pub work_scope_kind: CooperativeWorkScopeKind,
    #[serde(default)]
    pub licensing_regime: ProvenanceLicensingRegime,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub directory_context: Option<DirectoryAssetReadinessContext>,
}

impl MyAgentsAssetProvenanceEnvelope {
    /// Enforce non-vendor authorship firewall, Principal alignment, `.qar` bounds, and licensing invariants.
    pub fn validate(&self) -> Result<(), String> {
        let principal = self.principal_natural_person_did.trim();
        if !is_valid_did(principal) {
            return Err("principal_natural_person_did must be a non-empty `did:` identifier".into());
        }
        if self.asset_id.trim().is_empty() {
            return Err("asset_id cannot be empty".into());
        }
        if self.attributed_to_dids.is_empty() || !self.attributed_to_dids.iter().any(|d| d.trim() == principal) {
            return Err("UDHR Art. 27(2) / ICESCR Art. 15(1)(c): attributed_to_dids must include the natural-person Principal DID".into());
        }
        for claimant in &self.attributed_to_dids {
            self.assert_non_vendor_attribution_claim(claimant)?;
        }
        for receipt in &self.contracted_software_agents {
            let (agent_id, provider_id) = (receipt.agent_software_id.trim(), receipt.supply_provider_entity_id.trim());
            if agent_id.is_empty() || provider_id.is_empty() {
                return Err("Contracted agent and supply provider IDs cannot be empty".into());
            }
            if receipt.token_or_subscription_expense_cents < 0 {
                return Err("token_or_subscription_expense_cents cannot be negative".into());
            }
            if receipt.acts_for_principal_did.trim() != principal {
                return Err(format!("Contracted instrument `{agent_id}` must act strictly for Principal `{principal}`"));
            }
            if agent_id == principal || provider_id == principal {
                return Err("Non-vendor firewall: agent_software_id or supply_provider_entity_id cannot impersonate the natural-person Principal".into());
            }
        }
        for attempt in &self.qar_construct_attempts {
            if attempt.qar_digest.trim().is_empty() || attempt.expense_cents < 0 {
                return Err("QarConstructAttemptCost requires non-empty qar_digest and non-negative expense_cents".into());
            }
        }
        if let Some(dir_ctx) = &self.directory_context {
            validate_directory_asset_readiness(Some(dir_ctx), !dir_ctx.is_ephemeral_scratch)?;
            if !dir_ctx.is_ephemeral_scratch && dir_ctx.principal_natural_person_did.trim() != principal {
                return Err("Directory readiness Principal does not match provenance Principal DID".into());
            }
        }
        self.licensing_regime.validate()
    }

    /// Reject any attempt by a supply provider or software agent instrument to claim `pc:attributedTo` authorship or moral rights.
    pub fn assert_non_vendor_attribution_claim(&self, claimant_id: &str) -> Result<(), String> {
        let claimant = claimant_id.trim();
        if !is_valid_did(claimant) {
            return Err(format!("Non-vendor firewall: claimant `{claimant}` is not a natural-person `did:` holder"));
        }
        for receipt in &self.contracted_software_agents {
            if claimant == receipt.agent_software_id.trim() || claimant == receipt.supply_provider_entity_id.trim() {
                return Err(format!("Non-vendor firewall: `{claimant}` is a contracted instrument or supply entity and cannot claim pc:attributedTo authorship or moral rights"));
            }
        }
        Ok(())
    }

    /// Roll up full underlying creation cost in cents across contracted AI/compute supplies AND all `.qar` attempts (both employed and exploratory/unemployed).
    pub fn total_underlying_creation_cost_cents(&self) -> i64 {
        let supply = self.contracted_software_agents.iter().fold(0i64, |acc, r| acc.saturating_add(r.token_or_subscription_expense_cents.max(0)));
        let qar = self.qar_construct_attempts.iter().fold(0i64, |acc, q| acc.saturating_add(q.expense_cents.max(0)));
        supply.saturating_add(qar)
    }

    pub fn employed_qar_cost_cents(&self) -> i64 {
        self.qar_construct_attempts.iter().filter(|q| q.employed_in_final_asset).fold(0i64, |acc, q| acc.saturating_add(q.expense_cents.max(0)))
    }

    pub fn unemployed_qar_cost_cents(&self) -> i64 {
        self.qar_construct_attempts.iter().filter(|q| !q.employed_in_final_asset).fold(0i64, |acc, q| acc.saturating_add(q.expense_cents.max(0)))
    }

    pub fn total_human_effort_minutes(&self) -> u64 {
        self.qar_construct_attempts.iter().fold(0u64, |acc, q| acc.saturating_add(q.human_effort_minutes))
    }

    pub fn total_energy_millijoules(&self) -> u64 {
        let a = self.contracted_software_agents.iter().fold(0u64, |acc, r| acc.saturating_add(r.energy_millijoules));
        let q = self.qar_construct_attempts.iter().fold(0u64, |acc, x| acc.saturating_add(x.energy_millijoules));
        a.saturating_add(q)
    }

    pub fn total_compute_seconds(&self) -> u64 {
        self.contracted_software_agents.iter().fold(0u64, |acc, r| acc.saturating_add(r.compute_seconds))
    }

    pub fn regime_obligation_pool_cap_cents(&self) -> Result<i64, String> {
        self.licensing_regime.obligation_pool_cap_cents(self.total_underlying_creation_cost_cents())
    }

    /// Map contracted agent receipts into canonical `qualia_cooperative_core::ContractedAgentSupplyRecord` entries.
    pub fn to_core_supply_records(&self, project_id: &str, recorded_at_unix: u32) -> Vec<ContractedAgentSupplyRecord> {
        let qar_digests: Vec<String> = self.qar_construct_attempts.iter().map(|q| q.qar_digest.clone()).collect();
        let has_employed = self.qar_construct_attempts.iter().any(|q| q.employed_in_final_asset);
        self.contracted_software_agents.iter().enumerate().map(|(idx, r)| ContractedAgentSupplyRecord {
            id: format!("{}:agent-supply:{idx}", self.asset_id),
            project_id: project_id.to_owned(),
            principal_natural_person_did: self.principal_natural_person_did.clone(),
            agent_software_id: r.agent_software_id.clone(),
            supply_provider_entity_id: r.supply_provider_entity_id.clone(),
            token_or_subscription_expense_cents: r.token_or_subscription_expense_cents,
            energy_millijoules: r.energy_millijoules,
            compute_seconds: r.compute_seconds,
            qar_construct_lineage_digests: qar_digests.clone(),
            employed_in_release: has_employed,
            recorded_at_unix,
        }).collect()
    }

    pub fn commitment_sha256(&self) -> String {
        format!("{:x}", Sha256::digest(&serde_json::to_vec(self).unwrap_or_default()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_envelope() -> MyAgentsAssetProvenanceEnvelope {
        MyAgentsAssetProvenanceEnvelope {
            asset_id: "urn:qualia:asset:homelessness-twin".into(),
            principal_natural_person_did: "did:qi:timothy".into(),
            attributed_to_dids: vec!["did:qi:timothy".into()],
            contracted_software_agents: vec![ContractedAgentInstrumentReceipt { agent_software_id: "agent:software:codex".into(), supply_provider_entity_id: "entity:colab-ultra".into(), token_or_subscription_expense_cents: 4_500, energy_millijoules: 1_200_000, compute_seconds: 600, acts_for_principal_did: "did:qi:timothy".into() }],
            qar_construct_attempts: vec![
                QarConstructAttemptCost { qar_digest: "qar:sha256:employed-v3".into(), human_effort_minutes: 180, expense_cents: 2_500, energy_millijoules: 300_000, employed_in_final_asset: true },
                QarConstructAttemptCost { qar_digest: "qar:sha256:exploratory-deadend-v1".into(), human_effort_minutes: 90, expense_cents: 3_005, energy_millijoules: 450_000, employed_in_final_asset: false },
            ],
            work_scope_kind: CooperativeWorkScopeKind::TopicOrServicePatternInquiry { target_statute_or_service_uri: Some("urn:civics:au:homelessness-pattern".into()) },
            licensing_regime: ProvenanceLicensingRegime::SelfExtinguishingCommonsProfile { roi_multiplier_bps: 25_000, transitioned_to_commons: false },
            directory_context: Some(DirectoryAssetReadinessContext { principal_natural_person_did: "did:qi:timothy".into(), directory_entry_or_scope_id: "dir:scope:homelessness-inquiry".into(), social_or_guardianship_relation_ref: Some("spc:relation:coop-steward".into()), entity_contexts: vec!["entity:civics-collective".into()], is_ephemeral_scratch: false }),
        }
    }

    #[test]
    fn directory_readiness_gate_fails_closed_for_hosted_assets_and_allows_scratch() {
        assert!(validate_directory_asset_readiness(None, true).is_err());
        assert!(validate_directory_asset_readiness(None, false).is_ok());
        let scratch = DirectoryAssetReadinessContext { is_ephemeral_scratch: true, ..Default::default() };
        assert!(validate_directory_asset_readiness(Some(&scratch), true).is_ok());
        let missing_scope = DirectoryAssetReadinessContext { principal_natural_person_did: "did:qi:alice".into(), directory_entry_or_scope_id: "  ".into(), ..Default::default() };
        assert!(validate_directory_asset_readiness(Some(&missing_scope), true).is_err());
        let valid = DirectoryAssetReadinessContext { principal_natural_person_did: "did:qi:alice".into(), directory_entry_or_scope_id: "dir:project:ecopunk".into(), ..Default::default() };
        assert!(validate_directory_asset_readiness(Some(&valid), true).is_ok());
    }

    #[test]
    fn non_vendor_firewall_rejects_vendor_or_agent_attribution_and_rolls_up_unemployed_qar() {
        let mut env = sample_envelope();
        assert!(env.validate().is_ok());
        assert_eq!(env.total_underlying_creation_cost_cents(), 10_005);
        assert_eq!(env.employed_qar_cost_cents(), 2_500);
        assert_eq!(env.unemployed_qar_cost_cents(), 3_005);
        assert_eq!(env.total_human_effort_minutes(), 270);
        assert_eq!(env.regime_obligation_pool_cap_cents().unwrap(), 25_012);
        assert!(env.assert_non_vendor_attribution_claim("entity:colab-ultra").is_err());
        assert!(env.assert_non_vendor_attribution_claim("agent:software:codex").is_err());
        env.attributed_to_dids.push("entity:colab-ultra".into());
        assert!(env.validate().is_err());
    }

    #[test]
    fn dual_licensing_regimes_enforce_roi_caps_and_wellfair_review_gate() {
        let over_cap = ProvenanceLicensingRegime::SelfExtinguishingCommonsProfile { roi_multiplier_bps: 100_001, transitioned_to_commons: false };
        assert!(over_cap.validate().is_err());
        let unreviewed = ProvenanceLicensingRegime::OngoingCommercialRoyaltyProfile { wellfair_fairness_rights_review_passed: false, wellfair_review_ref: None, royalty_rate_bps: 500, natural_person_humanitarian_exempt: true };
        assert!(unreviewed.validate().is_err());
        let reviewed = ProvenanceLicensingRegime::OngoingCommercialRoyaltyProfile { wellfair_fairness_rights_review_passed: true, wellfair_review_ref: Some("urn:wellfair:review:2026-01".into()), royalty_rate_bps: 500, natural_person_humanitarian_exempt: true };
        assert!(reviewed.validate().is_ok());
        assert_eq!(reviewed.natural_person_fee_cents(5_000), 0);
    }
}
