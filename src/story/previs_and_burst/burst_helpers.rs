// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::providers::external_http::{CredentialVault, WellFairVaultHandle};
use crate::providers::scrubber::ExplicitExternalDisclosureOverride;

pub(super) fn parse_disclosure_override(
    args: &Value,
) -> Result<Option<ExplicitExternalDisclosureOverride>, String> {
    if let Some(obj) = args.get("disclosure_override").and_then(Value::as_object) {
        let reason = obj
            .get("human_signed_reason")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let attestation = obj
            .get("custodian_attestation_id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let now_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(1_700_000_000);
        let approved_at = obj
            .get("approved_at_unix")
            .and_then(Value::as_u64)
            .unwrap_or(now_unix);
        let mut ov = ExplicitExternalDisclosureOverride::new(reason, attestation, approved_at);
        ov.natural_person_did = obj
            .get("natural_person_did")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);
        ov.qecp87_signature_hex = obj
            .get("qecp87_signature_hex")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);
        if let Some(consent_file) = obj.get("qecp_consent_file").and_then(Value::as_str) {
            let wire = fs::read(consent_file).map_err(|e| {
                format!("read disclosure_override.qecp_consent_file `{consent_file}` failed: {e}")
            })?;
            ov.qecp_consent_wire = Some(wire);
        }
        return Ok(Some(ov));
    }

    if let (Some(reason), Some(attestation)) = (
        args.get("disclosure_reason").and_then(Value::as_str),
        args.get("custodian_attestation_id")
            .and_then(Value::as_str),
    ) {
        let now_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(1_700_000_000);
        return Ok(Some(ExplicitExternalDisclosureOverride::new(
            reason,
            attestation,
            now_unix,
        )));
    }

    Ok(None)
}

pub(super) fn build_credential_vault_from_args(args: &Value) -> Result<CredentialVault, String> {
    let wellfair_vault =
        if let Some(vault_path) = args.get("wellfair_vault_path").and_then(Value::as_str) {
            let vault_id = args
                .get("wellfair_vault_id")
                .and_then(Value::as_str)
                .unwrap_or("synth-external-burst");
            let keyvault_dir = args
                .get("keyvault_storage_dir")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    "wellfair_vault_path requires `keyvault_storage_dir` for OS keyring anchor"
                        .to_string()
                })?;
            Some(WellFairVaultHandle::open_with_os_keyring_anchor(
                vault_path,
                vault_id,
                keyvault_dir,
                false,
            )?)
        } else {
            None
        };
    Ok(CredentialVault::production(wellfair_vault))
}

pub(super) fn collect_inbound_exr_frames(
    inbound_dir: &Path,
    shot_id: &str,
) -> Result<Vec<Vec<u8>>, String> {
    if !inbound_dir.is_dir() {
        return Err(format!(
            "inbound_exr_dir `{}` is not a directory",
            inbound_dir.display()
        ));
    }
    let shot_subdir = inbound_dir.join(shot_id);
    let mut paths: Vec<PathBuf> = if shot_subdir.is_dir() {
        fs::read_dir(&shot_subdir)
            .map_err(|e| format!("read `{}` failed: {e}", shot_subdir.display()))?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.extension()
                        .and_then(|s| s.to_str())
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("exr"))
            })
            .collect()
    } else {
        fs::read_dir(inbound_dir)
            .map_err(|e| format!("read `{}` failed: {e}", inbound_dir.display()))?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.extension()
                        .and_then(|s| s.to_str())
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("exr"))
                    && p.file_stem()
                        .and_then(|s| s.to_str())
                        .is_some_and(|stem| stem == shot_id || stem.starts_with(&format!("{shot_id}_")))
            })
            .collect()
    };

    paths.sort();
    if paths.is_empty() {
        return Err(format!(
            "No inbound OpenEXR frames found for shot `{shot_id}` in `{}`",
            inbound_dir.display()
        ));
    }

    let mut raw_frames = Vec::with_capacity(paths.len());
    for p in paths {
        let bytes = fs::read(&p).map_err(|e| format!("read `{}` failed: {e}", p.display()))?;
        raw_frames.push(bytes);
    }
    Ok(raw_frames)
}

pub(super) fn is_loopback_endpoint_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("http://") else {
        return false;
    };
    let authority = rest.split('/').next().unwrap_or("");
    let host = if authority.starts_with('[') {
        authority
            .split(']')
            .next()
            .map(|h| format!("{h}]"))
            .unwrap_or_default()
    } else {
        authority.split(':').next().unwrap_or("").to_string()
    };
    host == "127.0.0.1" || host.eq_ignore_ascii_case("localhost") || host == "[::1]"
}
