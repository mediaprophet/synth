// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

/// Canonical WGSL shader source (`STD-ETALON-WESL-SOTA-2026-12-12` conventions:
/// 16/64-byte aligned `vec4` uniforms/storage, `ANVIL_HW_PROFILE` `H5..H0` overrides,
/// `+1`-padded `8x8` workgroup shared memory tile, branchless `select`/`fma`/`smoothstep`,
/// `fwidth` analytical AA in fragment pass, 3-vertex fullscreen triangle, Oklab/AgX/ACES/PBR-Neutral,
/// IGN dithering, ST 2084 PQ + BT.2100 HLG, BT.2020->BT.709 soft-clip, and UCR/GCR CMYK `TAC <= 300%`).
pub const OVERLAY_CHART_HDR_CMYK_WGSL: &str = include_str!("overlay_chart_hdr_cmyk.wgsl");
