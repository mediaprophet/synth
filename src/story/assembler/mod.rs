// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Multi-Scene Story Master Assembler (`synth story assemble` / `synth_story_assemble`).
//!
//! Ingests real OpenEXR 2.0 rendered/guide frames, validates `NaN`/Inf cleanliness,
//! harmonizes cross-shot Oklab continuity (`DeltaE00 < 1.2`), enforces `gate_story_v3`
//! ITU-R BT.1702 Harding flash (`< 3.0 Hz`) + ITU-R BS.1770 loudness (`-23 LUFS`),
//! embeds STU-28 Haar DWT Anchor92 watermarks, loads & composes real `.10d` scene stages
//! into `QBDL` `.hmc` containers, emits all 6 delivery embodiments, and signs C2PA 2.1
//! Permissive Commons receipts with CNSA 2.0 QECP-87.

mod cmaf_av1;
mod exr_io;
mod hmc_and_audio;
mod oklab_reframe;
mod orchestrator;
mod orchestrator_helpers;
mod stage_10d_compose;
mod stage_10d_loader;

#[cfg(test)]
mod tests_exr_10d;
#[cfg(test)]
mod tests_master_qc;

pub use orchestrator::{assemble_story_master, ALL_DELIVERY_EMBODIMENTS};
