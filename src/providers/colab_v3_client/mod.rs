// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Google Colab Wave v3.0 (`synth.colab-wave/v3`) HTTP (`:8099` Bearer) & Drive Queue Client
//! for Webizen AI Synth Storytelling Volume II (`FR-COL-01..06`).
//!
//! https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
//!
//! Enforces:
//! - Canonical 5 FRS Vol II §2.1 story synthesis waves (`linear_video_diffusion_shot_wave`,
//!   `narrative_storyboard_and_guide_wave`, `cg_3d_scene_path_trace_wave`,
//!   `hybrid_plate_and_cg_composite_wave`, `sonic_dialogue_foley_score_wave`).
//! - 8-stage atomic NVMe -> Google Drive execution model (`COLAB_WAVE_STAGES_V3`).
//! - Split GPU/CPU/TPU hardware profile routing (`ProfileA1L4`, `ProfileA2A100H100`,
//!   `ProfileBHighRamQ42`, `ProfileCTpuJax`) via `validate_routine_against_hardware_profile_v3`.
//! - Fail-closed `Sphere::Selfhood` `TaintedLocalOnly` egress prevention, dual `QECP`
//!   (`Ed25519 + ML-DSA-87`) living-person voice/likeness consent, `< 3.0 Hz` ITU-R BT.1702
//!   Harding safety bounds, non-empty Bearer token requirement, non-2xx HTTP rejection, and
//!   BLAKE3 (+ optional SHA-256) digest verification on every retrieved artifact.

use qualia_core_db::story_bible::FLICKS_PER_SECOND;

mod drive_queue;
mod http_helpers;
mod manifest;
mod routines;
mod status;
mod transport;
mod types;

#[cfg(test)]
mod test_harness;
#[cfg(test)]
mod test_server;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_drive_and_gates;

pub const COLAB_WAVE_SCHEMA_V3: &str = "synth.colab-wave/v3";
pub const COLAB_SHOT_CHECKPOINT_SCHEMA_V3: &str = "synth.colab-shot-checkpoint/v3";
pub const COLAB_JOB_STATUS_SCHEMA_V3: &str = "synth.colab-job-status/v3";
pub const COLAB_ARTIFACT_RECEIPT_SCHEMA_V3: &str = "synth.colab-artifact-receipt/v3";

pub const COLAB_DEFAULT_PORT_V3: u16 = 8099;
pub const COLAB_V3_DEFAULT_TIMEOUT_SECS: u64 = 60;
pub const COLAB_V3_DOWNLOAD_TIMEOUT_SECS: u64 = 180;
pub const COLAB_V3_MAX_ARTIFACT_BYTES: usize = 512 * 1024 * 1024;
pub const COLAB_V3_PROLOG_SENTINEL_MAX_BYTES: u64 = 42 * 1024 * 1024;
pub const COLAB_V3_HARDING_MAX_FLASH_HZ: f64 = 3.0;
pub const COLAB_V3_FLICKS_PER_SECOND: u64 = FLICKS_PER_SECOND;

/// Canonical FRS Vol II §2.1 routine IDs.
pub const ROUTINE_NARRATIVE_STORYBOARD_AND_GUIDE_WAVE: &str = "narrative_storyboard_and_guide_wave";
pub const ROUTINE_LINEAR_VIDEO_DIFFUSION_SHOT_WAVE: &str = "linear_video_diffusion_shot_wave";
pub const ROUTINE_CG_3D_SCENE_PATH_TRACE_WAVE: &str = "cg_3d_scene_path_trace_wave";
pub const ROUTINE_HYBRID_PLATE_AND_CG_COMPOSITE_WAVE: &str = "hybrid_plate_and_cg_composite_wave";
pub const ROUTINE_SONIC_DIALOGUE_FOLEY_SCORE_WAVE: &str = "sonic_dialogue_foley_score_wave";

pub const COLAB_V3_CANONICAL_ROUTINES: [&str; 5] = [
    ROUTINE_NARRATIVE_STORYBOARD_AND_GUIDE_WAVE,
    ROUTINE_LINEAR_VIDEO_DIFFUSION_SHOT_WAVE,
    ROUTINE_CG_3D_SCENE_PATH_TRACE_WAVE,
    ROUTINE_HYBRID_PLATE_AND_CG_COMPOSITE_WAVE,
    ROUTINE_SONIC_DIALOGUE_FOLEY_SCORE_WAVE,
];

/// Canonical 8-stage `synth.colab-wave/v3` execution sequence.
pub const COLAB_WAVE_STAGES_V3: [&str; 8] = [
    "01_ingest_and_consent_verify",
    "02_previs_6channel_guides",
    "03_geometry_rig_3dgs_lod",
    "04_surface_emf_wave_optics",
    "05_video_cg_shot_synthesis",
    "06_qac64_spatial_audio_foley",
    "07_oklab_continuity_and_seal",
    "08_harding_r128_sentinel_gate",
];

pub use drive_queue::{
    collect_drive_queue_artifacts, poll_drive_queue_receipt, submit_to_drive_queue,
    submit_to_drive_queue_with_files,
};
pub use manifest::{
    CharacterConsentGrantV3, ColabV3InputArtifact, ColabWaveV3Manifest, ShotSpecV3,
};
pub use routines::{
    compute_blake3_hex, compute_sha256_hex, validate_blake3_hex_64,
    validate_routine_against_hardware_profile_v3,
};
pub use status::{
    ColabWaveV3ArtifactReceipt, ColabWaveV3JobState, ColabWaveV3JobStatus,
    ColabWaveV3MechanicalGate, ColabWaveV3StageProgress, DriveQueueJobState, DriveQueuePollResult,
    ResumeWaveV3Request, ShotCheckpointState, ShotCheckpointV3, VerifiedDownloadedArtifact,
};
pub use transport::ColabWaveV3Client;
pub use types::{
    ColabHardwareProfileV3, ColabV3ClientError, ColabV3Routine, ColabWaveStageV3,
    HardwareRoutingDecisionV3,
};
