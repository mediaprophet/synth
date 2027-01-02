// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use crate::production::Resource;
use sha2::{Digest, Sha256};

use super::{
    base64_encode, classify_macro_domain, classify_modality, escape_html, hex, hex_preview,
    MAX_INLINE_PORTAL_B64_BYTES,
};

fn portal_pngs_for(key: &str, all: &[Resource]) -> Vec<(String, String)> {
    all.iter()
        .filter(|r| {
            (r.kind.eq_ignore_ascii_case("png") || r.key.ends_with(".png"))
                && crate::present_portal::related_png(key, &r.key)
                && r.bytes.len() <= 8 * 1024 * 1024
        })
        .map(|r| (r.key.clone(), format!("data:image/png;base64,{}", base64_encode(&r.bytes))))
        .collect()
}

/// Render a single resource card HTML fragment.
pub fn render_resource_card(index: usize, resource: &Resource) -> String {
    render_resource_card_in_set(index, resource, std::slice::from_ref(resource))
}

/// Render a resource card, attaching sibling PNG contact-sheet bytes when `all` is the output set.
pub fn render_resource_card_in_set(index: usize, resource: &Resource, all: &[Resource]) -> String {
    let sha = hex(&Sha256::digest(&resource.bytes));
    let modality = classify_modality(&resource.kind, &resource.key);
    let safe_key = escape_html(&resource.key);
    let safe_kind = escape_html(&resource.kind);
    let preview_body = match modality {
        "vector" => {
            if let Ok(svg_text) = std::str::from_utf8(&resource.bytes) {
                let data_uri = format!("data:image/svg+xml;base64,{}", base64_encode(&resource.bytes));
                let escaped_svg = escape_html(svg_text);
                format!(
                    r#"<div class="space-y-3"><div class="flex items-center justify-center rounded-lg border border-[var(--border)] p-4 min-h-[180px]" style="background-image:radial-gradient(rgba(140,230,186,0.16) 1px, transparent 1px);background-size:16px 16px;"><img src="{data_uri}" alt="{safe_key}" class="max-h-[260px] w-auto object-contain" /></div><details class="text-xs"><summary class="cursor-pointer text-[var(--muted-foreground)] hover:text-[var(--foreground)] select-none">Inspect SVG markup ({len} bytes)</summary><pre class="mt-2 p-3 rounded-lg bg-[var(--background)] border border-[var(--border)] overflow-x-auto font-mono text-xs leading-relaxed">{escaped_svg}</pre></details></div>"#,
                    len = resource.bytes.len()
                )
            } else {
                format!(r#"<pre class="p-3 rounded-lg bg-[var(--background)] border border-[var(--border)] overflow-x-auto font-mono text-xs">{}</pre>"#, escape_html(&hex_preview(&resource.bytes, 256)))
            }
        }
        "raster" if resource.kind.eq_ignore_ascii_case("png") || resource.key.ends_with(".png") => {
            let data_uri = format!("data:image/png;base64,{}", base64_encode(&resource.bytes));
            format!(
                r#"<div class="flex items-center justify-center rounded-lg border border-[var(--border)] p-4 min-h-[180px]" style="background-image:linear-gradient(45deg, rgba(128,128,128,0.12) 25%, transparent 25%), linear-gradient(-45deg, rgba(128,128,128,0.12) 25%, transparent 25%), linear-gradient(45deg, transparent 75%, rgba(128,128,128,0.12) 75%), linear-gradient(-45deg, transparent 75%, rgba(128,128,128,0.12) 75%);background-size:16px 16px;background-position:0 0, 0 8px, 8px -8px, -8px 0;"><img src="{data_uri}" alt="{safe_key}" class="max-h-[260px] w-auto object-contain rounded" /></div>"#
            )
        }
        "audio" if resource.kind.eq_ignore_ascii_case("wav") || resource.key.ends_with(".wav") => {
            let data_uri = format!("data:audio/wav;base64,{}", base64_encode(&resource.bytes));
            format!(
                r#"<div class="p-4 rounded-lg bg-[var(--background)] border border-[var(--border)] space-y-2"><div class="text-xs text-[var(--muted-foreground)]">PCM / WAV Audio Stream · {len} bytes</div><audio controls src="{data_uri}" class="w-full"></audio></div>"#,
                len = resource.bytes.len()
            )
        }
        "audio" if resource.kind.eq_ignore_ascii_case("qac") || resource.key.ends_with(".qac") => {
            crate::present_qac::render_session_qac_card(index, &safe_key, &resource.bytes)
        }
        "video" if resource.kind.eq_ignore_ascii_case("mp4") || resource.key.ends_with(".mp4") => {
            let data_uri = format!("data:video/mp4;base64,{}", base64_encode(&resource.bytes));
            format!(
                r#"<div class="p-3.5 rounded-lg bg-[var(--background)] border border-emerald-500/40 space-y-2.5"><div class="flex flex-wrap items-center justify-between gap-2 text-xs font-mono"><span class="text-emerald-300 font-semibold">Deterministic Cinema Stream · H.264 / ISO-BMFF (.mp4)</span><span class="text-[var(--muted-foreground)]">{len} bytes · YUV420p Macroblock-Aligned</span></div><div class="flex items-center justify-center rounded-lg border border-[var(--border)] bg-[#070d0c] p-3"><video controls autoplay loop muted playsinline src="{data_uri}" class="max-h-[260px] w-auto rounded border border-emerald-500/30"></video></div></div>"#,
                len = resource.bytes.len()
            )
        }
        "spatial" => {
            let dump = escape_html(&hex_preview(&resource.bytes, 128));
            if resource.kind.eq_ignore_ascii_case("10d") || resource.key.ends_with(".10d") {
                let png_owned = portal_pngs_for(&resource.key, all);
                let pngs: Vec<crate::present_portal::PortalPng<'_>> = png_owned
                    .iter()
                    .map(|(rel, src)| crate::present_portal::PortalPng { rel, src })
                    .collect();
                let mesh_url = resource.key.clone();
                let emf_url = crate::present_portal::sibling_with_ext(&mesh_url, "emf");
                let m64_url = crate::present_portal::sibling_with_ext(&mesh_url, "m64");
                let qac_sibling = crate::present_portal::sibling_with_ext(&mesh_url, "qac");
                let emf_res = all.iter().find(|r| r.key.eq_ignore_ascii_case(&emf_url));
                let m64_bytes = all
                    .iter()
                    .find(|r| r.key.eq_ignore_ascii_case(&m64_url))
                    .map(|r| r.bytes.as_slice());
                let qac_res = all.iter().find(|r| r.key.eq_ignore_ascii_case(&qac_sibling));
                let mesh_b64 = if resource.bytes.len() <= MAX_INLINE_PORTAL_B64_BYTES {
                    base64_encode(&resource.bytes)
                } else {
                    String::new()
                };
                let emf_bytes = emf_res.map(|r| r.bytes.as_slice());
                let emf_b64 = emf_res
                    .filter(|r| r.bytes.len() <= MAX_INLINE_PORTAL_B64_BYTES)
                    .map(|r| base64_encode(&r.bytes))
                    .unwrap_or_default();
                let qac_url = if qac_res.is_some() {
                    qac_sibling.as_str()
                } else {
                    ""
                };
                let qac_b64 = qac_res
                    .filter(|r| r.bytes.len() <= MAX_INLINE_PORTAL_B64_BYTES)
                    .map(|r| base64_encode(&r.bytes))
                    .unwrap_or_default();
                crate::present_3d::render_3d_host(
                    index,
                    &safe_key,
                    &resource.bytes,
                    m64_bytes,
                    emf_bytes,
                    &mesh_url,
                    &emf_url,
                    qac_url,
                    &mesh_b64,
                    &emf_b64,
                    &qac_b64,
                    &pngs,
                    &dump,
                )
            } else if ["m64", "e64", "p64", "emf", "q42"]
                .iter()
                .any(|ext| resource.kind.eq_ignore_ascii_case(ext) || resource.key.ends_with(&format!(".{ext}")))
            {
                crate::present_3d::render_m64_or_emf_card_body(&safe_key, &safe_kind, &resource.bytes, &dump)
            } else {
                format!(
                    r#"<div class="p-3 rounded-lg bg-[var(--background)] border border-[var(--border)] space-y-2"><div class="flex items-center justify-between text-xs"><span class="font-medium text-[var(--foreground)]">Native Spatial / Manifold Container (`.{safe_kind}`)</span><span class="text-[var(--muted-foreground)]">Use `synth preview --asset {safe_key} --out DIR` for native multi-angle render</span></div><pre class="overflow-x-auto font-mono text-xs text-[var(--muted-foreground)] leading-relaxed">{dump}</pre></div>"#
                )
            }
        }
        _ => {
            if let Ok(text) = std::str::from_utf8(&resource.bytes) {
                let snippet: String = text.chars().take(4096).collect();
                format!(r#"<pre class="p-3 rounded-lg bg-[var(--background)] border border-[var(--border)] overflow-x-auto font-mono text-xs leading-relaxed">{}</pre>"#, escape_html(&snippet))
            } else {
                format!(r#"<pre class="p-3 rounded-lg bg-[var(--background)] border border-[var(--border)] overflow-x-auto font-mono text-xs leading-relaxed">{}</pre>"#, escape_html(&hex_preview(&resource.bytes, 256)))
            }
        }
    };

    let (domain_id, domain_label, domain_badge_cls) = classify_macro_domain(&resource.key);
    let (stage_id, stage_label, stage_badge_cls, stage_note) =
        crate::present_style::classify_lifecycle_stage(&resource.key);

    format!(
        r#"<article data-modality="{modality}" data-domain="{domain_id}" data-stage="{stage_id}" class="resource-card bg-[var(--card)] text-[var(--foreground)] border border-[var(--border)] rounded-xl p-4 shadow-sm space-y-3"><div class="space-y-2 border-b border-[var(--border)] pb-3"><div class="flex flex-wrap items-center justify-between gap-2"><div class="flex flex-wrap items-center gap-2"><span class="px-2 py-0.5 rounded text-xs font-mono border border-[var(--border)] bg-[var(--background)]">#{index}</span><h3 class="font-semibold text-sm font-mono">{safe_key}</h3></div><div class="flex items-center gap-2 text-xs text-[var(--muted-foreground)] font-mono"><span class="px-2 py-0.5 rounded bg-[var(--background)] border border-[var(--border)] uppercase">{safe_kind}</span><span>{bytes} B</span><span title="SHA-256: {sha}">sha256:{short_sha}…</span></div></div><div class="flex flex-wrap items-center justify-between gap-2"><div class="flex flex-wrap items-center gap-1.5"><span class="px-2 py-0.5 rounded text-[11px] font-mono border {domain_badge_cls}">{domain_label}</span><span class="px-2 py-0.5 rounded text-[11px] font-mono {stage_badge_cls}">{stage_label}</span></div><span class="text-[11px] text-[var(--muted-foreground)]">{stage_note}</span></div></div>{preview_body}</article>"#,
        bytes = resource.bytes.len(),
        short_sha = &sha[..12],
    )
}
