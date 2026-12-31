#!/usr/bin/env python3
"""TW-14: thirteen standalone southern showground and campground precincts.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

One public showground or campground per directory. Pavilion, grandstand, and
civics-pad geometry stay external AREF / IOVR / INST leaves. This generator
builds only the town entry arch, show-ring fence, hinged gate, and socket
plinths. Writes the slugs owned by TW-14. Produce staging stays create-only
under C:\\github\\synth\\target-prod\\runs. Does not commit.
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
PACKET = "TW-14"

GRAVEL = (0.64, 0.60, 0.52)
ARENA = (0.76, 0.68, 0.46)
CONCRETE = (0.62, 0.61, 0.58)
TIMBER = (0.52, 0.34, 0.16)
TIMBER_DARK = (0.36, 0.22, 0.12)
WHITE = (0.92, 0.91, 0.86)
CREAM = (0.90, 0.84, 0.70)
BRICK = (0.62, 0.28, 0.18)
RUST = (0.55, 0.28, 0.14)
IRON = (0.45, 0.48, 0.50)
STONE = (0.55, 0.54, 0.50)
GRANITE = (0.48, 0.50, 0.52)
LIMESTONE = (0.84, 0.80, 0.70)
GOLD = (0.78, 0.62, 0.22)
GREEN = (0.22, 0.48, 0.28)
NAVY = (0.12, 0.22, 0.40)
BLUE = (0.25, 0.42, 0.58)
PLANTER = (0.40, 0.32, 0.22)
LAMP = (0.95, 0.82, 0.35)
PLAQUE = (0.22, 0.20, 0.18)


def _box(key, parent, geom, rgb, rough, metal, semantic):
    return (key, parent, "box", geom, rgb, rough, metal, semantic)


def _cyl(key, parent, geom, rgb, rough, metal, semantic):
    return (key, parent, "cyl", geom, rgb, rough, metal, semantic)


def _wedge(key, parent, geom, rgb, rough, metal, semantic):
    return (key, parent, "wedge", geom, rgb, rough, metal, semantic)


def _pediment(key, parent, geom, rgb, rough, metal, semantic):
    return (key, parent, "pediment", geom, rgb, rough, metal, semantic)


def _model(**kwargs):
    return kwargs


def _site(**extra):
    base = {
        "portals": True,
        "storeys": 1,
        "coat": 0.08,
        "epoch_from": 2013,
        "epoch_to": 2026,
        "triggers": [
            "trigger_showground_gate_check_in",
            "trigger_camp_bay_power_water_hookup",
            "trigger_buddy_offleash_oval_play",
            "trigger_story_capsule_anchor",
        ],
        "morphs": ["NightGateLampGlow", "GateLeafFlex"],
        "clips": ["ShowGateSwingOpenClose", "FlagMastBreezeSway", "CampHookupPedestalPulse"],
        "joints": [
            ("datum", None, 0.04, 2.2, 4000.0),
            ("gate_l", 0, 1.25, 1.6, 40.0),
            ("gate_r", 0, 1.25, 1.6, 40.0),
            ("signboard", 0, 0.08, 0.6, 25.0),
            ("mast", 0, 0.18, 5.0, 80.0),
        ],
        "camp_count": 2,
        "grandstand_len": 8.0,
        "pier_t": 0.55,
        "frontage": 12.0,
        "park_ratio": 0.34,
        "aref_leaves": [
            "showground-heritage-grandstand",
            "showground-poultry-craft-pavilion",
            "community-powered-site-bay",
            "community-ablution-block",
            "community-civic-hall",
        ],
    }
    base.update(extra)
    base["aref_grandstand"] = base["aref_leaves"][0]
    base["aref_pavilion"] = base["aref_leaves"][1]
    return base


def _add_arch(parts, site, hd):
    kind = site["arch_kind"]
    span = float(site["arch_w"])
    height = float(site["arch_h"])
    pier = float(site["pier_t"])
    z0 = hd + 1.55
    z1 = z0 + 0.9
    half = span * 0.5
    pier_rgb = site["pier_rgb"]
    lintel_rgb = site["lintel_rgb"]
    parent = "foundation_plinth"
    if kind == "columns":
        xs = (-half, -half + pier * 1.3, half - pier * 1.3, half)
        for index, x in enumerate(xs):
            parts.append(
                _cyl(
                    f"arch_column_{index}",
                    parent,
                    (x, (z0 + z1) * 0.5, 0.18, height, pier * 0.42, pier * 0.38),
                    pier_rgb,
                    0.48,
                    0.04,
                    "EntryArch",
                )
            )
        parts.append(
            _box(
                "arch_lintel",
                "arch_column_0",
                (-half - pier, half + pier, height, height + 0.42, z0, z1),
                lintel_rgb,
                0.4,
                0.08,
                "EntryArch",
            )
        )
        lintel_key = "arch_lintel"
    elif kind == "pediment":
        parts.append(_box("arch_pier_l", parent, (-half - pier, -half, 0.18, height, z0, z1), pier_rgb, 0.55, 0.02, "EntryArch"))
        parts.append(_box("arch_pier_r", parent, (half, half + pier, 0.18, height, z0, z1), pier_rgb, 0.55, 0.02, "EntryArch"))
        parts.append(
            _pediment(
                "arch_pediment",
                "arch_pier_l",
                (-half - pier, half + pier, height, height + 1.35, z0 - 0.05, z1 + 0.05),
                lintel_rgb,
                0.5,
                0.03,
                "EntryArch",
            )
        )
        lintel_key = "arch_pediment"
    elif kind == "wedge":
        parts.append(_box("arch_pier_l", parent, (-half - pier, -half, 0.18, height * 0.72, z0, z1), pier_rgb, 0.62, 0.05, "EntryArch"))
        parts.append(_box("arch_pier_r", parent, (half, half + pier, 0.18, height * 0.72, z0, z1), pier_rgb, 0.62, 0.05, "EntryArch"))
        parts.append(
            _wedge(
                "arch_roof",
                "arch_pier_l",
                (-half - pier - 0.3, half + pier + 0.3, height * 0.72, height + 0.35, z0 - 0.35, z1 + 0.45, site.get("roof_shift", 0.8)),
                lintel_rgb,
                0.58,
                0.22,
                "EntryArch",
            )
        )
        lintel_key = "arch_roof"
    else:
        parts.append(_box("arch_pier_l", parent, (-half - pier, -half, 0.18, height, z0, z1), pier_rgb, 0.5, 0.06, "EntryArch"))
        parts.append(_box("arch_pier_r", parent, (half, half + pier, 0.18, height, z0, z1), pier_rgb, 0.5, 0.06, "EntryArch"))
        parts.append(
            _box(
                "arch_lintel",
                "arch_pier_l",
                (-half - pier, half + pier, height, height + 0.48, z0 - 0.06, z1 + 0.06),
                lintel_rgb,
                0.42,
                0.1,
                "EntryArch",
            )
        )
        lintel_key = "arch_lintel"
    band_y0 = height * (0.62 if kind == "wedge" else 0.78)
    parts.append(
        _box(
            "town_sign_band",
            lintel_key,
            (-half + 0.15, half - 0.15, band_y0, band_y0 + 0.55, z1 - 0.02, z1 + 0.1),
            site["sign_rgb"],
            0.35,
            0.12,
            "SignBoard",
        )
    )
    parts.append(
        _box(
            "town_sign_stripe",
            "town_sign_band",
            (-half + 0.15, half - 0.15, band_y0 + 0.55, band_y0 + 0.72, z1 - 0.02, z1 + 0.12),
            site["stripe_rgb"],
            0.32,
            0.16,
            "SignBoard",
        )
    )
    parts.append(_box("entry_gate_leaf_l", "arch_pier_l" if kind != "columns" else "arch_column_0", (-1.55, -0.06, 0.2, 1.28, hd + 0.85, hd + 0.98), site["gate_rgb"], 0.45, 0.2, "EntryGate"))
    parts.append(_box("entry_gate_leaf_r", "arch_pier_r" if kind != "columns" else "arch_column_3", (0.06, 1.55, 0.2, 1.28, hd + 0.85, hd + 0.98), site["gate_rgb"], 0.45, 0.2, "EntryGate"))
    parts.append(_box("gate_lamp_l", lintel_key, (-half - 0.05, -half + 0.28, height + 0.15, height + 0.42, z0 + 0.2, z0 + 0.48), LAMP, 0.25, 0.4, "GateLamp"))
    parts.append(_box("gate_lamp_r", lintel_key, (half - 0.28, half + 0.05, height + 0.15, height + 0.42, z0 + 0.2, z0 + 0.48), LAMP, 0.25, 0.4, "GateLamp"))
    return z0


def _add_fence(parts, hw, hd, fence_rgb):
    posts = []
    for x in (-hw, -hw * 0.48, hw * 0.48, hw):
        posts.append((x, hd))
    for x in (-hw, 0.0, hw):
        posts.append((x, -hd))
    for z in (-hd * 0.5, hd * 0.5):
        posts.append((-hw, z))
        posts.append((hw, z))
    for index, (x, z) in enumerate(posts):
        parts.append(_cyl(f"fence_post_{index}", "foundation_plinth", (x, z, 0.18, 1.42, 0.09, 0.08), fence_rgb, 0.55, 0.12, "ShowRingFence"))
    rail_h = ((0.62, 0.74), (1.08, 1.2))
    spans = [
        ("rail_back", (-hw, hw, -hd - 0.08, -hd + 0.08)),
        ("rail_side_l", (-hw - 0.08, -hw + 0.08, -hd, hd)),
        ("rail_side_r", (hw - 0.08, hw + 0.08, -hd, hd)),
        ("rail_front_l", (-hw, -1.7, hd - 0.08, hd + 0.08)),
        ("rail_front_r", (1.7, hw, hd - 0.08, hd + 0.08)),
    ]
    parent = "fence_post_0"
    for name, (a0, a1, b0, b1) in spans:
        along_x = abs(a1 - a0) >= abs(b1 - b0)
        for band, (y0, y1) in enumerate(rail_h):
            if along_x:
                geom = (a0, a1, y0, y1, b0, b1)
            else:
                geom = (a0, a1, y0, y1, b0, b1)
            parts.append(_box(f"{name}_{band}", parent, geom, fence_rgb, 0.5, 0.14, "ShowRingFence"))


def build_parts(site):
    hw = float(site["hw"])
    hd = float(site["hd"])
    parts = [
        _box("foundation_plinth", None, (-(hw + 14), hw + 14, 0.0, 0.18, -(hd + 16), hd + 8), CONCRETE, 0.9, 0.02, "FoundationPlinth"),
        _box("show_ring_surface", "foundation_plinth", (-(hw - 1.2), hw - 1.2, 0.18, 0.3, -(hd - 1.2), hd - 1.2), site.get("arena_rgb", ARENA), 0.84, 0.02, "ShowRingSurface"),
    ]
    _add_fence(parts, hw, hd, site["fence_rgb"])
    _add_arch(parts, site, hd)
    glen = float(site["grandstand_len"])
    parts.append(_box("grandstand_aref_plinth", "foundation_plinth", (-(hw + 7.5), -(hw + 2.2), 0.18, 0.42, -glen * 0.5, glen * 0.5), site["plinth_rgb"], 0.78, 0.04, "GrandstandArefPlinth"))
    parts.append(_box("pavilion_aref_pad", "foundation_plinth", (hw + 2.2, hw + 8.0, 0.18, 0.36, -4.0, 5.5), site["plinth_rgb"], 0.8, 0.03, "PavilionArefPad"))
    parts.append(_box("planter_socket_l", "foundation_plinth", (-3.4, -2.0, 0.18, 0.72, hd + 3.3, hd + 4.7), PLANTER, 0.86, 0.02, "PlanterSocket"))
    parts.append(_box("planter_socket_r", "foundation_plinth", (2.0, 3.4, 0.18, 0.72, hd + 3.3, hd + 4.7), PLANTER, 0.86, 0.02, "PlanterSocket"))
    parts.append(_box("stocking_socket", "foundation_plinth", (hw - 4.5, hw - 1.6, 0.3, 0.85, -1.4, 1.6), TIMBER, 0.7, 0.04, "StockingSocket"))
    parts.append(_box("companion_bay_mark", "show_ring_surface", (-2.4, 2.4, 0.3, 0.36, hd - 4.8, hd - 2.2), site["stripe_rgb"], 0.6, 0.05, "CompanionBay"))
    parts.append(_box("story_plaque", "foundation_plinth", (2.3, 2.85, 0.18, 1.35, hd + 2.5, hd + 2.85), PLAQUE, 0.45, 0.2, "StoryPlaque"))
    mast_h = float(site["mast_h"])
    parts.append(_cyl("flag_mast", "foundation_plinth", (-(hw + 3.2), hd + 2.2, 0.18, mast_h, 0.1, 0.08), site["mast_rgb"], 0.4, 0.35, "FlagMast"))
    parts.append(_box("flag_board", "flag_mast", (-(hw + 3.05), -(hw + 1.35), mast_h - 1.15, mast_h - 0.25, hd + 2.05, hd + 2.16), site["flag_rgb"], 0.55, 0.02, "FlagBoard"))
    parts.append(_box("judges_box", "show_ring_surface", (-1.3, 1.3, 0.3, 1.55, -1.0, 1.1), TIMBER, 0.62, 0.03, "JudgesStand"))
    count = int(site["camp_count"])
    for index in range(count):
        x0 = -hw + index * 6.2
        parts.append(_box(f"camp_pad_{index}", "foundation_plinth", (x0, x0 + 4.6, 0.18, 0.28, -(hd + 12.5), -(hd + 6.2)), GRAVEL, 0.88, 0.02, "CampPad"))
        parts.append(_box(f"camp_pedestal_{index}", f"camp_pad_{index}", (x0 + 3.5, x0 + 4.15, 0.28, 1.15, -(hd + 7.4), -(hd + 6.7)), IRON, 0.35, 0.45, "CampPowerPedestal"))
        parts.append(_box(f"vehicle_bay_{index}", f"camp_pad_{index}", (x0 + 0.3, x0 + 3.2, 0.28, 0.34, -(hd + 11.6), -(hd + 7.8)), site["sign_rgb"], 0.5, 0.08, "VehicleBayMark"))
    return parts


def southern_showgrounds() -> list[dict]:
    """Characteristic public showground massings. Not survey models. One site per directory."""
    specs = [
        _site(
            slug="showground-epic-canberra",
            title="Exhibition Park in Canberra Showground",
            blurb="Wide gold-column entry arch, long grandstand socket plinth, and a large show ring for the EPIC grounds.",
            reference="Characteristic massing of Exhibition Park in Canberra: broad oval, columned entry, and external grandstand socket. Not a measured survey.",
            tint=GOLD,
            seed=11401,
            mass=26000.0,
            lat=-35.23,
            lon=149.14,
            elev=570.0,
            hz=(128.0, 392.0),
            hw=22.0,
            hd=14.0,
            arch_w=12.0,
            arch_h=7.6,
            arch_kind="columns",
            pier_t=0.48,
            pier_rgb=CREAM,
            lintel_rgb=GOLD,
            sign_rgb=GREEN,
            stripe_rgb=GOLD,
            fence_rgb=WHITE,
            gate_rgb=WHITE,
            plinth_rgb=CONCRETE,
            mast_h=9.2,
            mast_rgb=GOLD,
            flag_rgb=GREEN,
            grandstand_len=16.0,
            camp_count=3,
            block_w=180.0,
            block_d=120.0,
            taxon="eucalyptus-mannifera",
        ),
        _site(
            slug="showground-queanbeyan",
            title="Queanbeyan Showground",
            blurb="Red-brick entry piers, white fence, and a medium show ring with a grandstand socket along the western side.",
            reference="Characteristic massing of the Queanbeyan showground entry and ring. Not a measured survey.",
            tint=BRICK,
            seed=11402,
            mass=14000.0,
            lat=-35.35,
            lon=149.24,
            elev=570.0,
            hz=(146.0, 440.0),
            hw=16.0,
            hd=11.0,
            arch_w=8.2,
            arch_h=6.1,
            arch_kind="beam",
            pier_t=0.7,
            pier_rgb=BRICK,
            lintel_rgb=CREAM,
            sign_rgb=WHITE,
            stripe_rgb=BRICK,
            fence_rgb=WHITE,
            gate_rgb=TIMBER,
            plinth_rgb=CONCRETE,
            mast_h=6.4,
            mast_rgb=BRICK,
            flag_rgb=CREAM,
            grandstand_len=10.0,
            block_w=120.0,
            block_d=80.0,
            taxon="eucalyptus-mannifera",
            aref_leaves=["showground-heritage-grandstand", "showground-caretaker-gatehouse", "community-powered-site-bay", "community-ablution-block", "community-civic-hall"],
        ),
        _site(
            slug="showground-bungendore",
            title="Bungendore Showground",
            blurb="Small timber-and-iron skillion entry, galvanized fence, and a compact country show ring.",
            reference="Characteristic massing of the Bungendore showground. Not a measured survey.",
            tint=IRON,
            seed=11403,
            mass=8000.0,
            lat=-35.25,
            lon=149.44,
            elev=700.0,
            hz=(164.0, 330.0),
            hw=12.0,
            hd=9.0,
            arch_w=6.6,
            arch_h=5.1,
            arch_kind="wedge",
            roof_shift=1.1,
            pier_rgb=TIMBER,
            lintel_rgb=IRON,
            sign_rgb=CREAM,
            stripe_rgb=RUST,
            fence_rgb=IRON,
            gate_rgb=IRON,
            plinth_rgb=CONCRETE,
            mast_h=4.8,
            mast_rgb=IRON,
            flag_rgb=CREAM,
            grandstand_len=6.5,
            block_w=90.0,
            block_d=70.0,
            taxon="eucalyptus-mannifera",
            aref_leaves=["showground-poultry-craft-pavilion", "showground-caretaker-gatehouse", "community-powered-site-bay", "community-ablution-block", "community-kitchen-block"],
        ),
        _site(
            slug="showground-braidwood",
            title="Braidwood Showground",
            blurb="Cream pediment entry, white fence, and a narrow heritage-town show ring.",
            reference="Characteristic massing of the Braidwood showground. Not a measured survey.",
            tint=CREAM,
            seed=11404,
            mass=9000.0,
            lat=-35.44,
            lon=149.80,
            elev=700.0,
            hz=(174.0, 466.0),
            hw=13.0,
            hd=10.0,
            arch_w=7.2,
            arch_h=6.3,
            arch_kind="pediment",
            pier_rgb=CREAM,
            lintel_rgb=WHITE,
            sign_rgb=GOLD,
            stripe_rgb=TIMBER_DARK,
            fence_rgb=WHITE,
            gate_rgb=TIMBER_DARK,
            plinth_rgb=LIMESTONE,
            mast_h=6.8,
            mast_rgb=CREAM,
            flag_rgb=GOLD,
            block_w=100.0,
            block_d=72.0,
            taxon="eucalyptus-mannifera",
            aref_leaves=["showground-poultry-craft-pavilion", "regional-war-memorial-cenotaph", "community-powered-site-bay", "community-ablution-block", "community-civic-hall"],
        ),
        _site(
            slug="showground-captains-flat",
            title="Captains Flat Showground",
            blurb="Compact rust-iron entry and a short show ring for the former mining town grounds.",
            reference="Characteristic massing of the Captains Flat showground. Not a measured survey.",
            tint=RUST,
            seed=11405,
            mass=5500.0,
            lat=-35.59,
            lon=149.45,
            elev=850.0,
            hz=(110.0, 294.0),
            hw=9.0,
            hd=7.0,
            arch_w=5.4,
            arch_h=4.4,
            arch_kind="beam",
            pier_t=0.42,
            pier_rgb=RUST,
            lintel_rgb=IRON,
            sign_rgb=GOLD,
            stripe_rgb=RUST,
            fence_rgb=RUST,
            gate_rgb=IRON,
            plinth_rgb=STONE,
            mast_h=3.6,
            mast_rgb=RUST,
            flag_rgb=GOLD,
            grandstand_len=5.0,
            block_w=70.0,
            block_d=52.0,
            frontage=10.0,
            taxon="eucalyptus-rossii",
            aref_leaves=["showground-caretaker-gatehouse", "cfs-rfs-rural-fire-shed", "community-powered-site-bay", "community-ablution-block", "community-noticeboard"],
        ),
        _site(
            slug="showground-yass",
            title="Yass Showground",
            blurb="Pale limestone columns, a wide lintel, and a broad tablelands show ring.",
            reference="Characteristic massing of the Yass showground. Not a measured survey.",
            tint=LIMESTONE,
            seed=11406,
            mass=16000.0,
            lat=-34.84,
            lon=148.91,
            elev=500.0,
            hz=(156.0, 415.0),
            hw=18.0,
            hd=12.0,
            arch_w=10.0,
            arch_h=7.0,
            arch_kind="columns",
            pier_rgb=LIMESTONE,
            lintel_rgb=WHITE,
            sign_rgb=GREEN,
            stripe_rgb=GOLD,
            fence_rgb=WHITE,
            gate_rgb=TIMBER,
            plinth_rgb=LIMESTONE,
            mast_h=7.4,
            mast_rgb=LIMESTONE,
            flag_rgb=GREEN,
            grandstand_len=12.0,
            block_w=140.0,
            block_d=96.0,
            taxon="eucalyptus-blakelyi",
        ),
        _site(
            slug="showground-tumbarumba",
            title="Tumbarumba Showground",
            blurb="Dark timber piers under a steep iron skillion, with an alpine-town show ring.",
            reference="Characteristic massing of the Tumbarumba showground. Not a measured survey.",
            tint=TIMBER_DARK,
            seed=11407,
            mass=10000.0,
            lat=-35.78,
            lon=148.01,
            elev=700.0,
            hz=(138.0, 370.0),
            hw=14.0,
            hd=10.0,
            arch_w=7.4,
            arch_h=6.6,
            arch_kind="wedge",
            roof_shift=1.6,
            pier_rgb=TIMBER_DARK,
            lintel_rgb=IRON,
            sign_rgb=CREAM,
            stripe_rgb=GREEN,
            fence_rgb=TIMBER_DARK,
            gate_rgb=TIMBER,
            plinth_rgb=STONE,
            mast_h=6.2,
            mast_rgb=TIMBER_DARK,
            flag_rgb=GREEN,
            block_w=110.0,
            block_d=78.0,
            taxon="eucalyptus-pauciflora",
            aref_leaves=["showground-heritage-grandstand", "cfs-rfs-rural-fire-shed", "community-powered-site-bay", "community-ablution-block", "community-civic-hall"],
        ),
        _site(
            slug="showground-tumut",
            title="Tumut Showground",
            blurb="Green-painted fence and timber gate under a cream beam, beside a river-town show ring.",
            reference="Characteristic massing of the Tumut showground. Not a measured survey.",
            tint=GREEN,
            seed=11408,
            mass=12000.0,
            lat=-35.30,
            lon=148.22,
            elev=280.0,
            hz=(152.0, 408.0),
            hw=15.0,
            hd=11.0,
            arch_w=7.6,
            arch_h=5.8,
            arch_kind="beam",
            pier_rgb=GREEN,
            lintel_rgb=CREAM,
            sign_rgb=WHITE,
            stripe_rgb=GREEN,
            fence_rgb=GREEN,
            gate_rgb=CREAM,
            plinth_rgb=CONCRETE,
            mast_h=5.8,
            mast_rgb=GREEN,
            flag_rgb=CREAM,
            block_w=120.0,
            block_d=84.0,
            taxon="eucalyptus-viminalis",
            aref_leaves=["showground-poultry-craft-pavilion", "cfs-rfs-rural-fire-shed", "community-powered-site-bay", "community-ablution-block", "community-kitchen-block"],
        ),
        _site(
            slug="campground-talbingo-jounama",
            title="Talbingo and Jounama Campground",
            blurb="Low blue-grey entry, four powered camp pads, and a small off-leash ring. No water surface is modelled here.",
            reference="Characteristic massing of the public Talbingo and Jounama camp pads. Not a measured survey and not a water body.",
            tint=BLUE,
            seed=11409,
            mass=7000.0,
            lat=-35.58,
            lon=148.30,
            elev=400.0,
            hz=(120.0, 318.0),
            hw=11.0,
            hd=7.0,
            arch_w=6.2,
            arch_h=4.0,
            arch_kind="beam",
            pier_rgb=BLUE,
            lintel_rgb=IRON,
            sign_rgb=WHITE,
            stripe_rgb=BLUE,
            fence_rgb=IRON,
            gate_rgb=BLUE,
            plinth_rgb=CONCRETE,
            mast_h=4.2,
            mast_rgb=BLUE,
            flag_rgb=WHITE,
            grandstand_len=4.0,
            camp_count=4,
            block_w=96.0,
            block_d=64.0,
            park_ratio=0.22,
            taxon="eucalyptus-pauciflora",
            aref_leaves=["caravan-park-boom-gate-office", "dump-point-water-fill-station", "highway-rest-area-shelter-bay", "community-powered-site-bay", "community-ablution-block"],
        ),
        _site(
            slug="showground-albury",
            title="Albury Showground",
            blurb="Long cream-brick entry beam, extended grandstand socket, and a regional show ring.",
            reference="Characteristic massing of the Albury showground. Not a measured survey.",
            tint=CREAM,
            seed=11410,
            mass=22000.0,
            lat=-36.08,
            lon=146.92,
            elev=165.0,
            hz=(132.0, 352.0),
            hw=20.0,
            hd=13.0,
            arch_w=11.0,
            arch_h=7.4,
            arch_kind="beam",
            pier_t=0.85,
            pier_rgb=CREAM,
            lintel_rgb=BRICK,
            sign_rgb=NAVY,
            stripe_rgb=GOLD,
            fence_rgb=WHITE,
            gate_rgb=NAVY,
            plinth_rgb=CREAM,
            mast_h=8.0,
            mast_rgb=NAVY,
            flag_rgb=GOLD,
            grandstand_len=14.0,
            camp_count=3,
            block_w=160.0,
            block_d=110.0,
            taxon="eucalyptus-blakelyi",
        ),
        _site(
            slug="showground-mansfield",
            title="Mansfield Showground",
            blurb="Chunky stone piers, dark timber rails, and a high-country show ring.",
            reference="Characteristic massing of the Mansfield showground. Not a measured survey.",
            tint=STONE,
            seed=11411,
            mass=11000.0,
            lat=-37.05,
            lon=146.09,
            elev=320.0,
            hz=(142.0, 380.0),
            hw=14.0,
            hd=10.0,
            arch_w=7.5,
            arch_h=6.5,
            arch_kind="beam",
            pier_t=0.95,
            pier_rgb=STONE,
            lintel_rgb=TIMBER,
            sign_rgb=CREAM,
            stripe_rgb=TIMBER_DARK,
            fence_rgb=TIMBER_DARK,
            gate_rgb=TIMBER,
            plinth_rgb=STONE,
            mast_h=6.0,
            mast_rgb=STONE,
            flag_rgb=(0.12, 0.36, 0.72),
            arena_rgb=(0.12, 0.50, 0.24),
            block_w=112.0,
            block_d=80.0,
            taxon="eucalyptus-pauciflora",
            aref_leaves=["showground-heritage-grandstand", "cfs-rfs-rural-fire-shed", "community-powered-site-bay", "community-ablution-block", "community-civic-hall"],
        ),
        _site(
            slug="showground-moruya",
            title="Moruya Showground",
            blurb="Short massive granite piers and a white fence around a coastal-town show ring.",
            reference="Characteristic massing of the Moruya showground, using granite-coloured manufactured piers. Not a measured survey.",
            tint=GRANITE,
            seed=11412,
            mass=13000.0,
            lat=-35.91,
            lon=150.08,
            elev=8.0,
            hz=(160.0, 428.0),
            hw=15.0,
            hd=10.0,
            arch_w=8.4,
            arch_h=4.6,
            arch_kind="beam",
            pier_t=1.25,
            pier_rgb=GRANITE,
            lintel_rgb=WHITE,
            sign_rgb=NAVY,
            stripe_rgb=GRANITE,
            fence_rgb=WHITE,
            gate_rgb=GRANITE,
            plinth_rgb=GRANITE,
            mast_h=5.4,
            mast_rgb=GRANITE,
            flag_rgb=NAVY,
            block_w=118.0,
            block_d=82.0,
            taxon="casuarina-cunninghamiana",
            aref_leaves=["showground-poultry-craft-pavilion", "regional-war-memorial-cenotaph", "community-powered-site-bay", "community-ablution-block", "community-civic-hall"],
        ),
        _site(
            slug="showground-eden",
            title="Eden Showground",
            blurb="Tall navy timber arch, white fence, and a coastal-town show ring. No harbour water is modelled here.",
            reference="Characteristic massing of the Eden showground. Not a measured survey and not a water body.",
            tint=NAVY,
            seed=11413,
            mass=11500.0,
            lat=-37.07,
            lon=149.90,
            elev=15.0,
            hz=(148.0, 494.0),
            hw=13.0,
            hd=9.0,
            arch_w=6.4,
            arch_h=8.2,
            arch_kind="beam",
            pier_t=0.5,
            pier_rgb=NAVY,
            lintel_rgb=WHITE,
            sign_rgb=WHITE,
            stripe_rgb=NAVY,
            fence_rgb=WHITE,
            gate_rgb=NAVY,
            plinth_rgb=CONCRETE,
            mast_h=8.4,
            mast_rgb=WHITE,
            flag_rgb=NAVY,
            block_w=108.0,
            block_d=76.0,
            taxon="angophora-costata",
            aref_leaves=["showground-poultry-craft-pavilion", "highway-rest-area-shelter-bay", "regional-war-memorial-cenotaph", "community-powered-site-bay", "community-ablution-block"],
        ),
    ]
    models = []
    for spec in specs:
        spec = dict(spec)
        spec["parts"] = build_parts(spec)
        models.append(spec)
    return models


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
    raise ValueError(f"unknown part kind {kind}")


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
    if kind == "wedge":
        x0, x1, y0, y1, z0, z1, shift = geom
        rings = []
        for i in range(3):
            t = i / 2.0
            y = y0 + (y1 - y0) * t
            dx = shift * t
            rings.append([[x0 + dx, y, z0], [x1 + dx, y, z0], [x1 + dx, y, z1], [x0 + dx, y, z1]])
        return rings
    if kind == "pediment":
        x0, x1, y0, y1, z0, z1 = geom
        rings = []
        half = (x1 - x0) * 0.5
        for i in range(3):
            t = i / 2.0
            y = y0 + (y1 - y0) * t
            shrink = half * 0.92 * t
            rings.append([[x0 + shrink, y, z0], [x1 - shrink, y, z0], [x1 - shrink, y, z1], [x0 + shrink, y, z1]])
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
    raise ValueError(f"unknown part kind {kind}")


def emit_vibe(model: dict) -> str:
    slug = model["slug"]
    entity = f"https://qualia.poiesis.org/entities/{slug}"
    aabb_min, aabb_max = model_aabb(model)
    length = max(0.5, aabb_max[2] - aabb_min[2])
    width = max(0.5, aabb_max[0] - aabb_min[0])
    height = max(0.5, aabb_max[1] - aabb_min[1])
    lines = [
        f"// {model['title']}",
        "// TW-14 made-world showground. DOM-AX-1: poiesis:hasPlantingSocket and poiesis:hasStockingSocket only.",
        "// Two-tier constituency AREF IOVR INST. Pavilion and grandstand leaves are external. No organism mesh. No natural terrain.",
        "// Basal contact y=0.0 m. +Y up, +Z forward.",
        'requires [capability("capability.invoke")];',
        "",
        'let dom_ax_1 = "poiesis:hasPlantingSocket poiesis:hasStockingSocket";',
        'let constituency = "AREF IOVR INST";',
        f'let aref_grandstand = "https://qualia.poiesis.org/entities/{model["aref_grandstand"]}";',
        f'let aref_pavilion = "https://qualia.poiesis.org/entities/{model["aref_pavilion"]}";',
        'let aref_branch_a = "https://qualia.poiesis.org/entities/community-powered-site-bay";',
        'let aref_branch_b = "https://qualia.poiesis.org/entities/community-ablution-block";',
        f'let planting_aref = "poiesis:hasPlantingSocket https://ecopunk.org/entity/taxa/{model["taxon"]}";',
        "",
        'let cadastral = capability.invoke("qualia.urbanism.subdivide_cadastral_parcels_and_street_blocks", {',
        f"    block_width_m: {n(model['block_w'])}, block_depth_m: {n(model['block_d'])}, min_frontage_m: {n(model['frontage'])}, park_reserve_ratio: {n(model['park_ratio'])}",
        "});",
    ]
    if model["portals"]:
        area = max(40.0, width * length * 0.25)
        lines.append(
            'let portals = capability.invoke("qualia.openworld.compose_enterable_interior_exterior_portals", {'
            f"footprint_area_m2:{n(min(area, 8000.0))},storeys:{int(model['storeys'])},window_wall_ratio:0.22"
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
        "    bands: [5, 2], band_strength: 0.32, roughness: 0.48, metallic: 0.0600",
        "});",
        'let surface_pbr_set = capability.invoke("hypermedia.surface.pack_pbr_set", {',
        "    colour: surface_maps.colour, normal: surface_maps.normal, orm: surface_maps.orm",
        "});",
        'let bsdf = capability.invoke("hypermedia.surface.compile_bsdf_graph", {',
        '    closure: "principled_v2", '
        f"base_color: [{n(tint[0])},{n(tint[1])},{n(tint[2])}],",
        "    roughness: 0.46, metallic: 0.0600, ior: 1.5, coat_weight: 0.0, thin_film_nm: 0.0",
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
        f'    falloff_m: {n(max(1.2, min(height, 6.0)))}, actor_group_iri: "{entity}#{model["joints"][0][0]}", context_iri: "{entity}"',
        "});",
        'let skinned = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        f'    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(max(1.2, min(height, 6.0)))}, actor_group_iri: "{entity}#{model["joints"][0][0]}", context_iri: "{entity}",',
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
    anchor = model["joints"][1][0]
    for trigger in model["triggers"]:
        afford_bits.append(
            "{"
            f'action_iri:"{entity}#{trigger}",anchor_joint_iri:"{entity}#{anchor}",'
            'capability_iri:"https://qualia.poiesis.org/ontology#ShowgroundTrigger",'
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
        f'        graph_iri: "{entity}#socket_entry_gate_socket_vehicle_bay_socket_companion_buddy_hasPlantingSocket_hasStockingSocket",',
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
        '        { id: "gate", position: [0.0, 1.0, 0.4], velocity: [0.0, 0.0, 0.05], radius: 0.3, inv_mass: 0.02 }',
        "    ],",
        "    area_override: { bounds_min: [-80.0, -2.0, -80.0], bounds_max: [80.0, 40.0, 80.0], gravity: [0.0, -9.81, 0.0], linear_damping: 0.2, wind: [0.6, 0.0, 0.15] },",
        "    dt: 0.016, steps: 4, substeps: 2, ground_y: 0.0",
        "});",
        'let nla_eval = capability.invoke("hypermedia.kinetics.evaluate_nla_channelbag", {',
        f"    strips: [{','.join(strips)}],",
        "    eval_time: 0.6",
        "});",
        'let kf_track = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {',
        "    keyframes: [",
        "        { time: 0.0, value: [0.0, 0.0, 0.0] },",
        "        { time: 0.6, value: [0.0, 0.9, 0.0] },",
        "        { time: 1.2, value: [0.0, 0.0, 0.0] }",
        "    ],",
        '    fps: 24, duration: 1.2, easing: "smoothstep", property: "rotation"',
        "});",
        'let ik_chain = capability.invoke("hypermedia.kinetics.solve_two_bone_ik", {',
        "    root: [0.0, 0.2, 0.0], target: [0.8, 1.1, 0.4], pole: [0.2, 1.6, 0.2], upper_length: 0.7, lower_length: 0.65",
        "});",
        'let motor_fti = capability.invoke("hypermedia.kinetics.interpolate_motor_fti", {',
        "    prev_position: [0.0, 0.0, 0.0], prev_rotation: [0.0, 0.0, 0.0, 1.0],",
        "    curr_position: [0.0, 0.01, 0.05], curr_rotation: [0.0, 0.0436, 0.0, 0.9990], alpha: 0.5, teleport: false",
        "});",
        'let lod1_mesh = capability.invoke("hypermedia.manifold.simplify", { mesh: frame_mesh, mode: "decimate", target_triangles: 1200, max_error: 0.12 });',
        'let lod2_mesh = capability.invoke("hypermedia.manifold.simplify", { mesh: frame_mesh, mode: "decimate", target_triangles: 420, max_error: 0.22 });',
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
        '        { op: "raise", x: 8.0, y: 8.0, radius: 3.0, strength: 0.04, falloff: "gaussian" },',
        '        { op: "smooth", x: 8.0, y: 8.0, radius: 6.0, strength: 0.25, falloff: "gaussian" }',
        "    ]",
        "});",
        'let field_emf = capability.invoke("hypermedia.electromagnetics.compile_emf", {',
        "    origin: [-4.0, 0.0, -4.0], voxel_size: 2.0, grid_dims: [4, 4, 4], epoch_s: 1554076800.0,",
        "    sources: [{ position: [0.0, 2.2, 1.0], e_amplitude: [2.4, 2.0, 1.2], wavelength_nm: 590.0, phase: 0.0, stokes: [0.06, 0.0, 0.0] }],",
        '    dipoles: [{ position: [0.0, 1.0, 0.0], dipole_moment: [0.01, 0.02, 0.01], carrier_hz: 900000000.0, potential_v: 24.0, label: "showground_service_bus" }],',
        f'    constitutive: {{ epsilon_r: 5.4, mu_r: 1.0, conductivity_s_per_m: 0.02, model: "made_world_showground_pad", label: "{slug} emf" }}',
        "});",
        'let spectral_slice = capability.invoke("hypermedia.electromagnetics.render_spectral_slice", { emf: field_emf, axis: "z", slice_index: 1, width: 128, height: 128, exposure: 1.1 });',
        'let spectral_slice_png = capability.invoke("hypermedia.radiance.encode_rgba_png", { image: spectral_slice });',
        f'let tone_low = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {n(model["hz"][0])}, sample_rate: 48000, frames: 2400, amplitude: 0.16 }});',
        f'let tone_high = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {n(model["hz"][1])}, sample_rate: 48000, frames: 1600, amplitude: 0.08 }});',
        'let tone_filtered = capability.invoke("hypermedia.acoustics.filter_biquad", { audio: tone_low, mode: "lowpass", cutoff_hz: 700.0, q: 0.7, gain_db: 0.0 });',
        'let mixed_cue = capability.invoke("hypermedia.acoustics.mix_tracks", {',
        "    tracks: [",
        "        { audio: tone_filtered, gain: 0.7, offset_seconds: 0.0, fade_in_seconds: 0.02, fade_out_seconds: 0.04 },",
        "        { audio: tone_high, gain: 0.22, offset_seconds: 0.03, fade_in_seconds: 0.0, fade_out_seconds: 0.03 }",
        "    ],",
        "    master_gain: 0.55",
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
        mechanism_state: "gate_closed",
        epoch_year: clamp(epoch_year, {float(model["epoch_from"])}, {float(model["epoch_to"])}),
        non_violent: true
    }};
}}

pure fn on_tick(speed_ms: f64, time_s: f64, load_01: f64) {{
    let two_pi = 6.283185307179586;
    let pulse = 0.5 + 0.5 * math.sin(two_pi * 0.25 * time_s);
    return {{
        gate_sway: pulse,
        morph_primary: clamp(load_01, 0.0, 1.0),
        clip_motion: clamp(speed_ms, 0.0, 8.0)
    }};
}}

pure fn on_trigger(trigger_id: f64, distance_m: f64) {{
    let near_gate = if distance_m < 22.0 {{ 1.0 }} else {{ 0.0 }};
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
        summary: "{slug} show ring grounded at y=0; triggers {triggers}"
    }};
}}

let sample_spawn = on_spawn(0.0, {float(model["epoch_from"])});
let sample_tick = on_tick(0.0, 1.0, 0.2);
let sample_trigger = on_trigger(1.0, 8.0);
let sample_macro = on_macro(1.0, 0.35);
let sample_summary = summarize_observation(0.3, 6.0);
"""


def emit_ontology(model: dict) -> dict[str, str]:
    slug = model["slug"]
    entity = f"https://qualia.poiesis.org/entities/{slug}"
    title = model["title"]
    leaves = "\n".join(
        f"    poiesis:externalLeaf <https://qualia.poiesis.org/entities/{leaf}> ;"
        for leaf in model["aref_leaves"]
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

<{entity}> a poiesis:ShowgroundPrecinct ;
    dct:title "{title}" ;
    poiesis:hasPlantingSocket <https://ecopunk.org/entity/taxa/{model["taxon"]}> ;
    poiesis:hasStockingSocket <{entity}#socket-stocking-aref> ;
    poiesis:hasSocket <{entity}#socket_entry_gate> ;
    poiesis:hasSocket <{entity}#socket_vehicle_bay> ;
    poiesis:hasSocket <{entity}#socket_companion_buddy> ;
    poiesis:hasSocket <{entity}#socket_story_plaque> ;
{leaves}
    poiesis:campBranchA <https://qualia.poiesis.org/entities/community-powered-site-bay> ;
    poiesis:campBranchB <https://qualia.poiesis.org/entities/community-ablution-block> ;
    poiesis:concessionFloorAudPerNight "15"^^xsd:decimal ;
    poiesis:geometryConstituency "AREF IOVR INST" ;
    poiesis:cadastralBlockWidthM "{model["block_w"]}"^^xsd:decimal ;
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
    sh:property [ sh:path poiesis:externalLeaf ; sh:minCount 1 ] ;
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
    plenum["spatial_topology"]["bounding_sphere_m"] = round(span * 0.6, 3)
    clips = {clip: {"duration_s": 1.4, "looping": True, "stride_m": 0.0} for clip in model["clips"]}
    plenum["kinematics_animation"]["state_graph"] = {"default_clip": model["clips"][0], "clips": clips}
    plenum["kinematics_animation"]["rig"]["joint_count"] = len(model["joints"])
    plenum["interactions_affordances"]["trigger_volumes"] = [
        {"id": name, "shape": "sphere", "radius_m": 24.0, "kind": "showground_trigger"} for name in model["triggers"]
    ]
    plenum["interactions_affordances"]["smart_object_slots"] = [
        {"affordance_iri": "poiesis:EnterablePortal", "id": "socket_entry_gate", "max_concurrent": 8},
        {"affordance_iri": "poiesis:VehicleBay", "id": "socket_vehicle_bay", "max_concurrent": 12},
        {"affordance_iri": "poiesis:CompanionBay", "id": "socket_companion_buddy", "max_concurrent": 2},
        {"affordance_iri": "poiesis:hasPlantingSocket", "id": "socket_planting_aref", "target": f"https://ecopunk.org/entity/taxa/{model['taxon']}", "max_concurrent": 8},
        {"affordance_iri": "poiesis:hasStockingSocket", "id": "socket_stocking_aref", "max_concurrent": 4},
        {"affordance_iri": "poiesis:StoryCapsule", "id": "socket_story_plaque", "max_concurrent": 1},
        {"affordance_iri": "poiesis:externalLeaf", "id": "socket_grandstand_aref", "target": f"https://qualia.poiesis.org/entities/{model['aref_grandstand']}"},
        {"affordance_iri": "poiesis:externalLeaf", "id": "socket_pavilion_aref", "target": f"https://qualia.poiesis.org/entities/{model['aref_pavilion']}"},
        {"affordance_iri": "poiesis:campBranchA", "id": "socket_camp_branch_a", "target": "https://qualia.poiesis.org/entities/community-powered-site-bay", "concession_floor_aud_per_night": 15},
        {"affordance_iri": "poiesis:campBranchB", "id": "socket_camp_branch_b", "target": "https://qualia.poiesis.org/entities/community-ablution-block", "concession_floor_aud_per_night": 15},
    ]
    plenum["persistence_provenance"]["historical_epoch_clock"] = {
        "valid_from_year": model["epoch_from"],
        "valid_to_year": model["epoch_to"],
    }
    plenum["sensory_spectral_acoustic"]["surface_optical"] = {
        "albedo": "dist/surface-albedo.png",
        "normal": "dist/surface-normal.png",
        "orm": "dist/surface-orm.png",
    }
    plenum["sensory_spectral_acoustic"]["acoustic_profile"]["cues"][0]["entry"] = f"dist/{slug}-cue.qac"
    plenum["spatial_topology"]["constituency"] = {
        "tier": "two_tier_10d",
        "sections": ["AREF", "IOVR", "INST"],
        "note": "Grandstand, pavilion, and civics pads are external leaves. This directory seals the town gate, fence, and socket plinths only.",
    }
    return plenum


def emit_readme(model: dict) -> str:
    leaves = ", ".join(f"`{leaf}`" for leaf in model["aref_leaves"])
    return f"""# {model["title"]}

Standalone made-world showground (`{model["slug"]}`), one directory, one precinct.

{model["blurb"]}

{model["reference"]}

Authored geometric interpretation of the public grounds. Basal contact on y = 0.0 m, +Y up, +Z forward. Manufactured arch, fence, hinged gate, camp pads, and socket plinths only. Grandstand, pavilion, and civics-pad meshes are not copied into this folder. They are two-tier AREF / IOVR / INST leaves: {leaves}. Camp branch A references `community-powered-site-bay` and branch B references `community-ablution-block`, both at the published concession floor of 15 AUD per night. Planting sockets use `poiesis:hasPlantingSocket` toward `https://ecopunk.org/entity/taxa/{model["taxon"]}`. Stocking sockets are empty. This folder does not bake organisms, crops, or natural terrain or water.

Custodianship stays with the local showground trust, natural persons, and community stewards under human rights, human dignity, human agency, moral rights, and the Permissive Commons. REQ-CIVICS-001 keeps government civic readings distinct from people-led civics. License: CC-BY-NC-ND-4.0.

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
            if doc.get("work_packet") not in (None, PACKET) and doc.get("work_packet") != PACKET:
                raise SystemExit(f"refusing to edit pre-existing {root}")
            if doc.get("work_packet") not in (None, PACKET):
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
    claims["open_obligations"] = [
        "Human visual review of previews remains open until an implementer reads the PNG files.",
        "No natural-person identifier is asserted.",
        "Grandstand, pavilion, and civics pads remain external AREF leaves.",
    ]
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
        "constituency": ["AREF", "IOVR", "INST"],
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
        print(tail[-1200:])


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
    size = hmc_target.stat().st_size
    if size >= 24 * 1024 * 1024:
        raise RuntimeError(f"{slug}.hmc is {size} bytes, cap is < 24 MiB")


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
    run_dir = RUNS / f"tw14-{slug}-{stamp}"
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
    print(f"installed {root}", flush=True)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Generate TW-14 southern showground repositories")
    parser.add_argument("--only", default="", help="Comma-separated slugs")
    parser.add_argument("--sources-only", action="store_true")
    args = parser.parse_args(argv)
    if not args.sources_only and not SYNTH.is_file():
        print(f"missing {SYNTH}")
        return 1
    selected = {item.strip() for item in args.only.split(",") if item.strip()}
    models = [model for model in southern_showgrounds() if not selected or model["slug"] in selected]
    expected = len(selected) or 13
    if len(models) != expected:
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
