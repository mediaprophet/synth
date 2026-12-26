# Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).
"""Offline unit tests for synth_forge_train.py."""

from __future__ import annotations

import json
import sys
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))

import synth_forge_train as sft


class TestSynthForgeTrain(unittest.TestCase):
    def test_host_profiles_match_section_4_2(self) -> None:
        expected = {
            "qwen4-35b-a3b",
            "gemma4-26b-a4b",
            "gemma4-12b-av",
            "qwen35-0.8b-standalone",
            "qualia-micro-p64-ethology",
        }
        self.assertEqual(set(sft.HOST_PROFILES.keys()), expected)
        for pid, prof in sft.HOST_PROFILES.items():
            self.assertEqual(len(prof["matryoshka_lod_bytes"]), 4, pid)
            self.assertTrue(
                prof["matryoshka_lod_bytes"][0]
                < prof["matryoshka_lod_bytes"][1]
                < prof["matryoshka_lod_bytes"][2]
                < prof["matryoshka_lod_bytes"][3]
            )

    def test_orthogonal_subspace_penalty(self) -> None:
        trunk = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0]]
        ortho_a = [[0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]]
        collinear_a = [[2.0, 0.0, 0.0, 0.0], [0.0, -1.5, 0.0, 0.0]]

        self.assertAlmostEqual(sft.orthogonal_subspace_penalty(ortho_a, trunk, 0.5), 0.0)
        pen = sft.orthogonal_subspace_penalty(collinear_a, trunk, 0.5)
        self.assertGreater(pen, 0.0)
        self.assertAlmostEqual(pen, 0.5 * (4.0 + 2.25))

    def test_path_c2_vocab_pruner_retains_domain_tokens(self) -> None:
        chat_tokens = [f"chat_filler_{i:03d}" for i in range(180)]
        domain_tokens = [
            "@prefix",
            "aura",
            "pulse",
            "qualia://assets/eucalyptus_pauciflora.m64",
            "http://purl.obolibrary.org/obo/NCBITaxon_87675",
            "cue:macropus_forage",
            "env:DraftScaffold",
            "46,XX",
            "46,XY",
        ]
        res = sft.prune_chat_vocabulary(chat_tokens + domain_tokens, domain_tokens=["cue:custom_ethology"])
        self.assertGreaterEqual(res["prune_ratio"], 0.60)
        self.assertLessEqual(res["prune_ratio"], 0.75)
        kept = set(res["kept_tokens"])
        for tok in domain_tokens:
            self.assertIn(tok, kept)

    def test_matryoshka_nested_loss_monotonicity(self) -> None:
        teacher = [1.0 / float(i + 1) for i in range(64)]
        exact = sft.matryoshka_nested_distillation_loss(teacher, teacher)
        errs = exact["per_lod_errors"]
        # Wider LoD slices (LoD 3 -> LoD 0) capture strictly more teacher energy -> lower error
        self.assertGreater(errs[0], errs[1])
        self.assertGreater(errs[1], errs[2])
        self.assertGreater(errs[2], errs[3])
        self.assertAlmostEqual(errs[3], 0.0)

        # Increasing perturbation monotonically increases total nested loss
        noisy_small = [v + 0.02 for v in teacher]
        noisy_large = [v + 0.20 for v in teacher]
        l_exact = exact["total_loss"]
        l_small = sft.matryoshka_nested_distillation_loss(noisy_small, teacher)["total_loss"]
        l_large = sft.matryoshka_nested_distillation_loss(noisy_large, teacher)["total_loss"]
        self.assertLess(l_exact, l_small)
        self.assertLess(l_small, l_large)

    def test_mock_stage_a_to_d_pipeline_and_cli_adapter(self) -> None:
        episodes = [
            {
                "output_text": "direction aura ridge_breeze { target_cohort_id: 2 }",
                "maturity": "env:ComputedVerified",
                "lora_a_rows": [[0.0, 0.0, 1.0, 0.0]],
            }
        ]
        vocab = [f"chat_{i}" for i in range(100)] + ["@prefix", "aura", "pulse", "qualia://models/Alpine#p64"]

        for host_id in sft.HOST_PROFILES:
            receipt = sft.run_forge_pipeline(
                host_profile_id=host_id,
                domain_uri="qualia://domains/alpine-ridge",
                episodes=episodes,
                vocab_tokens=vocab,
                dry_run=True,
            )
            self.assertEqual(receipt["schema"], sft.SCHEMA_EXPORT_RECEIPT)
            self.assertTrue(receipt["stage_d_score"]["passed"])
            self.assertTrue(receipt["stage_b_metrics"]["zero_hidden_state_bus"])
            if receipt["compile_path"] == "path_c2_standalone_micro_p64":
                self.assertIsNotNone(receipt["stage_c_vocab_prune"])
                self.assertGreaterEqual(receipt["stage_c_vocab_prune"]["prune_ratio"], 0.60)
            else:
                self.assertIsNone(receipt["stage_c_vocab_prune"])

        # Subprocess adapter test via mocked subprocess.run
        fake_cli_out = json.dumps({
            "schema": sft.SCHEMA_SCORE_ROLLOUT,
            "passed": True,
            "score_bps": 9800,
            "u_p64": 220,
            "u_q42": 64,
        })
        completed = mock.Mock(returncode=0, stdout=fake_cli_out, stderr="")
        with mock.patch.object(sft.subprocess, "run", return_value=completed) as run_mock:
            scored = sft.score_rollout_via_cli({"output_text": "direction aura x {}"}, dry_run=False)
            self.assertTrue(scored["passed"])
            self.assertEqual(scored["score_bps"], 9800)
            run_mock.assert_called_once()


if __name__ == "__main__":
    unittest.main()
