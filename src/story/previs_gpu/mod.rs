// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Real Etalon 3D `.10d` Stage Previs Rasterizer, 17-Joint `SKL2` Pose Guide Emitter,
//! 2D Storyboard PNG Contact Sheet Compositor & Missing-Asset `.10d` v2 Bootstrap (`FR-PRV-01..05`).
//!
//! `render_10d_stage_previs_aov6` is a deterministic CPU reference perspective Z-buffer
//! rasterizer over `etalon_render::spatial_math` (`camera`, `pga`) for headless portability,
//! distinct from Etalon WGSL GPU compute/render passes.

mod bootstrap_10d;
mod contact_sheet;
mod holo_and_shot;
mod math;
mod png_codec;
mod raster_10d_mesh;
mod raster_aov6;
mod raster_ellipsoid;
mod raster_helpers;
mod skl2_pose;
mod types;

#[cfg(test)]
mod tests_previs;
#[cfg(test)]
mod tests_skl2_png;

pub use bootstrap_10d::{
    bootstrap_missing_10d_assets, build_holographic_v2_proxy_10d, scan_and_bootstrap_missing_10d,
    Bootstrap10dReport, Bootstrapped10dAssetReceipt,
};
pub use contact_sheet::{
    render_storyboard_contact_sheet_png, write_storyboard_contact_sheet_png, ContactSheetConfig,
    StoryboardContactSheetOutput, StoryboardShotPreview,
};
pub use holo_and_shot::{inspect_10d_holo_metadata, render_shot_entry_previs_aov6};
pub use png_codec::{encode_rgba8_png, inspect_png_chunks};
pub use raster_aov6::{compute_aov6_depth_normal_histograms, render_10d_stage_previs_aov6};
pub use skl2_pose::{
    actor_pose_to_stage_ellipsoids, build_skl2_guide_pose_document,
    evaluate_17joint_skl2_actor_pose, write_guide_pose_skl2_json, GuidePoseFrame,
    GuidePoseSkl2Document, PgaMotor3D, Skl2ActorPose, Skl2Archetype, Skl2JointTransform,
};
pub use types::{
    Aov6HistogramSummary, DecodedHoloMetadata, PrevisRenderConfig, StageAssetInstance,
    StageEllipsoidPrimitive, StagePrevisRenderOutput, GUIDE_POSE_SKL2_FILENAME,
    SKL2_GUIDE_JOINT_COUNT, STORYBOARD_CONTACT_SHEET_FILENAME,
};
