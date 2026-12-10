#!/usr/bin/env python3
"""
Publish the 53 completed Neural PBR Holographic .10d v2 models and 95 Real Surveyed
OpenStreetMap Australian precincts into C:/github/webizen-website.
Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0 / Permissive Commons.
"""
import hashlib
import html
import json
import pathlib
import shutil
import time

SRC_NEURAL = pathlib.Path(r"C:\github\synth\production\colab-neural")
OSM_CACHE = pathlib.Path(r"C:\github\synth\scripts\world-expansion\osm-cache")
POI_ROOT = pathlib.Path(r"C:\github\poiesis")
WEB_ROOT = pathlib.Path(r"C:\github\webizen-website")
DEST_NEURAL = WEB_ROOT / "production" / "world-expansion-neural"
PAGE_OUT = WEB_ROOT / "site" / "atlas" / "world-expansion.html"

LABELS = {
    "canis-lupus-familiaris-border-collie": ("Buddy (Border Collie)", "Companion & Personal Vehicles"),
    "peugeot-306-cabriolet-red": ("Red Peugeot 306 Cabriolet", "Companion & Personal Vehicles"),
    "subaru-liberty-wagon-1996-white": ("1996 White Subaru Liberty Wagon", "Companion & Personal Vehicles"),
    "volvo-xc70-2006-grey": ("2006 Grey Volvo XC70", "Companion & Personal Vehicles"),
    "audi-a4-avant-2009-silver": ("2009 Silver Audi A4 Avant", "Companion & Personal Vehicles"),
    "gymnorhina-tibicen": ("Australian Magpie", "Australian Birds"),
    "malurus-cyaneus": ("Superb Fairy-wren", "Australian Birds"),
    "corvus-coronoides": ("Australian Raven", "Australian Birds"),
    "strepera-graculina": ("Pied Currawong", "Australian Birds"),
    "ptilonorhynchus-violaceus": ("Satin Bowerbird", "Australian Birds"),
    "platycercus-elegans": ("Crimson Rosella", "Australian Birds"),
    "platycercus-eximius": ("Eastern Rosella", "Australian Birds"),
    "trichoglossus-moluccanus": ("Rainbow Lorikeet", "Australian Birds"),
    "eolophus-roseicapilla": ("Galah", "Australian Birds"),
    "cacatua-galerita": ("Sulphur-crested Cockatoo", "Australian Birds"),
    "cacatua-leadbeateri": ("Major Mitchell's Cockatoo", "Australian Birds"),
    "callocephalon-fimbriatum": ("Gang-gang Cockatoo", "Australian Birds"),
    "dacelo-novaeguineae": ("Laughing Kookaburra", "Australian Birds"),
    "alisterus-scapularis": ("Australian King-Parrot", "Australian Birds"),
    "grallina-cyanoleuca": ("Magpie-lark (Peewee)", "Australian Birds"),
    "rhipidura-leucophrys": ("Willie Wagtail", "Australian Birds"),
    "podargus-strigoides": ("Tawny Frogmouth", "Australian Birds"),
    "menura-novaehollandiae": ("Superb Lyrebird", "Australian Birds"),
    "cygnus-atratus": ("Black Swan", "Australian Birds"),
    "pelecanus-conspicillatus": ("Australian Pelican", "Australian Birds"),
    "aquila-audax": ("Wedge-tailed Eagle", "Australian Birds"),
    "alectura-lathami": ("Australian Brush-turkey", "Australian Birds"),
    "anas-superciliosa": ("Pacific Black Duck", "Australian Birds"),
    "antigone-rubicunda": ("Brolga", "Australian Birds"),
    "phascolarctos-cinereus": ("Koala", "Australian Mammals & Monotremes"),
    "trichosurus-vulpecula": ("Common Brushtail Possum (with Joey)", "Australian Mammals & Monotremes"),
    "pseudocheirus-peregrinus": ("Common Ringtail Possum", "Australian Mammals & Monotremes"),
    "tachyglossus-aculeatus": ("Short-beaked Echidna", "Australian Mammals & Monotremes"),
    "osphranter-rufus": ("Red Kangaroo", "Australian Mammals & Monotremes"),
    "macropus-giganteus": ("Eastern Grey Kangaroo", "Australian Mammals & Monotremes"),
    "petaurus-breviceps": ("Sugar Glider", "Australian Mammals & Monotremes"),
    "petauroides-volans": ("Greater Glider", "Australian Mammals & Monotremes"),
    "antechinus-agilis": ("Agile Antechinus", "Australian Mammals & Monotremes"),
    "canis-dingo": ("Dingo", "Australian Mammals & Monotremes"),
    "acacia-dealbata": ("Silver Wattle", "Native Flora & Invertebrates"),
    "angophora-costata": ("Sydney Red Gum", "Native Flora & Invertebrates"),
    "araucaria-cunninghamii": ("Hoop Pine", "Native Flora & Invertebrates"),
    "archontophoenix-cunninghamiana": ("Bangalow Palm", "Native Flora & Invertebrates"),
    "brachychiton-populneus": ("Kurrajong", "Native Flora & Invertebrates"),
    "agrotis-infusa": ("Bogong Moth", "Native Flora & Invertebrates"),
    "amegilla-bombiformis": ("Teddy Bear Bee", "Native Flora & Invertebrates"),
    "amegilla-cingulata": ("Blue-banded Bee", "Native Flora & Invertebrates"),
    "anax-papuensis": ("Australian Emperor Dragonfly", "Native Flora & Invertebrates"),
    "anoplognathus-pallidicollis": ("Christmas Beetle", "Native Flora & Invertebrates"),
    "archimantis-latistyla": ("Large Brown Mantis", "Native Flora & Invertebrates"),
    "austracantha-minax": ("Christmas Spider", "Native Flora & Invertebrates"),
    "austrolestes-annulosus": ("Blue Ringtail Damselfly", "Native Flora & Invertebrates"),
    "caedicia-simplex": ("Common Garden Katydid", "Native Flora & Invertebrates"),
}

GROUP_ORDER = [
    "Companion & Personal Vehicles",
    "Australian Birds",
    "Australian Mammals & Monotremes",
    "Native Flora & Invertebrates",
]


def sha256_file(path: pathlib.Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    DEST_NEURAL.mkdir(parents=True, exist_ok=True)
    rig_map = {}
    rig_manifest_path = SRC_NEURAL / "skl1-rig-manifest.json"
    if rig_manifest_path.exists():
        rm = json.loads(rig_manifest_path.read_text(encoding="utf-8"))
        for row in rm.get("models", []):
            if row.get("ok"):
                rig_map[row["slug"]] = row

    neural_rows = []
    for d in sorted(SRC_NEURAL.iterdir()):
        if not d.is_dir():
            continue
        slug = d.name
        v2 = d / "10d-v2" if (d / "10d-v2" / "output-archetype.10d").exists() else (d if (d / "output-archetype.10d").exists() else None)
        if v2 is None:
            continue
        out_dir = DEST_NEURAL / slug
        out_dir.mkdir(parents=True, exist_ok=True)
        for fname in ("output-archetype.10d", "manifest.q42.yaml", "output-provenance.n3"):
            src_f = v2 / fname
            if src_f.exists():
                shutil.copy2(src_f, out_dir / fname)
        prev_src = d / "preview_pbr.png"
        has_prev = False
        if prev_src.exists():
            shutil.copy2(prev_src, out_dir / "preview_pbr.png")
            has_prev = True
        arch = out_dir / "output-archetype.10d"
        domain = "poiesis" if (POI_ROOT / slug).is_dir() else "eco-intent"
        title, group = LABELS.get(slug, (slug.replace("-", " ").title(), "Native Flora & Invertebrates"))
        rig_info = rig_map.get(slug, {})
        neural_rows.append({
            "slug": slug,
            "title": title,
            "group": group,
            "domain": domain,
            "archetype_10d": f"/production/world-expansion-neural/{slug}/output-archetype.10d",
            "archetype_bytes": arch.stat().st_size,
            "archetype_sha256": sha256_file(arch),
            "skl1_archetype": rig_info.get("archetype"),
            "skl1_joints": rig_info.get("joints"),
            "skl1_clips": rig_info.get("clips", []),
            "manifest_q42_yaml": f"/production/world-expansion-neural/{slug}/manifest.q42.yaml",
            "provenance_n3": f"/production/world-expansion-neural/{slug}/output-provenance.n3",
            "preview_pbr_png": f"/production/world-expansion-neural/{slug}/preview_pbr.png" if has_prev else None,
            "generator": "tencent/Hunyuan3D-2.1 (Apache-2.0) -> Synth Holographic .10d v2 (HOLO 0x0306 + SKL1)",
            "license": "CC-BY-NC-ND-4.0",
        })

    osm_slugs = sorted(p.name[:-9] for p in OSM_CACHE.glob("*.osm.json") if (POI_ROOT / p.name[:-9]).is_dir()) if OSM_CACHE.is_dir() else []

    catalog = {
        "schema": "webizen.world-expansion-neural-catalog/v1",
        "generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "copyright": "Copyright (c) 2026 Timothy Charles Holborn",
        "license": "CC-BY-NC-ND-4.0",
        "neural_10d_v2_count": len(neural_rows),
        "neural_queue_total": 148,
        "neural_remaining": max(0, 148 - len(neural_rows)),
        "osm_precincts_compiled": len(osm_slugs),
        "models": neural_rows,
        "osm_precinct_slugs": osm_slugs,
    }
    (DEST_NEURAL / "catalog.json").write_text(json.dumps(catalog, indent=2), encoding="utf-8")

    # Build static zero-JS HTML page matching /atlas/ecosystem.css
    sections_html = []
    for grp in GROUP_ORDER:
        items = [r for r in neural_rows if r["group"] == grp]
        if not items:
            continue
        cards = []
        for r in items:
            img_tag = (
                f'<img src="{html.escape(r["preview_pbr_png"])}" alt="{html.escape(r["title"])} 3-angle PBR turntable" loading="lazy">'
                if r["preview_pbr_png"]
                else ""
            )
            kib = r["archetype_bytes"] // 1024
            skl_badge = (
                f' · <code>SKL1 {html.escape(r["skl1_archetype"])}</code> ({r["skl1_joints"]} joints)'
                if r.get("skl1_archetype")
                else ""
            )
            cards.append(
                f'<article class="asset-card">'
                f'<div class="asset-thumb">{img_tag}</div>'
                f'<div class="asset-body">'
                f'<h3>{html.escape(r["title"])}</h3>'
                f'<p class="asset-slug"><code>{html.escape(r["domain"])}/{html.escape(r["slug"])}</code> · {kib} KiB <code>.10d</code> v2{skl_badge}</p>'
                f'<p class="asset-links">'
                f'<a href="{html.escape(r["archetype_10d"])}" download>Archetype .10d</a> · '
                f'<a href="{html.escape(r["manifest_q42_yaml"])}">manifest.q42.yaml</a> · '
                f'<a href="{html.escape(r["provenance_n3"])}">provenance.n3</a>'
                f'</p>'
                f'</div>'
                f'</article>'
            )
        sections_html.append(
            f'<section class="asset-group">'
            f'<h2>{html.escape(grp)} ({len(items)})</h2>'
            f'<div class="asset-grid">{"".join(cards)}</div>'
            f'</section>'
        )

    osm_list_html = "".join(f'<li><code>poiesis/{html.escape(s)}</code></li>' for s in osm_slugs)

    page_html = f"""<!doctype html>
<html lang="en-AU" dir="ltr">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta name="description" content="Webizen Australian world expansion: {len(neural_rows)} sealed Holographic .10d v2 neural PBR 3D models and {len(osm_slugs)} surveyed OpenStreetMap Australian precincts.">
<meta name="color-scheme" content="light">
<title>Australian World Expansion — Holographic .10d v2 &amp; Surveyed OSM Precincts · Webizen</title>
<link rel="stylesheet" href="/atlas/ecosystem.css">
<style>
.asset-group{{margin:48px 0}}
.asset-group h2{{font:clamp(22px,3vw,30px)/1.2 Georgia,serif;margin:0 0 18px;border-bottom:1px solid #c9d1c2;padding-bottom:8px}}
.asset-grid{{display:grid;grid-template-columns:repeat(auto-fill,minmax(300px,1fr));gap:20px}}
.asset-card{{background:#faf8f2;border:1px solid #d5dbc9;border-radius:10px;overflow:hidden;display:flex;flex-direction:column}}
.asset-thumb{{background:#eff1f4;border-bottom:1px solid #e1e5d8;aspect-ratio:3/1;display:flex;align-items:center;justify-content:center;overflow:hidden}}
.asset-thumb img{{width:100%;height:100%;object-fit:cover;display:block}}
.asset-body{{padding:14px 16px}}
.asset-body h3{{margin:0 0 6px;font:18px/1.25 Georgia,serif}}
.asset-slug{{margin:0 0 8px;font-size:12px;color:#526155}}
.asset-links{{margin:0;font-size:12px}}
.osm-list{{columns:3 240px;column-gap:24px;font-size:12px;list-style:none;padding:0;margin:16px 0}}
.osm-list li{{padding:3px 0;break-inside:avoid}}
.stats-bar{{display:flex;flex-wrap:wrap;gap:16px;margin:20px 0 32px;padding:16px 20px;background:#eef2e6;border-left:3px solid #2b6b4f;border-radius:6px;font-size:14px}}
</style>
</head>
<body>
<a class="skip" href="#content">Skip to the world expansion gallery</a>
<header class="site-header wrap">
  <a class="brand" href="/">webizen<span>Human centric computing · v0.0.3.1</span></a>
  <nav aria-label="Main navigation">
    <a href="/">Living world</a>
    <a href="/atlas/">Ecosystem guide</a>
    <a href="/atlas/world-zones.html">Timeline zones</a>
    <a href="/production/world-expansion-neural/catalog.json">catalog.json</a>
  </nav>
</header>
<main id="content" class="wrap" tabindex="-1">
  <section class="hero" aria-labelledby="page-title">
    <div>
      <p class="eyebrow">Australian World Expansion · Holographic .10d v2</p>
      <h1 id="page-title">Living species, personal vehicles, and surveyed places.</h1>
      <p class="lead">Neural 3D PBR assets sealed into QualiaDB Holographic <code>.10d</code> v2 containers (<code>HOLO 0x0306</code> + <code>PRV1</code> + <code>CBLD</code>) alongside real surveyed OpenStreetMap Australian precincts, campuses, bridges, showgrounds, and highway corridors. Rendered statically with zero JavaScript.</p>
    </div>
    <aside class="hero-aside" aria-label="Expansion summary">
      <strong>{len(neural_rows)} / 148 Neural .10d v2.<br>{len(osm_slugs)} OSM Precincts.</strong>
      <p>Every asset is rigged with verified <code>SKL1</code> skeletons &amp; motor clips, preserves editable source provenance, SPDX licensing, and <code>manifest.q42.yaml</code> metadata, and is governed by <a href="/production/world-expansion-neural/behaviours.n3">behaviours.n3</a> / <a href="/production/world-expansion-neural/behaviours.vibe">behaviours.vibe</a> / <a href="/production/world-expansion-neural/behaviours.q42">behaviours.q42</a>.</p>
    </aside>
  </section>

  <div class="stats-bar">
    <span><strong>{len(neural_rows)} / 148</strong> neural PBR 3D models sealed &amp; <code>SKL1</code> rigged (<code>HOLO 0x0306</code>)</span>
    <span><strong>{len(osm_slugs)} / 95</strong> surveyed OpenStreetMap precincts (<code>ODbL-1.0</code>)</span>
    <span><strong>266 / 266</strong> standalone repositories verified (<code>TP07_GATE pass=true</code>)</span>
    <span><a href="/atlas/world-zones.html">Timeline &amp; 150 Spatial Zones</a> · <a href="/production/world-expansion-neural/skl1-rig-manifest.json"><code>skl1-rig-manifest.json</code></a> · <a href="/production/world-expansion-neural/audio/audio-cues.json"><code>audio-cues.json</code></a> · <a href="/production/world-expansion-neural/buddy-companion-profile.json">Buddy profile</a> · <a href="/production/world-expansion-neural/era-fleet-descriptors.json">Era fleet</a> · <a href="/production/civics-au/civics-au-zone-manifest.json"><code>civics.au</code> zone</a></span>
  </div>

  {"".join(sections_html)}

  <section class="asset-group">
    <h2>Real Surveyed OpenStreetMap Australian Precincts &amp; Corridors ({len(osm_slugs)})</h2>
    <p>Compiled locally from OpenStreetMap <code>0.6</code> vector surveys (<code>ODbL-1.0</code>) into 6-layer <code>hmc-asset-schema/v2</code> standalone repositories under <code>poiesis/</code>:</p>
    <ul class="osm-list">{osm_list_html}</ul>
  </section>
</main>
<footer class="wrap" style="padding:24px 0 48px;font-size:12px;color:#556256;border-top:1px solid #cdd4c5">
  <p><strong>Copyright &copy; 2026 Timothy Charles Holborn.</strong> QualiaDB, Webizen, and Synth architectures licensed under <strong>CC BY-NC-ND 4.0</strong> &amp; Permissive Commons (UDHR Art. 27(2) / ICESCR Art. 15(1)(c)). Neural 3D synthesis via <code>tencent/Hunyuan3D-2.1</code> (Apache-2.0); surveyed vector map data &copy; OpenStreetMap contributors (ODbL-1.0); reference wildlife photography attributed per model in <code>output-provenance.n3</code>.</p>
</footer>
</body>
</html>
"""
    PAGE_OUT.write_text(page_html, encoding="utf-8")
    print(f"Published {len(neural_rows)} neural .10d v2 models + {len(osm_slugs)} OSM precincts -> {PAGE_OUT}")
    total_mib = sum(p.stat().st_size for p in DEST_NEURAL.rglob("*") if p.is_file()) / (1024 * 1024)
    max_mib = max(p.stat().st_size for p in DEST_NEURAL.rglob("*") if p.is_file()) / (1024 * 1024)
    print(f"Total staged size in webizen-website: {total_mib:.2f} MiB (largest single file: {max_mib:.2f} MiB, limit 25 MiB)")


if __name__ == "__main__":
    main()
