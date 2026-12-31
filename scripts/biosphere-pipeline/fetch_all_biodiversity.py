"""Fetch ALA Name Matching + ALA Biocache Occurrence Facets + GBIF Species Backbone
for all non-cosmic living species in C:\github\eco-intent (excluding homo-sapiens).
Caches results to C:\github\eco-intent\groundcover-pipeline\sources\<slug>.json.
"""
import json
import time
import urllib.parse
import urllib.request
import datetime
import pathlib

SOURCES_DIR = pathlib.Path(r"C:\github\eco-intent\groundcover-pipeline\sources")
SOURCES_DIR.mkdir(parents=True, exist_ok=True)
SE_STATES = ["New South Wales", "Victoria", "Australian Capital Territory", "Tasmania", "South Australia", "Queensland"]

ALL_SPECIES = [
    # Wave 1: 13 registry groundcovers + 4 additional herbaceous/tussock groundcovers + 6 extracted crops/macrophytes
    ("rytidosperma-caespitosum", "Rytidosperma caespitosum", "Plantae"),
    ("microlaena-stipoides", "Microlaena stipoides", "Plantae"),
    ("austrostipa-scabra", "Austrostipa scabra", "Plantae"),
    ("lolium-perenne", "Lolium perenne", "Plantae"),
    ("taraxacum-officinale", "Taraxacum officinale", "Plantae"),
    ("hypochaeris-radicata", "Hypochaeris radicata", "Plantae"),
    ("microseris-walteri", "Microseris walteri", "Plantae"),
    ("plantago-lanceolata", "Plantago lanceolata", "Plantae"),
    ("trifolium-repens", "Trifolium repens", "Plantae"),
    ("dichondra-repens", "Dichondra repens", "Plantae"),
    ("wahlenbergia-capillaris", "Wahlenbergia capillaris", "Plantae"),
    ("bulbine-bulbosa", "Bulbine bulbosa", "Plantae"),
    ("chrysocephalum-apiculatum", "Chrysocephalum apiculatum", "Plantae"),
    ("themeda-triandra", "Themeda triandra", "Plantae"),
    ("poa-labillardierei", "Poa labillardierei", "Plantae"),
    ("lomandra-longifolia", "Lomandra longifolia", "Plantae"),
    ("anigozanthos-manglesii", "Anigozanthos manglesii", "Plantae"),
    # 6 Extracted Crops & Wetland Macrophytes
    ("camelina-sativa", "Camelina sativa", "Plantae"),
    ("helianthus-annuus", "Helianthus annuus", "Plantae"),
    ("solanum-lycopersicum", "Solanum lycopersicum", "Plantae"),
    ("brassica-oleracea", "Brassica oleracea", "Plantae"),
    ("daucus-carota", "Daucus carota", "Plantae"),
    ("phragmites-australis", "Phragmites australis", "Plantae"),
    # Wave 2 & Relocated Canopy / Shrub / Grafted Cultivar Flora (15)
    ("corymbia-aparrerinja", "Corymbia aparrerinja", "Plantae"),
    ("eucalyptus-camaldulensis", "Eucalyptus camaldulensis", "Plantae"),
    ("eucalyptus-dalrympleana", "Eucalyptus dalrympleana", "Plantae"),
    ("eucalyptus-melliodora", "Eucalyptus melliodora", "Plantae"),
    ("eucalyptus-regnans", "Eucalyptus regnans", "Plantae"),
    ("acacia-pycnantha", "Acacia pycnantha", "Plantae"),
    ("banksia-integrifolia", "Banksia integrifolia", "Plantae"),
    ("bursaria-spinosa", "Bursaria spinosa", "Plantae"),
    ("callistemon-sieberi", "Callistemon sieberi", "Plantae"),
    ("dicksonia-antarctica", "Dicksonia antarctica", "Plantae"),
    ("xanthorrhoea-australis", "Xanthorrhoea australis", "Plantae"),
    ("atriplex-nummularia", "Atriplex nummularia", "Plantae"),
    ("citrus-sinensis", "Citrus sinensis", "Plantae"),
    ("malus-domestica", "Malus domestica", "Plantae"),
    ("millettia-pinnata", "Millettia pinnata", "Plantae"),
    ("jatropha-curcas", "Jatropha curcas", "Plantae"),
    # Fauna: 8 Wild + 3 Extracted Domesticated/Vermiculture
    ("macropus-giganteus", "Macropus giganteus", "Animalia"),
    ("wallabia-bicolor", "Wallabia bicolor", "Animalia"),
    ("phascolarctos-cinereus", "Phascolarctos cinereus", "Animalia"),
    ("vombatus-ursinus", "Vombatus ursinus", "Animalia"),
    ("ornithorhynchus-anatinus", "Ornithorhynchus anatinus", "Animalia"),
    ("dacelo-novaeguineae", "Dacelo novaeguineae", "Animalia"),
    ("corvus-coronoides", "Corvus coronoides", "Animalia"),
    ("varanus-varius", "Varanus varius", "Animalia"),
    ("iridomyrmex-purpureus", "Iridomyrmex purpureus", "Animalia"),
    ("gallus-gallus-domesticus", "Gallus gallus", "Animalia"),
    ("ovis-aries", "Ovis aries", "Animalia"),
    ("eisenia-fetida", "Eisenia fetida", "Animalia"),
]

def get_json(url):
    req = urllib.request.Request(url, headers={"User-Agent": "intenteco-biodiversity-pipeline/0.2"})
    with urllib.request.urlopen(req, timeout=20) as r:
        return json.loads(r.read().decode("utf-8"))

fetched = 0
cached = 0
for slug, name, kingdom in ALL_SPECIES:
    out_file = SOURCES_DIR / f"{slug}.json"
    if out_file.exists():
        cached += 1
        continue
    q = urllib.parse.quote(name)
    rec = {
        "slug": slug,
        "query_name": name,
        "kingdom_filter": kingdom,
        "retrieved_at": datetime.datetime.now(datetime.timezone.utc).isoformat(),
        "raw": {},
        "errors": []
    }
    try:
        rec["raw"]["ala_namematching"] = get_json(f"https://api.ala.org.au/namematching/api/search?q={q}")
    except Exception as e:
        rec["errors"].append(f"ala_namematching: {e}")
    try:
        rec["raw"]["gbif_match"] = get_json(f"https://api.gbif.org/v1/species/match?name={q}&kingdom={kingdom}")
    except Exception as e:
        rec["errors"].append(f"gbif_match: {e}")
    try:
        lsid = rec["raw"].get("ala_namematching", {}).get("taxonConceptID")
        fq = urllib.parse.quote(f'lsid:"{lsid}"' if lsid else f'taxon_name:"{name}"')
        occ = get_json(f"https://api.ala.org.au/occurrences/occurrences/search?q={fq}&pageSize=0&facets=stateProvince&flimit=15")
        counts = {}
        for f in occ.get("facetResults", []):
            for item in f.get("fieldResult", []):
                counts[item.get("label")] = item.get("count")
        rec["raw"]["ala_occurrence_state_facets"] = {"totalRecords": occ.get("totalRecords"), "stateProvince": counts}
    except Exception as e:
        rec["errors"].append(f"ala_occurrences: {e}")

    ala = rec["raw"].get("ala_namematching", {})
    gb = rec["raw"].get("gbif_match", {})
    occ = rec["raw"].get("ala_occurrence_state_facets", {})
    st = occ.get("stateProvince", {})
    rec["summary"] = {
        "ala_matched_name": ala.get("scientificName") or gb.get("canonicalName") or name,
        "ala_authorship": ala.get("scientificNameAuthorship", ""),
        "ala_rank": ala.get("rank") or gb.get("rank"),
        "ala_match_type": ala.get("matchType") or gb.get("matchType"),
        "apc_taxon_concept": ala.get("taxonConceptID"),
        "family": ala.get("family") or gb.get("family"),
        "order": ala.get("order") or gb.get("order"),
        "ala_vernacular": ala.get("vernacularName"),
        "gbif_usage_key": gb.get("usageKey"),
        "gbif_scientific_name": gb.get("scientificName"),
        "gbif_status": gb.get("status"),
        "ala_total_occurrences": occ.get("totalRecords"),
        "ala_se_state_occurrences": {s: st.get(s, 0) for s in SE_STATES},
    }
    out_file.write_text(json.dumps(rec, indent=2, ensure_ascii=False), encoding="utf-8")
    s = rec["summary"]
    print(f"FETCHED {slug:<28} concept={s['apc_taxon_concept']} gbif={s['gbif_usage_key']} occ={s['ala_total_occurrences']}")
    fetched += 1
    time.sleep(0.2)

print(f"Biodiversity source cache ready: cached={cached}, newly_fetched={fetched}")
