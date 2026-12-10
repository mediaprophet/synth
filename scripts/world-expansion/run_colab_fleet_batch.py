#!/usr/bin/env python3
"""
Webizen AI Synth — High-RAM A100-80GB Colab Ultra Fleet Batch Orchestrator
Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0 / Permissive Commons

Streams all photo-backed organic species (C:/github/eco-intent/*) and vehicles
through the live Hunyuan3D-2.1 Shape + PBR worker on Colab Ultra, downloads
each completed PBR output.glb, converts it to Holographic .10d v2 (HOLO 0x0306
+ PRV1 + CBLD) via `synth.exe convert-3d`, and checkpoints progress after every
model so it is 100% resumable and never loses completed work.
"""
import argparse
import base64
import hashlib
import json
import pathlib
import subprocess
import sys
import time
import urllib.error
import urllib.request

ENDPOINT = "https://classification-trailer-modules-subjects.trycloudflare.com"
TOKEN = "URjRUrY7sqh2a2zEVyjVit3R2Y1zOM4CO8P71UhWsbs"
REFS_ROOT = pathlib.Path(r"C:\github\synth\scripts\world-expansion\references")
ECO_ROOT = pathlib.Path(r"C:\github\eco-intent")
POI_ROOT = pathlib.Path(r"C:\github\poiesis")
OUT_ROOT = pathlib.Path(r"C:\github\synth\production\colab-neural")
STATE_FILE = OUT_ROOT / "fleet_batch_state.json"
SYNTH_EXE = pathlib.Path(r"C:\github\synth\target-prod\debug\synth.exe")

# Priority order: Timothy's requested camping wildlife + personal vehicles first!
PRIORITY_SLUGS = [
    # Already done (will be skipped if output-archetype.10d exists):
    "gymnorhina-tibicen",
    "malurus-cyaneus",
    "canis-lupus-familiaris-border-collie",
    # Wave A: Camping wildlife Timothy specifically requested
    "corvus-coronoides",
    "strepera-graculina",
    "phascolarctos-cinereus",
    "trichosurus-vulpecula",
    "pseudocheirus-peregrinus",
    "tachyglossus-aculeatus",
    "osphranter-rufus",
    # Timothy's 4 personal era vehicles
    "peugeot-306-cabriolet-red",
    "subaru-liberty-wagon-1996-white",
    "volvo-xc70-2006-grey",
    "audi-a4-avant-2009-silver",
    # Iconic Australian birds & camping companions next
    "cacatua-galerita",
    "eolophus-roseicapilla",
    "platycercus-elegans",
    "platycercus-eximius",
    "trichoglossus-moluccanus",
    "ptilonorhynchus-violaceus",
    "cacatua-leadbeateri",
    "dacelo-novaeguineae",
    "alisterus-scapularis",
    "grallina-cyanoleuca",
    "rhipidura-leucophrys",
    "podargus-strigoides",
    "menura-novaehollandiae",
    "dromaius-novaehollandiae",
    "cygnus-atratus",
    "pelecanus-conspicillatus",
    "aquila-audax",
    "vombatus-ursinus",
    "ornithorhynchus-anatinus",
    "macropus-giganteus",
    "wallabia-bicolor",
    "petaurus-breviceps",
    "petauroides-volans",
    "canis-dingo",
]

VEHICLE_HINTS = (
    "peugeot", "subaru", "volvo", "audi", "camper", "caravan", "tram",
    "ferry", "bus", "train", "van", "ute", "landcruiser", "hilux",
)


def api_request(method: str, path: str, payload=None, timeout: int = 120):
    url = f"{ENDPOINT}{path}"
    data = json.dumps(payload).encode("utf-8") if payload is not None else None
    headers = {"Authorization": f"Bearer {TOKEN}"}
    if data is not None:
        headers["Content-Type"] = "application/json"
    last_err = None
    for attempt in range(4):
        try:
            req = urllib.request.Request(url, data=data, headers=headers, method=method)
            with urllib.request.urlopen(req, timeout=timeout) as resp:
                return resp.read()
        except Exception as e:
            last_err = e
            if attempt < 3:
                time.sleep(3 * (attempt + 1))
    raise last_err


def discover_models():
    items = {}
    for d in sorted(REFS_ROOT.iterdir()):
        if not d.is_dir():
            continue
        imgs = [f for f in d.iterdir() if f.suffix.lower() in (".jpg", ".jpeg", ".png", ".webp")]
        if not imgs:
            continue
        # Prefer *-reference.* or buddy-herding-crouch.jpg
        img = imgs[0]
        for f in imgs:
            if "herding-crouch" in f.name or "-reference." in f.name:
                img = f
                break
        slug = "canis-lupus-familiaris-border-collie" if d.name == "buddy" else d.name
        if (ECO_ROOT / slug).is_dir() or slug == "ptilonorhynchus-violaceus":
            domain = "biosphere"
        elif (POI_ROOT / slug).is_dir() and any(h in slug for h in VEHICLE_HINTS) and "wharf" not in slug:
            domain = "poiesis"
        else:
            continue
        items[slug] = {
            "slug": slug,
            "domain": domain,
            "image_path": str(img),
            "ref_dir": str(d),
        }

    ordered = []
    seen = set()
    for s in PRIORITY_SLUGS:
        if s in items and s not in seen:
            ordered.append(items[s])
            seen.add(s)
    for s in sorted(items.keys()):
        if s not in seen:
            ordered.append(items[s])
            seen.add(s)
    return ordered


def load_state():
    if STATE_FILE.exists():
        return json.loads(STATE_FILE.read_text(encoding="utf-8"))
    return {"completed": {}, "failed": {}, "started_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())}


def save_state(state):
    OUT_ROOT.mkdir(parents=True, exist_ok=True)
    STATE_FILE.write_text(json.dumps(state, indent=2), encoding="utf-8")


def convert_glb_to_10d(slug: str, domain: str, glb_path: pathlib.Path, out_dir: pathlib.Path):
    target_dir = out_dir / "10d-v2"
    uri = f"qualia://{'eco-intent' if domain == 'biosphere' else 'poiesis'}/{slug}/neural-3d-v2"
    notice = (
        f"Copyright (c) 2026 Timothy Charles Holborn. Neural 3D PBR synthesis via "
        f"Hunyuan3D-2.1 (Apache-2.0) for {slug}."
    )
    cmd = [
        str(SYNTH_EXE),
        "convert-3d",
        "--source", str(glb_path),
        "--out", str(target_dir),
        "--license", "CC-BY-NC-ND-4.0",
        "--attribution", notice,
        "--creator", "Timothy Charles Holborn",
        "--uri", uri,
        "--quality-profile", "production16",
    ]
    r = subprocess.run(cmd, capture_output=True, text=True, timeout=120)
    return r.returncode == 0, (r.stdout + "\n" + r.stderr)[-600:]


def run_one(item: dict, state: dict):
    slug = item["slug"]
    domain = item["domain"]
    img_path = pathlib.Path(item["image_path"])
    out_dir = OUT_ROOT / slug
    arch_10d = out_dir / "output-archetype.10d"
    arch_10d_v2 = out_dir / "10d-v2" / "output-archetype.10d"
    if arch_10d.exists() or arch_10d_v2.exists():
        print(f"[SKIP] {slug} already converted to 10D v2", flush=True)
        state["completed"][slug] = state["completed"].get(slug, {"status": "already_present"})
        return True

    # Resize oversized reference photos (>1024px) to prevent BRIA-RMBG/Colab RAM spikes
    try:
        from PIL import Image
        import io
        im = Image.open(img_path).convert("RGB")
        if max(im.size) > 1024:
            im.thumbnail((1024, 1024), Image.Resampling.LANCZOS)
        buf = io.BytesIO()
        im.save(buf, format="JPEG", quality=92)
        raw_img = buf.getvalue()
        ext = ".jpg"
    except Exception:
        raw_img = img_path.read_bytes()
        ext = img_path.suffix.lower() or ".jpg"
    b64_img = base64.b64encode(raw_img).decode("ascii")
    job_id = f"fleet-{int(time.time())}-{hashlib.sha1(slug.encode()).hexdigest()[:8]}"
    req = {
        "schema": "synth.colab-job-request/v1",
        "job_id": job_id,
        "routine": "hunyuan3d_shape_and_pbr",
        "hardware_profile": "profile_a_nvidia_gpu_cuda_vulkan",
        "params": {
            "mode": "shape_and_pbr",
            "seed": 42,
            "texture_size": 2048,
            "decimation_target": 120000,
        },
        "inputs": [
            {
                "role": "reference_image",
                "filename": f"input_00{ext}",
                "sha256": hashlib.sha256(raw_img).hexdigest(),
                "bytes": len(raw_img),
                "base64_payload": b64_img,
            }
        ],
    }

    t0 = time.time()
    print(f"[SUBMIT] {slug} ({domain}) -> {job_id} ({len(raw_img)//1024} KiB ref)", flush=True)
    resp = json.loads(api_request("POST", "/jobs", req, timeout=60).decode("utf-8"))
    if resp.get("status") not in ("running", "completed", "queued"):
        raise RuntimeError(f"Unexpected submit status: {resp}")

    # Poll until completed/failed (up to 6 minutes per model)
    receipt = resp
    for _ in range(120):
        if receipt.get("status") in ("completed", "failed"):
            break
        time.sleep(3)
        receipt = json.loads(api_request("GET", f"/jobs/{job_id}", timeout=30).decode("utf-8"))

    if receipt.get("status") != "completed":
        raise RuntimeError(f"Job failed: {receipt.get('error') or receipt}")

    out_dir.mkdir(parents=True, exist_ok=True)
    glb_bytes = api_request("GET", f"/jobs/{job_id}/artifacts/output.glb", timeout=120)
    glb_path = out_dir / "output.glb"
    glb_path.write_bytes(glb_bytes)

    # Also download preview_pbr.png if the Colab worker produced one
    try:
        prev_bytes = api_request("GET", f"/jobs/{job_id}/artifacts/preview_pbr.png", timeout=30)
        (out_dir / "preview_pbr.png").write_bytes(prev_bytes)
    except Exception:
        pass

    ok_10d, log_10d = convert_glb_to_10d(slug, domain, glb_path, out_dir)
    dt = time.time() - t0
    rec = {
        "job_id": job_id,
        "slug": slug,
        "domain": domain,
        "glb_bytes": len(glb_bytes),
        "glb_sha256": hashlib.sha256(glb_bytes).hexdigest(),
        "converted_10d": ok_10d,
        "elapsed_s": round(dt, 1),
        "completed_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
    }
    if not ok_10d:
        rec["convert_10d_log"] = log_10d
    state["completed"][slug] = rec
    state["failed"].pop(slug, None)
    save_state(state)
    print(
        f"[DONE] {slug} in {dt:.1f}s | GLB={len(glb_bytes)//1024} KiB | 10D_v2={'OK' if ok_10d else 'WARN'}",
        flush=True,
    )
    return True


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--limit", type=int, default=0, help="Max models to process in this run (0 = all)")
    ap.add_argument("--only", nargs="*", help="Only process specific slugs")
    args = ap.parse_args()

    models = discover_models()
    if args.only:
        only_set = set(args.only)
        models = [m for m in models if m["slug"] in only_set]

    state = load_state()
    print(f"Discovered {len(models)} photo-backed models (already completed: {len(state['completed'])})", flush=True)

    done_this_run = 0
    for idx, item in enumerate(models, 1):
        if args.limit and done_this_run >= args.limit:
            break
        slug = item["slug"]
        try:
            was_present = (OUT_ROOT / slug / "output-archetype.10d").exists() or (OUT_ROOT / slug / "10d-v2" / "output-archetype.10d").exists()
            run_one(item, state)
            if not was_present:
                done_this_run += 1
        except Exception as e:
            print(f"[FAIL] {slug}: {e}", flush=True)
            state["failed"][slug] = {"error": str(e), "at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())}
            save_state(state)
            # Quick health check; if tunnel died, stop cleanly
            try:
                api_request("GET", "/health", timeout=15)
            except Exception as he:
                print(f"[ABORT] Colab endpoint unreachable: {he}", flush=True)
                sys.exit(2)

    print(f"Batch run finished! Completed total: {len(state['completed'])}, Failed: {len(state['failed'])}", flush=True)


if __name__ == "__main__":
    main()
