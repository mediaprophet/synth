// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::bundle::{
    verify_arrived_range, BundleReader, BundleWriter, HmcHeaderProbe, HmcProgressiveRangePlanner,
    BUNDLE_ENTRY_ALIGN, BUNDLE_HEADER_SIZE,
};
use qualia_core_db::container_10d::crc32c::{crc32c, crc32c_update};
use qualia_core_db::q42::m64_matter::{
    E64_MAGIC, M64PayloadInterval, M64ReadLimits, M64Reader, M64_MODE_STRATA, M64_VERSION,
};
use std::fs;

use super::phases::{admit_dem_raster_mm, sha256_hex, verify_scale_conformance};
use super::{BiosphereSubstrateCompileRequest, SubstrateCompilationReceipt};

/// Phase 3 (`hmc_packing` & `hmc_verification`): builds 64-byte aligned `.e64` strata container,
/// packs it with the substrate manifest into a 64-byte aligned `.hmc` (`QBDL`) bundle, and
/// verifies every `.e64` record CRC-32C and `.hmc` SHA-256 / range digest.
pub fn compile_and_verify_biosphere_substrate(
    request: &BiosphereSubstrateCompileRequest,
) -> Result<SubstrateCompilationReceipt, String> {
    if request.sector_slug.trim().is_empty() {
        return Err("sector_slug must be non-empty".into());
    }

    // Phase 1: DEM admission.
    let (elevations_mm, dem_admission) =
        admit_dem_raster_mm(&request.dem_elev_mm_path, request.width, request.height)?;

    // Phase 2: Scale conformance (L0-L6 + 0.0005 m guard).
    let scale_conformance = verify_scale_conformance(request, &dem_admission)?;

    // Phase 3a: Encode 64-byte aligned `.e64` container with Mode 0x02 strata records.
    let e64_bytes = build_e64_strata_container(request, &elevations_mm)?;
    if let Some(parent) = request.output_e64_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("mkdir e64 parent: {e}"))?;
        }
    }
    fs::write(&request.output_e64_path, &e64_bytes)
        .map_err(|e| format!("Failed writing `{}`: {e}", request.output_e64_path.display()))?;

    // Verify `.e64` structurally and cryptographically via QualiaDB's M64Reader.
    let chunk_count = elevations_mm.len().div_ceil(4096).max(1);
    let m64_limits = M64ReadLimits {
        max_file_bytes: e64_bytes.len().max(1024),
        max_chunks: chunk_count,
        max_records: elevations_mm.len() as u64,
    };
    let mut scratch = vec![M64PayloadInterval::default(); chunk_count];
    let m64_reader = M64Reader::parse(&e64_bytes, m64_limits, &mut scratch)
        .map_err(|e| format!("Generated .e64 failed M64Reader verification: {e}"))?;
    let m64_ver = m64_reader.verification();
    if m64_ver.record_crc_checked != elevations_mm.len() as u64 {
        return Err("Verified .e64 record CRC count mismatch".into());
    }

    // Phase 3b: Pack `.hmc` (`QBDL`) bundle (64-byte page-aligned entries).
    let e64_sha256_hex = sha256_hex(&e64_bytes);
    let manifest_json = serde_json::json!({
        "schema": "qualia.biosphere-substrate/v1",
        "sector_slug": request.sector_slug,
        "srid_geodetic_code": request.srid_geodetic_code,
        "origin_lat_deg": request.origin_lat_deg,
        "origin_lon_deg": request.origin_lon_deg,
        "origin_elevation_mm": request.origin_elevation_mm,
        "cell_size_mm": request.cell_size_mm,
        "width": request.width,
        "height": request.height,
        "dem_admission": &dem_admission,
        "scale_conformance": &scale_conformance,
        "e64_sha256": &e64_sha256_hex,
    });
    let manifest_bytes = serde_json::to_vec_pretty(&manifest_json)
        .map_err(|e| format!("Serialize substrate manifest: {e}"))?;

    let mut writer = BundleWriter::new();
    writer
        .add_file("manifest.json", "manifest", manifest_bytes, None)
        .map_err(|e| format!("BundleWriter manifest: {e}"))?;
    writer
        .add_file(
            format!("terrain/{}.e64", request.sector_slug),
            "e64",
            e64_bytes.clone(),
            None,
        )
        .map_err(|e| format!("BundleWriter e64: {e}"))?;

    for extra in &request.additional_entries {
        let extra_bytes = fs::read(&extra.source_path).map_err(|e| {
            format!(
                "Failed to read additional bundle input `{}`: {e}",
                extra.source_path.display()
            )
        })?;
        writer
            .add_file(extra.bundle_key.clone(), extra.kind.clone(), extra_bytes, None)
            .map_err(|e| format!("BundleWriter extra `{}`: {e}", extra.bundle_key))?;
    }

    let hmc_bytes = writer
        .build()
        .map_err(|e| format!("BundleWriter build failed: {e}"))?;
    if let Some(parent) = request.output_hmc_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("mkdir hmc parent: {e}"))?;
        }
    }
    fs::write(&request.output_hmc_path, &hmc_bytes)
        .map_err(|e| format!("Failed writing `{}`: {e}", request.output_hmc_path.display()))?;

    // Phase 3c: Verify `.hmc` whole-file CRC-32C, entry SHA-256 digests, 64B alignment, and range schedule.
    let reader = BundleReader::parse(&hmc_bytes)
        .map_err(|e| format!("BundleReader verification failed: {e}"))?;
    for entry in reader.entries() {
        if entry.offset % (BUNDLE_ENTRY_ALIGN as u64) != 0 {
            return Err(format!(
                "HMC entry `{}` at offset {} is not {}-byte aligned",
                entry.key, entry.offset, BUNDLE_ENTRY_ALIGN
            ));
        }
        if !reader.verify_entry(&entry.key) {
            return Err(format!("HMC entry `{}` SHA-256 check failed", entry.key));
        }
    }

    let probe = HmcHeaderProbe::parse_header_range(&hmc_bytes[..BUNDLE_HEADER_SIZE])
        .map_err(|e| format!("HmcHeaderProbe failed: {e}"))?;
    let (idx_off, idx_len) = probe.index_footer_range();
    let footer_slice = &hmc_bytes[idx_off as usize..(idx_off + idx_len) as usize];
    let planner = HmcProgressiveRangePlanner::from_header_and_index(probe, footer_slice)
        .map_err(|e| format!("HmcProgressiveRangePlanner failed: {e}"))?;
    let schedule = planner.plan_entry_ranges();
    for req in &schedule {
        let start = req.offset as usize;
        let end = start + req.length as usize;
        verify_arrived_range(req, &hmc_bytes[start..end])
            .map_err(|e| format!("HMC range verification failed for `{}`: {e}", req.entry_key))?;
    }

    let receipt = SubstrateCompilationReceipt {
        sector_slug: request.sector_slug.clone(),
        dem_admission,
        scale_conformance,
        e64_path: request.output_e64_path.display().to_string(),
        e64_byte_len: e64_bytes.len(),
        e64_sha256_hex,
        e64_chunks_verified: m64_ver.chunks,
        e64_records_crc_verified: m64_ver.record_crc_checked,
        hmc_path: request.output_hmc_path.display().to_string(),
        hmc_byte_len: hmc_bytes.len(),
        hmc_sha256_hex: sha256_hex(&hmc_bytes),
        hmc_entry_count: reader.entries().len(),
        hmc_page_alignment_bytes: BUNDLE_ENTRY_ALIGN,
        progressive_ranges_verified: schedule.len(),
    };

    if let Some(receipt_path) = &request.output_receipt_path {
        if let Some(parent) = receipt_path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|e| format!("mkdir receipt parent: {e}"))?;
            }
        }
        let receipt_bytes = serde_json::to_vec_pretty(&receipt)
            .map_err(|e| format!("Serialize receipt: {e}"))?;
        fs::write(receipt_path, &receipt_bytes)
            .map_err(|e| format!("Failed writing `{}`: {e}", receipt_path.display()))?;
    }

    Ok(receipt)
}

fn build_e64_strata_container(
    request: &BiosphereSubstrateCompileRequest,
    elevations_mm: &[i32],
) -> Result<Vec<u8>, String> {
    const RECORDS_PER_CHUNK: usize = 4096;
    let total_records = elevations_mm.len();
    let chunk_count = total_records.div_ceil(RECORDS_PER_CHUNK).max(1);
    let header_size = 64usize;
    let dir_bytes = chunk_count * 64;
    let payload_start = header_size + dir_bytes;
    let total_file_size = payload_start + total_records * 64;

    let mut buf = vec![0u8; total_file_size];

    // Write 64-byte M64/E64 v2 header (flags-covering CRC over 0..56 + 60..64).
    buf[0..4].copy_from_slice(&E64_MAGIC);
    buf[4..8].copy_from_slice(&M64_VERSION.to_le_bytes());
    buf[8..16].copy_from_slice(&(header_size as u64).to_le_bytes());
    buf[16..24].copy_from_slice(&(total_file_size as u64).to_le_bytes());
    buf[24..28].copy_from_slice(&(request.origin_lat_deg as f32).to_le_bytes());
    buf[28..32].copy_from_slice(&(request.origin_lon_deg as f32).to_le_bytes());
    buf[32..36].copy_from_slice(&((f64::from(request.origin_elevation_mm) * 0.001) as f32).to_le_bytes());
    buf[36..40].copy_from_slice(&1.0_f32.to_le_bytes());
    buf[40..48].copy_from_slice(&(header_size as u64).to_le_bytes());
    buf[48..56].copy_from_slice(&(chunk_count as u64).to_le_bytes());
    buf[60..64].copy_from_slice(&0u32.to_le_bytes());
    let mut h_crc = crc32c_update(0xFFFF_FFFF, &buf[..56]);
    h_crc = crc32c_update(h_crc, &buf[60..64]);
    let h_crc = !h_crc;
    buf[56..60].copy_from_slice(&h_crc.to_le_bytes());

    let mut running_offset = payload_start;
    for (chunk_idx, elev_chunk) in elevations_mm.chunks(RECORDS_PER_CHUNK).enumerate() {
        let rec_count = elev_chunk.len() as u32;
        let chunk_bytes_len = elev_chunk.len() * 64;
        let h_idx = xy_to_hilbert_u16((chunk_idx % 65536) as u32, (chunk_idx / 65536) as u32);

        // Write 64-byte M64ChunkDirectoryEntry.
        let dir_off = header_size + chunk_idx * 64;
        let h_le = h_idx.to_le_bytes();
        buf[dir_off..dir_off + 8].copy_from_slice(&h_le);
        buf[dir_off + 8..dir_off + 16].copy_from_slice(&(chunk_idx as u64).to_le_bytes());
        buf[dir_off + 16..dir_off + 24].copy_from_slice(&h_idx.to_le_bytes());
        buf[dir_off + 24..dir_off + 32].copy_from_slice(&(running_offset as u64).to_le_bytes());
        buf[dir_off + 32..dir_off + 36].copy_from_slice(&(chunk_bytes_len as u32).to_le_bytes());
        buf[dir_off + 36..dir_off + 40].copy_from_slice(&rec_count.to_le_bytes());
        buf[dir_off + 40..dir_off + 44].copy_from_slice(&request.srid_geodetic_code.to_le_bytes());
        buf[dir_off + 44..dir_off + 46].copy_from_slice(&1u16.to_le_bytes());
        buf[dir_off + 46] = M64_MODE_STRATA;
        buf[dir_off + 47] = 0; // Uncompressed raw records
        // bytes 48..60: bao_root_hash_prefix = [0; 12]
        let dir_crc = crc32c(&buf[dir_off..dir_off + 60]);
        buf[dir_off + 60..dir_off + 64].copy_from_slice(&dir_crc.to_le_bytes());

        // Write 64-byte M64StrataColumnRecord rows with per-record CRC-32C.
        for (rec_i, &elev_mm) in elev_chunk.iter().enumerate() {
            let rec_off = running_offset + rec_i * 64;
            buf[rec_off..rec_off + 4].copy_from_slice(&elev_mm.to_le_bytes());
            buf[rec_off + 4..rec_off + 6].copy_from_slice(&1200u16.to_le_bytes());
            buf[rec_off + 14..rec_off + 16].copy_from_slice(&25u16.to_le_bytes());
            let default_thick = [400u16, 800, 1600, 1200, 2000, 10000];
            for (l_i, &t) in default_thick.iter().enumerate() {
                let off = rec_off + 16 + l_i * 2;
                buf[off..off + 2].copy_from_slice(&t.to_le_bytes());
            }
            buf[rec_off + 28..rec_off + 34].copy_from_slice(&[1, 2, 3, 4, 5, 6]);
            buf[rec_off + 34..rec_off + 40].copy_from_slice(&[64, 128, 192, 128, 64, 10]);
            buf[rec_off + 40..rec_off + 46].copy_from_slice(&[30, 80, 150, 180, 220, 255]);
            buf[rec_off + 52..rec_off + 54].copy_from_slice(&45u16.to_le_bytes());
            buf[rec_off + 54..rec_off + 56].copy_from_slice(&340u16.to_le_bytes());
            buf[rec_off + 56..rec_off + 58].copy_from_slice(&650u16.to_le_bytes());
            buf[rec_off + 58..rec_off + 60].copy_from_slice(&1850u16.to_le_bytes());
            let rec_crc = crc32c(&buf[rec_off..rec_off + 60]);
            buf[rec_off + 60..rec_off + 64].copy_from_slice(&rec_crc.to_le_bytes());
        }

        running_offset += chunk_bytes_len;
    }

    Ok(buf)
}

fn xy_to_hilbert_u16(mut x: u32, mut y: u32) -> u64 {
    let mut d = 0u64;
    let mut s = 1u32 << 15;
    while s > 0 {
        let rx = u32::from((x & s) > 0);
        let ry = u32::from((y & s) > 0);
        d += u64::from(s) * u64::from(s) * u64::from((3 * rx) ^ ry);
        if ry == 0 {
            if rx == 1 {
                x = (s - 1).wrapping_sub(x);
                y = (s - 1).wrapping_sub(y);
            }
            core::mem::swap(&mut x, &mut y);
        }
        s >>= 1;
    }
    d
}
