// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Multi-Modal Document & Binary Container Ingestion (`FR-ING-01..06`) with
//! 42 MiB Prolog Sentinel Paged `.q42` Batching (`MAX_CONCEPT_DAG_NODES = 64`).

mod container_10d_hmc;
mod csv_tsv;
mod deflate_zlib;
mod modality_detect;
mod n3_turtle;
mod ooxml_extractor;
mod paged_ingest;
mod pdf_streams;
mod pdf_text_claims;
mod q42_reader;
mod qudt_detector;
mod types_and_claims;
mod wellfair_vault;
mod zip_reader;

#[cfg(test)]
mod tests_containers_paged;
#[cfg(test)]
mod tests_docs;

pub(crate) const DEFAULT_SPDX_LICENSE: &str = "CC-BY-NC-ND-4.0";
pub(crate) const DEFAULT_TRACK: &str = "Empirical";
pub(crate) const MAX_ZIP_ENTRY_UNCOMPRESSED_BYTES: usize = 32 * 1024 * 1024;
pub(crate) const MAX_ZIP_TOTAL_UNCOMPRESSED_BYTES: usize = 64 * 1024 * 1024;

pub const QUDT_UNIT_KELVIN: &str = "http://qudt.org/vocab/unit/K";
pub const QUDT_UNIT_M3_PER_SEC: &str = "http://qudt.org/vocab/unit/M3-PER-SEC";
pub const QUDT_UNIT_W_PER_M2: &str = "http://qudt.org/vocab/unit/W-PER-M2";
pub const QUDT_UNIT_KILOGRAM: &str = "http://qudt.org/vocab/unit/KiloGM";
pub const QUDT_UNIT_PPM: &str = "http://qudt.org/vocab/unit/PPM";
pub const QUDT_UNIT_PERCENT: &str = "http://qudt.org/vocab/unit/PERCENT";
pub const QUDT_UNIT_HERTZ: &str = "http://qudt.org/vocab/unit/HZ";
pub const QUDT_CURRENCY_AUD: &str = "http://qudt.org/vocab/currency/AUD";
pub const QUDT_UNIT_METRE: &str = "http://qudt.org/vocab/unit/M";
pub const QUDT_UNIT_UNITLESS: &str = "http://qudt.org/vocab/unit/UNITLESS";

pub use container_10d_hmc::extract_claims_from_10d_or_hmc;
pub use csv_tsv::extract_claims_from_csv_tsv;
pub use modality_detect::detect_source_modality;
pub use ooxml_extractor::extract_claims_from_ooxml_zip;
pub use paged_ingest::{ingest_multimodal_source_paged, ingest_multimodal_story_source};
pub use pdf_streams::extract_pdf_metadata;
pub use pdf_text_claims::extract_claims_from_pdf_bytes;
pub use q42_reader::extract_claims_from_q42_or_n3;
pub use qudt_detector::detect_qudt_unit_iri;
pub use types_and_claims::{
    MultimodalIngestOptions, MultimodalIngestReceipt, PdfMetadata, Q42PagedBatchReceipt,
    SourceModality,
};
pub use wellfair_vault::extract_claims_from_wellfair_vault_json;
