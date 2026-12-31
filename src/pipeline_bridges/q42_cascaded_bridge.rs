// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
// Preserves moral and material interests of the author (UDHR Art. 27(2), ICESCR Art. 15(1)(c)).
// Human-rights, human-dignity, human-agency, and Permissive Commons vocabulary exclusively.

//! Self-contained Dual-Phase Cascaded `.q42` Decoding & Multi-Turn Spatial Working Memory bridge
//! for Synth agents (`NS-WP4`, Monograph §§4.1 & 4.5). Zero extra crate dependencies.

use std::collections::BTreeMap;
use qualia_core_db::{q_hash, NQuin};
pub const HARD_MAX_RAYMARCH_STEPS: u32 = 31;
pub const DEFAULT_LOOP_BOUND: u32 = 31;
pub const HARD_MAX_LOOP_BOUND: u32 = 256;
const MSB_FLAG: u64 = 1u64 << 63; const INLINE_TAG_MASK: u64 = 0b111u64 << 60;
const INLINE_TAG_INTEGER: u64 = 0b001u64 << 60; const INLINE_TAG_BOOLEAN: u64 = 0b011u64 << 60;
const INLINE_TAG_FLOAT: u64 = 0b101u64 << 60; const INLINE_VALUE_MASK: u64 = 0x0FFF_FFFF_FFFF_FFFF;
pub const P_SYNTH_FRAME: u64 = q_hash("urn:qualia:q42:mut:frame"); pub const P_SYNTH_UNIT: u64 = q_hash("urn:qualia:q42:mut:siUnit");
pub const P_SYNTH_STEPS: u64 = q_hash("urn:qualia:q42:mut:raymarchSteps"); pub const P_SYNTH_LOOP_MAX: u64 = q_hash("urn:qualia:q42:mut:loopBound");
pub const P_SYNTH_ENERGY: u64 = q_hash("urn:qualia:q42:mut:energyRatio"); pub const C_SYNTH_MUTATION: u64 = q_hash("urn:qualia:q42:plane:mutation");

#[inline(always)]
const fn seal_nquin(s: u64, p: u64, o: u64, c: u64, m: u64) -> NQuin {
    NQuin { subject: s, predicate: p, object: o, context: c, metadata: m, parity: NQuin::calculate_parity(s, p, o, c, m) }
}
#[inline(always)]
fn pack_f32(v: f32) -> u64 { INLINE_TAG_FLOAT | (v.to_bits() as u64 & INLINE_VALUE_MASK) }

fn parse_u64_hex_or_dec(raw: &str) -> Option<u64> {
    if let Some(hex) = raw.strip_prefix("0x").or_else(|| raw.strip_prefix("0X")) {
        (!hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit())).then(|| u64::from_str_radix(hex, 16).ok()).flatten()
    } else if !raw.is_empty() && raw.bytes().all(|b| b.is_ascii_digit()) { raw.parse::<u64>().ok() } else { None }
}

fn param_is_valid(key: &str, val: f32) -> bool {
    if !val.is_finite() { return false; }
    let k = key.to_ascii_lowercase();
    if k == "ior" || k.ends_with(".ior") || k.ends_with("_ior") { (1.0..=5.0).contains(&val) }
    else if k.contains("rough") || k.contains("metal") || k.contains("moisture") || k.contains("albedo") || k.contains("coat") { (0.0..=1.0).contains(&val) }
    else if k == "temp" || k.contains("temperature") || k.ends_with("_k") { val >= 0.0 }
    else if k == "dt" || k.contains("visc") || k.contains("density") { val > 0.0 }
    else { true }
}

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
    fn decode_obj(raw: u64) -> Option<Self> {
        if (raw & MSB_FLAG) != 0 || (raw & INLINE_TAG_MASK) != INLINE_TAG_INTEGER { return None; }
        match raw & INLINE_VALUE_MASK {
            1 => Some(Self::WorldSpace), 2 => Some(Self::ViewSpace),
            3 => Some(Self::TangentSpace), 4 => Some(Self::GeocentricECEF), _ => None,
        }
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
    fn unpack_obj(raw: u64) -> Option<Self> {
        const USED: u64 = (1u64 << 54) - 1;
        if (raw & MSB_FLAG) != 0 || (raw & INLINE_TAG_MASK) != INLINE_TAG_INTEGER { return None; }
        let payload = raw & INLINE_VALUE_MASK;
        if (payload & !USED) != 0 { return None; }
        let mut exps = [0i8; 9];
        for (i, slot) in exps.iter_mut().enumerate() {
            let r = ((payload >> (i * 6)) & 0x3F) as u8 as i8;
            *slot = (r << 2) >> 2;
        }
        Some(Self(exps))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BridgeRepairAction {
    NormalizedFrameAlias(BridgeFrame),
    NormalizedUnitAlias(BridgeSiUnit),
    ClampedRaymarchSteps { from: u32, to: u32 },
    ClampedLoopBound { from: u32, to: u32 },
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
pub struct SynthEntityRecord { pub subject_hash: u64, pub frame: BridgeFrame, pub unit: BridgeSiUnit, pub energy_ratio: f32, pub turn_revision: u64 }
/// Deterministic `BTreeMap` working-memory store preventing multi-turn frame/unit drift.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SynthWorkingMemory { entities: BTreeMap<u64, SynthEntityRecord>, last_turn: u64 }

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
                let f = BridgeFrame::decode_obj(q.object).ok_or_else(|| format!("invalid frame encoding for {:#x}", q.subject))?;
                if e.0.is_some_and(|prev| prev != f) { return Err(format!("intra-turn frame conflict for {:#x}", q.subject)); }
                e.0 = Some(f);
            } else if q.predicate == P_SYNTH_UNIT {
                let u = BridgeSiUnit::unpack_obj(q.object).ok_or_else(|| format!("invalid SI unit encoding for {:#x}", q.subject))?;
                if e.1.is_some_and(|prev| prev != u) { return Err(format!("intra-turn SI unit conflict for {:#x}", q.subject)); }
                e.1 = Some(u);
            } else if q.predicate == P_SYNTH_ENERGY {
                if (q.object & MSB_FLAG) != 0 || (q.object & INLINE_TAG_MASK) != INLINE_TAG_FLOAT || (q.object & INLINE_VALUE_MASK) > u32::MAX as u64 {
                    return Err(format!("invalid energyRatio float encoding for {:#x}", q.subject));
                }
                let er = f32::from_bits((q.object & INLINE_VALUE_MASK) as u32);
                if !er.is_finite() || !(0.0..=1.0).contains(&er) { return Err(format!("energyRatio {er} out of [0, 1] for {:#x}", q.subject)); }
                e.2 = Some(er);
            }
        }
        for (subject, (frame, unit, energy)) in grouped {
            if let Some(prev) = staged.entities.get(&subject) {
                if frame.is_some_and(|f| f != prev.frame) { return Err(format!("multi-turn frame mismatch for subject {subject:#x}")); }
                if unit.is_some_and(|u| u != prev.unit) { return Err(format!("multi-turn SI unit mismatch for subject {subject:#x}")); }
                staged.entities.insert(subject, SynthEntityRecord {
                    subject_hash: subject, frame: frame.unwrap_or(prev.frame),
                    unit: unit.unwrap_or(prev.unit), energy_ratio: energy.unwrap_or(prev.energy_ratio), turn_revision: turn,
                });
            } else {
                staged.entities.insert(subject, SynthEntityRecord {
                    subject_hash: subject, frame: frame.unwrap_or(BridgeFrame::WorldSpace),
                    unit: unit.unwrap_or(BridgeSiUnit::DIMENSIONLESS), energy_ratio: energy.unwrap_or(1.0), turn_revision: turn,
                });
            }
        }
        staged.last_turn = turn;
        *self = staged;
        Ok(outcome)
    }
}

struct SubGroup { id: String, actions: Vec<BridgeRepairAction>, violations: Vec<BridgeViolation>, emitted: Vec<NQuin> }

/// Execute Dual-Phase Cascaded `.q42` decoding inside Synth, grouping statements sharing an `id`
/// into one sub-graph without re-decoding valid siblings.
pub fn decode_q42_cascaded(draft: &str) -> BridgeDecodeOutcome {
    let mut groups: Vec<SubGroup> = Vec::new();
    for raw in draft.lines() {
        let line = raw.trim().trim_end_matches(';').trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") { continue; }
        let mut toks = line.split_whitespace();
        let (Some(dir), Some(id)) = (toks.next(), toks.next()) else {
            groups.push(SubGroup { id: "unknown".into(), actions: vec![], violations: vec![BridgeViolation::SyntaxError(line.into())], emitted: vec![] });
            continue;
        };
        let pos = match groups.iter().position(|g| g.id == id) {
            Some(p) => p,
            None => { groups.push(SubGroup { id: id.into(), actions: vec![], violations: vec![], emitted: vec![] }); groups.len() - 1 }
        };
        let g = &mut groups[pos];
        let s = q_hash(id);
        match dir {
            "@node" => decode_node_line(s, toks, &mut g.actions, &mut g.violations, &mut g.emitted),
            "@bind" => decode_bind_line(s, toks, &mut g.actions, &mut g.violations, &mut g.emitted),
            "@set" => decode_set_line(s, toks, &mut g.violations, &mut g.emitted),
            "@nquin" => decode_nquin_line(s, toks, &mut g.violations, &mut g.emitted),
            other => g.violations.push(BridgeViolation::SyntaxError(format!("unknown directive '{other}'"))),
        }
    }
    let (mut untouched, mut repaired, mut rejected, mut nquins) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for g in groups {
        if !g.violations.is_empty() { rejected.push((g.id, g.violations)); }
        else if !g.actions.is_empty() { repaired.push((g.id, g.actions)); nquins.extend(g.emitted); }
        else { untouched.push(g.id); nquins.extend(g.emitted); }
    }
    let repair_invocations = repaired.len() + rejected.len();
    BridgeDecodeOutcome { untouched_subgraphs: untouched, repaired_subgraphs: repaired, rejected_subgraphs: rejected, repair_invocations, full_graph_redecoded: false, nquins }
}

fn decode_node_line<'a>(s: u64, toks: impl Iterator<Item = &'a str>, actions: &mut Vec<BridgeRepairAction>, violations: &mut Vec<BridgeViolation>, emitted: &mut Vec<NQuin>) {
    let (mut frame, mut unit, mut steps, mut loop_max) = (None, None, None, None);
    let (mut depth_read, mut conserve, mut energy) = (None, None, None);
    for kv in toks {
        let Some((k, v)) = kv.split_once('=') else { violations.push(BridgeViolation::SyntaxError(format!("bad '{kv}'"))); continue; };
        match k {
            "target" if !v.is_empty() => {}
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
                Ok(n) if n > HARD_MAX_LOOP_BOUND => { actions.push(BridgeRepairAction::ClampedLoopBound { from: n, to: HARD_MAX_LOOP_BOUND }); loop_max = Some(HARD_MAX_LOOP_BOUND); }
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
            other => violations.push(BridgeViolation::SyntaxError(format!("unknown @node field '{other}'"))),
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

fn decode_bind_line<'a>(s: u64, toks: impl Iterator<Item = &'a str>, actions: &mut Vec<BridgeRepairAction>, violations: &mut Vec<BridgeViolation>, emitted: &mut Vec<NQuin>) {
    let (mut sf, mut df, mut su, mut du, mut tx) = (None, None, None, None, None::<&str>);
    for kv in toks {
        let Some((k, v)) = kv.split_once('=') else { violations.push(BridgeViolation::SyntaxError(format!("bad '{kv}'"))); continue; };
        match k {
            "src" | "dst" if !v.is_empty() => {}
            "op" if matches!(v, "pass" | "copy" | "add" | "sub" | "mul" | "div") => {}
            "frame" => match BridgeFrame::parse(v) {
                Some((f, a)) => { sf = Some(f); df = Some(f); if a { actions.push(BridgeRepairAction::NormalizedFrameAlias(f)); } }
                None => violations.push(BridgeViolation::SyntaxError(format!("unknown frame '{v}'"))),
            },
            "src_frame" => match BridgeFrame::parse(v) {
                Some((f, a)) => { sf = Some(f); if a { actions.push(BridgeRepairAction::NormalizedFrameAlias(f)); } }
                None => violations.push(BridgeViolation::SyntaxError(format!("unknown src_frame '{v}'"))),
            },
            "dst_frame" => match BridgeFrame::parse(v) {
                Some((f, a)) => { df = Some(f); if a { actions.push(BridgeRepairAction::NormalizedFrameAlias(f)); } }
                None => violations.push(BridgeViolation::SyntaxError(format!("unknown dst_frame '{v}'"))),
            },
            "unit" => match BridgeSiUnit::parse(v) {
                Some((u, a)) => { su = Some(u); du = Some(u); if a { actions.push(BridgeRepairAction::NormalizedUnitAlias(u)); } }
                None => violations.push(BridgeViolation::SyntaxError(format!("unknown unit '{v}'"))),
            },
            "src_unit" => match BridgeSiUnit::parse(v) {
                Some((u, a)) => { su = Some(u); if a { actions.push(BridgeRepairAction::NormalizedUnitAlias(u)); } }
                None => violations.push(BridgeViolation::SyntaxError(format!("unknown src_unit '{v}'"))),
            },
            "dst_unit" => match BridgeSiUnit::parse(v) {
                Some((u, a)) => { du = Some(u); if a { actions.push(BridgeRepairAction::NormalizedUnitAlias(u)); } }
                None => violations.push(BridgeViolation::SyntaxError(format!("unknown dst_unit '{v}'"))),
            },
            "transform" => tx = Some(v),
            other => violations.push(BridgeViolation::SyntaxError(format!("unknown @bind field '{other}'"))),
        }
    }
    if let (Some(a), Some(b)) = (sf, df) {
        if a != b && tx.map_or(true, |t| t.trim().is_empty()) { violations.push(BridgeViolation::FrameMismatch { src: a, dst: b }); }
    }
    if let (Some(a), Some(b)) = (su, du) { if a != b { violations.push(BridgeViolation::SiUnitMismatch { lhs: a, rhs: b }); } }
    if violations.is_empty() { emitted.push(seal_nquin(s, q_hash("urn:qualia:q42:bind:valid"), INLINE_TAG_BOOLEAN | 1, C_SYNTH_MUTATION, 0)); }
}

fn decode_set_line<'a>(s: u64, toks: impl Iterator<Item = &'a str>, violations: &mut Vec<BridgeViolation>, emitted: &mut Vec<NQuin>) {
    for kv in toks {
        match kv.split_once('=').and_then(|(k, v)| v.parse::<f32>().ok().map(|f| (k, f))) {
            Some((k, f)) if param_is_valid(k, f) => emitted.push(seal_nquin(s, q_hash(&format!("urn:qualia:q42:mut:param:{k}")), pack_f32(f), C_SYNTH_MUTATION, 0)),
            Some((k, f)) => violations.push(BridgeViolation::ConservationViolation(format!("{k}={f}"))),
            None => violations.push(BridgeViolation::SyntaxError(format!("bad @set '{kv}'"))),
        }
    }
}

fn parse_id_or_hex(raw: &str) -> Option<u64> {
    if raw.starts_with("0x") || raw.starts_with("0X") { parse_u64_hex_or_dec(raw) }
    else { Some(parse_u64_hex_or_dec(raw).unwrap_or_else(|| q_hash(raw))) }
}

fn decode_nquin_line<'a>(s: u64, mut toks: impl Iterator<Item = &'a str>, violations: &mut Vec<BridgeViolation>, emitted: &mut Vec<NQuin>) {
    let (Some(p_tok), Some(o_tok)) = (toks.next(), toks.next()) else {
        violations.push(BridgeViolation::SyntaxError("@nquin requires p o".into())); return;
    };
    let (Some(p), Some(o)) = (parse_id_or_hex(p_tok), parse_id_or_hex(o_tok)) else {
        violations.push(BridgeViolation::SyntaxError("invalid hex @nquin token".into())); return;
    };
    let (mut ctx, mut meta, mut declared) = (C_SYNTH_MUTATION, 0u64, None);
    for kv in toks {
        let Some((k, v)) = kv.split_once('=') else { violations.push(BridgeViolation::SyntaxError(format!("bad modifier '{kv}'"))); continue; };
        match k {
            "ctx" => match parse_id_or_hex(v) { Some(c) => ctx = c, None => violations.push(BridgeViolation::SyntaxError(format!("bad ctx '{v}'"))) },
            "meta" | "clock" => match parse_u64_hex_or_dec(v) { Some(m) => meta = m, None => violations.push(BridgeViolation::SyntaxError(format!("bad meta '{v}'"))) },
            "parity" => match parse_u64_hex_or_dec(v) { Some(d) => declared = Some(d), None => violations.push(BridgeViolation::SyntaxError(format!("bad parity '{v}'"))) },
            other => violations.push(BridgeViolation::SyntaxError(format!("unknown @nquin modifier '{other}'"))),
        }
    }
    let q = seal_nquin(s, p, o, ctx, meta);
    if let Some(decl) = declared { if decl != q.parity { violations.push(BridgeViolation::ParityMismatch { expected: q.parity, declared: decl }); } }
    if violations.is_empty() { emitted.push(q); }
}

/// Deterministic BPE-approximate token count matching `qualia-core-db::inference::cascaded_q42_decode`.
pub fn estimate_token_count(source: &str) -> usize {
    let (b, mut i, mut count) = (source.as_bytes(), 0usize, 0usize);
    while i < b.len() {
        if b[i].is_ascii_whitespace() { i += 1; continue; }
        if b[i] == b'/' && i + 1 < b.len() && b[i + 1] == b'/' { while i < b.len() && b[i] != b'\n' { i += 1; } continue; }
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

    const PBR_WGSL_FIXTURE: &str = r#"
struct PbrUniforms { base_color: vec4<f32>, roughness: f32, metallic: f32, coat_weight: f32, coat_ior: f32, moisture: f32, _p0: f32, _p1: f32, _p2: f32 };
@group(0) @binding(0) var<uniform> mat: PbrUniforms;
@group(0) @binding(1) var<storage, read> lights: array<vec4<f32>>;
fn distribution_ggx(ndh: f32, rough: f32) -> f32 {
    let a = rough * rough; let a2 = a * a; let denom = (ndh * ndh) * (a2 - 1.0) + 1.0;
    return a2 / max(3.14159265 * denom * denom, 0.0001);
}
fn geometry_schlick_ggx(ndv: f32, rough: f32) -> f32 {
    let r = rough + 1.0; let k = (r * r) * 0.125; return ndv / max(ndv * (1.0 - k) + k, 0.0001);
}
fn fresnel_schlick(ct: f32, f0: vec3<f32>) -> vec3<f32> {
    let t = clamp(1.0 - ct, 0.0, 1.0); let t2 = t * t; return f0 + (vec3<f32>(1.0) - f0) * (t2 * t2 * t);
}
fn eval_openpbr(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>) -> vec3<f32> {
    let h = normalize(v + l); let ndl = max(dot(n, l), 0.0); let ndv = max(dot(n, v), 0.0001);
    let ndh = max(dot(n, h), 0.0); let wet_dark = mix(1.0, 0.48, mat.moisture);
    let rough_eff = mix(mat.roughness, 0.06, mat.moisture);
    let f0d = vec3<f32>(pow((mat.coat_ior - 1.0) / (mat.coat_ior + 1.0), 2.0));
    let f0 = mix(f0d, mat.base_color.xyz, mat.metallic);
    let d = distribution_ggx(ndh, rough_eff); let g = geometry_schlick_ggx(ndv, rough_eff) * geometry_schlick_ggx(ndl, rough_eff);
    let f = fresnel_schlick(max(dot(h, v), 0.0), f0); let spec = (d * g * f) / max(4.0 * ndv * ndl, 0.0001);
    let diff = (vec3<f32>(1.0) - f) * (1.0 - mat.metallic) * mat.base_color.xyz * wet_dark * 0.31830989;
    let coat_d = distribution_ggx(ndh, 0.04); let coat_g = geometry_schlick_ggx(ndv, 0.04) * geometry_schlick_ggx(ndl, 0.04);
    let coat_f = fresnel_schlick(max(dot(h, v), 0.0), f0d) * mat.coat_weight;
    let coat_spec = (coat_d * coat_g * coat_f) / max(4.0 * ndv * ndl, 0.0001);
    return ((diff + spec) * (vec3<f32>(1.0) - coat_f) + coat_spec) * ndl;
}
@fragment
fn fs_main(@location(0) n: vec3<f32>, @location(1) v: vec3<f32>) -> @location(0) vec4<f32> {
    let l = normalize(lights[0].xyz); return vec4<f32>(eval_openpbr(normalize(n), normalize(v), l), 1.0);
}
"#;

    #[test]
    fn cascaded_decode_isolates_repair_and_fails_closed() {
        let draft = "@node sky frame=WorldSpace unit=W.sr-1.m-2.nm-1 steps=16 loop_max=31 depth_read=false conserve=true\n\
@node mist frame=world unit=spectral_radiance steps=48 loop_max=512\n\
@set rock rough=0.35 moisture=0.82 coat_ior=1.52\n";
        let res = decode_q42_cascaded(draft);
        assert!(!res.full_graph_redecoded);
        assert_eq!(res.untouched_subgraphs, vec!["sky", "rock"]);
        assert_eq!(res.repaired_subgraphs.len(), 1);
        assert!(res.repaired_subgraphs[0].1.contains(&BridgeRepairAction::ClampedLoopBound { from: 512, to: HARD_MAX_LOOP_BOUND }));
        assert!(res.rejected_subgraphs.is_empty());
        assert!(res.nquins.iter().all(|q| q.verify_ecc_parity()));
        assert!(!decode_q42_cascaded("@set rock coat_ior=0.5").rejected_subgraphs.is_empty());
        assert!(!decode_q42_cascaded("@set rock albedo=1.5").rejected_subgraphs.is_empty());
        assert!(!decode_q42_cascaded("@set rock temp=-1.0").rejected_subgraphs.is_empty());
        assert!(!decode_q42_cascaded("@set fluid dt=0.0 visc=-0.1 density=0.0").rejected_subgraphs.is_empty());
        assert!(!decode_q42_cascaded("@bind b src_frame=Mars dst_frame=WorldSpace bad=1 transform=").rejected_subgraphs.is_empty());
        assert!(!decode_q42_cascaded("@node n bad_key=1").rejected_subgraphs.is_empty());
        assert!(!decode_q42_cascaded("@nquin e1 p1 o1 clock=oops foo=bar").rejected_subgraphs.is_empty());
        assert!(decode_q42_cascaded("@nquin e1 0X10 0X20 ctx=0X01 clock=5").rejected_subgraphs.is_empty());
        assert!(!decode_q42_cascaded("@nquin e1 0XZZ 0X20").rejected_subgraphs.is_empty());
        assert!(!decode_q42_cascaded("@nquin e1 0x+10 0X20").rejected_subgraphs.is_empty());
        assert!(!decode_q42_cascaded("@nquin e1 p1 o1 parity=0XDEAD").rejected_subgraphs.is_empty());
    }
    #[test]
    fn working_memory_guards_and_honest_full_pbr_compression() {
        let mut mem = SynthWorkingMemory::new();
        mem.apply_turn_draft(1, "@node river frame=WorldSpace unit=m.s-1 loop_max=31 depth_read=false conserve=true energy_ratio=0.95").unwrap();
        assert!(mem.apply_turn_draft(2, "@node river frame=ViewSpace unit=m.s-1 loop_max=31 depth_read=false conserve=true").is_err());
        assert!(mem.apply_turn_draft(2, "@node d frame=WorldSpace unit=m.s-1 loop_max=31 depth_read=false conserve=true\n@node d frame=ViewSpace unit=m.s-1 loop_max=31 depth_read=false conserve=true").is_err());
        assert!(mem.apply_turn_draft(2, &format!("@nquin r {P_SYNTH_ENERGY:#x} {:#x}", pack_f32(0.5) | (1u64 << 40))).is_err());
        for bad_er in [2.0f32, f32::NAN, -0.5f32] {
            assert!(mem.apply_turn_draft(2, &format!("@nquin r {P_SYNTH_ENERGY:#x} {:#x}", pack_f32(bad_er))).is_err(), "accepted {bad_er}");
        }
        let full_pbr_mut = "@node rock_pbr target=rock.wgsl frame=WorldSpace unit=W.sr-1.m-2.nm-1 steps=16 loop_max=31 depth_read=false conserve=true\n\
@set rock_pbr rough=0.22 metal=0.04 coat=0.6 coat_ior=1.52 moisture=0.82";
        let (full_r, delta_r) = (token_compression_ratio(PBR_WGSL_FIXTURE, full_pbr_mut), token_compression_ratio(PBR_WGSL_FIXTURE, "@set rock rough=0.22 metal=0.04 coat=0.6 coat_ior=1.52 moisture=0.82"));
        eprintln!("synth PBR full={full_r:.2}x delta={delta_r:.2}x (raw_tok={} full_tok={} delta_tok={})",
            estimate_token_count(PBR_WGSL_FIXTURE), estimate_token_count(full_pbr_mut), estimate_token_count("@set rock rough=0.22 metal=0.04 coat=0.6 coat_ior=1.52 moisture=0.82"));
        assert!(full_r >= 10.0 && delta_r >= 10.0, "full={full_r:.2}x delta={delta_r:.2}x");
    }
}
