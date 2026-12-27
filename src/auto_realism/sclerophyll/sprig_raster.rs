// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
// Human-rights, human-dignity, human-agency, and Permissive Commons vocabulary exclusively.

//! High-resolution procedural botanical sprig card synthesizers with hierarchical venation,
//! PBR normal/height, ORM + PROSPECT-D SSS, and BFS RGB border dilation.

use super::FoliageLeafHabit;
use serde::Serialize;
use std::collections::VecDeque;

/// Coverage and border-dilation diagnostics for a rasterized foliage alpha sprig.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FoliageCardCoverageStats {
    pub width: u32,
    pub height: u32,
    pub habit: FoliageLeafHabit,
    pub opaque_pixels: usize,
    pub transparent_pixels: usize,
    pub zero_rgb_transparent_pixels: usize,
    pub coverage_ratio: f32,
}

/// Co-registered high-resolution RGBA8 PBR maps for an alpha-masked botanical sprig card.
#[derive(Clone, Debug)]
pub struct SprigPbrMaps {
    pub width: u32,
    pub height: u32,
    /// sRGB base color with crisp alpha cutout (`A < 255` gaps) and BFS-dilated RGB borders.
    pub albedo_rgba8: Vec<[u8; 4]>,
    /// Tangent-space normal RGB (`[0..255]`) with lamina/venation heightfield in `.a`.
    pub normal_height_rgba8: Vec<[u8; 4]>,
    /// Linear packed ORM + PROSPECT-D SSS (`R = AO`, `G = Roughness`, `B = Metallic`, `A = SSS`).
    pub orm_sss_rgba8: Vec<[u8; 4]>,
}

#[inline]
fn hash_u64(mut x: u64) -> f32 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((x ^ (x >> 31)) as f64 / u64::MAX as f64) as f32
}

#[inline]
fn value_noise2(x: f32, y: f32, seed: u64) -> f32 {
    let (xi, yi) = (x.floor() as i64, y.floor() as i64);
    let (xf, yf) = (x - xi as f32, y - yi as f32);
    let (ux, uy) = (xf * xf * (3.0 - 2.0 * xf), yf * yf * (3.0 - 2.0 * yf));
    let h = |dx: i64, dy: i64| -> f32 {
        let k = (xi.wrapping_add(dx) as u64).wrapping_mul(0x517c_c1b7_2722_0a95)
            ^ (yi.wrapping_add(dy) as u64).wrapping_mul(0x94d0_49bb_1331_11eb)
            ^ seed;
        hash_u64(k)
    };
    let a = h(0, 0) * (1.0 - ux) + h(1, 0) * ux;
    let b = h(0, 1) * (1.0 - ux) + h(1, 1) * ux;
    a * (1.0 - uy) + b * uy
}

#[inline]
fn norm3(v: [f32; 3], fallback: [f32; 3]) -> [f32; 3] {
    let l2 = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    if l2.is_finite() && l2 > 1e-12 {
        let inv = 1.0 / l2.sqrt();
        [v[0] * inv, v[1] * inv, v[2] * inv]
    } else {
        fallback
    }
}

#[inline]
fn linear_to_srgb_u8(l: f32) -> u8 {
    let c = l.clamp(0.0, 1.0);
    let s = if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    (s.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Default linear foliar reflectance for `habit` when no authored linear tint is supplied.
pub fn default_linear_foliage_rgb(habit: FoliageLeafHabit) -> [f32; 3] {
    match habit {
        FoliageLeafHabit::JuvenileHeteroblasticGlaucousOrbicular => [0.24, 0.35, 0.28],
        FoliageLeafHabit::AcaciaPhyllodeFalcate => [0.26, 0.34, 0.19],
        FoliageLeafHabit::CasuarinaCladodeNeedle => [0.18, 0.28, 0.18],
        FoliageLeafHabit::BanksiaSerratedSclerophyll => [0.16, 0.27, 0.15],
        FoliageLeafHabit::AdultFalcateLanceolatePendulous => [0.21, 0.33, 0.19],
    }
}

fn dilate_rgba_rgb_from_mask(w: usize, h: usize, mask: &[bool], buf: &mut [[u8; 4]], fallback: [u8; 3]) {
    let mut visited = vec![false; w * h];
    let mut q = VecDeque::new();
    for (idx, &inside) in mask.iter().enumerate() {
        if inside {
            visited[idx] = true;
            q.push_back(idx);
        }
    }
    if q.is_empty() {
        for p in buf.iter_mut() {
            p[0] = fallback[0];
            p[1] = fallback[1];
            p[2] = fallback[2];
        }
        return;
    }
    while let Some(cur) = q.pop_front() {
        let (cx, cy) = ((cur % w) as i32, (cur / w) as i32);
        let src = buf[cur];
        for dy in -1..=1 {
            for dx in -1..=1 {
                let (nx, ny) = (cx + dx, cy + dy);
                if (dx != 0 || dy != 0) && nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h {
                    let ni = ny as usize * w + nx as usize;
                    if !visited[ni] {
                        visited[ni] = true;
                        buf[ni][0] = src[0];
                        buf[ni][1] = src[1];
                        buf[ni][2] = src[2];
                        q.push_back(ni);
                    }
                }
            }
        }
    }
}

/// Deterministically synthesize co-registered high-resolution RGBA8 Albedo+Alpha, Normal+Height,
/// and ORM+PROSPECT-D SSS maps for a botanical foliage sprig card with hierarchical venation.
pub fn rasterize_falcate_sprig_pbr_maps(
    width: u32,
    height: u32,
    habit: FoliageLeafHabit,
    linear_foliage_rgb: [f32; 3],
    target_roughness: f32,
    seed: u64,
) -> SprigPbrMaps {
    let (w, h) = (width.max(1) as usize, height.max(1) as usize);
    let n_px = w * h;
    let mut albedo = vec![[0u8; 4]; n_px];
    let mut normal_h = vec![[128u8, 128, 255, 48]; n_px];
    let base_r_u8 = (target_roughness.clamp(0.18, 0.92) * 255.0).round() as u8;
    let mut orm_sss = vec![[220u8, base_r_u8, 0, 0]; n_px];
    let mut solid_seed = vec![false; n_px];

    let leaf_srgb = [
        linear_to_srgb_u8(linear_foliage_rgb[0].clamp(0.04, 0.90)).max(24) as f32,
        linear_to_srgb_u8(linear_foliage_rgb[1].clamp(0.06, 0.92)).max(32) as f32,
        linear_to_srgb_u8(linear_foliage_rgb[2].clamp(0.04, 0.90)).max(20) as f32,
    ];
    let count: usize = match habit {
        FoliageLeafHabit::CasuarinaCladodeNeedle => 13,
        FoliageLeafHabit::BanksiaSerratedSclerophyll => 7,
        _ => 9,
    };
    let mut blades: Vec<(f32, f32, f32, f32, f32, f32, f32)> = Vec::with_capacity(count);
    for i in 0..count {
        let t = (i as f32 + 0.5) / count as f32;
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        let j = (hash_u64(seed.wrapping_add(i as u64 * 17)) - 0.5) * 0.07;
        let age = 1.0 - t;
        let (ax, ay) = (0.50 + 0.045 * (t * 3.4).sin(), 0.06 + t * 0.66);
        let (dx, len, wid, curve) = match habit {
            FoliageLeafHabit::AdultFalcateLanceolatePendulous => (side * (0.24 + j), 0.31 + 0.05 * age, 0.068, side * 0.14),
            FoliageLeafHabit::JuvenileHeteroblasticGlaucousOrbicular => (side * (0.22 + j), 0.22, 0.135, side * 0.04),
            FoliageLeafHabit::AcaciaPhyllodeFalcate => (side * (0.23 + j), 0.29, 0.052, side * 0.17),
            FoliageLeafHabit::CasuarinaCladodeNeedle => (side * (0.27 + j), 0.35, 0.020, side * 0.07),
            FoliageLeafHabit::BanksiaSerratedSclerophyll => (side * (0.25 + j), 0.29, 0.082, side * 0.05),
        };
        blades.push((ax, ay, dx, len, wid, curve, age));
    }

    let min_dim = w.min(h) as f32;
    let rough_base = target_roughness.clamp(0.18, 0.90);

    for y in 0..h {
        let v = (y as f32 + 0.5) / h as f32;
        let stem_x = 0.50 + 0.045 * (v * 3.4).sin();
        let r_stem = 0.0135 * (1.0 - 0.50 * v).max(0.35);
        for x in 0..w {
            let u = (x as f32 + 0.5) / w as f32;
            let idx = y * w + x;
            let n1 = value_noise2(u * 38.0, v * 38.0, seed);
            let n2 = value_noise2(u * 124.0, v * 124.0, seed ^ 0xa5a5_5a5a);

            if (0.03..=0.86).contains(&v) && (u - stem_x).abs() <= r_stem {
                let lat = ((u - stem_x) / r_stem).clamp(-1.0, 1.0);
                let bark_var = 0.80 + 0.36 * n1;
                let cyl_z = (1.0 - lat * lat * 0.85).sqrt();
                let r = (138.0 * bark_var * (0.75 + 0.25 * cyl_z)).clamp(12.0, 252.0) as u8;
                let g = (86.0 * bark_var * (0.75 + 0.25 * cyl_z)).clamp(10.0, 240.0) as u8;
                let b = (54.0 * bark_var * (0.75 + 0.25 * cyl_z)).clamp(8.0, 220.0) as u8;
                albedo[idx] = [r, g, b, 255];
                let nn = norm3([lat * 0.78, (n2 - 0.5) * 0.22, cyl_z], [0.0, 0.0, 1.0]);
                normal_h[idx] = [
                    ((nn[0] * 0.5 + 0.5) * 255.0).round() as u8,
                    ((nn[1] * 0.5 + 0.5) * 255.0).round() as u8,
                    ((nn[2] * 0.5 + 0.5) * 255.0).round() as u8,
                    (175.0 + 70.0 * cyl_z).round() as u8,
                ];
                let ao = (145.0 + 85.0 * cyl_z).round() as u8;
                let rg = ((0.84 + 0.12 * (n2 - 0.5)).clamp(0.10, 0.98) * 255.0).round() as u8;
                orm_sss[idx] = [ao, rg, 0, 32];
                solid_seed[idx] = true;
                continue;
            }

            for &(ax, ay, dx, len, wid, curve, age) in &blades {
                let s = (v - ay) / len;
                if !(0.0..=1.0).contains(&s) { continue; }
                let cx = ax + dx * s + curve * s * s;
                let petiole_t = (s / 0.08).clamp(0.0, 1.0);
                let mut lamina_half = match habit {
                    FoliageLeafHabit::JuvenileHeteroblasticGlaucousOrbicular => wid * (s * std::f32::consts::PI).sin().sqrt(),
                    _ => wid * (s.powf(0.80) * std::f32::consts::PI).sin() * (1.0 - 0.34 * s),
                };
                if habit == FoliageLeafHabit::BanksiaSerratedSclerophyll {
                    lamina_half *= 0.74 + 0.26 * (s * 26.0).sin().abs();
                }
                let half = 0.0055 * (1.0 - petiole_t) + lamina_half.max(0.0045) * petiole_t;
                let dist = (u - cx).abs();
                if dist > half { continue; }

                let edge_px = (half - dist) * min_dim;
                let alpha = if min_dim <= 96.0 || edge_px >= 1.25 {
                    255u8
                } else {
                    ((0.46 + 0.54 * (edge_px / 1.25).clamp(0.0, 1.0)) * 255.0).round() as u8
                };

                let lat = ((u - cx) / half.max(1e-4)).clamp(-1.0, 1.0);
                let alat = lat.abs();
                let midrib_w = (0.13 * (1.0 - 0.55 * s)).max(0.032);
                let midrib = (1.0 - alat / midrib_w).clamp(0.0, 1.0).powi(2);
                let vein2 = match habit {
                    FoliageLeafHabit::AcaciaPhyllodeFalcate | FoliageLeafHabit::CasuarinaCladodeNeedle => {
                        (alat * std::f32::consts::PI * 5.0).cos().abs().powi(6) * (1.0 - 0.35 * alat)
                    }
                    _ => {
                        let phase = s * 22.0 - alat * 5.6;
                        (phase * std::f32::consts::PI).cos().abs().powi(8)
                            * (1.0 - midrib)
                            * (1.0 - (alat - 0.87).max(0.0) * 6.5).clamp(0.0, 1.0)
                    }
                };
                let intra = if matches!(
                    habit,
                    FoliageLeafHabit::AdultFalcateLanceolatePendulous
                        | FoliageLeafHabit::JuvenileHeteroblasticGlaucousOrbicular
                ) {
                    (1.0 - ((alat - 0.86).abs() / 0.048)).clamp(0.0, 1.0).powi(2)
                } else {
                    0.0
                };
                let vein_total = (midrib + 0.68 * vein2 + 0.55 * intra).clamp(0.0, 1.0);
                let oil_gland = ((n2 - 0.68).max(0.0) * 3.1).clamp(0.0, 1.0);
                let margin_blush = ((alat - 0.80).max(0.0) * 4.2 + (s - 0.84).max(0.0) * 3.6).clamp(0.0, 1.0);

                let age_gain = 0.78 + 0.42 * age + 0.24 * (n1 - 0.5);
                let camber_shade = 1.0 - 0.22 * alat * alat;
                let mut cr = leaf_srgb[0] * age_gain * camber_shade + 48.0 * vein_total + 22.0 * oil_gland;
                let mut cg = leaf_srgb[1] * (0.82 + 0.34 * age + 0.20 * (n1 - 0.5)) * camber_shade + 54.0 * vein_total + 26.0 * oil_gland;
                let mut cb = leaf_srgb[2] * (0.86 + 0.24 * (1.0 - age) + 0.18 * (n1 - 0.5)) * camber_shade + 24.0 * vein_total + 10.0 * oil_gland;
                if s < 0.08 {
                    let pt = 1.0 - petiole_t;
                    cr = cr * (1.0 - pt) + 142.0 * pt;
                    cg = cg * (1.0 - pt) + 92.0 * pt;
                    cb = cb * (1.0 - pt) + 56.0 * pt;
                }
                cr = cr * (1.0 - 0.38 * margin_blush) + 162.0 * 0.38 * margin_blush;
                cg = cg * (1.0 - 0.38 * margin_blush) + 104.0 * 0.38 * margin_blush;
                cb = cb * (1.0 - 0.38 * margin_blush) + 58.0 * 0.38 * margin_blush;

                albedo[idx] = [
                    cr.clamp(8.0, 252.0) as u8,
                    cg.clamp(10.0, 252.0) as u8,
                    cb.clamp(8.0, 248.0) as u8,
                    alpha,
                ];

                let vein_rib_slope = (s * 22.0 * std::f32::consts::PI - alat * 5.6 * std::f32::consts::PI).sin() * vein2;
                let nx = -0.64 * lat + 0.24 * lat.signum() * midrib + 0.22 * (n2 - 0.5);
                let ny = -0.34 * (s - 0.42) + 0.30 * vein_rib_slope + 0.22 * (n1 - 0.5);
                let nz = (1.0 - (nx * nx + ny * ny).min(0.86)).sqrt();
                let nn = norm3([nx, ny, nz], [0.0, 0.0, 1.0]);
                let h_tex = (0.34 + 0.32 * (1.0 - alat * alat) + 0.22 * midrib + 0.12 * vein2 + 0.08 * n1).clamp(0.05, 0.98);
                normal_h[idx] = [
                    ((nn[0] * 0.5 + 0.5) * 255.0).round() as u8,
                    ((nn[1] * 0.5 + 0.5) * 255.0).round() as u8,
                    ((nn[2] * 0.5 + 0.5) * 255.0).round() as u8,
                    (h_tex * 255.0).round() as u8,
                ];

                let ao = (0.56 + 0.26 * s + 0.18 * (1.0 - midrib * 0.5) + 0.12 * (n1 - 0.5)).clamp(0.35, 0.99);
                let rough = (rough_base + 0.16 * (1.0 - age) - 0.20 * oil_gland - 0.12 * vein_total + 0.18 * (n2 - 0.5)).clamp(0.12, 0.96);
                let sss = (0.94 - 0.56 * midrib - 0.24 * vein2 + 0.08 * oil_gland - 0.14 * margin_blush).clamp(0.18, 0.98);
                orm_sss[idx] = [
                    (ao * 255.0).round() as u8,
                    (rough * 255.0).round() as u8,
                    0,
                    (sss * 255.0).round() as u8,
                ];
                if alpha >= 128 {
                    solid_seed[idx] = true;
                }
                break;
            }
        }
    }

    let fb_rgb = [leaf_srgb[0] as u8, leaf_srgb[1] as u8, leaf_srgb[2] as u8];
    dilate_rgba_rgb_from_mask(w, h, &solid_seed, &mut albedo, fb_rgb);
    dilate_rgba_rgb_from_mask(w, h, &solid_seed, &mut normal_h, [128, 128, 255]);
    dilate_rgba_rgb_from_mask(w, h, &solid_seed, &mut orm_sss, [210, base_r_u8, 0]);
    for (idx, &inside) in solid_seed.iter().enumerate() {
        if !inside && albedo[idx][3] == 0 {
            orm_sss[idx][3] = 196;
        }
    }

    SprigPbrMaps { width, height, albedo_rgba8: albedo, normal_height_rgba8: normal_h, orm_sss_rgba8: orm_sss }
}

/// Deterministically rasterize an RGBA8 sclerophyll foliage sprig with exact BFS RGB alpha-border dilation.
pub fn rasterize_falcate_sprig_alpha_rgba8(
    width: u32, height: u32, habit: FoliageLeafHabit, seed: u64,
) -> Vec<[u8; 4]> {
    rasterize_falcate_sprig_pbr_maps(width, height, habit, default_linear_foliage_rgb(habit), 0.72, seed).albedo_rgba8
}

/// Summarize alpha coverage and verify zero black-fringe transparent pixels on a foliage sprig card.
pub fn foliage_card_coverage_stats(
    width: u32, height: u32, habit: FoliageLeafHabit, pixels: &[[u8; 4]],
) -> FoliageCardCoverageStats {
    let (mut opaque_pixels, mut transparent_pixels, mut zero_rgb_transparent_pixels) = (0usize, 0usize, 0usize);
    for p in pixels {
        if p[3] > 0 {
            opaque_pixels += 1;
        } else {
            transparent_pixels += 1;
            if p[0] == 0 && p[1] == 0 && p[2] == 0 {
                zero_rgb_transparent_pixels += 1;
            }
        }
    }
    let total = pixels.len().max(1) as f32;
    FoliageCardCoverageStats {
        width, height, habit, opaque_pixels, transparent_pixels,
        zero_rgb_transparent_pixels, coverage_ratio: opaque_pixels as f32 / total,
    }
}
