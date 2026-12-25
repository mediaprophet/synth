// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

const B64_ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0];
        let b1 = if chunk.len() > 1 { chunk[1] } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] } else { 0 };

        out.push(B64_ALPHABET[(b0 >> 2) as usize] as char);
        out.push(B64_ALPHABET[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
        if chunk.len() > 1 {
            out.push(B64_ALPHABET[(((b1 & 0x0F) << 2) | (b2 >> 6)) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(B64_ALPHABET[(b2 & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

pub fn base64_decode(input: &str) -> Result<Vec<u8>, String> {
    let clean: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if clean.is_empty() {
        return Ok(Vec::new());
    }
    if clean.len() % 4 != 0 {
        return Err("Invalid base64 length".to_string());
    }
    let val_of = |b: u8| -> Result<u8, String> {
        match b {
            b'A'..=b'Z' => Ok(b - b'A'),
            b'a'..=b'z' => Ok(b - b'a' + 26),
            b'0'..=b'9' => Ok(b - b'0' + 52),
            b'+' => Ok(62),
            b'/' => Ok(63),
            _ => Err(format!("Invalid base64 character `{}`", b as char)),
        }
    };
    let mut out = Vec::with_capacity((clean.len() / 4) * 3);
    let total_chunks = clean.len() / 4;
    for (ci, chunk) in clean.chunks_exact(4).enumerate() {
        let pad = if chunk[2] == b'=' && chunk[3] == b'=' {
            2
        } else if chunk[3] == b'=' {
            1
        } else if chunk[2] == b'=' {
            return Err("Malformed base64 padding".to_string());
        } else {
            0
        };
        if pad > 0 && ci + 1 != total_chunks {
            return Err("Base64 padding allowed only in final quartet".to_string());
        }
        let v0 = val_of(chunk[0])?;
        let v1 = val_of(chunk[1])?;
        let v2 = if pad == 2 { 0 } else { val_of(chunk[2])? };
        let v3 = if pad >= 1 { 0 } else { val_of(chunk[3])? };

        out.push((v0 << 2) | (v1 >> 4));
        if pad < 2 {
            out.push((v1 << 4) | (v2 >> 2));
        }
        if pad == 0 {
            out.push((v2 << 6) | v3);
        }
    }
    Ok(out)
}
