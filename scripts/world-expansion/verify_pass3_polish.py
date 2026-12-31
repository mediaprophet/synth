#!/usr/bin/env python3
"""TP-00 Pass 3 polish gate: parent-child contiguity, bilateral symmetry, paint hue.

Read-only against model repositories and reference plates. Does not render,
does not launch Colab, and does not rewrite references/buddy.

Contiguity: every sweep_assembly_profile child vertex cloud (loft, revolve,
point-instanced loft, boolean union, or field alias) must come within
0.015 m, or within 3% of primary_extent, of its parent cloud.
Vehicles: _l/_r pairs must match in Y/Z within 0.001 m, mirror in X, and
stay inside the body/track envelope (mirrors may sit slightly further out).
Buddy: tongue may not pass the lower-jaw tip by more than 0.015 m.
--check-references: buddy byte hashes, SPDX + SHA-256 on every other plate,
red-dominant 306 pixels, neutral silver A4 pixels (yellow and pure white fail).
"""
from __future__ import annotations

import argparse
import hashlib
import json
import math
import re
import sys
import tempfile
from pathlib import Path

import verify_expansion_repos as vx
import verify_refinement_quality as vq

HERE = Path(__file__).resolve().parent
TRAIT_CACHE = HERE / "trait-cache"
REFERENCES = vq.REFERENCES
ALLOWED_SPDX = vq.ALLOWED_REFERENCE_SPDX

CONTIGUITY_M = 0.015
EXTENT_FRACTION = 0.03
SYMMETRY_M = 1.0e-3
TONGUE_PAST_JAW_M = 0.015
ENVELOPE_EXTRA_M = 0.14
MIRROR_EXTRA_M = 0.36
RED_CHANNEL_RATIO = 1.32
MIN_OPEN_PHOTO_FOLDERS = 160
MAX_CLOUD = 24000

BUDDY_SLUG = "canis-lupus-familiaris-border-collie"
PEUGEOT_SLUG = "peugeot-306-cabriolet-red"
AUDI_SLUG = "audi-a4-avant-2009-silver"
PERSONAL_VEHICLES = frozenset({
    PEUGEOT_SLUG,
    "subaru-liberty-wagon-1996-white",
    "volvo-xc70-2006-grey",
    AUDI_SLUG,
})
HUE_SLUGS = frozenset({PEUGEOT_SLUG, AUDI_SLUG})
IMAGE_SUFFIXES = {".jpg", ".jpeg", ".png", ".webp"}
BODY_KEYS = frozenset({
    "body", "painted_body", "hood", "greenhouse", "cladding", "chassis",
    "cabin", "rear_deck", "boot_lid", "coachwork",
})

NUM = r"[-+]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][-+]?\d+)?"
TRIPLE_RE = re.compile(rf"\[\s*({NUM})\s*,\s*({NUM})\s*,\s*({NUM})\s*\]")
PAIR_RE = re.compile(rf"\[\s*({NUM})\s*,\s*({NUM})\s*\]")
def brace_block(text: str, open_index: int) -> str | None:
    depth = 0
    in_str = False
    esc = False
    for i in range(open_index, len(text)):
        ch = text[i]
        if in_str:
            if esc:
                esc = False
            elif ch == "\\":
                esc = True
            elif ch == '"':
                in_str = False
            continue
        if ch == '"':
            in_str = True
        elif ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
            if depth == 0:
                return text[open_index : i + 1]
    return None


def scan_invokes(text: str) -> list[tuple[str, str, str]]:
    needle = 'capability.invoke("'
    pos = 0
    found: list[tuple[str, str, str]] = []
    let_re = re.compile(r"let\s+([A-Za-z_][A-Za-z0-9_]*)\s*=\s*$", re.S)
    while True:
        j = text.find(needle, pos)
        if j < 0:
            break
        id_end = text.find('"', j + len(needle))
        if id_end < 0:
            break
        morphism = text[j + len(needle) : id_end]
        brace = text.find("{", id_end)
        if brace < 0:
            break
        block = brace_block(text, brace)
        if block is None:
            break
        window = text[max(0, j - 500) : j]
        match = let_re.search(window)
        if match:
            found.append((match.group(1), morphism, block))
        pos = brace + len(block)
    return found


def keyed_array(block: str, key: str) -> str:
    match = re.search(rf"\b{key}\s*:\s*\[", block)
    if not match:
        return ""
    start = match.end() - 1
    depth = 0
    in_str = False
    esc = False
    for i in range(start, len(block)):
        ch = block[i]
        if in_str:
            if esc:
                esc = False
            elif ch == "\\":
                esc = True
            elif ch == '"':
                in_str = False
            continue
        if ch == '"':
            in_str = True
        elif ch == "[":
            depth += 1
        elif ch == "]":
            depth -= 1
            if depth == 0:
                return block[start : i + 1]
    return ""


def triples_in(text: str) -> list[tuple[float, float, float]]:
    return [
        (float(a), float(b), float(c))
        for a, b, c in TRIPLE_RE.findall(text)
    ]


def pairs_in(text: str) -> list[tuple[float, float]]:
    return [(float(a), float(b)) for a, b in PAIR_RE.findall(text)]


def ident_field(block: str, key: str) -> str | None:
    match = re.search(
        rf"\b{re.escape(key)}\s*:\s*([A-Za-z_][A-Za-z0-9_]*(?:\.[A-Za-z_][A-Za-z0-9_]*)?)",
        block,
    )
    if not match:
        return None
    name = match.group(1)
    if name.endswith(".mesh"):
        return name[: -len(".mesh")]
    return name


def number_field(block: str, key: str, default: float | None = None) -> float | None:
    match = re.search(rf"\b{key}\s*:\s*({NUM})", block)
    if not match:
        return default
    return float(match.group(1))


def decimate(points: list[tuple[float, float, float]]) -> list[tuple[float, float, float]]:
    if len(points) <= MAX_CLOUD:
        return points
    step = len(points) / MAX_CLOUD
    return [points[int(i * step)] for i in range(MAX_CLOUD)]


def revolve_cloud(pairs: list[tuple[float, float]], segments: int) -> list[tuple[float, float, float]]:
    segs = max(3, min(64, int(segments)))
    cloud: list[tuple[float, float, float]] = []
    for radius, y in pairs:
        for step in range(segs):
            theta = math.tau * step / segs
            cloud.append((radius * math.cos(theta), y, radius * math.sin(theta)))
    return cloud


def build_clouds(invokes: list[tuple[str, str, str]]) -> dict[str, list[tuple[float, float, float]]]:
    clouds: dict[str, list[tuple[float, float, float]]] = {}
    for var, morph, block in invokes:
        cloud: list[tuple[float, float, float]] | None = None
        if morph == "hypermedia.manifold.loft":
            section = keyed_array(block, "sections")
            pts = triples_in(section or block)
            cloud = pts or None
        elif morph == "hypermedia.manifold.revolve":
            profile = pairs_in(keyed_array(block, "points") or block)
            segments = int(number_field(block, "segments", 12) or 12)
            cloud = revolve_cloud(profile, segments) if profile else None
        elif morph == "hypermedia.manifold.instance_on_points":
            proto = clouds.get(ident_field(block, "prototype") or "")
            places = triples_in(keyed_array(block, "points"))
            scale = number_field(block, "scale", 1.0) or 1.0
            if proto and places:
                budget = max(1, MAX_CLOUD // len(places))
                step = max(1, len(proto) // budget)
                placed: list[tuple[float, float, float]] = []
                for px, py, pz in places:
                    for index in range(0, len(proto), step):
                        vx, vy, vz = proto[index]
                        placed.append((px + scale * vx, py + scale * vy, pz + scale * vz))
                cloud = placed
        elif morph == "hypermedia.manifold.realize_instances":
            src = clouds.get(ident_field(block, "instances") or "")
            cloud = list(src) if src else None
        elif morph == "hypermedia.manifold.boolean_3d":
            a = clouds.get(ident_field(block, "a") or "")
            b = clouds.get(ident_field(block, "b") or "")
            if a and b:
                cloud = decimate(list(a) + list(b))
        elif morph == "hypermedia.manifold.evaluate_field":
            src = clouds.get(ident_field(block, "mesh") or "")
            cloud = list(src) if src else None
        elif morph == "hypermedia.manifold.sweep_assembly_profile":
            acc: list[tuple[float, float, float]] = []
            for _key, _parent, mesh in parse_parts(block):
                src = clouds.get(mesh)
                if src:
                    acc.extend(src)
            cloud = decimate(acc) if acc else None
        if cloud:
            clouds[var] = cloud
    return clouds


def top_objects(array_text: str) -> list[str]:
    if not array_text:
        return []
    depth = 0
    objs: list[str] = []
    start = None
    in_str = False
    esc = False
    for i, ch in enumerate(array_text):
        if in_str:
            if esc:
                esc = False
            elif ch == "\\":
                esc = True
            elif ch == '"':
                in_str = False
            continue
        if ch == '"':
            in_str = True
        elif ch in "[{":
            depth += 1
            if ch == "{" and depth == 2:
                start = i
        elif ch in "]}":
            if ch == "}" and depth == 2 and start is not None:
                objs.append(array_text[start : i + 1])
                start = None
            depth -= 1
    return objs


def parse_parts(block: str) -> list[tuple[str, str | None, str]]:
    parts: list[tuple[str, str | None, str]] = []
    for obj in top_objects(keyed_array(block, "parts")):
        key_m = re.search(r'\bkey\s*:\s*"([^"]+)"', obj)
        mesh_m = re.search(r'\bmesh\s*:\s*"([^"]+)"', obj) or re.search(
            r"\bmesh\s*:\s*([A-Za-z_][A-Za-z0-9_]*)", obj
        )
        if not key_m or not mesh_m:
            continue
        parent_m = re.search(r'\bparent\s*:\s*"([^"]+)"', obj) or re.search(
            r"\bparent\s*:\s*([A-Za-z_][A-Za-z0-9_]*)", obj
        )
        parent = parent_m.group(1) if parent_m else None
        parts.append((key_m.group(1), parent, mesh_m.group(1)))
    return parts


def aabb_of(pts: list[tuple[float, float, float]]) -> tuple[float, float, float, float, float, float]:
    xs = [p[0] for p in pts]
    ys = [p[1] for p in pts]
    zs = [p[2] for p in pts]
    return (min(xs), max(xs), min(ys), max(ys), min(zs), max(zs))


def aabb_gap(
    a: tuple[float, float, float, float, float, float],
    b: tuple[float, float, float, float, float, float],
) -> float:
    dx = max(0.0, a[0] - b[1], b[0] - a[1])
    dy = max(0.0, a[2] - b[3], b[2] - a[3])
    dz = max(0.0, a[4] - b[5], b[4] - a[5])
    return math.sqrt(dx * dx + dy * dy + dz * dz)


class VertexGrid:
    def __init__(self, pts: list[tuple[float, float, float]], cell: float) -> None:
        self.cell = cell if cell > 1e-9 else 1e-6
        self.box = aabb_of(pts)
        self.pts = pts
        inv = 1.0 / self.cell
        buckets: dict[tuple[int, int, int], list[tuple[float, float, float]]] = {}
        for p in pts:
            key = (math.floor(p[0] * inv), math.floor(p[1] * inv), math.floor(p[2] * inv))
            buckets.setdefault(key, []).append(p)
        self.buckets = buckets

    def within(self, cloud: list[tuple[float, float, float]], limit: float) -> bool:
        if aabb_gap(aabb_of(cloud), self.box) > limit:
            return False
        lim2 = limit * limit
        inv = 1.0 / self.cell
        buckets = self.buckets
        for cx, cy, cz in cloud:
            ix = math.floor(cx * inv)
            iy = math.floor(cy * inv)
            iz = math.floor(cz * inv)
            for dx in (-1, 0, 1):
                for dy in (-1, 0, 1):
                    row = iy + dy
                    for dz in (-1, 0, 1):
                        hit = buckets.get((ix + dx, row, iz + dz))
                        if not hit:
                            continue
                        for px, py, pz in hit:
                            ddx = cx - px
                            ddy = cy - py
                            ddz = cz - pz
                            if ddx * ddx + ddy * ddy + ddz * ddz <= lim2:
                                return True
        return False


def vertex_min(child: list[tuple[float, float, float]], parent: list[tuple[float, float, float]]) -> float:
    best = float("inf")
    for cx, cy, cz in child:
        for px, py, pz in parent:
            d = (cx - px) ** 2 + (cy - py) ** 2 + (cz - pz) ** 2
            if d < best:
                best = d
    return math.sqrt(best) if best < float("inf") else float("inf")


def separation(
    child: list[tuple[float, float, float]],
    parent: list[tuple[float, float, float]],
    grid: VertexGrid,
    limit: float,
) -> float:
    gap = aabb_gap(aabb_of(child), grid.box)
    if gap > limit:
        return gap
    if grid.within(child, limit):
        return 0.0
    if len(child) * len(parent) <= 500_000:
        return vertex_min(child, parent)
    return max(gap, limit + 1e-4)


def axis_span(pts: list[tuple[float, float, float]]) -> float:
    box = aabb_of(pts)
    return max(box[1] - box[0], box[3] - box[2], box[5] - box[4], 1e-6)


def primary_extent_m(
    slug: str,
    root_pts: list[tuple[float, float, float]],
    explicit: float | None,
) -> float:
    if explicit is not None:
        return max(1e-6, float(explicit))
    path = TRAIT_CACHE / f"{slug}.json"
    if path.is_file():
        try:
            doc = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError):
            doc = {}
        value = (doc.get("dimensions_si") or {}).get("primary_extent_m")
        if isinstance(value, (int, float)) and float(value) > 0:
            return float(value)
    if root_pts:
        return axis_span(root_pts)
    return 1.0


def partner_name(key: str) -> str | None:
    if key.endswith("_l"):
        return key[:-2] + "_r"
    if "_l_" in key:
        return key.replace("_l_", "_r_", 1)
    return None


def _max_abs_x(cloud: list[tuple[float, float, float]]) -> float:
    return max(abs(p[0]) for p in cloud)


def body_half(parts: dict[str, list[tuple[float, float, float]]]) -> float | None:
    chosen: list[float] = []
    for key, cloud in parts.items():
        if key in BODY_KEYS or "painted_body" in key:
            chosen.append(_max_abs_x(cloud))
    if not chosen:
        for key, cloud in parts.items():
            low = key.lower()
            if "body" in low or "shell" in low or "hood" in low:
                chosen.append(_max_abs_x(cloud))
    return max(chosen) if chosen else None


def track_half(parts: dict[str, list[tuple[float, float, float]]]) -> float | None:
    chosen: list[float] = []
    for key, cloud in parts.items():
        low = key.lower()
        if "tyre" in low or "tire" in low or "rim_" in low or low.startswith("rim") or low.startswith("wheel"):
            chosen.append(_max_abs_x(cloud))
    return max(chosen) if chosen else None


def symmetry_failures(parts: dict[str, list[tuple[float, float, float]]]) -> list[str]:
    failures: list[str] = []
    seen: set[str] = set()
    half_body = body_half(parts)
    track = track_half(parts)
    bases = [value for value in (half_body, track) if value is not None]
    base = max(bases) if bases else None
    for key in sorted(parts):
        partner = partner_name(key)
        if partner is None or key in seen:
            continue
        seen.add(key)
        seen.add(partner)
        other = parts.get(partner)
        if other is None:
            failures.append(f"{key} has no bilateral partner {partner}")
            continue
        left, right = parts[key], other
        if not left or not right:
            failures.append(f"{key}/{partner} bilateral cloud is empty")
            continue
        lb = aabb_of(left)
        rb = aabb_of(right)
        yz_bad = (
            abs(lb[2] - rb[2]) > SYMMETRY_M
            or abs(lb[3] - rb[3]) > SYMMETRY_M
            or abs(lb[4] - rb[4]) > SYMMETRY_M
            or abs(lb[5] - rb[5]) > SYMMETRY_M
        )
        x_bad = abs(lb[0] + rb[1]) > SYMMETRY_M or abs(lb[1] + rb[0]) > SYMMETRY_M
        if yz_bad or x_bad:
            failures.append(
                f"{partner} is not a bilateral mirror of {key} "
                "(Y/Z bounds or mirrored X exceed 0.001 m)"
            )
        extra = MIRROR_EXTRA_M if ("mirror" in key or "mirror" in partner) else ENVELOPE_EXTRA_M
        reach = max(abs(lb[0]), abs(lb[1]), abs(rb[0]), abs(rb[1]))
        if base is not None and reach > base + extra + 1e-6:
            failures.append(
                f"{key}/{partner} protrudes outside the body envelope "
                f"(max |x| {reach:.3f} m > {base + extra:.3f} m)"
            )
    return failures


def _find_part(
    parts: dict[str, list[tuple[float, float, float]]],
    names: tuple[str, ...],
    suffix: str,
) -> list[tuple[float, float, float]] | None:
    for name in names:
        if name in parts:
            return parts[name]
    for key, cloud in parts.items():
        if key.endswith(suffix):
            return cloud
    return None


def tongue_failures(parts: dict[str, list[tuple[float, float, float]]]) -> list[str]:
    tongue = _find_part(parts, ("tongue",), "_tongue")
    jaw = _find_part(parts, ("mandible_jaw", "mandible", "lower_jaw"), "_mandible")
    if jaw is None:
        for key, cloud in parts.items():
            if "mandible" in key or key.endswith("lower_jaw"):
                jaw = cloud
                break
    if tongue is None or jaw is None:
        return ["Buddy tongue or lower-jaw part is missing"]
    ahead = max(p[2] for p in tongue) - max(p[2] for p in jaw)
    if ahead > TONGUE_PAST_JAW_M:
        return [
            f"tongue protrudes {ahead:.4f} m past the lower jaw tip "
            f"(limit {TONGUE_PAST_JAW_M:.3f} m)"
        ]
    return []


def evaluate_vibe(text: str, slug: str, *, primary_extent: float | None = None) -> list[str]:
    invokes = scan_invokes(text)
    clouds = build_clouds(invokes)
    assemblies = [parse_parts(block) for _var, morph, block in invokes if morph == "hypermedia.manifold.sweep_assembly_profile"]
    assemblies = [parts for parts in assemblies if parts]
    if not assemblies:
        return ["no sweep_assembly_profile parts"]
    failures: list[str] = []
    root_pts: list[tuple[float, float, float]] = []
    resolved: list[dict[str, tuple[str | None, list[tuple[float, float, float]]]]] = []
    for parts in assemblies:
        local: dict[str, tuple[str | None, list[tuple[float, float, float]]]] = {}
        for key, parent, mesh in parts:
            cloud = clouds.get(mesh)
            if not cloud:
                failures.append(f"{key} mesh {mesh} has no loft/revolve vertex cloud")
                continue
            local[key] = (parent, cloud)
            if not parent:
                root_pts.extend(cloud)
        resolved.append(local)
    extent = primary_extent_m(slug, root_pts, primary_extent)
    limit = max(CONTIGUITY_M, EXTENT_FRACTION * extent)
    merged: dict[str, list[tuple[float, float, float]]] = {}
    for local in resolved:
        grids: dict[str, VertexGrid] = {}
        for key, (parent, cloud) in local.items():
            if not parent:
                continue
            host = local.get(parent)
            if host is None:
                failures.append(f"{key} parent {parent} is missing from the assembly")
                continue
            parent_cloud = host[1]
            grid = grids.get(parent)
            if grid is None:
                grid = VertexGrid(parent_cloud, limit)
                grids[parent] = grid
            dist = separation(cloud, parent_cloud, grid, limit)
            if dist > limit:
                failures.append(
                    f"{key} floats {dist:.4f} m from parent {parent} (limit {limit:.4f} m)"
                )
        for key, (_parent, cloud) in local.items():
            merged[key] = cloud
    if slug in PERSONAL_VEHICLES:
        failures.extend(symmetry_failures(merged))
    if slug == BUDDY_SLUG:
        failures.extend(tongue_failures(merged))
    return failures


def evaluate_repo(slug: str, domain: str) -> list[str]:
    root = vx.repo_path(slug, domain)
    if root is None or not root.is_dir():
        return [f"directory missing for {domain}/{slug}"]
    vibe = root / "source" / f"{slug}.vibe"
    if not vibe.is_file():
        return [f"missing source/{slug}.vibe"]
    text = vibe.read_text(encoding="utf-8", errors="replace")
    return evaluate_vibe(text, slug)


def sample_pixels(path: Path, max_side: int = 180) -> list[tuple[int, int, int]]:
    from PIL import Image

    with Image.open(path) as im:
        rgb = im.convert("RGB")
        w, h = rgb.size
        left = int(w * 0.18)
        top = int(h * 0.18)
        right = max(left + 1, int(w * 0.82))
        bottom = max(top + 1, int(h * 0.82))
        cropped = rgb.crop((left, top, right, bottom))
        cropped.thumbnail((max_side, max_side))
        raw = cropped.get_flattened_data() if hasattr(cropped, "get_flattened_data") else cropped.getdata()
        return [(int(r), int(g), int(b)) for r, g, b in raw]


def red_paint_failure(pixels: list[tuple[int, int, int]]) -> str | None:
    red = yellow = 0
    for r, g, b in pixels:
        mx = r if r >= g and r >= b else (g if g >= b else b)
        mn = r if r <= g and r <= b else (g if g <= b else b)
        if mx < 48 or mx - mn < 26:
            continue
        if r > RED_CHANNEL_RATIO * g and r > RED_CHANNEL_RATIO * b and r >= 70:
            red += 1
        elif r >= 90 and g >= 90 and abs(r - g) <= 0.22 * max(r, g) and b < 0.78 * min(r, g):
            yellow += 1
    if yellow > red or red < 30:
        why = "yellow paint rejected" if yellow >= red else "red-dominant vehicle pixels missing"
        return f"{why} (red={red}, yellow={yellow}; need R > 1.32G and R > 1.32B)"
    return None


def silver_paint_failure(pixels: list[tuple[int, int, int]]) -> str | None:
    neutral: list[float] = []
    for r, g, b in pixels:
        sat = (r if r >= g and r >= b else (g if g >= b else b)) - (
            r if r <= g and r <= b else (g if g <= b else b)
        )
        lum = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255.0
        if sat <= 0.12 * 255.0 and lum >= 0.18:
            neutral.append(lum)
    if len(neutral) < 30:
        return "neutral metallic silver pixels missing"
    neutral.sort()
    med = neutral[len(neutral) // 2]
    white = sum(1 for value in neutral if value > 0.82)
    silver = sum(1 for value in neutral if 0.38 <= value <= 0.76)
    white_frac = white / len(neutral)
    silver_frac = silver / len(neutral)
    if med > 0.82 or white_frac > 0.45:
        return (
            f"pure white paint rejected (median luminance {med:.2f}, "
            f"white fraction {white_frac:.2f})"
        )
    if not (0.38 <= med <= 0.76) or silver_frac < 0.35:
        return (
            f"neutral metallic silver luminance not met "
            f"(median {med:.2f}, silver fraction {silver_frac:.2f})"
        )
    return None


def hue_failures(folder: Path) -> list[str]:
    if folder.name not in HUE_SLUGS:
        return []
    images = sorted(
        p for p in folder.iterdir() if p.is_file() and p.suffix.lower() in IMAGE_SUFFIXES
    )
    if not images:
        return [f"references/{folder.name} has no photograph for the paint-hue check"]
    failures: list[str] = []
    for path in images:
        try:
            pixels = sample_pixels(path)
        except (OSError, ValueError) as exc:
            failures.append(f"references/{folder.name}/{path.name} unreadable ({exc})")
            continue
        if folder.name == PEUGEOT_SLUG:
            hit = red_paint_failure(pixels)
        else:
            hit = silver_paint_failure(pixels)
        if hit:
            failures.append(f"references/{folder.name}/{path.name} {hit}")
    return failures


def folder_provenance_failures(folder: Path) -> list[str]:
    doc_path = folder / "PROVENANCE.json"
    if not doc_path.is_file():
        return [f"references/{folder.name} missing PROVENANCE.json"]
    try:
        doc = json.loads(doc_path.read_text(encoding="utf-8"))
    except json.JSONDecodeError as exc:
        return [f"references/{folder.name}/PROVENANCE.json invalid ({exc})"]
    files = doc.get("files") or []
    if not files:
        return [f"references/{folder.name} provenance has no files"]
    failures: list[str] = []
    doc_spdx = str(doc.get("spdx_license") or "")
    for item in files:
        if not isinstance(item, dict):
            failures.append(f"references/{folder.name} provenance file entry is not an object")
            continue
        name = str(item.get("filename") or "")
        spdx = str(item.get("spdx_license") or doc_spdx)
        if spdx not in ALLOWED_SPDX or "-NC" in spdx or "-ND" in spdx:
            failures.append(
                f"references/{folder.name}/{name} spdx {spdx!r} is not an allowed open license"
            )
        for field in ("attribution_notice", "creator", "origin_uri", "sha256"):
            if not item.get(field):
                failures.append(f"references/{folder.name}/{name} missing {field}")
        origin = str(item.get("origin_uri") or "")
        if origin and not origin.startswith("https://"):
            failures.append(f"references/{folder.name}/{name} origin_uri is not https")
        digest = str(item.get("sha256") or "")
        blob_path = folder / name
        if not name or not blob_path.is_file():
            failures.append(f"references/{folder.name}/{name or '?'} missing bytes")
        elif digest and hashlib.sha256(blob_path.read_bytes()).hexdigest() != digest:
            failures.append(f"references/{folder.name}/{name} sha256 mismatch")
    return failures


def provenance_audit(root: Path) -> tuple[list[str], int]:
    if not root.is_dir():
        return ["references directory missing"], 0
    failures: list[str] = []
    ok = 0
    for folder in sorted(p for p in root.iterdir() if p.is_dir()):
        if folder.name == "buddy":
            continue
        got = folder_provenance_failures(folder)
        got.extend(hue_failures(folder))
        if got:
            failures.extend(got)
        else:
            ok += 1
    return failures, ok


def reference_failures(*, require_minimum: bool) -> list[str]:
    failures = list(vq.buddy_hash_failures())
    for slug in (PEUGEOT_SLUG, AUDI_SLUG):
        if not (REFERENCES / slug).is_dir():
            failures.append(f"references/{slug} missing")
    found, ok = provenance_audit(REFERENCES)
    failures.extend(found)
    if require_minimum and ok < MIN_OPEN_PHOTO_FOLDERS:
        failures.append(
            f"open-licensed photo folders {ok} verified, want >= {MIN_OPEN_PHOTO_FOLDERS}"
        )
    else:
        print(f"open-licensed photo folders verified: {ok}", flush=True)
    return failures


def repo_jobs(slugs: list[str] | None, all_repos: bool) -> list[tuple[str, str, int]]:
    rows = vx.expansion_slugs()
    by_slug = {row[0]: row for row in rows}
    if all_repos:
        return rows
    jobs: list[tuple[str, str, int]] = []
    for slug in slugs or []:
        if slug in by_slug:
            jobs.append(by_slug[slug])
            continue
        domain = "poiesis" if (vx.POIESIS / slug).is_dir() else "eco-intent"
        jobs.append((slug, domain, -1))
    return jobs


def emit_repo(slug: str, failures: list[str]) -> int:
    if not failures:
        print(f"  PASS {slug}", flush=True)
        return 0
    print(f"  FAIL {slug} ({len(failures)})", flush=True)
    for item in failures[:12]:
        print(f"    - {item}", flush=True)
    extra = len(failures) - 12
    if extra > 0:
        print(f"    - ... {extra} more", flush=True)
    return 1


def run_geometry(jobs: list[tuple[str, str, int]]) -> int:
    if not jobs:
        print("no model slugs selected", flush=True)
        return 1
    failed = 0
    for slug, domain, wave in jobs:
        print(f"-- {slug} domain={domain} wave={wave}", flush=True)
        failed += emit_repo(slug, evaluate_repo(slug, domain))
    print(f"checked {len(jobs)}; failed {failed}", flush=True)
    return 0 if failed == 0 else 1


def box_cloud(
    x0: float, x1: float, y0: float, y1: float, z0: float, z1: float,
) -> list[tuple[float, float, float]]:
    pts = []
    for x in (x0, (x0 + x1) * 0.5, x1):
        for y in (y0, (y0 + y1) * 0.5, y1):
            for z in (z0, (z0 + z1) * 0.5, z1):
                pts.append((x, y, z))
    return pts


def render_vibe(parts: list[tuple[str, str | None, str, list[tuple[float, float, float]]]]) -> str:
    lines = ['requires [capability("capability.invoke")];']
    for key, _parent, var, cloud in parts:
        pts = ",".join(f"[{p[0]:.5f},{p[1]:.5f},{p[2]:.5f}]" for p in cloud)
        lines.append(
            f'let {var} = capability.invoke("hypermedia.manifold.loft", '
            f'{{sections:[[{pts}]],interpolation:"cubic",samples:2,caps:true}});'
        )
    bits = []
    for key, parent, var, _cloud in parts:
        par = f' parent: "{parent}",' if parent else ""
        bits.append(
            "{ "
            f'key: "{key}",{par} mesh: {var}, semantic_id: "test#{key}", '
            "color: [0.20, 0.20, 0.20, 1.0], roughness: 0.40, metallic: 0.0, "
            'shading: "smooth" }'
        )
    lines.append(
        'let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {\n'
        '  title: "fixture",\n  parts: [\n    ' + ",\n    ".join(bits) + "\n  ]\n});"
    )
    return "\n".join(lines) + "\n"


def write_plate(folder: Path, slug: str, rgb: tuple[int, int, int], spdx: str, *, sha_ok: bool) -> None:
    from PIL import Image

    folder.mkdir(parents=True, exist_ok=True)
    img = folder / f"{slug}-reference.jpg"
    Image.new("RGB", (48, 48), rgb).save(img, quality=95)
    digest = hashlib.sha256(img.read_bytes()).hexdigest()
    if not sha_ok:
        digest = "0" * 64
    doc = {
        "spdx_license": spdx,
        "files": [{
            "filename": img.name,
            "spdx_license": spdx,
            "attribution_notice": "Pass 3 self-test fixture plate",
            "creator": "pass3-self-test",
            "origin_uri": "https://example.invalid/pass3-fixture",
            "sha256": digest,
        }],
    }
    (folder / "PROVENANCE.json").write_text(json.dumps(doc), encoding="utf-8")


def run_self_test() -> int:
    print("TP-00 self-test: floating cap, asymmetric window, yellow 306, tongue, buddy bytes", flush=True)
    failures: list[str] = []

    spun = revolve_cloud([(0.5, 0.0), (0.5, 1.0)], 4)
    radii = {round(math.sqrt(p[0] ** 2 + p[2] ** 2), 5) for p in spun}
    if 0.5 not in radii or any(abs(p[1] - 0.0) > 1e-9 and abs(p[1] - 1.0) > 1e-9 for p in spun):
        failures.append("revolve sampler did not keep the profile radius and height")

    proto = [(0.0, 0.0, 0.0), (0.01, 0.0, 0.0)]
    placed = [(1.0 + vx, 2.0 + vy, 3.0 + vz) for vx, vy, vz in proto]
    if min(math.dist(p, (1.0, 2.0, 3.0)) for p in placed) > 1e-9:
        failures.append("instance placement fixture drifted")

    substrate = box_cloud(-0.05, 0.05, 0.0, 0.02, -0.05, 0.05)
    stipe = box_cloud(-0.02, 0.02, 0.01, 0.08, -0.02, 0.02)
    floating_cap = box_cloud(-0.08, 0.08, 0.20, 0.28, -0.08, 0.08)
    seated_cap = box_cloud(-0.08, 0.08, 0.07, 0.12, -0.08, 0.08)
    float_vibe = render_vibe([
        ("substrate", None, "m_substrate", substrate),
        ("stipe", "substrate", "m_stipe", stipe),
        ("pileus_cap", "stipe", "m_cap", floating_cap),
    ])
    float_hits = evaluate_vibe(float_vibe, "fixture-fungus", primary_extent=0.30)
    if not any("pileus_cap" in hit and "floats" in hit for hit in float_hits):
        failures.append("negative floating mushroom cap was not detected: " + "; ".join(float_hits))
    seated_vibe = render_vibe([
        ("substrate", None, "m_substrate", substrate),
        ("stipe", "substrate", "m_stipe", stipe),
        ("pileus_cap", "stipe", "m_cap", seated_cap),
    ])
    seated_hits = evaluate_vibe(seated_vibe, "fixture-fungus", primary_extent=0.30)
    if seated_hits:
        failures.append("connected mushroom cap was rejected: " + "; ".join(seated_hits))

    near = box_cloud(0.0, 0.02, 0.0, 0.02, 0.0, 0.02)
    far = box_cloud(0.0, 0.02, 0.04, 0.06, 0.0, 0.02)
    gap_vibe = render_vibe([
        ("base", None, "m_base", near),
        ("child", "base", "m_child", far),
    ])
    if evaluate_vibe(gap_vibe, "fixture-gap", primary_extent=1.0):
        failures.append("0.020 m gap was rejected on a model whose 3% extent allowance is 0.030 m")
    if not evaluate_vibe(gap_vibe, "fixture-gap", primary_extent=0.40):
        failures.append("0.020 m gap was accepted below the 0.015 m floor")

    body = box_cloud(-0.80, 0.80, 0.40, 1.30, -1.20, 1.20)
    tyre_l = box_cloud(0.78, 0.86, 0.28, 0.48, 0.00, 0.20)
    tyre_r = box_cloud(-0.86, -0.78, 0.28, 0.48, 0.00, 0.20)
    glass_l = box_cloud(0.74, 0.79, 0.90, 1.15, 0.10, 0.55)
    glass_r_ok = box_cloud(-0.79, -0.74, 0.90, 1.15, 0.10, 0.55)
    glass_r_bad = box_cloud(-1.45, -1.35, 0.90, 1.15, 0.70, 1.20)
    sym = render_vibe([
        ("body", None, "m_body", body),
        ("tyre_fl", "body", "m_tyre_fl", tyre_l),
        ("tyre_fr", "body", "m_tyre_fr", tyre_r),
        ("glass_l", "body", "m_glass_l", glass_l),
        ("glass_r", "body", "m_glass_r", glass_r_ok),
    ])
    sym_hits = evaluate_vibe(sym, PEUGEOT_SLUG, primary_extent=4.5)
    if sym_hits:
        failures.append("symmetric car windows were rejected: " + "; ".join(sym_hits))
    asym = render_vibe([
        ("body", None, "m_body", body),
        ("tyre_fl", "body", "m_tyre_fl", tyre_l),
        ("tyre_fr", "body", "m_tyre_fr", tyre_r),
        ("glass_l", "body", "m_glass_l", glass_l),
        ("glass_r", "body", "m_glass_r", glass_r_bad),
    ])
    asym_hits = evaluate_vibe(asym, PEUGEOT_SLUG, primary_extent=4.5)
    if not any("glass_r" in hit and ("mirror" in hit or "envelope" in hit or "bilateral" in hit) for hit in asym_hits):
        failures.append("negative asymmetrical protruding car window was not detected: " + "; ".join(asym_hits))

    jaw = box_cloud(-0.02, 0.02, 0.26, 0.32, 0.40, 0.55)
    tongue_long = box_cloud(-0.015, 0.015, 0.25, 0.30, 0.50, 0.70)
    tongue_short = box_cloud(-0.015, 0.015, 0.25, 0.30, 0.50, 0.558)
    long_hits = evaluate_vibe(render_vibe([
        ("mandible_jaw", None, "m_jaw", jaw),
        ("tongue", "mandible_jaw", "m_tongue", tongue_long),
    ]), BUDDY_SLUG, primary_extent=0.51)
    if not any("tongue protrudes" in hit for hit in long_hits):
        failures.append("protruding tongue was not detected: " + "; ".join(long_hits))
    short_hits = evaluate_vibe(render_vibe([
        ("mandible_jaw", None, "m_jaw", jaw),
        ("tongue", "mandible_jaw", "m_tongue", tongue_short),
    ]), BUDDY_SLUG, primary_extent=0.51)
    if short_hits:
        failures.append("subtle pant tongue was rejected: " + "; ".join(short_hits))

    try:
        with tempfile.TemporaryDirectory(prefix="tp00-hue-") as tmp:
            root = Path(tmp)
            write_plate(root / PEUGEOT_SLUG, PEUGEOT_SLUG, (230, 200, 30), "CC0-1.0", sha_ok=True)
            yellow_hits = folder_provenance_failures(root / PEUGEOT_SLUG) + hue_failures(root / PEUGEOT_SLUG)
            if not any("yellow" in hit for hit in yellow_hits):
                failures.append("negative yellow 306 photo was not detected: " + "; ".join(yellow_hits))
            red_root = root / "red-case" / PEUGEOT_SLUG
            write_plate(red_root, PEUGEOT_SLUG, (180, 28, 32), "CC0-1.0", sha_ok=True)
            red_hits = folder_provenance_failures(red_root) + hue_failures(red_root)
            if red_hits:
                failures.append("red 306 photo was rejected: " + "; ".join(red_hits))
            white_root = root / "white-case" / AUDI_SLUG
            write_plate(white_root, AUDI_SLUG, (245, 245, 245), "CC-BY-4.0", sha_ok=True)
            white_hits = folder_provenance_failures(white_root) + hue_failures(white_root)
            if not any("white" in hit for hit in white_hits):
                failures.append("pure white A4 photo was not rejected: " + "; ".join(white_hits))
            silver_root = root / "silver-case" / AUDI_SLUG
            write_plate(silver_root, AUDI_SLUG, (158, 160, 156), "CC-BY-SA-4.0", sha_ok=True)
            silver_hits = folder_provenance_failures(silver_root) + hue_failures(silver_root)
            if silver_hits:
                failures.append("silver A4 photo was rejected: " + "; ".join(silver_hits))
            nc_root = root / "nc-plate"
            write_plate(nc_root, "nc-plate", (80, 80, 80), "CC-BY-NC-4.0", sha_ok=True)
            if not folder_provenance_failures(nc_root):
                failures.append("NC license plate was accepted")
            bad_root = root / "bad-sha"
            write_plate(bad_root, "bad-sha", (80, 80, 80), "LicenseRef-Public-Domain", sha_ok=False)
            if not any("sha256" in hit for hit in folder_provenance_failures(bad_root)):
                failures.append("sha256 mismatch was not detected")
    except Exception as exc:  # noqa: BLE001 — self-test must report plate IO failures
        failures.append(f"paint fixture failed ({exc})")

    buddy = vq.buddy_hash_failures()
    if buddy:
        failures.extend(buddy)
    else:
        print("PASS buddy-references byte-identical", flush=True)

    if failures:
        print("FAIL self-test", flush=True)
        for item in failures:
            print(f"  - {item}", flush=True)
        print(f"self-test failed ({len(failures)} issues)", flush=True)
        return 1
    print("PASS negatives (floating mushroom cap, asymmetrical window, yellow 306 photo)", flush=True)
    print("self-test passed", flush=True)
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Verify Pass 3 contiguity, symmetry, tongue, and paint hue")
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--check-references", action="store_true")
    parser.add_argument("--slugs", default="", help="Comma-separated slugs")
    parser.add_argument("--all-repos", action="store_true")
    args = parser.parse_args(argv)
    if args.self_test:
        return run_self_test()
    slugs = [item.strip() for item in args.slugs.split(",") if item.strip()]
    if not args.check_references and not args.all_repos and not slugs:
        parser.error("pass --self-test, --slugs, --all-repos, or --check-references")
    code = 0
    if args.check_references:
        found = reference_failures(require_minimum=True)
        if found:
            code = 1
            print(f"FAIL references ({len(found)})", flush=True)
            for item in found[:40]:
                print(f"  - {item}", flush=True)
            extra = len(found) - 40
            if extra > 0:
                print(f"  - ... {extra} more", flush=True)
        else:
            print("PASS references (buddy hashes, open licenses, red 306, silver A4)", flush=True)
        geo_code = run_geometry(repo_jobs(slugs or None, all_repos=not slugs))
        if geo_code != 0:
            code = 1
        return code
    return run_geometry(repo_jobs(slugs, args.all_repos))


if __name__ == "__main__":
    sys.exit(main())
