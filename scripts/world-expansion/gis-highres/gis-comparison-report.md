# High-Resolution GIS Comparison Report — Cotter Reserve (ACT) & Talbingo / Jounama Pondage / Tumut 3 (NSW)

**Copyright (c) 2026 Timothy Charles Holborn.** Licensed under **CC BY-NC-ND 4.0**.  
**Upstream Vector Attribution:** OpenStreetMap vector data (c) OpenStreetMap contributors (**ODbL-1.0**).  
**Elevation Source:** OpenTopoData SRTM30m API (https://api.opentopodata.org/v1/srtm30m) (Cotter SRTM30m bounds `462.0–665.0 m` independently cross-validated against `region.json` Copernicus WorldDEM-30 `459.09–667.75 m`, Δ ≤ 2.9 m).  
**Generated (UTC):** `2026-12-11T00:38:57.055121+00:00`

---

## 1. Executive Summary of Coordinate & Feature Improvements

| Metric | Cotter Baseline (`region.json` / 30m WorldDEM + small cache) | Cotter High-Res GIS (`cotter-highres-gis.json`) | Talbingo Baseline (`campground-talbingo-jounama.osm.json`) | Talbingo High-Res GIS (`talbingo-highres-gis.json`) |
|---|---:|---:|---:|---:|
| **WGS84 BBox (S, W, N, E)** | `(-35.3282, 148.9473, -35.3238, 148.9527)` (OSM cache ~0.5 km) | `(-35.335, 148.930, -35.315, 148.960)` (`2721.6 m × 2223.9 m`) | `(-35.5828, 148.2966, -35.5772, 148.3034)` (~0.6 km town only) | `(-35.610, 148.275, -35.560, 148.325)` (`4521.5 m × 5559.8 m`) |
| **Raw OSM Elements** | 1675 (`39` ways, `11` rels) | **10851** (`522` ways, `17` rels) | 1703 (`68` ways, `2` rels) | **11036** (`325` ways, `15` rels) |
| **Roads & Tracks** | 4 polylines (1262 verts) | **197** features (`50095.5 m`, `3210` verts) | Unclassified raw ways | **90** features (`83206.4 m`, `2746` verts) |
| **Hydrography (Waterways + Polygons)** | 0 in `region.json` | **83** waterways (`90894.0 m`) + **7** water polygons (`2419` verts) | Town-only slice | **15** waterways (`28619.9 m`) + **3** water polygons (`1158` verts) |
| **Bridges** | 0 in `region.json` | **10** surveyed bridges | 0 | **3** surveyed bridges |
| **Dams / Power / Hydro Infrastructure** | 0 in `region.json` | **229** features | 0 (missed Tumut 3 & Talbingo Dam) | **210** features |
| **Landmarks & Recreation** | 3 coarse clusters | **219** POIs/areas + **59** buildings | Town-only POIs | **39** POIs/areas + **81** buildings |
| **Elevation Range (m ASL)** | `459.09 m .. 667.75 m` (WorldDEM-30 resampled to 10 m) | **`462.0 m .. 665.0 m`** (relief `203.0 m`, `25×31` = `775` pts) | None (no DEM) | **`353.0 m .. 1083.0 m`** (relief `730.0 m`, `33×33` = `1089` pts) |
| **DEM Cross-Check** | Copernicus WorldDEM-30 baseline | Matches `region.json` WorldDEM-30 within `≤ 2.9 m` (`462–665 m` vs `459.1–667.8 m`) | None | OpenTopoData SRTM30m (`353.0–1083.0 m`); Open-Meteo returned HTTP 429 |

---

## 2. Cotter Reserve / Campground (ACT) — Surveyed Feature Verification

- **BBox:** `(-35.335, 148.930, -35.315, 148.960)`
- **Local ENU Origin:** `lat=-35.326, lon=148.950` (identical to `cotter-drive/region.json` so coordinates drop in directly without frame drift)
- **Elevation Range:** `462.0 m` (Murrumbidgee / Cotter confluence gorge) to `665.0 m` (Bullen Range / surrounding ridges), mean `528.637 m`, total valley relief `203.0 m`.
- **Key Improvements over `cotter-drive/region.json`:**
  1. Adds full surveyed `Cotter River` & `Murrumbidgee River` bank polygons and waterway centrelines (completely absent in `region.json`).
  2. Captures `Cotter Dam` / weir infrastructure, `Cotter Campground` loop, `Paddy's River Road`, `Brindabella Road`, `Cotter Road`, and surveyed road/foot bridges.
  3. Expands coverage from the 500 m `cotter-picnic-shelter.osm.json` cache to the full `2.73 km × 2.22 km` Cotter valley corridor.

| Target Feature | Matched OSM Features | Total Vertices | Sample Named Matches |
|---|---:|---:|---|
| `cotter_river` | 6 | 446 | Cotter River |
| `murrumbidgee_river` | 4 | 497 | Murrumbidgee River |
| `cotter_dam_or_weir` | 44 | 653 | Cotter Dam, Cotter Dam Discovery Trail |
| `cotter_campground` | 2 | 19 | Camp Cottermouth, Cotter Campground |
| `cotter_road` | 15 | 269 | Cotter Road |
| `paddys_river_road` | 3 | 62 | Paddys River Road |
| `brindabella_road` | 2 | 253 | Brindabella Road |
| `bridges` | 11 | 25 | Cotter Dam Discovery Trail, Cotter Road |
| `picnic_areas` | 42 | 289 | Casuarina Sands Road, Cotter Avenue |

---

## 3. Talbingo / Jounama Pondage / Tumut 3 (NSW) — Surveyed Feature Verification

- **BBox:** `(-35.610, 148.275, -35.560, 148.325)`
- **Local ENU Origin:** `lat=-35.585, lon=148.300`
- **Elevation Range:** `353.0 m` (Jounama Pondage / Tumut River valley floor) to `1083.0 m` (steep Snowy Mountains valley walls & Talbingo Dam ridge), mean `519.483 m`, total valley relief `730.0 m`.
- **Key Improvements over `campground-talbingo-jounama.osm.json`:**
  1. Expands coverage from the 600 m town-centre cache to the full `4.53 km × 5.56 km` Talbingo / Jounama Pondage / Tumut 3 hydro-electric valley.
  2. Captures full `Jounama Pondage` shoreline polygon, `Jounama Dam` & `Jounama Small Hydro Power Station`, `Tumut River`, `Lower Tumut Switching Station` / 330 kV transmission corridor & hydro infrastructure (`210` features), `Snowy Mountains Highway` (B72), Talbingo town street grid, and recreation/campground areas. *(Note: no OSM `leisure=slipway` / boat ramp tag is mapped inside the requested bbox, and the main Talbingo Dam wall / Tumut 3 penstock chute lies just south of `-35.610` around `-35.620..-35.640`.)*
  3. Provides the first real surveyed Snowy Mountains valley elevation grid (`33×33` = `1089` points, `730.0 m` vertical relief) for Talbingo, replacing flat procedural assumptions.

| Target Feature | Matched OSM Features | Total Vertices | Sample Named Matches |
|---|---:|---:|---|
| `jounama_pondage` | 8 | 716 | Jounama Creek, Jounama Dam, Jounama Dam Road, Jounama Pondage, Jounama Small Hydro Power Station |
| `tumut_river` | 3 | 164 | Tumut River |
| `tumut_3_power_station` | 206 | 460 | Lower Tumut Switching Station, Talbingo ZS |
| `talbingo_dam` | 4 | 74 | Jounama Dam, Jounama Dam Road |
| `snowy_mountains_highway_b72` | 3 | 181 | Snowy Mountains Highway |
| `talbingo_town_streets` | 17 | 253 | Bridle Street, Clayton Street, Day Street, Lampe Street, Miles Franklin Drive |
| `caravan_holiday_park` | 18 | 86 | Talbingo, Talbingo Country Club, Talbingo MTB Bike Skills Park & Trailhead, Talbingo MTB Skills Park Access, Talbingo MTB Skills Park Trail |
| `boat_ramp` | 0 | 0 | (unnamed tagged geometry) |

---

## 4. Artefact Provenance & Integrity

- `cotter-highres-gis.json` — full WGS84 + ENU + elevation layers for Cotter Reserve (ACT)
- `cotter-highres-gis.n3` — RDF/N3 provenance summary for QualiaDB `.q42` compilation
- `talbingo-highres-gis.json` — full WGS84 + ENU + elevation layers for Talbingo / Jounama Pondage / Tumut 3 (NSW)
- `talbingo-highres-gis.n3` — RDF/N3 provenance summary for QualiaDB `.q42` compilation
- `C:\github\poiesis\showground-talbingo-tumut\gis-highres-summary.json` — compact Talbingo GIS summary for the poiesis showground/precinct asset
