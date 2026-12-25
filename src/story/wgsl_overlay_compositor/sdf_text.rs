// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0).max(1.0e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
pub(super) fn sd_rounded_rect_px(p: [f32; 2], min_px: [f32; 2], max_px: [f32; 2], r_px: f32) -> f32 {
    let cx = 0.5 * (min_px[0] + max_px[0]);
    let cy = 0.5 * (min_px[1] + max_px[1]);
    let hx = (0.5 * (max_px[0] - min_px[0]) - r_px).max(0.0);
    let hy = (0.5 * (max_px[1] - min_px[1]) - r_px).max(0.0);
    let qx = (p[0] - cx).abs() - hx;
    let qy = (p[1] - cy).abs() - hy;
    let out_len = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    let in_d = qx.max(qy).min(0.0);
    out_len + in_d - r_px
}

#[inline]
pub(super) fn sd_segment_px(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let pax = p[0] - a[0];
    let pay = p[1] - a[1];
    let bax = b[0] - a[0];
    let bay = b[1] - a[1];
    let len2 = (bax * bax + bay * bay).max(1.0e-6);
    let h = ((pax * bax + pay * bay) / len2).clamp(0.0, 1.0);
    let dx = pax - bax * h;
    let dy = pay - bay * h;
    (dx * dx + dy * dy).sqrt()
}

#[inline]
pub(super) fn aa_cov_px(sd_px: f32) -> f32 {
    1.0 - smoothstep(-0.65, 0.65, sd_px)
}

#[inline]
pub(super) fn blend_over_linear(dst: [f32; 4], src_rgb: [f32; 3], alpha: f32) -> [f32; 4] {
    let a = alpha.clamp(0.0, 1.0);
    [
        dst[0] * (1.0 - a) + src_rgb[0].max(0.0) * a,
        dst[1] * (1.0 - a) + src_rgb[1].max(0.0) * a,
        dst[2] * (1.0 - a) + src_rgb[2].max(0.0) * a,
        (dst[3] + a * (1.0 - dst[3])).clamp(0.0, 1.0),
    ]
}

fn glyph_5x7_rows_extended(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'D' => [0b11100, 0b10010, 0b10001, 0b10001, 0b10001, 0b10010, 0b11100],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        'J' => [0b00111, 0b00010, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100],
        'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
        'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b01110, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110],
        ':' => [0b00000, 0b00100, 0b00100, 0b00000, 0b00100, 0b00100, 0b00000],
        '.' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00100, 0b00100],
        ',' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00100, 0b00100, 0b01000],
        '-' => [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000],
        '_' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b11111],
        '/' => [0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000],
        '+' => [0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000],
        '!' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00000, 0b00100],
        '?' => [0b01110, 0b10001, 0b00010, 0b00100, 0b00100, 0b00000, 0b00100],
        '%' => [0b11001, 0b11010, 0b00010, 0b00100, 0b01000, 0b01011, 0b10011],
        '(' => [0b00010, 0b00100, 0b01000, 0b01000, 0b01000, 0b00100, 0b00010],
        ')' => [0b01000, 0b00100, 0b00010, 0b00010, 0b00010, 0b00100, 0b01000],
        ' ' => [0; 7],
        _ => [0b00000, 0b01110, 0b01010, 0b01010, 0b01110, 0b00000, 0b00000],
    }
}

pub(super) fn draw_text_linear_rgba(
    frame: &mut [[f32; 4]],
    width: usize,
    height: usize,
    x0: usize,
    y0: usize,
    max_x: usize,
    text: &str,
    fg_linear: [f32; 3],
    halo_linear: Option<[f32; 3]>,
) {
    let mut cx = x0;
    for ch in text.chars() {
        if cx + 5 >= max_x {
            break;
        }
        let rows = glyph_5x7_rows_extended(ch);
        if let Some(halo) = halo_linear {
            for (ry, &mask) in rows.iter().enumerate() {
                for rx in 0..5 {
                    if (mask & (1 << (4 - rx))) != 0 {
                        let gx = cx + rx;
                        let gy = y0 + ry;
                        for dy in [-1i32, 0, 1] {
                            for dx in [-1i32, 0, 1] {
                                if dx == 0 && dy == 0 {
                                    continue;
                                }
                                let nx = gx as i32 + dx;
                                let ny = gy as i32 + dy;
                                if nx >= 0
                                    && ny >= 0
                                    && (nx as usize) < max_x.min(width)
                                    && (ny as usize) < height
                                {
                                    let idx = (ny as usize) * width + (nx as usize);
                                    frame[idx] = blend_over_linear(frame[idx], halo, 0.45);
                                }
                            }
                        }
                    }
                }
            }
        }
        for (ry, &mask) in rows.iter().enumerate() {
            let py = y0 + ry;
            if py >= height {
                continue;
            }
            for rx in 0..5 {
                if (mask & (1 << (4 - rx))) != 0 {
                    let px = cx + rx;
                    if px < max_x.min(width) {
                        let idx = py * width + px;
                        frame[idx] = blend_over_linear(frame[idx], fg_linear, 1.0);
                    }
                }
            }
        }
        cx += 6;
    }
}
