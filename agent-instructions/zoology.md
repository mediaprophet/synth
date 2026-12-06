# zoology (6)

Comparative vertebrate/invertebrate morphology, allometric locomotion gaits, plumage/pelage kinematics, and ethology.. Find: `synth_find q=zoology`.

**Category:** `[71] zoology` (`https://qualiadb.org/ext/qualia/zoology#`)  
**Object Space:** `FaunaMorphology10D, GaitLocomotionRig, EthologicalFlock`  
**Owners / Crates:** `Hypermedia/vol3_pillar14_life_sciences::compile_comparative_bauplan_and_ontogenetic_allometry`, `Hypermedia/vol3_pillar14_life_sciences::project_species_sensory_umwelt_and_perceptual_world`, `Hypermedia/vol3_pillar14_life_sciences::simulate_foraging_territoriality_home_range_and_migration`, `Hypermedia/vol3_pillar14_life_sciences::solve_comparative_aquatic_aerial_arboreal_fossorial_locomotion`, `Hypermedia/vol3_pillar14_life_sciences::step_kooijman_dynamic_energy_budget_life_history`, `Hypermedia/vol3_pillar14_life_sciences::synthesize_syrinx_larynx_stridulation_and_bioluminescence`

## Morphisms

| ID | Args | Summary |
|---|---|---|
| `qualia.zoology.compile_comparative_bauplan_and_ontogenetic_allometry` | `body_mass_kg?, clade?` | Parametric cross-phylum anatomical constructor spanning Vertebrates (teleost fishes, amphibians, squamates/testudines, birds, monotremes/marsupials/placentals) and Invertebrates (arthropods, cephalopods, gastropods—Raup. |
| `qualia.zoology.step_kooijman_dynamic_energy_budget_life_history` | `assimilation_j_d?, kappa_soma?, maint_j_d?` | Thermodynamic Kooijman Dynamic Energy Budget (DEB) life-history engine conserving mass (C, H, O, N) and energy across nutrient intake, embryo growth, juvenile maturation, adult somatic maintenance (κ-rule allocation), to. |
| `qualia.zoology.solve_comparative_aquatic_aerial_arboreal_fossorial_locomotion` | `body_mass_kg?, mode?, speed_m_s?` | Unified comparative biolocomotion solver: carangiform/anguilliform/thunniform Fish & Cetacean Swimming, unsteady blade-element Avian/Chiropteran/Insect Flapping & Soaring Flight, Arboreal Brachiation/Climbing, and resist. |
| `qualia.zoology.project_species_sensory_umwelt_and_perceptual_world` | `taxon?, ambient_lux?` | Projects an open-world environment through any species' authentic Sensory Umwelt: tetrachromatic avian/insect UV floral bullseyes + Stokes skylight polarization (#469), pit-viper 8–12 μm LWIR thermal pit images, bat/odon. |
| `qualia.zoology.simulate_foraging_territoriality_home_range_and_migration` | `body_mass_kg?, trophic_guild?, patch_travel_min?` | Mechanistic behavioral ecology engine: Charnov Optimal Foraging, scent-marked Territorial Conspecific Avoidance, energy-minimizing soaring/ocean-current Continental Migration, colonial nesting/herding vigilance, and noct. |
| `qualia.zoology.synthesize_syrinx_larynx_stridulation_and_bioluminescence` | `vocal_tract_cm?, luciferin_peak_nm?, quantum_yield?` | Physical animal signal synthesizer: two-source nonlinear avian Syrinx songbird vocalizations, anuran vocal-sac calls, orthopteran file-and-scraper Stridulation, cetacean phonic-lip clicks/whistles, firefly/deep-sea synch. |

## Notes

Invoke via `capability.invoke` inside `synth_produce_present` or inspect typed QUDT v3.5.3 bounds and binary workspace handles (`Rgba`, `Mesh`, `.10d` `HOLO 0x0306`, `.q42` CBOR-LD `0xD9 0x05 0x01`, `.emf`, `.m64`) via `synth_operation_contracts`.

Back to [README.md](README.md) · contract [../AGENTS.md](../AGENTS.md)
