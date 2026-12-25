// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

pub(super) fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

pub(super) fn adler32(bytes: &[u8]) -> u32 {
    const MOD_ADLER: u32 = 65521;
    let mut a = 1u32;
    let mut b = 0u32;
    for &byte in bytes {
        a = (a + u32::from(byte)) % MOD_ADLER;
        b = (b + a) % MOD_ADLER;
    }
    (b << 16) | a
}

struct BitReader<'a> {
    data: &'a [u8],
    byte_pos: usize,
    bit_buf: u64,
    bit_len: u8,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte_pos: 0,
            bit_buf: 0,
            bit_len: 0,
        }
    }

    fn fill(&mut self, needed: u8) -> Result<(), String> {
        while self.bit_len < needed {
            if self.byte_pos >= self.data.len() {
                return Err("DEFLATE unexpected end of compressed bitstream".to_string());
            }
            self.bit_buf |= u64::from(self.data[self.byte_pos]) << self.bit_len;
            self.byte_pos += 1;
            self.bit_len += 8;
        }
        Ok(())
    }

    #[inline]
    fn read_bit(&mut self) -> Result<u32, String> {
        self.fill(1)?;
        let bit = (self.bit_buf & 1) as u32;
        self.bit_buf >>= 1;
        self.bit_len -= 1;
        Ok(bit)
    }

    fn read_bits(&mut self, n: u8) -> Result<u32, String> {
        if n == 0 {
            return Ok(0);
        }
        self.fill(n)?;
        let mask = (1u64 << n) - 1;
        let val = (self.bit_buf & mask) as u32;
        self.bit_buf >>= n;
        self.bit_len -= n;
        Ok(val)
    }

    fn align_and_read_u16_pair(&mut self) -> Result<(u16, u16), String> {
        let drop_bits = self.bit_len % 8;
        self.bit_buf >>= drop_bits;
        self.bit_len -= drop_bits;
        let buffered_bytes = (self.bit_len / 8) as usize;
        self.byte_pos = self.byte_pos.saturating_sub(buffered_bytes);
        self.bit_buf = 0;
        self.bit_len = 0;

        if self.byte_pos + 4 > self.data.len() {
            return Err("DEFLATE stored block header truncated".to_string());
        }
        let len = u16::from_le_bytes([self.data[self.byte_pos], self.data[self.byte_pos + 1]]);
        let nlen = u16::from_le_bytes([self.data[self.byte_pos + 2], self.data[self.byte_pos + 3]]);
        self.byte_pos += 4;
        if len != !nlen {
            return Err("DEFLATE stored block LEN/NLEN mismatch".to_string());
        }
        Ok((len, nlen))
    }

    fn read_aligned_slice(&mut self, len: usize) -> Result<&'a [u8], String> {
        if self.byte_pos + len > self.data.len() {
            return Err("DEFLATE stored block payload truncated".to_string());
        }
        let slice = &self.data[self.byte_pos..self.byte_pos + len];
        self.byte_pos += len;
        Ok(slice)
    }
}

struct HuffmanTree {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl HuffmanTree {
    fn from_lengths(lengths: &[u8]) -> Result<Self, String> {
        const MAX_BITS: usize = 15;
        let mut counts = [0u16; 16];
        for &len in lengths {
            if usize::from(len) > MAX_BITS {
                return Err("DEFLATE Huffman code length exceeds 15 bits".to_string());
            }
            counts[usize::from(len)] += 1;
        }
        if counts[0] as usize == lengths.len() {
            return Ok(Self {
                counts,
                symbols: Vec::new(),
            });
        }

        let mut left = 1i32;
        for len in 1..=MAX_BITS {
            left <<= 1;
            left -= i32::from(counts[len]);
            if left < 0 {
                return Err("DEFLATE oversubscribed Huffman code tree".to_string());
            }
        }

        let mut offsets = [0u16; 16];
        for len in 1..MAX_BITS {
            offsets[len + 1] = offsets[len] + counts[len];
        }
        let mut symbols = vec![0u16; lengths.len()];
        for (sym, &len) in lengths.iter().enumerate() {
            if len != 0 {
                let l = usize::from(len);
                let slot = usize::from(offsets[l]);
                symbols[slot] = sym as u16;
                offsets[l] += 1;
            }
        }
        Ok(Self { counts, symbols })
    }

    fn decode(&self, reader: &mut BitReader<'_>) -> Result<u16, String> {
        let mut code = 0i32;
        let mut first = 0i32;
        let mut index = 0i32;
        for len in 1..=15usize {
            code |= reader.read_bit()? as i32;
            let count = i32::from(self.counts[len]);
            if code - count < first {
                let pos = (index + (code - first)) as usize;
                return self
                    .symbols
                    .get(pos)
                    .copied()
                    .ok_or_else(|| "DEFLATE Huffman symbol out of range".to_string());
            }
            index += count;
            first += count;
            first <<= 1;
            code <<= 1;
        }
        Err("DEFLATE invalid Huffman code sequence".to_string())
    }
}

fn fixed_huffman_trees() -> Result<(HuffmanTree, HuffmanTree), String> {
    let mut lit_lens = [0u8; 288];
    lit_lens[0..144].fill(8);
    lit_lens[144..256].fill(9);
    lit_lens[256..280].fill(7);
    lit_lens[280..288].fill(8);
    let dist_lens = [5u8; 32];
    Ok((
        HuffmanTree::from_lengths(&lit_lens)?,
        HuffmanTree::from_lengths(&dist_lens)?,
    ))
}

fn decode_dynamic_trees(reader: &mut BitReader<'_>) -> Result<(HuffmanTree, HuffmanTree), String> {
    const ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];
    let hlit = reader.read_bits(5)? as usize + 257;
    let hdist = reader.read_bits(5)? as usize + 1;
    let hclen = reader.read_bits(4)? as usize + 4;
    if hlit > 286 || hdist > 30 {
        return Err("DEFLATE dynamic Huffman header out of bounds".to_string());
    }
    let mut cl_lens = [0u8; 19];
    for i in 0..hclen {
        cl_lens[ORDER[i]] = reader.read_bits(3)? as u8;
    }
    let cl_tree = HuffmanTree::from_lengths(&cl_lens)?;

    let total = hlit + hdist;
    let mut lengths = Vec::with_capacity(total);
    while lengths.len() < total {
        let sym = cl_tree.decode(reader)?;
        match sym {
            0..=15 => lengths.push(sym as u8),
            16 => {
                let prev = *lengths
                    .last()
                    .ok_or_else(|| "DEFLATE repeat code 16 with no previous length".to_string())?;
                let repeat = reader.read_bits(2)? as usize + 3;
                for _ in 0..repeat {
                    lengths.push(prev);
                }
            }
            17 => {
                let repeat = reader.read_bits(3)? as usize + 3;
                lengths.resize(lengths.len() + repeat, 0);
            }
            18 => {
                let repeat = reader.read_bits(7)? as usize + 11;
                lengths.resize(lengths.len() + repeat, 0);
            }
            _ => return Err("DEFLATE invalid code-length symbol".to_string()),
        }
    }
    if lengths.len() != total {
        return Err("DEFLATE dynamic Huffman length table overshoot".to_string());
    }
    let lit_tree = HuffmanTree::from_lengths(&lengths[..hlit])?;
    let dist_tree = HuffmanTree::from_lengths(&lengths[hlit..])?;
    Ok((lit_tree, dist_tree))
}

pub(super) fn inflate_deflate_raw(compressed: &[u8], max_out: usize) -> Result<Vec<u8>, String> {
    const LEN_BASE: [u16; 29] = [
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
        131, 163, 195, 227, 258,
    ];
    const LEN_EXTRA: [u8; 29] = [
        0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
    ];
    const DIST_BASE: [u16; 30] = [
        1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
        2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
    ];
    const DIST_EXTRA: [u8; 30] = [
        0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12,
        13, 13,
    ];

    let mut reader = BitReader::new(compressed);
    let mut out = Vec::new();

    loop {
        let bfinal = reader.read_bit()?;
        let btype = reader.read_bits(2)?;
        match btype {
            0 => {
                let (len, _) = reader.align_and_read_u16_pair()?;
                let new_len = out.len().saturating_add(usize::from(len));
                if new_len > max_out {
                    return Err("DEFLATE output exceeds maximum decompression budget".to_string());
                }
                let raw = reader.read_aligned_slice(usize::from(len))?;
                out.extend_from_slice(raw);
            }
            1 | 2 => {
                let (lit_tree, dist_tree) = if btype == 1 {
                    fixed_huffman_trees()?
                } else {
                    decode_dynamic_trees(&mut reader)?
                };
                loop {
                    let sym = lit_tree.decode(&mut reader)?;
                    if sym < 256 {
                        if out.len() >= max_out {
                            return Err(
                                "DEFLATE output exceeds maximum decompression budget".to_string(),
                            );
                        }
                        out.push(sym as u8);
                    } else if sym == 256 {
                        break;
                    } else {
                        let len_idx = usize::from(sym - 257);
                        if len_idx >= LEN_BASE.len() {
                            return Err("DEFLATE invalid length symbol".to_string());
                        }
                        let length = usize::from(LEN_BASE[len_idx])
                            + reader.read_bits(LEN_EXTRA[len_idx])? as usize;
                        let dist_sym = usize::from(dist_tree.decode(&mut reader)?);
                        if dist_sym >= DIST_BASE.len() {
                            return Err("DEFLATE invalid distance symbol".to_string());
                        }
                        let distance = usize::from(DIST_BASE[dist_sym])
                            + reader.read_bits(DIST_EXTRA[dist_sym])? as usize;
                        if distance == 0 || distance > out.len() {
                            return Err("DEFLATE invalid LZ77 back-reference distance".to_string());
                        }
                        if out.len().saturating_add(length) > max_out {
                            return Err(
                                "DEFLATE output exceeds maximum decompression budget".to_string(),
                            );
                        }
                        for _ in 0..length {
                            let b = out[out.len() - distance];
                            out.push(b);
                        }
                    }
                }
            }
            _ => return Err("DEFLATE reserved block type 3 encountered".to_string()),
        }
        if bfinal == 1 {
            break;
        }
    }
    Ok(out)
}

pub(super) fn inflate_zlib(zlib_bytes: &[u8], max_out: usize) -> Result<Vec<u8>, String> {
    if zlib_bytes.len() < 6 {
        return Err("zlib stream too short".to_string());
    }
    let cmf = zlib_bytes[0];
    let flg = zlib_bytes[1];
    if (cmf & 0x0F) != 8 || (cmf >> 4) > 7 {
        return Err("zlib header unsupported compression method or window size".to_string());
    }
    if ((u16::from(cmf) << 8) | u16::from(flg)) % 31 != 0 {
        return Err("zlib header FCHECK failed".to_string());
    }
    let mut payload_start = 2usize;
    if (flg & 0x20) != 0 {
        if zlib_bytes.len() < 10 {
            return Err("zlib preset dictionary header truncated".to_string());
        }
        payload_start += 4;
    }
    let out = inflate_deflate_raw(&zlib_bytes[payload_start..], max_out)?;
    if zlib_bytes.len() >= payload_start + 4 {
        let expected_adler = u32::from_be_bytes([
            zlib_bytes[zlib_bytes.len() - 4],
            zlib_bytes[zlib_bytes.len() - 3],
            zlib_bytes[zlib_bytes.len() - 2],
            zlib_bytes[zlib_bytes.len() - 1],
        ]);
        let actual_adler = adler32(&out);
        if actual_adler != expected_adler {
            let exact_no_pad = zlib_bytes.len() >= 4;
            if exact_no_pad && zlib_bytes.ends_with(&expected_adler.to_be_bytes()) {
                return Err(format!(
                    "zlib Adler-32 mismatch: expected {expected_adler:#010x}, got {actual_adler:#010x}"
                ));
            }
        }
    }
    Ok(out)
}
