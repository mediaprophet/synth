#!/usr/bin/env python3
# Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
# https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
# Fast read-only pre-adversarial gate checker across Qualia/Webizen repos.
# Pure Python stdlib only.

from __future__ import annotations

import argparse
import re
import subprocess
import sys
import time
from pathlib import Path

DEFAULT_REPOS = [
    "etalon",
    "qualiaDB",
    "hypermedia-production",
    "synth",
    "webizen-website",
    "transport-cassettes",
]

PATH_ASSIGN_RE = re.compile(r'\bpath\s*=\s*"([^"]+)"|\bpath\s*=\s*\'([^\']+)\'')


def run_git(repo: Path, args: list[str]) -> tuple[int, str, str]:
    proc = subprocess.run(
        ["git", "-C", str(repo), *args],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=10,
    )
    return proc.returncode, proc.stdout, proc.stderr


def is_external_or_absolute_path(cargo_rel: str, target_val: str, repo_root: Path) -> bool:
    if re.match(r"^[A-Za-z]:[\\/]", target_val):
        return True
    if target_val.startswith(("/", "\\", "~")):
        return True
    cargo_dir = (repo_root / cargo_rel).parent.resolve()
    resolved = (cargo_dir / target_val).resolve()
    try:
        resolved.relative_to(repo_root.resolve())
        return False
    except ValueError:
        return True


def check_no_prohibited_vocab(repos: list[Path]) -> tuple[bool, list[str]]:
    forbidden = "sover" + "eign"
    issues: list[str] = []
    for repo in repos:
        if not (repo / ".git").exists():
            issues.append(f"{repo.name}: git repo not found")
            continue
        rc, out, err = run_git(repo, ["diff", "-U0", "HEAD"])
        if rc != 0:
            issues.append(f"{repo.name}: git diff failed: {err.strip()}")
            continue
        cur_file = "<unknown>"
        for line in out.splitlines():
            if line.startswith("+++ "):
                cur_file = line[4:].removeprefix("b/")
            elif line.startswith("+") and not line.startswith("+++"):
                if forbidden in line.lower():
                    issues.append(f"{repo.name}/{cur_file}: {line[1:].strip()[:120]}")
    return len(issues) == 0, issues


def check_no_local_cargo_path_overrides(repos: list[Path]) -> tuple[bool, list[str]]:
    issues: list[str] = []
    for repo in repos:
        if not (repo / ".git").exists():
            issues.append(f"{repo.name}: git repo not found")
            continue
        rc, out, err = run_git(
            repo, ["diff", "-U0", "HEAD", "--", "Cargo.toml", ":(glob)**/Cargo.toml", ".cargo/config.toml", ":(glob)**/.cargo/config.toml"]
        )
        if rc != 0:
            issues.append(f"{repo.name}: git diff Cargo.toml failed: {err.strip()}")
            continue
        cur_file = "Cargo.toml"
        for line in out.splitlines():
            if line.startswith("+++ "):
                cur_file = line[4:].removeprefix("b/")
            elif line.startswith("+") and not line.startswith("+++"):
                body = line[1:]
                if body.lstrip().startswith("#"):
                    continue
                for m in PATH_ASSIGN_RE.finditer(body):
                    val = m.group(1) if m.group(1) is not None else m.group(2)
                    if is_external_or_absolute_path(cur_file, val, repo):
                        issues.append(f"{repo.name}/{cur_file}: local path override -> {val!r}")
    return len(issues) == 0, issues


def check_no_new_mjs_or_playwright(repos: list[Path]) -> tuple[bool, list[str]]:
    issues: list[str] = []
    for repo in repos:
        if not (repo / ".git").exists():
            issues.append(f"{repo.name}: git repo not found")
            continue
        rc, out, err = run_git(repo, ["status", "--short", "-uall"])
        if rc != 0:
            issues.append(f"{repo.name}: git status failed: {err.strip()}")
            continue
        for line in out.splitlines():
            if len(line) < 4:
                continue
            code = line[:2]
            path_part = line[3:].strip()
            if " -> " in path_part:
                path_part = path_part.split(" -> ", 1)[1].strip()
            path_part = path_part.strip('"')
            is_new = code == "??" or "A" in code or "R" in code
            if is_new:
                low = path_part.lower()
                if low.endswith(".mjs") or low.endswith(".cjs") or "playwright" in low:
                    issues.append(f"{repo.name}: {line}")
    return len(issues) == 0, issues


def check_no_png_digest_upload(github_root: Path) -> tuple[bool, list[str]]:
    src_dir = github_root / "webizen-website" / "native" / "world-host" / "src"
    if not src_dir.is_dir():
        return False, [f"Missing directory: {src_dir}"]
    issues: list[str] = []
    for rs_file in sorted(src_dir.rglob("*.rs")):
        text = rs_file.read_text(encoding="utf-8", errors="replace")
        for idx, line in enumerate(text.splitlines(), 1):
            if "conv.png_digest" in line:
                rel = rs_file.relative_to(github_root)
                issues.append(f"{rel}:{idx}: {line.strip()[:120]}")
    return len(issues) == 0, issues


def check_n3_q42_mtime_parity(github_root: Path) -> tuple[bool, list[str]]:
    places_dir = github_root / "webizen-website" / "data" / "ewm" / "places"
    if not places_dir.is_dir():
        return False, [f"Missing directory: {places_dir}"]
    issues: list[str] = []
    n3_files = sorted(places_dir.rglob("*.n3"))
    for n3_path in n3_files:
        q42_path = n3_path.with_suffix(".q42")
        rel = n3_path.relative_to(places_dir)
        if not q42_path.is_file():
            issues.append(f"{rel}: missing sibling .q42")
        else:
            n3_mtime = n3_path.stat().st_mtime
            q42_mtime = q42_path.stat().st_mtime
            if n3_mtime > q42_mtime:
                delta = n3_mtime - q42_mtime
                issues.append(f"{rel}: .n3 newer than .q42 by {delta:.1f}s")
    return len(issues) == 0, issues


def check_sync_pins(synth_root: Path) -> tuple[bool, list[str]]:
    script = synth_root / "scripts" / "sync_pins.py"
    if not script.is_file():
        return False, [f"Missing script: {script}"]
    proc = subprocess.run(
        [sys.executable, str(script), "--check"],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=10,
    )
    if proc.returncode == 0:
        return True, []
    details = (proc.stdout + "\n" + proc.stderr).strip().splitlines()
    return False, details or [f"sync_pins.py exited with {proc.returncode}"]


def main() -> int:
    t0 = time.monotonic()
    parser = argparse.ArgumentParser(
        description="Read-only pre-adversarial gate checker across Qualia/Webizen repos."
    )
    parser.add_argument(
        "--github-root",
        type=Path,
        default=Path(r"C:\github"),
        help=r"Parent directory containing repos (default: C:\github)",
    )
    parser.add_argument(
        "--repos",
        nargs="+",
        default=DEFAULT_REPOS,
        help="Repository directory names under --github-root",
    )
    args = parser.parse_args()

    github_root: Path = args.github_root.resolve()
    repos = [github_root / name for name in args.repos]
    synth_root = Path(__file__).resolve().parent.parent

    checks: list[tuple[str, bool, list[str]]] = [
        ("1. Prohibited vocabulary in added diffs", *check_no_prohibited_vocab(repos)),
        ("2. No local Cargo.toml path= overrides", *check_no_local_cargo_path_overrides(repos)),
        ("3. No new .mjs / Playwright files", *check_no_new_mjs_or_playwright(repos)),
        ("4. No conv.png_digest uploads", *check_no_png_digest_upload(github_root)),
        ("5. .n3 vs .q42 mtime parity (places)", *check_n3_q42_mtime_parity(github_root)),
        ("6. scripts/sync_pins.py --check", *check_sync_pins(synth_root)),
    ]

    all_pass = True
    print(f"{'Check':44s} {'Status':6s} {'Issues'}")
    print("-" * 68)
    for label, passed, issues in checks:
        status = "PASS" if passed else "FAIL"
        if not passed:
            all_pass = False
        print(f"{label:44s} {status:6s} {len(issues)}")
        for issue in issues:
            print(f"    - {issue}")

    elapsed = time.monotonic() - t0
    print("-" * 68)
    print(f"Summary: {'PASS' if all_pass else 'FAIL'} ({sum(1 for _, p, _ in checks if p)}/{len(checks)} passed) in {elapsed:.2f}s")
    return 0 if all_pass else 1


if __name__ == "__main__":
    raise SystemExit(main())
