// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use std::fmt::Write as _;

use super::character_assets::P64ModelPin;
use super::character_spec::CharacterBibleSpecV2;
use super::continuity_ledger::{ContinuityStateLedger, PropOwnershipState};
use super::location_spec::LocationChronotopeSpecV2;
use super::style_spec::{OklchChromophoreSwatch, StyleBibleSpecV2};

pub(super) fn escape_n3_literal(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out
}

pub(super) fn emit_triple(buf: &mut String, count: &mut usize, s: &str, p: &str, o: &str) {
    let _ = writeln!(buf, "{s} {p} {o} .");
    *count += 1;
}

pub(super) fn emit_characters_n3(
    n3: &mut String,
    count: &mut usize,
    proj_iri: &str,
    characters: &[CharacterBibleSpecV2],
) {
    let mut chars_sorted: Vec<&CharacterBibleSpecV2> = characters.iter().collect();
    chars_sorted.sort_by(|a, b| a.core.id.cmp(&b.core.id));

    for ch in chars_sorted {
        let c_iri = format!("<urn:qualia:story:character:{}>", ch.core.id.trim());
        emit_triple(n3, count, proj_iri, "story:hasCharacter", &c_iri);
        emit_triple(n3, count, &c_iri, "a", "story:CharacterSpec");
        if ch.core.depicts_living_natural_person {
            emit_triple(n3, count, &c_iri, "a", "bio:NaturalPerson");
        }
        emit_triple(
            n3,
            count,
            &c_iri,
            "story:characterName",
            &format!("\"{}\"", escape_n3_literal(&ch.core.name)),
        );
        emit_triple(
            n3,
            count,
            &c_iri,
            "story:roleId",
            &format!("\"{}\"", escape_n3_literal(&ch.role_id)),
        );
        if let Some(consent_ref) = ch.effective_consent_file_ref() {
            emit_triple(
                n3,
                count,
                &c_iri,
                "story:qecp87ConsentFile",
                &format!("\"{}\"", escape_n3_literal(consent_ref)),
            );
        }

        // Turnaround sheet digests.
        let ts = &ch.turnaround_sheet;
        for (pred, digest) in [
            ("story:turnaroundFrontBlake3", &ts.front_blake3),
            ("story:turnaroundSideBlake3", &ts.side_blake3),
            (
                "story:turnaroundThreeQuarterBlake3",
                &ts.three_quarter_blake3,
            ),
            ("story:turnaroundBackBlake3", &ts.back_blake3),
        ] {
            emit_triple(
                n3,
                count,
                &c_iri,
                pred,
                &format!("\"{}\"", digest.trim().to_ascii_lowercase()),
            );
        }

        // Laban effort profile.
        let lab = &ch.laban_effort;
        emit_triple(
            n3,
            count,
            &c_iri,
            "story:labanWeight",
            &format!("\"{:.4}\"^^xsd:float", lab.weight),
        );
        emit_triple(
            n3,
            count,
            &c_iri,
            "story:labanTime",
            &format!("\"{:.4}\"^^xsd:float", lab.time),
        );
        emit_triple(
            n3,
            count,
            &c_iri,
            "story:labanSpace",
            &format!("\"{:.4}\"^^xsd:float", lab.space),
        );
        emit_triple(
            n3,
            count,
            &c_iri,
            "story:labanFlow",
            &format!("\"{:.4}\"^^xsd:float", lab.flow),
        );

        // Vocal timbre profile.
        let vt = &ch.vocal_timbre;
        emit_triple(
            n3,
            count,
            &c_iri,
            "qac:vocalFundamentalHz",
            &format!("\"{:.2}\"^^xsd:float", vt.fundamental_hz),
        );
        emit_triple(
            n3,
            count,
            &c_iri,
            "qac:speakingRateWpm",
            &format!("\"{}\"^^xsd:integer", vt.speaking_rate_wpm),
        );

        // Pinned .p64 / LoRA weights (sorted by model_id).
        let mut pins_sorted: Vec<&P64ModelPin> = ch.model_pins.iter().collect();
        pins_sorted.sort_by(|a, b| a.model_id.cmp(&b.model_id));
        for pin in pins_sorted {
            let p_iri = format!(
                "<urn:qualia:story:pin:{}:{}>",
                ch.core.id.trim(),
                pin.model_id.trim()
            );
            emit_triple(n3, count, &c_iri, "story:hasModelPin", &p_iri);
            emit_triple(n3, count, &p_iri, "a", pin.kind.n3_iri());
            emit_triple(
                n3,
                count,
                &p_iri,
                "story:sha256Digest",
                &format!("\"{}\"", pin.sha256_hex.trim().to_ascii_lowercase()),
            );
        }
    }
}

pub(super) fn emit_styles_n3(
    n3: &mut String,
    count: &mut usize,
    proj_iri: &str,
    styles: &[StyleBibleSpecV2],
) {
    let mut styles_sorted: Vec<&StyleBibleSpecV2> = styles.iter().collect();
    styles_sorted.sort_by(|a, b| a.core.id.cmp(&b.core.id));

    for st in styles_sorted {
        let s_iri = format!("<urn:qualia:story:style:{}>", st.core.id.trim());
        emit_triple(n3, count, proj_iri, "story:hasStyleBible", &s_iri);
        emit_triple(n3, count, &s_iri, "a", "story:StyleBibleSpec");
        emit_triple(
            n3,
            count,
            &s_iri,
            "story:renderExecutionMode",
            st.render_modality.n3_iri(),
        );
        emit_triple(
            n3,
            count,
            &s_iri,
            "emf:surfaceProfileUri",
            &format!("<{}>", st.core.emf_surface_profile_uri.trim()),
        );
        emit_triple(
            n3,
            count,
            &s_iri,
            "story:showLutGridSize",
            &format!("\"{}\"^^xsd:integer", st.show_lut.grid_size),
        );
        emit_triple(
            n3,
            count,
            &s_iri,
            "story:showLutBlake3",
            &format!("\"{}\"", st.show_lut.blake3_hex.trim().to_ascii_lowercase()),
        );
        emit_triple(
            n3,
            count,
            &s_iri,
            "story:opticalTStop",
            &format!("\"{:.2}\"^^xsd:float", st.optical_lens_kit.t_stop),
        );
        emit_triple(
            n3,
            count,
            &s_iri,
            "story:opticalAnamorphicSqueeze",
            &format!(
                "\"{:.2}\"^^xsd:float",
                st.optical_lens_kit.anamorphic_squeeze
            ),
        );
        emit_triple(
            n3,
            count,
            &s_iri,
            "qac:targetLufs",
            &format!("\"{:.2}\"^^xsd:float", st.sonic_direction.target_lufs),
        );
        emit_triple(
            n3,
            count,
            &s_iri,
            "qac:reverbRt60Seconds",
            &format!("\"{:.3}\"^^xsd:float", st.sonic_direction.reverb_rt60_s),
        );

        let mut swatches_sorted: Vec<&OklchChromophoreSwatch> =
            st.chromophore_swatches.iter().collect();
        swatches_sorted.sort_by(|a, b| a.swatch_id.cmp(&b.swatch_id));
        for sw in swatches_sorted {
            let sw_iri = format!(
                "<urn:qualia:story:swatch:{}:{}>",
                st.core.id.trim(),
                sw.swatch_id.trim()
            );
            emit_triple(n3, count, &s_iri, "emf:hasChromophoreSwatch", &sw_iri);
            emit_triple(
                n3,
                count,
                &sw_iri,
                "emf:chromophoreUri",
                &format!("<{}>", sw.chromophore_uri.trim()),
            );
            emit_triple(
                n3,
                count,
                &sw_iri,
                "emf:oklchCoords",
                &format!(
                    "\"L={:.4},C={:.4},h={:.2}\"",
                    sw.lightness_l, sw.chroma_c, sw.hue_deg
                ),
            );
        }
    }
}

pub(super) fn emit_locations_and_continuity_n3(
    n3: &mut String,
    count: &mut usize,
    proj_iri: &str,
    locations: &[LocationChronotopeSpecV2],
    continuity_ledger: &ContinuityStateLedger,
) {
    let mut locs_sorted: Vec<&LocationChronotopeSpecV2> = locations.iter().collect();
    locs_sorted.sort_by(|a, b| a.core.id.cmp(&b.core.id));

    for loc in locs_sorted {
        let l_iri = format!("<urn:qualia:story:location:{}>", loc.core.id.trim());
        emit_triple(n3, count, proj_iri, "story:hasLocation", &l_iri);
        emit_triple(
            n3,
            count,
            &l_iri,
            "a",
            "story:LocationChronotopeSpec",
        );
        emit_triple(
            n3,
            count,
            &l_iri,
            "geo:lat",
            &format!("\"{:.6}\"^^xsd:double", loc.core.latitude_deg),
        );
        emit_triple(
            n3,
            count,
            &l_iri,
            "geo:long",
            &format!("\"{:.6}\"^^xsd:double", loc.core.longitude_deg),
        );
        emit_triple(
            n3,
            count,
            &l_iri,
            "geo:alt",
            &format!("\"{:.2}\"^^xsd:double", loc.altitude_m),
        );
        emit_triple(
            n3,
            count,
            &l_iri,
            "story:seasonBiome",
            &format!("<{}>", loc.season_biome_iri.trim()),
        );
        emit_triple(
            n3,
            count,
            &l_iri,
            "story:stage10dRef",
            &format!("\"{}\"", escape_n3_literal(&loc.stage_10d_ref)),
        );
    }

    // Continuity State Ledger snapshots (already validated strictly increasing by scene_index).
    for snap in &continuity_ledger.snapshots {
        let sc_iri = format!("<urn:qualia:story:scene:{}>", snap.scene_id.trim());
        emit_triple(
            n3,
            count,
            proj_iri,
            "story:hasContinuitySnapshot",
            &sc_iri,
        );
        emit_triple(
            n3,
            count,
            &sc_iri,
            "story:sceneIndex",
            &format!("\"{}\"^^xsd:nonNegativeInteger", snap.scene_index),
        );
        emit_triple(
            n3,
            count,
            &sc_iri,
            "story:timeOfDayMinutes",
            &format!("\"{:.2}\"^^xsd:float", snap.lighting.time_of_day_minutes),
        );

        let mut props_sorted: Vec<&PropOwnershipState> = snap.props.iter().collect();
        props_sorted.sort_by(|a, b| a.prop_id.cmp(&b.prop_id));
        for prop in props_sorted {
            let pr_iri = format!(
                "<urn:qualia:story:prop_state:{}:{}>",
                snap.scene_id.trim(),
                prop.prop_id.trim()
            );
            emit_triple(n3, count, &sc_iri, "story:hasPropState", &pr_iri);
            emit_triple(
                n3,
                count,
                &pr_iri,
                "story:holderOrLocation",
                &format!("\"{}\"", escape_n3_literal(&prop.holder_or_location_id)),
            );
        }
    }
}
