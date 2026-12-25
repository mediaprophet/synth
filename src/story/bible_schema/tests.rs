// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use crate::story::bible_and_script::{
    CharacterBibleEntry, LocationChronotopeEntry, StyleEmfBibleEntry,
};
use sha2::{Digest, Sha256};
use std::fmt::Write as _;

fn real_blake3(seed: &str) -> String {
    blake3::hash(seed.as_bytes()).to_hex().to_string()
}

fn real_sha256(seed: &str) -> String {
    let digest = Sha256::digest(seed.as_bytes());
    let mut hex = String::with_capacity(64);
    for b in digest {
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}

fn sample_valid_bundle() -> StoryBibleV2Bundle {
    let character = CharacterBibleSpecV2 {
        core: CharacterBibleEntry {
            id: "Actor_001".to_string(),
            name: "Dr. Maren Vance".to_string(),
            depicts_living_natural_person: true,
            typed_as_owl_thing_or_artifact: false,
            qecp_ed25519_verified: true,
            qecp_ml_dsa_87_verified: true,
            consent_revoked: false,
            consent_scope_project_did: Some("did:q42:story:cotter-creek".to_string()),
            skl2_rig_uri: Some("bible/characters/Actor_001/rig.10d".to_string()),
            qecp_consent_seed_hex: None,
            qecp_consent_file: Some("bible/consent/Actor_001.qecp".to_string()),
        },
        role_id: "role:HydrologistGuide".to_string(),
        capabilities: vec![
            "cap:BipedalLocomotion".to_string(),
            "cap:VisemeSpeech52".to_string(),
            "cap:PrecisionGrasp".to_string(),
        ],
        ssm1_morphology_uri: Some("bible/characters/Actor_001/body.ssm1.10d".to_string()),
        mrp1_facs52_uri: Some("bible/characters/Actor_001/face.mrp1.10d".to_string()),
        turnaround_sheet: CharacterTurnaroundSheet {
            front_path: "bible/characters/Actor_001/turn_front.exr".to_string(),
            front_blake3: real_blake3("Actor_001:turn_front.exr"),
            side_path: "bible/characters/Actor_001/turn_side.exr".to_string(),
            side_blake3: real_blake3("Actor_001:turn_side.exr"),
            three_quarter_path: "bible/characters/Actor_001/turn_3q.exr".to_string(),
            three_quarter_blake3: real_blake3("Actor_001:turn_3q.exr"),
            back_path: "bible/characters/Actor_001/turn_back.exr".to_string(),
            back_blake3: real_blake3("Actor_001:turn_back.exr"),
            expression_sheet_path: Some(
                "bible/characters/Actor_001/facs_sheet.exr".to_string(),
            ),
            expression_sheet_blake3: Some(real_blake3("Actor_001:facs_sheet.exr")),
            calibration_focal_mm: 50.0,
        },
        model_pins: vec![
            P64ModelPin {
                model_id: "dinov3_actor_001".to_string(),
                artifact_path: "bible/characters/Actor_001/dinov3.p64".to_string(),
                kind: P64PinKind::EmbeddingDinov3,
                sha256_hex: real_sha256("dinov3_actor_001_weights_v1"),
                adapter_weight: 1.0,
            },
            P64ModelPin {
                model_id: "lora_actor_001".to_string(),
                artifact_path: "bible/characters/Actor_001/identity_lora.safetensors"
                    .to_string(),
                kind: P64PinKind::CharacterLora,
                sha256_hex: real_sha256("lora_actor_001_weights_v1"),
                adapter_weight: 0.85,
            },
        ],
        laban_effort: LabanEffortProfile {
            weight: 0.2,
            time: -0.35,
            space: 0.65,
            flow: -0.15,
            stride_cadence_hz: 1.8,
            proxemic_radius_m: 1.25,
            gesture_amplitude: 0.8,
        },
        vocal_timbre: VocalTimbreProfile {
            profile_id: "voice_actor_001".to_string(),
            fundamental_hz: 192.0,
            formant_shift_semitones: 0.0,
            breathiness: 0.18,
            speaking_rate_wpm: 132,
            is_synthetic_vocal_tract: false,
            qac_reference_uri: Some("bible/characters/Actor_001/voice_ref.qac".to_string()),
        },
        chromophore_swatches: vec![OklchChromophoreSwatch {
            swatch_id: "skin_ita38".to_string(),
            lightness_l: 0.66,
            chroma_c: 0.09,
            hue_deg: 54.0,
            chromophore_uri: "qualia://emf/chromophore/eumelanin-ita38".to_string(),
        }],
        qecp87_consent_file_ref: Some("bible/consent/Actor_001.qecp".to_string()),
    };

    let style = StyleBibleSpecV2 {
        core: StyleEmfBibleEntry {
            id: "Style_Dusk_ACEScg".to_string(),
            emf_surface_profile_uri: "qualia://emf/riparian-dusk-v4.emf".to_string(),
            key_illuminant_kelvin: 4200,
            uses_legacy_hex_color_truth: false,
            schema134_biophysical_valid: true,
        },
        working_color_space: "ACEScg".to_string(),
        highlight_rolloff: "AgX".to_string(),
        render_modality: RenderModalityV2::ModeBHybrid3dGuidedVideo,
        chromophore_swatches: vec![
            OklchChromophoreSwatch {
                swatch_id: "eucalypt_bark".to_string(),
                lightness_l: 0.52,
                chroma_c: 0.04,
                hue_deg: 82.0,
                chromophore_uri: "qualia://emf/chromophore/eucalyptus-bark-v4".to_string(),
            },
            OklchChromophoreSwatch {
                swatch_id: "creek_slate".to_string(),
                lightness_l: 0.34,
                chroma_c: 0.05,
                hue_deg: 218.0,
                chromophore_uri: "qualia://emf/chromophore/basalt-wet-v4".to_string(),
            },
        ],
        show_lut: CubeLut3dRef {
            lut_id: "AgX_WarmDusk_33".to_string(),
            path: "bible/styles/AgX_WarmDusk_33.cube".to_string(),
            grid_size: 33,
            blake3_hex: real_blake3("AgX_WarmDusk_33.cube"),
        },
        optical_lens_kit: OpticalLensKitSpec {
            kit_id: "PrimeKit_Spherical_T18".to_string(),
            focal_lengths_mm: vec![24.0, 35.0, 50.0, 85.0],
            t_stop: 1.8,
            anamorphic_squeeze: 1.0,
            sensor_width_mm: 36.0,
            sensor_height_mm: 24.0,
            shutter_angle_deg: 180.0,
        },
        sonic_direction: SonicDirectionQacSpec {
            reverb_rt60_s: 0.85,
            noise_floor_dbfs: -64.0,
            motif_bpm: 78.0,
            target_lufs: -23.0,
            musical_key: Some("D minor".to_string()),
            earcon_palette_uri: Some("bible/styles/earcons.qac".to_string()),
        },
    };

    let location = LocationChronotopeSpecV2 {
        core: LocationChronotopeEntry {
            id: "Loc_CotterCreek_Pad".to_string(),
            name: "Cotter Creek Reserve Pad".to_string(),
            latitude_deg: -35.3248,
            longitude_deg: 148.9401,
            room_tone_qac_uri: "bible/locations/cotter_creek_ambience.qac".to_string(),
        },
        altitude_m: 486.5,
        solar_azimuth_deg: 262.4,
        solar_elevation_deg: 6.5,
        season_biome_iri: "urn:qualia:biome:temperate-riparian-autumn".to_string(),
        acoustic_ir_path: "bible/locations/cotter_creek_valley_ir.qac".to_string(),
        stage_10d_ref: "bible/locations/cotter_creek_pad.10d".to_string(),
        blocking_anchors: vec![
            "anchor::Table_02".to_string(),
            "anchor::WeirOverlook".to_string(),
        ],
    };

    let ledger = ContinuityStateLedger {
        snapshots: vec![
            SceneContinuitySnapshot {
                scene_index: 1,
                scene_id: "Scene_01_Arrival".to_string(),
                location_id: "Loc_CotterCreek_Pad".to_string(),
                time_jump_reset: false,
                lighting: SceneLightingClock {
                    time_of_day_minutes: 1020.0,
                    solar_elevation_deg: 8.0,
                    weather_iri: "atmo:LightRainDusk".to_string(),
                },
                props: vec![PropOwnershipState {
                    prop_id: "Prop_ThermalProbe".to_string(),
                    holder_or_location_id: "Actor_001".to_string(),
                    present: true,
                    transferred_from: None,
                }],
                wardrobe_states: vec![WardrobeSurfaceState {
                    character_id: "Actor_001".to_string(),
                    wardrobe_id: "wardrobe:FieldRaincoat".to_string(),
                    wetness: 0.25,
                    damage: 0.05,
                    explicit_wardrobe_change: false,
                }],
            },
            SceneContinuitySnapshot {
                scene_index: 2,
                scene_id: "Scene_02_Measurement".to_string(),
                location_id: "Loc_CotterCreek_Pad".to_string(),
                time_jump_reset: false,
                lighting: SceneLightingClock {
                    time_of_day_minutes: 1035.0,
                    solar_elevation_deg: 5.5,
                    weather_iri: "atmo:LightRainDusk".to_string(),
                },
                props: vec![PropOwnershipState {
                    prop_id: "Prop_ThermalProbe".to_string(),
                    holder_or_location_id: "anchor::Table_02".to_string(),
                    present: true,
                    transferred_from: Some("Actor_001".to_string()),
                }],
                wardrobe_states: vec![WardrobeSurfaceState {
                    character_id: "Actor_001".to_string(),
                    wardrobe_id: "wardrobe:FieldRaincoat".to_string(),
                    wetness: 0.45,
                    damage: 0.10,
                    explicit_wardrobe_change: false,
                }],
            },
        ],
    };

    StoryBibleV2Bundle {
        project_iri: "urn:qualia:story:project:cotter-creek".to_string(),
        characters: vec![character],
        styles: vec![style],
        locations: vec![location],
        continuity_ledger: ledger,
    }
}

#[test]
fn valid_story_bible_v2_serializes_validates_and_emits_deterministic_n3() {
    let bundle = sample_valid_bundle();

    // Round-trip JSON serialization.
    let json_str = serde_json::to_string_pretty(&bundle).expect("serialize StoryBibleV2Bundle");
    let parsed: StoryBibleV2Bundle =
        serde_json::from_str(&json_str).expect("deserialize StoryBibleV2Bundle");

    let report_a = validate_and_emit_bible_v2_n3(&bundle).expect("valid bundle passes");
    let report_b = validate_and_emit_bible_v2_n3(&parsed).expect("round-trip bundle passes");

    assert_eq!(report_a.blake3_digest_hex, report_b.blake3_digest_hex);
    assert_eq!(report_a.triple_count, report_b.triple_count);
    assert!(report_a.triple_count >= 35);
    assert!(report_a.n3_document.contains("bio:NaturalPerson"));
    assert!(report_a.n3_document.contains("story:showLutGridSize \"33\"^^xsd:integer"));
    assert!(report_a.n3_document.contains("qac:targetLufs \"-23.00\"^^xsd:float"));
    assert!(report_a.n3_document.contains("story:hasContinuitySnapshot"));
}

#[test]
fn continuity_ledger_detects_prop_teleportation_vanishing_and_clock_regression() {
    let mut bundle = sample_valid_bundle();

    // Break 1: Prop teleports to Table_02 without `transferred_from`.
    bundle.continuity_ledger.snapshots[1].props[0].transferred_from = None;
    // Break 2: Wardrobe damage spontaneously heals without reset or wardrobe change.
    bundle.continuity_ledger.snapshots[1].wardrobe_states[0].damage = 0.0;
    // Break 3: Lighting clock goes backwards without `time_jump_reset`.
    bundle.continuity_ledger.snapshots[1].lighting.time_of_day_minutes = 990.0;

    let err = validate_and_emit_bible_v2_n3(&bundle)
        .expect_err("continuity contradictions must fail closed");
    let scopes: Vec<&str> = err.iter().map(|i| i.scope.as_str()).collect();
    assert!(
        scopes
            .iter()
            .any(|s| s.contains("PropTeleportedWithoutTransfer")),
        "expected PropTeleportedWithoutTransfer, got {scopes:?}"
    );
    assert!(
        scopes
            .iter()
            .any(|s| s.contains("WardrobeDamageRegressedWithoutReset")),
        "expected WardrobeDamageRegressedWithoutReset, got {scopes:?}"
    );
    assert!(
        scopes
            .iter()
            .any(|s| s.contains("LightingClockRegressedWithoutReset")),
        "expected LightingClockRegressedWithoutReset, got {scopes:?}"
    );

    // Break 4: Prop vanishes completely in Scene 2 without `time_jump_reset`.
    let mut missing_bundle = sample_valid_bundle();
    missing_bundle.continuity_ledger.snapshots[1].props.clear();
    let err_missing = validate_and_emit_bible_v2_n3(&missing_bundle)
        .expect_err("vanished prop must fail closed");
    assert!(err_missing
        .iter()
        .any(|i| i.scope.contains("PropVanishedWithoutReset")));
}

#[test]
fn placeholder_sha256_and_invalid_lut_grid_are_rejected_fail_closed() {
    let placeholders = [
        "0000000000000000000000000000000000000000000000000000000000000000",
        "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
        "deadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeef",
        "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        "deadbeef00000000000000000000000000000000000000000000000000000000",
        "not-a-valid-hex-hash",
    ];

    for bad in placeholders {
        let mut bundle = sample_valid_bundle();
        bundle.characters[0].model_pins[0].sha256_hex = bad.to_string();
        let err = validate_and_emit_bible_v2_n3(&bundle)
            .expect_err("placeholder SHA-256 must fail closed");
        assert!(
            err.iter().any(|i| i.scope == "P64ModelPin"),
            "expected P64ModelPin rejection for `{bad}`, got {err:?}"
        );
    }

    // Also verify invalid LUT grid size (e.g. 32 instead of 17/33/65) fails closed.
    let mut bad_lut = sample_valid_bundle();
    bad_lut.styles[0].show_lut.grid_size = 32;
    let err = validate_and_emit_bible_v2_n3(&bad_lut)
        .expect_err("non-canonical LUT grid size must fail closed");
    assert!(err.iter().any(|i| i.scope == "CubeLut3dRef"));
}

#[test]
fn living_natural_person_without_qecp87_consent_fails_closed() {
    let mut bundle = sample_valid_bundle();
    bundle.characters[0].qecp87_consent_file_ref = None;
    bundle.characters[0].core.qecp_consent_file = None;
    let err = validate_and_emit_bible_v2_n3(&bundle)
        .expect_err("living natural person without QECP-87 consent must fail closed");
    assert!(err
        .iter()
        .any(|i| i.scope == "CharacterBibleSpecV2" && i.message.contains("QECP-87")));
}
