# urbanism (4)

Civic parks, biophilic urban corridors, daylight/wind-comfort envelopes, and 15-minute multimodal accessibility.. Find: `synth_find q=urbanism`.

**Category:** `[82] urbanism` (`https://qualiadb.org/ext/qualia/urbanism#`)  
**Object Space:** `DistrictParcelGraphQ42, ParkCanopyMicroclimate, TransitIsochrone`  
**Owners / Crates:** `Hypermedia/vol3_pillar13b_cosmos_earth_urban::analyze_space_syntax_isovist_and_walkability`, `Hypermedia/vol3_pillar13b_cosmos_earth_urban::simulate_disaster_evacuation_and_shelter_siting`, `Hypermedia/vol3_pillar13b_cosmos_earth_urban::solve_solar_setback_envelope_and_form_code`, `Hypermedia/vol3_pillar13b_cosmos_earth_urban::subdivide_cadastral_parcels_and_street_blocks`

## Morphisms

| ID | Args | Summary |
|---|---|---|
| `qualia.urbanism.subdivide_cadastral_parcels_and_street_blocks` | `block_width_m?, block_depth_m?, min_frontage_m?, park_reserve_ratio?` | Procedural & civic urban morphology engine generating topographically adapted arterial/collector/lane street grids and OBB/skeleton Cadastral Parcel Lots with street-frontage, corner-splay, and laneway access guarantees. |
| `qualia.urbanism.solve_solar_setback_envelope_and_form_code` | `lot_area_m2?, boundary_setback_m?, winter_solar_alt_deg?, max_far?` | Computes 3D Solar Access Envelopes (guaranteeing neighbor winter-solstice sunlight hours), Floor-Area-Ratio (FAR), podium-tower setbacks, and generative courtyard/perimeter-block massings. |
| `qualia.urbanism.analyze_space_syntax_isovist_and_walkability` | `axial_nodes?, mean_step_depth?, isovist_radius_m?, amenities_15min?` | Hillier Space Syntax axial/segment angular choice and integration centrality (To-Movement retail potential vs. Through-Movement pedestrian arterials) plus 360° Isovist enclosure/wayfinding legibility maps. |
| `qualia.urbanism.simulate_disaster_evacuation_and_shelter_siting` | `population?, egress_lanes?, lane_cap_pph?, hazard_lead_time_min?, shelter_capacity?` | Couples wildfire/flood/tsunami hazard arrival curves ([54]/[74]) with contraflow road routing, pedestrian crowd bottlenecks, and p-median equitable emergency shelter/hospital siting. |

## Notes

Invoke via `capability.invoke` inside `synth_produce_present` or inspect typed QUDT v3.5.3 bounds and binary workspace handles (`Rgba`, `Mesh`, `.10d` `HOLO 0x0306`, `.q42` CBOR-LD `0xD9 0x05 0x01`, `.emf`, `.m64`) via `synth_operation_contracts`.

Back to [README.md](README.md) · contract [../AGENTS.md](../AGENTS.md)
