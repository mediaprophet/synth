#!/usr/bin/env python3
"""Driver to build & strictly verify all 26 unbuilt Priority A & B HMC v2 repositories.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
"""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
WORLD_EXP = HERE.parent
if str(WORLD_EXP) not in sys.path:
    sys.path.insert(0, str(WORLD_EXP))

from hmc_migration_builder import common, specs_ab_eco, specs_ab_poiesis  # noqa: E402


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--only", default="", help="Comma-separated slugs or 'eco' / 'poiesis'")
    args = parser.parse_args()

    results = []
    if args.only == "pilot":
        print("=== PILOT: celestial-mars + biology-helix-sculpture ===", flush=True)
        results.append(
            specs_ab_eco._build_celestial(
                "celestial-mars",
                "Celestial Mars (JPL 499)",
                (0.74, 0.36, 0.21),
                0.006,
                0.84,
                499,
                (144.7, 289.4),
                '@prefix cosmos: <https://ecopunk.org/ontology/cosmos#> .\n<https://ecopunk.org/entity/cosmos/celestial-mars> cosmos:jplNaifId 499 ; cosmos:meanRadiusKm "3389.5"^^xsd:decimal ; cosmos:obliquityDeg "25.19"^^xsd:decimal .',
                False,
                True,
            )
        )
        results.append(
            specs_ab_poiesis._build_glb_layers_repo(
                slug="biology-helix-sculpture",
                title="Double-Helix Gold, Teal & Pale-Limestone Biology Sculpture",
                glb_specs=[
                    ("pale_limestone_plinth", "webizen-world-import/native-world/inputs/biology--pale-limestone.glb", (0.83, 0.80, 0.73), 0.82, 0.02, "made:LimestonePlinth"),
                    ("shadow_metal_collar", "webizen-world-import/native-world/inputs/biology--shadow-metal.glb", (0.20, 0.22, 0.24), 0.42, 0.82, "made:StructuralCollar"),
                    ("helix_strand_gold", "webizen-world-import/native-world/inputs/biology--helix-gold.glb", (0.85, 0.68, 0.24), 0.22, 0.88, "made:GoldHelixStrand"),
                    ("helix_strand_teal", "webizen-world-import/native-world/inputs/biology--helix-teal.glb", (0.22, 0.62, 0.58), 0.28, 0.64, "made:TealHelixStrand"),
                ],
                aabb_min=(-1.25, 0.0, -1.25),
                aabb_max=(1.25, 4.96, 1.25),
                tint=(0.68, 0.64, 0.42),
                mass_kg=1180.0,
                seed=20260304,
                joints=[
                    ("limestone_base", None, (0.01, 0.01, -0.01, 0.01), 0, 0.4, 520.0),
                    ("helix_torsion_axis", 0, (0.08, 0.08, -3.14, 3.14), 1, 4.6, 660.0),
                ],
                clips=["rest_alert", "slow_helical_phase"],
                affordances=[("inspect_helix_geometry", "life_sciences_monument"), ("read_dedication", "permissive_commons_plaque")],
                freqs=(417.0, 834.0),
            )
        )
    elif args.only == "eco":
        results.extend(specs_ab_eco.build_all_eco_ab())
    elif args.only == "poiesis":
        results.extend(specs_ab_poiesis.build_all_poiesis_ab())
    else:
        results.extend(specs_ab_eco.build_all_eco_ab())
        results.extend(specs_ab_poiesis.build_all_poiesis_ab())

    receipt = common.MIGRATION_ROOT / "ab-26-build-receipt.json"
    receipt.write_text(json.dumps({"built_count": len(results), "results": results}, indent=2), encoding="utf-8")
    print(json.dumps({"built_count": len(results), "all_strict_pass": all(r["strict_pass"] for r in results)}, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
