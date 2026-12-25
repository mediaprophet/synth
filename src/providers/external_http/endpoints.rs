// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::policy::{AdapterCapabilities, ProviderLicenseRegime};

#[derive(Clone, Debug)]
pub struct HttpExternalBurstConfig {
    pub provider_id: String,
    pub endpoint_url: String,
    pub env_var_hint: Option<String>,
    pub require_auth: bool,
    pub capabilities: AdapterCapabilities,
    pub license_regime: ProviderLicenseRegime,
    pub timeout_secs: u64,
}

impl HttpExternalBurstConfig {
    pub fn validate_endpoint_url(raw: &str) -> Result<String, String> {
        let trimmed = raw.trim().trim_end_matches('/');
        if trimmed.is_empty() || trimmed.len() > 2048 {
            return Err("External burst endpoint URL must be 1..=2048 bytes".to_string());
        }
        if trimmed
            .bytes()
            .any(|b| b.is_ascii_control() || b == b' ')
        {
            return Err(
                "External burst endpoint URL contains invalid control/space characters".to_string(),
            );
        }
        if let Some((_, query)) = trimmed.split_once('?') {
            for pair in query.split('&') {
                let k = pair.split('=').next().unwrap_or("").to_ascii_lowercase();
                if matches!(
                    k.as_str(),
                    "api_key"
                        | "apikey"
                        | "token"
                        | "access_token"
                        | "secret"
                        | "auth"
                        | "password"
                ) {
                    return Err(
                        "External burst endpoint URL must not carry secret query parameters"
                            .to_string(),
                    );
                }
            }
        }

        if let Some(rest) = trimmed.strip_prefix("https://") {
            let authority = rest.split('/').next().unwrap_or("");
            if authority.is_empty() || authority.contains('@') {
                return Err("Invalid HTTPS authority in external burst URL".to_string());
            }
            return Ok(trimmed.to_string());
        }

        if let Some(rest) = trimmed.strip_prefix("http://") {
            let authority = rest.split('/').next().unwrap_or("");
            if authority.is_empty() || authority.contains('@') {
                return Err("Invalid HTTP authority in external burst URL".to_string());
            }
            let host = if authority.starts_with('[') {
                authority
                    .split(']')
                    .next()
                    .map(|h| format!("{h}]"))
                    .unwrap_or_default()
            } else {
                authority.split(':').next().unwrap_or("").to_string()
            };
            if host == "127.0.0.1"
                || host.eq_ignore_ascii_case("localhost")
                || host == "[::1]"
            {
                return Ok(trimmed.to_string());
            }
            return Err(
                "Plaintext http:// is forbidden for non-loopback external burst endpoints (https:// required)"
                    .to_string(),
            );
        }

        Err("External burst endpoint URL must use https:// (or http:// on loopback)".to_string())
    }
}
