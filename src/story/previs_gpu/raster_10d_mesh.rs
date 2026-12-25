// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use etalon_render::spatial_math::camera::sphere_in_frustum;
use etalon_render::studio_story::studio_previs::PrevisPixelGuide64;
use qualia_core_db::render::portal_load_10d::decode_load_10d_with_emf;

use super::holo_and_shot::inspect_10d_holo_metadata;
use super::math::{add3, cross3, dot3, mul_mat4_vec4, normalize3, scale3, sub3};
use super::raster_helpers::{
    clip_polygon_against_frustum, compute_motion_uv, edge_2d, shade_linear_surface, ClipVertex,
    RasterTarget,
};
use super::types::StageAssetInstance;

pub(super) fn rasterize_10d_instance(
    inst: &StageAssetInstance<'_>,
    rt: &mut RasterTarget<'_>,
    triangles_submitted: &mut usize,
    triangles_clipped_and_drawn: &mut usize,
) -> Result<(), String> {
    let gpu_bufs = decode_load_10d_with_emf(inst.container_10d_bytes, false, None)
        .map_err(|e| format!("decode .10d asset {} failed: {e}", inst.asset_id))?;
    if gpu_bufs.governance_refused {
        return Err(format!(
            "10d asset {} failed fail-closed governance attestation check",
            inst.asset_id
        ));
    }
    if gpu_bufs.positions.is_empty() || gpu_bufs.indices.len() < 3 {
        return Ok(());
    }

    let holo_meta = inspect_10d_holo_metadata(inst.container_10d_bytes)?;
    let default_albedo = holo_meta
        .as_ref()
        .map(|m| m.spectral_albedo_linear)
        .unwrap_or(inst.fallback_albedo);

    let mut bmin = [f32::INFINITY; 3];
    let mut bmax = [f32::NEG_INFINITY; 3];
    let mut world_positions = Vec::with_capacity(gpu_bufs.positions.len());
    let mut prev_world_positions = Vec::with_capacity(gpu_bufs.positions.len());
    let prev_motor = inst.prev_model_motor.unwrap_or(inst.model_motor);

    for &local_p in &gpu_bufs.positions {
        let wp = inst.model_motor.transform_point(local_p);
        let pwp = prev_motor.transform_point(local_p);
        for axis in 0..3 {
            bmin[axis] = bmin[axis].min(wp[axis]);
            bmax[axis] = bmax[axis].max(wp[axis]);
        }
        world_positions.push(wp);
        prev_world_positions.push(pwp);
    }
    let bcenter = scale3(add3(bmin, bmax), 0.5);
    let half_diag = scale3(sub3(bmax, bmin), 0.5);
    let radius = dot3(half_diag, half_diag).sqrt().max(0.05);
    if !sphere_in_frustum(rt.frustum_planes, bcenter, radius) {
        return Ok(());
    }

    for tri in gpu_bufs.indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if i0 >= world_positions.len()
            || i1 >= world_positions.len()
            || i2 >= world_positions.len()
        {
            continue;
        }
        *triangles_submitted += 1;

        let p0 = world_positions[i0];
        let p1 = world_positions[i1];
        let p2 = world_positions[i2];
        let face_n = normalize3(cross3(sub3(p1, p0), sub3(p2, p0)));

        let vert_normal = |idx: usize| -> [f32; 3] {
            if let Some(ref norms) = gpu_bufs.normals {
                if let Some(&n) = norms.get(idx) {
                    return normalize3(inst.model_motor.transform_vector(n));
                }
            }
            face_n
        };
        let vert_albedo = |idx: usize| -> [f32; 3] {
            if let Some(c) = gpu_bufs.colors.get(idx) {
                return [c[0].max(0.0), c[1].max(0.0), c[2].max(0.0)];
            }
            if let Some(mat) = gpu_bufs.materials.first() {
                return [
                    mat.base_color[0].max(0.0),
                    mat.base_color[1].max(0.0),
                    mat.base_color[2].max(0.0),
                ];
            }
            default_albedo
        };

        let make_clip_v = |idx: usize| -> ClipVertex {
            let wp = world_positions[idx];
            let pwp = prev_world_positions[idx];
            ClipVertex {
                clip: mul_mat4_vec4(rt.cam.view_proj, [wp[0], wp[1], wp[2], 1.0]),
                prev_clip: mul_mat4_vec4(rt.prev_cam.view_proj, [pwp[0], pwp[1], pwp[2], 1.0]),
                world_pos: wp,
                world_normal: vert_normal(idx),
                albedo: vert_albedo(idx),
            }
        };

        let clipped_poly =
            clip_polygon_against_frustum([make_clip_v(i0), make_clip_v(i1), make_clip_v(i2)]);
        if clipped_poly.len() < 3 {
            continue;
        }

        for k in 1..(clipped_poly.len() - 1) {
            let v0 = clipped_poly[0];
            let mut v1 = clipped_poly[k];
            let mut v2 = clipped_poly[k + 1];

            if v0.clip[3] <= 1.0e-5 || v1.clip[3] <= 1.0e-5 || v2.clip[3] <= 1.0e-5 {
                continue;
            }

            let to_screen = |v: &ClipVertex| -> [f32; 2] {
                let nx = v.clip[0] / v.clip[3];
                let ny = v.clip[1] / v.clip[3];
                [(0.5 + 0.5 * nx) * rt.w_f, (0.5 - 0.5 * ny) * rt.h_f]
            };

            let s0 = to_screen(&v0);
            let mut s1 = to_screen(&v1);
            let mut s2 = to_screen(&v2);
            let mut area = edge_2d(s0, s1, s2);

            if area.abs() < 1.0e-4 {
                continue;
            }
            if area > 0.0 && !inst.double_sided {
                continue;
            }
            if area < 0.0 {
                core::mem::swap(&mut v1, &mut v2);
                core::mem::swap(&mut s1, &mut s2);
                area = -area;
            }

            let inv_area = 1.0 / area;
            let min_x = (s0[0].min(s1[0]).min(s2[0]).floor() as i32).max(0) as usize;
            let max_x =
                (s0[0].max(s1[0]).max(s2[0]).ceil() as i32).min(rt.w as i32 - 1) as usize;
            let min_y = (s0[1].min(s1[1]).min(s2[1]).floor() as i32).max(0) as usize;
            let max_y =
                (s0[1].max(s1[1]).max(s2[1]).ceil() as i32).min(rt.h as i32 - 1) as usize;
            if min_x > max_x || min_y > max_y {
                continue;
            }

            *triangles_clipped_and_drawn += 1;
            let inv_w0 = 1.0 / v0.clip[3];
            let inv_w1 = 1.0 / v1.clip[3];
            let inv_w2 = 1.0 / v2.clip[3];

            for py in min_y..=max_y {
                let sy = (py as f32) + 0.5;
                let v_uv = sy / rt.h_f;
                for px in min_x..=max_x {
                    let sx = (px as f32) + 0.5;
                    let p = [sx, sy];
                    let w0 = edge_2d(s1, s2, p);
                    let w1 = edge_2d(s2, s0, p);
                    let w2 = edge_2d(s0, s1, p);
                    if w0 < -1.0e-4 || w1 < -1.0e-4 || w2 < -1.0e-4 {
                        continue;
                    }

                    let b0 = w0 * inv_area;
                    let b1 = w1 * inv_area;
                    let b2 = w2 * inv_area;
                    let inv_w = b0 * inv_w0 + b1 * inv_w1 + b2 * inv_w2;
                    if inv_w <= 1.0e-6 {
                        continue;
                    }
                    let depth_m = 1.0 / inv_w;
                    if depth_m < rt.config.near_m || depth_m > rt.config.far_m {
                        continue;
                    }

                    let px_idx = py * rt.w + px;
                    if depth_m >= rt.depth_buf[px_idx] {
                        continue;
                    }
                    if rt.depth_buf[px_idx].is_infinite() {
                        *rt.pixels_covered += 1;
                    }
                    rt.depth_buf[px_idx] = depth_m;

                    let interp3 = |a0: [f32; 3], a1: [f32; 3], a2: [f32; 3]| -> [f32; 3] {
                        [
                            depth_m
                                * (b0 * a0[0] * inv_w0
                                    + b1 * a1[0] * inv_w1
                                    + b2 * a2[0] * inv_w2),
                            depth_m
                                * (b0 * a0[1] * inv_w0
                                    + b1 * a1[1] * inv_w1
                                    + b2 * a2[1] * inv_w2),
                            depth_m
                                * (b0 * a0[2] * inv_w0
                                    + b1 * a1[2] * inv_w1
                                    + b2 * a2[2] * inv_w2),
                        ]
                    };
                    let world_pos = interp3(v0.world_pos, v1.world_pos, v2.world_pos);
                    let mut world_normal =
                        normalize3(interp3(v0.world_normal, v1.world_normal, v2.world_normal));
                    if inst.double_sided && dot3(world_normal, sub3(rt.cam.eye, world_pos)) < 0.0
                    {
                        world_normal = scale3(world_normal, -1.0);
                    }
                    let albedo = interp3(v0.albedo, v1.albedo, v2.albedo);
                    let prev_clip = [
                        depth_m
                            * (b0 * v0.prev_clip[0] * inv_w0
                                + b1 * v1.prev_clip[0] * inv_w1
                                + b2 * v2.prev_clip[0] * inv_w2),
                        depth_m
                            * (b0 * v0.prev_clip[1] * inv_w0
                                + b1 * v1.prev_clip[1] * inv_w1
                                + b2 * v2.prev_clip[1] * inv_w2),
                        depth_m
                            * (b0 * v0.prev_clip[2] * inv_w0
                                + b1 * v1.prev_clip[2] * inv_w1
                                + b2 * v2.prev_clip[2] * inv_w2),
                        depth_m
                            * (b0 * v0.prev_clip[3] * inv_w0
                                + b1 * v1.prev_clip[3] * inv_w1
                                + b2 * v2.prev_clip[3] * inv_w2),
                    ];
                    let u_uv = sx / rt.w_f;
                    let motion_uv = compute_motion_uv([u_uv, v_uv], prev_clip);
                    let beauty = shade_linear_surface(
                        world_pos,
                        world_normal,
                        albedo,
                        depth_m,
                        rt.cam,
                        rt.config,
                    );

                    rt.pixels[px_idx] = PrevisPixelGuide64::from_raw_aov(
                        beauty,
                        depth_m,
                        world_normal,
                        motion_uv,
                        inst.pose_class_mask,
                        1.0,
                        inst.asset_id,
                        inst.material_id,
                        inst.is_protected_natural_person,
                    );
                }
            }
        }
    }

    Ok(())
}
