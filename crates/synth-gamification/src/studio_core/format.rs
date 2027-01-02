// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Zero-float display formatting, strict XSS escaping, URI sanitization, and
//! WCAG 1.4.1 redundant shape+text status badges shared across `studio_core`.

use crate::league::RoutingTier;
use crate::progression::MasteryTier;
use crate::types::{clamp_bps, div_round_bankers_u128, AwardTier, BPS_ONE};

/// WCAG 1.4.1 redundant shape+text dry-run and status indicator (Doc 10 §6.2).
/// Never conveys status by colour alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusBadge {
    Ready,
    AlmostThere,
    NeedsAttention,
    NotStarted,
    HistoricallyRecorded,
    Superseded,
    Quarantined,
}

impl StatusBadge {
    /// Human-readable symbol + uppercase text label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Ready => "✓ READY",
            Self::AlmostThere => "◐ ALMOST THERE",
            Self::NeedsAttention => "▲ NEEDS ATTENTION",
            Self::NotStarted => "○ NOT STARTED",
            Self::HistoricallyRecorded => "◆ HISTORICALLY RECORDED",
            Self::Superseded => "○ SUPERSEDED",
            Self::Quarantined => "✕ QUARANTINED",
        }
    }

    /// Plain CSS class token carrying zero colour-only assumptions.
    pub fn css_class(self) -> &'static str {
        match self {
            Self::Ready => "badge-ready",
            Self::AlmostThere => "badge-progress",
            Self::NeedsAttention => "badge-attention",
            Self::NotStarted => "badge-idle",
            Self::HistoricallyRecorded => "badge-recorded",
            Self::Superseded => "badge-superseded",
            Self::Quarantined => "badge-quarantined",
        }
    }

    /// Bracketed plain-text badge form (e.g. `[✕ QUARANTINED]`).
    pub fn bracketed(self) -> String {
        format!("[{}]", self.label())
    }
}

/// Escape text strictly for safe HTML element bodies and quoted attributes.
pub fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Validate a badge or artifact display URI fail-closed against active schemes,
/// path traversal, control characters, and HTML delimiters (`<`, `>`, `"`, `'`).
///
/// Permits safe relative paths (no `..`, no `\`, no `//`, no control chars, no
/// leading scheme) plus `https://` and `qualia://`. Rejects `javascript:`,
/// `vbscript:`, `data:`, `file:`, and `http:`.
pub fn validate_display_uri(raw: &str) -> Option<&str> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 512
        || trimmed.bytes().any(|b| {
            b < 0x20 || b == 0x7f || matches!(b, b'\\' | b'<' | b'>' | b'"' | b'\'')
        })
        || trimmed.starts_with("//")
    {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("%2e%2e")
        || lower
            .split(['/', '?', '#', ';'])
            .any(|seg| matches!(seg, ".." | ".%2e" | "%2e."))
    {
        return None;
    }
    let has_allowed_scheme = lower.starts_with("https://") || lower.starts_with("qualia://");
    if has_allowed_scheme {
        let rest = trimmed.split_once("://")?.1;
        if rest.is_empty() || rest.starts_with('/') {
            return None;
        }
        return Some(trimmed);
    }
    // Any remaining colon before the first slash denotes an unapproved scheme.
    let prefix_before_slash = trimmed.split('/').next().unwrap_or(trimmed);
    if prefix_before_slash.contains(':') {
        return None;
    }
    Some(trimmed)
}

/// Validate a badge or artifact display URI fail-closed and HTML-escape it for
/// safe static rendering.
pub fn sanitize_display_uri(raw: &str) -> Option<String> {
    validate_display_uri(raw).map(escape_html)
}

/// Format an unsigned integer with ASCII comma thousands separators.
pub fn format_u128_commas(value: u128) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    let len = digits.len();
    for (idx, ch) in digits.chars().enumerate() {
        if idx > 0 && (len - idx).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// Format basis points (`0..=10_000`) as tenths of a percent using exact
/// banker's rounding (e.g. `8_668` -> `"86.7%"`, Doc 10 §6.1).
pub fn format_bps_pct(bps: u64) -> String {
    let clamped = clamp_bps(bps) as u128;
    let tenths = div_round_bankers_u128(clamped, 10);
    format!("{}.{}%", tenths / 10, tenths % 10)
}

/// Format basis points as an exact Level-2 ledger tooltip (`"8,668 / 10,000 bps"`).
pub fn format_bps_tooltip(bps: u64) -> String {
    format!(
        "{} / {} bps",
        format_u128_commas(bps as u128),
        format_u128_commas(BPS_ONE as u128)
    )
}

/// Convert basis points (`0..=10_000`) to a whole integer percent (`0..=100`).
pub fn bps_to_whole_pct(bps: u64) -> u64 {
    let clamped = clamp_bps(bps) as u128;
    div_round_bankers_u128(clamped, 100) as u64
}

/// Render a compact digest prefix suitable for tables, HTML-escaped.
pub fn short_digest(digest: &str) -> String {
    let prefix: String = digest.chars().take(12).collect();
    escape_html(&prefix)
}

/// WCAG 1.4.1 shape + label tuple for an [`AwardTier`] (Doc 10 §6.2).
pub fn tier_badge_shape_text(tier: AwardTier) -> (&'static str, &'static str, &'static str) {
    match tier {
        AwardTier::Bronze => ("●", "BRONZE", "Circle"),
        AwardTier::Silver => ("⬡", "SILVER", "Hexagon"),
        AwardTier::Gold => ("✴", "GOLD", "Eight-point seal"),
        AwardTier::Platinum => ("◆", "PLATINUM", "Diamond star"),
        AwardTier::StewardOrCampaign => ("❖", "STEWARD", "Laurel crest"),
    }
}

/// WCAG 1.4.1 shape + label tuple for a human craft [`MasteryTier`].
pub fn mastery_badge_shape_text(tier: MasteryTier) -> (&'static str, &'static str) {
    match tier {
        MasteryTier::Apprentice => ("○", "APPRENTICE"),
        MasteryTier::Practitioner => ("◐", "PRACTITIONER"),
        MasteryTier::Artisan => ("⬡", "ARTISAN"),
        MasteryTier::SeniorCraftsperson => ("✴", "SENIOR CRAFTSPERSON"),
        MasteryTier::Master => ("◆", "MASTER"),
        MasteryTier::Fellow => ("❖", "FELLOW"),
    }
}

/// WCAG 1.4.1 shape + label tuple for an AI [`RoutingTier`].
pub fn routing_badge_shape_text(tier: RoutingTier) -> (&'static str, &'static str) {
    match tier {
        RoutingTier::PremierBuilder => ("★", "PREMIER"),
        RoutingTier::StandardBuilder => ("✓", "STANDARD"),
        RoutingTier::SpecialistCandidate => ("◐", "CANDIDATE"),
        RoutingTier::Quarantined => ("✕", "QUARANTINED"),
    }
}

/// Wrap static HTML fragments inside a CSP-locked, zero-JavaScript,
/// reduced-motion-safe HTML5 document.
pub fn wrap_static_document(title: &str, body_fragment: &str) -> String {
    const CSS: &str = "\
body{font-family:system-ui,-apple-system,sans-serif;line-height:1.45;margin:1rem;background:#f8f9fa;color:#111827}\
.studio-card{background:#fff;border:1px solid #cbd5e1;border-radius:8px;padding:1rem;margin-bottom:1rem}\
.badge{display:inline-block;padding:.15rem .45rem;border:1px solid #334155;border-radius:4px;font-size:.82rem;font-weight:600;margin-right:.25rem}\
.badge-quarantined{border-width:2px;border-style:dashed;background:#fef2f2;color:#7f1d1d}\
.progress-track{height:.75rem;background:#e2e8f0;border:1px solid #64748b;border-radius:4px;overflow:hidden;margin:.35rem 0}\
.progress-fill{height:100%;background:#1e3a8a}\
.track-grid,.trophy-grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(260px,1fr));gap:.75rem}\
.league-table{width:100%;border-collapse:collapse;font-size:.9rem}\
.league-table th,.league-table td{border:1px solid #cbd5e1;padding:.35rem .45rem;text-align:left;vertical-align:top}\
@media (prefers-reduced-motion:reduce){*{animation:none!important;transition:none!important}}";
    let safe_title = escape_html(title);
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\n\
<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none';\">\n\
<title>{safe_title}</title>\n<style>{CSS}</style>\n</head>\n<body>\n{body_fragment}\n</body>\n</html>\n"
    )
}
