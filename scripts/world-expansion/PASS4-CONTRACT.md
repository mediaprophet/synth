# Timeline World & Biosphere — Pass 4 Zero-Gap Contiguity, Articulated Rigging & Visual Polish Contract (`PASS4-CONTRACT.md`)

**Copyright (c) 2026 Timothy Charles Holborn**  
**https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com**  
**License:** Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) + Permissive Commons human-rights obligations (`UDHR Art. 27(2)` / `ICESCR Art. 15(1)(c)`).

---

## 1. Mission & Why Pass 4 Exists

Pass 3 expanded the fleet to **266 standalone 1-model-per-directory repositories** (`115` under `C:\github\poiesis\<slug>\` and `151` under `C:\github\eco-intent\<slug>\`), harvested **183 verified open-licensed reference photo folders** (`136 / 136` organic species with `0` studio fallbacks, plus verified RED Peugeot 306 Cabriolet and SILVER 2009 Audi A4 B8 Avant photos), repaired Buddy's tongue/tail and 85+ fauna meshes, and staged `colab-enrichment-queue.json` v3 (`launched: false`).

Pass 4 eliminates **100% of the remaining 135+ parent-child 3D contiguity & rigging failures** in `verify_pass3_polish.py`, **100% of the 3 chromatic-cluster regressions** in `verify_refinement_quality.py`, and **every visual coachwork/organic render defect** caught during human visual review of Pass 3's PNG plates — bringing all **266 / 266 repositories** to **`0` failures across all three verifiers**.

---

## 2. Non-Negotiable Safety, Privacy & Licensing Invariants

1. **Human-Rights Vocabulary Gate:** Never write the prohibited S-word or self-prefixed S-word anywhere in code, RDF/N3, comments, manifests, or reports. Always use human-rights agreement vocabulary (`human rights`, `human dignity`, `human agency`, `natural person`, `moral and material interests of the author`, `custodianship`, `sanctuary / selfhood`, `Permissive Commons`), and preserve `civics` (people-led) vs `civic` (government).
2. **Strict 1-Model-Per-Directory & `DOM-AX-1` Domain Purity:**
   - Every repository remains self-contained in its own folder under `C:\github\poiesis\<slug>\` (pure manufactured artefacts only) or `C:\github\eco-intent\<slug>\` (pure living organisms or natural landforms/waters only).
   - **Zero scripts** (`.py`, `.ps1`, `.sh`, `.js`, `.ts`, `.rs`, `.toml`) inside `C:\github\eco-intent\**`. All Python generators live strictly in `C:\github\synth\scripts\world-expansion\`.
3. **Privacy Sanitization:** Never copy `Timeline.json` into any repo; never emit raw `ChIJ...` `placeId` strings, `HOME`, `INFERRED_HOME`, `INFERRED_WORK`, or private residential coordinates.
4. **Forbidden Paths & Live Process Safety:**
   - Never modify `C:\github\synth\scripts\world-expansion\references\buddy\**` (hash-locked first-party photos).
   - Never touch `C:\github\webizen-website\**`, `C:\github\synth\src\**`, `C:\github\synth\target\**`, `C:\github\synth\target-studio\**`, `C:\github\anatomy\**`, `C:\github\eco-intent\homo-sapiens\**`, or any of the `131` pre-existing non-expansion asset directories.
   - Never invoke live Google Colab submissions (`launched` must remain `false` while `wellfair_human_anatomy_atlas` runs on Colab Ultra).
   - Never kill live `synth.exe` Studio/MCP daemons or `world_server` (`8800`/`4173`), and never run `git commit` or `git push`.

---

## 3. Root-Cause Fixes Required in Pass 4

### A. Visual & Chromatic Regressions Caught in Pass 3 PNG Review (`TQ-00`)
1. **`volvo-xc70-2006-grey` (`FAIL verify_pass3_polish (2)` + `FAIL verify_refinement_quality`):**
   - **Defect:** Two oversized bright-orange rectangular blocks (`side_repeater_l` and `side_repeater_r`) protrude `0.146 m` out of the front fenders, and the dark body paint merges with the black cladding in `side-view-assumed.png` (`1` chromatic cluster).
   - **Fix:** Make `side_repeater_l` and `side_repeater_r` compact `[0.045, 0.016, 0.008] m` amber repeaters recessed flush (`min_dist <= 0.004 m`) onto `painted_body` behind the front wheel arches; set `painted_body` to authentic metallic slate-grey `[0.38, 0.42, 0.47]`, Cross Country cladding/bumpers to matte charcoal-black `[0.08, 0.08, 0.09]`, headlamps/DRLs to warm ivory `[0.95, 0.92, 0.78]`, taillamps to crimson `[0.78, 0.10, 0.12]`, and window glass to deep tinted teal-blue `[0.10, 0.28, 0.36]` sitting `4 mm` proud of the upper door/pillar recess so every view (`three-quarter`, `side`, `front`, `turnaround`) shows crisp windows and `>= 3` chromatic clusters!
2. **`subaru-liberty-wagon-1996-white` & `audi-a4-avant-2009-silver` (Buried Side Windows):**
   - **Defect:** In Pass 3, widening the upper roof/greenhouse body loft buried the side door windows and rear cargo quarter glass inside the opaque body shell (making the Subaru look like a windowless white van and the Audi look like a solid grey monolith with no windshield or side glass!).
   - **Fix:** Inset the painted upper cabin inner core along the window beltline (`y` from beltline to roof rail) by `25 mm` so the dark tinted teal-blue `[0.10, 0.28, 0.36]` `windshield`, `rear_tailgate_glass`, `front_door_glass_l/_r`, `rear_door_glass_l/_r`, and `cargo_quarter_glass_l/_r` sit cleanly visible on the exterior face between the painted A, B, C, and D pillars (flush within `<= 0.006 m` of their parent door/body frame, bilaterally X-mirrored within `1e-4 m`, zero protruding shards!).
3. **`cygnus-atratus` (Black Swan — `FAIL verify_refinement_quality` + Giant Bubble Wing-Tips):**
   - **Defect:** The white primary flight feathers were lofted as giant translucent round spheres sticking out of the swan's flanks, and dark plumage + red bill yielded only `2` chromatic clusters.
   - **Fix:** Replace those spheres with sleek, flat, tapered opaque-white `[0.95, 0.94, 0.90]` folded primary wing-tip fans (`rx <= 0.025 m` thickness!) tucked neatly against the posterior dorsal-lateral folded wing coverts (`min_dist <= 0.006 m`), pair rich satin-black plumage `[0.07, 0.07, 0.08]` with warm dark-mahogany wing-covert sheen `[0.22, 0.16, 0.12]`, vivid scarlet-red bill `[0.84, 0.12, 0.14]` + crisp white subterminal bar, and warm amber-ochre tarsus/iris accents so `three-quarter` and `front` views pass `>= 3` chromatic clusters and look unmistakably like a Black Swan.
4. **`osphranter-rufus` (Red Kangaroo — `FAIL verify_refinement_quality`) & Macropod Feet:**
   - **Defect:** `osphranter-rufus` had grey torso/thighs/tail matching the preview backdrop (`2` chromatic clusters), and macropod `hind_pes` feet looked like dark cylinders with a thin wooden dowel peg sticking out the front.
   - **Fix:** Give `osphranter-rufus` rich terracotta/rufous-red coat `[0.74, 0.32, 0.16]` across torso, neck, and upper thighs, pale cream-buff `[0.88, 0.82, 0.70]` chest/belly/facial-stripe/lower-shin pelage, and dark charcoal `[0.14, 0.12, 0.11]` muzzle/ear-tips/claws (`>= 3` chromatic clusters in `three-quarter` and `front` views!), and sculpt smooth wedge-tapered syndactylous `hind_pes` feet with natural curved claws on `osphranter-rufus` and `notamacropus-rufogriseus`.
5. **`omphalotus-nidiformis` (Ghost Fungus) & `telopea-speciosissima` (NSW Waratah):**
   - **Defect:** `omphalotus-nidiformis` rendered 5 umbrella caps suspended on grey horizontal arms over brown spider-legs with green vertical rods; `telopea-speciosissima` had spider-leg root spikes dangling below `y = 0`.
   - **Fix:** Sculpt `omphalotus-nidiformis` as a natural rosette of fan/funnel-shaped overlapping pleurotoid caps (`[0.88, 0.80, 0.60]` cream-ochre upper pileus with darker umber centre) growing laterally on short curved eccentric cream stipes out of a grounded dark-brown weathered `eucalypt_wood_base` resting flat at `y = 0`, with pale bioluminescent mint-green decurrent gill ridges `[0.68, 0.94, 0.74]` tucked strictly underneath each cap (`min_dist <= 0.005 m`, zero spider legs, zero vertical green rods!). Ground `telopea-speciosissima` on a compact woody `lignotuber_crown` resting at `y = 0` (`min_y >= -0.01 m`).
6. **`scylla-serrata` (Giant Mud Crab — `13` gap failures):**
   - Socket all `9` anterolateral carapace spine serrations and all cheliped/walking-leg/swimming-paddle basal `coxa`/`merus` joints `6–10 mm` inside the `carapace` lateral rim (`min_dist <= 0.005 m` -> `0` failures).

### B. Botanical Branch/Foliage Hierarchy & Root Grounding (`TQ-01` — All `20` Woody Trees, Palms & Mangroves)
- **Defect:** In `gen_tw25_canopy_eucalypts.py` and `gen_tw26_tropical_subtropical_flora.py`, `bough_*` branches start `0.8–1.9 m` away from `trunk_bole`, `licuala-ramsayi` palm `petiole_*` shafts start `0.35–0.58 m` outside `crownshaft`, and root spikes dangle below `y = 0`. Worse, mis-parented foliage breaks `SKL2` wind-sway animation!
- **Fix:**
  1. Compute the exact `[x(y), y, z(y)]` centreline and radius `r(y)` of `trunk_bole` at each branch attachment height; start every primary `bough_i`'s first loft station **`0.5 * r(y)` inside `trunk_bole`** (`min_dist == 0.0 m`).
  2. Parent every secondary branch to its actual primary `bough_i` and start its first station inside `bough_i`'s attachment station; parent every `foliar_spray_*` / `leaf_cluster_*` / `inflorescence_*` to the terminal branchlet/petiole tip it grows from and embed its stem base `15 mm` into that tip (`min_dist <= 0.005 m`).
  3. On palms/cycads/pandanus (`licuala-ramsayi`, `pandanus-tectorius`, `araucaria-cunninghamii`), embed every `petiole_i` / whorl branch base `25 mm` into the `crownshaft` / upper `trunk_bole` station where it emerges, and embed every palm fan blade / leaflet spray into the distal tip of `petiole_i`.
  4. Replace sub-ground (`y < 0`) dangling spider spikes with grounded surface root buttresses / basal root flares whose soles rest cleanly on `y = 0` (`rhizophora-stylosa` keeps arched above-ground stilt prop-roots rising from `y = 0` tidal mud into `trunk_bole`!).

### C. Articulated Tram Rigging & Multi-Structure Architectural/Highway/Showground Parenting (`TQ-02`..`TQ-06` — `113` Repos)
1. **`canberra-metro-lrv-tram` (`275` gap failures -> `0`):**
   - Build a true 5-module articulated light-rail hierarchy: `carbody_0` (root) -> `articulation_bellows_0` -> `carbody_1` -> `articulation_bellows_1` -> `carbody_2` -> `articulation_bellows_2` -> `carbody_3` -> `articulation_bellows_3` -> `carbody_4`.
   - Parent every bogie frame, wheelset, sliding door pair, window strip, cab windscreen, destination LED, roof HVAC pod, and pantograph (on central `carbody_2`) to **its own host `carbody_k` or `bogie_k`**, with `<= 8 mm` physical socket overlap (`0` floating tram parts!).
2. **All `46` Landmarks (`TW-04..09`), `5` Biome Terrains (`TW-10`), `22` Highway Corridors (`TW-11..12`), and `40` Showground Kit/Towns (`TW-13..15`):**
   - **Rule 1 (True Structural Contact):** Every architectural column/pier MUST touch both the plinth/terrace below it AND the beam/awning/deck above it (`verandah_column_i` touches `verandah_beam`, `sign_board` touches `sign_post`, `luminaire_head` touches `lamp_pole`, `bridge_girder` touches `bridge_pier`, river boulders socket `30 mm` into `river_channel_bed`). Never float structural members in mid-air!
   - **Rule 2 (Continuous Ground/Precinct Datum Parenting):** Every multi-element precinct, showground oval, or `200 m` highway corridor MUST have a continuous `foundation_plinth` / `precinct_ground_slab` / `roadbed_formation` spanning the full X/Z footprint of the site at `y = 0`, and every ground-mounted pavilion, terrace, boomerang wall, retaining wall, median barrier, lane line, guidepost, or sign post MUST parent to the slab/terrace/roadbed it physically stands on (`y_base` embedded `5–15 mm` into that parent surface so `min_dist <= 0.010 m`!).

---

## 4. Mandatory Triple-Verifier Gate (`266 / 266 PASS`)

Every modified repository must re-run `C:\github\synth\target-prod\debug\synth.exe` (`produce` + multi-material `2048x2048` `preview` from `dist/<slug>.10d`), visually inspect `previews/three-quarter-view-assumed.png` and `previews/turnaround.png` via `read_file`, and pass all three verifiers with **exit code `0`**:
1. `python C:\github\synth\scripts\world-expansion\verify_expansion_repos.py --all-waves` (`266 / 266 PASS`)
2. `python C:\github\synth\scripts\world-expansion\verify_refinement_quality.py --all-waves` (`266 / 266 PASS`)
3. `python C:\github\synth\scripts\world-expansion\verify_pass3_polish.py --all-repos --check-references` (`266 / 266 PASS`, `0` parent-child gap failures!)
