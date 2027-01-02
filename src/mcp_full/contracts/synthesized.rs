// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Deterministic synthesis of explicit typed output contract descriptors and encoder recipes
//! from `AgenticMorphismSpec` ontological metadata for morphisms not hand-listed in `table_part1..3`.

use crate::production::assets::ontology::AgenticMorphismSpec;
use serde_json::{json, Value};

fn encoder_for_kind(handle_type: &str, field_expr: &str) -> Value {
    match handle_type {
        "mesh_handle" => json!({
            "operation": "hypermedia.manifold.compile_10d",
            "arguments": { "mesh": field_expr }
        }),
        "rgba_handle" => json!({
            "operation": "hypermedia.radiance.encode_rgba_png",
            "arguments": { "image": field_expr }
        }),
        "rgb_handle" => json!({
            "operation": "hypermedia.radiance.encode_rgb_png",
            "arguments": { "image": field_expr }
        }),
        "locus_handle" => json!({
            "operation": "hypermedia.locus.project_svg",
            "arguments": { "profile": field_expr }
        }),
        "audio_handle" => json!({
            "operation": "hypermedia.acoustics.encode_wav",
            "arguments": { "audio": field_expr }
        }),
        "q42_source" => json!({
            "mcp_tool": "synth_compile_q42",
            "arguments": { "source": field_expr }
        }),
        _ => Value::Null,
    }
}

fn split_top_level_fields(inner: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (idx, b) in inner.bytes().enumerate() {
        match b {
            b'{' | b'<' | b'[' | b'(' => depth += 1,
            b'}' | b'>' | b']' | b')' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                let piece = inner[start..idx].trim();
                if !piece.is_empty() {
                    out.push(piece);
                }
                start = idx + 1;
            }
            _ => {}
        }
    }
    let tail = inner[start..].trim();
    if !tail.is_empty() {
        out.push(tail);
    }
    out
}

fn classify_named_record_field(raw: &str) -> (String, &'static str, &'static str, bool) {
    let (name_part, type_hint) = raw
        .split_once(':')
        .map_or((raw.trim(), ""), |(k, v)| (k.trim(), v.trim()));
    let optional = name_part.ends_with('?');
    let name = name_part.trim_end_matches('?').trim().to_string();
    let lower = name.to_ascii_lowercase();
    let hint_lower = type_hint.to_ascii_lowercase();

    if hint_lower.contains("radiancelatticergba")
        || lower.ends_with("_rgba")
        || lower == "image"
        || lower == "heightfield_image"
    {
        return (name, "rgba_handle", "rgba8", optional);
    }
    if lower == "mesh" || hint_lower.contains("manifold3d") {
        return (name, "mesh_handle", "manifold_3d", optional);
    }
    if lower == "audio" || hint_lower.contains("pressurewave") {
        return (name, "audio_handle", "pcm_f32", optional);
    }
    if lower == "profile" || lower == "profile_2d" || hint_lower.contains("locus2d") {
        return (name, "locus_handle", "locus_2d", optional);
    }
    if lower == "heightfield" || hint_lower.contains("heightfield") {
        return (name, "typed_handle", "field_lattice", optional);
    }
    if lower == "png" || lower.ends_with("_png") {
        return (name, "encoded_resource", "png", optional);
    }
    if lower == "svg" || lower.ends_with("_svg") || lower.ends_with("_svg_resource") {
        return (name, "encoded_resource", "svg", optional);
    }
    if lower == "container_10d" || lower.ends_with("_10d") {
        return (name, "encoded_resource", "10d", optional);
    }
    if lower.starts_with("emf_") && lower.ends_with("_handle") {
        return (name, "encoded_resource", "emf", optional);
    }
    if lower.starts_with("qac_") && lower.ends_with("_handle") {
        return (name, "encoded_resource", "qac", optional);
    }
    if lower.ends_with("_m64") {
        return (name, "encoded_resource", "m64", optional);
    }
    if lower.ends_with("_json") {
        return (name, "encoded_resource", "json", optional);
    }
    if let Some(stem) = lower.strip_suffix("_resource") {
        let kind = match stem {
            "wkb" => "wkb",
            "kml" => "kml",
            "ifc" => "ifc",
            "abaqus_inp" => "inp",
            "wav" => "wav",
            "docx" => "docx",
            "otio" => "otio",
            "mkv" => "mkv",
            "prores" => "mov",
            "packet" => "bin",
            "materialx" => "mtlx",
            "psd" => "psd",
            "icc" => "icc",
            "cube_lut" => "cube",
            "font" => "ttf",
            _ => "bin",
        };
        return (name, "encoded_resource", kind, optional);
    }
    (name, "scalar", "value", optional)
}

fn wave15_contract(op: &AgenticMorphismSpec) -> (&'static str, Value, Value) {
    let id = op.id;
    let (handle_type, handle_kind, encoder) = if id.ends_with("_png") {
        ("encoded_resource", "png", Value::Null)
    } else if id.ends_with("_ktx2_dfd") {
        ("encoded_resource", "ktx2", Value::Null)
    } else if id.ends_with("_openexr_half") {
        ("encoded_resource", "exr", Value::Null)
    } else if id.ends_with("_tiff_rgba") {
        ("encoded_resource", "tiff", Value::Null)
    } else if id.ends_with("_svg") {
        ("encoded_resource", "svg", Value::Null)
    } else if id.ends_with("_wkb_point") {
        ("encoded_resource", "wkb", Value::Null)
    } else if id.ends_with("_epub3_nav_xhtml") {
        ("encoded_resource", "xhtml", Value::Null)
    } else if id.ends_with("_wcts_cborld") {
        ("encoded_resource", "cborld", Value::Null)
    } else if id.ends_with("_stl_binary") {
        ("encoded_resource", "stl", Value::Null)
    } else if id.ends_with("_wavefront_obj") {
        ("encoded_resource", "obj", Value::Null)
    } else if id.ends_with("_bvh_mocap") {
        ("encoded_resource", "bvh", Value::Null)
    } else if id.ends_with("_otio_timeline") {
        ("encoded_resource", "otio", Value::Null)
    } else if id.ends_with("_cmx3600_edl") {
        ("encoded_resource", "edl", Value::Null)
    } else if id.ends_with("_hls_abr_playlist") {
        ("encoded_resource", "m3u8", Value::Null)
    } else if id.ends_with("_webvtt_cue") {
        ("encoded_resource", "vtt", Value::Null)
    } else if id.ends_with("_wav_pcm16") || id.ends_with("_wav_float32") {
        ("encoded_resource", "wav", Value::Null)
    } else if id.ends_with("_flac_lossless") {
        ("encoded_resource", "flac", Value::Null)
    } else if id.contains("seal_q42emf64") {
        ("encoded_resource", "emf", Value::Null)
    } else if id.ends_with("emit_openqasm3") {
        ("encoded_resource", "qasm", Value::Null)
    } else if id.ends_with("emit_gdsii_stream") {
        ("encoded_resource", "gds", Value::Null)
    } else if id.ends_with("emit_iec_st_pid") {
        ("encoded_resource", "st", Value::Null)
    } else if id.ends_with("emit_rdfc10_nquad") {
        ("encoded_resource", "nq", Value::Null)
    } else if op.category == "radiance" {
        (
            "rgba_handle",
            "rgba8",
            encoder_for_kind("rgba_handle", "$result.result_handle"),
        )
    } else if op.category == "locus" {
        (
            "locus_handle",
            "locus_2d",
            encoder_for_kind("locus_handle", "$result.result_handle"),
        )
    } else if op.category == "manifold" {
        (
            "mesh_handle",
            "manifold_3d",
            encoder_for_kind("mesh_handle", "$result.result_handle"),
        )
    } else if op.category == "acoustics" && !id.contains(".compute_") && !id.contains(".measure_") {
        (
            "audio_handle",
            "pcm_f32",
            encoder_for_kind("audio_handle", "$result.result_handle"),
        )
    } else {
        ("encoded_resource", "cborld", Value::Null)
    };

    (
        "record",
        json!([
            { "field": "result_handle", "type": handle_type, "kind": handle_kind },
            { "field": "receipt_sha256", "type": "scalar", "kind": "sha256_hex" }
        ]),
        encoder,
    )
}

pub(super) fn synthesize_expansion_record_fields(op: &AgenticMorphismSpec) -> (Value, Value) {
    let cod = op.codomain.to_ascii_lowercase();
    let mut fields = Vec::new();
    let mut encoder = Value::Null;

    if cod.contains(".10d") || cod.contains("10d") || cod.contains("3d mesh handle") || cod.contains("mesh handle") {
        if cod.contains("mesh handle") {
            fields.push(json!({"field": "mesh", "type": "mesh_handle", "kind": "manifold_3d"}));
            encoder = encoder_for_kind("mesh_handle", "$result.mesh");
        } else {
            fields.push(json!({"field": "asset_10d", "type": "encoded_resource", "kind": "10d"}));
        }
    }
    if cod.contains("svg") {
        fields.push(json!({"field": "svg", "type": "encoded_resource", "kind": "svg"}));
    }
    if cod.contains("radiancelattice") || cod.contains("rgba") || cod.contains("image") {
        fields.push(json!({"field": "image", "type": "rgba_handle", "kind": "rgba8"}));
        if encoder.is_null() {
            encoder = encoder_for_kind("rgba_handle", "$result.image");
        }
    }
    if cod.contains("q42qac01") || cod.contains("qac") {
        fields.push(json!({"field": "qac", "type": "encoded_resource", "kind": "qac"}));
    } else if op.category == "acoustics" {
        fields.push(json!({"field": "audio", "type": "audio_handle", "kind": "pcm_f32"}));
        if encoder.is_null() {
            encoder = encoder_for_kind("audio_handle", "$result.audio");
        }
    }
    if cod.contains("q42emf64") || cod.contains(".emf") {
        fields.push(json!({"field": "emf", "type": "encoded_resource", "kind": "emf"}));
    }
    if cod.contains(".m64") || cod.contains("m64") {
        fields.push(json!({"field": "m64", "type": "encoded_resource", "kind": "m64"}));
    }
    if cod.contains("gdsii") {
        fields.push(json!({"field": "gdsii", "type": "encoded_resource", "kind": "gds"}));
    }
    if cod.contains("urdf") || cod.contains("iges") {
        fields.push(json!({"field": "interchange", "type": "encoded_resource", "kind": "urdf|iges|3mf"}));
    }
    if cod.contains(".q42") || cod.contains("q42") || cod.contains("cbor-ld") {
        fields.push(json!({"field": "receipt_q42", "type": "encoded_resource", "kind": "q42"}));
    } else if cod.contains("json handle") {
        fields.push(json!({"field": "report_json", "type": "encoded_resource", "kind": "json"}));
    }
    if cod.contains("sha-256") || cod.contains("receipt") || fields.is_empty() {
        fields.push(json!({"field": "receipt_sha256", "type": "scalar", "kind": "sha256_hex"}));
    }
    if encoder.is_null() && matches!(op.category, "q42" | "knowledge" | "governance" | "rights" | "provenance") {
        encoder = encoder_for_kind("q42_source", "$result");
    }
    (Value::Array(fields), encoder)
}

/// Synthesizes an explicit `(output_type, resource_fields, encoder)` contract tuple from
/// ontological `AgenticMorphismSpec` metadata for all morphisms not listed in `table_part1..3`.
pub(super) fn synthesize_contract_shape(
    op: &AgenticMorphismSpec,
) -> (&'static str, Value, Value) {
    let cod = op.codomain.trim();

    if let Some(rest) = cod.strip_prefix("EncodedResource(") {
        let kind = rest.split(')').next().unwrap_or("bin").trim();
        return (
            "encoded_resource",
            json!([{ "field": "$result", "type": "encoded_resource", "kind": kind }]),
            Value::Null,
        );
    }
    if cod.starts_with("Manifold3D") {
        return (
            "mesh_handle",
            json!([{ "field": "$result", "type": "mesh_handle", "kind": "manifold_3d" }]),
            encoder_for_kind("mesh_handle", "$result"),
        );
    }
    if cod.starts_with("Locus2D") {
        return (
            "locus_handle",
            json!([{ "field": "$result", "type": "locus_handle", "kind": "locus_2d" }]),
            encoder_for_kind("locus_handle", "$result"),
        );
    }
    if cod.starts_with("RadianceLatticeRgba8") {
        return (
            "rgba_handle",
            json!([{ "field": "$result", "type": "rgba_handle", "kind": "rgba8" }]),
            encoder_for_kind("rgba_handle", "$result"),
        );
    }
    if cod.starts_with("RadianceLatticeRgb8") {
        return (
            "rgb_handle",
            json!([{ "field": "$result", "type": "rgb_handle", "kind": "rgb8" }]),
            encoder_for_kind("rgb_handle", "$result"),
        );
    }
    if cod.starts_with("PressureWave1D") {
        return (
            "audio_handle",
            json!([{ "field": "$result", "type": "audio_handle", "kind": "pcm_f32" }]),
            encoder_for_kind("audio_handle", "$result"),
        );
    }
    if cod.starts_with("List<") {
        return (
            "list",
            json!([{ "field": "$items", "type": "record_list", "kind": "frame_sample" }]),
            Value::Null,
        );
    }
    if cod.contains("Typed handle + deterministic SHA-256 receipt") {
        return wave15_contract(op);
    }
    if !cod.starts_with('(') {
        if let (Some(open), Some(close)) = (cod.find('{'), cod.rfind('}')) {
            if close > open + 1 {
                let raw_fields = split_top_level_fields(&cod[open + 1..close]);
                let mut fields_json = Vec::with_capacity(raw_fields.len());
                let mut has_encoded = false;
                let mut primary_encoder = Value::Null;
                for rf in raw_fields {
                    let (fname, ftype, fkind, optional) = classify_named_record_field(rf);
                    if ftype == "encoded_resource" {
                        has_encoded = true;
                    } else if primary_encoder.is_null()
                        && matches!(
                            ftype,
                            "mesh_handle" | "rgba_handle" | "audio_handle" | "locus_handle"
                        )
                    {
                        primary_encoder = encoder_for_kind(ftype, &format!("$result.{fname}"));
                    }
                    let mut entry = json!({ "field": fname, "type": ftype, "kind": fkind });
                    if optional {
                        entry["optional"] = Value::Bool(true);
                    }
                    fields_json.push(entry);
                }
                let encoder = if has_encoded { Value::Null } else { primary_encoder };
                return ("record", Value::Array(fields_json), encoder);
            }
        }
    }

    let (fields, encoder) = synthesize_expansion_record_fields(op);
    ("record", fields, encoder)
}
