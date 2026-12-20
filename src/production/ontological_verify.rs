//! Fail-closed byte-range `qhmc:OntologicalIndex` verifier for canonical 4 KB-aligned
//! `QBDL` v1 `.hmc` Chronicles (`WP-SOTA-13B`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

use std::path::Path;

use qualia_core_db::bundle::{
    read_ontological_index_via_range, BundleError, ByteRangeReader, CountingByteRangeReader,
    SeekByteRangeReader, BUNDLE_PAGE_ALIGN_4096,
};

/// Default metadata byte-range budget (`64 KiB`) for header + index + ontological index discovery.
pub const DEFAULT_ONTOLOGICAL_INDEX_MAX_BYTES: u64 = 65_536;
/// Maximum `.hmc` file size eligible for full-file `fs::read` texture/SVT integrity scanning (`256 MiB`).
pub const MAX_HMC_FULL_READ_BYTES: u64 = 256 * 1024 * 1024;

/// Verified metrics emitted by [`verify_hmc_ontological_index_range`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HmcOntologicalIndexReport {
    pub chronicle_did: String,
    pub maturity_tier: String,
    pub total_bundle_bytes: u64,
    pub bytes_read: u64,
    pub range_reads: usize,
    pub entity_count: usize,
    pub meronymy_link_count: usize,
    pub tier_chunk_count: usize,
    pub structural_cohort_count: usize,
    pub waveband_coverage_count: usize,
    pub transduction_link_count: usize,
    pub page_aligned_4096: bool,
}

/// Verify a canonical `WP-SOTA-13B` `.hmc` Chronicle via bounded byte-range reads:
/// 1. Rejects legacy ZIP (`PK\x03\x04`) and non-`QBDL` v1 containers fail-closed.
/// 2. Enforces 4 KB page alignment (`BUNDLE_FLAG_PAGE_ALIGN_4096`) and `bytes_read <= max_index_bytes`.
/// 3. Authenticates `manifest/ontological_index.cborld` SHA-256 and validates the mandatory
///    `M0–M3` maturity gate, `Tier-0..4` chunk offsets/digests, multi-scale meronymy,
///    structural cohorts, and full-spectrum `.emf`/`.qac` waveband descriptors.
pub fn verify_hmc_ontological_index_range<R: ByteRangeReader>(
    reader: R,
    max_index_bytes: u64,
) -> Result<HmcOntologicalIndexReport, String> {
    let mut counting = CountingByteRangeReader::new(reader);
    let outcome = read_ontological_index_via_range(&mut counting, max_index_bytes).map_err(|e| {
        match e {
            BundleError::BadMagic => {
                "Legacy ZIP or non-QBDL .hmc rejected: canonical WP-SOTA-13B Chronicles require 4 KB-aligned QBDL v1".to_string()
            }
            other => format!("HMC ontological index byte-range verification failed: {other}"),
        }
    })?;

    if counting.bytes_read() > max_index_bytes {
        return Err(format!(
            "HMC ontological index range read exceeded cap ({} > {})",
            counting.bytes_read(),
            max_index_bytes
        ));
    }

    let page_aligned_4096 = outcome
        .index
        .tier_chunk_table
        .iter()
        .all(|c| c.byte_offset >= BUNDLE_PAGE_ALIGN_4096 as u64 && c.byte_offset % BUNDLE_PAGE_ALIGN_4096 as u64 == 0);
    if !page_aligned_4096 {
        return Err("HMC tier_chunk_table contains unaligned parcel offset".into());
    }

    Ok(HmcOntologicalIndexReport {
        chronicle_did: outcome.index.chronicle_did,
        maturity_tier: outcome.index.maturity_tier.as_canonical_tag().to_string(),
        total_bundle_bytes: outcome.total_bundle_bytes,
        bytes_read: counting.bytes_read(),
        range_reads: counting.range_reads(),
        entity_count: outcome.index.entities.len(),
        meronymy_link_count: outcome.index.meronymy_links.len(),
        tier_chunk_count: outcome.index.tier_chunk_table.len(),
        structural_cohort_count: outcome.index.structural_cohorts.len(),
        waveband_coverage_count: outcome.index.waveband_coverage.len(),
        transduction_link_count: outcome.index.transduction_links.len(),
        page_aligned_4096,
    })
}

/// Open a local `.hmc` file on disk and verify its `qhmc:OntologicalIndex` using true
/// seek-backed byte-range reads without reading bulk Tier-0..4 parcels into RAM.
pub fn verify_hmc_ontological_index_file(
    path: &Path,
    max_index_bytes: u64,
) -> Result<HmcOntologicalIndexReport, String> {
    let reader = SeekByteRangeReader::open(path)
        .map_err(|e| format!("Failed opening .hmc '{}' for range read: {e}", path.display()))?;
    verify_hmc_ontological_index_range(reader, max_index_bytes)
}

/// Header-first bounded `.hmc` probe for directory verifiers:
/// - Rejects legacy ZIP / bad magic / corrupt headers BEFORE any full-file `fs::read`.
/// - Returns `Ok(Some(report))` when `manifest/ontological_index.cborld` is present and valid.
/// - Returns `Ok(None)` ONLY when the `QBDL` v1 directory truly lacks `manifest/ontological_index.cborld`.
/// - Fails closed on any `flags == 0` bundle that embeds `manifest/ontological_index.cborld`
///   and on any `flags == 1` bundle with unaligned entries or `tier_chunk_table` violations.
pub fn verify_hmc_ontological_index_file_if_present(
    path: &Path,
    max_index_bytes: u64,
) -> Result<Option<HmcOntologicalIndexReport>, String> {
    use qualia_core_db::bundle::{
        stream::index::{admit_header, decode_owned_index, ExtentLimit, IndexReadLimits},
        BUNDLE_FLAG_PAGE_ALIGN_4096, BUNDLE_HEADER_SIZE, BUNDLE_MAGIC, ONTOLOGICAL_INDEX_ENTRY_KEY,
    };

    let mut reader = SeekByteRangeReader::open(path)
        .map_err(|e| format!("Failed opening .hmc '{}' for header probe: {e}", path.display()))?;
    let header_len = BUNDLE_HEADER_SIZE as u64;
    if max_index_bytes < header_len {
        return Err(format!(
            "max_index_bytes ({max_index_bytes}) is smaller than QBDL header ({header_len} B)"
        ));
    }
    let header = reader
        .read_range(0, BUNDLE_HEADER_SIZE)
        .map_err(|e| format!("Failed reading QBDL header of '{}': {e}", path.display()))?;
    if !header.starts_with(&BUNDLE_MAGIC) {
        return Err(
            "Legacy ZIP or non-QBDL .hmc rejected: canonical WP-SOTA-13B Chronicles require QBDL v1"
                .to_string(),
        );
    }

    let flags = u16::from_le_bytes([header[6], header[7]]);
    if flags == BUNDLE_FLAG_PAGE_ALIGN_4096 {
        return match verify_hmc_ontological_index_file(path, max_index_bytes) {
            Ok(report) => Ok(Some(report)),
            Err(err) if err.contains("missing required entry 'manifest/ontological_index.cborld'") => {
                Ok(None)
            }
            Err(err) => Err(err),
        };
    }

    if flags == 0 {
        let mut limits = IndexReadLimits::default();
        let max_footer = usize::try_from(max_index_bytes - header_len).unwrap_or(usize::MAX);
        limits.index_bytes = limits.index_bytes.min(max_footer);
        let checked = admit_header(&header, reader.total_len(), ExtentLimit::default(), limits)
            .map_err(|e| format!("Invalid legacy flags=0 QBDL header: {:?}", e))?;
        let index_len = usize::try_from(checked.index_length())
            .map_err(|_| "QBDL index length overflow".to_string())?;
        let footer = reader
            .read_range(checked.index_offset(), index_len)
            .map_err(|e| format!("Failed reading legacy flags=0 QBDL index footer: {e}"))?;
        let entries = decode_owned_index(&checked, &footer, limits)
            .map_err(|e| format!("Invalid legacy flags=0 QBDL directory index: {:?}", e))?;
        if entries.iter().any(|e| e.key == ONTOLOGICAL_INDEX_ENTRY_KEY) {
            return Err(format!(
                "QBDL bundle with flags=0 contains '{ONTOLOGICAL_INDEX_ENTRY_KEY}'; canonical WP-SOTA-13B Chronicles require BUNDLE_FLAG_PAGE_ALIGN_4096"
            ));
        }
        return Ok(None);
    }

    Err(format!(
        "QBDL bundle has unsupported header flags {flags:#06x}"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use asset_production_vibe::hmc_chronicle_packager::{
        build_reference_multiscale_chronicle_request, package_canonical_chronicle_hmc,
    };
    use qualia_core_db::bundle::{
        BundleWriter, CommonsMaturityTier, OntologicalIndex, ONTOLOGICAL_INDEX_ENTRY_KEY,
        ONTOLOGICAL_INDEX_ENTRY_KIND,
    };
    use serde_json::json;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    struct TempDirGuard(PathBuf);

    impl TempDirGuard {
        fn new(label: &str) -> Self {
            static COUNTER: AtomicU64 = AtomicU64::new(0);
            let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "synth-wp13b-{label}-{}-{seq}",
                std::process::id()
            ));
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn forge_m_tier_cbor(mut base: OntologicalIndex, target_tag: &[u8; 2]) -> Vec<u8> {
        base.maturity_tier = CommonsMaturityTier::M0AgentSeededProvisionalSketch;
        let mut cbor = base.encode_to_cbor().unwrap();
        // Exact 3-byte CBOR text string `0x62 "M0"` patched to `0x62 target_tag`.
        let needle = [0x62u8, b'M', b'0'];
        let pos = cbor
            .windows(needle.len())
            .position(|w| w == needle)
            .expect("CBOR text string M0 must exist");
        cbor[pos + 1] = target_tag[0];
        cbor[pos + 2] = target_tag[1];
        cbor
    }

    #[test]
    fn hmc_ontological_index_range_read() {
        let req = build_reference_multiscale_chronicle_request(
            "did:q42:chronicle:synth-range-probe",
            CommonsMaturityTier::M2PhysicsAndPhenomenonCoupled,
            1_703_936,
        );
        let packed = package_canonical_chronicle_hmc(&req).unwrap();
        assert!(packed.total_bytes >= 2 * 1024 * 1024);

        let dir = TempDirGuard::new("range-read");
        let hmc_path = dir.path().join("chronicle.hmc");
        std::fs::write(&hmc_path, &packed.bundle_bytes).unwrap();

        let report = verify_hmc_ontological_index_file(&hmc_path, 32_768).unwrap();
        assert_eq!(report.chronicle_did, "did:q42:chronicle:synth-range-probe");
        assert_eq!(report.maturity_tier, "M2");
        assert_eq!(report.range_reads, 3);
        assert!(report.bytes_read < 32_768);
        assert!((report.bytes_read as f64) / (report.total_bundle_bytes as f64) < 0.02);
        assert_eq!(report.tier_chunk_count, 5);
        assert_eq!(report.meronymy_link_count, 3);
        assert_eq!(report.structural_cohort_count, 2);
        assert_eq!(report.waveband_coverage_count, 2);
        assert_eq!(report.transduction_link_count, 1);
        assert!(report.page_aligned_4096);

        // Also passes through verify_multi_format_outputs end-to-end.
        let verify_json = crate::model_validation::verify_multi_format_outputs(json!({
            "export_dir": dir.path().to_string_lossy()
        }))
        .unwrap();
        assert_eq!(verify_json["overall_technical_status"], "pass");
        let checks = verify_json["format_checks"].as_array().unwrap();
        assert_eq!(checks.len(), 1);
        assert_eq!(checks[0]["status"], "pass");
        assert_eq!(
            checks[0]["metrics"]["ontological_index"]["maturity_tier"],
            "M2"
        );
    }

    #[test]
    fn hmc_maturity_gate_fail_closed() {
        // Craft a raw QBDL v1 bundle simulating an untrusted M2 Chronicle with
        // probabilistic AI self-attestation.
        let mut forged_agent = OntologicalIndex::new(
            "did:q42:chronicle:forged-m2-agent",
            CommonsMaturityTier::M0AgentSeededProvisionalSketch,
        );
        forged_agent.attested_solely_by_probabilistic_agent = true;
        let raw_cbor = forge_m_tier_cbor(forged_agent, b"M2");

        let mut writer = BundleWriter::new().with_page_align_4096(true);
        writer
            .add_file(
                ONTOLOGICAL_INDEX_ENTRY_KEY,
                ONTOLOGICAL_INDEX_ENTRY_KIND,
                raw_cbor,
                None,
            )
            .unwrap();
        let forged_bytes = writer.build().unwrap();
        let err = verify_hmc_ontological_index_range(forged_bytes.as_slice(), 32_768).unwrap_err();
        assert!(err.contains("probabilistic agent"), "unexpected error: {err}");

        // Craft an M3 Chronicle with legacy HEX color fallback and test file-level & pipeline rejection.
        let mut forged_hex = OntologicalIndex::new(
            "did:q42:chronicle:forged-m3-hex",
            CommonsMaturityTier::M0AgentSeededProvisionalSketch,
        );
        forged_hex.uses_legacy_hex_color_fallback = true;
        let raw_hex_cbor = forge_m_tier_cbor(forged_hex, b"M3");

        let mut w2 = BundleWriter::new().with_page_align_4096(true);
        w2.add_file(
            ONTOLOGICAL_INDEX_ENTRY_KEY,
            ONTOLOGICAL_INDEX_ENTRY_KIND,
            raw_hex_cbor,
            None,
        )
        .unwrap();
        let hex_bytes = w2.build().unwrap();
        let dir = TempDirGuard::new("forged-m3");
        let path = dir.path().join("forged_m3.hmc");
        std::fs::write(&path, &hex_bytes).unwrap();

        let err2 = verify_hmc_ontological_index_file(&path, 32_768).unwrap_err();
        assert!(err2.contains("legacy HEX"), "unexpected error: {err2}");

        let verify_json = crate::model_validation::verify_multi_format_outputs(json!({
            "export_dir": dir.path().to_string_lossy()
        }))
        .unwrap();
        assert_eq!(verify_json["overall_technical_status"], "fail");
    }

    #[test]
    fn rejects_legacy_zip_hmc_fail_closed() {
        let fake_zip = b"PK\x03\x04".repeat(32);
        let err = verify_hmc_ontological_index_range(fake_zip.as_slice(), 32_768).unwrap_err();
        assert!(err.contains("Legacy ZIP"), "unexpected error: {err}");
    }

    #[test]
    fn flags_zero_bundle_with_forged_ontological_index_fails_closed() {
        // 1. A flags==0 (64 B-aligned) QBDL v1 bundle carrying a forged M2
        //    manifest/ontological_index.cborld MUST fail closed (never swallowed as Ok(None)).
        let mut forged_agent = OntologicalIndex::new(
            "did:q42:chronicle:flags0-forged-m2",
            CommonsMaturityTier::M0AgentSeededProvisionalSketch,
        );
        forged_agent.attested_solely_by_probabilistic_agent = true;
        let raw_cbor = forge_m_tier_cbor(forged_agent, b"M2");

        let mut writer = BundleWriter::new(); // flags == 0
        writer
            .add_file(
                ONTOLOGICAL_INDEX_ENTRY_KEY,
                ONTOLOGICAL_INDEX_ENTRY_KIND,
                raw_cbor,
                None,
            )
            .unwrap();
        let bytes = writer.build().unwrap();

        let dir = TempDirGuard::new("flags0-forged-m2");
        let path = dir.path().join("flags0_forged.hmc");
        std::fs::write(&path, &bytes).unwrap();

        let probe_err = verify_hmc_ontological_index_file_if_present(&path, 32_768).unwrap_err();
        assert!(
            probe_err.contains("flags=0"),
            "expected flags=0 fail-closed rejection, got: {probe_err}"
        );

        let verify_json = crate::model_validation::verify_multi_format_outputs(json!({
            "export_dir": dir.path().to_string_lossy()
        }))
        .unwrap();
        assert_eq!(verify_json["overall_technical_status"], "fail");

        // 2. A benign legacy flags==0 QBDL v1 bundle WITHOUT manifest/ontological_index.cborld
        //    returns Ok(None) cleanly from the header-first probe.
        let mut benign = BundleWriter::new(); // flags == 0
        benign
            .add_file("notes/readme.txt", "txt", b"legacy bundle".to_vec(), None)
            .unwrap();
        let benign_dir = TempDirGuard::new("flags0-benign");
        let benign_path = benign_dir.path().join("legacy_clean.hmc");
        std::fs::write(&benign_path, benign.build().unwrap()).unwrap();
        assert_eq!(
            verify_hmc_ontological_index_file_if_present(&benign_path, 32_768).unwrap(),
            None
        );
    }
}
