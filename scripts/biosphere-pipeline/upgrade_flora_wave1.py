#!/usr/bin/env python3
"""Wave 1 Herbaceous, Groundcover, Crop & Wetland Macrophyte Species Twin Upgrader (23 Taxa).

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
Produces complete Holographic 10D v2 + SKL2 Subterranean Root & Shoot Rig + SKL1/MRP1 Morphs
+ SSM1 Multi-Seed Phenotype PCA + EONT Affordances & Developmental Keyframes + GTOP Spatial
Boundaries + PROSPECT Leaf Biophysics EMF + SLGA Matter-64 + AusTraits/APNI/ALA/GBIF N3->Q42
+ 3-Tier Decimated LODs + QBDL v1 HMC (< 25 MiB) for all 23 Wave 1 species in eco-intent/.
"""
from __future__ import annotations

import hashlib
import json
import math
import pathlib
import random
import shutil
import subprocess
import sys

PIPE = pathlib.Path(__file__).resolve().parents[1]
ECO = PIPE.parent
sys.path.insert(0, str(PIPE / "tools"))
sys.path.insert(0, r"C:\github\poiesis\website\tools")

import gen_groundcover as gc
from audit_all_assets import parse_10d_binary, parse_hmc_binary

SYNTH_EXE = r"C:\Users\Hp\AppData\Local\Programs\Webizen AI Synth\synth.exe"

# Empirical AusTraits / Flora of Australia / Agronomic trait table + Domestication & Grazers
TRAITS = {
    "rytidosperma-caespitosum": {"lma": 72.0, "ldmc": 340.0, "leaf_n": 18.5, "seed_mg": 0.65, "pathway": "C3", "fire": "resprouter", "dom": "wild_indigenous", "chl": 38.0, "grazers": ["macropus-giganteus", "wallabia-bicolor", "vombatus-ursinus", "ovis-aries"]},
    "microlaena-stipoides": {"lma": 54.0, "ldmc": 295.0, "leaf_n": 24.2, "seed_mg": 4.10, "pathway": "C3", "fire": "resprouter", "dom": "indigenous_biocultural_cultivar", "chl": 44.0, "grazers": ["macropus-giganteus", "vombatus-ursinus", "ovis-aries", "gallus-gallus-domesticus"]},
    "austrostipa-scabra": {"lma": 96.0, "ldmc": 410.0, "leaf_n": 14.8, "seed_mg": 1.85, "pathway": "C3", "fire": "resprouter", "dom": "wild_indigenous", "chl": 34.0, "grazers": ["macropus-giganteus", "vombatus-ursinus"]},
    "lolium-perenne": {"lma": 48.0, "ldmc": 240.0, "leaf_n": 28.5, "seed_mg": 2.05, "pathway": "C3", "fire": "facultative_seeder", "dom": "naturalised", "chl": 48.0, "grazers": ["ovis-aries", "macropus-giganteus", "gallus-gallus-domesticus"]},
    "taraxacum-officinale": {"lma": 42.0, "ldmc": 165.0, "leaf_n": 31.0, "seed_mg": 0.62, "pathway": "C3", "fire": "resprouter", "dom": "naturalised", "chl": 41.0, "grazers": ["ovis-aries", "gallus-gallus-domesticus"]},
    "hypochaeris-radicata": {"lma": 58.0, "ldmc": 195.0, "leaf_n": 22.4, "seed_mg": 0.78, "pathway": "C3", "fire": "resprouter", "dom": "naturalised", "chl": 39.0, "grazers": ["ovis-aries", "wallabia-bicolor"]},
    "microseris-walteri": {"lma": 51.0, "ldmc": 180.0, "leaf_n": 23.6, "seed_mg": 1.45, "pathway": "C3", "fire": "resprouter", "dom": "indigenous_biocultural_cultivar", "chl": 40.0, "grazers": ["wallabia-bicolor"]},
    "plantago-lanceolata": {"lma": 62.0, "ldmc": 210.0, "leaf_n": 25.0, "seed_mg": 1.55, "pathway": "C3", "fire": "resprouter", "dom": "naturalised", "chl": 43.0, "grazers": ["ovis-aries", "gallus-gallus-domesticus"]},
    "trifolium-repens": {"lma": 44.0, "ldmc": 185.0, "leaf_n": 38.5, "seed_mg": 0.64, "pathway": "C3", "fire": "stolon_resprouter", "dom": "naturalised", "chl": 49.0, "grazers": ["ovis-aries", "macropus-giganteus", "gallus-gallus-domesticus"]},
    "dichondra-repens": {"lma": 39.0, "ldmc": 175.0, "leaf_n": 26.8, "seed_mg": 1.90, "pathway": "C3", "fire": "stolon_resprouter", "dom": "wild_indigenous", "chl": 45.0, "grazers": ["wallabia-bicolor"]},
    "wahlenbergia-capillaris": {"lma": 55.0, "ldmc": 230.0, "leaf_n": 19.4, "seed_mg": 0.08, "pathway": "C3", "fire": "resprouter", "dom": "wild_indigenous", "chl": 37.0, "grazers": ["wallabia-bicolor"]},
    "bulbine-bulbosa": {"lma": 68.0, "ldmc": 145.0, "leaf_n": 21.0, "seed_mg": 2.40, "pathway": "C3", "fire": "geophyte_resprouter", "dom": "indigenous_biocultural_cultivar", "chl": 42.0, "grazers": ["wallabia-bicolor"]},
    "chrysocephalum-apiculatum": {"lma": 88.0, "ldmc": 320.0, "leaf_n": 16.2, "seed_mg": 0.14, "pathway": "C3", "fire": "resprouter", "dom": "wild_indigenous", "chl": 31.0, "grazers": ["wallabia-bicolor"]},
    "themeda-triandra": {"lma": 84.5, "ldmc": 385.0, "leaf_n": 15.6, "seed_mg": 3.80, "pathway": "C4", "fire": "pyrophilic_resprouter", "dom": "wild_indigenous", "chl": 39.0, "grazers": ["macropus-giganteus", "wallabia-bicolor", "vombatus-ursinus"]},
    "poa-labillardierei": {"lma": 92.0, "ldmc": 395.0, "leaf_n": 14.2, "seed_mg": 0.52, "pathway": "C3", "fire": "resprouter", "dom": "wild_indigenous", "chl": 36.0, "grazers": ["macropus-giganteus", "vombatus-ursinus"]},
    "lomandra-longifolia": {"lma": 168.0, "ldmc": 445.0, "leaf_n": 12.4, "seed_mg": 9.20, "pathway": "C3", "fire": "rhizome_resprouter", "dom": "indigenous_biocultural_cultivar", "chl": 46.0, "grazers": ["wallabia-bicolor", "vombatus-ursinus"]},
    "anigozanthos-manglesii": {"lma": 115.0, "ldmc": 310.0, "leaf_n": 15.8, "seed_mg": 1.60, "pathway": "C3", "fire": "pyrophilic_rhizome_resprouter", "dom": "wild_indigenous", "chl": 43.0, "grazers": ["wallabia-bicolor"]},
    "camelina-sativa": {"lma": 49.0, "ldmc": 205.0, "leaf_n": 32.0, "seed_mg": 1.15, "pathway": "C3", "fire": "annual_therophyte", "dom": "selective_breeding_crop", "chl": 45.0, "grazers": ["gallus-gallus-domesticus"]},
    "helianthus-annuus": {"lma": 64.0, "ldmc": 215.0, "leaf_n": 34.5, "seed_mg": 58.0, "pathway": "C3", "fire": "annual_therophyte", "dom": "selective_breeding_crop", "chl": 51.0, "grazers": ["gallus-gallus-domesticus", "ovis-aries"]},
    "solanum-lycopersicum": {"lma": 46.0, "ldmc": 160.0, "leaf_n": 36.0, "seed_mg": 2.90, "pathway": "C3", "fire": "frost_tender_cultivar", "dom": "selective_breeding_crop", "chl": 47.0, "grazers": []},
    "brassica-oleracea": {"lma": 78.0, "ldmc": 155.0, "leaf_n": 35.2, "seed_mg": 3.60, "pathway": "C3", "fire": "biennial_cultivar", "dom": "selective_breeding_crop", "chl": 46.0, "grazers": ["gallus-gallus-domesticus", "ovis-aries"]},
    "daucus-carota": {"lma": 52.0, "ldmc": 185.0, "leaf_n": 29.0, "seed_mg": 1.20, "pathway": "C3", "fire": "biennial_taproot_cultivar", "dom": "selective_breeding_crop", "chl": 44.0, "grazers": ["ovis-aries", "gallus-gallus-domesticus"]},
    "phragmites-australis": {"lma": 108.0, "ldmc": 390.0, "leaf_n": 26.4, "seed_mg": 0.18, "pathway": "C3", "fire": "aquatic_rhizome_resprouter", "dom": "wild_indigenous", "chl": 48.0, "grazers": ["wallabia-bicolor"]},
}

EXTRA_SPECIES = [
    {"slug": "themeda-triandra", "query_name": "Themeda triandra", "common": "Kangaroo Grass", "group": "grass", "origin": "native",
     "archetype": "tussock", "site": [-35.28, 149.08, 585.0], "country": ["Ngunnawal & Ngambri Country (ACT/NSW)"],
     "habitat": "Temperate native grasslands and grassy box-gum woodlands",
     "morph": {"leaf_len": 0.36, "culm_len": 0.85, "blade_w": 0.004, "n_blades": 38, "n_culms": 7, "root_depth": 0.55, "inflo": "awned_panicle", "awn_len": 0.055, "sway_hz": 1.55,
               "c_leaf": [0.46, 0.44, 0.22], "c_dry": [0.68, 0.36, 0.18], "c_culm": [0.62, 0.38, 0.20], "c_spikelet": [0.58, 0.28, 0.14]}},
    {"slug": "poa-labillardierei", "query_name": "Poa labillardierei", "common": "Common Tussock-grass", "group": "grass", "origin": "native",
     "archetype": "tussock", "site": [-35.35, 148.95, 610.0], "country": ["Ngunnawal Country (Cotter River, ACT)"],
     "habitat": "Moist alluvial flats, riverbanks and open montane woodland",
     "morph": {"leaf_len": 0.65, "culm_len": 1.05, "blade_w": 0.0032, "n_blades": 42, "n_culms": 7, "root_depth": 0.65, "inflo": "panicle_fluffy", "sway_hz": 1.35,
               "c_leaf": [0.26, 0.46, 0.32], "c_dry": [0.62, 0.58, 0.42], "c_culm": [0.48, 0.54, 0.36], "c_spikelet": [0.68, 0.66, 0.52]}},
    {"slug": "lomandra-longifolia", "query_name": "Lomandra longifolia", "common": "Spiny-headed Mat-rush", "group": "rush", "origin": "native",
     "archetype": "tussock", "site": [-35.32, 149.02, 560.0], "country": ["Ngunnawal & Yuin Country (ACT/NSW)"],
     "habitat": "Riparian banks, dry sclerophyll forest and sandstone gullies; traditional fibre & seed food plant",
     "morph": {"leaf_len": 0.78, "culm_len": 0.62, "blade_w": 0.009, "n_blades": 34, "n_culms": 5, "root_depth": 0.70, "inflo": "spike_distichous", "sway_hz": 1.25,
               "c_leaf": [0.22, 0.46, 0.20], "c_dry": [0.58, 0.50, 0.32], "c_culm": [0.44, 0.48, 0.26], "c_spikelet": [0.76, 0.68, 0.42]}},
    {"slug": "anigozanthos-manglesii", "query_name": "Anigozanthos manglesii", "common": "Red and Green Kangaroo Paw", "group": "flower", "origin": "native",
     "archetype": "kangaroopaw", "site": [-31.96, 115.84, 45.0], "country": ["Whadjuk Noongar Country (Swan Coastal Plain, WA)"],
     "habitat": "Sandplain banksia-jarrah woodland and kwongan heath",
     "morph": {"leaf_len": 0.38, "scape_len": 0.88, "n_leaves": 14, "n_scapes": 3, "root_depth": 0.35, "sway_hz": 1.45,
               "c_leaf": [0.24, 0.48, 0.22], "c_stem": [0.78, 0.14, 0.14], "c_flower": [0.16, 0.68, 0.28]}},
    {"slug": "camelina-sativa", "query_name": "Camelina sativa", "common": "Gold-of-Pleasure (Camelina)", "group": "crop", "origin": "cultivated",
     "archetype": "camelina", "site": [-35.28, 149.12, 580.0], "country": ["Ngunnawal Country (Community Agroecology Plot)"],
     "habitat": "Low-input dryland oilseed rotation and pollinator cover crop",
     "morph": {"leaf_len": 0.08, "stem_len": 0.68, "n_stems": 3, "root_depth": 0.45, "sway_hz": 1.75,
               "c_leaf": [0.28, 0.48, 0.22], "c_stem": [0.46, 0.54, 0.28], "c_flower": [0.96, 0.82, 0.18], "c_pod": [0.76, 0.68, 0.36]}},
    {"slug": "helianthus-annuus", "query_name": "Helianthus annuus", "common": "Common Sunflower", "group": "crop", "origin": "cultivated",
     "archetype": "sunflower", "site": [-35.28, 149.12, 580.0], "country": ["Ngunnawal Country (Phytoremediation Bed)"],
     "habitat": "Soil heavy-metal phytoremediation, pollinator forage and oilseed crop",
     "morph": {"leaf_len": 0.24, "stem_len": 1.65, "head_r": 0.14, "root_depth": 0.75, "sway_hz": 0.95,
               "c_leaf": [0.22, 0.46, 0.16], "c_stem": [0.34, 0.50, 0.20], "c_flower": [0.98, 0.78, 0.06], "c_disc": [0.24, 0.16, 0.08]}},
    {"slug": "solanum-lycopersicum", "query_name": "Solanum lycopersicum", "common": "Garden Tomato", "group": "crop", "origin": "cultivated",
     "archetype": "tomato", "site": [-35.28, 149.12, 580.0], "country": ["Ngunnawal Country (Trellis Market Bed)"],
     "habitat": "Irrigated community trellis bed; indeterminate fruiting cultivar",
     "morph": {"leaf_len": 0.22, "stem_len": 1.35, "root_depth": 0.42, "sway_hz": 1.20,
               "c_leaf": [0.20, 0.44, 0.16], "c_stem": [0.30, 0.48, 0.20], "c_flower": [0.96, 0.86, 0.14], "c_fruit": [0.84, 0.16, 0.10]}},
    {"slug": "brassica-oleracea", "query_name": "Brassica oleracea", "common": "Head Cabbage", "group": "crop", "origin": "cultivated",
     "archetype": "cabbage", "site": [-35.28, 149.12, 580.0], "country": ["Ngunnawal Country (Market Garden Bed)"],
     "habitat": "Raised organic market-garden bed; biennial leafy brassica cultivar",
     "morph": {"leaf_len": 0.22, "head_r": 0.11, "root_depth": 0.32, "sway_hz": 2.40,
               "c_leaf": [0.26, 0.50, 0.34], "c_head": [0.48, 0.68, 0.42], "c_stem": [0.56, 0.64, 0.48], "c_flower": [0.94, 0.86, 0.22]}},
    {"slug": "daucus-carota", "query_name": "Daucus carota", "common": "Cultivated Carrot", "group": "crop", "origin": "cultivated",
     "archetype": "carrot", "site": [-35.28, 149.12, 580.0], "country": ["Ngunnawal Country (Deep Loam Root Bed)"],
     "habitat": "Deep friable loam vegetable bed; storage taproot & pollinator umbel",
     "morph": {"leaf_len": 0.28, "scape_len": 0.48, "root_depth": 0.26, "sway_hz": 2.15,
               "c_leaf": [0.24, 0.48, 0.18], "c_root": [0.92, 0.42, 0.10], "c_stem": [0.36, 0.52, 0.24], "c_flower": [0.96, 0.96, 0.92]}},
    {"slug": "phragmites-australis", "query_name": "Phragmites australis", "common": "Common Reed", "group": "macrophyte", "origin": "native",
     "archetype": "reed", "site": [-35.30, 149.06, 550.0], "country": ["Ngunnawal Country (Constructed & Riparian Wetlands)"],
     "habitat": "Riparian margins, natural swimming pools and greywater reed-bed wetlands",
     "morph": {"leaf_len": 0.42, "culm_len": 2.10, "blade_w": 0.022, "n_culms": 7, "root_depth": 0.55, "sway_hz": 0.85,
               "c_leaf": [0.26, 0.50, 0.24], "c_culm": [0.58, 0.54, 0.34], "c_spikelet": [0.58, 0.46, 0.52]}},
]


def arch_kangaroopaw(v, sp, rng):
    m = sp["morph"]
    gc.emit_crown(v, 0.018, y0=-0.03, y1=0.012)
    gc.emit_roots(v, rng, "fibrous", m["root_depth"], 0.018, n=14)
    for i in range(m["n_leaves"]):
        az = (i % 2) * math.pi + rng.uniform(-0.35, 0.35) + (i // 2) * 0.18
        pts = gc.grow((math.cos(az) * 0.008, 0.008, math.sin(az) * 0.008), az, m["leaf_len"] * rng.uniform(0.75, 1.15), 7, rng.uniform(0.12, 0.48), 0.35, rng=rng)
        w = lambda t: 0.008 * (1.0 - 0.75 * t ** 1.4) + 0.0005
        v.part(f"fan_leaf_{i}", v.loft(f"fan_leaf_{i}", gc.blade(pts, w, 0.0012, fold=0.15)), "PO:0025034", gc.col(m["c_leaf"], 0.03, rng), 0.55, "crown")
    paw_tips = []
    for si in range(m["n_scapes"]):
        az = si * 2.1 + 0.3
        pts = gc.grow((0, 0.01, 0), az, m["scape_len"] * rng.uniform(0.88, 1.08), 9, 0.08, 0.14, rng=rng)
        v.part(f"velvet_scape_{si}", v.loft(f"velvet_scape_{si}", gc.tube(pts, 0.0045, 0.0028, 7)), "PO:0025022", m["c_stem"], 0.82, "crown")
        for k in range(5):
            base = gc.add(pts[-1], gc.mul(gc.sub(pts[-3], pts[-1]), k * 0.28))
            paz = az + (k - 2) * 0.32
            p_pts = gc.grow(base, paz, 0.075, 5, 0.85, -0.35)
            v.part(f"paw_ovary_{si}_{k}", v.loft(f"paw_ovary_{si}_{k}", gc.tube(p_pts[:3], 0.0048, 0.0042, 7)), "PO:0009062", m["c_stem"], 0.85, f"velvet_scape_{si}")
            v.part(f"paw_perianth_{si}_{k}", v.loft(f"paw_perianth_{si}_{k}", gc.tube(p_pts[2:], 0.0044, 0.0022, 7)), "PO:0009033", m["c_flower"], 0.78, f"velvet_scape_{si}")
            paw_tips.append(p_pts[-1])


def arch_camelina(v, sp, rng):
    m = sp["morph"]
    gc.emit_crown(v, 0.010, y0=-0.02, y1=0.008)
    gc.emit_roots(v, rng, "taproot", m["root_depth"], 0.010, n=10)
    pods, fls = [], []
    for si in range(m["n_stems"]):
        az = si * 2.1 + 0.2
        pts = gc.grow((0, 0.005, 0), az, m["stem_len"] * rng.uniform(0.88, 1.08), 9, 0.06, 0.05, rng=rng)
        v.part(f"stem_{si}", v.loft(f"stem_{si}", gc.tube(pts, 0.0032, 0.0014, 6)), "PO:0009047", m["c_stem"], 0.6, "crown")
        for j in range(1, 6):
            laz = az + j * 2.39996
            lp = gc.grow(pts[j], laz, m["leaf_len"] * (1.1 - 0.12 * j), 4, 0.95, 0.2)
            w = lambda t: 0.009 * math.sin(math.pi * min(1.0, t ** 0.65)) + 0.0004
            v.part(f"cauline_leaf_{si}_{j}", v.loft(f"cauline_leaf_{si}_{j}", gc.blade(lp, w, 0.0005)), "PO:0025034", gc.col(m["c_leaf"], 0.03, rng), 0.55, f"stem_{si}")
        for b in range(3):
            baz = az + b * 2.1 + 0.5
            br = gc.grow(pts[5 + b], baz, 0.18, 5, 0.42, -0.15, rng=rng)
            v.part(f"raceme_{si}_{b}", v.loft(f"raceme_{si}_{b}", gc.tube(br, 0.0014, 0.0007, 5)), "PO:0009049", m["c_stem"], 0.6, f"stem_{si}")
            for q in br[1:-1]:
                pods.append(gc.add(q, (rng.uniform(-0.008, 0.008), 0.006, rng.uniform(-0.008, 0.008))))
            fls.append(br[-1])
    pod_p = v.revolve("silicle_proto", [(0.0, 0.0), (0.0018, 0.0015), (0.0034, 0.0048), (0.0022, 0.0075), (0.0, 0.0082)], 10)
    v.part("silicle_pods", v.instance("silicle_pods", pod_p, pods), "PO:0009001", m["c_pod"], 0.65, "crown")
    fl_p = v.revolve("floret_proto", [(0.0, 0.0), (0.0025, 0.002), (0.0032, 0.004), (0.0, 0.0042)], 10)
    v.part("apical_flowers", v.instance("apical_flowers", fl_p, fls), "PO:0009046", m["c_flower"], 0.55, "crown")


def arch_sunflower(v, sp, rng):
    m = sp["morph"]
    gc.emit_crown(v, 0.028, y0=-0.04, y1=0.02)
    gc.emit_roots(v, rng, "taproot", m["root_depth"], 0.026, n=14)
    pts = gc.grow((0, 0.01, 0), 0.2, m["stem_len"], 11, 0.03, 0.08, rng=rng)
    v.part("stalk", v.loft("stalk", gc.tube(pts, 0.016, 0.009, 8)), "PO:0009047", m["c_stem"], 0.72, "crown")
    for j in range(1, 9):
        az = j * 2.39996
        pet = gc.grow(pts[j], az, 0.09, 3, 1.05, 0.2)
        v.part(f"petiole_{j}", v.loft(f"petiole_{j}", gc.tube(pet, 0.0035, 0.0022, 5)), "PO:0020038", m["c_stem"], 0.65, "stalk")
        lp = gc.grow(pet[-1], az, m["leaf_len"] * (1.05 - 0.05 * j), 6, 1.18, 0.35)
        w = lambda t: 0.085 * math.sin(math.pi * min(1.0, t ** 0.55)) * (1.0 - 0.15 * t) + 0.001
        v.part(f"cordate_leaf_{j}", v.loft(f"cordate_leaf_{j}", gc.blade(lp, w, 0.0012, fold=0.14)), "PO:0025034", gc.col(m["c_leaf"], 0.03, rng), 0.62, f"petiole_{j}")
    tip = pts[-1]
    r = m["head_r"]
    inv = v.revolve("sun_involucre", [(0.0, -0.02), (0.65 * r, -0.01), (0.95 * r, 0.015), (0.0, 0.02)], 18)
    v.part("involucre", v.instance("involucre_i", inv, [tip]), "PO:0009034", m["c_leaf"], 0.65, "stalk")
    disc = v.revolve("sun_disc", [(0.0, 0.015), (0.72 * r, 0.022), (0.68 * r, 0.038), (0.0, 0.042)], 20)
    v.part("achene_disc", v.instance("achene_disc_i", disc, [tip]), "PO:0009049", m["c_disc"], 0.80, "stalk")
    gc.ray_set(v, rng, "ray_floret", 0.025, 0.68 * r, 24, 0.65 * r, 0.12 * r, 1.48, m["c_flower"], "PO:0009049", [tip], [1.0], "stalk", curl=0.18, thick=0.0008)


def arch_tomato(v, sp, rng):
    m = sp["morph"]
    gc.emit_crown(v, 0.016, y0=-0.03, y1=0.015)
    gc.emit_roots(v, rng, "fibrous", m["root_depth"], 0.016, n=14)
    pts = gc.grow((0, 0.01, 0), 0.4, m["stem_len"], 12, 0.08, 0.04, wobble=0.18, rng=rng)
    v.part("main_vine", v.loft("main_vine", gc.tube(pts, 0.0085, 0.0042, 7)), "PO:0009047", m["c_stem"], 0.65, "crown")
    ripe_pts, green_pts, fl_pts = [], [], []
    for j in range(1, 11):
        az = j * 2.39996
        rachis = gc.grow(pts[j], az, m["leaf_len"], 6, 1.15, 0.35, rng=rng)
        v.part(f"rachis_{j}", v.loft(f"rachis_{j}", gc.tube(rachis, 0.0024, 0.0010, 5)), "PO:0020040", m["c_stem"], 0.6, "main_vine")
        for k in range(1, 5):
            for side in (-1, 1):
                laz = az + side * 1.35
                lf = gc.grow(rachis[k], laz, 0.055 * (1.1 - 0.12 * k), 4, 1.35, 0.2)
                w = lambda t: 0.016 * math.sin(math.pi * min(1.0, t ** 0.6)) + 0.0005
                v.part(f"leaflet_{j}_{k}_{1 if side>0 else 0}", v.loft(f"leaflet_{j}_{k}_{1 if side>0 else 0}", gc.blade(lf, w, 0.0006)), "PO:0020049", gc.col(m["c_leaf"], 0.03, rng), 0.55, f"rachis_{j}")
        if j in (3, 5, 7, 9):
            taz = az + 1.57
            truss = gc.grow(pts[j], taz, 0.11, 4, 1.25, 0.55)
            v.part(f"truss_{j}", v.loft(f"truss_{j}", gc.tube(truss, 0.0020, 0.0012, 5)), "PO:0009049", m["c_stem"], 0.6, "main_vine")
            for q in truss[1:]:
                if j <= 5:
                    ripe_pts.append(gc.add(q, (0.0, -0.022, 0.0)))
                elif j == 7:
                    green_pts.append(gc.add(q, (0.0, -0.018, 0.0)))
                else:
                    fl_pts.append(q)
    berry = v.revolve("tomato_berry", [(0.0, -0.022), (0.018, -0.018), (0.026, -0.004), (0.025, 0.012), (0.014, 0.021), (0.0, 0.019)], 16)
    v.part("ripe_fruits", v.instance("ripe_fruits_i", berry, ripe_pts), "PO:0009001", m["c_fruit"], 0.28, "main_vine")
    gberry = v.revolve("green_berry", [(0.0, -0.016), (0.016, -0.008), (0.018, 0.006), (0.0, 0.015)], 14)
    v.part("unripe_fruits", v.instance("unripe_fruits_i", gberry, green_pts), "PO:0009001", [0.38, 0.64, 0.22], 0.35, "main_vine")
    fl = v.revolve("tomato_flower", [(0.0, 0.0), (0.006, 0.003), (0.008, 0.006), (0.0, 0.005)], 10)
    v.part("cyme_flowers", v.instance("cyme_flowers_i", fl, fl_pts), "PO:0009046", m["c_flower"], 0.55, "main_vine")


def arch_cabbage(v, sp, rng):
    m = sp["morph"]
    gc.emit_crown(v, 0.022, y0=-0.03, y1=0.03, c=m["c_stem"])
    gc.emit_roots(v, rng, "taproot", m["root_depth"], 0.020, n=12)
    r = m["head_r"]
    head = v.revolve("cabbage_head_core", [(0.0, 0.02), (0.65 * r, 0.03), (0.98 * r, 0.09), (0.92 * r, 0.16), (0.55 * r, 0.21), (0.0, 0.22)], 20)
    head = v.field("cabbage_head_ribbed", head, 0.004, 9.0)
    v.part("apical_head", v.instance("apical_head_i", head, [(0.0, 0.0, 0.0)]), "PO:0000055", m["c_head"], 0.48, "crown")
    for i in range(12):
        az = i * 2.39996
        tilt = 0.85 + 0.45 * (i / 12.0)
        pts = gc.grow((math.cos(az) * 0.025, 0.025, math.sin(az) * 0.025), az, m["leaf_len"] * rng.uniform(0.88, 1.12), 6, tilt, 0.25, rng=rng)
        w = lambda t: 0.095 * math.sin(math.pi * min(1.0, 0.18 + 0.82 * t)) + 0.002
        v.part(f"wrapper_leaf_{i}", v.loft(f"wrapper_leaf_{i}", gc.blade(pts, w, 0.0018, fold=0.22)), "PO:0025034", gc.col(m["c_leaf"], 0.03, rng), 0.45, "crown")


def arch_carrot(v, sp, rng):
    m = sp["morph"]
    tap_prof = [(0.0, -m["root_depth"]), (0.004, -m["root_depth"] * 0.85), (0.012, -m["root_depth"] * 0.55), (0.020, -m["root_depth"] * 0.22), (0.022, -0.015), (0.014, 0.006), (0.0, 0.008)]
    tap = v.revolve("carrot_taproot", tap_prof, 18)
    v.part("crown", v.instance("carrot_taproot_i", tap, [(0.0, 0.0, 0.0)]), "PO:0020127", m["c_root"], 0.62)
    gc.emit_roots(v, rng, "fibrous", m["root_depth"] * 0.85, 0.014, n=10, root_col=(0.86, 0.52, 0.22))
    for i in range(10):
        az = i * 2.39996
        rach = gc.grow((math.cos(az) * 0.006, 0.008, math.sin(az) * 0.006), az, m["leaf_len"] * rng.uniform(0.8, 1.15), 6, rng.uniform(0.25, 0.75), 0.35, rng=rng)
        v.part(f"petiole_{i}", v.loft(f"petiole_{i}", gc.tube(rach, 0.0022, 0.0009, 5)), "PO:0020038", m["c_stem"], 0.55, "crown")
        for k in range(2, 6):
            for side in (-1, 1):
                laz = az + side * 1.15
                pinna = gc.grow(rach[k], laz, 0.045 * (1.15 - 0.12 * k), 3, 1.1, 0.2)
                w = lambda t: 0.008 * math.sin(math.pi * min(1.0, t ** 0.6)) + 0.0004
                v.part(f"pinna_{i}_{k}_{1 if side>0 else 0}", v.loft(f"pinna_{i}_{k}_{1 if side>0 else 0}", gc.blade(pinna, w, 0.0004)), "PO:0020049", gc.col(m["c_leaf"], 0.03, rng), 0.55, f"petiole_{i}")
    umbel_pts = []
    sc = gc.grow((0, 0.008, 0), 0.5, m["scape_len"], 7, 0.06, 0.04, rng=rng)
    v.part("umbel_scape", v.loft("umbel_scape", gc.tube(sc, 0.0026, 0.0015, 6)), "PO:0025022", m["c_stem"], 0.55, "crown")
    for r_i in range(12):
        raz = 2 * math.pi * r_i / 12
        ray = gc.grow(sc[-1], raz, 0.045, 3, 0.95, -0.25)
        v.part(f"umbel_ray_{r_i}", v.loft(f"umbel_ray_{r_i}", gc.tube(ray, 0.0008, 0.0005, 5)), "PO:0009053", m["c_stem"], 0.55, "umbel_scape")
        umbel_pts.append(ray[-1])
    fl = v.revolve("umbellet_proto", [(0.0, 0.0), (0.008, 0.002), (0.011, 0.006), (0.0, 0.008)], 12)
    v.part("compound_umbel", v.instance("compound_umbel_i", fl, umbel_pts), "PO:0009049", m["c_flower"], 0.65, "umbel_scape")


def arch_reed(v, sp, rng):
    m = sp["morph"]
    gc.emit_crown(v, 0.045, y0=-0.06, y1=0.02, c=(0.38, 0.30, 0.20))
    gc.emit_roots(v, rng, "fibrous", m["root_depth"], 0.045, n=16)
    plume_pts, plume_sc = [], []
    for ci in range(m["n_culms"]):
        az = ci * 2.39996 + rng.uniform(-0.2, 0.2)
        r_off = 0.03 * math.sqrt(ci + 0.5)
        base = (math.cos(az) * r_off, 0.0, math.sin(az) * r_off)
        L = m["culm_len"] * rng.uniform(0.84, 1.08)
        pts = gc.grow(base, az, L, 10, rng.uniform(0.02, 0.12), 0.14, rng=rng)
        v.part(f"culm_{ci}", v.loft(f"culm_{ci}", gc.tube(pts, 0.0075, 0.0032, 7)), "PO:0009047", m["c_culm"], 0.55, "crown")
        for j in range(2, 8):
            laz = az + (math.pi if j % 2 else 0.0) + rng.uniform(-0.25, 0.25)
            lp = gc.grow(pts[j], laz, m["leaf_len"] * (1.1 - 0.08 * j), 6, 1.05, 0.55, rng=rng)
            w = lambda t, bw=m["blade_w"]: bw * math.sin(math.pi * min(1.0, 0.15 + 0.85 * t)) * (1.0 - 0.5 * t) + 0.0006
            v.part(f"cauline_blade_{ci}_{j}", v.loft(f"cauline_blade_{ci}_{j}", gc.blade(lp, w, 0.0008, fold=0.18)), "PO:0025034", gc.col(m["c_leaf"], 0.03, rng), 0.52, f"culm_{ci}")
        for k in range(6):
            p = gc.add(pts[-1], gc.mul(gc.sub(pts[-2], pts[-1]), k * 0.42))
            plume_pts.append(gc.add(p, (rng.uniform(-0.02, 0.02), rng.uniform(-0.01, 0.02), rng.uniform(-0.02, 0.02))))
            plume_sc.append(rng.uniform(0.85, 1.25))
    plume = v.revolve("reed_plume_proto", [(0.0, -0.01), (0.018, 0.02), (0.032, 0.08), (0.022, 0.16), (0.008, 0.22), (0.0, 0.24)], 12)
    plume = v.field("reed_plume_silky", plume, 0.0035, 18.0)
    v.part("plumose_panicles", v.instance("plumose_panicles_i", plume, plume_pts, plume_sc), "PO:0009049", m["c_spikelet"], 0.82, "crown")


gc.ARCH.update({
    "kangaroopaw": arch_kangaroopaw,
    "camelina": arch_camelina,
    "sunflower": arch_sunflower,
    "tomato": arch_tomato,
    "cabbage": arch_cabbage,
    "carrot": arch_carrot,
    "reed": arch_reed,
})


def load_bio_source(slug: str) -> dict:
    p = PIPE / "sources" / f"{slug}.json"
    return json.loads(p.read_text(encoding="utf-8")) if p.exists() else {}


def build_and_seal_species(sp: dict):
    slug = sp["slug"]
    us = slug.replace("-", "_")
    repo = ECO / slug
    iri = f"https://ecopunk.org/entity/taxa/{slug}"
    tr = TRAITS[slug]
    src = load_bio_source(slug)
    sm = src.get("summary", {})
    m = sp["morph"]
    lat, lon, elev = sp["site"]

    sci_full = sm.get("gbif_scientific_name") or (sp["query_name"] + (" " + sm.get("ala_authorship", "")).rstrip())
    family = sm.get("family") or "Plantae"
    order_name = sm.get("order") or "Angiospermae"
    apc_url = sm.get("apc_taxon_concept") or f"https://bie.ala.org.au/search?q={sp['query_name'].replace(' ', '+')}"
    gbif_key = sm.get("gbif_usage_key") or 0
    ala_occ = sm.get("ala_total_occurrences") or 0

    for sub_ in ("source", "ontology", ".synth", "dossier", "previews"):
        (repo / sub_).mkdir(parents=True, exist_ok=True)
    stage = repo / ".synth" / "stage"
    if stage.exists():
        shutil.rmtree(stage)
    stage.mkdir(parents=True, exist_ok=True)

    h_est = max(m.get("culm_len", 0), m.get("scape_len", 0), m.get("stem_len", 0), m.get("peduncle_len", 0) + 0.08, m.get("head_r", 0) * 2.2, 0.14)
    w_est = max(m.get("leaf_len", 0.18) * 1.8, m.get("stolon_len", 0.15) * 1.8, m.get("head_r", 0.05) * 2.5, 0.18)
    r_est = m.get("root_depth", 0.30)
    mass_est = round(max(0.12, h_est * w_est * 1.8), 3)

    # 1. Generate parametric botanical geometry via gc.Vibe
    rng = random.Random(int(hashlib.sha256(slug.encode()).hexdigest()[:12], 16))
    v = gc.Vibe(slug)
    v.lines.append(
        f'requires [capability("capability.invoke")];\n\n'
        f'// {sci_full} ({sp["common"]}) — Holographic 10D v2 + SKL2 Root/Shoot Rig + SSM1/EONT + GTOP\n'
    )
    gc.ARCH[sp["archetype"]](v, sp, rng)

    parts_vibe = []
    for key, mesh, po, c, rough, parent in v.parts:
        par = f', parent: "{parent}"' if parent and key != parent else ""
        parts_vibe.append(
            f'        {{ key: "{key}"{par}, mesh: {mesh}, semantic_id: "{po}#{key}", '
            f'color: [{c[0]:.3f}, {c[1]:.3f}, {c[2]:.3f}, 1.0], roughness: {rough:.2f}, metallic: 0.0, shading: "smooth" }}'
        )

    seed = int(hashlib.sha256(slug.encode()).hexdigest()[:6], 16) % 99991
    tint = m["c_leaf"]
    env_max_xy = round(max(w_est * 3.5, 1.5), 2)
    env_max_h = round(max((h_est + r_est) * 3.0, 2.5), 2)
    env_min_m = round(max(0.02, mass_est * 0.25), 3)
    env_max_m = round(max(5.0, mass_est * 4.0), 2)

    tail_vibe = f"""
let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {{
    title: "{sci_full} ({sp['common']})",
    parts: [
{(',' + chr(10)).join(parts_vibe)}
    ]
}});

let frame_mesh = capability.invoke("hypermedia.manifold.simplify", {{
    mesh: assembly.mesh, mode: "decimate", target_triangles: 3200, max_error: 0.008
}});
let unwrapped = capability.invoke("hypermedia.surface.unwrap_slim", {{
    mesh: frame_mesh, iterations: 4
}});
let mikkt = capability.invoke("hypermedia.surface.compute_mikktspace", {{
    mesh: frame_mesh, uvs: unwrapped.uvs
}});
let surface_maps = capability.invoke("hypermedia.surface.synthesize_maps", {{
    side: 256, seed: {seed}, tint: [{tint[0]:.3f}, {tint[1]:.3f}, {tint[2]:.3f}], contrast: 0.30, relief: 0.005,
    bands: [22, 3], band_strength: 0.44, roughness: 0.58, metallic: 0.0
}});
let surface_pbr_set = capability.invoke("hypermedia.surface.pack_pbr_set", {{
    colour: surface_maps.colour, normal: surface_maps.normal, orm: surface_maps.orm
}});
let bsdf = capability.invoke("hypermedia.surface.compile_bsdf_graph", {{
    closure: "principled_v2", base_color: [{tint[0]:.3f}, {tint[1]:.3f}, {tint[2]:.3f}],
    roughness: 0.58, metallic: 0.0, ior: 1.5, coat_weight: 0.0, thin_film_nm: 0.0
}});

let pbr_base = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{
    mesh: frame_mesh,
    source_10d: unwrapped.container_10d,
    tangents: mikkt.tangents,
    bsdf_graph: bsdf.bsdf_json,
    colour_map: surface_pbr_set.colour,
    normal_map: surface_pbr_set.normal,
    orm_map: surface_pbr_set.orm,
    albedo: surface_maps.colour,
    entity_iri: "{iri}",
    topology: true,
    spatial_index: true
}});

// Subterranean SKL2 root-skeleton chain (constrained to soil horizon) + aerial shoot/inflorescence chain
let skl2 = capability.invoke("hypermedia.kinetics.compile_skl2_rig", {{
    source: pbr_base,
    joints: [
        {{ iri: "{iri}#joint_root_collar", swing_twist_rad: [0.08, 0.08, -0.05, 0.05], solver_regime: 0, bone_length_m: 0.05, segment_mass_kg: {round(mass_est * 0.25, 3)}, epistemic_tier: 2, confidence_q8: 230 }},
        {{ iri: "{iri}#joint_root_mid", parent: 0, swing_twist_rad: [0.35, 0.35, -0.15, 0.15], solver_regime: 1, bone_length_m: {round(r_est * 0.5, 3)}, segment_mass_kg: {round(mass_est * 0.15, 3)}, epistemic_tier: 2, confidence_q8: 220 }},
        {{ iri: "{iri}#joint_root_tip", parent: 1, swing_twist_rad: [0.45, 0.45, -0.20, 0.20], solver_regime: 1, bone_length_m: {round(r_est * 0.5, 3)}, segment_mass_kg: {round(mass_est * 0.10, 3)}, epistemic_tier: 2, confidence_q8: 215 }},
        {{ iri: "{iri}#joint_lateral_root_e", parent: 0, swing_twist_rad: [0.42, 0.42, -0.20, 0.20], solver_regime: 1, bone_length_m: {round(r_est * 0.55, 3)}, segment_mass_kg: {round(mass_est * 0.08, 3)}, epistemic_tier: 2, confidence_q8: 215 }},
        {{ iri: "{iri}#joint_lateral_root_w", parent: 0, swing_twist_rad: [0.42, 0.42, -0.20, 0.20], solver_regime: 1, bone_length_m: {round(r_est * 0.55, 3)}, segment_mass_kg: {round(mass_est * 0.08, 3)}, epistemic_tier: 2, confidence_q8: 215 }},
        {{ iri: "{iri}#joint_shoot_mid", parent: 0, swing_twist_rad: [0.58, 0.58, -0.28, 0.28], solver_regime: 1, bone_length_m: {round(h_est * 0.55, 3)}, segment_mass_kg: {round(mass_est * 0.22, 3)}, epistemic_tier: 2, confidence_q8: 230 }},
        {{ iri: "{iri}#joint_canopy_apex", parent: 5, swing_twist_rad: [0.78, 0.78, -0.35, 0.35], solver_regime: 1, bone_length_m: {round(h_est * 0.45, 3)}, segment_mass_kg: {round(mass_est * 0.12, 3)}, epistemic_tier: 2, confidence_q8: 225 }}
    ]
}});

let rig_binds = [
    {{ iri: "{iri}#joint_root_collar", world_position_m: [0.0, 0.0, 0.0], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},
    {{ iri: "{iri}#joint_root_mid", world_position_m: [0.0, {round(-r_est * 0.48, 3)}, 0.0], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},
    {{ iri: "{iri}#joint_root_tip", world_position_m: [0.0, {round(-r_est * 0.95, 3)}, 0.0], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},
    {{ iri: "{iri}#joint_lateral_root_e", world_position_m: [{round(w_est * 0.28, 3)}, {round(-r_est * 0.42, 3)}, 0.0], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},
    {{ iri: "{iri}#joint_lateral_root_w", world_position_m: [{round(-w_est * 0.28, 3)}, {round(-r_est * 0.42, 3)}, 0.0], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},
    {{ iri: "{iri}#joint_shoot_mid", world_position_m: [0.0, {round(h_est * 0.50, 3)}, 0.0], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},
    {{ iri: "{iri}#joint_canopy_apex", world_position_m: [0.0, {round(h_est * 0.92, 3)}, 0.0], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }}
];

let base_skin = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {{
    source: skl2.container_10d,
    rig: skl2.rig,
    binds: rig_binds,
    method: "envelope",
    falloff_m: {round(max(0.12, (h_est + r_est) * 0.28), 3)},
    actor_group_iri: "{iri}#joint_root_collar",
    context_iri: "{iri}"
}});

let skinned = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {{
    source: skl2.container_10d,
    rig: skl2.rig,
    binds: rig_binds,
    method: "envelope",
    falloff_m: {round(max(0.12, (h_est + r_est) * 0.28), 3)},
    actor_group_iri: "{iri}#joint_root_collar",
    context_iri: "{iri}",
    morph_targets: [
        {{
            iri: "{iri}#morph_grazed_defoliation",
            deltas: [
                {{ vertex: 0, position_m: [0.0, {round(-0.18 * h_est, 4)}, 0.0] }},
                {{ vertex: 1, position_m: [0.008, {round(-0.15 * h_est, 4)}, 0.0] }}
            ]
        }},
        {{
            iri: "{iri}#morph_walkthrough_parting",
            deltas: [
                {{ vertex: 0, position_m: [{round(0.14 * w_est, 4)}, {round(-0.06 * h_est, 4)}, 0.0] }},
                {{ vertex: 2, position_m: [{round(-0.14 * w_est, 4)}, {round(-0.06 * h_est, 4)}, 0.0] }}
            ]
        }}
    ]
}});

let pheno_juvenile = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {{
    source: base_skin.mesh, steps: 4, step_s: 0.02, mass_kg: {round(mass_est * 0.85, 3)}, rest_height_m: {round(h_est, 3)}, pivot_m: [0.0, 0.0, 0.0],
    initial_spring_displacement_m: {round(-0.08 * h_est, 4)}, initial_spring_velocity_m_s: 0.0
}});
let pheno_vigorous = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {{
    source: base_skin.mesh, steps: 4, step_s: 0.02, mass_kg: {round(mass_est * 1.15, 3)}, rest_height_m: {round(h_est, 3)}, pivot_m: [0.0, 0.0, 0.0],
    initial_spring_displacement_m: {round(0.09 * h_est, 4)}, initial_spring_velocity_m_s: 0.0
}});

let eont_10d = capability.invoke("qualia.manifold.compile_ssm1_and_eont_affordances", {{
    source: skl2.container_10d,
    taxon_iri: "{iri}",
    envelope: {{ length_m: [0.02, {env_max_xy}], width_m: [0.02, {env_max_xy}], height_m: [0.04, {env_max_h}], mass_kg: [{env_min_m}, {env_max_m}] }},
    frame_mass_kg: {mass_est},
    phenotypes: [
        {{ mesh: base_skin.mesh, mass_kg: {mass_est} }},
        {{ mesh: pheno_juvenile.mesh, mass_kg: {round(mass_est * 0.85, 3)} }},
        {{ mesh: pheno_vigorous.mesh, mass_kg: {round(mass_est * 1.15, 3)} }}
    ],
    mode_count: 2,
    affordances: [
        {{ action_iri: "{iri}#act_walkthrough_part", anchor_joint_iri: "{iri}#joint_shoot_mid", capability_iri: "https://ecopunk.org/ontology/biosphere#WalkThroughParting", topic_iri: "https://ecopunk.org/topic/foliage_parted", category: "physical" }},
        {{ action_iri: "{iri}#act_herbivore_graze", anchor_joint_iri: "{iri}#joint_canopy_apex", capability_iri: "https://ecopunk.org/ontology/biosphere#HerbivoreGrazing", topic_iri: "https://ecopunk.org/topic/foliage_grazed", category: "biological" }},
        {{ action_iri: "{iri}#act_clamp_root_horizon", anchor_joint_iri: "{iri}#joint_root_tip", capability_iri: "https://ecopunk.org/ontology/biosphere#SubterraneanRootBoundaryIK", topic_iri: "https://ecopunk.org/topic/root_horizon_clamped", category: "sensing" }}
    ],
    developmental_keyframes: [
        {{ age_days: 10.0, stage: 0, crown_scale: 0.10, trunk_scale: 0.10, lai_multiplier: 0.06 }},
        {{ age_days: 45.0, stage: 1, crown_scale: 0.48, trunk_scale: 0.52, lai_multiplier: 0.45 }},
        {{ age_days: 160.0, stage: 2, crown_scale: 1.00, trunk_scale: 1.00, lai_multiplier: 1.00 }},
        {{ age_days: 540.0, stage: 3, crown_scale: 1.06, trunk_scale: 1.04, lai_multiplier: 0.58 }},
        {{ age_days: 900.0, stage: 4, crown_scale: 0.82, trunk_scale: 0.90, lai_multiplier: 0.05 }}
    ]
}});

let gtop_res = capability.invoke("qualia.topology.harbour_gtop_geometry_graphs", {{
    source: base_skin.mesh,
    geometry_iri: "{iri}#gtop",
    metric_regime: "Euclidean",
    graphs: [
        {{
            graph_iri: "{iri}#rhizosphere_and_canopy_boundary",
            role: "SemanticOverlay",
            morphology: "DirectedMultigraph",
            anchors: [
                {{ domain: "Vertex", cell_index: 0 }},
                {{ domain: "Vertex", cell_index: 1 }},
                {{ domain: "Vertex", cell_index: 2 }}
            ],
            edges: []
        }}
    ]
}});

let lod1_mesh = capability.invoke("hypermedia.manifold.simplify", {{ mesh: frame_mesh, mode: "decimate", target_triangles: 800, max_error: 0.025 }});
let lod2_mesh = capability.invoke("hypermedia.manifold.simplify", {{ mesh: frame_mesh, mode: "decimate", target_triangles: 180, max_error: 0.065 }});
let lod1_10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{ mesh: lod1_mesh, albedo: surface_maps.colour, entity_iri: "{iri}#lod1", topology: true, spatial_index: true }});
let lod2_10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{ mesh: lod2_mesh, albedo: surface_maps.colour, entity_iri: "{iri}#lod2", topology: true, spatial_index: true }});

let substrate_m64 = capability.invoke("hypermedia.geodesy.compile_m64", {{
    origin_lat_lon: [{lat}, {lon}], base_elevation_m: {elev}, grid_side: 16, record_mode: "strata",
    strokes: [
        {{ op: "raise", x: 8.0, y: 8.0, radius: 4.5, strength: 0.14, falloff: "gaussian" }},
        {{ op: "smooth", x: 8.0, y: 8.0, radius: 7.0, strength: 0.28, falloff: "gaussian" }}
    ]
}});

let prospect = capability.invoke("hypermedia.electromagnetics.synthesize_prospect_leaf_emf", {{
    chlorophyll_ug_cm2: {tr['chl']}, carotenoid_ug_cm2: {round(tr['chl'] * 0.22, 2)}, anthocyanin_ug_cm2: 1.8,
    water_ewt_g_cm2: 0.014, dry_matter_lma_g_cm2: {round(tr['lma'] * 0.0001, 5)}, mesophyll_n: 1.62,
    cuticle_ior: 1.48, cuticle_roughness: 0.34
}});
let field_emf = capability.invoke("hypermedia.electromagnetics.compile_emf", {{
    origin: [-0.6, -0.5, -0.6], voxel_size: 0.12, grid_dims: [3, 3, 3], epoch_s: 1732060800.0,
    sources: [
        {{ position: [0.0, {round(0.5 * h_est, 3)}, 0.0], e_amplitude: [2.2, 3.5, 1.4], wavelength_nm: 550.0, phase: 0.0, stokes: [0.16, 0.05, 0.0] }},
        {{ position: [0.0, {round(0.85 * h_est, 3)}, 0.0], e_amplitude: [3.4, 2.7, 1.5], wavelength_nm: 850.0, phase: 0.35, stokes: [0.25, 0.09, 0.0] }}
    ],
    dipoles: [
        {{ position: [0.0, {round(-0.45 * r_est, 3)}, 0.0], dipole_moment: [0.012, 0.024, -0.008], carrier_hz: 12.0, potential_v: -0.055, label: "rhizosphere_bioelectric_12hz" }}
    ],
    constitutive: {{ epsilon_r: 12.2, mu_r: 1.0, conductivity_s_per_m: 0.052, model: "prospect_leaf_rhizosphere_par_nir", label: "{sci_full} PROSPECT PAR/NIR & rhizosphere profile" }}
}});
let spectral_slice = capability.invoke("hypermedia.electromagnetics.render_spectral_slice", {{ emf: field_emf, axis: "z", slice_index: 1, width: 256, height: 256, exposure: 1.5 }});
let spectral_slice_png = capability.invoke("hypermedia.radiance.encode_rgba_png", {{ image: spectral_slice }});

let mut asset = {{ files: [
    {{ key: "{slug}.10d", resource: eont_10d.container_10d }},
    {{ key: "{slug}-pbr.10d", resource: eont_10d.container_10d }},
    {{ key: "{slug}-skinned.10d", resource: skinned.container_10d }},
    {{ key: "lods/lod0.10d", resource: skinned.container_10d }},
    {{ key: "lods/lod1.10d", resource: lod1_10d }},
    {{ key: "lods/lod2.10d", resource: lod2_10d }},
    {{ key: "{slug}-gtop.q42", resource: gtop_res.gtop }},
    {{ key: "{slug}-substrate.m64", resource: substrate_m64 }},
    {{ key: "{slug}-field.emf", resource: field_emf }},
    {{ key: "turnaround.png", resource: assembly.turntable_png }},
    {{ key: "blueprint.svg", resource: assembly.blueprint_svg }},
    {{ key: "spectral-slice.png", resource: spectral_slice_png }},
    {{ key: "foliage-albedo.png", resource: surface_pbr_set.colour }},
    {{ key: "foliage-normal.png", resource: surface_pbr_set.normal }},
    {{ key: "foliage-orm.png", resource: surface_pbr_set.orm }}
] }};
"""
    (repo / "source" / f"{slug}.vibe").write_text("".join(v.lines) + tail_vibe, encoding="utf-8")

    # 2. source/actuation.vibe (sloped-terrain root IK clamp, walkthrough parting, grazing & regrowth, tiny-LLM summary)
    actuation_vibe = f"""import "vibe:0.1/math" as math;
requires [capability("capability.invoke")];

// {sci_full} ({sp['common']}) — Sloped-Terrain Root IK, Walkthrough Parting, Grazing & Regrowth
pure fn clamp(x: f64, lo: f64, hi: f64) -> f64 {{
    if x < lo {{ return lo; }}
    if x > hi {{ return hi; }}
    return x;
}}

pure fn on_spawn(terrain_y_collar: f64, terrain_slope_x: f64, terrain_slope_z: f64, bedrock_depth_m: f64) {{
    let min_cover = 0.025;
    let target_depth = {r_est};
    let max_depth = clamp(bedrock_depth_m - 0.04, 0.08, target_depth * 1.25);
    let mid_y = terrain_y_collar - clamp(target_depth * 0.48, min_cover, max_depth * 0.6);
    let tip_y = terrain_y_collar - max_depth;
    let east_y = (terrain_y_collar + terrain_slope_x * {round(w_est * 0.28, 3)}) - clamp(target_depth * 0.42, min_cover, max_depth * 0.75);
    let west_y = (terrain_y_collar - terrain_slope_x * {round(w_est * 0.28, 3)}) - clamp(target_depth * 0.42, min_cover, max_depth * 0.75);
    return {{
        joint_root_collar_y: terrain_y_collar,
        joint_root_mid_y: mid_y,
        joint_root_tip_y: tip_y,
        joint_lateral_root_e_y: east_y,
        joint_lateral_root_w_y: west_y
    }};
}}

pure fn on_tick(wind_speed_ms: f64, time_s: f64, grazed_defoliation: f64, parting_impulse: f64, daily_gdd: f64, soil_moisture: f64) {{
    let two_pi = 6.283185307179586;
    let w = clamp(wind_speed_ms / 12.0, 0.0, 1.0);
    let f0 = {m['sway_hz']};
    let regrowth = clamp(daily_gdd * 0.0018 * soil_moisture, 0.0, 0.05);
    let next_grazed = clamp(grazed_defoliation - regrowth, 0.0, 1.0);
    let next_parting = clamp(parting_impulse * 0.86, 0.0, 1.0);
    return {{
        primary_sway_rad: w * 0.28 * math.sin(two_pi * f0 * time_s),
        tip_flutter_rad: w * 0.14 * math.sin(two_pi * (f0 * 2.9) * time_s + 0.5),
        morph_grazed_defoliation: next_grazed,
        morph_walkthrough_parting: next_parting
    }};
}}

pure fn on_trigger(event_kind: f64, intensity: f64, grazed_defoliation: f64) {{
    // event_kind: 1.0 = walkthrough_contact, 2.0 = herbivore_bite
    if event_kind > 1.5 {{
        return {{ morph_grazed_defoliation: clamp(grazed_defoliation + intensity * 0.35, 0.0, 1.0), morph_walkthrough_parting: 0.25 }};
    }}
    return {{ morph_grazed_defoliation: grazed_defoliation, morph_walkthrough_parting: clamp(intensity, 0.0, 1.0) }};
}}

pure fn summarize_observation(foliar_biomass: f64, soil_moisture: f64, lifecycle_stage: f64) {{
    return {{
        taxon_iri: "{iri}",
        domestication_status: "{tr['dom']}",
        foliar_biomass: foliar_biomass,
        soil_moisture: soil_moisture,
        lifecycle_stage: lifecycle_stage
    }};
}}

let sample_spawn = on_spawn(0.0, -0.12, 0.05, 0.85);
let sample_tick = on_tick(5.5, 1.2, 0.25, 0.40, 14.0, 0.65);
"""
    (repo / "source" / "actuation.vibe").write_text(actuation_vibe, encoding="utf-8")

    # 3. manifest.q42.yaml (yaml-ld-q42/v2 with TwinFamilyManifest, 7-layer L0..L6_QuantumPhysics, AusTraits, CC-BY-NC-ND-4.0)
    manifest_yaml = f"""---
"@context":
  "@vocab": "https://qualiadb.org/schema/q42#"
  ecopunk: "https://ecopunk.org/ontology/biosphere#"
  dwc: "http://rs.tdwg.org/dwc/terms/"
  po: "http://purl.obolibrary.org/obo/PO_"
  qudt: "http://qudt.org/schema/qudt/"
  unit: "http://qudt.org/vocab/unit/"
  dct: "http://purl.org/dc/terms/"
"@id": "{iri}"
"@type":
  - "HypermediaAssetManifest"
  - "SpeciesEmbodiment"
  - "ecopunk:TaxonEmbodiment"
schema_version: "yaml-ld-q42/v2"
name: {json.dumps(slug)}
slug: {json.dumps(slug)}
title: {json.dumps(f"{sci_full} ({sp['common']})")}
did: "did:q42:taxon:{us}"
domain: "biosphere"
domestication_status: "{tr['dom']}"
epistemic_zone: "empirical"
embodiment_mode: "holographic_10d_v2"
fiction: false
quality_profile: "production16"
export_ai_tools: true
dct:creator: "Timothy Charles Holborn"
dct:license: "https://creativecommons.org/licenses/by-nc-nd/4.0/"
biodiversity_identifiers:
  scientific_name: {json.dumps(sci_full)}
  family: {json.dumps(family)}
  order: {json.dumps(order_name)}
  apc_concept_iri: {json.dumps(apc_url)}
  gbif_usage_key: {gbif_key}
  ala_occurrence_count: {ala_occ}
  austraits_doi: "https://doi.org/10.1038/s41597-021-01006-6"
dimensions_si:
  height_m: {round(h_est, 3)}
  canopy_width_m: {round(w_est, 3)}
  root_depth_m: {round(r_est, 3)}
  frame_mass_kg: {mass_est}
  leaf_mass_per_area_g_m2: {tr['lma']}
  seed_dry_mass_mg: {tr['seed_mg']}
twin_family_manifest:
  sex_morphs: ["Hermaphroditic", "VegetativeRamet"]
  lifecycle_stages:
    - stage: "SeedOrSpore"
      age_days: 10.0
      scale: 0.10
    - stage: "Juvenile"
      age_days: 45.0
      scale: 0.48
    - stage: "Adult"
      age_days: 160.0
      scale: 1.00
    - stage: "Senescent"
      age_days: 540.0
      scale: 1.06
    - stage: "Deceased"
      age_days: 900.0
      scale: 0.82
  procedural_seed_cohorts: [101, 202, 303, 404, 505]
representation_profiles:
  - id: "film"
    resource: "dist/{slug}-pbr.10d"
  - id: "open_world_game"
    resource: "dist/lods/lod0.10d"
  - id: "cartoon"
    resource: "dist/lods/lod1.10d"
multiscale_strata:
  L0_Continuum: "slga_rhizosphere_soil_moisture_and_compaction_m64"
  L1_RigidArticulated: "skl2_subterranean_root_horizon_ik_and_shoot_rig"
  L2_SoftBodyFluid: "xpbd_wind_sway_and_walkthrough_culm_parting"
  L3_MolecularChemical: "{tr['pathway'].lower()}_photosynthesis_lma_{int(tr['lma'])}_flavonoids"
  L4_CellularBiological: "stomatal_guard_cells_and_mycorrhizal_cortex"
  L5_EcologicalGeomorphic: "{tr['fire']}_and_herbivore_grazing_guild"
  L6_QuantumPhysics: "prospect_psii_exciton_coherence_par_nir_transfer"
"""
    (repo / "manifest.q42.yaml").write_text(manifest_yaml, encoding="utf-8")

    # 4. ontology/index.n3 + ontology/taxon.n3 + ontology/shapes.shacl.ttl
    grazer_triples = "\n".join(
        f"<https://ecopunk.org/entity/taxa/{g}> ecopunk:canGrazeTaxon <{iri}> ."
        for g in tr["grazers"]
    )
    index_n3 = f"""@prefix qualia: <https://qualiadb.org/ontology/> .
@prefix ecopunk: <https://ecopunk.org/ontology/biosphere#> .
@prefix dct: <http://purl.org/dc/terms/> .

<{iri}>
    a ecopunk:TaxonEmbodiment ;
    dct:title {gc.ttl_lit(f"{sci_full} ({sp['common']})")} ;
    dct:creator "Timothy Charles Holborn" ;
    dct:license <https://creativecommons.org/licenses/by-nc-nd/4.0/> ;
    ecopunk:domesticationStatus "{tr['dom']}" ;
    qualia:stratumL0 "slga_rhizosphere_soil_moisture_and_compaction_m64" ;
    qualia:stratumL1 "skl2_subterranean_root_horizon_ik_and_shoot_rig" ;
    qualia:stratumL2 "xpbd_wind_sway_and_walkthrough_culm_parting" ;
    qualia:stratumL3 "{tr['pathway'].lower()}_photosynthesis_flavonoids" ;
    qualia:stratumL4 "stomatal_guard_cells_and_mycorrhizal_cortex" ;
    qualia:stratumL5 "{tr['fire']}_and_herbivore_grazing_guild" ;
    qualia:stratumL6QuantumPhysics "prospect_psii_exciton_coherence_par_nir_transfer" .
"""
    (repo / "ontology" / "index.n3").write_text(index_n3, encoding="utf-8")

    taxon_n3 = f"""@prefix ecopunk: <https://ecopunk.org/ontology/biosphere#> .
@prefix dwc: <http://rs.tdwg.org/dwc/terms/> .
@prefix po: <http://purl.obolibrary.org/obo/PO_> .
@prefix prov: <http://www.w3.org/ns/prov#> .
@prefix qudt: <http://qudt.org/schema/qudt/> .
@prefix unit: <http://qudt.org/vocab/unit/> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<{iri}>
    a ecopunk:TaxonEmbodiment , dwc:Taxon ;
    dwc:scientificName {gc.ttl_lit(sci_full)} ;
    dwc:vernacularName {gc.ttl_lit(sp['common'])} ;
    dwc:family {gc.ttl_lit(family)} ;
    dwc:order {gc.ttl_lit(order_name)} ;
    dwc:taxonConceptID <{apc_url}> ;
    ecopunk:gbifUsageKey "{gbif_key}"^^xsd:integer ;
    ecopunk:alaOccurrenceCount "{ala_occ}"^^xsd:integer ;
    ecopunk:domesticationStatus "{tr['dom']}" ;
    ecopunk:photosyntheticPathway "{tr['pathway']}" ;
    ecopunk:fireResponse "{tr['fire']}" ;
    ecopunk:maxHeightM "{round(h_est, 3)}"^^xsd:double ;
    ecopunk:rootDepthM "{round(r_est, 3)}"^^xsd:double ;
    ecopunk:leafMassPerAreaGm2 "{tr['lma']}"^^xsd:double ;
    ecopunk:leafDryMatterContentMgG "{tr['ldmc']}"^^xsd:double ;
    ecopunk:leafNitrogenMgG "{tr['leaf_n']}"^^xsd:double ;
    ecopunk:seedDryMassMg "{tr['seed_mg']}"^^xsd:double ;
    prov:wasDerivedFrom <https://doi.org/10.1038/s41597-021-01006-6> , <{apc_url}> .

{grazer_triples}

# Responsive Cross-Entity Environmental Rules (SLG-VM N3Logic)
{{
    ?actor ecopunk:overlapsCanopyVolume ?inst .
    ?inst ecopunk:taxon <{iri}> .
}} => {{
    ?inst ecopunk:activatesMorph <{iri}#morph_walkthrough_parting> ;
          ecopunk:emitsTopic <https://ecopunk.org/topic/foliage_parted> .
}} .

{{
    ?grazer ecopunk:canGrazeTaxon <{iri}> ;
            ecopunk:bitesInstance ?inst .
    ?inst ecopunk:taxon <{iri}> .
}} => {{
    ?inst ecopunk:activatesMorph <{iri}#morph_grazed_defoliation> ;
          ecopunk:schedulesThermalTimeRegrowth true .
}} .

{{
    ?inst ecopunk:taxon <{iri}> ;
          ecopunk:plantedOnSlopedTerrain ?cell .
}} => {{
    ?inst ecopunk:enforcesSubterraneanRootBoundaryIK <{iri}#joint_root_tip> .
}} .
"""
    (repo / "ontology" / "taxon.n3").write_text(taxon_n3, encoding="utf-8")

    shacl_ttl = f"""@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ecopunk: <https://ecopunk.org/ontology/biosphere#> .
@prefix dwc: <http://rs.tdwg.org/dwc/terms/> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

ecopunk:FloraTaxonShape
    a sh:NodeShape ;
    sh:targetClass ecopunk:TaxonEmbodiment ;
    sh:property [ sh:path dwc:scientificName ; sh:minCount 1 ] ;
    sh:property [ sh:path ecopunk:domesticationStatus ; sh:minCount 1 ] ;
    sh:property [ sh:path ecopunk:maxHeightM ; sh:minCount 1 ; sh:datatype xsd:double ; sh:minExclusive 0.0 ] ;
    sh:property [ sh:path ecopunk:rootDepthM ; sh:minCount 1 ; sh:datatype xsd:double ; sh:minExclusive 0.0 ] .
"""
    (repo / "ontology" / "shapes.shacl.ttl").write_text(shacl_ttl, encoding="utf-8")

    # Compile index.q42 and taxon.q42
    for src_name, out_name in [("index.n3", "index.q42"), ("taxon.n3", "taxon.q42")]:
        rc = subprocess.run([
            SYNTH_EXE, "compile",
            "--source", str(repo / "ontology" / src_name),
            "--out", str(stage / out_name),
            "--format", "n3",
            "--context-iri", iri
        ], capture_output=True, text=True)
        if rc.returncode != 0:
            raise RuntimeError(f"{slug} compile {src_name} failed: {rc.stderr}")

    # Clean dist/ and run synth produce
    dist = repo / "dist"
    if dist.exists():
        shutil.rmtree(dist)

    res = subprocess.run([
        SYNTH_EXE, "produce",
        "--quality-profile", "authoring",
        "--source", str(repo / "source" / f"{slug}.vibe"),
        "--input", "index_q42", "q42", str(stage / "index.q42"),
        "--input", "taxon_q42", "q42", str(stage / "taxon.q42"),
        "--out", str(stage / f"{slug}.hmc"),
        "--export-dir", str(dist),
    ], capture_output=True, text=True)
    if res.returncode != 0:
        raise RuntimeError(f"produce failed for {slug}:\n{res.stdout}\n{res.stderr}")

    shutil.copy2(stage / f"{slug}.hmc", dist / f"{slug}.hmc")
    shutil.copy2(stage / "index.q42", dist / "index.q42")
    shutil.copy2(stage / "taxon.q42", dist / "taxon.q42")
    for fn in ["turnaround.png", "blueprint.svg", "spectral-slice.png", "foliage-albedo.png", "foliage-normal.png", "foliage-orm.png"]:
        if (dist / fn).exists():
            shutil.copy2(dist / fn, repo / "previews" / fn)
    shutil.rmtree(stage)

    vfy = subprocess.run([SYNTH_EXE, "verify-outputs", str(dist)], capture_output=True, text=True)
    if vfy.returncode != 0:
        raise RuntimeError(f"verify-outputs failed for {slug}: {vfy.stdout}\n{vfy.stderr}")

    p10d = parse_10d_binary(dist / f"{slug}-pbr.10d")
    phmc = parse_hmc_binary(dist / f"{slug}.hmc")
    print(
        f"[OK] {slug:<26} dom={tr['dom']:<31} 10d={p10d['bytes']//1024:>4}KiB "
        f"UV01={p10d['has_uv01']} MAT4={p10d['has_materials']} SKL={p10d['skl_magic']} EONT={p10d['eont_affordance_count']} "
        f"HMC={phmc['mib']:.2f}MiB"
    )


def main():
    wanted = set(sys.argv[1:])
    all_specs = list(gc.REG["species"]) + EXTRA_SPECIES
    for sp in all_specs:
        if wanted and sp["slug"] not in wanted:
            continue
        build_and_seal_species(sp)


if __name__ == "__main__":
    main()
