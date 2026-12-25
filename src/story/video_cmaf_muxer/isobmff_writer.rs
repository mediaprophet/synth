// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::codec_hevc::CmafVideoCodec;
use super::color_metadata::{ContentLightLevelInfo, MasteringDisplayColorVolume, NclxColorInfo};
use super::errors::CmafError;
use super::track_config::CmafTrackConfig;
use super::SAMPLE_FLAG_NON_SYNC;

const IDENTITY_MATRIX: [i32; 9] = [0x0001_0000, 0, 0, 0, 0x0001_0000, 0, 0, 0, 0x4000_0000];

pub(super) fn write_box(
    out: &mut Vec<u8>,
    fourcc: &[u8; 4],
    payload: &[u8],
) -> Result<(), CmafError> {
    let total32 = 8u64.checked_add(payload.len() as u64).ok_or_else(|| {
        CmafError::InvalidConfig("ISO-BMFF box length overflow".to_string())
    })?;
    if total32 <= u64::from(u32::MAX) {
        out.extend_from_slice(&(total32 as u32).to_be_bytes());
        out.extend_from_slice(fourcc);
        out.extend_from_slice(payload);
    } else {
        let total64 = 16u64.checked_add(payload.len() as u64).ok_or_else(|| {
            CmafError::InvalidConfig("ISO-BMFF 64-bit box length overflow".to_string())
        })?;
        out.extend_from_slice(&1u32.to_be_bytes());
        out.extend_from_slice(fourcc);
        out.extend_from_slice(&total64.to_be_bytes());
        out.extend_from_slice(payload);
    }
    Ok(())
}

pub(super) fn write_fullbox_header(buf: &mut Vec<u8>, version: u8, flags: u32) {
    buf.push(version);
    buf.push(((flags >> 16) & 0xFF) as u8);
    buf.push(((flags >> 8) & 0xFF) as u8);
    buf.push((flags & 0xFF) as u8);
}

fn pack_iso639_2t(lang: [u8; 3]) -> u16 {
    let c0 = u16::from((lang[0].wrapping_sub(0x60)) & 0x1F);
    let c1 = u16::from((lang[1].wrapping_sub(0x60)) & 0x1F);
    let c2 = u16::from((lang[2].wrapping_sub(0x60)) & 0x1F);
    (c0 << 10) | (c1 << 5) | c2
}

pub(super) fn build_ftyp_or_styp(
    fourcc: &[u8; 4],
    major_brand: [u8; 4],
    minor_version: u32,
    compatible_brands: &[[u8; 4]],
) -> Result<Vec<u8>, CmafError> {
    let mut payload = Vec::with_capacity(8 + compatible_brands.len() * 4);
    payload.extend_from_slice(&major_brand);
    payload.extend_from_slice(&minor_version.to_be_bytes());
    for brand in compatible_brands {
        payload.extend_from_slice(brand);
    }
    let mut out = Vec::with_capacity(8 + payload.len());
    write_box(&mut out, fourcc, &payload)?;
    Ok(out)
}

pub(super) fn build_mvhd_v1(
    timescale: u32,
    duration: u64,
    next_track_id: u32,
) -> Result<Vec<u8>, CmafError> {
    let mut p = Vec::with_capacity(112);
    write_fullbox_header(&mut p, 1, 0);
    p.extend_from_slice(&0u64.to_be_bytes());
    p.extend_from_slice(&0u64.to_be_bytes());
    p.extend_from_slice(&timescale.to_be_bytes());
    p.extend_from_slice(&duration.to_be_bytes());
    p.extend_from_slice(&0x0001_0000i32.to_be_bytes());
    p.extend_from_slice(&0x0100i16.to_be_bytes());
    p.extend_from_slice(&0u16.to_be_bytes());
    p.extend_from_slice(&[0u8; 8]);
    for m in IDENTITY_MATRIX {
        p.extend_from_slice(&m.to_be_bytes());
    }
    p.extend_from_slice(&[0u8; 24]);
    p.extend_from_slice(&next_track_id.to_be_bytes());
    let mut out = Vec::with_capacity(120);
    write_box(&mut out, b"mvhd", &p)?;
    Ok(out)
}

pub(super) fn build_tkhd_v1(
    track_id: u32,
    duration: u64,
    width: u16,
    height: u16,
) -> Result<Vec<u8>, CmafError> {
    let mut p = Vec::with_capacity(96);
    write_fullbox_header(&mut p, 1, 0x00_0007);
    p.extend_from_slice(&0u64.to_be_bytes());
    p.extend_from_slice(&0u64.to_be_bytes());
    p.extend_from_slice(&track_id.to_be_bytes());
    p.extend_from_slice(&0u32.to_be_bytes());
    p.extend_from_slice(&duration.to_be_bytes());
    p.extend_from_slice(&[0u8; 8]);
    p.extend_from_slice(&0i16.to_be_bytes());
    p.extend_from_slice(&0i16.to_be_bytes());
    p.extend_from_slice(&0i16.to_be_bytes());
    p.extend_from_slice(&0u16.to_be_bytes());
    for m in IDENTITY_MATRIX {
        p.extend_from_slice(&m.to_be_bytes());
    }
    p.extend_from_slice(&(u32::from(width) << 16).to_be_bytes());
    p.extend_from_slice(&(u32::from(height) << 16).to_be_bytes());
    let mut out = Vec::with_capacity(104);
    write_box(&mut out, b"tkhd", &p)?;
    Ok(out)
}

pub(super) fn build_mdhd_v1(
    timescale: u32,
    duration: u64,
    language: [u8; 3],
) -> Result<Vec<u8>, CmafError> {
    let mut p = Vec::with_capacity(36);
    write_fullbox_header(&mut p, 1, 0);
    p.extend_from_slice(&0u64.to_be_bytes());
    p.extend_from_slice(&0u64.to_be_bytes());
    p.extend_from_slice(&timescale.to_be_bytes());
    p.extend_from_slice(&duration.to_be_bytes());
    p.extend_from_slice(&pack_iso639_2t(language).to_be_bytes());
    p.extend_from_slice(&0u16.to_be_bytes());
    let mut out = Vec::with_capacity(44);
    write_box(&mut out, b"mdhd", &p)?;
    Ok(out)
}

pub(super) fn build_hdlr_vide() -> Result<Vec<u8>, CmafError> {
    let name = b"Synth Video Handler\0";
    let mut p = Vec::with_capacity(24 + name.len());
    write_fullbox_header(&mut p, 0, 0);
    p.extend_from_slice(&0u32.to_be_bytes());
    p.extend_from_slice(b"vide");
    p.extend_from_slice(&[0u8; 12]);
    p.extend_from_slice(name);
    let mut out = Vec::with_capacity(8 + p.len());
    write_box(&mut out, b"hdlr", &p)?;
    Ok(out)
}

pub(super) fn build_vmhd() -> Result<Vec<u8>, CmafError> {
    let mut p = Vec::with_capacity(12);
    write_fullbox_header(&mut p, 0, 1);
    p.extend_from_slice(&0u16.to_be_bytes());
    p.extend_from_slice(&[0u8; 6]);
    let mut out = Vec::with_capacity(20);
    write_box(&mut out, b"vmhd", &p)?;
    Ok(out)
}

pub(super) fn build_dinf() -> Result<Vec<u8>, CmafError> {
    let mut url_p = Vec::with_capacity(4);
    write_fullbox_header(&mut url_p, 0, 1);
    let mut url_box = Vec::with_capacity(12);
    write_box(&mut url_box, b"url ", &url_p)?;

    let mut dref_p = Vec::with_capacity(8 + url_box.len());
    write_fullbox_header(&mut dref_p, 0, 0);
    dref_p.extend_from_slice(&1u32.to_be_bytes());
    dref_p.extend_from_slice(&url_box);
    let mut dref_box = Vec::with_capacity(8 + dref_p.len());
    write_box(&mut dref_box, b"dref", &dref_p)?;

    let mut dinf_box = Vec::with_capacity(8 + dref_box.len());
    write_box(&mut dinf_box, b"dinf", &dref_box)?;
    Ok(dinf_box)
}

fn build_colr_nclx(color: NclxColorInfo) -> Result<Vec<u8>, CmafError> {
    let mut p = Vec::with_capacity(11);
    p.extend_from_slice(b"nclx");
    p.extend_from_slice(&color.colour_primaries.to_be_bytes());
    p.extend_from_slice(&color.transfer_characteristics.to_be_bytes());
    p.extend_from_slice(&color.matrix_coefficients.to_be_bytes());
    p.push(if color.full_range { 0x80 } else { 0x00 });
    let mut out = Vec::with_capacity(19);
    write_box(&mut out, b"colr", &p)?;
    Ok(out)
}

fn build_mdcv(mdcv: MasteringDisplayColorVolume) -> Result<Vec<u8>, CmafError> {
    let mut p = Vec::with_capacity(24);
    p.extend_from_slice(&mdcv.green_x.to_be_bytes());
    p.extend_from_slice(&mdcv.green_y.to_be_bytes());
    p.extend_from_slice(&mdcv.blue_x.to_be_bytes());
    p.extend_from_slice(&mdcv.blue_y.to_be_bytes());
    p.extend_from_slice(&mdcv.red_x.to_be_bytes());
    p.extend_from_slice(&mdcv.red_y.to_be_bytes());
    p.extend_from_slice(&mdcv.white_x.to_be_bytes());
    p.extend_from_slice(&mdcv.white_y.to_be_bytes());
    p.extend_from_slice(&mdcv.max_luminance_10000ths.to_be_bytes());
    p.extend_from_slice(&mdcv.min_luminance_10000ths.to_be_bytes());
    let mut out = Vec::with_capacity(32);
    write_box(&mut out, b"mdcv", &p)?;
    Ok(out)
}

fn build_clli(clli: ContentLightLevelInfo) -> Result<Vec<u8>, CmafError> {
    let mut p = Vec::with_capacity(4);
    p.extend_from_slice(&clli.max_content_light_level.to_be_bytes());
    p.extend_from_slice(&clli.max_pic_average_light_level.to_be_bytes());
    let mut out = Vec::with_capacity(12);
    write_box(&mut out, b"clli", &p)?;
    Ok(out)
}

fn build_stsd(config: &CmafTrackConfig) -> Result<Vec<u8>, CmafError> {
    let mut entry_p = Vec::with_capacity(192);
    entry_p.extend_from_slice(&[0u8; 6]);
    entry_p.extend_from_slice(&1u16.to_be_bytes());
    entry_p.extend_from_slice(&0u16.to_be_bytes());
    entry_p.extend_from_slice(&0u16.to_be_bytes());
    entry_p.extend_from_slice(&[0u8; 12]);
    entry_p.extend_from_slice(&config.width.to_be_bytes());
    entry_p.extend_from_slice(&config.height.to_be_bytes());
    entry_p.extend_from_slice(&0x0048_0000u32.to_be_bytes());
    entry_p.extend_from_slice(&0x0048_0000u32.to_be_bytes());
    entry_p.extend_from_slice(&0u32.to_be_bytes());
    entry_p.extend_from_slice(&1u16.to_be_bytes());
    let mut compressor = [0u8; 32];
    let label: &[u8] = match &config.codec {
        CmafVideoCodec::Av1(_) => b"Synth AV1 CMAF",
        CmafVideoCodec::Hevc(_) => b"Synth HEVC CMAF",
    };
    let label_len = label.len().min(31);
    compressor[0] = label_len as u8;
    compressor[1..1 + label_len].copy_from_slice(&label[..label_len]);
    entry_p.extend_from_slice(&compressor);
    entry_p.extend_from_slice(&0x0018u16.to_be_bytes());
    entry_p.extend_from_slice(&(-1i16).to_be_bytes());

    match &config.codec {
        CmafVideoCodec::Av1(av1) => {
            let av1c_payload = av1.to_av1c_payload()?;
            write_box(&mut entry_p, b"av1C", &av1c_payload)?;
        }
        CmafVideoCodec::Hevc(hevc) => {
            let hvcc_payload = hevc.to_hvcc_payload()?;
            write_box(&mut entry_p, b"hvcC", &hvcc_payload)?;
        }
    }
    entry_p.extend_from_slice(&build_colr_nclx(config.color)?);
    if let Some(mdcv) = config.mdcv {
        entry_p.extend_from_slice(&build_mdcv(mdcv)?);
    }
    if let Some(clli) = config.clli {
        entry_p.extend_from_slice(&build_clli(clli)?);
    }

    let sample_entry_fourcc = config.codec.sample_entry_fourcc();
    let mut sample_entry_box = Vec::with_capacity(8 + entry_p.len());
    write_box(&mut sample_entry_box, &sample_entry_fourcc, &entry_p)?;

    let mut stsd_p = Vec::with_capacity(8 + sample_entry_box.len());
    write_fullbox_header(&mut stsd_p, 0, 0);
    stsd_p.extend_from_slice(&1u32.to_be_bytes());
    stsd_p.extend_from_slice(&sample_entry_box);
    let mut stsd_box = Vec::with_capacity(8 + stsd_p.len());
    write_box(&mut stsd_box, b"stsd", &stsd_p)?;
    Ok(stsd_box)
}

fn build_empty_sample_table_box(
    fourcc: &[u8; 4],
    extra_zero_u32: bool,
) -> Result<Vec<u8>, CmafError> {
    let mut p = Vec::with_capacity(12);
    write_fullbox_header(&mut p, 0, 0);
    if extra_zero_u32 {
        p.extend_from_slice(&0u32.to_be_bytes());
    }
    p.extend_from_slice(&0u32.to_be_bytes());
    let mut out = Vec::with_capacity(8 + p.len());
    write_box(&mut out, fourcc, &p)?;
    Ok(out)
}

pub(super) fn build_stbl(config: &CmafTrackConfig) -> Result<Vec<u8>, CmafError> {
    let mut p = Vec::with_capacity(256);
    p.extend_from_slice(&build_stsd(config)?);
    p.extend_from_slice(&build_empty_sample_table_box(b"stts", false)?);
    p.extend_from_slice(&build_empty_sample_table_box(b"stsc", false)?);
    p.extend_from_slice(&build_empty_sample_table_box(b"stsz", true)?);
    p.extend_from_slice(&build_empty_sample_table_box(b"stco", false)?);
    let mut out = Vec::with_capacity(8 + p.len());
    write_box(&mut out, b"stbl", &p)?;
    Ok(out)
}

pub(super) fn build_mvex(config: &CmafTrackConfig) -> Result<Vec<u8>, CmafError> {
    let mut p = Vec::with_capacity(64);
    if config.fragment_duration > 0 {
        let mut mehd_p = Vec::with_capacity(12);
        write_fullbox_header(&mut mehd_p, 1, 0);
        mehd_p.extend_from_slice(&config.fragment_duration.to_be_bytes());
        write_box(&mut p, b"mehd", &mehd_p)?;
    }
    let mut trex_p = Vec::with_capacity(24);
    write_fullbox_header(&mut trex_p, 0, 0);
    trex_p.extend_from_slice(&config.track_id.to_be_bytes());
    trex_p.extend_from_slice(&1u32.to_be_bytes());
    trex_p.extend_from_slice(&config.default_sample_duration.to_be_bytes());
    trex_p.extend_from_slice(&0u32.to_be_bytes());
    trex_p.extend_from_slice(&SAMPLE_FLAG_NON_SYNC.to_be_bytes());
    write_box(&mut p, b"trex", &trex_p)?;

    let mut out = Vec::with_capacity(8 + p.len());
    write_box(&mut out, b"mvex", &p)?;
    Ok(out)
}
