// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::abr_manifests::{
    build_hls_and_dash_abr_manifests, CmafAbrSegmentRef, CmafAbrVariant,
};
use super::bitstream_parsers::{
    annexb_hevc_to_hvc1_samples, extract_av1_sequence_header_obu, split_av1_temporal_units,
};
use super::cmaf_segments::{build_cmaf_init_segment, build_cmaf_media_segment};
use super::color_metadata::{
    ContentLightLevelInfo, MasteringDisplayColorVolume, NclxColorInfo,
};
use super::errors::CmafError;
use super::isobmff_parser::parse_isobmff_boxes;
use super::track_config::CmafTrackConfig;
use super::validate_media::validate_cmaf_init_and_media_segment;
use super::{
    CMAF_BRAND_AV01, CMAF_BRAND_CMFC, CMAF_BRAND_ISO6, CMAF_BRAND_MP41, CMAF_BRAND_MSDH,
    CMAF_BRAND_MSIX, SAMPLE_FLAG_NON_SYNC, SAMPLE_FLAG_SYNC,
};

fn write_leb128_obu(obu_type: u8, payload: &[u8]) -> Vec<u8> {
    let header = (obu_type & 0x0F) << 3 | 0x02;
    let mut out = vec![header];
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
    out
}

fn build_valid_av1_obu_test_stream() -> Vec<u8> {
    let seq_hdr_payload = [0x00, 0x00, 0x00, 0x04, 0x2F, 0xC0, 0x20, 0x40];
    let key_frame_payload = [0x10, 0x44, 0x88, 0xAA, 0xCC, 0xEE, 0x01, 0x02];
    let inter_frame_payload = [0x20, 0x11, 0x22, 0x33, 0x44, 0x55];

    let mut stream = Vec::new();
    stream.extend_from_slice(&write_leb128_obu(2, &[]));
    stream.extend_from_slice(&write_leb128_obu(1, &seq_hdr_payload));
    stream.extend_from_slice(&write_leb128_obu(6, &key_frame_payload));
    stream.extend_from_slice(&write_leb128_obu(2, &[]));
    stream.extend_from_slice(&write_leb128_obu(6, &inter_frame_payload));
    stream
}

fn build_valid_hevc_annexb_test_stream() -> Vec<u8> {
    let vps = vec![
        0x40, 0x01, 0x0C, 0x01, 0xFF, 0xFF, 0x02, 0x20, 0x00, 0x00, 0x03, 0x00, 0x90,
    ];
    let sps = vec![
        0x42, 0x01, 0x01, 0x02, 0x20, 0x00, 0x00, 0x03, 0x00, 0x90, 0x00, 0x00, 0x03, 0x00, 0x00,
        0x78,
    ];
    let pps = vec![0x44, 0x01, 0xC1, 0x73, 0xD1, 0x89];
    let idr = vec![0x26, 0x01, 0xAF, 0x01, 0x02, 0x03, 0x04, 0x05];
    let trail = vec![0x02, 0x01, 0xD0, 0x10, 0x20, 0x30];

    let mut stream = Vec::new();
    for nal in [&vps, &sps, &pps, &idr, &trail] {
        stream.extend_from_slice(&[0x00, 0x00, 0x00, 0x01]);
        stream.extend_from_slice(nal);
    }
    stream
}

#[test]
fn av1_hdr10_pq_cmaf_mux_and_recursive_parse_succeeds() {
    let obu_stream = build_valid_av1_obu_test_stream();
    let seq_hdr =
        extract_av1_sequence_header_obu(&obu_stream).expect("extract OBU_SEQUENCE_HEADER");
    let samples = split_av1_temporal_units(&obu_stream, 3_750).expect("split AV1 temporal units");
    assert_eq!(samples.len(), 2);
    assert!(samples[0].is_sync);
    assert!(!samples[1].is_sync);

    let mut cfg = CmafTrackConfig::av1_hdr10_pq(
        1920,
        1080,
        90_000,
        3_750,
        8,
        seq_hdr,
        MasteringDisplayColorVolume::display_p3_d65_1000nit(),
        ContentLightLevelInfo::hdr10_1000_400(),
    );
    cfg.fragment_duration = 7_500;

    let init_mp4 = build_cmaf_init_segment(&cfg).expect("build init.mp4");
    let seg_m4s = build_cmaf_media_segment(1, 1, 0, &samples).expect("build seg_0001.m4s");

    let init_boxes = parse_isobmff_boxes(&init_mp4).expect("parse init boxes");
    assert_eq!(init_boxes.len(), 2);
    assert_eq!(&init_boxes[0].fourcc, b"ftyp");
    assert_eq!(&init_boxes[1].fourcc, b"moov");
    let moov = &init_boxes[1];
    assert!(moov.find_child(b"mvhd").is_some());
    assert!(moov
        .find_child(b"mvex")
        .and_then(|m| m.find_child(b"trex"))
        .is_some());
    assert!(moov
        .find_child(b"mvex")
        .and_then(|m| m.find_child(b"mehd"))
        .is_some());
    let stsd = moov
        .find_descendant(&[b"trak", b"mdia", b"minf", b"stbl", b"stsd"])
        .expect("stsd present");
    let av01 = stsd.find_child(b"av01").expect("av01 VisualSampleEntry");
    assert!(av01.find_child(b"av1C").is_some());
    assert!(av01.find_child(b"colr").is_some());
    assert!(av01.find_child(b"mdcv").is_some());
    assert!(av01.find_child(b"clli").is_some());

    let report = validate_cmaf_init_and_media_segment(&init_mp4, &seg_m4s)
        .expect("full CMAF HDR10 PQ validation");
    assert_eq!(report.init.major_brand, CMAF_BRAND_CMFC);
    assert!(report.init.compatible_brands.contains(&CMAF_BRAND_ISO6));
    assert!(report.init.compatible_brands.contains(&CMAF_BRAND_AV01));
    assert!(report.init.compatible_brands.contains(&CMAF_BRAND_MP41));
    assert_eq!(report.init.mvhd_version, 1);
    assert_eq!(report.init.tkhd_version, 1);
    assert_eq!(report.init.mdhd_version, 1);
    assert_eq!(report.init.width, 1920);
    assert_eq!(report.init.height, 1080);
    assert_eq!(report.init.mvhd_timescale, 90_000);
    assert_eq!(report.init.color, NclxColorInfo::hdr10_bt2020_pq());
    assert_eq!(
        report.init.mdcv,
        Some(MasteringDisplayColorVolume::display_p3_d65_1000nit())
    );
    assert_eq!(
        report.init.clli,
        Some(ContentLightLevelInfo::hdr10_1000_400())
    );
    assert_eq!(
        report.init.codec.rfc6381_codec_string(&report.init.color),
        "av01.0.08M.10.0.110.09.16.09.0"
    );

    assert_eq!(report.segment.major_brand, CMAF_BRAND_MSDH);
    assert!(report.segment.compatible_brands.contains(&CMAF_BRAND_MSIX));
    assert!(report.segment.compatible_brands.contains(&CMAF_BRAND_CMFC));
    assert_eq!(report.segment.tfdt_version, 1);
    assert_eq!(report.segment.sequence_number, 1);
    assert_eq!(report.segment.samples.len(), 2);
    assert_eq!(report.segment.samples[0].flags, Some(SAMPLE_FLAG_SYNC));
    assert_eq!(report.segment.samples[1].flags, Some(SAMPLE_FLAG_NON_SYNC));
    assert_eq!(
        report.segment.moof_offset + (report.segment.trun_data_offset as u64),
        report.segment.mdat_payload_offset
    );
    assert_eq!(
        report.segment.total_sample_bytes,
        report.segment.mdat_payload_len
    );
}

#[test]
fn hevc_hdr10_and_sdr_bt709_variants_plus_hls_dash_manifests_succeed() {
    let annexb = build_valid_hevc_annexb_test_stream();
    let (vps, sps, pps, hevc_samples) =
        annexb_hevc_to_hvc1_samples(&annexb, 3_750).expect("packetize HEVC Annex-B");
    assert_eq!(hevc_samples.len(), 2);
    assert!(hevc_samples[0].is_sync);
    assert!(!hevc_samples[1].is_sync);

    let hevc_cfg = CmafTrackConfig::hevc_hdr10_pq(
        1920,
        1080,
        90_000,
        3_750,
        120,
        vps,
        sps,
        pps,
        MasteringDisplayColorVolume::bt2020_d65_1000nit(),
        ContentLightLevelInfo::hdr10_1000_400(),
    );
    let hevc_init = build_cmaf_init_segment(&hevc_cfg).expect("HEVC init.mp4");
    let hevc_seg = build_cmaf_media_segment(1, 1, 0, &hevc_samples).expect("HEVC seg_0001.m4s");
    let hevc_rep = validate_cmaf_init_and_media_segment(&hevc_init, &hevc_seg)
        .expect("HEVC HDR10 CMAF valid");
    assert_eq!(
        hevc_rep.init.codec.rfc6381_codec_string(&hevc_rep.init.color),
        "hvc1.2.4.L120.90"
    );

    let obu_stream = build_valid_av1_obu_test_stream();
    let seq_hdr = extract_av1_sequence_header_obu(&obu_stream).unwrap();
    let av1_samples = split_av1_temporal_units(&obu_stream, 3_750).unwrap();

    let av1_hdr_cfg = CmafTrackConfig::av1_hdr10_pq(
        3840,
        2160,
        90_000,
        3_750,
        12,
        seq_hdr.clone(),
        MasteringDisplayColorVolume::display_p3_d65_1000nit(),
        ContentLightLevelInfo::hdr10_1000_400(),
    );
    let av1_sdr_cfg = CmafTrackConfig::av1_sdr_bt709(1920, 1080, 90_000, 3_750, 8, seq_hdr);
    let sdr_init = build_cmaf_init_segment(&av1_sdr_cfg).expect("SDR init.mp4");
    let sdr_seg = build_cmaf_media_segment(1, 1, 0, &av1_samples).expect("SDR seg_0001.m4s");
    let sdr_rep =
        validate_cmaf_init_and_media_segment(&sdr_init, &sdr_seg).expect("SDR BT.709 CMAF valid");
    assert_eq!(sdr_rep.init.color, NclxColorInfo::sdr_bt709());
    assert_eq!(sdr_rep.init.mdcv, None);
    assert_eq!(sdr_rep.init.clli, None);
    assert_eq!(
        sdr_rep.init.codec.rfc6381_codec_string(&sdr_rep.init.color),
        "av01.0.08M.08.0.110.01.01.01.0"
    );

    let variants = vec![
        CmafAbrVariant::from_track_config(
            "av1_hdr10_2160p",
            &av1_hdr_cfg,
            24,
            1,
            16_000_000,
            12_500_000,
            false,
            vec![
                CmafAbrSegmentRef {
                    sequence_number: 1,
                    uri: "av1_hdr10_2160p/seg_0001.m4s".into(),
                    duration_ticks: 180_000,
                },
                CmafAbrSegmentRef {
                    sequence_number: 2,
                    uri: "av1_hdr10_2160p/seg_0002.m4s".into(),
                    duration_ticks: 180_000,
                },
            ],
        ),
        CmafAbrVariant::from_track_config(
            "hevc_hdr10_1080p",
            &hevc_cfg,
            24,
            1,
            10_000_000,
            8_000_000,
            false,
            vec![CmafAbrSegmentRef {
                sequence_number: 1,
                uri: "hevc_hdr10_1080p/seg_0001.m4s".into(),
                duration_ticks: 360_000,
            }],
        ),
        CmafAbrVariant::from_track_config(
            "av1_sdr_1080p",
            &av1_sdr_cfg,
            24,
            1,
            5_000_000,
            3_800_000,
            false,
            vec![CmafAbrSegmentRef {
                sequence_number: 1,
                uri: "av1_sdr_1080p/seg_0001.m4s".into(),
                duration_ticks: 360_000,
            }],
        ),
    ];

    let bundle = build_hls_and_dash_abr_manifests(&variants).expect("build HLS+DASH bundle");
    assert!(bundle.master_m3u8.contains("#EXT-X-VERSION:7"));
    assert!(bundle.master_m3u8.contains("#EXT-X-INDEPENDENT-SEGMENTS"));
    assert!(bundle
        .master_m3u8
        .contains("CODECS=\"av01.0.12M.10.0.110.09.16.09.0\",VIDEO-RANGE=PQ"));
    assert!(bundle
        .master_m3u8
        .contains("CODECS=\"hvc1.2.4.L120.90\",VIDEO-RANGE=PQ"));
    assert!(bundle
        .master_m3u8
        .contains("CODECS=\"av01.0.08M.08.0.110.01.01.01.0\",VIDEO-RANGE=SDR"));
    assert!(bundle.master_m3u8.contains("variant_av1_hdr10_2160p.m3u8"));
    assert!(bundle.master_m3u8.contains("variant_av1_sdr_1080p.m3u8"));

    let hdr_v = &bundle.variant_playlists["variant_av1_hdr10_2160p.m3u8"];
    assert!(hdr_v.contains("#EXT-X-MAP:URI=\"av1_hdr10_2160p/init.mp4\""));
    assert!(hdr_v.contains("av1_hdr10_2160p/seg_0001.m4s"));
    assert!(hdr_v.contains("av1_hdr10_2160p/seg_0002.m4s"));
    assert!(hdr_v.contains("#EXT-X-ENDLIST"));

    assert!(bundle
        .manifest_mpd
        .contains("profiles=\"urn:mpeg:dash:profile:isoff-live:2011,urn:mpeg:dash:profile:cmaf:2019\""));
    assert!(bundle
        .manifest_mpd
        .contains("schemeIdUri=\"urn:mpeg:mpegB:cicp:TransferCharacteristics\" value=\"16\""));
    assert!(bundle
        .manifest_mpd
        .contains("schemeIdUri=\"urn:mpeg:mpegB:cicp:TransferCharacteristics\" value=\"1\""));
    assert!(bundle
        .manifest_mpd
        .contains("initialization=\"av1_hdr10_2160p/init.mp4\" media=\"av1_hdr10_2160p/seg_$Number%04d$.m4s\""));
    assert!(bundle
        .manifest_mpd
        .contains("mediaPresentationDuration=\"PT4.000S\""));
    assert!(bundle
        .manifest_mpd
        .contains("<S t=\"0\" d=\"180000\" r=\"1\"/>"));
}

#[test]
fn corrupt_and_truncated_isobmff_boxes_fail_closed() {
    let obu_stream = build_valid_av1_obu_test_stream();
    let seq_hdr = extract_av1_sequence_header_obu(&obu_stream).unwrap();
    let samples = split_av1_temporal_units(&obu_stream, 3_750).unwrap();
    let cfg = CmafTrackConfig::av1_sdr_bt709(1280, 720, 90_000, 3_750, 8, seq_hdr);
    let init_mp4 = build_cmaf_init_segment(&cfg).unwrap();
    let seg_m4s = build_cmaf_media_segment(1, 1, 0, &samples).unwrap();

    let truncated = &init_mp4[..init_mp4.len() - 5];
    assert!(matches!(
        parse_isobmff_boxes(truncated),
        Err(CmafError::TruncatedBox { .. })
    ));

    let mut with_garbage = init_mp4.clone();
    with_garbage.extend_from_slice(&[0xDE, 0xAD, 0xBE]);
    assert!(matches!(
        parse_isobmff_boxes(&with_garbage),
        Err(CmafError::TruncatedBox { .. })
    ));

    let mut bad_size = vec![0, 0, 0, 4, b'f', b't', b'y', b'p'];
    assert!(matches!(
        parse_isobmff_boxes(&bad_size),
        Err(CmafError::InvalidBoxSize { .. })
    ));
    bad_size[3] = 8;
    assert!(parse_isobmff_boxes(&bad_size).is_ok());

    let mut bad_seg = seg_m4s.clone();
    let trun_pos = bad_seg
        .windows(4)
        .position(|w| w == b"trun")
        .expect("trun FourCC present");
    let data_offset_pos = trun_pos + 12;
    let orig = i32::from_be_bytes(
        bad_seg[data_offset_pos..data_offset_pos + 4]
            .try_into()
            .unwrap(),
    );
    bad_seg[data_offset_pos..data_offset_pos + 4].copy_from_slice(&(orig + 4).to_be_bytes());
    assert!(matches!(
        validate_cmaf_init_and_media_segment(&init_mp4, &bad_seg),
        Err(CmafError::InvalidTrunDataOffset { .. })
    ));

    let mut padded_seg = seg_m4s.clone();
    let mdat_pos = padded_seg
        .windows(4)
        .rposition(|w| w == b"mdat")
        .expect("mdat FourCC present");
    let mdat_sz_pos = mdat_pos - 4;
    let orig_mdat_sz =
        u32::from_be_bytes(padded_seg[mdat_sz_pos..mdat_sz_pos + 4].try_into().unwrap());
    padded_seg[mdat_sz_pos..mdat_sz_pos + 4].copy_from_slice(&(orig_mdat_sz + 1).to_be_bytes());
    padded_seg.push(0x00);
    assert!(matches!(
        validate_cmaf_init_and_media_segment(&init_mp4, &padded_seg),
        Err(CmafError::MdatSampleMismatch { .. })
    ));
}
