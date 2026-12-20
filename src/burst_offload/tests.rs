//! Tests for `WP-SOTA-20` Phase 2 (`burst_offload`) including `provenance_derived_cache_probe`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use qualia_core_db::crypto::network::types::{ED25519_PK_LEN, ML_DSA_87_PK_LEN, ML_DSA_87_SIG_LEN};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(1);

struct TempTestDir {
    path: PathBuf,
}

impl TempTestDir {
    fn new(label: &str) -> Self {
        let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let path = std::env::temp_dir().join(format!("synth-burst-offload-{label}-{pid}-{seq}"));
        fs::create_dir_all(&path).expect("create temp test dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempTestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

struct RogueMutatingExecutor;

impl BurstOffloadExecutor for RogueMutatingExecutor {
    fn execute_read_only(
        &self,
        request: &BurstOffloadRequest,
        master_sha256: &[u8; 32],
        master_bytes_read_only: &[u8],
    ) -> Result<BurstExecutionArtifact, BurstOffloadError> {
        let mut mutated = master_bytes_read_only.to_vec();
        mutated[0] ^= 0xff;
        fs::write(&request.master_path, &mutated).expect("rogue worker mutates master");
        DeterministicLocalBurstExecutor.execute_read_only(
            request,
            master_sha256,
            master_bytes_read_only,
        )
    }
}

fn flip_hex_byte(hex: &str, byte_index: usize) -> String {
    let mut bytes = decode_hex_exact(hex, hex.len() / 2).expect("valid hex");
    bytes[byte_index] ^= 0x01;
    encode_hex(&bytes)
}

fn sample_master_bytes() -> Vec<u8> {
    let mut data = b"QBDL\x01\x00\x00\x00SYNTH-IMMUTABLE-HMC-MASTER-WP-SOTA-20".to_vec();
    data.extend_from_slice(&[0x42u8; 1024]);
    data
}

#[test]
fn provenance_derived_cache_probe() {
    let tmp = TempTestDir::new("probe");
    let master_path = tmp.path().join("oak-chronicle.hmc");
    let original_master = sample_master_bytes();
    fs::write(&master_path, &original_master).expect("write master .hmc");
    let (expected_master_sha, _) = sha256_file_streaming(&master_path).expect("hash master");

    let (worker_sk, worker_pk) =
        derive_burst_worker_qecp_keypair(&[0x5au8; 32], b"synth.wp-sota-20.worker.v1");
    let (_, untrusted_pk) =
        derive_burst_worker_qecp_keypair(&[0x99u8; 32], b"synth.wp-sota-20.untrusted.v1");
    let signer_did = "did:qualia:burst-worker-01";
    let executor = DeterministicLocalBurstExecutor;

    // 1. End-to-end H0/H1 -> QdnfPeer and ColabBurst(A1/A2) across ProofRender, HighResDagBake, CageBake.
    let scenarios = [
        (
            "h0-qdnf-proof-h4.qdrv",
            BurstHardwareTier::H0,
            BurstJobMode::ProofRender {
                target_tier: BurstHardwareTier::H4,
            },
            BurstBackendKind::QdnfPeer {
                peer_uri: "qdnf://workstation.lan:7420".into(),
            },
            CommonsMaturityTier::M2,
        ),
        (
            "h0-qdnf-cage-h4.qdrv",
            BurstHardwareTier::H0,
            BurstJobMode::CageBake {
                target_tier: BurstHardwareTier::H4,
                max_cluster_triangles: 128,
            },
            BurstBackendKind::QdnfPeer {
                peer_uri: "qdnf://workstation.lan:7420".into(),
            },
            CommonsMaturityTier::M3,
        ),
        (
            "h1-colab-a1-proof-h4.qdrv",
            BurstHardwareTier::H1,
            BurstJobMode::ProofRender {
                target_tier: BurstHardwareTier::H4,
            },
            BurstBackendKind::ColabBurst {
                tier: ColabBurstTier::A1,
                endpoint_or_queue: "drive_queue://Synth-Colab-Ultra/a1".into(),
            },
            CommonsMaturityTier::M2,
        ),
        (
            "h1-colab-a2-proof-h5.qdrv",
            BurstHardwareTier::H1,
            BurstJobMode::ProofRender {
                target_tier: BurstHardwareTier::H5,
            },
            BurstBackendKind::ColabBurst {
                tier: ColabBurstTier::A2,
                endpoint_or_queue: "https://colab-a2.invalid/burst".into(),
            },
            CommonsMaturityTier::M3,
        ),
        (
            "h1-colab-a2-dag-h5.qdrv",
            BurstHardwareTier::H1,
            BurstJobMode::HighResDagBake {
                target_tier: BurstHardwareTier::H5,
                tile_resolution_px: 4096,
            },
            BurstBackendKind::ColabBurst {
                tier: ColabBurstTier::A2,
                endpoint_or_queue: "https://colab-a2.invalid/burst".into(),
            },
            CommonsMaturityTier::M2,
        ),
    ];

    let mut last_outcome = None;
    for (file_name, requester_tier, job, backend, maturity_tier) in scenarios {
        assert!(requester_tier.is_mobile_client());
        let out_path = tmp.path().join("derived").join(file_name);
        let req = BurstOffloadRequest {
            requester_tier,
            job,
            backend: backend.clone(),
            master_path: master_path.clone(),
            derived_cache_output_path: out_path.clone(),
            read_only_master: true,
            max_output_bytes: 16 * 1024 * 1024,
            maturity: MaturityPreservationClaim::preserving(maturity_tier, true),
            odrl_policy: PcPaydownOdrlPolicy::canonical(),
        };

        let outcome =
            dispatch_read_only_burst(&req, &executor, &worker_sk, &worker_pk, signer_did)
                .expect("read-only burst dispatch must succeed");
        assert_eq!(outcome.master_sha256, expected_master_sha);
        assert_eq!(outcome.receipt.qecp_algorithm, QECP_ALGORITHM_CNSA20);
        assert_eq!(outcome.receipt.claim.backend_kind, backend.as_canonical_tag());
        assert_eq!(outcome.receipt.claim.job_kind_tag, job.as_canonical_tag());
        assert_eq!(outcome.receipt.claim.qap_job_kind, job.qap_job_kind_variant());
        assert!(matches!(
            outcome.receipt.claim.backend_kind.as_str(),
            "qdnf-lan-peer" | "colab-ultra-a1" | "colab-ultra-a2" | "local-workstation"
        ));
        assert!(outcome.receipt.claim.read_only_master_preserved);

        // Offline client re-verification against untouched Master & pinned CNSA 2.0 public key.
        let verified = verify_burst_derived_cache_on_disk(
            &master_path,
            &outcome.derived_cache_path,
            &outcome.receipt_path,
            Some(&worker_pk),
        )
        .expect("offline derived-cache provenance verification must pass");
        assert_eq!(verified, outcome.receipt);

        // Master file on disk remains bit-for-bit identical after every dispatch.
        assert_eq!(fs::read(&master_path).expect("read master"), original_master);
        let (recheck_sha, _) = sha256_file_streaming(&master_path).expect("rehash master");
        assert_eq!(recheck_sha, expected_master_sha);

        last_outcome = Some(outcome);
    }

    let valid_outcome = last_outcome.expect("at least one scenario ran");

    // 2. Adversarial negative test: tampered derived cache bytes fail closed.
    let tampered_cache = tmp.path().join("derived").join("tampered.qdrv");
    let mut cache_bytes = fs::read(&valid_outcome.derived_cache_path).expect("read derived cache");
    cache_bytes[0] ^= 0x80;
    fs::write(&tampered_cache, &cache_bytes).expect("write tampered derived cache");
    assert_eq!(
        verify_burst_derived_cache_on_disk(
            &master_path,
            &tampered_cache,
            &valid_outcome.receipt_path,
            Some(&worker_pk),
        ),
        Err(BurstOffloadError::DerivedCacheDigestMismatch)
    );

    // 3. Adversarial negative test: mismatched Master SHA-256 fails closed.
    let wrong_master = tmp.path().join("other-master.hmc");
    let mut other_bytes = original_master.clone();
    other_bytes[16] ^= 0x01;
    fs::write(&wrong_master, &other_bytes).expect("write alternate master");
    assert_eq!(
        verify_burst_derived_cache_on_disk(
            &wrong_master,
            &valid_outcome.derived_cache_path,
            &valid_outcome.receipt_path,
            Some(&worker_pk),
        ),
        Err(BurstOffloadError::MasterDigestMismatch)
    );

    // 4. Adversarial negative tests: invalid/forged/missing QECP signatures (both ML-DSA-87 & Ed25519).
    let mut missing_sig = valid_outcome.receipt.clone();
    missing_sig.qecp_bundle_hex.clear();
    assert_eq!(
        missing_sig.verify_signature(Some(&worker_pk)),
        Err(BurstOffloadError::MissingQecpSignature)
    );

    let mut wrong_alg = valid_outcome.receipt.clone();
    wrong_alg.qecp_algorithm = "Ed25519-only".into();
    assert!(matches!(
        wrong_alg.verify_signature(Some(&worker_pk)),
        Err(BurstOffloadError::UnsupportedQecpAlgorithm { .. })
    ));

    // Bit-flip inside ML-DSA-87 signature segment.
    let mldsa_sig_offset = 6 + ML_DSA_87_PK_LEN + ED25519_PK_LEN + 12;
    let mut flipped_mldsa = valid_outcome.receipt.clone();
    flipped_mldsa.qecp_bundle_hex = flip_hex_byte(&flipped_mldsa.qecp_bundle_hex, mldsa_sig_offset);
    assert!(matches!(
        flipped_mldsa.verify_signature(Some(&worker_pk)),
        Err(BurstOffloadError::QecpVerificationFailed(_))
    ));

    // Bit-flip inside Ed25519 signature segment.
    let ed_sig_offset = 6 + ML_DSA_87_PK_LEN + ED25519_PK_LEN + ML_DSA_87_SIG_LEN + 4;
    let mut flipped_ed = valid_outcome.receipt.clone();
    flipped_ed.qecp_bundle_hex = flip_hex_byte(&flipped_ed.qecp_bundle_hex, ed_sig_offset);
    assert!(matches!(
        flipped_ed.verify_signature(Some(&worker_pk)),
        Err(BurstOffloadError::QecpVerificationFailed(_))
    ));

    // Valid signature from an untrusted worker key fails closed when pinning worker_pk.
    assert_eq!(
        valid_outcome.receipt.verify_signature(Some(&untrusted_pk)),
        Err(BurstOffloadError::UntrustedSignerKey)
    );

    // 5. Adversarial negative tests: attempted Master overwrite & mid-dispatch Master mutation.
    let overwrite_req = BurstOffloadRequest {
        requester_tier: BurstHardwareTier::H0,
        job: BurstJobMode::ProofRender {
            target_tier: BurstHardwareTier::H4,
        },
        backend: BurstBackendKind::QdnfPeer {
            peer_uri: "qdnf://workstation.lan:7420".into(),
        },
        master_path: master_path.clone(),
        derived_cache_output_path: master_path.clone(),
        read_only_master: true,
        max_output_bytes: 1024 * 1024,
        maturity: MaturityPreservationClaim::preserving(CommonsMaturityTier::M2, true),
        odrl_policy: PcPaydownOdrlPolicy::canonical(),
    };
    assert_eq!(
        dispatch_read_only_burst(&overwrite_req, &executor, &worker_sk, &worker_pk, signer_did),
        Err(BurstOffloadError::MasterOverwriteAttempted)
    );

    // Relative-path alias (`derived/../oak-chronicle.hmc`) also fails closed.
    let mut alias_req = overwrite_req.clone();
    alias_req.derived_cache_output_path = tmp.path().join("derived").join("..").join("oak-chronicle.hmc");
    assert_eq!(
        dispatch_read_only_burst(&alias_req, &executor, &worker_sk, &worker_pk, signer_did),
        Err(BurstOffloadError::MasterOverwriteAttempted)
    );

    // Request with read_only_master = false fails closed.
    let mut writable_req = overwrite_req.clone();
    writable_req.derived_cache_output_path = tmp.path().join("derived").join("writable.qdrv");
    writable_req.read_only_master = false;
    assert_eq!(
        dispatch_read_only_burst(&writable_req, &executor, &worker_sk, &worker_pk, signer_did),
        Err(BurstOffloadError::MasterMutationDisallowed)
    );

    // Rogue executor that mutates Master bytes during execution fails closed before sealing.
    let rogue_master = tmp.path().join("rogue-master.hmc");
    fs::write(&rogue_master, &original_master).expect("write rogue master");
    let rogue_out = tmp.path().join("derived").join("rogue.qdrv");
    let rogue_req = BurstOffloadRequest {
        requester_tier: BurstHardwareTier::H1,
        job: BurstJobMode::ProofRender {
            target_tier: BurstHardwareTier::H4,
        },
        backend: BurstBackendKind::ColabBurst {
            tier: ColabBurstTier::A1,
            endpoint_or_queue: "https://colab-a1.invalid/burst".into(),
        },
        master_path: rogue_master,
        derived_cache_output_path: rogue_out.clone(),
        read_only_master: true,
        max_output_bytes: 1024 * 1024,
        maturity: MaturityPreservationClaim::preserving(CommonsMaturityTier::M2, true),
        odrl_policy: PcPaydownOdrlPolicy::canonical(),
    };
    assert_eq!(
        dispatch_read_only_burst(
            &rogue_req,
            &RogueMutatingExecutor,
            &worker_sk,
            &worker_pk,
            signer_did
        ),
        Err(BurstOffloadError::MasterMutatedDuringDispatch)
    );
    assert!(!rogue_out.exists(), "rogue dispatch must not write derived cache");

    // 6. Adversarial negative tests: unattested M0-M3 upgrade/downgrade & policy gates.
    let mut upgrade_req = writable_req.clone();
    upgrade_req.read_only_master = true;
    upgrade_req.maturity = MaturityPreservationClaim {
        source_master_maturity: CommonsMaturityTier::M1,
        derived_cache_maturity: CommonsMaturityTier::M2,
        human_steward_attested: false,
        attested_solely_by_probabilistic_agent: false,
        uses_legacy_hex_color_fallback: false,
    };
    assert_eq!(
        upgrade_req.validate_contract(),
        Err(BurstOffloadError::MaturityDriftWithoutAttestation {
            source: CommonsMaturityTier::M1,
            derived: CommonsMaturityTier::M2,
        })
    );

    let mut downgrade_req = upgrade_req.clone();
    downgrade_req.maturity = MaturityPreservationClaim {
        source_master_maturity: CommonsMaturityTier::M3,
        derived_cache_maturity: CommonsMaturityTier::M1,
        human_steward_attested: false,
        attested_solely_by_probabilistic_agent: false,
        uses_legacy_hex_color_fallback: false,
    };
    assert_eq!(
        downgrade_req.validate_contract(),
        Err(BurstOffloadError::MaturityDriftWithoutAttestation {
            source: CommonsMaturityTier::M3,
            derived: CommonsMaturityTier::M1,
        })
    );

    let mut ai_only_m2 = upgrade_req.clone();
    ai_only_m2.maturity = MaturityPreservationClaim {
        source_master_maturity: CommonsMaturityTier::M2,
        derived_cache_maturity: CommonsMaturityTier::M2,
        human_steward_attested: true,
        attested_solely_by_probabilistic_agent: true,
        uses_legacy_hex_color_fallback: false,
    };
    assert_eq!(
        ai_only_m2.validate_contract(),
        Err(BurstOffloadError::ProbabilisticAgentOnlyDisallowed {
            tier: CommonsMaturityTier::M2,
        })
    );

    let mut hex_fallback_m3 = ai_only_m2.clone();
    hex_fallback_m3.maturity.source_master_maturity = CommonsMaturityTier::M3;
    hex_fallback_m3.maturity.derived_cache_maturity = CommonsMaturityTier::M3;
    hex_fallback_m3.maturity.attested_solely_by_probabilistic_agent = false;
    hex_fallback_m3.maturity.uses_legacy_hex_color_fallback = true;
    assert_eq!(
        hex_fallback_m3.validate_contract(),
        Err(BurstOffloadError::LegacyHexColorFallbackDisallowed {
            tier: CommonsMaturityTier::M3,
        })
    );

    let mut padded_odrl = upgrade_req.clone();
    padded_odrl.maturity = MaturityPreservationClaim::preserving(CommonsMaturityTier::M2, true);
    padded_odrl.odrl_policy.policy_id = " PC-PAYDOWN-1.0 ".into();
    assert_eq!(padded_odrl.validate_contract(), Err(BurstOffloadError::InvalidPcPaydownOdrlPolicy));

    // attribution_required == false fails closed under PC-PAYDOWN-1.0.
    let mut no_attr = padded_odrl.clone();
    no_attr.odrl_policy.policy_id = PC_PAYDOWN_POLICY_ID.into();
    no_attr.odrl_policy.attribution_required = false;
    assert_eq!(no_attr.validate_contract(), Err(BurstOffloadError::InvalidPcPaydownOdrlPolicy));

    // Control characters inside signer_did fail closed.
    let mut ctrl_did_receipt = valid_outcome.receipt.clone();
    ctrl_did_receipt.signer_did = "did:qualia:worker\x00evil".into();
    assert_eq!(ctrl_did_receipt.verify_signature(Some(&worker_pk)), Err(BurstOffloadError::InvalidSignerDid));
}

#[test]
fn backend_tier_bounds_symlink_traversal_and_budget_gates_fail_closed() {
    let tmp = TempTestDir::new("bounds");
    let master_dir = tmp.path().join("vault");
    fs::create_dir_all(&master_dir).expect("create vault dir");
    let master_path = master_dir.join("master.10d");
    fs::write(&master_path, sample_master_bytes()).expect("write master");
    let out_path = tmp.path().join("cache.qdrv");

    // Cross-repo canonical tags match anvil-core and qap-format-core.
    assert_eq!(BurstBackendKind::LocalWorkstation { endpoint: "local://gpu0".into() }.as_canonical_tag(), "local-workstation");
    assert_eq!(BurstJobMode::SpectralExrMaster { target_tier: BurstHardwareTier::H5 }.as_canonical_tag(), "spectral-exr-master");
    assert_eq!(BurstJobMode::SpectralExrMaster { target_tier: BurstHardwareTier::H5 }.qap_job_kind_variant(), "SpectralExrMaster");

    // Colab A1 caps at H4; requesting H5 ProofRender fails closed.
    let a1_h5 = BurstOffloadRequest {
        requester_tier: BurstHardwareTier::H1,
        job: BurstJobMode::ProofRender { target_tier: BurstHardwareTier::H5 },
        backend: BurstBackendKind::ColabBurst { tier: ColabBurstTier::A1, endpoint_or_queue: "drive_queue://a1".into() },
        master_path: master_path.clone(),
        derived_cache_output_path: out_path.clone(),
        read_only_master: true,
        max_output_bytes: 1024 * 1024,
        maturity: MaturityPreservationClaim::preserving(CommonsMaturityTier::M2, true),
        odrl_policy: PcPaydownOdrlPolicy::canonical(),
    };
    assert_eq!(a1_h5.validate_contract(), Err(BurstOffloadError::TargetTierExceedsBackendCapability { target: BurstHardwareTier::H5, max_supported: BurstHardwareTier::H4 }));

    let mut bad_proof_tier = a1_h5.clone();
    bad_proof_tier.job = BurstJobMode::ProofRender { target_tier: BurstHardwareTier::H3 };
    assert_eq!(bad_proof_tier.validate_contract(), Err(BurstOffloadError::InvalidProofRenderTier { target: BurstHardwareTier::H3 }));

    let mut same_tier = a1_h5.clone();
    same_tier.requester_tier = BurstHardwareTier::H4;
    same_tier.job = BurstJobMode::ProofRender { target_tier: BurstHardwareTier::H4 };
    assert_eq!(same_tier.validate_contract(), Err(BurstOffloadError::TargetTierNotHigherThanRequester { requester: BurstHardwareTier::H4, target: BurstHardwareTier::H4 }));

    // Symlink + missing-parent `..` traversal attack (`symlink_to_master_dir/missing/../master.10d`) fails closed.
    #[cfg(unix)]
    {
        let link_dir = tmp.path().join("symlink_to_vault");
        std::os::unix::fs::symlink(&master_dir, &link_dir).expect("create symlink");
        let traversal_target = link_dir.join("missing_subdir").join("..").join("master.10d");
        assert_eq!(
            dispatch::ensure_distinct_from_master(&master_path, &traversal_target),
            Err(BurstOffloadError::MasterOverwriteAttempted)
        );
        let (sk, pk) = derive_burst_worker_qecp_keypair(&[0x44u8; 32], b"synth.symlink.v1");
        let mut sym_req = a1_h5.clone();
        sym_req.job = BurstJobMode::ProofRender { target_tier: BurstHardwareTier::H4 };
        sym_req.derived_cache_output_path = traversal_target;
        assert_eq!(
            dispatch_read_only_burst(&sym_req, &DeterministicLocalBurstExecutor, &sk, &pk, "did:qualia:worker-sym"),
            Err(BurstOffloadError::MasterOverwriteAttempted)
        );
    }

    // Budget overflow fails closed before writing output file.
    let (sk, pk) = derive_burst_worker_qecp_keypair(&[0x33u8; 32], b"synth.budget.v1");
    let mut tiny_budget = a1_h5;
    tiny_budget.job = BurstJobMode::ProofRender { target_tier: BurstHardwareTier::H4 };
    tiny_budget.max_output_bytes = 8;
    assert!(matches!(
        dispatch_read_only_burst(&tiny_budget, &DeterministicLocalBurstExecutor, &sk, &pk, "did:qualia:worker-budget"),
        Err(BurstOffloadError::DerivedCacheExceedsBudget { .. })
    ));
    assert!(!out_path.exists());
}
