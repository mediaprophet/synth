// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::q_hash;
use qualia_core_db::story_bible::{STORY_BRANCH_A_GRAPH, STORY_BRANCH_B_GRAPH};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

// ============================================================================
// FR-SCR-04: CalloutOverlaySpec (Graphic & Spatial Callout Layers)
// ============================================================================

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum CalloutOverlayKind {
    SpatialLeader3d,
    ExplodedBomOffset,
    StrataPeelM64,
    LowerThird,
    StatisticalChart,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct CalloutOverlaySpec {
    pub callout_id: String,
    pub kind: CalloutOverlayKind,
    pub label: String,
    pub target_submesh_10d: Option<String>,
    pub anchor_world_xyz: Option<[f32; 3]>,
    pub explode_offset_m: Option<f32>,
    pub peel_strata_layers: Vec<String>,
    pub qudt_unit_iri: Option<String>,
    pub concept_node_iri: Option<String>,
    pub start_flicks: u64,
    pub duration_flicks: u64,
    pub audience_profiles: Vec<String>,
}

impl CalloutOverlaySpec {
    pub fn end_flicks(&self) -> u64 {
        self.start_flicks.saturating_add(self.duration_flicks)
    }

    /// Validate callout metadata, spatial anchors, and containment within its parent shot's flick range.
    pub fn validate(&self, shot_start_flicks: u64, shot_duration_flicks: u64) -> Result<(), String> {
        if self.callout_id.trim().is_empty() {
            return Err("CalloutOverlaySpec.callout_id cannot be empty".to_string());
        }
        if self.label.trim().is_empty() {
            return Err(format!("Callout `{}` label cannot be empty", self.callout_id));
        }
        if self.duration_flicks == 0 {
            return Err(format!(
                "Callout `{}` duration_flicks must be > 0",
                self.callout_id
            ));
        }
        let shot_end = shot_start_flicks.saturating_add(shot_duration_flicks);
        if self.start_flicks < shot_start_flicks || self.end_flicks() > shot_end {
            return Err(format!(
                "Callout `{}` flick window [{}..{}] exceeds parent shot window [{}..{}]",
                self.callout_id,
                self.start_flicks,
                self.end_flicks(),
                shot_start_flicks,
                shot_end
            ));
        }
        match self.kind {
            CalloutOverlayKind::SpatialLeader3d => {
                if self.target_submesh_10d.is_none() && self.anchor_world_xyz.is_none() {
                    return Err(format!(
                        "SpatialLeader3d callout `{}` requires `target_submesh_10d` or `anchor_world_xyz`",
                        self.callout_id
                    ));
                }
            }
            CalloutOverlayKind::ExplodedBomOffset => {
                let offset = self.explode_offset_m.unwrap_or(0.0);
                if !offset.is_finite() || offset <= 0.0 {
                    return Err(format!(
                        "ExplodedBomOffset callout `{}` requires positive finite `explode_offset_m`",
                        self.callout_id
                    ));
                }
            }
            CalloutOverlayKind::StrataPeelM64 => {
                if self.peel_strata_layers.is_empty() {
                    return Err(format!(
                        "StrataPeelM64 callout `{}` requires at least one layer in `peel_strata_layers`",
                        self.callout_id
                    ));
                }
            }
            CalloutOverlayKind::LowerThird | CalloutOverlayKind::StatisticalChart => {}
        }
        Ok(())
    }
}

// ============================================================================
// FR-SCR-05: InteractiveForkPoint (Branch A / Branch B Counterfactual Forks)
// ============================================================================

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum CounterfactualBranchId {
    BranchA,
    BranchB,
}

impl CounterfactualBranchId {
    pub fn graph_iri(self) -> &'static str {
        match self {
            Self::BranchA => STORY_BRANCH_A_GRAPH,
            Self::BranchB => STORY_BRANCH_B_GRAPH,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum ObserverAffordance {
    GhostWitness,
    Addressee,
    CoActor,
    InspectStructure,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ForkBranchTarget {
    pub branch: CounterfactualBranchId,
    pub label: String,
    pub concept_dag_node_iri: String,
    pub concept_dag_node_hash: u64,
    pub branch_graph_iri: String,
    pub target_scene_id: String,
    pub target_shot_id: String,
    pub entry_flicks: u64,
}

impl ForkBranchTarget {
    pub fn new(
        branch: CounterfactualBranchId,
        label: impl Into<String>,
        concept_dag_node_iri: impl Into<String>,
        target_scene_id: impl Into<String>,
        target_shot_id: impl Into<String>,
        entry_flicks: u64,
    ) -> Self {
        let concept_dag_node_iri = concept_dag_node_iri.into();
        let concept_dag_node_hash = q_hash(&concept_dag_node_iri);
        Self {
            branch,
            label: label.into(),
            concept_dag_node_iri,
            concept_dag_node_hash,
            branch_graph_iri: branch.graph_iri().to_string(),
            target_scene_id: target_scene_id.into(),
            target_shot_id: target_shot_id.into(),
            entry_flicks,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct InteractiveForkPoint {
    pub fork_id: String,
    pub scene_id: String,
    pub trigger_flicks: u64,
    pub decision_window_flicks: u64,
    pub prompt_text: String,
    pub observer_affordance: ObserverAffordance,
    pub concept_dag_q42_path: String,
    pub branch_a: ForkBranchTarget,
    pub branch_b: ForkBranchTarget,
    pub default_linear_branch: CounterfactualBranchId,
}

impl InteractiveForkPoint {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        fork_id: impl Into<String>,
        scene_id: impl Into<String>,
        trigger_flicks: u64,
        decision_window_flicks: u64,
        prompt_text: impl Into<String>,
        observer_affordance: ObserverAffordance,
        concept_dag_q42_path: impl Into<String>,
        branch_a: ForkBranchTarget,
        branch_b: ForkBranchTarget,
        default_linear_branch: CounterfactualBranchId,
    ) -> Self {
        Self {
            fork_id: fork_id.into(),
            scene_id: scene_id.into(),
            trigger_flicks,
            decision_window_flicks,
            prompt_text: prompt_text.into(),
            observer_affordance,
            concept_dag_q42_path: concept_dag_q42_path.into(),
            branch_a,
            branch_b,
            default_linear_branch,
        }
    }

    /// Deterministic fallback branch used for Linear Video exports (`CanonicalLinearPath`)
    /// or when an interactive viewer lets the decision window expire.
    pub fn resolve_linear_fallback(&self) -> &ForkBranchTarget {
        match self.default_linear_branch {
            CounterfactualBranchId::BranchA => &self.branch_a,
            CounterfactualBranchId::BranchB => &self.branch_b,
        }
    }

    /// Resolve an interactive observer choice, falling back deterministically to
    /// `default_linear_branch` when `choice` is `None`.
    pub fn resolve_branch(&self, choice: Option<CounterfactualBranchId>) -> &ForkBranchTarget {
        match choice.unwrap_or(self.default_linear_branch) {
            CounterfactualBranchId::BranchA => &self.branch_a,
            CounterfactualBranchId::BranchB => &self.branch_b,
        }
    }

    /// Fail-closed validation of Branch A / Branch B bindings against `concept_dag.q42` nodes.
    pub fn validate(&self, known_concept_iris: Option<&BTreeSet<String>>) -> Result<(), String> {
        if self.fork_id.trim().is_empty() {
            return Err("InteractiveForkPoint.fork_id cannot be empty".to_string());
        }
        if self.scene_id.trim().is_empty() {
            return Err(format!("Fork `{}` scene_id cannot be empty", self.fork_id));
        }
        if self.decision_window_flicks == 0 {
            return Err(format!(
                "Fork `{}` decision_window_flicks must be > 0",
                self.fork_id
            ));
        }
        if !self.concept_dag_q42_path.ends_with(".q42") {
            return Err(format!(
                "Fork `{}` concept_dag_q42_path `{}` must point to a .q42 vault",
                self.fork_id, self.concept_dag_q42_path
            ));
        }
        if self.branch_a.branch != CounterfactualBranchId::BranchA {
            return Err(format!(
                "Fork `{}` branch_a must have CounterfactualBranchId::BranchA",
                self.fork_id
            ));
        }
        if self.branch_b.branch != CounterfactualBranchId::BranchB {
            return Err(format!(
                "Fork `{}` branch_b must have CounterfactualBranchId::BranchB",
                self.fork_id
            ));
        }
        if self.branch_a.branch_graph_iri != STORY_BRANCH_A_GRAPH {
            return Err(format!(
                "Fork `{}` branch_a graph IRI `{}` != `{STORY_BRANCH_A_GRAPH}`",
                self.fork_id, self.branch_a.branch_graph_iri
            ));
        }
        if self.branch_b.branch_graph_iri != STORY_BRANCH_B_GRAPH {
            return Err(format!(
                "Fork `{}` branch_b graph IRI `{}` != `{STORY_BRANCH_B_GRAPH}`",
                self.fork_id, self.branch_b.branch_graph_iri
            ));
        }
        if self.branch_a.concept_dag_node_iri.trim().is_empty()
            || self.branch_b.concept_dag_node_iri.trim().is_empty()
        {
            return Err(format!(
                "Fork `{}` Branch A and Branch B must bind non-empty concept_dag.q42 node IRIs",
                self.fork_id
            ));
        }
        if self.branch_a.concept_dag_node_iri == self.branch_b.concept_dag_node_iri {
            return Err(format!(
                "Fork `{}` Branch A and Branch B cannot bind the exact same concept_dag.q42 node `{}`",
                self.fork_id, self.branch_a.concept_dag_node_iri
            ));
        }
        if self.branch_a.concept_dag_node_hash != q_hash(&self.branch_a.concept_dag_node_iri) {
            return Err(format!(
                "Fork `{}` branch_a concept_dag_node_hash mismatch",
                self.fork_id
            ));
        }
        if self.branch_b.concept_dag_node_hash != q_hash(&self.branch_b.concept_dag_node_iri) {
            return Err(format!(
                "Fork `{}` branch_b concept_dag_node_hash mismatch",
                self.fork_id
            ));
        }
        if let Some(known) = known_concept_iris {
            if !known.contains(&self.branch_a.concept_dag_node_iri) {
                return Err(format!(
                    "Fork `{}` branch_a node `{}` not found in concept_dag.q42",
                    self.fork_id, self.branch_a.concept_dag_node_iri
                ));
            }
            if !known.contains(&self.branch_b.concept_dag_node_iri) {
                return Err(format!(
                    "Fork `{}` branch_b node `{}` not found in concept_dag.q42",
                    self.fork_id, self.branch_b.concept_dag_node_iri
                ));
            }
        }
        Ok(())
    }

    pub fn deterministic_digest_blake3(&self) -> String {
        let mut h = blake3::Hasher::new();
        h.update(self.fork_id.as_bytes());
        h.update(b"|");
        h.update(self.scene_id.as_bytes());
        h.update(&self.trigger_flicks.to_le_bytes());
        h.update(&self.decision_window_flicks.to_le_bytes());
        h.update(self.branch_a.concept_dag_node_iri.as_bytes());
        h.update(b"|");
        h.update(self.branch_b.concept_dag_node_iri.as_bytes());
        h.update(&[match self.default_linear_branch {
            CounterfactualBranchId::BranchA => 0u8,
            CounterfactualBranchId::BranchB => 1u8,
        }]);
        h.finalize().to_hex().to_string()
    }
}
