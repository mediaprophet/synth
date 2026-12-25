// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::types::{
    ColabHardwareProfileV3, ColabV3ClientError, ColabV3Routine, HardwareRoutingDecisionV3,
};
use super::COLAB_V3_CANONICAL_ROUTINES;
use serde_json::Value;
use sha2::{Digest as _, Sha256};

pub(super) fn contains_sanctuary_taint_value(val: &Value) -> bool {
    match val {
        Value::String(s) => {
            let trimmed = s.trim();
            trimmed.eq_ignore_ascii_case("TaintedLocalOnly")
                || trimmed.eq_ignore_ascii_case("sanctuary:TaintedLocalOnly")
        }
        Value::Array(items) => items.iter().any(contains_sanctuary_taint_value),
        Value::Object(map) => map.iter().any(|(k, v)| {
            let key_is_taint_flag = k.eq_ignore_ascii_case("sanctuary_tainted_local_only")
                || k.eq_ignore_ascii_case("tainted_local_only")
                || k.eq_ignore_ascii_case("TaintedLocalOnly");
            (key_is_taint_flag && v.as_bool() == Some(true)) || contains_sanctuary_taint_value(v)
        }),
        _ => false,
    }
}

/// Fail-closed hardware routing validation for `synth.colab-wave/v3`.
pub fn validate_routine_against_hardware_profile_v3(
    routine: &str,
    profile: ColabHardwareProfileV3,
    params: Option<&Value>,
) -> Result<HardwareRoutingDecisionV3, ColabV3ClientError> {
    let trimmed_routine = routine.trim();
    if trimmed_routine.is_empty() {
        return Err(ColabV3ClientError::UnsupportedRoutine(
            "routine name must not be empty".into(),
        ));
    }

    if let Some(p) = params {
        if contains_sanctuary_taint_value(p) {
            return Err(ColabV3ClientError::SanctuaryTainted(format!(
                "refused `{trimmed_routine}`: Sphere::Selfhood `TaintedLocalOnly` payloads cannot egress to remote Colab hardware"
            )));
        }
    }

    let p = params;
    let require_cinema_80gb = p
        .and_then(|v| v.get("require_cinema_master_80gb"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let req_vulkan = p
        .and_then(|v| v.get("require_vulkan_ray_query"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let req_nvdiffrast = p
        .and_then(|v| v.get("require_nvdiffrast"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let req_ovoxel = p
        .and_then(|v| v.get("require_ovoxel"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let req_cuda = p
        .and_then(|v| v.get("require_cuda"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let min_vram_gib = p
        .and_then(|v| v.get("min_vram_gib"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let model_id = p
        .and_then(|v| v.get("model_id"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let exec_engine = p
        .and_then(|v| v.get("execution_engine"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let strata = p
        .and_then(|v| v.get("strata_layer"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let is_l6_quantum =
        strata.eq_ignore_ascii_case("L6QuantumPhysics") || strata.eq_ignore_ascii_case("L6");
    let is_openxla = exec_engine == "openxla"
        || exec_engine == "jax"
        || p.and_then(|v| v.get("tpu_xla_batch"))
            .and_then(Value::as_bool)
            .unwrap_or(false);

    if let Ok(story_routine) = ColabV3Routine::parse(trimmed_routine) {
        let needs_a2_80gb =
            require_cinema_80gb || min_vram_gib > 24 || model_id == "hunyuan_video_flf2v";
        let recommended = if needs_a2_80gb {
            ColabHardwareProfileV3::ProfileA2A100H100
        } else {
            ColabHardwareProfileV3::ProfileA1L4
        };

        return match profile {
            ColabHardwareProfileV3::ProfileCTpuJax => Err(ColabV3ClientError::HardwareRoutingRejected(format!(
                "refused `{}` onto `{}`: Google TPU OpenXLA/JAX does not support v3 story diffusion, CUDA, Vulkan RAY_QUERY, 3DGS, or .emf rendering",
                story_routine.as_str(),
                profile.as_str()
            ))),
            ColabHardwareProfileV3::ProfileBHighRamQ42 => Err(ColabV3ClientError::HardwareRoutingRejected(format!(
                "refused `{}` onto `{}`: ProfileBHighRamQ42 is reserved for CPU High-RAM .q42 compilation; v3 story waves require NVIDIA ProfileA1L4 or ProfileA2A100H100",
                story_routine.as_str(),
                profile.as_str()
            ))),
            ColabHardwareProfileV3::ProfileA1L4 => {
                if (exec_engine == "openxla" || exec_engine == "jax") && !req_cuda {
                    return Err(ColabV3ClientError::HardwareRoutingRejected(format!(
                        "refused OpenXLA/JAX execution_engine on `{}`",
                        profile.as_str()
                    )));
                }
                if needs_a2_80gb {
                    return Err(ColabV3ClientError::HardwareRoutingRejected(format!(
                        "refused `{}` onto `{}` (24 GiB VRAM): 80 GiB cinema master / `hunyuan_video_flf2v` / min_vram_gib={min_vram_gib} requires `{}`",
                        story_routine.as_str(),
                        profile.as_str(),
                        ColabHardwareProfileV3::ProfileA2A100H100.as_str()
                    )));
                }
                Ok(HardwareRoutingDecisionV3 {
                    routine: story_routine.as_str().to_owned(),
                    hardware_profile: profile,
                    recommended_profile: recommended,
                    anvil_tier: profile.anvil_profile_tag().to_owned(),
                    allowed: true,
                    warning: None,
                    reason: format!(
                        "Admitted {} ({}) on NVIDIA L4 24 GiB (Anvil H4 CUDA/Vulkan).",
                        story_routine.frs_requirement_id(),
                        story_routine.as_str()
                    ),
                })
            }
            ColabHardwareProfileV3::ProfileA2A100H100 => {
                if (exec_engine == "openxla" || exec_engine == "jax") && !req_cuda {
                    return Err(ColabV3ClientError::HardwareRoutingRejected(format!(
                        "refused OpenXLA/JAX execution_engine on `{}`",
                        profile.as_str()
                    )));
                }
                Ok(HardwareRoutingDecisionV3 {
                    routine: story_routine.as_str().to_owned(),
                    hardware_profile: profile,
                    recommended_profile: recommended,
                    anvil_tier: profile.anvil_profile_tag().to_owned(),
                    allowed: true,
                    warning: None,
                    reason: format!(
                        "Admitted {} ({}) on NVIDIA A100/H100 40-80 GiB (Anvil H5 CUDA/Tensor/Vulkan).",
                        story_routine.frs_requirement_id(),
                        story_routine.as_str()
                    ),
                })
            }
        };
    }

    // Companion non-story v2/v3 ontology & simulation routines across Profile B and Profile C
    match trimmed_routine {
        "ontology_compile_q42" | "ontology_factory_wave" => match profile {
            ColabHardwareProfileV3::ProfileCTpuJax => {
                Err(ColabV3ClientError::HardwareRoutingRejected(format!(
                    "refused `{trimmed_routine}` onto `{}`: massive .q42 compilation requires ProfileBHighRamQ42 (~83 GB System RAM + NVMe)",
                    profile.as_str()
                )))
            }
            ColabHardwareProfileV3::ProfileBHighRamQ42 => {
                if req_cuda || req_vulkan || req_nvdiffrast || req_ovoxel {
                    return Err(ColabV3ClientError::HardwareRoutingRejected(format!(
                        "refused GPU-flagged `{trimmed_routine}` onto `{}`",
                        profile.as_str()
                    )));
                }
                Ok(HardwareRoutingDecisionV3 {
                    routine: trimmed_routine.to_owned(),
                    hardware_profile: profile,
                    recommended_profile: ColabHardwareProfileV3::ProfileBHighRamQ42,
                    anvil_tier: profile.anvil_profile_tag().to_owned(),
                    allowed: true,
                    warning: None,
                    reason: "Optimal routing: ProfileBHighRamQ42 compiles .q42/.qar volumes without consuming GPU Compute Units.".into(),
                })
            }
            ColabHardwareProfileV3::ProfileA1L4 | ColabHardwareProfileV3::ProfileA2A100H100 => {
                Ok(HardwareRoutingDecisionV3 {
                    routine: trimmed_routine.to_owned(),
                    hardware_profile: profile,
                    recommended_profile: ColabHardwareProfileV3::ProfileBHighRamQ42,
                    anvil_tier: profile.anvil_profile_tag().to_owned(),
                    allowed: true,
                    warning: Some("Compute-Unit Advisory: ProfileBHighRamQ42 (~83 GB RAM) is recommended for .q42 ontology waves.".into()),
                    reason: "Admitted with Compute-Unit advisory on NVIDIA GPU profile.".into(),
                })
            }
        },
        "multiscale_sim_bake_wave" | "model_vault_p64_wave" => match profile {
            ColabHardwareProfileV3::ProfileCTpuJax => {
                if req_cuda || req_vulkan || req_nvdiffrast || req_ovoxel {
                    return Err(ColabV3ClientError::HardwareRoutingRejected(format!(
                        "refused CUDA/Vulkan/O-Voxel job `{trimmed_routine}` onto `{}`",
                        profile.as_str()
                    )));
                }
                if is_l6_quantum || is_openxla {
                    Ok(HardwareRoutingDecisionV3 {
                        routine: trimmed_routine.to_owned(),
                        hardware_profile: profile,
                        recommended_profile: ColabHardwareProfileV3::ProfileCTpuJax,
                        anvil_tier: profile.anvil_profile_tag().to_owned(),
                        allowed: true,
                        warning: None,
                        reason: "Admitted pure dense OpenXLA/JAX L6QuantumPhysics tensor contraction batch on TPU.".into(),
                    })
                } else {
                    Err(ColabV3ClientError::HardwareRoutingRejected(format!(
                        "refused `{trimmed_routine}` onto `{}`: TPU admits only explicit L6QuantumPhysics / OpenXLA/JAX dense batches",
                        profile.as_str()
                    )))
                }
            }
            ColabHardwareProfileV3::ProfileBHighRamQ42 => {
                if req_cuda || req_vulkan || req_nvdiffrast || req_ovoxel {
                    return Err(ColabV3ClientError::HardwareRoutingRejected(format!(
                        "refused GPU-required `{trimmed_routine}` onto `{}`",
                        profile.as_str()
                    )));
                }
                Ok(HardwareRoutingDecisionV3 {
                    routine: trimmed_routine.to_owned(),
                    hardware_profile: profile,
                    recommended_profile: ColabHardwareProfileV3::ProfileBHighRamQ42,
                    anvil_tier: profile.anvil_profile_tag().to_owned(),
                    allowed: true,
                    warning: None,
                    reason: "Admitted CPU/NVMe batch on ProfileBHighRamQ42.".into(),
                })
            }
            ColabHardwareProfileV3::ProfileA1L4 | ColabHardwareProfileV3::ProfileA2A100H100 => {
                if (exec_engine == "openxla" || exec_engine == "jax") && !req_cuda {
                    return Err(ColabV3ClientError::HardwareRoutingRejected(format!(
                        "refused OpenXLA-only `{trimmed_routine}` on `{}`; route to ProfileCTpuJax",
                        profile.as_str()
                    )));
                }
                Ok(HardwareRoutingDecisionV3 {
                    routine: trimmed_routine.to_owned(),
                    hardware_profile: profile,
                    recommended_profile: profile,
                    anvil_tier: profile.anvil_profile_tag().to_owned(),
                    allowed: true,
                    warning: None,
                    reason: "Admitted on NVIDIA GPU profile.".into(),
                })
            }
        },
        other => Err(ColabV3ClientError::UnsupportedRoutine(format!(
            "unsupported Colab Wave v3 routine `{other}`; expected one of: {}",
            COLAB_V3_CANONICAL_ROUTINES.join(", ")
        ))),
    }
}

/// Compute lowercase 64-char hex BLAKE3 digest of `bytes`.
pub fn compute_blake3_hex(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

/// Compute lowercase 64-char hex SHA-256 digest of `bytes`.
pub fn compute_sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// Validate a 64-character hex digest (BLAKE3 or SHA-256), failing closed against placeholder fills.
pub fn validate_blake3_hex_64(hex: &str, label: &str) -> Result<String, ColabV3ClientError> {
    let trimmed = hex.trim();
    if trimmed.len() != 64 || !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(ColabV3ClientError::InvalidDigest(format!(
            "{label} must be exactly 64 hexadecimal characters"
        )));
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("55aa004123") {
        return Err(ColabV3ClientError::InvalidDigest(format!(
            "{label} rejected: placeholder digest prefix `55aa004123`"
        )));
    }
    if lower.contains("0123456789abcdef0123456789abcdef") {
        return Err(ColabV3ClientError::InvalidDigest(format!(
            "{label} rejected: sequential placeholder substring"
        )));
    }
    for period in [1usize, 2, 4, 8, 16] {
        let unit = &lower[..period];
        if lower
            .as_bytes()
            .chunks_exact(period)
            .all(|chunk| chunk == unit.as_bytes())
        {
            return Err(ColabV3ClientError::InvalidDigest(format!(
                "{label} rejected: periodic placeholder pattern (period {period})"
            )));
        }
    }
    let zero_count = lower.bytes().filter(|&b| b == b'0').count();
    if zero_count >= 32 {
        return Err(ColabV3ClientError::InvalidDigest(format!(
            "{label} rejected: zero-padded placeholder digest ({zero_count}/64 zero nibbles)"
        )));
    }
    let mut seen = [false; 16];
    for b in lower.bytes() {
        let idx = match b {
            b'0'..=b'9' => (b - b'0') as usize,
            b'a'..=b'f' => (b - b'a' + 10) as usize,
            _ => unreachable!(),
        };
        seen[idx] = true;
    }
    let distinct = seen.iter().filter(|&&v| v).count();
    if distinct < 6 {
        return Err(ColabV3ClientError::InvalidDigest(format!(
            "{label} rejected: low-entropy placeholder digest ({distinct} distinct hex digits)"
        )));
    }
    if lower.matches("0123456789abcdef").count() >= 2
        || lower.matches("fedcba9876543210").count() >= 2
    {
        return Err(ColabV3ClientError::InvalidDigest(format!(
            "{label} rejected: sequential hex ramp placeholder digest"
        )));
    }
    Ok(lower)
}

pub(super) fn decode_hex_bytes(hex: &str, label: &str) -> Result<Vec<u8>, ColabV3ClientError> {
    let trimmed = hex.trim();
    if trimmed.is_empty()
        || trimmed.len() % 2 != 0
        || !trimmed.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(ColabV3ClientError::InvalidDigest(format!(
            "{label} must be a non-empty even-length hexadecimal string"
        )));
    }
    let mut out = Vec::with_capacity(trimmed.len() / 2);
    for i in (0..trimmed.len()).step_by(2) {
        let byte = u8::from_str_radix(&trimmed[i..i + 2], 16).map_err(|_| {
            ColabV3ClientError::InvalidDigest(format!("{label} contains invalid hex byte"))
        })?;
        out.push(byte);
    }
    Ok(out)
}
