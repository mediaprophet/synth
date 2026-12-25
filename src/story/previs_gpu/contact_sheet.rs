// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use etalon_render::studio_story::studio_previs::PrevisPixelGuide64;
use std::fs;
use std::path::Path;

use super::png_codec::encode_rgba8_png;

#[derive(Clone, Debug)]
pub struct StoryboardShotPreview<'a> {
    pub shot_id: String,
    pub scene_id: String,
    pub width: u32,
    pub height: u32,
    pub pixels: &'a [PrevisPixelGuide64],
    pub aspect_ratio: f32,
    pub sanctuary_tainted: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContactSheetConfig {
    pub columns: u32,
    pub panel_width: u32,
    pub panel_height: u32,
    pub gutter_px: u32,
    pub border_px: u32,
    pub header_bar_px: u32,
}

impl Default for ContactSheetConfig {
    fn default() -> Self {
        Self {
            columns: 3,
            panel_width: 240,
            panel_height: 156,
            gutter_px: 14,
            border_px: 3,
            header_bar_px: 20,
        }
    }
}

#[derive(Clone, Debug)]
pub struct StoryboardContactSheetOutput {
    pub width: u32,
    pub height: u32,
    pub panel_count: usize,
    pub png_bytes: Vec<u8>,
}

#[inline]
fn linear_to_srgb_u8(v: f32) -> u8 {
    let x = v.max(0.0);
    let mapped = x / (0.85 + x);
    let srgb = if mapped <= 0.003_130_8 {
        mapped * 12.92
    } else {
        1.055 * mapped.powf(1.0 / 2.4) - 0.055
    };
    (srgb.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

fn glyph_5x7_rows(ch: char) -> [u8; 7] {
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
        '-' => [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000],
        '_' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b11111],
        '/' => [0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000],
        _ => [0; 7],
    }
}

fn draw_bitmap_text(
    rgba: &mut [u8],
    sheet_w: usize,
    sheet_h: usize,
    x0: usize,
    y0: usize,
    max_x: usize,
    text: &str,
    color: [u8; 4],
) {
    let mut cx = x0;
    for ch in text.chars() {
        if cx + 5 >= max_x {
            break;
        }
        let rows = glyph_5x7_rows(ch);
        for (ry, &mask) in rows.iter().enumerate() {
            let py = y0 + ry;
            if py >= sheet_h {
                continue;
            }
            for rx in 0..5 {
                if (mask & (1 << (4 - rx))) != 0 {
                    let px = cx + rx;
                    if px < sheet_w {
                        let off = (py * sheet_w + px) * 4;
                        rgba[off..off + 4].copy_from_slice(&color);
                    }
                }
            }
        }
        cx += 6;
    }
}

fn fill_rect(
    rgba: &mut [u8],
    sheet_w: usize,
    sheet_h: usize,
    x0: usize,
    y0: usize,
    x1: usize,
    y1: usize,
    color: [u8; 4],
) {
    for y in y0.min(sheet_h)..y1.min(sheet_h) {
        for x in x0.min(sheet_w)..x1.min(sheet_w) {
            let off = (y * sheet_w + x) * 4;
            rgba[off..off + 4].copy_from_slice(&color);
        }
    }
}

/// Composite downsampled 3D shot previews onto a multi-panel PNG storyboard contact sheet
/// with shot borders, aspect-ratio letterbox/pillarbox matte framing, and crisp shot labels (`FR-PRV-02`).
pub fn render_storyboard_contact_sheet_png(
    shots: &[StoryboardShotPreview<'_>],
    config: &ContactSheetConfig,
) -> Result<StoryboardContactSheetOutput, String> {
    if shots.is_empty() {
        return Err("Contact sheet requires at least one shot preview".to_string());
    }
    for s in shots {
        if s.width == 0 || s.height == 0 || s.pixels.len() != (s.width as usize) * (s.height as usize)
        {
            return Err(format!("Shot `{}` preview buffer size mismatch", s.shot_id));
        }
    }

    let cols = config.columns.max(1).min(shots.len() as u32);
    let rows = (shots.len() as u32).div_ceil(cols);
    let pw = config.panel_width.max(48);
    let ph = config.panel_height.max(48);
    let gutter = config.gutter_px;
    let border = config.border_px.clamp(1, 16);
    let hdr_bar = config.header_bar_px.min(ph / 3);

    let sheet_w = cols * pw + (cols + 1) * gutter;
    let sheet_h = rows * ph + (rows + 1) * gutter;

    let mut rgba = vec![0u8; (sheet_w as usize) * (sheet_h as usize) * 4];
    for px in rgba.chunks_exact_mut(4) {
        px.copy_from_slice(&[20, 23, 29, 255]);
    }

    for (idx, shot) in shots.iter().enumerate() {
        let col = (idx as u32) % cols;
        let row = (idx as u32) / cols;
        let px0 = (gutter + col * (pw + gutter)) as usize;
        let py0 = (gutter + row * (ph + gutter)) as usize;
        let px1 = px0 + pw as usize;
        let py1 = py0 + ph as usize;

        let border_col = if shot.sanctuary_tainted {
            [218, 68, 83, 255]
        } else {
            [72, 184, 138, 255]
        };
        fill_rect(
            &mut rgba,
            sheet_w as usize,
            sheet_h as usize,
            px0,
            py0,
            px1,
            py1,
            border_col,
        );

        let ix0 = px0 + border as usize;
        let iy0 = py0 + border as usize;
        let ix1 = px1 - border as usize;
        let iy1 = py1 - border as usize;

        let slate_y1 = (iy0 + hdr_bar as usize).min(iy1);
        fill_rect(
            &mut rgba,
            sheet_w as usize,
            sheet_h as usize,
            ix0,
            iy0,
            ix1,
            slate_y1,
            [14, 17, 22, 255],
        );
        let aspect = if shot.aspect_ratio.is_finite() && shot.aspect_ratio > 0.2 {
            shot.aspect_ratio
        } else {
            16.0 / 9.0
        };
        let label = format!("{} {} {:.2}", shot.shot_id, shot.scene_id, aspect);
        draw_bitmap_text(
            &mut rgba,
            sheet_w as usize,
            sheet_h as usize,
            ix0 + 5,
            iy0 + (hdr_bar as usize).saturating_sub(7) / 2,
            ix1.saturating_sub(4),
            &label,
            [228, 236, 242, 255],
        );

        let content_w = (ix1 - ix0).max(1) as f32;
        let content_h = (iy1 - slate_y1).max(1) as f32;
        fill_rect(
            &mut rgba,
            sheet_w as usize,
            sheet_h as usize,
            ix0,
            slate_y1,
            ix1,
            iy1,
            [9, 11, 14, 255],
        );

        let content_aspect = content_w / content_h;
        let (vp_w, vp_h) = if aspect > content_aspect {
            (content_w, (content_w / aspect).max(4.0))
        } else {
            ((content_h * aspect).max(4.0), content_h)
        };
        let vx0 = ix0 + ((content_w - vp_w) * 0.5).round() as usize;
        let vy0 = slate_y1 + ((content_h - vp_h) * 0.5).round() as usize;
        let vx1 = (vx0 + vp_w.round() as usize).min(ix1);
        let vy1 = (vy0 + vp_h.round() as usize).min(iy1);
        let dst_w = (vx1 - vx0).max(1);
        let dst_h = (vy1 - vy0).max(1);

        let src_w = shot.width as usize;
        let src_h = shot.height as usize;

        for dy in 0..dst_h {
            let sy0 = (dy * src_h) / dst_h;
            let sy1 = (((dy + 1) * src_h) / dst_h).max(sy0 + 1).min(src_h);
            for dx in 0..dst_w {
                let sx0 = (dx * src_w) / dst_w;
                let sx1 = (((dx + 1) * src_w) / dst_w).max(sx0 + 1).min(src_w);

                let mut accum = [0.0f32; 3];
                let mut count = 0u32;
                for sy in sy0..sy1 {
                    for sx in sx0..sx1 {
                        let g = &shot.pixels[sy * src_w + sx];
                        if g.is_sanctuary_scrubbed() {
                            accum[0] += 0.28;
                            accum[1] += 0.04;
                            accum[2] += 0.06;
                        } else {
                            accum[0] += g.beauty_proxy_rgba[0].max(0.0);
                            accum[1] += g.beauty_proxy_rgba[1].max(0.0);
                            accum[2] += g.beauty_proxy_rgba[2].max(0.0);
                        }
                        count += 1;
                    }
                }
                let inv = 1.0 / (count.max(1) as f32);
                let out_off = ((vy0 + dy) * (sheet_w as usize) + (vx0 + dx)) * 4;
                rgba[out_off] = linear_to_srgb_u8(accum[0] * inv);
                rgba[out_off + 1] = linear_to_srgb_u8(accum[1] * inv);
                rgba[out_off + 2] = linear_to_srgb_u8(accum[2] * inv);
                rgba[out_off + 3] = 255;
            }
        }

        let tick = 5usize.min(dst_w / 3).min(dst_h / 3);
        let tick_col = [235, 240, 245, 255];
        if tick > 0 {
            fill_rect(&mut rgba, sheet_w as usize, sheet_h as usize, vx0, vy0, vx0 + tick, vy0 + 1, tick_col);
            fill_rect(&mut rgba, sheet_w as usize, sheet_h as usize, vx0, vy0, vx0 + 1, vy0 + tick, tick_col);
            fill_rect(&mut rgba, sheet_w as usize, sheet_h as usize, vx1 - tick, vy0, vx1, vy0 + 1, tick_col);
            fill_rect(&mut rgba, sheet_w as usize, sheet_h as usize, vx1 - 1, vy0, vx1, vy0 + tick, tick_col);
            fill_rect(&mut rgba, sheet_w as usize, sheet_h as usize, vx0, vy1 - 1, vx0 + tick, vy1, tick_col);
            fill_rect(&mut rgba, sheet_w as usize, sheet_h as usize, vx0, vy1 - tick, vx0 + 1, vy1, tick_col);
            fill_rect(&mut rgba, sheet_w as usize, sheet_h as usize, vx1 - tick, vy1 - 1, vx1, vy1, tick_col);
            fill_rect(&mut rgba, sheet_w as usize, sheet_h as usize, vx1 - 1, vy1 - tick, vx1, vy1, tick_col);
        }
    }

    let png_bytes = encode_rgba8_png(sheet_w, sheet_h, &rgba)?;
    Ok(StoryboardContactSheetOutput {
        width: sheet_w,
        height: sheet_h,
        panel_count: shots.len(),
        png_bytes,
    })
}

/// Render and write `storyboard_contact_sheet.png` to `out_path`.
pub fn write_storyboard_contact_sheet_png(
    shots: &[StoryboardShotPreview<'_>],
    config: &ContactSheetConfig,
    out_path: &Path,
) -> Result<StoryboardContactSheetOutput, String> {
    let sheet = render_storyboard_contact_sheet_png(shots, config)?;
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create contact sheet dir failed: {e}"))?;
    }
    fs::write(out_path, &sheet.png_bytes)
        .map_err(|e| format!("write `{}` failed: {e}", out_path.display()))?;
    Ok(sheet)
}
