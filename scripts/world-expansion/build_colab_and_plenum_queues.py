#!/usr/bin/env python3
"""TP-07 Colab queue v3, plenum zone index, and fleet report.

Read-only on poiesis and eco-intent model directories. Does not launch Colab
and does not commit. Re-exports OBJ meshes from sealed PBR .10d files and
rewrites the national .q42 source zips, including epochs-and-corridors.q42.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
import struct
import zipfile
import zlib
from collections import defaultdict
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import verify_expansion_repos as vx  # noqa: E402
import verify_refinement_quality as vq  # noqa: E402

QUEUE_PATH = HERE / "colab-enrichment-queue.json"
STAGING_PATH = HERE / "plenum-zone-staging.json"
REPORT_PATH = HERE / "FLEET-EXPANSION-REPORT.md"
REGISTRY_PATH = HERE / "expansion-registry.json"
VERDICTS_PATH = HERE / "wave-verdicts.json"
REFINEMENT_VERDICTS_PATH = HERE / "refinement-verdicts.json"
RECEIPT_PATH = HERE / "colab-argument-staging-receipt.json"
CORRIDORS_PATH = HERE / "public_corridors_and_biomes.json"
PACKETS_PATH = HERE / "work-packets.json"
BUDDY_DIR = HERE / "references" / "buddy"
MESH_ROOT = HERE / "mesh-exports"
BUNDLE_ROOT = HERE / "bundles"
REFERENCES = HERE / "references"
VERIFIER_CMD = (
    r"python C:\github\synth\scripts\world-expansion\verify_expansion_repos.py --all-waves"
)
REFINE_VERIFIER_CMD = (
    r"python C:\github\synth\scripts\world-expansion\verify_refinement_quality.py --all-waves"
)
PASS3_VERIFIER_CMD = (
    r"python C:\github\synth\scripts\world-expansion\verify_pass3_polish.py --check-references"
)
QUEUE_SCHEMA = "webizen.colab-enrichment-queue/v3"
PERSONAL_VEHICLES = (
    "peugeot-306-cabriolet-red",
    "subaru-liberty-wagon-1996-white",
    "volvo-xc70-2006-grey",
    "audi-a4-avant-2009-silver",
)
FUNGI_SLUGS = ("omphalotus-nidiformis", "mycena-interrupta")
FAUNA_PACKETS = {f"TW-{index}" for index in range(16, 25)}
FLORA_PACKETS = {"TW-25", "TW-26", "TW-27"}
WAYFINDER_SLUG = "webizen-epoch-corridor-navigator"
EXTRA_Q42_NAMES = {"epochs-and-corridors.q42"}
ALLOWED_REFERENCE_SPDX = {
    "CC0-1.0",
    "CC-BY-4.0",
    "CC-BY-SA-4.0",
    "LicenseRef-Public-Domain",
}
SHA_RE = re.compile(r"^[0-9a-f]{64}$")
STORY_RE = re.compile(r"story", re.I)
ONT_TOKEN_RE = re.compile(
    r"socket_story[A-Za-z0-9_-]*|StoryCapsuleSocket|trigger_story_capsule_anchor|poiesis:StoryCapsule\b"
)
PREVIEW_CANDIDATES = (
    "previews/three-quarter-view-assumed.png",
    "previews/side-view-assumed.png",
    "previews/front-view-assumed.png",
    "previews/turnaround.png",
)
CONTRACT_EXPECT = {
    "new_repositories": 266,
    "poiesis": 115,
    "eco_intent": 151,
    "pre_existing_directories": 131,
}
ANCHOR_BY_SLUG = {
    "canberra-parliament-house": "anchor-parliament-house-canberra",
    "canberra-old-parliament-house": "anchor-old-parliament-house",
    "reconciliation-place-promenade-canberra": "anchor-reconciliation-place",
    "national-convention-centre-canberra": "anchor-national-convention-centre",
    "lake-burley-griffin-water": "anchor-lake-burley-griffin",
    "daintree-cable-ferry": "anchor-daintree-ferry",
}
LANDMARK_PACKETS = {"TW-04", "TW-05", "TW-06", "TW-07", "TW-08", "TW-09"}
SHOWGROUND_PACKETS = {"TW-13", "TW-14", "TW-15"}
VEHICLE_PACKETS = {"TW-02", "TW-03"}
CORRIDOR_PACKETS = {"TW-11", "TW-12"}
HMC_CAP = vx.HMC_CAP


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def scrub(text: str) -> str:
    text = vx.BANNED_WORD_RE.sub("[redacted-prohibited-term]", text)
    for needle in ("Timeline.json", "INFERRED_HOME", "INFERRED_WORK", "ChIJ"):
        text = text.replace(needle, "[redacted-privacy-needle]")
    return vx.HOME_RE.sub("[redacted-privacy-needle]", text)


def write_checked(path: Path, text: str) -> None:
    cleaned = scrub(text)
    if vx.BANNED_WORD_RE.search(cleaned) or vx.HOME_RE.search(cleaned):
        raise SystemExit(f"refusing {path.name}: prohibited token survived scrub")
    for needle in ("Timeline.json", "INFERRED_HOME", "INFERRED_WORK", "ChIJ"):
        if needle in cleaned:
            raise SystemExit(f"refusing {path.name}: privacy needle survived scrub")
    tmp = path.with_suffix(path.suffix + ".tmp")
    tmp.write_text(cleaned, encoding="utf-8", newline="\n")
    tmp.replace(path)


def load_json(path: Path) -> Any:
    return json.loads(path.read_text(encoding="utf-8"))


def drop_null_shas(node: Any) -> None:
    if isinstance(node, dict):
        for key in list(node):
            if (key == "sha256" or key.endswith("sha256")) and node[key] is None:
                del node[key]
            else:
                drop_null_shas(node[key])
    elif isinstance(node, list):
        for item in node:
            drop_null_shas(item)


def dumps(doc: Any) -> str:
    drop_null_shas(doc)
    return json.dumps(doc, indent=2, ensure_ascii=False) + "\n"


def child_dirs(root: Path) -> list[str]:
    if not root.is_dir():
        return []
    return sorted(
        p.name for p in root.iterdir() if p.is_dir() and not p.name.startswith(".")
    )


def packet_map(data: dict[str, Any]) -> dict[str, str]:
    out: dict[str, str] = {}
    for packet in data.get("packets") or []:
        pid = str(packet.get("id") or "")
        for raw in packet.get("owned_paths") or []:
            parsed = vx_slug(str(raw))
            if parsed is None:
                continue
            slug, _domain = parsed
            out.setdefault(slug, pid)
    return out


def vx_slug(raw: str) -> tuple[str, str] | None:
    norm = raw.replace("\\", "/").rstrip("/")
    if norm.endswith("/**"):
        norm = norm[: -len("/**")]
    lower = norm.lower()
    if "/poiesis/" in lower or lower.startswith("c:/github/poiesis/"):
        domain = "poiesis"
    elif "/eco-intent/" in lower or lower.startswith("c:/github/eco-intent/"):
        domain = "eco-intent"
    else:
        return None
    slug = norm.rstrip("/").split("/")[-1]
    if not slug or slug.startswith("gen_") or "." in slug:
        return None
    return slug, domain


def role_for(slug: str, packet: str) -> str:
    if slug == "canberra-metro-lrv-tram" or packet in VEHICLE_PACKETS:
        return "vehicle"
    if packet in LANDMARK_PACKETS:
        return "landmark"
    if packet in SHOWGROUND_PACKETS:
        return "showground"
    if packet in CORRIDOR_PACKETS:
        return "corridor"
    if packet == "TW-10":
        return "biome"
    if packet == "TW-01":
        return "companion"
    return "biosphere"


def vec3(value: Any) -> list[float] | None:
    if not isinstance(value, list) or len(value) < 3:
        return None
    out: list[float] = []
    for item in value[:3]:
        if isinstance(item, bool) or not isinstance(item, (int, float)):
            return None
        out.append(float(item))
    return out


def layer_score(plenum: dict[str, Any]) -> tuple[int, list[str], list[str]]:
    present = [name for name in vx.PLENUM_LAYERS if name in plenum]
    missing = [name for name in vx.PLENUM_LAYERS if name not in plenum]
    score = int(round(100.0 * len(present) / len(vx.PLENUM_LAYERS)))
    return score, present, missing


def epoch_clock(plenum: dict[str, Any]) -> dict[str, Any] | None:
    raw = (plenum.get("persistence_provenance") or {}).get("historical_epoch_clock")
    if not isinstance(raw, dict):
        return None
    out: dict[str, Any] = {}
    for key in ("id", "tick"):
        if isinstance(raw.get(key), str):
            out[key] = raw[key]
    for key in ("valid_from_year", "valid_to_year"):
        if isinstance(raw.get(key), int) and not isinstance(raw.get(key), bool):
            out[key] = raw[key]
    return out or None


def story_sockets(plenum: dict[str, Any], root: Path) -> list[dict[str, Any]]:
    found: list[dict[str, Any]] = []
    seen: set[tuple[str, str, str]] = set()

    def add(ident: Any, affordance: Any, kind: Any, source: str) -> None:
        ident_s = ident if isinstance(ident, str) else None
        aff_s = affordance if isinstance(affordance, str) else None
        kind_s = kind if isinstance(kind, str) else None
        blob = " ".join(x for x in (ident_s, aff_s, kind_s) if x)
        if not STORY_RE.search(blob):
            return
        if ident_s and ident_s.startswith("socket"):
            form = "socket"
        elif aff_s and "StoryCapsule" in aff_s and not (ident_s and "trigger" in ident_s):
            form = "socket"
        else:
            form = "trigger_anchor"
        key = (form, ident_s or "", aff_s or "")
        if key in seen:
            return
        seen.add(key)
        found.append(
            {
                "id": ident_s,
                "affordance_iri": aff_s,
                "kind": kind_s,
                "form": form,
                "source": source,
                "status": "deferred",
            }
        )

    def walk(node: Any) -> None:
        if isinstance(node, dict):
            add(node.get("id"), node.get("affordance_iri") or node.get("iri"), node.get("kind"), "plenum-manifest.json")
            for value in node.values():
                walk(value)
        elif isinstance(node, list):
            for item in node:
                walk(item)

    walk(plenum)
    ont = root / "ontology"
    if ont.is_dir():
        for path in sorted(ont.iterdir()):
            if path.suffix.lower() not in {".n3", ".ttl"} or not path.is_file():
                continue
            if path.stat().st_size > 2_000_000:
                continue
            text = path.read_text(encoding="utf-8", errors="ignore")
            for token in ONT_TOKEN_RE.findall(text):
                if token.startswith("socket") or token.endswith("StoryCapsule") or "Socket" in token:
                    add(token if token.startswith("socket") else None, token, None, path.name)
                else:
                    add(token, None, "story_capsule", path.name)
    return found


def clip_names(plenum: dict[str, Any]) -> list[str]:
    clips = ((plenum.get("kinematics_animation") or {}).get("state_graph") or {}).get("clips")
    names: list[str] = []
    if isinstance(clips, dict):
        names = [str(key) for key in clips.keys()]
    elif isinstance(clips, list):
        for item in clips:
            if isinstance(item, dict):
                label = item.get("id") or item.get("name")
                if isinstance(label, str):
                    names.append(label)
    return names[:40]


def trigger_rows(plenum: dict[str, Any]) -> list[dict[str, Any]]:
    rows = []
    volumes = (plenum.get("interactions_affordances") or {}).get("trigger_volumes") or []
    if not isinstance(volumes, list):
        return rows
    for item in volumes:
        if not isinstance(item, dict):
            continue
        ident = item.get("id")
        if not isinstance(ident, str):
            continue
        kind = item.get("kind") if isinstance(item.get("kind"), str) else None
        rows.append({"id": ident, "kind": kind})
        if len(rows) >= 40:
            break
    return rows


def socket_ids(plenum: dict[str, Any]) -> list[str]:
    slots = (plenum.get("interactions_affordances") or {}).get("smart_object_slots") or []
    out: list[str] = []
    if not isinstance(slots, list):
        return out
    for item in slots:
        if isinstance(item, dict) and isinstance(item.get("id"), str):
            out.append(item["id"])
    return out


def load_corridors() -> tuple[dict[str, Any], str | None]:
    if not CORRIDORS_PATH.is_file():
        return {}, "public corridor catalog is missing; bindings withheld"
    raw = CORRIDORS_PATH.read_bytes()
    try:
        text = raw.decode("utf-8")
    except UnicodeDecodeError:
        return {}, "public corridor catalog is not UTF-8; bindings withheld"
    if any(n in raw for n in vx.PRIVACY_BYTES) or vx.HOME_RE.search(text) or vx.BANNED_WORD_RE.search(text):
        return {}, "public corridor catalog failed the privacy scan; bindings withheld"
    try:
        doc = json.loads(text)
    except json.JSONDecodeError as exc:
        return {}, f"public corridor catalog is invalid JSON ({exc})"
    return doc if isinstance(doc, dict) else {}, None


def bindings_for(
    slug: str,
    role: str,
    plenum: dict[str, Any],
    corridors: dict[str, Any],
) -> list[dict[str, Any]]:
    highways = {h.get("slug"): h for h in corridors.get("highways") or [] if isinstance(h, dict)}
    biomes = [b for b in corridors.get("biomes") or [] if isinstance(b, dict)]
    anchors = {
        a.get("id"): a
        for a in ((corridors.get("historical_epoch_clock") or {}).get("public_anchors") or [])
        if isinstance(a, dict)
    }
    rows: list[dict[str, Any]] = []
    seen: set[tuple[Any, ...]] = set()

    def add(row: dict[str, Any]) -> None:
        key = tuple(sorted((k, json.dumps(v, sort_keys=True)) for k, v in row.items()))
        if key in seen:
            return
        seen.add(key)
        rows.append(row)

    highway = highways.get(slug)
    if isinstance(highway, dict):
        epoch = highway.get("historical_epoch") if isinstance(highway.get("historical_epoch"), dict) else {}
        add(
            {
                "kind": "highway",
                "corridor_slug": slug,
                "route_name": highway.get("route_name") if isinstance(highway.get("route_name"), str) else None,
                "route_number": highway.get("route_number") if isinstance(highway.get("route_number"), str) else None,
                "biome_id": highway.get("biome_id") if isinstance(highway.get("biome_id"), str) else None,
                "valid_from_year": epoch.get("valid_from_year") if isinstance(epoch.get("valid_from_year"), int) else None,
                "valid_to_year": epoch.get("valid_to_year") if isinstance(epoch.get("valid_to_year"), int) else None,
            }
        )
    for biome in biomes:
        terrain = biome.get("terrain_slug")
        water = biome.get("water_slug")
        epoch = biome.get("historical_epoch") if isinstance(biome.get("historical_epoch"), dict) else {}
        if slug == terrain:
            paired = water if isinstance(water, str) else None
            which = "terrain"
        elif slug == water:
            paired = terrain if isinstance(terrain, str) else None
            which = "water"
        else:
            continue
        add(
            {
                "kind": "biome",
                "role": which,
                "biome_id": biome.get("id") if isinstance(biome.get("id"), str) else None,
                "biome_name": biome.get("name") if isinstance(biome.get("name"), str) else None,
                "paired_slug": paired,
                "valid_from_year": epoch.get("valid_from_year") if isinstance(epoch.get("valid_from_year"), int) else None,
                "valid_to_year": epoch.get("valid_to_year") if isinstance(epoch.get("valid_to_year"), int) else None,
            }
        )
    anchor_id = ANCHOR_BY_SLUG.get(slug)
    if anchor_id and anchor_id in anchors:
        anchor = anchors[anchor_id]
        add(
            {
                "kind": "public_anchor",
                "anchor_id": anchor_id,
                "anchor_name": anchor.get("name") if isinstance(anchor.get("name"), str) else None,
                "valid_from_year": anchor.get("valid_from_year") if isinstance(anchor.get("valid_from_year"), int) else None,
                "valid_to_year": anchor.get("valid_to_year") if isinstance(anchor.get("valid_to_year"), int) else None,
            }
        )
    if role == "showground" and "anchor-showground-trusts" in anchors:
        anchor = anchors["anchor-showground-trusts"]
        add(
            {
                "kind": "public_anchor_class",
                "anchor_id": "anchor-showground-trusts",
                "anchor_name": anchor.get("name") if isinstance(anchor.get("name"), str) else None,
                "valid_from_year": anchor.get("valid_from_year") if isinstance(anchor.get("valid_from_year"), int) else None,
                "valid_to_year": anchor.get("valid_to_year") if isinstance(anchor.get("valid_to_year"), int) else None,
            }
        )
    try:
        text = json.dumps(plenum)
    except (TypeError, ValueError):
        text = ""
    for hid, highway in highways.items():
        if not isinstance(hid, str) or hid == slug or hid not in text:
            continue
        add({"kind": "plenum_corridor_reference", "corridor_slug": hid, "biome_id": highway.get("biome_id") if isinstance(highway.get("biome_id"), str) else None})
    return rows


def animation_summary(root: Path, slug: str, plenum: dict[str, Any]) -> dict[str, Any]:
    pbr = vx.parse_10d(root / "dist" / f"{slug}-pbr.10d")
    lod0 = vx.parse_10d(root / "dist" / "lods" / "lod0.10d")
    gtop = root / "dist" / f"{slug}-gtop.q42"
    magic = vx.magic_of(gtop, 4)
    gtop_bytes = gtop.stat().st_size if gtop.is_file() else 0
    rig = (plenum.get("kinematics_animation") or {}).get("rig") if isinstance(plenum.get("kinematics_animation"), dict) else {}
    joint_count = rig.get("joint_count") if isinstance(rig, dict) else None
    if isinstance(joint_count, bool) or not isinstance(joint_count, int):
        joint_count = None
    return {
        "SKL2": {
            "status": "pass" if pbr.get("skl_magic") == "SKL2" else "fail",
            "magic": pbr.get("skl_magic"),
            "joint_count_plenum": joint_count,
        },
        "MRP1": {
            "status": "pass" if lod0.get("has_mrp1_0x0201") else "fail",
            "lod0_has_0x0201": bool(lod0.get("has_mrp1_0x0201")),
            "pbr_has_0x0201": bool(pbr.get("has_mrp1_0x0201")),
        },
        "EONT": {
            "status": "pass" if pbr.get("has_eont_17") and int(pbr.get("eont_affordance_count") or 0) > 0 else "fail",
            "section_type_17": bool(pbr.get("has_eont_17")),
            "affordance_count": int(pbr.get("eont_affordance_count") or 0),
            "plenum_triggers": trigger_rows(plenum),
        },
        "GTOP": {
            "status": "pass" if magic.startswith(b"GTOP") and gtop_bytes >= 64 else "fail",
            "magic_ok": bool(magic.startswith(b"GTOP")),
            "bytes": gtop_bytes,
            "pbr_has_0x0300": bool(pbr.get("has_gtop_0x0300")),
            "plenum_socket_ids": socket_ids(plenum),
        },
        "clips": clip_names(plenum),
    }


def actuation_status(root: Path) -> str:
    hooks = vx.actuation_functions(root / "source" / "actuation.vibe")
    missing = [name for name in vx.ACTUATION_STRICT if name not in hooks]
    return "pass" if not missing else "fail"


def inspect_asset(
    slug: str,
    domain: str,
    wave: int,
    packet: str,
    corridors: dict[str, Any],
) -> dict[str, Any]:
    root = (vx.POIESIS if domain == "poiesis" else vx.ECO) / slug
    role = role_for(slug, packet)
    plenum: dict[str, Any] = {}
    plenum_error = None
    plenum_path = root / "plenum-manifest.json"
    if plenum_path.is_file():
        try:
            loaded = json.loads(plenum_path.read_text(encoding="utf-8"))
            if isinstance(loaded, dict):
                plenum = loaded
            else:
                plenum_error = "plenum-manifest.json is not an object"
        except (OSError, json.JSONDecodeError) as exc:
            plenum_error = f"plenum-manifest.json unreadable ({exc})"
    score, present, missing = layer_score(plenum)
    hmc = root / "dist" / f"{slug}.hmc"
    hmc_bytes = hmc.stat().st_size if hmc.is_file() else None
    hmc_sha = sha256_file(hmc) if hmc.is_file() else None
    assembly_path = root / "dist" / f"{slug}.10d"
    pbr_path = root / "dist" / f"{slug}-pbr.10d"
    assembly_info = vx.parse_10d(assembly_path) if root.is_dir() else {}
    pbr_info = vx.parse_10d(pbr_path) if root.is_dir() else {}
    tri_assembly = int(assembly_info.get("triangles") or 0) if assembly_info.get("valid_magic") else 0
    tri_pbr = int(pbr_info.get("triangles") or 0) if pbr_info.get("valid_magic") else 0
    summary = animation_summary(root, slug, plenum) if root.is_dir() else {
        "SKL2": {"status": "fail", "magic": None, "joint_count_plenum": None},
        "MRP1": {"status": "fail", "lod0_has_0x0201": False, "pbr_has_0x0201": False},
        "EONT": {"status": "fail", "section_type_17": False, "affordance_count": 0, "plenum_triggers": []},
        "GTOP": {"status": "fail", "magic_ok": False, "bytes": 0, "pbr_has_0x0300": False, "plenum_socket_ids": []},
        "clips": [],
    }
    return {
        "slug": slug,
        "packet": packet,
        "wave": wave,
        "domain": domain,
        "role": role,
        "title": plenum.get("title") if isinstance(plenum.get("title"), str) else None,
        "asset_class": plenum.get("asset_class") if isinstance(plenum.get("asset_class"), str) else None,
        "repo_path": str(root),
        "directory_present": root.is_dir(),
        "hmc_path": str(hmc),
        "hmc_bytes": hmc_bytes,
        "hmc_sha256": hmc_sha,
        "hmc_under_24_mib": bool(hmc_bytes is not None and hmc_bytes < HMC_CAP),
        "assembly_10d_bytes": assembly_path.stat().st_size if assembly_path.is_file() else None,
        "pbr_10d_bytes": pbr_path.stat().st_size if pbr_path.is_file() else None,
        "triangle_count_10d": tri_assembly,
        "triangle_count_pbr": tri_pbr,
        "triangle_count": max(tri_assembly, tri_pbr),
        "aabb_min_m": vec3((plenum.get("spatial_topology") or {}).get("aabb_min_m")) if plenum else None,
        "aabb_max_m": vec3((plenum.get("spatial_topology") or {}).get("aabb_max_m")) if plenum else None,
        "completeness_score_0_100": score,
        "six_layers_present": present,
        "six_layers_missing": missing,
        "animation_trigger_summary": summary,
        "historical_epoch_clock": epoch_clock(plenum) if plenum else None,
        "corridor_bindings": bindings_for(slug, role, plenum, corridors) if plenum or role in {"corridor", "biome", "showground"} else [],
        "deferred_story_capsule_sockets": story_sockets(plenum, root) if root.is_dir() else [],
        "plenum_error": plenum_error,
        "VBC1": actuation_status(root) if root.is_dir() else "fail",
    }


def q42_sources(assets: list[dict[str, Any]], domain: str) -> list[dict[str, Any]]:
    rows: list[dict[str, Any]] = []
    for asset in assets:
        if asset["domain"] != domain or not asset["directory_present"]:
            continue
        dist = Path(asset["repo_path"]) / "dist"
        if not dist.is_dir():
            continue
        paths = []
        for path in sorted(dist.glob("*.q42")):
            if (
                path.name in {"index.q42", "taxon.q42", "artefact.q42"}
                or path.name in EXTRA_Q42_NAMES
                or path.name.endswith("-gtop.q42")
            ):
                paths.append(path)
        for path in paths:
            rows.append(
                {
                    "slug": asset["slug"],
                    "role": path.stem,
                    "path": str(path),
                    "bytes": path.stat().st_size,
                    "sha256": sha256_file(path),
                }
            )
    return rows


def file_record(path: Path) -> dict[str, Any]:
    exists = path.is_file()
    return {
        "path": str(path),
        "exists": exists,
        "bytes": path.stat().st_size if exists else None,
        "sha256": sha256_file(path) if exists else None,
    }


def mesh_dest(slug: str) -> Path:
    return MESH_ROOT / slug / f"{slug}.obj"


def open_licensed_photo(slug: str) -> dict[str, Any] | None:
    folder = REFERENCES / slug
    prov_path = folder / "PROVENANCE.json"
    if not prov_path.is_file():
        return None
    try:
        doc = json.loads(prov_path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return None
    files = doc.get("files") if isinstance(doc.get("files"), list) else []
    for item in files:
        if not isinstance(item, dict) or not isinstance(item.get("filename"), str):
            continue
        path = folder / item["filename"]
        if path.suffix.lower() not in {".jpg", ".jpeg", ".png", ".webp"} or not path.is_file():
            continue
        spdx = item.get("spdx_license") if isinstance(item.get("spdx_license"), str) else doc.get("spdx_license")
        kind = item.get("reference_kind") or doc.get("reference_kind") or "open_licensed_photograph"
        if spdx not in ALLOWED_REFERENCE_SPDX or kind != "open_licensed_photograph":
            continue
        record = file_record(path)
        expect = item.get("sha256") if isinstance(item.get("sha256"), str) else None
        record.update(
            {
                "reference_kind": "open_licensed_photograph",
                "spdx_license": spdx,
                "attribution_notice": item.get("attribution_notice") or doc.get("attribution_notice"),
                "creator": item.get("creator") or doc.get("creator"),
                "origin_uri": item.get("origin_uri") or doc.get("origin_uri"),
                "provenance": str(prov_path),
                "sha256_matches_provenance": expect is None or expect == record["sha256"],
                "usable": True,
            }
        )
        return record
    return None


def studio_plate(root: Path) -> dict[str, Any] | None:
    path = root / "previews" / "three-quarter-view-assumed.png"
    if not path.is_file():
        return None
    record = file_record(path)
    record["relative"] = "previews/three-quarter-view-assumed.png"
    record["reference_kind"] = "multimaterial_studio_plate"
    try:
        clusters, width, height = vq.chromatic_clusters(path)
    except (OSError, ValueError, zlib.error, struct.error) as exc:
        record.update(chromatic_error=str(exc), usable=False)
        return record
    record.update(
        chromatic_clusters=clusters,
        width=width,
        height=height,
        usable=clusters >= 3 and width == 2048 and height == 2048,
    )
    return record


def choose_reference(slug: str, root: Path) -> tuple[dict[str, Any] | None, str]:
    photo = open_licensed_photo(slug)
    if photo is not None:
        return photo, "open_licensed_photograph"
    plate = studio_plate(root)
    return plate, "multimaterial_studio_plate"


def profile_a_common(asset: dict[str, Any]) -> dict[str, Any]:
    return {
        "hardware_profile": "profile_a_nvidia_gpu_cuda_vulkan",
        "preferred_accelerators": ["NVIDIA A100 40GB/80GB", "NVIDIA L4 24GB"],
        "domain": "made_world" if asset["domain"] == "poiesis" else "biosphere",
        "slug": asset["slug"],
        "role": asset["role"],
        "packet": asset["packet"],
        "wave": asset["wave"],
        "launched": False,
        "replaces_sealed_repository": False,
        "sealed_mesh_hmc": asset["hmc_path"],
        "sealed_pbr_10d": str(Path(asset["repo_path"]) / "dist" / f"{asset['slug']}-pbr.10d"),
        "spdx_license": "CC-BY-NC-ND-4.0",
        "attribution_notice": "Copyright (c) 2026 Timothy Charles Holborn",
    }


def attach_image(job: dict[str, Any], image: dict[str, Any] | None) -> None:
    job["reference_image"] = image
    if not image or not image.get("exists") or not image.get("usable", False):
        job["image_path"] = None
        job["reference_kind"] = None if not image else image.get("reference_kind")
        job["argument_status"] = "missing_reference_image" if not image else "rejected_monochrome_or_wrong_size_plate"
        return
    job["image_path"] = image["path"]
    job["reference_kind"] = image.get("reference_kind")
    if image.get("sha256_matches_provenance") is False:
        job["argument_status"] = "reference_sha256_mismatch"
        return
    job["argument_status"] = "complete"


def with_mesh(job: dict[str, Any], slug: str) -> None:
    dest = mesh_dest(slug)
    job["mesh_path"] = str(dest)
    job["mesh_export_required"] = True
    if job.get("argument_status") == "complete" and not dest.is_file():
        job["argument_status"] = "needs_obj_export"


def buddy_jobs(asset: dict[str, Any]) -> list[dict[str, Any]]:
    order = ("buddy-herding-crouch.jpg", "buddy-golden-hour-smile.jpg")
    described = []
    for name in order:
        path = BUDDY_DIR / name
        row = file_record(path)
        expect = vq.BUDDY_SHA256.get(name)
        row["sha256_matches_guard"] = bool(expect) and row.get("sha256") == expect
        row["reference_kind"] = "first_party_photograph"
        described.append(row)
    ready = all(item["exists"] and item["sha256_matches_guard"] for item in described)
    common = profile_a_common(asset)
    common.update(
        {
            "taxon": asset["slug"],
            "creator": "Timothy Charles Holborn",
            "resolution": 1024,
            "texture_size": 4096,
            "require_ovoxel": True,
            "chain_id": asset["slug"],
        }
    )
    multiview = {
        **common,
        "queue_id": "tw28-trellis-multiview-buddy",
        "priority": 0,
        "chain_step": 1,
        "routine": "trellis2_multiview_to_3d",
        "model_id": "microsoft/TRELLIS.2-4B",
        "auto_convert_10d": True,
        "image_paths": [item["path"] for item in described],
        "staged_photos": described,
        "argument_status": "complete" if ready else "missing_staged_photo",
        "purpose": "O-Voxel enrichment from the two byte-identical first-party Buddy photographs. Multiview only.",
    }
    unirig = {
        **common,
        "queue_id": "tw28-unirig-buddy",
        "priority": 1,
        "chain_step": 2,
        "routine": "unirig_auto_skeleton",
        "model_id": "VAST-AI-Research/UniRig",
        "mode": "rig",
        "max_joints": 32,
        "depends_on": "tw28-trellis-multiview-buddy",
        "auto_convert_10d": False,
        "argument_status": "blocked_on_prior_job" if ready else "missing_staged_photo",
        "mesh_path_policy": "prior_job_output_not_yet_on_disk",
        "purpose": "Rig the multiview mesh after that job runs. max_joints is 32. No mesh_path is recorded while launched is false.",
    }
    return [multiview, unirig]


def hunyuan_shape_job(asset: dict[str, Any], image: dict[str, Any] | None, *, queue_id: str, priority: int, purpose: str) -> dict[str, Any]:
    job = profile_a_common(asset)
    job.update(
        {
            "queue_id": queue_id,
            "priority": priority,
            "routine": "hunyuan3d_shape_and_pbr",
            "model_id": "tencent/Hunyuan3D-2.1",
            "mode": "shape_and_pbr",
            "texture_size": 4096,
            "auto_convert_10d": False,
            "purpose": purpose,
        }
    )
    attach_image(job, image)
    with_mesh(job, asset["slug"])
    return job


def source_identity(sources: list[dict[str, Any]]) -> list[tuple[Any, ...]]:
    return sorted((item.get("path"), item.get("bytes"), item.get("sha256")) for item in sources)


def write_source_zip(destination: Path, sources: list[dict[str, Any]]) -> dict[str, Any]:
    destination.parent.mkdir(parents=True, exist_ok=True)
    missing = []
    temporary = destination.with_suffix(destination.suffix + ".partial")
    stored = 0
    with zipfile.ZipFile(temporary, "w", compression=zipfile.ZIP_DEFLATED) as archive:
        for source in sources:
            path = Path(str(source["path"]))
            if not path.is_file():
                missing.append(str(path))
                continue
            archive.write(path, f"{source['slug']}/{path.name}")
            stored += 1
    if missing or stored != len(sources):
        temporary.unlink(missing_ok=True)
        return {"status": "failed", "stored": stored, "expected": len(sources), "missing": missing[:8]}
    temporary.replace(destination)
    return {
        "status": "written",
        "members": stored,
        "bytes": destination.stat().st_size,
        "sha256": sha256_file(destination),
    }


def bind_bundle(job: dict[str, Any], previous: dict[str, Any] | None) -> dict[str, Any]:
    destination = BUNDLE_ROOT / f"{job['queue_id']}-sources.zip"
    previous_sources = previous.get("sources") if isinstance(previous, dict) else None
    same = isinstance(previous_sources, list) and source_identity(previous_sources) == source_identity(job["sources"])
    if same and destination.is_file() and destination.stat().st_size > 0:
        with zipfile.ZipFile(destination) as archive:
            members = sum(1 for info in archive.infolist() if not info.is_dir())
        if members == job["source_count"]:
            digest = sha256_file(destination)
            job["source_path"] = str(destination)
            job["argument_status"] = "complete"
            job["bundle_status"] = "kept_existing"
            job["bundle_sha256"] = digest
            job["bundle_bytes"] = destination.stat().st_size
            job["launched"] = False
            return {
                "queue_id": job["queue_id"],
                "status": "kept",
                "members": members,
                "bytes": job["bundle_bytes"],
                "sha256": digest,
            }
    written = write_source_zip(destination, job["sources"])
    written["queue_id"] = job["queue_id"]
    if written["status"] == "written":
        job["source_path"] = str(destination)
        job["argument_status"] = "complete"
        job["bundle_status"] = "rewritten"
        job["bundle_sha256"] = written["sha256"]
        job["bundle_bytes"] = written["bytes"]
    else:
        job["source_path"] = None
        job["argument_status"] = "needs_aggregate_source_bundle"
        job["bundle_status"] = "failed"
    job["launched"] = False
    return written


def profile_b_job(name: str, domain: str, sources: list[dict[str, Any]]) -> dict[str, Any]:
    return {
        "queue_id": f"tw28-national-vault-{name}",
        "routine": "ontology_factory_wave",
        "hardware_profile": "profile_b_high_ram_cpu",
        "resources": "~83 GB system RAM + NVMe scratch",
        "domain": domain,
        "launched": False,
        "argument_status": "needs_aggregate_source_bundle",
        "source_path": None,
        "intended_outputs": {
            "q42": f"webizen-{name}-national-vault.q42",
            "qar": f"webizen-{name}-national-vault.qar",
        },
        "source_count": len(sources),
        "source_bytes": sum(int(item["bytes"]) for item in sources),
        "sources": sources,
        "purpose": "National .q42/.qar vault. One zip under bundles/ is the source_path. This packet does not launch Colab.",
    }


def vehicle_chain(asset: dict[str, Any], *, priority: int = 10, max_joints: int = 24, shape_purpose: str | None = None, part_purpose: str | None = None) -> list[dict[str, Any]]:
    image, kind = choose_reference(asset["slug"], Path(asset["repo_path"]))
    slug = asset["slug"]
    hunyuan_id = f"tw28-hunyuan-shape-{slug}"
    part_id = f"tw28-partcrafter-{slug}"
    hunyuan = hunyuan_shape_job(
        asset,
        image,
        queue_id=hunyuan_id,
        priority=priority,
        purpose=shape_purpose or "4K shape and PBR from the open-licensed plate, or the multi-material 2048 studio plate when no plate was fetched.",
    )
    hunyuan["chain_id"] = slug
    hunyuan["chain_step"] = 1
    part = profile_a_common(asset)
    part.update(
        {
            "queue_id": part_id,
            "priority": priority + 1,
            "chain_id": slug,
            "chain_step": 2,
            "routine": "partcrafter_decompose_3d",
            "model_id": "wgsxm/PartCrafter",
            "mode": "decompose",
            "target_parts": 14,
            "depends_on": hunyuan_id,
            "auto_convert_10d": False,
            "purpose": part_purpose or "Decompose the manufactured mesh into 14 parts after the shape job. The staged OBJ is the mesh on disk today.",
        }
    )
    attach_image(part, image)
    with_mesh(part, slug)
    unirig = profile_a_common(asset)
    unirig.update(
        {
            "queue_id": f"tw28-unirig-{slug}",
            "priority": priority + 2,
            "chain_id": slug,
            "chain_step": 3,
            "routine": "unirig_auto_skeleton",
            "model_id": "VAST-AI-Research/UniRig",
            "mode": "rig",
            "max_joints": max_joints,
            "depends_on": part_id,
            "auto_convert_10d": False,
            "argument_status": "complete",
            "purpose": f"Rig the manufactured mesh. max_joints is {max_joints}.",
        }
    )
    with_mesh(unirig, slug)
    part["reference_fallback"] = kind == "multimaterial_studio_plate"
    hunyuan["reference_fallback"] = kind == "multimaterial_studio_plate"
    return [hunyuan, part, unirig]


def fauna_chain(asset: dict[str, Any]) -> list[dict[str, Any]]:
    image, kind = choose_reference(asset["slug"], Path(asset["repo_path"]))
    slug = asset["slug"]
    trellis_id = f"tw28-trellis-image-{slug}"
    trellis = profile_a_common(asset)
    trellis.update(
        {
            "queue_id": trellis_id,
            "priority": 30,
            "chain_id": slug,
            "chain_step": 1,
            "routine": "trellis2_image_to_3d",
            "model_id": "microsoft/TRELLIS.2-4B",
            "resolution": 1024,
            "texture_size": 4096,
            "auto_convert_10d": True,
            "require_ovoxel": True,
            "reference_fallback": kind == "multimaterial_studio_plate",
            "purpose": "Single-image O-Voxel enrichment. Open-licensed photo when one is staged, otherwise the multi-material 2048 studio plate.",
        }
    )
    attach_image(trellis, image)
    unirig = profile_a_common(asset)
    unirig.update(
        {
            "queue_id": f"tw28-unirig-{slug}",
            "priority": 31,
            "chain_id": slug,
            "chain_step": 2,
            "routine": "unirig_auto_skeleton",
            "model_id": "VAST-AI-Research/UniRig",
            "mode": "rig",
            "max_joints": 32,
            "depends_on": trellis_id,
            "auto_convert_10d": False,
            "argument_status": "blocked_on_prior_job" if trellis["argument_status"] == "complete" else trellis["argument_status"],
            "mesh_path_policy": "prior_job_output_not_yet_on_disk",
            "purpose": "Rig the trellis mesh after that job runs. max_joints is 32.",
        }
    )
    return [trellis, unirig]


def is_fauna(asset: dict[str, Any]) -> bool:
    return asset["packet"] in FAUNA_PACKETS or asset["slug"] in FUNGI_SLUGS


def is_flora(asset: dict[str, Any]) -> bool:
    if asset["slug"] in FUNGI_SLUGS or asset["slug"] == WAYFINDER_SLUG:
        return False
    return asset["packet"] in FLORA_PACKETS


def is_trellis_organic(asset: dict[str, Any]) -> bool:
    return is_fauna(asset) or is_flora(asset)


def wants_full_manufactured_chain(asset: dict[str, Any]) -> bool:
    if asset["slug"] in PERSONAL_VEHICLES or asset["slug"] == WAYFINDER_SLUG:
        return True
    return asset["role"] in {"landmark", "showground"}


def wants_hunyuan_only(asset: dict[str, Any]) -> bool:
    if wants_full_manufactured_chain(asset):
        return False
    return asset["role"] == "vehicle"


def reference_tally(jobs: list[dict[str, Any]]) -> dict[str, int]:
    photo = fallback = other = 0
    for job in jobs:
        if job.get("reference_kind") == "open_licensed_photograph" and job.get("reference_fallback") is not True:
            photo += 1
        elif job.get("reference_fallback") is True:
            fallback += 1
        else:
            other += 1
    return {"photo": photo, "fallback": fallback, "other": other}


def iter_jobs(queue: dict[str, Any]) -> list[dict[str, Any]]:
    rows = []
    for profile in queue.get("profiles", {}).values():
        rows.extend(profile.get("jobs") or [])
    return rows


def path_check(queue: dict[str, Any]) -> dict[str, Any]:
    missing = []
    checked = 0

    def consider(kind: str, queue_id: str, value: Any) -> None:
        nonlocal checked
        if not isinstance(value, str) or not value:
            return
        checked += 1
        if not Path(value).is_file():
            missing.append({"kind": kind, "queue_id": queue_id, "path": value})

    for job in iter_jobs(queue):
        queue_id = str(job.get("queue_id") or "")
        consider("image_path", queue_id, job.get("image_path"))
        consider("mesh_path", queue_id, job.get("mesh_path"))
        consider("source_path", queue_id, job.get("source_path"))
        for item in job.get("image_paths") or []:
            consider("image_paths", queue_id, item)
    return {"checked": checked, "missing": len(missing), "missing_paths": missing[:40]}


def build_queue(assets: list[dict[str, Any]], previous: dict[str, Any] | None) -> tuple[dict[str, Any], list[dict[str, Any]]]:
    by_slug = {asset["slug"]: asset for asset in assets}
    buddy = by_slug["canis-lupus-familiaris-border-collie"]
    profile_a: list[dict[str, Any]] = buddy_jobs(buddy)
    vehicles = [by_slug[slug] for slug in PERSONAL_VEHICLES]
    for asset in vehicles:
        profile_a.extend(vehicle_chain(asset))
    fauna = [asset for asset in assets if is_fauna(asset)]
    flora = [asset for asset in assets if is_flora(asset)]
    for asset in fauna:
        profile_a.extend(fauna_chain(asset))
    for asset in flora:
        profile_a.extend(fauna_chain(asset))
    manufactured = [asset for asset in assets if wants_full_manufactured_chain(asset) and asset["slug"] not in PERSONAL_VEHICLES]
    for asset in manufactured:
        profile_a.extend(
            vehicle_chain(
                asset,
                priority=20,
                max_joints=24,
                shape_purpose="4K shape and PBR for a landmark, showground, or the epoch wayfinder. Open-licensed plate when staged, otherwise the multi-material 2048 studio plate.",
                part_purpose="Decompose the landmark, showground, or epoch wayfinder into 14 parts after the shape job. The staged OBJ is the mesh on disk today.",
            )
        )
    hunyuan_only = []
    for asset in assets:
        if not wants_hunyuan_only(asset):
            continue
        image, kind = choose_reference(asset["slug"], Path(asset["repo_path"]))
        job = hunyuan_shape_job(
            asset,
            image,
            queue_id=f"tw28-hunyuan-shape-{asset['slug']}",
            priority=20,
            purpose="4K shape and PBR for a manufactured vehicle that is not one of the four personal cars. Open-licensed plate when staged, otherwise the multi-material 2048 studio plate.",
        )
        job["reference_fallback"] = kind == "multimaterial_studio_plate"
        hunyuan_only.append(job)
        profile_a.append(job)
    biosphere_sources = q42_sources(assets, "eco-intent")
    made_sources = q42_sources(assets, "poiesis")
    profile_b = [
        profile_b_job("made-world", "made_world", made_sources),
        profile_b_job("biosphere", "biosphere", biosphere_sources),
    ]
    previous_jobs = {}
    if isinstance(previous, dict):
        for job in iter_jobs(previous):
            if isinstance(job, dict) and isinstance(job.get("queue_id"), str):
                previous_jobs[job["queue_id"]] = job
    bundle_rows = [bind_bundle(job, previous_jobs.get(job["queue_id"])) for job in profile_b]
    vehicle_hunyuan = [job for job in profile_a if job["slug"] in PERSONAL_VEHICLES and job["routine"] == "hunyuan3d_shape_and_pbr"]
    all_hunyuan = [job for job in profile_a if job["routine"] == "hunyuan3d_shape_and_pbr"]
    fauna_trellis = [job for job in profile_a if job["routine"] == "trellis2_image_to_3d" and is_fauna(by_slug[job["slug"]])]
    flora_trellis = [job for job in profile_a if job["routine"] == "trellis2_image_to_3d" and is_flora(by_slug[job["slug"]])]
    fauna_tally = reference_tally(fauna_trellis)
    flora_tally = reference_tally(flora_trellis)
    hunyuan_tally = reference_tally(all_hunyuan)
    part_jobs = [job for job in profile_a if job["routine"] == "partcrafter_decompose_3d"]
    queue = {
        "schema": QUEUE_SCHEMA,
        "packet": "TP-07",
        "base_packet": "TW-28",
        "date": "2026-12-08",
        "launched": False,
        "do_not_launch_from_this_packet": True,
        "wellfair_human_anatomy_atlas_note": (
            "Submit these jobs later, after wellfair_human_anatomy_atlas completes. "
            "This packet records the queue only. It does not wait on that preset and it does not call Colab."
        ),
        "submission_order_when_later_launched": [
            "profile_b national .q42/.qar vaults on the 83 GB CPU profile, including dist/epochs-and-corridors.q42",
            "profile_a Buddy trellis2_multiview_to_3d, then unirig_auto_skeleton max_joints 32",
            "profile_a four personal vehicles: hunyuan3d_shape_and_pbr mode shape_and_pbr texture_size 4096, then partcrafter_decompose_3d target_parts 14, then unirig_auto_skeleton max_joints 24, using the colour-verified red 306 and silver A4 plates",
            "profile_a wild fauna, bioluminescent fungi, and flora: trellis2_image_to_3d resolution 1024 texture_size 4096, then unirig_auto_skeleton max_joints 32, using harvested open-licensed photos or the multi-material 2048 studio plate",
            "profile_a landmarks, showgrounds, and the epoch wayfinder: hunyuan3d_shape_and_pbr texture_size 4096 mode shape_and_pbr, then partcrafter_decompose_3d target_parts 14, then unirig_auto_skeleton max_joints 24",
        ],
        "counts": {
            "profile_b_jobs": len(profile_b),
            "profile_a_jobs": len(profile_a),
            "expansion_repositories": CONTRACT_EXPECT["new_repositories"],
            "trellis_buddy_multiview_jobs": 1,
            "unirig_buddy_jobs": 1,
            "personal_vehicle_slugs": len(PERSONAL_VEHICLES),
            "vehicle_hunyuan_shape_and_pbr_jobs": len(vehicle_hunyuan),
            "vehicle_partcrafter_jobs": sum(1 for job in part_jobs if job["slug"] in PERSONAL_VEHICLES),
            "vehicle_unirig_jobs": sum(1 for job in profile_a if job["slug"] in PERSONAL_VEHICLES and job["routine"] == "unirig_auto_skeleton"),
            "partcrafter_jobs": len(part_jobs),
            "manufactured_unirig_jobs": sum(1 for job in profile_a if job["routine"] == "unirig_auto_skeleton" and not is_trellis_organic(by_slug[job["slug"]]) and job["slug"] != buddy["slug"]),
            "fauna_fungi_species": len(fauna),
            "fauna_fungi_trellis_jobs": len(fauna_trellis),
            "fauna_fungi_unirig_jobs": sum(1 for job in profile_a if is_fauna(by_slug[job["slug"]]) and job["routine"] == "unirig_auto_skeleton"),
            "fauna_fungi_open_license_photo": fauna_tally["photo"],
            "fauna_fungi_studio_plate_fallback": fauna_tally["fallback"],
            "flora_species": len(flora),
            "flora_trellis_jobs": len(flora_trellis),
            "flora_unirig_jobs": sum(1 for job in profile_a if is_flora(by_slug[job["slug"]]) and job["routine"] == "unirig_auto_skeleton"),
            "flora_open_license_photo": flora_tally["photo"],
            "flora_studio_plate_fallback": flora_tally["fallback"],
            "organic_open_license_photo": fauna_tally["photo"] + flora_tally["photo"],
            "organic_studio_plate_fallback": fauna_tally["fallback"] + flora_tally["fallback"],
            "landmark_showground_hunyuan_jobs": sum(1 for job in all_hunyuan if job["role"] in {"landmark", "showground"}),
            "hunyuan_only_vehicle_jobs": len(hunyuan_only),
            "wayfinder_in_full_chain": any(job["slug"] == WAYFINDER_SLUG and job["routine"] == "hunyuan3d_shape_and_pbr" for job in profile_a),
            "hunyuan_shape_and_pbr_jobs": len(all_hunyuan),
            "hunyuan_open_license_photo": hunyuan_tally["photo"],
            "hunyuan_studio_plate_fallback": hunyuan_tally["fallback"],
            "hunyuan_pbr_only_jobs": sum(1 for job in profile_a if job.get("mode") == "pbr_only"),
            "hunyuan_by_role": {
                role: sum(1 for job in all_hunyuan if job["role"] == role)
                for role in ("vehicle", "landmark", "showground")
            },
            "profile_b_source_q42": len(biosphere_sources) + len(made_sources),
            "epochs_and_corridors_q42": sum(1 for item in made_sources if str(item.get("path", "")).endswith("epochs-and-corridors.q42")),
            "bundles_kept": sum(1 for row in bundle_rows if row.get("status") == "kept"),
            "bundles_rewritten": sum(1 for row in bundle_rows if row.get("status") == "written"),
        },
        "profiles": {
            "profile_b_high_ram_cpu": {"jobs": profile_b},
            "profile_a_nvidia_gpu_cuda_vulkan": {"jobs": profile_a},
        },
    }
    queue["path_check"] = path_check(queue)
    queue["counts"]["paths_checked"] = queue["path_check"]["checked"]
    queue["counts"]["paths_missing"] = queue["path_check"]["missing"]
    queue["bundle_rows"] = bundle_rows
    return queue, bundle_rows


def read_log(path: Path | None) -> tuple[str, str]:
    if path is None or not path.is_file():
        return "", "verifier log missing"
    raw = path.read_bytes()
    if raw.startswith(b"\xff\xfe") or raw.startswith(b"\xfe\xff"):
        text = raw.decode("utf-16")
        encoding = "utf-16"
    elif raw.startswith(b"\xef\xbb\xbf"):
        text = raw.decode("utf-8-sig")
        encoding = "utf-8-sig"
    else:
        text = raw.decode("utf-8", errors="replace")
        encoding = "utf-8"
    return text, encoding


def parse_verifier(text: str) -> dict[str, Any]:
    by_slug: dict[str, dict[str, Any]] = {}
    current: str | None = None
    summary = None
    for line in text.splitlines():
        if line.startswith("-- "):
            parts = line.split()
            current = parts[1] if len(parts) > 1 else None
            if current:
                by_slug[current] = {"pass": None, "failures": []}
            continue
        if current and line.startswith("  PASS"):
            by_slug[current]["pass"] = True
            continue
        if current and line.startswith("  FAIL"):
            by_slug[current]["pass"] = False
            by_slug[current]["failures"].append(line.strip())
            continue
        if line.startswith("checked "):
            summary = line.strip()
    checked = failed = None
    if summary:
        match = re.search(r"checked\s+(\d+);\s+failed\s+(\d+)", summary)
        if match:
            checked = int(match.group(1))
            failed = int(match.group(2))
    return {"by_slug": by_slug, "summary": summary, "checked": checked, "failed": failed}


def group_slugs(assets: list[dict[str, Any]], wanted: set[str]) -> dict[int, list[str]]:
    grouped: dict[int, list[str]] = defaultdict(list)
    for asset in assets:
        if asset["slug"] in wanted:
            grouped[int(asset["wave"])].append(asset["slug"])
    return dict(sorted(grouped.items()))


def failure_buckets(by_slug: dict[str, dict[str, Any]]) -> dict[str, int]:
    buckets = {"binary": 0, "animation": 0, "trigger": 0, "schema": 0, "DOM-AX-1": 0, "privacy": 0, "other": 0}
    for row in by_slug.values():
        for item in row.get("failures") or []:
            low = item.lower()
            if "dom-ax-1" in low:
                buckets["DOM-AX-1"] += 1
            elif "prohibited" in low or "privacy" in low or "redacted-privacy" in low or "place token" in low:
                buckets["privacy"] += 1
            elif "eont" in low or "affordance" in low or "trigger" in low:
                buckets["trigger"] += 1
            elif "actuation" in low or "skl" in low or "mrp1" in low:
                buckets["animation"] += 1
            elif "plenum" in low or "manifest" in low or "claims" in low or "schema" in low or "json" in low:
                buckets["schema"] += 1
            elif "missing" in low or "10d" in low or "hmc" in low or "magic" in low or "gtop" in low or "qac" in low:
                buckets["binary"] += 1
            else:
                buckets["other"] += 1
    return buckets


def registry_entry(asset: dict[str, Any], verifier_pass: bool | None, prior_sha: str | None) -> dict[str, Any]:
    summary = asset["animation_trigger_summary"]
    row = {
        "slug": asset["slug"],
        "packet": asset["packet"],
        "wave": asset["wave"],
        "domain": asset["domain"],
        "role": asset["role"],
        "path": asset["repo_path"],
        "hmc_path": asset["hmc_path"],
        "hmc_sha256": asset["hmc_sha256"],
        "hmc_bytes": asset["hmc_bytes"],
        "hmc_under_24_mib": asset["hmc_under_24_mib"],
        "assembly_10d_bytes": asset["assembly_10d_bytes"],
        "pbr_10d_bytes": asset["pbr_10d_bytes"],
        "triangle_count": asset["triangle_count"],
        "triangle_count_10d": asset["triangle_count_10d"],
        "triangle_count_pbr": asset["triangle_count_pbr"],
        "SKL2": summary["SKL2"]["status"],
        "MRP1": summary["MRP1"]["status"],
        "EONT": summary["EONT"]["status"],
        "GTOP": summary["GTOP"]["status"],
        "VBC1": asset["VBC1"],
        "eont_affordance_count": summary["EONT"]["affordance_count"],
        "completeness_score_0_100": asset["completeness_score_0_100"],
        "six_layers_present": asset["six_layers_present"],
        "verifier_pass": verifier_pass,
    }
    if prior_sha and asset["hmc_sha256"] and prior_sha != asset["hmc_sha256"]:
        row["prior_hmc_sha256"] = prior_sha
    return row


def build_verdicts(
    assets: list[dict[str, Any]],
    data: dict[str, Any],
    parsed: dict[str, Any],
    exit_code: int | None,
    prior_doc: dict[str, Any],
) -> dict[str, Any]:
    titles = {int(w.get("wave_index")): w.get("title") for w in data.get("waves") or [] if isinstance(w, dict)}
    prior = {}
    for verdict in prior_doc.get("verdicts") or []:
        if isinstance(verdict, dict) and isinstance(verdict.get("wave"), int):
            prior[verdict["wave"]] = {
                "date": prior_doc.get("date"),
                "updated_at": prior_doc.get("updated_at"),
                "verifier": verdict.get("verifier"),
                "verifier_exit_code": verdict.get("verifier_exit_code"),
                "repos_checked": verdict.get("repos_checked"),
                "pass": verdict.get("pass"),
            }
    by_wave: dict[int, list[dict[str, Any]]] = defaultdict(list)
    for asset in assets:
        by_wave[int(asset["wave"])].append(asset)
    verdicts = []
    by_slug = parsed.get("by_slug") or {}
    for wave in sorted(by_wave):
        rows = by_wave[wave]
        packets = sorted({row["packet"] for row in rows})
        repos = []
        slice_failed = 0
        for asset in rows:
            result = by_slug.get(asset["slug"])
            if result is None or result.get("pass") is None:
                passed = None
            else:
                passed = bool(result.get("pass"))
                if not passed:
                    slice_failed += 1
            summary = asset["animation_trigger_summary"]
            repos.append(
                {
                    "slug": asset["slug"],
                    "packet": asset["packet"],
                    "domain": asset["domain"],
                    "path": asset["repo_path"],
                    "pass": passed,
                    "hmc_sha256": asset["hmc_sha256"],
                    "hmc_bytes": asset["hmc_bytes"],
                    "hmc_under_24_mib": asset["hmc_under_24_mib"],
                    "SKL2": summary["SKL2"]["status"],
                    "MRP1": summary["MRP1"]["status"],
                    "EONT": summary["EONT"]["status"],
                    "GTOP": summary["GTOP"]["status"],
                    "VBC1": asset["VBC1"],
                    "completeness_score_0_100": asset["completeness_score_0_100"],
                }
            )
        rollups = []
        for packet in packets:
            subset = [row for row in rows if row["packet"] == packet]
            bytes_present = [row["hmc_bytes"] for row in subset if isinstance(row["hmc_bytes"], int)]
            scores = [row["completeness_score_0_100"] for row in subset]
            packet_failed = 0
            for row in subset:
                result = by_slug.get(row["slug"])
                if result is not None and result.get("pass") is False:
                    packet_failed += 1
            rollups.append(
                {
                    "packet": packet,
                    "domain": subset[0]["domain"] if subset else None,
                    "repos": len(subset),
                    "pass": packet_failed == 0 and all(
                        (by_slug.get(row["slug"]) or {}).get("pass") is True for row in subset
                    ),
                    "hmc_bytes_max": max(bytes_present) if bytes_present else None,
                    "completeness_score_0_100_min": min(scores) if scores else None,
                }
            )
        wave_pass = slice_failed == 0 and all(item.get("pass") is True for item in repos)
        verdicts.append(
            {
                "wave": wave,
                "id": f"Wave {wave}",
                "title": titles.get(wave),
                "packets": packets,
                "pass": wave_pass,
                "verifier": VERIFIER_CMD + " (wave slice of the single fleet run)",
                "verifier_exit_code": exit_code if (exit_code == 0 or slice_failed) else None,
                "slice_failed": slice_failed,
                "repos_checked": len(rows),
                "repos_failed": slice_failed,
                "failures": failure_buckets(
                    {row["slug"]: by_slug.get(row["slug"]) or {"failures": []} for row in rows}
                ),
                "packet_rollups": rollups,
                "prior_integrator_record": prior.get(wave),
                "repositories": repos,
            }
        )
    return {
        "schema": "webizen.timeline-world-expansion-wave-verdicts/v1",
        "date": "2026-12-08",
        "updated_at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "integrator": "TW-28",
        "all_waves_verifier": {
            "command": VERIFIER_CMD,
            "exit_code": exit_code,
            "checked": parsed.get("checked"),
            "failed": parsed.get("failed"),
            "summary": parsed.get("summary"),
        },
        "verdicts": verdicts,
    }


def fmt_groups(grouped: dict[int, list[str]]) -> str:
    if not grouped:
        return "_None._\n"
    lines = []
    for wave, slugs in grouped.items():
        lines.append(f"- Wave {wave} ({len(slugs)}): {', '.join(slugs)}")
    return "\n".join(lines) + "\n"


def component_disagreements(assets: list[dict[str, Any]], by_slug: dict[str, dict[str, Any]]) -> list[str]:
    rows = []
    for asset in assets:
        result = by_slug.get(asset["slug"])
        if not result or result.get("pass") is not True:
            continue
        summary = asset["animation_trigger_summary"]
        flags = {
            "SKL2": summary["SKL2"]["status"],
            "MRP1": summary["MRP1"]["status"],
            "EONT": summary["EONT"]["status"],
            "GTOP": summary["GTOP"]["status"],
            "VBC1": asset["VBC1"],
        }
        bad = [name for name, status in flags.items() if status != "pass"]
        if bad or asset["completeness_score_0_100"] != 100 or not asset["hmc_sha256"]:
            rows.append(
                f"{asset['slug']}: verifier PASS but index read {', '.join(bad) or 'score/hash'} "
                f"score={asset['completeness_score_0_100']}"
            )
    return rows


def collect_sha_problems(node: Any, bad: list[str], count: list[int], path: str = "") -> None:
    if isinstance(node, dict):
        for key, value in node.items():
            child = f"{path}.{key}" if path else key
            if key == "sha256" or key.endswith("sha256"):
                count[0] += 1
                if not isinstance(value, str) or not SHA_RE.match(value):
                    bad.append(child)
            else:
                collect_sha_problems(value, bad, count, child)
    elif isinstance(node, list):
        for index, value in enumerate(node):
            collect_sha_problems(value, bad, count, f"{path}[{index}]")


def plate_digest_lines(queue: dict[str, Any]) -> list[str]:
    rows: list[str] = []
    for job in iter_jobs(queue):
        routine = job.get("routine")
        if routine == "trellis2_multiview_to_3d":
            for item in job.get("staged_photos") or []:
                if isinstance(item, dict):
                    rows.append(f"- `{job.get('slug')}` first_party_photograph `{item.get('sha256')}`")
            continue
        if routine not in {"trellis2_image_to_3d", "hunyuan3d_shape_and_pbr"}:
            continue
        image = job.get("reference_image") if isinstance(job.get("reference_image"), dict) else {}
        rows.append(f"- `{job.get('slug')}` {job.get('reference_kind') or 'missing'} `{image.get('sha256') or 'missing'}`")
    return rows


def build_report(ctx: dict[str, Any]) -> str:
    assets: list[dict[str, Any]] = ctx["assets"]
    parsed = ctx["parsed"]
    exit_code = ctx["exit_code"]
    queue = ctx["queue"]
    disagreements = ctx["disagreements"]
    by_slug = parsed.get("by_slug") or {}
    fail_lines = []
    for asset in assets:
        result = by_slug.get(asset["slug"])
        if not result:
            continue
        for item in result.get("failures") or []:
            fail_lines.append(f"- `{asset['slug']}`: {scrub(item)}")
    missing_from_log = [asset["slug"] for asset in assets if asset["slug"] not in by_slug]
    sha_values = [asset["hmc_sha256"] for asset in assets if isinstance(asset.get("hmc_sha256"), str)]
    scores = [asset["completeness_score_0_100"] for asset in assets]
    aabb_present = sum(1 for asset in assets if asset["aabb_min_m"] and asset["aabb_max_m"])
    story_assets = sum(1 for asset in assets if asset["deferred_story_capsule_sockets"])
    story_rows = sum(len(asset["deferred_story_capsule_sockets"]) for asset in assets)
    socket_rows = sum(
        1
        for asset in assets
        for row in asset["deferred_story_capsule_sockets"]
        if row.get("form") == "socket"
    )
    drift = ctx["drift"]
    pre = ctx["pre_existing"]
    counts = queue["counts"]
    gate_reason = ctx["gate_reason"]
    pass_text = "true" if ctx["pass_value"] else "false"
    exit_text = "unrecorded" if exit_code is None else str(exit_code)
    checked = parsed.get("checked")
    failed = parsed.get("failed")
    lines = [
        "# Fleet expansion report",
        "",
        "**Packet:** TP-07 (fleet index refresh of TW-28, queue v3)",
        "**Date:** 2026-12-08",
        f"**pass:** {pass_text}",
        "",
        "Human-rights note: these repositories are custodial models under human dignity, human agency, moral rights, and the Permissive Commons. They are not a claim over any natural person.",
        "",
        "## Verifier",
        "",
        f"Command: `{VERIFIER_CMD}`",
        "",
        f"verifier_exit_code: {exit_text}",
        f"log_encoding: {ctx['log_encoding']}",
        f"log_summary: {parsed.get('summary') or 'not found'}",
        f"checked: {checked if checked is not None else 'not found'}",
        f"failed: {failed if failed is not None else 'not found'}",
        f"log_slugs: {len(by_slug)}",
        f"expansion_slugs: {len(assets)}",
        f"slugs_missing_from_log: {len(missing_from_log)}",
        "",
    ]
    if missing_from_log:
        lines.append("Missing from the verifier log: " + ", ".join(missing_from_log))
        lines.append("")
    lines.append("### Failure list")
    lines.append("")
    if fail_lines:
        lines.extend(fail_lines)
    else:
        lines.append("_No per-slug FAIL lines in the verifier log._")
    lines.extend(
        [
            "",
            "## Discovery",
            "",
            f"Packet status figure: {CONTRACT_EXPECT['new_repositories']} new repositories "
            f"({CONTRACT_EXPECT['poiesis']} poiesis + {CONTRACT_EXPECT['eco_intent']} eco-intent). "
            f"Contract pre-existing directory figure: {CONTRACT_EXPECT['pre_existing_directories']}.",
            "",
            f"- Expansion slugs in work-packets owned paths: {len(assets)}",
            f"- Poiesis expansion slugs: {sum(1 for a in assets if a['domain'] == 'poiesis')}",
            f"- Eco-intent expansion slugs: {sum(1 for a in assets if a['domain'] == 'eco-intent')}",
            f"- Expansion directories present: {sum(1 for a in assets if a['directory_present'])}",
            f"- Expansion directories missing: {sum(1 for a in assets if not a['directory_present'])}",
            f"- Slug collisions (same name in both trees): {len(ctx['collisions'])}",
            f"- Poiesis child directories: {ctx['dir_counts']['poiesis']}",
            f"- Eco-intent child directories: {ctx['dir_counts']['eco_intent']}",
            f"- Child directories that are not expansion slugs: {len(pre)}",
            f"- Sealed pre-existing model repos (plenum and dist/*.hmc, not hashed as new): {ctx['sealed_pre_existing_count']}",
            f"- Sealed pre-existing figure matches 131: {ctx['sealed_pre_existing_count'] == 131}",
            "",
        ]
    )
    if ctx["collisions"]:
        lines.append("Collisions: " + ", ".join(ctx["collisions"]))
        lines.append("")
    missing_dirs = [a["slug"] for a in assets if not a["directory_present"]]
    if missing_dirs:
        lines.append("Missing expansion directories: " + ", ".join(missing_dirs))
        lines.append("")
    lines.extend(
        [
            "Pre-existing directory names are listed in `plenum-zone-staging.json` under `excluded_pre_existing_directories`. They are not new assets and they were not hashed.",
            "",
            "Directories that are neither the sealed 131 nor expansion slugs:",
            "",
            *[
                f"- `{item['tree']}/{item['name']}` ({item['kind']})"
                for item in ctx["not_sealed_pre_existing"]
            ],
            "",
            "## Registry coverage before TW-28",
            "",
            f"Prior `expansion-registry.json` repository_count field: {ctx['prior_count_field']}",
            f"Prior repository rows: {ctx['prior_slug_count']}",
            f"Prior waves_recorded: {', '.join(str(w) for w in ctx['prior_waves']) or 'none'}",
            f"Expansion slugs already in that registry: {len(ctx['in_registry'])}",
            f"Expansion slugs not in that registry: {len(ctx['not_in_registry'])}",
            "",
            "### In the registry",
            "",
            fmt_groups(group_slugs(assets, ctx["in_registry"])),
            "### Not in the registry",
            "",
            fmt_groups(group_slugs(assets, ctx["not_in_registry"])),
            f"Prior registry rows whose slug is not an expansion slug: {len(ctx['registry_orphans'])}",
            "",
        ]
    )
    if ctx["registry_orphans"]:
        lines.append("Orphans: " + ", ".join(ctx["registry_orphans"]))
        lines.append("")
    lines.extend(
        [
            "## Registry after TW-28",
            "",
            f"Rows written: {len(ctx['sealed_rows'])}",
            f"Rows with a 64-hex .hmc SHA-256: {sum(1 for row in ctx['sealed_rows'] if isinstance(row.get('hmc_sha256'), str))}",
            f"Rows with a triangle count: {sum(1 for row in ctx['sealed_rows'] if isinstance(row.get('triangle_count'), int) and row['triangle_count'] > 0)}",
            f"Prior overlapping SHA-256 values that changed: {len(drift)}",
            "",
        ]
    )
    if drift:
        for item in drift:
            lines.append(f"- `{item['slug']}` prior `{item['prior_hmc_sha256']}` now `{item['hmc_sha256']}`")
        lines.append("")
    else:
        lines.append("_No SHA-256 drift on slugs that were already in the registry and still have a readable .hmc._")
        lines.append("")
    focus = []
    for slug in ("eucalyptus-rossii", "angophora-costata"):
        result = by_slug.get(slug)
        if result is None:
            focus.append(f"- `{slug}`: not in this verifier log")
        elif result.get("pass") is True:
            focus.append(f"- `{slug}`: PASS in this --all-waves log")
        else:
            focus.append(f"- `{slug}`: FAIL in this --all-waves log")
    lines.extend(
        [
            "## Visual inspection this packet",
            "",
            "TP-07 did not resculpt meshes and did not rewrite preview PNGs inside poiesis or eco-intent. Those trees belong to earlier packets. This packet inspected the already rendered epoch wayfinder plates and the two colour-verified vehicle photographs.",
            "",
            "- `webizen-epoch-corridor-navigator` three-quarter and turnaround plates show a stepped octagonal plinth, pale pedestal, bronze year-ring dial, and a gnomon, grounded on the base.",
            "- `references/peugeot-306-cabriolet-red/peugeot-306-cabriolet-red-reference.jpg` is a red Peugeot 306 Cabriolet with a black soft top, not a yellow car.",
            "- `references/audi-a4-avant-2009-silver/audi-a4-avant-2009-silver-reference.jpg` is a silver Audi A4 Avant, not a white car.",
            "- `eucalyptus-rossii` and `angophora-costata` were not re-opened as PNG files by this packet. The expansion log says:",
            *focus,
            "",
            "## Refinement verifier",
            "",
            f"Command: `{REFINE_VERIFIER_CMD}`",
            "",
            f"refinement_verifier_exit_code: {ctx['refine_exit_text']}",
            f"refinement_log_encoding: {ctx['refine_log_encoding']}",
            f"refinement_log_summary: {ctx['refine_parsed'].get('summary') or 'not found'}",
            f"refinement_checked: {ctx['refine_parsed'].get('checked') if ctx['refine_parsed'].get('checked') is not None else 'not found'}",
            f"refinement_failed: {ctx['refine_parsed'].get('failed') if ctx['refine_parsed'].get('failed') is not None else 'not found'}",
            f"refinement_log_slugs: {len(ctx['refine_parsed'].get('by_slug') or {})}",
            "",
            "### Refinement failure list",
            "",
            *(ctx["refine_fail_lines"] or ["_No per-slug FAIL lines in the refinement verifier log._"]),
            "",
            "## Pass 3 polish verifier",
            "",
            f"Command: `{PASS3_VERIFIER_CMD}`",
            "",
            f"pass3_verifier_exit_code: {ctx['pass3_exit_text']}",
            f"pass3_log_encoding: {ctx['pass3_log_encoding']}",
            f"pass3_log_summary: {ctx['pass3_parsed'].get('summary') or 'not found'}",
            f"pass3_checked: {ctx['pass3_parsed'].get('checked') if ctx['pass3_parsed'].get('checked') is not None else 'not found'}",
            f"pass3_failed: {ctx['pass3_parsed'].get('failed') if ctx['pass3_parsed'].get('failed') is not None else 'not found'}",
            f"pass3_open_licensed_photo_folders: {ctx['pass3_photo_folders']}",
            f"pass3_references_line: {ctx['pass3_references_line']}",
            "",
            "### Pass 3 failure list",
            "",
            *(ctx["pass3_fail_lines"] or ["_No per-slug FAIL lines in the pass 3 verifier log._"]),
            "",
            "## Colab enrichment queue",
            "",
            f"Not launched. Schema `{queue.get('schema')}`. `launched` is false.",
            "The wellfair_human_anatomy_atlas preset is a scheduling note only. This packet did not wait on it and did not call Colab.",
            "",
            f"- Profile B jobs (83 GB RAM national .q42/.qar vaults): {counts['profile_b_jobs']}",
            f"- Profile B sealed .q42 inputs listed: {counts['profile_b_source_q42']}",
            f"- Bundles kept / rewritten: {counts['bundles_kept']} / {counts['bundles_rewritten']}",
            f"- Profile A jobs: {counts['profile_a_jobs']}",
            f"- Buddy multiview jobs / Buddy rig jobs: {counts['trellis_buddy_multiview_jobs']} / {counts['unirig_buddy_jobs']}",
            f"- Personal vehicles / their shape jobs / part jobs / rig jobs: {counts['personal_vehicle_slugs']} / {counts['vehicle_hunyuan_shape_and_pbr_jobs']} / {counts['vehicle_partcrafter_jobs']} / {counts['vehicle_unirig_jobs']}",
            f"- Fauna and bioluminescent fungi species / photo plates / studio-plate fallbacks: {counts['fauna_fungi_species']} / {counts['fauna_fungi_open_license_photo']} / {counts['fauna_fungi_studio_plate_fallback']}",
            f"- Flora species / photo plates / studio-plate fallbacks: {counts['flora_species']} / {counts['flora_open_license_photo']} / {counts['flora_studio_plate_fallback']}",
            f"- Organic photo plates / studio-plate fallbacks (fauna + fungi + flora): {counts['organic_open_license_photo']} / {counts['organic_studio_plate_fallback']}",
            f"- Landmark and showground shape jobs, including the epoch wayfinder when its role is landmark: {counts['landmark_showground_hunyuan_jobs']}",
            f"- Hunyuan-only manufactured vehicles (tram, not the four personal cars): {counts['hunyuan_only_vehicle_jobs']}",
            f"- Epoch wayfinder is on the shape, part, and rig chain: {counts['wayfinder_in_full_chain']}",
            f"- PartCrafter jobs (personal vehicles + landmarks + showgrounds + wayfinder): {counts['partcrafter_jobs']}",
            f"- epochs-and-corridors.q42 members in the made-world vault: {counts['epochs_and_corridors_q42']}",
            f"- Hunyuan shape_and_pbr jobs: {counts['hunyuan_shape_and_pbr_jobs']}",
            f"- Hunyuan photo plates / studio-plate fallbacks: {counts['hunyuan_open_license_photo']} / {counts['hunyuan_studio_plate_fallback']}",
            f"- Hunyuan jobs with mode pbr_only: {counts['hunyuan_pbr_only_jobs']}",
            f"- Hunyuan vehicles / landmarks / showgrounds: {counts['hunyuan_by_role']['vehicle']} / {counts['hunyuan_by_role']['landmark']} / {counts['hunyuan_by_role']['showground']}",
            f"- image_path, mesh_path, source_path, and image_paths checked: {counts['paths_checked']}",
            f"- Those paths missing on disk: {counts['paths_missing']}",
            "",
            "Buddy's two staged photos are `references/buddy/buddy-herding-crouch.jpg` and `references/buddy/buddy-golden-hour-smile.jpg`. Their bytes were checked against the guarded digests and were not rewritten.",
            "",
            "### Bundle SHA-256",
            "",
            *(ctx["bundle_digest_lines"] or ["_No bundle rows._"]),
            "",
            "### Reference plate SHA-256",
            "",
            *(ctx["plate_digest_lines"] or ["_No reference plates were recorded._"]),
            "",
            "## Plenum zone staging",
            "",
            f"Assets indexed: {len(assets)}",
            f".hmc SHA-256 values recorded on assets: {len(sha_values)}",
            f".hmc byte sizes recorded: {sum(1 for a in assets if isinstance(a.get('hmc_bytes'), int))}",
            f"Assembly .10d byte sizes recorded: {sum(1 for a in assets if isinstance(a.get('assembly_10d_bytes'), int))}",
            f"PBR .10d byte sizes recorded: {sum(1 for a in assets if isinstance(a.get('pbr_10d_bytes'), int))}",
            f"Triangle counts recorded: {sum(1 for a in assets if isinstance(a.get('triangle_count'), int) and a['triangle_count'] > 0)}",
            f"Triangle count min / max: {(min(a['triangle_count'] for a in assets) if assets else 'n/a')} / {(max(a['triangle_count'] for a in assets) if assets else 'n/a')}",
            f"AABB min and max both present: {aabb_present}",
            f"Completeness score min / max: {min(scores) if scores else 'n/a'} / {max(scores) if scores else 'n/a'}",
            f"Assets at completeness 100: {sum(1 for s in scores if s == 100)}",
            f"Assets with a deferred Story Capsule socket or anchor: {story_assets}",
            f"Deferred Story Capsule rows: {story_rows}",
            f"Rows whose form is socket: {socket_rows}",
            f"Corridor-binding rows: {sum(len(a['corridor_bindings']) for a in assets)}",
            "",
            "No private residential coordinates are copied. Corridor bindings use public route names, biome ids, and the 2013-2026 HistoricalEpochClock only.",
            "",
            f"Corridor catalog note: {ctx['corridor_note'] or 'loaded'}",
            "",
            "## Index disagreements",
            "",
            f"Verifier PASS rows whose local SKL2/MRP1/EONT/GTOP/VBC1 read was not all pass: {len(disagreements)}",
            "",
        ]
    )
    if disagreements:
        for item in disagreements:
            lines.append(f"- {item}")
        lines.append("")
    else:
        lines.append("_None._")
        lines.append("")
    lines.extend(
        [
            "## Gate",
            "",
            f"- UTF-8 JSON parse of both queue files: {ctx['json_ok']}",
            f"- SHA-256 fields checked after write: {ctx['sha_count']}",
            f"- SHA-256 fields that are not 64 hex characters: {ctx['sha_bad']}",
            f"- Report exists and states verifier exit code {exit_text}: {ctx['report_matches']}",
            f"- Expansion process exit was 0: {exit_code == 0}",
            f"- Expansion log summary agrees with the process exit: {ctx['summary_agrees']}",
            f"- Refinement process exit was 0: {ctx['refine_exit'] == 0}",
            f"- Refinement log summary agrees: {ctx['refine_summary_agrees']}",
            f"- Pass 3 process exit was 0: {ctx['pass3_exit'] == 0}",
            f"- Pass 3 log summary agrees: {ctx['pass3_summary_agrees']}",
            f"- Queue schema is v3 and launched is false: {ctx['queue_ok']}",
            f"- Queue paths missing: {counts['paths_missing']}",
            f"- epochs-and-corridors.q42 bundled: {counts.get('epochs_and_corridors_q42') == 1}",
            f"- pass: {pass_text}",
            f"- Reason: {gate_reason}",
            "",
            "This report does not claim 266/266 unless the expansion, refinement, and pass 3 sections above show exit 0, checked 266, and failed 0.",
            "",
            "## Files written",
            "",
            f"- `{QUEUE_PATH}`",
            f"- `{STAGING_PATH}`",
            f"- `{REPORT_PATH}`",
            f"- `{REGISTRY_PATH}`",
            f"- `{VERDICTS_PATH}`",
            f"- `{REFINEMENT_VERDICTS_PATH}`",
            f"- `{RECEIPT_PATH}`",
            "",
        ]
    )
    return "\n".join(lines)


def pre_existing_kind(tree: str, name: str) -> str:
    root = (vx.POIESIS if tree == "poiesis" else vx.ECO) / name
    plenum = (root / "plenum-manifest.json").is_file()
    dist = root / "dist"
    has_hmc = False
    if dist.is_dir():
        try:
            has_hmc = any(path.is_file() and path.suffix.lower() == ".hmc" for path in dist.iterdir())
        except OSError:
            has_hmc = False
    if plenum and has_hmc:
        return "sealed_model"
    if plenum and not has_hmc:
        return "plenum_without_hmc"
    if has_hmc and not plenum:
        return "hmc_without_plenum_not_modified"
    return "not_a_model_repo"


def refinement_verdict(queue: dict[str, Any], expansion_exit: int | None, refine_exit: int | None, reasons: list[str]) -> dict[str, Any]:
    schema_ok = queue.get("schema") == QUEUE_SCHEMA and queue.get("launched") is False
    missing = int((queue.get("path_check") or {}).get("missing") or 0)
    passed = schema_ok and missing == 0 and expansion_exit == 0 and refine_exit == 0 and not reasons
    return {
        "schema": "webizen.timeline-world-refinement-verdicts/v1",
        "packet": "TP-07",
        "date": "2026-12-08",
        "updated_at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "pass": passed,
        "verifiers": {
            "verify_expansion_repos": {
                "command": VERIFIER_CMD,
                "exit_code": expansion_exit,
                "checked": (queue.get("verifier") or {}).get("checked"),
                "failed": (queue.get("verifier") or {}).get("failed"),
            },
            "verify_refinement_quality": {
                "command": REFINE_VERIFIER_CMD,
                "exit_code": refine_exit,
                "checked": (queue.get("refinement_verifier") or {}).get("checked"),
                "failed": (queue.get("refinement_verifier") or {}).get("failed"),
            },
        },
        "queue": {
            "schema": queue.get("schema"),
            "launched": queue.get("launched"),
            "paths_missing": missing,
            "hunyuan_pbr_only_jobs": (queue.get("counts") or {}).get("hunyuan_pbr_only_jobs"),
        },
        "reason": "the three verifiers exited 0, the queue schema is v3, launched is false, and no image, mesh, or source path is missing" if passed else "; ".join(reasons) or "gate failed",
    }


def photo_folder_count(text: str) -> str:
    for line in text.splitlines():
        if "open-licensed photo folders verified:" in line:
            return line.strip()
    return "not found"


def references_line(text: str) -> str:
    for line in text.splitlines():
        if line.startswith("PASS references") or line.startswith("FAIL references"):
            return line.strip()
    return "not found"


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Build the TP-07 Colab queue v3 and plenum index")
    parser.add_argument("--verifier-log", default="")
    parser.add_argument("--verifier-exit", type=int, default=None)
    parser.add_argument("--refinement-log", default="")
    parser.add_argument("--refinement-exit", type=int, default=None)
    parser.add_argument("--pass3-log", default="")
    parser.add_argument("--pass3-exit", type=int, default=None)
    args = parser.parse_args(argv)

    print("TP-07 scanning expansion repositories", file=sys.stderr)
    data = load_json(PACKETS_PATH)
    prior_registry = load_json(REGISTRY_PATH) if REGISTRY_PATH.is_file() else {}
    prior_verdicts = load_json(VERDICTS_PATH) if VERDICTS_PATH.is_file() else {}
    prior_rows = [row for row in prior_registry.get("repositories") or [] if isinstance(row, dict)]
    prior_by_slug = {row.get("slug"): row for row in prior_rows if isinstance(row.get("slug"), str)}
    packets = packet_map(data)
    jobs = vx.expansion_slugs()
    corridors, corridor_note = load_corridors()
    assets = []
    for index, (slug, domain, wave) in enumerate(jobs, start=1):
        assets.append(inspect_asset(slug, domain, wave, packets.get(slug, "unmapped"), corridors))
        if index % 25 == 0:
            print(f"  inspected {index}/{len(jobs)}", file=sys.stderr)
    print(f"  inspected {len(jobs)}", file=sys.stderr)

    poi_dirs = child_dirs(vx.POIESIS)
    eco_dirs = child_dirs(vx.ECO)
    expansion = {asset["slug"] for asset in assets}
    pre_existing = [{"name": name, "tree": "poiesis"} for name in poi_dirs if name not in expansion]
    pre_existing += [{"name": name, "tree": "eco-intent"} for name in eco_dirs if name not in expansion]
    for row in pre_existing:
        row["kind"] = pre_existing_kind(row["tree"], row["name"])
    sealed_pre_existing_count = sum(1 for row in pre_existing if row["kind"] == "sealed_model")
    not_sealed_pre_existing = [row for row in pre_existing if row["kind"] != "sealed_model"]
    collisions = sorted(
        asset["slug"]
        for asset in assets
        if (vx.POIESIS / asset["slug"]).is_dir() and (vx.ECO / asset["slug"]).is_dir()
    )
    in_registry = {asset["slug"] for asset in assets if asset["slug"] in prior_by_slug}
    not_in_registry = {asset["slug"] for asset in assets if asset["slug"] not in prior_by_slug}
    registry_orphans = sorted(slug for slug in prior_by_slug if slug not in expansion)
    drift = []
    for asset in assets:
        prior = prior_by_slug.get(asset["slug"]) or {}
        prior_sha = prior.get("hmc_sha256")
        if isinstance(prior_sha, str) and SHA_RE.match(prior_sha) and asset["hmc_sha256"] and prior_sha != asset["hmc_sha256"]:
            drift.append(
                {
                    "slug": asset["slug"],
                    "prior_hmc_sha256": prior_sha,
                    "hmc_sha256": asset["hmc_sha256"],
                }
            )

    log_text, log_encoding = read_log(Path(args.verifier_log) if args.verifier_log else None)
    parsed = parse_verifier(log_text)
    refine_text, refine_log_encoding = read_log(Path(args.refinement_log) if args.refinement_log else None)
    refine_parsed = parse_verifier(refine_text)
    by_slug = parsed.get("by_slug") or {}
    for asset in assets:
        result = by_slug.get(asset["slug"])
        asset["verifier_pass"] = None if not result else result.get("pass")
        asset["verifier_failures"] = [] if not result else [scrub(item) for item in result.get("failures") or []]

    print("TP-07 hashing sealed .q42 inputs and choosing reference plates", file=sys.stderr)
    previous_queue = load_json(QUEUE_PATH) if QUEUE_PATH.is_file() else {}
    queue, bundle_rows = build_queue(assets, previous_queue if isinstance(previous_queue, dict) else {})
    print("TP-07 re-exporting OBJ meshes from sealed PBR .10d", file=sys.stderr)
    import stage_colab_arguments as staging
    mesh_rows = staging.export_meshes(iter_jobs(queue))
    queue["path_check"] = path_check(queue)
    queue["counts"]["paths_checked"] = queue["path_check"]["checked"]
    queue["counts"]["paths_missing"] = queue["path_check"]["missing"]
    queue["counts"]["mesh_export_written"] = sum(1 for row in mesh_rows if row.get("status") == "written")
    queue["counts"]["mesh_export_failed"] = sum(1 for row in mesh_rows if row.get("status") == "failed")
    queue["verifier"] = {
        "command": VERIFIER_CMD,
        "exit_code": args.verifier_exit,
        "checked": parsed.get("checked"),
        "failed": parsed.get("failed"),
        "summary": parsed.get("summary"),
    }
    queue["refinement_verifier"] = {
        "command": REFINE_VERIFIER_CMD,
        "exit_code": args.refinement_exit,
        "checked": refine_parsed.get("checked"),
        "failed": refine_parsed.get("failed"),
        "summary": refine_parsed.get("summary"),
    }
    pass3_text, pass3_log_encoding = read_log(Path(args.pass3_log) if args.pass3_log else None)
    pass3_parsed = parse_verifier(pass3_text)
    queue["pass3_verifier"] = {
        "command": PASS3_VERIFIER_CMD,
        "exit_code": args.pass3_exit,
        "checked": pass3_parsed.get("checked"),
        "failed": pass3_parsed.get("failed"),
        "summary": pass3_parsed.get("summary"),
        "open_licensed_photo_folders": photo_folder_count(pass3_text),
        "references_line": references_line(pass3_text),
    }
    queue["launched"] = False
    clock = corridors.get("historical_epoch_clock") if isinstance(corridors.get("historical_epoch_clock"), dict) else {}
    staging_assets = []
    for asset in assets:
        staging_assets.append(
            {
                "slug": asset["slug"],
                "packet": asset["packet"],
                "wave": asset["wave"],
                "domain": asset["domain"],
                "role": asset["role"],
                "title": asset["title"],
                "asset_class": asset["asset_class"],
                "repo_path": asset["repo_path"],
                "directory_present": asset["directory_present"],
                "hmc_path": asset["hmc_path"],
                "hmc_bytes": asset["hmc_bytes"],
                "hmc_sha256": asset["hmc_sha256"],
                "assembly_10d_bytes": asset["assembly_10d_bytes"],
                "pbr_10d_bytes": asset["pbr_10d_bytes"],
                "triangle_count": asset["triangle_count"],
                "triangle_count_10d": asset["triangle_count_10d"],
                "triangle_count_pbr": asset["triangle_count_pbr"],
                "aabb_min_m": asset["aabb_min_m"],
                "aabb_max_m": asset["aabb_max_m"],
                "completeness_score_0_100": asset["completeness_score_0_100"],
                "six_layers_present": asset["six_layers_present"],
                "six_layers_missing": asset["six_layers_missing"],
                "animation_trigger_summary": asset["animation_trigger_summary"],
                "historical_epoch_clock": asset["historical_epoch_clock"],
                "corridor_bindings": asset["corridor_bindings"],
                "deferred_story_capsule_sockets": asset["deferred_story_capsule_sockets"],
                "verifier_pass": asset["verifier_pass"],
                "in_expansion_registry_before_tw28": asset["slug"] in in_registry,
            }
        )
    staging = {
        "schema": "webizen.plenum-zone-staging/v1",
        "packet": "TP-07",
        "date": "2026-12-08",
        "historical_epoch_clock": {
            "id": "HistoricalEpochClock",
            "valid_from_year": clock.get("valid_from_year") if isinstance(clock.get("valid_from_year"), int) else 2013,
            "valid_to_year": clock.get("valid_to_year") if isinstance(clock.get("valid_to_year"), int) else 2026,
            "tick": clock.get("tick") if isinstance(clock.get("tick"), str) else "calendar_year",
        },
        "verifier": queue["verifier"],
        "discovery": {
            "contract_expect": CONTRACT_EXPECT,
            "expansion_slugs": len(assets),
            "poiesis_expansion_slugs": sum(1 for a in assets if a["domain"] == "poiesis"),
            "eco_intent_expansion_slugs": sum(1 for a in assets if a["domain"] == "eco-intent"),
            "directories_present": sum(1 for a in assets if a["directory_present"]),
            "directories_missing": sum(1 for a in assets if not a["directory_present"]),
            "pre_existing_directory_count": len(pre_existing),
            "pre_existing_matches_131": False,
            "child_directories_not_expansion_slugs": len(pre_existing),
            "sealed_pre_existing_model_repos": sealed_pre_existing_count,
            "sealed_pre_existing_matches_131": sealed_pre_existing_count == 131,
            "not_counted_as_131_or_as_new": [
                {"tree": row["tree"], "name": row["name"], "kind": row["kind"]}
                for row in not_sealed_pre_existing
            ],
            "slug_collisions": collisions,
            "registry_before_count": len(prior_rows),
            "in_registry_before": sorted(in_registry),
            "not_in_registry_before": sorted(not_in_registry),
        },
        "excluded_pre_existing_directories": pre_existing,
        "prior_registry_sha_drift": drift,
        "corridor_catalog_note": corridor_note,
        "assets": staging_assets,
    }
    sealed_rows = []
    for asset in assets:
        if not asset["directory_present"]:
            continue
        prior = prior_by_slug.get(asset["slug"]) or {}
        prior_sha = prior.get("hmc_sha256") if isinstance(prior.get("hmc_sha256"), str) else None
        sealed_rows.append(registry_entry(asset, asset["verifier_pass"], prior_sha if prior_sha and SHA_RE.match(prior_sha) else None))
    registry = {
        "schema": prior_registry.get("schema") or "webizen.timeline-world-expansion-registry/v1",
        "date": "2026-12-08",
        "updated_at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "integrator": "TP-07",
        "hmc_cap_bytes": HMC_CAP,
        "six_layers": list(vx.PLENUM_LAYERS),
        "waves_recorded": sorted({int(row["wave"]) for row in sealed_rows}),
        "repository_count": len(sealed_rows),
        "notes": (
            "TP-07 scanned standalone directories and the prior registry. "
            f"Prior rows: {len(prior_rows)}. Prior waves: {prior_registry.get('waves_recorded')}. "
            f"Expansion slugs already recorded: {len(in_registry)}. "
            f"Expansion slugs added from disk: {len(not_in_registry)}. "
            "Pre-existing directories are not included. SHA-256 values are recomputed from the .hmc files."
        ),
        "repositories": sealed_rows,
    }
    verdicts = build_verdicts(assets, data, parsed, args.verifier_exit, prior_verdicts)
    disagreements = component_disagreements(assets, by_slug)

    write_checked(QUEUE_PATH, dumps(queue))
    write_checked(STAGING_PATH, dumps(staging))
    write_checked(REGISTRY_PATH, dumps(registry))
    write_checked(VERDICTS_PATH, dumps(verdicts))

    json_ok = True
    sha_bad: list[str] = []
    sha_count = [0]
    try:
        queue_text = QUEUE_PATH.read_text(encoding="utf-8")
        staging_text = STAGING_PATH.read_text(encoding="utf-8")
        queue_doc = json.loads(queue_text)
        staging_doc = json.loads(staging_text)
        collect_sha_problems(queue_doc, sha_bad, sha_count)
        collect_sha_problems(staging_doc, sha_bad, sha_count)
    except (OSError, UnicodeError, json.JSONDecodeError) as exc:
        json_ok = False
        queue_doc = {}
        staging_doc = {}
        sha_bad.append(str(exc))

    summary_checked = parsed.get("checked")
    summary_failed = parsed.get("failed")
    summary_agrees = (
        args.verifier_exit is not None
        and summary_checked is not None
        and summary_failed is not None
        and ((args.verifier_exit == 0 and summary_failed == 0) or (args.verifier_exit != 0 and summary_failed != 0))
        and summary_checked == len(assets)
        and len(by_slug) == len(assets)
    )
    refine_by = refine_parsed.get("by_slug") or {}
    refine_checked = refine_parsed.get("checked")
    refine_failed = refine_parsed.get("failed")
    refine_summary_agrees = (
        args.refinement_exit is not None
        and refine_checked is not None
        and refine_failed is not None
        and ((args.refinement_exit == 0 and refine_failed == 0) or (args.refinement_exit != 0 and refine_failed != 0))
        and refine_checked == len(assets)
        and len(refine_by) == len(assets)
    )
    refine_fail_lines = []
    for asset in assets:
        result = refine_by.get(asset["slug"])
        if not result:
            continue
        for item in result.get("failures") or []:
            refine_fail_lines.append(f"- `{asset['slug']}`: {scrub(item)}")
    pass3_by = pass3_parsed.get("by_slug") or {}
    pass3_checked = pass3_parsed.get("checked")
    pass3_failed = pass3_parsed.get("failed")
    pass3_summary_agrees = (
        args.pass3_exit is not None
        and pass3_checked is not None
        and pass3_failed is not None
        and ((args.pass3_exit == 0 and pass3_failed == 0) or (args.pass3_exit != 0 and pass3_failed != 0))
        and pass3_checked == len(assets)
        and len(pass3_by) == len(assets)
        and (args.pass3_exit != 0 or references_line(pass3_text).startswith("PASS references"))
    )
    pass3_fail_lines = []
    for asset in assets:
        result = pass3_by.get(asset["slug"])
        if not result:
            continue
        for item in result.get("failures") or []:
            pass3_fail_lines.append(f"- `{asset['slug']}`: {scrub(item)}")
    image_gaps = 0
    source_gaps = 0
    for job in iter_jobs(queue):
        routine = job.get("routine")
        if routine == "ontology_factory_wave" and not job.get("source_path"):
            source_gaps += 1
        if routine in {"trellis2_image_to_3d", "hunyuan3d_shape_and_pbr", "partcrafter_decompose_3d"} and not job.get("image_path"):
            image_gaps += 1
        if routine == "trellis2_multiview_to_3d":
            paths = [item for item in (job.get("image_paths") or []) if isinstance(item, str)]
            if len(paths) != 2 or any(not Path(item).is_file() for item in paths):
                image_gaps += 1
    queue_ok = (
        queue.get("schema") == QUEUE_SCHEMA
        and queue.get("launched") is False
        and queue["counts"]["hunyuan_pbr_only_jobs"] == 0
        and queue["counts"]["paths_missing"] == 0
        and image_gaps == 0
        and source_gaps == 0
        and queue["counts"].get("epochs_and_corridors_q42") == 1
        and queue["counts"].get("wayfinder_in_full_chain") is True
        and queue["counts"].get("mesh_export_failed", 0) == 0
    )
    exit_text = "unrecorded" if args.verifier_exit is None else str(args.verifier_exit)
    refine_exit_text = "unrecorded" if args.refinement_exit is None else str(args.refinement_exit)
    pass3_exit_text = "unrecorded" if args.pass3_exit is None else str(args.pass3_exit)
    report_matches_placeholder = True
    reasons = []
    if not json_ok:
        reasons.append("queue JSON did not parse as UTF-8")
    if sha_bad:
        reasons.append(f"{len(sha_bad)} SHA-256 fields are not 64 hex characters")
    if args.verifier_exit is None:
        reasons.append("expansion verifier process exit code was not supplied")
    if args.refinement_exit is None:
        reasons.append("refinement verifier process exit code was not supplied")
    if args.pass3_exit is None:
        reasons.append("pass 3 verifier process exit code was not supplied")
    if not summary_agrees:
        reasons.append("expansion verifier log summary does not agree with the process exit code or the expansion slug count")
    if not refine_summary_agrees:
        reasons.append("refinement verifier log summary does not agree with the process exit code or the expansion slug count")
    if not pass3_summary_agrees:
        reasons.append("pass 3 verifier log summary does not agree with the process exit code, the reference gate, or the expansion slug count")
    if args.verifier_exit not in (None, 0):
        reasons.append(f"expansion verifier exit code is {args.verifier_exit}")
    if args.refinement_exit not in (None, 0):
        reasons.append(f"refinement verifier exit code is {args.refinement_exit}")
    if args.pass3_exit not in (None, 0):
        reasons.append(f"pass 3 verifier exit code is {args.pass3_exit}")
    if not queue_ok:
        reasons.append(
            f"queue schema {queue.get('schema')} launched {queue.get('launched')} "
            f"paths_missing {queue['counts']['paths_missing']} image_gaps {image_gaps} source_gaps {source_gaps} "
            f"pbr_only {queue['counts']['hunyuan_pbr_only_jobs']}"
        )
    pass_value = not reasons
    gate_reason = "all gate conditions hold" if pass_value else "; ".join(reasons)
    ctx = {
        "assets": assets,
        "parsed": parsed,
        "exit_code": args.verifier_exit,
        "queue": queue,
        "disagreements": disagreements,
        "drift": drift,
        "pre_existing": pre_existing,
        "sealed_pre_existing_count": sealed_pre_existing_count,
        "not_sealed_pre_existing": not_sealed_pre_existing,
        "dir_counts": {"poiesis": len(poi_dirs), "eco_intent": len(eco_dirs)},
        "collisions": collisions,
        "in_registry": in_registry,
        "not_in_registry": not_in_registry,
        "registry_orphans": registry_orphans,
        "prior_count_field": prior_registry.get("repository_count"),
        "prior_slug_count": len(prior_rows),
        "prior_waves": list(prior_registry.get("waves_recorded") or []),
        "sealed_rows": sealed_rows,
        "corridor_note": corridor_note,
        "json_ok": json_ok,
        "sha_count": sha_count[0],
        "sha_bad": len(sha_bad),
        "report_matches": report_matches_placeholder,
        "summary_agrees": summary_agrees,
        "pass_value": pass_value,
        "gate_reason": gate_reason,
        "log_encoding": log_encoding,
        "refine_parsed": refine_parsed,
        "refine_exit": args.refinement_exit,
        "refine_exit_text": refine_exit_text,
        "refine_log_encoding": refine_log_encoding,
        "refine_summary_agrees": refine_summary_agrees,
        "refine_fail_lines": refine_fail_lines,
        "pass3_parsed": pass3_parsed,
        "pass3_exit": args.pass3_exit,
        "pass3_exit_text": pass3_exit_text,
        "pass3_log_encoding": pass3_log_encoding,
        "pass3_summary_agrees": pass3_summary_agrees,
        "pass3_fail_lines": pass3_fail_lines,
        "pass3_photo_folders": photo_folder_count(pass3_text),
        "pass3_references_line": references_line(pass3_text),
        "bundle_digest_lines": [
            f"- `{row.get('queue_id')}` {row.get('status')} `{row.get('sha256')}` bytes {row.get('bytes')}"
            for row in bundle_rows
        ],
        "plate_digest_lines": plate_digest_lines(queue),
        "queue_ok": queue_ok,
    }
    report = build_report(ctx)
    # The match bit is whether the written report states the process exit.
    report_matches = (
        f"verifier_exit_code: {exit_text}" in report
        and f"refinement_verifier_exit_code: {refine_exit_text}" in report
        and f"pass3_verifier_exit_code: {pass3_exit_text}" in report
        and f"**pass:** {'true' if pass_value else 'false'}" in report
    )
    ctx["report_matches"] = report_matches
    if not report_matches:
        pass_value = False
        ctx["pass_value"] = False
        ctx["gate_reason"] = gate_reason + "; report text missed the exit code line"
        report = build_report(ctx)
    write_checked(REPORT_PATH, report)
    written = REPORT_PATH.read_text(encoding="utf-8")
    final_match = (
        f"verifier_exit_code: {exit_text}" in written
        and f"refinement_verifier_exit_code: {refine_exit_text}" in written
        and f"pass3_verifier_exit_code: {pass3_exit_text}" in written
    )
    if not final_match:
        pass_value = False
        reasons.append("report text missed an exit code line")
    verdict = refinement_verdict(queue, args.verifier_exit, args.refinement_exit, [] if pass_value else reasons)
    write_checked(REFINEMENT_VERDICTS_PATH, dumps(verdict))
    receipt = {
        "schema": "webizen.colab-argument-staging-receipt/v1",
        "launched": False,
        "packet": "TP-07",
        "queue_schema": queue.get("schema"),
        "mesh_written": queue["counts"].get("mesh_export_written"),
        "mesh_failed": queue["counts"].get("mesh_export_failed"),
        "bundles": bundle_rows,
        "path_check": queue["path_check"],
        "mesh_failures": [row for row in mesh_rows if row.get("status") == "failed"],
        "meshes": [
            {key: row[key] for key in ("slug", "status", "vertices", "triangles", "bytes", "sha256", "obj") if key in row}
            for row in mesh_rows
        ],
    }
    write_checked(RECEIPT_PATH, dumps(receipt))
    print(
        f"TP07_GATE pass={str(pass_value and final_match).lower()} expansion_exit={exit_text} "
        f"refinement_exit={refine_exit_text} pass3_exit={pass3_exit_text} sha_fields={sha_count[0]} bad_sha={len(sha_bad)} "
        f"json_ok={str(json_ok).lower()} assets={len(assets)} paths_missing={queue['counts']['paths_missing']}"
    )
    if sha_bad:
        print("bad sha paths: " + ", ".join(sha_bad[:12]), file=sys.stderr)
    return 0 if pass_value and final_match else 1


if __name__ == "__main__":
    sys.exit(main())
