// Copyright (c) 2026 Timothy Charles Holborn
// https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
// License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
// Upholds human rights, human dignity, human agency, and moral and material interests
// of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

//! Numeric literal and trailing SI/typed unit validation for Track 3 aura mutations.

fn consume_digits(b: &[u8], mut i: usize, ok: fn(&u8) -> bool) -> usize {
    while i < b.len() {
        if ok(&b[i]) {
            i += 1;
        } else if b[i] == b'_' && b.get(i + 1).is_some_and(ok) {
            i += 2;
        } else {
            break;
        }
    }
    i
}

fn consume_exp(val: &str, i: usize, lo: u8, hi: u8) -> Option<usize> {
    let b = val.as_bytes();
    if !b.get(i).is_some_and(|&c| c == lo || c == hi) {
        return Some(i);
    }
    let mut j = i + 1;
    match val[j..].chars().next() {
        None => return None,
        Some(c) if c == '_' || c.is_whitespace() => return None,
        Some('+' | '-') => {
            j += 1;
            if !b.get(j).is_some_and(u8::is_ascii_digit) {
                return None;
            }
        }
        Some(c) if c.is_ascii_digit() => {}
        Some(_) => return Some(i),
    }
    Some(consume_digits(b, j, u8::is_ascii_digit))
}

fn is_chained_exp_marker(unit: &str, lo: u8, hi: u8) -> bool {
    if !unit.as_bytes().first().is_some_and(|&c| c == lo || c == hi) {
        return false;
    }
    match unit[1..].chars().next() {
        None => true,
        Some(c) => c.is_ascii_digit() || matches!(c, '+' | '-' | '_') || c.is_whitespace(),
    }
}

pub(super) fn has_valid_unit_if_numeric(val: &str) -> bool {
    let b = val.as_bytes();
    if b.is_empty() {
        return false;
    }
    let mut i = usize::from(matches!(b[0], b'+' | b'-'));
    if b.len() - i == 2 && b[i] == b'0' && matches!(b[i + 1], b'b' | b'B' | b'o' | b'O') {
        return false;
    }
    let dot_num = b.get(i) == Some(&b'.') && b.get(i + 1).is_some_and(u8::is_ascii_digit);
    if !b.get(i).is_some_and(u8::is_ascii_digit) && !dot_num {
        // Symbolic tokens (e.g. `BK7`) pass; bare sign/dot tokens (e.g. `.`, `-.`, `+-`) fail.
        return !((i > 0 || b[0] == b'.') && b.iter().all(|c| matches!(c, b'.' | b'+' | b'-')));
    }
    let (end, exp_pair) = match (b.get(i), b.get(i + 1)) {
        (Some(b'0'), Some(b'x' | b'X')) => {
            i = consume_digits(b, i + 2, u8::is_ascii_hexdigit);
            if b.get(i) == Some(&b'.') && b.get(i + 1).is_some_and(u8::is_ascii_hexdigit) {
                i = consume_digits(b, i + 1, u8::is_ascii_hexdigit);
            }
            (consume_exp(val, i, b'p', b'P'), Some((b'p', b'P')))
        }
        (Some(b'0'), Some(b'b' | b'B')) if matches!(b.get(i + 2), Some(b'0' | b'1')) => {
            (Some(consume_digits(b, i + 2, |c| matches!(c, b'0' | b'1'))), None)
        }
        (Some(b'0'), Some(b'o' | b'O')) if matches!(b.get(i + 2), Some(b'0'..=b'7')) => {
            (Some(consume_digits(b, i + 2, |c| matches!(c, b'0'..=b'7'))), None)
        }
        _ => {
            i = consume_digits(b, i, u8::is_ascii_digit);
            if b.get(i) == Some(&b'.') {
                i = consume_digits(b, i + 1, u8::is_ascii_digit);
            }
            (consume_exp(val, i, b'e', b'E'), Some((b'e', b'E')))
        }
    };
    let Some(end) = end else {
        return false;
    };
    let unit = val[end..].trim();
    if unit.is_empty()
        || unit.starts_with(['.', '+', '-', '_'])
        || unit.starts_with(|c: char| c.is_ascii_digit())
    {
        return false;
    }
    if let Some((lo, hi)) = exp_pair {
        if is_chained_exp_marker(unit, lo, hi) {
            return false;
        }
    }
    true
}
