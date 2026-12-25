// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Interactive HTML5 `<canvas>` 3D Turntable Viewer, Adaptive Multi-LOD Complexity Streamer,
//! Small-LLM Behavioral Macro & Sub-Element Effector Hook Articulator (with Flora Mycelial Neural
//! Network & `.q42` Safe-RoM / Injury-Threshold Reflexes), and `.m64` / `.emf` / `.q42` Container
//! Inspector (`present_3d`).

#[path = "../present_3d_integrity.rs"]
pub mod integrity;
pub use integrity::{inspect, inspect_with_emf, verify_emf, BundleIntegrity};

mod containers;
mod interactive;
#[cfg(test)]
mod tests;

pub use containers::render_m64_or_emf_card_body;
pub use interactive::render_10d_interactive_card_body;

/// Shared JavaScript runtime for all `.10d` 3D Turntable viewers, Adaptive Multi-LOD Complexity
/// Streamers, Fauna & Flora/Mycelium Behavioral Macros, `.q42` Safe-RoM vs. Injury-Threshold
/// Reflexes, and Sub-Element Organ Effector Hooks.
pub const SYNTH_3D_VIEWER_RUNTIME_JS: &str = include_str!("viewer_runtime.js");

fn escape_3d_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Verifies `.10d` and optional `.m64` / `.emf` siblings before emitting any portal host markup.
/// Fails closed if any container fails verification so corrupt `.emf` bytes are never embedded.
#[allow(clippy::too_many_arguments)]
pub fn render_3d_host(
    card_index: usize,
    safe_key: &str,
    ten_d: &[u8],
    m64: Option<&[u8]>,
    emf: Option<&[u8]>,
    mesh_url: &str,
    emf_url: &str,
    qac_url: &str,
    mesh_b64: &str,
    emf_b64: &str,
    qac_b64: &str,
    pngs: &[crate::present_portal::PortalPng<'_>],
    hex_dump_fallback: &str,
) -> String {
    if let Err(reason) = integrity::inspect_with_emf(ten_d, m64, emf) {
        return format!(
            "<p class=\"text-xs font-mono text-rose-400\">Container verification refused: {}</p>{}",
            escape_3d_html(&reason),
            render_fallback(safe_key, hex_dump_fallback)
        );
    }
    let host_id = format!("portal-present-{card_index}");
    let portal = crate::present_portal::render_portal_host_with_qac(
        &host_id, mesh_url, emf_url, qac_url, mesh_b64, emf_b64, qac_b64, pngs,
    );
    let degraded = render_10d_interactive_card_body(card_index, safe_key, ten_d, hex_dump_fallback);
    format!("{portal}{degraded}")
}

pub(super) fn render_fallback(safe_key: &str, hex_dump_fallback: &str) -> String {
    format!(
        r#"<div class="p-3 rounded-lg bg-[var(--background)] border border-[var(--border)] space-y-2">
  <div class="flex items-center justify-between text-xs">
    <span class="font-medium text-[var(--foreground)]">Native Spatial Container (`{safe_key}`)</span>
  </div>
  <pre class="overflow-x-auto font-mono text-xs text-[var(--muted-foreground)] leading-relaxed">{hex_dump_fallback}</pre>
</div>"#
    )
}
