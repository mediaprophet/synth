#!/usr/bin/env python3
# Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
# https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
# Deterministic stack-pin synchronizer and verifier for Webizen AI Synth.
# Pure Python stdlib only. Preserves exact per-file line endings (CRLF/LF).

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path
from typing import Callable

SHA_RE = re.compile(r"^[0-9a-f]{40}$")
VER_RE = re.compile(r"^\d+\.\d+\.\d+\.\d+$")


def read_with_eol(path: Path) -> tuple[str, str]:
    raw = path.read_bytes()
    eol = "\r\n" if b"\r\n" in raw else "\n"
    text = raw.decode("utf-8").replace("\r\n", "\n")
    return text, eol


def write_with_eol(path: Path, text: str, eol: str) -> None:
    payload = text.replace("\n", eol).encode("utf-8")
    path.write_bytes(payload)


def replace_exact(
    text: str,
    pattern: str,
    repl: Callable[[re.Match[str]], str] | str,
    label: str,
    expected_count: int | None = None,
    min_count: int = 1,
    flags: int = 0,
) -> str:
    updated, count = re.subn(pattern, repl, text, flags=flags)
    if expected_count is not None and count != expected_count:
        raise ValueError(f"{label}: expected {expected_count} match(es), found {count}")
    if expected_count is None and count < min_count:
        raise ValueError(f"{label}: expected >= {min_count} match(es), found {count}")
    return updated


def load_pins(pins_path: Path) -> dict:
    data = json.loads(pins_path.read_text(encoding="utf-8"))
    if data.get("schema") != "synth.stack-pins/v1":
        raise ValueError(f"Unsupported stack-pins schema: {data.get('schema')!r}")
    ver = data.get("synth_version")
    if not isinstance(ver, str) or not VER_RE.match(ver):
        raise ValueError(f"Invalid synth_version: {ver!r}")
    mc = data.get("morphisms_count")
    if not isinstance(mc, int) or mc <= 0:
        raise ValueError(f"Invalid morphisms_count: {mc!r}")
    repos = data.get("repos")
    if not isinstance(repos, dict):
        raise ValueError("stack-pins.json missing 'repos' object")
    for repo in ("etalon", "qualiaDB", "hypermedia-production", "Aether", "anvil", "qap-compiler"):
        sha = repos.get(repo)
        if not isinstance(sha, str) or not SHA_RE.match(sha):
            raise ValueError(f"Invalid or missing 40-char SHA for repos.{repo}: {sha!r}")
    colab = data.get("colab_workspace_pins")
    if colab is not None:
        if not isinstance(colab, dict):
            raise ValueError("colab_workspace_pins must be an object when present")
        for key, sha in colab.items():
            if not isinstance(sha, str) or not SHA_RE.match(sha):
                raise ValueError(f"Invalid 40-char SHA for colab_workspace_pins.{key}: {sha!r}")
    return data


def update_cargo_toml(text: str, pins: dict) -> str:
    repos = pins["repos"]
    for repo in ("qualiaDB", "hypermedia-production", "Aether", "etalon"):
        sha = repos[repo]
        pat = rf'(git\s*=\s*"https://github\.com/mediaprophet/{re.escape(repo)}\.git",\s*rev\s*=\s*")[0-9a-f]{{40}}(")'
        text = replace_exact(
            text,
            pat,
            lambda m, s=sha: f"{m.group(1)}{s}{m.group(2)}",
            f"Cargo.toml ({repo})",
            min_count=1,
        )
    return text


def update_p64_forge_cargo_toml(text: str, pins: dict) -> str:
    sha = pins["repos"]["qualiaDB"]
    pat = r'(git\s*=\s*"https://github\.com/mediaprophet/qualiaDB\.git",\s*rev\s*=\s*")[0-9a-f]{40}(")'
    return replace_exact(
        text,
        pat,
        lambda m, s=sha: f"{m.group(1)}{s}{m.group(2)}",
        "crates/synth-p64-forge/Cargo.toml (qualiaDB)",
        min_count=5,
    )


def update_release_yml(text: str, pins: dict) -> str:
    repos = pins["repos"]
    # build checks out 5 repos (no qap-compiler); build-linux-debian checks out all 6.
    expected_counts = {
        "qualiaDB": 2,
        "anvil": 2,
        "hypermedia-production": 2,
        "Aether": 2,
        "etalon": 2,
        "qap-compiler": 1,
    }
    for repo, exp in expected_counts.items():
        sha = repos[repo]
        pat = rf"(repository:\s*mediaprophet/{re.escape(repo)}\n\s*ref:\s*)[0-9a-f]{{40}}"
        text = replace_exact(
            text,
            pat,
            lambda m, s=sha: f"{m.group(1)}{s}",
            f".github/workflows/release.yml ({repo})",
            expected_count=exp,
        )
    return text


def update_build_rs(text: str, pins: dict) -> str:
    ver = pins["synth_version"]
    text = replace_exact(
        text,
        r'(res\.set\("FileVersion",\s*")[^"]+("\))',
        lambda m: f"{m.group(1)}{ver}{m.group(2)}",
        "build.rs FileVersion",
        expected_count=1,
    )
    text = replace_exact(
        text,
        r'(res\.set\("ProductVersion",\s*")[^"]+("\))',
        lambda m: f"{m.group(1)}{ver}{m.group(2)}",
        "build.rs ProductVersion",
        expected_count=1,
    )
    return text


def update_synth_nsi(text: str, pins: dict) -> str:
    ver = pins["synth_version"]
    text = replace_exact(
        text,
        r'(!define\s+SYNTH_VERSION\s+")[^"]+(")',
        lambda m: f"{m.group(1)}{ver}{m.group(2)}",
        "packaging/windows/synth.nsi SYNTH_VERSION",
        expected_count=1,
    )
    text = replace_exact(
        text,
        r'(!define\s+SYNTH_VI_VERSION\s+")[^"]+(")',
        lambda m: f"{m.group(1)}{ver}{m.group(2)}",
        "packaging/windows/synth.nsi SYNTH_VI_VERSION",
        expected_count=1,
    )
    return text


def update_agent_index(text: str, pins: dict) -> str:
    ver = pins["synth_version"]
    return replace_exact(
        text,
        r'(pub const RELEASE_VERSION:\s*&str\s*=\s*")[^"]+(";)',
        lambda m: f"{m.group(1)}{ver}{m.group(2)}",
        "src/agent_index/mod.rs RELEASE_VERSION",
        expected_count=1,
    )


def update_pipeline_bridges(text: str, pins: dict) -> str:
    ver = pins["synth_version"]
    return replace_exact(
        text,
        r"(//! Unified CLI and MCP bridges for Synth v)\d+\.\d+\.\d+\.\d+( pipelines:)",
        lambda m: f"{m.group(1)}{ver}{m.group(2)}",
        "src/pipeline_bridges/mod.rs version doc",
        expected_count=1,
    )


def update_agents_md(text: str, pins: dict) -> str:
    ver = pins["synth_version"]
    text = replace_exact(
        text,
        r"(\*\*Webizen AI Synth )\d+\.\d+\.\d+\.\d+( is the development tool\*\*)",
        lambda m: f"{m.group(1)}{ver}{m.group(2)}",
        "AGENTS.md intro version",
        expected_count=1,
    )
    text = replace_exact(
        text,
        r"(Role is development tool, version `)\d+\.\d+\.\d+\.\d+(`)",
        lambda m: f"{m.group(1)}{ver}{m.group(2)}",
        "AGENTS.md first-session version",
        expected_count=1,
    )
    return text


def update_gemini_md(text: str, pins: dict) -> str:
    ver = pins["synth_version"]
    return replace_exact(
        text,
        r"(\*\*Webizen AI Synth )\d+\.\d+\.\d+\.\d+( is the development tool\*\*)",
        lambda m: f"{m.group(1)}{ver}{m.group(2)}",
        "GEMINI.md intro version",
        expected_count=1,
    )


def update_manifest_pins(text: str, pins: dict) -> str:
    data = json.loads(text)
    wp = data.get("workspace_pins")
    if not isinstance(wp, dict):
        raise ValueError("vendor/colab/manifest-pins.json missing 'workspace_pins'")
    if "synth" not in wp or "hypermedia-production" not in wp:
        raise ValueError("manifest-pins.json workspace_pins missing synth or hypermedia-production")

    # Preserve binaries[] SHA/QECP blobs strictly untouched.
    wp["synth"]["release_version"] = pins["synth_version"]
    wp["hypermedia-production"]["morphisms_count"] = pins["morphisms_count"]

    colab_commits = pins.get("colab_workspace_pins")
    if isinstance(colab_commits, dict):
        for key, sha in colab_commits.items():
            if key in wp and isinstance(wp[key], dict):
                wp[key]["commit"] = sha

    return json.dumps(data, indent=2, ensure_ascii=False) + "\n"


MANAGED_FILES: list[tuple[str, Callable[[str, dict], str]]] = [
    ("Cargo.toml", update_cargo_toml),
    ("crates/synth-p64-forge/Cargo.toml", update_p64_forge_cargo_toml),
    (".github/workflows/release.yml", update_release_yml),
    ("build.rs", update_build_rs),
    ("packaging/windows/synth.nsi", update_synth_nsi),
    ("src/agent_index/mod.rs", update_agent_index),
    ("src/pipeline_bridges/mod.rs", update_pipeline_bridges),
    ("AGENTS.md", update_agents_md),
    ("GEMINI.md", update_gemini_md),
    ("vendor/colab/manifest-pins.json", update_manifest_pins),
]


def diff_summary(rel: str, old: str, new: str) -> list[str]:
    old_lines = old.split("\n")
    new_lines = new.split("\n")
    out: list[str] = []
    limit = max(len(old_lines), len(new_lines))
    for i in range(limit):
        ol = old_lines[i] if i < len(old_lines) else "<EOF>"
        nl = new_lines[i] if i < len(new_lines) else "<EOF>"
        if ol != nl:
            out.append(f"  {rel}:{i + 1}\n    current : {ol}\n    expected: {nl}")
    return out


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Check or apply Webizen AI Synth stack pins from stack-pins.json."
    )
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--check", action="store_true", help="Exit 0 iff all managed files match stack-pins.json")
    mode.add_argument("--apply", action="store_true", help="Update managed files deterministically")
    parser.add_argument(
        "--root",
        type=Path,
        default=Path(__file__).resolve().parent.parent,
        help="Synth repository root (default: parent of scripts/)",
    )
    parser.add_argument(
        "--pins",
        type=Path,
        default=None,
        help="Path to stack-pins.json (default: <root>/stack-pins.json)",
    )
    args = parser.parse_args()

    root: Path = args.root.resolve()
    pins_path: Path = args.pins.resolve() if args.pins else (root / "stack-pins.json")
    try:
        pins = load_pins(pins_path)
    except Exception as exc:
        print(f"ERROR loading {pins_path}: {exc}", file=sys.stderr)
        return 1

    mismatches: list[str] = []
    updated_files: list[str] = []
    errors: list[str] = []

    for rel, updater in MANAGED_FILES:
        fpath = root / rel
        if not fpath.is_file():
            errors.append(f"Missing managed file: {fpath}")
            continue
        try:
            old_text, eol = read_with_eol(fpath)
            new_text = updater(old_text, pins)
        except Exception as exc:
            errors.append(f"{rel}: {exc}")
            continue

        if new_text != old_text:
            if args.check:
                mismatches.append(rel)
                print(f"MISMATCH: {rel}")
                for line in diff_summary(rel, old_text, new_text)[:12]:
                    print(line)
            else:
                write_with_eol(fpath, new_text, eol)
                updated_files.append(rel)
                print(f"UPDATED: {rel} (eol={'CRLF' if eol == chr(13) + chr(10) else 'LF'})")

    if errors:
        for err in errors:
            print(f"ERROR: {err}", file=sys.stderr)
        return 1

    if args.check:
        if mismatches:
            print(f"FAIL: {len(mismatches)} managed file(s) out of sync with {pins_path.name}")
            return 1
        print(f"OK: {len(MANAGED_FILES)}/{len(MANAGED_FILES)} managed files match {pins_path.name} (synth {pins['synth_version']}, {pins['morphisms_count']} morphisms)")
        return 0

    print(f"OK: applied {pins_path.name}; updated {len(updated_files)}/{len(MANAGED_FILES)} managed file(s)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
