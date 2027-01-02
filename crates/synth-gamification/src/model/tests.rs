// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;

const MISSION_AND_AWARDS_YAML: &str =
    include_str!("../../../../docs/gamification/examples/mission-and-awards.q42.yaml");
const STARTER_FIRST_SPARK_YAML: &str =
    include_str!("../../../../docs/gamification/examples/starter-first-spark.q42.yaml");
const ASSET_PROJECT_YAML: &str = include_str!(
    "../../../../docs/gamification/examples/asset-project-requirements-and-scorecard.q42.yaml"
);
const HYBRID_SPECIMEN_YAML: &str = include_str!(
    "../../../../docs/gamification/examples/hybrid-encyclopedia-and-specimen.q42.yaml"
);

const VALID_DIGEST_A: &str = "0000000000000000000000000000000000000000000000000000000000000001";

fn obj(id: &str, weight_bps: u64, deps: &[&str], completion_bps: u64, verified: bool) -> ProductionObjective {
    ProductionObjective {
        id: id.to_owned(),
        title: String::new(),
        stage: ProductionStage::Author,
        weight_bps,
        base_points: 100,
        is_mandatory: true,
        depends_on: deps.iter().map(|s| (*s).to_owned()).collect(),
        complexity_tier: ComplexityTier::TierMStandard,
        completion_bps,
        verified,
    }
}

fn minimal_mission(objectives: Vec<ProductionObjective>) -> Mission {
    Mission {
        id: "urn:synth:mission:test".to_owned(),
        title: "Test Mission".to_owned(),
        creator: "Test".to_owned(),
        steward_did: String::new(),
        license: "CC-BY-NC-ND-4.0".to_owned(),
        archetype: String::new(),
        quality_profile: "production16".to_owned(),
        complexity_tier: ComplexityTier::TierMStandard,
        target_artwork: None,
        optimisation_profile: None,
        objectives,
        scenes: Vec::new(),
    }
}

#[test]
fn inspect_all_four_real_q42_yaml_examples() {
    for (name, content) in [
        ("mission-and-awards", MISSION_AND_AWARDS_YAML),
        ("starter-first-spark", STARTER_FIRST_SPARK_YAML),
        ("asset-project", ASSET_PROJECT_YAML),
        ("hybrid-specimen", HYBRID_SPECIMEN_YAML),
    ] {
        let header = inspect_q42_yaml_header(content)
            .unwrap_or_else(|e| panic!("{name} header failed to parse: {e}"));
        let map = header.as_mapping().expect("must be mapping");
        assert!(
            map.get("schema").is_some(),
            "{name} should contain schema key"
        );
    }
}

#[test]
fn load_real_mission_yaml_fixtures_and_validate() {
    let cotter = load_mission_yaml(MISSION_AND_AWARDS_YAML).expect("cotter mission must load");
    assert_eq!(cotter.id, "urn:synth:mission:cotter-river-chronicle");
    assert_eq!(cotter.scenes.len(), 1);
    assert_eq!(cotter.scenes[0].objectives.len(), 4);
    assert_eq!(cotter.scenes[0].assets.len(), 1);
    assert_eq!(cotter.scenes[0].assets[0].objectives.len(), 9);
    assert_eq!(
        cotter.scenes[0].assets[0].complexity_tier,
        ComplexityTier::TierLHero
    );
    assert!(cotter.optimisation_profile.is_some());
    assert!(cotter.scenes[0].target_artwork.is_some());
    assert!(cotter.scenes[0].assets[0].target_artwork.is_some());
    assert_eq!(
        cotter.scenes[0].assets[0].objectives[0].stage,
        ProductionStage::Discover
    );
    assert_eq!(
        cotter.scenes[0].assets[0].objectives[8].stage,
        ProductionStage::SealStream
    );

    let spark = load_mission_yaml(STARTER_FIRST_SPARK_YAML).expect("spark mission must load");
    assert_eq!(spark.id, "urn:synth:mission:starter-first-spark");
    assert_eq!(spark.objectives.len(), 3);
    assert_eq!(spark.complexity_tier, ComplexityTier::TierSMicro);
    assert_eq!(spark.objectives[0].stage, ProductionStage::TargetArt);
    assert_eq!(spark.objectives[1].stage, ProductionStage::Author);
    assert_eq!(spark.objectives[2].stage, ProductionStage::Verify);

    // Non-mission ProjectContract YAML envelopes fail closed in load_mission_yaml.
    assert!(matches!(
        load_mission_yaml(ASSET_PROJECT_YAML),
        Err(GamError::InvalidYaml(_))
    ));
    assert!(matches!(
        load_mission_yaml(HYBRID_SPECIMEN_YAML),
        Err(GamError::InvalidYaml(_))
    ));
}

#[test]
fn flat_mission_serde_yaml_round_trip() {
    let mut m = minimal_mission(vec![
        obj("a", 4_000, &[], 10_000, true),
        obj("b", 6_000, &["a"], 5_000, false),
    ]);
    m.target_artwork = Some(TargetArtworkPack {
        id: "ta-1".to_owned(),
        title: "Concept".to_owned(),
        pack_uri: "art/".to_owned(),
        sha256: Some(VALID_DIGEST_A.to_owned()),
        views: vec![TargetArtworkView {
            label: "front".to_owned(),
            file: "front.png".to_owned(),
            sha256: VALID_DIGEST_A.to_owned(),
        }],
        oa_annotations: vec!["oa:1".to_owned()],
        steward_locked: true,
    });
    let encoded = serde_yaml::to_string(&m).expect("serialize mission");
    let decoded = load_mission_yaml(&encoded).expect("round-trip load mission");
    assert_eq!(decoded, m);
}

#[test]
fn kahn_orders_diamond_and_dedups_edges() {
    let objs = vec![
        obj("d", 2_500, &["b", "c", "b"], 0, false),
        obj("b", 2_500, &["a"], 0, false),
        obj("c", 2_500, &["a"], 0, false),
        obj("a", 2_500, &[], 0, false),
    ];
    let order = topological_order_objectives(&objs).expect("diamond DAG must sort");
    let pos = |id: &str| order.iter().position(|x| x == id).unwrap();
    assert_eq!(order.len(), 4);
    assert!(pos("a") < pos("b"));
    assert!(pos("a") < pos("c"));
    assert!(pos("b") < pos("d"));
    assert!(pos("c") < pos("d"));
}

#[test]
fn kahn_detects_self_two_indirect_and_disconnected_cycles() {
    let self_loop = vec![obj("a", 10_000, &["a"], 0, false)];
    assert!(matches!(
        topological_order_objectives(&self_loop),
        Err(GamError::CycleDetected(_))
    ));

    let two_cycle = vec![
        obj("a", 5_000, &["b"], 0, false),
        obj("b", 5_000, &["a"], 0, false),
    ];
    assert!(matches!(
        topological_order_objectives(&two_cycle),
        Err(GamError::CycleDetected(_))
    ));

    let indirect = vec![
        obj("a", 3_000, &["c"], 0, false),
        obj("b", 3_000, &["a"], 0, false),
        obj("c", 4_000, &["b"], 0, false),
    ];
    assert!(matches!(
        topological_order_objectives(&indirect),
        Err(GamError::CycleDetected(_))
    ));

    let disconnected = vec![
        obj("ok1", 2_500, &[], 0, false),
        obj("ok2", 2_500, &["ok1"], 0, false),
        obj("x", 2_500, &["z"], 0, false),
        obj("y", 1_500, &["x"], 0, false),
        obj("z", 1_000, &["y"], 0, false),
    ];
    assert!(matches!(
        topological_order_objectives(&disconnected),
        Err(GamError::CycleDetected(_))
    ));
}

#[test]
fn kahn_rejects_unknown_dep_duplicate_id_and_empty_id() {
    let unknown = vec![obj("a", 10_000, &["ghost"], 0, false)];
    assert!(matches!(
        topological_order_objectives(&unknown),
        Err(GamError::Invariant(_))
    ));

    let dup = vec![
        obj("a", 5_000, &[], 0, false),
        obj("a", 5_000, &[], 0, false),
    ];
    assert!(matches!(
        topological_order_objectives(&dup),
        Err(GamError::Invariant(_))
    ));

    let empty = vec![obj("   ", 10_000, &[], 0, false)];
    assert!(matches!(
        topological_order_objectives(&empty),
        Err(GamError::Invariant(_))
    ));
}

#[test]
fn validate_mission_enforces_weights_cross_level_dag_and_digests() {
    // Weight sum mismatch at mission level
    let bad_weight = minimal_mission(vec![
        obj("a", 5_000, &[], 0, false),
        obj("b", 4_999, &[], 0, false),
    ]);
    assert!(matches!(
        validate_mission(&bad_weight),
        Err(GamError::WeightSumMismatch {
            expected: 10_000,
            actual: 9_999
        })
    ));

    // Optional objective does not pollute mandatory weight sum
    let mut opt = obj("opt", 3_000, &[], 0, false);
    opt.is_mandatory = false;
    let with_opt = minimal_mission(vec![obj("m", 10_000, &[], 0, false), opt]);
    assert!(validate_mission(&with_opt).is_ok());

    // Overflowing u64 weight sum fails closed without wrapping to 10_000
    let overflow_w = minimal_mission(vec![
        obj("a", u64::MAX, &[], 0, false),
        obj("b", 10_001, &[], 0, false),
    ]);
    assert!(matches!(
        validate_mission(&overflow_w),
        Err(GamError::WeightSumMismatch { .. })
    ));

    // Cross-level cycle between scene objective and asset objective
    let mut cross_cycle = minimal_mission(vec![]);
    cross_cycle.scenes.push(Scene {
        id: "s1".to_owned(),
        title: String::new(),
        subject_kind: "Chronicle".to_owned(),
        weight_bps: 10_000,
        is_mandatory: true,
        target_artwork: None,
        objectives: vec![obj("s_obj", 5_000, &["a_obj"], 0, false)],
        assets: vec![Asset {
            id: "a1".to_owned(),
            title: String::new(),
            weight_bps: 5_000,
            is_mandatory: true,
            complexity_tier: ComplexityTier::TierSMicro,
            target_artwork: None,
            objectives: vec![obj("a_obj", 10_000, &["s_obj"], 0, false)],
        }],
    });
    assert!(matches!(
        validate_mission(&cross_cycle),
        Err(GamError::CycleDetected(_))
    ));

    // Target artwork rejects uppercase / truncated SHA-256 and unlocked empty steward lock
    let mut bad_digest = minimal_mission(vec![]);
    bad_digest.target_artwork = Some(TargetArtworkPack {
        id: "ta".to_owned(),
        title: String::new(),
        pack_uri: String::new(),
        sha256: Some(VALID_DIGEST_A.replace('0', "A")),
        views: Vec::new(),
        oa_annotations: Vec::new(),
        steward_locked: true,
    });
    assert!(matches!(
        validate_mission(&bad_digest),
        Err(GamError::InvalidDigest(_))
    ));

    bad_digest.target_artwork.as_mut().unwrap().sha256 = None;
    assert!(matches!(
        validate_mission(&bad_digest),
        Err(GamError::InvalidDigest(_))
    ));

    // Optimisation profile rejects exceeding 42 MiB Sentinel or non-zero heap allocs
    let mut bad_opt = minimal_mission(vec![]);
    bad_opt.optimisation_profile = Some(OptimisationProfile {
        id: "opt".to_owned(),
        title: String::new(),
        container_profile: "production16".to_owned(),
        max_ring_bytes: 0,
        max_aggregate_bytes: 0,
        max_package_bytes: 0,
        raymarch_max_steps_lt: 31,
        q42_sentinel_max_bytes: Q42_SENTINEL_MAX_BYTES + 1,
        q42_sentinel_heap_allocs: 0,
        page_aligned_4096: true,
        max_range_read_hydration_bps: 5_000,
        frame_time_p95_us_target: 16_666,
        dual_backend_parity_bps_min: 9_500,
        harding_pse_max_flash_milli_hz: 3_000,
    });
    assert!(matches!(
        validate_mission(&bad_opt),
        Err(GamError::Invariant(_))
    ));
}

#[test]
fn rollup_bankers_rounding_and_mandatory_incomplete_cap() {
    // Empty mandatory set returns 0
    assert_eq!(compute_rollup_completion_bps(&[]).unwrap(), 0);
    assert!(!is_seal_ready(&[]));

    // Exact weighted average: (5000*10000 + 5000*5001) / 10000 = 7500.5 -> 7500 (even!)
    let even_tie = vec![
        obj("a", 5_000, &[], 10_000, true),
        obj("b", 5_000, &[], 5_001, false),
    ];
    assert_eq!(compute_rollup_completion_bps(&even_tie).unwrap(), 7_500);

    // (5000*10000 + 5000*5003) / 10000 = 7501.5 -> 7502 (even!)
    let odd_tie = vec![
        obj("a", 5_000, &[], 10_000, true),
        obj("b", 5_000, &[], 5_003, false),
    ];
    assert_eq!(compute_rollup_completion_bps(&odd_tie).unwrap(), 7_502);

    // 9999.6 rounds to 10000 mathematically, MUST cap at 9999 when mandatory incomplete!
    let almost = vec![
        obj("a", 9_999, &[], 10_000, true),
        obj("b", 1, &[], 6_000, false),
    ];
    assert_eq!(compute_rollup_completion_bps(&almost).unwrap(), 9_999);
    assert!(!is_seal_ready(&almost));

    // All at 10000 but one unverified -> still capped at 9999 and not seal-ready!
    let unverified = vec![
        obj("a", 5_000, &[], 10_000, true),
        obj("b", 5_000, &[], 10_000, false),
    ];
    assert_eq!(compute_rollup_completion_bps(&unverified).unwrap(), 9_999);
    assert!(!is_seal_ready(&unverified));

    // All complete and verified -> exact 10000 and seal-ready!
    let done = vec![
        obj("a", 5_000, &[], 10_000, true),
        obj("b", 5_000, &[], 10_000, true),
    ];
    assert_eq!(compute_rollup_completion_bps(&done).unwrap(), 10_000);
    assert!(is_seal_ready(&done));

    // Zero weight sum fails closed with DivisionByZero
    let zero_w = vec![obj("a", 0, &[], 5_000, false)];
    assert!(matches!(
        compute_rollup_completion_bps(&zero_w),
        Err(GamError::DivisionByZero)
    ));
}

#[test]
fn malformed_yaml_inputs_fail_closed() {
    assert!(matches!(
        inspect_q42_yaml_header(""),
        Err(GamError::InvalidYaml(_))
    ));
    assert!(matches!(
        inspect_q42_yaml_header("   \n\t "),
        Err(GamError::InvalidYaml(_))
    ));
    assert!(matches!(
        inspect_q42_yaml_header("- just\n- a\n- list\n"),
        Err(GamError::InvalidYaml(_))
    ));
    assert!(matches!(
        load_mission_yaml("mission: not-a-mapping\n"),
        Err(GamError::InvalidYaml(_))
    ));
    assert!(matches!(
        load_mission_yaml(
            "id: m\nobjectives:\n  - id: o\n    stage: STAGE-99:BOGUS\n    weight_bps: 10000\n    base_points: 10\n"
        ),
        Err(GamError::InvalidYaml(_))
    ));
}
