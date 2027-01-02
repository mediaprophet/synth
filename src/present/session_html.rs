// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use crate::production::ProductionSession;
use serde_json::Value;
use std::fmt::Write as _;

use super::{base64_encode, escape_html, hex, render_resource_card_in_set, PRESENTATION_SCHEMA};

/// Render a self-contained HTML presentation for an admitted `ProductionSession`.
pub fn render_session_html(session: &ProductionSession) -> Result<String, String> {
    let candidate = session.candidate().ok_or("No candidate available to present")?;
    let doc_digest = hex(&session.document_digest()?);
    let pkg_sha = candidate.sha256();
    let (producer_id, producer_ver) = session.profile();
    let outputs = candidate.outputs();
    let total_bytes: usize = outputs.iter().map(|r| r.bytes.len()).sum();

    let mut cards = String::new();
    for (idx, resource) in outputs.iter().enumerate() {
        cards.push_str(&render_resource_card_in_set(idx + 1, resource, outputs));
        cards.push('\n');
    }

    let mut source_cells = String::new();
    for (idx, src) in session.sources().iter().enumerate() {
        let _ = write!(
            &mut source_cells,
            r#"<div class="border border-[var(--border)] rounded-lg p-3 bg-[var(--background)] space-y-2"><div class="flex items-center justify-between text-xs text-[var(--muted-foreground)] font-mono"><span>Source Cell #{idx}</span><span>{len} bytes</span></div><pre class="overflow-x-auto font-mono text-xs leading-relaxed text-[var(--foreground)]">{escaped}</pre></div>"#,
            len = src.len(),
            escaped = escape_html(src)
        );
    }

    let snap = crate::present_capabilities::FullCapabilitiesSnapshot::collect();
    let capabilities_html = crate::present_capabilities::render_capabilities_panels_html(&snap);
    let morph_count = snap.morphisms["morphisms"].as_array().map_or(0, Vec::len);
    let mcp_count = snap.mcp_tools.len();
    let sdk_count = snap.vibe_sdk["providers"].as_array().map_or(0, Vec::len);
    let pin_count = snap.living_world["pins"].as_array().map_or(0, Vec::len);
    let model_count = snap.discovered_models.len();
    let default_vibe = escape_html(
        session.sources().last().map(String::as_str).unwrap_or(crate::tray_env::TRAY_ENVIRONMENT_SOURCE),
    );

    Ok(format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head><meta charset="utf-8" /><meta name="viewport" content="width=device-width, initial-scale=1" /><title>Synth Studio &amp; Capabilities Workbench · {producer_id}@{producer_ver} · rev {rev}</title><style>{studio_css}</style></head>
<body>
  <main class="max-w-7xl mx-auto space-y-5">
    <header class="bg-[var(--card)] border border-[var(--border)] rounded-xl p-5 shadow-sm space-y-4">
      <div class="flex flex-wrap items-center justify-between gap-3"><div><div class="text-xs font-mono uppercase tracking-wider text-emerald-400">{schema} · Human-Rights Asset, Ontology &amp; MCP Studio</div><h1 class="text-xl font-semibold mt-0.5">Synth Studio &amp; Substantive Capabilities Workbench — <span class="font-mono text-emerald-300">{producer_id}@{producer_ver}</span></h1></div><div class="flex flex-wrap items-center gap-2 text-xs font-mono"><a class="px-2.5 py-1 rounded-md bg-amber-950/50 border border-amber-500/40 text-amber-200" href="/project">Project workbench</a><span class="px-2.5 py-1 rounded-md bg-emerald-950/60 border border-emerald-500/50 text-emerald-300">{mode_label}</span><span class="px-2.5 py-1 rounded-md bg-[var(--background)] border border-[var(--border)]">Revision {rev}</span><span class="px-2.5 py-1 rounded-md bg-[var(--background)] border border-[var(--border)]">{count} Resources ({total_bytes} B)</span></div></div>
      <div class="text-[11px] font-mono text-[var(--muted-foreground)]">QualiaPortal WASM: <span class="text-emerald-300">/qualia/js/qualia-shell.js</span> on the synth http origin (COOP/COEP). file:// keeps the PNG contact sheet. 2D canvas is degraded-only.</div>
      {webgpu_snapshot}
      <div class="grid grid-cols-2 md:grid-cols-6 gap-2 pt-2 border-t border-[var(--border)] text-xs font-mono">
        <div class="bg-[var(--background)] border border-[var(--border)] rounded-lg p-2.5"><div class="text-[var(--muted-foreground)] text-[10px] uppercase">Produced Assets</div><div class="text-sm font-bold text-emerald-300">{count} files · rev {rev}</div></div>
        <div class="bg-[var(--background)] border border-[var(--border)] rounded-lg p-2.5"><div class="text-[var(--muted-foreground)] text-[10px] uppercase">Categorical Ontology</div><div class="text-sm font-bold text-sky-300">12 cats · {morph_count} morphisms</div></div>
        <div class="bg-[var(--background)] border border-[var(--border)] rounded-lg p-2.5"><div class="text-[var(--muted-foreground)] text-[10px] uppercase">Unified MCP Suite</div><div class="text-sm font-bold text-amber-300">{mcp_count} tools (0.0.41)</div></div>
        <div class="bg-[var(--background)] border border-[var(--border)] rounded-lg p-2.5"><div class="text-[var(--muted-foreground)] text-[10px] uppercase">Etalon-Vibe SDK</div><div class="text-sm font-bold text-emerald-300">{sdk_count} providers · Parity OK</div></div>
        <div class="bg-[var(--background)] border border-[var(--border)] rounded-lg p-2.5"><div class="text-[var(--muted-foreground)] text-[10px] uppercase">Living-World &amp; Cosmic</div><div class="text-sm font-bold text-sky-300">{pin_count} pins · OCS v2.2.0</div></div>
        <div class="bg-[var(--background)] border border-[var(--border)] rounded-lg p-2.5"><div class="text-[var(--muted-foreground)] text-[10px] uppercase">Local LLM Vault</div><div class="text-sm font-bold text-amber-300">{model_count} models (C:\LLM_files)</div></div>
      </div>
      <div class="flex flex-wrap items-center gap-2 pt-2 border-t border-[var(--border)]" role="tablist" aria-label="Studio Navigation">
        <button onclick="switchStudioTab('tab-assets', this)" class="studio-nav-btn px-3.5 py-1.5 rounded-lg text-xs font-mono font-semibold border border-emerald-500/70 bg-emerald-950/50 text-emerald-200 filter-pill-active">1. Asset Workbench ({count})</button>
        <button onclick="switchStudioTab('tab-ontology', this)" class="studio-nav-btn px-3.5 py-1.5 rounded-lg text-xs font-mono border border-[var(--border)] bg-[var(--background)]">2. Categorical Ontology (12 · {morph_count})</button>
        <button onclick="switchStudioTab('tab-mcp', this)" class="studio-nav-btn px-3.5 py-1.5 rounded-lg text-xs font-mono border border-[var(--border)] bg-[var(--background)]">3. QualiaDB + Synth MCP ({mcp_count})</button>
        <button onclick="switchStudioTab('tab-sdk-living', this)" class="studio-nav-btn px-3.5 py-1.5 rounded-lg text-xs font-mono border border-[var(--border)] bg-[var(--background)]">4. Vibe SDK ({sdk_count}) &amp; Living-World ({pin_count})</button>
        <button onclick="switchStudioTab('tab-llm-vault', this)" class="studio-nav-btn px-3.5 py-1.5 rounded-lg text-xs font-mono border border-[var(--border)] bg-[var(--background)]">5. Local LLM Vault ({model_count})</button>
      </div>
    </header>
    <section id="tab-assets" class="studio-tab space-y-5">
      <div class="bg-[var(--card)] border border-[var(--border)] rounded-xl p-4 shadow-sm space-y-3">
        <div class="lifecycle-pipeline-banner space-y-2">
          <div class="flex flex-wrap items-center justify-between gap-2 text-xs font-mono"><span class="font-semibold text-emerald-300">Creative-to-Realized Ontological Pipeline (World of Mind → Parametric CAD / BIM → Realized World of Man &amp; World of God)</span><span id="visible-asset-counter" class="text-[var(--muted-foreground)]">Showing {count} of {count} resources</span></div>
          <div class="flex flex-wrap items-center gap-2 text-xs"><div class="lifecycle-step"><span class="px-2 py-0.5 rounded font-mono text-[11px] badge-stage-concept">Stage 1</span><div><div class="font-semibold">Concept &amp; Creative Works (World of Mind)</div><div class="text-[11px] text-[var(--muted-foreground)]">schema:CreativeWork · Concept 3D models, music, fiction &amp; prototypes conceived before physical realization</div></div></div><span class="lifecycle-arrow">→</span><div class="lifecycle-step"><span class="px-2 py-0.5 rounded font-mono text-[11px] badge-stage-spec">Stage 2</span><div><div class="font-semibold">Parametric CAD, IFC4 BIM &amp; Anatomical Scaffolds</div><div class="text-[11px] text-[var(--muted-foreground)]">Mind → Reality Bridge · Orthogonal blueprints, STEP/IFC4 BIM, and portable .json/.vibe species scaffolds</div></div></div><span class="lifecycle-arrow">→</span><div class="lifecycle-step"><span class="px-2 py-0.5 rounded font-mono text-[11px] badge-stage-realized">Stage 3</span><div><div class="font-semibold">Realized Twins &amp; Production Artifacts</div><div class="text-[11px] text-[var(--muted-foreground)]">World of Man (Vehicles, Streets, Houses) · World of God (Flora, Fauna, Biosphere, Cosmos) · Active Runtime</div></div></div></div>
        </div>
        <div class="flex flex-wrap items-center justify-between gap-2 pt-2 border-t border-[var(--border)]"><div class="text-xs font-mono text-[var(--muted-foreground)]">1. Filter by Macro-Domain:</div><div class="flex flex-wrap items-center gap-1.5" role="tablist" aria-label="Macro-Domain Filter"><button onclick="filterDomain('all', this)" class="domain-btn px-2.5 py-1 rounded text-xs font-mono border border-emerald-500/70 bg-emerald-950/50 text-emerald-200 filter-pill-active" data-domain="all">All Domains ({count})</button><button onclick="filterDomain('world-of-god', this)" class="domain-btn px-2.5 py-1 rounded text-xs font-mono border border-emerald-500/40 bg-emerald-950/30 text-emerald-300" data-domain="world-of-god">World of God (Flora · Fauna · Biosphere · Space)</button><button onclick="filterDomain('world-of-man', this)" class="domain-btn px-2.5 py-1 rounded text-xs font-mono border border-amber-500/40 bg-amber-950/30 text-amber-300" data-domain="world-of-man">World of Man (Cars · Streets · Houses · BIM)</button><button onclick="filterDomain('world-of-mind', this)" class="domain-btn px-2.5 py-1 rounded text-xs font-mono border border-purple-500/40 bg-purple-950/30 text-purple-300" data-domain="world-of-mind">World of Mind (All)</button><button onclick="filterDomain('world-of-mind-creative', this)" class="domain-btn px-2.5 py-1 rounded text-xs font-mono border border-fuchsia-500/40 bg-fuchsia-950/30 text-fuchsia-300" data-domain="world-of-mind-creative">↳ Creative Works (schema:CreativeWork)</button><button onclick="filterDomain('world-of-mind-software', this)" class="domain-btn px-2.5 py-1 rounded text-xs font-mono border border-sky-500/40 bg-sky-950/30 text-sky-300" data-domain="world-of-mind-software">↳ Software &amp; Systems (schema:SoftwareApplication)</button></div></div>
        <div class="flex flex-wrap items-center justify-between gap-2 pt-2 border-t border-[var(--border)]"><div class="text-xs font-mono text-[var(--muted-foreground)]">2. Filter by Realization Lifecycle (Mind → Reality):</div><div class="flex flex-wrap items-center gap-1.5" role="tablist" aria-label="Lifecycle Stage Filter"><button onclick="filterStage('all', this)" class="stage-btn px-2.5 py-1 rounded text-xs font-mono border border-[var(--border)] bg-[var(--background)] filter-pill-active" data-stage="all">All Lifecycle Stages ({count})</button><button onclick="filterStage('concept-creative', this)" class="stage-btn px-2.5 py-1 rounded text-xs font-mono badge-stage-concept" data-stage="concept-creative">Stage 1 · Concept &amp; Creative Models (Mind)</button><button onclick="filterStage('cad-spec', this)" class="stage-btn px-2.5 py-1 rounded text-xs font-mono badge-stage-spec" data-stage="cad-spec">Stage 2 · CAD / BIM / Anatomical Specs (Mind → Reality Bridge)</button><button onclick="filterStage('realized-twin', this)" class="stage-btn px-2.5 py-1 rounded text-xs font-mono badge-stage-realized" data-stage="realized-twin">Stage 3 · Realized Twins &amp; Production (Man · God · Runtime)</button></div></div>
        <div class="flex flex-wrap items-center justify-between gap-2 pt-2 border-t border-[var(--border)]"><div class="text-xs font-mono text-[var(--muted-foreground)]">3. Filter by Modality:</div><div class="flex flex-wrap items-center gap-1.5" role="tablist" aria-label="Modality Filter"><button onclick="filterCards('all', this)" class="filter-btn px-2.5 py-1 rounded text-xs font-mono border border-[var(--border)] bg-[var(--background)] filter-pill-active" data-filter="all">All Modalities ({count})</button><button onclick="filterCards('spatial', this)" class="filter-btn px-2.5 py-1 rounded text-xs font-mono border border-[var(--border)] bg-[var(--background)]" data-filter="spatial">Spatial (.10d · .m64 · .e64 · .emf · .p64 · .q42)</button><button onclick="filterCards('video', this)" class="filter-btn px-2.5 py-1 rounded text-xs font-mono border border-[var(--border)] bg-[var(--background)]" data-filter="video">Cinema Video (.mp4)</button><button onclick="filterCards('raster', this)" class="filter-btn px-2.5 py-1 rounded text-xs font-mono border border-[var(--border)] bg-[var(--background)]" data-filter="raster">Raster / PNG</button><button onclick="filterCards('vector', this)" class="filter-btn px-2.5 py-1 rounded text-xs font-mono border border-[var(--border)] bg-[var(--background)]" data-filter="vector">Vector / SVG</button><button onclick="filterCards('audio', this)" class="filter-btn px-2.5 py-1 rounded text-xs font-mono border border-[var(--border)] bg-[var(--background)]" data-filter="audio">Audio / WAV / .qac</button><button onclick="filterCards('data', this)" class="filter-btn px-2.5 py-1 rounded text-xs font-mono border border-[var(--border)] bg-[var(--background)]" data-filter="data">Data / BIM / MaterialX / LUT</button></div></div>
        <div class="flex flex-wrap items-center justify-between gap-2 pt-2 border-t border-[var(--border)] text-xs font-mono text-[var(--muted-foreground)]"><div>HMC SHA-256: <span id="hmc-sha-display" class="text-[var(--foreground)]">{pkg_sha}</span> · Document: <span id="doc-sha-display" class="text-[var(--foreground)]">{doc_digest}</span></div></div>
        <details class="pt-2 border-t border-[var(--border)]"><summary class="cursor-pointer text-xs font-mono text-emerald-300 font-semibold">Live VibeScript Authoring &amp; Job Runner (executes via local Synth Studio Server)</summary><div class="mt-3 space-y-2"><textarea id="live-vibe-source" rows="8" class="w-full p-3 rounded-lg bg-[var(--background)] border border-[var(--border)] font-mono text-xs text-[var(--foreground)]">{default_vibe}</textarea><div class="flex items-center gap-3"><button onclick="runLiveVibeProduction()" class="px-4 py-1.5 rounded-lg text-xs font-mono font-semibold bg-emerald-600/30 border border-emerald-500 text-emerald-200">Compile &amp; Produce Candidate</button><span id="live-vibe-status" class="text-xs font-mono text-[var(--muted-foreground)]"></span></div></div></details>
      </div>
      <div id="resource-grid" class="grid grid-cols-1 lg:grid-cols-2 gap-4">{cards}</div>
      <div class="bg-[var(--card)] border border-[var(--border)] rounded-xl p-5 shadow-sm space-y-3"><h2 class="text-sm font-semibold">VibeScript Source History ({src_count} cells)</h2><div class="space-y-3">{source_cells}</div></div>
    </section>
    {capabilities_html}
  </main>
  <script>
    let activeMorphCat = 'all', activeMcpDom = 'all', activeModality = 'all', activeDomain = 'all', activeStage = 'all';
    function switchStudioTab(tabId, btn) {{ document.querySelectorAll('.studio-tab').forEach(el => el.classList.add('hidden')); const target = document.getElementById(tabId); if (target) target.classList.remove('hidden'); document.querySelectorAll('.studio-nav-btn').forEach(b => {{ b.className = 'studio-nav-btn px-3.5 py-1.5 rounded-lg text-xs font-mono border border-[var(--border)] bg-[var(--background)]'; }}); if (btn) btn.className = 'studio-nav-btn px-3.5 py-1.5 rounded-lg text-xs font-mono font-semibold border border-emerald-500/70 bg-emerald-950/50 text-emerald-200 filter-pill-active'; }}
    function applyAssetCardFilters() {{ const cards = document.querySelectorAll('.resource-card'); let shown = 0; cards.forEach(card => {{ const modOk = activeModality === 'all' || card.dataset.modality === activeModality; const dom = card.dataset.domain || ''; const domOk = activeDomain === 'all' || dom === activeDomain || (activeDomain === 'world-of-mind' && (dom === 'world-of-mind' || dom === 'world-of-mind-creative' || dom === 'world-of-mind-software')); const stgOk = activeStage === 'all' || (card.dataset.stage || '') === activeStage; const vis = modOk && domOk && stgOk; card.style.display = vis ? '' : 'none'; if (vis) shown++; }}); const counter = document.getElementById('visible-asset-counter'); if (counter) counter.textContent = 'Showing ' + shown + ' of ' + cards.length + ' resources'; }}
    function filterCards(modality, btn) {{ activeModality = modality; document.querySelectorAll('.filter-btn').forEach(b => b.classList.remove('filter-pill-active')); if (btn) btn.classList.add('filter-pill-active'); applyAssetCardFilters(); }}
    function filterDomain(domain, btn) {{ activeDomain = domain; document.querySelectorAll('.domain-btn').forEach(b => b.classList.remove('filter-pill-active')); if (btn) btn.classList.add('filter-pill-active'); applyAssetCardFilters(); }}
    function filterStage(stage, btn) {{ activeStage = stage; document.querySelectorAll('.stage-btn').forEach(b => b.classList.remove('filter-pill-active')); if (btn) btn.classList.add('filter-pill-active'); applyAssetCardFilters(); }}
    function setMorphCategory(cat) {{ activeMorphCat = cat; filterMorphisms(); }}
    function filterMorphisms() {{ const q = (document.getElementById('morph-search')?.value || '').toLowerCase(); document.querySelectorAll('.morph-card').forEach(card => {{ const catOk = activeMorphCat === 'all' || card.dataset.cat === activeMorphCat; const textOk = !q || card.textContent.toLowerCase().includes(q); card.style.display = (catOk && textOk) ? '' : 'none'; }}); }}
    function setMcpDomain(dom) {{ activeMcpDom = dom; filterMcpTools(); }}
    function filterMcpTools() {{ const q = (document.getElementById('mcp-search')?.value || '').toLowerCase(); document.querySelectorAll('.mcp-card').forEach(card => {{ const domOk = activeMcpDom === 'all' || card.dataset.dom === activeMcpDom; const textOk = !q || card.textContent.toLowerCase().includes(q); card.style.display = (domOk && textOk) ? '' : 'none'; }}); }}
    function selectMcpTool(name) {{ const el = document.getElementById('mcp-exec-name'); if (el) el.value = name; }}
    async function invokeMcpToolLive() {{ const name = document.getElementById('mcp-exec-name')?.value || ''; const rawArgs = document.getElementById('mcp-exec-args')?.value || '{{}}'; const out = document.getElementById('mcp-exec-output'); if (!out) return; out.classList.remove('hidden'); out.textContent = 'Executing ' + name + '...'; try {{ const res = await fetch('/api/mcp/call', {{ method: 'POST', headers: {{ 'Content-Type': 'application/json' }}, body: JSON.stringify({{ name, arguments: JSON.parse(rawArgs) }}) }}); out.textContent = JSON.stringify(await res.json(), null, 2); }} catch (err) {{ out.textContent = 'Local server required (run `synth serve` or `synth tray`): ' + err; }} }}
    async function runLiveVibeProduction() {{ const source = document.getElementById('live-vibe-source')?.value || ''; const status = document.getElementById('live-vibe-status'); if (status) status.textContent = 'Compiling & producing candidate...'; try {{ const res = await fetch('/api/produce', {{ method: 'POST', headers: {{ 'Content-Type': 'application/json' }}, body: JSON.stringify({{ source }}) }}); const data = await res.json(); if (!data.ok) {{ if (status) status.textContent = 'Error: ' + data.error; return; }} const grid = document.getElementById('resource-grid'); if (grid && data.cards_html) {{ grid.innerHTML = data.cards_html; grid.querySelectorAll('script').forEach(oldScript => {{ const s = document.createElement('script'); s.textContent = oldScript.textContent; oldScript.replaceWith(s); }}); }} const hmcEl = document.getElementById('hmc-sha-display'); if (hmcEl && data.package_sha256) hmcEl.textContent = data.package_sha256; const docEl = document.getElementById('doc-sha-display'); if (docEl && data.document_digest) docEl.textContent = data.document_digest; if (status) status.textContent = 'Produced ' + data.resource_count + ' resources · strict replay verified (SHA-256: ' + data.package_sha256.slice(0, 12) + '…)'; if (typeof window.bootSynthPortals === 'function') window.bootSynthPortals(); if (typeof window.bootSynthQacCards === 'function') window.bootSynthQacCards(); }} catch (err) {{ if (status) status.textContent = 'Local server required (run `synth serve` or `synth tray`): ' + err; }} }}
    {viewer_3d_js}
    {portal_boot_js}
    {qac_viewer_js}
  </script>
</body>
</html>
"#,
        schema = PRESENTATION_SCHEMA,
        producer_id = escape_html(producer_id),
        producer_ver = escape_html(producer_ver),
        mode_label = escape_html(&snap.mode_label),
        rev = candidate.revision(),
        count = outputs.len(),
        src_count = session.sources().len(),
        studio_css = crate::present_style::SYNTH_STUDIO_CSS,
        viewer_3d_js = crate::present_3d::SYNTH_3D_VIEWER_RUNTIME_JS,
        portal_boot_js = crate::present_portal::PORTAL_BOOT_JS,
        qac_viewer_js = crate::present_qac::QAC_VIEWER_JS,
        webgpu_snapshot = crate::present_portal::webgpu_snapshot_html(),
    ))
}

/// Render an interactive `.10d` turntable HTML presentation for `synth preview`
/// linking sibling PNG files by default so `index.html` stays compact (< 32 KiB).
pub fn render_10d_preview_html(receipt: &Value, views: &[(String, Vec<u8>)]) -> Result<String, String> {
    render_10d_preview_html_with_options(receipt, views, false)
}

/// Render an interactive `.10d` turntable HTML presentation for `synth preview`.
/// Pass `embed_images = true` to inline base64 PNG data URIs into `index.html`.
pub fn render_10d_preview_html_with_options(
    receipt: &Value,
    views: &[(String, Vec<u8>)],
    embed_images: bool,
) -> Result<String, String> {
    let source_path = receipt["source"]["path"].as_str().unwrap_or(".10d");
    let source_sha = receipt["source"]["sha256"].as_str().unwrap_or("");
    let source_bytes = receipt["source"]["bytes"].as_u64().unwrap_or(0);
    let mut buttons = String::new();
    let mut panels = String::new();
    for (idx, (name, png)) in views.iter().enumerate() {
        let safe_name = escape_html(name);
        let img_src = if embed_images {
            format!("data:image/png;base64,{}", base64_encode(png))
        } else {
            format!("{safe_name}.png")
        };
        let active_style = if idx == 0 { "" } else { "display:none;" };
        let _ = write!(&mut buttons, r#"<button onclick="selectView({idx})" class="px-3 py-1 rounded-md text-xs font-mono border border-[var(--border)] bg-[var(--background)]">{safe_name}</button>"#);
        let _ = write!(
            &mut panels,
            r#"<div id="view-{idx}" class="view-panel space-y-2" style="{active_style}"><div class="text-xs font-mono text-[var(--muted-foreground)]">Camera Angle: <span class="text-[var(--foreground)]">{safe_name}</span> ({bytes} B)</div><div class="flex items-center justify-center rounded-lg border border-[var(--border)] bg-[var(--background)] p-3"><img src="{img_src}" alt="{safe_name}" class="max-h-[420px] w-auto object-contain rounded" /></div></div>"#,
            bytes = png.len()
        );
    }
    let receipt_pretty = escape_html(&serde_json::to_string_pretty(receipt).map_err(|e| e.to_string())?);
    Ok(format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head><meta charset="utf-8" /><meta name="viewport" content="width=device-width, initial-scale=1" /><title>Synth .10d Preview · {path}</title><style>{studio_css}</style></head>
<body>
  <main class="max-w-5xl mx-auto space-y-4">
    <div class="bg-[var(--card)] border border-[var(--border)] rounded-xl p-5 shadow-sm space-y-3">
      <div class="text-xs font-mono uppercase tracking-wider text-[var(--muted-foreground)]">synth.native-10d-preview/v1 · Volumetric Turntable</div>
      <h1 class="text-lg font-semibold font-mono truncate">{path}</h1>
      <div class="text-xs font-mono text-[var(--muted-foreground)]">SHA-256: {sha} ({source_bytes} B)</div>
      <div class="flex flex-wrap items-center gap-3 pt-2 border-t border-[var(--border)]">
        <button id="motion-play-btn" onclick="toggleMotionPlay()" class="px-3 py-1 rounded-md text-xs font-mono font-semibold border border-[var(--border)] bg-[var(--primary)] text-[var(--primary-foreground)]">Play Motion</button>
        <input id="motion-scrubber" type="range" min="0" max="{max_idx}" value="0" oninput="selectView(parseInt(this.value,10))" class="w-48" />
        <label class="text-xs font-mono text-[var(--muted-foreground)]">FPS:
          <select id="motion-fps" class="ml-1 px-2 py-0.5 rounded bg-[var(--background)] border border-[var(--border)] text-xs font-mono">
            <option value="4">4</option>
            <option value="8" selected>8</option>
            <option value="12">12</option>
            <option value="24">24</option>
          </select>
        </label>
        <span id="motion-frame-label" class="text-xs font-mono text-[var(--muted-foreground)]">Frame 1 / {total_views}</span>
      </div>
      <div class="flex flex-wrap gap-2 pt-2">{buttons}</div>
      <div class="pt-2">{panels}</div>
      <details class="text-xs pt-2"><summary class="cursor-pointer text-[var(--muted-foreground)] font-mono">Annotate Viewport Frame / Pin Feedback for Agent</summary>
        <div class="mt-2 p-3 rounded-lg bg-[var(--background)] border border-[var(--border)] space-y-2">
          <div class="flex gap-2">
            <input id="ann-comment" type="text" placeholder="Describe shape/motion/material feedback at this frame..." class="flex-1 px-2 py-1 rounded border border-[var(--border)] bg-[var(--card)] text-xs font-mono" />
            <button onclick="submitViewportAnnotation()" class="px-3 py-1 rounded border border-[var(--border)] bg-[var(--card)] text-xs font-mono">Save Annotation</button>
          </div>
          <div id="ann-status" class="text-xs font-mono text-[var(--muted-foreground)]"></div>
        </div>
      </details>
      <details class="text-xs pt-2"><summary class="cursor-pointer text-[var(--muted-foreground)] font-mono">Inspect review-receipt.json</summary><pre class="mt-2 p-3 rounded-lg bg-[var(--background)] border border-[var(--border)] overflow-x-auto font-mono text-xs">{receipt_pretty}</pre></details>
    </div>
  </main>
  <script>
    var currentViewIndex = 0;
    var totalViews = {total_views};
    var motionTimer = null;
    function selectView(index) {{
      currentViewIndex = index;
      document.querySelectorAll('.view-panel').forEach((el, idx) => {{ el.style.display = idx === index ? '' : 'none'; }});
      var scrub = document.getElementById('motion-scrubber');
      if (scrub) scrub.value = index;
      var lbl = document.getElementById('motion-frame-label');
      if (lbl) lbl.textContent = 'Frame ' + (index + 1) + ' / ' + totalViews;
    }}
    function toggleMotionPlay() {{
      var btn = document.getElementById('motion-play-btn');
      if (motionTimer) {{
        clearInterval(motionTimer);
        motionTimer = null;
        if (btn) btn.textContent = 'Play Motion';
      }} else {{
        var fpsEl = document.getElementById('motion-fps');
        var fps = fpsEl ? parseInt(fpsEl.value, 10) || 8 : 8;
        if (btn) btn.textContent = 'Pause';
        motionTimer = setInterval(function() {{
          selectView((currentViewIndex + 1) % Math.max(1, totalViews));
        }}, Math.max(30, Math.round(1000 / fps)));
      }}
    }}
    function submitViewportAnnotation() {{
      var comment = (document.getElementById('ann-comment') || {{}}).value || '';
      var status = document.getElementById('ann-status');
      var payload = {{ file: '{path}', lane: 'working', frame_index: currentViewIndex, comment: comment, rating: 3 }};
      fetch('http://127.0.0.1:8787/api/project/annotations', {{
        method: 'POST',
        headers: {{ 'Content-Type': 'application/json' }},
        body: JSON.stringify(payload)
      }}).then(function(r) {{ return r.json(); }}).then(function() {{
        if (status) status.textContent = 'Saved annotation at frame ' + currentViewIndex + ' to .synth/annotations.json';
      }}).catch(function() {{
        if (status) status.textContent = 'Offline annotation JSON: ' + JSON.stringify(payload);
      }});
    }}
  </script>
</body>
</html>
"#,
        path = escape_html(source_path),
        sha = escape_html(source_sha),
        max_idx = views.len().saturating_sub(1),
        total_views = views.len(),
        studio_css = crate::present_style::SYNTH_STUDIO_CSS,
    ))
}
