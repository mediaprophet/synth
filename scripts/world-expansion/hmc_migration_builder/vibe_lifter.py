#!/usr/bin/env python3
"""Lift, ground (y_min = 0.0 m), and assign PBR material layers to staged multi-loft .vibe recipes.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
"""
from __future__ import annotations

import json
import math
import re
from pathlib import Path

LAYER_MATERIALS: dict[str, tuple[list[float], float, float, str]] = {
    # Jayco vintage wind-up camper
    "chassis": ([0.16, 0.17, 0.19, 1.0], 0.58, 0.72, "made:TrailerChassis"),
    "steel": ([0.52, 0.55, 0.58, 1.0], 0.42, 0.78, "made:StructuralSteel"),
    "chrome": ([0.80, 0.82, 0.85, 1.0], 0.18, 0.90, "made:ChromeTrim"),
    "rubber": ([0.08, 0.08, 0.09, 1.0], 0.88, 0.02, "made:ElastomerRubber"),
    "enamel": ([0.93, 0.91, 0.85, 1.0], 0.30, 0.08, "made:CreamEnamelBody"),
    "ochre": ([0.78, 0.46, 0.14, 1.0], 0.36, 0.06, "made:RetroOchreStripe"),
    "olive": ([0.34, 0.42, 0.24, 1.0], 0.38, 0.06, "made:RetroOliveStripe"),
    "canvas": ([0.82, 0.78, 0.68, 1.0], 0.82, 0.01, "made:RipstopCanvasWall"),
    "canvas-roof": ([0.86, 0.83, 0.74, 1.0], 0.80, 0.01, "made:CanvasGussetTop"),
    "canvas-seam": ([0.62, 0.58, 0.48, 1.0], 0.84, 0.02, "made:CanvasReinforcedSeam"),
    "roof": ([0.95, 0.95, 0.93, 1.0], 0.28, 0.06, "made:FibreglassPopTopRoof"),
    "screen": ([0.22, 0.24, 0.25, 1.0], 0.76, 0.12, "made:VentilationFlyscreen"),
    "screen-wire": ([0.32, 0.34, 0.36, 1.0], 0.55, 0.45, "made:ScreenMeshFrame"),
    "step": ([0.44, 0.47, 0.50, 1.0], 0.48, 0.68, "made:FoldDownEntryStep"),
    "amber-lens": ([0.95, 0.54, 0.08, 1.0], 0.16, 0.06, "made:AmberClearanceLens"),
    "red-lens": ([0.84, 0.07, 0.06, 1.0], 0.16, 0.06, "made:RedTaillightLens"),
    # Solar array & Starlink Mini
    "aluminium": ([0.74, 0.76, 0.79, 1.0], 0.32, 0.84, "made:AnodisedAluminiumFrame"),
    "backing": ([0.14, 0.15, 0.17, 1.0], 0.64, 0.10, "made:CompositeBackplate"),
    "panel": ([0.06, 0.11, 0.22, 1.0], 0.18, 0.32, "made:MonocrystallinePvCell"),
    "cell-line": ([0.66, 0.70, 0.76, 1.0], 0.26, 0.78, "made:PvBusbarGrid"),
    "dish-front": ([0.92, 0.93, 0.94, 1.0], 0.38, 0.04, "made:PhasedArrayRadome"),
    "dish-back": ([0.24, 0.26, 0.28, 1.0], 0.54, 0.18, "made:ChassisEnclosure"),
    "mount": ([0.36, 0.38, 0.41, 1.0], 0.44, 0.65, "made:ArticulatedKickstandMount"),
    # Sculptures & Pavilions
    "limestone": ([0.82, 0.79, 0.72, 1.0], 0.84, 0.02, "made:CarvedLimestonePlinth"),
    "timber": ([0.52, 0.34, 0.19, 1.0], 0.68, 0.02, "made:LaminatedHardwoodRib"),
    "bronze": ([0.56, 0.41, 0.22, 1.0], 0.34, 0.82, "made:CastPatinatedBronze"),
    "leaf": ([0.32, 0.54, 0.42, 1.0], 0.40, 0.58, "made:PatinatedCopperFrond"),
    "verdigris": ([0.26, 0.56, 0.49, 1.0], 0.46, 0.52, "made:VerdigrisBronzeVessel"),
    "stone": ([0.27, 0.25, 0.22, 1.0], 0.88, 0.03, "eco:RiparianGraniteSubstrate"),
}

_LOFT_RE = re.compile(
    r'let\s+(m\w+)\s*=\s*capability\.invoke\("hypermedia\.manifold\.(loft|revolve)"\s*,\s*(\{.*?\})\s*\)\s*;',
    re.S,
)
_DXF_RE = re.compile(
    r'capability\.invoke\("hypermedia\.manifold\.project_dxf"\s*,\s*\{\s*mesh\s*:\s*(m\w+)\s*,\s*layer\s*:\s*"([^"]+)"\s*\}\s*\)'
)


def _jsonish_to_obj(raw: str) -> dict:
    # Convert VibeScript object keys `{sections:[...],caps:true,interpolation:"cubic",samples:2}` to JSON
    quoted = re.sub(r"([{\[,]\s*)([A-Za-z_][A-Za-z0-9_]*)\s*:", r'\1"\2":', raw)
    return json.loads(quoted)


def lift_dxf_layered_vibe(
    vibe_path: Path,
    *,
    title: str,
    domain: str,
    center_xz: bool = True,
) -> tuple[str, tuple[float, float, float], tuple[float, float, float]]:
    """Parse a loft/revolve + project_dxf .vibe, shift min_y -> 0.0, and emit sweep_assembly_profile."""
    text = vibe_path.read_text(encoding="utf-8")
    layer_by_var = dict(_DXF_RE.findall(text))
    ops: list[tuple[str, str, dict]] = []

    xs: list[float] = []
    ys: list[float] = []
    zs: list[float] = []

    for m in _LOFT_RE.finditer(text):
        var, kind, body = m.group(1), m.group(2), m.group(3)
        cfg = _jsonish_to_obj(body)
        ops.append((var, kind, cfg))
        if kind == "loft":
            for ring in cfg["sections"]:
                for pt in ring:
                    xs.append(float(pt[0]))
                    ys.append(float(pt[1]))
                    zs.append(float(pt[2]))
        elif kind == "revolve":
            for r_val, y_val in cfg["points"]:
                rv = abs(float(r_val))
                xs.extend([-rv, rv])
                zs.extend([-rv, rv])
                ys.append(float(y_val))

    if not ops:
        raise ValueError(f"No loft/revolve operations found in {vibe_path}")

    min_x, max_x = min(xs), max(xs)
    min_y, max_y = min(ys), max(ys)
    min_z, max_z = min(zs), max(zs)
    dx = -0.5 * (min_x + max_x) if center_xz else 0.0
    dy = -min_y
    dz = -0.5 * (min_z + max_z) if center_xz else 0.0

    lines = [
        f"// {title} — Lifted & Grounded Multi-Material HMC v2 Assembly",
        'requires [capability("capability.invoke")];',
        "",
    ]
    part_defs = []
    default_mat = (
        ([0.34, 0.36, 0.32, 1.0], 0.82, 0.03, "eco:NaturalSubstrate")
        if domain in ("eco-intent", "biosphere")
        else ([0.62, 0.64, 0.66, 1.0], 0.45, 0.25, "made:StructuralComponent")
    )

    est_tris = 0
    for _v, k, c in ops:
        if k == "loft" and c.get("sections"):
            est_tris += len(c["sections"]) * len(c["sections"][0]) * 2 * int(c.get("samples", 1))
        elif k == "revolve":
            est_tris += len(c.get("points", [])) * min(int(c.get("segments", 64)), 48) * 2

    root_key = None
    for idx, (var, kind, cfg) in enumerate(ops):
        if kind == "loft":
            if est_tris > 14000 and int(cfg.get("samples", 1)) > 1:
                cfg["samples"] = 1
            secs = cfg["sections"]
            if est_tris > 28000 and len(secs) > 24:
                secs = [secs[0]] + secs[1:-1:2] + [secs[-1]]
                cfg["sections"] = secs
            for ring in cfg["sections"]:
                for pt in ring:
                    pt[0] = round(float(pt[0]) + dx, 6)
                    pt[1] = round(max(0.0, float(pt[1]) + dy), 6)
                    pt[2] = round(float(pt[2]) + dz, 6)
        elif kind == "revolve":
            cfg["segments"] = min(int(cfg.get("segments", 64)), 48)
            for pt in cfg["points"]:
                pt[0] = round(max(0.002, float(pt[0])), 6)
                pt[1] = round(max(0.0, float(pt[1]) + dy), 6)

        cfg_json = json.dumps(cfg, separators=(",", ":"))
        # Convert JSON keys back to VibeScript record syntax
        cfg_vibe = re.sub(r'"([A-Za-z_][A-Za-z0-9_]*)":', r"\1:", cfg_json)
        lines.append(f'let {var} = capability.invoke("hypermedia.manifold.{kind}", {cfg_vibe});')

        layer = layer_by_var.get(var, "default")
        rgba, rough, met, sem_base = LAYER_MATERIALS.get(layer, default_mat)
        pkey = f"part_{idx:03d}_{re.sub(r'[^a-z0-9_]', '_', layer.lower())}"
        parent_str = "" if root_key is None else f'parent:"{root_key}",'
        if root_key is None:
            root_key = pkey
        part_defs.append(
            f'{{key:"{pkey}",{parent_str}mesh:{var},semantic_id:"{sem_base}#{pkey}",'
            f"color:[{rgba[0]:.3f},{rgba[1]:.3f},{rgba[2]:.3f},1.000],"
            f'roughness:{rough:.2f},metallic:{met:.2f},shading:"smooth"}}'
        )

    lines.append(
        'let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", '
        f'{{title:{json.dumps(title)},parts:[{",".join(part_defs)}]}});'
    )
    aabb_min = (round(min_x + dx, 4), 0.0, round(min_z + dz, 4))
    aabb_max = (round(max_x + dx, 4), round(max_y + dy, 4), round(max_z + dz, 4))
    return "\n".join(lines) + "\n", aabb_min, aabb_max
