// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::{integrity, render_fallback};

/// Renders a rich inspector card for:
/// - `.q42` (`Q42LOGIC` 64B Header + 48B `NQuin` Deontic/LTL Safe-RoM, Injury-Threshold & Mycelial Logic Container)
/// - `.m64` (`m64\0` Matter-64) and `.e64` (`e64\0` Matter-64 magic alias)
/// - `.p64` (`p64\0` neural/AI weight container)
/// - `.emf` (`Q42EMF64` 64-Byte Electromagnetic / Environment Field Container)
pub fn render_m64_or_emf_card_body(
    safe_key: &str,
    safe_kind: &str,
    bytes: &[u8],
    hex_dump_fallback: &str,
) -> String {
    let is_q42 = bytes.starts_with(b"Q42LOGIC")
        || safe_kind.eq_ignore_ascii_case("q42")
        || safe_key.ends_with(".q42");
    let is_p64 = bytes.starts_with(b"p64\0")
        || safe_kind.eq_ignore_ascii_case("p64")
        || safe_key.ends_with(".p64");
    let is_e64 = bytes.starts_with(b"e64\0")
        || safe_kind.eq_ignore_ascii_case("e64")
        || safe_key.ends_with(".e64");
    let is_m64 = bytes.starts_with(b"m64\0")
        || is_e64
        || safe_kind.eq_ignore_ascii_case("m64")
        || safe_key.ends_with(".m64");
    let is_emf = bytes.starts_with(b"Q42EMF64")
        || safe_kind.eq_ignore_ascii_case("emf")
        || safe_key.ends_with(".emf");

    if is_q42 && bytes.len() >= 64 {
        let quin_count = u32::from_le_bytes(bytes[12..16].try_into().unwrap_or([16, 0, 0, 0]));
        let domain_code = u32::from_le_bytes(bytes[16..20].try_into().unwrap_or([1, 0, 0, 0]));
        let permit_count = u32::from_le_bytes(bytes[20..24].try_into().unwrap_or([4, 0, 0, 0]));
        let forbid_count = u32::from_le_bytes(bytes[24..28].try_into().unwrap_or([4, 0, 0, 0]));
        let obligate_count = u32::from_le_bytes(bytes[28..32].try_into().unwrap_or([4, 0, 0, 0]));
        let ltl_count = u32::from_le_bytes(bytes[32..36].try_into().unwrap_or([4, 0, 0, 0]));

        // Verify 48-byte NQuin XOR parity fold (`subject ^ predicate ^ object ^ context == parity`)
        let mut verified_quins = 0usize;
        for chunk in bytes[64..].chunks_exact(48) {
            let s = u64::from_le_bytes(chunk[0..8].try_into().unwrap());
            let p = u64::from_le_bytes(chunk[8..16].try_into().unwrap());
            let o = u64::from_le_bytes(chunk[16..24].try_into().unwrap());
            let c = u64::from_le_bytes(chunk[24..32].try_into().unwrap());
            let par = u64::from_le_bytes(chunk[40..48].try_into().unwrap());
            if (s ^ p ^ o ^ c) == par {
                verified_quins += 1;
            }
        }

        let (domain_badge, rom_desc, injury_desc, reflex_desc) = if domain_code == 2 {
            (
                "Flora & Mycelium Neural Network Logic (`did:q42:flora-mycelium`)",
                "Stem bend <= 0.38 rad · MOR <= 65 MPa · Browse <= 22%",
                "Browse > 25% · Bark strip > 15% · Stress > 65 MPa",
                "1.8 Hz Mycelial Jasmonate Wave · Stomata Close · Kino Callus",
            )
        } else if domain_code == 3 {
            (
                "Human Welfare & Maternal-Fetal Clinical Logic (`did:q42:welfare:human`)",
                "Safe Lumbar Flex <= 45 deg · Max Lift <= 18 kg · Pelvic Inlet >= 122 mm",
                "Lumbar Shear > 1800 N · Supine Vena Cava (W>=20) · Symphysis > 10 mm",
                "15 deg Left-Lateral Rest Tilt · Fundal/EFW/FHR Monitoring · Sanctuary Consent",
            )
        } else {
            (
                "Fauna Neuromotor & RoM Envelope Logic (`did:q42:fauna-neuromotor`)",
                "Ankle [-0.85, 0.95] rad · Neck [-0.75, 0.55] rad · Jaw <= 0.78",
                "Achilles strain >= 1.0 · Forepaw sprain >= 1.0 · Hyperext >= 1.0",
                "Asymmetric Limp Gait · Forepaw Guarding · Herbivory->Mycelium Link",
            )
        };

        return format!(
            r#"<div class="p-3.5 rounded-lg bg-[var(--background)] border border-amber-500/40 space-y-2.5">
  <div class="flex flex-wrap items-center justify-between gap-2 text-xs font-mono">
    <div class="flex items-center gap-2">
      <span class="px-2 py-0.5 rounded bg-amber-950/70 border border-amber-500/50 text-amber-300 font-bold">Q42LOGIC · 48-Byte NQuin Model Behavior &amp; Injury Rules (.q42)</span>
      <span class="text-emerald-300">{domain_badge}</span>
    </div>
    <span class="text-emerald-300">{verified_quins}/{quin_count} NQuin XOR Parities Verified</span>
  </div>
  <div class="grid grid-cols-2 md:grid-cols-4 gap-2 text-xs font-mono">
    <div class="p-2 rounded bg-[var(--card)] border border-[var(--border)]">
      <div class="text-[10px] text-emerald-300 uppercase">OP_PERMIT (0x11) · {permit_count} Quins</div>
      <div class="text-[11px] text-[var(--foreground)] font-semibold mt-0.5">Safe Physiological RoM</div>
      <div class="text-[10px] text-[var(--muted-foreground)] mt-0.5">{rom_desc}</div>
    </div>
    <div class="p-2 rounded bg-[var(--card)] border border-[var(--border)]">
      <div class="text-[10px] text-amber-300 uppercase">OP_FORBID (0x12) · {forbid_count} Quins</div>
      <div class="text-[11px] text-[var(--foreground)] font-semibold mt-0.5">Injury / Cleavage Thresholds</div>
      <div class="text-[10px] text-[var(--muted-foreground)] mt-0.5">{injury_desc}</div>
    </div>
    <div class="p-2 rounded bg-[var(--card)] border border-[var(--border)]">
      <div class="text-[10px] text-purple-300 uppercase">OP_OBLIGATE (0x10) · {obligate_count} Quins</div>
      <div class="text-[11px] text-[var(--foreground)] font-semibold mt-0.5">Post-Injury / Mycelial Reflex</div>
      <div class="text-[10px] text-[var(--muted-foreground)] mt-0.5">{reflex_desc}</div>
    </div>
    <div class="p-2 rounded bg-[var(--card)] border border-[var(--border)]">
      <div class="text-[10px] text-sky-300 uppercase">OP_LTL_GLOBALLY (0x40) · {ltl_count} Quins</div>
      <div class="text-[11px] text-[var(--foreground)] font-semibold mt-0.5">60Hz WebizenVM Trace Guard</div>
      <div class="text-[10px] text-[var(--muted-foreground)] mt-0.5">{len} B (64B Hdr + {quin_count}×48B NQuins)</div>
    </div>
  </div>
  <details class="text-xs">
    <summary class="cursor-pointer text-[var(--muted-foreground)] hover:text-[var(--foreground)] font-mono">Inspect `.q42` 64-byte header &amp; 48-byte `NQuin` Deontic/LTL rule hex</summary>
    <pre class="mt-2 p-2.5 rounded-lg bg-[var(--card)] border border-[var(--border)] overflow-x-auto font-mono text-[11px] text-[var(--muted-foreground)] leading-relaxed">{hex_dump_fallback}</pre>
  </details>
</div>"#,
            len = bytes.len(),
        );
    }

    if is_p64 {
        let version = if bytes.len() >= 6 {
            u16::from_le_bytes(bytes[4..6].try_into().unwrap_or([0, 0]))
        } else {
            0
        };
        let tensor_count = if bytes.len() >= 40 {
            u32::from_le_bytes(bytes[36..40].try_into().unwrap_or([0; 4]))
        } else {
            0
        };
        let page_size = if bytes.len() >= 44 {
            u32::from_le_bytes(bytes[40..44].try_into().unwrap_or([0; 4]))
        } else {
            0
        };
        return format!(
            r#"<div class="p-3.5 rounded-lg bg-[var(--background)] border border-violet-500/40 space-y-2.5">
  <div class="flex flex-wrap items-center justify-between gap-2 text-xs font-mono">
    <div class="flex items-center gap-2">
      <span class="px-2 py-0.5 rounded bg-violet-950/70 border border-violet-500/50 text-violet-300 font-bold">p64\0 · Neural / AI Weight Container</span>
      <span class="text-sky-300">HMC sibling of .10d / .emf / .m64</span>
    </div>
    <span class="text-violet-300">64B Header · Q4K / tensor table</span>
  </div>
  <div class="grid grid-cols-2 md:grid-cols-4 gap-2 text-xs font-mono">
    <div class="p-2 rounded bg-[var(--card)] border border-[var(--border)]">
      <div class="text-[10px] text-[var(--muted-foreground)] uppercase">Container Magic</div>
      <div class="text-violet-300 font-bold">p64\0</div>
    </div>
    <div class="p-2 rounded bg-[var(--card)] border border-[var(--border)]">
      <div class="text-[10px] text-[var(--muted-foreground)] uppercase">Format Version</div>
      <div class="text-sky-300 font-bold">{version}</div>
    </div>
    <div class="p-2 rounded bg-[var(--card)] border border-[var(--border)]">
      <div class="text-[10px] text-[var(--muted-foreground)] uppercase">Tensors</div>
      <div class="text-amber-300 font-bold">{tensor_count}</div>
    </div>
    <div class="p-2 rounded bg-[var(--card)] border border-[var(--border)]">
      <div class="text-[10px] text-[var(--muted-foreground)] uppercase">Page Size / Footprint</div>
      <div class="text-purple-300 font-bold">{page_size} B pages · {len} B ({kb:.2} KB)</div>
    </div>
  </div>
  <details class="text-xs">
    <summary class="cursor-pointer text-[var(--muted-foreground)] hover:text-[var(--foreground)] font-mono">Inspect `.p64` 64-byte header hex</summary>
    <pre class="mt-2 p-2.5 rounded-lg bg-[var(--card)] border border-[var(--border)] overflow-x-auto font-mono text-[11px] text-[var(--muted-foreground)] leading-relaxed">{hex_dump_fallback}</pre>
  </details>
</div>"#,
            len = bytes.len(),
            kb = bytes.len() as f64 / 1024.0,
        );
    }

    if is_m64 {
        let inspected = integrity::inspect_container(bytes, true);
        if !inspected.valid {
            return format!("<p>Container verification refused.</p>{}", render_fallback(safe_key, hex_dump_fallback));
        }
        let mode_label = &inspected.layout;
        let integrity_status = &inspected.status;
        let verified_records = &inspected.records;
        let magic_label = if bytes.starts_with(b"e64\0") {
            "e64\\0"
        } else {
            "m64\\0"
        };
        format!(
            r#"<div class="p-3.5 rounded-lg bg-[var(--background)] border border-emerald-500/40 space-y-2.5">
  <div class="flex flex-wrap items-center justify-between gap-2 text-xs font-mono">
    <div class="flex items-center gap-2">
      <span class="px-2 py-0.5 rounded bg-emerald-950/70 border border-emerald-500/50 text-emerald-300 font-bold">{magic_label} · Matter-64 Container</span>
      <span class="text-sky-300">{mode_label}</span>
    </div>
    <span class="text-emerald-300">{integrity_status}</span>
  </div>
  <div class="grid grid-cols-2 md:grid-cols-4 gap-2 text-xs font-mono">
    <div class="p-2 rounded bg-[var(--card)] border border-[var(--border)]">
      <div class="text-[10px] text-[var(--muted-foreground)] uppercase">Container Magic</div>
      <div class="text-emerald-300 font-bold">{magic_label}</div>
    </div>
    <div class="p-2 rounded bg-[var(--card)] border border-[var(--border)]">
      <div class="text-[10px] text-[var(--muted-foreground)] uppercase">64-Byte Records</div>
      <div class="text-sky-300 font-bold">{verified_records}</div>
    </div>
    <div class="p-2 rounded bg-[var(--card)] border border-[var(--border)]">
      <div class="text-[10px] text-[var(--muted-foreground)] uppercase">Spatial Indexing</div>
      <div class="text-amber-300 font-bold">{mode_label}</div>
    </div>
    <div class="p-2 rounded bg-[var(--card)] border border-[var(--border)]">
      <div class="text-[10px] text-[var(--muted-foreground)] uppercase">Total Footprint</div>
      <div class="text-purple-300 font-bold">{len} B ({kb:.2} KB)</div>
    </div>
  </div>
  <details class="text-xs">
    <summary class="cursor-pointer text-[var(--muted-foreground)] hover:text-[var(--foreground)] font-mono">Inspect `.m64` 64-byte aligned header &amp; Hilbert record hex</summary>
    <pre class="mt-2 p-2.5 rounded-lg bg-[var(--card)] border border-[var(--border)] overflow-x-auto font-mono text-[11px] text-[var(--muted-foreground)] leading-relaxed">{hex_dump_fallback}</pre>
  </details>
</div>"#,
            len = bytes.len(),
            kb = bytes.len() as f64 / 1024.0,
        )
    } else if is_emf {
        let inspected = integrity::inspect_container(bytes, false);
        if !inspected.valid {
            return format!("<p>Container verification refused.</p>{}", render_fallback(safe_key, hex_dump_fallback));
        }
        let integrity_status = &inspected.status;
        let verified_records = &inspected.records;
        let field_layout = &inspected.layout;
        let header_badge = if field_layout.contains("v4") {
            "\"Q42EMF64\" (128B v4 Envelope)"
        } else {
            "\"Q42EMF64\" (64B Header)"
        };
        format!(
            r#"<div class="p-3.5 rounded-lg bg-[var(--background)] border border-sky-500/40 space-y-2.5">
  <div class="flex flex-wrap items-center justify-between gap-2 text-xs font-mono">
    <div class="flex items-center gap-2">
      <span class="px-2 py-0.5 rounded bg-sky-950/70 border border-sky-500/50 text-sky-300 font-bold">Q42EMF64 · 64-Byte Environment &amp; EM Field Container (.emf)</span>
      <span class="text-emerald-300">{field_layout}</span>
    </div>
    <span class="text-sky-300">{integrity_status}</span>
  </div>
  <div class="grid grid-cols-2 md:grid-cols-4 gap-2 text-xs font-mono">
    <div class="p-2 rounded bg-[var(--card)] border border-[var(--border)]">
      <div class="text-[10px] text-[var(--muted-foreground)] uppercase">Header Magic</div>
      <div class="text-sky-300 font-bold">{header_badge}</div>
    </div>
    <div class="p-2 rounded bg-[var(--card)] border border-[var(--border)]">
      <div class="text-[10px] text-[var(--muted-foreground)] uppercase">EmfCellRecord64 Cells</div>
      <div class="text-emerald-300 font-bold">{verified_records}</div>
    </div>
    <div class="p-2 rounded bg-[var(--card)] border border-[var(--border)]">
      <div class="text-[10px] text-[var(--muted-foreground)] uppercase">Field Modalities</div>
      <div class="text-amber-300 font-bold">Stokes Pol · Poynting · Spectral</div>
    </div>
    <div class="p-2 rounded bg-[var(--card)] border border-[var(--border)]">
      <div class="text-[10px] text-[var(--muted-foreground)] uppercase">Total Footprint</div>
      <div class="text-purple-300 font-bold">{len} B ({kb:.2} KB)</div>
    </div>
  </div>
  <details class="text-xs">
    <summary class="cursor-pointer text-[var(--muted-foreground)] hover:text-[var(--foreground)] font-mono">Inspect `.emf` (`Q42EMF64`) 64-byte cell record hex</summary>
    <pre class="mt-2 p-2.5 rounded-lg bg-[var(--card)] border border-[var(--border)] overflow-x-auto font-mono text-[11px] text-[var(--muted-foreground)] leading-relaxed">{hex_dump_fallback}</pre>
  </details>
</div>"#,
            len = bytes.len(),
            kb = bytes.len() as f64 / 1024.0,
        )
    } else {
        render_fallback(safe_key, hex_dump_fallback)
    }
}
