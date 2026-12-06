# oceanography (4)

Spectral ocean swells, coastal breaking surf, tidal/thermohaline circulation, and benthic acoustic propagation.. Find: `synth_find q=oceanography`.

**Category:** `[74] oceanography` (`https://qualiadb.org/ext/qualia/oceanography#`)  
**Object Space:** `BathymetryM64, SpectralWaveField, ThermohalineColumn`  
**Owners / Crates:** `Hypermedia/vol3_pillar13b_cosmos_earth_urban::propagate_acoustic_sofar_and_tsunami_shallow_water`, `Hypermedia/vol3_pillar13b_cosmos_earth_urban::solve_marine_carbonate_aragonite_and_npzd`, `Hypermedia/vol3_pillar13b_cosmos_earth_urban::step_baroclinic_ocean_circulation_and_upwelling`, `Hypermedia/vol3_pillar13b_cosmos_earth_urban::synthesize_directional_jonswap_swell_and_rogue_waves`

## Morphisms

| ID | Args | Summary |
|---|---|---|
| `qualia.oceanography.step_baroclinic_ocean_circulation_and_upwelling` | `wind_stress_pa?, latitude_deg?, mixed_layer_m?, delta_rho_kg_m3?` | Hydrostatic Boussinesq primitive-equation ocean model (ROMS/MOM6 class) resolving Ekman coastal upwelling, mesoscale eddies, thermocline stratification, and estuarine salt-wedge intrusion. |
| `qualia.oceanography.synthesize_directional_jonswap_swell_and_rogue_waves` | `wind_u10_m_s?, fetch_km?, gamma_peak?` | Multi-directional JONSWAP / Pierson–Moskowitz spectral ocean surface synthesis (FFT Tessendorf choppy displacement + near-shore Boussinesq wave transformation) seamless from deep-ocean horizon to breaking surf. |
| `qualia.oceanography.solve_marine_carbonate_aragonite_and_npzd` | `pco2_uatm?, temp_c?, nitrate_umol_l?, par_w_m2?` | Couples Nutrient–Phytoplankton–Zooplankton–Detritus (NPZD) primary productivity with dissolved inorganic carbon (DIC), total alkalinity, dissolved O₂ hypoxia, and coral aragonite saturation state (Ω_arag). |
| `qualia.oceanography.propagate_acoustic_sofar_and_tsunami_shallow_water` | `ocean_depth_m?, range_km?, freq_khz?, seafloor_uplift_m?` | Evaluates deep-ocean Munk SOFAR channel whale/sonar acoustic ray/parabolic-equation propagation and spherical nonlinear shallow-water (MOST-class) trans-oceanic tsunami travel-time and coastal run-up envelopes. |

## Notes

Invoke via `capability.invoke` inside `synth_produce_present` or inspect typed QUDT v3.5.3 bounds and binary workspace handles (`Rgba`, `Mesh`, `.10d` `HOLO 0x0306`, `.q42` CBOR-LD `0xD9 0x05 0x01`, `.emf`, `.m64`) via `synth_operation_contracts`.

Back to [README.md](README.md) · contract [../AGENTS.md](../AGENTS.md)
