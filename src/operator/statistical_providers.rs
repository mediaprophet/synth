//! International Statistical Sphere — Multi-Provider Registry & Adapter Primitives.
//!
//! Copyright (c) 2026 Timothy Charles Holborn
//! License: CC BY-NC-ND 4.0 (https://creativecommons.org/licenses/by-nc-nd/4.0/)
//!
//! Consolidates 30+ global, multilateral, regional, and peer national statistical APIs
//! (ABS, SPC PDH.stat, OECD, IMF, UNdata, BIS, Eurostat, ECB, ILOSTAT, WHO GHO,
//! FAOSTAT, UN Comtrade, WTO, UNICEF, UNESCO UIS, UNIDO, UNCTADstat, EIA, ADB KIDB,
//! IDB, AfDB, CEPALSTAT, FRED, Stats NZ, UK ONS, StatCan, US Census/BEA/BLS, and
//! meta-aggregators DBnomics, Google Data Commons, and OWID) into 5 protocol families.

use serde::{Deserialize, Serialize};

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

pub const STATISTICAL_PROVIDERS: &[StatisticalProviderDescriptor] = &[
    // --- Primary AU Spine ---
    StatisticalProviderDescriptor {
        id: "abs",
        name: "Australian Bureau of Statistics (ABS Data Explorer)",
        family: StatisticalProviderFamily::SdmxRest,
        portal_url: "https://dataexplorer.abs.gov.au",
        api_base: "https://data.api.abs.gov.au/rest/",
        requires_api_key: false,
        api_key_header: None,
        rate_limit_per_min: 60,
        supports_updated_after: true,
        default_licence: "https://creativecommons.org/licenses/by/4.0/",
        coverage: "Census, ERP, CPI, Labour Force, National Accounts, National Ecosystem Accounts (ASGS Ed. 1-3)",
    },
    // --- 1. Core Global Multilateral Providers ---
    StatisticalProviderDescriptor {
        id: "worldbank_v2",
        name: "World Bank Open Data (v2)",
        family: StatisticalProviderFamily::CustomRestCkan,
        portal_url: "https://data.worldbank.org",
        api_base: "https://api.worldbank.org/v2/",
        requires_api_key: false,
        api_key_header: None,
        rate_limit_per_min: 60,
        supports_updated_after: false,
        default_licence: "https://creativecommons.org/licenses/by/4.0/",
        coverage: "Global development (WDI), poverty, debt, climate, demographics (217 economies)",
    },
    StatisticalProviderDescriptor {
        id: "worldbank_data360",
        name: "World Bank Data360",
        family: StatisticalProviderFamily::CustomRestCkan,
        portal_url: "https://data360.worldbank.org",
        api_base: "https://data360api.worldbank.org/data360/",
        requires_api_key: false,
        api_key_header: None,
        rate_limit_per_min: 60,
        supports_updated_after: false,
        default_licence: "https://creativecommons.org/licenses/by/4.0/",
        coverage: "Curated global development, digital, planet, and prosperity indicators",
    },
    StatisticalProviderDescriptor {
        id: "oecd",
        name: "OECD Data Explorer",
        family: StatisticalProviderFamily::SdmxRest,
        portal_url: "https://data-explorer.oecd.org",
        api_base: "https://sdmx.oecd.org/public/rest/",
        requires_api_key: false,
        api_key_header: None,
        rate_limit_per_min: 1, // 60 downloads/hr OECD limit
        supports_updated_after: true,
        default_licence: "https://www.oecd.org/termsandconditions/",
        coverage: "Macroeconomy, tax, labor, education, productivity, TiVA (38+ economies)",
    },
    StatisticalProviderDescriptor {
        id: "imf",
        name: "International Monetary Fund (IMF)",
        family: StatisticalProviderFamily::SdmxRest,
        portal_url: "https://data.imf.org",
        api_base: "https://api.imf.org/external/sdmx/2.1/",
        requires_api_key: false,
        api_key_header: None,
        rate_limit_per_min: 30,
        supports_updated_after: true,
        default_licence: "https://www.imf.org/external/terms.htm",
        coverage: "World Economic Outlook (WEO), BoP, fiscal monitor, FX reserves, CPI",
    },
    StatisticalProviderDescriptor {
        id: "undata",
        name: "United Nations (UNdata / UNSD)",
        family: StatisticalProviderFamily::SdmxRest,
        portal_url: "https://data.un.org",
        api_base: "https://data.un.org/ws/rest/",
        requires_api_key: false,
        api_key_header: None,
        rate_limit_per_min: 30,
        supports_updated_after: true,
        default_licence: "https://data.un.org/Host.aspx?Content=UNdataUse",
        coverage: "SDGs, global population, national accounts",
    },
    StatisticalProviderDescriptor {
        id: "bis",
        name: "Bank for International Settlements (BIS)",
        family: StatisticalProviderFamily::SdmxRest,
        portal_url: "https://data.bis.org",
        api_base: "https://stats.bis.org/api/v1/",
        requires_api_key: false,
        api_key_header: None,
        rate_limit_per_min: 30,
        supports_updated_after: true,
        default_licence: "https://www.bis.org/terms_conditions.htm",
        coverage: "Central bank policy rates, global credit, banking, debt service, FX, property prices",
    },
    StatisticalProviderDescriptor {
        id: "eurostat",
        name: "Eurostat",
        family: StatisticalProviderFamily::SdmxRest,
        portal_url: "https://ec.europa.eu/eurostat",
        api_base: "https://ec.europa.eu/eurostat/api/dissemination/sdmx/2.1/",
        requires_api_key: false,
        api_key_header: None,
        rate_limit_per_min: 30,
        supports_updated_after: true,
        default_licence: "https://creativecommons.org/licenses/by/4.0/",
        coverage: "EU & candidate economies, trade, industry, demographics, regional NUTS data",
    },
    StatisticalProviderDescriptor {
        id: "ecb",
        name: "European Central Bank (ECB)",
        family: StatisticalProviderFamily::SdmxRest,
        portal_url: "https://data.ecb.europa.eu",
        api_base: "https://data-api.ecb.europa.eu/service/",
        requires_api_key: false,
        api_key_header: None,
        rate_limit_per_min: 30,
        supports_updated_after: true,
        default_licence: "https://www.ecb.europa.eu/home/disclaimer/html/index.en.html",
        coverage: "Eurozone monetary aggregates, yield curves, inflation, exchange rates",
    },
    // --- 2. Specialized Global Sectoral Agencies ---
    StatisticalProviderDescriptor {
        id: "ilostat",
        name: "International Labour Organization (ILOSTAT)",
        family: StatisticalProviderFamily::SdmxRest,
        portal_url: "https://ilostat.ilo.org",
        api_base: "https://www.ilo.org/sdmx/rest/",
        requires_api_key: false,
        api_key_header: None,
        rate_limit_per_min: 30,
        supports_updated_after: true,
        default_licence: "https://www.ilo.org/rights-and-permissions",
        coverage: "Employment, wages, working hours, labor productivity, informal economy",
    },
    StatisticalProviderDescriptor {
        id: "who_gho",
        name: "World Health Organization (WHO GHO)",
        family: StatisticalProviderFamily::ODataV4,
        portal_url: "https://www.who.int/data/gho",
        api_base: "https://ghoapi.azureedge.net/api/",
        requires_api_key: false,
        api_key_header: None,
        rate_limit_per_min: 30,
        supports_updated_after: false,
        default_licence: "https://creativecommons.org/licenses/by-nc-sa/3.0/igo/",
        coverage: "Mortality, life expectancy, disease burden, health systems, immunization",
    },
    StatisticalProviderDescriptor {
        id: "faostat",
        name: "Food and Agriculture Organization (FAOSTAT)",
        family: StatisticalProviderFamily::CustomRestCkan,
        portal_url: "https://www.fao.org/faostat",
        api_base: "https://fenixservices.fao.org/faostat/api/v1/",
        requires_api_key: false,
        api_key_header: None,
        rate_limit_per_min: 30,
        supports_updated_after: false,
        default_licence: "https://creativecommons.org/licenses/by/4.0/",
        coverage: "Crop/livestock output, food security, land use, forestry, agri-emissions",
    },
    StatisticalProviderDescriptor {
        id: "un_comtrade",
        name: "UN Comtrade",
        family: StatisticalProviderFamily::CustomRestCkan,
        portal_url: "https://comtradeplus.un.org",
        api_base: "https://comtradeapi.un.org/public/v1/",
        requires_api_key: true,
        api_key_header: Some("Ocp-Apim-Subscription-Key"),
        rate_limit_per_min: 30,
        supports_updated_after: false,
        default_licence: "https://comtradeplus.un.org/TradeFlow",
        coverage: "Bilateral merchandise and services trade flows by HS / SITC / BEC codes",
    },
    StatisticalProviderDescriptor {
        id: "wto",
        name: "World Trade Organization (WTO)",
        family: StatisticalProviderFamily::CustomRestCkan,
        portal_url: "https://stats.wto.org",
        api_base: "https://api.wto.org/timeseries/v1/",
        requires_api_key: true,
        api_key_header: Some("Ocp-Apim-Subscription-Key"),
        rate_limit_per_min: 30,
        supports_updated_after: false,
        default_licence: "https://www.wto.org/english/info_e/disclaimer_e.htm",
        coverage: "Bound/applied tariffs, trade in services, market access, non-tariff measures",
    },
    StatisticalProviderDescriptor {
        id: "unicef",
        name: "UNICEF Data Warehouse",
        family: StatisticalProviderFamily::SdmxRest,
        portal_url: "https://data.unicef.org",
        api_base: "https://sdmx.data.unicef.org/ws/public/sdmxapi/rest/",
        requires_api_key: false,
        api_key_header: None,
        rate_limit_per_min: 30,
        supports_updated_after: true,
        default_licence: "https://www.unicef.org/terms-of-use",
        coverage: "Child health, education, nutrition, sanitation (WASH), child mortality",
    },
    StatisticalProviderDescriptor {
        id: "unesco_uis",
        name: "UNESCO Institute for Statistics (UIS)",
        family: StatisticalProviderFamily::SdmxRest,
        portal_url: "https://databrowser.uis.unesco.org",
        api_base: "https://api.uis.unesco.org/sdmx/",
        requires_api_key: true,
        api_key_header: Some("Ocp-Apim-Subscription-Key"),
        rate_limit_per_min: 30,
        supports_updated_after: true,
        default_licence: "https://creativecommons.org/licenses/by-sa/3.0/igo/",
        coverage: "Global education (ISCED), literacy, R&D expenditure, science & culture",
    },
    StatisticalProviderDescriptor {
        id: "unido",
        name: "UNIDO Statistics",
        family: StatisticalProviderFamily::CustomRestCkan,
        portal_url: "https://stat.unido.org",
        api_base: "https://stat.unido.org/portal/swagger-ui/index.html",
        requires_api_key: false,
        api_key_header: None,
        rate_limit_per_min: 30,
        supports_updated_after: false,
        default_licence: "https://stat.unido.org",
        coverage: "Global manufacturing value added, industrial production (INDSTAT / ISIC)",
    },
    StatisticalProviderDescriptor {
        id: "unctadstat",
        name: "UN Trade and Development (UNCTADstat)",
        family: StatisticalProviderFamily::SpatialTabular,
        portal_url: "https://unctadstat.unctad.org",
        api_base: "https://unctadstat.unctad.org/",
        requires_api_key: false,
        api_key_header: None,
        rate_limit_per_min: 20,
        supports_updated_after: false,
        default_licence: "https://unctad.org/terms-and-conditions",
        coverage: "Foreign Direct Investment (FDI), maritime transport, digital economy, commodities",
    },
    StatisticalProviderDescriptor {
        id: "eia_international",
        name: "U.S. Energy Information Admin (EIA International)",
        family: StatisticalProviderFamily::CustomRestCkan,
        portal_url: "https://www.eia.gov/international/data/world",
        api_base: "https://api.eia.gov/v2/international/",
        requires_api_key: true,
        api_key_header: None,
        rate_limit_per_min: 30,
        supports_updated_after: false,
        default_licence: "https://www.eia.gov/about/copyrights_reuse.php",
        coverage: "Country-level electricity, petroleum, natural gas, coal, renewables, CO2",
    },
    // --- 3. Regional & Asia-Pacific Multilateral Hubs ---
    StatisticalProviderDescriptor {
        id: "spc_pdh",
        name: "Pacific Data Hub (SPC PDH.stat)",
        family: StatisticalProviderFamily::SdmxRest,
        portal_url: "https://stats.pacificdata.org",
        api_base: "https://stats-nsi-stable.pacificdata.org/rest/",
        requires_api_key: false,
        api_key_header: None,
        rate_limit_per_min: 30,
        supports_updated_after: true,
        default_licence: "https://creativecommons.org/licenses/by/4.0/",
        coverage: "22 Pacific Island countries and territories: economics, census, climate, trade (.Stat Suite identical to ABS)",
    },
    StatisticalProviderDescriptor {
        id: "adb_kidb",
        name: "Asian Development Bank (ADB KIDB)",
        family: StatisticalProviderFamily::SdmxRest,
        portal_url: "https://kidb.adb.org",
        api_base: "https://kidb.adb.org/api/v5/sdmx/",
        requires_api_key: false,
        api_key_header: None,
        rate_limit_per_min: 20,
        supports_updated_after: true,
        default_licence: "https://creativecommons.org/licenses/by/3.0/igo/",
        coverage: "49 Asia-Pacific economies: national accounts, value chains, poverty, finance",
    },
    StatisticalProviderDescriptor {
        id: "idb",
        name: "Inter-American Development Bank (IDB)",
        family: StatisticalProviderFamily::CustomRestCkan,
        portal_url: "https://data.iadb.org",
        api_base: "https://data.iadb.org/",
        requires_api_key: false,
        api_key_header: None,
        rate_limit_per_min: 30,
        supports_updated_after: false,
        default_licence: "https://creativecommons.org/licenses/by-igo/3.0/",
        coverage: "Latin America & Caribbean macroeconomic and social development",
    },
    StatisticalProviderDescriptor {
        id: "afdb",
        name: "African Development Bank (AfDB)",
        family: StatisticalProviderFamily::SdmxRest,
        portal_url: "https://dataportal.opendataforafrica.org",
        api_base: "https://dataportal.opendataforafrica.org/",
        requires_api_key: false,
        api_key_header: None,
        rate_limit_per_min: 30,
        supports_updated_after: false,
        default_licence: "https://www.afdb.org/en/terms-and-conditions",
        coverage: "54 African economies: infrastructure, macro-fiscal, social indicators",
    },
    StatisticalProviderDescriptor {
        id: "cepalstat",
        name: "UN ECLAC (CEPALSTAT)",
        family: StatisticalProviderFamily::CustomRestCkan,
        portal_url: "https://statistics.cepal.org",
        api_base: "https://api-cepalstat.cepal.org/cepalstat/api/v1/",
        requires_api_key: false,
        api_key_header: None,
        rate_limit_per_min: 30,
        supports_updated_after: false,
        default_licence: "https://statistics.cepal.org/",
        coverage: "Latin American & Caribbean economic, gender, and environmental series",
    },
    // --- 4. Major Peer National / Monetary Statistical APIs ---
    StatisticalProviderDescriptor {
        id: "fred",
        name: "FRED (St. Louis Fed)",
        family: StatisticalProviderFamily::CustomRestCkan,
        portal_url: "https://fred.stlouisfed.org",
        api_base: "https://api.stlouisfed.org/fred/",
        requires_api_key: true,
        api_key_header: None,
        rate_limit_per_min: 60,
        supports_updated_after: false,
        default_licence: "https://fred.stlouisfed.org/legal/",
        coverage: "800,000+ US & international macro/financial time series from 100+ sources",
    },
    StatisticalProviderDescriptor {
        id: "stats_nz",
        name: "Stats NZ (Aotearoa Data Explorer)",
        family: StatisticalProviderFamily::ODataV4,
        portal_url: "https://explore.data.stats.govt.nz",
        api_base: "https://api.stats.govt.nz/opendata/v1/",
        requires_api_key: true,
        api_key_header: Some("Ocp-Apim-Subscription-Key"),
        rate_limit_per_min: 30,
        supports_updated_after: false,
        default_licence: "https://creativecommons.org/licenses/by/4.0/",
        coverage: "New Zealand economic, census, trade, and demographic series",
    },
    StatisticalProviderDescriptor {
        id: "uk_ons",
        name: "UK Office for National Statistics (ONS)",
        family: StatisticalProviderFamily::CustomRestCkan,
        portal_url: "https://www.ons.gov.uk",
        api_base: "https://api.beta.ons.gov.uk/v1/",
        requires_api_key: false,
        api_key_header: None,
        rate_limit_per_min: 60,
        supports_updated_after: false,
        default_licence: "https://www.nationalarchives.gov.uk/doc/open-government-licence/version/3/",
        coverage: "UK GDP, labor market, inflation, trade, subnational demographics",
    },
    StatisticalProviderDescriptor {
        id: "statcan",
        name: "Statistics Canada (StatCan)",
        family: StatisticalProviderFamily::SdmxRest,
        portal_url: "https://www150.statcan.gc.ca",
        api_base: "https://www150.statcan.gc.ca/t1/wds/rest/",
        requires_api_key: false,
        api_key_header: None,
        rate_limit_per_min: 30,
        supports_updated_after: false,
        default_licence: "https://www.statcan.gc.ca/en/reference/licence",
        coverage: "Canadian economic, resource, trade, and demographic cubes",
    },
    StatisticalProviderDescriptor {
        id: "us_census_bea",
        name: "U.S. Census & BEA / BLS",
        family: StatisticalProviderFamily::CustomRestCkan,
        portal_url: "https://data.census.gov",
        api_base: "https://api.census.gov/data/",
        requires_api_key: true,
        api_key_header: None,
        rate_limit_per_min: 60,
        supports_updated_after: false,
        default_licence: "https://www.census.gov/about/policies/open-gov/open-data.html",
        coverage: "US demographics, GDP by industry, regional income, labor force",
    },
    // --- 5. Meta-Aggregators ---
    StatisticalProviderDescriptor {
        id: "dbnomics",
        name: "DBnomics",
        family: StatisticalProviderFamily::MetaAggregator,
        portal_url: "https://db.nomics.world",
        api_base: "https://api.db.nomics.world/v22/",
        requires_api_key: false,
        api_key_header: None,
        rate_limit_per_min: 60,
        supports_updated_after: false,
        default_licence: "https://db.nomics.world/about",
        coverage: "Mirrors 80+ providers (ABS, WB, IMF, OECD, Eurostat, BIS, ECB, ILO) with daily updates and revision history",
    },
    StatisticalProviderDescriptor {
        id: "google_data_commons",
        name: "Google Data Commons",
        family: StatisticalProviderFamily::MetaAggregator,
        portal_url: "https://datacommons.org",
        api_base: "https://api.datacommons.org/v2/",
        requires_api_key: true,
        api_key_header: Some("X-API-Key"),
        rate_limit_per_min: 60,
        supports_updated_after: false,
        default_licence: "https://datacommons.org/disclaimers",
        coverage: "Pre-harmonized entity & variable graph across ABS, World Bank, OECD, WHO, Eurostat, UN",
    },
    StatisticalProviderDescriptor {
        id: "owid",
        name: "Our World in Data (OWID)",
        family: StatisticalProviderFamily::MetaAggregator,
        portal_url: "https://ourworldindata.org",
        api_base: "https://catalog.ourworldindata.org/",
        requires_api_key: false,
        api_key_header: None,
        rate_limit_per_min: 60,
        supports_updated_after: false,
        default_licence: "https://creativecommons.org/licenses/by/4.0/",
        coverage: "Cleaned long-run series combining World Bank, UN, WHO, and academic datasets with uniform ISO-3 codes",
    },
];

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

#[cfg(test)]
mod tests {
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
}
