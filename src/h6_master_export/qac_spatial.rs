//! Arbitrary-channel `.qac` spatial audio master exporter supporting Higher-Order Ambisonics
//! (HOA orders `1..=N`, `(N+1)^2` exact ACN/SN3D spherical harmonics via associated Legendre
//! recurrence) and Wave Field Synthesis (WFS arbitrary speaker array count `M >= 2`),
//! full-spectrum `WavebandCoverageDescriptor`, time-interpolated procedural aero-acoustic
//! envelopes (zero static wind audio loops), atomic writes, and fail-closed verification.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

use qualia_core_db::bundle::{
    validate_waveband_descriptor, WavebandCoverageDescriptor, WavebandDomain,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use super::tile_plan::{
    atomic_write_bytes, sha256_hex, validate_non_zero_sha256_hex, validate_single_filename,
    verify_output_distinct_from_master,
};

/// Canonical 8-byte `.qac` v1 container magic (`qac\0\0\0\0\0`).
pub const QAC_SPATIAL_V1_MAGIC: [u8; 8] = *b"qac\0\0\0\0\0";
/// Spatial master wire version.
pub const QAC_SPATIAL_VERSION: u32 = 1;
/// Canonical schema identifier for `.qac` spatial master metadata.
pub const QAC_SPATIAL_METADATA_SCHEMA: &str = "qualia.qac.spatial-master/v1";
/// Mode tag for Higher-Order Ambisonics (ACN channel ordering, SN3D normalization).
pub const QAC_MODE_HOA_ACN_SN3D: u32 = 1;
/// Mode tag for Wave Field Synthesis arbitrary speaker array.
pub const QAC_MODE_WFS_ARRAY: u32 = 2;

/// Spatial rendering layout for `.qac` master export (zero hardcoded upper channel caps).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum QacSpatialLayout {
    /// Higher-Order Ambisonics: order `N >= 1`, yielding `(N + 1)^2` ACN/SN3D channels.
    HigherOrderAmbisonics { order: u32 },
    /// Wave Field Synthesis: arbitrary `M >= 2` speaker positions in 3D world meters.
    WaveFieldSynthesis { speaker_positions_m: Vec<[f32; 3]> },
}

impl QacSpatialLayout {
    /// Validate layout invariants and return `(mode_tag, channel_count)`.
    pub fn validate_and_channel_count(&self) -> Result<(u32, u32), String> {
        match self {
            Self::HigherOrderAmbisonics { order } => {
                if *order == 0 {
                    return Err("HOA Ambisonics order must be >= 1".into());
                }
                let n1 = order.checked_add(1).ok_or("HOA Ambisonics order overflow")?;
                let channels = n1
                    .checked_mul(n1)
                    .ok_or("HOA Ambisonics channel count (N+1)^2 overflow")?;
                Ok((QAC_MODE_HOA_ACN_SN3D, channels))
            }
            Self::WaveFieldSynthesis { speaker_positions_m } => {
                if speaker_positions_m.len() < 2 {
                    return Err("WFS speaker array requires at least 2 speakers (M >= 2)".into());
                }
                let count = u32::try_from(speaker_positions_m.len())
                    .map_err(|_| "WFS speaker count exceeds u32")?;
                for (idx, pos) in speaker_positions_m.iter().enumerate() {
                    if pos.iter().any(|v| !v.is_finite()) {
                        return Err(format!("WFS speaker {idx} has non-finite position"));
                    }
                    let r2 = pos[0] * pos[0] + pos[1] * pos[1] + pos[2] * pos[2];
                    if r2 <= 1e-8 {
                        return Err(format!(
                            "WFS speaker {idx} position is degenerate at listener origin"
                        ));
                    }
                }
                Ok((QAC_MODE_WFS_ARRAY, count))
            }
        }
    }
}

/// Procedural aero-acoustic energy envelope sample (never a pre-recorded static wind loop).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AeroAcousticEnvelopeSample {
    pub time_sec: f64,
    pub wind_speed_m_s: f32,
    pub turbulence_intensity: f32,
    pub strouhal_peak_hz: f32,
    pub broadband_energy_pa2: f32,
}

/// Request to synthesize and export an arbitrary-channel `.qac` spatial master.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QacSpatialExportRequest {
    pub master_sha256_hex: String,
    pub layout: QacSpatialLayout,
    pub sample_rate_hz: u32,
    pub frame_count: u32,
    pub source_direction: [f32; 3],
    pub waveband: WavebandCoverageDescriptor,
    pub aero_envelope: Vec<AeroAcousticEnvelopeSample>,
    /// Must remain `None`; static wind audio loops are explicitly forbidden.
    pub static_wind_loop_ref: Option<String>,
}

/// Canonical metadata header serialized inside the `.qac` spatial master container.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QacSpatialMetadata {
    pub schema: String,
    pub master_sha256_hex: String,
    pub layout: QacSpatialLayout,
    pub channel_convention: String,
    pub channel_count: u32,
    pub sample_rate_hz: u32,
    pub frame_count: u32,
    pub waveband: WavebandCoverageDescriptor,
    pub procedural_aero_acoustic_only: bool,
    pub pcm_sha256_hex: String,
}

/// Verified outcome of exporting a `.qac` spatial master.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QacSpatialExportReport {
    pub path: PathBuf,
    pub filename: String,
    pub channel_count: u32,
    pub frame_count: u32,
    pub sample_rate_hz: u32,
    pub container_sha256_hex: String,
    pub byte_len: u64,
    pub metadata: QacSpatialMetadata,
}

/// Generate a uniform horizontal circular ring of `speaker_count` WFS speakers at `radius_m`.
pub fn make_wfs_ring_speakers(speaker_count: u32, radius_m: f32) -> Result<Vec<[f32; 3]>, String> {
    if speaker_count < 2 {
        return Err("WFS speaker ring requires speaker_count >= 2".into());
    }
    if !radius_m.is_finite() || radius_m <= 0.01 {
        return Err("WFS ring radius_m must be finite and > 0.01 m".into());
    }
    let mut out = Vec::with_capacity(speaker_count as usize);
    for i in 0..speaker_count {
        let theta = (i as f64 / speaker_count as f64) * std::f64::consts::TAU;
        out.push([
            (theta.cos() as f32) * radius_m,
            0.0,
            (theta.sin() as f32) * radius_m,
        ]);
    }
    Ok(out)
}

/// Exact associated Legendre polynomial `P_l^m(x)` without Condon-Shortley phase
/// (Ambisonics ACN/SN3D convention), where `x = sin(el)` and `s = cos(el)`.
fn associated_legendre_sn3d(l: u32, m: u32, x: f64, s: f64) -> f64 {
    let mut p_mm = 1.0_f64;
    for i in 1..=m {
        p_mm *= f64::from(2 * i - 1) * s;
    }
    if l == m {
        return p_mm;
    }
    let mut p_prev2 = p_mm;
    let mut p_prev1 = f64::from(2 * m + 1) * x * p_mm;
    if l == m + 1 {
        return p_prev1;
    }
    for ll in (m + 2)..=l {
        let p_ll = (f64::from(2 * ll - 1) * x * p_prev1 - f64::from(ll + m - 1) * p_prev2)
            / f64::from(ll - m);
        p_prev2 = p_prev1;
        p_prev1 = p_ll;
    }
    p_prev1
}

/// Overflow-safe SN3D normalization factor `sqrt(2 * (l - m)! / (l + m)!)` for `m > 0`, `1.0` for `m == 0`.
fn sn3d_norm(l: u32, m: u32) -> f64 {
    if m == 0 {
        return 1.0;
    }
    let mut ratio = 1.0_f64;
    for j in (l - m + 1)..=(l + m) {
        ratio /= f64::from(j);
    }
    (2.0 * ratio).sqrt()
}

/// Compute exact Ambisonics ACN/SN3D spherical harmonic weights for arbitrary `order >= 1`
/// and unit direction `[x, y_up, z]`. `acn = 0` (`W`) is identically `1.0` at all elevations,
/// and `acn = 2` (`l = 1, m = 0`, `Z`) is `sin(el)`.
pub fn hoa_acn_sn3d_weights(order: u32, dir: [f32; 3]) -> Result<Vec<f32>, String> {
    let (_, channel_count) = QacSpatialLayout::HigherOrderAmbisonics { order }
        .validate_and_channel_count()?;
    if dir.iter().any(|v| !v.is_finite()) {
        return Err("HOA direction vector must be finite".into());
    }
    let norm = (f64::from(dir[0]).powi(2) + f64::from(dir[1]).powi(2) + f64::from(dir[2]).powi(2))
        .sqrt();
    if norm <= 1e-9 {
        return Err("HOA direction vector must be non-zero".into());
    }
    let ux = f64::from(dir[0]) / norm;
    let uy = (f64::from(dir[1]) / norm).clamp(-1.0, 1.0);
    let uz = f64::from(dir[2]) / norm;
    let az = uz.atan2(ux);
    let s = (1.0 - uy * uy).max(0.0).sqrt();

    let mut weights = Vec::with_capacity(channel_count as usize);
    for acn in 0..channel_count {
        let l = (acn as f64).sqrt().floor() as u32;
        let m_signed = (acn as i64) - i64::from(l) * i64::from(l) - i64::from(l);
        let m = m_signed.unsigned_abs() as u32;
        let p = associated_legendre_sn3d(l, m, uy, s);
        let n = sn3d_norm(l, m);
        let az_term = if m_signed == 0 {
            1.0
        } else if m_signed > 0 {
            (f64::from(m) * az).cos()
        } else {
            (f64::from(m) * az).sin()
        };
        weights.push((n * p * az_term) as f32);
    }
    Ok(weights)
}

fn sample_aero_envelope(
    envelope: &[AeroAcousticEnvelopeSample],
    t_sec: f64,
) -> AeroAcousticEnvelopeSample {
    if envelope.len() == 1 || t_sec <= envelope[0].time_sec {
        return envelope[0];
    }
    let last = envelope[envelope.len() - 1];
    if t_sec >= last.time_sec {
        return last;
    }
    let idx = envelope.partition_point(|s| s.time_sec < t_sec);
    let hi = envelope[idx];
    let lo = envelope[idx.saturating_sub(1)];
    let span = hi.time_sec - lo.time_sec;
    let alpha = if span > 1e-12 {
        ((t_sec - lo.time_sec) / span).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let lerp = |a: f32, b: f32| a + (b - a) * alpha;
    AeroAcousticEnvelopeSample {
        time_sec: t_sec,
        wind_speed_m_s: lerp(lo.wind_speed_m_s, hi.wind_speed_m_s),
        turbulence_intensity: lerp(lo.turbulence_intensity, hi.turbulence_intensity),
        strouhal_peak_hz: lerp(lo.strouhal_peak_hz, hi.strouhal_peak_hz),
        broadband_energy_pa2: lerp(lo.broadband_energy_pa2, hi.broadband_energy_pa2),
    }
}

fn validate_request(req: &QacSpatialExportRequest) -> Result<(u32, u32, [f32; 3]), String> {
    validate_non_zero_sha256_hex(&req.master_sha256_hex, "master_sha256_hex")?;
    if req.static_wind_loop_ref.is_some() {
        return Err(
            "Static wind audio loops are forbidden: H6-Master .qac requires procedural aero-acoustic envelopes"
                .into(),
        );
    }
    let (mode_tag, channel_count) = req.layout.validate_and_channel_count()?;
    if req.sample_rate_hz == 0 || req.frame_count == 0 {
        return Err("sample_rate_hz and frame_count must both be > 0".into());
    }
    if req.waveband.wave_domain != WavebandDomain::MechanicalAcousticQac {
        return Err("QAC spatial master waveband must use MechanicalAcousticQac domain".into());
    }
    validate_waveband_descriptor(&req.waveband)
        .map_err(|e| format!("Invalid QAC waveband descriptor: {e}"))?;
    if req.aero_envelope.is_empty() {
        return Err("QAC export requires at least one procedural AeroAcousticEnvelopeSample".into());
    }
    let mut prev_t = -1.0_f64;
    for (idx, s) in req.aero_envelope.iter().enumerate() {
        if !s.time_sec.is_finite()
            || s.time_sec < 0.0
            || !s.wind_speed_m_s.is_finite()
            || s.wind_speed_m_s < 0.0
            || !s.turbulence_intensity.is_finite()
            || s.turbulence_intensity < 0.0
            || !s.strouhal_peak_hz.is_finite()
            || s.strouhal_peak_hz < 0.0
            || !s.broadband_energy_pa2.is_finite()
            || s.broadband_energy_pa2 < 0.0
        {
            return Err(format!("Invalid AeroAcousticEnvelopeSample at index {idx}"));
        }
        if idx > 0 && s.time_sec < prev_t {
            return Err(format!(
                "AeroAcousticEnvelopeSample time_sec must be non-decreasing (index {idx}: {} < {prev_t})",
                s.time_sec
            ));
        }
        prev_t = s.time_sec;
    }
    if req.source_direction.iter().any(|v| !v.is_finite()) {
        return Err("source_direction must be finite".into());
    }
    let norm = (req.source_direction[0] * req.source_direction[0]
        + req.source_direction[1] * req.source_direction[1]
        + req.source_direction[2] * req.source_direction[2])
        .sqrt();
    if norm <= 1e-6 {
        return Err("source_direction must be non-zero".into());
    }
    let dir = [
        req.source_direction[0] / norm,
        req.source_direction[1] / norm,
        req.source_direction[2] / norm,
    ];
    Ok((mode_tag, channel_count, dir))
}

fn channel_weights(layout: &QacSpatialLayout, dir: [f32; 3]) -> Result<Vec<f32>, String> {
    match layout {
        QacSpatialLayout::HigherOrderAmbisonics { order } => hoa_acn_sn3d_weights(*order, dir),
        QacSpatialLayout::WaveFieldSynthesis { speaker_positions_m } => {
            let mut weights = Vec::with_capacity(speaker_positions_m.len());
            for pos in speaker_positions_m {
                let dist = (pos[0] * pos[0] + pos[1] * pos[1] + pos[2] * pos[2]).sqrt().max(1e-3);
                let align = (pos[0] * dir[0] + pos[1] * dir[1] + pos[2] * dir[2]) / dist;
                let cardioid = (0.5 * (1.0 + align)).max(0.0);
                weights.push(cardioid / dist.sqrt());
            }
            Ok(weights)
        }
    }
}

/// Synthesize and atomically write a deterministic arbitrary-channel `.qac` spatial master.
pub fn export_qac_spatial_master(
    req: &QacSpatialExportRequest,
    out_dir: &Path,
    filename: &str,
) -> Result<QacSpatialExportReport, String> {
    export_qac_spatial_master_isolated(req, out_dir, filename, None)
}

/// Same as [`export_qac_spatial_master`] with explicit Master path-isolation check prior to writes.
pub(crate) fn export_qac_spatial_master_isolated(
    req: &QacSpatialExportRequest,
    out_dir: &Path,
    filename: &str,
    master_path: Option<&Path>,
) -> Result<QacSpatialExportReport, String> {
    let safe_name = validate_single_filename(filename)?;
    let target_path = out_dir.join(safe_name);
    if let Some(mp) = master_path {
        verify_output_distinct_from_master(&target_path, mp)?;
    }
    let (mode_tag, channel_count, dir) = validate_request(req)?;
    let weights = channel_weights(&req.layout, dir)?;

    let total_samples = (req.frame_count as usize)
        .checked_mul(channel_count as usize)
        .ok_or("QAC PCM sample count overflow")?;
    let mut pcm_bytes = Vec::with_capacity(
        total_samples
            .checked_mul(4)
            .ok_or("QAC PCM byte size overflow")?,
    );
    for frame in 0..req.frame_count {
        let t = f64::from(frame) / f64::from(req.sample_rate_hz);
        let env = sample_aero_envelope(&req.aero_envelope, t);
        let amp = env.broadband_energy_pa2.sqrt() * (1.0 + 0.25 * env.turbulence_intensity);
        let carrier = (std::f64::consts::TAU * f64::from(env.strouhal_peak_hz) * t).sin() as f32;
        let mono = amp * carrier;
        for &w in &weights {
            pcm_bytes.extend_from_slice(&(mono * w).to_le_bytes());
        }
    }

    let channel_convention = match &req.layout {
        QacSpatialLayout::HigherOrderAmbisonics { order } => format!("HOA-Order-{order}-ACN-SN3D"),
        QacSpatialLayout::WaveFieldSynthesis { speaker_positions_m } => {
            format!("WFS-Array-{}ch", speaker_positions_m.len())
        }
    };
    let metadata = QacSpatialMetadata {
        schema: QAC_SPATIAL_METADATA_SCHEMA.to_string(),
        master_sha256_hex: req.master_sha256_hex.clone(),
        layout: req.layout.clone(),
        channel_convention,
        channel_count,
        sample_rate_hz: req.sample_rate_hz,
        frame_count: req.frame_count,
        waveband: req.waveband.clone(),
        procedural_aero_acoustic_only: true,
        pcm_sha256_hex: sha256_hex(&pcm_bytes),
    };
    let meta_json = serde_json::to_vec(&metadata)
        .map_err(|e| format!("Failed serializing QAC spatial metadata: {e}"))?;
    let meta_len = u32::try_from(meta_json.len())
        .map_err(|_| "QAC spatial metadata exceeds u32 length")?;

    let mut container = Vec::with_capacity(32 + meta_json.len() + pcm_bytes.len());
    container.extend_from_slice(&QAC_SPATIAL_V1_MAGIC);
    container.extend_from_slice(&QAC_SPATIAL_VERSION.to_le_bytes());
    container.extend_from_slice(&mode_tag.to_le_bytes());
    container.extend_from_slice(&channel_count.to_le_bytes());
    container.extend_from_slice(&req.sample_rate_hz.to_le_bytes());
    container.extend_from_slice(&req.frame_count.to_le_bytes());
    container.extend_from_slice(&meta_len.to_le_bytes());
    container.extend_from_slice(&meta_json);
    container.extend_from_slice(&pcm_bytes);

    atomic_write_bytes(&target_path, &container)?;
    Ok(QacSpatialExportReport {
        path: target_path,
        filename: safe_name.to_string(),
        channel_count,
        frame_count: req.frame_count,
        sample_rate_hz: req.sample_rate_hz,
        container_sha256_hex: sha256_hex(&container),
        byte_len: container.len() as u64,
        metadata,
    })
}

/// Fail-closed decoder & integrity verifier for a `.qac` spatial master container.
pub fn verify_qac_spatial_master(
    bytes: &[u8],
    expected_master_sha256: &str,
) -> Result<QacSpatialMetadata, String> {
    validate_non_zero_sha256_hex(expected_master_sha256, "expected_master_sha256")?;
    if bytes.len() < 32 || bytes[0..8] != QAC_SPATIAL_V1_MAGIC {
        return Err("Invalid .qac v1 magic header".into());
    }
    let version = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
    if version != QAC_SPATIAL_VERSION {
        return Err(format!("Unsupported .qac spatial version {version}"));
    }
    let mode_tag = u32::from_le_bytes(bytes[12..16].try_into().unwrap());
    let channel_count = u32::from_le_bytes(bytes[16..20].try_into().unwrap());
    let sample_rate_hz = u32::from_le_bytes(bytes[20..24].try_into().unwrap());
    let frame_count = u32::from_le_bytes(bytes[24..28].try_into().unwrap());
    if sample_rate_hz == 0 || frame_count == 0 {
        return Err("QAC header sample_rate_hz and frame_count must both be > 0".into());
    }
    let meta_len = u32::from_le_bytes(bytes[28..32].try_into().unwrap()) as usize;
    let meta_end = 32usize
        .checked_add(meta_len)
        .ok_or("QAC metadata length overflow")?;
    if meta_end > bytes.len() {
        return Err("Truncated .qac spatial metadata header".into());
    }
    let metadata: QacSpatialMetadata = serde_json::from_slice(&bytes[32..meta_end])
        .map_err(|e| format!("Malformed .qac spatial metadata JSON: {e}"))?;
    if metadata.schema != QAC_SPATIAL_METADATA_SCHEMA {
        return Err(format!(
            "Unsupported QAC spatial metadata schema '{}' (expected '{QAC_SPATIAL_METADATA_SCHEMA}')",
            metadata.schema
        ));
    }
    let (expected_mode, expected_channels) = metadata.layout.validate_and_channel_count()?;
    if mode_tag != expected_mode
        || channel_count != expected_channels
        || metadata.channel_count != expected_channels
    {
        return Err("QAC header mode/channel_count mismatches layout".into());
    }
    if metadata.sample_rate_hz != sample_rate_hz || metadata.frame_count != frame_count {
        return Err("QAC header sample_rate/frame_count mismatches metadata".into());
    }
    if !metadata.procedural_aero_acoustic_only {
        return Err("QAC spatial master must be procedural aero-acoustic only".into());
    }
    if metadata.master_sha256_hex != expected_master_sha256 {
        return Err("QAC spatial master_sha256_hex mismatches expected Master".into());
    }
    if metadata.waveband.wave_domain != WavebandDomain::MechanicalAcousticQac {
        return Err("QAC spatial master waveband must use MechanicalAcousticQac domain".into());
    }
    validate_waveband_descriptor(&metadata.waveband)
        .map_err(|e| format!("Invalid QAC waveband descriptor: {e}"))?;

    let expected_pcm_bytes = (frame_count as usize)
        .checked_mul(channel_count as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or("QAC expected PCM byte size overflow")?;
    let pcm_slice = &bytes[meta_end..];
    if pcm_slice.len() != expected_pcm_bytes {
        return Err(format!(
            "QAC PCM byte count mismatch: expected {expected_pcm_bytes}, got {}",
            pcm_slice.len()
        ));
    }
    if sha256_hex(pcm_slice) != metadata.pcm_sha256_hex {
        return Err("QAC PCM SHA-256 digest mismatch".into());
    }
    Ok(metadata)
}
