// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Full `.emf` v3 / `Q42EMF64` v4 / Schema 134 & `.qac` v1 wave-profile validation.
//!
//! Under `feature = "ecosystem"` (default), `Q42EMF64` v4 and `qac\0\0\0\0\0` v1
//! envelopes are opened via `qualia_core_db::q42::field_envelope::StructuralView`
//! with full BLAKE3 index-digest and per-chunk payload-digest verification.
//! Under `--no-default-features`, a pure-Rust structural validator enforces the
//! identical 128-byte header, directory, alignment, padding, CRC-32C, and TLV rules
//! (note: BLAKE3 digest verification requires `feature = "ecosystem"` because
//! `blake3` is not a direct dependency of `synth-audit`).
//!
//! On top of structural integrity, this module enforces:
//! - Critical metadata block schema admission against the spec-defined schema registry
//!   (rejecting unknown critical schemas such as `schema_type = 65000, flags = 0x1`).
//! - Schema 134 epistemic class extraction and validation.
//! - `VIS_ONLY` standpoint rejection of non-visible waveband/modality terms.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use super::read_u16_le;
#[cfg(not(feature = "ecosystem"))]
use super::{crc32c, read_u32_le, read_u64_le};

/// Canonical magic bytes for `Q42EMF64` v4 field envelopes.
pub const EMF_V4_MAGIC: &[u8; 8] = b"Q42EMF64";
/// Canonical magic bytes for `.qac` v1 acoustic field envelopes.
pub const QAC_V1_MAGIC: &[u8; 8] = b"qac\0\0\0\0\0";
/// Maximum resident file size admitted by `.emf` / `.qac` inspection (256 MiB).
pub const EMF_MAX_FILE_BYTES: u64 = 256 * 1024 * 1024;

#[cfg(not(feature = "ecosystem"))]
const ENVELOPE_HEADER_BYTES: usize = 128;
#[cfg(not(feature = "ecosystem"))]
const ENVELOPE_DIR_BYTES: usize = 128;
#[cfg(not(feature = "ecosystem"))]
const MAX_METADATA_BYTES: u64 = 4 << 20;
#[cfg(not(feature = "ecosystem"))]
const MAX_ENTRIES: u32 = 4096;
#[cfg(not(feature = "ecosystem"))]
const MAX_BLOCKS: u32 = 4096;
#[cfg(not(feature = "ecosystem"))]
const MAX_FIELDS_PER_BLOCK: u32 = 128;
#[cfg(not(feature = "ecosystem"))]
const MAX_STRING_BYTES: u32 = 16 << 10;
#[cfg(not(feature = "ecosystem"))]
const MAX_CHUNK_BYTES: u64 = 16 << 20;
#[cfg(not(feature = "ecosystem"))]
const MAX_AGGREGATE_DECODED_BYTES: u64 = 256 << 20;

/// Schema IDs recognized for critical blocks (`flags & 1 != 0`) in `.emf` v4 envelopes
/// (shared 1..=5 plus EMF-specific 103, 105..=107, 132..=138).
const KNOWN_EMF_SCHEMAS: &[u16] = &[
    1, 2, 3, 4, 5, 103, 105, 106, 107, 132, 133, 134, 135, 136, 137, 138,
];

/// Schema IDs recognized for critical blocks (`flags & 1 != 0`) in `.qac` v1 envelopes
/// (shared 1..=5 plus QAC-specific 200..=209).
const KNOWN_QAC_SCHEMAS: &[u16] = &[
    1, 2, 3, 4, 5, 200, 201, 202, 203, 204, 205, 206, 207, 208, 209,
];

/// Schema 134 epistemic classification for `.emf` wave-profile evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EmfEpistemicClass {
    VisOnly,
    BiophysicalProspect,
    CalibratedMeasurement,
    Empirical,
    ModelEstimate,
    Hypothesis,
    Counterfactual,
    Fictional,
}

impl EmfEpistemicClass {
    /// Parse an epistemic class name case-insensitively (accepts `snake_case`,
    /// `kebab-case`, `PascalCase`, and `SCREAMING_SNAKE_CASE`).
    pub fn from_name(name: &str) -> Result<Self> {
        let norm: String = name
            .trim()
            .chars()
            .filter(|c| !matches!(c, '_' | '-' | ' '))
            .map(|c| c.to_ascii_lowercase())
            .collect();
        match norm.as_str() {
            "visonly" => Ok(Self::VisOnly),
            "biophysicalprospect" => Ok(Self::BiophysicalProspect),
            "calibratedmeasurement" => Ok(Self::CalibratedMeasurement),
            "empirical" => Ok(Self::Empirical),
            "modelestimate" => Ok(Self::ModelEstimate),
            "hypothesis" => Ok(Self::Hypothesis),
            "counterfactual" => Ok(Self::Counterfactual),
            "fictional" => Ok(Self::Fictional),
            _ => bail!("unknown EMF epistemic class: {name:?}"),
        }
    }

    /// Canonical `snake_case` wire representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VisOnly => "vis_only",
            Self::BiophysicalProspect => "biophysical_prospect",
            Self::CalibratedMeasurement => "calibrated_measurement",
            Self::Empirical => "empirical",
            Self::ModelEstimate => "model_estimate",
            Self::Hypothesis => "hypothesis",
            Self::Counterfactual => "counterfactual",
            Self::Fictional => "fictional",
        }
    }
}

/// Unambiguous non-visible modality substrings rejected under `EmfEpistemicClass::VisOnly`.
const VIS_ONLY_FORBIDDEN_SUBSTRINGS: &[&str] = &[
    "thermal",
    "lwir",
    "mwir",
    "swir",
    "nir",
    "nearir",
    "near-ir",
    "infrared",
    "ultraviolet",
    "radar",
    "xray",
    "x-ray",
    "gamma",
    "microwave",
    "radio",
    "bioelectric",
    "magnetic",
    "sub-terahertz",
    "terahertz",
];

/// Short non-visible modality tokens matched on camelCase / delimiter token boundaries
/// so visible names like `DirectVisible` or `SelfLit` do not trigger false positives.
const VIS_ONLY_FORBIDDEN_TOKENS: &[&str] = &["ir", "uv", "sar", "elf", "vlf"];

fn tokenize_standpoint(standpoint: &str) -> Vec<String> {
    let chars: Vec<char> = standpoint.chars().collect();
    let mut tokens = Vec::new();
    let mut current = String::new();
    for (i, &ch) in chars.iter().enumerate() {
        if !ch.is_alphanumeric() {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
            continue;
        }
        let split_camel = if i > 0 && !current.is_empty() {
            let prev = chars[i - 1];
            let next = chars.get(i + 1).copied();
            ((prev.is_ascii_lowercase() || prev.is_ascii_digit()) && ch.is_ascii_uppercase())
                || (prev.is_ascii_uppercase()
                    && ch.is_ascii_uppercase()
                    && next.is_some_and(|n| n.is_ascii_lowercase()))
        } else {
            false
        };
        if split_camel {
            tokens.push(std::mem::take(&mut current));
        }
        current.push(ch.to_ascii_lowercase());
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

/// Validate that a declared sensor/observer standpoint is consistent with an
/// `.emf` epistemic class. Under [`EmfEpistemicClass::VisOnly`], non-visible
/// waveband and modality standpoints are rejected fail-closed.
pub fn validate_emf_standpoint(class: EmfEpistemicClass, standpoint: &str) -> Result<(), String> {
    if class != EmfEpistemicClass::VisOnly {
        return Ok(());
    }
    let trimmed = standpoint.trim();
    if trimmed.is_empty() {
        return Err("vis_only_empty_standpoint".into());
    }
    let lower = trimmed.to_ascii_lowercase();
    for &bad in VIS_ONLY_FORBIDDEN_SUBSTRINGS {
        if lower.contains(bad) {
            return Err(format!(
                "vis_only_rejects_non_visible_standpoint:{trimmed} (matched '{bad}')"
            ));
        }
    }
    let tokens = tokenize_standpoint(trimmed);
    for token in &tokens {
        if VIS_ONLY_FORBIDDEN_TOKENS.contains(&token.as_str()) {
            return Err(format!(
                "vis_only_rejects_non_visible_standpoint:{trimmed} (matched token '{token}')"
            ));
        }
    }
    Ok(())
}

/// Structural and admission report for an `.emf` or `.qac` container.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmfReport {
    pub label: String,
    pub format: String,
    pub version: u16,
    pub valid: bool,
    pub bytes: usize,
    pub entry_count: u32,
    pub metadata_blocks: usize,
    pub modes: Vec<u16>,
    pub epistemic_class: Option<String>,
    pub index_digest_hex: Option<String>,
    pub violations: Vec<String>,
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0F) as usize] as char);
    }
    out
}

fn push_unique_mode(modes: &mut Vec<u16>, mode: u16) {
    if !modes.contains(&mode) {
        modes.push(mode);
    }
}

/// Inspect `.emf` container bytes (`Q42EMF64` v4, `EMF\0` / `EMF1` v3 or legacy).
pub fn inspect_emf_bytes(data: &[u8], label: &str) -> EmfReport {
    if data.starts_with(EMF_V4_MAGIC) {
        return inspect_envelope_bytes(data, label, false);
    }
    if data.starts_with(b"EMF\0") || data.starts_with(b"EMF1") {
        let mut violations = Vec::new();
        let mut version = 0u16;
        let format = if data.len() < 64 {
            violations.push(format!("emf_too_short:{}<64", data.len()));
            "emf_legacy".to_string()
        } else {
            version = read_u16_le(data, 4);
            if data[4..64].iter().all(|&b| b == 0) {
                violations.push("all_zero_emf_header".into());
            }
            if version == 3 {
                "emf_v3".to_string()
            } else {
                "emf_legacy".to_string()
            }
        };
        return EmfReport {
            label: label.into(),
            format,
            version,
            valid: violations.is_empty(),
            bytes: data.len(),
            entry_count: 0,
            metadata_blocks: 0,
            modes: Vec::new(),
            epistemic_class: None,
            index_digest_hex: None,
            violations,
        };
    }
    EmfReport {
        label: label.into(),
        format: "unknown".into(),
        version: 0,
        valid: false,
        bytes: data.len(),
        entry_count: 0,
        metadata_blocks: 0,
        modes: Vec::new(),
        epistemic_class: None,
        index_digest_hex: None,
        violations: vec!["invalid_emf_magic_or_too_short".into()],
    }
}

/// Inspect an `.emf` file on disk with a 256 MiB resident read cap.
/// Oversized files are inspected header-only and flagged fail-closed.
pub fn inspect_emf_file(path: &Path) -> Result<EmfReport> {
    inspect_envelope_file(path, false)
}

/// Inspect `.qac` container bytes (`qac\0\0\0\0\0` v1, `OggS`, or `RIFF`).
pub fn inspect_qac_bytes(data: &[u8], label: &str) -> EmfReport {
    if data.starts_with(QAC_V1_MAGIC) {
        return inspect_envelope_bytes(data, label, true);
    }
    if data.starts_with(b"OggS") || data.starts_with(b"RIFF") {
        let format = if data.starts_with(b"OggS") {
            "qac_ogg"
        } else {
            "qac_riff"
        };
        let mut violations = Vec::new();
        if data.len() < 32 {
            violations.push(format!("{format}_too_short:{}<32", data.len()));
        } else if data[4..32].iter().all(|&b| b == 0) {
            violations.push(format!("all_zero_{format}_header"));
        }
        return EmfReport {
            label: label.into(),
            format: format.into(),
            version: 0,
            valid: violations.is_empty(),
            bytes: data.len(),
            entry_count: 0,
            metadata_blocks: 0,
            modes: Vec::new(),
            epistemic_class: None,
            index_digest_hex: None,
            violations,
        };
    }
    EmfReport {
        label: label.into(),
        format: "unknown".into(),
        version: 0,
        valid: false,
        bytes: data.len(),
        entry_count: 0,
        metadata_blocks: 0,
        modes: Vec::new(),
        epistemic_class: None,
        index_digest_hex: None,
        violations: vec!["invalid_qac_magic_or_too_short".into()],
    }
}

/// Inspect a `.qac` file on disk with a 256 MiB resident read cap.
/// Oversized files are inspected header-only and flagged fail-closed.
pub fn inspect_qac_file(path: &Path) -> Result<EmfReport> {
    inspect_envelope_file(path, true)
}

fn inspect_envelope_file(path: &Path, is_qac: bool) -> Result<EmfReport> {
    let meta = std::fs::metadata(path).with_context(|| format!("stat {}", path.display()))?;
    let label = path.display().to_string();
    if meta.len() > EMF_MAX_FILE_BYTES {
        let hdr_len = meta.len().min(128) as usize;
        let mut f = File::open(path).with_context(|| format!("open {}", path.display()))?;
        let mut hdr = vec![0u8; hdr_len];
        f.read_exact(&mut hdr)
            .with_context(|| format!("read header {}", path.display()))?;
        let (format, version) = if is_qac {
            if hdr.starts_with(QAC_V1_MAGIC) && hdr.len() >= 10 {
                ("qac_v1", read_u16_le(&hdr, 8))
            } else if hdr.starts_with(b"OggS") {
                ("qac_ogg", 0)
            } else if hdr.starts_with(b"RIFF") {
                ("qac_riff", 0)
            } else {
                ("unknown", 0)
            }
        } else if hdr.starts_with(EMF_V4_MAGIC) && hdr.len() >= 10 {
            ("emf_v4_q42emf64", read_u16_le(&hdr, 8))
        } else if (hdr.starts_with(b"EMF\0") || hdr.starts_with(b"EMF1")) && hdr.len() >= 6 {
            let v = read_u16_le(&hdr, 4);
            (if v == 3 { "emf_v3" } else { "emf_legacy" }, v)
        } else {
            ("unknown", 0)
        };
        let limit_violation = if is_qac {
            "qac_exceeds_256mib_resident_limit"
        } else {
            "emf_exceeds_256mib_resident_limit"
        };
        return Ok(EmfReport {
            label,
            format: format.into(),
            version,
            valid: false,
            bytes: usize::try_from(meta.len()).unwrap_or(usize::MAX),
            entry_count: 0,
            metadata_blocks: 0,
            modes: Vec::new(),
            epistemic_class: None,
            index_digest_hex: None,
            violations: vec![limit_violation.into()],
        });
    }
    let bytes = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
    Ok(if is_qac {
        inspect_qac_bytes(&bytes, &label)
    } else {
        inspect_emf_bytes(&bytes, &label)
    })
}

fn inspect_envelope_bytes(data: &[u8], label: &str, is_qac: bool) -> EmfReport {
    let format = if is_qac { "qac_v1" } else { "emf_v4_q42emf64" };
    let expected_version = if is_qac { 1u16 } else { 4u16 };
    let known_schemas = if is_qac {
        KNOWN_QAC_SCHEMAS
    } else {
        KNOWN_EMF_SCHEMAS
    };
    let tag = if is_qac { "qac_v1" } else { "emf_v4" };

    #[cfg(feature = "ecosystem")]
    {
        use qualia_core_db::q42::field_envelope::{Family, Limits, StructuralView};

        let version = if data.len() >= 10 {
            read_u16_le(data, 8)
        } else {
            0
        };
        let family = if is_qac {
            Family::QacV1Candidate
        } else {
            Family::EmfV4Candidate
        };
        let mut violations = Vec::new();
        let mut entry_count = 0u32;
        let mut metadata_blocks = 0usize;
        let mut modes = Vec::new();
        let mut epistemic_class = None;
        let mut index_digest_hex = None;

        match StructuralView::open(data, family, Limits::default()) {
            Ok(view) => {
                entry_count = view.entry_count();
                index_digest_hex = Some(hex_encode(view.index_digest()));
                for idx in 1..=entry_count {
                    match view.entry(idx) {
                        Ok(entry) => push_unique_mode(&mut modes, entry.mode()),
                        Err(e) => violations.push(format!("{tag}_entry_{idx}_invalid:{e:?}")),
                    }
                    if let Err(e) = view.verify_chunk(idx) {
                        violations.push(format!("{tag}_chunk_{idx}_invalid:{e:?}"));
                    }
                }
                for block in view.blocks() {
                    metadata_blocks += 1;
                    let schema_type = block.schema_type();
                    let is_critical = (block.flags() & 1) != 0;
                    if is_critical && !known_schemas.contains(&schema_type) {
                        violations.push(format!("{tag}_unknown_critical_schema:{schema_type}"));
                    }
                    if schema_type == 134 {
                        for field in block.fields() {
                            if field.key() == 8 && field.type_tag() == 6 {
                                if let Ok(raw_class) = std::str::from_utf8(field.value()) {
                                    match EmfEpistemicClass::from_name(raw_class) {
                                        Ok(cls) => {
                                            epistemic_class = Some(cls.as_str().to_string());
                                        }
                                        Err(_) => {
                                            epistemic_class = Some(raw_class.to_string());
                                            violations.push(format!(
                                                "{tag}_unknown_epistemic_class:{raw_class}"
                                            ));
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            Err(e) => violations.push(format!("{tag}_structural_error:{e:?}")),
        }

        EmfReport {
            label: label.into(),
            format: format.into(),
            version: if version == 0 {
                expected_version
            } else {
                version
            },
            valid: violations.is_empty(),
            bytes: data.len(),
            entry_count,
            metadata_blocks,
            modes,
            epistemic_class,
            index_digest_hex,
            violations,
        }
    }

    #[cfg(not(feature = "ecosystem"))]
    {
        inspect_envelope_pure(data, label, format, tag, expected_version, known_schemas)
    }
}

#[cfg(not(feature = "ecosystem"))]
fn align_up(n: u64, align: u64) -> Result<u64, &'static str> {
    n.checked_add(align - 1)
        .map(|v| v & !(align - 1))
        .ok_or("overflow")
}

#[cfg(not(feature = "ecosystem"))]
fn slice_extent(data: &[u8], start: u64, len: u64) -> Result<&[u8], &'static str> {
    let end = start.checked_add(len).ok_or("overflow")?;
    let s = usize::try_from(start).map_err(|_| "extent")?;
    let e = usize::try_from(end).map_err(|_| "extent")?;
    data.get(s..e).ok_or("extent")
}

#[cfg(not(feature = "ecosystem"))]
fn check_crc128(row: &[u8]) -> bool {
    if row.len() != 128 {
        return false;
    }
    let mut copy = [0u8; 128];
    copy.copy_from_slice(row);
    copy[124..].fill(0);
    crc32c(&copy) == read_u32_le(row, 124)
}

#[cfg(not(feature = "ecosystem"))]
fn check_zero(bytes: &[u8]) -> bool {
    bytes.iter().all(|&b| b == 0)
}

#[cfg(not(feature = "ecosystem"))]
fn tlv_item(bytes: &[u8]) -> Result<(&[u8], &[u8], &[u8]), &'static str> {
    let h = bytes.get(..16).ok_or("metadata_truncated")?;
    let n = u64::from(read_u32_le(h, 8));
    let padded = align_up(n, 8)?;
    let value = slice_extent(bytes, 16, n)?;
    if !check_zero(slice_extent(bytes, 16 + n, padded - n)?) {
        return Err("tlv_padding_nonzero");
    }
    let total = 16u64.checked_add(padded).ok_or("overflow")?;
    let start = usize::try_from(total).map_err(|_| "extent")?;
    let tail = bytes.get(start..).ok_or("metadata_truncated")?;
    Ok((h, value, tail))
}

#[cfg(not(feature = "ecosystem"))]
fn validate_tlv_primitive(tag: u8, count: u32, value: &[u8]) -> Result<(), &'static str> {
    let width = match tag {
        1 | 4 | 8 | 9 | 11 => Some(4u64),
        2 | 3 | 5 => Some(8u64),
        6 | 7 => Some(1u64),
        10 => Some(2u64),
        _ => None,
    };
    if let Some(w) = width {
        let expected = u64::from(count).checked_mul(w).ok_or("overflow")?;
        if expected != value.len() as u64 {
            return Err("tlv_primitive_length_mismatch");
        }
    }
    match tag {
        4 => {
            for chunk in value.chunks_exact(4) {
                if !f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]).is_finite() {
                    return Err("tlv_nonfinite_f32");
                }
            }
        }
        5 => {
            for chunk in value.chunks_exact(8) {
                if !f64::from_le_bytes([
                    chunk[0], chunk[1], chunk[2], chunk[3], chunk[4], chunk[5], chunk[6], chunk[7],
                ])
                .is_finite()
                {
                    return Err("tlv_nonfinite_f64");
                }
            }
        }
        6 => {
            if value.len() as u64 > u64::from(MAX_STRING_BYTES) {
                return Err("tlv_string_limit");
            }
            if value.iter().any(u8::is_ascii_control) || std::str::from_utf8(value).is_err() {
                return Err("tlv_invalid_utf8_string");
            }
        }
        _ => {}
    }
    Ok(())
}

#[cfg(not(feature = "ecosystem"))]
fn inspect_envelope_pure(
    data: &[u8],
    label: &str,
    format: &str,
    tag: &str,
    expected_version: u16,
    known_schemas: &[u16],
) -> EmfReport {
    let mut violations = Vec::new();
    let mut entry_count = 0u32;
    let mut metadata_blocks = 0usize;
    let mut modes = Vec::new();
    let mut epistemic_class = None;
    let mut index_digest_hex = None;
    let mut version = 0u16;

    let fail = |violations: Vec<String>,
                version: u16,
                entry_count: u32,
                metadata_blocks: usize,
                modes: Vec<u16>,
                epistemic_class: Option<String>,
                index_digest_hex: Option<String>| EmfReport {
        label: label.into(),
        format: format.into(),
        version,
        valid: violations.is_empty(),
        bytes: data.len(),
        entry_count,
        metadata_blocks,
        modes,
        epistemic_class,
        index_digest_hex,
        violations,
    };

    if data.len() < ENVELOPE_HEADER_BYTES {
        violations.push(format!("{tag}_header_too_short:{}", data.len()));
        return fail(
            violations,
            version,
            entry_count,
            metadata_blocks,
            modes,
            epistemic_class,
            index_digest_hex,
        );
    }
    let h = &data[..ENVELOPE_HEADER_BYTES];
    version = read_u16_le(h, 8);
    if version != expected_version {
        violations.push(format!("{tag}_unexpected_version:{version}"));
    }
    if !check_crc128(h) {
        violations.push(format!("{tag}_header_crc_mismatch"));
    }
    if data.len() as u64 > EMF_MAX_FILE_BYTES {
        violations.push(format!("{tag}_exceeds_256mib_resident_limit"));
    }
    let header_bytes = read_u16_le(h, 10);
    let flags = read_u32_le(h, 12);
    let file_bytes = read_u64_le(h, 16);
    let dir_offset = read_u64_le(h, 24);
    let count = read_u32_le(h, 32);
    let entry_size = read_u16_le(h, 36);
    let entry_stride_ver = read_u16_le(h, 38);
    let meta_offset = read_u64_le(h, 40);
    let meta_len = read_u64_le(h, 48);

    if header_bytes != ENVELOPE_HEADER_BYTES as u16
        || (flags & !1) != 0
        || file_bytes != data.len() as u64
        || dir_offset != ENVELOPE_HEADER_BYTES as u64
        || entry_size != ENVELOPE_DIR_BYTES as u16
        || entry_stride_ver != 1
    {
        violations.push(format!("{tag}_invalid_header_fields"));
    }
    if !check_zero(&h[88..124]) {
        violations.push(format!("{tag}_header_reserved_nonzero"));
    }
    if count > MAX_ENTRIES {
        violations.push(format!("{tag}_entry_count_limit:{count}"));
    }
    if meta_len > MAX_METADATA_BYTES {
        violations.push(format!("{tag}_metadata_bytes_limit:{meta_len}"));
    }
    index_digest_hex = Some(hex_encode(&h[56..88]));

    if !violations.is_empty() {
        return fail(
            violations,
            version,
            entry_count,
            metadata_blocks,
            modes,
            epistemic_class,
            index_digest_hex,
        );
    }

    let Some(dir_len) = u64::from(count).checked_mul(ENVELOPE_DIR_BYTES as u64) else {
        violations.push(format!("{tag}_directory_overflow"));
        return fail(
            violations,
            version,
            entry_count,
            metadata_blocks,
            modes,
            epistemic_class,
            index_digest_hex,
        );
    };
    let Some(meta_start) = (ENVELOPE_HEADER_BYTES as u64).checked_add(dir_len) else {
        violations.push(format!("{tag}_meta_offset_overflow"));
        return fail(
            violations,
            version,
            entry_count,
            metadata_blocks,
            modes,
            epistemic_class,
            index_digest_hex,
        );
    };
    if meta_offset != meta_start {
        violations.push(format!("{tag}_meta_offset_mismatch"));
        return fail(
            violations,
            version,
            entry_count,
            metadata_blocks,
            modes,
            epistemic_class,
            index_digest_hex,
        );
    }

    let directory = match slice_extent(data, ENVELOPE_HEADER_BYTES as u64, dir_len) {
        Ok(d) => d,
        Err(e) => {
            violations.push(format!("{tag}_directory_{e}"));
            return fail(
                violations,
                version,
                entry_count,
                metadata_blocks,
                modes,
                epistemic_class,
                index_digest_hex,
            );
        }
    };
    let metadata = match slice_extent(data, meta_start, meta_len) {
        Ok(m) => m,
        Err(e) => {
            violations.push(format!("{tag}_metadata_{e}"));
            return fail(
                violations,
                version,
                entry_count,
                metadata_blocks,
                modes,
                epistemic_class,
                index_digest_hex,
            );
        }
    };

    let alignment = if (flags & 1) != 0 { 4096u64 } else { 64u64 };
    let mut next = match meta_start
        .checked_add(meta_len)
        .ok_or("overflow")
        .and_then(|meta_end| align_up(meta_end, alignment).map(|n| (meta_end, n)))
    {
        Ok((meta_end, aligned)) => {
            match slice_extent(data, meta_end, aligned - meta_end) {
                Ok(pad) if check_zero(pad) => aligned,
                Ok(_) => {
                    violations.push(format!("{tag}_metadata_padding_nonzero"));
                    return fail(
                        violations,
                        version,
                        entry_count,
                        metadata_blocks,
                        modes,
                        epistemic_class,
                        index_digest_hex,
                    );
                }
                Err(e) => {
                    violations.push(format!("{tag}_metadata_padding_{e}"));
                    return fail(
                        violations,
                        version,
                        entry_count,
                        metadata_blocks,
                        modes,
                        epistemic_class,
                        index_digest_hex,
                    );
                }
            }
        }
        Err(e) => {
            violations.push(format!("{tag}_metadata_align_{e}"));
            return fail(
                violations,
                version,
                entry_count,
                metadata_blocks,
                modes,
                epistemic_class,
                index_digest_hex,
            );
        }
    };

    entry_count = count;
    let mut prior_key: Option<(u32, i64, u64, u16, u32)> = None;
    let mut decoded_total = 0u64;
    for (idx, row) in directory.chunks_exact(ENVELOPE_DIR_BYTES).enumerate() {
        let row_num = idx + 1;
        if !check_crc128(row) {
            violations.push(format!("{tag}_dir_crc_mismatch:{row_num}"));
            break;
        }
        if !check_zero(&row[78..80]) || !check_zero(&row[116..124]) {
            violations.push(format!("{tag}_dir_reserved_nonzero:{row_num}"));
            break;
        }
        let mode = read_u16_le(row, 0);
        let row_flags = read_u32_le(row, 4);
        let stream_id = read_u32_le(row, 8);
        let start_tick = read_u64_le(row, 16) as i64;
        let time_count = read_u64_le(row, 24);
        let spatial_key = read_u64_le(row, 32);
        let payload_offset = read_u64_le(row, 40);
        let stored_bytes = read_u64_le(row, 48);
        let decoded_bytes = read_u64_le(row, 56);
        let record_count = read_u64_le(row, 64);
        let stride = read_u32_le(row, 72);
        let codec = read_u16_le(row, 76);
        let descriptor_id = read_u32_le(row, 112);

        if (row_flags & !7) != 0 || descriptor_id == 0 || stride == 0 || record_count == 0 {
            violations.push(format!("{tag}_dir_invalid_fields:{row_num}"));
            break;
        }
        if codec != 0 {
            violations.push(format!("{tag}_unknown_codec:{codec}"));
            break;
        }
        if ((row_flags & 2) == 0 && (start_tick != 0 || time_count != 0))
            || ((row_flags & 2) != 0 && time_count == 0)
            || ((row_flags & 4) == 0 && spatial_key != 0)
        {
            violations.push(format!("{tag}_dir_flag_key_mismatch:{row_num}"));
            break;
        }
        let key = (stream_id, start_tick, spatial_key, mode, descriptor_id);
        if prior_key.is_some_and(|p| p >= key) {
            violations.push(format!("{tag}_dir_order_violation:{row_num}"));
            break;
        }
        prior_key = Some(key);

        let Some(size) = record_count.checked_mul(u64::from(stride)) else {
            violations.push(format!("{tag}_dir_size_overflow:{row_num}"));
            break;
        };
        if size != stored_bytes || size != decoded_bytes || payload_offset != next {
            violations.push(format!("{tag}_dir_payload_mismatch:{row_num}"));
            break;
        }
        decoded_total = match decoded_total.checked_add(size) {
            Some(v) => v,
            None => {
                violations.push(format!("{tag}_decoded_overflow:{row_num}"));
                break;
            }
        };
        if size > MAX_CHUNK_BYTES || decoded_total > MAX_AGGREGATE_DECODED_BYTES {
            violations.push(format!("{tag}_decoded_limit:{row_num}"));
            break;
        }
        if slice_extent(data, next, size).is_err() {
            violations.push(format!("{tag}_payload_extent:{row_num}"));
            break;
        }
        let end = match next.checked_add(size) {
            Some(v) => v,
            None => {
                violations.push(format!("{tag}_payload_end_overflow:{row_num}"));
                break;
            }
        };
        next = match align_up(end, alignment) {
            Ok(v) => v,
            Err(e) => {
                violations.push(format!("{tag}_payload_align_{e}:{row_num}"));
                break;
            }
        };
        match slice_extent(data, end, next - end) {
            Ok(pad) if check_zero(pad) => {}
            Ok(_) => {
                violations.push(format!("{tag}_payload_padding_nonzero:{row_num}"));
                break;
            }
            Err(e) => {
                violations.push(format!("{tag}_payload_padding_{e}:{row_num}"));
                break;
            }
        }
        push_unique_mode(&mut modes, mode);
    }

    if violations.is_empty() && next != data.len() as u64 {
        violations.push(format!("{tag}_trailing_bytes"));
    }

    // Validate metadata TLV blocks and enforce critical schema admission.
    if violations.is_empty() {
        let mut remaining = metadata;
        let mut prev_block_id = 0u32;
        let mut block_count = 0u32;
        while !remaining.is_empty() {
            block_count = match block_count.checked_add(1) {
                Some(v) if v <= MAX_BLOCKS => v,
                _ => {
                    violations.push(format!("{tag}_metadata_block_limit"));
                    break;
                }
            };
            let (bh, mut body, tail) = match tlv_item(remaining) {
                Ok(parts) => parts,
                Err(e) => {
                    violations.push(format!("{tag}_{e}"));
                    break;
                }
            };
            remaining = tail;
            let block_id = read_u32_le(bh, 0);
            let schema_type = read_u16_le(bh, 4);
            let block_flags = read_u32_le(bh, 12);
            if block_id <= prev_block_id || (block_flags & !1) != 0 {
                violations.push(format!("{tag}_metadata_block_invalid:{block_id}"));
                break;
            }
            prev_block_id = block_id;
            metadata_blocks += 1;

            if (block_flags & 1) != 0 && !known_schemas.contains(&schema_type) {
                violations.push(format!("{tag}_unknown_critical_schema:{schema_type}"));
            }

            let mut prev_key = 0u16;
            let mut field_count = 0u32;
            while !body.is_empty() {
                field_count = match field_count.checked_add(1) {
                    Some(v) if v <= MAX_FIELDS_PER_BLOCK => v,
                    _ => {
                        violations.push(format!("{tag}_metadata_field_limit"));
                        break;
                    }
                };
                let (fh, val, ftail) = match tlv_item(body) {
                    Ok(parts) => parts,
                    Err(e) => {
                        violations.push(format!("{tag}_{e}"));
                        break;
                    }
                };
                body = ftail;
                let key = read_u16_le(fh, 0);
                let type_tag = fh[2];
                let fflags = fh[3];
                let elem_count = read_u32_le(fh, 4);
                let reserved = read_u32_le(fh, 12);
                if key <= prev_key || (fflags & !1) != 0 || reserved != 0 {
                    violations.push(format!("{tag}_metadata_field_invalid:{key}"));
                    break;
                }
                prev_key = key;
                if let Err(e) = validate_tlv_primitive(type_tag, elem_count, val) {
                    violations.push(format!("{tag}_{e}"));
                    break;
                }
                if schema_type == 134 && key == 8 && type_tag == 6 {
                    if let Ok(raw_class) = std::str::from_utf8(val) {
                        match EmfEpistemicClass::from_name(raw_class) {
                            Ok(cls) => epistemic_class = Some(cls.as_str().to_string()),
                            Err(_) => {
                                epistemic_class = Some(raw_class.to_string());
                                violations.push(format!(
                                    "{tag}_unknown_epistemic_class:{raw_class}"
                                ));
                            }
                        }
                    }
                }
            }
            if !violations.is_empty() && !body.is_empty() {
                break;
            }
        }
    }

    fail(
        violations,
        version,
        entry_count,
        metadata_blocks,
        modes,
        epistemic_class,
        index_digest_hex,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE_ROOT: &str =
        r"C:\github\qualiaDB\crates\qualia-core-db\src\q42\field_envelope\fixtures";

    #[test]
    fn epistemic_class_roundtrips_and_rejects_unknown() {
        for (input, expected) in [
            ("VIS_ONLY", EmfEpistemicClass::VisOnly),
            ("vis_only", EmfEpistemicClass::VisOnly),
            ("VisOnly", EmfEpistemicClass::VisOnly),
            ("biophysical_prospect", EmfEpistemicClass::BiophysicalProspect),
            (
                "CalibratedMeasurement",
                EmfEpistemicClass::CalibratedMeasurement,
            ),
            ("empirical", EmfEpistemicClass::Empirical),
            ("model_estimate", EmfEpistemicClass::ModelEstimate),
            ("hypothesis", EmfEpistemicClass::Hypothesis),
            ("counterfactual", EmfEpistemicClass::Counterfactual),
            ("fictional", EmfEpistemicClass::Fictional),
        ] {
            let parsed = EmfEpistemicClass::from_name(input).unwrap();
            assert_eq!(parsed, expected);
            assert_eq!(
                EmfEpistemicClass::from_name(parsed.as_str()).unwrap(),
                expected
            );
        }
        assert!(EmfEpistemicClass::from_name("unverified_guess").is_err());
    }

    #[test]
    fn validate_emf_standpoint_enforces_vis_only_boundary() {
        for bad in [
            "ThermalLWIR",
            "NearIR",
            "near-ir",
            "UV",
            "Ultraviolet",
            "Radar",
            "SAR",
            "X-Ray",
            "xray",
            "Gamma",
            "Microwave",
            "Radio",
            "Bioelectric",
            "Magnetic",
            "ELF",
            "VLF",
            "Sub-Terahertz",
            "Terahertz",
            "LWIR",
            "MWIR",
            "SWIR",
            "NIR",
            "Infrared",
            "",
        ] {
            assert!(
                validate_emf_standpoint(EmfEpistemicClass::VisOnly, bad).is_err(),
                "VIS_ONLY should reject standpoint {bad:?}"
            );
        }
        for good in [
            "HumanPhotopicD65",
            "HumanScotopic",
            "HumanPhotopic",
            "SrgbD65",
            "VisibleRgb",
            "VisibleSpectrum",
            "DirectVisible",
        ] {
            assert!(
                validate_emf_standpoint(EmfEpistemicClass::VisOnly, good).is_ok(),
                "VIS_ONLY should accept standpoint {good:?}"
            );
        }
        // Non-VIS_ONLY epistemic classes may carry non-visible standpoints.
        assert!(
            validate_emf_standpoint(EmfEpistemicClass::CalibratedMeasurement, "ThermalLWIR")
                .is_ok()
        );
        assert!(validate_emf_standpoint(EmfEpistemicClass::Empirical, "NearIR").is_ok());
    }

    #[test]
    fn emf_and_qac_reject_corrupt_truncated_and_zero_bytes() {
        assert!(!inspect_emf_bytes(&[], "empty.emf").valid);
        assert!(!inspect_emf_bytes(&[0u8; 128], "zeros.emf").valid);
        assert!(!inspect_emf_bytes(b"NOPE0000", "bad.emf").valid);
        assert!(!inspect_emf_bytes(b"Q42EMF64", "trunc.emf").valid);

        let mut legacy = vec![0u8; 64];
        legacy[..4].copy_from_slice(b"EMF\0");
        legacy[4..6].copy_from_slice(&3u16.to_le_bytes());
        legacy[8] = 1;
        let rep = inspect_emf_bytes(&legacy, "v3.emf");
        assert!(rep.valid);
        assert_eq!(rep.format, "emf_v3");
        assert_eq!(rep.version, 3);

        let mut all_zero_legacy = vec![0u8; 64];
        all_zero_legacy[..4].copy_from_slice(b"EMF\0");
        assert!(!inspect_emf_bytes(&all_zero_legacy, "zero_legacy.emf").valid);

        assert!(!inspect_qac_bytes(&[], "empty.qac").valid);
        assert!(!inspect_qac_bytes(&[0u8; 128], "zeros.qac").valid);
        assert!(!inspect_qac_bytes(b"BADMAGIC", "bad.qac").valid);
        assert!(!inspect_qac_bytes(b"qac\0\0\0\0\0", "trunc.qac").valid);

        let mut ogg = vec![0u8; 64];
        ogg[..4].copy_from_slice(b"OggS");
        ogg[5] = 2;
        let ogg_rep = inspect_qac_bytes(&ogg, "ok.qac");
        assert!(ogg_rep.valid);
        assert_eq!(ogg_rep.format, "qac_ogg");
    }

    #[test]
    fn candidate_emf_fixtures_pass() {
        let dir = Path::new(FIXTURE_ROOT).join("candidate");
        if !dir.is_dir() {
            return;
        }
        let mut checked = 0usize;
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            if name.starts_with("emf_candidate-") && name.ends_with(".emf") {
                let rep = inspect_emf_file(&path).unwrap();
                assert!(
                    rep.valid,
                    "expected candidate fixture {name} to pass, got violations: {:?}",
                    rep.violations
                );
                assert_eq!(rep.format, "emf_v4_q42emf64");
                assert_eq!(rep.version, 4);
                assert!(rep.index_digest_hex.is_some());
                assert!(rep.metadata_blocks >= 1);
                checked += 1;
            }
        }
        assert!(checked > 0, "expected emf_candidate-*.emf fixtures in {dir:?}");
    }

    #[test]
    fn malformed_emf_fixtures_fail_closed() {
        let dir = Path::new(FIXTURE_ROOT).join("malformed");
        if !dir.is_dir() {
            return;
        }
        let mut checked = 0usize;
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            if name.starts_with("emf_candidate-") && name.ends_with(".emf") {
                #[cfg(not(feature = "ecosystem"))]
                if matches!(
                    name.as_str(),
                    "emf_candidate-payload.emf"
                        | "emf_candidate-payload-digest-tail.emf"
                        | "emf_candidate-root-tail.emf"
                ) {
                    continue;
                }
                let rep = inspect_emf_file(&path).unwrap();
                assert!(
                    !rep.valid,
                    "expected malformed fixture {name} to be rejected fail-closed"
                );
                assert!(!rep.violations.is_empty());
                checked += 1;
            }
        }
        assert!(checked > 0, "expected emf_candidate-*.emf fixtures in {dir:?}");
    }
}
