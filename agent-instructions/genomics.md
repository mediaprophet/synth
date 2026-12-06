# genomics (8)

Sanctuary-resident pangenomics, epigenetics (5mC/ATAC-seq), CRISPR off-target auditing, and Local Contexts BC biocultural custody.. Find: `synth_find q=genomics`.

**Category:** `[73] genomics` (`https://qualiadb.org/ext/qualia/genomics#`)  
**Object Space:** `PangenomeGraphQ42, EpigeneticProfile, BioculturalArchiveHmc`  
**Owners / Crates:** `Hypermedia/plenum_pillar22_biomed_omics_sanctuary::epigenomics_atac`, `Hypermedia/plenum_pillar22_biomed_omics_sanctuary::indigenous_bc_custody`, `Hypermedia/vol3_pillar14_life_sciences::align_reads_to_variation_pangenome_graph`, `Hypermedia/vol3_pillar14_life_sciences::call_phased_variants_and_structural_rearrangements`, `Hypermedia/vol3_pillar14_life_sciences::design_and_audit_crispr_prime_guide_specificity`, `Hypermedia/vol3_pillar14_life_sciences::infer_single_cell_spatial_transcriptomics_velocity`, `Hypermedia/vol3_pillar14_life_sciences::reconstruct_3d_chromatin_hic_tad_and_epigenome`, `Hypermedia/vol3_pillar14_life_sciences::solve_genome_scale_metabolic_dfba_and_isotope_mfa`

## Morphisms

| ID | Args | Summary |
|---|---|---|
| `qualia.genomics.profile_bisulfite_methylation_atac_chromatin_and_epigenetic_age` | `sanctuary_selfhood_consent?, methylated_reads?, unmethylated_reads?, atac_peak_reads?, atac_background_reads?, chronological_age_yr?` | Profile 5mC/5hmC CpG methylation beta values, ATAC-seq chromatin accessibility fold enrichment, and bounded epigenetic biological age strictly inside Sanctuary Sphere::Selfhood without cloud upload. |
| `qualia.genomics.curate_indigenous_biocultural_genomic_data_custody` | `taxon_iri?, custodian_community_iri?, bc_label_code?, custodian_consent?, benefit_sharing_bps?` | Attach machine-enforceable Local Contexts Biocultural (BC) Notices/Labels and Nagoya-compatible cooperative benefit-sharing triggers to endemic genomic archives with fail-closed community consent. |
| `qualia.genomics.align_reads_to_variation_pangenome_graph` | `read_length_bp?, mismatches?, graph_paths?, kmer_k?` | Pure-Rust minimizer seed-chain-extend (minimap2/Giraffe class) short- and long-read (ONT/HiFi) sequence aligner operating directly over bidirectional Variation Pangenome Graphs (GFA). |
| `qualia.genomics.call_phased_variants_and_structural_rearrangements` | `alt_reads?, total_depth?, base_error_rate?, ploidy?` | Joint haplotype-resolved SNV, indel, Copy-Number Variation (CNV), mobile-element insertion, and chromosomal inversion/translocation caller with long-range read-backed polyploid phasing. |
| `qualia.genomics.infer_single_cell_spatial_transcriptomics_velocity` | `unspliced_u?, spliced_s?, beta_splicing?, gamma_decay?` | Processes scRNA-seq and subcellular Spatial Transcriptomics (MERFISH/Visium mapped directly onto .10d tissue histology): negative-binomial normalization, lineage pseudotime, spliced/unspliced RNA Velocity vectors, and sp. |
| `qualia.genomics.reconstruct_3d_chromatin_hic_tad_and_epigenome` | `genomic_sep_kb?, contact_exponent?, tad_size_kb?` | Polymer-physics restraint solver reconstructing 3D nuclear chromosome territories, CTCF/cohesin loop-extrusion Topologically Associating Domains (TADs), A/B euchromatin-heterochromatin compartments, and CpG methylation /. |
| `qualia.genomics.solve_genome_scale_metabolic_dfba_and_isotope_mfa` | `glucose_uptake_mmol_g_h?, o2_uptake_mmol_g_h?, atp_maintenance?` | Upgrades #368 (single-source max-flow) to full constraint-based Genome-Scale Metabolic Modeling (GEM): Flux Balance Analysis (FBA), Flux Variability Analysis (FVA), enzyme-capacity ecFBA, dynamic multi-species dFBA, and. |
| `qualia.genomics.design_and_audit_crispr_prime_guide_specificity` | `guide_seq?, pam_seq?, off_target_mismatches?` | Evaluates on-target cleavage/prime-editing efficiency and genome-wide bulge-tolerant mismatch Off-Target Safety Profiles across population-diverse pangenomes under strict civilian biosafety screening gates. |

## Notes

Invoke via `capability.invoke` inside `synth_produce_present` or inspect typed QUDT v3.5.3 bounds and binary workspace handles (`Rgba`, `Mesh`, `.10d` `HOLO 0x0306`, `.q42` CBOR-LD `0xD9 0x05 0x01`, `.emf`, `.m64`) via `synth_operation_contracts`.

Back to [README.md](README.md) · contract [../AGENTS.md](../AGENTS.md)
