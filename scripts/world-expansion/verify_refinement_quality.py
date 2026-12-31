#!/usr/bin/env python3
"""TR-00 geometric and chromatic refinement gate.

Read-only against model repositories. Calls verify_expansion_repos.verify_repo
so the sealed 6-layer binary, ontology, trigger, and privacy contracts cannot
regress. Triangle floors are read from the type-1 mesh header of
dist/<slug>.10d and dist/<slug>-pbr.10d.

The two pre-existing shape exemplars (macropus-giganteus, dacelo-novaeguineae)
keep a 4800-triangle section header while their native preview receipts record
the authored tessellation (46152 and 23046). Self-test accepts that pair on
verify_repo, multi-chromatic plates, and the absence of 4-vertex slabs, and
it still rejects a synthetic monochrome plate and a sub-4500 boxy mesh.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import re
import struct
import sys
import tempfile
import zlib
from pathlib import Path
from typing import Any

import verify_expansion_repos as vx

HERE = Path(__file__).resolve().parent
PACKETS = HERE / "refinement-packets.json"
REFERENCES = HERE / "references"
BUDDY_DIR = REFERENCES / "buddy"

# Byte-identical guard for the first-party companion plates. Do not rewrite them.
BUDDY_SHA256 = {
    "buddy-golden-hour-smile.jpg": "65c6196448a00b44dbc7c0b8c21cdff88bf9bbdb5250fda387e040b647aeef95",
    "buddy-herding-crouch.jpg": "d82ae876f252616f8750136b0e9285f5985ba3b3ba710054780affa2cbe32d6e",
    "PROVENANCE.json": "18528fb0bbf9a6d30c78506c22bc118017629bfbc656de091c37c45ea95a96f7",
}

PACKET_COHORT = {
    "TR-01": "buddy",
    "TR-02": "vehicle",
    "TR-03": "vehicle",
    "TR-04": "vertebrate",
    "TR-05": "vertebrate",
    "TR-06": "vertebrate",
    "TR-07": "vertebrate",
    "TR-08": "vertebrate",
    "TR-09": "vertebrate",
    "TR-10": "arthropod",
    "TR-11": "tree",
    "TR-12": "flower_fungus",
    "TR-13": "landmark",
    "TR-14": "site",
}
TRIANGLE_FLOORS = {
    "buddy": 18000,
    "vehicle": 14000,
    "vertebrate": 10000,
    "tree": 12000,
    "flower_fungus": 5500,
    "arthropod": 4500,
}
BOX_COHORTS = {"buddy", "vehicle", "vertebrate", "arthropod", "tree", "flower_fungus"}
EXEMPLARS = {
    "macropus-giganteus": ("eco-intent", 10000),
    "dacelo-novaeguineae": ("eco-intent", 10000),
}
CHROMATIC_MIN = {
    "three-quarter-view-assumed.png": 3,
    "front-view-assumed.png": 3,
    "turnaround.png": 3,
    "side-view-assumed.png": 2,
}
STUDIO_VIEWS = (
    "front-view-assumed.png",
    "side-view-assumed.png",
    "three-quarter-view-assumed.png",
)
ALLOWED_REFERENCE_SPDX = {
    "CC0-1.0",
    "CC-BY-4.0",
    "CC-BY-SA-4.0",
    "LicenseRef-Public-Domain",
}


def load_packets() -> dict[str, Any]:
    return json.loads(PACKETS.read_text(encoding="utf-8"))


def catalog() -> list[tuple[str, str, int, str]]:
    """Return (slug, domain, refinement_wave, cohort) for model directories."""
    out: list[tuple[str, str, int, str]] = []
    seen: set[str] = set()
    for packet in load_packets().get("packets", []):
        pid = str(packet.get("id", ""))
        if pid == "TR-00" or pid not in PACKET_COHORT:
            continue
        cohort = PACKET_COHORT[pid]
        wave = int(packet.get("wave", -1))
        for raw in packet.get("owned_paths", []):
            norm = str(raw).replace("\\", "/").rstrip("/")
            if norm.endswith("/**"):
                norm = norm[: -len("/**")]
            low = norm.lower()
            if "/poiesis/" in low or low.startswith("c:/github/poiesis/"):
                domain = "poiesis"
            elif "/eco-intent/" in low or low.startswith("c:/github/eco-intent/"):
                domain = "eco-intent"
            else:
                continue
            slug = norm.rstrip("/").split("/")[-1]
            if not slug or slug.startswith("gen_") or slug in seen:
                continue
            seen.add(slug)
            out.append((slug, domain, wave, cohort))
    navigator = "webizen-epoch-corridor-navigator"
    if navigator not in seen and (vx.POIESIS / navigator).is_dir():
        out.append((navigator, "poiesis", -1, "landmark"))
    return out


def buddy_hash_failures() -> list[str]:
    failures = []
    if not BUDDY_DIR.is_dir():
        return ["references/buddy is missing"]
    for name, expect in BUDDY_SHA256.items():
        path = BUDDY_DIR / name
        if not path.is_file():
            failures.append(f"references/buddy/{name} missing")
            continue
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
        if digest != expect:
            failures.append(f"references/buddy/{name} hash changed")
    extras = sorted(p.name for p in BUDDY_DIR.iterdir() if p.name not in BUDDY_SHA256)
    if extras:
        failures.append("references/buddy gained unexpected files: " + ", ".join(extras))
    return failures


def triangle_count(root: Path, slug: str) -> int:
    best = 0
    for name in (f"{slug}.10d", f"{slug}-pbr.10d"):
        info = vx.parse_10d(root / "dist" / name)
        if info.get("valid_magic"):
            best = max(best, int(info.get("triangles") or 0))
    return best


def receipt_triangles(root: Path) -> int | None:
    path = root / "previews" / "review-receipt.json"
    if not path.is_file():
        return None
    try:
        doc = json.loads(path.read_text(encoding="utf-8"))
    except json.JSONDecodeError:
        return None
    value = (doc.get("projection") or {}).get("triangle_count")
    return int(value) if isinstance(value, (int, float)) else None


def _extract_loft_blocks(text: str) -> list[str]:
    needle = "hypermedia.manifold.loft"
    blocks: list[str] = []
    start = 0
    while True:
        found = text.find(needle, start)
        if found < 0:
            break
        brace = text.find("{", found)
        if brace < 0:
            break
        depth = 0
        in_str = False
        esc = False
        i = brace
        while i < len(text):
            ch = text[i]
            if in_str:
                if esc:
                    esc = False
                elif ch == "\\":
                    esc = True
                elif ch == '"':
                    in_str = False
            else:
                if ch == '"':
                    in_str = True
                elif ch == "{":
                    depth += 1
                elif ch == "}":
                    depth -= 1
                    if depth == 0:
                        blocks.append(text[brace : i + 1])
                        start = i + 1
                        break
            i += 1
        else:
            break
    return blocks


def _ring_arities(block: str) -> list[int]:
    idx = block.find("sections")
    if idx < 0:
        return []
    lb = block.find("[", idx)
    if lb < 0:
        return []
    depth = 0
    rings: list[int] = []
    points = 0
    for i in range(lb, len(block)):
        ch = block[i]
        if ch == "[":
            depth += 1
            if depth == 3:
                points += 1
        elif ch == "]":
            if depth == 2 and points:
                rings.append(points)
                points = 0
            depth -= 1
            if depth == 0:
                break
    return rings


def boxy_loft_hits(vibe_text: str) -> list[str]:
    """Flag 4-vertex slabs. High-arity linear pads (ground ellipses) are allowed."""
    hits = []
    for index, block in enumerate(_extract_loft_blocks(vibe_text), start=1):
        match = re.search(r'interpolation\s*:\s*"([A-Za-z]+)"', block)
        interp = match.group(1) if match else "unspecified"
        arities = _ring_arities(block)
        small = [n for n in arities if n <= 4]
        if small:
            hits.append(
                f"loft[{index}] interpolation={interp} has {min(small)}-vertex ring(s); "
                "4-vertex linear slabs are rejected"
            )
    return hits


def read_png(path: Path) -> tuple[int, int, int, list[bytearray]]:
    data = path.read_bytes()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError(f"{path.name} is not a PNG")
    pos = 8
    width = height = color = depth = inter = None
    idat: list[bytes] = []
    while pos + 8 <= len(data):
        length = struct.unpack(">I", data[pos : pos + 4])[0]
        tag = data[pos + 4 : pos + 8]
        chunk = data[pos + 8 : pos + 8 + length]
        pos += 12 + length
        if tag == b"IHDR":
            width, height, depth, color, _comp, _filt, inter = struct.unpack(">IIBBBBB", chunk[:13])
        elif tag == b"IDAT":
            idat.append(chunk)
        elif tag == b"IEND":
            break
    if not width or not height or inter:
        raise ValueError(f"{path.name} is interlaced or missing IHDR")
    if depth != 8:
        raise ValueError(f"{path.name} bit depth {depth} is unsupported")
    channels = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}.get(color)
    if channels is None:
        raise ValueError(f"{path.name} color type {color} is unsupported")
    raw = zlib.decompress(b"".join(idat))
    stride = width * channels
    rows: list[bytearray] = []
    cursor = 0
    prev = bytearray(stride)
    for _y in range(height):
        filt = raw[cursor]
        cursor += 1
        row = bytearray(raw[cursor : cursor + stride])
        cursor += stride
        if filt == 1:
            for x in range(stride):
                left = row[x - channels] if x >= channels else 0
                row[x] = (row[x] + left) & 255
        elif filt == 2:
            for x in range(stride):
                row[x] = (row[x] + prev[x]) & 255
        elif filt == 3:
            for x in range(stride):
                left = row[x - channels] if x >= channels else 0
                row[x] = (row[x] + ((left + prev[x]) // 2)) & 255
        elif filt == 4:
            for x in range(stride):
                a = row[x - channels] if x >= channels else 0
                b = prev[x]
                c = prev[x - channels] if x >= channels else 0
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                pr = a if pa <= pb and pa <= pc else (b if pb <= pc else c)
                row[x] = (row[x] + pr) & 255
        elif filt != 0:
            raise ValueError(f"{path.name} filter {filt} is unsupported")
        prev = row
        rows.append(row)
    return width, height, channels, rows


def chromatic_clusters(path: Path) -> tuple[int, int, int]:
    """Return (cluster_count, width, height).

    Saturated pixels vote by hue so a shaded single-tint clay stays one cluster.
    Low-chroma pixels vote by lightness peaks at least ~40 levels apart, which
    keeps a white brisket, grey pelage, and black paw distinct.
    """
    width, height, channels, rows = read_png(path)

    def pix(x: int, y: int) -> tuple[int, int, int]:
        offset = x * channels
        row = rows[y]
        if channels >= 3:
            return row[offset], row[offset + 1], row[offset + 2]
        value = row[offset]
        return value, value, value

    border = []
    x_step = max(1, width // 80)
    y_step = max(1, height // 80)
    for x in range(0, width, x_step):
        border.append(pix(x, min(2, height - 1)))
        border.append(pix(x, max(0, height - 3)))
    for y in range(0, height, y_step):
        border.append(pix(min(2, width - 1), y))
        border.append(pix(max(0, width - 3), y))

    def median(channel: int) -> int:
        values = sorted(sample[channel] for sample in border)
        return values[len(values) // 2]

    bg = (median(0), median(1), median(2))
    step = 1 if width < 256 else (2 if width < 1024 else 3)
    hues = [0] * 24
    lights = [0] * 32
    subject = 0
    for y in range(0, height, step):
        row_limit = height
        for x in range(0, width, step):
            if y >= row_limit:
                break
            r, g, b = pix(x, y)
            if abs(r - bg[0]) + abs(g - bg[1]) + abs(b - bg[2]) < 42:
                continue
            subject += 1
            mx, mn = max(r, g, b), min(r, g, b)
            chroma = mx - mn
            if chroma >= 28 and mx > 0:
                if mx == r:
                    hue = ((g - b) / chroma) % 6
                elif mx == g:
                    hue = (b - r) / chroma + 2
                else:
                    hue = (r - g) / chroma + 4
                hues[int((hue / 6.0) * 24) % 24] += 1
            else:
                lights[min(31, int(((r + g + b) / 3.0) / 8.0))] += 1
    if subject == 0:
        return 0, width, height
    min_mass = max(12, int(subject * 0.012))

    def peaks(hist: list[int], min_sep: int, wrap: bool) -> int:
        cands = []
        last = len(hist) - 1
        for i, value in enumerate(hist):
            if value < min_mass:
                continue
            left = hist[i - 1] if i else (hist[-1] if wrap else 0)
            right = hist[i + 1] if i < last else (hist[0] if wrap else 0)
            if value >= left and value > right:
                cands.append(i)
            elif value > left and value >= right:
                cands.append(i)
        chosen: list[int] = []
        for i in sorted(cands, key=lambda k: -hist[k]):
            blocked = False
            for j in chosen:
                dist = abs(i - j)
                if wrap:
                    dist = min(dist, len(hist) - dist)
                if dist < min_sep:
                    blocked = True
                    break
            if not blocked:
                chosen.append(i)
        return len(chosen)

    return peaks(hues, 2, True) + peaks(lights, 5, False), width, height


def write_rgb_png(path: Path, width: int, height: int, rgb_at) -> None:
    rows = []
    for y in range(height):
        row = bytearray(1 + width * 3)
        for x in range(width):
            r, g, b = rgb_at(x, y)
            offset = 1 + x * 3
            row[offset] = r
            row[offset + 1] = g
            row[offset + 2] = b
        rows.append(bytes(row))
    compressed = zlib.compress(b"".join(rows), 9)

    def chunk(tag: bytes, payload: bytes) -> bytes:
        return struct.pack(">I", len(payload)) + tag + payload + struct.pack(">I", zlib.crc32(tag + payload) & 0xFFFFFFFF)

    ihdr = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", compressed) + chunk(b"IEND", b""))


def floor_failure(triangles: int, cohort: str) -> str | None:
    floor = TRIANGLE_FLOORS.get(cohort)
    if floor is None:
        return None
    if triangles < floor:
        return f"{cohort} triangle count {triangles} is below {floor}"
    return None


def evaluate_repo(slug: str, domain: str, cohort: str, *, exemplar: bool = False) -> list[str]:
    failures: list[str] = []
    root = vx.repo_path(slug, domain)
    if root is None or not root.is_dir():
        return [f"directory missing for {domain}/{slug}"]
    profile = "exemplar" if exemplar else "strict"
    failures.extend(vx.verify_repo(root, slug, domain, profile))
    if cohort in BOX_COHORTS or exemplar:
        vibe = root / "source" / f"{slug}.vibe"
        if not vibe.is_file():
            failures.append(f"missing source/{slug}.vibe")
        else:
            failures.extend(boxy_loft_hits(vibe.read_text(encoding="utf-8", errors="replace")))
    header_tris = triangle_count(root, slug)
    if exemplar:
        authored = receipt_triangles(root)
        if authored is None or authored < 10000:
            failures.append(f"exemplar preview receipt triangles {authored} are below the 10000 vertebrate bar")
    else:
        floor_hit = floor_failure(header_tris, cohort)
        if floor_hit:
            failures.append(floor_hit)
    for name, minimum in CHROMATIC_MIN.items():
        path = root / "previews" / name
        if not path.is_file():
            failures.append(f"missing previews/{name}")
            continue
        try:
            clusters, width, height = chromatic_clusters(path)
        except (OSError, ValueError, zlib.error) as exc:
            failures.append(f"previews/{name} unreadable ({exc})")
            continue
        if name in STUDIO_VIEWS and (width != 2048 or height != 2048):
            failures.append(f"previews/{name} is {width}x{height}, want 2048x2048")
        if clusters < minimum:
            failures.append(
                f"previews/{name} has {clusters} chromatic clusters, want >= {minimum} (monochrome clay rejected)"
            )
    return failures


def negative_fixture_failures() -> list[str]:
    failures = []
    with tempfile.TemporaryDirectory(prefix="tr00-neg-") as tmp:
        root = Path(tmp)
        clay = root / "clay.png"
        write_rgb_png(
            clay, 128, 128,
            lambda x, y: (150 + (x % 19), 22, 28) if (x - 64) ** 2 + (y - 64) ** 2 < 46 ** 2 else (153, 153, 153),
        )
        clusters, _w, _h = chromatic_clusters(clay)
        if clusters >= 3:
            failures.append(f"negative monochrome clay PNG was accepted ({clusters} clusters)")
        colourful = root / "colour.png"
        def paint(x: int, y: int) -> tuple[int, int, int]:
            if x < 8 or y < 8 or x >= 120 or y >= 120:
                return (153, 153, 153)
            if x < 60 and y < 64:
                return (200, 32, 40)
            if x >= 68 and y < 64:
                return (32, 96, 210)
            if y >= 72 and x < 60:
                return (12, 12, 14)
            if y >= 72:
                return (214, 216, 220)
            return (153, 153, 153)
        write_rgb_png(colourful, 128, 128, paint)
        good, _w, _h = chromatic_clusters(colourful)
        if good < 3:
            failures.append(f"control multi-material PNG collapsed to {good} clusters")
    boxy = """
let m = capability.invoke("hypermedia.manifold.loft", {
  sections: [[[0,0,0],[1,0,0],[1,1,0],[0,1,0]],[[0,0,1],[1,0,1],[1,1,1],[0,1,1]]],
  interpolation: "linear", samples: 1, caps: true
});
"""
    hits = boxy_loft_hits(boxy)
    if not hits:
        failures.append("negative 4-vertex linear slab was not detected")
    organic = """
let m = capability.invoke("hypermedia.manifold.loft", {
  sections: [[[0,0,0],[0.1,0,0],[0.2,0,0],[0.2,0.1,0],[0.2,0.2,0],[0.1,0.2,0],[0,0.2,0],[-0.1,0.2,0],[-0.1,0.1,0],[-0.1,0,0],[0,0,0.1],[0.1,0,0.1],[0.2,0,0.1],[0.2,0.1,0.1],[0.1,0.2,0.1],[0,0.2,0.1]]],
  interpolation: "cubic", samples: 2, caps: true
});
"""
    # The organic sample above is one 16-point ring repeated as a single section
    # only if the bracket parser sees 16 points. A single section is enough.
    if boxy_loft_hits(organic):
        failures.append("16-point cubic ring was flagged as a 4-vertex slab")
    low = floor_failure(4499, "arthropod")
    if low is None or "4500" not in low and "4,500" not in low:
        failures.append("sub-4500 boxy mesh was not rejected by the arthropod floor")
    if floor_failure(4500, "arthropod") is not None:
        failures.append("4500-tri arthropod mesh was rejected")
    if floor_failure(17999, "buddy") is None:
        failures.append("17999-tri buddy mesh was accepted")
    if floor_failure(18000, "buddy") is not None:
        failures.append("18000-tri buddy mesh was rejected")
    if floor_failure(13999, "vehicle") is None or floor_failure(9999, "vertebrate") is None:
        failures.append("vehicle or vertebrate floor did not reject a short mesh")
    if floor_failure(11999, "tree") is None or floor_failure(5499, "flower_fungus") is None:
        failures.append("tree or fungus floor did not reject a short mesh")
    return failures


def run_self_test() -> int:
    print("TR-00 self-test: exemplars, negative clay/box gate, buddy reference bytes")
    overall: list[str] = []
    try:
        import organic_loft_kit
        organic_loft_kit._self_check()
    except Exception as exc:  # noqa: BLE001 — self-test must report the kit failure
        print(f"FAIL organic_loft_kit ({exc})")
        overall.append(f"organic_loft_kit: {exc}")
    else:
        print("PASS organic_loft_kit")
    for slug, (domain, _floor) in EXEMPLARS.items():
        found = evaluate_repo(slug, domain, "vertebrate", exemplar=True)
        if found:
            print(f"FAIL {slug} ({len(found)})")
            for item in found:
                print(f"  - {item}")
            overall.extend(f"{slug}: {item}" for item in found)
        else:
            root = vx.repo_path(slug, domain)
            header = triangle_count(root, slug) if root else 0
            authored = receipt_triangles(root) if root else None
            print(f"PASS {slug} header_tris={header} receipt_tris={authored}")
    negatives = negative_fixture_failures()
    if negatives:
        print("FAIL negatives")
        for item in negatives:
            print(f"  - {item}")
        overall.extend(negatives)
    else:
        print("PASS negatives (monochrome clay PNG and <4500-tri boxy mesh rejected)")
    buddy = buddy_hash_failures()
    if buddy:
        print("FAIL buddy-references")
        for item in buddy:
            print(f"  - {item}")
        overall.extend(buddy)
    else:
        print("PASS buddy-references byte-identical")
    if overall:
        print(f"self-test failed ({len(overall)} issues)")
        return 1
    print("self-test passed")
    return 0


def resolve_jobs(slugs: list[str] | None, wave: int | None, all_waves: bool) -> list[tuple[str, str, int, str]]:
    rows = catalog()
    by_slug = {row[0]: row for row in rows}
    if all_waves:
        return rows
    if wave is not None:
        return [row for row in rows if row[2] == wave]
    jobs = []
    for slug in slugs or []:
        if slug in by_slug:
            jobs.append(by_slug[slug])
        elif slug in EXEMPLARS:
            domain, _floor = EXEMPLARS[slug]
            jobs.append((slug, domain, -1, "exemplar"))
        else:
            domain = "poiesis" if (vx.POIESIS / slug).is_dir() else "eco-intent"
            jobs.append((slug, domain, -1, "unknown"))
    return jobs


def run_jobs(jobs: list[tuple[str, str, int, str]]) -> int:
    if not jobs:
        print("no model slugs selected")
        return 0 if jobs is not None else 1
    failed = 0
    for slug, domain, wave, cohort in jobs:
        print(f"-- {slug} domain={domain} wave={wave} cohort={cohort}")
        if cohort == "unknown":
            print("  FAIL slug is not in a refinement packet")
            failed += 1
            continue
        exemplar = cohort == "exemplar"
        found = evaluate_repo(slug, domain, "vertebrate" if exemplar else cohort, exemplar=exemplar)
        if found:
            failed += 1
            for item in found:
                print(f"  FAIL {item}")
        else:
            print("  PASS")
    print(f"checked {len(jobs)}; failed {failed}")
    return 0 if failed == 0 else 1


def check_reference_provenance() -> list[str]:
    """Validate fetched plates. Buddy is hash-locked and is not required to carry sha256 fields."""
    failures = buddy_hash_failures()
    if not REFERENCES.is_dir():
        return failures + ["references directory missing"]
    checked = 0
    for folder in sorted(p for p in REFERENCES.iterdir() if p.is_dir()):
        if folder.name == "buddy":
            continue
        doc_path = folder / "PROVENANCE.json"
        if not doc_path.is_file():
            failures.append(f"references/{folder.name} missing PROVENANCE.json")
            continue
        try:
            doc = json.loads(doc_path.read_text(encoding="utf-8"))
        except json.JSONDecodeError as exc:
            failures.append(f"references/{folder.name}/PROVENANCE.json invalid ({exc})")
            continue
        files = doc.get("files") or []
        if not files:
            failures.append(f"references/{folder.name} provenance has no files")
            continue
        for item in files:
            name = str(item.get("filename") or "")
            spdx = str(item.get("spdx_license") or "")
            if spdx not in ALLOWED_REFERENCE_SPDX:
                failures.append(f"references/{folder.name}/{name} spdx {spdx!r} is not an allowed open license")
            for field in ("attribution_notice", "creator", "origin_uri", "sha256"):
                if not item.get(field):
                    failures.append(f"references/{folder.name}/{name} missing {field}")
            origin = str(item.get("origin_uri") or "")
            if origin and not origin.startswith("https://"):
                failures.append(f"references/{folder.name}/{name} origin_uri is not https")
            digest = str(item.get("sha256") or "")
            blob_path = folder / name
            if not blob_path.is_file():
                failures.append(f"references/{folder.name}/{name} missing bytes")
            elif digest and hashlib.sha256(blob_path.read_bytes()).hexdigest() != digest:
                failures.append(f"references/{folder.name}/{name} sha256 mismatch")
            checked += 1
    if checked == 0:
        failures.append("no fetched reference plates were found")
    return failures


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Verify timeline-world refinement geometry and colour")
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--check-references", action="store_true")
    parser.add_argument("--slugs", default="", help="Comma-separated slugs")
    parser.add_argument("--wave", type=int, default=None)
    parser.add_argument("--all-waves", action="store_true")
    args = parser.parse_args(argv)
    if args.self_test:
        return run_self_test()
    if args.check_references:
        found = check_reference_provenance()
        if found:
            for item in found:
                print(f"FAIL {item}")
            return 1
        print("PASS reference provenance")
        return 0
    slugs = [item.strip() for item in args.slugs.split(",") if item.strip()]
    if not slugs and args.wave is None and not args.all_waves:
        parser.error("pass --self-test, --check-references, --slugs, --wave, or --all-waves")
    if args.wave == 0:
        print("wave 0 has no model directories; verifier, loft kit, and reference plates only")
        return 0
    return run_jobs(resolve_jobs(slugs, args.wave, args.all_waves))


if __name__ == "__main__":
    sys.exit(main())
