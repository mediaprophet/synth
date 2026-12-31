"""Fetch authoritative identifiers and occurrence evidence for groundcover taxa.

Sources queried (public, unauthenticated APIs):
  - ALA name matching  (APC/APNI taxon concept, family, vernacular)
  - GBIF backbone match (usageKey, accepted status)
  - ALA occurrence facets by stateProvince (commonness evidence for SE Australia)

Writes  groundcover-pipeline/sources/<slug>.json  (raw + summary, with retrieval time).
Usage:  python tools/fetch_sources.py [slug ...]
"""
import json, sys, time, urllib.parse, urllib.request, datetime, pathlib

ROOT = pathlib.Path(__file__).resolve().parents[1]
REG = json.loads((ROOT / "species-registry.json").read_text(encoding="utf-8-sig"))
OUT = ROOT / "sources"
OUT.mkdir(exist_ok=True)
SE_STATES = ["New South Wales", "Victoria", "Australian Capital Territory", "Tasmania", "South Australia"]


def get(url):
    req = urllib.request.Request(url, headers={"User-Agent": "intenteco-groundcover-pipeline/0.1"})
    with urllib.request.urlopen(req, timeout=30) as r:
        return json.loads(r.read().decode("utf-8"))


def fetch(sp):
    name = sp["query_name"]
    q = urllib.parse.quote(name)
    rec = {"slug": sp["slug"], "query_name": name,
           "retrieved_at": datetime.datetime.now(datetime.timezone.utc).isoformat(), "raw": {}, "errors": []}
    try:
        rec["raw"]["ala_namematching"] = get(f"https://api.ala.org.au/namematching/api/search?q={q}")
    except Exception as e:
        rec["errors"].append(f"ala_namematching: {e}")
    try:
        rec["raw"]["gbif_match"] = get(f"https://api.gbif.org/v1/species/match?name={q}&kingdom=Plantae")
    except Exception as e:
        rec["errors"].append(f"gbif_match: {e}")
    try:
        # Prefer the APC concept matched by ALA (so synonyms and sections count correctly).
        lsid = sp.get("occurrence_lsid") or rec["raw"].get("ala_namematching", {}).get("taxonConceptID")
        fq = urllib.parse.quote(f'lsid:"{lsid}"' if lsid else f'taxon_name:"{name}"')
        occ = None
        for attempt in range(3):
            try:
                occ = get("https://api.ala.org.au/occurrences/occurrences/search?q="
                          f"{fq}&pageSize=0&facets=stateProvince&flimit=20")
                break
            except Exception:
                if attempt == 2:
                    raise
                time.sleep(3)
        rec["occurrence_query"] = urllib.parse.unquote(fq)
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
        "ala_matched_name": ala.get("scientificName"),
        "ala_authorship": ala.get("scientificNameAuthorship"),
        "ala_rank": ala.get("rank"),
        "ala_match_type": ala.get("matchType"),
        "ala_synonym_type": ala.get("synonymType"),
        "apc_taxon_concept": ala.get("taxonConceptID"),
        "family": ala.get("family") or gb.get("family"),
        "order": ala.get("order") or gb.get("order"),
        "ala_vernacular": ala.get("vernacularName"),
        "gbif_usage_key": gb.get("usageKey"),
        "gbif_scientific_name": gb.get("scientificName"),
        "gbif_status": gb.get("status"),
        "gbif_match_type": gb.get("matchType"),
        "ala_total_occurrences": occ.get("totalRecords"),
        "ala_se_state_occurrences": {s: st.get(s, 0) for s in SE_STATES},
    }
    return rec


def main():
    wanted = set(sys.argv[1:])
    for sp in REG["species"]:
        if wanted and sp["slug"] not in wanted:
            continue
        rec = fetch(sp)
        (OUT / f"{sp['slug']}.json").write_text(json.dumps(rec, indent=2, ensure_ascii=False), encoding="utf-8")
        s = rec["summary"]
        print(f"{sp['slug']:<28} ALA={s['ala_matched_name']} [{s['ala_rank']}/{s['ala_match_type']}] "
              f"GBIF={s['gbif_usage_key']} occ={s['ala_total_occurrences']} errs={len(rec['errors'])}")
        time.sleep(0.5)


if __name__ == "__main__":
    main()
