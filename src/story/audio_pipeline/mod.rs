// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Webizen AI Synth — Real Audio Production Pipeline (WP-R9-03):
//!
//! 1. Real RIFF/WAVE ingestion & encoding (`PCM 16-bit`, `PCM 24-bit`, `IEEE Float32`,
//!    `WAVE_FORMAT_EXTENSIBLE`, mono/stereo/multi-channel, Blackman-windowed sinc resampling to
//!    `48_000 Hz` canonical studio rate).
//! 2. QECP-87 (`Ed25519 + ML-DSA-87`) consent-gated offline TTS subprocess bridge (`piper`,
//!    `kokoro-cli`, `SYNTH_OFFLINE_TTS_BIN`) with fail-closed structured diagnostics when binaries or
//!    voice models are absent (zero synthetic tone substitution).
//! 3. Acoustic VAD (RMS energy + Zero-Crossing Rate) forced word alignment to exact integer flicks
//!    (`1 / 705_600_000 s`), emitting W3C SMIL 3.0 Media Overlays, W3C TTML 2 XML, and WebVTT.
//! 4. Spatial Audio Engine: Allen-Berkley 3D image-source Room Impulse Response (RIR) with Eyring
//!    diffuse reverberation tail, Uniformly Partitioned Overlap-Add (UPOLA) FFT convolution,
//!    1st-Order Ambisonics (SN3D B-format `W, X, Y, Z`) encoding, and binaural HRTF decoding with
//!    Woodworth ITD + frequency-dependent Brown-Duda / RBJ head-shadowing shelf filters + pinna
//!    elevation notch.
//! 5. Envelope-follower sidechain ducking and flick-exact (`14_700` flicks/sample at `48 kHz`)
//!    equal-power raised-cosine J/L-cut multitrack mixing.
//! 6. Exact ITU-R BS.1770-4 / EBU R128 K-weighted gated loudness (`-23.0 +/- 0.5 LUFS`) and 4x
//!    polyphase oversampled true-peak limiting (`<= -1.0 dBTP`), sealing canonical `.qac` v1
//!    (reusing `crate::story::qac_emf_hmc::encode_story_pcm_to_qac_v1`) alongside 24-bit and 16-bit WAV.
//!
//! Protects the moral and material interests of natural-person authors (UDHR Art. 27(2) /
//! ICESCR Art. 15(1)(c)) and enforces fail-closed human-dignity consent gates.

use qualia_core_db::story_bible::FLICKS_PER_SECOND;

mod ambisonics_hrtf;
mod bs1770_measure;
mod buffer_resample;
mod captions_smil_ttml;
mod ebu_r128_master;
mod flick_alignment;
mod jl_mixing;
mod offline_tts;
mod spatial_rir;
mod tts_consent;
mod wav_codec;

#[cfg(test)]
mod tests_spatial_master;
#[cfg(test)]
mod tests_wav_tts_align;

/// Canonical studio sample rate (`48 kHz`), an exact divisor of `705_600_000` flicks/s.
pub const CANONICAL_SAMPLE_RATE_HZ: u32 = 48_000;

/// Exact integer flicks per sample at `48_000 Hz` (`705_600_000 / 48_000 = 14_700`).
pub const FLICKS_PER_SAMPLE_48KHZ: u64 = FLICKS_PER_SECOND / (CANONICAL_SAMPLE_RATE_HZ as u64);

/// EBU R128 broadcast target integrated loudness (`-23.0 LUFS`).
pub const EBU_R128_TARGET_LUFS: f64 = -23.0;

/// EBU R128 compliant loudness tolerance (`+/- 0.5 LU`).
pub const EBU_R128_TOLERANCE_LU: f64 = 0.5;

/// EBU R128 maximum permitted true-peak ceiling (`-1.0 dBTP`).
pub const EBU_R128_MAX_TRUE_PEAK_DBTP: f64 = -1.0;

/// Nominal speed of sound in dry air at 20 deg C (`m/s`).
pub const DEFAULT_SPEED_OF_SOUND_M_S: f32 = 343.0;

/// Standard anthropometric spherical head radius (`m`).
pub const DEFAULT_HEAD_RADIUS_M: f32 = 0.0875;

pub use ambisonics_hrtf::{
    decode_foa_to_binaural_hrtf, encode_ambisonics_foa, encode_ambisonics_foa_multi,
    AmbisonicsFoaBuffer, SpatialSourceCoord,
};
pub use bs1770_measure::{measure_bs1770_4_lufs_and_true_peak, Bs1770Measurement};
pub use buffer_resample::AudioBufferF32;
pub use captions_smil_ttml::{emit_smil3_audio_overlay, emit_ttml2_and_webvtt};
pub use ebu_r128_master::{
    master_to_ebu_r128_and_qac_v1, MasteredAudioOutputs, MasteringConfig,
};
pub use flick_alignment::{
    align_transcript_to_audio_flicks, flicks_to_samples, flicks_to_samples_48khz,
    format_flicks_clock_hms_ms, samples_to_flicks_48khz, AlignedWordSpan,
};
pub use jl_mixing::{
    mix_multitrack_jl_cuts_with_ducking, sidechain_duck_stereo, AudioStemKind, AudioStemTrack,
    JlCutSpec, SidechainDuckConfig,
};
pub use offline_tts::synthesize_offline_tts_wav;
pub use spatial_rir::{convolve_rir, generate_room_impulse_response, RoomAcousticSpec};
pub use tts_consent::{
    verify_offline_tts_consent, OfflineTtsConsentSpec, OfflineTtsDiagnostic, OfflineTtsEngine,
    OfflineTtsRequest, OfflineTtsResult,
};
pub use wav_codec::{read_wav_48khz_f32, read_wav_f32, write_wav_f32, write_wav_pcm16, write_wav_pcm24};
