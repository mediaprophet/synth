// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! International Statistical Sphere — Multi-Provider Registry & Adapter Primitives.
//!
//! Consolidates 30+ global, multilateral, regional, and peer national statistical APIs
//! (ABS, SPC PDH.stat, OECD, IMF, UNdata, BIS, Eurostat, ECB, ILOSTAT, WHO GHO,
//! FAOSTAT, UN Comtrade, WTO, UNICEF, UNESCO UIS, UNIDO, UNCTADstat, EIA, ADB KIDB,
//! IDB, AfDB, CEPALSTAT, FRED, Stats NZ, UK ONS, StatCan, US Census/BEA/BLS, and
//! meta-aggregators DBnomics, Google Data Commons, and OWID) into 5 protocol families.

use serde::{Deserialize, Serialize};

mod catalog;
#[cfg(test)]
mod tests;

pub use catalog::STATISTICAL_PROVIDERS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatisticalProviderFamily {
    SdmxRest,
    ODataV4,
    MetaAggregator,
    CustomRestCkan,
    SpatialTabular,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatisticalProviderDescriptor {
    pub id: &'static str,
    pub name: &'static str,
    pub family: StatisticalProviderFamily,
    pub portal_url: &'static str,
    pub api_base: &'static str,
    pub requires_api_key: bool,
    pub api_key_header: Option<&'static str>,
    pub rate_limit_per_min: u32,
    pub supports_updated_after: bool,
    pub default_licence: &'static str,
    pub coverage: &'static str,
}

/// Identify a known statistical provider from any pasted Data Explorer or REST URL.
pub fn detect_provider_from_url(url: &str) -> Option<&'static StatisticalProviderDescriptor> {
    let lower = url.to_ascii_lowercase();
    STATISTICAL_PROVIDERS
        .iter()
        .find(|p| {
            let api_host = p
                .api_base
                .trim_start_matches("https://")
                .trim_start_matches("http://")
                .split('/')
                .next()
                .unwrap_or("");
            let portal_host = p
                .portal_url
                .trim_start_matches("https://")
                .trim_start_matches("http://")
                .split('/')
                .next()
                .unwrap_or("");
            (!api_host.is_empty() && lower.contains(api_host))
                || (!portal_host.is_empty() && lower.contains(portal_host))
        })
}

/// Append `?updatedAfter=<ISO-8601>` to an SDMX 2.1/3.0 query URL for incremental polling.
pub fn build_sdmx_incremental_url(base_url: &str, updated_after_iso: &str) -> String {
    let trimmed = base_url.trim();
    if trimmed.contains("updatedAfter=") {
        return trimmed.to_string();
    }
    let sep = if trimmed.contains('?') { '&' } else { '?' };
    format!("{trimmed}{sep}updatedAfter={updated_after_iso}")
}

/// Canonicalize a provider area code into an edition-scoped URI (preserving referent distinctions).
pub fn canonicalize_jurisdiction_iri(scheme: &str, code: &str) -> String {
    let c = code.trim();
    match scheme.to_ascii_uppercase().as_str() {
        "ASGS_2016" => format!("https://linked.data.gov.au/dataset/asgs2016/SA2/{c}"),
        "ASGS_2021" => format!("https://linked.data.gov.au/dataset/asgsed3/SA2/{c}"),
        "ISO3166_1_ALPHA2" => format!("https://ns.webcivics.net/jurisdiction/iso2/{c}"),
        "ISO3166_1_ALPHA3" => format!("https://ns.webcivics.net/jurisdiction/iso3/{c}"),
        "UN_M49" => format!("https://ns.webcivics.net/jurisdiction/m49/{c}"),
        "EUROSTAT_NUTS" => format!("https://ns.webcivics.net/jurisdiction/nuts/{c}"),
        other => format!(
            "https://ns.webcivics.net/jurisdiction/{}/{c}",
            other.to_ascii_lowercase()
        ),
    }
}

/// Emit provenance N3 triples for direct or two-hop meta-aggregator ingestion,
/// including `prov:wasRevisionOf` when superseding a prior immutable release.
pub fn emit_statistical_provenance_n3(
    dataset_iri: &str,
    source_url: &str,
    origin_agency: &str,
    aggregator_id: Option<&str>,
    licence_iri: &str,
    retrieved_at_iso: &str,
    sha256: &str,
    prior_dataset_iri: Option<&str>,
) -> String {
    let mut out = format!(
        "<{dataset_iri}> a <http://purl.org/linked-data/cube#DataSet> ;\n\
         \x20   <http://purl.org/dc/terms/publisher> \"{origin_agency}\" ;\n\
         \x20   <http://purl.org/dc/terms/license> <{licence_iri}> ;\n\
         \x20   <http://www.w3.org/ns/prov#wasDerivedFrom> <{source_url}> ;\n\
         \x20   <http://www.w3.org/ns/prov#generatedAtTime> \"{retrieved_at_iso}\"^^<http://www.w3.org/2001/XMLSchema#dateTime> ;\n\
         \x20   <https://ns.webcivics.net/statistics/sourceSha256> \"{sha256}\""
    );
    if let Some(agg) = aggregator_id {
        out.push_str(&format!(
            " ;\n    <https://ns.webcivics.net/statistics/viaAggregator> \"{agg}\""
        ));
    }
    if let Some(prior) = prior_dataset_iri {
        out.push_str(&format!(
            " ;\n    <http://www.w3.org/ns/prov#wasRevisionOf> <{prior}>"
        ));
    }
    out.push_str(" .\n");
    out
}
