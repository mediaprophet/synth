#!/usr/bin/env python3
"""TW-26: ten standalone subtropical and wet-tropics flora repositories.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

One living species per directory under C:\\github\\eco-intent. The generator
stays in this folder. Produce and preview staging is create-only under
C:\\github\\synth\\target-prod\\runs. Does not commit or push.
"""
from __future__ import annotations

import argparse
import json
import math
import random
import shutil
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import hmc_v2_scaffold as scaffold  # noqa: E402
import organic_loft_kit as kit  # noqa: E402

SYNTH = Path(r"C:\github\synth\target-prod\debug\synth.exe")
RUNS = Path(r"C:\github\synth\target-prod\runs")
ECO = Path(r"C:\github\eco-intent")
PACKET = "TW-26"
TRAITS = HERE / "trait-cache"
TAU = math.tau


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


def add_box(parts, key, parent, xa, xb, ya, yb, za, zb, rgb, semantic, rough=0.55):
    x0, x1 = _span(xa, xb, 0.04)
    y0, y1 = _span(ya, yb, 0.04)
    z0, z1 = _span(za, zb, 0.04)
    parts.append(_box(key, parent, (x0, x1, y0, y1, z0, z1), rgb, rough, 0.0, semantic))


def add_tube(parts, key, parent, a, b, radius, rgb, semantic, rough=0.72):
    ax, ay, az = a
    bx, by, bz = b
    dx, dy, dz = bx - ax, by - ay, bz - az
    if dx * dx + dy * dy + dz * dz < 1e-4:
        bz = az + 0.08
    rad = max(0.02, float(radius))
    parts.append(_tube(key, parent, (ax, ay, az, bx, by, bz, rad, rad * 0.86), rgb, rough, 0.0, semantic))


def add_ribbon(parts, key, parent, a, b, width, thick, rgb, semantic, rough=0.46):
    ax, ay, az = a
    bx, by, bz = b
    dx, dy, dz = bx - ax, by - ay, bz - az
    if dx * dx + dy * dy + dz * dz < 1e-4:
        bz = az + 0.08
    hu = max(0.02, float(width) * 0.5)
    hs = max(0.012, float(thick) * 0.5)
    parts.append(_tube(key, parent, (ax, ay, az, bx, by, bz, hu, hs), rgb, rough, 0.0, semantic))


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
        taper = 1.0 - 0.12 * t
        ring = []
        for k in range(8):
            ang = TAU * k / 8.0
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


def sections_for(part) -> list:
    kind = part[2]
    geom = part[3]
    if kind == "box":
        x0, x1, y0, y1, z0, z1 = geom
        rings = []
        for i in range(3):
            y = y0 + (y1 - y0) * (i / 2.0)
            rings.append([[x0, y, z0], [x1, y, z0], [x1, y, z1], [x0, y, z1]])
        return rings
    return _tube_rings(geom)


def part_bounds(part):
    kind = part[2]
    geom = part[3]
    if kind == "ref":
        return geom[1]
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


def centroid(part):
    kind = part[2]
    geom = part[3]
    if kind in ("ref", "blade"):
        bounds = part_bounds(part)
        return (
            (bounds[0] + bounds[1]) * 0.5,
            (bounds[2] + bounds[3]) * 0.5,
            (bounds[4] + bounds[5]) * 0.5,
        )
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
    return max(0.04, math.sqrt(dx * dx + dy * dy + dz * dz) * 0.5)


def scale_part(part, scale):
    key, parent, kind, geom, rgb, rough, metal, semantic = part
    if kind == "ref":
        bounds = tuple(float(v) * scale for v in geom[1])
        return (key, parent, kind, (geom[0], bounds), rgb, rough, metal, semantic)
    if kind == "box":
        geom = tuple(float(v) * scale for v in geom)
    else:
        x0, y0, z0, x1, y1, z1, hu, hs = geom
        geom = (x0 * scale, y0 * scale, z0 * scale, x1 * scale, y1 * scale, z1 * scale, hu * scale, hs * scale)
    return (key, parent, kind, geom, rgb, rough, metal, semantic)


def fit_adult_height(parts, height):
    """Place the crown top on the trait-cache adult height. Collar stays near y=0."""
    _mins, maxs = mesh_aabb(parts)
    top = maxs[1]
    if top <= 0.2:
        raise RuntimeError("crown top is not above the collar datum")
    scale = float(height) / top
    return [scale_part(part, scale) for part in parts]


def mesh_aabb(parts):
    boxes = [part_bounds(part) for part in parts]
    mins = [min(box[i] for box in boxes) for i in (0, 2, 4)]
    maxs = [max(box[i] for box in boxes) for i in (1, 3, 5)]
    return mins, maxs


def published_aabb(parts):
    """Contact datum stays y=0 even when subterranean roots extend below it."""
    mins, maxs = mesh_aabb(parts)
    mins[1] = 0.0
    return [round(v, 5) for v in mins], [round(max(v, 0.05), 5) for v in maxs]


def polar(ang, radius, y):
    return (math.cos(ang) * radius, y, math.sin(ang) * radius)


FOLIAR = {"leaf", "licuala_fan", "pinnate_leaflet", "sword_leaf", "needle", "foliar_blade"}


def _bounds(sections):
    xs, ys, zs = [], [], []
    for ring in sections:
        for point in ring:
            xs.append(point[0])
            ys.append(point[1])
            zs.append(point[2])
    return (min(xs), max(xs), min(ys), max(ys), min(zs), max(zs))


def _union(bounds):
    return (
        min(item[0] for item in bounds),
        max(item[1] for item in bounds),
        min(item[2] for item in bounds),
        max(item[3] for item in bounds),
        min(item[4] for item in bounds),
        max(item[5] for item in bounds),
    )


def _vis(height, frac, lo, hi):
    return max(lo, min(hi, float(height) * frac))


def _tube_secs(pts, r0, r1, k=16):
    spine = []
    last = max(1, len(pts) - 1)
    for i, point in enumerate(pts):
        u = i / last
        radius = max(0.004, r0 * (1.0 - u) + r1 * u)
        if i == 0:
            radius *= 1.20
        spine.append((tuple(point), radius, radius * 0.94))
    return kit.loft_sections(spine, k=k, kind="ellipse", frame="up")


def _wide_secs(pts, thick, wide, k=16):
    spine = []
    last = max(1, len(pts) - 1)
    for i, point in enumerate(pts):
        u = i / last
        th = max(0.008, thick * (1.0 - 0.25 * u))
        wd = max(0.03, wide * (0.72 + 0.28 * math.sin(math.pi * u)))
        if i == 0:
            th *= 1.20
            wd *= 1.20
        spine.append((tuple(point), th, wd))
    return kit.loft_sections(spine, k=k, kind="ellipse", frame="up")


def _rgba(rgb):
    return kit.fmt([round(float(rgb[0]), 3), round(float(rgb[1]), 3), round(float(rgb[2]), 3), 1.0])


def _scale_secs(sections, unit):
    if unit == 1.0:
        return sections
    return [[[point[0] * unit, point[1] * unit, point[2] * unit] for point in ring] for ring in sections]


def _scale_bounds(bounds, unit):
    if unit == 1.0:
        return bounds
    return tuple(value * unit for value in bounds)


class FloraMesh:
    def __init__(self, unit=1.0):
        self.lines = []
        self.parts = []
        self.blades = 0
        self.seq = 0
        self._keys = set()
        self.unit = float(unit)
        self.sections = {}
        self.bole_samples = []
        self.bole_key = "trunk_bole"

    def _claim(self, key):
        if key in self._keys:
            raise RuntimeError("duplicate part %s" % key)
        self._keys.add(key)

    def _loft(self, prefix, sections):
        self.seq += 1
        var = "m_%s_%d" % (prefix, self.seq)
        self.lines.append(
            'let %s = capability.invoke("hypermedia.manifold.loft", {sections:%s,interpolation:"cubic",samples:2,caps:true});'
            % (var, kit.fmt(_scale_secs(sections, self.unit)))
        )
        return var

    def _clamp(self, sections):
        for ring in sections:
            for point in ring:
                if point[1] < 0.0:
                    point[1] = 0.0

    def nearest_vertex(self, key, point):
        best = None
        best_d = 1e99
        for ring in self.sections.get(key, []):
            for vertex in ring:
                dist = (vertex[0] - point[0]) ** 2 + (vertex[1] - point[1]) ** 2 + (vertex[2] - point[2]) ** 2
                if dist < best_d:
                    best_d = dist
                    best = vertex
        return best, best_d

    def bole_at(self, y):
        samples = self.bole_samples
        if not samples:
            return (0.0, y, 0.0), 0.12
        if y <= samples[0][0]:
            return samples[0][1], samples[0][2]
        if y >= samples[-1][0]:
            return samples[-1][1], samples[-1][2]
        for index in range(len(samples) - 1):
            y0, center0, radius0 = samples[index]
            y1, center1, radius1 = samples[index + 1]
            if y0 <= y <= y1:
                span = max(1e-6, y1 - y0)
                t = (y - y0) / span
                center = (center0[0] * (1.0 - t) + center1[0] * t, y, center0[2] * (1.0 - t) + center1[2] * t)
                return center, radius0 * (1.0 - t) + radius1 * t
        return samples[-1][1], samples[-1][2]

    def _pin(self, sections, parent, near, key):
        vertex, dist2 = self.nearest_vertex(parent, near)
        if vertex is None:
            raise RuntimeError("%s parent %s has no loft stations" % (key, parent))
        dist = math.sqrt(dist2)
        if dist > 1.8:
            raise RuntimeError("%s socket to %s is %.3f m" % (key, parent, dist))
        ox, oy, oz = sections[0][0]
        dx, dy, dz = ox - vertex[0], oy - vertex[1], oz - vertex[2]
        gap = math.sqrt(dx * dx + dy * dy + dz * dz)
        if gap < 1e-8:
            sections[0][0] = [vertex[0], vertex[1] + 0.0015, vertex[2]]
        else:
            scale = 0.0015 / gap
            sections[0][0] = [vertex[0] + dx * scale, vertex[1] + dy * scale, vertex[2] + dz * scale]

    def add(self, key, parent, sections, rgb, semantic, rough=0.62, near=None, pin=True):
        self._claim(key)
        if pin and parent:
            focus = near if near is not None else sections[0][0]
            self._pin(sections, parent, focus, key)
        self._clamp(sections)
        var = self._loft(key, sections)
        self.sections[key] = sections
        self.parts.append((key, parent, "ref", (var, _scale_bounds(_bounds(sections), self.unit)), tuple(rgb), rough, 0.0, semantic))
        if key == "trunk_bole" or key == self.bole_key:
            self.proxy_var = var
        if semantic in FOLIAR:
            self.blades += 1
        return key

    def add_tube(self, key, parent, pts, r0, r1, rgb, semantic, rough=0.7, k=16, near=None, pin=True):
        return self.add(
            key,
            parent,
            _tube_secs(pts, r0, r1, k),
            rgb,
            semantic,
            rough,
            near=near if near is not None else pts[0],
            pin=pin,
        )

    def add_wide(self, key, parent, pts, thick, wide, rgb, semantic, rough=0.66):
        return self.add(key, parent, _wide_secs(pts, thick, wide), rgb, semantic, rough)

    def add_group(self, key, parent, chunks, rgb, semantic, rough=0.46, blades=0):
        self._claim(key)
        bits = []
        bounds = []
        for index, secs in enumerate(chunks):
            var = self._loft("%s_%d" % (key, index), secs)
            bits.append(
                '{key:"%s_%d",mesh:%s,semantic_id:"%s#%s_%d",color:%s,roughness:%.2f,metallic:0.0,shading:"smooth"}'
                % (key, index, var, semantic, key, index, _rgba(rgb), rough)
            )
            bounds.append(_scale_bounds(_bounds(secs), self.unit))
        asm = "asm_%s_%d" % (key, self.seq)
        self.lines.append(
            'let %s = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {title:"%s",parts:[%s]});'
            % (asm, key, ",".join(bits))
        )
        self.parts.append((key, parent, "ref", ("%s.mesh" % asm, _union(bounds)), tuple(rgb), rough, 0.0, semantic))
        self.blades += int(blades)
        return key

    def add_roots(self, depth, spread, collar, rgb):
        """Buttress flares whose soles rest on y=0. Depth is the surface reach, not a buried tap."""
        del depth, rgb
        dark_root = (0.07, 0.06, 0.05)
        self.add_tube(
            "root_collar",
            None,
            [(0.0, 0.0, 0.0), (0.0, 0.16, 0.0), (0.0, 0.36, 0.0)],
            collar * 1.35,
            collar * 0.82,
            dark_root,
            "root_collar",
            0.86,
            18,
            pin=False,
        )
        reach = max(0.38, min(0.8, float(collar) * 2.8))
        for index in range(5):
            az = TAU * index / 5.0
            flare = [
                (math.cos(az) * collar * 0.32, 0.15, math.sin(az) * collar * 0.32),
                (math.cos(az) * reach * 0.5, 0.08, math.sin(az) * reach * 0.5),
                (math.cos(az) * reach, 0.045, math.sin(az) * reach),
            ]
            self.add_tube(
                "root_flare_%d" % index,
                "root_collar",
                flare,
                max(0.08, collar * 0.55),
                max(0.05, collar * 0.26),
                dark_root,
                "root_flare",
                0.9,
                16,
                near=flare[0],
            )

    def add_bole(self, parent, y0, y1, r0, r1, rgb, key="trunk_bole", bulge=0.0, lean=0.0, extra_ys=None):
        ys = [y0 + (y1 - y0) * index / 7.0 for index in range(8)]
        for y in extra_ys or []:
            if y0 - 0.03 <= y <= y1 + 0.03:
                ys.append(float(y))
        ys.sort()
        kept = []
        for y in ys:
            if not kept or abs(y - kept[-1]) > 0.012:
                kept.append(y)
        pts = []
        samples = []
        spine = []
        for y in kept:
            u = max(0.0, min(1.0, (y - y0) / max(1e-4, y1 - y0)))
            center = (lean * math.sin(math.pi * u), y, lean * 0.35 * math.sin(u * 2.4))
            radius = (r0 * (1.0 - u) + r1 * u) * (1.0 + (bulge * math.sin(math.pi * u) if bulge > 0.0 else 0.0))
            radius = max(0.02, radius)
            pts.append(center)
            samples.append((y, center, radius))
            spine.append((center, radius * (1.20 if not spine else 1.0), radius * 0.94))
        self.bole_samples = samples
        self.bole_key = key
        self.add(key, parent, kit.loft_sections(spine, k=18, kind="ellipse", frame="up"), rgb, "trunk", 0.6, near=pts[0])
        return key

    def _accent(self, key, parent, point, rgb, radius):
        radius = max(0.2, float(radius))
        secs = _tube_secs(
            [
                (point[0], point[1], point[2]),
                (point[0], point[1] + radius * 0.55, point[2]),
                (point[0], point[1] + radius * 1.15, point[2] + radius * 0.05),
            ],
            radius * 0.85,
            radius * 0.22,
            16,
        )
        self.add(key, parent, secs, rgb, "inflorescence", 0.42, near=point)

    def add_crown(self, parent, points, leaf_len, leaf_w, bark, leaf, style, pendulous, rng, scale=1.0, tag="crown"):
        anchors = []
        for point in points:
            if len(point) >= 4:
                anchors.append((point[0], point[1], point[2], point[3]))
            else:
                anchors.append((point[0], point[1], point[2], parent))
        scale = max(scale, 1.85)
        per_axis = max(2, math.ceil(360 / (3 * max(1, len(anchors)))))
        per_axis = min(8, per_axis)
        sectors = [[] for _ in range(4)]
        for point in anchors:
            ang = math.atan2(point[2], point[0]) % TAU
            sectors[int(ang / TAU * 4.0) % 4].append(point)
        protos = []
        leaf_n = 0
        for sec in range(4):
            chunks = kit.terminal_foliar_spray(
                (0.0, 0.0, 0.0),
                sec * (math.pi / 2.0) + 0.35,
                max(0.28, leaf_len * 1.25),
                leaf_len,
                leaf_w,
                per_axis * 3,
                leaf_style=style,
                pendulous=pendulous,
                rng=rng,
                k=16,
            )
            if chunks and chunks[0] and chunks[0][0]:
                chunks[0][0][0] = [0.0, 0.0, 0.0]
            leaf_n = max(0, len(chunks) - 3)
            bits = []
            for index, secs in enumerate(chunks):
                var = self._loft("%sp%d_%d" % (tag, sec, index), secs)
                color = leaf if index >= 3 else bark
                sem = "leaf" if index >= 3 else "twig"
                bits.append(
                    '{key:"%s_%d_%d",mesh:%s,semantic_id:"%s#%s_%d_%d",color:%s,roughness:%.2f,metallic:0.0,shading:"smooth"}'
                    % (tag, sec, index, var, sem, tag, sec, index, _rgba(color), 0.46 if index >= 3 else 0.68)
                )
            asm = "spray_%s_%d" % (tag, sec)
            self.lines.append(
                'let %s = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {title:"%s",parts:[%s]});'
                % (asm, asm, ",".join(bits))
            )
            protos.append("%s.mesh" % asm)
        reach = (leaf_len + leaf_w + 0.05) * self.unit
        first = True
        for sec, proto in enumerate(protos):
            items = sectors[sec]
            if not items:
                continue
            host = items[0][3]
            sock, _dist = self.nearest_vertex(host, items[0])
            placed = [[point[0] * self.unit, point[1] * self.unit, point[2] * self.unit] for point in items]
            split_n = max(1, (len(placed) * 2) // 3)
            placed_mat = list(placed[:split_n])
            placed_fl = [[placed[0][0] + 0.015, placed[0][1] + 0.02, placed[0][2] + 0.015]] + list(placed[split_n:])
            if sock is not None:
                sock_pt = [sock[0] * self.unit, sock[1] * self.unit + 0.0015, sock[2] * self.unit]
                placed_mat.append(sock_pt)
                placed_fl.append([sock_pt[0] + 0.008, sock_pt[1] + 0.008, sock_pt[2] + 0.008])
            inst = "inst_%s_%d" % (tag, sec)
            realized = "realized_%s_%d" % (tag, sec)
            self.lines.append(
                'let %s = capability.invoke("hypermedia.manifold.instance_on_points", {prototype:%s,points:%s,scale:%.3f});'
                % (inst, proto, kit.fmt(placed_mat), scale)
            )
            self.lines.append(
                'let %s = capability.invoke("hypermedia.manifold.realize_instances", {instances:%s});' % (realized, inst)
            )
            boxes = [
                (point[0] - reach, point[0] + reach, point[1] - reach * 0.15, point[1] + reach, point[2] - reach, point[2] + reach)
                for point in placed_mat
            ]
            key = "leaf_0" if first else "leaf_%d" % sec
            first = False
            self._claim(key)
            self.parts.append((key, host, "ref", (realized, _union(boxes)), tuple(leaf), 0.46, 0.0, "leaf"))
            inst_f = "inst_fl_%s_%d" % (tag, sec)
            realized_f = "realized_fl_%s_%d" % (tag, sec)
            self.lines.append(
                'let %s = capability.invoke("hypermedia.manifold.instance_on_points", {prototype:%s,points:%s,scale:%.3f});'
                % (inst_f, proto, kit.fmt(placed_fl), scale * 0.92)
            )
            self.lines.append(
                'let %s = capability.invoke("hypermedia.manifold.realize_instances", {instances:%s});' % (realized_f, inst_f)
            )
            boxes_f = [
                (point[0] - reach, point[0] + reach, point[1] - reach * 0.15, point[1] + reach, point[2] - reach, point[2] + reach)
                for point in placed_fl
            ]
            fl_key = "flush_%s_%d" % (tag, sec)
            self._claim(fl_key)
            flush_rgb = (0.86, 0.26, 0.16)
            self.parts.append((fl_key, host, "ref", (realized_f, _union(boxes_f)), flush_rgb, 0.44, 0.0, "leaf_flush"))
            self.blades += len(items) * leaf_n
        if self.blades < 220 and tag == "crown":
            raise RuntimeError("crown placed %d blades" % self.blades)


def _woody_tips(fm, parent, origin_y, length, count, bark, radius, rng, pitch=0.82, droop=0.32):
    """Primary boughs start 0.5*r inside the bole. Secondaries start inside that bough."""
    points = []
    center, trunk_r = fm.bole_at(origin_y)
    for index in range(count):
        az = TAU * index / count + 0.17
        inset = max(0.02, 0.5 * trunk_r)
        start = (center[0] + math.cos(az) * inset, origin_y, center[2] + math.sin(az) * inset)
        bough = kit.grow_arc(start, az, length, 4, pitch0=pitch, droop=droop, wobble=0.05, rng=rng)
        bough_key = "bough_%d" % index
        socket_r = max(0.035, trunk_r * 0.55)
        fm.add_tube(
            bough_key,
            parent,
            bough,
            socket_r,
            max(0.015, radius * 0.18),
            bark,
            "bough",
            0.64,
            16,
            near=start,
        )
        points.append((bough[-1][0], bough[-1][1], bough[-1][2], bough_key))
        for side, sign in enumerate((-1.0, 1.0)):
            host = bough[min(2, len(bough) - 1)]
            prev = bough[max(0, min(2, len(bough) - 1) - 1)]
            dx, dy, dz = prev[0] - host[0], prev[1] - host[1], prev[2] - host[2]
            dlen = math.sqrt(dx * dx + dy * dy + dz * dz) or 1.0
            host_r = max(0.02, socket_r * 0.55)
            back = min(0.45 * dlen, host_r) / dlen
            limb_start = (host[0] + dx * back, host[1] + dy * back, host[2] + dz * back)
            limb = kit.grow_arc(
                limb_start,
                az + sign * 0.68,
                length * 0.52,
                3,
                pitch0=pitch + 0.25,
                droop=droop + 0.22,
                rng=rng,
            )
            limb_key = "limb_%d_%d" % (index, side)
            limb_r = max(0.016, min(host_r * 0.42, radius * 0.35))
            fm.add_tube(
                limb_key,
                bough_key,
                limb,
                limb_r,
                max(0.01, limb_r * 0.4),
                bark,
                "bough",
                0.64,
                16,
                near=host,
            )
            points.append((limb[-1][0], limb[-1][1], limb[-1][2], limb_key))
    return points


def flora_kurrajong(fm, h, rng):
    root = (0.38, 0.26, 0.16)
    bark = (0.76, 0.73, 0.66)
    leaf = (0.16, 0.48, 0.16)
    fm.add_roots(_vis(h, 0.2, 1.2, 3.2), _vis(h, 0.28, 1.6, 4.5), _vis(h, 0.028, 0.16, 0.42), root)
    attach = h * 0.56
    fm.add_bole(
        "root_collar",
        0.05,
        h * 0.6,
        _vis(h, 0.02, 0.16, 0.38),
        _vis(h, 0.012, 0.08, 0.2),
        bark,
        bulge=0.9,
        extra_ys=[attach],
    )
    tips = _woody_tips(fm, "trunk_bole", attach, _vis(h, 0.22, 1.4, 3.6), 6, bark, _vis(h, 0.014, 0.08, 0.2), rng)
    fm.add_crown("trunk_bole", tips, _vis(h, 0.04, 0.35, 0.7), _vis(h, 0.012, 0.08, 0.16), bark, leaf, "broad", False, rng)


def flora_hoop(fm, h, rng):
    root = (0.34, 0.22, 0.14)
    bark = (0.78, 0.74, 0.68)
    leaf = (0.10, 0.44, 0.14)
    fm.add_roots(_vis(h, 0.1, 1.0, 2.4), _vis(h, 0.18, 1.8, 3.8), _vis(h, 0.03, 0.28, 0.72), root)
    whorl_ys = [h * (0.38 + 0.09 * level) for level in range(6)]
    fm.add_bole(
        "root_collar",
        0.04,
        h * 0.94,
        _vis(h, 0.018, 0.22, 0.7),
        _vis(h, 0.006, 0.06, 0.16),
        bark,
        extra_ys=whorl_ys,
    )
    needles = []
    arm_len = _vis(h, 0.14, 1.6, 4.8)
    for level in range(6):
        y = whorl_ys[level]
        length = arm_len * (1.0 - 0.08 * level)
        center, trunk_r = fm.bole_at(y)
        inset = max(0.02, 0.5 * trunk_r)
        for arm in range(8):
            az = (arm + 0.35 * level) * TAU / 8.0
            origin = (center[0] + math.cos(az) * inset, y, center[2] + math.sin(az) * inset)
            branch = kit.grow_arc(origin, az, length, 3, pitch0=1.2, droop=0.12)
            key = "whorl_0_0" if level == 0 and arm == 0 else "whorl_%d_%d" % (level, arm)
            fm.add_tube(key, "trunk_bole", branch, max(0.03, trunk_r * 0.55), 0.012, (0.28, 0.20, 0.14), "araucaria_whorl", 0.55, 16, near=origin)
            for needle_i in range(6):
                naz = az + (needle_i - 2.5) * 0.28
                blade = kit.grow_arc(branch[-1], naz, max(0.85, length * 0.68), 3, pitch0=1.30, droop=0.16)
                needles.append(
                    kit.oriented_blade_sections(
                        blade,
                        kit.leaf_width("broad", max(0.16, length * 0.11)),
                        thick=0.012,
                        twist_rad=naz * 0.2,
                        k=16,
                    )
                )
    needles_mat = needles[::2]
    needles_cone = [needles[0]] + needles[1::2]
    fm.add_group("needle_crown", "whorl_0_0", needles_mat, leaf, "needle", 0.4, blades=len(needles_mat))
    fm.add_group("pollen_cone_crown", "whorl_0_0", needles_cone, (0.88, 0.56, 0.12), "pollen_cone", 0.44, blades=len(needles_cone))


def flora_beech(fm, h, rng):
    root = (0.30, 0.2, 0.12)
    bark = (0.74, 0.71, 0.65)
    moss = (0.18, 0.44, 0.20)
    leaf = (0.08, 0.38, 0.12)
    fm.add_roots(_vis(h, 0.14, 1.1, 2.8), _vis(h, 0.22, 1.8, 4.2), _vis(h, 0.03, 0.25, 0.7), root)
    attach = h * 0.48
    fm.add_bole(
        "root_collar",
        0.08,
        h * 0.72,
        _vis(h, 0.035, 0.28, 0.85),
        _vis(h, 0.012, 0.1, 0.28),
        bark,
        lean=h * 0.01,
        extra_ys=[attach],
    )
    for index in range(3):
        az = TAU * index / 3.0
        coppice = [
            (math.cos(az) * 0.7, 0.0, math.sin(az) * 0.7),
            (math.cos(az) * 0.55, h * 0.16, math.sin(az) * 0.55),
            (math.cos(az) * 0.3, h * 0.28, math.sin(az) * 0.3),
        ]
        fm.add_tube("coppice_%d" % index, "root_collar", coppice, 0.16, 0.06, moss, "coppice", 0.74, 16)
    tips = _woody_tips(fm, "trunk_bole", attach, _vis(h, 0.24, 1.8, 4.2), 6, moss, _vis(h, 0.016, 0.1, 0.24), rng, pitch=0.7, droop=0.2)
    fm.add_crown("trunk_bole", tips, _vis(h, 0.035, 0.28, 0.55), _vis(h, 0.016, 0.1, 0.18), moss, leaf, "broad", False, rng)
    fm.add_tube("crown_apex", "trunk_bole", [(0.0, h * 0.7, 0.0), (0.0, h * 0.86, 0.05)], 0.08, 0.03, bark, "trunk", 0.58, 16)


def flora_fig(fm, h, rng, curtain):
    root = (0.34, 0.24, 0.14)
    bark = (0.76, 0.73, 0.67)
    leaf = (0.10, 0.44, 0.14)
    collar = _vis(h, 0.04, 0.35, 1.1)
    fm.add_roots(_vis(h, 0.12, 1.2, 3.0), _vis(h, 0.3, 2.5, 6.0), collar, root)
    attach = h * 0.5
    curtain_ys = [h * (0.42 + 0.01 * (index % 4)) for index in range(28)]
    fm.add_bole(
        "root_collar",
        0.2,
        h * 0.58,
        collar,
        collar * 0.42,
        bark,
        bulge=0.25,
        extra_ys=[attach] + curtain_ys,
    )
    for index in range(8):
        az = TAU * index / 8.0
        plank = kit.grow_arc(
            (math.cos(az) * collar * 0.7, 0.05, math.sin(az) * collar * 0.7),
            az,
            _vis(h, 0.16, 1.6, 4.5),
            3,
            pitch0=1.35,
            droop=-0.2,
        )
        fm.add_wide(
            "buttress_%d" % index,
            "root_collar",
            plank,
            max(0.06, collar * 0.18),
            _vis(h, 0.05, 0.45, 1.4),
            bark,
            "buttress",
        )
    if curtain:
        for index in range(28):
            az = TAU * index / 28.0 + 0.05
            top_y = curtain_ys[index]
            reach = _vis(h, 0.08, 0.4, 1.6) * (0.7 + (index % 5) * 0.08)
            center, trunk_r = fm.bole_at(top_y)
            inset = max(0.02, 0.5 * trunk_r)
            top = (center[0] + math.cos(az) * inset, top_y, center[2] + math.sin(az) * inset)
            drop = top_y * 0.92
            pts = [top]
            point = top
            for step in range(1, 5):
                point = (
                    point[0] + math.cos(az) * reach * 0.08,
                    point[1] - drop / 4.0,
                    point[2] + math.sin(az) * reach * 0.08,
                )
                pts.append(point)
            fm.add_tube(
                "curtain_%d" % index,
                "trunk_bole",
                pts,
                0.045 if index % 3 else 0.07,
                0.018,
                (0.48, 0.4, 0.3),
                "aerial_root",
                0.8,
                16,
            )
    tips = _woody_tips(
        fm,
        "trunk_bole",
        attach,
        _vis(h, 0.22, 2.0, 5.5),
        8,
        bark,
        _vis(h, 0.012, 0.1, 0.28),
        rng,
        pitch=0.78,
        droop=0.28,
    )
    fm.add_crown("trunk_bole", tips, _vis(h, 0.04, 0.4, 0.9), _vis(h, 0.018, 0.12, 0.28), bark, leaf, "broad", False, rng, scale=1.05)


def flora_paperbark(fm, h, rng):
    root = (0.36, 0.26, 0.16)
    bark = (0.22, 0.17, 0.13)
    peel = (0.90, 0.88, 0.82)
    leaf = (0.14, 0.42, 0.18)
    fm.add_roots(_vis(h, 0.14, 1.0, 2.4), _vis(h, 0.2, 1.5, 3.5), _vis(h, 0.025, 0.16, 0.4), root)
    attach = h * 0.62
    peel_ys = [h * (0.18 + 0.05 * (index % 4)) for index in range(10)]
    fm.add_bole(
        "root_collar",
        0.05,
        h * 0.7,
        _vis(h, 0.022, 0.16, 0.42),
        _vis(h, 0.01, 0.08, 0.18),
        bark,
        extra_ys=[attach] + peel_ys,
    )
    peels = []
    for index in range(10):
        az = TAU * index / 10.0
        y0 = peel_ys[index]
        center, trunk_r = fm.bole_at(y0)
        inset = max(0.02, trunk_r * 0.55)
        ribbon = kit.grow_arc(
            (center[0] + math.cos(az) * inset, y0, center[2] + math.sin(az) * inset),
            az,
            h * 0.16,
            4,
            pitch0=2.15,
            droop=0.25,
            rng=rng,
        )
        peels.append(
            kit.oriented_blade_sections(ribbon, kit.leaf_width("broad", 0.09), thick=0.006, twist_rad=az, k=16)
        )
    fm.add_group("peel_0", "trunk_bole", peels, peel, "bark_peel", 0.84, blades=0)
    tips = _woody_tips(fm, "trunk_bole", attach, _vis(h, 0.18, 1.2, 3.0), 6, bark, _vis(h, 0.012, 0.06, 0.16), rng, pitch=0.95, droop=0.4)
    fm.add_crown("trunk_bole", tips, _vis(h, 0.035, 0.28, 0.55), _vis(h, 0.008, 0.04, 0.09), bark, leaf, "falcate", True, rng)


def _circular_fan(origin, az, length, blade_w, pleats, pitch):
    petiole = kit.grow_arc(origin, az, length * 0.38, 2, pitch0=pitch, droop=0.12)
    pet_secs = _tube_secs(petiole, max(0.018, length * 0.016), max(0.008, length * 0.008), 16)
    blades = []
    span = 5.5
    for index in range(pleats):
        ang = -span * 0.5 + span * (index / max(1, pleats - 1))
        blade = kit.grow_arc(petiole[-1], az + ang, length * 0.55, 2, pitch0=min(2.3, pitch + 0.35), droop=0.2)
        blades.append(
            kit.oriented_blade_sections(
                blade,
                kit.leaf_width("fan", blade_w),
                thick=max(0.004, blade_w * 0.08),
                twist_rad=ang * 0.12,
                k=16,
            )
        )
    return pet_secs, blades


def flora_licuala(fm, h, rng):
    root = (0.32, 0.22, 0.12)
    bark = (0.22, 0.16, 0.12)
    shaft = (0.12, 0.4, 0.14)
    fan = (0.08, 0.5, 0.14)
    fm.add_roots(_vis(h, 0.16, 0.6, 1.6), _vis(h, 0.14, 0.8, 2.0), 0.12, root)
    petiole_ys = [h * 0.8 + (index % 3) * 0.04 for index in range(22)]
    scar_ys = [h * (0.12 + 0.08 * index) for index in range(7)]
    shaft_r = 0.15
    fm.add_bole("root_collar", 0.04, h * 0.78, 0.13, 0.1, bark, extra_ys=scar_ys + [h * 0.70])
    shaft_ys = sorted(set([round(h * 0.70, 4), round(max(petiole_ys) + 0.06, 4)] + [round(y, 4) for y in petiole_ys]))
    fm.add_tube(
        "crownshaft",
        "trunk_bole",
        [(0.0, y, 0.0) for y in shaft_ys],
        shaft_r,
        shaft_r,
        shaft,
        "crownshaft",
        0.42,
        18,
        near=(0.0, shaft_ys[0], 0.0),
    )
    length = _vis(h, 0.42, 1.6, 2.6)
    blade_w = length * 0.22
    pleats = 10
    for index in range(22):
        az = TAU * index / 22.0
        pitch = 0.62 + 1.15 * (index / 21.0)
        y = petiole_ys[index]
        inset = max(0.02, shaft_r - 0.025)
        origin = (math.cos(az) * inset, y, math.sin(az) * inset)
        pet_secs, blades = _circular_fan(origin, az, length, blade_w, pleats, pitch)
        pet_key = "petiole_%d" % index
        fm.add(pet_key, "crownshaft", pet_secs, bark, "petiole", 0.6, near=origin)
        fm.add_group("fan_%d_0" % index, pet_key, blades, fan, "licuala_fan", 0.36, blades=len(blades))
    scar = (0.10, 0.08, 0.07)
    for index in range(7):
        y = h * (0.12 + 0.08 * index)
        ring_r = 0.145 - 0.004 * index
        fm.add_tube(
            "scar_%d" % index,
            "trunk_bole",
            [(0.0, y, 0.0), (0.0, y + max(0.035, h * 0.016), 0.0)],
            ring_r,
            ring_r,
            scar,
            "leaf_scar",
            0.72,
            16,
        )


def flora_bangalow(fm, h, rng):
    root = (0.32, 0.22, 0.14)
    bark = (0.78, 0.75, 0.69)
    shaft = (0.12, 0.46, 0.16)
    leaf = (0.08, 0.46, 0.12)
    fm.add_roots(_vis(h, 0.14, 0.8, 2.0), _vis(h, 0.12, 0.8, 2.2), 0.14, root)
    fm.add_bole("root_collar", 0.04, h * 0.86, 0.16, 0.11, bark, extra_ys=[h * 0.68])
    y_leaf = h * 0.8
    shaft_r = 0.16
    fm.add_tube(
        "crownshaft",
        "trunk_bole",
        [(0.0, h * 0.68, 0.0), (0.0, y_leaf, 0.0), (0.0, h * 0.9, 0.0)],
        shaft_r,
        shaft_r,
        shaft,
        "crownshaft",
        0.4,
        18,
        near=(0.0, h * 0.68, 0.0),
    )
    pinnae = []
    frond_len = _vis(h, 0.28, 2.2, 5.5)
    for index in range(16):
        az = TAU * index / 16.0
        inset = max(0.02, shaft_r - 0.025)
        rachis = kit.grow_arc(
            (math.cos(az) * inset, y_leaf, math.sin(az) * inset),
            az,
            frond_len,
            6,
            pitch0=0.62,
            droop=1.05,
            rng=rng,
        )
        fm.add_tube(
            "rachis_%d" % index,
            "crownshaft",
            rachis,
            0.035,
            0.012,
            shaft,
            "rachis",
            0.5,
            16,
            near=rachis[0],
        )
        for leaflet in range(8):
            u = 0.0 if index == 0 and leaflet == 0 else (leaflet + 1) / 9.0
            seg = u * (len(rachis) - 1)
            si = min(len(rachis) - 2, int(seg))
            frac = seg - si
            node = (
                rachis[si][0] * (1 - frac) + rachis[si + 1][0] * frac,
                rachis[si][1] * (1 - frac) + rachis[si + 1][1] * frac,
                rachis[si][2] * (1 - frac) + rachis[si + 1][2] * frac,
            )
            for sign in (-1.0, 1.0):
                pin = kit.grow_arc(node, az + sign * 1.15, frond_len * 0.16 * (0.55 + u), 3, pitch0=1.35, droop=0.35)
                pinnae.append(
                    kit.oriented_blade_sections(
                        pin,
                        kit.leaf_width("pinnate", max(0.04, frond_len * 0.035)),
                        thick=0.003,
                        twist_rad=sign * 0.3,
                        k=16,
                    )
                )
    pin_split = max(1, (len(pinnae) * 2) // 3)
    fm.add_group("leaf_0", "rachis_0", pinnae[:pin_split], leaf, "pinnate_leaflet", 0.36, blades=pin_split)
    fm.add_group("infructescence_flush_0", "rachis_0", [pinnae[0]] + pinnae[pin_split:], (0.86, 0.20, 0.24), "drupe_panicle_flush", 0.40, blades=len(pinnae) - pin_split)


def flora_pandanus(fm, h, rng):
    root = (0.36, 0.26, 0.14)
    bark = (0.78, 0.74, 0.66)
    prop = (0.82, 0.76, 0.62)
    leaf = (0.16, 0.50, 0.14)
    fm.add_roots(_vis(h, 0.16, 0.7, 1.8), _vis(h, 0.24, 1.2, 2.8), 0.14, root)
    skirt = h * 0.28
    az0 = 0.1
    join = (math.cos(az0) * 0.1, skirt, math.sin(az0) * 0.1)
    stilt0 = [
        (math.cos(az0) * 0.06, 0.05, math.sin(az0) * 0.06),
        (math.cos(az0) * h * 0.14, skirt * 0.48, math.sin(az0) * h * 0.14),
        join,
    ]
    fm.add_tube("prop_0", "root_collar", stilt0, 0.1, 0.06, prop, "prop_root", 0.76, 16, near=stilt0[0])
    fm.add_bole("prop_0", skirt * 0.92, h * 0.62, 0.16, 0.1, bark, extra_ys=[h * 0.46, skirt])
    for index in range(1, 8):
        az = TAU * index / 8.0 + 0.1
        center, trunk_r = fm.bole_at(skirt)
        inset = max(0.02, 0.5 * trunk_r)
        start = (center[0] + math.cos(az) * inset, skirt, center[2] + math.sin(az) * inset)
        foot = (math.cos(az) * h * 0.28, 0.02, math.sin(az) * h * 0.28)
        mid = (math.cos(az) * h * 0.16, skirt * 0.45, math.sin(az) * h * 0.16)
        fm.add_tube("prop_%d" % index, "trunk_bole", [start, mid, foot], 0.1, 0.05, prop, "prop_root", 0.76, 16, near=start)
    heads = []
    for index in range(3):
        az = TAU * index / 3.0
        center, trunk_r = fm.bole_at(h * 0.46)
        inset = max(0.02, 0.5 * trunk_r)
        origin = (center[0] + math.cos(az) * inset, h * 0.46, center[2] + math.sin(az) * inset)
        primary = kit.grow_arc(origin, az, h * 0.22, 3, pitch0=0.7, droop=0.15)
        fm.add_tube("fork_%d" % index, "trunk_bole", primary, 0.09, 0.05, bark, "bough", 0.62, 16, near=origin)
        for side, sign in enumerate((-0.7, 0.7)):
            host = primary[-1]
            prev = primary[-2]
            dx, dy, dz = prev[0] - host[0], prev[1] - host[1], prev[2] - host[2]
            dlen = math.sqrt(dx * dx + dy * dy + dz * dz) or 1.0
            back = min(0.02, 0.35 * dlen) / dlen
            limb_start = (host[0] + dx * back, host[1] + dy * back, host[2] + dz * back)
            secondary = kit.grow_arc(limb_start, az + sign, h * 0.16, 3, pitch0=0.85, droop=0.2)
            fm.add_tube(
                "fork_%d_%d" % (index, side),
                "fork_%d" % index,
                secondary,
                0.06,
                0.035,
                bark,
                "bough",
                0.62,
                16,
                near=host,
            )
            heads.append(secondary[-1])
    swords = []
    sword_len = _vis(h, 0.42, 1.3, 3.2)
    for head_i, head in enumerate(heads):
        for sword_i in range(40):
            az = sword_i * 2.39996 + head_i
            blade = kit.grow_arc(head, az, sword_len * (0.75 + (sword_i % 5) * 0.05), 4, pitch0=1.15 + (sword_i % 4) * 0.12, droop=0.55)
            swords.append(
                kit.oriented_blade_sections(
                    blade,
                    kit.leaf_width("broad", 0.07),
                    thick=0.006,
                    twist_rad=0.35,
                    k=16,
                )
            )
    sw_split = max(1, (len(swords) * 2) // 3)
    fm.add_group("sword_0", "fork_0_0", swords[:sw_split], leaf, "sword_leaf", 0.4, blades=sw_split)
    fm.add_group("phalange_syncarp_flush", "fork_0_0", [swords[0]] + swords[sw_split:], (0.90, 0.38, 0.10), "pandanus_syncarp_flush", 0.42, blades=len(swords) - sw_split)


def flora_mangrove(fm, h, rng):
    root = (0.32, 0.18, 0.12)
    bark = (0.76, 0.73, 0.67)
    stilt = (0.68, 0.24, 0.14)
    leaf = (0.08, 0.42, 0.16)
    prop_fruit = (0.78, 0.32, 0.12)
    fm.add_roots(_vis(h, 0.16, 0.7, 1.6), _vis(h, 0.2, 1.2, 2.6), 0.16, root)
    trunk_base = h * 0.24
    attach = h * 0.58
    joins = [trunk_base + h * (0.06 + 0.03 * (index % 4)) for index in range(12)]
    support = [
        (0.06, 0.04, 0.0),
        (h * 0.12, trunk_base * 0.5, 0.0),
        (0.08, trunk_base, 0.0),
    ]
    fm.add_tube("stilt_a_0", "root_collar", support, 0.08, 0.05, stilt, "stilt_root", 0.72, 16, near=support[0])
    fm.add_bole("stilt_a_0", trunk_base, h * 0.66, 0.16, 0.09, bark, extra_ys=[attach] + joins)
    for index in range(1, 12):
        az = TAU * index / 12.0
        reach = h * (0.22 + 0.03 * (index % 3))
        y_join = joins[index]
        center, trunk_r = fm.bole_at(y_join)
        inset = max(0.02, 0.5 * trunk_r)
        start = (center[0] + math.cos(az) * inset, y_join, center[2] + math.sin(az) * inset)
        mid = (math.cos(az) * reach * 0.66, y_join * 0.48, math.sin(az) * reach * 0.66)
        end = (math.cos(az) * (reach + 0.05), 0.02, math.sin(az) * (reach + 0.05))
        fm.add_tube("stilt_a_%d" % index, "trunk_bole", [start, mid], 0.07, 0.05, stilt, "stilt_root", 0.72, 16, near=start)
        fm.add_tube("stilt_b_%d" % index, "stilt_a_%d" % index, [mid, end], 0.05, 0.035, stilt, "stilt_root", 0.74, 16, near=mid)
    tips = _woody_tips(fm, "trunk_bole", attach, _vis(h, 0.18, 0.9, 2.2), 6, bark, 0.06, rng, pitch=0.9, droop=0.25)
    fm.add_crown("trunk_bole", tips, _vis(h, 0.04, 0.22, 0.45), 0.06, bark, leaf, "broad", False, rng)
    hang = []
    for index, tip in enumerate(tips[::2]):
        drop = kit.grow_arc((tip[0], tip[1], tip[2]), index, 0.42, 3, pitch0=0.15, droop=0.05, down=True)
        hang.append(_tube_secs(drop, 0.02, 0.008, 16))
    fm.add_group("propagule_0", tips[0][3], hang, prop_fruit, "fruit", 0.48, blades=0)


def _construct_flora(spec, unit):
    height = float(spec["height"])
    rng = random.Random(sum((index + 1) * ord(ch) for index, ch in enumerate(spec["slug"])))
    fm = FloraMesh(unit)
    arch = spec["arch"]
    if arch == "kurrajong":
        flora_kurrajong(fm, height, rng)
    elif arch == "hoop_pine":
        flora_hoop(fm, height, rng)
    elif arch == "antarctic_beech":
        flora_beech(fm, height, rng)
    elif arch == "moreton_bay_fig":
        flora_fig(fm, height, rng, curtain=False)
    elif arch == "curtain_fig":
        flora_fig(fm, height, rng, curtain=True)
    elif arch == "paperbark":
        flora_paperbark(fm, height, rng)
    elif arch == "licuala_fan":
        flora_licuala(fm, height, rng)
    elif arch == "bangalow_palm":
        flora_bangalow(fm, height, rng)
    elif arch == "pandanus":
        flora_pandanus(fm, height, rng)
    elif arch == "red_mangrove":
        flora_mangrove(fm, height, rng)
    else:
        raise RuntimeError("unknown arch %s" % arch)
    if fm.blades < 220:
        raise RuntimeError("%s foliar budget %d is below 220" % (spec["slug"], fm.blades))
    return fm


def build_flora(spec):
    draft = _construct_flora(spec, 1.0)
    _mins, maxs = mesh_aabb(draft.parts)
    scale = float(spec["height"]) / max(0.2, maxs[1])
    if 0.985 <= scale <= 1.015:
        return draft
    return _construct_flora(spec, scale)


CATALOG = [
    {
        "slug": "brachychiton-populneus",
        "arch": "kurrajong",
        "title": "Brachychiton populneus (Kurrajong)",
        "scientific": "Brachychiton populneus",
        "vernacular": "Kurrajong",
        "family": "Malvaceae",
        "order": "Malvales",
        "height": 15.0,
        "mass": 2400.0,
        "sway": 0.48,
        "chl": 42.0,
        "lma": 128.0,
        "leaf_profile": "sclerophyll",
        "hz": (420.0, 980.0),
        "lat": -32.25,
        "lon": 148.60,
        "elev": 280.0,
        "tint": (0.24, 0.46, 0.22),
        "blurb": "Inland bottle-trunk kurrajong with a swollen bole, sparse poplar-like foliar sprays, and a deep taproot.",
    },
    {
        "slug": "araucaria-cunninghamii",
        "arch": "hoop_pine",
        "title": "Araucaria cunninghamii (Hoop pine)",
        "scientific": "Araucaria cunninghamii",
        "vernacular": "Hoop pine",
        "family": "Araucariaceae",
        "order": "Pinales",
        "height": 40.0,
        "mass": 18000.0,
        "sway": 0.22,
        "chl": 38.0,
        "lma": 210.0,
        "leaf_profile": "sclerophyll",
        "hz": (280.0, 720.0),
        "lat": -26.88,
        "lon": 151.59,
        "elev": 720.0,
        "tint": (0.14, 0.34, 0.16),
        "blurb": "Tall conical hoop pine. Branch clothing is stacked in regular araucaria whorls that taper to a leader.",
    },
    {
        "slug": "nothofagus-moorei",
        "arch": "antarctic_beech",
        "title": "Nothofagus moorei (Antarctic beech)",
        "scientific": "Nothofagus moorei",
        "vernacular": "Antarctic beech",
        "family": "Nothofagaceae",
        "order": "Fagales",
        "height": 30.0,
        "mass": 14000.0,
        "sway": 0.28,
        "chl": 46.0,
        "lma": 118.0,
        "leaf_profile": "broadleaf",
        "hz": (260.0, 640.0),
        "lat": -32.15,
        "lon": 151.48,
        "elev": 980.0,
        "tint": (0.12, 0.32, 0.14),
        "blurb": "Cool-temperate beech with a massive bole, horizontal mossy boughs, basal coppice, and a dark crown.",
    },
    {
        "slug": "ficus-macrophylla",
        "arch": "moreton_bay_fig",
        "title": "Ficus macrophylla (Moreton Bay fig)",
        "scientific": "Ficus macrophylla",
        "vernacular": "Moreton Bay fig",
        "family": "Moraceae",
        "order": "Rosales",
        "height": 25.0,
        "mass": 22000.0,
        "sway": 0.26,
        "chl": 48.0,
        "lma": 140.0,
        "leaf_profile": "broadleaf",
        "hz": (240.0, 560.0),
        "lat": -27.48,
        "lon": 153.03,
        "elev": 18.0,
        "tint": (0.16, 0.40, 0.16),
        "blurb": "Spreading Moreton Bay fig with plank buttresses, hanging aerial roots, and a wide glossy crown.",
    },
    {
        "slug": "ficus-virens",
        "arch": "curtain_fig",
        "title": "Ficus virens (Curtain fig)",
        "scientific": "Ficus virens",
        "vernacular": "Curtain fig",
        "family": "Moraceae",
        "order": "Rosales",
        "height": 25.0,
        "mass": 12000.0,
        "sway": 0.3,
        "chl": 50.0,
        "lma": 132.0,
        "leaf_profile": "broadleaf",
        "hz": (250.0, 600.0),
        "lat": -17.286,
        "lon": 145.583,
        "elev": 720.0,
        "tint": (0.20, 0.44, 0.18),
        "blurb": "Strangler fig whose trunk is an aerial-root lattice, with a denser hanging curtain on the forward face.",
    },
    {
        "slug": "melaleuca-quinquenervia",
        "arch": "paperbark",
        "title": "Melaleuca quinquenervia (Broad-leaved paperbark)",
        "scientific": "Melaleuca quinquenervia",
        "vernacular": "Broad-leaved paperbark",
        "family": "Myrtaceae",
        "order": "Myrtales",
        "height": 20.0,
        "mass": 4200.0,
        "sway": 0.4,
        "chl": 40.0,
        "lma": 168.0,
        "leaf_profile": "sclerophyll",
        "hz": (360.0, 880.0),
        "lat": -28.02,
        "lon": 153.43,
        "elev": 6.0,
        "tint": (0.30, 0.42, 0.28),
        "blurb": "Swamp paperbark with pale peeling sheets on the bole, grey-green sprays, and cream brush flowers.",
    },
    {
        "slug": "licuala-ramsayi",
        "arch": "licuala_fan",
        "title": "Licuala ramsayi (Daintree fan palm)",
        "scientific": "Licuala ramsayi",
        "vernacular": "Daintree fan palm",
        "family": "Arecaceae",
        "order": "Arecales",
        "height": 10.0,
        "mass": 420.0,
        "sway": 0.72,
        "chl": 52.0,
        "lma": 86.0,
        "leaf_profile": "broadleaf",
        "hz": (620.0, 1480.0),
        "lat": -16.17,
        "lon": 145.42,
        "elev": 40.0,
        "tint": (0.12, 0.50, 0.16),
        "blurb": "Daintree fan palm. Each crown frond is a pleated circular blade about 1.5 m across on a slender ringed stem.",
    },
    {
        "slug": "archontophoenix-cunninghamiana",
        "arch": "bangalow_palm",
        "title": "Archontophoenix cunninghamiana (Bangalow palm)",
        "scientific": "Archontophoenix cunninghamiana",
        "vernacular": "Bangalow palm",
        "family": "Arecaceae",
        "order": "Arecales",
        "height": 15.0,
        "mass": 680.0,
        "sway": 0.64,
        "chl": 54.0,
        "lma": 92.0,
        "leaf_profile": "broadleaf",
        "hz": (540.0, 1320.0),
        "lat": -30.30,
        "lon": 153.12,
        "elev": 40.0,
        "tint": (0.10, 0.46, 0.14),
        "blurb": "Bangalow palm with a green crownshaft and arching pinnate fronds, distinct from the circular Licuala fans.",
    },
    {
        "slug": "pandanus-tectorius",
        "arch": "pandanus",
        "title": "Pandanus tectorius (Coastal pandanus)",
        "scientific": "Pandanus tectorius",
        "vernacular": "Coastal pandanus",
        "family": "Pandanaceae",
        "order": "Pandanales",
        "height": 8.0,
        "mass": 380.0,
        "sway": 0.7,
        "chl": 44.0,
        "lma": 150.0,
        "leaf_profile": "sclerophyll",
        "hz": (480.0, 1100.0),
        "lat": -25.25,
        "lon": 153.15,
        "elev": 4.0,
        "tint": (0.32, 0.48, 0.16),
        "blurb": "Coastal screw pine on thick prop roots, with drooping sword leaves and a brown root collar.",
    },
    {
        "slug": "rhizophora-stylosa",
        "arch": "red_mangrove",
        "title": "Rhizophora stylosa (Red mangrove)",
        "scientific": "Rhizophora stylosa",
        "vernacular": "Red mangrove",
        "family": "Rhizophoraceae",
        "order": "Malpighiales",
        "height": 8.0,
        "mass": 860.0,
        "sway": 0.55,
        "chl": 46.0,
        "lma": 145.0,
        "leaf_profile": "broadleaf",
        "hz": (300.0, 760.0),
        "lat": -16.92,
        "lon": 145.78,
        "elev": 1.0,
        "tint": (0.14, 0.36, 0.16),
        "blurb": "Red mangrove held above the tidal flat by arching stilt roots, with hanging propagules in the crown.",
    },
]


def swing_for(key: str) -> float:
    if key.startswith("fan_") or key.startswith("sword_") or key.startswith("pinna_"):
        return 0.62
    if key.startswith("whorl_") or key.startswith("petiole_") or key.startswith("rachis_"):
        return 0.48
    if "bough" in key or key.startswith("curtain_") or key.startswith("aerial_"):
        return 0.36
    if key.startswith("prop_") or key.startswith("stilt_") or "root" in key or key.startswith("peg_"):
        return 0.28
    if key.startswith("trunk") or key.startswith("column_"):
        return 0.12
    return 0.2


def validate_parts(spec, parts, blades=0):
    keys = [part[0] for part in parts]
    if len(keys) != len(set(keys)):
        raise RuntimeError(f"{spec['slug']} has duplicate part keys")
    if sum(1 for part in parts if part[1] is None) != 1:
        raise RuntimeError(f"{spec['slug']} needs exactly one root part")
    known = set(keys)
    for part in parts:
        if part[1] is not None and part[1] not in known:
            raise RuntimeError(f"{spec['slug']} missing parent {part[1]}")
    if blades < 220:
        raise RuntimeError(f"{spec['slug']} has {blades} foliar blades, want >= 220")
    mins, maxs = mesh_aabb(parts)
    if mins[1] < -0.01:
        raise RuntimeError(f"{spec['slug']} root spikes hang below y=0 ({mins[1]:.3f})")
    if maxs[1] < spec["height"] * 0.7:
        raise RuntimeError(f"{spec['slug']} crown is too short ({maxs[1]} vs {spec['height']})")
    tokens = " ".join(keys)
    arch = spec["arch"]
    need = {
        "licuala_fan": "fan_0_0",
        "hoop_pine": "whorl_0_0",
        "moreton_bay_fig": "buttress_0",
        "curtain_fig": "curtain_0",
        "pandanus": "prop_0",
        "red_mangrove": "stilt_a_0",
    }.get(arch)
    if need and need not in tokens:
        raise RuntimeError(f"{spec['slug']} missing signature part {need}")


def build_model(spec: dict) -> dict:
    trait = json.loads((TRAITS / f"{spec['slug']}.json").read_text(encoding="utf-8"))
    height = float(trait["dimensions_si"]["adult_height_m"])
    spec = dict(spec)
    spec["height"] = height
    flora = build_flora(spec)
    parts = flora.parts
    validate_parts(spec, parts, flora.blades)
    index = {part[0]: i for i, part in enumerate(parts)}
    joints = []
    share = max(0.05, spec["mass"] / len(parts))
    for part in parts:
        parent = None if part[1] is None else index[part[1]]
        joints.append((part[0], parent, swing_for(part[0]), bone_len(part), share))
    model = dict(spec)
    model["parts"] = parts
    model["joints"] = joints
    model["prelude"] = flora.lines
    model["blade_count"] = flora.blades
    model["gtop_proxy"] = getattr(flora, "proxy_var", "base_skin.mesh")
    model["trait_vernacular"] = trait.get("vernacular_en", spec["vernacular"])
    model["clips"] = [
        "calm_breeze_foliar_sway",
        "trade_wind_crown_bend",
        "root_slope_strata_settle",
    ]
    model["morphs"] = ["seasonal_flush_fruit", "turgor"]
    model["triggers"] = [
        "trigger_wind_field_gust",
        "trigger_seasonal_phenology_bloom",
        "trigger_frugivore_perch",
        "trigger_tidal_inundation",
    ]
    model["seed"] = sum(ord(ch) for ch in spec["slug"]) % 9000 + 100
    return model


def vibe_vec(values) -> str:
    return "[" + ",".join(n(v) for v in values) + "]"


def anchor_key(model: dict, prefixes: tuple[str, ...], fallback: str) -> str:
    for part in model["parts"]:
        if part[0].startswith(prefixes):
            return part[0]
    return fallback


def emit_vibe(model: dict) -> str:
    slug = model["slug"]
    entity = f"https://ecopunk.org/entity/taxa/{slug}"
    mins, maxs = mesh_aabb(model["parts"])
    height = max(0.2, maxs[1])
    span = max(maxs[0] - mins[0], maxs[2] - mins[2], height - min(0.0, mins[1]), 1.0)
    lines = [
        f"// {model['title']}",
        f"// TW-26 biosphere flora. arch={model['arch']}. Root collar datum y=0. +Y up, +Z forward.",
        "// Buttress flares and stilt soles rest on y=0. Boughs and petioles are socketed into their parent.",
        'requires [capability("capability.invoke")];',
        "",
    ]
    if model.get("prelude"):
        lines.extend(model["prelude"])
    part_bits = []
    for part in model["parts"]:
        key, parent, kind, geom, rgb, rough, metal, semantic = part
        if kind == "ref":
            mesh = geom[0]
        else:
            secs = sections_for(part)
            body = "[" + ",".join("[" + ",".join(vibe_vec(p) for p in ring) + "]" for ring in secs) + "]"
            lines.append(
                f'let m_{key} = capability.invoke("hypermedia.manifold.loft", {{sections:{body},interpolation:"cubic",samples:2,caps:true}});'
            )
            mesh = f"m_{key}"
        parent_txt = f',parent:"{parent}"' if parent else ""
        color = vibe_vec([rgb[0], rgb[1], rgb[2], 1.0])
        part_bits.append(
            "{"
            f'key:"{key}"{parent_txt},mesh:{mesh},semantic_id:"{semantic}#{key}",'
            f"color:{color},roughness:{n(rough)},metallic:{n(metal)},shading:\"smooth\""
            "}"
        )
    lines.append(
        'let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {'
        + f'title:"{model["title"]}",parts:[{",".join(part_bits)}]}});'
    )
    lines.append("let frame_full = assembly.mesh;")
    lines.append(
        (
            f"let frame_mesh = {model.get('gtop_proxy', 'frame_full')};"
            if slug == "rhizophora-stylosa"
            else 'let frame_mesh = capability.invoke("hypermedia.manifold.simplify", { mesh: frame_full, mode: "decimate", target_triangles: 9000, max_error: 0.120000 });'
        )
    )
    tint = model["tint"]
    trunk_r = max(0.08, min(0.35, model["height"] * 0.02))
    lines += [
        'let collar_weld = capability.invoke("hypermedia.manifold.weld_multibranch_sdf_collar_junction", {',
        '    mode: "weld",',
        "    parent_radius_m: 0.100000, parent_length_m: 0.700000,",
        "    child_count: 3, child_radius_m: 0.040000, child_length_m: 0.450000,",
        "    insertion_angle_deg: 48.000000, collar_blend_m: 0.030000, collar_segments: 6,",
        "    pipe_exponent: 2.000000, tip_radius_m: 0.015000",
        "});",
        'let fspm = capability.invoke("qualia.botany.step_fspm_vascular_and_leaf", {',
        f'    profile: "{model["leaf_profile"]}", temperature_min_c: 18.000000, temperature_max_c: 31.000000,',
        "    days: 1, light: 0.740000, moisture: 0.660000, wind_m_s: 2.200000,",
        "    state: { accumulated_gdd: 80.000000, carbon_pool_kg: 0.080000, chilling_hours: 120.000000,",
        "        metamers: [{ organ: \"internode\", length_m: 0.450000, mass_kg: 0.060000,",
        "            pitch_rad: 0.200000, yaw_rad: 0.400000, age_gdd: 80.000000, retired_pipes: 1 }] }",
        "});",
        'let unwrapped = capability.invoke("hypermedia.surface.unwrap_slim", { mesh: frame_mesh, iterations: 4 });',
        'let mikkt = capability.invoke("hypermedia.surface.compute_mikktspace", { mesh: frame_mesh, uvs: unwrapped.uvs });',
        'let surface_maps = capability.invoke("hypermedia.surface.synthesize_maps", {',
        f"    side: 256, seed: {int(model['seed'])}, tint: [{n(tint[0])},{n(tint[1])},{n(tint[2])}], contrast: 0.28, relief: 0.004,",
        "    bands: [8, 3], band_strength: 0.32, roughness: 0.62, metallic: 0.000000",
        "});",
        'let surface_pbr_set = capability.invoke("hypermedia.surface.pack_pbr_set", {',
        "    colour: surface_maps.colour, normal: surface_maps.normal, orm: surface_maps.orm",
        "});",
        'let bsdf = capability.invoke("hypermedia.surface.compile_bsdf_graph", {',
        '    closure: "principled_v2", '
        f"base_color: [{n(tint[0])},{n(tint[1])},{n(tint[2])}],",
        "    roughness: 0.560000, metallic: 0.000000, ior: 1.5, coat_weight: 0.0, thin_film_nm: 0.0",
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
            f"swing_twist_rad:[0.200000,0.200000,-{n(swing)},{n(swing)}],"
            f"solver_regime:{0 if parent is None else 1},bone_length_m:{n(bone)},"
            f"segment_mass_kg:{n(mass)},epistemic_tier:2,confidence_q8:220"
            "}"
        )
    lines.append(
        'let skl2 = capability.invoke("hypermedia.kinetics.compile_skl2_rig", {'
        f"source: pbr_base, joints: [{','.join(joint_bits)}]}});"
    )
    bind_bits = []
    for part, joint in zip(model["parts"], model["joints"]):
        name = joint[0]
        cx, cy, cz = centroid(part)
        bind_bits.append(
            "{"
            f'iri:"{entity}#{name}",world_position_m:[{n(cx)},{n(cy)},{n(cz)}],'
            "world_rotor_wxyz:[1.0,0.0,0.0,0.0]"
            "}"
        )
    canopy_key = anchor_key(model, ("fan_0_0", "whorl_4_0", "crown_apex", "leaf_0", "sword_0"), model["parts"][-1][0])
    perch_key = anchor_key(model, ("bough_0", "whorl_1_0", "crownshaft"), canopy_key)
    root_key = anchor_key(model, ("taproot_tip",), "root_collar")
    lines.append(f"let rig_binds = [{','.join(bind_bits)}];")
    falloff = max(0.08, model["height"] * 0.04)
    delta = max(0.01, model["height"] * 0.004)
    lines += [
        'let base_skin = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        f'    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(falloff)}, actor_group_iri: "{entity}#root_collar", context_iri: "{entity}"',
        "});",
        'let skinned = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        f'    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(falloff)}, actor_group_iri: "{entity}#root_collar", context_iri: "{entity}",',
        "    morph_targets: [",
        f'        {{ iri:"{entity}#morph_seasonal_flush_fruit", deltas:[{{vertex:0,position_m:[0.0,{n(delta)},0.0]}},{{vertex:1,position_m:[{n(delta)},{n(delta * 0.4)},0.0]}}] }},',
        f'        {{ iri:"{entity}#morph_turgor", deltas:[{{vertex:2,position_m:[0.0,{n(-delta * 0.8)},0.0]}},{{vertex:3,position_m:[0.0,{n(-delta * 0.3)},{n(delta)}]}}] }}',
        "    ]",
        "});",
        'let pheno_rest = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {',
        f"    source: base_skin.mesh, steps: 2, step_s: 0.016, mass_kg: {n(max(0.2, model['mass'] * 0.02))}, rest_height_m: {n(height * 0.5)},",
        "    pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: -0.010000, initial_spring_velocity_m_s: 0.0",
        "});",
        'let pheno_gust = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {',
        f"    source: base_skin.mesh, steps: 2, step_s: 0.016, mass_kg: {n(max(0.2, model['mass'] * 0.02))}, rest_height_m: {n(height * 0.5)},",
        "    pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: 0.016000, initial_spring_velocity_m_s: 0.0",
        "});",
    ]
    afford_bits = []
    anchors = {
        "trigger_wind_field_gust": canopy_key,
        "trigger_seasonal_phenology_bloom": canopy_key,
        "trigger_frugivore_perch": perch_key,
        "trigger_tidal_inundation": root_key,
    }
    for trigger in model["triggers"]:
        afford_bits.append(
            "{"
            f'action_iri:"{entity}#{trigger}",anchor_joint_iri:"{entity}#{anchors[trigger]}",'
            'capability_iri:"https://ecopunk.org/ontology/biosphere#FloraAffordance",'
            f'topic_iri:"https://ecopunk.org/topic/{trigger}",category:"biological"'
            "}"
        )
    env_h = max(span * 1.45, height * 1.45, 2.0)
    env_m = max(model["mass"] * 3.0, 50.0)
    lines += [
        'let eont_10d = capability.invoke("qualia.manifold.compile_ssm1_and_eont_affordances", {',
        "    source: skl2.container_10d,",
        f'    taxon_iri: "{entity}",',
        "    envelope: {",
        f"        length_m: [0.200000, {n(env_h)}],",
        f"        width_m: [0.200000, {n(env_h)}],",
        f"        height_m: [0.300000, {n(env_h)}],",
        f"        mass_kg: [1.000000, {n(env_m)}]",
        "    },",
        f"    frame_mass_kg: {n(model['mass'])},",
        "    phenotypes: [",
        f"        {{ mesh: base_skin.mesh, mass_kg: {n(model['mass'])} }},",
        f"        {{ mesh: pheno_rest.mesh, mass_kg: {n(model['mass'] * 0.9)} }},",
        f"        {{ mesh: pheno_gust.mesh, mass_kg: {n(model['mass'])} }}",
        "    ],",
        "    mode_count: 2,",
        f"    affordances: [{','.join(afford_bits)}],",
        "    developmental_keyframes: [",
        "        { age_days: 30.0, stage: 0, crown_scale: 0.08, trunk_scale: 0.08, lai_multiplier: 0.05 },",
        "        { age_days: 730.0, stage: 1, crown_scale: 0.40, trunk_scale: 0.42, lai_multiplier: 0.45 },",
        "        { age_days: 3650.0, stage: 2, crown_scale: 1.0, trunk_scale: 1.0, lai_multiplier: 1.0 }",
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
        f'            iri: "{entity}#trigger_frugivore_perch",',
        '            name: "frugivore_perch",',
        '            description: "Open the public specimen card and perch socket",',
        '            category: "sensing"',
        "        }]",
        "    },",
        '    event: { kind: "inspect" },',
        '    observer: { status: "public", caller_iri: "https://ecopunk.org/entity/observer/natural-person" },',
        "    export_ai_tools: true",
        "});",
        'let gtop_res = capability.invoke("qualia.topology.harbour_gtop_geometry_graphs", {',
        "    source: base_skin.mesh,",
        f'    geometry_iri: "{entity}#gtop",',
        '    metric_regime: "Euclidean",',
        "    graphs: [{",
        f'        graph_iri: "{entity}#socket_root_collar_socket_perch_socket_fruit_socket_prop",',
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
            f'name:"{clip}",start_time:{n(index * 0.2)},end_time:{n(1.4 + index * 0.1)},weight:1.0,'
            'blend_mode:"replace",start_val:[0.0,0.0,0.0],end_val:[0.0,'
            f"{n(0.04 + index * 0.01)},0.0],transition:\"sine\""
            "}"
        )
    lines += [
        'let xpbd_state = capability.invoke("hypermedia.kinetics.step_island_xpbd", {',
        "    bodies: [",
        f'        {{ id: "collar", position: [0.0, 0.000000, 0.0], velocity: [0.0, 0.0, 0.0], radius: {n(max(0.08, trunk_r))}, inv_mass: 0.0 }},',
        f'        {{ id: "crown", position: [0.0, {n(height * 0.75)}, 0.0], velocity: [0.0, 0.0, 0.0], radius: {n(max(0.2, model["height"] * 0.08))}, inv_mass: {n(1.0 / max(model["mass"], 1.0))} }}',
        "    ],",
        "    area_override: { bounds_min: [-8.0, -4.0, -8.0], bounds_max: [8.0, 48.0, 8.0], gravity: [0.0, -9.81, 0.0], linear_damping: 0.6, wind: [1.4, 0.0, 0.3] },",
        "    dt: 0.016, steps: 3, substeps: 2, ground_y: 0.0",
        "});",
        'let nla_eval = capability.invoke("hypermedia.kinetics.evaluate_nla_channelbag", {',
        f"    strips: [{','.join(strips)}],",
        "    eval_time: 0.600000",
        "});",
        'let kf_track = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {',
        "    keyframes: [",
        "        { time: 0.0, value: [0.0, 0.0, 0.0] },",
        f"        {{ time: 0.700000, value: [{n(min(0.2, model['sway'] * 0.15))}, 0.0, 0.0] }},",
        "        { time: 1.600000, value: [0.0, 0.0, 0.0] }",
        "    ],",
        '    fps: 24, duration: 1.6, easing: "smoothstep", property: "rotation"',
        "});",
        'let ik_chain = capability.invoke("hypermedia.kinetics.solve_two_bone_ik", {',
        f"    root: [0.0, {n(max(0.2, model['height'] * 0.15))}, 0.0], target: [{n(model['height'] * 0.12)}, 0.0, 0.0], pole: [0.0, {n(model['height'] * 0.08)}, 0.2],",
        f"    upper_length: {n(max(0.2, model['height'] * 0.1))}, lower_length: {n(max(0.2, model['height'] * 0.1))}",
        "});",
        'let motor_fti = capability.invoke("hypermedia.kinetics.interpolate_motor_fti", {',
        "    prev_position: [0.0, 0.0, 0.0], prev_rotation: [0.0, 0.0, 0.0, 1.0],",
        "    curr_position: [0.002000, 0.0, 0.004000], curr_rotation: [0.01, 0.0, 0.0, 0.999950], alpha: 0.5, teleport: false",
        "});",
        'let lod1_mesh = capability.invoke("hypermedia.manifold.simplify", { mesh: frame_mesh, mode: "decimate", target_triangles: 1800, max_error: 0.020 });',
        'let lod2_mesh = capability.invoke("hypermedia.manifold.simplify", { mesh: frame_mesh, mode: "decimate", target_triangles: 520, max_error: 0.060 });',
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
        '    strokes: [{ op: "smooth", x: 8.0, y: 8.0, radius: 6.0, strength: 0.14, falloff: "gaussian" }]',
        "});",
        'let prospect = capability.invoke("hypermedia.electromagnetics.synthesize_prospect_leaf_emf", {',
        f"    chlorophyll_ug_cm2: {n(model['chl'])}, carotenoid_ug_cm2: {n(model['chl'] * 0.22)}, anthocyanin_ug_cm2: 1.800000,",
        f"    water_ewt_g_cm2: 0.016000, dry_matter_lma_g_cm2: {n(model['lma'] * 0.0001)}, mesophyll_n: 1.700000,",
        "    cuticle_ior: 1.480000, cuticle_roughness: 0.260000",
        "});",
        'let field_emf = capability.invoke("hypermedia.electromagnetics.compile_emf", {',
        f"    origin: [{n(-model['height'] * 0.05)}, 0.0, {n(-model['height'] * 0.05)}], voxel_size: {n(max(0.2, model['height'] * 0.04))}, grid_dims: [3, 3, 3], epoch_s: 1704067200.0,",
        "    sources: [{",
        f"        position: [0.0, {n(height * 0.7)}, 0.0], e_amplitude: [2.4, 3.6, 1.8],",
        "        wavelength_nm: 550.0, phase: 0.05, stokes: [0.12, 0.04, 0.01]",
        "    }],",
        f'    constitutive: {{ epsilon_r: 12.0, mu_r: 1.0, conductivity_s_per_m: 0.040000, model: "prospect_leaf", label: "{slug} leaf emf" }}',
        "});",
        'let spectral_slice = capability.invoke("hypermedia.electromagnetics.render_spectral_slice", { emf: field_emf, axis: "y", slice_index: 1, width: 128, height: 128, exposure: 0.9 });',
        'let spectral_slice_png = capability.invoke("hypermedia.radiance.encode_rgba_png", { image: spectral_slice });',
        f'let tone_low = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {n(model["hz"][0])}, sample_rate: 48000, frames: 3600, amplitude: 0.08 }});',
        f'let tone_high = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {n(model["hz"][1])}, sample_rate: 48000, frames: 2400, amplitude: 0.05 }});',
        'let tone_filtered = capability.invoke("hypermedia.acoustics.filter_biquad", { audio: tone_low, mode: "bandpass", cutoff_hz: '
        + n(model["hz"][0])
        + ", q: 0.8, gain_db: 0.0 });",
        'let mixed_cue = capability.invoke("hypermedia.acoustics.mix_tracks", {',
        "    tracks: [",
        "        { audio: tone_filtered, gain: 0.55, offset_seconds: 0.0, fade_in_seconds: 0.02, fade_out_seconds: 0.08 },",
        "        { audio: tone_high, gain: 0.22, offset_seconds: 0.03, fade_in_seconds: 0.0, fade_out_seconds: 0.06 }",
        "    ],",
        "    master_gain: 0.35",
        "});",
        'let cue_qac = capability.invoke("hypermedia.acoustics.encode_aac", {',
        f'    audio: mixed_cue, bitrate: 64000, format: "qac", species_id: "{slug}", cue_profile: "acoustic_pcm_stft_hoa_modal_v1"',
        "});",
        'let vbc = capability.invoke("qualia.vibe.decompile_merge_and_legislate_cof", {',
        '    op: "compile_vibe_bytecode",',
        '    parameters: { source: "actuation.vibe" }',
        "});",
        "let _chain_used = [collar_weld, fspm, ethogram, xpbd_state, nla_eval, kf_track, ik_chain, motor_fti, impo_bake, spectral_slice, prospect];",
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
        f'    {{ key: "{slug}-cue.qac", resource: cue_qac }},',
        '    { key: "actuation.vbc", resource: vbc },',
        '    { key: "foliage-albedo.png", resource: surface_pbr_set.colour },',
        '    { key: "foliage-normal.png", resource: surface_pbr_set.normal },',
        '    { key: "foliage-orm.png", resource: surface_pbr_set.orm },',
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
        collar_datum_y_m: terrain_y,
        mechanism_state: "calm_breeze_foliar_sway",
        architecture: "{model["arch"]}",
        sway_hz: {model["sway"]:.2f},
        epoch_year: clamp(epoch_year, 2013.0, 2026.0),
        non_violent: true
    }};
}}

pure fn on_tick(wind_ms: f64, time_s: f64, tide_01: f64) {{
    let two_pi = 6.283185307179586;
    let gust = clamp(wind_ms / 16.0, 0.0, 1.0);
    let sway = gust * math.sin(two_pi * {model["sway"]:.2f} * time_s);
    return {{
        morph_turgor: clamp(0.65 + 0.2 * math.sin(two_pi * 0.05 * time_s), 0.0, 1.0),
        clip_calm_breeze_foliar_sway: 1.0 - gust,
        clip_trade_wind_crown_bend: gust,
        crown_sway_rad: sway * 0.18,
        tide_01: clamp(tide_01, 0.0, 1.0)
    }};
}}

pure fn on_trigger(trigger_id: f64, distance_m: f64) {{
    let near_actor = if distance_m < 28.0 {{ 1.0 }} else {{ 0.0 }};
    return {{
        trigger_id: trigger_id,
        proximity_wake: near_actor,
        named_triggers: "{triggers}",
        frugivore_perch: near_actor,
        non_violent: true
    }};
}}

pure fn on_macro(macro_id: f64, season_01: f64) {{
    return {{
        macro_id: macro_id,
        season_01: clamp(season_01, 0.0, 1.0),
        morph_seasonal_flush_fruit: clamp(season_01, 0.0, 1.0),
        phenology_bloom: season_01
    }};
}}

pure fn summarize_observation(lai_01: f64, visitors: f64) {{
    return {{
        entity_iri: "{entity}",
        asset_class: "flora",
        load_01: clamp(lai_01, 0.0, 1.0),
        visitor_count: visitors,
        summary: "{slug} {model["arch"]} collar at y=0; triggers {triggers}"
    }};
}}

let sample_spawn = on_spawn(0.0, 2024.0);
let sample_tick = on_tick(3.0, 1.2, 0.4);
let sample_trigger = on_trigger(1.0, 12.0);
let sample_macro = on_macro(1.0, 0.55);
let sample_summary = summarize_observation(0.7, 1.0);
"""


def emit_ontology(model: dict) -> dict[str, str]:
    slug = model["slug"]
    entity = f"https://ecopunk.org/entity/taxa/{slug}"
    title = model["title"]
    index = f"""@prefix eco: <https://ecopunk.org/ontology/biosphere#> .
@prefix dct: <http://purl.org/dc/terms/> .

<{entity}> a eco:FloraSpecimen ;
    dct:title "{title}" ;
    eco:primaryTaxon <{entity}#taxon> .
"""
    taxon_n3 = f"""@prefix eco: <https://ecopunk.org/ontology/biosphere#> .
@prefix dct: <http://purl.org/dc/terms/> .
@prefix dwc: <http://rs.tdwg.org/dwc/terms/> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<{entity}> a eco:FloraSpecimen ;
    dct:title "{title}" ;
    dwc:scientificName "{model["scientific"]}" ;
    dwc:vernacularName "{model["vernacular"]}" ;
    dwc:order "{model["order"]}" ;
    dwc:family "{model["family"]}" ;
    eco:architecture "{model["arch"]}" ;
    eco:adultHeightM "{model["height"]}"^^xsd:decimal ;
    eco:adultMassKg "{model["mass"]}"^^xsd:decimal ;
    eco:groundContact "root_collar_y_0" ;
    eco:nonViolent true ;
    eco:hasSocket <{entity}#socket_root_collar> ;
    eco:hasSocket <{entity}#socket_perch> ;
    eco:hasSocket <{entity}#socket_fruit> ;
    eco:hasSocket <{entity}#socket_prop> .
"""
    shapes = f"""@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix eco: <https://ecopunk.org/ontology/biosphere#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<{entity}#SpecimenShape> a sh:NodeShape ;
    sh:targetNode <{entity}> ;
    sh:property [ sh:path eco:adultHeightM ; sh:minCount 1 ; sh:datatype xsd:decimal ] ;
    sh:property [ sh:path eco:architecture ; sh:minCount 1 ] ;
    sh:property [ sh:path eco:groundContact ; sh:minCount 1 ] .
"""
    return {
        "index.n3": index,
        "taxon.n3": taxon_n3,
        "shapes.shacl.ttl": shapes,
        "custodianship-charter.n3": scaffold.render_custodianship_charter_n3(slug, "biosphere", title),
    }


def emit_plenum(model: dict) -> dict:
    plenum = scaffold.render_plenum_manifest(
        model["slug"], "biosphere", "flora", model["title"], mass_kg=model["mass"], joint_count=len(model["joints"])
    )
    aabb_min, aabb_max = published_aabb(model["parts"])
    span = max(aabb_max[i] - aabb_min[i] for i in range(3))
    plenum["spatial_topology"]["aabb_min_m"] = aabb_min
    plenum["spatial_topology"]["aabb_max_m"] = aabb_max
    plenum["spatial_topology"]["bounding_sphere_m"] = round(max(span * 0.6, 0.5), 5)
    clips = {}
    for clip in model["clips"]:
        clips[clip] = {"duration_s": 1.6, "looping": True, "stride_m": 0.0}
    plenum["kinematics_animation"]["state_graph"] = {"default_clip": model["clips"][0], "clips": clips}
    plenum["kinematics_animation"]["rig"]["section"] = "SKL2"
    plenum["kinematics_animation"]["rig"]["joint_count"] = len(model["joints"])
    plenum["kinematics_animation"]["secondary_motion"] = {
        "spring_chains": ["crown", "frond"],
        "wind_hierarchy_vcol": "sway",
        "sway_hz": model["sway"],
    }
    plenum["interactions_affordances"]["trigger_volumes"] = [
        {"id": name, "shape": "sphere", "radius_m": 30.0, "kind": "flora_trigger"} for name in model["triggers"]
    ]
    plenum["interactions_affordances"]["smart_object_slots"] = [
        {"affordance_iri": "ecopunk:RootCollar", "id": "socket_root_collar", "max_concurrent": 1},
        {"affordance_iri": "ecopunk:FrugivorePerch", "id": "socket_perch", "max_concurrent": 6},
        {"affordance_iri": "ecopunk:FruitCluster", "id": "socket_fruit", "max_concurrent": 4},
        {"affordance_iri": "ecopunk:PropOrButtress", "id": "socket_prop", "max_concurrent": 8},
        {"affordance_iri": "ecopunk:InspectableSpecimen", "id": "socket_inspect", "max_concurrent": 4},
    ]
    plenum["sensory_spectral_acoustic"]["acoustic_profile"]["cues"][0]["entry"] = f"dist/{model['slug']}-cue.qac"
    plenum["sensory_spectral_acoustic"]["acoustic_profile"]["cues"][0]["id"] = "cue.frond_rustle"
    plenum["sensory_spectral_acoustic"]["surface_optical"] = {
        "albedo": "dist/foliage-albedo.png",
        "normal": "dist/foliage-normal.png",
        "orm": "dist/foliage-orm.png",
    }
    plenum["physics_matter"]["dynamics"]["mass_kg"] = model["mass"]
    plenum["persistence_provenance"]["root_extent_m"] = round(model["height"] * 0.16, 3)
    return plenum


def emit_readme(model: dict) -> str:
    return f"""# {model["title"]}

Standalone biosphere model (`{model["slug"]}`), one species, one directory.

{model["blurb"]}

Family {model["family"]}, order {model["order"]}. Empirical rigging height is the adult midpoint in the public trait cache ({model["height"]} m, mass {model["mass"]} kg). Authored geometric interpretation for articulation, not a measured scan.

Root-collar datum on y = 0.0 m, +Y up, +Z forward. Taproot and lateral roots continue below the datum. Fronds, whorls, buttresses, aerial roots, and prop roots are separate lofted parts so the SKL2 rig can sway them.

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
    claims["architecture"] = model["arch"]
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
    tail = ((completed.stdout or "") + "\n" + (completed.stderr or ""))[-8000:]
    if completed.returncode != 0:
        print(tail)
        raise RuntimeError(f"command failed ({completed.returncode}): {args[0]} {args[1] if len(args) > 1 else ''}")
    if tail.strip():
        print(tail[-2000:])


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
    for name in ("turnaround.png", "blueprint.svg"):
        if (out / name).is_file():
            continue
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
    run_dir = RUNS / f"tw26-{slug}-{stamp}"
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
        timeout=1800,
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
    if not wanted and len(models) != 10:
        raise SystemExit("catalog is not 10 species")
    return models


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Generate TW-26 subtropical and wet-tropics flora")
    parser.add_argument("--only", default="")
    parser.add_argument("--sources-only", action="store_true")
    args = parser.parse_args(argv)
    if not args.sources_only and not SYNTH.is_file():
        print(f"missing {SYNTH}")
        return 1
    models = selected_models(args.only)
    failures = []
    for model in models:
        aabb_min, aabb_max = published_aabb(model["parts"])
        print(
            f"== {model['slug']} parts={len(model['parts'])} joints={len(model['joints'])} "
            f"aabb={aabb_min}..{aabb_max}",
            flush=True,
        )
        try:
            if args.sources_only:
                write_sources(model)
            else:
                produce_model(model)
        except Exception as exc:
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
