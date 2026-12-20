#!/usr/bin/env python3
"""Unit tests for `scripts/upgrade_org_repos.py`.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
"""

from __future__ import annotations

import json
import os
import stat
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import upgrade_org_repos as uor  # noqa: E402


FAKE_SYNTH_SCRIPT = r"""#!/usr/bin/env python3
import hashlib
import json
import os
import sys
from pathlib import Path

args = sys.argv[1:]
assert args and args[0] == "upgrade-assets", f"unexpected subcommand: {args}"
root = None
dry_run = False
subject_domain = "living-taxon"
archive_dir = None
report_json = None
i = 1
while i < len(args):
    tok = args[i]
    if tok == "--root":
        root = Path(args[i + 1]); i += 2
    elif tok == "--dry-run":
        dry_run = True; i += 1
    elif tok == "--subject-domain":
        subject_domain = args[i + 1]; i += 2
    elif tok == "--archive-dir":
        archive_dir = Path(args[i + 1]); i += 2
    elif tok == "--report-json":
        report_json = Path(args[i + 1]); i += 2
    elif tok == "--exclude-glob":
        i += 2
    else:
        raise SystemExit(f"unknown arg {tok}")

assert root is not None and report_json is not None
mode = os.environ.get("FAKE_SYNTH_MODE", "normal")

entries = []
up_to_date = 0
needs_upgrade = 0
upgraded = 0
failed = 0

for path in sorted(root.rglob("*.q42.yaml")):
    if ".git" in path.parts:
        continue
    rel = path.relative_to(root).as_posix()
    raw = path.read_bytes()
    pre_sha = hashlib.sha256(raw).hexdigest()
    text = raw.decode("utf-8")
    if "CORRUPT" in text:
        failed += 1
        entries.append({
            "rel_path": rel,
            "kind": "manifest_q42_yaml",
            "initial_state": "needs_upgrade",
            "outcome": "failed_closed",
            "pre_sha256_hex": pre_sha,
            "post_sha256_hex": pre_sha,
            "error": "corrupt legacy header",
        })
        continue
    if "license_policy: PC-PAYDOWN-1.0" in text and mode != "non_idempotent":
        up_to_date += 1
        entries.append({
            "rel_path": rel,
            "kind": "manifest_q42_yaml",
            "initial_state": "up_to_date",
            "outcome": "already_canonical",
            "pre_sha256_hex": pre_sha,
            "post_sha256_hex": pre_sha,
            "error": None,
        })
        continue
    needs_upgrade += 1
    if dry_run:
        entries.append({
            "rel_path": rel,
            "kind": "manifest_q42_yaml",
            "initial_state": "needs_upgrade",
            "outcome": "dry_run_planned",
            "pre_sha256_hex": pre_sha,
            "post_sha256_hex": pre_sha,
            "error": None,
        })
        continue
    if archive_dir is not None:
        qar = archive_dir / f"{rel}.qar"
        qar.parent.mkdir(parents=True, exist_ok=True)
        qar.write_bytes(b"QAR\0" + raw)
    if mode == "non_idempotent":
        new_text = text + "\n# touched\n"
    else:
        new_text = (
            text.rstrip()
            + f"\nlicense_policy: PC-PAYDOWN-1.0\nmaturity_tier: M0\nsubject_domain: {subject_domain}\n"
        )
    new_bytes = new_text.encode("utf-8")
    path.write_bytes(new_bytes)
    upgraded += 1
    entries.append({
        "rel_path": rel,
        "kind": "manifest_q42_yaml",
        "initial_state": "needs_upgrade",
        "outcome": "upgraded",
        "pre_sha256_hex": pre_sha,
        "post_sha256_hex": hashlib.sha256(new_bytes).hexdigest(),
        "error": None,
    })

summary = {
    "schema": "qualia.synth.upgrade-assets.summary/v1",
    "root": str(root),
    "dry_run": dry_run,
    "total_discovered": len(entries),
    "up_to_date_count": up_to_date,
    "needs_upgrade_count": needs_upgrade,
    "upgraded_count": upgraded,
    "excluded_count": 0,
    "failed_count": failed,
    "entries": entries,
}
report_json.parent.mkdir(parents=True, exist_ok=True)
report_json.write_text(json.dumps(summary, indent=2), encoding="utf-8")
sys.exit(1 if failed > 0 else 0)
"""


def _git(cmd: list[str], cwd: Path) -> str:
    proc = subprocess.run(
        ["git", *cmd],
        cwd=str(cwd),
        text=True,
        capture_output=True,
        check=True,
    )
    return proc.stdout.strip()


class UpgradeOrgReposTests(unittest.TestCase):
    def setUp(self) -> None:
        self._tmp = tempfile.TemporaryDirectory(prefix="synth-org-upgrader-test-")
        self.root = Path(self._tmp.name)
        self.fake_synth = self.root / "fake_synth.py"
        self.fake_synth.write_text(FAKE_SYNTH_SCRIPT, encoding="utf-8")
        os.chmod(self.fake_synth, stat.S_IRWXU)

    def tearDown(self) -> None:
        os.environ.pop("FAKE_SYNTH_MODE", None)
        uor.safe_rmtree(self.root)
        self._tmp.cleanup()

    def _make_bare_and_seed(self, name: str, files: dict[str, str]) -> tuple[Path, Path]:
        bare = self.root / "remotes" / f"{name}.git"
        bare.parent.mkdir(parents=True, exist_ok=True)
        _git(["init", "--bare", "-b", "main", str(bare)], self.root)

        seed = self.root / "seed" / name
        seed.mkdir(parents=True, exist_ok=True)
        _git(["init", "-b", "main"], seed)
        _git(["config", "user.name", "Test User"], seed)
        _git(["config", "user.email", "test@example.com"], seed)
        for rel, content in files.items():
            p = seed / rel
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_text(content, encoding="utf-8")
        _git(["add", "-A"], seed)
        _git(["commit", "-m", "initial"], seed)
        _git(["remote", "add", "origin", str(bare)], seed)
        _git(["push", "origin", "main"], seed)
        return bare, seed

    def test_infer_subject_domain_and_filters(self) -> None:
        self.assertEqual(uor.infer_subject_domain("qualia-poiesis", "auto"), "manufactured-property")
        self.assertEqual(uor.infer_subject_domain("intenteco", "auto"), "living-taxon")
        self.assertEqual(uor.infer_subject_domain("qualia-poiesis", "living-taxon"), "living-taxon")

        targets = [
            uor.RepoTarget("qualia-poiesis", "skid-mod-water", "", "main"),
            uor.RepoTarget("qualia-poiesis", "skid-iso-20", "", "main"),
            uor.RepoTarget("qualia-poiesis", "worm-farm", "", "main"),
        ]
        filtered = uor.filter_targets(targets, ["skid-*"], {"skid-iso-20"}, 5)
        self.assertEqual([t.name for t in filtered], ["skid-mod-water"])

    def test_streaming_dry_run_then_live_push_and_resume(self) -> None:
        bare, _seed = self._make_bare_and_seed(
            "camper-demo",
            {"manifest.q42.yaml": "name: camper-demo\n"},
        )
        out = self.root / "out"
        target = uor.RepoTarget(
            org="qualia-poiesis",
            name="camper-demo",
            url=str(bare),
            default_branch="main",
        )

        dry_rec = uor.process_repo(
            target,
            synth_bin=self.fake_synth,
            output_dir=out,
            local_root=None,
            keep_clones=False,
            no_pull=False,
            dry_run=True,
            no_push=False,
            allow_partial_fail_closed=False,
            subject_domain_override="auto",
            exclude_globs=[],
            commit_prefix="chore(assets)",
        )
        self.assertEqual(dry_rec["status"], "dry_run_planned")
        self.assertEqual(dry_rec["needs_upgrade_count"], 1)
        self.assertEqual(dry_rec["subject_domain"], "manufactured-property")
        self.assertFalse((out / "work" / "qualia-poiesis" / "camper-demo").exists())

        # Dry-run planned must NOT be skipped when starting a live run!
        self.assertFalse(
            uor.should_skip_for_resume(dry_rec, resume=True, retry_failed=False, dry_run=False)
        )
        self.assertTrue(
            uor.should_skip_for_resume(dry_rec, resume=True, retry_failed=False, dry_run=True)
        )

        live_rec = uor.process_repo(
            target,
            synth_bin=self.fake_synth,
            output_dir=out,
            local_root=None,
            keep_clones=False,
            no_pull=False,
            dry_run=False,
            no_push=False,
            allow_partial_fail_closed=False,
            subject_domain_override="auto",
            exclude_globs=[],
            commit_prefix="chore(assets)",
        )
        self.assertEqual(live_rec["status"], "pushed")
        self.assertEqual(live_rec["upgraded_count"], 1)
        self.assertIsNotNone(live_rec["commit_sha"])
        # Ephemeral clone was cleaned up; out-of-repo .qar backup was kept.
        self.assertFalse((out / "work" / "qualia-poiesis" / "camper-demo").exists())
        qar_file = out / "archives" / "qualia-poiesis" / "camper-demo" / "manifest.q42.yaml.qar"
        self.assertTrue(qar_file.is_file())
        self.assertTrue(qar_file.read_bytes().startswith(b"QAR\0"))

        # Verify remote has upgraded manifest tagged manufactured-property and zero AI co-author lines.
        verify_clone = self.root / "verify-clone"
        _git(["clone", str(bare), str(verify_clone)], self.root)
        manifest_text = (verify_clone / "manifest.q42.yaml").read_text(encoding="utf-8")
        self.assertIn("subject_domain: manufactured-property", manifest_text)
        self.assertIn("license_policy: PC-PAYDOWN-1.0", manifest_text)
        commit_msg = _git(["log", "-1", "--pretty=%B"], verify_clone)
        self.assertNotIn("Co-Authored-By", commit_msg)

        # Resume skips already-pushed repo.
        self.assertTrue(
            uor.should_skip_for_resume(live_rec, resume=True, retry_failed=False, dry_run=False)
        )

    def test_dirty_local_repo_fails_closed_untouched(self) -> None:
        bare, seed = self._make_bare_and_seed(
            "dirty-repo",
            {"manifest.q42.yaml": "name: dirty\n"},
        )
        (seed / "uncommitted.txt").write_text("wip\n", encoding="utf-8")
        out = self.root / "out-dirty"
        target = uor.RepoTarget(
            org="intenteco",
            name="dirty-repo",
            url=str(bare),
            default_branch="main",
            local_path=seed,
        )
        rec = uor.process_repo(
            target,
            synth_bin=self.fake_synth,
            output_dir=out,
            local_root=seed.parent,
            keep_clones=True,
            no_pull=True,
            dry_run=False,
            no_push=False,
            allow_partial_fail_closed=False,
            subject_domain_override="auto",
            exclude_globs=[],
            commit_prefix="chore(assets)",
        )
        self.assertEqual(rec["status"], "failed_dirty_local_repo")
        self.assertEqual((seed / "manifest.q42.yaml").read_text(encoding="utf-8"), "name: dirty\n")

    def test_corrupt_asset_fail_closed_vs_partial_flag(self) -> None:
        bare, seed = self._make_bare_and_seed(
            "mixed-repo",
            {
                "good.q42.yaml": "name: good\n",
                "bad.q42.yaml": "CORRUPT\n",
            },
        )
        out = self.root / "out-mixed"
        target = uor.RepoTarget(
            org="intenteco",
            name="mixed-repo",
            url=str(bare),
            default_branch="main",
            local_path=seed,
        )

        # Default fails closed and reverts clean local repo.
        strict_rec = uor.process_repo(
            target,
            synth_bin=self.fake_synth,
            output_dir=out,
            local_root=seed.parent,
            keep_clones=True,
            no_pull=True,
            dry_run=False,
            no_push=False,
            allow_partial_fail_closed=False,
            subject_domain_override="auto",
            exclude_globs=[],
            commit_prefix="chore(assets)",
        )
        self.assertEqual(strict_rec["status"], "failed_upgrade_fail_closed")
        self.assertEqual((seed / "good.q42.yaml").read_text(encoding="utf-8"), "name: good\n")
        self.assertEqual((seed / "bad.q42.yaml").read_text(encoding="utf-8"), "CORRUPT\n")

        # With --allow-partial-fail-closed, valid asset upgrades & pushes while corrupt stays untouched.
        partial_rec = uor.process_repo(
            target,
            synth_bin=self.fake_synth,
            output_dir=out,
            local_root=seed.parent,
            keep_clones=True,
            no_pull=True,
            dry_run=False,
            no_push=False,
            allow_partial_fail_closed=True,
            subject_domain_override="auto",
            exclude_globs=[],
            commit_prefix="chore(assets)",
        )
        self.assertEqual(partial_rec["status"], "pushed")
        self.assertEqual(partial_rec["upgraded_count"], 1)
        self.assertEqual(partial_rec["failed_count"], 1)
        self.assertIn("subject_domain: living-taxon", (seed / "good.q42.yaml").read_text(encoding="utf-8"))
        self.assertEqual((seed / "bad.q42.yaml").read_text(encoding="utf-8"), "CORRUPT\n")

    def test_non_idempotent_post_verify_blocks_commit_and_reverts(self) -> None:
        os.environ["FAKE_SYNTH_MODE"] = "non_idempotent"
        bare, seed = self._make_bare_and_seed(
            "non-idemp",
            {"manifest.q42.yaml": "name: test\n"},
        )
        out = self.root / "out-non-idemp"
        target = uor.RepoTarget(
            org="qualia-poiesis",
            name="non-idemp",
            url=str(bare),
            default_branch="main",
            local_path=seed,
        )
        rec = uor.process_repo(
            target,
            synth_bin=self.fake_synth,
            output_dir=out,
            local_root=seed.parent,
            keep_clones=True,
            no_pull=True,
            dry_run=False,
            no_push=False,
            allow_partial_fail_closed=False,
            subject_domain_override="auto",
            exclude_globs=[],
            commit_prefix="chore(assets)",
        )
        self.assertEqual(rec["status"], "failed_post_verify_not_idempotent")
        self.assertEqual((seed / "manifest.q42.yaml").read_text(encoding="utf-8"), "name: test\n")

    def test_retry_after_local_commit_pushes_ahead_commit(self) -> None:
        bare, seed = self._make_bare_and_seed(
            "ahead-repo",
            {"manifest.q42.yaml": "name: ahead\n"},
        )
        out = self.root / "out-ahead"
        target = uor.RepoTarget(
            org="qualia-poiesis",
            name="ahead-repo",
            url=str(bare),
            default_branch="main",
            local_path=seed,
        )
        # First commit without pushing (simulating committed_no_push or interrupted push).
        commit_rec = uor.process_repo(
            target,
            synth_bin=self.fake_synth,
            output_dir=out,
            local_root=seed.parent,
            keep_clones=True,
            no_pull=True,
            dry_run=False,
            no_push=True,
            allow_partial_fail_closed=False,
            subject_domain_override="auto",
            exclude_globs=[],
            commit_prefix="chore(assets)",
        )
        self.assertEqual(commit_rec["status"], "committed_no_push")

        # Next run with push enabled detects ahead commit and pushes it.
        push_rec = uor.process_repo(
            target,
            synth_bin=self.fake_synth,
            output_dir=out,
            local_root=seed.parent,
            keep_clones=True,
            no_pull=True,
            dry_run=False,
            no_push=False,
            allow_partial_fail_closed=False,
            subject_domain_override="auto",
            exclude_globs=[],
            commit_prefix="chore(assets)",
        )
        self.assertEqual(push_rec["status"], "pushed")
        self.assertEqual(push_rec["commit_sha"], commit_rec["commit_sha"])


if __name__ == "__main__":
    unittest.main()
