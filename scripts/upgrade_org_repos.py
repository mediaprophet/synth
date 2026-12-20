#!/usr/bin/env python3
"""Resumable batch asset upgrader for GitHub organizations or local repo roots.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

Streams through repositories in one or more GitHub organizations (such as
`qualia-poiesis` or `intenteco`) or local git directories, runs
`synth upgrade-assets` with out-of-repo `.qar` cold backups, verifies
post-upgrade idempotency, commits cleanly (without AI co-author trailers),
and pushes. Writes an atomic checkpoint ledger (`state.json`) and aggregate
summaries (`summary.json`, `summary.md`) after every repository so interrupted
runs can resume safely.
"""

from __future__ import annotations

import argparse
import dataclasses
import fnmatch
import json
import os
import shutil
import stat
import subprocess
import sys
import time
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

STATE_SCHEMA = "qualia.synth.org-upgrade-state/v1"
TERMINAL_LIVE_STATUSES = frozenset(
    {
        "pushed",
        "committed_no_push",
        "already_canonical",
        "skipped_archived",
        "skipped_empty",
    }
)
TERMINAL_DRY_STATUSES = TERMINAL_LIVE_STATUSES | frozenset(
    {
        "dry_run_clean",
        "dry_run_planned",
    }
)


@dataclasses.dataclass(frozen=True)
class RepoTarget:
    org: str
    name: str
    url: str
    default_branch: str
    is_archived: bool = False
    is_empty: bool = False
    local_path: Path | None = None

    @property
    def full_name(self) -> str:
        return f"{self.org}/{self.name}"


def utc_now_iso() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def paths_overlap(a: Path, b: Path) -> bool:
    ra = a.resolve()
    rb = b.resolve()
    return ra == rb or ra in rb.parents or rb in ra.parents


def _handle_remove_readonly(func: Any, path: str, _exc: Any) -> None:
    try:
        os.chmod(path, stat.S_IWRITE | stat.S_IREAD)
        func(path)
    except OSError:
        pass


def safe_rmtree(path: Path) -> None:
    if not path.exists():
        return
    if sys.version_info >= (3, 12):
        shutil.rmtree(path, onexc=_handle_remove_readonly)
    else:
        shutil.rmtree(path, onerror=_handle_remove_readonly)


def atomic_write_text(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_name(f".{path.name}.tmp.{os.getpid()}")
    tmp.write_text(text, encoding="utf-8")
    os.replace(tmp, path)


def atomic_write_json(path: Path, payload: dict[str, Any]) -> None:
    atomic_write_text(path, json.dumps(payload, indent=2, sort_keys=False) + "\n")


def run_cmd(
    cmd: list[str],
    cwd: Path | None = None,
    check: bool = False,
) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        cmd,
        cwd=str(cwd) if cwd is not None else None,
        text=True,
        capture_output=True,
        check=check,
    )


def infer_subject_domain(org: str, override: str) -> str:
    if override != "auto":
        return override
    norm = org.strip().lower()
    if norm in {"qualia-poiesis", "poiesis"}:
        return "manufactured-property"
    if norm in {"intenteco", "eco-intent", "ecopunk"}:
        return "living-taxon"
    return "living-taxon"


def resolve_synth_binary(explicit: str | None) -> Path:
    if explicit:
        candidate = Path(explicit).expanduser().resolve()
        if not candidate.is_file():
            raise FileNotFoundError(f"--synth-bin not found: {candidate}")
        return candidate

    repo_root = Path(__file__).resolve().parent.parent
    exe = ".exe" if os.name == "nt" else ""
    candidates = [
        repo_root / "target-prod" / "release" / f"synth{exe}",
        repo_root / "target-prod" / "debug" / f"synth{exe}",
        repo_root / "target" / "release" / f"synth{exe}",
        repo_root / "target" / "debug" / f"synth{exe}",
    ]
    for path in candidates:
        if path.is_file():
            return path
    which = shutil.which("synth")
    if which:
        return Path(which).resolve()
    raise FileNotFoundError(
        "Could not locate the `synth` binary. Build it first (`cargo build --bin synth` "
        "or `cargo build --release --bin synth`) or pass `--synth-bin <PATH>`."
    )


def discover_org_repos_via_gh(org: str, limit: int = 1000) -> list[RepoTarget]:
    proc = run_cmd(
        [
            "gh",
            "repo",
            "list",
            org,
            "--limit",
            str(limit),
            "--json",
            "name,defaultBranchRef,isArchived,isEmpty,url",
        ]
    )
    if proc.returncode != 0:
        raise RuntimeError(
            f"gh repo list {org} failed (exit {proc.returncode}): {proc.stderr.strip()}"
        )
    raw = json.loads(proc.stdout or "[]")
    targets: list[RepoTarget] = []
    for item in raw:
        ref = item.get("defaultBranchRef") or {}
        branch = ref.get("name") or "main"
        targets.append(
            RepoTarget(
                org=org,
                name=item["name"],
                url=item["url"],
                default_branch=branch,
                is_archived=bool(item.get("isArchived", False)),
                is_empty=bool(item.get("isEmpty", False)),
            )
        )
    targets.sort(key=lambda r: r.name.lower())
    return targets


def _infer_org_from_remote(repo_dir: Path, fallback_org: str) -> str:
    proc = run_cmd(["git", "remote", "get-url", "origin"], cwd=repo_dir)
    if proc.returncode != 0:
        return fallback_org
    url = proc.stdout.strip().rstrip("/")
    if url.endswith(".git"):
        url = url[:-4]
    # Handle https://github.com/org/repo and git@github.com:org/repo
    cleaned = url.replace(":", "/")
    parts = [p for p in cleaned.split("/") if p]
    if len(parts) >= 2:
        return parts[-2]
    return fallback_org


def _current_branch(repo_dir: Path) -> str:
    proc = run_cmd(["git", "rev-parse", "--abbrev-ref", "HEAD"], cwd=repo_dir)
    if proc.returncode == 0:
        branch = proc.stdout.strip()
        if branch and branch != "HEAD":
            return branch
    return "main"


def discover_local_repos(local_root: Path, default_org: str | None) -> list[RepoTarget]:
    if not local_root.is_dir():
        raise FileNotFoundError(f"--local-root does not exist: {local_root}")
    fallback_org = default_org or local_root.name
    targets: list[RepoTarget] = []
    for child in sorted(local_root.iterdir(), key=lambda p: p.name.lower()):
        if not child.is_dir() or not (child / ".git").exists():
            continue
        org = default_org or _infer_org_from_remote(child, fallback_org)
        remote_proc = run_cmd(["git", "remote", "get-url", "origin"], cwd=child)
        url = remote_proc.stdout.strip() if remote_proc.returncode == 0 else ""
        targets.append(
            RepoTarget(
                org=org,
                name=child.name,
                url=url,
                default_branch=_current_branch(child),
                local_path=child,
            )
        )
    return targets


def filter_targets(
    targets: list[RepoTarget],
    include_globs: list[str],
    skip_names: set[str],
    max_repos: int | None,
) -> list[RepoTarget]:
    out: list[RepoTarget] = []
    for target in targets:
        if target.name in skip_names or target.full_name in skip_names:
            continue
        if include_globs and not any(
            fnmatch.fnmatch(target.name, pat) or fnmatch.fnmatch(target.full_name, pat)
            for pat in include_globs
        ):
            continue
        out.append(target)
        if max_repos is not None and len(out) >= max_repos:
            break
    return out


def load_state(state_path: Path) -> dict[str, Any]:
    if state_path.is_file():
        data = json.loads(state_path.read_text(encoding="utf-8"))
        if isinstance(data, dict) and isinstance(data.get("repos"), dict):
            return data
    return {
        "schema": STATE_SCHEMA,
        "created_at": utc_now_iso(),
        "updated_at": utc_now_iso(),
        "repos": {},
    }


def save_state_and_summaries(
    output_dir: Path,
    state: dict[str, Any],
) -> None:
    state["updated_at"] = utc_now_iso()
    atomic_write_json(output_dir / "state.json", state)

    repos: dict[str, dict[str, Any]] = state["repos"]
    counts: dict[str, int] = {}
    total_upgraded_assets = 0
    total_planned_assets = 0
    total_failed_assets = 0
    for rec in repos.values():
        status = str(rec.get("status", "unknown"))
        counts[status] = counts.get(status, 0) + 1
        total_upgraded_assets += int(rec.get("upgraded_count", 0) or 0)
        total_planned_assets += int(rec.get("needs_upgrade_count", 0) or 0)
        total_failed_assets += int(rec.get("failed_count", 0) or 0)

    summary = {
        "schema": "qualia.synth.org-upgrade-summary/v1",
        "updated_at": state["updated_at"],
        "total_repos": len(repos),
        "status_counts": dict(sorted(counts.items())),
        "total_upgraded_assets": total_upgraded_assets,
        "total_planned_assets": total_planned_assets,
        "total_failed_assets": total_failed_assets,
    }
    atomic_write_json(output_dir / "summary.json", summary)

    lines = [
        "# Ecosystem Asset Upgrade Batch Summary",
        "",
        f"- **Updated:** `{summary['updated_at']}`",
        f"- **Repositories tracked:** `{summary['total_repos']}`",
        f"- **Total assets upgraded:** `{total_upgraded_assets}`",
        f"- **Total assets needing upgrade (Pass 1):** `{total_planned_assets}`",
        f"- **Total failed-closed assets:** `{total_failed_assets}`",
        "",
        "## Status Counts",
        "",
        "| Status | Repositories |",
        "| :--- | ---: |",
    ]
    for status, count in sorted(counts.items()):
        lines.append(f"| `{status}` | {count} |")

    lines.extend(
        [
            "",
            "## Repository Ledger",
            "",
            "| Repository | Domain | Status | Planned | Upgraded | Up-to-Date | Failed | Commit SHA | Notes |",
            "| :--- | :--- | :--- | ---: | ---: | ---: | ---: | :--- | :--- |",
        ]
    )
    for full_name in sorted(repos.keys()):
        r = repos[full_name]
        sha = (r.get("commit_sha") or "")[:12]
        note = str(r.get("error") or r.get("note") or "").replace("\n", " ").replace("|", "/")
        if len(note) > 120:
            note = note[:117] + "..."
        lines.append(
            f"| `{full_name}` | `{r.get('subject_domain', '')}` | `{r.get('status', '')}` "
            f"| {r.get('needs_upgrade_count', 0)} | {r.get('upgraded_count', 0)} "
            f"| {r.get('up_to_date_count', 0)} | {r.get('failed_count', 0)} | `{sha}` | {note} |"
        )
    atomic_write_text(output_dir / "summary.md", "\n".join(lines) + "\n")


def should_skip_for_resume(
    existing: dict[str, Any] | None,
    *,
    resume: bool,
    retry_failed: bool,
    dry_run: bool,
) -> bool:
    if not resume or not existing:
        return False
    status = str(existing.get("status", ""))
    terminal = TERMINAL_DRY_STATUSES if dry_run else TERMINAL_LIVE_STATUSES
    if status in terminal:
        return True
    if not retry_failed and status.startswith("failed"):
        return True
    return False


def _git_is_clean(repo_dir: Path) -> bool:
    proc = run_cmd(["git", "status", "--porcelain"], cwd=repo_dir)
    return proc.returncode == 0 and proc.stdout.strip() == ""


def _git_revert_clean_clone(repo_dir: Path) -> None:
    run_cmd(["git", "checkout", "--", "."], cwd=repo_dir)
    run_cmd(["git", "clean", "-fd"], cwd=repo_dir)


def _run_synth_upgrade(
    synth_bin: Path,
    repo_dir: Path,
    *,
    subject_domain: str,
    dry_run: bool,
    archive_dir: Path | None,
    report_json: Path,
    exclude_globs: list[str],
) -> tuple[subprocess.CompletedProcess[str], dict[str, Any] | None]:
    report_json.parent.mkdir(parents=True, exist_ok=True)
    cmd = [
        str(synth_bin),
        "upgrade-assets",
        "--root",
        str(repo_dir),
        "--subject-domain",
        subject_domain,
        "--report-json",
        str(report_json),
    ]
    if dry_run:
        cmd.append("--dry-run")
    elif archive_dir is not None:
        archive_dir.mkdir(parents=True, exist_ok=True)
        cmd.extend(["--archive-dir", str(archive_dir)])
    for glob in exclude_globs:
        cmd.extend(["--exclude-glob", glob])

    proc = run_cmd(cmd)
    report: dict[str, Any] | None = None
    if report_json.is_file():
        try:
            report = json.loads(report_json.read_text(encoding="utf-8"))
        except json.JSONDecodeError:
            report = None
    return proc, report


def _push_with_retries(repo_dir: Path, branch: str, retries: int = 2) -> tuple[bool, str]:
    last_err = ""
    for attempt in range(retries + 1):
        proc = run_cmd(["git", "push", "origin", f"HEAD:{branch}"], cwd=repo_dir)
        if proc.returncode == 0:
            return True, ""
        last_err = (proc.stderr or proc.stdout).strip()
        # Do not retry deterministic auth / permission rejections.
        if "403" in last_err or "Permission" in last_err or "Authentication failed" in last_err:
            return False, last_err
        if attempt < retries:
            time.sleep(2 ** attempt)
    return False, last_err


def process_repo(
    target: RepoTarget,
    *,
    synth_bin: Path,
    output_dir: Path,
    local_root: Path | None,
    keep_clones: bool,
    no_pull: bool,
    dry_run: bool,
    no_push: bool,
    allow_partial_fail_closed: bool,
    subject_domain_override: str,
    exclude_globs: list[str],
    commit_prefix: str,
) -> dict[str, Any]:
    domain = infer_subject_domain(target.org, subject_domain_override)
    base_record: dict[str, Any] = {
        "org": target.org,
        "name": target.name,
        "full_name": target.full_name,
        "default_branch": target.default_branch,
        "subject_domain": domain,
        "updated_at": utc_now_iso(),
        "total_discovered": 0,
        "up_to_date_count": 0,
        "needs_upgrade_count": 0,
        "upgraded_count": 0,
        "excluded_count": 0,
        "failed_count": 0,
        "commit_sha": None,
        "report_path": None,
        "verify_report_path": None,
        "archive_dir": None,
        "status": "pending",
        "error": None,
        "note": None,
    }

    if target.is_archived:
        base_record["status"] = "skipped_archived"
        return base_record
    if target.is_empty:
        base_record["status"] = "skipped_empty"
        return base_record

    report_json = output_dir / "reports" / target.org / f"{target.name}.json"
    verify_json = output_dir / "reports" / target.org / f"{target.name}.verify.json"
    archive_dir = output_dir / "archives" / target.org / target.name

    ephemeral_dir: Path | None = None
    repo_dir: Path
    reused_local = False

    if target.local_path is not None:
        repo_dir = target.local_path
        reused_local = True
    elif local_root is not None and (local_root / target.name / ".git").exists():
        repo_dir = local_root / target.name
        reused_local = True
    else:
        clone_parent = (
            local_root
            if (local_root is not None and keep_clones)
            else (output_dir / "work" / target.org)
        )
        clone_parent.mkdir(parents=True, exist_ok=True)
        repo_dir = clone_parent / target.name
        if not keep_clones or local_root is None:
            ephemeral_dir = repo_dir
        if repo_dir.exists():
            safe_rmtree(repo_dir)
        clone_url = target.url if target.url.endswith(".git") else f"{target.url}.git"
        clone_proc = run_cmd(
            ["git", "clone", "--depth", "1", "--branch", target.default_branch, clone_url, str(repo_dir)]
        )
        if clone_proc.returncode != 0:
            # Fallback without explicit --branch if default branch name differs.
            safe_rmtree(repo_dir)
            clone_proc = run_cmd(["git", "clone", "--depth", "1", clone_url, str(repo_dir)])
        if clone_proc.returncode != 0:
            base_record["status"] = "failed_clone"
            base_record["error"] = (clone_proc.stderr or clone_proc.stdout).strip()
            return base_record

    try:
        if reused_local:
            if not _git_is_clean(repo_dir):
                base_record["status"] = "failed_dirty_local_repo"
                base_record["error"] = (
                    f"Refusing to modify dirty local repo at {repo_dir}; commit or stash changes first."
                )
                return base_record
            if not no_pull and target.url:
                pull_proc = run_cmd(["git", "pull", "--ff-only"], cwd=repo_dir)
                if pull_proc.returncode != 0:
                    base_record["status"] = "failed_pull"
                    base_record["error"] = (pull_proc.stderr or pull_proc.stdout).strip()
                    return base_record

        pass1_proc, report = _run_synth_upgrade(
            synth_bin,
            repo_dir,
            subject_domain=domain,
            dry_run=dry_run,
            archive_dir=None if dry_run else archive_dir,
            report_json=report_json,
            exclude_globs=exclude_globs,
        )
        base_record["report_path"] = str(report_json)
        if report is None:
            if reused_local and not dry_run:
                _git_revert_clean_clone(repo_dir)
            base_record["status"] = "failed_synth_exec"
            base_record["error"] = (pass1_proc.stderr or pass1_proc.stdout).strip() or (
                f"synth upgrade-assets exited {pass1_proc.returncode} without writing JSON report"
            )
            return base_record

        base_record["total_discovered"] = int(report.get("total_discovered", 0))
        base_record["up_to_date_count"] = int(report.get("up_to_date_count", 0))
        base_record["needs_upgrade_count"] = int(report.get("needs_upgrade_count", 0))
        base_record["upgraded_count"] = int(report.get("upgraded_count", 0))
        base_record["excluded_count"] = int(report.get("excluded_count", 0))
        base_record["failed_count"] = int(report.get("failed_count", 0))

        failed_entries = [
            f"{e.get('rel_path')}: {e.get('error')}"
            for e in report.get("entries", [])
            if e.get("error")
        ]

        if dry_run:
            if base_record["failed_count"] > 0:
                base_record["status"] = "failed_dry_run"
                base_record["error"] = "; ".join(failed_entries[:5])
            elif base_record["needs_upgrade_count"] > 0:
                base_record["status"] = "dry_run_planned"
            else:
                base_record["status"] = "dry_run_clean"
            return base_record

        if base_record["failed_count"] > 0 and not allow_partial_fail_closed:
            if reused_local:
                _git_revert_clean_clone(repo_dir)
            base_record["status"] = "failed_upgrade_fail_closed"
            base_record["error"] = "; ".join(failed_entries[:5]) or (
                f"{base_record['failed_count']} asset(s) failed closed"
            )
            return base_record

        if pass1_proc.returncode != 0 and base_record["failed_count"] == 0:
            if reused_local:
                _git_revert_clean_clone(repo_dir)
            base_record["status"] = "failed_synth_exec"
            base_record["error"] = (pass1_proc.stderr or pass1_proc.stdout).strip()
            return base_record

        # Pass 2: verify post-upgrade idempotency via dry-run scan.
        verify_proc, verify_report = _run_synth_upgrade(
            synth_bin,
            repo_dir,
            subject_domain=domain,
            dry_run=True,
            archive_dir=None,
            report_json=verify_json,
            exclude_globs=exclude_globs,
        )
        base_record["verify_report_path"] = str(verify_json)
        if verify_report is None:
            if reused_local:
                _git_revert_clean_clone(repo_dir)
            base_record["status"] = "failed_post_verify"
            base_record["error"] = (verify_proc.stderr or verify_proc.stdout).strip()
            return base_record

        remaining_needs = int(verify_report.get("needs_upgrade_count", 0))
        remaining_failed = int(verify_report.get("failed_count", 0))
        allowed_remaining = base_record["failed_count"] if allow_partial_fail_closed else 0
        if remaining_needs > allowed_remaining or remaining_failed > allowed_remaining:
            if reused_local:
                _git_revert_clean_clone(repo_dir)
            base_record["status"] = "failed_post_verify_not_idempotent"
            base_record["error"] = (
                f"Post-upgrade verify still reports needs_upgrade={remaining_needs}, "
                f"failed={remaining_failed} (allowed={allowed_remaining})"
            )
            return base_record

        # Clean up empty archive directory when nothing changed.
        if archive_dir.is_dir() and not any(archive_dir.rglob("*")):
            safe_rmtree(archive_dir)
        elif archive_dir.is_dir():
            base_record["archive_dir"] = str(archive_dir)

        if _git_is_clean(repo_dir):
            # If retrying after a prior `failed_git_push` on a local clone, push the ahead commit(s).
            if reused_local and not no_push and target.url:
                branch = _current_branch(repo_dir)
                ahead_proc = run_cmd(
                    ["git", "rev-list", "--count", f"origin/{branch}..HEAD"],
                    cwd=repo_dir,
                )
                if ahead_proc.returncode == 0 and int((ahead_proc.stdout or "0").strip() or "0") > 0:
                    sha_proc = run_cmd(["git", "rev-parse", "HEAD"], cwd=repo_dir)
                    base_record["commit_sha"] = (
                        sha_proc.stdout.strip() if sha_proc.returncode == 0 else None
                    )
                    pushed, push_err = _push_with_retries(repo_dir, branch)
                    if not pushed:
                        base_record["status"] = "failed_git_push"
                        base_record["error"] = push_err
                        return base_record
                    base_record["status"] = "pushed"
                    base_record["note"] = "Pushed previously committed local upgrade."
                    return base_record
            base_record["status"] = "already_canonical"
            if failed_entries:
                base_record["note"] = "Fail-closed untouched: " + "; ".join(failed_entries[:3])
            return base_record

        # Stage and verify no `.qar` backup files accidentally entered the repository.
        add_proc = run_cmd(["git", "add", "-A"], cwd=repo_dir)
        if add_proc.returncode != 0:
            if reused_local:
                _git_revert_clean_clone(repo_dir)
            base_record["status"] = "failed_git_add"
            base_record["error"] = (add_proc.stderr or add_proc.stdout).strip()
            return base_record

        staged_proc = run_cmd(["git", "diff", "--cached", "--name-only"], cwd=repo_dir)
        staged_files = [ln.strip() for ln in staged_proc.stdout.splitlines() if ln.strip()]
        if any(f.lower().endswith(".qar") for f in staged_files):
            run_cmd(["git", "reset", "--hard", "HEAD"], cwd=repo_dir)
            base_record["status"] = "failed_qar_leak_guard"
            base_record["error"] = "Refused commit: staged changes included a .qar archive file."
            return base_record

        commit_subject = (
            f"{commit_prefix}: upgrade {base_record['upgraded_count']} legacy asset(s) "
            f"to 10D v2 / QBDL v1 / v1.9"
        )
        commit_body_lines = [
            f"Upgraded via `synth upgrade-assets --subject-domain {domain}`.",
            f"- Discovered: {base_record['total_discovered']}",
            f"- Upgraded: {base_record['upgraded_count']}",
            f"- Already canonical: {base_record['up_to_date_count']}",
            f"- Excluded fixtures/primary texts: {base_record['excluded_count']}",
            f"- Fail-closed untouched: {base_record['failed_count']}",
            "Honest provenance preserved (M0/M1); no empirical M2/M3 attestations fabricated.",
        ]
        if failed_entries:
            commit_body_lines.append("Fail-closed untouched entries:")
            commit_body_lines.extend(f"  - {item}" for item in failed_entries[:10])

        commit_proc = run_cmd(
            ["git", "commit", "-m", commit_subject, "-m", "\n".join(commit_body_lines)],
            cwd=repo_dir,
        )
        if commit_proc.returncode != 0:
            base_record["status"] = "failed_git_commit"
            base_record["error"] = (commit_proc.stderr or commit_proc.stdout).strip()
            return base_record

        sha_proc = run_cmd(["git", "rev-parse", "HEAD"], cwd=repo_dir)
        base_record["commit_sha"] = sha_proc.stdout.strip() if sha_proc.returncode == 0 else None

        if no_push:
            base_record["status"] = "committed_no_push"
            if failed_entries:
                base_record["note"] = "Partial fail-closed: " + "; ".join(failed_entries[:3])
            return base_record

        branch = _current_branch(repo_dir)
        pushed, push_err = _push_with_retries(repo_dir, branch)
        if not pushed:
            base_record["status"] = "failed_git_push"
            base_record["error"] = push_err
            return base_record

        base_record["status"] = "pushed"
        if failed_entries:
            base_record["note"] = "Partial fail-closed: " + "; ".join(failed_entries[:3])
        return base_record
    finally:
        if ephemeral_dir is not None:
            safe_rmtree(ephemeral_dir)


def build_arg_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(
        description=(
            "Resumable batch upgrader for GitHub organizations (qualia-poiesis, intenteco, etc.) "
            "or local repository roots using `synth upgrade-assets`."
        )
    )
    p.add_argument(
        "--org",
        action="append",
        default=[],
        help="GitHub organization to enumerate via `gh repo list` (repeatable, e.g. --org qualia-poiesis --org intenteco).",
    )
    p.add_argument(
        "--local-root",
        type=Path,
        default=None,
        help="Optional local directory containing cloned repositories (e.g. C:\\github\\poiesis).",
    )
    p.add_argument(
        "--local-only",
        action="store_true",
        help="Scan only existing git repos inside --local-root without calling `gh`.",
    )
    p.add_argument(
        "--keep-clones",
        action="store_true",
        help="When --local-root is given with --org, clone missing repos into --local-root and keep them.",
    )
    p.add_argument(
        "--output-dir",
        type=Path,
        default=Path.cwd() / "org-upgrade-output",
        help="Directory outside all target repos for state.json, reports/, archives/ (.qar backups), and work/.",
    )
    p.add_argument(
        "--synth-bin",
        type=str,
        default=None,
        help="Explicit path to `synth` executable (auto-detected if omitted).",
    )
    p.add_argument(
        "--subject-domain",
        choices=("auto", "living-taxon", "manufactured-property"),
        default="auto",
        help="Ontological subject domain (`auto` maps qualia-poiesis -> manufactured-property, intenteco/ecopunk -> living-taxon).",
    )
    p.add_argument(
        "--dry-run",
        action="store_true",
        help="Audit only (`synth upgrade-assets --dry-run`); never modify files, commit, or push.",
    )
    p.add_argument(
        "--no-push",
        action="store_true",
        help="Upgrade, verify, and commit locally without pushing (implies --keep-clones if --local-root is set).",
    )
    p.add_argument(
        "--no-pull",
        action="store_true",
        help="Skip `git pull --ff-only` when reusing existing local clones.",
    )
    p.add_argument(
        "--no-resume",
        action="store_true",
        help="Ignore prior checkpoint status in state.json and re-process selected repos.",
    )
    p.add_argument(
        "--retry-failed",
        action="store_true",
        help="When resuming, retry repositories whose previous status started with `failed`.",
    )
    p.add_argument(
        "--allow-partial-fail-closed",
        action="store_true",
        help="Allow committing/pushing valid upgraded assets in a repo even when a malformed legacy file fails closed untouched.",
    )
    p.add_argument(
        "--filter",
        dest="filters",
        action="append",
        default=[],
        help="Fnmatch glob to include specific repo names (repeatable, e.g. --filter 'skid-*').",
    )
    p.add_argument(
        "--skip",
        dest="skips",
        action="append",
        default=[],
        help="Repo name or org/name to skip (repeatable).",
    )
    p.add_argument(
        "--exclude-glob",
        dest="exclude_globs",
        action="append",
        default=[],
        help="Extra --exclude-glob forwarded to `synth upgrade-assets` (repeatable).",
    )
    p.add_argument(
        "--limit",
        type=int,
        default=None,
        help="Maximum number of repositories to process in this invocation (useful for canary runs).",
    )
    p.add_argument(
        "--delay-seconds",
        type=float,
        default=0.0,
        help="Optional pause between repositories to pace GitHub API/push traffic.",
    )
    p.add_argument(
        "--commit-prefix",
        type=str,
        default="chore(assets)",
        help="Commit subject prefix (default: `chore(assets)`).",
    )
    p.add_argument(
        "--stop-on-error",
        action="store_true",
        help="Abort the batch immediately when any repository fails.",
    )
    return p


def main(argv: list[str] | None = None) -> int:
    parser = build_arg_parser()
    args = parser.parse_args(argv)

    if not args.local_only and not args.org:
        parser.error("Provide at least one --org <ORG>, or pass --local-only with --local-root <DIR>.")
    if args.local_only and args.local_root is None:
        parser.error("--local-only requires --local-root <DIR>.")
    if len(args.org) > 1 and args.local_root is not None:
        parser.error(
            "Do not combine multiple --org values with a single --local-root. "
            "Run once per organization when using --local-root, or omit --local-root for streaming mode."
        )
    if args.no_push and not args.dry_run and args.local_root is None and not args.local_only:
        parser.error(
            "--no-push without --local-root would discard local commits when ephemeral clones are deleted. "
            "Pass --local-root <DIR> --keep-clones (or --local-only --local-root <DIR>)."
        )

    output_dir = args.output_dir.expanduser().resolve()
    local_root = args.local_root.expanduser().resolve() if args.local_root is not None else None
    if local_root is not None and paths_overlap(output_dir, local_root):
        parser.error(f"--output-dir ({output_dir}) must not overlap --local-root ({local_root}).")

    synth_bin = resolve_synth_binary(args.synth_bin)
    output_dir.mkdir(parents=True, exist_ok=True)
    state_path = output_dir / "state.json"
    state = load_state(state_path)

    targets: list[RepoTarget] = []
    if args.local_only:
        assert local_root is not None
        default_org = args.org[0] if len(args.org) == 1 else None
        targets.extend(discover_local_repos(local_root, default_org))
    else:
        for org in args.org:
            targets.extend(discover_org_repos_via_gh(org))

    selected = filter_targets(targets, args.filters, set(args.skips), args.limit)
    keep_clones = args.keep_clones or args.no_push
    resume = not args.no_resume

    print(
        f"[upgrade-org-repos] synth={synth_bin} targets={len(selected)}/{len(targets)} "
        f"dry_run={args.dry_run} resume={resume} output={output_dir}"
    )

    failures = 0
    processed = 0
    for idx, target in enumerate(selected, start=1):
        existing = state["repos"].get(target.full_name)
        if should_skip_for_resume(
            existing,
            resume=resume,
            retry_failed=args.retry_failed,
            dry_run=args.dry_run,
        ):
            print(
                f"[{idx}/{len(selected)}] SKIP (resumed {existing.get('status')}): {target.full_name}"
            )
            continue

        print(f"[{idx}/{len(selected)}] RUN {target.full_name} ...", flush=True)
        record = process_repo(
            target,
            synth_bin=synth_bin,
            output_dir=output_dir,
            local_root=local_root if (len(args.org) <= 1 or args.local_only) else None,
            keep_clones=keep_clones,
            no_pull=args.no_pull,
            dry_run=args.dry_run,
            no_push=args.no_push,
            allow_partial_fail_closed=args.allow_partial_fail_closed,
            subject_domain_override=args.subject_domain,
            exclude_globs=args.exclude_globs,
            commit_prefix=args.commit_prefix,
        )
        state["repos"][target.full_name] = record
        save_state_and_summaries(output_dir, state)
        processed += 1

        status = record["status"]
        detail = f"upgraded={record['upgraded_count']} up_to_date={record['up_to_date_count']} failed={record['failed_count']}"
        if record.get("commit_sha"):
            detail += f" sha={record['commit_sha'][:12]}"
        if record.get("error"):
            detail += f" err={record['error'][:120]}"
        print(f"[{idx}/{len(selected)}] {status.upper()}: {target.full_name} ({detail})", flush=True)

        if status.startswith("failed"):
            failures += 1
            if args.stop_on_error:
                print("[upgrade-org-repos] Stopping early due to --stop-on-error.", file=sys.stderr)
                break

        if args.delay_seconds > 0 and idx < len(selected):
            time.sleep(args.delay_seconds)

    save_state_and_summaries(output_dir, state)
    print(
        f"[upgrade-org-repos] Done. processed={processed} failures={failures} "
        f"summary={output_dir / 'summary.md'}"
    )
    return 1 if failures > 0 else 0


if __name__ == "__main__":
    raise SystemExit(main())
