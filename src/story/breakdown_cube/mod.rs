// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Multi-scene production breakdown (`BreakdownScheduleCube`), virtual cinematography
//! (`CameraRigSpec` & `ShotListEntry` with real `.10d` stage-axis 180-degree line-of-action
//! verification), spatial/data callout overlays (`CalloutOverlaySpec`), and deterministic
//! Branch A / Branch B counterfactual fork points (`InteractiveForkPoint`) implementing
//! Volume I `FR-SCR-02` through `FR-SCR-05`.

pub use qualia_core_db::story_bible::{
    FLICKS_PER_SECOND, STORY_BRANCH_A_GRAPH, STORY_BRANCH_B_GRAPH,
};

mod asset_gap;
mod camera_stage;
mod overlay_and_fork;
mod schedule;
mod types;

#[cfg(test)]
mod tests;

pub use camera_stage::{
    check_stage_180_rule, compile_shot_list_from_scenes, mirror_camera_across_stage_axis,
    validate_shot_list_180_continuity, CameraRigSpec, CameraRigType, ShotListEntry, ShotScale,
    Stage180CheckResult, Stage180Violation, StageAxis10d,
};
pub use overlay_and_fork::{
    CalloutOverlayKind, CalloutOverlaySpec, CounterfactualBranchId, ForkBranchTarget,
    InteractiveForkPoint, ObserverAffordance,
};
pub use schedule::{build_breakdown_schedule_cube, parse_scene_heading};
pub use types::{
    AssetCategory, AssetExtension, AudioCue, AudioCueKind, BootstrapPipeline,
    BreakdownScheduleCube, CastBreakdownEntry, InteriorExterior, MissingAssetBootstrapDescriptor,
    MissingAssetGapReport, PropCue, SceneBreakdownRow, TimeOfDay, VfxCue, VfxKind, WardrobeCue,
    MIN_SHOT_DURATION_FLICKS,
};
