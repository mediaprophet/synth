// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use std::collections::HashMap;

use crate::story::ingest_and_audience::IngestedClaimRecord;

use super::qudt_detector::detect_qudt_unit_iri;
use super::types_and_claims::{
    build_claim_record, detect_sanctuary_flag, is_valid_iri_syntax, normalize_citation_iri,
};

#[derive(Clone, Debug)]
enum RdfTok {
    Iri(String),
    Prefixed(String, String),
    Literal(String),
    KeywordA,
    Semi,
    Comma,
    Dot,
    Implies,
    LBrace,
    RBrace,
}

fn expand_turtle_term(
    tok: &RdfTok,
    prefixes: &HashMap<String, String>,
    base_iri: &str,
) -> Option<String> {
    match tok {
        RdfTok::Iri(raw) => {
            if is_valid_iri_syntax(raw) {
                Some(raw.clone())
            } else if !base_iri.is_empty() {
                let base_dir = base_iri
                    .rfind('/')
                    .map(|idx| &base_iri[..=idx])
                    .unwrap_or(base_iri);
                Some(format!("{base_dir}{raw}"))
            } else {
                Some(raw.clone())
            }
        }
        RdfTok::Prefixed(pfx, local) => {
            if let Some(ns) = prefixes.get(pfx) {
                Some(format!("{ns}{local}"))
            } else {
                Some(format!("{pfx}:{local}"))
            }
        }
        RdfTok::Literal(s) => Some(s.clone()),
        RdfTok::KeywordA => Some("http://www.w3.org/1999/02/22-rdf-syntax-ns#type".to_string()),
        _ => None,
    }
}

fn tokenize_n3_turtle(input: &str) -> Result<(HashMap<String, String>, String, Vec<RdfTok>), String> {
    let mut prefixes = HashMap::new();
    let mut base_iri = String::new();
    let mut tokens = Vec::new();
    let bytes = input.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'#' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == b'<' {
            let start = i + 1;
            let Some(end_rel) = input[start..].find('>') else {
                return Err("unterminated <IRI> in Turtle/N3".to_string());
            };
            let iri = input[start..start + end_rel].to_string();
            tokens.push(RdfTok::Iri(iri));
            i = start + end_rel + 1;
            continue;
        }
        if b == b'"' {
            let triple_quote = bytes[i..].starts_with(b"\"\"\"");
            let mut lit = String::new();
            if triple_quote {
                i += 3;
                while i < bytes.len() && !bytes[i..].starts_with(b"\"\"\"") {
                    let ch = input[i..].chars().next().unwrap();
                    lit.push(ch);
                    i += ch.len_utf8();
                }
                if !bytes[i..].starts_with(b"\"\"\"") {
                    return Err("unterminated \"\"\" multiline literal in Turtle/N3".to_string());
                }
                i += 3;
            } else {
                i += 1;
                let mut closed = false;
                while i < bytes.len() {
                    if bytes[i] == b'\\' && i + 1 < bytes.len() {
                        i += 1;
                        let ch = match bytes[i] {
                            b'n' => '\n',
                            b'r' => '\r',
                            b't' => '\t',
                            other => char::from(other),
                        };
                        lit.push(ch);
                        i += 1;
                        continue;
                    }
                    if bytes[i] == b'"' {
                        closed = true;
                        i += 1;
                        break;
                    }
                    let ch = input[i..].chars().next().unwrap();
                    lit.push(ch);
                    i += ch.len_utf8();
                }
                if !closed {
                    return Err("unterminated quoted literal in Turtle/N3".to_string());
                }
            }
            if bytes.get(i) == Some(&b'@') {
                i += 1;
                while i < bytes.len()
                    && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'-')
                {
                    i += 1;
                }
            } else if bytes[i..].starts_with(b"^^") {
                i += 2;
                if bytes.get(i) == Some(&b'<') {
                    if let Some(end_rel) = input[i + 1..].find('>') {
                        i = i + 1 + end_rel + 1;
                    }
                } else {
                    while i < bytes.len()
                        && !bytes[i].is_ascii_whitespace()
                        && !b";,.".contains(&bytes[i])
                    {
                        i += 1;
                    }
                }
            }
            tokens.push(RdfTok::Literal(lit));
            continue;
        }
        if bytes[i..].starts_with(b"=>") {
            tokens.push(RdfTok::Implies);
            i += 2;
            continue;
        }
        match b {
            b';' => {
                tokens.push(RdfTok::Semi);
                i += 1;
                continue;
            }
            b',' => {
                tokens.push(RdfTok::Comma);
                i += 1;
                continue;
            }
            b'.' => {
                let prev_digit = i > 0 && bytes[i - 1].is_ascii_digit();
                let next_digit = bytes.get(i + 1).is_some_and(u8::is_ascii_digit);
                if !(prev_digit && next_digit) {
                    tokens.push(RdfTok::Dot);
                    i += 1;
                    continue;
                }
            }
            b'{' => {
                tokens.push(RdfTok::LBrace);
                i += 1;
                continue;
            }
            b'}' => {
                tokens.push(RdfTok::RBrace);
                i += 1;
                continue;
            }
            _ => {}
        }

        let start = i;
        while i < bytes.len()
            && !bytes[i].is_ascii_whitespace()
            && !b";,{}<>\"#".contains(&bytes[i])
        {
            if bytes[i] == b'.' {
                let prev_digit = i > start && bytes[i - 1].is_ascii_digit();
                let next_digit = bytes.get(i + 1).is_some_and(u8::is_ascii_digit);
                if !(prev_digit && next_digit) {
                    break;
                }
            }
            i += 1;
        }
        let word = &input[start..i];
        if word.eq_ignore_ascii_case("@prefix") || word.eq_ignore_ascii_case("PREFIX") {
            let is_at = word.starts_with('@');
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            let p_start = i;
            while i < bytes.len() && bytes[i] != b':' && !bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            let pfx = input[p_start..i].to_string();
            if bytes.get(i) == Some(&b':') {
                i += 1;
            }
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if bytes.get(i) == Some(&b'<') {
                let ns_start = i + 1;
                let ns_end = input[ns_start..]
                    .find('>')
                    .ok_or_else(|| "unterminated @prefix IRI".to_string())?;
                prefixes.insert(pfx, input[ns_start..ns_start + ns_end].to_string());
                i = ns_start + ns_end + 1;
            }
            if is_at {
                while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                if bytes.get(i) == Some(&b'.') {
                    i += 1;
                }
            }
            continue;
        }
        if word.eq_ignore_ascii_case("@base") || word.eq_ignore_ascii_case("BASE") {
            let is_at = word.starts_with('@');
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if bytes.get(i) == Some(&b'<') {
                let b_start = i + 1;
                let b_end = input[b_start..]
                    .find('>')
                    .ok_or_else(|| "unterminated @base IRI".to_string())?;
                base_iri = input[b_start..b_start + b_end].to_string();
                i = b_start + b_end + 1;
            }
            if is_at {
                while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                if bytes.get(i) == Some(&b'.') {
                    i += 1;
                }
            }
            continue;
        }

        if word == "a" {
            tokens.push(RdfTok::KeywordA);
        } else if let Some((pfx, local)) = word.split_once(':') {
            tokens.push(RdfTok::Prefixed(pfx.to_string(), local.to_string()));
        } else {
            tokens.push(RdfTok::Literal(word.to_string()));
        }
    }

    Ok((prefixes, base_iri, tokens))
}

pub(super) fn extract_claims_from_n3_turtle(
    bytes: &[u8],
    source_uri: &str,
    default_track: &str,
    default_license: &str,
) -> Result<Vec<IngestedClaimRecord>, String> {
    let raw = std::str::from_utf8(bytes)
        .map_err(|e| format!("Turtle/N3 input is not valid UTF-8: {e}"))?;
    let text = raw.strip_prefix('\u{FEFF}').unwrap_or(raw);
    let (prefixes, base_iri, tokens) = tokenize_n3_turtle(text)?;
    let default_cite = normalize_citation_iri(source_uri);

    let mut triples: Vec<(String, String, String)> = Vec::new();
    let mut i = 0usize;
    let mut cur_subj: Option<String> = None;
    let mut cur_pred: Option<String> = None;
    let mut formula_depth = 0usize;
    let mut rule_buf: Vec<String> = Vec::new();

    while i < tokens.len() {
        match &tokens[i] {
            RdfTok::LBrace => {
                formula_depth += 1;
                rule_buf.push("{".to_string());
                i += 1;
            }
            RdfTok::RBrace => {
                formula_depth = formula_depth.saturating_sub(1);
                rule_buf.push("}".to_string());
                i += 1;
            }
            RdfTok::Implies => {
                rule_buf.push("=>".to_string());
                i += 1;
            }
            RdfTok::Dot => {
                if !rule_buf.is_empty() && formula_depth == 0 {
                    let rule_str = rule_buf.join(" ");
                    triples.push((
                        default_cite.clone(),
                        "https://ns.webcivics.net/synth-story#n3ImplicationRule".to_string(),
                        rule_str,
                    ));
                    rule_buf.clear();
                }
                cur_subj = None;
                cur_pred = None;
                i += 1;
            }
            RdfTok::Semi => {
                cur_pred = None;
                i += 1;
            }
            RdfTok::Comma => {
                i += 1;
            }
            tok => {
                if formula_depth > 0 || !rule_buf.is_empty() {
                    if let Some(expanded) = expand_turtle_term(tok, &prefixes, &base_iri) {
                        rule_buf.push(expanded);
                    }
                    i += 1;
                    continue;
                }
                if cur_subj.is_none() {
                    cur_subj = expand_turtle_term(tok, &prefixes, &base_iri);
                    i += 1;
                } else if cur_pred.is_none() {
                    cur_pred = expand_turtle_term(tok, &prefixes, &base_iri);
                    i += 1;
                } else {
                    if let (Some(s), Some(p), Some(o)) = (
                        cur_subj.as_ref(),
                        cur_pred.as_ref(),
                        expand_turtle_term(tok, &prefixes, &base_iri),
                    ) {
                        triples.push((s.clone(), p.clone(), o));
                    }
                    i += 1;
                }
            }
        }
    }

    if triples.is_empty() {
        return Err("Turtle/N3 input yielded zero valid triples or N3 rules".to_string());
    }

    let mut claims = Vec::with_capacity(triples.len());
    for (idx0, (s, p, o)) in triples.iter().enumerate() {
        let combined = format!("{s} {p} {o}");
        let explicit_unit = if p == "http://qudt.org/schema/qudt/unit" {
            Some(o.clone())
        } else {
            detect_qudt_unit_iri(&combined)
        };
        let cite = if is_valid_iri_syntax(s) {
            s.clone()
        } else {
            default_cite.clone()
        };
        let tainted = detect_sanctuary_flag(&combined);
        claims.push(build_claim_record(
            idx0 + 1,
            None,
            format!("N3 Triple: <{s}> <{p}> \"{o}\""),
            default_track,
            default_license,
            cite,
            Some(idx0 + 1),
            None,
            explicit_unit,
            tainted,
        ));
    }
    Ok(claims)
}
