#!/usr/bin/env python3
"""TW-13: fourteen standalone showground, caravan, and country-town archetypes.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

One manufactured model per directory. Writes only the slugs owned by TW-13
under C:\\github\\poiesis and this generator. Produce/preview staging stays
create-only under C:\\github\\synth\\target-prod\\runs. Does not commit.

Sweep id on this Synth build is hypermedia.manifold.sweep_assembly_profile
(synth_find does not expose a qualia.procedural alias).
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
PACKET = "TW-13"

TIMBER = (0.55, 0.36, 0.20)
GALV = (0.74, 0.76, 0.78)
CREAM = (0.91, 0.86, 0.74)
WHITE = (0.93, 0.93, 0.91)
RED = (0.70, 0.12, 0.10)
CONCRETE = (0.62, 0.60, 0.57)
STEEL = (0.30, 0.32, 0.35)
BRICK = (0.58, 0.28, 0.20)
GRANITE = (0.72, 0.71, 0.68)
BLUE = (0.18, 0.38, 0.62)
YELLOW = (0.90, 0.72, 0.12)
OCHRE = (0.72, 0.48, 0.24)
GLASS = (0.16, 0.20, 0.26)
GREEN = (0.12, 0.42, 0.28)
SOIL = (0.40, 0.30, 0.22)
AQUA = (0.15, 0.48, 0.52)


def _box(key, parent, geom, rgb, rough, metal, semantic):
    return (key, parent, "box", geom, rgb, rough, metal, semantic)


def _cyl(key, parent, geom, rgb, rough, metal, semantic):
    return (key, parent, "cyl", geom, rgb, rough, metal, semantic)


def _beam(key, parent, geom, rgb, rough, metal, semantic):
    return (key, parent, "beam", geom, rgb, rough, metal, semantic)


def _model(**kwargs):
    return kwargs


def _doors(parent, y0, z, half=1.15, height=2.25, rgb=TIMBER):
    return [
        _box("entry_door_leaf_l", parent, (-half, -0.06, y0, y0 + height, z, z + 0.16), rgb, 0.5, 0.08, "EntryDoor"),
        _box("entry_door_leaf_r", parent, (0.06, half, y0, y0 + height, z, z + 0.16), rgb, 0.5, 0.08, "EntryDoor"),
    ]


def _planters(parent, y0, spots):
    parts = []
    for index, (x0, x1, z0, z1) in enumerate(spots):
        parts.append(
            _box(f"planter_socket_{index}", parent, (x0, x1, y0, y0 + 0.62, z0, z1), SOIL, 0.82, 0.04, "PlanterSocket")
        )
    return parts


PORTAL = [
    "trigger_portal_enter_pavilion",
    "trig_portal_enter_interior",
    "trig_story_capsule_anchor",
    "trig_inspect_stewardship_charter",
    "trigger_steward_charter_inspect",
    "trigger_dusk_architectural_lighting",
]
DOOR_CLIPS = ["entry_portal_doors_open_close", "ventilation_or_sun_louvre_track"]


def town_models() -> list[dict]:
    """Characteristic public archetypes. Not survey BIM. One model per directory."""
    grandstand = [
        _box("foundation_plinth", None, (-18.0, 18.0, 0.0, 0.28, -6.6, 8.2), CONCRETE, 0.84, 0.05, "FoundationPlinth"),
        _box("rear_wall", "foundation_plinth", (-16.6, 16.6, 0.28, 3.15, -6.2, -5.15), TIMBER, 0.62, 0.06, "BuildingEnvelope"),
        _box("end_wall_l", "foundation_plinth", (-16.6, -15.7, 0.28, 3.15, -5.15, 4.8), TIMBER, 0.62, 0.06, "BuildingEnvelope"),
        _box("end_wall_r", "foundation_plinth", (15.7, 16.6, 0.28, 3.15, -5.15, 4.8), TIMBER, 0.62, 0.06, "BuildingEnvelope"),
        _box("tier_low", "foundation_plinth", (-15.2, 15.2, 0.28, 0.9, -4.5, 2.4), RED, 0.72, 0.04, "SeatTier"),
        _box("tier_mid", "rear_wall", (-15.2, 15.2, 0.9, 1.6, -4.5, 0.15), RED, 0.72, 0.04, "SeatTier"),
        _box("tier_high", "rear_wall", (-15.2, 15.2, 1.6, 2.4, -4.5, -1.9), RED, 0.72, 0.04, "SeatTier"),
        _cyl("post_fl", "foundation_plinth", (-15.0, 6.4, 0.28, 3.5, 0.16, 0.16), TIMBER, 0.55, 0.05, "VerandahPost"),
        _cyl("post_fr", "foundation_plinth", (15.0, 6.4, 0.28, 3.5, 0.16, 0.16), TIMBER, 0.55, 0.05, "VerandahPost"),
        _cyl("post_bl", "foundation_plinth", (-15.0, -5.3, 0.28, 4.2, 0.16, 0.16), TIMBER, 0.55, 0.05, "VerandahPost"),
        _cyl("post_br", "foundation_plinth", (15.0, -5.3, 0.28, 4.2, 0.16, 0.16), TIMBER, 0.55, 0.05, "VerandahPost"),
        _beam("roof_sheet", "post_bl", (0.0, 4.15, -5.5, 0.0, 3.4, 6.8, 0.07, 16.2), GALV, 0.34, 0.7, "CorrugatedRoof"),
        _box("entry_door_leaf_l", "end_wall_l", (-16.45, -15.85, 0.28, 2.3, -0.8, 0.7), CREAM, 0.5, 0.08, "EntryDoor"),
        _box("entry_door_leaf_r", "end_wall_r", (15.85, 16.45, 0.28, 2.3, -0.8, 0.7), CREAM, 0.5, 0.08, "EntryDoor"),
        _box("story_plaque", "rear_wall", (-2.0, 2.0, 1.7, 2.45, -6.45, -6.2), CREAM, 0.5, 0.06, "StoryPlaque"),
        _box("stock_rail", "foundation_plinth", (-6.0, 6.0, 0.28, 1.05, 7.35, 7.6), TIMBER, 0.6, 0.05, "StockingSocket"),
        *_planters("foundation_plinth", 0.28, [(-17.4, -16.0, 5.6, 7.2), (16.0, 17.4, 5.6, 7.2)]),
    ]
    pavilion = [
        _box("foundation_plinth", None, (-12.4, 12.4, 0.0, 0.26, -8.2, 9.4), CONCRETE, 0.82, 0.05, "FoundationPlinth"),
        _box("wall_back", "foundation_plinth", (-10.6, 10.6, 0.26, 4.1, -6.8, -6.05), CREAM, 0.58, 0.05, "BuildingEnvelope"),
        _box("wall_l", "foundation_plinth", (-10.6, -9.85, 0.26, 4.1, -6.05, 6.4), CREAM, 0.58, 0.05, "BuildingEnvelope"),
        _box("wall_r", "foundation_plinth", (9.85, 10.6, 0.26, 4.1, -6.05, 6.4), CREAM, 0.58, 0.05, "BuildingEnvelope"),
        _box("wall_front_l", "foundation_plinth", (-10.6, -1.7, 0.26, 4.1, 5.7, 6.45), CREAM, 0.58, 0.05, "BuildingEnvelope"),
        _box("wall_front_r", "foundation_plinth", (1.7, 10.6, 0.26, 4.1, 5.7, 6.45), CREAM, 0.58, 0.05, "BuildingEnvelope"),
        _box("lintel", "wall_front_l", (-10.6, 10.6, 3.15, 4.15, 5.7, 6.45), CREAM, 0.58, 0.05, "BuildingEnvelope"),
        _beam("roof_west", "wall_back", (0.0, 6.35, 0.0, -11.4, 4.15, 0.0, 0.08, 7.4), GALV, 0.32, 0.68, "CorrugatedRoof"),
        _beam("roof_east", "wall_back", (0.0, 6.35, 0.0, 11.4, 4.15, 0.0, 0.08, 7.4), GALV, 0.32, 0.68, "CorrugatedRoof"),
        *_doors("lintel", 0.26, 6.4, half=1.45, height=2.55, rgb=RED),
        _box("louvre", "lintel", (-4.2, 4.2, 4.35, 4.7, 6.2, 6.55), GALV, 0.4, 0.45, "SunLouvre"),
        _box("story_plaque", "wall_front_r", (3.2, 5.4, 1.4, 2.3, 6.45, 6.68), CREAM, 0.5, 0.05, "StoryPlaque"),
        *_planters("foundation_plinth", 0.26, [(-11.8, -10.4, 7.0, 8.6), (10.4, 11.8, 7.0, 8.6)]),
    ]
    gatehouse = [
        _box("foundation_plinth", None, (-9.0, 8.5, 0.0, 0.22, -4.2, 8.0), CONCRETE, 0.8, 0.05, "FoundationPlinth"),
        _box("structural_shell", "foundation_plinth", (-7.2, -1.4, 0.22, 3.25, -2.8, 2.6), WHITE, 0.5, 0.05, "BuildingEnvelope"),
        _cyl("verandah_l", "foundation_plinth", (-6.6, 3.7, 0.22, 2.85, 0.12, 0.12), TIMBER, 0.55, 0.05, "VerandahPost"),
        _cyl("verandah_r", "foundation_plinth", (-2.0, 3.7, 0.22, 2.85, 0.12, 0.12), TIMBER, 0.55, 0.05, "VerandahPost"),
        _box("verandah_roof", "verandah_l", (-7.4, -1.2, 2.75, 3.05, 2.4, 4.6), GALV, 0.34, 0.62, "CorrugatedRoof"),
        *_doors("structural_shell", 0.22, 2.55, half=0.7, height=2.15, rgb=TIMBER),
        _cyl("hinge_post", "foundation_plinth", (0.6, 5.2, 0.22, 1.45, 0.14, 0.14), STEEL, 0.4, 0.7, "BoomPost"),
        _beam("boom_arm", "hinge_post", (0.6, 1.3, 5.2, 7.4, 2.7, 6.6, 0.06, 0.08), YELLOW, 0.4, 0.35, "BoomGate"),
        _box("story_plaque", "structural_shell", (-5.6, -3.4, 1.5, 2.2, 2.6, 2.78), CREAM, 0.5, 0.05, "StoryPlaque"),
        *_planters("foundation_plinth", 0.22, [(-8.4, -7.0, 3.4, 4.8)]),
    ]
    boom_office = [
        _box("foundation_plinth", None, (-10.0, 9.0, 0.0, 0.2, -4.0, 8.4), CONCRETE, 0.82, 0.05, "FoundationPlinth"),
        _box("structural_shell", "foundation_plinth", (-8.2, 4.6, 0.2, 2.7, -2.6, 2.2), BLUE, 0.48, 0.08, "BuildingEnvelope"),
        _box("ticket_glass", "structural_shell", (-1.4, 2.2, 0.9, 2.05, 2.15, 2.32), GLASS, 0.12, 0.2, "TicketWindow"),
        _box("canopy", "structural_shell", (-6.4, 3.4, 2.55, 2.85, 2.1, 4.4), GALV, 0.35, 0.55, "CheckInCanopy"),
        *_doors("structural_shell", 0.2, 2.18, half=0.85, height=2.05, rgb=WHITE),
        _cyl("hinge_post", "foundation_plinth", (-7.6, 5.8, 0.2, 1.25, 0.16, 0.16), STEEL, 0.38, 0.7, "BoomPost"),
        _beam("boom_arm", "hinge_post", (-7.6, 1.08, 5.8, 8.2, 1.18, 5.8, 0.07, 0.1), YELLOW, 0.42, 0.3, "BoomGate"),
        _box("kerb", "foundation_plinth", (-8.4, 8.4, 0.2, 0.38, 6.7, 7.15), RED, 0.7, 0.04, "BarrierKerb"),
        _box("hookup_pedestal", "foundation_plinth", (5.6, 6.5, 0.2, 1.15, 3.2, 4.1), GREEN, 0.45, 0.2, "UtilityHookup"),
        *_planters("foundation_plinth", 0.2, [(6.2, 7.6, -3.2, -1.8)]),
    ]
    dump_point = [
        _box("foundation_plinth", None, (-7.2, 7.2, 0.0, 0.18, -5.4, 6.6), CONCRETE, 0.84, 0.05, "FoundationPlinth"),
        _cyl("water_tank", "foundation_plinth", (-3.4, -2.2, 0.18, 2.55, 0.85, 0.85), BLUE, 0.4, 0.18, "WaterTank"),
        _cyl("standpipe", "foundation_plinth", (0.4, 0.8, 0.18, 1.7, 0.08, 0.08), GALV, 0.32, 0.7, "WaterStand"),
        _box("tap_head", "standpipe", (0.15, 0.7, 1.45, 1.72, 0.55, 1.15), GALV, 0.3, 0.65, "WaterStand"),
        _box("dump_grate", "foundation_plinth", (2.2, 4.6, 0.18, 0.32, -1.3, 1.5), STEEL, 0.55, 0.4, "DumpGrate"),
        _box("kiosk", "foundation_plinth", (-1.5, 1.6, 0.18, 2.35, 3.4, 5.6), CREAM, 0.55, 0.05, "BuildingEnvelope"),
        *_doors("kiosk", 0.18, 5.55, half=0.55, height=1.9, rgb=BLUE),
        _box("hookup_pedestal", "foundation_plinth", (5.0, 6.0, 0.18, 1.05, 3.6, 4.6), GREEN, 0.45, 0.22, "UtilityHookup"),
        *_planters("foundation_plinth", 0.18, [(-6.6, -5.2, 4.4, 5.8)]),
    ]
    shelter = [
        _box("foundation_plinth", None, (-8.5, 8.5, 0.0, 0.16, -6.0, 7.5), CONCRETE, 0.8, 0.05, "FoundationPlinth"),
        _cyl("post_a", "foundation_plinth", (-5.2, -2.4, 0.16, 3.15, 0.16, 0.16), TIMBER, 0.55, 0.05, "VerandahPost"),
        _cyl("post_b", "foundation_plinth", (5.2, -2.4, 0.16, 3.15, 0.16, 0.16), TIMBER, 0.55, 0.05, "VerandahPost"),
        _cyl("post_c", "foundation_plinth", (-5.2, 3.6, 0.16, 3.15, 0.16, 0.16), TIMBER, 0.55, 0.05, "VerandahPost"),
        _cyl("post_d", "foundation_plinth", (5.2, 3.6, 0.16, 3.15, 0.16, 0.16), TIMBER, 0.55, 0.05, "VerandahPost"),
        _box("roof_canopy", "post_a", (-6.2, 6.2, 3.05, 3.4, -3.4, 4.6), GALV, 0.34, 0.68, "CorrugatedRoof"),
        _box("table_top", "foundation_plinth", (-2.2, 2.2, 0.78, 0.92, -0.6, 1.8), TIMBER, 0.6, 0.05, "PicnicTable"),
        _box("table_leg", "foundation_plinth", (-1.8, 1.8, 0.16, 0.78, 0.4, 0.7), TIMBER, 0.6, 0.05, "PicnicTable"),
        _box("amenity_block", "foundation_plinth", (6.0, 8.2, 0.16, 2.7, -4.6, -1.2), CREAM, 0.55, 0.05, "BuildingEnvelope"),
        _box("entry_door_leaf_l", "amenity_block", (6.35, 6.95, 0.16, 2.05, -1.25, -1.05), BLUE, 0.45, 0.1, "EntryDoor"),
        _box("entry_door_leaf_r", "amenity_block", (7.15, 7.75, 0.16, 2.05, -1.25, -1.05), BLUE, 0.45, 0.1, "EntryDoor"),
        _box("bay_stripe", "foundation_plinth", (-4.0, -3.7, 0.16, 0.2, 4.8, 7.0), WHITE, 0.6, 0.04, "BayMark"),
        _box("hookup_pedestal", "foundation_plinth", (-7.4, -6.5, 0.16, 1.0, 5.0, 5.9), GREEN, 0.45, 0.2, "UtilityHookup"),
        *_planters("foundation_plinth", 0.16, [(-8.0, -6.6, -5.2, -3.8)]),
    ]
    shopfront = [
        _box("foundation_plinth", None, (-9.2, 9.2, 0.0, 0.3, -5.5, 8.0), CONCRETE, 0.82, 0.05, "FoundationPlinth"),
        _box("ground_floor", "foundation_plinth", (-8.0, 8.0, 0.3, 3.5, -4.6, 3.4), BRICK, 0.7, 0.04, "BuildingEnvelope"),
        _box("upper_floor", "ground_floor", (-8.0, 8.0, 3.5, 6.7, -4.6, 3.2), CREAM, 0.55, 0.05, "BuildingEnvelope"),
        _box("parapet", "upper_floor", (-8.3, 8.3, 6.7, 7.5, -4.8, 3.4), BRICK, 0.68, 0.04, "Parapet"),
        _cyl("post_l", "foundation_plinth", (-6.2, 5.2, 0.3, 3.15, 0.14, 0.14), TIMBER, 0.55, 0.05, "VerandahPost"),
        _cyl("post_r", "foundation_plinth", (6.2, 5.2, 0.3, 3.15, 0.14, 0.14), TIMBER, 0.55, 0.05, "VerandahPost"),
        _box("verandah_roof", "post_l", (-8.4, 8.4, 3.05, 3.35, 3.3, 6.4), GALV, 0.34, 0.66, "CorrugatedRoof"),
        _box("shop_window", "ground_floor", (-5.4, -1.8, 0.7, 2.5, 3.35, 3.55), GLASS, 0.1, 0.18, "ShopWindow"),
        _box("upper_window", "upper_floor", (-4.6, 4.6, 4.3, 5.9, 3.15, 3.35), GLASS, 0.1, 0.16, "ShopWindow"),
        *_doors("ground_floor", 0.3, 3.4, half=0.9, height=2.4, rgb=TIMBER),
        _box("sign_board", "parapet", (-3.2, 3.2, 6.9, 7.35, 3.35, 3.55), CREAM, 0.5, 0.05, "StoryPlaque"),
        *_planters("foundation_plinth", 0.3, [(-8.6, -7.2, 5.6, 7.2), (7.2, 8.6, 5.6, 7.2)]),
    ]
    bakery = [
        _box("foundation_plinth", None, (-8.0, 8.0, 0.0, 0.24, -5.2, 7.2), CONCRETE, 0.8, 0.05, "FoundationPlinth"),
        _box("structural_shell", "foundation_plinth", (-6.8, 6.8, 0.24, 3.7, -4.2, 3.6), CREAM, 0.55, 0.05, "BuildingEnvelope"),
        _box("main_roof", "structural_shell", (-7.3, 7.3, 3.7, 4.15, -4.6, 3.2), RED, 0.48, 0.12, "CorrugatedRoof"),
        _cyl("chimney", "main_roof", (4.6, -2.4, 4.15, 6.4, 0.38, 0.32), BRICK, 0.7, 0.04, "Chimney"),
        _cyl("post_l", "foundation_plinth", (-5.4, 4.8, 0.24, 2.7, 0.12, 0.12), TIMBER, 0.55, 0.05, "VerandahPost"),
        _cyl("post_r", "foundation_plinth", (5.4, 4.8, 0.24, 2.7, 0.12, 0.12), TIMBER, 0.55, 0.05, "VerandahPost"),
        _beam("bullnose", "post_l", (0.0, 2.65, 3.6, 0.0, 2.15, 6.2, 0.08, 6.6), GALV, 0.36, 0.6, "BullnoseVerandah"),
        _box("display_window", "structural_shell", (-4.4, -1.2, 0.8, 2.3, 3.55, 3.75), GLASS, 0.1, 0.16, "ShopWindow"),
        *_doors("structural_shell", 0.24, 3.58, half=0.8, height=2.3, rgb=RED),
        _box("sign_board", "main_roof", (-2.4, 2.4, 4.15, 4.7, 3.15, 3.4), CREAM, 0.5, 0.05, "StoryPlaque"),
        *_planters("foundation_plinth", 0.24, [(-7.4, -6.0, 5.0, 6.4)]),
    ]
    cenotaph = [
        _box("foundation_plinth", None, (-6.2, 6.2, 0.0, 0.28, -6.2, 6.4), GRANITE, 0.72, 0.06, "FoundationPlinth"),
        _box("step_mid", "foundation_plinth", (-3.6, 3.6, 0.28, 0.62, -3.6, 3.6), GRANITE, 0.7, 0.06, "MemorialStep"),
        _box("step_top", "step_mid", (-2.1, 2.1, 0.62, 1.05, -2.1, 2.1), GRANITE, 0.68, 0.06, "MemorialStep"),
        _cyl("obelisk", "step_top", (0.0, 0.0, 1.05, 7.4, 0.72, 0.16), GRANITE, 0.45, 0.08, "CenotaphShaft"),
        _box("wing_l", "foundation_plinth", (-5.4, -3.8, 0.28, 1.35, -1.6, 1.6), GRANITE, 0.7, 0.06, "MemorialWing"),
        _box("wing_r", "foundation_plinth", (3.8, 5.4, 0.28, 1.35, -1.6, 1.6), GRANITE, 0.7, 0.06, "MemorialWing"),
        _box("story_plaque", "step_top", (-0.7, 0.7, 1.15, 1.85, 1.95, 2.15), (0.25, 0.27, 0.3), 0.4, 0.2, "StoryPlaque"),
        _box("entry_door_leaf_l", "foundation_plinth", (-1.15, -0.08, 0.28, 1.25, 5.35, 5.52), STEEL, 0.4, 0.45, "EntryDoor"),
        _box("entry_door_leaf_r", "foundation_plinth", (0.08, 1.15, 0.28, 1.25, 5.35, 5.52), STEEL, 0.4, 0.45, "EntryDoor"),
        _cyl("lamp_l", "foundation_plinth", (-4.4, 4.6, 0.28, 2.4, 0.08, 0.08), STEEL, 0.35, 0.6, "MemorialLamp"),
        _cyl("lamp_r", "foundation_plinth", (4.4, 4.6, 0.28, 2.4, 0.08, 0.08), STEEL, 0.35, 0.6, "MemorialLamp"),
        *_planters("foundation_plinth", 0.28, [(-5.8, -4.6, -5.4, -4.2), (4.6, 5.8, -5.4, -4.2)]),
    ]
    fire_shed = [
        _box("foundation_plinth", None, (-9.4, 9.4, 0.0, 0.22, -7.0, 7.6), CONCRETE, 0.82, 0.05, "FoundationPlinth"),
        _box("wall_back", "foundation_plinth", (-8.2, 8.2, 0.22, 4.3, -6.2, -5.45), RED, 0.55, 0.08, "BuildingEnvelope"),
        _box("wall_l", "foundation_plinth", (-8.2, -7.4, 0.22, 4.3, -5.45, 5.8), RED, 0.55, 0.08, "BuildingEnvelope"),
        _box("wall_r", "foundation_plinth", (7.4, 8.2, 0.22, 4.3, -5.45, 5.8), RED, 0.55, 0.08, "BuildingEnvelope"),
        _box("wall_front_l", "foundation_plinth", (-8.2, -3.3, 0.22, 4.3, 5.05, 5.8), RED, 0.55, 0.08, "BuildingEnvelope"),
        _box("wall_front_r", "foundation_plinth", (3.3, 8.2, 0.22, 4.3, 5.05, 5.8), RED, 0.55, 0.08, "BuildingEnvelope"),
        _box("lintel", "wall_front_l", (-8.2, 8.2, 3.55, 4.35, 5.05, 5.8), RED, 0.55, 0.08, "BuildingEnvelope"),
        _box("roller_door", "lintel", (-3.05, 3.05, 0.28, 3.45, 5.55, 5.82), CREAM, 0.5, 0.12, "RollerDoor"),
        _box("entry_door_leaf_l", "wall_front_r", (4.0, 4.7, 0.22, 2.2, 5.75, 5.95), WHITE, 0.48, 0.08, "EntryDoor"),
        _box("entry_door_leaf_r", "wall_front_r", (4.9, 5.6, 0.22, 2.2, 5.75, 5.95), WHITE, 0.48, 0.08, "EntryDoor"),
        _box("roof_sheet", "lintel", (-8.8, 8.8, 4.3, 4.65, -6.6, 6.3), GALV, 0.34, 0.7, "CorrugatedRoof"),
        _cyl("hose_reel", "wall_l", (-6.6, -3.2, 0.22, 1.15, 0.42, 0.42), GALV, 0.35, 0.55, "HoseReel"),
        _cyl("siren", "roof_sheet", (0.0, -4.8, 4.65, 5.35, 0.18, 0.18), YELLOW, 0.4, 0.3, "Siren"),
        *_planters("foundation_plinth", 0.22, [(-8.8, -7.4, 6.2, 7.4)]),
    ]
    roadhouse = [
        _box("foundation_plinth", None, (-18.0, 18.0, 0.0, 0.24, -7.0, 14.0), CONCRETE, 0.82, 0.05, "FoundationPlinth"),
        _box("structural_shell", "foundation_plinth", (-15.5, 15.5, 0.24, 4.4, -5.6, 4.2), WHITE, 0.48, 0.06, "BuildingEnvelope"),
        _box("diner_glass", "structural_shell", (-8.0, 8.0, 0.9, 3.2, 4.15, 4.4), GLASS, 0.1, 0.16, "DinerWindow"),
        *_doors("structural_shell", 0.24, 4.2, half=1.3, height=2.4, rgb=BLUE),
        _cyl("canopy_a", "foundation_plinth", (-10.0, 9.0, 0.24, 4.7, 0.22, 0.22), STEEL, 0.4, 0.6, "CanopyPost"),
        _cyl("canopy_b", "foundation_plinth", (10.0, 9.0, 0.24, 4.7, 0.22, 0.22), STEEL, 0.4, 0.6, "CanopyPost"),
        _cyl("canopy_c", "foundation_plinth", (-10.0, 4.8, 0.24, 4.7, 0.22, 0.22), STEEL, 0.4, 0.6, "CanopyPost"),
        _cyl("canopy_d", "foundation_plinth", (10.0, 4.8, 0.24, 4.7, 0.22, 0.22), STEEL, 0.4, 0.6, "CanopyPost"),
        _box("ev_canopy", "canopy_a", (-12.4, 12.4, 4.6, 5.05, 4.2, 11.6), GALV, 0.32, 0.62, "CorrugatedRoof"),
        _box("charger_l", "foundation_plinth", (-4.2, -3.2, 0.24, 1.7, 7.2, 8.3), GREEN, 0.4, 0.25, "EvPedestal"),
        _box("charger_r", "foundation_plinth", (3.2, 4.2, 0.24, 1.7, 7.2, 8.3), GREEN, 0.4, 0.25, "EvPedestal"),
        _box("roof_main", "structural_shell", (-16.2, 16.2, 4.4, 4.85, -6.2, 4.0), GALV, 0.34, 0.66, "CorrugatedRoof"),
        *_planters("foundation_plinth", 0.24, [(-17.2, -15.6, 10.2, 12.0), (15.6, 17.2, 10.2, 12.0)]),
    ]
    wharf = [
        _box("pile_a", None, (-5.4, -4.7, 0.0, 2.4, -6.2, -5.5), TIMBER, 0.65, 0.05, "WharfPile"),
        _box("pile_b", None, (4.7, 5.4, 0.0, 2.4, -6.2, -5.5), TIMBER, 0.65, 0.05, "WharfPile"),
        _box("pile_c", None, (-5.4, -4.7, 0.0, 2.4, 4.8, 5.5), TIMBER, 0.65, 0.05, "WharfPile"),
        _box("pile_d", None, (4.7, 5.4, 0.0, 2.4, 4.8, 5.5), TIMBER, 0.65, 0.05, "WharfPile"),
        _box("wharf_deck", "pile_a", (-6.4, 6.4, 2.25, 2.6, -8.0, 7.2), (0.62, 0.48, 0.32), 0.6, 0.06, "WharfDeck"),
        _box("structural_shell", "wharf_deck", (-4.6, 4.6, 2.6, 5.5, -5.4, 2.8), CREAM, 0.55, 0.05, "BuildingEnvelope"),
        _box("roof_sheet", "structural_shell", (-5.4, 5.4, 5.5, 5.9, -6.2, 3.6), (0.62, 0.28, 0.18), 0.45, 0.2, "CorrugatedRoof"),
        _box("entry_door_leaf_l", "structural_shell", (-1.5, -0.08, 2.6, 4.7, 2.75, 2.95), TIMBER, 0.5, 0.08, "EntryDoor"),
        _box("entry_door_leaf_r", "structural_shell", (0.08, 1.5, 2.6, 4.7, 2.75, 2.95), TIMBER, 0.5, 0.08, "EntryDoor"),
        _beam("shore_ramp", "wharf_deck", (0.0, 2.45, 7.2, 0.0, 0.18, 12.4, 0.1, 1.6), TIMBER, 0.55, 0.08, "WharfRamp"),
        _box("story_plaque", "structural_shell", (2.4, 4.0, 3.4, 4.3, 2.9, 3.1), CREAM, 0.5, 0.05, "StoryPlaque"),
        _box("planter_socket_0", "wharf_deck", (4.6, 5.8, 2.6, 3.15, -6.6, -5.2), SOIL, 0.8, 0.04, "PlanterSocket"),
        _box("harbour_apron", "pile_a", (-11.0, 11.0, 0.02, 0.2, -9.0, 14.5), (0.08, 0.36, 0.70), 0.18, 0.06, "HarbourApron"),
        _box("roof_green_band", "roof_sheet", (-5.6, 5.6, 5.9, 6.2, -6.4, 3.8), (0.10, 0.50, 0.22), 0.5, 0.08, "CorrugatedRoof"),
    ]
    ferry = [
        _box("hull", None, (-4.4, 4.4, 0.0, 1.3, -13.5, 13.5), YELLOW, 0.48, 0.12, "FerryHull"),
        _box("rub_rail", "hull", (-4.55, 4.55, 0.85, 1.1, -13.6, 13.6), STEEL, 0.4, 0.45, "RubRail"),
        _box("wheelhouse", "hull", (-2.3, 2.3, 1.3, 3.7, -2.2, 3.4), WHITE, 0.45, 0.08, "Wheelhouse"),
        _box("wheelhouse_glass", "wheelhouse", (-2.0, 2.0, 2.2, 3.2, 3.25, 3.48), GLASS, 0.1, 0.18, "WheelhouseGlazing"),
        *_doors("wheelhouse", 1.3, 3.4, half=0.55, height=1.7, rgb=BLUE),
        _beam("ramp_fore", "hull", (0.0, 1.15, 13.5, 0.0, 0.16, 18.6, 0.1, 3.3), STEEL, 0.42, 0.55, "FerryRamp"),
        _beam("ramp_aft", "hull", (0.0, 1.15, -13.5, 0.0, 0.2, -18.2, 0.1, 3.3), STEEL, 0.42, 0.55, "FerryRamp"),
        _cyl("sheave_post_l", "hull", (-3.2, -8.0, 1.3, 4.4, 0.18, 0.18), STEEL, 0.38, 0.65, "SheavePost"),
        _cyl("sheave_post_r", "hull", (3.2, 8.0, 1.3, 4.4, 0.18, 0.18), STEEL, 0.38, 0.65, "SheavePost"),
        _cyl("cable_sheave_l", "sheave_post_l", (-3.2, -8.0, 4.15, 4.85, 0.55, 0.55), GALV, 0.3, 0.72, "CableSheave"),
        _cyl("cable_sheave_r", "sheave_post_r", (3.2, 8.0, 4.15, 4.85, 0.55, 0.55), GALV, 0.3, 0.72, "CableSheave"),
        _beam("ferry_cable", "cable_sheave_l", (-3.2, 4.5, -8.0, 3.2, 4.5, 8.0, 0.04, 0.04), STEEL, 0.35, 0.8, "FerryCable"),
        _box("barrier_l", "hull", (-3.6, -3.3, 1.3, 2.15, 10.5, 12.2), RED, 0.5, 0.1, "BarrierArm"),
        _box("planter_socket_0", "hull", (2.8, 3.9, 1.3, 1.85, -1.2, -0.1), SOIL, 0.8, 0.04, "PlanterSocket"),
    ]
    nullarbor = [
        _box("foundation_plinth", None, (-16.0, 16.0, 0.0, 0.22, -7.0, 10.0), (0.78, 0.7, 0.55), 0.78, 0.05, "FoundationPlinth"),
        _box("structural_shell", "foundation_plinth", (-12.5, 10.5, 0.22, 3.9, -5.2, 4.0), OCHRE, 0.62, 0.05, "BuildingEnvelope"),
        _box("roof_sheet", "structural_shell", (-13.2, 11.2, 3.9, 4.3, -5.8, 4.6), GALV, 0.34, 0.68, "CorrugatedRoof"),
        _cyl("post_l", "foundation_plinth", (-8.0, 5.4, 0.22, 3.05, 0.14, 0.14), TIMBER, 0.55, 0.05, "VerandahPost"),
        _cyl("post_r", "foundation_plinth", (6.0, 5.4, 0.22, 3.05, 0.14, 0.14), TIMBER, 0.55, 0.05, "VerandahPost"),
        _box("verandah_roof", "post_l", (-10.0, 8.0, 2.95, 3.25, 3.8, 6.6), GALV, 0.36, 0.62, "CorrugatedRoof"),
        *_doors("structural_shell", 0.22, 4.0, half=1.0, height=2.3, rgb=RED),
        _cyl("rain_tank", "foundation_plinth", (13.0, -2.0, 0.22, 3.15, 1.35, 1.35), GALV, 0.32, 0.55, "RainwaterTank"),
        _box("sign_pylon", "foundation_plinth", (-14.6, -13.9, 0.22, 8.2, 6.2, 6.9), WHITE, 0.45, 0.08, "WaypointPylon"),
        _box("forecourt_lawn", "foundation_plinth", (-15.5, 15.5, 0.22, 0.4, 6.4, 12.8), (0.10, 0.48, 0.20), 0.7, 0.02, "ForecourtLawn"),
        _box("fuel_pad", "foundation_plinth", (-8.0, 8.0, 0.4, 0.55, 7.2, 11.4), (0.10, 0.28, 0.62), 0.4, 0.08, "FuelPad"),
        _box("sign_board", "sign_pylon", (-15.4, -13.1, 6.4, 7.7, 5.7, 7.3), YELLOW, 0.45, 0.1, "StoryPlaque"),
        _box("hookup_pedestal", "foundation_plinth", (8.6, 9.7, 0.22, 1.2, 6.4, 7.5), GREEN, 0.42, 0.22, "UtilityHookup"),
        *_planters("foundation_plinth", 0.22, [(-15.2, -13.6, -5.4, -3.8)]),
    ]
    door_joints = lambda mass: [
        ("datum", None, 0.04, 4.0, mass),
        ("door_l", 0, 1.15, 2.1, 40.0),
        ("door_r", 0, 1.15, 2.1, 40.0),
        ("roof", 0, 0.12, 6.0, 400.0),
    ]
    models = [
        _model(
            slug="showground-heritage-grandstand",
            title="Showground heritage grandstand",
            blurb="Long timber grandstand with three red seat tiers, a sloping corrugated roof on verandah posts, and end doors.",
            reference="Reusable showground grandstand archetype for a public oval. Not a measured stand and not a residence.",
            tint=(0.72, 0.28, 0.16),
            seed=11301,
            mass=18000.0,
            coat=0.04,
            lat=-35.229,
            lon=149.148,
            elev=570.0,
            parts=grandstand,
            joints=door_joints(12000.0) + [("tier", 0, 0.05, 8.0, 2000.0)],
            clips=["grandstand_roof_rattle", *DOOR_CLIPS],
            triggers=PORTAL,
            morphs=["NightVerandahWarmGlow", "SeatLoadSag"],
        ),
        _model(
            slug="showground-poultry-craft-pavilion",
            title="Showground craft pavilion",
            blurb="Gable-roofed corrugated hall with a walk-in double door and sun louvre. Produce displays are empty sockets, not baked organisms.",
            reference="Reusable show-hall archetype. Craft and produce judging uses stocking and planting sockets only.",
            tint=CREAM,
            seed=11302,
            mass=9000.0,
            coat=0.03,
            lat=-35.356,
            lon=149.231,
            elev=570.0,
            parts=pavilion,
            joints=door_joints(6000.0),
            clips=["pavilion_door_swing", *DOOR_CLIPS],
            triggers=PORTAL,
            morphs=["NightVerandahWarmGlow", "LouvreTrack"],
        ),
        _model(
            slug="showground-caretaker-gatehouse",
            title="Showground caretaker gatehouse",
            blurb="Small public gate office with a posted verandah and a raised yellow boom arm. It is a check-in building, not a dwelling.",
            reference="Reusable showground gate archetype on a public oval entry. No residential coordinate.",
            tint=WHITE,
            seed=11303,
            mass=2400.0,
            coat=0.05,
            lat=-35.254,
            lon=149.441,
            elev=700.0,
            parts=gatehouse,
            joints=[
                ("datum", None, 0.04, 3.0, 1800.0),
                ("boom_arm", 0, 1.25, 6.5, 28.0),
                ("door_l", 0, 1.1, 2.0, 22.0),
                ("door_r", 0, 1.1, 2.0, 22.0),
            ],
            clips=["boom_gate_raise", *DOOR_CLIPS],
            triggers=["trigger_boom_gate_check_in", *PORTAL],
            morphs=["NightVerandahWarmGlow", "BoomArmLift"],
        ),
        _model(
            slug="caravan-park-boom-gate-office",
            title="Caravan park boom-gate office",
            blurb="Low blue check-in office, ticket window, and a long horizontal boom across the vehicle lane, plus a utility hookup pedestal.",
            reference="Reusable public caravan-park office archetype. The datum is a rounded public waypoint, not a home.",
            tint=BLUE,
            seed=11304,
            mass=2100.0,
            coat=0.06,
            lat=-35.280,
            lon=149.130,
            elev=560.0,
            parts=boom_office,
            joints=[
                ("datum", None, 0.04, 3.0, 1600.0),
                ("boom_arm", 0, 1.3, 8.0, 32.0),
                ("door_l", 0, 1.1, 2.0, 20.0),
                ("door_r", 0, 1.1, 2.0, 20.0),
            ],
            clips=["boom_gate_raise", *DOOR_CLIPS],
            triggers=["trigger_boom_gate_check_in", "trigger_water_or_ev_hookup", *PORTAL],
            morphs=["NightVerandahWarmGlow", "BoomArmLift"],
        ),
        _model(
            slug="dump-point-water-fill-station",
            title="Dump-point and water-fill station",
            blurb="Concrete pad with a blue header tank, standpipe, dump grate, kiosk door, and a hookup pedestal.",
            reference="Reusable public dump-point archetype for showgrounds and highway bays.",
            tint=BLUE,
            seed=11305,
            mass=1600.0,
            coat=0.02,
            lat=-34.853,
            lon=148.909,
            elev=500.0,
            parts=dump_point,
            joints=door_joints(900.0) + [("standpipe", 0, 0.2, 1.4, 15.0)],
            clips=["tap_valve_turn", *DOOR_CLIPS],
            triggers=["trigger_water_or_ev_hookup", *PORTAL],
            morphs=["NightVerandahWarmGlow", "TankLevel"],
        ),
        _model(
            slug="highway-rest-area-shelter-bay",
            title="Highway rest-area shelter bay",
            blurb="Four-post corrugated picnic shelter, table, amenity-block doors, a bay stripe, and a water hookup.",
            reference="Reusable public highway rest-area shelter. Not a private pull-off at a residence.",
            tint=GALV,
            seed=11306,
            mass=1400.0,
            coat=0.04,
            lat=-34.840,
            lon=148.910,
            elev=480.0,
            parts=shelter,
            joints=door_joints(700.0),
            clips=["shelter_roof_tick", *DOOR_CLIPS],
            triggers=["trigger_water_or_ev_hookup", *PORTAL],
            morphs=["NightVerandahWarmGlow", "RoofTick"],
        ),
        _model(
            slug="country-main-street-verandah-shopfront",
            title="Country main-street verandah shopfront",
            blurb="Two-storey brick and cream commercial front with a posted corrugated verandah, shop window, and double doors.",
            reference="Reusable main-street commercial chamber. Public shopfront, not a dwelling.",
            tint=BRICK,
            seed=11307,
            mass=12000.0,
            coat=0.03,
            lat=-35.442,
            lon=149.799,
            elev=690.0,
            parts=shopfront,
            joints=door_joints(8000.0),
            clips=["shop_bell", *DOOR_CLIPS],
            triggers=PORTAL,
            morphs=["NightVerandahWarmGlow", "SignLamp"],
        ),
        _model(
            slug="country-bakery-general-store",
            title="Country bakery and general store",
            blurb="Single-storey cream shop with a red corrugated roof, brick chimney, bullnose verandah, and a display window.",
            reference="Reusable country commercial bakery. The chimney and awning distinguish it from the two-storey shopfront.",
            tint=CREAM,
            seed=11308,
            mass=7000.0,
            coat=0.03,
            lat=-35.450,
            lon=149.790,
            elev=690.0,
            parts=bakery,
            joints=door_joints(4500.0) + [("chimney", 0, 0.02, 2.0, 400.0)],
            clips=["shop_bell", *DOOR_CLIPS],
            triggers=PORTAL,
            morphs=["NightVerandahWarmGlow", "OvenVentPulse"],
        ),
        _model(
            slug="regional-war-memorial-cenotaph",
            title="Regional war memorial cenotaph",
            blurb="Granite steps, a tapering obelisk, low wings, a dark plaque, and a small pair of gate leaves. A place of quiet public remembrance.",
            reference="Reusable town memorial archetype in a public park setting. Non-violent. No residential coordinate.",
            tint=GRANITE,
            seed=11309,
            mass=9000.0,
            coat=0.02,
            lat=-34.754,
            lon=149.719,
            elev=640.0,
            parts=cenotaph,
            joints=[
                ("datum", None, 0.02, 4.0, 7000.0),
                ("gate_l", 0, 1.0, 1.2, 18.0),
                ("gate_r", 0, 1.0, 1.2, 18.0),
                ("lamp", 0, 0.08, 2.2, 12.0),
            ],
            clips=["memorial_lamp_glow", *DOOR_CLIPS],
            triggers=PORTAL,
            morphs=["NightVerandahWarmGlow", "LampWarmth"],
        ),
        _model(
            slug="cfs-rfs-rural-fire-shed",
            title="Rural fire brigade shed",
            blurb="Red corrugated shed with a cream roller door in a framed opening, a personnel door, hose reel, and roof siren.",
            reference="Reusable public rural fire-service shed archetype for CFS and RFS brigades.",
            tint=RED,
            seed=11310,
            mass=4800.0,
            coat=0.05,
            lat=-36.235,
            lon=149.125,
            elev=800.0,
            parts=fire_shed,
            joints=[
                ("datum", None, 0.04, 4.0, 3200.0),
                ("roller_door", 0, 0.2, 3.2, 180.0),
                ("door_l", 0, 1.1, 2.0, 20.0),
                ("door_r", 0, 1.1, 2.0, 20.0),
            ],
            clips=["roller_door_raise", *DOOR_CLIPS],
            triggers=PORTAL,
            morphs=["NightVerandahWarmGlow", "SirenLampPulse"],
        ),
        _model(
            slug="ev-highway-service-roadhouse",
            title="EV highway service roadhouse",
            blurb="Long white roadhouse, diner glazing, and a forward corrugated canopy over two green charger pedestals.",
            reference="Reusable public highway service archetype with an electrical hookup. Not a home.",
            tint=WHITE,
            seed=11311,
            mass=16000.0,
            coat=0.08,
            lat=-34.510,
            lon=144.850,
            elev=90.0,
            parts=roadhouse,
            joints=door_joints(11000.0) + [("canopy", 0, 0.06, 12.0, 800.0)],
            clips=["canopy_lamp_track", *DOOR_CLIPS],
            triggers=["trigger_water_or_ev_hookup", *PORTAL],
            morphs=["NightVerandahWarmGlow", "ChargerLamp"],
        ),
        _model(
            slug="port-douglas-sugar-wharf-pavilion",
            title="Port Douglas sugar-wharf pavilion",
            blurb="Timber piles, a raised deck, a cream shed under a rust-red corrugated roof, hinged doors, and a shore ramp down to y near 0.",
            reference="Characteristic public heritage wharf massing at Port Douglas. Not a measured conservation model.",
            tint=(0.62, 0.36, 0.22),
            seed=11312,
            mass=11000.0,
            coat=0.04,
            lat=-16.484,
            lon=145.465,
            elev=3.0,
            parts=wharf,
            joints=[
                ("datum", None, 0.04, 3.0, 8000.0),
                ("door_l", 0, 1.1, 2.0, 30.0),
                ("door_r", 0, 1.1, 2.0, 30.0),
                ("ramp", 0, 0.35, 5.0, 200.0),
            ],
            clips=["wharf_ramp_settle", *DOOR_CLIPS],
            triggers=PORTAL,
            morphs=["NightVerandahWarmGlow", "DeckLoadSag"],
        ),
        _model(
            slug="daintree-cable-ferry",
            title="Daintree cable ferry",
            blurb="Yellow vehicular ferry hull on y=0, fore and aft loading ramps, cable sheaves, a wheelhouse door, and no baked river surface.",
            reference="Characteristic Daintree River cable ferry. The river itself stays in an eco-intent water model. Public crossing datum only.",
            tint=YELLOW,
            seed=11313,
            mass=28000.0,
            coat=0.1,
            lat=-16.258,
            lon=145.422,
            elev=2.0,
            parts=ferry,
            joints=[
                ("datum", None, 0.05, 8.0, 20000.0),
                ("ramp_fore", 0, 0.7, 5.0, 900.0),
                ("ramp_aft", 0, 0.7, 5.0, 900.0),
                ("sheave", 0, 0.5, 1.2, 80.0),
                ("door_l", 0, 1.0, 1.6, 25.0),
            ],
            clips=["cable_ferry_ramp_lower", "sheave_turn", *DOOR_CLIPS],
            triggers=["trigger_ferry_river_crossing", *PORTAL],
            morphs=["NightVerandahWarmGlow", "RampLoadSag"],
        ),
        _model(
            slug="nullarbor-roadhouse-waypoint",
            title="Nullarbor roadhouse waypoint",
            blurb="Ochre roadhouse with a corrugated verandah, a round rain tank, a tall waypoint sign, and a water-or-EV hookup pedestal.",
            reference="Characteristic public Nullarbor highway waypoint. Isolated service building, not a residence.",
            tint=OCHRE,
            seed=11314,
            mass=15000.0,
            coat=0.04,
            lat=-31.068,
            lon=130.898,
            elev=90.0,
            parts=nullarbor,
            joints=door_joints(10000.0) + [("sign", 0, 0.04, 7.5, 200.0)],
            clips=["waypoint_sign_lamp", *DOOR_CLIPS],
            triggers=["trigger_water_or_ev_hookup", *PORTAL],
            morphs=["NightVerandahWarmGlow", "SignLamp"],
        ),
    ]
    for model in models:
        model.setdefault("epoch_from", 2013)
        model.setdefault("epoch_to", 2026)
        model.setdefault("portals", True)
        model.setdefault("setback", False)
        model.setdefault("storeys", 1)
        model.setdefault("hz", (180.0, 640.0))
        _validate(model)
    slugs = [model["slug"] for model in models]
    if len(slugs) != len(set(slugs)) or len(models) != 14:
        raise SystemExit("TW-13 model list is not 14 unique slugs")
    needed = {
        "trigger_boom_gate_check_in",
        "trigger_portal_enter_pavilion",
        "trigger_water_or_ev_hookup",
        "trigger_ferry_river_crossing",
    }
    present = {name for model in models for name in model["triggers"]}
    if not needed <= present:
        raise SystemExit(f"missing class triggers: {sorted(needed - present)}")
    return models


def _validate(model: dict) -> None:
    keys = [part[0] for part in model["parts"]]
    if len(keys) != len(set(keys)):
        raise SystemExit(f"duplicate part key in {model['slug']}")
    known = set(keys)
    raw_min_y = 1e9
    for part in model["parts"]:
        parent = part[1]
        if parent and parent not in known:
            raise SystemExit(f"{model['slug']} parent {parent} missing")
        if part[2] == "box":
            x0, x1, y0, y1, z0, z1 = part[3]
            if not (x0 < x1 and y0 < y1 and z0 < z1):
                raise SystemExit(f"{model['slug']} box {part[0]} is not ordered")
            if y0 < -1e-6:
                raise SystemExit(f"{model['slug']} {part[0]} is below y=0")
            raw_min_y = min(raw_min_y, y0)
        elif part[2] == "cyl":
            _cx, _cz, y0, y1, _r0, _r1 = part[3]
            if y1 <= y0 or y0 < -1e-6:
                raise SystemExit(f"{model['slug']} cyl {part[0]} is invalid")
            raw_min_y = min(raw_min_y, y0)
        elif part[2] == "beam":
            _x0, y0, _z0, _x1, y1, _z1, _hu, _hs = part[3]
            raw_min_y = min(raw_min_y, y0, y1)
    if raw_min_y > 0.02:
        raise SystemExit(f"{model['slug']} does not touch y=0")
    if "NightVerandahWarmGlow" not in model["morphs"]:
        raise SystemExit(f"{model['slug']} missing NightVerandahWarmGlow")
    if "trigger_portal_enter_pavilion" not in model["triggers"]:
        raise SystemExit(f"{model['slug']} missing portal trigger")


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


def model_aabb(model: dict) -> tuple[list[float], list[float]]:
    points = [point for part in model["parts"] for ring in sections_for(part) for point in ring]
    xs = [point[0] for point in points]
    ys = [point[1] for point in points]
    zs = [point[2] for point in points]
    min_y = min(ys)
    mins = [min(xs), 0.0 if min_y <= 0.05 else min_y, min(zs)]
    maxs = [max(xs), max(ys), max(zs)]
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
        for i in range(3):
            t = i / 2.0
            y = y0 + (y1 - y0) * t
            radius = r0 + (r1 - r0) * t
            ring = []
            for k in range(8):
                angle = 2.0 * math.pi * k / 8.0
                ring.append([cx + radius * math.cos(angle), y, cz + radius * math.sin(angle)])
            rings.append(ring)
        return rings
    return _beam_rings(geom)


def emit_vibe(model: dict) -> str:
    slug = model["slug"]
    entity = f"https://qualia.poiesis.org/entities/{slug}"
    aabb_min, aabb_max = model_aabb(model)
    length = max(0.5, aabb_max[2] - aabb_min[2])
    width = max(0.5, aabb_max[0] - aabb_min[0])
    height = max(0.5, aabb_max[1] - aabb_min[1])
    lines = [
        f"// {model['title']}",
        "// TW-13 made-world artefact. DOM-AX-1: poiesis:hasPlantingSocket and poiesis:hasStockingSocket only.",
        "// No baked organism mesh and no natural terrain. Basal contact y=0.0 m. +Y up, +Z forward.",
        'requires [capability("capability.invoke")];',
        "",
        'let dom_ax_1 = "poiesis:hasPlantingSocket poiesis:hasStockingSocket";',
        "",
    ]
    if model["portals"]:
        area = max(24.0, width * length * 0.35)
        lines.append(
            'let portals = capability.invoke("qualia.openworld.compose_enterable_interior_exterior_portals", {'
            f"footprint_area_m2:{n(area)},storeys:{int(model['storeys'])},window_wall_ratio:0.28"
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
        "    bands: [6, 2], band_strength: 0.32, roughness: 0.48, metallic: 0.0800",
        "});",
        'let surface_pbr_set = capability.invoke("hypermedia.surface.pack_pbr_set", {',
        "    colour: surface_maps.colour, normal: surface_maps.normal, orm: surface_maps.orm",
        "});",
        'let bsdf = capability.invoke("hypermedia.surface.compile_bsdf_graph", {',
        '    closure: "principled_v2", '
        f"base_color: [{n(tint[0])},{n(tint[1])},{n(tint[2])}],",
        "    roughness: 0.45, metallic: 0.0800, ior: 1.5, coat_weight: 0.0, thin_film_nm: 0.0",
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
        f'        graph_iri: "{entity}#socket_entry_threshold_socket_vehicle_bay_socket_utility_hookup_socket_planting",',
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
        "    area_override: { bounds_min: [-40.0, -2.0, -40.0], bounds_max: [40.0, 40.0, 40.0], gravity: [0.0, -9.81, 0.0], linear_damping: 0.2, wind: [0.4, 0.0, 0.1] },",
        "    dt: 0.016, steps: 4, substeps: 2, ground_y: 0.0",
        "});",
        'let nla_eval = capability.invoke("hypermedia.kinetics.evaluate_nla_channelbag", {',
        f"    strips: [{','.join(strips)}],",
        "    eval_time: 0.6",
        "});",
        'let kf_track = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {',
        "    keyframes: [",
        "        { time: 0.0, value: [0.0, 0.0, 0.0] },",
        "        { time: 0.6, value: [0.0, 0.35, 0.0] },",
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
        'let impo_bake = capability.invoke("hypermedia.manifold.bake_raytraced_emf_impostor_10d", {',
        "    source_10d: pbr_base, impostor_grid: 4, impostor_view_resolution: 16, aa_samples: 1",
        "});",
        'let material_m64 = capability.invoke("hypermedia.geodesy.compile_m64", {',
        f"    origin_lat_lon: [{n(model['lat'])}, {n(model['lon'])}], base_elevation_m: {n(model['elev'])}, grid_side: 16, record_mode: \"strata\",",
        "    strokes: [",
        '        { op: "raise", x: 8.0, y: 8.0, radius: 4.0, strength: 0.04, falloff: "gaussian" },',
        '        { op: "smooth", x: 8.0, y: 8.0, radius: 6.0, strength: 0.2, falloff: "gaussian" }',
        "    ]",
        "});",
        'let field_emf = capability.invoke("hypermedia.electromagnetics.compile_emf", {',
        "    origin: [-4.0, 0.0, -4.0], voxel_size: 2.0, grid_dims: [4, 4, 4], epoch_s: 1554076800.0,",
        "    sources: [{ position: [0.0, 1.5, 0.5], e_amplitude: [3.0, 2.4, 1.6], wavelength_nm: 590.0, phase: 0.0, stokes: [0.08, 0.0, 0.0] }],",
        '    dipoles: [{ position: [0.0, 1.0, 0.0], dipole_moment: [0.01, 0.02, 0.01], carrier_hz: 900000000.0, potential_v: 24.0, label: "verandah_service_bus" }],',
        f'    constitutive: {{ epsilon_r: 5.2, mu_r: 1.0, conductivity_s_per_m: 0.02, model: "made_world_regional_shell", label: "{slug} emf" }}',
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
        f'    audio: mixed_cue, bitrate: 64000, format: "qac", species_id: "{slug}", cue_profile: "rural_gate_ferry_shop_bell_v1"',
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
        "    { key: \"lods/impostor-emf.10d\", resource: impo_bake.asset },",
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
    socket_names = (
        "socket_entry_threshold",
        "socket_story_plaque",
        "socket_vehicle_bay",
        "socket_utility_hookup",
        "socket_planting_aref",
    )
    sockets = "\n".join(f"    poiesis:hasSocket <{entity}#{name}> ;" for name in socket_names)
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
    poiesis:hasSelfhoodRecord <{entity}#selfhood> ;
    poiesis:hasAgencyRecord <{entity}#agency> ;
{sockets}
    poiesis:curbMassKg "{model["mass"]}"^^xsd:decimal ;
    poiesis:groundContact "plinth_y_0" ;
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
    selfhood = f"""@prefix charter: <https://qualia.poiesis.org/charter/> .
@prefix poiesis: <https://qualia.poiesis.org/ontology#> .

# Selfhood binding for {title}. Natural persons keep moral rights and human dignity.
<{entity}#selfhood> a charter:SelfhoodBinding ;
    charter:protects charter:HumanDignity, charter:MoralRights, charter:Selfhood ;
    charter:holderClass charter:NaturalPerson ;
    charter:note "This record does not mint a personal identifier and does not name a dwelling." .

<{entity}> poiesis:hasSelfhoodRecord <{entity}#selfhood> .
"""
    agency = f"""@prefix charter: <https://qualia.poiesis.org/charter/> .
@prefix poiesis: <https://qualia.poiesis.org/ontology#> .

# Human-agency binding for {title}. People-led civics stay distinct from government civic readings.
<{entity}#agency> a charter:AgencyBinding ;
    charter:protects charter:HumanAgency, charter:Custodianship ;
    charter:requirement <https://qualia.poiesis.org/req/REQ-CIVICS-001> ;
    charter:note "Custodianship is held by natural persons and community stewards under the Permissive Commons." .

<{entity}> poiesis:hasAgencyRecord <{entity}#agency> .
"""
    return {
        "index.n3": index,
        "artefact.n3": artefact,
        "shapes.shacl.ttl": shapes,
        "selfhood.n3": selfhood,
        "agency.n3": agency,
        "custodianship-charter.n3": scaffold.render_custodianship_charter_n3(slug, "made_world", title),
    }


def emit_plenum(model: dict) -> dict:
    slug = model["slug"]
    plenum = scaffold.render_plenum_manifest(
        slug, "made_world", "prop_structure", model["title"], mass_kg=model["mass"], joint_count=len(model["joints"])
    )
    aabb_min, aabb_max = model_aabb(model)
    span = max(aabb_max[i] - aabb_min[i] for i in range(3))
    plenum["spatial_topology"]["aabb_min_m"] = aabb_min
    plenum["spatial_topology"]["aabb_max_m"] = aabb_max
    plenum["spatial_topology"]["bounding_sphere_m"] = round(span * 0.75, 3)
    clips = {clip: {"duration_s": 1.4, "looping": True, "stride_m": 0.0} for clip in model["clips"]}
    plenum["kinematics_animation"]["state_graph"] = {"default_clip": model["clips"][0], "clips": clips}
    plenum["kinematics_animation"]["rig"]["joint_count"] = len(model["joints"])
    plenum["interactions_affordances"]["trigger_volumes"] = [
        {"id": name, "shape": "sphere", "radius_m": 16.0, "kind": "civic_trigger"} for name in model["triggers"]
    ]
    plenum["interactions_affordances"]["smart_object_slots"] = [
        {"affordance_iri": "poiesis:EnterablePortal", "id": "socket_entry_threshold", "max_concurrent": 8},
        {"affordance_iri": "poiesis:VehicleBay", "id": "socket_vehicle_bay", "max_concurrent": 4},
        {"affordance_iri": "poiesis:UtilityHookup", "id": "socket_utility_hookup", "max_concurrent": 4},
        {"affordance_iri": "poiesis:hasPlantingSocket", "id": "socket_planting_aref", "max_concurrent": 4},
        {"affordance_iri": "poiesis:hasStockingSocket", "id": "socket_stocking_aref", "max_concurrent": 2},
        {"affordance_iri": "poiesis:StoryCapsule", "id": "socket_story_plaque", "max_concurrent": 1},
    ]
    plenum["persistence_provenance"]["historical_epoch_clock"] = {
        "valid_from_year": model["epoch_from"],
        "valid_to_year": model["epoch_to"],
    }
    plenum["persistence_provenance"]["geodetic_note"] = (
        "Rounded public waypoint centroid for the strata column. Not a residence and not a street address."
    )
    plenum["sensory_spectral_acoustic"]["acoustic_profile"]["cues"][0]["entry"] = f"dist/{slug}-cue.qac"
    return plenum


def emit_readme(model: dict) -> str:
    return f"""# {model["title"]}

Standalone made-world model (`{model["slug"]}`), one directory, one artefact.

{model["blurb"]}

{model["reference"]}

Authored geometric interpretation. Basal contact on y = 0.0 m, +Y up, +Z forward. Manufactured parts only. Planting and stocking sockets are `poiesis:hasPlantingSocket` and `poiesis:hasStockingSocket` references; this folder does not bake organisms or natural terrain. The strata column uses a rounded public waypoint, not a residential coordinate.

Custodianship stays with natural persons and community stewards under human rights, human dignity, human agency, moral rights, selfhood, and the Permissive Commons. REQ-CIVICS-001 keeps government civic readings distinct from people-led civics. License: CC-BY-NC-ND-4.0.

Copyright (c) 2026 Timothy Charles Holborn.
"""


def emit_manifest(model: dict) -> str:
    text = scaffold.render_manifest_yaml(model["slug"], "made_world", model["title"])
    return text.replace("fiction: false", "fiction: true", 1)


def write_sources(model: dict) -> Path:
    slug = model["slug"]
    root = POIESIS / slug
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
        raise RuntimeError(f"command failed ({completed.returncode}): {args[0]} {args[1] if len(args) > 1 else ''}")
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
    run_cmd([str(SYNTH), "preview", "--asset", str(asset), "--out", str(out)], timeout=300)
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
    run_dir = RUNS / f"tw13-{slug}-{stamp}"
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
        timeout=600,
    )
    install_export(model, export_dir, hmc)
    compile_q42(model, run_dir)
    preview_model(model, run_dir)
    print(f"installed {root}")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Generate TW-13 showground and town archetype repositories")
    parser.add_argument("--only", default="", help="Comma-separated slugs")
    parser.add_argument("--sources-only", action="store_true")
    args = parser.parse_args(argv)
    if not SYNTH.is_file() and not args.sources_only:
        print(f"missing {SYNTH}")
        return 1
    selected = {item.strip() for item in args.only.split(",") if item.strip()}
    models = [model for model in town_models() if not selected or model["slug"] in selected]
    if selected and len(models) != len(selected):
        print("unknown slug in --only")
        return 1
    if not selected and len(models) != 14:
        print("expected 14 models")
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
