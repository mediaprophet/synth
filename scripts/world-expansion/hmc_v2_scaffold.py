#!/usr/bin/env python3
"""TW-00 templates: hmc-asset-schema/v2 plenum, 4-profile custodianship charter, actuation.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

Writes only when --dest is passed. Refuses global forbidden trees and refuses
to overwrite an existing sealed dist/. Does not invent a natural-person DID.
"""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

FORBIDDEN_PREFIXES = (
    Path(r"C:\github\webizen-website"),
    Path(r"C:\github\synth\src"),
    Path(r"C:\github\synth\target"),
    Path(r"C:\github\synth\target-studio"),
    Path(r"C:\github\hypermedia-production"),
    Path(r"C:\github\qualiaDB"),
    Path(r"C:\github\etalon"),
    Path(r"C:\github\Aether"),
    Path(r"C:\github\anatomy"),
    Path(r"C:\github\eco-intent\homo-sapiens"),
)


def _iri_slug(slug: str, domain: str) -> str:
    if domain == "biosphere":
        return f"https://ecopunk.org/entity/taxa/{slug}"
    return f"https://qualia.poiesis.org/entities/{slug}"


def render_plenum_manifest(
    slug: str,
    domain: str,
    asset_class: str,
    title: str,
    *,
    mass_kg: float = 25.0,
    joint_count: int = 12,
) -> dict:
    """Six-layer hmc-asset-schema/v2 document. domain is biosphere or made_world."""
    if domain not in {"biosphere", "made_world"}:
        raise ValueError("domain must be biosphere or made_world")
    source_repo = "eco-intent" if domain == "biosphere" else "poiesis"
    entity = _iri_slug(slug, domain)
    articulated = asset_class in {"fauna", "flora", "vehicle", "fungus"}
    return {
        "schema_version": "yaml-ld-q42/v2",
        "asset_schema": "hmc-asset-schema/v2",
        "@id": entity,
        "slug": slug,
        "title": title,
        "source_repo": source_repo,
        "asset_class": asset_class,
        "spatial_topology": {
            "coordinate_frame": {
                "up": "+Y",
                "forward": "+Z",
                "units": "m",
                "pivot_convention": "base_centered_ground_contact",
            },
            "aabb_min_m": [-0.5, 0.0, -0.5],
            "aabb_max_m": [0.5, 1.5, 0.5],
            "bounding_sphere_m": 1.5,
            "streaming": {"priority_weight": 0.7, "hlod_mergeable": asset_class == "prop_structure"},
            "render_profiles": {
                "holo": {"entry": f"dist/{slug}-pbr.10d", "section": "HOLO:0x0306", "harmonic_order_max": 12},
                "lod0": {"entry": "dist/lods/lod0.10d", "screen_px_min": 160},
                "lod1": {"entry": "dist/lods/lod1.10d", "screen_px_min": 64},
                "lod2": {"entry": "dist/lods/lod2.10d", "screen_px_min": 24},
                "impostor": {"entry": f"dist/lods/{slug}.impo", "oct_grid": [8, 8], "screen_px_min": 4},
            },
            "collision_hulls": {
                "simple": [{"shape": "capsule" if articulated else "box", "radius_m": 0.35, "half_height_m": 0.55}],
                "complex": {"entry": "dist/lods/lod1.10d", "purpose": ["foot_trace", "decal_projection"]},
            },
            "visibility_proxies": {
                "occlusion_blocker": None if articulated else "dist/lods/lod2.10d",
                "not_applicable_reason": None if not articulated else f"Non-occluder asset_class={asset_class}",
                "shadow_proxy": "dist/lods/lod2.10d",
                "sdf_gi_volume": {"entry": f"dist/{slug}-pbr.10d", "section": "HOLO:0x0306"},
            },
        },
        "physics_matter": {
            "dynamics": {
                "body_type": "kinematic_articulated" if articulated else "static",
                "mass_kg": mass_kg,
                "friction_static": 0.75,
                "friction_dynamic": 0.58,
                "restitution": 0.05,
            },
            "surface_materials": [{"tag": f"ecopunk:Mat_{asset_class}", "traction": 0.7}],
            "fracture_destructibility": {
                "destructible": False,
                "not_applicable_reason": "Non-violent commons preservation invariant",
            },
            "thermodynamics_weathering": {
                "thermal_emission_c": 36.0 if asset_class == "fauna" else 22.0,
                "ignition_temp_c": None,
                "wetness_porosity": 0.35,
                "accumulation_up_mask": True,
            },
        },
        "kinematics_animation": {
            "rig": {"section": "SKL2", "joint_count": joint_count, "root_joint_index": 0},
            "ik_targets": [{"id": "ik_ground_contact", "mode": "terrain_plant"}] if articulated else [],
            "secondary_motion": {"spring_chains": [], "wind_hierarchy_vcol": None},
            "state_graph": {
                "default_clip": "rest_alert",
                "clips": {
                    "rest_alert": {"duration_s": 4.0, "looping": True, "stride_m": 0.0},
                    "active": {"duration_s": 1.2, "looping": True, "stride_m": 0.6},
                },
            },
            "not_applicable_reason": None,
        },
        "interactions_affordances": {
            "trigger_volumes": [
                {"id": "trig_proximity_wake", "shape": "sphere", "radius_m": 28.0, "kind": "proximity_alert"}
            ],
            "smart_object_slots": [
                {
                    "affordance_iri": "ecopunk:InspectableSpecimen" if domain == "biosphere" else "poiesis:EnterablePortal",
                    "max_concurrent": 4,
                    "preconditions": [],
                }
            ],
            "state_machine": {
                "script_abi": "vibe:0.1/actuation-scalar",
                "controller": "source/actuation.vibe",
                "trust_principal": "PermissiveCommons",
            },
            "navigation_markup": {"navmesh_carve": "dynamic_obstacle", "traversal_cost_multiplier": 1.0},
            "eont_section": "EONT:SectionType=17",
        },
        "sensory_spectral_acoustic": {
            "surface_optical": {
                "albedo": f"dist/{slug}-albedo.png",
                "normal": f"dist/{slug}-normal.png",
                "orm": f"dist/{slug}-orm.png",
            },
            "acoustic_profile": {
                "cues": [{"id": "cue.primary", "entry": f"dist/{slug}-cue.qac", "loudness_db_1m": 62.0}],
            },
            "non_visual_stimuli": {
                "emf_entry": f"dist/{slug}-field.emf",
                "m64_entry": f"dist/{slug}-material.m64" if domain == "made_world" else f"dist/{slug}-substrate.m64",
            },
        },
        "persistence_provenance": {
            "serialization": {"delta_fields": ["world_pos64", "yaw_rad", "state_id"], "dirty_bit_mask_bits": 16},
            "provenance_rights": {
                "creator": "Timothy Charles Holborn",
                "license_spdx": "CC-BY-NC-ND-4.0",
                "human_rights_note": "UDHR Article 27(2) and ICESCR Article 15(1)(c); Permissive Commons",
            },
            "historical_epoch_clock": {"valid_from_year": 2013, "valid_to_year": 2026},
            "inventory_yield": {
                "stowable": False,
                "inspection_lore_q42": "dist/taxon.q42" if domain == "biosphere" else "dist/artefact.q42",
            },
        },
    }


def render_custodianship_charter_n3(slug: str, domain: str, title: str) -> str:
    """Four custodianship profiles. REQ-CIVICS-001 separates government civic from people-led civics."""
    entity = _iri_slug(slug, domain)
    body = f"""@prefix charter: <https://qualia.poiesis.org/charter/> .
@prefix spc: <https://ecopunk.org/ontology/permissive-commons#> .
@prefix dct: <http://purl.org/dc/terms/> .
@prefix poiesis: <https://qualia.poiesis.org/ontology#> .

# {title} — 4-profile Custodianship Charter
# REQ-CIVICS-001: "civic" names a public institution of government.
# "civics" names people-led practice. A model may depict either; the active
# profile says which one applies. No profile places one person above another.

<{entity}> a charter:CustodialArtefact ;
    dct:title "{title}" ;
    charter:hasProfile <{entity}#profile-natural-person> ,
        <{entity}#profile-community-steward> ,
        <{entity}#profile-public-institution> ,
        <{entity}#profile-permissive-commons> ;
    charter:requirement <https://qualia.poiesis.org/req/REQ-CIVICS-001> ;
    charter:epochValidFrom 2013 ;
    charter:epochValidTo 2026 .

<{entity}#profile-natural-person> a charter:CustodianshipProfile ;
    charter:profileIndex 1 ;
    charter:holderClass charter:NaturalPerson ;
    charter:protects charter:HumanDignity, charter:HumanAgency, charter:MoralRights, charter:Selfhood ;
    charter:legalBasis "UDHR Article 27(2); ICESCR Article 15(1)(c)" ;
    charter:note "Natural persons keep moral rights. This profile does not mint a personal identifier." .

<{entity}#profile-community-steward> a charter:CustodianshipProfile ;
    charter:profileIndex 2 ;
    charter:holderClass charter:CommunitySteward ;
    charter:protects charter:Custodianship, spc:PermissiveCommons ;
    charter:note "Showground trusts, campus communities, and local associations may steward this model." .

<{entity}#profile-public-institution> a charter:CustodianshipProfile ;
    charter:profileIndex 3 ;
    charter:holderClass charter:PublicInstitution ;
    charter:civicVersusCivics "REQ-CIVICS-001" ;
    charter:note "Government civic buildings stay distinct from people-led civics. Name the active reading in the story capsule." .

<{entity}#profile-permissive-commons> a charter:CustodianshipProfile ;
    charter:profileIndex 4 ;
    charter:holderClass spc:PermissiveCommons ;
    dct:license <https://creativecommons.org/licenses/by-nc-nd/4.0/> ;
    charter:note "Public reuse under the Permissive Commons and CC BY-NC-ND 4.0. No residential coordinates." .
"""
    if domain == "made_world":
        body += f"""
# DOM-AX-1: manufactured models expose sockets. They do not bake organisms.
<{entity}> poiesis:hasPlantingSocket <{entity}#socket-planting-aref> ;
    poiesis:hasStockingSocket <{entity}#socket-stocking-aref> .
"""
    return body


def render_actuation_vibe(slug: str, domain: str, asset_class: str) -> str:
    entity = _iri_slug(slug, domain)
    return f"""import "vibe:0.1/math" as math;
requires [capability("capability.invoke")];

// {slug} runtime actuation ({domain} / {asset_class})
// Hooks: on_spawn, on_tick, on_trigger, on_macro, summarize_observation.

pure fn clamp(x: f64, lo: f64, hi: f64) -> f64 {{
    if x < lo {{ return lo; }}
    if x > hi {{ return hi; }}
    return x;
}}

pure fn on_spawn(terrain_y: f64, epoch_year: f64) {{
    return {{
        entity_iri: "{entity}",
        domain: "{domain}",
        grounded_datum_y_m: terrain_y,
        mechanism_state: "rest_alert",
        epoch_year: clamp(epoch_year, 2013.0, 2026.0),
        non_violent: true
    }};
}}

pure fn on_tick(speed_ms: f64, time_s: f64, wind_ms: f64) {{
    let two_pi = 6.283185307179586;
    let breath = 0.5 + 0.5 * math.sin(two_pi * 0.35 * time_s);
    let sway = 0.04 * clamp(wind_ms, 0.0, 18.0) * math.sin(two_pi * 0.25 * time_s);
    let gait = clamp(speed_ms / 1.5, 0.0, 1.0);
    return {{
        morph_respiratory_or_service: breath,
        morph_wind_or_suspension: sway,
        clip_weight_rest: 1.0 - gait,
        clip_weight_active: gait
    }};
}}

pure fn on_trigger(trigger_id: f64, distance_m: f64) {{
    let proximity = if distance_m < 28.0 {{ 1.0 }} else {{ 0.0 }};
    return {{
        trigger_id: trigger_id,
        proximity_wake: proximity,
        yield_or_open: proximity,
        non_violent: true
    }};
}}

pure fn on_macro(macro_id: f64, season_01: f64) {{
    return {{
        macro_id: macro_id,
        season_01: clamp(season_01, 0.0, 1.0),
        phenology_or_epoch_blend: clamp(season_01, 0.0, 1.0)
    }};
}}

pure fn summarize_observation(satiety_or_load_01: f64, visitors: f64) {{
    return {{
        entity_iri: "{entity}",
        asset_class: "{asset_class}",
        load_01: clamp(satiety_or_load_01, 0.0, 1.0),
        visitor_count: visitors,
        summary: "{slug} nominal; SKL2 rig, EONT triggers, and GTOP sockets addressable"
    }};
}}

let sample_spawn = on_spawn(0.0, 2024.0);
let sample_tick = on_tick(0.4, 1.2, 2.0);
let sample_trigger = on_trigger(1.0, 12.0);
let sample_macro = on_macro(1.0, 0.5);
let sample_summary = summarize_observation(0.7, 1.0);
"""


def render_claims(slug: str, work_packet: str) -> dict:
    return {
        "schema": "ecopunk.model-completion-claims/v1",
        "subject_id": f"urn:qualia:asset:{slug}",
        "work_packet": work_packet,
        "enforcement_mode": "advisory",
        "human_review_status": "unreviewed_publish_as_is",
        "promoted_by_did": None,
        "non_violent": True,
        "open_obligations": [
            "Human visual review of previews remains open.",
            "No natural-person identifier is asserted by this scaffold.",
        ],
    }


def render_manifest_yaml(slug: str, domain: str, title: str) -> str:
    entity = _iri_slug(slug, domain)
    kind = "taxon" if domain == "biosphere" else "artefact"
    return f"""schema: "yaml-ld-q42/v2"
"@id": "{entity}"
"@type": "HypermediaAssetManifest"
name: "{slug}"
slug: "{slug}"
title: "{title}"
domain: "{domain}"
fiction: false
export_ai_tools: true
dcterms:title: "{title}"
dcterms:creator: "Timothy Charles Holborn"
dcterms:license: "CC-BY-NC-ND-4.0"
human_rights_governance:
  agreement_basis: "Permissive Commons and UDHR Article 27(2) / ICESCR Article 15(1)(c)"
  moral_rights_protected: true
computational_strata:
  L0: "continuum_contact_ground_or_plinth_m64"
  L1: "skl2_articulated_joint_tree"
  L2: "soft_tissue_or_mechanism_mrp1"
  L3: "material_chemistry_bsdf"
  L4: "cellular_or_service_hygiene_layer"
  L5: "ecological_or_civic_socket_graph"
  L6_QuantumPhysics: "principled_bsdf_photonic_pbr_and_emf_coupling"
artifacts:
  hmc: "dist/{slug}.hmc"
  primary_10d: "dist/{slug}-pbr.10d"
  gtop_q42: "dist/{slug}-gtop.q42"
  lore_q42: "dist/{kind}.q42"
"""


def _dest_allowed(dest: Path) -> None:
    resolved = dest.resolve()
    for prefix in FORBIDDEN_PREFIXES:
        try:
            resolved.relative_to(prefix.resolve())
        except ValueError:
            continue
        raise SystemExit(f"refusing to write under forbidden path {prefix}")
    if (dest / "dist").is_dir() and any((dest / "dist").glob("*.10d")):
        raise SystemExit(f"refusing to overwrite sealed dist/ in {dest}")


def write_scaffold(dest: Path, slug: str, domain: str, asset_class: str, title: str, work_packet: str) -> list[Path]:
    _dest_allowed(dest)
    files = {
        dest / "plenum-manifest.json": json.dumps(
            render_plenum_manifest(slug, domain, asset_class, title), indent=2
        ) + "\n",
        dest / "ontology" / "custodianship-charter.n3": render_custodianship_charter_n3(slug, domain, title),
        dest / "source" / "actuation.vibe": render_actuation_vibe(slug, domain, asset_class),
        dest / "dossier" / "claims.json": json.dumps(render_claims(slug, work_packet), indent=2) + "\n",
        dest / "manifest.q42.yaml": render_manifest_yaml(slug, domain, title),
    }
    written = []
    for path, text in files.items():
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
        written.append(path)
    return written


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Write hmc-asset-schema/v2 scaffold templates")
    parser.add_argument("--slug", required=True)
    parser.add_argument("--domain", required=True, choices=("biosphere", "made_world"))
    parser.add_argument("--asset-class", default="prop_structure")
    parser.add_argument("--title", default="")
    parser.add_argument("--work-packet", default="TW-scaffold")
    parser.add_argument("--dest", type=Path, required=True)
    args = parser.parse_args(argv)
    title = args.title or args.slug
    written = write_scaffold(args.dest, args.slug, args.domain, args.asset_class, title, args.work_packet)
    for path in written:
        print(path)
    return 0


if __name__ == "__main__":
    sys.exit(main())
