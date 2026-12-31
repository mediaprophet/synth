#!/usr/bin/env python3
"""TW-15: fourteen standalone northern showgrounds and public foreshore precincts.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

One manufactured model per directory. Writes only the slugs owned by TW-15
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

SYNTH = Path(r"C:\github\synth\target-prod\debug\synth.exe")
RUNS = Path(r"C:\github\synth\target-prod\runs")
POIESIS = Path(r"C:\github\poiesis")
PACKET = "TW-15"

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


def _beam(key, parent, geom, rgb, rough, metal, semantic):
    # geom: x0,y0,z0,x1,y1,z1, half_thickness, half_width
    return (key, parent, "beam", geom, rgb, rough, metal, semantic)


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
PINK = (0.93, 0.15, 0.42)
BRICK = (0.62, 0.26, 0.18)
TERRACOTTA = (0.78, 0.40, 0.24)
TIMBER = (0.56, 0.36, 0.20)
GALV = (0.73, 0.75, 0.77)
AQUA = (0.16, 0.62, 0.66)
CREAM = (0.90, 0.84, 0.72)


def civic_kit(parent, z_face, y0, door_rgb, gate_rgb, swing=True):
    """Hinged doors, optional swing-gate leaves, plaque, and empty AREF pads."""
    parts = [
        _box("entry_door_leaf_l", parent, (-1.28, -0.06, y0, y0 + 2.35, z_face, z_face + 0.16), door_rgb, 0.52, 0.08, "EntryDoor"),
        _box("entry_door_leaf_r", parent, (0.06, 1.28, y0, y0 + 2.35, z_face, z_face + 0.16), door_rgb, 0.52, 0.08, "EntryDoor"),
        _box("story_plaque", parent, (1.85, 2.75, 0.0, 1.35, z_face + 0.35, z_face + 0.52), CREAM, 0.5, 0.06, "StoryPlaque"),
        _box("planter_socket_a", parent, (-6.5, -4.8, 0.0, 0.7, z_face + 0.45, z_face + 2.05), (0.40, 0.30, 0.22), 0.82, 0.04, "PlanterSocket"),
        _box("planter_socket_b", parent, (4.8, 6.5, 0.0, 0.7, z_face + 0.45, z_face + 2.05), (0.40, 0.30, 0.22), 0.82, 0.04, "PlanterSocket"),
        _box("vehicle_bay_pad", parent, (-9.4, -4.5, 0.0, 0.1, z_face + 2.7, z_face + 8.4), CONCRETE, 0.9, 0.03, "VehicleBay"),
        _box("companion_bay_pad", parent, (3.5, 6.5, 0.0, 0.08, z_face + 2.5, z_face + 5.1), (0.76, 0.73, 0.66), 0.88, 0.02, "StockingSocket"),
    ]
    gz = z_face + 1.2
    parts.append(_cyl("gate_post_l", parent, (-2.6, gz, 0.0, y0 + 2.2, 0.12, 0.14), gate_rgb, 0.42, 0.55, "GatePost"))
    parts.append(_cyl("gate_post_r", parent, (2.6, gz, 0.0, y0 + 2.2, 0.12, 0.14), gate_rgb, 0.42, 0.55, "GatePost"))
    if swing:
        parts.append(_box("entry_gate_leaf_l", "gate_post_l", (-2.45, -0.12, 0.28, 1.65, gz - 0.08, gz + 0.06), gate_rgb, 0.4, 0.5, "EntryGate"))
        parts.append(_box("entry_gate_leaf_r", "gate_post_r", (0.12, 2.45, 0.28, 1.65, gz - 0.08, gz + 0.06), gate_rgb, 0.4, 0.5, "EntryGate"))
    parts.append(
        _beam(
            "entry_sign_beam",
            "gate_post_l",
            (-2.6, y0 + 2.38, gz, 2.6, y0 + 2.38, gz, 0.16, 0.28),
            gate_rgb,
            0.4,
            0.35,
            "EntrySign",
        )
    )
    return parts


def arena_rails(prefix, x0, x1, z0, z1, y_base, y_top, rgb, parent, gap=2.6):
    t = 0.14
    rough, metal, sem = 0.45, 0.55, "ArenaRail"
    return [
        _box(f"{prefix}_rail_w", parent, (x0, x0 + t, y_base, y_top, z0, z1), rgb, rough, metal, sem),
        _box(f"{prefix}_rail_e", parent, (x1 - t, x1, y_base, y_top, z0, z1), rgb, rough, metal, sem),
        _box(f"{prefix}_rail_s", parent, (x0, x1, y_base, y_top, z0, z0 + t), rgb, rough, metal, sem),
        _box(f"{prefix}_rail_nl", parent, (x0, -gap, y_base, y_top, z1 - t, z1), rgb, rough, metal, sem),
        _box(f"{prefix}_rail_nr", parent, (gap, x1, y_base, y_top, z1 - t, z1), rgb, rough, metal, sem),
    ]


def hinge_joints(mass, extra):
    return [
        ("datum", None, 0.04, 6.0, round(mass * 0.5, 1)),
        ("gate_l", 0, 1.2, 1.6, 42.0),
        ("gate_r", 0, 1.2, 1.6, 42.0),
        ("door_l", 0, 1.05, 2.2, 36.0),
        ("door_r", 0, 1.05, 2.2, 36.0),
        extra,
    ]


def show_clips(*extra):
    return [*extra, "entry_portal_doors_open_close", "ventilation_or_sun_louvre_track", "gate_swing_open_close"]


def show_triggers(*extra):
    return [
        *extra,
        "trigger_showground_gate_check_in",
        "trigger_portal_enter_pavilion",
        "trig_portal_enter_interior",
        "trigger_lookout_or_oval_pause",
        "trig_story_capsule_anchor",
        "trig_inspect_stewardship_charter",
        "trigger_dusk_architectural_lighting",
        "trigger_steward_charter_inspect",
    ]


def validate_model(model: dict) -> None:
    keys: list[str] = []
    for part in model["parts"]:
        key, parent, kind, geom = part[0], part[1], part[2], part[3]
        if not str(key).isidentifier():
            raise RuntimeError(f"{model['slug']} bad key {key}")
        if key in keys:
            raise RuntimeError(f"{model['slug']} duplicate {key}")
        if parent is not None and parent not in keys:
            raise RuntimeError(f"{model['slug']} {key} missing parent {parent}")
        if kind == "box":
            x0, x1, y0, y1, z0, z1 = geom
            if not (x1 > x0 + 1e-4 and y1 > y0 + 1e-4 and z1 > z0 + 1e-4 and y0 >= -1e-6):
                raise RuntimeError(f"{model['slug']} {key} bad box {geom}")
        elif kind == "cyl":
            _cx, _cz, y0, y1, r0, r1 = geom
            if not (y1 > y0 + 1e-4 and r0 > 0 and r1 > 0 and y0 >= -1e-6):
                raise RuntimeError(f"{model['slug']} {key} bad cyl {geom}")
        elif kind == "beam":
            _x0, y0, _z0, _x1, y1, _z1, hu, hs = geom
            if hu <= 0 or hs <= 0 or y0 < -1e-6 or y1 < -1e-6 or min(y0, y1) - hu < -0.02:
                raise RuntimeError(f"{model['slug']} {key} bad beam {geom}")
        else:
            raise RuntimeError(f"{model['slug']} unsupported kind {kind}")
        keys.append(key)
    if not model["parts"] or model["parts"][0][1] is not None:
        raise RuntimeError(f"{model['slug']} needs one grounded root part")
    for index, joint in enumerate(model["joints"]):
        parent = joint[1]
        if parent is not None and (type(parent) is not int or parent < 0 or parent >= index):
            raise RuntimeError(f"{model['slug']} joint {joint[0]} bad parent")


def _pack(slug, title, blurb, reference, tint, seed, mass, lat, lon, elev, parts, extra_joint, clips, triggers, morphs, hz, storeys=1):
    return _model(
        slug=slug,
        title=title,
        blurb=blurb,
        reference=reference,
        tint=tint,
        seed=seed,
        mass=mass,
        coat=0.04,
        lat=lat,
        lon=lon,
        elev=elev,
        epoch_from=2013,
        epoch_to=2026,
        portals=True,
        setback=False,
        storeys=storeys,
        hz=hz,
        clips=clips,
        triggers=triggers,
        morphs=morphs,
        joints=hinge_joints(mass, extra_joint),
        parts=parts,
    )


def parts_coffs():
    y0 = 0.30
    zf = 12.5
    parts = [
        _box("foundation_plinth", None, (-17.5, 17.5, 0.0, y0, -15.5, 13.4), CONCRETE, 0.86, 0.04, "FoundationPlinth"),
        _box("grandstand_base", "foundation_plinth", (-12.0, 12.0, y0, 1.55, -13.6, -6.4), (0.80, 0.82, 0.84), 0.68, 0.06, "Grandstand"),
        _box("grandstand_tier", "grandstand_base", (-11.0, 11.0, 1.55, 3.05, -13.6, -8.4), WHITE, 0.55, 0.06, "Grandstand"),
        _box("grandstand_roof", "grandstand_tier", (-13.2, 13.2, 3.3, 3.8, -14.4, -5.4), GALV, 0.36, 0.64, "RoofCanopy"),
        _box("amenities_block", "foundation_plinth", (8.6, 14.8, y0, 3.3, -3.6, 1.6), CREAM, 0.6, 0.05, "AmenitiesBlock"),
        _box("amenities_roof", "amenities_block", (8.2, 15.2, 3.3, 3.75, -4.0, 2.0), (0.16, 0.42, 0.62), 0.4, 0.22, "RoofCanopy"),
        _cyl("light_tower_l", "foundation_plinth", (-15.4, -11.0, y0, 8.6, 0.22, 0.28), GALV, 0.4, 0.7, "LightTower"),
        _box("lamp_head_l", "light_tower_l", (-16.3, -14.5, 8.35, 8.85, -11.7, -10.3), (0.93, 0.90, 0.68), 0.32, 0.4, "FloodLamp"),
        _cyl("light_tower_r", "foundation_plinth", (15.4, -11.0, y0, 8.6, 0.22, 0.28), GALV, 0.4, 0.7, "LightTower"),
        _box("lamp_head_r", "light_tower_r", (14.5, 16.3, 8.35, 8.85, -11.7, -10.3), (0.93, 0.90, 0.68), 0.32, 0.4, "FloodLamp"),
    ]
    parts += arena_rails("arena", -14.2, 14.2, -5.2, 10.6, 0.85, 1.7, GALV, "foundation_plinth")
    parts += civic_kit("foundation_plinth", zf, y0, TIMBER, (0.12, 0.36, 0.58))
    return parts


def parts_bellingen():
    y0 = 0.24
    zf = 12.2
    parts = [_box("foundation_plinth", None, (-14.0, 14.0, 0.0, y0, -14.0, 13.2), (0.62, 0.58, 0.50), 0.8, 0.04, "FoundationPlinth")]
    radius = 5.15
    posts = []
    for index in range(8):
        angle = math.radians(index * 45.0 + 22.5)
        posts.append((radius * math.cos(angle), radius * math.sin(angle)))
    for index, (cx, cz) in enumerate(posts):
        parts.append(_cyl(f"oct_post_{index}", "foundation_plinth", (cx, cz, y0, 4.35, 0.16, 0.2), TIMBER, 0.55, 0.08, "OctagonPost"))
        nx, nz = posts[(index + 1) % 8]
        parts.append(
            _beam(f"oct_wall_{index}", f"oct_post_{index}", (cx, 2.35, cz, nx, 2.35, nz, 1.35, 0.08), CREAM, 0.62, 0.05, "OctagonWall")
        )
        parts.append(
            _beam(f"oct_roof_{index}", f"oct_post_{index}", (cx, 4.35, cz, 0.0, 7.15, 0.0, 0.1, 0.22), GALV, 0.34, 0.62, "OctagonRoof")
        )
    parts.append(_cyl("roof_finial", "oct_post_0", (0.0, 0.0, 7.15, 7.85, 0.14, 0.06), BRONZE, 0.4, 0.45, "RoofFinial"))
    parts += arena_rails("arena", -9.4, 9.4, -9.4, 9.6, 0.7, 1.45, WHITE, "foundation_plinth", gap=2.4)
    parts += civic_kit("foundation_plinth", zf, y0, TIMBER, (0.55, 0.34, 0.18))
    return parts


def parts_karuah():
    y0 = 0.26
    zf = 11.4
    parts = [
        _box("foundation_plinth", None, (-16.5, 14.0, 0.0, y0, -13.0, 12.2), CONCRETE, 0.84, 0.04, "FoundationPlinth"),
        _box("river_deck", "foundation_plinth", (-16.2, -8.4, y0, 0.58, -11.5, 9.5), TIMBER, 0.62, 0.08, "RiverDeck"),
        _box("river_rail", "river_deck", (-16.2, -15.9, 0.58, 1.35, -11.5, 9.5), TIMBER, 0.58, 0.08, "DeckRail"),
        _box("amenities_block", "foundation_plinth", (3.2, 10.4, y0, 3.15, -5.2, 1.4), CREAM, 0.6, 0.05, "AmenitiesBlock"),
        _box("amenities_roof", "amenities_block", (2.8, 10.8, 3.15, 3.6, -5.6, 1.8), (0.25, 0.40, 0.34), 0.45, 0.12, "RoofCanopy"),
    ]
    for index, zz in enumerate((-9.0, -4.5, 0.0, 4.5, 8.0)):
        parts.append(_cyl(f"deck_bollard_{index}", "river_deck", (-12.2, zz, 0.58, 1.25, 0.1, 0.12), GALV, 0.4, 0.5, "Bollard"))
    parts += arena_rails("camp", -7.2, 12.2, -10.5, 8.8, 0.75, 1.4, GALV, "foundation_plinth")
    parts += civic_kit("foundation_plinth", zf, y0, TIMBER, (0.7, 0.12, 0.1), swing=False)
    parts.append(_cyl("boom_post", "foundation_plinth", (-3.4, zf + 1.25, 0.0, 1.55, 0.16, 0.18), GALV, 0.4, 0.6, "BoomPost"))
    parts.append(_box("boom_arm", "boom_post", (-3.15, 3.3, 1.18, 1.36, zf + 1.12, zf + 1.34), RED, 0.45, 0.2, "BoomArm"))
    parts.append(_box("boom_tip", "boom_arm", (3.3, 4.15, 1.18, 1.36, zf + 1.12, zf + 1.34), WHITE, 0.4, 0.15, "BoomArm"))
    return parts


def parts_moree():
    y0 = 0.22
    zf = 13.0
    parts = [
        _box("foundation_plinth", None, (-20.0, 18.0, 0.0, y0, -14.0, 14.0), (0.78, 0.72, 0.60), 0.84, 0.04, "FoundationPlinth"),
        _box("grandstand_base", "foundation_plinth", (-16.5, 8.5, y0, 1.15, -12.2, -6.8), CREAM, 0.66, 0.05, "Grandstand"),
        _box("grandstand_roof", "grandstand_base", (-17.4, 9.2, 2.15, 2.55, -12.8, -6.0), GALV, 0.38, 0.6, "RoofCanopy"),
        _box("stand_back", "grandstand_base", (-16.0, 8.0, 1.15, 2.15, -12.2, -10.4), WHITE, 0.55, 0.05, "Grandstand"),
    ]
    for index, (px, pz) in enumerate(((12.2, -8.6), (15.4, -8.6), (12.2, -5.6), (15.4, -5.6))):
        parts.append(_cyl(f"tank_post_{index}", "foundation_plinth", (px, pz, y0, 4.3, 0.12, 0.14), GALV, 0.4, 0.65, "TankPost"))
    parts.append(_cyl("water_tank", "tank_post_0", (13.8, -7.1, 4.25, 6.35, 1.7, 1.7), GALV, 0.32, 0.72, "ServiceTank"))
    parts.append(_cyl("tank_lid", "water_tank", (13.8, -7.1, 6.35, 6.7, 1.82, 0.4), (0.55, 0.58, 0.60), 0.4, 0.5, "ServiceTank"))
    parts.append(_box("pump_shed", "foundation_plinth", (11.2, 16.6, y0, 2.4, -3.2, 0.4), CREAM, 0.62, 0.05, "PumpShed"))
    parts.append(_box("pump_roof", "pump_shed", (10.8, 17.0, 2.4, 2.75, -3.6, 0.8), (0.45, 0.32, 0.22), 0.5, 0.1, "RoofCanopy"))
    parts += arena_rails("arena", -15.5, 10.5, -5.5, 11.2, 0.7, 1.35, WHITE, "foundation_plinth")
    parts += civic_kit("foundation_plinth", zf, y0, TIMBER, (0.35, 0.38, 0.32))
    return parts


def parts_lismore():
    y0 = 0.26
    zf = 11.6
    parts = [
        _box("foundation_plinth", None, (-14.5, 14.5, 0.0, y0, -12.0, 12.6), CONCRETE, 0.82, 0.05, "FoundationPlinth"),
        _box("hall_floor", "foundation_plinth", (-8.2, 8.2, 2.28, 2.55, -7.4, 3.6), TIMBER, 0.6, 0.08, "ElevatedFloor"),
        _box("hall_shell", "hall_floor", (-7.4, 7.4, 2.55, 5.7, -6.8, 2.9), CREAM, 0.58, 0.05, "BuildingEnvelope"),
        _box("hall_roof", "hall_shell", (-8.6, 8.6, 5.7, 6.2, -7.6, 3.8), (0.62, 0.28, 0.18), 0.48, 0.12, "RoofCanopy"),
        _box("hall_door_leaf_l", "hall_shell", (-1.35, -0.06, 2.55, 4.7, 2.9, 3.08), TIMBER, 0.52, 0.08, "EntryDoor"),
        _box("hall_door_leaf_r", "hall_shell", (0.06, 1.35, 2.55, 4.7, 2.9, 3.08), TIMBER, 0.52, 0.08, "EntryDoor"),
        _box("flood_gauge", "foundation_plinth", (9.2, 9.55, y0, 3.5, 5.4, 5.75), (0.9, 0.72, 0.16), 0.5, 0.08, "FloodGauge"),
    ]
    for index, (px, pz) in enumerate(((-5.6, -5.2), (-5.6, -0.4), (-5.6, 2.4), (5.6, -5.2), (5.6, -0.4), (5.6, 2.4))):
        parts.append(_cyl(f"flood_pier_{index}", "foundation_plinth", (px, pz, y0, 2.28, 0.28, 0.34), CONCRETE, 0.78, 0.06, "FloodPier"))
    for index in range(9):
        yb = y0 + index * 0.23
        zb = 10.3 - index * 0.72
        parts.append(_box(f"stair_{index}", "foundation_plinth", (-1.7, 1.7, yb, yb + 0.23, zb, zb + 0.78), CONCRETE, 0.8, 0.05, "EntryStair"))
    parts += arena_rails("arena", -11.5, 11.5, -9.5, 8.4, 0.7, 1.35, GALV, "foundation_plinth")
    parts += civic_kit("foundation_plinth", zf, y0, TIMBER, (0.55, 0.32, 0.16))
    return parts


def parts_casino():
    y0 = 0.28
    zf = 10.8
    parts = [
        _box("foundation_plinth", None, (-20.0, 20.0, 0.0, y0, -12.0, 12.0), (0.7, 0.62, 0.5), 0.84, 0.04, "FoundationPlinth"),
        _box("cattle_shed", "foundation_plinth", (-17.5, 17.5, y0, 4.15, -6.4, 3.2), CREAM, 0.62, 0.05, "CattlePavilion"),
        _box("shed_roof", "cattle_shed", (-18.4, 18.4, 4.15, 5.15, -7.2, 4.0), RED, 0.48, 0.14, "RoofCanopy"),
        _box("ridge_cap", "shed_roof", (-18.2, 18.2, 5.15, 5.45, -1.8, -1.2), (0.35, 0.1, 0.1), 0.42, 0.2, "RidgeCap"),
        _box("loading_rail_l", "foundation_plinth", (-2.3, -2.05, y0, 1.45, 3.4, 9.2), TIMBER, 0.6, 0.08, "YardRail"),
        _box("loading_rail_r", "foundation_plinth", (2.05, 2.3, y0, 1.45, 3.4, 9.2), TIMBER, 0.6, 0.08, "YardRail"),
    ]
    for index, x0 in enumerate((-14.0, -8.0, -2.0, 4.0, 10.0)):
        parts.append(_box(f"yard_rail_{index}", "foundation_plinth", (x0, x0 + 3.2, 0.9, 1.15, 5.6, 5.82), TIMBER, 0.6, 0.08, "YardRail"))
        parts.append(_cyl(f"yard_post_{index}", "foundation_plinth", (x0 + 1.6, 7.4, y0, 1.7, 0.1, 0.12), TIMBER, 0.58, 0.06, "YardPost"))
    parts.append(_box("sale_yard", "foundation_plinth", (-16.5, 16.5, y0, y0 + 0.1, 4.2, 11.6), (0.10, 0.40, 0.70), 0.5, 0.04, "SaleYard"))
    parts.append(_box("yard_grass", "foundation_plinth", (-18.5, 18.5, y0, y0 + 0.08, -11.4, -7.2), (0.12, 0.50, 0.22), 0.7, 0.02, "YardGrass"))
    parts += civic_kit("foundation_plinth", zf, y0, TIMBER, RED)
    return parts


def parts_mullumbimby():
    y0 = 0.24
    zf = 9.6
    parts = [
        _box("foundation_plinth", None, (-12.0, 12.0, 0.0, y0, -10.0, 10.6), (0.75, 0.78, 0.66), 0.8, 0.04, "FoundationPlinth"),
        _box("hall_shell", "foundation_plinth", (-6.4, 6.4, y0, 4.05, -6.2, 2.4), CREAM, 0.58, 0.05, "BuildingEnvelope"),
        _box("verandah_deck", "foundation_plinth", (-7.4, 7.4, y0, 0.46, 2.4, 6.6), TIMBER, 0.6, 0.08, "Verandah"),
        _box("hip_roof", "hall_shell", (-8.2, 8.2, 4.15, 4.7, -7.0, 7.2), (0.22, 0.40, 0.28), 0.5, 0.1, "RoofCanopy"),
        _box("green_fascia", "hip_roof", (-8.35, 8.35, 3.85, 4.15, 6.5, 7.35), (0.18, 0.38, 0.24), 0.48, 0.08, "VerandahFascia"),
    ]
    for index, x in enumerate((-5.4, -1.8, 1.8, 5.4)):
        parts.append(_cyl(f"verandah_post_{index}", "verandah_deck", (x, 6.15, 0.46, 3.9, 0.1, 0.12), WHITE, 0.5, 0.06, "VerandahPost"))
    parts += arena_rails("arena", -9.2, 9.2, -8.2, 7.6, 0.7, 1.3, WHITE, "foundation_plinth")
    parts += civic_kit("foundation_plinth", zf, y0, (0.25, 0.38, 0.26), (0.25, 0.38, 0.26))
    return parts


def parts_noosa():
    y0 = 0.2
    parts = [_box("foundation_plinth", None, (-8.0, 8.0, 0.0, y0, -18.0, 16.5), (0.86, 0.84, 0.78), 0.82, 0.04, "FoundationPlinth")]
    for index, zz in enumerate(range(-16, 15, 4)):
        parts.append(_cyl(f"walk_post_l_{index}", "foundation_plinth", (-1.8, float(zz), y0, 0.82, 0.1, 0.12), TIMBER, 0.55, 0.08, "BoardwalkPost"))
        parts.append(_cyl(f"walk_post_r_{index}", "foundation_plinth", (1.8, float(zz), y0, 0.82, 0.1, 0.12), TIMBER, 0.55, 0.08, "BoardwalkPost"))
    parts.append(_box("boardwalk_deck", "foundation_plinth", (-2.3, 2.3, 0.82, 1.05, -16.4, 14.6), TIMBER, 0.58, 0.08, "Boardwalk"))
    parts.append(_box("walk_rail_l", "boardwalk_deck", (-2.3, -2.08, 1.05, 1.7, -16.2, 14.4), WHITE, 0.45, 0.08, "DeckRail"))
    parts.append(_box("walk_rail_r", "boardwalk_deck", (2.08, 2.3, 1.05, 1.7, -16.2, 14.4), WHITE, 0.45, 0.08, "DeckRail"))
    wave = ((-4.2, 2.5), (-1.4, 3.3), (1.4, 3.9), (4.0, 3.15))
    for index, (x0, peak) in enumerate(wave):
        parts.append(_box(f"surf_roof_{index}", "boardwalk_deck", (x0, x0 + 2.6, peak, peak + 0.28, -1.2, 3.4), WHITE, 0.35, 0.08, "SurfShelter"))
    parts.append(_box("shelter_back", "boardwalk_deck", (-4.4, 6.6, 1.05, 2.4, -1.35, -1.05), (0.85, 0.9, 0.92), 0.4, 0.06, "SurfShelter"))
    parts.append(_box("aqua_fascia", "surf_roof_2", (-4.6, 6.8, 2.55, 2.78, 3.25, 3.55), AQUA, 0.35, 0.12, "Fascia"))
    parts += civic_kit("foundation_plinth", 15.2, y0, WHITE, AQUA)
    return parts


def parts_pomona():
    y0 = 0.32
    zf = 8.4
    parts = [
        _box("foundation_plinth", None, (-10.0, 10.0, 0.0, y0, -9.0, 10.0), CONCRETE, 0.8, 0.05, "FoundationPlinth"),
        _box("hall_shell", "foundation_plinth", (-7.2, 7.2, y0, 5.2, -7.4, 2.2), CREAM, 0.58, 0.05, "BuildingEnvelope"),
        _box("theatre_facade", "hall_shell", (-6.4, 6.4, y0, 10.4, 2.2, 4.15), CREAM, 0.55, 0.06, "TheatreFacade"),
        _box("parapet_band", "theatre_facade", (-6.8, 6.8, 9.5, 10.7, 3.9, 4.45), (0.48, 0.12, 0.16), 0.45, 0.12, "Parapet"),
        _box("name_band", "theatre_facade", (-4.8, 4.8, 7.6, 8.5, 4.15, 4.4), (0.48, 0.12, 0.16), 0.42, 0.1, "NameBand"),
        _box("verandah_deck", "foundation_plinth", (-7.0, 7.0, y0, 0.5, 4.15, 7.4), TIMBER, 0.6, 0.08, "Verandah"),
        _box("verandah_roof", "verandah_deck", (-7.6, 7.6, 3.35, 3.7, 4.0, 7.8), GALV, 0.4, 0.45, "RoofCanopy"),
    ]
    for index, x in enumerate((-5.2, -1.7, 1.7, 5.2)):
        parts.append(_cyl(f"verandah_post_{index}", "verandah_deck", (x, 6.9, 0.5, 3.35, 0.1, 0.12), WHITE, 0.5, 0.05, "VerandahPost"))
    parts.append(_box("platform_edge", "foundation_plinth", (-9.2, 9.2, y0, 0.7, -8.6, -7.2), TIMBER, 0.62, 0.08, "RailPlatform"))
    parts += civic_kit("foundation_plinth", zf, y0, (0.42, 0.1, 0.12), (0.42, 0.1, 0.12))
    return parts


def parts_gympie():
    y0 = 0.3
    zf = 11.2
    parts = [
        _box("foundation_plinth", None, (-18.0, 18.0, 0.0, y0, -8.0, 12.4), CONCRETE, 0.82, 0.05, "FoundationPlinth"),
        _box("station_hall", "foundation_plinth", (-6.2, 6.2, y0, 4.9, -5.6, 2.6), CREAM, 0.58, 0.05, "StationHall"),
        _box("station_roof", "station_hall", (-7.0, 7.0, 4.9, 5.7, -6.4, 3.2), RED, 0.46, 0.12, "RoofCanopy"),
        _box("clock_block", "station_roof", (-1.3, 1.3, 5.7, 8.3, -0.8, 1.5), CREAM, 0.55, 0.06, "ClockBlock"),
        _box("clock_cap", "clock_block", (-1.6, 1.6, 8.3, 8.7, -1.05, 1.75), RED, 0.42, 0.12, "ClockCap"),
        _box("platform_deck", "foundation_plinth", (-16.5, 16.5, y0, 0.72, 3.4, 7.6), TIMBER, 0.6, 0.08, "RailPlatform"),
        _box("canopy_roof", "platform_deck", (-16.8, 16.8, 3.15, 3.5, 3.2, 8.0), GALV, 0.38, 0.55, "RoofCanopy"),
    ]
    for index, x in enumerate((-14.0, -7.0, 0.0, 7.0, 14.0)):
        parts.append(_cyl(f"canopy_post_{index}", "platform_deck", (x, 7.35, 0.72, 3.15, 0.1, 0.12), WHITE, 0.48, 0.08, "CanopyPost"))
    parts += civic_kit("foundation_plinth", zf, y0, TIMBER, RED)
    return parts


def parts_southport():
    parts = [
        _box("foundation_plinth", None, (-4.2, 4.2, 0.0, 0.85, -20.5, -14.6), CONCRETE, 0.8, 0.05, "FoundationPlinth"),
        _box("pier_deck", "foundation_plinth", (-1.7, 1.7, 1.2, 1.42, -16.2, 16.4), (0.9, 0.91, 0.92), 0.4, 0.18, "ViewingPier"),
        _box("pier_rail_l", "pier_deck", (-1.7, -1.5, 1.42, 2.05, -16.0, 12.2), WHITE, 0.4, 0.1, "DeckRail"),
        _box("pier_rail_r", "pier_deck", (1.5, 1.7, 1.42, 2.05, -16.0, 12.2), WHITE, 0.4, 0.1, "DeckRail"),
        _box("end_shelter", "pier_deck", (-2.4, 2.4, 1.42, 3.5, 12.0, 16.0), WHITE, 0.42, 0.08, "EndShelter"),
        _box("end_roof", "end_shelter", (-3.1, 3.1, 3.5, 3.9, 11.5, 16.6), (0.2, 0.48, 0.7), 0.35, 0.2, "RoofCanopy"),
    ]
    for index, zz in enumerate(range(-15, 13, 3)):
        parts.append(_cyl(f"pile_l_{index}", "foundation_plinth", (-1.15, float(zz), 0.0, 1.2, 0.16, 0.2), (0.45, 0.5, 0.54), 0.55, 0.2, "PierPile"))
        parts.append(_cyl(f"pile_r_{index}", "foundation_plinth", (1.15, float(zz), 0.0, 1.2, 0.16, 0.2), (0.45, 0.5, 0.54), 0.55, 0.2, "PierPile"))
    parts += civic_kit("foundation_plinth", -15.2, 0.85, WHITE, (0.2, 0.48, 0.7))
    return parts


def parts_airlie():
    y0 = 0.18
    parts = [_box("foundation_plinth", None, (-12.0, 12.0, 0.0, y0, -10.0, 16.0), (0.9, 0.88, 0.8), 0.8, 0.04, "FoundationPlinth")]
    centers = [(-6.4, -6.0), (-3.2, -1.0), (0.2, 4.2), (3.4, 9.0), (6.2, 13.2)]
    for index, (cx, cz) in enumerate(centers):
        parts.append(_box(f"arc_deck_{index}", "foundation_plinth", (cx - 2.1, cx + 2.1, 0.55, 0.78, cz - 1.6, cz + 1.8), TIMBER, 0.58, 0.08, "Boardwalk"))
        parts.append(_cyl(f"sail_post_a_{index}", f"arc_deck_{index}", (cx - 1.5, cz - 1.0, 0.78, 3.15, 0.08, 0.1), WHITE, 0.4, 0.1, "SailPost"))
        parts.append(_cyl(f"sail_post_b_{index}", f"arc_deck_{index}", (cx + 1.5, cz + 1.0, 0.78, 3.35, 0.08, 0.1), WHITE, 0.4, 0.1, "SailPost"))
        parts.append(
            _beam(
                f"shade_sail_{index}",
                f"sail_post_a_{index}",
                (cx - 1.5, 3.15, cz - 1.0, cx + 1.5, 3.45, cz + 1.0, 0.08, 0.85),
                WHITE,
                0.45,
                0.02,
                "ShadeSail",
            )
        )
    parts.append(_box("kiosk_shell", "arc_deck_2", (-2.2, 2.4, 0.78, 3.0, 3.0, 6.2), WHITE, 0.4, 0.06, "Kiosk"))
    parts.append(_box("kiosk_roof", "kiosk_shell", (-2.7, 2.9, 3.0, 3.3, 2.6, 6.6), AQUA, 0.35, 0.15, "RoofCanopy"))
    parts += civic_kit("foundation_plinth", 14.6, y0, WHITE, AQUA)
    return parts


def parts_port_douglas():
    y0 = 0.4
    zf = 8.8
    parts = [
        _box("foundation_plinth", None, (-11.0, 11.0, 0.0, y0, -8.5, 9.6), (0.82, 0.78, 0.68), 0.75, 0.05, "FoundationPlinth"),
        _box("terrace_wall_l", "foundation_plinth", (-9.5, -9.2, y0, 1.25, -6.5, 6.5), WHITE, 0.5, 0.08, "TerraceRail"),
        _box("terrace_wall_r", "foundation_plinth", (9.2, 9.5, y0, 1.25, -6.5, 6.5), WHITE, 0.5, 0.08, "TerraceRail"),
        _box("terrace_wall_s", "foundation_plinth", (-9.5, 9.5, y0, 1.25, -6.5, -6.2), WHITE, 0.5, 0.08, "TerraceRail"),
        _box("lookout_shelter", "foundation_plinth", (-4.2, 4.2, y0, 3.05, -1.5, 3.4), WHITE, 0.4, 0.06, "LookoutShelter"),
        _box("lookout_eave", "lookout_shelter", (-7.2, 7.2, 3.05, 3.4, -3.2, 5.2), (0.9, 0.88, 0.8), 0.42, 0.08, "RoofCanopy"),
        _cyl("flagmast", "foundation_plinth", (6.4, -3.4, y0, 8.6, 0.1, 0.12), WHITE, 0.4, 0.15, "Flagmast"),
        _box("flag_cloth", "flagmast", (6.5, 8.1, 7.3, 8.15, -3.55, -3.25), (0.15, 0.32, 0.62), 0.55, 0.02, "FlagCloth"),
        _box("view_plinth", "foundation_plinth", (-7.2, -5.6, y0, 1.15, 4.2, 5.6), GALV, 0.4, 0.45, "ViewPlinth"),
    ]
    parts += civic_kit("foundation_plinth", zf, y0, TIMBER, WHITE)
    return parts


def parts_mossman():
    y0 = 0.28
    zf = 8.2
    parts = [
        _box("foundation_plinth", None, (-10.0, 10.0, 0.0, y0, -9.0, 9.4), (0.55, 0.48, 0.38), 0.8, 0.05, "FoundationPlinth"),
        _cyl("portal_post_l", "foundation_plinth", (-2.5, 1.4, y0, 5.7, 0.32, 0.38), TIMBER, 0.58, 0.08, "GatewayPost"),
        _cyl("portal_post_r", "foundation_plinth", (2.5, 1.4, y0, 5.7, 0.32, 0.38), TIMBER, 0.58, 0.08, "GatewayPost"),
        _beam("gateway_lintel", "portal_post_l", (-2.5, 5.45, 1.4, 2.5, 5.45, 1.4, 0.26, 0.4), TIMBER, 0.55, 0.08, "GatewayLintel"),
        _box("shelter_shell", "foundation_plinth", (-6.2, 6.2, y0, 3.3, -7.4, -0.8), (0.48, 0.34, 0.22), 0.62, 0.06, "VisitorShelter"),
        _box("shelter_roof", "shelter_shell", (-6.8, 6.8, 3.3, 3.75, -8.0, -0.3), GALV, 0.4, 0.35, "RoofCanopy"),
        _box("walk_stub", "foundation_plinth", (-1.6, 1.6, y0, 0.62, -0.6, 6.4), TIMBER, 0.6, 0.08, "ApproachWalk"),
        _box("interpretive_plaque", "shelter_shell", (3.4, 5.4, 1.1, 2.2, -0.85, -0.62), CREAM, 0.5, 0.05, "StoryPlaque"),
    ]
    parts += civic_kit("foundation_plinth", zf, y0, TIMBER, TIMBER)
    return parts


def north_models() -> list[dict]:
    """Fourteen public precinct massings. One model per directory. Not survey BIM."""
    roof = ("roof_canopy", 0, 0.14, 6.0, 220.0)
    boom = ("boom_arm", 0, 1.25, 5.5, 30.0)
    flag = ("flagmast", 0, 0.4, 7.8, 35.0)
    sail = ("shade_sail", 0, 0.45, 4.0, 14.0)
    note = "Characteristic public-precinct massing. Strata origin is a coarse public place centroid, not a street address and not a residence."
    models = [
        _pack(
            "showground-coffs-harbour",
            "Coffs Harbour showground",
            "Coastal show ring, stepped grandstand, twin light towers, and a hinged entry gate on a concrete plinth.",
            "Public showground reading for Coffs Harbour. " + note,
            (0.72, 0.78, 0.84),
            11501,
            18000.0,
            -30.309,
            153.116,
            8.0,
            parts_coffs(),
            roof,
            show_clips("GrandstandShadeSettle"),
            show_triggers("trigger_buddy_offleash_oval_play"),
            ["NightWarmGlow", "GrandstandRoofFlex"],
            (180.0, 440.0),
        ),
        _pack(
            "showground-bellingen",
            "Bellingen showground",
            "Octagonal heritage pavilion inside a fenced show ring, with a hinged gate and empty planting sockets.",
            "Public showground reading for Bellingen, centred on the octagonal pavilion ring. " + note,
            (0.62, 0.44, 0.26),
            11502,
            9200.0,
            -30.452,
            152.899,
            15.0,
            parts_bellingen(),
            roof,
            show_clips("OctagonRoofSettle"),
            show_triggers("trigger_buddy_offleash_oval_play"),
            ["NightWarmGlow", "OctagonRoofFlex"],
            (210.0, 520.0),
        ),
        _pack(
            "showground-karuah",
            "Karuah riverfront camp oval",
            "Camp oval with a timber river-edge deck, amenities block, and an articulated boom arm at the entry.",
            "Public camp-oval reading for Karuah. The deck is manufactured. No river surface is baked. " + note,
            (0.46, 0.55, 0.48),
            11503,
            7600.0,
            -32.655,
            151.963,
            4.0,
            parts_karuah(),
            boom,
            show_clips("BoomGateRaise"),
            show_triggers("trigger_buddy_offleash_oval_play", "trigger_camp_bay_power_water_hookup"),
            ["NightWarmGlow", "BoomArmRaise"],
            (140.0, 360.0),
        ),
        _pack(
            "showground-moree",
            "Moree plains showground",
            "Wide low grandstand, long arena rails, and a steel service tank on a four-post stand.",
            "Public plains showground reading for Moree. The tank is a manufactured vessel, not a water body. " + note,
            (0.86, 0.8, 0.66),
            11504,
            14000.0,
            -29.478,
            149.841,
            212.0,
            parts_moree(),
            roof,
            show_clips("TankStandSway"),
            show_triggers("trigger_buddy_offleash_oval_play"),
            ["NightWarmGlow", "TankStandFlex"],
            (120.0, 300.0),
        ),
        _pack(
            "showground-lismore",
            "Lismore elevated showground",
            "Flood-resilient timber hall raised on concrete piers, with a ground stair, gauge post, and entry gate.",
            "Public showground reading for Lismore. The hall datum is elevated; piers and the gate meet y = 0. " + note,
            (0.7, 0.48, 0.28),
            11505,
            16000.0,
            -28.807,
            153.278,
            12.0,
            parts_lismore(),
            roof,
            show_clips("ElevatedFloorSettle"),
            show_triggers("trigger_buddy_offleash_oval_play"),
            ["NightWarmGlow", "PierDeckFlex"],
            (130.0, 340.0),
        ),
        _pack(
            "showground-casino",
            "Casino showground",
            "Long red-roofed cattle pavilion, timber yard rails, and a narrow loading race.",
            "Public showground reading for Casino. Yards are manufactured rails, not animals. " + note,
            (0.62, 0.18, 0.12),
            11506,
            15000.0,
            -28.868,
            153.047,
            22.0,
            parts_casino(),
            roof,
            show_clips("YardGateSwing"),
            show_triggers("trigger_buddy_offleash_oval_play"),
            ["NightWarmGlow", "RoofRidgeFlex"],
            (150.0, 380.0),
        ),
        _pack(
            "showground-mullumbimby",
            "Mullumbimby showground",
            "Compact hip-roof hall with a deep timber verandah, green fascia, and a small show ring.",
            "Public showground reading for Mullumbimby. " + note,
            (0.78, 0.82, 0.62),
            11507,
            8400.0,
            -28.552,
            153.499,
            6.0,
            parts_mullumbimby(),
            roof,
            show_clips("VerandahAwningSway"),
            show_triggers("trigger_buddy_offleash_oval_play"),
            ["NightWarmGlow", "VerandahFasciaFlex"],
            (200.0, 480.0),
        ),
        _pack(
            "noosa-main-beach-boardwalk",
            "Noosa Main Beach boardwalk",
            "Timber boardwalk on short posts with a white wave-form surf shelter and an aqua fascia.",
            "Public foreshore reading for Noosa Main Beach. Deck and shelter only; no beach or ocean surface. " + note,
            (0.9, 0.88, 0.82),
            11508,
            4200.0,
            -26.385,
            153.091,
            4.0,
            parts_noosa(),
            roof,
            show_clips("SurfShelterRoofFlex"),
            show_triggers("trigger_public_foreshore_pause"),
            ["NightWarmGlow", "SurfRoofFlex"],
            (240.0, 620.0),
        ),
        _pack(
            "pomona-majestic-rail-precinct",
            "Pomona heritage rail and theatre precinct",
            "Tall cream theatre facade with a maroon parapet, verandah, and a short platform edge.",
            "Public hall reading for Pomona. Platform edge is manufactured. " + note,
            (0.72, 0.3, 0.26),
            11509,
            11000.0,
            -26.367,
            152.856,
            110.0,
            parts_pomona(),
            roof,
            show_clips("TheatreDoorOpen"),
            show_triggers("trigger_public_foreshore_pause"),
            ["NightWarmGlow", "FacadeAwningFlex"],
            (170.0, 420.0),
            storeys=2,
        ),
        _pack(
            "gympie-mary-valley-station-hall",
            "Gympie Mary Valley station hall",
            "Heritage station hall with a clock block, long platform, and a posted canopy.",
            "Public station-hall reading for Gympie. No train and no terrain are baked. " + note,
            (0.78, 0.62, 0.42),
            11510,
            12500.0,
            -26.19,
            152.666,
            75.0,
            parts_gympie(),
            roof,
            show_clips("PlatformCanopySettle"),
            show_triggers("trigger_public_foreshore_pause"),
            ["NightWarmGlow", "CanopySettleFlex"],
            (160.0, 400.0),
        ),
        _pack(
            "gold-coast-southport-broadwater-pier",
            "Southport Broadwater viewing pier",
            "Long pile-supported viewing pier with white rails and a sheltered outer end.",
            "Public pier reading for the Southport Broadwater. Piles and deck only; no water surface. " + note,
            (0.82, 0.86, 0.9),
            11511,
            9800.0,
            -27.968,
            153.414,
            3.0,
            parts_southport(),
            roof,
            show_clips("PierDeckSettle"),
            show_triggers("trigger_public_foreshore_pause"),
            ["NightWarmGlow", "PierDeckFlex"],
            (110.0, 280.0),
        ),
        _pack(
            "airlie-beach-lagoon-esplanade",
            "Airlie Beach lagoon esplanade",
            "Staggered timber decks, white shade sails, and a small kiosk along the esplanade.",
            "Public esplanade reading for Airlie Beach. No lagoon water is baked. " + note,
            (0.93, 0.9, 0.82),
            11512,
            3600.0,
            -20.268,
            148.718,
            5.0,
            parts_airlie(),
            sail,
            show_clips("ShadeSailBillow"),
            show_triggers("trigger_public_foreshore_pause"),
            ["NightWarmGlow", "ShadeSailFlex"],
            (230.0, 600.0),
        ),
        _pack(
            "port-douglas-rex-four-mile-lookout",
            "Port Douglas Four Mile lookout terrace",
            "Raised coastal terrace, wide-eaved shelter, view plinth, and a tall flagmast.",
            "Public lookout reading for the Port Douglas Flagstaff and Four Mile terrace. No ocean surface. " + note,
            (0.88, 0.84, 0.74),
            11513,
            5400.0,
            -16.482,
            145.465,
            18.0,
            parts_port_douglas(),
            flag,
            show_clips("FlagmastBreezeSway"),
            show_triggers("trigger_public_foreshore_pause"),
            ["NightWarmGlow", "FlagmastFlex"],
            (190.0, 460.0),
        ),
        _pack(
            "mossman-gorge-visitor-gateway",
            "Mossman Gorge visitor gateway",
            "Timber gateway frame, dark visitor shelter, interpretive plaque, and a short approach walk.",
            "Public visitor-shelter reading for the Mossman Gorge gateway. No forest mesh is baked. Custodianship stays with the community. " + note,
            (0.42, 0.3, 0.2),
            11514,
            6100.0,
            -16.473,
            145.337,
            60.0,
            parts_mossman(),
            roof,
            show_clips("GatewayLintelSettle"),
            show_triggers("trigger_public_foreshore_pause"),
            ["NightWarmGlow", "LintelSettleFlex"],
            (125.0, 310.0),
        ),
    ]
    expected = {
        "showground-coffs-harbour",
        "showground-bellingen",
        "showground-karuah",
        "showground-moree",
        "showground-lismore",
        "showground-casino",
        "showground-mullumbimby",
        "noosa-main-beach-boardwalk",
        "pomona-majestic-rail-precinct",
        "gympie-mary-valley-station-hall",
        "gold-coast-southport-broadwater-pier",
        "airlie-beach-lagoon-esplanade",
        "port-douglas-rex-four-mile-lookout",
        "mossman-gorge-visitor-gateway",
    }
    slugs = [model["slug"] for model in models]
    if len(slugs) != 14 or set(slugs) != expected:
        raise RuntimeError("TW-15 model list does not match the 14 owned slugs")
    return models

def n(value: float) -> str:
    text = f"{float(value):.4f}"
    if text == "-0.0000":
        return "0.0000"
    return text


def _beam_rings(geom) -> list:
    x0, y0, z0, x1, y1, z1, hu, hs = geom
    dx, dy, dz = (x1 - x0), (y1 - y0), (z1 - z0)
    length = math.sqrt(dx * dx + dy * dy + dz * dz)
    if length < 1e-4:
        length = 1e-4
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
    rings = []
    for i in range(3):
        t = i / 2.0
        cx = x0 + (x1 - x0) * t
        cy = y0 + (y1 - y0) * t
        cz = z0 + (z1 - z0) * t
        ring = []
        exp = 2.0 / 3.2
        for step in range(16):
            ang = 2.0 * math.pi * step / 16.0
            c = math.cos(ang)
            s = math.sin(ang)
            su = math.copysign(abs(c) ** exp, c)
            sb = math.copysign(abs(s) ** exp, s)
            ring.append(
                [
                    cx + su * hs * sx + sb * hu * bx,
                    cy + su * hs * sy + sb * hu * by,
                    cz + su * hs * sz + sb * hu * bz,
                ]
            )
        rings.append(ring)
    return rings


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
    if kind == "beam":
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
    cx, cz, radius, half_w = geom
    return (cx - half_w, cx + half_w, 0.0, radius * 2.0, cz - radius, cz + radius)


def model_aabb(model: dict) -> tuple[list[float], list[float]]:
    boxes = [part_bounds(part) for part in model["parts"]]
    mins = [min(box[i] for box in boxes) for i in (0, 2, 4)]
    maxs = [max(box[i] for box in boxes) for i in (1, 3, 5)]
    mins[1] = 0.0
    return [round(v, 4) for v in mins], [round(v, 4) for v in maxs]


def _organic_prism(kind, geom):
    """20-point chamfered superellipse. Not a 4-vertex linear slab."""
    if kind == "wedge":
        x0, x1, y0, y1, z0, z1, shift = geom
    else:
        x0, x1, y0, y1, z0, z1 = geom
        shift = 0.0
    shrink_rate = abs(x1 - x0) * 0.46 if kind == "pediment" else 0.0
    rings = []
    exp = 2.0 / 3.6
    for index in range(3):
        t = index / 2.0
        y = y0 + (y1 - y0) * t
        cx = (x0 + x1) * 0.5 + shift * t
        cz = (z0 + z1) * 0.5
        rx = max(0.012, abs(x1 - x0) * 0.5 - shrink_rate * t)
        rz = max(0.012, abs(z1 - z0) * 0.5)
        ring = []
        for step in range(16):
            ang = 2.0 * math.pi * step / 16.0
            c = math.cos(ang)
            s = math.sin(ang)
            ring.append(
                [
                    cx + math.copysign(abs(c) ** exp, c) * rx,
                    y,
                    cz + math.copysign(abs(s) ** exp, s) * rz,
                ]
            )
        rings.append(ring)
    return rings


def _organic_cyl(geom):
    """20-point post. The base station is 20% wider so the collar roots into the slab."""
    cx, cz, y0, y1, r0, r1 = geom
    rings = []
    for index in range(3):
        t = index / 2.0
        y = y0 + (y1 - y0) * t
        radius = max(0.008, r0 + (r1 - r0) * t)
        if index == 0:
            radius *= 1.20
        ring = []
        for step in range(16):
            ang = 2.0 * math.pi * step / 16.0
            ring.append([cx + radius * math.cos(ang), y, cz + radius * math.sin(ang)])
        rings.append(ring)
    return rings


def sections_for(part) -> list:
    kind = part[2]
    geom = part[3]
    if kind in ("box", "wedge", "pediment"):
        return _organic_prism(kind, geom)
    if kind == "cyl":
        return _organic_cyl(geom)
    if kind == "box":
        x0, x1, y0, y1, z0, z1 = geom
        span = min(abs(x1 - x0), abs(y1 - y0), abs(z1 - z0))
        bevel = 0.0 if span < 0.25 else min(0.12, span * 0.16)
        rings = []
        for i in range(3):
            y = y0 + (y1 - y0) * (i / 2.0)
            if bevel <= 0:
                rings.append([[x0, y, z0], [x1, y, z0], [x1, y, z1], [x0, y, z1]])
            else:
                rings.append(
                    [
                        [x0 + bevel, y, z0],
                        [x1 - bevel, y, z0],
                        [x1, y, z0 + bevel],
                        [x1, y, z1 - bevel],
                        [x1 - bevel, y, z1],
                        [x0 + bevel, y, z1],
                        [x0, y, z1 - bevel],
                        [x0, y, z0 + bevel],
                    ]
                )
        return rings
    if kind == "cyl":
        cx, cz, y0, y1, r0, r1 = geom
        rings = []
        count = 8
        for i in range(3):
            t = i / 2.0
            y = y0 + (y1 - y0) * t
            radius = r0 + (r1 - r0) * t
            ring = []
            for k in range(count):
                angle = 2.0 * math.pi * k / count
                ring.append([cx + radius * math.cos(angle), y, cz + radius * math.sin(angle)])
            rings.append(ring)
        return rings
    if kind == "beam":
        return _beam_rings(geom)
    cx, cz, radius, half_w = geom
    xs = [cx - half_w, cx - half_w * 0.4, cx + half_w * 0.4, cx + half_w]
    scales = [0.9, 1.0, 1.0, 0.9]
    rings = []
    count = 20
    for x, scale in zip(xs, scales):
        ring = []
        radial = radius * scale
        for k in range(count):
            angle = 2.0 * math.pi * k / count
            y = radius + radial * math.sin(angle)
            if y < 0.0:
                y = 0.0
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
        "// TW-15 made-world precinct. DOM-AX-1: poiesis:hasPlantingSocket and poiesis:hasStockingSocket only.",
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
    lines.append("let frame_mesh = assembly.mesh;")
    tint = model["tint"]
    lines += [
        'let unwrapped = capability.invoke("hypermedia.surface.unwrap_slim", { mesh: frame_mesh, iterations: 4 });',
        'let mikkt = capability.invoke("hypermedia.surface.compute_mikktspace", { mesh: frame_mesh, uvs: unwrapped.uvs });',
        'let surface_maps = capability.invoke("hypermedia.surface.synthesize_maps", {',
        f"    side: 256, seed: {int(model['seed'])}, tint: [{n(tint[0])},{n(tint[1])},{n(tint[2])}], contrast: 0.28, relief: 0.004,",
        "    bands: [6, 2], band_strength: 0.32, roughness: 0.45, metallic: 0.0800",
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
        f'        graph_iri: "{entity}#socket_entry_threshold_socket_vehicle_bay_socket_companion_socket_planting",',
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
    return "\n".join(lines) + "\n"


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
        f"    poiesis:hasSocket <{entity}#{name}> ;" for name in ("socket_entry_threshold", "socket_story_plaque", "socket_vehicle_bay", "socket_companion_buddy", "socket_planting_aref")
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
        {"affordance_iri": "poiesis:VehicleBay", "id": "socket_vehicle_bay", "max_concurrent": 4},
        {"affordance_iri": "poiesis:CompanionBay", "id": "socket_companion_buddy", "max_concurrent": 2},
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
    validate_model(model)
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
        if not (previews / name).is_file():
            fallback = root / "dist" / name
            if fallback.is_file():
                shutil.copy2(fallback, previews / name)
    studio = previews / "three-quarter-view-assumed.png"
    if studio.is_file():
        shutil.copy2(studio, previews / "turnaround.png")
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
    run_dir = RUNS / f"tw15-{slug}-{stamp}"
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
        timeout=420,
    )
    install_export(model, export_dir, hmc)
    hmc_target = root / "dist" / f"{slug}.hmc"
    hmc_size = hmc_target.stat().st_size
    print(f"hmc_bytes {hmc_size}", flush=True)
    if hmc_size >= 24 * 1024 * 1024:
        raise RuntimeError(f"{slug}.hmc is {hmc_size} bytes; cap is under 24 MiB")
    compile_q42(model, run_dir)
    preview_model(model, run_dir)
    print(f"installed {root}")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Generate TW-15 northern showground and foreshore repositories")
    parser.add_argument("--only", default="", help="Comma-separated slugs")
    parser.add_argument("--sources-only", action="store_true")
    args = parser.parse_args(argv)
    if not SYNTH.is_file():
        print(f"missing {SYNTH}")
        return 1
    selected = {item.strip() for item in args.only.split(",") if item.strip()}
    models = [model for model in north_models() if not selected or model["slug"] in selected]
    if len(models) != (len(selected) or 14):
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
