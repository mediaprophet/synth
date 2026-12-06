# surface (8)

UV, tangents, BSDF, procedural maps, PBR bake, MaterialX, brushes. Find: `synth_find q=surface` (or `uv`, `pbr`, `bsdf`, `mikkt`).

**Crates:** `surface-pbr-studio`, `surface-layered-codecs`, `vector-surface-brush`. QualiaDB `uv_atlas` is reached through `unwrap_slim` `mode=atlas`. Do not invent `hypermedia.surface.uv_atlas`.

## Morphisms

| ID | Args |
|---|---|
| `hypermedia.surface.synthesize_maps` | `side` 8..=1024, `seed`, `tint`, `roughness`, `metallic` → `{colour,normal,orm}` |
| `hypermedia.surface.unwrap_slim` | `mesh`, `iterations` 8..=64, `chart_padding` 0..=0.25, `mode=slim\|atlas` |
| `hypermedia.surface.compute_mikktspace` | `mesh`, optional `uvs` |
| `hypermedia.surface.compile_bsdf_graph` | `closure=principled_v2\|chiang_hair\|fournier_forand_water\|random_walk_sss`, PBR params |
| `hypermedia.surface.sample_procedural_field` | `basis=gabor\|voronoi\|wave\|blackbody\|wavelength` |
| `hypermedia.surface.bake_pbr_materialx` | `mesh`, `resolution`, `samples`, `material_name`, optional `uvs` |
| `hypermedia.surface.expand_procedural_brush` | `stroke_weight`, `bristle_count`, `wetness` |
| `hypermedia.surface.pack_pbr_set` | `colour`, `normal`, `orm` → encoded PNG handles |

## Wave 3C Expansion Morphisms (EMF-First Procedural & Cage Baking, `#283`–`#292`)

All RGB/PBR surface outputs emit a Schema 134 `emf_binding` (Jakob visible-spectrum uplift `(c0, c1, c2)`, `VIS_ONLY` fail-closed on non-visible standpoints unless `epistemic_class=EMPIRICAL|BIOPHYSICAL_PROSPECT`).

| ID | Args |
|---|---|
| `hypermedia.surface.cook_material_graph` | `graph`, `resolution?`, `seed?`, `params?`, `inputs?`, `normal_convention?`, `epistemic_class?`, `emf_standpoint?` |
| `hypermedia.surface.eval_fx_pattern` | `mode=fx_map\|pixel_processor\|value_processor`, `graph`, `resolution?`, `seed?`, `max_steps?` |
| `hypermedia.surface.transcode_sbs_mcmat` | `direction=import\|cook\|export`, `source?`, `graph?`, `graph_name?`, `resolution?`, `params?`, `mesh_maps?` |
| `hypermedia.surface.bake_mesh_maps_cage` | `mesh`, `high_poly?`, `cage?`, `maps`, `resolution`, `samples?`, `max_frontal?`, `max_rear?`, `normal_convention?`, `epistemic_class?`, `emf_standpoint?` |
| `hypermedia.surface.pad_uv_seams` | `image`, `mesh?`, `coverage_mask?`, `mode=dilation\|infinite\|diffusion\|seam_3d`, `radius_px?` |
| `hypermedia.surface.generate_mesh_mask` | `generator=edge_wear\|dirt\|thin_areas\|curvature\|ao\|position_gradient\|direction_gradient\|id_select\|dripping_rust`, `mesh_maps`, `balance?`, `contrast?`, `grunge_amount?`, `micro_height?` |
| `hypermedia.surface.project_3d_pattern` | `mesh`, `source_kind=procedural\|image`, `procedural?`, `image?`, `projection=uv\|triplanar\|planar\|spherical\|cylindrical\|decal`, `resolution`, `scale?`, `mirror_axis?`, `epistemic_class?`, `emf_standpoint?` |
| `hypermedia.surface.height_to_normal` | `height`, `base_normal?`, `overwrite?`, `world_units?`, `surface_size_cm?`, `height_depth_cm?`, `intensity?`, `convention=opengl\|directx` |
| `hypermedia.surface.validate_pbr_albedo` | `base_color`, `metallic?`, `mode=combined\|albedo\|metal`, `albedo_dark_srgb?`, `metal_low_pct?` |
| `hypermedia.surface.export_packed_texture_set` | `channels`, `preset=gltf\|openpbr\|usd_preview_surface\|unreal\|unity_hdrp\|unity_urp\|blender\|godot4\|orm`, `bit_depth=8\|16`, `normal_convention?`, `epistemic_class?`, `emf_standpoint?` |

## Produce-path

### `unwrap_slim`

Flip-avoiding Symmetric Dirichlet / Tutte + local SLIM. Returns `uvs`, `container_10d` (UV01-sealed), SVG chart. Open meshes get a boundary loop; closed meshes start from a spherical chart then SLIM.

- `mode=slim` (default) keeps 1:1 vertex UV01.
- `mode=atlas` calls QualiaDB `uv_atlas::unwrap_atlas_into` (harmonic disk charts, **explicit seams**, may split vertices). Atlas fail-closes when a 1:1 UV01 consume is required.

### `bake_pbr_materialx`

BVH ray-cast AO + world-normal maps, OpenPBR MaterialX, PSD roundtrip. Uses authored `uvs` or auto-`unwrap_slim`; planar XY is last fallback.

`synthesize_maps` max 1024².

Photo → mesh albedo is `hypermedia.manifold.compile_10d_pbr` with `albedo` + `camera_position` ([manifold.md](manifold.md)). UV-space albedo needs `source_10d` from `unwrap_slim`.

Back to [README.md](README.md) · contract [../AGENTS.md](../AGENTS.md)
