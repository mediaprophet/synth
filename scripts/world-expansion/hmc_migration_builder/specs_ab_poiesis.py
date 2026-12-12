#!/usr/bin/env python3
"""Builders for the 16 unbuilt poiesis Priority A & B HMC v2 repositories.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
"""
from __future__ import annotations

import math
import re
import shutil
import sys
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
WORLD_EXP = HERE.parent
if str(WORLD_EXP) not in sys.path:
    sys.path.insert(0, str(WORLD_EXP))

import organic_loft_kit as kit  # noqa: E402
import verify_expansion_repos as verifier  # noqa: E402
from hmc_migration_builder import common, vibe_lifter  # noqa: E402


def _build_lifted_dxf_repo(
    *,
    slug: str,
    title: str,
    vibe_rel: str,
    asset_class: str,
    work_packet: str,
    tint: tuple[float, float, float],
    roughness: float,
    metallic: float,
    mass_kg: float,
    seed: int,
    joints: list[tuple[str, int | None, tuple[float, float, float, float], int, float, float]],
    clips: list[str],
    affordances: list[tuple[str, str]],
    freqs: tuple[float, float],
    extra_n3: str = "",
) -> dict[str, Any]:
    root = common.POI_ROOT / slug
    ready = common.already_strict_ready(root, slug, "poiesis")
    if ready:
        return ready
    staged_vibe = common.resolve_staged_path(root, "poiesis", slug, vibe_rel)
    header_vibe, aabb_min, aabb_max = vibe_lifter.lift_dxf_layered_vibe(
        staged_vibe, title=title, domain="poiesis", center_xz=True
    )
    common.write_standard_repo_metadata(
        root,
        slug=slug,
        domain="poiesis",
        title=title,
        asset_class=asset_class,
        work_packet=work_packet,
        mass_kg=mass_kg,
        joint_count=len(joints),
        aabb_min=aabb_min,
        aabb_max=aabb_max,
        extra_n3_triples=extra_n3,
    )
    tail = common.sealing_tail_vibe(
        slug=slug,
        domain="poiesis",
        tint=tint,
        roughness=roughness,
        metallic=metallic,
        mass_kg=mass_kg,
        seed=seed,
        aabb_min=aabb_min,
        aabb_max=aabb_max,
        joints=joints,
        clips=clips,
        affordances=affordances,
        acoustic_freqs=freqs,
        impostor_mesh_var="lod1_mesh",
    )
    (root / "source" / f"{slug}.vibe").write_text(header_vibe + tail, encoding="utf-8")
    return common.produce_compile_preview_and_verify(root, slug=slug, domain="poiesis")


def _build_glb_layers_repo(
    *,
    slug: str,
    title: str,
    glb_specs: list[tuple[str, str, tuple[float, float, float], float, float, str]],
    aabb_min: tuple[float, float, float],
    aabb_max: tuple[float, float, float],
    tint: tuple[float, float, float],
    mass_kg: float,
    seed: int,
    joints: list[tuple[str, int | None, tuple[float, float, float, float], int, float, float]],
    clips: list[str],
    affordances: list[tuple[str, str]],
    freqs: tuple[float, float],
) -> dict[str, Any]:
    root = common.POI_ROOT / slug
    ready = common.already_strict_ready(root, slug, "poiesis")
    if ready:
        return ready
    inputs_dir = root / "source" / "inputs"
    inputs_dir.mkdir(parents=True, exist_ok=True)
    extra_inputs: list[tuple[str, str, Path]] = []

    lines = [
        f"// {title} — Multi-Material Imported & Sealed HMC v2 Assembly",
        'requires [capability("capability.invoke")];',
        "",
    ]
    part_defs = []
    preserved: dict[str, bytes] = {}
    root_key = None
    for key, staged_rel, col, rough, met, sem in glb_specs:
        src_glb = common.resolve_staged_path(root, "poiesis", slug, staged_rel)
        dst_glb = inputs_dir / src_glb.name
        if src_glb.is_file() and src_glb.resolve() != dst_glb.resolve():
            shutil.copy2(src_glb, dst_glb)
        extra_inputs.append((dst_glb.name, "glb", dst_glb))
        conv_dir = common.MIGRATION_ROOT / "converted-10d-v2" / slug / key
        if not conv_dir.is_dir() and key == "helix_strand_gold":
            conv_dir = common.MIGRATION_ROOT / "converted-10d-v2" / slug / "helix-gold"
        if conv_dir.is_dir():
            for f in conv_dir.glob("*-archetype.10d"):
                preserved[f"variants/{key}-archetype.10d"] = f.read_bytes()
            for f in conv_dir.glob("*.q42"):
                preserved[f"variants/{key}-license.q42"] = f.read_bytes()
        var = f"m_{key}"
        lines.append(
            f'let {var}_raw = capability.invoke("hypermedia.manifold.import_mesh", {{input:"{dst_glb.name}",format:"glb"}});'
        )
        if slug == "field-observatory-dome" and key in ("patinated_bronze_dome", "receiver_ceramic_aperture"):
            lines.append(
                f'let {var} = capability.invoke("hypermedia.manifold.simplify", {{mesh:{var}_raw,mode:"decimate",target_triangles:5200,max_error:0.004,attribute_policy:"discard"}});'
            )
        else:
            lines.append(f"let {var} = {var}_raw;")
        p_str = "" if root_key is None else f'parent:"{root_key}",'
        if root_key is None:
            root_key = key
        part_defs.append(
            f'{{key:"{key}",{p_str}mesh:{var},semantic_id:"{sem}#{key}",'
            f"color:[{col[0]:.3f},{col[1]:.3f},{col[2]:.3f},1.000],roughness:{rough:.2f},metallic:{met:.2f},shading:\"smooth\"}}"
        )

    lines.append(
        f'let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {{title:"{title}",attribute_policy:"discard",parts:[{",".join(part_defs)}]}});'
    )
    common.write_standard_repo_metadata(
        root,
        slug=slug,
        domain="poiesis",
        title=title,
        asset_class="prop_structure",
        work_packet="POIESIS-SCULPTURE-V2",
        mass_kg=mass_kg,
        joint_count=len(joints),
        aabb_min=aabb_min,
        aabb_max=aabb_max,
    )
    tail = common.sealing_tail_vibe(
        slug=slug,
        domain="poiesis",
        tint=tint,
        roughness=0.38,
        metallic=0.45,
        mass_kg=mass_kg,
        seed=seed,
        aabb_min=aabb_min,
        aabb_max=aabb_max,
        joints=joints,
        clips=clips,
        affordances=affordances,
        acoustic_freqs=freqs,
        impostor_mesh_var="lod1_mesh",
    )
    (root / "source" / f"{slug}.vibe").write_text("\n".join(lines) + "\n" + tail, encoding="utf-8")
    return common.produce_compile_preview_and_verify(
        root, slug=slug, domain="poiesis", extra_inputs=extra_inputs, preserved_dist_files=preserved
    )


def build_community_grounds_kit() -> dict[str, Any]:
    slug = "community-grounds-kit"
    title = "Cooperative Community Grounds & Microgrid Hall Kit"
    root = common.POI_ROOT / slug
    ready = common.already_strict_ready(root, slug, "poiesis")
    if ready:
        return ready
    preserved: dict[str, bytes] = {}
    if (root / "dist").is_dir():
        for q in (root / "dist").glob("community-grounds-kit-*.q42"):
            preserved[q.name] = q.read_bytes()
    imp_realm = common.resolve_staged_path(root, "poiesis", slug, "webizen-world-import/civics-au/community-grounds-realm.q42")
    if imp_realm.is_file():
        preserved["community-grounds-realm.q42"] = imp_realm.read_bytes()

    hall_vibe = common.resolve_staged_path(root, "poiesis", slug, "webizen-world-import/cotter-drive/synth-v2-vibes/community-grounds-hall.vibe")
    raw = hall_vibe.read_text(encoding="utf-8")
    cut = raw.find("let mut asset")
    header = raw[:cut] if cut > 0 else raw

    aabb_min = (-8.5, 0.0, -6.5)
    aabb_max = (8.5, 5.2, 6.5)
    joints = [
        ("hall_foundation", None, (0.02, 0.02, -0.02, 0.02), 0, 4.0, 4200.0),
        ("entry_doors", 0, (0.05, 0.05, -1.57, 1.57), 1, 1.2, 85.0),
        ("solar_roof_array", 0, (0.35, 0.05, -0.1, 0.1), 1, 3.0, 240.0),
        ("rainwater_tank_valve", 0, (0.05, 0.05, -3.14, 3.14), 1, 0.4, 18.0),
    ]
    common.write_standard_repo_metadata(
        root,
        slug=slug,
        domain="poiesis",
        title=title,
        asset_class="prop_structure",
        work_packet="CIVICS-GROUNDS-V2",
        mass_kg=4543.0,
        joint_count=len(joints),
        aabb_min=aabb_min,
        aabb_max=aabb_max,
    )
    tail = common.sealing_tail_vibe(
        slug=slug,
        domain="poiesis",
        tint=(0.64, 0.56, 0.44),
        roughness=0.58,
        metallic=0.22,
        mass_kg=4543.0,
        seed=20261203,
        aabb_min=aabb_min,
        aabb_max=aabb_max,
        joints=joints,
        clips=["rest_alert", "open_community_hall", "microgrid_load_balance"],
        affordances=[("enter_community_hall", "civics_gathering"), ("inspect_planting_bed", "cooperative_stewardship")],
        acoustic_freqs=(196.0, 392.0),
    )
    (root / "source" / f"{slug}.vibe").write_text(header + "\n" + tail, encoding="utf-8")
    return common.produce_compile_preview_and_verify(
        root, slug=slug, domain="poiesis", preserved_dist_files=preserved
    )


def build_cotter_dome_tent() -> dict[str, Any]:
    slug = "cotter-dome-field-tent"
    title = "Cotter Geodesic Grey & Safety-Orange Dome Field Tent"
    root = common.POI_ROOT / slug
    ready = common.already_strict_ready(root, slug, "poiesis")
    if ready:
        return ready
    em = kit.OrganicEmitter(slug, title)
    tub = kit.loft_sections(
        [((0.0, 0.01, -1.05), 0.07, 1.18), ((0.0, 0.08, 0.0), 0.08, 1.20), ((0.0, 0.01, 1.05), 0.07, 1.18)],
        k=20,
        kind="superellipse",
        exponent=3.2,
    )
    for r in tub:
        for p in r:
            p[1] = round(max(0.0, p[1]), 5)
    em.add_sections(kit.LoftPart("tub_floor", tub, "made:TentGroundsheet#tub", (0.15, 0.16, 0.17), 0.74, 0.02))

    fly = kit.loft_sections(
        [
            ((0.0, 0.12, -1.04), 0.12, 1.18),
            ((0.0, 0.56, -0.58), 0.54, 1.06),
            ((0.0, 0.72, 0.0), 0.68, 1.12),
            ((0.0, 0.56, 0.58), 0.54, 1.06),
            ((0.0, 0.12, 1.04), 0.12, 1.18),
        ],
        k=20,
        kind="superellipse",
        exponent=2.6,
    )
    for r in fly:
        for p in r:
            p[1] = round(max(0.0, p[1]), 5)
    em.add_sections(kit.LoftPart("rainfly_shell", fly, "made:TentRainfly#fly", (0.64, 0.66, 0.68), 0.58, 0.04, parent="tub_floor"))

    for idx, sgn in enumerate((-1.0, 1.0)):
        arch_pts = [
            (-1.12, 0.08, -sgn * 0.96),
            (-0.56, 1.02, -sgn * 0.48),
            (0.0, 1.38, 0.0),
            (0.56, 1.02, sgn * 0.48),
            (1.12, 0.08, sgn * 0.96),
        ]
        rib = kit.tube_sections(arch_pts, 0.028, 0.028, k=16)
        em.add_sections(
            kit.LoftPart(f"orange_pole_rib_{idx}", rib, f"made:FibreglassPoleArch#rib_{idx}", (0.94, 0.36, 0.06), 0.46, 0.08, parent="rainfly_shell")
        )

    brow = kit.tube_sections([(-0.68, 0.14, 1.04), (0.0, 0.96, 1.16), (0.68, 0.14, 1.04)], 0.028, 0.028, k=16)
    em.add_sections(kit.LoftPart("vestibule_brow", brow, "made:VestibuleArch#brow", (0.94, 0.36, 0.06), 0.46, 0.08, parent="rainfly_shell"))

    aabb_min = (-1.24, 0.0, -1.12)
    aabb_max = (1.24, 1.42, 1.18)
    joints = [
        ("tent_tub_base", None, (0.03, 0.03, -0.03, 0.03), 0, 1.2, 4.2),
        ("pole_crown_flex", 0, (0.14, 0.14, -0.10, 0.10), 1, 1.3, 1.8),
        ("vestibule_flap", 0, (0.45, 0.15, -1.20, 0.10), 1, 0.8, 0.6),
    ]
    common.write_standard_repo_metadata(
        root,
        slug=slug,
        domain="poiesis",
        title=title,
        asset_class="prop_structure",
        work_packet="COTTER-CAMP-V2",
        mass_kg=6.6,
        joint_count=len(joints),
        aabb_min=aabb_min,
        aabb_max=aabb_max,
    )
    vibe_src = em.source() + common.sealing_tail_vibe(
        slug=slug,
        domain="poiesis",
        tint=(0.64, 0.66, 0.68),
        roughness=0.58,
        metallic=0.04,
        mass_kg=6.6,
        seed=20200105,
        aabb_min=aabb_min,
        aabb_max=aabb_max,
        joints=joints,
        clips=["rest_alert", "breeze_rainfly_billow", "unzip_vestibule_entry"],
        affordances=[("unzip_vestibule", "field_camp_shelter"), ("stake_guy_ropes", "wind_anchoring")],
        acoustic_freqs=(210.0, 460.0),
    )
    (root / "source" / f"{slug}.vibe").write_text(vibe_src, encoding="utf-8")
    return common.produce_compile_preview_and_verify(root, slug=slug, domain="poiesis")


def build_cotter_bbq_shelter() -> dict[str, Any]:
    slug = "cotter-camp-bbq-shelter"
    title = "Cotter Reserve Galvanised Skillion BBQ & Picnic Shelter"
    root = common.POI_ROOT / slug
    ready = common.already_strict_ready(root, slug, "poiesis")
    if ready:
        return ready
    em = kit.OrganicEmitter(slug, title)

    slab = kit.loft_sections(
        [((0.0, 0.06, -1.60), 0.06, 2.10), ((0.0, 0.06, 0.0), 0.06, 2.10), ((0.0, 0.06, 1.60), 0.06, 2.10)],
        k=20,
        kind="superellipse",
        exponent=3.6,
    )
    for r in slab:
        for p in r:
            p[1] = round(max(0.0, p[1]), 5)
    em.add_sections(kit.LoftPart("concrete_slab", slab, "made:ConcretePlinth#slab", (0.54, 0.52, 0.49), 0.88, 0.02))

    for key, px, pz, py in (("post_nw", -1.85, -1.35, 2.60), ("post_ne", 1.85, -1.35, 2.60), ("post_sw", -1.85, 1.35, 2.22), ("post_se", 1.85, 1.35, 2.22)):
        post = kit.tube_sections([(px, 0.08, pz), (px, py * 0.5, pz), (px, py, pz)], 0.065, 0.065, k=16)
        em.add_sections(kit.LoftPart(key, post, f"made:GalvanisedPost#{key}", (0.62, 0.65, 0.67), 0.38, 0.78, parent="concrete_slab"))

    roof = kit.loft_sections(
        [((0.0, 2.68, -1.72), 0.05, 2.22), ((0.0, 2.46, 0.0), 0.05, 2.22), ((0.0, 2.24, 1.72), 0.05, 2.22)],
        k=20,
        kind="superellipse",
        exponent=3.6,
    )
    em.add_sections(kit.LoftPart("skillion_roof", roof, "made:SkillionRoof#roof", (0.56, 0.59, 0.62), 0.36, 0.74, parent="concrete_slab"))

    bbq = kit.loft_sections(
        [((-1.20, 0.48, -0.58), 0.42, 0.46), ((-1.20, 0.48, 0.0), 0.44, 0.46), ((-1.20, 0.48, 0.58), 0.42, 0.46)],
        k=20,
        kind="superellipse",
        exponent=3.4,
    )
    em.add_sections(kit.LoftPart("stainless_bbq_unit", bbq, "made:ParkElectricBbq#unit", (0.76, 0.78, 0.80), 0.24, 0.86, parent="concrete_slab"))

    table = kit.loft_sections(
        [((0.85, 0.76, -0.82), 0.04, 0.52), ((0.85, 0.76, 0.0), 0.04, 0.52), ((0.85, 0.76, 0.82), 0.04, 0.52)],
        k=20,
        kind="superellipse",
        exponent=3.4,
    )
    em.add_sections(kit.LoftPart("picnic_table", table, "made:TimberPicnicTable#table", (0.48, 0.31, 0.18), 0.72, 0.02, parent="concrete_slab"))
    for bi, bx in enumerate((0.22, 1.48)):
        leg = kit.tube_sections([(bx, 0.08, 0.0), (bx, 0.45, 0.0), (bx, 0.76, 0.0)], 0.05, 0.05, k=16)
        em.add_sections(kit.LoftPart(f"table_pedestal_{bi}", leg, f"made:TableFrame#p_{bi}", (0.24, 0.25, 0.27), 0.48, 0.68, parent="concrete_slab"))

    aabb_min = (-2.24, 0.0, -1.74)
    aabb_max = (2.24, 2.75, 1.74)
    joints = [
        ("shelter_slab", None, (0.02, 0.02, -0.02, 0.02), 0, 2.2, 2400.0),
        ("bbq_ignition_timer", 0, (0.05, 0.05, -3.14, 3.14), 1, 0.2, 35.0),
        ("roof_thermal_flex", 0, (0.03, 0.03, -0.03, 0.03), 1, 2.4, 380.0),
    ]
    common.write_standard_repo_metadata(
        root,
        slug=slug,
        domain="poiesis",
        title=title,
        asset_class="prop_structure",
        work_packet="COTTER-CAMP-V2",
        mass_kg=2815.0,
        joint_count=len(joints),
        aabb_min=aabb_min,
        aabb_max=aabb_max,
    )
    vibe_src = em.source() + common.sealing_tail_vibe(
        slug=slug,
        domain="poiesis",
        tint=(0.56, 0.59, 0.62),
        roughness=0.44,
        metallic=0.58,
        mass_kg=2815.0,
        seed=20200106,
        aabb_min=aabb_min,
        aabb_max=aabb_max,
        joints=joints,
        clips=["rest_alert", "hotplate_thermal_cycle"],
        affordances=[("gather_picnic_table", "public_park_gathering"), ("activate_park_bbq", "public_amenity_use")],
        acoustic_freqs=(160.0, 340.0),
    )
    (root / "source" / f"{slug}.vibe").write_text(vibe_src, encoding="utf-8")
    return common.produce_compile_preview_and_verify(root, slug=slug, domain="poiesis")


def build_field_studio_explorer_kit() -> dict[str, Any]:
    slug = "field-studio-explorer-kit"
    title = "Field Studio Geodesy, Spectral Radiometer & GNSS Explorer Kit"
    root = common.POI_ROOT / slug
    ready = common.already_strict_ready(root, slug, "poiesis")
    if ready:
        return ready
    em = kit.OrganicEmitter(slug, title)

    case_shell = kit.loft_sections(
        [((-0.42, 0.11, -0.26), 0.11, 0.28), ((-0.42, 0.11, 0.0), 0.11, 0.28), ((-0.42, 0.11, 0.26), 0.11, 0.28)],
        k=18,
        kind="superellipse",
        exponent=3.2,
    )
    for r in case_shell:
        for p in r:
            p[1] = round(max(0.0, p[1]), 5)
    em.add_sections(kit.LoftPart("rugged_field_case", case_shell, "made:InstrumentCase#case", (0.86, 0.42, 0.08), 0.46, 0.06))

    hub_pos = (0.18, 1.18, 0.0)
    hub = kit.loft_sections(
        [((0.18, 1.12, -0.09), 0.06, 0.09), ((0.18, 1.18, 0.0), 0.07, 0.10), ((0.18, 1.12, 0.09), 0.06, 0.09)],
        k=18,
    )
    em.add_sections(kit.LoftPart("tripod_apex_hub", hub, "made:SurveyTripodHub#hub", (0.18, 0.19, 0.21), 0.38, 0.72))

    for li in range(3):
        ang = 2.0 * math.pi * li / 3.0
        fx = 0.18 + 0.54 * math.cos(ang)
        fz = 0.54 * math.sin(ang)
        leg = kit.tube_sections([(fx, 0.0, fz), (0.18 + 0.28 * math.cos(ang), 0.60, 0.28 * math.sin(ang)), hub_pos], 0.020, 0.026, k=16)
        for r in leg:
            for p in r:
                p[1] = round(max(0.0, p[1]), 5)
        em.add_sections(kit.LoftPart(f"tripod_leg_{li}", leg, f"made:TripodLeg#leg_{li}", (0.72, 0.74, 0.77), 0.30, 0.84, parent="tripod_apex_hub"))

    mast = kit.tube_sections([(0.18, 1.18, 0.0), (0.18, 1.48, 0.0), (0.18, 1.72, 0.0)], 0.022, 0.018, k=16)
    em.add_sections(kit.LoftPart("gnss_mast", mast, "made:GnssRoverMast#mast", (0.20, 0.22, 0.24), 0.36, 0.76, parent="tripod_apex_hub"))
    dome = kit.loft_sections(
        [((0.18, 1.70, -0.10), 0.04, 0.10), ((0.18, 1.75, 0.0), 0.06, 0.11), ((0.18, 1.70, 0.10), 0.04, 0.10)],
        k=18,
    )
    em.add_sections(kit.LoftPart("gnss_radome", dome, "made:GnssChokeRingRadome#radome", (0.93, 0.94, 0.95), 0.32, 0.06, parent="gnss_mast"))

    aabb_min = (-0.72, 0.0, -0.56)
    aabb_max = (0.74, 1.82, 0.56)
    joints = [
        ("tripod_hub", None, (0.05, 0.05, -3.14, 3.14), 0, 0.6, 4.5),
        ("pan_tilt_head", 0, (0.65, 0.65, -3.14, 3.14), 1, 0.3, 2.2),
        ("gnss_rover_mast", 1, (0.10, 0.10, -3.14, 3.14), 1, 0.55, 1.4),
        ("field_case_lid", 0, (0.85, 0.05, -1.65, 0.05), 1, 0.5, 3.8),
    ]
    common.write_standard_repo_metadata(
        root,
        slug=slug,
        domain="poiesis",
        title=title,
        asset_class="prop_structure",
        work_packet="FIELD-STUDIO-KIT-V2",
        mass_kg=11.9,
        joint_count=len(joints),
        aabb_min=aabb_min,
        aabb_max=aabb_max,
    )
    vibe_src = em.source() + common.sealing_tail_vibe(
        slug=slug,
        domain="poiesis",
        tint=(0.74, 0.58, 0.28),
        roughness=0.38,
        metallic=0.46,
        mass_kg=11.9,
        seed=20260801,
        aabb_min=aabb_min,
        aabb_max=aabb_max,
        joints=joints,
        clips=["rest_alert", "azimuth_horizon_scan", "deploy_field_case"],
        affordances=[("record_field_observation", "bitemporal_field_journal"), ("calibrate_wgs84_anchor", "ocs_local_enu_survey")],
        acoustic_freqs=(440.0, 880.0),
    )
    (root / "source" / f"{slug}.vibe").write_text(vibe_src, encoding="utf-8")
    return common.produce_compile_preview_and_verify(root, slug=slug, domain="poiesis")


def build_eva_orbital_flight_suit() -> dict[str, Any]:
    slug = "eva-orbital-flight-suit"
    title = "Articulated Orbital EVA Pressure Garment & Life-Support Suit"
    root = common.POI_ROOT / slug
    ready = common.already_strict_ready(root, slug, "poiesis")
    if ready:
        return ready
    em = kit.OrganicEmitter(slug, title)
    suit_white = (0.93, 0.94, 0.95)
    joint_grey = (0.36, 0.38, 0.42)
    gold_visor = (0.86, 0.66, 0.18)
    plss_grey = (0.76, 0.78, 0.81)

    torso = kit.tube_sections([(0.0, 0.86, 0.0), (0.0, 1.14, 0.02), (0.0, 1.44, 0.0)], 0.20, 0.23, k=20)
    em.add_sections(kit.LoftPart("hard_upper_torso", torso, "made:EvaHardUpperTorso#hut", suit_white, 0.42, 0.08))

    helmet = kit.tube_sections([(0.0, 1.43, 0.0), (0.0, 1.58, 0.01), (0.0, 1.74, 0.0)], 0.15, 0.13, k=20, bulge=0.05)
    em.add_sections(kit.LoftPart("pressure_helmet", helmet, "made:EvaHelmet#shell", suit_white, 0.28, 0.12, parent="hard_upper_torso"))

    visor = kit.loft_sections(
        [((0.0, 1.52, 0.08), 0.08, 0.12), ((0.0, 1.60, 0.13), 0.10, 0.13), ((0.0, 1.68, 0.09), 0.07, 0.11)],
        k=18,
    )
    em.add_sections(kit.LoftPart("gold_sun_visor", visor, "made:EvaOpticalVisor#gold", gold_visor, 0.10, 0.92, parent="pressure_helmet"))

    plss = kit.loft_sections(
        [((0.0, 0.96, -0.22), 0.22, 0.19), ((0.0, 1.24, -0.24), 0.25, 0.20), ((0.0, 1.48, -0.21), 0.20, 0.18)],
        k=18,
        kind="superellipse",
        exponent=3.0,
    )
    em.add_sections(kit.LoftPart("plss_life_support", plss, "made:EvaLifeSupportPack#plss", plss_grey, 0.38, 0.34, parent="hard_upper_torso"))

    for side, sx in (("l", -1.0), ("r", 1.0)):
        arm = kit.tube_sections([(sx * 0.24, 1.38, 0.0), (sx * 0.36, 1.12, 0.06), (sx * 0.38, 0.84, 0.14)], 0.085, 0.065, k=16)
        em.add_sections(kit.LoftPart(f"arm_{side}", arm, f"made:EvaArmAssembly#{side}", suit_white, 0.46, 0.08, parent="hard_upper_torso"))
        leg = kit.tube_sections([(sx * 0.12, 0.88, 0.0), (sx * 0.13, 0.46, 0.03), (sx * 0.13, 0.06, 0.0)], 0.105, 0.082, k=16)
        em.add_sections(kit.LoftPart(f"leg_{side}", leg, f"made:EvaLegAssembly#{side}", suit_white, 0.48, 0.08, parent="hard_upper_torso"))
        boot = kit.loft_sections(
            [((sx * 0.13, 0.04, -0.09), 0.04, 0.08), ((sx * 0.13, 0.05, 0.04), 0.05, 0.085), ((sx * 0.13, 0.035, 0.16), 0.035, 0.075)],
            k=16,
            kind="superellipse",
            exponent=2.8,
        )
        for r in boot:
            for p in r:
                p[1] = round(max(0.0, p[1]), 5)
        em.add_sections(kit.LoftPart(f"boot_{side}", boot, f"made:EvaBoot#{side}", joint_grey, 0.58, 0.24, parent=f"leg_{side}"))

    aabb_min = (-0.46, 0.0, -0.38)
    aabb_max = (0.46, 1.78, 0.24)
    joints = [
        ("waist_bearing", None, (0.35, 0.35, -0.65, 0.65), 0, 0.28, 32.0),
        ("hut_thorax", 0, (0.25, 0.25, -0.45, 0.45), 1, 0.34, 28.0),
        ("helmet_ring", 1, (0.35, 0.35, -0.75, 0.75), 1, 0.24, 6.5),
        ("shoulder_l", 1, (0.95, 0.95, -1.20, 1.20), 1, 0.28, 6.0),
        ("shoulder_r", 1, (0.95, 0.95, -1.20, 1.20), 1, 0.28, 6.0),
        ("elbow_l", 3, (0.85, 0.20, -1.40, 0.10), 1, 0.26, 4.0),
        ("elbow_r", 4, (0.85, 0.20, -1.40, 0.10), 1, 0.26, 4.0),
        ("hip_l", 0, (0.75, 0.45, -0.85, 0.85), 1, 0.42, 11.0),
        ("hip_r", 0, (0.75, 0.45, -0.85, 0.85), 1, 0.42, 11.0),
        ("knee_l", 7, (0.95, 0.15, -0.10, 1.45), 1, 0.40, 8.0),
        ("knee_r", 8, (0.95, 0.15, -0.10, 1.45), 1, 0.40, 8.0),
    ]
    common.write_standard_repo_metadata(
        root,
        slug=slug,
        domain="poiesis",
        title=title,
        asset_class="vehicle",
        work_packet="SPACE-EVA-V2",
        mass_kg=124.5,
        joint_count=len(joints),
        aabb_min=aabb_min,
        aabb_max=aabb_max,
    )
    vibe_src = em.source() + common.sealing_tail_vibe(
        slug=slug,
        domain="poiesis",
        tint=suit_white,
        roughness=0.38,
        metallic=0.18,
        mass_kg=124.5,
        seed=20260914,
        aabb_min=aabb_min,
        aabb_max=aabb_max,
        joints=joints,
        clips=["rest_alert", "zero_g_tether_float", "seated_star_taxi_pilot", "visor_sun_shield"],
        affordances=[("board_orbital_craft", "heliosphere_navigation"), ("telemetry_plss_check", "life_support_status")],
        acoustic_freqs=(256.0, 512.0),
    )
    (root / "source" / f"{slug}.vibe").write_text(vibe_src, encoding="utf-8")
    return common.produce_compile_preview_and_verify(root, slug=slug, domain="poiesis")


def build_civics_counterfactual_scenarios() -> dict[str, Any]:
    slug = "civics-au-counterfactual-scenarios"
    title = "People-Led Civics.au Deliberative Counterfactual Scenario Table"
    root = common.POI_ROOT / slug
    ready = common.already_strict_ready(root, slug, "poiesis")
    if ready:
        return ready
    preserved: dict[str, bytes] = {}
    imp_q42 = common.resolve_staged_path(root, "poiesis", slug, "webizen-world-import/civics-au/civics-au-counterfactual.q42")
    if imp_q42.is_file():
        preserved["civics-au-counterfactual.q42"] = imp_q42.read_bytes()

    pts_base = "[[0.002,0.000],[0.950,0.000],[0.950,0.120],[0.380,0.160],[0.340,0.740],[1.250,0.780],[1.250,0.860],[0.002,0.860]]"
    ring_1 = kit.torus_sections((0.0, 1.18, 0.0), (0.0, 1.0, 0.15), 0.72, 0.026, major_k=20, minor_k=12)
    ring_2 = kit.torus_sections((0.0, 1.34, 0.0), (0.18, 1.0, 0.0), 0.48, 0.022, major_k=20, minor_k=12)

    lines = [
        f"// {title} — Counterfactual Scenario Deliberation Instrument",
        'requires [capability("capability.invoke")];',
        f'let m_table = capability.invoke("hypermedia.manifold.revolve", {{points:{pts_base},segments:64,interpolation:"linear",caps:true}});',
        f'let m_ring_outer = capability.invoke("hypermedia.manifold.loft", {{sections:{kit.fmt(ring_1)},interpolation:"cubic",samples:2,caps:true}});',
        f'let m_ring_inner = capability.invoke("hypermedia.manifold.loft", {{sections:{kit.fmt(ring_2)},interpolation:"cubic",samples:2,caps:true}});',
        f'let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {{title:"{title}",parts:['
        '{key:"deliberation_table",mesh:m_table,semantic_id:"made:CivicsDeliberationTable#table",color:[0.480,0.320,0.190,1.000],roughness:0.56,metallic:0.06,shading:"smooth"},'
        '{key:"scenario_ring_outer",parent:"deliberation_table",mesh:m_ring_outer,semantic_id:"made:CounterfactualScenarioRing#outer",color:[0.240,0.620,0.680,1.000],roughness:0.22,metallic:0.64,shading:"smooth"},'
        '{key:"scenario_ring_inner",parent:"deliberation_table",mesh:m_ring_inner,semantic_id:"made:CounterfactualScenarioRing#inner",color:[0.820,0.620,0.220,1.000],roughness:0.22,metallic:0.74,shading:"smooth"}'
        "]});",
    ]
    aabb_min = (-1.26, 0.0, -1.26)
    aabb_max = (1.26, 1.52, 1.26)
    joints = [
        ("table_plinth", None, (0.02, 0.02, -0.02, 0.02), 0, 0.86, 185.0),
        ("scenario_gimbal_outer", 0, (0.35, 0.35, -3.14, 3.14), 1, 0.72, 12.0),
        ("scenario_gimbal_inner", 1, (0.45, 0.45, -3.14, 3.14), 1, 0.48, 8.0),
    ]
    common.write_standard_repo_metadata(
        root,
        slug=slug,
        domain="poiesis",
        title=title,
        asset_class="prop_structure",
        work_packet="CIVICS-AU-COUNTERFACTUAL",
        mass_kg=205.0,
        joint_count=len(joints),
        aabb_min=aabb_min,
        aabb_max=aabb_max,
        epistemic_class="Counterfactual",
    )
    tail = common.sealing_tail_vibe(
        slug=slug,
        domain="poiesis",
        tint=(0.48, 0.44, 0.36),
        roughness=0.42,
        metallic=0.35,
        mass_kg=205.0,
        seed=20261026,
        aabb_min=aabb_min,
        aabb_max=aabb_max,
        joints=joints,
        clips=["rest_alert", "compare_counterfactual_branches", "steward_consensus_spin"],
        affordances=[("compare_civics_scenario", "counterfactual_policy_evaluation"), ("inspect_evidence_ledger", "permissive_commons_charter")],
        acoustic_freqs=(288.0, 576.0),
    )
    (root / "source" / f"{slug}.vibe").write_text("\n".join(lines) + "\n" + tail, encoding="utf-8")
    return common.produce_compile_preview_and_verify(
        root, slug=slug, domain="poiesis", preserved_dist_files=preserved
    )


def build_civil_corridor_base_tiles() -> dict[str, Any]:
    slug = "civil-corridor-base-tiles"
    title = "Civil Corridor 30 cm Modular Kerb, Carriageway & Drain Tiles"
    root = common.POI_ROOT / slug
    ready = common.already_strict_ready(root, slug, "poiesis")
    if ready:
        return ready
    imp = common.resolve_staged_path(root, "poiesis", slug, "webizen-world-import")
    preserved: dict[str, bytes] = {}
    if imp.is_dir():
        for d10 in sorted(imp.rglob("*.10d")):
            info = verifier.parse_10d(d10)
            if info["valid_magic"] and info["has_holo_0x0306"] and not d10.name.endswith("-pbr.10d"):
                preserved[f"tiles/{d10.name}"] = d10.read_bytes()

    em = kit.OrganicEmitter(slug, title)
    tiles = [
        ("crowned_carriageway", (-0.45, -0.45), 0.12, (0.22, 0.23, 0.25), None),
        ("bevelled_kerb", (0.45, -0.45), 0.22, (0.66, 0.65, 0.62), "crowned_carriageway"),
        ("table_drain_swale", (-0.45, 0.45), 0.14, (0.48, 0.46, 0.42), "crowned_carriageway"),
        ("shared_footpath_slab", (0.45, 0.45), 0.18, (0.74, 0.72, 0.68), "crowned_carriageway"),
    ]
    for key, (cx, cz), h, col, parent in tiles:
        secs = kit.loft_sections(
            [
                ((cx, 0.01, cz - 0.42), 0.02, 0.42),
                ((cx, h * 0.55, cz - 0.15), h * 0.45, 0.43),
                ((cx, h * 0.55, cz + 0.15), h * 0.45, 0.43),
                ((cx, 0.01, cz + 0.42), 0.02, 0.42),
            ],
            k=18,
            kind="superellipse",
            exponent=3.6,
        )
        for ring in secs:
            for pt in ring:
                pt[1] = round(max(0.0, pt[1]), 5)
        em.add_sections(kit.LoftPart(key, secs, f"made:CivilCorridorTile#{key}", col, 0.76, 0.05, parent=parent))

    aabb_min = (-0.90, 0.0, -0.90)
    aabb_max = (0.90, 0.26, 0.90)
    joints = [("corridor_tile_datum", None, (0.02, 0.02, -0.02, 0.02), 0, 0.6, 310.0)]
    common.write_standard_repo_metadata(
        root,
        slug=slug,
        domain="poiesis",
        title=title,
        asset_class="prop_structure",
        work_packet="WORLD-GRID-30CM",
        mass_kg=310.0,
        joint_count=1,
        aabb_min=aabb_min,
        aabb_max=aabb_max,
    )
    vibe_src = em.source() + common.sealing_tail_vibe(
        slug=slug,
        domain="poiesis",
        tint=(0.48, 0.48, 0.47),
        roughness=0.76,
        metallic=0.05,
        mass_kg=310.0,
        seed=300301,
        aabb_min=aabb_min,
        aabb_max=aabb_max,
        joints=joints,
        clips=["rest_alert", "wet_pavement_sheen"],
        affordances=[("snap_civil_grid", "world_grid_30cm"), ("wheel_traction_surface", "vehicle_corridor")],
        acoustic_freqs=(170.0, 350.0),
    )
    (root / "source" / f"{slug}.vibe").write_text(vibe_src, encoding="utf-8")
    return common.produce_compile_preview_and_verify(
        root, slug=slug, domain="poiesis", preserved_dist_files=preserved
    )


def build_webizen_loader_emblem() -> dict[str, Any]:
    slug = "webizen-loader-emblem"
    title = "Webizen Human-Centric Sanctuary Kinetic Emblem"
    root = common.POI_ROOT / slug
    ready = common.already_strict_ready(root, slug, "poiesis")
    if ready:
        return ready
    plinth = "[[0.002,0.000],[0.620,0.000],[0.620,0.110],[0.480,0.160],[0.002,0.160]]"
    core = "[[0.002,0.820],[0.180,0.880],[0.240,1.020],[0.180,1.160],[0.002,1.220]]"
    ring_a = kit.torus_sections((0.0, 1.02, 0.0), (0.25, 0.85, 0.35), 0.68, 0.028, major_k=20, minor_k=12)
    ring_b = kit.torus_sections((0.0, 1.02, 0.0), (-0.35, 0.85, 0.25), 0.52, 0.024, major_k=20, minor_k=12)
    strand_1 = kit.tube_sections(
        [(-0.32, 0.22, -0.12), (-0.18, 0.62, 0.20), (0.18, 1.04, 0.16), (0.28, 1.48, -0.14)], 0.030, 0.022, k=16
    )
    strand_2 = kit.tube_sections(
        [(0.32, 0.22, 0.12), (0.18, 0.62, -0.20), (-0.18, 1.04, -0.16), (-0.28, 1.48, 0.14)], 0.030, 0.022, k=16
    )

    lines = [
        f"// {title} — 3D Kinetic Sanctuary Emblem",
        'requires [capability("capability.invoke")];',
        f'let m_plinth = capability.invoke("hypermedia.manifold.revolve", {{points:{plinth},segments:64,interpolation:"linear",caps:true}});',
        f'let m_core = capability.invoke("hypermedia.manifold.revolve", {{points:{core},segments:64,interpolation:"linear",caps:true}});',
        f'let m_ring_a = capability.invoke("hypermedia.manifold.loft", {{sections:{kit.fmt(ring_a)},interpolation:"cubic",samples:2,caps:true}});',
        f'let m_ring_b = capability.invoke("hypermedia.manifold.loft", {{sections:{kit.fmt(ring_b)},interpolation:"cubic",samples:2,caps:true}});',
        f'let m_strand_1 = capability.invoke("hypermedia.manifold.loft", {{sections:{kit.fmt(strand_1)},interpolation:"cubic",samples:2,caps:true}});',
        f'let m_strand_2 = capability.invoke("hypermedia.manifold.loft", {{sections:{kit.fmt(strand_2)},interpolation:"cubic",samples:2,caps:true}});',
        f'let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {{title:"{title}",parts:['
        '{key:"limestone_plinth",mesh:m_plinth,semantic_id:"made:EmblemPlinth#base",color:[0.840,0.810,0.740,1.000],roughness:0.78,metallic:0.03,shading:"smooth"},'
        '{key:"sanctuary_core",parent:"limestone_plinth",mesh:m_core,semantic_id:"made:SanctuaryCore#sphere",color:[0.320,0.620,0.780,1.000],roughness:0.18,metallic:0.42,shading:"smooth"},'
        '{key:"orbital_ring_gold",parent:"limestone_plinth",mesh:m_ring_a,semantic_id:"made:GimbalRing#gold",color:[0.860,0.720,0.340,1.000],roughness:0.20,metallic:0.86,shading:"smooth"},'
        '{key:"orbital_ring_bronze",parent:"limestone_plinth",mesh:m_ring_b,semantic_id:"made:GimbalRing#bronze",color:[0.580,0.420,0.240,1.000],roughness:0.28,metallic:0.82,shading:"smooth"},'
        '{key:"helix_strand_a",parent:"limestone_plinth",mesh:m_strand_1,semantic_id:"made:HelixStrand#a",color:[0.340,0.720,0.640,1.000],roughness:0.26,metallic:0.54,shading:"smooth"},'
        '{key:"helix_strand_b",parent:"limestone_plinth",mesh:m_strand_2,semantic_id:"made:HelixStrand#b",color:[0.790,0.480,0.250,1.000],roughness:0.26,metallic:0.54,shading:"smooth"}'
        "]});",
    ]
    aabb_min = (-0.74, 0.0, -0.74)
    aabb_max = (0.74, 1.72, 0.74)
    joints = [
        ("plinth_anchor", None, (0.02, 0.02, -0.02, 0.02), 0, 0.4, 65.0),
        ("gimbal_outer", 0, (0.55, 0.55, -3.14, 3.14), 1, 0.68, 8.0),
        ("gimbal_inner", 1, (0.55, 0.55, -3.14, 3.14), 1, 0.52, 6.0),
        ("helix_phase", 0, (0.25, 0.25, -3.14, 3.14), 1, 1.25, 9.0),
    ]
    common.write_standard_repo_metadata(
        root,
        slug=slug,
        domain="poiesis",
        title=title,
        asset_class="prop_structure",
        work_packet="WEBIZEN-LOADER-V2",
        mass_kg=88.0,
        joint_count=len(joints),
        aabb_min=aabb_min,
        aabb_max=aabb_max,
    )
    tail = common.sealing_tail_vibe(
        slug=slug,
        domain="poiesis",
        tint=(0.76, 0.66, 0.42),
        roughness=0.28,
        metallic=0.68,
        mass_kg=88.0,
        seed=20260001,
        aabb_min=aabb_min,
        aabb_max=aabb_max,
        joints=joints,
        clips=["rest_alert", "loader_gimbal_precession", "ready_pulse"],
        affordances=[("inspect_emblem", "human_centric_charter"), ("enter_construct", "manifold_portal")],
        acoustic_freqs=(396.0, 528.0),
    )
    (root / "source" / f"{slug}.vibe").write_text("\n".join(lines) + "\n" + tail, encoding="utf-8")
    return common.produce_compile_preview_and_verify(root, slug=slug, domain="poiesis")


def build_all_poiesis_ab() -> list[dict[str, Any]]:
    results = []
    lifted_specs = [
        dict(
            slug="jayco-vintage-windup-camper",
            title="1980s Australian Vintage Pop-Top Wind-Up Camper Trailer",
            vibe_rel="webizen-world-import/campsite/camper/recipes/vintage-windup-camper.vibe",
            asset_class="vehicle",
            work_packet="COTTER-CAMPER-V2",
            tint=(0.88, 0.84, 0.74),
            roughness=0.42,
            metallic=0.24,
            mass_kg=890.0,
            seed=19840101,
            joints=[
                ("trailer_chassis", None, (0.04, 0.04, -0.04, 0.04), 0, 3.4, 480.0),
                ("wheel_left", 0, (0.05, 0.05, -6.28, 6.28), 1, 0.32, 24.0),
                ("wheel_right", 0, (0.05, 0.05, -6.28, 6.28), 1, 0.32, 24.0),
                ("windup_roof_lift", 0, (0.05, 0.05, 0.0, 0.85), 1, 2.8, 165.0),
                ("canvas_gusset_walls", 3, (0.12, 0.12, -0.15, 0.15), 1, 1.1, 45.0),
                ("fold_down_entry_step", 0, (0.85, 0.05, -1.57, 0.05), 1, 0.55, 14.0),
                ("drawbar_hitch_coupling", 0, (0.25, 0.25, -0.45, 0.45), 1, 0.9, 32.0),
                ("roof_starlink_socket", 3, (0.05, 0.05, -3.14, 3.14), 1, 0.35, 6.0),
            ],
            clips=["rest_alert", "windup_roof_deploy", "windup_roof_stow", "tow_cruise_wheel_spin", "entry_step_fold"],
            affordances=[
                ("wind_up_camper_roof", "camp_setup_actuation"),
                ("mount_roof_starlink_socket", "field_satellite_socket"),
                ("hitch_to_station_wagon", "trailer_tow_coupling"),
            ],
            freqs=(118.0, 295.0),
            extra_n3='<https://qualia.poiesis.org/entities/jayco-vintage-windup-camper> poiesis:hasEquipmentSocket <https://qualia.poiesis.org/entities/jayco-vintage-windup-camper#socket_roof_starlink> .',
        ),
        dict(
            slug="portable-folding-solar-array",
            title="Three-Panel Portable Folding Field Solar Array",
            vibe_rel="webizen-world-import/campsite/equipment/recipes/solar-array.vibe",
            asset_class="prop_structure",
            work_packet="COTTER-EQUIP-V2",
            tint=(0.14, 0.22, 0.38),
            roughness=0.24,
            metallic=0.52,
            mass_kg=14.8,
            seed=20200102,
            joints=[
                ("center_panel_frame", None, (0.15, 0.15, -0.15, 0.15), 0, 0.75, 5.2),
                ("left_wing_hinge", 0, (0.05, 0.05, -3.05, 0.05), 1, 0.72, 4.1),
                ("right_wing_hinge", 0, (0.05, 0.05, -0.05, 3.05), 1, 0.72, 4.1),
                ("kickstand_legs", 0, (0.85, 0.05, 0.0, 1.05), 1, 0.55, 1.4),
            ],
            clips=["rest_alert", "unfold_three_panel_array", "track_solar_elevation"],
            affordances=[("unfold_solar_briefcase", "offgrid_dc_generation"), ("plug_anderson_bus", "camper_battery_charge")],
            freqs=(220.0, 660.0),
        ),
        dict(
            slug="starlink-mini-field-terminal",
            title="Compact Phased-Array Field Satellite Terminal",
            vibe_rel="webizen-world-import/campsite/equipment/recipes/starlink-mini.vibe",
            asset_class="prop_structure",
            work_packet="COTTER-EQUIP-V2",
            tint=(0.86, 0.88, 0.90),
            roughness=0.36,
            metallic=0.22,
            mass_kg=1.53,
            seed=20240701,
            joints=[
                ("mount_adapter_base", None, (0.10, 0.10, -3.14, 3.14), 0, 0.18, 0.43),
                ("kickstand_elevation_hinge", 0, (0.95, 0.05, -0.15, 1.25), 1, 0.26, 0.30),
                ("phased_array_radome", 1, (0.15, 0.15, -0.35, 0.35), 1, 0.30, 0.80),
            ],
            clips=["rest_alert", "align_boresight_elevation", "stow_flat_pack"],
            affordances=[("align_satellite_boresight", "leo_ephemeris_link"), ("dock_camper_roof_socket", "field_comms_uplink")],
            freqs=(520.0, 1040.0),
        ),
        dict(
            slug="canopy-timber-pavilion",
            title="Laminated Hardwood & Cast-Bronze Canopy Pavilion",
            vibe_rel="webizen-world-import/recipes/canopy.vibe",
            asset_class="prop_structure",
            work_packet="POIESIS-PAVILION-V2",
            tint=(0.56, 0.39, 0.23),
            roughness=0.58,
            metallic=0.18,
            mass_kg=6400.0,
            seed=20260301,
            joints=[
                ("limestone_plinth_ring", None, (0.01, 0.01, -0.01, 0.01), 0, 4.5, 4200.0),
                ("timber_rib_crown", 0, (0.04, 0.04, -0.04, 0.04), 1, 7.4, 1800.0),
                ("bronze_compression_oculus", 1, (0.03, 0.03, -0.03, 0.03), 1, 2.2, 400.0),
            ],
            clips=["rest_alert", "wind_elastic_breathing"],
            affordances=[("shelter_under_canopy", "commons_gathering_pavilion"), ("inspect_joinery", "architectural_craft")],
            freqs=(136.0, 272.0),
        ),
        dict(
            slug="memory-frond-sculpture",
            title="Memory Frond Cast-Bronze & Patinated Copper Kinetic Sculpture",
            vibe_rel="webizen-world-import/recipes/memory-frond.vibe",
            asset_class="prop_structure",
            work_packet="POIESIS-SCULPTURE-V2",
            tint=(0.42, 0.54, 0.41),
            roughness=0.40,
            metallic=0.62,
            mass_kg=980.0,
            seed=20260302,
            joints=[
                ("limestone_pedestal", None, (0.01, 0.01, -0.01, 0.01), 0, 1.2, 520.0),
                ("bronze_rachis_stem", 0, (0.12, 0.12, -0.18, 0.18), 1, 3.2, 290.0),
                ("patinated_frond_crown", 1, (0.24, 0.24, -0.35, 0.35), 1, 2.1, 170.0),
            ],
            clips=["rest_alert", "wind_frond_oscillation"],
            affordances=[("contemplate_sculpture", "bitemporal_memory_landmark"), ("harmonic_chime", "wind_kinetic_response")],
            freqs=(324.0, 648.0),
        ),
        dict(
            slug="tidal-vessel-sculpture",
            title="Tidal Vessel Verdigris Bronze & Limestone Acoustic Sculpture",
            vibe_rel="webizen-world-import/recipes/tidal-vessel.vibe",
            asset_class="prop_structure",
            work_packet="POIESIS-SCULPTURE-V2",
            tint=(0.31, 0.54, 0.47),
            roughness=0.44,
            metallic=0.56,
            mass_kg=1420.0,
            seed=20260303,
            joints=[
                ("limestone_plinth", None, (0.01, 0.01, -0.01, 0.01), 0, 0.9, 680.0),
                ("verdigris_vessel_hull", 0, (0.05, 0.05, -0.08, 0.08), 1, 2.4, 740.0),
            ],
            clips=["rest_alert", "tidal_acoustic_resonance"],
            affordances=[("listen_vessel_resonance", "acoustic_cavity_standing_wave"), ("inspect_patina", "public_art_plinth")],
            freqs=(174.0, 348.0),
        ),
    ]
    for spec in lifted_specs:
        print(f"[POIESIS-AB] Lifting & building {spec['slug']}...", flush=True)
        results.append(_build_lifted_dxf_repo(**spec))

    glb_repos = [
        dict(
            slug="biology-helix-sculpture",
            title="Double-Helix Gold, Teal & Pale-Limestone Biology Sculpture",
            glb_specs=[
                ("pale_limestone_plinth", "webizen-world-import/native-world/inputs/biology--pale-limestone.glb", (0.83, 0.80, 0.73), 0.82, 0.02, "made:LimestonePlinth"),
                ("shadow_metal_collar", "webizen-world-import/native-world/inputs/biology--shadow-metal.glb", (0.20, 0.22, 0.24), 0.42, 0.82, "made:StructuralCollar"),
                ("helix_strand_gold", "webizen-world-import/native-world/inputs/biology--helix-gold.glb", (0.85, 0.68, 0.24), 0.22, 0.88, "made:GoldHelixStrand"),
                ("helix_strand_teal", "webizen-world-import/native-world/inputs/biology--helix-teal.glb", (0.22, 0.62, 0.58), 0.28, 0.64, "made:TealHelixStrand"),
            ],
            aabb_min=(-1.25, 0.0, -1.25),
            aabb_max=(1.25, 4.96, 1.25),
            tint=(0.68, 0.64, 0.42),
            mass_kg=1180.0,
            seed=20260304,
            joints=[
                ("limestone_base", None, (0.01, 0.01, -0.01, 0.01), 0, 0.4, 520.0),
                ("helix_torsion_axis", 0, (0.08, 0.08, -3.14, 3.14), 1, 4.6, 660.0),
            ],
            clips=["rest_alert", "slow_helical_phase"],
            affordances=[("inspect_helix_geometry", "life_sciences_monument"), ("read_dedication", "permissive_commons_plaque")],
            freqs=(417.0, 834.0),
        ),
        dict(
            slug="field-observatory-dome",
            title="Azimuthal Patinated-Bronze & Limestone Field Observatory Dome",
            glb_specs=[
                ("pale_limestone_drum", "webizen-world-import/native-world/inputs/observatory--pale-limestone.glb", (0.83, 0.80, 0.73), 0.82, 0.02, "made:ObservatoryMasonryDrum"),
                ("shadow_metal_ring", "webizen-world-import/native-world/inputs/observatory--shadow-metal.glb", (0.20, 0.22, 0.24), 0.38, 0.84, "made:AzimuthTrackRing"),
                ("patinated_bronze_dome", "webizen-world-import/native-world/inputs/observatory--patinated-bronze.glb", (0.52, 0.40, 0.24), 0.34, 0.82, "made:RotatingObservatoryDome"),
                ("receiver_ceramic_aperture", "webizen-world-import/native-world/inputs/observatory--receiver-ceramic.glb", (0.91, 0.92, 0.90), 0.26, 0.08, "made:OpticalReceiverAperture"),
            ],
            aabb_min=(-2.45, 0.0, -2.45),
            aabb_max=(2.45, 3.90, 2.45),
            tint=(0.64, 0.54, 0.38),
            mass_kg=8900.0,
            seed=20260305,
            joints=[
                ("masonry_drum", None, (0.01, 0.01, -0.01, 0.01), 0, 2.4, 5600.0),
                ("azimuth_dome_turret", 0, (0.02, 0.02, -3.14, 3.14), 1, 2.6, 2800.0),
                ("zenith_shutter_receiver", 1, (0.95, 0.02, 0.0, 1.45), 1, 1.4, 500.0),
            ],
            clips=["rest_alert", "slew_azimuth_turret", "open_zenith_shutter"],
            affordances=[("slew_observatory_dome", "celestial_icrf_tracking"), ("couple_optical_telescope", "stromlo_sky_survey")],
            freqs=(128.0, 256.0),
        ),
    ]
    for gspec in glb_repos:
        print(f"[POIESIS-AB] Importing & building {gspec['slug']}...", flush=True)
        results.append(_build_glb_layers_repo(**gspec))

    for fn in (
        build_community_grounds_kit,
        build_cotter_dome_tent,
        build_cotter_bbq_shelter,
        build_field_studio_explorer_kit,
        build_eva_orbital_flight_suit,
        build_civics_counterfactual_scenarios,
        build_civil_corridor_base_tiles,
        build_webizen_loader_emblem,
    ):
        print(f"[POIESIS-AB] Running {fn.__name__}...", flush=True)
        results.append(fn())
    return results
