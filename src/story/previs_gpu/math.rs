// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use etalon_render::spatial_math::pga::{rotor_from_axis_angle, Motor as EtalonPgaMotor};

#[inline]
pub(super) fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
pub(super) fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
pub(super) fn scale3(v: [f32; 3], s: f32) -> [f32; 3] {
    [v[0] * s, v[1] * s, v[2] * s]
}

#[inline]
pub(super) fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
pub(super) fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
pub(super) fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let len_sq = dot3(v, v);
    if !len_sq.is_finite() || len_sq < 1.0e-12 {
        return [0.0, 1.0, 0.0];
    }
    scale3(v, len_sq.sqrt().recip())
}

#[inline]
pub(super) fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

#[inline]
pub(super) fn lerp4(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}

#[inline]
pub(super) fn mul_mat4_vec4(m: [[f32; 4]; 4], v: [f32; 4]) -> [f32; 4] {
    let mut out = [0.0f32; 4];
    for r in 0..4 {
        out[r] = m[0][r] * v[0] + m[1][r] * v[1] + m[2][r] * v[2] + m[3][r] * v[3];
    }
    out
}

#[inline]
pub(super) fn read_f32_le(bytes: &[u8], offset: usize) -> f32 {
    f32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

#[inline]
pub(super) fn read_u16_le(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

pub(super) fn rotate_vector_by_rotor(rotor: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    EtalonPgaMotor::from_rotor(rotor).transform_vector(v)
}

pub(super) fn conjugate_rotor(rotor: [f32; 4]) -> [f32; 4] {
    [rotor[0], -rotor[1], -rotor[2], -rotor[3]]
}

pub(super) fn shortest_arc_rotor(from: [f32; 3], to: [f32; 3]) -> [f32; 4] {
    let a = normalize3(from);
    let b = normalize3(to);
    let d = dot3(a, b);
    if d > 0.9999 {
        return [1.0, 0.0, 0.0, 0.0];
    }
    if d < -0.9999 {
        let orth = if a[0].abs() < 0.8 {
            cross3(a, [1.0, 0.0, 0.0])
        } else {
            cross3(a, [0.0, 1.0, 0.0])
        };
        return rotor_from_axis_angle(normalize3(orth), std::f32::consts::PI);
    }
    let axis = normalize3(cross3(a, b));
    let angle = d.clamp(-1.0, 1.0).acos();
    rotor_from_axis_angle(axis, angle)
}
