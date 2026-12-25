// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use etalon_render::spatial_math::camera::sphere_in_frustum;
use etalon_render::studio_story::studio_previs::PrevisPixelGuide64;

use super::math::{
    add3, conjugate_rotor, dot3, mul_mat4_vec4, normalize3, rotate_vector_by_rotor, scale3, sub3,
};
use super::raster_helpers::{compute_motion_uv, shade_linear_surface, RasterTarget};
use super::types::StageEllipsoidPrimitive;

pub(super) fn rasterize_ellipsoid(
    ell: &StageEllipsoidPrimitive,
    rt: &mut RasterTarget<'_>,
) -> bool {
    let rx = ell.half_extents[0].max(1.0e-3);
    let ry = ell.half_extents[1].max(1.0e-3);
    let rz = ell.half_extents[2].max(1.0e-3);
    let bound_r = rx.max(ry).max(rz);
    if !sphere_in_frustum(rt.frustum_planes, ell.center_world, bound_r) {
        return false;
    }

    let mut s_min_x = rt.w_f;
    let mut s_max_x = 0.0f32;
    let mut s_min_y = rt.h_f;
    let mut s_max_y = 0.0f32;
    let mut crosses_near = false;
    for sx in [-rx, rx] {
        for sy in [-ry, ry] {
            for sz in [-rz, rz] {
                let wp = add3(
                    ell.center_world,
                    rotate_vector_by_rotor(ell.orientation_rotor, [sx, sy, sz]),
                );
                let clip = mul_mat4_vec4(rt.cam.view_proj, [wp[0], wp[1], wp[2], 1.0]);
                if clip[3] <= rt.config.near_m {
                    crosses_near = true;
                } else {
                    let px = (0.5 + 0.5 * (clip[0] / clip[3])) * rt.w_f;
                    let py = (0.5 - 0.5 * (clip[1] / clip[3])) * rt.h_f;
                    s_min_x = s_min_x.min(px);
                    s_max_x = s_max_x.max(px);
                    s_min_y = s_min_y.min(py);
                    s_max_y = s_max_y.max(py);
                }
            }
        }
    }

    let (min_x, max_x, min_y, max_y) = if crosses_near {
        (0usize, rt.w - 1, 0usize, rt.h - 1)
    } else {
        let x0 = (s_min_x.floor() as i32 - 1).max(0) as usize;
        let x1 = (s_max_x.ceil() as i32 + 1).min(rt.w as i32 - 1) as usize;
        let y0 = (s_min_y.floor() as i32 - 1).max(0) as usize;
        let y1 = (s_max_y.ceil() as i32 + 1).min(rt.h as i32 - 1) as usize;
        if x0 > x1 || y0 > y1 {
            return false;
        }
        (x0, x1, y0, y1)
    };

    let inv_rotor = conjugate_rotor(ell.orientation_rotor);
    let o_local = rotate_vector_by_rotor(inv_rotor, sub3(rt.cam.eye, ell.center_world));
    let o_s = [o_local[0] / rx, o_local[1] / ry, o_local[2] / rz];
    let c_quad = dot3(o_s, o_s) - 1.0;

    let mut hit_any = false;
    for py in min_y..=max_y {
        let v_uv = ((py as f32) + 0.5) / rt.h_f;
        let ndc_y = 1.0 - 2.0 * v_uv;
        for px in min_x..=max_x {
            let u_uv = ((px as f32) + 0.5) / rt.w_f;
            let ndc_x = 2.0 * u_uv - 1.0;
            let ray_dir = normalize3(add3(
                rt.cam.forward,
                add3(
                    scale3(rt.cam.right, ndc_x * rt.cam.tan_half_fov_x),
                    scale3(rt.cam.up, ndc_y * rt.cam.tan_half_fov_y),
                ),
            ));

            let d_local = rotate_vector_by_rotor(inv_rotor, ray_dir);
            let d_s = [d_local[0] / rx, d_local[1] / ry, d_local[2] / rz];
            let a = dot3(d_s, d_s);
            if a <= 1.0e-12 {
                continue;
            }
            let b = dot3(o_s, d_s);
            let disc = b * b - a * c_quad;
            if disc < 0.0 {
                continue;
            }
            let sqrt_d = disc.sqrt();
            let mut t_hit = (-b - sqrt_d) / a;
            if t_hit <= 0.0 {
                t_hit = (-b + sqrt_d) / a;
            }
            if t_hit <= 0.0 {
                continue;
            }

            let hit_world = add3(rt.cam.eye, scale3(ray_dir, t_hit));
            let depth_m = dot3(sub3(hit_world, rt.cam.eye), rt.cam.forward);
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
            hit_any = true;

            let p_local = add3(o_local, scale3(d_local, t_hit));
            let n_local = normalize3([
                p_local[0] / (rx * rx),
                p_local[1] / (ry * ry),
                p_local[2] / (rz * rz),
            ]);
            let world_normal = normalize3(rotate_vector_by_rotor(ell.orientation_rotor, n_local));

            let prev_world = add3(
                ell.prev_center_world,
                rotate_vector_by_rotor(ell.prev_orientation_rotor, p_local),
            );
            let prev_clip = mul_mat4_vec4(
                rt.prev_cam.view_proj,
                [prev_world[0], prev_world[1], prev_world[2], 1.0],
            );
            let motion_uv = compute_motion_uv([u_uv, v_uv], prev_clip);
            let beauty = shade_linear_surface(
                hit_world,
                world_normal,
                ell.albedo_linear,
                depth_m,
                rt.cam,
                rt.config,
            );

            rt.pixels[px_idx] = PrevisPixelGuide64::from_raw_aov(
                beauty,
                depth_m,
                world_normal,
                motion_uv,
                ell.pose_class_mask,
                1.0,
                ell.asset_id,
                ell.material_id,
                ell.is_protected_natural_person,
            );
        }
    }
    hit_any
}
