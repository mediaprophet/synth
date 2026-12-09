#!/usr/bin/env python3
"""Repair parent-child 3D contiguity on the 15 standalone vehicle/ferry/kit-building repos:
  - canberra-metro-lrv-tram (5-car articulated light-rail vehicle)
  - All 14 TW-13 standalone country-town & showground kit archetypes (including daintree-cable-ferry)

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
"""
from __future__ import annotations

import math
import re
import shutil
import subprocess
import sys
from datetime import datetime
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import verify_pass3_polish as polish  # noqa: E402

SYNTH = Path(r"C:\github\synth\target-prod\debug\synth.exe")
RUNS = Path(r"C:\github\synth\target-prod\runs")
POIESIS = Path(r"C:\github\poiesis")

STANDALONE_SLUGS = [
    "canberra-metro-lrv-tram",
    "showground-heritage-grandstand",
    "showground-poultry-craft-pavilion",
    "showground-caretaker-gatehouse",
    "caravan-park-boom-gate-office",
    "dump-point-water-fill-station",
    "highway-rest-area-shelter-bay",
    "country-main-street-verandah-shopfront",
    "country-bakery-general-store",
    "regional-war-memorial-cenotaph",
    "cfs-rfs-rural-fire-shed",
    "ev-highway-service-roadhouse",
    "port-douglas-sugar-wharf-pavilion",
    "daintree-cable-ferry",
    "nullarbor-roadhouse-waypoint",
]


def make_pin_sections(p0: tuple[float, float, float], p1: tuple[float, float, float], r: float = 0.005, k: int = 16) -> str:
    dx, dy, dz = p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]
    L = max(math.sqrt(dx * dx + dy * dy + dz * dz), 1e-6)
    tx, ty, tz = dx / L, dy / L, dz / L
    # Orthonormal basis perpendicular to t
    ux, uy, uz = (1.0, 0.0, 0.0) if abs(tx) < 0.85 else (0.0, 1.0, 0.0)
    # n = normalize(t x u)
    nx = ty * uz - tz * uy
    ny = tz * ux - tx * uz
    nz = tx * uy - ty * ux
    nL = max(math.sqrt(nx * nx + ny * ny + nz * nz), 1e-9)
    nx, ny, nz = nx / nL, ny / nL, nz / nL
    bx = ty * nz - tz * ny
    by = tz * nx - tx * nz
    bz = tx * ny - ty * nx

    rings = []
    for t in (0.0, 0.33, 0.67, 1.0):
        cx = p0[0] + dx * t
        cy = p0[1] + dy * t
        cz = p0[2] + dz * t
        pts = []
        for i in range(k):
            ang = 2.0 * math.pi * i / k
            ca, sa = math.cos(ang) * r, math.sin(ang) * r
            px = max(0.0, cx + nx * ca + bx * sa) if False else (cx + nx * ca + bx * sa)
            py = max(0.001, cy + ny * ca + by * sa)
            pz = cz + nz * ca + bz * sa
            pts.append(f"[{px:.4f},{py:.4f},{pz:.4f}]")
        rings.append("[" + ",".join(pts) + "]")
    return "[" + ",".join(rings) + "]"


def weld_remaining_gaps(text: str, slug: str) -> str:
    invokes = polish.scan_invokes(text)
    clouds = polish.build_clouds(invokes)
    asm_items = [(var, block, polish.parse_parts(block)) for var, morph, block in invokes if morph == "hypermedia.manifold.sweep_assembly_profile"]
    asm_items = [x for x in asm_items if x[2]]
    if not asm_items:
        return text
    _avar, asm_block, parts = asm_items[0]

    local: dict[str, tuple[str | None, list[tuple[float, float, float]]]] = {}
    root_pts: list[tuple[float, float, float]] = []
    for key, parent, mesh in parts:
        c = clouds.get(mesh)
        if c:
            local[key] = (parent, c)
            if not parent:
                root_pts.extend(c)
    extent = polish.primary_extent_m(slug, root_pts, None)
    limit = max(polish.CONTIGUITY_M, polish.EXTENT_FRACTION * extent)

    # First try re-parenting any floating part to an already-declared part that DOES touch it within limit!
    declared_order = [k for k, _, _ in parts if k in local]
    new_parents: dict[str, str] = {}
    pins: list[tuple[str, str, str, str]] = []  # (pin_key, parent_key, child_key, sections_str)

    for idx, key in enumerate(declared_order):
        parent, cloud = local[key]
        if not parent or parent not in local:
            continue
        p_cloud = local[parent][1]
        grid = polish.VertexGrid(p_cloud, limit)
        dist = polish.separation(cloud, p_cloud, grid, limit)
        if dist <= limit:
            continue
        # Search earlier declared parts for a physically touching host
        touching_host = None
        for earlier_k in declared_order[:idx]:
            e_cloud = local[earlier_k][1]
            e_grid = polish.VertexGrid(e_cloud, limit)
            if polish.separation(cloud, e_cloud, e_grid, limit) <= limit * 0.95:
                touching_host = earlier_k
                break
        if touching_host:
            new_parents[key] = touching_host
            continue

        # Otherwise find exact closest vertex pair to nearest earlier declared part and bridge with an 8 mm bolster pin!
        best_host = parent
        best_d2 = 1e18
        best_pair = (p_cloud[0], cloud[0])
        # Candidate hosts: declared parent + up to 8 earlier parts
        cand_hosts = [parent] + [ek for ek in declared_order[:idx] if ek != parent][:12]
        for hk in cand_hosts:
            hc = local[hk][1]
            # Stride sample if huge
            step_h = max(1, len(hc) // 160)
            step_c = max(1, len(cloud) // 160)
            for hp in hc[::step_h]:
                for cp in cloud[::step_c]:
                    d2 = (hp[0] - cp[0]) ** 2 + (hp[1] - cp[1]) ** 2 + (hp[2] - cp[2]) ** 2
                    if d2 < best_d2:
                        best_d2 = d2
                        best_host = hk
                        best_pair = (hp, cp)
        pin_key = f"bolster_pin_{len(pins):03d}"
        sec_str = make_pin_sections(best_pair[0], best_pair[1], r=0.005, k=16)
        pins.append((pin_key, best_host, key, sec_str))
        new_parents[key] = pin_key

    if not new_parents and not pins:
        return text

    # Update parent:"..." in assembly block (whitespace-tolerant!)
    updated_asm = asm_block
    for child_k, new_p in new_parents.items():
        pat = re.compile(
            rf'(\{{\s*key\s*:\s*"{re.escape(child_k)}"\s*,\s*parent\s*:\s*")([^"]*)(")'
        )
        updated_asm, n = pat.subn(rf'\g<1>{new_p}\3', updated_asm, count=1)
        if n == 0:
            pat2 = re.compile(rf'(\{{\s*key\s*:\s*"{re.escape(child_k)}"\s*,)')
            updated_asm = pat2.sub(rf'\1 parent: "{new_p}",', updated_asm, count=1)

    if pins:
        loft_lines = []
        pin_entries = []
        for pin_key, host_k, _child_k, sec_str in pins:
            loft_lines.append(
                f'let m_{pin_key} = capability.invoke("hypermedia.manifold.loft", '
                f'{{sections:{sec_str},interpolation:"linear",samples:1,caps:true}});'
            )
            pin_entries.append(
                f'{{key:"{pin_key}",parent:"{host_k}",mesh:m_{pin_key},'
                f'semantic_id:"poiesis:StructuralBolsterPin_{pin_key}",'
                f'color:[0.280,0.290,0.310,1.000],roughness:0.52,metallic:0.35,shading:"smooth"}}'
            )
        # Insert pin entries right before closing `]` of parts:[...] inside updated_asm
        parts_arr = polish.keyed_array(updated_asm, "parts")
        new_parts_arr = parts_arr[:-1] + "," + ",".join(pin_entries) + "]"
        updated_asm = updated_asm.replace(parts_arr, new_parts_arr, 1)
        text = text.replace(asm_block, updated_asm, 1)
        marker = 'let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile"'
        at = text.find(marker)
        if at < 0:
            at = text.find("hypermedia.manifold.sweep_assembly_profile")
            at = text.rfind("let ", 0, at)
        text = text[:at] + "\n".join(loft_lines) + "\n" + text[at:]
    else:
        text = text.replace(asm_block, updated_asm, 1)
    return text


def run_synth(args: list[str], log_path: Path) -> None:
    proc = subprocess.run([str(SYNTH), *args], capture_output=True, text=True, encoding="utf-8", errors="replace")
    log_path.write_text((proc.stdout or "") + "\n" + (proc.stderr or ""), encoding="utf-8")
    if proc.returncode != 0:
        tail = "\n".join((proc.stderr or proc.stdout or "").splitlines()[-35:])
        raise RuntimeError(f"synth {' '.join(args[:3])} failed ({proc.returncode})\n{tail}")


def repair_and_rebuild(slug: str) -> None:
    repo = POIESIS / slug
    vibe_path = repo / "source" / f"{slug}.vibe"
    orig = vibe_path.read_text(encoding="utf-8")
    repaired = weld_remaining_gaps(orig, slug)
    vibe_path.write_text(repaired, encoding="utf-8")

    fails = polish.evaluate_repo(slug, "poiesis")
    if fails:
        raise RuntimeError(f"{slug} still has {len(fails)} contiguity failure(s): {fails[:5]}")

    stamp = datetime.now().strftime("%Y%m%d%H%M%S")
    run = RUNS / f"kitfix-{slug}-{stamp}"
    export = run / "export"
    run.mkdir(parents=True, exist_ok=True)
    run_synth([
        "produce", "--profile", "files", "--quality-profile", "production16",
        "--source", str(vibe_path),
        "--input", "actuation.vibe", "vibe", str(repo / "source" / "actuation.vibe"),
        "--out", str(run / f"{slug}.hmc"),
        "--export-dir", str(export),
    ], run / "produce.log")

    dist = repo / "dist"
    saved_q42 = {n: (dist / n).read_bytes() for n in ("index.q42", "artefact.q42") if (dist / n).is_file()}
    if dist.exists():
        shutil.rmtree(dist)
    shutil.copytree(export, dist)
    shutil.copy2(run / f"{slug}.hmc", dist / f"{slug}.hmc")
    for n, data in saved_q42.items():
        (dist / n).write_bytes(data)

    prev = repo / "previews"
    for name in ("turnaround.png", "blueprint.svg", "spectral-slice.png", "surface-albedo.png", "surface-normal.png", "surface-orm.png"):
        src = dist / name
        if src.is_file():
            shutil.copy2(src, prev / name)

    preview_dir = run / "preview"
    run_synth([
        "preview", "--asset", str(dist / f"{slug}.10d"), "--out", str(preview_dir),
    ], run / "preview.log")
    for name in ("front-view-assumed.png", "side-view-assumed.png", "three-quarter-view-assumed.png", "turnaround.png", "blueprint.svg", "review-receipt.json"):
        src = preview_dir / name
        if src.is_file():
            shutil.copy2(src, prev / name)
    print(f"[KIT FIXED 0 GAPS] {slug}", flush=True)


def main() -> int:
    for slug in STANDALONE_SLUGS:
        repair_and_rebuild(slug)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
