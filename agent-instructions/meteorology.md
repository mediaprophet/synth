# meteorology (4)

Mesoscale boundary-layer flow, cloud microphysics, precipitation/lightning thermodynamics, and urban microclimate.. Find: `synth_find q=meteorology`.

**Category:** `[75] meteorology` (`https://qualiadb.org/ext/qualia/meteorology#`)  
**Object Space:** `AtmosphericColumnM64, ConvectiveCell, SynopticFront`  
**Owners / Crates:** `Hypermedia/vol3_pillar13b_cosmos_earth_urban::generate_stochastic_weather_year_epw`, `Hypermedia/vol3_pillar13b_cosmos_earth_urban::render_volumetric_cloudscape_and_weather_radar`, `Hypermedia/vol3_pillar13b_cosmos_earth_urban::step_mesoscale_compressible_weather_fronts`, `Hypermedia/vol3_pillar13b_cosmos_earth_urban::step_two_moment_cloud_microphysics_and_lightning`

## Morphisms

| ID | Args | Summary |
|---|---|---|
| `qualia.meteorology.step_mesoscale_compressible_weather_fronts` | `pressure_hpa?, temp_k?, cape_j_kg?, dp_dx_pa_km?, latitude_deg?` | Non-hydrostatic compressible mesoscale solver advancing cold/warm fronts, sea-breeze convergence lines, mountain lee waves, supercell updraft helicity, and planetary-boundary-layer (PBL) turbulence. |
| `qualia.meteorology.step_two_moment_cloud_microphysics_and_lightning` | `cloud_water_g_kg?, graupel_g_kg?, updraft_m_s?, ccn_cm3?` | Kessler / Morrison two-moment warm- and cold-cloud microphysics (cloud droplets, rain, pristine ice, snow, graupel/hail riming) coupled to non-inductive ice-graupel charge separation and branched 3D dielectric-breakdown. |
| `qualia.meteorology.render_volumetric_cloudscape_and_weather_radar` | `rain_rate_mm_hr?, lwc_g_m3?, cloud_thickness_m?` | Compiles physical 3D cumulus/stratus/cumulonimbus anvil water/ice mixing ratios into real-time multi-scattering powder-beer volumetric cloud fields and synthetic dBZ / radial-velocity weather-radar sweeps. |
| `qualia.meteorology.generate_stochastic_weather_year_epw` | `mean_annual_temp_c?, seasonal_amp_c?, enso_index?, seed?` | Richardson-type stochastic weather generator synthesizing realistic multi-decade hourly temperature, humidity, direct/diffuse solar irradiance, wind, and extreme storm sequences (EPW format) for open-world seasons, agric. |

## Notes

Invoke via `capability.invoke` inside `synth_produce_present` or inspect typed QUDT v3.5.3 bounds and binary workspace handles (`Rgba`, `Mesh`, `.10d` `HOLO 0x0306`, `.q42` CBOR-LD `0xD9 0x05 0x01`, `.emf`, `.m64`) via `synth_operation_contracts`.

Back to [README.md](README.md) · contract [../AGENTS.md](../AGENTS.md)
