#!/usr/bin/env python3
"""Unit tests for Synth Colab Wave v3.0 multi-scene storytelling burst worker."""

from __future__ import annotations

import os
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import colab_wave_v3 as v3
import colab_worker as worker


class TestColabWaveV3(unittest.TestCase):
    def test_v3_story_waves_execute_and_resume_preempted_shots_atomically(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            os.environ["QUALIA_INGEST_SCRATCH"] = str(root / "scratch")
            w = worker.SynthColabWorker(
                work_root=root / "work",
                drive_root=root / "drive",
                api_token="token_0x55",
                idle_timeout_minutes=15,
            )
            job_req = {
                "job_id": "story_wave_run_01",
                "routine": "story_video_i2v_flf2v_wave",
                "hardware_profile": v3.PROFILE_A1_L4,
                "license": "CC-BY-NC-ND-4.0",
                "attribution": "Copyright (c) 2026 Timothy Charles Holborn",
                "params": {
                    "model_id": "wan2_2_i2v_14b",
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
                    "shots": [
                        {
                            "scene_index": 1,
                            "shot_index": 1,
                            "duration_flicks": 705_600_000 * 2,
                            "guide_hash": "blake3_guide_01_001",
                        },
                        {
                            "scene_index": 1,
                            "shot_index": 2,
                            "duration_flicks": 705_600_000 * 3,
                            "guide_hash": "blake3_guide_01_002",
                        },
                    ],
                },
            }
            job_dir1 = root / "work" / "jobs" / "story_wave_run_01"
            job_dir1.mkdir(parents=True, exist_ok=True)
            rec1 = w.execute_job(job_req, job_dir1)
            self.assertEqual(rec1["status"], "completed", rec1.get("error"))
            self.assertEqual(len(rec1["stage_checkpoints"]), 8)
            self.assertEqual(rec1["mechanical_gate"]["synthesized_shots"], 2)
            self.assertEqual(rec1["mechanical_gate"]["resumed_shots"], 0)

            # Simulate Colab preemption & restart into a fresh local NVMe job dir with Drive checkpoints intact
            job_req["params"]["shots"].append(
                {
                    "scene_index": 1,
                    "shot_index": 3,
                    "duration_flicks": 705_600_000 * 2,
                    "guide_hash": "blake3_guide_01_003",
                }
            )
            job_dir2 = root / "work_restarted" / "jobs" / "story_wave_run_01"
            job_dir2.mkdir(parents=True, exist_ok=True)
            rec2 = w.execute_job(job_req, job_dir2)
            self.assertEqual(rec2["status"], "completed", rec2.get("error"))
            self.assertEqual(rec2["mechanical_gate"]["resumed_shots"], 2)
            self.assertEqual(rec2["mechanical_gate"]["synthesized_shots"], 1)

    def test_fail_closed_rejects_sanctuary_taint_missing_mldsa87_and_tpu_routing(self) -> None:
        ok_tpu, _ = worker.validate_routine_against_hardware_profile(
            "story_3d_cg_pathtrace_3dgs_wave",
            worker.PROFILE_C,
            {},
        )
        self.assertFalse(ok_tpu)

        ok_taint, _ = worker.validate_routine_against_hardware_profile(
            "story_video_i2v_flf2v_wave",
            v3.PROFILE_A1_L4,
            {"sanctuary_tainted_local_only": True},
        )
        self.assertFalse(ok_taint)

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            os.environ["QUALIA_INGEST_SCRATCH"] = str(root / "scratch")
            w = worker.SynthColabWorker(
                work_root=root / "work",
                drive_root=None,
                api_token="token_0x55",
                idle_timeout_minutes=15,
            )
            bad_consent_job = {
                "job_id": "bad_consent_01",
                "routine": "story_audio_tts_qac_foley_wave",
                "hardware_profile": v3.PROFILE_A1_L4,
                "license": "CC-BY-NC-ND-4.0",
                "attribution": "Copyright (c) 2026 Timothy Charles Holborn",
                "params": {
                    "model_id": "qac64_spatial_foley_v3",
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
                    ],
                },
            }
            jdir = root / "work" / "jobs" / "bad_consent_01"
            jdir.mkdir(parents=True, exist_ok=True)
            rec = w.execute_job(bad_consent_job, jdir)
            self.assertEqual(rec["status"], "failed")
            self.assertIn("ML-DSA-87", rec["error"])


if __name__ == "__main__":
    unittest.main()
