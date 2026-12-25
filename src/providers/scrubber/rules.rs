// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

pub(super) const REDACTED_PATH: &str = "[REDACTED_PATH]";
pub(super) const REDACTED_EMAIL: &str = "[REDACTED_EMAIL]";
pub(super) const REDACTED_IP: &str = "[REDACTED_IP]";
pub(super) const REDACTED_TOKEN: &str = "[REDACTED_TOKEN]";
pub(super) const REDACTED_DID: &str = "[REDACTED_DID]";

#[inline]
pub(super) fn prev_char(s: &str, idx: usize) -> Option<char> {
    if idx == 0 {
        None
    } else {
        s[..idx].chars().next_back()
    }
}

#[inline]
fn is_path_prefix_boundary(s: &str, idx: usize) -> bool {
    match prev_char(s, idx) {
        None => true,
        Some(ch) => matches!(
            ch,
            ' ' | '\t'
                | '\n'
                | '\r'
                | '"'
                | '\''
                | '('
                | '['
                | '{'
                | '<'
                | '='
                | ','
                | ';'
                | ':'
        ),
    }
}

#[inline]
fn is_unquoted_path_stop(ch: char) -> bool {
    ch.is_whitespace()
        || matches!(
            ch,
            '"' | '\'' | ',' | ';' | ')' | ']' | '}' | '>' | '<' | '|'
        )
}

fn scan_path_end(s: &str, start: usize, quote_char: Option<char>) -> usize {
    if let Some(q) = quote_char {
        let mut idx = start;
        while idx < s.len() {
            let rest = &s[idx..];
            if rest.starts_with('\n') || rest.starts_with('\r') {
                return idx;
            }
            if q == '"' && rest.starts_with('\\') {
                let after = &rest[1..];
                if after.starts_with('\\') || after.starts_with('"') {
                    idx += 2;
                    continue;
                }
            }
            if let Some(ch) = rest.chars().next() {
                if ch == q {
                    return idx;
                }
                idx += ch.len_utf8();
            } else {
                break;
            }
        }
        return idx;
    }

    let mut end = start;
    for (rel, ch) in s[start..].char_indices() {
        if is_unquoted_path_stop(ch) {
            break;
        }
        end = start + rel + ch.len_utf8();
    }
    while end > start && s[..end].ends_with('.') {
        end -= 1;
    }
    end
}

pub(super) fn starts_with_ignore_ascii_case(haystack: &str, needle: &str) -> bool {
    let hb = haystack.as_bytes();
    let nb = needle.as_bytes();
    hb.len() >= nb.len() && hb[..nb.len()].eq_ignore_ascii_case(nb)
}

const UNIX_SYSTEM_ROOTS: &[&str] = &[
    "/home/",
    "/Users/",
    "/root/",
    "/var/",
    "/etc/",
    "/tmp/",
    "/opt/",
    "/mnt/",
    "/srv/",
    "/usr/",
    "/private/",
    "/Volumes/",
    "/media/",
    "/run/",
    "/proc/",
    "/sys/",
    "/dev/",
];

pub(super) fn match_filesystem_path(s: &str, i: usize) -> Option<usize> {
    if !is_path_prefix_boundary(s, i) {
        return None;
    }
    let rest = &s[i..];
    let opening_quote = match prev_char(s, i) {
        Some('"') => Some('"'),
        Some('\'') => Some('\''),
        _ => None,
    };

    if starts_with_ignore_ascii_case(rest, "file://") {
        let end = scan_path_end(s, i + 7, opening_quote);
        if end > i + 7 {
            return Some(end);
        }
    }

    // Windows UNC paths (`\\server\share\...`, `\\?\C:\...`, or JSON-escaped `\\\\server\\share\\...`)
    if rest.starts_with("\\\\") {
        let after_slashes = &rest[2..];
        let mut skip = 2usize;
        if after_slashes.starts_with("\\\\") {
            skip = 4;
        }
        let body = &rest[skip..];
        if let Some(first_ch) = body.chars().next() {
            if !first_ch.is_whitespace()
                && !matches!(first_ch, '"' | '\'' | '\\' | '/')
                && body.contains('\\')
            {
                let end = scan_path_end(s, i + skip, opening_quote);
                if end > i + skip + 1 {
                    return Some(end);
                }
            }
        }
    }

    // Windows drive paths (`C:\...`, `C:/...`, `D:\\...`)
    let bytes = rest.as_bytes();
    if bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/')
    {
        let end = scan_path_end(s, i + 3, opening_quote);
        if end >= i + 3 {
            return Some(end);
        }
    }

    // Unix absolute system/home paths (boundary check prevents matching `https://host/home/...`)
    for prefix in UNIX_SYSTEM_ROOTS {
        if rest.starts_with(prefix) {
            let end = scan_path_end(s, i + prefix.len(), opening_quote);
            if end >= i + prefix.len() {
                return Some(end);
            }
        }
    }

    None
}

pub(super) const NATURAL_PERSON_DID_PREFIXES: &[&str] = &[
    "did:q42:person:",
    "did:q42:natural_person:",
    "did:q42:natural-person:",
    "did:q42:actor:",
    "did:q42:steward:",
    "did:q42:custodian:",
    "did:q42:user:",
    "did:q42:author:",
    "did:q42:guardian:",
    "did:webizen:person:",
    "did:webizen:selfhood:",
    "did:webizen:agent:",
    "did:webizen:natural:",
    "did:webizen:natural-person:",
    "did:webizen:user:",
    "did:webizen:steward:",
    "did:webizen:custodian:",
    "did:qi:",
    "did:key:",
    "did:pkh:",
    "did:plc:",
    "did:person:",
];

#[inline]
pub(super) fn is_token_boundary_before(s: &str, idx: usize) -> bool {
    match prev_char(s, idx) {
        None => true,
        Some(ch) => !(ch.is_ascii_alphanumeric() || ch == '_' || ch == '-'),
    }
}

#[inline]
pub(super) fn is_did_id_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-' | ':' | '%' | '#')
}
