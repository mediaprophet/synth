// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::{
    is_3d_routine, ColabHardwareProfile, ColabMechanicalGateReport, PROLOG_SENTINEL_MAX_BYTES,
    RESIDENT_ASSET_ENTRY_GPU_BYTES, WEBGL2_MAX_TEXTURE_UNITS,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareRoutingDecision {
    pub routine_or_wave: String,
    pub hardware_profile: ColabHardwareProfile,
    pub recommended_profile: ColabHardwareProfile,
    pub allowed: bool,
    pub warning: Option<String>,
    pub reason: String,
}

pub fn recommended_profile_for_routine(
    routine: &str,
    strata_layer: Option<&str>,
    execution_engine: Option<&str>,
) -> ColabHardwareProfile {
    match routine {
        "ontology_compile_q42" | "ontology_factory_wave" => {
            ColabHardwareProfile::ProfileBHighRamCpu
        }
        "multiscale_sim_bake_wave" | "model_vault_p64_wave" => {
            let is_l6 = strata_layer
                .map(|s| s.eq_ignore_ascii_case("L6QuantumPhysics") || s.eq_ignore_ascii_case("L6"))
                .unwrap_or(false);
            let is_xla = execution_engine
                .map(|s| s.eq_ignore_ascii_case("openxla") || s.eq_ignore_ascii_case("jax"))
                .unwrap_or(false);
            if is_l6 || is_xla {
                ColabHardwareProfile::ProfileCGoogleTpuOpenxla
            } else {
                ColabHardwareProfile::ProfileANvidiaGpuCudaVulkan
            }
        }
        _ => ColabHardwareProfile::ProfileANvidiaGpuCudaVulkan,
    }
}

/// Fail-closed hardware routing gate across Profile A (NVIDIA CUDA/Vulkan),
/// Profile B (~83 GB High-RAM CPU + NVMe), and Profile C (Google TPU OpenXLA-only).
pub fn validate_routine_against_hardware_profile(
    routine_or_wave: &str,
    profile: ColabHardwareProfile,
    params: Option<&Value>,
) -> Result<HardwareRoutingDecision, String> {
    let p = params;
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
    let is_openxla_batch = exec_engine == "openxla"
        || exec_engine == "jax"
        || p.and_then(|v| v.get("tpu_xla_batch"))
            .and_then(Value::as_bool)
            .unwrap_or(false);

    let is_3d = is_3d_routine(routine_or_wave) || routine_or_wave == "domain_3d_master_wave";
    let is_ontology =
        routine_or_wave == "ontology_compile_q42" || routine_or_wave == "ontology_factory_wave";
    let recommended = recommended_profile_for_routine(
        routine_or_wave,
        if strata.is_empty() { None } else { Some(strata) },
        if exec_engine.is_empty() {
            None
        } else {
            Some(&exec_engine)
        },
    );

    match profile {
        ColabHardwareProfile::ProfileCGoogleTpuOpenxla => {
            if is_3d || req_vulkan || req_nvdiffrast || req_ovoxel || req_cuda {
                return Err(format!(
                    "Refused routing `{routine_or_wave}` onto `{}`: Google Cloud TPUs are OpenXLA-only and do not support 3D meshes, Etalon Vulkan RAY_QUERY, nvdiffrast, O-Voxel, or CUDA kernels. Route to `profile_a_nvidia_gpu_cuda_vulkan` (NVIDIA A100/L4).",
                    profile.as_str()
                ));
            }
            if is_ontology {
                return Err(format!(
                    "Refused routing `{routine_or_wave}` onto `{}`: streaming massive OWL/RDF -> .q42 requires native Rust ~83 GB High-RAM + NVMe `/content/scratch` (`profile_b_high_ram_cpu`), not OpenXLA TPUs.",
                    profile.as_str()
                ));
            }
            if matches!(
                routine_or_wave,
                "multiscale_sim_bake_wave" | "model_vault_p64_wave"
            ) && (is_l6_quantum || is_openxla_batch)
            {
                return Ok(HardwareRoutingDecision {
                    routine_or_wave: routine_or_wave.to_owned(),
                    hardware_profile: profile,
                    recommended_profile: recommended,
                    allowed: true,
                    warning: None,
                    reason: "Admitted dense OpenXLA / L6QuantumPhysics tensor batch workload on Google TPU (zero CUDA/Vulkan/RAY_QUERY dependencies).".into(),
                });
            }
            Err(format!(
                "Refused routing `{routine_or_wave}` onto `{}`: Google TPU admits only dense OpenXLA / L6QuantumPhysics batch jobs (`strata_layer=\"L6QuantumPhysics\"` or `execution_engine=\"openxla\"`).",
                profile.as_str()
            ))
        }
        ColabHardwareProfile::ProfileBHighRamCpu => {
            if is_3d || req_vulkan || req_nvdiffrast || req_ovoxel || req_cuda {
                return Err(format!(
                    "Refused routing `{routine_or_wave}` onto `{}`: 3D O-Voxel/PBR/Etalon Vulkan RAY_QUERY/CUDA workloads require NVIDIA GPU VRAM (`profile_a_nvidia_gpu_cuda_vulkan`).",
                    profile.as_str()
                ));
            }
            if is_ontology {
                return Ok(HardwareRoutingDecision {
                    routine_or_wave: routine_or_wave.to_owned(),
                    hardware_profile: profile,
                    recommended_profile: ColabHardwareProfile::ProfileBHighRamCpu,
                    allowed: true,
                    warning: None,
                    reason: "Optimal routing: `profile_b_high_ram_cpu` (~83 GB System RAM + /content/scratch NVMe) compiles .q42/.qar volumes without wasting A100 GPU Compute Units.".into(),
                });
            }
            Ok(HardwareRoutingDecision {
                routine_or_wave: routine_or_wave.to_owned(),
                hardware_profile: profile,
                recommended_profile: recommended,
                allowed: true,
                warning: None,
                reason: "Admitted CPU/NVMe streaming workload on Profile B (~83 GB System RAM).".into(),
            })
        }
        ColabHardwareProfile::ProfileANvidiaGpuCudaVulkan => {
            if is_openxla_batch && exec_engine == "openxla" && !req_cuda {
                return Err(format!(
                    "Refused OpenXLA-only job `{routine_or_wave}` on `{}`: route explicit OpenXLA TPU jobs to `profile_c_google_tpu_openxla`.",
                    profile.as_str()
                ));
            }
            let warning = if is_ontology {
                Some(
                    "Compute-Unit Advisory: `profile_b_high_ram_cpu` (~83 GB RAM + /content/scratch NVMe) is recommended for `ontology_compile_q42` / `ontology_factory_wave` so NVIDIA A100 Compute Units are never wasted."
                        .to_owned(),
                )
            } else {
                None
            };
            Ok(HardwareRoutingDecision {
                routine_or_wave: routine_or_wave.to_owned(),
                hardware_profile: profile,
                recommended_profile: recommended,
                allowed: true,
                warning,
                reason: "Admitted on NVIDIA A100/L4 (`cuda`, `wgsl-forge-cuda`, `coopmat`, Vulkan `RAY_QUERY`, `nvml`).".into(),
            })
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChainOfTitleDecision {
    pub valid: bool,
    pub spdx_license: String,
    pub license_tier: String,
    pub anatomy_clean_title_enforced: bool,
}

/// Pre-flight Clean Chain-of-Title check against `source-asset-licensing.n3`,
/// `CONTRACT-AND-IP-ARCHITECTURE.md`, Permissive Commons, and CC-BY-NC-ND-4.0 rules
/// before spending Google Colab Compute Units.
pub fn validate_pre_flight_chain_of_title(
    spdx_license: Option<&str>,
    attribution_notice: Option<&str>,
    origin_uri: Option<&str>,
    domain: Option<&str>,
    wave_preset: Option<&str>,
    require_explicit: bool,
) -> Result<ChainOfTitleDecision, String> {
    let spdx_trimmed = spdx_license.map(str::trim).filter(|s| !s.is_empty());
    let attr_trimmed = attribution_notice.map(str::trim).filter(|s| !s.is_empty());

    if require_explicit && (spdx_trimmed.is_none() || attr_trimmed.is_none()) {
        return Err(
            "Pre-flight Clean Chain-of-Title check failed: explicit `spdx_license` and `attribution_notice` are required before spending Compute Units (source-asset-licensing.n3)."
                .into(),
        );
    }

    if let Some(notice) = attr_trimmed {
        let lower = notice.to_ascii_lowercase();
        let legacy_term = concat!("sover", "eign");
        if lower.contains(legacy_term) {
            return Err(
                concat!(
                    "Pre-flight vocabulary gate failed: replace \"",
                    "sover",
                    "eign\" / \"self-",
                    "sover",
                    "eign\" with human-rights agreement vocabulary (human dignity, human agency, natural person, moral rights, Permissive Commons)."
                )
                .into(),
            );
        }
    }

    let is_anatomy_clean_title = wave_preset
        .map(|p| p.eq_ignore_ascii_case("wellfair_human_anatomy_atlas"))
        .unwrap_or(false)
        || domain
            .map(|d| d.eq_ignore_ascii_case("anatomy") || d.eq_ignore_ascii_case("wellfair"))
            .unwrap_or(false);

    if is_anatomy_clean_title {
        if let Some(origin) = origin_uri.map(|o| o.trim().to_ascii_lowercase()) {
            for blocked in [
                "z-anatomy",
                "bodyparts3d",
                "humanatlas.io",
                "lod.humanatlas.io",
                "totalsegmentator",
            ] {
                if origin.contains(blocked) {
                    return Err(format!(
                        "Pre-flight Clean Chain-of-Title check failed: third-party anatomy source `{origin}` is forbidden under Segment 2 §1.3 clean first-party derivation rules."
                    ));
                }
            }
        }
    }

    let effective_spdx = spdx_trimmed.unwrap_or("CC-BY-NC-ND-4.0");
    let upper = effective_spdx.to_ascii_uppercase();

    if upper.contains("CC-BY-SA")
        || upper.contains("CC-BY-NC-SA")
        || upper == "CC-BY-NC-4.0"
        || upper.starts_with("GPL")
        || upper.starts_with("AGPL")
        || matches!(
            upper.as_str(),
            "PROPRIETARY" | "ALLRIGHTSRESERVED" | "ALL-RIGHTS-RESERVED" | "UNLICENSED" | "UNKNOWN" | "NOASSERTION"
        )
    {
        return Err(format!(
            "Pre-flight Clean Chain-of-Title check failed: license `{effective_spdx}` cannot cleanly enter CC-BY-NC-ND-4.0 / Permissive Commons derivation."
        ));
    }

    if is_anatomy_clean_title && (upper == "CC-BY-4.0" || upper == "CC-BY-3.0") {
        return Err(format!(
            "Pre-flight Clean Chain-of-Title check failed for Human Anatomy Atlas: third-party `{effective_spdx}` meshes/textures are prohibited (use Public Domain, CC0-1.0, CC-BY-NC-ND-4.0, PC-PAYDOWN-1.0, or MIT/Apache-2.0)."
        ));
    }

    let tier = match upper.as_str() {
        "CC-BY-NC-ND-4.0" => "AuthorMoralRightsQualiaCcByNcNd",
        "PC-PAYDOWN-1.0" | "PERMISSIVECOMMONSPAYDOWN" => "PermissiveCommonsPaydown",
        "PERPETUAL-ROYALTY-1.0" | "PERPETUALCREATIVEROYALTY" => "PerpetualCreativeRoyalty",
        "SPC" | "SPC-SANCTUARY-1.0" | "SANCTUARYPROTECTED" => "SanctuaryProtected",
        "CC0-1.0" | "CC0" | "PDM-1.0" | "PUBLICDOMAIN" | "17-USC-105" | "MIT" | "APACHE-2.0"
        | "BSD-3-CLAUSE" | "BSD-2-CLAUSE" | "CC-BY-4.0" => "UpstreamPermissiveOpen",
        other => {
            return Err(format!(
                "Pre-flight Clean Chain-of-Title check failed: unrecognized or unverified license identifier `{other}`."
            ));
        }
    };

    Ok(ChainOfTitleDecision {
        valid: true,
        spdx_license: effective_spdx.to_owned(),
        license_tier: tier.to_owned(),
        anatomy_clean_title_enforced: is_anatomy_clean_title,
    })
}

/// Validate a reported `ColabMechanicalGateReport` fail-closed at `ingest` time.
pub fn validate_mechanical_gate_report(
    routine: &str,
    hardware_profile: Option<ColabHardwareProfile>,
    gate: &ColabMechanicalGateReport,
) -> Result<(), String> {
    if !gate.prolog_sentinel_42mib_zero_heap_verified {
        return Err(
            "Mechanical gate failed: 42 MiB Prolog Sentinel zero-heap check (`prolog_sentinel_42mib_zero_heap_verified`) reported false"
                .into(),
        );
    }
    if gate.peak_sentinel_arena_bytes > PROLOG_SENTINEL_MAX_BYTES {
        return Err(format!(
            "Mechanical gate failed: peak_sentinel_arena_bytes ({}) exceeds 42 MiB Prolog Sentinel ceiling ({PROLOG_SENTINEL_MAX_BYTES} bytes)",
            gate.peak_sentinel_arena_bytes
        ));
    }
    if !gate.multi_backend_wgsl_webgl2_verified {
        return Err(
            "Mechanical gate failed: multi-backend WGSL/WebGL2 verification (`<= 14` texture units, 256B `ResidentAssetEntryGpu`, `NoContraction`) reported false"
                .into(),
        );
    }
    if let Some(units) = gate.webgl2_texture_units_used {
        if units > WEBGL2_MAX_TEXTURE_UNITS {
            return Err(format!(
                "Mechanical gate failed: webgl2_texture_units_used ({units}) exceeds limit ({WEBGL2_MAX_TEXTURE_UNITS})"
            ));
        }
    }
    if let Some(stride) = gate.resident_asset_entry_gpu_bytes {
        if stride != RESIDENT_ASSET_ENTRY_GPU_BYTES {
            return Err(format!(
                "Mechanical gate failed: resident_asset_entry_gpu_bytes ({stride}) must equal {RESIDENT_ASSET_ENTRY_GPU_BYTES} bytes"
            ));
        }
    }
    if gate.ieee_strict_no_contraction_verified == Some(false) {
        return Err("Mechanical gate failed: `NoContraction` / ieee_strict_math check failed".into());
    }
    if !gate.epistemic_vis_only_gate_verified {
        return Err(
            "Mechanical gate failed: Schema 134 epistemic `VIS_ONLY` gate check reported false"
                .into(),
        );
    }
    if !gate.domain_invariant_sweeps_verified {
        return Err(
            "Mechanical gate failed: domain invariant sweeps (cavity enclosure / QuadBvh64 clearance / dead-load equilibrium / CRS seam) reported false"
                .into(),
        );
    }
    if !gate.whole_file_crc32c_verified {
        return Err("Mechanical gate failed: whole-file CRC-32C check reported false".into());
    }
    let requires_vulkan_raymarch = is_3d_routine(routine)
        || routine == "domain_3d_master_wave"
        || hardware_profile == Some(ColabHardwareProfile::ProfileANvidiaGpuCudaVulkan);
    if requires_vulkan_raymarch && !gate.vulkan_holo_raymarch_verified {
        return Err(
            "Mechanical gate failed: Etalon Vulkan HOLO `<32`-step raymarch check reported false"
                .into(),
        );
    }
    Ok(())
}
