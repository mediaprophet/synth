#!/usr/bin/env python3
"""
Tests for Synth Storytelling Volume II Colab Wave v3 (`colab_wave_v3.py` & `model-pins.json`).
Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

Runnable directly with `pytest vendor/colab/tests/test_colab_wave_v3.py` or
`python -m unittest vendor/colab/tests/test_colab_wave_v3.py`.
"""

from __future__ import annotations

import hashlib
import inspect
import json
import math
import os
import shutil
import struct
import sys
import tempfile
import unittest
from pathlib import Path
from typing import List, Optional, Sequence, Tuple
from unittest import mock

COLAB_DIR = Path(__file__).resolve().parent.parent
if str(COLAB_DIR) not in sys.path:
    sys.path.insert(0, str(COLAB_DIR))

import colab_wave_v3 as v3  # noqa: E402


def _atomic_write_json(path: Path, payload: object) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_name(f"{path.name}.tmp")
    tmp.write_text(json.dumps(payload, indent=2), encoding="utf-8")
    os.replace(tmp, path)


def _encode_openexr2_scanline_rgba32f(
    width: int,
    height: int,
    pixels_rgba: Sequence[Tuple[float, float, float, float]],
) -> bytes:
    """Encode a valid single-part uncompressed scanline OpenEXR 2.0 RGBA f32 frame."""
    assert len(pixels_rgba) == width * height
    out = bytearray()
    out.extend(b"\x76\x2f\x31\x01")
    out.extend(struct.pack("<I", 2))

    chlist = bytearray()
    for name in ("A", "B", "G", "R"):
        chlist.extend(name.encode("ascii") + b"\x00")
        chlist.extend(struct.pack("<iB3sii", 2, 1, b"\x00\x00\x00", 1, 1))
    chlist.append(0)

    def push_attr(attr_name: str, attr_type: str, payload: bytes) -> None:
        out.extend(attr_name.encode("ascii") + b"\x00")
        out.extend(attr_type.encode("ascii") + b"\x00")
        out.extend(struct.pack("<i", len(payload)))
        out.extend(payload)

    push_attr("channels", "chlist", bytes(chlist))
    push_attr("compression", "compression", b"\x00")
    box2i = struct.pack("<iiii", 0, 0, width - 1, height - 1)
    push_attr("dataWindow", "box2i", box2i)
    push_attr("displayWindow", "box2i", box2i)
    push_attr("lineOrder", "lineOrder", b"\x00")
    push_attr("pixelAspectRatio", "float", struct.pack("<f", 1.0))
    push_attr("screenWindowCenter", "v2f", struct.pack("<ff", 0.0, 0.0))
    push_attr("screenWindowWidth", "float", struct.pack("<f", 1.0))
    out.append(0)

    row_bytes = width * 4 * 4
    first_off = len(out) + height * 8
    for y in range(height):
        out.extend(struct.pack("<Q", first_off + y * (8 + row_bytes)))

    for y in range(height):
        out.extend(struct.pack("<ii", y, row_bytes))
        row = pixels_rgba[y * width : (y + 1) * width]
        for ch_idx in (3, 2, 1, 0):  # A, B, G, R sorted order
            for px in row:
                out.extend(struct.pack("<f", float(px[ch_idx])))
    return bytes(out)


def _encode_calibrated_23_lufs_pcm16_wav(sample_rate_hz: int = 48_000, duration_s: float = 1.0) -> bytes:
    """
    Encode a deterministic multi-harmonic stereo PCM16 WAV calibrated to -23.0 LUFS
    under ITU-R BS.1770-4 K-weighting (unit-RMS harmonic mix scaled to 0.0766).
    """
    total_frames = int(round(sample_rate_hz * duration_s))
    # Orthogonal harmonic weights normalized so sum(w_k^2) = 1.0, K-weight calibrated to -23.00 LUFS stereo
    harmonics = ((220.0, 0.60), (330.0, 0.50), (550.0, 0.45), (880.0, 0.4330127))
    rms_scale = 0.06952

    pcm_bytes = bytearray()
    for i in range(total_frames):
        t = i / float(sample_rate_hz)
        val = 0.0
        for freq, weight in harmonics:
            val += weight * math.sin(2.0 * math.pi * freq * t)
        sample = max(-1.0, min(0.9999695, val * rms_scale))
        q = int(round(sample * 32768.0))
        q = max(-32768, min(32767, q))
        pcm_bytes.extend(struct.pack("<hh", q, q))

    data_size = len(pcm_bytes)
    riff_size = 36 + data_size
    hdr = struct.pack(
        "<4sI4s4sIHHIIHH4sI",
        b"RIFF",
        riff_size,
        b"WAVE",
        b"fmt ",
        16,
        1,  # PCM
        2,  # stereo
        sample_rate_hz,
        sample_rate_hz * 4,
        4,
        16,
        b"data",
        data_size,
    )
    return hdr + bytes(pcm_bytes)


def _locate_built_etalon_gate_validator() -> Optional[Path]:
    env_bin = os.environ.get("ETALON_GATE_VALIDATOR_BIN", "").strip()
    if env_bin and Path(env_bin).is_file():
        return Path(env_bin)
    path_bin = shutil.which("etalon-gate-validator")
    if path_bin and Path(path_bin).is_file():
        return Path(path_bin)

    repo_root = COLAB_DIR.parent.parent
    etalon_root = repo_root.parent / "etalon"
    exe_name = "etalon-gate-validator.exe" if os.name == "nt" else "etalon-gate-validator"
    for profile_dir in ("release", "debug"):
        cand = etalon_root / "target" / profile_dir / exe_name
        if cand.is_file():
            return cand
    return None


class TestColabWaveV3Real(unittest.TestCase):
    def test_a_zero_qstv3_stub_and_no_hardcoded_passed_gate(self) -> None:
        self.assertFalse(hasattr(v3, "_deterministic_shot_artifact_bytes"))
        src = inspect.getsource(v3)
        self.assertNotIn("QSTV3", src)
        self.assertNotIn("_deterministic_shot_artifact_bytes", src)
        self.assertNotIn('"status": "passed"', src)
        self.assertNotIn("'status': 'passed'", src)

    def test_b_placeholder_and_mismatched_model_pins_fail_closed(self) -> None:
        pins = v3.load_model_pins()
        self.assertEqual(pins["schema"], "synth.colab-model-pins/v3")
        for model_id, entry in pins["models"].items():
            self.assertEqual(
                entry["pin_status"],
                "requires_verified_digest_at_provision",
                f"{model_id} must not ship placeholder digests",
            )
            self.assertIsNone(entry["sha256_manifest"])
            self.assertIn("/", entry["repo"])
            self.assertTrue(entry["revision"])
            with self.assertRaises(v3.ModelPinVerificationError):
                v3.verify_model_pin_sha256(entry, weight_path=None, model_id=model_id)

        with tempfile.TemporaryDirectory() as tmp:
            weight_file = Path(tmp) / "weights.safetensors"
            weight_file.write_bytes(b"real-weight-bytes-payload-for-sha256-check")
            real_sha = hashlib.sha256(weight_file.read_bytes()).hexdigest()

            for bad_sha in (
                "55aa00412301a14bcdef0123456789abcdef0123456789abcdef012345678901",
                "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
                "0" * 64,
                "ab" * 32,
                ("a" * 63) + "b",
                "not-hex",
                None,
            ):
                bad_entry = {
                    "repo": "Wan-AI/Wan2.2-I2V-A14B",
                    "revision": "main",
                    "pin_status": "verified",
                    "sha256_manifest": bad_sha,
                }
                with self.assertRaises(v3.ModelPinVerificationError):
                    v3.verify_model_pin_sha256(bad_entry, weight_file, model_id="bad_pin")

            wrong_real_sha = hashlib.sha256(b"completely-different-weight-payload").hexdigest()
            mismatch_entry = {
                "repo": "Wan-AI/Wan2.2-I2V-A14B",
                "revision": "main",
                "pin_status": "verified",
                "sha256_manifest": wrong_real_sha,
            }
            with self.assertRaises(v3.ModelPinVerificationError):
                v3.verify_model_pin_sha256(mismatch_entry, weight_file, model_id="mismatch")

            valid_entry = {
                "repo": "Wan-AI/Wan2.2-I2V-A14B",
                "revision": "main",
                "pin_status": "verified",
                "sha256_manifest": real_sha,
            }
            verified_hex = v3.verify_model_pin_sha256(valid_entry, weight_file, model_id="valid")
            self.assertEqual(verified_hex, real_sha)

            # Verify execute_story_wave_v3 fails closed on unprovisioned model-pins.json
            job_dir = Path(tmp) / "job_fail"
            job_dir.mkdir(parents=True, exist_ok=True)
            with self.assertRaises(v3.ModelPinVerificationError):
                v3.execute_story_wave_v3(
                    "job_unpinned_01",
                    "linear_video_diffusion_shot_wave",
                    v3.PROFILE_A1_L4,
                    {
                        "job_id": "job_unpinned_01",
                        "routine": "linear_video_diffusion_shot_wave",
                        "params": {
                            "model_id": "wan2_2_i2v_14b",
                            "shots": [
                                {
                                    "scene_index": 1,
                                    "shot_index": 1,
                                    "duration_flicks": v3.FLICKS_PER_SECOND,
                                    "guide_hash": "blake3_guide_01",
                                }
                            ],
                        },
                    },
                    job_dir,
                    _atomic_write_json,
                    v3.sha256_file,
                )

    def test_c_missing_etalon_gate_validator_and_missing_runtime_fail_closed(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            exr_path = root / "f0.exr"
            wav_path = root / "audio.wav"
            exr_path.write_bytes(
                _encode_openexr2_scanline_rgba32f(16, 16, [(0.25, 0.25, 0.25, 1.0)] * 256)
            )
            wav_path.write_bytes(_encode_calibrated_23_lufs_pcm16_wav(48_000, 1.0))

            missing_bin = root / "nonexistent-etalon-gate-validator"
            with mock.patch.dict(
                os.environ,
                {"ETALON_GATE_VALIDATOR_BIN": str(missing_bin), "PATH": ""},
            ):
                with self.assertRaises(FileNotFoundError):
                    v3.resolve_etalon_gate_validator_bin()
                with self.assertRaises(v3.GateValidationError):
                    v3.run_etalon_gate_validator([exr_path], wav_path)

            # With provisioned pin + matching weight file, missing diffusers/CUDA runtime fails closed
            weight_file = root / "model_index.json"
            weight_file.write_bytes(b'{"_class_name": "WanImageToVideoPipeline"}')
            weight_sha = hashlib.sha256(weight_file.read_bytes()).hexdigest()
            custom_pins = root / "custom-pins.json"
            custom_pins.write_text(
                json.dumps(
                    {
                        "schema": "synth.colab-model-pins/v3",
                        "models": {
                            "wan2_2_i2v_14b": {
                                "repo": "Wan-AI/Wan2.2-I2V-A14B",
                                "revision": "main",
                                "diffusers_pipeline": "WanImageToVideoPipeline",
                                "weight_relpath": "model_index.json",
                                "spdx_license": "Apache-2.0",
                                "commercial_allowed": True,
                                "min_profile": v3.PROFILE_A1_L4,
                                "min_vram_gib": 22,
                                "pin_status": "verified",
                                "sha256_manifest": weight_sha,
                            }
                        },
                    }
                ),
                encoding="utf-8",
            )
            job_dir = root / "job_no_runtime"
            job_dir.mkdir(parents=True, exist_ok=True)
            with mock.patch.dict(os.environ, {"ETALON_GATE_VALIDATOR_BIN": str(missing_bin), "PATH": ""}):
                # Either fails with ColabWaveDiagnosticError (no diffusers/CUDA) or GateValidationError
                with self.assertRaises((v3.ColabWaveDiagnosticError, v3.GateValidationError)):
                    v3.execute_story_wave_v3(
                        "job_no_runtime_01",
                        "linear_video_diffusion_shot_wave",
                        v3.PROFILE_A1_L4,
                        {
                            "job_id": "job_no_runtime_01",
                            "routine": "linear_video_diffusion_shot_wave",
                            "params": {
                                "pins_path": str(custom_pins),
                                "model_id": "wan2_2_i2v_14b",
                                "model_weights_path": str(weight_file),
                                "shots": [
                                    {
                                        "scene_index": 1,
                                        "shot_index": 1,
                                        "duration_flicks": v3.FLICKS_PER_SECOND,
                                        "guide_hash": "blake3_guide_02",
                                    }
                                ],
                            },
                        },
                        job_dir,
                        _atomic_write_json,
                        v3.sha256_file,
                    )
                self.assertFalse((job_dir / "shot_01_001.mp4").exists())

    def test_d_real_etalon_gate_validator_subprocess_receipt_and_strobe_reject(self) -> None:
        gate_bin = _locate_built_etalon_gate_validator()
        if gate_bin is None:
            self.skipTest(
                "etalon-gate-validator binary not built on host (set ETALON_GATE_VALIDATOR_BIN or build etalon-gate-validator)"
            )

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            steady_px = [(0.22 + 0.04 * (i % 16) / 16.0, 0.24, 0.21, 1.0) for i in range(16 * 16)]
            steady_bytes = _encode_openexr2_scanline_rgba32f(16, 16, steady_px)
            exr_paths: List[Path] = []
            for idx in range(24):
                p = root / f"frame_{idx:03d}.exr"
                p.write_bytes(steady_bytes)
                exr_paths.append(p)

            wav_path = root / "mix_23lufs.wav"
            wav_path.write_bytes(_encode_calibrated_23_lufs_pcm16_wav(48_000, 1.0))

            out_json = root / "receipt.json"
            receipt = v3.run_etalon_gate_validator(
                exr_paths,
                wav_path,
                fps=24.0,
                max_flash_hz=2.5,
                target_lufs=-23.0,
                lufs_tolerance=1.0,
                max_true_peak_dbtp=-1.0,
                out_json_path=out_json,
                gate_validator_bin=gate_bin,
            )
            self.assertEqual(receipt["schema"], "etalon.gate-validator.receipt/v1")
            self.assertTrue(receipt["passed"])
            self.assertEqual(receipt["status"], "passed")
            self.assertTrue(receipt["harding"]["harding_safe"])
            self.assertLess(receipt["harding"]["max_flash_hz"], 2.5)
            self.assertTrue(receipt["audio"]["loudness_compliant"])
            self.assertTrue(receipt["sanctuary"]["passed"])
            self.assertEqual(len(receipt["gate_validator_binary_sha256"]), 64)
            self.assertTrue(out_json.is_file())

            # Real 12 Hz strobe EXR sequence MUST fail closed via real etalon-gate-validator
            strobe_paths: List[Path] = []
            for idx in range(25):
                val = 0.02 if idx % 2 == 0 else 0.92
                sp = root / f"strobe_{idx:03d}.exr"
                sp.write_bytes(_encode_openexr2_scanline_rgba32f(16, 16, [(val, val, val, 1.0)] * 256))
                strobe_paths.append(sp)

            with self.assertRaises(v3.GateValidationError) as ctx:
                v3.run_etalon_gate_validator(
                    strobe_paths,
                    wav_path,
                    fps=24.0,
                    max_flash_hz=2.5,
                    target_lufs=-23.0,
                    lufs_tolerance=1.0,
                    gate_validator_bin=gate_bin,
                )
            self.assertEqual(ctx.exception.returncode, 2)
            self.assertIsNotNone(ctx.exception.receipt)
            self.assertFalse(ctx.exception.receipt["passed"])
            self.assertFalse(ctx.exception.receipt["harding"]["harding_safe"])

            # End-to-end execute_story_wave_v3 with verified model pin + resumed EXR checkpoint + real etalon-gate-validator
            weight_file = root / "model_index.json"
            weight_file.write_bytes(b'{"_class_name": "WanImageToVideoPipeline"}')
            weight_sha = hashlib.sha256(weight_file.read_bytes()).hexdigest()
            custom_pins = root / "pins.json"
            custom_pins.write_text(
                json.dumps(
                    {
                        "schema": "synth.colab-model-pins/v3",
                        "models": {
                            "wan2_2_i2v_14b": {
                                "repo": "Wan-AI/Wan2.2-I2V-A14B",
                                "revision": "main",
                                "weight_relpath": "model_index.json",
                                "spdx_license": "Apache-2.0",
                                "commercial_allowed": True,
                                "min_profile": v3.PROFILE_A1_L4,
                                "min_vram_gib": 22,
                                "pin_status": "verified",
                                "sha256_manifest": weight_sha,
                            }
                        },
                    }
                ),
                encoding="utf-8",
            )
            job_dir = root / "job_e2e"
            ckpt_dir = root / "ckpt_e2e"
            job_dir.mkdir(parents=True, exist_ok=True)
            ckpt_dir.mkdir(parents=True, exist_ok=True)
            shot_exr = job_dir / "shot_01_001.exr"
            shot_exr.write_bytes(steady_bytes)
            shot_sha = v3.sha256_file(shot_exr)
            _atomic_write_json(
                ckpt_dir / "shot_01_001.checkpoint.json",
                {
                    "schema": "synth.colab-shot-checkpoint/v3",
                    "job_id": "job_e2e_01",
                    "routine": "linear_video_diffusion_shot_wave",
                    "scene_index": 1,
                    "shot_index": 1,
                    "duration_flicks": v3.FLICKS_PER_SECOND,
                    "guide_hash": "blake3_guide_e2e",
                    "model_id": "wan2_2_i2v_14b",
                    "model_sha256": weight_sha,
                    "artifact_filename": "shot_01_001.exr",
                    "artifact_sha256": shot_sha,
                    "status": "completed",
                },
            )
            outputs, _ovox, model_prov, stage_ckpts, mech_gate = v3.execute_story_wave_v3(
                "job_e2e_01",
                "linear_video_diffusion_shot_wave",
                v3.PROFILE_A1_L4,
                {
                    "job_id": "job_e2e_01",
                    "routine": "linear_video_diffusion_shot_wave",
                    "params": {
                        "pins_path": str(custom_pins),
                        "model_id": "wan2_2_i2v_14b",
                        "model_weights_path": str(weight_file),
                        "exr_paths": [str(p) for p in exr_paths],
                        "wav_path": str(wav_path),
                        "gate_validator_bin": str(gate_bin),
                        "max_flash_hz": 2.5,
                        "shots": [
                            {
                                "scene_index": 1,
                                "shot_index": 1,
                                "duration_flicks": v3.FLICKS_PER_SECOND,
                                "guide_hash": "blake3_guide_e2e",
                                "artifact_ext": "exr",
                            }
                        ],
                    },
                },
                job_dir,
                _atomic_write_json,
                v3.sha256_file,
                ckpt_dir,
            )
            self.assertEqual(len(stage_ckpts), 8)
            by_stage = {s["stage"]: s["status"] for s in stage_ckpts}
            self.assertEqual(by_stage["01_ingest_and_consent_verify"], "completed")
            self.assertEqual(by_stage["02_previs_6channel_guides"], "completed")
            self.assertEqual(by_stage["03_geometry_rig_3dgs_lod"], "skipped_not_applicable")
            self.assertEqual(by_stage["04_surface_emf_wave_optics"], "skipped_not_applicable")
            self.assertEqual(by_stage["05_video_cg_shot_synthesis"], "completed")
            self.assertEqual(by_stage["06_qac64_spatial_audio_foley"], "completed")
            self.assertEqual(by_stage["07_oklab_continuity_and_seal"], "completed")
            self.assertEqual(by_stage["08_harding_r128_sentinel_gate"], "completed")
            self.assertTrue(outputs)
            self.assertEqual(model_prov["sha256_manifest"], weight_sha)
            self.assertTrue(mech_gate["passed"])
            self.assertEqual(mech_gate["status"], "passed")
            self.assertEqual(mech_gate["resumed_shots"], 1)
            self.assertTrue(mech_gate["prolog_sentinel_42mib_zero_heap_verified"])
            self.assertGreater(mech_gate["peak_sentinel_arena_bytes"], 0)
            self.assertLessEqual(mech_gate["peak_sentinel_arena_bytes"], v3.PROLOG_SENTINEL_MAX_BYTES)
            self.assertTrue(mech_gate["whole_file_crc32c_verified"])
            self.assertGreaterEqual(mech_gate["ebu_r128_integrated_lufs"], -24.0)
            self.assertLessEqual(mech_gate["ebu_r128_integrated_lufs"], -22.0)
            self.assertTrue(mech_gate["receipt_blake3_digest"])

    def test_e_sanctuary_taint_consent_and_harding_fail_closed(self) -> None:
        # 1. Sanctuary taint rejected in route validation (top-level and deep nested) and consent gate
        ok, _ = v3.validate_v3_story_route(
            "linear_video_diffusion_shot_wave",
            v3.PROFILE_A1_L4,
            {"sanctuary_tainted_local_only": True},
        )
        self.assertFalse(ok)

        for nested_params in (
            {"shots": [{"scene_index": 1, "shot_index": 1, "sanctuary_tainted_local_only": True}]},
            {"nested": [{"epistemic": {"classification": "TaintedLocalOnly"}}]},
            {"tags": ["safe", "sanctuary:TaintedLocalOnly"]},
            {"deep": {"tuple_wrap": ({"tainted_local_only": True},)}},
        ):
            ok_nested, reason_nested = v3.validate_v3_story_route(
                "linear_video_diffusion_shot_wave",
                v3.PROFILE_A1_L4,
                nested_params,
            )
            self.assertFalse(ok_nested, f"deep Sanctuary payload must fail route check: {nested_params!r}")
            self.assertIn("TaintedLocalOnly", reason_nested)

        with self.assertRaises(PermissionError):
            v3.verify_story_living_consent_and_harding(
                {"params": {"sanctuary_tainted_local_only": True}}
            )

        with self.assertRaises(PermissionError):
            v3.verify_story_living_consent_and_harding(
                {
                    "params": {
                        "shots": [
                            {
                                "scene_index": 1,
                                "shot_index": 2,
                                "sanctuary_tainted_local_only": True,
                            }
                        ]
                    }
                }
            )

        # 2. Living NaturalPerson missing ML-DSA-87 fails closed
        with self.assertRaises(PermissionError):
            v3.verify_story_living_consent_and_harding(
                {
                    "params": {
                        "characters": [
                            {
                                "id": "Actor_001",
                                "depicts_living_natural_person": True,
                                "voice_likeness_consent": {
                                    "qecp_ed25519_verified": True,
                                    "qecp_ml_dsa_87_verified": False,
                                    "revoked": False,
                                },
                            }
                        ]
                    }
                }
            )

        # 3. Harding flash >= 3.0 Hz or <= 0.0 Hz or NaN fails closed
        for bad_hz in (3.0, 6.0, 0.0, -1.0, float("nan")):
            with self.assertRaises(ValueError):
                v3.verify_story_living_consent_and_harding({"params": {"max_flash_hz": bad_hz}})

        # Valid consent + < 3.0 Hz Harding passes
        v3.verify_story_living_consent_and_harding(
            {
                "params": {
                    "max_flash_hz": 2.4,
                    "characters": [
                        {
                            "id": "Actor_001",
                            "depicts_living_natural_person": True,
                            "voice_likeness_consent": {
                                "qecp_ed25519_verified": True,
                                "qecp_ml_dsa_87_verified": True,
                                "revoked": False,
                            },
                        }
                    ],
                }
            }
        )

    def test_f_profile_a1_a2_b_c_routing_and_canonical_aliases(self) -> None:
        canonical_routines = (
            "narrative_storyboard_and_guide_wave",
            "linear_video_diffusion_shot_wave",
            "cg_3d_scene_path_trace_wave",
            "hybrid_plate_and_cg_composite_wave",
            "sonic_dialogue_foley_score_wave",
        )
        legacy_aliases = (
            "story_character_rig_3d_synth_wave",
            "story_video_i2v_flf2v_wave",
            "story_3d_cg_pathtrace_3dgs_wave",
            "story_master_assembly_abr_wave",
            "story_audio_tts_qac_foley_wave",
        )

        for r in canonical_routines + legacy_aliases:
            self.assertIn(r, v3.V3_STORY_WAVE_ROUTINES)
            self.assertIn(v3.resolve_canonical_routine(r), canonical_routines)

            # Profile A1 (L4 24GB) admits standard jobs
            ok_a1, _ = v3.validate_v3_story_route(r, v3.PROFILE_A1_L4, {})
            self.assertTrue(ok_a1, f"{r} should be admitted on Profile A1")

            # Profile A2 (A100/H100 80GB) admits standard and 80GB cinema jobs
            ok_a2, _ = v3.validate_v3_story_route(
                r, v3.PROFILE_A2_A100_H100, {"require_cinema_master_80gb": True}
            )
            self.assertTrue(ok_a2, f"{r} should be admitted on Profile A2")

            # Profile A1 rejects 80GB cinema master jobs
            ok_a1_80, _ = v3.validate_v3_story_route(
                r, v3.PROFILE_A1_L4, {"require_cinema_master_80gb": True}
            )
            self.assertFalse(ok_a1_80, f"{r} requiring 80GB must be refused on Profile A1")

            # Profile B (High-RAM CPU) refuses GPU story synthesis waves
            ok_b, _ = v3.validate_v3_story_route(r, v3.PROFILE_B, {})
            self.assertFalse(ok_b, f"{r} must be refused on Profile B")

            # Profile C (Google TPU OpenXLA) refuses GPU story synthesis waves
            ok_c, _ = v3.validate_v3_story_route(r, v3.PROFILE_C, {})
            self.assertFalse(ok_c, f"{r} must be refused on Profile C")

        # Model-specific VRAM gating: hunyuan_video_flf2v (40 GiB) requires Profile A2
        ok_hy_a1, _ = v3.validate_v3_story_route(
            "linear_video_diffusion_shot_wave",
            v3.PROFILE_A1_L4,
            {"model_id": "hunyuan_video_flf2v"},
        )
        self.assertFalse(ok_hy_a1)
        ok_hy_a2, _ = v3.validate_v3_story_route(
            "linear_video_diffusion_shot_wave",
            v3.PROFILE_A2_A100_H100,
            {"model_id": "hunyuan_video_flf2v"},
        )
        self.assertTrue(ok_hy_a2)

        # Short profile labels normalize cleanly
        self.assertEqual(v3.normalize_hardware_profile("Profile A1"), v3.PROFILE_A1_L4)
        self.assertEqual(v3.normalize_hardware_profile("Profile A2"), v3.PROFILE_A2_A100_H100)
        self.assertEqual(v3.normalize_hardware_profile("Profile B"), v3.PROFILE_B)
        self.assertEqual(v3.normalize_hardware_profile("Profile C"), v3.PROFILE_C)

    def test_g_real_gpu_telemetry_is_honest(self) -> None:
        snap = v3.sample_gpu_telemetry()
        self.assertIn(snap["telemetry_source"], ("pynvml", "nvidia-smi", "unavailable"))
        if snap["telemetry_source"] == "unavailable":
            self.assertIsNone(snap["power_watts"])
            self.assertIsNone(snap["vram_total_mib"])
        else:
            self.assertTrue(snap["gpu_name"])
            self.assertIsNotNone(snap["vram_total_mib"])
            self.assertGreater(snap["vram_total_mib"], 0)

        sampler = v3.GpuTelemetrySampler(interval_s=0.05)
        sampler.start()
        summary = sampler.stop()
        self.assertIn(summary["telemetry_source"], ("pynvml", "nvidia-smi", "unavailable"))
        if summary["telemetry_source"] == "unavailable":
            self.assertIsNone(summary["energy_joules"])
        elif summary["power_sample_count"] >= 2:
            self.assertIsNotNone(summary["energy_joules"])
            self.assertGreaterEqual(summary["energy_joules"], 0.0)

    def test_h_checkpoint_filename_and_tamper_fail_closed(self) -> None:
        self.assertEqual(v3.shot_checkpoint_filename(1, 2), "shot_01_002.checkpoint.json")
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            weight_file = root / "model_index.json"
            weight_file.write_bytes(b'{"_class_name": "WanImageToVideoPipeline"}')
            weight_sha = hashlib.sha256(weight_file.read_bytes()).hexdigest()
            custom_pins = root / "pins.json"
            custom_pins.write_text(
                json.dumps(
                    {
                        "schema": "synth.colab-model-pins/v3",
                        "models": {
                            "wan2_2_i2v_14b": {
                                "repo": "Wan-AI/Wan2.2-I2V-A14B",
                                "revision": "main",
                                "weight_relpath": "model_index.json",
                                "spdx_license": "Apache-2.0",
                                "commercial_allowed": True,
                                "min_profile": v3.PROFILE_A1_L4,
                                "min_vram_gib": 22,
                                "pin_status": "verified",
                                "sha256_manifest": weight_sha,
                            }
                        },
                    }
                ),
                encoding="utf-8",
            )
            job_dir = root / "job_tamper"
            ckpt_dir = root / "ckpt_tamper"
            job_dir.mkdir(parents=True, exist_ok=True)
            ckpt_dir.mkdir(parents=True, exist_ok=True)
            tampered_art = job_dir / "shot_01_001.mp4"
            tampered_art.write_bytes(b"tampered-artifact-bytes")
            expected_clean_sha = hashlib.sha256(b"expected-clean-shot-artifact").hexdigest()
            _atomic_write_json(
                ckpt_dir / "shot_01_001.checkpoint.json",
                {
                    "schema": "synth.colab-shot-checkpoint/v3",
                    "job_id": "job_tamper",
                    "routine": "linear_video_diffusion_shot_wave",
                    "scene_index": 1,
                    "shot_index": 1,
                    "duration_flicks": v3.FLICKS_PER_SECOND,
                    "guide_hash": "blake3_guide_tamper",
                    "model_id": "wan2_2_i2v_14b",
                    "model_sha256": weight_sha,
                    "artifact_filename": "shot_01_001.mp4",
                    "artifact_sha256": expected_clean_sha,
                    "status": "completed",
                },
            )
            with self.assertRaises(ValueError) as ctx:
                v3.execute_story_wave_v3(
                    "job_tamper",
                    "linear_video_diffusion_shot_wave",
                    v3.PROFILE_A1_L4,
                    {
                        "job_id": "job_tamper",
                        "routine": "linear_video_diffusion_shot_wave",
                        "params": {
                            "pins_path": str(custom_pins),
                            "model_id": "wan2_2_i2v_14b",
                            "model_weights_path": str(weight_file),
                            "shots": [
                                {
                                    "scene_index": 1,
                                    "shot_index": 1,
                                    "duration_flicks": v3.FLICKS_PER_SECOND,
                                    "guide_hash": "blake3_guide_tamper",
                                }
                            ],
                        },
                    },
                    job_dir,
                    _atomic_write_json,
                    v3.sha256_file,
                    ckpt_dir,
                )
            self.assertIn("SHA-256 mismatch", str(ctx.exception))

            # Checkpoint job_id mismatch MUST fail closed
            _atomic_write_json(
                ckpt_dir / "shot_01_001.checkpoint.json",
                {
                    "schema": "synth.colab-shot-checkpoint/v3",
                    "job_id": "different_job_id",
                    "routine": "linear_video_diffusion_shot_wave",
                    "scene_index": 1,
                    "shot_index": 1,
                    "duration_flicks": v3.FLICKS_PER_SECOND,
                    "guide_hash": "blake3_guide_tamper",
                    "model_id": "wan2_2_i2v_14b",
                    "model_sha256": weight_sha,
                    "artifact_filename": "shot_01_001.mp4",
                    "artifact_sha256": expected_clean_sha,
                    "status": "completed",
                },
            )
            with self.assertRaises(ValueError) as job_ctx:
                v3.execute_story_wave_v3(
                    "job_tamper",
                    "linear_video_diffusion_shot_wave",
                    v3.PROFILE_A1_L4,
                    {
                        "job_id": "job_tamper",
                        "routine": "linear_video_diffusion_shot_wave",
                        "params": {
                            "pins_path": str(custom_pins),
                            "model_id": "wan2_2_i2v_14b",
                            "model_weights_path": str(weight_file),
                            "shots": [
                                {
                                    "scene_index": 1,
                                    "shot_index": 1,
                                    "duration_flicks": v3.FLICKS_PER_SECOND,
                                    "guide_hash": "blake3_guide_tamper",
                                }
                            ],
                        },
                    },
                    job_dir,
                    _atomic_write_json,
                    v3.sha256_file,
                    ckpt_dir,
                )
            self.assertIn("job_id", str(job_ctx.exception))

            # Checkpoint scene_index / shot_index mismatch MUST fail closed
            _atomic_write_json(
                ckpt_dir / "shot_01_001.checkpoint.json",
                {
                    "schema": "synth.colab-shot-checkpoint/v3",
                    "job_id": "job_tamper",
                    "routine": "linear_video_diffusion_shot_wave",
                    "scene_index": 1,
                    "shot_index": 99,
                    "duration_flicks": v3.FLICKS_PER_SECOND,
                    "guide_hash": "blake3_guide_tamper",
                    "model_id": "wan2_2_i2v_14b",
                    "model_sha256": weight_sha,
                    "artifact_filename": "shot_01_001.mp4",
                    "artifact_sha256": expected_clean_sha,
                    "status": "completed",
                },
            )
            with self.assertRaises(ValueError) as idx_ctx:
                v3.execute_story_wave_v3(
                    "job_tamper",
                    "linear_video_diffusion_shot_wave",
                    v3.PROFILE_A1_L4,
                    {
                        "job_id": "job_tamper",
                        "routine": "linear_video_diffusion_shot_wave",
                        "params": {
                            "pins_path": str(custom_pins),
                            "model_id": "wan2_2_i2v_14b",
                            "model_weights_path": str(weight_file),
                            "shots": [
                                {
                                    "scene_index": 1,
                                    "shot_index": 1,
                                    "duration_flicks": v3.FLICKS_PER_SECOND,
                                    "guide_hash": "blake3_guide_tamper",
                                }
                            ],
                        },
                    },
                    job_dir,
                    _atomic_write_json,
                    v3.sha256_file,
                    ckpt_dir,
                )
            self.assertIn("scene/shot", str(idx_ctx.exception))

            # Checkpoint artifact_blake3 mismatch MUST fail closed even when SHA-256 matches
            real_tampered_sha = v3.sha256_file(tampered_art)
            wrong_b3_file = root / "wrong_b3_source.bin"
            wrong_b3_file.write_bytes(b"different-bytes-for-blake3-mismatch")
            wrong_b3 = v3._blake3_file_for_verification(wrong_b3_file)
            _atomic_write_json(
                ckpt_dir / "shot_01_001.checkpoint.json",
                {
                    "schema": "synth.colab-shot-checkpoint/v3",
                    "job_id": "job_tamper",
                    "routine": "linear_video_diffusion_shot_wave",
                    "scene_index": 1,
                    "shot_index": 1,
                    "duration_flicks": v3.FLICKS_PER_SECOND,
                    "guide_hash": "blake3_guide_tamper",
                    "model_id": "wan2_2_i2v_14b",
                    "model_sha256": weight_sha,
                    "artifact_filename": "shot_01_001.mp4",
                    "artifact_sha256": real_tampered_sha,
                    "artifact_blake3": wrong_b3,
                    "status": "completed",
                },
            )
            with self.assertRaises(ValueError) as b3_ctx:
                v3.execute_story_wave_v3(
                    "job_tamper",
                    "linear_video_diffusion_shot_wave",
                    v3.PROFILE_A1_L4,
                    {
                        "job_id": "job_tamper",
                        "routine": "linear_video_diffusion_shot_wave",
                        "params": {
                            "pins_path": str(custom_pins),
                            "model_id": "wan2_2_i2v_14b",
                            "model_weights_path": str(weight_file),
                            "shots": [
                                {
                                    "scene_index": 1,
                                    "shot_index": 1,
                                    "duration_flicks": v3.FLICKS_PER_SECOND,
                                    "guide_hash": "blake3_guide_tamper",
                                }
                            ],
                        },
                    },
                    job_dir,
                    _atomic_write_json,
                    v3.sha256_file,
                    ckpt_dir,
                )
            self.assertIn("BLAKE3 mismatch", str(b3_ctx.exception))

    def test_i_dispatch_routing_extensions_honest_stages_and_gate_primitives(self) -> None:
        # 1. Artifact extensions match real model backends
        self.assertEqual(
            v3._artifact_ext_for_routine("narrative_storyboard_and_guide_wave", {}),
            "glb",
        )
        self.assertEqual(
            v3._artifact_ext_for_routine("cg_3d_scene_path_trace_wave", {}),
            "glb",
        )
        self.assertEqual(
            v3._artifact_ext_for_routine("cg_3d_scene_path_trace_wave", {"model_id": "trellis2_4b_ovoxel"}),
            "glb",
        )
        self.assertEqual(
            v3._artifact_ext_for_routine("cg_3d_scene_path_trace_wave", {"model_id": "partcrafter_decompose"}),
            "glb",
        )
        self.assertEqual(
            v3._artifact_ext_for_routine("narrative_storyboard_and_guide_wave", {"model_id": "unirig_auto_skeleton"}),
            "glb",
        )
        self.assertEqual(
            v3._artifact_ext_for_routine("hybrid_plate_and_cg_composite_wave", {}),
            "mp4",
        )
        self.assertEqual(
            v3._artifact_ext_for_routine("cg_3d_scene_path_trace_wave", {"execution_engine": "etalon-render"}),
            "exr",
        )
        self.assertEqual(
            v3._artifact_ext_for_routine("hybrid_plate_and_cg_composite_wave", {"execution_engine": "etalon-render"}),
            "exr",
        )

        # 2. Pure-Python Castagnoli CRC-32C & BLAKE3 standard vector checks
        self.assertEqual(v3.crc32c_bytes(b"123456789"), 0xE3069283)
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            empty_p = root / "empty.bin"
            empty_p.write_bytes(b"")
            self.assertEqual(
                v3._pure_blake3_file(empty_p),
                "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262",
            )
            abc_p = root / "abc.bin"
            abc_p.write_bytes(b"abc")
            self.assertEqual(
                v3._pure_blake3_file(abc_p),
                "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85",
            )
            multi_p = root / "multi.bin"
            multi_p.write_bytes(bytes(i % 251 for i in range(1025)))
            self.assertEqual(
                v3._pure_blake3_file(multi_p),
                "d00278ae47eb27b34faecf67b4fe263f82d5412916c1ffd97c8cb7fb814b8444",
            )

            # 3. _SymbolicArenaMonitor enforces 42 MiB cap honestly
            mon = v3._SymbolicArenaMonitor()
            mon.enter_symbolic_section()
            mon.record_symbolic_bytes(1024)
            ok_under, bytes_under = mon.finish()
            self.assertTrue(ok_under)
            self.assertGreaterEqual(bytes_under, 1024)

            mon_over = v3._SymbolicArenaMonitor()
            mon_over.record_symbolic_bytes(v3.PROLOG_SENTINEL_MAX_BYTES + 1)
            ok_over, bytes_over = mon_over.finish()
            self.assertFalse(ok_over)
            self.assertGreater(bytes_over, v3.PROLOG_SENTINEL_MAX_BYTES)

            # 4. hybrid_plate_and_cg_composite_wave routes hunyuan_video_flf2v -> dispatch_diffusers_shot,
            #    and partcrafter_decompose / unirig_auto_skeleton dispatch fail closed explicitly
            hy_weight = root / "hy_model_index.json"
            hy_weight.write_bytes(b'{"_class_name": "HunyuanVideoImageToVideoPipeline"}')
            pc_weight = root / "pc_model_index.json"
            pc_weight.write_bytes(b'{"_class_name": "PartCrafterPipeline"}')
            ur_weight = root / "ur_config.yaml"
            ur_weight.write_bytes(b"skeleton: unirig\n")
            wan_weight = root / "wan_model_index.json"
            wan_weight.write_bytes(b'{"_class_name": "WanImageToVideoPipeline"}')

            pins_p = root / "dispatch-pins.json"
            pins_p.write_text(
                json.dumps(
                    {
                        "schema": "synth.colab-model-pins/v3",
                        "models": {
                            "hunyuan_video_flf2v": {
                                "repo": "tencent/HunyuanVideo-I2V",
                                "revision": "main",
                                "diffusers_pipeline": "HunyuanVideoImageToVideoPipeline",
                                "weight_relpath": "model_index.json",
                                "spdx_license": "Tencent-Hunyuan-Community",
                                "commercial_allowed": True,
                                "min_profile": v3.PROFILE_A2_A100_H100,
                                "min_vram_gib": 40,
                                "pin_status": "verified",
                                "sha256_manifest": hashlib.sha256(hy_weight.read_bytes()).hexdigest(),
                            },
                            "partcrafter_decompose": {
                                "repo": "wgsxm/PartCrafter",
                                "revision": "main",
                                "pipeline_class": "PartCrafterPipeline",
                                "weight_relpath": "model_index.json",
                                "spdx_license": "MIT",
                                "commercial_allowed": True,
                                "min_profile": v3.PROFILE_A1_L4,
                                "min_vram_gib": 20,
                                "pin_status": "verified",
                                "sha256_manifest": hashlib.sha256(pc_weight.read_bytes()).hexdigest(),
                            },
                            "unirig_auto_skeleton": {
                                "repo": "VAST-AI-Research/UniRig",
                                "revision": "main",
                                "pipeline_class": "UniRigPipeline",
                                "weight_relpath": "config.yaml",
                                "spdx_license": "MIT",
                                "commercial_allowed": True,
                                "min_profile": v3.PROFILE_A1_L4,
                                "min_vram_gib": 16,
                                "pin_status": "verified",
                                "sha256_manifest": hashlib.sha256(ur_weight.read_bytes()).hexdigest(),
                            },
                            "wan2_2_i2v_14b": {
                                "repo": "Wan-AI/Wan2.2-I2V-A14B",
                                "revision": "main",
                                "diffusers_pipeline": "WanImageToVideoPipeline",
                                "weight_relpath": "model_index.json",
                                "spdx_license": "Apache-2.0",
                                "commercial_allowed": True,
                                "min_profile": v3.PROFILE_A1_L4,
                                "min_vram_gib": 22,
                                "pin_status": "verified",
                                "sha256_manifest": hashlib.sha256(wan_weight.read_bytes()).hexdigest(),
                            },
                        },
                    }
                ),
                encoding="utf-8",
            )

            for routine_name, hw_prof, m_id, w_path, expected_err_codes in (
                (
                    "hybrid_plate_and_cg_composite_wave",
                    v3.PROFILE_A2_A100_H100,
                    "hunyuan_video_flf2v",
                    hy_weight,
                    ("missing_diffusers_cuda_runtime", "missing_conditioning_input_image"),
                ),
                (
                    "cg_3d_scene_path_trace_wave",
                    v3.PROFILE_A1_L4,
                    "partcrafter_decompose",
                    pc_weight,
                    ("missing_partcrafter_cuda_runtime", "missing_partcrafter_conditioning_input"),
                ),
                (
                    "narrative_storyboard_and_guide_wave",
                    v3.PROFILE_A1_L4,
                    "unirig_auto_skeleton",
                    ur_weight,
                    ("missing_unirig_cuda_runtime", "missing_unirig_input_mesh"),
                ),
            ):
                jdir = root / f"job_{m_id}"
                jdir.mkdir(parents=True, exist_ok=True)
                with self.assertRaises(v3.ColabWaveDiagnosticError) as d_ctx:
                    v3.execute_story_wave_v3(
                        f"job_{m_id}",
                        routine_name,
                        hw_prof,
                        {
                            "job_id": f"job_{m_id}",
                            "routine": routine_name,
                            "params": {
                                "pins_path": str(pins_p),
                                "model_id": m_id,
                                "model_weights_path": str(w_path),
                                "shots": [
                                    {
                                        "scene_index": 1,
                                        "shot_index": 1,
                                        "duration_flicks": v3.FLICKS_PER_SECOND,
                                        "guide_hash": "blake3_guide_dispatch",
                                    }
                                ],
                            },
                        },
                        jdir,
                        _atomic_write_json,
                        v3.sha256_file,
                    )
                self.assertIn(d_ctx.exception.diagnostic.get("error_code"), expected_err_codes)
                self.assertNotEqual(
                    d_ctx.exception.diagnostic.get("error_code"),
                    "missing_etalon_render_binary",
                )

            # 5. Honest stage statuses on disk for Stages 01..07 (even when Stage 08 lacks binary on host)
            jdir_stages = root / "job_stages"
            cdir_stages = root / "ckpt_stages"
            jdir_stages.mkdir(parents=True, exist_ok=True)
            cdir_stages.mkdir(parents=True, exist_ok=True)
            exr_bytes = _encode_openexr2_scanline_rgba32f(16, 16, [(0.25, 0.25, 0.25, 1.0)] * 256)
            shot_exr = jdir_stages / "shot_01_001.exr"
            shot_exr.write_bytes(exr_bytes)
            wav_p = jdir_stages / "audio.wav"
            wav_p.write_bytes(_encode_calibrated_23_lufs_pcm16_wav(48_000, 1.0))
            wan_sha = hashlib.sha256(wan_weight.read_bytes()).hexdigest()
            _atomic_write_json(
                cdir_stages / "shot_01_001.checkpoint.json",
                {
                    "schema": "synth.colab-shot-checkpoint/v3",
                    "job_id": "job_stages_01",
                    "routine": "linear_video_diffusion_shot_wave",
                    "scene_index": 1,
                    "shot_index": 1,
                    "duration_flicks": v3.FLICKS_PER_SECOND,
                    "guide_hash": "blake3_guide_stages",
                    "model_id": "wan2_2_i2v_14b",
                    "model_sha256": wan_sha,
                    "artifact_filename": "shot_01_001.exr",
                    "artifact_sha256": v3.sha256_file(shot_exr),
                    "artifact_blake3": v3._pure_blake3_file(shot_exr),
                    "status": "completed",
                },
            )
            missing_bin = root / "missing-gate-validator"
            with mock.patch.dict(os.environ, {"ETALON_GATE_VALIDATOR_BIN": str(missing_bin), "PATH": ""}):
                with self.assertRaises(v3.GateValidationError):
                    v3.execute_story_wave_v3(
                        "job_stages_01",
                        "linear_video_diffusion_shot_wave",
                        v3.PROFILE_A1_L4,
                        {
                            "job_id": "job_stages_01",
                            "routine": "linear_video_diffusion_shot_wave",
                            "params": {
                                "pins_path": str(pins_p),
                                "model_id": "wan2_2_i2v_14b",
                                "model_weights_path": str(wan_weight),
                                "exr_paths": [str(shot_exr)],
                                "wav_path": str(wav_p),
                                "shots": [
                                    {
                                        "scene_index": 1,
                                        "shot_index": 1,
                                        "duration_flicks": v3.FLICKS_PER_SECOND,
                                        "guide_hash": "blake3_guide_stages",
                                        "artifact_ext": "exr",
                                    }
                                ],
                            },
                        },
                        jdir_stages,
                        _atomic_write_json,
                        v3.sha256_file,
                        cdir_stages,
                    )
            expected_statuses = {
                "01_ingest_and_consent_verify": "completed",
                "02_previs_6channel_guides": "completed",
                "03_geometry_rig_3dgs_lod": "skipped_not_applicable",
                "04_surface_emf_wave_optics": "skipped_not_applicable",
                "05_video_cg_shot_synthesis": "completed",
                "06_qac64_spatial_audio_foley": "completed",
                "07_oklab_continuity_and_seal": "completed",
            }
            for st_name, exp_status in expected_statuses.items():
                st_file = cdir_stages / f"{st_name}.stage.json"
                self.assertTrue(st_file.is_file(), f"missing stage file {st_file}")
                st_data = json.loads(st_file.read_text(encoding="utf-8"))
                self.assertEqual(st_data["status"], exp_status, f"unexpected status for {st_name}")
            seal_data = json.loads((cdir_stages / "story_wave_v3_seal.json").read_text(encoding="utf-8"))
            self.assertEqual(len(seal_data["sealed_artifacts"]), 1)
            self.assertEqual(seal_data["sealed_artifacts"][0]["crc32c"], f"{v3.crc32c_file(shot_exr):08x}")


if __name__ == "__main__":
    unittest.main()
