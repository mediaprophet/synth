// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
// Human-rights, human-dignity, human-agency, and Permissive Commons vocabulary exclusively.

//! CLI and MCP bridge for `WP-SOTA-20` read-only burst offload (`synth burst-offload` /
//! `synth_burst_offload`). Enforces fail-closed path isolation so derived caches and QECP-87
//! receipts can never equal, sit inside, or overwrite the immutable Master artifact.

use crate::burst_offload::dispatch::{ensure_distinct_from_master, receipt_path_for_derived_cache};
use crate::burst_offload::{
    decode_hex_32, derive_burst_worker_qecp_keypair, digests_equal_ct, dispatch_read_only_burst,
    encode_hex, is_zero_digest, sha256_file_streaming, verify_burst_derived_cache_on_disk,
    BurstBackendKind, BurstHardwareTier, BurstJobMode, BurstOffloadRequest, ColabBurstTier,
    CommonsMaturityTier, DeterministicLocalBurstExecutor, MaturityPreservationClaim,
    PcPaydownOdrlPolicy,
};
use qualia_mcp::authoring::AuthoringTool;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

use super::{ensure_no_overlap, opt_str_field, parse_json_object_file, require_str_field};

const DEFAULT_WORKER_DOMAIN: &str = "synth.burst-offload.worker.v1";
const DEFAULT_SIGNER_DID: &str = "did:qualia:burst-worker:local-reference";
const DEFAULT_MAX_OUTPUT_BYTES: u64 = 64 * 1024 * 1024;
const MAX_REQUEST_JSON_BYTES: u64 = 4 * 1024 * 1024;

pub const BURST_OFFLOAD_USAGE: &str = "\
Usage:
  synth burst-offload dispatch --request-json <FILE> [--worker-seed-hex <HEX64>] [--signer-did <DID>] [--worker-domain <DOMAIN>] [--derived-cache-dir <DIR>] [--receipt-out <FILE>]
  synth burst-offload dispatch --master <FILE> --out <FILE> --requester-tier <H0..H6> --target-tier <H0..H6> --mode <proof-render|high-res-dag-bake|cage-bake|spectral-exr-master> --backend <local-workstation|qdnf-peer|colab-a1|colab-a2> --endpoint <URI> [--tile-resolution <N>] [--max-cluster-triangles <N>] [--maturity <M0..M3>] [--derived-maturity <M0..M3>] [--human-steward-attested] [--max-output-bytes <N>] [--worker-seed-hex <HEX64>] [--signer-did <DID>] [--worker-domain <DOMAIN>] [--receipt-out <FILE>]
  synth burst-offload verify --master <FILE> --derived <FILE> --receipt <FILE> [--trusted-pk-seed-hex <HEX64>] [--worker-domain <DOMAIN>]
Environment: SYNTH_BURST_WORKER_SEED_HEX (64-hex worker seed when --worker-seed-hex is omitted).";

fn parse_hw_tier(raw: &str, label: &str) -> Result<BurstHardwareTier, String> {
    match raw.trim().to_ascii_uppercase().as_str() {
        "H0" => Ok(BurstHardwareTier::H0), "H1" => Ok(BurstHardwareTier::H1),
        "H2" => Ok(BurstHardwareTier::H2), "H3" => Ok(BurstHardwareTier::H3),
        "H4" => Ok(BurstHardwareTier::H4), "H5" => Ok(BurstHardwareTier::H5),
        "H6" => Ok(BurstHardwareTier::H6),
        other => Err(format!("Invalid {label} '{other}'. Expected H0..H6.")),
    }
}

fn parse_maturity_tier(raw: &str, label: &str) -> Result<CommonsMaturityTier, String> {
    match raw.trim().to_ascii_uppercase().as_str() {
        "M0" => Ok(CommonsMaturityTier::M0), "M1" => Ok(CommonsMaturityTier::M1),
        "M2" => Ok(CommonsMaturityTier::M2), "M3" => Ok(CommonsMaturityTier::M3),
        other => Err(format!("Invalid {label} '{other}'. Expected M0..M3.")),
    }
}

fn parse_non_zero_seed_hex(raw: &str, label: &str) -> Result<[u8; 32], String> {
    let seed = decode_hex_32(raw).map_err(|e| format!("Invalid {label}: {e}"))?;
    if is_zero_digest(&seed) { return Err(format!("{label} must not be all zeros")); }
    Ok(seed)
}

fn resolve_worker_seed(explicit: Option<&str>) -> Result<[u8; 32], String> {
    if let Some(hex) = explicit { return parse_non_zero_seed_hex(hex, "worker_seed_hex"); }
    match std::env::var("SYNTH_BURST_WORKER_SEED_HEX") {
        Ok(env_hex) if !env_hex.is_empty() => parse_non_zero_seed_hex(&env_hex, "SYNTH_BURST_WORKER_SEED_HEX"),
        _ => Err("Missing required worker_seed_hex (pass worker_seed_hex / --worker-seed-hex or set SYNTH_BURST_WORKER_SEED_HEX)".into()),
    }
}

fn verify_master_isolated_from(master: &Path, target: &Path, label: &str) -> Result<(), String> {
    ensure_no_overlap(master, target, "master_path", label)?;
    ensure_distinct_from_master(master, target)
        .map_err(|e| format!("Refusing overlapping {label} against master_path: {e}"))
}

fn write_atomic_copy_isolated(master: &Path, derived: &Path, dest: &Path, bytes: &[u8]) -> Result<(), String> {
    verify_master_isolated_from(master, dest, "receipt_path")?;
    ensure_no_overlap(derived, dest, "derived_cache_output_path", "receipt_path")?;
    if fs::symlink_metadata(dest).is_ok() {
        return Err(format!("Refusing to overwrite existing receipt_path '{}'", dest.display()));
    }
    if let Some(parent) = dest.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(|e| format!("Failed creating receipt dir '{}': {e}", parent.display()))?;
    }
    verify_master_isolated_from(master, dest, "receipt_path")?;
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(dest)
        .map_err(|e| format!("Refusing to overwrite receipt '{}': {e}", dest.display()))?;
    use std::io::Write;
    f.write_all(bytes)
        .and_then(|_| f.sync_all())
        .map_err(|e| format!("Failed writing receipt '{}': {e}", dest.display()))
}

fn parse_request_from_json(args: &Value) -> Result<BurstOffloadRequest, String> {
    let req_val = match (args.get("request"), args.get("request_path")) {
        (Some(inline), None) => inline.clone(),
        (None, Some(path_val)) => {
            let p = path_val.as_str().filter(|s| !s.trim().is_empty()).ok_or("request_path must be a non-empty string")?;
            parse_json_object_file(Path::new(p), MAX_REQUEST_JSON_BYTES, "request_path")?
        }
        (Some(_), Some(_)) => return Err("Provide either 'request' or 'request_path', not both".into()),
        (None, None) => return Err("Missing required 'request' object or 'request_path'".into()),
    };
    serde_json::from_value(req_val).map_err(|e| format!("Invalid BurstOffloadRequest JSON: {e}"))
}

fn execute_dispatch(
    request: BurstOffloadRequest,
    derived_cache_dir: Option<&Path>,
    custom_receipt_path: Option<&Path>,
    worker_seed_hex: Option<&str>,
    signer_did: &str,
    worker_domain: &str,
) -> Result<Value, String> {
    request.validate_contract().map_err(|e| format!("BurstOffloadRequest contract rejected: {e}"))?;
    if let Some(dir) = derived_cache_dir {
        verify_master_isolated_from(&request.master_path, dir, "derived_cache_dir")?;
    }
    verify_master_isolated_from(&request.master_path, &request.derived_cache_output_path, "derived_cache_output_path")?;
    let sidecar_receipt = receipt_path_for_derived_cache(&request.derived_cache_output_path);
    verify_master_isolated_from(&request.master_path, &sidecar_receipt, "receipt_path")?;
    if let Some(custom) = custom_receipt_path {
        verify_master_isolated_from(&request.master_path, custom, "receipt_path")?;
        ensure_no_overlap(&request.derived_cache_output_path, custom, "derived_cache_output_path", "receipt_path")?;
    }

    let (pre_master_sha, _) = sha256_file_streaming(&request.master_path)
        .map_err(|e| format!("Failed hashing master_path before dispatch: {e}"))?;
    let mut seed = resolve_worker_seed(worker_seed_hex)?;
    let (worker_sk, worker_pk) = derive_burst_worker_qecp_keypair(&seed, worker_domain.as_bytes());
    seed.fill(0);

    let outcome = dispatch_read_only_burst(&request, &DeterministicLocalBurstExecutor, &worker_sk, &worker_pk, signer_did)
        .map_err(|e| format!("Burst dispatch failed: {e}"))?;

    let final_receipt_path = match custom_receipt_path {
        Some(custom) if custom != outcome.receipt_path.as_path() => {
            let json_text = outcome.receipt.to_json_pretty().map_err(|e| format!("Receipt serialization failed: {e}"))?;
            write_atomic_copy_isolated(&request.master_path, &outcome.derived_cache_path, custom, json_text.as_bytes())?;
            verify_burst_derived_cache_on_disk(&request.master_path, &outcome.derived_cache_path, custom, Some(&worker_pk))
                .map_err(|e| format!("Copied QECP-87 receipt verification failed: {e}"))?;
            custom.to_path_buf()
        }
        _ => outcome.receipt_path.clone(),
    };

    let (post_master_sha, _) = sha256_file_streaming(&request.master_path)
        .map_err(|e| format!("Failed hashing master_path after dispatch: {e}"))?;
    if !(digests_equal_ct(&pre_master_sha, &post_master_sha) && digests_equal_ct(&pre_master_sha, &outcome.master_sha256)) {
        return Err("Master SHA-256 changed across burst dispatch".into());
    }
    Ok(json!({
        "status": "ok",
        "action": "dispatch",
        "pre_master_sha256_hex": encode_hex(&pre_master_sha),
        "post_master_sha256_hex": encode_hex(&post_master_sha),
        "master_unchanged": true,
        "derived_cache_path": outcome.derived_cache_path.display().to_string(),
        "derived_cache_sha256_hex": encode_hex(&outcome.derived_cache_sha256),
        "derived_cache_bytes_written": outcome.derived_cache_bytes_written,
        "sidecar_receipt_path": outcome.receipt_path.display().to_string(),
        "receipt_path": final_receipt_path.display().to_string(),
        "qecp_algorithm": outcome.receipt.qecp_algorithm,
        "qecp_verified": true,
        "trusted_pk_pinned": true,
        "signer_did": outcome.receipt.signer_did,
        "signer_qecp_fingerprint_hex": outcome.receipt.signer_qecp_fingerprint_hex,
        "receipt": outcome.receipt,
    }))
}

fn execute_verify(
    master_path: &Path,
    derived_cache_path: &Path,
    receipt_path: &Path,
    trusted_pk_seed_hex: Option<&str>,
    worker_domain: &str,
) -> Result<Value, String> {
    verify_master_isolated_from(master_path, derived_cache_path, "derived_cache_path")?;
    verify_master_isolated_from(master_path, receipt_path, "receipt_path")?;
    let trusted_pk = match trusted_pk_seed_hex {
        Some(hex) => {
            let mut seed = parse_non_zero_seed_hex(hex, "trusted_pk_seed_hex")?;
            let (_, pk) = derive_burst_worker_qecp_keypair(&seed, worker_domain.as_bytes());
            seed.fill(0);
            Some(pk)
        }
        None => None,
    };
    let receipt = verify_burst_derived_cache_on_disk(master_path, derived_cache_path, receipt_path, trusted_pk.as_ref())
        .map_err(|e| format!("Burst QECP-87 verification failed: {e}"))?;
    let (master_sha, _) = sha256_file_streaming(master_path).map_err(|e| format!("Failed hashing master_path: {e}"))?;
    let (derived_sha, derived_bytes) = sha256_file_streaming(derived_cache_path).map_err(|e| format!("Failed hashing derived_cache_path: {e}"))?;
    Ok(json!({
        "status": "ok",
        "action": "verify",
        "master_sha256_hex": encode_hex(&master_sha),
        "derived_cache_sha256_hex": encode_hex(&derived_sha),
        "derived_cache_bytes": derived_bytes,
        "qecp_algorithm": receipt.qecp_algorithm,
        "qecp_verified": true,
        "trusted_pk_pinned": trusted_pk.is_some(),
        "signer_did": receipt.signer_did,
        "signer_qecp_fingerprint_hex": receipt.signer_qecp_fingerprint_hex,
        "receipt": receipt,
    }))
}

pub fn burst_offload_tool() -> AuthoringTool {
    AuthoringTool {
        name: "synth_burst_offload".into(),
        description: "Dispatch or verify WP-SOTA-20 read-only burst offload jobs against an immutable .hmc/.10d Master with CNSA 2.0 QECP-87 (Ed25519+ML-DSA-87) derived-cache receipts and strict path isolation.".into(),
        input_schema: json!({
            "type": "object", "required": ["action"], "additionalProperties": false,
            "properties": {
                "action": {"type": "string", "enum": ["dispatch", "verify"]},
                "request": {"type": "object"},
                "request_path": {"type": "string", "maxLength": 4096},
                "derived_cache_dir": {"type": "string", "maxLength": 4096},
                "receipt_path": {"type": "string", "maxLength": 4096},
                "worker_seed_hex": {"type": "string", "pattern": "^[0-9a-fA-F]{64}$"},
                "worker_domain": {"type": "string", "maxLength": 256},
                "signer_did": {"type": "string", "maxLength": 512},
                "master_path": {"type": "string", "maxLength": 4096},
                "derived_cache_path": {"type": "string", "maxLength": 4096},
                "trusted_pk_seed_hex": {"type": "string", "pattern": "^[0-9a-fA-F]{64}$"}
            }
        }),
    }
}

pub fn dispatch_burst_offload_mcp(args: Value) -> Result<Value, String> {
    let obj = args
        .as_object()
        .ok_or("synth_burst_offload arguments must be a JSON object")?;
    const ALLOWED: &[&str] = &[
        "action", "request", "request_path", "derived_cache_dir", "receipt_path",
        "worker_seed_hex", "worker_domain", "signer_did", "master_path",
        "derived_cache_path", "trusted_pk_seed_hex",
    ];
    for key in obj.keys() {
        if !ALLOWED.contains(&key.as_str()) {
            return Err(format!("Unknown field '{key}' in synth_burst_offload request"));
        }
    }
    let action = require_str_field(&args, "action")?;
    let worker_domain = opt_str_field(&args, "worker_domain")?.unwrap_or(DEFAULT_WORKER_DOMAIN);
    match action {
        "dispatch" => execute_dispatch(
            parse_request_from_json(&args)?,
            opt_str_field(&args, "derived_cache_dir")?.map(PathBuf::from).as_deref(),
            opt_str_field(&args, "receipt_path")?.map(PathBuf::from).as_deref(),
            opt_str_field(&args, "worker_seed_hex")?,
            opt_str_field(&args, "signer_did")?.unwrap_or(DEFAULT_SIGNER_DID),
            worker_domain,
        ),
        "verify" => execute_verify(
            Path::new(require_str_field(&args, "master_path")?),
            Path::new(require_str_field(&args, "derived_cache_path")?),
            Path::new(require_str_field(&args, "receipt_path")?),
            opt_str_field(&args, "trusted_pk_seed_hex")?,
            worker_domain,
        ),
        other => Err(format!("Unknown synth_burst_offload action '{other}'. Expected 'dispatch' or 'verify'.")),
    }
}

fn next_flag_val<'a>(args: &'a [String], i: usize, flag: &str) -> Result<&'a str, String> {
    args.get(i + 1).map(String::as_str).filter(|v| !v.is_empty())
        .ok_or_else(|| format!("{flag} requires a non-empty value"))
}

struct CliDispatchSpec {
    request: BurstOffloadRequest,
    cache_dir: Option<PathBuf>,
    receipt_out: Option<PathBuf>,
    seed_hex: Option<String>,
    signer_did: String,
    worker_domain: String,
}

fn build_cli_request(args: &[String]) -> Result<CliDispatchSpec, String> {
    let (mut req_json, mut master, mut out, mut cache_dir, mut receipt_out) = (None, None, None, None, None);
    let (mut req_tier, mut tgt_tier, mut mode, mut backend, mut endpoint) = (None, None, None, None, None);
    let (mut tile_res, mut max_tris, mut max_bytes) = (1024u32, 128u32, DEFAULT_MAX_OUTPUT_BYTES);
    let (mut maturity, mut derived_maturity, mut attested) = (CommonsMaturityTier::M0, None, false);
    let (mut seed_hex, mut signer_did, mut worker_domain) = (None, DEFAULT_SIGNER_DID.to_string(), DEFAULT_WORKER_DOMAIN.to_string());

    let mut i = 0usize;
    while i < args.len() {
        let f = args[i].as_str();
        match f {
            "--request-json" => { req_json = Some(PathBuf::from(next_flag_val(args, i, f)?)); i += 2; }
            "--master" => { master = Some(PathBuf::from(next_flag_val(args, i, f)?)); i += 2; }
            "--out" => { out = Some(PathBuf::from(next_flag_val(args, i, f)?)); i += 2; }
            "--derived-cache-dir" => { cache_dir = Some(PathBuf::from(next_flag_val(args, i, f)?)); i += 2; }
            "--receipt-out" => { receipt_out = Some(PathBuf::from(next_flag_val(args, i, f)?)); i += 2; }
            "--requester-tier" => { req_tier = Some(parse_hw_tier(next_flag_val(args, i, f)?, f)?); i += 2; }
            "--target-tier" => { tgt_tier = Some(parse_hw_tier(next_flag_val(args, i, f)?, f)?); i += 2; }
            "--mode" => { mode = Some(next_flag_val(args, i, f)?.to_ascii_lowercase()); i += 2; }
            "--backend" => { backend = Some(next_flag_val(args, i, f)?.to_ascii_lowercase()); i += 2; }
            "--endpoint" => { endpoint = Some(next_flag_val(args, i, f)?.to_string()); i += 2; }
            "--tile-resolution" => { tile_res = next_flag_val(args, i, f)?.parse().map_err(|_| "Invalid --tile-resolution")?; i += 2; }
            "--max-cluster-triangles" => { max_tris = next_flag_val(args, i, f)?.parse().map_err(|_| "Invalid --max-cluster-triangles")?; i += 2; }
            "--max-output-bytes" => { max_bytes = next_flag_val(args, i, f)?.parse().map_err(|_| "Invalid --max-output-bytes")?; i += 2; }
            "--maturity" => { maturity = parse_maturity_tier(next_flag_val(args, i, f)?, f)?; i += 2; }
            "--derived-maturity" => { derived_maturity = Some(parse_maturity_tier(next_flag_val(args, i, f)?, f)?); i += 2; }
            "--human-steward-attested" => { attested = true; i += 1; }
            "--worker-seed-hex" => { seed_hex = Some(next_flag_val(args, i, f)?.to_string()); i += 2; }
            "--signer-did" => { signer_did = next_flag_val(args, i, f)?.to_string(); i += 2; }
            "--worker-domain" => { worker_domain = next_flag_val(args, i, f)?.to_string(); i += 2; }
            other => return Err(format!("Unknown `synth burst-offload dispatch` flag '{other}'.\n{BURST_OFFLOAD_USAGE}")),
        }
    }

    let request = if let Some(path) = req_json {
        let val = parse_json_object_file(&path, MAX_REQUEST_JSON_BYTES, "--request-json")?;
        serde_json::from_value(val).map_err(|e| format!("Invalid BurstOffloadRequest JSON: {e}"))?
    } else {
        let target_tier = tgt_tier.ok_or("Missing required --target-tier")?;
        let requester_tier = req_tier.ok_or("Missing required --requester-tier")?;
        let job = match mode.ok_or("Missing required --mode")?.as_str() {
            "proof-render" | "proof_render" => BurstJobMode::ProofRender { target_tier },
            "high-res-dag-bake" | "high_res_dag_bake" => BurstJobMode::HighResDagBake { target_tier, tile_resolution_px: tile_res },
            "cage-bake" | "cage_bake" => BurstJobMode::CageBake { target_tier, max_cluster_triangles: max_tris },
            "spectral-exr-master" | "spectral_exr_master" => BurstJobMode::SpectralExrMaster { target_tier },
            other => return Err(format!("Invalid --mode '{other}'")),
        };
        let ep = endpoint.ok_or("Missing required --endpoint")?;
        let backend_kind = match backend.ok_or("Missing required --backend")?.as_str() {
            "local-workstation" | "local_workstation" => BurstBackendKind::LocalWorkstation { endpoint: ep },
            "qdnf-peer" | "qdnf_peer" => BurstBackendKind::QdnfPeer { peer_uri: ep },
            "colab-a1" | "colab_a1" | "colab-ultra-a1" => BurstBackendKind::ColabBurst { tier: ColabBurstTier::A1, endpoint_or_queue: ep },
            "colab-a2" | "colab_a2" | "colab-ultra-a2" => BurstBackendKind::ColabBurst { tier: ColabBurstTier::A2, endpoint_or_queue: ep },
            other => return Err(format!("Invalid --backend '{other}'")),
        };
        BurstOffloadRequest {
            requester_tier, job, backend: backend_kind,
            master_path: master.ok_or("Missing required --master")?,
            derived_cache_output_path: out.ok_or("Missing required --out")?,
            read_only_master: true, max_output_bytes: max_bytes,
            maturity: MaturityPreservationClaim {
                source_master_maturity: maturity,
                derived_cache_maturity: derived_maturity.unwrap_or(maturity),
                human_steward_attested: attested,
                attested_solely_by_probabilistic_agent: false,
                uses_legacy_hex_color_fallback: false,
            },
            odrl_policy: PcPaydownOdrlPolicy::canonical(),
        }
    };
    Ok(CliDispatchSpec { request, cache_dir, receipt_out, seed_hex, signer_did, worker_domain })
}

pub fn run_burst_offload_cli(args: &[String]) -> Result<(), String> {
    if args.is_empty() || args[0] == "--help" || args[0] == "-h" || args[1..].iter().any(|a| a == "--help" || a == "-h") {
        println!("{BURST_OFFLOAD_USAGE}");
        return Ok(());
    }
    let out = match args[0].as_str() {
        "dispatch" => {
            let spec = build_cli_request(&args[1..])?;
            execute_dispatch(
                spec.request, spec.cache_dir.as_deref(), spec.receipt_out.as_deref(),
                spec.seed_hex.as_deref(), &spec.signer_did, &spec.worker_domain,
            )?
        }
        "verify" => {
            let (mut master, mut derived, mut receipt, mut trusted_seed) = (None, None, None, None);
            let mut worker_domain = DEFAULT_WORKER_DOMAIN.to_string();
            let mut i = 1usize;
            while i < args.len() {
                let f = args[i].as_str();
                match f {
                    "--master" => { master = Some(PathBuf::from(next_flag_val(args, i, f)?)); i += 2; }
                    "--derived" => { derived = Some(PathBuf::from(next_flag_val(args, i, f)?)); i += 2; }
                    "--receipt" => { receipt = Some(PathBuf::from(next_flag_val(args, i, f)?)); i += 2; }
                    "--trusted-pk-seed-hex" => { trusted_seed = Some(next_flag_val(args, i, f)?.to_string()); i += 2; }
                    "--worker-domain" => { worker_domain = next_flag_val(args, i, f)?.to_string(); i += 2; }
                    other => return Err(format!("Unknown `synth burst-offload verify` flag '{other}'.\n{BURST_OFFLOAD_USAGE}")),
                }
            }
            execute_verify(
                &master.ok_or("Missing required --master")?,
                &derived.ok_or("Missing required --derived")?,
                &receipt.ok_or("Missing required --receipt")?,
                trusted_seed.as_deref(), &worker_domain,
            )?
        }
        other => return Err(format!("Unknown `synth burst-offload` subcommand '{other}'.\n{BURST_OFFLOAD_USAGE}")),
    };
    println!("{}", serde_json::to_string_pretty(&out).map_err(|e| e.to_string())?);
    Ok(())
}
