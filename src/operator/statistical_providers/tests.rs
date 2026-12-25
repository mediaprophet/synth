// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;

#[test]
fn detects_abs_pdh_and_dbnomics_urls() {
    let abs = detect_provider_from_url(
        "https://data.api.abs.gov.au/rest/data/ABS,CPI,1.1.0/1.10001.10.8.Q?format=csv",
    )
    .expect("ABS detected");
    assert_eq!(abs.id, "abs");
    assert_eq!(abs.family, StatisticalProviderFamily::SdmxRest);
    assert!(!abs.requires_api_key);

    let pdh = detect_provider_from_url(
        "https://stats-nsi-stable.pacificdata.org/rest/data/SPC,DF_POP/all",
    )
    .expect("PDH detected");
    assert_eq!(pdh.id, "spc_pdh");
    assert_eq!(pdh.family, StatisticalProviderFamily::SdmxRest);

    let dbn = detect_provider_from_url("https://api.db.nomics.world/v22/series/ABS/CPI")
        .expect("DBnomics detected");
    assert_eq!(dbn.id, "dbnomics");
    assert_eq!(dbn.family, StatisticalProviderFamily::MetaAggregator);
}

#[test]
fn builds_incremental_sdmx_url_and_two_hop_provenance() {
    let inc = build_sdmx_incremental_url(
        "https://data.api.abs.gov.au/rest/data/ABS,CPI,1.1.0/1.10001.10.8.Q?format=csv",
        "2026-09-01T00:00:00Z",
    );
    assert!(inc.ends_with("&updatedAfter=2026-09-01T00:00:00Z"));

    let n3 = emit_statistical_provenance_n3(
        "https://data.webizen.au/statistics/abs-cpi-v2",
        "https://api.db.nomics.world/v22/series/ABS/CPI",
        "ABS",
        Some("dbnomics"),
        "https://creativecommons.org/licenses/by/4.0/",
        "2026-12-06T01:00:00Z",
        "deadbeef",
        Some("https://data.webizen.au/statistics/abs-cpi-v1"),
    );
    assert!(n3.contains("viaAggregator> \"dbnomics\""));
    assert!(n3.contains("wasRevisionOf> <https://data.webizen.au/statistics/abs-cpi-v1>"));
}

#[test]
fn canonicalizes_edition_scoped_jurisdictions_distinctly() {
    let a = canonicalize_jurisdiction_iri("ASGS_2016", "801051053");
    let b = canonicalize_jurisdiction_iri("ASGS_2021", "801051053");
    assert_ne!(a, b);
}
