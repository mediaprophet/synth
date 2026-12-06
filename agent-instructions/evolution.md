# evolution (2)

Phylogenetic tree reconstruction, population-genetics allele dynamics, and ecological co-evolution modeling.. Find: `synth_find q=evolution`.

**Category:** `[78] evolution` (`https://qualiadb.org/ext/qualia/evolution#`)  
**Object Space:** `PhylogeneticTreeQ42, FitnessLandscape, CoevolutionState`  
**Owners / Crates:** `Hypermedia/vol3_pillar14_life_sciences::infer_dated_phylogeny_and_ancestral_character_states`, `Hypermedia/vol3_pillar14_life_sciences::reconstruct_procrustes_morphospace_and_fossil_retrodeformation`

## Morphisms

| ID | Args | Summary |
|---|---|---|
| `qualia.evolution.infer_dated_phylogeny_and_ancestral_character_states` | `p_distance?, clock_rate_per_myr?` | Maximum-likelihood and relaxed-molecular-clock Total-Evidence Bayesian Phylogenetics (Felsenstein pruning + fossilized birth-death FBD trees) with ancestral sequence/trait reconstruction. |
| `qualia.evolution.reconstruct_procrustes_morphospace_and_fossil_retrodeformation` | `centroid_size_a?, centroid_size_b?, taphonomic_shear_gamma?` | Generalized 3D Procrustes Geometric Morphometrics, thin-plate-spline (TPS) evolutionary transformation grids, tectonic/compaction Fossil Retrodeformation, and extant-phylogenetic-bracket (EPB) soft-tissue muscle reconstr. |

## Notes

Invoke via `capability.invoke` inside `synth_produce_present` or inspect typed QUDT v3.5.3 bounds and binary workspace handles (`Rgba`, `Mesh`, `.10d` `HOLO 0x0306`, `.q42` CBOR-LD `0xD9 0x05 0x01`, `.emf`, `.m64`) via `synth_operation_contracts`.

Back to [README.md](README.md) · contract [../AGENTS.md](../AGENTS.md)
