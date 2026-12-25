// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use std::env;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use super::tts_consent::{
    verify_offline_tts_consent, OfflineTtsDiagnostic, OfflineTtsEngine, OfflineTtsRequest,
    OfflineTtsResult,
};
use super::wav_codec::read_wav_f32;

fn find_executable_on_path(bin_name: &str) -> Option<PathBuf> {
    let p = Path::new(bin_name);
    if p.components().count() > 1 {
        return if p.is_file() {
            Some(p.to_path_buf())
        } else {
            None
        };
    }

    let path_env = env::var_os("PATH")?;
    let candidates: Vec<String> = if cfg!(windows) {
        if Path::new(bin_name).extension().is_some() {
            vec![bin_name.to_string()]
        } else {
            vec![
                bin_name.to_string(),
                format!("{bin_name}.exe"),
                format!("{bin_name}.cmd"),
                format!("{bin_name}.bat"),
            ]
        }
    } else {
        vec![bin_name.to_string()]
    };

    for dir in env::split_paths(&path_env) {
        for cand in &candidates {
            let full = dir.join(cand);
            if full.is_file() {
                return Some(full);
            }
        }
    }
    None
}

fn resolve_offline_tts_binary(req: &OfflineTtsRequest) -> (Option<(String, PathBuf)>, Vec<String>) {
    let mut searched = Vec::new();

    if let Some(explicit) = &req.binary_override {
        let s = explicit.to_string_lossy().to_string();
        searched.push(s.clone());
        if let Some(resolved) = find_executable_on_path(&s) {
            let engine = classify_binary_kind(&resolved);
            return (Some((engine, resolved)), searched);
        }
        return (None, searched);
    }

    let try_env = |searched: &mut Vec<String>| -> Option<(String, PathBuf)> {
        if let Ok(env_bin) = env::var("SYNTH_OFFLINE_TTS_BIN") {
            let trimmed = env_bin.trim();
            if !trimmed.is_empty() {
                searched.push(format!("env:SYNTH_OFFLINE_TTS_BIN={trimmed}"));
                if let Some(resolved) = find_executable_on_path(trimmed) {
                    let kind = classify_binary_kind(&resolved);
                    return Some((kind, resolved));
                }
            }
        } else {
            searched.push("env:SYNTH_OFFLINE_TTS_BIN(unset)".to_string());
        }
        None
    };

    match req.engine {
        OfflineTtsEngine::CustomEnvBin => {
            let found = try_env(&mut searched);
            (found, searched)
        }
        OfflineTtsEngine::Piper => {
            searched.push("piper".to_string());
            let found = find_executable_on_path("piper").map(|p| ("piper".to_string(), p));
            (found, searched)
        }
        OfflineTtsEngine::KokoroCli => {
            searched.push("kokoro-cli".to_string());
            let found =
                find_executable_on_path("kokoro-cli").map(|p| ("kokoro-cli".to_string(), p));
            (found, searched)
        }
        OfflineTtsEngine::Auto => {
            if let Some(found) = try_env(&mut searched) {
                return (Some(found), searched);
            }
            searched.push("piper".to_string());
            if let Some(p) = find_executable_on_path("piper") {
                return (Some(("piper".to_string(), p)), searched);
            }
            searched.push("kokoro-cli".to_string());
            if let Some(p) = find_executable_on_path("kokoro-cli") {
                return (Some(("kokoro-cli".to_string(), p)), searched);
            }
            (None, searched)
        }
    }
}

fn classify_binary_kind(path: &Path) -> String {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("custom")
        .to_ascii_lowercase();
    if stem.contains("piper") {
        "piper".to_string()
    } else if stem.contains("kokoro") {
        "kokoro-cli".to_string()
    } else {
        "custom-offline-tts".to_string()
    }
}

/// Invoke a verified local offline TTS subprocess (`piper`, `kokoro-cli`, or `SYNTH_OFFLINE_TTS_BIN`)
/// and return canonical `48 kHz` PCM audio. Fails closed when binary, voice model, or QECP-87 consent
/// is missing or invalid; NEVER synthesizes sine-wave placeholder dialogue.
pub fn synthesize_offline_tts_wav(
    req: &OfflineTtsRequest,
) -> Result<OfflineTtsResult, OfflineTtsDiagnostic> {
    let consent_verified = verify_offline_tts_consent(&req.consent)?;

    let model_str = req.model_path.to_string_lossy().to_string();
    let model_found = !req.model_path.as_os_str().is_empty() && req.model_path.is_file();

    if req.text.trim().is_empty() {
        return Err(OfflineTtsDiagnostic {
            code: "TTS_EMPTY_TRANSCRIPT".to_string(),
            engine_attempted: req.engine.as_str().to_string(),
            searched_binaries: Vec::new(),
            model_path: model_str,
            consent_verified,
            binary_found: false,
            model_found,
            message: "offline TTS request text must not be empty".to_string(),
        });
    }
    if !req.length_scale.is_finite() || !(0.25..=4.0).contains(&req.length_scale) {
        return Err(OfflineTtsDiagnostic {
            code: "TTS_INVALID_LENGTH_SCALE".to_string(),
            engine_attempted: req.engine.as_str().to_string(),
            searched_binaries: Vec::new(),
            model_path: model_str,
            consent_verified,
            binary_found: false,
            model_found,
            message: format!(
                "length_scale must be finite in [0.25, 4.0] (got {})",
                req.length_scale
            ),
        });
    }

    let (resolved_opt, searched) = resolve_offline_tts_binary(req);
    let Some((engine_kind, bin_path)) = resolved_opt else {
        return Err(OfflineTtsDiagnostic {
            code: if model_found {
                "TTS_BINARY_NOT_FOUND"
            } else {
                "TTS_BINARY_AND_MODEL_NOT_FOUND"
            }
            .to_string(),
            engine_attempted: req.engine.as_str().to_string(),
            searched_binaries: searched,
            model_path: model_str,
            consent_verified,
            binary_found: false,
            model_found,
            message: "no local offline TTS binary (`piper`, `kokoro-cli`, or `SYNTH_OFFLINE_TTS_BIN`) found; failing closed without placeholder synthesis".to_string(),
        });
    };

    if !model_found {
        return Err(OfflineTtsDiagnostic {
            code: "TTS_MODEL_NOT_FOUND".to_string(),
            engine_attempted: engine_kind,
            searched_binaries: searched,
            model_path: model_str,
            consent_verified,
            binary_found: true,
            model_found: false,
            message: format!(
                "explicit offline TTS voice model file `{}` does not exist",
                req.model_path.display()
            ),
        });
    }

    let (out_path, cleanup_temp) = match &req.output_wav_path {
        Some(p) => (p.clone(), false),
        None => {
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let tmp = env::temp_dir().join(format!(
                "synth_offline_tts_{}_{stamp}.wav",
                std::process::id()
            ));
            (tmp, true)
        }
    };

    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| OfflineTtsDiagnostic {
                code: "TTS_OUTPUT_DIR_CREATE_FAILED".to_string(),
                engine_attempted: engine_kind.clone(),
                searched_binaries: searched.clone(),
                model_path: model_str.clone(),
                consent_verified,
                binary_found: true,
                model_found: true,
                message: format!("failed to create output dir `{}`: {e}", parent.display()),
            })?;
        }
    }

    let mut cmd = Command::new(&bin_path);
    let use_stdin = match engine_kind.as_str() {
        "piper" => {
            cmd.arg("--model")
                .arg(&req.model_path)
                .arg("--output_file")
                .arg(&out_path)
                .arg("--length_scale")
                .arg(format!("{:.4}", req.length_scale));
            if let Some(spk) = &req.speaker_id {
                cmd.arg("--speaker").arg(spk);
            }
            true
        }
        "kokoro-cli" => {
            let speed = (1.0 / req.length_scale).clamp(0.25, 4.0);
            cmd.arg("--model")
                .arg(&req.model_path)
                .arg("--text")
                .arg(&req.text)
                .arg("--output")
                .arg(&out_path)
                .arg("--speed")
                .arg(format!("{speed:.4}"));
            if let Some(spk) = &req.speaker_id {
                cmd.arg("--voice").arg(spk);
            }
            false
        }
        _ => {
            cmd.arg("--model")
                .arg(&req.model_path)
                .arg("--output")
                .arg(&out_path)
                .arg("--length-scale")
                .arg(format!("{:.4}", req.length_scale));
            if let Some(spk) = &req.speaker_id {
                cmd.arg("--speaker").arg(spk);
            }
            true
        }
    };

    cmd.stdin(if use_stdin {
        Stdio::piped()
    } else {
        Stdio::null()
    })
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());

    let mut child = cmd.spawn().map_err(|e| OfflineTtsDiagnostic {
        code: "TTS_SUBPROCESS_SPAWN_FAILED".to_string(),
        engine_attempted: engine_kind.clone(),
        searched_binaries: searched.clone(),
        model_path: model_str.clone(),
        consent_verified,
        binary_found: true,
        model_found: true,
        message: format!("failed to spawn `{}`: {e}", bin_path.display()),
    })?;

    if use_stdin {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(req.text.as_bytes());
            let _ = stdin.write_all(b"\n");
        }
    }

    let output = child.wait_with_output().map_err(|e| OfflineTtsDiagnostic {
        code: "TTS_SUBPROCESS_WAIT_FAILED".to_string(),
        engine_attempted: engine_kind.clone(),
        searched_binaries: searched.clone(),
        model_path: model_str.clone(),
        consent_verified,
        binary_found: true,
        model_found: true,
        message: format!("offline TTS subprocess wait failed: {e}"),
    })?;

    if !output.status.success() {
        if cleanup_temp {
            let _ = fs::remove_file(&out_path);
        }
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(OfflineTtsDiagnostic {
            code: "TTS_SUBPROCESS_NONZERO_EXIT".to_string(),
            engine_attempted: engine_kind,
            searched_binaries: searched,
            model_path: model_str,
            consent_verified,
            binary_found: true,
            model_found: true,
            message: format!(
                "offline TTS exited with status {:?}: {}",
                output.status.code(),
                stderr.trim()
            ),
        });
    }

    let wav_bytes = fs::read(&out_path).map_err(|e| {
        if cleanup_temp {
            let _ = fs::remove_file(&out_path);
        }
        OfflineTtsDiagnostic {
            code: "TTS_OUTPUT_WAV_MISSING".to_string(),
            engine_attempted: engine_kind.clone(),
            searched_binaries: searched.clone(),
            model_path: model_str.clone(),
            consent_verified,
            binary_found: true,
            model_found: true,
            message: format!(
                "offline TTS succeeded but output WAV `{}` unreadable: {e}",
                out_path.display()
            ),
        }
    })?;
    if cleanup_temp {
        let _ = fs::remove_file(&out_path);
    }

    let wav_blake3_hex = blake3::hash(&wav_bytes).to_hex().to_string();
    let native_buf = read_wav_f32(&wav_bytes).map_err(|e| OfflineTtsDiagnostic {
        code: "TTS_OUTPUT_WAV_INVALID".to_string(),
        engine_attempted: engine_kind.clone(),
        searched_binaries: searched.clone(),
        model_path: model_str.clone(),
        consent_verified,
        binary_found: true,
        model_found: true,
        message: format!("offline TTS produced invalid RIFF/WAVE output: {e}"),
    })?;
    let native_sr = native_buf.sample_rate_hz;
    let audio_48khz = native_buf.resample_to_48khz().map_err(|e| OfflineTtsDiagnostic {
        code: "TTS_RESAMPLE_FAILED".to_string(),
        engine_attempted: engine_kind.clone(),
        searched_binaries: searched.clone(),
        model_path: model_str.clone(),
        consent_verified,
        binary_found: true,
        model_found: true,
        message: format!("failed to resample TTS output to 48 kHz: {e}"),
    })?;

    Ok(OfflineTtsResult {
        engine_used: engine_kind,
        binary_path: bin_path,
        model_path: req.model_path.clone(),
        consent_verified,
        native_sample_rate_hz: native_sr,
        audio_48khz,
        wav_blake3_hex,
    })
}
