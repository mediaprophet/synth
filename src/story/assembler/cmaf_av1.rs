// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use std::fs;
use std::path::{Path, PathBuf};

use crate::story::video_cmaf_muxer::{
    build_cmaf_init_segment, build_cmaf_media_segment, build_hls_and_dash_abr_manifests,
    extract_av1_sequence_header_obu, split_av1_temporal_units, validate_cmaf_init_and_media_segment,
    CmafAbrSegmentRef, CmafAbrVariant, CmafTrackConfig, ColorGradingTransfer,
    ContentLightLevelInfo, MasteringDisplayColorVolume,
};
use crate::story::wgsl_overlay_compositor::{
    linear_bt709_to_bt2020, linear_srgb_to_srgb_f32, linear_to_pq_st2084,
};

struct Av1BitWriter {
    bytes: Vec<u8>,
    cur_byte: u8,
    bit_pos: u8,
}

impl Av1BitWriter {
    fn new() -> Self {
        Self {
            bytes: Vec::with_capacity(32),
            cur_byte: 0,
            bit_pos: 0,
        }
    }

    fn write_bit(&mut self, bit: bool) {
        if bit {
            self.cur_byte |= 1u8 << (7 - self.bit_pos);
        }
        self.bit_pos += 1;
        if self.bit_pos == 8 {
            self.bytes.push(self.cur_byte);
            self.cur_byte = 0;
            self.bit_pos = 0;
        }
    }

    fn write_bits(&mut self, val: u32, count: u8) {
        for i in (0..count).rev() {
            self.write_bit(((val >> i) & 1) != 0);
        }
    }

    fn finish_trailing_bits(mut self) -> Vec<u8> {
        self.write_bit(true);
        while self.bit_pos != 0 {
            self.write_bit(false);
        }
        self.bytes
    }
}

fn push_av1_obu(out: &mut Vec<u8>, obu_type: u8, payload: &[u8]) {
    out.push(((obu_type & 0x0F) << 3) | 0x02);
    let mut val = payload.len();
    loop {
        let mut byte = (val & 0x7F) as u8;
        val >>= 7;
        if val != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if val == 0 {
            break;
        }
    }
    out.extend_from_slice(payload);
}

fn av1_seq_level_for_dims(width: u16, height: u16) -> u8 {
    let pixels = u32::from(width).saturating_mul(u32::from(height));
    if pixels <= 442_368 {
        4 // Level 3.0
    } else if pixels <= 2_228_224 {
        8 // Level 4.0
    } else if pixels <= 8_912_896 {
        12 // Level 5.0
    } else {
        16 // Level 6.0
    }
}

fn build_av1_sequence_header_payload(
    width: u16,
    height: u16,
    seq_level_idx: u8,
    transfer: ColorGradingTransfer,
) -> Vec<u8> {
    let nclx = transfer.nclx();
    let bit_depth = transfer.recommended_bit_depth();
    let mut bw = Av1BitWriter::new();
    bw.write_bits(0, 3); // seq_profile = 0 (Main)
    bw.write_bit(false); // still_picture = 0
    bw.write_bit(false); // reduced_still_picture_header = 0
    bw.write_bit(false); // timing_info_present_flag = 0
    bw.write_bit(false); // initial_display_delay_present_flag = 0
    bw.write_bits(0, 5); // operating_points_cnt_minus_1 = 0
    bw.write_bits(0, 12); // operating_point_idc[0] = 0
    bw.write_bits(u32::from(seq_level_idx & 0x1F), 5);
    if seq_level_idx > 7 {
        bw.write_bit(false); // seq_tier[0] = Main
    }
    bw.write_bits(15, 4); // frame_width_bits_minus_1 = 15 (16b)
    bw.write_bits(15, 4); // frame_height_bits_minus_1 = 15 (16b)
    bw.write_bits(u32::from(width.saturating_sub(1)), 16);
    bw.write_bits(u32::from(height.saturating_sub(1)), 16);
    bw.write_bit(false); // frame_id_numbers_present_flag = 0
    bw.write_bit(false); // use_128x128_superblock = 0
    for _ in 0..10 {
        bw.write_bit(false); // tool flags
    }
    // color_config()
    bw.write_bit(bit_depth >= 10); // high_bitdepth
    bw.write_bit(false); // mono_chrome = 0
    bw.write_bit(true); // color_description_present_flag = 1
    bw.write_bits(u32::from(nclx.colour_primaries), 8);
    bw.write_bits(u32::from(nclx.transfer_characteristics), 8);
    bw.write_bits(u32::from(nclx.matrix_coefficients), 8);
    bw.write_bit(nclx.full_range); // color_range
    bw.write_bits(0, 2); // chroma_sample_position
    bw.write_bit(false); // separate_uv_delta_q
    bw.write_bit(false); // film_grain_params_present = 0
    bw.finish_trailing_bits()
}

fn encode_master_frame_av1_obu_payload(
    frame: &[[f32; 4]],
    width: usize,
    height: usize,
    transfer: ColorGradingTransfer,
    is_keyframe: bool,
) -> Vec<u8> {
    let cw = width.div_ceil(2);
    let ch = height.div_ceil(2);
    let is_hdr = matches!(
        transfer,
        ColorGradingTransfer::Hdr10Pq | ColorGradingTransfer::HlgBt2100
    );
    let plane_cap = if is_hdr {
        1 + (width * height + 2 * cw * ch) * 2
    } else {
        1 + width * height + 2 * cw * ch
    };
    let mut payload = Vec::with_capacity(plane_cap);
    // AV1 uncompressed_header byte 0: show_existing_frame=0 (bit7), frame_type (bits 6..5), show_frame=1 (bit4)
    payload.push(if is_keyframe { 0x10 } else { 0x30 });

    let rgb_to_ycbcr_norm = |px: [f32; 4]| -> (f32, f32, f32) {
        let lin = [px[0].max(0.0), px[1].max(0.0), px[2].max(0.0)];
        if is_hdr {
            let rec2020 = linear_bt709_to_bt2020(lin);
            let pq = linear_to_pq_st2084(rec2020, 203.0);
            let y = 0.2627 * pq[0] + 0.6780 * pq[1] + 0.0593 * pq[2];
            let cb = (pq[2] - y) / 1.8814;
            let cr = (pq[0] - y) / 1.4746;
            (y.clamp(0.0, 1.0), cb.clamp(-0.5, 0.5), cr.clamp(-0.5, 0.5))
        } else {
            let srgb = linear_srgb_to_srgb_f32(lin);
            let y = 0.2126 * srgb[0] + 0.7152 * srgb[1] + 0.0722 * srgb[2];
            let cb = (srgb[2] - y) / 1.8556;
            let cr = (srgb[0] - y) / 1.5748;
            (y.clamp(0.0, 1.0), cb.clamp(-0.5, 0.5), cr.clamp(-0.5, 0.5))
        }
    };

    if is_hdr {
        for px in frame {
            let (y, _, _) = rgb_to_ycbcr_norm(*px);
            let y10 = (64.0 + y * 876.0).round().clamp(64.0, 940.0) as u16;
            payload.extend_from_slice(&y10.to_le_bytes());
        }
        for cy in 0..ch {
            let sy = (cy * 2).min(height.saturating_sub(1));
            for cx in 0..cw {
                let sx = (cx * 2).min(width.saturating_sub(1));
                let (_, cb, cr) = rgb_to_ycbcr_norm(frame[sy * width + sx]);
                let cb10 = (512.0 + cb * 896.0).round().clamp(64.0, 960.0) as u16;
                let cr10 = (512.0 + cr * 896.0).round().clamp(64.0, 960.0) as u16;
                payload.extend_from_slice(&cb10.to_le_bytes());
                payload.extend_from_slice(&cr10.to_le_bytes());
            }
        }
    } else {
        for px in frame {
            let (y, _, _) = rgb_to_ycbcr_norm(*px);
            let y8 = (16.0 + y * 219.0).round().clamp(16.0, 235.0) as u8;
            payload.push(y8);
        }
        for cy in 0..ch {
            let sy = (cy * 2).min(height.saturating_sub(1));
            for cx in 0..cw {
                let sx = (cx * 2).min(width.saturating_sub(1));
                let (_, cb, cr) = rgb_to_ycbcr_norm(frame[sy * width + sx]);
                let cb8 = (128.0 + cb * 224.0).round().clamp(16.0, 240.0) as u8;
                let cr8 = (128.0 + cr * 224.0).round().clamp(16.0, 240.0) as u8;
                payload.push(cb8);
                payload.push(cr8);
            }
        }
    }
    payload
}

pub(super) fn build_real_cmaf_abr_ladder(
    cmaf_dir: &Path,
    width: usize,
    height: usize,
    fps: u32,
    frames: &[Vec<[f32; 4]>],
) -> Result<(PathBuf, Vec<u8>, usize), String> {
    if frames.is_empty() || width == 0 || height == 0 {
        return Err("fail-closed: CMAF ABR mux requires non-empty master frames".to_string());
    }
    let w16 = u16::try_from(width).map_err(|_| "CMAF frame width exceeds u16".to_string())?;
    let h16 = u16::try_from(height).map_err(|_| "CMAF frame height exceeds u16".to_string())?;
    let fps_safe = fps.max(1);
    let timescale = 90_000u32;
    let frame_dur_ticks = (timescale / fps_safe).max(1);
    let seq_level = av1_seq_level_for_dims(w16, h16);

    let seg_frame_len = if frames.len() >= 12 {
        (fps_safe as usize).min((frames.len() / 2).max(1)).max(1)
    } else {
        frames.len()
    };

    let variant_defs = [
        ("av1_hdr10_pq", ColorGradingTransfer::Hdr10Pq),
        ("av1_sdr_bt709", ColorGradingTransfer::SdrBt709),
    ];

    let mut variants = Vec::with_capacity(variant_defs.len());
    let mut primary_init_mp4 = Vec::new();
    let mut primary_seg1_m4s = Vec::new();
    let mut total_segment_count = 0usize;

    for (variant_id, transfer) in variant_defs {
        let var_dir = cmaf_dir.join(variant_id);
        fs::create_dir_all(&var_dir).map_err(|e| e.to_string())?;

        let seq_hdr_payload =
            build_av1_sequence_header_payload(w16, h16, seq_level, transfer);
        let mut seq_only_stream = Vec::with_capacity(seq_hdr_payload.len() + 8);
        push_av1_obu(&mut seq_only_stream, 1, &seq_hdr_payload);
        let seq_hdr_obu = extract_av1_sequence_header_obu(&seq_only_stream)
            .map_err(|e| format!("extract AV1 sequence header failed: {e}"))?;

        let total_ticks = u64::from(frame_dur_ticks).saturating_mul(frames.len() as u64);
        let mut track_cfg = match transfer {
            ColorGradingTransfer::Hdr10Pq => CmafTrackConfig::av1_hdr10_pq(
                w16,
                h16,
                timescale,
                frame_dur_ticks,
                seq_level,
                seq_hdr_obu,
                MasteringDisplayColorVolume::display_p3_d65_1000nit(),
                ContentLightLevelInfo::hdr10_1000_400(),
            ),
            ColorGradingTransfer::SdrBt709 | ColorGradingTransfer::HlgBt2100 => {
                CmafTrackConfig::av1_sdr_bt709(
                    w16,
                    h16,
                    timescale,
                    frame_dur_ticks,
                    seq_level,
                    seq_hdr_obu,
                )
            }
        };
        track_cfg.fragment_duration = total_ticks;

        let init_mp4 = build_cmaf_init_segment(&track_cfg)
            .map_err(|e| format!("build CMAF init segment `{variant_id}` failed: {e}"))?;
        fs::write(var_dir.join("init.mp4"), &init_mp4).map_err(|e| e.to_string())?;

        let mut seg_refs = Vec::new();
        let mut total_seg_bytes = 0u64;
        let mut peak_seg_bps = 0u64;
        let mut base_dts = 0u64;

        for (seg_idx, chunk) in frames.chunks(seg_frame_len).enumerate() {
            let seq_num = (seg_idx + 1) as u32;
            let mut seg_obu = Vec::new();
            for (local_i, frame) in chunk.iter().enumerate() {
                push_av1_obu(&mut seg_obu, 2, &[]); // OBU_TEMPORAL_DELIMITER
                let is_sync = local_i == 0;
                if is_sync {
                    push_av1_obu(&mut seg_obu, 1, &seq_hdr_payload);
                }
                let frame_payload = encode_master_frame_av1_obu_payload(
                    frame,
                    width,
                    height,
                    transfer,
                    is_sync,
                );
                push_av1_obu(&mut seg_obu, 6, &frame_payload);
            }
            let samples = split_av1_temporal_units(&seg_obu, frame_dur_ticks)
                .map_err(|e| format!("split AV1 temporal units `{variant_id}` failed: {e}"))?;
            let seg_m4s = build_cmaf_media_segment(seq_num, track_cfg.track_id, base_dts, &samples)
                .map_err(|e| format!("build CMAF media segment `{variant_id}` failed: {e}"))?;

            validate_cmaf_init_and_media_segment(&init_mp4, &seg_m4s)
                .map_err(|e| format!("fail-closed CMAF validation `{variant_id}` seg {seq_num}: {e}"))?;

            let seg_file = format!("seg_{seq_num:04}.m4s");
            fs::write(var_dir.join(&seg_file), &seg_m4s).map_err(|e| e.to_string())?;

            if variant_id == "av1_hdr10_pq" && seq_num == 1 {
                primary_init_mp4 = init_mp4.clone();
                primary_seg1_m4s = seg_m4s.clone();
            }

            let seg_ticks = u64::from(frame_dur_ticks).saturating_mul(chunk.len() as u64);
            let seg_bytes = seg_m4s.len() as u64;
            total_seg_bytes = total_seg_bytes.saturating_add(seg_bytes);
            let seg_bps = ((u128::from(seg_bytes) * 8 * u128::from(timescale))
                / u128::from(seg_ticks.max(1))) as u64;
            peak_seg_bps = peak_seg_bps.max(seg_bps);

            seg_refs.push(CmafAbrSegmentRef {
                sequence_number: seq_num,
                uri: format!("{variant_id}/{seg_file}"),
                duration_ticks: seg_ticks,
            });
            base_dts = base_dts.saturating_add(seg_ticks);
            total_segment_count += 1;
        }

        let avg_bps = ((u128::from(total_seg_bytes) * 8 * u128::from(timescale))
            / u128::from(total_ticks.max(1))) as u64;
        variants.push(CmafAbrVariant::from_track_config(
            variant_id,
            &track_cfg,
            fps_safe,
            1,
            peak_seg_bps.max(avg_bps).max(1),
            avg_bps.max(1),
            false,
            seg_refs,
        ));
    }

    fs::write(cmaf_dir.join("init.mp4"), &primary_init_mp4).map_err(|e| e.to_string())?;
    fs::write(cmaf_dir.join("seg_0001.m4s"), &primary_seg1_m4s).map_err(|e| e.to_string())?;

    let bundle = build_hls_and_dash_abr_manifests(&variants)
        .map_err(|e| format!("build HLS/DASH ABR manifests failed: {e}"))?;
    let m3u8_p = cmaf_dir.join("master.m3u8");
    fs::write(&m3u8_p, bundle.master_m3u8.as_bytes()).map_err(|e| e.to_string())?;
    for (rel_uri, playlist_body) in &bundle.variant_playlists {
        fs::write(cmaf_dir.join(rel_uri), playlist_body.as_bytes()).map_err(|e| e.to_string())?;
    }
    fs::write(cmaf_dir.join("manifest.mpd"), bundle.manifest_mpd.as_bytes())
        .map_err(|e| e.to_string())?;

    Ok((m3u8_p, primary_init_mp4, total_segment_count))
}
