// Copyright (c) 2026 Timothy Charles Holborn
// https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
// License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
// Upholds human rights, human dignity, human agency, and moral and material interests
// of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

//! Fail-closed WGSL/WESL raymarch step-bound scanner for Track 1 SOL audits.
//! Handles UTF-8 comments (rejecting unterminated `/*` blocks), decimal & `0x` hex
//! literals, wrapping parens, `u32 ( ... )` / `i32 ( ... )` constructors, whitespace
//! terminators, multiple `;`-separated statements, reversed `N > step` / `N >= step`
//! comparisons, generic `<...>` type brackets, and multi-line `for`/`while` headers.

/// Hard TDR raymarch step cap enforced across Etalon and Synth shaders.
pub const MAX_RAYMARCH_STEPS_CAP: u32 = 31;

/// Strip WGSL line (`//`) and nested block (`/* ... */`) comments while preserving UTF-8
/// and newline line numbering. Fails closed on unterminated block comments.
pub fn strip_wgsl_comments(src: &str) -> Result<String, String> {
    let mut out = String::with_capacity(src.len());
    let mut chars = src.char_indices().peekable();
    let mut depth = 0usize;
    while let Some((_, ch)) = chars.next() {
        if depth == 0 && ch == '/' && chars.peek().is_some_and(|&(_, n)| n == '/') {
            chars.next();
            while let Some(&(_, c)) = chars.peek() {
                if c == '\n' {
                    break;
                }
                chars.next();
            }
        } else if ch == '/' && chars.peek().is_some_and(|&(_, n)| n == '*') {
            chars.next();
            depth += 1;
        } else if depth > 0 && ch == '*' && chars.peek().is_some_and(|&(_, n)| n == '/') {
            chars.next();
            depth -= 1;
            out.push(' ');
        } else if depth == 0 {
            out.push(ch);
        } else if ch == '\n' {
            out.push('\n');
        }
    }
    if depth > 0 {
        return Err("unterminated block comment".to_string());
    }
    Ok(out)
}

fn find_matching_paren(s: &str, open_idx: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (rel, ch) in s[open_idx..].char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(open_idx + rel);
                }
            }
            _ => {}
        }
    }
    None
}

fn is_valid_literal_terminator(ch: char) -> bool {
    ch.is_whitespace()
        || matches!(ch, ';' | ')' | ',' | '}' | ']' | '+' | '-' | '*' | '/' | '<' | '>' | '=' | '!' | '&' | '|')
}

/// Parse a leading WGSL unsigned/signed integer literal (`64u`, `0x40u`, `(64u)`, `u32 ( 0x40u )`).
fn parse_leading_u32(raw: &str) -> Option<u32> {
    let mut t = raw.trim_start();
    loop {
        if let Some(after_u) = t.strip_prefix("u32").or_else(|| t.strip_prefix("i32")) {
            let ws_after = after_u.trim_start();
            if ws_after.starts_with('(') {
                let close = find_matching_paren(ws_after, 0)?;
                t = ws_after[1..close].trim();
                continue;
            }
        }
        if t.starts_with('(') {
            let close = find_matching_paren(t, 0)?;
            t = t[1..close].trim();
            continue;
        }
        break;
    }
    let (radix, rest) = if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        (16, h)
    } else {
        (10, t)
    };
    let end = rest
        .find(|c: char| {
            if radix == 16 {
                !c.is_ascii_hexdigit()
            } else {
                !c.is_ascii_digit()
            }
        })
        .unwrap_or(rest.len());
    if end == 0 {
        return None;
    }
    let digits = &rest[..end];
    let mut suffix = &rest[end..];
    if let Some(first) = suffix.chars().next() {
        if matches!(first, 'u' | 'U' | 'i' | 'I') {
            suffix = &suffix[first.len_utf8()..];
        }
    }
    if let Some(next_ch) = suffix.chars().next() {
        if !is_valid_literal_terminator(next_ch) {
            return None;
        }
    }
    u32::from_str_radix(digits, radix).ok()
}

/// Extract a trailing WGSL integer literal immediately before `>` / `>=` (e.g. `64u > step`, `u32 (0x40u) >= step`).
fn parse_trailing_u32(before_op: &str) -> Option<u32> {
    let trimmed = before_op.trim_end();
    if trimmed.is_empty() {
        return None;
    }
    let start = if trimmed.ends_with(')') {
        let mut depth = 0usize;
        let mut open_pos = None;
        for (idx, ch) in trimmed.char_indices().rev() {
            match ch {
                ')' => depth += 1,
                '(' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        open_pos = Some(idx);
                        break;
                    }
                }
                _ => {}
            }
        }
        let open = open_pos?;
        let prefix = trimmed[..open].trim_end();
        if let Some((pos, ch)) = prefix
            .char_indices()
            .rev()
            .find(|&(_, c)| !(c.is_ascii_alphanumeric() || c == '_'))
        {
            let word = &prefix[pos + ch.len_utf8()..];
            if word == "u32" || word == "i32" { pos + ch.len_utf8() } else { open }
        } else if prefix == "u32" || prefix == "i32" {
            0
        } else {
            open
        }
    } else {
        trimmed
            .char_indices()
            .rev()
            .find(|&(_, c)| c.is_whitespace() || matches!(c, ';' | '(' | ',' | '{' | '!' | '&' | '|'))
            .map_or(0, |(p, c)| p + c.len_utf8())
    };
    parse_leading_u32(&trimmed[start..])
}

fn is_generic_type_lt(before_lt: &str) -> bool {
    let ident_rev: String = before_lt
        .trim_end()
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    let ident: String = ident_rev.chars().rev().collect();
    matches!(
        ident.to_ascii_lowercase().as_str(),
        "vec2" | "vec3" | "vec4" | "mat2x2" | "mat3x3" | "mat4x4" | "array" | "var" | "ptr"
            | "atomic" | "texture_1d" | "texture_2d" | "texture_3d" | "texture_cube"
            | "texture_storage_2d" | "texture_depth_2d" | "texture_multisampled_2d"
    )
}

fn mentions_step_ident(text: &str) -> bool {
    let low = text.to_ascii_lowercase();
    low.contains("step") || low.contains("max_steps") || low.contains("ray_steps") || low.contains("march_steps")
}

fn mentions_step_const(lhs: &str) -> bool {
    let low = lhs.to_ascii_lowercase();
    low.contains("max_steps") || low.contains("ray_steps") || low.contains("march_steps")
}

fn record_bound(
    n: u32,
    line_no: usize,
    label: &str,
    max_seen: &mut Option<u32>,
    violations: &mut Vec<String>,
) {
    *max_seen = Some(max_seen.map_or(n, |cur| cur.max(n)));
    if n > MAX_RAYMARCH_STEPS_CAP {
        violations.push(format!("line {line_no}: {label} {n}u > {MAX_RAYMARCH_STEPS_CAP}u"));
    }
}

fn is_ident_boundary(ch: Option<char>) -> bool {
    ch.is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_'))
}

fn scan_assignments(clean: &str, max_seen: &mut Option<u32>, violations: &mut Vec<String>) {
    let mut line_no = 1usize;
    for stmt in clean.split(';') {
        let trimmed_lead = stmt.trim_start();
        let leading_nls = stmt[..stmt.len() - trimmed_lead.len()].matches('\n').count();
        let stmt_line = line_no + leading_nls;
        if mentions_step_const(stmt) {
            let bytes = stmt.as_bytes();
            for (pos, _) in stmt.match_indices('=') {
                let prev = if pos > 0 { Some(bytes[pos - 1]) } else { None };
                let next = bytes.get(pos + 1).copied();
                if matches!(prev, Some(b'=' | b'!' | b'<' | b'>')) || next == Some(b'=') {
                    continue;
                }
                let lhs = &stmt[..pos];
                if mentions_step_const(lhs) {
                    if let Some(n) = parse_leading_u32(&stmt[pos + 1..]) {
                        record_bound(n, stmt_line, "step constant", max_seen, violations);
                    }
                }
            }
        }
        line_no += stmt.matches('\n').count();
    }
}

fn scan_loop_header(header: &str, line_no: usize, max_seen: &mut Option<u32>, violations: &mut Vec<String>) {
    if !mentions_step_ident(header) {
        return;
    }
    let mut generic_depth = 0usize;
    let mut iter = header.char_indices().peekable();
    while let Some((i, ch)) = iter.next() {
        if ch == '<' {
            if is_generic_type_lt(&header[..i]) {
                generic_depth += 1;
                continue;
            }
            if iter.peek().is_some_and(|&(_, n)| n == '=') {
                iter.next();
                if let Some(n) = parse_leading_u32(&header[i + 2..]) {
                    record_bound(n.saturating_add(1), line_no, "loop bound <=", max_seen, violations);
                }
                continue;
            }
            if let Some(n) = parse_leading_u32(&header[i + 1..]) {
                record_bound(n, line_no, "loop bound <", max_seen, violations);
            }
        } else if ch == '>' {
            if generic_depth > 0 {
                generic_depth -= 1;
                continue;
            }
            if iter.peek().is_some_and(|&(_, n)| n == '=') {
                iter.next();
                if let Some(n) = parse_trailing_u32(&header[..i]) {
                    record_bound(n.saturating_add(1), line_no, "reversed loop bound >=", max_seen, violations);
                }
                continue;
            }
            if let Some(n) = parse_trailing_u32(&header[..i]) {
                record_bound(n, line_no, "reversed loop bound >", max_seen, violations);
            }
        }
    }
}

/// Scan a WGSL/WESL shader for step-loop bounds and fail closed on unterminated comments or bounds `> 31u`.
pub fn scan_shader_max_steps(source: &str) -> Result<Option<u32>, Vec<String>> {
    let clean = strip_wgsl_comments(source).map_err(|e| vec![e])?;
    let mut max_seen: Option<u32> = None;
    let mut violations = Vec::new();
    scan_assignments(&clean, &mut max_seen, &mut violations);

    let mut line_no = 1usize;
    let mut i = 0usize;
    let bytes = clean.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'\n' {
            line_no += 1;
            i += 1;
            continue;
        }
        let kw_len = if clean[i..].starts_with("for") {
            Some(3)
        } else if clean[i..].starts_with("while") {
            Some(5)
        } else {
            None
        };
        if let Some(len) = kw_len {
            let prev = clean[..i].chars().next_back();
            let next = clean[i + len..].chars().next();
            if is_ident_boundary(prev) && is_ident_boundary(next) {
                let after_kw = &clean[i + len..];
                let ws_len = after_kw.len() - after_kw.trim_start().len();
                let open_pos = i + len + ws_len;
                if clean.as_bytes().get(open_pos) == Some(&b'(') {
                    if let Some(close_pos) = find_matching_paren(&clean, open_pos) {
                        scan_loop_header(&clean[open_pos + 1..close_pos], line_no, &mut max_seen, &mut violations);
                        i += len;
                        continue;
                    }
                }
            }
        }
        let ch = clean[i..].chars().next().unwrap_or('\0');
        i += ch.len_utf8();
    }
    if violations.is_empty() { Ok(max_seen) } else { Err(violations) }
}
