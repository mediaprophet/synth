#!/usr/bin/env python3
"""Deterministic QBDL (.hmc) bundle reader, CRC-32C verifier, and lossless repacker.

Matches qualia-core-db crates/qualia-core-db/src/bundle/{format.rs,writer.rs} byte-for-byte.
Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
"""
from __future__ import annotations

import hashlib
import struct
from pathlib import Path
from typing import Any

BUNDLE_MAGIC = b"QBDL"
BUNDLE_VERSION = 1
BUNDLE_HEADER_SIZE = 64
BUNDLE_ENTRY_ALIGN = 64
BUNDLE_PAGE_ALIGN_4096 = 4096
BUNDLE_FLAG_PAGE_ALIGN_4096 = 0x0001


def _build_crc32c_table() -> list[int]:
    table = [0] * 256
    for i in range(256):
        crc = i
        for _ in range(8):
            if crc & 1:
                crc = (crc >> 1) ^ 0x82F63B78
            else:
                crc >>= 1
        table[i] = crc & 0xFFFFFFFF
    return table


_CRC32C_TABLE = _build_crc32c_table()


def crc32c(data: bytes | bytearray | memoryview) -> int:
    crc = 0xFFFFFFFF
    tbl = _CRC32C_TABLE
    for b in data:
        crc = tbl[(crc ^ b) & 0xFF] ^ (crc >> 8)
    return (~crc) & 0xFFFFFFFF


assert crc32c(b"123456789") == 0xE3069283, "CRC-32C self-test failed"


def align_up(n: int, align: int) -> int:
    return (n + align - 1) & ~(align - 1)


# Minimal deterministic RFC 8949 CBOR codec for Vec<BundleEntry> (matches ciborium::into_writer)
def _cbor_uint(major: int, val: int) -> bytes:
    hi = major << 5
    if val < 24:
        return bytes([hi | val])
    if val <= 0xFF:
        return bytes([hi | 24, val])
    if val <= 0xFFFF:
        return struct.pack(">BH", hi | 25, val)
    if val <= 0xFFFFFFFF:
        return struct.pack(">BI", hi | 26, val)
    return struct.pack(">BQ", hi | 27, val)


def _cbor_encode(obj: Any) -> bytes:
    if obj is None:
        return b"\xf6"
    if isinstance(obj, bool):
        return b"\xf5" if obj else b"\xf4"
    if isinstance(obj, int):
        if obj >= 0:
            return _cbor_uint(0, obj)
        return _cbor_uint(1, -1 - obj)
    if isinstance(obj, (bytes, bytearray)):
        return _cbor_uint(2, len(obj)) + bytes(obj)
    if isinstance(obj, str):
        raw = obj.encode("utf-8")
        return _cbor_uint(3, len(raw)) + raw
    if isinstance(obj, (list, tuple)):
        return _cbor_uint(4, len(obj)) + b"".join(_cbor_encode(x) for x in obj)
    if isinstance(obj, dict):
        parts = [_cbor_uint(5, len(obj))]
        for k, v in obj.items():
            parts.append(_cbor_encode(k))
            parts.append(_cbor_encode(v))
        return b"".join(parts)
    raise TypeError(f"Unsupported CBOR type: {type(obj)}")


def _cbor_decode_at(buf: memoryview, pos: int) -> tuple[Any, int]:
    ib = buf[pos]
    pos += 1
    major = ib >> 5
    ai = ib & 0x1F
    if major == 7:
        if ai == 20:
            return False, pos
        if ai == 21:
            return True, pos
        if ai == 22:
            return None, pos
        raise ValueError(f"Unsupported CBOR simple/float ai={ai}")
    if ai < 24:
        val = ai
    elif ai == 24:
        val = buf[pos]
        pos += 1
    elif ai == 25:
        val = struct.unpack_from(">H", buf, pos)[0]
        pos += 2
    elif ai == 26:
        val = struct.unpack_from(">I", buf, pos)[0]
        pos += 4
    elif ai == 27:
        val = struct.unpack_from(">Q", buf, pos)[0]
        pos += 8
    else:
        raise ValueError(f"Indefinite CBOR ai={ai} unsupported")

    if major == 0:
        return val, pos
    if major == 1:
        return -1 - val, pos
    if major == 2:
        out = bytes(buf[pos : pos + val])
        return out, pos + val
    if major == 3:
        out = bytes(buf[pos : pos + val]).decode("utf-8")
        return out, pos + val
    if major == 4:
        arr = []
        for _ in range(val):
            item, pos = _cbor_decode_at(buf, pos)
            arr.append(item)
        return arr, pos
    if major == 5:
        mp = {}
        for _ in range(val):
            k, pos = _cbor_decode_at(buf, pos)
            v, pos = _cbor_decode_at(buf, pos)
            mp[k] = v
        return mp, pos
    raise ValueError(f"Unsupported CBOR major={major}")


def parse_hmc(blob: bytes) -> tuple[list[tuple[str, str, bytes, list[int] | bytes | None]], bool]:
    """Parse a QBDL .hmc bundle into [(key, kind, payload_bytes, meta), ...], align_4096."""
    if len(blob) < BUNDLE_HEADER_SIZE or blob[:4] != BUNDLE_MAGIC:
        raise ValueError("Not a valid QBDL .hmc bundle")
    version, flags, count, idx_off, idx_len, total_len, file_crc = struct.unpack_from(
        "<HHIQQQI", blob, 4
    )
    if version != BUNDLE_VERSION:
        raise ValueError(f"Unsupported QBDL version {version}")
    if total_len != len(blob):
        raise ValueError(f"QBDL length mismatch {total_len} != {len(blob)}")
    check_buf = bytearray(blob)
    check_buf[36:40] = b"\x00\x00\x00\x00"
    got_crc = crc32c(check_buf)
    if got_crc != file_crc:
        raise ValueError(f"QBDL CRC mismatch {got_crc:#010x} != {file_crc:#010x}")

    mv = memoryview(blob)[idx_off : idx_off + idx_len]
    rows, end_pos = _cbor_decode_at(mv, 0)
    if not isinstance(rows, list) or len(rows) != count:
        raise ValueError(f"QBDL index count mismatch {len(rows)} != {count}")
    entries = []
    for row in rows:
        key = row["key"]
        kind = row["kind"]
        off = int(row["offset"])
        ln = int(row["length"])
        payload = blob[off : off + ln]
        raw_sha = row["sha256"]
        sha_bytes = bytes(raw_sha) if isinstance(raw_sha, list) else bytes(raw_sha)
        if hashlib.sha256(payload).digest() != sha_bytes:
            raise ValueError(f"QBDL SHA-256 mismatch on {key}")
        entries.append((key, kind, payload, row.get("meta")))
    return entries, bool(flags & BUNDLE_FLAG_PAGE_ALIGN_4096)


def build_hmc(
    entries: list[tuple[str, str, bytes, list[int] | bytes | None]],
    *,
    align_4096: bool = False,
) -> bytes:
    """Build a byte-exact QBDL .hmc bundle matching qualia_core_db::bundle::BundleWriter."""
    align = BUNDLE_PAGE_ALIGN_4096 if align_4096 else BUNDLE_ENTRY_ALIGN
    out = bytearray(BUNDLE_HEADER_SIZE)
    index_rows: list[dict[str, Any]] = []
    seen: set[str] = set()

    for key, kind, payload, meta in entries:
        if not key or key in seen:
            raise ValueError(f"Invalid or duplicate HMC key: {key!r}")
        seen.add(key)
        pad = align_up(len(out), align)
        if pad > len(out):
            out.extend(b"\x00" * (pad - len(out)))
        offset = len(out)
        out.extend(payload)
        sha_list = list(hashlib.sha256(payload).digest())
        row: dict[str, Any] = {
            "key": key,
            "kind": kind,
            "offset": offset,
            "length": len(payload),
            "sha256": sha_list,
        }
        if meta is not None:
            meta_list = list(meta) if isinstance(meta, (bytes, bytearray)) else meta
            row["meta"] = meta_list
        index_rows.append(row)

    pad = align_up(len(out), align)
    if pad > len(out):
        out.extend(b"\x00" * (pad - len(out)))
    index_offset = len(out)
    index_bytes = _cbor_encode(index_rows)
    out.extend(index_bytes)
    total_len = len(out)
    flags = BUNDLE_FLAG_PAGE_ALIGN_4096 if align_4096 else 0

    out[0:4] = BUNDLE_MAGIC
    struct.pack_into(
        "<HHIQQQI",
        out,
        4,
        BUNDLE_VERSION,
        flags,
        len(index_rows),
        index_offset,
        len(index_bytes),
        total_len,
        0,
    )
    digest_crc = crc32c(out)
    struct.pack_into("<I", out, 36, digest_crc)
    return bytes(out)


def infer_entry_kind(key: str) -> str:
    ext = Path(key).suffix.lower().lstrip(".")
    return ext if ext else "bin"
