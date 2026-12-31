#!/usr/bin/env python3
"""Stage open-licensed iNaturalist and Wikimedia Commons reference plates.

Harvests photographs for all 136 wild Australian species (work-packets waves
6-9) and all 47 Canberra and interstate landmarks (waves 2-3), plus the four
era vehicles. Species queries hit the iNaturalist observations API first:

    https://api.inaturalist.org/v1/observations?taxon_name=<Scientific+Binomial>
        &photos=true&photo_license=cc0,cc-by,cc-by-sa&quality_grade=research
        &per_page=15

Wikimedia Commons is the fallback, and the only source for landmarks and
vehicles. Peugeot 306 Cabriolet pixels must be red-dominant (not yellow).
Audi A4 B8 Avant pixels must be neutral metallic silver (not white).

references/buddy/ is never opened. The verified white Liberty wagon and grey
XC70 plates are left byte-identical. This script does not launch Colab.
"""
from __future__ import annotations

import argparse
import hashlib
import html
import io
import json
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path
from typing import Any

import verify_refinement_quality as quality

HERE = Path(__file__).resolve().parent
REFERENCES = HERE / "references"
WORK_PACKETS = HERE / "work-packets.json"
TRAIT_CACHE = HERE / "trait-cache"
UA = "WebizenWorldExpansion/0.0 (timeline-world reference-plate staging; local research)"
API_TIMEOUT_S = 20
IMAGE_TIMEOUT_S = 35
API_GAP_S = 1.15
ALLOWED = quality.ALLOWED_REFERENCE_SPDX
SPECIES_MIN = 125
LANDMARK_MIN = 35

# Hash-locked companion and the two coachwork plates that are already correct.
NEVER_TOUCH = frozenset({"buddy"})
PROTECTED_KEEP = frozenset({
    "subaru-liberty-wagon-1996-white",
    "volvo-xc70-2006-grey",
})

SKIP_TITLE = re.compile(
    r"icon|logo|diagram|distribution map|range map|coat of arms|pictogram|"
    r"wordmark|silhouette|postage|flag of|svg|illustration|locator map",
    re.I,
)
TAG_RE = re.compile(r"<[^>]+>")
SPDX_RANK = {"CC0-1.0": 0, "CC-BY-4.0": 1, "CC-BY-SA-4.0": 2, "LicenseRef-Public-Domain": 3}

# Confirmed by visual inspection plus the paint-hue gate. Tried before a
# category walk so a yellow cabriolet or a white Avant cannot win on rank.
PREFERRED_FILES = {
    "peugeot-306-cabriolet-red": (
        "File:The frontview of Peugeot 306 Cabriolet.JPG",
        "File:The rearview of Peugeot 306 Cabriolet.JPG",
    ),
    "audi-a4-avant-2009-silver": (
        "File:'09 Audi A4 Avant.JPG",
    ),
    "canberra-metro-lrv-tram": (
        "File:Canberra red LRV Alinga Street.jpg",
    ),
}

VEHICLES: list[dict[str, Any]] = [
    {
        "slug": "peugeot-306-cabriolet-red",
        "subject": "Peugeot 306 Cabriolet",
        "kind": "vehicle",
        "queries": ("Peugeot 306 Cabriolet red", "Peugeot 306 Cabriolet rouge"),
        "categories": ("Category:Peugeot_306_Cabriolet",),
        "colour": "red",
        "needles": ("306",),
        "any_needles": ("cabriolet", "cabrio", "convertible", "roadster"),
        "forbid": ("logo", "illustration"),
    },
    {
        "slug": "subaru-liberty-wagon-1996-white",
        "subject": "Subaru Liberty BG wagon",
        "kind": "vehicle",
        "queries": ("Subaru Liberty wagon", "Subaru Legacy BG wagon"),
        "categories": (),
        "colour": "",
        "needles": (),
        "any_needles": (),
        "forbid": (),
    },
    {
        "slug": "volvo-xc70-2006-grey",
        "subject": "Volvo XC70 P2",
        "kind": "vehicle",
        "queries": ("Volvo XC70 P2 Cross Country",),
        "categories": (),
        "colour": "",
        "needles": ("xc70",),
        "any_needles": (),
        "forbid": ("ex30", "ex40", "ex90"),
    },
    {
        "slug": "audi-a4-avant-2009-silver",
        "subject": "Audi A4 B8 Avant",
        "kind": "vehicle",
        "queries": ("Audi A4 Avant B8 silver", "Audi A4 B8 Avant"),
        "categories": (
            "Category:Audi_A4_Avant_B8",
            "Category:Audi_A4_Avant_B8_(2008)",
            "Category:Audi_A4_Avant_B8_(2011)",
        ),
        "colour": "silver",
        "needles": ("a4", "avant"),
        "any_needles": (),
        "forbid": ("allroad", "s4", "rs4", "limousine", "sedan", "b5", "b6", "b7", "b9", "a6"),
    },
]

# (slug, subject, queries, needles, any_needles, forbid)
LANDMARK_META: dict[str, tuple[str, tuple[str, ...], tuple[str, ...], tuple[str, ...], tuple[str, ...]]] = {
    "canberra-parliament-house": ("Australian Parliament House", ("Australian Parliament House Canberra",), ("parliament", "canberra"), (), ("old parliament",)),
    "canberra-old-parliament-house": ("Old Parliament House Canberra", ("Old Parliament House Canberra",), ("old", "parliament"), (), ()),
    "aboriginal-tent-embassy-precinct": ("Aboriginal Tent Embassy", ("Aboriginal Tent Embassy Canberra",), ("tent embassy",), (), ()),
    "reconciliation-place-promenade-canberra": ("Reconciliation Place Canberra", ("Reconciliation Place Canberra",), ("reconciliation",), (), ()),
    "federation-mall-civics-stage-canberra": ("Federation Mall Canberra", ("Federation Mall Canberra", "Land Axis Parliament Canberra"), ("canberra",), ("federation", "land axis", "parliament"), ()),
    "canberra-early-morning-centre": ("Early Morning Centre Canberra", ("Early Morning Centre Canberra Northbourne",), ("canberra",), ("morning", "northbourne"), ()),
    "anu-hanna-neumann-hackathon-hub": ("Hanna Neumann Building ANU", ("Hanna Neumann Building Australian National University",), ("neumann",), (), ()),
    "anu-kambri-cultural-pavilion": ("ANU Kambri precinct", ("Kambri Australian National University Canberra",), ("kambri",), (), ()),
    "unsw-canberra-reid-campus": ("UNSW Canberra ADFA", ("UNSW Canberra", "Australian Defence Force Academy Canberra"), ("canberra",), ("unsw", "defence force academy", "adfa"), ()),
    "unsw-adfa-innovation-auditorium": ("ADFA Canberra", ("Australian Defence Force Academy Canberra",), ("canberra",), ("defence", "adfa", "academy"), ()),
    "national-convention-centre-canberra": ("National Convention Centre Canberra", ("National Convention Centre Canberra",), ("convention", "canberra"), (), ()),
    "telstra-tower-black-mountain": ("Telstra Tower Black Mountain", ("Telstra Tower Canberra", "Black Mountain Tower Canberra"), ("canberra",), ("telstra", "black mountain"), ()),
    "canberra-metro-lrv-tram": ("Canberra Metro light rail", ("Canberra red LRV", "Canberra light rail tram"), ("canberra",), ("lrv", "tram"), ("green track", "prototype")),
    "canberra-metro-station-platform": ("Canberra light rail station", ("Canberra light rail station platform", "Alinga Street light rail"), ("canberra",), ("station", "platform", "light rail"), ()),
    "commonwealth-avenue-bridge-canberra": ("Commonwealth Avenue Bridge Canberra", ("Commonwealth Avenue Bridge Canberra",), ("commonwealth", "bridge"), (), ()),
    "kings-avenue-bridge-canberra": ("Kings Avenue Bridge Canberra", ("Kings Avenue Bridge Canberra",), ("kings", "bridge"), (), ()),
    "national-carillon-canberra": ("National Carillon Canberra", ("National Carillon Canberra",), ("carillon",), (), ()),
    "captain-cook-memorial-jet-canberra": ("Captain Cook Memorial Jet", ("Captain Cook Memorial Jet Canberra",), ("captain cook",), ("jet", "fountain"), ()),
    "canberra-garema-place-civic-pavilion": ("Garema Place Canberra", ("Garema Place Canberra",), ("garema",), (), ()),
    "canberra-griffin-midrise-office-building": ("Canberra Civic office building", ("London Circuit Canberra building", "Civic Canberra office"), ("canberra",), ("civic", "london circuit"), ()),
    "melbourne-convention-exhibition-centre": ("Melbourne Convention and Exhibition Centre", ("Melbourne Convention Exhibition Centre",), ("melbourne", "convention"), (), ()),
    "state-library-victoria": ("State Library Victoria", ("State Library Victoria Melbourne",), ("library",), ("victoria", "melbourne"), ()),
    "rmit-swanston-academic-building": ("RMIT Swanston Street", ("RMIT University Swanston Street Melbourne",), ("rmit",), (), ()),
    "parliament-house-victoria": ("Parliament House Victoria", ("Parliament House Melbourne Victoria",), ("parliament", "melbourne"), (), ()),
    "melbourne-collins-street-heritage-building": ("Collins Street Melbourne", ("Collins Street Melbourne heritage building",), ("collins", "melbourne"), (), ()),
    "unimelb-old-quadrangle": ("University of Melbourne Old Quadrangle", ("Old Quadrangle University of Melbourne", "University of Melbourne Old Quad"), ("melbourne",), ("quadrangle", "old quad", "quad"), ()),
    "unimelb-melbourne-connect": ("Melbourne Connect", ("Melbourne Connect University of Melbourne",), ("melbourne connect",), (), ()),
    "melbourne-goods-shed-docklands": ("Goods Shed Docklands", ("Goods Shed Docklands Melbourne",), ("goods shed",), (), ()),
    "melbourne-southbank-pedestrian-bridge": ("Southbank footbridge Melbourne", ("Southbank footbridge Yarra Melbourne", "Seafarers Bridge Melbourne"), ("melbourne",), ("bridge", "footbridge", "southbank"), ()),
    "icc-sydney-convention-centre": ("ICC Sydney", ("International Convention Centre Sydney", "ICC Sydney Darling Harbour"), ("sydney",), ("convention", "icc"), ()),
    "circular-quay-ferry-wharf": ("Circular Quay ferry wharf", ("Circular Quay ferry wharf Sydney",), ("circular quay",), (), ()),
    "the-rocks-sandstone-heritage-terrace": ("The Rocks Sydney", ("The Rocks Sydney sandstone",), ("rocks", "sydney"), (), ()),
    "sydney-central-clocktower-concourse": ("Sydney Central station", ("Central railway station Sydney clock tower",), ("sydney",), ("central", "clock"), ()),
    "uts-broadway-innovation-podium": ("UTS Broadway Sydney", ("University of Technology Sydney Broadway", "UTS Central Sydney"), ("sydney",), ("uts", "technology"), ()),
    "south-eveleigh-locomotive-workshop": ("Eveleigh Locomotive Workshop", ("Eveleigh Locomotive Workshop Sydney", "South Eveleigh locomotive"), ("eveleigh",), (), ()),
    "usyd-main-quadrangle": ("University of Sydney Quadrangle", ("University of Sydney Main Quadrangle",), ("sydney",), ("quadrangle", "quad"), ()),
    "unsw-sydney-scientia-pavilion": ("UNSW Scientia Building", ("UNSW Scientia Building Kensington",), ("scientia",), (), ()),
    "brisbane-convention-exhibition-centre": ("Brisbane Convention and Exhibition Centre", ("Brisbane Convention and Exhibition Centre",), ("brisbane", "convention"), (), ()),
    "south-bank-grand-arbour-brisbane": ("South Bank Grand Arbour", ("Grand Arbour South Bank Brisbane",), ("brisbane",), ("arbour", "arbor"), ()),
    "qut-gardens-point-stem-hub": ("QUT Gardens Point", ("QUT Gardens Point Brisbane", "Queensland University of Technology"), ("brisbane",), ("qut", "gardens point"), ()),
    "brisbane-tc-beirne-startup-precinct": ("Fortitude Valley Brisbane", ("Fortitude Valley Brisbane building", "TC Beirne Brisbane"), ("brisbane",), ("fortitude", "beirne", "valley"), ()),
    "griffith-gold-coast-knowledge-building": ("Griffith University Gold Coast", ("Griffith University Gold Coast campus",), ("griffith",), ("gold coast",), ()),
    "cairns-convention-centre": ("Cairns Convention Centre", ("Cairns Convention Centre",), ("cairns", "convention"), (), ()),
    "cairns-reef-fleet-terminal-wharf": ("Cairns Reef Fleet Terminal", ("Reef Fleet Terminal Cairns",), ("cairns",), ("reef", "fleet", "terminal"), ()),
    "jcu-cairns-tropical-research-hub": ("James Cook University Cairns", ("James Cook University Cairns campus",), ("cairns",), ("cook", "jcu"), ()),
    "perth-convention-exhibition-centre": ("Perth Convention and Exhibition Centre", ("Perth Convention and Exhibition Centre",), ("perth", "convention"), (), ()),
    "elizabeth-quay-footbridge-perth": ("Elizabeth Quay Bridge Perth", ("Elizabeth Quay Bridge Perth", "Elizabeth Quay footbridge"), ("elizabeth quay",), (), ()),
}

_LAST_API = 0.0


def assert_safe_dir(folder: Path) -> None:
    folder = folder.resolve()
    root = REFERENCES.resolve()
    buddy = (REFERENCES / "buddy").resolve()
    if folder == buddy or buddy in folder.parents or folder.name == "buddy":
        raise SystemExit("refusing to modify references/buddy")
    if folder != root and root not in folder.parents:
        raise SystemExit(f"refusing to write outside references: {folder}")


def strip_html(value: str) -> str:
    text = TAG_RE.sub(" ", html.unescape(value or ""))
    return " ".join(text.split())


def _read_url(url: str, accept: str, timeout: float) -> bytes:
    request = urllib.request.Request(url, headers={"User-Agent": UA, "Accept": accept})
    delay = 4.0
    last: Exception | None = None
    for _attempt in range(6):
        try:
            with urllib.request.urlopen(request, timeout=timeout) as response:
                return response.read(16_000_000)
        except urllib.error.HTTPError as exc:
            last = exc
            if exc.code not in {429, 503}:
                raise
            time.sleep(delay)
            delay = min(delay * 2, 60.0)
        except (urllib.error.URLError, TimeoutError, ConnectionError) as exc:
            last = exc
            time.sleep(delay)
            delay = min(delay * 2, 30.0)
    if last:
        raise last
    raise TimeoutError(url)


def pace_api() -> None:
    global _LAST_API
    wait = API_GAP_S - (time.time() - _LAST_API)
    if wait > 0:
        time.sleep(wait)
    _LAST_API = time.time()


def http_bytes(url: str) -> bytes:
    return _read_url(url, "*/*", IMAGE_TIMEOUT_S)


def http_json(url: str) -> dict[str, Any]:
    pace_api()
    return json.loads(_read_url(url, "application/json", API_TIMEOUT_S).decode("utf-8"))


def spdx_from_commons(short_name: str, usage: str) -> str | None:
    blob = f"{short_name} {usage}".lower().replace("_", " ")
    if any(token in blob for token in ("by-nc", "by nc", "noncommercial", "noderiv", "by-nd", "by nd")):
        return None
    if "cc0" in blob or "public domain dedication" in blob:
        return "CC0-1.0"
    if "by-sa" in blob or "by sa" in blob or "share alike" in blob or "share-alike" in blob:
        return "CC-BY-SA-4.0" if "4.0" in blob else None
    if "public domain" in blob or blob.strip() in {"pd", "pdm"}:
        return "LicenseRef-Public-Domain"
    if ("cc by" in blob or "cc-by" in blob or "attribution" in blob) and "4.0" in blob:
        return "CC-BY-4.0"
    return None


def spdx_from_inat(code: str) -> str | None:
    token = (code or "").strip().lower()
    return {"cc0": "CC0-1.0", "cc-by": "CC-BY-4.0", "cc-by-sa": "CC-BY-SA-4.0"}.get(token)


def extension_for(mime: str, url: str) -> str:
    if mime == "image/png" or url.lower().split("?", 1)[0].endswith(".png"):
        return ".png"
    return ".jpg"


def looks_like_image(blob: bytes) -> bool:
    return blob.startswith(b"\xff\xd8") or blob.startswith(b"\x89PNG\r\n\x1a\n")


def _meta_value(meta: dict[str, Any], key: str) -> str:
    return strip_html(str(((meta.get(key) or {}).get("value")) or ""))


def candidate_from_imageinfo(title: str, info: dict[str, Any]) -> dict[str, Any] | None:
    if SKIP_TITLE.search(title):
        return None
    mime = str(info.get("mime") or "")
    if mime not in {"image/jpeg", "image/png"}:
        return None
    meta = info.get("extmetadata") or {}
    spdx = spdx_from_commons(_meta_value(meta, "LicenseShortName"), _meta_value(meta, "UsageTerms"))
    if spdx not in ALLOWED:
        return None
    download = str(info.get("thumburl") or info.get("url") or "")
    if not download:
        return None
    artist = _meta_value(meta, "Artist") or "unknown creator"
    description = _meta_value(meta, "ImageDescription") or title
    return {
        "source": "wikimedia-commons",
        "spdx_license": spdx,
        "creator": artist[:240],
        "title": title,
        "description": description[:400],
        "origin_uri": info.get("descriptionurl") or download,
        "download": download,
        "mime": mime,
        "rank": SPDX_RANK[spdx],
    }


def commons_search(query: str, limit: int = 10) -> list[dict[str, Any]]:
    params = {
        "action": "query",
        "format": "json",
        "generator": "search",
        "gsrsearch": f"filetype:bitmap {query}",
        "gsrnamespace": "6",
        "gsrlimit": str(limit),
        "prop": "imageinfo",
        "iiprop": "url|mime|size|extmetadata",
        "iiurlwidth": "1280",
    }
    url = "https://commons.wikimedia.org/w/api.php?" + urllib.parse.urlencode(params)
    payload = http_json(url)
    pages = (payload.get("query") or {}).get("pages") or {}
    found = []
    for page in pages.values():
        info = (page.get("imageinfo") or [{}])[0]
        item = candidate_from_imageinfo(str(page.get("title") or ""), info)
        if item:
            found.append(item)
    found.sort(key=lambda item: item["rank"])
    return found


def commons_by_titles(titles: list[str]) -> list[dict[str, Any]]:
    found = []
    for index in range(0, len(titles), 8):
        chunk = titles[index:index + 8]
        params = {
            "action": "query",
            "format": "json",
            "prop": "imageinfo",
            "titles": "|".join(chunk),
            "iiprop": "url|mime|size|extmetadata",
            "iiurlwidth": "1280",
        }
        url = "https://commons.wikimedia.org/w/api.php?" + urllib.parse.urlencode(params)
        payload = http_json(url)
        for page in ((payload.get("query") or {}).get("pages") or {}).values():
            info = (page.get("imageinfo") or [{}])[0]
            item = candidate_from_imageinfo(str(page.get("title") or ""), info)
            if item:
                found.append(item)
    found.sort(key=lambda item: item["rank"])
    return found


def commons_category_files(category: str, limit: int = 80) -> list[str]:
    titles: list[str] = []
    cont: dict[str, str] = {}
    while len(titles) < limit:
        params = {
            "action": "query",
            "format": "json",
            "list": "categorymembers",
            "cmtitle": category,
            "cmtype": "file",
            "cmlimit": "50",
        }
        params.update(cont)
        url = "https://commons.wikimedia.org/w/api.php?" + urllib.parse.urlencode(params)
        payload = http_json(url)
        for member in (payload.get("query") or {}).get("categorymembers") or []:
            title = str(member.get("title") or "")
            if title and not SKIP_TITLE.search(title):
                titles.append(title)
            if len(titles) >= limit:
                break
        if "continue" not in payload:
            break
        cont = {key: str(value) for key, value in payload["continue"].items()}
    return titles


def enlarge_inat(url: str) -> list[str]:
    sizes: list[str] = []
    for dest in ("large", "original", "medium"):
        swapped = url
        for src in ("square", "small", "thumb", "medium", "large"):
            swapped = swapped.replace(f"/{src}.", f"/{dest}.")
        if swapped not in sizes:
            sizes.append(swapped)
    if url not in sizes:
        sizes.append(url)
    return sizes


def inat_candidates(binomial: str) -> list[dict[str, Any]]:
    """Research-grade open photos. Parameter set matches the Pass 3 contract."""
    params = {
        "taxon_name": binomial,
        "photos": "true",
        "photo_license": "cc0,cc-by,cc-by-sa",
        "quality_grade": "research",
        "per_page": "15",
        "order_by": "votes",
        "order": "desc",
    }
    url = "https://api.inaturalist.org/v1/observations?" + urllib.parse.urlencode(params)
    observations = http_json(url)
    found = []
    for obs in observations.get("results") or []:
        user = ((obs.get("user") or {}).get("name")) or ((obs.get("user") or {}).get("login")) or "iNaturalist observer"
        origin = str(obs.get("uri") or f"https://www.inaturalist.org/observations/{obs.get('id')}")
        if origin.startswith("http://"):
            origin = "https://" + origin[len("http://"):]
        for photo in obs.get("photos") or []:
            spdx = spdx_from_inat(str(photo.get("license_code") or ""))
            if spdx not in ALLOWED:
                continue
            raw = str(photo.get("url") or "")
            if not raw:
                continue
            attribution = strip_html(str(photo.get("attribution") or "")) or str(user)
            found.append({
                "source": "inaturalist",
                "spdx_license": spdx,
                "creator": strip_html(str(user))[:240],
                "title": binomial,
                "description": attribution[:400],
                "origin_uri": origin,
                "download": enlarge_inat(raw)[0],
                "download_alts": enlarge_inat(raw),
                "mime": "image/jpeg",
                "rank": SPDX_RANK[spdx],
            })
    found.sort(key=lambda item: item["rank"])
    return found


def _folder_ok(folder: Path) -> bool:
    doc_path = folder / "PROVENANCE.json"
    if not doc_path.is_file():
        return False
    try:
        doc = json.loads(doc_path.read_text(encoding="utf-8"))
    except json.JSONDecodeError:
        return False
    files = doc.get("files") or []
    if not files:
        return False
    for item in files:
        name = str(item.get("filename") or "")
        if item.get("spdx_license") not in ALLOWED:
            return False
        if not all(item.get(field) for field in ("attribution_notice", "creator", "origin_uri", "sha256")):
            return False
        path = folder / name
        if not path.is_file():
            return False
        if hashlib.sha256(path.read_bytes()).hexdigest() != item.get("sha256"):
            return False
    return True


def _load_rgb(blob: bytes):
    from PIL import Image

    image = Image.open(io.BytesIO(blob)).convert("RGB")
    image.thumbnail((420, 420))
    return image


def paint_accepts(kind: str, blob: bytes) -> tuple[bool, float]:
    """Return (accepted, score). Red rejects yellow; silver rejects white."""
    image = _load_rgb(blob)
    width, height = image.size
    pixels = image.load()
    x0, x1 = int(width * 0.20), int(width * 0.80)
    y0, y1 = int(height * 0.30), int(height * 0.75)
    red = yellow = silver = white = sampled = 0
    for y in range(y0, y1, 2):
        for x in range(x0, x1, 2):
            r, g, b = pixels[x, y]
            sampled += 1
            rf, gf, bf = r / 255.0, g / 255.0, b / 255.0
            if r > 1.6 * max(g, 1) and r > 1.6 * max(b, 1) and r > 90:
                red += 1
            if min(rf, gf) > 0.35 and bf < 0.55 * min(rf, gf) and abs(rf - gf) < 0.22:
                yellow += 1
            spread = max(rf, gf, bf) - min(rf, gf, bf)
            lum = 0.2126 * rf + 0.7152 * gf + 0.0722 * bf
            if spread > 0.12:
                continue
            if lum > 0.82:
                white += 1
            elif 0.38 <= lum <= 0.76:
                silver += 1
    if sampled < 40:
        return False, 0.0
    if kind == "red":
        ok = red / sampled >= 0.18 and yellow / sampled < 0.08 and red > 4 * yellow
        return ok, red / sampled
    if kind == "silver":
        # Neutral metallic body. Bright white paint (luminance > 0.82) loses to silver.
        ok = silver / sampled >= 0.22 and white < silver * 0.55 and white / sampled <= 0.22
        return ok, silver / sampled
    return True, 1.0


def text_ok(item: dict[str, Any], needles: tuple[str, ...], any_needles: tuple[str, ...], forbid: tuple[str, ...]) -> bool:
    blob = f"{item.get('title') or ''} {item.get('description') or ''}".lower()
    if any(token in blob for token in forbid):
        return False
    if any(token not in blob for token in needles):
        return False
    if any_needles and not any(token in blob for token in any_needles):
        return False
    return True


def download_image(item: dict[str, Any]) -> bytes | None:
    urls = list(item.get("download_alts") or [])
    primary = str(item.get("download") or "")
    if primary and primary not in urls:
        urls.insert(0, primary)
    for url in urls[:3]:
        try:
            blob = http_bytes(url)
        except (urllib.error.URLError, TimeoutError, OSError):
            continue
        if len(blob) >= 8000 and looks_like_image(blob):
            return blob
    return None


def slug_from_owned(owned: str) -> str | None:
    parts = owned.replace("\\", "/").rstrip("/").split("/")
    if not parts or parts[-1] != "**":
        return None
    name = parts[-2]
    if name.endswith(".py") or name.endswith(".json"):
        return None
    return name


def packet_slugs(domain: str, waves: set[int]) -> list[str]:
    document = json.loads(WORK_PACKETS.read_text(encoding="utf-8"))
    found: list[str] = []
    for packet in document.get("packets") or []:
        if packet.get("wave") not in waves:
            continue
        for owned in packet.get("owned_paths") or []:
            text = str(owned).replace("\\", "/")
            if f"/{domain}/" not in text:
                continue
            slug = slug_from_owned(text)
            if slug and slug not in found and slug not in NEVER_TOUCH:
                found.append(slug)
    return found


def binomial_queries(slug: str) -> tuple[str, tuple[str, ...], str]:
    path = TRAIT_CACHE / f"{slug}.json"
    scientific = ""
    vernacular = ""
    aliases: list[str] = []
    if path.is_file():
        trait = json.loads(path.read_text(encoding="utf-8"))
        scientific = str(trait.get("scientific_name") or "").strip()
        vernacular = str(trait.get("vernacular_en") or "").strip()
        ala = (((trait.get("identifiers") or {}).get("ala_namematching") or {}).get("scientific_name")) or ""
        ala = str(ala).strip()
        if ala and "(" not in ala and ala.lower() != scientific.lower():
            ala_parts = ala.split()
            sci_parts = scientific.split()
            if len(ala_parts) == 2 and len(sci_parts) == 2:
                if ala_parts[1][:4].lower() == sci_parts[1][:4].lower():
                    aliases.append(ala)
    if not scientific:
        parts = slug.split("-")
        scientific = f"{parts[0].capitalize()} {' '.join(parts[1:])}" if len(parts) > 1 else slug
    names = [scientific]
    for alias in aliases:
        if alias not in names:
            names.append(alias)
    if slug == "canis-dingo":
        for extra in ("Canis lupus dingo", "Canis familiaris dingo"):
            if extra not in names:
                names.append(extra)
    subject = scientific if not vernacular else f"{scientific} ({vernacular})"
    return scientific, tuple(names), subject


def build_catalog() -> list[dict[str, Any]]:
    catalog: list[dict[str, Any]] = [dict(row) for row in VEHICLES]
    for slug in packet_slugs("poiesis", {2, 3}):
        meta = LANDMARK_META.get(slug)
        if meta is None:
            subject = slug.replace("-", " ")
            meta = (subject, (subject,), (slug.split("-")[0],), (), ())
        subject, queries, needles, any_needles, forbid = meta
        catalog.append({
            "slug": slug,
            "subject": subject,
            "kind": "landmark",
            "queries": queries,
            "categories": (),
            "colour": "",
            "needles": needles,
            "any_needles": any_needles,
            "forbid": forbid,
            "names": (),
        })
    for slug in packet_slugs("eco-intent", {6, 7, 8, 9}):
        scientific, names, subject = binomial_queries(slug)
        epithet = scientific.split()[-1].lower() if scientific else slug.split("-")[-1]
        catalog.append({
            "slug": slug,
            "subject": subject,
            "kind": "taxon",
            "queries": (scientific, names[-1] if len(names) > 1 else scientific),
            "categories": (),
            "colour": "",
            "needles": (epithet,),
            "any_needles": (),
            "forbid": (),
            "names": names,
        })
    return catalog


def image_paths(folder: Path) -> list[Path]:
    return [path for path in folder.iterdir() if path.suffix.lower() in {".jpg", ".jpeg", ".png"}] if folder.is_dir() else []


def colour_on_disk_ok(slug: str, kind: str) -> bool:
    if kind not in {"red", "silver"}:
        return True
    folder = REFERENCES / slug
    paths = image_paths(folder)
    if not paths:
        return False
    try:
        ok, _score = paint_accepts(kind, paths[0].read_bytes())
    except OSError:
        return False
    return ok


def write_plate(slug: str, subject: str, item: dict[str, Any], blob: bytes) -> str:
    folder = REFERENCES / slug
    folder.mkdir(parents=True, exist_ok=True)
    assert_safe_dir(folder)
    ext = extension_for(str(item["mime"]), str(item["download"]))
    filename = f"{slug}-reference{ext}"
    digest = hashlib.sha256(blob).hexdigest()
    notice = (
        f"{item['creator']} — {item['description']}. "
        f"License {item['spdx_license']}. Source {item['origin_uri']}"
    )
    (folder / filename).write_bytes(blob)
    for stale in image_paths(folder):
        if stale.name != filename:
            stale.unlink()
    doc = {
        "schema": "qualia.source-asset-provenance/v1",
        "subject": subject,
        "slug": slug,
        "reference_kind": "open_licensed_photograph",
        "source_api": item["source"],
        "spdx_license": item["spdx_license"],
        "attribution_notice": notice,
        "creator": item["creator"],
        "origin_uri": item["origin_uri"],
        "sha256": digest,
        "files": [
            {
                "filename": filename,
                "spdx_license": item["spdx_license"],
                "attribution_notice": notice,
                "creator": item["creator"],
                "origin_uri": item["origin_uri"],
                "sha256": digest,
                "source": item["source"],
                "reference_kind": "open_licensed_photograph",
                "bytes": len(blob),
            }
        ],
    }
    (folder / "PROVENANCE.json").write_text(json.dumps(doc, indent=2) + "\n", encoding="utf-8")
    return filename


def consider(item: dict[str, Any], colour: str, errors: list[str]) -> tuple[dict[str, Any], bytes] | None:
    blob = download_image(item)
    if blob is None:
        errors.append(f"download failed {item.get('title')}")
        return None
    if colour:
        try:
            ok, score = paint_accepts(colour, blob)
        except OSError as exc:
            errors.append(str(exc))
            return None
        if not ok:
            errors.append(f"paint gate {colour} rejected {item.get('title')} score={score:.3f}")
            return None
        item = dict(item)
        item["paint_score"] = score
    return item, blob


def gather_candidates(row: dict[str, Any], errors: list[str]) -> list[dict[str, Any]]:
    found: list[dict[str, Any]] = []
    slug = row["slug"]
    preferred = PREFERRED_FILES.get(slug) or ()
    if preferred:
        try:
            found.extend(commons_by_titles(list(preferred)))
        except (urllib.error.URLError, TimeoutError, json.JSONDecodeError, OSError) as exc:
            errors.append(f"preferred: {exc}")
    if row["kind"] == "taxon":
        for name in row.get("names") or row["queries"]:
            if found:
                break
            try:
                found.extend(inat_candidates(str(name)))
            except (urllib.error.URLError, TimeoutError, json.JSONDecodeError, OSError) as exc:
                errors.append(f"inaturalist {name}: {exc}")
        if not found:
            for query in row["queries"]:
                try:
                    found.extend(commons_search(str(query), 8))
                except (urllib.error.URLError, TimeoutError, json.JSONDecodeError, OSError) as exc:
                    errors.append(f"commons {query}: {exc}")
                if found:
                    break
        return found
    for query in row["queries"]:
        try:
            found.extend(commons_search(str(query), 12))
        except (urllib.error.URLError, TimeoutError, json.JSONDecodeError, OSError) as exc:
            errors.append(f"commons {query}: {exc}")
        if found and not row.get("colour"):
            break
    return found


def stage_one(row: dict[str, Any], force: bool) -> dict[str, Any]:
    slug = str(row["slug"])
    kind = str(row["kind"])
    if slug in NEVER_TOUCH:
        raise SystemExit("refusing to stage references/buddy")
    folder = REFERENCES / slug
    assert_safe_dir(folder)
    colour = str(row.get("colour") or "")
    protected = slug in PROTECTED_KEEP
    if folder.is_dir() and _folder_ok(folder) and not force and (protected or colour_on_disk_ok(slug, colour) or not colour):
        if not colour or colour_on_disk_ok(slug, colour) or protected:
            if protected or not colour or colour_on_disk_ok(slug, colour):
                return {"slug": slug, "status": "kept", "kind": kind}
    if protected and folder.is_dir() and _folder_ok(folder):
        return {"slug": slug, "status": "kept", "kind": kind}
    errors: list[str] = []
    candidates = gather_candidates(row, errors)
    needles = tuple(row.get("needles") or ())
    any_needles = tuple(row.get("any_needles") or ())
    forbid = tuple(row.get("forbid") or ())
    # iNaturalist hits are already bound to the binomial; Commons text still has to match.
    filtered = []
    for item in candidates:
        if item["source"] == "inaturalist" or text_ok(item, needles, any_needles, forbid):
            filtered.append(item)
    filtered.sort(key=lambda item: (0 if item["title"] in (PREFERRED_FILES.get(slug) or ()) else 1, item["rank"]))
    chosen: tuple[dict[str, Any], bytes] | None = None
    seen: set[str] = set()
    attempts = 0
    for item in filtered:
        key = str(item.get("origin_uri") or item.get("title"))
        if key in seen:
            continue
        seen.add(key)
        attempts += 1
        if attempts > (12 if colour else 4):
            break
        # Non-preferred Audi fallbacks must name a silver/grey paint, never white or black.
        if colour == "silver" and item["title"] not in (PREFERRED_FILES.get(slug) or ()):
            blob_text = f"{item.get('title')} {item.get('description')}".lower()
            if any(token in blob_text for token in ("white", "weiss", "weiß", "ibis", "black", "blau", "blue", "rot", "red", "beige", "gelb")):
                continue
            if not any(token in blob_text for token in ("silver", "silber", "grey", "gray", "grau", "eissilber", "metallic")):
                continue
        picked = consider(item, colour, errors)
        if picked:
            chosen = picked
            break
    if chosen is None and colour and row.get("categories"):
        for category in row.get("categories") or ():
            if chosen:
                break
            try:
                titles = commons_category_files(str(category), 40)
                extra = commons_by_titles(titles)
            except (urllib.error.URLError, TimeoutError, json.JSONDecodeError, OSError) as exc:
                errors.append(f"category {category}: {exc}")
                continue
            for item in extra:
                if not text_ok(item, needles, any_needles, forbid):
                    continue
                key = str(item.get("origin_uri") or item.get("title"))
                if key in seen:
                    continue
                seen.add(key)
                picked = consider(item, colour, errors)
                if picked:
                    chosen = picked
                    break
    if chosen is None:
        return {"slug": slug, "status": "miss", "kind": kind, "errors": errors[:4]}
    item, blob = chosen
    filename = write_plate(slug, str(row["subject"]), item, blob)
    return {
        "slug": slug,
        "status": "fetched",
        "kind": kind,
        "spdx_license": item["spdx_license"],
        "source": item["source"],
        "bytes": len(blob),
        "filename": filename,
    }


def selected(catalog: list[dict[str, Any]], raw: str) -> list[dict[str, Any]]:
    wanted = {item.strip() for item in raw.split(",") if item.strip()}
    if not wanted:
        return catalog
    return [row for row in catalog if row["slug"] in wanted]


def on_disk(catalog: list[dict[str, Any]], kind: str) -> int:
    return sum(1 for row in catalog if row["kind"] == kind and _folder_ok(REFERENCES / row["slug"]))


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Fetch open-licensed reference plates")
    parser.add_argument("--slugs", default="", help="Comma-separated subset")
    parser.add_argument("--force", action="store_true", help="Replace an existing valid plate (never buddy, Liberty, or XC70)")
    parser.add_argument("--verify", action="store_true", help="Check provenance on disk and buddy hashes; no network")
    parser.add_argument("--list", action="store_true", help="Print catalog counts and exit")
    args = parser.parse_args(argv)
    if args.verify:
        found = quality.check_reference_provenance()
        if found:
            for item in found:
                print(f"FAIL {item}")
            return 1
        print("PASS reference provenance")
        return 0
    catalog = build_catalog()
    counts = {kind: sum(1 for row in catalog if row["kind"] == kind) for kind in ("vehicle", "landmark", "taxon")}
    if args.list:
        print(f"catalog vehicles={counts['vehicle']} landmarks={counts['landmark']} taxa={counts['taxon']}")
        missing_meta = [row["slug"] for row in catalog if row["kind"] == "landmark" and row["slug"] not in LANDMARK_META]
        if missing_meta:
            print("landmarks without curated queries: " + ", ".join(missing_meta))
        return 0 if counts["taxon"] == 136 and counts["landmark"] == 47 and counts["vehicle"] == 4 else 1
    if counts["taxon"] != 136 or counts["landmark"] != 47:
        print(f"FAIL catalog counts taxa={counts['taxon']} landmarks={counts['landmark']} (expected 136 and 47)")
        return 1
    before = quality.buddy_hash_failures()
    if before:
        for item in before:
            print(f"FAIL {item}")
        return 1
    rows = []
    for row in selected(catalog, args.slugs):
        print(f"-- {row['slug']}")
        try:
            result = stage_one(row, args.force)
        except SystemExit:
            raise
        except Exception as exc:  # noqa: BLE001 — one plate must not abort the harvest
            result = {"slug": row["slug"], "status": "miss", "kind": row["kind"], "errors": [str(exc)]}
        rows.append(result)
        print(f"  {result['status']} {result.get('spdx_license', '')} {result.get('source', '')}")
    after = quality.buddy_hash_failures()
    receipt_path = REFERENCES / "FETCH-RECEIPT.json"
    by_slug = {row["slug"]: {"slug": row["slug"], "status": "kept", "kind": row["kind"]} for row in catalog}
    if receipt_path.is_file():
        try:
            prior = json.loads(receipt_path.read_text(encoding="utf-8"))
            for item in prior.get("results") or []:
                if isinstance(item, dict) and item.get("slug") in by_slug and item["slug"] not in {row["slug"] for row in rows}:
                    by_slug[str(item["slug"])] = item
        except json.JSONDecodeError:
            pass
    for result in rows:
        by_slug[result["slug"]] = result
    merged = [by_slug[row["slug"]] for row in catalog]
    species_disk = on_disk(catalog, "taxon")
    landmark_disk = on_disk(catalog, "landmark")
    vehicle_disk = on_disk(catalog, "vehicle")
    receipt = {
        "schema": "webizen.reference-plate-fetch/v1",
        "launched_colab": False,
        "timeout_seconds": API_TIMEOUT_S,
        "user_agent": UA,
        "buddy_untouched": not after,
        "species_on_disk": species_disk,
        "species_expected": 136,
        "landmarks_on_disk": landmark_disk,
        "landmarks_expected": 47,
        "vehicles_on_disk": vehicle_disk,
        "results": merged,
    }
    REFERENCES.mkdir(parents=True, exist_ok=True)
    assert_safe_dir(REFERENCES)
    receipt_path.write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    if after:
        for item in after:
            print(f"FAIL {item}")
        return 1
    colour_fail = []
    for slug, colour in (("peugeot-306-cabriolet-red", "red"), ("audi-a4-avant-2009-silver", "silver")):
        if not colour_on_disk_ok(slug, colour):
            colour_fail.append(slug)
    partial = bool(args.slugs)
    misses = [row["slug"] for row in rows if row["status"] == "miss"]
    print(
        f"staged plates on disk: vehicles={vehicle_disk} landmarks={landmark_disk} "
        f"taxa={species_disk}; buddy bytes unchanged"
    )
    if colour_fail and (not partial or any(slug in set(args.slugs.split(",")) for slug in colour_fail)):
        print("FAIL paint hue: " + ", ".join(colour_fail))
        return 1
    if not partial:
        if vehicle_disk < 4 or species_disk < SPECIES_MIN or landmark_disk < LANDMARK_MIN:
            print(
                f"FAIL thresholds vehicles={vehicle_disk}/4 taxa={species_disk}/{SPECIES_MIN} "
                f"landmarks={landmark_disk}/{LANDMARK_MIN}"
            )
            if misses:
                print("missed " + ", ".join(misses))
            return 1
    elif misses:
        print("missed " + ", ".join(misses))
        return 1
    if misses:
        print("missed (within threshold) " + ", ".join(misses))
    return 0


if __name__ == "__main__":
    sys.exit(main())
