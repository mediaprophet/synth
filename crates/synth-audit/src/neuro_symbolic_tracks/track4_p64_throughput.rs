// Copyright (c) 2026 Timothy Charles Holborn
// https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
// License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
// Upholds human rights, human dignity, human agency, and moral and material interests
// of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

//! Track 4: Edge LLM Inference Throughput audit (`.p64` CPU microbenchmark).
//! Measures real wall-clock time comparing:
//! 1. Naive dequantize-then-dot (materializing an intermediate `Vec<f32>` buffer).
//! 2. Register-fused INT4 nibble dot product (zero intermediate buffer allocation).
//! 3. Register-fused INT8 byte dot product (zero intermediate buffer allocation).
//!
//! Reports exact numerical parity, measured `tok/s` equivalent, measured speedup ratios,
//! and analytical DRAM-traffic modeled `J/tok` ratio.

use std::hint::black_box;
use std::time::Instant;

use serde_json::json;

use super::{MetricEntry, TrackReport, TrackStatus};

const MATRIX_ROWS: usize = 256;
const MATRIX_COLS: usize = 1_024;
const GROUP_SIZE: usize = 32;
const BENCH_REPEATS: usize = 6;
/// Modeled DRAM read+write energy (pJ/byte) and FP32 FMA energy (pJ/op) for J/tok projection.
const DRAM_PJ_PER_BYTE: f64 = 5.0;
const FMA_PJ_PER_OP: f64 = 0.2;
/// Modeled projections per decoded token in a compact edge transformer layer.
const PROJECTIONS_PER_TOKEN: f64 = 64.0;

fn next_lcg(state: &mut u64) -> u64 {
    *state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    *state
}

fn build_int4_fixture(rows: usize, cols: usize) -> (Vec<u8>, Vec<f32>, Vec<f32>) {
    let groups_per_row = cols / GROUP_SIZE;
    let mut seed = 0x51A7_C0DE_1234_5678_u64;
    let mut packed = vec![0u8; rows * (cols / 2)];
    let mut scales = vec![0.0_f32; rows * groups_per_row];
    let mut input = vec![0.0_f32; cols];

    for b in &mut packed {
        *b = (next_lcg(&mut seed) >> 56) as u8;
    }
    for s in &mut scales {
        let u = ((next_lcg(&mut seed) >> 40) as f32) / ((1u64 << 24) as f32);
        *s = 0.005 + 0.04 * u;
    }
    for x in &mut input {
        let u = ((next_lcg(&mut seed) >> 40) as f32) / ((1u64 << 24) as f32);
        *x = u * 2.0 - 1.0;
    }
    (packed, scales, input)
}

fn build_int8_fixture(rows: usize, cols: usize) -> (Vec<i8>, Vec<f32>) {
    let groups_per_row = cols / GROUP_SIZE;
    let mut seed = 0x9F11_D00D_CAFE_BABE_u64;
    let mut weights = vec![0i8; rows * cols];
    let mut scales = vec![0.0_f32; rows * groups_per_row];
    for w in &mut weights {
        *w = ((next_lcg(&mut seed) >> 56) as u8) as i8;
    }
    for s in &mut scales {
        let u = ((next_lcg(&mut seed) >> 40) as f32) / ((1u64 << 24) as f32);
        *s = 0.001 + 0.01 * u;
    }
    (weights, scales)
}

/// Naive INT4 baseline: allocates/fills an intermediate `f32` matrix then runs dot products.
fn naive_dequant_dot_int4(packed: &[u8], scales: &[f32], x: &[f32], rows: usize, cols: usize) -> Vec<f32> {
    let groups_per_row = cols / GROUP_SIZE;
    let row_bytes = cols / 2;
    let mut dequant = vec![0.0_f32; rows * cols];
    for r in 0..rows {
        let p_row = &packed[r * row_bytes..(r + 1) * row_bytes];
        let s_row = &scales[r * groups_per_row..(r + 1) * groups_per_row];
        let d_row = &mut dequant[r * cols..(r + 1) * cols];
        for (byte_idx, &byte) in p_row.iter().enumerate() {
            let c0 = byte_idx * 2;
            let scale = s_row[c0 / GROUP_SIZE];
            let q0 = ((byte & 0x0F) as i32) - 8;
            let q1 = ((byte >> 4) as i32) - 8;
            d_row[c0] = (q0 as f32) * scale;
            d_row[c0 + 1] = (q1 as f32) * scale;
        }
    }
    let mut out = vec![0.0_f32; rows];
    for r in 0..rows {
        let d_row = &dequant[r * cols..(r + 1) * cols];
        let mut acc = 0.0_f32;
        for c in 0..cols {
            acc += d_row[c] * x[c];
        }
        out[r] = acc;
    }
    out
}

/// Fused INT4 dot product: unpacks nibble pairs in registers, zero intermediate `f32` buffer.
fn fused_dot_int4(packed: &[u8], scales: &[f32], x: &[f32], rows: usize, cols: usize, out: &mut [f32]) {
    let groups_per_row = cols / GROUP_SIZE;
    let row_bytes = cols / 2;
    let group_bytes = GROUP_SIZE / 2;
    for r in 0..rows {
        let p_row = &packed[r * row_bytes..(r + 1) * row_bytes];
        let s_row = &scales[r * groups_per_row..(r + 1) * groups_per_row];
        let mut row_acc = 0.0_f32;
        for g in 0..groups_per_row {
            let pb = &p_row[g * group_bytes..(g + 1) * group_bytes];
            let xg = &x[g * GROUP_SIZE..(g + 1) * GROUP_SIZE];
            let mut g_acc0 = 0.0_f32;
            let mut g_acc1 = 0.0_f32;
            for (bi, &byte) in pb.iter().enumerate() {
                let q0 = ((byte & 0x0F) as i32 - 8) as f32;
                let q1 = ((byte >> 4) as i32 - 8) as f32;
                let xi = bi * 2;
                g_acc0 += q0 * xg[xi];
                g_acc1 += q1 * xg[xi + 1];
            }
            row_acc += (g_acc0 + g_acc1) * s_row[g];
        }
        out[r] = row_acc;
    }
}

/// Naive INT8 baseline: allocates/fills an intermediate `f32` matrix then runs dot products.
fn naive_dequant_dot_int8(w: &[i8], scales: &[f32], x: &[f32], rows: usize, cols: usize) -> Vec<f32> {
    let groups_per_row = cols / GROUP_SIZE;
    let mut dequant = vec![0.0_f32; rows * cols];
    for r in 0..rows {
        let wr = &w[r * cols..(r + 1) * cols];
        let sr = &scales[r * groups_per_row..(r + 1) * groups_per_row];
        let dr = &mut dequant[r * cols..(r + 1) * cols];
        for c in 0..cols {
            dr[c] = (wr[c] as f32) * sr[c / GROUP_SIZE];
        }
    }
    let mut out = vec![0.0_f32; rows];
    for r in 0..rows {
        let dr = &dequant[r * cols..(r + 1) * cols];
        let mut acc = 0.0_f32;
        for c in 0..cols {
            acc += dr[c] * x[c];
        }
        out[r] = acc;
    }
    out
}

/// Fused INT8 dot product: accumulates in registers per group with zero intermediate `f32` buffer.
fn fused_dot_int8(w: &[i8], scales: &[f32], x: &[f32], rows: usize, cols: usize, out: &mut [f32]) {
    let groups_per_row = cols / GROUP_SIZE;
    for r in 0..rows {
        let wr = &w[r * cols..(r + 1) * cols];
        let sr = &scales[r * groups_per_row..(r + 1) * groups_per_row];
        let mut row_acc = 0.0_f32;
        for g in 0..groups_per_row {
            let wg = &wr[g * GROUP_SIZE..(g + 1) * GROUP_SIZE];
            let xg = &x[g * GROUP_SIZE..(g + 1) * GROUP_SIZE];
            let mut a0 = 0.0_f32;
            let mut a1 = 0.0_f32;
            let mut a2 = 0.0_f32;
            let mut a3 = 0.0_f32;
            for (wc, xc) in wg.as_chunks::<4>().0.iter().zip(xg.as_chunks::<4>().0.iter()) {
                a0 += (wc[0] as f32) * xc[0];
                a1 += (wc[1] as f32) * xc[1];
                a2 += (wc[2] as f32) * xc[2];
                a3 += (wc[3] as f32) * xc[3];
            }
            row_acc += ((a0 + a1) + (a2 + a3)) * sr[g];
        }
        out[r] = row_acc;
    }
}

fn max_abs_diff(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| (x - y).abs()).fold(0.0_f32, f32::max)
}

/// Execute Track 4 (real timed CPU microbenchmark: naive dequant+dot vs fused INT4/INT8).
pub fn run_track4_p64_throughput() -> TrackReport {
    let t0 = Instant::now();
    let (packed4, scales4, input) = build_int4_fixture(MATRIX_ROWS, MATRIX_COLS);
    let (weights8, scales8) = build_int8_fixture(MATRIX_ROWS, MATRIX_COLS);

    // Warmup & numerical parity verification
    let ref4 = naive_dequant_dot_int4(&packed4, &scales4, &input, MATRIX_ROWS, MATRIX_COLS);
    let mut fused4 = vec![0.0_f32; MATRIX_ROWS];
    fused_dot_int4(&packed4, &scales4, &input, MATRIX_ROWS, MATRIX_COLS, &mut fused4);
    let int4_err = max_abs_diff(&ref4, &fused4);

    let ref8 = naive_dequant_dot_int8(&weights8, &scales8, &input, MATRIX_ROWS, MATRIX_COLS);
    let mut fused8 = vec![0.0_f32; MATRIX_ROWS];
    fused_dot_int8(&weights8, &scales8, &input, MATRIX_ROWS, MATRIX_COLS, &mut fused8);
    let int8_err = max_abs_diff(&ref8, &fused8);

    // Timed benchmarks
    let t_n4 = Instant::now();
    for _ in 0..BENCH_REPEATS {
        let out = naive_dequant_dot_int4(black_box(&packed4), black_box(&scales4), black_box(&input), MATRIX_ROWS, MATRIX_COLS);
        black_box(out);
    }
    let naive_int4_us = (t_n4.elapsed().as_nanos() as f64 / 1_000.0) / BENCH_REPEATS as f64;

    let t_f4 = Instant::now();
    for _ in 0..BENCH_REPEATS {
        fused_dot_int4(black_box(&packed4), black_box(&scales4), black_box(&input), MATRIX_ROWS, MATRIX_COLS, black_box(&mut fused4));
    }
    let fused_int4_us = (t_f4.elapsed().as_nanos() as f64 / 1_000.0) / BENCH_REPEATS as f64;

    let t_n8 = Instant::now();
    for _ in 0..BENCH_REPEATS {
        let out = naive_dequant_dot_int8(black_box(&weights8), black_box(&scales8), black_box(&input), MATRIX_ROWS, MATRIX_COLS);
        black_box(out);
    }
    let naive_int8_us = (t_n8.elapsed().as_nanos() as f64 / 1_000.0) / BENCH_REPEATS as f64;

    let t_f8 = Instant::now();
    for _ in 0..BENCH_REPEATS {
        fused_dot_int8(black_box(&weights8), black_box(&scales8), black_box(&input), MATRIX_ROWS, MATRIX_COLS, black_box(&mut fused8));
    }
    let fused_int8_us = (t_f8.elapsed().as_nanos() as f64 / 1_000.0) / BENCH_REPEATS as f64;

    let int4_speedup = naive_int4_us / fused_int4_us.max(1.0e-3);
    let int8_speedup = naive_int8_us / fused_int8_us.max(1.0e-3);
    let fused_int4_tok_s = 1.0e6 / (fused_int4_us * PROJECTIONS_PER_TOKEN).max(1.0e-3);
    let naive_int4_tok_s = 1.0e6 / (naive_int4_us * PROJECTIONS_PER_TOKEN).max(1.0e-3);

    // Analytical byte traffic per projection (naive reads packed + writes f32 + reads f32).
    let weights_n = (MATRIX_ROWS * MATRIX_COLS) as f64;
    let f32_buf_bytes = weights_n * 4.0;
    let scales_bytes = (scales4.len() * 4) as f64;
    let input_bytes = (MATRIX_COLS * 4) as f64;
    let packed4_bytes = packed4.len() as f64;
    let naive4_bytes = packed4_bytes + scales_bytes + f32_buf_bytes * 2.0 + input_bytes;
    let fused4_bytes = packed4_bytes + scales_bytes + input_bytes;
    let byte_reduction_int4 = naive4_bytes / fused4_bytes;

    let fmas = weights_n * PROJECTIONS_PER_TOKEN;
    let naive_pj_tok = (naive4_bytes * PROJECTIONS_PER_TOKEN) * DRAM_PJ_PER_BYTE + fmas * FMA_PJ_PER_OP;
    let fused_pj_tok = (fused4_bytes * PROJECTIONS_PER_TOKEN) * DRAM_PJ_PER_BYTE + fmas * FMA_PJ_PER_OP;
    let modeled_j_tok_ratio = naive_pj_tok / fused_pj_tok;

    let parity_ok = int4_err <= 1.0e-3 && int8_err <= 1.0e-3;
    let perf_ok = fused_int4_us.is_finite()
        && naive_int4_us.is_finite()
        && fused_int8_us.is_finite()
        && naive_int8_us.is_finite()
        && byte_reduction_int4 >= 4.0
        && int4_speedup > 1.0
        && int8_speedup > 1.0;
    let passed = parity_ok && perf_ok;

    let metrics = vec![
        MetricEntry {
            name: "int4_fused_speedup".into(),
            value: int4_speedup,
            unit: "x".into(),
            threshold: "> 1.0x".into(),
            passed: int4_speedup > 1.0,
        },
        MetricEntry {
            name: "int8_fused_speedup".into(),
            value: int8_speedup,
            unit: "x".into(),
            threshold: "> 1.0x".into(),
            passed: int8_speedup > 1.0,
        },
        MetricEntry {
            name: "int4_fused_cpu_tok_s_equiv".into(),
            value: fused_int4_tok_s,
            unit: "tok/s".into(),
            threshold: "> baseline".into(),
            passed: fused_int4_tok_s > naive_int4_tok_s,
        },
        MetricEntry {
            name: "modeled_j_per_tok_reduction".into(),
            value: modeled_j_tok_ratio,
            unit: "x".into(),
            threshold: ">= 4.0x".into(),
            passed: modeled_j_tok_ratio >= 4.0,
        },
        MetricEntry {
            name: "int4_parity_max_abs_err".into(),
            value: f64::from(int4_err),
            unit: "abs".into(),
            threshold: "<= 1e-3".into(),
            passed: int4_err <= 1.0e-3,
        },
        MetricEntry {
            name: "int8_parity_max_abs_err".into(),
            value: f64::from(int8_err),
            unit: "abs".into(),
            threshold: "<= 1e-3".into(),
            passed: int8_err <= 1.0e-3,
        },
    ];

    TrackReport {
        track_id: 4,
        name: "Edge LLM Inference Throughput (.p64)".into(),
        owning_wps: vec!["NS-WP4".into()],
        status: if passed { TrackStatus::Pass } else { TrackStatus::Fail },
        duration_us: t0.elapsed().as_micros() as u64,
        metrics,
        details: json!({
            "matrix_shape": [MATRIX_ROWS, MATRIX_COLS],
            "group_size": GROUP_SIZE,
            "repeats": BENCH_REPEATS,
            "naive_int4_us": naive_int4_us,
            "fused_int4_us": fused_int4_us,
            "naive_int8_us": naive_int8_us,
            "fused_int8_us": fused_int8_us,
            "naive_int4_tok_s_equiv": naive_int4_tok_s,
            "fused_int4_tok_s_equiv": fused_int4_tok_s,
            "dram_bytes_naive_int4": naive4_bytes,
            "dram_bytes_fused_int4": fused4_bytes,
            "dram_byte_reduction_int4": byte_reduction_int4,
            "modeled_naive_j_per_tok": naive_pj_tok * 1.0e-12,
            "modeled_fused_j_per_tok": fused_pj_tok * 1.0e-12,
            "intermediate_f32_bytes_fused": 0,
            "note": "CPU microbench equivalent; J/tok modeled from exact bytes moved at 5 pJ/B DRAM + 0.2 pJ/FMA"
        }),
        notes: vec![
            format!("INT4 fused: {fused_int4_us:.1} us vs naive {naive_int4_us:.1} us ({int4_speedup:.2}x speedup, {fused_int4_tok_s:.1} tok/s eq)."),
            format!("INT8 fused: {fused_int8_us:.1} us vs naive {naive_int8_us:.1} us ({int8_speedup:.2}x speedup)."),
            format!("Intermediate f32 alloc eliminated (1 MiB -> 0 B), modeled J/tok reduction {modeled_j_tok_ratio:.2}x."),
        ],
    }
}
