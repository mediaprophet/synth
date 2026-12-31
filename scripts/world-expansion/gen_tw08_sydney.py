#!/usr/bin/env python3
"""TW-08: eight standalone Sydney landmark poiesis models.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

One manufactured building or wharf per directory. Reuses the sealed TW-06
produce chain (sweep assembly, SKL2, MRP1, EONT, GTOP, impostor, cue, emf,
m64). Writes only TW-08 owned paths. Does not commit.
"""
from __future__ import annotations

import argparse
import importlib.util
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
PACKET = "TW-08"


def load_pipeline():
    path = HERE / "gen_tw06_canberra_cityscape.py"
    spec = importlib.util.spec_from_file_location("gen_tw06_canberra_cityscape", path)
    if spec is None or spec.loader is None:
        raise SystemExit(f"cannot load {path}")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    mod.PACKET = PACKET
    original = mod.emit_vibe

    def emit_vibe(model: dict) -> str:
        return original(model).replace("TW-06", "TW-08")

    mod.emit_vibe = emit_vibe
    original_run = mod.run_cmd

    def run_cmd(args: list[str], timeout: int) -> None:
        original_run(args, max(int(timeout), 720))

    mod.run_cmd = run_cmd
    return mod


PIPE = load_pipeline()
import gen_tw07_melbourne as contact_kit  # noqa: E402

_emit_tw06 = PIPE.emit_vibe


def _emit_with_contacts(model: dict) -> str:
    saved = model["parts"]
    planned, sockets, notes = contact_kit.plan_contacts(saved, PIPE.sections_for)
    if notes:
        print(f"contacts {model['slug']}: {len(notes)}", flush=True)
        for line in notes[:24]:
            print(f"  {line}", flush=True)
        extra = len(notes) - 24
        if extra > 0:
            print(f"  ... {extra} more", flush=True)
    model["parts"] = planned
    try:
        text = _emit_tw06(model).replace("TW-06", "TW-08")
    finally:
        model["parts"] = saved
    return contact_kit.inject_contact_sockets(text, sockets)


PIPE.emit_vibe = _emit_with_contacts
box = PIPE._box
cyl = PIPE._cyl
model = PIPE._model

LIMESTONE = (0.84, 0.80, 0.72)
GLASS = (0.38, 0.58, 0.70)
BRONZE = (0.62, 0.42, 0.22)
CONCRETE = (0.58, 0.57, 0.55)
WHITE = (0.92, 0.92, 0.90)
STEEL = (0.28, 0.30, 0.33)
SANDSTONE = (0.78, 0.66, 0.48)
OCHRE = (0.74, 0.52, 0.32)
BRICK = (0.62, 0.26, 0.18)
TIMBER = (0.58, 0.38, 0.20)
CHARCOAL = (0.20, 0.22, 0.26)
GOLD = (0.80, 0.64, 0.28)
DARK = (0.10, 0.11, 0.12)
CRANE = (0.78, 0.62, 0.14)
IRON = (0.32, 0.33, 0.34)
DECK = (0.45, 0.32, 0.20)

CIVIC = [
    "trigger_portal_enter_foyer",
    "trigger_story_capsule_anchor",
    "trigger_dusk_architectural_lighting",
    "trigger_steward_charter_inspect",
]


def sydney_models() -> list[dict]:
    """Characteristic public massings. Real lengths are named in each README."""
    icc_parts = [
        box("foundation_plinth", None, (-20, 20, 0.0, 0.55, -16, 18), CONCRETE, 0.86, 0.04, "FoundationPlinth"),
        box("exhibition_hall", "foundation_plinth", (-16, 16, 0.55, 8.6, -14, 1.5), WHITE, 0.48, 0.12, "BuildingEnvelope"),
        box("crystal_base", "exhibition_hall", (-8, 8, 0.55, 13.5, 1.2, 13.5), GLASS, 0.08, 0.16, "CrystalTheatre"),
        box("crystal_facet_l", "crystal_base", (-13.5, -3.5, 0.55, 16.8, 2.4, 11.5), GLASS, 0.08, 0.18, "CrystalFacet"),
        box("crystal_facet_r", "crystal_base", (3.5, 13.5, 0.55, 15.2, 3.2, 12.4), GLASS, 0.08, 0.18, "CrystalFacet"),
        box("crystal_peak", "crystal_base", (-2.6, 2.6, 13.5, 22.4, 4.6, 10.2), GLASS, 0.06, 0.22, "CrystalPeak"),
        box("foyer_glass", "foundation_plinth", (-6.2, 6.2, 0.55, 6.4, 12.8, 17.4), GLASS, 0.1, 0.14, "FoyerGlazing"),
        box("entry_door_leaf_l", "foyer_glass", (-2.8, -0.12, 0.55, 3.5, 17.15, 17.4), BRONZE, 0.4, 0.35, "SlidingDoor"),
        box("entry_door_leaf_r", "foyer_glass", (0.12, 2.8, 0.55, 3.5, 17.15, 17.4), BRONZE, 0.4, 0.35, "SlidingDoor"),
        box("roof_canopy", "exhibition_hall", (-18, 18, 8.6, 9.35, -15.5, 3.2), WHITE, 0.42, 0.18, "RoofCanopy"),
        box("planter_socket_l", "foundation_plinth", (-18.2, -16.6, 0.55, 1.35, 14.2, 16.2), (0.42, 0.34, 0.26), 0.8, 0.04, "PlanterSocket"),
        box("planter_socket_r", "foundation_plinth", (16.6, 18.2, 0.55, 1.35, 14.2, 16.2), (0.42, 0.34, 0.26), 0.8, 0.04, "PlanterSocket"),
    ]
    quay_parts = [
        cyl("pile_a", None, (-2.4, -12.0, 0.0, 2.35, 0.32, 0.32), CONCRETE, 0.8, 0.05, "WharfPile"),
        cyl("pile_b", None, (2.4, -12.0, 0.0, 2.35, 0.32, 0.32), CONCRETE, 0.8, 0.05, "WharfPile"),
        cyl("pile_c", None, (-2.4, 0.0, 0.0, 2.35, 0.32, 0.32), CONCRETE, 0.8, 0.05, "WharfPile"),
        cyl("pile_d", None, (2.4, 0.0, 0.0, 2.35, 0.32, 0.32), CONCRETE, 0.8, 0.05, "WharfPile"),
        cyl("pile_e", None, (-2.4, 12.0, 0.0, 2.35, 0.32, 0.32), CONCRETE, 0.8, 0.05, "WharfPile"),
        cyl("pile_f", None, (2.4, 12.0, 0.0, 2.35, 0.32, 0.32), CONCRETE, 0.8, 0.05, "WharfPile"),
        box("wharf_deck", None, (-3.6, 3.6, 2.35, 2.85, -16, 16.5), DECK, 0.72, 0.04, "WharfDeck"),
        box("pavilion_shell", "wharf_deck", (-2.7, 2.7, 2.85, 6.4, -5, 8.5), WHITE, 0.4, 0.08, "BuildingEnvelope"),
        box("pavilion_roof", "pavilion_shell", (-4.0, 4.0, 6.4, 7.15, -6.2, 9.6), WHITE, 0.38, 0.12, "RoofCanopy"),
        box("entry_door_leaf_l", "pavilion_shell", (-1.5, -0.08, 2.85, 5.1, 8.35, 8.6), GLASS, 0.12, 0.1, "EntryDoor"),
        box("entry_door_leaf_r", "pavilion_shell", (0.08, 1.5, 2.85, 5.1, 8.35, 8.6), GLASS, 0.12, 0.1, "EntryDoor"),
        box("gangway_hinge", "wharf_deck", (-1.35, 1.35, 2.05, 2.85, 15.4, 18.8), STEEL, 0.4, 0.55, "GangwayHinge"),
        box("gangway_ramp", "gangway_hinge", (-1.2, 1.2, 0.95, 2.25, 18.0, 22.8), STEEL, 0.42, 0.5, "BoardingGangway"),
        box("gangway_toe", "gangway_ramp", (-1.25, 1.25, 0.0, 1.25, 22.0, 26.6), STEEL, 0.45, 0.48, "GangwayToe"),
        cyl("bell_post", "wharf_deck", (-2.7, -10.5, 2.85, 5.6, 0.1, 0.1), STEEL, 0.35, 0.6, "BellPost"),
        box("harbour_bell", "bell_post", (-3.15, -2.25, 5.15, 5.85, -10.95, -10.05), BRONZE, 0.32, 0.65, "HarbourBell"),
        box("planter_socket", "wharf_deck", (2.4, 3.3, 2.85, 3.45, -14.5, -13.4), (0.42, 0.34, 0.26), 0.8, 0.04, "PlanterSocket"),
    ]
    rocks_parts = [
        box("foundation_plinth", None, (-10, 10, 0.0, 0.4, -6.5, 8), CONCRETE, 0.84, 0.05, "FoundationPlinth"),
        box("sandstone_shell", "foundation_plinth", (-8, 8, 0.4, 8.4, -5, 5.4), OCHRE, 0.78, 0.02, "BuildingEnvelope"),
        box("arcade_pier_0", "sandstone_shell", (-7.2, -6.3, 0.4, 5.5, 5.2, 6.15), OCHRE, 0.8, 0.02, "ArcadePier"),
        box("arcade_pier_1", "sandstone_shell", (-4.3, -3.4, 0.4, 5.5, 5.2, 6.15), OCHRE, 0.8, 0.02, "ArcadePier"),
        box("arcade_pier_2", "sandstone_shell", (-1.4, -0.5, 0.4, 5.5, 5.2, 6.15), OCHRE, 0.8, 0.02, "ArcadePier"),
        box("arcade_pier_3", "sandstone_shell", (0.5, 1.4, 0.4, 5.5, 5.2, 6.15), OCHRE, 0.8, 0.02, "ArcadePier"),
        box("arcade_pier_4", "sandstone_shell", (3.4, 4.3, 0.4, 5.5, 5.2, 6.15), OCHRE, 0.8, 0.02, "ArcadePier"),
        box("arcade_pier_5", "sandstone_shell", (6.3, 7.2, 0.4, 5.5, 5.2, 6.15), OCHRE, 0.8, 0.02, "ArcadePier"),
        box("arcade_lintel", "sandstone_shell", (-7.6, 7.6, 5.35, 6.35, 5.15, 6.25), OCHRE, 0.76, 0.02, "ArcadeLintel"),
        box("parapet", "sandstone_shell", (-8.3, 8.3, 8.4, 9.35, -5.3, 5.6), OCHRE, 0.74, 0.03, "Parapet"),
        box("iron_roof", "parapet", (-8.8, 8.8, 9.35, 10.05, -5.8, 6.4), IRON, 0.55, 0.35, "IronRoof"),
        box("chimney", "iron_roof", (5.6, 7.0, 10.05, 14.6, -3.6, -2.2), OCHRE, 0.82, 0.02, "Chimney"),
        box("verandah_post_l", "foundation_plinth", (-6.8, -6.35, 0.4, 3.35, 6.5, 6.95), IRON, 0.45, 0.5, "VerandahPost"),
        box("verandah_post_r", "foundation_plinth", (6.35, 6.8, 0.4, 3.35, 6.5, 6.95), IRON, 0.45, 0.5, "VerandahPost"),
        box("verandah_beam", "verandah_post_l", (-7.2, 7.2, 3.25, 3.6, 6.4, 7.05), IRON, 0.42, 0.48, "VerandahBeam"),
        box("entry_door_leaf_l", "sandstone_shell", (-2.5, -0.1, 0.4, 3.3, 6.05, 6.3), DARK, 0.5, 0.2, "EntryDoor"),
        box("entry_door_leaf_r", "sandstone_shell", (0.1, 2.5, 0.4, 3.3, 6.05, 6.3), DARK, 0.5, 0.2, "EntryDoor"),
        box("planter_socket", "foundation_plinth", (-9.2, -8.1, 0.4, 1.15, 6.3, 7.5), (0.42, 0.34, 0.26), 0.8, 0.04, "PlanterSocket"),
    ]
    central_parts = [
        box("foundation_plinth", None, (-18, 18, 0.0, 0.5, -10, 16), CONCRETE, 0.84, 0.05, "FoundationPlinth"),
        box("concourse_hall", "foundation_plinth", (-16, 16, 0.5, 7.8, -8, 8), SANDSTONE, 0.7, 0.03, "BuildingEnvelope"),
        box("arch_pier_l", "concourse_hall", (-5.2, -1.8, 0.5, 9.4, 7.6, 10.2), SANDSTONE, 0.72, 0.03, "GrandArchPier"),
        box("arch_pier_r", "concourse_hall", (1.8, 5.2, 0.5, 9.4, 7.6, 10.2), SANDSTONE, 0.72, 0.03, "GrandArchPier"),
        box("arch_ring", "arch_pier_l", (-5.6, 5.6, 8.2, 10.4, 7.5, 10.4), SANDSTONE, 0.7, 0.03, "GrandArchRing"),
        box("entry_door_leaf_l", "concourse_hall", (-1.7, -0.08, 0.5, 3.8, 9.95, 10.25), DARK, 0.48, 0.25, "EntryDoor"),
        box("entry_door_leaf_r", "concourse_hall", (0.08, 1.7, 0.5, 3.8, 9.95, 10.25), DARK, 0.48, 0.25, "EntryDoor"),
        box("clocktower_shaft", "concourse_hall", (-3.3, 3.3, 7.8, 29.5, -2.4, 4.4), SANDSTONE, 0.68, 0.04, "Clocktower"),
        box("clock_face_front", "clocktower_shaft", (-1.7, 1.7, 21.2, 24.6, 4.25, 4.55), DARK, 0.35, 0.15, "ClockFace"),
        box("minute_hand", "clock_face_front", (-0.14, 0.14, 22.85, 24.45, 4.55, 4.85), GOLD, 0.28, 0.7, "MinuteHand"),
        box("hour_hand", "clock_face_front", (0.15, 1.45, 22.55, 22.9, 4.55, 4.82), GOLD, 0.28, 0.7, "HourHand"),
        box("clock_face_side", "clocktower_shaft", (3.15, 3.45, 21.2, 24.6, -0.6, 2.8), DARK, 0.35, 0.15, "ClockFace"),
        box("tower_cornice", "clocktower_shaft", (-4.2, 4.2, 29.5, 30.8, -3.2, 5.2), SANDSTONE, 0.66, 0.04, "Cornice"),
        box("pyramid_mid", "tower_cornice", (-2.5, 2.5, 30.8, 34.2, -1.5, 3.5), SANDSTONE, 0.66, 0.04, "PyramidRoof"),
        box("pyramid_cap", "pyramid_mid", (-1.15, 1.15, 34.2, 36.2, -0.15, 2.15), SANDSTONE, 0.64, 0.04, "PyramidRoof"),
        cyl("cupola", "pyramid_cap", (0.0, 1.0, 36.2, 39.4, 1.45, 0.72), SANDSTONE, 0.6, 0.05, "Cupola"),
        cyl("cupola_lantern", "cupola", (0.0, 1.0, 39.4, 40.6, 0.42, 0.28), GOLD, 0.32, 0.45, "CupolaLantern"),
        cyl("spire", "cupola_lantern", (0.0, 1.0, 40.6, 44.2, 0.18, 0.04), GOLD, 0.3, 0.6, "Spire"),
        box("planter_socket_l", "foundation_plinth", (-16.4, -14.8, 0.5, 1.3, 12.2, 14.0), (0.42, 0.34, 0.26), 0.8, 0.04, "PlanterSocket"),
        box("planter_socket_r", "foundation_plinth", (14.8, 16.4, 0.5, 1.3, 12.2, 14.0), (0.42, 0.34, 0.26), 0.8, 0.04, "PlanterSocket"),
    ]
    uts_parts = [
        box("foundation_plinth", None, (-13, 13, 0.0, 0.4, -11, 12), CONCRETE, 0.82, 0.06, "FoundationPlinth"),
        box("podium_mass", "foundation_plinth", (-11, 11, 0.4, 4.4, -9, 6.2), CHARCOAL, 0.5, 0.22, "BuildingEnvelope"),
        box("lecture_atrium", "podium_mass", (-7.2, 7.2, 4.4, 13.8, -7, 4.2), GLASS, 0.1, 0.12, "LectureAtrium"),
        box("entry_door_leaf_l", "podium_mass", (-2.2, -0.1, 0.4, 3.3, 6.05, 6.3), GLASS, 0.12, 0.15, "EntryDoor"),
        box("entry_door_leaf_r", "podium_mass", (0.1, 2.2, 0.4, 3.3, 6.05, 6.3), GLASS, 0.12, 0.15, "EntryDoor"),
        box("roof_screen", "lecture_atrium", (-8, 8, 13.8, 14.5, -7.4, 4.6), CHARCOAL, 0.42, 0.4, "RoofScreen"),
    ]
    fin_heights = [17.2, 11.4, 19.6, 10.2, 18.4, 12.8, 20.2, 9.6, 16.0]
    for index, height in enumerate(fin_heights):
        x = -8.4 + index * 2.1
        uts_parts.append(
            box(
                f"screen_fin_{index}",
                "podium_mass",
                (x - 0.22, x + 0.22, 0.4, height, 6.55, 7.35),
                CHARCOAL,
                0.4,
                0.55,
                "GlassScreenFin",
            )
        )
    uts_parts.append(
        box("planter_socket", "foundation_plinth", (-12.2, -10.8, 0.4, 1.15, 8.2, 9.6), (0.42, 0.34, 0.26), 0.8, 0.04, "PlanterSocket")
    )
    eveleigh_parts = [
        box("foundation_plinth", None, (-30, 30, 0.0, 0.35, -9, 9), CONCRETE, 0.86, 0.04, "FoundationPlinth"),
        box("brick_hall", "foundation_plinth", (-27, 27, 0.35, 7.6, -6.5, 6.5), BRICK, 0.78, 0.02, "BuildingEnvelope"),
        box("gantry_rail_n", "brick_hall", (-26.5, 26.5, 7.15, 7.55, 5.6, 6.15), STEEL, 0.4, 0.6, "GantryRail"),
        box("gantry_rail_s", "brick_hall", (-26.5, 26.5, 7.15, 7.55, -6.15, -5.6), STEEL, 0.4, 0.6, "GantryRail"),
        box("crane_bridge", "gantry_rail_n", (3.2, 5.4, 7.55, 8.7, -6.8, 6.8), CRANE, 0.45, 0.4, "GantryCrane"),
        box("hoist", "crane_bridge", (3.7, 4.9, 4.8, 7.55, -0.55, 0.55), CRANE, 0.42, 0.45, "CraneHoist"),
        box("roller_door_w", "brick_hall", (-27.15, -26.55, 0.35, 6.4, -3.8, 3.8), IRON, 0.5, 0.45, "RollerDoor"),
        box("roller_door_e", "brick_hall", (26.55, 27.15, 0.35, 6.4, -3.8, 3.8), IRON, 0.5, 0.45, "RollerDoor"),
        box("entry_door_leaf_l", "brick_hall", (-1.4, -0.08, 0.35, 2.8, 6.4, 6.65), DARK, 0.5, 0.2, "EntryDoor"),
        box("entry_door_leaf_r", "brick_hall", (0.08, 1.4, 0.35, 2.8, 6.4, 6.65), DARK, 0.5, 0.2, "EntryDoor"),
    ]
    for index, x0 in enumerate((-24, -14, -4, 6, 16)):
        eveleigh_parts.append(
            box(f"sawtooth_{index}", "brick_hall", (x0, x0 + 8.2, 7.6, 11.4, -6.2, 1.2), IRON, 0.48, 0.35, "SawtoothBay")
        )
        eveleigh_parts.append(
            box(f"clerestory_{index}", f"sawtooth_{index}", (x0 + 0.4, x0 + 7.6, 10.5, 11.25, 1.05, 2.15), GLASS, 0.1, 0.08, "Clerestory")
        )
    eveleigh_parts.append(
        box("planter_socket", "foundation_plinth", (24.2, 26.0, 0.35, 1.1, 7.0, 8.4), (0.42, 0.34, 0.26), 0.8, 0.04, "PlanterSocket")
    )
    quad_parts = [
        box("foundation_plinth", None, (-15, 15, 0.0, 0.45, -15, 15), CONCRETE, 0.84, 0.04, "FoundationPlinth"),
        box("range_west", "foundation_plinth", (-13, -6.2, 0.45, 9.6, -13, 13), SANDSTONE, 0.74, 0.03, "CloisterRange"),
        box("range_east", "foundation_plinth", (6.2, 13, 0.45, 9.6, -13, 13), SANDSTONE, 0.74, 0.03, "CloisterRange"),
        box("range_north", "foundation_plinth", (-13, 13, 0.45, 9.6, -13, -6.2), SANDSTONE, 0.74, 0.03, "CloisterRange"),
        box("range_south_l", "foundation_plinth", (-13, -2.4, 0.45, 8.4, 6.2, 13), SANDSTONE, 0.74, 0.03, "CloisterRange"),
        box("range_south_r", "foundation_plinth", (2.4, 13, 0.45, 8.4, 6.2, 13), SANDSTONE, 0.74, 0.03, "CloisterRange"),
        box("cloister_lintel", "range_south_l", (-13, 13, 8.15, 9.5, 6.2, 13.2), SANDSTONE, 0.72, 0.03, "CloisterLintel"),
        box("quad_tower", "cloister_lintel", (-3.6, 3.6, 9.5, 24.2, 7.4, 13.0), SANDSTONE, 0.7, 0.03, "GothicTower"),
        box("crenel_l", "quad_tower", (-3.8, -2.2, 24.2, 26.0, 7.2, 8.6), SANDSTONE, 0.72, 0.03, "Crenellation"),
        box("crenel_c", "quad_tower", (-0.7, 0.7, 24.2, 26.0, 7.2, 8.6), SANDSTONE, 0.72, 0.03, "Crenellation"),
        box("crenel_r", "quad_tower", (2.2, 3.8, 24.2, 26.0, 7.2, 8.6), SANDSTONE, 0.72, 0.03, "Crenellation"),
        box("crenel_back", "quad_tower", (-3.8, 3.8, 24.2, 25.6, 11.6, 13.2), SANDSTONE, 0.72, 0.03, "Crenellation"),
        cyl("pinnacle_l", "quad_tower", (-3.3, 8.0, 24.2, 28.4, 0.38, 0.12), SANDSTONE, 0.7, 0.03, "Pinnacle"),
        cyl("pinnacle_r", "quad_tower", (3.3, 8.0, 24.2, 28.4, 0.38, 0.12), SANDSTONE, 0.7, 0.03, "Pinnacle"),
        box("clock_face", "quad_tower", (-1.25, 1.25, 16.8, 19.4, 12.9, 13.2), DARK, 0.35, 0.12, "ClockFace"),
        box("entry_door_leaf_l", "range_south_l", (-2.2, -0.1, 0.45, 3.5, 12.85, 13.15), DARK, 0.5, 0.15, "EntryDoor"),
        box("entry_door_leaf_r", "range_south_r", (0.1, 2.2, 0.45, 3.5, 12.85, 13.15), DARK, 0.5, 0.15, "EntryDoor"),
        box("planter_socket", "foundation_plinth", (-1.3, 1.3, 0.45, 1.05, -1.2, 1.2), (0.42, 0.34, 0.26), 0.8, 0.04, "PlanterSocket"),
        box("east_glass", "range_east", (12.85, 13.45, 2.1, 7.4, -10, 10), GLASS, 0.12, 0.16, "CloisterGlass"),
        box("west_glass", "range_west", (-13.45, -12.85, 2.1, 7.4, -10, 10), (0.76, 0.14, 0.16), 0.35, 0.08, "CloisterGlass"),
    ]
    scientia_parts = [
        box("foundation_plinth", None, (-16, 16, 0.0, 0.3, -11, 12), CONCRETE, 0.8, 0.05, "FoundationPlinth"),
        box("ceremonial_steps", "foundation_plinth", (-6.5, 6.5, 0.3, 1.05, 6.2, 11.2), LIMESTONE, 0.7, 0.04, "CeremonialSteps"),
        box("glass_hall", "ceremonial_steps", (-10, 10, 1.05, 7.0, -6.5, 6.2), GLASS, 0.1, 0.1, "BuildingEnvelope"),
        box("timber_canopy", "glass_hall", (-15.5, 15.5, 7.0, 8.05, -10, 9.5), TIMBER, 0.62, 0.04, "TimberCanopy"),
        box("column_l", "foundation_plinth", (-13.2, -12.2, 0.3, 7.0, 7.4, 8.5), TIMBER, 0.6, 0.04, "TimberColumn"),
        box("column_r", "foundation_plinth", (12.2, 13.2, 0.3, 7.0, 7.4, 8.5), TIMBER, 0.6, 0.04, "TimberColumn"),
        box("entry_door_leaf_l", "glass_hall", (-2.0, -0.08, 1.05, 3.6, 6.05, 6.3), TIMBER, 0.5, 0.08, "EntryDoor"),
        box("entry_door_leaf_r", "glass_hall", (0.08, 2.0, 1.05, 3.6, 6.05, 6.3), TIMBER, 0.5, 0.08, "EntryDoor"),
    ]
    for index, y0 in enumerate((1.7, 2.55, 3.4, 4.25, 5.1, 5.95)):
        scientia_parts.append(
            box(
                f"louvre_{index}",
                "glass_hall",
                (10.05, 11.55, y0, y0 + 0.22, -5.8, 5.8),
                TIMBER,
                0.55,
                0.06,
                "SunLouvre",
            )
        )
    scientia_parts.append(
        box("planter_socket", "foundation_plinth", (-15.2, -13.6, 0.3, 1.05, 8.6, 10.2), (0.42, 0.34, 0.26), 0.8, 0.04, "PlanterSocket")
    )
    return [
        model(
            slug="icc-sydney-convention-centre",
            title="ICC Sydney convention centre",
            blurb="Darling Harbour crystalline faceted glass theatre rising over a white exhibition hall, with a walk-in foyer and separate sliding door leaves.",
            reference="Characteristic massing of ICC Sydney (opened December 2016) at Darling Harbour: faceted glass theatre and exhibition hall. Not a survey BIM. Public landmark only.",
            tint=(0.72, 0.82, 0.88),
            seed=10801,
            mass=42000.0,
            coat=0.12,
            lat=-33.8765,
            lon=151.1998,
            elev=6.0,
            epoch_from=2016,
            epoch_to=2026,
            valid_note="2016-12",
            portals=True,
            setback=False,
            storeys=4,
            hz=(180.0, 640.0),
            clips=["EntryDoorsSlide", "CrystalAtriumSettle", "DuskWindowGlow"],
            triggers=CIVIC + ["trigger_exhibition_atrium_enter"],
            morphs=["NightWindowWarmGlow", "DoorLeafSlide"],
            joints=[
                ("datum", None, 0.04, 3.0, 18000.0),
                ("door_l", 0, 0.8, 1.8, 90.0),
                ("door_r", 0, 0.8, 1.8, 90.0),
                ("crystal", 0, 0.05, 8.0, 2400.0),
            ],
            parts=icc_parts,
        ),
        model(
            slug="circular-quay-ferry-wharf",
            title="Circular Quay ferry wharf",
            blurb="Harbour ferry pavilion on piles, with a hinged boarding gangway ramp and a separate harbour bell. No water surface is baked into the model.",
            reference="Characteristic Circular Quay ferry-terminal pavilion: deck, shelter, and articulated gangway. Public wharf only. Not a hydrographic survey.",
            tint=(0.90, 0.91, 0.88),
            seed=10802,
            mass=2800.0,
            coat=0.04,
            lat=-33.8612,
            lon=151.2108,
            elev=3.0,
            epoch_from=2013,
            epoch_to=2026,
            portals=True,
            setback=False,
            storeys=1,
            hz=(523.0, 1046.0),
            clips=["GangwayRampLower", "HarbourBellSwing", "EntryDoorsOpen"],
            triggers=CIVIC + ["trigger_gangway_ramp_lower", "trigger_harbour_bell"],
            morphs=["NightWindowWarmGlow", "GangwayFlex"],
            joints=[
                ("datum", None, 0.04, 2.4, 1600.0),
                ("gangway", 0, 0.7, 6.5, 380.0),
                ("bell", 0, 0.45, 0.5, 18.0),
                ("door_l", 0, 0.9, 1.6, 40.0),
                ("door_r", 0, 0.9, 1.6, 40.0),
            ],
            parts=quay_parts,
        ),
        model(
            slug="the-rocks-sandstone-heritage-terrace",
            title="The Rocks sandstone heritage terrace",
            blurb="1880s Hawkesbury-sandstone warehouse terrace with an arched gallery front, iron verandah, chimney, and hinged walk-in doors.",
            reference="Characteristic 1880s Hawkesbury sandstone warehouse terrace at The Rocks. Public heritage street frontage. Not a measured conservation model.",
            tint=(0.74, 0.52, 0.32),
            seed=10803,
            mass=6400.0,
            coat=0.02,
            lat=-33.8598,
            lon=151.2087,
            elev=12.0,
            epoch_from=2013,
            epoch_to=2026,
            portals=True,
            setback=False,
            storeys=2,
            hz=(140.0, 420.0),
            clips=["HeritageDoorsOpen", "VerandahSettle", "DuskWindowGlow"],
            triggers=CIVIC + ["trigger_gallery_portal_enter"],
            morphs=["NightWindowWarmGlow", "DoorLeafSwing"],
            joints=[
                ("datum", None, 0.04, 2.2, 4000.0),
                ("door_l", 0, 1.1, 1.7, 55.0),
                ("door_r", 0, 1.1, 1.7, 55.0),
                ("verandah", 0, 0.08, 3.0, 180.0),
            ],
            parts=rocks_parts,
        ),
        model(
            slug="sydney-central-clocktower-concourse",
            title="Sydney Central clocktower concourse",
            blurb="1906 sandstone terminal: wide grand-arch concourse and a tall clocktower with separate hour and minute hands plus a pyramidal spire.",
            reference="Characteristic 1906 Central station sandstone clocktower and arched concourse. Public terminal frontage. Not a station operations model.",
            tint=(0.78, 0.68, 0.50),
            seed=10804,
            mass=38000.0,
            coat=0.03,
            lat=-33.8829,
            lon=151.2066,
            elev=22.0,
            epoch_from=2013,
            epoch_to=2026,
            portals=True,
            setback=False,
            storeys=3,
            hz=(220.0, 880.0),
            clips=["ClockHandsRotate", "GrandArchDoorsOpen", "DuskWindowGlow"],
            triggers=CIVIC + ["trigger_clock_hands_rotate"],
            morphs=["NightWindowWarmGlow", "ClockHandSweep"],
            joints=[
                ("datum", None, 0.04, 4.0, 20000.0),
                ("minute_hand", 0, 6.2, 1.2, 2.0),
                ("hour_hand", 0, 6.2, 0.8, 2.4),
                ("door_l", 0, 0.9, 1.8, 70.0),
                ("door_r", 0, 0.9, 1.8, 70.0),
            ],
            parts=central_parts,
        ),
        model(
            slug="uts-broadway-innovation-podium",
            title="UTS Broadway innovation podium",
            blurb="Contemporary Broadway podium with a glass lecture atrium and an irregular vertical glass-screen fin wall.",
            reference="Characteristic UTS Broadway innovation building: screened glass facade over a walk-in lecture podium. Public campus frontage. Not a campus BIM.",
            tint=(0.28, 0.32, 0.36),
            seed=10805,
            mass=16000.0,
            coat=0.06,
            lat=-33.8832,
            lon=151.2007,
            elev=18.0,
            epoch_from=2013,
            epoch_to=2026,
            portals=True,
            setback=False,
            storeys=5,
            hz=(200.0, 760.0),
            clips=["ScreenFinSettle", "LectureDoorsOpen", "DuskWindowGlow"],
            triggers=CIVIC + ["trigger_lecture_atrium_enter"],
            morphs=["NightWindowWarmGlow", "ScreenFinShade"],
            joints=[
                ("datum", None, 0.04, 3.2, 9000.0),
                ("screen", 0, 0.12, 6.0, 600.0),
                ("door_l", 0, 0.9, 1.7, 50.0),
                ("door_r", 0, 0.9, 1.7, 50.0),
            ],
            parts=uts_parts,
        ),
        model(
            slug="south-eveleigh-locomotive-workshop",
            title="South Eveleigh locomotive workshop",
            blurb="1887 red-brick multi-bay industrial hall with sawtooth clerestories, a travelling gantry crane, and roller doors at each end.",
            reference="Characteristic 1887 Eveleigh locomotive workshop: long red-brick bays, sawtooth roof, gantry, and roller doors. Public innovation-workshop frontage. Not a heritage survey.",
            tint=(0.62, 0.28, 0.20),
            seed=10806,
            mass=22000.0,
            coat=0.02,
            lat=-33.8947,
            lon=151.1934,
            elev=20.0,
            epoch_from=2013,
            epoch_to=2026,
            portals=True,
            setback=False,
            storeys=2,
            hz=(90.0, 280.0),
            clips=["GantryCraneTravel", "RollerDoorsLift", "DuskWindowGlow"],
            triggers=CIVIC + ["trigger_gantry_crane_travel", "trigger_roller_door_open"],
            morphs=["NightWindowWarmGlow", "CraneBridgeTravel"],
            joints=[
                ("datum", None, 0.04, 6.0, 14000.0),
                ("crane", 0, 0.2, 12.0, 1400.0),
                ("roller_w", 0, 0.5, 3.2, 220.0),
                ("roller_e", 0, 0.5, 3.2, 220.0),
                ("door_l", 0, 0.9, 1.6, 40.0),
            ],
            parts=eveleigh_parts,
        ),
        model(
            slug="usyd-main-quadrangle",
            title="University of Sydney main quadrangle",
            blurb="Camperdown Gothic Revival sandstone quadrangle: cloister ranges around an open court, a crenellated clocktower, and a walk-in cloister portal.",
            reference="Characteristic University of Sydney main quadrangle: sandstone cloisters and Gothic clocktower. Public campus court. Not a measured fabric model.",
            tint=(0.70, 0.58, 0.42),
            seed=10807,
            mass=28000.0,
            coat=0.02,
            lat=-33.8855,
            lon=151.1885,
            elev=28.0,
            epoch_from=2013,
            epoch_to=2026,
            portals=True,
            setback=False,
            storeys=3,
            hz=(196.0, 784.0),
            clips=["CloisterDoorsOpen", "TowerCrenelSettle", "DuskWindowGlow"],
            triggers=CIVIC + ["trigger_cloister_portal_enter"],
            morphs=["NightWindowWarmGlow", "DoorLeafSwing"],
            joints=[
                ("datum", None, 0.04, 4.0, 16000.0),
                ("door_l", 0, 1.0, 1.8, 70.0),
                ("door_r", 0, 1.0, 1.8, 70.0),
                ("tower", 0, 0.05, 10.0, 3000.0),
            ],
            parts=quad_parts,
        ),
        model(
            slug="unsw-sydney-scientia-pavilion",
            title="UNSW Sydney Scientia pavilion",
            blurb="Kensington ceremonial hall: deep timber canopy, glass walls, stacked sun louvres, and a walk-in pair of doors on ceremonial steps.",
            reference="Characteristic UNSW Kensington Scientia building: timber-and-glass louvred ceremonial hall. Public campus frontage. Not a campus BIM.",
            tint=(0.62, 0.42, 0.24),
            seed=10808,
            mass=5400.0,
            coat=0.05,
            lat=-33.9173,
            lon=151.2312,
            elev=32.0,
            epoch_from=2013,
            epoch_to=2026,
            portals=True,
            setback=False,
            storeys=2,
            hz=(240.0, 720.0),
            clips=["LouvreTrack", "CeremonialDoorsOpen", "DuskWindowGlow"],
            triggers=CIVIC + ["trigger_louvre_track"],
            morphs=["NightWindowWarmGlow", "LouvreTilt"],
            joints=[
                ("datum", None, 0.04, 2.6, 3200.0),
                ("louvre_bank", 0, 0.55, 4.0, 90.0),
                ("door_l", 0, 0.9, 1.6, 45.0),
                ("door_r", 0, 0.9, 1.6, 45.0),
            ],
            parts=scientia_parts,
        ),
    ]


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Generate TW-08 Sydney landmark repositories")
    parser.add_argument("--only", default="", help="Comma-separated slugs")
    parser.add_argument("--sources-only", action="store_true")
    args = parser.parse_args(argv)
    if not PIPE.SYNTH.is_file():
        print(f"missing {PIPE.SYNTH}")
        return 1
    selected = {item.strip() for item in args.only.split(",") if item.strip()}
    models = [item for item in sydney_models() if not selected or item["slug"] in selected]
    if len(models) != (len(selected) or 8):
        print("unknown slug in --only")
        return 1
    failures = []
    for item in models:
        print(f"== {item['slug']}", flush=True)
        try:
            if args.sources_only:
                PIPE.write_sources(item)
            else:
                PIPE.produce_model(item)
        except Exception as exc:  # noqa: BLE001 — report and continue the batch
            failures.append(f"{item['slug']}: {exc}")
            print(f"FAIL {item['slug']}: {exc}", flush=True)
    if failures:
        print("failures:")
        for item in failures:
            print(" ", item)
        return 1
    print(f"completed {len(models)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
