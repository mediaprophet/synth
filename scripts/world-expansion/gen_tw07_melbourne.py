#!/usr/bin/env python3
"""TW-07: nine standalone Melbourne landmark poiesis models.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

One manufactured building or bridge per directory. Writes only the slugs
owned by TW-07 under C:\\github\\poiesis and this generator. Produce and
preview staging stays create-only under C:\\github\\synth\\target-prod\\runs.
Does not commit. DOM-AX-1: planter sockets only, no organism meshes.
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
PACKET = "TW-07"

# Part row: (key, parent|None, kind, geom, rgb, roughness, metallic, semantic)
# box: (x0, x1, y0, y1, z0, z1)
# cyl: (cx, cz, y0, y1, r0, r1) axis +Y
# wedge: (x0, x1, y0, y1, z0, z1, shift_x) top ring translated in +X
# pediment: (x0, x1, y0, y1, z0, z1) width shrinks toward the ridge
# arch: (z0, z1, y_base, rise, tube_r, x_center) tubular rib in the YZ plane


def _box(key, parent, geom, rgb, rough, metal, semantic):
    return (key, parent, "box", geom, rgb, rough, metal, semantic)


def _cyl(key, parent, geom, rgb, rough, metal, semantic):
    return (key, parent, "cyl", geom, rgb, rough, metal, semantic)


def _wedge(key, parent, geom, rgb, rough, metal, semantic):
    return (key, parent, "wedge", geom, rgb, rough, metal, semantic)


def _pediment(key, parent, geom, rgb, rough, metal, semantic):
    return (key, parent, "pediment", geom, rgb, rough, metal, semantic)


def _arch(key, parent, geom, rgb, rough, metal, semantic):
    return (key, parent, "arch", geom, rgb, rough, metal, semantic)


def _model(**kwargs):
    return kwargs


LIMESTONE = (0.84, 0.80, 0.72)
GLASS = (0.38, 0.58, 0.70)
BRONZE = (0.62, 0.42, 0.22)
CONCRETE = (0.58, 0.57, 0.55)
SANDSTONE = (0.78, 0.68, 0.50)
BLUESTONE = (0.30, 0.32, 0.36)
BRICK = (0.62, 0.28, 0.18)
BRICK_DARK = (0.46, 0.20, 0.14)
TIMBER = (0.55, 0.36, 0.18)
YELLOW = (0.93, 0.72, 0.12)
CREAM = (0.90, 0.86, 0.76)
WHITE = (0.93, 0.92, 0.88)
STEEL = (0.55, 0.58, 0.62)
STEEL_DARK = (0.28, 0.30, 0.33)
IRON = (0.22, 0.18, 0.16)
PLANTER = (0.42, 0.36, 0.28)
GREEN = (0.18, 0.62, 0.38)
MAGENTA = (0.72, 0.18, 0.42)
CYAN = (0.20, 0.62, 0.72)
GOLD = (0.72, 0.58, 0.28)


def _columns(prefix, parent, xs, cz, y0, y1, radius, rgb, rough, metal, semantic):
    parts = []
    for index, x in enumerate(xs):
        parts.append(
            _cyl(
                f"{prefix}_{index}",
                parent,
                (float(x), float(cz), float(y0), float(y1), float(radius), float(radius)),
                rgb,
                rough,
                metal,
                semantic,
            )
        )
    return parts


def _common(**extra):
    base = {
        "portals": True,
        "setback": False,
        "coat": 0.06,
        "epoch_from": 2013,
        "epoch_to": 2026,
        "triggers": [
            "trigger_portal_enter_foyer",
            "trigger_story_capsule_anchor",
            "trigger_dusk_architectural_lighting",
            "trigger_steward_charter_inspect",
        ],
        "morphs": ["NightWindowWarmGlow", "ServiceLouvreFlex"],
    }
    base.update(extra)
    return base


def melbourne_models() -> list[dict]:
    """Characteristic public massings. Not survey BIM. One model per directory."""
    door = BRONZE
    return [
        _model(
            **_common(
                slug="melbourne-convention-exhibition-centre",
                title="Melbourne Convention and Exhibition Centre",
                blurb="South Wharf exhibition hall under a row of leaning yellow steel blade canopies, with a glass plenary concourse.",
                reference="Characteristic massing of the South Wharf convention centre: long hall and angled yellow steel blades. Not a measured survey.",
                tint=YELLOW,
                seed=10701,
                mass=42000.0,
                coat=0.22,
                lat=-37.825,
                lon=144.954,
                elev=8.0,
                storeys=3,
                hz=(140.0, 480.0),
                clips=["EntryDoorsSwing", "BladeCanopySettle", "DuskWindowGlow"],
                morphs=["NightWindowWarmGlow", "BladeCanopyFlex"],
                triggers=[
                    "trigger_portal_enter_foyer",
                    "trigger_story_capsule_anchor",
                    "trigger_dusk_architectural_lighting",
                    "trigger_steward_charter_inspect",
                    "trigger_plenary_concourse",
                ],
                joints=[
                    ("datum", None, 0.04, 2.4, 18000.0),
                    ("door_l", 0, 1.2, 1.8, 90.0),
                    ("door_r", 0, 1.2, 1.8, 90.0),
                    ("blade", 0, 0.18, 6.0, 800.0),
                ],
                parts=[
                    _box("foundation_plinth", None, (-30, 30, 0.0, 0.45, -14, 14), CONCRETE, 0.86, 0.04, "FoundationPlinth"),
                    _box("structural_shell", "foundation_plinth", (-26, 26, 0.45, 8.2, -10, 6), (0.72, 0.73, 0.74), 0.62, 0.08, "BuildingEnvelope"),
                    _box("roof_deck", "structural_shell", (-27, 27, 8.2, 8.7, -11, 8), STEEL_DARK, 0.45, 0.35, "RoofDeck"),
                    _wedge("blade_0", "roof_deck", (-22.2, -21.5, 8.7, 16.4, -11, 9, 4.2), YELLOW, 0.32, 0.55, "BladeCanopy"),
                    _wedge("blade_1", "roof_deck", (-12.2, -11.5, 8.7, 16.8, -11, 9, 4.2), YELLOW, 0.32, 0.55, "BladeCanopy"),
                    _wedge("blade_2", "roof_deck", (-1.4, -0.7, 8.7, 17.2, -11, 9, 4.2), YELLOW, 0.32, 0.55, "BladeCanopy"),
                    _wedge("blade_3", "roof_deck", (9.4, 10.1, 8.7, 16.8, -11, 9, 4.2), YELLOW, 0.32, 0.55, "BladeCanopy"),
                    _wedge("blade_4", "roof_deck", (19.2, 19.9, 8.7, 16.2, -11, 9, 4.2), YELLOW, 0.32, 0.55, "BladeCanopy"),
                    _box("foyer_glass", "structural_shell", (-8, 8, 0.45, 6.6, 6, 12.4), GLASS, 0.12, 0.2, "FoyerGlazing"),
                    _box("entry_door_leaf_l", "foyer_glass", (-3.4, -0.18, 0.45, 3.4, 12.05, 12.28), door, 0.4, 0.35, "EntryDoor"),
                    _box("entry_door_leaf_r", "foyer_glass", (0.18, 3.4, 0.45, 3.4, 12.05, 12.28), door, 0.4, 0.35, "EntryDoor"),
                    _box("planter_socket_l", "foundation_plinth", (-12.5, -10.2, 0.45, 1.15, 10.2, 12.2), PLANTER, 0.82, 0.02, "PlanterSocket"),
                    _box("planter_socket_r", "foundation_plinth", (10.2, 12.5, 0.45, 1.15, 10.2, 12.2), PLANTER, 0.82, 0.02, "PlanterSocket"),
                ],
            )
        ),
        _model(
            **_common(
                slug="state-library-victoria",
                title="State Library Victoria",
                blurb="Sandstone Corinthian portico, ceremonial steps, and a tapering octagonal reading-room dome with a lantern.",
                reference="Characteristic massing of the Swanston Street library: columned portico and domed reading room. Not a measured survey.",
                tint=CREAM,
                seed=10702,
                mass=28000.0,
                lat=-37.810,
                lon=144.965,
                elev=32.0,
                storeys=3,
                hz=(196.0, 392.0),
                clips=["EntryDoorsSwing", "LanternGlow", "DuskWindowGlow"],
                morphs=["NightWindowWarmGlow", "DomeLanternGlow"],
                triggers=[
                    "trigger_portal_enter_foyer",
                    "trigger_story_capsule_anchor",
                    "trigger_dusk_architectural_lighting",
                    "trigger_steward_charter_inspect",
                    "trigger_reading_room_lantern",
                ],
                joints=[
                    ("datum", None, 0.04, 2.0, 14000.0),
                    ("door_l", 0, 1.15, 2.2, 80.0),
                    ("door_r", 0, 1.15, 2.2, 80.0),
                    ("lantern", 0, 0.12, 1.4, 40.0),
                ],
                parts=[
                    _box("foundation_plinth", None, (-18, 18, 0.0, 0.6, -14, 16), SANDSTONE, 0.78, 0.04, "FoundationPlinth"),
                    _box("steps_lower", "foundation_plinth", (-14, 14, 0.6, 1.3, 8, 15.2), SANDSTONE, 0.8, 0.03, "CeremonialSteps"),
                    _box("steps_upper", "steps_lower", (-12, 12, 1.3, 2.1, 10, 14.4), CREAM, 0.78, 0.03, "CeremonialSteps"),
                    _box("structural_shell", "foundation_plinth", (-15, 15, 0.6, 8.4, -12, 8), CREAM, 0.7, 0.04, "BuildingEnvelope"),
                    *_columns("portico", "steps_upper", [-9, -4.5, 4.5, 9], 12.2, 2.1, 9.2, 0.62, SANDSTONE, 0.62, 0.05, "PorticoColumn"),
                    _box("entablature", "structural_shell", (-11, 11, 9.2, 10.4, 10.4, 13.6), CREAM, 0.66, 0.05, "Entablature"),
                    _pediment("pediment", "entablature", (-10.2, 10.2, 10.4, 13.6, 10.8, 13.2), CREAM, 0.64, 0.04, "Pediment"),
                    _cyl("dome_drum", "structural_shell", (0.0, -2.0, 8.4, 12.2, 5.4, 5.4), CREAM, 0.58, 0.06, "ReadingRoomDrum"),
                    _cyl("dome_shell", "dome_drum", (0.0, -2.0, 12.2, 17.4, 5.2, 0.7), WHITE, 0.5, 0.05, "ReadingRoomDome"),
                    _cyl("lantern", "dome_shell", (0.0, -2.0, 17.4, 19.2, 0.85, 0.55), GOLD, 0.35, 0.4, "Lantern"),
                    _box("entry_door_leaf_l", "steps_upper", (-1.7, -0.12, 2.1, 5.0, 14.15, 14.38), door, 0.4, 0.32, "EntryDoor"),
                    _box("entry_door_leaf_r", "steps_upper", (0.12, 1.7, 2.1, 5.0, 14.15, 14.38), door, 0.4, 0.32, "EntryDoor"),
                    _box("planter_socket_l", "foundation_plinth", (-16.4, -14.2, 0.6, 1.3, 12.4, 14.6), PLANTER, 0.82, 0.02, "PlanterSocket"),
                    _box("planter_socket_r", "foundation_plinth", (14.2, 16.4, 0.6, 1.3, 12.4, 14.6), PLANTER, 0.82, 0.02, "PlanterSocket"),
                    _box("reading_glass", "structural_shell", (-12, 12, 3.0, 7.8, 7.35, 8.35), (0.12, 0.32, 0.76), 0.12, 0.18, "ReadingGlass"),
                ],
            )
        ),
        _model(
            **_common(
                slug="rmit-swanston-academic-building",
                title="RMIT Swanston Academic Building",
                blurb="Tall academic tower wrapped in stacked polychrome faceted sun-shade fins and a glass walk-in portal.",
                reference="Characteristic massing of the Swanston Street academic building: faceted coloured sun-shades over a glazed base. Not a measured survey.",
                tint=(0.16, 0.48, 0.40),
                seed=10703,
                mass=22000.0,
                coat=0.18,
                lat=-37.808,
                lon=144.963,
                elev=35.0,
                storeys=8,
                hz=(220.0, 660.0),
                clips=["EntryDoorsSwing", "SunshadeTrack", "DuskWindowGlow"],
                morphs=["NightWindowWarmGlow", "SunshadeFacetShift"],
                triggers=[
                    "trigger_portal_enter_foyer",
                    "trigger_story_capsule_anchor",
                    "trigger_dusk_architectural_lighting",
                    "trigger_steward_charter_inspect",
                    "trigger_sunshade_facet",
                ],
                joints=[
                    ("datum", None, 0.04, 3.0, 12000.0),
                    ("door_l", 0, 1.1, 1.8, 70.0),
                    ("door_r", 0, 1.1, 1.8, 70.0),
                    ("shade", 0, 0.35, 2.2, 180.0),
                ],
                parts=[
                    _box("foundation_plinth", None, (-9, 9, 0.0, 0.4, -9, 9), CONCRETE, 0.84, 0.05, "FoundationPlinth"),
                    _box("structural_shell", "foundation_plinth", (-5.2, 5.2, 0.4, 28.0, -5.2, 5.2), (0.22, 0.24, 0.26), 0.4, 0.2, "BuildingEnvelope"),
                    _box("foyer_glass", "structural_shell", (-4.4, 4.4, 0.4, 5.2, 5.2, 8.2), GLASS, 0.1, 0.22, "FoyerGlazing"),
                    _box("shade_green", "structural_shell", (-7.4, 7.4, 6.2, 10.4, -7.4, 7.4), GREEN, 0.45, 0.12, "SunshadeFin"),
                    _box("shade_yellow", "structural_shell", (-7.8, 7.8, 12.0, 16.2, -7.8, 7.8), YELLOW, 0.42, 0.14, "SunshadeFin"),
                    _box("shade_magenta", "structural_shell", (-7.2, 7.2, 17.6, 21.6, -7.2, 7.2), MAGENTA, 0.42, 0.12, "SunshadeFin"),
                    _box("shade_cyan", "structural_shell", (-7.6, 7.6, 23.0, 26.6, -7.6, 7.6), CYAN, 0.4, 0.16, "SunshadeFin"),
                    _box("roof_cap", "structural_shell", (-5.6, 5.6, 28.0, 29.2, -5.6, 5.6), WHITE, 0.5, 0.1, "RoofCanopy"),
                    _box("entry_door_leaf_l", "foyer_glass", (-2.2, -0.12, 0.4, 3.1, 8.0, 8.22), door, 0.4, 0.34, "EntryDoor"),
                    _box("entry_door_leaf_r", "foyer_glass", (0.12, 2.2, 0.4, 3.1, 8.0, 8.22), door, 0.4, 0.34, "EntryDoor"),
                    _box("planter_socket_l", "foundation_plinth", (-8.4, -6.4, 0.4, 1.15, 6.2, 8.2), PLANTER, 0.82, 0.02, "PlanterSocket"),
                    _box("planter_socket_r", "foundation_plinth", (6.4, 8.4, 0.4, 1.15, 6.2, 8.2), PLANTER, 0.82, 0.02, "PlanterSocket"),
                ],
            )
        ),
        _model(
            **_common(
                slug="parliament-house-victoria",
                title="Parliament House Victoria",
                blurb="Spring Street Roman Doric colonnade, broad ceremonial steps, pediment, and a stone chamber behind the portico.",
                reference="Characteristic massing of the Spring Street parliament: Doric colonnade and pediment. Not a measured survey.",
                tint=SANDSTONE,
                seed=10704,
                mass=36000.0,
                lat=-37.811,
                lon=144.974,
                elev=40.0,
                storeys=3,
                hz=(110.0, 330.0),
                clips=["EntryDoorsSwing", "PedimentSettle", "DuskWindowGlow"],
                morphs=["NightWindowWarmGlow", "PedimentSettle"],
                triggers=[
                    "trigger_portal_enter_foyer",
                    "trigger_story_capsule_anchor",
                    "trigger_dusk_architectural_lighting",
                    "trigger_steward_charter_inspect",
                    "trigger_ceremonial_steps",
                ],
                joints=[
                    ("datum", None, 0.04, 2.2, 16000.0),
                    ("door_l", 0, 1.2, 2.4, 110.0),
                    ("door_r", 0, 1.2, 2.4, 110.0),
                    ("lamp", 0, 0.2, 1.5, 30.0),
                ],
                parts=[
                    _box("foundation_plinth", None, (-24, 24, 0.0, 0.5, -16, 18), SANDSTONE, 0.82, 0.03, "FoundationPlinth"),
                    _box("steps_lower", "foundation_plinth", (-18, 18, 0.5, 1.2, 6, 16.5), SANDSTONE, 0.84, 0.03, "CeremonialSteps"),
                    _box("steps_mid", "steps_lower", (-16, 16, 1.2, 1.9, 8, 15.2), CREAM, 0.82, 0.03, "CeremonialSteps"),
                    _box("steps_upper", "steps_mid", (-14, 14, 1.9, 2.6, 10, 14.2), CREAM, 0.8, 0.03, "CeremonialSteps"),
                    _box("structural_shell", "foundation_plinth", (-16, 16, 0.5, 9.0, -14, 8), SANDSTONE, 0.72, 0.04, "BuildingEnvelope"),
                    *_columns("doric", "steps_upper", [-12, -8, -4, 4, 8, 12], 12.4, 2.6, 10.4, 0.55, CREAM, 0.6, 0.04, "DoricColumn"),
                    _box("entablature", "structural_shell", (-14.5, 14.5, 10.4, 11.8, 10.6, 14.2), CREAM, 0.64, 0.05, "Entablature"),
                    _pediment("pediment", "entablature", (-13.5, 13.5, 11.8, 15.6, 11.0, 13.8), CREAM, 0.62, 0.04, "Pediment"),
                    _box("entry_door_leaf_l", "steps_upper", (-1.8, -0.12, 2.6, 5.6, 13.95, 14.18), door, 0.38, 0.3, "EntryDoor"),
                    _box("entry_door_leaf_r", "steps_upper", (0.12, 1.8, 2.6, 5.6, 13.95, 14.18), door, 0.38, 0.3, "EntryDoor"),
                    _box("planter_socket_l", "foundation_plinth", (-21, -18.2, 0.5, 1.2, 12, 14.6), PLANTER, 0.82, 0.02, "PlanterSocket"),
                    _box("planter_socket_r", "foundation_plinth", (18.2, 21, 0.5, 1.2, 12, 14.6), PLANTER, 0.82, 0.02, "PlanterSocket"),
                    _box("copper_roof", "structural_shell", (-16.4, 16.4, 9.0, 10.35, -14.4, 8.4), (0.12, 0.46, 0.26), 0.4, 0.18, "CopperRoof"),
                    _box("portico_glass", "steps_upper", (-11, 11, 3.1, 8.6, 13.5, 14.6), (0.14, 0.32, 0.74), 0.12, 0.16, "PorticoGlass"),
                ],
            )
        ),
        _model(
            **_common(
                slug="melbourne-collins-street-heritage-building",
                title="Collins Street Heritage Chamber",
                blurb="Victorian commercial chamber with a bluestone base, sandstone upper floors, and a projecting cast-iron street verandah.",
                reference="Characteristic Collins Street commercial chamber. A public street type, not a dwelling and not a measured survey.",
                tint=BLUESTONE,
                seed=10705,
                mass=9600.0,
                lat=-37.815,
                lon=144.964,
                elev=20.0,
                storeys=4,
                hz=(180.0, 540.0),
                clips=["EntryDoorsSwing", "VerandahSettle", "DuskWindowGlow"],
                morphs=["NightWindowWarmGlow", "VerandahIronFlex"],
                triggers=[
                    "trigger_portal_enter_foyer",
                    "trigger_story_capsule_anchor",
                    "trigger_dusk_architectural_lighting",
                    "trigger_steward_charter_inspect",
                    "trigger_verandah_gallery",
                ],
                joints=[
                    ("datum", None, 0.04, 1.6, 5000.0),
                    ("door_l", 0, 1.2, 1.6, 60.0),
                    ("door_r", 0, 1.2, 1.6, 60.0),
                    ("verandah", 0, 0.2, 2.4, 220.0),
                ],
                parts=[
                    _box("foundation_plinth", None, (-7, 7, 0.0, 0.35, -6, 8), BLUESTONE, 0.88, 0.04, "FoundationPlinth"),
                    _box("bluestone_base", "foundation_plinth", (-6.2, 6.2, 0.35, 4.4, -5.2, 5.2), BLUESTONE, 0.8, 0.06, "BluestoneBase"),
                    _box("structural_shell", "bluestone_base", (-5.8, 5.8, 4.4, 15.2, -4.8, 4.8), SANDSTONE, 0.7, 0.04, "BuildingEnvelope"),
                    _box("cornice", "structural_shell", (-6.4, 6.4, 15.2, 16.3, -5.4, 5.4), CREAM, 0.62, 0.06, "Cornice"),
                    _box("verandah_lower", "bluestone_base", (-6.4, 6.4, 4.15, 4.45, 5.2, 8.4), IRON, 0.45, 0.4, "CastIronVerandah"),
                    _box("verandah_upper", "structural_shell", (-6.4, 6.4, 8.3, 8.6, 5.2, 8.2), IRON, 0.45, 0.4, "CastIronVerandah"),
                    *_columns("iron_post", "foundation_plinth", [-5.2, -1.8, 1.8, 5.2], 7.6, 0.35, 4.15, 0.12, IRON, 0.4, 0.55, "CastIronPost"),
                    _box("window_band", "structural_shell", (-5.2, 5.2, 10.2, 13.4, 4.55, 4.9), GLASS, 0.12, 0.16, "WindowBand"),
                    _box("entry_door_leaf_l", "bluestone_base", (-1.5, -0.1, 0.35, 3.2, 5.05, 5.28), door, 0.4, 0.32, "EntryDoor"),
                    _box("entry_door_leaf_r", "bluestone_base", (0.1, 1.5, 0.35, 3.2, 5.05, 5.28), door, 0.4, 0.32, "EntryDoor"),
                    _box("planter_socket_l", "foundation_plinth", (-6.6, -5.0, 0.35, 1.05, 6.0, 7.6), PLANTER, 0.82, 0.02, "PlanterSocket"),
                    _box("planter_socket_r", "foundation_plinth", (5.0, 6.6, 0.35, 1.05, 6.0, 7.6), PLANTER, 0.82, 0.02, "PlanterSocket"),
                ],
            )
        ),
        _model(
            **_common(
                slug="unimelb-old-quadrangle",
                title="University of Melbourne Old Quadrangle",
                blurb="Tudor-Gothic sandstone cloister wings, a pointed archway, and a crenellated parapet around an open court.",
                reference="Characteristic Parkville Old Quad cloister. Not a measured survey.",
                tint=(0.72, 0.58, 0.42),
                seed=10706,
                mass=18000.0,
                lat=-37.798,
                lon=144.961,
                elev=45.0,
                storeys=2,
                hz=(150.0, 450.0),
                clips=["EntryDoorsSwing", "CloisterSettle", "DuskWindowGlow"],
                morphs=["NightWindowWarmGlow", "CloisterArchSettle"],
                triggers=[
                    "trigger_portal_enter_foyer",
                    "trigger_story_capsule_anchor",
                    "trigger_dusk_architectural_lighting",
                    "trigger_steward_charter_inspect",
                    "trigger_cloister_archway",
                ],
                joints=[
                    ("datum", None, 0.04, 2.0, 9000.0),
                    ("door_l", 0, 1.05, 1.8, 70.0),
                    ("door_r", 0, 1.05, 1.8, 70.0),
                    ("arch", 0, 0.08, 3.2, 400.0),
                ],
                parts=[
                    _box("foundation_plinth", None, (-18, 18, 0.0, 0.4, -16, 16), SANDSTONE, 0.84, 0.03, "FoundationPlinth"),
                    _box("wing_north", "foundation_plinth", (-16, 16, 0.4, 8.2, 8, 14), SANDSTONE, 0.7, 0.04, "CloisterWing"),
                    _box("wing_west", "foundation_plinth", (-16, -9, 0.4, 7.6, -14, 8), SANDSTONE, 0.72, 0.04, "CloisterWing"),
                    _box("wing_east", "foundation_plinth", (9, 16, 0.4, 7.6, -14, 8), SANDSTONE, 0.72, 0.04, "CloisterWing"),
                    _box("arch_pier_l", "wing_north", (-3.2, -1.4, 0.4, 6.4, 13.6, 15.4), SANDSTONE, 0.68, 0.04, "ArchPier"),
                    _box("arch_pier_r", "wing_north", (1.4, 3.2, 0.4, 6.4, 13.6, 15.4), SANDSTONE, 0.68, 0.04, "ArchPier"),
                    _pediment("arch_point", "wing_north", (-3.4, 3.4, 6.4, 9.4, 13.7, 15.2), SANDSTONE, 0.66, 0.04, "PointedArch"),
                    _box("crenel_l", "wing_north", (-14, -11, 8.2, 9.3, 8.4, 10.2), SANDSTONE, 0.7, 0.04, "Crenellation"),
                    _box("crenel_r", "wing_north", (11, 14, 8.2, 9.3, 8.4, 10.2), SANDSTONE, 0.7, 0.04, "Crenellation"),
                    _box("entry_door_leaf_l", "arch_pier_l", (-1.35, -0.12, 0.4, 3.3, 15.15, 15.38), door, 0.4, 0.3, "EntryDoor"),
                    _box("entry_door_leaf_r", "arch_pier_r", (0.12, 1.35, 0.4, 3.3, 15.15, 15.38), door, 0.4, 0.3, "EntryDoor"),
                    _box("court_socket", "foundation_plinth", (-2.2, 2.2, 0.4, 0.7, -2.2, 2.2), PLANTER, 0.84, 0.02, "PlanterSocket"),
                    _box("planter_socket_l", "foundation_plinth", (-17.2, -15.2, 0.4, 1.1, 12.2, 14.4), PLANTER, 0.84, 0.02, "PlanterSocket"),
                    _box("cloister_glass", "wing_north", (-11, 11, 2.0, 6.4, 13.45, 14.35), (0.12, 0.32, 0.76), 0.12, 0.16, "CloisterGlass"),
                    _box("north_roof", "wing_north", (-16, 16, 8.15, 9.05, 8.1, 14.2), (0.16, 0.46, 0.24), 0.42, 0.1, "CloisterRoof"),
                    _box("west_roof", "wing_west", (-16.3, -8.7, 7.55, 8.4, -14, 8), (0.74, 0.14, 0.14), 0.42, 0.1, "CloisterRoof"),
                ],
            )
        ),
        _model(
            **_common(
                slug="unimelb-melbourne-connect",
                title="Melbourne Connect",
                blurb="Carlton innovation atrium: brick podium, timber diagrid screen, and a circular roof oculus.",
                reference="Characteristic Carlton innovation building with a roof oculus and timber diagrid. Service epoch from 2021. Not a measured survey.",
                tint=BRICK,
                seed=10707,
                mass=16000.0,
                coat=0.12,
                lat=-37.800,
                lon=144.963,
                elev=38.0,
                epoch_from=2021,
                storeys=5,
                hz=(200.0, 600.0),
                clips=["EntryDoorsSwing", "OculusGlow", "DuskWindowGlow"],
                morphs=["NightWindowWarmGlow", "OculusRingPulse"],
                triggers=[
                    "trigger_portal_enter_foyer",
                    "trigger_story_capsule_anchor",
                    "trigger_dusk_architectural_lighting",
                    "trigger_steward_charter_inspect",
                    "trigger_oculus_atrium",
                ],
                joints=[
                    ("datum", None, 0.04, 2.4, 8000.0),
                    ("door_l", 0, 1.1, 1.8, 70.0),
                    ("door_r", 0, 1.1, 1.8, 70.0),
                    ("oculus", 0, 0.1, 3.0, 200.0),
                ],
                parts=[
                    _box("foundation_plinth", None, (-14, 14, 0.0, 0.4, -12, 12), CONCRETE, 0.84, 0.05, "FoundationPlinth"),
                    _box("brick_podium", "foundation_plinth", (-12, 12, 0.4, 6.2, -10, 8), BRICK, 0.78, 0.04, "BrickPodium"),
                    _box("structural_shell", "brick_podium", (-10, 10, 6.2, 16.5, -8, 6), (0.78, 0.74, 0.68), 0.55, 0.08, "BuildingEnvelope"),
                    _box("timber_grid_a", "structural_shell", (-11.2, 11.2, 7.0, 7.45, 6.2, 10.4), TIMBER, 0.62, 0.06, "TimberDiagrid"),
                    _box("timber_grid_b", "structural_shell", (-11.2, 11.2, 10.2, 10.65, 6.2, 10.4), TIMBER, 0.62, 0.06, "TimberDiagrid"),
                    _box("timber_grid_c", "structural_shell", (-11.2, 11.2, 13.4, 13.85, 6.2, 10.4), TIMBER, 0.62, 0.06, "TimberDiagrid"),
                    _box("timber_mullion_l", "structural_shell", (-8.2, -7.7, 6.4, 16.0, 6.3, 10.2), TIMBER, 0.6, 0.05, "TimberDiagrid"),
                    _box("timber_mullion_r", "structural_shell", (7.7, 8.2, 6.4, 16.0, 6.3, 10.2), TIMBER, 0.6, 0.05, "TimberDiagrid"),
                    _box("atrium_glass", "brick_podium", (-6, 6, 0.4, 6.2, 8, 11.2), GLASS, 0.1, 0.2, "FoyerGlazing"),
                    _cyl("oculus_ring", "structural_shell", (0.0, -1.0, 16.5, 17.4, 4.6, 4.6), WHITE, 0.4, 0.15, "OculusRing"),
                    _cyl("oculus_void_cap", "oculus_ring", (0.0, -1.0, 17.15, 17.35, 2.4, 2.4), GLASS, 0.08, 0.25, "OculusGlazing"),
                    _box("entry_door_leaf_l", "atrium_glass", (-2.1, -0.12, 0.4, 3.2, 10.95, 11.16), door, 0.4, 0.32, "EntryDoor"),
                    _box("entry_door_leaf_r", "atrium_glass", (0.12, 2.1, 0.4, 3.2, 10.95, 11.16), door, 0.4, 0.32, "EntryDoor"),
                    _box("planter_socket_l", "foundation_plinth", (-12.6, -10.4, 0.4, 1.15, 8.4, 10.6), PLANTER, 0.82, 0.02, "PlanterSocket"),
                    _box("planter_socket_r", "foundation_plinth", (10.4, 12.6, 0.4, 1.15, 8.4, 10.6), PLANTER, 0.82, 0.02, "PlanterSocket"),
                ],
            )
        ),
        _model(
            **_common(
                slug="melbourne-goods-shed-docklands",
                title="Goods Shed Docklands",
                blurb="Long heritage brick railway vault with repeated bay recesses, a ridge roof, and a glass innovation annex.",
                reference="Characteristic Docklands goods shed: brick vault hall reused as an innovation hall. Not a measured survey.",
                tint=BRICK_DARK,
                seed=10708,
                mass=14000.0,
                lat=-37.814,
                lon=144.950,
                elev=8.0,
                storeys=2,
                hz=(130.0, 390.0),
                clips=["EntryDoorsSwing", "VaultBayGlow", "DuskWindowGlow"],
                morphs=["NightWindowWarmGlow", "VaultBayGlow"],
                triggers=[
                    "trigger_portal_enter_foyer",
                    "trigger_story_capsule_anchor",
                    "trigger_dusk_architectural_lighting",
                    "trigger_steward_charter_inspect",
                    "trigger_innovation_hall",
                ],
                joints=[
                    ("datum", None, 0.04, 2.6, 7000.0),
                    ("door_l", 0, 1.15, 2.2, 90.0),
                    ("door_r", 0, 1.15, 2.2, 90.0),
                    ("ridge", 0, 0.1, 4.0, 300.0),
                ],
                parts=[
                    _box("foundation_plinth", None, (-26, 26, 0.0, 0.4, -10, 10), CONCRETE, 0.86, 0.04, "FoundationPlinth"),
                    _box("structural_shell", "foundation_plinth", (-22, 22, 0.4, 7.2, -7, 6), BRICK, 0.78, 0.04, "BuildingEnvelope"),
                    _box("bay_0", "structural_shell", (-16, -12, 0.8, 4.6, 5.7, 6.15), (0.18, 0.16, 0.16), 0.7, 0.05, "VaultBay"),
                    _box("bay_1", "structural_shell", (-8, -4, 0.8, 4.6, 5.7, 6.15), (0.18, 0.16, 0.16), 0.7, 0.05, "VaultBay"),
                    _box("bay_2", "structural_shell", (4, 8, 0.8, 4.6, 5.7, 6.15), (0.18, 0.16, 0.16), 0.7, 0.05, "VaultBay"),
                    _box("bay_3", "structural_shell", (12, 16, 0.8, 4.6, 5.7, 6.15), (0.18, 0.16, 0.16), 0.7, 0.05, "VaultBay"),
                    _box("roof_eave", "structural_shell", (-23, 23, 7.2, 7.7, -8, 7), BRICK_DARK, 0.7, 0.05, "RoofEave"),
                    _box("roof_ridge", "roof_eave", (-22, 22, 7.7, 9.4, -3, 2), (0.40, 0.22, 0.16), 0.66, 0.05, "RidgeRoof"),
                    _box("innovation_annex", "foundation_plinth", (18, 25, 0.4, 6.4, -6, 6), GLASS, 0.12, 0.18, "InnovationAnnex"),
                    _box("entry_door_leaf_l", "structural_shell", (-1.8, -0.12, 0.4, 3.6, 5.85, 6.1), TIMBER, 0.55, 0.04, "EntryDoor"),
                    _box("entry_door_leaf_r", "structural_shell", (0.12, 1.8, 0.4, 3.6, 5.85, 6.1), TIMBER, 0.55, 0.04, "EntryDoor"),
                    _box("planter_socket_l", "foundation_plinth", (-20, -17.4, 0.4, 1.1, 6.4, 8.4), PLANTER, 0.82, 0.02, "PlanterSocket"),
                    _box("planter_socket_r", "foundation_plinth", (14, 16.6, 0.4, 1.1, 6.4, 8.4), PLANTER, 0.82, 0.02, "PlanterSocket"),
                ],
            )
        ),
        _model(
            **_common(
                slug="melbourne-southbank-pedestrian-bridge",
                title="Southbank Pedestrian Bridge",
                blurb="Yarra crossing as a manufactured steel-arch footbridge: abutments at ground, raised deck, and two tubular arch ribs.",
                reference="Characteristic tubular steel-arch footbridge. Piers sit on y = 0. No water surface is baked into this manufactured model.",
                tint=STEEL,
                seed=10709,
                mass=2400.0,
                coat=0.28,
                lat=-37.821,
                lon=144.963,
                elev=5.0,
                storeys=1,
                hz=(90.0, 280.0),
                clips=["GateLeafSwing", "ArchLampPulse", "DeckSettle"],
                morphs=["NightWindowWarmGlow", "ArchHangerSway"],
                triggers=[
                    "trigger_portal_enter_foyer",
                    "trigger_story_capsule_anchor",
                    "trigger_dusk_architectural_lighting",
                    "trigger_steward_charter_inspect",
                    "trigger_footbridge_crossing",
                ],
                joints=[
                    ("datum", None, 0.05, 3.0, 1200.0),
                    ("gate", 0, 1.2, 1.4, 40.0),
                    ("lamp", 0, 0.25, 2.0, 20.0),
                    ("arch", 0, 0.12, 8.0, 600.0),
                ],
                parts=[
                    _box("abutment_l", None, (-3.2, 3.2, 0.0, 3.4, -16, -12), CONCRETE, 0.84, 0.05, "FoundationPlinth"),
                    _box("abutment_r", "abutment_l", (-3.2, 3.2, 0.0, 3.4, 12, 16), CONCRETE, 0.84, 0.05, "FoundationPlinth"),
                    _box("deck", "abutment_l", (-2.2, 2.2, 3.15, 3.55, -14, 14), STEEL_DARK, 0.4, 0.35, "BridgeDeck"),
                    _box("rail_l", "deck", (-2.15, -1.9, 3.55, 4.55, -13.5, 13.5), STEEL, 0.35, 0.45, "Handrail"),
                    _box("rail_r", "deck", (1.9, 2.15, 3.55, 4.55, -13.5, 13.5), STEEL, 0.35, 0.45, "Handrail"),
                    _arch("arch_rib_l", "deck", (-13.5, 13.5, 4.3, 6.4, 0.38, -1.35), STEEL, 0.28, 0.62, "TubularArch"),
                    _arch("arch_rib_r", "deck", (-13.5, 13.5, 4.3, 6.4, 0.38, 1.35), STEEL, 0.28, 0.62, "TubularArch"),
                    _box("hanger_a", "deck", (-0.12, 0.12, 3.55, 8.6, -6.2, -5.85), STEEL, 0.3, 0.5, "Hanger"),
                    _box("hanger_b", "deck", (-0.12, 0.12, 3.55, 10.2, -0.18, 0.18), STEEL, 0.3, 0.5, "Hanger"),
                    _box("hanger_c", "deck", (-0.12, 0.12, 3.55, 8.6, 5.85, 6.2), STEEL, 0.3, 0.5, "Hanger"),
                    _cyl("lamp_mast", "abutment_r", (2.4, 13.2, 3.4, 7.2, 0.12, 0.12), STEEL, 0.3, 0.5, "LampMast"),
                    _box("entry_door_leaf_l", "abutment_l", (-1.3, -0.08, 0.0, 2.4, -12.15, -11.92), STEEL_DARK, 0.4, 0.4, "EntryDoor"),
                    _box("entry_door_leaf_r", "abutment_l", (0.08, 1.3, 0.0, 2.4, -12.15, -11.92), STEEL_DARK, 0.4, 0.4, "EntryDoor"),
                    _box("planter_socket", "abutment_l", (1.8, 3.0, 3.4, 4.05, -14.6, -13.2), PLANTER, 0.82, 0.02, "PlanterSocket"),
                    _box("portal_blue", "abutment_r", (-2.7, 2.7, 0.35, 3.15, 15.55, 16.2), (0.12, 0.32, 0.76), 0.16, 0.14, "PortalScreen"),
                    _box("portal_red", "abutment_l", (-2.7, 2.7, 0.35, 3.15, -16.2, -15.55), (0.76, 0.12, 0.14), 0.16, 0.12, "PortalScreen"),
                ],
            )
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
    if kind == "box" or kind == "pediment":
        x0, x1, y0, y1, z0, z1 = geom
        return (x0, x1, y0, y1, z0, z1)
    if kind == "wedge":
        x0, x1, y0, y1, z0, z1, shift = geom
        xs = (x0, x1, x0 + shift, x1 + shift)
        return (min(xs), max(xs), y0, y1, z0, z1)
    if kind == "cyl":
        cx, cz, y0, y1, r0, r1 = geom
        radius = max(r0, r1)
        return (cx - radius, cx + radius, y0, y1, cz - radius, cz + radius)
    if kind == "arch":
        z0, z1, y_base, rise, tube_r, xc = geom
        return (xc - tube_r, xc + tube_r, y_base - tube_r, y_base + rise + tube_r, z0, z1)
    raise ValueError(f"unknown part kind {kind}")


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
    hx = max(abs(x1 - x0) * 0.5 * scale, 1e-4)
    hz = max(abs(z1 - z0) * 0.5 * scale, 1e-4)
    return cx - hx, cx + hx, cz - hz, cz + hz


def sections_for(part) -> list:
    kind = part[2]
    geom = part[3]
    if kind == "box" or kind == "wedge" or kind == "pediment":
        if kind == "wedge":
            x0, x1, y0, y1, z0, z1, shift = geom
        else:
            x0, x1, y0, y1, z0, z1 = geom
            shift = 0.0
        span = min(abs(x1 - x0), abs(z1 - z0))
        height = abs(y1 - y0)
        collar = kind == "box" and span < 1.8 and height > max(0.35, span * 1.4)
        scales = (1.18, 1.0, 1.0, 1.18) if collar else (1.0, 1.0, 1.0, 1.0)
        exponent = 2.4 if span < 0.7 else 3.6
        rings = []
        for i, scale in enumerate(scales):
            t = i / 3.0
            y = y0 + (y1 - y0) * t
            taper = 1.0
            if kind == "pediment":
                taper = max(0.08, 1.0 - 0.86 * t)
            sx0, sx1, sz0, sz1 = _scaled_xz(x0, x1, z0, z1, scale * taper)
            dx = shift * t
            rings.append(_super_rect(sx0 + dx, sx1 + dx, y, sz0, sz1, 16, exponent))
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
    if kind == "arch":
        z0, z1, y_base, rise, tube_r, xc = geom
        rings = []
        count = 16
        for i in range(6):
            t = i / 5.0
            z = z0 + (z1 - z0) * t
            y_mid = y_base + rise * (1.0 - (2.0 * t - 1.0) ** 2)
            collar = 1.16 if i in (0, 5) else 1.0
            ring = []
            for k in range(count):
                angle = 2.0 * math.pi * k / count
                ring.append(
                    [
                        xc + tube_r * collar * math.cos(angle),
                        y_mid + tube_r * collar * math.sin(angle),
                        z,
                    ]
                )
            rings.append(ring)
        return rings
    raise ValueError(f"unknown part kind {kind}")


SOCKET_M = 0.030
INSIDE_M = 0.008
ORB_R = 0.0035


def _flatten(rings):
    return [(p[0], p[1], p[2]) for ring in rings for p in ring]


def _aabb(pts):
    xs = [p[0] for p in pts]
    ys = [p[1] for p in pts]
    zs = [p[2] for p in pts]
    return (min(xs), max(xs), min(ys), max(ys), min(zs), max(zs))


def _aabb_gap(a, b):
    dx = max(0.0, a[0] - b[1], b[0] - a[1])
    dy = max(0.0, a[2] - b[3], b[2] - a[3])
    dz = max(0.0, a[4] - b[5], b[4] - a[5])
    return math.sqrt(dx * dx + dy * dy + dz * dz)


def _push_interval(c0, c1, p0, p1):
    overlap = min(c1, p1) - max(c0, p0)
    if overlap >= SOCKET_M:
        return c0, c1
    deficit = SOCKET_M - overlap
    if (c0 + c1) * 0.5 >= (p0 + p1) * 0.5:
        return c0 - deficit, c1
    return c0, c1 + deficit


def _centerline(part, count=21):
    kind, geom = part[2], part[3]
    if kind in ("box", "pediment", "wedge"):
        x0, x1, y0, y1, z0, z1 = geom[:6]
        return [((x0 + x1) * 0.5, (y0 + y1) * 0.5, (z0 + z1) * 0.5)]
    if kind == "cyl":
        cx, cz, y0, y1, _r0, _r1 = geom
        return [(cx, y0 + (y1 - y0) * t, cz) for t in (0.2, 0.5, 0.8)]
    if kind == "beam":
        x0, y0, z0, x1, y1, z1, _hu, _hs = geom
        return [
            (x0 + (x1 - x0) * t, y0 + (y1 - y0) * t, z0 + (z1 - z0) * t)
            for t in (i / (count - 1) for i in range(count))
        ]
    if kind == "arch":
        z0, z1, y_base, rise, _tube_r, xc = geom
        pts = []
        for i in range(count):
            t = i / (count - 1)
            y = y_base + rise * (1.0 - (2.0 * t - 1.0) ** 2)
            pts.append((xc, y, z0 + (z1 - z0) * t))
        return pts
    if kind == "wheel":
        cx, cz, radius, _half_w = geom
        return [(cx, radius, cz)]
    return []


def _inside(part, pt, margin=INSIDE_M):
    kind, geom = part[2], part[3]
    x, y, z = pt
    if kind in ("box", "pediment", "wedge"):
        x0, x1, y0, y1, z0, z1 = geom[:6]
        return x0 + margin < x < x1 - margin and y0 + margin < y < y1 - margin and z0 + margin < z < z1 - margin
    if kind == "cyl":
        cx, cz, y0, y1, r0, r1 = geom
        reach = max(min(r0, r1) * 0.90, 0.012)
        return y0 + margin < y < y1 - margin and (x - cx) ** 2 + (z - cz) ** 2 <= reach * reach
    if kind == "beam":
        x0, y0, z0, x1, y1, z1, hu, hs = geom
        vx, vy, vz = x1 - x0, y1 - y0, z1 - z0
        length2 = vx * vx + vy * vy + vz * vz
        if length2 < 1e-8:
            return False
        t = ((x - x0) * vx + (y - y0) * vy + (z - z0) * vz) / length2
        if t <= 0.03 or t >= 0.97:
            return False
        qx, qy, qz = x0 + t * vx, y0 + t * vy, z0 + t * vz
        dist = math.sqrt((x - qx) ** 2 + (y - qy) ** 2 + (z - qz) ** 2)
        return dist <= max(0.012, 0.45 * min(abs(hu), abs(hs)))
    if kind == "arch":
        best = min(
            (pt[0] - sx) ** 2 + (pt[1] - sy) ** 2 + (pt[2] - sz) ** 2 for sx, sy, sz in _centerline(part)
        )
        tube_r = geom[4]
        return best <= (max(0.012, 0.45 * tube_r)) ** 2
    return False


def _vertex_distance(a_rings, b_rings):
    a_pts = _flatten(a_rings)
    b_pts = _flatten(b_rings)
    best = float("inf")
    step_a = max(1, len(a_pts) // 48)
    step_b = max(1, len(b_pts) // 48)
    for i in range(0, len(a_pts), step_a):
        ax, ay, az = a_pts[i]
        for j in range(0, len(b_pts), step_b):
            bx, by, bz = b_pts[j]
            d = (ax - bx) ** 2 + (ay - by) ** 2 + (az - bz) ** 2
            if d < best:
                best = d
                if best <= 0.008 ** 2:
                    return math.sqrt(best)
    return math.sqrt(best) if best < float("inf") else 999.0


def _boxish_bounds(part):
    kind, geom = part[2], part[3]
    if kind in ("box", "pediment", "wedge"):
        return geom[:6]
    if kind == "cyl":
        cx, cz, y0, y1, r0, r1 = geom
        reach = max(min(r0, r1) * 0.90, 0.012)
        return (cx - reach, cx + reach, y0, y1, cz - reach, cz + reach)
    return None


def _overlap_point(child, parent):
    a = _boxish_bounds(child)
    b = _boxish_bounds(parent)
    if a is None or b is None:
        return None
    x0 = max(a[0], b[0]) + INSIDE_M
    x1 = min(a[1], b[1]) - INSIDE_M
    y0 = max(a[2], b[2]) + INSIDE_M
    y1 = min(a[3], b[3]) - INSIDE_M
    z0 = max(a[4], b[4]) + INSIDE_M
    z1 = min(a[5], b[5]) - INSIDE_M
    if x0 < x1 and y0 < y1 and z0 < z1:
        return ((x0 + x1) * 0.5, (y0 + y1) * 0.5, (z0 + z1) * 0.5)
    return None


def _socket_point(child, parent):
    overlap = _overlap_point(child, parent)
    if overlap is not None and _inside(child, overlap) and _inside(parent, overlap):
        return overlap
    cands = []
    cands.extend(_centerline(child))
    cands.extend(_centerline(parent))
    for pt in cands:
        if _inside(child, pt) and _inside(parent, pt):
            return pt
    return None


def _replace_geom(part, geom):
    return (part[0], part[1], part[2], tuple(geom), part[4], part[5], part[6], part[7])


def _extend_part(part, parent_part, parent_box):
    kind, geom = part[2], part[3]
    if kind in ("box", "pediment", "wedge"):
        vals = list(geom)
        vals[0], vals[1] = _push_interval(vals[0], vals[1], parent_box[0], parent_box[1])
        vals[2], vals[3] = _push_interval(vals[2], vals[3], parent_box[2], parent_box[3])
        vals[4], vals[5] = _push_interval(vals[4], vals[5], parent_box[4], parent_box[5])
        if vals[2] < -0.004:
            vals[2] = -0.004
        return _replace_geom(part, vals)
    if kind == "cyl":
        cx, cz, y0, y1, r0, r1 = geom
        y0, y1 = _push_interval(y0, y1, parent_box[2], parent_box[3])
        if y0 < -0.004:
            y0 = -0.004
        reach = max(r0, r1, 0.02)
        x0, x1 = _push_interval(cx - reach, cx + reach, parent_box[0], parent_box[1])
        z0, z1 = _push_interval(cz - reach, cz + reach, parent_box[4], parent_box[5])
        cx = (x0 + x1) * 0.5
        cz = (z0 + z1) * 0.5
        r_need = max((x1 - x0) * 0.5, (z1 - z0) * 0.5, reach)
        scale = r_need / reach
        return _replace_geom(part, (cx, cz, y0, y1, r0 * scale, r1 * scale))
    if kind == "beam":
        x0, y0, z0, x1, y1, z1, hu, hs = geom
        pc = (
            (parent_box[0] + parent_box[1]) * 0.5,
            (parent_box[2] + parent_box[3]) * 0.5,
            (parent_box[4] + parent_box[5]) * 0.5,
        )
        d0 = (x0 - pc[0]) ** 2 + (y0 - pc[1]) ** 2 + (z0 - pc[2]) ** 2
        d1 = (x1 - pc[0]) ** 2 + (y1 - pc[1]) ** 2 + (z1 - pc[2]) ** 2
        samples = _centerline(parent_part) or [pc]
        # Pull the nearer end onto the parent so the far end keeps its span.
        if d0 <= d1:
            far = (x0, y0, z0)
            near = (x1, y1, z1)
        else:
            far = (x1, y1, z1)
            near = (x0, y0, z0)
        target = min(samples, key=lambda s: (s[0] - far[0]) ** 2 + (s[1] - far[1]) ** 2 + (s[2] - far[2]) ** 2)
        vx, vy, vz = target[0] - near[0], target[1] - near[1], target[2] - near[2]
        length = math.sqrt(vx * vx + vy * vy + vz * vz) or 1.0
        snapped = (
            target[0] + vx / length * SOCKET_M,
            target[1] + vy / length * SOCKET_M,
            target[2] + vz / length * SOCKET_M,
        )
        if d0 <= d1:
            geom = (snapped[0], snapped[1], snapped[2], x1, y1, z1, hu, hs)
        else:
            geom = (x0, y0, z0, snapped[0], snapped[1], snapped[2], hu, hs)
        return _replace_geom(part, geom)
    if kind == "arch":
        z0, z1, y_base, rise, tube_r, xc = geom
        _z0, _z1 = _push_interval(z0, z1, parent_box[4], parent_box[5])
        y_lo = y_base - tube_r
        y_hi = y_base + rise + tube_r
        ny_lo, ny_hi = _push_interval(y_lo, y_hi, parent_box[2], parent_box[3])
        y_base += ny_lo - y_lo
        if ny_hi - ny_lo > (y_hi - y_lo) + 1e-6 and ny_hi > y_hi:
            rise += ny_hi - y_hi
        x_lo, x_hi = _push_interval(xc - tube_r, xc + tube_r, parent_box[0], parent_box[1])
        xc = (x_lo + x_hi) * 0.5
        moved = _replace_geom(part, (_z0, _z1, y_base, rise, tube_r, xc))
        if not any(_inside(parent_part, sample) for sample in _centerline(moved)):
            y_base = min(y_base, parent_box[3] - INSIDE_M)
            moved = _replace_geom(part, (_z0, _z1, y_base, rise, tube_r, xc))
        return moved
    if kind == "wheel":
        cx, cz, radius, half_w = geom
        x0, x1 = _push_interval(cx - half_w, cx + half_w, parent_box[0], parent_box[1])
        z0, z1 = _push_interval(cz - radius, cz + radius, parent_box[4], parent_box[5])
        return _replace_geom(part, ((x0 + x1) * 0.5, (z0 + z1) * 0.5, radius, half_w))
    return part


def _ancestors(key, parent_of):
    seen = set()
    node = parent_of.get(key)
    while node and node not in seen:
        seen.add(node)
        node = parent_of.get(node)
    return seen


def _dedupe(points):
    kept = []
    for pt in points:
        if all((pt[0] - q[0]) ** 2 + (pt[1] - q[1]) ** 2 + (pt[2] - q[2]) ** 2 > 1e-8 for q in kept):
            kept.append(pt)
    return kept


def plan_contacts(parts, sections_fn):
    """Reparent, embed, and mark interior contact orbs so every child meets its parent."""
    parts = [tuple(part) for part in parts]
    notes = []
    for _iteration in range(8):
        changed = False
        parent_of = {part[0]: part[1] for part in parts}
        boxes = {}
        rings = {}
        for part in parts:
            rings[part[0]] = sections_fn(part)
            boxes[part[0]] = _aabb(_flatten(rings[part[0]]))
        for index, part in enumerate(list(parts)):
            key, parent = part[0], part[1]
            if not parent or parent not in boxes:
                continue
            dist = _vertex_distance(rings[key], rings[parent])
            if dist <= 0.008:
                continue
            banned = _ancestors(key, parent_of)
            banned.add(key)
            best = parent
            best_gap = _aabb_gap(boxes[key], boxes[parent])
            for other, obox in boxes.items():
                if other in banned or other == parent:
                    continue
                if key in _ancestors(other, parent_of):
                    continue
                gap = _aabb_gap(boxes[key], obox)
                # Only steal a parent when the declared host is far and another member already touches.
                if gap < 0.05 and gap + 0.50 < best_gap:
                    best = other
                    best_gap = gap
            if best != parent:
                part = (key, best) + part[2:]
                parts[index] = part
                parent_of[key] = best
                parent = best
                notes.append(f"reparent {key} -> {best}")
                changed = True
                rings[key] = sections_fn(part)
                boxes[key] = _aabb(_flatten(rings[key]))
            host = next(item for item in parts if item[0] == parent)
            if _socket_point(part, host) is None or _vertex_distance(rings[key], rings[parent]) > 0.008:
                # Embed only while no shared interior point exists. Vertex gaps are closed by orbs.
                if _socket_point(part, host) is None:
                    extended = _extend_part(part, host, boxes[parent])
                    if extended[3] != part[3]:
                        part = extended
                        parts[index] = part
                        rings[key] = sections_fn(part)
                        boxes[key] = _aabb(_flatten(rings[key]))
                        notes.append(f"embed {key} into {parent}")
                        changed = True
        if not changed:
            break
    sockets = {}
    by_key = {part[0]: part for part in parts}
    rings = {part[0]: sections_fn(part) for part in parts}
    for part in parts:
        key, parent = part[0], part[1]
        if not parent or parent not in by_key:
            continue
        dist = _vertex_distance(rings[key], rings[parent])
        if dist <= 0.008:
            continue
        pt = _socket_point(part, by_key[parent])
        if pt is None:
            notes.append(f"unseated {key} -> {parent} vertex {dist:.3f} m")
            continue
        sockets.setdefault(key, []).append(pt)
        sockets.setdefault(parent, []).append(pt)
        notes.append(f"orb {key} -> {parent} was {dist:.3f} m")
    sockets = {key: _dedupe(points) for key, points in sockets.items()}
    return parts, sockets, notes


def _orb_loft(name, pt):
    x, y, z = pt
    rings = []
    for yoff in (-0.0012, 0.0012):
        ring = []
        for k in range(8):
            ang = 2.0 * math.pi * k / 8.0
            ring.append((x + ORB_R * math.cos(ang), y + yoff, z + ORB_R * math.sin(ang)))
        rings.append(ring)
    body = "[" + ",".join("[" + ",".join(vibe_vec(p) for p in ring) + "]" for ring in rings) + "]"
    return (
        f'let {name} = capability.invoke("hypermedia.manifold.loft", '
        f'{{sections:{body},interpolation:"linear",samples:1,caps:true}});'
    )


def inject_contact_sockets(text, sockets):
    """Union identical interior orbs into both members of each open joint."""
    if not sockets:
        return text
    for key in sockets:
        old = f'let m_{key} = capability.invoke("hypermedia.manifold.loft"'
        new = f'let m_{key}__body = capability.invoke("hypermedia.manifold.loft"'
        if old not in text:
            raise RuntimeError(f"contact orb missing loft for {key}")
        text = text.replace(old, new, 1)
    prelude = []
    for key, points in sockets.items():
        acc = f"m_{key}__body"
        for index, pt in enumerate(points):
            orb = f"m_{key}__orb{index}"
            prelude.append(_orb_loft(orb, pt))
            nxt = f"m_{key}" if index == len(points) - 1 else f"m_{key}__u{index}"
            prelude.append(
                f'let {nxt} = capability.invoke("hypermedia.manifold.boolean_3d", '
                f'{{a:{acc},b:{orb},op:"union",attribute_policy:"discard"}});'
            )
            acc = nxt
    marker = 'let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile"'
    if marker not in text:
        raise RuntimeError("contact orb missing assembly")
    return text.replace(marker, "\n".join(prelude) + "\n" + marker, 1)


def emit_vibe(model: dict) -> str:
    slug = model["slug"]
    saved_parts = model["parts"]
    planned, sockets, notes = plan_contacts(saved_parts, sections_for)
    if notes:
        print(f"contacts {slug}: {len(notes)}", flush=True)
        for line in notes[:24]:
            print(f"  {line}", flush=True)
        extra = len(notes) - 24
        if extra > 0:
            print(f"  ... {extra} more", flush=True)
    model["parts"] = planned
    entity = f"https://qualia.poiesis.org/entities/{slug}"
    aabb_min, aabb_max = model_aabb(model)
    length = max(0.5, aabb_max[2] - aabb_min[2])
    width = max(0.5, aabb_max[0] - aabb_min[0])
    height = max(0.5, aabb_max[1] - aabb_min[1])
    lines = [
        f"// {model['title']}",
        "// TW-07 made-world artefact. DOM-AX-1: poiesis:hasPlantingSocket and poiesis:hasStockingSocket only.",
        "// No baked organism mesh and no natural terrain. Basal contact y=0.0 m. +Y up, +Z forward.",
        'requires [capability("capability.invoke")];',
        "",
        'let dom_ax_1 = "poiesis:hasPlantingSocket poiesis:hasStockingSocket";',
        "",
    ]
    if model["portals"]:
        area = max(40.0, width * length)
        lines.append(
            'let portals = capability.invoke("qualia.openworld.compose_enterable_interior_exterior_portals", {'
            f"footprint_area_m2:{n(area)},storeys:{int(model['storeys'])},window_wall_ratio:0.36"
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
        'let base_skin = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        f'    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(max(1.2, height * 0.35))}, actor_group_iri: "{entity}#{model["joints"][0][0]}", context_iri: "{entity}"',
        "});",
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
        'let impo_bake = capability.invoke("hypermedia.manifold.bake_raytraced_emf_impostor_10d", {',
        "    source_10d: pbr_base, impostor_grid: 4, impostor_view_resolution: 16, aa_samples: 1",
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
    text = "\n".join(lines) + "\n"
    model["parts"] = saved_parts
    return inject_contact_sockets(text, sockets)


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
        f"    poiesis:hasSocket <{entity}#{name}> ;"
        for name in ("socket_entry_threshold", "socket_story_plaque", "socket_planting_aref")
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
    poiesis:groundContact "plinth_or_deck_y_0" ;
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
    plenum = scaffold.render_plenum_manifest(
        slug, "made_world", "prop_structure", model["title"], mass_kg=model["mass"], joint_count=len(model["joints"])
    )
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
    run_dir = RUNS / f"tw07-{slug}-{stamp}"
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
        timeout=480,
    )
    install_export(model, export_dir, hmc)
    compile_q42(model, run_dir)
    preview_model(model, run_dir)
    print(f"installed {root}")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Generate TW-07 Melbourne landmark repositories")
    parser.add_argument("--only", default="", help="Comma-separated slugs")
    parser.add_argument("--sources-only", action="store_true")
    args = parser.parse_args(argv)
    if not args.sources_only and not SYNTH.is_file():
        print(f"missing {SYNTH}")
        return 1
    selected = {item.strip() for item in args.only.split(",") if item.strip()}
    models = [model for model in melbourne_models() if not selected or model["slug"] in selected]
    if len(models) != (len(selected) or 9):
        print("unknown slug in --only")
        return 1
    keys = [model["slug"] for model in models]
    if len(keys) != len(set(keys)):
        print("duplicate slug")
        return 1
    failures = []
    for model in models:
        print(f"== {model['slug']} parts={len(model['parts'])}", flush=True)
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
