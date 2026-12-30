// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Repository and bundle hygiene scanner respecting `.gitignore` and enforcing
//! zero `raw.githubusercontent.com` / R2 leaks, retired packer guards, legacy
//! namespaces, prohibited terminology, Windows path leaks, and zero-SHA guards.

use std::path::Path;

use ignore::WalkBuilder;
use serde::{Deserialize, Serialize};

const RETIRED_PACKERS: &[&str] = &[
    "ewm_pack.py",
    "pack_civics_hmc.py",
    "ewm_operator_skl1.py",
    "apply_cotter_synth_v2_assets.py",
];

const LEGACY_NAMESPACES: &[&str] = &[
    "qualiadb.org/",
    "ecopunk.org/",
    "webcivics.github.io/",
];

const HYGIENE_EXTS: &[&str] = &[
    "rs", "js", "mjs", "cjs", "ts", "toml", "html", "htm", "wgsl", "py", "sh", "ps1", "md",
    "yaml", "yml", "ttl", "n3", "shex", "vibe", "json", "jsonc",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HygieneFinding {
    pub file: String,
    pub rule: String,
}

fn contains_zero_sha256(txt: &str) -> bool {
    let zeros = "0".repeat(64);
    if !txt.contains(&zeros) {
        return false;
    }
    // Flag only when paired with a hash/digest key to avoid false hits on binary padding comments.
    let lower = txt.to_ascii_lowercase();
    lower.contains("sha256") || lower.contains("digest") || lower.contains("checksum")
}

fn scan_single_file(path: &Path, findings: &mut Vec<HygieneFinding>) {
    let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let label = path.display().to_string();
    if RETIRED_PACKERS.contains(&fname) {
        findings.push(HygieneFinding {
            file: label.clone(),
            rule: format!("retired_python_packer:{fname}"),
        });
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !HYGIENE_EXTS.contains(&ext.as_str()) {
        return;
    }
    let Ok(meta) = std::fs::metadata(path) else {
        return;
    };
    if meta.len() > 8 * 1024 * 1024 {
        return;
    }
    let Ok(txt) = std::fs::read_to_string(path) else {
        return;
    };
    if txt.contains("raw.githubusercontent.com") {
        findings.push(HygieneFinding {
            file: label.clone(),
            rule: "raw_githubusercontent_leak".into(),
        });
    }
    if txt.contains("WEBIZEN_ASSETS_R2") || txt.contains("r2_buckets") {
        findings.push(HygieneFinding {
            file: label.clone(),
            rule: "forbidden_r2_binding".into(),
        });
    }
    let lower = txt.to_ascii_lowercase();
    for legacy in LEGACY_NAMESPACES {
        if lower.contains(legacy) {
            findings.push(HygieneFinding {
                file: label.clone(),
                rule: format!("legacy_namespace:{legacy}"),
            });
        }
    }
    let prohibited = format!("{}{}", "sov", "ereign");
    if lower.contains(&prohibited) {
        findings.push(HygieneFinding {
            file: label.clone(),
            rule: "prohibited_autonomy_vocabulary".into(),
        });
    }
    if txt.contains("C:\\Users\\") || txt.contains("C:/Users/") || txt.contains("C:\\github\\") {
        findings.push(HygieneFinding {
            file: label.clone(),
            rule: "windows_absolute_path_leak".into(),
        });
    }
    if contains_zero_sha256(&txt) {
        findings.push(HygieneFinding {
            file: label,
            rule: "all_zero_sha256_placeholder".into(),
        });
    }
}

/// Scan a file or directory respecting `.gitignore` for ecosystem hygiene violations.
pub fn scan_hygiene(root: &Path) -> Vec<HygieneFinding> {
    let mut findings = Vec::new();
    if root.is_file() {
        scan_single_file(root, &mut findings);
        return findings;
    }
    let walker = WalkBuilder::new(root)
        .hidden(false)
        .git_ignore(true)
        .git_global(false)
        .filter_entry(|ent| {
            let name = ent.file_name().to_string_lossy();
            !(name == ".git"
                || name == "node_modules"
                || name == "target"
                || name.starts_with("target-"))
        })
        .build();
    for entry in walker.flatten() {
        let p = entry.path();
        if p.is_file() {
            scan_single_file(p, &mut findings);
        }
    }
    findings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hygiene_scanner_catches_leaks_and_zero_sha() {
        let dir = std::env::temp_dir().join(format!("synth-audit-hyg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("manifest.yaml"),
            format!(
                "url: https://raw.githubusercontent.com/a/b\nns: https://ecopunk.org/x\nsha256: {}\n",
                "0".repeat(64)
            ),
        )
        .unwrap();
        let f = scan_hygiene(&dir);
        let rules: Vec<&str> = f.iter().map(|x| x.rule.as_str()).collect();
        assert!(rules.contains(&"raw_githubusercontent_leak"));
        assert!(rules.contains(&"legacy_namespace:ecopunk.org/"));
        assert!(rules.contains(&"all_zero_sha256_placeholder"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
