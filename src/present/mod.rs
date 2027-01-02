// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Deterministic, self-contained HTML presentation for Antigravity IDE,
//! Antigravity 2.0 Auxiliary Pane / `<agent-embed>`, and Browser Preview.

use crate::production::ProductionSession;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fmt::Write as _, fs::OpenOptions, io::Write, path::Path};

mod cards;
mod session_html;
#[cfg(test)]
mod tests;

pub use cards::{render_resource_card, render_resource_card_in_set};
pub use session_html::{
    render_10d_preview_html, render_10d_preview_html_with_options, render_session_html,
};

pub const PRESENTATION_SCHEMA: &str = "synth.presentation-html/v1";
/// Above 4 MiB, leave `.10d` / `.emf` / `.qac` as sibling URLs so Present HTML stays compact
/// and `QualiaPortal` streams them over HTTP instead of bloating `.html` with huge base64 blobs.
pub(super) const MAX_INLINE_PORTAL_B64_BYTES: usize = 4 * 1024 * 1024;

pub(super) fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(DIGITS[(b >> 4) as usize] as char);
        out.push(DIGITS[(b & 15) as usize] as char);
    }
    out
}

pub(crate) fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((triple >> 6) & 0x3f) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(triple & 0x3f) as usize] as char } else { '=' });
    }
    out
}

pub(crate) fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

pub(super) fn classify_modality(kind: &str, key: &str) -> &'static str {
    let ext = key.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match (kind.to_ascii_lowercase().as_str(), ext.as_str()) {
        ("svg", _) | (_, "svg") => "vector",
        ("png" | "ppm" | "jpg" | "jpeg" | "webp", _) | (_, "png" | "ppm") => "raster",
        ("10d" | "m64" | "e64" | "emf" | "q42" | "p64" | "dxf", _)
        | (_, "10d" | "m64" | "e64" | "emf" | "q42" | "p64" | "dxf") => "spatial",
        ("wav" | "aac" | "qac", _) | (_, "wav" | "aac" | "qac") => "audio",
        ("mp4", _) | (_, "mp4") => "video",
        _ => "data",
    }
}

pub fn classify_macro_domain(key: &str) -> (&'static str, &'static str, &'static str) {
    let lower = key.to_ascii_lowercase();
    if ["world_of_god/", "wallaby/", "fauna/", "flora/", "biosphere/", "cosmos/"].iter().any(|p| lower.starts_with(p)) {
        ("world-of-god", "World of God · Flora, Fauna, Biosphere & Space", "border-emerald-500/50 bg-emerald-950/60 text-emerald-300")
    } else if ["world_of_man/", "vehicle/", "street/", "house/", "bim/"].iter().any(|p| lower.starts_with(p)) {
        ("world-of-man", "World of Man · Cars, Streets, Houses & BIM/CAD", "border-amber-500/50 bg-amber-950/60 text-amber-300")
    } else if ["world_of_mind/software/", "tray/", "studio/", "audio/", "environment/"].iter().any(|p| lower.starts_with(p)) {
        ("world-of-mind-software", "World of Mind ↳ Software & Systems (schema:SoftwareApplication)", "border-sky-500/50 bg-sky-950/60 text-sky-300")
    } else {
        ("world-of-mind-creative", "World of Mind ↳ Creative Works (schema:CreativeWork)", "border-purple-500/50 bg-purple-950/60 text-purple-300")
    }
}

pub(super) fn hex_preview(bytes: &[u8], limit: usize) -> String {
    let mut out = String::new();
    for (row_idx, chunk) in bytes.iter().take(limit).collect::<Vec<_>>().chunks(16).enumerate() {
        let _ = write!(&mut out, "{:04x}: ", row_idx * 16);
        for b in chunk { let _ = write!(&mut out, "{b:02x} "); }
        out.push('\n');
    }
    if bytes.len() > limit {
        let _ = writeln!(&mut out, "... ({} additional bytes)", bytes.len() - limit);
    }
    out
}

/// Write a create-only `.html` presentation file within budget.
pub fn write_presentation_file(path: &Path, html: &str, max_bytes: usize) -> Result<(), String> {
    if path.extension().and_then(|e| e.to_str()) != Some("html") {
        return Err("Presentation output must use .html".into());
    }
    if html.len() > max_bytes {
        return Err("Presentation HTML exceeds package byte budget".into());
    }
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    if !parent.is_dir() || path.file_name().is_none() {
        return Err("Presentation output parent must exist".into());
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("create-only presentation {}: {e}", path.display()))?;
    file.write_all(html.as_bytes()).map_err(|e| e.to_string())?;
    file.sync_all().map_err(|e| e.to_string())
}

/// Windows `canonicalize` prefixes `\\?\` / `\\.\`; those must not become `file:///?/C:`.
pub(super) fn file_url_from_fs_path(path: &str) -> String {
    let normalized = path.replace('\\', "/");
    let without_verbatim = normalized
        .strip_prefix("//?/")
        .or_else(|| normalized.strip_prefix("//./"))
        .unwrap_or(&normalized);
    format!("file:///{}", without_verbatim.trim_start_matches('/'))
}

/// Build a structured JSON summary for MCP agents presenting the current candidate.
pub fn session_presentation_summary(
    session: &ProductionSession,
    saved_html_path: Option<&str>,
) -> Result<Value, String> {
    let candidate = session.candidate().ok_or("No candidate available")?;
    let (producer, version) = session.profile();
    let resources: Vec<Value> = candidate
        .outputs()
        .iter()
        .map(|r| {
            let is_qac = r.kind.eq_ignore_ascii_case("qac") || r.key.ends_with(".qac");
            let mut item = json!({
                "key": r.key,
                "kind": r.kind,
                "modality": classify_modality(&r.kind, &r.key),
                "bytes": r.bytes.len(),
                "sha256": hex(&Sha256::digest(&r.bytes)),
            });
            if is_qac {
                item["qac_inspection"] = crate::present_qac::qac_summary_json(&r.bytes);
            }
            item
        })
        .collect();
    Ok(json!({
        "schema": PRESENTATION_SCHEMA,
        "producer": producer,
        "producer_version": version,
        "revision": candidate.revision(),
        "package_sha256": candidate.sha256(),
        "document_digest": hex(&session.document_digest()?),
        "presentation_html": saved_html_path,
        "antigravity_embed_hint": saved_html_path.map(|p| format!("<agent-embed src=\"{}\"></agent-embed>", file_url_from_fs_path(p))),
        "resources": resources,
    }))
}
