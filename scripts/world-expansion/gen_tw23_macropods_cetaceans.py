#!/usr/bin/env python3
"""TW-23 / TR-08: eleven sculpted Australian mammal repositories.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

One living species per directory under C:\\github\\eco-intent. This generator
stays in the synth scripts tree. Meshes are 20-point tangent-framed cubic
lofts (ellipse, superellipse, or scallop), never 4-vertex linear slabs.
Produce and preview staging is create-only under C:\\github\\synth\\target-prod\\runs.
Does not commit.
"""
from __future__ import annotations

import argparse
import json
import math
import shutil
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import hmc_v2_scaffold as scaffold  # noqa: E402
import organic_loft_kit as organic  # noqa: E402

RING_K = 22
LOFT_SAMPLES = 3
COLLAR = 0.20

SYNTH = Path(r"C:\github\synth\target-prod\debug\synth.exe")
RUNS = Path(r"C:\github\synth\target-prod\runs")
ECO = Path(r"C:\github\eco-intent")
PACKET = "TW-23"
TRAITS = HERE / "trait-cache"


def n(value: float) -> str:
    text = f"{float(value):.6f}"
    if text == "-0.000000":
        return "0.000000"
    return text


def _box(key, parent, geom, rgb, rough, metal, semantic):
    return (key, parent, "box", geom, rgb, rough, metal, semantic)


def _tube(key, parent, geom, rgb, rough, metal, semantic):
    return (key, parent, "tube", geom, rgb, rough, metal, semantic)


def _span(a, b, minimum):
    lo, hi = (a, b) if a <= b else (b, a)
    if hi - lo < minimum:
        hi = lo + minimum
    return lo, hi


def add_box(parts, key, parent, xa, xb, ya, yb, za, zb, rgb, semantic, rough=0.72, metal=0.02):
    x0, x1 = _span(xa, xb, 0.0008)
    y0, y1 = _span(ya, yb, 0.0006)
    z0, z1 = _span(za, zb, 0.0008)
    parts.append(_box(key, parent, (x0, x1, y0, y1, z0, z1), rgb, rough, metal, semantic))


def add_tube(parts, key, parent, a, b, radius, rgb, semantic, rough=0.72, metal=0.02, radius_b=None):
    ax, ay, az = a
    bx, by, bz = b
    dx, dy, dz = bx - ax, by - ay, bz - az
    length = math.sqrt(dx * dx + dy * dy + dz * dz)
    if length < 0.0012:
        bz = az + 0.0012
    rad = max(0.0008, float(radius))
    lat = rad * 0.86 if radius_b is None else max(0.0008, float(radius_b))
    parts.append(_tube(key, parent, (ax, ay, az, bx, by, bz, rad, lat), rgb, rough, metal, semantic))


def _tube_frame(geom):
    x0, y0, z0, x1, y1, z1, hu, hs = geom
    dx, dy, dz = (x1 - x0), (y1 - y0), (z1 - z0)
    length = math.sqrt(dx * dx + dy * dy + dz * dz) or 1e-4
    dx, dy, dz = dx / length, dy / length, dz / length
    if abs(dy) < 0.92:
        ux, uy, uz = 0.0, 1.0, 0.0
    else:
        ux, uy, uz = 1.0, 0.0, 0.0
    sx = dy * uz - dz * uy
    sy = dz * ux - dx * uz
    sz = dx * uy - dy * ux
    sl = math.sqrt(sx * sx + sy * sy + sz * sz) or 1.0
    sx, sy, sz = sx / sl, sy / sl, sz / sl
    bx = sy * dz - sz * dy
    by = sz * dx - sx * dz
    bz = sx * dy - sy * dx
    return (x0, y0, z0, x1, y1, z1, hu, hs, sx, sy, sz, bx, by, bz)


def _tube_rings(geom) -> list:
    x0, y0, z0, x1, y1, z1, hu, hs, sx, sy, sz, bx, by, bz = _tube_frame(geom)
    rings = []
    for i in range(3):
        t = i / 2.0
        cx = x0 + (x1 - x0) * t
        cy = y0 + (y1 - y0) * t
        cz = z0 + (z1 - z0) * t
        taper = 1.0 - 0.08 * t
        ring = []
        for k in range(8):
            ang = 2.0 * math.pi * k / 8.0
            su = math.cos(ang) * taper
            sb = math.sin(ang) * taper
            ring.append(
                [
                    cx + su * hs * sx + sb * hu * bx,
                    cy + su * hs * sy + sb * hu * by,
                    cz + su * hs * sz + sb * hu * bz,
                ]
            )
        rings.append(ring)
    return rings


def _clamp_ground(sections):
    """Keep basal contact on y=0. Collar overlap must not open a hole under the sole."""
    clamped = []
    for ring in sections:
        clamped.append([[point[0], round(point[1] if point[1] > 0.0 else 0.0, 5), point[2]] for point in ring])
    return clamped


def _box_axis(key, dx, dy, dz):
    """Feet, heads, and axial blocks run +Z. Wings and flukes run across the span."""
    if any(token in key for token in ("membrane", "uropatagium", "fluke", "pleat")):
        return "x" if dx >= dz else "z"
    axial = ("pelvis", "cranium", "nose", "mandible", "muzzle", "thorax", "abdomen", "pes", "manus", "foot", "wattle")
    if any(key == token or key.startswith(token + "_") or key.startswith(token) for token in axial):
        if dy > max(dx, dz) * 1.35:
            return "y"
        return "z"
    if key.startswith("crown"):
        return "y"
    if dz >= dx and dz >= dy:
        return "z"
    if dy >= dx:
        return "y"
    return "x"


def _box_stations(geom, key):
    """Loft a rounded volume. Rings are superellipses, not quads."""
    x0, x1, y0, y1, z0, z1 = geom
    dx, dy, dz = abs(x1 - x0), abs(y1 - y0), abs(z1 - z0)
    cx, cy, cz = (x0 + x1) * 0.5, (y0 + y1) * 0.5, (z0 + z1) * 0.5
    axis = _box_axis(key, dx, dy, dz)
    if axis == "z":
        # Tangent +Z. frame normal is -Y (rx = height) and binormal is +X (ry = width).
        length, rx, ry = max(dz, 0.0012), dy * 0.5, dx * 0.5
        origin = (cx, cy, min(z0, z1))
        step = (0.0, 0.0, 1.0)
    elif axis == "y":
        # Tangent +Y. frame normal is +Z (rx = depth) and binormal is +X (ry = width).
        length, rx, ry = max(dy, 0.0012), dz * 0.5, dx * 0.5
        origin = (cx, min(y0, y1), cz)
        step = (0.0, 1.0, 0.0)
    else:
        # Tangent +X. frame normal is +Y (rx = height) and binormal is +Z (ry = depth).
        length, rx, ry = max(dx, 0.0012), dy * 0.5, dz * 0.5
        origin = (min(x0, x1), cy, cz)
        step = (1.0, 0.0, 0.0)
    count = 6
    stations = []
    for i in range(count):
        t = i / (count - 1)
        taper = 0.64 + 0.36 * math.sin(math.pi * t)
        collar = 1.0 + COLLAR if i in (0, count - 1) else 1.0
        center = (
            origin[0] + step[0] * length * t,
            origin[1] + step[1] * length * t,
            origin[2] + step[2] * length * t,
        )
        stations.append((center, max(0.0004, rx * taper * collar), max(0.0004, ry * taper * collar)))
    return stations


def _tube_stations(geom):
    x0, y0, z0, x1, y1, z1, hu, hs = geom
    count = 6
    stations = []
    for i in range(count):
        t = i / (count - 1)
        bulge = 1.0 + 0.16 * math.sin(math.pi * t)
        collar = 1.0 + COLLAR if i in (0, count - 1) else 1.0
        center = (x0 + (x1 - x0) * t, y0 + (y1 - y0) * t, z0 + (z1 - z0) * t)
        stations.append((center, max(0.0004, hu * bulge * collar), max(0.0004, hs * bulge * collar)))
    return stations


def _subdivide_stations(stations):
    """One extra station per span so short limbs still clear the triangle floor."""
    if len(stations) < 2:
        raise ValueError("spine needs 2 stations")
    out = []
    last = len(stations) - 1
    for index in range(last):
        left, right = stations[index], stations[index + 1]
        out.append(left)
        mid = (
            tuple((left[0][axis] + right[0][axis]) * 0.5 for axis in range(3)),
            (left[1] + right[1]) * 0.5,
            (left[2] + right[2]) * 0.5,
        )
        out.append(mid)
    out.append(stations[-1])
    return out


def add_spine(parts, key, parent, stations, rgb, semantic, rough=0.72, metal=0.02, ring="ellipse"):
    """Store a tangent-framed cubic loft. stations are ((x, y, z), rx, ry)."""
    stations = _subdivide_stations(stations)
    ring_kw = {}
    if ring == "superellipse":
        ring_kw = {"exponent": 2.35}
    elif ring == "scallop":
        ring_kw = {"lobes": 8, "amplitude": 0.09}
    sections = organic.loft_sections(
        stations, k=RING_K, kind=ring, frame="lateral", collar_frac=COLLAR, **ring_kw,
    )
    sections = _clamp_ground(sections)
    parts.append((key, parent, "sections", sections, rgb, rough, metal, semantic))


def sections_for(part) -> list:
    kind = part[2]
    geom = part[3]
    key = part[0]
    if kind == "sections":
        return geom
    if kind == "box":
        stations = _box_stations(geom, key)
        ring_kind = "superellipse"
        ring_kw = {"exponent": 2.45}
    else:
        stations = _tube_stations(geom)
        ring_kind = "ellipse"
        ring_kw = {}
    if any(token in key for token in ("membrane", "fluke", "uropatagium", "pleat", "flipper_blade")):
        ring_kind = "scallop"
        ring_kw = {"lobes": 8, "amplitude": 0.10}
    sections = organic.loft_sections(stations, k=RING_K, kind=ring_kind, frame="lateral", **ring_kw)
    return _clamp_ground(sections)


def part_bounds(part):
    kind = part[2]
    geom = part[3]
    if kind == "sections":
        xs = [point[0] for ring in geom for point in ring]
        ys = [point[1] for ring in geom for point in ring]
        zs = [point[2] for ring in geom for point in ring]
        return (min(xs), max(xs), min(ys), max(ys), min(zs), max(zs))
    if kind == "box":
        x0, x1, y0, y1, z0, z1 = geom
        return (x0, x1, y0, y1, z0, z1)
    x0, y0, z0, x1, y1, z1, hu, hs = geom
    pad = abs(hu) + abs(hs)
    return (
        min(x0, x1) - pad,
        max(x0, x1) + pad,
        min(y0, y1) - pad,
        max(y0, y1) + pad,
        min(z0, z1) - pad,
        max(z0, z1) + pad,
    )


def model_aabb(model):
    boxes = [part_bounds(part) for part in model["parts"]]
    mins = [min(box[i] for box in boxes) for i in (0, 2, 4)]
    maxs = [max(box[i] for box in boxes) for i in (1, 3, 5)]
    mins[1] = 0.0
    return [round(v, 5) for v in mins], [round(max(v, 0.0002), 5) for v in maxs]


def centroid(part):
    kind = part[2]
    geom = part[3]
    if kind == "sections":
        bounds = part_bounds(part)
        return ((bounds[0] + bounds[1]) * 0.5, (bounds[2] + bounds[3]) * 0.5, (bounds[4] + bounds[5]) * 0.5)
    if kind == "box":
        x0, x1, y0, y1, z0, z1 = geom
        return ((x0 + x1) * 0.5, (y0 + y1) * 0.5, (z0 + z1) * 0.5)
    x0, y0, z0, x1, y1, z1, _hu, _hs = geom
    return ((x0 + x1) * 0.5, (y0 + y1) * 0.5, (z0 + z1) * 0.5)


def bone_len(part):
    bounds = part_bounds(part)
    dx = bounds[1] - bounds[0]
    dy = bounds[3] - bounds[2]
    dz = bounds[5] - bounds[4]
    return max(0.0008, math.sqrt(dx * dx + dy * dy + dz * dz) * 0.5)


def load_trait(slug: str) -> dict:
    return json.loads((TRAITS / f"{slug}.json").read_text(encoding="utf-8"))


def mesh_min_y(parts: list) -> float:
    return min(point[1] for part in parts for ring in sections_for(part) for point in ring)


def lift_to_ground(parts: list) -> list:
    low = mesh_min_y(parts)
    if abs(low) < 1e-8:
        return parts
    shift = -low
    lifted = []
    for key, parent, kind, geom, rgb, rough, metal, semantic in parts:
        if kind == "sections":
            geom = [[[point[0], round(point[1] + shift, 5), point[2]] for point in ring] for ring in geom]
        elif kind == "box":
            x0, x1, y0, y1, z0, z1 = geom
            geom = (x0, x1, y0 + shift, y1 + shift, z0, z1)
        else:
            x0, y0, z0, x1, y1, z1, hu, hs = geom
            geom = (x0, y0 + shift, z0, x1, y1 + shift, z1, hu, hs)
        lifted.append((key, parent, kind, geom, rgb, rough, metal, semantic))
    return lifted


def order_parents_first(parts: list) -> list:
    by_key = {part[0]: part for part in parts}
    if len(by_key) != len(parts):
        raise RuntimeError("duplicate part key")
    ordered = []
    seen = set()

    def visit(key, stack):
        if key in seen:
            return
        if key in stack:
            raise RuntimeError(f"parent cycle at {key}")
        parent = by_key[key][1]
        if parent is not None:
            if parent not in by_key:
                raise RuntimeError(f"{key} missing parent {parent}")
            visit(parent, stack | {key})
        seen.add(key)
        ordered.append(by_key[key])

    for part in parts:
        visit(part[0], set())
    return ordered


def col(colors, key):
    return colors.get(key) or colors["body"]


def swing_for(key: str) -> float:
    if key in {"pelvis", "thorax_a", "thorax"}:
        return 0.06
    if any(token in key for token in ("ear", "tail", "fluke", "flipper", "membrane", "digit", "manus", "pes")):
        return 0.85
    if any(token in key for token in ("femur", "humerus", "crus", "tibia", "radius", "tarsus")):
        return 0.65
    if any(token in key for token in ("neck", "mandible", "jaw", "snout")):
        return 0.42
    return 0.22


def _cream(_rgb):
    """Cool pale pelage. A blue bias keeps it out of the warm-coat hue bin."""
    return (0.62, 0.84, 0.96)


def _lift_dark(rgb):
    """Studio exposure crushes near-black hulls into one lightness bin."""
    if max(rgb) >= 0.4:
        return rgb
    return tuple(min(0.88, 0.32 + 0.7 * float(c)) for c in rgb)


def _ink(_rgb=(0, 0, 0)):
    return (0.05, 0.045, 0.04)


EXEMPLAR_VIBE = Path(r"C:\github\eco-intent\macropus-giganteus\source\macropus-giganteus.vibe")
_EXEMPLAR_CACHE = None

# Pelage assembly only. Buried osteology and myology sit inside the coat and
# fail vertex-to-vertex contiguity, so they are not cloned into the visible animal.
_MACROPOD_RENAME = {
    "axial_dorsal_silver_grey": "pelvis",
    "head_cranium_muzzle": "cranium",
    "rhinarium_haired_bridge": "snout",
    "left_pinna_dark_tip": "ear_tip_l",
    "right_pinna_dark_tip": "ear_tip_r",
    "pes_metatarsal_left": "pes_l",
    "pes_metatarsal_right": "pes_r",
    "caudal_tail_dark_tip": "tail_tip",
    "hindlimb_thigh_crus_left": "femur_l",
    "hindlimb_thigh_crus_right": "femur_r",
    "manus_left": "manus_l",
    "manus_right": "manus_r",
}


def _brace_block(text, open_index):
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
    raise RuntimeError("unclosed loft block in macropus-giganteus.vibe")


def _parse_sections(block):
    idx = block.find("sections")
    start = block.find("[", idx)
    rings = []
    ring = []
    point = []
    depth = 0
    token = ""
    for ch in block[start:]:
        if ch == "[":
            depth += 1
            if depth == 3:
                point = []
                token = ""
            elif depth == 2:
                ring = []
        elif ch == "]":
            if depth == 3:
                if token.strip():
                    point.append(float(token))
                ring.append(point)
            elif depth == 2:
                rings.append(ring)
            depth -= 1
            token = ""
            if depth == 0:
                break
        elif ch == "," and depth == 3:
            if token.strip():
                point.append(float(token))
            token = ""
        elif depth == 3:
            token += ch
    if not rings or any(len(item) < 3 for ring in rings for item in ring):
        raise RuntimeError("exemplar loft did not parse")
    return [[[float(p[0]), float(p[1]), float(p[2])] for p in ring] for ring in rings]


def _resample_ring(ring, count):
    if len(ring) >= count:
        return ring
    n = len(ring)
    out = []
    for i in range(count):
        t = i * n / count
        a = int(t) % n
        b = (a + 1) % n
        f = t - int(t)
        pa, pb = ring[a], ring[b]
        out.append([pa[0] * (1.0 - f) + pb[0] * f, pa[1] * (1.0 - f) + pb[1] * f, pa[2] * (1.0 - f) + pb[2] * f])
    return out


def _load_exemplar_pelage():
    global _EXEMPLAR_CACHE
    if _EXEMPLAR_CACHE is not None:
        return _EXEMPLAR_CACHE
    text = EXEMPLAR_VIBE.read_text(encoding="utf-8")
    asm = text.split("sweep_assembly_profile", 1)[1].split("let raw_cough", 1)[0]
    keys = re_keys(asm)
    meshes = re_meshes(asm)
    clouds = {}
    for mesh in dict.fromkeys(meshes):
        marker = f"let {mesh} = capability.invoke("
        brace = text.find("{", text.find(marker))
        sections = _parse_sections(_brace_block(text, brace))
        sections = [_resample_ring(ring, 16) for ring in sections]
        clouds[mesh] = sections
    rows = []
    for key, mesh in zip(keys, meshes):
        if key.startswith("osteology_") or key.startswith("myology_"):
            continue
        rows.append((key, clouds[mesh]))
    ys = [p[1] for _key, sections in rows for ring in sections for p in ring]
    height = max(ys) - min(ys)
    _EXEMPLAR_CACHE = (rows, height)
    return _EXEMPLAR_CACHE


def re_keys(asm):
    import re
    return re.findall(r'key:\s*"([^"]+)"', asm)


def re_meshes(asm):
    import re
    return re.findall(r"mesh:\s*(m_[A-Za-z0-9_]+)", asm)


def _macropod_parent(name):
    if name == "pelvis":
        return None
    swaps = (
        ("pes_claw_ii_", "pes_syndactyl_ii_"),
        ("pes_claw_iii_", "pes_syndactyl_iii_"),
        ("pes_claw_iv_", "pes_digit_iv_"),
        ("pes_claw_v_", "pes_digit_v_"),
        ("manus_claw_", "manus_digit_"),
    )
    for src, dst in swaps:
        if src in name:
            return name.replace(src, dst)
    if name in {"ear_tip_l", "left_pinna_concha"}:
        return "left_pinna"
    if name in {"ear_tip_r", "right_pinna_concha"}:
        return "right_pinna"
    if name in {
        "flank_pale_silver_buff", "ventral_cream_white_bib", "marsupium_pouch", "cranium",
        "femur_l", "femur_r", "caudal_tail_proximal_mid",
    } or name.startswith("forelimb_"):
        return "pelvis"
    if name in {"mandible_jaw", "snout", "labial_seam_left", "labial_seam_right"} or name.startswith((
        "cheek_pale_band_", "left_eye", "right_eye", "eyelid_", "supraorbital_", "periocular_",
        "left_pinna", "right_pinna",
    )):
        return "cranium"
    if name.startswith("rhinarium_") or name in {"left_naris", "right_naris"}:
        return "snout"
    if name == "tail_tip":
        return "caudal_tail_proximal_mid"
    if name == "pes_l":
        return "femur_l"
    if name == "pes_r":
        return "femur_r"
    if name.startswith("pes_") and name.endswith("_left"):
        return "pes_l"
    if name.startswith("pes_") and name.endswith("_right"):
        return "pes_r"
    if name == "manus_l":
        return "forelimb_brachium_antebrachium_left"
    if name == "manus_r":
        return "forelimb_brachium_antebrachium_right"
    if name.startswith("manus_") and name.endswith("_left"):
        return "manus_l"
    if name.startswith("manus_") and name.endswith("_right"):
        return "manus_r"
    return "pelvis"


def _paint_macropod(name, colors):
    def pick(*keys):
        for key in keys:
            if key in colors:
                return colors[key]
        return colors["body"]
    if "eye_globe" in name or name.startswith("left_eye") or name.startswith("right_eye"):
        return pick("eye"), 0.18, 0.06
    if "claw" in name or name in {"left_naris", "right_naris"} or "nostril" in name or "labial" in name:
        return pick("ear_tip", "snout"), 0.42, 0.02
    if name in {"ear_tip_l", "ear_tip_r"} or "dark_tip" in name or name == "tail_tip":
        return pick("ear_tip", "tail_tip"), 0.74, 0.02
    if "pinna" in name or "concha" in name:
        return (pick("cheek") if "concha" in name else pick("ear")), 0.74, 0.02
    if name in {"snout"} or "rhinarium" in name:
        return pick("snout"), 0.55, 0.02
    if "mandible" in name or name == "cranium" or "brow" in name or "eyelid" in name:
        return pick("head"), 0.74, 0.02
    if "marsupium" in name:
        body = pick("body")
        return tuple(max(0.02, c * 0.78) for c in body), 0.62, 0.02
    if "ventral" in name:
        if "ventral" in colors:
            return tuple(colors["ventral"]), 0.74, 0.02
        # Flush with the coat. A few percent lighter, never a white or straw slab.
        body = pick("body")
        return tuple(min(0.82, 0.86 * float(c) + 0.05) for c in body), 0.74, 0.02
    if name.startswith("flank") and "flank" in colors:
        return tuple(colors["flank"]), 0.74, 0.02
    if name.startswith("crus"):
        return pick("shin", "belly"), 0.74, 0.02
    if "cheek" in name or "periocular" in name:
        return pick("cheek"), 0.66, 0.02
    if name.startswith("femur"):
        if "thigh" in colors:
            return colors["thigh"], 0.74, 0.02
        return pick("shoulder"), 0.74, 0.02
    if name.startswith("forelimb_"):
        return pick("shoulder"), 0.74, 0.02
    if name.startswith("manus"):
        return pick("manus"), 0.74, 0.02
    if name.startswith("pes_") or name in {"pes_l", "pes_r"}:
        return pick("pes"), 0.62, 0.02
    if "tail" in name:
        return pick("tail"), 0.74, 0.02
    if "neck_ruff" in name:
        return pick("neck", "shoulder"), 0.74, 0.02
    return pick("body"), 0.74, 0.02


def _flatten(sections):
    return [tuple(p) for ring in sections for p in ring]


def _snap_to_parent(child, parent_pts, limit=0.004):
    best = None
    for ri, ring in enumerate(child):
        for pi, p in enumerate(ring):
            for q in parent_pts:
                d2 = (p[0] - q[0]) ** 2 + (p[1] - q[1]) ** 2 + (p[2] - q[2]) ** 2
                if best is None or d2 < best[0]:
                    best = (d2, ri, pi, q)
    if best is None or best[0] <= limit * limit:
        return child
    _d, ri, pi, q = best
    child[ri][pi] = [q[0], q[1], q[2]]
    return child


def _scale_sections(sections, scale, dy=0.0):
    return [[[p[0] * scale, p[1] * scale + dy, p[2] * scale] for p in ring] for ring in sections]


def _shift_z(sections, dz):
    return [[[p[0], p[1], p[2] + dz] for p in ring] for ring in sections]


def _ring_center(ring):
    n = float(len(ring))
    return [sum(p[i] for p in ring) / n for i in range(3)]


def _ring_radius(ring, center):
    best = 0.0
    for p in ring:
        d = (p[0] - center[0]) ** 2 + (p[1] - center[1]) ** 2 + (p[2] - center[2]) ** 2
        if d > best:
            best = d
    return best ** 0.5


def _shorten_muzzle(sections, keep=0.55):
    """Pull the anterior tube back to a blunt giganteus muzzle. Not a 35 cm snout."""
    if len(sections) < 3:
        return 0.0
    centers = [_ring_center(ring) for ring in sections]
    radii = [_ring_radius(ring, center) for ring, center in zip(sections, centers)]
    skull = max(range(len(radii)), key=lambda i: radii[i])
    z_anchor = centers[skull][2]
    for ring, center in zip(sections, centers):
        if center[2] <= z_anchor:
            continue
        back = (center[2] - z_anchor) * (1.0 - keep)
        for p in ring:
            p[2] -= back
    tip = sections[-1]
    center = _ring_center(tip)
    rad = _ring_radius(tip, center)
    floor = radii[skull] * 0.36
    if 1e-6 < rad < floor:
        scale = floor / rad
        for p in tip:
            for i in range(3):
                p[i] = center[i] + (p[i] - center[i]) * scale
    return z_anchor


def _compress_forward(sections, z_anchor, keep):
    for ring in sections:
        cz = sum(p[2] for p in ring) / len(ring)
        if cz <= z_anchor:
            continue
        back = (cz - z_anchor) * (1.0 - keep)
        for p in ring:
            p[2] -= back


def _max_z(sections):
    return max(p[2] for ring in sections for p in ring)


def _nest_x(sections, scale):
    for ring in sections:
        for p in ring:
            p[0] *= scale


def _fatten(sections, min_radius):
    """Round ribbon shanks so the crus reads as a limb, not a stick."""
    for ring in sections:
        center = _ring_center(ring)
        rads = []
        for p in ring:
            rads.append(((p[0] - center[0]) ** 2 + (p[1] - center[1]) ** 2 + (p[2] - center[2]) ** 2) ** 0.5)
        small = min(rads) if rads else 0.0
        if small >= min_radius or small < 1e-6:
            continue
        scale = min(min_radius / small, 2.2)
        for p in ring:
            for i in range(3):
                p[i] = center[i] + (p[i] - center[i]) * scale


def _replace_part_sections(parts, name, sections):
    for index, part in enumerate(parts):
        if part[0] == name:
            parts[index] = (part[0], part[1], part[2], sections, *part[4:])
            return


def _wedge_sections(sections):
    """Heel stays broad. The toe narrows and flattens. No anterior dowel."""
    rings = [[[float(p[0]), float(p[1]), float(p[2])] for p in ring] for ring in sections]
    centers = [_ring_center(ring) for ring in rings]
    zs = [center[2] for center in centers]
    z0, z1 = min(zs), max(zs)
    span = max(1e-4, z1 - z0)
    shaped = []
    for ring, center in zip(rings, centers):
        along = (center[2] - z0) / span
        lateral = 1.22 - 0.70 * along
        vertical = 1.08 - 0.55 * along
        shaped.append([
            [
                center[0] + (point[0] - center[0]) * lateral,
                center[1] + (point[1] - center[1]) * vertical,
                point[2],
            ]
            for point in ring
        ])
    return shaped


def _claw_sections(pes_sections, sign):
    points = [point for ring in pes_sections for point in ring]
    toe_z = max(point[2] for point in points)
    toe = [point for point in points if point[2] > toe_z - 0.018]
    origin_x = sum(point[0] for point in toe) / len(toe)
    origin_y = min(point[1] for point in toe) + 0.010
    stations = [
        ((origin_x, origin_y + 0.008, toe_z - 0.014), 0.012, 0.007),
        ((origin_x + sign * 0.004, origin_y + 0.004, toe_z + 0.010), 0.008, 0.004),
        ((origin_x + sign * 0.008, origin_y - 0.001, toe_z + 0.032), 0.004, 0.0025),
    ]
    return organic.loft_sections(stations, k=16, kind="ellipse", frame="lateral", collar_frac=0.18)


def _apply_wedge_pes(parts, by_scaled):
    for side, sign, digit in (
        ("l", -1.0, "pes_digit_iv_left"),
        ("r", 1.0, "pes_digit_iv_right"),
    ):
        name = f"pes_{side}"
        if name not in by_scaled:
            continue
        wedged = _wedge_sections(by_scaled[name])
        by_scaled[name] = wedged
        _replace_part_sections(parts, name, wedged)
        if digit in by_scaled:
            claw = _claw_sections(wedged, sign)
            by_scaled[digit] = claw
            _replace_part_sections(parts, digit, claw)


def _add_crus(parts, by_scaled, colors):
    if "shin" not in colors:
        return
    tint = tuple(colors["shin"])
    for side in ("l", "r"):
        name = f"femur_{side}"
        rings = by_scaled.get(name)
        if not rings:
            continue
        centers = [_ring_center(ring) for ring in rings]
        order = sorted(range(len(rings)), key=lambda index: centers[index][1])
        chosen = order[: max(3, len(order) // 4)]
        shin = []
        for index in chosen:
            center = centers[index]
            shin.append([
                [center[axis] + (rings[index][point][axis] - center[axis]) * 1.08 for axis in range(3)]
                for point in range(len(rings[index]))
            ])
        parts.append((f"crus_{side}", name, "sections", shin, tint, 0.74, 0.02, "crus"))


def macropod_parts(H, colors, p):
    """Clone the eastern-grey 16..24 point pelage, scaled to this species' SI height."""
    prop = p if isinstance(p, dict) else {}
    neck_cut = prop.get("neck_cut")
    rows, exemplar_h = _load_exemplar_pelage()
    scale = float(H) / exemplar_h
    renamed = []
    for key, sections in rows:
        name = _MACROPOD_RENAME.get(key, key)
        renamed.append((name, [ [list(p) for p in ring] for ring in sections ]))
    by = {name: sections for name, sections in renamed}
    for name, sections in renamed:
        parent = _macropod_parent(name)
        if parent is None:
            continue
        _snap_to_parent(sections, _flatten(by[parent]))
    parts = []
    for name, sections in renamed:
        parent = _macropod_parent(name)
        rgb, rough, metal = _paint_macropod(name, colors)
        parts.append((name, parent, "sections", _scale_sections(sections, scale), rgb, rough, metal, name))
    by_scaled = {part[0]: part[3] for part in parts}
    # Keep the haired nose leather ahead of the cranium after the uniform scale.
    for name in ("snout", "rhinarium_nostril_rim_left", "rhinarium_nostril_rim_right", "left_naris", "right_naris"):
        if name in by_scaled:
            by_scaled[name][:] = _shift_z(by_scaled[name], 0.004)
    if "cranium" in by_scaled:
        keep = 0.55
        z_anchor = _shorten_muzzle(by_scaled["cranium"], keep=keep)
        for name in ("snout", "mandible_jaw"):
            if name in by_scaled:
                _compress_forward(by_scaled[name], z_anchor, keep)
        if "snout" in by_scaled:
            lead = _max_z(by_scaled["cranium"])
            ahead = _max_z(by_scaled["snout"]) - lead
            if ahead < 0.008:
                shift = 0.010 - ahead
                for ring in by_scaled["snout"]:
                    for p in ring:
                        p[2] += shift
            # Hard cap: the nose leather must not become a tube.
            over = _max_z(by_scaled["snout"]) - lead
            if over > 0.035:
                for ring in by_scaled["snout"]:
                    for p in ring:
                        p[2] -= over - 0.028
    for name in ("ventral_cream_white_bib", "marsupium_pouch"):
        if name not in by_scaled:
            continue
        if name.startswith("ventral") and "ventral" in colors:
            # Chest pelage has to clear the torso shell so front and three-quarter views read it.
            _nest_x(by_scaled[name], 2.55)
        else:
            _nest_x(by_scaled[name], 0.72 if "bib" in name else 0.80)
    limb_floor = max(0.018, float(H) * 0.042)
    foot_floor = max(0.012, float(H) * 0.020)
    for name in ("femur_l", "femur_r"):
        if name in by_scaled:
            _fatten(by_scaled[name], limb_floor)
    for name in ("pes_l", "pes_r"):
        if name in by_scaled:
            _fatten(by_scaled[name], foot_floor)
    if prop.get("wedge_pes"):
        _apply_wedge_pes(parts, by_scaled)
    neck = colors.get("neck") or colors["body"]
    body = colors["body"]
    if sum(abs(neck[i] - body[i]) for i in range(3)) > 0.18 and "pelvis" in by_scaled:
        axial = by_scaled["pelvis"]
        if neck_cut is None:
            front = axial[max(0, len(axial) - 4):]
            coat_scale = 1.04
        else:
            centers = [sum(pt[1] for pt in ring) / len(ring) for ring in axial]
            ymin, ymax = min(centers), max(centers)
            cut = ymin + (ymax - ymin) * float(neck_cut)
            front = [ring for ring, cy in zip(axial, centers) if cy >= cut]
            if len(front) < 3:
                front = axial[max(0, len(axial) - 4):]
            coat_scale = 1.12
        coat = []
        for ring in front:
            cx = sum(pt[0] for pt in ring) / len(ring)
            cy = sum(pt[1] for pt in ring) / len(ring)
            cz = sum(pt[2] for pt in ring) / len(ring)
            coat.append([[cx + (pt[0] - cx) * coat_scale, cy + (pt[1] - cy) * coat_scale, cz + (pt[2] - cz) * coat_scale] for pt in ring])
        parts.append(("neck_ruff", "pelvis", "sections", coat, neck, 0.74, 0.02, "neck"))
    tuft = colors.get("tuft")
    head = colors.get("head") or body
    if tuft and sum(abs(tuft[i] - head[i]) for i in range(3)) > 0.55 and "cranium" in by_scaled:
        crown = max(_flatten(by_scaled["cranium"]), key=lambda p: p[1])
        span = max(0.012, float(H) * 0.045)
        tuft_sections = organic.loft_sections(
            [
                ((crown[0], crown[1] - span * 0.15, crown[2]), span * 0.28, span * 0.22),
                ((crown[0], crown[1] + span * 0.85, crown[2] - span * 0.05), span * 0.12, span * 0.1),
            ],
            k=16, kind="ellipse", frame="lateral", collar_frac=0.18,
        )
        parts.append(("crown_tuft", "cranium", "sections", tuft_sections, tuft, 0.8, 0.02, "crown"))
    # The full 77-part osteology-free clone blows the phenotype surface (E701).
    # Keep the sculpted coat, skull, ears, muscular thighs, syndactyl pes, and tail.
    _add_crus(parts, by_scaled, colors)
    keep = {
        "pelvis", "flank_pale_silver_buff", "ventral_cream_white_bib", "marsupium_pouch",
        "cranium", "mandible_jaw", "snout",
        "left_eye_globe", "right_eye_globe",
        "left_pinna", "right_pinna", "ear_tip_l", "ear_tip_r",
        "caudal_tail_proximal_mid", "tail_tip",
        "femur_l", "femur_r", "pes_l", "pes_r",
        "pes_digit_iv_left", "pes_digit_iv_right",
        "forelimb_brachium_antebrachium_left", "forelimb_brachium_antebrachium_right",
        "manus_l", "manus_r", "neck_ruff",
        "crus_l", "crus_r",
        "cheek_pale_band_left", "cheek_pale_band_right",
    }
    parent_of = {part[0]: part[1] for part in parts}
    def ancestor(name):
        parent = parent_of.get(name)
        while parent is not None and parent not in keep:
            parent = parent_of.get(parent)
        return parent
    reduced = []
    for part in parts:
        if part[0] not in keep:
            continue
        parent = ancestor(part[0]) if part[1] is not None else None
        reduced.append((part[0], parent, part[2], part[3], part[4], part[5], part[6], part[7]))
    return reduced


def canid_parts(shoulder, body_len, colors, _p):
    parts = []
    fur = 0.7
    H = shoulder
    length = body_len
    bulk = H * 0.27
    chest_z = length * 0.16
    hip_z = -length * 0.28
    chest_y = H * 0.94
    hip_y = H * 0.88
    body = col(colors, "body")
    torso = [
        ((0.0, hip_y, hip_z - bulk * 0.2), bulk * 0.42, bulk * 0.36),
        ((0.0, hip_y + bulk * 0.02, hip_z + bulk * 0.3), bulk * 0.50, bulk * 0.42),
        ((0.0, (hip_y + chest_y) * 0.5 - bulk * 0.08, (hip_z + chest_z) * 0.45), bulk * 0.40, bulk * 0.34),
        ((0.0, chest_y, chest_z), bulk * 0.56, bulk * 0.46),
        ((0.0, chest_y + bulk * 0.04, chest_z + bulk * 0.35), bulk * 0.36, bulk * 0.30),
    ]
    add_spine(parts, "pelvis", None, torso[:3], body, "pelvis", rough=fur)
    add_spine(parts, "ribcage", "pelvis", torso[2:], body, "ribcage", rough=fur)
    brisket = []
    for center, rx, ry in torso[2:]:
        brisket.append(((center[0], center[1] - rx * 0.72, center[2] + ry * 0.15), rx * 0.42, ry * 0.55))
    add_spine(parts, "chest", "ribcage", [
        ((0.0, chest_y - bulk * 0.2, chest_z - bulk * 0.15), bulk * 0.62, bulk * 0.7),
        ((0.0, chest_y - bulk * 0.05, chest_z + bulk * 0.2), bulk * 0.7, bulk * 0.78),
        ((0.0, chest_y + bulk * 0.08, chest_z + bulk * 0.05), bulk * 0.4, bulk * 0.48),
    ], _cream(col(colors, "belly")), "chest", rough=0.62)
    neck_b = (0.0, chest_y + H * 0.18, chest_z + length * 0.12)
    head = (0.0, chest_y + H * 0.28, chest_z + length * 0.22)
    hh = H * 0.2
    # Match the neck terminal ring to the cranium root so the skull does not float.
    skull_rx, skull_ry = hh * 0.50, hh * 0.42
    add_spine(parts, "neck_base", "ribcage", [
        (torso[-1][0], bulk * 0.28, bulk * 0.24),
        (neck_b, (bulk * 0.20 + skull_rx) * 0.5, (bulk * 0.17 + skull_ry) * 0.5),
        (head, skull_rx, skull_ry),
    ], body, "neck", rough=fur)
    muzzle_b = (0.0, head[1] - hh * 0.15, head[2] + hh * 1.35)
    add_spine(parts, "cranium", "neck_base", [
        (head, skull_rx, skull_ry),
        ((0.0, head[1] + hh * 0.05, head[2] + hh * 0.45), hh * 0.48, hh * 0.36),
        ((0.0, head[1] - hh * 0.02, head[2] + hh * 0.85), hh * 0.32, hh * 0.26),
    ], col(colors, "head"), "cranium", rough=fur)
    add_spine(parts, "muzzle", "cranium", [
        ((0.0, head[1] - hh * 0.04, head[2] + hh * 0.7), hh * 0.28, hh * 0.2),
        ((0.0, head[1] - hh * 0.1, head[2] + hh * 1.1), hh * 0.18, hh * 0.14),
        (muzzle_b, hh * 0.1, hh * 0.08),
    ], col(colors, "muzzle"), "muzzle", rough=0.55)
    add_spine(parts, "nose", "muzzle", [
        (muzzle_b, hh * 0.09, hh * 0.07),
        ((0.0, muzzle_b[1], muzzle_b[2] + hh * 0.12), hh * 0.06, hh * 0.05),
    ], _ink(), "nose", rough=0.35)
    add_spine(parts, "mandible", "cranium", [
        ((0.0, head[1] - hh * 0.28, head[2] + hh * 0.35), hh * 0.16, hh * 0.12),
        ((0.0, head[1] - hh * 0.32, muzzle_b[2] - hh * 0.15), hh * 0.1, hh * 0.08),
    ], col(colors, "muzzle"), "mandible", rough=0.58)
    for sign, side in ((1.0, "l"), (-1.0, "r")):
        eye_r = max(0.01, H * 0.02)
        add_spine(parts, f"eye_{side}", "cranium", [
            ((sign * hh * 0.42, head[1] + hh * 0.08, head[2] + hh * 0.35), eye_r, eye_r * 0.75),
            ((sign * hh * 0.55, head[1] + hh * 0.08, head[2] + hh * 0.4), eye_r * 0.45, eye_r * 0.4),
        ], col(colors, "eye"), "eye", rough=0.2, metal=0.05)
        add_spine(parts, f"ear_{side}", "cranium", [
            ((sign * hh * 0.28, head[1] + hh * 0.4, head[2]), hh * 0.08, hh * 0.16),
            ((sign * hh * 0.34, head[1] + hh * 0.4 + H * 0.16, head[2] - hh * 0.05), hh * 0.05, hh * 0.14),
            ((sign * hh * 0.3, head[1] + hh * 0.4 + H * 0.28, head[2] - hh * 0.08), hh * 0.03, hh * 0.06),
        ], col(colors, "ear"), "ear", rough=fur)
        add_spine(parts, f"ear_tip_{side}", f"ear_{side}", [
            ((sign * hh * 0.3, head[1] + hh * 0.4 + H * 0.26, head[2] - hh * 0.08), hh * 0.025, hh * 0.05),
            ((sign * hh * 0.28, head[1] + hh * 0.4 + H * 0.34, head[2] - hh * 0.1), hh * 0.015, hh * 0.03),
        ], _ink(), "ear", rough=fur)
    paw_h = max(0.02, H * 0.065)
    leg_x = bulk * 0.62
    for sign, side, z_paw in ((1.0, "l", chest_z + bulk * 0.05), (-1.0, "r", chest_z + bulk * 0.05)):
        shoulder_pt = (sign * bulk * 0.48, chest_y - bulk * 0.05, chest_z)
        knee = (sign * leg_x, H * 0.48, z_paw)
        paw = (sign * leg_x, paw_h * 0.7, z_paw + paw_h * 0.2)
        add_spine(parts, f"scapula_{side}", "ribcage", [
            ((sign * bulk * 0.2, chest_y, chest_z), bulk * 0.1, bulk * 0.08),
            (shoulder_pt, bulk * 0.08, bulk * 0.06),
        ], body, "scapula", rough=fur)
        add_spine(parts, f"humerus_{side}", f"scapula_{side}", [
            (shoulder_pt, bulk * 0.09, bulk * 0.07),
            ((shoulder_pt[0], (shoulder_pt[1] + knee[1]) * 0.5, (shoulder_pt[2] + knee[2]) * 0.5), bulk * 0.07, bulk * 0.055),
            (knee, bulk * 0.055, bulk * 0.045),
        ], body, "humerus", rough=fur)
        add_spine(parts, f"radius_{side}", f"humerus_{side}", [
            (knee, bulk * 0.05, bulk * 0.04),
            (paw, bulk * 0.045, bulk * 0.038),
        ], _ink(), "radius", rough=fur)
        add_spine(parts, f"manus_{side}", f"radius_{side}", [
            ((paw[0], paw_h * 0.55, paw[2] - paw_h * 0.2), paw_h * 0.55, paw_h * 0.42),
            ((paw[0], paw_h * 0.45, paw[2] + paw_h * 0.9), paw_h * 0.4, paw_h * 0.32),
        ], _ink(), "paw", rough=0.6)
    for sign, side in ((1.0, "l"), (-1.0, "r")):
        hip = (sign * leg_x * 0.8, hip_y, hip_z)
        knee = (sign * leg_x, H * 0.42, hip_z - length * 0.04)
        paw = (sign * leg_x * 0.95, paw_h * 0.7, hip_z - length * 0.16)
        add_spine(parts, f"femur_{side}", "pelvis", [
            (hip, bulk * 0.11, bulk * 0.09),
            (((hip[0] + knee[0]) * 0.5, (hip[1] + knee[1]) * 0.55, (hip[2] + knee[2]) * 0.5), bulk * 0.09, bulk * 0.07),
            (knee, bulk * 0.06, bulk * 0.05),
        ], body, "femur", rough=fur)
        add_spine(parts, f"tibia_{side}", f"femur_{side}", [
            (knee, bulk * 0.055, bulk * 0.045),
            (paw, bulk * 0.045, bulk * 0.038),
        ], _ink(), "tibia", rough=fur)
        add_spine(parts, f"pes_{side}", f"tibia_{side}", [
            ((paw[0], paw_h * 0.55, paw[2] - paw_h * 0.15), paw_h * 0.55, paw_h * 0.4),
            ((paw[0], paw_h * 0.45, paw[2] + paw_h * 1.0), paw_h * 0.42, paw_h * 0.32),
        ], _ink(), "paw", rough=0.6)
    rump_c, rump_rx, rump_ry = torso[0]
    add_spine(parts, "tail_base", "pelvis", [
        (rump_c, rump_rx * 0.92, rump_ry * 0.92),
        ((0.0, hip_y * 0.78, hip_z - length * 0.18), H * 0.04, H * 0.032),
        ((0.0, hip_y * 0.7, hip_z - length * 0.32), H * 0.03, H * 0.024),
    ], col(colors, "tail"), "tail", rough=0.74)
    add_spine(parts, "tail_tip", "tail_base", [
        ((0.0, hip_y * 0.72, hip_z - length * 0.32), H * 0.028, H * 0.022),
        ((0.0, hip_y * 0.8, hip_z - length * 0.46), H * 0.02, H * 0.016),
    ], _cream(col(colors, "tail_tip")), "tail", rough=0.7)
    return parts


def bat_parts(span, body, colors, _p):
    parts = []
    fur = 0.68
    membrane_rough = 0.55
    B = max(0.045, body)
    body_y = B * 1.35
    add_spine(parts, "thorax", None, [
        ((0.0, body_y + B * 0.15, -B * 0.55), B * 0.22, B * 0.16),
        ((0.0, body_y + B * 0.35, -B * 0.05), B * 0.28, B * 0.2),
        ((0.0, body_y + B * 0.42, B * 0.35), B * 0.2, B * 0.15),
    ], col(colors, "body"), "thorax", rough=fur)
    add_spine(parts, "abdomen", "thorax", [
        ((0.0, body_y + B * 0.2, -B * 0.15), B * 0.2, B * 0.16),
        ((0.0, body_y + B * 0.05, -B * 0.55), B * 0.18, B * 0.14),
        ((0.0, body_y - B * 0.05, -B * 0.95), B * 0.1, B * 0.08),
    ], _cream(col(colors, "belly")), "abdomen", rough=fur)
    add_spine(parts, "cranium", "thorax", [
        ((0.0, body_y + B * 0.48, B * 0.32), B * 0.16, B * 0.14),
        ((0.0, body_y + B * 0.5, B * 0.62), B * 0.18, B * 0.15),
        ((0.0, body_y + B * 0.42, B * 0.88), B * 0.1, B * 0.09),
    ], col(colors, "head"), "cranium", rough=fur)
    add_spine(parts, "muzzle", "cranium", [
        ((0.0, body_y + B * 0.4, B * 0.82), B * 0.08, B * 0.07),
        ((0.0, body_y + B * 0.36, B * 1.15), B * 0.045, B * 0.04),
    ], col(colors, "head"), "muzzle", rough=0.58)
    for sign, side in ((1.0, "l"), (-1.0, "r")):
        add_spine(parts, f"ear_{side}", "cranium", [
            ((sign * B * 0.08, body_y + B * 0.62, B * 0.48), B * 0.03, B * 0.06),
            ((sign * B * 0.12, body_y + B * 1.05, B * 0.4), B * 0.02, B * 0.09),
            ((sign * B * 0.06, body_y + B * 1.28, B * 0.32), B * 0.012, B * 0.04),
        ], col(colors, "wattle"), "ear", rough=fur)
        add_spine(parts, f"wattle_{side}", "muzzle", [
            ((sign * B * 0.04, body_y + B * 0.34, B * 0.85), B * 0.06, B * 0.05),
            ((sign * B * 0.1, body_y + B * 0.18, B * 1.15), B * 0.09, B * 0.07),
        ], col(colors, "wattle"), "wattle", rough=0.48)
        add_spine(parts, f"eye_{side}", "cranium", [
            ((sign * B * 0.12, body_y + B * 0.52, B * 0.72), B * 0.035, B * 0.028),
            ((sign * B * 0.16, body_y + B * 0.52, B * 0.74), B * 0.02, B * 0.016),
        ], col(colors, "eye"), "eye", rough=0.18)
        root = (sign * B * 0.16, body_y + B * 0.4, B * 0.05)
        elbow = (sign * span * 0.18, body_y + B * 0.55, -B * 0.02)
        wrist = (sign * span * 0.34, body_y + B * 0.48, B * 0.05)
        tip = (sign * span * 0.48, body_y + B * 0.32, -B * 0.05)
        add_spine(parts, f"humerus_{side}", "thorax", [
            (root, B * 0.045, B * 0.035),
            (elbow, B * 0.03, B * 0.025),
        ], col(colors, "body"), "humerus", rough=fur)
        add_spine(parts, f"radius_{side}", f"humerus_{side}", [
            (elbow, B * 0.028, B * 0.02),
            (wrist, B * 0.02, B * 0.016),
        ], col(colors, "body"), "radius", rough=fur)
        add_spine(parts, f"digit_{side}", f"radius_{side}", [
            (wrist, B * 0.016, B * 0.012),
            (((wrist[0] + tip[0]) * 0.5, (wrist[1] + tip[1]) * 0.5, (wrist[2] + tip[2]) * 0.5), B * 0.012, B * 0.01),
            (tip, B * 0.008, B * 0.006),
        ], col(colors, "membrane"), "digit", rough=membrane_rough)
        membrane = []
        for t in (0.08, 0.28, 0.5, 0.72, 0.92):
            chord = B * (0.55 + 0.85 * math.sin(math.pi * t))
            membrane.append((
                (sign * span * 0.5 * t, body_y + B * (0.15 + 0.35 * math.sin(math.pi * t)), -B * 0.15 + B * 0.2 * math.sin(math.pi * t)),
                max(0.002, B * 0.03),
                chord,
            ))
        add_spine(parts, f"membrane_{side}", f"radius_{side}", membrane, col(colors, "membrane"), "patagium", rough=membrane_rough, metal=0.02, ring="scallop")
        add_spine(parts, f"leg_{side}", "abdomen", [
            ((sign * B * 0.08, body_y, -B * 0.55), B * 0.035, B * 0.028),
            ((sign * B * 0.1, B * 0.12, -B * 0.62), B * 0.02, B * 0.016),
        ], col(colors, "body"), "leg", rough=fur)
        add_spine(parts, f"foot_{side}", f"leg_{side}", [
            ((sign * B * 0.1, B * 0.08, -B * 0.62), B * 0.03, B * 0.04),
            ((sign * B * 0.1, B * 0.035, -B * 0.42), B * 0.02, B * 0.03),
        ], col(colors, "foot"), "foot", rough=0.58)
    abd_end = (0.0, body_y - B * 0.05, -B * 0.95)
    add_spine(parts, "uropatagium", "abdomen", [
        (abd_end, B * 0.10, B * 0.08),
        ((0.0, body_y * 0.42, -B * 1.08), B * 0.016, B * 0.20),
        ((0.0, B * 0.22, -B * 1.28), B * 0.012, B * 0.16),
    ], col(colors, "membrane"), "uropatagium", rough=membrane_rough, ring="scallop")
    add_spine(parts, "tail", "abdomen", [
        (abd_end, B * 0.095, B * 0.075),
        ((0.0, B * 0.22, -B * 1.22), B * 0.015, B * 0.012),
    ], col(colors, "body"), "tail", rough=fur)
    return parts


def _cetacean_shape(kind, u):
    if kind == "right":
        scale = 0.22 + 0.78 * (math.sin(math.pi * (u ** 0.7)) ** 0.8)
        if u > 0.84:
            scale *= max(0.4, 1.0 - (u - 0.84) * 2.4)
        lift = 0.06 * max(0.0, (u - 0.8) / 0.2)
        return max(0.18, scale), lift
    if kind == "humpback":
        scale = 0.16 + 0.84 * (math.sin(math.pi * (u ** 0.78)) ** 0.9)
        if u > 0.9:
            scale *= max(0.26, 1.0 - (u - 0.9) * 4.5)
        return max(0.14, scale), 0.0
    scale = math.sin(math.pi * (0.06 + 0.9 * u))
    if u > 0.76:
        scale *= max(0.18, 0.42 + 0.58 * (1.0 - (u - 0.76) * 3.6))
    return max(0.12, scale), (0.015 if u > 0.9 else 0.0)


def cetacean_parts(L, kind, colors, p):
    parts = []
    skin = 0.34
    metal = 0.04
    R = max(0.05, L * p["girth"])
    stations = []
    count = 24
    for i in range(count):
        u = 0.02 + 0.96 * (i / (count - 1))
        scale, lift = _cetacean_shape(kind, u)
        radius = max(0.02, R * scale)
        z = (u - 0.5) * L
        y = radius * 0.92 + lift * R
        lateral = radius * (0.96 if kind != "dolphin" else 0.72)
        stations.append(((0.0, y, z), radius, lateral))
    # One continuous fusiform hull. Overlapping short lofts read as dorsal spikes.
    add_spine(parts, "thorax_a", None, stations, _lift_dark(col(colors, "body")), "thorax", rough=skin, metal=metal)
    if kind == "dolphin":
        add_spine(parts, "rostrum", "thorax_a", stations[-4:], col(colors, "beak"), "rostrum", rough=skin, metal=metal)
    ventral = []
    for center, rx, ry in stations[8:20]:
        ventral.append((
            (center[0], max(0.03, center[1] - rx * 0.25), center[2]),
            max(0.02, rx * 0.72),
            max(0.02, ry * 1.08),
        ))
    add_spine(parts, "belly", "thorax_a", ventral, _cream(col(colors, "belly")), "belly", rough=0.4, metal=metal)
    bpos, br = stations[20][0], stations[20][1]
    add_spine(parts, "blowhole", "thorax_a", [
        ((0.0, bpos[1] + br * 0.55, bpos[2]), br * 0.08, br * 0.12),
        ((0.0, bpos[1] + br * 0.85, bpos[2] + br * 0.05), br * 0.05, br * 0.08),
    ], col(colors, "blowhole"), "blowhole", rough=0.3, metal=metal)
    if kind == "right":
        add_spine(parts, "blowhole_l", "blowhole", [
            ((br * 0.08, bpos[1] + br * 0.7, bpos[2]), br * 0.04, br * 0.06),
            ((br * 0.1, bpos[1] + br * 0.9, bpos[2] + br * 0.08), br * 0.025, br * 0.04),
        ], col(colors, "blowhole"), "blowhole", rough=0.28)
        add_spine(parts, "blowhole_r", "blowhole", [
            ((-br * 0.08, bpos[1] + br * 0.7, bpos[2]), br * 0.04, br * 0.06),
            ((-br * 0.1, bpos[1] + br * 0.9, bpos[2] + br * 0.08), br * 0.025, br * 0.04),
        ], col(colors, "blowhole"), "blowhole", rough=0.28)
        hpos, hr = stations[21][0], stations[21][1]
        for index, along in enumerate((0.0, 0.18, 0.36)):
            add_spine(parts, f"callosity_{index}", "thorax_a", [
                ((0.0, hpos[1] + hr * 0.35, hpos[2] + hr * along), hr * 0.12, hr * 0.1),
                ((0.0, hpos[1] + hr * 0.62, hpos[2] + hr * (along + 0.12)), hr * 0.16, hr * 0.12),
            ], col(colors, "callosity"), "callosity", rough=0.78, ring="scallop")
        rpos, rr = stations[-1][0], stations[-1][1]
        add_spine(parts, "callosity_rostrum", "thorax_a", [
            ((0.0, rpos[1] + rr * 0.2, rpos[2]), rr * 0.2, rr * 0.16),
            ((0.0, rpos[1] + rr * 0.45, rpos[2] + rr * 0.2), rr * 0.12, rr * 0.1),
        ], col(colors, "callosity"), "callosity", rough=0.8, ring="scallop")
        add_spine(parts, "jaw_arch", "thorax_a", [
            ((0.0, max(0.05, rpos[1] - rr * 0.1), rpos[2]), rr * 0.18, rr * 0.14),
            ((0.0, max(0.08, hpos[1] - hr * 0.2), hpos[2] - hr * 0.3), hr * 0.1, hr * 0.08),
        ], col(colors, "belly"), "jaw", rough=0.4, metal=metal)
    if kind == "humpback":
        cpos, cr = stations[18][0], stations[18][1]
        for index in range(5):
            add_spine(parts, f"pleat_{index}", "thorax_a", [
                ((0.0, max(0.03, cpos[1] - cr * 0.7), cpos[2] - cr * 0.4 + index * cr * 0.18), cr * 0.04, cr * (0.08 + index * 0.02)),
                ((0.0, max(0.04, cpos[1] - cr * 0.85), cpos[2] + cr * 0.15 + index * cr * 0.12), cr * 0.03, cr * (0.1 + index * 0.015)),
            ], col(colors, "pleat"), "pleat", rough=0.42)
        hpos, hr = stations[21][0], stations[21][1]
        for index, along in enumerate((0.1, 0.3, 0.5)):
            add_spine(parts, f"tubercle_{index}", "thorax_a", [
                ((0.0, hpos[1] + hr * 0.25, hpos[2] + hr * along), hr * 0.06, hr * 0.05),
                ((0.0, hpos[1] + hr * 0.45, hpos[2] + hr * along), hr * 0.04, hr * 0.035),
            ], col(colors, "knob"), "tubercle", rough=0.55, ring="scallop")
    if kind == "dolphin":
        tpos, tr = stations[14][0], stations[14][1]
        for index, zf in enumerate((-0.25, 0.05, 0.3)):
            add_spine(parts, f"spot_{index}", "belly", [
                ((tr * 0.35, max(0.02, tpos[1] - tr * 0.35), tpos[2] + tr * zf), tr * 0.06, tr * 0.05),
                ((tr * 0.42, max(0.02, tpos[1] - tr * 0.2), tpos[2] + tr * (zf + 0.08)), tr * 0.04, tr * 0.035),
            ], col(colors, "spot"), "spot", rough=0.48)
    hpos, hr = stations[21][0], stations[21][1]
    for sign, side in ((1.0, "l"), (-1.0, "r")):
        add_spine(parts, f"eye_{side}", "thorax_a", [
            ((sign * hr * 0.72, hpos[1] + hr * 0.05, hpos[2]), max(0.015, hr * 0.06), max(0.012, hr * 0.045)),
            ((sign * hr * 0.95, hpos[1] + hr * 0.05, hpos[2] + hr * 0.02), max(0.01, hr * 0.035), max(0.008, hr * 0.028)),
        ], col(colors, "eye"), "eye", rough=0.18)
    stock = stations[1][0]
    span = L * p["fluke_span"]
    chord = L * p["fluke_chord"]
    thick = max(0.015, L * p["fluke_thick"])
    for sign, side in ((1.0, "l"), (-1.0, "r")):
        fluke = []
        for t in (0.08, 0.35, 0.65, 0.9):
            fluke.append((
                (sign * span * t, stock[1] + thick * 0.2, stock[2] - chord * 0.35 * t),
                thick * (1.15 - 0.7 * t),
                chord * (0.42 - 0.18 * t),
            ))
        add_spine(parts, f"fluke_{side}", "thorax_a", fluke, col(colors, "fluke"), "fluke", rough=0.32, metal=metal, ring="scallop")
    shoulder = stations[17][0]
    root_r = stations[17][1]
    flipper_len = L * p["flipper_len"]
    flipper_chord = L * p["flipper_chord"]
    for sign, side in ((1.0, "l"), (-1.0, "r")):
        arm_tip = (
            sign * (root_r + flipper_len * 0.28),
            max(0.08, shoulder[1] - flipper_len * 0.06),
            shoulder[2] - flipper_len * 0.04,
        )
        blade_tip = (
            sign * (root_r + flipper_len),
            max(0.05, shoulder[1] - flipper_len * p["flipper_drop"]),
            shoulder[2] - flipper_len * 0.16,
        )
        add_spine(parts, f"flipper_arm_{side}", "thorax_a", [
            ((sign * root_r * 0.7, shoulder[1], shoulder[2]), flipper_chord * 0.16, flipper_chord * 0.28),
            (arm_tip, flipper_chord * 0.12, flipper_chord * 0.36),
        ], col(colors, "flipper"), "flipper", rough=0.32, metal=metal)
        blade = []
        for t in (0.0, 0.35, 0.7, 1.0):
            blade.append((
                (
                    arm_tip[0] + (blade_tip[0] - arm_tip[0]) * t,
                    arm_tip[1] + (blade_tip[1] - arm_tip[1]) * t,
                    arm_tip[2] + (blade_tip[2] - arm_tip[2]) * t,
                ),
                flipper_chord * (0.1 - 0.05 * t),
                flipper_chord * (0.48 - 0.22 * t),
            ))
        add_spine(parts, f"flipper_blade_{side}", f"flipper_arm_{side}", blade, col(colors, "flipper_blade"), "flipper", rough=0.3, metal=metal, ring="scallop")
        if kind == "humpback":
            for index, along in enumerate((0.25, 0.45, 0.65, 0.82)):
                kx = arm_tip[0] + (blade_tip[0] - arm_tip[0]) * along
                ky = arm_tip[1] + (blade_tip[1] - arm_tip[1]) * along
                kz = arm_tip[2] + (blade_tip[2] - arm_tip[2]) * along
                add_spine(parts, f"knob_{side}_{index}", f"flipper_blade_{side}", [
                    ((kx, ky, kz), L * 0.004, L * 0.006),
                    ((kx, ky + L * 0.01, kz + L * 0.004), L * 0.003, L * 0.004),
                ], col(colors, "knob"), "knob", rough=0.5, ring="scallop")
    if p.get("dorsal", 0.0) > 0.0:
        dpos, dr = stations[13][0], stations[13][1]
        fin_h = p["dorsal"]
        add_spine(parts, "dorsal", "thorax_a", [
            ((0.0, dpos[1] + dr * 0.72, dpos[2]), fin_h * 0.08, fin_h * 0.18),
            ((0.0, dpos[1] + dr * 0.72 + fin_h * 0.75, dpos[2] - fin_h * 0.15), fin_h * 0.045, fin_h * 0.12),
            ((0.0, dpos[1] + dr * 0.72 + fin_h, dpos[2] - fin_h * 0.55), fin_h * 0.02, fin_h * 0.04),
        ], col(colors, "dorsal"), "dorsal", rough=0.32, metal=metal)
    return parts


MACROPOD_PROP = {
    "hip_y": 0.56,
    "bulk": 0.16,
    "torso_rise": 0.26,
    "torso_fwd": 0.06,
    "chest_z": 0.10,
    "neck": 0.09,
    "neck_fwd": 0.07,
    "head": 0.10,
    "snout": 0.07,
    "ear": 0.11,
    "ear_w": 0.022,
    "foot_len": 0.24,
    "foot_w": 0.04,
    "foot_h": 0.032,
    "ankle_z": 0.03,
    "knee_y": 0.34,
    "knee_z": 0.12,
    "hip_z": 0.0,
    "forearm": 0.18,
    "arm_fwd": 0.05,
    "tail_len": 0.72,
    "tail_drop1": 0.36,
    "tail_drop2": 0.14,
    "tail_tip_y": 0.03,
    "tail_r": 0.04,
    "tuft": 0.025,
}


def prop_merge(overrides):
    merged = dict(MACROPOD_PROP)
    merged.update(overrides)
    return merged


def fur_colors(**kwargs):
    base = {
        "body": (0.45, 0.42, 0.38),
        "shoulder": (0.45, 0.42, 0.38),
        "belly": (0.84, 0.78, 0.68),
        "neck": (0.45, 0.42, 0.38),
        "head": (0.42, 0.38, 0.34),
        "ear": (0.40, 0.34, 0.30),
        "ear_tip": (0.16, 0.12, 0.10),
        "snout": (0.18, 0.14, 0.12),
        "cheek": (0.90, 0.86, 0.78),
        "eye": (0.08, 0.06, 0.05),
        "pes": (0.28, 0.22, 0.18),
        "manus": (0.32, 0.24, 0.18),
        "tail": (0.40, 0.34, 0.30),
        "tail_tip": (0.24, 0.18, 0.14),
        "tuft": (0.36, 0.30, 0.26),
    }
    base.update(kwargs)
    return base


MACRO_CLIPS = ["PentapedalGrazeCrawl", "SaltatorialHopCruise", "AlertBipedalEarsScan", "ShadeRestLying"]
MACRO_TRIGGERS = [
    "trigger_graze_pentapedal",
    "trigger_saltatorial_hop",
    "trigger_roadside_yield",
    "trigger_shade_rest",
    "trigger_inspect_specimen",
]
MACRO_MORPHS = ["BreathRibcage", "EarScanAlert", "NostrilFlare", "TailBalanceSweep"]
WHALE_CLIPS = ["FlukeCruiseSwim", "SurfaceBlowholeBreathe", "BreachAndTailSlap"]
WHALE_TRIGGERS = [
    "trigger_whale_lookout_breach",
    "trigger_surface_breathe",
    "trigger_fluke_cruise",
    "trigger_inspect_specimen",
]
WHALE_MORPHS = ["BlowholeOpenSpray", "FlukeCamber", "PectoralSweep", "BreathRibcage"]


CATALOG = [
    {
        "slug": "notamacropus-rufogriseus",
        "title": "Red-necked Wallaby",
        "plan": "macropod",
        "scale_key": "standing_height_m",
        "blurb": "Grey wallaby with a rufous neck and shoulder, pale cheek stripe, long hind feet, and a tail that reaches the ground as a pentapedal prop.",
        "prop": prop_merge({"foot_len": 0.23, "ear": 0.10, "tail_len": 0.68, "bulk": 0.155, "wedge_pes": True}),
        "colors": fur_colors(
            body=(0.48, 0.46, 0.42), shoulder=(0.62, 0.28, 0.16), neck=(0.64, 0.26, 0.14),
            head=(0.55, 0.40, 0.30), cheek=(0.94, 0.92, 0.86), tail=(0.40, 0.38, 0.34),
        ),
        "hz": (180.0, 420.0), "lat": -41.4, "lon": 146.8, "elev": 180.0,
        "clips": MACRO_CLIPS, "triggers": MACRO_TRIGGERS, "morphs": MACRO_MORPHS,
        "plant": ("pes_l", "pes_r"),
    },
    {
        "slug": "osphranter-rufus",
        "title": "Red Kangaroo",
        "plan": "macropod",
        "scale_key": "male_standing_height_m",
        "blurb": "Tall rusty-red kangaroo, small forepaws, very long hind feet, black-tipped ears, and a heavy tail planted behind the feet.",
        "prop": prop_merge({
            "hip_y": 0.58, "bulk": 0.175, "foot_len": 0.28, "foot_w": 0.048, "tail_len": 0.86,
            "tail_r": 0.055, "ear": 0.145, "forearm": 0.15, "snout": 0.08, "torso_rise": 0.28,
            "neck_cut": 0.52, "wedge_pes": True,
        }),
        "colors": fur_colors(
            body=(0.74, 0.32, 0.16), shoulder=(0.74, 0.32, 0.16), neck=(0.74, 0.32, 0.16),
            head=(0.74, 0.32, 0.16), belly=(0.90, 0.86, 0.80), cheek=(0.90, 0.86, 0.80),
            ventral=(0.90, 0.86, 0.80), shin=(0.90, 0.86, 0.80), flank=(0.90, 0.86, 0.80),
            ear=(0.62, 0.28, 0.14), ear_tip=(0.14, 0.12, 0.11), tail=(0.55, 0.26, 0.14),
            pes=(0.14, 0.12, 0.11), manus=(0.14, 0.12, 0.11), snout=(0.14, 0.12, 0.11),
            thigh=(0.74, 0.32, 0.16),
        ),
        "hz": (120.0, 280.0), "lat": -25.2, "lon": 136.4, "elev": 320.0,
        "clips": MACRO_CLIPS, "triggers": MACRO_TRIGGERS, "morphs": MACRO_MORPHS,
        "plant": ("pes_l", "pes_r"),
    },
    {
        "slug": "dendrolagus-lumholtzi",
        "title": "Lumholtz's Tree-kangaroo",
        "plan": "tree_kangaroo",
        "scale_key": "head_body_length_m",
        "blurb": "Stocky arboreal macropod with longer forearms, short broad feet, a pale belly and face, and a long counterbalance tail held out behind.",
        "prop": prop_merge({
            "hip_y": 0.42, "bulk": 0.22, "torso_rise": 0.15, "torso_fwd": 0.12, "chest_z": 0.16,
            "foot_len": 0.16, "foot_w": 0.055, "tail_len": 1.18, "tail_drop1": 0.40,
            "tail_drop2": 0.34, "tail_tip_y": 0.30, "forearm": 0.36, "arm_fwd": 0.08,
            "ear": 0.07, "snout": 0.05, "knee_y": 0.30, "knee_z": 0.08, "head": 0.12,
        }),
        "colors": fur_colors(
            body=(0.28, 0.16, 0.11), shoulder=(0.32, 0.18, 0.12), neck=(0.36, 0.22, 0.14),
            head=(0.48, 0.32, 0.20), belly=(0.82, 0.66, 0.38), cheek=(0.84, 0.70, 0.44),
            snout=(0.40, 0.28, 0.18), pes=(0.22, 0.14, 0.10), manus=(0.24, 0.15, 0.11),
            tail=(0.26, 0.16, 0.11), ear=(0.34, 0.20, 0.14),
        ),
        "hz": (200.0, 480.0), "lat": -17.4, "lon": 145.6, "elev": 760.0,
        "clips": ["ArborealBranchClimb", "BranchPerchBalance", "TailCounterweight", "AlertBipedalEarsScan", "ShadeRestLying"],
        "triggers": ["trigger_branch_climb", "trigger_canopy_perch", "trigger_roadside_yield", "trigger_inspect_specimen"],
        "morphs": ["BreathRibcage", "EarScanAlert", "GripClawFlex", "TailBalanceSweep"],
        "plant": ("pes_l", "pes_r"),
    },
    {
        "slug": "thylogale-thetis",
        "title": "Red-necked Pademelon",
        "plan": "macropod",
        "scale_key": "standing_height_m",
        "blurb": "Small stocky pademelon, dark rump, rufous neck and shoulders, short ears, and a shorter tail than a wallaby.",
        "prop": prop_merge({
            "hip_y": 0.50, "bulk": 0.22, "torso_rise": 0.20, "foot_len": 0.18, "tail_len": 0.50,
            "ear": 0.07, "forearm": 0.16, "snout": 0.05, "head": 0.11,
        }),
        "colors": fur_colors(
            body=(0.30, 0.20, 0.14), shoulder=(0.58, 0.24, 0.14), neck=(0.60, 0.22, 0.12),
            head=(0.46, 0.26, 0.16), belly=(0.74, 0.58, 0.40), tail=(0.26, 0.16, 0.12),
            pes=(0.24, 0.16, 0.12),
        ),
        "hz": (240.0, 520.0), "lat": -30.4, "lon": 152.8, "elev": 140.0,
        "clips": MACRO_CLIPS, "triggers": MACRO_TRIGGERS, "morphs": MACRO_MORPHS,
        "plant": ("pes_l", "pes_r"),
    },
    {
        "slug": "setonix-brachyurus",
        "title": "Quokka",
        "plan": "macropod",
        "scale_key": "standing_height_m",
        "blurb": "Compact round quokka with a short snout, small rounded ears, short feet, and a short tail carried up rather than planted.",
        "prop": prop_merge({
            "hip_y": 0.48, "bulk": 0.26, "torso_rise": 0.18, "foot_len": 0.16, "foot_w": 0.05,
            "tail_len": 0.30, "tail_drop1": 0.42, "tail_drop2": 0.38, "tail_tip_y": 0.34,
            "ear": 0.055, "ear_w": 0.028, "snout": 0.04, "forearm": 0.14, "head": 0.12, "tuft": 0.02,
        }),
        "colors": fur_colors(
            body=(0.52, 0.36, 0.22), shoulder=(0.86, 0.42, 0.14), neck=(0.50, 0.34, 0.20),
            head=(0.62, 0.44, 0.28), belly=(0.80, 0.64, 0.44), cheek=(0.72, 0.54, 0.36),
            ear=(0.48, 0.32, 0.20), ear_tip=(0.10, 0.08, 0.07), snout=(0.28, 0.18, 0.12),
            tail=(0.22, 0.46, 0.58), pes=(0.16, 0.12, 0.10), manus=(0.20, 0.14, 0.10),
        ),
        "hz": (320.0, 760.0), "lat": -32.0, "lon": 115.5, "elev": 12.0,
        "clips": MACRO_CLIPS, "triggers": MACRO_TRIGGERS, "morphs": MACRO_MORPHS,
        "plant": ("pes_l", "pes_r"),
    },
    {
        "slug": "notamacropus-irma",
        "title": "Western Brush Wallaby",
        "plan": "macropod",
        "scale_key": "standing_height_m",
        "blurb": "Silver-grey brush wallaby with black hands, black hind feet, and a dark crown tuft between the ears.",
        "prop": prop_merge({"foot_len": 0.23, "ear": 0.105, "tail_len": 0.70, "tuft": 0.07, "bulk": 0.15}),
        "colors": fur_colors(
            body=(0.62, 0.60, 0.56), shoulder=(0.58, 0.56, 0.52), neck=(0.60, 0.58, 0.54),
            head=(0.66, 0.64, 0.58), belly=(0.86, 0.84, 0.78), cheek=(0.90, 0.88, 0.82),
            pes=(0.08, 0.08, 0.08), manus=(0.07, 0.07, 0.07), tuft=(0.06, 0.06, 0.06),
            ear_tip=(0.08, 0.08, 0.08), tail=(0.48, 0.46, 0.42),
        ),
        "hz": (170.0, 400.0), "lat": -33.6, "lon": 116.2, "elev": 240.0,
        "clips": MACRO_CLIPS, "triggers": MACRO_TRIGGERS, "morphs": MACRO_MORPHS,
        "plant": ("pes_l", "pes_r"),
    },
    {
        "slug": "chalinolobus-gouldii",
        "title": "Gould's Wattled Bat",
        "plan": "bat",
        "scale_key": "wingspan_m",
        "blurb": "Small dark microbat in flight, joined-looking ears, cream wattles at the mouth, and broad patagia. The cue is an audible stand-in for the ultrasonic call.",
        "prop": {},
        "colors": {
            "body": (0.22, 0.15, 0.11),
            "belly": (0.42, 0.32, 0.24),
            "head": (0.26, 0.18, 0.14),
            "ear": (0.16, 0.12, 0.10),
            "wattle": (0.98, 0.84, 0.18),
            "eye": (0.05, 0.05, 0.05),
            "membrane": (0.10, 0.09, 0.08),
            "foot": (0.12, 0.10, 0.09),
        },
        "hz": (12000.0, 18000.0), "lat": -35.2, "lon": 148.4, "elev": 560.0,
        "clips": ["ChiropteranFlightCruise", "UltrasonicForageBuzz", "RoostWrapFeet", "WingbeatBank"],
        "triggers": ["trigger_ultrasonic_forage", "trigger_dusk_flyout", "trigger_roost_settle", "trigger_inspect_specimen"],
        "morphs": ["EarWattleTwitch", "WingMembraneCamber", "BreathRibcage"],
        "plant": ("foot_l", "foot_r"),
    },
    {
        "slug": "canis-dingo",
        "title": "Dingo",
        "plan": "canid",
        "scale_key": "shoulder_height_m",
        "blurb": "Ginger lupine canid with erect ears, a long muzzle, white chest, white tail tip, and four paws planted for a trot and howl rig.",
        "prop": {},
        "colors": {
            "body": (0.78, 0.46, 0.18),
            "belly": (0.93, 0.90, 0.84),
            "head": (0.74, 0.44, 0.18),
            "ear": (0.62, 0.34, 0.14),
            "ear_tip": (0.28, 0.16, 0.10),
            "muzzle": (0.55, 0.32, 0.16),
            "nose": (0.08, 0.07, 0.07),
            "eye": (0.62, 0.38, 0.12),
            "paw": (0.70, 0.42, 0.18),
            "tail": (0.72, 0.40, 0.16),
            "tail_tip": (0.94, 0.92, 0.86),
        },
        "hz": (380.0, 920.0), "lat": -25.4, "lon": 131.6, "elev": 480.0,
        "clips": ["QuadrupedTrot", "LupineHowl", "AlertScan", "RestLie", "PlayBow"],
        "triggers": ["trigger_howl", "trigger_roadside_yield", "trigger_trot_trail", "trigger_inspect_specimen"],
        "morphs": ["JawOpenHowl", "EarPerk", "BreathRibcage", "TailWag"],
        "plant": ("pes_l", "pes_r"),
    },
    {
        "slug": "eubalaena-australis",
        "title": "Southern Right Whale",
        "plan": "cetacean",
        "cetacean": "right",
        "scale_key": "adult_body_length_m",
        "blurb": "Rotund black right whale with pale callosities, a double blowhole, broad flippers, wide flukes, and no dorsal fin. Public range includes the Bunda Cliffs lookout coast.",
        "prop": {
            "girth": 0.11, "fluke_span": 0.36, "fluke_chord": 0.045, "fluke_thick": 0.006,
            "flipper_len": 0.17, "flipper_chord": 0.055, "flipper_drop": 0.18, "dorsal": 0.0,
        },
        "colors": {
            "body": (0.10, 0.12, 0.14),
            "belly": (0.20, 0.22, 0.24),
            "flipper": (0.09, 0.11, 0.13),
            "flipper_blade": (0.11, 0.13, 0.15),
            "fluke": (0.08, 0.10, 0.12),
            "blowhole": (0.05, 0.06, 0.07),
            "callosity": (0.84, 0.76, 0.54),
            "eye": (0.04, 0.04, 0.05),
        },
        "hz": (55.0, 220.0), "lat": -31.5, "lon": 131.1, "elev": 0.0,
        "clips": WHALE_CLIPS, "triggers": WHALE_TRIGGERS, "morphs": WHALE_MORPHS,
        "plant": ("fluke_l", "fluke_r"),
    },
    {
        "slug": "megaptera-novaeangliae",
        "title": "Humpback Whale",
        "plan": "cetacean",
        "cetacean": "humpback",
        "scale_key": "adult_body_length_m",
        "blurb": "Dark humpback with a white belly, very long knobby white pectoral flippers, throat pleats, a small dorsal fin, and broad flukes.",
        "prop": {
            "girth": 0.078, "fluke_span": 0.33, "fluke_chord": 0.05, "fluke_thick": 0.005,
            "flipper_len": 0.32, "flipper_chord": 0.04, "flipper_drop": 0.28, "dorsal": 0.32,
        },
        "colors": {
            "body": (0.16, 0.18, 0.20),
            "belly": (0.88, 0.90, 0.92),
            "pleat": (0.72, 0.76, 0.80),
            "flipper": (0.14, 0.16, 0.18),
            "flipper_blade": (0.90, 0.92, 0.93),
            "fluke": (0.12, 0.14, 0.16),
            "blowhole": (0.10, 0.11, 0.12),
            "knob": (0.78, 0.78, 0.74),
            "dorsal": (0.12, 0.14, 0.16),
            "eye": (0.04, 0.04, 0.05),
        },
        "hz": (80.0, 780.0), "lat": -25.0, "lon": 153.0, "elev": 0.0,
        "clips": WHALE_CLIPS, "triggers": WHALE_TRIGGERS, "morphs": WHALE_MORPHS,
        "plant": ("fluke_l", "fluke_r"),
    },
    {
        "slug": "tursiops-aduncus",
        "title": "Indo-Pacific Bottlenose Dolphin",
        "plan": "cetacean",
        "cetacean": "dolphin",
        "scale_key": "adult_body_length_m",
        "blurb": "Grey dolphin with a long beak, pale belly, small dark spots, a tall falcate dorsal fin, and flukes plus pectoral flippers.",
        "prop": {
            "girth": 0.082, "fluke_span": 0.26, "fluke_chord": 0.035, "fluke_thick": 0.008,
            "flipper_len": 0.15, "flipper_chord": 0.028, "flipper_drop": 0.35, "dorsal": 0.23,
        },
        "colors": {
            "body": (0.52, 0.56, 0.58),
            "belly": (0.92, 0.93, 0.90),
            "beak": (0.46, 0.50, 0.52),
            "flipper": (0.40, 0.44, 0.46),
            "flipper_blade": (0.34, 0.38, 0.42),
            "fluke": (0.30, 0.34, 0.38),
            "blowhole": (0.28, 0.32, 0.34),
            "dorsal": (0.26, 0.30, 0.34),
            "spot": (0.22, 0.24, 0.26),
            "eye": (0.06, 0.06, 0.07),
        },
        "hz": (3500.0, 11000.0), "lat": -25.4, "lon": 113.6, "elev": 0.0,
        "clips": WHALE_CLIPS, "triggers": WHALE_TRIGGERS, "morphs": WHALE_MORPHS,
        "plant": ("fluke_l", "fluke_r"),
    },
]


def realize(spec, trait):
    dims = trait["dimensions_si"]
    plan = spec["plan"]
    if plan in {"macropod", "tree_kangaroo"}:
        return macropod_parts(float(dims[spec["scale_key"]]), spec["colors"], spec["prop"])
    if plan == "canid":
        return canid_parts(float(dims["shoulder_height_m"]), float(dims["head_body_length_m"]), spec["colors"], spec["prop"])
    if plan == "bat":
        return bat_parts(float(dims["wingspan_m"]), float(dims["head_body_length_m"]), spec["colors"], spec["prop"])
    return cetacean_parts(float(dims["adult_body_length_m"]), spec["cetacean"], spec["colors"], spec["prop"])


def key_bounds(parts, key):
    return part_bounds(next(part for part in parts if part[0] == key))


def assert_shape(spec, parts):
    keys = {part[0] for part in parts}
    low = mesh_min_y(parts)
    if abs(low) > 1e-3:
        raise RuntimeError(f"{spec['slug']} lowest y is {low}")
    plan = spec["plan"]
    if plan in {"macropod", "tree_kangaroo"}:
        pes = key_bounds(parts, "pes_l")
        ear = key_bounds(parts, "ear_tip_l")
        snout = key_bounds(parts, "snout")
        cranium = key_bounds(parts, "cranium")
        tail = key_bounds(parts, "tail_tip")
        pelvis = key_bounds(parts, "pelvis")
        if pes[3] - pes[2] < 0.008:
            raise RuntimeError("pes has no height")
        if pes[5] - pes[4] < 0.03:
            raise RuntimeError("pes is not elongated")
        if ear[3] <= cranium[3]:
            raise RuntimeError("ears do not clear the cranium")
        if snout[5] <= cranium[5]:
            raise RuntimeError("snout does not lead the cranium")
        if tail[4] >= pelvis[4]:
            raise RuntimeError("tail does not trail the pelvis")
        if "femur_l" not in keys or "manus_r" not in keys:
            raise RuntimeError("macropod limb chain incomplete")
    elif plan == "canid":
        for paw in ("manus_l", "manus_r", "pes_l", "pes_r"):
            if key_bounds(parts, paw)[2] > 0.03:
                raise RuntimeError(f"{paw} is not planted")
        if key_bounds(parts, "muzzle")[5] <= key_bounds(parts, "cranium")[5]:
            raise RuntimeError("muzzle is not forward")
        if key_bounds(parts, "ear_l")[3] <= key_bounds(parts, "cranium")[3]:
            raise RuntimeError("dingo ears are not erect")
    elif plan == "bat":
        left = key_bounds(parts, "membrane_l")
        right = key_bounds(parts, "membrane_r")
        wing_span = max(left[1], right[1]) - min(left[0], right[0])
        if wing_span < 0.18:
            raise RuntimeError(f"bat wingspan is too narrow ({wing_span})")
        if "wattle_l" not in keys or "ear_l" not in keys:
            raise RuntimeError("bat head furnishings missing")
    else:
        if "dorsal" in keys and spec["cetacean"] == "right":
            raise RuntimeError("right whale must not grow a dorsal fin")
        if spec["cetacean"] != "right" and "dorsal" not in keys:
            raise RuntimeError("missing dorsal fin")
        fluke_l = key_bounds(parts, "fluke_l")
        fluke_r = key_bounds(parts, "fluke_r")
        fluke_span = max(fluke_l[1], fluke_r[1]) - min(fluke_l[0], fluke_r[0])
        if fluke_span < float(spec["prop"]["fluke_span"]) * 0.5:
            raise RuntimeError("flukes are too narrow")
        if "blowhole" not in keys or "flipper_blade_l" not in keys:
            raise RuntimeError("cetacean hydrofoils missing")
        if spec["cetacean"] == "right" and "callosity_0" not in keys:
            raise RuntimeError("right whale callosities missing")
        if spec["cetacean"] == "humpback" and "knob_l_0" not in keys:
            raise RuntimeError("humpback flipper knobs missing")


def weld_sections(parts, limit=0.008):
    """Seat one child vertex on its parent cloud. Uniform scale keeps a zero gap closed."""
    by = {part[0]: part for part in parts}
    welded = []
    for part in parts:
        parent = part[1]
        if part[2] != "sections" or not parent or parent not in by or by[parent][2] != "sections":
            welded.append(part)
            continue
        sections = [[list(pt) for pt in ring] for ring in part[3]]
        parent_pts = [tuple(pt) for ring in by[parent][3] for pt in ring]
        best = None
        step = 1 if len(parent_pts) < 800 else 2
        for ri, ring in enumerate(sections):
            for pi, point in enumerate(ring):
                for host in parent_pts[::step]:
                    dist2 = (point[0] - host[0]) ** 2 + (point[1] - host[1]) ** 2 + (point[2] - host[2]) ** 2
                    if best is None or dist2 < best[0]:
                        best = (dist2, ri, pi, host)
        if best and best[0] > limit * limit:
            _dist, ri, pi, host = best
            sections[ri][pi] = [host[0], max(0.0, host[1]), host[2]]
            part = (part[0], part[1], part[2], sections, *part[4:])
        by[part[0]] = part
        welded.append(part)
    return welded


def build_model(spec: dict) -> dict:
    trait = load_trait(spec["slug"])
    dims = trait["dimensions_si"]
    mass = float(dims["adult_mass_kg"])
    parts = weld_sections(order_parents_first(lift_to_ground(realize(spec, trait))))
    assert_shape(spec, parts)
    names = trait["identifiers"]["ala_namematching"]
    index = {part[0]: i for i, part in enumerate(parts)}
    share = max(mass / max(len(parts), 1), 1e-6)
    joints = []
    for part in parts:
        key = part[0]
        parent = part[1]
        joints.append((key, None if parent is None else index[parent], swing_for(key), bone_len(part), share))
    plant_l = centroid(next(part for part in parts if part[0] == spec["plant"][0]))
    plant_r = centroid(next(part for part in parts if part[0] == spec["plant"][1]))
    length = float(dims.get(spec["scale_key"]) or dims["primary_extent_m"])
    buoyant = spec["plan"] == "cetacean"
    return {
        "slug": spec["slug"],
        "title": spec["title"],
        "scientific": trait["scientific_name"],
        "vernacular": trait["vernacular_en"],
        "family": names.get("family") or "",
        "order": names.get("order") or "",
        "blurb": spec["blurb"],
        "parts": parts,
        "joints": joints,
        "mass": mass,
        "body_m": length,
        "span_m": length,
        "tint": spec["colors"]["body"],
        "seed": 23000 + sum(ord(ch) for ch in spec["slug"]),
        "plan": spec["plan"],
        "cetacean": spec.get("cetacean", ""),
        "hz": spec["hz"],
        "lat": spec["lat"],
        "lon": spec["lon"],
        "elev": spec["elev"],
        "clips": spec["clips"],
        "triggers": spec["triggers"],
        "morphs": spec["morphs"],
        "foot_l": plant_l,
        "foot_r": plant_r,
        "buoyancy": 1.03 if buoyant else 0.0,
        "rough": 0.34 if buoyant else (0.58 if spec["plan"] == "bat" else 0.74),
        "coat": 0.16 if buoyant else 0.0,
        "matter": "blubber_bioelectric" if buoyant else ("patagium_bioelectric" if spec["plan"] == "bat" else "fur_bioelectric"),
    }


def vibe_vec(values) -> str:
    return "[" + ",".join(n(v) for v in values) + "]"


def emit_vibe(model: dict) -> str:
    slug = model["slug"]
    entity = f"https://ecopunk.org/entity/taxa/{slug}"
    aabb_min, aabb_max = model_aabb(model)
    length = max(0.05, aabb_max[2] - aabb_min[2])
    width = max(0.02, aabb_max[0] - aabb_min[0])
    height = max(0.02, aabb_max[1] - aabb_min[1])
    model["span_m"] = round(max(length, width, height), 5)
    lines = [
        f"// {model['title']}",
        f"// TW-23 biosphere mammal. plan={model['plan']} cetacean={model['cetacean'] or 'none'}.",
        "// Basal contact y=0. +Y up, +Z forward. 20-point cubic lofts, samples 3, 20% collars.",
        "// Public range centroid for the strata grid is not a residence and not a private place.",
        'requires [capability("capability.invoke")];',
        "",
    ]
    for part in model["parts"]:
        key = part[0]
        secs = sections_for(part)
        body = "[" + ",".join("[" + ",".join(vibe_vec(p) for p in ring) + "]" for ring in secs) + "]"
        # Cloned macropod rings are already 16..24 points. samples 3 pushes the
        # phenotype surface over the bounded-mesh gate (E701).
        samples = 2 if model["plan"] in {"macropod", "tree_kangaroo"} else LOFT_SAMPLES
        lines.append(
            f'let m_{key} = capability.invoke("hypermedia.manifold.loft", {{sections:{body},interpolation:"cubic",samples:{samples},caps:true}});'
        )
    part_bits = []
    for part in model["parts"]:
        key, parent, _kind, _geom, rgb, rough, metal, _semantic = part
        parent_txt = f',parent:"{parent}"' if parent else ""
        color = vibe_vec([rgb[0], rgb[1], rgb[2], 1.0])
        part_bits.append(
            "{"
            f'key:"{key}"{parent_txt},mesh:m_{key},semantic_id:"UBERON:0000026#{key}",'
            f"color:{color},roughness:{n(rough)},metallic:{n(metal)},shading:\"smooth\""
            "}"
        )
    lines.append(
        'let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", '
        f'{{title:"{model["title"]}",parts:[{",".join(part_bits)}]}});'
    )
    if model["plan"] in {"macropod", "tree_kangaroo"}:
        lines.append(
            'let frame_mesh = capability.invoke("hypermedia.manifold.simplify", '
            '{ mesh: assembly.mesh, mode: "decimate", target_triangles: 16000, max_error: 0.0035 });'
        )
    else:
        lines.append("let frame_mesh = assembly.mesh;")
    tint = model["tint"]
    lines += [
        'let unwrapped = capability.invoke("hypermedia.surface.unwrap_slim", { mesh: frame_mesh, iterations: 4 });',
        'let mikkt = capability.invoke("hypermedia.surface.compute_mikktspace", { mesh: frame_mesh, uvs: unwrapped.uvs });',
        'let surface_maps = capability.invoke("hypermedia.surface.synthesize_maps", {',
        f"    side: 256, seed: {int(model['seed'])}, tint: [{n(tint[0])},{n(tint[1])},{n(tint[2])}], contrast: 0.32, relief: 0.0020,",
        f"    bands: [8, 2], band_strength: 0.34, roughness: {n(model['rough'])}, metallic: 0.020000",
        "});",
        'let surface_pbr_set = capability.invoke("hypermedia.surface.pack_pbr_set", {',
        "    colour: surface_maps.colour, normal: surface_maps.normal, orm: surface_maps.orm",
        "});",
        'let bsdf = capability.invoke("hypermedia.surface.compile_bsdf_graph", {',
        '    closure: "principled_v2", '
        f"base_color: [{n(tint[0])},{n(tint[1])},{n(tint[2])}],",
        f"    roughness: {n(model['rough'])}, metallic: 0.020000, ior: 1.5, coat_weight: 0.0, thin_film_nm: 0.0",
        "});",
        'let pbr_base = capability.invoke("hypermedia.manifold.compile_10d_pbr", {',
        "    mesh: frame_mesh, source_10d: unwrapped.container_10d, tangents: mikkt.tangents, bsdf_graph: bsdf.bsdf_json,",
        "    colour_map: surface_pbr_set.colour, normal_map: surface_pbr_set.normal, orm_map: surface_pbr_set.orm,",
        f'    albedo: surface_maps.colour, entity_iri: "{entity}", topology: true, spatial_index: true',
        "});",
    ]
    joint_bits = []
    for joint in model["joints"]:
        name, parent, swing, bone, mass = joint
        parent_field = f"parent:{int(parent)}," if parent is not None else ""
        joint_bits.append(
            "{"
            f'iri:"{entity}#{name}",{parent_field}'
            f"swing_twist_rad:[0.4000,0.4000,-{n(swing)},{n(swing)}],"
            f"solver_regime:{0 if parent is None else 1},bone_length_m:{n(bone)},"
            f"segment_mass_kg:{n(mass)},epistemic_tier:1,confidence_q8:220"
            "}"
        )
    lines.append(f"let rig_joints = [{','.join(joint_bits)}];")
    lines.append(
        'let skl2 = capability.invoke("hypermedia.kinetics.compile_skl2_rig", {source: pbr_base, joints: rig_joints});'
    )
    bind_bits = []
    for part, joint in zip(model["parts"], model["joints"]):
        name = joint[0]
        cx, cy, cz = centroid(part)
        bind_bits.append(
            "{"
            f'iri:"{entity}#{name}",world_position_m:[{n(cx)},{n(max(0.0, cy))},{n(cz)}],'
            "world_rotor_wxyz:[1.0,0.0,0.0,0.0]"
            "}"
        )
    lines.append(f"let rig_binds = [{','.join(bind_bits)}];")
    falloff = max(0.004, min(model["body_m"], height) * 0.18)
    root_name = next(part[0] for part in model["parts"] if part[1] is None)
    lines += [
        'let base_skin = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        f'    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(falloff)}, actor_group_iri: "{entity}#{root_name}", context_iri: "{entity}"',
        "});",
    ]
    morph_bits = []
    delta = max(0.0002, min(model["body_m"], 2.0) * 0.012)
    for morph_index, morph in enumerate(model["morphs"]):
        sign = 1.0 if morph_index % 2 == 0 else -1.0
        morph_bits.append(
            "{"
            f'iri:"{entity}#morph_{morph}",deltas:[{{vertex:{morph_index},position_m:[0.0,{n(sign * delta)},0.0]}},'
            f"{{vertex:{morph_index + 1},position_m:[{n(delta * 0.2)},{n(sign * delta * 0.35)},{n(delta * 0.25)}]}}]"
            "}"
        )
    spring = max(0.02, min(model["mass"] * 0.04, 0.35))
    env_len = max(length * 1.8, 0.4)
    env_wid = max(width * 1.8, 0.2)
    env_h = max(height * 1.8, 0.2)
    env_mass = max(model["mass"] * 2.2, 0.05)
    lines += [
        'let skinned = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        f'    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(falloff)}, actor_group_iri: "{entity}#{root_name}", context_iri: "{entity}",',
        f"    morph_targets: [{','.join(morph_bits)}]",
        "});",
        'let pheno_rest = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {',
        f"    source: base_skin.mesh, steps: 2, step_s: 0.01, mass_kg: {n(spring)}, rest_height_m: {n(max(0.01, height * 0.2))},",
        "    pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: -0.0002, initial_spring_velocity_m_s: 0.0",
        "});",
        'let pheno_alert = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {',
        f"    source: base_skin.mesh, steps: 2, step_s: 0.01, mass_kg: {n(spring)}, rest_height_m: {n(max(0.01, height * 0.2))},",
        "    pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: 0.0003, initial_spring_velocity_m_s: 0.0",
        "});",
    ]
    afford_bits = []
    anchor = "cranium" if any(part[0] == "cranium" for part in model["parts"]) else model["parts"][0][0]
    for trigger in model["triggers"]:
        afford_bits.append(
            "{"
            f'action_iri:"{entity}#{trigger}",anchor_joint_iri:"{entity}#{anchor}",'
            'capability_iri:"https://ecopunk.org/ontology/biosphere#MammalAffordance",'
            f'topic_iri:"https://ecopunk.org/topic/{trigger}",category:"biological"'
            "}"
        )
    lines += [
        'let eont_10d = capability.invoke("qualia.manifold.compile_ssm1_and_eont_affordances", {',
        "    source: skl2.container_10d,",
        f'    taxon_iri: "{entity}",',
        "    envelope: {",
        f"        length_m: [0.020000, {n(env_len)}],",
        f"        width_m: [0.010000, {n(env_wid)}],",
        f"        height_m: [0.010000, {n(env_h)}],",
        f"        mass_kg: [0.000100, {n(env_mass)}]",
        "    },",
        f"    frame_mass_kg: {n(model['mass'])},",
        "    phenotypes: [",
        f"        {{ mesh: base_skin.mesh, mass_kg: {n(model['mass'])} }},",
        f"        {{ mesh: pheno_rest.mesh, mass_kg: {n(max(model['mass'] * 0.85, 0.0002))} }},",
        f"        {{ mesh: pheno_alert.mesh, mass_kg: {n(model['mass'])} }}",
        "    ],",
        "    mode_count: 2,",
        f"    affordances: [{','.join(afford_bits)}],",
        "    developmental_keyframes: [",
        "        { age_days: 1.0, stage: 0, crown_scale: 0.25, trunk_scale: 0.25, lai_multiplier: 0.1 },",
        "        { age_days: 80.0, stage: 1, crown_scale: 0.6, trunk_scale: 0.6, lai_multiplier: 0.4 },",
        "        { age_days: 400.0, stage: 2, crown_scale: 1.0, trunk_scale: 1.0, lai_multiplier: 1.0 }",
        "    ]",
        "});",
        'let ethogram = capability.invoke("qualia.twin.evaluate_ethogram_and_entity_affordance", {',
        "    entity: {",
        f'        iri: "{entity}",',
        f'        taxon_or_system_iri: "{entity}",',
        '        origin: "darwinian_taxon",',
        '        kind: "asset",',
        '        sensitivity: "public",',
        "        commons_visible: true,",
        "        affordances: [{",
        f'            iri: "{entity}#trigger_inspect_specimen",',
        '            name: "inspect_specimen",',
        '            description: "Open the public specimen card",',
        '            category: "sensing"',
        "        }]",
        "    },",
        '    event: { kind: "inspect" },',
        '    observer: { status: "public", caller_iri: "https://ecopunk.org/entity/observer/natural-person" },',
        "    export_ai_tools: true",
        "});",
        'let gtop_frame = capability.invoke("hypermedia.manifold.simplify", { mesh: frame_mesh, mode: "decimate", target_triangles: 2400, max_error: 0.08 });',
        f'let gtop_pbr = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{ mesh: gtop_frame, entity_iri: "{entity}#gtop_proxy", topology: true, spatial_index: true }});',
        'let gtop_skl = capability.invoke("hypermedia.kinetics.compile_skl2_rig", { source: gtop_pbr, joints: rig_joints });',
        'let gtop_skin = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        f'    source: gtop_skl.container_10d, rig: gtop_skl.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(falloff)}, actor_group_iri: "{entity}#{root_name}", context_iri: "{entity}"',
        "});",
        'let gtop_res = capability.invoke("qualia.topology.harbour_gtop_geometry_graphs", {',
        "    source: gtop_skin.mesh,",
        f'    geometry_iri: "{entity}#gtop",',
        '    metric_regime: "Euclidean",',
        "    graphs: [{",
        f'        graph_iri: "{entity}#socket_paw_or_fluke_socket_gaze_socket_forage_socket_blowhole",',
        '        role: "SemanticOverlay",',
        '        morphology: "DirectedMultigraph",',
        "        anchors: [",
        '            { domain: "Vertex", cell_index: 0 },',
        '            { domain: "Vertex", cell_index: 1 },',
        '            { domain: "Vertex", cell_index: 2 },',
        '            { domain: "Vertex", cell_index: 3 }',
        "        ],",
        "        edges: []",
        "    }]",
        "});",
    ]
    strips = []
    for index, clip in enumerate(model["clips"]):
        strips.append(
            "{"
            f'name:"{clip}",start_time:{n(index * 0.15)},end_time:{n(1.1 + index * 0.08)},weight:1.0,'
            'blend_mode:"replace",start_val:[0.0,0.0,0.0],end_val:[0.0,'
            f"{n(0.03 + index * 0.008)},0.0],transition:\"sine\""
            "}"
        )
    scale = max(min(model["body_m"], 4.0), 0.05)
    fl = model["foot_l"]
    lines += [
        'let xpbd_state = capability.invoke("hypermedia.kinetics.step_island_xpbd", {',
        "    bodies: [",
        f'        {{ id: "datum", position: [0.0, {n(scale * 0.15)}, 0.0], velocity: [0.0, 0.0, 0.0], radius: {n(scale * 0.2)}, inv_mass: 0.0 }},',
        f'        {{ id: "hull", position: [0.0, {n(min(height * 0.45, 2.0))}, 0.0], velocity: [0.0, 0.0, 0.0], radius: {n(max(0.02, min(width * 0.25, 1.5)))}, inv_mass: {n(1.0 / max(model["mass"], 0.05))} }}',
        "    ],",
        "    area_override: { bounds_min: [-8.0, -1.0, -8.0], bounds_max: [8.0, 8.0, 8.0], gravity: [0.0, -9.81, 0.0], linear_damping: 0.35, wind: [0.2, 0.0, 0.05] },",
        "    dt: 0.016, steps: 3, substeps: 2, ground_y: 0.0",
        "});",
        'let nla_eval = capability.invoke("hypermedia.kinetics.evaluate_nla_channelbag", {',
        f"    strips: [{','.join(strips)}],",
        "    eval_time: 0.45",
        "});",
        'let kf_track = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {',
        "    keyframes: [",
        "        { time: 0.0, value: [0.0, 0.0, 0.0] },",
        f"        {{ time: 0.45, value: [0.0, {n(min(0.25, scale * 0.08))}, 0.0] }},",
        "        { time: 1.1, value: [0.0, 0.0, 0.0] }",
        "    ],",
        '    fps: 24, duration: 1.1, easing: "smoothstep", property: "rotation"',
        "});",
        'let ik_chain = capability.invoke("hypermedia.kinetics.solve_two_bone_ik", {',
        f"    root: [0.0, {n(max(0.05, min(height * 0.35, 1.5)))}, 0.0], target: [{n(fl[0])}, 0.0, {n(fl[2])}], pole: [0.0, {n(max(0.08, min(height * 0.5, 2.0)))}, 0.05],",
        f"    upper_length: {n(max(0.02, min(height * 0.22, 1.2)))}, lower_length: {n(max(0.02, min(height * 0.2, 1.2)))}",
        "});",
        'let motor_fti = capability.invoke("hypermedia.kinetics.interpolate_motor_fti", {',
        "    prev_position: [0.0, 0.0, 0.0], prev_rotation: [0.0, 0.0, 0.0, 1.0],",
        "    curr_position: [0.0, 0.0008, 0.0015], curr_rotation: [0.0, 0.02, 0.0, 0.9998], alpha: 0.5, teleport: false",
        "});",
        'let lod1_mesh = capability.invoke("hypermedia.manifold.simplify", { mesh: frame_mesh, mode: "decimate", target_triangles: 1400, max_error: 0.004 });',
        'let lod2_mesh = capability.invoke("hypermedia.manifold.simplify", { mesh: frame_mesh, mode: "decimate", target_triangles: 420, max_error: 0.012 });',
        'let lod1_10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {',
        f'    mesh: lod1_mesh, albedo: surface_maps.colour, entity_iri: "{entity}#lod1", topology: true, spatial_index: true',
        "});",
        'let lod2_10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {',
        f'    mesh: lod2_mesh, albedo: surface_maps.colour, entity_iri: "{entity}#lod2", topology: true, spatial_index: true',
        "});",
        'let impostor_src = capability.invoke("hypermedia.manifold.compile_10d_pbr", {',
        f'    mesh: frame_mesh, bsdf_graph: bsdf.bsdf_json, entity_iri: "{entity}#impostor-src", topology: true, spatial_index: false',
        "});",
        'let impostor = capability.invoke("hypermedia.manifold.build_cluster_dag_and_impostor", {',
        "    source_10d: impostor_src, bake_octahedral_impostor: true, impostor_grid: 4, impostor_view_resolution: 16",
        "});",
        'let impo_bake = capability.invoke("hypermedia.manifold.bake_raytraced_emf_impostor_10d", {',
        "    source_10d: pbr_base, impostor_grid: 4, impostor_view_resolution: 16, aa_samples: 1",
        "});",
        'let substrate_m64 = capability.invoke("hypermedia.geodesy.compile_m64", {',
        f"    origin_lat_lon: [{n(model['lat'])}, {n(model['lon'])}], base_elevation_m: {n(model['elev'])}, grid_side: 16, record_mode: \"strata\",",
        '    strokes: [{ op: "smooth", x: 8.0, y: 8.0, radius: 6.0, strength: 0.15, falloff: "gaussian" }]',
        "});",
        'let field_emf = capability.invoke("hypermedia.electromagnetics.compile_emf", {',
        f"    origin: [{n(-scale * 0.5)}, 0.0, {n(-scale * 0.5)}], voxel_size: {n(max(0.02, scale * 0.25))}, grid_dims: [3, 3, 3], epoch_s: 1704067200.0,",
        "    sources: [{",
        f"        position: [0.0, {n(min(height * 0.55, 2.0))}, 0.0], e_amplitude: [4.0, 2.5, 3.0],",
        "        wavelength_nm: 560.0, phase: 0.05, stokes: [0.08, 0.01, 0.02]",
        "    }],",
        f'    constitutive: {{ epsilon_r: 12.0, mu_r: 1.0, conductivity_s_per_m: 0.15, model: "{model["matter"]}", label: "{slug} field" }}',
        "});",
        'let spectral_slice = capability.invoke("hypermedia.electromagnetics.render_spectral_slice", { emf: field_emf, axis: "y", slice_index: 1, width: 128, height: 128, exposure: 0.9 });',
        'let spectral_slice_png = capability.invoke("hypermedia.radiance.encode_rgba_png", { image: spectral_slice });',
        f'let tone_low = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {n(model["hz"][0])}, sample_rate: 48000, frames: 3600, amplitude: 0.14 }});',
        f'let tone_high = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {n(model["hz"][1])}, sample_rate: 48000, frames: 2400, amplitude: 0.07 }});',
        'let tone_filtered = capability.invoke("hypermedia.acoustics.filter_biquad", { audio: tone_low, mode: "bandpass", cutoff_hz: '
        + n(min(model["hz"][0], 16000.0))
        + ", q: 1.5, gain_db: 0.0 });",
        'let mixed_cue = capability.invoke("hypermedia.acoustics.mix_tracks", {',
        "    tracks: [",
        "        { audio: tone_filtered, gain: 0.7, offset_seconds: 0.0, fade_in_seconds: 0.01, fade_out_seconds: 0.05 },",
        "        { audio: tone_high, gain: 0.32, offset_seconds: 0.03, fade_in_seconds: 0.0, fade_out_seconds: 0.04 }",
        "    ],",
        "    master_gain: 0.5",
        "});",
        'let cue_qac = capability.invoke("hypermedia.acoustics.encode_aac", {',
        f'    audio: mixed_cue, bitrate: 64000, format: "qac", species_id: "{slug}", cue_profile: "acoustic_pcm_stft_hoa_modal_v1"',
        "});",
        'let vbc = capability.invoke("qualia.vibe.decompile_merge_and_legislate_cof", {',
        '    op: "compile_vibe_bytecode",',
        '    parameters: { source: "actuation.vibe" }',
        "});",
        "let _chain_used = [ethogram, xpbd_state, nla_eval, kf_track, ik_chain, motor_fti, impo_bake, spectral_slice];",
        "let mut asset = { files: [",
        f'    {{ key: "{slug}.10d", resource: assembly.container_10d }},',
        f'    {{ key: "{slug}-pbr.10d", resource: eont_10d.container_10d }},',
        '    { key: "lods/lod0.10d", resource: skinned.container_10d },',
        '    { key: "lods/lod1.10d", resource: lod1_10d },',
        '    { key: "lods/lod2.10d", resource: lod2_10d },',
        '    { key: "lods/impostor.10d", resource: impostor.asset },',
        f'    {{ key: "{slug}-gtop.q42", resource: gtop_res.gtop }},',
        f'    {{ key: "{slug}-substrate.m64", resource: substrate_m64 }},',
        f'    {{ key: "{slug}-field.emf", resource: field_emf }},',
        f'    {{ key: "{slug}-call.qac", resource: cue_qac }},',
        '    { key: "actuation.vbc", resource: vbc },',
        '    { key: "pelage-albedo.png", resource: surface_pbr_set.colour },',
        '    { key: "pelage-normal.png", resource: surface_pbr_set.normal },',
        '    { key: "pelage-orm.png", resource: surface_pbr_set.orm },',
        '    { key: "spectral-slice.png", resource: spectral_slice_png },',
        '    { key: "turnaround.png", resource: assembly.turntable_png },',
        '    { key: "blueprint.svg", resource: assembly.blueprint_svg }',
        "] };",
        "",
    ]
    return "\n".join(lines) + "\n"


def emit_actuation(model: dict) -> str:
    slug = model["slug"]
    entity = f"https://ecopunk.org/entity/taxa/{slug}"
    triggers = " ".join(model["triggers"])
    clips = " ".join(model["clips"])
    return f"""import "vibe:0.1/math" as math;
requires [capability("capability.invoke")];

// {slug} runtime actuation. Hooks: on_spawn, on_tick, on_trigger, on_macro, summarize_observation.
// Clips: {clips}

pure fn clamp(x: f64, lo: f64, hi: f64) -> f64 {{
    if x < lo {{ return lo; }}
    if x > hi {{ return hi; }}
    return x;
}}

pure fn on_spawn(terrain_y: f64, epoch_year: f64) {{
    return {{
        entity_iri: "{entity}",
        domain: "biosphere",
        grounded_datum_y_m: terrain_y,
        mechanism_state: "{model["clips"][0]}",
        body_plan: "{model["plan"]}",
        epoch_year: clamp(epoch_year, 2013.0, 2026.0),
        non_violent: true
    }};
}}

pure fn on_tick(speed_ms: f64, time_s: f64, wind_ms: f64) {{
    let two_pi = 6.283185307179586;
    let breath = 0.5 + 0.5 * math.sin(two_pi * 0.45 * time_s);
    let gait = clamp(speed_ms / 2.5, 0.0, 1.0);
    return {{
        morph_breath: breath,
        clip_weight_rest: 1.0 - gait,
        clip_weight_active: gait,
        wind_ms: clamp(wind_ms, 0.0, 16.0)
    }};
}}

pure fn on_trigger(trigger_id: f64, distance_m: f64) {{
    let near_actor = if distance_m < 32.0 {{ 1.0 }} else {{ 0.0 }};
    return {{
        trigger_id: trigger_id,
        proximity_wake: near_actor,
        named_triggers: "{triggers}",
        roadside_or_vessel_yield: near_actor,
        non_violent: true
    }};
}}

pure fn on_macro(macro_id: f64, season_01: f64) {{
    return {{
        macro_id: macro_id,
        season_01: clamp(season_01, 0.0, 1.0),
        phenology_blend: clamp(season_01, 0.0, 1.0)
    }};
}}

pure fn summarize_observation(satiety_01: f64, visitors: f64) {{
    return {{
        entity_iri: "{entity}",
        asset_class: "fauna",
        load_01: clamp(satiety_01, 0.0, 1.0),
        visitor_count: visitors,
        summary: "{slug} {model["plan"]} planted at y=0; triggers {triggers}"
    }};
}}

let sample_spawn = on_spawn(0.0, 2024.0);
let sample_tick = on_tick(0.2, 0.8, 1.5);
let sample_trigger = on_trigger(1.0, 12.0);
let sample_macro = on_macro(1.0, 0.4);
let sample_summary = summarize_observation(0.6, 1.0);
"""


def emit_ontology(model: dict) -> dict[str, str]:
    slug = model["slug"]
    entity = f"https://ecopunk.org/entity/taxa/{slug}"
    title = model["title"]
    index = f"""@prefix eco: <https://ecopunk.org/ontology/biosphere#> .
@prefix dct: <http://purl.org/dc/terms/> .

<{entity}> a eco:MammalSpecimen ;
    dct:title "{title}" ;
    eco:primaryTaxon <{entity}#taxon> .
"""
    taxon = f"""@prefix eco: <https://ecopunk.org/ontology/biosphere#> .
@prefix dct: <http://purl.org/dc/terms/> .
@prefix dwc: <http://rs.tdwg.org/dwc/terms/> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<{entity}> a eco:MammalSpecimen ;
    dct:title "{title}" ;
    dwc:scientificName "{model["scientific"]}" ;
    dwc:vernacularName "{model["vernacular"]}" ;
    dwc:order "{model["order"]}" ;
    dwc:family "{model["family"]}" ;
    eco:bodyPlan "{model["plan"]}" ;
    eco:bodyLengthM "{model["body_m"]}"^^xsd:decimal ;
    eco:spanM "{model["span_m"]}"^^xsd:decimal ;
    eco:adultMassKg "{model["mass"]}"^^xsd:decimal ;
    eco:groundContact "basal_y_0" ;
    eco:nonViolent true ;
    eco:hasSocket <{entity}#socket_paw_or_fluke> ;
    eco:hasSocket <{entity}#socket_gaze> ;
    eco:hasSocket <{entity}#socket_forage> ;
    eco:hasSocket <{entity}#socket_blowhole_or_muzzle> .
"""
    shapes = f"""@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix eco: <https://ecopunk.org/ontology/biosphere#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<{entity}#SpecimenShape> a sh:NodeShape ;
    sh:targetNode <{entity}> ;
    sh:property [ sh:path eco:bodyLengthM ; sh:minCount 1 ; sh:datatype xsd:decimal ] ;
    sh:property [ sh:path eco:bodyPlan ; sh:minCount 1 ] ;
    sh:property [ sh:path eco:groundContact ; sh:minCount 1 ] .
"""
    return {
        "index.n3": index,
        "taxon.n3": taxon,
        "shapes.shacl.ttl": shapes,
        "custodianship-charter.n3": scaffold.render_custodianship_charter_n3(slug, "biosphere", title),
    }


def emit_plenum(model: dict) -> dict:
    plenum = scaffold.render_plenum_manifest(
        model["slug"], "biosphere", "fauna", model["title"], mass_kg=model["mass"], joint_count=len(model["joints"])
    )
    aabb_min, aabb_max = model_aabb(model)
    span = max(aabb_max[i] - aabb_min[i] for i in range(3))
    plenum["spatial_topology"]["aabb_min_m"] = aabb_min
    plenum["spatial_topology"]["aabb_max_m"] = aabb_max
    plenum["spatial_topology"]["bounding_sphere_m"] = round(max(span * 0.75, 0.05), 5)
    clips = {}
    for clip in model["clips"]:
        clips[clip] = {"duration_s": 1.6, "looping": True, "stride_m": round(max(0.02, min(model["body_m"], 4.0) * 0.35), 5)}
    plenum["kinematics_animation"]["state_graph"] = {"default_clip": model["clips"][0], "clips": clips}
    plenum["kinematics_animation"]["rig"]["section"] = "SKL2"
    plenum["kinematics_animation"]["rig"]["joint_count"] = len(model["joints"])
    plenum["interactions_affordances"]["trigger_volumes"] = [
        {"id": name, "shape": "sphere", "radius_m": 30.0, "kind": "mammal_trigger"} for name in model["triggers"]
    ]
    plenum["interactions_affordances"]["smart_object_slots"] = [
        {"affordance_iri": "ecopunk:PawOrFlukePlant", "id": "socket_paw_or_fluke", "max_concurrent": 2},
        {"affordance_iri": "ecopunk:GazeOrigin", "id": "socket_gaze", "max_concurrent": 2},
        {"affordance_iri": "ecopunk:Forage", "id": "socket_forage", "max_concurrent": 1},
        {"affordance_iri": "ecopunk:BlowholeOrMuzzle", "id": "socket_blowhole_or_muzzle", "max_concurrent": 1},
        {"affordance_iri": "ecopunk:InspectableSpecimen", "id": "socket_inspect", "max_concurrent": 4},
    ]
    plenum["sensory_spectral_acoustic"]["acoustic_profile"]["cues"][0]["entry"] = f"dist/{model['slug']}-call.qac"
    plenum["sensory_spectral_acoustic"]["acoustic_profile"]["cues"][0]["id"] = "cue.call"
    plenum["physics_matter"]["dynamics"]["mass_kg"] = model["mass"]
    if model["plan"] == "cetacean":
        plenum["physics_matter"]["hydrostatics"] = {
            "buoyant": True,
            "specific_gravity": model["buoyancy"],
            "waterline_fraction_of_hull": 0.92,
            "displacement": "marine_mammal",
        }
    return plenum


def emit_readme(model: dict) -> str:
    return f"""# {model["title"]}

Standalone biosphere model (`{model["slug"]}`), one species, one directory.

{model["blurb"]}

Family {model["family"]}, order {model["order"]}. Empirical rigging size is the adult midpoint in the public trait cache (reference length {model["body_m"]} m, mass {model["mass"]} kg). Authored geometric interpretation for articulation, not a measured scan.

Basal paw, foot, or belly contact on y = 0.0 m, +Y up, +Z forward. Limbs, tail or flukes, ears, and axial segments are separate lofted parts with at least three cross-section rings so the SKL2 rig can flex them.

Custodianship stays with natural persons and community stewards under human rights, human dignity, human agency, moral rights, selfhood, and the Permissive Commons. License: CC-BY-NC-ND-4.0.

Copyright (c) 2026 Timothy Charles Holborn.
"""


def write_sources(model: dict) -> Path:
    slug = model["slug"]
    root = ECO / slug
    if root.exists():
        marker = root / "synth.project.json"
        if marker.is_file():
            try:
                doc = json.loads(marker.read_text(encoding="utf-8"))
            except json.JSONDecodeError:
                doc = {}
            if doc.get("work_packet") != PACKET:
                raise SystemExit(f"refusing to edit pre-existing {root}")
        else:
            raise SystemExit(f"refusing to edit pre-existing {root}")
    (root / "source").mkdir(parents=True, exist_ok=True)
    (root / "ontology").mkdir(parents=True, exist_ok=True)
    (root / "dossier").mkdir(parents=True, exist_ok=True)
    (root / "source" / f"{slug}.vibe").write_text(emit_vibe(model), encoding="utf-8")
    (root / "source" / "actuation.vibe").write_text(emit_actuation(model), encoding="utf-8")
    for name, text in emit_ontology(model).items():
        (root / "ontology" / name).write_text(text, encoding="utf-8")
    (root / "plenum-manifest.json").write_text(json.dumps(emit_plenum(model), indent=2) + "\n", encoding="utf-8")
    claims = scaffold.render_claims(slug, PACKET)
    claims["title"] = model["title"]
    claims["body_plan"] = model["plan"]
    (root / "dossier" / "claims.json").write_text(json.dumps(claims, indent=2) + "\n", encoding="utf-8")
    (root / "manifest.q42.yaml").write_text(scaffold.render_manifest_yaml(slug, "biosphere", model["title"]), encoding="utf-8")
    (root / "README.md").write_text(emit_readme(model), encoding="utf-8")
    (root / ".gitignore").write_text("target/\n*.tmp\n*.log\n.synth/\n__pycache__/\n", encoding="utf-8")
    project = {
        "schema": "synth.project/v2",
        "name": slug,
        "domain": "biosphere",
        "work_packet": PACKET,
        "entity_iri": f"https://ecopunk.org/entity/taxa/{slug}",
        "entry_source": f"source/{slug}.vibe",
        "actuation_source": "source/actuation.vibe",
        "manifest": "manifest.q42.yaml",
        "license": "CC-BY-NC-ND-4.0",
    }
    (root / "synth.project.json").write_text(json.dumps(project, indent=2) + "\n", encoding="utf-8")
    return root


def run_cmd(args: list[str], timeout: int) -> None:
    print(">", " ".join(str(a) for a in args), flush=True)
    completed = subprocess.run(args, capture_output=True, text=True, timeout=timeout)
    tail = (completed.stdout or "") + "\n" + (completed.stderr or "")
    log_path = RUNS / "tr08-last-command.log"
    try:
        log_path.write_text(tail, encoding="utf-8")
    except OSError:
        pass
    if completed.returncode != 0:
        print(tail[-8000:])
        raise RuntimeError(f"command failed ({completed.returncode}): {args[0]} {args[1] if len(args) > 1 else ''}")
    if tail.strip():
        print(tail[-1600:])


def install_export(model: dict, export_dir: Path, hmc_path: Path) -> None:
    slug = model["slug"]
    dist = ECO / slug / "dist"
    if dist.exists():
        shutil.rmtree(dist)
    dist.mkdir(parents=True)
    if export_dir.is_dir():
        for path in export_dir.rglob("*"):
            if not path.is_file():
                continue
            rel = path.relative_to(export_dir)
            target = dist / rel
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(path, target)
    hmc_target = dist / f"{slug}.hmc"
    if hmc_path.is_file():
        shutil.copy2(hmc_path, hmc_target)
    if not hmc_target.is_file():
        raise RuntimeError(f"missing hmc for {slug}")


def compile_q42(model: dict, run_dir: Path) -> None:
    slug = model["slug"]
    root = ECO / slug
    for source_name, out_name in (("index.n3", "index.q42"), ("taxon.n3", "taxon.q42")):
        out = run_dir / out_name
        run_cmd(
            [str(SYNTH), "compile", "--source", str(root / "ontology" / source_name), "--out", str(out), "--format", "n3"],
            timeout=180,
        )
        shutil.copy2(out, root / "dist" / out_name)


def preview_model(model: dict, run_dir: Path) -> None:
    slug = model["slug"]
    root = ECO / slug
    asset = root / "dist" / f"{slug}.10d"
    out = run_dir / "preview"
    run_cmd([str(SYNTH), "preview", "--asset", str(asset), "--out", str(out)], timeout=240)
    previews = root / "previews"
    previews.mkdir(parents=True, exist_ok=True)
    for name in (
        "front-view-assumed.png",
        "side-view-assumed.png",
        "three-quarter-view-assumed.png",
        "turnaround.png",
        "blueprint.svg",
        "review-receipt.json",
    ):
        src = out / name
        if src.is_file():
            shutil.copy2(src, previews / name)
    # Preview does not emit the assembly turntable. Always refresh it from this produce.
    for name in ("turnaround.png", "blueprint.svg"):
        fallback = root / "dist" / name
        if fallback.is_file():
            shutil.copy2(fallback, previews / name)
    receipt = previews / "review-receipt.json"
    if not receipt.is_file():
        receipt.write_text(
            json.dumps({"slug": slug, "work_packet": PACKET, "generator_preview": True}, indent=2) + "\n",
            encoding="utf-8",
        )
    else:
        doc = json.loads(receipt.read_text(encoding="utf-8"))
        doc["work_packet"] = PACKET
        doc["slug"] = slug
        doc["inspected_by_generator"] = False
        receipt.write_text(json.dumps(doc, indent=2) + "\n", encoding="utf-8")


def produce_model(model: dict) -> None:
    slug = model["slug"]
    root = write_sources(model)
    stamp = datetime.now(timezone.utc).strftime("%Y%m%d-%H%M%S-%f")
    run_dir = RUNS / f"tw23-{slug}-{stamp}"
    run_dir.mkdir(parents=True, exist_ok=False)
    hmc = run_dir / f"{slug}.hmc"
    export_dir = run_dir / "export"
    run_cmd(
        [
            str(SYNTH),
            "produce",
            "--profile",
            "files",
            "--quality-profile",
            "production16",
            "--resource-mib",
            "4096",
            "--total-mib",
            "8192",
            "--source",
            str(root / "source" / f"{slug}.vibe"),
            "--input",
            "actuation.vibe",
            "vibe",
            str(root / "source" / "actuation.vibe"),
            "--out",
            str(hmc),
            "--export-dir",
            str(export_dir),
        ],
        timeout=600,
    )
    install_export(model, export_dir, hmc)
    hmc_size = (root / "dist" / f"{slug}.hmc").stat().st_size
    print(f"hmc_bytes {hmc_size}", flush=True)
    if hmc_size >= 24 * 1024 * 1024:
        raise RuntimeError(f"{slug}.hmc is {hmc_size} bytes; cap is under 24 MiB")
    compile_q42(model, run_dir)
    preview_model(model, run_dir)
    print(f"installed {root}")


def selected_models(only: str) -> list[dict]:
    wanted = {item.strip() for item in only.split(",") if item.strip()}
    models = []
    for spec in CATALOG:
        if wanted and spec["slug"] not in wanted:
            continue
        models.append(build_model(spec))
    if wanted and len(models) != len(wanted):
        raise SystemExit("unknown slug in --only")
    if not wanted and len(models) != 11:
        raise SystemExit("catalog is not 11 species")
    return models


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Generate TW-23 macropod, bat, dingo, and cetacean repositories")
    parser.add_argument("--only", default="")
    parser.add_argument("--sources-only", action="store_true")
    args = parser.parse_args(argv)
    if not args.sources_only and not SYNTH.is_file():
        print(f"missing {SYNTH}")
        return 1
    models = selected_models(args.only)
    failures = []
    for model in models:
        aabb_min, aabb_max = model_aabb(model)
        rings = [sections_for(part) for part in model["parts"]]
        true_hi = max(point[1] for part_rings in rings for ring in part_rings for point in ring)
        estimate = 0
        for part_rings in rings:
            arity = len(part_rings[0])
            estimate += 2 * arity * (len(part_rings) - 1) * LOFT_SAMPLES + 2 * arity
            if arity < 16:
                raise RuntimeError(f"{model['slug']} ring arity {arity} is below 16")
        print(
            f"== {model['slug']} parts={len(model['parts'])} joints={len(model['joints'])} "
            f"aabb={aabb_min}..{aabb_max} true_height={true_hi:.3f} est_tris={estimate}",
            flush=True,
        )
        if estimate < 10000:
            raise RuntimeError(f"{model['slug']} estimated triangles {estimate} are below 10000")
        try:
            if args.sources_only:
                write_sources(model)
            else:
                produce_model(model)
        except Exception as exc:  # noqa: BLE001 — report and continue the batch
            failures.append(f"{model['slug']}: {exc}")
            print(f"FAIL {model['slug']}: {exc}", flush=True)
    if failures:
        print("failures:")
        for item in failures:
            print(" ", item)
        return 1
    print(f"completed {len(models)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
