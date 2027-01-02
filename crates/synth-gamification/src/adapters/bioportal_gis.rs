// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Zero-float adapter for `synth_bioportal` zero-OWL refactor verification,
//! SHACL conformance, DEM terrain RMSE, watercourse alignment, and native
//! flora/fauna species integrity (Doc 08 Source 14).

use serde::{Deserialize, Serialize};

use crate::proof_bundle::DeterministicProofBundle;
use crate::types::{sha256_hex, GamError, BPS_ONE};

/// Default Bronze maximum permitted DEM elevation RMSE (`500 mm` = `0.5 m`).
pub const MAX_DEM_ELEVATION_RMSE_MM: u64 = 500;

/// Default minimum permitted watercourse alignment (`9000 bps` = `90.00%`).
pub const MIN_WATERCOURSE_ALIGNMENT_BPS: u64 = 9_000;

/// Integer-only ecological ontology & GIS geomorphology verification report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BioPortalGisReport {
    pub zero_owl_bloat: bool,
    pub shacl_passed: bool,
    pub dem_elevation_rmse_mm: u64,
    pub watercourse_alignment_bps: u64,
    pub non_native_species_count: u32,
}

impl BioPortalGisReport {
    /// Validate invariants fail-closed (`watercourse_alignment_bps <= BPS_ONE`).
    pub fn validate(&self) -> Result<(), GamError> {
        if self.watercourse_alignment_bps > BPS_ONE {
            return Err(GamError::Invariant(format!(
                "watercourse_alignment_bps ({}) exceeds {BPS_ONE}",
                self.watercourse_alignment_bps
            )));
        }
        Ok(())
    }
}

/// Fail-closed evaluation of a [`BioPortalGisReport`] against custom limits.
///
/// Requires `zero_owl_bloat`, `shacl_passed`, `dem_elevation_rmse_mm <= max_dem_rmse_mm`,
/// `watercourse_alignment_bps >= min_watercourse_bps`, and
/// `non_native_species_count <= max_non_native_species`.
pub fn evaluate_bioportal_gis_with_limits(
    report: &BioPortalGisReport,
    max_dem_rmse_mm: u64,
    min_watercourse_bps: u64,
    max_non_native_species: u32,
) -> Result<bool, GamError> {
    report.validate()?;
    if min_watercourse_bps > BPS_ONE {
        return Err(GamError::Invariant(format!(
            "min_watercourse_bps ({min_watercourse_bps}) exceeds {BPS_ONE}"
        )));
    }
    Ok(report.zero_owl_bloat
        && report.shacl_passed
        && report.dem_elevation_rmse_mm <= max_dem_rmse_mm
        && report.watercourse_alignment_bps >= min_watercourse_bps
        && report.non_native_species_count <= max_non_native_species)
}

/// Fail-closed evaluation using strict native-biome defaults (`<= 500 mm` DEM
/// RMSE, `>= 9000 bps` watercourse alignment, `0` non-native species).
pub fn evaluate_bioportal_gis(report: &BioPortalGisReport) -> Result<bool, GamError> {
    evaluate_bioportal_gis_with_limits(
        report,
        MAX_DEM_ELEVATION_RMSE_MM,
        MIN_WATERCOURSE_ALIGNMENT_BPS,
        0,
    )
}

/// Evaluate `report` and attach its canonical SHA-256 sub-proof digest inside
/// `bundle`, marking `bundle.verified = false` fail-closed on failure.
pub fn apply_to_proof_bundle(
    report: &BioPortalGisReport,
    bundle: &mut DeterministicProofBundle,
) -> Result<bool, GamError> {
    let ok = evaluate_bioportal_gis(report)?;
    if !ok {
        bundle.verified = false;
    }
    let encoded =
        serde_json::to_vec(report).map_err(|e| GamError::Serialization(e.to_string()))?;
    bundle
        .sub_proof_digests
        .insert("bioportal_gis:report".into(), sha256_hex(&encoded));
    bundle.sealed_digest_sha256.clear();
    Ok(ok)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::is_valid_sha256_hex;

    fn clean_bioportal() -> BioPortalGisReport {
        BioPortalGisReport {
            zero_owl_bloat: true,
            shacl_passed: true,
            dem_elevation_rmse_mm: 500,
            watercourse_alignment_bps: 9_000,
            non_native_species_count: 0,
        }
    }

    #[test]
    fn clean_report_passes_at_exact_boundaries() {
        let ok = clean_bioportal();
        assert!(evaluate_bioportal_gis(&ok).unwrap());
    }

    #[test]
    fn fails_closed_on_owl_bloat_shacl_dem_watercourse_or_non_native() {
        let mut owl = clean_bioportal();
        owl.zero_owl_bloat = false;
        assert!(!evaluate_bioportal_gis(&owl).unwrap());

        let mut shacl = clean_bioportal();
        shacl.shacl_passed = false;
        assert!(!evaluate_bioportal_gis(&shacl).unwrap());

        let mut high_dem = clean_bioportal();
        high_dem.dem_elevation_rmse_mm = MAX_DEM_ELEVATION_RMSE_MM + 1;
        assert!(!evaluate_bioportal_gis(&high_dem).unwrap());

        let mut low_water = clean_bioportal();
        low_water.watercourse_alignment_bps = MIN_WATERCOURSE_ALIGNMENT_BPS - 1;
        assert!(!evaluate_bioportal_gis(&low_water).unwrap());

        let mut exotic = clean_bioportal();
        exotic.non_native_species_count = 1;
        assert!(!evaluate_bioportal_gis(&exotic).unwrap());
        assert!(evaluate_bioportal_gis_with_limits(&exotic, 500, 9_000, 1).unwrap());
    }

    #[test]
    fn rejects_invalid_bps_and_updates_proof_bundle() {
        let mut over = clean_bioportal();
        over.watercourse_alignment_bps = BPS_ONE + 1;
        assert!(matches!(
            evaluate_bioportal_gis(&over),
            Err(GamError::Invariant(_))
        ));

        let mut bad = clean_bioportal();
        bad.non_native_species_count = 2;
        let mut bundle = DeterministicProofBundle {
            bundle_id: "b-bio".into(),
            objective_id: "obj-bio".into(),
            provider_id: "prov-a".into(),
            verified: true,
            sealed_digest_sha256: sha256_hex(b"old"),
            ..Default::default()
        };
        assert!(!apply_to_proof_bundle(&bad, &mut bundle).unwrap());
        assert!(!bundle.verified);
        assert!(bundle.sealed_digest_sha256.is_empty());
        assert!(is_valid_sha256_hex(
            &bundle.sub_proof_digests["bioportal_gis:report"]
        ));
    }
}
