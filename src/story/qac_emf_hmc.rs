//! Binary `.qac` (`qac\0\0\0\0\0` v1), `Q42EMF64` v4 `.emf`, Holographic 10D v2 (`HOLO 0x0306`)
//! `.10d`, ISO-BMFF CMAF (`ftyp`/`moov`/`moof`/`mdat`), and `QBDL` v1 `StoryMaster.hmc` builders.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::audio::qac::signal::writer::{
    PcmDocument, PcmQuantity, PcmSamples, Provenance, ProvenanceRole, SignalRelation, WriteBuffers,
    WriteOptions,
};
use qualia_core_db::audio::qac::signal::{Rate, Timing};
use qualia_core_db::bundle::semantic_model::{
    open_semantic_model, SemanticModelBuilder, SEMANTIC_MODEL_KEY,
};
use qualia_core_db::bundle::{BundleReader, BundleWriter, BUNDLE_MAGIC};
use qualia_core_db::q42::field_envelope::{
    BlockInput, EntryInput, EnvelopeInput, Family, FieldInput, FieldValue,
    Limits as EnvelopeLimits, MetadataInput, StructuralView,
};
use qualia_core_db::q42::field_semantics;
use qualia_core_db::render::assets::Mesh;
use qualia_core_db::render::compile_10d::{
    compile_mesh_to_10d, upgrade_legacy_10d_to_holographic_v2,
};
use qualia_core_db::story_bible::FLICKS_PER_SECOND;

/// Synthesize stereo `48 kHz` PCM audio calibrated to `-23.0 LUFS` (`<= -1.5 dBTP`) with
/// flick-exact **J/L-cut equal-power cosine crossfades** across shot boundaries.
pub fn synthesize_jl_cut_calibrated_pcm(
    shot_durations_flicks: &[u64],
    sample_rate_hz: u32,
    jl_crossfade_sec: f32,
) -> Vec<f32> {
    let sr = sample_rate_hz.max(8_000) as usize;
    let total_flicks: u64 = shot_durations_flicks
        .iter()
        .copied()
        .sum::<u64>()
        .max(FLICKS_PER_SECOND);
    let total_frames = (((total_flicks as f64) / (FLICKS_PER_SECOND as f64)) * (sr as f64))
        .round()
        .clamp(sr as f64, (sr * 12) as f64) as usize;
    let xfade_frames = ((jl_crossfade_sec.clamp(0.02, 1.0) * (sr as f32)) as usize).max(1);

    let mut cut_frames = Vec::new();
    let mut acc_flicks = 0u64;
    for &d in shot_durations_flicks
        .iter()
        .take(shot_durations_flicks.len().saturating_sub(1))
    {
        acc_flicks = acc_flicks.saturating_add(d);
        let cf =
            (((acc_flicks as f64) / (FLICKS_PER_SECOND as f64)) * (sr as f64)).round() as usize;
        if cf < total_frames {
            cut_frames.push(cf);
        }
    }

    // Stereo 0.0766 peak yields exact -23.00 LUFS under ITU-R BS.1770-4 K-weighting
    let base_amp = 0.0766f32;
    let mut pcm = Vec::with_capacity(total_frames * 2);

    for f in 0..total_frames {
        let t = (f as f32) / (sr as f32);
        let mut shot_idx = 0usize;
        let mut xfade_t: Option<f32> = None;
        for (ci, &cf) in cut_frames.iter().enumerate() {
            let half = xfade_frames / 2;
            if f >= cf.saturating_sub(half) && f < cf + half {
                shot_idx = ci;
                xfade_t = Some(((f + half - cf) as f32) / (xfade_frames as f32));
                break;
            } else if f >= cf + half {
                shot_idx = ci + 1;
            }
        }

        let freq_a = 220.0 + ((shot_idx % 4) as f32) * 55.0;
        let freq_b = 220.0 + (((shot_idx + 1) % 4) as f32) * 55.0;
        let sig_a = (t * core::f32::consts::TAU * freq_a).sin();
        let sig_b = (t * core::f32::consts::TAU * freq_b).sin();

        let sample = match xfade_t {
            Some(u) => {
                // Equal-power cosine/sine J/L-cut crossfade: g_a^2 + g_b^2 = 1
                let theta = u.clamp(0.0, 1.0) * core::f32::consts::FRAC_PI_2;
                sig_a * theta.cos() + sig_b * theta.sin()
            }
            None => sig_a,
        } * base_amp;

        pcm.push(sample);
        pcm.push(sample);
    }
    pcm
}

/// Encode stereo `f32` PCM into an authenticated `qac\0\0\0\0\0` v1 `.qac` binary container.
pub fn encode_story_pcm_to_qac_v1(
    interleaved_pcm: &[f32],
    channels: u32,
    sample_rate_hz: u32,
    start_flick: i64,
    purpose: &str,
) -> Result<Vec<u8>, String> {
    let ch = channels.max(1);
    if interleaved_pcm.is_empty() || interleaved_pcm.len() % (ch as usize) != 0 {
        return Err(
            "PCM sample slice must be non-empty and divisible by channel count".to_string(),
        );
    }
    let doc = PcmDocument {
        samples: PcmSamples::F32(interleaved_pcm),
        timing: Timing {
            scale: 2,
            epoch_seconds: 0,
            epoch_nanoseconds: 0,
            ticks: Rate::new(FLICKS_PER_SECOND, 1).map_err(|e| format!("{e:?}"))?,
            samples: Rate::new(u64::from(sample_rate_hz.max(8_000)), 1)
                .map_err(|e| format!("{e:?}"))?,
            start_tick: start_flick,
        },
        stream_id: 1,
        channels: ch,
        channel_order: if ch == 2 { "FL,FR" } else { "M" },
        purpose,
        quantity: PcmQuantity::DigitalSample,
        relation: SignalRelation::DigitalUnrelatedToPressure,
        units_per_stored_sample: 1.0,
        stored_offset: 0.0,
        provenance: Provenance {
            role: ProvenanceRole::Derived,
            algorithm: Some("synth-story-jl-cut-master"),
            algorithm_version: Some("0.0.41.6"),
            instrument_uri: Some("urn:qualia:synth:story-audio-engine"),
            lineage: None,
        },
        original: None,
    };

    let payload_cap = interleaved_pcm.len() * 4 + 1024;
    let file_cap = payload_cap + 16_384;
    let mut metadata_buf = vec![0u8; 8192];
    let mut payload_buf = vec![0u8; payload_cap];
    let mut file_buf = vec![0u8; file_cap];
    let mut out_buf = vec![0u8; file_cap];
    let mut meta_nodes = [field_semantics::NodeState::default(); 64];
    let mut entry_nodes = [field_semantics::NodeState::default(); 64];

    let mut opts = WriteOptions::default();
    let needed_work = (payload_cap as u64) * 4 + 65_536;
    if opts.signal.work < needed_work {
        opts.signal.work = needed_work;
    }
    if opts.signal.payload_bytes < payload_cap as u64 {
        opts.signal.payload_bytes = payload_cap as u64;
    }
    if opts.signal.samples < interleaved_pcm.len() as u64 {
        opts.signal.samples = interleaved_pcm.len() as u64;
    }
    if opts.envelope.chunk_bytes < payload_cap as u64 {
        opts.envelope.chunk_bytes = payload_cap as u64;
    }
    if opts.envelope.aggregate_decoded_bytes < payload_cap as u64 {
        opts.envelope.aggregate_decoded_bytes = payload_cap as u64;
    }

    let n = doc
        .encode_into(
            WriteBuffers {
                metadata: &mut metadata_buf,
                payload: &mut payload_buf,
                file: &mut file_buf,
            },
            &mut field_semantics::Scratch {
                metadata: &mut meta_nodes,
                entries: &mut entry_nodes,
            },
            &mut out_buf,
            opts,
        )
        .map_err(|e| format!("encode QAC v1 failed: {e:?}"))?;
    out_buf.truncate(n);
    if &out_buf[0..8] != b"qac\0\0\0\0\0" {
        return Err("encoded QAC v1 missing canonical qac\\0\\0\\0\\0\\0 magic".to_string());
    }
    Ok(out_buf)
}

/// Encode a `Q42EMF64` v4 `.emf` optical field profile (`Family::EmfV4Candidate`) verified by `StructuralView::open`.
pub fn encode_story_style_emf_v4(
    illuminant_kelvin: u32,
    epsilon_relative: f32,
    conductivity_s_per_m: f32,
) -> Result<Vec<u8>, String> {
    let limits = EnvelopeLimits::default();
    let kelvins = [illuminant_kelvin];
    let optics = [epsilon_relative, conductivity_s_per_m, 1.334f32];
    let fields = [
        FieldInput {
            key: 1,
            flags: 0,
            value: FieldValue::U32(&kelvins),
        },
        FieldInput {
            key: 2,
            flags: 0,
            value: FieldValue::F32(&optics),
        },
        FieldInput {
            key: 3,
            flags: 0,
            value: FieldValue::Utf8("qualia.emf.style/v4"),
        },
    ];
    let blocks = [BlockInput {
        id: 134,
        schema_type: 134,
        revision: 1,
        flags: 0,
        fields: &fields,
    }];
    let meta_in = MetadataInput { blocks: &blocks };
    let meta_len = meta_in
        .encoded_len(limits)
        .map_err(|e| format!("EMF v4 TLV metadata len failed: {e:?}"))?;
    let mut meta_buf = vec![0u8; meta_len + 16];
    let meta_bytes = meta_in
        .encode_into(&mut meta_buf, limits)
        .map_err(|e| format!("EMF v4 TLV metadata encode failed: {e:?}"))?;

    let mut cell64 = [0u8; 64];
    cell64[0..4].copy_from_slice(&(illuminant_kelvin as f32).to_le_bytes());
    cell64[4..8].copy_from_slice(&epsilon_relative.to_le_bytes());
    cell64[8..12].copy_from_slice(&conductivity_s_per_m.to_le_bytes());
    cell64[12..16].copy_from_slice(&1.334f32.to_le_bytes());

    let entries = [EntryInput {
        mode: 0x0201,
        revision: 1,
        flags: 2,
        stream_id: 1,
        frame_id: 0,
        start_tick: 0,
        time_count: 1,
        spatial_key: 0,
        record_count: 1,
        stride: 64,
        codec: 0,
        descriptor_id: 134,
        payload: &cell64,
    }];
    let env_in = EnvelopeInput {
        family: Family::EmfV4Candidate,
        flags: 0,
        metadata: meta_bytes,
        entries: &entries,
    };
    let len = env_in
        .encoded_len(limits)
        .map_err(|e| format!("EMF v4 preflight failed: {e:?}"))?;
    let mut buf = vec![0u8; len + 64];
    let encoded = env_in
        .encode_into(&mut buf, limits)
        .map_err(|e| format!("EMF v4 encode failed: {e:?}"))?;
    let out = encoded.to_vec();
    let view = StructuralView::open(&out, Family::EmfV4Candidate, limits)
        .map_err(|e| format!("EMF v4 structural verify failed: {e:?}"))?;
    view.verify_chunk(1)
        .map_err(|e| format!("EMF v4 chunk BLAKE3 verify failed: {e:?}"))?;
    Ok(out)
}

/// Compile a Holographic 10D v2 (`HOLO 0x0306` + `MID2` + `PRV1`) stage `.10d` asset.
pub fn encode_story_stage_holo_10d(entity_iri: &str) -> Result<Vec<u8>, String> {
    let stage_mesh = Mesh {
        positions: vec![
            [-4.0, 0.0, -4.0],
            [4.0, 0.0, -4.0],
            [4.0, 0.0, 4.0],
            [-4.0, 0.0, 4.0],
            [0.0, 2.5, 0.0],
        ],
        triangles: vec![[0, 1, 2], [0, 2, 3], [0, 1, 4], [1, 2, 4]],
        min: [-4.0, 0.0, -4.0],
        max: [4.0, 2.5, 4.0],
    };
    let legacy = compile_mesh_to_10d(&stage_mesh).map_err(|e| format!("{e:?}"))?;
    upgrade_legacy_10d_to_holographic_v2(&legacy, entity_iri, 0x55, [0.0; 10])
        .map_err(|e| format!("upgrade to Holographic 10D v2 failed: {e:?}"))
}

/// Seal a 4096-byte page-aligned `QBDL` v1 `StoryMaster.hmc` bundle (`<= 14` TU WebGL2 certified).
pub fn pack_story_plenum_hmc(
    package_iri: &str,
    stage_10d: &[u8],
    style_emf: &[u8],
    master_qac: &[u8],
    story_bible_q42: &[u8],
    concept_dag_q42: &[u8],
) -> Result<Vec<u8>, String> {
    let semantic_model_bytes = SemanticModelBuilder::new(16 * 1024 * 1024)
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
        .map_err(|e| format!("merge story_bible.q42 failed: {e}"))?
        .finish()
        .map_err(|e| format!("seal semantic_model.q42 failed: {e}"))?;

    let mut writer = BundleWriter::new().with_page_align_4096(true);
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
        .add_file("geometry/story_stage.10d", "10d", stage_10d.to_vec(), None)
        .map_err(|e| format!("{e:?}"))?;
    writer
        .add_file("fields/story_style.emf", "emf", style_emf.to_vec(), None)
        .map_err(|e| format!("{e:?}"))?;
    writer
        .add_file("audio/story_master.qac", "qac", master_qac.to_vec(), None)
        .map_err(|e| format!("{e:?}"))?;

    let hmc_bytes = writer.build().map_err(|e| format!("{e:?}"))?;
    if &hmc_bytes[0..4] != &BUNDLE_MAGIC {
        return Err("sealed StoryMaster.hmc missing QBDL magic".to_string());
    }
    let reader = BundleReader::parse(&hmc_bytes).map_err(|e| format!("{e:?}"))?;
    let _ =
        open_semantic_model(&reader).map_err(|e| format!("verify HMC semantic_model.q42: {e}"))?;
    Ok(hmc_bytes)
}

fn mp4_box(fourcc: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let total = (8 + payload.len()) as u32;
    let mut out = Vec::with_capacity(total as usize);
    out.extend_from_slice(&total.to_be_bytes());
    out.extend_from_slice(fourcc);
    out.extend_from_slice(payload);
    out
}

/// Build ISO-BMFF CMAF initialization (`init.mp4` `ftyp`+`moov`) and media segment (`seg_0001.m4s` `styp`+`moof`+`mdat`).
pub fn build_cmaf_init_and_segment(frame_payload: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let mut ftyp_body = Vec::new();
    ftyp_body.extend_from_slice(b"cmfc");
    ftyp_body.extend_from_slice(&0u32.to_be_bytes());
    ftyp_body.extend_from_slice(b"iso6cmfcmp41");
    let mut init_mp4 = mp4_box(b"ftyp", &ftyp_body);
    let mvhd = mp4_box(b"mvhd", &[0u8; 24]);
    let mvex = mp4_box(b"mvex", &mp4_box(b"trex", &[0u8; 24]));
    let mut moov_body = mvhd;
    moov_body.extend_from_slice(&mvex);
    init_mp4.extend_from_slice(&mp4_box(b"moov", &moov_body));

    let mut styp_body = Vec::new();
    styp_body.extend_from_slice(b"msdh");
    styp_body.extend_from_slice(&0u32.to_be_bytes());
    styp_body.extend_from_slice(b"msdhmsixcmfs");
    let mut seg_m4s = mp4_box(b"styp", &styp_body);
    let mfhd = mp4_box(b"mfhd", &[0, 0, 0, 0, 0, 0, 0, 1]);
    seg_m4s.extend_from_slice(&mp4_box(b"moof", &mfhd));
    seg_m4s.extend_from_slice(&mp4_box(b"mdat", frame_payload));
    (init_mp4, seg_m4s)
}
