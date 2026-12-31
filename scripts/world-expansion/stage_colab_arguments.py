"""Stage TR-15 Colab arguments without launching Colab.

Re-exports one OBJ per Hunyuan or personal-vehicle slug from the sealed PBR
.10d. Geometry comes from decode_10d_harness.py. Nothing is invented.
National-vault zips are rewritten only when the listed .q42 bytes changed.
launched stays false.
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parent / "production_core"))

import build_colab_and_plenum_queues as queues  # noqa: E402
from decode_10d_harness import Decode10dError, decode_10d_mesh_path  # noqa: E402

QUEUE_PATH = queues.QUEUE_PATH
RECEIPT_PATH = queues.RECEIPT_PATH
MESH_ROOT = queues.MESH_ROOT


def write_obj(path: Path, mesh: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_suffix(path.suffix + ".partial")
    with temporary.open("w", encoding="utf-8", newline="\n") as handle:
        handle.write("# staged from sealed PBR .10d; vertices and faces are decoded, not invented\n")
        for x_value, y_value, z_value in mesh["vertices"]:
            handle.write(f"v {x_value:.6f} {y_value:.6f} {z_value:.6f}\n")
        for a_index, b_index, c_index in mesh["triangles"]:
            handle.write(f"f {a_index + 1} {b_index + 1} {c_index + 1}\n")
    temporary.replace(path)


def export_one(slug: str, source: Path, destination: Path) -> dict:
    row = {"slug": slug, "source": str(source), "obj": str(destination)}
    try:
        if not source.is_file():
            raise Decode10dError("sealed PBR .10d is missing")
        mesh = decode_10d_mesh_path(source, max_bytes=max(source.stat().st_size, 1))
        if mesh["vertex_count"] < 3 or mesh["triangle_count"] < 1:
            raise Decode10dError("decoded mesh has no triangles")
        write_obj(destination, mesh)
        row.update(
            status="written",
            vertices=mesh["vertex_count"],
            triangles=mesh["triangle_count"],
            bytes=destination.stat().st_size,
            sha256=queues.sha256_file(destination),
        )
    except (Decode10dError, OSError, ValueError, KeyError) as exc:
        row.update(status="failed", error=str(exc))
    print(f"{row['status']:7} {slug}", file=sys.stderr)
    return row


def export_meshes(jobs: list[dict]) -> list[dict]:
    rows = []
    seen: set[str] = set()
    for job in jobs:
        slug = job.get("slug")
        if not isinstance(slug, str) or slug in seen:
            continue
        needs_export = bool(job.get("mesh_export_required")) or job.get("routine") == "hunyuan3d_shape_and_pbr"
        if not needs_export and slug not in queues.PERSONAL_VEHICLES:
            continue
        seen.add(slug)
        destination = MESH_ROOT / slug / f"{slug}.obj"
        source = Path(str(job.get("sealed_pbr_10d") or ""))
        rows.append(export_one(slug, source, destination))
    written = {row["slug"]: row for row in rows if row["status"] == "written"}
    for job in jobs:
        slug = job.get("slug")
        row = written.get(slug)
        if not row or not job.get("mesh_path"):
            continue
        if job.get("argument_status") == "needs_obj_export":
            if job.get("image_path") or job.get("routine") == "unirig_auto_skeleton":
                job["argument_status"] = "complete"
        job["mesh_vertices"] = row["vertices"]
        job["mesh_triangles"] = row["triangles"]
        job["mesh_bytes"] = row["bytes"]
        job["mesh_sha256"] = row["sha256"]
    return rows


def main() -> int:
    queue = json.loads(QUEUE_PATH.read_text(encoding="utf-8"))
    if not isinstance(queue, dict):
        print("queue is not an object", file=sys.stderr)
        return 1
    jobs = queues.iter_jobs(queue)
    mesh_rows = export_meshes(jobs)
    profile_b = queue.get("profiles", {}).get("profile_b_high_ram_cpu", {}).get("jobs") or []
    previous = {job.get("queue_id"): job for job in profile_b if isinstance(job, dict)}
    bundle_rows = []
    for job in profile_b:
        if not isinstance(job, dict):
            continue
        bundle_rows.append(queues.bind_bundle(job, previous.get(job.get("queue_id"))))
        print(f"bundle {bundle_rows[-1].get('status')} {job.get('queue_id')}", file=sys.stderr)
    queue["launched"] = False
    queue["path_check"] = queues.path_check(queue)
    if isinstance(queue.get("counts"), dict):
        queue["counts"]["paths_checked"] = queue["path_check"]["checked"]
        queue["counts"]["paths_missing"] = queue["path_check"]["missing"]
    queues.write_checked(QUEUE_PATH, queues.dumps(queue))
    receipt = {
        "schema": "webizen.colab-argument-staging-receipt/v1",
        "launched": False,
        "queue_schema": queue.get("schema"),
        "mesh_written": sum(1 for row in mesh_rows if row["status"] == "written"),
        "mesh_failed": sum(1 for row in mesh_rows if row["status"] == "failed"),
        "bundles": bundle_rows,
        "path_check": queue["path_check"],
        "mesh_failures": [row for row in mesh_rows if row["status"] == "failed"],
        "meshes": [
            {key: row[key] for key in ("slug", "status", "vertices", "triangles", "bytes", "sha256", "obj") if key in row}
            for row in mesh_rows
        ],
    }
    queues.write_checked(RECEIPT_PATH, queues.dumps(receipt))
    print(json.dumps({
        "launched": False,
        "queue_schema": queue.get("schema"),
        "mesh_written": receipt["mesh_written"],
        "mesh_failed": receipt["mesh_failed"],
        "paths_missing": queue["path_check"]["missing"],
        "bundles": [{key: row.get(key) for key in ("queue_id", "status", "sha256", "bytes")} for row in bundle_rows],
    }))
    return 0 if receipt["mesh_failed"] == 0 and queue["path_check"]["missing"] == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
