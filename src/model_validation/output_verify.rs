// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::types::OUTPUT_VERIFICATION_SCHEMA;
use qualia_core_db::container_10d::integrity::verify_whole_file_crc32c;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

const MAX_OUTPUT_VERIFY_DEPTH: usize = 4;

fn collect_files_recursive(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > MAX_OUTPUT_VERIFY_DEPTH {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        let Ok(meta) = fs::symlink_metadata(&p) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_file() {
            out.push(p);
        } else if meta.is_dir() && p.file_name().and_then(|s| s.to_str()) != Some(".synth") {
            collect_files_recursive(&p, depth + 1, out);
        }
    }
}

/// REQ-9.1 & REQ-9.2: Automated Multi-Format Render & Playback Verification Harness.
pub fn verify_multi_format_outputs(args: Value) -> Result<Value, String> {
    let target_dir = args
        .get("export_dir")
        .and_then(Value::as_str)
        .map(PathBuf::from)
        .or_else(|| crate::project::current().map(|p| p.working.clone()))
        .ok_or("Provide export_dir to verify outputs")?;

    if !target_dir.exists() {
        return Err(format!("Target path does not exist: {}", target_dir.display()));
    }

    let mut files_to_check = Vec::new();
    if target_dir.is_file() {
        files_to_check.push(target_dir.clone());
    } else {
        collect_files_recursive(&target_dir, 0, &mut files_to_check);
    }
    files_to_check.sort();

    let mut format_checks = Vec::new();
    let mut all_passed = true;

    for path in &files_to_check {
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let rel_name = path
            .strip_prefix(&target_dir)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");
        if ext == "hmc" {
            let meta_res = fs::metadata(path);
            let file_len = match meta_res {
                Ok(m) => m.len(),
                Err(e) => {
                    all_passed = false;
                    format_checks.push(json!({
                        "target": rel_name,
                        "format": "hmc",
                        "runtime_profile": "qbdl-hypermedia-bundle",
                        "status": "fail",
                        "metrics": { "error": format!("Failed to stat .hmc file: {e}") }
                    }));
                    continue;
                }
            };

            let range_probe = crate::production::verify_hmc_ontological_index_file_if_present(
                path,
                crate::production::DEFAULT_ONTOLOGICAL_INDEX_MAX_BYTES,
            );
            let integrity: Result<
                (
                    Option<crate::production::HmcSvtIntegrityReport>,
                    Option<crate::production::HmcOntologicalIndexReport>,
                    bool,
                ),
                String,
            > = range_probe.and_then(|onto_rep| {
                if file_len <= crate::production::MAX_HMC_FULL_READ_BYTES {
                    let hmc_bytes = fs::read(path)
                        .map_err(|e| format!("Failed reading .hmc bytes for integrity check: {e}"))?;
                    let bundle = qualia_core_db::bundle::BundleReader::parse(&hmc_bytes)
                        .map_err(|e| e.to_string())?;
                    if onto_rep.is_none()
                        && bundle
                            .entry(qualia_core_db::bundle::ONTOLOGICAL_INDEX_ENTRY_KEY)
                            .is_some()
                    {
                        return Err(
                            "HMC contains manifest/ontological_index.cborld that failed bounded byte-range admission"
                                .to_string(),
                        );
                    }
                    let svt_rep = crate::production::verify_hmc_bundle_integrity(&bundle)?;
                    Ok((Some(svt_rep), onto_rep, false))
                } else if onto_rep.is_some() {
                    Ok((None, onto_rep, true))
                } else {
                    Err(format!(
                        "Oversized .hmc ({file_len} B > {} B full-read budget) lacks verifiable manifest/ontological_index.cborld",
                        crate::production::MAX_HMC_FULL_READ_BYTES
                    ))
                }
            });

            let (valid_hmc, metrics) = match integrity {
                Ok((svt_rep, onto, skipped_full)) => {
                    let onto_json = onto.map(|o| {
                        json!({
                            "chronicle_did": o.chronicle_did,
                            "maturity_tier": o.maturity_tier,
                            "bytes_read": o.bytes_read,
                            "range_reads": o.range_reads,
                            "entity_count": o.entity_count,
                            "meronymy_link_count": o.meronymy_link_count,
                            "tier_chunk_count": o.tier_chunk_count,
                            "structural_cohort_count": o.structural_cohort_count,
                            "waveband_coverage_count": o.waveband_coverage_count,
                            "transduction_link_count": o.transduction_link_count,
                            "page_aligned_4096": o.page_aligned_4096,
                        })
                    });
                    (
                        true,
                        json!({
                            "bytes": file_len,
                            "mat4_texture_digests_verified": svt_rep.as_ref().map_or(0, |r| r.mat4_texture_digests_verified),
                            "svt_ktx2_verified": svt_rep.as_ref().map_or(0, |r| r.svt_ktx2_verified),
                            "exr_16bit_verified": svt_rep.as_ref().map_or(0, |r| r.exr_16bit_verified),
                            "material_dag_verified": svt_rep.as_ref().map_or(0, |r| r.material_dag_verified),
                            "full_bundle_scan_skipped_over_budget": skipped_full,
                            "ontological_index": onto_json,
                        }),
                    )
                }
                Err(err) => (false, json!({ "bytes": file_len, "error": err })),
            };
            if !valid_hmc {
                all_passed = false;
            }
            format_checks.push(json!({
                "target": rel_name,
                "format": "hmc",
                "runtime_profile": "qbdl-hypermedia-bundle",
                "status": if valid_hmc { "pass" } else { "fail" },
                "metrics": metrics
            }));
            continue;
        }

        let Ok(mut bytes) = fs::read(path) else {
            continue;
        };

        match ext.as_str() {
            "10d" => {
                let crc_ok = verify_whole_file_crc32c(&mut bytes).is_ok();
                let decoded_portal =
                    qualia_core_db::render::portal_load_10d::decode_load_10d(&bytes);
                match (crc_ok, decoded_portal) {
                    (true, Ok(bufs)) => {
                        let v_count = bufs.positions.len();
                        let t_count = bufs.triangle_count;
                        let mut min = [f32::INFINITY; 3];
                        let mut max = [f32::NEG_INFINITY; 3];
                        for p in &bufs.positions {
                            for k in 0..3 {
                                min[k] = min[k].min(p[k]);
                                max[k] = max[k].max(p[k]);
                            }
                        }
                        let extent = ((max[0] - min[0]).powi(2)
                            + (max[1] - min[1]).powi(2)
                            + (max[2] - min[2]).powi(2))
                        .sqrt();
                        let valid_bounds = extent.is_finite() && extent > 1e-5;
                        let status = if valid_bounds && v_count >= 3 && t_count >= 1 {
                            "pass"
                        } else {
                            all_passed = false;
                            "fail"
                        };
                        format_checks.push(json!({
                            "target": rel_name,
                            "format": "10d",
                            "runtime_profile": "native-gpu-and-portal-wasm-klod0..klod3",
                            "status": status,
                            "metrics": {
                                "vertices": v_count,
                                "triangles": t_count,
                                "bbox_diagonal_m": extent,
                                "crc32c_valid": true,
                                "materials": bufs.materials.len(),
                                "has_uv01": bufs.uv0.is_some()
                            }
                        }));
                    }
                    (false, Ok(_)) => {
                        all_passed = false;
                        format_checks.push(json!({
                            "target": rel_name,
                            "format": "10d",
                            "runtime_profile": "native-gpu-and-portal-wasm",
                            "status": "fail",
                            "code": "10d_crc32c_invalid",
                            "message": "Whole-file CRC-32C check failed"
                        }));
                    }
                    (crc, Err(e)) => {
                        all_passed = false;
                        format_checks.push(json!({
                            "target": rel_name,
                            "format": "10d",
                            "runtime_profile": "native-gpu-and-portal-wasm",
                            "status": "fail",
                            "code": "10d_decode_failed",
                            "message": format!("crc_valid={crc}, decode_load_10d error: {e}")
                        }));
                    }
                }
            }
            "png" => {
                let valid_sig = bytes.starts_with(b"\x89PNG\r\n\x1a\n") && bytes.len() > 64;
                if !valid_sig {
                    all_passed = false;
                }
                format_checks.push(json!({
                    "target": rel_name,
                    "format": "png",
                    "runtime_profile": "radiance-rgba",
                    "status": if valid_sig { "pass" } else { "fail" },
                    "metrics": { "bytes": bytes.len() }
                }));
            }
            "svg" => {
                let text = String::from_utf8_lossy(&bytes);
                let valid_svg = text.contains("<svg") && text.contains("</svg>");
                if !valid_svg {
                    all_passed = false;
                }
                format_checks.push(json!({
                    "target": rel_name,
                    "format": "svg",
                    "runtime_profile": "locus-vector-svg",
                    "status": if valid_svg { "pass" } else { "fail" },
                    "metrics": { "bytes": bytes.len() }
                }));
            }
            "emf" => {
                let valid_emf = bytes.len() >= 64
                    && (&bytes[0..8] == b"Q42EMF64" || &bytes[0..4] == b"EMF\0");
                if !valid_emf {
                    all_passed = false;
                }
                format_checks.push(json!({
                    "target": rel_name,
                    "format": "emf",
                    "runtime_profile": "electromagnetics-q42emf64",
                    "status": if valid_emf { "pass" } else { "fail" },
                    "metrics": { "bytes": bytes.len() }
                }));
            }
            "m64" => {
                let m64_res = asset_production_vibe::m64_domain_emitters::validate_domain_m64_bytes(
                    &bytes, None,
                );
                let valid_m64 = m64_res.is_ok();
                if !valid_m64 {
                    all_passed = false;
                }
                let mode = m64_res.as_ref().map(|s| s.chunk_record_mode).unwrap_or(0xFF);
                format_checks.push(json!({
                    "target": rel_name,
                    "format": "m64",
                    "runtime_profile": "geodesy-matter-m64",
                    "status": if valid_m64 { "pass" } else { "fail" },
                    "metrics": {
                        "bytes": bytes.len(),
                        "chunk_record_mode": mode
                    }
                }));
            }
            "q42" => {
                let valid_q42 = bytes.len() >= 64 && &bytes[0..4] == b"Q42\x00";
                if !valid_q42 {
                    all_passed = false;
                }
                format_checks.push(json!({
                    "target": rel_name,
                    "format": "q42",
                    "runtime_profile": "qualia-nquin-vault",
                    "status": if valid_q42 { "pass" } else { "fail" },
                    "metrics": { "bytes": bytes.len() }
                }));
            }
            "mp4" | "wav" | "qac" | "dxf" => {
                let non_empty = bytes.len() > 32;
                if !non_empty {
                    all_passed = false;
                }
                format_checks.push(json!({
                    "target": rel_name,
                    "format": ext,
                    "runtime_profile": "media-playback-verify",
                    "status": if non_empty { "pass" } else { "fail" },
                    "metrics": { "bytes": bytes.len() }
                }));
            }
            _ => {}
        }
    }

    let overall = if format_checks.is_empty() {
        "error"
    } else if all_passed {
        "pass"
    } else {
        "fail"
    };

    Ok(json!({
        "schema": OUTPUT_VERIFICATION_SCHEMA,
        "target_dir": target_dir,
        "overall_technical_status": overall,
        "human_visual_acceptance": "pending_human_review",
        "checked_count": format_checks.len(),
        "format_checks": format_checks,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use qualia_core_db::render::assets::Mesh;
    use qualia_core_db::render::compile_10d::compile_mesh_to_10d;
    use std::sync::atomic::{AtomicU64, Ordering};

    static SEQ: AtomicU64 = AtomicU64::new(1);

    fn make_valid_10d() -> Vec<u8> {
        let mesh = Mesh {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            triangles: vec![[0, 1, 2]],
            min: [0.0, 0.0, 0.0],
            max: [1.0, 1.0, 0.0],
        };
        compile_mesh_to_10d(&mesh).expect("compile minimal valid 10d")
    }

    #[test]
    fn verify_outputs_scans_recursively_up_to_depth_4() {
        let id = SEQ.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("synth-out-verify-{}-{id}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let lods = root.join("dist").join("lods");
        let deriv = root.join("dist").join("derivatives");
        let depth4 = root.join("a").join("b").join("c").join("d");
        let depth5 = depth4.join("e");
        fs::create_dir_all(&lods).unwrap();
        fs::create_dir_all(&deriv).unwrap();
        fs::create_dir_all(&depth5).unwrap();
        fs::create_dir_all(root.join(".synth")).unwrap();

        let ten_d = make_valid_10d();
        fs::write(lods.join("lod0.10d"), &ten_d).unwrap();
        fs::write(deriv.join("hero.10d"), &ten_d).unwrap();
        fs::write(depth4.join("d4.10d"), &ten_d).unwrap();
        fs::write(depth5.join("d5.10d"), b"should-not-be-scanned").unwrap();
        fs::write(root.join(".synth").join("ignored.10d"), b"ignored").unwrap();

        let rep = verify_multi_format_outputs(json!({ "export_dir": root.to_string_lossy() }))
            .expect("verify_outputs should succeed");
        assert_eq!(rep["overall_technical_status"], "pass");
        assert_eq!(rep["checked_count"], 3);
        let targets: Vec<&str> = rep["format_checks"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|c| c["target"].as_str())
            .collect();
        assert!(targets.contains(&"dist/lods/lod0.10d"));
        assert!(targets.contains(&"dist/derivatives/hero.10d"));
        assert!(targets.contains(&"a/b/c/d/d4.10d"));
        assert!(!targets.iter().any(|t| t.contains("d5.10d")));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn verify_outputs_reports_corrupt_nested_10d_as_fail() {
        let id = SEQ.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("synth-out-verify-bad-{}-{id}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let deriv = root.join("dist").join("derivatives");
        fs::create_dir_all(&deriv).unwrap();
        fs::write(deriv.join("corrupt.10d"), b"not-a-valid-10d").unwrap();

        let rep = verify_multi_format_outputs(json!({ "export_dir": root.to_string_lossy() }))
            .expect("verify_outputs should return structured report");
        assert_eq!(rep["overall_technical_status"], "fail");
        assert_eq!(rep["checked_count"], 1);
        assert_eq!(rep["format_checks"][0]["status"], "fail");

        let _ = fs::remove_dir_all(&root);
    }
}
