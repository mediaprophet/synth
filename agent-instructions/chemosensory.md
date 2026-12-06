# chemosensory (3)

GC-MS/LC-MS fragmentation deconvolution, turbulent filament VOC odor/hazard plumes, and olfactory/gustatory GPCR affinity profiles.. Find: `synth_find q=chemosensory`.

**Category:** `[84] chemosensory` (`https://qualiadb.org/ext/qualia/chemosensory#`)  
**Object Space:** `MassSpectrumCube, TurbulentVocPlume3D, GpcrReceptorProfileQ42`  
**Owners / Crates:** `Hypermedia/plenum_pillar20_emf_haptics_chemosensory::gcms_kovats_id`, `Hypermedia/plenum_pillar20_emf_haptics_chemosensory::gpcr_affinity_matrix`, `Hypermedia/plenum_pillar20_emf_haptics_chemosensory::turbulent_voc_plume`

## Morphisms

| ID | Args | Summary |
|---|---|---|
| `qualia.chemosensory.identify_gcms_lcms_fragmentation_and_retention_spectra` | `retention_time_min?, alkane_n?, t_alkane_n_min?, t_alkane_n1_min?, void_time_min?, base_peak_mz?, molecular_ion_mz?, peak_area_counts?` | Compute isothermal Kovats retention indices from GC-MS/LC-MS alkane brackets and match m/z fragmentation spectra against volatile reference signatures into .q42 headspace receipts. |
| `qualia.chemosensory.advect_turbulent_voc_odor_plume_and_hazard_dispersion` | `release_rate_g_s?, wind_speed_m_s?, downwind_distance_m?, crosswind_offset_m?, decay_rate_s1?, turbulence_intensity?` | Solve intermittent filament-puff turbulent VOC and chemical hazard plume dispersion with photochemical decay, computing both mean concentration and sub-second whiff peaks. |
| `qualia.chemosensory.predict_olfactory_gustatory_gpcr_receptor_affinity_matrix` | `molecular_weight_da?, log_p?, tpsa_a2?, concentration_um?, species_panel?` | Evaluate Hill-binding activation affinities across comparative human, canine, and drosophila olfactory (OR) and gustatory (TAS1R/TAS2R/OTOP1) GPCR panels into .q42 perceptual descriptors. |

## Notes

Invoke via `capability.invoke` inside `synth_produce_present` or inspect typed QUDT v3.5.3 bounds and binary workspace handles (`Rgba`, `Mesh`, `.10d` `HOLO 0x0306`, `.q42` CBOR-LD `0xD9 0x05 0x01`, `.emf`, `.m64`) via `synth_operation_contracts`.

Back to [README.md](README.md) · contract [../AGENTS.md](../AGENTS.md)
