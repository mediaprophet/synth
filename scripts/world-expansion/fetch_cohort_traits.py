#!/usr/bin/env python3
"""TW-00 trait cache for the 137 new taxa.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

Dimensions are published handbook typical values (the offline fallback named
in the packet). They are adult midpoints for rigging scale, not a fresh
measurement and not a raw AVONET or AusTraits extract. When the network is
up, ALA name matching is merged in as identifier evidence only.

No residential coordinates are stored.
"""
from __future__ import annotations

import argparse
import json
import sys
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
PACKETS = HERE / "work-packets.json"
CACHE = HERE / "trait-cache"

CITATIONS = {
    "companion": (
        "TW-01 first-party companion proportions (withers about 0.51 m, mass about 19 kg) "
        "inside the ANKC Border Collie height band."
    ),
    "insect": (
        "Zborowski, P. and Storey, R. A Field Guide to Insects in Australia; "
        "CSIRO and ABRS species accounts. Adult typical body length or wingspan for rigging."
    ),
    "bird": (
        "Pizzey, G. and Knight, F. The Field Guide to the Birds of Australia; "
        "Menkhorst, P. et al. The Australian Bird Guide. Adult typical length, wingspan, and mass. "
        "Concordant with AVONET morphometric class, not a raw AVONET row download."
    ),
    "mammal": (
        "Menkhorst, P. and Knight, F. Field Guide to Mammals of Australia. Adult typical length and mass."
    ),
    "cetacean": (
        "Menkhorst, P. and Knight, F. Field Guide to Mammals of Australia; "
        "Bannister, Kemper and Warneke cetacean accounts. Adult typical length and mass, not a record individual."
    ),
    "herp": (
        "Cogger, H. Reptiles and Amphibians of Australia. Adult typical total length and mass."
    ),
    "fish": (
        "Allen, Midgley and Allen, Field Guide to the Freshwater Fishes of Australia; "
        "coastal accounts for barramundi. Adult typical length and mass, not a record specimen."
    ),
    "tree": (
        "Boland, D.J. et al. Forest Trees of Australia; Flora of Australia and EUCLID eucalypt accounts. "
        "Adult typical height."
    ),
    "flora_small": (
        "Flora of Australia and Australian National Botanic Gardens species profiles. Adult typical height."
    ),
    "fungus": (
        "Fuhrer, B. A Field Guide to Australian Fungi. Typical fruiting-body size."
    ),
}

# slug, scientific, vernacular, kingdom, packet, citation id, primary extent m, dimensions
ROWS: list[tuple] = [
    ("canis-lupus-familiaris-border-collie", "Canis lupus familiaris", "Border Collie, short coat", "Animalia", "TW-01", "companion", 0.51,
     {"adult_withers_m": 0.51, "body_length_m": 0.58, "adult_mass_kg": 19.0, "shoulder_height_band_m": [0.46, 0.56]}),
    # TW-16 lepidoptera and cicadas. Primary extent is wingspan.
    ("agrotis-infusa", "Agrotis infusa", "Bogong moth", "Animalia", "TW-16", "insect", 0.045,
     {"wingspan_m": 0.045, "body_length_m": 0.018, "adult_mass_kg": 0.0003}),
    ("papilio-ulysses", "Papilio ulysses", "Ulysses butterfly", "Animalia", "TW-16", "insect", 0.108,
     {"wingspan_m": 0.108, "body_length_m": 0.035, "adult_mass_kg": 0.0006}),
    ("ornithoptera-euphorion", "Ornithoptera euphorion", "Cairns birdwing", "Animalia", "TW-16", "insect", 0.140,
     {"wingspan_m": 0.140, "wingspan_m_range": [0.12, 0.16], "body_length_m": 0.045, "adult_mass_kg": 0.0015}),
    ("vanessa-kershawi", "Vanessa kershawi", "Australian painted lady", "Animalia", "TW-16", "insect", 0.048,
     {"wingspan_m": 0.048, "body_length_m": 0.018, "adult_mass_kg": 0.00015}),
    ("opodiphthera-eucalypti", "Opodiphthera eucalypti", "Emperor gum moth", "Animalia", "TW-16", "insect", 0.120,
     {"wingspan_m": 0.120, "body_length_m": 0.035, "adult_mass_kg": 0.0015}),
    ("endoxyla-cinereus", "Endoxyla cinereus", "Giant wood moth", "Animalia", "TW-16", "insect", 0.200,
     {"wingspan_m": 0.200, "body_length_m": 0.070, "adult_mass_kg": 0.020}),
    ("danaus-plexippus", "Danaus plexippus", "Monarch butterfly", "Animalia", "TW-16", "insect", 0.100,
     {"wingspan_m": 0.100, "body_length_m": 0.030, "adult_mass_kg": 0.0005}),
    ("papilio-aegeus", "Papilio aegeus", "Orchard swallowtail", "Animalia", "TW-16", "insect", 0.105,
     {"wingspan_m": 0.105, "body_length_m": 0.035, "adult_mass_kg": 0.0006}),
    ("cyclochila-australasiae", "Cyclochila australasiae", "Green grocer cicada", "Animalia", "TW-16", "insect", 0.110,
     {"wingspan_m": 0.110, "body_length_m": 0.045, "adult_mass_kg": 0.004}),
    ("psaltoda-plaga", "Psaltoda plaga", "Black prince cicada", "Animalia", "TW-16", "insect", 0.100,
     {"wingspan_m": 0.100, "body_length_m": 0.040, "adult_mass_kg": 0.003}),
    ("thopha-saccata", "Thopha saccata", "Double drummer cicada", "Animalia", "TW-16", "insect", 0.130,
     {"wingspan_m": 0.130, "body_length_m": 0.045, "adult_mass_kg": 0.005}),
    # TW-17 bees, beetles, ants, termites. Primary extent is body length.
    ("amegilla-cingulata", "Amegilla cingulata", "Blue-banded bee", "Animalia", "TW-17", "insect", 0.012,
     {"body_length_m": 0.012, "adult_mass_kg": 0.00008}),
    ("amegilla-bombiformis", "Amegilla bombiformis", "Teddy bear bee", "Animalia", "TW-17", "insect", 0.016,
     {"body_length_m": 0.016, "adult_mass_kg": 0.00015}),
    ("tetragonula-carbonaria", "Tetragonula carbonaria", "Sugarbag stingless bee", "Animalia", "TW-17", "insect", 0.004,
     {"body_length_m": 0.004, "adult_mass_kg": 0.00001}),
    ("xylocopa-aruana", "Xylocopa aruana", "Great carpenter bee", "Animalia", "TW-17", "insect", 0.023,
     {"body_length_m": 0.023, "adult_mass_kg": 0.0004}),
    ("anoplognathus-pallidicollis", "Anoplognathus pallidicollis", "Christmas beetle", "Animalia", "TW-17", "insect", 0.022,
     {"body_length_m": 0.022, "adult_mass_kg": 0.0005}),
    ("lamprima-aurata", "Lamprima aurata", "Golden stag beetle", "Animalia", "TW-17", "insect", 0.025,
     {"body_length_m": 0.025, "body_length_m_range": [0.015, 0.032], "adult_mass_kg": 0.001}),
    ("eupoecila-australasiae", "Eupoecila australasiae", "Fiddler beetle", "Animalia", "TW-17", "insect", 0.018,
     {"body_length_m": 0.018, "adult_mass_kg": 0.0004}),
    ("myrmecia-gulosa", "Myrmecia gulosa", "Red bull ant", "Animalia", "TW-17", "insect", 0.022,
     {"body_length_m": 0.022, "adult_mass_kg": 0.00015}),
    ("myrmecia-pilosula", "Myrmecia pilosula", "Jack jumper ant", "Animalia", "TW-17", "insect", 0.012,
     {"body_length_m": 0.012, "adult_mass_kg": 0.00004}),
    ("oecophylla-smaragdina", "Oecophylla smaragdina", "Green tree ant", "Animalia", "TW-17", "insect", 0.008,
     {"body_length_m": 0.008, "adult_mass_kg": 0.00001}),
    ("nasutitermes-triodiae", "Nasutitermes triodiae", "Cathedral termite", "Animalia", "TW-17", "insect", 0.005,
     {"body_length_m": 0.005, "worker_body_length_m": 0.005, "adult_mass_kg": 0.000005}),
    # TW-18 odonates, mantid, katydid, spiders, crustaceans.
    ("diplacodes-bipunctata", "Diplacodes bipunctata", "Wandering percher", "Animalia", "TW-18", "insect", 0.055,
     {"wingspan_m": 0.055, "body_length_m": 0.030, "adult_mass_kg": 0.0001}),
    ("anax-papuensis", "Anax papuensis", "Australian emperor dragonfly", "Animalia", "TW-18", "insect", 0.110,
     {"wingspan_m": 0.110, "body_length_m": 0.070, "adult_mass_kg": 0.001}),
    ("austrolestes-annulosus", "Austrolestes annulosus", "Blue ringtail damselfly", "Animalia", "TW-18", "insect", 0.045,
     {"wingspan_m": 0.045, "body_length_m": 0.036, "adult_mass_kg": 0.00005}),
    ("archimantis-latistyla", "Archimantis latistyla", "Large brown mantis", "Animalia", "TW-18", "insect", 0.090,
     {"body_length_m": 0.090, "adult_mass_kg": 0.0015}),
    ("caedicia-simplex", "Caedicia simplex", "Garden katydid", "Animalia", "TW-18", "insect", 0.045,
     {"body_length_m": 0.045, "adult_mass_kg": 0.0008}),
    ("austracantha-minax", "Austracantha minax", "Jewel spider", "Animalia", "TW-18", "insect", 0.008,
     {"body_length_m": 0.008, "leg_span_m": 0.020, "adult_mass_kg": 0.0001}),
    ("trichonephila-edulis", "Trichonephila edulis", "Australian golden orb-weaver", "Animalia", "TW-18", "insect", 0.020,
     {"female_body_length_m": 0.020, "leg_span_m": 0.080, "adult_mass_kg": 0.001}),
    ("maratus-volans", "Maratus volans", "Peacock spider", "Animalia", "TW-18", "insect", 0.005,
     {"body_length_m": 0.005, "adult_mass_kg": 0.00001}),
    ("cherax-destructor", "Cherax destructor", "Common yabby", "Animalia", "TW-18", "insect", 0.120,
     {"body_length_m": 0.120, "body_length_m_range": [0.08, 0.16], "adult_mass_kg": 0.060}),
    ("scylla-serrata", "Scylla serrata", "Mud crab", "Animalia", "TW-18", "insect", 0.180,
     {"carapace_width_m": 0.180, "carapace_width_m_range": [0.12, 0.22], "adult_mass_kg": 0.80}),
    # TW-19 parrots. Primary extent is body length.
    ("callocephalon-fimbriatum", "Callocephalon fimbriatum", "Gang-gang cockatoo", "Animalia", "TW-19", "bird", 0.34,
     {"adult_body_length_m": 0.34, "wingspan_m": 0.62, "adult_mass_kg": 0.257}),
    ("platycercus-elegans", "Platycercus elegans", "Crimson rosella", "Animalia", "TW-19", "bird", 0.36,
     {"adult_body_length_m": 0.36, "wingspan_m": 0.49, "adult_mass_kg": 0.130}),
    ("platycercus-eximius", "Platycercus eximius", "Eastern rosella", "Animalia", "TW-19", "bird", 0.30,
     {"adult_body_length_m": 0.30, "wingspan_m": 0.44, "adult_mass_kg": 0.105}),
    ("cacatua-galerita", "Cacatua galerita", "Sulphur-crested cockatoo", "Animalia", "TW-19", "bird", 0.48,
     {"adult_body_length_m": 0.48, "wingspan_m": 1.03, "adult_mass_kg": 0.85}),
    ("eolophus-roseicapilla", "Eolophus roseicapilla", "Galah", "Animalia", "TW-19", "bird", 0.35,
     {"adult_body_length_m": 0.35, "wingspan_m": 0.75, "adult_mass_kg": 0.330}),
    ("cacatua-leadbeateri", "Cacatua leadbeateri", "Major Mitchell's cockatoo", "Animalia", "TW-19", "bird", 0.39,
     {"adult_body_length_m": 0.39, "wingspan_m": 0.81, "adult_mass_kg": 0.400, "synonym": "Lophochroa leadbeateri"}),
    ("trichoglossus-moluccanus", "Trichoglossus moluccanus", "Rainbow lorikeet", "Animalia", "TW-19", "bird", 0.30,
     {"adult_body_length_m": 0.30, "wingspan_m": 0.46, "adult_mass_kg": 0.130}),
    ("alisterus-scapularis", "Alisterus scapularis", "Australian king-parrot", "Animalia", "TW-19", "bird", 0.43,
     {"adult_body_length_m": 0.43, "wingspan_m": 0.55, "adult_mass_kg": 0.220}),
    ("calyptorhynchus-banksii", "Calyptorhynchus banksii", "Red-tailed black-cockatoo", "Animalia", "TW-19", "bird", 0.60,
     {"adult_body_length_m": 0.60, "wingspan_m": 1.10, "adult_mass_kg": 0.75}),
    ("zanda-funerea", "Zanda funerea", "Yellow-tailed black-cockatoo", "Animalia", "TW-19", "bird", 0.62,
     {"adult_body_length_m": 0.62, "wingspan_m": 1.10, "adult_mass_kg": 0.80}),
    ("melopsittacus-undulatus", "Melopsittacus undulatus", "Budgerigar", "Animalia", "TW-19", "bird", 0.18,
     {"adult_body_length_m": 0.18, "wingspan_m": 0.30, "adult_mass_kg": 0.030}),
    # TW-20
    ("gymnorhina-tibicen", "Gymnorhina tibicen", "Australian magpie", "Animalia", "TW-20", "bird", 0.42,
     {"adult_body_length_m": 0.42, "adult_body_length_m_range": [0.37, 0.44], "wingspan_m": 0.85, "adult_mass_kg": 0.320}),
    ("malurus-cyaneus", "Malurus cyaneus", "Superb fairy-wren", "Animalia", "TW-20", "bird", 0.14,
     {"adult_body_length_m": 0.14, "wingspan_m": 0.16, "adult_mass_kg": 0.009}),
    ("menura-novaehollandiae", "Menura novaehollandiae", "Superb lyrebird", "Animalia", "TW-20", "bird", 0.90,
     {"adult_body_length_m": 0.90, "tail_length_m": 0.55, "wingspan_m": 0.70, "adult_mass_kg": 0.95}),
    ("strepera-graculina", "Strepera graculina", "Pied currawong", "Animalia", "TW-20", "bird", 0.47,
     {"adult_body_length_m": 0.47, "wingspan_m": 0.70, "adult_mass_kg": 0.300}),
    ("rhipidura-leucophrys", "Rhipidura leucophrys", "Willie wagtail", "Animalia", "TW-20", "bird", 0.20,
     {"adult_body_length_m": 0.20, "wingspan_m": 0.28, "adult_mass_kg": 0.020}),
    ("grallina-cyanoleuca", "Grallina cyanoleuca", "Magpie-lark", "Animalia", "TW-20", "bird", 0.28,
     {"adult_body_length_m": 0.28, "wingspan_m": 0.42, "adult_mass_kg": 0.090}),
    ("eopsaltria-australis", "Eopsaltria australis", "Eastern yellow robin", "Animalia", "TW-20", "bird", 0.15,
     {"adult_body_length_m": 0.15, "wingspan_m": 0.23, "adult_mass_kg": 0.020}),
    ("podargus-strigoides", "Podargus strigoides", "Tawny frogmouth", "Animalia", "TW-20", "bird", 0.42,
     {"adult_body_length_m": 0.42, "wingspan_m": 0.75, "adult_mass_kg": 0.350}),
    ("aquila-audax", "Aquila audax", "Wedge-tailed eagle", "Animalia", "TW-20", "bird", 1.05,
     {"adult_body_length_m": 1.05, "wingspan_m": 2.10, "wingspan_m_range": [1.8, 2.3], "adult_mass_kg": 3.5}),
    ("casuarius-casuarius", "Casuarius casuarius", "Southern cassowary", "Animalia", "TW-20", "bird", 1.60,
     {"standing_height_m": 1.60, "adult_body_length_m": 1.50, "adult_mass_kg": 44.0, "adult_mass_kg_range": [29.0, 70.0]}),
    ("alectura-lathami", "Alectura lathami", "Australian brushturkey", "Animalia", "TW-20", "bird", 0.70,
     {"adult_body_length_m": 0.70, "wingspan_m": 0.85, "adult_mass_kg": 2.2}),
    ("ptilinopus-magnificus", "Ptilinopus magnificus", "Wompoo fruit-dove", "Animalia", "TW-20", "bird", 0.45,
     {"adult_body_length_m": 0.45, "wingspan_m": 0.55, "adult_mass_kg": 0.45}),
    # TW-21 waterbirds
    ("cygnus-atratus", "Cygnus atratus", "Black swan", "Animalia", "TW-21", "bird", 1.20,
     {"adult_body_length_m": 1.20, "wingspan_m": 2.00, "adult_mass_kg": 6.0}),
    ("chenonetta-jubata", "Chenonetta jubata", "Australian wood duck", "Animalia", "TW-21", "bird", 0.48,
     {"adult_body_length_m": 0.48, "wingspan_m": 0.80, "adult_mass_kg": 0.80}),
    ("anas-superciliosa", "Anas superciliosa", "Pacific black duck", "Animalia", "TW-21", "bird", 0.55,
     {"adult_body_length_m": 0.55, "wingspan_m": 0.90, "adult_mass_kg": 1.05}),
    ("vanellus-miles", "Vanellus miles", "Masked lapwing", "Animalia", "TW-21", "bird", 0.35,
     {"adult_body_length_m": 0.35, "wingspan_m": 0.80, "adult_mass_kg": 0.360}),
    ("pelecanus-conspicillatus", "Pelecanus conspicillatus", "Australian pelican", "Animalia", "TW-21", "bird", 1.70,
     {"adult_body_length_m": 1.70, "wingspan_m": 2.50, "adult_mass_kg": 5.5}),
    ("threskiornis-molucca", "Threskiornis molucca", "Australian white ibis", "Animalia", "TW-21", "bird", 0.70,
     {"adult_body_length_m": 0.70, "wingspan_m": 1.15, "adult_mass_kg": 1.4}),
    ("antigone-rubicunda", "Antigone rubicunda", "Brolga", "Animalia", "TW-21", "bird", 1.30,
     {"standing_height_m": 1.30, "wingspan_m": 2.00, "adult_mass_kg": 6.0}),
    ("platalea-regia", "Platalea regia", "Royal spoonbill", "Animalia", "TW-21", "bird", 0.78,
     {"adult_body_length_m": 0.78, "wingspan_m": 1.20, "adult_mass_kg": 1.7}),
    ("pandion-cristatus", "Pandion cristatus", "Eastern osprey", "Animalia", "TW-21", "bird", 0.60,
     {"adult_body_length_m": 0.60, "wingspan_m": 1.60, "adult_mass_kg": 1.4}),
    ("ceyx-azureus", "Ceyx azureus", "Azure kingfisher", "Animalia", "TW-21", "bird", 0.17,
     {"adult_body_length_m": 0.17, "wingspan_m": 0.26, "adult_mass_kg": 0.035}),
    ("eudyptula-minor", "Eudyptula minor", "Little penguin", "Animalia", "TW-21", "bird", 0.33,
     {"standing_height_m": 0.33, "adult_body_length_m": 0.40, "adult_mass_kg": 1.2}),
    # TW-22 mammals
    ("tachyglossus-aculeatus", "Tachyglossus aculeatus", "Short-beaked echidna", "Animalia", "TW-22", "mammal", 0.45,
     {"adult_body_length_m": 0.45, "adult_mass_kg": 4.5, "adult_mass_kg_range": [2.5, 7.0]}),
    ("trichosurus-vulpecula", "Trichosurus vulpecula", "Common brushtail possum", "Animalia", "TW-22", "mammal", 0.40,
     {"head_body_length_m": 0.40, "tail_length_m": 0.35, "adult_mass_kg": 2.5}),
    ("pseudocheirus-peregrinus", "Pseudocheirus peregrinus", "Common ringtail possum", "Animalia", "TW-22", "mammal", 0.32,
     {"head_body_length_m": 0.32, "tail_length_m": 0.33, "adult_mass_kg": 0.90}),
    ("petaurus-breviceps", "Petaurus breviceps", "Sugar glider", "Animalia", "TW-22", "mammal", 0.17,
     {"head_body_length_m": 0.17, "tail_length_m": 0.19, "adult_mass_kg": 0.130}),
    ("petauroides-volans", "Petauroides volans", "Greater glider", "Animalia", "TW-22", "mammal", 0.40,
     {"head_body_length_m": 0.40, "tail_length_m": 0.50, "adult_mass_kg": 1.3}),
    ("dasyurus-maculatus", "Dasyurus maculatus", "Spotted-tailed quoll", "Animalia", "TW-22", "mammal", 0.50,
     {"head_body_length_m": 0.50, "tail_length_m": 0.45, "adult_mass_kg": 3.0}),
    ("antechinus-agilis", "Antechinus agilis", "Agile antechinus", "Animalia", "TW-22", "mammal", 0.10,
     {"head_body_length_m": 0.10, "tail_length_m": 0.10, "adult_mass_kg": 0.030}),
    ("perameles-nasuta", "Perameles nasuta", "Long-nosed bandicoot", "Animalia", "TW-22", "mammal", 0.38,
     {"head_body_length_m": 0.38, "tail_length_m": 0.14, "adult_mass_kg": 1.0}),
    ("hydromys-chrysogaster", "Hydromys chrysogaster", "Rakali", "Animalia", "TW-22", "mammal", 0.32,
     {"head_body_length_m": 0.32, "tail_length_m": 0.28, "adult_mass_kg": 0.80}),
    ("pteropus-poliocephalus", "Pteropus poliocephalus", "Grey-headed flying-fox", "Animalia", "TW-22", "mammal", 1.00,
     {"forearm_wingspan_m": 1.00, "head_body_length_m": 0.25, "adult_mass_kg": 0.80}),
    ("pteropus-conspicillatus", "Pteropus conspicillatus", "Spectacled flying-fox", "Animalia", "TW-22", "mammal", 1.00,
     {"forearm_wingspan_m": 1.00, "head_body_length_m": 0.24, "adult_mass_kg": 0.70}),
    # TW-23 macropods, bat, dingo, cetaceans
    ("notamacropus-rufogriseus", "Notamacropus rufogriseus", "Red-necked wallaby", "Animalia", "TW-23", "mammal", 0.85,
     {"standing_height_m": 0.85, "head_body_length_m": 0.80, "adult_mass_kg": 15.0}),
    ("osphranter-rufus", "Osphranter rufus", "Red kangaroo", "Animalia", "TW-23", "mammal", 1.50,
     {"male_standing_height_m": 1.50, "head_body_length_m": 1.20, "adult_mass_kg": 55.0, "adult_mass_kg_range": [25.0, 85.0]}),
    ("dendrolagus-lumholtzi", "Dendrolagus lumholtzi", "Lumholtz's tree-kangaroo", "Animalia", "TW-23", "mammal", 0.55,
     {"head_body_length_m": 0.55, "tail_length_m": 0.70, "adult_mass_kg": 7.5}),
    ("thylogale-thetis", "Thylogale thetis", "Red-necked pademelon", "Animalia", "TW-23", "mammal", 0.50,
     {"standing_height_m": 0.50, "head_body_length_m": 0.45, "adult_mass_kg": 4.5}),
    ("setonix-brachyurus", "Setonix brachyurus", "Quokka", "Animalia", "TW-23", "mammal", 0.50,
     {"head_body_length_m": 0.50, "standing_height_m": 0.40, "adult_mass_kg": 3.5}),
    ("notamacropus-irma", "Notamacropus irma", "Western brush wallaby", "Animalia", "TW-23", "mammal", 0.80,
     {"standing_height_m": 0.80, "head_body_length_m": 0.75, "adult_mass_kg": 8.0}),
    ("chalinolobus-gouldii", "Chalinolobus gouldii", "Gould's wattled bat", "Animalia", "TW-23", "mammal", 0.30,
     {"wingspan_m": 0.30, "head_body_length_m": 0.070, "adult_mass_kg": 0.014}),
    ("canis-dingo", "Canis dingo", "Dingo", "Animalia", "TW-23", "mammal", 0.56,
     {"shoulder_height_m": 0.56, "head_body_length_m": 0.90, "adult_mass_kg": 16.0}),
    ("eubalaena-australis", "Eubalaena australis", "Southern right whale", "Animalia", "TW-23", "cetacean", 15.0,
     {"adult_body_length_m": 15.0, "adult_body_length_m_range": [14.0, 18.0], "adult_mass_kg": 50000.0}),
    ("megaptera-novaeangliae", "Megaptera novaeangliae", "Humpback whale", "Animalia", "TW-23", "cetacean", 14.5,
     {"adult_body_length_m": 14.5, "adult_body_length_m_range": [12.0, 16.0], "adult_mass_kg": 30000.0}),
    ("tursiops-aduncus", "Tursiops aduncus", "Indo-Pacific bottlenose dolphin", "Animalia", "TW-23", "cetacean", 2.4,
     {"adult_body_length_m": 2.4, "adult_body_length_m_range": [2.0, 2.7], "adult_mass_kg": 140.0}),
    # TW-24 herps and fishes. Primary extent is total length except frogs (snout-vent) and turtles (carapace).
    ("intellagama-lesueurii", "Intellagama lesueurii", "Australian water dragon", "Animalia", "TW-24", "herp", 0.80,
     {"total_length_m": 0.80, "snout_vent_m": 0.25, "adult_mass_kg": 0.60}),
    ("tiliqua-scincoides", "Tiliqua scincoides", "Eastern blue-tongue lizard", "Animalia", "TW-24", "herp", 0.45,
     {"total_length_m": 0.45, "snout_vent_m": 0.30, "adult_mass_kg": 0.50}),
    ("tiliqua-rugosa", "Tiliqua rugosa", "Shingleback", "Animalia", "TW-24", "herp", 0.35,
     {"total_length_m": 0.35, "snout_vent_m": 0.30, "adult_mass_kg": 0.70}),
    ("egernia-cunninghami", "Egernia cunninghami", "Cunningham's skink", "Animalia", "TW-24", "herp", 0.35,
     {"total_length_m": 0.35, "snout_vent_m": 0.20, "adult_mass_kg": 0.25}),
    ("lophosaurus-boydii", "Lophosaurus boydii", "Boyd's forest dragon", "Animalia", "TW-24", "herp", 0.45,
     {"total_length_m": 0.45, "snout_vent_m": 0.15, "adult_mass_kg": 0.15}),
    ("chlamydosaurus-kingii", "Chlamydosaurus kingii", "Frilled-neck lizard", "Animalia", "TW-24", "herp", 0.75,
     {"total_length_m": 0.75, "snout_vent_m": 0.25, "adult_mass_kg": 0.50}),
    ("morelia-spilota", "Morelia spilota", "Carpet python", "Animalia", "TW-24", "herp", 2.0,
     {"total_length_m": 2.0, "total_length_m_range": [1.5, 3.0], "adult_mass_kg": 3.5}),
    ("pseudechis-porphyriacus", "Pseudechis porphyriacus", "Red-bellied black snake", "Animalia", "TW-24", "herp", 1.5,
     {"total_length_m": 1.5, "total_length_m_range": [1.2, 2.0], "adult_mass_kg": 0.70}),
    ("crocodylus-porosus", "Crocodylus porosus", "Estuarine crocodile", "Animalia", "TW-24", "herp", 4.3,
     {"adult_male_total_length_m": 4.3, "total_length_m_range": [3.0, 5.5], "adult_mass_kg": 450.0}),
    ("chelonia-mydas", "Chelonia mydas", "Green sea turtle", "Animalia", "TW-24", "herp", 1.0,
     {"carapace_length_m": 1.0, "carapace_length_m_range": [0.8, 1.2], "adult_mass_kg": 130.0}),
    ("chelodina-longicollis", "Chelodina longicollis", "Eastern long-necked turtle", "Animalia", "TW-24", "herp", 0.25,
     {"carapace_length_m": 0.25, "adult_mass_kg": 1.0}),
    ("pseudophryne-corroboree", "Pseudophryne corroboree", "Southern corroboree frog", "Animalia", "TW-24", "herp", 0.028,
     {"snout_vent_m": 0.028, "adult_mass_kg": 0.002}),
    ("ranoidea-caerulea", "Ranoidea caerulea", "Australian green tree frog", "Animalia", "TW-24", "herp", 0.10,
     {"snout_vent_m": 0.10, "adult_mass_kg": 0.045}),
    ("limnodynastes-dumerilii", "Limnodynastes dumerilii", "Eastern banjo frog", "Animalia", "TW-24", "herp", 0.070,
     {"snout_vent_m": 0.070, "adult_mass_kg": 0.025}),
    ("litoria-peronii", "Litoria peronii", "Peron's tree frog", "Animalia", "TW-24", "herp", 0.050,
     {"snout_vent_m": 0.050, "adult_mass_kg": 0.008}),
    ("limnodynastes-peronii", "Limnodynastes peronii", "Striped marsh frog", "Animalia", "TW-24", "herp", 0.065,
     {"snout_vent_m": 0.065, "adult_mass_kg": 0.015}),
    ("maccullochella-peelii", "Maccullochella peelii", "Murray cod", "Animalia", "TW-24", "fish", 0.90,
     {"adult_total_length_m": 0.90, "adult_total_length_m_range": [0.6, 1.2], "adult_mass_kg": 12.0}),
    ("macquaria-australasica", "Macquaria australasica", "Macquarie perch", "Animalia", "TW-24", "fish", 0.35,
     {"adult_total_length_m": 0.35, "adult_mass_kg": 0.80}),
    ("lates-calcarifer", "Lates calcarifer", "Barramundi", "Animalia", "TW-24", "fish", 0.90,
     {"adult_total_length_m": 0.90, "adult_total_length_m_range": [0.6, 1.2], "adult_mass_kg": 8.0}),
    ("neoceratodus-forsteri", "Neoceratodus forsteri", "Australian lungfish", "Animalia", "TW-24", "fish", 1.20,
     {"adult_total_length_m": 1.20, "adult_total_length_m_range": [1.0, 1.5], "adult_mass_kg": 10.0}),
    # TW-25 trees. Primary extent is adult height.
    ("eucalyptus-mannifera", "Eucalyptus mannifera", "Brittle gum", "Plantae", "TW-25", "tree", 18.0,
     {"adult_height_m": 18.0, "adult_height_m_range": [12.0, 25.0], "dbh_m": 0.6}),
    ("eucalyptus-rossii", "Eucalyptus rossii", "Inland scribbly gum", "Plantae", "TW-25", "tree", 15.0,
     {"adult_height_m": 15.0, "adult_height_m_range": [8.0, 20.0], "dbh_m": 0.5}),
    ("eucalyptus-pauciflora", "Eucalyptus pauciflora", "Snow gum", "Plantae", "TW-25", "tree", 12.0,
     {"adult_height_m": 12.0, "adult_height_m_range": [4.0, 20.0], "dbh_m": 0.6}),
    ("eucalyptus-blakelyi", "Eucalyptus blakelyi", "Blakely's red gum", "Plantae", "TW-25", "tree", 20.0,
     {"adult_height_m": 20.0, "adult_height_m_range": [15.0, 25.0], "dbh_m": 0.8}),
    ("eucalyptus-viminalis", "Eucalyptus viminalis", "Manna gum", "Plantae", "TW-25", "tree", 30.0,
     {"adult_height_m": 30.0, "adult_height_m_range": [20.0, 50.0], "dbh_m": 1.0}),
    ("corymbia-maculata", "Corymbia maculata", "Spotted gum", "Plantae", "TW-25", "tree", 35.0,
     {"adult_height_m": 35.0, "adult_height_m_range": [20.0, 45.0], "dbh_m": 1.0}),
    ("angophora-costata", "Angophora costata", "Sydney red gum", "Plantae", "TW-25", "tree", 25.0,
     {"adult_height_m": 25.0, "adult_height_m_range": [15.0, 30.0], "dbh_m": 0.8}),
    ("eucalyptus-diversicolor", "Eucalyptus diversicolor", "Karri", "Plantae", "TW-25", "tree", 60.0,
     {"adult_height_m": 60.0, "adult_height_m_range": [40.0, 80.0], "dbh_m": 1.5}),
    ("casuarina-cunninghamiana", "Casuarina cunninghamiana", "River oak", "Plantae", "TW-25", "tree", 25.0,
     {"adult_height_m": 25.0, "adult_height_m_range": [15.0, 35.0], "dbh_m": 0.7}),
    ("acacia-dealbata", "Acacia dealbata", "Silver wattle", "Plantae", "TW-25", "tree", 12.0,
     {"adult_height_m": 12.0, "adult_height_m_range": [6.0, 30.0], "dbh_m": 0.4}),
    # TW-26
    ("brachychiton-populneus", "Brachychiton populneus", "Kurrajong", "Plantae", "TW-26", "tree", 15.0,
     {"adult_height_m": 15.0, "adult_height_m_range": [8.0, 20.0], "dbh_m": 0.6}),
    ("araucaria-cunninghamii", "Araucaria cunninghamii", "Hoop pine", "Plantae", "TW-26", "tree", 40.0,
     {"adult_height_m": 40.0, "adult_height_m_range": [25.0, 50.0], "dbh_m": 1.0}),
    ("nothofagus-moorei", "Nothofagus moorei", "Antarctic beech", "Plantae", "TW-26", "tree", 30.0,
     {"adult_height_m": 30.0, "adult_height_m_range": [20.0, 40.0], "dbh_m": 1.2}),
    ("ficus-macrophylla", "Ficus macrophylla", "Moreton Bay fig", "Plantae", "TW-26", "tree", 25.0,
     {"adult_height_m": 25.0, "crown_diameter_m": 30.0, "dbh_m": 2.0}),
    ("ficus-virens", "Ficus virens", "Curtain fig", "Plantae", "TW-26", "tree", 25.0,
     {"adult_height_m": 25.0, "crown_diameter_m": 20.0, "dbh_m": 1.2}),
    ("melaleuca-quinquenervia", "Melaleuca quinquenervia", "Broad-leaved paperbark", "Plantae", "TW-26", "tree", 20.0,
     {"adult_height_m": 20.0, "adult_height_m_range": [8.0, 25.0], "dbh_m": 0.6}),
    ("licuala-ramsayi", "Licuala ramsayi", "Daintree fan palm", "Plantae", "TW-26", "tree", 10.0,
     {"adult_height_m": 10.0, "fan_diameter_m": 1.5}),
    ("archontophoenix-cunninghamiana", "Archontophoenix cunninghamiana", "Bangalow palm", "Plantae", "TW-26", "tree", 15.0,
     {"adult_height_m": 15.0, "adult_height_m_range": [8.0, 25.0]}),
    ("pandanus-tectorius", "Pandanus tectorius", "Coastal pandanus", "Plantae", "TW-26", "tree", 8.0,
     {"adult_height_m": 8.0, "crown_diameter_m": 6.0}),
    ("rhizophora-stylosa", "Rhizophora stylosa", "Red mangrove", "Plantae", "TW-26", "tree", 8.0,
     {"adult_height_m": 8.0, "stilt_root_spread_m": 4.0}),
    # TW-27 wildflowers and fungi
    ("wahlenbergia-gloriosa", "Wahlenbergia gloriosa", "Royal bluebell", "Plantae", "TW-27", "flora_small", 0.25,
     {"adult_height_m": 0.25, "adult_height_m_range": [0.10, 0.40]}),
    ("telopea-speciosissima", "Telopea speciosissima", "New South Wales waratah", "Plantae", "TW-27", "flora_small", 2.5,
     {"adult_height_m": 2.5, "adult_height_m_range": [1.5, 4.0]}),
    ("swainsona-formosa", "Swainsona formosa", "Sturt's desert pea", "Plantae", "TW-27", "flora_small", 0.20,
     {"adult_height_m": 0.20, "stem_spread_m": 1.0}),
    ("nuytsia-floribunda", "Nuytsia floribunda", "Western Australian Christmas tree", "Plantae", "TW-27", "tree", 8.0,
     {"adult_height_m": 8.0, "adult_height_m_range": [5.0, 10.0]}),
    ("doryanthes-excelsa", "Doryanthes excelsa", "Gymea lily", "Plantae", "TW-27", "flora_small", 4.0,
     {"scape_height_m": 4.0, "leaf_height_m": 1.5}),
    ("pterostylis-nutans", "Pterostylis nutans", "Nodding greenhood", "Plantae", "TW-27", "flora_small", 0.25,
     {"adult_height_m": 0.25, "adult_height_m_range": [0.12, 0.30]}),
    ("omphalotus-nidiformis", "Omphalotus nidiformis", "Ghost fungus", "Fungi", "TW-27", "fungus", 0.15,
     {"cap_diameter_m": 0.15, "cap_diameter_m_range": [0.08, 0.25], "bioluminescence_nm": 530}),
    ("mycena-interrupta", "Mycena interrupta", "Pixie's parasol", "Fungi", "TW-27", "fungus", 0.04,
     {"fruiting_height_m": 0.04, "cap_diameter_m": 0.02}),
]


def _rows_to_taxa() -> dict[str, dict]:
    taxa: dict[str, dict] = {}
    for slug, scientific, vernacular, kingdom, packet, cite, primary, dims in ROWS:
        if slug in taxa:
            raise RuntimeError(f"duplicate handbook slug {slug}")
        dimensions = dict(dims)
        dimensions["primary_extent_m"] = primary
        taxa[slug] = {
            "scientific_name": scientific,
            "vernacular_en": vernacular,
            "kingdom": kingdom,
            "packet": packet,
            "citation_id": cite,
            "dimensions_si": dimensions,
        }
    return taxa


TAXA: dict[str, dict] = _rows_to_taxa()


def expected_taxon_slugs() -> list[str]:
    data = json.loads(PACKETS.read_text(encoding="utf-8"))
    slugs: list[str] = []
    seen: set[str] = set()
    for packet in data["packets"]:
        if packet.get("id") == "TW-00":
            continue
        for raw in packet.get("owned_paths", []):
            norm = raw.replace("\\", "/").rstrip("/")
            if norm.endswith("/**"):
                norm = norm[: -len("/**")]
            lower = norm.lower()
            if "/eco-intent/" not in lower and not lower.startswith("c:/github/eco-intent/"):
                continue
            slug = norm.split("/")[-1]
            if not slug or slug in seen:
                continue
            # Wave 4 eco-intent paths are the 7 terrains and 7 waters, including
            # southern-ocean-cliff-surf, which does not end in a water suffix.
            if int(packet.get("wave", -1)) == 4:
                continue
            seen.add(slug)
            slugs.append(slug)
    return slugs


def _get_json(url: str, timeout: float) -> dict:
    req = urllib.request.Request(url, headers={"User-Agent": "webizen-tw00-trait-cache/1.0"})
    with urllib.request.urlopen(req, timeout=timeout) as response:
        return json.loads(response.read().decode("utf-8"))


def ala_name_match(scientific: str, timeout: float = 8.0) -> dict:
    query = urllib.parse.quote(scientific)
    url = f"https://api.ala.org.au/namematching/api/search?q={query}"
    try:
        payload = _get_json(url, timeout)
    except (urllib.error.URLError, TimeoutError, json.JSONDecodeError, OSError) as exc:
        return {"status": "unavailable", "error": str(exc)}
    if not isinstance(payload, dict):
        return {"status": "unexpected", "error": "ALA payload was not an object"}
    return {
        "status": "matched" if payload.get("success") or payload.get("scientificName") else "unmatched",
        "scientific_name": payload.get("scientificName"),
        "authorship": payload.get("scientificNameAuthorship"),
        "rank": payload.get("rank"),
        "family": payload.get("family"),
        "order": payload.get("order"),
        "kingdom": payload.get("kingdom"),
        "match_type": payload.get("matchType"),
        "taxon_concept_id": payload.get("taxonConceptID"),
        "vernacular": payload.get("vernacularName"),
    }


def build_record(slug: str, ala: dict | None) -> dict:
    spec = TAXA[slug]
    scientific = spec["scientific_name"]
    quoted = urllib.parse.quote(scientific)
    record = {
        "schema": "webizen.trait-cache/v1",
        "slug": slug,
        "scientific_name": scientific,
        "vernacular_en": spec["vernacular_en"],
        "kingdom": spec["kingdom"],
        "packet": spec["packet"],
        "dimensions_si": spec["dimensions_si"],
        "dimension_provenance": "published_australian_handbook_fallback",
        "measurement_kind": "adult_typical_midpoint_for_rigging",
        "citation": CITATIONS[spec["citation_id"]],
        "not_a_raw_database_extract": True,
        "search_links": {
            "ala": f"https://bie.ala.org.au/search?q={quoted}",
            "afd_or_apni_search": f"https://biodiversity.org.au/afd/search?search={quoted}",
        },
        "identifiers": {"ala_namematching": ala or {"status": "not_fetched"}},
        "privacy": "Public taxon traits only. No residential coordinates.",
    }
    if slug == "canis-lupus-familiaris-border-collie":
        record["identifiers"]["concept_caution"] = (
            "ALA/AFD folds the dog binomial onto Canis familiaris and may return the vernacular Dingo. "
            "That concept is not this companion. Rigging dimensions stay the TW-01 short-coated Border Collie "
            "figures (withers 0.51 m, mass 19 kg). The dingo taxon is canis-dingo."
        )
    return record


def write_cache(live: bool, timeout: float) -> dict:
    expected = expected_taxon_slugs()
    missing = [slug for slug in expected if slug not in TAXA]
    extra = [slug for slug in TAXA if slug not in expected]
    if missing or extra or len(expected) != 137:
        raise SystemExit(
            f"taxon table drift: expected {len(expected)} packet slugs, handbook {len(TAXA)}, "
            f"missing={missing[:8]} extra={extra[:8]}"
        )
    CACHE.mkdir(parents=True, exist_ok=True)
    live_ok = False
    if live:
        probe = ala_name_match("Macropus giganteus", timeout=timeout)
        live_ok = probe.get("status") == "matched"
    written = 0
    matched = 0
    for slug in expected:
        ala = None
        if live_ok:
            ala = ala_name_match(TAXA[slug]["scientific_name"], timeout=timeout)
            if ala.get("status") == "matched":
                matched += 1
        path = CACHE / f"{slug}.json"
        path.write_text(json.dumps(build_record(slug, ala), indent=2) + "\n", encoding="utf-8")
        written += 1
    summary = {
        "written": written,
        "live_ala": live_ok,
        "ala_matched": matched,
        "provenance": "published_australian_handbook_fallback",
    }
    (CACHE / "_cohort-index.json").write_text(
        json.dumps({"schema": "webizen.trait-cache-index/v1", "count": written, "slugs": expected, **summary}, indent=2) + "\n",
        encoding="utf-8",
    )
    return summary


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Write trait-cache JSON for the 137 expansion taxa")
    parser.add_argument("--offline", action="store_true", help="Handbook dimensions only; do not call ALA")
    parser.add_argument("--live", action="store_true", help="Merge ALA name matches when the API answers")
    parser.add_argument("--timeout", type=float, default=8.0)
    args = parser.parse_args(argv)
    live = args.live and not args.offline
    # Default is offline-first handbook write. Pass --live to attempt ALA.
    summary = write_cache(live=live, timeout=args.timeout)
    print(json.dumps(summary))
    return 0


if __name__ == "__main__":
    sys.exit(main())
