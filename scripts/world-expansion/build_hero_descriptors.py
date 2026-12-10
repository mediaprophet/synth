#!/usr/bin/env python3
"""Build Buddy Companion Profile and 4 Drivable Era Vehicle Descriptors (WP-B).

Copyright (c) 2026 Timothy Charles Holborn
License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC-BY-NC-ND-4.0) / Permissive Commons
Moral rights reserved (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

Reads ground-truth metadata from:
  - C:/github/synth/production/colab-neural/skl1-rig-manifest.json
  - C:/github/webizen-website/production/cotter-drive/scene.json
  - C:/github/synth/scripts/world-expansion/vehicles/*.json
  - On-disk Cotter .10d files under C:/github/webizen-website/production/cotter-drive/assets/

Writes:
  - C:/github/webizen-website/production/cotter-drive/buddy-companion-profile.json
  - C:/github/webizen-website/production/cotter-drive/era-fleet-descriptors.json
  - C:/github/webizen-website/production/world-expansion-neural/buddy-companion-profile.json
  - C:/github/webizen-website/production/world-expansion-neural/era-fleet-descriptors.json
"""
from __future__ import annotations

import hashlib
import json
import math
import shutil
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

SYNTH_ROOT = Path(r"C:\github\synth")
WEBSITE_ROOT = Path(r"C:\github\webizen-website")
RIG_MANIFEST_PATH = SYNTH_ROOT / "production" / "colab-neural" / "skl1-rig-manifest.json"
COTTER_DIR = WEBSITE_ROOT / "production" / "cotter-drive"
SCENE_PATH = COTTER_DIR / "scene.json"
NEURAL_PUB_DIR = WEBSITE_ROOT / "production" / "world-expansion-neural"
LEGACY_VEHICLES_DIR = SYNTH_ROOT / "scripts" / "world-expansion" / "vehicles"

COPYRIGHT_NOTICE = "Copyright (c) 2026 Timothy Charles Holborn"
LICENSE_SPDX = "CC-BY-NC-ND-4.0"
LICENSE_FAMILY = "Permissive Commons"
MORAL_RIGHTS_REF = "UDHR Article 27(2) / ICESCR Article 15(1)(c)"

BUDDY_SLUG = "canis-lupus-familiaris-border-collie"
BUDDY_SCENE_ID = "cotter-buddy-border-collie"

ERA_VEHICLE_SLUGS = [
    ("peugeot-306-cabriolet-red", "cotter-peugeot-306-cabriolet-red"),
    ("subaru-liberty-wagon-1996-white", "cotter-subaru-liberty-wagon-1996-white"),
    ("volvo-xc70-2006-grey", "cotter-volvo-xc70-2006-grey"),
    ("audi-a4-avant-2009-silver", "cotter-audi-a4-avant-2009-silver"),
]

QUADRUPED_SKL1_JOINTS = [
    "urn:webizen:quadruped:joint:root",
    "urn:webizen:quadruped:joint:spine",
    "urn:webizen:quadruped:joint:neck",
    "urn:webizen:quadruped:joint:head",
    "urn:webizen:quadruped:joint:tail",
    "urn:webizen:quadruped:joint:leg_fl",
    "urn:webizen:quadruped:joint:leg_fr",
    "urn:webizen:quadruped:joint:leg_bl",
    "urn:webizen:quadruped:joint:leg_br",
]

VEHICLE_SKL1_JOINTS = [
    "urn:webizen:vehicle:joint:chassis",
    "urn:webizen:vehicle:joint:wheel_fl",
    "urn:webizen:vehicle:joint:wheel_fr",
    "urn:webizen:vehicle:joint:wheel_rl",
    "urn:webizen:vehicle:joint:wheel_rr",
    "urn:webizen:vehicle:joint:suspension",
]


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def verify_cotter_asset(
    slug: str,
    scene_id: str,
    rig_by_slug: dict[str, dict[str, Any]],
    scene_by_id: dict[str, dict[str, Any]],
) -> dict[str, Any]:
    if slug not in rig_by_slug:
        raise KeyError(f"Slug '{slug}' missing from {RIG_MANIFEST_PATH}")
    if scene_id not in scene_by_id:
        raise KeyError(f"Scene asset '{scene_id}' missing from {SCENE_PATH}")

    rig_entry = rig_by_slug[slug]
    scene_entry = scene_by_id[scene_id]
    rel_url = scene_entry["url"]
    disk_path = WEBSITE_ROOT / rel_url.lstrip("/")
    if not disk_path.is_file():
        raise FileNotFoundError(f"Cotter .10d asset not found on disk: {disk_path}")

    actual_sha = sha256_file(disk_path)
    actual_bytes = disk_path.stat().st_size

    if actual_sha != scene_entry["sha256"]:
        raise ValueError(
            f"SHA-256 mismatch for {scene_id}: disk={actual_sha} scene.json={scene_entry['sha256']}"
        )
    if actual_sha != rig_entry["sha256"]:
        raise ValueError(
            f"SHA-256 mismatch for {slug}: disk={actual_sha} skl1-rig-manifest={rig_entry['sha256']}"
        )
    if actual_bytes != rig_entry["bytes"]:
        raise ValueError(
            f"Byte length mismatch for {slug}: disk={actual_bytes} manifest={rig_entry['bytes']}"
        )

    return {
        "scene_asset_id": scene_id,
        "cotter_10d_url": rel_url,
        "world_expansion_10d_url": f"/production/world-expansion-neural/{slug}/output-archetype.10d",
        "sha256": actual_sha,
        "bytes": actual_bytes,
        "vertices": rig_entry["vertices"],
        "domain": rig_entry["domain"],
        "skl1_archetype": rig_entry["archetype"],
        "skl1_joint_count": rig_entry["joints"],
        "skl1_clips": list(rig_entry["clips"]),
        "placements": scene_entry.get("placements", []),
    }


def ackermann_bounds(wheelbase_m: float, track_m: float, max_outer_deg: float) -> dict[str, Any]:
    """Compute physical Ackermann inner/outer steering angles and turning circle."""
    outer_rad = math.radians(max_outer_deg)
    # Turning radius to rear-axle center from outer front wheel geometry:
    # tan(delta_outer) = L / (R + T/2) => R = L / tan(delta_outer) - T/2
    r_center = wheelbase_m / math.tan(outer_rad) - 0.5 * track_m
    inner_rad = math.atan2(wheelbase_m, max(r_center - 0.5 * track_m, 0.5))
    inner_deg = math.degrees(inner_rad)
    # Kerb-to-kerb turning diameter approximated from outer front wheel arc
    outer_front_r = math.hypot(r_center + 0.5 * track_m, wheelbase_m)
    return {
        "geometry": "ackermann_front_axle",
        "max_outer_wheel_deg": round(max_outer_deg, 2),
        "max_inner_wheel_deg": round(inner_deg, 2),
        "max_outer_wheel_rad": round(outer_rad, 4),
        "max_inner_wheel_rad": round(inner_rad, 4),
        "min_turning_radius_m": round(outer_front_r, 2),
        "kerb_to_kerb_diameter_m": round(2.0 * outer_front_r, 2),
        "steering_wheel_lock_to_lock_turns": 2.9,
        "high_speed_steer_clamp_deg_at_100kmh": 6.5,
    }


def build_buddy_profile(
    generated_at: str,
    verified: dict[str, Any],
) -> dict[str, Any]:
    base_iri = f"https://ecopunk.org/entity/taxa/{BUDDY_SLUG}"
    return {
        "schema": "webizen.companion-profile/v1",
        "generated_at": generated_at,
        "copyright": COPYRIGHT_NOTICE,
        "license": LICENSE_SPDX,
        "license_family": LICENSE_FAMILY,
        "moral_rights": MORAL_RIGHTS_REF,
        "companion_did": "did:q42:companion:buddy",
        "slug": BUDDY_SLUG,
        "taxon_iri": base_iri,
        "display_name": "Buddy",
        "scientific_name": "Canis lupus familiaris",
        "vernacular_name": "Border Collie, short coat",
        "domestication_status": "companion",
        "non_violent": True,
        "biometrics": {
            "withers_height_m": 0.51,
            "body_length_m": 0.58,
            "mass_kg": 19.0,
            "core_body_temp_c": 38.5,
            "ground_contact": "y=0.0",
            "coat_markings": [
                "short-haired black primary coat",
                "symmetrical white cranial blaze",
                "white chest brisket bib",
                "asymmetric left-neck white ruff",
                "white foreleg socks",
                "white tail tip",
                "amber irises",
            ],
        },
        "asset": {
            "scene_asset_id": verified["scene_asset_id"],
            "cotter_10d_url": verified["cotter_10d_url"],
            "world_expansion_10d_url": verified["world_expansion_10d_url"],
            "sha256": verified["sha256"],
            "bytes": verified["bytes"],
            "vertices": verified["vertices"],
            "container_format": "holographic-10d-v2",
            "holo_section": "0x0306",
            "cotter_placements": verified["placements"],
        },
        "rig": {
            "skl1_runtime": {
                "section": "SKL1",
                "archetype": verified["skl1_archetype"],
                "joint_count": verified["skl1_joint_count"],
                "joints": QUADRUPED_SKL1_JOINTS,
                "clips": verified["skl1_clips"],
                "clip_duration_s": 1.2,
                "keyframe_count": 9,
                "clip_role_map": {
                    "idle": "rest",
                    "approach": "walk",
                    "trot": "active",
                    "play_bow_herding": "play",
                },
            },
            "skl2_authoring": {
                "section": "SKL2",
                "joint_count": 32,
                "root_joint_iri": f"{base_iri}#joint_pelvis_root",
                "head_joint_iri": f"{base_iri}#joint_cranium",
                "jaw_joint_iri": f"{base_iri}#joint_mandible_jaw",
                "tail_chain": [f"joint_tail_{i}" for i in range(1, 6)],
                "ear_chains": {
                    "left": ["joint_ear_l_base", "joint_ear_l_tip"],
                    "right": ["joint_ear_r_base", "joint_ear_r_tip"],
                },
                "secondary_xpbd_bodies": [
                    {"id": "ear_l", "rest_pos_m": [-0.11, 0.42, 0.36], "radius_m": 0.03, "inv_mass": 8.0},
                    {"id": "ear_r", "rest_pos_m": [0.11, 0.42, 0.36], "radius_m": 0.03, "inv_mass": 8.0},
                    {"id": "collar_tag", "rest_pos_m": [-0.016, 0.185, 0.308], "radius_m": 0.015, "inv_mass": 12.0},
                ],
                "nla_clips": [
                    "BuddyHerdingCrouch",
                    "BuddyGoldenHourSmile",
                    "AttentiveTrailTrot",
                    "JoyfulCanter",
                    "CabrioletShotgunRide",
                    "WagonTailgatePerch",
                    "CampChairRest",
                    "FriendlyHeadTiltGreet",
                ],
                "source_repo": "C:/github/eco-intent/canis-lupus-familiaris-border-collie",
            },
        },
        "ik_targets": {
            "mode": "terrain_plant",
            "solver": "two_bone_ik",
            "ground_contact_y_m": 0.0,
            "raycast_up_offset_m": 0.35,
            "raycast_down_depth_m": 0.45,
            "max_terrain_slope_deg": 38.0,
            "pelvis_drop_compensation": True,
            "paws": [
                {
                    "id": "paw_fl",
                    "skl1_joint": "urn:webizen:quadruped:joint:leg_fl",
                    "skl2_effector_iri": f"{base_iri}#joint_paw_fl",
                    "root_m": [-0.066, 0.18, 0.28],
                    "rest_target_m": [-0.074, 0.0, 0.47],
                    "pole_m": [0.0, 1.0, 0.2],
                    "upper_length_m": 0.12,
                    "lower_length_m": 0.16,
                    "plant_mode": "terrain_plant",
                },
                {
                    "id": "paw_fr",
                    "skl1_joint": "urn:webizen:quadruped:joint:leg_fr",
                    "skl2_effector_iri": f"{base_iri}#joint_paw_fr",
                    "root_m": [0.066, 0.18, 0.28],
                    "rest_target_m": [0.074, 0.0, 0.47],
                    "pole_m": [0.0, 1.0, 0.2],
                    "upper_length_m": 0.12,
                    "lower_length_m": 0.16,
                    "plant_mode": "terrain_plant",
                },
                {
                    "id": "paw_hl",
                    "skl1_joint": "urn:webizen:quadruped:joint:leg_bl",
                    "skl2_effector_iri": f"{base_iri}#joint_paw_hl",
                    "root_m": [-0.070, 0.16, -0.04],
                    "rest_target_m": [-0.052, 0.0, -0.20],
                    "pole_m": [0.0, 1.0, -0.2],
                    "upper_length_m": 0.14,
                    "lower_length_m": 0.16,
                    "plant_mode": "terrain_plant",
                },
                {
                    "id": "paw_hr",
                    "skl1_joint": "urn:webizen:quadruped:joint:leg_br",
                    "skl2_effector_iri": f"{base_iri}#joint_paw_hr",
                    "root_m": [0.070, 0.16, -0.04],
                    "rest_target_m": [0.052, 0.0, -0.20],
                    "pole_m": [0.0, 1.0, -0.2],
                    "upper_length_m": 0.14,
                    "lower_length_m": 0.16,
                    "plant_mode": "terrain_plant",
                },
            ],
        },
        "morph_cues": {
            "BuddyHerdingCrouch": {
                "nla_strip": "BuddyHerdingCrouch",
                "skl1_fallback_clip": "play",
                "duration_s": 1.2,
                "blend_mode": "replace",
                "transition": "sine",
                "pelvis_offset_start_m": [0.0, 0.24, 0.0],
                "pelvis_offset_end_m": [0.0, 0.22, 0.02],
                "mrp1_weights": {
                    "morph_HerdingEyeLock": 1.0,
                    "morph_EarAlertForward": 0.85,
                    "morph_sniff_nostril_flare": 0.35,
                },
                "trigger_iri": f"{base_iri}#trigger_herding_eye_crouch",
                "trigger_radius_m": 6.0,
            },
            "BuddyGoldenHourSmile": {
                "nla_strip": "BuddyGoldenHourSmile",
                "skl1_fallback_clip": "rest",
                "duration_s": 1.4,
                "blend_mode": "add",
                "transition": "sine",
                "head_offset_start_m": [0.0, 0.0, 0.0],
                "head_offset_end_m": [0.0, 0.04, 0.02],
                "mrp1_weights": {
                    "morph_HappySmilePant": 1.0,
                    "morph_EarRelaxAirplane": 0.90,
                    "morph_breath_ribcage_expand": 0.55,
                },
                "trigger_iri": f"{base_iri}#trigger_greet_visitor",
                "trigger_radius_m": 12.0,
                "solar_elevation_preference_deg": [4.0, 22.0],
            },
            "mrp1_targets": [
                f"{base_iri}#morph_HappySmilePant",
                f"{base_iri}#morph_HerdingEyeLock",
                f"{base_iri}#morph_EarAlertForward",
                f"{base_iri}#morph_EarRelaxAirplane",
                f"{base_iri}#morph_sniff_nostril_flare",
                f"{base_iri}#morph_breath_ribcage_expand",
            ],
        },
        "gaze_and_proxemics": {
            "gaze_origin_socket": "socket_eye_gaze_origin",
            "gaze_max_yaw_deg": 55.0,
            "gaze_max_pitch_deg": 32.0,
            "gaze_engage_radius_m": 12.0,
            "eye_lock_radius_m": 6.0,
            "greet_radius_m": 12.0,
            "play_radius_m": 6.0,
            "heel_follow_min_m": 1.2,
            "heel_follow_max_m": 3.5,
            "camp_perimeter_trot_radius_m": 12.0,
            "vehicle_board_prompt_radius_m": 3.0,
            "camp_settle_idle_timeout_s": 25.0,
            "activity_window": "diurnal_crepuscular",
            "home_anchor": "field_studio_camp_pad",
            "behaviour_ruleset_n3": "/production/world-expansion-neural/behaviours.n3",
        },
        "riding_sockets": {
            "self_sockets": [
                {
                    "id": "socket_collar_tag",
                    "iri": f"{base_iri}#socket_collar_tag",
                    "local_position_m": [-0.016, 0.185, 0.308],
                },
                {
                    "id": "socket_vehicle_seat_anchor",
                    "iri": f"{base_iri}#socket_vehicle_seat_anchor",
                    "local_position_m": [0.0, 0.24, -0.12],
                },
                {
                    "id": "socket_eye_gaze_origin",
                    "iri": f"{base_iri}#socket_eye_gaze_origin",
                    "local_position_m": [0.0, 0.365, 0.545],
                },
            ],
            "vehicle_mount_sockets": [
                {
                    "socket_id": "socket_passenger_buddy",
                    "nla_pose": "CabrioletShotgunRide",
                    "skl1_clip": "rest",
                    "morph_cue": "BuddyGoldenHourSmile",
                    "compatible_vehicles": [
                        "peugeot-306-cabriolet-red",
                        "subaru-liberty-wagon-1996-white",
                        "volvo-xc70-2006-grey",
                        "audi-a4-avant-2009-silver",
                    ],
                    "priority_for": ["peugeot-306-cabriolet-red"],
                },
                {
                    "socket_id": "socket_wagon_dog_bay",
                    "nla_pose": "WagonTailgatePerch",
                    "skl1_clip": "rest",
                    "morph_cue": "BuddyGoldenHourSmile",
                    "compatible_vehicles": [
                        "subaru-liberty-wagon-1996-white",
                        "volvo-xc70-2006-grey",
                        "audi-a4-avant-2009-silver",
                    ],
                    "priority_for": [
                        "subaru-liberty-wagon-1996-white",
                        "volvo-xc70-2006-grey",
                        "audi-a4-avant-2009-silver",
                    ],
                },
            ],
        },
        "triggers": [
            "trigger_companion_follow",
            "trigger_board_vehicle_socket",
            "trigger_camp_settle",
            "trigger_herding_eye_crouch",
            "trigger_greet_visitor",
        ],
    }


def build_era_fleet_descriptors(
    generated_at: str,
    rig_by_slug: dict[str, dict[str, Any]],
    scene_by_id: dict[str, dict[str, Any]],
) -> dict[str, Any]:
    vehicle_specs: dict[str, dict[str, Any]] = {
        "peugeot-306-cabriolet-red": {
            "era_order": 1,
            "title": "1998 Peugeot 306 Cabriolet (Metallic Crimson, Pininfarina)",
            "make": "Peugeot",
            "coachbuilder": "Pininfarina",
            "model": "306 Cabriolet",
            "era_year": 1998,
            "body_style": "two_door_cabriolet",
            "paint": "metallic-crimson-red",
            "drivetrain": "FWD",
            "drive_hand": "right_hand_drive",
            "length_m": 4.17,
            "width_m": 1.68,
            "height_m": 1.22,
            "height_roof_up_m": 1.355,
            "wheelbase_m": 2.58,
            "track_width_m": 1.52,
            "ground_clearance_m": 0.13,
            "tyre_radius_m": 0.289,
            "mass_kg": 1210.0,
            "max_outer_steer_deg": 32.5,
            "max_speed_kmh": 198.0,
            "power_kw": 99.0,
            "suspension_travel_m": 0.14,
            "special_features": {
                "articulated_folding_soft_top": {
                    "mechanism": "four_bar_electro_hydraulic_soft_top_with_horseshoe_tonneau",
                    "default_state": "top_down",
                    "cycle_duration_s": 14.0,
                    "toggle_trigger": "trigger_toggle_cabriolet_roof",
                    "skl2_clip": "SoftTopFoldUnfold",
                    "max_operating_speed_kmh": 0.0,
                },
                "fwd_handling": {
                    "front_torque_bias": 1.0,
                    "rear_torque_bias": 0.0,
                    "passive_rear_steer_bushings": True,
                },
            },
            "tow_hitch": {
                "equipped": False,
                "braked_capacity_kg": 0,
                "unbraked_capacity_kg": 0,
                "ball_download_kg": 0,
            },
            "sockets": {
                "socket_driver_tim_v4": {
                    "supported": True,
                    "local_position_m": [0.36, 0.52, -0.18],
                    "facing": "+Z",
                    "seat_role": "driver_rhd",
                },
                "socket_passenger_buddy": {
                    "supported": True,
                    "local_position_m": [-0.36, 0.54, -0.14],
                    "facing": "+Z",
                    "seat_role": "front_passenger_shotgun",
                    "companion_pose": "CabrioletShotgunRide",
                },
                "socket_wagon_dog_bay": {
                    "supported": False,
                    "reason": "Two-door cabriolet with enclosed boot and soft-top stowage well; Buddy rides in socket_passenger_buddy.",
                },
                "socket_tow_hitch": {
                    "supported": False,
                    "reason": "Cabriolet touring chassis without tow hitch.",
                },
            },
        },
        "subaru-liberty-wagon-1996-white": {
            "era_order": 2,
            "title": "1996 Subaru Liberty BG Touring Wagon (Glacier White)",
            "make": "Subaru",
            "model": "Liberty Wagon BG",
            "generation": "second-generation BG touring wagon",
            "era_year": 1996,
            "body_style": "touring_wagon",
            "paint": "glacier-white-black-rub-strips",
            "drivetrain": "AWD",
            "drive_hand": "right_hand_drive",
            "length_m": 4.61,
            "width_m": 1.70,
            "height_m": 1.60,
            "wheelbase_m": 2.63,
            "track_width_m": 1.56,
            "ground_clearance_m": 0.16,
            "tyre_radius_m": 0.308,
            "mass_kg": 1420.0,
            "max_outer_steer_deg": 33.5,
            "max_speed_kmh": 195.0,
            "power_kw": 94.0,
            "suspension_travel_m": 0.17,
            "special_features": {
                "opening_tailgate": {
                    "hinge_axis": "roof_rear_transverse",
                    "max_open_angle_deg": 88.0,
                    "toggle_trigger": "trigger_open_tailgate_camp_setup",
                    "skl2_clip": "TailgateCampOpenClose",
                    "fold_flat_cargo_bay": True,
                },
                "symmetrical_awd": {
                    "front_torque_bias": 0.50,
                    "rear_torque_bias": 0.50,
                    "boxer_low_cg": True,
                },
            },
            "tow_hitch": {
                "equipped": True,
                "braked_capacity_kg": 1200,
                "unbraked_capacity_kg": 500,
                "ball_download_kg": 120,
            },
            "sockets": {
                "socket_driver_tim_v4": {
                    "supported": True,
                    "local_position_m": [0.37, 0.58, -0.05],
                    "facing": "+Z",
                    "seat_role": "driver_rhd",
                },
                "socket_passenger_buddy": {
                    "supported": True,
                    "local_position_m": [-0.37, 0.58, -0.05],
                    "facing": "+Z",
                    "seat_role": "front_passenger",
                    "companion_pose": "CabrioletShotgunRide",
                },
                "socket_wagon_dog_bay": {
                    "supported": True,
                    "local_position_m": [0.0, 0.64, -1.42],
                    "facing": "+Z",
                    "seat_role": "rear_cargo_dog_bay",
                    "companion_pose": "WagonTailgatePerch",
                    "requires_tailgate_for_boarding": True,
                },
                "socket_tow_hitch": {
                    "supported": True,
                    "local_position_m": [0.0, 0.36, -2.34],
                    "facing": "-Z",
                    "braked_capacity_kg": 1200,
                },
            },
        },
        "volvo-xc70-2006-grey": {
            "era_order": 3,
            "title": "2006 Volvo XC70 P2 Cross Country (Charcoal Slate Grey)",
            "make": "Volvo",
            "model": "XC70 Cross Country (P2)",
            "era_year": 2006,
            "body_style": "raised_cross_country_wagon",
            "paint": "charcoal-slate-grey-metallic",
            "drivetrain": "AWD",
            "drive_hand": "right_hand_drive",
            "length_m": 4.733,
            "width_m": 1.86,
            "height_m": 1.58,
            "wheelbase_m": 2.763,
            "track_width_m": 1.60,
            "ground_clearance_m": 0.209,
            "ground_clearance_mm": 209,
            "tyre_radius_m": 0.358,
            "mass_kg": 1740.0,
            "max_outer_steer_deg": 34.0,
            "max_speed_kmh": 210.0,
            "power_kw": 154.0,
            "suspension_travel_m": 0.21,
            "special_features": {
                "cross_country_awd": {
                    "ground_clearance_mm": 209,
                    "front_torque_bias": 0.50,
                    "rear_torque_bias": 0.50,
                    "haldex_instant_traction": True,
                    "skid_plates_and_cladding": True,
                },
                "opening_tailgate": {
                    "hinge_axis": "roof_rear_transverse",
                    "max_open_angle_deg": 90.0,
                    "toggle_trigger": "trigger_open_tailgate_camp_setup",
                    "skl2_clip": "TailgateCampOpenClose",
                },
                "heavy_duty_tow_hitch": {
                    "braked_capacity_kg": 1800,
                    "unbraked_capacity_kg": 750,
                    "ball_download_kg": 150,
                    "trigger": "trigger_hitch_trailer",
                },
            },
            "tow_hitch": {
                "equipped": True,
                "braked_capacity_kg": 1800,
                "unbraked_capacity_kg": 750,
                "ball_download_kg": 150,
            },
            "sockets": {
                "socket_driver_tim_v4": {
                    "supported": True,
                    "local_position_m": [0.40, 0.68, -0.04],
                    "facing": "+Z",
                    "seat_role": "driver_rhd",
                },
                "socket_passenger_buddy": {
                    "supported": True,
                    "local_position_m": [-0.40, 0.68, -0.04],
                    "facing": "+Z",
                    "seat_role": "front_passenger",
                    "companion_pose": "CabrioletShotgunRide",
                },
                "socket_wagon_dog_bay": {
                    "supported": True,
                    "local_position_m": [0.0, 0.72, -1.52],
                    "facing": "+Z",
                    "seat_role": "rear_cargo_dog_bay",
                    "companion_pose": "WagonTailgatePerch",
                    "requires_tailgate_for_boarding": True,
                },
                "socket_tow_hitch": {
                    "supported": True,
                    "local_position_m": [0.0, 0.42, -2.41],
                    "facing": "-Z",
                    "braked_capacity_kg": 1800,
                },
            },
        },
        "audi-a4-avant-2009-silver": {
            "era_order": 4,
            "title": "2009 Audi A4 B8 Avant (Ice Silver Metallic)",
            "make": "Audi",
            "model": "A4 Avant (B8)",
            "era_year": 2009,
            "body_style": "avant_highway_cruiser_sportwagon",
            "paint": "ice-silver-metallic",
            "drivetrain": "AWD (quattro)",
            "drive_hand": "right_hand_drive",
            "length_m": 4.703,
            "width_m": 1.826,
            "height_m": 1.395,
            "wheelbase_m": 2.808,
            "track_width_m": 1.564,
            "ground_clearance_m": 0.14,
            "tyre_radius_m": 0.328,
            "mass_kg": 1610.0,
            "max_outer_steer_deg": 33.0,
            "max_speed_kmh": 236.0,
            "power_kw": 155.0,
            "suspension_travel_m": 0.15,
            "special_features": {
                "highway_cruiser_dynamics": {
                    "drag_coefficient_cd": 0.29,
                    "quattro_front_rear_split": [0.40, 0.60],
                    "long_wheelbase_stability": True,
                },
                "opening_tailgate": {
                    "hinge_axis": "roof_rear_transverse",
                    "max_open_angle_deg": 86.0,
                    "toggle_trigger": "trigger_open_tailgate_camp_setup",
                    "skl2_clip": "TailgateCampOpenClose",
                },
            },
            "tow_hitch": {
                "equipped": True,
                "braked_capacity_kg": 1500,
                "unbraked_capacity_kg": 750,
                "ball_download_kg": 80,
            },
            "sockets": {
                "socket_driver_tim_v4": {
                    "supported": True,
                    "local_position_m": [0.39, 0.56, -0.08],
                    "facing": "+Z",
                    "seat_role": "driver_rhd",
                },
                "socket_passenger_buddy": {
                    "supported": True,
                    "local_position_m": [-0.39, 0.56, -0.08],
                    "facing": "+Z",
                    "seat_role": "front_passenger",
                    "companion_pose": "CabrioletShotgunRide",
                },
                "socket_wagon_dog_bay": {
                    "supported": True,
                    "local_position_m": [0.0, 0.62, -1.48],
                    "facing": "+Z",
                    "seat_role": "rear_cargo_dog_bay",
                    "companion_pose": "WagonTailgatePerch",
                    "requires_tailgate_for_boarding": True,
                },
                "socket_tow_hitch": {
                    "supported": True,
                    "local_position_m": [0.0, 0.37, -2.39],
                    "facing": "-Z",
                    "braked_capacity_kg": 1500,
                },
            },
        },
    }

    vehicles_out: list[dict[str, Any]] = []
    for slug, scene_id in ERA_VEHICLE_SLUGS:
        verified = verify_cotter_asset(slug, scene_id, rig_by_slug, scene_by_id)
        legacy_path = LEGACY_VEHICLES_DIR / f"{slug}.json"
        legacy = json.loads(legacy_path.read_text(encoding="utf-8")) if legacy_path.is_file() else {}
        spec = vehicle_specs[slug]

        entry: dict[str, Any] = {
            "schema": "webizen.vehicle-descriptor/v1",
            "slug": slug,
            "era_order": spec["era_order"],
            "title": spec["title"],
            "make": spec["make"],
            "model": spec["model"],
            "era_year": spec["era_year"],
            "body_style": spec["body_style"],
            "paint": spec["paint"],
            "market": "Australia",
            "drive_hand": spec["drive_hand"],
            "drivetrain": spec["drivetrain"],
            "non_violent": True,
            "asset": {
                "scene_asset_id": verified["scene_asset_id"],
                "cotter_10d_url": verified["cotter_10d_url"],
                "world_expansion_10d_url": verified["world_expansion_10d_url"],
                "sha256": verified["sha256"],
                "bytes": verified["bytes"],
                "vertices": verified["vertices"],
                "container_format": "holographic-10d-v2",
                "holo_section": "0x0306",
                "cotter_placements": verified["placements"],
            },
            "dimensions_and_mass": {
                "length_m": spec["length_m"],
                "width_m": spec["width_m"],
                "height_m": spec["height_m"],
                "wheelbase_m": spec["wheelbase_m"],
                "track_width_m": spec["track_width_m"],
                "ground_clearance_m": spec["ground_clearance_m"],
                "tyre_radius_m": spec["tyre_radius_m"],
                "mass_kg": spec["mass_kg"],
                "ground_contact": "y=0.0",
            },
            "ackermann_steering": ackermann_bounds(
                spec["wheelbase_m"], spec["track_width_m"], spec["max_outer_steer_deg"]
            ),
            "drivable_dynamics": {
                "max_speed_kmh": spec["max_speed_kmh"],
                "power_kw": spec["power_kw"],
                "suspension_travel_m": spec["suspension_travel_m"],
                "interact_radius_m": 5.0,
            },
            "tow_hitch": spec["tow_hitch"],
            "special_features": spec["special_features"],
            "sockets": spec["sockets"],
            "rig": {
                "skl1_runtime": {
                    "section": "SKL1",
                    "archetype": verified["skl1_archetype"],
                    "joint_count": verified["skl1_joint_count"],
                    "joints": VEHICLE_SKL1_JOINTS,
                    "clips": verified["skl1_clips"],
                    "clip_duration_s": 1.2,
                    "keyframe_count": 9,
                    "clip_role_map": {
                        "parked": "rest",
                        "engine_idle": "idle",
                        "driving": "drive",
                    },
                },
                "skl2_authoring": {
                    "joint_count": legacy.get("joint_count", 18),
                    "clips": legacy.get("clips", []),
                    "morphs": legacy.get("morphs", ["TyreContactPatchSquash", "SuspensionLoadSag"]),
                    "triggers": legacy.get("triggers", []),
                    "repo": f"C:/github/poiesis/{slug}",
                },
            },
        }
        if "coachbuilder" in spec:
            entry["coachbuilder"] = spec["coachbuilder"]
        if "generation" in spec:
            entry["generation"] = spec["generation"]
        if "height_roof_up_m" in spec:
            entry["dimensions_and_mass"]["height_roof_up_m"] = spec["height_roof_up_m"]

        vehicles_out.append(entry)

    return {
        "schema": "webizen.vehicle-descriptor/v1",
        "collection_schema": "webizen.era-fleet-descriptors/v1",
        "generated_at": generated_at,
        "copyright": COPYRIGHT_NOTICE,
        "license": LICENSE_SPDX,
        "license_family": LICENSE_FAMILY,
        "moral_rights": MORAL_RIGHTS_REF,
        "fleet_count": len(vehicles_out),
        "default_companion_did": "did:q42:companion:buddy",
        "default_driver_socket": "socket_driver_tim_v4",
        "behaviour_ruleset_n3": "/production/world-expansion-neural/behaviours.n3",
        "vehicles": vehicles_out,
    }


def assert_clean_vocabulary(payload_text: str, label: str) -> None:
    forbidden = "sov" + "ereign"
    if forbidden in payload_text.lower():
        raise ValueError(f"Prohibited vocabulary detected in {label}")


def write_and_publish(data: dict[str, Any], filename: str) -> dict[str, Any]:
    text = json.dumps(data, indent=2, ensure_ascii=False) + "\n"
    assert_clean_vocabulary(text, filename)

    cotter_out = COTTER_DIR / filename
    neural_out = NEURAL_PUB_DIR / filename

    cotter_out.write_text(text, encoding="utf-8")
    NEURAL_PUB_DIR.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(cotter_out, neural_out)

    sha_cotter = sha256_file(cotter_out)
    sha_neural = sha256_file(neural_out)
    if sha_cotter != sha_neural:
        raise RuntimeError(f"Copy verification failed for {filename}")

    return {
        "filename": filename,
        "cotter_path": str(cotter_out),
        "neural_path": str(neural_out),
        "bytes": cotter_out.stat().st_size,
        "sha256": sha_cotter,
    }


def main() -> None:
    rig_manifest = json.loads(RIG_MANIFEST_PATH.read_text(encoding="utf-8"))
    scene = json.loads(SCENE_PATH.read_text(encoding="utf-8"))

    rig_by_slug = {m["slug"]: m for m in rig_manifest["models"]}
    scene_by_id = {a["id"]: a for a in scene["assets"]}

    generated_at = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")

    buddy_verified = verify_cotter_asset(BUDDY_SLUG, BUDDY_SCENE_ID, rig_by_slug, scene_by_id)
    buddy_profile = build_buddy_profile(generated_at, buddy_verified)
    era_fleet = build_era_fleet_descriptors(generated_at, rig_by_slug, scene_by_id)

    buddy_receipt = write_and_publish(buddy_profile, "buddy-companion-profile.json")
    fleet_receipt = write_and_publish(era_fleet, "era-fleet-descriptors.json")

    summary = {
        "ok": True,
        "generated_at": generated_at,
        "outputs": [buddy_receipt, fleet_receipt],
        "verified_cotter_10d_assets": [
            {
                "slug": BUDDY_SLUG,
                "url": buddy_verified["cotter_10d_url"],
                "sha256": buddy_verified["sha256"],
                "bytes": buddy_verified["bytes"],
            },
            *[
                {
                    "slug": v["slug"],
                    "url": v["asset"]["cotter_10d_url"],
                    "sha256": v["asset"]["sha256"],
                    "bytes": v["asset"]["bytes"],
                }
                for v in era_fleet["vehicles"]
            ],
        ],
    }
    print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    main()
