# TASK: Synthesize Living-World Habitat Hypermedia Containers (`.hmc`)

Use this file as the producer prompt. It replaces gumtree-only templates that invented `InstanceState64`, per-asset WGSL, and GPU spline-sweep regimes. Those are not catalog morphisms.

Producer: Synth `C:\github\synth\target-prod\debug\synth.exe` (150 morphisms).
Studio libraries: `C:\github\hypermedia-production`.
Codecs / `.10d` / `.emf` / `.m64` / `.q42`: QualiaDB.
Runtime: QualiaPortal / Etalon (built-in compute + draw; do not emit standalone `.wgsl` per asset).
Do not rebuild or kill `target-studio`. Do not invent morphism IDs. Unknown argument keys fail closed.

Read `C:\github\synth\AGENTS.md` and `C:\github\synth\vendor\grok\skills\synth-studio\SKILL.md` before producing.
Species process (RDF index, bookmarks, one HMC, root/wind, present/review): `C:\github\ecopunk\docs\planning\tech\assets\species-artifact-process.md`.

---

## 1. Objective

Produce parametric, reviewable `.hmc` packages for the **entire living-world habitat**, not only eucalypts. The served scene is `webizen.native-world/v1` at `C:\github\webizen-website\production\lush-woodland\scene.json` (**77 assets**, 889 ecology placements, 957 instance records). Native material groups live beside it in `production/native-world/`. Understorey prototypes are in `production/aaa-instancing/` and `production/aaa-environment/`.

Each asset is a VibeScript recipe that calls admitted `hypermedia.*` / `qualia.species.*` morphisms, seals `.10d` (and sibling `.emf` / `.m64` / `.q42` when those morphisms apply), and lands in the scene manifest with MAT1 colour `[1,1,1,1]` as a multiplier.

Visual review is mandatory: `synth preview` front / side / three-quarter PNGs. A file existing, HTTP 200, or a triangle count is not a review.

---

## 2. Catalog vs invented (fail closed)

| Intent in the old gumtree brief | Call this |
|---|---|
| Taxonomic / anatomical graph | `qualia.species.assemble_corpus` → sealed `.q42` |
| Pipe-model / Murray-law skeleton | `hypermedia.manifold.fspm_vascular_grow` (`generations` 1..=6, `r_parent^3 = Σ r_child^3`) |
| Whole tree / bark wedge / flower / leaf | `hypermedia.manifold.compile_botanical_organ_10d` scales **1..=4** |
| Trunk / bough sweep | `hypermedia.manifold.sweep_assembly_profile` or `extrude` along a 3D spine |
| Root flare / lignotuber | `revolve` + `loft` + `boolean_3d` + `evaluate_field` (`expression=clay`) |
| Falcate leaf sprig | `locus.spline` / `construct` → `extrude` / `solidify` → `compile_10d_pbr` |
| Crown clusters (open, air-gapped) | `instance_on_points` + `realize_instances`; then `simplify` for mid/far LOD |
| Spectral / chlorophyll / RF field | `hypermedia.electromagnetics.compile_emf` (durable `.emf`, not a `.10d` cell dump) |
| Matter bricks / terrain | `hypermedia.geodesy.sculpt_terrain`, `compile_m64`, `verify_m64` |
| PBR albedo / bark / metal / canvas | `surface.synthesize_maps`, `unwrap_slim`, `bake_pbr_materialx`, `compile_10d_pbr` |
| Wind / pose / NLA | `kinetics.step_island_xpbd`, `evaluate_nla_channelbag`, `interpolate_motor_fti` |
| Ontology pin pick | `discourse.query_anatomical_ontology_pin` |
| Scene instances | `scene.json` `instances` / Hamilton quaternion records — **not** a 64-byte `InstanceState64` morphism |

Do **not** emit:

- `InstanceState64` as a catalog type
- Per-asset `.wgsl` / compute spline-sweep shaders
- Dense spherical “broccoli” crowns
- New `hypermedia.*` names
- Parallel colour formats (native colour is EMF spectrum-area / MAT1 / SurfaceReading)

Life-stage and phenotype variation uses **admitted arguments plus scene instances**:

- Botanical: `species_id`, `stage` (`seedling` \| `sapling` \| `mature` \| `ancient`), `peel_01`, `anthesis_01`, FSPM `turgor_kpa` / `gdd_accumulated` / `branch_angle_deg`
- Manufactured / ecology: per-instance translation, Hamilton rotation, scale in `scene.json`
- Stress (wind lean, drought drop, fire char, epicormic) is VibeScript state + EMF / NLA, not a new GPU regime

Etalon already owns Parallel Transport Frame sweeps, indexed indirect draw, and volumetric `.10d` / `.emf` load. Bind pipeline archetypes by **sealing the right containers**, not by shipping shaders.

---

## 3. Habitat inventory (all of it)

Served lush-woodland `totals.assets = 77`. Groups:

### A. Manufactured camp (keep full detail)

- **Passat B7** — `car-passat-b7--{gold,glass,chrome,trim,rubber,brake,alloy,red,lamp,plate,lamp-interior,projector,roofbox-base,roofbox}`
- **Vintage wind-up camper** — `vintage-windup-camper--{chassis,rubber,enamel,chrome,ochre,olive,roof,canvas,screen,canvas-seam,screen-wire,step,steel,canvas-roof,red-lens,amber-lens}`
- **Solar** — `solar-array-three--{backing,panel,aluminium,cell-line,rubber}` and `solar-array-two--*`
- **Starlink Mini** — `starlink-mini--{dish-back,dish-front,backing,mount,rubber,aluminium}`

Produce with `locus.construct` / `spline` / `revolve` / `loft` / `extrude` / `boolean_3d` / `bevel` / `inset` / `solidify`, or `import_mesh` of a retained GLB, then `compile_10d_pbr`. Glass, chrome, canvas, rubber, and PV cells get distinct `synthesize_maps` / BSDF closures (`principled_v2`). Solar cells and Starlink dish also get a sibling `.emf` (`compile_emf`) for optical / RF field, then `verify_emf`.

### B. Site furniture and sculptures

- `canopy--{limestone,timber,bronze}`
- `tidal-vessel--{limestone,verdigris,bronze}`
- `memory-frond--{limestone,bronze,leaf}`
- `footbridge--{bridge-heartwood,bridge-timber,patinated-bronze,pale-limestone}`
- `observatory--{pale-limestone,patinated-bronze,shadow-metal,receiver-ceramic}`
- `biology--{pale-limestone,helix-teal,shadow-metal,helix-gold}`

Same CAD path. Heartwood / timber may reuse botanical scale-2 bark-wedge maps. Helix is CAD, not `compile_vertebrate_anatomy_10d` (that morphism is an ellipsoid scaffold).

### C. Terrain and water

- `habitat-terrain` (lush-woodland) and native-world `terrain--{high-ridge,upland,grassland,river-bank}`
- River top-faces stay on the native water pass (`set_water_geometry` / `set_water_surface`), not a mesh substitute

`geodesy.sculpt_terrain` + `erode_geomorphic_heightfield` + `compile_m64` / `verify_m64`. Optional `kriging_variogram_morphometry` when WGS84 points exist. Catchment is a fictional editorial landscape unless a receipt says otherwise.

### D. Woodland eucalypts (parametric species, not only GLB LOD)

Current served trees are prototype meshes:

- `prototype-eucalyptus-lush-near` (7 instances)
- `prototype-eucalyptus-lush-mid` (279 instances)

Native-world still has material-split `eucalyptus--*` / `eucalyptus-far--*` (QEM 40k / 8k). Those remain valid LOD fallbacks.

**Upgrade path (this is the gumtree work, using real morphisms):**

1. `qualia.species.assemble_corpus` for the taxon (`eucalyptus-camaldulensis` river red gum and/or `corymbia-aparrerinja` ghost gum / `eucalyptus-melliodora` yellow box). Corpus holds sources, assertions, conflicts, gaps.
2. `hypermedia.manifold.fspm_vascular_grow` for the woody skeleton (Murray cubic radius conservation, turgor, GDD phenology). `branch_angle_deg` in 5..=85 (use 35–65 for eucalypt forks).
3. `hypermedia.manifold.compile_botanical_organ_10d`:
   - `scale:1` whole organism (`stage`: seedling / sapling / mature / ancient)
   - `scale:2` stem / bark / cambium / xylem wedge (`peel_01` for decorticating ribbons vs basal stocking)
   - `scale:3` floral / operculum / gumnut (`anthesis_01`)
   - `scale:4` falcate isobilateral leaf venation / stomata (`peel_01`)
   - `species_id` non-empty; default kernel species is `corymbia-aparrerinja`
   - optional `emit_emf_qac:true` for paired `.emf` v4 + `.qac` v1
4. Compose an open crown: FSPM terminals → `instance_on_points` of scale-4 leaf sprigs. Void fraction 45–65% (air-gapped sub-crowns). `simplify` for mid (`~8k`) and far; keep a near unsimplified hero.
5. Root flare / lignotuber: `revolve` of a buttress profile, `boolean_3d` union onto the trunk, `evaluate_field` clay for flute harmonics. Do not invent a new radial formula morphism; encode the profile as revolve points.
6. Seal each part with `compile_10d_pbr` (albedo from `synthesize_maps` or photograph + `camera_*`). Package one `.hmc` per organ or one mixed-kind `.hmc` with named files.

Life stages (map onto `stage` + FSPM + instances, not `ontogenetic_age_norm`):

- **seedling / sapling** — `stage:"seedling"` or `"sapling"`, FSPM `generations` 1–2, juvenile opposite/ovate via scale-4, lignotuber swell on the root boolean
- **pole** — `stage:"sapling"` or early `"mature"`, stronger apical `base_length`, self-prune lower instances
- **mature woodland** — `stage:"mature"`, spreading boughs, open sub-crowns, basal flare
- **ancient / veteran** — `stage:"ancient"`, `peel_01` high, heartwood hollow as `mesh_to_sdf_brick` cavity then `boolean_3d` difference, epicormic clumps as extra trunk instances

Height 4 m mallee → 45 m forest is instance `scale` plus FSPM `base_length` / `base_radius`. Wind lean is instance rotation plus `kinetics` motors.

### E. Understorey ecology (required; currently prototype GLBs)

- `prototype-grass-near`, `prototype-grass-mid`
- `prototype-shrub-branches`, `prototype-shrub-leaves`
- `prototype-bank-rock-near`, `prototype-bank-rock-mid`
- `prototype-leaf-litter`

Rebuild as parametric:

- Grass: `locus.construct` blade profile → `extrude` / `solidify` → `instance_on_points` on terrain samples
- Shrub: FSPM `generations` 2–3 + scale-4 leaves, denser than eucalypt
- Rocks: `evaluate_field` clay on a hull / `sdf_brick_to_mesh`, `geodesy.compile_m64` strata
- Litter: instanced scale-4 leaves with high peel, low height, random yaw

Keep near/mid LODs. Do not QEM-strip foliage into sticks.

---

## 4. Container payloads (honest)

### A. Semantic graph (`.q42`)

`qualia.species.assemble_corpus` with `corpus` record or `"corpus.q42"`. Botanical organs also emit `logic_q42` from `compile_botanical_organ_10d`. Provenance is the produce receipt + QualiaDB ProvenanceSidecar, not a parallel DID minting morphism. `did:q42` locators that already exist on sealed volumes are retained; do not mint unallocated IDs in JSON.

### B. Matter / spectral (`.m64` / `.10d` / `.emf`)

- Mesh organs → `.10d` via `compile_10d` / `compile_10d_pbr`
- Terrain / shell → `.m64` via `geodesy.compile_m64` or `radial_euler` shell
- Optical / RF / chlorophyll dielectric → `.emf` via `compile_emf` (`origin`, `voxel_size`, `grid_dims`, `sources` with `wavelength_nm`). Preview with `render_spectral_slice` / `raymarch_vox0_dda` then `encode_rgba_png`. Verify with `verify_emf`.
- Dense volume fail-closes above `MAX_DENSE_CELLS` (1_048_576)

Wood biomechanics (E, density, damping) live as corpus assertions and kinetics body params, not as invented `.m64` field names.

### C. Behaviour (`VibeScript`)

Hooks already returned by botanical compile (`production_plan_json`, `logic_q42`). Wind: `step_island_xpbd` on bough bodies (low frequency) plus `step_simulation_zone` on leaf points (high frequency). Fire / drought: NLA channelbags and EMF thermal sources; epicormic = extra `instance_on_points` of scale-4 along trunk samples when a pulse flag is set. Do not ship a custom state-machine shader.

---

## 5. Execution on Synth

Binary (this machine):

```powershell
$synth = "C:\github\synth\target-prod\debug\synth.exe"
$stamp = "$(Get-Date -Format 'yyyyMMdd-HHmmss-ffffff')-$PID-$([guid]::NewGuid().ToString('N').Substring(0,8))"
$run = "C:\github\synth\target-prod\runs\$stamp"
```

MCP when connected: `synth__synth_ontology_morphisms`, `synth__synth_operations`, `synth__synth_operation_contracts` (paged; default 40 summaries; pass `category`/`id`/`offset`/`limit`/`detail=full`), `synth__synth_produce_present`, `synth__synth_compile_q42` (Turtle/N3 → create-only `.q42`), QualiaDB `query_sparql` / `ingest_ontology` on the same server. Config: `C:\github\.grok\config.toml` → `target-prod`. Reload `/mcps` if the tool description still says 114 or `synth_operations` overflows.

Steps:

1. `synth operations` — confirm `count=150`, including `compile_botanical_organ_10d`, `fspm_vascular_grow`, `assemble_corpus`, `compile_emf`, `pack_sprite_sheet`.
2. Assemble `.q42` corpus for each taxon.
3. Grow FSPM skeleton; compile botanical scales 1–4 at `stage` seedling, mature, ancient.
4. CAD the camp, sculptures, terrain, understorey.
5. `compile_10d_pbr` + optional `compile_emf` / `compile_m64`.
6. `synth produce --profile files --source <file.vibe> --out "$run.hmc" --export-dir $run --present "$run.html"` (create-only). Two produces of the same source must match SHA-256.
7. `synth preview --asset <file.10d> --out "$run-preview-<stem>"` and **read** the three assumed views.
8. Register in `lush-woodland/scene.json` (and mobile) with instances. GPU `index_count` must equal `authored_triangles * 3`.
9. Manifest: DIDs / `.m64` offsets / VibeScript hooks that **actually exist** on the sealed files.

Envelope ~16 MB per produce. `synthesize_maps` max 1024². FSPM generations 1..=6. Botanical scale 1..=4. Boolean ~50k verts / 100k tris.

---

## 6. Priority order

1. Eucalypt species HMC (corpus + FSPM + scales 1–4 + open crown + near/mid LOD) replacing broccoli / stripped QEM trees.
2. Grass, shrub, rock, litter prototypes → parametric instances.
3. Terrain `.m64` / EMF catchment field.
4. Camper / car / solar / Starlink material and EMF refresh (geometry already full-detail).
5. Furniture / sculptures only if a visual defect is logged.

Work one named `.vibe` per organ or material group. Do not write a new Rust compiler per species.
