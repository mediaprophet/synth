// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
// Preserves moral and material interests of the author (UDHR Art. 27(2), ICESCR Art. 15(1)(c)).
// Human-rights, human-dignity, human-agency, and Permissive Commons vocabulary exclusively.

use super::*;

const PBR_WGSL_FIXTURE: &str = r#"
struct PbrUniforms { base_color: vec4<f32>, roughness: f32, metallic: f32, coat_weight: f32, coat_ior: f32, moisture: f32, _p0: f32, _p1: f32, _p2: f32 };
@group(0) @binding(0) var<uniform> mat: PbrUniforms;
@group(0) @binding(1) var<storage, read> lights: array<vec4<f32>>;
fn distribution_ggx(ndh: f32, rough: f32) -> f32 {
    let a = rough * rough; let a2 = a * a; let denom = (ndh * ndh) * (a2 - 1.0) + 1.0;
    return a2 / max(3.14159265 * denom * denom, 0.0001);
}
fn geometry_schlick_ggx(ndv: f32, rough: f32) -> f32 {
    let r = rough + 1.0; let k = (r * r) * 0.125; return ndv / max(ndv * (1.0 - k) + k, 0.0001);
}
fn fresnel_schlick(ct: f32, f0: vec3<f32>) -> vec3<f32> {
    let t = clamp(1.0 - ct, 0.0, 1.0); let t2 = t * t; return f0 + (vec3<f32>(1.0) - f0) * (t2 * t2 * t);
}
fn eval_openpbr(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>) -> vec3<f32> {
    let h = normalize(v + l); let ndl = max(dot(n, l), 0.0); let ndv = max(dot(n, v), 0.0001);
    let ndh = max(dot(n, h), 0.0); let wet_dark = mix(1.0, 0.48, mat.moisture);
    let rough_eff = mix(mat.roughness, 0.06, mat.moisture);
    let f0d = vec3<f32>(pow((mat.coat_ior - 1.0) / (mat.coat_ior + 1.0), 2.0));
    let f0 = mix(f0d, mat.base_color.xyz, mat.metallic);
    let d = distribution_ggx(ndh, rough_eff); let g = geometry_schlick_ggx(ndv, rough_eff) * geometry_schlick_ggx(ndl, rough_eff);
    let f = fresnel_schlick(max(dot(h, v), 0.0), f0); let spec = (d * g * f) / max(4.0 * ndv * ndl, 0.0001);
    let diff = (vec3<f32>(1.0) - f) * (1.0 - mat.metallic) * mat.base_color.xyz * wet_dark * 0.31830989;
    let coat_d = distribution_ggx(ndh, 0.04); let coat_g = geometry_schlick_ggx(ndv, 0.04) * geometry_schlick_ggx(ndl, 0.04);
    let coat_f = fresnel_schlick(max(dot(h, v), 0.0), f0d) * mat.coat_weight;
    let coat_spec = (coat_d * coat_g * coat_f) / max(4.0 * ndv * ndl, 0.0001);
    return ((diff + spec) * (vec3<f32>(1.0) - coat_f) + coat_spec) * ndl;
}
@fragment
fn fs_main(@location(0) n: vec3<f32>, @location(1) v: vec3<f32>) -> @location(0) vec4<f32> {
    let l = normalize(lights[0].xyz); return vec4<f32>(eval_openpbr(normalize(n), normalize(v), l), 1.0);
}
"#;

#[test]
fn cascaded_decode_isolates_repair_and_fails_closed() {
    let draft = "@node sky frame=WorldSpace unit=W.sr-1.m-2.nm-1 steps=16 loop_max=31 depth_read=false conserve=true\n\
@node mist frame=world unit=spectral_radiance steps=48 loop_max=512\n\
@set rock rough=0.35 moisture=0.82 coat_ior=1.52\n";
    let res = decode_q42_cascaded(draft);
    assert!(!res.full_graph_redecoded);
    assert_eq!(res.untouched_subgraphs, vec!["sky", "rock"]);
    assert_eq!(res.repaired_subgraphs.len(), 1);
    assert!(res.repaired_subgraphs[0].1.contains(&BridgeRepairAction::ClampedLoopBound { from: 512, to: HARD_MAX_LOOP_BOUND }));
    assert!(res.rejected_subgraphs.is_empty());
    assert!(res.nquins.iter().all(|q| q.verify_ecc_parity()));
    assert!(!decode_q42_cascaded("@set rock coat_ior=0.5").rejected_subgraphs.is_empty());
    assert!(!decode_q42_cascaded("@set rock albedo=1.5").rejected_subgraphs.is_empty());
    assert!(!decode_q42_cascaded("@set rock temp=-1.0").rejected_subgraphs.is_empty());
    assert!(!decode_q42_cascaded("@set fluid dt=0.0 visc=-0.1 density=0.0").rejected_subgraphs.is_empty());
    assert!(!decode_q42_cascaded("@set rock").rejected_subgraphs.is_empty());
    assert!(!decode_q42_cascaded("@bind b src_frame=Mars dst_frame=WorldSpace bad=1 transform=").rejected_subgraphs.is_empty());
    assert!(!decode_q42_cascaded("@node n bad_key=1").rejected_subgraphs.is_empty());
    assert!(!decode_q42_cascaded("@nquin e1 p1 o1 clock=oops foo=bar").rejected_subgraphs.is_empty());
    assert!(decode_q42_cascaded("@nquin e1 0X10 0X20 ctx=0X01 clock=5").rejected_subgraphs.is_empty());
    assert!(!decode_q42_cascaded("@nquin e1 0XZZ 0X20").rejected_subgraphs.is_empty());
    assert!(!decode_q42_cascaded("@nquin e1 0x+10 0X20").rejected_subgraphs.is_empty());
    assert!(!decode_q42_cascaded("@nquin e1 p1 o1 parity=0XDEAD").rejected_subgraphs.is_empty());
}

#[test]
fn round3_duplicate_node_bind_keys_and_intraturn_energy_conflict_fail_closed() {
    for bad in [
        "@node n frame=WorldSpace frame=Mars loop_max=16 depth_read=false conserve=true",
        "@node n unit=W.m-2 unit=bogus_unit loop_max=16 depth_read=false conserve=true",
        "@node n energy_ratio=99.0 energy_ratio=0.5 loop_max=16 depth_read=false conserve=true",
        "@node n depth_read=true depth_read=false loop_max=16 conserve=true",
        "@node n conserve=false conserve=true loop_max=16 depth_read=false",
        "@node n loop_max=0 loop_max=16 depth_read=false conserve=true",
        "@bind b src=a dst=c src_frame=WorldSpace src_frame=ViewSpace",
        "@bind b src=a dst=c frame=WorldSpace src_frame=WorldSpace",
        "@set empty_target",
    ] {
        assert!(!decode_q42_cascaded(bad).rejected_subgraphs.is_empty(), "expected reject: {bad}");
    }
    let mut mem = SynthWorkingMemory::new();
    let conflict_er = "\
@node er_dup frame=WorldSpace unit=W.m-2 loop_max=31 depth_read=false conserve=true energy_ratio=0.5
@node er_dup frame=WorldSpace unit=W.m-2 loop_max=31 depth_read=false conserve=true energy_ratio=0.8
";
    assert!(mem.apply_turn_draft(1, conflict_er).is_err());
    let signed_zero_er = format!(
        "@nquin r {P_SYNTH_ENERGY:#x} {:#x}\n@nquin r {P_SYNTH_ENERGY:#x} {:#x}\n",
        pack_f32(0.0f32),
        pack_f32(-0.0f32)
    );
    assert!(mem.apply_turn_draft(1, &signed_zero_er).is_err());
}

#[test]
fn working_memory_guards_and_honest_full_pbr_compression() {
    let mut mem = SynthWorkingMemory::new();
    mem.apply_turn_draft(1, "@node river frame=WorldSpace unit=m.s-1 loop_max=31 depth_read=false conserve=true energy_ratio=0.95").unwrap();
    assert!(mem.apply_turn_draft(2, "@node river frame=ViewSpace unit=m.s-1 loop_max=31 depth_read=false conserve=true").is_err());
    assert!(mem.apply_turn_draft(2, "@node d frame=WorldSpace unit=m.s-1 loop_max=31 depth_read=false conserve=true\n@node d frame=ViewSpace unit=m.s-1 loop_max=31 depth_read=false conserve=true").is_err());
    assert!(mem.apply_turn_draft(2, &format!("@nquin r {P_SYNTH_ENERGY:#x} {:#x}", pack_f32(0.5) | (1u64 << 40))).is_err());
    for bad_er in [2.0f32, f32::NAN, -0.5f32] {
        assert!(mem.apply_turn_draft(2, &format!("@nquin r {P_SYNTH_ENERGY:#x} {:#x}", pack_f32(bad_er))).is_err(), "accepted {bad_er}");
    }
    let full_pbr_mut = "@node rock_pbr target=rock.wgsl frame=WorldSpace unit=W.sr-1.m-2.nm-1 steps=16 loop_max=31 depth_read=false conserve=true\n\
@set rock_pbr rough=0.22 metal=0.04 coat=0.6 coat_ior=1.52 moisture=0.82";
    let (full_r, delta_r) = (
        token_compression_ratio(PBR_WGSL_FIXTURE, full_pbr_mut),
        token_compression_ratio(PBR_WGSL_FIXTURE, "@set rock rough=0.22 metal=0.04 coat=0.6 coat_ior=1.52 moisture=0.82"),
    );
    eprintln!(
        "synth PBR full={full_r:.2}x delta={delta_r:.2}x (raw_tok={} full_tok={} delta_tok={})",
        estimate_token_count(PBR_WGSL_FIXTURE),
        estimate_token_count(full_pbr_mut),
        estimate_token_count("@set rock rough=0.22 metal=0.04 coat=0.6 coat_ior=1.52 moisture=0.82")
    );
    assert!(full_r >= 10.0 && delta_r >= 10.0, "full={full_r:.2}x delta={delta_r:.2}x");
}

#[test]
fn followup_duplicate_nquin_modifiers_and_empty_or_duplicate_set_keys_fail_closed() {
    let valid_parity = seal_nquin(q_hash("e1"), q_hash("p1"), q_hash("o1"), C_SYNTH_MUTATION, 0).parity;
    let dup_parity = format!("@nquin e1 p1 o1 parity=0xDEAD parity={valid_parity:#x}");
    let dup_parity_same = format!("@nquin e1 p1 o1 parity={valid_parity:#x} parity={valid_parity:#x}");
    for bad in [
        "@nquin e1 p1 o1 ctx=0x01 ctx=0x02",
        "@nquin e1 p1 o1 ctx=c1 ctx=c1",
        "@nquin e1 p1 o1 meta=1 meta=2",
        "@nquin e1 p1 o1 clock=1 clock=2",
        "@nquin e1 p1 o1 meta=1 clock=2",
        "@nquin e1 p1 o1 clock=1 meta=2",
        dup_parity.as_str(),
        dup_parity_same.as_str(),
        "@set rock =0.5",
        "@set rock roughness=0.3 =0.5",
        "@set rock roughness=0.3 roughness=0.8",
        "@set rock roughness=0.3 roughness=0.3",
        "@set rock roughness=9.9 roughness=0.3",
    ] {
        let out = decode_q42_cascaded(bad);
        assert!(
            !out.rejected_subgraphs.is_empty() && out.nquins.is_empty(),
            "expected fail-closed reject for: {bad}"
        );
    }
    assert!(decode_q42_cascaded("@set rock roughness=0.3\n@set rock metal=0.4").rejected_subgraphs.is_empty());
}
