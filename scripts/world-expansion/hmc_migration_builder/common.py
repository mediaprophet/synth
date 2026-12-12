#!/usr/bin/env python3
"""Shared HMC v2 embodiment sealing, metadata authoring, preview & strict verification.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
"""
from __future__ import annotations

import json
import math
import re
import shutil
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
WORLD_EXP = HERE.parent
if str(WORLD_EXP) not in sys.path:
    sys.path.insert(0, str(WORLD_EXP))

import hmc_v2_scaffold as scaffold  # noqa: E402
import verify_expansion_repos as verifier  # noqa: E402
from hmc_migration_builder import qbdl_hmc  # noqa: E402

SYNTH = Path(r"C:\github\synth\target-prod\debug\synth.exe")
MIGRATION_ROOT = Path(r"C:\synth-output\projects\webizen-world-migration")
RUNS_DIR = MIGRATION_ROOT / "runs"
CONVERTED_ARCHIVE = MIGRATION_ROOT / "converted-10d-v2"
ECO_ROOT = Path(r"C:\github\eco-intent")
POI_ROOT = Path(r"C:\github\poiesis")
HMC_CAP_BYTES = 24 * 1024 * 1024

DEFAULT_GITIGNORE = """target/
target-*/
__pycache__/
*.lock
.DS_Store
Thumbs.db
webizen-world-import/
"""


def entity_iri(slug: str, domain: str) -> str:
    if domain in ("eco-intent", "biosphere"):
        if slug.startswith("celestial-"):
            return f"https://ecopunk.org/entity/cosmos/{slug}"
        return f"https://ecopunk.org/entity/taxa/{slug}"
    return f"https://qualia.poiesis.org/entities/{slug}"


def manifest_domain(domain: str) -> str:
    return "biosphere" if domain in ("eco-intent", "biosphere") else "made_world"


def _num(v: float) -> str:
    s = f"{float(v):.5f}"
    return "0.00000" if s == "-0.00000" else s


def sealing_tail_vibe(
    *,
    slug: str,
    domain: str,
    tint: tuple[float, float, float],
    roughness: float,
    metallic: float,
    mass_kg: float,
    seed: int,
    aabb_min: tuple[float, float, float],
    aabb_max: tuple[float, float, float],
    joints: list[tuple[str, int | None, tuple[float, float, float, float], int, float, float]],
    clips: list[str],
    affordances: list[tuple[str, str]],
    acoustic_freqs: tuple[float, float] = (180.0, 420.0),
    extra_exports: list[tuple[str, str]] | None = None,
    use_assembly_for_10d: bool = True,
    impostor_mesh_var: str = "frame_mesh",
) -> str:
    """Emit the complete HMC v2 sealing chain (HOLO 0x0306, SKL2, EONT, MRP1, GTOP, LOD0..2, IMPO, M64, EMF, QAC, VBC)."""
    iri = entity_iri(slug, domain)
    mdom = manifest_domain(domain)
    lx = max(0.05, aabb_max[0] - aabb_min[0])
    ly = max(0.05, aabb_max[1] - aabb_min[1])
    lz = max(0.05, aabb_max[2] - aabb_min[2])

    j_rows = []
    j_names = []
    for jname, jparent, swing, regime, blen, smass in joints:
        j_names.append(jname)
        p_str = "" if jparent is None else f"parent:{jparent},"
        sw_str = ",".join(_num(x) for x in swing)
        j_rows.append(
            f'{{iri:"{iri}#{jname}",{p_str}swing_twist_rad:[{sw_str}],solver_regime:{regime},'
            f"bone_length_m:{_num(blen)},segment_mass_kg:{_num(smass)},epistemic_tier:1,confidence_q8:242}}"
        )
    joints_str = ",\n        ".join(j_rows)
    root_joint = j_names[0]

    b_rows = []
    for idx, jname in enumerate(j_names):
        yj = min(ly * 0.95, (idx / max(1, len(j_names) - 1)) * ly * 0.85)
        b_rows.append(
            f'{{iri:"{iri}#{jname}",world_position_m:[0.0,{yj:.3f},0.0],world_rotor_wxyz:[1.0,0.0,0.0,0.0]}}'
        )
    binds_str = ",\n        ".join(b_rows)

    cap_ns = (
        "https://ecopunk.org/ontology/biosphere#EcologicalAffordance"
        if mdom == "biosphere"
        else "https://qualia.poiesis.org/ontology#ArtefactAffordance"
    )
    topic_ns = "https://ecopunk.org/topic" if mdom == "biosphere" else "https://qualia.poiesis.org/topic"
    aff_rows = []
    for act, topic in affordances:
        aff_rows.append(
            f'{{action_iri:"{iri}#act_{act}",anchor_joint_iri:"{iri}#{root_joint}",'
            f'capability_iri:"{cap_ns}",topic_iri:"{topic_ns}/{topic}",category:"physical"}}'
        )
    aff_str = ",\n        ".join(aff_rows)

    nla_rows = []
    for idx, cname in enumerate(clips):
        nla_rows.append(
            f'{{name:"{cname}",start_time:{0.15 * idx:.2f},end_time:{1.25 + 0.12 * idx:.2f},weight:1.0,'
            f'blend_mode:"replace",start_val:[0.0,0.0,0.0],end_val:[0.0,{0.06 + 0.01 * idx:.3f},0.0],transition:"sine"}}'
        )
    nla_str = ",".join(nla_rows)

    m64_key = f"{slug}-substrate.m64" if mdom == "biosphere" else f"{slug}-material.m64"
    primary_10d_res = "assembly.container_10d" if use_assembly_for_10d else "eont_10d.container_10d"
    socket_graph = (
        f"{iri}#ecological_interaction_sockets"
        if mdom == "biosphere"
        else f"{iri}#poiesis_planting_and_stocking_sockets"
    )
    dom_comment = (
        ""
        if mdom == "biosphere"
        else 'let dom_ax_1_sockets = "poiesis:hasPlantingSocket poiesis:hasStockingSocket";\n'
    )
    extra_str = ""
    if extra_exports:
        extra_str = ",\n" + ",\n".join(f'    {{ key: "{k}", resource: {r} }}' for k, r in extra_exports)

    t0, t1, t2 = tint
    f0, f1 = acoustic_freqs
    return f"""
{dom_comment}let frame_mesh = assembly.mesh;
let unwrapped = capability.invoke("hypermedia.surface.unwrap_slim", {{ mesh: frame_mesh, iterations: 6 }});
let mikkt = capability.invoke("hypermedia.surface.compute_mikktspace", {{ mesh: frame_mesh, uvs: unwrapped.uvs }});
let surface_maps = capability.invoke("hypermedia.surface.synthesize_maps", {{
    side: 512, seed: {seed}, tint: [{t0:.4f}, {t1:.4f}, {t2:.4f}], contrast: 0.28, relief: 0.004,
    bands: [8, 3], band_strength: 0.30, roughness: {roughness:.3f}, metallic: {metallic:.3f}
}});
let surface_pbr_set = capability.invoke("hypermedia.surface.pack_pbr_set", {{
    colour: surface_maps.colour, normal: surface_maps.normal, orm: surface_maps.orm
}});
let bsdf = capability.invoke("hypermedia.surface.compile_bsdf_graph", {{
    closure: "principled_v2", base_color: [{t0:.4f}, {t1:.4f}, {t2:.4f}],
    roughness: {roughness:.3f}, metallic: {metallic:.3f}, ior: 1.5, coat_weight: 0.0, thin_film_nm: 0.0
}});
let pbr_base = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{
    mesh: frame_mesh, source_10d: unwrapped.container_10d, tangents: mikkt.tangents, bsdf_graph: bsdf.bsdf_json,
    colour_map: surface_pbr_set.colour, normal_map: surface_pbr_set.normal, orm_map: surface_pbr_set.orm,
    albedo: surface_maps.colour, entity_iri: "{iri}", topology: true, spatial_index: true
}});
let skl2 = capability.invoke("hypermedia.kinetics.compile_skl2_rig", {{
    source: pbr_base,
    joints: [
        {joints_str}
    ]
}});
let rig_binds = [
        {binds_str}
];
let base_skin = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {{
    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",
    falloff_m: {max(1.2, max(lx, ly, lz) * 0.8):.2f}, actor_group_iri: "{iri}#{root_joint}", context_iri: "{iri}"
}});
let skinned = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {{
    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",
    falloff_m: {max(1.2, max(lx, ly, lz) * 0.8):.2f}, actor_group_iri: "{iri}#{root_joint}", context_iri: "{iri}",
    morph_targets: [
        {{ iri: "{iri}#morph_primary_flex", deltas: [{{ vertex: 0, position_m: [0.0, 0.008, 0.0] }}, {{ vertex: 1, position_m: [0.0, 0.005, 0.003] }}] }},
        {{ iri: "{iri}#morph_secondary_settle", deltas: [{{ vertex: 2, position_m: [0.0, -0.006, 0.0] }}, {{ vertex: 3, position_m: [0.003, -0.004, 0.0] }}] }}
    ]
}});
let pheno_a = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {{
    source: base_skin.mesh, steps: 2, step_s: 0.02, mass_kg: {max(0.05, mass_kg * 0.94):.3f}, rest_height_m: {max(0.05, ly):.3f},
    pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: -0.008, initial_spring_velocity_m_s: 0.0
}});
let pheno_b = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {{
    source: base_skin.mesh, steps: 2, step_s: 0.02, mass_kg: {max(0.06, mass_kg * 1.06):.3f}, rest_height_m: {max(0.05, ly):.3f},
    pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: 0.008, initial_spring_velocity_m_s: 0.0
}});
let eont_10d = capability.invoke("qualia.manifold.compile_ssm1_and_eont_affordances", {{
    source: skl2.container_10d,
    taxon_iri: "{iri}",
    envelope: {{
        length_m: [{max(0.01, lx * 0.45):.3f}, {max(0.25, lx * 2.10):.3f}],
        width_m: [{max(0.01, lz * 0.45):.3f}, {max(0.25, lz * 2.10):.3f}],
        height_m: [{max(0.01, ly * 0.45):.3f}, {max(0.25, ly * 2.10):.3f}],
        mass_kg: [{max(0.02, mass_kg * 0.65):.3f}, {max(0.5, mass_kg * 1.55):.3f}]
    }},
    frame_mass_kg: {max(0.2, mass_kg):.2f},
    phenotypes: [
        {{ mesh: base_skin.mesh, mass_kg: {max(0.2, mass_kg):.2f} }},
        {{ mesh: pheno_a.mesh, mass_kg: {max(0.2, mass_kg * 0.94):.2f} }},
        {{ mesh: pheno_b.mesh, mass_kg: {max(0.2, mass_kg * 1.06):.2f} }}
    ],
    mode_count: 2,
    affordances: [
        {aff_str}
    ],
    developmental_keyframes: [
        {{ age_days: 0.0, stage: 1, crown_scale: 0.98, trunk_scale: 0.98, lai_multiplier: 0.96 }},
        {{ age_days: 3650.0, stage: 2, crown_scale: 1.00, trunk_scale: 1.00, lai_multiplier: 1.00 }}
    ]
}});
let gtop_res = capability.invoke("qualia.topology.harbour_gtop_geometry_graphs", {{
    source: base_skin.mesh,
    geometry_iri: "{iri}#gtop",
    metric_regime: "Euclidean",
    graphs: [{{
        graph_iri: "{socket_graph}",
        role: "SemanticOverlay",
        morphology: "DirectedMultigraph",
        anchors: [
            {{ domain: "Vertex", cell_index: 0 }},
            {{ domain: "Vertex", cell_index: 1 }},
            {{ domain: "Vertex", cell_index: 2 }},
            {{ domain: "Vertex", cell_index: 3 }}
        ],
        edges: []
    }}]
}});
let xpbd_state = capability.invoke("hypermedia.kinetics.step_island_xpbd", {{
    bodies: [
        {{ id: "root", position: [0.0, {max(0.15, ly * 0.35):.3f}, 0.0], velocity: [0.0, 0.0, 0.0], radius: {max(0.15, min(lx, lz) * 0.35):.3f}, inv_mass: 0.0 }},
        {{ id: "coupled", position: [0.0, {max(0.25, ly * 0.65):.3f}, 0.1], velocity: [0.0, 0.0, 0.1], radius: {max(0.10, min(lx, lz) * 0.22):.3f}, inv_mass: 0.05 }}
    ],
    area_override: {{ bounds_min: [-24.0, -1.0, -24.0], bounds_max: [24.0, 24.0, 24.0], gravity: [0.0, -9.81, 0.0], linear_damping: 0.22, wind: [0.4, 0.0, 0.2] }},
    dt: 0.016, steps: 4, substeps: 2, ground_y: 0.0
}});
let nla_eval = capability.invoke("hypermedia.kinetics.evaluate_nla_channelbag", {{
    strips: [{nla_str}],
    eval_time: 0.6
}});
let kf_track = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {{
    keyframes: [
        {{ time: 0.0, value: [0.0, 0.0, 0.0] }},
        {{ time: 0.6, value: [0.0, 0.22, 0.0] }},
        {{ time: 1.2, value: [0.0, 0.0, 0.0] }}
    ],
    fps: 24, duration: 1.2, easing: "smoothstep", property: "rotation"
}});
let ik_chain = capability.invoke("hypermedia.kinetics.solve_two_bone_ik", {{
    root: [0.0, {max(0.3, ly * 0.5):.3f}, 0.0], target: [0.15, 0.0, 0.15], pole: [0.0, {max(0.5, ly * 0.75):.3f}, 0.35],
    upper_length: {max(0.2, ly * 0.32):.3f}, lower_length: {max(0.2, ly * 0.30):.3f}
}});
let motor_fti = capability.invoke("hypermedia.kinetics.interpolate_motor_fti", {{
    prev_position: [0.0, 0.0, 0.0], prev_rotation: [0.0, 0.0, 0.0, 1.0],
    curr_position: [0.0, 0.005, 0.05], curr_rotation: [0.0, 0.0218, 0.0, 0.9997], alpha: 0.5, teleport: false
}});
let lod1_mesh = capability.invoke("hypermedia.manifold.simplify", {{ mesh: frame_mesh, mode: "decimate", target_triangles: 960, max_error: 0.04 }});
let lod2_mesh = capability.invoke("hypermedia.manifold.simplify", {{ mesh: frame_mesh, mode: "decimate", target_triangles: 320, max_error: 0.09 }});
let lod1_10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{ mesh: lod1_mesh, albedo: surface_maps.colour, entity_iri: "{iri}#lod1", topology: true, spatial_index: true }});
let lod2_10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{ mesh: lod2_mesh, albedo: surface_maps.colour, entity_iri: "{iri}#lod2", topology: true, spatial_index: true }});
let impostor_src = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{
    mesh: {impostor_mesh_var}, bsdf_graph: bsdf.bsdf_json, entity_iri: "{iri}#impostor-src", topology: true, spatial_index: false
}});
let impostor = capability.invoke("hypermedia.manifold.build_cluster_dag_and_impostor", {{
    source_10d: impostor_src, bake_octahedral_impostor: true, impostor_grid: 4, impostor_view_resolution: 16
}});
let continuum_m64 = capability.invoke("hypermedia.geodesy.compile_m64", {{
    origin_lat_lon: [-35.324, 148.941], base_elevation_m: 512.0, grid_side: 16, record_mode: "strata",
    strokes: [
        {{ op: "raise", x: 8.0, y: 8.0, radius: 4.5, strength: 0.12, falloff: "gaussian" }},
        {{ op: "smooth", x: 8.0, y: 8.0, radius: 6.0, strength: 0.22, falloff: "gaussian" }}
    ]
}});
let field_emf = capability.invoke("hypermedia.electromagnetics.compile_emf", {{
    origin: [-3.0, 0.0, -3.0], voxel_size: 1.5, grid_dims: [4, 3, 4], epoch_s: 1732060800.0,
    sources: [{{ position: [0.0, {max(0.5, ly * 0.6):.3f}, 0.0], e_amplitude: [4.2, 3.6, 2.8], wavelength_nm: 555.0, phase: 0.0, stokes: [0.12, 0.0, 0.0] }}],
    dipoles: [{{ position: [0.0, {max(0.3, ly * 0.4):.3f}, 0.0], dipole_moment: [0.01, 0.03, 0.01], carrier_hz: 7.83, potential_v: 12.0, label: "ambient_field_coupling" }}],
    constitutive: {{ epsilon_r: 3.4, mu_r: 1.0, conductivity_s_per_m: 0.012, model: "{mdom}_embodiment_shell", label: "{slug} emf" }}
}});
let spectral_slice = capability.invoke("hypermedia.electromagnetics.render_spectral_slice", {{ emf: field_emf, axis: "z", slice_index: 1, width: 128, height: 128, exposure: 1.25 }});
let spectral_slice_png = capability.invoke("hypermedia.radiance.encode_rgba_png", {{ image: spectral_slice }});
let tone_a = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {f0:.1f}, sample_rate: 48000, frames: 2400, amplitude: 0.18 }});
let tone_b = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {f1:.1f}, sample_rate: 48000, frames: 1800, amplitude: 0.11 }});
let tone_filt = capability.invoke("hypermedia.acoustics.filter_biquad", {{ audio: tone_a, mode: "lowpass", cutoff_hz: {max(220.0, f0 * 2.2):.1f}, q: 0.72, gain_db: 0.0 }});
let mixed_cue = capability.invoke("hypermedia.acoustics.mix_tracks", {{
    tracks: [
        {{ audio: tone_filt, gain: 0.78, offset_seconds: 0.0, fade_in_seconds: 0.01, fade_out_seconds: 0.03 }},
        {{ audio: tone_b, gain: 0.34, offset_seconds: 0.02, fade_in_seconds: 0.01, fade_out_seconds: 0.02 }}
    ],
    master_gain: 0.64
}});
let cue_qac = capability.invoke("hypermedia.acoustics.encode_aac", {{
    audio: mixed_cue, bitrate: 64000, format: "qac", species_id: "{slug}", cue_profile: "acoustic_pcm_stft_hoa_modal_v1"
}});
let vbc = capability.invoke("qualia.vibe.decompile_merge_and_legislate_cof", {{
    op: "compile_vibe_bytecode",
    parameters: {{ source: "actuation.vibe" }}
}});

let _chain_used = [xpbd_state, nla_eval, kf_track, ik_chain, motor_fti, spectral_slice];
let mut asset = {{ files: [
    {{ key: "{slug}.10d", resource: {primary_10d_res} }},
    {{ key: "{slug}-pbr.10d", resource: eont_10d.container_10d }},
    {{ key: "lods/lod0.10d", resource: skinned.container_10d }},
    {{ key: "lods/lod1.10d", resource: lod1_10d }},
    {{ key: "lods/lod2.10d", resource: lod2_10d }},
    {{ key: "lods/impostor.10d", resource: impostor.asset }},
    {{ key: "{slug}-gtop.q42", resource: gtop_res.gtop }},
    {{ key: "{m64_key}", resource: continuum_m64 }},
    {{ key: "{slug}-field.emf", resource: field_emf }},
    {{ key: "{slug}-cue.qac", resource: cue_qac }},
    {{ key: "actuation.vbc", resource: vbc }},
    {{ key: "surface-albedo.png", resource: surface_pbr_set.colour }},
    {{ key: "surface-normal.png", resource: surface_pbr_set.normal }},
    {{ key: "surface-orm.png", resource: surface_pbr_set.orm }},
    {{ key: "spectral-slice.png", resource: spectral_slice_png }},
    {{ key: "turnaround.png", resource: assembly.turntable_png }},
    {{ key: "blueprint.svg", resource: assembly.blueprint_svg }}{extra_str}
] }};
"""


def write_standard_repo_metadata(
    root: Path,
    *,
    slug: str,
    domain: str,
    title: str,
    asset_class: str,
    work_packet: str,
    mass_kg: float,
    joint_count: int,
    aabb_min: tuple[float, float, float],
    aabb_max: tuple[float, float, float],
    epistemic_class: str = "Empirical",
    extra_n3_triples: str = "",
) -> None:
    """Write .gitignore, manifest.q42.yaml, plenum-manifest.json, synth.project.json, claims.json, ontology/*, actuation.vibe."""
    mdom = manifest_domain(domain)
    iri = entity_iri(slug, domain)
    (root / "source").mkdir(parents=True, exist_ok=True)
    (root / "ontology").mkdir(parents=True, exist_ok=True)
    (root / "dossier").mkdir(parents=True, exist_ok=True)
    (root / "previews").mkdir(parents=True, exist_ok=True)

    if not (root / ".gitignore").is_file():
        (root / ".gitignore").write_text(DEFAULT_GITIGNORE, encoding="utf-8")
    elif "webizen-world-import/" not in (root / ".gitignore").read_text(encoding="utf-8", errors="ignore"):
        (root / ".gitignore").write_text(
            (root / ".gitignore").read_text(encoding="utf-8", errors="ignore").rstrip() + "\nwebizen-world-import/\n",
            encoding="utf-8",
        )

    if not (root / "README.md").is_file():
        (root / "README.md").write_text(
            f"# {title} (`{slug}`)\n\n"
            f"- **Entity IRI:** `{iri}`\n"
            f"- **Domain:** `{mdom}` (`{asset_class}`)\n"
            f"- **Epistemic Class:** `{epistemic_class}`\n"
            f"- **Schema:** `hmc-asset-schema/v2` / Holographic `.10d` v2 (`HOLO 0x0306`)\n"
            f"- **License:** `CC BY-NC-ND 4.0` — Copyright (c) 2026 Timothy Charles Holborn (Permissive Commons)\n",
            encoding="utf-8",
        )

    (root / "manifest.q42.yaml").write_text(
        scaffold.render_manifest_yaml(slug, mdom, title).replace(f"https://ecopunk.org/entity/taxa/{slug}", iri),
        encoding="utf-8",
    )

    plenum = scaffold.render_plenum_manifest(
        slug, mdom, asset_class, title, mass_kg=mass_kg, joint_count=joint_count
    )
    plenum["@id"] = iri
    plenum["epistemic_class"] = epistemic_class
    bmin = [round(float(aabb_min[0]), 4), 0.0, round(float(aabb_min[2]), 4)]
    bmax = [round(float(aabb_max[0]), 4), round(max(0.15, float(aabb_max[1])), 4), round(float(aabb_max[2]), 4)]
    rx = max(abs(bmin[0]), abs(bmax[0]))
    rz = max(abs(bmin[2]), abs(bmax[2]))
    ry = bmax[1]
    bsphere = round(math.sqrt(rx * rx + ry * ry + rz * rz), 4)
    plenum["spatial_topology"]["aabb_min_m"] = bmin
    plenum["spatial_topology"]["aabb_max_m"] = bmax
    plenum["spatial_topology"]["bounding_sphere_m"] = max(0.25, bsphere)
    plenum["spatial_topology"]["render_profiles"]["impostor"]["entry"] = "dist/lods/impostor.10d"
    plenum["spatial_topology"]["collision_hulls"]["simple"] = [
        {
            "shape": "capsule" if asset_class in {"fauna", "flora", "vehicle"} else "box",
            "half_extents_m": [round(max(0.1, rx), 3), round(max(0.1, ry * 0.5), 3), round(max(0.1, rz), 3)],
            "radius_m": round(max(0.12, min(rx, rz)), 3),
            "half_height_m": round(max(0.12, ry * 0.5), 3),
        }
    ]
    plenum["sensory_spectral_acoustic"]["surface_optical"] = {
        "albedo": "dist/surface-albedo.png",
        "normal": "dist/surface-normal.png",
        "orm": "dist/surface-orm.png",
    }
    (root / "plenum-manifest.json").write_text(json.dumps(plenum, indent=2), encoding="utf-8")

    (root / "synth.project.json").write_text(
        json.dumps(
            {
                "schema": "synth.project/v2",
                "name": slug,
                "domain": mdom,
                "work_packet": work_packet,
                "entity_iri": iri,
                "entry_source": f"source/{slug}.vibe",
                "actuation_source": "source/actuation.vibe",
                "manifest": "manifest.q42.yaml",
                "license": "CC-BY-NC-ND-4.0",
            },
            indent=2,
        )
        + "\n",
        encoding="utf-8",
    )

    (root / "dossier" / "claims.json").write_text(
        json.dumps(scaffold.render_claims(slug, work_packet), indent=2) + "\n",
        encoding="utf-8",
    )

    act_vibe = scaffold.render_actuation_vibe(slug, mdom, asset_class).replace(
        f"https://ecopunk.org/entity/taxa/{slug}", iri
    )
    (root / "source" / "actuation.vibe").write_text(act_vibe, encoding="utf-8")

    charter = scaffold.render_custodianship_charter_n3(slug, mdom, title).replace(
        f"https://ecopunk.org/entity/taxa/{slug}", iri
    )
    (root / "ontology" / "custodianship-charter.n3").write_text(charter, encoding="utf-8")
    if (root / "source" / "custodianship.n3").is_file():
        (root / "source" / "custodianship.n3").unlink()

    height_m = round(max(0.2, bmax[1]), 3)
    width_m = round(max(0.2, bmax[0] - bmin[0]), 3)
    if mdom == "biosphere":
        (root / "ontology" / "index.n3").write_text(
            f"@prefix eco: <https://ecopunk.org/ontology/biosphere#> .\n"
            f"@prefix dct: <http://purl.org/dc/terms/> .\n"
            f"@prefix ocs: <https://webizen.au/ontology/ocs#> .\n\n"
            f"<{iri}> a eco:NaturalEmbodiment ;\n"
            f'    dct:title "{title}" ;\n'
            f'    ocs:epistemicClass "{epistemic_class}" ;\n'
            f"    eco:primarySubject <{iri}#subject> .\n",
            encoding="utf-8",
        )
        (root / "ontology" / "taxon.n3").write_text(
            f"@prefix eco: <https://ecopunk.org/ontology/biosphere#> .\n"
            f"@prefix dct: <http://purl.org/dc/terms/> .\n"
            f"@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\n"
            f"@prefix ocs: <https://webizen.au/ontology/ocs#> .\n\n"
            f"<{iri}> a eco:NaturalEmbodiment ;\n"
            f'    dct:title "{title}" ;\n'
            f'    ocs:epistemicClass "{epistemic_class}" ;\n'
            f'    eco:adultHeightM "{height_m}"^^xsd:decimal ;\n'
            f'    eco:canopyWidthM "{width_m}"^^xsd:decimal ;\n'
            f'    eco:groundContact "y_0" ;\n'
            f"    eco:nonViolent true ;\n"
            f"    eco:hasSocket <{iri}#socket_observe> ;\n"
            f"    eco:hasSocket <{iri}#socket_ecological_couple> .\n"
            + (extra_n3_triples + "\n" if extra_n3_triples else ""),
            encoding="utf-8",
        )
        (root / "ontology" / "shapes.shacl.ttl").write_text(
            f"@prefix sh: <http://www.w3.org/ns/shacl#> .\n"
            f"@prefix eco: <https://ecopunk.org/ontology/biosphere#> .\n"
            f"@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\n\n"
            f"<{iri}#EmbodimentShape> a sh:NodeShape ;\n"
            f"    sh:targetNode <{iri}> ;\n"
            f"    sh:property [ sh:path eco:adultHeightM ; sh:minCount 1 ; sh:datatype xsd:decimal ] ;\n"
            f"    sh:property [ sh:path eco:groundContact ; sh:minCount 1 ] ;\n"
            f"    sh:property [ sh:path eco:nonViolent ; sh:minCount 1 ] .\n",
            encoding="utf-8",
        )
    else:
        (root / "ontology" / "index.n3").write_text(
            f"@prefix poiesis: <https://qualia.poiesis.org/ontology#> .\n"
            f"@prefix dct: <http://purl.org/dc/terms/> .\n"
            f"@prefix ocs: <https://webizen.au/ontology/ocs#> .\n\n"
            f"<{iri}> a poiesis:MadeWorldArtefact ;\n"
            f'    dct:title "{title}" ;\n'
            f'    ocs:epistemicClass "{epistemic_class}" ;\n'
            f"    poiesis:hasPlantingSocket <{iri}#socket-planting-aref> ;\n"
            f"    poiesis:hasStockingSocket <{iri}#socket-stocking-aref> .\n",
            encoding="utf-8",
        )
        (root / "ontology" / "artefact.n3").write_text(
            f"@prefix poiesis: <https://qualia.poiesis.org/ontology#> .\n"
            f"@prefix dct: <http://purl.org/dc/terms/> .\n"
            f"@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\n"
            f"@prefix ocs: <https://webizen.au/ontology/ocs#> .\n\n"
            f"<{iri}> a poiesis:MadeWorldArtefact ;\n"
            f'    dct:title "{title}" ;\n'
            f'    ocs:epistemicClass "{epistemic_class}" ;\n'
            f"    poiesis:hasPlantingSocket <{iri}#socket-planting-aref> ;\n"
            f"    poiesis:hasStockingSocket <{iri}#socket-stocking-aref> ;\n"
            f"    poiesis:hasSocket <{iri}#socket_entry_or_mount> ;\n"
            f"    poiesis:hasSocket <{iri}#socket_provenance_plaque> ;\n"
            f'    poiesis:curbMassKg "{round(float(mass_kg), 2)}"^^xsd:decimal ;\n'
            f'    poiesis:groundContact "plinth_or_tyre_y_0" ;\n'
            f"    poiesis:epochFrom 2013 ;\n"
            f"    poiesis:epochTo 2026 .\n"
            + (extra_n3_triples + "\n" if extra_n3_triples else ""),
            encoding="utf-8",
        )
        (root / "ontology" / "shapes.shacl.ttl").write_text(
            f"@prefix sh: <http://www.w3.org/ns/shacl#> .\n"
            f"@prefix poiesis: <https://qualia.poiesis.org/ontology#> .\n"
            f"@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\n\n"
            f"<{iri}#ArtefactShape> a sh:NodeShape ;\n"
            f"    sh:targetNode <{iri}> ;\n"
            f"    sh:property [ sh:path poiesis:hasPlantingSocket ; sh:minCount 1 ] ;\n"
            f"    sh:property [ sh:path poiesis:hasStockingSocket ; sh:minCount 1 ] ;\n"
            f"    sh:property [ sh:path poiesis:curbMassKg ; sh:minCount 1 ; sh:datatype xsd:decimal ] .\n",
            encoding="utf-8",
        )


def run_synth_cmd(args: list[str], timeout: int = 600) -> str:
    proc = subprocess.run(
        [str(SYNTH), *args],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=timeout,
    )
    if proc.returncode != 0:
        tail = ((proc.stderr or "") + "\n" + (proc.stdout or ""))[-3000:]
        raise RuntimeError(f"synth {' '.join(args[:3])} failed ({proc.returncode}):\n{tail}")
    return proc.stdout or ""


def resolve_staged_path(root: Path, domain: str, slug: str, rel: str) -> Path:
    """Resolve a path inside webizen-world-import, falling back to archived staged-imports on idempotent re-runs."""
    direct = root / rel
    if direct.exists():
        return direct
    prefix = "webizen-world-import/"
    sub = rel[len(prefix):] if rel.startswith(prefix) else rel
    archived = MIGRATION_ROOT / "staged-imports" / domain / slug / sub
    return archived


def already_strict_ready(root: Path, slug: str, domain: str) -> dict[str, Any] | None:
    """Return receipt dict immediately if repo already passes strict TP07_GATE and staging is clean."""
    if (root / "webizen-world-import").is_dir():
        return None
    if verifier.verify_repo(root, slug, domain, "strict"):
        return None
    hmc_p = root / "dist" / f"{slug}.hmc"
    pbr_p = root / "dist" / f"{slug}-pbr.10d"
    return {
        "slug": slug,
        "domain": domain,
        "hmc_bytes": hmc_p.stat().st_size if hmc_p.is_file() else 0,
        "pbr_10d_bytes": pbr_p.stat().st_size if pbr_p.is_file() else 0,
        "strict_pass": True,
        "cached": True,
    }


def produce_compile_preview_and_verify(
    root: Path,
    *,
    slug: str,
    domain: str,
    extra_inputs: list[tuple[str, str, Path]] | None = None,
    preserved_dist_files: dict[str, bytes] | None = None,
    cleanup_import_dir: bool = True,
) -> dict[str, Any]:
    """Run synth produce + compile (.q42) + preview + QBDL repack with .q42 + strict TP07 verification."""
    RUNS_DIR.mkdir(parents=True, exist_ok=True)
    stamp = datetime.now(timezone.utc).strftime("%Y%m%d-%H%M%S-%f")
    run_dir = RUNS_DIR / f"{slug}-{stamp}"
    run_dir.mkdir(parents=True, exist_ok=False)
    hmc_out = run_dir / f"{slug}.hmc"
    export_dir = run_dir / "export"

    cmd = [
        "produce",
        "--profile",
        "files",
        "--quality-profile",
        "exhibit",
        "--source",
        str(root / "source" / f"{slug}.vibe"),
        "--input",
        "actuation.vibe",
        "vibe",
        str(root / "source" / "actuation.vibe"),
    ]
    for k, kind, p in extra_inputs or []:
        cmd.extend(["--input", k, kind, str(p)])
    cmd.extend(["--out", str(hmc_out), "--export-dir", str(export_dir)])
    run_synth_cmd(cmd, timeout=900)

    mdom = manifest_domain(domain)
    lore_n3 = "taxon.n3" if mdom == "biosphere" else "artefact.n3"
    lore_q42 = "taxon.q42" if mdom == "biosphere" else "artefact.q42"
    for src_n3, dst_q42 in (("index.n3", "index.q42"), (lore_n3, lore_q42), ("custodianship-charter.n3", "custodianship.q42")):
        q_out = run_dir / dst_q42
        run_synth_cmd(
            ["compile", "--source", str(root / "ontology" / src_n3), "--out", str(q_out), "--format", "n3"],
            timeout=180,
        )
        shutil.copy2(q_out, export_dir / dst_q42)

    # Re-pack QBDL .hmc so index.q42 and taxon.q42/artefact.q42 are inside dist/<slug>.hmc too!
    entries, align_4096 = qbdl_hmc.parse_hmc(hmc_out.read_bytes())
    existing_keys = {k for k, _, _, _ in entries}
    for qname in ("index.q42", lore_q42, "custodianship.q42"):
        if qname not in existing_keys and (export_dir / qname).is_file():
            entries.append((qname, "q42", (export_dir / qname).read_bytes(), None))
    rebuilt_hmc = qbdl_hmc.build_hmc(entries, align_4096=align_4096)
    if len(rebuilt_hmc) >= HMC_CAP_BYTES:
        raise RuntimeError(f"{slug}.hmc size {len(rebuilt_hmc)} exceeds 24 MiB cap")

    dist = root / "dist"
    if dist.exists():
        shutil.rmtree(dist)
    shutil.copytree(export_dir, dist)
    (dist / f"{slug}.hmc").write_bytes(rebuilt_hmc)

    for rel_k, raw_b in (preserved_dist_files or {}).items():
        dest_p = dist / rel_k
        dest_p.parent.mkdir(parents=True, exist_ok=True)
        dest_p.write_bytes(raw_b)

    preview_out = run_dir / "native-preview"
    run_synth_cmd(["preview", "--asset", str(dist / f"{slug}.10d"), "--out", str(preview_out)], timeout=300)
    previews = root / "previews"
    previews.mkdir(parents=True, exist_ok=True)
    for name in ("front-view-assumed.png", "side-view-assumed.png", "three-quarter-view-assumed.png", "review-receipt.json"):
        shutil.copy2(preview_out / name, previews / name)
    for name in ("turnaround.png", "blueprint.svg", "spectral-slice.png", "surface-albedo.png", "surface-normal.png", "surface-orm.png"):
        if (dist / name).is_file():
            shutil.copy2(dist / name, previews / name)

    if (root / "webizen-world-import").is_dir():
        archive_dst = MIGRATION_ROOT / "staged-imports" / domain / slug
        archive_dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copytree(root / "webizen-world-import", archive_dst, dirs_exist_ok=True)
        if cleanup_import_dir:
            shutil.rmtree(root / "webizen-world-import")

    failures = verifier.verify_repo(root, slug, domain, "strict")
    if failures:
        raise RuntimeError(f"strict verification failed for {domain}/{slug}: {failures}")

    return {
        "slug": slug,
        "domain": domain,
        "hmc_bytes": len(rebuilt_hmc),
        "pbr_10d_bytes": (dist / f"{slug}-pbr.10d").stat().st_size,
        "strict_pass": True,
    }
