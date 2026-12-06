# materials (4)

Anisotropic crystal plasticity, solidification porosity/HAZ certification, composite lamination, and fatigue lifing.. Find: `synth_find q=materials`.

**Category:** `[80] materials` (`https://qualiadb.org/ext/qualia/materials#`)  
**Object Space:** `MicrostructureM64, PhaseFieldAlloy, NdtCertificationReceipt`  
**Owners / Crates:** `Hypermedia/plenum_pillar21_materials_fab_energy::ndt_porosity_haz`, `Hypermedia/vol3_pillar15_physics_quantum_robotics::evaluate_archard_tribology_elastohydrodynamic_and_creep`, `Hypermedia/vol3_pillar15_physics_quantum_robotics::propagate_xfem_cohesive_fracture_and_paris_fatigue`, `Hypermedia/vol3_pillar15_physics_quantum_robotics::solve_crystal_plasticity_fft_and_anisotropic_yield`

## Morphisms

| ID | Args | Summary |
|---|---|---|
| `qualia.materials.certify_nondestructive_weld_casting_porosity_and_residual_stress` | `thermal_gradient_k_mm?, cooling_rate_k_s?, niyama_threshold?, carbon_wt_pct?, manganese_wt_pct?, inherent_strain_microstrain?, part_span_mm?, section_thickness_mm?` | Certify castings and welds against Niyama shrinkage-porosity thresholds, IIW carbon-equivalent HAZ Vickers hardness bounds, and inherent-strain residual-stress distortion. |
| `qualia.materials.solve_crystal_plasticity_fft_and_anisotropic_yield` | `applied_stress_mpa?, schmid_phi_deg?, schmid_lambda_deg?, crss_mpa?` | Full-field spectral **Crystal-Plasticity (`CP-FFT`)** solver predicting dislocation slip hardening, mechanical twinning, rolling/forming crystallographic texture (`ODF`), and macroscopic anisotropic sheet-forming limit d. |
| `qualia.materials.propagate_xfem_cohesive_fracture_and_paris_fatigue` | `delta_sigma_mpa?, crack_len_mm?, k_ic_mpa_sqrtm?, paris_c?, paris_m?` | Computes J-integral / interaction-integral mixed-mode **Stress Intensity Factors (`K_I, K_II, K_III`)**, `XFEM` / phase-field brittle-ductile crack kinking, cohesive-zone composite delamination, and Rainflow-integrated *. |
| `qualia.materials.evaluate_archard_tribology_elastohydrodynamic_and_creep` | `archard_k?, normal_load_n?, slide_dist_m?, hardness_mpa?, film_thick_um?, roughness_um?` | Reynolds **Elastohydrodynamic Lubrication (`EHL`)** Stribeck-curve solver, Archard sliding/fretting surface wear recession, and high-temperature **Norton–Bailey / Larson–Miller Creep-Rupture** life prediction. |

## Notes

Invoke via `capability.invoke` inside `synth_produce_present` or inspect typed QUDT v3.5.3 bounds and binary workspace handles (`Rgba`, `Mesh`, `.10d` `HOLO 0x0306`, `.q42` CBOR-LD `0xD9 0x05 0x01`, `.emf`, `.m64`) via `synth_operation_contracts`.

Back to [README.md](README.md) · contract [../AGENTS.md](../AGENTS.md)
