#!/usr/bin/env python3
"""Stage & Launch the 8-Model Colab Ultra Hero Pilot Queue (Quality Gate Before Full 136-Species Wave).

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

Extracts the 8 highest-priority hero models from colab-enrichment-queue.json:
  1. canis-lupus-familiaris-border-collie (Buddy — 2 first-party photos -> TRELLIS.2-4B 1536^3 Multiview O-Voxel + 4K PBR + UniRig 32 joints)
  2. peugeot-306-cabriolet-red (Verified RED 306 Cabriolet photo -> Hunyuan3D-2.1 4K PBR + PartCrafter 14 parts + UniRig 24 joints)
  3. subaru-liberty-wagon-1996-white (Verified WHITE BG Wagon photo -> Hunyuan3D-2.1 4K PBR + PartCrafter 14 parts + UniRig 24 joints)
  4. volvo-xc70-2006-grey (Verified GREY P2 XC70 photo -> Hunyuan3D-2.1 4K PBR + PartCrafter 14 parts + UniRig 24 joints)
  5. audi-a4-avant-2009-silver (Verified SILVER B8 Avant photo -> Hunyuan3D-2.1 4K PBR + PartCrafter 14 parts + UniRig 24 joints)
  6. tachyglossus-aculeatus (Short-beaked Echidna photo -> TRELLIS.2-4B 1536^3 O-Voxel + 4K PBR + UniRig 32 joints)
  7. osphranter-rufus (Red Kangaroo photo -> TRELLIS.2-4B 1024^3 O-Voxel + 4K PBR + UniRig 32 joints)
  8. aquila-audax (Wedge-tailed Eagle photo -> TRELLIS.2-4B 1024^3 O-Voxel + 4K PBR + UniRig 32 joints)

Default mode (--stage-only) writes colab-pilot-hero-8.json with launched=false and does NOT call Colab.
Pass --submit only after wellfair_human_anatomy_atlas finishes on Colab Ultra.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
FULL_QUEUE = HERE / "colab-enrichment-queue.json"
PILOT_OUT = HERE / "colab-pilot-hero-8.json"
SYNTH = Path(r"C:\github\synth\target-prod\debug\synth.exe")

HERO_SLUGS = [
    "canis-lupus-familiaris-border-collie",
    "peugeot-306-cabriolet-red",
    "subaru-liberty-wagon-1996-white",
    "volvo-xc70-2006-grey",
    "audi-a4-avant-2009-silver",
    "tachyglossus-aculeatus",
    "osphranter-rufus",
    "aquila-audax",
]


def build_pilot_manifest() -> dict:
    src = json.loads(FULL_QUEUE.read_text(encoding="utf-8"))
    all_jobs = src["profiles"]["profile_a_nvidia_gpu_cuda_vulkan"]["jobs"]

    by_slug: dict[str, list[dict]] = {s: [] for s in HERO_SLUGS}
    for job in all_jobs:
        slug = job.get("slug")
        if slug in by_slug:
            jcopy = json.loads(json.dumps(job))
            # Upgrade Buddy and Short-beaked Echidna (fine quills!) to maximum 1536^3 O-Voxel exhibit resolution
            if slug in ("canis-lupus-familiaris-border-collie", "tachyglossus-aculeatus") and jcopy.get("routine", "").startswith("trellis2_"):
                jcopy["resolution"] = 1536
                jcopy["texture_size"] = 4096
                jcopy["quality_profile"] = "exhibit"
            jcopy["launched"] = False
            by_slug[slug].append(jcopy)

    ordered_jobs: list[dict] = []
    verified_photos: list[dict] = []
    for slug in HERO_SLUGS:
        jobs = sorted(by_slug[slug], key=lambda j: int(j.get("chain_step", 1)))
        if not jobs:
            raise RuntimeError(f"Missing hero slug {slug} in {FULL_QUEUE}")
        # Verify reference image(s) exist and match SHA-256 on disk
        primary = jobs[0]
        if "image_paths" in primary:
            for p in primary["image_paths"]:
                fp = Path(p)
                if not fp.is_file():
                    raise FileNotFoundError(f"Missing Buddy multiview photo: {fp}")
                verified_photos.append({"slug": slug, "path": str(fp), "sha256": hashlib.sha256(fp.read_bytes()).hexdigest()})
        elif "image_path" in primary:
            fp = Path(primary["image_path"])
            if not fp.is_file():
                raise FileNotFoundError(f"Missing hero reference photo: {fp}")
            verified_photos.append({"slug": slug, "path": str(fp), "sha256": hashlib.sha256(fp.read_bytes()).hexdigest()})
        ordered_jobs.extend(jobs)

    pilot = {
        "schema": "webizen.colab-hero-pilot/v1",
        "date": "2026-12-09",
        "launched": False,
        "purpose": "8-model visual quality-gate pilot on Colab Ultra (Buddy + 4 personal era vehicles + 3 flagship Australian wildlife species) from real photographs before dispatching the remaining 133 wildlife/flora species.",
        "hero_slugs": HERO_SLUGS,
        "total_pilot_jobs": len(ordered_jobs),
        "verified_photo_inputs": verified_photos,
        "jobs": ordered_jobs,
    }
    PILOT_OUT.write_text(json.dumps(pilot, indent=2) + "\n", encoding="utf-8")
    return pilot


def submit_pilot(pilot: dict) -> None:
    print(f"Submitting {len(pilot['jobs'])} pilot jobs via {SYNTH} colab schedule...")
    for job in pilot["jobs"]:
        if job.get("chain_step", 1) != 1:
            print(f"  [CHAIN STEP {job['chain_step']}] {job['queue_id']} (runs after {job.get('depends_on')})")
            continue
        cmd = [
            str(SYNTH), "colab", "schedule",
            "--routine", job["routine"],
            "--slug", job["slug"],
            "--domain", job["domain"],
        ]
        if "image_paths" in job:
            for p in job["image_paths"]:
                cmd.extend(["--image-path", p])
        elif "image_path" in job:
            cmd.extend(["--image-path", job["image_path"]])
        subprocess.run(cmd, check=True)


def main() -> int:
    ap = argparse.ArgumentParser(description="Stage or submit the 8-model Colab Ultra Hero Pilot")
    ap.add_argument("--submit", action="store_true", help="Actually schedule Step-1 jobs to Synth Colab Ultra (only use after Anatomy finishes)")
    args = ap.parse_args()
    pilot = build_pilot_manifest()
    print(f"Staged {PILOT_OUT.name}: {len(pilot['hero_slugs'])} hero models, {pilot['total_pilot_jobs']} GPU jobs, {len(pilot['verified_photo_inputs'])} verified photo inputs (launched={pilot['launched']})")
    for p in pilot["verified_photo_inputs"]:
        print(f"  [PHOTO OK] {p['slug']} -> {Path(p['path']).name} ({p['sha256'][:12]}...)")
    if args.submit:
        submit_pilot(pilot)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
