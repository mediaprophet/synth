// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::http_helpers::now_epoch_secs;
use super::test_server::handle_loopback_http;
use super::*;
use etalon_render::studio_story::studio_previs::{
    encode_openexr2_aov6_guides, PrevisPixelGuide64,
};
use qualia_core_db::crypto::network::qecp::QecpSecretKey87;
use qualia_core_db::q_hash;
use qualia_core_db::story_bible::{
    SignedVoiceConsentVaultEntry, VoiceConsentGrant, CONSENT_SCOPE_EXTERNAL_BURST,
    CONSENT_SCOPE_LIKENESS_RENDER, CONSENT_SCOPE_VOICE_SYNTHESIS,
    SIGNED_VOICE_CONSENT_WIRE_LEN,
};
use std::collections::BTreeMap;
use std::fs;
use std::io::{ErrorKind, Read, Write as _};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(1);

pub(super) struct TempDirGuard(PathBuf);

impl TempDirGuard {
    pub(super) fn new(prefix: &str) -> Self {
        let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "synth-{prefix}-{}-{}-{seq}",
            std::process::id(),
            now_epoch_secs()
        ));
        fs::create_dir_all(&dir).expect("create temp test dir");
        Self(dir)
    }

    pub(super) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Render a real ray-traced analytical sphere into a 64x64 binary OpenEXR 2.0 6-AOV guide frame.
pub(super) fn render_analytical_sphere_exr(scene_index: u32, shot_index: u32) -> Vec<u8> {
    let width = 64u32;
    let height = 64u32;
    let mut pixels = Vec::with_capacity((width * height) as usize);
    let light_dir = [0.577_350_26_f32, 0.577_350_26, 0.577_350_26];
    let sphere_radius = 0.62_f32;
    let shift_x = (shot_index as f32 - 1.5) * 0.08;

    for y in 0..height {
        for x in 0..width {
            let u = ((x as f32) + 0.5) / (width as f32) * 2.0 - 1.0 - shift_x;
            let v = 1.0 - ((y as f32) + 0.5) / (height as f32) * 2.0;
            let r2 = u * u + v * v;
            let (beauty, depth, normal, motion, asset_id) = if r2 <= sphere_radius * sphere_radius
            {
                let nz = (sphere_radius * sphere_radius - r2).sqrt() / sphere_radius;
                let nx = u / sphere_radius;
                let ny = v / sphere_radius;
                let ndotl = (nx * light_dir[0] + ny * light_dir[1] + nz * light_dir[2]).max(0.05);
                let albedo = match shot_index {
                    1 => [0.82 * ndotl, 0.48 * ndotl, 0.24 * ndotl, 1.0],
                    _ => [0.22 * ndotl, 0.64 * ndotl, 0.78 * ndotl, 1.0],
                };
                let t_hit = 3.0 - sphere_radius * nz;
                (
                    albedo,
                    t_hit,
                    [nx, ny, nz],
                    [0.012 * nx, -0.008 * ny],
                    100 + shot_index,
                )
            } else {
                let sky_y = 0.5 * (v + 1.0);
                (
                    [
                        0.06 + 0.08 * sky_y,
                        0.09 + 0.11 * sky_y,
                        0.14 + 0.16 * sky_y,
                        1.0,
                    ],
                    40.0,
                    [0.0, 0.0, 1.0],
                    [0.0, 0.0],
                    scene_index,
                )
            };
            pixels.push(PrevisPixelGuide64::from_raw_aov(
                beauty,
                depth,
                normal,
                motion,
                shot_index,
                0.98,
                asset_id,
                200 + scene_index,
                false,
            ));
        }
    }
    encode_openexr2_aov6_guides(width, height, &pixels).expect("encode analytical OpenEXR")
}

pub(super) fn encode_hex_lower(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

pub(super) fn sign_living_actor_consent_hex(
    character_id: &str,
    project_did: &str,
    revoked: bool,
    expires_at_unix: u64,
    scope_flags: u32,
) -> (String, String) {
    let (sk, _) =
        QecpSecretKey87::derive_from_master_seed(&[0x5Au8; 32], character_id.as_bytes());
    let now_unix = now_epoch_secs();
    let grant = VoiceConsentGrant {
        principal_did_hash: q_hash(character_id),
        character_did_hash: q_hash(character_id),
        project_did_hash: q_hash(project_did),
        issued_at_unix: now_unix.saturating_sub(60),
        expires_at_unix,
        scope_flags,
        depicts_living_natural_person: true,
        typed_as_owl_thing_or_artifact: false,
        revoked,
        _pad: 0,
    };
    let signed = SignedVoiceConsentVaultEntry::sign_deterministic(&sk, grant)
        .expect("sign QECP-87 living-person consent");
    let mut wire = [0u8; SIGNED_VOICE_CONSENT_WIRE_LEN];
    signed.encode_into(&mut wire);
    (encode_hex_lower(&wire), compute_blake3_hex(&wire))
}

pub(super) fn build_real_two_shot_manifest(
    job_id: &str,
    routine: ColabV3Routine,
    profile: ColabHardwareProfileV3,
) -> ColabWaveV3Manifest {
    let exr1 = render_analytical_sphere_exr(1, 1);
    let exr2 = render_analytical_sphere_exr(1, 2);
    let guide1_b3 = compute_blake3_hex(&exr1);
    let guide2_b3 = compute_blake3_hex(&exr2);
    let project_did = "did:q42:story:cotter-creek-vol2";
    let (consent_wire_hex, consent_b3) = sign_living_actor_consent_hex(
        "Actor_001",
        project_did,
        false,
        now_epoch_secs().saturating_add(365 * 86_400),
        CONSENT_SCOPE_VOICE_SYNTHESIS
            | CONSENT_SCOPE_LIKENESS_RENDER
            | CONSENT_SCOPE_EXTERNAL_BURST,
    );

    let mut manifest = ColabWaveV3Manifest::new(
        job_id,
        project_did,
        routine,
        profile,
        "wan2_2_i2v_14b",
        "did:q42:person:timothy-charles-holborn",
        "CC-BY-NC-ND-4.0",
        "Copyright (c) 2026 Timothy Charles Holborn",
        vec![
            ShotSpecV3 {
                scene_index: 1,
                shot_index: 1,
                shot_id: "shot_01_001".into(),
                duration_flicks: COLAB_V3_FLICKS_PER_SECOND * 2,
                guide_blake3: guide1_b3,
                sanctuary_tainted_local_only: false,
                cryptomatte_actor_ids: vec!["Actor_001".into()],
                conditioning_channels: vec![
                    "Depth".into(),
                    "Normal".into(),
                    "OpticalFlow".into(),
                    "Pose".into(),
                    "Cryptomatte".into(),
                    "BeautyProxy".into(),
                ],
                prompt_ast_blake3: None,
            },
            ShotSpecV3 {
                scene_index: 1,
                shot_index: 2,
                shot_id: "shot_01_002".into(),
                duration_flicks: COLAB_V3_FLICKS_PER_SECOND * 3,
                guide_blake3: guide2_b3,
                sanctuary_tainted_local_only: false,
                cryptomatte_actor_ids: vec!["Actor_001".into()],
                conditioning_channels: vec![
                    "Depth".into(),
                    "Normal".into(),
                    "OpticalFlow".into(),
                    "Pose".into(),
                    "Cryptomatte".into(),
                    "BeautyProxy".into(),
                ],
                prompt_ast_blake3: None,
            },
        ],
    );
    manifest.characters.push(CharacterConsentGrantV3 {
        character_id: "Actor_001".into(),
        depicts_living_natural_person: true,
        qecp_ed25519_verified: true,
        qecp_ml_dsa_87_verified: true,
        revoked: false,
        qecp_bundle_blake3: Some(consent_b3),
        qecp_consent_wire_hex: Some(consent_wire_hex),
    });
    manifest
}

#[derive(Debug, Clone)]
pub(super) struct RecordedRequest {
    pub(super) method: String,
    pub(super) path: String,
    pub(super) auth_ok: bool,
}

pub(super) struct WorkerState {
    pub(super) expected_token: String,
    pub(super) preempt_on_submit: bool,
    pub(super) force_submit_status: Option<u16>,
    pub(super) tamper_artifact_name: Option<String>,
    pub(super) requests: Vec<RecordedRequest>,
    pub(super) jobs: BTreeMap<String, ColabWaveV3JobStatus>,
    pub(super) manifests: BTreeMap<String, ColabWaveV3Manifest>,
    pub(super) artifacts: BTreeMap<(String, String), Vec<u8>>,
}

pub(super) struct LoopbackServerGuard {
    pub(super) endpoint_url: String,
    pub(super) state: Arc<Mutex<WorkerState>>,
    shutdown: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl LoopbackServerGuard {
    pub(super) fn start(
        expected_token: &str,
        preempt_on_submit: bool,
        force_submit_status: Option<u16>,
        tamper_artifact_name: Option<&str>,
    ) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback TcpListener");
        listener
            .set_nonblocking(true)
            .expect("set_nonblocking on TcpListener");
        let port = listener.local_addr().expect("local_addr").port();
        let endpoint_url = format!("http://127.0.0.1:{port}");
        let state = Arc::new(Mutex::new(WorkerState {
            expected_token: expected_token.to_owned(),
            preempt_on_submit,
            force_submit_status,
            tamper_artifact_name: tamper_artifact_name.map(str::to_owned),
            requests: Vec::new(),
            jobs: BTreeMap::new(),
            manifests: BTreeMap::new(),
            artifacts: BTreeMap::new(),
        }));
        let shutdown = Arc::new(AtomicBool::new(false));
        let srv_state = Arc::clone(&state);
        let srv_shutdown = Arc::clone(&shutdown);

        let handle = thread::spawn(move || {
            while !srv_shutdown.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let _ = handle_loopback_http(stream, &srv_state);
                    }
                    Err(err) if err.kind() == ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(2));
                    }
                    Err(_) => break,
                }
            }
        });

        Self {
            endpoint_url,
            state,
            shutdown,
            handle: Some(handle),
        }
    }
}

impl Drop for LoopbackServerGuard {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

pub(super) fn read_http_request(
    stream: &mut TcpStream,
) -> Result<(String, String, BTreeMap<String, String>, Vec<u8>), String> {
    // Accepted sockets on some platforms inherit non-blocking mode from a non-blocking listener.
    stream
        .set_nonblocking(false)
        .map_err(|e| e.to_string())?;
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    let mut tmp = [0u8; 4096];
    let header_end = loop {
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos;
        }
        let n = stream.read(&mut tmp).map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("eof before HTTP headers".into());
        }
        buf.extend_from_slice(&tmp[..n]);
        if buf.len() > 256 * 1024 {
            return Err("request headers too large".into());
        }
    };

    let header_str = std::str::from_utf8(&buf[..header_end]).map_err(|e| e.to_string())?;
    let mut lines = header_str.split("\r\n");
    let req_line = lines.next().ok_or("missing request line")?;
    let mut parts = req_line.split_whitespace();
    let method = parts.next().ok_or("missing method")?.to_owned();
    let path = parts.next().ok_or("missing path")?.to_owned();

    let mut headers = BTreeMap::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
        }
    }

    let content_len = headers
        .get("content-length")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(0);
    let mut body = buf[header_end + 4..].to_vec();
    if body.len() < content_len {
        let missing = content_len - body.len();
        let mut rest = vec![0u8; missing];
        stream.read_exact(&mut rest).map_err(|e| e.to_string())?;
        body.extend_from_slice(&rest);
    } else if body.len() > content_len {
        body.truncate(content_len);
    }
    Ok((method, path, headers, body))
}

pub(super) fn write_http_response(
    stream: &mut TcpStream,
    status_line: &str,
    content_type: &str,
    body: &[u8],
) {
    let header = format!(
        "HTTP/1.1 {status_line}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}
