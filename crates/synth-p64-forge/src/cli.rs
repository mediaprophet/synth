// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Shared CLI dispatcher for `synth scaffold`, `synth forge`, and `synth arena`.

use std::collections::BTreeMap;
use std::sync::atomic::{compiler_fence, Ordering};

use crate::arena::{run_arena_with_seed_and_pins, ArenaInput};
use crate::forge::{run_forge, ForgeDomainBundle, HostArchTag, DEFAULT_VALID_VIBESCRIPT_SAMPLE};
use crate::{decode_hex_exact, run_scaffold, run_scaffold_with_pinned_parity_hex};

const FORGE_VALUE_FLAGS: &[&str] = &[
    "--bundle",
    "--host",
    "--host-sha256-hex",
    "--retarget-host-sha256-hex",
    "--sample-out",
];
const FORGE_DASH_VAL_FLAGS: &[&str] = &["--sample-out"];
const FORGE_BOOL_FLAGS: &[&str] = &["--retarget-gemma4"];
const SCAFFOLD_VALUE_FLAGS: &[&str] = &[
    "--scene-ir",
    "--parity-report",
    "--parity-pk-hex",
    "--parity-pk-digest-hex",
];
const ARENA_VALUE_FLAGS: &[&str] = &[
    "--input",
    "--seed-hex-env",
    "--seed-file",
    "--energy-authority-pk-digest",
];

/// Returns canonical CLI usage text for `scaffold`, `forge`, or `arena`, rejecting unknown names.
pub fn usage_for(cmd: &str) -> Result<&'static str, String> {
    match cmd {
        "scaffold" => Ok("Usage: synth scaffold --scene-ir SCENE_IR.json [--parity-report PARITY.json --parity-pk-hex HEX --parity-pk-digest-hex HEX]"),
        "forge" => Ok("Usage: synth forge --bundle BUNDLE.json [--host qwen4|gemma4|qwen35|micro] [--host-sha256-hex HEX64] [--retarget-gemma4 --retarget-host-sha256-hex HEX64] [--sample-out TEXT]"),
        "arena" => Ok("Usage: synth arena --input ARENA_INPUT.json (--seed-hex-env VAR | --seed-file PATH) --energy-authority-pk-digest HEX64"),
        other => Err(format!("unknown p64-forge subcommand `{other}` (expected: scaffold, forge, or arena)")),
    }
}

fn parse_flags<'a>(
    args: &[String],
    value_flags: &[&'a str],
    dash_val_flags: &[&str],
    bool_flags: &[&'a str],
) -> Result<(BTreeMap<&'a str, String>, Vec<&'a str>), String> {
    let mut vals: BTreeMap<&'a str, String> = BTreeMap::new();
    let mut bools: Vec<&'a str> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let tok = args[i].as_str();
        if let Some(&key) = value_flags.iter().find(|&&f| f == tok) {
            if vals.contains_key(key) {
                return Err(format!("duplicate flag {key}"));
            }
            let val = args.get(i + 1).ok_or_else(|| format!("missing value for {key}"))?;
            if !dash_val_flags.contains(&key) && val.starts_with("--") {
                return Err(format!("missing value for {key} (got flag `{val}`)"));
            }
            vals.insert(key, val.clone());
            i += 2;
        } else if let Some(&key) = bool_flags.iter().find(|&&f| f == tok) {
            if bools.contains(&key) {
                return Err(format!("duplicate flag {key}"));
            }
            bools.push(key);
            i += 1;
        } else {
            return Err(format!("unknown or unexpected argument `{tok}`"));
        }
    }
    Ok((vals, bools))
}

fn zeroize_bytes(buf: &mut [u8]) {
    for b in buf.iter_mut() {
        *b = 0;
    }
    compiler_fence(Ordering::SeqCst);
    std::hint::black_box(buf);
}

struct ParsedForgeArgs {
    bundle_path: String,
    host: HostArchTag,
    host_sha256: [u8; 32],
    retarget_gemma4_sha256: Option<[u8; 32]>,
    sample_out: String,
}

fn decode_hex32(raw: &str, source: &str) -> Result<[u8; 32], String> {
    decode_hex_exact::<32>(raw, source).map_err(|e| e.to_string())
}

fn decode_and_zeroize_seed(mut raw: Vec<u8>, source: &str, allow_raw_bytes: bool) -> Result<[u8; 32], String> {
    let res = if allow_raw_bytes && raw.len() == 32 {
        let mut seed = [0u8; 32];
        seed.copy_from_slice(&raw);
        if seed == [0u8; 32] {
            Err(format!("ML-DSA-65 signing seed from {source} must be non-zero"))
        } else {
            Ok(seed)
        }
    } else {
        core::str::from_utf8(&raw)
            .map_err(|_| format!("ML-DSA-65 signing seed from {source} is not valid UTF-8"))
            .and_then(|s| decode_hex32(s, source))
            .and_then(|seed| {
                if seed == [0u8; 32] {
                    Err(format!("ML-DSA-65 signing seed from {source} must be non-zero"))
                } else {
                    Ok(seed)
                }
            })
    };
    zeroize_bytes(&mut raw);
    res
}

fn parse_forge_args(args: &[String]) -> Result<ParsedForgeArgs, String> {
    let (mut vals, bools) = parse_flags(args, FORGE_VALUE_FLAGS, FORGE_DASH_VAL_FLAGS, FORGE_BOOL_FLAGS)?;
    let bundle_path = vals.remove("--bundle").ok_or_else(|| usage_for("forge").unwrap().to_owned())?;
    let host_raw = vals.remove("--host").unwrap_or_else(|| "qwen4".to_owned());
    let host = HostArchTag::from_cli_str(&host_raw).map_err(|e| e.to_string())?;
    let host_sha_flag = vals.remove("--host-sha256-hex");
    let host_sha256 = if host == HostArchTag::QualiaMicroP64 {
        match host_sha_flag {
            Some(hex) => {
                let d = decode_hex32(&hex, "--host-sha256-hex")?;
                if d != [0u8; 32] {
                    return Err("--host micro selects standalone Path C2 and requires zero --host-sha256-hex (or omit it)".to_owned());
                }
                d
            }
            None => [0u8; 32],
        }
    } else {
        let hex = host_sha_flag.ok_or_else(|| format!("--host {host_raw} requires --host-sha256-hex <64-hex-chars>"))?;
        let d = decode_hex32(&hex, "--host-sha256-hex")?;
        if d == [0u8; 32] {
            return Err("--host-sha256-hex must be non-zero for Path C1 hosts".to_owned());
        }
        d
    };
    let wants_retarget = bools.contains(&"--retarget-gemma4");
    let retarget_hex = vals.remove("--retarget-host-sha256-hex");
    let retarget_gemma4_sha256 = match (wants_retarget, retarget_hex) {
        (true, None) => return Err("--retarget-gemma4 requires --retarget-host-sha256-hex <64-hex-chars>".to_owned()),
        (false, Some(_)) => return Err("--retarget-host-sha256-hex requires --retarget-gemma4".to_owned()),
        (true, Some(hex)) => {
            let d = decode_hex32(&hex, "--retarget-host-sha256-hex")?;
            if d == [0u8; 32] {
                return Err("--retarget-host-sha256-hex must be non-zero".to_owned());
            }
            Some(d)
        }
        (false, None) => None,
    };
    let sample_out = vals.remove("--sample-out").unwrap_or_else(|| DEFAULT_VALID_VIBESCRIPT_SAMPLE.to_owned());
    Ok(ParsedForgeArgs { bundle_path, host, host_sha256, retarget_gemma4_sha256, sample_out })
}

fn load_arena_seed(vals: &mut BTreeMap<&str, String>) -> Result<[u8; 32], String> {
    let seed_env = vals.remove("--seed-hex-env");
    let seed_file = vals.remove("--seed-file");
    match (seed_env, seed_file) {
        (Some(_), Some(_)) => Err("specify exactly one of --seed-hex-env <VAR_NAME> or --seed-file <PATH>".to_owned()),
        (Some(var_name), None) => {
            let raw = std::env::var(&var_name).map_err(|_| {
                format!("ML-DSA-65 signing seed env var `{var_name}` is unset or not valid UTF-8")
            })?;
            decode_and_zeroize_seed(raw.into_bytes(), &format!("env `{var_name}`"), false)
        }
        (None, Some(path)) => {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mode = std::fs::metadata(&path)
                    .map_err(|e| format!("failed to stat seed file `{path}`: {e}"))?
                    .permissions()
                    .mode();
                if (mode & 0o077) != 0 {
                    return Err(format!("ML-DSA-65 signing seed file `{path}` must have mode 0600 (got {:o})", mode & 0o777));
                }
            }
            let raw = std::fs::read(&path)
                .map_err(|e| format!("failed to read ML-DSA-65 signing seed file `{path}`: {e}"))?;
            decode_and_zeroize_seed(raw, &format!("file `{path}`"), true)
        }
        (None, None) => Err("missing ML-DSA-65 signing seed: pass --seed-hex-env <VAR_NAME> or --seed-file <PATH>".to_owned()),
    }
}

pub fn has_help_flag(cmd: &str, rest: &[String]) -> bool {
    let skip_val = if cmd == "forge" { FORGE_DASH_VAL_FLAGS } else { &[][..] };
    let mut i = 0;
    while i < rest.len() {
        let a = rest[i].as_str();
        if a == "--help" || a == "-h" {
            return true;
        }
        if skip_val.contains(&a) {
            i += 2;
        } else {
            i += 1;
        }
    }
    false
}

/// Dispatches `scaffold`, `forge`, or `arena`, returning formatted JSON output on success.
pub fn run_p64_subcommand_json(args: &[String]) -> Result<String, String> {
    let cmd = args.first().map(String::as_str).unwrap_or("");
    let rest = if args.is_empty() { &[][..] } else { &args[1..] };
    match cmd {
        "scaffold" => {
            let (mut vals, _) = parse_flags(rest, SCAFFOLD_VALUE_FLAGS, &[], &[])?;
            let scene_path = vals.remove("--scene-ir").ok_or_else(|| usage_for("scaffold").unwrap().to_owned())?;
            let scene_raw = std::fs::read_to_string(&scene_path).map_err(|e| e.to_string())?;
            let parity_path = vals.remove("--parity-report");
            let pk_hex = vals.remove("--parity-pk-hex");
            let pk_dig_hex = vals.remove("--parity-pk-digest-hex");
            let res = match (parity_path, pk_hex, pk_dig_hex) {
                (None, None, None) => run_scaffold(&scene_raw, None).map_err(|e| e.to_string())?,
                (Some(p), Some(pk_h), Some(dig_h)) => {
                    let parity_raw = std::fs::read_to_string(&p).map_err(|e| e.to_string())?;
                    run_scaffold_with_pinned_parity_hex(&scene_raw, &parity_raw, &pk_h, &dig_h)
                        .map_err(|e| e.to_string())?
                }
                _ => return Err("external --parity-report requires both --parity-pk-hex <1952B-hex> and --parity-pk-digest-hex <32B-hex>".to_owned()),
            };
            serde_json::to_string_pretty(&res).map_err(|e| e.to_string())
        }
        "forge" => {
            let parsed = parse_forge_args(rest)?;
            let bundle_raw = std::fs::read_to_string(&parsed.bundle_path).map_err(|e| e.to_string())?;
            let bundle: ForgeDomainBundle = serde_json::from_str(&bundle_raw).map_err(|e| e.to_string())?;
            let out = run_forge(&bundle, parsed.host.to_runtime(), parsed.host_sha256, parsed.retarget_gemma4_sha256, &parsed.sample_out)
                .map_err(|e| e.to_string())?;
            serde_json::to_string_pretty(&out).map_err(|e| e.to_string())
        }
        "arena" => {
            let (mut vals, _) = parse_flags(rest, ARENA_VALUE_FLAGS, &[], &[])?;
            let input_path = vals.remove("--input").ok_or_else(|| usage_for("arena").unwrap().to_owned())?;
            let pin_hex = vals.remove("--energy-authority-pk-digest").ok_or_else(|| {
                "missing required --energy-authority-pk-digest <64-hex-chars>".to_owned()
            })?;
            let pinned_energy_digest = decode_hex32(&pin_hex, "--energy-authority-pk-digest")?;
            if qualia_vault::ct_eq_32(&pinned_energy_digest, &[0u8; 32]) {
                return Err("--energy-authority-pk-digest must be non-zero".to_owned());
            }
            let mut seed = load_arena_seed(&mut vals)?;
            let raw = match std::fs::read_to_string(&input_path) {
                Ok(s) => s,
                Err(e) => { zeroize_bytes(&mut seed); return Err(e.to_string()); }
            };
            let input: ArenaInput = match serde_json::from_str(&raw) {
                Ok(i) => i,
                Err(e) => { zeroize_bytes(&mut seed); return Err(e.to_string()); }
            };
            let rep_res = run_arena_with_seed_and_pins(&input, seed, &[pinned_energy_digest]);
            zeroize_bytes(&mut seed);
            let rep = rep_res.map_err(|e| e.to_string())?;
            let json = serde_json::to_string_pretty(&rep).map_err(|e| e.to_string())?;
            if !rep.all_gates_passed {
                return Err(format!("synth arena acceptance gates failed (ML-DSA-65 signing blocked)\n{json}"));
            }
            Ok(json)
        }
        _ => Err(usage_for(cmd).unwrap_err()),
    }
}

/// Dispatches `scaffold`, `forge`, or `arena` and prints the JSON result to stdout.
pub fn run_p64_subcommand(args: &[String]) -> Result<(), String> {
    let cmd = args.first().map(String::as_str).unwrap_or("");
    if args.get(1..).is_some_and(|rest| has_help_flag(cmd, rest)) {
        println!("{}", usage_for(cmd)?);
        return Ok(());
    }
    let json = run_p64_subcommand_json(args)?;
    println!("{json}");
    Ok(())
}

#[cfg(test)]
mod p64_cli_tests {
    use super::*;
    use std::sync::atomic::AtomicU64;
    use crate::arena::{ArenaActivationSpan, ArenaEmfSampleBps, ArenaLineageUsage};
    use crate::forge::{emit_compile_job, evaluate_rollout_deterministic, CompilePath, ForgeJobConfig, RolloutScoreRequest};
    use crate::sha256_bytes;
    use qualia_p64_runtime::HostFamilyArch;

    static TMP_SEQ: AtomicU64 = AtomicU64::new(0);
    fn unique_tmp_dir(tag: &str) -> std::path::PathBuf {
        let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!("synth_p64_cli_{tag}_{}_{}", std::process::id(), seq))
    }
    fn sv(xs: &[&str]) -> Vec<String> { xs.iter().map(|s| (*s).to_owned()).collect() }

    #[test]
    fn flag_bounds_usage_unknown_and_sample_out_leading_dashes() {
        assert!(usage_for("scaffold").is_ok() && usage_for("forge").is_ok() && usage_for("arena").is_ok());
        assert!(usage_for("bogus").is_err());
        assert!(run_p64_subcommand(&sv(&["bogus", "--help"])).is_err());
        assert!(parse_flags(&sv(&["--bundle"]), FORGE_VALUE_FLAGS, FORGE_DASH_VAL_FLAGS, FORGE_BOOL_FLAGS).is_err());
        assert!(parse_flags(&sv(&["--bundle", "--host", "qwen4"]), FORGE_VALUE_FLAGS, FORGE_DASH_VAL_FLAGS, FORGE_BOOL_FLAGS).is_err());
        assert!(parse_flags(&sv(&["--bundle", "a.json", "--bundle", "b.json"]), FORGE_VALUE_FLAGS, FORGE_DASH_VAL_FLAGS, FORGE_BOOL_FLAGS).is_err());

        let parsed = parse_forge_args(&sv(&[
            "--sample-out", "--bundle", "--bundle", "real.json", "--host", "micro",
        ])).unwrap();
        assert_eq!(parsed.sample_out, "--bundle");
        assert_eq!(parsed.bundle_path, "real.json");
        assert!(!has_help_flag("forge", &sv(&["--sample-out", "--help", "--bundle", "b.json"])));
        assert!(has_help_flag("forge", &sv(&["--bundle", "b.json", "--help"])));
    }

    #[test]
    fn forge_strict_host_retarget_pair_and_zero_seed_rejection() {
        let h_hex = "11".repeat(32);
        let r_hex = "22".repeat(32);
        assert!(parse_forge_args(&sv(&["--bundle", "b.json", "--host", "gema4", "--host-sha256-hex", &h_hex])).is_err());
        assert!(parse_forge_args(&sv(&["--bundle", "b.json", "--host", "qwen4"])).is_err());
        assert!(parse_forge_args(&sv(&["--bundle", "b.json", "--host", "qwen4", "--host-sha256-hex", &"00".repeat(32)])).is_err());
        assert!(parse_forge_args(&sv(&["--bundle", "b.json", "--host", "qwen4", "--host-sha256-hex", &h_hex, "--retarget-gemma4"])).is_err());
        assert!(parse_forge_args(&sv(&["--bundle", "b.json", "--host", "qwen4", "--host-sha256-hex", &h_hex, "--retarget-host-sha256-hex", &r_hex])).is_err());
        assert!(parse_forge_args(&sv(&["--bundle", "b.json", "--host", "micro", "--host-sha256-hex", &h_hex])).is_err());
        assert!(decode_and_zeroize_seed("00".repeat(32).into_bytes(), "test-zero", false).is_err());
        assert_eq!(decode_and_zeroize_seed(vec![0x55u8; 32], "test-raw", true).unwrap(), [0x55u8; 32]);
        assert!(decode_and_zeroize_seed(vec![0x00u8; 32], "test-raw-zero", true).is_err());

        let micro = parse_forge_args(&sv(&["--bundle", "b.json", "--host", "micro"])).unwrap();
        assert_eq!(micro.host, HostArchTag::QualiaMicroP64);
        assert_eq!(micro.host_sha256, [0u8; 32]);

        let q4 = parse_forge_args(&sv(&["--bundle", "b.json", "--host", "qwen4", "--host-sha256-hex", &h_hex, "--retarget-gemma4", "--retarget-host-sha256-hex", &r_hex])).unwrap();
        assert_eq!(q4.host_sha256, [0x11u8; 32]);
        assert_eq!(q4.retarget_gemma4_sha256, Some([0x22u8; 32]));
        assert_eq!(
            evaluate_rollout_deterministic(&RolloutScoreRequest {
                domain_uri: "qualia://test".into(), host_profile: "qwen4-35b-a3b".into(),
                output_text: q4.sample_out, maturity: "env:DraftScaffold".into(),
                shacl_valid: true, claims_human_attested: false, u_p64: 10, u_q42: 5,
            }).score_bps,
            10_000
        );
    }

    #[test]
    fn subcommand_end_to_end_scaffold_forge_and_arena_seed_file() {
        let dir = unique_tmp_dir("e2e");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let scene_json = crate::tests::sample_scene_json().to_owned()
            .replace("[0.22,0.70,0.91,0.03,1480.0,0.16,4.1,294.0]", "[0.22,0.68,0.92,0.04,1520.0,0.16,4.1,285.15]");
        let scene_path = dir.join("scene.json");
        std::fs::write(&scene_path, &scene_json).unwrap();
        let scaffold_out = run_p64_subcommand_json(&sv(&["scaffold", "--scene-ir", scene_path.to_str().unwrap()])).unwrap();
        let scaffold_val: serde_json::Value = serde_json::from_str(&scaffold_out).unwrap();
        assert_eq!(scaffold_val["parity_verified"], serde_json::json!(true));
        assert_eq!(scaffold_val["parity_views_passed"], serde_json::json!(4));

        let bundle = ForgeDomainBundle::from_raw_artifacts(
            "qualia://domains/alpine-ridge", b"facts", b"rules", b"episodes", 24, 6, 8,
        ).unwrap();
        let bundle_path = dir.join("bundle.json");
        std::fs::write(&bundle_path, serde_json::to_string(&bundle).unwrap()).unwrap();
        let h_hex = "11".repeat(32);
        let r_hex = "22".repeat(32);
        let forge_out = run_p64_subcommand_json(&sv(&[
            "forge", "--bundle", bundle_path.to_str().unwrap(),
            "--host", "qwen4", "--host-sha256-hex", &h_hex,
            "--retarget-gemma4", "--retarget-host-sha256-hex", &r_hex,
        ])).unwrap();
        let forge_val: serde_json::Value = serde_json::from_str(&forge_out).unwrap();
        assert_eq!(forge_val["stage_d_score"]["score_bps"], serde_json::json!(10_000));

        let q4_sha = sha256_bytes(b"host/qwen4-35b-a3b/v5");
        let g4_sha = sha256_bytes(b"host/gemma4-26b-a4b/v5");
        let compile_job = emit_compile_job(&bundle, CompilePath::PathC1OLoRaStack, HostFamilyArch::Qwen4HybridGdnMoe, &ForgeJobConfig::c1_default(q4_sha)).unwrap();
        let (auth_sk, auth_vk) = qualia_vault::VaultMasterSeed::from_bytes([0x73u8; 32])
            .derive_mldsa65_keypair(qualia_vault::VaultBranch::EsgsAndCommons, 9, b"energy-auth");
        let micro_id = [0x91u8; 32];
        let att = qualia_p64_remuneration::SignedReforgeEnergyAttestation::sign(
            compile_job.cartridge_sha256, crate::arena::effective_backbone_sha256(&compile_job),
            micro_id, compile_job.forge_energy_mwh, &auth_sk,
        ).unwrap();
        let ea = crate::arena::SerializedEnergyAttestation {
            energy_microledger_id_hex: crate::encode_hex_lower(&micro_id),
            reforge_energy_units: compile_job.forge_energy_mwh,
            authority_pk_hex: crate::encode_hex_lower(&qualia_p64_runtime::encode_mldsa65_vk(&auth_vk)),
            pinned_authority_pk_digest_hex: crate::encode_hex_lower(&att.authority_pk_digest),
            mldsa_sig_hex: crate::encode_hex_lower(&att.mldsa_sig),
        };
        let arena_in = ArenaInput {
            domain_bundle: bundle, compile_job,
            candidate_vibescript: DEFAULT_VALID_VIBESCRIPT_SAMPLE.into(),
            candidate_think_trace: "<think>Normalized Etalon Y-up scene.</think>".into(),
            scene_ir_json: scene_json, reference_scene_ir_json: None,
            secondary_host_backbone_sha256: Some(g4_sha),
            emf_samples_bps: vec![ArenaEmfSampleBps { albedo_bps: 2_200, absorptivity_bps: 6_800, transmissivity_bps: 400 }],
            aabb_min_y_mm: 500, terrain_y_mm: 500, max_ground_gap_mm: Some(50),
            requested_mother_tongue_terms: vec![], claims_promoted_maturity: false,
            inject_cue_rate_violation: false,
            activation_spans: vec![ArenaActivationSpan { tokens_or_cues: 50, alpha_bps: 10_000, tier_u8: 4 }],
            lineage_usage: ArenaLineageUsage { nquins_resolved: 10, n3_rules_fired: 4, hmc_media_uris_cited: 2 },
            pool_weights_bps: [4_000, 2_000, 1_500, 2_500], rate_per_unit: 100, peer_override_u_p64_delta: 0,
            recoupment_cap_units: None, floor_per_unit: None, maintenance_rate_per_unit: None, epoch: None,
            energy_attestation: Some(ea),
        };
        let arena_path = dir.join("arena_in.json");
        let seed_path = dir.join("seed.hex");
        let raw_seed_path = dir.join("seed.bin");
        let zero_seed_path = dir.join("zero.hex");
        std::fs::write(&arena_path, serde_json::to_string(&arena_in).unwrap()).unwrap();
        std::fs::write(&seed_path, "42".repeat(32)).unwrap();
        std::fs::write(&raw_seed_path, [0x42u8; 32]).unwrap();
        std::fs::write(&zero_seed_path, "00".repeat(32)).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            for p in [&seed_path, &raw_seed_path, &zero_seed_path] {
                std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o600)).unwrap();
            }
        }
        let auth_pin_hex = crate::encode_hex_lower(&att.authority_pk_digest);
        let zero_pin_hex = "00".repeat(32);
        let wrong_pin_hex = "aa".repeat(32);
        assert!(run_p64_subcommand_json(&sv(&[
            "arena", "--input", arena_path.to_str().unwrap(),
            "--seed-file", raw_seed_path.to_str().unwrap(),
        ])).is_err());
        assert!(run_p64_subcommand_json(&sv(&[
            "arena", "--input", arena_path.to_str().unwrap(),
            "--seed-file", raw_seed_path.to_str().unwrap(),
            "--energy-authority-pk-digest", &zero_pin_hex,
        ])).is_err());
        assert!(run_p64_subcommand_json(&sv(&[
            "arena", "--input", arena_path.to_str().unwrap(),
            "--seed-file", zero_seed_path.to_str().unwrap(),
            "--energy-authority-pk-digest", &auth_pin_hex,
        ])).is_err());
        assert!(run_p64_subcommand_json(&sv(&[
            "arena", "--input", arena_path.to_str().unwrap(),
            "--seed-file", raw_seed_path.to_str().unwrap(),
            "--energy-authority-pk-digest", &wrong_pin_hex,
        ])).is_err());
        let arena_out = run_p64_subcommand_json(&sv(&[
            "arena", "--input", arena_path.to_str().unwrap(),
            "--seed-file", raw_seed_path.to_str().unwrap(),
            "--energy-authority-pk-digest", &auth_pin_hex,
        ])).unwrap();
        let arena_val: serde_json::Value = serde_json::from_str(&arena_out).unwrap();
        assert_eq!(arena_val["all_gates_passed"], serde_json::json!(true));
        assert_ne!(arena_val["node_a_receipt_sha256_hex"], arena_val["node_b_receipt_sha256_hex"]);
        assert_eq!(arena_val["signed_manifest"]["verified"], serde_json::json!(true));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
