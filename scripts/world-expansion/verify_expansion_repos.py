#!/usr/bin/env python3
"""TW-00 expansion verifier: 1-model-per-directory placement and sealed binaries.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

Read-only. Never writes into poiesis/ or eco-intent/, never touches Timeline
exports, and never rewrites synth targets.

Profiles
  exemplar  macropus-giganteus and community-civic-hall as they exist on disk
            (binary SKL2/EONT/MRP1/GTOP/HOLO gate; legacy actuation may omit
            on_trigger/on_macro because EONT SectionType 17 already carries
            the affordance records).
  strict    Waves 1-9 standalone repos: exemplar gate plus .qac, all five
            actuation hooks, advisory claims, and shapes.shacl.ttl.
"""
from __future__ import annotations

import argparse
import json
import re
import struct
import sys
import tempfile
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
PACKETS = HERE / "work-packets.json"
CORRIDORS = HERE / "public_corridors_and_biomes.json"
POIESIS = Path(r"C:\github\poiesis")
ECO = Path(r"C:\github\eco-intent")
HMC_CAP = 24 * 1024 * 1024
SCRIPT_SUFFIXES = {".py", ".ps1", ".js", ".ts", ".rs", ".toml"}
PLENUM_LAYERS = (
    "spatial_topology",
    "physics_matter",
    "kinematics_animation",
    "interactions_affordances",
    "sensory_spectral_acoustic",
    "persistence_provenance",
)
ACTUATION_CORE = ("on_spawn", "on_tick", "summarize_observation")
ACTUATION_STRICT = ("on_spawn", "on_tick", "on_trigger", "on_macro", "summarize_observation")
EXEMPLARS = {
    "macropus-giganteus": ECO / "macropus-giganteus",
    "community-civic-hall": POIESIS / "community-civic-hall",
}
TEXT_SUFFIXES = {
    ".vibe", ".n3", ".ttl", ".json", ".yaml", ".yml", ".md", ".txt", ".svg",
    ".html", ".csv", ".q42",
}
# Built without a contiguous token so the detector source is not itself a leak.
_BANNED_WORD = "sov" + "ereign"
BANNED_WORD_RE = re.compile(r"self[- ]?" + _BANNED_WORD + r"|" + _BANNED_WORD, re.I)
PRIVACY_BYTES = (b"ChIJ", b"INFERRED_HOME", b"INFERRED_WORK", b"Timeline.json")
HOME_RE = re.compile(r"\bHOME\b")
BAKED_LIFE_RE = re.compile(
    r"made:(Hen|Sheep|Worm|Tree|Reed|Tomato|Cabbage|Vine|Sunflower)\b"
    r"|ecopunk:OrganismMesh"
    r"|\bPO:\d{4,}",
    re.I,
)
SOCKET_RE = re.compile(r"poiesis:has(?:Planting|Stocking)Socket")
FN_RE = re.compile(r"(?m)^[ \t]*(?:export[ \t]+|pure[ \t]+|pub[ \t]+)?fn[ \t]+([A-Za-z_][A-Za-z0-9_]*)\b")

SECTION_NAMES = {
    13: "MAT4",
    14: "UV01",
    15: "MID2",
    16: "SKL",
    17: "EONT",
}


def load_packets() -> dict[str, Any]:
    return json.loads(PACKETS.read_text(encoding="utf-8"))


def expansion_slugs(wave: int | None = None) -> list[tuple[str, str, int]]:
    """Return (slug, domain, wave) for model directories owned by TW-01+."""
    data = load_packets()
    out: list[tuple[str, str, int]] = []
    for packet in data["packets"]:
        wid = packet.get("id", "")
        if wid == "TW-00":
            continue
        w = int(packet.get("wave", -1))
        if wave is not None and w != wave:
            continue
        for raw in packet.get("owned_paths", []):
            norm = raw.replace("\\", "/").rstrip("/")
            if norm.endswith("/**"):
                norm = norm[: -len("/**")]
            if "/poiesis/" in norm.lower() or norm.lower().startswith("c:/github/poiesis/"):
                domain = "poiesis"
            elif "/eco-intent/" in norm.lower() or norm.lower().startswith("c:/github/eco-intent/"):
                domain = "eco-intent"
            else:
                continue
            slug = norm.rstrip("/").split("/")[-1]
            if not slug or slug.startswith("gen_"):
                continue
            out.append((slug, domain, w))
    # stable unique
    seen: set[str] = set()
    unique: list[tuple[str, str, int]] = []
    for item in out:
        if item[0] in seen:
            continue
        seen.add(item[0])
        unique.append(item)
    navigator = "webizen-epoch-corridor-navigator"
    if navigator not in seen and (POIESIS / navigator).is_dir():
        unique.append((navigator, "poiesis", -1))
    return unique


def taxon_slugs_from_packets() -> list[str]:
    """137 living taxa. Wave 4 eco-intent entries are terrains and waters, not taxa."""
    slugs = []
    for slug, domain, wave in expansion_slugs():
        if domain != "eco-intent" or wave == 4:
            continue
        slugs.append(slug)
    return slugs


def repo_path(slug: str, domain: str | None = None) -> Path | None:
    if domain == "poiesis":
        return POIESIS / slug
    if domain == "eco-intent":
        return ECO / slug
    poi = POIESIS / slug
    eco = ECO / slug
    if poi.is_dir() and eco.is_dir():
        return None
    if poi.is_dir():
        return poi
    if eco.is_dir():
        return eco
    return poi if domain is None else (POIESIS if domain == "poiesis" else ECO) / slug


def parse_10d(path: Path) -> dict[str, Any]:
    info: dict[str, Any] = {
        "exists": path.is_file(),
        "bytes": path.stat().st_size if path.is_file() else 0,
        "valid_magic": False,
        "header_version": None,
        "section_types": [],
        "has_holo_0x0306": False,
        "has_mstr_0x0304": False,
        "has_cbld_0x0305": False,
        "has_gtop_0x0300": False,
        "has_mrp1_0x0201": False,
        "has_uv01": False,
        "has_materials": False,
        "has_skl": False,
        "skl_magic": None,
        "has_eont_17": False,
        "eont_affordance_count": 0,
        "vertices": 0,
        "triangles": 0,
        "bbox_min": None,
    }
    if not path.is_file():
        return info
    try:
        with path.open("rb") as handle:
            hdr = handle.read(64)
            if len(hdr) < 64 or hdr[0:4] != b"10d\x00":
                return info
            info["valid_magic"] = True
            version, _flags = struct.unpack_from("<HH", hdr, 4)
            sec_off, sec_cnt = struct.unpack_from("<II", hdr, 56)
            info["header_version"] = version
            if not (sec_off >= 64 and 0 < sec_cnt <= 1024):
                return info
            handle.seek(sec_off)
            table = handle.read(sec_cnt * 24)
            for i in range(min(sec_cnt, len(table) // 24)):
                stype, _atier, _res, boff, blen, _stride, ecnt, _crc = struct.unpack_from(
                    "<BBHIIIII", table, i * 24
                )
                info["section_types"].append(stype)
                if stype == 14 and blen > 0:
                    info["has_uv01"] = True
                elif stype == 13 and blen > 0:
                    info["has_materials"] = True
                    info["materials_element_count"] = ecnt
                elif stype == 1 and blen >= 40:
                    handle.seek(boff)
                    mhdr = handle.read(40)
                    if len(mhdr) == 40:
                        _mf, _mr, vcnt, tcnt, x0, y0, z0, x1, y1, z1, _r2 = struct.unpack(
                            "<HHIIffffffI", mhdr
                        )
                        info["vertices"] = vcnt
                        info["triangles"] = tcnt
                        info["bbox_min"] = [x0, y0, z0]
                        info["bbox_max"] = [x1, y1, z1]
                elif stype == 15 and blen >= 112:
                    handle.seek(boff)
                    mid = handle.read(min(blen, 112 + 256 * 48))
                    if len(mid) >= 112 and mid[0:4] == b"MID2":
                        fcnt = struct.unpack_from("<H", mid, 12)[0]
                        for fi in range(fcnt):
                            roff = 112 + fi * 48
                            if roff + 48 > len(mid):
                                break
                            fkind = struct.unpack_from("<H", mid, roff + 8)[0]
                            if fkind == 0x0306:
                                info["has_holo_0x0306"] = True
                            elif fkind == 0x0304:
                                info["has_mstr_0x0304"] = True
                            elif fkind == 0x0305:
                                info["has_cbld_0x0305"] = True
                            elif fkind == 0x0300:
                                info["has_gtop_0x0300"] = True
                            elif fkind == 0x0201:
                                info["has_mrp1_0x0201"] = True
                    if b"MRP1" in mid:
                        info["has_mrp1_0x0201"] = True
                elif stype == 16 and blen >= 4:
                    info["has_skl"] = True
                    handle.seek(boff)
                    info["skl_magic"] = handle.read(4).decode("latin1", errors="replace")
                elif stype == 17 and blen >= 40:
                    info["has_eont_17"] = True
                    info["eont_affordance_count"] = max(0, (blen - 40) // 48)
                elif stype == 8 and blen >= 4:
                    handle.seek(boff)
                    side = handle.read(min(blen, 4096))
                    if side.startswith(b"MRP1") or b"MRP1" in side[:64]:
                        info["has_mrp1_0x0201"] = True
    except OSError as exc:
        info["parse_error"] = str(exc)
    return info


def magic_of(path: Path, n: int = 8) -> bytes:
    if not path.is_file():
        return b""
    with path.open("rb") as handle:
        return handle.read(n)


def iter_files(root: Path):
    if not root.is_dir():
        return
    for path in root.rglob("*"):
        if not path.is_file():
            continue
        if any(part.startswith(".git") for part in path.relative_to(root).parts):
            continue
        yield path


def privacy_and_banned_hits(root: Path) -> list[str]:
    hits: list[str] = []
    for path in iter_files(root):
        rel = path.relative_to(root).as_posix()
        try:
            blob = path.read_bytes()
        except OSError as exc:
            hits.append(f"{rel}: unreadable ({exc})")
            continue
        for needle in PRIVACY_BYTES:
            if needle in blob:
                hits.append(f"{rel}: contains {needle.decode('ascii')}")
        if path.suffix.lower() in TEXT_SUFFIXES or path.name in {"README.md", ".gitignore"}:
            text = blob.decode("utf-8", errors="ignore")
            if BANNED_WORD_RE.search(text):
                hits.append(f"{rel}: prohibited autonomy/supremacy vocabulary")
            if HOME_RE.search(text):
                hits.append(f"{rel}: contains HOME place token")
    return hits


def script_hits(root: Path) -> list[str]:
    hits = []
    for path in iter_files(root):
        if path.suffix.lower() in SCRIPT_SUFFIXES:
            hits.append(path.relative_to(root).as_posix())
    return hits


def actuation_functions(path: Path) -> set[str]:
    if not path.is_file():
        return set()
    text = path.read_text(encoding="utf-8", errors="replace")
    return set(FN_RE.findall(text))


def _read_suffix(folder: Path, suffixes: set[str]) -> str:
    if not folder.is_dir():
        return ""
    chunks = []
    for path in folder.rglob("*"):
        if path.is_file() and path.suffix.lower() in suffixes:
            try:
                chunks.append(path.read_text(encoding="utf-8", errors="ignore"))
            except OSError:
                continue
    return "\n".join(chunks)


def verify_repo(root: Path, slug: str, domain: str, profile: str) -> list[str]:
    failures: list[str] = []
    if domain not in {"poiesis", "eco-intent"}:
        failures.append(f"unknown domain {domain}")
        return failures
    expected = (POIESIS if domain == "poiesis" else ECO) / slug
    if root.resolve() != expected.resolve():
        failures.append(f"path {root} is not the standalone {domain}/{slug} directory")
    if not root.is_dir():
        failures.append("directory missing")
        return failures
    other = (ECO if domain == "poiesis" else POIESIS) / slug
    if other.is_dir():
        failures.append(f"slug also exists at {other} (not 1-model-per-directory)")

    required = [
        ".gitignore",
        "README.md",
        "manifest.q42.yaml",
        "plenum-manifest.json",
        "synth.project.json",
        "dossier/claims.json",
        "ontology/index.n3",
        "source/actuation.vibe",
        f"source/{slug}.vibe",
        f"dist/{slug}.hmc",
        f"dist/{slug}-pbr.10d",
        "dist/lods/lod0.10d",
        "dist/lods/lod1.10d",
        "dist/lods/lod2.10d",
        f"dist/{slug}-gtop.q42",
        "dist/index.q42",
        "previews/front-view-assumed.png",
        "previews/side-view-assumed.png",
        "previews/three-quarter-view-assumed.png",
        "previews/turnaround.png",
        "previews/blueprint.svg",
        "previews/review-receipt.json",
    ]
    if profile == "strict":
        required.append("ontology/shapes.shacl.ttl")
    for rel in required:
        if not (root / rel).is_file():
            failures.append(f"missing {rel}")

    taxon = root / "ontology" / "taxon.n3"
    artefact = root / "ontology" / "artefact.n3"
    if not taxon.is_file() and not artefact.is_file():
        failures.append("missing ontology/taxon.n3 and ontology/artefact.n3")
    q42_taxon = root / "dist" / "taxon.q42"
    q42_art = root / "dist" / "artefact.q42"
    if not q42_taxon.is_file() and not q42_art.is_file():
        failures.append("missing dist/taxon.q42 and dist/artefact.q42")

    if domain == "eco-intent":
        scripts = script_hits(root)
        if scripts:
            failures.append("scripts inside eco-intent: " + ", ".join(scripts[:8]))
    else:
        if script_hits(root):
            # Manufactured repos may carry no generator scripts either; flag any
            # so a bundle cannot hide a build toolchain inside the model folder.
            failures.append("generator scripts inside model directory: " + ", ".join(script_hits(root)[:8]))

    leaks = privacy_and_banned_hits(root)
    failures.extend(leaks[:12])

    manifest_path = root / "manifest.q42.yaml"
    if manifest_path.is_file():
        manifest = manifest_path.read_text(encoding="utf-8", errors="replace")
        if "L6_QuantumPhysics" not in manifest:
            failures.append("manifest.q42.yaml missing L6_QuantumPhysics")
        if not re.search(r"(?m)^L0\b|L0_Continuum|L0:", manifest):
            failures.append("manifest.q42.yaml missing an L0 stratum")
        if not re.search(r"export_ai_tools:\s*true", manifest):
            failures.append("manifest.q42.yaml export_ai_tools is not true")

    plenum_path = root / "plenum-manifest.json"
    if plenum_path.is_file():
        try:
            plenum = json.loads(plenum_path.read_text(encoding="utf-8"))
        except json.JSONDecodeError as exc:
            failures.append(f"plenum-manifest.json invalid JSON ({exc})")
            plenum = {}
        if plenum.get("asset_schema") != "hmc-asset-schema/v2":
            failures.append("plenum-manifest.json asset_schema is not hmc-asset-schema/v2")
        if plenum.get("slug") not in (None, slug):
            failures.append(f"plenum slug {plenum.get('slug')!r} != {slug}")
        for layer in PLENUM_LAYERS:
            if layer not in plenum:
                failures.append(f"plenum-manifest.json missing 6-layer key {layer}")
        frame = (plenum.get("spatial_topology") or {}).get("coordinate_frame") or {}
        if frame.get("up") != "+Y":
            failures.append("coordinate frame up is not +Y")
        if frame.get("pivot_convention") != "base_centered_ground_contact":
            failures.append("pivot_convention is not base_centered_ground_contact")
        aabb = (plenum.get("spatial_topology") or {}).get("aabb_min_m")
        if isinstance(aabb, list) and len(aabb) >= 2 and abs(float(aabb[1])) > 1e-6:
            failures.append(f"plenum aabb_min_m Y is {aabb[1]} not 0.0")

    if profile == "strict":
        claims_path = root / "dossier" / "claims.json"
        if claims_path.is_file():
            try:
                claims = json.loads(claims_path.read_text(encoding="utf-8"))
            except json.JSONDecodeError as exc:
                failures.append(f"claims.json invalid ({exc})")
                claims = {}
            if claims.get("enforcement_mode") != "advisory":
                failures.append("claims.json enforcement_mode is not advisory")
            if claims.get("human_review_status") != "unreviewed_publish_as_is":
                failures.append("claims.json human_review_status is not unreviewed_publish_as_is")
            if claims.get("promoted_by_did"):
                failures.append("claims.json must not fabricate promoted_by_did")

    pbr = parse_10d(root / "dist" / f"{slug}-pbr.10d")
    if not pbr["valid_magic"] or pbr["header_version"] != 2:
        failures.append(f"{slug}-pbr.10d is not a v2 10d container")
    else:
        if not pbr["has_holo_0x0306"]:
            failures.append("pbr.10d missing HOLO 0x0306")
        if not pbr["has_mstr_0x0304"]:
            failures.append("pbr.10d missing MSTR 0x0304")
        if not pbr["has_cbld_0x0305"]:
            failures.append("pbr.10d missing CBLD 0x0305")
        if not pbr["has_uv01"]:
            failures.append("pbr.10d missing UV01 (SectionType 14)")
        if not pbr["has_materials"]:
            failures.append("pbr.10d missing MAT4 (SectionType 13)")
        if pbr["skl_magic"] != "SKL2":
            failures.append(f"pbr.10d SKL magic is {pbr['skl_magic']!r}, want SKL2 SectionType 16")
        if not pbr["has_eont_17"] or pbr["eont_affordance_count"] <= 0:
            failures.append(
                f"pbr.10d EONT affordance count is {pbr['eont_affordance_count']} (need SectionType 17 > 0)"
            )

    lod0 = parse_10d(root / "dist" / "lods" / "lod0.10d")
    if not lod0["valid_magic"]:
        failures.append("lod0.10d is not a 10d container")
    elif not lod0["has_mrp1_0x0201"]:
        failures.append("lod0.10d missing MRP1 0x0201 morph targets")
    for lod_name in ("lod1.10d", "lod2.10d"):
        lod = parse_10d(root / "dist" / "lods" / lod_name)
        if not lod["valid_magic"]:
            failures.append(f"{lod_name} is not a 10d container")

    gtop = root / "dist" / f"{slug}-gtop.q42"
    if gtop.is_file() and not magic_of(gtop, 4).startswith(b"GTOP"):
        failures.append(f"{gtop.name} magic is not GTOP")
    elif gtop.is_file() and gtop.stat().st_size < 64:
        failures.append(f"{gtop.name} is too small to carry sockets")

    emf = list((root / "dist").glob("*.emf")) if (root / "dist").is_dir() else []
    if not emf:
        failures.append("missing dist/*.emf")
    elif not magic_of(emf[0], 8).startswith(b"Q42EMF64"):
        failures.append(f"{emf[0].name} magic is not Q42EMF64")
    m64 = list((root / "dist").glob("*.m64")) if (root / "dist").is_dir() else []
    if not m64:
        failures.append("missing dist/*.m64")
    elif not magic_of(m64[0], 4).startswith(b"m64\x00"):
        failures.append(f"{m64[0].name} magic is not m64")

    qac = list((root / "dist").glob("*.qac")) if (root / "dist").is_dir() else []
    if profile == "strict":
        if not qac:
            failures.append("missing dist/*.qac")
        elif not magic_of(qac[0], 4).startswith(b"qac\x00"):
            failures.append(f"{qac[0].name} magic is not qac")
    elif domain == "eco-intent" and not qac:
        failures.append("eco-intent exemplar/fauna missing dist/*.qac")

    hmc = root / "dist" / f"{slug}.hmc"
    if hmc.is_file():
        size = hmc.stat().st_size
        if size >= HMC_CAP:
            failures.append(f"{slug}.hmc is {size} bytes, cap is < 24 MiB")
        if not magic_of(hmc, 4).startswith(b"QBDL"):
            failures.append(f"{slug}.hmc magic is not QBDL")

    hooks = actuation_functions(root / "source" / "actuation.vibe")
    needed = ACTUATION_STRICT if profile == "strict" else ACTUATION_CORE
    missing_hooks = [name for name in needed if name not in hooks]
    if missing_hooks:
        failures.append("actuation.vibe missing " + ", ".join(missing_hooks))

    vibe_text = _read_suffix(root / "source", {".vibe"})
    ontology_text = _read_suffix(root / "ontology", {".n3", ".ttl"})
    if domain == "poiesis":
        # Geometry gate: source vibe parts. The civic-hall exemplar still has a
        # legacy ontology triple for a shrub crown; that annotation is not a
        # mesh. Strict repos must be clean in both vibe and ontology.
        if BAKED_LIFE_RE.search(vibe_text):
            failures.append("DOM-AX-1: poiesis source vibe bakes an organism mesh")
        if profile == "strict" and BAKED_LIFE_RE.search(ontology_text):
            failures.append("DOM-AX-1: poiesis ontology types a living organism part")
        if not SOCKET_RE.search(vibe_text + "\n" + ontology_text):
            failures.append("DOM-AX-1: poiesis tree missing hasPlantingSocket or hasStockingSocket")
    else:
        if re.search(r"made:BuildingEnvelope|made:FoundationPlinth", vibe_text + "\n" + ontology_text):
            failures.append("DOM-AX-1: eco-intent tree contains manufactured building semantics")

    pbr_files = list((root / "dist").glob("*-pbr.10d")) if (root / "dist").is_dir() else []
    stems = {p.name[: -len("-pbr.10d")] for p in pbr_files}
    if len(stems) > 1:
        failures.append("multiple pbr models in one directory: " + ", ".join(sorted(stems)))
    return failures


def check_corridors() -> list[str]:
    failures = []
    if not CORRIDORS.is_file():
        return ["public_corridors_and_biomes.json missing"]
    raw = CORRIDORS.read_bytes()
    try:
        text = raw.decode("utf-8")
    except UnicodeDecodeError as exc:
        return [f"corridors file is not UTF-8 ({exc})"]
    for needle in (b"ChIJ", b"INFERRED_HOME", b"INFERRED_WORK", b"Timeline.json"):
        if needle in raw:
            failures.append("corridors file contains " + needle.decode("ascii"))
    if HOME_RE.search(text) or BANNED_WORD_RE.search(text):
        failures.append("corridors file contains a prohibited token")
    try:
        doc = json.loads(text)
    except json.JSONDecodeError as exc:
        return failures + [f"corridors JSON invalid ({exc})"]
    biomes = doc.get("biomes") or []
    highways = doc.get("highways") or []
    clock = doc.get("historical_epoch_clock") or {}
    if len(biomes) != 7:
        failures.append(f"expected 7 biomes, found {len(biomes)}")
    if len(highways) != 22:
        failures.append(f"expected 22 highways, found {len(highways)}")
    if clock.get("valid_from_year") != 2013 or clock.get("valid_to_year") != 2026:
        failures.append("HistoricalEpochClock is not 2013-2026")
    if len({h.get("slug") for h in highways}) != len(highways):
        failures.append("highway slugs are not unique")
    return failures


def check_trait_cache() -> list[str]:
    try:
        from fetch_cohort_traits import CACHE, TAXA, expected_taxon_slugs
    except Exception as exc:  # noqa: BLE001 — self-test must report import failure
        return [f"fetch_cohort_traits import failed: {exc}"]
    expected = expected_taxon_slugs()
    failures = []
    if len(expected) != 137:
        failures.append(f"packet taxon count is {len(expected)}, want 137")
    missing_table = [slug for slug in expected if slug not in TAXA]
    if missing_table:
        failures.append("handbook missing " + ", ".join(missing_table[:12]))
    extra = [slug for slug in TAXA if slug not in expected]
    if extra:
        failures.append("handbook has slugs outside the packet list: " + ", ".join(extra[:8]))
    missing_files = [slug for slug in expected if not (CACHE / f"{slug}.json").is_file()]
    if missing_files:
        failures.append(f"trait-cache missing {len(missing_files)} files, first {missing_files[:6]}")
    else:
        for slug in expected:
            path = CACHE / f"{slug}.json"
            try:
                doc = json.loads(path.read_text(encoding="utf-8"))
            except (OSError, json.JSONDecodeError) as exc:
                failures.append(f"trait-cache/{slug}.json unreadable ({exc})")
                continue
            dims = doc.get("dimensions_si") or {}
            if "primary_extent_m" not in dims:
                failures.append(f"{slug} missing dimensions_si.primary_extent_m")
                break
            blob = path.read_bytes()
            if any(n in blob for n in PRIVACY_BYTES) or BANNED_WORD_RE.search(blob.decode("utf-8", "ignore")):
                failures.append(f"{slug} trait file contains a prohibited token")
                break
    return failures


def scaffold_self_check() -> list[str]:
    try:
        import hmc_v2_scaffold as scaffold
    except Exception as exc:  # noqa: BLE001
        return [f"hmc_v2_scaffold import failed: {exc}"]
    charter = scaffold.render_custodianship_charter_n3(
        "example-civic-hall", "made_world", "Example Civic Hall"
    )
    vibe = scaffold.render_actuation_vibe("example-civic-hall", "made_world", "prop_structure")
    plenum = scaffold.render_plenum_manifest(
        "example-civic-hall", "made_world", "prop_structure", "Example Civic Hall"
    )
    claims = scaffold.render_claims("example-civic-hall", "TW-00-scaffold")
    failures = []
    if charter.count("charter:CustodianshipProfile") < 4:
        failures.append("charter does not declare 4 custodianship profiles")
    if "REQ-CIVICS-001" not in charter:
        failures.append("charter missing REQ-CIVICS-001")
    hooks = set(FN_RE.findall(vibe))
    missing = [name for name in ACTUATION_STRICT if name not in hooks]
    if missing:
        failures.append("scaffold actuation missing " + ", ".join(missing))
    if plenum.get("asset_schema") != "hmc-asset-schema/v2":
        failures.append("scaffold plenum schema mismatch")
    if any(layer not in plenum for layer in PLENUM_LAYERS):
        failures.append("scaffold plenum missing a 6-layer key")
    if claims.get("enforcement_mode") != "advisory" or claims.get("human_review_status") != "unreviewed_publish_as_is":
        failures.append("scaffold claims are not advisory/unreviewed_publish_as_is")
    blob = charter + vibe + json.dumps(plenum) + json.dumps(claims)
    if BANNED_WORD_RE.search(blob) or any(n.decode() in blob for n in PRIVACY_BYTES):
        failures.append("scaffold output contains a prohibited token")
    return failures


def negative_fixture_check() -> list[str]:
    """Prove the strict gate rejects a privacy leak, a script, and a short container."""
    failures = []
    with tempfile.TemporaryDirectory(prefix="tw00-neg-") as tmp:
        root = Path(tmp) / "bad-hall"
        (root / "source").mkdir(parents=True)
        (root / "ontology").mkdir()
        (root / "dist" / "lods").mkdir(parents=True)
        (root / "build_helper.py").write_text("print(1)\n", encoding="utf-8")
        (root / "ontology" / "index.n3").write_text("note ChIJ-leak INFERRED_HOME Timeline.json\n", encoding="utf-8")
        (root / "dist" / "bad-hall-pbr.10d").write_bytes(b"10d\x00" + b"\x00" * 8)
        leaks = privacy_and_banned_hits(root)
        if not any("ChIJ" in hit for hit in leaks):
            failures.append("negative fixture did not detect ChIJ")
        if not any("INFERRED_HOME" in hit for hit in leaks):
            failures.append("negative fixture did not detect INFERRED_HOME")
        if not script_hits(root):
            failures.append("negative fixture did not detect a .py script")
        info = parse_10d(root / "dist" / "bad-hall-pbr.10d")
        if info["valid_magic"] or info["has_eont_17"]:
            failures.append("negative short container was treated as a sealed 10d")
    banned = BANNED_WORD_RE.search("a self-" + _BANNED_WORD + " claim")
    if not banned:
        failures.append("banned-vocabulary detector did not fire")
    return failures


def run_self_test() -> int:
    print("TW-00 self-test: read-only exemplars macropus-giganteus and community-civic-hall")
    overall: list[str] = []
    for slug, root in EXEMPLARS.items():
        domain = "eco-intent" if root.parent == ECO else "poiesis"
        found = verify_repo(root, slug, domain, "exemplar")
        if found:
            print(f"FAIL {slug} ({len(found)})")
            for item in found:
                print(f"  - {item}")
            overall.extend(f"{slug}: {item}" for item in found)
        else:
            pbr = parse_10d(root / "dist" / f"{slug}-pbr.10d")
            lod0 = parse_10d(root / "dist" / "lods" / "lod0.10d")
            print(
                f"PASS {slug} SKL2={pbr['skl_magic']} EONT={pbr['eont_affordance_count']} "
                f"MRP1={lod0['has_mrp1_0x0201']} HOLO={pbr['has_holo_0x0306']} "
                f"verts={pbr['vertices']}"
            )
    for label, fn in (
        ("corridors", check_corridors),
        ("trait-cache", check_trait_cache),
        ("scaffold", scaffold_self_check),
        ("negatives", negative_fixture_check),
    ):
        found = fn()
        if found:
            print(f"FAIL {label}")
            for item in found:
                print(f"  - {item}")
            overall.extend(f"{label}: {item}" for item in found)
        else:
            print(f"PASS {label}")
    if overall:
        print(f"self-test failed ({len(overall)} issues)")
        return 1
    print("self-test passed")
    return 0


def resolve_jobs(slugs: list[str] | None, wave: int | None, all_waves: bool) -> list[tuple[str, str, int]]:
    catalog = {(s, d, w) for s, d, w in expansion_slugs()}
    by_slug = {s: (s, d, w) for s, d, w in expansion_slugs()}
    if all_waves:
        return expansion_slugs()
    if wave is not None:
        return expansion_slugs(wave)
    jobs = []
    for slug in slugs or []:
        if slug in by_slug:
            jobs.append(by_slug[slug])
        elif slug in EXEMPLARS:
            domain = "eco-intent" if "eco-intent" in str(EXEMPLARS[slug]) else "poiesis"
            jobs.append((slug, domain, -1))
        else:
            jobs.append((slug, "poiesis" if (POIESIS / slug).is_dir() else "eco-intent", -1))
    return jobs


def run_jobs(jobs: list[tuple[str, str, int]], profile: str) -> int:
    if not jobs:
        print("no model slugs selected")
        return 1
    failed = 0
    for slug, domain, wave in jobs:
        root = repo_path(slug, domain)
        print(f"-- {slug} domain={domain} wave={wave} profile={profile}")
        if root is None or not root.is_dir():
            print("  FAIL directory missing")
            failed += 1
            continue
        found = verify_repo(root, slug, domain, profile)
        if found:
            failed += 1
            for item in found:
                print(f"  FAIL {item}")
        else:
            print("  PASS")
    print(f"checked {len(jobs)}; failed {failed}")
    return 0 if failed == 0 else 1


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Verify timeline-world expansion repositories")
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--slugs", default="", help="Comma-separated slugs")
    parser.add_argument("--wave", type=int, default=None)
    parser.add_argument("--all-waves", action="store_true")
    parser.add_argument("--profile", choices=("strict", "exemplar"), default="strict")
    args = parser.parse_args(argv)
    if args.self_test:
        return run_self_test()
    slugs = [s.strip() for s in args.slugs.split(",") if s.strip()]
    if not slugs and args.wave is None and not args.all_waves:
        parser.error("pass --self-test, --slugs, --wave, or --all-waves")
    if args.wave == 0:
        print("wave 0 has no model directories; verifier, trait cache, and corridor catalog only")
        return 0
    return run_jobs(resolve_jobs(slugs, args.wave, args.all_waves), args.profile)


if __name__ == "__main__":
    sys.exit(main())
