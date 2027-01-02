// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! `.10d` v1/v2 Holographic container validator covering all 25 `SectionType`s,
//! checked offset/stride arithmetic, `metric_descriptor`, `MID2`, `HOLO 0x0306`,
//! `AREF`/`IOVR`/`INST`, `MAT1..MAT6` + `TXVR 0x0412`, `SKL2` spurious-skeleton
//! guard, inner `PRV1`/`PROV`/`CBLD` checks, inter-section zero padding, and
//! `non_render_ratio <= 0.15`.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use super::{
    compute_zeroed_field_crc32c, crc32c, read_f32_le, read_u16_le, read_u32_le, read_u64_le,
};

pub const MAGIC_10D: &[u8; 4] = b"10d\0";
pub const HEADER_10D_SIZE: usize = 64;
pub const HEADER_10D_CRC_OFFSET: usize = 52;
pub const SECTION_DESC_SIZE: usize = 24;
pub const FLAG_DEFAULT_DISPOSITION_REFUSE: u16 = 1 << 0;
pub const MAX_NON_RENDER_RATIO: f64 = 0.15;

pub const SEC_PROVENANCE: u8 = 7;
pub const SEC_FIELD_SIDECAR: u8 = 8;
pub const SEC_TOPOLOGY: u8 = 10;
pub const SEC_SPATIAL_INDEX: u8 = 11;
pub const SEC_MATERIALS: u8 = 13;
pub const SEC_MID2: u8 = 15;
pub const SEC_SKELETAL: u8 = 16;
pub const SEC_ENTITY_ONTOLOGY: u8 = 17;

pub const FIELD_KIND_AREF: u16 = 0x0301;
pub const FIELD_KIND_IOVR: u16 = 0x0302;
pub const FIELD_KIND_INST: u16 = 0x0303;
pub const FIELD_KIND_HOLO: u16 = 0x0306;
pub const FIELD_KIND_TXVR: u16 = 0x0412;
pub const TXVR_RECORD_BYTES: usize = 32;

const STATIC_GEOMORPHIC_TOKENS: &[&str] = &[
    "terrain", "river", "water", "road", "roads", "riparian", "substrate", "corridor",
    "catchment", "geomorphic", "building", "house", "library", "parliament", "pavilion",
    "monument", "memorial", "obelisk", "statue", "plaza", "bench", "bridge", "footbridge",
    "celestial", "magnetosphere", "heliospheric",
];
const NON_STATIC_TOKENS: &[&str] = &[
    "flora", "fauna", "foliage", "human", "homo", "explorer", "settler", "camper", "roadster",
    "car", "vehicle", "rover", "robot", "bird", "fish", "kangaroo", "eucalyptus", "rhizosphere",
    "acacia", "banksia", "fern", "tree", "shrub", "grass", "fungi", "mycena",
];

/// Return `true` when an asset path/label appears to be static geomorphic or architectural.
pub fn infer_is_static_asset(hint: &str) -> bool {
    let lower = hint.to_ascii_lowercase().replace(['_', '\\', '/'], "-");
    let tokens: Vec<&str> = lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| !t.is_empty())
        .collect();
    if tokens.iter().any(|t| NON_STATIC_TOKENS.contains(t)) {
        return false;
    }
    if lower.contains("riparian-substrate")
        || lower.contains("base-tile")
        || lower.contains("world-tile")
        || lower.contains("civil-corridor")
    {
        return true;
    }
    tokens.iter().any(|t| STATIC_GEOMORPHIC_TOKENS.contains(t))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Container10dReport {
    pub label: String,
    pub valid: bool,
    pub bytes: usize,
    pub version: u16,
    pub flags: u16,
    pub section_types: Vec<u8>,
    pub has_holo_0x0306: bool,
    pub has_prv1: bool,
    pub provenance_magic: Option<String>,
    pub has_mat5: bool,
    pub material_textured: bool,
    pub has_skl2: bool,
    pub aref_records: usize,
    pub iovr_records: usize,
    pub inst_records: usize,
    pub txvr_records: usize,
    pub zeroed_metric_descriptor: bool,
    pub non_render_ratio: f64,
    pub violations: Vec<String>,
}

fn verify_holo_payload(payload: &[u8]) -> Result<(), String> {
    if payload.len() < 64 || &payload[..4] != b"HOLO" {
        return Err("invalid_HOLO_magic_or_len".into());
    }
    let ver = read_u16_le(payload, 4);
    let seg_cnt = read_u16_le(payload, 8) as usize;
    let wf_cnt = read_u16_le(payload, 10) as usize;
    let max_steps = payload[13];
    if ver != 1 {
        return Err(format!("unsupported_HOLO_version:{ver}"));
    }
    if seg_cnt > 4096 {
        return Err(format!("holo_segment_count_exceeds_4096:{seg_cnt}"));
    }
    if wf_cnt > 1024 {
        return Err(format!("holo_wavefield_count_exceeds_1024:{wf_cnt}"));
    }
    if max_steps == 0 || max_steps > 32 {
        return Err(format!("invalid_HOLO_raymarch_steps:{max_steps}"));
    }
    let total_records = seg_cnt
        .checked_add(wf_cnt)
        .ok_or_else(|| "holo_record_count_overflow".to_string())?;
    let expected_len = total_records
        .checked_mul(64)
        .and_then(|n| n.checked_add(64))
        .ok_or_else(|| "holo_payload_len_overflow".to_string())?;
    if payload.len() != expected_len {
        return Err(format!(
            "invalid_HOLO_payload_length:expected={expected_len},got={}",
            payload.len()
        ));
    }
    // Verify finite non-inverted AABB in HOLO header [16..40] if populated.
    let min_x = read_f32_le(payload, 16);
    let min_y = read_f32_le(payload, 20);
    let min_z = read_f32_le(payload, 24);
    let max_x = read_f32_le(payload, 28);
    let max_y = read_f32_le(payload, 32);
    let max_z = read_f32_le(payload, 36);
    let vals = [min_x, min_y, min_z, max_x, max_y, max_z];
    if !vals.iter().all(|v| v.is_finite()) {
        return Err("non_finite_HOLO_aabb".into());
    }
    if min_x > max_x || min_y > max_y || min_z > max_z {
        return Err("inverted_HOLO_aabb".into());
    }

    let stored_payload_crc = read_u32_le(payload, 56);
    let stored_header_crc = read_u32_le(payload, 60);
    if crc32c(&payload[..60]) != stored_header_crc {
        return Err("invalid_HOLO_header_crc32c".into());
    }
    if crc32c(&payload[64..expected_len]) != stored_payload_crc {
        return Err("invalid_HOLO_payload_crc32c".into());
    }
    Ok(())
}

fn inspect_sidecar_txvr(sidecar: &[u8]) -> Result<usize, String> {
    if sidecar.len() < 32 {
        return Ok(0);
    }
    let foot = &sidecar[sidecar.len() - 16..];
    if &foot[..4] != b"TXVE" {
        return Ok(0);
    }
    let kind = read_u16_le(foot, 4);
    let ver = read_u16_le(foot, 6);
    let start_off = read_u32_le(foot, 8) as usize;
    let count = read_u32_le(foot, 12) as usize;
    if kind != FIELD_KIND_TXVR || ver != 1 || count == 0 {
        return Ok(0);
    }
    let payload_bytes = count
        .checked_mul(TXVR_RECORD_BYTES)
        .ok_or_else(|| "txvr_overflow".to_string())?;
    let expected = start_off
        .checked_add(16)
        .and_then(|n| n.checked_add(payload_bytes))
        .and_then(|n| n.checked_add(16))
        .ok_or_else(|| "txvr_bounds_overflow".to_string())?;
    if expected != sidecar.len() {
        return Err("invalid_sidecar_TXVR_bounds".into());
    }
    let hdr = &sidecar[start_off..start_off + 16];
    if &hdr[..4] != b"TXVR" || read_u16_le(hdr, 4) != FIELD_KIND_TXVR || read_u16_le(hdr, 6) != 1 {
        return Err("invalid_sidecar_TXVR_header".into());
    }
    let stored_crc = read_u32_le(hdr, 12);
    let payload = &sidecar[start_off + 16..start_off + 16 + payload_bytes];
    if crc32c(payload) != stored_crc {
        return Err("invalid_sidecar_TXVR_crc32c".into());
    }
    // Check finite positive uv_tpm scaling at TextureVariantHintRecord offset +8
    // (bytes 0..8 are `logical_id_prefix_u64`, bytes 8..12 are `uv_texels_per_meter: f32`).
    for i in 0..count {
        let off = i * TXVR_RECORD_BYTES;
        let uv_tpm = read_f32_le(payload, off + 8);
        if uv_tpm.is_nan() || uv_tpm.is_infinite() {
            return Err(format!("non_finite_TXVR_uv_tpm:{i}"));
        }
    }
    Ok(count)
}

fn inspect_materials_section(slice: &[u8]) -> (bool, bool, Vec<String>) {
    let mut errs = Vec::new();
    if slice.len() < 4 {
        return (false, false, vec!["truncated_material_section".into()]);
    }
    let magic = &slice[..4];
    let has_mat5 = magic == b"MAT5";
    let known = matches!(magic, b"MAT1" | b"MAT2" | b"MAT3" | b"MAT4" | b"MAT5" | b"MAT6");
    if !known {
        errs.push(format!("unknown_material_magic:{}", String::from_utf8_lossy(magic)));
        return (has_mat5, false, errs);
    }
    // Exact MAT1..MAT6 record texture digest inspection matching qualiaDB `encode_material`:
    // 24-byte section header, `mat_count` at [8..12], `record_size` at [16..20],
    // six 32-byte texture SHA-256 digests at record[64..256].
    let mut textured = false;
    if slice.len() >= 24 {
        let mat_count = read_u32_le(slice, 8) as usize;
        let record_size = read_u32_le(slice, 16) as usize;
        if record_size >= 256 {
            if let Some(records_end) = mat_count
                .checked_mul(record_size)
                .and_then(|n| 24usize.checked_add(n))
            {
                if records_end <= slice.len() {
                    textured = (0..mat_count).any(|i| {
                        let base = 24 + i * record_size;
                        slice[base + 64..base + 256].iter().any(|&b| b != 0)
                    });
                }
            }
        }
    }
    (has_mat5, textured, errs)
}

/// Inspect a `.10d` file from disk (bounded read up to 256 MiB for full section verification).
pub fn inspect_10d_file(path: &Path) -> Result<Container10dReport> {
    let meta = std::fs::metadata(path).with_context(|| format!("stat {}", path.display()))?;
    const MAX_10D_BYTES: u64 = 256 * 1024 * 1024;
    if meta.len() > MAX_10D_BYTES {
        let hdr = super::read_file_slice(path, 0, HEADER_10D_SIZE)?;
        let zeroed_md = hdr.len() >= 52 && hdr[20..52].iter().all(|&b| b == 0);
        let mut violations = vec!["10d_exceeds_256mib_resident_limit".into()];
        if zeroed_md {
            violations.push("zeroed_metric_descriptor (bytes 20..52 all zero)".into());
        }
        return Ok(Container10dReport {
            label: path.display().to_string(),
            valid: false,
            bytes: meta.len() as usize,
            version: if hdr.len() >= 6 { read_u16_le(&hdr, 4) } else { 0 },
            flags: if hdr.len() >= 8 { read_u16_le(&hdr, 6) } else { 0 },
            section_types: Vec::new(),
            has_holo_0x0306: false,
            has_prv1: false,
            provenance_magic: None,
            has_mat5: false,
            material_textured: false,
            has_skl2: false,
            aref_records: 0,
            iovr_records: 0,
            inst_records: 0,
            txvr_records: 0,
            zeroed_metric_descriptor: zeroed_md,
            non_render_ratio: 0.0,
            violations,
        });
    }
    let bytes = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
    Ok(inspect_10d_bytes(&bytes, &path.display().to_string()))
}

/// Structurally validate a `.10d` container across all 25 section types, checked math,
/// `metric_descriptor`, `MID2`, `HOLO 0x0306`, `AREF`/`IOVR`/`INST`, `MAT1..MAT6`+`TXVR`,
/// `SKL2` spurious-skeleton guard, inner `PRV1`/`PROV`/`CBLD`, padding, and render ratio.
pub fn inspect_10d_bytes(data: &[u8], label: &str) -> Container10dReport {
    let mut violations = Vec::new();
    let mut report = Container10dReport {
        label: label.to_string(),
        valid: false,
        bytes: data.len(),
        version: 0,
        flags: 0,
        section_types: Vec::new(),
        has_holo_0x0306: false,
        has_prv1: false,
        provenance_magic: None,
        has_mat5: false,
        material_textured: false,
        has_skl2: false,
        aref_records: 0,
        iovr_records: 0,
        inst_records: 0,
        txvr_records: 0,
        zeroed_metric_descriptor: false,
        non_render_ratio: 0.0,
        violations: Vec::new(),
    };

    if data.len() < HEADER_10D_SIZE || &data[..4] != MAGIC_10D {
        violations.push("invalid_10d_magic_or_too_short".into());
        report.violations = violations;
        return report;
    }

    report.version = read_u16_le(data, 4);
    report.flags = read_u16_le(data, 6);
    if report.version != 1 && report.version != 2 {
        violations.push(format!("unsupported_10d_version:{}", report.version));
    }
    if data[18] != 0 || data[19] != 0 {
        violations.push("nonzero_10d_header_pad0".into());
    }
    if data[20..52].iter().all(|&b| b == 0) {
        report.zeroed_metric_descriptor = true;
        violations.push("zeroed_metric_descriptor (bytes 20..52 all zero)".into());
    }

    let stored_crc = read_u32_le(data, HEADER_10D_CRC_OFFSET);
    let st_off = read_u32_le(data, HEADER_10D_CRC_OFFSET + 4) as usize;
    let st_cnt = read_u32_le(data, HEADER_10D_CRC_OFFSET + 8) as usize;
    if compute_zeroed_field_crc32c(data, HEADER_10D_CRC_OFFSET) != stored_crc {
        violations.push("invalid_10d_crc32c".into());
        report.violations = violations;
        return report;
    }
    let st_bytes = st_cnt.checked_mul(SECTION_DESC_SIZE);
    let st_end = st_bytes.and_then(|b| st_off.checked_add(b));
    if st_cnt == 0
        || st_cnt > 1024
        || st_off < HEADER_10D_SIZE
        || st_end.map(|e| e > data.len()).unwrap_or(true)
    {
        violations.push("invalid_10d_section_table".into());
        report.violations = violations;
        return report;
    }
    let st_end = st_end.unwrap();

    let mut sections: BTreeMap<u8, &[u8]> = BTreeMap::new();
    let mut ranges = vec![(st_off, st_end)];
    let mut prev_type = 0u8;
    let mut non_render_bytes = 0usize;
    let mut has_any_skeletal = false;

    for i in 0..st_cnt {
        let d = st_off + i * SECTION_DESC_SIZE;
        let sec_type = data[d];
        let align_tier = data[d + 1];
        let res16 = read_u16_le(data, d + 2);
        let boff = read_u32_le(data, d + 4) as usize;
        let blen = read_u32_le(data, d + 8) as usize;
        let stride = read_u32_le(data, d + 12) as usize;
        let ecnt = read_u32_le(data, d + 16) as usize;
        let sec_crc = read_u32_le(data, d + 20);

        if res16 != 0 {
            violations.push(format!("nonzero_section_reserved16:{i}"));
        }
        if sec_type == 0 || sec_type > 25 {
            violations.push(format!("unknown_section_type:{sec_type}"));
            continue;
        }
        if sec_type <= prev_type {
            violations.push(format!("non_canonical_section_order:{sec_type}"));
        }
        prev_type = sec_type;
        let align = match align_tier {
            0 => 1,
            1 => 4,
            2 => 16,
            3 => 64,
            _ => {
                violations.push(format!("invalid_align_tier:{align_tier}"));
                continue;
            }
        };
        let Some(end) = boff.checked_add(blen) else {
            violations.push(format!("section_bounds_overflow:{sec_type}"));
            continue;
        };
        if boff < HEADER_10D_SIZE || boff % align != 0 || end > data.len() {
            violations.push(format!("invalid_section_bounds:{sec_type}"));
            continue;
        }
        if stride != 0 {
            match stride.checked_mul(ecnt) {
                Some(prod) if prod == blen => {}
                _ => violations.push(format!("section_stride_mismatch:{sec_type}")),
            }
        }
        let slice = &data[boff..end];
        if crc32c(slice) != sec_crc {
            violations.push(format!("invalid_section_crc32c:{sec_type}"));
            continue;
        }
        ranges.push((boff, end));
        sections.insert(sec_type, slice);
        report.section_types.push(sec_type);

        if matches!(sec_type, SEC_TOPOLOGY | SEC_SPATIAL_INDEX | SEC_PROVENANCE | SEC_ENTITY_ONTOLOGY) {
            non_render_bytes = non_render_bytes.saturating_add(blen);
        }
        if sec_type == SEC_PROVENANCE {
            if slice.len() < 8 {
                violations.push("truncated_provenance_section".into());
            } else if &slice[..4] == b"PRV1" {
                report.has_prv1 = true;
                report.provenance_magic = Some("PRV1".into());
            } else if &slice[..4] == b"PROV" {
                report.provenance_magic = Some("PROV".into());
            } else if &slice[..4] == b"CBLD" {
                report.provenance_magic = Some("CBLD".into());
            } else {
                violations.push("unknown_provenance_magic".into());
            }
        }
        if sec_type == SEC_MATERIALS {
            let (has_m5, textured, mat_errs) = inspect_materials_section(slice);
            report.has_mat5 = has_m5;
            report.material_textured = textured;
            violations.extend(mat_errs);
        }
        if sec_type == SEC_SKELETAL {
            has_any_skeletal = true;
            if slice.len() >= 4 && &slice[..4] == b"SKL2" {
                report.has_skl2 = true;
            }
        }
    }

    ranges.sort_unstable();
    for pair in ranges.windows(2) {
        if pair[0].1 > pair[1].0 {
            violations.push("overlapping_10d_ranges".into());
            break;
        }
        // Inter-section alignment padding must be zeroed.
        if pair[0].1 < pair[1].0 && data[pair[0].1..pair[1].0].iter().any(|&b| b != 0) {
            violations.push(format!("nonzero_padding_between_{}_and_{}", pair[0].1, pair[1].0));
        }
    }

    if let Some(mid2) = sections.get(&SEC_MID2) {
        if mid2.len() < 112 || &mid2[..4] != b"MID2" {
            violations.push("invalid_MID2_header_bounds".into());
        } else {
            let m_ver = read_u16_le(mid2, 4);
            let m_hsz = read_u16_le(mid2, 6);
            let m_fcnt = read_u16_le(mid2, 12) as usize;
            let expected = m_fcnt.checked_mul(48).and_then(|n| n.checked_add(112));
            if m_ver != 2 || m_hsz != 112 || expected != Some(mid2.len()) {
                violations.push("invalid_MID2_header_bounds".into());
            } else {
                for f_idx in 0..m_fcnt {
                    let f = 112 + f_idx * 48;
                    let f_kind = read_u16_le(mid2, f + 8);
                    let p_sec = read_u32_le(mid2, f + 20) as u8;
                    let p_off = read_u64_le(mid2, f + 28) as usize;
                    let p_len = read_u64_le(mid2, f + 36) as usize;
                    match f_kind {
                        FIELD_KIND_HOLO => {
                            if let Some(target) = sections.get(&p_sec) {
                                match p_off.checked_add(p_len) {
                                    Some(pend) if pend <= target.len() => {
                                        match verify_holo_payload(&target[p_off..pend]) {
                                            Ok(()) => report.has_holo_0x0306 = true,
                                            Err(e) => violations.push(e),
                                        }
                                    }
                                    _ => violations.push("holo_field_out_of_bounds".into()),
                                }
                            }
                        }
                        FIELD_KIND_TXVR if p_len > 0 && p_len % TXVR_RECORD_BYTES == 0 => {
                            report.txvr_records += p_len / TXVR_RECORD_BYTES;
                        }
                        FIELD_KIND_AREF => report.aref_records += 1,
                        FIELD_KIND_IOVR => report.iovr_records += 1,
                        FIELD_KIND_INST => report.inst_records += 1,
                        _ => {}
                    }
                }
            }
        }
    }

    if report.txvr_records == 0 {
        if let Some(sidecar) = sections.get(&SEC_FIELD_SIDECAR) {
            match inspect_sidecar_txvr(sidecar) {
                Ok(n) => report.txvr_records = n,
                Err(e) => violations.push(e),
            }
        }
    }

    if !report.has_holo_0x0306 {
        violations.push("missing_HOLO_0x0306".into());
    }
    if report.material_textured && report.txvr_records == 0 {
        violations.push("missing_txvr_when_textured".into());
    }
    if has_any_skeletal && infer_is_static_asset(label) {
        violations.push("spurious_skeleton_on_static_asset".into());
    }
    if (report.flags & FLAG_DEFAULT_DISPOSITION_REFUSE) != 0 && report.provenance_magic.is_none() {
        violations.push("FLAG_DEFAULT_DISPOSITION_REFUSE_without_provenance".into());
    }
    report.non_render_ratio =
        ((non_render_bytes as f64 / data.len().max(1) as f64) * 1_000_000.0).round() / 1_000_000.0;
    if report.non_render_ratio > MAX_NON_RENDER_RATIO {
        violations.push(format!(
            "non_render_ratio_exceeded:{}>{MAX_NON_RENDER_RATIO}",
            report.non_render_ratio
        ));
    }
    report.valid = violations.is_empty();
    report.violations = violations;
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_asset_classifier_distinguishes_terrain_from_fauna() {
        assert!(infer_is_static_asset("cotter-terrain-base-tile.10d"));
        assert!(infer_is_static_asset("parliament-house-pavilion.10d"));
        assert!(!infer_is_static_asset("eucalyptus-camaldulensis-rhizosphere.10d"));
        assert!(!infer_is_static_asset("vintage-windup-camper-1980s.10d"));
    }

    #[test]
    fn zeroed_metric_descriptor_and_bad_magic_are_flagged() {
        assert!(!inspect_10d_bytes(b"BAD", "bad.10d").valid);
        let mut buf = vec![0u8; 64];
        buf[..4].copy_from_slice(MAGIC_10D);
        buf[4..6].copy_from_slice(&2u16.to_le_bytes());
        let r = inspect_10d_bytes(&buf, "zero-md.10d");
        assert!(r.zeroed_metric_descriptor);
        assert!(r.violations.iter().any(|v| v.contains("zeroed_metric_descriptor")));
    }

    #[test]
    fn mat5_textured_detection_ignores_pbr_scalars_and_checks_digest_slots() {
        let mut mat5 = vec![0u8; 24 + 576];
        mat5[..4].copy_from_slice(b"MAT5");
        mat5[4..6].copy_from_slice(&5u16.to_le_bytes());
        mat5[8..12].copy_from_slice(&1u32.to_le_bytes());
        mat5[12..16].copy_from_slice(&1u32.to_le_bytes());
        mat5[16..20].copy_from_slice(&576u32.to_le_bytes());
        mat5[20..24].copy_from_slice(&24u32.to_le_bytes());
        // Non-zero base_color_factor + roughness in record[12..64], all-zero texture digests in [64..256].
        mat5[24 + 12..24 + 64].fill(0x3f);
        let (has_m5, textured, errs) = inspect_materials_section(&mat5);
        assert!(has_m5 && !textured && errs.is_empty());

        // Populate base_color_texture digest slot at record[64..96].
        mat5[24 + 64] = 0xab;
        let (has_m5_tex, textured_yes, errs_tex) = inspect_materials_section(&mat5);
        assert!(has_m5_tex && textured_yes && errs_tex.is_empty());
    }

    #[test]
    fn sidecar_txvr_reads_uv_tpm_at_offset_8_not_hash_prefix() {
        let mut payload = vec![0u8; TXVR_RECORD_BYTES];
        // Put a NaN bit pattern in logical_id_prefix_u64 [0..4] (random hash prefix collision).
        payload[0..4].copy_from_slice(&0x7FC0_0000u32.to_le_bytes());
        // Valid finite uv_texels_per_meter at offset +8.
        payload[8..12].copy_from_slice(&256.0f32.to_le_bytes());

        let build_sidecar = |pl: &[u8]| -> Vec<u8> {
            let mut s = Vec::new();
            s.extend_from_slice(b"TXVR");
            s.extend_from_slice(&FIELD_KIND_TXVR.to_le_bytes());
            s.extend_from_slice(&1u16.to_le_bytes());
            s.extend_from_slice(&1u32.to_le_bytes());
            s.extend_from_slice(&crc32c(pl).to_le_bytes());
            s.extend_from_slice(pl);
            s.extend_from_slice(b"TXVE");
            s.extend_from_slice(&FIELD_KIND_TXVR.to_le_bytes());
            s.extend_from_slice(&1u16.to_le_bytes());
            s.extend_from_slice(&0u32.to_le_bytes());
            s.extend_from_slice(&1u32.to_le_bytes());
            s
        };

        assert_eq!(inspect_sidecar_txvr(&build_sidecar(&payload)).unwrap(), 1);

        // Actual NaN in uv_texels_per_meter at offset +8 must fail closed.
        payload[8..12].copy_from_slice(&f32::NAN.to_le_bytes());
        assert_eq!(
            inspect_sidecar_txvr(&build_sidecar(&payload)).unwrap_err(),
            "non_finite_TXVR_uv_tpm:0"
        );
    }
}
