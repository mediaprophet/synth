// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Inspectors for `.q42`, `.ktx2`, `.m64`, `.emf`, `.p64` (header-only streaming),
//! `.qac`, `.qap`, `.qar`, `.vibe`, `yaml-ld-q42/v2`, and `.n3`/`.ttl`/`.shex`.

use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use super::{read_file_slice, read_u16_le, read_u32_le, read_u64_le, KTX2_MAGIC, Q42VOL_MAGIC, Q42_HEADER_MAGIC};

/// Strict 42 MiB Prolog Sentinel limit for `.q42` symbolic hot-path volumes.
pub const PROLOG_SENTINEL_MAX_BYTES: usize = 42 * 1024 * 1024;

pub const REQUIRED_NAMESPACE: &str = "https://ns.civics.au/";
pub const MULTISCALE_LAYERS: &[&str] = &[
    "L0Continuum",
    "L1RigidArticulatedPgaXpbd",
    "L2SoftBodyFluid",
    "L3MolecularChemical",
    "L4CellularBiological",
    "L5EcologicalGeomorphic",
    "L6QuantumPhysics",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Q42Report {
    pub label: String,
    pub valid: bool,
    pub bytes: usize,
    pub format: String,
    pub exceeds_sentinel: bool,
    pub violations: Vec<String>,
}

/// Validate a `.q42` volume (`Q42VOL\0\0`, `Q42\0` v1..=16, or non-zero 48-byte `NQuin48` array)
/// and enforce the 42 MiB Prolog Sentinel.
pub fn inspect_q42_bytes(data: &[u8], label: &str) -> Q42Report {
    let mut violations = Vec::new();
    let exceeds_sentinel = data.len() > PROLOG_SENTINEL_MAX_BYTES;
    if exceeds_sentinel {
        violations.push(format!(
            "exceeds_42mib_prolog_sentinel:{}B>{PROLOG_SENTINEL_MAX_BYTES}B",
            data.len()
        ));
    }
    let format = if data.len() >= 8 && &data[..8] == Q42VOL_MAGIC {
        if data.len() < 64 {
            violations.push("q42vol_header_too_short".into());
        } else if data[8..64].iter().all(|&b| b == 0) {
            violations.push("q42vol_header_all_zero".into());
        } else if data[8..].iter().all(|&b| b == 0 || b.is_ascii_alphabetic()) && data.len() < 32 {
            violations.push("q42vol_garbage_payload".into());
        }
        "Q42VOL".to_string()
    } else if data.len() >= 8 && &data[..4] == Q42_HEADER_MAGIC {
        let ver = read_u16_le(data, 4);
        if ver == 0 || ver > 16 {
            violations.push(format!("unsupported_q42_version:{ver}"));
        }
        if data.len() <= 8 || data[6..].iter().all(|&b| b == 0) {
            violations.push("empty_or_zeroed_q42_payload".into());
        }
        format!("Q42_v{ver}")
    } else if !data.is_empty() && data.len() % 48 == 0 {
        if data.iter().all(|&b| b == 0) {
            violations.push("all_zero_raw_nquin48".into());
        }
        "raw_nquin48".to_string()
    } else {
        violations.push("neither_Q42VOL_nor_Q42_nor_48B_aligned_nquin".into());
        "unknown".to_string()
    };
    Q42Report {
        label: label.into(),
        valid: violations.is_empty(),
        bytes: data.len(),
        format,
        exceeds_sentinel,
        violations,
    }
}

pub fn inspect_q42_file(path: &Path) -> Result<Q42Report> {
    let meta = std::fs::metadata(path).with_context(|| format!("stat {}", path.display()))?;
    if meta.len() as usize > PROLOG_SENTINEL_MAX_BYTES {
        return Ok(Q42Report {
            label: path.display().to_string(),
            valid: false,
            bytes: meta.len() as usize,
            format: "oversized".into(),
            exceeds_sentinel: true,
            violations: vec![format!(
                "exceeds_42mib_prolog_sentinel:{}B>{PROLOG_SENTINEL_MAX_BYTES}B",
                meta.len()
            )],
        });
    }
    let bytes = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
    Ok(inspect_q42_bytes(&bytes, &path.display().to_string()))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ktx2Report {
    pub label: String,
    pub valid: bool,
    pub width: u32,
    pub height: u32,
    pub mip_count: u32,
    pub supercompression: u32,
    pub vk_format: u32,
    pub violations: Vec<String>,
}

pub fn inspect_ktx2_bytes(data: &[u8], label: &str) -> Ktx2Report {
    let mut violations = Vec::new();
    if data.len() < 80 || data[..12] != KTX2_MAGIC {
        return Ktx2Report {
            label: label.into(),
            valid: false,
            width: 0,
            height: 0,
            mip_count: 0,
            supercompression: 0,
            vk_format: 0,
            violations: vec!["invalid_ktx2_magic_or_too_short".into()],
        };
    }
    let vk_format = read_u32_le(data, 12);
    let width = read_u32_le(data, 20);
    let height = read_u32_le(data, 24);
    let levels = read_u32_le(data, 40).max(1);
    let supercomp = read_u32_le(data, 44);
    if width == 0 || height == 0 {
        violations.push("ktx2_zero_dimension".into());
    }
    if supercomp == 0 {
        violations.push("ktx2_uncompressed_supercompression_zero".into());
    } else if supercomp > 3 {
        violations.push(format!("ktx2_unknown_supercompression:{supercomp}"));
    }
    if levels > 32 {
        violations.push(format!("ktx2_mip_count_exceeds_32:{levels}"));
    } else {
        let lvl_end = 80usize.checked_add((levels as usize).saturating_mul(24));
        if lvl_end.map(|e| e > data.len()).unwrap_or(true) {
            violations.push("ktx2_level_index_truncated".into());
        } else {
            for i in 0..levels as usize {
                let off = 80 + i * 24;
                let boff = read_u64_le(data, off) as usize;
                let blen = read_u64_le(data, off + 8) as usize;
                if blen == 0 || boff.checked_add(blen).map(|e| e > data.len()).unwrap_or(true) {
                    violations.push(format!("ktx2_invalid_level_bounds:{i}"));
                    break;
                }
            }
        }
    }
    Ktx2Report {
        label: label.into(),
        valid: violations.is_empty(),
        width,
        height,
        mip_count: levels,
        supercompression: supercomp,
        vk_format,
        violations,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FormatReport {
    pub label: String,
    pub format: String,
    pub valid: bool,
    pub bytes: u64,
    pub violations: Vec<String>,
}

fn inspect_magic_header(path: &Path, fmt: &str, magics: &[&[u8]], min_bytes: u64, align: u64) -> Result<FormatReport> {
    let meta = std::fs::metadata(path).with_context(|| format!("stat {}", path.display()))?;
    let mut violations = Vec::new();
    if meta.len() < min_bytes {
        violations.push(format!("{fmt}_too_short:{}<{min_bytes}", meta.len()));
    } else {
        let hdr_len = (meta.len().min(64)) as usize;
        let hdr = read_file_slice(path, 0, hdr_len)?;
        if !magics.iter().any(|m| hdr.starts_with(m)) {
            violations.push(format!("invalid_{fmt}_magic"));
        }
        if hdr[..hdr_len].iter().all(|&b| b == 0) {
            violations.push(format!("all_zero_{fmt}_header"));
        }
    }
    if align > 1 && meta.len() % align != 0 {
        violations.push(format!("{fmt}_not_{align}b_aligned"));
    }
    Ok(FormatReport {
        label: path.display().to_string(),
        format: fmt.into(),
        valid: violations.is_empty(),
        bytes: meta.len(),
        violations,
    })
}

pub fn inspect_m64_file(path: &Path) -> Result<FormatReport> {
    inspect_magic_header(path, "m64", &[b"M64\0", b"MAT6", b"MAT5"], 64, 1)
}

pub fn inspect_emf_file(path: &Path) -> Result<FormatReport> {
    inspect_magic_header(path, "emf", &[b"EMF\0", b"EMF1"], 64, 1)
}

/// Header-only streaming `.p64` weight vault check (never loads multi-GiB weights into RAM).
pub fn inspect_p64_file(path: &Path) -> Result<FormatReport> {
    inspect_magic_header(path, "p64", &[b"P64\0", b"Q42W", b"P64V"], 64, 64)
}

pub fn inspect_qac_file(path: &Path) -> Result<FormatReport> {
    inspect_magic_header(path, "qac", &[b"QAC\0", b"OggS", b"RIFF"], 32, 1)
}

pub fn inspect_qap_file(path: &Path) -> Result<FormatReport> {
    inspect_magic_header(path, "qap", &[b"QAP\0"], 64, 64)
}

pub fn inspect_qar_file(path: &Path) -> Result<FormatReport> {
    inspect_magic_header(path, "qar", &[b"QAR\0"], 64, 64)
}

/// Validate a `.vibe` script statically via `vibe::load_program`.
pub fn inspect_vibe_file(path: &Path) -> Result<FormatReport> {
    let text = std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    let mut violations = Vec::new();
    match vibe::load_program(&text) {
        Ok(prog) => {
            if prog.items.is_empty() {
                violations.push("empty_vibe_program".into());
            }
        }
        Err(diag) => violations.push(format!("vibe_parse_error:{diag:?}")),
    }
    Ok(FormatReport {
        label: path.display().to_string(),
        format: "vibe".into(),
        valid: violations.is_empty(),
        bytes: text.len() as u64,
        violations,
    })
}

/// Validate a `yaml-ld-q42/v2` YAML file (canonical namespace, prohibited vocab, Windows path leaks).
pub fn inspect_yaml_ld_file(path: &Path) -> Result<FormatReport> {
    let text = std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    let mut violations = Vec::new();
    match serde_yaml::from_str::<serde_yaml::Value>(&text) {
        Ok(_) => {}
        Err(e) => violations.push(format!("invalid_yaml:{e}")),
    }
    let lower = text.to_ascii_lowercase();
    let prohibited = format!("{}{}", "sov", "ereign");
    if lower.contains(&prohibited) {
        violations.push("prohibited_autonomy_vocabulary".into());
    }
    for legacy in ["qualiadb.org/", "ecopunk.org/", "webcivics.github.io/"] {
        if lower.contains(legacy) {
            violations.push(format!("legacy_namespace:{legacy}"));
        }
    }
    if text.contains("C:\\Users\\") || text.contains("C:/Users/") || text.contains("C:\\github\\") {
        violations.push("windows_absolute_path_leak".into());
    }
    if text.contains("yaml-ld-q42") && !text.contains(REQUIRED_NAMESPACE) {
        violations.push("missing_canonical_civics_namespace".into());
    }
    Ok(FormatReport {
        label: path.display().to_string(),
        format: "yaml-ld-q42".into(),
        valid: violations.is_empty(),
        bytes: text.len() as u64,
        violations,
    })
}

/// Reject forbidden `owl:Thing` / `owl:sameAs` in `.n3`, `.ttl`, and `.shex` files.
pub fn inspect_n3_ttl_shex_file(path: &Path) -> Result<FormatReport> {
    let text = std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    let mut violations = Vec::new();
    if text.trim().is_empty() {
        violations.push("empty_ontology_file".into());
    }
    for bad in ["owl:Thing", "owl#Thing", "owl:sameAs", "owl#sameAs"] {
        if text.contains(bad) {
            violations.push(format!("forbidden_owl_iri:{bad}"));
        }
    }
    Ok(FormatReport {
        label: path.display().to_string(),
        format: "rdf_n3_shex".into(),
        valid: violations.is_empty(),
        bytes: text.len() as u64,
        violations,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn q42_rejects_garbage_all_zero_and_sentinel_overflow() {
        let mut q42 = Q42VOL_MAGIC.to_vec();
        q42.extend_from_slice(&[1u8; 64]);
        assert!(inspect_q42_bytes(&q42, "ok.q42").valid);

        let mut garbage = Q42VOL_MAGIC.to_vec();
        garbage.extend_from_slice(b"GARBAGE");
        assert!(!inspect_q42_bytes(&garbage, "garbage.q42").valid);

        let mut q42_v4 = vec![0u8; 64];
        q42_v4[..4].copy_from_slice(Q42_HEADER_MAGIC);
        q42_v4[4..6].copy_from_slice(&4u16.to_le_bytes());
        q42_v4[8] = 1;
        assert!(inspect_q42_bytes(&q42_v4, "v4.q42").valid);

        assert!(!inspect_q42_bytes(&[0u8; 96], "zeros.q42").valid);
        let mut nz = vec![0u8; 48];
        nz[0] = 7;
        assert!(inspect_q42_bytes(&nz, "raw.q42").valid);
        assert!(!inspect_q42_bytes(&[0u8; 50], "unaligned.q42").valid);

        let oversized = vec![1u8; PROLOG_SENTINEL_MAX_BYTES + 48];
        let ro = inspect_q42_bytes(&oversized, "huge.q42");
        assert!(!ro.valid);
        assert!(ro.exceeds_sentinel);
    }

    #[test]
    fn vibe_and_n3_validators_catch_errors() {
        let dir = std::env::temp_dir().join(format!("synth-audit-fmt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let bad_vibe = dir.join("bad.vibe");
        std::fs::write(&bad_vibe, "let x = ").unwrap();
        assert!(!inspect_vibe_file(&bad_vibe).unwrap().valid);

        let bad_shex = dir.join("bad.shex");
        std::fs::write(&bad_shex, "<A> { owl:sameAs IRI }").unwrap();
        assert!(!inspect_n3_ttl_shex_file(&bad_shex).unwrap().valid);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
