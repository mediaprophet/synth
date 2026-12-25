// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::container_10d::header::Container10dHeader;
use qualia_core_db::container_10d::section::{parse_section_table, SectionType};
use qualia_core_db::container_10d::surface_reading::decode_surface_reading;
use qualia_core_db::render::compile_10d::{decode_10d_mesh, decode_10d_normals};
use std::fmt::Write as _;

use super::render_fallback;

const MAX_DEGRADED_2D_VERTS: usize = 24_000;
const MAX_DEGRADED_2D_TRIS: usize = 16_000;

/// Attempts to decode a `.10d` container and render an interactive 3D turntable HTML widget
/// with real-time Adaptive Complexity Streaming (`LOD0 Hero` · `LOD1 High` · `LOD2 Med Stream` · `LOD3 Low Proxy`),
/// domain-aware Whole-Model Behavioral Macros (Fauna Neuromotor OR Flora Mycelial Neural Network),
/// Safe Range-of-Motion vs. `.q42` Injury-Threshold Reflex Simulation (`OP_PERMIT 0x11` / `OP_FORBID 0x12` / `OP_OBLIGATE 0x10`),
/// and Targeted Sub-Element Effector Hooks with a live Small-LLM (`0.5B–4B`) JSON token packet readout.
pub fn render_10d_interactive_card_body(
    card_index: usize,
    safe_key: &str,
    bytes: &[u8],
    hex_dump_fallback: &str,
) -> String {
    let Ok(header) = Container10dHeader::parse(bytes) else {
        return render_fallback(safe_key, hex_dump_fallback);
    };
    let Ok(descs) = parse_section_table(bytes, &header) else {
        return render_fallback(safe_key, hex_dump_fallback);
    };
    let Ok(mesh) = decode_10d_mesh(bytes) else {
        return render_fallback(safe_key, hex_dump_fallback);
    };
    if mesh.positions.is_empty() || mesh.triangles.is_empty() {
        return render_fallback(safe_key, hex_dump_fallback);
    }

    let v_count = mesh.positions.len();
    let t_count = mesh.triangles.len();

    let normals = decode_10d_normals(bytes, v_count)
        .ok()
        .flatten()
        .unwrap_or_else(|| compute_smooth_normals(&mesh.positions, &mesh.triangles));

    let mut colors: Option<Vec<[f32; 4]>> = None;
    let mut section_badges = Vec::new();
    for d in descs {
        let label = match d.typ() {
            Some(SectionType::QuantizedMesh) => "QMSH",
            Some(SectionType::FieldSidecar) => "FNRM",
            Some(SectionType::SurfaceReading) => {
                let start = d.byte_offset as usize;
                let end = start.saturating_add(d.byte_length as usize);
                if let Some(slice) = bytes.get(start..end) {
                    colors = decode_surface_reading(slice);
                }
                "SRD1"
            }
            Some(SectionType::Materials) => {
                let start = d.byte_offset as usize;
                let end = start.saturating_add(4);
                match bytes.get(start..end) {
                    Some(b"MAT5") => "MAT5",
                    Some(b"MM64") => "MM64",
                    _ => "MAT4",
                }
            }
            Some(SectionType::TextureCoordinates) => "UV01",
            Some(SectionType::ProceduralSynthesis) => "PROC1",
            Some(SectionType::EntityOntology) => "EONT1",
            Some(SectionType::SkeletalAnimation) => "SKL1",
            Some(SectionType::ProvenanceSidecar) => "PROV",
            Some(SectionType::Topology) => "TOPO",
            Some(SectionType::SpatialIndex) => "BVH",
            Some(SectionType::Tensor10DNodes) => "T10D",
            _ => "SEC",
        };
        if !section_badges.contains(&label) {
            section_badges.push(label);
        }
    }

    let colors = colors.unwrap_or_else(|| vec![[0.64, 0.72, 0.68, 1.0]; v_count]);

    let badges_html: String = section_badges
        .iter()
        .map(|b| {
            format!(
                r#"<span class="px-1.5 py-0.5 rounded bg-emerald-950/70 border border-emerald-500/40 text-emerald-300 text-[10px] font-mono">{b}</span>"#
            )
        })
        .collect::<Vec<_>>()
        .join(" ");

    let kb_base = (bytes.len() as f64) / 1024.0;
    if v_count > MAX_DEGRADED_2D_VERTS || t_count > MAX_DEGRADED_2D_TRIS {
        return format!(
            r#"<div class="p-3 rounded-lg bg-[var(--background)] border border-[var(--border)] space-y-1.5 text-xs font-mono">
  <div class="flex flex-wrap items-center gap-1.5">
    <span class="text-amber-300 font-semibold">High-density mesh ({v_count} verts · {t_count} tris · {kb_base:.1} KB)</span>
    {badges_html}
  </div>
  <div class="text-[11px] text-[var(--muted-foreground)]">Degraded 2D JS array embed omitted above {MAX_DEGRADED_2D_TRIS} tris to keep Present HTML compact. Inspect via QualiaPortal GPU above or the PNG contact sheet.</div>
</div>"#
        );
    }

    // Serialize compact flat arrays for the embedded 3D canvas viewer
    let mut pos_js = String::with_capacity(v_count * 18);
    pos_js.push('[');
    for (i, p) in mesh.positions.iter().enumerate() {
        if i > 0 {
            pos_js.push(',');
        }
        let _ = write!(&mut pos_js, "{:.4},{:.4},{:.4}", p[0], p[1], p[2]);
    }
    pos_js.push(']');

    let mut nrm_js = String::with_capacity(v_count * 15);
    nrm_js.push('[');
    for (i, n) in normals.iter().enumerate() {
        if i > 0 {
            nrm_js.push(',');
        }
        let _ = write!(&mut nrm_js, "{:.3},{:.3},{:.3}", n[0], n[1], n[2]);
    }
    nrm_js.push(']');

    let mut col_js = String::with_capacity(v_count * 14);
    col_js.push('[');
    for (i, c) in colors.iter().enumerate() {
        if i > 0 {
            col_js.push(',');
        }
        let r = (c[0].clamp(0.0, 1.0) * 255.0).round() as u8;
        let g = (c[1].clamp(0.0, 1.0) * 255.0).round() as u8;
        let b = (c[2].clamp(0.0, 1.0) * 255.0).round() as u8;
        let a = (c[3].clamp(0.0, 1.0) * 255.0).round() as u8;
        let _ = write!(&mut col_js, "{r},{g},{b},{a}");
    }
    col_js.push(']');

    let mut tri_js = String::with_capacity(t_count * 14);
    tri_js.push('[');
    for (i, t) in mesh.triangles.iter().enumerate() {
        if i > 0 {
            tri_js.push(',');
        }
        let _ = write!(&mut tri_js, "{},{},{}", t[0], t[1], t[2]);
    }
    tri_js.push(']');

    let lod0_tris = t_count * 4;
    let lower_key = safe_key.to_ascii_lowercase();
    let is_flora = lower_key.contains("eucalyptus")
        || lower_key.contains("corymbia")
        || lower_key.contains("whitegum")
        || lower_key.contains("botanical")
        || lower_key.contains("flora")
        || lower_key.contains("mycelium")
        || lower_key.contains("tree")
        || lower_key.contains("shrub");
    let is_human = lower_key.contains("human")
        || lower_key.contains("welfare")
        || lower_key.contains("trimester")
        || lower_key.contains("maternal");

    let (macro_bar_title, m0, m1, m2, m3, m4, m5_injury, hk0, hk1, hk2, hk3, hk4, hk5, default_llm_pkt, default_q42_badge) = if is_flora {
        (
            "Flora & Mycelium Network Macro:",
            "Mycelial C-N-P Pulse",
            "Herbivory Defense Wave",
            "Heliotropic Track",
            "Elastic Wind Sway",
            "Anthesis Bloom",
            "Injury: Bark/Branch Cleavage (RoM > 0.38)",
            "Hyphae Hub",
            "Rhizosphere",
            "Phloem/Kino",
            "Canopy Crown",
            "Stomata Leaves",
            "Floral Buds",
            r#"LLM Intent Packet (0.5B–4B): {"schema":"qualia.flora-mycelium-behavior/v1","macro":"mycelial_nutrient_pulse","q42_rom":"OP_PERMIT(0x11)","hooks":{"hyphae_spike_hz":1.2,"nutrient_flux":0.84,"stomata":0.76,"branch_sway_rad":0.14}}"#,
            "Q42 Logic (.q42): Safe Elastic Deflection [0.14 / 0.38 rad] · OP_PERMIT (0x11) Active",
        )
    } else if is_human {
        (
            "Human Welfare & Maternal-Fetal Macro:",
            "Respiration + Cardiac Pulse",
            "Maternal & Fetal Heartbeat",
            "Fetal Movement / Kick",
            "Safe Lumbar Postural Balance",
            "Left-Lateral Tilt (15 deg)",
            "Alert: Lumbar / Vena Cava Strain",
            "Diaphragm",
            "Cardiac Output",
            "Uteroplacental",
            "Fetal Kick",
            "Pelvic Tilt",
            "Caliper Overlay",
            r#"LLM Intent Packet (0.5B–4B): {"schema":"qualia.human-welfare-clinical/v1","macro":"respiration_cardiac_equilibrium","q42_rom":"OP_PERMIT(0x11)","hooks":{"respiration_rpm":15,"maternal_hr_bpm":78,"fetal_hr_bpm":144,"safe_lumbar_flex_deg":38.0}}"#,
            "Q42 Welfare Logic (.q42): Safe Postural & Hemodynamic Envelope · OP_PERMIT (0x11) Active",
        )
    } else {
        (
            "Small-LLM Whole-Model Macro:",
            "Bounce + Eat Cycle (Live)",
            "Saltatorial Bouncing / Hop",
            "Grazing & Jaw Chewing",
            "Upright Eating / Browse",
            "Alert Ear-Scan",
            "Injury: Limp & Guarding (RoM > 1.0)",
            "Head/Gaze",
            "Jaw/Chew",
            "Ear Pinnae",
            "Eyes/Blink",
            "Forepaws",
            "Tail Balance",
            r#"LLM Intent Packet (0.5B–4B): {"schema":"qualia.small-llm-behavior/v1","macro":"bounce_and_graze_cycle","q42_rom":"OP_PERMIT(0x11)","hooks":{"hop_height_m":0.42,"head_pitch":-0.54,"jaw_chew_hz":2.8,"ear_swivel":[0.25,-0.20],"forepaw_reach":0.68}}"#,
            "Q42 Logic (.q42): Safe Physiological RoM [0.34 / 1.00] · OP_PERMIT (0x11) Active",
        )
    };

    format!(
        r#"<div class="space-y-2.5">
  <div class="flex flex-wrap items-center justify-between gap-2 text-xs font-mono">
    <div class="flex flex-wrap items-center gap-1.5">
      <span class="text-amber-300 font-semibold">Degraded 2D canvas — QualiaPortal GPU unavailable</span>
      <span id="synth3d-stats-{card_index}" class="text-[var(--muted-foreground)]">({v_count} verts · {t_count} tris · {kb_base:.1} KB)</span>
      {badges_html}
    </div>
    <div class="flex flex-wrap items-center gap-1">
      <button type="button" onclick="window.synth3dCam && window.synth3dCam({card_index}, -0.62, 0.24, 1.0)" class="px-2 py-0.5 rounded text-[11px] border border-[var(--border)] bg-[var(--background)] hover:border-emerald-500/60">3/4 Hero</button>
      <button type="button" onclick="window.synth3dCam && window.synth3dCam({card_index}, -1.5708, 0.08, 1.0)" class="px-2 py-0.5 rounded text-[11px] border border-[var(--border)] bg-[var(--background)] hover:border-emerald-500/60">Side</button>
      <button type="button" onclick="window.synth3dCam && window.synth3dCam({card_index}, 0.0, 0.10, 1.0)" class="px-2 py-0.5 rounded text-[11px] border border-[var(--border)] bg-[var(--background)] hover:border-emerald-500/60">Front</button>
      <button type="button" onclick="window.synth3dCam && window.synth3dCam({card_index}, 0.0, 1.35, 1.0)" class="px-2 py-0.5 rounded text-[11px] border border-[var(--border)] bg-[var(--background)] hover:border-emerald-500/60">Top</button>
      <button type="button" onclick="window.synth3dMode && window.synth3dMode({card_index})" id="synth3d-mode-{card_index}" class="px-2 py-0.5 rounded text-[11px] border border-emerald-500/50 bg-emerald-950/50 text-emerald-200">Mode: Shaded</button>
      <button type="button" onclick="window.synth3dGait && window.synth3dGait({card_index})" id="synth3d-gait-{card_index}" class="px-2 py-0.5 rounded text-[11px] border border-amber-500/50 bg-amber-950/50 text-amber-200">Anim: ON</button>
      <button type="button" onclick="window.synth3dSpin && window.synth3dSpin({card_index})" id="synth3d-spin-{card_index}" class="px-2 py-0.5 rounded text-[11px] border border-sky-500/50 bg-sky-950/50 text-sky-200">Spin: ON</button>
    </div>
  </div>
  <div class="flex flex-wrap items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg bg-[var(--background)] border border-[var(--border)] text-[11px] font-mono">
    <div class="flex flex-wrap items-center gap-1.5">
      <span class="text-sky-300 font-semibold">ABR Complexity Stream:</span>
      <button type="button" onclick="window.synth3dLod && window.synth3dLod({card_index}, 0)" id="synth3d-lod0-{card_index}" class="px-2 py-0.5 rounded border border-[var(--border)] text-[var(--muted-foreground)]">LOD0 Cinema ({lod0_tris}t)</button>
      <button type="button" onclick="window.synth3dLod && window.synth3dLod({card_index}, 1)" id="synth3d-lod1-{card_index}" class="px-2 py-0.5 rounded border border-emerald-500/60 bg-emerald-950/60 text-emerald-200">LOD1 Native ({t_count}t)</button>
      <button type="button" onclick="window.synth3dLod && window.synth3dLod({card_index}, 2)" id="synth3d-lod2-{card_index}" class="px-2 py-0.5 rounded border border-[var(--border)] text-[var(--muted-foreground)]">LOD2 Stream (45%)</button>
      <button type="button" onclick="window.synth3dLod && window.synth3dLod({card_index}, 3)" id="synth3d-lod3-{card_index}" class="px-2 py-0.5 rounded border border-[var(--border)] text-[var(--muted-foreground)]">LOD3 Proxy (20%)</button>
    </div>
    <span id="synth3d-abr-{card_index}" class="text-emerald-300">Tier: LOD1 Native · 100% Geometry · ~{kb_base:.1} KB/frame</span>
  </div>
  <div class="p-2.5 rounded-lg bg-[var(--background)] border border-[var(--border)] space-y-1.5 text-[11px] font-mono">
    <div class="flex flex-wrap items-center justify-between gap-1.5">
      <div class="flex flex-wrap items-center gap-1">
        <span class="text-amber-300 font-semibold">{macro_bar_title}</span>
        <button type="button" onclick="window.synth3dMacro && window.synth3dMacro({card_index}, 0)" id="synth3d-mac0-{card_index}" class="px-2 py-0.5 rounded border border-amber-500/60 bg-amber-950/60 text-amber-200">{m0}</button>
        <button type="button" onclick="window.synth3dMacro && window.synth3dMacro({card_index}, 1)" id="synth3d-mac1-{card_index}" class="px-2 py-0.5 rounded border border-[var(--border)] text-[var(--muted-foreground)]">{m1}</button>
        <button type="button" onclick="window.synth3dMacro && window.synth3dMacro({card_index}, 2)" id="synth3d-mac2-{card_index}" class="px-2 py-0.5 rounded border border-[var(--border)] text-[var(--muted-foreground)]">{m2}</button>
        <button type="button" onclick="window.synth3dMacro && window.synth3dMacro({card_index}, 3)" id="synth3d-mac3-{card_index}" class="px-2 py-0.5 rounded border border-[var(--border)] text-[var(--muted-foreground)]">{m3}</button>
        <button type="button" onclick="window.synth3dMacro && window.synth3dMacro({card_index}, 4)" id="synth3d-mac4-{card_index}" class="px-2 py-0.5 rounded border border-[var(--border)] text-[var(--muted-foreground)]">{m4}</button>
        <button type="button" onclick="window.synth3dMacro && window.synth3dMacro({card_index}, 5)" id="synth3d-mac5-{card_index}" class="px-2 py-0.5 rounded border border-[var(--border)] text-[var(--muted-foreground)]">{m5_injury}</button>
      </div>
      <div class="flex flex-wrap items-center gap-1">
        <span class="text-purple-300 font-semibold">Sub-Element Hooks:</span>
        <button type="button" onclick="window.synth3dHook && window.synth3dHook({card_index}, 'head')" id="synth3d-hk-head-{card_index}" class="px-1.5 py-0.5 rounded border border-[var(--border)] text-[var(--muted-foreground)]">{hk0}</button>
        <button type="button" onclick="window.synth3dHook && window.synth3dHook({card_index}, 'jaw')" id="synth3d-hk-jaw-{card_index}" class="px-1.5 py-0.5 rounded border border-[var(--border)] text-[var(--muted-foreground)]">{hk1}</button>
        <button type="button" onclick="window.synth3dHook && window.synth3dHook({card_index}, 'ears')" id="synth3d-hk-ears-{card_index}" class="px-1.5 py-0.5 rounded border border-[var(--border)] text-[var(--muted-foreground)]">{hk2}</button>
        <button type="button" onclick="window.synth3dHook && window.synth3dHook({card_index}, 'eyes')" id="synth3d-hk-eyes-{card_index}" class="px-1.5 py-0.5 rounded border border-[var(--border)] text-[var(--muted-foreground)]">{hk3}</button>
        <button type="button" onclick="window.synth3dHook && window.synth3dHook({card_index}, 'paws')" id="synth3d-hk-paws-{card_index}" class="px-1.5 py-0.5 rounded border border-[var(--border)] text-[var(--muted-foreground)]">{hk4}</button>
        <button type="button" onclick="window.synth3dHook && window.synth3dHook({card_index}, 'tail')" id="synth3d-hk-tail-{card_index}" class="px-1.5 py-0.5 rounded border border-[var(--border)] text-[var(--muted-foreground)]">{hk5}</button>
      </div>
    </div>
    <div class="flex flex-wrap items-center justify-between gap-2 text-[10px] bg-[#0a1210] px-2 py-1 rounded border border-emerald-500/20 overflow-x-auto">
      <span id="synth3d-llm-json-{card_index}" class="text-emerald-300/90">{default_llm_pkt}</span>
      <span id="synth3d-q42-status-{card_index}" class="px-1.5 py-0.5 rounded bg-emerald-950/70 border border-emerald-500/40 text-emerald-300">{default_q42_badge}</span>
    </div>
  </div>
  <div class="relative rounded-lg border border-[var(--border)] overflow-hidden bg-[#0a1210]">
    <canvas id="synth3d-canvas-{card_index}" width="680" height="360" class="w-full h-[320px] block cursor-grab active:cursor-grabbing"></canvas>
    <div class="absolute bottom-2 left-2.5 text-[10px] font-mono text-[var(--muted-foreground)] pointer-events-none">Drag to orbit · Scroll to zoom · Model Production Plan: Small-LLM Macros + Sub-Element Hooks + .q42 RoM/Injury Guards</div>
  </div>
  <script>
    (function() {{
      window.SYNTH_3D_MODELS = window.SYNTH_3D_MODELS || {{}};
      window.SYNTH_3D_MODELS[{card_index}] = {{
        p: {pos_js},
        n: {nrm_js},
        c: {col_js},
        t: {tri_js},
        baseBytes: {byte_len},
        isFlora: {is_flora},
        yaw: -0.62,
        pitch: 0.22,
        zoom: 1.0,
        mode: 0,
        lod: 1,
        gait: true,
        macro: 0,
        hooks: {{ head: false, jaw: false, ears: false, eyes: false, paws: false, tail: false }},
        phase: 0.0,
        spin: true
      }};
      if (window.initSynth3dViewer) window.initSynth3dViewer({card_index});
    }})();
  </script>
  <details class="text-xs">
    <summary class="cursor-pointer text-[var(--muted-foreground)] hover:text-[var(--foreground)] font-mono">Inspect `.10d` header hex ({byte_len} bytes · CRC-32C sealed)</summary>
    <pre class="mt-2 p-2.5 rounded-lg bg-[var(--background)] border border-[var(--border)] overflow-x-auto font-mono text-[11px] text-[var(--muted-foreground)] leading-relaxed">{hex_dump_fallback}</pre>
  </details>
</div>"#,
        byte_len = bytes.len(),
    )
}

fn compute_smooth_normals(positions: &[[f32; 3]], triangles: &[[u32; 3]]) -> Vec<[f32; 3]> {
    let mut normals = vec![[0.0f32; 3]; positions.len()];
    for tri in triangles {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if i0 >= positions.len() || i1 >= positions.len() || i2 >= positions.len() {
            continue;
        }
        let p0 = positions[i0];
        let p1 = positions[i1];
        let p2 = positions[i2];
        let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
        let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
        let nx = e1[1] * e2[2] - e1[2] * e2[1];
        let ny = e1[2] * e2[0] - e1[0] * e2[2];
        let nz = e1[0] * e2[1] - e1[1] * e2[0];
        for &idx in &[i0, i1, i2] {
            normals[idx][0] += nx;
            normals[idx][1] += ny;
            normals[idx][2] += nz;
        }
    }
    for n in &mut normals {
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if len > 1e-6 {
            n[0] /= len;
            n[1] /= len;
            n[2] /= len;
        } else {
            *n = [0.0, 1.0, 0.0];
        }
    }
    normals
}
