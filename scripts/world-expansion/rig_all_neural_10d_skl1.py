#!/usr/bin/env python3
"""
Batch-rig all 148 Neural PBR Holographic .10d v2 models with verified SKL1
skeletons and motor clips, syncing the rigged containers into eco-intent/ and poiesis/.
Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0 / Permissive Commons.
"""
import concurrent.futures
import hashlib
import json
import pathlib
import shutil
import subprocess
import time

SRC_NEURAL = pathlib.Path(r"C:\github\synth\production\colab-neural")
ECO_ROOT = pathlib.Path(r"C:\github\eco-intent")
POI_ROOT = pathlib.Path(r"C:\github\poiesis")
RIGGER_EXE = pathlib.Path(r"C:\github\synth\scripts\world-expansion\rig_neural_10d_skl1.exe")

VEHICLES = {
    "audi-a4-avant-2009-silver",
    "canberra-metro-lrv-tram",
    "peugeot-306-cabriolet-red",
    "subaru-liberty-wagon-1996-white",
    "volvo-xc70-2006-grey",
}

MACROPODS = {
    "dendrolagus-lumholtzi",
    "macropus-giganteus",
    "notamacropus-irma",
    "notamacropus-rufogriseus",
    "osphranter-rufus",
    "setonix-brachyurus",
    "thylogale-thetis",
}

BIRDS_AND_WINGED = {
    # Birds
    "alectura-lathami",
    "alisterus-scapularis",
    "anas-superciliosa",
    "antigone-rubicunda",
    "aquila-audax",
    "cacatua-galerita",
    "cacatua-leadbeateri",
    "callocephalon-fimbriatum",
    "calyptorhynchus-banksii",
    "casuarius-casuarius",
    "ceyx-azureus",
    "chenonetta-jubata",
    "corvus-coronoides",
    "cygnus-atratus",
    "dacelo-novaeguineae",
    "eolophus-roseicapilla",
    "eopsaltria-australis",
    "eudyptula-minor",
    "grallina-cyanoleuca",
    "gymnorhina-tibicen",
    "malurus-cyaneus",
    "melopsittacus-undulatus",
    "menura-novaehollandiae",
    "pandion-cristatus",
    "pelecanus-conspicillatus",
    "platalea-regia",
    "platycercus-elegans",
    "platycercus-eximius",
    "podargus-strigoides",
    "ptilinopus-magnificus",
    "ptilonorhynchus-violaceus",
    "rhipidura-leucophrys",
    "strepera-graculina",
    "threskiornis-molucca",
    "trichoglossus-moluccanus",
    "vanellus-miles",
    "zanda-funerea",
    # Winged bats & flying insects (wing-flap + flight/active/rest clips)
    "agrotis-infusa",
    "amegilla-bombiformis",
    "amegilla-cingulata",
    "anax-papuensis",
    "austrolestes-annulosus",
    "chalinolobus-gouldii",
    "cyclochila-australasiae",
    "danaus-plexippus",
    "diplacodes-bipunctata",
    "endoxyla-cinereus",
    "opodiphthera-eucalypti",
    "ornithoptera-euphorion",
    "papilio-aegeus",
    "papilio-ulysses",
    "psaltoda-plaga",
    "pteropus-conspicillatus",
    "pteropus-poliocephalus",
    "tetragonula-carbonaria",
    "thopha-saccata",
    "vanessa-kershawi",
    "xylocopa-aruana",
}

FLORA = {
    "acacia-dealbata",
    "angophora-costata",
    "araucaria-cunninghamii",
    "archontophoenix-cunninghamiana",
    "brachychiton-populneus",
    "casuarina-cunninghamiana",
    "corymbia-aparrerinja",
    "corymbia-maculata",
    "doryanthes-excelsa",
    "eucalyptus-blakelyi",
    "eucalyptus-diversicolor",
    "eucalyptus-mannifera",
    "eucalyptus-pauciflora",
    "eucalyptus-rossii",
    "eucalyptus-viminalis",
    "ficus-macrophylla",
    "ficus-virens",
    "licuala-ramsayi",
    "melaleuca-quinquenervia",
    "mycena-interrupta",
    "nothofagus-moorei",
    "nuytsia-floribunda",
    "omphalotus-nidiformis",
    "pandanus-tectorius",
    "pterostylis-nutans",
    "rhizophora-stylosa",
    "swainsona-formosa",
    "telopea-speciosissima",
    "wahlenbergia-gloriosa",
}

ARCHETYPE_CLIPS = {
    "bird": ["active", "rest", "play", "flight"],
    "quadruped": ["active", "rest", "play", "walk"],
    "macropod": ["walk", "rest", "active", "bound"],
    "vehicle": ["drive", "idle", "rest"],
    "flora": ["active", "rest", "sway"],
}


def classify(slug: str) -> str:
    if slug in VEHICLES:
        return "vehicle"
    if slug in MACROPODS:
        return "macropod"
    if slug in BIRDS_AND_WINGED:
        return "bird"
    if slug in FLORA:
        return "flora"
    return "quadruped"


def rig_one(entry: tuple[str, pathlib.Path]) -> dict:
    slug, arch_path = entry
    archetype = classify(slug)
    tmp_out = arch_path.with_name("output-archetype.skl1.tmp.10d")
    proc = subprocess.run(
        [str(RIGGER_EXE), archetype, str(arch_path), str(tmp_out)],
        capture_output=True,
        text=True,
        check=False,
    )
    if proc.returncode != 0:
        if tmp_out.exists():
            tmp_out.unlink()
        return {
            "slug": slug,
            "ok": False,
            "archetype": archetype,
            "error": (proc.stderr or proc.stdout).strip(),
        }
    res = json.loads(proc.stdout.strip().splitlines()[-1])
    if not res.get("ok"):
        if tmp_out.exists():
            tmp_out.unlink()
        return {"slug": slug, "ok": False, "archetype": archetype, "error": "readback failed"}

    # Atomically replace the canonical output-archetype.10d
    shutil.move(str(tmp_out), str(arch_path))
    sha256 = hashlib.sha256(arch_path.read_bytes()).hexdigest()

    # Sync to eco-intent or poiesis
    domain = "poiesis" if (POI_ROOT / slug).is_dir() else "eco-intent"
    target_root = POI_ROOT if domain == "poiesis" else ECO_ROOT
    dest_dir = target_root / slug / "neural-10d-v2"
    dest_dir.mkdir(parents=True, exist_ok=True)
    shutil.copy2(arch_path, dest_dir / "output-archetype.10d")

    return {
        "slug": slug,
        "ok": True,
        "domain": domain,
        "archetype": archetype,
        "joints": res["joints"],
        "vertices": res["vertices"],
        "clips": ARCHETYPE_CLIPS[archetype],
        "bytes": res["bytes"],
        "sha256": sha256,
        "path": str(arch_path),
    }


def main():
    t0 = time.time()
    entries = []
    for d in sorted(SRC_NEURAL.iterdir()):
        if not d.is_dir():
            continue
        p1 = d / "10d-v2" / "output-archetype.10d"
        p2 = d / "output-archetype.10d"
        if p1.exists():
            entries.append((d.name, p1))
        elif p2.exists():
            entries.append((d.name, p2))

    print(f"Found {len(entries)} neural .10d v2 models to rig with SKL1...")
    results = []
    with concurrent.futures.ThreadPoolExecutor(max_workers=8) as ex:
        for row in ex.map(rig_one, entries):
            results.append(row)

    ok_rows = [r for r in results if r["ok"]]
    fail_rows = [r for r in results if not r["ok"]]
    counts = {}
    for r in ok_rows:
        counts[r["archetype"]] = counts.get(r["archetype"], 0) + 1

    manifest = {
        "schema": "webizen.skl1-rig-manifest/v1",
        "generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "copyright": "Copyright (c) 2026 Timothy Charles Holborn",
        "license": "CC-BY-NC-ND-4.0",
        "total_models": len(entries),
        "rigged_ok": len(ok_rows),
        "rigged_failed": len(fail_rows),
        "archetype_counts": counts,
        "elapsed_seconds": round(time.time() - t0, 2),
        "models": results,
    }
    out_path = SRC_NEURAL / "skl1-rig-manifest.json"
    out_path.write_text(json.dumps(manifest, indent=2), encoding="utf-8")
    print(f"DONE in {manifest['elapsed_seconds']}s: {len(ok_rows)}/{len(entries)} OK, {len(fail_rows)} failed")
    print("Archetypes:", json.dumps(counts))
    if fail_rows:
        for f in fail_rows:
            print("FAIL:", f)
        raise SystemExit(1)


if __name__ == "__main__":
    main()
