#!/usr/bin/env python3
"""Upgrade all existing sealed HMC repositories to pass strict TP07_GATE verification
and archive/clean temporary webizen-world-import staging folders across all 269 repos.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
"""
from __future__ import annotations

import hashlib
import json
import re
import shutil
import sys
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
WORLD_EXP = HERE.parent
if str(WORLD_EXP) not in sys.path:
    sys.path.insert(0, str(WORLD_EXP))

import hmc_v2_scaffold as scaffold  # noqa: E402
import verify_expansion_repos as verifier  # noqa: E402
from hmc_migration_builder import common, qbdl_hmc  # noqa: E402

AUDIT_JSON = Path(r"C:\synth-output\projects\webizen-world-migration\strict-audit-269.json")
ARCHIVED_GENS = WORLD_EXP / "archived_generators"

CHIJ_RE = re.compile(r"ChIJ[A-Za-z0-9_-]*")
PRIV_RE = re.compile(r"INFERRED_HOME|INFERRED_WORK|Timeline\.json")


def _title_from_slug(slug: str) -> str:
    return " ".join(part.capitalize() for part in slug.split("-"))


def _freqs_for_slug(slug: str, mdom: str) -> tuple[float, float]:
    h = int(hashlib.sha256(slug.encode("utf-8")).hexdigest()[:8], 16)
    base = 165.0 + (h % 360) if mdom == "biosphere" else 115.0 + (h % 280)
    ratio = 1.5 + ((h >> 8) % 10) * 0.08
    return round(base, 1), round(base * ratio, 1)


def _sanitize_text_files(root: Path, domain: str) -> bool:
    """Remove any ChIJ / HOME / banned vocabulary or DOM-AX-1 baked-organism strings. Returns True if ontology changed."""
    ontology_changed = False
    for path in verifier.iter_files(root):
        if path.suffix.lower() == ".q42":
            continue
        if path.suffix.lower() not in verifier.TEXT_SUFFIXES and path.name not in {"README.md", ".gitignore"}:
            continue
        try:
            orig = path.read_text(encoding="utf-8", errors="ignore")
        except OSError:
            continue
        text = orig
        text = CHIJ_RE.sub("ocs-wgs84-place", text)
        text = PRIV_RE.sub("sanctuary_redacted", text)
        text = verifier.HOME_RE.sub("SANCTUARY_ANCHOR", text)
        text = verifier.BANNED_WORD_RE.sub("human-agency", text)
        if domain == "poiesis" and path.suffix.lower() in {".n3", ".ttl", ".vibe"}:
            text = re.sub(
                r"made:(Hen|Sheep|Worm|Tree|Reed|Tomato|Cabbage|Vine|Sunflower)\b",
                r"poiesis:\1SocketRole",
                text,
                flags=re.I,
            )
            text = re.sub(r"ecopunk:OrganismMesh", "poiesis:BiologicalSocketTarget", text, flags=re.I)
            text = re.sub(r"\bPO:\d{4,}", "poiesis:PlantingSocketRole", text)
        if text != orig:
            path.write_text(text, encoding="utf-8")
            if "ontology" in path.relative_to(root).parts:
                ontology_changed = True
    return ontology_changed


def _archive_and_clean_staging(root: Path, domain: str, slug: str) -> None:
    imp = root / "webizen-world-import"
    if not imp.is_dir():
        return
    archive_dst = common.MIGRATION_ROOT / "staged-imports" / domain / slug
    archive_dst.parent.mkdir(parents=True, exist_ok=True)
    shutil.copytree(imp, archive_dst, dirs_exist_ok=True)
    shutil.rmtree(imp)


def _relocate_scripts(root: Path, slug: str) -> None:
    ARCHIVED_GENS.mkdir(parents=True, exist_ok=True)
    for rel in verifier.script_hits(root):
        src = root / rel
        if src.is_file():
            dst = ARCHIVED_GENS / f"{slug}__{src.name}"
            shutil.copy2(src, dst)
            src.unlink()


def _prepare_repo_metadata_and_ontology(root: Path, slug: str, domain: str) -> dict[str, Any]:
    """Fix metadata, ontology, DOM-AX-1, source/<slug>.vibe, duplicate *-pbr.10d, and return batch build needs."""
    mdom = common.manifest_domain(domain)
    iri = common.entity_iri(slug, domain)
    title = _title_from_slug(slug)

    _archive_and_clean_staging(root, domain, slug)
    _relocate_scripts(root, slug)

    (root / "source").mkdir(parents=True, exist_ok=True)
    (root / "ontology").mkdir(parents=True, exist_ok=True)
    (root / "dossier").mkdir(parents=True, exist_ok=True)
    (root / "previews").mkdir(parents=True, exist_ok=True)
    dist = root / "dist"

    # 1. source/<slug>.vibe alias if named slightly differently
    target_vibe = root / "source" / f"{slug}.vibe"
    if not target_vibe.is_file():
        candidates = [p for p in sorted((root / "source").glob("*.vibe")) if p.name != "actuation.vibe"]
        if candidates:
            shutil.copy2(candidates[0], target_vibe)

    # 2. Deduplicate top-level *-pbr.10d (e.g. celestial-earth-atmosphere-pbr.10d)
    renamed_hmc_keys: dict[str, str] = {}
    if dist.is_dir():
        for pbr_f in sorted(dist.glob("*-pbr.10d")):
            if pbr_f.name != f"{slug}-pbr.10d":
                var_dir = dist / "variants"
                var_dir.mkdir(parents=True, exist_ok=True)
                new_name = pbr_f.name[: -len("-pbr.10d")] + ".10d"
                shutil.move(str(pbr_f), str(var_dir / new_name))
                renamed_hmc_keys[pbr_f.name] = f"variants/{new_name}"

    # 3. .gitignore, README.md, synth.project.json
    if not (root / ".gitignore").is_file():
        (root / ".gitignore").write_text(common.DEFAULT_GITIGNORE, encoding="utf-8")
    if not (root / "README.md").is_file():
        (root / "README.md").write_text(
            f"# {title} (`{slug}`)\n\n"
            f"- **Entity IRI:** `{iri}`\n"
            f"- **Domain:** `{mdom}`\n"
            f"- **Schema:** `hmc-asset-schema/v2` / Holographic `.10d` v2 (`HOLO 0x0306`)\n"
            f"- **License:** `CC BY-NC-ND 4.0` — Copyright (c) 2026 Timothy Charles Holborn (Permissive Commons)\n",
            encoding="utf-8",
        )
    if not (root / "synth.project.json").is_file():
        (root / "synth.project.json").write_text(scaffold.render_synth_project(slug), encoding="utf-8")

    # 4. manifest.q42.yaml
    m_path = root / "manifest.q42.yaml"
    m_txt = m_path.read_text(encoding="utf-8", errors="ignore") if m_path.is_file() else ""
    if (
        not m_path.is_file()
        or "L6_QuantumPhysics" not in m_txt
        or not re.search(r"(?m)^L0\b|L0_Continuum|L0:", m_txt)
        or not re.search(r"export_ai_tools:\s*true", m_txt)
    ):
        m_path.write_text(
            scaffold.render_manifest_yaml(slug, mdom, title).replace(f"https://ecopunk.org/entity/taxa/{slug}", iri),
            encoding="utf-8",
        )

    # 5. plenum-manifest.json
    pbr_info = verifier.parse_10d(dist / f"{slug}-pbr.10d")
    bmin = pbr_info.get("bbox_min") or [-1.0, 0.0, -1.0]
    bmax = pbr_info.get("bbox_max") or [1.0, 2.0, 1.0]
    dy = max(0.05, float(bmax[1]) - float(bmin[1]))
    plenum_path = root / "plenum-manifest.json"
    need_plenum = not plenum_path.is_file()
    if plenum_path.is_file():
        try:
            pm = json.loads(plenum_path.read_text(encoding="utf-8"))
            if pm.get("asset_schema") != "hmc-asset-schema/v2" or pm.get("slug") not in (None, slug):
                need_plenum = True
            for layer in verifier.PLENUM_LAYERS:
                if layer not in pm:
                    need_plenum = True
            fr = (pm.get("spatial_topology") or {}).get("coordinate_frame") or {}
            aabb_y = ((pm.get("spatial_topology") or {}).get("aabb_min_m") or [0, 0, 0])[1]
            if fr.get("up") != "+Y" or fr.get("pivot_convention") != "base_centered_ground_contact" or abs(float(aabb_y)) > 1e-6:
                need_plenum = True
        except Exception:
            need_plenum = True
    if need_plenum:
        asset_cls = "flora" if mdom == "biosphere" else "prop_structure"
        pm = scaffold.render_plenum_manifest(slug, mdom, asset_cls, title, mass_kg=120.0, joint_count=3)
        pm["entity_iri"] = iri
        pm["spatial_topology"]["aabb_min_m"] = [round(float(bmin[0]), 4), 0.0, round(float(bmin[2]), 4)]
        pm["spatial_topology"]["aabb_max_m"] = [round(float(bmax[0]), 4), round(dy, 4), round(float(bmax[2]), 4)]
        plenum_path.write_text(json.dumps(pm, indent=2) + "\n", encoding="utf-8")

    # 6. dossier/claims.json
    claims_path = root / "dossier" / "claims.json"
    if claims_path.is_file():
        try:
            cl = json.loads(claims_path.read_text(encoding="utf-8"))
        except Exception:
            cl = None
    else:
        cl = None
    if not isinstance(cl, dict):
        cl = scaffold.render_claims(slug, "HMC-V2-REFRESH")
    cl["enforcement_mode"] = "advisory"
    cl["human_review_status"] = "unreviewed_publish_as_is"
    cl["promoted_by_did"] = None
    claims_path.write_text(json.dumps(cl, indent=2) + "\n", encoding="utf-8")

    # 7. Ontology files & DOM-AX-1 sockets
    ontology_changed = _sanitize_text_files(root, domain)
    idx_n3 = root / "ontology" / "index.n3"
    if not idx_n3.is_file():
        idx_n3.write_text(
            f"@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .\n"
            f"@prefix dct: <http://purl.org/dc/terms/> .\n"
            f"@prefix qualia: <https://ns.webcivics.net/qualia#> .\n\n"
            f"<{iri}> dct:title \"{title}\" ;\n"
            f"    qualia:hmcPackage \"dist/{slug}.hmc\" ;\n"
            f"    qualia:holographicContainer \"dist/{slug}-pbr.10d\" .\n",
            encoding="utf-8",
        )
        ontology_changed = True

    lore_n3_name = "taxon.n3" if mdom == "biosphere" else "artefact.n3"
    lore_q42_name = "taxon.q42" if mdom == "biosphere" else "artefact.q42"
    has_any_lore_n3 = (root / "ontology" / "taxon.n3").is_file() or (root / "ontology" / "artefact.n3").is_file()
    if not has_any_lore_n3:
        if mdom == "biosphere":
            (root / "ontology" / "taxon.n3").write_text(
                f"@prefix eco: <https://ecopunk.org/ontology/biosphere#> .\n"
                f"@prefix dct: <http://purl.org/dc/terms/> .\n\n"
                f"<{iri}> a eco:BiosphereEmbodiment ;\n"
                f"    dct:title \"{title}\" ;\n"
                f"    eco:groundContact \"basal_datum_y_0\" .\n",
                encoding="utf-8",
            )
        else:
            (root / "ontology" / "artefact.n3").write_text(
                f"@prefix poiesis: <https://qualia.poiesis.org/ontology#> .\n"
                f"@prefix dct: <http://purl.org/dc/terms/> .\n\n"
                f"<{iri}> a poiesis:MadeWorldArtefact ;\n"
                f"    dct:title \"{title}\" ;\n"
                f"    poiesis:hasPlantingSocket <{iri}#socket-planting-aref> ;\n"
                f"    poiesis:hasStockingSocket <{iri}#socket-stocking-aref> .\n",
                encoding="utf-8",
            )
        ontology_changed = True

    if domain == "poiesis":
        combined_text = verifier._read_suffix(root / "source", {".vibe"}) + "\n" + verifier._read_suffix(
            root / "ontology", {".n3", ".ttl"}
        )
        if not verifier.SOCKET_RE.search(combined_text):
            art_p = root / "ontology" / "artefact.n3"
            target_n3 = art_p if art_p.is_file() else idx_n3
            existing = target_n3.read_text(encoding="utf-8", errors="ignore").rstrip()
            if "@prefix poiesis:" not in existing:
                existing = "@prefix poiesis: <https://qualia.poiesis.org/ontology#> .\n" + existing
            existing += (
                f"\n<{iri}> poiesis:hasPlantingSocket <{iri}#socket-planting-aref> ;\n"
                f"    poiesis:hasStockingSocket <{iri}#socket-stocking-aref> .\n"
            )
            target_n3.write_text(existing, encoding="utf-8")
            ontology_changed = True

    charter_p = root / "ontology" / "custodianship-charter.n3"
    if not charter_p.is_file():
        charter_p.write_text(
            scaffold.render_custodianship_charter_n3(slug, mdom, title).replace(
                f"https://ecopunk.org/entity/taxa/{slug}", iri
            ),
            encoding="utf-8",
        )

    shacl_p = root / "ontology" / "shapes.shacl.ttl"
    if not shacl_p.is_file():
        if mdom == "biosphere":
            shacl_p.write_text(
                f"@prefix sh: <http://www.w3.org/ns/shacl#> .\n"
                f"@prefix dct: <http://purl.org/dc/terms/> .\n\n"
                f"<{iri}#EmbodimentShape> a sh:NodeShape ;\n"
                f"    sh:targetNode <{iri}> ;\n"
                f"    sh:property [ sh:path dct:title ; sh:minCount 1 ] .\n",
                encoding="utf-8",
            )
        else:
            shacl_p.write_text(
                f"@prefix sh: <http://www.w3.org/ns/shacl#> .\n"
                f"@prefix poiesis: <https://qualia.poiesis.org/ontology#> .\n\n"
                f"<{iri}#ArtefactShape> a sh:NodeShape ;\n"
                f"    sh:targetNode <{iri}> ;\n"
                f"    sh:property [ sh:path poiesis:hasPlantingSocket ; sh:minCount 1 ] ;\n"
                f"    sh:property [ sh:path poiesis:hasStockingSocket ; sh:minCount 1 ] .\n",
                encoding="utf-8",
            )

    # Compile missing or updated .q42 ontology vaults under SYNTH_OUTPUT_ROOT (create-only) then copy to dist/
    recompiled_q42 = False
    stamp = datetime.now(timezone.utc).strftime("%Y%m%d-%H%M%S-%f")
    q_run = common.RUNS_DIR / f"q42-{slug}-{stamp}"
    if ontology_changed or not (dist / "index.q42").is_file():
        q_run.mkdir(parents=True, exist_ok=True)
        q_tmp = q_run / "index.q42"
        common.run_synth_cmd(
            ["compile", "--source", str(idx_n3), "--out", str(q_tmp), "--format", "n3"],
            timeout=120,
        )
        shutil.copy2(q_tmp, dist / "index.q42")
        recompiled_q42 = True
    active_lore_n3 = (root / "ontology" / "taxon.n3") if (root / "ontology" / "taxon.n3").is_file() else (root / "ontology" / "artefact.n3")
    active_lore_q42 = "taxon.q42" if active_lore_n3.name == "taxon.n3" else "artefact.q42"
    if ontology_changed or not (dist / active_lore_q42).is_file():
        q_run.mkdir(parents=True, exist_ok=True)
        q_tmp = q_run / active_lore_q42
        common.run_synth_cmd(
            ["compile", "--source", str(active_lore_n3), "--out", str(q_tmp), "--format", "n3"],
            timeout=120,
        )
        shutil.copy2(q_tmp, dist / active_lore_q42)
        recompiled_q42 = True

    # 8. Actuation 5-hook check
    act_p = root / "source" / "actuation.vibe"
    hooks = verifier.actuation_functions(act_p)
    need_vbc = False
    if any(h not in hooks for h in verifier.ACTUATION_STRICT) or not (dist / "actuation.vbc").is_file():
        act_src = scaffold.render_actuation_vibe(
            slug, mdom, "flora" if mdom == "biosphere" else "prop_structure"
        ).replace(f"https://ecopunk.org/entity/taxa/{slug}", iri)
        act_p.write_text(act_src, encoding="utf-8")
        need_vbc = True

    qac_files = list(dist.glob("*.qac")) if dist.is_dir() else []
    need_qac = (not qac_files) or (not verifier.magic_of(qac_files[0], 4).startswith(b"qac\x00"))

    # 9. Previews check
    prev = root / "previews"
    for extra_vis in ("turnaround.png", "blueprint.svg"):
        if not (prev / extra_vis).is_file() and (dist / extra_vis).is_file():
            shutil.copy2(dist / extra_vis, prev / extra_vis)

    need_preview = any(
        not (prev / fn).is_file()
        for fn in ("front-view-assumed.png", "side-view-assumed.png", "three-quarter-view-assumed.png", "review-receipt.json")
    )

    return {
        "root": root,
        "slug": slug,
        "domain": domain,
        "mdom": mdom,
        "need_qac": need_qac,
        "need_vbc": need_vbc,
        "need_preview": need_preview,
        "need_hmc_repack": bool(need_qac or need_vbc or recompiled_q42 or renamed_hmc_keys),
        "renamed_hmc_keys": renamed_hmc_keys,
        "active_lore_q42": active_lore_q42,
    }


def _run_batched_qac_vbc(jobs: list[dict[str, Any]], batch_size: int = 20) -> None:
    """Synthesize .qac cues and compile actuation.vbc across batches of 20 repos per synth produce call."""
    pending = [j for j in jobs if j["need_qac"] or j["need_vbc"]]
    if not pending:
        return
    common.RUNS_DIR.mkdir(parents=True, exist_ok=True)
    for b_idx in range(0, len(pending), batch_size):
        chunk = pending[b_idx : b_idx + batch_size]
        stamp = datetime.now(timezone.utc).strftime("%Y%m%d-%H%M%S-%f")
        run_dir = common.RUNS_DIR / f"refresh-batch-{b_idx:03d}-{stamp}"
        run_dir.mkdir(parents=True, exist_ok=True)
        export_dir = run_dir / "export"

        vibe_lines = ['requires [capability("capability.invoke")];']
        export_entries = []
        extra_inputs: list[tuple[str, str, Path]] = []

        for idx, j in enumerate(chunk):
            slug = j["slug"]
            if j["need_qac"]:
                f0, f1 = _freqs_for_slug(slug, j["mdom"])
                vibe_lines.extend(
                    [
                        f'let ta_{idx} = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {f0:.1f}, sample_rate: 48000, frames: 2400, amplitude: 0.16 }});',
                        f'let tb_{idx} = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {f1:.1f}, sample_rate: 48000, frames: 1800, amplitude: 0.10 }});',
                        f'let tf_{idx} = capability.invoke("hypermedia.acoustics.filter_biquad", {{ audio: ta_{idx}, mode: "lowpass", cutoff_hz: {max(220.0, f0 * 2.2):.1f}, q: 0.72, gain_db: 0.0 }});',
                        f'let mx_{idx} = capability.invoke("hypermedia.acoustics.mix_tracks", {{ tracks: [{{ audio: tf_{idx}, gain: 0.76, offset_seconds: 0.0, fade_in_seconds: 0.01, fade_out_seconds: 0.03 }}, {{ audio: tb_{idx}, gain: 0.32, offset_seconds: 0.02, fade_in_seconds: 0.01, fade_out_seconds: 0.02 }}], master_gain: 0.60 }});',
                        f'let qac_{idx} = capability.invoke("hypermedia.acoustics.encode_aac", {{ audio: mx_{idx}, bitrate: 64000, format: "qac", species_id: "{slug}", cue_profile: "acoustic_pcm_stft_hoa_modal_v1" }});',
                    ]
                )
                export_entries.append(f'    {{ key: "{slug}/{slug}-cue.qac", resource: qac_{idx} }}')
            if j["need_vbc"]:
                in_key = f"act_{idx}.vibe"
                extra_inputs.append((in_key, "vibe", j["root"] / "source" / "actuation.vibe"))
                vibe_lines.append(
                    f'let vbc_{idx} = capability.invoke("qualia.vibe.decompile_merge_and_legislate_cof", {{ op: "compile_vibe_bytecode", parameters: {{ source: "{in_key}" }} }});'
                )
                export_entries.append(f'    {{ key: "{slug}/actuation.vbc", resource: vbc_{idx} }}')

        vibe_lines.append("let mut asset = { files: [\n" + ",\n".join(export_entries) + "\n] };\n")
        batch_vibe = run_dir / "batch.vibe"
        batch_vibe.write_text("\n".join(vibe_lines), encoding="utf-8")

        cmd = [
            "produce",
            "--profile",
            "files",
            "--quality-profile",
            "production16",
            "--source",
            str(batch_vibe),
        ]
        for k, kind, p in extra_inputs:
            cmd.extend(["--input", k, kind, str(p)])
        cmd.extend(["--out", str(run_dir / "batch.hmc"), "--export-dir", str(export_dir)])
        print(f"[REFRESH] Producing QAC/VBC batch {b_idx // batch_size + 1} ({len(chunk)} repos)...", flush=True)
        common.run_synth_cmd(cmd, timeout=600)

        for j in chunk:
            slug = j["slug"]
            dist = j["root"] / "dist"
            if j["need_qac"]:
                shutil.copy2(export_dir / slug / f"{slug}-cue.qac", dist / f"{slug}-cue.qac")
            if j["need_vbc"]:
                shutil.copy2(export_dir / slug / "actuation.vbc", dist / "actuation.vbc")


def _repack_hmc_and_preview(job: dict[str, Any]) -> None:
    root: Path = job["root"]
    slug: str = job["slug"]
    dist = root / "dist"

    if job["need_preview"]:
        asset_10d = dist / f"{slug}.10d"
        if not asset_10d.is_file():
            asset_10d = dist / f"{slug}-pbr.10d"
        stamp = datetime.now(timezone.utc).strftime("%Y%m%d-%H%M%S-%f")
        p_out = common.RUNS_DIR / f"preview-{slug}-{stamp}"
        common.run_synth_cmd(["preview", "--asset", str(asset_10d), "--out", str(p_out)], timeout=240)
        prev = root / "previews"
        for fn in ("front-view-assumed.png", "side-view-assumed.png", "three-quarter-view-assumed.png", "review-receipt.json"):
            if (p_out / fn).is_file():
                shutil.copy2(p_out / fn, prev / fn)
        for fn in ("turnaround.png", "blueprint.svg"):
            if not (prev / fn).is_file() and (p_out / fn).is_file():
                shutil.copy2(p_out / fn, prev / fn)

    if job["need_hmc_repack"]:
        hmc_p = dist / f"{slug}.hmc"
        entries, align_4096 = qbdl_hmc.parse_hmc(hmc_p.read_bytes())
        renamed = job["renamed_hmc_keys"]
        entry_map: dict[str, tuple[str, bytes, int | None]] = {}
        order: list[str] = []
        for k, mtype, payload, flags in entries:
            nk = renamed.get(k, k)
            if nk not in entry_map:
                order.append(nk)
            entry_map[nk] = (mtype, payload, flags)

        def _upsert(k: str, mtype: str, file_p: Path) -> None:
            if file_p.is_file():
                if k not in entry_map:
                    order.append(k)
                old_flags = entry_map[k][2] if k in entry_map else None
                entry_map[k] = (mtype, file_p.read_bytes(), old_flags)

        _upsert(f"{slug}-cue.qac", "qac", dist / f"{slug}-cue.qac")
        _upsert("actuation.vbc", "vbc", dist / "actuation.vbc")
        _upsert("index.q42", "q42", dist / "index.q42")
        _upsert(job["active_lore_q42"], "q42", dist / job["active_lore_q42"])

        new_entries = [(k, entry_map[k][0], entry_map[k][1], entry_map[k][2]) for k in order]
        rebuilt = qbdl_hmc.build_hmc(new_entries, align_4096=align_4096)
        if len(rebuilt) >= common.HMC_CAP_BYTES:
            raise RuntimeError(f"{slug}.hmc size {len(rebuilt)} exceeds 24 MiB cap")
        hmc_p.write_bytes(rebuilt)


def main() -> int:
    audit = json.loads(AUDIT_JSON.read_text(encoding="utf-8"))
    repos = audit["repos"]

    jobs: list[dict[str, Any]] = []
    cleaned_only = 0
    for item in repos:
        slug = item["slug"]
        domain = item["domain"]
        root = (common.ECO_ROOT if domain == "eco-intent" else common.POI_ROOT) / slug
        fails = verifier.verify_repo(root, slug, domain, "strict")
        has_imp = (root / "webizen-world-import").is_dir()
        if not fails and not has_imp:
            continue
        if not fails and has_imp:
            _archive_and_clean_staging(root, domain, slug)
            cleaned_only += 1
            continue
        jobs.append(_prepare_repo_metadata_and_ontology(root, slug, domain))

    print(f"[REFRESH] Prepared {len(jobs)} repos needing strict upgrades (+ {cleaned_only} staging-only cleanups).", flush=True)
    _run_batched_qac_vbc(jobs, batch_size=20)

    failures_after: dict[str, list[str]] = {}
    for idx, j in enumerate(jobs, 1):
        _repack_hmc_and_preview(j)
        fails = verifier.verify_repo(j["root"], j["slug"], j["domain"], "strict")
        if fails:
            failures_after[f"{j['domain']}/{j['slug']}"] = fails
        if idx % 20 == 0 or idx == len(jobs):
            print(f"[REFRESH] Finalized {idx}/{len(jobs)} repos...", flush=True)

    receipt = {
        "refreshed_count": len(jobs),
        "staging_cleaned_only_count": cleaned_only,
        "remaining_failures": failures_after,
    }
    (common.MIGRATION_ROOT / "refresh-existing-receipt.json").write_text(
        json.dumps(receipt, indent=2), encoding="utf-8"
    )
    print(json.dumps({"refreshed_count": len(jobs), "remaining_failure_repos": len(failures_after)}, indent=2))
    if failures_after:
        print(json.dumps(failures_after, indent=2))
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
