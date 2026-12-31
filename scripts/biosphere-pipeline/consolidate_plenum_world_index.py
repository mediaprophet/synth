#!/usr/bin/env python3
"""
Webizen Plenum (`webizen-plenum`) — Headless World-Index & Zone Consolidation Tool.

Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

Publish-First Policy (`enforcement_mode: "advisory"` default):
- Scans all `plenum-manifest.json` sidecars across `C:/github/eco-intent` and `C:/github/poiesis`,
  plus all spatial zones under `C:/github/webizen-website/production/`.
- Emits a unified, geodetically-anchored `plenum-world-index.json` and `plenum-world-index.n3`
  under `C:/github/webizen-website/data/ewm/` so Webizen Plenum resolves every asset and zone
  within one continuous world without blocking on human-UI gates or missing optional layers.
"""

from __future__ import annotations

import hashlib
import json
import os
from datetime import datetime, timezone
from pathlib import Path

ECO_INTENT_ROOT = Path("C:/github/eco-intent")
POIESIS_ROOT = Path("C:/github/poiesis")
PRODUCTION_ROOT = Path("C:/github/webizen-website/production")
OUT_DIR = Path("C:/github/webizen-website/data/ewm")

# Known Cotter / Canberra / Orbital geodetic anchors for existing production zones
ZONE_ANCHORS: dict[str, dict] = {
    "cotter-drive": {"lat": -35.3247, "lon": 148.9438, "alt_m": 498.0, "priority": 20, "radius_m": 600.0},
    "campsite": {"lat": -35.3242, "lon": 148.9445, "alt_m": 499.0, "priority": 30, "radius_m": 150.0},
    "lush-woodland": {"lat": -35.3258, "lon": 148.9422, "alt_m": 504.0, "priority": 25, "radius_m": 300.0},
    "river-habitat": {"lat": -35.3250, "lon": 148.9432, "alt_m": 495.0, "priority": 25, "radius_m": 250.0},
    "civics-kit": {"lat": -35.3235, "lon": 148.9452, "alt_m": 500.0, "priority": 35, "radius_m": 200.0},
    "space-camp": {"lat": -35.3220, "lon": 148.9465, "alt_m": 502.0, "priority": 30, "radius_m": 220.0},
    "zones": {"lat": -35.3245, "lon": 148.9440, "alt_m": 498.0, "priority": 15, "radius_m": 1200.0},
    "world-tiles": {"lat": -35.3247, "lon": 148.9438, "alt_m": 498.0, "priority": 10, "radius_m": 4000.0},
    "base-tiles": {"lat": -35.3247, "lon": 148.9438, "alt_m": 498.0, "priority": 5, "radius_m": 10000.0},
}


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def collect_manifests(root: Path, catalog: str) -> list[dict]:
    entries: list[dict] = []
    if not root.is_dir():
        return entries
    for mf in sorted(root.rglob("plenum-manifest.json")):
        try:
            data = json.loads(mf.read_text(encoding="utf-8"))
        except Exception as exc:
            entries.append({
                "catalog": catalog,
                "path": mf.as_posix(),
                "error": str(exc),
                "advisory_status": "malformed_manifest",
            })
            continue
        asset_dir = mf.parent
        slug = data.get("asset_id") or asset_dir.name
        hmc_files = sorted(p.name for p in asset_dir.rglob("*.hmc"))
        ten_d_files = sorted(p.name for p in asset_dir.rglob("*.10d"))
        vbc_files = sorted(p.name for p in asset_dir.rglob("*.vbc"))
        vibe_files = sorted(p.name for p in asset_dir.rglob("*.vibe"))
        q42_files = sorted(p.name for p in asset_dir.rglob("*.q42"))
        advisory_gaps: list[str] = []
        if not hmc_files:
            advisory_gaps.append("unsealed_hmc_pending")
        if not vbc_files and data.get("asset_class") in {"fauna", "vehicle", "story_overlay"}:
            advisory_gaps.append("vbc1_bytecode_pending_tier0_fallback")
        entries.append({
            "asset_id": slug,
            "catalog": catalog,
            "asset_class": data.get("asset_class", "prop"),
            "manifest_path": mf.as_posix(),
            "manifest_sha256": sha256_file(mf),
            "hmc_count": len(hmc_files),
            "ten_d_count": len(ten_d_files),
            "vbc_count": len(vbc_files),
            "vibe_count": len(vibe_files),
            "q42_count": len(q42_files),
            "enforcement_mode": "advisory",
            "publishable_as_is": True,
            "human_review_status": "unreviewed_publish_as_is",
            "advisory_gaps": advisory_gaps,
        })
    return entries


def collect_production_zones() -> list[dict]:
    zones: list[dict] = []
    if not PRODUCTION_ROOT.is_dir():
        return zones
    for d in sorted(p for p in PRODUCTION_ROOT.iterdir() if p.is_dir()):
        anchor = ZONE_ANCHORS.get(
            d.name,
            {"lat": -35.3247, "lon": 148.9438, "alt_m": 498.0, "priority": 20, "radius_m": 500.0},
        )
        hmc_files = sorted(p.relative_to(PRODUCTION_ROOT).as_posix() for p in d.rglob("*.hmc"))
        q42_files = sorted(p.relative_to(PRODUCTION_ROOT).as_posix() for p in d.rglob("*.q42"))
        scene_json = (d / "scene.json").is_file()
        zones.append({
            "zone_id": d.name,
            "zone_uri": f"qualia://plenum/zone/{d.name}",
            "relative_dir": f"/production/{d.name}",
            "wgs84_anchor": {
                "lat_deg": anchor["lat"],
                "lon_deg": anchor["lon"],
                "alt_m": anchor["alt_m"],
            },
            "priority_layer": anchor["priority"],
            "stream_radius_m": anchor["radius_m"],
            "edge_skirt_m": 1.5,
            "hmc_bundles": hmc_files,
            "q42_volumes": q42_files,
            "legacy_scene_json_present": scene_json,
            "enforcement_mode": "advisory",
            "publishable_as_is": True,
            "human_review_status": "unreviewed_publish_as_is",
        })
    return zones


def write_n3_index(out_n3: Path, zones: list[dict], assets: list[dict]) -> None:
    lines = [
        "@prefix plenum: <https://ns.webcivics.net/plenum#> .",
        "@prefix geo: <http://www.w3.org/2003/01/geo/wgs84_pos#> .",
        "@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .",
        "",
        "<qualia://plenum/world-index> a plenum:UnifiedWorldIndex ;",
        '    plenum:enforcementMode "advisory" ;',
        '    plenum:humanReviewStatus "unreviewed_publish_as_is" ;',
        f"    plenum:zoneCount {len(zones)} ;",
        f"    plenum:assetCount {len(assets)} .",
        "",
    ]
    for z in zones:
        anc = z["wgs84_anchor"]
        lines.extend([
            f"<{z['zone_uri']}> a plenum:SpatialZone ;",
            f'    plenum:zoneId "{z["zone_id"]}" ;',
            f'    plenum:relativeDir "{z["relative_dir"]}" ;',
            f"    geo:lat {anc['lat_deg']} ;",
            f"    geo:long {anc['lon_deg']} ;",
            f"    geo:alt {anc['alt_m']} ;",
            f"    plenum:priorityLayer {z['priority_layer']} ;",
            f"    plenum:streamRadiusMeters {z['stream_radius_m']} ;",
            f"    plenum:edgeSkirtMeters {z['edge_skirt_m']} .",
            "",
        ])
    out_n3.write_text("\n".join(lines), encoding="utf-8")


def main() -> None:
    eco_assets = collect_manifests(ECO_INTENT_ROOT, "eco-intent")
    poiesis_assets = collect_manifests(POIESIS_ROOT, "poiesis")
    all_assets = eco_assets + poiesis_assets
    zones = collect_production_zones()

    OUT_DIR.mkdir(parents=True, exist_ok=True)
    index_payload = {
        "schema": "webizen.plenum.unified-world-index/v1",
        "generated_at_utc": datetime.now(timezone.utc).isoformat(),
        "enforcement_mode": "advisory",
        "human_review_status": "unreviewed_publish_as_is",
        "summary": {
            "total_zones": len(zones),
            "total_assets": len(all_assets),
            "eco_intent_assets": len(eco_assets),
            "poiesis_assets": len(poiesis_assets),
            "publishable_as_is_assets": sum(1 for a in all_assets if a.get("publishable_as_is")),
        },
        "zones": zones,
        "assets": all_assets,
    }
    out_json = OUT_DIR / "plenum-world-index.json"
    out_n3 = OUT_DIR / "plenum-world-index.n3"
    out_json.write_text(json.dumps(index_payload, indent=2), encoding="utf-8")
    write_n3_index(out_n3, zones, all_assets)
    print(json.dumps(index_payload["summary"], indent=2))


if __name__ == "__main__":
    main()
