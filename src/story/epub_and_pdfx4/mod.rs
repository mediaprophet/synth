// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Binary `EPUB 3.3` (OCF ZIP + SMIL 3.0 Media Overlays), Multi-Page `PDF/X-4`
//! (`%PDF-1.6` `/GTS_PDFX` with embedded binary ICC v2 CMYK `OutputIntent`, `DeviceCMYK`
//! `XObject /Image` panel streams, and `TAC <= 300%`), and ISO-BMFF JUMBF `C2PA 2.1`
//! signed with CNSA 2.0 `QECP-87` (`Ed25519 + ML-DSA-87`) for `synth story assemble`.

mod c2pa_jumbf;
mod epub3;
mod icc_fogra39;
mod pdfx4_panels;
mod pdfx4_writer;
mod utils;

#[cfg(test)]
mod tests_layout_epub;
#[cfg(test)]
mod tests_pdf_c2pa;

pub use c2pa_jumbf::{
    build_c2pa_21_jumbf_store, verify_c2pa_21_jumbf_store, C2pa21AssertionInput,
    VerifiedC2pa21JumbfStore, C2PA_JUMBF_UUID,
};
pub use epub3::{
    build_epub3_with_aligned_smil_overlays, build_epub3_with_smil_media_overlays,
    write_epub33_package, write_epub33_package_with_aligned_overlays,
};
pub use icc_fogra39::{build_fogra39_cmyk_icc_v2_profile, linear_rgb_to_cmyk_tac300};
pub use pdfx4_panels::{PdfX4BuildSummary, PdfX4PanelArtwork};
pub use pdfx4_writer::{
    build_multipage_pdfx4_bytes, build_pdf_x4_cmyk_graphic_novel,
    try_build_pdf_x4_cmyk_graphic_novel, write_multipage_pdfx4_with_artwork, write_pdfx4_booklet,
};
