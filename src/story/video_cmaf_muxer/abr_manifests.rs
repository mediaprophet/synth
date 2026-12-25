// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use super::color_metadata::ColorGradingTransfer;
use super::errors::CmafError;
use super::track_config::CmafTrackConfig;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CmafAbrSegmentRef {
    pub sequence_number: u32,
    pub uri: String,
    pub duration_ticks: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CmafAbrVariant {
    pub id: String,
    pub width: u16,
    pub height: u16,
    pub frame_rate_num: u32,
    pub frame_rate_den: u32,
    pub timescale: u32,
    pub bandwidth_bps: u64,
    pub average_bandwidth_bps: u64,
    pub codecs: String,
    pub transfer: ColorGradingTransfer,
    pub init_uri: String,
    pub media_template: String,
    pub variant_playlist_uri: String,
    pub segments: Vec<CmafAbrSegmentRef>,
}

impl CmafAbrVariant {
    #[allow(clippy::too_many_arguments)]
    pub fn from_track_config(
        id: impl Into<String>,
        track: &CmafTrackConfig,
        frame_rate_num: u32,
        frame_rate_den: u32,
        bandwidth_bps: u64,
        average_bandwidth_bps: u64,
        flat_layout: bool,
        segments: Vec<CmafAbrSegmentRef>,
    ) -> Self {
        let id = id.into();
        let (init_uri, media_template) = if flat_layout {
            ("init.mp4".to_string(), "seg_$Number%04d$.m4s".to_string())
        } else {
            (
                format!("{id}/init.mp4"),
                format!("{id}/seg_$Number%04d$.m4s"),
            )
        };
        let variant_playlist_uri = format!("variant_{id}.m3u8");
        Self {
            id,
            width: track.width,
            height: track.height,
            frame_rate_num: frame_rate_num.max(1),
            frame_rate_den: frame_rate_den.max(1),
            timescale: track.timescale.max(1),
            bandwidth_bps,
            average_bandwidth_bps,
            codecs: track.codec.rfc6381_codec_string(&track.color),
            transfer: track.color.transfer_enum(),
            init_uri,
            media_template,
            variant_playlist_uri,
            segments,
        }
    }

    pub fn fps_f64(&self) -> f64 {
        f64::from(self.frame_rate_num) / f64::from(self.frame_rate_den.max(1))
    }

    pub fn total_duration_seconds(&self) -> f64 {
        let ticks: u64 = self.segments.iter().map(|s| s.duration_ticks).sum();
        (ticks as f64) / f64::from(self.timescale.max(1))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CmafAbrManifestBundle {
    pub master_m3u8: String,
    pub variant_playlists: BTreeMap<String, String>,
    pub manifest_mpd: String,
}

fn validate_abr_variants(variants: &[CmafAbrVariant]) -> Result<(), CmafError> {
    if variants.is_empty() {
        return Err(CmafError::InvalidConfig(
            "ABR manifest requires at least 1 variant".to_string(),
        ));
    }
    let mut seen_ids = BTreeSet::new();
    let mut seen_playlists = BTreeSet::new();
    for v in variants {
        if v.id.trim().is_empty() || !seen_ids.insert(v.id.as_str()) {
            return Err(CmafError::InvalidConfig(format!(
                "duplicate or empty ABR variant id `{}`",
                v.id
            )));
        }
        if v.variant_playlist_uri.trim().is_empty()
            || !seen_playlists.insert(v.variant_playlist_uri.as_str())
        {
            return Err(CmafError::InvalidConfig(format!(
                "duplicate or empty variant_playlist_uri `{}`",
                v.variant_playlist_uri
            )));
        }
        if v.width == 0
            || v.height == 0
            || v.frame_rate_num == 0
            || v.frame_rate_den == 0
            || v.timescale == 0
            || v.bandwidth_bps == 0
        {
            return Err(CmafError::InvalidConfig(format!(
                "variant `{}` has zero dimension, framerate, timescale, or bandwidth",
                v.id
            )));
        }
        if v.codecs.trim().is_empty() || v.init_uri.trim().is_empty() || v.segments.is_empty() {
            return Err(CmafError::InvalidConfig(format!(
                "variant `{}` missing codecs, init_uri, or segments",
                v.id
            )));
        }
        for seg in &v.segments {
            if seg.duration_ticks == 0 || seg.uri.trim().is_empty() {
                return Err(CmafError::InvalidConfig(format!(
                    "variant `{}` segment {} has zero duration or empty URI",
                    v.id, seg.sequence_number
                )));
            }
        }
    }
    Ok(())
}

/// Build an RFC 8216 HLS v7 multivariant playlist (`master.m3u8`) referencing each variant's
/// `variant_*.m3u8`, resolution, bandwidth, frame rate, `CODECS`, and `VIDEO-RANGE=PQ|HLG|SDR`.
pub fn build_hls_v7_master_playlist(variants: &[CmafAbrVariant]) -> Result<String, CmafError> {
    validate_abr_variants(variants)?;
    let mut out = String::from("#EXTM3U\n#EXT-X-VERSION:7\n#EXT-X-INDEPENDENT-SEGMENTS\n");
    for v in variants {
        let avg_bw = v.average_bandwidth_bps.min(v.bandwidth_bps).max(1);
        let _ = writeln!(
            &mut out,
            "#EXT-X-STREAM-INF:BANDWIDTH={},AVERAGE-BANDWIDTH={},RESOLUTION={}x{},FRAME-RATE={:.3},CODECS=\"{}\",VIDEO-RANGE={}",
            v.bandwidth_bps,
            avg_bw,
            v.width,
            v.height,
            v.fps_f64(),
            v.codecs,
            v.transfer.hls_video_range()
        );
        let _ = writeln!(&mut out, "{}", v.variant_playlist_uri);
    }
    Ok(out)
}

/// Build an RFC 8216 HLS v7 media playlist (`variant_*.m3u8`) referencing `EXT-X-MAP` (`init.mp4`)
/// and exact `seg_*.m4s` segment URIs.
pub fn build_hls_v7_variant_playlist(variant: &CmafAbrVariant) -> Result<String, CmafError> {
    validate_abr_variants(std::slice::from_ref(variant))?;
    let max_secs = variant
        .segments
        .iter()
        .map(|s| (s.duration_ticks as f64) / f64::from(variant.timescale))
        .fold(0.0f64, f64::max);
    let target_dur = max_secs.ceil().max(1.0) as u64;
    let first_seq = variant.segments.first().map(|s| s.sequence_number).unwrap_or(1);

    let mut out = String::new();
    let _ = writeln!(&mut out, "#EXTM3U");
    let _ = writeln!(&mut out, "#EXT-X-VERSION:7");
    let _ = writeln!(&mut out, "#EXT-X-TARGETDURATION:{target_dur}");
    let _ = writeln!(&mut out, "#EXT-X-MEDIA-SEQUENCE:{first_seq}");
    let _ = writeln!(&mut out, "#EXT-X-PLAYLIST-TYPE:VOD");
    let _ = writeln!(&mut out, "#EXT-X-INDEPENDENT-SEGMENTS");
    let _ = writeln!(&mut out, "#EXT-X-MAP:URI=\"{}\"", variant.init_uri);

    for seg in &variant.segments {
        let dur_sec = (seg.duration_ticks as f64) / f64::from(variant.timescale);
        let _ = writeln!(&mut out, "#EXTINF:{dur_sec:.6},");
        let _ = writeln!(&mut out, "{}", seg.uri);
    }
    let _ = writeln!(&mut out, "#EXT-X-ENDLIST");
    Ok(out)
}

fn xml_escape_attr(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn format_iso8601_duration(total_seconds: f64) -> String {
    let clamped = total_seconds.max(0.0);
    let hours = (clamped / 3600.0).floor() as u64;
    let rem_h = clamped - (hours as f64) * 3600.0;
    let mins = (rem_h / 60.0).floor() as u64;
    let secs = rem_h - (mins as f64) * 60.0;
    if hours > 0 {
        format!("PT{hours}H{mins}M{secs:.3}S")
    } else if mins > 0 {
        format!("PT{mins}M{secs:.3}S")
    } else {
        format!("PT{secs:.3}S")
    }
}

/// Build an ISO/IEC 23009-1 + CMAF (ISO/IEC 23000-19) MPEG-DASH MPD (`manifest.mpd`) grouping
/// HDR10 PQ, HLG, and SDR BT.709 variants into distinct `AdaptationSet` elements with CICP color
/// descriptors and `SegmentTemplate` + `SegmentTimeline`.
pub fn build_dash_cmaf_mpd(variants: &[CmafAbrVariant]) -> Result<String, CmafError> {
    validate_abr_variants(variants)?;
    let max_duration_sec = variants
        .iter()
        .map(CmafAbrVariant::total_duration_seconds)
        .fold(0.0f64, f64::max);

    let mut groups: BTreeMap<u8, Vec<&CmafAbrVariant>> = BTreeMap::new();
    for v in variants {
        let key = match v.transfer {
            ColorGradingTransfer::Hdr10Pq => 0,
            ColorGradingTransfer::HlgBt2100 => 1,
            ColorGradingTransfer::SdrBt709 => 2,
        };
        groups.entry(key).or_default().push(v);
    }

    let mut out = String::new();
    let _ = writeln!(&mut out, "<?xml version=\"1.0\" encoding=\"UTF-8\"?>");
    let _ = writeln!(
        &mut out,
        "<MPD xmlns=\"urn:mpeg:dash:schema:mpd:2011\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:schemaLocation=\"urn:mpeg:dash:schema:mpd:2011 DASH-MPD.xsd\" profiles=\"urn:mpeg:dash:profile:isoff-live:2011,urn:mpeg:dash:profile:cmaf:2019\" type=\"static\" mediaPresentationDuration=\"{}\" minBufferTime=\"PT2.000S\">",
        format_iso8601_duration(max_duration_sec)
    );
    let _ = writeln!(&mut out, "  <Period id=\"0\" start=\"PT0S\">");

    for (adapt_id, (_, group_variants)) in groups.iter().enumerate() {
        let transfer = group_variants[0].transfer;
        let nclx = transfer.nclx();
        let max_w = group_variants.iter().map(|v| v.width).max().unwrap_or(1);
        let max_h = group_variants.iter().map(|v| v.height).max().unwrap_or(1);
        let top_fps = group_variants
            .iter()
            .max_by(|a, b| a.fps_f64().total_cmp(&b.fps_f64()))
            .unwrap();
        let max_fps_attr = if top_fps.frame_rate_den == 1 {
            top_fps.frame_rate_num.to_string()
        } else {
            format!("{}/{}", top_fps.frame_rate_num, top_fps.frame_rate_den)
        };
        let _ = writeln!(
            &mut out,
            "    <AdaptationSet id=\"{adapt_id}\" contentType=\"video\" mimeType=\"video/mp4\" segmentAlignment=\"true\" startWithSAP=\"1\" maxWidth=\"{max_w}\" maxHeight=\"{max_h}\" maxFrameRate=\"{max_fps_attr}\">"
        );
        let prop_tag = if transfer.is_hdr() {
            "EssentialProperty"
        } else {
            "SupplementalProperty"
        };
        let _ = writeln!(
            &mut out,
            "      <{prop_tag} schemeIdUri=\"urn:mpeg:mpegB:cicp:ColourPrimaries\" value=\"{}\"/>",
            nclx.colour_primaries
        );
        let _ = writeln!(
            &mut out,
            "      <{prop_tag} schemeIdUri=\"urn:mpeg:mpegB:cicp:TransferCharacteristics\" value=\"{}\"/>",
            nclx.transfer_characteristics
        );
        let _ = writeln!(
            &mut out,
            "      <{prop_tag} schemeIdUri=\"urn:mpeg:mpegB:cicp:MatrixCoefficients\" value=\"{}\"/>",
            nclx.matrix_coefficients
        );

        for v in group_variants {
            let fps_attr = if v.frame_rate_den == 1 {
                v.frame_rate_num.to_string()
            } else {
                format!("{}/{}", v.frame_rate_num, v.frame_rate_den)
            };
            let start_num = v.segments.first().map(|s| s.sequence_number).unwrap_or(1);
            let _ = writeln!(
                &mut out,
                "      <Representation id=\"{}\" bandwidth=\"{}\" codecs=\"{}\" width=\"{}\" height=\"{}\" frameRate=\"{}\" sar=\"1:1\" scanType=\"progressive\">",
                xml_escape_attr(&v.id),
                v.bandwidth_bps,
                xml_escape_attr(&v.codecs),
                v.width,
                v.height,
                fps_attr
            );
            let _ = writeln!(
                &mut out,
                "        <SegmentTemplate timescale=\"{}\" initialization=\"{}\" media=\"{}\" startNumber=\"{start_num}\">",
                v.timescale,
                xml_escape_attr(&v.init_uri),
                xml_escape_attr(&v.media_template)
            );
            let _ = writeln!(&mut out, "          <SegmentTimeline>");
            let mut t_acc = 0u64;
            let mut idx = 0usize;
            while idx < v.segments.len() {
                let d = v.segments[idx].duration_ticks;
                let mut repeat = 0usize;
                while idx + 1 + repeat < v.segments.len()
                    && v.segments[idx + 1 + repeat].duration_ticks == d
                {
                    repeat += 1;
                }
                if repeat > 0 {
                    let _ = writeln!(
                        &mut out,
                        "            <S t=\"{t_acc}\" d=\"{d}\" r=\"{repeat}\"/>"
                    );
                } else {
                    let _ = writeln!(&mut out, "            <S t=\"{t_acc}\" d=\"{d}\"/>");
                }
                t_acc = t_acc.saturating_add(d.saturating_mul((repeat + 1) as u64));
                idx += 1 + repeat;
            }
            let _ = writeln!(&mut out, "          </SegmentTimeline>");
            let _ = writeln!(&mut out, "        </SegmentTemplate>");
            let _ = writeln!(&mut out, "      </Representation>");
        }
        let _ = writeln!(&mut out, "    </AdaptationSet>");
    }

    let _ = writeln!(&mut out, "  </Period>");
    let _ = writeln!(&mut out, "</MPD>");
    Ok(out)
}

/// Generate the full HLS v7 (`master.m3u8` + all `variant_*.m3u8`) and MPEG-DASH (`manifest.mpd`)
/// manifest set for an ABR CMAF ladder.
pub fn build_hls_and_dash_abr_manifests(
    variants: &[CmafAbrVariant],
) -> Result<CmafAbrManifestBundle, CmafError> {
    let master_m3u8 = build_hls_v7_master_playlist(variants)?;
    let mut variant_playlists = BTreeMap::new();
    for v in variants {
        let playlist = build_hls_v7_variant_playlist(v)?;
        variant_playlists.insert(v.variant_playlist_uri.clone(), playlist);
    }
    let manifest_mpd = build_dash_cmaf_mpd(variants)?;
    Ok(CmafAbrManifestBundle {
        master_m3u8,
        variant_playlists,
        manifest_mpd,
    })
}
