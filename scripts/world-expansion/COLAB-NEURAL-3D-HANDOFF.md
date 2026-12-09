# Colab Ultra Neural PBR 3D World Expansion — Session Handoff & Remaining Work

**Date:** 2026-12-09  
**Copyright (c) 2026 Timothy Charles Holborn** — `CC BY-NC-ND 4.0` + Permissive Commons (`UDHR Art. 27(2)` / `ICESCR Art. 15(1)(c)`).  
**External 3D Synthesis:** `tencent/Hunyuan3D-2.1` (`Apache-2.0`, Shape + 2K PBR Albedo/Metallic/Roughness) + `BRIA-RMBG-2.0` background removal + automatic largest-component floating-debris stripping -> sealed to Holographic `.10d` v2 (`HOLO 0x0306` + `PRV1` + `CBLD` + `manifest.q42.yaml` + `output-provenance.n3`).

---

## 1. Completed & Sealed Work (Ready on Disk & Integrated)

### Track 1 — Real Surveyed OpenStreetMap (`ODbL-1.0`) Precincts & Fleet Gate (`266 / 266 PASS`)
- All **`95`** geocoded Australian landmarks, parliament precincts, university quadrangles, convention centres, harbour wharves, regional showgrounds, and national highway corridors compiled from real surveyed OpenStreetMap `0.6` vector data (`C:\github\synth\scripts\world-expansion\osm-cache\`).
- All **`20`** standalone non-precinct kits, trams, ferries, and biome terrains repaired (`0` parent-child gap failures, down from `135`).
- All **`14`** `TQ-01` eucalypt/tropical trees upgraded with 4-cluster botanical contrast.
- All **`266 / 266`** standalone repositories pass `verify_expansion_repos.py`, `verify_pass3_polish.py`, and `verify_refinement_quality.py` (`TP07_GATE pass=true`, `131` pre-existing repos untouched).

### Track 2 — Completed Neural PBR 3D Models (`53 / 148`, All Sealed as Holographic `.10d` v2)
Every completed model is saved under `C:\github\synth\production\colab-neural\<slug>\` AND integrated into its own repository under `C:\github\eco-intent\<slug>\neural-10d-v2\` or `C:\github\poiesis\<slug>\neural-10d-v2\`, AND published to `C:\github\webizen-website\production\world-expansion-neural\` + `/atlas/world-expansion.html`:

- **Buddy & All 4 Personal Era Vehicles (`5 / 5` Complete):**
  `canis-lupus-familiaris-border-collie` (Buddy), `peugeot-306-cabriolet-red`, `subaru-liberty-wagon-1996-white`, `volvo-xc70-2006-grey`, `audi-a4-avant-2009-silver`.
- **Priority Australian Camping & Bushland Birds (`24` Complete):**
  `gymnorhina-tibicen` (Australian Magpie), `malurus-cyaneus` (Superb Fairy-wren), `corvus-coronoides` (Australian Raven / Crow), `strepera-graculina` (Pied Currawong), `ptilonorhynchus-violaceus` (Satin Bowerbird), `platycercus-elegans` (Adult Crimson Rosella), `platycercus-eximius` (Eastern Rosella), `trichoglossus-moluccanus` (Rainbow Lorikeet), `eolophus-roseicapilla` (Galah), `cacatua-galerita` (Single-bird Sulphur-crested Cockatoo), `cacatua-leadbeateri` (Major Mitchell's Cockatoo), `callocephalon-fimbriatum` (Gang-gang Cockatoo), `dacelo-novaeguineae` (Laughing Kookaburra), `alisterus-scapularis` (Australian King-Parrot), `grallina-cyanoleuca` (Magpie-lark / Peewee), `rhipidura-leucophrys` (Willie Wagtail), `podargus-strigoides` (Tawny Frogmouth), `menura-novaehollandiae` (Live Superb Lyrebird), `cygnus-atratus` (Black Swan), `pelecanus-conspicillatus` (Australian Pelican), `aquila-audax` (Wedge-tailed Eagle), `alectura-lathami` (Australian Brush-turkey), `anas-superciliosa` (Pacific Black Duck), `antigone-rubicunda` (Brolga).
- **Australian Marsupials, Monotremes & Canids (`10` Complete):**
  `phascolarctos-cinereus` (Koala), `trichosurus-vulpecula` (Common Brushtail Possum with joey), `pseudocheirus-peregrinus` (Common Ringtail Possum), `tachyglossus-aculeatus` (Short-beaked Echidna), `osphranter-rufus` (Red Kangaroo), `macropus-giganteus` (Eastern Grey Kangaroo), `petaurus-breviceps` (Sugar Glider), `petauroides-volans` (Greater Glider), `antechinus-agilis` (Agile Antechinus), `canis-dingo` (Dingo).
- **Native Flora & Invertebrates (`14` Complete):**
  `acacia-dealbata`, `angophora-costata`, `araucaria-cunninghamii`, `archontophoenix-cunninghamiana`, `brachychiton-populneus`, `agrotis-infusa`, `amegilla-bombiformis`, `amegilla-cingulata`, `anax-papuensis`, `anoplognathus-pallidicollis`, `archimantis-latistyla`, `austracantha-minax`, `austrolestes-annulosus`, `caedicia-simplex`.

---

## 2. Remaining Work for the Next Colab L4 / A100 Session

### A. Remaining `95` Photo-Backed Species & Vehicles
The batch orchestrator `C:\github\synth\scripts\world-expansion\run_colab_fleet_batch.py` automatically skips all `53` already-converted models and will resume right at **`calyptorhynchus-banksii` (Red-tailed Black Cockatoo)**, continuing through the remaining `95` photo-backed Australian reptiles, frogs, mammals, birds, insects, fungi, wildflowers, and eucalypts.

### B. Optional Visual QA Polish Re-Runs (`4` Models)
During visual inspection of `preview_pbr.png`, four earlier models can be polished in a quick follow-up pass by swapping their Wikimedia reference photo and clearing `colab-neural/<slug>`:
1. `amegilla-cingulata` (Blue-banded Bee) — old reference was a cluttered background crop.
2. `callocephalon-fimbriatum` (Gang-gang Cockatoo) — old reference was a female/cropped branch view; swap for a clean full-body male with scarlet wispy crest.
3. `cacatua-leadbeateri` (Major Mitchell's Cockatoo) — old reference was a head/chest portrait; swap for a full-body perched shot.
4. `gymnorhina-tibicen` (Australian Magpie) — generated before our largest-component floating-debris stripper was enabled (has 4 tiny grass flecks near the feet; re-running with the current worker strips them cleanly).

### C. Optional `TRELLIS.2-4B` O-Voxel + `UniRig` Skeletal Rigging Pass
- `TRELLIS.2-4B` (`o_voxel`, `cumesh`, `flex_gemm`, `nvdiffrast`) requires an `HF_TOKEN` saved in Colab Secrets after accepting Meta's `facebook/dinov3-vitl16-pretrain-lvd1689m` gate on HuggingFace.
- Once skeletal rigging (`unirig_auto_skeleton`) is run on the hero fauna (Buddy, Magpie, Fairy-wren, Currawong, Possums, Koala, Kangaroo, Dingo, Rosellas, Lorikeet, Bowerbird, Cockatoo), export `SKL1/SKL2` into their `.10d` v2 archetypes for live Webizen World animation.

### D. Publishing Individual New `eco-intent` / `poiesis` Repositories to GitHub
- `54` pre-existing `eco-intent` repos and `77` pre-existing `poiesis` repos (`131` total) already have individual `.git` histories under `intenteco` / `qualia-poiesis`.
- The newly generated TW expansion folders (`158` in `eco-intent`, `117` in `poiesis`, including `ptilonorhynchus-violaceus`) do not have `.git` initialized yet — batch-initializing and creating their individual GitHub repos under `intenteco` and `qualia-poiesis` can be done in a dedicated publication pass once the remaining `95` neural models finish.

---

## 3. Exact Resume Procedure (Next L4 24GB or A100 40/80GB Session)

1. Connect Colab to **NVIDIA L4 (`24 GB`)** or **NVIDIA A100 (`40/80 GB`)**.
2. Run the two bootstrap cells (`Cell 49` installs `transformers==4.49.0`, `diffusers==0.32.2`, `pytorch-lightning`, `rembg`, `fast-simplification`, `pymeshlab`, `xatlas`, `trimesh`, `cloudflared`, patches `Hunyuan3D-2.1`, and compiles `custom_rasterizer` with `-std=c++20`; `Cell 50` loads the VRAM-swapping `Hunyuan3D-2.1` server + `cloudflared` tunnel; `Cell 52` wraps `run_job_bg` with `gc.collect()` + `malloc_trim(0)`).
3. Copy the printed `NEW_L4_TUNNEL_URL` into `ENDPOINT` in `C:\github\synth\scripts\world-expansion\run_colab_fleet_batch.py` (and `synth_colab(action="configure")`).
4. Run locally:
   ```powershell
   python -u "C:\github\synth\scripts\world-expansion\run_colab_fleet_batch.py"
   ```
   Progress checkpoints after every model to `C:\github\synth\production\colab-neural\fleet_batch_state.json`.
