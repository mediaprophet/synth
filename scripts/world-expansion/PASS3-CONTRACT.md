# Webizen Timeline World — Pass 3 Photo Harvest, Anatomical Contiguity & Epoch/Story Graph Contract (`PASS3-CONTRACT.md`)

**Copyright (c) 2026 Timothy Charles Holborn**  
**License:** Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) + Permissive Commons (`UDHR Art. 27(2)` / `ICESCR Art. 15(1)(c)`).

---

## 1. Mission & Exact Scope of Pass 3 (`Waves 0–3`, Packets `TP-00`..`TP-07`)

Pass 2 (`TR-00`..`TR-15`) successfully upgraded all `265` standalone repositories to multi-material `2048x2048` native previews and cubic-spline lofts (`265/265 PASS`). Visual `read_file` audit of Pass 2 identified **three high-value targets** for Pass 3:

### Target A — Full Open-Licensed Photo Reference Harvest + Colour-Verified Vehicles (`TP-00`, `TP-01`, `TP-07`)
1. **Why:** Pass 2's `fetch_wikimedia_cc_references.py` hardcoded a `42`-slug catalog, leaving `91 / 110` wild Australian fauna/fungi `TRELLIS.2` jobs in `colab-enrichment-queue.json` falling back to `"multimaterial_studio_plate"` renders, AND downloaded a **yellow** Peugeot 306 Cabriolet (`peugeot-306-cabriolet-red`) and a **white** Audi A4 Avant (`audi-a4-avant-2009-silver`).
2. **Required Fix:**
   - Expand `fetch_wikimedia_cc_references.py` dynamically across **all `136` wild Australian species** (deriving the scientific binomial from `trait-cache/<slug>.json`, querying **iNaturalist API** `https://api.inaturalist.org/v1/observations?taxon_name=<Binomial>&photos=true&photo_license=cc0,cc-by,cc-by-sa&quality_grade=research&per_page=15` FIRST — which has research-grade open-licensed photos for virtually all Australian taxa — plus **Wikimedia Commons** fallback) AND across **all `47` Canberra & Interstate civic/university landmarks**!
   - **Vehicle Paint-Colour Pixel Gate:** Keep `references/buddy/` (hash-locked), `references/subaru-liberty-wagon-1996-white/` (verified white NSW BG Liberty Wagon), and `references/volvo-xc70-2006-grey/` (verified charcoal-grey P2 XC70) untouched! Replace **only**:
     - `references/peugeot-306-cabriolet-red/`: search Wikimedia Commons (`Category:Peugeot_306_Cabriolet` / `"Peugeot 306 Cabriolet" red OR rouge OR crimson`) for an open-licensed (`CC0`/`CC-BY`/`CC-BY-SA`/`PD`) **RED** Peugeot 306 Cabriolet photograph, verified programmatically by checking central crop pixels for red-channel dominance (`R > 1.35 * G` and `R > 1.35 * B` on chromatic body pixels, rejecting yellow where `R ~ G >> B`!).
     - `references/audi-a4-avant-2009-silver/`: search Wikimedia Commons (`Category:Audi_A4_B8_Avant` / `"Audi A4 Avant" B8 silver OR silber OR grey`) for an open-licensed **SILVER** B8 A4 Avant photograph, verified programmatically (`0.38 <= luminance <= 0.76` with neutral metallic low saturation `max(R,G,B) - min(R,G,B) <= 0.12`, rejecting bright white paint `luminance > 0.82`!).
   - Every staged photo MUST carry `references/<slug>/PROVENANCE.json` (`spdx_license` in `{"CC0-1.0", "CC-BY-4.0", "CC-BY-SA-4.0", "LicenseRef-Public-Domain"}`, `creator`, `attribution_notice`, `origin_uri`, `sha256`, rejecting any `-NC` or `-ND` third-party files per `source-asset-licensing.n3`).

---

### Target B — Programmatic Parent-Child Mesh Contiguity, Bilateral Symmetry & Anatomical Repair (`TP-00`, `TP-02`..`TP-05`)
Visual PNG audit caught specific coordinate/anatomy glitches that `verify_pass3_polish.py` MUST enforce programmatically and `TP-02`..`TP-05` MUST repair:

1. **Programmatic Parent-Child Contiguity Gate (`verify_pass3_polish.py`):**
   - For every multi-part `.vibe` built via `sweep_assembly_profile`, parse each part's `loft` vertex cloud (`V_part`) and `parent` key (`V_parent`). The minimum Euclidean vertex-to-vertex (or AABB-expanded) distance between any child part and its declared `parent` MUST satisfy **`min_dist(V_child, V_parent) <= 0.015 m`** (or `<= 3%` of model primary extent), **automatically rejecting floating mushroom caps, detached lizard legs, tail-root air gaps, floating back discs, and stray protruding glass shards!**
2. **Exact Visual Repairs Required:**
   - **Buddy (`TP-02`, `canis-lupus-familiaris-border-collie`):**
     - Retract `tongue` so it sits naturally inside the open lower jaw (`max_z(tongue) <= max_z(mandible) + 0.012 m`, gentle happy pant curl — **delete the 14 cm pink plank sticking out past his chin!**).
     - Anchor `caudal_tail` root `20 mm` *inside* the posterior `axial_torso` pelvis (`z = -0.220 m` overlapping `torso` start `-0.240 m` — **zero air gap between rump and tail!**).
   - **4 Personal Vehicles (`TP-02`, `peugeot-306-cabriolet-red`, `subaru-liberty-wagon-1996-white`, `volvo-xc70-2006-grey`, `audi-a4-avant-2009-silver`):**
     - **XC70 & A4 Avant:** Fix the right-side blue side-window glass & stray front-fender rod coordinate bug! Every bilateral vehicle part pair (`_l` / `_r`) MUST be exact `X -> -X` mirrors (`|bbox_l.z - bbox_r.z| < 1e-4`, `|bbox_l.y - bbox_r.y| < 1e-4`, `max|x| <= half_track_width + 0.14 m`) flush inside the door/pillar frames (`0` glass polygons sticking forward past the A-pillar!).
     - **306 Cabriolet & 1996 Subaru Liberty Wagon:** Widen the front hood/fender planform (`half_width >= 0.76 m` all the way to the headlamps/front bumper — **no narrow pointed buggy nose!**), and on `subaru-liberty-wagon-1996-white` enclose the painted C-pillar, D-pillar, and rear quarter-panel bodywork around the cargo-bay glass so it reads as a true enclosed 1996 BG station wagon (not an open-sided canopy!).
   - **Echidna & Macropods (`TP-03`, `TW-22` & `TW-23`):**
     - **Short-beaked Echidna (`tachyglossus-aculeatus`):** **DELETE the magenta-pink bunny ears** (monotreme echidnas have zero external ear pinnae!), delete the white balloon belly and jagged sawtooth black legs; sculpt a low domed dark-brown furred body touching near ground level with smooth stout digging limbs + 5 spatulate claws, small dark bead eyes flush at the base of the slender dark-horn beak, and `>= 120` cream-with-black-tip tapered spines fanned across the dorsal/lateral mantle.
     - **All Terrestrial Macropods (`notamacropus-rufogriseus`, `osphranter-rufus`, `thylogale-thetis`, `setonix-brachyurus`, `notamacropus-irma`, `dendrolagus-lumholtzi`):** Adapt the exact `24`-point cross-section proportions of `C:\github\eco-intent\macropus-giganteus\source\macropus-giganteus.vibe` scaled to each species' `trait-cache/<slug>.json` SI height/mass & pelage palette (**delete the 35 cm cylindrical Pinocchio tube snouts and stick thighs!**).
   - **Soaring Raptors & Waterbirds (`TP-04`, `TW-19..21`):**
     - **`aquila-audax` (Wedge-tailed Eagle), `pandion-cristatus` (Osprey) & all spread/half-spread wing birds:** Replace thin bare stick-arms with **full cambered feathered wing chords** (`chord_width = 0.28..0.42 * half_span`) connecting continuously from the scapular shoulder across secondaries and slotted fingered primaries!
     - **`cygnus-atratus` (Black Swan):** **Delete the flat horizontal white pancake disc** sitting on its back; sculpt ruffled dark-sooty tertial wing plumes with subtle tucked white primary tips along the posterior flank!
   - **Reptiles, Frogs, Wildflowers & Bioluminescent Fungi (`TP-05`, `TW-24` & `TW-27`):**
     - **`chlamydosaurus-kingii` (Frilled-neck Lizard) & all `TW-24` Quadrupeds:** Seat femoral hip and humeral shoulder roots `15 mm` *inside* the pelvic/pectoral body wall (**zero floating hind legs!**), replace bright cyan alien eyes with natural dark-pupil amber/gold reptilian eyes, and keep the 20-rib pleated ochre-orange scalloped neck frill.
     - **`omphalotus-nidiformis` (Ghost Fungus) & `mycena-interrupta` (Pixie's Parasol):** Connect **every single mushroom pileus cap** to the basal cluster/substrate via its own curved eccentric/central stipe (**zero floating outer caps!**), and place all `>= 28` decurrent glowing pale-green (`omphalotus`) or cyan (`mycena`) gill lamellae strictly **beneath** the cap (`max_y(gill_at_r) <= cap_underside_y(r)` — **zero green gill tubes poking up through the top surface of the cap!**).
     - **`telopea-speciosissima` (NSW Waratah):** Add alternating whorls of `18+` serrated dark-green leathery obovate stem leaves clothing the woody stems below the crimson involucral bracts and domed flowerheads!

---

### Target C — Standalone `2013–2026` Epoch & Story-Capsule Routing Embodiment (`TP-06`)
- Author **`C:\github\poiesis\webizen-epoch-corridor-navigator\`** (standalone repo `#266`, strict 6-layer `hmc-asset-schema/v2`, `< 24 MiB` `.hmc`):
  1. **3D Architectural Wayfinder Embodiment:** Bush-capital Canberra limestone, weathered bronze, and brushed-brass **Epoch Sundial & Continental Route Wayfinder Plinth** (`y = 0.0 m` stepped octagonal granite plinth, `SKL2` articulated `2013–2026` concentric year-ring dial + bronze compass gnomon + hinged Story-Capsule Solid-pod reader cradle, `MRP1` active-epoch meridian glow morphs, `EONT` triggers `trigger_select_epoch_year_2013_2026`, `trigger_bind_era_vehicle_and_buddy`, `trigger_route_highway_to_showground`, `trigger_mount_w3c_email_story_capsule`, `GTOP` sockets including `poiesis:hasPlantingSocket`, harmonic brass `.qac` chime, and `source/actuation.vibe`).
  2. **Semantic Temporal & Story-Capsule Graph (`ontology/artefact.n3`, `ontology/epochs-and-corridors.n3`, `ontology/shapes.shacl.ttl` compiled via `synth.exe compile` to `dist/artefact.q42` & `dist/epochs-and-corridors.q42`):**
     - Models `HistoricalEpochClock` (`2013`..`2026` annual & seasonal windows), binds the 4 era vehicles (`peugeot-306-cabriolet-red`, `subaru-liberty-wagon-1996-white`, `volvo-xc70-2006-grey`, `audi-a4-avant-2009-silver`) and companion `canis-lupus-familiaris-border-collie` (`did:q42:companion:buddy`), links all `7` Biomes, `22` Highway Corridors, `27` Showgrounds/Precincts, and `47` Canberra/Interstate Landmarks into a connected topological route graph, and defines the **Story Capsule RDF Schema** (`story:StoryCapsule`, `story:w3cListArchiveURI`, `story:standardsWorkingGroup`, `story:civicsMilestone`, `story:epochYear`, `story:anchoredAtRepoSlug`, `story:anchoredAtGtopSocket`) with **ZERO private `Timeline.json`, `ChIJ`, `HOME`, or `INFERRED_*` data**.

---

## 2. Hard Invariants
- Never touch `C:\github\webizen-website\**`, `C:\github\synth\src\**`, `C:\github\synth\target\**`, `C:\github\synth\target-studio\**`, `C:\github\anatomy\**`, `C:\github\eco-intent\homo-sapiens\**`, `references\buddy\**`, or the `131` pre-existing non-TW repositories.
- Zero scripts inside `C:\github\eco-intent\**`; zero `DOM-AX-1` violations; zero prohibited S-word terms; zero live Colab job launches (`launched: false`); zero `git commit` or `git push`.
