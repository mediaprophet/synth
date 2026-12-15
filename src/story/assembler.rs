//! Multi-Scene Story Master Assembler (`synth story assemble` / `synth_story_assemble`).
//!
//! Ingests real OpenEXR 2.0 rendered/guide frames, validates `NaN`/Inf cleanliness,
//! harmonizes cross-shot Oklab continuity (`DeltaE00 < 1.2`), enforces `gate_story_v3`
//! ITU-R BT.1702 Harding flash (`< 3.0 Hz`) + ITU-R BS.1770 loudness (`-23 LUFS`),
//! embeds STU-28 Haar DWT Anchor92 watermarks, loads & composes real `.10d` scene stages
//! into `QBDL` `.hmc` containers, emits all 6 delivery embodiments, and signs C2PA 2.1
//! Permissive Commons receipts with CNSA 2.0 QECP-87.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use etalon_render::studio_story::gate_story_v3::{
    embed_haar_dwt_anchor92_watermark, extract_haar_dwt_anchor92_watermark, verify_gate_story_v3,
    BroadcastQcConfig,
};
use etalon_render::studio_story::studio_previs::{
    decode_openexr2_scanline_image, encode_openexr2_aov6_guides, DecodedOpenExrImage,
    PrevisPixelGuide64,
};
use etalon_render::studio_story::studio_vfx_grade::{
    ciede2000_delta_e_linear_rgb, compute_oklab_shot_stats, compute_vertical_9x16_salience_crop,
    harmonize_shot_continuity_oklab, linear_srgb_to_oklab, oklab_to_linear_srgb, OklabShotStats,
};
use qualia_core_db::bundle::semantic_model::{
    hmc_entry_key_iri, open_semantic_model, SemanticModelBuilder, SEMANTIC_MODEL_KEY,
};
use qualia_core_db::bundle::{BundleReader, BundleWriter, BUNDLE_MAGIC};
use qualia_core_db::container_10d::integrity::check_whole_file_crc32c;
use qualia_core_db::container_10d::{
    encode_archetype_ref_record, encode_container, encode_instance_batch,
    encode_instance_overrides, encode_manifold_identity_v2, encode_symbolic_rdf_cbor_ld,
    instance_batch_encoded_len, instance_override_encoded_len, manifold_identity_v2_encoded_len,
    parse_section_table, seal_whole_file_crc32c, AlignmentTier, ArchetypeDigestAlg,
    ArchetypeRefRecord, ArchetypeTargetKind, Container10dHeader, InstanceBatchRecord,
    MultilingualLexicalTerm, ProvenanceSidecar, SectionInput, SectionTableError, SectionType,
    SymbolicRdfCborLdPayload, TypedFieldRecord, TypedPayloadResolver, ARCHETYPE_REF_RECORD_SIZE,
    FIELD_KIND_ARCHETYPE_REF, FIELD_KIND_INSTANCE_BATCH, FIELD_KIND_INSTANCE_OVERRIDES,
    FIELD_KIND_SYMBOLIC_RDF_CBOR_LD, MANIFOLD_IDENTITY_V2_MAX_FIELDS, OVERRIDE_FLAG_COORDS_10D,
};
use qualia_core_db::crypto::network::qecp::{
    encode_signed_bundle87, sign_qecp87_deterministic, verify_signed_bundle87, QecpProof87,
    QecpSecretKey87, QECP_BUNDLE87_WIRE_LEN,
};
use qualia_core_db::q_hash;
use qualia_core_db::render::assets::Mesh;
use qualia_core_db::render::compile_10d::{
    compile_mesh_to_10d_with_provenance, upgrade_legacy_10d_to_holographic_v2,
};
use qualia_core_db::render::portal_load_10d::{admit_leaf_assembly, decode_load_10d_with_emf};
use qualia_core_db::render::skeletal::Motor;
use qualia_core_db::story_bible::{
    compile_concept_dag_to_q42_volume, compile_story_bible_to_q42_volume, ConceptDagCompilerNode,
    EpistemicTrack, StoryBibleVolumeSpec, StoryLicenseRegime, FLICKS_PER_SECOND,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use super::audio_pipeline::{
    master_to_ebu_r128_and_qac_v1, mix_multitrack_jl_cuts_with_ducking, read_wav_48khz_f32,
    AudioBufferF32, AudioStemKind, AudioStemTrack, JlCutSpec, MasteredAudioOutputs,
    MasteringConfig, SidechainDuckConfig, CANONICAL_SAMPLE_RATE_HZ,
};
use super::bible_and_script::ParsedSceneAst;
use super::breakdown_cube::BreakdownScheduleCube;
use super::epub_and_pdfx4::{
    build_c2pa_21_jumbf_store, build_epub3_with_smil_media_overlays, build_multipage_pdfx4_bytes,
    verify_c2pa_21_jumbf_store, C2pa21AssertionInput, PdfX4PanelArtwork, C2PA_JUMBF_UUID,
};
use super::previs_and_burst::PrevisShotGuideDescriptor;
use super::previs_gpu::scan_and_bootstrap_missing_10d;
use super::project::load_project_config;
use super::qac_emf_hmc::encode_story_style_emf_v4;
use super::video_cmaf_muxer::{
    build_cmaf_init_segment, build_cmaf_media_segment, build_hls_and_dash_abr_manifests,
    extract_av1_sequence_header_obu, split_av1_temporal_units, validate_cmaf_init_and_media_segment,
    CmafAbrSegmentRef, CmafAbrVariant, CmafTrackConfig, ColorGradingTransfer,
    ContentLightLevelInfo, MasteringDisplayColorVolume,
};
use super::wgsl_overlay_compositor::{
    linear_bt709_to_bt2020, linear_srgb_to_srgb_f32, linear_to_pq_st2084,
};

pub const ALL_DELIVERY_EMBODIMENTS: [&str; 6] = [
    "linear_master_av1_hevc_hdr16f",
    "abr_hls_dash_cmaf_ladder",
    "vertical_9_16_salience_reframe",
    "interactive_webgl2_14tu_hmc_companion",
    "epub3_media_overlays_accessible",
    "pdf_x4_cmyk_graphic_novel",
];

const C2PA_QECP_CTX: &[u8] = b"qualia:synth:story:c2pa-permissive-commons:v2.1";
const ASSEMBLY_CONTEXT_IRI: &str = "https://qualiadb.org/contexts/10d-assembly-v1";
const SPATIAL_ASSET_CLASS_IRI: &str = "https://qualiadb.org/ontology/hmc#SpatialAsset";
const MAX_HMC_ASSEMBLY_LEAVES: usize = 120;

fn sanitize_iri_slug(raw: &str) -> String {
    let s: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = s.trim_matches('_');
    if trimmed.is_empty() {
        "story".to_string()
    } else {
        trimmed.to_string()
    }
}

fn pixels_to_exr_bytes(
    width: u32,
    height: u32,
    frame: &[[f32; 4]],
    depth_z: Option<&[f32]>,
) -> Result<Vec<u8>, String> {
    let guides: Vec<PrevisPixelGuide64> = frame
        .iter()
        .enumerate()
        .map(|(idx, px)| {
            let z = depth_z
                .and_then(|dz| dz.get(idx).copied())
                .filter(|v| v.is_finite() && *v >= 0.0)
                .unwrap_or(4.0);
            PrevisPixelGuide64::from_raw_aov(
                *px,
                z,
                [0.0, 0.0, 1.0],
                [0.0, 0.0],
                1,
                1.0,
                1,
                1,
                false,
            )
        })
        .collect();
    encode_openexr2_aov6_guides(width, height, &guides)
}

fn ensure_companion_q42_volumes(
    root: &Path,
    project_iri: &str,
) -> Result<(Vec<u8>, Vec<u8>), String> {
    let dag_path = root.join("sources/concept_dag.q42");
    let dag_bytes = if dag_path.is_file() {
        fs::read(&dag_path).map_err(|e| e.to_string())?
    } else {
        let fallback_nodes = vec![ConceptDagCompilerNode {
            concept_iri: format!("{project_iri}:concept:root"),
            parent_iris: Vec::new(),
            citation_iri: Some("https://qualiadb.org/ontology/synth-story-bible".to_string()),
            qudt_unit_iri: None,
            branch_graph_iri: None,
            license: StoryLicenseRegime::QualiaAuthorMoralRightsCcByNcNd4,
            track: EpistemicTrack::Empirical,
            mandatory_core_causal: true,
            sanctuary_tainted: false,
        }];
        let (bytes, _) = compile_concept_dag_to_q42_volume(project_iri, &fallback_nodes, false)
            .map_err(|e| e.to_string())?;
        bytes
    };

    let bible_path = root.join("bible/story_bible.q42");
    let bible_bytes = if bible_path.is_file() {
        fs::read(&bible_path).map_err(|e| e.to_string())?
    } else {
        let spec = StoryBibleVolumeSpec {
            project_iri: project_iri.to_string(),
            sanctuary_restricted: false,
            concepts: Vec::new(),
            characters: Vec::new(),
            styles: Vec::new(),
            locations: Vec::new(),
            shots: Vec::new(),
        };
        let (bytes, _) = compile_story_bible_to_q42_volume(&spec).map_err(|e| e.to_string())?;
        bytes
    };

    Ok((dag_bytes, bible_bytes))
}

fn collect_sorted_exr_in_dir(dir: &Path) -> Result<Vec<PathBuf>, String> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut paths: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| format!("read `{}` failed: {e}", dir.display()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|s| s.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("exr"))
        })
        .collect();
    paths.sort();
    Ok(paths)
}

fn collect_sorted_files_recursive_by_ext(
    dir: &Path,
    ext_lower: &str,
    out: &mut Vec<PathBuf>,
) -> Result<(), String> {
    if !dir.is_dir() {
        return Ok(());
    }
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| format!("read `{}` failed: {e}", dir.display()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            collect_sorted_files_recursive_by_ext(&p, ext_lower, out)?;
        } else if p.is_file()
            && p.extension()
                .and_then(|s| s.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case(ext_lower))
        {
            out.push(p);
        }
    }
    Ok(())
}

struct LoadedExrSequence {
    shot_groups: Vec<Vec<DecodedOpenExrImage>>,
    width: usize,
    height: usize,
    source_mode: &'static str,
    total_frames: usize,
}

fn resolve_previs_guide_exr_path(root: &Path, shot: &PrevisShotGuideDescriptor) -> Option<PathBuf> {
    let canonical = root
        .join("previs/guides")
        .join(format!("{}_aov6.exr", shot.shot_id));
    if canonical.is_file() {
        return Some(canonical);
    }
    let raw = Path::new(&shot.guide_openexr_path);
    if raw.is_file()
        && raw
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|n| n.to_ascii_lowercase().ends_with("_aov6.exr"))
    {
        return Some(raw.to_path_buf());
    }
    let rel = root.join(&shot.guide_openexr_path);
    if rel.is_file()
        && rel
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|n| n.to_ascii_lowercase().ends_with("_aov6.exr"))
    {
        return Some(rel);
    }
    None
}

fn load_real_exr_shots(
    root: &Path,
    shots: &[PrevisShotGuideDescriptor],
) -> Result<LoadedExrSequence, String> {
    let renders_dir = root.join("renders");
    let mut all_renders_exr = Vec::new();
    collect_sorted_files_recursive_by_ext(&renders_dir, "exr", &mut all_renders_exr)?;
    let has_renders_exr = !all_renders_exr.is_empty();

    let mut shot_paths: Vec<Vec<PathBuf>> = Vec::new();
    let source_mode: &'static str;

    if has_renders_exr {
        source_mode = "renders";
        if shots.is_empty() {
            let mut by_dir: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
            for p in all_renders_exr {
                let parent = p
                    .parent()
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| renders_dir.clone());
                by_dir.entry(parent).or_default().push(p);
            }
            for (_, mut files) in by_dir {
                files.sort();
                shot_paths.push(files);
            }
        } else {
            for s in shots {
                let files = collect_sorted_exr_in_dir(&renders_dir.join(&s.shot_id))?;
                if files.is_empty() {
                    return Err(format!(
                        "fail-closed: missing rendered OpenEXR frames in `renders/{}`",
                        s.shot_id
                    ));
                }
                shot_paths.push(files);
            }
        }
    } else {
        source_mode = "previs_guides_aov6";
        let guides_dir = root.join("previs/guides");
        if shots.is_empty() {
            let mut guides: Vec<PathBuf> = collect_sorted_exr_in_dir(&guides_dir)?
                .into_iter()
                .filter(|p| {
                    p.file_name()
                        .and_then(|s| s.to_str())
                        .is_some_and(|n| n.to_ascii_lowercase().ends_with("_aov6.exr"))
                })
                .collect();
            guides.sort();
            for g in guides {
                shot_paths.push(vec![g]);
            }
        } else {
            for s in shots {
                let gp = resolve_previs_guide_exr_path(root, s).ok_or_else(|| {
                    format!(
                        "fail-closed: no OpenEXR frames in `renders/{}` and missing fallback guide `previs/guides/{}_aov6.exr`",
                        s.shot_id, s.shot_id
                    )
                })?;
                shot_paths.push(vec![gp]);
            }
        }
    }

    if shot_paths.is_empty() || shot_paths.iter().all(Vec::is_empty) {
        return Err(
            "fail-closed: zero real OpenEXR 2.0 frames found in `renders/<shot_id>/*.exr` or `previs/guides/*_aov6.exr`"
                .to_string(),
        );
    }

    let mut shot_groups = Vec::with_capacity(shot_paths.len());
    let mut expected_dims: Option<(u32, u32)> = None;
    let mut total_frames = 0usize;

    for group in shot_paths {
        let mut decoded_group = Vec::with_capacity(group.len());
        for path in group {
            let bytes = fs::read(&path)
                .map_err(|e| format!("fail-closed: read OpenEXR `{}` failed: {e}", path.display()))?;
            let decoded = decode_openexr2_scanline_image(&bytes).map_err(|e| {
                format!(
                    "fail-closed: corrupt OpenEXR `{}`: {e}",
                    path.display()
                )
            })?;
            let rgba_non_finite = decoded
                .rgba
                .iter()
                .filter(|px| !px.iter().all(|c| c.is_finite()))
                .count();
            let depth_non_finite = decoded
                .depth_z
                .as_ref()
                .map_or(0, |dz| dz.iter().filter(|z| !z.is_finite()).count());
            if decoded.non_finite_count > 0 || rgba_non_finite > 0 || depth_non_finite > 0 {
                return Err(format!(
                    "fail-closed: OpenEXR `{}` contains non-finite (NaN/Inf) samples (channel_count={}, rgba_px={}, depth_z={})",
                    path.display(),
                    decoded.non_finite_count,
                    rgba_non_finite,
                    depth_non_finite
                ));
            }
            if decoded.width < 16 || decoded.height < 16 {
                return Err(format!(
                    "fail-closed: OpenEXR `{}` dimensions {}x{} below minimum 16x16 Anchor92 master floor",
                    path.display(),
                    decoded.width,
                    decoded.height
                ));
            }
            if let Some((ew, eh)) = expected_dims {
                if (decoded.width, decoded.height) != (ew, eh) {
                    return Err(format!(
                        "fail-closed: OpenEXR `{}` dimensions {}x{} mismatch sequence dimensions {ew}x{eh}",
                        path.display(),
                        decoded.width,
                        decoded.height
                    ));
                }
            } else {
                expected_dims = Some((decoded.width, decoded.height));
            }
            total_frames += 1;
            decoded_group.push(decoded);
        }
        shot_groups.push(decoded_group);
    }

    let (w, h) = expected_dims.ok_or_else(|| "no decoded OpenEXR dimensions".to_string())?;
    Ok(LoadedExrSequence {
        shot_groups,
        width: w as usize,
        height: h as usize,
        source_mode,
        total_frames,
    })
}

fn mean_rgb_frames(frames: &[Vec<[f32; 4]>]) -> [f32; 3] {
    let total_px: usize = frames.iter().map(Vec::len).sum();
    if total_px == 0 {
        return [0.0, 0.0, 0.0];
    }
    let mut sum = [0.0f64; 3];
    for f in frames {
        for p in f {
            sum[0] += f64::from(p[0]);
            sum[1] += f64::from(p[1]);
            sum[2] += f64::from(p[2]);
        }
    }
    let inv = 1.0 / (total_px as f64);
    [
        (sum[0] * inv) as f32,
        (sum[1] * inv) as f32,
        (sum[2] * inv) as f32,
    ]
}

fn compute_oklab_shot_stats_over_images(images: &[DecodedOpenExrImage]) -> OklabShotStats {
    if images.len() == 1 {
        return compute_oklab_shot_stats(&images[0].rgba);
    }
    let total_px: usize = images.iter().map(|img| img.rgba.len()).sum();
    if total_px == 0 {
        return compute_oklab_shot_stats(&[]);
    }
    let mut labs = Vec::with_capacity(total_px);
    let mut sum = [0.0f64; 3];
    for img in images {
        for px in &img.rgba {
            let lab = linear_srgb_to_oklab([px[0], px[1], px[2]]);
            sum[0] += f64::from(lab[0]);
            sum[1] += f64::from(lab[1]);
            sum[2] += f64::from(lab[2]);
            labs.push(lab);
        }
    }
    let inv = 1.0 / (total_px as f64);
    let mean = [
        (sum[0] * inv) as f32,
        (sum[1] * inv) as f32,
        (sum[2] * inv) as f32,
    ];
    let mut var = [0.0f64; 3];
    for lab in &labs {
        for c in 0..3 {
            let d = f64::from(lab[c] - mean[c]);
            var[c] += d * d;
        }
    }
    OklabShotStats {
        mean_lab: mean,
        std_lab: [
            ((var[0] * inv) as f32).sqrt().max(1.0e-4),
            ((var[1] * inv) as f32).sqrt().max(1.0e-4),
            ((var[2] * inv) as f32).sqrt().max(1.0e-4),
        ],
    }
}

fn harmonize_frame_with_shot_stats(
    frame: &[[f32; 4]],
    src_stats: &OklabShotStats,
    reference_stats: &OklabShotStats,
    strength: f32,
) -> Vec<[f32; 4]> {
    let blend = strength.clamp(0.0, 1.0);
    let mut out = Vec::with_capacity(frame.len());
    for px in frame {
        let lab = linear_srgb_to_oklab([px[0], px[1], px[2]]);
        let mut matched = [0.0f32; 3];
        for c in 0..3 {
            let norm = (lab[c] - src_stats.mean_lab[c]) / src_stats.std_lab[c].max(1.0e-4);
            let target = norm * reference_stats.std_lab[c] + reference_stats.mean_lab[c];
            matched[c] = lab[c] + (target - lab[c]) * blend;
        }
        let rgb = oklab_to_linear_srgb(matched);
        out.push([rgb[0], rgb[1], rgb[2], px[3]]);
    }
    out
}

fn reframe_vertical_9x16(
    master_w: usize,
    master_h: usize,
    frame: &[[f32; 4]],
    depth_z: Option<&[f32]>,
    fps: u32,
) -> (u32, u32, Vec<[f32; 4]>, Option<Vec<f32>>) {
    let mut weighted_x = 0.0f64;
    let mut weight_sum = 0.0f64;
    for y in 0..master_h {
        for x in 0..master_w {
            let px = frame[y * master_w + x];
            let luma = (0.2126 * px[0].max(0.0)
                + 0.7152 * px[1].max(0.0)
                + 0.0722 * px[2].max(0.0)) as f64;
            let u = ((x as f64) + 0.5) / (master_w as f64);
            weighted_x += luma * u;
            weight_sum += luma;
        }
    }
    let salience_x = if weight_sum > 1.0e-6 {
        (weighted_x / weight_sum) as f32
    } else {
        0.5
    };
    let (_, _, bounds) = compute_vertical_9x16_salience_crop(
        0.5,
        0.0,
        salience_x,
        1.0 / (fps.max(1) as f32),
        8.0,
        (master_w as f32) / (master_h.max(1) as f32),
    );

    let vh = (master_h as u32).max(16);
    let vw = (((vh as f32) * (9.0 / 16.0)).round() as u32).max(16);
    let vw_u = vw as usize;
    let vh_u = vh as usize;
    let u0 = bounds[0].clamp(0.0, 1.0);
    let u_span = (bounds[1] - bounds[0]).max(1.0e-3);

    let mut out_rgba = Vec::with_capacity(vw_u * vh_u);
    let mut out_depth = depth_z.map(|_| Vec::with_capacity(vw_u * vh_u));

    for dy in 0..vh_u {
        let src_v = ((dy as f32) + 0.5) / (vh_u as f32);
        let fy = (src_v * (master_h as f32) - 0.5).clamp(0.0, (master_h - 1) as f32);
        let y0 = fy.floor() as usize;
        let y1 = (y0 + 1).min(master_h - 1);
        let ty = fy - (y0 as f32);
        for dx in 0..vw_u {
            let src_u = (u0 + (((dx as f32) + 0.5) / (vw_u as f32)) * u_span).clamp(0.0, 1.0);
            let fx = (src_u * (master_w as f32) - 0.5).clamp(0.0, (master_w - 1) as f32);
            let x0 = fx.floor() as usize;
            let x1 = (x0 + 1).min(master_w - 1);
            let tx = fx - (x0 as f32);

            let p00 = frame[y0 * master_w + x0];
            let p10 = frame[y0 * master_w + x1];
            let p01 = frame[y1 * master_w + x0];
            let p11 = frame[y1 * master_w + x1];
            let mut px = [0.0f32; 4];
            for c in 0..4 {
                let top = p00[c] + (p10[c] - p00[c]) * tx;
                let bot = p01[c] + (p11[c] - p01[c]) * tx;
                px[c] = top + (bot - top) * ty;
            }
            out_rgba.push(px);

            if let (Some(dz_in), Some(dz_out)) = (depth_z, out_depth.as_mut()) {
                let d00 = dz_in[y0 * master_w + x0];
                let d10 = dz_in[y0 * master_w + x1];
                let d01 = dz_in[y1 * master_w + x0];
                let d11 = dz_in[y1 * master_w + x1];
                let top = d00 + (d10 - d00) * tx;
                let bot = d01 + (d11 - d01) * tx;
                dz_out.push(top + (bot - top) * ty);
            }
        }
    }

    (vw, vh, out_rgba, out_depth)
}

struct LoadedStage10d {
    bundle_key: String,
    bytes: Vec<u8>,
    sha256: [u8; 32],
    entity_id: [u8; 16],
    bounds_min: [f32; 3],
    bounds_max: [f32; 3],
    is_location_stage: bool,
    is_assembly: bool,
}

fn sanitize_bundle_key(root: &Path, path: &Path) -> String {
    let rel = path.strip_prefix(root).unwrap_or(path);
    let norm = rel.to_string_lossy().replace('\\', "/");
    let trimmed = norm.trim_start_matches('/');
    if trimmed.is_empty()
        || trimmed == "geometry/story_stage.10d"
        || trimmed.contains(':')
        || trimmed.split('/').any(|seg| seg.is_empty() || seg == "." || seg == "..")
    {
        let fname = path
            .file_name()
            .and_then(|s| s.to_str())
            .map(|s| sanitize_iri_slug(s.trim_end_matches(".10d")))
            .unwrap_or_else(|| "stage".to_string());
        format!("assets/stages/{fname}.10d")
    } else {
        trimmed.to_string()
    }
}

fn collect_real_10d_paths(root: &Path) -> Result<Vec<PathBuf>, String> {
    let mut raw_paths = Vec::new();
    collect_sorted_files_recursive_by_ext(&root.join("assets/locations"), "10d", &mut raw_paths)?;
    collect_sorted_files_recursive_by_ext(&root.join("previs"), "10d", &mut raw_paths)?;
    collect_sorted_files_recursive_by_ext(&root.join("assets"), "10d", &mut raw_paths)?;

    let mut seen = BTreeSet::new();
    let mut unique = Vec::new();
    for p in raw_paths {
        let key = sanitize_bundle_key(root, &p);
        if seen.insert(key) {
            unique.push(p);
        }
    }
    Ok(unique)
}

fn load_and_validate_10d_stages(
    root: &Path,
    project_did: &str,
    project_iri: &str,
    scenes: &[ParsedSceneAst],
) -> Result<Vec<LoadedStage10d>, String> {
    let mut paths = collect_real_10d_paths(root)?;
    if paths.is_empty() {
        if scenes.is_empty() {
            return Err(
                "fail-closed: zero real `.10d` scene stages found in `assets/` or `previs/` and no breakdown scenes available (refusing 5-vertex pyramid placeholder)"
                    .to_string(),
            );
        }
        let cube = BreakdownScheduleCube::from_scenes(project_did, scenes);
        scan_and_bootstrap_missing_10d(&cube, root)?;
        paths = collect_real_10d_paths(root)?;
        if paths.is_empty() {
            return Err(
                "fail-closed: zero real `.10d` scene stages produced from scene breakdown"
                    .to_string(),
            );
        }
    }

    let mut loaded_stages = Vec::with_capacity(paths.len());
    for (idx, path) in paths.into_iter().enumerate() {
        let raw_bytes = fs::read(&path)
            .map_err(|e| format!("fail-closed: read `.10d` `{}` failed: {e}", path.display()))?;
        check_whole_file_crc32c(&raw_bytes)
            .map_err(|e| format!("fail-closed: `.10d` `{}` CRC-32C failed: {e}", path.display()))?;
        Container10dHeader::parse(&raw_bytes)
            .map_err(|e| format!("fail-closed: `.10d` `{}` header failed: {e}", path.display()))?;
        let gpu_bufs = decode_load_10d_with_emf(&raw_bytes, false, None).map_err(|e| {
            format!(
                "fail-closed: `.10d` `{}` decode failed: {e}",
                path.display()
            )
        })?;
        if gpu_bufs.governance_refused {
            return Err(format!(
                "fail-closed: `.10d` `{}` refused by governance attestation check",
                path.display()
            ));
        }

        let bundle_key = sanitize_bundle_key(root, &path);
        let mut scratch = [TypedFieldRecord::default(); MANIFOLD_IDENTITY_V2_MAX_FIELDS];
        let mut fields = [TypedFieldRecord::default(); MANIFOLD_IDENTITY_V2_MAX_FIELDS];
        let needs_v2_upgrade = match TypedPayloadResolver::new(&raw_bytes, &[], &mut scratch, &mut fields) {
            Ok(view) => view.identity().is_none() || gpu_bufs.holo_segment_count == 0,
            Err(_) => true,
        };

        let bytes = if needs_v2_upgrade {
            let leaf_iri = format!(
                "{project_iri}:leaf:{idx}:{}",
                sanitize_iri_slug(&bundle_key)
            );
            upgrade_legacy_10d_to_holographic_v2(&raw_bytes, &leaf_iri, 0x55, [0.0; 10])
                .map_err(|e| format!("upgrade `{}` to Holographic 10D v2 failed: {e}", path.display()))?
        } else {
            raw_bytes
        };

        let mut v_scratch = [TypedFieldRecord::default(); MANIFOLD_IDENTITY_V2_MAX_FIELDS];
        let mut v_fields = [TypedFieldRecord::default(); MANIFOLD_IDENTITY_V2_MAX_FIELDS];
        let view = TypedPayloadResolver::new(&bytes, &[], &mut v_scratch, &mut v_fields)
            .map_err(|e| format!("validate `{}` MID2 failed: {e}", path.display()))?;
        let entity_id = view
            .identity()
            .ok_or_else(|| format!("`.10d` `{}` missing MID2 identity", path.display()))?
            .entity_id
            .0;
        let aref_count = view.payloads_of_kind(FIELD_KIND_ARCHETYPE_REF).count();
        let is_assembly = aref_count > 1
            || (aref_count == 1
                && view.payloads_of_kind(FIELD_KIND_INSTANCE_BATCH).next().is_some()
                && view
                    .payloads_of_kind(FIELD_KIND_INSTANCE_OVERRIDES)
                    .next()
                    .is_some());

        let mut bmin = [f32::INFINITY; 3];
        let mut bmax = [f32::NEG_INFINITY; 3];
        for p in &gpu_bufs.positions {
            if p.iter().all(|v| v.is_finite()) {
                for axis in 0..3 {
                    bmin[axis] = bmin[axis].min(p[axis]);
                    bmax[axis] = bmax[axis].max(p[axis]);
                }
            }
        }
        if !bmin[0].is_finite() || !bmax[0].is_finite() {
            bmin = [-1.0, 0.0, -1.0];
            bmax = [1.0, 2.0, 1.0];
        }

        let is_location_stage =
            bundle_key.starts_with("assets/locations/") || bundle_key.starts_with("previs/");
        let sha256: [u8; 32] = Sha256::digest(&bytes).into();
        loaded_stages.push(LoadedStage10d {
            bundle_key,
            bytes,
            sha256,
            entity_id,
            bounds_min: bmin,
            bounds_max: bmax,
            is_location_stage,
            is_assembly,
        });
    }

    Ok(loaded_stages)
}

fn compose_multi_stage_10d_assembly(
    project_iri: &str,
    leaves: &[&LoadedStage10d],
    translations: &[[f64; 3]],
) -> Result<Vec<u8>, String> {
    let mut cmin = [f32::INFINITY; 3];
    let mut cmax = [f32::NEG_INFINITY; 3];
    for (leaf, tr) in leaves.iter().zip(translations.iter()) {
        for axis in 0..3 {
            let t = tr[axis] as f32;
            cmin[axis] = cmin[axis].min(leaf.bounds_min[axis] + t);
            cmax[axis] = cmax[axis].max(leaf.bounds_max[axis] + t);
        }
    }
    for axis in 0..3 {
        if !cmin[axis].is_finite() || !cmax[axis].is_finite() {
            cmin[axis] = -1.0;
            cmax[axis] = 1.0;
        }
        if (cmax[axis] - cmin[axis]).abs() < 1.0e-3 {
            cmin[axis] -= 0.5;
            cmax[axis] += 0.5;
        }
    }

    let [x0, y0, z0] = cmin;
    let [x1, y1, z1] = cmax;
    let proxy_mesh = Mesh {
        positions: vec![
            [x0, y0, z0],
            [x1, y0, z0],
            [x1, y1, z0],
            [x0, y1, z0],
            [x0, y0, z1],
            [x1, y0, z1],
            [x1, y1, z1],
            [x0, y1, z1],
        ],
        triangles: vec![
            [0, 3, 2],
            [0, 2, 1],
            [4, 5, 6],
            [4, 6, 7],
            [0, 1, 5],
            [0, 5, 4],
            [3, 7, 6],
            [3, 6, 2],
            [0, 4, 7],
            [0, 7, 3],
            [1, 2, 6],
            [1, 6, 5],
        ],
        min: cmin,
        max: cmax,
    };
    let assembly_iri = format!("{project_iri}:stage");
    let prov = ProvenanceSidecar::new(
        format!("{{\"assembly_iri\":\"{assembly_iri}\",\"leaf_count\":{}}}", leaves.len())
            .into_bytes(),
        "application/vnd.qualia.story-stage-assembly+json",
        "CC-BY-NC-ND-4.0",
    );
    let raw_10d = compile_mesh_to_10d_with_provenance(&proxy_mesh, Some(&prov))
        .map_err(|e| format!("compile stage assembly proxy .10d failed: {e}"))?;
    let holo_10d = upgrade_legacy_10d_to_holographic_v2(&raw_10d, &assembly_iri, 0x55, [0.0; 10])
        .map_err(|e| format!("upgrade stage assembly .10d to Holographic v2 failed: {e}"))?;

    let header = Container10dHeader::parse(&holo_10d)
        .map_err(|e| format!("assembly header parse failed: {e}"))?;
    let mut scratch = [TypedFieldRecord::default(); MANIFOLD_IDENTITY_V2_MAX_FIELDS];
    let mut records = [TypedFieldRecord::default(); MANIFOLD_IDENTITY_V2_MAX_FIELDS];
    let source = TypedPayloadResolver::new(&holo_10d, &[], &mut scratch, &mut records)
        .map_err(|e| format!("assembly resolver failed: {e}"))?;
    let mut sidecar = source
        .section_payload(SectionType::FieldSidecar)
        .ok_or_else(|| "assembly missing FieldSidecar".to_string())?
        .to_vec();
    let mut fields = source.fields().to_vec();
    let mut next_id = fields.iter().map(|f| f.field_id).max().map_or(1, |id| id + 1);
    let mut identity = *source
        .identity()
        .ok_or_else(|| "assembly missing MID2 identity".to_string())?;
    identity.profile_id = 2;

    let mut lexicon = Vec::with_capacity(1 + leaves.len() * 2);
    let mut seen_hashes = HashSet::new();
    let mut push_term = |iri: &str| {
        let h = q_hash(iri);
        if seen_hashes.insert(h) {
            lexicon.push(MultilingualLexicalTerm {
                term_hash: h,
                iri_utf8: iri.to_string(),
                lang_bcp47: None,
                label_utf8: String::new(),
            });
        }
    };
    push_term(SPATIAL_ASSET_CLASS_IRI);

    let mut inst_records = Vec::with_capacity(leaves.len());
    for (slot, (leaf, tr)) in leaves.iter().zip(translations.iter()).enumerate() {
        let leaf_key_iri = hmc_entry_key_iri(&leaf.bundle_key);
        let leaf_inst_iri = format!("{assembly_iri}:instance:{slot}");
        push_term(&leaf_key_iri);
        push_term(&leaf_inst_iri);

        let aref = ArchetypeRefRecord::new(
            ArchetypeDigestAlg::Sha256,
            ArchetypeTargetKind::HmcBundleEntry,
            OVERRIDE_FLAG_COORDS_10D,
            leaf.sha256,
            leaf.entity_id,
            q_hash(SPATIAL_ASSET_CLASS_IRI),
            q_hash(&leaf_key_iri),
        );
        let mut aref_bytes = [0u8; ARCHETYPE_REF_RECORD_SIZE];
        encode_archetype_ref_record(&aref, &mut aref_bytes)
            .map_err(|e| format!("encode AREF slot {slot} failed: {e:?}"))?;
        let aref_off = sidecar.len() as u64;
        sidecar.extend_from_slice(&aref_bytes);
        fields.push(TypedFieldRecord {
            field_id: next_id,
            kind: FIELD_KIND_ARCHETYPE_REF,
            payload_section_id: SectionType::FieldSidecar as u32,
            payload_offset: aref_off,
            payload_length: aref_bytes.len() as u64,
            ..TypedFieldRecord::default()
        });
        next_id += 1;

        let motor = Motor::from_translation(tr[0], tr[1], tr[2]);
        let pga = [
            motor.r_w,
            motor.r_x,
            motor.r_y,
            motor.r_z,
            -motor.d_x,
            -motor.d_y,
            -motor.d_z,
            motor.d_w,
        ]
        .map(|v| v as f32);
        let iovr_len = instance_override_encoded_len(0)
            .ok_or_else(|| "IOVR length overflow".to_string())?;
        let mut iovr_bytes = vec![0u8; iovr_len];
        encode_instance_overrides(1.0, 1.0, pga, &[], &mut iovr_bytes)
            .map_err(|e| format!("encode IOVR slot {slot} failed: {e:?}"))?;
        let iovr_off = sidecar.len() as u64;
        sidecar.extend_from_slice(&iovr_bytes);
        fields.push(TypedFieldRecord {
            field_id: next_id,
            kind: FIELD_KIND_INSTANCE_OVERRIDES,
            payload_section_id: SectionType::FieldSidecar as u32,
            payload_offset: iovr_off,
            payload_length: iovr_bytes.len() as u64,
            ..TypedFieldRecord::default()
        });
        next_id += 1;

        let mut rec = InstanceBatchRecord::default();
        rec.entity_id_hash = q_hash(&leaf_inst_iri);
        rec.proc_seed = (slot as u64) + 1;
        rec.seal_crc32c();
        inst_records.push(rec);
    }

    let inst_len = instance_batch_encoded_len(inst_records.len())
        .ok_or_else(|| "INST batch length overflow".to_string())?;
    let mut inst_bytes = vec![0u8; inst_len];
    encode_instance_batch(&inst_records, &mut inst_bytes)
        .map_err(|e| format!("encode INST batch failed: {e:?}"))?;
    let inst_off = sidecar.len() as u64;
    sidecar.extend_from_slice(&inst_bytes);
    fields.push(TypedFieldRecord {
        field_id: next_id,
        kind: FIELD_KIND_INSTANCE_BATCH,
        payload_section_id: SectionType::FieldSidecar as u32,
        payload_offset: inst_off,
        payload_length: inst_bytes.len() as u64,
        ..TypedFieldRecord::default()
    });
    next_id += 1;

    let asm_cbld = SymbolicRdfCborLdPayload {
        context_iri: ASSEMBLY_CONTEXT_IRI.to_string(),
        lexicon,
        nquins: Vec::new(),
        n3_logic_rules_utf8: Vec::new(),
        shacl_shape_iris_utf8: Vec::new(),
    };
    let asm_cbld_bytes = encode_symbolic_rdf_cbor_ld(&asm_cbld)
        .map_err(|e| format!("encode assembly CBLD failed: {e:?}"))?;
    let cbld_off = sidecar.len() as u64;
    sidecar.extend_from_slice(&asm_cbld_bytes);
    fields.push(TypedFieldRecord {
        field_id: next_id,
        kind: FIELD_KIND_SYMBOLIC_RDF_CBOR_LD,
        payload_section_id: SectionType::FieldSidecar as u32,
        payload_offset: cbld_off,
        payload_length: asm_cbld_bytes.len() as u64,
        ..TypedFieldRecord::default()
    });

    let mid2_len = manifold_identity_v2_encoded_len(fields.len())
        .map_err(|e| format!("MID2 length error: {e:?}"))?;
    let mut mid2 = vec![0u8; mid2_len];
    let mid2_written = encode_manifold_identity_v2(&identity, &fields, &mut mid2)
        .map_err(|e| format!("MID2 encode error: {e:?}"))?;
    mid2.truncate(mid2_written);

    let mut sections = Vec::new();
    let descs = parse_section_table(&holo_10d, &header)
        .map_err(|e| format!("assembly section table failed: {e:?}"))?;
    for desc in descs {
        let kind = desc
            .typ()
            .ok_or_else(|| "assembly unknown section type".to_string())?;
        if matches!(kind, SectionType::ManifoldIdentityV2 | SectionType::FieldSidecar) {
            continue;
        }
        let payload = source
            .section_payload(kind)
            .ok_or_else(|| format!("assembly missing section {kind:?}"))?;
        let tier = AlignmentTier::from_u8(desc.alignment_tier).unwrap_or(AlignmentTier::Word);
        sections.push(SectionInput {
            section_type: kind,
            alignment_tier: tier,
            stride: desc.stride,
            element_count: desc.element_count,
            payload,
        });
    }
    sections.push(SectionInput {
        section_type: SectionType::FieldSidecar,
        alignment_tier: AlignmentTier::Page,
        stride: 0,
        element_count: 0,
        payload: &sidecar,
    });
    sections.push(SectionInput {
        section_type: SectionType::ManifoldIdentityV2,
        alignment_tier: AlignmentTier::Page,
        stride: 0,
        element_count: 0,
        payload: &mid2,
    });

    let needed = match encode_container(&header, &sections, &mut []) {
        Err(SectionTableError::OutputBufferTooSmall { needed, .. }) => needed,
        Ok(n) => n,
        Err(e) => return Err(format!("assembly container sizing failed: {e:?}")),
    };
    let mut out = vec![0u8; needed];
    let written = encode_container(&header, &sections, &mut out)
        .map_err(|e| format!("assembly container encode failed: {e:?}"))?;
    out.truncate(written);
    seal_whole_file_crc32c(&mut out);
    Ok(out)
}

fn merge_10d_cbld_into_model(
    mut model: SemanticModelBuilder,
    bytes_10d: &[u8],
) -> Result<SemanticModelBuilder, String> {
    let mut scratch = [TypedFieldRecord::default(); MANIFOLD_IDENTITY_V2_MAX_FIELDS];
    let mut fields = [TypedFieldRecord::default(); MANIFOLD_IDENTITY_V2_MAX_FIELDS];
    let view = TypedPayloadResolver::new(bytes_10d, &[], &mut scratch, &mut fields)
        .map_err(|e| format!("inspect 10d CBLD failed: {e}"))?;
    for field in view.payloads_of_kind(FIELD_KIND_SYMBOLIC_RDF_CBOR_LD) {
        let payload = field.map_err(|e| format!("resolve 10d CBLD failed: {e}"))?;
        model = model
            .merge_cbld(payload.bytes)
            .map_err(|e| format!("merge 10d CBLD failed: {e}"))?;
    }
    Ok(model)
}

fn pack_composed_story_hmc(
    package_iri: &str,
    project_iri: &str,
    stages: &[LoadedStage10d],
    style_emf: &[u8],
    master_qac: &[u8],
    story_bible_q42: &[u8],
    concept_dag_q42: &[u8],
) -> Result<(Vec<u8>, usize), String> {
    if stages.is_empty() {
        return Err("fail-closed: cannot pack StoryMaster.hmc with zero `.10d` stages".to_string());
    }

    let leaf_candidates: Vec<&LoadedStage10d> = stages
        .iter()
        .filter(|s| !s.is_assembly)
        .take(MAX_HMC_ASSEMBLY_LEAVES)
        .collect();

    let mut model = SemanticModelBuilder::new(16 * 1024 * 1024)
        .identify_package(package_iri)
        .map_err(|e| e.to_string())?
        .add_package_entry(package_iri, "urn:qualia:hmc:entry:geometry/story_stage.10d")
        .map_err(|e| e.to_string())?
        .add_package_entry(package_iri, "urn:qualia:hmc:entry:fields/story_style.emf")
        .map_err(|e| e.to_string())?
        .add_package_entry(package_iri, "urn:qualia:hmc:entry:audio/story_master.qac")
        .map_err(|e| e.to_string())?
        .merge_q42(concept_dag_q42)
        .map_err(|e| format!("merge concept_dag.q42 failed: {e}"))?
        .merge_q42(story_bible_q42)
        .map_err(|e| format!("merge story_bible.q42 failed: {e}"))?;

    let mut writer = BundleWriter::new().with_page_align_4096(true);
    let mut composed_count = 1usize;

    if leaf_candidates.len() > 1 {
        let mut loc_idx = 0usize;
        let mut translations = Vec::with_capacity(leaf_candidates.len());
        for leaf in &leaf_candidates {
            if leaf.is_location_stage {
                translations.push([(loc_idx as f64) * 16.0, 0.0, 0.0]);
                loc_idx += 1;
            } else {
                translations.push([0.0, 0.0, 0.0]);
            }
        }
        let stage_assembly =
            compose_multi_stage_10d_assembly(project_iri, &leaf_candidates, &translations)?;
        composed_count = leaf_candidates.len();

        for leaf in &leaf_candidates {
            model = model
                .add_package_entry(package_iri, &hmc_entry_key_iri(&leaf.bundle_key))
                .map_err(|e| e.to_string())?;
            model = merge_10d_cbld_into_model(model, &leaf.bytes)?;
            writer
                .add_file(&leaf.bundle_key, "10d", leaf.bytes.clone(), None)
                .map_err(|e| format!("{e:?}"))?;
        }
        let (next_model, _) = model
            .merge_10d(&stage_assembly)
            .map_err(|e| format!("merge composed stage assembly .10d failed: {e}"))?;
        model = next_model;

        writer
            .add_file("geometry/story_stage.10d", "10d", stage_assembly, None)
            .map_err(|e| format!("{e:?}"))?;
    } else {
        let primary = leaf_candidates.first().copied().unwrap_or(&stages[0]);
        model = merge_10d_cbld_into_model(model, &primary.bytes)?;
        writer
            .add_file("geometry/story_stage.10d", "10d", primary.bytes.clone(), None)
            .map_err(|e| format!("{e:?}"))?;
    }

    let semantic_model_bytes = model
        .finish()
        .map_err(|e| format!("seal semantic_model.q42 failed: {e}"))?;

    writer
        .add_file(SEMANTIC_MODEL_KEY, "q42", semantic_model_bytes, None)
        .map_err(|e| format!("{e:?}"))?;
    writer
        .add_file(
            "ontology/story_bible.q42",
            "q42",
            story_bible_q42.to_vec(),
            None,
        )
        .map_err(|e| format!("{e:?}"))?;
    writer
        .add_file(
            "ontology/concept_dag.q42",
            "q42",
            concept_dag_q42.to_vec(),
            None,
        )
        .map_err(|e| format!("{e:?}"))?;
    writer
        .add_file("fields/story_style.emf", "emf", style_emf.to_vec(), None)
        .map_err(|e| format!("{e:?}"))?;
    writer
        .add_file("audio/story_master.qac", "qac", master_qac.to_vec(), None)
        .map_err(|e| format!("{e:?}"))?;

    let hmc_bytes = writer.build().map_err(|e| format!("{e:?}"))?;
    if hmc_bytes.len() < 4 || &hmc_bytes[0..4] != &BUNDLE_MAGIC {
        return Err("sealed StoryMaster.hmc missing QBDL magic".to_string());
    }
    let reader = BundleReader::parse(&hmc_bytes).map_err(|e| format!("{e:?}"))?;
    let _ = open_semantic_model(&reader).map_err(|e| format!("verify HMC semantic_model.q42: {e}"))?;
    if leaf_candidates.len() > 1 {
        let admitted = admit_leaf_assembly(&reader, "geometry/story_stage.10d")
            .map_err(|e| format!("verify composed HMC stage assembly: {e}"))?;
        if admitted.len() != leaf_candidates.len() {
            return Err("composed HMC stage assembly leaf count mismatch".to_string());
        }
    }

    Ok((hmc_bytes, composed_count))
}

fn classify_audio_stem_kind(path: &Path) -> (AudioStemKind, bool) {
    let lower = path.to_string_lossy().to_ascii_lowercase();
    if lower.contains("dialogue")
        || lower.contains("dialog")
        || lower.contains("voice")
        || lower.contains("narrat")
        || lower.contains("_vo")
        || lower.contains("/vo")
        || lower.contains("speech")
    {
        (AudioStemKind::Dialogue, false)
    } else if lower.contains("music") || lower.contains("score") || lower.contains("bed") {
        (AudioStemKind::Music, true)
    } else if lower.contains("sfx") || lower.contains("foley") {
        (AudioStemKind::Sfx, false)
    } else {
        (AudioStemKind::Ambience, true)
    }
}

fn assemble_and_master_story_audio(
    root: &Path,
    shots: &[PrevisShotGuideDescriptor],
    scenes: &[ParsedSceneAst],
) -> Result<(MasteredAudioOutputs, &'static str, usize), String> {
    let mut wav_paths = Vec::new();
    collect_sorted_files_recursive_by_ext(&root.join("audio"), "wav", &mut wav_paths)?;
    collect_sorted_files_recursive_by_ext(&root.join("previs"), "wav", &mut wav_paths)?;

    let raw_shot_flicks: u64 = shots
        .iter()
        .map(|s| s.start_flick.saturating_add(s.duration_flicks))
        .max()
        .unwrap_or(0)
        .max(shots.iter().map(|s| s.duration_flicks).sum())
        .max(FLICKS_PER_SECOND);

    let (mixed_buf, source_mode, wav_count) = if !wav_paths.is_empty() {
        let mut tracks = Vec::with_capacity(wav_paths.len());
        let mut max_end_flick = raw_shot_flicks;

        for (idx, path) in wav_paths.iter().enumerate() {
            let wav_bytes = fs::read(path)
                .map_err(|e| format!("fail-closed: read WAV stem `{}` failed: {e}", path.display()))?;
            let buf = read_wav_48khz_f32(&wav_bytes).map_err(|e| {
                format!("fail-closed: decode WAV stem `{}` failed: {e}", path.display())
            })?;
            let (kind, duck_under_dialogue) = classify_audio_stem_kind(path);
            let stem_lower = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let matched_shot = shots.iter().find(|sh| {
                let sid = sh.shot_id.to_ascii_lowercase();
                let scid = sh.scene_id.to_ascii_lowercase();
                (!sid.is_empty() && stem_lower.contains(&sid))
                    || (!scid.is_empty() && stem_lower.contains(&scid))
            });
            let buf_dur_flicks = buf.duration_flicks().max(1);
            let (vis_in, vis_out) = match matched_shot {
                Some(sh) => (sh.start_flick, sh.start_flick.saturating_add(sh.duration_flicks)),
                None => (0, buf_dur_flicks),
            };
            let span = vis_out.saturating_sub(vis_in).max(1);
            let xfade = (FLICKS_PER_SECOND / 15).min(span / 4);
            let jl_cut = JlCutSpec {
                visual_in_flick: vis_in,
                visual_out_flick: vis_out,
                j_cut_lead_flicks: if vis_in > 0 { xfade / 2 } else { 0 },
                l_cut_tail_flicks: xfade / 2,
                fade_in_flicks: xfade,
                fade_out_flicks: xfade,
            };
            max_end_flick = max_end_flick.max(jl_cut.audio_end_flick());
            tracks.push(AudioStemTrack {
                track_id: format!("wav_stem_{idx:03}"),
                kind,
                audio: buf,
                gain_linear: 1.0,
                pan: 0.0,
                jl_cut,
                duck_under_dialogue,
            });
        }

        let mixed = mix_multitrack_jl_cuts_with_ducking(
            &tracks,
            &SidechainDuckConfig::default(),
            Some(max_end_flick),
        )?;
        (mixed, "ingested_wav_stems", wav_paths.len())
    } else {
        let cap_flicks = 12u64.saturating_mul(FLICKS_PER_SECOND);
        let timeline_flicks = raw_shot_flicks.min(cap_flicks).max(FLICKS_PER_SECOND);
        let shot_count = shots.len().max(1);
        let shot_durs: Vec<u64> = if shots.is_empty() {
            vec![timeline_flicks]
        } else {
            let sum_raw: u64 = shots.iter().map(|s| s.duration_flicks.max(1)).sum();
            let mut acc = 0u64;
            shots
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    if i + 1 == shot_count {
                        timeline_flicks.saturating_sub(acc).max(1)
                    } else {
                        let scaled = ((u128::from(s.duration_flicks.max(1))
                            * u128::from(timeline_flicks))
                            / u128::from(sum_raw.max(1))) as u64;
                        let clamped = scaled.max(FLICKS_PER_SECOND / 4);
                        acc = acc.saturating_add(clamped);
                        clamped
                    }
                })
                .collect()
        };

        let mut tracks = Vec::with_capacity(shot_count);
        let mut cursor_flick = 0u64;
        for (idx, &dur_flicks) in shot_durs.iter().enumerate() {
            let xfade = (FLICKS_PER_SECOND / 10).min(dur_flicks / 3);
            let j_lead = if idx > 0 { xfade / 2 } else { 0 };
            let l_tail = if idx + 1 < shot_count { xfade / 2 } else { 0 };
            let stem_flicks = dur_flicks.saturating_add(j_lead).saturating_add(l_tail);
            let stem_frames = (((u128::from(stem_flicks) * u128::from(CANONICAL_SAMPLE_RATE_HZ))
                + u128::from(FLICKS_PER_SECOND) / 2)
                / u128::from(FLICKS_PER_SECOND)) as usize;
            let stem_frames = stem_frames.max(480);

            let base_freq = 196.0f64 * 2.0f64.powf(((idx % 5) as f64) * 2.0 / 12.0);
            let sr_f = f64::from(CANONICAL_SAMPLE_RATE_HZ);
            let mut samples = Vec::with_capacity(stem_frames * 2);
            for f in 0..stem_frames {
                let t = (f as f64) / sr_f;
                let w1 = (core::f64::consts::TAU * base_freq * t).sin() * 0.14;
                let w2 = (core::f64::consts::TAU * (base_freq * 1.5) * t).sin() * 0.05;
                let w3 = (core::f64::consts::TAU * (base_freq * 2.0) * t).sin() * 0.02;
                let mod_env = 0.88 + 0.12 * (core::f64::consts::TAU * 1.5 * t).sin();
                let v = ((w1 + w2 + w3) * mod_env) as f32;
                samples.push(v);
                samples.push(v);
            }
            let buf = AudioBufferF32::new(CANONICAL_SAMPLE_RATE_HZ, 2, samples)?;
            let pan = scenes
                .get(idx)
                .map(|sc| (sc.camera_xz[0] / 4.0).clamp(-0.45, 0.45) as f32)
                .unwrap_or(0.0);

            tracks.push(AudioStemTrack {
                track_id: format!("shot_timeline_{idx:03}"),
                kind: AudioStemKind::Music,
                audio: buf,
                gain_linear: 1.0,
                pan,
                jl_cut: JlCutSpec {
                    visual_in_flick: cursor_flick,
                    visual_out_flick: cursor_flick.saturating_add(dur_flicks),
                    j_cut_lead_flicks: j_lead,
                    l_cut_tail_flicks: l_tail,
                    fade_in_flicks: xfade,
                    fade_out_flicks: xfade,
                },
                duck_under_dialogue: false,
            });
            cursor_flick = cursor_flick.saturating_add(dur_flicks);
        }

        let mixed = mix_multitrack_jl_cuts_with_ducking(
            &tracks,
            &SidechainDuckConfig::default(),
            Some(timeline_flicks),
        )?;
        (mixed, "shot_timeline_jl_cut_mix", 0)
    };

    let mastered = master_to_ebu_r128_and_qac_v1(
        &mixed_buf,
        &MasteringConfig {
            purpose: "story-master-mix".to_string(),
            ..MasteringConfig::default()
        },
    )?;
    Ok((mastered, source_mode, wav_count))
}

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

fn build_real_cmaf_abr_ladder(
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

fn build_pdfx4_panel_artwork_from_master(
    master_frames: &[Vec<[f32; 4]>],
    shot_frame_offsets: &[usize],
    shot_de00s: &[f64],
    width: usize,
    height: usize,
    scenes: &[ParsedSceneAst],
    shots: &[PrevisShotGuideDescriptor],
    title: &str,
) -> Vec<PdfX4PanelArtwork> {
    let mut panels = Vec::with_capacity(shot_frame_offsets.len().max(1));
    for (s_idx, &frame_off) in shot_frame_offsets.iter().enumerate() {
        let frame = &master_frames[frame_off.min(master_frames.len() - 1)];
        let scene_opt = scenes.get(s_idx);
        let shot_opt = shots.get(s_idx);
        let label = scene_opt
            .map(|sc| sc.heading.clone())
            .or_else(|| shot_opt.map(|sh| format!("{} - {}", sh.shot_id, sh.scene_id)))
            .unwrap_or_else(|| format!("{title} - PLATE {:02}", s_idx + 1));
        let de00 = shot_de00s.get(s_idx).copied().unwrap_or(0.0);
        let caption = scene_opt
            .and_then(|sc| {
                sc.dialogue_lines
                    .first()
                    .map(|(spk, line)| format!("{spk}: {line}"))
            })
            .unwrap_or_else(|| format!("Shot {} | Oklab DeltaE00={de00:.2} | Anchor92", s_idx + 1));

        let mut mean = [0.0f64; 3];
        for px in frame {
            mean[0] += f64::from(px[0].max(0.0));
            mean[1] += f64::from(px[1].max(0.0));
            mean[2] += f64::from(px[2].max(0.0));
        }
        let inv = 1.0 / (frame.len().max(1) as f64);
        let mr = (mean[0] * inv * 100.0) as f32;
        let mg = (mean[1] * inv * 100.0) as f32;
        let mb = (mean[2] * inv * 100.0) as f32;
        let luma = 0.2126 * mr + 0.7152 * mg + 0.0722 * mb;

        panels.push(PdfX4PanelArtwork {
            label,
            caption,
            width: width as u32,
            height: height as u32,
            rgba_linear: frame.clone(),
            chart_values: vec![mr.max(0.1), mg.max(0.1), mb.max(0.1), luma.max(0.1)],
        });
    }
    panels
}

fn resolve_monotonic_qc_gates(
    measured_flash_hz: f64,
    caller_flash_hz: Option<f64>,
    measured_lufs: f64,
    caller_lufs: Option<f64>,
    measured_dbtp: f64,
    caller_dbtp: Option<f64>,
) -> (f64, f64, f64) {
    let eff_flash_hz = match caller_flash_hz {
        Some(v) if !v.is_finite() => v,
        Some(v) => v.max(measured_flash_hz),
        None => measured_flash_hz,
    };
    let eff_lufs = match caller_lufs {
        Some(v) => {
            if !v.is_finite() || (v - (-23.0)).abs() > (measured_lufs - (-23.0)).abs() {
                v
            } else {
                measured_lufs
            }
        }
        None => measured_lufs,
    };
    let eff_dbtp = match caller_dbtp {
        Some(v) if !v.is_finite() => v,
        Some(v) => measured_dbtp.max(v),
        None => measured_dbtp,
    };
    (eff_flash_hz, eff_lufs, eff_dbtp)
}

pub fn assemble_story_master(args: &Value) -> Result<Value, String> {
    let dir_str = args
        .get("project_dir")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing `project_dir`".to_string())?;
    let root = Path::new(dir_str);
    let cfg = load_project_config(root)?;

    let pm_raw = fs::read_to_string(root.join("previs/previs_manifest.json"))
        .map_err(|e| format!("read previs_manifest.json failed (run previs first): {e}"))?;
    let pm_val: Value = serde_json::from_str(&pm_raw).map_err(|e| e.to_string())?;
    let shots: Vec<PrevisShotGuideDescriptor> = serde_json::from_value(
        pm_val
            .get("shots")
            .cloned()
            .unwrap_or_else(|| Value::Array(Vec::new())),
    )
    .map_err(|e| e.to_string())?;

    let scenes: Vec<ParsedSceneAst> =
        fs::read_to_string(root.join("scripts/breakdown_schedule.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| v.get("scenes").cloned())
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default();

    // 1. Load REAL OpenEXR 2.0 frames from `renders/<shot_id>/*.exr` (or fallback `previs/guides/*_aov6.exr`)
    //    and run STU-21 Reinhard-Oklab cross-shot continuity harmonization + CIEDE2000 verification.
    let exr_seq = load_real_exr_shots(root, &shots)?;
    let master_w = exr_seq.width;
    let master_h = exr_seq.height;
    let ref_depth_z = exr_seq.shot_groups[0][0].depth_z.clone();
    let ref_stats = compute_oklab_shot_stats_over_images(&exr_seq.shot_groups[0]);

    let ref_harmonized_0: Vec<Vec<[f32; 4]>> = if exr_seq.shot_groups[0].len() == 1 {
        vec![harmonize_shot_continuity_oklab(
            &exr_seq.shot_groups[0][0].rgba,
            &ref_stats,
            1.0,
        )]
    } else {
        exr_seq.shot_groups[0]
            .iter()
            .map(|img| img.rgba.clone())
            .collect()
    };
    let ref_mean_rgb = mean_rgb_frames(&ref_harmonized_0);

    let mut master_frames: Vec<Vec<[f32; 4]>> = Vec::with_capacity(exr_seq.total_frames.max(1) * 6);
    let mut shot_frame_offsets: Vec<usize> = Vec::with_capacity(exr_seq.shot_groups.len());
    let mut shot_de00s: Vec<f64> = Vec::with_capacity(exr_seq.shot_groups.len());
    let mut max_measured_de00 = 0.0f64;

    for (s_idx, shot_imgs) in exr_seq.shot_groups.iter().enumerate() {
        let harmonized_group: Vec<Vec<[f32; 4]>> = if s_idx == 0 {
            ref_harmonized_0.clone()
        } else if shot_imgs.len() == 1 {
            vec![harmonize_shot_continuity_oklab(
                &shot_imgs[0].rgba,
                &ref_stats,
                1.0,
            )]
        } else {
            let shot_stats = compute_oklab_shot_stats_over_images(shot_imgs);
            shot_imgs
                .iter()
                .map(|img| harmonize_frame_with_shot_stats(&img.rgba, &shot_stats, &ref_stats, 1.0))
                .collect()
        };

        let de00 = f64::from(ciede2000_delta_e_linear_rgb(
            ref_mean_rgb,
            mean_rgb_frames(&harmonized_group),
        ));
        if !de00.is_finite() {
            return Err("gate_story_v3 continuity check failed: non-finite CIEDE2000".to_string());
        }
        max_measured_de00 = max_measured_de00.max(de00);
        shot_frame_offsets.push(master_frames.len());
        shot_de00s.push(de00);

        if harmonized_group.len() == 1 {
            for _ in 0..6 {
                master_frames.push(harmonized_group[0].clone());
            }
        } else {
            master_frames.extend(harmonized_group);
        }
    }

    let delta_e00 = args
        .get("measured_cross_shot_delta_e00")
        .and_then(Value::as_f64)
        .map(|v| v.max(max_measured_de00))
        .unwrap_or(max_measured_de00);
    if !delta_e00.is_finite() || delta_e00 >= 1.2 {
        return Err(format!(
            "gate_story_v3 continuity check failed: cross-shot Oklab DeltaE00 {delta_e00:.2} >= 1.20 ceiling (STU-21)"
        ));
    }

    // 2. Real BS.1770-4 / EBU R128 audio mastering (ingesting WAV stems if present or flick-exact J/L-cut timeline)
    let (mastered_audio, audio_source_mode, ingested_wav_stem_count) =
        assemble_and_master_story_audio(root, &shots, &scenes)?;
    let master_pcm = &mastered_audio.mastered_audio.samples;
    let master_qac_bytes = &mastered_audio.qac_v1_bytes;

    // 3. Real gate_story_v3 frame-sequence Harding (< 3.0 Hz) + BS.1770 (-23 LUFS) verification
    let qc_receipt = verify_gate_story_v3(
        &master_frames,
        master_pcm,
        2,
        CANONICAL_SAMPLE_RATE_HZ,
        &BroadcastQcConfig {
            fps: cfg.default_fps as f32,
            max_harding_flash_hz: 3.0,
            target_lufs: -23.0,
            lufs_tolerance_lu: 1.0,
            max_true_peak_dbtp: -1.0,
        },
    );
    let (eff_flash_hz, eff_lufs, eff_dbtp) = resolve_monotonic_qc_gates(
        f64::from(qc_receipt.harding.max_flash_hz),
        args.get("measured_max_flash_hz").and_then(Value::as_f64),
        f64::from(qc_receipt.audio.integrated_lufs),
        args.get("integrated_lufs").and_then(Value::as_f64),
        f64::from(qc_receipt.audio.true_peak_dbtp),
        args.get("true_peak_dbtp").and_then(Value::as_f64),
    );

    if !qc_receipt.harding.finite_clean || !eff_flash_hz.is_finite() || eff_flash_hz >= 3.0 {
        return Err(format!(
            "gate_story_v3 Harding flash check failed: {eff_flash_hz:.2} Hz >= 3.0 Hz ITU-R BT.1702 ceiling (STU-27 / OUT-05)"
        ));
    }
    if !eff_lufs.is_finite()
        || !eff_dbtp.is_finite()
        || (eff_lufs - (-23.0)).abs() > 1.0
        || eff_dbtp > -1.0
    {
        return Err(format!(
            "gate_story_v3 EBU R128 audio check failed: integrated_lufs={eff_lufs:.2} LUFS (target -23.0 +/- 1.0), true_peak={eff_dbtp:.2} dBTP (<= -1.0)"
        ));
    }

    // 4. Embed & verify STU-28 2D Haar DWT Anchor92 provenance watermark on master frame 0
    let seed_digest = blake3::hash(cfg.project_did.as_bytes());
    let wm_payload64 = u64::from_le_bytes(seed_digest.as_bytes()[0..8].try_into().unwrap());
    embed_haar_dwt_anchor92_watermark(
        master_w,
        master_h,
        &mut master_frames[0],
        wm_payload64,
        0.004,
    )?;
    let extracted_wm = extract_haar_dwt_anchor92_watermark(master_w, master_h, &master_frames[0])?;
    if extracted_wm != wm_payload64 {
        return Err(
            "STU-28 Haar DWT Anchor92 watermark round-trip verification failed".to_string(),
        );
    }

    let exports_dir = root.join("exports");
    fs::create_dir_all(&exports_dir).map_err(|e| e.to_string())?;
    let master_qac_path = exports_dir.join(format!("{}_master.qac", cfg.slug));
    fs::write(&master_qac_path, master_qac_bytes).map_err(|e| e.to_string())?;
    let master_audio_qac_path = exports_dir.join("master_audio.qac");
    fs::write(&master_audio_qac_path, master_qac_bytes).map_err(|e| e.to_string())?;
    let master_audio_wav_path = exports_dir.join("master_audio.wav");
    fs::write(&master_audio_wav_path, &mastered_audio.wav_pcm24_bytes)
        .map_err(|e| e.to_string())?;

    let requested_embodiments: Vec<String> = args
        .get("embodiments")
        .or_else(|| args.get("outputs"))
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(ToOwned::to_owned)
                .collect()
        })
        .unwrap_or_else(|| {
            ALL_DELIVERY_EMBODIMENTS
                .iter()
                .map(|s| (*s).to_string())
                .collect()
        });
    if requested_embodiments.is_empty() {
        return Err("fail-closed: `embodiments` list must not be empty".to_string());
    }

    let safe_slug = sanitize_iri_slug(&cfg.slug);
    let project_iri = format!("urn:qualia:story:project:{safe_slug}");
    let package_iri = format!("urn:qualia:story:package:{safe_slug}-hmc");
    let mut sealed_files = Vec::new();
    let mut composed_10d_stages = 0usize;
    let mut cmaf_segment_count = 0usize;
    let mut c2pa_bound_asset: Option<(Vec<u8>, String, String)> = None;

    for emb in &requested_embodiments {
        match emb.as_str() {
            "linear_master_av1_hevc_hdr16f" | "video" | "exr" => {
                let exr_bytes = pixels_to_exr_bytes(
                    master_w as u32,
                    master_h as u32,
                    &master_frames[0],
                    ref_depth_z.as_deref(),
                )?;
                let p = exports_dir.join(format!("{}_master_hdr16f.exr", cfg.slug));
                fs::write(&p, &exr_bytes).map_err(|e| e.to_string())?;
                let p_str = p.to_string_lossy().to_string();
                sealed_files.push(p_str.clone());
                c2pa_bound_asset = Some((exr_bytes, "image/x-exr".to_string(), p_str));
            }
            "abr_hls_dash_cmaf_ladder" | "cmaf" | "hls" => {
                let cmaf_dir = exports_dir.join("cmaf");
                fs::create_dir_all(&cmaf_dir).map_err(|e| e.to_string())?;
                let (m3u8_p, init_mp4, seg_count) = build_real_cmaf_abr_ladder(
                    &cmaf_dir,
                    master_w,
                    master_h,
                    cfg.default_fps,
                    &master_frames,
                )?;
                cmaf_segment_count = seg_count;
                let p_str = m3u8_p.to_string_lossy().to_string();
                sealed_files.push(p_str);
                if c2pa_bound_asset.is_none() {
                    c2pa_bound_asset = Some((
                        init_mp4,
                        "video/mp4".to_string(),
                        cmaf_dir.join("init.mp4").to_string_lossy().to_string(),
                    ));
                }
            }
            "vertical_9_16_salience_reframe" | "vertical" => {
                let (vw, vh, v_frame, v_depth) = reframe_vertical_9x16(
                    master_w,
                    master_h,
                    &master_frames[0],
                    ref_depth_z.as_deref(),
                    cfg.default_fps,
                );
                let v_exr = pixels_to_exr_bytes(vw, vh, &v_frame, v_depth.as_deref())?;
                let p = exports_dir.join(format!("{}_vertical_9x16.exr", cfg.slug));
                fs::write(&p, &v_exr).map_err(|e| e.to_string())?;
                let p_str = p.to_string_lossy().to_string();
                sealed_files.push(p_str.clone());
                if c2pa_bound_asset.is_none() {
                    c2pa_bound_asset = Some((v_exr, "image/x-exr".to_string(), p_str));
                }
            }
            "interactive_webgl2_14tu_hmc_companion" | "hmc" => {
                let (dag_q42, bible_q42) = ensure_companion_q42_volumes(root, &project_iri)?;
                let stages_10d =
                    load_and_validate_10d_stages(root, &cfg.project_did, &project_iri, &scenes)?;
                let style_emf = encode_story_style_emf_v4(5778, 78.4, 0.018)?;
                let (hmc_bytes, stage_count) = pack_composed_story_hmc(
                    &package_iri,
                    &project_iri,
                    &stages_10d,
                    &style_emf,
                    master_qac_bytes,
                    &bible_q42,
                    &dag_q42,
                )?;
                composed_10d_stages = stage_count;
                let p = exports_dir.join(format!("{}_plenum.hmc", cfg.slug));
                fs::write(&p, &hmc_bytes).map_err(|e| e.to_string())?;
                let p_str = p.to_string_lossy().to_string();
                sealed_files.push(p_str.clone());
                if c2pa_bound_asset.is_none() {
                    c2pa_bound_asset = Some((
                        hmc_bytes,
                        "application/vnd.qualia.hmc".to_string(),
                        p_str,
                    ));
                }
            }
            "epub3_media_overlays_accessible" | "epub3" | "epub" => {
                let epub_bytes = build_epub3_with_smil_media_overlays(
                    &cfg.slug,
                    &cfg.title,
                    &cfg.attribution,
                    &scenes,
                    master_qac_bytes,
                );
                let p = exports_dir.join(format!("{}_storybook.epub", cfg.slug));
                fs::write(&p, &epub_bytes).map_err(|e| e.to_string())?;
                let p_str = p.to_string_lossy().to_string();
                sealed_files.push(p_str.clone());
                if c2pa_bound_asset.is_none() {
                    c2pa_bound_asset = Some((
                        epub_bytes,
                        "application/epub+zip".to_string(),
                        p_str,
                    ));
                }
            }
            "pdf_x4_cmyk_graphic_novel" | "pdfx4" | "pdf" => {
                let digest_hex = seed_digest.to_hex().to_string();
                let artwork_panels = build_pdfx4_panel_artwork_from_master(
                    &master_frames,
                    &shot_frame_offsets,
                    &shot_de00s,
                    master_w,
                    master_h,
                    &scenes,
                    &shots,
                    &cfg.title,
                );
                let (pdf_bytes, pdf_summary) = build_multipage_pdfx4_bytes(
                    &cfg.title,
                    &cfg.attribution,
                    &scenes,
                    &artwork_panels,
                    &digest_hex,
                )?;
                if pdf_summary.image_xobject_count < artwork_panels.len()
                    || pdf_summary.max_measured_tac_pct > 300.01
                {
                    return Err(format!(
                        "fail-closed PDF/X-4 verification failed: xobjects={}, max_tac={:.2}%",
                        pdf_summary.image_xobject_count, pdf_summary.max_measured_tac_pct
                    ));
                }
                let p = exports_dir.join(format!("{}_graphic_novel_pdfx4.pdf", cfg.slug));
                fs::write(&p, &pdf_bytes).map_err(|e| e.to_string())?;
                let p_str = p.to_string_lossy().to_string();
                sealed_files.push(p_str.clone());
                if c2pa_bound_asset.is_none() {
                    c2pa_bound_asset = Some((
                        pdf_bytes,
                        "application/pdf".to_string(),
                        p_str,
                    ));
                }
            }
            other => {
                return Err(format!(
                    "fail-closed: unsupported delivery embodiment `{other}`; expected one of {:?}",
                    ALL_DELIVERY_EMBODIMENTS
                ));
            }
        }
    }

    // 5. Cryptographically sign C2PA 2.1 + Permissive Commons (PC-PAYDOWN-1.0) receipt & binary JUMBF with CNSA 2.0 QECP-87
    let total_flicks: u64 = shots.iter().map(|s| s.duration_flicks).sum();
    let master_qac_blake3 = blake3::hash(master_qac_bytes).to_hex().to_string();
    let master_wav_blake3 = blake3::hash(&mastered_audio.wav_pcm24_bytes).to_hex().to_string();
    let unsigned_claims = json!({
        "c2pa_version": "2.1",
        "project_did": cfg.project_did,
        "license_spdx": cfg.license_spdx,
        "permissive_commons_regime": "PC-PAYDOWN-1.0",
        "human_rights_grounding": ["UDHR_Art1", "UDHR_Art12", "UDHR_Art27_2", "ICESCR_Art15_1_c"],
        "attribution": cfg.attribution,
        "exr_source_mode": exr_seq.source_mode,
        "ingested_exr_frame_count": exr_seq.total_frames,
        "audio_source_mode": audio_source_mode,
        "ingested_wav_stem_count": ingested_wav_stem_count,
        "master_resolution": [master_w, master_h],
        "composed_10d_stages": composed_10d_stages,
        "cmaf_segment_count": cmaf_segment_count,
        "oklab_continuity_delta_e00": delta_e00,
        "harding_max_flash_hz": eff_flash_hz,
        "ebu_r128_integrated_lufs": eff_lufs,
        "ebu_r128_true_peak_dbtp": eff_dbtp,
        "haar_dwt_anchor92_watermark_u64": format!("{wm_payload64:#018x}"),
        "master_qac_path": master_qac_path.to_string_lossy(),
        "master_audio_qac_path": master_audio_qac_path.to_string_lossy(),
        "master_audio_wav_path": master_audio_wav_path.to_string_lossy(),
        "master_qac_blake3": master_qac_blake3,
        "master_audio_wav_blake3": master_wav_blake3,
        "sealed_embodiments": sealed_files,
    });
    let canonical_msg = serde_json::to_vec(&unsigned_claims).map_err(|e| e.to_string())?;
    let claims_digest = blake3::hash(&canonical_msg);
    let (sk, pk) = QecpSecretKey87::derive_from_master_seed(
        seed_digest.as_bytes(),
        b"c2pa-story-receipt-signer",
    );
    let mut proof = QecpProof87::zeroed();
    sign_qecp87_deterministic(&sk, claims_digest.as_bytes(), C2PA_QECP_CTX, &mut proof)
        .map_err(|e| format!("QECP-87 C2PA receipt sign failed: {e:?}"))?;
    let mut bundle_wire = [0u8; QECP_BUNDLE87_WIRE_LEN];
    encode_signed_bundle87(&pk, &proof, &mut bundle_wire);
    let fp = pk.fingerprint32();
    verify_signed_bundle87(
        &bundle_wire,
        claims_digest.as_bytes(),
        C2PA_QECP_CTX,
        Some(&fp),
    )
    .map_err(|e| format!("QECP-87 C2PA receipt self-verify failed: {e:?}"))?;

    let qecp_bundle_path = exports_dir.join("c2pa_permissive_commons_receipt.qecp");
    fs::write(&qecp_bundle_path, &bundle_wire).map_err(|e| e.to_string())?;
    let bundle_blake3 = blake3::hash(&bundle_wire).to_hex().to_string();

    let (bound_bytes, bound_media_type, bound_asset_path) = c2pa_bound_asset.unwrap_or_else(|| {
        (
            master_qac_bytes.clone(),
            "application/vnd.qualia.qac".to_string(),
            master_qac_path.to_string_lossy().to_string(),
        )
    });
    let jumbf_spec = C2pa21AssertionInput {
        title: cfg.title.clone(),
        attribution: cfg.attribution.clone(),
        project_did: cfg.project_did.clone(),
        license_spdx: cfg.license_spdx.clone(),
        media_type: bound_media_type,
        generator: "Webizen AI Synth".to_string(),
        assertions_json: json!({
            "bound_asset_path": bound_asset_path,
            "claims": unsigned_claims,
        }),
    };
    let jumbf_bytes = build_c2pa_21_jumbf_store(&jumbf_spec, &bound_bytes, &sk)?;
    let verified_jumbf = verify_c2pa_21_jumbf_store(&jumbf_bytes, Some(&bound_bytes), Some(&pk))?;
    if verified_jumbf.c2pa_uuid != C2PA_JUMBF_UUID {
        return Err("C2PA 2.1 JUMBF self-verify returned unexpected UUID".to_string());
    }
    let jumbf_path = exports_dir.join("c2pa_provenance.jumbf");
    fs::write(&jumbf_path, &jumbf_bytes).map_err(|e| e.to_string())?;
    let jumbf_blake3 = blake3::hash(&jumbf_bytes).to_hex().to_string();

    let c2pa_receipt = json!({
        "schema": "synth.story-c2pa-pc-receipt/v2",
        "claims": unsigned_claims,
        "qecp87_signature": {
            "suite": "CNSA-2.0-Ed25519+ML-DSA-87",
            "claims_blake3": claims_digest.to_hex().to_string(),
            "bundle_path": qecp_bundle_path.to_string_lossy(),
            "bundle_bytes": QECP_BUNDLE87_WIRE_LEN,
            "bundle_blake3": bundle_blake3,
            "verified_dual_signature": true,
        },
        "c2pa_jumbf": {
            "path": jumbf_path.to_string_lossy(),
            "bytes": jumbf_bytes.len(),
            "blake3": jumbf_blake3,
            "bound_asset_path": bound_asset_path,
            "asset_blake3": verified_jumbf.asset_blake3_hex,
        },
        "gate_story_v3_passed": true,
        "wesl_pipeline": ["STU-06", "STU-15", "STU-21", "STU-24", "STU-27", "STU-28", "VEC-07", "VEC-12", "VEC-13", "VEC-22", "VEC-24", "OUT-01", "OUT-04", "OUT-05"],
    });
    let receipt_path = exports_dir.join("c2pa_permissive_commons_receipt.json");
    fs::write(
        &receipt_path,
        serde_json::to_vec_pretty(&c2pa_receipt).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    Ok(json!({
        "status": "ok",
        "gate_story_v3": "passed",
        "receipt_path": receipt_path.to_string_lossy(),
        "qecp87_bundle_path": qecp_bundle_path.to_string_lossy(),
        "c2pa_jumbf_path": jumbf_path.to_string_lossy(),
        "master_qac_path": master_qac_path.to_string_lossy(),
        "master_audio_qac_path": master_audio_qac_path.to_string_lossy(),
        "master_audio_wav_path": master_audio_wav_path.to_string_lossy(),
        "embodiment_count": requested_embodiments.len(),
        "sealed_embodiments": sealed_files,
        "oklab_continuity_delta_e00": delta_e00,
        "total_duration_flicks": total_flicks,
        "exr_source_mode": exr_seq.source_mode,
        "ingested_exr_frame_count": exr_seq.total_frames,
        "audio_source_mode": audio_source_mode,
        "ingested_wav_stem_count": ingested_wav_stem_count,
        "master_resolution": [master_w, master_h],
        "composed_10d_stages": composed_10d_stages,
        "cmaf_segment_count": cmaf_segment_count,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::story::audio_pipeline::{measure_bs1770_4_lufs_and_true_peak, write_wav_pcm24};
    use crate::story::breakdown_cube::AssetCategory;
    use crate::story::previs_gpu::build_holographic_v2_proxy_10d;
    use crate::story::project::init_story_project;
    use crate::story::video_cmaf_muxer::parse_isobmff_boxes;
    use qualia_core_db::render::portal_load_10d::{decode_hmc_leaf_assembly, decode_load_10d};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_tmp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!(
            "synth_story_asm_{label}_{}_{nanos}",
            std::process::id()
        ))
    }

    fn write_previs_manifest(root: &Path, shot_ids: &[&str]) {
        let mut shots = Vec::with_capacity(shot_ids.len());
        for (i, sid) in shot_ids.iter().enumerate() {
            shots.push(PrevisShotGuideDescriptor {
                shot_id: (*sid).to_string(),
                scene_id: format!("scene_{:02}", i + 1),
                start_flick: (i as u64) * FLICKS_PER_SECOND * 2,
                duration_flicks: FLICKS_PER_SECOND * 2,
                channels: vec![
                    "Depth".into(),
                    "Normal".into(),
                    "OpticalFlow".into(),
                    "Pose".into(),
                    "Cryptomatte".into(),
                    "BeautyProxy".into(),
                ],
                sink0_beauty_format: "Rgba16Float".into(),
                shot_recipe_blake3: format!("{:064x}", i + 1),
                dirty_shot_sha256: format!("{:064x}", i + 1),
                guide_openexr_path: root
                    .join(format!("previs/guides/{sid}_aov6.exr"))
                    .to_string_lossy()
                    .to_string(),
                guide_pose_skl2_path: None,
                sanctuary_tainted_local_only: false,
            });
        }
        fs::create_dir_all(root.join("previs/guides")).unwrap();
        fs::write(
            root.join("previs/previs_manifest.json"),
            serde_json::to_vec_pretty(&json!({
                "schema": "synth.story-previs-manifest/v2",
                "shots": shots,
            }))
            .unwrap(),
        )
        .unwrap();
    }

    fn make_textured_aov6_exr(width: u32, height: u32, base_rgb: [f32; 3], base_depth: f32) -> Vec<u8> {
        let mut pixels = Vec::with_capacity((width * height) as usize);
        for y in 0..height {
            for x in 0..width {
                let u = (x as f32 + 0.5) / (width as f32);
                let v = (y as f32 + 0.5) / (height as f32);
                pixels.push(PrevisPixelGuide64::from_raw_aov(
                    [
                        (base_rgb[0] + 0.08 * u).max(0.01),
                        (base_rgb[1] + 0.06 * v).max(0.01),
                        (base_rgb[2] + 0.04 * (1.0 - u)).max(0.01),
                        1.0,
                    ],
                    base_depth + 2.5 * v,
                    [u - 0.5, v - 0.5, 1.0],
                    [0.01 * u, -0.01 * v],
                    1,
                    0.98,
                    101,
                    202,
                    false,
                ));
            }
        }
        encode_openexr2_aov6_guides(width, height, &pixels).unwrap()
    }

    fn setup_project_base(root: &Path, slug: &str) {
        init_story_project(&json!({
            "project_dir": root.to_string_lossy(),
            "slug": slug,
            "title": "Real EXR & 10D Assembly Verification",
            "fps": 24,
            "license_spdx": "CC-BY-NC-ND-4.0"
        }))
        .expect("init story project");
    }

    #[test]
    fn real_exr_ingestion_harmonizes_renders_and_composes_multi_stage_10d_hmc() {
        let tmp = unique_tmp_dir("real_renders_multi_10d");
        setup_project_base(&tmp, "real-exr-stage");
        write_previs_manifest(&tmp, &["shot_001", "shot_002"]);

        // Write real 64x36 rendered EXRs (not 32x32) with cross-shot color shift
        fs::create_dir_all(tmp.join("renders/shot_001")).unwrap();
        fs::create_dir_all(tmp.join("renders/shot_002")).unwrap();
        let exr_s1 = make_textured_aov6_exr(64, 36, [0.18, 0.22, 0.24], 3.0);
        let exr_s2 = make_textured_aov6_exr(64, 36, [0.34, 0.20, 0.14], 5.5);
        fs::write(tmp.join("renders/shot_001/frame_000.exr"), &exr_s1).unwrap();
        fs::write(tmp.join("renders/shot_002/frame_000.exr"), &exr_s2).unwrap();

        // Write two real multi-box Holographic 10D v2 scene stages into assets/locations/
        fs::create_dir_all(tmp.join("assets/locations")).unwrap();
        let stage1 = build_holographic_v2_proxy_10d(
            "assets/locations/creek_stage.10d",
            AssetCategory::LocationStage,
            "1111111111111111111111111111111111111111111111111111111111111111",
        )
        .unwrap();
        let stage2 = build_holographic_v2_proxy_10d(
            "assets/locations/ridge_stage.10d",
            AssetCategory::LocationStage,
            "2222222222222222222222222222222222222222222222222222222222222222",
        )
        .unwrap();
        fs::write(tmp.join("assets/locations/creek_stage.10d"), &stage1).unwrap();
        fs::write(tmp.join("assets/locations/ridge_stage.10d"), &stage2).unwrap();

        let res = assemble_story_master(&json!({ "project_dir": tmp.to_string_lossy() }))
            .expect("real EXR + multi-10d assemble succeeds");

        assert_eq!(res["gate_story_v3"], "passed");
        assert_eq!(res["exr_source_mode"], "renders");
        assert_eq!(res["ingested_exr_frame_count"], 2);
        assert_eq!(res["master_resolution"], json!([64, 36]));
        assert_eq!(res["composed_10d_stages"], 2);
        assert!(res["oklab_continuity_delta_e00"].as_f64().unwrap() < 1.2);

        // Verify exported master EXR uses real 64x36 resolution and preserves DepthZ
        let master_exr = fs::read(tmp.join("exports/real-exr-stage_master_hdr16f.exr")).unwrap();
        let dec_master = decode_openexr2_scanline_image(&master_exr).unwrap();
        assert_eq!((dec_master.width, dec_master.height), (64, 36));
        assert_eq!(dec_master.non_finite_count, 0);
        assert!(dec_master.depth_z.as_ref().unwrap().iter().any(|&z| z > 4.0));

        // Verify exported vertical 9:16 EXR is cropped from real master (20x36)
        let vert_exr = fs::read(tmp.join("exports/real-exr-stage_vertical_9x16.exr")).unwrap();
        let dec_vert = decode_openexr2_scanline_image(&vert_exr).unwrap();
        assert_eq!((dec_vert.width, dec_vert.height), (20, 36));
        assert_eq!(dec_vert.non_finite_count, 0);

        // Verify composed QBDL .hmc holds real two-tier AREF/IOVR/INST stage assembly (not 5-vertex pyramid!)
        let hmc_bytes = fs::read(tmp.join("exports/real-exr-stage_plenum.hmc")).unwrap();
        let reader = BundleReader::parse(&hmc_bytes).expect("parse composed HMC");
        assert!(reader.entry("assets/locations/creek_stage.10d").is_some());
        assert!(reader.entry("assets/locations/ridge_stage.10d").is_some());
        let admitted = admit_leaf_assembly(&reader, "geometry/story_stage.10d")
            .expect("admit composed multi-shot stage assembly");
        assert_eq!(admitted.len(), 2);
        let asm_mesh = decode_hmc_leaf_assembly(&reader, "geometry/story_stage.10d")
            .expect("decode composed stage leaf meshes");
        assert_eq!(asm_mesh.triangle_count, 72); // 36 + 36 from two LocationStages
        let stage_proxy = decode_load_10d(reader.get("geometry/story_stage.10d").unwrap()).unwrap();
        assert_ne!(stage_proxy.vertex_count, 5);

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn previs_guides_fallback_ingests_real_aov6_exrs_when_renders_empty() {
        let tmp = unique_tmp_dir("guides_fallback");
        setup_project_base(&tmp, "guides-fallback");
        write_previs_manifest(&tmp, &["shot_001"]);

        // Empty renders/, real 48x28 AOV6 guide EXR in previs/guides/
        let guide_exr = make_textured_aov6_exr(48, 28, [0.22, 0.24, 0.20], 6.0);
        fs::write(tmp.join("previs/guides/shot_001_aov6.exr"), &guide_exr).unwrap();

        // Single real 24-vertex stage in previs/
        let stage = build_holographic_v2_proxy_10d(
            "previs/shot_001_stage.10d",
            AssetCategory::LocationStage,
            "3333333333333333333333333333333333333333333333333333333333333333",
        )
        .unwrap();
        fs::write(tmp.join("previs/shot_001_stage.10d"), &stage).unwrap();

        let res = assemble_story_master(&json!({ "project_dir": tmp.to_string_lossy() }))
            .expect("fallback to previs/guides/*_aov6.exr succeeds");
        assert_eq!(res["exr_source_mode"], "previs_guides_aov6");
        assert_eq!(res["master_resolution"], json!([48, 28]));

        let hmc_bytes = fs::read(tmp.join("exports/guides-fallback_plenum.hmc")).unwrap();
        let reader = BundleReader::parse(&hmc_bytes).unwrap();
        let loaded_stage = decode_load_10d(reader.get("geometry/story_stage.10d").unwrap()).unwrap();
        assert_eq!(loaded_stage.vertex_count, 24);
        assert_eq!(loaded_stage.triangle_count, 36);

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn non_finite_corrupt_and_missing_exr_fail_closed() {
        let tmp = unique_tmp_dir("exr_fail_closed");
        setup_project_base(&tmp, "exr-fail-closed");
        write_previs_manifest(&tmp, &["shot_001"]);
        fs::create_dir_all(tmp.join("assets/locations")).unwrap();
        let stage = build_holographic_v2_proxy_10d(
            "assets/locations/stage.10d",
            AssetCategory::LocationStage,
            "4444444444444444444444444444444444444444444444444444444444444444",
        )
        .unwrap();
        fs::write(tmp.join("assets/locations/stage.10d"), &stage).unwrap();

        // 1. Zero EXR frames in renders/ and previs/guides/ must fail closed
        let err_missing = assemble_story_master(&json!({ "project_dir": tmp.to_string_lossy() }))
            .expect_err("zero EXR frames must fail closed");
        assert!(err_missing.contains("OpenEXR"));

        // 2. Corrupt non-EXR bytes must fail closed
        fs::create_dir_all(tmp.join("renders/shot_001")).unwrap();
        fs::write(tmp.join("renders/shot_001/frame_000.exr"), b"NOT_AN_EXR").unwrap();
        let err_corrupt = assemble_story_master(&json!({ "project_dir": tmp.to_string_lossy() }))
            .expect_err("corrupt EXR must fail closed");
        assert!(err_corrupt.contains("corrupt OpenEXR"));

        // 3. NaN in beauty RGBA pixel must fail closed
        let mut px_nan = vec![
            PrevisPixelGuide64::from_raw_aov(
                [0.2, 0.2, 0.2, 1.0],
                3.0,
                [0.0, 0.0, 1.0],
                [0.0, 0.0],
                1,
                1.0,
                1,
                1,
                false,
            );
            16 * 16
        ];
        px_nan[5].beauty_proxy_rgba[1] = f32::NAN;
        let nan_exr = encode_openexr2_aov6_guides(16, 16, &px_nan).unwrap();
        fs::write(tmp.join("renders/shot_001/frame_000.exr"), &nan_exr).unwrap();
        let err_nan_rgb = assemble_story_master(&json!({ "project_dir": tmp.to_string_lossy() }))
            .expect_err("NaN RGBA pixel in EXR must fail closed");
        assert!(err_nan_rgb.contains("non-finite"));

        // 4. Inf in DepthZ auxiliary channel (with finite RGBA) must fail closed
        let mut px_depth_inf = vec![
            PrevisPixelGuide64::from_raw_aov(
                [0.2, 0.2, 0.2, 1.0],
                3.0,
                [0.0, 0.0, 1.0],
                [0.0, 0.0],
                1,
                1.0,
                1,
                1,
                false,
            );
            16 * 16
        ];
        px_depth_inf[8].depth_normal_octa[0] = f32::INFINITY;
        let depth_inf_exr = encode_openexr2_aov6_guides(16, 16, &px_depth_inf).unwrap();
        fs::write(tmp.join("renders/shot_001/frame_000.exr"), &depth_inf_exr).unwrap();
        let err_inf_depth = assemble_story_master(&json!({ "project_dir": tmp.to_string_lossy() }))
            .expect_err("Inf DepthZ pixel in EXR must fail closed");
        assert!(err_inf_depth.contains("non-finite"));

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn zero_five_vertex_pyramid_fallback_fails_closed_without_real_10d_stages() {
        let tmp = unique_tmp_dir("no_pyramid_fallback");
        setup_project_base(&tmp, "no-pyramid");
        write_previs_manifest(&tmp, &["shot_001"]);

        fs::create_dir_all(tmp.join("renders/shot_001")).unwrap();
        let clean_exr = make_textured_aov6_exr(32, 24, [0.20, 0.22, 0.24], 4.0);
        fs::write(tmp.join("renders/shot_001/frame_000.exr"), &clean_exr).unwrap();

        // No .10d files in assets/ or previs/ and no breakdown scenes: MUST fail closed (never fabricate 5-vertex pyramid)
        let err = assemble_story_master(&json!({ "project_dir": tmp.to_string_lossy() }))
            .expect_err("missing .10d stage must fail closed with zero 5-vertex pyramid fallback");
        assert!(err.contains("zero real `.10d` scene stages"));
        assert!(!tmp.join("exports/no-pyramid_plenum.hmc").exists());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn real_wav_mastering_cmaf_abr_pdfx4_artwork_c2pa_jumbf_and_fail_closed_qc_work() {
        let tmp = unique_tmp_dir("full_round9_wiring");
        setup_project_base(&tmp, "round9-wiring");
        write_previs_manifest(&tmp, &["shot_001", "shot_002"]);

        fs::create_dir_all(tmp.join("renders/shot_001")).unwrap();
        fs::create_dir_all(tmp.join("renders/shot_002")).unwrap();
        let exr_s1 = make_textured_aov6_exr(64, 36, [0.18, 0.22, 0.24], 3.0);
        let exr_s2 = make_textured_aov6_exr(64, 36, [0.22, 0.21, 0.20], 4.5);
        fs::write(tmp.join("renders/shot_001/frame_000.exr"), &exr_s1).unwrap();
        fs::write(tmp.join("renders/shot_002/frame_000.exr"), &exr_s2).unwrap();

        fs::create_dir_all(tmp.join("assets/locations")).unwrap();
        let stage = build_holographic_v2_proxy_10d(
            "assets/locations/creek_stage.10d",
            AssetCategory::LocationStage,
            "5555555555555555555555555555555555555555555555555555555555555555",
        )
        .unwrap();
        fs::write(tmp.join("assets/locations/creek_stage.10d"), &stage).unwrap();

        // Real WAV stems in audio/: dialogue + music ducked under dialogue & mastered via BS.1770-4
        fs::create_dir_all(tmp.join("audio")).unwrap();
        let sr = 48_000u32;
        let frames = (sr as usize) * 2;
        let mut dlg_pcm = vec![0.0f32; frames * 2];
        let mut mus_pcm = vec![0.0f32; frames * 2];
        for f in 0..frames {
            let t = (f as f64) / f64::from(sr);
            let m = (core::f64::consts::TAU * 220.0 * t).sin() as f32 * 0.20;
            mus_pcm[f * 2] = m;
            mus_pcm[f * 2 + 1] = m;
            if f > sr as usize / 4 && f < (sr as usize * 3) / 2 {
                let d = (core::f64::consts::TAU * 360.0 * t).sin() as f32 * 0.30;
                dlg_pcm[f * 2] = d;
                dlg_pcm[f * 2 + 1] = d;
            }
        }
        let dlg_wav = write_wav_pcm24(&AudioBufferF32::new(sr, 2, dlg_pcm).unwrap()).unwrap();
        let mus_wav = write_wav_pcm24(&AudioBufferF32::new(sr, 2, mus_pcm).unwrap()).unwrap();
        fs::write(tmp.join("audio/shot_001_dialogue.wav"), &dlg_wav).unwrap();
        fs::write(tmp.join("audio/music_bed.wav"), &mus_wav).unwrap();

        // Fail-closed QC override guard: out-of-spec caller telemetry must NEVER be ignored or bypass
        let err_bad_lufs = assemble_story_master(&json!({
            "project_dir": tmp.to_string_lossy(),
            "integrated_lufs": -14.0
        }))
        .expect_err("out-of-spec caller integrated_lufs must fail closed");
        assert!(err_bad_lufs.contains("EBU R128"));

        let err_bad_dbtp = assemble_story_master(&json!({
            "project_dir": tmp.to_string_lossy(),
            "true_peak_dbtp": -0.2
        }))
        .expect_err("out-of-spec caller true_peak_dbtp must fail closed");
        assert!(err_bad_dbtp.contains("EBU R128"));

        // Unknown embodiment must fail closed instead of emitting stub JSON manifest
        let err_unknown_emb = assemble_story_master(&json!({
            "project_dir": tmp.to_string_lossy(),
            "embodiments": ["nonexistent_stub_embodiment"]
        }))
        .expect_err("unknown embodiment must fail closed");
        assert!(err_unknown_emb.contains("unsupported delivery embodiment"));

        // Full assembly
        let res = assemble_story_master(&json!({ "project_dir": tmp.to_string_lossy() }))
            .expect("full Round 9 assembly succeeds");
        assert_eq!(res["audio_source_mode"], "ingested_wav_stems");
        assert_eq!(res["ingested_wav_stem_count"], 2);
        assert!(res["cmaf_segment_count"].as_u64().unwrap() >= 2);

        // Verify mastered WAV & QAC v1 outputs exist and satisfy BS.1770-4 EBU R128
        let master_wav = fs::read(tmp.join("exports/master_audio.wav")).unwrap();
        let decoded_wav = read_wav_48khz_f32(&master_wav).unwrap();
        let meas = measure_bs1770_4_lufs_and_true_peak(&decoded_wav).unwrap();
        assert!((meas.integrated_lufs - (-23.0)).abs() <= 0.6);
        assert!(meas.true_peak_dbtp <= -1.0);
        let master_qac = fs::read(tmp.join("exports/master_audio.qac")).unwrap();
        assert_eq!(&master_qac[0..8], b"qac\0\0\0\0\0");

        // Verify real multi-variant ISO-BMFF CMAF init + segments + HLS v7 + DASH MPD
        let hdr_init = fs::read(tmp.join("exports/cmaf/av1_hdr10_pq/init.mp4")).unwrap();
        let hdr_seg1 = fs::read(tmp.join("exports/cmaf/av1_hdr10_pq/seg_0001.m4s")).unwrap();
        let sdr_init = fs::read(tmp.join("exports/cmaf/av1_sdr_bt709/init.mp4")).unwrap();
        let sdr_seg1 = fs::read(tmp.join("exports/cmaf/av1_sdr_bt709/seg_0001.m4s")).unwrap();
        let hdr_rep = validate_cmaf_init_and_media_segment(&hdr_init, &hdr_seg1).unwrap();
        let sdr_rep = validate_cmaf_init_and_media_segment(&sdr_init, &sdr_seg1).unwrap();
        assert_eq!(hdr_rep.init.width, 64);
        assert_eq!(hdr_rep.init.height, 36);
        assert!(hdr_rep.init.color.is_hdr10_pq());
        assert_eq!(sdr_rep.init.color.transfer_characteristics, 1);
        assert!(!parse_isobmff_boxes(&hdr_init).unwrap().is_empty());

        let m3u8 = fs::read_to_string(tmp.join("exports/cmaf/master.m3u8")).unwrap();
        assert!(m3u8.contains("VIDEO-RANGE=PQ"));
        assert!(m3u8.contains("VIDEO-RANGE=SDR"));
        assert!(m3u8.contains("variant_av1_hdr10_pq.m3u8"));
        let mpd = fs::read_to_string(tmp.join("exports/cmaf/manifest.mpd")).unwrap();
        assert!(mpd.contains("urn:mpeg:mpegB:cicp:TransferCharacteristics"));
        assert!(mpd.contains("SegmentTimeline"));

        // Verify PDF/X-4 embeds REAL 64x36 master_frames artwork (not empty &[] 128x72 fallback) + FOGRA39 ICC
        let pdf_bytes = fs::read(tmp.join("exports/round9-wiring_graphic_novel_pdfx4.pdf")).unwrap();
        assert!(pdf_bytes.starts_with(b"%PDF-1.6"));
        assert!(pdf_bytes.windows(b"/Width 64 /Height 36".len()).any(|w| w == b"/Width 64 /Height 36"));
        assert!(pdf_bytes.windows(b"/ColorSpace /DeviceCMYK".len()).any(|w| w == b"/ColorSpace /DeviceCMYK"));
        assert!(pdf_bytes.windows(b"/OutputConditionIdentifier (FOGRA39)".len()).any(|w| w == b"/OutputConditionIdentifier (FOGRA39)"));
        assert!(pdf_bytes.windows(4).any(|w| w == b"acsp"));

        // Verify binary C2PA 2.1 JUMBF store exists and passes QECP-87 cryptographic verification
        let jumbf_bytes = fs::read(tmp.join("exports/c2pa_provenance.jumbf")).unwrap();
        let master_exr = fs::read(tmp.join("exports/round9-wiring_master_hdr16f.exr")).unwrap();
        let verified = verify_c2pa_21_jumbf_store(&jumbf_bytes, Some(&master_exr), None)
            .expect("verify binary c2pa_provenance.jumbf against master EXR");
        assert_eq!(verified.c2pa_uuid, C2PA_JUMBF_UUID);

        let mut tampered_exr = master_exr.clone();
        tampered_exr[8] ^= 0xFF;
        assert!(verify_c2pa_21_jumbf_store(&jumbf_bytes, Some(&tampered_exr), None).is_err());

        // Verify monotonic QC gate resolver prevents caller overrides from weakening failing measurements
        let (f_no_weaken, l_no_weaken, d_no_weaken) = resolve_monotonic_qc_gates(
            4.5,
            Some(0.5),
            -16.5,
            Some(-23.0),
            -0.3,
            Some(-2.5),
        );
        assert_eq!(f_no_weaken, 4.5);
        assert_eq!(l_no_weaken, -16.5);
        assert_eq!(d_no_weaken, -0.3);

        let _ = fs::remove_dir_all(&tmp);
    }
}
