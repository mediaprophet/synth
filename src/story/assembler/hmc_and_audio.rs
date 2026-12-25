// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::bundle::semantic_model::{
    hmc_entry_key_iri, open_semantic_model, SemanticModelBuilder, SEMANTIC_MODEL_KEY,
};
use qualia_core_db::bundle::{BundleReader, BundleWriter, BUNDLE_MAGIC};
use qualia_core_db::container_10d::{
    TypedFieldRecord, TypedPayloadResolver, FIELD_KIND_SYMBOLIC_RDF_CBOR_LD,
    MANIFOLD_IDENTITY_V2_MAX_FIELDS,
};
use qualia_core_db::render::portal_load_10d::admit_leaf_assembly;
use qualia_core_db::story_bible::{
    compile_concept_dag_to_q42_volume, compile_story_bible_to_q42_volume, ConceptDagCompilerNode,
    EpistemicTrack, StoryBibleVolumeSpec, StoryLicenseRegime, FLICKS_PER_SECOND,
};
use std::fs;
use std::path::Path;

use super::exr_io::collect_sorted_files_recursive_by_ext;
use super::stage_10d_compose::compose_multi_stage_10d_assembly;
use super::stage_10d_loader::LoadedStage10d;
use crate::story::audio_pipeline::{
    master_to_ebu_r128_and_qac_v1, mix_multitrack_jl_cuts_with_ducking, read_wav_48khz_f32,
    AudioBufferF32, AudioStemKind, AudioStemTrack, JlCutSpec, MasteredAudioOutputs,
    MasteringConfig, SidechainDuckConfig, CANONICAL_SAMPLE_RATE_HZ,
};
use crate::story::bible_and_script::ParsedSceneAst;
use crate::story::previs_and_burst::PrevisShotGuideDescriptor;

const MAX_HMC_ASSEMBLY_LEAVES: usize = 120;

pub(super) fn ensure_companion_q42_volumes(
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

pub(super) fn pack_composed_story_hmc(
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

pub(super) fn assemble_and_master_story_audio(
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
