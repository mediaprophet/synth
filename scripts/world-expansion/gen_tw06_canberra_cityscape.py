#!/usr/bin/env python3
"""TW-06: ten standalone Canberra cityscape poiesis models.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

One manufactured model per directory. Writes only the slugs owned by TW-06
under C:\\github\\poiesis and this generator. Produce/preview staging stays
create-only under C:\\github\\synth\\target-prod\\runs. Does not commit.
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
from gen_tw04_parliamentary import repair_pass4_vibe  # noqa: E402

SYNTH = Path(r"C:\github\synth\target-prod\debug\synth.exe")
RUNS = Path(r"C:\github\synth\target-prod\runs")
POIESIS = Path(r"C:\github\poiesis")
PACKET = "TW-06"

# Part row: (key, parent|None, kind, geom, rgb, roughness, metallic, semantic)
# kind box: (x0,x1,y0,y1,z0,z1)
# kind cyl: (cx,cz,y0,y1,r0,r1)
# kind wheel: (cx,cz,radius,half_width) axle along +X, tyre contact y=0


def _box(key, parent, geom, rgb, rough, metal, semantic):
    return (key, parent, "box", geom, rgb, rough, metal, semantic)


def _cyl(key, parent, geom, rgb, rough, metal, semantic):
    return (key, parent, "cyl", geom, rgb, rough, metal, semantic)


def _wheel(key, parent, geom, rgb, rough, metal, semantic):
    return (key, parent, "wheel", geom, rgb, rough, metal, semantic)


def _model(**kwargs):
    return kwargs


LIMESTONE = (0.84, 0.80, 0.72)
GLASS = (0.38, 0.58, 0.70)
BRONZE = (0.62, 0.42, 0.22)
CONCRETE = (0.58, 0.57, 0.55)
GRANITE = (0.55, 0.42, 0.40)
RED = (0.74, 0.09, 0.11)
WHITE = (0.92, 0.92, 0.90)
WATER = (0.22, 0.52, 0.78)
SAND = (0.76, 0.62, 0.42)
AWNING = (0.70, 0.16, 0.14)
STEEL = (0.28, 0.30, 0.33)



def _subtract_rect(rect, hole):
    """Cut hole (y0, y1, z0, z1) out of rect. Drops slivers thinner than 45 mm."""
    y0, y1, z0, z1 = rect
    hy0, hy1, hz0, hz1 = hole
    if hy1 <= y0 or hy0 >= y1 or hz1 <= z0 or hz0 >= z1:
        return [rect]
    out = []
    if hy0 > y0:
        out.append((y0, min(hy0, y1), z0, z1))
    if hy1 < y1:
        out.append((max(hy1, y0), y1, z0, z1))
    mid_y0 = max(y0, hy0)
    mid_y1 = min(y1, hy1)
    if mid_y1 - mid_y0 > 0.04:
        if hz0 > z0:
            out.append((mid_y0, mid_y1, z0, min(hz0, z1)))
        if hz1 < z1:
            out.append((mid_y0, mid_y1, max(hz1, z0), z1))
    return [item for item in out if item[1] - item[0] > 0.045 and item[3] - item[2] > 0.045]


def _clip_hole_z(a0, a1, z0, z1):
    c0, c1 = max(a0, z0), min(a1, z1)
    if c1 - c0 < 0.08:
        return None
    return (c0, c1)


def _door_leaf(box, sign, z0, z1, color):
    # Proud glazed leaf: kick plate, top rail, two stiles. The upper opening stays empty.
    x0, x1 = (1.34, 1.60) if sign > 0 else (-1.60, -1.34)
    box("chassis_body", (x0, x1, 1.10, 1.62, z0, z1), color, 0.30, 0.10, "SlidingDoor")
    box("chassis_body", (x0, x1, 2.36, 2.58, z0, z1), color, 0.30, 0.10, "SlidingDoor")
    box("chassis_body", (x0, x1, 1.62, 2.36, z0, z0 + 0.12), color, 0.30, 0.10, "SlidingDoor")
    box("chassis_body", (x0, x1, 1.62, 2.36, z1 - 0.12, z1), color, 0.30, 0.10, "SlidingDoor")


def _bellows(box, z0, z1, color):
    # Ribs share faces and socket 25 mm into the neighbouring carbodies.
    ribs = 5
    z0e, z1e = z0 - 0.025, z1 + 0.025
    rib_w = (z1e - z0e) / ribs
    for i in range(ribs):
        a = z0e + i * rib_w
        half = 1.02 if i % 2 == 0 else 0.86
        top = 2.74 if i % 2 == 0 else 2.44
        box("chassis_body", (-half, half, 1.12, top, a, a + rib_w), color, 0.74, 0.04, "ArticulationBellows")


def _bogie(add, box, name, axles, tyre):
    z_lo = min(axles) + 0.52
    z_hi = max(axles) - 0.52
    # Top of the frame sockets into the car floor; axles socket into the tyres.
    add(_box(name, "chassis_body", (-0.55, 0.55, 0.18, 0.62, z_lo, z_hi), STEEL, 0.48, 0.62, "Bogie"))
    for index, zc in enumerate(axles):
        box(name, (-1.08, 1.08, 0.30, 0.52, zc - 0.07, zc + 0.07), STEEL, 0.40, 0.70, "Axle")
        add(_wheel(f"{name}_wl_{index}", name, (1.15, zc, 0.40, 0.20), tyre, 0.90, 0.02, "WheelTire"))
        add(_wheel(f"{name}_wr_{index}", name, (-1.15, zc, 0.40, 0.20), tyre, 0.90, 0.02, "WheelTire"))


def _nose(box, sign, glass_c, lamp_c, wall):
    def zz(a, b):
        a *= sign
        b *= sign
        return (min(a, b), max(a, b))

    z_roof = zz(15.28, 16.22)
    z_sill = zz(15.28, 16.08)
    z_cheek = zz(15.28, 16.18)
    z_glass = zz(15.42, 15.60)
    z_bump = zz(16.08, 16.48)
    z_lamp = zz(16.38, 16.62)
    box("chassis_body", (-1.20, 1.20, 2.38, 2.70, z_roof[0], z_roof[1]), wall, 0.34, 0.16, "CabNose")
    box("chassis_body", (-1.20, 1.20, 0.44, 1.16, z_sill[0], z_sill[1]), wall, 0.34, 0.16, "CabNose")
    box("chassis_body", (0.70, 1.30, 1.16, 2.38, z_cheek[0], z_cheek[1]), wall, 0.34, 0.16, "CabNose")
    box("chassis_body", (-1.30, -0.70, 1.16, 2.38, z_cheek[0], z_cheek[1]), wall, 0.34, 0.16, "CabNose")
    box("chassis_body", (-0.62, 0.62, 1.30, 2.22, z_glass[0], z_glass[1]), glass_c, 0.06, 0.08, "CabGlazing")
    box("chassis_body", (-0.95, 0.95, 0.36, 0.98, z_bump[0], z_bump[1]), wall, 0.40, 0.20, "Bumper")
    box("chassis_body", (0.38, 0.72, 0.58, 0.90, z_lamp[0], z_lamp[1]), lamp_c, 0.22, 0.35, "Headlamp")
    box("chassis_body", (-0.72, -0.38, 0.58, 0.90, z_lamp[0], z_lamp[1]), lamp_c, 0.22, 0.35, "Headlamp")


def _pantograph(add, box, silver):
    add(_box(
        "pantograph_base", "chassis_body",
        (-0.38, 0.38, 3.40, 3.70, -0.48, 0.48),
        STEEL, 0.40, 0.62, "Pantograph",
    ))

    def strut(x, y0, z0, y1, z1, steps=6):
        for i in range(steps):
            t0 = i / steps
            t1 = (i + 1) / steps
            ya = y0 + (y1 - y0) * t0
            yb = y0 + (y1 - y0) * t1
            za = z0 + (z1 - z0) * t0
            zb = z0 + (z1 - z0) * t1
            y_lo, y_hi = min(ya, yb), max(ya, yb)
            z_lo, z_hi = min(za, zb), max(za, zb)
            if y_hi - y_lo < 0.12:
                mid = (y_lo + y_hi) * 0.5
                y_lo, y_hi = mid - 0.06, mid + 0.06
            if z_hi - z_lo < 0.12:
                mid = (z_lo + z_hi) * 0.5
                z_lo, z_hi = mid - 0.06, mid + 0.06
            box(
                "pantograph_base",
                (x - 0.045, x + 0.045, y_lo, y_hi, z_lo, z_hi),
                silver, 0.30, 0.74, "PantographArm",
            )

    for x in (-0.22, 0.22):
        strut(x, 3.62, -0.46, 4.55, 0.02)
        strut(x, 3.62, 0.46, 4.55, -0.02)
        strut(x, 4.55, -0.02, 5.24, -0.32)
        strut(x, 4.55, 0.02, 5.24, 0.32)
    box("pantograph_base", (-0.98, 0.98, 5.16, 5.38, -0.50, 0.50), silver, 0.28, 0.70, "PantographArm")


def lrv_tram_joints():
    """Chassis, three bogies, wheel spin, sliding doors, pantograph, four articulations."""
    joints = [
        ("chassis", None, 0.05, 6.4, 22000.0),
        ("bogie_f", 0, 0.16, 1.7, 2200.0),
        ("bogie_m", 0, 0.16, 1.7, 2400.0),
        ("bogie_r", 0, 0.16, 1.7, 2200.0),
    ]
    for tag, parent in (("f", 1), ("m", 2), ("r", 3)):
        for name in (f"wheel_{tag}l", f"wheel_{tag}r", f"wheel_{tag}l2", f"wheel_{tag}r2"):
            joints.append((name, parent, 6.0, 0.40, 160.0))
    for name in (
        "door_b_l", "door_b_r", "door_b2_l", "door_b2_r",
        "door_c_l", "door_c_r",
        "door_d_l", "door_d_r", "door_d2_l", "door_d2_r",
    ):
        joints.append((name, 0, 0.75, 1.55, 75.0))
    joints.append(("pantograph", 0, 0.95, 1.9, 46.0))
    for name in ("art_ab", "art_bc", "art_cd", "art_de"):
        joints.append((name, 0, 0.40, 0.9, 130.0))
    return joints


def lrv_tram_parts():
    """Five separated car modules, concertina waists, glazed doors, wheels contacting y=0."""
    parts = []
    seq = [0]

    def add(part):
        parts.append(part)

    def box(parent, geom, rgb, rough, metal, semantic):
        x0, x1, y0, y1, z0, z1 = geom
        if x1 - x0 < 0.04 or y1 - y0 < 0.04 or z1 - z0 < 0.04:
            return
        seq[0] += 1
        add(_box(f"lrv_{seq[0]:03d}", parent, (x0, x1, y0, y1, z0, z1), rgb, rough, metal, semantic))

    def side(sign, y0, y1, z0, z1):
        if sign > 0:
            geom = (1.14, 1.30, y0, y1, z0, z1)
        else:
            geom = (-1.30, -1.14, y0, y1, z0, z1)
        box("chassis_body", geom, RED, 0.34, 0.18, "VehicleChassis")

    door_c = (0.96, 0.95, 0.92)
    bellows_c = (0.10, 0.035, 0.035)
    glass_c = (0.12, 0.20, 0.30)
    tyre = (0.06, 0.06, 0.07)
    silver = (0.78, 0.79, 0.82)
    lamp_c = (0.95, 0.90, 0.62)
    skirt_y = 0.44
    wall_top = 3.06
    modules = [
        ("a", 10.70, 15.30, []),
        ("b", 3.35, 9.75, [4.85, 8.25]),
        ("c", -2.50, 2.50, [0.0]),
        ("d", -9.75, -3.35, [-8.25, -4.85]),
        ("e", -15.30, -10.70, []),
    ]
    arches = [(11.70, 14.30), (-1.45, 1.45), (-14.30, -11.70)]

    def windows_for(tag, z0, z1, doors):
        if doors:
            spans = []
            cursor = z0
            for c0, c1 in sorted((cz - 1.00, cz + 1.00) for cz in doors):
                if c0 - cursor > 0.9:
                    spans.append((cursor + 0.22, c0 - 0.18))
                cursor = c1
            if z1 - cursor > 0.9:
                spans.append((cursor + 0.18, z1 - 0.22))
            return [(a, b) for a, b in spans if b - a > 0.4]
        if tag in ("a", "e"):
            mid = (z0 + z1) * 0.5
            return [(z0 + 0.28, mid - 0.12), (mid + 0.12, z1 - 0.28)]
        return [(z0 + 0.28, z1 - 0.28)]

    add(_box(
        "chassis_body", "carbody_2",
        (-0.88, 0.88, skirt_y, 1.00, -2.50, 2.50),
        RED, 0.36, 0.16, "VehicleChassis",
    ))
    for tag, z0, z1, doors in modules:
        if tag != "c":
            box("chassis_body", (-0.88, 0.88, skirt_y, 1.00, z0, z1), RED, 0.36, 0.16, "VehicleChassis")
        box("chassis_body", (-1.18, 1.18, 3.02, 3.40, z0, z1), WHITE, 0.42, 0.14, "RoofShell")
        holes = []
        for a0, a1 in arches:
            span = _clip_hole_z(a0, a1, z0, z1)
            if span:
                holes.append((skirt_y, 1.02, span[0], span[1]))
        for cz in doors:
            holes.append((1.02, 2.66, cz - 1.00, cz + 1.00))
        for w0, w1 in windows_for(tag, z0, z1, doors):
            holes.append((1.40, 2.50, w0, w1))
        rects = [(skirt_y, wall_top, z0, z1)]
        for hole in holes:
            rects = [piece for rect in rects for piece in _subtract_rect(rect, hole)]
        for sign in (1, -1):
            for y0, y1, hz0, hz1 in rects:
                side(sign, y0, y1, hz0, hz1)
        if tag == "a":
            box("chassis_body", (-1.12, 1.12, 1.00, wall_top, z0, z0 + 0.10), RED, 0.40, 0.12, "ModuleBulkhead")
        elif tag == "e":
            box("chassis_body", (-1.12, 1.12, 1.00, wall_top, z1 - 0.10, z1), RED, 0.40, 0.12, "ModuleBulkhead")
        else:
            box("chassis_body", (-1.12, 1.12, 1.00, wall_top, z0, z0 + 0.10), RED, 0.40, 0.12, "ModuleBulkhead")
            box("chassis_body", (-1.12, 1.12, 1.00, wall_top, z1 - 0.10, z1), RED, 0.40, 0.12, "ModuleBulkhead")
        for cz in doors:
            for sign in (1, -1):
                _door_leaf(box, sign, cz - 0.90, cz - 0.12, door_c)
                _door_leaf(box, sign, cz + 0.12, cz + 0.90, door_c)
    for z0, z1 in ((9.75, 10.70), (2.50, 3.35), (-3.35, -2.50), (-10.70, -9.75)):
        _bellows(box, z0, z1, bellows_c)
    _bogie(add, box, "bogie_f", (12.25, 13.75), tyre)
    _bogie(add, box, "bogie_m", (-0.75, 0.75), tyre)
    _bogie(add, box, "bogie_r", (-13.75, -12.25), tyre)
    _nose(box, 1, glass_c, lamp_c, RED)
    _nose(box, -1, glass_c, lamp_c, RED)
    _pantograph(add, box, silver)
    box("chassis_body", (0.35, 0.72, 3.40, 3.58, -12.40, -11.70), (0.42, 0.36, 0.28), 0.70, 0.08, "StockingSocket")

    # Articulated chain. Keels share end-face centres so each link's sample
    # vertices coincide, and they sit inside the floor skirt.
    chain = [
        ("carbody_0", None, 10.70, 16.70),
        ("articulation_bellows_0", "carbody_0", 9.75, 10.70),
        ("carbody_1", "articulation_bellows_0", 3.35, 9.75),
        ("articulation_bellows_1", "carbody_1", 2.50, 3.35),
        ("carbody_2", "articulation_bellows_1", -2.50, 2.50),
        ("articulation_bellows_2", "carbody_2", -3.35, -2.50),
        ("carbody_3", "articulation_bellows_2", -9.75, -3.35),
        ("articulation_bellows_3", "carbody_3", -10.70, -9.75),
        ("carbody_4", "articulation_bellows_3", -16.70, -10.70),
    ]
    chain_parts = [
        _box(name, parent, (-0.20, 0.20, 0.48, 0.92, z0, z1), RED, 0.36, 0.16, "VehicleChassis")
        for name, parent, z0, z1 in chain
    ]
    carbodies = [(name, z0, z1) for name, _parent, z0, z1 in chain if name.startswith("carbody_")]
    bellows = [(name, z0, z1) for name, _parent, z0, z1 in chain if name.startswith("articulation_")]

    def _zc(part) -> float:
        kind, geom = part[2], part[3]
        if kind == "box":
            return (geom[4] + geom[5]) * 0.5
        return float(geom[1])

    def _span_name(spans, zc: float) -> str:
        for name, z0, z1 in spans:
            if z0 - 1e-6 <= zc <= z1 + 1e-6:
                return name
        return min(spans, key=lambda item: min(abs(zc - item[1]), abs(zc - item[2])))[0]

    retargeted = []
    for part in parts:
        key, parent, kind, geom, rgb, rough, metal, semantic = part
        if parent == "chassis_body":
            zc = _zc(part)
            if semantic == "ArticulationBellows":
                parent = _span_name(bellows, zc)
            elif key.startswith("bogie_") or semantic == "Bogie":
                parent = _span_name(carbodies, zc)
            elif key == "pantograph_base":
                parent = "carbody_2"
            elif key == "chassis_body":
                parent = "carbody_2"
        retargeted.append((key, parent, kind, geom, rgb, rough, metal, semantic))
    parts = chain_parts + retargeted
    keys = [part[0] for part in parts]
    if len(keys) != len(set(keys)):
        raise RuntimeError("duplicate LRV part key")
    if parts[0][0] != "carbody_0" or parts[0][1] is not None:
        raise RuntimeError("LRV root must be carbody_0")
    keyset = set(keys)
    for part in parts:
        parent = part[1]
        if parent and parent not in keyset:
            raise RuntimeError(f"missing parent {parent} for {part[0]}")
        if part[2] == "box" and part[3][2] < -1e-6:
            raise RuntimeError(f"part {part[0]} drops below y=0")
    if sum(1 for part in parts if part[2] == "wheel") != 12:
        raise RuntimeError("expected 12 wheels contacting y=0")
    if len(parts) > 500:
        raise RuntimeError(f"too many parts: {len(parts)}")
    return parts


def canberra_models() -> list[dict]:
    """Characteristic massings. Real civic lengths are named in each README."""
    return [
        _model(
            slug="national-convention-centre-canberra",
            title="National Convention Centre Canberra",
            blurb="Wide Constitution Avenue convention massing: limestone hall, glass foyer, and separate sliding door leaves.",
            reference="Characteristic massing of the National Convention Centre on Constitution Avenue. Not a survey BIM.",
            tint=(0.78, 0.74, 0.66),
            seed=10601,
            mass=18500.0,
            coat=0.08,
            lat=-35.2845,
            lon=149.1315,
            elev=578.0,
            epoch_from=2013,
            epoch_to=2026,
            portals=True,
            setback=False,
            storeys=3,
            hz=(160.0, 420.0),
            clips=["EntryDoorsSlide", "FoyerCanopySettle", "DuskWindowGlow"],
            triggers=[
                "trigger_portal_enter_foyer",
                "trigger_story_capsule_anchor",
                "trigger_dusk_architectural_lighting",
                "trigger_steward_charter_inspect",
            ],
            morphs=["NightWindowWarmGlow", "DoorLeafSlide"],
            joints=[
                ("datum", None, 0.05, 2.4, 9000.0),
                ("door_l", 0, 0.9, 1.6, 80.0),
                ("door_r", 0, 0.9, 1.6, 80.0),
                ("canopy", 0, 0.15, 4.0, 400.0),
            ],
            parts=[
                _box("foundation_plinth", None, (-16, 16, 0.0, 0.45, -10, 10), CONCRETE, 0.86, 0.04, "FoundationPlinth"),
                _box("structural_shell", "foundation_plinth", (-14, 14, 0.45, 9.0, -8, 6), LIMESTONE, 0.62, 0.06, "BuildingEnvelope"),
                _box("foyer_glass", "structural_shell", (-6, 6, 0.45, 6.4, 6, 11), GLASS, 0.12, 0.18, "FoyerGlazing"),
                _box("entry_door_leaf_l", "foyer_glass", (-3.3, -0.15, 0.45, 3.3, 10.75, 10.95), BRONZE, 0.4, 0.35, "SlidingDoor"),
                _box("entry_door_leaf_r", "foyer_glass", (0.15, 3.3, 0.45, 3.3, 10.75, 10.95), BRONZE, 0.4, 0.35, "SlidingDoor"),
                _box("roof_canopy", "structural_shell", (-17, 17, 9.0, 9.7, -11, 12), WHITE, 0.45, 0.2, "RoofCanopy"),
                _box("side_wing", "foundation_plinth", (-18.2, -14, 0.45, 5.4, -4, 4), LIMESTONE, 0.64, 0.05, "SideWing"),
                _box("planter_socket_l", "foundation_plinth", (-15.4, -14.1, 0.45, 1.25, 8.1, 9.5), (0.45, 0.38, 0.30), 0.8, 0.04, "PlanterSocket"),
                _box("planter_socket_r", "foundation_plinth", (14.1, 15.4, 0.45, 1.25, 8.1, 9.5), (0.45, 0.38, 0.30), 0.8, 0.04, "PlanterSocket"),
                _box("sign_blade", "foyer_glass", (-1.4, 1.4, 6.6, 8.1, 10.9, 11.15), (0.15, 0.28, 0.38), 0.35, 0.2, "SignBlade"),
            ],
        ),
        _model(
            slug="telstra-tower-black-mountain",
            title="Telstra Tower Black Mountain",
            blurb="Brutalist concrete shaft, two observation drums, mast, and a separate rotating beacon.",
            reference="Characteristic massing of the 195 m Black Mountain Tower: shaft, observation drums, mast, and beacon. Preview scale keeps the drums legible.",
            tint=(0.52, 0.51, 0.48),
            seed=10602,
            mass=24000.0,
            coat=0.02,
            lat=-35.2756,
            lon=149.0986,
            elev=812.0,
            epoch_from=2013,
            epoch_to=2026,
            portals=True,
            setback=False,
            storeys=2,
            hz=(90.0, 740.0),
            clips=["BeaconRotorSweep", "DishIdle", "DuskMastLighting"],
            triggers=[
                "trigger_portal_enter_foyer",
                "trigger_beacon_rotate",
                "trigger_dusk_architectural_lighting",
                "trigger_steward_charter_inspect",
            ],
            morphs=["BeaconSweepGlow", "NightWindowWarmGlow"],
            joints=[
                ("datum", None, 0.04, 6.0, 14000.0),
                ("beacon", 0, 3.0, 1.2, 40.0),
                ("dish_l", 0, 0.4, 1.4, 80.0),
                ("door", 0, 1.1, 2.0, 60.0),
            ],
            parts=[
                _box("foundation_plinth", None, (-6, 6, 0.0, 1.6, -6, 6), CONCRETE, 0.84, 0.05, "FoundationPlinth"),
                _cyl("structural_shell", "foundation_plinth", (0.0, 0.0, 1.6, 26.0, 2.5, 1.45), CONCRETE, 0.78, 0.06, "TowerShaft"),
                _cyl("observation_drum_low", "structural_shell", (0.0, 0.0, 14.5, 18.8, 5.6, 5.6), (0.40, 0.39, 0.37), 0.55, 0.12, "ObservationDrum"),
                _cyl("observation_drum_high", "observation_drum_low", (0.0, 0.0, 20.2, 24.6, 3.9, 3.9), (0.34, 0.34, 0.33), 0.5, 0.14, "ObservationDrum"),
                _cyl("roof_spire", "observation_drum_high", (0.0, 0.0, 26.0, 40.0, 0.55, 0.28), (0.62, 0.62, 0.64), 0.35, 0.55, "AntennaMast"),
                _box("beacon_rotor", "roof_spire", (-1.8, 1.8, 40.0, 40.7, -0.28, 0.28), (0.95, 0.92, 0.75), 0.25, 0.4, "RotatingBeacon"),
                _cyl("dish_l", "observation_drum_low", (-6.4, 0.2, 16.2, 16.55, 1.15, 1.15), (0.72, 0.74, 0.76), 0.28, 0.7, "Dish"),
                _cyl("dish_r", "observation_drum_low", (6.4, -0.4, 16.4, 16.75, 0.95, 0.95), (0.72, 0.74, 0.76), 0.28, 0.7, "Dish"),
                _box("entry_door_leaf_l", "foundation_plinth", (-0.85, -0.05, 0.0, 2.3, 5.85, 6.08), (0.25, 0.27, 0.30), 0.4, 0.35, "EntryDoor"),
                _box("entry_door_leaf_r", "foundation_plinth", (0.05, 0.85, 0.0, 2.3, 5.85, 6.08), (0.25, 0.27, 0.30), 0.4, 0.35, "EntryDoor"),
                _box("planter_socket", "foundation_plinth", (3.4, 4.6, 1.6, 2.2, 3.4, 4.6), (0.42, 0.36, 0.28), 0.8, 0.04, "PlanterSocket"),
            ],
        ),
        _model(
            slug="canberra-metro-lrv-tram",
            title="Canberra Metro light rail vehicle",
            blurb="Red five-module articulated LRV with concertina joints, SKL2 bogies, a scissor pantograph, and glazed sliding passenger doors.",
            reference="Characteristic five-module Canberra Metro LRV in red, double-ended, service epoch opens 2019-04. Not a measured CAF survey.",
            tint=RED,
            seed=10603,
            mass=52000.0,
            coat=0.42,
            lat=-35.2770,
            lon=149.1300,
            elev=571.0,
            epoch_from=2019,
            epoch_to=2026,
            valid_note="2019-04",
            portals=False,
            setback=False,
            storeys=1,
            hz=(110.0, 880.0),
            clips=["WheelBogieRoll", "lrv_boarding_doors_slide", "PantographRise", "DoorChime"],
            triggers=[
                "trigger_lrv_boarding_doors_slide",
                "trigger_pantograph_contact",
                "trigger_wheel_bogie_roll",
                "trigger_chime_door_close",
                "trigger_headlights_day_night",
            ],
            morphs=["DoorSlideGap", "SuspensionLoadSag"],
            joints=lrv_tram_joints(),
            parts=lrv_tram_parts(),
        ),
        _model(
            slug="canberra-metro-station-platform",
            title="Canberra Metro station platform",
            blurb="Island platform shelter, yellow edge, and validator plinths for the light-rail stop.",
            reference="Characteristic Northbourne Avenue light-rail island platform. Service epoch opens 2019-04.",
            tint=(0.70, 0.71, 0.72),
            seed=10604,
            mass=8400.0,
            coat=0.04,
            lat=-35.2780,
            lon=149.1290,
            elev=571.0,
            epoch_from=2019,
            epoch_to=2026,
            valid_note="2019-04",
            portals=True,
            setback=False,
            storeys=1,
            hz=(220.0, 990.0),
            clips=["ValidatorBlink", "ShelterRoofSettle", "DuskPlatformLighting"],
            triggers=[
                "trigger_portal_enter_platform",
                "trigger_validator_present",
                "trigger_story_capsule_anchor",
                "trigger_dusk_architectural_lighting",
            ],
            morphs=["NightWindowWarmGlow", "ValidatorLampPulse"],
            joints=[
                ("datum", None, 0.04, 3.0, 5000.0),
                ("screen", 0, 0.4, 1.8, 40.0),
                ("sign", 0, 0.3, 2.2, 25.0),
            ],
            parts=[
                _box("foundation_plinth", None, (-3.4, 3.4, 0.0, 0.9, -12, 12), (0.68, 0.69, 0.70), 0.8, 0.04, "FoundationPlinth"),
                _box("platform_edge", "foundation_plinth", (-3.4, -2.95, 0.9, 1.02, -12, 12), (0.86, 0.72, 0.16), 0.55, 0.08, "PlatformEdge"),
                _box("column_a", "foundation_plinth", (-0.18, 0.18, 0.9, 4.15, -8.2, -7.75), STEEL, 0.4, 0.45, "ShelterColumn"),
                _box("column_b", "foundation_plinth", (-0.18, 0.18, 0.9, 4.15, -2.2, -1.75), STEEL, 0.4, 0.45, "ShelterColumn"),
                _box("column_c", "foundation_plinth", (-0.18, 0.18, 0.9, 4.15, 3.6, 4.05), STEEL, 0.4, 0.45, "ShelterColumn"),
                _box("column_d", "foundation_plinth", (-0.18, 0.18, 0.9, 4.15, 9.2, 9.65), STEEL, 0.4, 0.45, "ShelterColumn"),
                _box("roof_canopy", "column_a", (-2.7, 2.7, 4.15, 4.5, -12, 12), (0.80, 0.82, 0.84), 0.4, 0.25, "RoofCanopy"),
                _box("validator_a", "foundation_plinth", (-0.45, 0.45, 0.9, 1.75, 1.8, 2.55), (0.12, 0.13, 0.14), 0.45, 0.3, "ValidatorPlinth"),
                _box("validator_a_cap", "validator_a", (-0.5, 0.5, 1.75, 1.95, 1.75, 2.6), (0.9, 0.74, 0.12), 0.4, 0.2, "ValidatorCap"),
                _box("validator_b", "foundation_plinth", (-0.45, 0.45, 0.9, 1.75, -5.3, -4.55), (0.12, 0.13, 0.14), 0.45, 0.3, "ValidatorPlinth"),
                _box("bench", "foundation_plinth", (-1.5, 1.5, 0.9, 1.28, 6.0, 7.3), (0.35, 0.32, 0.30), 0.6, 0.08, "Bench"),
                _box("wind_screen", "foundation_plinth", (-0.06, 0.06, 0.9, 2.5, -6.2, -5.15), GLASS, 0.1, 0.12, "WindScreen"),
                _box("sign_mast", "foundation_plinth", (2.15, 2.45, 0.9, 5.4, -0.15, 0.15), STEEL, 0.4, 0.5, "SignMast"),
                _box("sign_blade", "sign_mast", (1.5, 2.5, 4.7, 5.25, -0.9, 0.9), RED, 0.4, 0.15, "SignBlade"),
                _box("planter_socket", "foundation_plinth", (2.2, 3.1, 0.9, 1.45, 8.4, 9.3), (0.42, 0.34, 0.26), 0.8, 0.04, "PlanterSocket"),
            ],
        ),
        _model(
            slug="commonwealth-avenue-bridge-canberra",
            title="Commonwealth Avenue Bridge Canberra",
            blurb="Twin concrete box girders, granite pylons, and lamp masts for one characteristic lake span.",
            reference="Characteristic bay of the 310 m Commonwealth Avenue Bridge: twin post-tensioned box girders and granite pylons. Not the full lake crossing.",
            tint=(0.62, 0.64, 0.66),
            seed=10605,
            mass=96000.0,
            coat=0.02,
            lat=-35.2960,
            lon=149.1300,
            elev=556.0,
            epoch_from=2013,
            epoch_to=2026,
            portals=False,
            setback=False,
            storeys=1,
            hz=(70.0, 180.0),
            clips=["LampMastSway", "DuskBridgeLighting", "DeckSettle"],
            triggers=[
                "trigger_span_enter",
                "trigger_dusk_architectural_lighting",
                "trigger_story_capsule_anchor",
                "trigger_steward_charter_inspect",
            ],
            morphs=["LampWarmGlow", "DeckLoadSag"],
            joints=[
                ("datum", None, 0.04, 8.0, 60000.0),
                ("lamp_a", 0, 0.2, 3.5, 80.0),
                ("lamp_b", 0, 0.2, 3.5, 80.0),
            ],
            parts=[
                _box("abutment_south", None, (-8, 8, 0.0, 2.4, -24, -19), CONCRETE, 0.82, 0.05, "Abutment"),
                _box("abutment_north", None, (-8, 8, 0.0, 2.4, 19, 24), CONCRETE, 0.82, 0.05, "Abutment"),
                _box("girder_l", "abutment_south", (-6.4, -3.2, 1.15, 2.35, -21, 21), (0.60, 0.62, 0.64), 0.7, 0.06, "BoxGirder"),
                _box("girder_r", "abutment_south", (3.2, 6.4, 1.15, 2.35, -21, 21), (0.60, 0.62, 0.64), 0.7, 0.06, "BoxGirder"),
                _box("deck", "girder_l", (-7.2, 7.2, 2.35, 3.15, -22, 22), (0.55, 0.56, 0.58), 0.78, 0.05, "BridgeDeck"),
                _box("pylon_l", "abutment_south", (-9.0, -6.2, 0.0, 8.2, -1.6, 1.6), GRANITE, 0.72, 0.08, "GranitePylon"),
                _box("pylon_r", "abutment_south", (6.2, 9.0, 0.0, 8.2, -1.6, 1.6), GRANITE, 0.72, 0.08, "GranitePylon"),
                _box("barrier_l", "deck", (-7.2, -6.55, 3.15, 4.15, -22, 22), (0.75, 0.76, 0.77), 0.5, 0.1, "Barrier"),
                _box("barrier_r", "deck", (6.55, 7.2, 3.15, 4.15, -22, 22), (0.75, 0.76, 0.77), 0.5, 0.1, "Barrier"),
                _box("lamp_a", "deck", (-5.6, -5.1, 3.15, 7.4, -12.2, -11.6), (0.12, 0.12, 0.13), 0.4, 0.55, "LampMast"),
                _box("lamp_b", "deck", (5.1, 5.6, 3.15, 7.4, 10.4, 11.0), (0.12, 0.12, 0.13), 0.4, 0.55, "LampMast"),
                _box("lamp_head_a", "lamp_a", (-6.3, -4.5, 7.2, 7.45, -12.4, -11.4), (0.9, 0.88, 0.7), 0.3, 0.3, "LampHead"),
                _box("planter_socket", "abutment_north", (4.5, 5.8, 2.4, 2.9, 20.2, 21.5), (0.4, 0.34, 0.28), 0.8, 0.04, "PlanterSocket"),
            ],
        ),
        _model(
            slug="kings-avenue-bridge-canberra",
            title="Kings Avenue Bridge Canberra",
            blurb="Slimmer taut lake span on dark steel piers, with stay fins and a warm deck.",
            reference="Characteristic bay of the 270 m Kings Avenue Bridge. Visually distinct from the heavier Commonwealth Avenue twin girders.",
            tint=(0.78, 0.74, 0.68),
            seed=10606,
            mass=72000.0,
            coat=0.03,
            lat=-35.3020,
            lon=149.1400,
            elev=556.0,
            epoch_from=2013,
            epoch_to=2026,
            portals=False,
            setback=False,
            storeys=1,
            hz=(84.0, 210.0),
            clips=["StayFinSway", "DuskBridgeLighting", "DeckSettle"],
            triggers=[
                "trigger_span_enter",
                "trigger_dusk_architectural_lighting",
                "trigger_story_capsule_anchor",
                "trigger_steward_charter_inspect",
            ],
            morphs=["LampWarmGlow", "StayTensionFlex"],
            joints=[
                ("datum", None, 0.04, 6.0, 40000.0),
                ("fin_l", 0, 0.25, 3.0, 120.0),
                ("fin_r", 0, 0.25, 3.0, 120.0),
                ("lamp", 0, 0.2, 2.4, 40.0),
            ],
            parts=[
                _box("pier_a", None, (-1.15, 1.15, 0.0, 6.1, -9.2, -7.2), STEEL, 0.42, 0.62, "SteelPier"),
                _box("pier_b", None, (-1.15, 1.15, 0.0, 6.1, 7.2, 9.2), STEEL, 0.42, 0.62, "SteelPier"),
                _box("deck", "pier_a", (-4.4, 4.4, 5.7, 6.25, -18, 18), (0.80, 0.76, 0.68), 0.62, 0.08, "BridgeDeck"),
                _box("stay_fin_l", "pier_a", (-3.5, -3.05, 2.4, 5.75, -8.6, -7.6), (0.45, 0.36, 0.22), 0.35, 0.7, "StayFin"),
                _box("stay_fin_r", "pier_b", (3.05, 3.5, 2.4, 5.75, 7.6, 8.6), (0.45, 0.36, 0.22), 0.35, 0.7, "StayFin"),
                _box("stay_fin_l2", "pier_a", (-3.5, -3.05, 2.4, 5.75, -4.2, -3.2), (0.45, 0.36, 0.22), 0.35, 0.7, "StayFin"),
                _box("stay_fin_r2", "pier_b", (3.05, 3.5, 2.4, 5.75, 3.2, 4.2), (0.45, 0.36, 0.22), 0.35, 0.7, "StayFin"),
                _box("rail_l", "deck", (-4.4, -4.05, 6.25, 7.05, -18, 18), (0.55, 0.42, 0.24), 0.4, 0.45, "Handrail"),
                _box("rail_r", "deck", (4.05, 4.4, 6.25, 7.05, -18, 18), (0.55, 0.42, 0.24), 0.4, 0.45, "Handrail"),
                _box("lamp_mast", "deck", (2.6, 2.95, 6.25, 9.1, 0.2, 0.55), (0.72, 0.58, 0.28), 0.35, 0.55, "LampMast"),
                _box("planter_socket", "pier_b", (1.4, 2.3, 0.0, 0.55, 10.5, 11.6), (0.4, 0.33, 0.26), 0.8, 0.04, "PlanterSocket"),
            ],
        ),
        _model(
            slug="national-carillon-canberra",
            title="National Carillon Canberra",
            blurb="White triangular three-shaft bell tower with separate bronze bells and clappers.",
            reference="Characteristic massing of the 50 m National Carillon on Aspen Island: three white shafts and a bell chamber.",
            tint=(0.93, 0.93, 0.90),
            seed=10607,
            mass=6200.0,
            coat=0.04,
            lat=-35.2988,
            lon=149.1417,
            elev=558.0,
            epoch_from=2013,
            epoch_to=2026,
            portals=True,
            setback=False,
            storeys=4,
            hz=(523.0, 784.0),
            clips=["CarillonChime", "ClapperSwing", "ShaftSettle"],
            triggers=[
                "trigger_carillon_chime",
                "trigger_bell_clapper_swing",
                "trigger_story_capsule_anchor",
                "trigger_steward_charter_inspect",
            ],
            morphs=["ClapperStrike", "BellGlow"],
            joints=[
                ("datum", None, 0.04, 4.0, 4000.0),
                ("bell_1", 0, 0.35, 0.8, 180.0),
                ("bell_2", 0, 0.35, 0.7, 140.0),
                ("clapper_1", 1, 0.8, 0.45, 12.0),
            ],
            parts=[
                _box("shaft_a", None, (-0.55, 0.55, 0.0, 15.5, 1.35, 2.45), WHITE, 0.48, 0.06, "CarillonShaft"),
                _box("shaft_b", None, (-2.25, -1.05, 0.0, 15.5, -1.55, -0.4), WHITE, 0.48, 0.06, "CarillonShaft"),
                _box("shaft_c", None, (1.05, 2.25, 0.0, 15.5, -1.55, -0.4), WHITE, 0.48, 0.06, "CarillonShaft"),
                _box("link_beam", "shaft_a", (-2.3, 2.3, 5.2, 5.8, -1.6, 2.5), WHITE, 0.5, 0.06, "LinkBeam"),
                _box("bell_chamber", "shaft_a", (-1.7, 1.7, 11.2, 14.4, -1.15, 1.7), (0.88, 0.88, 0.86), 0.42, 0.08, "BellChamber"),
                _cyl("bell_1", "bell_chamber", (0.0, 0.55, 11.6, 13.15, 0.55, 0.62), BRONZE, 0.28, 0.82, "BronzeBell"),
                _cyl("bell_2", "bell_chamber", (-0.85, -0.35, 11.8, 13.0, 0.38, 0.42), BRONZE, 0.28, 0.82, "BronzeBell"),
                _cyl("bell_3", "bell_chamber", (0.9, -0.25, 11.9, 12.9, 0.32, 0.36), BRONZE, 0.28, 0.82, "BronzeBell"),
                _box("clapper_1", "bell_1", (-0.06, 0.06, 11.15, 12.15, 0.48, 0.62), (0.15, 0.15, 0.16), 0.35, 0.7, "BellClapper"),
                _cyl("roof_spire", "bell_chamber", (0.0, 0.2, 14.4, 19.5, 1.15, 0.08), WHITE, 0.4, 0.08, "Spire"),
                _box("entry_door_leaf_l", "shaft_b", (-1.85, -1.35, 0.0, 2.2, -0.35, -0.15), (0.35, 0.32, 0.28), 0.5, 0.15, "EntryDoor"),
                _box("planter_socket", "shaft_c", (1.7, 2.5, 0.0, 0.45, 0.3, 1.1), (0.42, 0.34, 0.26), 0.8, 0.04, "PlanterSocket"),
                _box("chroma_podium", None, (-3.4, 3.4, 0.0, 2.2, -2.6, 3.4), (0.76, 0.10, 0.12), 0.42, 0.08, "ChromaPodium"),
                _box("chroma_chamber", "bell_chamber", (-2.5, 2.5, 10.6, 14.8, -2.0, 2.4), (0.12, 0.32, 0.76), 0.22, 0.16, "ChromaChamber"),
            ],
        ),
        _model(
            slug="captain-cook-memorial-jet-canberra",
            title="Captain Cook Memorial Jet Canberra",
            blurb="Lake intake plinth, nozzle, and a segmented vertical water plume.",
            reference="Characteristic Captain Cook Memorial Jet: intake nozzle and vertical plume. The real plume reaches about 147 m; this massing keeps the column and plinth together in frame.",
            tint=WATER,
            seed=10608,
            mass=2800.0,
            coat=0.2,
            lat=-35.2900,
            lon=149.1280,
            elev=556.0,
            epoch_from=2013,
            epoch_to=2026,
            portals=True,
            setback=False,
            storeys=1,
            hz=(70.0, 360.0),
            clips=["WaterJetPlumePulse", "NozzleThrottle", "IntakeHum"],
            triggers=[
                "trigger_water_jet_plume",
                "trigger_plume_height_morph",
                "trigger_story_capsule_anchor",
                "trigger_dusk_architectural_lighting",
            ],
            morphs=["PlumeHeightPulse", "NozzleSpray"],
            joints=[
                ("datum", None, 0.04, 1.5, 1800.0),
                ("plume_base", 0, 0.2, 6.0, 200.0),
                ("plume_mid", 1, 0.25, 6.0, 80.0),
                ("plume_tip", 2, 0.3, 5.0, 20.0),
            ],
            parts=[
                _cyl("foundation_plinth", None, (0.0, 0.0, 0.0, 0.7, 4.2, 4.2), (0.32, 0.34, 0.36), 0.75, 0.08, "IntakePlinth"),
                _cyl("nozzle", "foundation_plinth", (0.0, 0.0, 0.7, 1.55, 0.7, 0.45), (0.22, 0.24, 0.26), 0.4, 0.45, "JetNozzle"),
                _cyl("plume_base", "nozzle", (0.0, 0.0, 1.55, 8.5, 0.55, 0.38), WATER, 0.18, 0.05, "WaterPlume"),
                _cyl("plume_mid", "plume_base", (0.0, 0.0, 8.5, 16.5, 0.36, 0.22), (0.35, 0.66, 0.86), 0.15, 0.04, "WaterPlume"),
                _cyl("plume_tip", "plume_mid", (0.0, 0.0, 16.5, 24.0, 0.2, 0.08), (0.82, 0.92, 0.96), 0.2, 0.02, "WaterPlumeTip"),
                _box("pump_house", "foundation_plinth", (3.3, 5.6, 0.0, 1.7, -1.2, 1.3), (0.4, 0.42, 0.44), 0.7, 0.1, "PumpHouse"),
                _box("entry_door_leaf_l", "pump_house", (5.45, 5.68, 0.0, 1.35, -0.45, 0.15), (0.25, 0.28, 0.32), 0.45, 0.3, "EntryDoor"),
                _box("railing_post_a", "foundation_plinth", (2.6, 2.85, 0.7, 1.7, 2.6, 2.85), STEEL, 0.4, 0.55, "Railing"),
                _box("railing_post_b", "foundation_plinth", (-2.85, -2.6, 0.7, 1.7, -2.85, -2.6), STEEL, 0.4, 0.55, "Railing"),
                _box("planter_socket", "foundation_plinth", (-5.2, -4.1, 0.7, 1.15, 1.5, 2.6), (0.4, 0.33, 0.26), 0.8, 0.04, "PlanterSocket"),
            ],
        ),
        _model(
            slug="canberra-garema-place-civic-pavilion",
            title="Garema Place civic pavilion",
            blurb="Civic pedestrian colonnade, kiosk, hinged awning, and empty planter sockets.",
            reference="Characteristic Garema Place colonnade and outdoor dining awning. People-led civics pavilion, not a government chamber.",
            tint=SAND,
            seed=10609,
            mass=4200.0,
            coat=0.05,
            lat=-35.2785,
            lon=149.1320,
            elev=575.0,
            epoch_from=2013,
            epoch_to=2026,
            portals=True,
            setback=False,
            storeys=1,
            hz=(240.0, 540.0),
            clips=["AwningSettle", "KioskDoorsOpen", "DuskVerandahGlow"],
            triggers=[
                "trigger_portal_enter_foyer",
                "trigger_story_capsule_anchor",
                "trigger_dusk_architectural_lighting",
                "trigger_steward_charter_inspect",
            ],
            morphs=["NightVerandahWarmGlow", "AwningHemLift"],
            joints=[
                ("datum", None, 0.05, 2.0, 2000.0),
                ("door_l", 0, 1.1, 1.1, 25.0),
                ("door_r", 0, 1.1, 1.1, 25.0),
                ("awning", 0, 0.35, 2.5, 40.0),
            ],
            parts=[
                _box("foundation_plinth", None, (-8, 8, 0.0, 0.18, -5, 6.5), (0.62, 0.60, 0.56), 0.82, 0.04, "FoundationPlinth"),
                _box("column_a", "foundation_plinth", (-5.15, -4.7, 0.18, 3.55, 1.95, 2.45), SAND, 0.6, 0.05, "ColonnadeColumn"),
                _box("column_b", "foundation_plinth", (-1.7, -1.25, 0.18, 3.55, 1.95, 2.45), SAND, 0.6, 0.05, "ColonnadeColumn"),
                _box("column_c", "foundation_plinth", (1.25, 1.7, 0.18, 3.55, 1.95, 2.45), SAND, 0.6, 0.05, "ColonnadeColumn"),
                _box("column_d", "foundation_plinth", (4.7, 5.15, 0.18, 3.55, 1.95, 2.45), SAND, 0.6, 0.05, "ColonnadeColumn"),
                _box("header_beam", "column_a", (-6, 6, 3.55, 4.0, 1.85, 2.6), SAND, 0.55, 0.06, "HeaderBeam"),
                _box("dining_awning", "header_beam", (-6.4, 6.4, 3.25, 3.5, 2.45, 6.3), AWNING, 0.55, 0.08, "DiningAwning"),
                _box("kiosk_shell", "foundation_plinth", (-3.1, 3.1, 0.18, 2.85, -3.6, -0.35), (0.82, 0.70, 0.50), 0.58, 0.05, "BuildingEnvelope"),
                _box("entry_door_leaf_l", "kiosk_shell", (-1.35, -0.08, 0.18, 2.25, -0.32, -0.12), (0.42, 0.24, 0.14), 0.5, 0.1, "EntryDoor"),
                _box("entry_door_leaf_r", "kiosk_shell", (0.08, 1.35, 0.18, 2.25, -0.32, -0.12), (0.42, 0.24, 0.14), 0.5, 0.1, "EntryDoor"),
                _box("kiosk_window", "kiosk_shell", (-2.4, -1.5, 1.15, 2.15, -0.3, -0.1), GLASS, 0.1, 0.15, "Window"),
                _cyl("shade_disc", "dining_awning", (3.6, 4.6, 2.55, 2.72, 1.15, 1.15), AWNING, 0.6, 0.06, "ShadeDisc"),
                _box("shade_pole", "foundation_plinth", (3.45, 3.75, 0.18, 2.55, 4.45, 4.75), STEEL, 0.4, 0.5, "ShadePole"),
                _box("planter_socket_l", "foundation_plinth", (-7.2, -6.1, 0.18, 0.85, 3.2, 4.3), (0.45, 0.32, 0.22), 0.78, 0.04, "PlanterSocket"),
                _box("planter_socket_r", "foundation_plinth", (6.1, 7.2, 0.18, 0.85, -2.4, -1.3), (0.45, 0.32, 0.22), 0.78, 0.04, "PlanterSocket"),
            ],
        ),
        _model(
            slug="canberra-griffin-midrise-office-building",
            title="Griffin-code mid-rise office building",
            blurb="Limestone and glass mid-rise with podium, two solar setbacks, lobby doors, and shade fins.",
            reference="Reusable Griffin-code limestone and glass mid-rise. Massing is checked against a solar setback envelope. Walk-in lobby, no residential unit.",
            tint=LIMESTONE,
            seed=10610,
            mass=26000.0,
            coat=0.1,
            lat=-35.2810,
            lon=149.1310,
            elev=578.0,
            epoch_from=2013,
            epoch_to=2026,
            portals=True,
            setback=True,
            storeys=6,
            hz=(190.0, 460.0),
            clips=["LobbyDoorsOpen", "ShadeFinTrack", "DuskWindowGlow"],
            triggers=[
                "trigger_portal_enter_foyer",
                "trigger_story_capsule_anchor",
                "trigger_dusk_architectural_lighting",
                "trigger_steward_charter_inspect",
            ],
            morphs=["NightWindowWarmGlow", "ShadeFinDrift"],
            joints=[
                ("datum", None, 0.04, 4.0, 16000.0),
                ("door_l", 0, 1.15, 1.4, 40.0),
                ("door_r", 0, 1.15, 1.4, 40.0),
                ("fin_l", 0, 0.3, 4.0, 60.0),
                ("fin_r", 0, 0.3, 4.0, 60.0),
            ],
            parts=[
                _box("foundation_plinth", None, (-8.4, 8.4, 0.0, 0.35, -6.4, 6.6), CONCRETE, 0.84, 0.05, "FoundationPlinth"),
                _box("podium", "foundation_plinth", (-8, 8, 0.35, 4.4, -6, 6), LIMESTONE, 0.58, 0.06, "Podium"),
                _box("setback_tower", "podium", (-6, 6, 4.4, 12.2, -4.6, 4.6), LIMESTONE, 0.55, 0.06, "SetbackTower"),
                _box("upper_setback", "setback_tower", (-4.2, 4.2, 12.2, 18.4, -3.2, 3.2), (0.80, 0.78, 0.70), 0.52, 0.07, "UpperSetback"),
                _box("glass_front", "podium", (-5.2, 5.2, 1.05, 3.7, 5.85, 6.08), GLASS, 0.1, 0.16, "CurtainGlass"),
                _box("glass_tower", "setback_tower", (-4.6, 4.6, 5.2, 11.2, 4.45, 4.68), GLASS, 0.1, 0.16, "CurtainGlass"),
                _box("entry_door_leaf_l", "podium", (-1.45, -0.08, 0.35, 2.55, 6.05, 6.25), BRONZE, 0.4, 0.32, "EntryDoor"),
                _box("entry_door_leaf_r", "podium", (0.08, 1.45, 0.35, 2.55, 6.05, 6.25), BRONZE, 0.4, 0.32, "EntryDoor"),
                _box("entry_canopy", "podium", (-3.2, 3.2, 2.65, 2.9, 6.0, 8.4), (0.78, 0.76, 0.70), 0.45, 0.15, "EntryCanopy"),
                _box("shade_fin_l", "setback_tower", (-6.55, -6.25, 5.0, 11.6, -3.2, 3.2), BRONZE, 0.4, 0.45, "ShadeFin"),
                _box("shade_fin_r", "setback_tower", (6.25, 6.55, 5.0, 11.6, -3.2, 3.2), BRONZE, 0.4, 0.45, "ShadeFin"),
                _box("roof_plant", "upper_setback", (-2.1, 2.1, 18.4, 20.3, -1.6, 1.6), (0.45, 0.48, 0.50), 0.55, 0.25, "RoofPlantScreen"),
                _box("planter_socket_l", "foundation_plinth", (-7.6, -6.4, 0.35, 1.05, 5.2, 6.3), (0.42, 0.34, 0.26), 0.8, 0.04, "PlanterSocket"),
                _box("planter_socket_r", "foundation_plinth", (6.4, 7.6, 0.35, 1.05, 5.2, 6.3), (0.42, 0.34, 0.26), 0.8, 0.04, "PlanterSocket"),
            ],
        ),
    ]


def n(value: float) -> str:
    text = f"{float(value):.4f}"
    if text == "-0.0000":
        return "0.0000"
    return text


def vibe_vec(values) -> str:
    return "[" + ",".join(n(v) for v in values) + "]"


def part_bounds(part) -> tuple[float, float, float, float, float, float]:
    kind = part[2]
    geom = part[3]
    if kind == "box":
        x0, x1, y0, y1, z0, z1 = geom
        return (x0, x1, y0, y1, z0, z1)
    if kind == "cyl":
        cx, cz, y0, y1, r0, r1 = geom
        radius = max(r0, r1)
        return (cx - radius, cx + radius, y0, y1, cz - radius, cz + radius)
    cx, cz, radius, half_w = geom
    return (cx - half_w, cx + half_w, 0.0, radius * 2.0, cz - radius, cz + radius)


def model_aabb(model: dict) -> tuple[list[float], list[float]]:
    boxes = [part_bounds(part) for part in model["parts"]]
    mins = [min(box[i] for box in boxes) for i in (0, 2, 4)]
    maxs = [max(box[i] for box in boxes) for i in (1, 3, 5)]
    mins[1] = 0.0
    return [round(v, 4) for v in mins], [round(v, 4) for v in maxs]


def _super_rect(x0, x1, y, z0, z1, k=16, exponent=3.5):
    cx = (x0 + x1) * 0.5
    cz = (z0 + z1) * 0.5
    rx = max(abs(x1 - x0) * 0.5, 1e-4)
    rz = max(abs(z1 - z0) * 0.5, 1e-4)
    ring = []
    for i in range(k):
        ang = 2.0 * math.pi * i / k
        c = math.cos(ang)
        s = math.sin(ang)
        ex = math.copysign(abs(c) ** (2.0 / exponent), c)
        ez = math.copysign(abs(s) ** (2.0 / exponent), s)
        ring.append([cx + rx * ex, y, cz + rz * ez])
    return ring


def _scaled_xz(x0, x1, z0, z1, scale):
    cx = (x0 + x1) * 0.5
    cz = (z0 + z1) * 0.5
    hx = abs(x1 - x0) * 0.5 * scale
    hz = abs(z1 - z0) * 0.5 * scale
    return cx - hx, cx + hx, cz - hz, cz + hz


def sections_for(part) -> list:
    kind = part[2]
    geom = part[3]
    if kind == "box":
        x0, x1, y0, y1, z0, z1 = geom
        span = min(abs(x1 - x0), abs(z1 - z0))
        height = abs(y1 - y0)
        collar = span < 1.8 and height > max(0.35, span * 1.4)
        scales = (1.18, 1.0, 1.0, 1.18) if collar else (0.985, 1.0, 1.0, 0.985)
        exponent = 2.4 if span < 0.7 else 3.6
        rings = []
        for i, scale in enumerate(scales):
            y = y0 + (y1 - y0) * (i / 3.0)
            sx0, sx1, sz0, sz1 = _scaled_xz(x0, x1, z0, z1, scale)
            rings.append(_super_rect(sx0, sx1, y, sz0, sz1, 16, exponent))
        return rings
    if kind == "cyl":
        cx, cz, y0, y1, r0, r1 = geom
        count = 20
        ts = (0.0, 0.18, 0.55, 0.82, 1.0)
        dome = r0 > r1 * 2.2
        rings = []
        for t in ts:
            y = y0 + (y1 - y0) * t
            if dome:
                radius = r1 + (r0 - r1) * math.sqrt(max(0.0, 1.0 - t * t))
            else:
                radius = r0 + (r1 - r0) * t
            if t <= 0.02 or t >= 0.98:
                radius *= 1.16
            ring = []
            for k in range(count):
                angle = 2.0 * math.pi * k / count
                ring.append([cx + radius * math.cos(angle), y, cz + radius * math.sin(angle)])
            rings.append(ring)
        return rings
    cx, cz, radius, half_w = geom
    xs = [cx - half_w, cx - half_w * 0.35, cx + half_w * 0.35, cx + half_w]
    scales = [1.12, 1.0, 1.0, 1.12]
    rings = []
    count = 16
    for x, scale in zip(xs, scales):
        ring = []
        radial = max(radius * scale, 1e-4)
        lift = max(0.0, radial - radius)
        for k in range(count):
            angle = 2.0 * math.pi * k / count
            y = radius + lift + radial * math.sin(angle)
            ring.append([x, y, cz + radial * math.cos(angle)])
        rings.append(ring)
    return rings


def emit_vibe(model: dict) -> str:
    slug = model["slug"]
    entity = f"https://qualia.poiesis.org/entities/{slug}"
    aabb_min, aabb_max = model_aabb(model)
    length = max(0.5, aabb_max[2] - aabb_min[2])
    width = max(0.5, aabb_max[0] - aabb_min[0])
    height = max(0.5, aabb_max[1] - aabb_min[1])
    lines = [
        f"// {model['title']}",
        "// TW-06 made-world artefact. DOM-AX-1: poiesis:hasPlantingSocket and poiesis:hasStockingSocket only.",
        "// No baked organism mesh. Basal contact y=0.0 m. +Y up, +Z forward.",
        'requires [capability("capability.invoke")];',
        "",
        'let dom_ax_1 = "poiesis:hasPlantingSocket poiesis:hasStockingSocket";',
        "",
    ]
    if model["portals"]:
        area = max(40.0, width * length)
        lines.append(
            'let portals = capability.invoke("qualia.openworld.compose_enterable_interior_exterior_portals", {'
            f"footprint_area_m2:{n(area)},storeys:{int(model['storeys'])},window_wall_ratio:0.34"
            "});"
        )
    if model["setback"]:
        lines.append(
            'let solar_envelope = capability.invoke("qualia.urbanism.solve_solar_setback_envelope_and_form_code", {'
            "lot_area_m2:960.0,boundary_setback_m:3.0,winter_solar_alt_deg:31.0,max_far:3.2"
            "});"
        )
    lines.append("")
    for part in model["parts"]:
        key = part[0]
        secs = sections_for(part)
        body = "[" + ",".join("[" + ",".join(vibe_vec(p) for p in ring) + "]" for ring in secs) + "]"
        lines.append(
            f'let m_{key} = capability.invoke("hypermedia.manifold.loft", {{sections:{body},interpolation:"cubic",samples:2,caps:true}});'
        )
    part_bits = []
    for part in model["parts"]:
        key, parent, _kind, _geom, rgb, rough, metal, semantic = part
        parent_txt = f',parent:"{parent}"' if parent else ""
        color = vibe_vec([rgb[0], rgb[1], rgb[2], 1.0])
        part_bits.append(
            "{"
            f'key:"{key}"{parent_txt},mesh:m_{key},semantic_id:"made:{semantic}#{key}",'
            f"color:{color},roughness:{n(rough)},metallic:{n(metal)},shading:\"smooth\""
            "}"
        )
    lines.append(
        'let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", '
        f'{{title:"{model["title"]}",parts:[{",".join(part_bits)}]}});'
    )
    if len(model["parts"]) > 80:
        lines.append(
            'let frame_mesh = capability.invoke("hypermedia.manifold.simplify", '
            '{mesh: assembly.mesh, mode: "decimate", target_triangles: 6000, max_error: 0.2});'
        )
    else:
        lines.append("let frame_mesh = assembly.mesh;")
    tint = model["tint"]
    lines += [
        'let unwrapped = capability.invoke("hypermedia.surface.unwrap_slim", { mesh: frame_mesh, iterations: 4 });',
        'let mikkt = capability.invoke("hypermedia.surface.compute_mikktspace", { mesh: frame_mesh, uvs: unwrapped.uvs });',
        'let surface_maps = capability.invoke("hypermedia.surface.synthesize_maps", {',
        f"    side: 512, seed: {int(model['seed'])}, tint: [{n(tint[0])},{n(tint[1])},{n(tint[2])}], contrast: 0.28, relief: 0.004,",
        "    bands: [8, 3], band_strength: 0.32, roughness: 0.45, metallic: 0.0800",
        "});",
        'let surface_pbr_set = capability.invoke("hypermedia.surface.pack_pbr_set", {',
        "    colour: surface_maps.colour, normal: surface_maps.normal, orm: surface_maps.orm",
        "});",
        'let bsdf = capability.invoke("hypermedia.surface.compile_bsdf_graph", {',
        '    closure: "principled_v2", '
        f"base_color: [{n(tint[0])},{n(tint[1])},{n(tint[2])}],",
        "    roughness: 0.42, metallic: 0.0800, ior: 1.5, coat_weight: 0.0, thin_film_nm: 0.0",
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
            f"swing_twist_rad:[0.2000,0.2000,-{n(swing)},{n(swing)}],"
            f"solver_regime:{0 if parent is None else 1},bone_length_m:{n(bone)},"
            f"segment_mass_kg:{n(mass)},epistemic_tier:1,confidence_q8:240"
            "}"
        )
    lines.append(
        'let skl2 = capability.invoke("hypermedia.kinetics.compile_skl2_rig", {'
        f'source: pbr_base, joints: [{",".join(joint_bits)}]}});'
    )
    bind_bits = []
    for index, joint in enumerate(model["joints"]):
        name = joint[0]
        bind_bits.append(
            "{"
            f'iri:"{entity}#{name}",world_position_m:[0.0,{n(index * 0.15)},0.0],'
            "world_rotor_wxyz:[1.0,0.0,0.0,0.0]"
            "}"
        )
    lines.append(f"let rig_binds = [{','.join(bind_bits)}];")
    lines += [
        'let base_skin = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        f'    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(max(1.2, height * 0.35))}, actor_group_iri: "{entity}#{model["joints"][0][0]}", context_iri: "{entity}"',
        "});",
    ]
    morph_bits = []
    for morph_index, morph in enumerate(model["morphs"]):
        delta = -0.012 if morph_index else 0.01
        morph_bits.append(
            "{"
            f'iri:"{entity}#morph_{morph}",deltas:[{{vertex:{morph_index},position_m:[0.0,{n(delta)},0.0]}},'
            f"{{vertex:{morph_index + 1},position_m:[0.0,{n(delta * 0.5)},0.004]}}]"
            "}"
        )
    lines += [
        'let skinned = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        f'    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(max(1.2, height * 0.35))}, actor_group_iri: "{entity}#{model["joints"][0][0]}", context_iri: "{entity}",',
        f"    morph_targets: [{','.join(morph_bits)}]",
        "});",
        'let pheno_compact = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {',
        f"    source: base_skin.mesh, steps: 2, step_s: 0.02, mass_kg: {n(model['mass'] * 0.92)}, rest_height_m: {n(height)},",
        "    pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: -0.01, initial_spring_velocity_m_s: 0.0",
        "});",
        'let pheno_heavy = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {',
        f"    source: base_skin.mesh, steps: 2, step_s: 0.02, mass_kg: {n(model['mass'] * 1.08)}, rest_height_m: {n(height)},",
        "    pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: 0.008, initial_spring_velocity_m_s: 0.0",
        "});",
    ]
    afford_bits = []
    anchor = model["joints"][min(1, len(model["joints"]) - 1)][0]
    for trigger in model["triggers"]:
        afford_bits.append(
            "{"
            f'action_iri:"{entity}#{trigger}",anchor_joint_iri:"{entity}#{anchor}",'
            'capability_iri:"https://qualia.poiesis.org/ontology#CivicTrigger",'
            f'topic_iri:"https://qualia.poiesis.org/topic/{trigger}",category:"physical"'
            "}"
        )
    lines += [
        'let eont_10d = capability.invoke("qualia.manifold.compile_ssm1_and_eont_affordances", {',
        "    source: skl2.container_10d,",
        f'    taxon_iri: "{entity}",',
        "    envelope: {",
        f"        length_m: [{n(length * 0.5)}, {n(length * 1.4)}],",
        f"        width_m: [{n(width * 0.5)}, {n(width * 1.4)}],",
        f"        height_m: [{n(height * 0.5)}, {n(height * 1.4)}],",
        f"        mass_kg: [{n(model['mass'] * 0.6)}, {n(model['mass'] * 1.6)}]",
        "    },",
        f"    frame_mass_kg: {n(model['mass'])},",
        "    phenotypes: [",
        f"        {{ mesh: base_skin.mesh, mass_kg: {n(model['mass'])} }},",
        f"        {{ mesh: pheno_compact.mesh, mass_kg: {n(model['mass'] * 0.92)} }},",
        f"        {{ mesh: pheno_heavy.mesh, mass_kg: {n(model['mass'] * 1.08)} }}",
        "    ],",
        "    mode_count: 2,",
        f"    affordances: [{','.join(afford_bits)}],",
        "    developmental_keyframes: [",
        "        { age_days: 0.0, stage: 1, crown_scale: 1.0, trunk_scale: 1.0, lai_multiplier: 1.0 },",
        "        { age_days: 3650.0, stage: 2, crown_scale: 1.0, trunk_scale: 1.0, lai_multiplier: 1.0 }",
        "    ]",
        "});",
        'let gtop_res = capability.invoke("qualia.topology.harbour_gtop_geometry_graphs", {',
        "    source: base_skin.mesh,",
        f'    geometry_iri: "{entity}#gtop",',
        '    metric_regime: "Euclidean",',
        "    graphs: [{",
        f'        graph_iri: "{entity}#socket_entry_threshold_socket_planting",',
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
            f'name:"{clip}",start_time:{n(index * 0.15)},end_time:{n(1.2 + index * 0.1)},weight:1.0,'
            'blend_mode:"replace",start_val:[0.0,0.0,0.0],end_val:[0.0,'
            f"{n(0.08 + index * 0.01)},0.0],transition:\"sine\""
            "}"
        )
    lines += [
        'let xpbd_state = capability.invoke("hypermedia.kinetics.step_island_xpbd", {',
        "    bodies: [",
        '        { id: "datum", position: [0.0, 0.2, 0.0], velocity: [0.0, 0.0, 0.0], radius: 0.4, inv_mass: 0.0 },',
        '        { id: "mechanism", position: [0.0, 1.0, 0.4], velocity: [0.0, 0.0, 0.05], radius: 0.3, inv_mass: 0.02 }',
        "    ],",
        "    area_override: { bounds_min: [-40.0, -2.0, -40.0], bounds_max: [40.0, 80.0, 40.0], gravity: [0.0, -9.81, 0.0], linear_damping: 0.2, wind: [0.4, 0.0, 0.1] },",
        "    dt: 0.016, steps: 4, substeps: 2, ground_y: 0.0",
        "});",
        'let nla_eval = capability.invoke("hypermedia.kinetics.evaluate_nla_channelbag", {',
        f"    strips: [{','.join(strips)}],",
        "    eval_time: 0.6",
        "});",
        'let kf_track = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {',
        "    keyframes: [",
        "        { time: 0.0, value: [0.0, 0.0, 0.0] },",
        "        { time: 0.6, value: [0.0, 0.25, 0.0] },",
        "        { time: 1.2, value: [0.0, 0.0, 0.0] }",
        "    ],",
        '    fps: 24, duration: 1.2, easing: "smoothstep", property: "rotation"',
        "});",
        'let ik_chain = capability.invoke("hypermedia.kinetics.solve_two_bone_ik", {',
        "    root: [0.0, 0.2, 0.0], target: [0.4, 0.9, 0.6], pole: [0.0, 1.4, 0.2], upper_length: 0.55, lower_length: 0.5",
        "});",
        'let motor_fti = capability.invoke("hypermedia.kinetics.interpolate_motor_fti", {',
        "    prev_position: [0.0, 0.0, 0.0], prev_rotation: [0.0, 0.0, 0.0, 1.0],",
        "    curr_position: [0.0, 0.01, 0.05], curr_rotation: [0.0, 0.0436, 0.0, 0.9990], alpha: 0.5, teleport: false",
        "});",
        'let lod1_mesh = capability.invoke("hypermedia.manifold.simplify", { mesh: frame_mesh, mode: "decimate", target_triangles: 900, max_error: 0.08 });',
        'let lod2_mesh = capability.invoke("hypermedia.manifold.simplify", { mesh: frame_mesh, mode: "decimate", target_triangles: 320, max_error: 0.16 });',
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
        'let material_m64 = capability.invoke("hypermedia.geodesy.compile_m64", {',
        f"    origin_lat_lon: [{n(model['lat'])}, {n(model['lon'])}], base_elevation_m: {n(model['elev'])}, grid_side: 16, record_mode: \"strata\",",
        "    strokes: [",
        '        { op: "raise", x: 8.0, y: 8.0, radius: 4.0, strength: 0.06, falloff: "gaussian" },',
        '        { op: "smooth", x: 8.0, y: 8.0, radius: 6.0, strength: 0.2, falloff: "gaussian" }',
        "    ]",
        "});",
        'let field_emf = capability.invoke("hypermedia.electromagnetics.compile_emf", {',
        "    origin: [-4.0, 0.0, -4.0], voxel_size: 2.0, grid_dims: [4, 4, 4], epoch_s: 1554076800.0,",
        "    sources: [{ position: [0.0, 1.5, 0.5], e_amplitude: [3.0, 2.4, 1.6], wavelength_nm: 555.0, phase: 0.0, stokes: [0.08, 0.0, 0.0] }],",
        '    dipoles: [{ position: [0.0, 1.0, 0.0], dipole_moment: [0.01, 0.02, 0.01], carrier_hz: 900000000.0, potential_v: 24.0, label: "civic_service_bus" }],',
        f'    constitutive: {{ epsilon_r: 5.2, mu_r: 1.0, conductivity_s_per_m: 0.02, model: "made_world_civic_shell", label: "{slug} emf" }}',
        "});",
        'let spectral_slice = capability.invoke("hypermedia.electromagnetics.render_spectral_slice", { emf: field_emf, axis: "z", slice_index: 1, width: 128, height: 128, exposure: 1.2 });',
        'let spectral_slice_png = capability.invoke("hypermedia.radiance.encode_rgba_png", { image: spectral_slice });',
        f'let tone_low = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {n(model["hz"][0])}, sample_rate: 48000, frames: 2400, amplitude: 0.18 }});',
        f'let tone_high = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {n(model["hz"][1])}, sample_rate: 48000, frames: 1800, amplitude: 0.1 }});',
        'let tone_filtered = capability.invoke("hypermedia.acoustics.filter_biquad", { audio: tone_low, mode: "lowpass", cutoff_hz: 900.0, q: 0.7, gain_db: 0.0 });',
        'let mixed_cue = capability.invoke("hypermedia.acoustics.mix_tracks", {',
        "    tracks: [",
        "        { audio: tone_filtered, gain: 0.75, offset_seconds: 0.0, fade_in_seconds: 0.01, fade_out_seconds: 0.03 },",
        "        { audio: tone_high, gain: 0.3, offset_seconds: 0.02, fade_in_seconds: 0.0, fade_out_seconds: 0.02 }",
        "    ],",
        "    master_gain: 0.6",
        "});",
        'let cue_qac = capability.invoke("hypermedia.acoustics.encode_aac", {',
        f'    audio: mixed_cue, bitrate: 64000, format: "qac", species_id: "{slug}", cue_profile: "acoustic_pcm_stft_hoa_modal_v1"',
        "});",
        'let vbc = capability.invoke("qualia.vibe.decompile_merge_and_legislate_cof", {',
        '    op: "compile_vibe_bytecode",',
        '    parameters: { source: "actuation.vibe" }',
        "});",
        "let mut asset = { files: [",
        f'    {{ key: "{slug}.10d", resource: assembly.container_10d }},',
        f'    {{ key: "{slug}-pbr.10d", resource: eont_10d.container_10d }},',
        *(
            ['    { key: "pbr-texture-anchor.10d", resource: pbr_base },']
            if slug == "canberra-metro-lrv-tram"
            else []
        ),
        "    { key: \"lods/lod0.10d\", resource: skinned.container_10d },",
        "    { key: \"lods/lod1.10d\", resource: lod1_10d },",
        "    { key: \"lods/lod2.10d\", resource: lod2_10d },",
        "    { key: \"lods/impostor.10d\", resource: impostor.asset },",
        f'    {{ key: "{slug}-gtop.q42", resource: gtop_res.gtop }},',
        f'    {{ key: "{slug}-material.m64", resource: material_m64 }},',
        f'    {{ key: "{slug}-field.emf", resource: field_emf }},',
        f'    {{ key: "{slug}-cue.qac", resource: cue_qac }},',
        "    { key: \"actuation.vbc\", resource: vbc },",
        "    { key: \"surface-albedo.png\", resource: surface_pbr_set.colour },",
        "    { key: \"surface-normal.png\", resource: surface_pbr_set.normal },",
        "    { key: \"surface-orm.png\", resource: surface_pbr_set.orm },",
        "    { key: \"spectral-slice.png\", resource: spectral_slice_png },",
        "    { key: \"turnaround.png\", resource: assembly.turntable_png },",
        "    { key: \"blueprint.svg\", resource: assembly.blueprint_svg }",
        "] };",
        "",
    ]
    return repair_pass4_vibe("\n".join(lines) + "\n")


def emit_actuation(model: dict) -> str:
    slug = model["slug"]
    entity = f"https://qualia.poiesis.org/entities/{slug}"
    triggers = " ".join(model["triggers"])
    return f"""import "vibe:0.1/math" as math;
requires [capability("capability.invoke")];

// {slug} runtime actuation. Hooks: on_spawn, on_tick, on_trigger, on_macro, summarize_observation.

pure fn clamp(x: f64, lo: f64, hi: f64) -> f64 {{
    if x < lo {{ return lo; }}
    if x > hi {{ return hi; }}
    return x;
}}

pure fn on_spawn(terrain_y: f64, epoch_year: f64) {{
    return {{
        entity_iri: "{entity}",
        domain: "made_world",
        grounded_datum_y_m: terrain_y,
        mechanism_state: "rest",
        epoch_year: clamp(epoch_year, {float(model["epoch_from"])}, {float(model["epoch_to"])}),
        non_violent: true
    }};
}}

pure fn on_tick(speed_ms: f64, time_s: f64, load_01: f64) {{
    let two_pi = 6.283185307179586;
    let pulse = 0.5 + 0.5 * math.sin(two_pi * 0.3 * time_s);
    return {{
        mechanism_pulse: pulse,
        morph_primary: clamp(load_01, 0.0, 1.0),
        clip_motion: clamp(speed_ms, 0.0, 12.0)
    }};
}}

pure fn on_trigger(trigger_id: f64, distance_m: f64) {{
    let near_gate = if distance_m < 18.0 {{ 1.0 }} else {{ 0.0 }};
    return {{
        trigger_id: trigger_id,
        proximity: near_gate,
        named_triggers: "{triggers}",
        non_violent: true
    }};
}}

pure fn on_macro(macro_id: f64, daylight_01: f64) {{
    return {{
        macro_id: macro_id,
        lamp_emissive: 1.0 - clamp(daylight_01, 0.0, 1.0),
        epoch_blend: clamp(daylight_01, 0.0, 1.0)
    }};
}}

pure fn summarize_observation(load_01: f64, visitors: f64) {{
    return {{
        entity_iri: "{entity}",
        asset_class: "prop_structure",
        load_01: clamp(load_01, 0.0, 1.0),
        visitor_count: visitors,
        summary: "{slug} grounded at y=0; triggers {triggers}"
    }};
}}

let sample_spawn = on_spawn(0.0, {float(model["epoch_from"])});
let sample_tick = on_tick(0.0, 1.0, 0.2);
let sample_trigger = on_trigger(1.0, 8.0);
let sample_macro = on_macro(1.0, 0.4);
let sample_summary = summarize_observation(0.3, 4.0);
"""


def emit_ontology(model: dict) -> dict[str, str]:
    slug = model["slug"]
    entity = f"https://qualia.poiesis.org/entities/{slug}"
    title = model["title"]
    sockets = "\n".join(
        f"    poiesis:hasSocket <{entity}#{name}> ;" for name in ("socket_entry_threshold", "socket_story_plaque", "socket_planting_aref")
    )
    index = f"""@prefix poiesis: <https://qualia.poiesis.org/ontology#> .
@prefix dct: <http://purl.org/dc/terms/> .

<{entity}> a poiesis:EngineeredArtefact ;
    dct:title "{title}" ;
    poiesis:primaryArtefact <{entity}#artefact> .
"""
    artefact = f"""@prefix poiesis: <https://qualia.poiesis.org/ontology#> .
@prefix dct: <http://purl.org/dc/terms/> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<{entity}> a poiesis:CivicStructure ;
    dct:title "{title}" ;
    poiesis:hasPlantingSocket <{entity}#socket-planting-aref> ;
    poiesis:hasStockingSocket <{entity}#socket-stocking-aref> ;
{sockets}
    poiesis:curbMassKg "{model["mass"]}"^^xsd:decimal ;
    poiesis:groundContact "plinth_or_tyre_y_0" ;
    poiesis:epochFrom {model["epoch_from"]} ;
    poiesis:epochTo {model["epoch_to"]} .
"""
    shapes = f"""@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix poiesis: <https://qualia.poiesis.org/ontology#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<{entity}#StructureShape> a sh:NodeShape ;
    sh:targetNode <{entity}> ;
    sh:property [ sh:path poiesis:hasPlantingSocket ; sh:minCount 1 ] ;
    sh:property [ sh:path poiesis:hasStockingSocket ; sh:minCount 1 ] ;
    sh:property [ sh:path poiesis:curbMassKg ; sh:minCount 1 ; sh:datatype xsd:decimal ] .
"""
    return {
        "index.n3": index,
        "artefact.n3": artefact,
        "shapes.shacl.ttl": shapes,
        "custodianship-charter.n3": scaffold.render_custodianship_charter_n3(slug, "made_world", title),
    }


def emit_plenum(model: dict) -> dict:
    slug = model["slug"]
    plenum = scaffold.render_plenum_manifest(slug, "made_world", "prop_structure", model["title"], mass_kg=model["mass"], joint_count=len(model["joints"]))
    aabb_min, aabb_max = model_aabb(model)
    span = max(aabb_max[i] - aabb_min[i] for i in range(3))
    plenum["spatial_topology"]["aabb_min_m"] = aabb_min
    plenum["spatial_topology"]["aabb_max_m"] = aabb_max
    plenum["spatial_topology"]["bounding_sphere_m"] = round(span * 0.75, 3)
    clips = {}
    for clip in model["clips"]:
        clips[clip] = {"duration_s": 1.4, "looping": True, "stride_m": 0.0}
    plenum["kinematics_animation"]["state_graph"] = {"default_clip": model["clips"][0], "clips": clips}
    plenum["kinematics_animation"]["rig"]["joint_count"] = len(model["joints"])
    plenum["interactions_affordances"]["trigger_volumes"] = [
        {"id": name, "shape": "sphere", "radius_m": 16.0, "kind": "civic_trigger"} for name in model["triggers"]
    ]
    plenum["interactions_affordances"]["smart_object_slots"] = [
        {"affordance_iri": "poiesis:EnterablePortal", "id": "socket_entry_threshold", "max_concurrent": 8},
        {"affordance_iri": "poiesis:hasPlantingSocket", "id": "socket_planting_aref", "max_concurrent": 4},
        {"affordance_iri": "poiesis:hasStockingSocket", "id": "socket_stocking_aref", "max_concurrent": 2},
        {"affordance_iri": "poiesis:StoryCapsule", "id": "socket_story_plaque", "max_concurrent": 1},
    ]
    clock = {"valid_from_year": model["epoch_from"], "valid_to_year": model["epoch_to"]}
    if model.get("valid_note"):
        clock["valid_from"] = model["valid_note"]
    plenum["persistence_provenance"]["historical_epoch_clock"] = clock
    plenum["sensory_spectral_acoustic"]["acoustic_profile"]["cues"][0]["entry"] = f"dist/{slug}-cue.qac"
    return plenum


def emit_readme(model: dict) -> str:
    return f"""# {model["title"]}

Standalone made-world model (`{model["slug"]}`), one directory, one artefact.

{model["blurb"]}

{model["reference"]}

Authored geometric interpretation. Basal contact on y = 0.0 m, +Y up, +Z forward. Manufactured parts only. Planting and stocking sockets are `poiesis:hasPlantingSocket` and `poiesis:hasStockingSocket` references; this folder does not bake organisms or natural terrain.

Custodianship stays with natural persons and community stewards under human rights, human dignity, human agency, moral rights, and the Permissive Commons. REQ-CIVICS-001 keeps government civic readings distinct from people-led civics. License: CC-BY-NC-ND-4.0.

Copyright (c) 2026 Timothy Charles Holborn.
"""


def emit_manifest(model: dict) -> str:
    text = scaffold.render_manifest_yaml(model["slug"], "made_world", model["title"])
    return text.replace("fiction: false", "fiction: true", 1)


def write_sources(model: dict) -> Path:
    slug = model["slug"]
    root = POIESIS / slug
    if root.exists():
        # Only continue when this generator already owns the tree (synth.project packet mark).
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
    (root / "dossier" / "claims.json").write_text(json.dumps(claims, indent=2) + "\n", encoding="utf-8")
    (root / "manifest.q42.yaml").write_text(emit_manifest(model), encoding="utf-8")
    (root / "README.md").write_text(emit_readme(model), encoding="utf-8")
    (root / ".gitignore").write_text("target/\n*.tmp\n*.log\n.synth/\n__pycache__/\n", encoding="utf-8")
    project = {
        "schema": "synth.project/v2",
        "name": slug,
        "domain": "made_world",
        "work_packet": PACKET,
        "entity_iri": f"https://qualia.poiesis.org/entities/{slug}",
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
    tail = ((completed.stdout or "") + "\n" + (completed.stderr or ""))[-4000:]
    if completed.returncode != 0:
        print(tail)
        raise RuntimeError(f"command failed ({completed.returncode}): {args[0]} {args[1] if len(args)>1 else ''}")
    if tail.strip():
        print(tail[-1500:])


def install_export(model: dict, export_dir: Path, hmc_path: Path) -> None:
    slug = model["slug"]
    dist = POIESIS / slug / "dist"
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
    root = POIESIS / slug
    for source_name, out_name in (("index.n3", "index.q42"), ("artefact.n3", "artefact.q42")):
        out = run_dir / out_name
        run_cmd(
            [str(SYNTH), "compile", "--source", str(root / "ontology" / source_name), "--out", str(out), "--format", "n3"],
            timeout=180,
        )
        shutil.copy2(out, root / "dist" / out_name)


def preview_model(model: dict, run_dir: Path) -> None:
    slug = model["slug"]
    root = POIESIS / slug
    asset = root / "dist" / f"{slug}.10d"
    out = run_dir / "preview"
    preview_cmd = [str(SYNTH), "preview", "--asset", str(asset), "--out", str(out)]
    preview_timeout = 420 if slug == "canberra-metro-lrv-tram" else 240
    run_cmd(preview_cmd, timeout=preview_timeout)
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
        if not (previews / name).is_file():
            fallback = root / "dist" / name
            if fallback.is_file():
                shutil.copy2(fallback, previews / name)
    receipt = previews / "review-receipt.json"
    if receipt.is_file():
        doc = json.loads(receipt.read_text(encoding="utf-8"))
        doc["work_packet"] = PACKET
        doc["slug"] = slug
        doc["inspected_by_generator"] = False
        receipt.write_text(json.dumps(doc, indent=2) + "\n", encoding="utf-8")


def produce_model(model: dict) -> None:
    slug = model["slug"]
    root = write_sources(model)
    stamp = datetime.now(timezone.utc).strftime("%Y%m%d-%H%M%S-%f")
    run_dir = RUNS / f"tw06-{slug}-{stamp}"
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
        timeout=900 if slug == "canberra-metro-lrv-tram" else 420,
    )
    install_export(model, export_dir, hmc)
    compile_q42(model, run_dir)
    preview_model(model, run_dir)
    print(f"installed {root}")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Generate TW-06 Canberra cityscape repositories")
    parser.add_argument("--only", default="", help="Comma-separated slugs")
    parser.add_argument("--sources-only", action="store_true")
    args = parser.parse_args(argv)
    if not SYNTH.is_file():
        print(f"missing {SYNTH}")
        return 1
    selected = {item.strip() for item in args.only.split(",") if item.strip()}
    models = [model for model in canberra_models() if not selected or model["slug"] in selected]
    if len(models) != (len(selected) or 10):
        print("unknown slug in --only")
        return 1
    failures = []
    for model in models:
        print(f"== {model['slug']}", flush=True)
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
