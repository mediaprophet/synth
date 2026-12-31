#!/usr/bin/env python3
"""TR-03 sculpted coachwork for the grey P2 XC70 and silver B8 A4 Avant.

Geometry is tangent-framed 16..24 point cubic superellipse lofts from
organic_loft_kit. dist/<slug>.10d is assembly.container_10d (per-part
SurfaceReading + MAT1). dist/<slug>-pbr.10d keeps the sealed UV01/MAT4/HOLO/
MSTR/CBLD/SKL2/EONT path. Previews are rendered from the multi-material container.
"""
from __future__ import annotations

import argparse
import math
import shutil
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

import organic_loft_kit as kit

HERE = Path(__file__).resolve().parent
POIESIS = Path(r"C:\github\poiesis")
SYNTH = Path(r"C:\github\synth\target-prod\debug\synth.exe")
RUNS = Path(r"C:\github\synth\target-prod\runs")
K_BODY = 20
K_PART = 16
SAMPLES = 2


def _station(z: float, y0: float, y1: float, lat: float, x: float = 0.0):
    return ((x, (y0 + y1) * 0.5, z), max(0.008, (y1 - y0) * 0.5), max(0.008, lat))


def _shell(rows, k=K_BODY, exponent=3.05, collar=0.20):
    return kit.loft_sections(
        [_station(*row) if len(row) == 4 else _station(*row[:4], row[4]) for row in rows],
        k=k, kind="superellipse", frame="lateral", collar_frac=collar, exponent=exponent,
    )


def _panel(stations, k=K_PART, exponent=2.6, frame="lateral", collar=0.18):
    return kit.loft_sections(
        stations, k=k, kind="superellipse", frame=frame, collar_frac=collar, exponent=exponent,
    )


def _arch(sign: float, z: float, x_abs: float, y: float, radius: float, tube_r: float):
    pts = []
    steps = 7
    for i in range(steps):
        ang = math.radians(205.0 - i * (230.0 / (steps - 1)))
        pts.append((sign * x_abs, y + math.sin(ang) * radius, z + math.cos(ang) * radius))
    spine = []
    last = len(pts) - 1
    for i, p in enumerate(pts):
        radius_i = tube_r * (1.18 if i in (0, last) else 1.0)
        spine.append((p, radius_i, radius_i * 0.72))
    return kit.loft_sections(spine, k=K_PART, kind="ellipse", frame="up", collar_frac=None)


def _tyre(center, radius: float):
    minor = radius * 0.22
    major = radius - minor
    cx, _cy, cz = center
    cy = major + minor + 0.004
    return kit.torus_sections((cx, cy, cz), (1.0, 0.0, 0.0), major, minor, major_k=18, minor_k=16), (cx, cy, cz)


def _rim(center, radius: float):
    return kit.torus_sections(center, (1.0, 0.0, 0.0), radius * 0.70, radius * 0.055, major_k=20, minor_k=16)


def _spoke(center, ang: float, radius: float, half: float):
    cx, cy, cz = center
    inner = radius * 0.22
    outer = radius * 0.68
    a = (cx, cy + math.cos(ang) * inner, cz + math.sin(ang) * inner)
    b = (cx, cy + math.cos(ang) * outer, cz + math.sin(ang) * outer)
    mid = ((a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, (a[2] + b[2]) * 0.5)
    return kit.loft_sections(
        [(a, half * 1.15, half * 0.7), (mid, half, half * 0.55), (b, half * 0.75, half * 0.42)],
        k=K_PART, kind="superellipse", frame="lateral", exponent=2.2, collar_frac=0.18,
    )


def _add(em: kit.OrganicEmitter, key, sections, semantic, color, rough, metal, parent, samples=SAMPLES):
    em.add_sections(kit.LoftPart(key, sections, semantic, color, rough, metal, parent, samples))


def _paint_body(spec):
    return spec["paint"], 0.34, 0.42


def build_emitter(spec: dict) -> kit.OrganicEmitter:
    slug = spec["slug"]
    em = kit.OrganicEmitter(slug, spec["title"])
    em.lines = [
        f"// {spec['title']} — TR-03 sculpted cubic coachwork",
        "// +Y up, +Z forward, tyre contact y=0. Right-hand drive.",
        "// AREF only: poiesis:hasStockingSocket poiesis:hasPlantingSocket",
        "// Stocking socket addresses the companion taxon without a baked organism mesh.",
        "// Planting socket is an empty exterior AREF. No terrain mesh is in this manufactured artefact.",
        'requires [capability("capability.invoke")];',
        "",
    ]
    paint, prough, pmetal = _paint_body(spec)
    clad = spec["cladding"]
    glass = spec.get("glass_tint", [0.10, 0.28, 0.36])
    lamp = spec.get("lamp_tint", [0.98, 0.84, 0.28])
    drl = spec.get("drl_tint", [0.15, 0.95, 1.0])
    tail = spec.get("tail_tint", [0.92, 0.05, 0.04])
    bumper = spec.get("bumper_tint", [0.86, 0.88, 0.90])
    skid_rough, skid_metal = (0.78, 0.05) if "bumper_tint" in spec else (0.28, 0.82)
    amber = [0.98, 0.42, 0.02]
    rubber = [0.05, 0.05, 0.055]
    alloy = [0.74, 0.76, 0.79]
    chrome = [0.86, 0.88, 0.90]
    cabin = [0.07, 0.07, 0.08]
    seat = [0.10, 0.09, 0.08]
    cal = [0.62, 0.10, 0.08]

    _add(em, "painted_body", _shell(spec["body"], exponent=spec["body_exp"]), "made:BodyShell#painted_body", paint, prough, pmetal, None)
    _add(em, "cladding", _shell(spec["clad"], exponent=2.8), "made:WheelArchCladding#cladding", clad, 0.78, 0.05, "painted_body")
    _add(em, "greenhouse", _shell(spec["green"], k=18, exponent=2.35), "made:VehicleCabin#greenhouse", paint, 0.36, pmetal, "painted_body")
    _add(em, "hood", _shell(spec["hood"], k=18, exponent=2.9), "made:EngineHood#hood", spec["hood_paint"], 0.32, 0.48, "painted_body")
    _add(em, "front_skid", _shell(spec["skid_f"], k=K_PART, exponent=2.6), "made:FrontBumper#front_skid", bumper, skid_rough, skid_metal, "cladding")
    _add(em, "rear_skid", _shell(spec["skid_r"], k=K_PART, exponent=2.6), "made:RearBumper#rear_skid", bumper, skid_rough, skid_metal, "cladding")
    _add(em, "grille", _panel(spec["grille"], exponent=spec["grille_exp"]), "made:RadiatorGrille#grille", [0.04, 0.04, 0.05], 0.40, 0.35, "painted_body")
    if spec["grille_bar"]:
        _add(em, "grille_slash", _panel(spec["grille_bar"], k=K_PART, exponent=2.2), "made:RadiatorGrille#grille_slash", chrome, 0.18, 0.90, "grille")
    for i, x in enumerate(spec["rings"]):
        ring = kit.torus_sections((x, spec["ring_y"], spec["ring_z"]), (0.0, 0.0, 1.0), 0.038, 0.008, major_k=16, minor_k=16)
        _add(em, f"badge_ring_{i}", ring, f"made:RadiatorGrille#badge_ring_{i}", chrome, 0.16, 0.92, "grille")
    for sign, side in ((1.0, "l"), (-1.0, "r")):
        _add(em, f"headlamp_{side}", _panel(spec["lamp"](sign), exponent=2.5), f"made:Headlamp#headlamp_{side}", lamp, 0.12, 0.08, "painted_body")
        _add(em, f"drl_{side}", _panel(spec["drl"](sign), exponent=2.3), f"made:DaytimeRunningLamp#drl_{side}", drl, 0.10, 0.06, f"headlamp_{side}")
        _add(em, f"indicator_{side}", _panel(spec["indicator"](sign), exponent=2.4), f"made:Headlamp#indicator_{side}", amber, 0.22, 0.08, f"headlamp_{side}")
        if spec.get("side_repeater"):
            # Side-facing amber repeater. Roof rails stay omitted; glass stays inset.
            _add(em, f"side_repeater_{side}", _panel(spec["side_repeater"](sign), exponent=2.4), f"made:Headlamp#side_repeater_{side}", amber, 0.20, 0.04, "painted_body")
        _add(em, f"taillamp_{side}", _panel(spec["tail"](sign), k=K_PART, exponent=2.5, frame=spec["tail_frame"]), f"made:Taillamp#taillamp_{side}", tail, 0.18, 0.08, spec.get("tail_parent", "painted_body"))
        _add(em, f"door_f_{side}", _panel(spec["door"](sign, True), exponent=2.7), f"made:HingedDoor#door_f_{side}", spec["door_paint"], 0.38, 0.30, "painted_body")
        _add(em, f"door_r_{side}", _panel(spec["door"](sign, False), exponent=2.7), f"made:HingedDoor#door_r_{side}", spec["door_paint"], 0.38, 0.30, "painted_body")
        _add(em, f"front_door_glass_{side}", _panel(spec["side_glass"](sign, True), exponent=2.2), f"made:SideWindow#front_door_glass_{side}", glass, 0.06, 0.12, "painted_body")
        _add(em, f"rear_door_glass_{side}", _panel(spec["side_glass"](sign, False), exponent=2.2), f"made:SideWindow#rear_door_glass_{side}", glass, 0.06, 0.12, "painted_body")
        if spec.get("quarter"):
            _add(em, f"cargo_quarter_glass_{side}", _panel(spec["quarter"](sign), exponent=2.2), f"made:SideWindow#cargo_quarter_glass_{side}", glass, 0.06, 0.12, "painted_body")
        _add(em, f"mirror_{side}", _panel(spec["mirror"](sign), exponent=2.4), f"made:WingMirror#mirror_{side}", spec["door_paint"], 0.36, 0.40, f"door_f_{side}")
        _add(em, f"arch_{side}_f", _arch(sign, spec["wheel_z"], spec["arch_x"], spec["arch_y"], spec["arch_r"], 0.046), f"made:WheelArchCladding#arch_{side}_f", clad, 0.84, 0.04, "cladding")
        _add(em, f"arch_{side}_r", _arch(sign, -spec["wheel_z"], spec["arch_x"], spec["arch_y"], spec["arch_r"], 0.046), f"made:WheelArchCladding#arch_{side}_r", clad, 0.84, 0.04, "cladding")
        # Roof rails were the floating rods. Omit them. Do not loft a bar above the crown.
        for axle, z_w in (("f", spec["wheel_z"]), ("r", -spec["wheel_z"])):
            wx = sign * spec["wheel_x"]
            tyre, hub = _tyre((wx, spec["tyre_r"], z_w), spec["tyre_r"])
            tag = f"{side}{axle}"
            _add(em, f"tyre_{tag}", tyre, f"made:WheelTire#tyre_{tag}", rubber, 0.92, 0.02, "painted_body")
            _add(em, f"rim_{tag}", _rim(hub, spec["tyre_r"]), f"made:WheelRim#rim_{tag}", alloy, 0.22, 0.86, f"tyre_{tag}")
            for n in range(spec["spokes"]):
                ang = (2.0 * math.pi * n / spec["spokes"]) + spec["spoke_phase"]
                _add(em, f"spoke_{tag}_{n}", _spoke(hub, ang, spec["tyre_r"], spec["spoke_half"]), f"made:WheelRim#spoke_{tag}_{n}", alloy, 0.24, 0.84, f"rim_{tag}")
            _add(em, f"caliper_{tag}", _panel([
                ((hub[0], hub[1] + 0.02, hub[2] + 0.05), 0.028, 0.018),
                ((hub[0], hub[1] + 0.07, hub[2] + 0.09), 0.04, 0.022),
                ((hub[0], hub[1] + 0.02, hub[2] + 0.13), 0.024, 0.016),
            ], exponent=2.3), f"made:BrakeCaliper#caliper_{tag}", cal, 0.38, 0.55, "painted_body")
    _add(em, "windshield", _panel(spec["windshield"], exponent=2.3), "made:Windshield#windshield", glass, 0.05, 0.14, spec.get("windshield_parent", "greenhouse"))
    _add(em, "rear_tailgate_glass", _panel(spec["tail_glass"], exponent=2.3), "made:RearWindow#rear_tailgate_glass", glass, 0.05, 0.14, spec.get("tail_glass_parent", "greenhouse"))
    _add(em, "tailgate", _panel(spec["tailgate"], exponent=2.8), "made:Tailgate#tailgate", spec["door_paint"], 0.38, 0.30, "painted_body")
    if spec["spoiler"]:
        _add(em, "spoiler", _shell(spec["spoiler"], k=K_PART, exponent=2.5), "made:Tailgate#spoiler", paint, 0.34, 0.40, spec.get("spoiler_parent", "tailgate"))
    _add(em, "steering_wheel", kit.steering_wheel_sections(spec["steer_at"], 0.175, 0.014), "made:SteeringWheel#steering_wheel", cabin, 0.48, 0.16, "greenhouse")
    _add(em, "dash", _shell(spec["dash"], k=K_PART, exponent=2.5), "made:InstrumentPanel#dash", cabin, 0.68, 0.08, "greenhouse")
    for name, origin in (("driver", spec["seat_d"]), ("passenger", spec["seat_p"])):
        ox, oy, oz = origin
        _add(em, f"seat_{name}_cushion", _panel([
            ((ox, oy + 0.05, oz + 0.02), 0.045, 0.16),
            ((ox, oy + 0.07, oz + 0.18), 0.055, 0.18),
            ((ox, oy + 0.04, oz + 0.36), 0.035, 0.14),
        ], exponent=2.3), f"made:Seat#seat_{name}_cushion", seat, 0.74, 0.02, "painted_body")
        _add(em, f"seat_{name}_back", _panel([
            ((ox, oy + 0.16, oz - 0.02), 0.15, 0.045),
            ((ox, oy + 0.42, oz - 0.06), 0.16, 0.05),
            ((ox, oy + 0.68, oz - 0.02), 0.12, 0.04),
        ], exponent=2.4, frame="up"), f"made:Seat#seat_{name}_back", seat, 0.74, 0.02, f"seat_{name}_cushion")
    _add(em, "cargo_deck", _shell(spec["cargo"], k=K_PART, exponent=2.4), "made:CargoBay#cargo_deck", [0.12, 0.12, 0.13], 0.70, 0.06, "painted_body")
    for i, x in enumerate(spec["guard_xs"]):
        deck_y = spec.get("guard_y", 0.42)
        _add(em, f"cargo_guard_{i}", kit.tube_sections(
            [(x, deck_y, spec["guard_z"]), (x, deck_y + 0.28, spec["guard_z"]), (x, deck_y + 0.52, spec["guard_z"])],
            0.012, 0.010, k=K_PART,
        ), f"made:CargoDogGuard#cargo_guard_{i}", chrome, 0.32, 0.78, "cargo_deck")
    _add(em, "tow_hitch", kit.tube_sections(spec["hitch"], 0.022, 0.018, k=K_PART), "made:TowHitch#tow_hitch", chrome, 0.30, 0.80, "rear_skid")
    if spec["shoulder"]:
        for sign, side in ((1.0, "l"), (-1.0, "r")):
            _add(em, f"shoulder_{side}", kit.tube_sections(spec["shoulder"](sign), 0.012, 0.010, k=K_PART), f"made:BodyShell#shoulder_{side}", spec["shoulder_color"], 0.30, 0.55, "painted_body")
    return em


def seal_tail(spec: dict) -> str:
    slug = spec["slug"]
    entity = f"https://qualia.poiesis.org/entities/{slug}"
    s = spec
    tint = ",".join(f"{c:.3f}" for c in s["tint"])
    stops = kit.multi_zone_colour_stops(
        [s["paint"], s["cladding"], [0.22, 0.58, 0.78], [0.86, 0.07, 0.05], [0.74, 0.76, 0.79]],
        band_strength=0.32, contrast=0.28,
    )
    wx, wy, wz = s["wheel_x"], s["tyre_r"] + 0.004, s["wheel_z"]
    chassis_mass = round(s["mass"] * 0.34, 2)
    return f"""
let frame_mesh = capability.invoke("hypermedia.manifold.simplify", {{mesh: assembly.mesh, mode: "decimate", target_triangles: 16000, max_error: 0.006}});
let unwrapped = capability.invoke("hypermedia.surface.unwrap_slim", {{mesh: frame_mesh, iterations: 4}});
let mikkt = capability.invoke("hypermedia.surface.compute_mikktspace", {{mesh: frame_mesh, uvs: unwrapped.uvs}});
let surface_maps = capability.invoke("hypermedia.surface.synthesize_maps", {{side: 512, seed: {s['seed']}, tint: [{tint}], contrast: {stops['contrast']:.2f}, relief: 0.004, bands: [10, 3], band_strength: {stops['band_strength']:.2f}, roughness: 0.36, metallic: 0.22}});
let surface_pbr_set = capability.invoke("hypermedia.surface.pack_pbr_set", {{colour: surface_maps.colour, normal: surface_maps.normal, orm: surface_maps.orm}});
// Synth 0.0.41.23 MAT1 binding rejects coat_weight other than 0. Low roughness plus metallic carries the automotive paint read.
let bsdf = capability.invoke("hypermedia.surface.compile_bsdf_graph", {{closure: "principled_v2", base_color: [{tint}], roughness: 0.34, metallic: 0.28, ior: 1.5, coat_weight: 0.0, thin_film_nm: 0.0}});
let pbr_base = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{mesh: frame_mesh, source_10d: unwrapped.container_10d, tangents: mikkt.tangents, bsdf_graph: bsdf.bsdf_json, colour_map: surface_pbr_set.colour, normal_map: surface_pbr_set.normal, orm_map: surface_pbr_set.orm, albedo: surface_maps.colour, entity_iri: "{entity}", topology: true, spatial_index: true}});
let cdag = capability.invoke("hypermedia.manifold.build_cluster_dag_and_impostor", {{source_10d: pbr_base, bake_octahedral_impostor: false}});
let skl2 = capability.invoke("hypermedia.kinetics.compile_skl2_rig", {{source: pbr_base, joints: [{{ iri: "{entity}#joint_chassis_body", swing_twist_rad: [0.0800,0.0800,-0.0500,0.0500], solver_regime: 0, bone_length_m: 1.2000, segment_mass_kg: {chassis_mass:.2f}, epistemic_tier: 1, confidence_q8: 230 }},{{ iri: "{entity}#joint_steer_rack", parent: 0, swing_twist_rad: [0.1500,0.1500,-0.2000,0.2000], solver_regime: 1, bone_length_m: 1.2000, segment_mass_kg: 8.00, epistemic_tier: 1, confidence_q8: 230 }},{{ iri: "{entity}#joint_knuckle_fl", parent: 1, swing_twist_rad: [0.2000,0.2000,-0.5500,0.5500], solver_regime: 1, bone_length_m: 0.2800, segment_mass_kg: 6.00, epistemic_tier: 1, confidence_q8: 230 }},{{ iri: "{entity}#joint_knuckle_fr", parent: 1, swing_twist_rad: [0.2000,0.2000,-0.5500,0.5500], solver_regime: 1, bone_length_m: 0.2800, segment_mass_kg: 6.00, epistemic_tier: 1, confidence_q8: 230 }},{{ iri: "{entity}#joint_wheel_fl", parent: 2, swing_twist_rad: [0.1200,0.1200,-3.1000,3.1000], solver_regime: 1, bone_length_m: {s['tyre_r']*2:.4f}, segment_mass_kg: 18.00, epistemic_tier: 1, confidence_q8: 230 }},{{ iri: "{entity}#joint_wheel_fr", parent: 3, swing_twist_rad: [0.1200,0.1200,-3.1000,3.1000], solver_regime: 1, bone_length_m: {s['tyre_r']*2:.4f}, segment_mass_kg: 18.00, epistemic_tier: 1, confidence_q8: 230 }},{{ iri: "{entity}#joint_wheel_rl", parent: 0, swing_twist_rad: [0.1200,0.1200,-3.1000,3.1000], solver_regime: 1, bone_length_m: {s['tyre_r']*2:.4f}, segment_mass_kg: 18.00, epistemic_tier: 1, confidence_q8: 230 }},{{ iri: "{entity}#joint_wheel_rr", parent: 0, swing_twist_rad: [0.1200,0.1200,-3.1000,3.1000], solver_regime: 1, bone_length_m: {s['tyre_r']*2:.4f}, segment_mass_kg: 18.00, epistemic_tier: 1, confidence_q8: 230 }},{{ iri: "{entity}#joint_caliper_fl", parent: 2, swing_twist_rad: [0.0400,0.0400,-0.0400,0.0400], solver_regime: 0, bone_length_m: 0.1200, segment_mass_kg: 3.20, epistemic_tier: 1, confidence_q8: 230 }},{{ iri: "{entity}#joint_caliper_fr", parent: 3, swing_twist_rad: [0.0400,0.0400,-0.0400,0.0400], solver_regime: 0, bone_length_m: 0.1200, segment_mass_kg: 3.20, epistemic_tier: 1, confidence_q8: 230 }},{{ iri: "{entity}#joint_caliper_rl", parent: 0, swing_twist_rad: [0.0400,0.0400,-0.0400,0.0400], solver_regime: 0, bone_length_m: 0.1200, segment_mass_kg: 3.20, epistemic_tier: 1, confidence_q8: 230 }},{{ iri: "{entity}#joint_caliper_rr", parent: 0, swing_twist_rad: [0.0400,0.0400,-0.0400,0.0400], solver_regime: 0, bone_length_m: 0.1200, segment_mass_kg: 3.20, epistemic_tier: 1, confidence_q8: 230 }},{{ iri: "{entity}#joint_door_fl", parent: 0, swing_twist_rad: [0.1500,0.1500,-1.3500,0.0500], solver_regime: 1, bone_length_m: 1.0500, segment_mass_kg: 22.00, epistemic_tier: 1, confidence_q8: 230 }},{{ iri: "{entity}#joint_door_fr", parent: 0, swing_twist_rad: [0.1500,0.1500,-0.0500,1.3500], solver_regime: 1, bone_length_m: 1.0500, segment_mass_kg: 22.00, epistemic_tier: 1, confidence_q8: 230 }},{{ iri: "{entity}#joint_door_rl", parent: 0, swing_twist_rad: [0.1500,0.1500,-1.2500,0.0500], solver_regime: 1, bone_length_m: 0.9500, segment_mass_kg: 20.00, epistemic_tier: 1, confidence_q8: 230 }},{{ iri: "{entity}#joint_door_rr", parent: 0, swing_twist_rad: [0.1500,0.1500,-0.0500,1.2500], solver_regime: 1, bone_length_m: 0.9500, segment_mass_kg: 20.00, epistemic_tier: 1, confidence_q8: 230 }},{{ iri: "{entity}#joint_tailgate", parent: 0, swing_twist_rad: [1.1500,1.1500,-0.0800,0.0800], solver_regime: 1, bone_length_m: 0.7000, segment_mass_kg: 16.00, epistemic_tier: 1, confidence_q8: 230 }},{{ iri: "{entity}#joint_steering_wheel", parent: 0, swing_twist_rad: [0.2000,0.2000,-2.8000,2.8000], solver_regime: 1, bone_length_m: 0.1800, segment_mass_kg: 1.40, epistemic_tier: 1, confidence_q8: 230 }}]}});
let rig_binds = [{{ iri: "{entity}#joint_chassis_body", world_position_m: [0.0000, {s['clearance']:.4f}, 0.0000], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},{{ iri: "{entity}#joint_steer_rack", world_position_m: [0.0000, {wy:.4f}, {wz:.4f}], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},{{ iri: "{entity}#joint_knuckle_fl", world_position_m: [{wx:.4f}, {wy:.4f}, {wz:.4f}], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},{{ iri: "{entity}#joint_knuckle_fr", world_position_m: [{-wx:.4f}, {wy:.4f}, {wz:.4f}], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},{{ iri: "{entity}#joint_wheel_fl", world_position_m: [{wx:.4f}, {wy:.4f}, {wz:.4f}], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},{{ iri: "{entity}#joint_wheel_fr", world_position_m: [{-wx:.4f}, {wy:.4f}, {wz:.4f}], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},{{ iri: "{entity}#joint_wheel_rl", world_position_m: [{wx:.4f}, {wy:.4f}, {-wz:.4f}], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},{{ iri: "{entity}#joint_wheel_rr", world_position_m: [{-wx:.4f}, {wy:.4f}, {-wz:.4f}], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},{{ iri: "{entity}#joint_caliper_fl", world_position_m: [{wx:.4f}, {wy:.4f}, {wz+0.06:.4f}], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},{{ iri: "{entity}#joint_caliper_fr", world_position_m: [{-wx:.4f}, {wy:.4f}, {wz+0.06:.4f}], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},{{ iri: "{entity}#joint_caliper_rl", world_position_m: [{wx:.4f}, {wy:.4f}, {-wz+0.06:.4f}], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},{{ iri: "{entity}#joint_caliper_rr", world_position_m: [{-wx:.4f}, {wy:.4f}, {-wz+0.06:.4f}], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},{{ iri: "{entity}#joint_door_fl", world_position_m: [{wx:.4f}, 0.9000, {wz-0.12:.4f}], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},{{ iri: "{entity}#joint_door_fr", world_position_m: [{-wx:.4f}, 0.9000, {wz-0.12:.4f}], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},{{ iri: "{entity}#joint_door_rl", world_position_m: [{wx:.4f}, 0.9000, 0.0500], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},{{ iri: "{entity}#joint_door_rr", world_position_m: [{-wx:.4f}, 0.9000, 0.0500], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},{{ iri: "{entity}#joint_tailgate", world_position_m: [0.0000, 1.0500, {-s['length']/2+0.08:.4f}], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }},{{ iri: "{entity}#joint_steering_wheel", world_position_m: [{s['steer_at'][0]:.4f}, {s['steer_at'][1]:.4f}, {s['steer_at'][2]:.4f}], world_rotor_wxyz: [1.0, 0.0, 0.0, 0.0] }}];
let base_skin = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {{source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope", falloff_m: 1.6, actor_group_iri: "{entity}#joint_chassis_body", context_iri: "{entity}"}});
let skinned = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {{source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope", falloff_m: 1.6, actor_group_iri: "{entity}#joint_chassis_body", context_iri: "{entity}", morph_targets: [{{iri: "{entity}#morph_TyreContactPatchSquash", deltas: [{{vertex: 0, position_m: [0.0, -0.012, 0.0]}}, {{vertex: 1, position_m: [0.0, -0.010, 0.004]}}]}}, {{iri: "{entity}#morph_SuspensionLoadSag", deltas: [{{vertex: 2, position_m: [0.0, -0.018, 0.0]}}, {{vertex: 3, position_m: [0.0, -0.014, 0.0]}}]}}]}});
let pheno_light = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {{source: base_skin.mesh, steps: 2, step_s: 0.012, mass_kg: {s['mass']*0.92:.1f}, rest_height_m: {s['height']:.3f}, pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: -0.008, initial_spring_velocity_m_s: 0.0}});
let pheno_laden = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {{source: base_skin.mesh, steps: 2, step_s: 0.012, mass_kg: {s['mass']*1.12:.1f}, rest_height_m: {s['height']:.3f}, pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: 0.010, initial_spring_velocity_m_s: 0.0}});
let eont_10d = capability.invoke("qualia.manifold.compile_ssm1_and_eont_affordances", {{source: skl2.container_10d, taxon_iri: "{entity}", envelope: {{length_m: [2.0, {s['length']*1.4:.3f}], width_m: [1.2, {s['width']*1.6:.3f}], height_m: [1.0, {s['height']*1.5:.3f}], mass_kg: [{s['mass']*0.7:.1f}, {s['mass']*1.8:.1f}]}}, frame_mass_kg: {s['mass']:.1f}, phenotypes: [{{mesh: base_skin.mesh, mass_kg: {s['mass']:.1f}}}, {{mesh: pheno_light.mesh, mass_kg: {s['mass']*0.92:.1f}}}, {{mesh: pheno_laden.mesh, mass_kg: {s['mass']*1.12:.1f}}}], mode_count: 2, affordances: [{{ action_iri: "{entity}#trigger_driver_enter_exit", anchor_joint_iri: "{entity}#joint_door_fl", capability_iri: "https://qualia.poiesis.org/ontology#DriverEnterExit", topic_iri: "https://qualia.poiesis.org/topic/trigger_driver_enter_exit", category: "physical" }},{{ action_iri: "{entity}#trigger_buddy_board_wagon_bay", anchor_joint_iri: "{entity}#joint_door_rl", capability_iri: "https://qualia.poiesis.org/ontology#CompanionBoardWagonBay", topic_iri: "https://qualia.poiesis.org/topic/trigger_buddy_board_wagon_bay", category: "physical" }},{{ action_iri: "{entity}#trigger_open_tailgate_camp_setup", anchor_joint_iri: "{entity}#joint_tailgate", capability_iri: "https://qualia.poiesis.org/ontology#TailgateCampSetup", topic_iri: "https://qualia.poiesis.org/topic/trigger_open_tailgate_camp_setup", category: "physical" }},{{ action_iri: "{entity}#trigger_headlights_day_night", anchor_joint_iri: "{entity}#joint_chassis_body", capability_iri: "https://qualia.poiesis.org/ontology#HeadlampDayNight", topic_iri: "https://qualia.poiesis.org/topic/trigger_headlights_day_night", category: "sensing" }},{{ action_iri: "{entity}#trigger_hitch_trailer", anchor_joint_iri: "{entity}#joint_chassis_body", capability_iri: "https://qualia.poiesis.org/ontology#TrailerHitchCouple", topic_iri: "https://qualia.poiesis.org/topic/trigger_hitch_trailer", category: "physical" }},{{ action_iri: "{entity}#trigger_park_at_showground_bay", anchor_joint_iri: "{entity}#joint_chassis_body", capability_iri: "https://qualia.poiesis.org/ontology#ShowgroundBayPark", topic_iri: "https://qualia.poiesis.org/topic/trigger_park_at_showground_bay", category: "physical" }}], developmental_keyframes: [{{age_days: 0.0, stage: 1, crown_scale: 1.0, trunk_scale: 1.0, lai_multiplier: 1.0}}, {{age_days: 1825.0, stage: 2, crown_scale: 1.0, trunk_scale: 1.0, lai_multiplier: 0.98}}, {{age_days: 3650.0, stage: 3, crown_scale: 1.0, trunk_scale: 1.0, lai_multiplier: 0.95}}]}});
let gtop_res = capability.invoke("qualia.topology.harbour_gtop_geometry_graphs", {{source: base_skin.mesh, geometry_iri: "{entity}#gtop", metric_regime: "Euclidean", graphs: [{{graph_iri: "{entity}#socket_driver_tim_v4_socket_passenger_buddy_socket_wagon_dog_bay_socket_roof_rack_socket_tow_hitch", role: "SemanticOverlay", morphology: "DirectedMultigraph", anchors: [{{domain: "Vertex", cell_index: 0}}, {{domain: "Vertex", cell_index: 1}}, {{domain: "Vertex", cell_index: 2}}, {{domain: "Vertex", cell_index: 3}}, {{domain: "Vertex", cell_index: 4}}], edges: []}}]}});
let clip_idle = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {{keyframes:[{{time:0.0,value:[0.0,0.0,0.0]}},{{time:1.0,value:[0.0,0.0,0.0]}}], fps:24, duration:1.2, easing:"linear", property:"rotation"}});
let clip_spin = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {{keyframes:[{{time:0.0,value:[0.0,0.0,0.0]}},{{time:1.0,value:[6.2832,0.0,0.0]}}], fps:24, duration:0.8, easing:"linear", property:"rotation"}});
let clip_steer = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {{keyframes:[{{time:0.0,value:[0.0,0.0,0.0]}},{{time:0.5,value:[0.0,0.42,0.0]}},{{time:1.0,value:[0.0,-0.42,0.0]}}], fps:24, duration:2.0, easing:"ease_in_out", property:"rotation"}});
let clip_jounce = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {{keyframes:[{{time:0.0,value:[0.0,0.0,0.0]}},{{time:0.25,value:[0.0,-0.04,0.0]}},{{time:0.5,value:[0.0,0.03,0.0]}},{{time:1.0,value:[0.0,0.0,0.0]}}], fps:24, duration:1.0, easing:"smoothstep", property:"position"}});
let clip_tail = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {{keyframes:[{{time:0.0,value:[0.0,0.0,0.0]}},{{time:1.0,value:[1.15,0.0,0.0]}}], fps:24, duration:1.4, easing:"ease_in_out", property:"rotation"}});
let clip_doors = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {{keyframes:[{{time:0.0,value:[0.0,0.0,0.0]}},{{time:1.0,value:[0.0,1.10,0.0]}}], fps:24, duration:1.3, easing:"ease_in_out", property:"rotation"}});
let nla_eval = capability.invoke("hypermedia.kinetics.evaluate_nla_channelbag", {{strips: [{{name:"IdleParked", start_time:0.0, end_time:1.2, weight:1.0, blend_mode:"replace", start_val:[0.0,0.0,0.0], end_val:[0.0,0.0,0.0], transition:"linear"}}, {{name:"DriveCruiseWheelSpin", start_time:0.0, end_time:0.8, weight:1.0, blend_mode:"replace", start_val:[0.0,0.0,0.0], end_val:[6.2832,0.0,0.0], transition:"linear"}}, {{name:"SteerAckermannSweep", start_time:0.0, end_time:2.0, weight:1.0, blend_mode:"add", start_val:[0.0,-0.42,0.0], end_val:[0.0,0.42,0.0], transition:"sine"}}, {{name:"SuspensionJounceRebound", start_time:0.0, end_time:1.0, weight:0.8, blend_mode:"add", start_val:[0.0,-0.04,0.0], end_val:[0.0,0.03,0.0], transition:"sine"}}, {{name:"TailgateCampOpenClose", start_time:0.0, end_time:1.4, weight:1.0, blend_mode:"replace", start_val:[0.0,0.0,0.0], end_val:[1.15,0.0,0.0], transition:"cubic"}}, {{name:"DoorsOpenClose", start_time:0.0, end_time:1.3, weight:1.0, blend_mode:"replace", start_val:[0.0,0.0,0.0], end_val:[0.0,1.10,0.0], transition:"cubic"}}], eval_time: 0.6}});
let ik_ackermann = capability.invoke("hypermedia.kinetics.solve_two_bone_ik", {{root: [0.0, {wy:.3f}, {wz:.3f}], target: [{wx:.3f}, {wy:.3f}, {wz+0.08:.3f}], pole: [0.0, 1.0, 0.0], upper_length: 0.55, lower_length: 0.42}});
let xpbd_state = capability.invoke("hypermedia.kinetics.step_island_xpbd", {{bodies: [{{id: "chassis", position: [0.0, 0.55, 0.0], velocity: [0.0, 0.0, 0.0], radius: 0.8, inv_mass: 0.0}}, {{id: "wheel_fl", position: [{wx:.3f}, {wy:.3f}, {wz:.3f}], velocity: [0.0, 0.0, 0.4], radius: {s['tyre_r']:.3f}, inv_mass: 0.05}}], area_override: {{bounds_min: [-8.0, -1.0, -8.0], bounds_max: [8.0, 6.0, 8.0], gravity: [0.0, -9.81, 0.0], linear_damping: 0.2, wind: [0.0, 0.0, 0.0]}}, dt: 0.016, steps: 4, substeps: 2, ground_y: 0.0}});
let motor_fti = capability.invoke("hypermedia.kinetics.interpolate_motor_fti", {{prev_position: [0.0, {wy:.3f}, 0.0], prev_rotation: [0.0, 0.0, 0.0, 1.0], curr_position: [0.0, {wy:.3f}, 0.2], curr_rotation: [0.3827, 0.0, 0.0, 0.9239], alpha: 0.5, teleport: false}});
let lod1_mesh = capability.invoke("hypermedia.manifold.simplify", {{mesh: frame_mesh, mode: "decimate", target_triangles: 1800, max_error: 0.03}});
let lod2_mesh = capability.invoke("hypermedia.manifold.simplify", {{mesh: frame_mesh, mode: "decimate", target_triangles: 640, max_error: 0.07}});
let lod1_10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{mesh: lod1_mesh, albedo: surface_maps.colour, entity_iri: "{entity}#lod1", topology: true, spatial_index: true}});
let lod2_10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{mesh: lod2_mesh, albedo: surface_maps.colour, entity_iri: "{entity}#lod2", topology: true, spatial_index: true}});
let material_m64 = capability.invoke("hypermedia.geodesy.compile_m64", {{origin_lat_lon: [-35.29, 149.13], base_elevation_m: 556.0, grid_side: 16, record_mode: "strata", strokes: [{{op: "smooth", x: 8.0, y: 8.0, radius: 6.0, strength: 0.2, falloff: "gaussian"}}]}});
let field_emf = capability.invoke("hypermedia.electromagnetics.compile_emf", {{origin: [-2.2, 0.0, -2.6], voxel_size: 0.8, grid_dims: [4, 3, 6], epoch_s: 1732060800.0, sources: [{{position: [0.0, 0.7, {wz:.2f}], e_amplitude: [6.0, 4.0, 9.0], wavelength_nm: 555.0, phase: 0.0, stokes: [0.1, 0.02, 0.0]}}], dipoles: [{{position: [0.0, 0.5, 0.4], dipole_moment: [0.02, 0.01, 0.04], carrier_hz: 1800000000.0, potential_v: 12.0, label: "vehicle_12v_bus"}}], constitutive: {{epsilon_r: 4.2, mu_r: 1.0, conductivity_s_per_m: 0.02, model: "painted_steel_wagon", label: "{slug} field"}}}});
let spectral_slice = capability.invoke("hypermedia.electromagnetics.render_spectral_slice", {{emf: field_emf, axis: "y", slice_index: 1, width: 256, height: 256, exposure: 1.1}});
let spectral_slice_png = capability.invoke("hypermedia.radiance.encode_rgba_png", {{image: spectral_slice}});
let tone_a = capability.invoke("hypermedia.acoustics.synthesize_tone", {{frequency: {s['freq']:.1f}, sample_rate: 48000, frames: 24000, amplitude: 0.40}});
let tone_af = capability.invoke("hypermedia.acoustics.filter_biquad", {{audio: tone_a, mode: "lowpass", cutoff_hz: {s['freq']*4:.1f}, q: 0.7, gain_db: 0.0}});
let tone_b = capability.invoke("hypermedia.acoustics.synthesize_tone", {{frequency: {s['freq']*2:.1f}, sample_rate: 48000, frames: 24000, amplitude: 0.22}});
let tone_bf = capability.invoke("hypermedia.acoustics.filter_biquad", {{audio: tone_b, mode: "bandpass", cutoff_hz: {s['freq']*2:.1f}, q: 1.8, gain_db: 0.5}});
let cue_mix = capability.invoke("hypermedia.acoustics.mix_tracks", {{tracks: [{{audio: tone_af, gain: 0.80, offset_seconds: 0.0, fade_in_seconds: 0.04, fade_out_seconds: 0.12}}, {{audio: tone_bf, gain: 0.55, offset_seconds: 0.02, fade_in_seconds: 0.05, fade_out_seconds: 0.10}}], master_gain: 0.85}});
let cue_qac = capability.invoke("hypermedia.acoustics.encode_aac", {{audio: cue_mix, bitrate: 96000, format: "qac", species_id: "urn:qualia:artefact:{slug.replace('-', '_')}", cue_profile: "engine_and_tailgate_v1"}});
let vbc = capability.invoke("qualia.vibe.decompile_merge_and_legislate_cof", {{op: "compile_vibe_bytecode", parameters: {{source: "actuation.vibe"}}}});
let mut asset = {{ files: [
    {{key: "{slug}.10d", resource: assembly.container_10d}},
    {{key: "{slug}-pbr.10d", resource: eont_10d.container_10d}},
    {{key: "lods/lod0.10d", resource: skinned.container_10d}},
    {{key: "lods/lod1.10d", resource: lod1_10d}},
    {{key: "lods/lod2.10d", resource: lod2_10d}},
    {{key: "{slug}-gtop.q42", resource: gtop_res.gtop}},
    {{key: "{slug}-material.m64", resource: material_m64}},
    {{key: "{slug}-field.emf", resource: field_emf}},
    {{key: "{slug}-cue.qac", resource: cue_qac}},
    {{key: "actuation.vbc", resource: vbc}},
    {{key: "surface-albedo.png", resource: surface_pbr_set.colour}},
    {{key: "surface-normal.png", resource: surface_pbr_set.normal}},
    {{key: "surface-orm.png", resource: surface_pbr_set.orm}},
    {{key: "spectral-slice.png", resource: spectral_slice_png}},
    {{key: "turnaround.png", resource: assembly.turntable_png}},
    {{key: "blueprint.svg", resource: assembly.blueprint_svg}}
] }};
"""


def _lamp_pair(sign, z0, z1, y, x0, x1, vh, th):
    return [
        ((sign * x0, y, z0), vh * 0.8, th),
        ((sign * (x0 + x1) * 0.5, y + 0.01, z1), vh, th * 1.3),
        ((sign * x1, y - 0.01, z0 + 0.02), vh * 0.7, th),
    ]


def volvo_spec() -> dict:
    wz = 1.3815
    def door(sign, front):
        # Inboard of the glass, centred on a body station so the skin touches the shell.
        if front:
            cy, rl, zs = 0.92, 0.815, (0.20, 0.45, 0.72)
        else:
            cy, rl, zs = 0.94, 0.815, (-0.95, -0.40, 0.02)
        x = sign * (rl - 0.020)
        return [((x, cy, z), 0.24, 0.010) for z in zs]
    def side_glass(sign, front):
        # Middle station is a body ring so the inner vertex lands on the equator.
        if front:
            cy, rl, zs = 0.92, 0.815, (0.18, 0.45, 0.78)
        else:
            cy, rl, zs = 0.94, 0.815, (-0.95, -0.40, -0.15)
        x = sign * (rl + 0.004)
        heights = (0.13, 0.16, 0.13)
        return [((x, cy, z), height, 0.004) for z, height in zip(zs, heights)]
    def quarter(sign):
        x = sign * (0.835 + 0.004)
        return [((x, 0.94, -1.62), 0.12, 0.004), ((x, 0.94, -1.40), 0.15, 0.004), ((x, 0.94, -1.16), 0.12, 0.004)]
    def tail(sign):
        # Proud of the tailgate so the full-height D-pillar lamp is not buried.
        return [
            ((sign * 0.48, 0.78, -2.22), 0.08, 0.03),
            ((sign * 0.50, 0.98, -2.26), 0.10, 0.034),
            ((sign * 0.46, 1.16, -2.20), 0.07, 0.028),
        ]
    def rail(sign):
        return [(sign * 0.58, 1.60, -1.45), (sign * 0.58, 1.62, 0.1), (sign * 0.56, 1.58, 1.05)]
    def shoulder(sign):
        # Beltline moulding ends at the A-pillar. It must not shoot off the front fender.
        return [(sign * 0.78, 1.02, -1.40), (sign * 0.82, 1.05, 0.45), (sign * 0.74, 1.00, 0.95)]
    def mirror(sign):
        x0 = sign * (0.815 - 0.020)
        return [((x0, 0.92, 0.45), 0.030, 0.018), ((sign * 0.98, 0.98, 0.58), 0.042, 0.036), ((sign * 0.90, 0.96, 0.66), 0.026, 0.020)]
    def side_repeater(sign):
        # 45 x 16 x 8 mm amber repeater, inner face on the fender behind the front arch.
        x = sign * (0.795 + 0.004)
        return [((x, 0.77, 0.928), 0.008, 0.004), ((x, 0.77, 0.950), 0.008, 0.004), ((x, 0.77, 0.972), 0.008, 0.004)]
    return {
        "slug": "volvo-xc70-2006-grey",
        "title": "2006 Volvo XC70 Cross Country slate grey",
        "length": 4.733, "width": 1.86, "height": 1.58, "clearance": 0.209,
        "mass": 1740.0, "tyre_r": 0.358, "wheel_z": wz, "wheel_x": 0.80,
        "arch_x": 0.96, "arch_y": 0.40, "arch_r": 0.42,
        "seed": 200606, "freq": 78.0, "spokes": 5, "spoke_phase": 0.15, "spoke_half": 0.016,
        "paint": [0.38, 0.42, 0.47], "hood_paint": [0.38, 0.42, 0.47],
        "door_paint": [0.38, 0.42, 0.47], "cladding": [0.08, 0.08, 0.09],
        "glass_tint": [0.10, 0.28, 0.36],
        "lamp_tint": [0.95, 0.92, 0.78], "drl_tint": [0.95, 0.92, 0.78],
        "tail_tint": [0.78, 0.10, 0.12], "bumper_tint": [0.08, 0.08, 0.09],
        "tail_parent": "tailgate", "windshield_parent": "hood", "tail_glass_parent": "painted_body",
        "tint": [0.38, 0.42, 0.47], "shoulder_color": [0.72, 0.76, 0.80],
        "body_exp": 3.15, "grille_exp": 3.3, "tail_frame": "up",
        "rings": [], "ring_y": 0.74, "ring_z": 2.32, "grille_bar": [
            ((0.16, 0.58, 2.30), 0.012, 0.016),
            ((0.0, 0.74, 2.34), 0.014, 0.018),
            ((-0.16, 0.90, 2.30), 0.012, 0.016),
        ],
        "body": [
            (-2.18, 0.46, 1.08, 0.72), (-1.85, 0.38, 1.46, 0.815),
            (-1.40, 0.34, 1.54, 0.835), (-0.40, 0.32, 1.56, 0.815),
            (0.45, 0.32, 1.52, 0.815), (0.95, 0.36, 1.18, 0.795),
            (1.40, 0.38, 0.98, 0.80), (1.85, 0.42, 0.86, 0.72), (2.18, 0.48, 0.70, 0.60),
        ],
        "clad": [
            (-2.36, 0.20, 0.52, 0.84), (-1.90, 0.18, 0.50, 0.94),
            (-1.38, 0.17, 0.46, 0.99), (-0.40, 0.20, 0.40, 0.78),
            (0.50, 0.20, 0.40, 0.78), (1.15, 0.18, 0.48, 0.98),
            (1.38, 0.17, 0.50, 1.01), (1.95, 0.20, 0.50, 0.90), (2.36, 0.22, 0.48, 0.82),
        ],
        "green": [
            (-1.40, 0.90, 1.50, 0.55), (-0.40, 0.86, 1.52, 0.60),
            (0.45, 0.88, 1.48, 0.56), (0.95, 0.96, 1.24, 0.40),
        ],
        "hood": [(1.00, 0.96, 1.12, 0.76), (1.45, 0.88, 1.04, 0.78), (1.90, 0.78, 0.94, 0.70), (2.16, 0.72, 0.84, 0.58)],
        "skid_f": [(2.05, 0.16, 0.28, 0.55), (2.28, 0.14, 0.26, 0.62), (2.40, 0.16, 0.24, 0.48)],
        "skid_r": [(-2.40, 0.16, 0.26, 0.50), (-2.24, 0.14, 0.28, 0.58), (-2.08, 0.18, 0.30, 0.46)],
        "grille": [((0.0, 0.74, 2.22), 0.16, 0.26), ((0.0, 0.74, 2.32), 0.18, 0.30), ((0.0, 0.72, 2.36), 0.14, 0.24)],
        "spoiler": None, "shoulder": shoulder,
        "lamp": lambda sign: _lamp_pair(sign, 2.16, 2.30, 0.70, 0.38, 0.72, 0.07, 0.045),
        "drl": lambda sign: _lamp_pair(sign, 2.24, 2.34, 0.82, 0.42, 0.70, 0.018, 0.02),
        "indicator": lambda sign: _lamp_pair(sign, 2.16, 2.32, 0.52, 0.55, 0.82, 0.055, 0.035),
        "tail": tail, "door": door, "side_glass": side_glass, "quarter": quarter, "mirror": mirror, "rail": rail,
        "side_repeater": side_repeater,
        "windshield": [((-0.55, 0.92, 1.45), 0.12, 0.016), ((0.0, 0.92, 1.45), 0.14, 0.016), ((0.55, 0.92, 1.45), 0.12, 0.016)],
        "tail_glass": [((-0.34, 1.32, -1.40), 0.22, 0.012), ((0.0, 1.32, -1.40), 0.22, 0.012), ((0.34, 1.32, -1.40), 0.22, 0.012)],
        "tailgate": [((0.0, 0.95, -2.20), 0.42, 0.62), ((0.0, 0.98, -2.28), 0.46, 0.66), ((0.0, 0.92, -2.16), 0.38, 0.58)],
        "dash": [(0.40, 1.02, 1.22, 0.58), (0.62, 1.06, 1.26, 0.62), (0.82, 1.02, 1.18, 0.50)],
        "steer_at": (-0.36, 1.02, 0.82),
        "seat_d": (-0.36, 0.40, 0.15), "seat_p": (0.36, 0.40, 0.15),
        "cargo": [(-1.85, 0.36, 0.48, 0.55), (-1.25, 0.34, 0.46, 0.62), (-0.75, 0.34, 0.44, 0.48)],
        "guard_xs": [-0.56, -0.10, 0.10, 0.56], "guard_z": -1.25, "guard_y": 0.44,
        "hitch": [(0.0, 0.32, -2.15), (0.0, 0.30, -2.42), (0.0, 0.28, -2.62)],
    }


def audi_spec() -> dict:
    wz = 1.404
    def door(sign, front):
        if front:
            cy, rl, zs = 0.77, 0.795, (0.22, 0.55, 0.88)
        else:
            cy, rl, zs = 0.81, 0.795, (-0.85, -0.25, 0.05)
        x = sign * (rl - 0.018)
        return [((x, cy, z), 0.20, 0.010) for z in zs]
    def side_glass(sign, front):
        if front:
            cy, rl, zs = 0.77, 0.795, (0.22, 0.55, 0.88)
        else:
            cy, rl, zs = 0.81, 0.795, (-0.85, -0.25, -0.05)
        x = sign * (rl + 0.004)
        heights = (0.12, 0.15, 0.12)
        return [((x, cy, z), height, 0.004) for z, height in zip(zs, heights)]
    def quarter(sign):
        x = sign * (0.815 + 0.004)
        return [((x, 0.81, -1.52), 0.11, 0.004), ((x, 0.81, -1.30), 0.14, 0.004), ((x, 0.81, -1.08), 0.11, 0.004)]
    def tail(sign):
        return [
            ((sign * 0.48, 0.74, -2.12), 0.05, 0.028),
            ((sign * 0.68, 0.78, -2.16), 0.055, 0.032),
            ((sign * 0.84, 0.72, -2.10), 0.042, 0.026),
        ]
    def rail(sign):
        return [(sign * 0.55, 1.14, -1.10), (sign * 0.60, 1.16, -0.15), (sign * 0.50, 1.12, 0.50)]
    def shoulder(sign):
        return [(sign * 0.76, 0.90, -1.30), (sign * 0.80, 0.94, -0.25), (sign * 0.72, 0.88, 0.55)]
    def mirror(sign):
        x0 = sign * (0.795 - 0.018)
        return [((x0, 0.77, 0.55), 0.028, 0.016), ((sign * 0.96, 0.84, 0.66), 0.038, 0.032), ((sign * 0.88, 0.82, 0.74), 0.024, 0.018)]
    return {
        "slug": "audi-a4-avant-2009-silver",
        "title": "2009 Audi A4 B8 Avant ice silver",
        "length": 4.703, "width": 1.826, "height": 1.395, "clearance": 0.14,
        "mass": 1610.0, "tyre_r": 0.328, "wheel_z": wz, "wheel_x": 0.76,
        "arch_x": 0.90, "arch_y": 0.36, "arch_r": 0.38,
        "seed": 200909, "freq": 132.0, "spokes": 10, "spoke_phase": 0.05, "spoke_half": 0.010,
        "paint": [0.80, 0.82, 0.86], "hood_paint": [0.84, 0.86, 0.90],
        "door_paint": [0.68, 0.70, 0.74], "cladding": [0.10, 0.10, 0.11],
        "glass_tint": [0.10, 0.28, 0.36],
        "windshield_parent": "painted_body", "tail_glass_parent": "painted_body",
        "tint": [0.80, 0.82, 0.86], "shoulder_color": [0.45, 0.47, 0.50],
        "body_exp": 3.35, "grille_exp": 3.6, "tail_frame": "lateral",
        "rings": [-0.135, -0.045, 0.045, 0.135], "ring_y": 0.62, "ring_z": 2.30,
        "grille_bar": None,
        "body": [
            (-2.16, 0.40, 0.95, 0.66), (-1.75, 0.30, 1.22, 0.775),
            (-1.30, 0.26, 1.36, 0.815), (-0.25, 0.24, 1.38, 0.795),
            (0.55, 0.26, 1.28, 0.795), (1.05, 0.28, 1.02, 0.775),
            (1.50, 0.30, 0.86, 0.76), (1.95, 0.32, 0.72, 0.66), (2.24, 0.36, 0.58, 0.52),
        ],
        "clad": [
            (-2.32, 0.15, 0.42, 0.78), (-1.85, 0.14, 0.40, 0.88),
            (-1.40, 0.13, 0.38, 0.94), (-0.20, 0.15, 0.34, 0.72),
            (0.70, 0.15, 0.34, 0.72), (1.20, 0.14, 0.40, 0.92),
            (1.40, 0.13, 0.42, 0.96), (1.95, 0.16, 0.40, 0.84), (2.32, 0.18, 0.38, 0.74),
        ],
        "green": [
            (-1.30, 0.78, 1.32, 0.52), (-0.25, 0.74, 1.34, 0.56),
            (0.55, 0.74, 1.24, 0.50), (1.05, 0.78, 1.08, 0.36),
        ],
        "hood": [(1.05, 0.86, 0.98, 0.72), (1.50, 0.76, 0.92, 0.74), (1.95, 0.66, 0.80, 0.64), (2.20, 0.58, 0.70, 0.50)],
        "skid_f": [(2.08, 0.12, 0.22, 0.48), (2.26, 0.11, 0.20, 0.54), (2.36, 0.13, 0.20, 0.40)],
        "skid_r": [(-2.36, 0.12, 0.22, 0.42), (-2.20, 0.11, 0.22, 0.50), (-2.05, 0.14, 0.24, 0.38)],
        "grille": [((0.0, 0.62, 2.16), 0.14, 0.32), ((0.0, 0.60, 2.28), 0.16, 0.36), ((0.0, 0.58, 2.34), 0.12, 0.30)],
        "spoiler": [(-1.36, 1.18, 1.32, 0.34), (-1.30, 1.22, 1.36, 0.40), (-1.22, 1.16, 1.30, 0.32)],
        "spoiler_parent": "greenhouse",
        "shoulder": shoulder,
        "lamp": lambda sign: _lamp_pair(sign, 2.12, 2.28, 0.64, 0.36, 0.74, 0.055, 0.04),
        "drl": lambda sign: _lamp_pair(sign, 2.20, 2.32, 0.74, 0.40, 0.76, 0.012, 0.016),
        "indicator": lambda sign: _lamp_pair(sign, 2.12, 2.30, 0.48, 0.58, 0.84, 0.05, 0.032),
        "tail": tail, "door": door, "side_glass": side_glass, "quarter": quarter, "mirror": mirror, "rail": rail,
        "windshield": [((-0.40, 0.86, 1.05), 0.16, 0.012), ((0.0, 0.86, 1.05), 0.16, 0.012), ((0.40, 0.86, 1.05), 0.16, 0.012)],
        "tail_glass": [((-0.30, 1.14, -1.30), 0.22, 0.012), ((0.0, 1.14, -1.30), 0.22, 0.012), ((0.30, 1.14, -1.30), 0.22, 0.012)],
        "tailgate": [((0.0, 0.82, -2.14), 0.32, 0.58), ((0.0, 0.86, -2.22), 0.36, 0.62), ((0.0, 0.80, -2.10), 0.28, 0.52)],
        "dash": [(0.50, 0.96, 1.16, 0.52), (0.70, 0.98, 1.18, 0.56), (0.88, 0.94, 1.10, 0.42)],
        "steer_at": (-0.32, 0.90, 0.55),
        "seat_d": (-0.34, 0.34, 0.20), "seat_p": (0.34, 0.34, 0.20),
        "cargo": [(-1.70, 0.32, 0.42, 0.50), (-1.15, 0.30, 0.40, 0.56), (-0.70, 0.30, 0.38, 0.44)],
        "guard_xs": [-0.50, -0.08, 0.08, 0.50], "guard_z": -1.15, "guard_y": 0.38,
        "hitch": [(0.0, 0.28, -2.10), (0.0, 0.26, -2.36), (0.0, 0.24, -2.55)],
    }


def render_vibe(spec: dict) -> str:
    em = build_emitter(spec)
    return em.source().rstrip() + "\n" + seal_tail(spec)


def run_cmd(args: list[str], timeout: int) -> None:
    print(">", " ".join(str(a) for a in args), flush=True)
    completed = subprocess.run(args, capture_output=True, text=True, timeout=timeout)
    tail = ((completed.stdout or "") + "\n" + (completed.stderr or ""))[-4000:]
    if completed.returncode != 0:
        print(tail)
        raise RuntimeError(f"command failed ({completed.returncode})")
    if tail.strip():
        print(tail[-1200:])


def produce_one(spec: dict) -> None:
    slug = spec["slug"]
    root = POIESIS / slug
    vibe_path = root / "source" / f"{slug}.vibe"
    text = render_vibe(spec)
    vibe_path.write_text(text, encoding="utf-8")
    print(f"wrote {vibe_path} ({len(text)} chars, parts={text.count('hypermedia.manifold.loft')})", flush=True)
    stamp = datetime.now(timezone.utc).strftime("%Y%m%d-%H%M%S-%f")
    run_dir = RUNS / f"tr03-{slug}-{stamp}"
    run_dir.mkdir(parents=True, exist_ok=False)
    export_dir = run_dir / "export"
    hmc = run_dir / f"{slug}.hmc"
    run_cmd([
        str(SYNTH), "produce", "--profile", "files", "--quality-profile", "production16",
        "--source", str(vibe_path),
        "--input", "actuation.vibe", "vibe", str(root / "source" / "actuation.vibe"),
        "--out", str(hmc), "--export-dir", str(export_dir),
    ], timeout=1200)
    dist = root / "dist"
    if dist.exists():
        shutil.rmtree(dist)
    dist.mkdir(parents=True)
    for path in export_dir.rglob("*"):
        if path.is_file():
            target = dist / path.relative_to(export_dir)
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(path, target)
    if hmc.is_file():
        shutil.copy2(hmc, dist / f"{slug}.hmc")
    for source_name, out_name in (("index.n3", "index.q42"), ("artefact.n3", "artefact.q42")):
        out = run_dir / out_name
        run_cmd([str(SYNTH), "compile", "--source", str(root / "ontology" / source_name), "--out", str(out), "--format", "n3"], timeout=180)
        shutil.copy2(out, dist / out_name)
    preview_dir = run_dir / "preview"
    run_cmd(kit.multimaterial_preview_argv(root, slug, preview_dir, SYNTH), timeout=420)
    previews = root / "previews"
    previews.mkdir(parents=True, exist_ok=True)
    for name in ("front-view-assumed.png", "side-view-assumed.png", "three-quarter-view-assumed.png", "review-receipt.json"):
        src = preview_dir / name
        if not src.is_file():
            raise FileNotFoundError(src)
        shutil.copy2(src, previews / name)
    for name in ("turnaround.png", "blueprint.svg"):
        src = dist / name
        if src.is_file():
            shutil.copy2(src, previews / name)
    print(f"installed {root}", flush=True)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="TR-03 sculpted XC70 and A4 Avant")
    parser.add_argument("--only", default="", help="Comma-separated slugs")
    parser.add_argument("--sources-only", action="store_true")
    args = parser.parse_args(argv)
    selected = {item.strip() for item in args.only.split(",") if item.strip()}
    specs = [volvo_spec(), audi_spec()]
    if selected:
        specs = [spec for spec in specs if spec["slug"] in selected]
        if len(specs) != len(selected):
            print("unknown slug")
            return 1
    if not args.sources_only and not SYNTH.is_file():
        print(f"missing {SYNTH}")
        return 1
    for spec in specs:
        print(f"== {spec['slug']}", flush=True)
        if args.sources_only:
            path = POIESIS / spec["slug"] / "source" / f"{spec['slug']}.vibe"
            text = render_vibe(spec)
            path.write_text(text, encoding="utf-8")
            print(f"wrote {path} lofts={text.count('hypermedia.manifold.loft')}")
        else:
            produce_one(spec)
    return 0


if __name__ == "__main__":
    sys.exit(main())
