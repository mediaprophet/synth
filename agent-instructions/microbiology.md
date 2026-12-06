# microbiology (5)

Microbial growth kinetics, quorum-sensing biofilms, rhizosphere consortia, and viral capsid/phage topology.. Find: `synth_find q=microbiology`.

**Category:** `[72] microbiology` (`https://qualiadb.org/ext/qualia/microbiology#`)  
**Object Space:** `BiofilmLatticeM64, MicrobialConsortium, ViralCapsid10D`  
**Owners / Crates:** `Hypermedia/vol3_pillar14_life_sciences::couple_mycorrhizal_rhizobial_nutrient_carbon_trade`, `Hypermedia/vol3_pillar14_life_sciences::evaluate_chemolithoautotrophic_redox_tower_energetics`, `Hypermedia/vol3_pillar14_life_sciences::grow_multispecies_biofilm_eps_and_quorum_sensing`, `Hypermedia/vol3_pillar14_life_sciences::solve_microbiome_community_dfba_and_syntrophy`, `Hypermedia/vol3_pillar14_life_sciences::step_bacteriophage_lytic_lysogenic_crispr_dynamics`

## Morphisms

| ID | Args | Summary |
|---|---|---|
| `qualia.microbiology.grow_multispecies_biofilm_eps_and_quorum_sensing` | `cell_density_cm3?, quorum_threshold_cm3?, shear_pa?` | 3D Multispecies Biofilm engine modeling twitching/flagellar attachment, extracellular polymeric substance (EPS) viscoelastic matrix expansion, AHL/AI-2 Quorum Sensing, persister dormancy in anoxic cores, and fluid-shear. |
| `qualia.microbiology.solve_microbiome_community_dfba_and_syntrophy` | `fiber_intake_g_day?, butyrate_guild_frac?` | Consumer-resource & dynamic multi-taxon metabolic cross-feeding solver (MiCRM / COMETS class) predicting butyrate/propionate/acetate production, colonization resistance, and dysbiosis across gut, oral, skin, rumen, and r. |
| `qualia.microbiology.step_bacteriophage_lytic_lysogenic_crispr_dynamics` | `moi?, burst_size?, crispr_spacer_match?` | Models phage adsorption, burst size, latent period, Lytic-vs.-Lysogenic (λ-prophage) multiplicity-of-infection switches, transduction, and CRISPR-Cas spacer acquisition vs. protospacer escape. |
| `qualia.microbiology.couple_mycorrhizal_rhizobial_nutrient_carbon_trade` | `host_c_export_mg?, soil_p_mg_kg?, exchange_rate_p_per_c?` | Biological-market stoichiometry solver for Arbuscular (AM) & Ectomycorrhizal (ECM) symbioses (trading host hexose carbon for soil orthophosphate/ammonium) and legume–Rhizobium O₂-buffered leghemoglobin Biological N₂ Fixa. |
| `qualia.microbiology.evaluate_chemolithoautotrophic_redox_tower_energetics` | `e_acceptor_v?, e_donor_v?, electrons_transferred?` | Computes non-standard-state ΔG catabolic/anabolic yields across the Microbial Redox Tower (methanogens, sulfate reducers, anammox, iron/sulfur oxidizers, hydrothermal-vent & subsurface extremophiles). |

## Notes

Invoke via `capability.invoke` inside `synth_produce_present` or inspect typed QUDT v3.5.3 bounds and binary workspace handles (`Rgba`, `Mesh`, `.10d` `HOLO 0x0306`, `.q42` CBOR-LD `0xD9 0x05 0x01`, `.emf`, `.m64`) via `synth_operation_contracts`.

Back to [README.md](README.md) · contract [../AGENTS.md](../AGENTS.md)
