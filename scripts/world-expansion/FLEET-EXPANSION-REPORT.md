# Fleet expansion report

**Packet:** TP-07 (fleet index refresh of TW-28, queue v3)
**Date:** 2026-12-08
**pass:** true

Human-rights note: these repositories are custodial models under human dignity, human agency, moral rights, and the Permissive Commons. They are not a claim over any natural person.

## Verifier

Command: `python C:\github\synth\scripts\world-expansion\verify_expansion_repos.py --all-waves`

verifier_exit_code: 0
log_encoding: utf-8
log_summary: checked 266; failed 0
checked: 266
failed: 0
log_slugs: 266
expansion_slugs: 266
slugs_missing_from_log: 0

### Failure list

_No per-slug FAIL lines in the verifier log._

## Discovery

Packet status figure: 266 new repositories (115 poiesis + 151 eco-intent). Contract pre-existing directory figure: 131.

- Expansion slugs in work-packets owned paths: 266
- Poiesis expansion slugs: 115
- Eco-intent expansion slugs: 151
- Expansion directories present: 266
- Expansion directories missing: 0
- Slug collisions (same name in both trees): 0
- Poiesis child directories: 194
- Eco-intent child directories: 212
- Child directories that are not expansion slugs: 140
- Sealed pre-existing model repos (plenum and dist/*.hmc, not hashed as new): 60
- Sealed pre-existing figure matches 131: False

Pre-existing directory names are listed in `plenum-zone-staging.json` under `excluded_pre_existing_directories`. They are not new assets and they were not hashed.

Directories that are neither the sealed 131 nor expansion slugs:

- `poiesis/__pycache__` (not_a_model_repo)
- `poiesis/_albedo-src` (not_a_model_repo)
- `poiesis/camelina-plot` (hmc_without_plenum_not_modified)
- `poiesis/camp-route-marker` (hmc_without_plenum_not_modified)
- `poiesis/commons-rig-workshop` (hmc_without_plenum_not_modified)
- `poiesis/community-ablution-block` (hmc_without_plenum_not_modified)
- `poiesis/community-battery-bank` (hmc_without_plenum_not_modified)
- `poiesis/community-civic-hall` (hmc_without_plenum_not_modified)
- `poiesis/community-edge-databox` (hmc_without_plenum_not_modified)
- `poiesis/community-grounds-growing-station` (hmc_without_plenum_not_modified)
- `poiesis/community-grounds-kit` (plenum_without_hmc)
- `poiesis/community-kitchen-block` (hmc_without_plenum_not_modified)
- `poiesis/community-laundry-block` (hmc_without_plenum_not_modified)
- `poiesis/community-mesh-comms-mast` (hmc_without_plenum_not_modified)
- `poiesis/community-microgrid-switchgear` (hmc_without_plenum_not_modified)
- `poiesis/community-noticeboard` (hmc_without_plenum_not_modified)
- `poiesis/community-potable-standpipe` (hmc_without_plenum_not_modified)
- `poiesis/community-powered-site-bay` (hmc_without_plenum_not_modified)
- `poiesis/community-pv-farm-row` (hmc_without_plenum_not_modified)
- `poiesis/community-solar-shade-canopy` (hmc_without_plenum_not_modified)
- `poiesis/community-sports-lighting-pole` (hmc_without_plenum_not_modified)
- `poiesis/compost-bay` (hmc_without_plenum_not_modified)
- `poiesis/cotter-picnic-shelter` (hmc_without_plenum_not_modified)
- `poiesis/electric-canal-narrowboat` (hmc_without_plenum_not_modified)
- `poiesis/farmers-market-harvest-stall` (hmc_without_plenum_not_modified)
- `poiesis/foldout-camp-shelter-trailer` (hmc_without_plenum_not_modified)
- `poiesis/game-demo` (not_a_model_repo)
- `poiesis/market-garden-bed` (hmc_without_plenum_not_modified)
- `poiesis/natural-pool` (hmc_without_plenum_not_modified)
- `poiesis/ocs-star-taxi` (hmc_without_plenum_not_modified)
- `poiesis/offgrid-solar-battery-station` (hmc_without_plenum_not_modified)
- `poiesis/orbital-comms-sat` (hmc_without_plenum_not_modified)
- `poiesis/orbital-cubesat` (hmc_without_plenum_not_modified)
- `poiesis/orbital-eo-sat` (hmc_without_plenum_not_modified)
- `poiesis/orbital-habitat` (hmc_without_plenum_not_modified)
- `poiesis/orbital-panel-debris` (hmc_without_plenum_not_modified)
- `poiesis/orbital-rocket-body` (hmc_without_plenum_not_modified)
- `poiesis/passat-mib-aero-kit` (hmc_without_plenum_not_modified)
- `poiesis/pastoral-stockyard-rail` (hmc_without_plenum_not_modified)
- `poiesis/poultry-house-and-run` (hmc_without_plenum_not_modified)
- `poiesis/project-connect-node` (hmc_without_plenum_not_modified)
- `poiesis/rainwater-tank-stand` (hmc_without_plenum_not_modified)
- `poiesis/reed-bed-wetland` (hmc_without_plenum_not_modified)
- `poiesis/river-pontoon` (hmc_without_plenum_not_modified)
- `poiesis/rover-field-utility-4wd` (hmc_without_plenum_not_modified)
- `poiesis/showground-diesel-genset` (hmc_without_plenum_not_modified)
- `poiesis/skid-iso-20` (hmc_without_plenum_not_modified)
- `poiesis/skid-iso-20-materials` (hmc_without_plenum_not_modified)
- `poiesis/skid-iso-20-plant` (hmc_without_plenum_not_modified)
- `poiesis/skid-iso-20-synfuel` (hmc_without_plenum_not_modified)
- `poiesis/skid-mod-battery` (hmc_without_plenum_not_modified)
- `poiesis/skid-mod-biochar` (hmc_without_plenum_not_modified)
- `poiesis/skid-mod-brick-press` (hmc_without_plenum_not_modified)
- `poiesis/skid-mod-ceramic-h2` (hmc_without_plenum_not_modified)
- `poiesis/skid-mod-compute` (hmc_without_plenum_not_modified)
- `poiesis/skid-mod-filament` (hmc_without_plenum_not_modified)
- `poiesis/skid-mod-hydrotreat` (hmc_without_plenum_not_modified)
- `poiesis/skid-mod-oil-blend` (hmc_without_plenum_not_modified)
- `poiesis/skid-mod-oil-press` (hmc_without_plenum_not_modified)
- `poiesis/skid-mod-power-heat` (hmc_without_plenum_not_modified)
- `poiesis/skid-mod-pyrolysis` (hmc_without_plenum_not_modified)
- `poiesis/skid-mod-sand-battery` (hmc_without_plenum_not_modified)
- `poiesis/skid-mod-urea-recovery` (hmc_without_plenum_not_modified)
- `poiesis/skid-mod-wash` (hmc_without_plenum_not_modified)
- `poiesis/skid-mod-water` (hmc_without_plenum_not_modified)
- `poiesis/small-livestock-shelter` (hmc_without_plenum_not_modified)
- `poiesis/starman-roadster-exhibit` (hmc_without_plenum_not_modified)
- `poiesis/station-wagon-field-car` (hmc_without_plenum_not_modified)
- `poiesis/sunflower-phytoremediation` (hmc_without_plenum_not_modified)
- `poiesis/timber-storage-barn` (hmc_without_plenum_not_modified)
- `poiesis/timber-truss-footbridge` (hmc_without_plenum_not_modified)
- `poiesis/tomato-trellis-bed` (hmc_without_plenum_not_modified)
- `poiesis/touring-campervan` (hmc_without_plenum_not_modified)
- `poiesis/webizen-os-shell` (not_a_model_repo)
- `poiesis/website` (not_a_model_repo)
- `poiesis/windpump-water-tank-tower` (hmc_without_plenum_not_modified)
- `poiesis/worm-farm` (hmc_without_plenum_not_modified)
- `eco-intent/devdocs` (not_a_model_repo)
- `eco-intent/groundcover-pipeline` (not_a_model_repo)
- `eco-intent/homo-sapiens` (hmc_without_plenum_not_modified)

## Registry coverage before TW-28

Prior `expansion-registry.json` repository_count field: 266
Prior repository rows: 266
Prior waves_recorded: 1, 2, 3, 4, 5, 6, 7, 8, 9
Expansion slugs already in that registry: 266
Expansion slugs not in that registry: 0

### In the registry

- Wave 1 (5): canis-lupus-familiaris-border-collie, peugeot-306-cabriolet-red, subaru-liberty-wagon-1996-white, volvo-xc70-2006-grey, audi-a4-avant-2009-silver
- Wave 2 (21): canberra-parliament-house, canberra-old-parliament-house, aboriginal-tent-embassy-precinct, reconciliation-place-promenade-canberra, federation-mall-civics-stage-canberra, canberra-early-morning-centre, anu-hanna-neumann-hackathon-hub, anu-kambri-cultural-pavilion, unsw-canberra-reid-campus, unsw-adfa-innovation-auditorium, national-convention-centre-canberra, telstra-tower-black-mountain, canberra-metro-lrv-tram, canberra-metro-station-platform, commonwealth-avenue-bridge-canberra, kings-avenue-bridge-canberra, national-carillon-canberra, captain-cook-memorial-jet-canberra, canberra-garema-place-civic-pavilion, canberra-griffin-midrise-office-building, webizen-epoch-corridor-navigator
- Wave 3 (27): melbourne-convention-exhibition-centre, state-library-victoria, rmit-swanston-academic-building, parliament-house-victoria, melbourne-collins-street-heritage-building, unimelb-old-quadrangle, unimelb-melbourne-connect, melbourne-goods-shed-docklands, melbourne-southbank-pedestrian-bridge, icc-sydney-convention-centre, circular-quay-ferry-wharf, the-rocks-sandstone-heritage-terrace, sydney-central-clocktower-concourse, uts-broadway-innovation-podium, south-eveleigh-locomotive-workshop, usyd-main-quadrangle, unsw-sydney-scientia-pavilion, brisbane-convention-exhibition-centre, south-bank-grand-arbour-brisbane, qut-gardens-point-stem-hub, brisbane-tc-beirne-startup-precinct, griffith-gold-coast-knowledge-building, cairns-convention-centre, cairns-reef-fleet-terminal-wharf, jcu-cairns-tropical-research-hub, perth-convention-exhibition-centre, elizabeth-quay-footbridge-perth
- Wave 4 (36): canberra-basin-terrain, lake-burley-griffin-water, snowy-high-country-terrain, alpine-boulder-river, fnq-daintree-coral-terrain, coral-sea-lagoon-estuary, seq-noosa-wallum-terrain, subtropical-tidal-estuary, northern-rivers-caldera-terrain, wilsons-brunswick-river, sandstone-harbour-coast-terrain, harbour-tasman-swell, nullarbor-bunda-karri-terrain, southern-ocean-cliff-surf, corridor-northbourne-commonwealth-axis, corridor-barton-highway-a25, corridor-federal-highway-m23, corridor-kings-highway-b52, corridor-monaro-highway-b23, corridor-snowy-mountains-highway-b72, corridor-hume-highway-m31, corridor-olympic-highway-a41, corridor-sturt-highway-a20, corridor-princes-highway-south-a1, corridor-maroondah-high-country-b300, corridor-great-ocean-road-b100, corridor-newell-highway-a39, corridor-gwydir-highway-b76, corridor-bruxner-highway-b60, corridor-new-england-highway-a15, corridor-pacific-highway-m1, corridor-sunshine-motorway-mary-valley, corridor-bruce-highway-north-a1, corridor-captain-cook-highway-fnq, corridor-eyre-highway-nullarbor-a1, corridor-sw-wa-karri-coast-highway
- Wave 5 (41): showground-heritage-grandstand, showground-poultry-craft-pavilion, showground-caretaker-gatehouse, caravan-park-boom-gate-office, dump-point-water-fill-station, highway-rest-area-shelter-bay, country-main-street-verandah-shopfront, country-bakery-general-store, regional-war-memorial-cenotaph, cfs-rfs-rural-fire-shed, ev-highway-service-roadhouse, port-douglas-sugar-wharf-pavilion, daintree-cable-ferry, nullarbor-roadhouse-waypoint, showground-epic-canberra, showground-queanbeyan, showground-bungendore, showground-braidwood, showground-captains-flat, showground-yass, showground-tumbarumba, showground-tumut, campground-talbingo-jounama, showground-albury, showground-mansfield, showground-moruya, showground-eden, showground-coffs-harbour, showground-bellingen, showground-karuah, showground-moree, showground-lismore, showground-casino, showground-mullumbimby, noosa-main-beach-boardwalk, pomona-majestic-rail-precinct, gympie-mary-valley-station-hall, gold-coast-southport-broadwater-pier, airlie-beach-lagoon-esplanade, port-douglas-rex-four-mile-lookout, mossman-gorge-visitor-gateway
- Wave 6 (32): agrotis-infusa, papilio-ulysses, ornithoptera-euphorion, vanessa-kershawi, opodiphthera-eucalypti, endoxyla-cinereus, danaus-plexippus, papilio-aegeus, cyclochila-australasiae, psaltoda-plaga, thopha-saccata, amegilla-cingulata, amegilla-bombiformis, tetragonula-carbonaria, xylocopa-aruana, anoplognathus-pallidicollis, lamprima-aurata, eupoecila-australasiae, myrmecia-gulosa, myrmecia-pilosula, oecophylla-smaragdina, nasutitermes-triodiae, diplacodes-bipunctata, anax-papuensis, austrolestes-annulosus, archimantis-latistyla, caedicia-simplex, austracantha-minax, trichonephila-edulis, maratus-volans, cherax-destructor, scylla-serrata
- Wave 7 (34): callocephalon-fimbriatum, platycercus-elegans, platycercus-eximius, cacatua-galerita, eolophus-roseicapilla, cacatua-leadbeateri, trichoglossus-moluccanus, alisterus-scapularis, calyptorhynchus-banksii, zanda-funerea, melopsittacus-undulatus, gymnorhina-tibicen, malurus-cyaneus, menura-novaehollandiae, strepera-graculina, rhipidura-leucophrys, grallina-cyanoleuca, eopsaltria-australis, podargus-strigoides, aquila-audax, casuarius-casuarius, alectura-lathami, ptilinopus-magnificus, cygnus-atratus, chenonetta-jubata, anas-superciliosa, vanellus-miles, pelecanus-conspicillatus, threskiornis-molucca, antigone-rubicunda, platalea-regia, pandion-cristatus, ceyx-azureus, eudyptula-minor
- Wave 8 (42): tachyglossus-aculeatus, trichosurus-vulpecula, pseudocheirus-peregrinus, petaurus-breviceps, petauroides-volans, dasyurus-maculatus, antechinus-agilis, perameles-nasuta, hydromys-chrysogaster, pteropus-poliocephalus, pteropus-conspicillatus, notamacropus-rufogriseus, osphranter-rufus, dendrolagus-lumholtzi, thylogale-thetis, setonix-brachyurus, notamacropus-irma, chalinolobus-gouldii, canis-dingo, eubalaena-australis, megaptera-novaeangliae, tursiops-aduncus, intellagama-lesueurii, tiliqua-scincoides, tiliqua-rugosa, egernia-cunninghami, lophosaurus-boydii, chlamydosaurus-kingii, morelia-spilota, pseudechis-porphyriacus, crocodylus-porosus, chelonia-mydas, chelodina-longicollis, pseudophryne-corroboree, ranoidea-caerulea, limnodynastes-dumerilii, litoria-peronii, limnodynastes-peronii, maccullochella-peelii, macquaria-australasica, lates-calcarifer, neoceratodus-forsteri
- Wave 9 (28): eucalyptus-mannifera, eucalyptus-rossii, eucalyptus-pauciflora, eucalyptus-blakelyi, eucalyptus-viminalis, corymbia-maculata, angophora-costata, eucalyptus-diversicolor, casuarina-cunninghamiana, acacia-dealbata, brachychiton-populneus, araucaria-cunninghamii, nothofagus-moorei, ficus-macrophylla, ficus-virens, melaleuca-quinquenervia, licuala-ramsayi, archontophoenix-cunninghamiana, pandanus-tectorius, rhizophora-stylosa, wahlenbergia-gloriosa, telopea-speciosissima, swainsona-formosa, nuytsia-floribunda, doryanthes-excelsa, pterostylis-nutans, omphalotus-nidiformis, mycena-interrupta

### Not in the registry

_None._

Prior registry rows whose slug is not an expansion slug: 0

## Registry after TW-28

Rows written: 266
Rows with a 64-hex .hmc SHA-256: 266
Rows with a triangle count: 266
Prior overlapping SHA-256 values that changed: 14

- `eucalyptus-mannifera` prior `e0edbdce2e1522cd1caf5991d8b53703931066d18505fcccec886711189749fc` now `6f6f5aae41dd032900189bc8932180d0b2d67d41b668eb05a50c4a44c621364c`
- `eucalyptus-blakelyi` prior `54383ba03b92c0a0b755e64ead40ccfd65641e1421f66a7cf17bf8603532699d` now `59f4a518a7fb95d5a6a90cfb77c7f4b29200316f8aeaff7b21c101e9021daf03`
- `corymbia-maculata` prior `8bd3ffb56b015767250aec7eb6a7d6f5809835d9766734e59ab6ab7d3801f678` now `782ca01ad0d4ca2316e2bdf47a27e4a080a97b3b187033e9fa5d4684c7890003`
- `angophora-costata` prior `5c230025e1ad74914a14937990e7f854ab7f4267188f04a74888ceaab1eba03b` now `3be00b461e9685ff10dd3e7bb36495aae82c1f9c8aaba717c799f368fac2ce93`
- `eucalyptus-diversicolor` prior `b998c1b39f961113bfcf7a0498de9a2feaa8d0a7465407cd9182d4bbf4b7f2b8` now `3702354cf9598aae686266c47612d11ee5ec139e501b99919773c472b7ba5f70`
- `brachychiton-populneus` prior `aed106fed7fe71c1bc2be2f951d49443035f4c8044f1fc3d682f79a31748e831` now `0a935f6c4c2ac1fbbe73c8a58ccb324c53db4d173096c27983d96e22909e550c`
- `araucaria-cunninghamii` prior `f4df47ef609be24880524445db17c39ef97ddac8b933e1e86f9d7238571e682b` now `ded23abd34b0f93e48a258cb6b81988ef305eb191e3e5885ad9e88612ebdb4a5`
- `nothofagus-moorei` prior `c34aa75eb2c627cb4be4178c2fdeaca8bc30b90abd146134d15606be209ea79a` now `436d956fc28c9a12262fe0722bd0e4ec719041269b1a32f0c78423f8d4b3176c`
- `ficus-macrophylla` prior `f33ce66715e0a30229c02262b580f4efbc9ddd1eabefbffc2bec54e35b66a0a6` now `e57bc7061b457723d7fafbd9be8e18f3fa9ffc4ee321542b312f3121f1ca58ea`
- `ficus-virens` prior `c070923db97cc6cb57da56235615cf8b67af08ea47f6e61455deb49a951cc108` now `86e15d744ef17879d0bb3cbd218c92b660a904df3bf9ee574c4cc2356a8cf91a`
- `melaleuca-quinquenervia` prior `4a4a60f10e6b8e982e11ab0dda700e542eee2f6b642e618615b71d3f84e61735` now `76365b8064deb24b9870a97fbc738fac852fe45f6e9b0a91dce22cef24253111`
- `archontophoenix-cunninghamiana` prior `d1f97852232b06fe414e08872769741b705321a43024a7a3edcc415418b8a2a3` now `29158953d4ebb64465529e08efd9919ecea5aa3603028ad20817062915184dd2`
- `pandanus-tectorius` prior `1b2c597f75665a8a6d840ee1c7bcf6d8f1c8680b0538f8fa1e2840a9be82cf6b` now `4626a88f9014c16aea40ef8e60ad27c18930a340f60b651e0217a1280f0dd6f9`
- `rhizophora-stylosa` prior `f89cc92d5209e57073656dd6e11972fa8f1741f43f1a11f09f13170148b95d35` now `78d63cdcb12afd0edcffb4e2722be622fd25c8611a1555eba9c0e76dd844c125`

## Visual inspection this packet

TP-07 did not resculpt meshes and did not rewrite preview PNGs inside poiesis or eco-intent. Those trees belong to earlier packets. This packet inspected the already rendered epoch wayfinder plates and the two colour-verified vehicle photographs.

- `webizen-epoch-corridor-navigator` three-quarter and turnaround plates show a stepped octagonal plinth, pale pedestal, bronze year-ring dial, and a gnomon, grounded on the base.
- `references/peugeot-306-cabriolet-red/peugeot-306-cabriolet-red-reference.jpg` is a red Peugeot 306 Cabriolet with a black soft top, not a yellow car.
- `references/audi-a4-avant-2009-silver/audi-a4-avant-2009-silver-reference.jpg` is a silver Audi A4 Avant, not a white car.
- `eucalyptus-rossii` and `angophora-costata` were not re-opened as PNG files by this packet. The expansion log says:
- `eucalyptus-rossii`: PASS in this --all-waves log
- `angophora-costata`: PASS in this --all-waves log

## Refinement verifier

Command: `python C:\github\synth\scripts\world-expansion\verify_refinement_quality.py --all-waves`

refinement_verifier_exit_code: 0
refinement_log_encoding: utf-8
refinement_log_summary: checked 266; failed 0
refinement_checked: 266
refinement_failed: 0
refinement_log_slugs: 266

### Refinement failure list

_No per-slug FAIL lines in the refinement verifier log._

## Pass 3 polish verifier

Command: `python C:\github\synth\scripts\world-expansion\verify_pass3_polish.py --check-references`

pass3_verifier_exit_code: 0
pass3_log_encoding: utf-8
pass3_log_summary: checked 266; failed 0
pass3_checked: 266
pass3_failed: 0
pass3_open_licensed_photo_folders: open-licensed photo folders verified: 183
pass3_references_line: PASS references (buddy hashes, open licenses, red 306, silver A4)

### Pass 3 failure list

_No per-slug FAIL lines in the pass 3 verifier log._

## Colab enrichment queue

Not launched. Schema `webizen.colab-enrichment-queue/v3`. `launched` is false.
The wellfair_human_anatomy_atlas preset is a scheduling note only. This packet did not wait on it and did not call Colab.

- Profile B jobs (83 GB RAM national .q42/.qar vaults): 2
- Profile B sealed .q42 inputs listed: 799
- Bundles kept / rewritten: 1 / 1
- Profile A jobs: 551
- Buddy multiview jobs / Buddy rig jobs: 1 / 1
- Personal vehicles / their shape jobs / part jobs / rig jobs: 4 / 4 / 4 / 4
- Fauna and bioluminescent fungi species / photo plates / studio-plate fallbacks: 110 / 110 / 0
- Flora species / photo plates / studio-plate fallbacks: 26 / 26 / 0
- Organic photo plates / studio-plate fallbacks (fauna + fungi + flora): 136 / 0
- Landmark and showground shape jobs, including the epoch wayfinder when its role is landmark: 88
- Hunyuan-only manufactured vehicles (tram, not the four personal cars): 1
- Epoch wayfinder is on the shape, part, and rig chain: True
- PartCrafter jobs (personal vehicles + landmarks + showgrounds + wayfinder): 92
- epochs-and-corridors.q42 members in the made-world vault: 1
- Hunyuan shape_and_pbr jobs: 93
- Hunyuan photo plates / studio-plate fallbacks: 44 / 49
- Hunyuan jobs with mode pbr_only: 0
- Hunyuan vehicles / landmarks / showgrounds: 5 / 47 / 41
- image_path, mesh_path, source_path, and image_paths checked: 602
- Those paths missing on disk: 0

Buddy's two staged photos are `references/buddy/buddy-herding-crouch.jpg` and `references/buddy/buddy-golden-hour-smile.jpg`. Their bytes were checked against the guarded digests and were not rewritten.

### Bundle SHA-256

- `tw28-national-vault-made-world` kept `d5ca815efd1fbf6f04755b8edad6f7af854dc46f8908e8752fe01966b493b87c` bytes 60232633
- `tw28-national-vault-biosphere` written `c8afca7c445ee70724bd77f5d8d094d21dd37b4596a5609dc659262e4869f320` bytes 104349155

### Reference plate SHA-256

- `canis-lupus-familiaris-border-collie` first_party_photograph `d82ae876f252616f8750136b0e9285f5985ba3b3ba710054780affa2cbe32d6e`
- `canis-lupus-familiaris-border-collie` first_party_photograph `65c6196448a00b44dbc7c0b8c21cdff88bf9bbdb5250fda387e040b647aeef95`
- `peugeot-306-cabriolet-red` open_licensed_photograph `7a900129df4f2b28788c7c5152e2ed47fa4e8c7b5a54d77108aee559f190a009`
- `subaru-liberty-wagon-1996-white` open_licensed_photograph `a5d561c4829b188d4cd0ba1cd7fa2288c8bc36878de1053c088638fa78303ab8`
- `volvo-xc70-2006-grey` open_licensed_photograph `94559839693158adeed7b3340954c5307ebfe73c37d5c899578b466ced204443`
- `audi-a4-avant-2009-silver` open_licensed_photograph `3a28ef357e76ad0722f3459c3a5ae2c173e1626119ade49763a354d0796bdef2`
- `agrotis-infusa` open_licensed_photograph `bff3820087cc84491df5a9b1ac4932d0c02f9586177082e7ffd70b5a7f43cb78`
- `papilio-ulysses` open_licensed_photograph `4b04c2c22df7f4e699baab5b980031704673f4c6bbb6979fbf448a1f0f1343bb`
- `ornithoptera-euphorion` open_licensed_photograph `66ea2f28e4015f93cec19ad9aa72c3311d1e7e95babcd91b47386c6374725d23`
- `vanessa-kershawi` open_licensed_photograph `05c9efd5a8148cdede43ccd8edf5817a053d1d6a4addf02d04531c001e26946f`
- `opodiphthera-eucalypti` open_licensed_photograph `55f91dc34b03fcbdab7f8f8b6e2442f5fb2765134cc03b9475c1c4a9782cf439`
- `endoxyla-cinereus` open_licensed_photograph `d02ee90499e433b0c989a9abad257563f1413b46fef51bb353ea0d7dc4e38210`
- `danaus-plexippus` open_licensed_photograph `054b027efe580cda8b11752ddff12bad68d778969cd45e03ac9b4b4e0f437aab`
- `papilio-aegeus` open_licensed_photograph `5a30008eb2e15e87364ecfb6fd7abe0eaa31a9335f56a94bea77909721d36e57`
- `cyclochila-australasiae` open_licensed_photograph `821230e1241318c4d3e12611a3f69f4a7bceebd68eca56e2fc4ef3e1c3dd5289`
- `psaltoda-plaga` open_licensed_photograph `aa7477471a7c616521536f177425822d5523986018c56c9d82c7bf40899a0520`
- `thopha-saccata` open_licensed_photograph `21b408abd5d504a78fa5e293a7a1fd127c9cac4d44f9ba3f29ef419f02d85b2a`
- `amegilla-cingulata` open_licensed_photograph `99562dab0424036a3fbf5f8008aa3948f796e3090ac50fbe0f2258ef64436392`
- `amegilla-bombiformis` open_licensed_photograph `4341081c2a918a32789b6146e3d6bc34e5578f2f1d74aa200641bd36e098bcd1`
- `tetragonula-carbonaria` open_licensed_photograph `9f774edab688aed992ab759e2d23dec235b2d1ddd7ffd3d8900de58d3fd8fcc4`
- `xylocopa-aruana` open_licensed_photograph `0394343e5288d08b55b589b2e3cce4fe363fb26a354b2588f3deb692127b6b45`
- `anoplognathus-pallidicollis` open_licensed_photograph `94a2d2d4c707fb4494c304eed30ae6a9ba6aa44eeab517e200b9cbdbdc5a84c5`
- `lamprima-aurata` open_licensed_photograph `9772d16515fe028800a703e513cfd01d44cdf24b615a989ded4307de883306c9`
- `eupoecila-australasiae` open_licensed_photograph `cb04290a6a40a840c56f40e8a8743dc853765661a50180895145f012a163aad0`
- `myrmecia-gulosa` open_licensed_photograph `4b3d5d13a7b96d334b7fdb2063852105d028c21ee0192dd6f28c711dcaca006f`
- `myrmecia-pilosula` open_licensed_photograph `0369713ac1ca5c7115056b3867030dbeb9d21adbb4f7b5ab0346b553f31a2df1`
- `oecophylla-smaragdina` open_licensed_photograph `709708f5e30418aba641b0ed89d23836cc373d09be9e50d861bfa6544c11fc8a`
- `nasutitermes-triodiae` open_licensed_photograph `1dfd477e5ae80b4be15a4ce53c0ca2ce8501ed7b4d315a4052fe64f32d0e0281`
- `diplacodes-bipunctata` open_licensed_photograph `395e79aca1029aad1da64281aa8081b96f381cc67482a12d76dfae1e3d5a7c75`
- `anax-papuensis` open_licensed_photograph `6242f84ff00b3849bffa968aaece15ec2eddcb7b6a5fb8fd2d5696340b5c01cf`
- `austrolestes-annulosus` open_licensed_photograph `9e3cbaaebff5cfc411171af6ed81f72954ca055694ac5e592508f97fa2e25f1a`
- `archimantis-latistyla` open_licensed_photograph `6254afc821f2cb93a60de4b9c92a7422292929737e9110a1d471bf83968e4af7`
- `caedicia-simplex` open_licensed_photograph `668a13dbe6fc31b5fcb35930177259c96aa3f309326277e301b6e51317225d53`
- `austracantha-minax` open_licensed_photograph `9bc440f4ae79f8617dc33d5865e6007a1fa4ba8b04edc887baf54706dcb016e8`
- `trichonephila-edulis` open_licensed_photograph `afaed49976a7f2db4041659ba618927db544bdbf6cf506d8f89439690af55849`
- `maratus-volans` open_licensed_photograph `d3c7d40f8d0eeeb4f886c507b9810c40a28cbd50022353a27a49687c23c92b43`
- `cherax-destructor` open_licensed_photograph `c2d0e7e7ba67d2a4a671150d8799ae993611595fc9cf581009818ad0c2f2994b`
- `scylla-serrata` open_licensed_photograph `0587a9360d30e918c256a5888efbae7fb61b75736669666f637e24c530b7fc16`
- `callocephalon-fimbriatum` open_licensed_photograph `ce569bb154d6a26dac241c27b187e5b35de61fc22b62e131977566d6a422aaea`
- `platycercus-elegans` open_licensed_photograph `27daa588fc25508ec4904ea36c4c81161c3a3ab93eacf57a99850203829faea5`
- `platycercus-eximius` open_licensed_photograph `fd6aaff7ec549576d1b6000055f166dcfe217c09ded9511b93fa99b0efec89a1`
- `cacatua-galerita` open_licensed_photograph `6a45e525e574196b5303815ab8ad178f27d305c1a614466de2d8dc42aa323fef`
- `eolophus-roseicapilla` open_licensed_photograph `2e6030da70918e6de41c869fe4cf834de9a531553a72239edfd82c02a0a7970e`
- `cacatua-leadbeateri` open_licensed_photograph `e35ce23fe244440ed5964249e71b62ae2d1716a1c81f1be68da980e9346f6a77`
- `trichoglossus-moluccanus` open_licensed_photograph `1b3aa976af84455922a7be9c69a78865f4857cac557714f78ef2265af96b7e1f`
- `alisterus-scapularis` open_licensed_photograph `26713d42237284926b7defdc6cfc77007651bab1d96580655fe8af851c268d6a`
- `calyptorhynchus-banksii` open_licensed_photograph `d714da572187eb26bfc0b2577a8085c3436dc0525d1b24a0b602c9aabb8245be`
- `zanda-funerea` open_licensed_photograph `94fe2eb17b6bc8bbeb4f708e984beb65c24b91c9e759aabb7d8572b2f10b1f44`
- `melopsittacus-undulatus` open_licensed_photograph `4ce0c33ecdab05bb2e65adc6a048e23bf99e45ac1ad6f2a88ffc129f184196bd`
- `gymnorhina-tibicen` open_licensed_photograph `eff31fcf0445a2dc47159156b53219bd33eb32b3b9fe6407cae885a8675f8939`
- `malurus-cyaneus` open_licensed_photograph `f4f93ef6a519f98d334639ad328af0843560de6b634efeba6f2e78664718b951`
- `menura-novaehollandiae` open_licensed_photograph `100e50000f7f71c6e5d7f913d1459a9a3e44db563484f7ab30bb668ec9fafce3`
- `strepera-graculina` open_licensed_photograph `4569ff938640c3d635be1197e42f60247730180e13f87d70ce2de19ab72476ea`
- `rhipidura-leucophrys` open_licensed_photograph `dc61c177d8d827093fb46429e91526c859dc1a3426cf489c5168435e42e10cea`
- `grallina-cyanoleuca` open_licensed_photograph `8d8713af72c7b954073ab5d30a026d0b62d7542f24312cc182892f4881adafc5`
- `eopsaltria-australis` open_licensed_photograph `f228cd3f5f1b63ec320e5fd5c76cf046d591b36d0af658daf13dc32ba50ad793`
- `podargus-strigoides` open_licensed_photograph `a7e5181a915b4af675a82e4ad28bd22c25c3133f985729af76fdb6431c9ee5f8`
- `aquila-audax` open_licensed_photograph `17abba532e979aa38c7f8d34b903e05105884f7b7dad6161adb588dd101c2dd1`
- `casuarius-casuarius` open_licensed_photograph `48ea440f9cfe4778ad4a8f551dac42c097147047f52e939b60e495d4c8e34f28`
- `alectura-lathami` open_licensed_photograph `40a26fa6facec5ca210fc17eca310a51a4ea19a4011f9e1563db971b77bc6ed4`
- `ptilinopus-magnificus` open_licensed_photograph `38caa74c57f595065d32fe52021fff940a55e97cfdd84931b66b70885971ac79`
- `cygnus-atratus` open_licensed_photograph `c60c9983ffbd5d7498fe26fd40f8d369457463ce34e827e70ecb0745d4aa4034`
- `chenonetta-jubata` open_licensed_photograph `fa0328ec59c768d350eda2efdb094b8d0760931dd4959c6dd68f52e288166d7c`
- `anas-superciliosa` open_licensed_photograph `c6b138bfc88abef29caceef322565eb9aa3901a3e3a3fea17777150891aa3b5d`
- `vanellus-miles` open_licensed_photograph `a9f3f6b451064fa19085a4426fed466f40f354e50fb1757a40854c543b36057e`
- `pelecanus-conspicillatus` open_licensed_photograph `b62f42de4345b43827ecce4aa8d8932c0ab8224724e71336460d730f9380cca3`
- `threskiornis-molucca` open_licensed_photograph `b86ba1cf694e78bd6633f23995967d21af365bd6b37210689631450086ba50a7`
- `antigone-rubicunda` open_licensed_photograph `435d49cde5a532013fc28447f9bc8936e2a2d502940291f4676e30d14ef4f5e2`
- `platalea-regia` open_licensed_photograph `438a78e0a2d2e28d9fe132b23485282be73e570d2a3c200db5543407904cf4bb`
- `pandion-cristatus` open_licensed_photograph `3831d049d0c53af216c04c81c7b319cd3aae6c9810bccf32b8b0637d94cbc865`
- `ceyx-azureus` open_licensed_photograph `04816d3aee6cbcd16eb194c7a9b647bf2f17bade642cdb20d165e1561d3d7f5c`
- `eudyptula-minor` open_licensed_photograph `fac58648d2e16c9265ad1066a327cb4958826173002184d5326851cff0cb2cb1`
- `tachyglossus-aculeatus` open_licensed_photograph `84a5a1360325a806f261f548dc10065b9ee6b4172b46ceddf5f7bc348bc4cf20`
- `trichosurus-vulpecula` open_licensed_photograph `83f26c0ac3a061a0506bf687214c92abae9223e0fcb87372c6512275a7d57a11`
- `pseudocheirus-peregrinus` open_licensed_photograph `bdece4b404a4fb55916a03273686a6870718782a7d43c6ef4382d9249f03ff2d`
- `petaurus-breviceps` open_licensed_photograph `78bac0011ac5ed3982b25f4d84157963ac88d40e5eb7e38dd317982ee0168ff2`
- `petauroides-volans` open_licensed_photograph `6db9b3838a6a83678a395ef516f7c1a199c1dc0683b38b992f790485d2534088`
- `dasyurus-maculatus` open_licensed_photograph `50e14a2ac4962eeaedf164db7fe179d12dea533a340a8f7c58bab128675b4179`
- `antechinus-agilis` open_licensed_photograph `df9d7381931b90bf38a73b4dc74ee22f7861b790891fc9a568bd0ee744aa640c`
- `perameles-nasuta` open_licensed_photograph `64ea25f04d25a7df8ec7a992857557280b2b3ed272178ccbfa31d6734e37d731`
- `hydromys-chrysogaster` open_licensed_photograph `6d50ad415b53c9e043e36dd224a13ee7055befc9b164ae85706002e07afa38a9`
- `pteropus-poliocephalus` open_licensed_photograph `6e62f62aa80195b8fe36e1c45b6f140f04b3b36e33f1acaff68d77ee97e4c1cb`
- `pteropus-conspicillatus` open_licensed_photograph `d6685daa45d1ce77f9d56844da20936620d490b83b45007961df3f4ef510e639`
- `notamacropus-rufogriseus` open_licensed_photograph `1dddf9ba32a8af019f1783ef85b500551e876bdfacdf581064a1dc66b1386ff7`
- `osphranter-rufus` open_licensed_photograph `c1cb8fae93d704984fb6cd6d7d8fa1f0fe1bfdf180c1fde767777e95628f9bda`
- `dendrolagus-lumholtzi` open_licensed_photograph `a1cc884a61eb193f77c6b30d98124c801e510a116781931e1de7f021e21c18fd`
- `thylogale-thetis` open_licensed_photograph `78d9c295e4dfdfcaee99bdb31cb0f52a2be295e281514b13276655ac2ca26349`
- `setonix-brachyurus` open_licensed_photograph `973a8ee8f3a38f3034faf2546f27e2d8c9cb50cc115b4c5147d361842e390d9d`
- `notamacropus-irma` open_licensed_photograph `cb52c0e73935ad7d6505701b6b25fd67c22067e7024758b7628e3fb982c92f47`
- `chalinolobus-gouldii` open_licensed_photograph `578c77678e540987bdb48c9dbb7940bbe72e01036135fd6f2aa9175feca8c036`
- `canis-dingo` open_licensed_photograph `6ba2999d21170bc5e24131d75e732d1065002f1e1a2c86edd89c8f1ecbcd54d3`
- `eubalaena-australis` open_licensed_photograph `f61b1deb6ce05ecc0d427e5668a1ff39eaa8c047669771d0a59eb78204e00700`
- `megaptera-novaeangliae` open_licensed_photograph `d46f694c3ff9ae8c979394751fe9220f7491a7a57f49941e1ceacd4def6729cf`
- `tursiops-aduncus` open_licensed_photograph `7d15585a876fa1522e196ab0e994319fcfd0bf26e8294c2966221adfe5e735d1`
- `intellagama-lesueurii` open_licensed_photograph `5f92a61b0a9287d32ed16309693ba4adf6d6aeed189b18a5704e846ba247fbbf`
- `tiliqua-scincoides` open_licensed_photograph `f6cee295352160bb1cbecabce86dfc1891e0c64fa04b020f142b817da2d684af`
- `tiliqua-rugosa` open_licensed_photograph `293315c5b1d8aa612731c4c373398df8872104a71dfc1ae27dcf1f0eb4a13541`
- `egernia-cunninghami` open_licensed_photograph `5d7d4dd24cf553b60444c8c6e0b5a1bdd6b363f5668ce46a9d4c2b575c3056ba`
- `lophosaurus-boydii` open_licensed_photograph `da717d55bfb2a83ba6d36bb2446da2d271c95baa9d706a1752fdd3ebbff8233f`
- `chlamydosaurus-kingii` open_licensed_photograph `91a86e5a9055ece5655918cdbe1b7fca665fd038d7e4ae1f4523b35a5504e4df`
- `morelia-spilota` open_licensed_photograph `7d761e0c925dd39f5d2191d889389c6f68f7900bedcd509e279a63d7d9ddd4e2`
- `pseudechis-porphyriacus` open_licensed_photograph `bc63edb94846bff1b7c1c26aa6136ab0f0516b3386483600208925b2291dbeb8`
- `crocodylus-porosus` open_licensed_photograph `6ea796317a369f6352da39e28fa3086acc11f3e7e388cd923c6aa1f589517469`
- `chelonia-mydas` open_licensed_photograph `e4a3b62eed642053bba194ff5397f7822a6bc307c925e96578cbfbaa27b7fece`
- `chelodina-longicollis` open_licensed_photograph `ecd899e907cf2653324d99a775cb42c75d9a180c4bc8a96fa37c00bf2e976ac2`
- `pseudophryne-corroboree` open_licensed_photograph `9e4d16e45365d115149e2ad9755a21451f44044bb25005cd99594272c3905793`
- `ranoidea-caerulea` open_licensed_photograph `1d8fbfbdfc73ca5c7e2f4ffdf08571bdaaabdf1c21756276f41e530013b266e0`
- `limnodynastes-dumerilii` open_licensed_photograph `8a48c1b9fc623bc3fb723fb484e81c72f62626f9c438f966e8b23ddfc4f75ffe`
- `litoria-peronii` open_licensed_photograph `4951dee5edab785b433663609c79e60744097525e13a6cfaba3475c9d3a3c152`
- `limnodynastes-peronii` open_licensed_photograph `9dcb89e6dd774736ccde45c99070caf18cdbc6aec271f752da8db1b6c8fd3806`
- `maccullochella-peelii` open_licensed_photograph `9b6e6340bce778587729b4892d718d9ff03b82d6868a14a3a3d1b8a4368a2cd2`
- `macquaria-australasica` open_licensed_photograph `55b918c2faa5b96e1749f45fa075332fe779a8e052455bfb965576739c696b3d`
- `lates-calcarifer` open_licensed_photograph `f3c98a1d653778357c63cde42149fd6f6db9c6e5ffcd6d136853a6a7cbc223a9`
- `neoceratodus-forsteri` open_licensed_photograph `e1e755901921c27210cb96e85be938834b69e5a4dd9edfa01c595b8cb9271c79`
- `omphalotus-nidiformis` open_licensed_photograph `c269cb030529cc24b9c6fb6ee27fd36d4670ad80ef1fa7e10d85da89ef68e6e8`
- `mycena-interrupta` open_licensed_photograph `46f114ac194ae46d4e38b2d6d07e26aa4b589112c31e08187b854d6c1f150613`
- `eucalyptus-mannifera` open_licensed_photograph `83e71e6b6238a972558d01de22786254ffff4c38732b2dc995151d070fb95174`
- `eucalyptus-rossii` open_licensed_photograph `e9a07793ad8993bd27b20973750f8e5fe1f4968bf697ee15e639153a8fed9e82`
- `eucalyptus-pauciflora` open_licensed_photograph `ef0cfa51c8f00a0a68b8aa0b7bbeb30f67f512d2c44958f6e1dab6e60480eb8d`
- `eucalyptus-blakelyi` open_licensed_photograph `2da7cecc0104e3aa55ff705afb93592b1474f2b2f02d15628e1bf0b72df1e385`
- `eucalyptus-viminalis` open_licensed_photograph `0bb4354eb42e1205b54eec7ac597038d5aea2d5641e41bba2f6a4a836f379234`
- `corymbia-maculata` open_licensed_photograph `869a2d7f9dcf1ba3d15883d195f084e78f5a36d548701991b6ca4b16b8a0d31a`
- `angophora-costata` open_licensed_photograph `ce60260f45a09844ed56600c62d7dea4cdade867e6d3b5cae9b160fce1a6f7ba`
- `eucalyptus-diversicolor` open_licensed_photograph `d2f40a78deebeb21704c0b457cbbec471b54accb19a1dfd7c542974a11b4144b`
- `casuarina-cunninghamiana` open_licensed_photograph `d322bb68c3d38d5a1ae98ce57ab23974f05f124439594da7988ef6aad2604fc2`
- `acacia-dealbata` open_licensed_photograph `9a6a2e93bde7dc9b688b6e175fa4179be9df676318618491b4091e23020bfdc1`
- `brachychiton-populneus` open_licensed_photograph `7b9e02ca0e11b4b7ead4f3394fd8662b0901ea47d95c77d124da2470592cf475`
- `araucaria-cunninghamii` open_licensed_photograph `c0f1e6f53787d73dc44bb109cf6ea17d4ba6c9007d9a14b2f623e35702d9eb91`
- `nothofagus-moorei` open_licensed_photograph `ef1907ad1b4f7931aaafe639e8a7473012ff1c8e4870c34fe0320cfc39910e36`
- `ficus-macrophylla` open_licensed_photograph `e70fafe745b96770102ad965745496d953defb568c94e35320365bad75892057`
- `ficus-virens` open_licensed_photograph `81e6646dfde2833062bc118d1ec9dbe35e2d90d70118bfc9eb32fcc994e3318a`
- `melaleuca-quinquenervia` open_licensed_photograph `569d10e892d8c952c1b058461176a1587015869a31c11150a362be4bf94630db`
- `licuala-ramsayi` open_licensed_photograph `939008c053e2e8ad3252ad35d2543279feea9c80e0ec3b92d9e993e279256c7c`
- `archontophoenix-cunninghamiana` open_licensed_photograph `ddc6e3438a2b1afb0a38a27832b0b02900a5594b683e1f183ef84949bd49884b`
- `pandanus-tectorius` open_licensed_photograph `c3fb325d049548bca885472b12b85a0f0cf71fba544ccb79c6cd155d38c0e170`
- `rhizophora-stylosa` open_licensed_photograph `70f5067f2e63ca7895f5ef06d846039475066445682e0da28034b362b9e6c7ba`
- `wahlenbergia-gloriosa` open_licensed_photograph `1e9c2e00b21a507fe883e10419a7fd1c85ba838a62e2a9a16f8ce821f61c4425`
- `telopea-speciosissima` open_licensed_photograph `4e1cea3f2580c270cb83f24af9d52bedac4feea0402d0be90e60c0f4a5a76d56`
- `swainsona-formosa` open_licensed_photograph `4fb6f5c035975fecf8adf8faf6bd0cf666397f30de0ac02b5a5119aa0f5506d7`
- `nuytsia-floribunda` open_licensed_photograph `c53128588cacee57f5b7e82473da9bacf73fa6e4cda19baf519744ec8a879e8e`
- `doryanthes-excelsa` open_licensed_photograph `59106ab7753dca291ee780a1b94cbf697de566adffcdc226fa036c484bf40084`
- `pterostylis-nutans` open_licensed_photograph `7d16caf04f6cbe6e07ba9b6ea0c6662b65223c105e1f04393fc4433c2eec1520`
- `canberra-parliament-house` open_licensed_photograph `c1166f20627be85a4fe7332070ca0b1be1aa52255d788bf3e3cdc5dc22a6c92e`
- `canberra-old-parliament-house` open_licensed_photograph `2eb9f5c6d48206762158a2ad8fa53b5e55a9817c38642210466a53de6d7f3b0d`
- `aboriginal-tent-embassy-precinct` open_licensed_photograph `6682270c3c1bf83e383df142e563f3ef4157f56810d8d5d89d1f72f52dc953f5`
- `reconciliation-place-promenade-canberra` open_licensed_photograph `392524ad0c37ce1d1824ea3c06ef273d62f42162cc5cd8b320c7f18013ac838f`
- `federation-mall-civics-stage-canberra` open_licensed_photograph `2bb908f0730cf44dc363d77ee215627b2eab5fad9eb8baeae0b8ef82bbdbd4c5`
- `canberra-early-morning-centre` multimaterial_studio_plate `b28dcc4b3dc6a40d4810ad77fd85b375f99566c81d736135ba79375d7e37485a`
- `anu-hanna-neumann-hackathon-hub` multimaterial_studio_plate `97aed566892895489974d1f3381e9b8e2970eac563a7acfc308dfad8b5b41f07`
- `anu-kambri-cultural-pavilion` open_licensed_photograph `f476d15d6203d1a5e1706fe1ef256b5a38dfd76df22507622827f8bd883c253f`
- `unsw-canberra-reid-campus` multimaterial_studio_plate `8add66e049c7f41b8fc0d536d6cdee6a99c7fb9397051f68a2c6b42e683f2d4a`
- `unsw-adfa-innovation-auditorium` multimaterial_studio_plate `7fee108802f7722a1ae216da16ab7c6ee28b5c2458f1225d1b183f522e99a2a7`
- `national-convention-centre-canberra` open_licensed_photograph `c55518fb25e95df13735deaf4eddb445fff7dae8073f797e350e553ed7cdfb50`
- `telstra-tower-black-mountain` open_licensed_photograph `c68b8a87f1a4dc5847bb311ffc3ed82afa5c2d7a77d99f9f70a23f98e5599802`
- `canberra-metro-station-platform` open_licensed_photograph `429bc6420b4e6b072ac4c85d0035ed9c1c46d5a8dc595c1a7910517a9071f030`
- `commonwealth-avenue-bridge-canberra` open_licensed_photograph `567b004d9dfa8aa4cd54a0c9ccc3b59bac5bfa5d1f7824ec803d1833b98a5842`
- `kings-avenue-bridge-canberra` open_licensed_photograph `9766cb1d983ed57def18f1b76c80e2cf645053d94eb2b6dafffd0b2248c58d0f`
- `national-carillon-canberra` open_licensed_photograph `f8b5f062af9151aa5fcda72f6be2c8a20c2db90691f5b404f27be8ac632938b3`
- `captain-cook-memorial-jet-canberra` open_licensed_photograph `db7b86c899d37e1d3ccbd113ed2baf4b1dc89613368c9d1a6db4dadb56cffb56`
- `canberra-garema-place-civic-pavilion` open_licensed_photograph `3f36624cfc7b45f65c6d5cd9c8e3cf77ec6bc9737733ed4cc1a110307aa3e2a0`
- `canberra-griffin-midrise-office-building` open_licensed_photograph `4784f78a1e3020889e93e898642c29da27724a9dee1069efaa9fb3f4e63be538`
- `webizen-epoch-corridor-navigator` multimaterial_studio_plate `4c93f1cb04ed5521457a543a1d8928bb115d2e3ce740bb7dc1c51260865ca1c2`
- `melbourne-convention-exhibition-centre` open_licensed_photograph `029dc1214d7ec07f1e2e34032e15344a442eb3443d2eb4ecb868bed882b96dcf`
- `state-library-victoria` open_licensed_photograph `7ba6ca3ef576b909a733e35865d2180d4aa6228c649d0f27a3b82e876fa23e89`
- `rmit-swanston-academic-building` open_licensed_photograph `217872cc46246633793459c0985e86dd3120bafcd05b286ec0b7a220f9823186`
- `parliament-house-victoria` open_licensed_photograph `82ac718a5156d3d06f34a584a9c470c4a393ac7bb6cfa01cceb097f8c70760fa`
- `melbourne-collins-street-heritage-building` open_licensed_photograph `e35fde9333d37bb1a9c212f856c96899f8834f3318c7e18b52fbbc6922c932dd`
- `unimelb-old-quadrangle` open_licensed_photograph `71d0af49da7f6a41ce417f08e1e2f9a18828ca38262c02d98cf994691c7ea053`
- `unimelb-melbourne-connect` open_licensed_photograph `d235601baa256f9e4f884267ada08ede527577618e4d74442831eefa77ddda13`
- `melbourne-goods-shed-docklands` open_licensed_photograph `bf43377562c749d7047eeff63d0fe0ab24a2984a680d473fbf5e6c02f5c318f8`
- `melbourne-southbank-pedestrian-bridge` open_licensed_photograph `0eed4b828760fb7ef42f878aa6d49969b323210939925fe71a1b0158f6b45222`
- `icc-sydney-convention-centre` open_licensed_photograph `0b51bd0733e08509555a7beb49a157571a395af9e84a28d37a62213ff2609699`
- `circular-quay-ferry-wharf` open_licensed_photograph `90f66bba9ec1a47fe9a249318cbe601a1787f01363146046e083a7afba748fe8`
- `the-rocks-sandstone-heritage-terrace` open_licensed_photograph `98eee4bdac27dc013856584106e165ad2a3bf851490e368d76861bf4c95fd9b2`
- `sydney-central-clocktower-concourse` open_licensed_photograph `0c379dc3b180d6226f66701563847c69cceb38a11104b5535c8cf56f4cca16b1`
- `uts-broadway-innovation-podium` open_licensed_photograph `56ca50a38a2fb922ab0847f54080d466dff74ddec2dae35a3b4fce9d56cd3da7`
- `south-eveleigh-locomotive-workshop` open_licensed_photograph `e9f412217cfe1769eb79978cbde78cb74642401f4111fe28f0a37b466a96d270`
- `usyd-main-quadrangle` open_licensed_photograph `894e1e0ca79e482cce1b3835bf7646189cc43d3235d6ec7a742e3415bbe1667d`
- `unsw-sydney-scientia-pavilion` multimaterial_studio_plate `1a57290f39c636a2452eea6cf73c836011e82ed2813c27a770ddfcd40fe395a6`
- `brisbane-convention-exhibition-centre` open_licensed_photograph `e360661505c04bd750d983a3e409b1dc0735d1a0421c21e3e3df3a929931340d`
- `south-bank-grand-arbour-brisbane` open_licensed_photograph `89148ed971fb410c9661a08973ade21cb0546db238c3874aea45dc1e238400d3`
- `qut-gardens-point-stem-hub` open_licensed_photograph `6cffafb45c38bf8be6b2bb8919ede05fc20d757865f89c8f7387be250c015962`
- `brisbane-tc-beirne-startup-precinct` open_licensed_photograph `1c029c3f28cec1741e796ede66f74915fe01426b77f52a16129569f8314d6102`
- `griffith-gold-coast-knowledge-building` open_licensed_photograph `551488bc18244114a9f2777f88a0df1a428cdf454687888211947c744218d9e8`
- `cairns-convention-centre` open_licensed_photograph `b38cc4c7743f1243bdaf0454b696015a0de4bc37cfa3b3e9669278c28682688d`
- `cairns-reef-fleet-terminal-wharf` multimaterial_studio_plate `73b4be7818bd876bf3500bc5eaf5be042fe17944b120aab06367f2dd746d1a31`
- `jcu-cairns-tropical-research-hub` multimaterial_studio_plate `51f4cf0dd0de1e858302df14e46236e9ac5630055355c3a708d29dffa470c862`
- `perth-convention-exhibition-centre` open_licensed_photograph `470ab72bd987158d32c143d8436335d1f398bf539a5edf2a6f137ea2d4d33b06`
- `elizabeth-quay-footbridge-perth` open_licensed_photograph `11cad6e962575530e001609e8619f1048f34f13ea1ff1dd7e7bda44d81261dfe`
- `showground-heritage-grandstand` multimaterial_studio_plate `52dd789132c06c95d0d46f7c9ff445dfcae0ccd20534a4aa3bcdde290a4e33d2`
- `showground-poultry-craft-pavilion` multimaterial_studio_plate `b791176e4b9bc553b3a8f6753c4b052b21431bfc36adc3728615cb3637045a25`
- `showground-caretaker-gatehouse` multimaterial_studio_plate `59bcae5f565bbf4f2ff2b7ca583e31a0c20050e02ef6ab2128995f703a944285`
- `caravan-park-boom-gate-office` multimaterial_studio_plate `9fa646840bf9a386524cf9296b360c7a49f3eb21d862238dabf59fa3c3c44d6d`
- `dump-point-water-fill-station` multimaterial_studio_plate `b79c8a1f8048327f084b476f74b6528dcb76c24de4d26367fb6af58c8b2d9d2b`
- `highway-rest-area-shelter-bay` multimaterial_studio_plate `e108150d6a7559d191475fd3e858993fbd188f1681089b1a495437b354e18625`
- `country-main-street-verandah-shopfront` multimaterial_studio_plate `b87b1db237bbb62d2d925bfdd762655dc863b63f2b28195e46fb64f82bcfdbf1`
- `country-bakery-general-store` multimaterial_studio_plate `be818ab09574c3f1b90607b5d3f83e3a4a1fb404b25ccb9651b0b64326201461`
- `regional-war-memorial-cenotaph` multimaterial_studio_plate `d2dd977eb19eff94210b319fbd0179644dfca8d2f66020350282859d0da15b0a`
- `cfs-rfs-rural-fire-shed` multimaterial_studio_plate `0adf7f5102d1b6434e0b7a15cbae27b1946a34a6086ef1155f58cb3922bb6a29`
- `ev-highway-service-roadhouse` multimaterial_studio_plate `542902aae5bfabdbadb477f4a8240a4e10fa2798bd0d55ab2813e0695a7e4f7f`
- `port-douglas-sugar-wharf-pavilion` multimaterial_studio_plate `3657ae1f2d5ead6cb18f9a54625d744285c1959836c9fa3dac92de3c6765430d`
- `daintree-cable-ferry` multimaterial_studio_plate `80f53b5cc7977656223fb08ebbfe775025bb82a41c017b0335f7132ba796258d`
- `nullarbor-roadhouse-waypoint` multimaterial_studio_plate `bdfbc2518c2a0c3acd9a7401e90b27a276f33090530092895c28dfbc5008a2eb`
- `showground-epic-canberra` multimaterial_studio_plate `a55c3c6366c901c6f0d26d7c1174abad977a3c4bff2ccfb55e69bcb18c00192b`
- `showground-queanbeyan` multimaterial_studio_plate `5dc5f05fb5dd3969b68efe10a8f71d17379e699f6b21f1af66ac81aefbac1e4a`
- `showground-bungendore` multimaterial_studio_plate `3488f79b800526ddd311f9dd58c9b9e16c2f58d35c3d046db1aa57eefa1baecc`
- `showground-braidwood` multimaterial_studio_plate `9aaed319821006ce15e25a3f0aca8e6ff37f5bf06adafba8879e0db4148f4add`
- `showground-captains-flat` multimaterial_studio_plate `6ad4f01407ac24a2ad235741e981dc7a6b640255dc6f666fa0b36a854b2a7589`
- `showground-yass` multimaterial_studio_plate `5c178838339c0b59aa8cc5f9dee134a9002d4458d412a89a2d31eae834fcb422`
- `showground-tumbarumba` multimaterial_studio_plate `151339af6a3fdaf7060454f54962f7f3b5c229333d00d8ee57958b7ad9094f01`
- `showground-tumut` multimaterial_studio_plate `48967f04c7cd2996cc9fd22d35a0dddd31e543bbf37c3a24da5451f4c2aa09dc`
- `campground-talbingo-jounama` multimaterial_studio_plate `a2e29ba4e6d96839d814fd4a7db514eb55b4bc0eb949fc67f157127c9625c0da`
- `showground-albury` multimaterial_studio_plate `a79488215dbf5c96997d57261083cb5a01fafca8b4ef825e09bb4553e07f68e9`
- `showground-mansfield` multimaterial_studio_plate `cfd3cbead5fbe7053901748527f41a8c0284a5637fa50e1ace2ec13d2cb1fd99`
- `showground-moruya` multimaterial_studio_plate `c8a6cb5a22159d0a8767fd529810e97b3dcb47340697e2acf46ab18c65e4cd38`
- `showground-eden` multimaterial_studio_plate `9b39228f16b164dc33238b435681eb7fb6849eac34f413ba74ad306eeed536de`
- `showground-coffs-harbour` multimaterial_studio_plate `fd8a24c817c5743f9b3228856371fa3245e9888f68b3234c08fed047c148c284`
- `showground-bellingen` multimaterial_studio_plate `7b62687f071e3b4cbfce70e92f582e3a8650d4dd17721e5bb9d98b63bd6cf2b8`
- `showground-karuah` multimaterial_studio_plate `9a637b53f7086f6a3e42510d0aee7fa4cbfeb7a56e8bdb865d782db33c6b7655`
- `showground-moree` multimaterial_studio_plate `6fbe892cefebd9c7c5a98f382b2141b06b1f3d9099c09950a55d7077bdb85348`
- `showground-lismore` multimaterial_studio_plate `2f1014e52d5eea3e3f93f68279900a398200f1aedb223742f4d71638680e052a`
- `showground-casino` multimaterial_studio_plate `776c33b947df60c9525aef3191ef831622cb93fadf4dbf2f7c9ffb8384c525d1`
- `showground-mullumbimby` multimaterial_studio_plate `e076bb94e15671317e28c617e94ae61f487edaa621ff7b4ff5b76979a752e07d`
- `noosa-main-beach-boardwalk` multimaterial_studio_plate `8301f3ff2081ab8814205bd711b69bd8ad556b3bd17d69301600e90810b8f79e`
- `pomona-majestic-rail-precinct` multimaterial_studio_plate `83b8c8b2527fa02addc513d5dc13385f0352bec303ec1ebaa1f6bc66c4322fe0`
- `gympie-mary-valley-station-hall` multimaterial_studio_plate `6f84cdf74ed3d385c85a898d95e32ff6bf6edc0f53097dc338d5f41a02f35f78`
- `gold-coast-southport-broadwater-pier` multimaterial_studio_plate `5c3a7d9a9b209ca076c9f79678b255dffa6da200e9669d216000ef4aed849e6f`
- `airlie-beach-lagoon-esplanade` multimaterial_studio_plate `f4879ae49e68a11456ef74434042bf9d303a8ead60ed9856b87880326c8b17aa`
- `port-douglas-rex-four-mile-lookout` multimaterial_studio_plate `19f76ff5c333c2c319584810b4871d4bb63ff7cb02d0eed78b9a2f96c020a12f`
- `mossman-gorge-visitor-gateway` multimaterial_studio_plate `8a6565982eac515e58faa5c7094390ba033c66440d95682b1dbe8cdfc27c14d1`
- `canberra-metro-lrv-tram` open_licensed_photograph `812a577b27822beba93a5b97d5a140dbafe9b37de5fd56c36aefb32ad951fd39`

## Plenum zone staging

Assets indexed: 266
.hmc SHA-256 values recorded on assets: 266
.hmc byte sizes recorded: 266
Assembly .10d byte sizes recorded: 266
PBR .10d byte sizes recorded: 266
Triangle counts recorded: 266
Triangle count min / max: 1616 / 213256
AABB min and max both present: 266
Completeness score min / max: 100 / 100
Assets at completeness 100: 266
Assets with a deferred Story Capsule socket or anchor: 16
Deferred Story Capsule rows: 46
Rows whose form is socket: 31
Corridor-binding rows: 83

No private residential coordinates are copied. Corridor bindings use public route names, biome ids, and the 2013-2026 HistoricalEpochClock only.

Corridor catalog note: loaded

## Index disagreements

Verifier PASS rows whose local SKL2/MRP1/EONT/GTOP/VBC1 read was not all pass: 0

_None._

## Gate

- UTF-8 JSON parse of both queue files: True
- SHA-256 fields checked after write: 1697
- SHA-256 fields that are not 64 hex characters: 0
- Report exists and states verifier exit code 0: True
- Expansion process exit was 0: True
- Expansion log summary agrees with the process exit: True
- Refinement process exit was 0: True
- Refinement log summary agrees: True
- Pass 3 process exit was 0: True
- Pass 3 log summary agrees: True
- Queue schema is v3 and launched is false: True
- Queue paths missing: 0
- epochs-and-corridors.q42 bundled: True
- pass: true
- Reason: all gate conditions hold

This report does not claim 266/266 unless the expansion, refinement, and pass 3 sections above show exit 0, checked 266, and failed 0.

## Files written

- `C:\github\synth\scripts\world-expansion\colab-enrichment-queue.json`
- `C:\github\synth\scripts\world-expansion\plenum-zone-staging.json`
- `C:\github\synth\scripts\world-expansion\FLEET-EXPANSION-REPORT.md`
- `C:\github\synth\scripts\world-expansion\expansion-registry.json`
- `C:\github\synth\scripts\world-expansion\wave-verdicts.json`
- `C:\github\synth\scripts\world-expansion\refinement-verdicts.json`
- `C:\github\synth\scripts\world-expansion\colab-argument-staging-receipt.json`
