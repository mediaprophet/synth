// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! FR-API-01: Outbound Sanctuary, PII, Filesystem Path & Image Metadata Scrubber.
//!
//! Enforces UDHR Article 27(2) / ICESCR Article 15(1)(c) human-rights protections
//! and `Sphere::Selfhood` Sanctuary boundary invariants prior to any external egress.

mod image_meta;
mod pii_redactor;
mod provenance;
mod rules;
mod rules_secrets;

#[cfg(test)]
pub(crate) mod tests;

pub use image_meta::{
    build_png_chunk, crc32_ieee, strip_image_metadata_chunks, verify_png_crc_integrity,
    PNG_SIGNATURE,
};
pub use pii_redactor::scrub_outbound_prompt_and_paths;
pub use provenance::{
    enforce_external_disclosure_gate, DisclosureAuditReceipt, ExplicitExternalDisclosureOverride,
    RedactionCounts, ScrubbedPayload,
};
