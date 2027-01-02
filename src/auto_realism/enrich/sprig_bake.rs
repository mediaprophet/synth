// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
// Human-rights, human-dignity, human-agency, and Permissive Commons vocabulary exclusively.

//! High-resolution (`512` / `1024` / `2048`) PBR KTX2 mip-pyramid and PNG open-master bakers
//! for solid SVT DAG surfaces and `>= 1024×1024` alpha-masked botanical sprig foliage cards.

use crate::auto_realism::biosphere_guilds::{BiosphereGuild, BiosphereGuildProfile};
use crate::auto_realism::sclerophyll::{
    default_linear_foliage_rgb, foliage_card_coverage_stats, rasterize_falcate_sprig_pbr_maps,
    FoliageCardCoverageStats, FoliageLeafHabit,
};
use crate::story::previs_gpu::encode_rgba8_png;
use asset_production_vibe::svt_dag_cook::{cook_dag_tile, SvtPbrChannel, SvtTileRequest};
use asset_production_vibe::svt_dag_recipe::MaterialDagRecipe;
use asset_production_vibe::svt_exr::encode_openexr2_rgba16f;
use asset_production_vibe::svt_ktx2::{encode_svt_ktx2, SvtKtx2Metadata};
use qualia_core_db::container_10d::MaterialRecord;

pub(super) struct BakedChannelPair {
    pub ktx2_bytes: Vec<u8>,
    pub png_bytes: Option<Vec<u8>>,
}

pub(super) struct BakedMaterialTextures {
    pub resolution: u32,
    pub albedo: BakedChannelPair,
    pub normal: BakedChannelPair,
    pub orm: BakedChannelPair,
    pub exr_16bit: Option<Vec<u8>>,
    pub foliage_stats: Option<FoliageCardCoverageStats>,
}

#[inline]
fn srgb_to_linear(u: u8) -> f32 {
    let c = f32::from(u) / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

#[inline]
fn linear_to_srgb_u8(l: f32) -> u8 {
    let c = l.clamp(0.0, 1.0);
    let s = if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    (s.clamp(0.0, 1.0) * 255.0).round() as u8
}

pub(super) fn resolve_foliage_leaf_habit(bp: Option<&BiosphereGuildProfile>) -> FoliageLeafHabit {
    if let Some(sp) = bp.and_then(|b| b.sclerophyll_profile.as_ref()) {
        return sp.leaf_habit;
    }
    match bp.map(|b| b.guild) {
        Some(BiosphereGuild::GymnospermConiferCycad) => FoliageLeafHabit::CasuarinaCladodeNeedle,
        Some(BiosphereGuild::MonocotGrassBambooPalm) => FoliageLeafHabit::AcaciaPhyllodeFalcate,
        Some(BiosphereGuild::PteridophyteFern) => FoliageLeafHabit::BanksiaSerratedSclerophyll,
        Some(
            BiosphereGuild::TropicalRainforestMegaphyll
            | BiosphereGuild::TemperateBroadleafDeciduous,
        ) => FoliageLeafHabit::JuvenileHeteroblasticGlaucousOrbicular,
        _ => FoliageLeafHabit::AdultFalcateLanceolatePendulous,
    }
}

fn flatten_rgba8(px: &[[u8; 4]]) -> Vec<u8> {
    let mut flat = Vec::with_capacity(px.len() * 4);
    for p in px {
        flat.extend_from_slice(p);
    }
    flat
}

fn downsample_mip_2x(
    w: u32,
    h: u32,
    src: &[[u8; 4]],
    channel: SvtPbrChannel,
    alpha_cutoff_and_cov: Option<(f32, f64)>,
) -> (u32, u32, Vec<[u8; 4]>) {
    let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
    let n_dst = (nw * nh) as usize;
    let mut dst = Vec::with_capacity(n_dst);
    let mut raw_alpha = if alpha_cutoff_and_cov.is_some() { Vec::with_capacity(n_dst) } else { Vec::new() };

    for y in 0..nh {
        for x in 0..nw {
            let mut acc = [0.0f32; 4];
            let mut w_rgb = 0.0f32;
            let mut cnt = 0.0f32;
            for dy in 0..2 {
                let sy = (y * 2 + dy).min(h - 1);
                for dx in 0..2 {
                    let sx = (x * 2 + dx).min(w - 1);
                    let p = src[(sy * w + sx) as usize];
                    let a = f32::from(p[3]) / 255.0;
                    match channel {
                        SvtPbrChannel::Albedo => {
                            let wt = if alpha_cutoff_and_cov.is_some() { 0.05 + 0.95 * a } else { 1.0 };
                            acc[0] += srgb_to_linear(p[0]) * wt;
                            acc[1] += srgb_to_linear(p[1]) * wt;
                            acc[2] += srgb_to_linear(p[2]) * wt;
                            acc[3] += a;
                            w_rgb += wt;
                        }
                        SvtPbrChannel::NormalHeight => {
                            acc[0] += f32::from(p[0]) / 127.5 - 1.0;
                            acc[1] += f32::from(p[1]) / 127.5 - 1.0;
                            acc[2] += f32::from(p[2]) / 127.5 - 1.0;
                            acc[3] += a;
                        }
                        SvtPbrChannel::Orm => {
                            for c in 0..4 {
                                acc[c] += f32::from(p[c]) / 255.0;
                            }
                        }
                    }
                    cnt += 1.0;
                }
            }
            let inv = 1.0 / cnt.max(1.0);
            match channel {
                SvtPbrChannel::Albedo => {
                    let inv_rgb = 1.0 / w_rgb.max(1e-6);
                    let a_avg = (acc[3] * inv).clamp(0.0, 1.0);
                    if alpha_cutoff_and_cov.is_some() {
                        raw_alpha.push(a_avg);
                    }
                    dst.push([
                        linear_to_srgb_u8(acc[0] * inv_rgb),
                        linear_to_srgb_u8(acc[1] * inv_rgb),
                        linear_to_srgb_u8(acc[2] * inv_rgb),
                        (a_avg * 255.0).round() as u8,
                    ]);
                }
                SvtPbrChannel::NormalHeight => {
                    let (mut nx, mut ny, mut nz) = (acc[0] * inv, acc[1] * inv, acc[2] * inv);
                    let len = (nx * nx + ny * ny + nz * nz).sqrt();
                    if len > 1e-6 {
                        nx /= len;
                        ny /= len;
                        nz /= len;
                    } else {
                        (nx, ny, nz) = (0.0, 0.0, 1.0);
                    }
                    dst.push([
                        ((nx * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8,
                        ((ny * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8,
                        ((nz * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8,
                        ((acc[3] * inv).clamp(0.0, 1.0) * 255.0).round() as u8,
                    ]);
                }
                SvtPbrChannel::Orm => {
                    dst.push([
                        ((acc[0] * inv).clamp(0.0, 1.0) * 255.0).round() as u8,
                        ((acc[1] * inv).clamp(0.0, 1.0) * 255.0).round() as u8,
                        ((acc[2] * inv).clamp(0.0, 1.0) * 255.0).round() as u8,
                        ((acc[3] * inv).clamp(0.0, 1.0) * 255.0).round() as u8,
                    ]);
                }
            }
        }
    }

    if let Some((cutoff, target_cov_ratio)) = alpha_cutoff_and_cov {
        let target_cnt = target_cov_ratio * (raw_alpha.len() as f64);
        let (mut lo, mut hi) = (0.0f32, 8.0f32);
        for _ in 0..20 {
            let mid = 0.5 * (lo + hi);
            let cnt = raw_alpha
                .iter()
                .filter(|&&a| ((a * mid).clamp(0.0, 1.0) * 255.0).round() / 255.0 >= cutoff)
                .count() as f64;
            if cnt > target_cnt { hi = mid; } else { lo = mid; }
        }
        let scale = 0.5 * (lo + hi);
        for (p, &a) in dst.iter_mut().zip(raw_alpha.iter()) {
            p[3] = ((a * scale).clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
    (nw, nh, dst)
}

fn encode_channel_ktx2_and_png(
    res: u32,
    target_res: u32,
    tile_size: u32,
    tier_profile: &str,
    recipe_sha: &str,
    channel: SvtPbrChannel,
    base_px: &[[u8; 4]],
    alpha_mask_cutoff: Option<f32>,
    emit_png: bool,
) -> Result<BakedChannelPair, String> {
    let base_flat = flatten_rgba8(base_px);
    let png_bytes = if emit_png {
        Some(encode_rgba8_png(res, res, &base_flat)?)
    } else {
        None
    };
    let cov = alpha_mask_cutoff.map(|cutoff| {
        let passed = base_px.iter().filter(|p| f32::from(p[3]) / 255.0 >= cutoff).count();
        (cutoff, passed as f64 / (base_px.len().max(1) as f64))
    });

    let mut mip_levels = Vec::new();
    mip_levels.push(base_flat);
    let (mut cw, mut ch) = (res, res);
    let mut cur: Option<Vec<[u8; 4]>> = None;
    while cw > 1 || ch > 1 {
        let src = cur.as_deref().unwrap_or(base_px);
        let (nw, nh, next) = downsample_mip_2x(cw, ch, src, channel, cov);
        mip_levels.push(flatten_rgba8(&next));
        cw = nw;
        ch = nh;
        cur = Some(next);
    }

    let meta = SvtKtx2Metadata {
        vk_format: channel.vk_format(),
        base_width: res,
        base_height: res,
        tile_size,
        virtual_width: res,
        virtual_height: res,
        udim_cols: 1,
        udim_rows: 1,
        target_virtual_width: Some(target_res.max(res)),
        target_virtual_height: Some(target_res.max(res)),
        tier_profile: tier_profile.to_string(),
        dag_sha256: Some(recipe_sha.to_string()),
        channel: Some(channel.as_str().to_string()),
    };
    let ktx2_bytes = encode_svt_ktx2(&meta, &mip_levels)?;
    Ok(BakedChannelPair { ktx2_bytes, png_bytes })
}

pub(super) fn bake_foliage_sprig_material_maps(
    mat: &MaterialRecord,
    bp: Option<&BiosphereGuildProfile>,
    base_res: u32,
    target_res: u32,
    tile_size: u32,
    tier_profile: &str,
    recipe_sha: &str,
    dag_seed: u64,
    emit_png: bool,
    emit_exr_16bit: bool,
) -> Result<BakedMaterialTextures, String> {
    let sprig_res = base_res;
    let habit = resolve_foliage_leaf_habit(bp);
    let is_legacy_white = mat.base_color.iter().take(3).all(|&c| (c - 1.0).abs() < 1e-4);
    let linear_rgb = if is_legacy_white {
        bp.and_then(|b| b.sclerophyll_profile.as_ref())
            .map_or_else(|| default_linear_foliage_rgb(habit), |sp| sp.foliage_albedo_rgb)
    } else {
        [mat.base_color[0], mat.base_color[1], mat.base_color[2]]
    };

    let maps = rasterize_falcate_sprig_pbr_maps(sprig_res, sprig_res, habit, linear_rgb, mat.roughness, dag_seed);
    let stats = foliage_card_coverage_stats(sprig_res, sprig_res, habit, &maps.albedo_rgba8);
    let cutoff = mat.alpha_cutoff.clamp(0.10, 0.90);

    let albedo = encode_channel_ktx2_and_png(
        sprig_res, target_res, tile_size, tier_profile, recipe_sha,
        SvtPbrChannel::Albedo, &maps.albedo_rgba8, Some(cutoff), emit_png,
    )?;
    let normal = encode_channel_ktx2_and_png(
        sprig_res, target_res, tile_size, tier_profile, recipe_sha,
        SvtPbrChannel::NormalHeight, &maps.normal_height_rgba8, None, emit_png,
    )?;
    let orm = encode_channel_ktx2_and_png(
        sprig_res, target_res, tile_size, tier_profile, recipe_sha,
        SvtPbrChannel::Orm, &maps.orm_sss_rgba8, None, emit_png,
    )?;
    let exr_16bit = if emit_exr_16bit {
        let linear: Vec<[f32; 4]> = maps.albedo_rgba8.iter().zip(maps.normal_height_rgba8.iter())
            .map(|(a, nh)| [srgb_to_linear(a[0]), srgb_to_linear(a[1]), srgb_to_linear(a[2]), f32::from(nh[3]) / 255.0])
            .collect();
        Some(encode_openexr2_rgba16f(sprig_res, sprig_res, &linear)?)
    } else {
        None
    };

    Ok(BakedMaterialTextures {
        resolution: sprig_res,
        albedo,
        normal,
        orm,
        exr_16bit,
        foliage_stats: Some(stats),
    })
}

pub(super) fn bake_solid_dag_material_maps(
    recipe: &MaterialDagRecipe,
    recipe_sha: &str,
    base_res: u32,
    target_res: u32,
    tile_size: u32,
    tier_profile: &str,
    emit_png: bool,
    emit_exr_16bit: bool,
) -> Result<BakedMaterialTextures, String> {
    let n_px = (base_res * base_res) as usize;
    let mut albedo_px = vec![[0u8; 4]; n_px];
    let mut normal_px = vec![[0u8; 4]; n_px];
    let mut orm_px = vec![[0u8; 4]; n_px];
    let mut exr_px = if emit_exr_16bit { vec![[0.0f32; 4]; n_px] } else { Vec::new() };

    let tiles_per_side = base_res.div_ceil(tile_size);
    for ty in 0..tiles_per_side {
        for tx in 0..tiles_per_side {
            let tile = cook_dag_tile(
                recipe,
                &SvtTileRequest {
                    virtual_width: base_res,
                    virtual_height: base_res,
                    mip: 0,
                    tile_x: tx,
                    tile_y: ty,
                    tile_size,
                    udim_u: 0,
                    udim_v: 0,
                },
            )?;
            for py in 0..tile.height {
                let dst_y = ty * tile_size + py;
                for px in 0..tile.width {
                    let dst_x = tx * tile_size + px;
                    let di = (dst_y * base_res + dst_x) as usize;
                    let si = (py * tile.width + px) as usize;
                    albedo_px[di] = tile.albedo_rgba8[si];
                    normal_px[di] = tile.normal_height_rgba8[si];
                    orm_px[di] = tile.orm_rgba8[si];
                    if emit_exr_16bit {
                        exr_px[di] = tile.linear_hdr_rgba[si];
                    }
                }
            }
        }
    }

    let albedo = encode_channel_ktx2_and_png(
        base_res, target_res, tile_size, tier_profile, recipe_sha, SvtPbrChannel::Albedo, &albedo_px, None, emit_png,
    )?;
    let normal = encode_channel_ktx2_and_png(
        base_res, target_res, tile_size, tier_profile, recipe_sha, SvtPbrChannel::NormalHeight, &normal_px, None, emit_png,
    )?;
    let orm = encode_channel_ktx2_and_png(
        base_res, target_res, tile_size, tier_profile, recipe_sha, SvtPbrChannel::Orm, &orm_px, None, emit_png,
    )?;
    let exr_16bit = if emit_exr_16bit {
        Some(encode_openexr2_rgba16f(base_res, base_res, &exr_px)?)
    } else {
        None
    };

    Ok(BakedMaterialTextures {
        resolution: base_res,
        albedo,
        normal,
        orm,
        exr_16bit,
        foliage_stats: None,
    })
}
