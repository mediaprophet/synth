// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use qualia_core_db::crypto::network::ed25519::public_from_seed;
use qualia_core_db::crypto::network::entropy::fill_os;
use qualia_core_db::crypto::network::qecp::{verify_signed_bundle87, QECP_BUNDLE87_WIRE_LEN};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf};

#[test]
fn embedded_public_key_is_32_bytes() {
    let pk = release_public_key().expect("embedded public key");
    assert_eq!(pk.len(), 32);
    assert_eq!(to_hex(&pk), RELEASE_PUBLIC_KEY_HEX.trim());
}

#[test]
fn qecp87_sign_verify_roundtrip_and_tamper_rejection_over_sha256() {
    let mut seed = [0u8; 32];
    fill_os(&mut seed).unwrap();
    let (_sk, pk) = derive_release_qecp_keypair(&seed);
    let fp = pk.fingerprint32();
    let digest: [u8; 32] = Sha256::digest(b"synth-qecp-release-fixture").into();
    let bundle = sign_digest(&seed, &digest).unwrap();
    let verified_pk =
        verify_signed_bundle87(&bundle, &digest, RELEASE_SIGN_CONTEXT, Some(&fp)).unwrap();
    assert_eq!(verified_pk, pk);

    // Tampering 1 bit in ML-DSA-87 half fails closed
    let mut bad_pq = bundle;
    bad_pq[3000] ^= 0x01;
    assert!(verify_signed_bundle87(&bad_pq, &digest, RELEASE_SIGN_CONTEXT, Some(&fp)).is_err());

    // Tampering 1 bit in Ed25519 half fails closed
    let mut bad_ed = bundle;
    bad_ed[QECP_BUNDLE87_WIRE_LEN - 4] ^= 0x01;
    assert!(verify_signed_bundle87(&bad_ed, &digest, RELEASE_SIGN_CONTEXT, Some(&fp)).is_err());
}

#[test]
fn apply_writes_sibling_and_refuses_to_clobber_running_exe() {
    let dir = std::env::temp_dir().join(format!(
        "synth-update-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).unwrap();
    let artifact = dir.join("synth-test-artifact.bin");
    fs::write(&artifact, b"hello-synth-release").unwrap();
    let seed = load_seed(None);
    if seed.is_err() {
        let _ = fs::remove_dir_all(&dir);
        return;
    }
    let seed = seed.unwrap();
    if public_from_seed(&seed) != release_public_key().unwrap() {
        let _ = fs::remove_dir_all(&dir);
        return;
    }
    let signed = sign_artifact(&artifact, None).unwrap();
    assert_eq!(signed["schema"], "synth.update-sign/v1");
    let dest_dir = dir.join("install");
    let applied = apply_artifact(&artifact, None, Some(&dest_dir)).unwrap();
    assert_eq!(applied["ok"], true);
    assert_eq!(applied["auto_replace"], false);
    let installed = PathBuf::from(applied["installed"].as_str().unwrap());
    assert_eq!(fs::read(&installed).unwrap(), b"hello-synth-release");
    assert!(!would_overwrite_running_exe(&installed));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn local_seed_matches_embedded_public_key() {
    let Ok(seed) = load_seed(None) else {
        return;
    };
    let (_sk, qecp_pk) = derive_release_qecp_keypair(&seed);
    assert_eq!(qecp_pk.ed25519_pk, release_public_key().unwrap());
    assert_eq!(qecp_pk.fingerprint32(), release_qecp_fingerprint().unwrap());
}

#[test]
fn parse_github_release_picks_this_platform_portable_and_sig() {
    let portable = platform_portable_name();
    let sig = format!("{portable}.sig");
    let body = json!({
        "tag_name": "v0.0.41.8",
        "html_url": "https://github.com/mediaprophet/synth/releases/tag/v0.0.41.8",
        "assets": [
            {
                "name": "synth-windows-x86_64.exe",
                "browser_download_url": "https://github.com/mediaprophet/synth/releases/download/v0.0.41.8/synth-windows-x86_64.exe",
                "size": 12
            },
            {
                "name": "synth-windows-x86_64.exe.sig",
                "browser_download_url": "https://github.com/mediaprophet/synth/releases/download/v0.0.41.8/synth-windows-x86_64.exe.sig",
                "size": 129
            },
            {
                "name": "synth-macos-aarch64",
                "browser_download_url": "https://github.com/mediaprophet/synth/releases/download/v0.0.41.8/synth-macos-aarch64",
                "size": 11
            },
            {
                "name": "synth-macos-aarch64.sig",
                "browser_download_url": "https://github.com/mediaprophet/synth/releases/download/v0.0.41.8/synth-macos-aarch64.sig",
                "size": 129
            },
            {
                "name": "synth-macos-x86_64",
                "browser_download_url": "https://github.com/mediaprophet/synth/releases/download/v0.0.41.8/synth-macos-x86_64",
                "size": 11
            },
            {
                "name": "synth-macos-x86_64.sig",
                "browser_download_url": "https://github.com/mediaprophet/synth/releases/download/v0.0.41.8/synth-macos-x86_64.sig",
                "size": 129
            },
            {
                "name": "synth-linux-x86_64",
                "browser_download_url": "https://github.com/mediaprophet/synth/releases/download/v0.0.41.8/synth-linux-x86_64",
                "size": 10
            },
            {
                "name": "synth-linux-x86_64.sig",
                "browser_download_url": "https://github.com/mediaprophet/synth/releases/download/v0.0.41.8/synth-linux-x86_64.sig",
                "size": 129
            },
            {
                "name": "WebizenAI-Synth-Setup-windows-x86_64.exe",
                "browser_download_url": "https://github.com/mediaprophet/synth/releases/download/v0.0.41.8/WebizenAI-Synth-Setup-windows-x86_64.exe",
                "size": 20
            },
            {
                "name": "WebizenAI-Synth-macos-aarch64.dmg",
                "browser_download_url": "https://github.com/mediaprophet/synth/releases/download/v0.0.41.8/WebizenAI-Synth-macos-aarch64.dmg",
                "size": 21
            },
            {
                "name": "webizen-ai-synth_0.0.41.8_amd64.deb",
                "browser_download_url": "https://github.com/mediaprophet/synth/releases/download/v0.0.41.8/webizen-ai-synth_0.0.41.8_amd64.deb",
                "size": 22
            }
        ]
    });
    let parsed = parse_github_release(&body).expect("platform assets present");
    assert_eq!(parsed["tag"], "v0.0.41.8");
    assert_eq!(parsed["portable"], portable);
    assert_eq!(parsed["sig"], sig);
    assert!(parsed["portable_url"].as_str().unwrap().ends_with(portable));
    assert!(parsed["sig_url"].as_str().unwrap().ends_with(&sig));
    assert_eq!(parsed["auto_replace"], Value::Null);
    assert!(parsed["installer"].is_string() || parsed["installer"].is_null());
}

#[test]
fn parse_github_release_fails_closed_without_this_platform_sig() {
    let body = json!({
        "tag_name": "v0.0.41.8",
        "html_url": "https://github.com/mediaprophet/synth/releases/tag/v0.0.41.8",
        "assets": []
    });
    let err = parse_github_release(&body).unwrap_err();
    assert!(err.contains(platform_portable_name()));
}

#[test]
fn upgrade_install_dest_is_sibling_new_not_running_exe() {
    let dest = upgrade_install_dest().expect("exe parent");
    let exe = std::env::current_exe().unwrap();
    assert_ne!(dest, exe);
    assert!(dest
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .contains(".new"));
    assert!(!would_overwrite_running_exe(&dest));
}

#[test]
fn cleanup_stale_updater_leftovers_prunes_only_unlocked_prev_new_and_updates() {
    let dir = std::env::temp_dir().join(format!(
        "synth-leftover-cleanup-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let updates = dir.join("updates");
    fs::create_dir_all(&updates).unwrap();

    for name in [
        "synth.exe",
        "synth-mcp.exe",
        "synth-audit.exe",
        "icon.ico",
        "Uninstall.exe",
        "synth.prev.exe",
        "synth.new.exe",
        "synth.exe.prev-20261230210523.exe",
        "synth-mcp.exe.prev-20261230210523.exe",
        "synth-audit.exe.prev-20261230210523.exe",
        "synth.exe.prev-keep.exe",
        "unrelated.prev.exe",
    ] {
        fs::write(dir.join(name), b"x").unwrap();
    }
    fs::write(updates.join("synth-windows-x86_64.exe"), b"x").unwrap();
    fs::write(updates.join("synth-windows-x86_64.exe.sig"), b"x").unwrap();

    let keep = dir.join("synth.exe.prev-keep.exe");
    let removed = github::cleanup_stale_updater_leftovers(&dir, &[&keep]);
    for expected in [
        "synth.prev.exe",
        "synth.new.exe",
        "synth.exe.prev-20261230210523.exe",
        "synth-mcp.exe.prev-20261230210523.exe",
        "synth-audit.exe.prev-20261230210523.exe",
        "updates/synth-windows-x86_64.exe",
        "updates/synth-windows-x86_64.exe.sig",
    ] {
        assert!(removed.iter().any(|r| r == expected), "expected removal of {expected}, got {removed:?}");
    }
    for kept in [
        "synth.exe",
        "synth-mcp.exe",
        "synth-audit.exe",
        "icon.ico",
        "Uninstall.exe",
        "synth.exe.prev-keep.exe",
        "unrelated.prev.exe",
    ] {
        assert!(dir.join(kept).is_file(), "expected {kept} to be preserved");
    }
    assert!(!updates.exists(), "empty updates dir should be removed");
    let _ = fs::remove_dir_all(&dir);
}
