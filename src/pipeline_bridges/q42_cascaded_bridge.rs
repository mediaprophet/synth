// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
// Preserves moral and material interests of the author (UDHR Art. 27(2), ICESCR Art. 15(1)(c)).
// Human-rights, human-dignity, human-agency, and Permissive Commons vocabulary exclusively.

//! Self-contained Dual-Phase Cascaded `.q42` Decoding & Multi-Turn Spatial Working Memory bridge
//! for Synth agents (`NS-WP4`, Monograph §§4.1 & 4.5). Zero extra crate dependencies.

use std::collections::BTreeMap;

use qualia_core_db::{q_hash, NQuin};

pub const HARD_MAX_RAYMARCH_STEPS: u32 = 31;
pub const DEFAULT_LOOP_BOUND: u32 = 31;
const INLINE_TAG_FLOAT: u64 = 0b101u64 << 60;
const INLINE_TAG_INTEGER: u64 = 0b001u64 << 60;
const INLINE_TAG_BOOLEAN: u64 = 0b011u64 << 60;
const INLINE_VALUE_MASK: u64 = 0x0FFF_FFFF_FFFF_FFFF;

pub const P_SYNTH_FRAME: u64 = q_hash("urn:qualia:q42:mut:frame");
pub const P_SYNTH_UNIT: u64 = q_hash("urn:qualia:q42:mut:siUnit");
pub const P_SYNTH_STEPS: u64 = q_hash("urn:qualia:q42:mut:raymarchSteps");
pub const P_SYNTH_LOOP_MAX: u64 = q_hash("urn:qualia:q42:mut:loopBound");
pub const P_SYNTH_ENERGY: u64 = q_hash("urn:qualia:q42:mut:energyRatio");
pub const C_SYNTH_MUTATION: u64 = q_hash("urn:qualia:q42:plane:mutation");

#[inline(always)]
const fn seal_nquin(s: u64, p: u64, o: u64, c: u64, m: u64) -> NQuin {
    NQuin { subject: s, predicate: p, object: o, context: c, metadata: m, parity: NQuin::calculate_parity(s, p, o, c, m) }
}

#[inline(always)]
fn pack_f32(v: f32) -> u64 { INLINE_TAG_FLOAT | (v.to_bits() as u64 & INLINE_VALUE_MASK) }

/// Spatial coordinate frame tracked across Synth turns.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BridgeFrame { WorldSpace = 1, ViewSpace = 2, TangentSpace = 3, GeocentricECEF = 4 }

impl BridgeFrame {
    fn parse(raw: &str) -> Option<(Self, bool)> {
        match raw.trim() {
            "WorldSpace" => return Some((Self::WorldSpace, false)),
            "ViewSpace" => return Some((Self::ViewSpace, false)),
            "TangentSpace" => return Some((Self::TangentSpace, false)),
            "GeocentricECEF" => return Some((Self::GeocentricECEF, false)),
            _ => {}
        }
        let f = match raw.trim().to_ascii_lowercase().as_str() {
            "world" | "world_space" => Self::WorldSpace,
            "view" | "view_space" | "camera" => Self::ViewSpace,
            "tangent" | "tangent_space" => Self::TangentSpace,
            "ecef" | "geocentric" => Self::GeocentricECEF,
            _ => return None,
        };
        Some((f, true))
    }
}

/// Compact 9-basis SI unit exponent tag `[m, kg, s, A, K, mol, cd, sr, nm]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BridgeSiUnit(pub [i8; 9]);

impl BridgeSiUnit {
    pub const DIMENSIONLESS: Self = Self([0, 0, 0, 0, 0, 0, 0, 0, 0]);
    pub const VELOCITY: Self = Self([1, 0, -1, 0, 0, 0, 0, 0, 0]);
    pub const IRRADIANCE: Self = Self([0, 1, -3, 0, 0, 0, 0, 0, 0]);
    pub const RADIANCE: Self = Self([0, 1, -3, 0, 0, 0, 0, -1, 0]);
    pub const SPECTRAL_RADIANCE: Self = Self([0, 1, -3, 0, 0, 0, 0, -1, -1]);

    fn parse(raw: &str) -> Option<(Self, bool)> {
        match raw.trim() {
            "1" => return Some((Self::DIMENSIONLESS, false)),
            "m.s-1" => return Some((Self::VELOCITY, false)),
            "W.m-2" => return Some((Self::IRRADIANCE, false)),
            "W.sr-1.m-2" => return Some((Self::RADIANCE, false)),
            "W.sr-1.m-2.nm-1" => return Some((Self::SPECTRAL_RADIANCE, false)),
            _ => {}
        }
        let u = match raw.trim().to_ascii_lowercase().as_str() {
            "scalar" | "dimensionless" => Self::DIMENSIONLESS,
            "velocity" | "m/s" => Self::VELOCITY,
            "irradiance" | "heat_flux" => Self::IRRADIANCE,
            "radiance" => Self::RADIANCE,
            "spectral_radiance" => Self::SPECTRAL_RADIANCE,
            _ => return None,
        };
        Some((u, true))
    }

    fn pack(self) -> u64 {
        let mut p = 0u64;
        for (i, e) in self.0.iter().enumerate() { p |= ((*e as u8 & 0x3F) as u64) << (i * 6); }
        INLINE_TAG_INTEGER | p
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BridgeRepairAction {
    NormalizedFrameAlias(BridgeFrame),
    NormalizedUnitAlias(BridgeSiUnit),
    ClampedRaymarchSteps { from: u32, to: u32 },
    FilledDefaultLoopBound(u32),
    FilledDefaultConservation,
    FilledDefaultDepthRead,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BridgeViolation {
    SiUnitMismatch { lhs: BridgeSiUnit, rhs: BridgeSiUnit },
    FrameMismatch { src: BridgeFrame, dst: BridgeFrame },
    ConservationViolation(String),
    MembraneEscape(String),
    ParityMismatch { expected: u64, declared: u64 },
    SyntaxError(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct BridgeDecodeOutcome {
    pub untouched_subgraphs: Vec<String>,
    pub repaired_subgraphs: Vec<(String, Vec<BridgeRepairAction>)>,
    pub rejected_subgraphs: Vec<(String, Vec<BridgeViolation>)>,
    pub repair_invocations: usize,
    pub full_graph_redecoded: bool,
    pub nquins: Vec<NQuin>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SynthEntityRecord {
    pub subject_hash: u64,
    pub frame: BridgeFrame,
    pub unit: BridgeSiUnit,
    pub energy_ratio: f32,
    pub turn_revision: u64,
}

/// Deterministic `BTreeMap` working-memory store preventing multi-turn frame/unit drift.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SynthWorkingMemory {
    entities: BTreeMap<u64, SynthEntityRecord>,
    last_turn: u64,
}

impl SynthWorkingMemory {
    pub fn new() -> Self { Self::default() }
    pub fn entity(&self, id: &str) -> Option<SynthEntityRecord> { self.entities.get(&q_hash(id)).copied() }
    pub fn len(&self) -> usize { self.entities.len() }
    pub fn is_empty(&self) -> bool { self.entities.is_empty() }

    /// Decode a `.q42` mutation draft and commit entity invariants atomically for `turn`.
    pub fn apply_turn_draft(&mut self, turn: u64, draft: &str) -> Result<BridgeDecodeOutcome, String> {
        if turn < self.last_turn {
            return Err(format!("stale turn {turn} < current {}", self.last_turn));
        }
        let outcome = decode_q42_cascaded(draft);
        if !outcome.rejected_subgraphs.is_empty() {
            return Err(format!("cascaded decode rejected {} sub-graph(s)", outcome.rejected_subgraphs.len()));
        }
        let mut staged = self.clone();
        let mut grouped: BTreeMap<u64, (Option<BridgeFrame>, Option<BridgeSiUnit>, Option<f32>)> = BTreeMap::new();
        for q in &outcome.nquins {
            if !q.verify_ecc_parity() { return Err("emitted NQuin failed 5-field XOR parity".to_string()); }
            let e = grouped.entry(q.subject).or_default();
            if q.predicate == P_SYNTH_FRAME {
                e.0 = match q.object & 0xF {
                    1 => Some(BridgeFrame::WorldSpace),
                    2 => Some(BridgeFrame::ViewSpace),
                    3 => Some(BridgeFrame::TangentSpace),
                    4 => Some(BridgeFrame::GeocentricECEF),
                    _ => None,
                };
            } else if q.predicate == P_SYNTH_UNIT {
                let (mut exps, payload) = ([0i8; 9], q.object & INLINE_VALUE_MASK);
                for (i, slot) in exps.iter_mut().enumerate() {
                    let r = ((payload >> (i * 6)) & 0x3F) as u8 as i8;
                    *slot = (r << 2) >> 2;
                }
                e.1 = Some(BridgeSiUnit(exps));
            } else if q.predicate == P_SYNTH_ENERGY {
                e.2 = Some(f32::from_bits((q.object & INLINE_VALUE_MASK) as u32));
            }
        }
        for (subject, (frame, unit, energy)) in grouped {
            if let Some(prev) = staged.entities.get(&subject) {
                if frame.is_some_and(|f| f != prev.frame) {
                    return Err(format!("multi-turn frame mismatch for subject {subject:#x}"));
                }
                if unit.is_some_and(|u| u != prev.unit) {
                    return Err(format!("multi-turn SI unit mismatch for subject {subject:#x}"));
                }
                staged.entities.insert(subject, SynthEntityRecord {
                    subject_hash: subject,
                    frame: frame.unwrap_or(prev.frame),
                    unit: unit.unwrap_or(prev.unit),
                    energy_ratio: energy.unwrap_or(prev.energy_ratio),
                    turn_revision: turn,
                });
            } else {
                staged.entities.insert(subject, SynthEntityRecord {
                    subject_hash: subject,
                    frame: frame.unwrap_or(BridgeFrame::WorldSpace),
                    unit: unit.unwrap_or(BridgeSiUnit::DIMENSIONLESS),
                    energy_ratio: energy.unwrap_or(1.0),
                    turn_revision: turn,
                });
            }
        }
        staged.last_turn = turn;
        *self = staged;
        Ok(outcome)
    }
}

/// Execute Dual-Phase Cascaded `.q42` decoding inside Synth without re-decoding valid siblings.
pub fn decode_q42_cascaded(draft: &str) -> BridgeDecodeOutcome {
    let (mut untouched, mut repaired, mut rejected, mut nquins) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for raw in draft.lines() {
        let line = raw.trim().trim_end_matches(';').trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") { continue; }
        let mut toks = line.split_whitespace();
        let (Some(dir), Some(id)) = (toks.next(), toks.next()) else {
            rejected.push(("unknown".to_string(), vec![BridgeViolation::SyntaxError(line.to_string())]));
            continue;
        };
        let (mut actions, mut violations, mut emitted, s) = (Vec::new(), Vec::new(), Vec::new(), q_hash(id));
        match dir {
            "@node" => decode_node_line(s, toks, &mut actions, &mut violations, &mut emitted),
            "@bind" => decode_bind_line(s, toks, &mut violations, &mut emitted),
            "@set" => decode_set_line(s, toks, &mut violations, &mut emitted),
            "@nquin" => decode_nquin_line(s, toks, &mut violations, &mut emitted),
            other => violations.push(BridgeViolation::SyntaxError(format!("unknown directive '{other}'"))),
        }
        if !violations.is_empty() {
            rejected.push((id.to_string(), violations));
        } else if !actions.is_empty() {
            repaired.push((id.to_string(), actions));
            nquins.extend(emitted);
        } else {
            untouched.push(id.to_string());
            nquins.extend(emitted);
        }
    }
    let repair_invocations = repaired.len() + rejected.len();
    BridgeDecodeOutcome {
        untouched_subgraphs: untouched, repaired_subgraphs: repaired, rejected_subgraphs: rejected,
        repair_invocations, full_graph_redecoded: false, nquins,
    }
}

fn decode_node_line<'a>(s: u64, toks: impl Iterator<Item = &'a str>, actions: &mut Vec<BridgeRepairAction>, violations: &mut Vec<BridgeViolation>, emitted: &mut Vec<NQuin>) {
    let (mut frame, mut unit, mut steps, mut loop_max) = (None, None, None, None);
    let (mut depth_read, mut conserve, mut energy) = (None, None, None);
    for kv in toks {
        let Some((k, v)) = kv.split_once('=') else { violations.push(BridgeViolation::SyntaxError(format!("bad '{kv}'"))); continue; };
        match k {
            "frame" => match BridgeFrame::parse(v) {
                Some((f, alias)) => { frame = Some(f); if alias { actions.push(BridgeRepairAction::NormalizedFrameAlias(f)); } }
                None => violations.push(BridgeViolation::SyntaxError(format!("unknown frame '{v}'"))),
            },
            "unit" => match BridgeSiUnit::parse(v) {
                Some((u, alias)) => { unit = Some(u); if alias { actions.push(BridgeRepairAction::NormalizedUnitAlias(u)); } }
                None => violations.push(BridgeViolation::SyntaxError(format!("unknown unit '{v}'"))),
            },
            "steps" => match v.parse::<u32>() {
                Ok(n) if n > HARD_MAX_RAYMARCH_STEPS => { actions.push(BridgeRepairAction::ClampedRaymarchSteps { from: n, to: HARD_MAX_RAYMARCH_STEPS }); steps = Some(HARD_MAX_RAYMARCH_STEPS); }
                Ok(n) => steps = Some(n),
                Err(_) => violations.push(BridgeViolation::SyntaxError(format!("bad steps '{v}'"))),
            },
            "loop_max" => match v.parse::<u32>() {
                Ok(0) => violations.push(BridgeViolation::MembraneEscape("loop_max=0".into())),
                Ok(n) => loop_max = Some(n),
                Err(_) => violations.push(BridgeViolation::SyntaxError(format!("bad loop_max '{v}'"))),
            },
            "depth_read" => match v {
                "false" => depth_read = Some(false),
                "true" => violations.push(BridgeViolation::MembraneEscape("forbidden scene depth read".into())),
                _ => violations.push(BridgeViolation::SyntaxError(format!("bad depth_read '{v}'"))),
            },
            "conserve" => match v {
                "true" => conserve = Some(true),
                "false" => violations.push(BridgeViolation::ConservationViolation("conserve=false".into())),
                _ => violations.push(BridgeViolation::SyntaxError(format!("bad conserve '{v}'"))),
            },
            "energy_ratio" => match v.parse::<f32>() {
                Ok(e) if e.is_finite() && (0.0..=1.0).contains(&e) => energy = Some(e),
                _ => violations.push(BridgeViolation::ConservationViolation(format!("energy_ratio={v}"))),
            },
            _ => {}
        }
    }
    if loop_max.is_none() { actions.push(BridgeRepairAction::FilledDefaultLoopBound(DEFAULT_LOOP_BOUND)); loop_max = Some(DEFAULT_LOOP_BOUND); }
    if depth_read.is_none() { actions.push(BridgeRepairAction::FilledDefaultDepthRead); }
    if conserve.is_none() { actions.push(BridgeRepairAction::FilledDefaultConservation); }
    if violations.is_empty() {
        if let Some(f) = frame { emitted.push(seal_nquin(s, P_SYNTH_FRAME, INLINE_TAG_INTEGER | f as u64, C_SYNTH_MUTATION, 0)); }
        if let Some(u) = unit { emitted.push(seal_nquin(s, P_SYNTH_UNIT, u.pack(), C_SYNTH_MUTATION, 0)); }
        if let Some(st) = steps { emitted.push(seal_nquin(s, P_SYNTH_STEPS, INLINE_TAG_INTEGER | st as u64, C_SYNTH_MUTATION, 0)); }
        if let Some(lm) = loop_max { emitted.push(seal_nquin(s, P_SYNTH_LOOP_MAX, INLINE_TAG_INTEGER | lm as u64, C_SYNTH_MUTATION, 0)); }
        if let Some(er) = energy { emitted.push(seal_nquin(s, P_SYNTH_ENERGY, pack_f32(er), C_SYNTH_MUTATION, 0)); }
        emitted.push(seal_nquin(s, q_hash("urn:qualia:q42:mut:conserve"), INLINE_TAG_BOOLEAN | 1, C_SYNTH_MUTATION, 0));
    }
}

fn decode_bind_line<'a>(s: u64, toks: impl Iterator<Item = &'a str>, violations: &mut Vec<BridgeViolation>, emitted: &mut Vec<NQuin>) {
    let (mut sf, mut df, mut su, mut du, mut has_tx) = (None, None, None, None, false);
    for kv in toks {
        if let Some((k, v)) = kv.split_once('=') {
            match k {
                "src_frame" => sf = BridgeFrame::parse(v).map(|x| x.0),
                "dst_frame" => df = BridgeFrame::parse(v).map(|x| x.0),
                "src_unit" => su = BridgeSiUnit::parse(v).map(|x| x.0),
                "dst_unit" => du = BridgeSiUnit::parse(v).map(|x| x.0),
                "transform" => has_tx = !v.is_empty(),
                _ => {}
            }
        }
    }
    if let (Some(a), Some(b)) = (sf, df) { if a != b && !has_tx { violations.push(BridgeViolation::FrameMismatch { src: a, dst: b }); } }
    if let (Some(a), Some(b)) = (su, du) { if a != b { violations.push(BridgeViolation::SiUnitMismatch { lhs: a, rhs: b }); } }
    if violations.is_empty() { emitted.push(seal_nquin(s, q_hash("urn:qualia:q42:bind:valid"), INLINE_TAG_BOOLEAN | 1, C_SYNTH_MUTATION, 0)); }
}

fn decode_set_line<'a>(s: u64, toks: impl Iterator<Item = &'a str>, violations: &mut Vec<BridgeViolation>, emitted: &mut Vec<NQuin>) {
    for kv in toks {
        match kv.split_once('=').and_then(|(k, v)| v.parse::<f32>().ok().map(|f| (k, f))) {
            Some((k, f)) if f.is_finite() => {
                if (k.contains("rough") || k.contains("metal") || k.contains("moisture") || k.contains("coat")) && !(0.0..=1.0).contains(&f) {
                    violations.push(BridgeViolation::ConservationViolation(format!("{k}={f}")));
                } else {
                    emitted.push(seal_nquin(s, q_hash(&format!("urn:qualia:q42:mut:param:{k}")), pack_f32(f), C_SYNTH_MUTATION, 0));
                }
            }
            _ => violations.push(BridgeViolation::SyntaxError(format!("bad @set '{kv}'"))),
        }
    }
}

fn decode_nquin_line<'a>(s: u64, mut toks: impl Iterator<Item = &'a str>, violations: &mut Vec<BridgeViolation>, emitted: &mut Vec<NQuin>) {
    let (Some(p_tok), Some(o_tok)) = (toks.next(), toks.next()) else {
        violations.push(BridgeViolation::SyntaxError("@nquin requires p o".into())); return;
    };
    let q = seal_nquin(s, q_hash(p_tok), q_hash(o_tok), C_SYNTH_MUTATION, 0);
    for kv in toks {
        if let Some(("parity", raw)) = kv.split_once('=') {
            let parsed = raw.strip_prefix("0x").and_then(|h| u64::from_str_radix(h, 16).ok()).or_else(|| raw.parse::<u64>().ok());
            match parsed {
                Some(decl) if decl == q.parity => {}
                Some(decl) => violations.push(BridgeViolation::ParityMismatch { expected: q.parity, declared: decl }),
                None => violations.push(BridgeViolation::SyntaxError(format!("bad parity '{raw}'"))),
            }
        }
    }
    if violations.is_empty() { emitted.push(q); }
}

/// Deterministic BPE-approximate token count matching `qualia-core-db::inference::cascaded_q42_decode`.
pub fn estimate_token_count(source: &str) -> usize {
    let (b, mut i, mut count) = (source.as_bytes(), 0usize, 0usize);
    while i < b.len() {
        if b[i].is_ascii_whitespace() { i += 1; continue; }
        if b[i] == b'/' && i + 1 < b.len() && b[i + 1] == b'/' {
            while i < b.len() && b[i] != b'\n' { i += 1; }
            continue;
        }
        if b[i].is_ascii_alphabetic() {
            let start = i; i += 1;
            while i < b.len() && b[i].is_ascii_alphanumeric() && !(b[i].is_ascii_uppercase() && b[i - 1].is_ascii_lowercase()) { i += 1; }
            count += (i - start + 7) / 8; continue;
        }
        if b[i].is_ascii_digit() {
            let start = i; i += 1;
            while i < b.len() && (b[i].is_ascii_digit() || matches!(b[i], b'.' | b'u' | b'f' | b'x' | b'e' | b'E')) { i += 1; }
            count += (i - start + 3) / 4; continue;
        }
        count += 1; i += 1;
    }
    count
}

pub fn token_compression_ratio(raw_wgsl: &str, q42_mutation: &str) -> f64 {
    let q = estimate_token_count(q42_mutation);
    if q == 0 { 0.0 } else { estimate_token_count(raw_wgsl) as f64 / q as f64 }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FLUID_WGSL_FIXTURE: &str = r#"
struct FluidParams { dt: f32, viscosity: f32, gravity: f32, grid_w: u32, grid_h: u32, _p0: u32, _p1: u32, _p2: u32 };
@group(0) @binding(0) var<uniform> p: FluidParams;
@group(0) @binding(1) var<storage, read> vel_in: array<vec2<f32>>;
@group(0) @binding(2) var<storage, read> height_in: array<f32>;
@group(0) @binding(3) var<storage, read_write> vel_out: array<vec2<f32>>;
@compute @workgroup_size(8, 8, 1)
fn step_fluid(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= p.grid_w || gid.y >= p.grid_h) { return; }
    let idx = gid.y * p.grid_w + gid.x;
    let xm = select(gid.x - 1u, 0u, gid.x == 0u);
    let xp = min(gid.x + 1u, p.grid_w - 1u);
    let ym = select(gid.y - 1u, 0u, gid.y == 0u);
    let yp = min(gid.y + 1u, p.grid_h - 1u);
    let h_l = height_in[gid.y * p.grid_w + xm];
    let h_r = height_in[gid.y * p.grid_w + xp];
    let h_d = height_in[ym * p.grid_w + gid.x];
    let h_u = height_in[yp * p.grid_w + gid.x];
    let grad = vec2<f32>((h_r - h_l) * 0.5, (h_u - h_d) * 0.5);
    let v = vel_in[idx];
    let v_next = (v - grad * (p.gravity * p.dt)) * (1.0 - p.viscosity * p.dt);
    vel_out[idx] = clamp(v_next, vec2<f32>(-12.0), vec2<f32>(12.0));
}
"#;

    #[test]
    fn cascaded_decode_isolates_repair_and_fails_closed() {
        let draft = "\
@node sky frame=WorldSpace unit=W.sr-1.m-2.nm-1 steps=16 loop_max=31 depth_read=false conserve=true
@node mist frame=world unit=spectral_radiance steps=48
@set rock rough=0.35 moisture=0.82
";
        let res = decode_q42_cascaded(draft);
        assert!(!res.full_graph_redecoded);
        assert_eq!(res.untouched_subgraphs, vec!["sky", "rock"]);
        assert_eq!(res.repaired_subgraphs.len(), 1);
        assert_eq!(res.repaired_subgraphs[0].0, "mist");
        assert_eq!(res.repair_invocations, 1);
        assert!(res.rejected_subgraphs.is_empty());
        assert!(res.nquins.iter().all(|q| q.verify_ecc_parity()));

        let rej = decode_q42_cascaded("@bind x src_frame=WorldSpace dst_frame=ViewSpace src_unit=W.m-2 dst_unit=1");
        assert_eq!(rej.rejected_subgraphs.len(), 1);
        assert_eq!(rej.rejected_subgraphs[0].1.len(), 2);

        let bad_parity = decode_q42_cascaded("@nquin e1 p1 o1 parity=0xdead");
        assert!(matches!(bad_parity.rejected_subgraphs[0].1[0], BridgeViolation::ParityMismatch { .. }));
    }

    #[test]
    fn multi_turn_working_memory_prevents_frame_drift_and_achieves_10x_compression() {
        let mut mem = SynthWorkingMemory::new();
        let t1 = "@node river frame=WorldSpace unit=m.s-1 loop_max=31 depth_read=false conserve=true energy_ratio=0.95";
        mem.apply_turn_draft(1, t1).expect("turn 1");
        assert_eq!(mem.entity("river").unwrap().frame, BridgeFrame::WorldSpace);
        assert!(mem.apply_turn_draft(2, "@node river frame=ViewSpace unit=m.s-1 loop_max=31 depth_read=false conserve=true").is_err());
        assert_eq!(mem.entity("river").unwrap().turn_revision, 1);

        let ratio = token_compression_ratio(FLUID_WGSL_FIXTURE, "@node river frame=WorldSpace unit=m.s-1 steps=16 loop_max=31 depth_read=false conserve=true");
        assert!(ratio >= 10.0, "expected >= 10x compression, got {ratio:.2}x");
    }
}
