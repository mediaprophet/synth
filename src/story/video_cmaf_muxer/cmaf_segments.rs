// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::errors::CmafError;
use super::isobmff_writer::{
    build_dinf, build_ftyp_or_styp, build_hdlr_vide, build_mdhd_v1, build_mvex, build_mvhd_v1,
    build_stbl, build_tkhd_v1, build_vmhd, write_box, write_fullbox_header,
};
use super::track_config::{CmafMediaSample, CmafTrackConfig};
use super::{
    CMAF_BRAND_CMFC, CMAF_BRAND_ISO6, CMAF_BRAND_MP41, CMAF_BRAND_MSDH, CMAF_BRAND_MSIX,
    SAMPLE_FLAG_NON_SYNC, SAMPLE_FLAG_SYNC, TFHD_FLAG_DEFAULT_BASE_IS_MOOF,
    TRUN_FLAG_DATA_OFFSET_PRESENT, TRUN_FLAG_SAMPLE_CTS_OFFSET_PRESENT,
    TRUN_FLAG_SAMPLE_DURATION_PRESENT, TRUN_FLAG_SAMPLE_FLAGS_PRESENT,
    TRUN_FLAG_SAMPLE_SIZE_PRESENT,
};

/// Build a standards-compliant CMAF initialization segment (`init.mp4`).
pub fn build_cmaf_init_segment(config: &CmafTrackConfig) -> Result<Vec<u8>, CmafError> {
    config.validate()?;
    let codec_brand = config.codec.sample_entry_fourcc();
    let ftyp = build_ftyp_or_styp(
        b"ftyp",
        CMAF_BRAND_CMFC,
        0,
        &[CMAF_BRAND_CMFC, CMAF_BRAND_ISO6, codec_brand, CMAF_BRAND_MP41],
    )?;

    let mut minf_p = Vec::with_capacity(384);
    minf_p.extend_from_slice(&build_vmhd()?);
    minf_p.extend_from_slice(&build_dinf()?);
    minf_p.extend_from_slice(&build_stbl(config)?);
    let mut minf = Vec::with_capacity(8 + minf_p.len());
    write_box(&mut minf, b"minf", &minf_p)?;

    let mut mdia_p = Vec::with_capacity(512);
    mdia_p.extend_from_slice(&build_mdhd_v1(config.timescale, 0, config.language)?);
    mdia_p.extend_from_slice(&build_hdlr_vide()?);
    mdia_p.extend_from_slice(&minf);
    let mut mdia = Vec::with_capacity(8 + mdia_p.len());
    write_box(&mut mdia, b"mdia", &mdia_p)?;

    let mut trak_p = Vec::with_capacity(640);
    trak_p.extend_from_slice(&build_tkhd_v1(config.track_id, 0, config.width, config.height)?);
    trak_p.extend_from_slice(&mdia);
    let mut trak = Vec::with_capacity(8 + trak_p.len());
    write_box(&mut trak, b"trak", &trak_p)?;

    let mut moov_p = Vec::with_capacity(800);
    moov_p.extend_from_slice(&build_mvhd_v1(
        config.timescale,
        0,
        config.track_id.saturating_add(1),
    )?);
    moov_p.extend_from_slice(&trak);
    moov_p.extend_from_slice(&build_mvex(config)?);
    let mut moov = Vec::with_capacity(8 + moov_p.len());
    write_box(&mut moov, b"moov", &moov_p)?;

    let mut out = Vec::with_capacity(ftyp.len() + moov.len());
    out.extend_from_slice(&ftyp);
    out.extend_from_slice(&moov);
    Ok(out)
}

fn build_trun(samples: &[CmafMediaSample], data_offset: i32) -> Result<Vec<u8>, CmafError> {
    let use_cts = samples.iter().any(|s| s.composition_time_offset != 0);
    let version = if use_cts { 1u8 } else { 0u8 };
    let mut flags = TRUN_FLAG_DATA_OFFSET_PRESENT
        | TRUN_FLAG_SAMPLE_DURATION_PRESENT
        | TRUN_FLAG_SAMPLE_SIZE_PRESENT
        | TRUN_FLAG_SAMPLE_FLAGS_PRESENT;
    if use_cts {
        flags |= TRUN_FLAG_SAMPLE_CTS_OFFSET_PRESENT;
    }

    let sample_count = u32::try_from(samples.len()).map_err(|_| {
        CmafError::InvalidConfig("segment sample count exceeds u32".to_string())
    })?;
    let per_sample_bytes = if use_cts { 16 } else { 12 };
    let mut p = Vec::with_capacity(12 + samples.len() * per_sample_bytes);
    write_fullbox_header(&mut p, version, flags);
    p.extend_from_slice(&sample_count.to_be_bytes());
    p.extend_from_slice(&data_offset.to_be_bytes());
    for s in samples {
        let sz = u32::try_from(s.data.len()).map_err(|_| {
            CmafError::InvalidConfig("sample payload exceeds u32".to_string())
        })?;
        let sflags = s.flags_override.unwrap_or(if s.is_sync {
            SAMPLE_FLAG_SYNC
        } else {
            SAMPLE_FLAG_NON_SYNC
        });
        p.extend_from_slice(&s.duration.to_be_bytes());
        p.extend_from_slice(&sz.to_be_bytes());
        p.extend_from_slice(&sflags.to_be_bytes());
        if use_cts {
            p.extend_from_slice(&s.composition_time_offset.to_be_bytes());
        }
    }
    let mut out = Vec::with_capacity(8 + p.len());
    write_box(&mut out, b"trun", &p)?;
    Ok(out)
}

fn build_moof_for_samples(
    sequence_number: u32,
    track_id: u32,
    base_media_decode_time: u64,
    samples: &[CmafMediaSample],
    data_offset: i32,
) -> Result<Vec<u8>, CmafError> {
    let mut mfhd_p = Vec::with_capacity(8);
    write_fullbox_header(&mut mfhd_p, 0, 0);
    mfhd_p.extend_from_slice(&sequence_number.to_be_bytes());
    let mut mfhd = Vec::with_capacity(16);
    write_box(&mut mfhd, b"mfhd", &mfhd_p)?;

    let mut tfhd_p = Vec::with_capacity(8);
    write_fullbox_header(&mut tfhd_p, 0, TFHD_FLAG_DEFAULT_BASE_IS_MOOF);
    tfhd_p.extend_from_slice(&track_id.to_be_bytes());
    let mut tfhd = Vec::with_capacity(16);
    write_box(&mut tfhd, b"tfhd", &tfhd_p)?;

    let mut tfdt_p = Vec::with_capacity(12);
    write_fullbox_header(&mut tfdt_p, 1, 0);
    tfdt_p.extend_from_slice(&base_media_decode_time.to_be_bytes());
    let mut tfdt = Vec::with_capacity(20);
    write_box(&mut tfdt, b"tfdt", &tfdt_p)?;

    let trun = build_trun(samples, data_offset)?;

    let mut traf_p = Vec::with_capacity(tfhd.len() + tfdt.len() + trun.len());
    traf_p.extend_from_slice(&tfhd);
    traf_p.extend_from_slice(&tfdt);
    traf_p.extend_from_slice(&trun);
    let mut traf = Vec::with_capacity(8 + traf_p.len());
    write_box(&mut traf, b"traf", &traf_p)?;

    let mut moof_p = Vec::with_capacity(mfhd.len() + traf.len());
    moof_p.extend_from_slice(&mfhd);
    moof_p.extend_from_slice(&traf);
    let mut moof = Vec::with_capacity(8 + moof_p.len());
    write_box(&mut moof, b"moof", &moof_p)?;
    Ok(moof)
}

/// Build a standards-compliant CMAF media segment (`seg_NNNN.m4s`) with `styp`, `moof` (`mfhd`,
/// `traf` -> `tfhd`, `tfdt` v1, `trun` with exact `data_offset`), and `mdat`.
pub fn build_cmaf_media_segment(
    sequence_number: u32,
    track_id: u32,
    base_media_decode_time: u64,
    samples: &[CmafMediaSample],
) -> Result<Vec<u8>, CmafError> {
    if sequence_number == 0 || track_id == 0 {
        return Err(CmafError::InvalidConfig(
            "sequence_number and track_id must be >= 1".to_string(),
        ));
    }
    if samples.is_empty() {
        return Err(CmafError::InvalidConfig(
            "CMAF media segment requires at least 1 sample".to_string(),
        ));
    }
    let mut mdat_payload_len = 0usize;
    for (idx, s) in samples.iter().enumerate() {
        if s.duration == 0 {
            return Err(CmafError::InvalidConfig(format!(
                "sample[{idx}] has duration=0"
            )));
        }
        if s.data.is_empty() {
            return Err(CmafError::InvalidConfig(format!(
                "sample[{idx}] has empty bitstream payload"
            )));
        }
        mdat_payload_len = mdat_payload_len
            .checked_add(s.data.len())
            .ok_or_else(|| CmafError::InvalidConfig("mdat payload length overflow".to_string()))?;
    }

    let styp = build_ftyp_or_styp(
        b"styp",
        CMAF_BRAND_MSDH,
        0,
        &[CMAF_BRAND_MSDH, CMAF_BRAND_MSIX, CMAF_BRAND_CMFC],
    )?;

    let probe_moof =
        build_moof_for_samples(sequence_number, track_id, base_media_decode_time, samples, 0)?;
    let mdat_header_len = if mdat_payload_len + 8 <= u32::MAX as usize {
        8usize
    } else {
        16usize
    };
    let exact_data_offset = i32::try_from(probe_moof.len() + mdat_header_len).map_err(|_| {
        CmafError::InvalidConfig("moof size exceeds i32 trun.data_offset".to_string())
    })?;

    let moof = build_moof_for_samples(
        sequence_number,
        track_id,
        base_media_decode_time,
        samples,
        exact_data_offset,
    )?;
    debug_assert_eq!(moof.len(), probe_moof.len());

    let mut mdat_payload = Vec::with_capacity(mdat_payload_len);
    for s in samples {
        mdat_payload.extend_from_slice(&s.data);
    }
    let mut mdat = Vec::with_capacity(mdat_header_len + mdat_payload.len());
    write_box(&mut mdat, b"mdat", &mdat_payload)?;

    let mut out = Vec::with_capacity(styp.len() + moof.len() + mdat.len());
    out.extend_from_slice(&styp);
    out.extend_from_slice(&moof);
    out.extend_from_slice(&mdat);
    Ok(out)
}
