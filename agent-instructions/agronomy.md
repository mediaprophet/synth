# agronomy (2)

Regenerative polyculture, soil carbon/nitrogen cycling, precision irrigation, and agroforestry yield twins.. Find: `synth_find q=agronomy`.

**Category:** `[77] agronomy` (`https://qualiadb.org/ext/qualia/agronomy#`)  
**Object Space:** `SoilWaterColumnM64, CropCanopyTwin, RegenerativeRotationQ42`  
**Owners / Crates:** `Hypermedia/vol3_pillar14_life_sciences::model_integrated_pest_beneficial_predator_dynamics`, `Hypermedia/vol3_pillar14_life_sciences::simulate_syntropic_agroforestry_and_crop_rotation`

## Morphisms

| ID | Args | Summary |
|---|---|---|
| `qualia.agronomy.simulate_syntropic_agroforestry_and_crop_rotation` | `strata_count?, base_yield_t_ha?, legume_fraction?, years?` | Models multi-strata Regenerative Agroforestry / Permaculture light interception, legume nitrogen fixation, rotational allelopathy/disease-break cycles, and FAO Penman–Monteith Precision Deficit Irrigation. |
| `qualia.agronomy.model_integrated_pest_beneficial_predator_dynamics` | `pest_density?, predator_density?, economic_threshold?` | Degree-day pest emergence and Lotka–Volterra parasitoid/predator biocontrol simulator minimizing synthetic pesticide input via hedgerow refugia and trap-cropping. |

## Notes

Invoke via `capability.invoke` inside `synth_produce_present` or inspect typed QUDT v3.5.3 bounds and binary workspace handles (`Rgba`, `Mesh`, `.10d` `HOLO 0x0306`, `.q42` CBOR-LD `0xD9 0x05 0x01`, `.emf`, `.m64`) via `synth_operation_contracts`.

Back to [README.md](README.md) · contract [../AGENTS.md](../AGENTS.md)
