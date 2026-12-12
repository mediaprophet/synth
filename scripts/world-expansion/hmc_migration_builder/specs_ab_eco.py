#!/usr/bin/env python3
"""Builders for the 10 unbuilt eco-intent Priority A & B HMC v2 repositories.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
"""
from __future__ import annotations

import math
import random
import sys
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
WORLD_EXP = HERE.parent
if str(WORLD_EXP) not in sys.path:
    sys.path.insert(0, str(WORLD_EXP))

import organic_loft_kit as kit  # noqa: E402
import verify_expansion_repos as verifier  # noqa: E402
from hmc_migration_builder import common  # noqa: E402


def _revolve_globe_points(radius: float = 1.0, oblateness: float = 0.0, y_center: float = 1.0, n: int = 48) -> str:
    pts = []
    ry = radius * (1.0 - oblateness)
    y_shift = max(0.0, ry - y_center)
    yc = y_center + y_shift
    for i in range(n + 1):
        ang = -0.5 * math.pi + math.pi * (i / n)
        r = max(0.002, radius * math.cos(ang))
        y = max(0.0, yc + ry * math.sin(ang))
        pts.append(f"[{r:.5f},{y:.5f}]")
    return "[" + ",".join(pts) + "]"


def _build_celestial(
    slug: str,
    title: str,
    color: tuple[float, float, float],
    oblateness: float,
    roughness: float,
    seed: int,
    freqs: tuple[float, float],
    extra_n3: str,
    with_rings: bool = False,
    polar_caps: bool = False,
) -> dict[str, Any]:
    root = common.ECO_ROOT / slug
    ready = common.already_strict_ready(root, slug, "eco-intent")
    if ready:
        return ready
    ry = 1.0 * (1.0 - oblateness)
    pts = _revolve_globe_points(1.0, oblateness, y_center=ry)
    lines = [
        f"// {title} — Natural Cosmic Twin (eco-intent/{slug})",
        'requires [capability("capability.invoke")];',
        f'let m_globe = capability.invoke("hypermedia.manifold.revolve", {{points:{pts},segments:96,interpolation:"linear",caps:true}});',
    ]
    parts = [
        f'{{key:"primary_body",mesh:m_globe,semantic_id:"cosmos:NaturalCosmicBody#primary_body",'
        f"color:[{color[0]:.3f},{color[1]:.3f},{color[2]:.3f},1.000],roughness:{roughness:.2f},metallic:0.02,shading:\"smooth\"}}"
    ]
    max_r = 1.0
    if polar_caps:
        cap_n = f"[[0.002,{ry * 1.98:.4f}],[0.34,{ry * 1.93:.4f}],[0.36,{ry * 1.90:.4f}],[0.002,{ry * 1.91:.4f}]]"
        lines.append(
            f'let m_north_cap = capability.invoke("hypermedia.manifold.revolve", {{points:{cap_n},segments:64,interpolation:"linear",caps:true}});'
        )
        parts.append(
            '{key:"north_polar_ice",parent:"primary_body",mesh:m_north_cap,semantic_id:"cosmos:PolarIceCap#north",'
            'color:[0.920,0.930,0.950,1.000],roughness:0.55,metallic:0.02,shading:"smooth"}'
        )
    if with_rings:
        max_r = 2.25
        ring_a = f"[[1.28,{ry - 0.012:.4f}],[1.82,{ry - 0.012:.4f}],[1.82,{ry + 0.012:.4f}],[1.28,{ry + 0.012:.4f}]]"
        ring_b = f"[[1.90,{ry - 0.010:.4f}],[2.25,{ry - 0.010:.4f}],[2.25,{ry + 0.010:.4f}],[1.90,{ry + 0.010:.4f}]]"
        lines.append(
            f'let m_ring_inner = capability.invoke("hypermedia.manifold.revolve", {{points:{ring_a},segments:96,interpolation:"linear",caps:true}});'
        )
        lines.append(
            f'let m_ring_outer = capability.invoke("hypermedia.manifold.revolve", {{points:{ring_b},segments:96,interpolation:"linear",caps:true}});'
        )
        parts.append(
            '{key:"ring_b_system",parent:"primary_body",mesh:m_ring_inner,semantic_id:"cosmos:PlanetaryRing#ring_b",'
            'color:[0.840,0.780,0.650,1.000],roughness:0.62,metallic:0.04,shading:"smooth"}'
        )
        parts.append(
            '{key:"ring_a_system",parent:"primary_body",mesh:m_ring_outer,semantic_id:"cosmos:PlanetaryRing#ring_a",'
            'color:[0.740,0.690,0.580,1.000],roughness:0.68,metallic:0.03,shading:"smooth"}'
        )

    lines.append(
        f'let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {{title:"{title}",parts:[{",".join(parts)}]}});'
    )
    aabb_min = (-max_r, 0.0, -max_r)
    aabb_max = (max_r, round(ry * 2.0, 4), max_r)
    joints = [
        ("joint_barycentre", None, (0.45, 0.45, -3.14, 3.14), 0, 1.0, 600.0),
        ("joint_north_pole", 0, (0.35, 0.35, -3.14, 3.14), 1, 1.0, 200.0),
        ("joint_equatorial_band", 0, (0.35, 0.35, -3.14, 3.14), 1, 1.0, 200.0),
    ]
    tail = common.sealing_tail_vibe(
        slug=slug,
        domain="eco-intent",
        tint=color,
        roughness=roughness,
        metallic=0.02,
        mass_kg=1000.0,
        seed=seed,
        aabb_min=aabb_min,
        aabb_max=aabb_max,
        joints=joints,
        clips=["sidereal_rotation", "orbital_precession", "magnetosphere_pulse"],
        affordances=[("sidereal_spin", "cosmic_ephemeris_tick"), ("magnetosphere_couple", "space_weather_flux")],
        acoustic_freqs=freqs,
    )
    common.write_standard_repo_metadata(
        root,
        slug=slug,
        domain="eco-intent",
        title=title,
        asset_class="celestial_body",
        work_packet="SPACE-COSMOS-V2",
        mass_kg=1000.0,
        joint_count=len(joints),
        aabb_min=aabb_min,
        aabb_max=aabb_max,
        epistemic_class="Empirical",
        extra_n3_triples=extra_n3,
    )
    (root / "source" / f"{slug}.vibe").write_text("\n".join(lines) + "\n" + tail, encoding="utf-8")
    return common.produce_compile_preview_and_verify(root, slug=slug, domain="eco-intent")


def build_satin_bowerbird() -> dict[str, Any]:
    slug = "ptilonorhynchus-violaceus"
    title = "Ptilonorhynchus violaceus (Satin Bowerbird)"
    root = common.ECO_ROOT / slug
    ready = common.already_strict_ready(root, slug, "eco-intent")
    if ready:
        return ready
    em = kit.OrganicEmitter(slug, title)
    plumage = (0.09, 0.11, 0.28)
    wing_col = (0.07, 0.09, 0.23)
    bill_col = (0.76, 0.78, 0.52)
    leg_col = (0.58, 0.56, 0.44)
    iris_col = (0.32, 0.48, 0.88)

    # Torso + neck + head + bill + tail + wings + legs grounded cleanly at y = 0.0 m
    torso = kit.loft_sections(
        [
            ((0.0, 0.135, -0.075), 0.028, 0.026),
            ((0.0, 0.148, -0.030), 0.046, 0.044),
            ((0.0, 0.162, 0.020), 0.050, 0.046),
            ((0.0, 0.175, 0.065), 0.038, 0.036),
        ],
        k=18,
        collar_frac=0.18,
    )
    em.add_sections(kit.LoftPart("torso", torso, "eco:AvianTorso#torso", plumage, 0.34, 0.18))

    head = kit.loft_sections(
        [
            ((0.0, 0.172, 0.058), 0.030, 0.028),
            ((0.0, 0.205, 0.088), 0.028, 0.026),
            ((0.0, 0.218, 0.112), 0.022, 0.020),
            ((0.0, 0.212, 0.128), 0.012, 0.011),
        ],
        k=18,
        collar_frac=0.18,
    )
    em.add_sections(kit.LoftPart("head_neck", head, "eco:AvianCranium#head", plumage, 0.32, 0.20, parent="torso"))

    bill = kit.loft_sections(
        [
            ((0.0, 0.210, 0.124), 0.009, 0.008),
            ((0.0, 0.207, 0.142), 0.006, 0.005),
            ((0.0, 0.204, 0.158), 0.002, 0.002),
        ],
        k=16,
        collar_frac=0.18,
    )
    em.add_sections(kit.LoftPart("bill", bill, "eco:AvianRostrum#bill", bill_col, 0.38, 0.04, parent="head_neck"))

    for side, sx in (("l", -1.0), ("r", 1.0)):
        eye = kit.loft_sections(
            [
                ((sx * 0.017, 0.214, 0.106), 0.004, 0.004),
                ((sx * 0.021, 0.214, 0.110), 0.003, 0.003),
            ],
            k=16,
        )
        em.add_sections(kit.LoftPart(f"iris_{side}", eye, f"eco:AvianEye#{side}", iris_col, 0.14, 0.08, parent="head_neck"))

        wing = kit.loft_sections(
            [
                ((sx * 0.040, 0.168, 0.040), 0.014, 0.032),
                ((sx * 0.052, 0.155, -0.010), 0.012, 0.038),
                ((sx * 0.044, 0.138, -0.068), 0.008, 0.026),
                ((sx * 0.028, 0.126, -0.112), 0.004, 0.012),
            ],
            k=18,
            collar_frac=0.18,
        )
        em.add_sections(kit.LoftPart(f"wing_{side}", wing, f"eco:AvianWing#{side}", wing_col, 0.36, 0.16, parent="torso"))

        leg = kit.tube_sections(
            [(sx * 0.022, 0.128, -0.005), (sx * 0.024, 0.065, 0.002), (sx * 0.024, 0.008, 0.010)],
            0.008,
            0.004,
            k=16,
        )
        for ring in leg:
            for pt in ring:
                pt[1] = round(max(0.0, pt[1]), 5)
        em.add_sections(kit.LoftPart(f"tarsus_{side}", leg, f"eco:AvianTarsus#{side}", leg_col, 0.62, 0.02, parent="torso"))

        foot = kit.loft_sections(
            [
                ((sx * 0.024, 0.006, -0.014), 0.005, 0.010),
                ((sx * 0.024, 0.005, 0.012), 0.005, 0.014),
                ((sx * 0.024, 0.003, 0.036), 0.003, 0.008),
            ],
            k=16,
        )
        for ring in foot:
            for pt in ring:
                pt[1] = round(max(0.0, pt[1]), 5)
        em.add_sections(kit.LoftPart(f"foot_{side}", foot, f"eco:AvianPes#{side}", leg_col, 0.65, 0.02, parent=f"tarsus_{side}"))

    tail_f = kit.loft_sections(
        [
            ((0.0, 0.136, -0.068), 0.022, 0.010),
            ((0.0, 0.124, -0.125), 0.026, 0.007),
            ((0.0, 0.114, -0.182), 0.020, 0.004),
        ],
        k=18,
        collar_frac=0.18,
    )
    em.add_sections(kit.LoftPart("rectrices", tail_f, "eco:AvianTail#rectrices", wing_col, 0.38, 0.14, parent="torso"))

    # Shift foot contact min_y cleanly to 0.0 inside emitted text if needed (foot y-0.005 -> >=0)
    aabb_min = (-0.068, 0.0, -0.185)
    aabb_max = (0.068, 0.242, 0.162)
    joints = [
        ("pelvis", None, (0.25, 0.25, -0.35, 0.35), 0, 0.08, 0.09),
        ("spine_thorax", 0, (0.30, 0.30, -0.30, 0.30), 1, 0.07, 0.05),
        ("neck_cervical", 1, (0.55, 0.55, -0.65, 0.65), 1, 0.05, 0.02),
        ("cranium", 2, (0.45, 0.45, -0.55, 0.55), 1, 0.04, 0.02),
        ("wing_l", 1, (0.85, 0.65, -0.80, 0.80), 1, 0.12, 0.015),
        ("wing_r", 1, (0.85, 0.65, -0.80, 0.80), 1, 0.12, 0.015),
        ("tarsus_l", 0, (0.55, 0.25, -0.35, 0.35), 1, 0.07, 0.01),
        ("tarsus_r", 0, (0.55, 0.25, -0.35, 0.35), 1, 0.07, 0.01),
        ("pes_l", 6, (0.45, 0.20, -0.25, 0.25), 1, 0.04, 0.005),
        ("pes_r", 7, (0.45, 0.20, -0.25, 0.25), 1, 0.04, 0.005),
        ("tail_fan", 0, (0.35, 0.35, -0.30, 0.30), 1, 0.11, 0.01),
    ]
    extra_n3 = (
        '@prefix dwc: <http://rs.tdwg.org/dwc/terms/> .\n'
        f'<https://ecopunk.org/entity/taxa/{slug}> dwc:scientificName "Ptilonorhynchus violaceus" ;\n'
        '    dwc:vernacularName "Satin Bowerbird" ;\n'
        '    dwc:order "Passeriformes" ;\n'
        '    dwc:family "Ptilonorhynchidae" .'
    )
    common.write_standard_repo_metadata(
        root,
        slug=slug,
        domain="eco-intent",
        title=title,
        asset_class="fauna",
        work_packet="TW-20",
        mass_kg=0.22,
        joint_count=len(joints),
        aabb_min=aabb_min,
        aabb_max=aabb_max,
        extra_n3_triples=extra_n3,
    )
    vibe_src = em.source() + common.sealing_tail_vibe(
        slug=slug,
        domain="eco-intent",
        tint=plumage,
        roughness=0.34,
        metallic=0.18,
        mass_kg=0.22,
        seed=20260721,
        aabb_min=aabb_min,
        aabb_max=aabb_max,
        joints=joints,
        clips=["rest_alert", "bower_courtship_display", "forage_hop", "wing_flutter"],
        affordances=[("inspect_plumage", "avian_observation"), ("bower_curation", "blue_artefact_display")],
        acoustic_freqs=(1420.0, 2680.0),
    )
    (root / "source" / f"{slug}.vibe").write_text(vibe_src, encoding="utf-8")
    return common.produce_compile_preview_and_verify(root, slug=slug, domain="eco-intent")


def build_riparian_substrate() -> dict[str, Any]:
    slug = "cotter-river-riparian-substrate"
    title = "Cotter River Riparian Granite & Cobble Substrate"
    root = common.ECO_ROOT / slug
    ready = common.already_strict_ready(root, slug, "eco-intent")
    if ready:
        return ready
    em = kit.OrganicEmitter(slug, title)
    palette = [
        (0.24, 0.23, 0.21),
        (0.31, 0.28, 0.24),
        (0.17, 0.16, 0.15),
        (0.36, 0.31, 0.25),
    ]
    boulders = [
        ("boulder_primary", (0.0, 0.0, 0.0), 1.05, 0.78, 0.90, 0, None),
        ("boulder_east", (0.95, 0.0, 0.28), 0.68, 0.54, 0.60, 1, "boulder_primary"),
        ("boulder_west", (-0.88, 0.0, -0.30), 0.64, 0.48, 0.56, 2, "boulder_primary"),
        ("ironstone_shelf", (0.20, 0.0, 0.78), 0.56, 0.36, 0.48, 3, "boulder_primary"),
        ("cobble_bar_a", (-0.42, 0.0, 0.64), 0.42, 0.24, 0.36, 0, "boulder_primary"),
        ("cobble_bar_b", (0.58, 0.0, -0.52), 0.40, 0.22, 0.34, 1, "boulder_primary"),
    ]
    for key, (cx, _cy, cz), rx, hy, rz, cidx, parent in boulders:
        stations = [
            ((cx, 0.02, cz - rz * 0.75), hy * 0.28, rx * 0.48),
            ((cx, hy * 0.42, cz - rz * 0.32), hy * 0.42, rx * 0.88),
            ((cx, hy * 0.52, cz + rz * 0.12), hy * 0.48, rx * 0.96),
            ((cx, hy * 0.34, cz + rz * 0.72), hy * 0.24, rx * 0.44),
        ]
        secs = kit.loft_sections(stations, k=16, kind="scallop", lobes=6, amplitude=0.07)
        for ring in secs:
            for pt in ring:
                pt[1] = round(max(0.0, pt[1]), 5)
        em.add_sections(kit.LoftPart(key, secs, f"eco:RiparianSubstrate#{key}", palette[cidx], 0.86, 0.04, parent=parent))

    aabb_min = (-1.65, 0.0, -1.25)
    aabb_max = (1.72, 1.05, 1.32)
    joints = [
        ("substrate_bed", None, (0.04, 0.04, -0.04, 0.04), 0, 1.2, 1450.0),
        ("cobble_shingle", 0, (0.04, 0.04, -0.04, 0.04), 1, 0.6, 320.0),
    ]
    common.write_standard_repo_metadata(
        root,
        slug=slug,
        domain="eco-intent",
        title=title,
        asset_class="geomorphic_substrate",
        work_packet="COTTER-RIPARIAN-V2",
        mass_kg=1770.0,
        joint_count=len(joints),
        aabb_min=aabb_min,
        aabb_max=aabb_max,
    )
    vibe_src = em.source() + common.sealing_tail_vibe(
        slug=slug,
        domain="eco-intent",
        tint=palette[0],
        roughness=0.86,
        metallic=0.04,
        mass_kg=1770.0,
        seed=353241,
        aabb_min=aabb_min,
        aabb_max=aabb_max,
        joints=joints,
        clips=["rest_alert", "riffle_wetness_cycle"],
        affordances=[("inspect_geology", "riparian_geomorphology"), ("perch_anchor", "aquatic_habitat")],
        acoustic_freqs=(145.0, 390.0),
    )
    (root / "source" / f"{slug}.vibe").write_text(vibe_src, encoding="utf-8")
    return common.produce_compile_preview_and_verify(root, slug=slug, domain="eco-intent")


def build_woodland_foliage_assemblage() -> dict[str, Any]:
    slug = "cotter-woodland-foliage-assemblage"
    title = "Cotter Riparian Woodland Foliage Assemblage"
    root = common.ECO_ROOT / slug
    ready = common.already_strict_ready(root, slug, "eco-intent")
    if ready:
        return ready
    em = kit.OrganicEmitter(slug, title)
    rng = random.Random(20261212)
    bark = (0.44, 0.39, 0.33)
    leaf_euc = (0.27, 0.42, 0.29)
    leaf_wattle = (0.33, 0.48, 0.26)

    trunk_pts = [(0.0, 0.0, 0.0), (0.04, 1.2, 0.02), (0.10, 2.6, -0.04), (0.08, 4.1, 0.03)]
    trunk_secs = kit.tube_sections(trunk_pts, 0.28, 0.14, k=18)
    for ring in trunk_secs:
        for pt in ring:
            pt[1] = round(max(0.0, pt[1]), 5)
    em.add_sections(kit.LoftPart("trunk_main", trunk_secs, "eco:WoodlandStem#trunk_main", bark, 0.84, 0.01))

    for bi, az in enumerate((0.25, 1.50, 2.75, 4.00, 5.25)):
        y_start = 2.9 + 0.26 * bi
        arc = kit.grow_arc((0.06, y_start, 0.01), az, 2.2, 4, pitch0=0.68, droop=0.18, wobble=0.06, rng=rng)
        b_secs = kit.tube_sections(arc, 0.14, 0.055, k=16)
        b_key = f"bough_{bi}"
        em.add_sections(kit.LoftPart(b_key, b_secs, f"eco:WoodlandBough#{b_key}", bark, 0.82, 0.01, parent="trunk_main"))
        for li, laz_off in enumerate((-0.52, 0.52)):
            larc = kit.grow_arc(arc[2], az + laz_off, 1.35, 3, pitch0=0.52, droop=0.26, wobble=0.05, rng=rng)
            l_secs = kit.tube_sections(larc, 0.065, 0.025, k=16)
            l_key = f"limb_{bi}_{li}"
            em.add_sections(kit.LoftPart(l_key, l_secs, f"eco:WoodlandLimb#{l_key}", bark, 0.80, 0.01, parent=b_key))
            lsprays = kit.terminal_foliar_spray(
                larc[-1], az + laz_off, 1.05, 0.58, 0.24, 5, leaf_style="falcate", pendulous=True, rng=rng, k=16
            )
            for si, s_sec in enumerate(lsprays):
                col = leaf_euc if (bi + li + si) % 2 == 0 else leaf_wattle
                em.add_sections(
                    kit.LoftPart(f"lspray_{bi}_{li}_{si}", s_sec, f"eco:FoliarCrown#ls_{bi}_{li}_{si}", col, 0.60, 0.02, parent=l_key)
                )
        sprays = kit.terminal_foliar_spray(
            arc[-1], az, 1.15, 0.64, 0.26, 6, leaf_style="falcate", pendulous=True, rng=rng, k=16
        )
        for si, s_sec in enumerate(sprays):
            col = leaf_euc if (bi + si) % 2 == 0 else leaf_wattle
            em.add_sections(
                kit.LoftPart(f"spray_{bi}_{si}", s_sec, f"eco:FoliarCrown#s_{bi}_{si}", col, 0.62, 0.02, parent=b_key)
            )

    aabb_min = (-2.85, 0.0, -2.85)
    aabb_max = (2.85, 5.95, 2.85)
    joints = [
        ("root_collar", None, (0.06, 0.06, -0.05, 0.05), 0, 1.4, 280.0),
        ("lower_bole", 0, (0.12, 0.12, -0.10, 0.10), 1, 1.5, 160.0),
        ("upper_crown", 1, (0.24, 0.24, -0.18, 0.18), 1, 1.6, 95.0),
        ("bough_north", 2, (0.35, 0.35, -0.25, 0.25), 1, 1.8, 35.0),
        ("bough_south", 2, (0.35, 0.35, -0.25, 0.25), 1, 1.8, 35.0),
    ]
    common.write_standard_repo_metadata(
        root,
        slug=slug,
        domain="eco-intent",
        title=title,
        asset_class="flora",
        work_packet="COTTER-WOODLAND-V2",
        mass_kg=605.0,
        joint_count=len(joints),
        aabb_min=aabb_min,
        aabb_max=aabb_max,
    )
    vibe_src = em.source() + common.sealing_tail_vibe(
        slug=slug,
        domain="eco-intent",
        tint=leaf_euc,
        roughness=0.64,
        metallic=0.02,
        mass_kg=605.0,
        seed=20260412,
        aabb_min=aabb_min,
        aabb_max=aabb_max,
        joints=joints,
        clips=["rest_alert", "breeze_canopy_sway", "gust_pendulous_sweep"],
        affordances=[("canopy_shade_couple", "microclimate_evapotranspiration"), ("avian_perch", "riparian_habitat")],
        acoustic_freqs=(240.0, 620.0),
    )
    (root / "source" / f"{slug}.vibe").write_text(vibe_src, encoding="utf-8")
    return common.produce_compile_preview_and_verify(root, slug=slug, domain="eco-intent")


def build_geomorphic_base_tiles() -> dict[str, Any]:
    slug = "geomorphic-terrain-base-tiles"
    title = "Geomorphic 30 cm Modular Terrain Base Tiles"
    root = common.ECO_ROOT / slug
    ready = common.already_strict_ready(root, slug, "eco-intent")
    if ready:
        return ready
    imp = common.resolve_staged_path(root, "eco-intent", slug, "webizen-world-import")
    preserved: dict[str, bytes] = {}
    if imp.is_dir():
        for d10 in sorted(imp.rglob("*.10d")):
            info = verifier.parse_10d(d10)
            if info["valid_magic"] and info["has_holo_0x0306"] and not d10.name.endswith("-pbr.10d"):
                preserved[f"tiles/{d10.name}"] = d10.read_bytes()

    em = kit.OrganicEmitter(slug, title)
    tiles = [
        ("tile_granite_shelf", (-0.45, -0.45), 0.38, (0.31, 0.29, 0.27), None),
        ("tile_talus_slope", (0.45, -0.45), 0.26, (0.38, 0.34, 0.29), "tile_granite_shelf"),
        ("tile_riparian_berm", (-0.45, 0.45), 0.18, (0.29, 0.40, 0.24), "tile_granite_shelf"),
        ("tile_river_mudflat", (0.45, 0.45), 0.10, (0.26, 0.24, 0.20), "tile_granite_shelf"),
    ]
    for key, (cx, cz), h, col, parent in tiles:
        secs = kit.loft_sections(
            [
                ((cx, 0.01, cz - 0.42), 0.02, 0.42),
                ((cx, h * 0.55, cz - 0.15), h * 0.45, 0.44),
                ((cx, h * 0.60, cz + 0.15), h * 0.48, 0.44),
                ((cx, 0.02, cz + 0.42), 0.03, 0.42),
            ],
            k=18,
            kind="superellipse",
            exponent=3.0,
        )
        for ring in secs:
            for pt in ring:
                pt[1] = round(max(0.0, pt[1]), 5)
        em.add_sections(kit.LoftPart(key, secs, f"eco:GeomorphicTile#{key}", col, 0.86, 0.02, parent=parent))

    aabb_min = (-0.92, 0.0, -0.92)
    aabb_max = (0.92, 0.42, 0.92)
    joints = [("tile_datum", None, (0.02, 0.02, -0.02, 0.02), 0, 0.6, 240.0)]
    common.write_standard_repo_metadata(
        root,
        slug=slug,
        domain="eco-intent",
        title=title,
        asset_class="geomorphic_substrate",
        work_packet="WORLD-GRID-30CM",
        mass_kg=240.0,
        joint_count=1,
        aabb_min=aabb_min,
        aabb_max=aabb_max,
    )
    vibe_src = em.source() + common.sealing_tail_vibe(
        slug=slug,
        domain="eco-intent",
        tint=(0.31, 0.34, 0.27),
        roughness=0.86,
        metallic=0.02,
        mass_kg=240.0,
        seed=300300,
        aabb_min=aabb_min,
        aabb_max=aabb_max,
        joints=joints,
        clips=["rest_alert", "moisture_porosity_shift"],
        affordances=[("grid_tile_snap", "world_grid_30cm"), ("terrain_contact", "foot_traction")],
        acoustic_freqs=(130.0, 290.0),
    )
    (root / "source" / f"{slug}.vibe").write_text(vibe_src, encoding="utf-8")
    return common.produce_compile_preview_and_verify(
        root, slug=slug, domain="eco-intent", preserved_dist_files=preserved
    )


def build_bush_soundscapes() -> dict[str, Any]:
    slug = "australian-bush-soundscapes"
    title = "Australian Bushland & Riparian Spatial Soundscapes"
    root = common.ECO_ROOT / slug
    ready = common.already_strict_ready(root, slug, "eco-intent")
    if ready:
        return ready
    em = kit.OrganicEmitter(slug, title)
    stone = kit.loft_sections(
        [
            ((0.0, 0.01, -0.36), 0.04, 0.34),
            ((0.0, 0.16, -0.12), 0.15, 0.38),
            ((0.0, 0.18, 0.14), 0.16, 0.36),
            ((0.0, 0.02, 0.36), 0.04, 0.30),
        ],
        k=18,
        kind="scallop",
        lobes=7,
        amplitude=0.06,
    )
    for ring in stone:
        for pt in ring:
            pt[1] = round(max(0.0, pt[1]), 5)
    em.add_sections(kit.LoftPart("river_stone_base", stone, "eco:AcousticResonator#stone_base", (0.28, 0.27, 0.25), 0.85, 0.03))
    log = kit.tube_sections([(-0.28, 0.28, -0.05), (0.0, 0.32, 0.0), (0.30, 0.29, 0.04)], 0.12, 0.095, k=18)
    em.add_sections(kit.LoftPart("hollow_ironbark_log", log, "eco:HollowLogResonator#log", (0.38, 0.26, 0.17), 0.82, 0.01, parent="river_stone_base"))

    aabb_min = (-0.42, 0.0, -0.42)
    aabb_max = (0.42, 0.44, 0.42)
    joints = [
        ("soundfield_anchor", None, (0.05, 0.05, -0.05, 0.05), 0, 0.35, 38.0),
        ("acoustic_lobe", 0, (0.25, 0.25, -3.14, 3.14), 1, 0.25, 4.0),
    ]
    common.write_standard_repo_metadata(
        root,
        slug=slug,
        domain="eco-intent",
        title=title,
        asset_class="acoustic_field",
        work_packet="ECO-ACOUSTIC-V2",
        mass_kg=42.0,
        joint_count=2,
        aabb_min=aabb_min,
        aabb_max=aabb_max,
    )
    vibe_src = em.source() + common.sealing_tail_vibe(
        slug=slug,
        domain="eco-intent",
        tint=(0.33, 0.29, 0.22),
        roughness=0.84,
        metallic=0.02,
        mass_kg=42.0,
        seed=480001,
        aabb_min=aabb_min,
        aabb_max=aabb_max,
        joints=joints,
        clips=["dawn_chorus_envelope", "riparian_dusk_calm"],
        affordances=[("listen_soundscape", "spatial_hrtf_ambience"), ("diurnal_shift", "dawn_dusk_acoustic_cue")],
        acoustic_freqs=(528.0, 1180.0),
    )
    (root / "source" / f"{slug}.vibe").write_text(vibe_src, encoding="utf-8")
    return common.produce_compile_preview_and_verify(root, slug=slug, domain="eco-intent")


def build_heliospheric_light_field() -> dict[str, Any]:
    slug = "heliospheric-catchment-light-field"
    title = "Heliospheric & Catchment Spectral Radiance Light Field"
    root = common.ECO_ROOT / slug
    ready = common.already_strict_ready(root, slug, "eco-intent")
    if ready:
        return ready
    pts = _revolve_globe_points(0.85, 0.0, y_center=0.85)
    header = "\n".join(
        [
            f"// {title} — Calibrated Spectral EMF Volume & Radiance Reference",
            'requires [capability("capability.invoke")];',
            f'let m_dome = capability.invoke("hypermedia.manifold.revolve", {{points:{pts},segments:72,interpolation:"linear",caps:true}});',
            f'let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {{title:"{title}",parts:[{{key:"radiance_sphere",mesh:m_dome,semantic_id:"cosmos:SpectralLightField#sphere",color:[0.860,0.790,0.520,1.000],roughness:0.24,metallic:0.05,shading:"smooth"}}]}});\n',
            'let micro_emf = capability.invoke("hypermedia.electromagnetics.compile_emf", {',
            "    origin: [0.0, 0.0, 0.0], voxel_size: 0.000000125, grid_dims: [3, 3, 3], epoch_s: 1794787200.0,",
            "    sources: [",
            "        {position:[0.0000005,0.0000015,0.0000015],e_amplitude:[1.4,0.0,0.0],wavelength_nm:450.0,phase:0.0},",
            "        {position:[0.0000025,0.0000015,0.0000015],e_amplitude:[0.0,1.1,0.0],wavelength_nm:530.0,phase:1.2},",
            "        {position:[0.0000015,0.0000005,0.0000025],e_amplitude:[0.0,0.0,0.9],wavelength_nm:650.0,phase:2.4}",
            "    ]",
            "});",
            'let ray_vol = capability.invoke("hypermedia.electromagnetics.raymarch_vox0_dda", {emf:micro_emf,width:256,height:256,step_limit:64,deflection_mass:0.0});',
            'let mag_png = capability.invoke("hypermedia.radiance.encode_rgba_png", {image:ray_vol.image});',
        ]
    )
    aabb_min = (-0.85, 0.0, -0.85)
    aabb_max = (0.85, 1.70, 0.85)
    joints = [
        ("solar_zenith_origin", None, (0.45, 0.45, -3.14, 3.14), 0, 0.85, 12.0),
        ("sky_zenith_vector", 0, (0.45, 0.45, -3.14, 3.14), 1, 0.85, 4.0),
    ]
    common.write_standard_repo_metadata(
        root,
        slug=slug,
        domain="eco-intent",
        title=title,
        asset_class="spectral_light_field",
        work_packet="EMF-LIGHTFIELD-V2",
        mass_kg=16.0,
        joint_count=2,
        aabb_min=aabb_min,
        aabb_max=aabb_max,
        epistemic_class="ModelEstimate",
    )
    tail = common.sealing_tail_vibe(
        slug=slug,
        domain="eco-intent",
        tint=(0.86, 0.79, 0.52),
        roughness=0.24,
        metallic=0.05,
        mass_kg=16.0,
        seed=555001,
        aabb_min=aabb_min,
        aabb_max=aabb_max,
        joints=joints,
        clips=["diurnal_solar_arc", "twilight_rayleigh_shift"],
        affordances=[("sample_irradiance", "spectral_radiance_probe"), ("couple_sky_dome", "catchment_insolation")],
        acoustic_freqs=(432.0, 864.0),
        extra_exports=[("magnitude-volume.png", "mag_png")],
    )
    (root / "source" / f"{slug}.vibe").write_text(header + "\n" + tail, encoding="utf-8")
    return common.produce_compile_preview_and_verify(root, slug=slug, domain="eco-intent")


def build_all_eco_ab() -> list[dict[str, Any]]:
    results = []
    celestials = [
        (
            "celestial-venus",
            "Celestial Venus (JPL 299)",
            (0.86, 0.76, 0.52),
            0.000,
            0.62,
            299,
            (126.0, 252.0),
            '@prefix cosmos: <https://ecopunk.org/ontology/cosmos#> .\n<https://ecopunk.org/entity/cosmos/celestial-venus> cosmos:jplNaifId 299 ; cosmos:meanRadiusKm "6051.8"^^xsd:decimal ; cosmos:obliquityDeg "177.36"^^xsd:decimal .',
            False,
            False,
        ),
        (
            "celestial-mars",
            "Celestial Mars (JPL 499)",
            (0.74, 0.36, 0.21),
            0.006,
            0.84,
            499,
            (144.7, 289.4),
            '@prefix cosmos: <https://ecopunk.org/ontology/cosmos#> .\n<https://ecopunk.org/entity/cosmos/celestial-mars> cosmos:jplNaifId 499 ; cosmos:meanRadiusKm "3389.5"^^xsd:decimal ; cosmos:obliquityDeg "25.19"^^xsd:decimal .',
            False,
            True,
        ),
        (
            "celestial-jupiter",
            "Celestial Jupiter (JPL 599)",
            (0.78, 0.65, 0.49),
            0.065,
            0.54,
            599,
            (183.6, 367.2),
            '@prefix cosmos: <https://ecopunk.org/ontology/cosmos#> .\n<https://ecopunk.org/entity/cosmos/celestial-jupiter> cosmos:jplNaifId 599 ; cosmos:meanRadiusKm "69911.0"^^xsd:decimal ; cosmos:obliquityDeg "3.13"^^xsd:decimal .',
            False,
            False,
        ),
        (
            "celestial-saturn",
            "Celestial Saturn & Ring System (JPL 699)",
            (0.84, 0.76, 0.58),
            0.098,
            0.56,
            699,
            (147.8, 295.7),
            '@prefix cosmos: <https://ecopunk.org/ontology/cosmos#> .\n<https://ecopunk.org/entity/cosmos/celestial-saturn> cosmos:jplNaifId 699 ; cosmos:meanRadiusKm "58232.0"^^xsd:decimal ; cosmos:obliquityDeg "26.73"^^xsd:decimal .',
            True,
            False,
        ),
    ]
    for args in celestials:
        print(f"[ECO-AB] Building {args[0]}...", flush=True)
        results.append(_build_celestial(*args))
    for fn in (
        build_satin_bowerbird,
        build_riparian_substrate,
        build_woodland_foliage_assemblage,
        build_geomorphic_base_tiles,
        build_bush_soundscapes,
        build_heliospheric_light_field,
    ):
        print(f"[ECO-AB] Running {fn.__name__}...", flush=True)
        results.append(fn())
    return results
