//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//! `WP-SOTA-22` Phase 2c (`H6-Master`): Arbitrary-resolution / N-tile lossless 16-bit
//! spectral OpenEXR (`HALF`), `OUT-05` Harding `< 3 Hz` ITU-R BT.1702 safety gate,
//! CMAF multi-tile segmented master manifest, arbitrary-channel `.qac` Higher-Order
//! Ambisonics / Wave Field Synthesis spatial audio exporter, and `SOTA-12` slim-wire
//! runtime `.10d` + open-master archive packaging.

pub mod exr_cmaf;
pub mod harding_gate;
pub mod open_master_packaging;
pub mod qac_spatial;
pub mod tile_plan;

#[cfg(test)]
mod qa_regression_tests;
#[cfg(test)]
mod tests;

pub use exr_cmaf::{
    build_cmaf_fmp4_ftyp_box, build_cmaf_segment, export_exr_tile_grid,
    write_h6_cmaf_master_manifest, CmafSegmentDescriptor, ColorimetryProfile, ExportedExrTile,
    H6CmafMasterManifest, SeamCheckReport, TileExrInput, H6_CMAF_MANIFEST_SCHEMA,
    SEAM_GATE_MAX_DELTA_LINEAR,
};
pub use harding_gate::{
    evaluate_harding_flash_gate, HardingGateMode, HardingSafetyReport, TemporalFrameStats,
    HARDING_LUMA_DELTA_THRESHOLD, HARDING_MAX_FLASHES_PER_SECOND, HARDING_RED_DELTA_THRESHOLD,
};
pub use open_master_packaging::{
    export_h6_open_master_and_slim_runtime, maybe_export_h6_open_master_and_slim_runtime,
    H6OpenMasterRuntimeReport,
};
pub use qac_spatial::{
    export_qac_spatial_master, hoa_acn_sn3d_weights, make_wfs_ring_speakers,
    verify_qac_spatial_master, AeroAcousticEnvelopeSample, QacSpatialExportReport,
    QacSpatialExportRequest, QacSpatialLayout, QacSpatialMetadata, QAC_MODE_HOA_ACN_SN3D,
    QAC_MODE_WFS_ARRAY, QAC_SPATIAL_METADATA_SCHEMA, QAC_SPATIAL_V1_MAGIC, QAC_SPATIAL_VERSION,
};
pub use tile_plan::{
    assign_tiles_work_stealing_plan, atomic_write_bytes, canonicalize_deepest_existing,
    plan_h6_master_export, sha256_hex, validate_non_zero_sha256_hex, validate_single_filename,
    verify_master_immutability, verify_output_distinct_from_master, H6MasterExportPlan,
    H6MasterTopologyRequest, TileAssignment, TileWindow, TileWorkerSlot, MAX_OVERSCAN_FRACTION,
    RECOMMENDED_OVERSCAN_MAX, RECOMMENDED_OVERSCAN_MIN,
};

use std::path::{Path, PathBuf};

/// Complete output summary emitted by [`export_h6_master_package`].
#[derive(Debug, Clone)]
pub struct H6MasterExportOutcome {
    pub plan: H6MasterExportPlan,
    pub cmaf_manifest_path: PathBuf,
    pub cmaf_manifest: H6CmafMasterManifest,
    pub qac_report: Option<QacSpatialExportReport>,
    pub open_master_runtime: Option<H6OpenMasterRuntimeReport>,
    pub verified_master_sha256_hex: String,
}

/// End-to-end `H6-Master` exporter:
/// 1. Verifies the source Master `.hmc`/`.10d` SHA-256 and output path-isolation before writes.
/// 2. Validates the `OUT-05` Harding `< 3.0 Hz` ITU-R BT.1702 gate over temporal frame stats.
/// 3. Pre-validates `< 1 LSB` quantized HALF seams before atomically writing N-tile EXR files.
/// 4. Optionally exports the arbitrary-channel `.qac` Ambisonics/WFS spatial master atomically.
/// 5. Preserves untouched `.10d` open masters and atomically emits slim runtime `.runtime.10d`
///    + `.10d.offline-master` + `{stem}-open-master.json` when exporting a `.10d` / `.hmc` master.
/// 6. Atomically writes `h6_master.cmaf.json` referencing immutable Master SHA-256 & colorimetry.
/// 7. Re-verifies Master `.hmc`/`.10d` SHA-256 after export to prove 100% immutability.
#[allow(clippy::too_many_arguments)]
pub fn export_h6_master_package(
    master_path: &Path,
    plan: &H6MasterExportPlan,
    tiles: &[TileExrInput],
    temporal_frames: &[TemporalFrameStats],
    fps: f32,
    harding_mode: HardingGateMode,
    colorimetry: ColorimetryProfile,
    qac_req: Option<(&QacSpatialExportRequest, &str)>,
    out_dir: &Path,
) -> Result<H6MasterExportOutcome, String> {
    let pre_sha = verify_master_immutability(master_path, &plan.master_sha256_hex)?;
    verify_output_distinct_from_master(&out_dir.join("h6_master.cmaf.json"), master_path)?;
    if let Some((_, filename)) = qac_req {
        let safe_name = validate_single_filename(filename)?;
        verify_output_distinct_from_master(&out_dir.join(safe_name), master_path)?;
    }

    let (safe_frames, harding_safety) =
        evaluate_harding_flash_gate(temporal_frames, fps, harding_mode)?;
    let (exported_tiles, seam_report) =
        exr_cmaf::export_exr_tile_grid_isolated(plan, tiles, out_dir, Some(master_path))?;

    let qac_report = match qac_req {
        Some((req, filename)) => {
            if req.master_sha256_hex != pre_sha {
                return Err(
                    "QAC spatial export request master_sha256_hex mismatches plan Master SHA-256"
                        .into(),
                );
            }
            Some(qac_spatial::export_qac_spatial_master_isolated(
                req,
                out_dir,
                filename,
                Some(master_path),
            )?)
        }
        None => None,
    };

    let open_master_runtime =
        open_master_packaging::maybe_export_h6_open_master_and_slim_runtime(
            master_path,
            &pre_sha,
            out_dir,
        )?;
    let open_master_runtime_ref = open_master_runtime.as_ref().and_then(|r| {
        r.open_master_manifest_path
            .file_name()
            .and_then(|s| s.to_str())
            .map(str::to_string)
    });

    let seg_frames = u32::try_from(safe_frames.len().max(1)).unwrap_or(u32::MAX);
    let segment = build_cmaf_segment(0, 0, seg_frames, fps, &exported_tiles)?;

    let cmaf_manifest = H6CmafMasterManifest {
        schema: H6_CMAF_MANIFEST_SCHEMA.to_string(),
        master_sha256_hex: pre_sha.clone(),
        master_width: plan.master_width,
        master_height: plan.master_height,
        tile_cols: plan.tile_cols,
        tile_rows: plan.tile_rows,
        host_count: plan.host_count,
        gpu_count: plan.gpu_count,
        display_count: plan.display_count,
        zero_net_fast_path: plan.zero_net_fast_path,
        colorimetry,
        harding_safety,
        seam_report,
        tiles: exported_tiles,
        segments: vec![segment],
        qac_spatial_ref: qac_report.as_ref().map(|r| r.filename.clone()),
        open_master_runtime_ref,
    };
    let cmaf_manifest_path = write_h6_cmaf_master_manifest(out_dir, &cmaf_manifest)?;
    let post_sha = verify_master_immutability(master_path, &pre_sha)?;

    Ok(H6MasterExportOutcome {
        plan: plan.clone(),
        cmaf_manifest_path,
        cmaf_manifest,
        qac_report,
        open_master_runtime,
        verified_master_sha256_hex: post_sha,
    })
}
