# geology (4)

Tectonic stratigraphy, karst/fluvial geomorphology, volcanic/seismic hazard fields, and petrophysical logs.. Find: `synth_find q=geology`.

**Category:** `[76] geology` (`https://qualiadb.org/ext/qualia/geology#`)  
**Object Space:** `StratigraphicVolumeM64, FaultSystem, MineralPhaseDiagram`  
**Owners / Crates:** `Hypermedia/vol3_pillar13b_cosmos_earth_urban::build_implicit_3d_stratigraphic_fault_fold_model`, `Hypermedia/vol3_pillar13b_cosmos_earth_urban::classify_petrology_mineral_assemblage_and_ore_grade`, `Hypermedia/vol3_pillar13b_cosmos_earth_urban::grow_karst_cave_conduits_and_speleothems`, `Hypermedia/vol3_pillar13b_cosmos_earth_urban::simulate_lahar_debris_flow_and_ash_tephra`

## Morphisms

| ID | Args | Summary |
|---|---|---|
| `qualia.geology.build_implicit_3d_stratigraphic_fault_fold_model` | `dip_deg?, fault_throw_m?, fold_wavelength_m?, fold_amp_m?` | LoopStructural / GemPy-grade 3D Implicit Potential-Field Geological Modeling reconstructing unconformities, recumbent folds, intrusion plutons, and normal/thrust/strike-slip fault offsets across .m64 STRATA bricks. |
| `qualia.geology.grow_karst_cave_conduits_and_speleothems` | `initial_aperture_mm?, pco2_atm?, hydraulic_grad?, duration_kyr?` | Dissolutional limestone Karst Speleogenesis solver widening fracture networks into phreatic tubes, vadose canyons, sinkholes/dolines, underground rivers, and drip-water stalactite/stalagmite/flowstone .10d SDFB cave syst. |
| `qualia.geology.simulate_lahar_debris_flow_and_ash_tephra` | `slope_deg?, voellmy_mu?, voellmy_xi_m_s2?, flow_depth_m?, column_height_km?` | Voellmy–Salm / Iverson two-phase pore-pressure Debris Flow / Landslide / Lahar runout solver paired with advection-diffusion volcanic tephra ashfall isopach deposition. |
| `qualia.geology.classify_petrology_mineral_assemblage_and_ore_grade` | `sio2_wt_pct?, na2o_k2o_wt_pct?, pressure_gpa?, temp_c?` | Normative CIPW / thermodynamic metamorphic facies classification and 3D ordinary/indicator-kriged mineral resource block modeling. |

## Notes

Invoke via `capability.invoke` inside `synth_produce_present` or inspect typed QUDT v3.5.3 bounds and binary workspace handles (`Rgba`, `Mesh`, `.10d` `HOLO 0x0306`, `.q42` CBOR-LD `0xD9 0x05 0x01`, `.emf`, `.m64`) via `synth_operation_contracts`.

Back to [README.md](README.md) · contract [../AGENTS.md](../AGENTS.md)
