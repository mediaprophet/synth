# Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).
"""Offline unit tests for vendor/colab/synth_forge_train.py."""

from __future__ import annotations

import hashlib
import json
import os
import stat
import struct
import sys
import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))

import synth_forge_train as sft


class TestSynthForgeTrain(unittest.TestCase):
    def test_all_nine_canonical_host_profiles_and_aliases(self) -> None:
        expected_nine = {
            "gemma4_e2b", "gemma4_e4b", "gemma4_26b_a4b", "gemma4_31b",
            "qwen3_5_0_8b", "qwen3_5_4b", "qwen3_5_9b", "micro_c2", "qwen4-35b-a3b",
        }
        self.assertEqual(set(sft.CANONICAL_HOST_PROFILES), expected_nine)
        self.assertTrue(expected_nine.issubset(set(sft.HOST_PROFILES.keys())))
        for alias, target in sft.HOST_PROFILE_ALIASES.items():
            cid, prof = sft.resolve_host_profile(alias)
            self.assertEqual(cid, target)
            self.assertEqual(prof, sft.HOST_PROFILES[target])
        for pid in expected_nine:
            lods = sft.HOST_PROFILES[pid]["matryoshka_lod_bytes"]
            self.assertEqual(len(lods), 4, pid)
            self.assertTrue(lods[0] < lods[1] < lods[2] < lods[3], pid)

    def test_blake3_vectors_and_binary_48b_q42_encoding(self) -> None:
        self.assertEqual(sft.blake3_digest(b"").hex(), "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262")
        self.assertEqual(sft.blake3_digest(b"abc").hex(), "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85")
        encoded = sft.encode_q42_nquins_binary([
            {"subject": "urn:s1", "predicate": "env:verifiedRule", "object": "urn:o1", "graph": "qualia://g", "temporal_epoch": 42, "flags_and_tier": 3},
            {"subject": "urn:s2", "predicate": "p64:repairedShape", "object": "urn:o2", "graph": "qualia://g", "temporal_epoch": 43, "flags_and_tier": 3},
        ])
        self.assertEqual(len(encoded), 96)
        self.assertEqual(len(encoded) % 48, 0)
        self.assertFalse(encoded.startswith(b"{"))
        s0, p0, o0, _, ep0, ft0 = struct.unpack("<6Q", encoded[:48])
        self.assertEqual(p0, sft.q_hash_u64("env:verifiedRule"))
        self.assertEqual((ep0, ft0), (42, 3))
        self.assertTrue(s0 != 0 and o0 != 0)
        with self.assertRaises(ValueError):
            sft.encode_q42_nquins_binary([])
        with self.assertRaises(ValueError):
            sft.encode_q42_nquins_binary([{"subject_id": 0, "predicate_id": 0, "object_id": 0}])

    def test_cwe502_weights_only_and_missing_basis_fail_closed(self) -> None:
        fake_torch = mock.Mock()
        fake_torch.load.return_value = {"layer.lora_A": "tensor"}
        with tempfile.TemporaryDirectory() as tmp:
            basis = Path(tmp) / "trunk_basis.pt"
            basis.write_bytes(b"pt-stub")
            res = sft.load_trunk_basis_safe(basis, fake_torch, ortho_lambda=0.25)
            self.assertEqual(res, {"layer.lora_A": "tensor"})
            fake_torch.load.assert_called_once_with(str(basis), map_location="cpu", weights_only=True)
            with self.assertRaises(FileNotFoundError):
                sft.load_trunk_basis_safe(Path(tmp) / "missing.pt", fake_torch, ortho_lambda=0.25)
            self.assertEqual(sft.load_trunk_basis_safe(Path(tmp) / "missing.pt", fake_torch, ortho_lambda=0.0), {})

    def test_distinct_teacher_required_when_kl_alpha_positive(self) -> None:
        student = object()
        teacher = object()
        sft._validate_distinct_teacher(student, None, kl_alpha=0.0)
        sft._validate_distinct_teacher(student, teacher, kl_alpha=0.25)
        with self.assertRaises(ValueError):
            sft._validate_distinct_teacher(student, None, kl_alpha=0.25)
        with self.assertRaises(ValueError):
            sft._validate_distinct_teacher(student, student, kl_alpha=0.25)

    def test_path_c1_orthogonal_subspace_penalty(self) -> None:
        a_old = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0]]
        a_orth = [[0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]]
        a_col = [[2.0, 0.0, 0.0, 0.0], [0.0, -1.5, 0.0, 0.0]]
        self.assertAlmostEqual(sft.orthogonal_subspace_penalty(a_orth, a_old, 0.5), 0.0)
        self.assertAlmostEqual(sft.orthogonal_subspace_penalty(a_col, a_old, 0.5), 0.5 * (4.0 + 2.25))
        with self.assertRaises(ValueError):
            sft.orthogonal_subspace_penalty(a_orth, a_old, -0.1)

    def test_path_c2_vocab_pruning_150k_linear_and_fail_closed(self) -> None:
        chat_tokens = [f"chat_{i:06d}" for i in range(150_000)]
        domain_tokens = ["@prefix", "aura", "pulse", "qualia://assets/eucalyptus_pauciflora.hmc#m64", "2n=22", "GlaucousFinish", "@en-AU"]
        t0 = time.monotonic()
        res = sft.prune_chat_vocabulary(chat_tokens + domain_tokens, domain_tokens=["cue:macropus_forage"])
        elapsed = time.monotonic() - t0
        self.assertLess(elapsed, 2.0, f"150k pruning took {elapsed:.3f}s; expected O(n)")
        self.assertGreaterEqual(res["prune_ratio"], 0.60)
        self.assertLessEqual(res["prune_ratio"], 0.75)
        self.assertEqual(len(res["kept_indices"]), res["kept_count"])
        self.assertEqual(len(res["token_id_remap"]), res["kept_count"])
        kept = set(res["kept_tokens"])
        for tok in domain_tokens:
            self.assertIn(tok, kept)
        with self.assertRaises(ValueError):
            sft.prune_chat_vocabulary(domain_tokens + ["one_chat_tok"])
        dup_vocab = ["dup_a", "dup_a", "dup_b", "dup_c", "dup_d", "@prefix", "aura"]
        dup_res = sft.prune_chat_vocabulary(dup_vocab)
        self.assertEqual(dup_res["kept_count"], len(dup_res["kept_indices"]))
        self.assertEqual(dup_res["kept_count"], len(dup_res["token_id_remap"]))

    def test_matryoshka_nested_loss_monotonicity(self) -> None:
        teacher = [1.0 / float(i + 1) for i in range(64)]
        exact = sft.matryoshka_nested_distillation_loss(teacher, teacher)
        errs = exact["per_lod_errors"]
        self.assertTrue(errs[0] > errs[1] > errs[2] > errs[3])
        self.assertAlmostEqual(errs[3], 0.0)
        noisy = [v + 0.15 for v in teacher]
        self.assertLess(exact["total_loss"], sft.matryoshka_nested_distillation_loss(noisy, teacher)["total_loss"])

    def test_real_stage_b_optimizer_and_pack_cartridge_fail_closed(self) -> None:
        episodes = sft.synthesize_stage_b_episodes("qualia://domains/monaro-flora", [{"title": "Monaro Snow Gum"}])
        trainer = sft.OrthogonalMultiHostSFTTrainer("micro_c2", "qualia://domains/monaro-flora", trunk_basis_rows=[[1.0, 0.0, 0.0, 0.0]])
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            w_path = root / "trained.bin"
            metrics = trainer.train_stage_b(episodes, dry_run=False, weights_out_path=w_path, epochs=30, learning_rate=0.1)
            self.assertTrue(metrics["loss_decreased"])
            self.assertLess(metrics["final_loss"], metrics["initial_loss"])
            raw = w_path.read_bytes()
            self.assertTrue(raw.startswith(b"P64W"))
            self.assertEqual(len(raw), 20 + 8 * 12 + 12 + 12 * 8 + 8)
            self.assertGreater(len(set(raw)), 16)
            self.assertNotEqual(raw, b"\x5a" * len(raw))

            # Missing or uniform-filler weight files must fail closed.
            with self.assertRaises(FileNotFoundError):
                sft.pack_cartridge(root / "missing.bin", root / "out.p64", (16, 32, 64, len(raw)), "QualiaMicroP64", "BehaviouralMicroModel", cartridge_uri="qualia://p64/test/v5", param_tier=1, forge_energy_mwh=120)
            filler = root / "filler.bin"
            filler.write_bytes(b"\x5a" * 232)
            with self.assertRaises(ValueError):
                sft.pack_cartridge(filler, root / "out.p64", (16, 32, 64, 232), "QualiaMicroP64", "BehaviouralMicroModel", cartridge_uri="qualia://p64/test/v5", param_tier=1, forge_energy_mwh=120)

    def test_stage_b_synthesis_and_binary_q42_sha256_digests(self) -> None:
        episodes = sft.synthesize_stage_b_episodes("qualia://domains/monaro-flora", [{"title": "Monaro Snow Gum", "species": "Eucalyptus pauciflora", "karyotype": "2n=22"}])
        self.assertEqual({ep["kind"] for ep in episodes}, {"grounded_synthesis", "anti_substitution_repair", "out_of_evidence_abstention"})
        with tempfile.TemporaryDirectory() as tmp:
            tmp_dir = Path(tmp)
            receipt = sft.run_forge_pipeline(host_profile_id="qwen4-35b-a3b", domain_uri="qualia://domains/monaro-flora", episodes=episodes, work_dir=tmp_dir, dry_run=True)
            for fname, key in (("local_facts.q42", "local_facts_q42_sha256"), ("local_rules.q42", "local_rules_q42_sha256"), ("episodes.q42", "episodes_q42_sha256")):
                data = (tmp_dir / fname).read_bytes()
                self.assertTrue(len(data) > 0 and len(data) % 48 == 0)
                self.assertEqual(receipt["stage_a_bundle"][key], hashlib.sha256(data).hexdigest())
            self.assertEqual(receipt["stage_a_bundle"]["q42_format"], "nquin48_le")

    def test_integer_rollout_scorer_comment_stripping_emf_and_antisub(self) -> None:
        good_text = (
            "// THREE.Mesh inside comment is ignored\n"
            "@prefix env: <https://ns.webcivics.net/qualia/environment#> .\n"
            "@prefix flora: <https://ns.webcivics.net/biosphere/flora#> .\n"
            "@prefix bio: <https://ns.webcivics.net/biosphere/biology#> .\n"
            "aura Clearing { /* var x = 1; */ color: #2f4f4f ; dcterms:title \"Monaro\"@en-AU ; prov:wasAttributedTo <did:a> ; "
            "env:maturityLevel env:ComputedVerified ; lic:usageFramework <https://github.com/mediaprophet/license> ; "
            "flora:leafMorphology flora:PendulousFalcateLanceolate ; "
            "flora:crownOpticalMode flora:DoubleSidedAlphaCutoutTranslucency ; "
            "flora:barkMorphology flora:SmoothRibboningMottled ; "
            "flora:surfaceFinish flora:GlaucousFinish ; "
            "bio:karyotype \"2n=22\" ; }\n"
        )
        ok = sft.score_rollout_via_cli({"output_text": good_text, "shacl_valid": True, "aabb_min_y_mm": 0, "terrain_y_mm": 0, "emf_samples": [{"albedo_bps": 2200, "absorptivity_bps": 6800, "transmissivity_bps": 400}]}, dry_run=True)
        self.assertTrue(ok["passed"])
        self.assertEqual(ok["score_bps"], 10_000)
        self.assertIsInstance(ok["score_bps"], int)
        # Missing shacl_valid, missing grounding, zero-width char, spliced leaks, missing fauna cue all fail closed.
        self.assertFalse(sft.score_rollout_via_cli({"output_text": good_text, "aabb_min_y_mm": 0, "terrain_y_mm": 0, "emf_samples": [{"albedo_bps": 2200, "absorptivity_bps": 6800, "transmissivity_bps": 400}]}, dry_run=True)["passed"])
        self.assertFalse(sft.score_rollout_via_cli({"output_text": good_text, "shacl_valid": True, "emf_samples": [{"albedo_bps": 2200, "absorptivity_bps": 6800, "transmissivity_bps": 400}]}, dry_run=True)["passed"])
        self.assertTrue(sft.score_rollout_via_cli({"output_text": good_text + "\u200B", "shacl_valid": True, "aabb_min_y_mm": 0, "terrain_y_mm": 0, "emf_samples": [{"albedo_bps": 2200, "absorptivity_bps": 6800, "transmissivity_bps": 400}]}, dry_run=True)["js_leak_rejected"])
        self.assertFalse(sft.score_rollout_via_cli({"output_text": good_text, "shacl_valid": True, "aabb_min_y_mm": 0, "terrain_y_mm": 0, "required_bio_class_tokens": ["2n=16"], "emf_samples": [{"albedo_bps": 2200, "absorptivity_bps": 6800, "transmissivity_bps": 400}]}, dry_run=True)["passed"])
        _, ok_nest = sft._strip_comments_and_check_balance("aura A { /* outer /* inner */ */ <http://x#a>#cmt\n }")
        self.assertTrue(ok_nest)
        _, bad_iri = sft._strip_comments_and_check_balance("aura A { <http://unclosed }")
        self.assertFalse(bad_iri)
        # Missing EMF fails closed.
        no_emf = sft.score_rollout_via_cli({"output_text": good_text, "shacl_valid": True, "aabb_min_y_mm": 0, "terrain_y_mm": 0, "emf_samples": []}, dry_run=True)
        self.assertFalse(no_emf["passed"])
        self.assertEqual(no_emf["emf_bps"], 0)
        # Non-conserved EMF fails closed.
        bad_emf = sft.score_rollout_via_cli({"output_text": good_text, "shacl_valid": True, "aabb_min_y_mm": 0, "terrain_y_mm": 0, "emf_samples": [{"albedo_bps": 6000, "absorptivity_bps": 5000, "transmissivity_bps": 0}]}, dry_run=True)
        self.assertFalse(bad_emf["passed"])
        # JS arrow/eval/spliced leak rejected outside comments.
        for leak in ("eval" + "(1)", "x " + "=" + "> x", "function" + "(a){}", "ev/*x*/al(1)", "con/*x*/st x = 1;"):
            rep = sft.score_rollout_via_cli({"output_text": good_text + "\n" + leak, "shacl_valid": True, "aabb_min_y_mm": 0, "terrain_y_mm": 0, "emf_samples": [{"albedo_bps": 2000, "absorptivity_bps": 3000, "transmissivity_bps": 1000}]}, dry_run=True)
            self.assertEqual(rep["score_bps"], 0, leak)
            self.assertTrue(rep["js_leak_rejected"], leak)
        # Missing GlaucousFinish drops anti_sub_bps.
        no_glauc = good_text.replace("GlaucousFinish", "")
        rep_ng = sft.score_rollout_via_cli({"output_text": no_glauc, "shacl_valid": True, "aabb_min_y_mm": 0, "terrain_y_mm": 0, "emf_samples": [{"albedo_bps": 2200, "absorptivity_bps": 6800, "transmissivity_bps": 400}]}, dry_run=True)
        self.assertFalse(rep_ng["passed"])
        self.assertLess(rep_ng["anti_sub_bps"], 2_000)

    def test_pack_p64_uses_seed_file_0600_and_unlinks_in_finally(self) -> None:
        observed_seed_path = []
        observed_mode = []
        commands_seen = []

        def fake_run(cmd, **kwargs):
            commands_seen.append(cmd)
            self.assertNotIn("--seed-hex", cmd)
            for req_flag in ("--cartridge-uri", "--param-tier", "--forge-energy-mwh"):
                self.assertIn(req_flag, cmd)
            idx = cmd.index("--seed-file")
            sp = Path(cmd[idx + 1])
            self.assertTrue(sp.exists())
            observed_seed_path.append(sp)
            observed_mode.append(stat.S_IMODE(os.stat(sp).st_mode))
            self.assertEqual(sp.read_text(encoding="ascii"), "ab" * 32)
            return mock.Mock(returncode=1, stdout="", stderr="simulated error")

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            trainer = sft.OrthogonalMultiHostSFTTrainer("micro_c2", "qualia://domains/monaro-flora")
            w = root / "weights.bin"
            trainer.train_stage_b(sft.synthesize_stage_b_episodes("qualia://domains/monaro-flora", [{"title": "T"}]), weights_out_path=w)
            with self.assertRaises(ValueError):
                sft.pack_cartridge(w, root / "zero.p64", (16, 32, 64, 232), "QualiaMicroP64", "BehaviouralMicroModel", seed_hex="00" * 32, cartridge_uri="qualia://p64/monaro/v5", param_tier=1, forge_energy_mwh=120)
            with self.assertRaises(ValueError):
                sft.pack_cartridge(w, root / "no_energy.p64", (16, 32, 64, 232), "QualiaMicroP64", "BehaviouralMicroModel", seed_hex="ab" * 32, cartridge_uri="qualia://p64/monaro/v5", param_tier=1, forge_energy_mwh=0)
            with mock.patch.object(sft.subprocess, "run", side_effect=fake_run):
                with self.assertRaises(RuntimeError):
                    sft.pack_cartridge(w, root / "micro.p64", (16, 32, 64, 232), "QualiaMicroP64", "BehaviouralMicroModel", seed_hex="0x" + "ab" * 32, knowledge_q42_sha256_hex="cd" * 32, rules_q42_sha256_hex="ef" * 32, cartridge_uri="qualia://p64/monaro/v5", param_tier=1, forge_energy_mwh=120)
        self.assertEqual(observed_mode, [0o600])
        self.assertFalse(observed_seed_path[0].exists(), "--seed-file must be unlinked in finally even on error")
        self.assertTrue(any("--seed-file" in c and "--seed-hex" not in c for c in commands_seen))

    def test_all_nine_profiles_run_end_to_end_dry_run(self) -> None:
        episodes = sft.synthesize_stage_b_episodes("qualia://domains/alpine", [{"title": "Alpine Ridge"}])
        for host_id in sft.CANONICAL_HOST_PROFILES:
            receipt = sft.run_forge_pipeline(host_profile_id=host_id, domain_uri="qualia://domains/alpine", episodes=episodes, dry_run=True)
            self.assertEqual(receipt["host_profile"], host_id)
            self.assertTrue(receipt["stage_d_score"]["passed"], f"{host_id}: {receipt['stage_d_score']}")
            if receipt["compile_path"] == "path_c2_standalone_micro_p64":
                self.assertIsNotNone(receipt["stage_c_vocab_prune"])
                self.assertGreaterEqual(receipt["stage_c_vocab_prune"]["prune_ratio"], 0.60)
            else:
                self.assertIsNone(receipt["stage_c_vocab_prune"])


    def test_unicode_prefix_spliced_sub_boundary_and_lang_tag_sync(self) -> None:
        emf = [{"albedo_bps": 2200, "absorptivity_bps": 6800, "transmissivity_bps": 400}]
        base = (
            "PREFIX : <https://ns.webcivics.net/qualia/environment#>\n"
            "PREFIX env: <https://ns.webcivics.net/qualia/environment#>\n"
            "@prefix flora: <https://ns.webcivics.net/biosphere/flora#> .\n"
            "@prefix bio: <https://ns.webcivics.net/biosphere/biology#> .\n"
            "aura Clearing {\n"
            "  dcterms:title \"Monaro\"@en-AU ;\n"
            "  prov:wasAttributedTo <did:a> ;\n"
            "  :maturityLevel env:ComputedVerified ;\n"
            "  lic:usageFramework <https://github.com/mediaprophet/license> ;\n"
            "  flora:leafMorphology flora:PendulousFalcateLanceolate ;\n"
            "  flora:crownOpticalMode flora:DoubleSidedAlphaCutoutTranslucency ;\n"
            "  flora:barkMorphology flora:SmoothRibboningMottled ;\n"
            "  flora:surfaceFinish flora:GlaucousFinish ;\n"
            "  bio:karyotype \"2n=22\" ;\n"
            "}\n"
        )
        # SPARQL PREFIX + empty default prefix ':' resolves cleanly.
        pfxs = sft._resolve_prefixes(base)
        self.assertEqual(pfxs.get(""), "https://ns.webcivics.net/qualia/environment#")
        self.assertTrue(sft._has_ns_term(base, sft._ENV_NS, "env", "maturityLevel"))
        # '@prefix' missing trailing '.' must NOT fall through to SPARQL PREFIX.
        bad_pfx_text = "@prefix env: <https://ns.webcivics.net/qualia/environment#>\n"
        self.assertEqual(sft._resolve_prefixes(bad_pfx_text), {})
        ok_sparql = sft.score_rollout_via_cli({"output_text": base, "shacl_valid": True, "aabb_min_y_mm": 0, "terrain_y_mm": 0, "emf_samples": emf}, dry_run=True)
        self.assertTrue(ok_sparql["passed"], ok_sparql)

        # Expanded invisible/variation/tag/Hangul filler chars are rejected.
        for ch in ("\uFE00", "\uFE0F", "\U000E0001", "\U000E007F", "\u115F", "\u1160", "\u3164", "\uFFA0"):
            r = sft.score_rollout_via_cli({"output_text": base + ch, "shacl_valid": True, "aabb_min_y_mm": 0, "terrain_y_mm": 0, "emf_samples": emf}, dry_run=True)
            self.assertFalse(r["passed"], hex(ord(ch)))
            self.assertTrue(r["js_leak_rejected"], hex(ord(ch)))

        # Comment-spliced substitution (Pin/*x*/us, 46/*x*/,XX) outside quotes and whitespace-split inside quotes rejected.
        for bad_sub in ('flora:sp Pin/*x*/us ;', 'flora:sp 46/*x*/,XX ;', 'flora:sp "46, XX" ;', 'flora:sp "Pin us" ;'):
            r = sft.score_rollout_via_cli({"output_text": base + f"\n{bad_sub}", "shacl_valid": True, "aabb_min_y_mm": 0, "terrain_y_mm": 0, "emf_samples": emf}, dry_run=True)
            self.assertFalse(r["passed"], bad_sub)
            self.assertEqual(r["anti_sub_bps"], 0, bad_sub)

        # Boundary checks reject "2n=220", "@en-AU-fake", and single-literal stuffing.
        bad_bio = base.replace('"2n=22"', '"2n=220"')
        r_bio = sft.score_rollout_via_cli({"output_text": bad_bio, "shacl_valid": True, "aabb_min_y_mm": 0, "terrain_y_mm": 0, "emf_samples": emf}, dry_run=True)
        self.assertFalse(r_bio["passed"])
        self.assertTrue(r_bio["reason_flags"] & (1 << 9))

        bad_lang = base.replace("@en-AU", "@en-AU-fake")
        r_lang = sft.score_rollout_via_cli({"output_text": bad_lang, "shacl_valid": True, "aabb_min_y_mm": 0, "terrain_y_mm": 0, "emf_samples": emf}, dry_run=True)
        self.assertFalse(r_lang["passed"])
        self.assertTrue(r_lang["reason_flags"] & (1 << 10))

        stuffed = (
            "@prefix env: <https://ns.webcivics.net/qualia/environment#> .\n"
            "aura Stuffed { dcterms:title \"Monaro\"@en-AU ; prov:wasAttributedTo <did:a> ; "
            "env:maturityLevel env:ComputedVerified ; lic:usageFramework <https://github.com/mediaprophet/license> ; "
            "env:traits \"PendulousFalcateLanceolate DoubleSidedAlphaCutoutTranslucency SmoothRibboningMottled GlaucousFinish 2n=22\" ; }"
        )
        r_stuff = sft.score_rollout_via_cli({"output_text": stuffed, "shacl_valid": True, "aabb_min_y_mm": 0, "terrain_y_mm": 0, "emf_samples": emf}, dry_run=True)
        self.assertFalse(r_stuff["passed"])
        self.assertEqual(r_stuff["anti_sub_bps"], 333)
        self.assertTrue(r_stuff["reason_flags"] & (1 << 8))
        self.assertTrue(r_stuff["reason_flags"] & (1 << 9))

    def test_path_c2_tokenize_before_remap_and_pruned_tokenizer_wrapper(self) -> None:
        class FakeDataset:
            def __init__(self, rows):
                self._rows = list(rows)
                self.column_names = list(rows[0].keys()) if rows else []
            def map(self, fn, remove_columns=None):
                rm = set(remove_columns or ())
                out = []
                for row in self._rows:
                    upd = fn(row)
                    merged = {k: v for k, v in row.items() if k not in rm}
                    merged.update(upd)
                    out.append(merged)
                return FakeDataset(out)
            def __iter__(self):
                return iter(self._rows)
            def __len__(self):
                return len(self._rows)

        class FakeTokenizer:
            def __init__(self, emit_input_ids=True):
                self.vocab = {"<unk>": 0, "<eos>": 1, "@prefix": 2, "aura": 3}
                for i in range(4, 24):
                    self.vocab[f"chat_{i}"] = i
                self.unk_token = "<unk>"
                self.eos_token = "<eos>"
                self.unk_token_id = 0
                self.eos_token_id = 1
                self.bos_token_id = None
                self.pad_token_id = 1
                self.all_special_tokens = ["<unk>", "<eos>"]
                self.all_special_ids = [0, 1]
                self.vocab_size = len(self.vocab)
                self._emit = emit_input_ids
            def get_vocab(self):
                return dict(self.vocab)
            def __call__(self, text, truncation=True, max_length=128):
                if not self._emit:
                    return {"attention_mask": [1, 1]}
                return {"input_ids": [2, 3, 5, 6, 1], "attention_mask": [1, 1, 1, 1, 1]}
            def encode(self, text, **kwargs):
                return [2, 5, 1]
            def decode(self, ids, **kwargs):
                return ",".join(str(i) for i in ids)

        class FakeWeight:
            def __init__(self, n):
                self.shape = (n, 4)
                self.device = "cpu"
            @property
            def data(self):
                return self
            def index_select(self, dim, idx):
                return FakeWeight(len(idx.data))
            def clone(self):
                return self
            def copy_(self, other):
                self.shape = other.shape

        class FakeModel:
            def __init__(self, n):
                self._in = type("Emb", (), {"weight": FakeWeight(n)})()
                self._out = type("Emb", (), {"weight": self._in.weight})()
            def get_input_embeddings(self):
                return self._in
            def get_output_embeddings(self):
                return self._out
            def resize_token_embeddings(self, n):
                self._in = type("Emb", (), {"weight": FakeWeight(n)})()
            def tie_weights(self):
                self._out = self._in
            def save_pretrained_gguf(self, gguf_dir, tok, save_method="q4_k_m"):
                p = Path(gguf_dir)
                p.mkdir(parents=True, exist_ok=True)
                (p / "student.gguf").write_bytes(b"GGUF_TEST_PAYLOAD")

        class FakeTensor:
            def __init__(self, data, dtype=None):
                self.data = list(data)
            def __len__(self):
                return len(self.data)
            def to(self, dev):
                return self

        captured = {}
        class FakeSFTTrainer:
            def __init__(self, model=None, tokenizer=None, train_dataset=None, args=None):
                captured["tokenizer"] = tokenizer
                captured["dataset"] = train_dataset
            def train(self):
                return None

        fake_torch = mock.Mock(long="long", tensor=lambda data, dtype=None: FakeTensor(data, dtype), no_grad=lambda: mock.MagicMock(__enter__=lambda s: None, __exit__=lambda s, *a: False))
        fake_unsloth = mock.Mock()
        fake_unsloth.FastLanguageModel.from_pretrained.return_value = (FakeModel(24), FakeTokenizer(emit_input_ids=True))
        fake_unsloth.FastLanguageModel.get_peft_model.side_effect = lambda m, **kw: m
        fake_trl = mock.Mock(SFTTrainer=FakeSFTTrainer, SFTConfig=lambda **kw: kw)
        fake_datasets = mock.Mock(load_dataset=lambda *a, **kw: FakeDataset([{"text": "aura A {}"}]))

        # Missing input_ids after tokenization must fail closed.
        with self.assertRaises(ValueError):
            sft._tokenize_dataset_for_sft(FakeDataset([{"text": "aura A {}"}]), FakeTokenizer(emit_input_ids=False), 64)
        with self.assertRaises(ValueError):
            sft._remap_dataset_ids(FakeDataset([{"text": "raw un-tokenized"}]), {0: 0, 1: 1}, {0, 1}, fallback_new_id=0)
        with self.assertRaises(ValueError):
            sft._derive_vocab_tokens_from_tokenizer(object())

        with tempfile.TemporaryDirectory() as tmp:
            with mock.patch.object(sft, "_lazy_import_ml_backends", return_value=(fake_torch, fake_unsloth, fake_trl, fake_datasets)):
                res = sft._train_live_stage_c(
                    sft.HOST_PROFILES["micro_c2"],
                    [{"prompt": "p", "output_text": "aura A {}"}],
                    Path(tmp) / "stage_c",
                    ortho_lambda=0.0,
                    vocab_tokens=(),
                    domain_uri="qualia://domains/test",
                    lod_weights=(0.4, 0.3, 0.2, 0.1),
                )
            kept_n = res["vocab_report"]["kept_count"]
            self.assertEqual(captured["tokenizer"].vocab_size, kept_n)
            self.assertEqual(len(captured["tokenizer"]), kept_n)
            self.assertNotIn("text", captured["dataset"].column_names)
            row0 = list(captured["dataset"])[0]
            self.assertTrue(all(0 <= tid < kept_n for tid in row0["input_ids"]))
            self.assertTrue(all(tid == -100 or 0 <= tid < kept_n for tid in row0["labels"]))
            # Pruned tokens (5, 6) must map to fallback unk_id (0) in input_ids and -100 in labels.
            self.assertEqual(row0["input_ids"].count(0), 2)
            self.assertEqual(row0["labels"].count(-100), 2)

    def test_pruned_wrapper_tensors_and_teacher_inverse_remap(self):
        class BoolHostileTensor:
            def __init__(self, data):
                self.data = data
                self.device = "cpu"
                self.shape = (len(data), len(data[0])) if data and isinstance(data[0], list) else (len(data),)
            def __bool__(self):
                raise RuntimeError("Boolean value of Tensor with more than one value is ambiguous")
            def __len__(self):
                return len(self.data)
            def tolist(self):
                return [list(r) for r in self.data] if self.data and isinstance(self.data[0], list) else list(self.data)
            def new_tensor(self, mapped):
                return BoolHostileTensor(mapped)
            def to(self, dev):
                return self
            def reshape(self, *shape):
                if len(shape) == 1 and isinstance(shape[0], tuple):
                    shape = shape[0]
                flat = [x for row in self.data for x in row] if self.data and isinstance(self.data[0], list) else list(self.data)
                if shape == (-1,):
                    return BoolHostileTensor(flat)
                rows, cols = shape
                return BoolHostileTensor([flat[i * cols:(i + 1) * cols] for i in range(rows)])
            def index_select(self, dim, index):
                idxs = index.tolist() if hasattr(index, "tolist") else list(index)
                if dim == 0:
                    return BoolHostileTensor([self.data[i] for i in idxs])
                return BoolHostileTensor([[row[i] for i in idxs] for row in self.data])
            def min(self):
                flat = [x for row in self.data for x in row] if self.data and isinstance(self.data[0], list) else list(self.data)
                return min(flat)
            def max(self):
                flat = [x for row in self.data for x in row] if self.data and isinstance(self.data[0], list) else list(self.data)
                return max(flat)
            def detach(self):
                return self

        class FakeLogits:
            def __init__(self, rows):
                self.rows = rows
                self.shape = (len(rows), len(rows[0]))
                self.device = "cpu"
            def detach(self):
                return self
            def index_select(self, dim, index):
                assert dim == -1
                idxs = index.tolist()
                return FakeLogits([[r[i] for i in idxs] for r in self.rows])

        class BaseTok:
            unk_token_id = 0
            all_special_ids = [0, 1]
            def get_vocab(self):
                return {"<unk>": 0, "<eos>": 1, "aura": 2, "chat": 5, "flora": 8}
            def __call__(self, *args, **kwargs):
                return {"input_ids": BoolHostileTensor([[0, 5, 8], [2, 1, 5]])}

        vr = {"kept_indices": [0, 1, 2, 8], "kept_tokens": ["<unk>", "<eos>", "aura", "flora"], "token_id_remap": {0: 0, 1: 1, 2: 2, 8: 3}}
        wrapped = sft._PrunedTokenizerWrapper(BaseTok(), vr)
        enc = wrapped("aura flora", return_tensors="pt")
        self.assertEqual(enc["input_ids"].tolist(), [[0, 0, 3], [2, 1, 0]])

        # Out-of-range pruned student IDs fail closed.
        with self.assertRaises(ValueError):
            sft._build_teacher_inputs_from_pruned(
                {"input_ids": BoolHostileTensor([[0, 4]])},
                BoolHostileTensor(vr["kept_indices"]),
            )

        # Exercise MatryoshkaDistillationSFTTrainer.compute_loss end-to-end.
        class FakeWeight:
            def __init__(self, n):
                self.shape = (n, 4)
                self.dtype = "f32"
                self.device = "cpu"
            @property
            def data(self):
                return self
            def index_select(self, dim, idx):
                return FakeWeight(len(idx.tolist()))
            def clone(self):
                return self
            def copy_(self, other):
                self.shape = other.shape

        class FakeModel:
            def __init__(self, n):
                self._in = type("Emb", (), {"weight": FakeWeight(n)})()
                self._out = type("Emb", (), {"weight": self._in.weight})()
            def get_input_embeddings(self):
                return self._in
            def get_output_embeddings(self):
                return self._out
            def resize_token_embeddings(self, n):
                self._in = type("Emb", (), {"weight": FakeWeight(n)})()
            def tie_weights(self):
                self._out = self._in
            def save_pretrained_gguf(self, gguf_dir, tok, save_method="q4_k_m"):
                p = Path(gguf_dir)
                p.mkdir(parents=True, exist_ok=True)
                (p / "student.gguf").write_bytes(b"GGUF_TEST_PAYLOAD")

        teacher_calls = []
        class FakeTeacher:
            def eval(self):
                return self
            def parameters(self):
                return []
            def __call__(self, **kwargs):
                teacher_calls.append(kwargs)
                seq_len = len(kwargs["input_ids"].tolist()[0])
                return type("Out", (), {"logits": FakeLogits([[float(j) for j in range(24)] for _ in range(seq_len)])})()

        class FakeLoss:
            dtype = "f32"
            def __init__(self, val):
                self.val = val
            def __add__(self, other):
                return FakeLoss(self.val + (other.val if isinstance(other, FakeLoss) else float(other)))
            def __rmul__(self, other):
                return FakeLoss(float(other) * self.val)
            def to(self, dtype):
                return self

        class FakeDataset:
            def __init__(self, rows):
                self._rows = list(rows)
                self.column_names = list(self._rows[0].keys()) if self._rows else []
            def map(self, fn, remove_columns=None):
                out = []
                for r in self._rows:
                    nr = fn(r)
                    if remove_columns:
                        for c in remove_columns:
                            nr.pop(c, None)
                    out.append(nr)
                return FakeDataset(out)
            def __iter__(self):
                return iter(self._rows)

        class RealishSFTTrainer:
            def __init__(self, model=None, tokenizer=None, train_dataset=None, args=None):
                self.model = model
                self.tokenizer = tokenizer
                self.train_dataset = train_dataset
                self.last_loss = None
            def compute_loss(self, mdl, inputs, return_outputs=False, **kwargs):
                s_len = len(inputs["input_ids"].tolist()[0])
                v_len = mdl.get_input_embeddings().weight.shape[0]
                out = type("Out", (), {"logits": FakeLogits([[0.0] * v_len for _ in range(s_len)])})()
                loss = FakeLoss(1.0)
                return (loss, out) if return_outputs else loss
            def train(self):
                row = list(self.train_dataset)[0]
                inputs = {
                    "input_ids": BoolHostileTensor([row["input_ids"]]),
                    "attention_mask": BoolHostileTensor([row["attention_mask"]]),
                    "labels": BoolHostileTensor([row["labels"]]),
                }
                self.last_loss = self.compute_loss(self.model, inputs)

        class FullTok:
            unk_token_id = 0
            all_special_ids = [0, 1]
            def get_vocab(self):
                specials = {0: "<unk>", 1: "<eos>", 5: "chat_a", 6: "chat_b", 7: "chat_c", 8: "chat_d"}
                return {specials.get(i, f"flora_tok_{i}"): i for i in range(24)}
            def __call__(self, text, **kwargs):
                return {"input_ids": [0, 1, 2, 10, 15, 20], "attention_mask": [1] * 6}

        distill_seen = {}
        def fake_distill(s_logits, t_logits, lod_widths, lod_weights):
            distill_seen["s_shape"] = s_logits.shape
            distill_seen["t_shape"] = t_logits.shape
            distill_seen["lod_widths"] = lod_widths
            return {"total_loss": FakeLoss(2.0)}

        fake_torch = mock.Mock(
            long="long",
            tensor=lambda data, dtype=None: BoolHostileTensor(data),
            no_grad=lambda: mock.MagicMock(__enter__=lambda s: None, __exit__=lambda s, *a: False),
        )
        fake_unsloth = mock.Mock()
        fake_unsloth.FastLanguageModel.from_pretrained.return_value = (FakeModel(24), FullTok())
        fake_unsloth.FastLanguageModel.get_peft_model.side_effect = lambda m, **kw: m
        fake_trl = mock.Mock(SFTTrainer=RealishSFTTrainer, SFTConfig=lambda **kw: kw)
        fake_datasets = mock.Mock(load_dataset=lambda *a, **kw: FakeDataset([{"text": "aura A {}"}]))

        with tempfile.TemporaryDirectory() as tmp:
            with mock.patch.object(sft, "_lazy_import_ml_backends", return_value=(fake_torch, fake_unsloth, fake_trl, fake_datasets)):
                with mock.patch.object(sft, "prune_chat_vocabulary", return_value={
                    "original_count": 24,
                    "kept_indices": [0, 1, 2, 10, 15, 20, 21, 22, 23],
                    "kept_tokens": ["<unk>", "<eos>", "flora_tok_2", "flora_tok_10", "flora_tok_15", "flora_tok_20", "flora_tok_21", "flora_tok_22", "flora_tok_23"],
                    "token_id_remap": {0: 0, 1: 1, 2: 2, 10: 3, 15: 4, 20: 5, 21: 6, 22: 7, 23: 8},
                    "kept_count": 9,
                    "pruned_count": 15,
                    "prune_ratio": 15 / 24,
                }):
                    with mock.patch.object(sft, "matryoshka_nested_distillation_loss", side_effect=fake_distill):
                        sft._train_live_stage_c(
                            sft.HOST_PROFILES["micro_c2"],
                            [{"prompt": "p", "output_text": "aura A {}"}],
                            Path(tmp) / "stage_c_distill",
                            ortho_lambda=0.0,
                            vocab_tokens=(),
                            domain_uri="qualia://domains/test",
                            lod_weights=(0.4, 0.3, 0.2, 0.1),
                            teacher_model=FakeTeacher(),
                            kl_alpha=0.5,
                        )
        self.assertEqual(len(teacher_calls), 1)
        self.assertNotIn("labels", teacher_calls[0])
        self.assertEqual(teacher_calls[0]["input_ids"].tolist(), [[0, 1, 2, 10, 15, 20]])
        self.assertEqual(distill_seen["s_shape"], (6, 9))
        self.assertEqual(distill_seen["t_shape"], (6, 9))


if __name__ == "__main__":
    unittest.main()
