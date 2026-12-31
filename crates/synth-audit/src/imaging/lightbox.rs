// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Pure-Rust labeled "Light-Box" contact-sheet PNG compositor with an embedded
//! 5×7 ASCII bitmap font (zero external font or image-library dependencies).

use anyhow::{bail, Context, Result};
use png::{BitDepth, ColorType, Encoder};

use super::triage::RawTile;
use super::{TileStatus, TileTriageResult};
use crate::browser::visual::decode_png_rgba;

const CELL_W: usize = 256;
const CELL_H: usize = 256;
const HEADER_H: usize = 24;
const BORDER: usize = 4;
const GUTTER: usize = 12;

const BG_SLATE: [u8; 4] = [0x18, 0x1c, 0x22, 0xff];
const HEADER_BG: [u8; 4] = [0x22, 0x28, 0x31, 0xff];
const CELL_CANVAS_BG: [u8; 4] = [0x12, 0x15, 0x1a, 0xff];
const TEXT_FG: [u8; 4] = [0xf0, 0xf4, 0xf8, 0xff];
const TEXT_PASS: [u8; 4] = [0x58, 0xd6, 0x8d, 0xff];
const TEXT_WARN: [u8; 4] = [0xf8, 0xc4, 0x71, 0xff];
const TEXT_FAIL: [u8; 4] = [0xf1, 0x94, 0x8a, 0xff];

fn status_border_color(status: TileStatus) -> [u8; 4] {
    match status {
        TileStatus::Pass => [0x2e, 0xcc, 0x71, 0xff],
        TileStatus::Warn => [0xf3, 0x9c, 0x12, 0xff],
        TileStatus::Fail => [0xe7, 0x4c, 0x3c, 0xff],
    }
}

fn status_text_color(status: TileStatus) -> [u8; 4] {
    match status {
        TileStatus::Pass => TEXT_PASS,
        TileStatus::Warn => TEXT_WARN,
        TileStatus::Fail => TEXT_FAIL,
    }
}

/// Built-in 5×7 uppercase ASCII bitmap font. Each byte holds 5 horizontal bits
/// (`0b10000` = leftmost column, `0b00001` = rightmost column).
fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1C, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1C],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x12, 0x12, 0x0C],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        '3' => [0x1E, 0x01, 0x01, 0x0E, 0x01, 0x01, 0x1E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        '-' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00],
        '_' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x1F],
        ':' => [0x00, 0x04, 0x04, 0x00, 0x04, 0x04, 0x00],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C],
        '/' => [0x01, 0x01, 0x02, 0x04, 0x08, 0x10, 0x10],
        '=' => [0x00, 0x00, 0x1F, 0x00, 0x1F, 0x00, 0x00],
        ' ' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        _ => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
    }
}

fn fill_rect(
    buf: &mut [u8],
    canvas_w: usize,
    canvas_h: usize,
    x0: usize,
    y0: usize,
    w: usize,
    h: usize,
    color: [u8; 4],
) {
    let x_end = x0.saturating_add(w).min(canvas_w);
    let y_end = y0.saturating_add(h).min(canvas_h);
    for y in y0..y_end {
        let row = y * canvas_w;
        for x in x0..x_end {
            let p = (row + x) * 4;
            buf[p..p + 4].copy_from_slice(&color);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_text(
    buf: &mut [u8],
    canvas_w: usize,
    canvas_h: usize,
    start_x: usize,
    start_y: usize,
    max_x: usize,
    text: &str,
    color: [u8; 4],
) {
    let mut cursor_x = start_x;
    for ch in text.chars() {
        if cursor_x + 5 > max_x || cursor_x + 5 > canvas_w {
            break;
        }
        let rows = glyph_5x7(ch);
        for (ry, bits) in rows.iter().enumerate() {
            let py = start_y + ry;
            if py >= canvas_h {
                continue;
            }
            let row = py * canvas_w;
            for rx in 0..5usize {
                if (bits >> (4 - rx)) & 1 != 0 {
                    let px = cursor_x + rx;
                    if px < canvas_w {
                        let p = (row + px) * 4;
                        buf[p..p + 4].copy_from_slice(&color);
                    }
                }
            }
        }
        cursor_x += 6;
    }
}

fn blit_nearest_alpha_over(
    dst: &mut [u8],
    dst_w: usize,
    dst_x: usize,
    dst_y: usize,
    box_w: usize,
    box_h: usize,
    src: &[u8],
    src_w: u32,
    src_h: u32,
) {
    if src_w == 0 || src_h == 0 || box_w == 0 || box_h == 0 {
        return;
    }
    let sw = src_w as usize;
    let sh = src_h as usize;
    for y in 0..box_h {
        let sy = (y * sh) / box_h;
        let d_row = (dst_y + y) * dst_w;
        let s_row = sy * sw;
        for x in 0..box_w {
            let sx = (x * sw) / box_w;
            let sp = (s_row + sx) * 4;
            let sr = src[sp] as f32;
            let sg = src[sp + 1] as f32;
            let sb = src[sp + 2] as f32;
            let sa = src[sp + 3] as f32 / 255.0;
            let inv_a = 1.0 - sa;
            let dp = (d_row + dst_x + x) * 4;
            dst[dp] = (sr * sa + CELL_CANVAS_BG[0] as f32 * inv_a).round() as u8;
            dst[dp + 1] = (sg * sa + CELL_CANVAS_BG[1] as f32 * inv_a).round() as u8;
            dst[dp + 2] = (sb * sa + CELL_CANVAS_BG[2] as f32 * inv_a).round() as u8;
            dst[dp + 3] = 0xff;
        }
    }
}

/// Composite all diagnostic tiles into a single labeled RGBA8 Light-Box PNG.
pub fn render_lightbox_png(
    tiles: &[RawTile],
    results: &[TileTriageResult],
    cols: usize,
) -> Result<Vec<u8>> {
    if tiles.is_empty() {
        bail!("cannot render light-box contact sheet with zero tiles");
    }
    if tiles.len() != results.len() {
        bail!(
            "light-box tile/result count mismatch ({} tiles vs {} results)",
            tiles.len(),
            results.len()
        );
    }

    let grid_cols = cols.max(1).min(tiles.len());
    let grid_rows = tiles.len().div_ceil(grid_cols);

    let outer_cell_w = CELL_W + BORDER * 2;
    let outer_cell_h = HEADER_H + CELL_H + BORDER * 2;
    let canvas_w = GUTTER + grid_cols * (outer_cell_w + GUTTER);
    let canvas_h = GUTTER + grid_rows * (outer_cell_h + GUTTER);

    let mut canvas = vec![0u8; canvas_w * canvas_h * 4];
    for px in canvas.chunks_exact_mut(4) {
        px.copy_from_slice(&BG_SLATE);
    }

    for (idx, (tile, res)) in tiles.iter().zip(results.iter()).enumerate() {
        let col = idx % grid_cols;
        let row = idx / grid_cols;
        let x0 = GUTTER + col * (outer_cell_w + GUTTER);
        let y0 = GUTTER + row * (outer_cell_h + GUTTER);

        let border_col = status_border_color(res.status);
        fill_rect(
            &mut canvas,
            canvas_w,
            canvas_h,
            x0,
            y0,
            outer_cell_w,
            outer_cell_h,
            border_col,
        );

        let inner_x = x0 + BORDER;
        let inner_y = y0 + BORDER;
        fill_rect(
            &mut canvas,
            canvas_w,
            canvas_h,
            inner_x,
            inner_y,
            CELL_W,
            HEADER_H,
            HEADER_BG,
        );

        let title = format!("{}/{}", res.view, res.modality);
        draw_text(
            &mut canvas,
            canvas_w,
            canvas_h,
            inner_x + 4,
            inner_y + 3,
            inner_x + CELL_W - 4,
            &title,
            TEXT_FG,
        );

        let subtitle = if let Some(first_defect) = res.defects.first() {
            format!("{}:{}", res.status.as_str(), first_defect)
        } else {
            res.status.as_str().to_string()
        };
        draw_text(
            &mut canvas,
            canvas_w,
            canvas_h,
            inner_x + 4,
            inner_y + 13,
            inner_x + CELL_W - 4,
            &subtitle,
            status_text_color(res.status),
        );

        let img_y = inner_y + HEADER_H;
        fill_rect(
            &mut canvas,
            canvas_w,
            canvas_h,
            inner_x,
            img_y,
            CELL_W,
            CELL_H,
            CELL_CANVAS_BG,
        );

        let (sw, sh, rgba) = decode_png_rgba(&tile.png_bytes)
            .with_context(|| format!("failed to decode tile '{}' for light-box", tile.label))?;
        blit_nearest_alpha_over(
            &mut canvas,
            canvas_w,
            inner_x,
            img_y,
            CELL_W,
            CELL_H,
            &rgba,
            sw,
            sh,
        );
    }

    let mut out = Vec::new();
    {
        let mut encoder = Encoder::new(&mut out, canvas_w as u32, canvas_h as u32);
        encoder.set_color(ColorType::Rgba);
        encoder.set_depth(BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .context("failed to write light-box PNG header")?;
        writer
            .write_image_data(&canvas)
            .context("failed to encode light-box PNG pixels")?;
    }
    Ok(out)
}
