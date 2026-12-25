// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use crate::story::wgsl_overlay_compositor::linear_rgb_pixel_to_cmyk_f32_tac300;

/// Convert linear sRGB to GCR-regulated CMYK guaranteeing Total Area Coverage `C+M+Y+K <= max_tac` (`3.0` = `300%`).
pub fn linear_rgb_to_cmyk_tac300(rgb: [f32; 3], max_tac: f32) -> [f32; 4] {
    linear_rgb_pixel_to_cmyk_f32_tac300(rgb, max_tac)
}

// ============================================================================
// Binary ICC v2.4 CMYK OutputIntent Profile (`FOGRA39`, `XYZ ` PCS, `acsp`)
// ============================================================================

#[inline]
fn s15_fixed16_be(v: f64) -> [u8; 4] {
    ((v * 65_536.0).round() as i32).to_be_bytes()
}

fn build_icc_desc_tag(description: &str) -> Vec<u8> {
    let mut ascii = description.as_bytes().to_vec();
    ascii.push(0);
    let mut out = Vec::with_capacity(96 + ascii.len());
    out.extend_from_slice(b"desc");
    out.extend_from_slice(&0u32.to_be_bytes());
    out.extend_from_slice(&(ascii.len() as u32).to_be_bytes());
    out.extend_from_slice(&ascii);
    out.extend_from_slice(&0u32.to_be_bytes()); // Unicode language code
    out.extend_from_slice(&0u32.to_be_bytes()); // Unicode string count
    out.extend_from_slice(&0u16.to_be_bytes()); // ScriptCode code
    out.push(0u8); // Macintosh Pascal string count
    out.extend_from_slice(&[0u8; 67]);
    out
}

fn build_icc_text_tag(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(16 + text.len());
    out.extend_from_slice(b"text");
    out.extend_from_slice(&0u32.to_be_bytes());
    out.extend_from_slice(text.as_bytes());
    out.push(0u8);
    out
}

fn build_icc_xyz_tag(xyz: [f64; 3]) -> Vec<u8> {
    let mut out = Vec::with_capacity(20);
    out.extend_from_slice(b"XYZ ");
    out.extend_from_slice(&0u32.to_be_bytes());
    out.extend_from_slice(&s15_fixed16_be(xyz[0]));
    out.extend_from_slice(&s15_fixed16_be(xyz[1]));
    out.extend_from_slice(&s15_fixed16_be(xyz[2]));
    out
}

fn build_icc_a2b0_cmyk_to_xyz_lut16() -> Vec<u8> {
    // 4-input (CMYK) -> 3-output (D50 XYZ) lut16Type (`mft2`), 4^4 = 256 grid points
    let grid: usize = 4;
    let in_ch: u8 = 4;
    let out_ch: u8 = 3;
    let n_entries: u16 = 2;

    let mut out = Vec::with_capacity(64 + 16 + 12 + 256 * 6);
    out.extend_from_slice(b"mft2");
    out.extend_from_slice(&0u32.to_be_bytes());
    out.push(in_ch);
    out.push(out_ch);
    out.push(grid as u8);
    out.push(0u8);

    // 3x3 identity matrix (s15Fixed16Number x 9)
    let mat = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    for m in mat {
        out.extend_from_slice(&s15_fixed16_be(m));
    }
    out.extend_from_slice(&n_entries.to_be_bytes());
    out.extend_from_slice(&n_entries.to_be_bytes());

    // 4 input 1D identity LUTs (2 entries each)
    for _ in 0..in_ch {
        out.extend_from_slice(&0x0000u16.to_be_bytes());
        out.extend_from_slice(&0xFFFFu16.to_be_bytes());
    }

    // 4D CLUT: C outermost, K innermost
    let denom = (grid - 1) as f64;
    for ci in 0..grid {
        let c = (ci as f64) / denom;
        for mi in 0..grid {
            let m = (mi as f64) / denom;
            for yi in 0..grid {
                let y = (yi as f64) / denom;
                for ki in 0..grid {
                    let k = (ki as f64) / denom;
                    // Coated FOGRA39 subtractive ink reflectance -> linear sRGB -> Bradford D50 XYZ
                    let r = 0.955 * (1.0 - 0.92 * c) * (1.0 - 0.14 * m) * (1.0 - 0.04 * y) * (1.0 - 0.96 * k);
                    let g = 0.945 * (1.0 - 0.24 * c) * (1.0 - 0.88 * m) * (1.0 - 0.10 * y) * (1.0 - 0.96 * k);
                    let b = 0.920 * (1.0 - 0.08 * c) * (1.0 - 0.22 * m) * (1.0 - 0.90 * y) * (1.0 - 0.96 * k);

                    let x_d50 = 0.4360747 * r + 0.3850649 * g + 0.1430804 * b;
                    let y_d50 = 0.2225045 * r + 0.7168786 * g + 0.0606169 * b;
                    let z_d50 = 0.0139322 * r + 0.0971045 * g + 0.7141733 * b;

                    for xyz in [x_d50, y_d50, z_d50] {
                        let q = (xyz * 32_768.0).round().clamp(0.0, 65_535.0) as u16;
                        out.extend_from_slice(&q.to_be_bytes());
                    }
                }
            }
        }
    }

    // 3 output 1D identity LUTs
    for _ in 0..out_ch {
        out.extend_from_slice(&0x0000u16.to_be_bytes());
        out.extend_from_slice(&0xFFFFu16.to_be_bytes());
    }
    out
}

fn build_icc_b2a0_xyz_to_cmyk_lut16() -> Vec<u8> {
    // 3-input (D50 XYZ) -> 4-output (CMYK TAC<=300%) lut16Type (`mft2`), 5^3 = 125 grid points
    let grid: usize = 5;
    let in_ch: u8 = 3;
    let out_ch: u8 = 4;
    let n_entries: u16 = 2;

    let mut out = Vec::with_capacity(64 + 12 + 16 + 125 * 8);
    out.extend_from_slice(b"mft2");
    out.extend_from_slice(&0u32.to_be_bytes());
    out.push(in_ch);
    out.push(out_ch);
    out.push(grid as u8);
    out.push(0u8);

    let mat = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    for m in mat {
        out.extend_from_slice(&s15_fixed16_be(m));
    }
    out.extend_from_slice(&n_entries.to_be_bytes());
    out.extend_from_slice(&n_entries.to_be_bytes());

    for _ in 0..in_ch {
        out.extend_from_slice(&0x0000u16.to_be_bytes());
        out.extend_from_slice(&0xFFFFu16.to_be_bytes());
    }

    let denom = (grid - 1) as f64;
    let pcs_max = 65_535.0 / 32_768.0;
    for xi in 0..grid {
        let x = ((xi as f64) / denom) * pcs_max;
        for yi in 0..grid {
            let y = ((yi as f64) / denom) * pcs_max;
            for zi in 0..grid {
                let z = ((zi as f64) / denom) * pcs_max;
                // Inverse Bradford D50 XYZ -> linear sRGB -> TAC<=300% CMYK
                let r = (3.1338561 * x - 1.6168667 * y - 0.4906146 * z).clamp(0.0, 1.0) as f32;
                let g = (-0.9787684 * x + 1.9161415 * y + 0.0334540 * z).clamp(0.0, 1.0) as f32;
                let b = (0.0719453 * x - 0.2289914 * y + 1.4052427 * z).clamp(0.0, 1.0) as f32;
                let cmyk = linear_rgb_pixel_to_cmyk_f32_tac300([r, g, b], 3.0);
                for ch in cmyk {
                    let q = (f64::from(ch) * 65_535.0).round().clamp(0.0, 65_535.0) as u16;
                    out.extend_from_slice(&q.to_be_bytes());
                }
            }
        }
    }

    for _ in 0..out_ch {
        out.extend_from_slice(&0x0000u16.to_be_bytes());
        out.extend_from_slice(&0xFFFFu16.to_be_bytes());
    }
    out
}

/// Construct a genuine binary ICC v2.4 CMYK `prtr` profile (`acsp` signature, `CMYK` data space,
/// `XYZ ` D50 PCS, and 4-byte aligned `desc`/`cprt`/`wtpt`/`A2B0`/`B2A0` tag table) for `PDF/X-4` `/DestOutputProfile`.
pub fn build_fogra39_cmyk_icc_v2_profile() -> Vec<u8> {
    let tags: [([u8; 4], Vec<u8>); 5] = [
        (
            *b"desc",
            build_icc_desc_tag("Coated FOGRA39 (ISO 12647-2:2004) Etalon TAC<=300%"),
        ),
        (
            *b"cprt",
            build_icc_text_tag("Copyright (c) 2026 Timothy Charles Holborn - CC BY-NC-ND 4.0"),
        ),
        (*b"wtpt", build_icc_xyz_tag([0.9642, 1.0000, 0.8249])),
        (*b"A2B0", build_icc_a2b0_cmyk_to_xyz_lut16()),
        (*b"B2A0", build_icc_b2a0_xyz_to_cmyk_lut16()),
    ];

    let header_and_table_len = 128 + 4 + tags.len() * 12;
    let mut profile = Vec::with_capacity(4096);
    profile.resize(header_and_table_len, 0u8);

    // 128-byte ICC v2.4 Header (big-endian)
    profile[4..8].copy_from_slice(b"ETLN"); // Preferred CMM
    profile[8..12].copy_from_slice(&[0x02, 0x40, 0x00, 0x00]); // Version 2.4.0
    profile[12..16].copy_from_slice(b"prtr"); // Output device class
    profile[16..20].copy_from_slice(b"CMYK"); // Color space
    profile[20..24].copy_from_slice(b"XYZ "); // PCS
    // Creation timestamp: 2026-12-15 00:00:00
    profile[24..26].copy_from_slice(&2026u16.to_be_bytes());
    profile[26..28].copy_from_slice(&12u16.to_be_bytes());
    profile[28..30].copy_from_slice(&15u16.to_be_bytes());
    profile[36..40].copy_from_slice(b"acsp"); // Required ICC file signature
    profile[40..44].copy_from_slice(b"APPL");
    profile[48..52].copy_from_slice(b"ETLN");
    profile[52..56].copy_from_slice(b"F39 ");
    profile[64..68].copy_from_slice(&0u32.to_be_bytes()); // Perceptual intent
    profile[68..72].copy_from_slice(&s15_fixed16_be(0.9642));
    profile[72..76].copy_from_slice(&s15_fixed16_be(1.0000));
    profile[76..80].copy_from_slice(&s15_fixed16_be(0.8249));
    profile[80..84].copy_from_slice(b"ETLN");

    // Tag table count + 12-byte records
    profile[128..132].copy_from_slice(&(tags.len() as u32).to_be_bytes());
    for (idx, (sig, payload)) in tags.iter().enumerate() {
        while profile.len() % 4 != 0 {
            profile.push(0);
        }
        let offset = profile.len() as u32;
        let length = payload.len() as u32;
        profile.extend_from_slice(payload);
        while profile.len() % 4 != 0 {
            profile.push(0);
        }

        let rec = 132 + idx * 12;
        profile[rec..rec + 4].copy_from_slice(sig);
        profile[rec + 4..rec + 8].copy_from_slice(&offset.to_be_bytes());
        profile[rec + 8..rec + 12].copy_from_slice(&length.to_be_bytes());
    }

    let total_len = profile.len() as u32;
    profile[0..4].copy_from_slice(&total_len.to_be_bytes());
    let pid = blake3::hash(&profile[128..]);
    profile[84..100].copy_from_slice(&pid.as_bytes()[0..16]);
    profile
}
