// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! QualiaPortal WASM embed for synth origin (`/qualia/js/qualia-shell.js`).
//!
//! Official `.10d` painter is QualiaPortal (`load_10d` + sibling `load_emf`).
//! PNG contact sheets are the always-works review. 2D canvas is degraded-only.
//! `file://` cannot load WASM; do not claim GPU when the adapter is absent.

use std::fmt::Write as _;

mod boot_js;
#[cfg(test)]
mod tests;

pub use boot_js::PORTAL_BOOT_JS;

fn escape_html(text: &str) -> String {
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

pub const QUALIA_SHELL_SRC: &str = "/qualia/js/qualia-shell.js";

pub fn sibling_with_ext(path: &str, ext: &str) -> String {
    let suffix = if ext.starts_with('.') {
        ext.to_string()
    } else {
        format!(".{ext}")
    };
    let lower = path.to_ascii_lowercase();
    if let Some(stem) = lower
        .rsplit_once('.')
        .filter(|(_, e)| *e == "10d" || *e == "emf" || *e == "png" || *e == "qac")
        .map(|(s, _)| path[..s.len()].to_string())
    {
        format!("{stem}{suffix}")
    } else {
        format!("{path}{suffix}")
    }
}

pub fn dir_of(rel: &str) -> &str {
    rel.rsplit_once('/').map(|(d, _)| d).unwrap_or("")
}

fn stem_boundary_rest(rest: &str) -> bool {
    rest.starts_with('/') || rest.starts_with('_') || rest.starts_with('.') || rest.starts_with('-')
}

pub fn related_png(ten_d_rel: &str, png_rel: &str) -> bool {
    let png = png_rel.to_ascii_lowercase();
    if !png.ends_with(".png") {
        return false;
    }
    let stem = ten_d_rel
        .rsplit_once('.')
        .map(|(s, _)| s)
        .unwrap_or(ten_d_rel);
    if png_rel == stem {
        return true;
    }
    if let Some(rest) = png_rel.strip_prefix(stem) {
        if stem_boundary_rest(rest) {
            return true;
        }
    }
    let dir = dir_of(ten_d_rel);
    if dir.is_empty() {
        let name = png_rel
            .rsplit_once('/')
            .map(|(_, n)| n)
            .unwrap_or(png_rel);
        if name == stem {
            return true;
        }
        return name
            .strip_prefix(stem)
            .is_some_and(stem_boundary_rest);
    }
    let dir_prefix = format!("{dir}/");
    if !png_rel.starts_with(&dir_prefix) {
        return false;
    }
    let ten_base = stem.rsplit_once('/').map(|(_, n)| n).unwrap_or(stem);
    let png_base = png_rel.rsplit_once('/').map(|(_, n)| n).unwrap_or(png_rel);
    if png_base == ten_base
        || png_base
            .strip_prefix(ten_base)
            .is_some_and(stem_boundary_rest)
    {
        return true;
    }
    let base_l = png_base.to_ascii_lowercase();
    base_l.starts_with("front-view")
        || base_l.starts_with("side-view")
        || base_l.starts_with("three-quarter")
        || base_l == "turnaround.png"
        || base_l.starts_with("turnaround.")
        || base_l.starts_with("preview")
}

pub struct PortalPng<'a> {
    pub rel: &'a str,
    pub src: &'a str,
}

pub fn render_contact_sheet(pngs: &[PortalPng<'_>]) -> String {
    if pngs.is_empty() {
        return String::new();
    }
    let mut imgs = String::new();
    for png in pngs {
        let _ = write!(
            imgs,
            r#"<figure class="synth-contact-item"><img src="{src}" alt="{alt}" /><figcaption>{alt}</figcaption></figure>"#,
            src = escape_html(png.src),
            alt = escape_html(png.rel),
        );
    }
    format!(
        r#"<div class="synth-contact-sheet" data-synth-contact-sheet="png">
  <div class="text-[11px] font-mono text-[var(--muted-foreground)]">PNG contact sheet (always-works review · not the QualiaPortal painter)</div>
  <div class="synth-contact-row">{imgs}</div>
</div>"#
    )
}

/// Portal canvas plus PNG contact sheet. Inline `mesh_b64` / `emf_b64` skip fetch; URLs are the http(s) fallback.
pub fn render_portal_host(
    host_id: &str,
    mesh_url: &str,
    emf_url: &str,
    mesh_b64: &str,
    emf_b64: &str,
    pngs: &[PortalPng<'_>],
) -> String {
    render_portal_host_with_qac(host_id, mesh_url, emf_url, "", mesh_b64, emf_b64, "", pngs)
}

/// Portal canvas plus PNG contact sheet with optional sibling `.qac` acoustic/telemetric container pairing.
#[allow(clippy::too_many_arguments)]
pub fn render_portal_host_with_qac(
    host_id: &str,
    mesh_url: &str,
    emf_url: &str,
    qac_url: &str,
    mesh_b64: &str,
    emf_b64: &str,
    qac_b64: &str,
    pngs: &[PortalPng<'_>],
) -> String {
    let sheet = render_contact_sheet(pngs);
    let id = escape_html(host_id);
    let mesh = escape_html(mesh_url);
    let emf = escape_html(emf_url);
    let qac = escape_html(qac_url);
    let mesh_b64 = escape_html(mesh_b64);
    let emf_b64 = escape_html(emf_b64);
    let qac_b64 = escape_html(qac_b64);
    format!(
        r#"<div class="synth-portal-host space-y-2" id="{id}" data-synth-portal="1" data-mesh-url="{mesh}" data-emf-url="{emf}" data-qac-url="{qac}" data-mesh-b64="{mesh_b64}" data-emf-b64="{emf_b64}" data-qac-b64="{qac_b64}">
  <div class="flex flex-wrap items-center justify-between gap-2 text-xs font-mono">
    <span class="text-emerald-300 font-semibold">QualiaPortal WASM</span>
    <span class="text-[var(--muted-foreground)]">load_10d · sibling load_emf · sibling load_qac · {shell}</span>
  </div>
  <div class="synth-portal-status text-[11px] font-mono text-[var(--muted-foreground)]">QualiaPortal: waiting for http origin + WASM</div>
  <canvas class="synth-portal-canvas" width="680" height="360"></canvas>
  <p class="text-[11px] font-mono text-[var(--muted-foreground)]">file:// will not load WASM. PNG contact sheet is the review when GPU or WASM is absent. 2D canvas below is degraded-only.</p>
  {sheet}
</div>"#,
        shell = QUALIA_SHELL_SRC,
    )
}

pub fn webgpu_snapshot_html() -> String {
    r#"<pre id="webgpu-snapshot" class="mt-2 p-2.5 rounded-lg bg-[var(--background)] border border-[var(--border)] text-[11px] font-mono text-[var(--muted-foreground)] overflow-x-auto">WebGPU adapter: probing… (will not claim GPU if navigator.gpu / requestAdapter is absent)</pre>"#.to_string()
}
