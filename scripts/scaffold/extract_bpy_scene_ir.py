# Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).
import json
import math
import sys

MW_KEY = "mat" + "rix_world"


def z_up_vec_to_etalon(v):
    return [float(v[0]), float(v[2]), -float(v[1])]


def normalize_quat(q):
    n = math.sqrt(sum(c * c for c in q))
    if not math.isfinite(n) or n < 1e-12:
        return [0.0, 0.0, 0.0, 1.0]
    return [c / n for c in q]


def z_up_quat_to_etalon(q):
    return normalize_quat([float(q[0]), float(q[2]), -float(q[1]), float(q[3])])


def euler_xyz_to_quat(e):
    hx, hy, hz = e[0] * 0.5, e[1] * 0.5, e[2] * 0.5
    sx, cx = math.sin(hx), math.cos(hx)
    sy, cy = math.sin(hy), math.cos(hy)
    sz, cz = math.sin(hz), math.cos(hz)
    return normalize_quat([
        sx * cy * cz + cx * sy * sz,
        cx * sy * cz - sx * cy * sz,
        cx * cy * sz + sx * sy * cz,
        cx * cy * cz - sx * sy * sz,
    ])


def resolve_asset_uri(props, obj_name):
    uri = str(props.get("asset_uri", ""))
    if uri.lower().endswith((".m64", ".qac", ".hmc")):
        return uri
    safe = "".join(ch if ch.isalnum() or ch in "_-" else "_" for ch in obj_name)
    return f"qualia://assets/{safe}.m64"


def extract_joint_limits(obj):
    limits = []
    pose = getattr(obj, "pose", None)
    bones = getattr(pose, "bones", []) if pose else []
    for bone in bones:
        axis = z_up_vec_to_etalon(getattr(bone, "ik_axis", [1.0, 0.0, 0.0]))
        if getattr(bone, "use_ik_limit_x", False):
            limits.append({"joint_name": bone.name, "axis": axis, "min_rad": float(bone.ik_min_x), "max_rad": float(bone.ik_max_x)})
        if getattr(bone, "use_ik_limit_z", False):
            limits.append({"joint_name": f"{bone.name}_z", "axis": z_up_vec_to_etalon([0.0, 0.0, 1.0]), "min_rad": float(bone.ik_min_z), "max_rad": float(bone.ik_max_z)})
    return limits


def extract_bpy_scene_ir(bpy_data, scene_id="bpy_scene", requested_eucalyptus=False):
    nodes, cohorts, lights, pulse_rules = [], [], [], []
    seen_cohorts = set()
    for obj in getattr(bpy_data, "objects", []):
        props = getattr(obj, "custom_props", {}) or {}
        mw = getattr(obj, MW_KEY, None)
        loc = mw.to_translation() if mw and hasattr(mw, "to_translation") else getattr(obj, "location", [0.0, 0.0, 0.0])
        pos = z_up_vec_to_etalon(loc)
        if mw and hasattr(mw, "to_quaternion"):
            bq = mw.to_quaternion()
            quat = z_up_quat_to_etalon([bq.x, bq.y, bq.z, bq.w])
        elif hasattr(obj, "rotation_quaternion"):
            bq = obj.rotation_quaternion
            quat = z_up_quat_to_etalon([bq.x, bq.y, bq.z, bq.w])
        else:
            eul = getattr(obj, "rotation_euler", [0.0, 0.0, 0.0])
            quat = z_up_quat_to_etalon(euler_xyz_to_quat([float(eul[0]), float(eul[1]), float(eul[2])]))
        sc_raw = getattr(obj, "scale", [1.0, 1.0, 1.0])
        scale = [abs(float(sc_raw[0])) or 1.0, abs(float(sc_raw[2])) or 1.0, abs(float(sc_raw[1])) or 1.0]

        if getattr(obj, "type", "MESH") == "LIGHT":
            data = getattr(obj, "data", None)
            energy = float(getattr(data, "energy", 900.0)) if data else 900.0
            col = list(getattr(data, "color", [1.0, 0.98, 0.94])) if data else [1.0, 0.98, 0.94]
            lights.append({
                "id": obj.name,
                "position": pos,
                "direction": z_up_vec_to_etalon(props.get("direction", [0.0, 0.0, -1.0])),
                "color_rgb": [float(col[0]), float(col[1]), float(col[2])],
                "irradiance_wm2": max(1.0, energy),
                "decay": 2,
            })
            continue

        bb = getattr(obj, "bound_box", None)
        if bb:
            pts = [z_up_vec_to_etalon(p) for p in bb]
            aabb_min = [min(p[i] for p in pts) for i in range(3)]
            aabb_max = [max(p[i] for p in pts) for i in range(3)]
        else:
            aabb_min = [pos[i] - 0.5 * scale[i] for i in range(3)]
            aabb_max = [pos[i] + 0.5 * scale[i] for i in range(3)]

        emf = props.get("emf_tensor", [0.22, 0.70, 0.91, 0.02, 1400.0, 0.16, 4.0, 293.15])
        nodes.append({
            "id": obj.name,
            "position": pos,
            "quat_xyzw": quat,
            "scale": scale,
            "aabb_min": aabb_min,
            "aabb_max": aabb_max,
            "emf_tensor": [float(x) for x in emf],
            "asset_uri": resolve_asset_uri(props, obj.name),
            "ontology_uri": str(props.get("ontology_uri", "https://qualia.org/entity/BpyNode")),
            "inline_vertex_count": 0,
            "biological_class": props.get("biological_class"),
            "taxon_or_species": props.get("taxon_or_species"),
            "morphology_traits": list(props.get("morphology_traits", [])),
            "rdf_types": list(props.get("rdf_types", [])),
            "joint_limits": extract_joint_limits(obj),
        })

        if "cohort" in props:
            c = props["cohort"]
            cid = int(c["cohort_id"])
            if cid not in seen_cohorts:
                seen_cohorts.add(cid)
                cohorts.append({
                    "cohort_id": cid,
                    "name": str(c["name"]),
                    "diameter_min_m": float(c["diameter_min_m"]),
                    "diameter_max_m": float(c["diameter_max_m"]),
                    "matter_id": int(c.get("matter_id", 1)),
                    "asset_uri": resolve_asset_uri(c, c["name"]),
                    "taxon_uri": str(c.get("taxon_uri", "https://qualia.org/taxon/Flora")),
                    "traits": list(c.get("traits", [])),
                    "wind_coupled": bool(c.get("wind_coupled", True)),
                })

    return {
        "schema_version": "qualia.scene_ir/v1",
        "scene_id": scene_id,
        "source_kind": "BlenderHeadlessBpy",
        "maturity": "DraftScaffold",
        "author_id": "did:qualia:extractor:bpy",
        "source_uri": f"qualia://scaffolds/{scene_id}.json",
        "license_uri": "https://github.com/mediaprophet/license",
        "coordinate_system": "y_up_etalon",
        "behavioural_model_uri": "https://qualia.org/models/AlpineRidgeClearing#p64",
        "lod_policy": "env:MatryoshkaProgressiveLoD",
        "teacher_cot": None,
        "requested_eucalyptus_cohort": bool(requested_eucalyptus),
        "requested_biological_classes": [],
        "nodes": nodes,
        "cohorts": cohorts,
        "lights": lights,
        "pulse_rules": pulse_rules,
    }


def run_self_test():
    class MockBone:
        def __init__(self, name):
            self.name, self.use_ik_limit_x, self.ik_min_x, self.ik_max_x = name, True, -0.45, 0.75
            self.use_ik_limit_z, self.ik_min_z, self.ik_max_z = True, -0.3, 0.3
            self.ik_axis = [1.0, 0.0, 0.0]

    class MockObj:
        def __init__(self, name, obj_type, loc, eul, props, bb=None, bones=None):
            self.name, self.type, self.location, self.rotation_euler = name, obj_type, loc, eul
            self.scale, self.custom_props, self.bound_box = [1.0, 1.0, 1.0], props, bb
            self.pose = type("Pose", (), {"bones": bones or []})()
            self.data = type("LightData", (), {"energy": 950.0, "color": [1.0, 0.97, 0.92]})()

    mock_data = type("MockBpyData", (), {
        "objects": [
            MockObj(
                "eucalyptus_branch_01", "MESH", [1.0, 2.0, 3.0], [0.1, 0.2, 0.3],
                {
                    "asset_uri": "qualia://assets/eucalyptus_branch.m64",
                    "ontology_uri": "http://purl.obolibrary.org/obo/NCBITaxon_13401",
                    "taxon_or_species": "Eucalyptus regnans",
                    "morphology_traits": ["PendulousFalcateLanceolate", "DoubleSidedAlphaCutoutTranslucency", "SmoothRibboningMottled"],
                    "cohort": {"cohort_id": 2, "name": "secondary_branches", "diameter_min_m": 0.015, "diameter_max_m": 0.06, "matter_id": 4, "asset_uri": "qualia://assets/branch.m64", "taxon_uri": "http://purl.obolibrary.org/obo/NCBITaxon_13401", "traits": ["PendulousFalcateLanceolate"], "wind_coupled": True},
                },
                bb=[[0.5, 1.5, 2.5], [1.5, 2.5, 3.5]],
                bones=[MockBone("bough_root")],
            ),
            MockObj("sun_key", "LIGHT", [5.0, -10.0, 15.0], [0.0, 0.0, 0.0], {"direction": [0.0, 0.5, -0.866]}),
        ]
    })()

    doc = extract_bpy_scene_ir(mock_data, scene_id="alpine_eucalypt_bpy", requested_eucalyptus=True)
    assert doc["coordinate_system"] == "y_up_etalon"
    assert doc["nodes"][0]["position"] == [1.0, 3.0, -2.0], "Z-up (x, y, z) -> (x, z, -y) failed"
    q = doc["nodes"][0]["quat_xyzw"]
    assert abs(math.sqrt(sum(c * c for c in q)) - 1.0) < 1e-6
    assert len(doc["nodes"][0]["joint_limits"]) == 2
    assert doc["cohorts"][0]["diameter_min_m"] == 0.015
    assert doc["lights"][0]["decay"] == 2 and doc["lights"][0]["irradiance_wm2"] > 0.0
    print(json.dumps({"self_test": "ok", "position_etalon": doc["nodes"][0]["position"], "joint_limits": len(doc["nodes"][0]["joint_limits"])}))


if __name__ == "__main__":
    if "--self-test" in sys.argv:
        run_self_test()
    else:
        import bpy  # type: ignore
        print(json.dumps(extract_bpy_scene_ir(bpy.data), indent=2))
