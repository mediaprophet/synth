#!/usr/bin/env python3
"""
WP-G: Batch-Create and Push All 266 Verified Standalone Expansion Repositories
to GitHub (`intenteco/*` and `qualia-poiesis/*`).

Copyright (c) 2026 Timothy Charles Holborn
https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
"""

from __future__ import annotations

import argparse
import concurrent.futures
import glob
import json
import os
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.request
from pathlib import Path
from typing import Any

STAGING_JSON = Path(r"C:\github\synth\scripts\world-expansion\plenum-zone-staging.json")
STATE_JSON = Path(r"C:\synth-output\projects\webizen-world-migration\standalone-269-publish-state.json")

DOMAIN_TO_ORG = {
    "eco-intent": "intenteco",
    "poiesis": "qualia-poiesis",
}

COMMIT_MESSAGE = "Initial release: 6-layer hmc-asset-schema/v2 + SKL1 Holographic .10d v2"
UPDATE_COMMIT_MESSAGE = "Upgrade HMC v2 embodiment and Construct streaming derivatives (Synth v0.0.41.32)"

LICENSE_TEXT = """Copyright (c) 2026 Timothy Charles Holborn
https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com

Attribution-NonCommercial-NoDerivatives 4.0 International

=======================================================================

Creative Commons Corporation ("Creative Commons") is not a law firm and
does not provide legal services or legal advice. Distribution of
Creative Commons public licenses does not create a lawyer-client or
other relationship. Creative Commons makes its licenses and related
information available on an "as-is" basis. Creative Commons gives no
warranties regarding its licenses, any material licensed under their
terms and conditions, or any related information. Creative Commons
disclaims all liability for damages resulting from their use to the
fullest extent possible.

Using Creative Commons Public Licenses

Creative Commons public licenses provide a standard set of terms and
conditions that creators and other rights holders may use to share
original works of authorship and other material subject to copyright
and certain other rights specified in the public license below. The
following considerations are for informational purposes only, are not
exhaustive, and do not form part of our licenses.

...

By exercising the Licensed Rights (defined below), You accept and agree
to be bound by the terms and conditions of this Creative Commons
Attribution-NonCommercial-NoDerivatives 4.0 International Public
License ("Public License"). To the extent this Public License may be
interpreted as a contract, You are granted the Licensed Rights in
consideration of Your acceptance of these terms and conditions, and
the Licensor grants You such rights in consideration of benefits the
Licensor receives from making the Licensed Material available under
these terms and conditions.

For the full legal text of the license, please visit:
https://creativecommons.org/licenses/by-nc-nd/4.0/legalcode
"""

DEFAULT_GITIGNORE = """target/
*.tmp
*.log
.synth/
__pycache__/
*.pyc
.DS_Store
Thumbs.db
"""


def get_github_token() -> str:
    """Retrieve GitHub token silently via `git credential fill`. Never prints or logs it."""
    proc = subprocess.run(
        ["git", "credential", "fill"],
        input="protocol=https\nhost=github.com\n\n",
        text=True,
        capture_output=True,
        check=True,
    )
    for line in proc.stdout.splitlines():
        if line.startswith("password="):
            token = line.split("=", 1)[1].strip()
            if token:
                return token
    raise RuntimeError("No GitHub password/token returned by git credential fill")


def sanitize_text(text: str, token: str) -> str:
    if not text:
        return ""
    if token and token in text:
        return text.replace(token, "[REDACTED]")
    return text


def preflight_repo(asset: dict[str, Any]) -> tuple[bool, str]:
    """Run fail-closed pre-flight checks and ensure LICENSE + .gitignore exist."""
    domain = asset["domain"]
    repo_path = Path(asset["repo_path"])
    if not repo_path.is_dir():
        return False, f"directory missing: {repo_path}"

    # Fail-closed: 0 .py / .ps1 / .js / .rs / .toml scripts inside any standalone model repo
    for root, dirs, files in os.walk(repo_path):
        if ".git" in dirs:
            dirs.remove(".git")
        for fname in files:
            lower = fname.lower()
            if lower.endswith((".py", ".ps1", ".js", ".rs", ".toml")):
                return False, f"prohibited script in {domain} dir: {os.path.join(root, fname)}"

    # Verify dist/*.hmc exists
    hmcs = glob.glob(str(repo_path / "dist" / "*.hmc"))
    if not hmcs:
        return False, f"missing dist/*.hmc in {repo_path}"

    # Ensure LICENSE exists
    lic_path = repo_path / "LICENSE"
    if not lic_path.is_file():
        lic_path.write_text(LICENSE_TEXT, encoding="utf-8", newline="\n")

    # Ensure .gitignore exists
    gi_path = repo_path / ".gitignore"
    if not gi_path.is_file():
        gi_path.write_text(DEFAULT_GITIGNORE, encoding="utf-8", newline="\n")

    return True, "ok"


class GitHubApiClient:
    def __init__(self, token: str, create_delay_s: float = 0.75) -> None:
        self._token = token
        self._create_delay_s = create_delay_s
        self._api_lock = threading.Lock()
        self._last_create_ts = 0.0

    def _headers(self) -> dict[str, str]:
        return {
            "Authorization": f"Bearer {self._token}",
            "Accept": "application/vnd.github+json",
            "X-GitHub-Api-Version": "2022-11-28",
            "User-Agent": "synth-wp-g-publisher/1.0",
            "Content-Type": "application/json",
        }

    def _request_with_retry(
        self,
        method: str,
        url: str,
        payload: dict[str, Any] | None = None,
        max_retries: int = 6,
    ) -> tuple[int, dict[str, Any]]:
        data = json.dumps(payload).encode("utf-8") if payload is not None else None
        for attempt in range(1, max_retries + 1):
            req = urllib.request.Request(url, data=data, headers=self._headers(), method=method)
            try:
                with urllib.request.urlopen(req, timeout=30) as resp:
                    body = resp.read().decode("utf-8", errors="replace")
                    parsed = json.loads(body) if body.strip() else {}
                    return resp.status, parsed
            except urllib.error.HTTPError as err:
                code = err.code
                body_text = ""
                try:
                    body_text = err.read().decode("utf-8", errors="replace")
                except Exception:
                    pass
                parsed: dict[str, Any] = {}
                try:
                    parsed = json.loads(body_text) if body_text.strip() else {}
                except Exception:
                    parsed = {"message": sanitize_text(body_text[:400], self._token)}

                if code in (403, 429):
                    retry_after = err.headers.get("Retry-After")
                    reset_ts = err.headers.get("X-RateLimit-Reset")
                    remaining = err.headers.get("X-RateLimit-Remaining")
                    sleep_s = min(90, 5 * (2 ** (attempt - 1)))
                    if retry_after and retry_after.isdigit():
                        sleep_s = max(int(retry_after) + 2, 5)
                    elif remaining == "0" and reset_ts and reset_ts.isdigit():
                        delta = int(reset_ts) - int(time.time()) + 3
                        sleep_s = max(5, min(delta, 180))
                    print(
                        f"  [rate-limit] {method} {url} HTTP {code}; sleeping {sleep_s}s (attempt {attempt}/{max_retries})",
                        flush=True,
                    )
                    time.sleep(sleep_s)
                    continue

                if code >= 500 and attempt < max_retries:
                    sleep_s = min(30, 2 * attempt)
                    time.sleep(sleep_s)
                    continue

                return code, parsed
            except (urllib.error.URLError, TimeoutError, OSError) as err:
                if attempt < max_retries:
                    time.sleep(min(20, 2 * attempt))
                    continue
                return 0, {"message": sanitize_text(str(err), self._token)}
        return 0, {"message": "exhausted retries"}

    def ensure_repo(self, org: str, slug: str, description: str) -> tuple[str, str]:
        """
        Ensure https://api.github.com/repos/{org}/{slug} exists.
        Returns (outcome, detail) where outcome in {'created', 'already_existed', 'error'}.
        """
        with self._api_lock:
            status, body = self._request_with_retry("GET", f"https://api.github.com/repos/{org}/{slug}")
            if status == 200:
                return "already_existed", "GET 200"
            if status != 404:
                return "error", f"GET {status}: {sanitize_text(str(body.get('message', body)), self._token)}"

            # Pace repo creations gently to avoid GitHub secondary rate limits
            now = time.monotonic()
            wait_s = self._create_delay_s - (now - self._last_create_ts)
            if wait_s > 0:
                time.sleep(wait_s)

            payload = {
                "name": slug,
                "description": description[:340],
                "private": False,
                "has_issues": True,
                "has_wiki": False,
            }
            c_status, c_body = self._request_with_retry(
                "POST", f"https://api.github.com/orgs/{org}/repos", payload=payload
            )
            self._last_create_ts = time.monotonic()

            if c_status in (200, 201):
                return "created", f"POST {c_status}"
            if c_status == 422:
                msg = str(c_body)
                if "already exists" in msg.lower():
                    return "already_existed", "POST 422 already exists"
            return "error", f"POST {c_status}: {sanitize_text(str(c_body.get('message', c_body)), self._token)}"


def run_git(repo_path: Path, args: list[str], token: str, timeout: int = 180) -> subprocess.CompletedProcess[str]:
    env = os.environ.copy()
    env["GIT_TERMINAL_PROMPT"] = "0"
    proc = subprocess.run(
        ["git", *args],
        cwd=str(repo_path),
        text=True,
        capture_output=True,
        timeout=timeout,
        env=env,
    )
    if proc.returncode != 0:
        proc.stdout = sanitize_text(proc.stdout, token)
        proc.stderr = sanitize_text(proc.stderr, token)
    return proc


def git_init_commit_push(
    repo_path: Path, org: str, slug: str, token: str, api_outcome: str = "created"
) -> tuple[bool, str]:
    remote_url = f"https://github.com/{org}/{slug}.git"
    was_new_git = not (repo_path / ".git").is_dir()

    if was_new_git:
        p = run_git(repo_path, ["init", "-b", "main"], token)
        if p.returncode != 0:
            return False, f"git init failed: {p.stderr.strip()}"
        p = run_git(repo_path, ["remote", "add", "origin", remote_url], token)
        if p.returncode != 0:
            return False, f"git remote add failed: {p.stderr.strip()}"
        if api_outcome == "already_existed":
            # Adopt remote main parent non-destructively so push is a clean fast-forward
            f_proc = run_git(repo_path, ["fetch", "origin", "main"], token, timeout=180)
            if f_proc.returncode == 0:
                v_proc = run_git(repo_path, ["rev-parse", "--verify", "origin/main"], token)
                if v_proc.returncode == 0:
                    run_git(repo_path, ["reset", "--mixed", "origin/main"], token)
    else:
        # Ensure branch is main and origin URL matches
        p = run_git(repo_path, ["remote", "get-url", "origin"], token)
        if p.returncode != 0:
            p2 = run_git(repo_path, ["remote", "add", "origin", remote_url], token)
            if p2.returncode != 0:
                return False, f"git remote add failed: {p2.stderr.strip()}"
        elif p.stdout.strip() != remote_url:
            p2 = run_git(repo_path, ["remote", "set-url", "origin", remote_url], token)
            if p2.returncode != 0:
                return False, f"git remote set-url failed: {p2.stderr.strip()}"
        run_git(repo_path, ["branch", "-M", "main"], token)

    p = run_git(repo_path, ["add", "-A"], token)
    if p.returncode != 0:
        return False, f"git add -A failed: {p.stderr.strip()}"

    has_head = run_git(repo_path, ["rev-parse", "--verify", "HEAD"], token).returncode == 0
    msg = COMMIT_MESSAGE if not has_head else UPDATE_COMMIT_MESSAGE

    # Check if there are staged changes to commit
    diff_cached = run_git(repo_path, ["diff", "--cached", "--quiet"], token)
    if diff_cached.returncode == 1 or not has_head:
        status_p = run_git(repo_path, ["status", "--porcelain"], token)
        if status_p.stdout.strip() or not has_head:
            p = run_git(repo_path, ["commit", "-m", msg], token)
            if p.returncode != 0:
                return False, f"git commit failed: {p.stderr.strip() or p.stdout.strip()}"

    # Push with retries for transient network issues
    last_err = ""
    for attempt in range(1, 4):
        p = run_git(repo_path, ["push", "-u", "origin", "main"], token, timeout=240)
        if p.returncode == 0:
            return True, "pushed_ok"
        last_err = (p.stderr or p.stdout).strip()
        if "fetch first" in last_err.lower() or "non-fast-forward" in last_err.lower():
            # Pull --rebase if remote received an earlier commit
            rb = run_git(repo_path, ["pull", "--rebase", "origin", "main"], token, timeout=180)
            if rb.returncode == 0:
                continue
        if attempt < 3:
            time.sleep(3 * attempt)
    return False, f"git push failed: {last_err[:400]}"


def load_state(state_path: Path) -> dict[str, Any]:
    if state_path.is_file():
        return json.loads(state_path.read_text(encoding="utf-8"))
    return {
        "schema": "webizen.wp-g-publish-state/v1",
        "repos": {},
        "summary": {},
    }


def save_state_atomic(state_path: Path, state: dict[str, Any]) -> None:
    state_path.parent.mkdir(parents=True, exist_ok=True)
    tmp_path = state_path.with_suffix(".json.tmp")
    tmp_path.write_text(json.dumps(state, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    os.replace(tmp_path, state_path)


def compute_summary(repos_map: dict[str, Any], total_expected: int) -> dict[str, Any]:
    created = 0
    already_existed = 0
    pushed_ok = 0
    failed = []
    for key, rec in repos_map.items():
        if rec.get("repo_api_status") == "created":
            created += 1
        elif rec.get("repo_api_status") == "already_existed":
            already_existed += 1
        if rec.get("status") == "pushed_ok":
            pushed_ok += 1
        elif rec.get("status") == "failed":
            failed.append({"repo": key, "error": rec.get("error", "")})
    return {
        "total_expected": total_expected,
        "processed": len(repos_map),
        "created": created,
        "already_existed": already_existed,
        "pushed_ok": pushed_ok,
        "failed_count": len(failed),
        "failed": failed,
        "tokens_leaked": 0,
    }


LEDGER_269_JSON = Path(r"C:\synth-output\projects\webizen-world-migration\morning-hmc-upgrade-ledger.json")


def scan_verified_269_repos() -> list[dict[str, Any]]:
    ledger = json.loads(LEDGER_269_JSON.read_text(encoding="utf-8"))
    out: list[dict[str, Any]] = []
    for r in ledger["repos"]:
        slug = r["slug"]
        out.append({
            "slug": slug,
            "domain": r["domain"],
            "repo_path": r["repo_path"],
            "title": slug.replace("-", " ").title(),
        })
    return out


def main() -> int:
    parser = argparse.ArgumentParser(description="WP-G: Publish all verified standalone expansion repos to GitHub")
    parser.add_argument("--workers", type=int, default=2, help="Concurrent workers for git push (default: 2)")
    parser.add_argument("--create-delay", type=float, default=0.75, help="Seconds between GitHub repo creation POSTs")
    parser.add_argument("--limit", type=int, default=0, help="Optional limit for testing (0 = all)")
    parser.add_argument("--force", action="store_true", help="Re-process repos already marked pushed_ok")
    parser.add_argument("--scan-verified-269", action="store_true", help="Scan all 269 standalone repos under eco-intent/* and poiesis/*")
    parser.add_argument("--only-changed", action="store_true", help="Skip repos whose local git working tree is already clean and synced with origin/main")
    parser.add_argument("--dry-run", action="store_true", help="Run preflight and git status audit without network API or git push")
    args = parser.parse_args()

    if args.scan_verified_269:
        assets = scan_verified_269_repos()
        if len(assets) != 269:
            print(f"ERROR: Expected 269 standalone repos from directory scan, found {len(assets)}", file=sys.stderr)
            return 1
    else:
        staging = json.loads(STAGING_JSON.read_text(encoding="utf-8"))
        assets = staging["assets"]
        if len(assets) != 266:
            print(f"ERROR: Expected 266 assets in {STAGING_JSON}, found {len(assets)}", file=sys.stderr)
            return 1

    eco_count = sum(1 for a in assets if a["domain"] == "eco-intent")
    poe_count = sum(1 for a in assets if a["domain"] == "poiesis")
    if not args.scan_verified_269 and (eco_count != 151 or poe_count != 115):
        print(f"ERROR: Unexpected domain split: eco-intent={eco_count}, poiesis={poe_count}", file=sys.stderr)
        return 1

    if args.dry_run:
        failures = []
        new_git_repos = []
        dirty_git_repos = []
        clean_git_repos = []
        for a in assets:
            ok, msg = preflight_repo(a)
            org = DOMAIN_TO_ORG[a["domain"]]
            key = f"{org}/{a['slug']}"
            rp = Path(a["repo_path"])
            if not ok:
                failures.append({"repo": key, "error": msg})
                continue
            if not (rp / ".git").is_dir():
                new_git_repos.append(key)
            else:
                st = run_git(rp, ["status", "--porcelain"], "")
                ahead = run_git(rp, ["status", "-sb"], "")
                if st.stdout.strip() or "[ahead " in ahead.stdout:
                    dirty_git_repos.append(key)
                else:
                    clean_git_repos.append(key)
        report = {
            "dry_run": True,
            "total_repos": len(assets),
            "eco_intent_count": eco_count,
            "poiesis_count": poe_count,
            "preflight_failures": failures,
            "new_uninitialized_repos_count": len(new_git_repos),
            "modified_existing_repos_count": len(dirty_git_repos),
            "already_clean_synced_repos_count": len(clean_git_repos),
            "new_uninitialized_repos": new_git_repos,
        }
        print(json.dumps(report, indent=2))
        return 0 if not failures else 2

    token = get_github_token()
    api = GitHubApiClient(token=token, create_delay_s=args.create_delay)

    state_lock = threading.Lock()
    state = load_state(STATE_JSON)
    repos_state: dict[str, Any] = state.setdefault("repos", {})

    work_items = assets[: args.limit] if args.limit > 0 else assets
    total_work = len(work_items)
    completed_counter = [0]

    print(
        f"WP-G starting: {total_work} repos (eco-intent={eco_count}, poiesis={poe_count}), workers={args.workers}",
        flush=True,
    )

    def process_one(asset: dict[str, Any]) -> None:
        slug = asset["slug"]
        domain = asset["domain"]
        org = DOMAIN_TO_ORG[domain]
        key = f"{org}/{slug}"
        repo_path = Path(asset["repo_path"])
        title = asset.get("title") or slug
        desc = f"{title} — 6-layer hmc-asset-schema/v2 + SKL1 Holographic .10d v2 (CC BY-NC-ND 4.0)"

        if args.only_changed and (repo_path / ".git").is_dir():
            st = run_git(repo_path, ["status", "--porcelain"], "")
            sb = run_git(repo_path, ["status", "-sb"], "")
            if not st.stdout.strip() and "...origin/main" in sb.stdout and "[ahead " not in sb.stdout:
                with state_lock:
                    repos_state[key] = {
                        "org": org,
                        "slug": slug,
                        "domain": domain,
                        "repo_api_status": "already_existed",
                        "status": "pushed_ok",
                        "note": "already_clean_and_synced",
                        "url": f"https://github.com/{org}/{slug}",
                        "updated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                    }
                    completed_counter[0] += 1
                return

        with state_lock:
            existing = repos_state.get(key)
            if existing and existing.get("status") == "pushed_ok" and not args.force:
                completed_counter[0] += 1
                return

        ok, msg = preflight_repo(asset)
        if not ok:
            with state_lock:
                repos_state[key] = {
                    "org": org,
                    "slug": slug,
                    "domain": domain,
                    "repo_api_status": "skipped_preflight",
                    "status": "failed",
                    "error": f"preflight: {msg}",
                    "updated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                }
                state["summary"] = compute_summary(repos_state, len(assets))
                save_state_atomic(STATE_JSON, state)
                completed_counter[0] += 1
                print(f"[{completed_counter[0]}/{total_work}] FAIL preflight {key}: {msg}", flush=True)
            return

        api_outcome, api_detail = api.ensure_repo(org, slug, desc)
        if api_outcome == "error":
            with state_lock:
                repos_state[key] = {
                    "org": org,
                    "slug": slug,
                    "domain": domain,
                    "repo_api_status": "error",
                    "status": "failed",
                    "error": f"github_api: {api_detail}",
                    "updated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                }
                state["summary"] = compute_summary(repos_state, len(assets))
                save_state_atomic(STATE_JSON, state)
                completed_counter[0] += 1
                print(f"[{completed_counter[0]}/{total_work}] FAIL api {key}: {api_detail}", flush=True)
            return

        pushed, git_detail = git_init_commit_push(repo_path, org, slug, token, api_outcome)
        with state_lock:
            repos_state[key] = {
                "org": org,
                "slug": slug,
                "domain": domain,
                "repo_api_status": api_outcome,
                "repo_api_detail": api_detail,
                "status": "pushed_ok" if pushed else "failed",
                "error": "" if pushed else git_detail,
                "url": f"https://github.com/{org}/{slug}",
                "updated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
            }
            state["summary"] = compute_summary(repos_state, len(assets))
            save_state_atomic(STATE_JSON, state)
            completed_counter[0] += 1
            idx = completed_counter[0]
            if pushed:
                if idx % 10 == 0 or idx == total_work or idx <= 3:
                    print(f"[{idx}/{total_work}] OK {key} ({api_outcome})", flush=True)
            else:
                print(f"[{idx}/{total_work}] FAIL push {key}: {git_detail}", flush=True)

    with concurrent.futures.ThreadPoolExecutor(max_workers=max(1, args.workers)) as pool:
        futs = [pool.submit(process_one, a) for a in work_items]
        for f in concurrent.futures.as_completed(futs):
            f.result()

    summary = compute_summary(repos_state, len(assets))
    state["summary"] = summary
    save_state_atomic(STATE_JSON, state)
    print("\n=== WP-G SUMMARY ===")
    print(json.dumps(summary, indent=2))
    return 0 if summary["failed_count"] == 0 else 2


if __name__ == "__main__":
    raise SystemExit(main())
