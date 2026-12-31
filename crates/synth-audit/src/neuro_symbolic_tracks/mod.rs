// Copyright (c) 2026 Timothy Charles Holborn
// https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
// License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
// Upholds human rights, human dignity, human agency, and moral and material interests
// of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

//! 5-Track Neuro-Symbolic Evaluation & Benchmark Harness (Monograph §9.1 / Plan §5).
//! Pure-Rust, zero-Playwright, zero-JS-eval verification harness wired into `synth-audit`.

pub mod track1_sol;
pub mod track2_conservation;
pub mod track3_rlvr;
pub mod track4_p64_throughput;
pub mod track5_authoring;
pub mod wgsl_step_scan;

use std::fmt::Write as _;
use std::path::PathBuf;
use std::time::Instant;

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use track1_sol::{allocate_slm_aliased, rdna_waves_per_simd, scan_shader_max_steps, SlmSlab};
pub use track2_conservation::{eval_ggx_brdf, sweep_brdf_conservation, validate_hmc_membrane, HmcMembraneRequest};
pub use track3_rlvr::{
    compute_grpo_advantages, compute_rloo_advantages, count_code_tokens, parse_q42_aura_mutation,
    ParsedAuraMutation,
};
pub use track5_authoring::{resolve_hmc_color_contract, ColorimetricContract, HmcColorOverride};

/// Schema identifier for serialized 5-track benchmark suite reports.
pub const NEURO_SYMBOLIC_TRACKS_SCHEMA: &str = "synth.neuro-symbolic-tracks/v1";

/// Execution status for a single evaluation track.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrackStatus {
    Pass,
    Fail,
}

/// Single measured metric row inside a [`TrackReport`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricEntry {
    pub name: String,
    pub value: f64,
    pub unit: String,
    pub threshold: String,
    pub passed: bool,
}

/// Structured output emitted by each of the 5 evaluation tracks.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackReport {
    pub track_id: u8,
    pub name: String,
    pub owning_wps: Vec<String>,
    pub status: TrackStatus,
    pub duration_us: u64,
    pub metrics: Vec<MetricEntry>,
    pub details: Value,
    pub notes: Vec<String>,
}

/// Aggregate suite report across one or all five neuro-symbolic tracks.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeuroSymbolicSuiteReport {
    pub schema: String,
    pub passed: bool,
    pub tracks_passed: usize,
    pub tracks_total: usize,
    pub total_duration_us: u64,
    pub tracks: Vec<TrackReport>,
}

/// Discover default shader roots relative to this crate when present.
pub fn default_shader_roots() -> Vec<PathBuf> {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut roots = Vec::new();
    if let Some(repo_root) = manifest.parent().and_then(|p| p.parent()) {
        roots.push(repo_root.join("src"));
        roots.push(repo_root.join("docs"));
    }
    roots
}

/// Run a single evaluation track (`1..=5`) with default shader discovery roots.
pub fn run_single_track(track_id: u8) -> Result<TrackReport> {
    let roots = default_shader_roots();
    run_single_track_with_roots(track_id, &roots)
}

fn run_single_track_with_roots(track_id: u8, shader_roots: &[PathBuf]) -> Result<TrackReport> {
    match track_id {
        1 => Ok(track1_sol::run_track1_sol(shader_roots)),
        2 => Ok(track2_conservation::run_track2_conservation()),
        3 => Ok(track3_rlvr::run_track3_rlvr()),
        4 => Ok(track4_p64_throughput::run_track4_p64_throughput()),
        5 => Ok(track5_authoring::run_track5_authoring()),
        other => bail!("invalid neuro-symbolic track id {other}; expected 1..=5"),
    }
}

/// Execute all 5 neuro-symbolic tracks and aggregate into a [`NeuroSymbolicSuiteReport`].
pub fn run_all_tracks() -> NeuroSymbolicSuiteReport {
    let roots = default_shader_roots();
    run_tracks_with_roots(&roots, None).unwrap_or_else(|_| NeuroSymbolicSuiteReport {
        schema: NEURO_SYMBOLIC_TRACKS_SCHEMA.into(),
        passed: false,
        tracks_passed: 0,
        tracks_total: 0,
        total_duration_us: 0,
        tracks: Vec::new(),
    })
}

/// Execute either one selected track (`Some(1..=5)`) or all 5 tracks (`None`).
pub fn run_tracks_with_roots(
    shader_roots: &[PathBuf],
    track_filter: Option<u8>,
) -> Result<NeuroSymbolicSuiteReport> {
    let t0 = Instant::now();
    let ids: Vec<u8> = match track_filter {
        Some(id) => {
            if !(1..=5).contains(&id) {
                bail!("invalid neuro-symbolic track id {id}; expected 1..=5");
            }
            vec![id]
        }
        None => vec![1, 2, 3, 4, 5],
    };
    let mut tracks = Vec::with_capacity(ids.len());
    for id in ids {
        tracks.push(run_single_track_with_roots(id, shader_roots)?);
    }
    let tracks_passed = tracks.iter().filter(|t| t.status == TrackStatus::Pass).count();
    let tracks_total = tracks.len();
    Ok(NeuroSymbolicSuiteReport {
        schema: NEURO_SYMBOLIC_TRACKS_SCHEMA.into(),
        passed: tracks_passed == tracks_total,
        tracks_passed,
        tracks_total,
        total_duration_us: t0.elapsed().as_micros() as u64,
        tracks,
    })
}

/// Format a [`NeuroSymbolicSuiteReport`] as a compact human-readable ASCII/UTF-8 table.
pub fn format_suite_table(report: &NeuroSymbolicSuiteReport) -> String {
    let mut out = String::new();
    let overall = if report.passed { "PASS" } else { "FAIL" };
    let _ = writeln!(
        out,
        "Neuro-Symbolic 5-Track Harness [{overall}] ({}/{}, {} us)",
        report.tracks_passed, report.tracks_total, report.total_duration_us
    );
    let _ = writeln!(out, "{:-<92}", "");
    let _ = writeln!(
        out,
        "{:<4} {:<38} {:<6} {:>10}  Key Notes",
        "ID", "Track", "State", "Time(us)"
    );
    let _ = writeln!(out, "{:-<92}", "");
    for t in &report.tracks {
        let st = match t.status {
            TrackStatus::Pass => "PASS",
            TrackStatus::Fail => "FAIL",
        };
        let note = t.notes.first().map(String::as_str).unwrap_or("");
        let _ = writeln!(
            out,
            "T{:<3} {:<38} {:<6} {:>10}  {}",
            t.track_id, t.name, st, t.duration_us, note
        );
        for m in &t.metrics {
            let ms = if m.passed { "ok" } else { "FAIL" };
            let _ = writeln!(
                out,
                "       - {:<34} {:>12.4} {:<8} [{} | {}]",
                m.name, m.value, m.unit, m.threshold, ms
            );
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_five_tracks_execute_and_pass() {
        let rep = run_all_tracks();
        assert_eq!(rep.tracks_total, 5);
        for t in &rep.tracks {
            assert_eq!(t.status, TrackStatus::Pass, "Track {} failed: {:?}", t.track_id, t.metrics);
        }
        assert!(rep.passed);
        let table = format_suite_table(&rep);
        assert!(table.contains("PASS"));
        assert!(table.contains("T1"));
        assert!(table.contains("T5"));
    }

    #[test]
    fn invalid_track_id_fails_closed() {
        assert!(run_single_track(0).is_err());
        assert!(run_single_track(6).is_err());
        assert!(run_tracks_with_roots(&[], Some(9)).is_err());
    }

    #[test]
    fn track_validators_reject_corrupted_inputs() {
        // Track 1: raymarch > 31u and exact RDNA occupancy formula
        let bad_wgsl = "const MAX_STEPS: u32 = 64u;\nfor (var step = 0u; step < 64u; step = step + 1u) {}";
        assert!(scan_shader_max_steps(bad_wgsl).is_err());
        assert_eq!(rdna_waves_per_simd(96, 256, 4, 16), 2);
        assert_eq!(rdna_waves_per_simd(40, 256, 4, 16), 6);

        // Track 1: SLM live set exceeding device cap fails closed
        let huge = [
            SlmSlab { name: "a".into(), bytes: 20_000, align: 16, first_use: 0, last_use: 5, barrier_epoch: 0 },
            SlmSlab { name: "b".into(), bytes: 20_000, align: 16, first_use: 0, last_use: 5, barrier_epoch: 0 },
        ];
        let slm = allocate_slm_aliased(&huge, 32_768);
        assert!(!slm.fits_device_cap);
        assert_eq!(slm.overlap_violations, 0);

        // Track 2: rogue albedo > 1.0 caught and HMC depth escape rejected
        let (_, _, rogue_v) = sweep_brdf_conservation(1.40);
        assert!(rogue_v > 0);
        let escape = HmcMembraneRequest {
            container_id: "evil".into(),
            target_buffer: "hmc_local_albedo".into(),
            reads_scene_depth: true,
            static_loop_bound: Some(10),
            radiation_flux_wm2: 100.0,
            has_dc_prov: true,
            snippet: "scene_depth".into(),
        };
        assert!(validate_hmc_membrane(&escape, &["hmc_local_albedo"]).is_err());

        // Track 3: zero-variance GRPO & single-sample RLOO safety
        assert!(compute_grpo_advantages(&[1.0, 1.0, 1.0]).iter().all(|&a| a == 0.0));
        assert_eq!(compute_rloo_advantages(&[0.42]), vec![0.0]);

        // Track 5: rogue ACEScg exposure override rejected
        let root = ColorimetricContract::canonical_root();
        let bad_ov = HmcColorOverride {
            capsule_id: "rogue".into(),
            working_space: None,
            display_transform: None,
            exposure_ev: Some(6.0),
            peak_nits: None,
            max_diffuse_albedo: None,
        };
        assert!(resolve_hmc_color_contract(&root, &bad_ov).is_err());
    }

    #[test]
    fn r1_regressions_utf8_wgsl_hmc_variants_and_aura_parser() {
        // Track 1: UTF-8 comments & identifiers must not corrupt or falsely fail
        let utf8_ok = "// 温度センサー raymarch\nconst MAX_STEPS: u32 = 31u;\nlet coord: vec2<u32> = vec2<u32>(1u, 2u);\nfor (var step: u32 = vec2<u32>(0u).x; step < 31u; step = step + 1u) {}";
        assert_eq!(scan_shader_max_steps(utf8_ok), Ok(Some(31)));
        // Track 1: while loop, vec2<u32> prefix, and u32() constructor bounds must fail closed
        assert!(scan_shader_max_steps("while (step < 64u) { step += 1u; }").is_err());
        assert!(scan_shader_max_steps("const MAX_STEPS = u32(64u);").is_err());
        assert!(scan_shader_max_steps("for (var k: u32 = vec2<u32>(0u).x; step < 64u; step += 1u) {}").is_err());
        // Track 2: whitespace/loop variants, CR/LS/PS, and bidi Cf chars rejected
        for snip in [
            "while (true) {}", "while(1) {}", "loop { break; }", "for ( ; ; ) {}",
            "let x = 1;\rlet y = 2;", "let x = 1;\u{2028}y", "let x = 1;\u{2029}y",
            "let x = \u{202E}1;", "let x = \u{200B}1;", "let x = \u{FEFF}1;",
        ] {
            let req = HmcMembraneRequest {
                container_id: "ok_room".into(),
                target_buffer: "hmc_local_albedo".into(),
                reads_scene_depth: false,
                static_loop_bound: Some(16),
                radiation_flux_wm2: 200.0,
                has_dc_prov: true,
                snippet: snip.into(),
            };
            assert!(validate_hmc_membrane(&req, &["hmc_local_albedo"]).is_err(), "should reject: {snip:?}");
        }
        // Track 3: parser rejects bare pseudo-strings and accepts valid aura mutations
        assert!(parse_q42_aura_mutation("q42:mut basalt.moisture=0.82").is_err());
        let ok = parse_q42_aura_mutation("select [ basalt ] apply aura { bind = mat,cam; moisture = 0.82[1]; }").unwrap();
        assert_eq!(ok.selector, "basalt");
        assert_eq!(ok.bindings, vec!["mat", "cam"]);
        assert_eq!(ok.assignments, vec![("moisture".to_string(), "0.82[1]".to_string())]);
    }

    #[test]
    fn r2_regressions_wgsl_bypasses_and_aura_safety() {
        let bypasses = [
            "/* unclosed\nfor (var step = 0u; step < 64u; step += 1u) {}",
            "const a = 0u; const MAX_STEPS: u32 = 64u;",
            "const MAX_STEPS: u32 = 0x40u;",
            "while (step < 0x40u) { step += 1u; }",
            "for (var step = 0u; step < (64u); step += 1u) {}",
            "const MAX_STEPS = u32 (64u);",
            "for (var step = 0u; step < 64\t; step += 1u) {}",
            "for (var step = 0u; 64u > step; step += 1u) {}",
            "for (var step = 0u; 64u >= step; step += 1u) {}",
            "for (var step = 0u; 31u >= step; step += 1u) {}",
            "for (var step = 0u;\n step < 64u;\n step += 1u) {}",
            "while (\n 0x40u > step\n) { step += 1u; }",
        ];
        for src in bypasses {
            assert!(scan_shader_max_steps(src).is_err(), "expected fail-closed reject for: {src:?}");
        }
        assert_eq!(
            scan_shader_max_steps("for (var step = 0u;\n 31u > step;\n step += 1u) {}"),
            Ok(Some(31))
        );
        // Track 3 advisory: reject bidi/comment/missing-unit mutations
        assert!(parse_q42_aura_mutation("select [ ba\u{202E}salt ] apply aura { bind = mat; moisture = 0.8[1]; }").is_err());
        assert!(parse_q42_aura_mutation("select [ basalt /* x */ ] apply aura { bind = mat; moisture = 0.8[1]; }").is_err());
        assert!(parse_q42_aura_mutation("select [ basalt ] apply aura { bind = mat; moisture = 0.8; }").is_err());
    }
}
