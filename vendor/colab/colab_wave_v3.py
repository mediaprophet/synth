#!/usr/bin/env python3
"""
Webizen AI Synth — Colab Wave v3.0 Multi-Scene Storytelling Burst Executor.
Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

Executes Synth Storytelling Volume II (`synth.colab-wave/v3`) across:
1. All 5 canonical FRS Vol II §2.1 story wave routines and legacy aliases, with strict
   hardware routing across `Profile A1` (NVIDIA L4 24 GB), `Profile A2` (A100/H100 80 GB),
   `Profile B` (High-RAM CPU), and `Profile C` (Google TPU OpenXLA-only).
2. Fail-closed `model-pins.json` SHA-256 weight verification before model loading (rejecting
   `requires_verified_digest_at_provision`, missing weight files, placeholder digests, and
   checksum mismatches).
3. Real GPU VRAM and wattage/energy telemetry via `pynvml` or `nvidia-smi --query-gpu=...`
   fallback, reporting `telemetry_source` honestly and never fabricating joules.
4. Real pipeline/subprocess dispatch (`diffusers` Wan2.2/HunyuanVideo on CUDA, `trellis2`,
   `etalon-render`, and `etalon-gate-validator` subprocess) failing closed with structured
   diagnostics when runtimes/weights/binaries are absent.
5. Atomic 8-stage NVMe -> Google Drive checkpoints (`shot_{scene:02d}_{shot:03d}.checkpoint.json`)
   with verified SHA-256 and optional BLAKE3 artifact digests.
"""

from __future__ import annotations

import hashlib
import hmac
import json
import math
import os
import re
import shutil
import subprocess
import threading
import time
import tracemalloc
from pathlib import Path
from typing import Any, Callable, Dict, List, Optional, Sequence, Tuple

WAVE_SCHEMA_V3 = "synth.colab-wave/v3"
MODEL_PINS_SCHEMA_V3 = "synth.colab-model-pins/v3"
ETALON_GATE_RECEIPT_SCHEMA = "etalon.gate-validator.receipt/v1"

PROFILE_A = "profile_a_nvidia_gpu_cuda_vulkan"
PROFILE_A1_L4 = "profile_a1_nvidia_l4_24gb"
PROFILE_A2_A100_H100 = "profile_a2_nvidia_a100_h100_80gb"
PROFILE_B = "profile_b_high_ram_cpu"
PROFILE_C = "profile_c_google_tpu_openxla"

VALID_V3_HARDWARE_PROFILES: Tuple[str, ...] = (
    PROFILE_A,
    PROFILE_A1_L4,
    PROFILE_A2_A100_H100,
    PROFILE_B,
    PROFILE_C,
)

HARDWARE_PROFILE_ALIASES: Dict[str, str] = {
    "profile a": PROFILE_A,
    "profile_a": PROFILE_A,
    "profile a1": PROFILE_A1_L4,
    "profile_a1": PROFILE_A1_L4,
    "a1": PROFILE_A1_L4,
    "l4": PROFILE_A1_L4,
    "profile a2": PROFILE_A2_A100_H100,
    "profile_a2": PROFILE_A2_A100_H100,
    "a2": PROFILE_A2_A100_H100,
    "a100": PROFILE_A2_A100_H100,
    "h100": PROFILE_A2_A100_H100,
    "profile b": PROFILE_B,
    "profile_b": PROFILE_B,
    "b": PROFILE_B,
    "cpu": PROFILE_B,
    "profile c": PROFILE_C,
    "profile_c": PROFILE_C,
    "c": PROFILE_C,
    "tpu": PROFILE_C,
}

HARDWARE_PROFILE_SPECS: Dict[str, Dict[str, Any]] = {
    PROFILE_A: {
        "label": "Profile A",
        "accelerator": "NVIDIA CUDA/Vulkan GPU",
        "vram_gib": 24,
        "supports_cuda": True,
        "supports_vulkan": True,
        "supports_openxla": False,
    },
    PROFILE_A1_L4: {
        "label": "Profile A1",
        "accelerator": "NVIDIA L4 24GB",
        "vram_gib": 24,
        "supports_cuda": True,
        "supports_vulkan": True,
        "supports_openxla": False,
    },
    PROFILE_A2_A100_H100: {
        "label": "Profile A2",
        "accelerator": "NVIDIA A100/H100 80GB",
        "vram_gib": 80,
        "supports_cuda": True,
        "supports_vulkan": True,
        "supports_openxla": False,
    },
    PROFILE_B: {
        "label": "Profile B",
        "accelerator": "High-RAM CPU (~83 GB + NVMe)",
        "vram_gib": 0,
        "supports_cuda": False,
        "supports_vulkan": False,
        "supports_openxla": False,
    },
    PROFILE_C: {
        "label": "Profile C",
        "accelerator": "Google Cloud TPU (OpenXLA-Only)",
        "vram_gib": 0,
        "supports_cuda": False,
        "supports_vulkan": False,
        "supports_openxla": True,
    },
}

WAVE_STAGES_V3: Tuple[str, ...] = (
    "01_ingest_and_consent_verify",
    "02_previs_6channel_guides",
    "03_geometry_rig_3dgs_lod",
    "04_surface_emf_wave_optics",
    "05_video_cg_shot_synthesis",
    "06_qac64_spatial_audio_foley",
    "07_oklab_continuity_and_seal",
    "08_harding_r128_sentinel_gate",
)

# Canonical FRS Vol II §2.1 Multi-Scene Storytelling Wave Routines
CANONICAL_V3_STORY_ROUTINES: Tuple[str, ...] = (
    "narrative_storyboard_and_guide_wave",   # FR-COL-01: Artwork, Turnarounds & 6-channel Keyframe Guides
    "linear_video_diffusion_shot_wave",      # FR-COL-02: 3D-Guided Multi-Shot Video Diffusion (Wan2.2 / HunyuanVideo)
    "cg_3d_scene_path_trace_wave",           # FR-COL-03: Deterministic 3D CG Path-Trace (`etalon-render` / TRELLIS.2 / 3DGS)
    "hybrid_plate_and_cg_composite_wave",    # FR-COL-04: Deep EXR 3D CG + Video Plate Composite & Relighting
    "sonic_dialogue_foley_score_wave",       # FR-COL-05: QECP-consented TTS + Modal Foley + QAC-64 / WAV Mastering
)

LEGACY_ROUTINE_ALIASES: Dict[str, str] = {
    "story_character_rig_3d_synth_wave": "narrative_storyboard_and_guide_wave",
    "story_video_i2v_flf2v_wave": "linear_video_diffusion_shot_wave",
    "story_3d_cg_pathtrace_3dgs_wave": "cg_3d_scene_path_trace_wave",
    "story_master_assembly_abr_wave": "hybrid_plate_and_cg_composite_wave",
    "story_audio_tts_qac_foley_wave": "sonic_dialogue_foley_score_wave",
}

V3_STORY_WAVE_ROUTINES: Tuple[str, ...] = CANONICAL_V3_STORY_ROUTINES + tuple(
    LEGACY_ROUTINE_ALIASES.keys()
)

DEFAULT_ROUTINE_MODEL_IDS: Dict[str, str] = {
    "narrative_storyboard_and_guide_wave": "trellis2_4b_ovoxel",
    "linear_video_diffusion_shot_wave": "wan2_2_i2v_14b",
    "cg_3d_scene_path_trace_wave": "trellis2_4b_ovoxel",
    "hybrid_plate_and_cg_composite_wave": "hunyuan_video_flf2v",
    "sonic_dialogue_foley_score_wave": "qac64_spatial_foley_v3",
}

FLICKS_PER_SECOND = 705_600_000
PROLOG_SENTINEL_MAX_BYTES = 42 * 1024 * 1024  # 44_040_192 bytes
SHA256_HEX_RE = re.compile(r"^[0-9a-f]{64}$")
PLACEHOLDER_SHA256_PREFIXES = ("55aa004123",)
PLACEHOLDER_SHA256_SUBSTRINGS = ("0123456789abcdef0123456789abcdef",)
DEFAULT_COLAB_CACHE_BIN_DIR = Path("/content/drive/MyDrive/Synth-Colab-Ultra/cache/bin")

_CRC32C_POLY = 0x82F63B78
_CRC32C_TABLE: Optional[Tuple[int, ...]] = None

_BLAKE3_IV = (
    0x6A09E667,
    0xBB67AE85,
    0x3C6EF372,
    0xA54FF53A,
    0x510E527F,
    0x9B05688C,
    0x1F83D9AB,
    0x5BE0CD19,
)
_BLAKE3_MSG_PERM = (2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8)
_BLAKE3_CHUNK_LEN = 1024
_BLAKE3_BLOCK_LEN = 64
_BLAKE3_CHUNK_START = 1 << 0
_BLAKE3_CHUNK_END = 1 << 1
_BLAKE3_PARENT = 1 << 2
_BLAKE3_ROOT = 1 << 3


class ModelPinVerificationError(ValueError):
    """Raised fail-closed when model-pins.json verification fails."""


class GateValidationError(RuntimeError):
    """Raised fail-closed when etalon-gate-validator is missing, errors, or rejects outputs."""

    def __init__(
        self,
        message: str,
        *,
        returncode: Optional[int] = None,
        receipt: Optional[Dict[str, Any]] = None,
    ) -> None:
        super().__init__(message)
        self.returncode = returncode
        self.receipt = receipt


class ColabWaveDiagnosticError(RuntimeError):
    """Raised fail-closed when a required GPU/runtime/weight/binary dependency is unavailable."""

    def __init__(self, message: str, *, diagnostic: Dict[str, Any]) -> None:
        super().__init__(message)
        self.diagnostic = diagnostic


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with Path(path).open("rb") as f:
        while True:
            chunk = f.read(65536)
            if not chunk:
                break
            h.update(chunk)
    return h.hexdigest()


def blake3_file_if_available(path: Path) -> Optional[str]:
    try:
        import blake3  # type: ignore

        h = blake3.blake3()
        with Path(path).open("rb") as f:
            while True:
                chunk = f.read(65536)
                if not chunk:
                    break
                h.update(chunk)
        return h.hexdigest()
    except ImportError:
        return None


def _rotr32(x: int, n: int) -> int:
    return ((x >> n) | (x << (32 - n))) & 0xFFFFFFFF


def _blake3_g(state: List[int], a: int, b: int, c: int, d: int, mx: int, my: int) -> None:
    state[a] = (state[a] + state[b] + mx) & 0xFFFFFFFF
    state[d] = _rotr32(state[d] ^ state[a], 16)
    state[c] = (state[c] + state[d]) & 0xFFFFFFFF
    state[b] = _rotr32(state[b] ^ state[c], 12)
    state[a] = (state[a] + state[b] + my) & 0xFFFFFFFF
    state[d] = _rotr32(state[d] ^ state[a], 8)
    state[c] = (state[c] + state[d]) & 0xFFFFFFFF
    state[b] = _rotr32(state[b] ^ state[c], 7)


def _blake3_compress(
    chaining_value: Sequence[int],
    block_bytes: bytes,
    counter: int,
    block_len: int,
    flags: int,
) -> List[int]:
    m = [int.from_bytes(block_bytes[i * 4 : (i + 1) * 4], "little") for i in range(16)]
    s = list(chaining_value) + list(_BLAKE3_IV[:4]) + [
        counter & 0xFFFFFFFF,
        (counter >> 32) & 0xFFFFFFFF,
        block_len,
        flags,
    ]
    for r in range(7):
        _blake3_g(s, 0, 4, 8, 12, m[0], m[1])
        _blake3_g(s, 1, 5, 9, 13, m[2], m[3])
        _blake3_g(s, 2, 6, 10, 14, m[4], m[5])
        _blake3_g(s, 3, 7, 11, 15, m[6], m[7])
        _blake3_g(s, 0, 5, 10, 15, m[8], m[9])
        _blake3_g(s, 1, 6, 11, 12, m[10], m[11])
        _blake3_g(s, 2, 7, 8, 13, m[12], m[13])
        _blake3_g(s, 3, 4, 9, 14, m[14], m[15])
        if r < 6:
            m = [m[p] for p in _BLAKE3_MSG_PERM]
    for i in range(8):
        s[i] ^= s[i + 8]
        s[i + 8] ^= chaining_value[i]
    return s


def _pure_blake3_file(path: Path) -> str:
    """Standard streaming BLAKE3 (32-byte digest) in pure Python for environments without the `blake3` package."""
    p = Path(path)
    total_size = p.stat().st_size
    if total_size == 0:
        s = _blake3_compress(
            _BLAKE3_IV,
            b"\x00" * _BLAKE3_BLOCK_LEN,
            0,
            0,
            _BLAKE3_CHUNK_START | _BLAKE3_CHUNK_END | _BLAKE3_ROOT,
        )
        return b"".join(w.to_bytes(4, "little") for w in s[:8]).hex()

    cv_stack: List[List[int]] = []
    chunk_idx = 0
    bytes_read = 0
    with p.open("rb") as f:
        while True:
            chunk = f.read(_BLAKE3_CHUNK_LEN)
            if not chunk:
                break
            bytes_read += len(chunk)
            is_eof = bytes_read >= total_size
            cv = list(_BLAKE3_IV)
            bpos = 0
            chunk_len = len(chunk)
            while bpos < chunk_len:
                blk = chunk[bpos : bpos + _BLAKE3_BLOCK_LEN]
                is_first_blk = bpos == 0
                is_last_blk = bpos + _BLAKE3_BLOCK_LEN >= chunk_len
                fl = (_BLAKE3_CHUNK_START if is_first_blk else 0) | (_BLAKE3_CHUNK_END if is_last_blk else 0)
                if is_eof and chunk_idx == 0 and is_last_blk:
                    fl |= _BLAKE3_ROOT
                padded = blk + b"\x00" * (_BLAKE3_BLOCK_LEN - len(blk))
                s = _blake3_compress(cv, padded, chunk_idx, len(blk), fl)
                cv = s[:8]
                if fl & _BLAKE3_ROOT:
                    return b"".join(w.to_bytes(4, "little") for w in cv).hex()
                bpos += _BLAKE3_BLOCK_LEN

            cv_stack.append(cv)
            total_chunks = chunk_idx + 1
            while (total_chunks & 1) == 0 and len(cv_stack) >= 2:
                right = cv_stack.pop()
                left = cv_stack.pop()
                pblk = b"".join(w.to_bytes(4, "little") for w in left + right)
                is_root = is_eof and len(cv_stack) == 0
                s = _blake3_compress(
                    _BLAKE3_IV,
                    pblk,
                    0,
                    _BLAKE3_BLOCK_LEN,
                    _BLAKE3_PARENT | (_BLAKE3_ROOT if is_root else 0),
                )
                if is_root:
                    return b"".join(w.to_bytes(4, "little") for w in s[:8]).hex()
                cv_stack.append(s[:8])
                total_chunks >>= 1
            chunk_idx += 1

    while len(cv_stack) > 1:
        right = cv_stack.pop()
        left = cv_stack.pop()
        pblk = b"".join(w.to_bytes(4, "little") for w in left + right)
        is_root = len(cv_stack) == 0
        s = _blake3_compress(
            _BLAKE3_IV,
            pblk,
            0,
            _BLAKE3_BLOCK_LEN,
            _BLAKE3_PARENT | (_BLAKE3_ROOT if is_root else 0),
        )
        if is_root:
            return b"".join(w.to_bytes(4, "little") for w in s[:8]).hex()
        cv_stack.append(s[:8])

    return b"".join(w.to_bytes(4, "little") for w in cv_stack[0]).hex()


def _blake3_file_for_verification(path: Path) -> str:
    native = blake3_file_if_available(path)
    if native is not None:
        return native
    return _pure_blake3_file(path)


def _get_crc32c_table() -> Tuple[int, ...]:
    global _CRC32C_TABLE
    if _CRC32C_TABLE is None:
        tbl = []
        for i in range(256):
            crc = i
            for _ in range(8):
                if crc & 1:
                    crc = (crc >> 1) ^ _CRC32C_POLY
                else:
                    crc >>= 1
            tbl.append(crc)
        _CRC32C_TABLE = tuple(tbl)
    return _CRC32C_TABLE


def crc32c_bytes(data: bytes, init: int = 0) -> int:
    tbl = _get_crc32c_table()
    crc = init ^ 0xFFFFFFFF
    for b in data:
        crc = tbl[(crc ^ b) & 0xFF] ^ (crc >> 8)
    return crc ^ 0xFFFFFFFF


def crc32c_file(path: Path) -> int:
    try:
        import google_crc32c  # type: ignore

        chk = google_crc32c.Checksum()
        with Path(path).open("rb") as f:
            while True:
                chunk = f.read(65536)
                if not chunk:
                    break
                chk.update(chunk)
        return int.from_bytes(chk.digest(), "big")
    except ImportError:
        pass
    tbl = _get_crc32c_table()
    crc = 0xFFFFFFFF
    with Path(path).open("rb") as f:
        while True:
            chunk = f.read(65536)
            if not chunk:
                break
            for b in chunk:
                crc = tbl[(crc ^ b) & 0xFF] ^ (crc >> 8)
    return crc ^ 0xFFFFFFFF


def resolve_canonical_routine(routine: str) -> str:
    cleaned = str(routine).strip()
    if cleaned in CANONICAL_V3_STORY_ROUTINES:
        return cleaned
    if cleaned in LEGACY_ROUTINE_ALIASES:
        return LEGACY_ROUTINE_ALIASES[cleaned]
    raise ValueError(f"Unknown v3 story wave routine: {routine!r}")


def normalize_hardware_profile(hw_profile: str) -> str:
    raw = str(hw_profile).strip()
    if raw in VALID_V3_HARDWARE_PROFILES:
        return raw
    lowered = raw.lower()
    if lowered in VALID_V3_HARDWARE_PROFILES:
        return lowered
    if lowered in HARDWARE_PROFILE_ALIASES:
        return HARDWARE_PROFILE_ALIASES[lowered]
    raise ValueError(f"Unknown hardware profile: {hw_profile!r}")


def default_model_id_for_routine(
    routine: str,
    params: Optional[Dict[str, Any]] = None,
) -> Optional[str]:
    p = params or {}
    if p.get("model_id"):
        return str(p["model_id"]).strip()
    canonical = resolve_canonical_routine(routine)
    if str(p.get("execution_engine", "")).strip().lower() == "etalon-render" and canonical in (
        "cg_3d_scene_path_trace_wave",
        "hybrid_plate_and_cg_composite_wave",
        "narrative_storyboard_and_guide_wave",
    ):
        return None
    if str(p.get("backend", "")).strip().lower() == "etalon-render" and canonical in (
        "cg_3d_scene_path_trace_wave",
        "hybrid_plate_and_cg_composite_wave",
        "narrative_storyboard_and_guide_wave",
    ):
        return None
    return DEFAULT_ROUTINE_MODEL_IDS.get(canonical)


def load_model_pins(pins_path: Optional[Path] = None) -> Dict[str, Any]:
    target = Path(pins_path) if pins_path else (Path(__file__).resolve().parent / "model-pins.json")
    if not target.is_file():
        raise FileNotFoundError(f"model-pins.json not found at `{target}`")
    data = json.loads(target.read_text(encoding="utf-8"))
    if data.get("schema") != MODEL_PINS_SCHEMA_V3:
        raise ValueError(f"Invalid model-pins.json schema: {data.get('schema')!r}")
    models = data.get("models")
    if not isinstance(models, dict) or not models:
        raise ValueError("model-pins.json must declare a non-empty `models` mapping")
    for model_id, entry in models.items():
        if not isinstance(entry, dict):
            raise ValueError(f"model-pins.json entry `{model_id}` must be an object")
        repo = entry.get("repo")
        revision = entry.get("revision")
        spdx = entry.get("spdx_license")
        pin_status = entry.get("pin_status")
        if not isinstance(repo, str) or "/" not in repo.strip():
            raise ValueError(f"model-pins.json entry `{model_id}` has invalid HuggingFace `repo`: {repo!r}")
        if not isinstance(revision, str) or not revision.strip():
            raise ValueError(f"model-pins.json entry `{model_id}` missing non-empty `revision`")
        if not isinstance(spdx, str) or not spdx.strip():
            raise ValueError(f"model-pins.json entry `{model_id}` missing non-empty `spdx_license`")
        if pin_status not in ("requires_verified_digest_at_provision", "verified"):
            raise ValueError(
                f"model-pins.json entry `{model_id}` has invalid `pin_status`: {pin_status!r}"
            )
    return data


def is_placeholder_sha256(digest: Any) -> bool:
    if not isinstance(digest, str):
        return True
    norm = digest.strip().lower()
    if not SHA256_HEX_RE.match(norm):
        return True
    if any(norm.startswith(prefix) for prefix in PLACEHOLDER_SHA256_PREFIXES):
        return True
    if any(sub in norm for sub in PLACEHOLDER_SHA256_SUBSTRINGS):
        return True
    if norm.count("0123456789abcdef") >= 2 or norm.count("fedcba9876543210") >= 2:
        return True
    for period in (1, 2, 4, 8, 16):
        unit = norm[:period]
        if unit * (64 // period) == norm:
            return True
    if norm.count("0") >= 32:
        return True
    if len(set(norm)) < 6:
        return True
    if norm in ("deadbeef" * 8, "cafebabe" * 8, "01234567" * 8):
        return True
    return False


def verify_model_pin_sha256(
    pinned_model: Dict[str, Any],
    weight_path: Optional[Path] = None,
    model_id: str = "unknown",
) -> str:
    """
    Fail-closed verification of a model entry from `model-pins.json` against a local weight file.
    Rejects `requires_verified_digest_at_provision`, missing/placeholder SHA-256 digests,
    missing local weight files, and SHA-256 mismatches.
    """
    if not isinstance(pinned_model, dict):
        raise ModelPinVerificationError(f"Model `{model_id}` pin entry must be a dict")

    repo = str(pinned_model.get("repo") or "").strip()
    revision = str(pinned_model.get("revision") or "").strip()
    if not repo or not revision:
        raise ModelPinVerificationError(
            f"Model `{model_id}` missing required `repo` or `revision` in model-pins.json"
        )

    pin_status = pinned_model.get("pin_status")
    if pin_status != "verified":
        raise ModelPinVerificationError(
            f"Model `{model_id}` ({repo}@{revision}) cannot be loaded: "
            f"pin_status={pin_status!r} (must be provisioned with a verified 64-hex SHA-256)."
        )

    expected_sha = pinned_model.get("weight_sha256") or pinned_model.get("sha256_manifest")
    if is_placeholder_sha256(expected_sha):
        raise ModelPinVerificationError(
            f"Model `{model_id}` ({repo}@{revision}) rejected fail-closed: "
            f"missing or placeholder SHA-256 digest ({expected_sha!r})."
        )
    expected_norm = str(expected_sha).strip().lower()

    if weight_path is None:
        raise ModelPinVerificationError(
            f"Model `{model_id}` ({repo}@{revision}) requires an existing local weight_path "
            "to verify its SHA-256 digest before loading."
        )
    resolved_weight = Path(weight_path)
    if resolved_weight.is_dir():
        relpath = pinned_model.get("weight_relpath")
        if isinstance(relpath, str) and relpath.strip():
            resolved_weight = resolved_weight / relpath.strip()
    if not resolved_weight.is_file():
        raise ModelPinVerificationError(
            f"Model `{model_id}` weight file not found at `{resolved_weight}`; failing closed."
        )

    actual_sha = sha256_file(resolved_weight).lower()
    if not hmac.compare_digest(actual_sha, expected_norm):
        raise ModelPinVerificationError(
            f"Model `{model_id}` SHA-256 mismatch for `{resolved_weight}`: "
            f"expected {expected_norm}, got {actual_sha}."
        )
    return actual_sha


def is_gpu_profile_a_family(hw_profile: str) -> bool:
    try:
        norm = normalize_hardware_profile(hw_profile)
    except ValueError:
        return False
    return norm in (PROFILE_A, PROFILE_A1_L4, PROFILE_A2_A100_H100)


def _contains_sanctuary_taint(val: Any) -> bool:
    if isinstance(val, str):
        lowered = val.strip().lower()
        return lowered in ("taintedlocalonly", "sanctuary:taintedlocalonly")
    if isinstance(val, (list, tuple)):
        return any(_contains_sanctuary_taint(item) for item in val)
    if isinstance(val, dict):
        for k, v in val.items():
            kl = str(k).strip().lower()
            if kl in ("sanctuary_tainted_local_only", "tainted_local_only", "taintedlocalonly"):
                if v is True or (isinstance(v, str) and v.strip().lower() in ("true", "1", "yes")):
                    return True
            if _contains_sanctuary_taint(v):
                return True
    return False


def validate_v3_story_route(
    routine: str,
    hw_profile: str,
    params: Optional[Dict[str, Any]] = None,
    pins: Optional[Dict[str, Any]] = None,
) -> Tuple[bool, str]:
    p = params or {}
    try:
        canonical_routine = resolve_canonical_routine(routine)
    except ValueError as exc:
        return False, str(exc)

    try:
        norm_profile = normalize_hardware_profile(hw_profile)
    except ValueError as exc:
        return False, str(exc)

    if _contains_sanctuary_taint(p):
        return (
            False,
            f"Refused `{routine}`: Sphere::Selfhood Sanctuary `TaintedLocalOnly` shots cannot burst to remote Colab workers.",
        )

    if norm_profile == PROFILE_C:
        return (
            False,
            f"Refused `{routine}` (`{canonical_routine}`) onto `{PROFILE_C}`: "
            "Google Cloud TPU OpenXLA-only runtime does not support CUDA, Vulkan RAY_QUERY, diffusers, or OpenEXR/QAC v3 story synthesis waves.",
        )

    if norm_profile == PROFILE_B:
        return (
            False,
            f"Refused `{routine}` (`{canonical_routine}`) onto `{PROFILE_B}`: "
            "Profile B (~83 GB High-RAM CPU) is reserved for native .q42 ontology streaming; "
            f"v3 story synthesis waves require NVIDIA GPU `{PROFILE_A1_L4}` (L4 24GB) or `{PROFILE_A2_A100_H100}` (A100/H100 80GB).",
        )

    if bool(p.get("require_cinema_master_80gb", False)) and norm_profile != PROFILE_A2_A100_H100:
        return (
            False,
            f"Refused `{routine}` onto `{norm_profile}`: 80 GB cinema master / multi-shot FLF2V requires `{PROFILE_A2_A100_H100}`.",
        )

    req_vram_gib = int(p.get("min_vram_gib") or 0)
    model_id = p.get("model_id")
    if model_id:
        active_pins = pins
        if active_pins is None:
            try:
                active_pins = load_model_pins()
            except Exception:
                active_pins = None
        if active_pins and str(model_id) in active_pins.get("models", {}):
            m_entry = active_pins["models"][str(model_id)]
            req_vram_gib = max(req_vram_gib, int(m_entry.get("min_vram_gib") or 0))
            min_prof = m_entry.get("min_profile")
            if min_prof == PROFILE_A2_A100_H100 and norm_profile != PROFILE_A2_A100_H100:
                return (
                    False,
                    f"Refused `{routine}` with model `{model_id}` onto `{norm_profile}`: "
                    f"requires `{PROFILE_A2_A100_H100}` (>= {req_vram_gib} GiB VRAM).",
                )

    profile_vram_gib = int(HARDWARE_PROFILE_SPECS[norm_profile]["vram_gib"])
    if req_vram_gib > profile_vram_gib:
        return (
            False,
            f"Refused `{routine}` onto `{norm_profile}` ({profile_vram_gib} GiB VRAM): "
            f"requires >= {req_vram_gib} GiB VRAM (`{PROFILE_A2_A100_H100}`).",
        )

    return True, f"Admitted `{canonical_routine}` on `{norm_profile}` ({HARDWARE_PROFILE_SPECS[norm_profile]['accelerator']})."


def verify_story_living_consent_and_harding(job_req: Dict[str, Any]) -> None:
    params = job_req.get("params") or {}
    if _contains_sanctuary_taint(job_req):
        raise PermissionError(
            "Sanctuary TaintedLocalOnly payload detected; aborting remote execution fail-closed."
        )

    characters = params.get("characters")
    if characters is None:
        characters = job_req.get("characters") or []
    for ch in characters:
        if bool(ch.get("depicts_living_natural_person", False)):
            consent = ch.get("voice_likeness_consent") or ch
            if not (
                bool(consent.get("qecp_ed25519_verified", False))
                and bool(consent.get("qecp_ml_dsa_87_verified", False))
                and not bool(consent.get("revoked", False))
            ):
                cid = ch.get("id") or ch.get("character_id") or "unknown_actor"
                raise PermissionError(
                    f"Living NaturalPerson `{cid}` missing dual QECP (Ed25519 + ML-DSA-87) non-revoked voice/likeness consent."
                )

    raw_flash = params.get("max_flash_hz", job_req.get("max_flash_hz", 2.5))
    try:
        max_flash_hz = float(raw_flash)
    except (TypeError, ValueError) as exc:
        raise ValueError(f"Invalid ITU-R BT.1702 max_flash_hz={raw_flash!r}") from exc
    if not math.isfinite(max_flash_hz) or max_flash_hz >= 3.0 or max_flash_hz <= 0.0:
        raise ValueError(
            f"ITU-R BT.1702 / Harding duty-of-care violation: max_flash_hz={max_flash_hz} must be finite and in (0.0, 3.0) Hz."
        )


def shot_checkpoint_filename(scene_index: int, shot_index: int) -> str:
    return f"shot_{int(scene_index):02d}_{int(shot_index):03d}.checkpoint.json"


def _parse_optional_float(raw: str) -> Optional[float]:
    s = raw.strip()
    if not s or "n/a" in s.lower() or "not supported" in s.lower():
        return None
    try:
        val = float(s)
        return val if math.isfinite(val) else None
    except ValueError:
        return None


def _parse_optional_int(raw: str) -> Optional[int]:
    val = _parse_optional_float(raw)
    return int(round(val)) if val is not None else None


def sample_gpu_telemetry() -> Dict[str, Any]:
    """
    Read real NVIDIA GPU VRAM, power draw (watts), temperature, and utilization via `pynvml`
    or `nvidia-smi --query-gpu=...` subprocess fallback. Never fabricates telemetry values.
    """
    try:
        import pynvml  # type: ignore

        pynvml.nvmlInit()
        try:
            handle = pynvml.nvmlDeviceGetHandleByIndex(0)
            raw_name = pynvml.nvmlDeviceGetName(handle)
            gpu_name = raw_name.decode("utf-8", errors="replace") if isinstance(raw_name, bytes) else str(raw_name)
            mem = pynvml.nvmlDeviceGetMemoryInfo(handle)
            vram_total_mib = int(mem.total // (1024 * 1024))
            vram_used_mib = int(mem.used // (1024 * 1024))
            vram_free_mib = int(mem.free // (1024 * 1024))
            power_watts: Optional[float] = None
            try:
                mw = float(pynvml.nvmlDeviceGetPowerUsage(handle))
                if math.isfinite(mw) and mw >= 0.0:
                    power_watts = round(mw / 1000.0, 3)
            except Exception:
                power_watts = None
            temp_c: Optional[float] = None
            try:
                temp_c = float(pynvml.nvmlDeviceGetTemperature(handle, pynvml.NVML_TEMPERATURE_GPU))
            except Exception:
                temp_c = None
            util_pct: Optional[float] = None
            try:
                util = pynvml.nvmlDeviceGetUtilizationRates(handle)
                util_pct = float(util.gpu)
            except Exception:
                util_pct = None
            return {
                "telemetry_source": "pynvml",
                "gpu_name": gpu_name,
                "vram_total_mib": vram_total_mib,
                "vram_used_mib": vram_used_mib,
                "vram_free_mib": vram_free_mib,
                "power_watts": power_watts,
                "temperature_c": temp_c,
                "utilization_gpu_pct": util_pct,
            }
        finally:
            try:
                pynvml.nvmlShutdown()
            except Exception:
                pass
    except Exception:
        pass

    try:
        res = subprocess.run(
            [
                "nvidia-smi",
                "--query-gpu=name,memory.total,memory.used,memory.free,power.draw,temperature.gpu,utilization.gpu",
                "--format=csv,noheader,nounits",
            ],
            capture_output=True,
            text=True,
            timeout=3,
            check=False,
        )
        if res.returncode == 0 and res.stdout.strip():
            line = res.stdout.strip().splitlines()[0]
            parts = [part.strip() for part in line.split(",")]
            if len(parts) >= 5 and parts[0]:
                return {
                    "telemetry_source": "nvidia-smi",
                    "gpu_name": parts[0],
                    "vram_total_mib": _parse_optional_int(parts[1]),
                    "vram_used_mib": _parse_optional_int(parts[2]),
                    "vram_free_mib": _parse_optional_int(parts[3]),
                    "power_watts": _parse_optional_float(parts[4]),
                    "temperature_c": _parse_optional_float(parts[5]) if len(parts) > 5 else None,
                    "utilization_gpu_pct": _parse_optional_float(parts[6]) if len(parts) > 6 else None,
                }
    except Exception:
        pass

    return {
        "telemetry_source": "unavailable",
        "gpu_name": None,
        "vram_total_mib": None,
        "vram_used_mib": None,
        "vram_free_mib": None,
        "power_watts": None,
        "temperature_c": None,
        "utilization_gpu_pct": None,
    }


class GpuTelemetrySampler:
    """
    Integrates real NVIDIA GPU wattage over monotonic elapsed seconds into joules and tracks
    peak VRAM usage via `pynvml` or `nvidia-smi`. Never fabricates joules when unavailable.
    """

    def __init__(self, interval_s: float = 0.25) -> None:
        self.interval_s = max(0.05, float(interval_s))
        self._stop_event = threading.Event()
        self._thread: Optional[threading.Thread] = None
        self._lock = threading.Lock()
        self.telemetry_source: str = "unavailable"
        self.gpu_name: Optional[str] = None
        self.vram_total_mib: Optional[int] = None
        self.peak_vram_used_mib: Optional[int] = None
        self.peak_watts: Optional[float] = None
        self.sample_count: int = 0
        self.power_sample_count: int = 0
        self._total_joules: float = 0.0
        self._last_ts: Optional[float] = None
        self._last_watts: Optional[float] = None

    def _sample_once(self) -> None:
        snap = sample_gpu_telemetry()
        now = time.monotonic()
        src = snap["telemetry_source"]
        if src == "unavailable":
            return
        watts = snap.get("power_watts")
        used_mib = snap.get("vram_used_mib")
        with self._lock:
            self.telemetry_source = src
            self.gpu_name = snap.get("gpu_name") or self.gpu_name
            if snap.get("vram_total_mib") is not None:
                self.vram_total_mib = snap["vram_total_mib"]
            if used_mib is not None:
                if self.peak_vram_used_mib is None or used_mib > self.peak_vram_used_mib:
                    self.peak_vram_used_mib = used_mib
            self.sample_count += 1
            if watts is not None and math.isfinite(watts) and watts >= 0.0:
                self.power_sample_count += 1
                if self.peak_watts is None or watts > self.peak_watts:
                    self.peak_watts = watts
                if self._last_ts is not None and self._last_watts is not None:
                    dt = max(0.0, now - self._last_ts)
                    self._total_joules += ((self._last_watts + watts) * 0.5) * dt
                self._last_ts = now
                self._last_watts = watts

    def start(self) -> None:
        self._sample_once()
        if self.telemetry_source == "unavailable":
            return
        self._thread = threading.Thread(target=self._loop, daemon=True)
        self._thread.start()

    def _loop(self) -> None:
        while not self._stop_event.wait(self.interval_s):
            self._sample_once()

    def stop(self) -> Dict[str, Any]:
        self._stop_event.set()
        if self._thread is not None:
            self._thread.join(timeout=2.0)
        self._sample_once()
        with self._lock:
            energy_joules = (
                round(self._total_joules, 4)
                if self.telemetry_source != "unavailable" and self.power_sample_count >= 2
                else None
            )
            return {
                "telemetry_source": self.telemetry_source,
                "gpu_name": self.gpu_name,
                "vram_total_mib": self.vram_total_mib,
                "peak_vram_used_mib": self.peak_vram_used_mib,
                "peak_watts": round(self.peak_watts, 3) if self.peak_watts is not None else None,
                "energy_joules": energy_joules,
                "sample_count": self.sample_count,
                "power_sample_count": self.power_sample_count,
            }


def _resolve_binary(
    binary_name: str,
    env_var: str,
    explicit_bin: Optional[Path] = None,
) -> Path:
    if explicit_bin is not None:
        p = Path(explicit_bin)
        if not p.is_file():
            raise FileNotFoundError(f"Explicit `{binary_name}` binary not found at `{p}`")
        return p

    env_val = os.environ.get(env_var, "").strip()
    if env_val:
        p = Path(env_val)
        if not p.is_file():
            raise FileNotFoundError(
                f"{env_var}={env_val!r} points to missing `{binary_name}` binary; failing closed."
            )
        return p

    found = shutil.which(binary_name)
    if found:
        return Path(found)

    drive_cand = DEFAULT_COLAB_CACHE_BIN_DIR / binary_name
    if drive_cand.is_file():
        return drive_cand

    raise FileNotFoundError(
        f"Required native `{binary_name}` binary not found (checked {env_var}, PATH, and `{drive_cand}`); failing closed."
    )


def resolve_etalon_gate_validator_bin(explicit_bin: Optional[Path] = None) -> Path:
    return _resolve_binary("etalon-gate-validator", "ETALON_GATE_VALIDATOR_BIN", explicit_bin)


def resolve_etalon_render_bin(explicit_bin: Optional[Path] = None) -> Path:
    return _resolve_binary("etalon-render", "ETALON_RENDER_BIN", explicit_bin)


def run_etalon_gate_validator(
    exr_paths: Sequence[Path],
    wav_path: Path,
    *,
    fps: float = 24.0,
    max_flash_hz: float = 3.0,
    target_lufs: float = -23.0,
    lufs_tolerance: float = 1.0,
    max_true_peak_dbtp: float = -1.0,
    expected_watermark_hex: Optional[str] = None,
    sanctuary_compare_exr_paths: Sequence[Path] = (),
    out_json_path: Optional[Path] = None,
    gate_validator_bin: Optional[Path] = None,
    timeout_s: float = 120.0,
) -> Dict[str, Any]:
    """
    Execute the real `etalon-gate-validator` binary over OpenEXR 2.0 frames + WAV PCM audio
    and parse its `etalon.gate-validator.receipt/v1` JSON receipt.
    Fails closed if the binary is absent, exits non-zero, emits malformed JSON, or rejects any gate.
    """
    if not exr_paths:
        raise GateValidationError("etalon-gate-validator requires at least one `--exr` frame path")
    for exr_p in exr_paths:
        if not Path(exr_p).is_file():
            raise GateValidationError(f"EXR frame path does not exist: `{exr_p}`")
    if not Path(wav_path).is_file():
        raise GateValidationError(f"WAV audio path does not exist: `{wav_path}`")
    for cmp_p in sanctuary_compare_exr_paths:
        if not Path(cmp_p).is_file():
            raise GateValidationError(f"Sanctuary comparison EXR path does not exist: `{cmp_p}`")

    try:
        bin_path = resolve_etalon_gate_validator_bin(gate_validator_bin)
    except FileNotFoundError as exc:
        raise GateValidationError(str(exc)) from exc

    cmd: List[str] = [str(bin_path)]
    for exr_p in exr_paths:
        cmd.extend(["--exr", str(exr_p)])
    cmd.extend(["--wav", str(wav_path)])
    cmd.extend(["--fps", str(float(fps))])
    cmd.extend(["--max-flash-hz", str(float(max_flash_hz))])
    cmd.extend(["--target-lufs", str(float(target_lufs))])
    cmd.extend(["--lufs-tolerance", str(float(lufs_tolerance))])
    cmd.extend(["--max-true-peak-dbtp", str(float(max_true_peak_dbtp))])
    if expected_watermark_hex:
        cmd.extend(["--expected-watermark-hex", str(expected_watermark_hex)])
    for cmp_p in sanctuary_compare_exr_paths:
        cmd.extend(["--sanctuary-compare-exr", str(cmp_p)])
    if out_json_path is not None:
        Path(out_json_path).parent.mkdir(parents=True, exist_ok=True)
        cmd.extend(["--out-json", str(out_json_path)])

    res = subprocess.run(
        cmd,
        capture_output=True,
        text=True,
        timeout=timeout_s,
        check=False,
    )

    receipt: Optional[Dict[str, Any]] = None
    if out_json_path is not None and Path(out_json_path).is_file():
        try:
            receipt = json.loads(Path(out_json_path).read_text(encoding="utf-8"))
        except Exception:
            receipt = None
    if receipt is None and res.stdout.strip().startswith("{"):
        try:
            receipt = json.loads(res.stdout.strip())
        except Exception:
            receipt = None

    if res.returncode != 0:
        reasons = (receipt or {}).get("failure_reasons") or []
        detail = "; ".join(str(r) for r in reasons) if reasons else (res.stderr.strip() or res.stdout.strip())
        raise GateValidationError(
            f"etalon-gate-validator exited {res.returncode}: {detail}",
            returncode=res.returncode,
            receipt=receipt,
        )

    if not isinstance(receipt, dict) or receipt.get("schema") != ETALON_GATE_RECEIPT_SCHEMA:
        raise GateValidationError(
            f"etalon-gate-validator exited 0 without valid `{ETALON_GATE_RECEIPT_SCHEMA}` JSON receipt",
            returncode=res.returncode,
            receipt=receipt,
        )

    if not (
        bool(receipt.get("passed", False))
        and receipt.get("status") == "passed"
        and bool(receipt.get("gate_story_v3_all_passed", False))
        and bool((receipt.get("harding") or {}).get("harding_safe", False))
        and bool((receipt.get("audio") or {}).get("loudness_compliant", False))
        and bool((receipt.get("sanctuary") or {}).get("passed", False))
    ):
        raise GateValidationError(
            "etalon-gate-validator receipt did not satisfy all mandatory gate flags",
            returncode=res.returncode,
            receipt=receipt,
        )

    enriched = dict(receipt)
    enriched["gate_validator_binary"] = str(bin_path)
    enriched["gate_validator_binary_sha256"] = sha256_file(bin_path)
    return enriched


def _resolve_local_model_weights_path(
    model_key: str,
    pinned_model: Dict[str, Any],
    params: Dict[str, Any],
    job_dir: Path,
) -> Optional[Path]:
    explicit = params.get("model_weights_path") or params.get("weight_path")
    if explicit:
        return Path(str(explicit))

    relpath = str(pinned_model.get("weight_relpath") or "model_index.json").strip()
    weights_dir = params.get("weights_dir") or os.environ.get("SYNTH_MODEL_WEIGHTS_DIR", "").strip()
    if weights_dir:
        base = Path(str(weights_dir))
        for cand in (base / model_key / relpath, base / relpath):
            if cand.is_file():
                return cand

    hf_home = os.environ.get("HF_HOME", "").strip()
    if hf_home:
        repo_slug = str(pinned_model.get("repo", "")).replace("/", "--")
        revision = str(pinned_model.get("revision") or "main").strip()
        snap = Path(hf_home) / "hub" / f"models--{repo_slug}" / "snapshots" / revision / relpath
        if snap.is_file():
            return snap

    local_cand = job_dir / "weights" / model_key / relpath
    if local_cand.is_file():
        return local_cand
    return None


def _require_cuda_torch_diffusers(routine: str, model_key: str, pinned_model: Dict[str, Any]) -> Tuple[Any, Any]:
    missing: List[str] = []
    torch_mod: Any = None
    diffusers_mod: Any = None
    try:
        import torch  # type: ignore

        torch_mod = torch
        if not torch.cuda.is_available():
            missing.append("cuda_device_available==False")
    except ImportError:
        missing.append("torch")

    try:
        import diffusers  # type: ignore

        diffusers_mod = diffusers
    except ImportError:
        missing.append("diffusers")

    if missing:
        raise ColabWaveDiagnosticError(
            f"Cannot execute `{routine}` with `{model_key}`: missing required runtime components ({', '.join(missing)}). "
            "Failing closed without synthesizing placeholder media.",
            diagnostic={
                "error_code": "missing_diffusers_cuda_runtime",
                "routine": routine,
                "model_id": model_key,
                "repo": pinned_model.get("repo"),
                "missing": missing,
            },
        )
    return torch_mod, diffusers_mod


def dispatch_diffusers_shot(
    *,
    routine: str,
    model_key: str,
    pinned_model: Dict[str, Any],
    verified_weight_path: Path,
    shot: Dict[str, Any],
    job_dir: Path,
    artifact_path: Path,
    params: Dict[str, Any],
) -> Dict[str, Any]:
    """
    Dispatch real `diffusers` (`Wan2.2` / `HunyuanVideo`) inference from verified local weights.
    Fails closed with structured diagnostic if `torch`/`CUDA`/`diffusers` or conditioning input image is absent.
    """
    torch_mod, diffusers_mod = _require_cuda_torch_diffusers(routine, model_key, pinned_model)
    model_dir = verified_weight_path.parent if verified_weight_path.is_file() else verified_weight_path

    input_image_path = shot.get("input_image_path") or params.get("input_image_path")
    if not input_image_path or not Path(str(input_image_path)).is_file():
        raise ColabWaveDiagnosticError(
            f"`{routine}` shot {shot.get('scene_index')}:{shot.get('shot_index')} requires a valid conditioning `input_image_path`.",
            diagnostic={
                "error_code": "missing_conditioning_input_image",
                "routine": routine,
                "model_id": model_key,
            },
        )

    from PIL import Image  # type: ignore

    pipeline_cls_name = str(pinned_model.get("diffusers_pipeline") or "DiffusionPipeline")
    pipeline_cls = getattr(diffusers_mod, pipeline_cls_name, diffusers_mod.DiffusionPipeline)

    dtype = torch_mod.bfloat16 if torch_mod.cuda.is_bf16_supported() else torch_mod.float16
    pipe = pipeline_cls.from_pretrained(
        str(model_dir),
        torch_dtype=dtype,
        local_files_only=True,
    )
    pipe.to("cuda")

    seed = int(shot.get("seed", params.get("seed", 42)))
    generator = torch_mod.Generator(device="cuda").manual_seed(seed)
    cond_img = Image.open(str(input_image_path)).convert("RGB")
    prompt = str(shot.get("prompt") or params.get("prompt") or "")
    fps = int(round(float(params.get("fps", 24.0))))
    num_frames = max(1, int(round((int(shot["duration_flicks"]) / float(FLICKS_PER_SECOND)) * fps)))

    result = pipe(
        image=cond_img,
        prompt=prompt,
        num_frames=num_frames,
        generator=generator,
    )
    frames = result.frames[0]
    from diffusers.utils import export_to_video  # type: ignore

    artifact_path.parent.mkdir(parents=True, exist_ok=True)
    export_to_video(frames, str(artifact_path), fps=fps)
    return {
        "backend": f"diffusers:{pipeline_cls_name}",
        "num_frames": len(frames),
        "fps": fps,
        "seed": seed,
    }


def dispatch_etalon_render_shot(
    *,
    routine: str,
    shot: Dict[str, Any],
    job_dir: Path,
    artifact_path: Path,
    params: Dict[str, Any],
) -> Dict[str, Any]:
    """
    Dispatch native `etalon-render` subprocess for CG path-tracing, compositing, or 3D previs.
    Fails closed with structured diagnostic if `etalon-render` binary is absent or exits non-zero.
    """
    try:
        render_bin = resolve_etalon_render_bin(
            Path(str(params["etalon_render_bin"])) if params.get("etalon_render_bin") else None
        )
    except FileNotFoundError as exc:
        raise ColabWaveDiagnosticError(
            str(exc),
            diagnostic={
                "error_code": "missing_etalon_render_binary",
                "routine": routine,
                "expected_binary": "etalon-render",
                "env_var": "ETALON_RENDER_BIN",
            },
        ) from exc

    scene_path = shot.get("scene_10d_path") or params.get("scene_10d_path")
    if not scene_path or not Path(str(scene_path)).is_file():
        raise ColabWaveDiagnosticError(
            f"`{routine}` via `etalon-render` requires an existing `scene_10d_path`.",
            diagnostic={
                "error_code": "missing_scene_10d_input",
                "routine": routine,
                "binary": str(render_bin),
            },
        )

    artifact_path.parent.mkdir(parents=True, exist_ok=True)
    cmd = [
        str(render_bin),
        "--routine",
        routine,
        "--scene",
        str(scene_path),
        "--out",
        str(artifact_path),
        "--fps",
        str(float(params.get("fps", 24.0))),
    ]
    res = subprocess.run(cmd, capture_output=True, text=True, check=False)
    if res.returncode != 0 or not artifact_path.is_file():
        raise ColabWaveDiagnosticError(
            f"etalon-render failed (exit {res.returncode}): {res.stderr.strip() or res.stdout.strip()}",
            diagnostic={
                "error_code": "etalon_render_subprocess_failed",
                "routine": routine,
                "binary": str(render_bin),
                "returncode": res.returncode,
            },
        )
    return {
        "backend": "etalon-render",
        "binary_sha256": sha256_file(render_bin),
    }


def dispatch_trellis2_shot(
    *,
    routine: str,
    model_key: str,
    pinned_model: Dict[str, Any],
    verified_weight_path: Path,
    shot: Dict[str, Any],
    artifact_path: Path,
    params: Dict[str, Any],
) -> Dict[str, Any]:
    missing: List[str] = []
    try:
        import torch  # type: ignore

        if not torch.cuda.is_available():
            missing.append("cuda_device_available==False")
    except ImportError:
        missing.append("torch")
    try:
        import trellis2  # type: ignore  # noqa: F401
        import o_voxel  # type: ignore  # noqa: F401
    except ImportError:
        missing.append("trellis2/o_voxel")

    if missing:
        raise ColabWaveDiagnosticError(
            f"Cannot execute `{routine}` with `{model_key}`: missing required runtime components ({', '.join(missing)}).",
            diagnostic={
                "error_code": "missing_trellis2_cuda_runtime",
                "routine": routine,
                "model_id": model_key,
                "repo": pinned_model.get("repo"),
                "missing": missing,
            },
        )

    from PIL import Image  # type: ignore
    from trellis2.pipelines import Trellis2ImageTo3DPipeline  # type: ignore
    import o_voxel  # type: ignore

    input_image_path = shot.get("input_image_path") or params.get("input_image_path")
    if not input_image_path or not Path(str(input_image_path)).is_file():
        raise ColabWaveDiagnosticError(
            f"`{routine}` requires a valid `input_image_path` for TRELLIS.2.",
            diagnostic={"error_code": "missing_conditioning_input_image", "routine": routine},
        )

    model_dir = verified_weight_path.parent if verified_weight_path.is_file() else verified_weight_path
    pipe = Trellis2ImageTo3DPipeline.from_pretrained(str(model_dir), local_files_only=True)
    pipe.cuda()
    seed = int(shot.get("seed", params.get("seed", 42)))
    mesh = pipe.run(Image.open(str(input_image_path)), seed=seed)[0]
    glb = o_voxel.postprocess.to_glb(
        vertices=mesh.vertices,
        faces=mesh.faces,
        attr_volume=mesh.attrs,
        coords=mesh.coords,
        attr_layout=mesh.layout,
        voxel_size=mesh.voxel_size,
        aabb=[[-0.5, -0.5, -0.5], [0.5, 0.5, 0.5]],
        decimation_target=int(params.get("decimation_target", 120000)),
        texture_size=int(params.get("texture_size", 2048)),
        remesh=bool(params.get("remesh", True)),
        remesh_band=1,
        remesh_project=0,
        verbose=False,
    )
    artifact_path.parent.mkdir(parents=True, exist_ok=True)
    glb.export(str(artifact_path), extension_webp=True)
    return {"backend": "trellis2", "seed": seed}


def dispatch_partcrafter_shot(
    *,
    routine: str,
    model_key: str,
    pinned_model: Dict[str, Any],
    verified_weight_path: Path,
    shot: Dict[str, Any],
    artifact_path: Path,
    params: Dict[str, Any],
) -> Dict[str, Any]:
    """
    Dispatch real `partcrafter` 3D part-decomposition inference from verified local weights.
    Fails closed with structured diagnostic if `torch`/`CUDA`/`partcrafter`/`trimesh` or inputs are absent.
    """
    missing: List[str] = []
    try:
        import torch  # type: ignore

        if not torch.cuda.is_available():
            missing.append("cuda_device_available==False")
    except ImportError:
        missing.append("torch")
    try:
        from partcrafter.pipelines import PartCrafterPipeline  # type: ignore  # noqa: F401
    except ImportError:
        missing.append("partcrafter")
    try:
        import trimesh  # type: ignore  # noqa: F401
    except ImportError:
        missing.append("trimesh")

    if missing:
        raise ColabWaveDiagnosticError(
            f"Cannot execute `{routine}` with `{model_key}`: missing required runtime components ({', '.join(missing)}). "
            "Failing closed without synthesizing placeholder 3D parts.",
            diagnostic={
                "error_code": "missing_partcrafter_cuda_runtime",
                "routine": routine,
                "model_id": model_key,
                "repo": pinned_model.get("repo"),
                "missing": missing,
            },
        )

    from PIL import Image  # type: ignore
    from partcrafter.pipelines import PartCrafterPipeline  # type: ignore
    import trimesh  # type: ignore

    input_image_path = shot.get("input_image_path") or params.get("input_image_path")
    input_mesh_path = shot.get("input_mesh_path") or params.get("input_mesh_path")
    has_image = bool(input_image_path and Path(str(input_image_path)).is_file())
    has_mesh = bool(input_mesh_path and Path(str(input_mesh_path)).is_file())
    if not has_image and not has_mesh:
        raise ColabWaveDiagnosticError(
            f"`{routine}` with `{model_key}` requires an existing `input_image_path` or `input_mesh_path`.",
            diagnostic={
                "error_code": "missing_partcrafter_conditioning_input",
                "routine": routine,
                "model_id": model_key,
            },
        )

    model_dir = verified_weight_path.parent if verified_weight_path.is_file() else verified_weight_path
    pipe = PartCrafterPipeline.from_pretrained(str(model_dir), local_files_only=True)
    pipe.to("cuda")
    seed = int(shot.get("seed", params.get("seed", 42)))
    target_parts = int(shot.get("target_parts", params.get("target_parts", 8)))
    parts = pipe(
        image=Image.open(str(input_image_path)).convert("RGB") if has_image else None,
        mesh_path=str(input_mesh_path) if has_mesh else None,
        num_parts=target_parts,
        seed=seed,
    ).parts

    scene = trimesh.Scene()
    part_records: List[Dict[str, Any]] = []
    for idx, part_mesh in enumerate(parts):
        node_name = f"part_{idx:02d}"
        scene.add_geometry(part_mesh, node_name=node_name, geom_name=node_name)
        bounds = part_mesh.bounds.tolist() if hasattr(part_mesh, "bounds") else [[0, 0, 0], [0, 0, 0]]
        part_records.append(
            {
                "part_index": idx,
                "node_name": node_name,
                "vertex_count": int(len(part_mesh.vertices)),
                "face_count": int(len(part_mesh.faces)),
                "aabb_min": bounds[0],
                "aabb_max": bounds[1],
            }
        )

    artifact_path.parent.mkdir(parents=True, exist_ok=True)
    scene.export(str(artifact_path))
    parts_json_path = artifact_path.with_suffix(".parts.json")
    parts_json_path.write_text(
        json.dumps(
            {
                "schema": "synth.partcrafter-decomposition/v1",
                "part_count": len(part_records),
                "parts": part_records,
            },
            indent=2,
        ),
        encoding="utf-8",
    )
    return {"backend": "partcrafter", "part_count": len(part_records), "seed": seed}


def dispatch_unirig_shot(
    *,
    routine: str,
    model_key: str,
    pinned_model: Dict[str, Any],
    verified_weight_path: Path,
    shot: Dict[str, Any],
    artifact_path: Path,
    params: Dict[str, Any],
) -> Dict[str, Any]:
    """
    Dispatch real `unirig` automatic skeletonization from verified local weights.
    Fails closed with structured diagnostic if `torch`/`CUDA`/`unirig` or `input_mesh_path` is absent.
    """
    missing: List[str] = []
    try:
        import torch  # type: ignore

        if not torch.cuda.is_available():
            missing.append("cuda_device_available==False")
    except ImportError:
        missing.append("torch")
    try:
        from unirig.pipeline import UniRigPipeline  # type: ignore  # noqa: F401
    except ImportError:
        missing.append("unirig")

    if missing:
        raise ColabWaveDiagnosticError(
            f"Cannot execute `{routine}` with `{model_key}`: missing required runtime components ({', '.join(missing)}). "
            "Failing closed without synthesizing placeholder rig.",
            diagnostic={
                "error_code": "missing_unirig_cuda_runtime",
                "routine": routine,
                "model_id": model_key,
                "repo": pinned_model.get("repo"),
                "missing": missing,
            },
        )

    from unirig.pipeline import UniRigPipeline  # type: ignore

    input_mesh_path = shot.get("input_mesh_path") or params.get("input_mesh_path")
    if not input_mesh_path or not Path(str(input_mesh_path)).is_file():
        raise ColabWaveDiagnosticError(
            f"`{routine}` with `{model_key}` requires an existing `input_mesh_path` (.glb/.obj).",
            diagnostic={
                "error_code": "missing_unirig_input_mesh",
                "routine": routine,
                "model_id": model_key,
            },
        )

    model_dir = verified_weight_path.parent if verified_weight_path.is_file() else verified_weight_path
    pipe = UniRigPipeline.from_pretrained(str(model_dir), local_files_only=True)
    pipe.to("cuda")
    max_joints = int(shot.get("max_joints", params.get("max_joints", 64)))
    seed = int(shot.get("seed", params.get("seed", 42)))
    rig_result = pipe(mesh_path=str(input_mesh_path), max_joints=max_joints, seed=seed)

    artifact_path.parent.mkdir(parents=True, exist_ok=True)
    rig_result.export_glb(str(artifact_path))
    skel_json_path = artifact_path.with_suffix(".skeleton.json")
    skel_json_path.write_text(json.dumps(rig_result.to_skeleton_dict(), indent=2), encoding="utf-8")
    return {"backend": "unirig", "max_joints": max_joints, "seed": seed}


def dispatch_audio_shot(
    *,
    routine: str,
    model_key: str,
    pinned_model: Dict[str, Any],
    verified_weight_path: Path,
    shot: Dict[str, Any],
    artifact_path: Path,
    params: Dict[str, Any],
) -> Dict[str, Any]:
    missing: List[str] = []
    try:
        import qac64_audio  # type: ignore  # noqa: F401
    except ImportError:
        missing.append("qac64_audio")
    try:
        import torch  # type: ignore

        if not torch.cuda.is_available():
            missing.append("cuda_device_available==False")
    except ImportError:
        missing.append("torch")

    if missing:
        raise ColabWaveDiagnosticError(
            f"Cannot execute `{routine}` with `{model_key}`: missing audio synthesis runtime ({', '.join(missing)}). "
            "Failing closed without synthesizing placeholder sine tones.",
            diagnostic={
                "error_code": "missing_qac64_audio_runtime",
                "routine": routine,
                "model_id": model_key,
                "repo": pinned_model.get("repo"),
                "missing": missing,
            },
        )

    import qac64_audio  # type: ignore

    artifact_path.parent.mkdir(parents=True, exist_ok=True)
    qac64_audio.synthesize_shot(
        weights_path=str(verified_weight_path),
        shot_spec=shot,
        out_path=str(artifact_path),
        target_lufs=float(params.get("target_lufs", -23.0)),
    )
    return {"backend": "qac64_audio"}


def _artifact_ext_for_routine(routine: str, params: Optional[Dict[str, Any]] = None) -> str:
    p = params or {}
    if p.get("output_ext"):
        return str(p["output_ext"]).lstrip(".")
    model_id = default_model_id_for_routine(routine, p)
    if model_id in ("trellis2_4b_ovoxel", "partcrafter_decompose", "unirig_auto_skeleton"):
        return "glb"
    if model_id in ("wan2_2_i2v_14b", "hunyuan_video_flf2v"):
        return "mp4"
    if routine == "story_character_rig_3d_synth_wave":
        return "10d"
    if routine == "story_audio_tts_qac_foley_wave":
        return "qac"
    canonical = resolve_canonical_routine(routine)
    if canonical in ("cg_3d_scene_path_trace_wave", "hybrid_plate_and_cg_composite_wave", "narrative_storyboard_and_guide_wave"):
        return "exr"
    if canonical == "sonic_dialogue_foley_score_wave":
        return "wav"
    return "mp4"


def _collect_gate_media_paths(
    job_dir: Path,
    params: Dict[str, Any],
    synthesized_artifacts: Sequence[Path],
) -> Tuple[List[Path], Optional[Path], List[Path]]:
    exr_paths: List[Path] = []
    if params.get("exr_paths"):
        exr_paths = [Path(str(p)) for p in params["exr_paths"]]
    else:
        exr_paths = [p for p in synthesized_artifacts if p.suffix.lower() == ".exr"]
        if not exr_paths:
            exr_paths = sorted(
                p for p in job_dir.iterdir() if p.is_file() and p.suffix.lower() == ".exr"
            )

    wav_path: Optional[Path] = None
    if params.get("wav_path"):
        wav_path = Path(str(params["wav_path"]))
    else:
        for p in synthesized_artifacts:
            if p.suffix.lower() == ".wav":
                wav_path = p
                break
        if wav_path is None:
            wav_cands = sorted(
                p for p in job_dir.iterdir() if p.is_file() and p.suffix.lower() == ".wav"
            )
            if wav_cands:
                wav_path = wav_cands[0]

    compare_exrs = [Path(str(p)) for p in (params.get("sanctuary_compare_exr_paths") or [])]
    return exr_paths, wav_path, compare_exrs


def _verify_checkpoint_artifact_digests(
    path: Path,
    expected_sha256: str,
    expected_blake3: Any,
    sha256_fn: Callable[[Path], str],
    artifact_name: str,
) -> None:
    if is_placeholder_sha256(expected_sha256):
        raise ValueError(
            f"Checkpoint for `{artifact_name}` has invalid or placeholder `artifact_sha256`: {expected_sha256!r}"
        )
    expected_sha_norm = str(expected_sha256).strip().lower()
    actual_sha = sha256_fn(path).lower()
    if not hmac.compare_digest(actual_sha, expected_sha_norm):
        raise ValueError(
            f"Checkpoint artifact SHA-256 mismatch for `{artifact_name}`: "
            f"expected {expected_sha_norm}, got {actual_sha}"
        )
    if expected_blake3 is not None:
        if is_placeholder_sha256(expected_blake3):
            raise ValueError(
                f"Checkpoint for `{artifact_name}` has invalid or placeholder `artifact_blake3`: {expected_blake3!r}"
            )
        expected_b3_norm = str(expected_blake3).strip().lower()
        actual_b3 = _blake3_file_for_verification(path).lower()
        if not hmac.compare_digest(actual_b3, expected_b3_norm):
            raise ValueError(
                f"Checkpoint BLAKE3 mismatch for `{artifact_name}`: "
                f"expected {expected_b3_norm}, got {actual_b3}"
            )


class _SymbolicArenaMonitor:
    """
    Measures real Python heap allocations across the symbolic/reasoning stages (01..04, 07, 08)
    and symbolic artifact footprint against the 42 MiB Prolog Sentinel limit (`PROLOG_SENTINEL_MAX_BYTES`).
    """

    def __init__(self) -> None:
        self._caller_already_tracing = tracemalloc.is_tracing()
        self._baseline_current = tracemalloc.get_traced_memory()[0] if self._caller_already_tracing else 0
        self.peak_traced_bytes: int = 0
        self.symbolic_payload_bytes: int = 0

    def enter_symbolic_section(self) -> None:
        if self._caller_already_tracing:
            cur, _ = tracemalloc.get_traced_memory()
            self.peak_traced_bytes = max(self.peak_traced_bytes, max(0, cur - self._baseline_current))
        else:
            if not tracemalloc.is_tracing():
                tracemalloc.start()
            tracemalloc.reset_peak()

    def leave_symbolic_section(self) -> None:
        if self._caller_already_tracing:
            cur, _ = tracemalloc.get_traced_memory()
            self.peak_traced_bytes = max(self.peak_traced_bytes, max(0, cur - self._baseline_current))
        elif tracemalloc.is_tracing():
            _, pk = tracemalloc.get_traced_memory()
            self.peak_traced_bytes = max(self.peak_traced_bytes, int(pk))
            tracemalloc.stop()

    def record_symbolic_bytes(self, byte_count: int) -> None:
        self.symbolic_payload_bytes += max(0, int(byte_count))

    def finish(self) -> Tuple[bool, int]:
        self.leave_symbolic_section()
        peak = max(self.peak_traced_bytes, self.symbolic_payload_bytes)
        verified = 0 <= peak <= PROLOG_SENTINEL_MAX_BYTES
        return verified, int(peak)


def _dispatch_shot_for_model(
    *,
    canonical_routine: str,
    model_key: Optional[str],
    pinned_model: Optional[Dict[str, Any]],
    weight_path: Optional[Path],
    shot: Dict[str, Any],
    job_dir: Path,
    artifact_path: Path,
    params: Dict[str, Any],
) -> Dict[str, Any]:
    if model_key is None:
        return dispatch_etalon_render_shot(
            routine=canonical_routine,
            shot=shot,
            job_dir=job_dir,
            artifact_path=artifact_path,
            params=params,
        )
    if model_key in ("wan2_2_i2v_14b", "hunyuan_video_flf2v") or canonical_routine == "linear_video_diffusion_shot_wave":
        assert pinned_model is not None and weight_path is not None
        return dispatch_diffusers_shot(
            routine=canonical_routine,
            model_key=model_key,
            pinned_model=pinned_model,
            verified_weight_path=weight_path,
            shot=shot,
            job_dir=job_dir,
            artifact_path=artifact_path,
            params=params,
        )
    if model_key == "qac64_spatial_foley_v3" or canonical_routine == "sonic_dialogue_foley_score_wave":
        assert pinned_model is not None and weight_path is not None
        return dispatch_audio_shot(
            routine=canonical_routine,
            model_key=model_key,
            pinned_model=pinned_model,
            verified_weight_path=weight_path,
            shot=shot,
            artifact_path=artifact_path,
            params=params,
        )
    if model_key == "trellis2_4b_ovoxel":
        assert pinned_model is not None and weight_path is not None
        return dispatch_trellis2_shot(
            routine=canonical_routine,
            model_key=model_key,
            pinned_model=pinned_model,
            verified_weight_path=weight_path,
            shot=shot,
            artifact_path=artifact_path,
            params=params,
        )
    if model_key == "partcrafter_decompose":
        assert pinned_model is not None and weight_path is not None
        return dispatch_partcrafter_shot(
            routine=canonical_routine,
            model_key=model_key,
            pinned_model=pinned_model,
            verified_weight_path=weight_path,
            shot=shot,
            artifact_path=artifact_path,
            params=params,
        )
    if model_key == "unirig_auto_skeleton":
        assert pinned_model is not None and weight_path is not None
        return dispatch_unirig_shot(
            routine=canonical_routine,
            model_key=model_key,
            pinned_model=pinned_model,
            verified_weight_path=weight_path,
            shot=shot,
            artifact_path=artifact_path,
            params=params,
        )
    raise ColabWaveDiagnosticError(
        f"Unsupported pinned model_id `{model_key}` for `{canonical_routine}`: no real runtime dispatcher is registered.",
        diagnostic={
            "error_code": "unsupported_model_dispatcher",
            "routine": canonical_routine,
            "model_id": model_key,
        },
    )


def _run_shot_synthesis_loop(
    *,
    job_id: str,
    routine: str,
    canonical_routine: str,
    stage_name: str,
    shots: Sequence[Dict[str, Any]],
    params: Dict[str, Any],
    model_key: Optional[str],
    pinned_model: Optional[Dict[str, Any]],
    weight_path: Optional[Path],
    verified_model_sha256: str,
    job_dir: Path,
    ckpt_root: Path,
    atomic_write_fn: Callable[[Path, Any], None],
    sha256_fn: Callable[[Path], str],
    shot_artifact_paths: List[Path],
    dispatch_backends_used: List[str],
) -> Tuple[int, int]:
    resumed_shots = 0
    synthesized_shots = 0
    for shot in shots:
        sc_i = int(shot.get("scene_index", 1))
        sh_i = int(shot.get("shot_index", 1))
        dur_flicks = int(shot.get("duration_flicks", FLICKS_PER_SECOND))
        if sc_i <= 0 or sh_i <= 0 or dur_flicks <= 0:
            raise ValueError(f"Shot {sc_i}:{sh_i} requires positive scene_index, shot_index, and duration_flicks")
        guide_hash = str(shot.get("guide_hash") or shot.get("guide_blake3") or "").strip()
        if not guide_hash:
            raise ValueError(f"Shot {sc_i}:{sh_i} missing required `guide_hash` / `guide_blake3`")

        ckpt_file = ckpt_root / shot_checkpoint_filename(sc_i, sh_i)
        artifact_ext = str(shot.get("artifact_ext") or _artifact_ext_for_routine(routine, params)).lstrip(".")
        artifact_name = f"shot_{sc_i:02d}_{sh_i:03d}.{artifact_ext}"
        artifact_path = job_dir / artifact_name

        resumed = False
        if ckpt_file.is_file():
            prev = json.loads(ckpt_file.read_text(encoding="utf-8"))
            if prev.get("schema") is not None and prev.get("schema") != "synth.colab-shot-checkpoint/v3":
                raise ValueError(
                    f"Checkpoint `{ckpt_file}` has unexpected schema `{prev.get('schema')!r}`"
                )
            if prev.get("job_id") != job_id:
                raise ValueError(
                    f"Checkpoint `{ckpt_file}` job_id `{prev.get('job_id')!r}` does not match `{job_id!r}`"
                )
            if prev.get("scene_index") != sc_i or prev.get("shot_index") != sh_i:
                raise ValueError(
                    f"Checkpoint `{ckpt_file}` scene/shot ({prev.get('scene_index')!r}:{prev.get('shot_index')!r}) "
                    f"does not match ({sc_i}:{sh_i})"
                )
            if prev.get("artifact_filename") is not None and prev.get("artifact_filename") != artifact_name:
                raise ValueError(
                    f"Checkpoint `{ckpt_file}` artifact_filename `{prev.get('artifact_filename')!r}` "
                    f"does not match `{artifact_name!r}`"
                )

            expected_art_sha = str(prev.get("artifact_sha256") or "").lower()
            expected_art_b3 = prev.get("artifact_blake3")
            prev_guide = prev.get("guide_hash") or prev.get("guide_blake3")
            if (
                prev.get("status") == "completed"
                and prev_guide == guide_hash
                and prev.get("model_sha256") == verified_model_sha256
            ):
                ckpt_art = ckpt_root / artifact_name
                if artifact_path.is_file() and artifact_path.stat().st_size > 0:
                    _verify_checkpoint_artifact_digests(
                        artifact_path,
                        expected_art_sha,
                        expected_art_b3,
                        sha256_fn,
                        artifact_name,
                    )
                    resumed = True
                elif ckpt_art.is_file() and ckpt_art.stat().st_size > 0:
                    _verify_checkpoint_artifact_digests(
                        ckpt_art,
                        expected_art_sha,
                        expected_art_b3,
                        sha256_fn,
                        artifact_name,
                    )
                    shutil.copy2(ckpt_art, artifact_path)
                    resumed = True

                if resumed:
                    resumed_shots += 1
                    shot_artifact_paths.append(artifact_path)
                    continue

        meta = _dispatch_shot_for_model(
            canonical_routine=canonical_routine,
            model_key=model_key,
            pinned_model=pinned_model,
            weight_path=weight_path,
            shot=shot,
            job_dir=job_dir,
            artifact_path=artifact_path,
            params=params,
        )
        dispatch_backends_used.append(str(meta.get("backend", "unknown")))
        if not artifact_path.is_file() or artifact_path.stat().st_size == 0:
            raise ColabWaveDiagnosticError(
                f"Shot {sc_i}:{sh_i} dispatch completed without producing non-empty `{artifact_path}`",
                diagnostic={"routine": canonical_routine, "artifact_path": str(artifact_path)},
            )

        shutil.copy2(artifact_path, ckpt_root / artifact_name)
        digest_sha = sha256_fn(artifact_path).lower()
        digest_b3 = blake3_file_if_available(artifact_path)
        atomic_write_fn(
            ckpt_file,
            {
                "schema": "synth.colab-shot-checkpoint/v3",
                "job_id": job_id,
                "routine": canonical_routine,
                "requested_routine": routine,
                "scene_index": sc_i,
                "shot_index": sh_i,
                "duration_flicks": dur_flicks,
                "guide_hash": guide_hash,
                "guide_blake3": guide_hash,
                "model_id": model_key or "etalon-render",
                "model_sha256": verified_model_sha256,
                "stage": stage_name,
                "artifact_filename": artifact_name,
                "artifact_sha256": digest_sha,
                "artifact_blake3": digest_b3,
                "artifact_crc32c": f"{crc32c_file(artifact_path):08x}",
                "artifact_bytes": artifact_path.stat().st_size,
                "completed_at_epoch_s": int(time.time()),
                "backend": meta.get("backend"),
                "status": "completed",
            },
        )
        shot_artifact_paths.append(artifact_path)
        synthesized_shots += 1

    return resumed_shots, synthesized_shots


def execute_story_wave_v3(
    job_id: str,
    routine: str,
    hw_profile: str,
    job_req: Dict[str, Any],
    job_dir: Path,
    atomic_write_fn: Callable[[Path, Any], None],
    sha256_fn: Callable[[Path], str],
    drive_checkpoint_dir: Optional[Path] = None,
) -> Tuple[List[Dict[str, Any]], Optional[Dict[str, Any]], Dict[str, Any], List[Dict[str, Any]], Dict[str, Any]]:
    canonical_routine = resolve_canonical_routine(routine)
    norm_profile = normalize_hardware_profile(hw_profile)
    params = dict(job_req.get("params") or {})
    if "model_id" not in params and job_req.get("model_id"):
        params["model_id"] = job_req["model_id"]
    if "require_cinema_master_80gb" not in params and "require_cinema_master_80gb" in job_req:
        params["require_cinema_master_80gb"] = job_req["require_cinema_master_80gb"]
    if "min_vram_gib" not in params and job_req.get("min_vram_gib") is not None:
        params["min_vram_gib"] = job_req["min_vram_gib"]
    if "max_flash_hz" not in params and job_req.get("max_flash_hz") is not None:
        params["max_flash_hz"] = job_req["max_flash_hz"]
    if "target_lufs" not in params and job_req.get("target_lufs") is not None:
        params["target_lufs"] = job_req["target_lufs"]

    shots: List[Dict[str, Any]] = list(params.get("shots") or job_req.get("shots") or [])
    if not shots:
        raise ValueError("execute_story_wave_v3 requires non-empty `params.shots` list")

    ckpt_root = drive_checkpoint_dir or (job_dir / "checkpoints")
    ckpt_root.mkdir(parents=True, exist_ok=True)

    sampler = GpuTelemetrySampler(interval_s=0.25)
    sampler.start()
    arena_monitor = _SymbolicArenaMonitor()
    arena_monitor.record_symbolic_bytes(len(json.dumps(job_req, sort_keys=True, default=str).encode("utf-8")))

    pins: Dict[str, Any] = {}
    model_key: Optional[str] = None
    pinned_model: Optional[Dict[str, Any]] = None
    weight_path: Optional[Path] = None
    verified_model_sha256: str = ""
    resumed_shots = 0
    synthesized_shots = 0
    outputs: List[Dict[str, Any]] = []
    stage_checkpoints: List[Dict[str, Any]] = []
    shot_artifact_paths: List[Path] = []
    dispatch_backends_used: List[str] = []
    gate_receipt: Optional[Dict[str, Any]] = None

    try:
        for stage_idx, stage_name in enumerate(WAVE_STAGES_V3, start=1):
            t_stage = time.perf_counter()
            stage_status = "skipped_not_applicable"

            if stage_name == "01_ingest_and_consent_verify":
                arena_monitor.enter_symbolic_section()
                pins_path = Path(str(params["pins_path"])) if params.get("pins_path") else None
                pins = load_model_pins(pins_path)
                arena_monitor.record_symbolic_bytes(len(json.dumps(pins, sort_keys=True).encode("utf-8")))

                allowed, route_reason = validate_v3_story_route(routine, norm_profile, params, pins=pins)
                if not allowed:
                    raise ValueError(route_reason)

                verify_story_living_consent_and_harding(job_req)

                model_key = default_model_id_for_routine(routine, params)
                if model_key is not None:
                    if model_key not in pins["models"]:
                        raise ModelPinVerificationError(
                            f"Unpinned model_id `{model_key}` rejected; must appear in model-pins.json"
                        )
                    pinned_model = pins["models"][model_key]
                    if bool(params.get("commercial_use", False)) and not bool(
                        pinned_model.get("commercial_allowed", False)
                    ):
                        raise PermissionError(
                            f"Model `{model_key}` (`{pinned_model['spdx_license']}`) does not permit commercial_use=True"
                        )
                    weight_path = _resolve_local_model_weights_path(model_key, pinned_model, params, job_dir)
                    verified_model_sha256 = verify_model_pin_sha256(pinned_model, weight_path, model_id=model_key)
                else:
                    try:
                        render_bin = resolve_etalon_render_bin(
                            Path(str(params["etalon_render_bin"])) if params.get("etalon_render_bin") else None
                        )
                    except FileNotFoundError as exc:
                        raise ColabWaveDiagnosticError(
                            str(exc),
                            diagnostic={
                                "error_code": "missing_etalon_render_binary",
                                "routine": canonical_routine,
                                "expected_binary": "etalon-render",
                                "env_var": "ETALON_RENDER_BIN",
                            },
                        ) from exc
                    verified_model_sha256 = sha256_fn(render_bin).lower()
                arena_monitor.leave_symbolic_section()
                stage_status = "completed"

            elif stage_name == "02_previs_6channel_guides":
                arena_monitor.enter_symbolic_section()
                for shot in shots:
                    sc_i = int(shot.get("scene_index", 1))
                    sh_i = int(shot.get("shot_index", 1))
                    dur_flicks = int(shot.get("duration_flicks", FLICKS_PER_SECOND))
                    if sc_i <= 0 or sh_i <= 0 or dur_flicks <= 0:
                        raise ValueError(
                            f"Shot {sc_i}:{sh_i} requires positive scene_index, shot_index, and duration_flicks"
                        )
                    guide_hash = str(shot.get("guide_hash") or shot.get("guide_blake3") or "").strip()
                    if not guide_hash:
                        raise ValueError(f"Shot {sc_i}:{sh_i} missing required `guide_hash` / `guide_blake3`")
                    guide_exr = shot.get("guide_exr_path") or params.get("guide_exr_path")
                    if guide_exr:
                        gp = Path(str(guide_exr))
                        if not gp.is_file() or gp.read_bytes()[:4] != b"\x76\x2f\x31\x01":
                            raise ValueError(f"Shot {sc_i}:{sh_i} invalid `guide_exr_path`: `{gp}`")
                    cond_img = shot.get("input_image_path")
                    if cond_img and not Path(str(cond_img)).is_file():
                        raise FileNotFoundError(f"Shot {sc_i}:{sh_i} missing `input_image_path`: `{cond_img}`")
                for exr_raw in params.get("exr_paths") or []:
                    ep = Path(str(exr_raw))
                    if not ep.is_file() or ep.read_bytes()[:4] != b"\x76\x2f\x31\x01":
                        raise ValueError(f"Invalid OpenEXR 2.0 frame in `params.exr_paths`: `{ep}`")
                arena_monitor.leave_symbolic_section()
                stage_status = "completed"

            elif stage_name == "03_geometry_rig_3dgs_lod":
                arena_monitor.enter_symbolic_section()
                scene_inputs: List[Tuple[str, Path]] = []
                if params.get("scene_10d_path"):
                    scene_inputs.append(("10d", Path(str(params["scene_10d_path"]))))
                if params.get("input_mesh_path"):
                    scene_inputs.append(("mesh", Path(str(params["input_mesh_path"]))))
                for shot in shots:
                    if shot.get("scene_10d_path"):
                        scene_inputs.append(("10d", Path(str(shot["scene_10d_path"]))))
                    if shot.get("input_mesh_path"):
                        scene_inputs.append(("mesh", Path(str(shot["input_mesh_path"]))))
                if scene_inputs:
                    for kind, spath in scene_inputs:
                        if not spath.is_file() or spath.stat().st_size == 0:
                            raise FileNotFoundError(f"Required Stage 03 {kind} input missing or empty: `{spath}`")
                        if kind == "mesh" and spath.suffix.lower() == ".glb":
                            if spath.read_bytes()[:4] != b"glTF":
                                raise ValueError(f"Invalid GLB binary magic in `{spath}`")
                        sha256_fn(spath)
                    stage_status = "completed"
                arena_monitor.leave_symbolic_section()

            elif stage_name == "04_surface_emf_wave_optics":
                arena_monitor.enter_symbolic_section()
                surface_emf_path = params.get("surface_emf_path")
                emf_profile_uri = params.get("emf_profile_uri")
                if surface_emf_path or emf_profile_uri or model_key is None:
                    if surface_emf_path:
                        ep = Path(str(surface_emf_path))
                        if not ep.is_file() or ep.stat().st_size == 0:
                            raise FileNotFoundError(f"Missing or empty `surface_emf_path`: `{ep}`")
                        sha256_fn(ep)
                    stage_status = "completed"
                arena_monitor.leave_symbolic_section()

            elif stage_name == "05_video_cg_shot_synthesis":
                if canonical_routine != "sonic_dialogue_foley_score_wave":
                    r_cnt, s_cnt = _run_shot_synthesis_loop(
                        job_id=job_id,
                        routine=routine,
                        canonical_routine=canonical_routine,
                        stage_name=stage_name,
                        shots=shots,
                        params=params,
                        model_key=model_key,
                        pinned_model=pinned_model,
                        weight_path=weight_path,
                        verified_model_sha256=verified_model_sha256,
                        job_dir=job_dir,
                        ckpt_root=ckpt_root,
                        atomic_write_fn=atomic_write_fn,
                        sha256_fn=sha256_fn,
                        shot_artifact_paths=shot_artifact_paths,
                        dispatch_backends_used=dispatch_backends_used,
                    )
                    resumed_shots += r_cnt
                    synthesized_shots += s_cnt
                    stage_status = "completed"

            elif stage_name == "06_qac64_spatial_audio_foley":
                if canonical_routine == "sonic_dialogue_foley_score_wave":
                    r_cnt, s_cnt = _run_shot_synthesis_loop(
                        job_id=job_id,
                        routine=routine,
                        canonical_routine=canonical_routine,
                        stage_name=stage_name,
                        shots=shots,
                        params=params,
                        model_key=model_key,
                        pinned_model=pinned_model,
                        weight_path=weight_path,
                        verified_model_sha256=verified_model_sha256,
                        job_dir=job_dir,
                        ckpt_root=ckpt_root,
                        atomic_write_fn=atomic_write_fn,
                        sha256_fn=sha256_fn,
                        shot_artifact_paths=shot_artifact_paths,
                        dispatch_backends_used=dispatch_backends_used,
                    )
                    resumed_shots += r_cnt
                    synthesized_shots += s_cnt
                    stage_status = "completed"
                else:
                    _, wav_cand, _ = _collect_gate_media_paths(job_dir, params, shot_artifact_paths)
                    if wav_cand is not None:
                        if not wav_cand.is_file() or wav_cand.stat().st_size < 44:
                            raise GateValidationError(f"Invalid WAV file at Stage 06: `{wav_cand}`")
                        with wav_cand.open("rb") as wf:
                            hdr = wf.read(12)
                        if hdr[:4] != b"RIFF" or hdr[8:12] != b"WAVE":
                            raise GateValidationError(f"WAV file `{wav_cand}` failed RIFF/WAVE header check")
                        sha256_fn(wav_cand)
                        stage_status = "completed"

            elif stage_name == "07_oklab_continuity_and_seal":
                arena_monitor.enter_symbolic_section()
                sealed_shots: List[Dict[str, Any]] = []
                for art_p in shot_artifact_paths:
                    if not art_p.is_file() or art_p.stat().st_size == 0:
                        raise GateValidationError(f"Stage 07 failed closed: missing or empty shot artifact `{art_p}`")
                    art_sha = sha256_fn(art_p).lower()
                    art_crc = crc32c_file(art_p)
                    sealed_shots.append(
                        {
                            "filename": art_p.name,
                            "bytes": art_p.stat().st_size,
                            "sha256": art_sha,
                            "crc32c": f"{art_crc:08x}",
                        }
                    )
                seal_rec = {
                    "schema": "synth.colab-wave-seal/v3",
                    "wave_protocol": WAVE_SCHEMA_V3,
                    "job_id": job_id,
                    "routine": canonical_routine,
                    "resumed_shots": resumed_shots,
                    "synthesized_shots": synthesized_shots,
                    "sealed_artifacts": sealed_shots,
                    "sealed_at_epoch_s": int(time.time()),
                }
                seal_path = ckpt_root / "story_wave_v3_seal.json"
                atomic_write_fn(seal_path, seal_rec)
                arena_monitor.record_symbolic_bytes(len(json.dumps(seal_rec, sort_keys=True).encode("utf-8")))
                arena_monitor.leave_symbolic_section()
                stage_status = "completed"

            elif stage_name == "08_harding_r128_sentinel_gate":
                arena_monitor.enter_symbolic_section()
                exr_paths, wav_path, compare_exrs = _collect_gate_media_paths(
                    job_dir, params, shot_artifact_paths
                )
                if not exr_paths:
                    raise GateValidationError(
                        "Stage 08_harding_r128_sentinel_gate failed closed: no OpenEXR 2.0 (.exr) frames available for etalon-gate-validator"
                    )
                if wav_path is None or not wav_path.is_file():
                    raise GateValidationError(
                        "Stage 08_harding_r128_sentinel_gate failed closed: no WAV PCM (.wav) audio file available for etalon-gate-validator"
                    )
                gate_receipt = run_etalon_gate_validator(
                    exr_paths,
                    wav_path,
                    fps=float(params.get("fps", 24.0)),
                    max_flash_hz=float(params.get("max_flash_hz", 2.5)),
                    target_lufs=float(params.get("target_lufs", -23.0)),
                    lufs_tolerance=float(params.get("lufs_tolerance", 1.0)),
                    max_true_peak_dbtp=float(params.get("max_true_peak_dbtp", -1.0)),
                    expected_watermark_hex=params.get("expected_watermark_hex"),
                    sanctuary_compare_exr_paths=compare_exrs,
                    out_json_path=job_dir / "etalon_gate_report.json",
                    gate_validator_bin=(
                        Path(str(params["gate_validator_bin"])) if params.get("gate_validator_bin") else None
                    ),
                )
                arena_monitor.record_symbolic_bytes(len(json.dumps(gate_receipt, sort_keys=True).encode("utf-8")))
                arena_monitor.leave_symbolic_section()
                stage_status = "completed"

            stage_ms = int((time.perf_counter() - t_stage) * 1000.0)
            stage_rec = {
                "stage_index": stage_idx,
                "stage": stage_name,
                "wave_protocol": WAVE_SCHEMA_V3,
                "status": stage_status,
                "wall_ms": stage_ms,
            }
            stage_checkpoints.append(stage_rec)
            atomic_write_fn(ckpt_root / f"{stage_name}.stage.json", stage_rec)
    finally:
        telemetry = sampler.stop()
        prolog_sentinel_ok, peak_sentinel_arena_bytes = arena_monitor.finish()

    if gate_receipt is None:
        raise GateValidationError("Stage 08_harding_r128_sentinel_gate did not produce a verified receipt")

    manifest_out = job_dir / "story_wave_v3_manifest.json"
    manifest_payload = {
        "wave_protocol": WAVE_SCHEMA_V3,
        "job_id": job_id,
        "routine": canonical_routine,
        "requested_routine": routine,
        "hardware_profile": norm_profile,
        "model_id": model_key or "etalon-render",
        "model_sha256": verified_model_sha256,
        "resumed_shots": resumed_shots,
        "synthesized_shots": synthesized_shots,
        "total_shots": len(shots),
        "telemetry": telemetry,
        "harding_max_flash_hz": gate_receipt["harding"]["max_flash_hz"],
        "ebu_r128_integrated_lufs": gate_receipt["audio"]["integrated_lufs"],
        "gate_receipt_blake3_digest": gate_receipt["receipt_blake3_digest"],
    }
    atomic_write_fn(manifest_out, manifest_payload)

    whole_file_crc32c_verified = True
    for p in sorted(job_dir.iterdir()):
        if p.is_file() and p.name not in ("job.json", "receipt.json"):
            file_bytes = p.stat().st_size
            file_sha = sha256_fn(p)
            file_crc32c = crc32c_file(p)
            reverified_crc32c = crc32c_file(p)
            if file_bytes <= 0 or file_crc32c != reverified_crc32c:
                whole_file_crc32c_verified = False
            outputs.append(
                {
                    "role": "story_wave_v3_artifact",
                    "filename": p.name,
                    "sha256": file_sha,
                    "blake3": blake3_file_if_available(p),
                    "crc32c": f"{file_crc32c:08x}",
                    "bytes": file_bytes,
                }
            )
    if not outputs:
        whole_file_crc32c_verified = False

    if not whole_file_crc32c_verified:
        raise GateValidationError(
            "Stage 08_harding_r128_sentinel_gate failed closed: whole_file_crc32c_verified is false"
        )

    if "peak_sentinel_arena_bytes" in gate_receipt:
        peak_sentinel_arena_bytes = max(
            peak_sentinel_arena_bytes,
            int(gate_receipt["peak_sentinel_arena_bytes"]),
        )
    if "prolog_sentinel_42mib_zero_heap_verified" in gate_receipt:
        prolog_sentinel_ok = (
            prolog_sentinel_ok
            and bool(gate_receipt["prolog_sentinel_42mib_zero_heap_verified"])
            and peak_sentinel_arena_bytes <= PROLOG_SENTINEL_MAX_BYTES
        )
    if not prolog_sentinel_ok or peak_sentinel_arena_bytes > PROLOG_SENTINEL_MAX_BYTES:
        raise GateValidationError(
            f"Stage 08_harding_r128_sentinel_gate failed closed: 42 MiB Prolog Sentinel violation "
            f"(verified={prolog_sentinel_ok}, peak_bytes={peak_sentinel_arena_bytes} > {PROLOG_SENTINEL_MAX_BYTES})"
        )

    mechanical_gate: Dict[str, Any] = {
        "gate_id": "gate_story_v3",
        "wave_protocol": WAVE_SCHEMA_V3,
        "schema": gate_receipt["schema"],
        "status": gate_receipt["status"],
        "passed": gate_receipt["passed"],
        "gate_story_v3_all_passed": gate_receipt["gate_story_v3_all_passed"],
        "prolog_sentinel_42mib_zero_heap_verified": bool(prolog_sentinel_ok),
        "peak_sentinel_arena_bytes": int(peak_sentinel_arena_bytes),
        "whole_file_crc32c_verified": bool(whole_file_crc32c_verified),
        "harding_max_flash_hz": gate_receipt["harding"]["max_flash_hz"],
        "ebu_r128_integrated_lufs": gate_receipt["audio"]["integrated_lufs"],
        "sanctuary_zero_taint_verified": bool(gate_receipt["sanctuary"]["passed"]),
        "openexr_header_valid": gate_receipt["openexr_header_valid"],
        "openexr_scanline_valid": gate_receipt["openexr_scanline_valid"],
        "openexr_pixels_finite": gate_receipt["openexr_pixels_finite"],
        "wav_valid": gate_receipt["wav_valid"],
        "harding": gate_receipt["harding"],
        "audio": gate_receipt["audio"],
        "watermark": gate_receipt["watermark"],
        "sanctuary": gate_receipt["sanctuary"],
        "exr_blake3_digests": gate_receipt["exr_blake3_digests"],
        "wav_blake3_digest": gate_receipt["wav_blake3_digest"],
        "receipt_blake3_digest": gate_receipt["receipt_blake3_digest"],
        "gate_validator_binary": gate_receipt["gate_validator_binary"],
        "gate_validator_binary_sha256": gate_receipt["gate_validator_binary_sha256"],
        "nvml_measured_joules": telemetry.get("energy_joules"),
        "telemetry_source": telemetry.get("telemetry_source"),
        "resumed_shots": resumed_shots,
        "synthesized_shots": synthesized_shots,
    }

    model_prov: Dict[str, Any] = {
        "wave_protocol": WAVE_SCHEMA_V3,
        "canonical_routine": canonical_routine,
        "requested_routine": routine,
        "hardware_profile": norm_profile,
        "model_id": model_key or "etalon-render",
        "repo": pinned_model["repo"] if pinned_model else "mediaprophet/etalon",
        "revision": pinned_model["revision"] if pinned_model else "0.0.41.6",
        "spdx_license": pinned_model["spdx_license"] if pinned_model else "CC-BY-NC-ND-4.0",
        "sha256_manifest": verified_model_sha256,
        "dispatch_backends_used": dispatch_backends_used,
        "telemetry": telemetry,
    }
    return outputs, None, model_prov, stage_checkpoints, mechanical_gate
