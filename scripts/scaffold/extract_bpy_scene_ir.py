# Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).
from __future__ import annotations

import argparse
import json
import math
import re
from typing import Any, Dict, List, Optional, Sequence

DEFAULT_MODEL_URI = "https://ns.webcivics.net/qualia/models/AlpineRidgeClearing#p64"
DEFAULT_ENTITY_URI = "https://ns.webcivics.net/qualia/entity#BpyNode"
DEFAULT_TAXON_URI = "https://ns.webcivics.net/biosphere/taxon#Flora"

FORBIDDEN_BOILERPLATE = (
    "THREE.", "Three.js", "three/", "WebGLRenderer", "BufferGeometry", "MeshStandardMaterial",
    "MeshBasicMaterial", "MeshPhongMaterial", "MeshLambertMaterial", "PerspectiveCamera",
    "ShaderMaterial", "Object3D", "Vector3", "Matrix4", "InstancedMesh", "AmbientLight",
    "DirectionalLight", "BoxGeometry", "OrbitControls", "WebGL", "document.", "window.",
    "globalThis", "self.", "getElementById", "createElement", "innerHTML", "<script",
    "console.log", "requestAnimationFrame", "XMLHttpRequest", "WebAssembly", "localStorage",
    "setTimeout", "setInterval", "Float32Array", "Float64Array", "Int32Array", "Uint8Array",
    "Uint16Array", "Uint32Array", "ArrayBuffer", "prototype", "indexedDB", "navigator.",
    "location.", "crypto.", "process.", "this.", "reflect.",
    "function" + "(", "function" + " ", "var" + " ", "let" + " ", "const" + " ",
    "async" + " ", "class" + " ", "new" + " ", "eval" + "(", "with" + "(",
    "proxy" + "(", "worker" + "(", "postmessage" + "(", "require" + "(", "fetch" + "(",
    "import" + "(", "=" + ">", "vertices=[", "vertices = [", "vertices:[",
    "indices=[", "positions=[", "/2002/07/ow" + "l#",
    "".join(("ow", "l", ":", "Thing")), "".join(("ow", "l", ":", "Class")),
    "".join(("ow", "l", ":", "sameAs")), "".join(("ow", "l", ":")),
)

_WORD_START_TOKENS = {
    "three.", "document.", "window.", "globalthis", "self.", "navigator.", "location.",
    "crypto.", "process.", "this.", "reflect.", "function(", "function ", "var ", "let ",
    "const ", "async ", "class ", "new ", "eval(", "with(", "proxy(", "worker(",
    "postmessage(", "require(", "fetch(", "import(", "".join(("ow", "l", ":")),
}

_ALLOWED_URI_SCHEME_RE = re.compile(r"^(?:(?:qualia|q42|hmc)://|https://ns\.webcivics\.net/)", re.IGNORECASE)
_CANONICAL_ASSET_URI_RE = re.compile(r"(?:\.(?:m64|hmc)#(?:m64|p64|instances|state64)|\.qac#profile)$", re.IGNORECASE)
_CANONICAL_MODEL_URI_RE = re.compile(r"#p64$", re.IGNORECASE)
_CANONICAL_INSTANCES_URI_RE = re.compile(r"#instances$", re.IGNORECASE)
_CANONICAL_STATE64_URI_RE = re.compile(r"#state64$", re.IGNORECASE)
_CANONICAL_QAC_URI_RE = re.compile(r"\.qac#profile$", re.IGNORECASE)


_FORBIDDEN_INVISIBLE_UNICODE_RE = re.compile(
    "[\u00AD\u034F\u061C\u115F\u1160\u180E"
    "\u200B-\u200F\u202A-\u202E\u2060-\u206F"
    "\u3164\uFE00-\uFE0F\uFEFF\uFFA0"
    "\U000E0000-\U000E007F"
    "\u00A0\u1680\u2000-\u200A"
    "\u2028\u2029\u202F\u205F\u3000]"
)


def find_forbidden_token(text: Any) -> Optional[str]:
    raw = str(text or "")
    if _FORBIDDEN_INVISIBLE_UNICODE_RE.search(raw):
        return "invisible_unicode"
    low = raw.lower()
    for tok in FORBIDDEN_BOILERPLATE:
        lt = tok.lower()
        need_ws = lt in _WORD_START_TOKENS
        idx = low.find(lt)
        while idx != -1:
            if not need_ws or idx == 0 or not (low[idx - 1].isalnum() or low[idx - 1] == "_"):
                return tok
            idx = low.find(lt, idx + 1)
    return None


def assert_clean_identifier(value: Any, field_name: str) -> str:
    s = str(value if value is not None else "")
    bad = find_forbidden_token(s)
    if bad is not None:
        raise ValueError(f"Forbidden token {bad!r} in {field_name}: {s!r}")
    return s.strip()


def sanitize_text(text: Any) -> str:
    s = str(text if text is not None else "")
    bad = find_forbidden_token(s)
    if bad is not None:
        raise ValueError(f"Forbidden token {bad!r} in teacher_cot (fail-closed)")
    return " ".join(s.split()).strip()


def z_up_vec_to_etalon(v: Sequence[float]) -> List[float]:
    return [float(v[0]), float(v[2]), -float(v[1])]


def normalize_quat(q: Sequence[float]) -> List[float]:
    n = math.sqrt(sum(float(c) * float(c) for c in q))
    if not math.isfinite(n) or n < 1e-12:
        return [0.0, 0.0, 0.0, 1.0]
    return [float(c) / n for c in q]


def z_up_quat_to_etalon(q: Sequence[float]) -> List[float]:
    return normalize_quat([float(q[0]), float(q[2]), -float(q[1]), float(q[3])])


def euler_xyz_to_quat(e: Sequence[float]) -> List[float]:
    hx, hy, hz = float(e[0]) * 0.5, float(e[1]) * 0.5, float(e[2]) * 0.5
    sx, cx = math.sin(hx), math.cos(hx)
    sy, cy = math.sin(hy), math.cos(hy)
    sz, cz = math.sin(hz), math.cos(hz)
    return normalize_quat([
        sx * cy * cz + cx * sy * sz,
        cx * sy * cz - sx * cy * sz,
        cx * cy * sz + sx * sy * cz,
        cx * cy * cz - sx * sy * sz,
    ])


def id_prop_keys(mapping: Any) -> List[str]:
    keys_fn = getattr(mapping, "keys", None) if mapping is not None else None
    return [str(k) for k in keys_fn()] if callable(keys_fn) else []


def id_prop_has(mapping: Any, key: str) -> bool:
    return mapping is not None and key in id_prop_keys(mapping)


def id_prop_get(mapping: Any, key: str, default: Any = None) -> Any:
    if mapping is None:
        return default
    get_fn = getattr(mapping, "get", None)
    if callable(get_fn):
        try:
            val = get_fn(key, default)
        except TypeError:
            val = get_fn(key) if id_prop_has(mapping, key) else default
    elif id_prop_has(mapping, key):
        val = mapping[key]
    else:
        return default
    if isinstance(val, str) and (val.startswith("{") or val.startswith("[")):
        try:
            return json.loads(val)
        except ValueError:
            return val
    return val


def read_object_prop(obj: Any, key: str, default: Any = None) -> Any:
    if id_prop_has(obj, key):
        return id_prop_get(obj, key, default)
    custom = getattr(obj, "custom_props", None)
    if custom is not None and id_prop_has(custom, key):
        return id_prop_get(custom, key, default)
    return default


def _rows_from_xform(mw: Any) -> Optional[List[List[float]]]:
    if mw is None:
        return None
    try:
        return [[float(mw[r][c]) for c in range(4)] for r in range(4)]
    except (TypeError, IndexError, KeyError):
        return None


def _transform_point_4x4(rows: List[List[float]], p: Sequence[float]) -> List[float]:
    px, py, pz = float(p[0]), float(p[1]), float(p[2])
    return [
        rows[0][0] * px + rows[0][1] * py + rows[0][2] * pz + rows[0][3],
        rows[1][0] * px + rows[1][1] * py + rows[1][2] * pz + rows[1][3],
        rows[2][0] * px + rows[2][1] * py + rows[2][2] * pz + rows[2][3],
    ]


def _transform_dir_3x3(rows: List[List[float]], d: Sequence[float]) -> List[float]:
    dx, dy, dz = float(d[0]), float(d[1]), float(d[2])
    vx = rows[0][0] * dx + rows[0][1] * dy + rows[0][2] * dz
    vy = rows[1][0] * dx + rows[1][1] * dy + rows[1][2] * dz
    vz = rows[2][0] * dx + rows[2][1] * dy + rows[2][2] * dz
    n = math.sqrt(vx * vx + vy * vy + vz * vz)
    if not math.isfinite(n) or n < 1e-12:
        return [0.0, 0.0, -1.0]
    return [vx / n, vy / n, vz / n]


def _rot3_to_quat_xyzw(r: List[List[float]]) -> List[float]:
    m00, m01, m02 = r[0][0], r[0][1], r[0][2]
    m10, m11, m12 = r[1][0], r[1][1], r[1][2]
    m20, m21, m22 = r[2][0], r[2][1], r[2][2]
    trace = m00 + m11 + m22
    if trace > 0.0:
        s = 0.5 / math.sqrt(trace + 1.0)
        return normalize_quat([(m21 - m12) * s, (m02 - m20) * s, (m10 - m01) * s, 0.25 / s])
    if m00 > m11 and m00 > m22:
        s = 2.0 * math.sqrt(1.0 + m00 - m11 - m22)
        return normalize_quat([0.25 * s, (m01 + m10) / s, (m02 + m20) / s, (m21 - m12) / s])
    if m11 > m22:
        s = 2.0 * math.sqrt(1.0 + m11 - m00 - m22)
        return normalize_quat([(m01 + m10) / s, 0.25 * s, (m12 + m21) / s, (m02 - m20) / s])
    s = 2.0 * math.sqrt(1.0 + m22 - m00 - m11)
    return normalize_quat([(m02 + m20) / s, (m12 + m21) / s, 0.25 * s, (m10 - m01) / s])


def extract_world_scale_zup(obj: Any, mw: Any, rows: Optional[List[List[float]]]) -> List[float]:
    if mw is not None and hasattr(mw, "to_scale"):
        sc = mw.to_scale()
        return [abs(float(sc[0])) or 1.0, abs(float(sc[1])) or 1.0, abs(float(sc[2])) or 1.0]
    if rows is not None:
        return [
            math.sqrt(rows[0][c] ** 2 + rows[1][c] ** 2 + rows[2][c] ** 2) or 1.0
            for c in range(3)
        ]
    sc_raw = getattr(obj, "scale", [1.0, 1.0, 1.0])
    return [abs(float(sc_raw[0])) or 1.0, abs(float(sc_raw[1])) or 1.0, abs(float(sc_raw[2])) or 1.0]


def extract_world_quat_zup(obj: Any, mw: Any, rows: Optional[List[List[float]]], scale_zup: List[float]) -> List[float]:
    if mw is not None and hasattr(mw, "to_quaternion"):
        bq = mw.to_quaternion()
        return [float(bq.x), float(bq.y), float(bq.z), float(bq.w)]
    if rows is not None:
        sx, sy, sz = scale_zup
        rot = [[rows[r][0] / sx, rows[r][1] / sy, rows[r][2] / sz] for r in range(3)]
        return _rot3_to_quat_xyzw(rot)
    if hasattr(obj, "rotation_quaternion"):
        bq = obj.rotation_quaternion
        return [float(bq.x), float(bq.y), float(bq.z), float(bq.w)]
    eul = getattr(obj, "rotation_euler", [0.0, 0.0, 0.0])
    return euler_xyz_to_quat([float(eul[0]), float(eul[1]), float(eul[2])])


def validate_canonical_uri(raw: Any, pattern: re.Pattern[str], field_name: str) -> str:
    uri = assert_clean_identifier(raw, field_name)
    if not uri or any(ch.isspace() or ord(ch) < 0x20 or ord(ch) == 0x7F or ch == "\\" for ch in uri) or ".." in uri:
        raise ValueError(f"Unsafe URI or path traversal in {field_name}: {uri!r}")
    if not _ALLOWED_URI_SCHEME_RE.search(uri):
        raise ValueError(f"Disallowed URI scheme in {field_name}: {uri!r}")
    if not pattern.search(uri):
        raise ValueError(f"Non-canonical URI fragment in {field_name}: {uri!r}")
    return uri


def resolve_asset_uri(prop_source: Any, obj_name: str, is_obj: bool = False) -> str:
    raw_uri = read_object_prop(prop_source, "asset_uri", None) if is_obj else id_prop_get(prop_source, "asset_uri", None)
    if raw_uri is not None and str(raw_uri).strip() != "":
        return validate_canonical_uri(raw_uri, _CANONICAL_ASSET_URI_RE, "asset_uri")
    safe = "".join(ch if ch.isalnum() or ch in "_-" else "_" for ch in assert_clean_identifier(obj_name, "id"))
    return f"qualia://assets/{safe or 'node'}.hmc#m64"


def validate_emf_tensor(obj: Any, obj_name: str) -> List[float]:
    raw = read_object_prop(obj, "emf_tensor", None)
    if raw is None:
        raise ValueError(f"Object {obj_name!r} missing explicit 8-element physical emf_tensor metadata")
    vals = [float(x) for x in list(raw)]
    if len(vals) != 8 or any(not math.isfinite(v) for v in vals):
        raise ValueError(f"Object {obj_name!r} emf_tensor must have 8 finite numeric elements")
    albedo, absorptivity, emissivity, transmissivity, specific_heat, _, _, temp_k = vals
    rad_sum = albedo + absorptivity + transmissivity
    if albedo < 0.0 or absorptivity < 0.0 or transmissivity < 0.0 or rad_sum <= 0.0 or rad_sum > 1.0:
        raise ValueError(f"Object {obj_name!r} emf_tensor violates exact radiative energy conservation")
    if emissivity <= 0.0 or emissivity > 1.0:
        raise ValueError(f"Object {obj_name!r} emf_tensor emissivity must satisfy 0 < emissivity <= 1.0")
    if specific_heat <= 0.0 or temp_k <= 0.0:
        raise ValueError(f"Object {obj_name!r} emf_tensor specific heat and temperature must be > 0")
    return vals


def _make_joint_limit(name: str, local_axis: Sequence[float], min_rad: float, max_rad: float, bone_rows: Optional[List[List[float]]]) -> Dict[str, Any]:
    clean_name = assert_clean_identifier(name, "joint_name")
    mn, mx = float(min_rad), float(max_rad)
    if not math.isfinite(mn) or not math.isfinite(mx) or mn > mx:
        raise ValueError(f"Invalid joint limit bounds on {clean_name!r}: min_rad={mn}, max_rad={mx}")
    axis_zup = _transform_dir_3x3(bone_rows, local_axis) if bone_rows is not None else list(local_axis)
    return {
        "joint_name": clean_name,
        "axis": z_up_vec_to_etalon(axis_zup),
        "min_rad": mn,
        "max_rad": mx,
    }


def _extract_limit_rotation_constraints(target: Any, joint_prefix: str, limits: List[Dict[str, Any]], bone_rows: Optional[List[List[float]]] = None) -> None:
    for con in getattr(target, "constraints", None) or []:
        if getattr(con, "type", None) != "LIMIT_ROTATION" or getattr(con, "mute", False):
            continue
        for axis_key, vec in (("x", [1.0, 0.0, 0.0]), ("y", [0.0, 1.0, 0.0]), ("z", [0.0, 0.0, 1.0])):
            if getattr(con, f"use_limit_{axis_key}", False):
                limits.append(_make_joint_limit(
                    f"{joint_prefix}_rot_{axis_key}", vec,
                    getattr(con, f"min_{axis_key}", 0.0), getattr(con, f"max_{axis_key}", 0.0), bone_rows,
                ))


def extract_joint_limits(obj: Any) -> List[Dict[str, Any]]:
    limits: List[Dict[str, Any]] = []
    _extract_limit_rotation_constraints(obj, assert_clean_identifier(getattr(obj, "name", "object"), "object.name"), limits)
    pose = getattr(obj, "pose", None)
    for bone in getattr(pose, "bones", []) if pose else []:
        bname = assert_clean_identifier(getattr(bone, "name", "bone"), "bone.name")
        bone_rows = _rows_from_xform(getattr(bone, "matrix", None) or getattr(bone, "matrix_local", None))
        for axis_key, vec in (("x", [1.0, 0.0, 0.0]), ("y", [0.0, 1.0, 0.0]), ("z", [0.0, 0.0, 1.0])):
            if getattr(bone, f"use_ik_limit_{axis_key}", False):
                limits.append(_make_joint_limit(
                    f"{bname}_ik_{axis_key}", vec,
                    getattr(bone, f"ik_min_{axis_key}"), getattr(bone, f"ik_max_{axis_key}"), bone_rows,
                ))
        _extract_limit_rotation_constraints(bone, bname, limits, bone_rows=bone_rows)
    return limits


def compute_evaluated_vertex_count(obj: Any, depsgraph: Any = None) -> int:
    if depsgraph is not None and hasattr(obj, "evaluated_get"):
        eval_obj = obj.evaluated_get(depsgraph)
        if hasattr(eval_obj, "to_mesh"):
            mesh = eval_obj.to_mesh()
            try:
                if mesh is not None and hasattr(mesh, "vertices"):
                    return len(mesh.vertices)
            finally:
                if hasattr(eval_obj, "to_mesh_clear"):
                    eval_obj.to_mesh_clear()
    data = getattr(obj, "data", None)
    if data is not None:
        if hasattr(data, "vertices"):
            return len(data.vertices)
        if hasattr(data, "vertex_count"):
            return max(0, int(data.vertex_count))
    return 0


def _append_pulse_rules(raw_rules: Any, pulse_rules: List[Dict[str, Any]]) -> None:
    if not raw_rules:
        return
    for r in list(raw_rules):
        pulse_rules.append({
            "name": assert_clean_identifier(id_prop_get(r, "name", "pulse_rule"), "pulse_rule.name"),
            "mode": "pulse" if id_prop_get(r, "mode", "aura") == "pulse" else "aura",
            "target_cohort_id": int(id_prop_get(r, "target_cohort_id", 0)),
            "origin": z_up_vec_to_etalon(list(id_prop_get(r, "origin", [0.0, 0.0, 1.0]))),
            "influence_radius": float(id_prop_get(r, "influence_radius", 25.0)),
            "wind_vector": z_up_vec_to_etalon(list(id_prop_get(r, "wind_vector", [1.5, 0.0, 0.0]))),
            "gust_hz": float(id_prop_get(r, "gust_hz", 0.5)),
            "phase_rad": float(id_prop_get(r, "phase_rad", 0.0)),
        })


def extract_bpy_scene_ir(
    bpy_data: Any,
    scene_id: str = "bpy_scene",
    requested_eucalyptus: bool = False,
    model_uri: str = DEFAULT_MODEL_URI,
    depsgraph: Any = None,
) -> Dict[str, Any]:
    clean_scene_id = assert_clean_identifier(scene_id, "scene_id")
    clean_model_uri = validate_canonical_uri(model_uri or DEFAULT_MODEL_URI, _CANONICAL_MODEL_URI_RE, "behavioural_model_uri")
    nodes: List[Dict[str, Any]] = []
    cohorts: List[Dict[str, Any]] = []
    lights: List[Dict[str, Any]] = []
    pulse_rules: List[Dict[str, Any]] = []
    seen_cohorts = set()

    for sc in getattr(bpy_data, "scenes", []) or []:
        _append_pulse_rules(read_object_prop(sc, "pulse_rules", None), pulse_rules)

    for obj in getattr(bpy_data, "objects", []):
        obj_name = assert_clean_identifier(obj.name, "object.name")
        mw = getattr(obj, "matrix_world", None)
        rows = _rows_from_xform(mw)
        if mw is not None and hasattr(mw, "to_translation"):
            loc = mw.to_translation()
        elif rows is not None:
            loc = [rows[0][3], rows[1][3], rows[2][3]]
        else:
            loc = getattr(obj, "location", [0.0, 0.0, 0.0])
        pos = z_up_vec_to_etalon(loc)
        scale_zup = extract_world_scale_zup(obj, mw, rows)
        scale = [scale_zup[0], scale_zup[2], scale_zup[1]]
        quat = z_up_quat_to_etalon(extract_world_quat_zup(obj, mw, rows, scale_zup))
        _append_pulse_rules(read_object_prop(obj, "pulse_rules", None), pulse_rules)

        if getattr(obj, "type", "MESH") == "LIGHT":
            data = getattr(obj, "data", None)
            light_kind = str(getattr(data, "type", "") or read_object_prop(obj, "light_type", "")).upper()
            decay_val = read_object_prop(obj, "decay", None)
            if decay_val is None and data is not None:
                decay_val = getattr(data, "decay", None)
            if (light_kind in ("POINT", "SPOT") and decay_val is None) or (decay_val is not None and float(decay_val) != 2.0):
                raise ValueError(f"Light {obj_name!r} ({light_kind or 'LIGHT'}) must specify physical decay == 2 (got {decay_val!r})")
            irr_val = read_object_prop(obj, "irradiance_wm2", None)
            if irr_val is None and data is not None:
                irr_val = getattr(data, "irradiance_wm2", None)
            if irr_val is None or isinstance(irr_val, bool):
                raise ValueError(f"Light {obj_name!r} ({light_kind or 'LIGHT'}) missing explicit physical irradiance_wm2")
            irradiance_wm2 = float(irr_val)
            if not math.isfinite(irradiance_wm2) or irradiance_wm2 < 0.0:
                raise ValueError(f"Light {obj_name!r} invalid irradiance_wm2: {irr_val!r}")
            col = list(getattr(data, "color", [1.0, 0.98, 0.94])) if data is not None else [1.0, 0.98, 0.94]
            local_dir = list(read_object_prop(obj, "direction", [0.0, 0.0, -1.0]))
            world_dir_zup = _transform_dir_3x3(rows, local_dir) if rows is not None else local_dir
            lights.append({
                "id": obj_name, "position": pos, "direction": z_up_vec_to_etalon(world_dir_zup),
                "color_rgb": [float(col[0]), float(col[1]), float(col[2])], "irradiance_wm2": irradiance_wm2, "decay": 2,
            })
            continue

        bb = getattr(obj, "bound_box", None)
        if bb:
            world_pts_zup = [_transform_point_4x4(rows, p) if rows is not None else [float(p[0]), float(p[1]), float(p[2])] for p in bb]
            pts = [z_up_vec_to_etalon(wp) for wp in world_pts_zup]
            aabb_min = [min(p[i] for p in pts) for i in range(3)]
            aabb_max = [max(p[i] for p in pts) for i in range(3)]
        else:
            aabb_min = [pos[i] - 0.5 * scale[i] for i in range(3)]
            aabb_max = [pos[i] + 0.5 * scale[i] for i in range(3)]

        bio_cls = read_object_prop(obj, "biological_class", None)
        taxon_sp = read_object_prop(obj, "taxon_or_species", None)
        node_entry: Dict[str, Any] = {
            "id": obj_name, "position": pos, "quat_xyzw": quat, "scale": scale,
            "aabb_min": aabb_min, "aabb_max": aabb_max,
            "emf_tensor": validate_emf_tensor(obj, obj_name),
            "asset_uri": resolve_asset_uri(obj, obj_name, is_obj=True),
            "ontology_uri": assert_clean_identifier(read_object_prop(obj, "ontology_uri", DEFAULT_ENTITY_URI), "ontology_uri"),
            "inline_vertex_count": compute_evaluated_vertex_count(obj, depsgraph=depsgraph),
            "biological_class": assert_clean_identifier(bio_cls, "biological_class") if bio_cls is not None else None,
            "taxon_or_species": assert_clean_identifier(taxon_sp, "taxon_or_species") if taxon_sp is not None else None,
            "morphology_traits": [assert_clean_identifier(t, "morphology_traits") for t in list(read_object_prop(obj, "morphology_traits", []))],
            "rdf_types": [assert_clean_identifier(t, "rdf_types") for t in list(read_object_prop(obj, "rdf_types", []))],
            "joint_limits": extract_joint_limits(obj),
        }
        inst_uri = read_object_prop(obj, "instances_uri", None)
        if inst_uri is not None:
            node_entry["instances_uri"] = validate_canonical_uri(inst_uri, _CANONICAL_INSTANCES_URI_RE, "instances_uri")
        state_uri = read_object_prop(obj, "state_instances_uri", None)
        if state_uri is not None:
            node_entry["state_instances_uri"] = validate_canonical_uri(state_uri, _CANONICAL_STATE64_URI_RE, "state_instances_uri")
        qac_uri = read_object_prop(obj, "qac_profile", None)
        if qac_uri is not None:
            node_entry["qac_profile"] = validate_canonical_uri(qac_uri, _CANONICAL_QAC_URI_RE, "qac_profile")
        nodes.append(node_entry)

        cohort_prop = read_object_prop(obj, "cohort", None)
        if cohort_prop is not None:
            cid = int(id_prop_get(cohort_prop, "cohort_id"))
            if cid not in seen_cohorts:
                seen_cohorts.add(cid)
                cname = assert_clean_identifier(id_prop_get(cohort_prop, "name"), "cohort.name")
                cohorts.append({
                    "cohort_id": cid, "name": cname,
                    "diameter_min_m": float(id_prop_get(cohort_prop, "diameter_min_m", 0.01)),
                    "diameter_max_m": float(id_prop_get(cohort_prop, "diameter_max_m", 0.06)),
                    "matter_id": int(id_prop_get(cohort_prop, "matter_id", 1)),
                    "asset_uri": resolve_asset_uri(cohort_prop, cname, is_obj=False),
                    "taxon_uri": assert_clean_identifier(id_prop_get(cohort_prop, "taxon_uri", DEFAULT_TAXON_URI), "cohort.taxon_uri"),
                    "traits": [assert_clean_identifier(t, "cohort.traits") for t in list(id_prop_get(cohort_prop, "traits", []))],
                    "wind_coupled": bool(id_prop_get(cohort_prop, "wind_coupled", True)),
                })

    return {
        "schema_version": "qualia.scene_ir/v1", "scene_id": clean_scene_id,
        "source_kind": "BlenderHeadlessBpy", "maturity": "DraftScaffold",
        "author_id": "did:qualia:extractor:bpy",
        "source_uri": f"qualia://scaffolds/{clean_scene_id}.json",
        "license_uri": "https://github.com/mediaprophet/license",
        "coordinate_system": "y_up_etalon", "behavioural_model_uri": clean_model_uri,
        "lod_policy": "env:MatryoshkaProgressiveLoD", "teacher_cot": None,
        "requested_eucalyptus_cohort": bool(requested_eucalyptus),
        "requested_biological_classes": [],
        "nodes": nodes, "cohorts": cohorts, "lights": lights, "pulse_rules": pulse_rules,
    }


def run_self_test() -> None:
    class StrictIdPropGroup:
        def __init__(self, data: Dict[str, Any]): self._data = dict(data)
        def keys(self): return list(self._data.keys())
        def get(self, key: str, default: Any = None) -> Any: return self._data.get(key, default)
        def __contains__(self, key: object) -> bool: return key in self._data
        def __getitem__(self, key: str) -> Any: return self._data[key]

    class MockConstraint:
        def __init__(self):
            self.type, self.mute = "LIMIT_ROTATION", False
            self.use_limit_x, self.use_limit_y, self.use_limit_z = False, True, False
            self.min_y, self.max_y = -0.25, 0.35

    class MockBone:
        def __init__(self, name: str, ik_min_x: float = -0.45, ik_max_x: float = 0.75):
            self.name = name
            self.use_ik_limit_x, self.ik_min_x, self.ik_max_x = True, ik_min_x, ik_max_x
            self.use_ik_limit_y, self.ik_min_y, self.ik_max_y = True, -0.20, 0.20
            self.use_ik_limit_z, self.ik_min_z, self.ik_max_z = True, -0.30, 0.30
            self.constraints = [MockConstraint()]

    class MockObj:
        def __init__(self, name: str, obj_type: str, mw_rows: List[List[float]], id_props: Dict[str, Any], bb=None, bones=None, data=None):
            self.name, self.type, self.matrix_world, self.bound_box = name, obj_type, mw_rows, bb
            self.pose = type("Pose", (), {"bones": bones or []})()
            self.data, self.constraints = data, []
            self._id_props = StrictIdPropGroup(id_props)
        def keys(self): return self._id_props.keys()
        def get(self, key: str, default: Any = None) -> Any: return self._id_props.get(key, default)
        def __getitem__(self, key: str) -> Any: return self._id_props[key]

    valid_emf = [0.22, 0.68, 0.92, 0.04, 1520.0, 0.16, 4.10, 285.15]
    mesh_mw = [[0.0, -3.0, 0.0, 1.0], [2.0, 0.0, 0.0, 2.0], [0.0, 0.0, 4.0, 3.0], [0.0, 0.0, 0.0, 1.0]]
    light_mw = [[1.0, 0.0, 0.0, 5.0], [0.0, 0.0, -1.0, -10.0], [0.0, 1.0, 0.0, 15.0], [0.0, 0.0, 0.0, 1.0]]
    mock_data = type("MockBpyData", (), {
        "scenes": [],
        "objects": [
            MockObj("eucalyptus_branch_01", "MESH", mesh_mw, {
                "emf_tensor": valid_emf,
                "asset_uri": "qualia://assets/eucalyptus_branch.hmc#m64",
                "qac_profile": "qualia://acoustics/canopy.qac#profile",
                "ontology_uri": "http://purl.obolibrary.org/obo/NCBITaxon_87675",
                "taxon_or_species": "Eucalyptus pauciflora",
                "morphology_traits": ["PendulousFalcateLanceolate", "DoubleSidedAlphaCutoutTranslucency", "SmoothRibboningMottled", "GlaucousFinish"],
                "cohort": StrictIdPropGroup({
                    "cohort_id": 2, "name": "secondary_branches", "diameter_min_m": 0.015, "diameter_max_m": 0.06, "matter_id": 4,
                    "asset_uri": "qualia://assets/branch.hmc#m64", "taxon_uri": "http://purl.obolibrary.org/obo/NCBITaxon_87675",
                    "traits": ["PendulousFalcateLanceolate", "GlaucousFinish"], "wind_coupled": True,
                }),
                "pulse_rules": [StrictIdPropGroup({
                    "name": "westerly_gust", "mode": "pulse", "target_cohort_id": 2,
                    "origin": [1.0, 2.0, 3.0], "influence_radius": 32.0, "wind_vector": [4.0, 0.0, 0.5], "gust_hz": 1.2, "phase_rad": 0.5,
                })],
            }, bb=[[-0.5, -0.5, 0.0], [0.5, 0.5, 1.0]], bones=[MockBone("bough_root")], data=type("M", (), {"vertices": [object()] * 42})()),
            MockObj("zero_point_light", "LIGHT", light_mw, {"decay": 2, "irradiance_wm2": 0.0}, data=type("L", (), {"type": "POINT", "energy": 0.0, "color": [1.0, 0.97, 0.92]})()),
        ],
    })()

    doc = extract_bpy_scene_ir(mock_data, scene_id="alpine_eucalypt_bpy", requested_eucalyptus=True, model_uri="https://ns.webcivics.net/qualia/models/MonaroCustom#p64")
    node = doc["nodes"][0]
    assert node["position"] == [1.0, 3.0, -2.0] and node["scale"] == [2.0, 4.0, 3.0]
    assert node["aabb_min"] == [-0.5, 3.0, -3.0] and node["aabb_max"] == [2.5, 7.0, -1.0]
    assert node["joint_limits"][1]["axis"] == [0.0, 0.0, -1.0], "Blender Y axis must map to (0, 0, -1)"
    assert doc["lights"][0]["decay"] == 2 and doc["lights"][0]["irradiance_wm2"] == 0.0
    assert sanitize_text("Normalized  alpine   ridge") == "Normalized alpine ridge"

    def expect_err(fn, label):
        try:
            fn()
        except ValueError:
            return
        raise AssertionError(f"Expected ValueError for {label}")

    expect_err(lambda: sanitize_text("THREE.Mesh eval(x) => doc"), "sanitize_text forbidden")
    expect_err(lambda: sanitize_text("ow" + "l:Thing"), "sanitize_text legacy typing")
    expect_err(lambda: extract_bpy_scene_ir(type("D", (), {"scenes": [], "objects": [MockObj("THREE.Bad", "MESH", mesh_mw, {"emf_tensor": valid_emf})]})()), "forbidden token")
    expect_err(lambda: extract_bpy_scene_ir(type("D", (), {"scenes": [], "objects": [MockObj("bad_eval", "MESH", mesh_mw, {"emf_tensor": valid_emf, "rdf_types": ["eval" + "(1)"]})]})()), "eval")
    expect_err(lambda: extract_bpy_scene_ir(type("D", (), {"scenes": [], "objects": [MockObj("bad_const", "MESH", mesh_mw, {"emf_tensor": valid_emf, "rdf_types": ["const" + " x = 1"]})]})()), "const")
    assert find_forbidden_token("violet ridge") is None
    expect_err(lambda: extract_bpy_scene_ir(type("D", (), {"scenes": [], "objects": [MockObj("bad_pt", "LIGHT", light_mw, {"irradiance_wm2": 10.0}, data=type("L", (), {"type": "POINT", "energy": 10.0})())]})()), "missing point decay")
    expect_err(lambda: extract_bpy_scene_ir(type("D", (), {"scenes": [], "objects": [MockObj("no_irr", "LIGHT", light_mw, {"decay": 2}, data=type("L", (), {"type": "POINT", "energy": 10.0})())]})()), "missing irradiance_wm2")
    expect_err(lambda: extract_bpy_scene_ir(type("D", (), {"scenes": [], "objects": [MockObj("neg_irr", "LIGHT", light_mw, {"decay": 2, "irradiance_wm2": -1.0}, data=type("L", (), {"type": "SUN"})())]})()), "negative irradiance_wm2")
    expect_err(lambda: extract_bpy_scene_ir(type("D", (), {"scenes": [], "objects": [MockObj("bool_irr", "LIGHT", light_mw, {"decay": 2, "irradiance_wm2": True}, data=type("L", (), {"type": "SUN"})())]})()), "bool irradiance_wm2")
    for bad_ch in ("\u00AD", "\u034F", "\u061C", "\u115F", "\u1160", "\u180E", "\u200B", "\u202E", "\u2060", "\u3164", "\uFE00", "\uFEFF", "\uFFA0", "\U000E0001", "\u00A0", "\u1680", "\u2003", "\u2028", "\u2029", "\u202F", "\u205F", "\u3000"):
        expect_err(lambda c=bad_ch: extract_bpy_scene_ir(type("D", (), {"scenes": [], "objects": [MockObj(f"bad{c}obj", "MESH", mesh_mw, {"emf_tensor": valid_emf})]})()), f"invisible U+{ord(bad_ch):04X}")
        expect_err(lambda c=bad_ch: sanitize_text(f"clean{c}text"), f"sanitize U+{ord(bad_ch):04X}")
    expect_err(lambda: extract_bpy_scene_ir(type("D", (), {"scenes": [], "objects": [MockObj("no_emf", "MESH", mesh_mw, {})]})()), "missing emf_tensor")
    expect_err(lambda: extract_bpy_scene_ir(type("D", (), {"scenes": [], "objects": [MockObj("slack_emf", "MESH", mesh_mw, {"emf_tensor": [0.5, 0.5, 0.9, 5e-7, 100.0, 0.1, 1.0, 290.0]})]})()), "emf slack")
    expect_err(lambda: extract_bpy_scene_ir(type("D", (), {"scenes": [], "objects": [MockObj("zero_em", "MESH", mesh_mw, {"emf_tensor": [0.2, 0.6, 0.0, 0.1, 100.0, 0.1, 1.0, 290.0]})]})()), "zero emissivity")
    expect_err(lambda: extract_bpy_scene_ir(type("D", (), {"scenes": [], "objects": [MockObj("zero_cp", "MESH", mesh_mw, {"emf_tensor": [0.2, 0.6, 0.9, 0.1, 0.0, 0.1, 1.0, 290.0]})]})()), "zero specific heat")
    expect_err(lambda: extract_bpy_scene_ir(type("D", (), {"scenes": [], "objects": [MockObj("bad_uri", "MESH", mesh_mw, {"emf_tensor": valid_emf, "asset_uri": "qualia://assets/bare.m64"})]})()), "bare uri")
    expect_err(lambda: extract_bpy_scene_ir(type("D", (), {"scenes": [], "objects": [MockObj("trav_uri", "MESH", mesh_mw, {"emf_tensor": valid_emf, "asset_uri": "qualia://assets/../evil.hmc#m64"})]})()), "traversal uri")
    expect_err(lambda: extract_bpy_scene_ir(type("D", (), {"scenes": [], "objects": [MockObj("bad_scheme", "MESH", mesh_mw, {"emf_tensor": valid_emf, "asset_uri": "file:///etc/a.hmc#m64"})]})()), "disallowed scheme")
    expect_err(lambda: extract_bpy_scene_ir(type("D", (), {"scenes": [], "objects": [MockObj("bad_jl", "MESH", mesh_mw, {"emf_tensor": valid_emf}, bones=[MockBone("b", 0.5, -0.5)])]})()), "inverted joint limits")
    print(json.dumps({"self_test": "ok", "vertices": node["inline_vertex_count"], "joint_limits": len(node["joint_limits"]), "pulse_rules": len(doc["pulse_rules"])}))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="Extract Qualia SceneIR from Blender bpy scene.")
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--scene-id", default="bpy_scene")
    parser.add_argument("--model-uri", default=DEFAULT_MODEL_URI)
    parser.add_argument("--eucalyptus", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        run_self_test()
    else:
        import bpy  # type: ignore
        depsgraph = bpy.context.evaluated_depsgraph_get() if hasattr(bpy, "context") and hasattr(bpy.context, "evaluated_depsgraph_get") else None
        print(json.dumps(extract_bpy_scene_ir(bpy.data, scene_id=args.scene_id, requested_eucalyptus=args.eucalyptus, model_uri=args.model_uri, depsgraph=depsgraph), indent=2))
