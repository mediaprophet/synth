#!/usr/bin/env python3
"""
Webizen Plenum (`webizen-plenum`) Asset Manifest Migrator & 6-Layer Audit Tool.
Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

Scans `C:/github/eco-intent` and `C:/github/poiesis` asset repositories, inspects real
sealed artifacts in `dist/` and `source/`, and emits a companion `plenum-manifest.json`
conforming to `hmc-asset-schema/v2` for every asset directory containing `manifest.q42.yaml`.
"""

import json
import os
import re
from pathlib import Path

ROOTS = [
    ("eco-intent", Path(r"C:\github\eco-intent")),
    ("poiesis", Path(r"C:\github\poiesis")),
]

FAUNA_SLUGS = {
    "macropus-giganteus", "wallabia-bicolor", "vombatus-ursinus",
    "ornithorhynchus-anatinus", "dacelo-novaeguineae", "corvus-coronoides",
    "varanus-varius", "phascolarctos-cinereus", "eisenia-fetida",
    "iridomyrmex-purpureus", "ovis-aries", "gallus-gallus-domesticus",
    "homo-sapiens",
}
TERRAIN_PREFIXES = ("cotter-bend-", "celestial-", "earth-")
VEHICLE_KEYWORDS = (
    "rover", "wagon", "campervan", "trailer", "roadster", "narrowboat",
    "taxi", "orbital-", "aero-kit",
)


def classify_asset(repo: str, slug: str) -> str:
    if slug.startswith(TERRAIN_PREFIXES):
        return "terrain_zone"
    if slug in FAUNA_SLUGS:
        return "fauna"
    if any(k in slug for k in VEHICLE_KEYWORDS):
        return "vehicle"
    if repo == "eco-intent":
        return "flora"
    return "prop_structure"


def find_first(base: Path, patterns):
    for pat in patterns:
        hits = sorted(base.glob(pat))
        if hits:
            return hits[0].relative_to(base).as_posix()
    return None


def parse_yaml_scalar(text: str, key: str, default=None):
    m = re.search(rf'^\s*{re.escape(key)}:\s*"?([^"\r\n#]+)"?', text, re.M)
    return m.group(1).strip() if m else default


def build_plenum_manifest(repo: str, asset_dir: Path) -> dict:
    slug = asset_dir.name
    yaml_text = (asset_dir / "manifest.q42.yaml").read_text(encoding="utf-8", errors="replace")
    asset_class = classify_asset(repo, slug)
    asset_id = parse_yaml_scalar(yaml_text, '"@id"', f"https://ecopunk.org/entity/{repo}/{slug}")
    creator = parse_yaml_scalar(yaml_text, "dct:creator", "Timothy Charles Holborn")

    primary_10d = find_first(asset_dir, ["dist/*-pbr.10d", "dist/*.10d"]) or f"dist/{slug}.10d"
    lod0 = find_first(asset_dir, ["dist/lods/lod0.10d", "dist/*-skinned.10d", "dist/*.10d"]) or primary_10d
    lod1 = find_first(asset_dir, ["dist/lods/lod1.10d"]) or primary_10d
    lod2 = find_first(asset_dir, ["dist/lods/lod2.10d"]) or primary_10d
    qac = find_first(asset_dir, ["dist/*.qac"])
    emf = find_first(asset_dir, ["dist/*.emf"])
    m64 = find_first(asset_dir, ["dist/*.m64"])
    albedo = find_first(asset_dir, ["dist/*albedo*.png", "previews/*albedo*.png", "dist/*.png"]) or "dist/albedo.png"
    normal = find_first(asset_dir, ["dist/*normal*.png", "previews/*normal*.png"]) or "dist/normal.png"
    orm = find_first(asset_dir, ["dist/*orm*.png", "previews/*orm*.png"]) or "dist/orm.png"
    actuation = find_first(asset_dir, ["source/actuation.vibe", "source/controller.vibe"])
    taxon_q42 = find_first(asset_dir, ["dist/taxon.q42", "dist/index.q42", "dist/*.q42"]) or "dist/index.q42"

    is_fauna = asset_class == "fauna"
    is_flora = asset_class == "flora"
    is_vehicle = asset_class == "vehicle"
    is_prop = asset_class == "prop_structure"
    is_terrain = asset_class == "terrain_zone"

    affordances = []
    if is_fauna:
        affordances.append({"affordance_iri": "ecopunk:InspectableSpecimen", "max_concurrent": 4, "preconditions": []})
    elif is_flora:
        affordances.append({"affordance_iri": "ecopunk:EdiblePasture", "max_concurrent": 8, "preconditions": []})
    elif is_vehicle:
        affordances.append({"affordance_iri": "ecopunk:MovingVehicle", "max_concurrent": 4, "preconditions": []})
    elif is_prop:
        affordances.append({"affordance_iri": "ecopunk:ShelterCover", "max_concurrent": 8, "preconditions": []})
    else:
        affordances.append({"affordance_iri": "ecopunk:TraversableGround", "max_concurrent": 64, "preconditions": []})

    clips = {}
    if slug in ("macropus-giganteus", "wallabia-bicolor"):
        dur_walk = 1.333 if slug == "macropus-giganteus" else 1.100
        dur_hop = 0.667 if slug == "macropus-giganteus" else 0.567
        clips = {
            "rest":   {"duration_s": 4.800,    "looping": True, "propulsion_window": [0.00, 0.00], "stride_m": 0.00, "max_bank_rad": 0.00},
            "walk":   {"duration_s": dur_walk, "looping": True, "propulsion_window": [0.25, 0.68], "stride_m": 0.65, "max_bank_rad": 0.06},
            "active": {"duration_s": dur_hop,  "looping": True, "propulsion_window": [0.36, 0.96], "stride_m": 2.85, "max_bank_rad": 0.22},
        }
    elif is_fauna or is_vehicle:
        clips = {
            "rest":   {"duration_s": 3.600, "looping": True, "propulsion_window": [0.00, 0.00], "stride_m": 0.0, "max_bank_rad": 0.0},
            "active": {"duration_s": 1.200, "looping": True, "propulsion_window": [0.15, 0.85], "stride_m": 1.0, "max_bank_rad": 0.12},
        }

    return {
        "schema_version": "yaml-ld-q42/v2",
        "asset_schema": "hmc-asset-schema/v2",
        "@id": asset_id,
        "slug": slug,
        "source_repo": repo,
        "asset_class": asset_class,
        "spatial_topology": {
            "coordinate_frame": {"up": "+Y", "forward": "+Z", "units": "m", "pivot_convention": "base_centered_ground_contact"},
            "aabb_min_m": [-0.5, 0.0, -0.5],
            "aabb_max_m": [0.5, 1.5, 0.5],
            "bounding_sphere_m": 1.35 if is_fauna else (3.5 if is_vehicle else (2.5 if is_prop else 1.2)),
            "streaming": {"priority_weight": 0.85 if is_fauna else 0.70, "hlod_mergeable": is_flora or is_prop},
            "render_profiles": {
                "holo": {"entry": primary_10d, "section": "HOLO:0x0306", "harmonic_order_max": 12},
                "lod0": {"entry": lod0, "screen_px_min": 160},
                "lod1": {"entry": lod1, "screen_px_min": 64},
                "lod2": {"entry": lod2, "screen_px_min": 24},
                "impostor": {"entry": f"dist/lods/{slug}.impo", "oct_grid": [8, 8], "screen_px_min": 4},
            },
            "collision_hulls": {
                "simple": [{"shape": "capsule" if is_fauna else "box", "radius_m": 0.35, "half_height_m": 0.55}],
                "complex": {"entry": lod1, "purpose": ["ballistic_raycast", "foot_trace", "decal_projection"]},
            },
            "visibility_proxies": {
                "occlusion_blocker": lod2 if is_prop else None,
                "not_applicable_reason": None if is_prop else f"Non-occluder asset_class={asset_class}",
                "shadow_proxy": lod2,
                "sdf_gi_volume": {"entry": primary_10d, "section": "HOLO:0x0306"},
            },
        },
        "physics_matter": {
            "dynamics": {
                "body_type": "kinematic_articulated" if (is_fauna or is_vehicle) else "static",
                "mass_kg": 54.0 if slug == "macropus-giganteus" else (1200.0 if is_vehicle else 25.0),
                "friction_static": 0.75,
                "friction_dynamic": 0.58,
                "restitution": 0.05,
            },
            "surface_materials": [{"tag": f"ecopunk:Mat_{asset_class}", "traction": 0.70}],
            "fracture_destructibility": {
                "destructible": False,
                "not_applicable_reason": "Non-violent biosphere / commons preservation invariant",
            },
            "thermodynamics_weathering": {
                "thermal_emission_c": 36.2 if is_fauna else 22.0,
                "ignition_temp_c": 290.0 if is_flora else None,
                "wetness_porosity": 0.35,
                "accumulation_up_mask": True,
            },
        },
        "kinematics_animation": {
            "rig": {
                "section": "SKL1" if (is_fauna or is_vehicle) else "none",
                "joint_count": 28 if slug in ("macropus-giganteus", "wallabia-bicolor") else (12 if (is_fauna or is_vehicle) else 0),
                "root_joint_index": 0,
            },
            "ik_targets": [{"id": "ik_ground_contact", "mode": "terrain_plant"}] if is_fauna else [],
            "secondary_motion": {
                "spring_chains": [{"joints": ["ears", "wrists"], "stiffness": 16.0}] if is_fauna else [],
                "wind_hierarchy_vcol": "RGB_trunk_branch_leaf" if is_flora else None,
            },
            "state_graph": {"default_clip": "rest", "clips": clips},
            "not_applicable_reason": None if (is_fauna or is_flora or is_vehicle) else f"Static asset_class={asset_class}",
        },
        "interactions_affordances": {
            "trigger_volumes": [{"id": "trig_wake", "shape": "sphere", "radius_m": 28.0, "kind": "proximity_alert"}],
            "smart_object_slots": affordances,
            "state_machine": {
                "script_abi": "vibe:0.1/actuation-scalar" if actuation else "vibe:0.2/actor-soa",
                "controller": actuation or "source/actuation.vibe",
                "controller_vbc": f"dist/{slug}-actuation.vbc",
                "trust_principal": "SubscribedCommons",
            },
            "navigation_markup": {
                "navmesh_carve": "dynamic_obstacle" if (is_fauna or is_vehicle) else ("static_carve" if is_prop else "none"),
                "traversal_cost_multiplier": 1.0,
            },
        },
        "sensory_spectral_acoustic": {
            "surface_optical": {"albedo": albedo, "normal": normal, "orm": orm},
            "overlay_receivers": {"accepts_decals": is_prop or is_terrain, "blocks_precipitation": is_prop or is_fauna},
            "acoustic_profile": {
                "cues": [{"id": "cue.primary", "entry": qac or f"dist/{slug}.qac", "loudness_db_1m": 68.0}],
                "acoustic_material": {"absorption": 0.42, "transmission": 0.15, "diffraction": 0.30},
            },
            "non_visual_stimuli": {
                "emf_entry": emf or f"dist/{slug}-field.emf",
                "m64_entry": m64,
                "scent_radius_m": 30.0 if is_fauna else 5.0,
            },
        },
        "persistence_provenance": {
            "serialization": {"delta_fields": ["world_pos64", "yaw_rad", "state_id"], "dirty_bit_mask_bits": 16},
            "ecology_lifecycle": {"activity_schedule": "crepuscular" if is_fauna else "always"},
            "provenance_rights": {
                "creator": creator,
                "license_spdx": "CC-BY-NC-ND-4.0",
                "qecp_signature_alg": "ed25519+ml-dsa-87",
            },
            "inventory_yield": {"stowable": False, "inspection_lore_q42": taxon_q42},
        },
    }


def main():
    counts = {"total_migrated": 0, "by_repo": {}, "by_class": {}}
    migrated_paths = []
    for repo_name, root in ROOTS:
        if not root.is_dir():
            continue
        repo_count = 0
        for child in sorted(root.iterdir()):
            if not child.is_dir():
                continue
            if not (child / "manifest.q42.yaml").is_file():
                continue
            manifest = build_plenum_manifest(repo_name, child)
            out_path = child / "plenum-manifest.json"
            out_path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
            repo_count += 1
            counts["total_migrated"] += 1
            cls = manifest["asset_class"]
            counts["by_class"][cls] = counts["by_class"].get(cls, 0) + 1
            migrated_paths.append(str(out_path))
        counts["by_repo"][repo_name] = repo_count

    report_path = Path(__file__).with_name("plenum-migration-report.json")
    report_path.write_text(json.dumps({"summary": counts, "manifests": migrated_paths}, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(counts, indent=2))


if __name__ == "__main__":
    main()
