#!/usr/bin/env python3
"""TP-06: Epoch Sundial and Continental Route Wayfinder Plinth.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

Standalone repo #266 under C:\\github\\poiesis\\webizen-epoch-corridor-navigator.
Writes that directory and this generator only. Produce staging stays under
C:\\github\\synth\\target-prod\\runs. No commit, no push, no Colab launch.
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
PACKETS = HERE / "work-packets.json"
CORRIDORS = HERE / "public_corridors_and_biomes.json"
PACKET = "TP-06"
SLUG = "webizen-epoch-corridor-navigator"
TITLE = "Epoch Sundial and Continental Route Wayfinder Plinth"
ENTITY = f"https://qualia.poiesis.org/entities/{SLUG}"
CLOCK = "https://qualia.poiesis.org/epoch/HistoricalEpochClock"
BUDDY_DID = "did:q42:companion:buddy"
RINGS = 12
NPTS = 32
HOOP_SEGMENTS = 72
HOOP_CROSS = 12

GRANITE = (0.42, 0.40, 0.38)
LIMESTONE = (0.84, 0.81, 0.74)
BRONZE = (0.55, 0.30, 0.12)
BRASS = (0.93, 0.74, 0.22)
PATINA = (0.16, 0.50, 0.34)
GLOW = (0.18, 0.40, 0.95)
POD = (0.24, 0.13, 0.08)
RIDGE = (0.36, 0.24, 0.12)

VEHICLES = (
    "peugeot-306-cabriolet-red",
    "subaru-liberty-wagon-1996-white",
    "volvo-xc70-2006-grey",
    "audi-a4-avant-2009-silver",
)
FLEET_ROLE = {
    "peugeot-306-cabriolet-red": "open_air_tablelands_and_coast",
    "subaru-liberty-wagon-1996-white": "enclosed_highway_wagon",
    "volvo-xc70-2006-grey": "high_country_and_snow_line",
    "audi-a4-avant-2009-silver": "later_epoch_interstate",
}
SEASONS = ("summer", "autumn", "winter", "spring")
TRIGGERS = (
    "trigger_select_epoch_year_2013_2026",
    "trigger_bind_era_vehicle_and_buddy",
    "trigger_route_highway_to_showground",
    "trigger_mount_w3c_email_story_capsule",
    "trig_inspect_stewardship_charter",
)
CLIPS = (
    "dial_rotate_select_year",
    "gnomon_meridian_track",
    "cradle_hinge_open_close",
    "meridian_glow_pulse",
)
MORPHS = ("ActiveEpochMeridianGlow", "DialYearIndex", "CradleLeafOpen")
JOINTS = (
    ("plinth_root", None, 0.04, 0.18, 860.0),
    ("pedestal_sway", 0, 0.05, 0.78, 240.0),
    ("dial_yaw", 1, 1.40, 0.08, 18.0),
    ("gnomon_pitch", 2, 0.70, 0.64, 3.4),
    ("cradle_hinge", 1, 1.20, 0.28, 2.6),
    ("capsule_seat", 4, 0.40, 0.12, 1.1),
)


def n(value: float) -> str:
    text = f"{float(value):.4f}"
    return "0.0000" if text == "-0.0000" else text


def vibe_vec(values) -> str:
    return "[" + ",".join(n(v) for v in values) + "]"


def oct_r(theta: float, apothem: float) -> float:
    half = math.pi / 8.0
    angle = abs(theta) % (math.pi / 4.0)
    if angle > half:
        angle = (math.pi / 4.0) - angle
    return apothem / math.cos(angle)


def ring_y(y, radius, cx=0.0, cz=0.0, sx=1.0, sz=1.0, octagon=False, count=NPTS):
    pts = []
    for k in range(count):
        theta = math.tau * k / count
        radial = oct_r(theta, radius) if octagon else radius
        pts.append((cx + radial * math.cos(theta) * sx, y, cz + radial * math.sin(theta) * sz))
    return pts


def copy_ring(ring):
    return [tuple(p) for p in ring]


def column_from(contact, y1, radius_fn, octagon=False, sx=1.0, sz=1.0):
    y0 = contact[0][1]
    sections = [copy_ring(contact)]
    span = max(0.02, y1 - y0)
    for i in range(1, RINGS):
        t = i / (RINGS - 1)
        y = y0 + min(0.014, span * 0.25) + (y1 - y0 - min(0.014, span * 0.25)) * t
        sections.append(ring_y(y, radius_fn(t), sx=sx, sz=sz, octagon=octagon))
    return sections


def ellipse_section(x, y, z, rx, ry, rz, count=NPTS):
    pts = []
    for k in range(count):
        theta = math.tau * k / count
        pts.append((x + rx * math.cos(theta), y + ry * math.sin(theta), z + rz * math.cos(theta) * 0.15 + rz * math.sin(theta) * 0.0))
    # Rebuild a proper oriented ellipse: thin in X, tall along Y, center shifted in Z by the caller.
    pts = []
    for k in range(count):
        theta = math.tau * k / count
        pts.append((x + rx * math.cos(theta), y + ry * math.sin(theta), z))
    return pts


def tube_along_x(x0, x1, y, z, ry, rz):
    sections = []
    for i in range(RINGS):
        t = i / (RINGS - 1)
        x = x0 + (x1 - x0) * t
        pts = []
        for k in range(NPTS):
            theta = math.tau * k / NPTS
            pts.append((x, y + ry * math.sin(theta), z + rz * math.cos(theta)))
        sections.append(pts)
    return sections


def extrude(contact, height):
    y0 = contact[0][1]
    sections = []
    for i in range(RINGS):
        y = y0 + height * (i / (RINGS - 1))
        sections.append([(p[0], y, p[2]) for p in contact])
    return sections


def part(key, parent, sections, rgb, rough, metal, semantic):
    return {
        "key": key,
        "parent": parent,
        "sections": sections,
        "rgb": rgb,
        "rough": rough,
        "metal": metal,
        "semantic": semantic,
    }


def build_geometry():
    step_a = []
    for i in range(RINGS):
        t = i / (RINGS - 1)
        step_a.append(ring_y(0.18 * t, 1.28, octagon=True))
    step_b = column_from(step_a[-1], 0.34, lambda _t: 1.05, octagon=True)
    step_c = column_from(step_b[-1], 0.50, lambda _t: 0.84, octagon=True)
    pedestal = column_from(
        step_c[-1],
        1.24,
        lambda t: (0.44 + (0.38 - 0.44) * t) * (1.0 + 0.14 * math.sin(math.pi * t)),
    )
    capital = column_from(pedestal[-1], 1.42, lambda t: 0.40 + (0.68 - 0.40) * t)
    table = [copy_ring(capital[-1])]
    for i in range(1, RINGS):
        t = i / (RINGS - 1)
        y = 1.42 + 0.012 + (1.58 - 1.42 - 0.012) * t
        table.append(ring_y(y, 1.0, sx=1.08, sz=0.80))
    platter_y = 1.592
    platter_scales = (1.08, 0.86, 0.62, 0.46, 0.32, 0.16, 0.04)
    platter = [copy_ring(table[-1])]
    for index, scale in enumerate(platter_scales):
        platter.append(ring_y(platter_y + 0.006 * (index + 1), scale))
    outer = extrude(platter[3], 0.05)
    mid = extrude(platter[4], 0.10)
    inner = extrude(platter[5], 0.15)
    puck = extrude(platter[6], 0.22)
    gnomon = [copy_ring(puck[-1])]
    puck_top = puck[-1][0][1]
    for i in range(1, RINGS):
        t = i / (RINGS - 1)
        gnomon.append(ring_y(puck_top + (2.18 - puck_top) * t, 0.14 * (1.0 - t) + 0.02, 0.0, 0.58 * t))
    tip = [copy_ring(gnomon[-1])]
    tip_y = gnomon[-1][0][1]
    tip_z = gnomon[-1][0][2]
    for i in range(1, RINGS):
        t = i / (RINGS - 1)
        tip.append(ring_y(tip_y + 0.08 * t, 0.028 * (1.0 - 0.35 * t), 0.0, tip_z + 0.06 * t))
    rim = max(table[-1], key=lambda p: p[0] * 0.65 + p[2])
    hinge = []
    for i in range(RINGS):
        t = i / (RINGS - 1)
        hinge.append(ring_y(rim[1] - 0.04 + 0.14 * t, 0.036, rim[0], rim[2]))
    leaf = [copy_ring(hinge[-1])]
    for i in range(1, RINGS):
        t = i / (RINGS - 1)
        x = rim[0] + 0.34 * t
        y = rim[1] + 0.02 - 0.06 * t
        z = rim[2] + 0.28 * t
        leaf.append(ring_y(y, 1.0, x, z, sx=0.16 * (1.0 - 0.2 * t), sz=0.10))
    pod = [copy_ring(leaf[-1])]
    for i in range(1, RINGS):
        t = i / (RINGS - 1)
        pod.append(ring_y(leaf[-1][0][1] + 0.11 * t, 0.045 + 0.04 * math.sin(math.pi * t), leaf[-1][0][0], leaf[-1][0][2]))
    ticks = []
    for name, index in (("brass_cardinal_n", NPTS // 4), ("brass_cardinal_e", 0), ("brass_cardinal_s", 3 * NPTS // 4), ("brass_cardinal_w", NPTS // 2)):
        anchor = outer[-1][index]
        sections = []
        for i in range(RINGS):
            t = i / (RINGS - 1)
            height = 0.09 if name.endswith("_n") else 0.055
            sections.append(ring_y(anchor[1] + height * t, 0.014, anchor[0], anchor[2]))
        ticks.append((name, sections))
    corner = step_a[-1][NPTS // 8]
    collar = []
    for i in range(RINGS):
        t = i / (RINGS - 1)
        collar.append(ring_y(corner[1] + 0.07 * t, 0.055, corner[0] * 0.92, corner[2] * 0.92))
    ridge_a = tube_along_x(-0.34, 0.48, platter_y + 0.02, 0.22, 0.012, 0.012)
    ridge_b = tube_along_x(-0.48, 0.22, platter_y + 0.02, -0.18, 0.010, 0.010)
    parts = [
        part("granite_step_a", None, step_a, GRANITE, 0.86, 0.02, "made:FoundationPlinth#granite_step_a"),
        part("granite_step_b", "granite_step_a", step_b, GRANITE, 0.84, 0.02, "made:FoundationPlinth#granite_step_b"),
        part("granite_step_c", "granite_step_b", step_c, GRANITE, 0.82, 0.03, "made:FoundationPlinth#granite_step_c"),
        part("limestone_pedestal", "granite_step_c", pedestal, LIMESTONE, 0.72, 0.02, "made:LimestonePedestal#shaft"),
        part("limestone_capital", "limestone_pedestal", capital, LIMESTONE, 0.68, 0.03, "made:LimestonePedestal#capital"),
        part("bronze_relief_table", "limestone_capital", table, BRONZE, 0.42, 0.74, "made:ReliefMapTable#top"),
        part("bronze_dial_platter", "bronze_relief_table", platter, BRONZE, 0.40, 0.70, "made:ReliefMapTable#platter"),
        part("bronze_year_outer", "bronze_dial_platter", outer, BRONZE, 0.46, 0.78, "made:EpochYearRing#outer"),
        part("patina_year_mid", "bronze_dial_platter", mid, PATINA, 0.55, 0.62, "made:EpochYearRing#mid"),
        part("brass_year_inner", "bronze_dial_platter", inner, BRASS, 0.32, 0.86, "made:EpochYearRing#inner"),
        part("meridian_glow_puck", "bronze_dial_platter", puck, GLOW, 0.24, 0.40, "made:MeridianGlow#puck"),
        part("bronze_gnomon", "meridian_glow_puck", gnomon, BRONZE, 0.38, 0.80, "made:CompassGnomon#blade"),
        part("brass_gnomon_tip", "bronze_gnomon", tip, BRASS, 0.28, 0.88, "made:CompassGnomon#tip"),
        part("bronze_cradle_hinge", "bronze_relief_table", hinge, BRONZE, 0.40, 0.76, "made:StoryCapsuleCradle#hinge"),
        part("brass_cradle_leaf", "bronze_cradle_hinge", leaf, BRASS, 0.30, 0.84, "made:StoryCapsuleCradle#leaf"),
        part("bronze_capsule_pod", "brass_cradle_leaf", pod, POD, 0.34, 0.70, "made:StoryCapsulePod#shell"),
        part("bronze_route_ridge_a", "bronze_dial_platter", ridge_a, RIDGE, 0.48, 0.66, "made:RouteReliefRidge#a"),
        part("bronze_route_ridge_b", "bronze_dial_platter", ridge_b, RIDGE, 0.50, 0.64, "made:RouteReliefRidge#b"),
        part("brass_planting_collar", "granite_step_a", collar, BRASS, 0.34, 0.82, "made:PlantingSocketCollar#collar"),
    ]
    for name, sections in ticks:
        parts.append(part(name, "bronze_year_outer", sections, BRASS, 0.30, 0.88, f"made:CardinalTick#{name}"))
    return parts


def bounds(parts):
    xs, ys, zs = [], [], []
    for item in parts:
        for ring in item["sections"]:
            for x, y, z in ring:
                xs.append(x)
                ys.append(y)
                zs.append(z)
    return [min(xs), min(ys), min(zs)], [max(xs), max(ys), max(zs)]


def emit_vibe(parts) -> str:
    aabb_min, aabb_max = bounds(parts)
    length = max(0.5, aabb_max[2] - aabb_min[2])
    width = max(0.5, aabb_max[0] - aabb_min[0])
    height = max(0.5, aabb_max[1] - aabb_min[1])
    lines = [
        f"// {TITLE}",
        "// TP-06 made-world wayfinder. DOM-AX-1: poiesis:hasPlantingSocket and poiesis:hasStockingSocket only.",
        "// No baked organism mesh. Basal granite contact y=0.0 m. +Y up, +Z forward.",
        'requires [capability("capability.invoke")];',
        "",
        'let dom_ax_1 = "poiesis:hasPlantingSocket poiesis:hasStockingSocket";',
        "",
    ]
    for item in parts:
        body = "[" + ",".join("[" + ",".join(vibe_vec(p) for p in ring) + "]" for ring in item["sections"]) + "]"
        lines.append(
            f'let m_{item["key"]} = capability.invoke("hypermedia.manifold.loft", '
            f'{{sections:{body},interpolation:"linear",samples:2,caps:true}});'
        )
    bits = []
    for item in parts:
        parent_txt = f',parent:"{item["parent"]}"' if item["parent"] else ""
        color = vibe_vec((item["rgb"][0], item["rgb"][1], item["rgb"][2], 1.0))
        bits.append(
            "{"
            f'key:"{item["key"]}"{parent_txt},mesh:m_{item["key"]},semantic_id:"{item["semantic"]}",'
            f'color:{color},roughness:{n(item["rough"])},metallic:{n(item["metal"])},shading:"smooth"'
            "}"
        )
    lines.append(
        'let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", '
        f'{{title:"{TITLE}",parts:[{",".join(bits)}]}});'
    )
    lines.append("let frame_mesh = assembly.mesh;")
    lines += [
        'let unwrapped = capability.invoke("hypermedia.surface.unwrap_slim", { mesh: frame_mesh, iterations: 4 });',
        'let mikkt = capability.invoke("hypermedia.surface.compute_mikktspace", { mesh: frame_mesh, uvs: unwrapped.uvs });',
        'let surface_maps = capability.invoke("hypermedia.surface.synthesize_maps", {',
        "    side: 512, seed: 266, tint: [0.6200,0.4800,0.2800], contrast: 0.34, relief: 0.006,",
        "    bands: [8, 3], band_strength: 0.22, roughness: 0.48, metallic: 0.4200",
        "});",
        'let surface_pbr_set = capability.invoke("hypermedia.surface.pack_pbr_set", {',
        "    colour: surface_maps.colour, normal: surface_maps.normal, orm: surface_maps.orm",
        "});",
        'let bsdf = capability.invoke("hypermedia.surface.compile_bsdf_graph", {',
        '    closure: "principled_v2", base_color: [0.6200,0.4800,0.2800],',
        "    roughness: 0.40, metallic: 0.4200, ior: 1.5, coat_weight: 0.0, thin_film_nm: 0.0",
        "});",
        'let pbr_base = capability.invoke("hypermedia.manifold.compile_10d_pbr", {',
        "    mesh: frame_mesh, source_10d: unwrapped.container_10d, tangents: mikkt.tangents, bsdf_graph: bsdf.bsdf_json,",
        "    colour_map: surface_pbr_set.colour, normal_map: surface_pbr_set.normal, orm_map: surface_pbr_set.orm,",
        f'    albedo: surface_maps.colour, entity_iri: "{ENTITY}", topology: true, spatial_index: true',
        "});",
    ]
    joint_bits = []
    for name, parent, swing, bone, mass in JOINTS:
        parent_field = f"parent:{int(parent)}," if parent is not None else ""
        joint_bits.append(
            "{"
            f'iri:"{ENTITY}#{name}",{parent_field}'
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
    for index, joint in enumerate(JOINTS):
        bind_bits.append(
            "{"
            f'iri:"{ENTITY}#{joint[0]}",world_position_m:[0.0,{n(index * 0.22)},0.0],'
            "world_rotor_wxyz:[1.0,0.0,0.0,0.0]"
            "}"
        )
    lines.append(f"let rig_binds = [{','.join(bind_bits)}];")
    lines += [
        'let base_skin = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        f'    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(max(1.2, height * 0.35))}, actor_group_iri: "{ENTITY}#plinth_root", context_iri: "{ENTITY}"',
        "});",
    ]
    morph_bits = []
    for morph_index, morph in enumerate(MORPHS):
        delta = 0.018 if morph_index == 0 else 0.008
        morph_bits.append(
            "{"
            f'iri:"{ENTITY}#{morph}",deltas:[{{vertex:{morph_index},position_m:[0.0,{n(delta)},0.0]}},'
            f"{{vertex:{morph_index + 3},position_m:[0.0,{n(delta * 0.4)},0.006]}}]"
            "}"
        )
    lines += [
        'let skinned = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        '    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(max(1.2, height * 0.35))}, actor_group_iri: "{ENTITY}#plinth_root", context_iri: "{ENTITY}",',
        f"    morph_targets: [{','.join(morph_bits)}]",
        "});",
        'let pheno_compact = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {',
        "    source: base_skin.mesh, steps: 2, step_s: 0.012, mass_kg: 1390.0, rest_height_m: " + n(height) + ",",
        "    pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: -0.004, initial_spring_velocity_m_s: 0.0",
        "});",
        'let pheno_heavy = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {',
        "    source: base_skin.mesh, steps: 2, step_s: 0.012, mass_kg: 1460.0, rest_height_m: " + n(height) + ",",
        "    pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: 0.004, initial_spring_velocity_m_s: 0.0",
        "});",
    ]
    afford_bits = []
    for trigger in TRIGGERS:
        afford_bits.append(
            "{"
            f'action_iri:"{ENTITY}#{trigger}",anchor_joint_iri:"{ENTITY}#dial_yaw",'
            'capability_iri:"https://qualia.poiesis.org/ontology#CivicTrigger",'
            f'topic_iri:"https://qualia.poiesis.org/topic/{trigger}",category:"physical"'
            "}"
        )
    lines += [
        'let eont_10d = capability.invoke("qualia.manifold.compile_ssm1_and_eont_affordances", {',
        "    source: skl2.container_10d,",
        f'    taxon_iri: "{ENTITY}",',
        "    envelope: {",
        "        length_m: [0.2000, 12.0000],",
        "        width_m: [0.2000, 12.0000],",
        "        height_m: [0.2000, 12.0000],",
        "        mass_kg: [200.0, 4000.0]",
        "    },",
        "    frame_mass_kg: 1420.0,",
        "    phenotypes: [",
        "        { mesh: base_skin.mesh, mass_kg: 1420.0 },",
        "        { mesh: pheno_compact.mesh, mass_kg: 1320.0 },",
        "        { mesh: pheno_heavy.mesh, mass_kg: 1540.0 }",
        "    ],",
        "    mode_count: 1,",
        f"    affordances: [{','.join(afford_bits)}],",
        "    developmental_keyframes: [",
        "        { age_days: 0.0, stage: 1, crown_scale: 1.0, trunk_scale: 1.0, lai_multiplier: 1.0 },",
        "        { age_days: 3650.0, stage: 2, crown_scale: 1.0, trunk_scale: 1.0, lai_multiplier: 1.0 }",
        "    ]",
        "});",
        'let gtop_res = capability.invoke("qualia.topology.harbour_gtop_geometry_graphs", {',
        "    source: base_skin.mesh,",
        f'    geometry_iri: "{ENTITY}#gtop",',
        '    metric_regime: "Euclidean",',
        "    graphs: [{",
        f'        graph_iri: "{ENTITY}#socket_story_capsule_reader_socket_planting",',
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
    for index, clip in enumerate(CLIPS):
        strips.append(
            "{"
            f'name:"{clip}",start_time:{n(index * 0.2)},end_time:{n(1.4 + index * 0.1)},weight:1.0,'
            'blend_mode:"replace",start_val:[0.0,0.0,0.0],end_val:[0.0,'
            f"{n(0.04 + index * 0.02)},0.0],transition:\"sine\""
            "}"
        )
    lines += [
        'let xpbd_state = capability.invoke("hypermedia.kinetics.step_island_xpbd", {',
        "    bodies: [",
        '        { id: "datum", position: [0.0, 0.2, 0.0], velocity: [0.0, 0.0, 0.0], radius: 0.6, inv_mass: 0.0 },',
        '        { id: "dial", position: [0.0, 1.6, 0.0], velocity: [0.0, 0.0, 0.02], radius: 0.4, inv_mass: 0.04 }',
        "    ],",
        "    area_override: { bounds_min: [-8.0, -1.0, -8.0], bounds_max: [8.0, 6.0, 8.0], gravity: [0.0, -9.81, 0.0], linear_damping: 0.2, wind: [0.2, 0.0, 0.1] },",
        "    dt: 0.016, steps: 4, substeps: 2, ground_y: 0.0",
        "});",
        'let nla_eval = capability.invoke("hypermedia.kinetics.evaluate_nla_channelbag", {',
        f"    strips: [{','.join(strips)}],",
        "    eval_time: 0.6",
        "});",
        'let kf_track = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {',
        "    keyframes: [",
        "        { time: 0.0, value: [0.0, 0.0, 0.0] },",
        "        { time: 0.8, value: [0.0, 0.55, 0.0] },",
        "        { time: 1.6, value: [0.0, 0.0, 0.0] }",
        "    ],",
        '    fps: 24, duration: 1.6, easing: "smoothstep", property: "rotation"',
        "});",
        'let ik_chain = capability.invoke("hypermedia.kinetics.solve_two_bone_ik", {',
        "    root: [0.0, 1.66, 0.0], target: [0.0, 2.20, 0.55], pole: [0.2, 2.0, 0.2], upper_length: 0.42, lower_length: 0.36",
        "});",
        'let motor_fti = capability.invoke("hypermedia.kinetics.interpolate_motor_fti", {',
        "    prev_position: [0.0, 0.0, 0.0], prev_rotation: [0.0, 0.0, 0.0, 1.0],",
        "    curr_position: [0.0, 0.0, 0.0], curr_rotation: [0.0, 0.1305, 0.0, 0.9914], alpha: 0.5, teleport: false",
        "});",
        'let lod1_mesh = capability.invoke("hypermedia.manifold.simplify", { mesh: frame_mesh, mode: "decimate", target_triangles: 4200, max_error: 0.08 });',
        'let lod2_mesh = capability.invoke("hypermedia.manifold.simplify", { mesh: frame_mesh, mode: "decimate", target_triangles: 1400, max_error: 0.16 });',
        'let lod1_10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {',
        f'    mesh: lod1_mesh, albedo: surface_maps.colour, entity_iri: "{ENTITY}#lod1", topology: true, spatial_index: true',
        "});",
        'let lod2_10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {',
        f'    mesh: lod2_mesh, albedo: surface_maps.colour, entity_iri: "{ENTITY}#lod2", topology: true, spatial_index: true',
        "});",
        'let impostor_src = capability.invoke("hypermedia.manifold.compile_10d_pbr", {',
        f'    mesh: frame_mesh, bsdf_graph: bsdf.bsdf_json, entity_iri: "{ENTITY}#impostor-src", topology: true, spatial_index: false',
        "});",
        'let impostor = capability.invoke("hypermedia.manifold.build_cluster_dag_and_impostor", {',
        "    source_10d: impostor_src, bake_octahedral_impostor: true, impostor_grid: 4, impostor_view_resolution: 16",
        "});",
        'let material_m64 = capability.invoke("hypermedia.geodesy.compile_m64", {',
        '    origin_lat_lon: [-35.3000, 149.1300], base_elevation_m: 571.0, grid_side: 16, record_mode: "strata",',
        "    strokes: [",
        '        { op: "raise", x: 8.0, y: 8.0, radius: 3.0, strength: 0.04, falloff: "gaussian" },',
        '        { op: "smooth", x: 8.0, y: 8.0, radius: 6.0, strength: 0.2, falloff: "gaussian" }',
        "    ]",
        "});",
        'let field_emf = capability.invoke("hypermedia.electromagnetics.compile_emf", {',
        "    origin: [-2.0, 0.0, -2.0], voxel_size: 1.0, grid_dims: [4, 4, 4], epoch_s: 1356998400.0,",
        "    sources: [{ position: [0.0, 1.62, 0.0], e_amplitude: [1.2, 2.8, 6.4], wavelength_nm: 470.0, phase: 0.4, stokes: [0.2, 0.0, 0.0] }],",
        '    dipoles: [{ position: [0.0, 1.6, 0.0], dipole_moment: [0.0, 0.04, 0.0], carrier_hz: 440.0, potential_v: 12.0, label: "brass_chime_bus" }],',
        f'    constitutive: {{ epsilon_r: 6.0, mu_r: 1.0, conductivity_s_per_m: 1.2, model: "made_world_bronze_limestone", label: "{SLUG} emf" }}',
        "});",
        'let spectral_slice = capability.invoke("hypermedia.electromagnetics.render_spectral_slice", { emf: field_emf, axis: "z", slice_index: 1, width: 128, height: 128, exposure: 1.2 });',
        'let spectral_slice_png = capability.invoke("hypermedia.radiance.encode_rgba_png", { image: spectral_slice });',
        'let tone_low = capability.invoke("hypermedia.acoustics.synthesize_tone", { frequency: 392.0, sample_rate: 48000, frames: 3600, amplitude: 0.16 });',
        'let tone_high = capability.invoke("hypermedia.acoustics.synthesize_tone", { frequency: 784.0, sample_rate: 48000, frames: 2400, amplitude: 0.08 });',
        'let tone_filtered = capability.invoke("hypermedia.acoustics.filter_biquad", { audio: tone_low, mode: "lowpass", cutoff_hz: 1800.0, q: 0.8, gain_db: 0.0 });',
        'let mixed_cue = capability.invoke("hypermedia.acoustics.mix_tracks", {',
        "    tracks: [",
        "        { audio: tone_filtered, gain: 0.72, offset_seconds: 0.0, fade_in_seconds: 0.01, fade_out_seconds: 0.08 },",
        "        { audio: tone_high, gain: 0.28, offset_seconds: 0.04, fade_in_seconds: 0.0, fade_out_seconds: 0.06 }",
        "    ],",
        "    master_gain: 0.55",
        "});",
        'let cue_qac = capability.invoke("hypermedia.acoustics.encode_aac", {',
        f'    audio: mixed_cue, bitrate: 64000, format: "qac", species_id: "{SLUG}", cue_profile: "acoustic_pcm_stft_hoa_modal_v1"',
        "});",
        'let vbc = capability.invoke("qualia.vibe.decompile_merge_and_legislate_cof", {',
        '    op: "compile_vibe_bytecode",',
        '    parameters: { source: "actuation.vibe" }',
        "});",
        "let mut asset = { files: [",
        f'    {{ key: "{SLUG}.10d", resource: assembly.container_10d }},',
        f'    {{ key: "{SLUG}-pbr.10d", resource: eont_10d.container_10d }},',
        '    { key: "lods/lod0.10d", resource: skinned.container_10d },',
        '    { key: "lods/lod1.10d", resource: lod1_10d },',
        '    { key: "lods/lod2.10d", resource: lod2_10d },',
        '    { key: "lods/impostor.10d", resource: impostor.asset },',
        f'    {{ key: "{SLUG}-gtop.q42", resource: gtop_res.gtop }},',
        f'    {{ key: "{SLUG}-material.m64", resource: material_m64 }},',
        f'    {{ key: "{SLUG}-field.emf", resource: field_emf }},',
        f'    {{ key: "{SLUG}-cue.qac", resource: cue_qac }},',
        '    { key: "actuation.vbc", resource: vbc },',
        '    { key: "surface-albedo.png", resource: surface_pbr_set.colour },',
        '    { key: "surface-normal.png", resource: surface_pbr_set.normal },',
        '    { key: "surface-orm.png", resource: surface_pbr_set.orm },',
        '    { key: "spectral-slice.png", resource: spectral_slice_png },',
        '    { key: "turnaround.png", resource: assembly.turntable_png },',
        '    { key: "blueprint.svg", resource: assembly.blueprint_svg }',
        "] };",
        "",
    ]
    return "\n".join(lines) + "\n"


def emit_actuation() -> str:
    trigger_text = " ".join(TRIGGERS)
    return f"""import "vibe:0.1/math" as math;
requires [capability("capability.invoke")];

// {SLUG} runtime actuation. Hooks: on_spawn, on_tick, on_trigger, on_macro, summarize_observation.
// Temporal year selection and Story Capsule socket dispatch. Public fleet slots only.

pure fn clamp(x: f64, lo: f64, hi: f64) -> f64 {{
    if x < lo {{ return lo; }}
    if x > hi {{ return hi; }}
    return x;
}}

pure fn select_epoch_year_2013_2026(year: f64) -> f64 {{
    return clamp(year, 2013.0, 2026.0);
}}

pure fn bind_era_vehicle_and_buddy(year: f64) -> f64 {{
    let y = select_epoch_year_2013_2026(year);
    if y < 2016.0 {{ return 1.0; }}
    if y < 2019.0 {{ return 2.0; }}
    if y < 2023.0 {{ return 3.0; }}
    return 4.0;
}}

pure fn route_highway_to_showground(highway_index: f64, showground_index: f64) -> f64 {{
    return clamp(highway_index, 0.0, 21.0) * 27.0 + clamp(showground_index, 0.0, 26.0);
}}

pure fn mount_w3c_email_story_capsule(epoch_year: f64, socket_index: f64) -> f64 {{
    return select_epoch_year_2013_2026(epoch_year) + clamp(socket_index, 0.0, 3.0);
}}

pure fn on_spawn(terrain_y: f64, epoch_year: f64) {{
    let year = select_epoch_year_2013_2026(epoch_year);
    return {{
        entity_iri: "{ENTITY}",
        domain: "made_world",
        grounded_datum_y_m: terrain_y,
        mechanism_state: "dial_rest",
        epoch_year: year,
        fleet_slot: bind_era_vehicle_and_buddy(year),
        non_violent: true
    }};
}}

pure fn on_tick(speed_ms: f64, time_s: f64, load_01: f64) {{
    let two_pi = 6.283185307179586;
    let pulse = 0.5 + 0.5 * math.sin(two_pi * 0.25 * time_s);
    return {{
        meridian_glow: pulse,
        dial_motion: clamp(speed_ms, 0.0, 1.0),
        morph_active_epoch_meridian_glow: clamp(load_01, 0.0, 1.0) * pulse
    }};
}}

pure fn on_trigger(trigger_id: f64, distance_m: f64) {{
    let near_gate = if distance_m < 12.0 {{ 1.0 }} else {{ 0.0 }};
    let year = select_epoch_year_2013_2026(2013.0 + trigger_id);
    let fleet_slot = bind_era_vehicle_and_buddy(year);
    let route_code = route_highway_to_showground(trigger_id, 0.0);
    let capsule_code = mount_w3c_email_story_capsule(year, trigger_id);
    return {{
        trigger_id: trigger_id,
        proximity: near_gate,
        epoch_year: year,
        fleet_slot: fleet_slot,
        route_code: route_code,
        capsule_code: capsule_code,
        named_triggers: "{trigger_text}",
        non_violent: true
    }};
}}

pure fn on_macro(macro_id: f64, daylight_01: f64) {{
    return {{
        macro_id: macro_id,
        brass_chime: 1.0 - clamp(daylight_01, 0.0, 1.0),
        epoch_blend: clamp(daylight_01, 0.0, 1.0)
    }};
}}

pure fn summarize_observation(load_01: f64, visitors: f64) {{
    return {{
        entity_iri: "{ENTITY}",
        asset_class: "prop_structure",
        load_01: clamp(load_01, 0.0, 1.0),
        visitor_count: visitors,
        summary: "{SLUG} plinth at y=0; year dial, fleet bind, route code, and story capsule socket"
    }};
}}

let sample_spawn = on_spawn(0.0, 2019.0);
let sample_tick = on_tick(0.0, 1.0, 0.4);
let sample_trigger = on_trigger(3.0, 6.0);
let sample_macro = on_macro(1.0, 0.3);
let sample_summary = summarize_observation(0.4, 2.0);
"""


def q(text: str) -> str:
    return text.replace("\\", "\\\\").replace('"', "'")


def packet_slugs(packet_ids: set[str]) -> list[str]:
    data = json.loads(PACKETS.read_text(encoding="utf-8"))
    slugs = []
    seen = set()
    for packet in data["packets"]:
        if packet.get("id") not in packet_ids:
            continue
        for raw in packet.get("owned_paths", []):
            norm = str(raw).replace("\\", "/").rstrip("/")
            if norm.endswith("/**"):
                norm = norm[:-3]
            low = norm.lower()
            if "/poiesis/" not in low and "/eco-intent/" not in low:
                continue
            slug = norm.split("/")[-1]
            if not slug or slug.startswith("gen_") or slug in seen:
                continue
            seen.add(slug)
            slugs.append(slug)
    return slugs


def assign(groups: list[tuple[list[str], str]]) -> dict[str, str]:
    out = {}
    for slugs, highway in groups:
        for slug in slugs:
            if slug in out:
                raise SystemExit(f"duplicate route assignment {slug}")
            out[slug] = highway
    return out


def landmark_routes() -> dict[str, str]:
    return assign(
        [
            (
                [
                    "canberra-parliament-house",
                    "canberra-old-parliament-house",
                    "aboriginal-tent-embassy-precinct",
                    "reconciliation-place-promenade-canberra",
                    "federation-mall-civics-stage-canberra",
                    "canberra-early-morning-centre",
                    "anu-hanna-neumann-hackathon-hub",
                    "anu-kambri-cultural-pavilion",
                    "national-convention-centre-canberra",
                    "canberra-metro-lrv-tram",
                    "canberra-metro-station-platform",
                    "commonwealth-avenue-bridge-canberra",
                    "national-carillon-canberra",
                    "captain-cook-memorial-jet-canberra",
                    "canberra-garema-place-civic-pavilion",
                    "canberra-griffin-midrise-office-building",
                ],
                "corridor-northbourne-commonwealth-axis",
            ),
            (["unsw-canberra-reid-campus", "unsw-adfa-innovation-auditorium"], "corridor-federal-highway-m23"),
            (["telstra-tower-black-mountain"], "corridor-barton-highway-a25"),
            (["kings-avenue-bridge-canberra"], "corridor-kings-highway-b52"),
            (
                [
                    "melbourne-convention-exhibition-centre",
                    "state-library-victoria",
                    "rmit-swanston-academic-building",
                    "parliament-house-victoria",
                    "melbourne-collins-street-heritage-building",
                    "unimelb-old-quadrangle",
                    "unimelb-melbourne-connect",
                ],
                "corridor-hume-highway-m31",
            ),
            (
                ["melbourne-goods-shed-docklands", "melbourne-southbank-pedestrian-bridge"],
                "corridor-princes-highway-south-a1",
            ),
            (
                [
                    "icc-sydney-convention-centre",
                    "circular-quay-ferry-wharf",
                    "the-rocks-sandstone-heritage-terrace",
                    "sydney-central-clocktower-concourse",
                    "uts-broadway-innovation-podium",
                    "south-eveleigh-locomotive-workshop",
                    "usyd-main-quadrangle",
                    "unsw-sydney-scientia-pavilion",
                ],
                "corridor-pacific-highway-m1",
            ),
            (
                [
                    "brisbane-convention-exhibition-centre",
                    "south-bank-grand-arbour-brisbane",
                    "qut-gardens-point-stem-hub",
                    "brisbane-tc-beirne-startup-precinct",
                    "griffith-gold-coast-knowledge-building",
                ],
                "corridor-pacific-highway-m1",
            ),
            (
                [
                    "cairns-convention-centre",
                    "cairns-reef-fleet-terminal-wharf",
                    "jcu-cairns-tropical-research-hub",
                ],
                "corridor-captain-cook-highway-fnq",
            ),
            (
                ["perth-convention-exhibition-centre", "elizabeth-quay-footbridge-perth"],
                "corridor-sw-wa-karri-coast-highway",
            ),
        ]
    )


def showground_routes() -> dict[str, str]:
    return assign(
        [
            (["showground-epic-canberra"], "corridor-northbourne-commonwealth-axis"),
            (
                [
                    "showground-queanbeyan",
                    "showground-bungendore",
                    "showground-braidwood",
                    "showground-captains-flat",
                ],
                "corridor-kings-highway-b52",
            ),
            (["showground-yass"], "corridor-barton-highway-a25"),
            (
                ["showground-tumbarumba", "showground-tumut", "campground-talbingo-jounama"],
                "corridor-snowy-mountains-highway-b72",
            ),
            (["showground-albury"], "corridor-hume-highway-m31"),
            (["showground-mansfield"], "corridor-maroondah-high-country-b300"),
            (["showground-moruya", "showground-eden"], "corridor-princes-highway-south-a1"),
            (
                [
                    "showground-coffs-harbour",
                    "showground-bellingen",
                    "showground-karuah",
                    "showground-mullumbimby",
                    "gold-coast-southport-broadwater-pier",
                ],
                "corridor-pacific-highway-m1",
            ),
            (["showground-moree"], "corridor-newell-highway-a39"),
            (["showground-lismore", "showground-casino"], "corridor-bruxner-highway-b60"),
            (["noosa-main-beach-boardwalk", "pomona-majestic-rail-precinct"], "corridor-sunshine-motorway-mary-valley"),
            (["gympie-mary-valley-station-hall", "airlie-beach-lagoon-esplanade"], "corridor-bruce-highway-north-a1"),
            (
                ["port-douglas-rex-four-mile-lookout", "mossman-gorge-visitor-gateway"],
                "corridor-captain-cook-highway-fnq",
            ),
        ]
    )


def catalog():
    biomes = json.loads(CORRIDORS.read_text(encoding="utf-8"))["biomes"]
    highways = json.loads(CORRIDORS.read_text(encoding="utf-8"))["highways"]
    landmarks = packet_slugs({"TW-04", "TW-05", "TW-06", "TW-07", "TW-08", "TW-09"})
    showgrounds = packet_slugs({"TW-14", "TW-15"})
    highway_slugs = packet_slugs({"TW-11", "TW-12"})
    if len(biomes) != 7:
        raise SystemExit(f"expected 7 biomes, found {len(biomes)}")
    if highway_slugs != [item["slug"] for item in highways]:
        raise SystemExit("highway packet order does not match the public corridor catalog")
    if len(highway_slugs) != 22:
        raise SystemExit(f"expected 22 highways, found {len(highway_slugs)}")
    if len(showgrounds) != 27:
        raise SystemExit(f"expected 27 showgrounds, found {len(showgrounds)}")
    if len(landmarks) != 47:
        raise SystemExit(f"expected 47 landmarks, found {len(landmarks)}")
    landmark_map = landmark_routes()
    show_map = showground_routes()
    if set(landmark_map) != set(landmarks):
        missing = sorted(set(landmarks) - set(landmark_map))
        extra = sorted(set(landmark_map) - set(landmarks))
        raise SystemExit(f"landmark route map mismatch missing={missing} extra={extra}")
    if set(show_map) != set(showgrounds):
        missing = sorted(set(showgrounds) - set(show_map))
        extra = sorted(set(show_map) - set(showgrounds))
        raise SystemExit(f"showground route map mismatch missing={missing} extra={extra}")
    known = set(highway_slugs)
    for slug, highway in {**landmark_map, **show_map}.items():
        if highway not in known:
            raise SystemExit(f"{slug} points at unknown highway {highway}")
    return biomes, highways, landmarks, showgrounds, landmark_map, show_map


def emit_epochs(biomes, highways, landmarks, showgrounds, landmark_map, show_map) -> str:
    lines = [
        "@prefix epoch: <https://qualia.poiesis.org/epoch#> .",
        "@prefix route: <https://qualia.poiesis.org/route#> .",
        "@prefix story: <https://qualia.poiesis.org/story#> .",
        "@prefix poiesis: <https://qualia.poiesis.org/ontology#> .",
        "@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .",
        "@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .",
        "@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .",
        "@prefix dct: <http://purl.org/dc/terms/> .",
        "",
        "# Public HistoricalEpochClock, corridor graph, and Story Capsule schema.",
        "# No private itinerary, no residential coordinate, no place-identifier export.",
        "",
        "epoch:HistoricalEpochClock a rdfs:Class .",
        "epoch:HistoricalEpochYear a rdfs:Class .",
        "epoch:SeasonWindow a rdfs:Class .",
        "epoch:EraVehicle a rdfs:Class .",
        "epoch:Companion a rdfs:Class .",
        "route:Biome a rdfs:Class .",
        "route:HighwayCorridor a rdfs:Class .",
        "route:ShowgroundPrecinct a rdfs:Class .",
        "route:CivicLandmark a rdfs:Class .",
        "story:StoryCapsule a rdfs:Class .",
        "story:w3cListArchiveURI a rdf:Property .",
        "story:standardsWorkingGroup a rdf:Property .",
        "story:civicsMilestone a rdf:Property .",
        "story:epochYear a rdf:Property .",
        "story:anchoredAtRepoSlug a rdf:Property .",
        "story:anchoredAtGtopSocket a rdf:Property .",
        "",
        f"<{CLOCK}> a epoch:HistoricalEpochClock ;",
        '    dct:title "HistoricalEpochClock" ;',
        "    epoch:validFromYear 2013 ;",
        "    epoch:validToYear 2026 ;",
        '    epoch:tick "calendar_year" ;',
        f'    epoch:indexedBy <{ENTITY}> ;',
    ]
    fleet = [f"<https://qualia.poiesis.org/entities/{slug}>" for slug in VEHICLES]
    fleet.append(f"<{BUDDY_DID}>")
    lines.append("    epoch:bindsFleetMember " + " , ".join(fleet) + " .")
    lines.append("")
    years = list(range(2013, 2027))
    for year in years:
        nxt = f" ;\n    epoch:nextYear <https://qualia.poiesis.org/epoch/year-{year + 1}>" if year < 2026 else ""
        seasons = " , ".join(f"<https://qualia.poiesis.org/epoch/year-{year}-{season}>" for season in SEASONS)
        lines.append(
            f"<https://qualia.poiesis.org/epoch/year-{year}> a epoch:HistoricalEpochYear ;\n"
            f"    epoch:year {year} ;\n"
            f"    epoch:memberOf <{CLOCK}> ;\n"
            f"    epoch:hasSeason {seasons}{nxt} ."
        )
        lines.append("")
        for season in SEASONS:
            lines.append(
                f"<https://qualia.poiesis.org/epoch/year-{year}-{season}> a epoch:SeasonWindow ;\n"
                f'    epoch:seasonName "{season}" ;\n'
                f"    epoch:epochYear {year} ;\n"
                f"    epoch:memberOf <https://qualia.poiesis.org/epoch/year-{year}> ."
            )
            lines.append("")
    for slug in VEHICLES:
        lines.append(
            f"<https://qualia.poiesis.org/entities/{slug}> a epoch:EraVehicle ;\n"
            f'    epoch:repoSlug "{slug}" ;\n'
            f'    epoch:fleetRole "{FLEET_ROLE[slug]}" ;\n'
            f"    epoch:boundToClock <{CLOCK}> ;\n"
            f"    epoch:travelsWith <{BUDDY_DID}> ."
        )
        lines.append("")
    lines.append(
        f"<{BUDDY_DID}> a epoch:Companion ;\n"
        '    epoch:repoSlug "canis-lupus-familiaris-border-collie" ;\n'
        f"    epoch:boundToClock <{CLOCK}> ;\n"
        "    epoch:travelsWith "
        + " , ".join(f"<https://qualia.poiesis.org/entities/{slug}>" for slug in VEHICLES)
        + " ."
    )
    lines.append("")
    for biome in biomes:
        lines.append(
            f"<https://qualia.poiesis.org/route/biome/{biome['id']}> a route:Biome ;\n"
            f'    dct:title "{q(biome["name"])}" ;\n'
            f'    route:terrainSlug "{biome["terrain_slug"]}" ;\n'
            f'    route:waterSlug "{biome["water_slug"]}" ;\n'
            "    route:validFromYear 2013 ;\n"
            "    route:validToYear 2026 ."
        )
        lines.append("")
    for index, highway in enumerate(highways):
        nxt = highways[(index + 1) % len(highways)]["slug"]
        lines.append(
            f"<https://qualia.poiesis.org/entities/{highway['slug']}> a route:HighwayCorridor ;\n"
            f'    dct:title "{q(highway["route_name"])}" ;\n'
            f'    route:routeNumber "{q(highway["route_number"])}" ;\n'
            f"    route:crossesBiome <https://qualia.poiesis.org/route/biome/{highway['biome_id']}> ;\n"
            f"    route:nextCorridor <https://qualia.poiesis.org/entities/{nxt}> ;\n"
            "    route:validFromYear 2013 ;\n"
            "    route:validToYear 2026 ."
        )
        lines.append("")
    for slug in showgrounds:
        lines.append(
            f"<https://qualia.poiesis.org/entities/{slug}> a route:ShowgroundPrecinct ;\n"
            f'    route:repoSlug "{slug}" ;\n'
            f"    route:servedByHighway <https://qualia.poiesis.org/entities/{show_map[slug]}> ;\n"
            "    route:validFromYear 2013 ;\n"
            "    route:validToYear 2026 ."
        )
        lines.append("")
    for slug in landmarks:
        lines.append(
            f"<https://qualia.poiesis.org/entities/{slug}> a route:CivicLandmark ;\n"
            f'    route:repoSlug "{slug}" ;\n'
            f"    route:approachedViaHighway <https://qualia.poiesis.org/entities/{landmark_map[slug]}> ;\n"
            "    route:validFromYear 2013 ;\n"
            "    route:validToYear 2026 ."
        )
        lines.append("")
    socket = f"{ENTITY}#socket-story-capsule-reader"
    lines.append(
        f"<https://qualia.poiesis.org/story/capsule-req-civics-001> a story:StoryCapsule ;\n"
        "    story:w3cListArchiveURI <https://lists.w3.org/Archives/Public/public-webid/> ;\n"
        '    story:standardsWorkingGroup "W3C public web identity and civic web record" ;\n'
        '    story:civicsMilestone "REQ-CIVICS-001 civic versus civics" ;\n'
        "    story:epochYear 2013 ;\n"
        '    story:anchoredAtRepoSlug "canberra-parliament-house" ;\n'
        f"    story:anchoredAtGtopSocket <{socket}> ."
    )
    lines.append("")
    lines.append(
        f"<https://qualia.poiesis.org/story/capsule-wayfinder-public-route> a story:StoryCapsule ;\n"
        "    story:w3cListArchiveURI <https://www.w3.org/Consortium/> ;\n"
        '    story:standardsWorkingGroup "W3C public standards consortium record" ;\n'
        '    story:civicsMilestone "Public continental route graph for the 2013 to 2026 clock" ;\n'
        "    story:epochYear 2026 ;\n"
        f'    story:anchoredAtRepoSlug "{SLUG}" ;\n'
        f"    story:anchoredAtGtopSocket <{socket}> ."
    )
    lines.append("")
    lines.append(
        f"<{ENTITY}> route:indexes <{CLOCK}> ;\n"
        "    route:indexes <https://qualia.poiesis.org/entities/corridor-northbourne-commonwealth-axis> ;\n"
        f"    poiesis:hasStorySocket <{socket}> ."
    )
    lines.append("")
    return "\n".join(lines)


def emit_ontology() -> dict[str, str]:
    biomes, highways, landmarks, showgrounds, landmark_map, show_map = catalog()
    index = f"""@prefix poiesis: <https://qualia.poiesis.org/ontology#> .
@prefix dct: <http://purl.org/dc/terms/> .
@prefix epoch: <https://qualia.poiesis.org/epoch#> .

<{ENTITY}> a poiesis:EngineeredArtefact ;
    dct:title "{TITLE}" ;
    poiesis:primaryArtefact <{ENTITY}#artefact> ;
    epoch:indexes <{CLOCK}> .
"""
    artefact = f"""@prefix poiesis: <https://qualia.poiesis.org/ontology#> .
@prefix dct: <http://purl.org/dc/terms/> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
@prefix epoch: <https://qualia.poiesis.org/epoch#> .
@prefix story: <https://qualia.poiesis.org/story#> .

<{ENTITY}> a poiesis:CivicStructure ;
    dct:title "{TITLE}" ;
    poiesis:hasPlantingSocket <{ENTITY}#socket-planting-aref> ;
    poiesis:hasStockingSocket <{ENTITY}#socket-stocking-aref> ;
    poiesis:hasSocket <{ENTITY}#socket-story-capsule-reader> ;
    poiesis:hasSocket <{ENTITY}#socket-epoch-dial> ;
    poiesis:hasSocket <{ENTITY}#socket-route-table> ;
    poiesis:hasSocket <{ENTITY}#socket-gnomon> ;
    story:anchoredAtGtopSocket <{ENTITY}#socket-story-capsule-reader> ;
    epoch:indexes <{CLOCK}> ;
    poiesis:curbMassKg "1420.0"^^xsd:decimal ;
    poiesis:groundContact "plinth_y_0" ;
    poiesis:epochFrom 2013 ;
    poiesis:epochTo 2026 .
"""
    shapes = f"""@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix poiesis: <https://qualia.poiesis.org/ontology#> .
@prefix story: <https://qualia.poiesis.org/story#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<{ENTITY}#StructureShape> a sh:NodeShape ;
    sh:targetNode <{ENTITY}> ;
    sh:property [ sh:path poiesis:hasPlantingSocket ; sh:minCount 1 ] ;
    sh:property [ sh:path poiesis:hasStockingSocket ; sh:minCount 1 ] ;
    sh:property [ sh:path poiesis:curbMassKg ; sh:minCount 1 ; sh:datatype xsd:decimal ] .

<{ENTITY}#StoryCapsuleShape> a sh:NodeShape ;
    sh:targetClass story:StoryCapsule ;
    sh:property [ sh:path story:w3cListArchiveURI ; sh:minCount 1 ] ;
    sh:property [ sh:path story:standardsWorkingGroup ; sh:minCount 1 ] ;
    sh:property [ sh:path story:civicsMilestone ; sh:minCount 1 ] ;
    sh:property [ sh:path story:epochYear ; sh:minCount 1 ] ;
    sh:property [ sh:path story:anchoredAtRepoSlug ; sh:minCount 1 ] ;
    sh:property [ sh:path story:anchoredAtGtopSocket ; sh:minCount 1 ] .
"""
    return {
        "index.n3": index,
        "artefact.n3": artefact,
        "epochs-and-corridors.n3": emit_epochs(biomes, highways, landmarks, showgrounds, landmark_map, show_map),
        "shapes.shacl.ttl": shapes,
        "custodianship-charter.n3": scaffold.render_custodianship_charter_n3(SLUG, "made_world", TITLE),
    }


def emit_plenum(parts) -> dict:
    plenum = scaffold.render_plenum_manifest(SLUG, "made_world", "prop_structure", TITLE, mass_kg=1420.0, joint_count=len(JOINTS))
    aabb_min, aabb_max = bounds(parts)
    if abs(aabb_min[1]) > 1e-6:
        raise SystemExit(f"geometry minimum Y is {aabb_min[1]}, want 0.0")
    aabb_min[1] = 0.0
    span = max(aabb_max[i] - aabb_min[i] for i in range(3))
    plenum["spatial_topology"]["aabb_min_m"] = [round(v, 4) for v in aabb_min]
    plenum["spatial_topology"]["aabb_max_m"] = [round(v, 4) for v in aabb_max]
    plenum["spatial_topology"]["bounding_sphere_m"] = round(span * 0.65, 3)
    clips = {clip: {"duration_s": 1.6, "looping": True, "stride_m": 0.0} for clip in CLIPS}
    plenum["kinematics_animation"]["state_graph"] = {"default_clip": CLIPS[0], "clips": clips}
    plenum["kinematics_animation"]["rig"]["joint_count"] = len(JOINTS)
    plenum["interactions_affordances"]["trigger_volumes"] = [
        {"id": name, "shape": "sphere", "radius_m": 12.0, "kind": "civic_trigger"} for name in TRIGGERS
    ]
    plenum["interactions_affordances"]["smart_object_slots"] = [
        {"affordance_iri": "poiesis:hasPlantingSocket", "id": "socket_planting_aref", "max_concurrent": 4},
        {"affordance_iri": "poiesis:hasStockingSocket", "id": "socket_stocking_aref", "max_concurrent": 2},
        {"affordance_iri": "story:StoryCapsule", "id": "socket_story_capsule_reader", "max_concurrent": 1},
        {"affordance_iri": "epoch:HistoricalEpochClock", "id": "socket_epoch_dial", "max_concurrent": 1},
        {"affordance_iri": "route:HighwayCorridor", "id": "socket_route_table", "max_concurrent": 1},
        {"affordance_iri": "made:CompassGnomon", "id": "socket_gnomon", "max_concurrent": 1},
    ]
    plenum["persistence_provenance"]["historical_epoch_clock"] = {"valid_from_year": 2013, "valid_to_year": 2026}
    plenum["sensory_spectral_acoustic"]["acoustic_profile"]["cues"][0]["entry"] = f"dist/{SLUG}-cue.qac"
    plenum["sensory_spectral_acoustic"]["acoustic_profile"]["cues"][0]["id"] = "cue.brass_chime"
    return plenum


def emit_readme() -> str:
    return f"""# {TITLE}

Standalone made-world model (`{SLUG}`), repository #266, one directory, one artefact.

Canberra limestone, weathered bronze, and brushed brass Epoch Sundial and Continental Route Wayfinder Plinth. The octagonal granite steps sit on y = 0.0 m. A sculpted limestone pedestal carries a relief-map table, concentric 2013–2026 year rings, a compass gnomon, and a hinged Story Capsule reader cradle.

The sealed graph `dist/epochs-and-corridors.q42` maps HistoricalEpochClock (2013 through 2026, annual and seasonal windows), the four era vehicles, companion `did:q42:companion:buddy`, 7 biomes, 22 highway corridors, 27 showgrounds and precincts, and 47 civic landmarks. Story Capsule terms are `story:StoryCapsule`, `story:w3cListArchiveURI`, `story:standardsWorkingGroup`, `story:civicsMilestone`, `story:epochYear`, `story:anchoredAtRepoSlug`, and `story:anchoredAtGtopSocket`. The graph names public routes and public institutions only.

Authored geometric interpretation. +Y up, +Z forward. Manufactured parts only. Planting and stocking sockets are `poiesis:hasPlantingSocket` and `poiesis:hasStockingSocket` references; this folder does not bake organisms or natural terrain.

Custodianship stays with natural persons and community stewards under human rights, human dignity, human agency, moral rights, and the Permissive Commons. REQ-CIVICS-001 keeps government civic readings distinct from people-led civics. License: CC-BY-NC-ND-4.0.

Copyright (c) 2026 Timothy Charles Holborn.
"""


def emit_manifest() -> str:
    text = scaffold.render_manifest_yaml(SLUG, "made_world", TITLE)
    return text.replace("fiction: false", "fiction: true", 1)


def assert_clean(text: str, label: str) -> None:
    import verify_expansion_repos as vx

    if vx.BANNED_WORD_RE.search(text) or vx.HOME_RE.search(text):
        raise SystemExit(f"{label} contains a prohibited token")
    raw = text.encode("utf-8")
    for needle in vx.PRIVACY_BYTES:
        if needle in raw:
            raise SystemExit(f"{label} contains {needle.decode('ascii')}")


def write_sources(parts) -> Path:
    root = POIESIS / SLUG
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
    for folder in ("source", "ontology", "dossier"):
        (root / folder).mkdir(parents=True, exist_ok=True)
    vibe = emit_vibe(parts)
    actuation = emit_actuation()
    ontology = emit_ontology()
    readme = emit_readme()
    manifest = emit_manifest()
    plenum = emit_plenum(parts)
    for label, text in (
        ("vibe", vibe),
        ("actuation", actuation),
        ("readme", readme),
        ("manifest", manifest),
    ):
        assert_clean(text, label)
    for name, text in ontology.items():
        assert_clean(text, name)
    assert_clean(json.dumps(plenum), "plenum")
    (root / "source" / f"{SLUG}.vibe").write_text(vibe, encoding="utf-8")
    (root / "source" / "actuation.vibe").write_text(actuation, encoding="utf-8")
    for name, text in ontology.items():
        (root / "ontology" / name).write_text(text, encoding="utf-8")
    (root / "plenum-manifest.json").write_text(json.dumps(plenum, indent=2) + "\n", encoding="utf-8")
    claims = scaffold.render_claims(SLUG, PACKET)
    claims["title"] = TITLE
    (root / "dossier" / "claims.json").write_text(json.dumps(claims, indent=2) + "\n", encoding="utf-8")
    (root / "manifest.q42.yaml").write_text(manifest, encoding="utf-8")
    (root / "README.md").write_text(readme, encoding="utf-8")
    (root / ".gitignore").write_text("target/\n*.tmp\n*.log\n.synth/\n__pycache__/\n", encoding="utf-8")
    project = {
        "schema": "synth.project/v2",
        "name": SLUG,
        "domain": "made_world",
        "work_packet": PACKET,
        "entity_iri": ENTITY,
        "entry_source": f"source/{SLUG}.vibe",
        "actuation_source": "source/actuation.vibe",
        "manifest": "manifest.q42.yaml",
        "license": "CC-BY-NC-ND-4.0",
    }
    (root / "synth.project.json").write_text(json.dumps(project, indent=2) + "\n", encoding="utf-8")
    return root


def run_cmd(args: list[str], timeout: int) -> None:
    print(">", " ".join(str(a) for a in args), flush=True)
    completed = subprocess.run(args, capture_output=True, text=True, timeout=timeout)
    tail = ((completed.stdout or "") + "\n" + (completed.stderr or ""))[-5000:]
    if completed.returncode != 0:
        print(tail)
        raise RuntimeError(f"command failed ({completed.returncode}): {args[0]} {args[1] if len(args) > 1 else ''}")
    if tail.strip():
        print(tail[-1800:])


def install_export(export_dir: Path, hmc_path: Path) -> None:
    dist = POIESIS / SLUG / "dist"
    if dist.exists():
        shutil.rmtree(dist)
    dist.mkdir(parents=True)
    if export_dir.is_dir():
        for path in export_dir.rglob("*"):
            if path.is_file():
                target = dist / path.relative_to(export_dir)
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(path, target)
    hmc_target = dist / f"{SLUG}.hmc"
    if hmc_path.is_file():
        shutil.copy2(hmc_path, hmc_target)
    if not hmc_target.is_file():
        raise RuntimeError("missing hmc")
    if hmc_target.stat().st_size >= 24 * 1024 * 1024:
        raise RuntimeError(f"hmc exceeds 24 MiB ({hmc_target.stat().st_size})")


def compile_q42(run_dir: Path) -> None:
    root = POIESIS / SLUG
    for source_name, out_name in (
        ("index.n3", "index.q42"),
        ("artefact.n3", "artefact.q42"),
        ("epochs-and-corridors.n3", "epochs-and-corridors.q42"),
    ):
        out = run_dir / out_name
        run_cmd(
            [str(SYNTH), "compile", "--source", str(root / "ontology" / source_name), "--out", str(out), "--format", "n3"],
            timeout=180,
        )
        shutil.copy2(out, root / "dist" / out_name)


def preview_model(run_dir: Path) -> None:
    root = POIESIS / SLUG
    asset = root / "dist" / f"{SLUG}.10d"
    out = run_dir / "preview"
    run_cmd([str(SYNTH), "preview", "--asset", str(asset), "--out", str(out)], timeout=420)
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
        doc["slug"] = SLUG
        doc["inspected_by_generator"] = False
        receipt.write_text(json.dumps(doc, indent=2) + "\n", encoding="utf-8")


def check_contiguity(vibe_text: str) -> None:
    import verify_pass3_polish as vp

    failures = vp.evaluate_vibe(vibe_text, SLUG)
    if failures:
        raise SystemExit("contiguity failures:\n" + "\n".join(failures[:20]))


def check_triangles() -> None:
    import verify_expansion_repos as vx

    root = POIESIS / SLUG
    best = 0
    for name in (f"{SLUG}.10d", f"{SLUG}-pbr.10d"):
        info = vx.parse_10d(root / "dist" / name)
        best = max(best, int(info.get("triangles") or 0))
    print(f"header triangles {best}")
    if best < 14000:
        raise SystemExit(f"triangle count {best} is below 14000")


def produce() -> None:
    parts = build_geometry()
    aabb_min, aabb_max = bounds(parts)
    print(f"aabb {aabb_min} {aabb_max} parts {len(parts)}", flush=True)
    root = write_sources(parts)
    vibe_text = (root / "source" / f"{SLUG}.vibe").read_text(encoding="utf-8")
    check_contiguity(vibe_text)
    print("contiguity ok", flush=True)
    stamp = datetime.now(timezone.utc).strftime("%Y%m%d-%H%M%S-%f")
    run_dir = RUNS / f"tp06-{SLUG}-{stamp}"
    run_dir.mkdir(parents=True, exist_ok=False)
    hmc = run_dir / f"{SLUG}.hmc"
    export_dir = run_dir / "export"
    run_cmd(
        [
            str(SYNTH),
            "produce",
            "--profile",
            "files",
            "--quality-profile",
            "exhibit",
            "--source",
            str(root / "source" / f"{SLUG}.vibe"),
            "--input",
            "actuation.vibe",
            "vibe",
            str(root / "source" / "actuation.vibe"),
            "--out",
            str(hmc),
            "--export-dir",
            str(export_dir),
        ],
        timeout=900,
    )
    install_export(export_dir, hmc)
    compile_q42(run_dir)
    preview_model(run_dir)
    check_triangles()
    print(f"installed {root}")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Generate the TP-06 epoch corridor navigator")
    parser.add_argument("--sources-only", action="store_true")
    args = parser.parse_args(argv)
    if not args.sources_only and not SYNTH.is_file():
        print(f"missing {SYNTH}")
        return 1
    parts = build_geometry()
    root = write_sources(parts)
    vibe_text = (root / "source" / f"{SLUG}.vibe").read_text(encoding="utf-8")
    check_contiguity(vibe_text)
    print(f"sources {root} parts {len(parts)}")
    if args.sources_only:
        return 0
    produce()
    return 0


if __name__ == "__main__":
    sys.exit(main())
