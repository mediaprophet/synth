// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use core::f64::consts::{PI, TAU};
use qualia_core_db::crypto::network::qecp::QecpSecretKey87;
use qualia_core_db::q_hash;
use qualia_core_db::story_bible::{
    SignedVoiceConsentVaultEntry, VoiceConsentGrant, CONSENT_SCOPE_VOICE_SYNTHESIS,
    FLICKS_PER_SECOND, SIGNED_VOICE_CONSENT_WIRE_LEN,
};
use std::env;
use std::fs;

use super::buffer_resample::AudioBufferF32;
use super::captions_smil_ttml::{emit_smil3_audio_overlay, emit_ttml2_and_webvtt};
use super::flick_alignment::align_transcript_to_audio_flicks;
use super::offline_tts::synthesize_offline_tts_wav;
use super::tts_consent::{OfflineTtsConsentSpec, OfflineTtsEngine, OfflineTtsRequest};
use super::wav_codec::{
    read_wav_48khz_f32, read_wav_f32, write_wav_f32, write_wav_pcm16, write_wav_pcm24,
};
use super::{CANONICAL_SAMPLE_RATE_HZ, FLICKS_PER_SAMPLE_48KHZ};

fn make_test_tone(sr: u32, ch: u16, dur_s: f64, freq_hz: f64, amp: f32) -> AudioBufferF32 {
    let frames = ((sr as f64) * dur_s).round() as usize;
    let mut samples = Vec::with_capacity(frames * usize::from(ch));
    for n in 0..frames {
        let t = (n as f64) / f64::from(sr);
        let s = (TAU * freq_hz * t).sin() as f32 * amp;
        for _ in 0..ch {
            samples.push(s);
        }
    }
    AudioBufferF32::new(sr, ch, samples).unwrap()
}

#[test]
fn wav_pcm16_pcm24_f32_roundtrip_resampling_and_corrupt_rejection() {
    let mono_src = AudioBufferF32::new(
        44_100,
        1,
        (0..101)
            .map(|i| ((i as f64 * 0.13).sin() * 0.75) as f32)
            .collect(),
    )
    .unwrap();

    let wav16 = write_wav_pcm16(&mono_src).unwrap();
    let dec16 = read_wav_f32(&wav16).unwrap();
    assert_eq!(dec16.sample_rate_hz, 44_100);
    assert_eq!(dec16.channels, 1);
    assert_eq!(dec16.frame_count(), 101);
    for (&a, &b) in mono_src.samples.iter().zip(dec16.samples.iter()) {
        assert!((a - b).abs() < 4.0e-5, "PCM16 roundtrip error: {a} vs {b}");
    }

    let wav24 = write_wav_pcm24(&mono_src).unwrap();
    assert_eq!(wav24.len() % 2, 0, "RIFF odd data chunk must be word-padded");
    let dec24 = read_wav_f32(&wav24).unwrap();
    assert_eq!(dec24.frame_count(), 101);
    for (&a, &b) in mono_src.samples.iter().zip(dec24.samples.iter()) {
        assert!((a - b).abs() < 2.5e-7, "PCM24 roundtrip error: {a} vs {b}");
    }

    let stereo_src = make_test_tone(48_000, 2, 0.05, 440.0, 0.5);
    let wav_f32 = write_wav_f32(&stereo_src).unwrap();
    let dec_f32 = read_wav_f32(&wav_f32).unwrap();
    assert_eq!(dec_f32.samples, stereo_src.samples);

    let resampled = read_wav_48khz_f32(&wav24).unwrap();
    assert_eq!(resampled.sample_rate_hz, 48_000);
    let expected_frames = ((101.0 * 48_000.0) / 44_100.0f64).round() as usize;
    assert_eq!(resampled.frame_count(), expected_frames);

    assert!(read_wav_f32(b"NOPE").is_err());
    assert!(read_wav_f32(&wav16[..wav16.len() - 7]).is_err(), "truncated data must fail");
    let mut bad_magic = wav16.clone();
    bad_magic[8..12].copy_from_slice(b"AVI ");
    assert!(read_wav_f32(&bad_magic).is_err());
    let mut bad_align = wav16.clone();
    bad_align[32..34].copy_from_slice(&99u16.to_le_bytes());
    assert!(read_wav_f32(&bad_align).is_err());
}

#[test]
fn offline_tts_fails_closed_on_missing_binary_and_enforces_qecp87_consent() {
    let tmp_dir = env::temp_dir().join(format!("synth_tts_test_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(&tmp_dir).unwrap();

    let model_path = tmp_dir.join("en_US-lessac-medium.onnx");
    fs::write(&model_path, b"model-placeholder-header-for-path-existence-check").unwrap();

    let req_no_consent = OfflineTtsRequest {
        text: "Riparian shade lowers summer stream temperature.".to_string(),
        engine: OfflineTtsEngine::Piper,
        model_path: model_path.clone(),
        binary_override: Some(tmp_dir.join("nonexistent_piper_bin")),
        speaker_id: None,
        length_scale: 1.0,
        output_wav_path: None,
        consent: OfflineTtsConsentSpec {
            depicts_living_natural_person: true,
            qecp87_consent_file: None,
            ..Default::default()
        },
    };
    let err_consent = synthesize_offline_tts_wav(&req_no_consent).unwrap_err();
    assert_eq!(err_consent.code, "TTS_CONSENT_REQUIRED");
    assert!(!err_consent.consent_verified);

    let seed = [0x42u8; 32];
    let (sk, _) = QecpSecretKey87::derive_from_master_seed(&seed, b"actor-voice");
    let now_unix = 1_800_000_000u64;
    let grant = VoiceConsentGrant {
        principal_did_hash: q_hash("did:q42:actor:narrator"),
        character_did_hash: q_hash("did:q42:actor:narrator"),
        project_did_hash: q_hash("did:q42:story:creek"),
        issued_at_unix: now_unix - 100,
        expires_at_unix: now_unix + 86_400,
        scope_flags: CONSENT_SCOPE_VOICE_SYNTHESIS,
        depicts_living_natural_person: true,
        typed_as_owl_thing_or_artifact: false,
        revoked: false,
        _pad: 0,
    };
    let signed = SignedVoiceConsentVaultEntry::sign_deterministic(&sk, grant).unwrap();
    let mut wire = [0u8; SIGNED_VOICE_CONSENT_WIRE_LEN];
    signed.encode_into(&mut wire);
    let qecp_path = tmp_dir.join("narrator.qecp");
    fs::write(&qecp_path, &wire).unwrap();

    let mut tampered_wire = wire;
    tampered_wire[100] ^= 0xFF;
    let tampered_path = tmp_dir.join("tampered.qecp");
    fs::write(&tampered_path, &tampered_wire).unwrap();
    let mut req_tampered = req_no_consent.clone();
    req_tampered.consent.qecp87_consent_file = Some(tampered_path);
    req_tampered.consent.verification_unix_override = Some(now_unix);
    let err_tampered = synthesize_offline_tts_wav(&req_tampered).unwrap_err();
    assert_eq!(err_tampered.code, "TTS_CONSENT_SIGNATURE_FAILED");

    let mut req_missing_bin = req_no_consent;
    req_missing_bin.consent.qecp87_consent_file = Some(qecp_path);
    req_missing_bin.consent.expected_project_did = Some("did:q42:story:creek".to_string());
    req_missing_bin.consent.expected_character_did = Some("did:q42:actor:narrator".to_string());
    req_missing_bin.consent.verification_unix_override = Some(now_unix);

    let err_bin = synthesize_offline_tts_wav(&req_missing_bin).unwrap_err();
    assert_eq!(err_bin.code, "TTS_BINARY_NOT_FOUND");
    assert!(err_bin.consent_verified);
    assert!(!err_bin.binary_found);
    assert!(err_bin.model_found);

    let _ = fs::remove_dir_all(&tmp_dir);
}

#[test]
fn forced_alignment_vad_segments_words_to_flicks_and_emits_smil_ttml_vtt() {
    let sr = CANONICAL_SAMPLE_RATE_HZ;
    let total_frames = (2.3 * f64::from(sr)) as usize;
    let mut mono = vec![0.0f32; total_frames];
    let bursts = [(0.20f64, 0.55f64), (0.95, 1.35), (1.70, 2.10)];
    for (idx, &(t0, t1)) in bursts.iter().enumerate() {
        let f0 = (t0 * f64::from(sr)) as usize;
        let f1 = (t1 * f64::from(sr)) as usize;
        for n in f0..f1 {
            let t = (n as f64) / f64::from(sr);
            let env = (PI * ((n - f0) as f64) / ((f1 - f0) as f64)).sin();
            let f_base = 140.0 + (idx as f64) * 35.0;
            let sig = 0.25 * (TAU * f_base * t).sin() + 0.12 * (TAU * 3.1 * f_base * t).sin();
            mono[n] = (env * sig) as f32;
        }
    }
    let buf = AudioBufferF32::new(sr, 1, mono).unwrap();
    let spans = align_transcript_to_audio_flicks("Riparian shade cools.", &buf, 0).unwrap();
    assert_eq!(spans.len(), 3);

    for (i, &(t0, t1)) in bursts.iter().enumerate() {
        let s_sec = (spans[i].start_flick as f64) / (FLICKS_PER_SECOND as f64);
        let e_sec = (spans[i].end_flick as f64) / (FLICKS_PER_SECOND as f64);
        assert!(
            (s_sec - t0).abs() < 0.08,
            "word {i} start {s_sec:.3}s should match burst start {t0:.3}s"
        );
        assert!(
            (e_sec - t1).abs() < 0.08,
            "word {i} end {e_sec:.3}s should match burst end {t1:.3}s"
        );
        assert!(spans[i].end_flick > spans[i].start_flick);
        assert_eq!(spans[i].start_flick % FLICKS_PER_SAMPLE_48KHZ, 0);
    }

    let smil =
        emit_smil3_audio_overlay("audio/dialogue.qac", "chapter1.xhtml", &spans, "seq_dlg").unwrap();
    assert!(smil.contains("<smil xmlns=\"http://www.w3.org/ns/SMIL\""));
    assert!(smil.contains("<seq id=\"seq_dlg\""));
    assert!(smil.contains("<par id=\"par_0001\">"));
    assert!(smil.contains("clipBegin="));

    let (ttml, vtt) = emit_ttml2_and_webvtt("Creek Story", "en-AU", 24, &spans, 4).unwrap();
    assert!(ttml.contains("xmlns=\"http://www.w3.org/ns/ttml\""));
    assert!(ttml.contains("<span begin="));
    assert!(ttml.contains("Riparian"));
    assert!(vtt.starts_with("WEBVTT - Creek Story"));
    assert!(vtt.contains("-->"));
    assert!(vtt.contains("cools."));

    let silence = AudioBufferF32::new(sr, 1, vec![0.0f32; 48_000]).unwrap();
    assert!(align_transcript_to_audio_flicks("Silent test", &silence, 0).is_err());
}
