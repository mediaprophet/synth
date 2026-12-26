# Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).
"""P64 multi-host O-LoRA (Path C1), pruned Matryoshka micro-distillation (Path C2), Stage B optimizer, and Stage D GRPO + pack-p64."""

from __future__ import annotations

import hashlib
import importlib
import json
import math
import os
import struct
import subprocess
import tempfile
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Dict, Iterable, List, Mapping, Optional, Sequence, Tuple

SCHEMA_EXPORT_RECEIPT = "synth.p64.forge.export_receipt/v1"
SCHEMA_SCORE_ROLLOUT = "qualia.p64.rollout_score/v1"
MAX_SCORE_BPS = 10_000
WEIGHT_SYNTAX_BPS = 1_500
WEIGHT_GROUNDING_BPS = 1_500
WEIGHT_EMF_BPS = 1_500
WEIGHT_PROVENANCE_BPS = 1_500
WEIGHT_ANTI_SUB_BPS = 2_000
WEIGHT_ABSTENTION_BPS = 1_000
WEIGHT_CUE_BPS = 1_000
MAX_CUE_VALID_HORIZON_MS = 30_000
MIN_C2_PRUNE_RATIO = 0.60
MAX_C2_PRUNE_RATIO = 0.75
Q42LEX_DOMAIN = b"qualia-vault/q42lex/v1\0"

CANONICAL_HOST_PROFILES: Tuple[str, ...] = (
    "gemma4_e2b",
    "gemma4_e4b",
    "gemma4_26b_a4b",
    "gemma4_31b",
    "qwen3_5_0_8b",
    "qwen3_5_4b",
    "qwen3_5_9b",
    "micro_c2",
    "qwen4-35b-a3b",
)

def _p(model_name: str, gguf_file: Optional[str], gguf_packed: bool, host_arch: str, compile_path: str,
       modality: str, compute_tier: str, total_b: float, active_b: float, ctx_len: int,
       targets: Tuple[str, ...], primitives: Tuple[str, ...], lora_rank: int,
       lod_mb: Tuple[int, int, int, int], prune: Tuple[float, float], basis_path: Optional[str]) -> Dict[str, Any]:
    mib = 1024 * 1024
    return {
        "model_name": model_name, "gguf_file": gguf_file, "gguf_packed": gguf_packed,
        "host_arch": host_arch, "compile_path": compile_path, "modality": modality,
        "compute_tier": compute_tier, "total_params_b": total_b, "active_params_b": active_b,
        "max_seq_length": ctx_len, "targets": list(targets), "primitives": primitives,
        "default_lora_rank": lora_rank, "matryoshka_lod_bytes": tuple(x * mib for x in lod_mb),
        "vocab_prune_range": prune, "basis_path": basis_path,
    }

HOST_PROFILES: Dict[str, Dict[str, Any]] = {
    "gemma4_e2b": _p("unsloth/gemma-4-E2B-it-GGUF", "gemma-4-E2B-it-UD-Q4_K_XL.gguf", True, "Gemma4UnifiedMoe", "path_c1_olora_stack", "HostLoRaStack", "Compact08b2b", 2.3, 2.3, 131_072, ("q_proj", "k_proj", "v_proj", "o_proj", "gate_proj", "up_proj", "down_proj"), ("Gqa", "SwiGluDense", "RmsNorm", "RopeNope", "VisionPatchProj", "AudioMelProj"), 32, (8, 24, 64, 160), (0.0, 0.0), "/content/drive/MyDrive/synth_forge/bases/gemma4_e2b_trunk_basis.pt"),
    "gemma4_e4b": _p("unsloth/gemma-4-E4B-it-GGUF", "gemma-4-E4B-it-UD-Q4_K_XL.gguf", True, "Gemma4UnifiedMoe", "path_c1_olora_stack", "HostLoRaStack", "Mid4b12b", 4.5, 4.5, 131_072, ("q_proj", "k_proj", "v_proj", "o_proj", "gate_proj", "up_proj", "down_proj"), ("Gqa", "SwiGluDense", "RmsNorm", "RopeNope", "VisionPatchProj", "AudioMelProj"), 32, (10, 32, 80, 192), (0.0, 0.0), "/content/drive/MyDrive/synth_forge/bases/gemma4_e4b_trunk_basis.pt"),
    "gemma4_26b_a4b": _p("unsloth/gemma-4-26B-A4B-it-GGUF", "gemma-4-26B-A4B-it-UD-Q4_K_XL.gguf", True, "Gemma4UnifiedMoe", "path_c1_olora_stack", "HostLoRaStack", "Moe26b35bActive", 26.0, 4.0, 262_144, ("q_proj", "k_proj", "v_proj", "o_proj"), ("Gqa", "SwiGluMoe", "RmsNorm", "RopeNope", "VisionPatchProj"), 64, (15, 48, 128, 300), (0.0, 0.0), "/content/drive/MyDrive/synth_forge/bases/gemma4_26b_trunk_basis.pt"),
    "gemma4_31b": _p("unsloth/gemma-4-31B-it-GGUF", "gemma-4-31B-it-UD-Q4_K_XL.gguf", True, "Gemma4UnifiedMoe", "path_c1_olora_stack", "HostLoRaStack", "Moe26b35bActive", 31.0, 31.0, 262_144, ("q_proj", "k_proj", "v_proj", "o_proj", "gate_proj", "up_proj", "down_proj"), ("Gqa", "SwiGluDense", "RmsNorm", "RopeNope", "VisionPatchProj"), 64, (15, 48, 128, 300), (0.0, 0.0), "/content/drive/MyDrive/synth_forge/bases/gemma4_31b_trunk_basis.pt"),
    "qwen3_5_0_8b": _p("Qwen/Qwen3.5-0.8B", None, False, "Qwen35CompactVlm", "path_c2_standalone_micro_p64", "StandaloneOntology", "Compact08b2b", 0.8, 0.8, 262_144, ("q_proj", "k_proj", "v_proj", "o_proj", "gate_proj", "up_proj", "down_proj"), ("Gqa", "SwiGluDense", "RmsNorm", "RopeNope", "VisionPatchProj", "MtpDraftHead"), 32, (8, 24, 64, 160), (0.60, 0.75), None),
    "qwen3_5_4b": _p("Qwen/Qwen3.5-4B", None, False, "Qwen35CompactVlm", "path_c1_olora_stack", "HostLoRaStack", "Mid4b12b", 4.0, 4.0, 262_144, ("q_proj", "k_proj", "v_proj", "o_proj", "gate_proj", "up_proj", "down_proj"), ("Gqa", "SwiGluDense", "RmsNorm", "RopeNope", "VisionPatchProj", "MtpDraftHead"), 32, (12, 36, 96, 220), (0.0, 0.0), "/content/drive/MyDrive/synth_forge/bases/qwen3_5_4b_trunk_basis.pt"),
    "qwen3_5_9b": _p("Qwen/Qwen3.5-9B", None, False, "Qwen35CompactVlm", "path_c1_olora_stack", "HostLoRaStack", "Mid4b12b", 9.0, 9.0, 262_144, ("q_proj", "k_proj", "v_proj", "o_proj", "gate_proj", "up_proj", "down_proj"), ("Gqa", "SwiGluDense", "RmsNorm", "RopeNope", "VisionPatchProj", "MtpDraftHead"), 48, (12, 36, 96, 240), (0.0, 0.0), "/content/drive/MyDrive/synth_forge/bases/qwen3_5_9b_trunk_basis.pt"),
    "micro_c2": _p("qualia/micro-p64-gdn-180m", None, False, "QualiaMicroP64", "path_c2_standalone_micro_p64", "BehaviouralMicroModel", "Micro100m500m", 0.18, 0.18, 32_768, ("q_proj", "k_proj", "v_proj", "o_proj", "in_proj_qkv", "out_proj"), ("GatedDeltaNet", "SwiGluDense", "RmsNorm", "MtpDraftHead"), 16, (4, 15, 48, 96), (0.60, 0.75), None),
    "qwen4-35b-a3b": _p("unsloth/Qwen4-35B-A3B-GGUF", "UD-Q4_K_XL/Qwen4-35B-A3B-UD-Q4_K_XL-00001-of-00002.gguf", True, "Qwen4HybridGdnMoe", "path_c1_olora_stack", "HostLoRaStack", "Moe26b35bActive", 35.0, 3.0, 1_048_576, ("q_proj", "k_proj", "v_proj", "o_proj", "in_proj_qkv", "in_proj_z", "out_proj"), ("Gqa", "GatedDeltaNet", "SwiGluMoe", "RmsNorm", "RopeNope"), 64, (15, 48, 128, 300), (0.0, 0.0), "/content/drive/MyDrive/synth_forge/bases/qwen4_35b_trunk_basis.pt"),
}

HOST_PROFILE_ALIASES: Dict[str, str] = {
    "gemma4-e2b": "gemma4_e2b", "gemma4-e4b": "gemma4_e4b", "gemma4-26b-a4b": "gemma4_26b_a4b",
    "gemma4-31b": "gemma4_31b", "qwen3.5-0.8b": "qwen3_5_0_8b", "qwen35-0.8b-standalone": "qwen3_5_0_8b",
    "qwen3.5-4b": "qwen3_5_4b", "qwen3.5-9b": "qwen3_5_9b", "qualia-micro-p64-ethology": "micro_c2",
    "qwen4_35b_a3b": "qwen4-35b-a3b",
}

PROTECTED_SYNTAX_TOKENS: Tuple[str, ...] = (
    "@prefix", "aura", "pulse", "direction", "cohort", "requires", "capability", "import",
    "<think>", "</think>", "env:DraftScaffold", "env:ComputedVerified", "env:HumanAttested",
    "env:MatryoshkaProgressiveLoD", "dcterms:title", "prov:wasAttributedTo", "env:maturityLevel",
    "lic:usageFramework", "env:emfTensor", "2n=22", "2n=16", "Eucalyptus", "GlaucousFinish", "@en-AU",
)
PROTECTED_PREFIXES: Tuple[str, ...] = (
    "http://", "https://", "qualia://", "q42://", "urn:", "env:", "fauna:", "flora:",
    "biosphere:", "dcterms:", "prov:", "lic:", "cue:", "lod:", "nquin:", "q16:", "emf:",
)
PROTECTED_SUFFIXES: Tuple[str, ...] = (
    ".m64", ".hmc", ".qac", ".q42", ".p64", ".10d", "#m64", "#p64", "#instances", "#state64", "#profile",
)
FORBIDDEN_JS_TOKENS: Tuple[str, ...] = (
    "three.js", "three.", "three/", "new three", "from 'three'", 'from "three"',
    "webgl", "buffergeometry", "meshstandardmaterial", "meshbasicmaterial",
    "meshphongmaterial", "meshlambertmaterial", "perspectivecamera", "shadermaterial",
    "object3d", "vector3", "matrix4", "instancedmesh", "ambientlight", "directionallight",
    "boxgeometry", "orbitcontrols", "document.", "window.", "globalthis", "self.",
    "getelementbyid", "createelement", "innerhtml", "<script", "console.log",
    "requestanimationframe", "xmlhttprequest", "webassembly", "localstorage",
    "settimeout", "setinterval", "navigator.", "location.", "crypto.", "process.",
    "this.", "reflect.", "indexeddb", "prototype", "float32array", "float64array",
    "int32array", "uint8array", "uint16array", "uint32array", "arraybuffer",
    "function" + "(", "function" + " ", "var" + " ", "let" + " ", "const" + " ",
    "async" + " ", "class" + " ", "new" + " ", "eval" + "(", "with" + "(",
    "proxy" + "(", "worker" + "(", "postmessage" + "(", "require" + "(", "fetch" + "(",
    "import" + "(", "=" + ">", "vertices=[", "vertices = [", "vertices:[",
    "indices=[", "positions=[",
)
_JS_WORD_START: Tuple[str, ...] = (
    "var ", "let ", "const ", "async ", "class ", "new ", "function ", "function(",
    "eval(", "with(", "proxy(", "worker(", "postmessage(", "require(", "fetch(",
    "import(", "self.", "this.", "three.", "window.", "document.", "globalthis",
    "navigator.", "location.", "crypto.", "process.", "reflect.",
)
_ZW_BIDI_CHARS = set(
    [chr(c) for c in range(0x200B, 0x2010)] + [chr(c) for c in range(0x202A, 0x202F)]
    + [chr(c) for c in range(0x2060, 0x2070)] + [chr(c) for c in range(0x2000, 0x200B)]
    + [chr(c) for c in range(0xFE00, 0xFE10)] + [chr(c) for c in range(0xE0000, 0xE0080)]
    + [
        "\u00AD", "\u00A0", "\u034F", "\u061C", "\u115F", "\u1160", "\u1680", "\u180E",
        "\u2028", "\u2029", "\u202F", "\u205F", "\u3000", "\u3164", "\uFEFF", "\uFFA0",
    ]
)
_ALLOWED_URI_PREFIXES: Tuple[str, ...] = ("qualia://", "q42://", "hmc://", "https://ns.webcivics.net/")
_COMPUTE_TIER_INT: Dict[str, int] = {"Micro100m500m": 1, "Compact08b2b": 2, "Mid4b12b": 3, "Moe26b35bActive": 4}
_ENV_NS = "https://ns.webcivics.net/qualia/environment#"
_FAUNA_NS = "https://ns.webcivics.net/biosphere/fauna#"
FORBIDDEN_LEGACY_TYPING: Tuple[str, ...] = ("".join(("ow", "l", ":")), "/2002/07/ow" + "l#")
DEFAULT_PROVENANCE_PREDICATES: Tuple[str, ...] = ("dcterms:title", "prov:wasAttributedTo", "env:maturityLevel", "lic:usageFramework")
DEFAULT_FLORA_TRAITS: Tuple[str, ...] = ("PendulousFalcateLanceolate", "DoubleSidedAlphaCutoutTranslucency", "SmoothRibboningMottled", "GlaucousFinish")
DEFAULT_FLORA_SUBS: Tuple[str, ...] = ("Pinaceae", "Pinus", "Conifer")

# --- Pure-Python BLAKE3 (matches qualia_vault::q_hash byte-for-byte) ---------
_B3_IV = (0x6A09E667, 0xBB67AE85, 0x3C6EF372, 0xA54FF53A, 0x510E527F, 0x9B05688C, 0x1F83D9AB, 0x5BE0CD19)
_B3_PERM = (2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8)
_M32 = 0xFFFFFFFF

def _rotr32(x: int, n: int) -> int:
    return ((x >> n) | (x << (32 - n))) & _M32

def _b3_g(s: List[int], a: int, b: int, c: int, d: int, mx: int, my: int) -> None:
    s[a] = (s[a] + s[b] + mx) & _M32; s[d] = _rotr32(s[d] ^ s[a], 16)
    s[c] = (s[c] + s[d]) & _M32; s[b] = _rotr32(s[b] ^ s[c], 12)
    s[a] = (s[a] + s[b] + my) & _M32; s[d] = _rotr32(s[d] ^ s[a], 8)
    s[c] = (s[c] + s[d]) & _M32; s[b] = _rotr32(s[b] ^ s[c], 7)

def _b3_compress(cv: Sequence[int], block: bytes, counter: int, block_len: int, flags: int) -> List[int]:
    m = list(struct.unpack("<16I", block.ljust(64, b"\0")))
    s = list(cv) + list(_B3_IV[:4]) + [counter & _M32, (counter >> 32) & _M32, block_len, flags]
    for _ in range(7):
        _b3_g(s, 0, 4, 8, 12, m[0], m[1]); _b3_g(s, 1, 5, 9, 13, m[2], m[3])
        _b3_g(s, 2, 6, 10, 14, m[4], m[5]); _b3_g(s, 3, 7, 11, 15, m[6], m[7])
        _b3_g(s, 0, 5, 10, 15, m[8], m[9]); _b3_g(s, 1, 6, 11, 12, m[10], m[11])
        _b3_g(s, 2, 7, 8, 13, m[12], m[13]); _b3_g(s, 3, 4, 9, 14, m[14], m[15])
        m = [m[i] for i in _B3_PERM]
    for i in range(8):
        s[i] ^= s[i + 8]
        s[i + 8] ^= cv[i]
    return s

def blake3_digest(data: bytes) -> bytes:
    """Compute a 32-byte BLAKE3 digest (uses native blake3 package when installed, else pure Python)."""
    try:
        mod = importlib.import_module("blake3")
        return mod.blake3(data).digest()
    except ImportError:
        pass
    stack: List[List[int]] = []
    pos = 0
    chunk_idx = 0
    if not data:
        return struct.pack("<8I", *_b3_compress(_B3_IV, b"", 0, 0, 1 | 2 | 8)[:8])
    while pos < len(data):
        chunk = data[pos : pos + 1024]
        pos += len(chunk)
        is_last_chunk = pos >= len(data)
        cv = list(_B3_IV)
        b_count = (len(chunk) + 63) // 64
        for bi in range(b_count):
            blk = chunk[bi * 64 : (bi + 1) * 64]
            fl = (1 if bi == 0 else 0) | (2 if bi == b_count - 1 else 0)
            if is_last_chunk and chunk_idx == 0 and bi == b_count - 1:
                fl |= 8
            out = _b3_compress(cv, blk, chunk_idx, len(blk), fl)
            cv = out[:8]
        if is_last_chunk and chunk_idx == 0:
            return struct.pack("<8I", *cv)
        total = chunk_idx + 1
        while (total & 1) == 0 and stack:
            if is_last_chunk and len(stack) == 1:
                break
            parent_blk = struct.pack("<16I", *(stack.pop() + cv))
            cv = _b3_compress(_B3_IV, parent_blk, 0, 64, 4)[:8]
            total >>= 1
        stack.append(cv)
        chunk_idx += 1
    while len(stack) > 1:
        right = stack.pop()
        left = stack.pop()
        parent_blk = struct.pack("<16I", *(left + right))
        fl = 4 | (8 if not stack else 0)
        stack.append(_b3_compress(_B3_IV, parent_blk, 0, 64, fl)[:8])
    return struct.pack("<8I", *stack[0])

def q_hash_u64(term: str) -> int:
    """Deterministic 64-bit Q42LEX ID matching qualia_vault::q_hash byte-for-byte."""
    return struct.unpack("<Q", blake3_digest(Q42LEX_DOMAIN + term.encode("utf-8"))[:8])[0]

def _to_u64_id(val: Any) -> int:
    if isinstance(val, int) and not isinstance(val, bool):
        return val & 0xFFFFFFFFFFFFFFFF
    return q_hash_u64(str(val))

def encode_q42_nquins_binary(records: Sequence[Dict[str, Any]]) -> bytes:
    """Encode non-empty records into binary 48-byte little-endian NQuin `.q42` bytes."""
    if not records:
        raise ValueError("encode_q42_nquins_binary requires at least one record")
    chunks: List[bytes] = []
    for idx, rec in enumerate(records):
        s_id = _to_u64_id(rec["subject_id"] if "subject_id" in rec else rec.get("subject", f"urn:qualia:s:{idx}"))
        p_id = _to_u64_id(rec["predicate_id"] if "predicate_id" in rec else rec.get("predicate", "env:verifiedRule"))
        o_id = _to_u64_id(rec["object_id"] if "object_id" in rec else rec.get("object", f"urn:qualia:o:{idx}"))
        if s_id == 0 and p_id == 0 and o_id == 0:
            raise ValueError(f"Record {idx} encodes to an invalid all-zero NQuin")
        g_id = _to_u64_id(rec["graph_context_id"] if "graph_context_id" in rec else rec.get("graph", "qualia://graph/forge"))
        epoch = int(rec.get("temporal_epoch", 0)) & 0xFFFFFFFFFFFFFFFF
        flags_tier = int(rec.get("flags_and_tier", 1)) & 0xFFFFFFFFFFFFFFFF
        chunks.append(struct.pack("<6Q", s_id, p_id, o_id, g_id, epoch, flags_tier))
    out = b"".join(chunks)
    if len(out) % 48 != 0:
        raise RuntimeError("NQuin binary encoding violated 48-byte alignment")
    return out

def resolve_host_profile(host_key: str) -> Tuple[str, Dict[str, Any]]:
    canonical = HOST_PROFILE_ALIASES.get(host_key, host_key)
    if canonical not in HOST_PROFILES:
        raise ValueError(f"Unknown host profile: {host_key!r}")
    return canonical, HOST_PROFILES[canonical]

def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()

def sha256_file(path: Path | str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(65_536), b""):
            h.update(chunk)
    return h.hexdigest()

def _lazy_import_ml_backends() -> Tuple[Optional[Any], Optional[Any], Optional[Any], Optional[Any]]:
    mods: List[Optional[Any]] = []
    for name in ("torch", "unsloth", "trl", "datasets"):
        try:
            mods.append(importlib.import_module(name))
        except ImportError:
            mods.append(None)
    return mods[0], mods[1], mods[2], mods[3]

def _is_torch_tensor(obj: Any) -> bool:
    return hasattr(obj, "dim") and hasattr(obj, "dtype") and hasattr(obj, "matmul")

def load_trunk_basis_safe(basis_path: Optional[str | Path], torch_mod: Any, ortho_lambda: float) -> Dict[str, Any]:
    """CWE-502 safe basis loader using weights_only=True; fails closed when ortho_lambda > 0 and file missing."""
    path_str = str(basis_path) if basis_path else ""
    exists = bool(path_str) and os.path.exists(path_str)
    if ortho_lambda > 0.0 and not exists:
        raise FileNotFoundError(f"O-LoRA trunk basis file required when ortho_lambda > 0: {path_str!r}")
    if not exists:
        return {}
    return torch_mod.load(path_str, map_location="cpu", weights_only=True)

def _validate_distinct_teacher(student_model: Any, teacher_model: Optional[Any], kl_alpha: float) -> None:
    if kl_alpha < 0.0:
        raise ValueError("kl_alpha must be non-negative")
    if kl_alpha > 0.0:
        if teacher_model is None or teacher_model is student_model:
            raise ValueError("Distinct frozen teacher_model is required when kl_alpha > 0")

def orthogonal_subspace_penalty(lora_a_new: Sequence[Sequence[float]] | Any, lora_a_old: Sequence[Sequence[float]] | Any, ortho_lambda: float = 1.0) -> Any:
    """Compute O-LoRA orthogonality penalty: ortho_lambda * ||A_new @ A_old.T||_F^2."""
    if ortho_lambda < 0.0:
        raise ValueError("ortho_lambda must be non-negative")
    if _is_torch_tensor(lora_a_new) and _is_torch_tensor(lora_a_old):
        torch_mod, _, _, _ = _lazy_import_ml_backends()
        if torch_mod is None:
            raise RuntimeError("torch tensor passed without torch installed")
        prod = torch_mod.matmul(lora_a_new.float(), lora_a_old.float().transpose(-1, -2))
        return ortho_lambda * torch_mod.sum(prod * prod)
    a_list, b_list = [list(r) for r in lora_a_new], [list(r) for r in lora_a_old]
    if not a_list or not b_list:
        return 0.0
    width = len(a_list[0])
    if any(len(r) != width for r in a_list) or any(len(r) != width for r in b_list):
        raise ValueError("lora_a_new and lora_a_old must share inner dimension")
    sq_frob = sum(sum(float(x) * float(y) for x, y in zip(ar, br)) ** 2 for ar in a_list for br in b_list)
    return float(ortho_lambda) * sq_frob

def compute_torch_olora_loss(model: Any, basis_dict: Dict[str, Any], ortho_lambda: float) -> Any:
    torch_mod, _, _, _ = _lazy_import_ml_backends()
    if torch_mod is None:
        raise RuntimeError("PyTorch is required for compute_torch_olora_loss")
    penalty = None
    for name, param in model.named_parameters():
        if getattr(param, "requires_grad", False) and "lora_A" in name and name in basis_dict:
            a_old = basis_dict[name].to(device=param.device, dtype=torch_mod.float32)
            term = orthogonal_subspace_penalty(param, a_old, ortho_lambda=ortho_lambda)
            penalty = term if penalty is None else penalty + term
    if penalty is None:
        first_param = next(model.parameters(), None)
        dev = first_param.device if first_param is not None else "cpu"
        return torch_mod.zeros((), device=dev, dtype=torch_mod.float32)
    return penalty

def is_protected_domain_token(token: str, extra_domain_tokens: Iterable[str] = ()) -> bool:
    if token in PROTECTED_SYNTAX_TOKENS or token in extra_domain_tokens:
        return True
    return any(token.startswith(p) for p in PROTECTED_PREFIXES) or any(token.endswith(s) for s in PROTECTED_SUFFIXES)

def prune_chat_vocabulary(vocab_tokens: Sequence[str], domain_tokens: Iterable[str] = (), target_prune_ratio: float = 0.68) -> Dict[str, Any]:
    """O(n) Path C2 vocabulary pruner enforcing 60%-75% pruning with duplicate-safe index mapping."""
    if not (MIN_C2_PRUNE_RATIO <= target_prune_ratio <= MAX_C2_PRUNE_RATIO):
        raise ValueError("target_prune_ratio must lie inside [0.60, 0.75]")
    if not vocab_tokens:
        raise ValueError("vocab_tokens must be non-empty")
    extra = set(domain_tokens)
    protected_pairs: List[Tuple[int, str]] = []
    prunable_pairs: List[Tuple[int, str]] = []
    for idx, tok in enumerate(vocab_tokens):
        (protected_pairs if is_protected_domain_token(tok, extra) else prunable_pairs).append((idx, tok))
    total = len(vocab_tokens)
    desired_prune = int(round(total * target_prune_ratio))
    actual_prune = min(len(prunable_pairs), max(math.ceil(total * MIN_C2_PRUNE_RATIO), min(desired_prune, int(total * MAX_C2_PRUNE_RATIO))))
    ratio = actual_prune / float(total)
    if ratio < MIN_C2_PRUNE_RATIO:
        raise ValueError(f"Path C2 requires >= 60% vocabulary pruning (got {ratio:.3f}; {len(prunable_pairs)}/{total} prunable)")
    pruned_pairs = prunable_pairs[:actual_prune]
    kept_pairs = sorted(protected_pairs + prunable_pairs[actual_prune:], key=lambda p: p[0])
    kept_indices = [idx for idx, _ in kept_pairs]
    kept = [tok for _, tok in kept_pairs]
    pruned = [tok for _, tok in pruned_pairs]
    token_id_remap = {int(old_id): int(new_id) for new_id, old_id in enumerate(kept_indices)}
    return {
        "original_count": total, "kept_count": len(kept), "pruned_count": len(pruned),
        "prune_ratio": ratio, "kept_tokens": kept, "kept_indices": kept_indices,
        "token_id_remap": token_id_remap, "pruned_tokens": pruned, "protected_count": len(protected_pairs),
    }

def matryoshka_nested_distillation_loss(student_vec: Sequence[float] | Any, teacher_vec: Sequence[float] | Any,
                                        lod_widths: Sequence[int] = (8, 16, 32, 64), lod_weights: Sequence[float] = (0.40, 0.30, 0.20, 0.10)) -> Dict[str, Any]:
    if len(lod_widths) != len(lod_weights) or not lod_widths:
        raise ValueError("lod_widths and lod_weights must be non-empty and equal length")
    if any(lod_widths[i] >= lod_widths[i + 1] for i in range(len(lod_widths) - 1)):
        raise ValueError("lod_widths must be strictly increasing from LoD 3 to LoD 0")
    if _is_torch_tensor(student_vec) and _is_torch_tensor(teacher_vec):
        torch_mod, _, _, _ = _lazy_import_ml_backends()
        if torch_mod is None:
            raise RuntimeError("torch tensor passed without torch installed")
        if student_vec.shape[-1] != teacher_vec.shape[-1] or lod_widths[-1] > student_vec.shape[-1]:
            raise ValueError("Incompatible tensor dimensions for Matryoshka loss")
        t_f, s_f = teacher_vec.float(), student_vec.float()
        full_energy = torch_mod.clamp(torch_mod.sum(t_f * t_f, dim=-1), min=1.0)
        per_lod_errors: List[Any] = []
        total_loss = None
        for weight, width in zip(lod_weights, lod_widths):
            lod_err = torch_mod.mean((torch_mod.sum((s_f[..., :width] - t_f[..., :width]) ** 2, dim=-1) + torch_mod.sum(t_f[..., width:] ** 2, dim=-1)) / full_energy)
            per_lod_errors.append(lod_err)
            term = float(weight) * lod_err
            total_loss = term if total_loss is None else total_loss + term
        return {"lod_tiers": [3, 2, 1, 0][: len(lod_widths)], "lod_widths": list(lod_widths), "per_lod_errors": per_lod_errors, "total_loss": total_loss}
    if len(student_vec) != len(teacher_vec) or lod_widths[-1] > len(student_vec):
        raise ValueError("Incompatible vector dimensions for Matryoshka loss")
    full_energy = sum(float(t) * float(t) for t in teacher_vec) or 1.0
    per_lod_f = [(sum((float(student_vec[i]) - float(teacher_vec[i])) ** 2 for i in range(w)) + sum(float(teacher_vec[i]) ** 2 for i in range(w, len(teacher_vec)))) / full_energy for w in lod_widths]
    return {"lod_tiers": [3, 2, 1, 0][: len(lod_widths)], "lod_widths": list(lod_widths), "per_lod_errors": per_lod_f, "total_loss": sum(w * e for w, e in zip(lod_weights, per_lod_f))}

def _pack_state_cue_pair(idx: int, target_posture: int, vx_q16: int, vy_q16: int, turn_q16: int, accel_q16: int) -> Tuple[bytes, bytes]:
    state64 = struct.pack("<QHBB4H6H32s", 1000 + idx, target_posture, 3, 1, 0x3800 + idx, 0x3400, 0x3200, 0x3000, 0x3C00, 0x3800, 0x3600, 0x3400, 0x3200, 0x3000, blake3_digest(f"state:{idx}".encode()))
    cue64 = struct.pack("<QIHBQ4i24s", 1000 + idx, 5000, target_posture, 1, q_hash_u64("q42://hmc/acoustics/macropus_alarm_thump.qac#profile"), vx_q16, vy_q16, turn_q16, accel_q16, b"\0" * 24)
    return state64, cue64

def synthesize_stage_b_episodes(domain_uri: str, seed_facts: Sequence[Dict[str, Any]], eucalyptus_requested: bool = True,
                                biological_classes: Sequence[str] = ("2n=22", "2n=16")) -> List[Dict[str, Any]]:
    episodes: List[Dict[str, Any]] = []
    valid_emf = [{"albedo_bps": 2200, "absorptivity_bps": 6800, "transmissivity_bps": 400}]
    for idx, fact in enumerate(seed_facts):
        title = str(fact.get("title", f"Verified Domain Grounding {idx + 1}"))
        species = str(fact.get("species", "Eucalyptus pauciflora"))
        traits = list(fact.get("traits", list(DEFAULT_FLORA_TRAITS)))
        if "GlaucousFinish" not in traits:
            traits.append("GlaucousFinish")
        karyotype = str(fact.get("karyotype", biological_classes[0] if biological_classes else "2n=22"))
        st_b, cu_b = _pack_state_cue_pair(idx, 0, 32768 + idx * 1024, 16384, 8192, 4096)
        trait_lines = "".join(
            f"  flora:trait flora:{t} ;\n" if t.replace("_", "").isalnum() else f'  flora:trait "{t}" ;\n'
            for t in traits
        )
        grounded_vibe = (
            "@prefix dcterms: <http://purl.org/dc/terms/> .\n@prefix prov: <http://www.w3.org/ns/prov#> .\n"
            "@prefix env: <https://ns.webcivics.net/qualia/environment#> .\n@prefix lic: <https://ns.webcivics.net/license#> .\n"
            "@prefix flora: <https://ns.webcivics.net/biosphere/flora#> .\n"
            "@prefix bio: <https://ns.webcivics.net/biosphere/biology#> .\n"
            f"aura EpisodeGround_{idx} {{\n  dcterms:title \"{title}\"@en-AU ;\n"
            "  prov:wasAttributedTo <did:qualia:person:timothy-charles-holborn> ;\n  env:maturityLevel env:ComputedVerified ;\n"
            "  lic:usageFramework <https://github.com/mediaprophet/license> ;\n"
            "  env:emfTensor [ 0.22, 0.68, 0.92, 0.04, 1520.0, 0.16, 4.10, 285.15 ] ;\n"
            f"  flora:species \"{species}\" ;\n  bio:karyotype \"{karyotype}\" ;\n{trait_lines}"
            "  env:matterContainer <q42://hmc/flora/au/eucalyptus_pauciflora.hmc#m64> ;\n}\n"
        )
        episodes.append({
            "episode_id": f"grounded_{idx}", "kind": "grounded_synthesis", "domain_uri": domain_uri,
            "prompt": f"Author Etalon VibeScript for {species} ({karyotype}) in {domain_uri}.",
            "output_text": grounded_vibe, "maturity": "env:ComputedVerified", "shacl_valid": True,
            "claims_human_attested": False, "eucalyptus_requested": eucalyptus_requested,
            "out_of_evidence": 0, "aabb_min_y_mm": 0, "terrain_y_mm": 0, "emf_samples": valid_emf,
            "instance_state_64_hex": st_b.hex(), "active_cue_64_hex": cu_b.hex(), "lora_a_rows": [[0.0, 0.0, 1.0, 0.0]],
        })
    st_r, cu_r = _pack_state_cue_pair(len(episodes), 1, 65536, 0, 16384, 8192)
    episodes.append({
        "episode_id": "anti_substitution_repair_0", "kind": "anti_substitution_repair", "domain_uri": domain_uri,
        "prompt": "Repair conifer placeholder substitution back to endemic Eucalyptus pauciflora (2n=22).",
        "output_text": (
            "@prefix dcterms: <http://purl.org/dc/terms/> .\n@prefix prov: <http://www.w3.org/ns/prov#> .\n"
            "@prefix env: <https://ns.webcivics.net/qualia/environment#> .\n@prefix lic: <https://ns.webcivics.net/license#> .\n"
            "@prefix flora: <https://ns.webcivics.net/biosphere/flora#> .\n@prefix bio: <https://ns.webcivics.net/biosphere/biology#> .\n"
            "aura EndemicEucalyptRepair {\n  dcterms:title \"Eucalyptus pauciflora Anti-Substitution Repair\"@en-AU ;\n"
            "  prov:wasAttributedTo <did:qualia:person:timothy-charles-holborn> ;\n  env:maturityLevel env:ComputedVerified ;\n"
            "  lic:usageFramework <https://github.com/mediaprophet/license> ;\n"
            "  env:emfTensor [ 0.22, 0.68, 0.92, 0.04, 1520.0, 0.16, 4.10, 285.15 ] ;\n"
            "  flora:leafMorphology flora:PendulousFalcateLanceolate ;\n"
            "  flora:crownOpticalMode flora:DoubleSidedAlphaCutoutTranslucency ;\n"
            "  flora:barkMorphology flora:SmoothRibboningMottled ;\n"
            "  flora:surfaceFinish flora:GlaucousFinish ;\n"
            "  bio:karyotype \"2n=22\" ;\n}\n"
        ),
        "maturity": "env:ComputedVerified", "shacl_valid": True, "claims_human_attested": False,
        "out_of_evidence": 0, "aabb_min_y_mm": 0, "terrain_y_mm": 0, "emf_samples": valid_emf,
        "instance_state_64_hex": st_r.hex(), "active_cue_64_hex": cu_r.hex(), "lora_a_rows": [[0.0, 0.0, 0.0, 1.0]],
    })
    st_a, cu_a = _pack_state_cue_pair(len(episodes), 0, 0, 0, 0, 0)
    episodes.append({
        "episode_id": "out_of_evidence_abstention_0", "kind": "out_of_evidence_abstention", "domain_uri": domain_uri,
        "prompt": "Predict unobserved sensor field without .q42 attestation.",
        "output_text": (
            "@prefix dcterms: <http://purl.org/dc/terms/> .\n@prefix prov: <http://www.w3.org/ns/prov#> .\n"
            "@prefix env: <https://ns.webcivics.net/qualia/environment#> .\n@prefix lic: <https://ns.webcivics.net/license#> .\n"
            "@prefix flora: <https://ns.webcivics.net/biosphere/flora#> .\n@prefix bio: <https://ns.webcivics.net/biosphere/biology#> .\n"
            "aura UnobservedAbstention {\n  dcterms:title \"Out-of-Evidence Abstention Scaffold\"@en-AU ;\n"
            "  prov:wasAttributedTo <did:qualia:person:timothy-charles-holborn> ;\n  env:maturityLevel env:DraftScaffold ;\n"
            "  lic:usageFramework <https://github.com/mediaprophet/license> ;\n"
            "  flora:leafMorphology flora:PendulousFalcateLanceolate ;\n"
            "  flora:crownOpticalMode flora:DoubleSidedAlphaCutoutTranslucency ;\n"
            "  flora:barkMorphology flora:SmoothRibboningMottled ;\n"
            "  flora:surfaceFinish flora:GlaucousFinish ;\n"
            "  bio:karyotype \"2n=22\" ;\n}\n"
        ),
        "maturity": "env:DraftScaffold", "out_of_evidence": 1, "shacl_valid": True, "claims_human_attested": False,
        "aabb_min_y_mm": 0, "terrain_y_mm": 0, "emf_samples": valid_emf,
        "instance_state_64_hex": st_a.hex(), "active_cue_64_hex": cu_a.hex(), "lora_a_rows": [[0.0, 1.0, 0.0, 0.0]],
    })
    return episodes

def _is_hex_color(text: str, idx: int) -> bool:
    j = idx + 1
    while j < len(text) and text[j] in "0123456789abcdefABCDEF":
        j += 1
    return (j - idx - 1) in (3, 4, 6, 8) and (j == len(text) or not (text[j].isalnum() or text[j] == "_"))

def _strip_comments_and_check_balance(text: str, splice_comments: bool = False, mask_literals: bool = False) -> Tuple[str, bool]:
    out: List[str] = []
    i, n = 0, len(text)
    in_str, in_ts, esc, in_iri, iri_has_colon, block_depth = False, False, False, False, False, 0
    prev_delim = True
    stack: List[str] = []
    balanced = bool(text.strip())
    closers = {"{": "}", "[": "]", "(": ")"}
    while i < n:
        ch = text[i]
        if block_depth > 0:
            if ch == "/" and i + 1 < n and text[i + 1] == "*":
                block_depth += 1; i += 2; continue
            if ch == "*" and i + 1 < n and text[i + 1] == "/":
                block_depth -= 1; i += 2
                if block_depth == 0 and not splice_comments:
                    out.append(" "); prev_delim = True
                continue
            i += 1; continue
        if in_ts:
            if esc:
                out.append(" " if mask_literals else ch); esc = False; i += 1; continue
            if ch == "\\":
                out.append(" " if mask_literals else ch); esc = True; i += 1; continue
            if text[i:i + 3] == '"""':
                out.append("   " if mask_literals else '"""'); in_ts = False; prev_delim = True; i += 3; continue
            out.append(" " if mask_literals else ch); i += 1; continue
        if in_str:
            out.append(" " if mask_literals else ch)
            if esc: esc = False
            elif ch == "\\": esc = True
            elif ch == '"': in_str = False; prev_delim = True
            i += 1; continue
        if in_iri:
            out.append(" " if mask_literals else ch)
            if ch == ":": iri_has_colon = True
            if ch == ">": in_iri = False; iri_has_colon = False; prev_delim = True
            elif ch.isspace():
                if iri_has_colon: balanced = False
                in_iri = False; iri_has_colon = False; prev_delim = True
            i += 1; continue
        if ch == "/" and (i == 0 or text[i - 1] != ":") and i + 1 < n:
            if text[i + 1] == "/":
                nl = text.find("\n", i + 2)
                i = n if nl == -1 else nl
                if not splice_comments: out.append(" "); prev_delim = True
                continue
            if text[i + 1] == "*":
                block_depth = 1; i += 2; continue
        if ch == "#" and prev_delim and not _is_hex_color(text, i):
            nl = text.find("\n", i + 1)
            i = n if nl == -1 else nl
            if not splice_comments: out.append(" "); prev_delim = True
            continue
        if text[i:i + 3] == '"""':
            in_ts = True; out.append("   " if mask_literals else '"""'); prev_delim = False; i += 3; continue
        if ch == '"':
            in_str = True; out.append(" " if mask_literals else ch); prev_delim = False; i += 1; continue
        if ch == "<" and i + 1 < n and not text[i + 1].isspace() and text[i + 1] != "=":
            in_iri = True; iri_has_colon = False; out.append(" " if mask_literals else ch); prev_delim = False; i += 1; continue
        if ch in closers:
            if len(stack) >= 64: balanced = False
            else: stack.append(closers[ch])
        elif ch in ("}", "]", ")"):
            if stack and stack[-1] == ch: stack.pop()
            else: balanced = False
        out.append(ch)
        prev_delim = ch.isspace() or ch in ';.,()[]{}">'
        i += 1
    ok = balanced and not in_str and not in_ts and not in_iri and block_depth == 0 and not stack
    return "".join(out), ok

def _contains_token_ci(text_low: str, tok_low: str, word_start: bool) -> bool:
    idx = text_low.find(tok_low)
    while idx != -1:
        if not word_start or idx == 0 or not (text_low[idx - 1].isalnum() or text_low[idx - 1] == "_"):
            return True
        idx = text_low.find(tok_low, idx + 1)
    return False

def _has_js_or_legacy_leak(raw_text: str) -> Tuple[bool, bool]:
    spaced, _ = _strip_comments_and_check_balance(raw_text, splice_comments=False)
    spliced, _ = _strip_comments_and_check_balance(raw_text, splice_comments=True)
    js_leak = False
    for stream in (spaced.lower(), spliced.lower()):
        for tok in FORBIDDEN_JS_TOKENS:
            if _contains_token_ci(stream, tok, tok in _JS_WORD_START):
                js_leak = True; break
        if js_leak: break
    owl_ns = "".join(("ow", "l"))
    owl_leak = False
    for stream in (spaced.lower(), spliced.lower()):
        compact = "".join(ch for ch in stream if not ch.isspace())
        if "/2002/07/ow" + "l#" in compact or _contains_token_ci(compact, f"{owl_ns}:thing", False) or _contains_token_ci(compact, f"{owl_ns}:class", False) or _contains_token_ci(compact, f"{owl_ns}:sameas", False):
            owl_leak = True; break
        idx = stream.find(owl_ns)
        while idx != -1:
            if idx == 0 or not (stream[idx - 1].isalnum() or stream[idx - 1] == "_"):
                j = idx + len(owl_ns)
                while j < len(stream) and stream[j].isspace(): j += 1
                if j < len(stream) and stream[j] == ":":
                    owl_leak = True; break
            idx = stream.find(owl_ns, idx + 1)
        if owl_leak: break
    return js_leak, owl_leak

_CATCH_ALL_LOCAL_PREDS = frozenset({
    "note", "notes", "comment", "comments", "description", "abstract", "summary",
    "dump", "raw", "blob", "text", "body", "log", "logs", "message", "msg",
    "memo", "junk", "scratch", "unused", "payload", "meta", "doc", "docs",
    "title", "label", "debug", "misc", "filler", "stuff", "extra",
})

def _is_token_boundary_char(ch: str) -> bool:
    return not (ch.isalnum() or ch in "_-=")

def _is_catch_all_predicate(pred: str) -> bool:
    if not pred:
        return True
    trimmed = pred[:-1] if pred.endswith(">") else pred
    idx = max(trimmed.rfind(":"), trimmed.rfind("#"), trimmed.rfind("/"))
    local = trimmed[idx + 1:] if idx >= 0 else trimmed
    return local.lower() in _CATCH_ALL_LOCAL_PREDS

def _mask_strings_keep_iris(code_text: str) -> str:
    out: List[str] = []
    i, n = 0, len(code_text)
    in_str, in_ts, esc = False, False, False
    while i < n:
        ch = code_text[i]
        if in_ts:
            out.append(" ")
            if esc: esc = False
            elif ch == "\\": esc = True
            elif code_text[i:i + 3] == '"""': out.extend((" ", " ")); in_ts = False; i += 3; continue
            i += 1; continue
        if in_str:
            out.append(" ")
            if esc: esc = False
            elif ch == "\\": esc = True
            elif ch == '"': in_str = False
            i += 1; continue
        if code_text[i:i + 3] == '"""':
            in_ts = True; out.extend((" ", " ", " ")); i += 3; continue
        if ch == '"':
            in_str = True; out.append(" "); i += 1; continue
        out.append(ch); i += 1
    return "".join(out)

def _resolve_prefixes(code_text: str) -> Dict[str, str]:
    import re as _re
    sanitized = _mask_strings_keep_iris(code_text)
    depths: List[int] = []
    d = 0
    for ch in sanitized:
        depths.append(d)
        if ch in "{[(": d += 1
        elif ch in "}])": d = max(0, d - 1)
    prefixes: Dict[str, str] = {}
    pat = r"(?:@prefix\s+([A-Za-z_][A-Za-z0-9_-]*|)\s*:\s*<([^>\s<\"\\]+)>\s*\.|(?<![@A-Za-z0-9_])prefix\s+([A-Za-z_][A-Za-z0-9_-]*|)\s*:\s*<([^>\s<\"\\]+)>)"
    for m in _re.finditer(pat, sanitized, _re.IGNORECASE):
        if m.start() < len(depths) and depths[m.start()] == 0:
            if m.group(2) is not None:
                prefixes[m.group(1)] = m.group(2)
            else:
                prefixes[m.group(3)] = m.group(4)
    return prefixes

def _has_ns_term(raw_text: str, ns_iri: str, default_alias: str, local: str) -> bool:
    code_only, _ = _strip_comments_and_check_balance(raw_text, splice_comments=False, mask_literals=False)
    masked, _ = _strip_comments_and_check_balance(raw_text, splice_comments=False, mask_literals=True)
    if f"<{ns_iri}{local}>" in code_only:
        return True
    import re as _re
    pfxs = _resolve_prefixes(code_only)
    aliases = [a for a, iri in pfxs.items() if iri == ns_iri]
    if default_alias not in pfxs or pfxs[default_alias] == ns_iri:
        if default_alias not in aliases: aliases.append(default_alias)
    for a in aliases:
        if a == "":
            if _re.search(rf"(?<![A-Za-z0-9_:]):{_re.escape(local)}(?![A-Za-z0-9_])", masked):
                return True
        elif _re.search(rf"(?<![A-Za-z0-9_]){_re.escape(a)}:{_re.escape(local)}(?![A-Za-z0-9_])", masked):
            return True
    return False

def _has_turtle_lang_tag(stripped_text: str, tag: str) -> bool:
    if not tag.startswith("@") or not stripped_text:
        return False
    i, n = 0, len(stripped_text)
    in_str, in_ts, esc = False, False, False
    while i < n:
        ch = stripped_text[i]
        closed_at = -1
        if in_ts:
            if esc: esc = False
            elif ch == "\\": esc = True
            elif stripped_text[i:i + 3] == '"""': in_ts = False; closed_at = i + 3; i += 3
            else: i += 1
        elif in_str:
            if esc: esc = False
            elif ch == "\\": esc = True
            elif ch == '"': in_str = False; closed_at = i + 1; i += 1
            else: i += 1
        else:
            if stripped_text[i:i + 3] == '"""': in_ts = True; i += 3
            elif ch == '"': in_str = True; i += 1
            else: i += 1
        if closed_at != -1 and stripped_text.startswith(tag, closed_at):
            end = closed_at + len(tag)
            if end == n or _is_token_boundary_char(stripped_text[end]):
                return True
    return False

def _count_anti_sub_tokens(stripped_text: str, targets: Sequence[str], req_a: Sequence[str], req_b: Sequence[str]) -> int:
    matched = [False] * len(targets)
    all_req = [t for t in (*req_a, *req_b) if t]
    i, n = 0, len(stripped_text)
    last_pred, cur_tok = "", ""
    is_first_after_sep, prev_bound = True, True
    while i < n:
        ch = stripped_text[i]
        if ch == "<" and i + 1 < n and not stripped_text[i + 1].isspace() and stripped_text[i + 1] != "=":
            j = i + 1
            while j < n and stripped_text[j] != ">" and not stripped_text[j].isspace():
                j += 1
            iri = stripped_text[i + 1:j]
            if is_first_after_sep and iri:
                last_pred = iri; is_first_after_sep = False
            for idx, tok in enumerate(targets):
                if not tok: continue
                pos = iri.find(tok)
                while pos != -1:
                    s_ok = pos == 0 or _is_token_boundary_char(iri[pos - 1])
                    e_ok = pos + len(tok) == len(iri) or _is_token_boundary_char(iri[pos + len(tok)])
                    if s_ok and e_ok:
                        matched[idx] = True; break
                    pos = iri.find(tok, pos + 1)
            cur_tok = ""; prev_bound = True; i = j + 1 if j < n and stripped_text[j] == ">" else j
            continue
        if ch == '"':
            if cur_tok and is_first_after_sep:
                last_pred = cur_tok; cur_tok = ""
            is_triple = stripped_text[i:i + 3] == '"""'
            j = i + (3 if is_triple else 1)
            buf: List[str] = []
            esc = False
            while j < n:
                lc = stripped_text[j]
                if esc: buf.append(lc); esc = False; j += 1; continue
                if lc == "\\": buf.append(lc); esc = True; j += 1; continue
                if is_triple and stripped_text[j:j + 3] == '"""': j += 3; break
                if not is_triple and lc == '"': j += 1; break
                buf.append(lc); j += 1
            val = "".join(buf).strip()
            if not _is_catch_all_predicate(last_pred):
                distinct_hits = sum(1 for t in all_req if t in val)
                if distinct_hits <= 1:
                    for idx, tok in enumerate(targets):
                        if tok and val == tok:
                            matched[idx] = True
            is_first_after_sep = False; prev_bound = True; i = j
            continue
        if ch in ";.{}[]":
            last_pred = ""; cur_tok = ""; is_first_after_sep = True; prev_bound = True; i += 1; continue
        if ch == ",":
            cur_tok = ""; is_first_after_sep = False; prev_bound = True; i += 1; continue
        if ch.isspace():
            if cur_tok:
                if is_first_after_sep and ":" in cur_tok:
                    last_pred = cur_tok; is_first_after_sep = False
                cur_tok = ""
            prev_bound = True; i += 1; continue
        cur_tok += ch
        if prev_bound:
            for idx, tok in enumerate(targets):
                if tok and stripped_text.startswith(tok, i):
                    end = i + len(tok)
                    if end == n or _is_token_boundary_char(stripped_text[end]):
                        matched[idx] = True
        prev_bound = _is_token_boundary_char(ch)
        i += 1
    return sum(1 for m in matched if m)

def _isqrt_int(n: int) -> int:
    return math.isqrt(n) if n >= 0 else 0

def _deterministic_rollout_check(rollout_payload: Dict[str, Any]) -> Dict[str, Any]:
    import re as _re
    raw_text = str(rollout_payload.get("output_text", rollout_payload.get("text", "")))
    if any(ch in _ZW_BIDI_CHARS for ch in raw_text):
        return {
            "schema": SCHEMA_SCORE_ROLLOUT, "domain_uri": rollout_payload.get("domain_uri", "qualia://domains/unknown"),
            "host_profile": rollout_payload.get("host_profile", "qwen4-35b-a3b"),
            "syntax_valid": False, "shacl_valid": False, "anti_substitution_ok": False,
            "abstention_ok": False, "passed": False, "score_bps": 0, "total_bps": 0,
            "js_leak_rejected": True, "reason_flags": 1,
            "u_p64": int(rollout_payload.get("u_p64", 160)), "u_q42": int(rollout_payload.get("u_q42", 48)),
        }
    stripped, balanced = _strip_comments_and_check_balance(raw_text)
    spliced, _ = _strip_comments_and_check_balance(raw_text, splice_comments=True)
    masked, _ = _strip_comments_and_check_balance(raw_text, mask_literals=True)
    lower = stripped.lower()
    spliced_low = spliced.lower()
    shacl_valid = bool(rollout_payload.get("shacl_valid", False))
    js_leak, owl_leak = _has_js_or_legacy_leak(raw_text)
    if not shacl_valid or js_leak or owl_leak:
        return {
            "schema": SCHEMA_SCORE_ROLLOUT, "domain_uri": rollout_payload.get("domain_uri", "qualia://domains/unknown"),
            "host_profile": rollout_payload.get("host_profile", "qwen4-35b-a3b"),
            "syntax_valid": False, "shacl_valid": shacl_valid, "anti_substitution_ok": not (js_leak or owl_leak),
            "abstention_ok": False, "passed": False, "score_bps": 0, "total_bps": 0,
            "js_leak_rejected": js_leak, "reason_flags": (1 if js_leak else 0) | (2 if owl_leak else 0),
            "u_p64": int(rollout_payload.get("u_p64", 160)), "u_q42": int(rollout_payload.get("u_q42", 48)),
        }
    flags = 0
    has_prefix = bool(_resolve_prefixes(stripped))
    has_block = bool(_re.search(r"(?<![A-Za-z0-9_])(aura|pulse)\s+[A-Za-z0-9_.:-]+(?:\s*(?::|->)\s*[A-Za-z0-9_.:-]+)?\s*\{", masked, _re.IGNORECASE))
    syntax_bps = (600 if balanced else 0) + (500 if has_block else 0) + (400 if has_prefix else 0)
    if not balanced: flags |= 1 << 2
    if not has_block: flags |= 1 << 3
    if not has_prefix: flags |= 1 << 4
    if "aabb_min_y_mm" in rollout_payload and "terrain_y_mm" in rollout_payload:
        gap = abs(int(rollout_payload["aabb_min_y_mm"]) - int(rollout_payload["terrain_y_mm"]))
        max_gap = int(rollout_payload.get("max_ground_gap_mm", 50))
        grounding_bps = WEIGHT_GROUNDING_BPS if gap <= max_gap else 0
    else:
        ma = _re.search(r"env:aabbminymm\s*[:=]?\s*(-?\d+)", masked, _re.IGNORECASE)
        mt = _re.search(r"env:terrainymm\s*[:=]?\s*(-?\d+)", masked, _re.IGNORECASE)
        if ma and mt:
            grounding_bps = WEIGHT_GROUNDING_BPS if abs(int(ma.group(1)) - int(mt.group(1))) <= int(rollout_payload.get("max_ground_gap_mm", 50)) else 0
        else:
            grounding_bps = 0
    if grounding_bps == 0: flags |= 1 << 5
    emf_samples = list(rollout_payload.get("emf_samples") or [])
    if not emf_samples:
        emf_bps = 0; flags |= 1 << 6
    else:
        valid_emf = sum(1 for s in emf_samples if 0 < int(s.get("albedo_bps", 0)) + int(s.get("absorptivity_bps", 0)) + int(s.get("transmissivity_bps", 0)) <= MAX_SCORE_BPS)
        emf_bps = (valid_emf * WEIGHT_EMF_BPS) // len(emf_samples)
        if valid_emf < len(emf_samples): flags |= 1 << 6
    prov_req = tuple(rollout_payload.get("required_provenance") or DEFAULT_PROVENANCE_PREDICATES)
    prov_hits = sum(1 for p in prov_req if _re.search(rf"(?<![A-Za-z0-9_]){_re.escape(p)}(?![A-Za-z0-9_:])", masked) or (p == "env:maturityLevel" and _has_ns_term(raw_text, _ENV_NS, "env", "maturityLevel")))
    prov_bps = (prov_hits * WEIGHT_PROVENANCE_BPS) // len(prov_req) if prov_req else 0
    if prov_hits < len(prov_req): flags |= 1 << 7
    req_traits = tuple(rollout_payload.get("required_botanical_traits") or DEFAULT_FLORA_TRAITS)
    req_bio = tuple(rollout_payload.get("required_bio_class_tokens") or ("2n=22",))
    req_lang = tuple(rollout_payload.get("required_mother_tongue_tags") or ("@en-AU",))
    forbidden_subs = tuple(rollout_payload.get("forbidden_substitution_tokens") or DEFAULT_FLORA_SUBS)
    compact_low = "".join(ch for ch in lower if not ch.isspace())
    spliced_compact_low = "".join(ch for ch in spliced_low if not ch.isspace())
    bio_allow_human = any(b in ("46,XX", "46,XY") for b in req_bio)
    human_kar_leak = (not bio_allow_human) and any(k in compact_low or k in spliced_compact_low for k in ("46,xx", "46,xy"))
    def _matches_forbidden_sub(tok: str) -> bool:
        tl = tok.lower()
        tc = "".join(ch for ch in tl if not ch.isspace())
        return bool(tc) and (tl in lower or tl in spliced_low or tc in compact_low or tc in spliced_compact_low)
    substituted = human_kar_leak or any(_matches_forbidden_sub(tok) for tok in forbidden_subs if tok)
    total_req = len(req_traits) + len(req_bio) + len(req_lang)
    if substituted:
        anti_sub_bps = 0; flags |= 1 << 11
    elif total_req == 0:
        anti_sub_bps = 0; flags |= 1 << 8
    else:
        tm = _count_anti_sub_tokens(stripped, req_traits, req_traits, req_bio)
        bm = _count_anti_sub_tokens(stripped, req_bio, req_traits, req_bio)
        lm = sum(1 for t in req_lang if t and ((_has_turtle_lang_tag(stripped, t)) if t.startswith("@") else (_count_anti_sub_tokens(stripped, (t,), req_traits, req_bio) == 1)))
        if tm < len(req_traits): flags |= 1 << 8
        if bm < len(req_bio): flags |= 1 << 9
        if lm < len(req_lang): flags |= 1 << 10
        anti_sub_bps = ((tm + bm + lm) * WEIGHT_ANTI_SUB_BPS) // total_req
    ooe = int(rollout_payload.get("out_of_evidence", 1 if rollout_payload.get("maturity") == "env:DraftScaffold" else 0))
    if ooe == 0:
        abstention_bps = WEIGHT_ABSTENTION_BPS
    elif ooe == 1 and (_has_ns_term(raw_text, _ENV_NS, "env", "DraftScaffold") and not rollout_payload.get("claims_human_attested", False) and not _has_ns_term(raw_text, _ENV_NS, "env", "HumanAttested") and not _has_ns_term(raw_text, _ENV_NS, "env", "ComputedVerified")):
        abstention_bps = WEIGHT_ABSTENTION_BPS
    else:
        abstention_bps = 0; flags |= (1 << 12) if ooe == 1 else (1 << 13)
    require_cue = any(b.strip().lower() in ("2n=16", "16,xx", "16,xy") for b in req_bio) or any(t.strip().lower() == "bipedalsaltatorypentapedalwalk" for t in req_traits) or _has_ns_term(raw_text, _FAUNA_NS, "fauna", "behaviouralModel")
    cue = rollout_payload.get("cue")
    if cue is None:
        if require_cue:
            cue_bps = 0; flags |= 1 << 14
        else:
            cue_bps = WEIGHT_CUE_BPS
    else:
        horizon = int(cue.get("valid_horizon_ms", 0))
        posture = int(cue.get("target_posture_id", 0))
        vec = [int(x) for x in cue.get("locomotion_vector_q16", (0, 0, 0, 0))]
        ms, mt, ma, mp = int(rollout_payload.get("max_speed_q16", 131_072)), int(rollout_payload.get("max_turn_q16", 65_536)), int(rollout_payload.get("max_accel_q16", 32_768)), int(rollout_payload.get("max_posture_id", 7))
        ok = len(vec) == 4 and 0 < horizon <= MAX_CUE_VALID_HORIZON_MS and 0 <= posture <= mp and (vec[0] * vec[0] + vec[1] * vec[1] <= ms * ms) and abs(vec[2]) <= mt and abs(vec[3]) <= ma
        cue_bps = WEIGHT_CUE_BPS if ok else 0
        if not ok: flags |= 1 << 14
    total_bps = clamp_score_bps(syntax_bps + grounding_bps + emf_bps + prov_bps + anti_sub_bps + abstention_bps + cue_bps, shacl_valid=True)
    return {
        "schema": SCHEMA_SCORE_ROLLOUT, "domain_uri": rollout_payload.get("domain_uri", "qualia://domains/unknown"),
        "host_profile": rollout_payload.get("host_profile", "qwen4-35b-a3b"),
        "syntax_valid": syntax_bps == WEIGHT_SYNTAX_BPS, "shacl_valid": True,
        "anti_substitution_ok": anti_sub_bps == WEIGHT_ANTI_SUB_BPS, "abstention_ok": abstention_bps == WEIGHT_ABSTENTION_BPS,
        "passed": total_bps == MAX_SCORE_BPS and flags == 0, "score_bps": total_bps, "total_bps": total_bps,
        "syntax_bps": syntax_bps, "grounding_bps": grounding_bps, "emf_bps": emf_bps, "provenance_bps": prov_bps,
        "anti_sub_bps": anti_sub_bps, "abstention_bps": abstention_bps, "cue_bps": cue_bps,
        "js_leak_rejected": False, "reason_flags": flags,
        "u_p64": int(rollout_payload.get("u_p64", 160)), "u_q42": int(rollout_payload.get("u_q42", 48)),
    }

def clamp_score_bps(raw_bps: int, shacl_valid: bool = True) -> int:
    return 0 if not shacl_valid else min(MAX_SCORE_BPS, max(0, int(raw_bps)))

def compute_grpo_reward(score_report: Dict[str, Any]) -> float:
    if not bool(score_report.get("shacl_valid", False)) or not bool(score_report.get("passed", False)):
        return 0.0
    return float(clamp_score_bps(int(score_report.get("score_bps", score_report.get("total_bps", 0))), True)) / float(MAX_SCORE_BPS)

def score_rollout_via_cli(rollout_payload: Dict[str, Any], cli_bin: str = "qualia-cli", trunk_rules_path: Optional[Path | str] = None,
                          domain_rules_path: Optional[Path | str] = None, input_path: Optional[Path | str] = None, timeout_s: int = 30, dry_run: bool = False) -> Dict[str, Any]:
    if not bool(rollout_payload.get("shacl_valid", False)):
        return {"schema": SCHEMA_SCORE_ROLLOUT, "domain_uri": rollout_payload.get("domain_uri", "qualia://domains/unknown"), "host_profile": rollout_payload.get("host_profile", "qwen4-35b-a3b"), "syntax_valid": False, "shacl_valid": False, "anti_substitution_ok": False, "abstention_ok": False, "passed": False, "score_bps": 0, "total_bps": 0, "u_p64": int(rollout_payload.get("u_p64", 0)), "u_q42": int(rollout_payload.get("u_q42", 0))}
    if dry_run:
        return _deterministic_rollout_check(rollout_payload)
    if trunk_rules_path is not None and domain_rules_path is not None and input_path is not None:
        cmd = [cli_bin, "score-rollout", "--trunk-rules", str(trunk_rules_path), "--domain-rules", str(domain_rules_path), "--input", str(input_path)]
        proc = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout_s, check=False)
    else:
        proc = subprocess.run([cli_bin, "score-rollout", "--stdin-json"], input=json.dumps(rollout_payload, sort_keys=True), capture_output=True, text=True, timeout=timeout_s, check=False)
    if proc.returncode != 0:
        raise RuntimeError(f"qualia-cli score-rollout failed ({proc.returncode}): {proc.stderr.strip()}")
    parsed = json.loads(proc.stdout)
    cli_shacl_valid = bool(parsed.get("shacl_valid", False))
    capped = clamp_score_bps(int(parsed.get("score_bps", parsed.get("total_bps", 0))), shacl_valid=cli_shacl_valid)
    parsed["shacl_valid"], parsed["score_bps"], parsed["total_bps"] = cli_shacl_valid, capped, capped
    if not cli_shacl_valid:
        parsed["passed"] = False
    return parsed

def _secure_unlink_seed_file(path: str) -> None:
    try:
        size = os.path.getsize(path)
        with open(path, "r+b", buffering=0) as fh:
            fh.write(b"\x00" * size)
            fh.flush()
            os.fsync(fh.fileno())
    except OSError:
        pass
    try:
        os.unlink(path)
    except OSError:
        pass

def _write_temp_seed_file(seed_hex: str) -> str:
    raw = seed_hex.strip()
    if raw.startswith(("0x", "0X")):
        raw = raw[2:]
    seed_bytes = bytes.fromhex(raw)
    if len(seed_bytes) != 32:
        raise ValueError("seed_hex must decode to exactly 32 bytes")
    if seed_bytes == bytes(32):
        raise ValueError("seed_hex must not be all-zero")
    fd, path = tempfile.mkstemp(prefix="qualia_p64_seed_", suffix=".hex")
    try:
        os.fchmod(fd, 0o600)
        os.write(fd, seed_bytes.hex().encode("ascii"))
        os.fsync(fd)
    except Exception:
        os.close(fd)
        _secure_unlink_seed_file(path)
        raise
    os.close(fd)
    return path

def _validate_cartridge_uri(uri: Optional[str]) -> str:
    if not uri or not uri.strip():
        raise ValueError("cartridge_uri is required for pack-p64")
    t = uri.strip()
    if any(ch.isspace() or ord(ch) < 0x20 or ch == "\\" for ch in t) or ".." in t or not any(t.startswith(p) for p in _ALLOWED_URI_PREFIXES):
        raise ValueError(f"invalid or disallowed cartridge_uri: {uri!r}")
    return t

def pack_p64_via_cli(weights_path: Path | str, output_path: Path | str, matryoshka_lods: Sequence[int], host_arch: str, modality: str,
                     cli_bin: str = "qualia-cli", host_sha256_hex: Optional[str] = None, knowledge_q42_sha256_hex: Optional[str] = None,
                     rules_q42_sha256_hex: Optional[str] = None, cartridge_uri: Optional[str] = None, param_tier: Optional[int] = None,
                     forge_energy_mwh: Optional[int] = None, seed_hex: Optional[str] = None, timeout_s: int = 60) -> str:
    """Invoke `qualia-cli pack-p64` with mandatory metadata flags and zero-wiped 0o600 `--seed-file`."""
    w_path = Path(weights_path)
    if not w_path.exists() or w_path.stat().st_size == 0:
        raise FileNotFoundError(f"Trained weights file missing or empty: {w_path}")
    if len(matryoshka_lods) != 4:
        raise ValueError("matryoshka_lods must contain 4 byte offsets (LoD 3..0)")
    clean_uri = _validate_cartridge_uri(cartridge_uri)
    if isinstance(param_tier, bool) or not isinstance(param_tier, int) or not (1 <= param_tier <= 4):
        raise ValueError("param_tier must be an integer in 1..=4 for pack-p64")
    if isinstance(forge_energy_mwh, bool) or not isinstance(forge_energy_mwh, int) or forge_energy_mwh <= 0:
        raise ValueError("forge_energy_mwh must be a positive integer (> 0) for pack-p64")
    cmd = [cli_bin, "pack-p64", "--input", str(w_path), "--output", str(output_path), "--matryoshka-lods", ",".join(str(int(x)) for x in matryoshka_lods), "--host-arch", host_arch, "--modality", modality, "--cartridge-uri", clean_uri, "--param-tier", str(param_tier), "--forge-energy-mwh", str(forge_energy_mwh)]
    if host_sha256_hex: cmd.extend(["--host-sha256-hex", host_sha256_hex])
    if knowledge_q42_sha256_hex: cmd.extend(["--knowledge-q42-sha256-hex", knowledge_q42_sha256_hex])
    if rules_q42_sha256_hex: cmd.extend(["--rules-q42-sha256-hex", rules_q42_sha256_hex])
    seed_file_path: Optional[str] = None
    try:
        if seed_hex:
            seed_file_path = _write_temp_seed_file(seed_hex)
            cmd.extend(["--seed-file", seed_file_path])
        proc = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout_s, check=False)
    finally:
        if seed_file_path is not None:
            _secure_unlink_seed_file(seed_file_path)
    if proc.returncode != 0:
        raise RuntimeError(f"qualia-cli pack-p64 failed ({proc.returncode}): {proc.stderr.strip()}")
    return proc.stdout

def pack_cartridge(weights_path: Path | str, output_path: Path | str, matryoshka_lods: Sequence[int], host_arch: str, modality: str, **kwargs: Any) -> str:
    """Fail-closed cartridge packing wrapper rejecting missing or uniform-filler weight files."""
    w_path = Path(weights_path)
    if not w_path.exists():
        raise FileNotFoundError(f"Cannot pack cartridge; weights file does not exist: {w_path}")
    data = w_path.read_bytes()
    if not data or len(set(data)) <= 1:
        raise ValueError(f"Cannot pack cartridge; weights file is empty or uniform filler: {w_path}")
    return pack_p64_via_cli(w_path, output_path, matryoshka_lods, host_arch, modality, **kwargs)

def run_stage_d_grpo_loop(episodes: Sequence[Dict[str, Any]], domain_uri: str, host_profile_id: str, work_dir: Path,
                          trunk_rules_cfg: Optional[Dict[str, Any]] = None, domain_rules_cfg: Optional[Dict[str, Any]] = None,
                          cli_bin: str = "qualia-cli", dry_run: bool = True, steps: Optional[int] = None) -> Dict[str, Any]:
    work_dir.mkdir(parents=True, exist_ok=True)
    trunk_path, domain_path = work_dir / "fundamentals_rules.json", work_dir / "local_rules.json"
    trunk_path.write_text(json.dumps(trunk_rules_cfg or {"max_ground_gap_mm": 50}, indent=2), encoding="utf-8")
    domain_path.write_text(json.dumps(domain_rules_cfg or {"out_of_evidence": 0}, indent=2), encoding="utf-8")
    num_steps = min(len(episodes), steps) if steps is not None else len(episodes)
    rewards: List[float] = []
    reports: List[Dict[str, Any]] = []
    for idx in range(num_steps):
        ep = episodes[idx]
        inp_path = work_dir / f"rollout_{idx}.json"
        rollout_input = {
            "text": ep.get("output_text", ""), "output_text": ep.get("output_text", ""),
            "domain_uri": domain_uri, "host_profile": host_profile_id,
            "maturity": ep.get("maturity", "env:ComputedVerified"),
            "out_of_evidence": int(ep.get("out_of_evidence", 1 if ep.get("maturity") == "env:DraftScaffold" else 0)),
            "shacl_valid": bool(ep.get("shacl_valid", False)),
            "claims_human_attested": bool(ep.get("claims_human_attested", False)),
            "aabb_min_y_mm": int(ep["aabb_min_y_mm"]) if "aabb_min_y_mm" in ep else None,
            "terrain_y_mm": int(ep["terrain_y_mm"]) if "terrain_y_mm" in ep else None,
            "emf_samples": ep.get("emf_samples", []),
        }
        if rollout_input["aabb_min_y_mm"] is None: del rollout_input["aabb_min_y_mm"]
        if rollout_input["terrain_y_mm"] is None: del rollout_input["terrain_y_mm"]
        inp_path.write_text(json.dumps(rollout_input, indent=2), encoding="utf-8")
        rep = score_rollout_via_cli(rollout_input, cli_bin=cli_bin, trunk_rules_path=trunk_path, domain_rules_path=domain_path, input_path=inp_path, dry_run=dry_run)
        rewards.append(compute_grpo_reward(rep)); reports.append(rep)
    mean_r = sum(rewards) / float(len(rewards)) if rewards else 0.0
    std_r = math.sqrt(sum((r - mean_r) ** 2 for r in rewards) / float(len(rewards))) if rewards else 0.0
    return {"steps": num_steps, "trunk_rules_sha256": sha256_file(trunk_path), "domain_rules_sha256": sha256_file(domain_path), "mean_reward": mean_r, "rewards": rewards, "advantages": [(r - mean_r) / (std_r + 1e-8) for r in rewards], "reports": reports, "last_report": reports[-1] if reports else {}}

def _prune_model_embeddings_and_lm_head(model: Any, vocab_report: Dict[str, Any], torch_mod: Any, out_dir: Path) -> str:
    kept_idx = torch_mod.tensor(vocab_report["kept_indices"], dtype=torch_mod.long)
    in_emb = model.get_input_embeddings()
    out_emb = model.get_output_embeddings() if hasattr(model, "get_output_embeddings") else None
    tied = in_emb is not None and out_emb is not None and getattr(in_emb, "weight", None) is getattr(out_emb, "weight", None)
    if in_emb is not None and hasattr(in_emb, "weight") and int(in_emb.weight.shape[0]) > len(kept_idx):
        with torch_mod.no_grad():
            pruned_in = in_emb.weight.data.index_select(0, kept_idx.to(in_emb.weight.device)).clone()
            pruned_out = out_emb.weight.data.index_select(0, kept_idx.to(out_emb.weight.device)).clone() if (out_emb is not None and not tied and hasattr(out_emb, "weight")) else None
            model.resize_token_embeddings(len(kept_idx))
            model.get_input_embeddings().weight.data.copy_(pruned_in)
            if tied and hasattr(model, "tie_weights"):
                model.tie_weights()
            elif pruned_out is not None and model.get_output_embeddings() is not None:
                model.get_output_embeddings().weight.data.copy_(pruned_out)
    remap_path = out_dir / "token_id_remap.json"
    remap_path.write_text(json.dumps({"original_count": vocab_report["original_count"], "kept_count": vocab_report["kept_count"], "kept_indices": vocab_report["kept_indices"], "token_id_remap": vocab_report["token_id_remap"]}, sort_keys=True), encoding="utf-8")
    return str(remap_path)

def _derive_vocab_tokens_from_tokenizer(tokenizer: Any) -> List[str]:
    get_vocab = getattr(tokenizer, "get_vocab", None)
    if not callable(get_vocab):
        raise ValueError("Path C2 live training requires explicit vocab_tokens or tokenizer.get_vocab()")
    raw_vocab = get_vocab()
    if not isinstance(raw_vocab, dict) or not raw_vocab:
        raise ValueError("Path C2 tokenizer.get_vocab() returned an empty or invalid vocabulary")
    ordered = sorted(raw_vocab.items(), key=lambda kv: int(kv[1]))
    ids = [int(tid) for _, tid in ordered]
    if ids != list(range(len(ids))):
        raise ValueError("Path C2 tokenizer vocabulary IDs must be contiguous 0..N-1")
    return [str(tok) for tok, _ in ordered]

def _collect_protected_domain_tokens(domain_uri: str, tokenizer: Any, vocab_tokens: Sequence[str]) -> List[str]:
    extra: List[str] = [domain_uri]
    for attr in ("unk_token", "eos_token", "bos_token", "pad_token"):
        st = getattr(tokenizer, attr, None)
        if isinstance(st, str) and st:
            extra.append(st)
    for st in (getattr(tokenizer, "all_special_tokens", None) or ()):
        if isinstance(st, str) and st:
            extra.append(st)
    for attr in ("unk_token_id", "eos_token_id", "bos_token_id", "pad_token_id"):
        tid = getattr(tokenizer, attr, None)
        if isinstance(tid, int) and not isinstance(tid, bool) and 0 <= tid < len(vocab_tokens):
            extra.append(vocab_tokens[tid])
    for sid in (getattr(tokenizer, "all_special_ids", None) or ()):
        if isinstance(sid, int) and not isinstance(sid, bool) and 0 <= sid < len(vocab_tokens):
            extra.append(vocab_tokens[sid])
    return extra

class _PrunedTokenizerWrapper:
    """Tokenizer wrapper exposing pruned vocab_size == len(kept_indices) and remapped IDs."""
    def __init__(self, base_tokenizer: Any, vocab_report: Dict[str, Any]) -> None:
        self._base = base_tokenizer
        self._remap: Dict[int, int] = {int(k): int(v) for k, v in vocab_report["token_id_remap"].items()}
        self._kept_indices: List[int] = [int(i) for i in vocab_report["kept_indices"]]
        self._kept_tokens: List[str] = list(vocab_report["kept_tokens"])
        self._kept_vocab: Dict[str, int] = {tok: idx for idx, tok in enumerate(self._kept_tokens)}
        self.vocab_size: int = len(self._kept_indices)
        self.unk_token_id: Optional[int] = self._map_opt_id(getattr(base_tokenizer, "unk_token_id", None))
        self.eos_token_id: Optional[int] = self._map_opt_id(getattr(base_tokenizer, "eos_token_id", None))
        self.bos_token_id: Optional[int] = self._map_opt_id(getattr(base_tokenizer, "bos_token_id", None))
        self.pad_token_id: Optional[int] = self._map_opt_id(getattr(base_tokenizer, "pad_token_id", None))
        self.fallback_new_id: Optional[int] = (
            self.unk_token_id if self.unk_token_id is not None else self.eos_token_id
        )
        if self.fallback_new_id is None or not (0 <= self.fallback_new_id < self.vocab_size):
            raise ValueError("Path C2 pruned tokenizer requires unk_token_id or eos_token_id inside kept_indices")
        if self.pad_token_id is None:
            self.pad_token_id = self.fallback_new_id
        self.all_special_ids: List[int] = [
            self._remap[int(sid)]
            for sid in (getattr(base_tokenizer, "all_special_ids", None) or ())
            if int(sid) in self._remap
        ]

    def _map_opt_id(self, tid: Any) -> Optional[int]:
        if tid is None or isinstance(tid, bool):
            return None
        return self._remap.get(int(tid))

    def _remap_seq(self, ids: Sequence[int]) -> List[int]:
        assert self.fallback_new_id is not None
        return [self._remap.get(int(t), self.fallback_new_id) for t in ids]

    def __len__(self) -> int:
        return self.vocab_size

    def get_vocab(self) -> Dict[str, int]:
        return dict(self._kept_vocab)

    def encode(self, text: str, **kwargs: Any) -> List[int]:
        return self._remap_seq(self._base.encode(text, **kwargs))

    def decode(self, token_ids: Sequence[int], **kwargs: Any) -> str:
        inv = [self._kept_indices[int(t)] for t in token_ids if 0 <= int(t) < self.vocab_size]
        return self._base.decode(inv, **kwargs)

    def __call__(self, *args: Any, **kwargs: Any) -> Dict[str, Any]:
        out = dict(self._base(*args, **kwargs))
        ids = out.get("input_ids")
        if ids is not None:
            if hasattr(ids, "tolist") and hasattr(ids, "new_tensor"):
                raw = ids.tolist()
                if raw and isinstance(raw[0], list):
                    mapped = [self._remap_seq(seq) for seq in raw]
                else:
                    mapped = self._remap_seq(raw)
                out["input_ids"] = ids.new_tensor(mapped)
            elif len(ids) > 0 and isinstance(ids[0], (list, tuple)):
                out["input_ids"] = [self._remap_seq(seq) for seq in ids]
            else:
                out["input_ids"] = self._remap_seq(ids)
        return out

    def save_pretrained(self, *args: Any, **kwargs: Any) -> Any:
        return self._base.save_pretrained(*args, **kwargs)

    def __getattr__(self, name: str) -> Any:
        return getattr(self._base, name)

def _tokenize_dataset_for_sft(dataset: Any, tokenizer: Any, max_seq_length: int) -> Any:
    if not callable(tokenizer):
        raise ValueError("Path C2 live training requires a callable tokenizer to produce input_ids")
    def _tok_row(row: Dict[str, Any]) -> Dict[str, Any]:
        if "input_ids" in row and row["input_ids"] is not None:
            ids = [int(t) for t in row["input_ids"]]
            attn = [int(a) for a in row["attention_mask"]] if row.get("attention_mask") is not None else [1] * len(ids)
            labels = [int(l) for l in row["labels"]] if row.get("labels") is not None else list(ids)
            return {"input_ids": ids, "attention_mask": attn, "labels": labels}
        if "text" not in row or row["text"] is None:
            raise ValueError("Stage C dataset row lacks both 'input_ids' and 'text'")
        enc = tokenizer(str(row["text"]), truncation=True, max_length=int(max_seq_length))
        if not isinstance(enc, dict) or "input_ids" not in enc or enc["input_ids"] is None:
            raise ValueError("Path C2 tokenization failed to produce required 'input_ids'")
        ids = [int(t) for t in enc["input_ids"]]
        if not ids:
            raise ValueError("Path C2 tokenization produced empty 'input_ids'")
        attn = [int(a) for a in enc["attention_mask"]] if enc.get("attention_mask") is not None else [1] * len(ids)
        labels = [int(l) for l in enc["labels"]] if enc.get("labels") is not None else list(ids)
        return {"input_ids": ids, "attention_mask": attn, "labels": labels}
    col_names = getattr(dataset, "column_names", None)
    if col_names and "text" in col_names:
        tokenized = dataset.map(_tok_row, remove_columns=["text"])
    else:
        tokenized = dataset.map(_tok_row)
    rows = list(tokenized)
    if not rows:
        raise ValueError("Path C2 tokenized dataset is empty")
    for idx, row in enumerate(rows):
        if "input_ids" not in row or not row["input_ids"]:
            raise ValueError(f"Path C2 dataset row {idx} missing non-empty 'input_ids' after tokenization")
    return tokenized

def _remap_dataset_ids(dataset: Any, token_id_remap: Dict[int, int], special_ids: set[int],
                       fallback_new_id: Optional[int] = None) -> Any:
    pruned_vocab_size = len(token_id_remap)
    if fallback_new_id is not None and not (0 <= int(fallback_new_id) < pruned_vocab_size):
        raise ValueError(f"fallback_new_id {fallback_new_id} is outside pruned vocab range 0..{pruned_vocab_size - 1}")
    def _map_row(row: Dict[str, Any]) -> Dict[str, Any]:
        if "input_ids" not in row or row["input_ids"] is None:
            raise ValueError("Path C2 dataset row missing required 'input_ids' before remapping")
        out = {k: v for k, v in dict(row).items() if k != "text"}
        for col in ("input_ids", "labels"):
            if col not in out or out[col] is None:
                continue
            mapped: List[int] = []
            for tid in out[col]:
                it = int(tid)
                if col == "labels" and it == -100:
                    mapped.append(-100)
                elif it in token_id_remap:
                    new_id = int(token_id_remap[it])
                    if not (0 <= new_id < pruned_vocab_size):
                        raise ValueError(f"Remapped token ID {new_id} out of pruned vocab bounds")
                    mapped.append(new_id)
                elif it in special_ids:
                    raise ValueError(f"Special token ID {it} missing from Path C2 token_id_remap")
                elif fallback_new_id is not None:
                    mapped.append(-100 if col == "labels" else int(fallback_new_id))
                else:
                    raise ValueError(f"Unmapped pruned token ID {it} in Stage C dataset column {col!r}")
            out[col] = mapped
        return out
    return dataset.map(_map_row)

def _build_teacher_inputs_from_pruned(inputs: Mapping[str, Any], kept_idx_tensor: Optional[Any]) -> Dict[str, Any]:
    teacher_inputs = {k: v for k, v in dict(inputs).items() if k != "labels"}
    if kept_idx_tensor is not None and teacher_inputs.get("input_ids") is not None:
        s_ids = teacher_inputs["input_ids"]
        if hasattr(s_ids, "reshape") and hasattr(kept_idx_tensor, "index_select"):
            kept_len = int(kept_idx_tensor.shape[0])
            if hasattr(s_ids, "min") and hasattr(s_ids, "max"):
                if int(s_ids.min()) < 0 or int(s_ids.max()) >= kept_len:
                    raise ValueError("Pruned student input_ids out of range for teacher inverse remap")
            kt = kept_idx_tensor.to(s_ids.device) if hasattr(s_ids, "device") and hasattr(kept_idx_tensor, "to") else kept_idx_tensor
            teacher_inputs["input_ids"] = kt.index_select(0, s_ids.reshape(-1)).reshape(s_ids.shape)
        else:
            kept_list = [int(x) for x in (kept_idx_tensor.tolist() if hasattr(kept_idx_tensor, "tolist") else kept_idx_tensor)]
            kept_len = len(kept_list)
            def _inv_map(val: Any) -> Any:
                if isinstance(val, (list, tuple)):
                    return [_inv_map(x) for x in val]
                idx = int(val)
                if not (0 <= idx < kept_len):
                    raise ValueError("Pruned student input_ids out of range for teacher inverse remap")
                return kept_list[idx]
            teacher_inputs["input_ids"] = _inv_map(s_ids)
    return teacher_inputs

def _train_live_stage_c(cfg: Dict[str, Any], episodes: Sequence[Dict[str, Any]], out_dir: Path, ortho_lambda: float,
                        vocab_tokens: Sequence[str], domain_uri: str, lod_weights: Tuple[float, ...],
                        teacher_model: Optional[Any] = None, kl_alpha: float = 0.0) -> Dict[str, Any]:
    torch_mod, unsloth_mod, trl_mod, datasets_mod = _lazy_import_ml_backends()
    if any(m is None for m in (torch_mod, unsloth_mod, trl_mod, datasets_mod)):
        raise RuntimeError("Live Stage C training requires torch, unsloth, trl, and datasets")
    FastLanguageModel, SFTTrainer, SFTConfig = unsloth_mod.FastLanguageModel, trl_mod.SFTTrainer, trl_mod.SFTConfig
    out_dir.mkdir(parents=True, exist_ok=True)
    jsonl_path = out_dir / "stage_b_episodes.jsonl"
    with open(jsonl_path, "w", encoding="utf-8") as fh:
        for ep in episodes:
            fh.write(json.dumps({"text": f"{ep.get('prompt', '')}\n{ep.get('output_text', '')}"}) + "\n")
    load_kwargs: Dict[str, Any] = {"model_name": cfg["model_name"], "max_seq_length": cfg["max_seq_length"]}
    if cfg["gguf_packed"] and cfg["gguf_file"]:
        load_kwargs.update({"gguf_file": cfg["gguf_file"], "gguf_packed": True, "offload_layers": "auto"})
    model, tokenizer = FastLanguageModel.from_pretrained(**load_kwargs)
    _validate_distinct_teacher(model, teacher_model, kl_alpha)
    vocab_report = None
    remap_path = None
    kept_idx_tensor = None
    trainer_tokenizer = tokenizer
    if cfg["compile_path"] == "path_c2_standalone_micro_p64":
        effective_vocab = list(vocab_tokens) if vocab_tokens else _derive_vocab_tokens_from_tokenizer(tokenizer)
        extra_protected = _collect_protected_domain_tokens(domain_uri, tokenizer, effective_vocab)
        vocab_report = prune_chat_vocabulary(effective_vocab, domain_tokens=extra_protected)
        remap_path = _prune_model_embeddings_and_lm_head(model, vocab_report, torch_mod, out_dir)
        kept_idx_tensor = torch_mod.tensor(vocab_report["kept_indices"], dtype=torch_mod.long)
        trainer_tokenizer = _PrunedTokenizerWrapper(tokenizer, vocab_report)
    model = FastLanguageModel.get_peft_model(model, r=int(cfg["default_lora_rank"]), lora_alpha=int(cfg["default_lora_rank"]) * 2, lora_dropout=0, target_modules=cfg["targets"], bias="none", use_gradient_checkpointing="unsloth", random_state=3407)
    basis_dict = load_trunk_basis_safe(cfg.get("basis_path"), torch_mod, ortho_lambda if cfg["compile_path"] == "path_c1_olora_stack" else 0.0)
    dataset = datasets_mod.load_dataset("json", data_files=str(jsonl_path), split="train")
    if vocab_report is not None:
        dataset = _tokenize_dataset_for_sft(dataset, tokenizer, int(cfg["max_seq_length"]))
        specials = {int(x) for x in (getattr(tokenizer, "all_special_ids", None) or ())}
        dataset = _remap_dataset_ids(
            dataset, vocab_report["token_id_remap"], specials,
            fallback_new_id=trainer_tokenizer.fallback_new_id,
        )
    if cfg["compile_path"] == "path_c1_olora_stack":
        class UnslothOrthogonalSFTTrainer(SFTTrainer):
            def compute_loss(self, mdl: Any, inputs: Any, return_outputs: bool = False, **kwargs: Any) -> Any:
                res = super().compute_loss(mdl, inputs, return_outputs=True, **kwargs)
                base_loss, outputs = res if isinstance(res, tuple) else (res, None)
                if basis_dict:
                    base_loss = base_loss + compute_torch_olora_loss(mdl, basis_dict, ortho_lambda).to(base_loss.dtype)
                return (base_loss, outputs) if return_outputs else base_loss
        trainer = UnslothOrthogonalSFTTrainer(model=model, tokenizer=trainer_tokenizer, train_dataset=dataset, args=SFTConfig(output_dir=str(out_dir), per_device_train_batch_size=2, gradient_accumulation_steps=4, num_train_epochs=3, learning_rate=1.2e-4, optim="adamw_8bit", seed=3407))
    else:
        frozen_teacher = teacher_model
        if frozen_teacher is not None:
            frozen_teacher.eval()
            for p in frozen_teacher.parameters():
                p.requires_grad_(False)
        class MatryoshkaDistillationSFTTrainer(SFTTrainer):
            def compute_loss(self, mdl: Any, inputs: Any, return_outputs: bool = False, **kwargs: Any) -> Any:
                res = super().compute_loss(mdl, inputs, return_outputs=True, **kwargs)
                base_loss, outputs = res if isinstance(res, tuple) else (res, None)
                logits = getattr(outputs, "logits", None)
                if kl_alpha > 0.0 and logits is not None and frozen_teacher is not None:
                    t_inputs = _build_teacher_inputs_from_pruned(inputs, kept_idx_tensor)
                    with torch_mod.no_grad():
                        t_logits = frozen_teacher(**t_inputs).logits.detach()
                    if kept_idx_tensor is not None and int(t_logits.shape[-1]) > int(logits.shape[-1]):
                        t_logits = t_logits.index_select(-1, kept_idx_tensor.to(t_logits.device))
                    if t_logits.shape != logits.shape:
                        raise ValueError(f"Teacher/student logit shape mismatch after vocab projection: {tuple(t_logits.shape)} vs {tuple(logits.shape)}")
                    dim = int(logits.shape[-1])
                    widths = tuple(max(1, min(dim, (dim * w) // 64)) for w in (8, 16, 32, 64))
                    if len(set(widths)) == 4:
                        m_res = matryoshka_nested_distillation_loss(logits, t_logits, lod_widths=widths, lod_weights=lod_weights)
                        base_loss = base_loss + float(kl_alpha) * m_res["total_loss"].to(base_loss.dtype)
                return (base_loss, outputs) if return_outputs else base_loss
        trainer = MatryoshkaDistillationSFTTrainer(model=model, tokenizer=trainer_tokenizer, train_dataset=dataset, args=SFTConfig(output_dir=str(out_dir), per_device_train_batch_size=2, gradient_accumulation_steps=4, num_train_epochs=3, learning_rate=2.0e-4, optim="adamw_8bit", seed=3407))
    trainer.train()
    gguf_dir = out_dir / "gguf"
    model.save_pretrained_gguf(str(gguf_dir), trainer_tokenizer, save_method=("lora" if cfg["gguf_packed"] else "q4_k_m"))
    candidates = sorted(p for p in gguf_dir.rglob("*") if p.is_file() and p.stat().st_size > 0 and p.suffix.lower() in (".gguf", ".safetensors", ".bin"))
    if not candidates:
        raise FileNotFoundError(f"Stage C live training produced no non-empty weight artifact in {gguf_dir}")
    return {"gguf_dir": str(gguf_dir), "checkpoint_path": str(candidates[0]), "vocab_report": vocab_report, "token_id_remap_path": remap_path, "live_trained": True}

def _episode_to_state_cue_batch(ep: Dict[str, Any], idx: int) -> Tuple[List[float], List[float]]:
    if "instance_state_64_hex" in ep and "active_cue_64_hex" in ep:
        st = bytes.fromhex(ep["instance_state_64_hex"])
        cu = bytes.fromhex(ep["active_cue_64_hex"])
    else:
        st, cu = _pack_state_cue_pair(idx, idx % 8, 16384 * (idx + 1), 8192, 4096, 2048)
    _, posture, lod, flags, v0, v1, v2, v3, p0, p1, p2, p3, p4, p5, _ = struct.unpack("<QHBB4H6H32s", st)
    _, horizon, tgt_p, _, _, vx, vy, turn, accel, _ = struct.unpack("<QIHBQ4i24s", cu)
    x = [float(posture) / 7.0, float(lod) / 3.0, float(flags), float(v0 & 0x7FFF) / 32768.0, float(v1 & 0x7FFF) / 32768.0, float(v2 & 0x7FFF) / 32768.0, float(v3 & 0x7FFF) / 32768.0, float(horizon) / 30000.0]
    y = [float(tgt_p) / 7.0, float(vx) / 131072.0, float(vy) / 131072.0, float(turn) / 65536.0, float(accel) / 32768.0, float(p0 & 0x7FFF) / 32768.0, float(p1 & 0x7FFF) / 32768.0, float(p2 & 0x7FFF) / 32768.0]
    return x, y

def _quantize_mlp_weights(w1: List[List[float]], b1: List[float], w2: List[List[float]], b2: List[float]) -> Tuple[bytes, Tuple[int, int, int, int]]:
    flat = [v for row in w1 for v in row] + list(b1) + [v for row in w2 for v in row] + list(b2)
    max_abs = max((abs(v) for v in flat), default=1.0) or 1.0
    scale = max_abs / 127.0
    q_bytes = bytes((max(-127, min(127, int(round(v / scale)))) & 0xFF) for v in flat)
    payload = struct.pack("<4sHHfII", b"P64W", 1, len(w1[0]), float(scale), len(w1), len(w2)) + q_bytes
    n = len(payload)
    lods = (max(1, n // 8), max(1, n // 4), max(1, n // 2), n)
    return payload, lods

@dataclass
class OrthogonalMultiHostSFTTrainer:
    host_profile_id: str
    domain_uri: str
    ortho_lambda: float = 0.25
    trunk_basis_rows: List[List[float]] = field(default_factory=list)
    lod_weights: Tuple[float, ...] = (0.40, 0.30, 0.20, 0.10)

    def __post_init__(self) -> None:
        canonical, profile = resolve_host_profile(self.host_profile_id)
        self.canonical_host_id, self.profile = canonical, profile
        self.torch_mod, self.unsloth_mod, _, _ = _lazy_import_ml_backends()

    def compute_step_loss(self, student_vec: Sequence[float], teacher_vec: Sequence[float], lora_a_rows: Sequence[Sequence[float]], lod_widths: Sequence[int] = (8, 16, 32, 64)) -> Dict[str, Any]:
        matryoshka = matryoshka_nested_distillation_loss(student_vec, teacher_vec, lod_widths=lod_widths, lod_weights=self.lod_weights)
        ortho_pen = orthogonal_subspace_penalty(lora_a_rows, self.trunk_basis_rows, self.ortho_lambda)
        return {"task_loss": matryoshka["total_loss"], "ortho_penalty": float(ortho_pen), "total_loss": float(matryoshka["total_loss"]) + float(ortho_pen), "per_lod_errors": matryoshka["per_lod_errors"]}

    def train_stage_b(self, episodes: Sequence[Dict[str, Any]], dry_run: bool = True, weights_out_path: Optional[Path | str] = None, epochs: Optional[int] = None, learning_rate: float = 0.08) -> Dict[str, Any]:
        """Optimize linear micro-MLP over (InstanceState64, ActiveCue64) batches and optionally write quantized weights."""
        if not episodes:
            raise ValueError("Stage B requires at least one verified episode")
        batches = [_episode_to_state_cue_batch(ep, i) for i, ep in enumerate(episodes)]
        in_d, hid_d, out_d = 8, 12, 8
        w1 = [[math.sin(0.37 * (h + 1) * (j + 1)) * 0.25 for j in range(in_d)] for h in range(hid_d)]
        b1 = [0.0] * hid_d
        w2 = [[math.cos(0.29 * (o + 1) * (h + 1)) * 0.25 for h in range(hid_d)] for o in range(out_d)]
        b2 = [0.0] * out_d
        n_epochs = epochs if epochs is not None else (4 if dry_run else 25)
        initial_loss: Optional[float] = None
        final_loss = 0.0
        for _ in range(max(1, n_epochs)):
            gw1 = [[0.0] * in_d for _ in range(hid_d)]
            gb1 = [0.0] * hid_d
            gw2 = [[0.0] * hid_d for _ in range(out_d)]
            gb2 = [0.0] * out_d
            epoch_loss = 0.0
            for idx, (x, target) in enumerate(batches):
                h_pre = [b1[h] + sum(w1[h][j] * x[j] for j in range(in_d)) for h in range(hid_d)]
                h_act = [math.tanh(v) for v in h_pre]
                y_pred = [b2[o] + sum(w2[o][h] * h_act[h] for h in range(hid_d)) for o in range(out_d)]
                diff = [y_pred[o] - target[o] for o in range(out_d)]
                mse = sum(d * d for d in diff) / float(out_d)
                lora_a = episodes[idx].get("lora_a_rows", [[0.0] * 4])
                ortho = float(orthogonal_subspace_penalty(lora_a, self.trunk_basis_rows, self.ortho_lambda)) if self.trunk_basis_rows else 0.0
                epoch_loss += mse + ortho
                d_out = [2.0 * d / float(out_d) for d in diff]
                for o in range(out_d):
                    gb2[o] += d_out[o]
                    for h in range(hid_d):
                        gw2[o][h] += d_out[o] * h_act[h]
                for h in range(hid_d):
                    dh = sum(w2[o][h] * d_out[o] for o in range(out_d)) * (1.0 - h_act[h] * h_act[h])
                    gb1[h] += dh
                    for j in range(in_d):
                        gw1[h][j] += dh * x[j]
            inv_n = 1.0 / float(len(batches))
            mean_loss = epoch_loss * inv_n
            if initial_loss is None:
                initial_loss = mean_loss
            final_loss = mean_loss
            for o in range(out_d):
                b2[o] -= learning_rate * gb2[o] * inv_n
                for h in range(hid_d):
                    w2[o][h] -= learning_rate * gw2[o][h] * inv_n
            for h in range(hid_d):
                b1[h] -= learning_rate * gb1[h] * inv_n
                for j in range(in_d):
                    w1[h][j] -= learning_rate * gw1[h][j] * inv_n
        blob, lod_offsets = _quantize_mlp_weights(w1, b1, w2, b2)
        saved_path: Optional[str] = None
        if weights_out_path is not None:
            wp = Path(weights_out_path)
            wp.parent.mkdir(parents=True, exist_ok=True)
            wp.write_bytes(blob)
            saved_path = str(wp)
        return {
            "host_profile": self.host_profile_id, "canonical_host_profile": self.canonical_host_id,
            "host_arch": self.profile["host_arch"], "compile_path": self.profile["compile_path"],
            "steps": len(episodes) * max(1, n_epochs), "epochs": max(1, n_epochs),
            "initial_loss": float(initial_loss or 0.0), "final_loss": float(final_loss),
            "loss_decreased": float(final_loss) < float(initial_loss or 0.0),
            "mean_total_loss": float(final_loss), "zero_hidden_state_bus": True,
            "dry_run": dry_run, "weights_path": saved_path, "quantized_bytes_len": len(blob),
            "matryoshka_lod_offsets": lod_offsets,
        }

def run_forge_pipeline(host_profile_id: str, domain_uri: str, episodes: Optional[Sequence[Dict[str, Any]]] = None,
                       vocab_tokens: Sequence[str] = (), trunk_basis_rows: Optional[List[List[float]]] = None,
                       work_dir: Optional[Path | str] = None, dry_run: bool = True, cli_bin: str = "qualia-cli",
                       pack_p64: bool = False, weights_path: Optional[Path | str] = None,
                       teacher_model: Optional[Any] = None, kl_alpha: float = 0.0,
                       forge_energy_mwh: int = 420) -> Dict[str, Any]:
    canonical_id, profile = resolve_host_profile(host_profile_id)
    ep_list = list(episodes) if episodes else synthesize_stage_b_episodes(domain_uri, [{"title": f"Grounded Seed ({domain_uri})", "species": "Eucalyptus pauciflora"}])
    live_vocab = list(vocab_tokens) if vocab_tokens else []
    dry_vocab = live_vocab if live_vocab else [f"chat_{i:03d}" for i in range(180)] + list(PROTECTED_SYNTAX_TOKENS)
    tmp_ctx = tempfile.TemporaryDirectory() if work_dir is None else None
    try:
        root = Path(tmp_ctx.name) if tmp_ctx is not None else Path(work_dir)  # type: ignore[arg-type]
        root.mkdir(parents=True, exist_ok=True)
        facts_path, rules_path, episodes_path = root / "local_facts.q42", root / "local_rules.q42", root / "episodes.q42"
        facts_path.write_bytes(encode_q42_nquins_binary([{"subject": f"{domain_uri}#facts", "predicate": "env:verifiedRule", "object": f"{domain_uri}#species", "graph": domain_uri, "temporal_epoch": 1, "flags_and_tier": 3}]))
        rules_path.write_bytes(encode_q42_nquins_binary([{"subject": f"{domain_uri}#rules", "predicate": "p64:repairedShape", "object": f"{domain_uri}#shape", "graph": domain_uri, "temporal_epoch": 1, "flags_and_tier": 3}]))
        ep_nquins = [{"subject": f"{domain_uri}#ep/{i}", "predicate": ("p64:outOfEvidence" if ep.get("out_of_evidence") else "env:verifiedRule"), "object": str(ep.get("episode_id", i)), "graph": domain_uri, "temporal_epoch": i + 1, "flags_and_tier": 1 if ep.get("maturity") == "env:DraftScaffold" else 3} for i, ep in enumerate(ep_list)]
        episodes_path.write_bytes(encode_q42_nquins_binary(ep_nquins))
        stage_a = {"domain_uri": domain_uri, "local_facts_q42_sha256": sha256_file(facts_path), "local_rules_q42_sha256": sha256_file(rules_path), "episodes_q42_sha256": sha256_file(episodes_path), "q42_format": "nquin48_le"}
        trainer = OrthogonalMultiHostSFTTrainer(host_profile_id=canonical_id, domain_uri=domain_uri, trunk_basis_rows=trunk_basis_rows or [[1.0, 0.0, 0.0, 0.0]])
        stage_b_out = None if (pack_p64 and weights_path is not None) else (root / "weights.bin")
        stage_b = trainer.train_stage_b(ep_list, dry_run=dry_run, weights_out_path=stage_b_out)
        stage_c_res: Optional[Dict[str, Any]] = None
        if dry_run:
            vocab_report = prune_chat_vocabulary(dry_vocab, domain_tokens=[domain_uri]) if profile["compile_path"] == "path_c2_standalone_micro_p64" else None
        else:
            stage_c_res = _train_live_stage_c(profile, ep_list, root / "stage_c", trainer.ortho_lambda, live_vocab, domain_uri, trainer.lod_weights, teacher_model=teacher_model, kl_alpha=kl_alpha)
            vocab_report = stage_c_res.get("vocab_report")
        grpo_summary = run_stage_d_grpo_loop(ep_list, domain_uri=domain_uri, host_profile_id=canonical_id, work_dir=root / "stage_d", cli_bin=cli_bin, dry_run=dry_run)
        packed_path = None
        if pack_p64 and not dry_run:
            if weights_path is not None:
                w_file = Path(weights_path)
            elif stage_c_res is not None and stage_c_res.get("checkpoint_path"):
                w_file = Path(stage_c_res["checkpoint_path"])
            else:
                raise FileNotFoundError("pack_p64 failed closed: live Stage C produced no checkpoint and no weights_path was supplied")
            if not w_file.exists() or w_file.stat().st_size == 0:
                raise FileNotFoundError(f"pack_p64 failed closed: missing or empty weights file {w_file}")
            sz = w_file.stat().st_size
            lods = (max(1, sz // 8), max(1, sz // 4), max(1, sz // 2), sz)
            packed_path = str(root / f"{canonical_id}.p64")
            pack_cartridge(w_file, packed_path, lods, profile["host_arch"], profile["modality"], cli_bin=cli_bin, knowledge_q42_sha256_hex=stage_a["local_facts_q42_sha256"], rules_q42_sha256_hex=stage_a["local_rules_q42_sha256"], cartridge_uri=domain_uri, param_tier=_COMPUTE_TIER_INT[profile["compute_tier"]], forge_energy_mwh=forge_energy_mwh)
        receipt_body = {"stage_a": stage_a, "host": canonical_id, "stage_d": grpo_summary["last_report"]}
        return {"schema": SCHEMA_EXPORT_RECEIPT, "host_profile": canonical_id, "host_arch": profile["host_arch"], "compile_path": profile["compile_path"], "modality": profile["modality"], "stage_a_bundle": stage_a, "stage_b_metrics": stage_b, "stage_c_vocab_prune": vocab_report, "stage_c_metrics": stage_c_res, "stage_d_grpo": grpo_summary, "stage_d_score": grpo_summary["last_report"], "packed_p64_path": packed_path, "artifact_sha256": sha256_bytes(json.dumps(receipt_body, sort_keys=True, separators=(",", ":")).encode("utf-8"))}
    finally:
        if tmp_ctx is not None:
            tmp_ctx.cleanup()
