// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::{
    load_and_verify_toolchain_pins, wellfair_human_anatomy_atlas_preset_json,
    ColabHardwareProfile, COLAB_WAVE_SCHEMA_V2, COLAB_WAVE_STAGES,
};
use serde_json::{json, Value};

/// Catalog of supported Google Colab Ultra heavy-compute burst routines with decision guidance.
pub fn routines_catalog_json() -> Value {
    let pins_val = load_and_verify_toolchain_pins()
        .map(|p| serde_json::to_value(p).unwrap_or(Value::Null))
        .unwrap_or(Value::Null);

    json!({
        "schema": "synth.colab-routines/v1",
        "wave_protocol": COLAB_WAVE_SCHEMA_V2,
        "decision_matrix": {
            "complex_topology_cavities_and_open_surfaces": "trellis2_image_to_3d (or trellis2_multiview_to_3d when 2..4 views exist)",
            "retexture_existing_synth_vibe_mesh_or_clean_cad_surface": "hunyuan3d_shape_and_pbr (pass mesh_path + image_path with mode='pbr_only' to bake delighted 4K PBR maps onto an existing Synth mesh, or mode='shape_and_pbr' for full DiT generation)",
            "articulated_or_multi_part_scene_assembly_aref_inst": "partcrafter_decompose_3d (decomposes a concept image or mesh into distinct semantic part nodes -> Synth Mode-A Archetype .10d + Mode-B instances/*.10d AREF/INST)",
            "automatic_skeletal_rigging_and_skinning_skl1_klod": "unirig_auto_skeleton (predicts kinematic bone tree + per-vertex skinning weights -> .10d SKL1/SKL2 + KLOD0..KLOD3)",
            "online_or_massive_ontology_to_q42_derivative": "ontology_compile_q42 (runs QualiaDB/Synth CLI on 83 GB High-RAM + NVMe /content/scratch to fetch online OWL/RDF/N3 or BioPortal acronym, refactor, and compile into verified .q42 + _refs.ttl + _shapes.shacl.ttl + _rules.n3)",
            "domain_3d_master_wave": "6-stage NVMe->Drive checkpointed wave on Profile A (NVIDIA CUDA/Vulkan) for Biosphere, Made-World, Cosmos, and Priority #1 Wellfair Human Anatomy Atlas (`KLOD0..KLOD3`, `SSM`, chromophore `.emf` v4, `.m64`)",
            "ontology_factory_wave": "6-stage NVMe->Drive checkpointed wave on Profile B (~83 GB High-RAM CPU) for Bio2RDF/BioPortal/legislation/GIS -> sharded .q42 + .qar (never wastes A100 Compute Units)",
            "multiscale_sim_bake_wave": "6-stage L0-L6 continuum bake (Profile A) or pure dense OpenXLA L6QuantumPhysics tensor batch (Profile C Google TPU)",
            "model_vault_p64_wave": "6-stage .p64 model vault quantization and integrity sealing"
        },
        "routines": [
            {
                "id": "trellis2_image_to_3d",
                "title": "Microsoft TRELLIS.2-4B Single-Image to 3D O-Voxel & 4K PBR",
                "model_id": "microsoft/TRELLIS.2-4B",
                "model_license": "MIT",
                "when_to_use": "Best for complex non-manifold/open-surface topology, internal cavities, botanical foliage, perforated anatomy, and volumetric O-Voxel + 4K PBR generation from a single reference image.",
                "recommended_gpu": "NVIDIA A100 (40GB/80GB) or NVIDIA L4 (24GB)",
                "min_vram_gib": 24,
                "inputs": ["image_path (under SYNTH_INPUT_ROOT, <= 32 MiB)"],
                "outputs": ["output.glb", "output.ovoxel.json (multi-segment M64HoloRecord clusters + VOX0 DAG nodes)", "receipt.json"],
                "local_handoff": "convert_3d_with_provenance -> {stem}-archetype.10d (HOLO 0x0306 + CBLD + PROV) + {stem}-provenance.n3 + manifest.q42.yaml (L0-L6) + .synth/changelog.json"
            },
            {
                "id": "trellis2_multiview_to_3d",
                "title": "Microsoft TRELLIS.2-4B Multi-View (2..4 Images) to 3D O-Voxel & 4K PBR",
                "model_id": "microsoft/TRELLIS.2-4B",
                "model_license": "MIT",
                "when_to_use": "Best when 2..4 orthographic or multi-angle reference views exist and strict 3D silhouette/proportion fidelity is required alongside O-Voxel volumetric field extraction.",
                "recommended_gpu": "NVIDIA A100 (40GB/80GB) or NVIDIA L4 (24GB)",
                "min_vram_gib": 24,
                "inputs": ["image_paths (2..=4 images under SYNTH_INPUT_ROOT, each <= 32 MiB)"],
                "outputs": ["output.glb", "output.ovoxel.json", "receipt.json"],
                "local_handoff": "convert_3d_with_provenance -> {stem}-archetype.10d (HOLO 0x0306 + CBLD + PROV) + {stem}-provenance.n3 + manifest.q42.yaml (L0-L6) + .synth/changelog.json"
            },
            {
                "id": "hunyuan3d_shape_and_pbr",
                "title": "Tencent Hunyuan3D-2.1 Decoupled DiT Shape Generation & Delighted PBR Texture Baking",
                "model_id": "tencent/Hunyuan3D-2.1",
                "model_license": "Apache-2.0",
                "when_to_use": "Best for (1) mode='pbr_only': baking delighted 4K PBR albedo/normal/roughness/metallic maps onto an existing parametric Synth .vibe mesh (`mesh_path`), or (2) mode='shape_and_pbr': crisp hard-surface/organic watertight shape generation with illumination-invariant PBR maps.",
                "recommended_gpu": "NVIDIA A100 (40GB/80GB) or NVIDIA L4 (24GB)",
                "min_vram_gib": 20,
                "inputs": ["image_path (reference appearance image)", "optional mesh_path (.glb/.obj under SYNTH_INPUT_ROOT when mode='pbr_only')"],
                "outputs": ["output.glb", "receipt.json"],
                "local_handoff": "convert_3d_with_provenance -> {stem}-archetype.10d (HOLO 0x0306 + MAT1 PBR + CBLD + PROV) + {stem}-provenance.n3 + manifest.q42.yaml (L0-L6) + .synth/changelog.json"
            },
            {
                "id": "partcrafter_decompose_3d",
                "title": "PartCrafter / HoloPart Compositional Multi-Part 3D Decomposition (Two-Tier AREF/INST)",
                "model_id": "wgsxm/PartCrafter",
                "model_license": "MIT",
                "when_to_use": "Best for machinery, furniture, buildings, or articulated assemblies that must be decomposed into N distinct semantic sub-parts (`target_parts`: 2..64) so Synth's converter seals Mode-A Archetype `.10d` + Mode-B `instances/*.10d` (`AREF`/`INST` PGA motor transforms) instead of a monolithic triangle soup.",
                "recommended_gpu": "NVIDIA A100 (40GB/80GB) or NVIDIA L4 (24GB)",
                "min_vram_gib": 24,
                "inputs": ["image_path or mesh_path (under SYNTH_INPUT_ROOT)", "optional target_parts (2..=64, default 8)"],
                "outputs": ["output.glb (multi-node hierarchical glTF 2.0 scene)", "output.parts.json", "receipt.json"],
                "local_handoff": "convert_3d_with_provenance -> Mode-A {stem}-archetype.10d + Mode-B instances/*.10d (AREF/INST) + {stem}-provenance.n3 + manifest.q42.yaml (L0-L6)"
            },
            {
                "id": "unirig_auto_skeleton",
                "title": "UniRig / RigAnything Autoregressive Skeletal Hierarchy & Skinning Weight Prediction",
                "model_id": "VAST-AI-Research/UniRig",
                "model_license": "MIT",
                "when_to_use": "Best when a static 3D mesh (`mesh_path`) of a creature, human, plant, or articulated mechanism needs an automatic topological bone hierarchy and per-vertex skinning weights (`JOINTS_0`, `WEIGHTS_0`) for `.10d` `SKL1`/`SKL2` and `KLOD0`..`KLOD3`.",
                "recommended_gpu": "NVIDIA L4 (24GB) or NVIDIA A100 (40GB/80GB)",
                "min_vram_gib": 16,
                "inputs": ["mesh_path (.glb/.obj under SYNTH_INPUT_ROOT)", "optional max_joints (2..=256, default 64)"],
                "outputs": ["output.glb (rigged glTF 2.0 with skin + joints + weights)", "output.skeleton.json", "receipt.json"],
                "local_handoff": "convert_3d_with_provenance -> {stem}-archetype.10d (HOLO 0x0306 + SKL1/SKL2 + CBLD + PROV) + {stem}-provenance.n3 + manifest.q42.yaml"
            },
            {
                "id": "ontology_compile_q42",
                "title": "QualiaDB / Synth CLI High-RAM (83 GB) Online Ontology Fetch, OWL Refactoring & .q42 Compilation",
                "model_id": "qualia-core-db/q42-compiler",
                "model_license": "CC-BY-NC-ND-4.0",
                "when_to_use": "Best for fetching large online ontologies (via `source_url` or BioPortal `acronym` such as FMA, CHEBI, GO, ENVO, SNOMED) or local multi-GB RDF/OWL/N3 dumps and running the Linux `synth` / QualiaDB CLI on Colab's 83 GB System RAM + NVMe `/content/scratch` to produce the canonical `.q42` derivative (`{out_q42}`, `_refs.ttl`, `_shapes.shacl.ttl`, `_rules.n3`).",
                "recommended_gpu": "Colab High-RAM CPU Runtime (~83 GB System RAM + NVMe /content/scratch)",
                "recommended_hardware_profile": "profile_b_high_ram_cpu",
                "min_vram_gib": 0,
                "inputs": ["acronym (BioPortal), source_url (online OWL/RDF/TTL/N3 URL), or source_path (under SYNTH_INPUT_ROOT)"],
                "outputs": ["{out_q42} (or {stem}-root.q42 + {stem}-0000.q42 shard set)", "_refs.ttl", "_shapes.shacl.ttl", "_rules.n3", "receipt.json"],
                "local_handoff": "verify_volume_set_from_root / Q42 header & SHA-256 verification -> SYNTH_OUTPUT_ROOT + optional daemon_graph ingestion"
            }
        ],
        "waves": [
            {
                "id": "domain_3d_master_wave",
                "protocol": COLAB_WAVE_SCHEMA_V2,
                "title": "6-Stage Multi-Resolution 3D Open Master + Holographic .10d v2 / .hmc Wave",
                "recommended_hardware_profile": "profile_a_nvidia_gpu_cuda_vulkan",
                "supported_hardware_profiles": ["profile_a_nvidia_gpu_cuda_vulkan"],
                "stages": COLAB_WAVE_STAGES,
                "checkpoint_mode": "atomic_nvme_scratch_to_drive",
                "presets": ["wellfair_human_anatomy_atlas"]
            },
            {
                "id": "ontology_factory_wave",
                "protocol": COLAB_WAVE_SCHEMA_V2,
                "title": "6-Stage Native QualiaDB 83 GB High-RAM Ontology Factory (.q42 / .qar)",
                "recommended_hardware_profile": "profile_b_high_ram_cpu",
                "supported_hardware_profiles": ["profile_b_high_ram_cpu", "profile_a_nvidia_gpu_cuda_vulkan"],
                "stages": COLAB_WAVE_STAGES,
                "checkpoint_mode": "atomic_nvme_scratch_to_drive",
                "presets": ["wellfair_human_anatomy_atlas"]
            },
            {
                "id": "multiscale_sim_bake_wave",
                "protocol": COLAB_WAVE_SCHEMA_V2,
                "title": "6-Stage Multi-Scale Physics (L0-L6) & Chromophore/Density Bake Wave",
                "recommended_hardware_profile": "profile_a_nvidia_gpu_cuda_vulkan",
                "supported_hardware_profiles": ["profile_a_nvidia_gpu_cuda_vulkan", "profile_b_high_ram_cpu", "profile_c_google_tpu_openxla"],
                "tpu_profile_c_constraint": "Admits pure dense OpenXLA / L6QuantumPhysics tensor contractions only (no CUDA/Vulkan/RAY_QUERY)",
                "stages": COLAB_WAVE_STAGES,
                "checkpoint_mode": "atomic_nvme_scratch_to_drive",
                "presets": ["wellfair_human_anatomy_atlas"]
            },
            {
                "id": "model_vault_p64_wave",
                "protocol": COLAB_WAVE_SCHEMA_V2,
                "title": "6-Stage Local AI Vault (.p64) Quantization & Integrity Sealing Wave",
                "recommended_hardware_profile": "profile_a_nvidia_gpu_cuda_vulkan",
                "supported_hardware_profiles": ["profile_a_nvidia_gpu_cuda_vulkan", "profile_b_high_ram_cpu", "profile_c_google_tpu_openxla"],
                "stages": COLAB_WAVE_STAGES,
                "checkpoint_mode": "atomic_nvme_scratch_to_drive"
            }
        ],
        "presets": {
            "wellfair_human_anatomy_atlas": wellfair_human_anatomy_atlas_preset_json()
        },
        "hardware_profiles": {
            "profile_a_nvidia_gpu_cuda_vulkan": {
                "title": ColabHardwareProfile::ProfileANvidiaGpuCudaVulkan.display_title(),
                "accelerators": ["NVIDIA A100 40GB/80GB (Tensor Cores)", "NVIDIA L4 24GB (Tensor + RT Cores)"],
                "features": ["cuda", "wgsl-forge-cuda", "coopmat", "vulkan RAY_QUERY", "nvml"],
                "admitted": ["trellis2_*", "hunyuan3d_shape_and_pbr", "partcrafter_decompose_3d", "unirig_auto_skeleton", "domain_3d_master_wave", "multiscale_sim_bake_wave", "model_vault_p64_wave"]
            },
            "profile_b_high_ram_cpu": {
                "title": ColabHardwareProfile::ProfileBHighRamCpu.display_title(),
                "resources": "~83 GB System RAM + NVMe /content/scratch",
                "admitted": ["ontology_compile_q42", "ontology_factory_wave", "model_vault_p64_wave"],
                "refused": ["trellis2_*", "hunyuan3d_shape_and_pbr", "partcrafter_decompose_3d", "unirig_auto_skeleton", "domain_3d_master_wave", "CUDA/Vulkan/RAY_QUERY"],
                "note": "Recommended for multi-GB Bio2RDF/BioPortal/legislation/GIS .q42 compilation so A100 GPU Compute Units are never wasted."
            },
            "profile_c_google_tpu_openxla": {
                "title": ColabHardwareProfile::ProfileCGoogleTpuOpenxla.display_title(),
                "resources": "Google TPU v5e / v6e Trillium (OpenXLA-Only)",
                "admitted": ["multiscale_sim_bake_wave (L6QuantumPhysics / OpenXLA dense batch only)", "model_vault_p64_wave (OpenXLA pre-compute only)"],
                "refused": ["All 3D generation", "domain_3d_master_wave", "Etalon Vulkan RAY_QUERY", "nvdiffrast", "O-Voxel", "CUDA", "ontology_compile_q42", "ontology_factory_wave"]
            }
        },
        "toolchain_bundle": pins_val,
    })
}
