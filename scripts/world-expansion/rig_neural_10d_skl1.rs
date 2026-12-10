//! Attach archetype-aware SKL1 skeletons & motor clips onto sealed Holographic .10d v2 assets.
//! Uses QualiaDB `encode_skeletal_section_into` + `attach_skeletal_section_into`.
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0 / Permissive Commons.

use qualia_core_db::container_10d::section::SectionTableError;
use qualia_core_db::container_10d::skeletal_container::{
    attach_skeletal_section_into, read_skeletal_section, SkeletalContainerError,
};
use qualia_core_db::container_10d::skeletal_section::{
    encode_skeletal_section_into, ClipRecord, Counts, SkeletalData,
};
use qualia_core_db::q_hash;
use qualia_core_db::render::compile_10d::decode_10d_mesh;
use qualia_core_db::render::skeletal::{Joint, Key, Motor, SkinWeight, Track};
use std::env;
use std::f64::consts::TAU;
use std::fs;
use std::process::ExitCode;

const KEY_TIMES_9: [f64; 9] = [0.0, 0.15, 0.30, 0.45, 0.60, 0.75, 0.90, 1.05, 1.20];
const DURATION: f64 = 1.20;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("ERR: {e}");
            ExitCode::from(1)
        }
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().collect();
    if args.len() != 4 {
        return Err("usage: rig_neural_10d_skl1 <bird|quadruped|macropod|vehicle|flora> IN.10d OUT.10d".into());
    }
    let archetype = args[1].as_str();
    let input = fs::read(&args[2]).map_err(|e| e.to_string())?;
    let mesh = decode_10d_mesh(&input).map_err(|e| format!("decode_10d_mesh: {e:?}"))?;
    if mesh.positions.is_empty() {
        return Err("empty mesh".into());
    }

    let (payload, clip_names) = match archetype {
        "bird" => build_bird_skl1(&mesh.positions)?,
        "quadruped" => build_quadruped_skl1(&mesh.positions)?,
        "macropod" => build_macropod_skl1(&mesh.positions)?,
        "vehicle" => build_vehicle_skl1(&mesh.positions)?,
        "flora" => build_flora_skl1(&mesh.positions)?,
        _ => return Err(format!("unknown archetype: {archetype}")),
    };

    let mut out = vec![0u8; input.len().saturating_add(payload.len()).saturating_add(65536)];
    let written = attach_with_resize(&input, &payload, &mut out)?;
    let section = read_skeletal_section(&out[..written]).map_err(|e| format!("readback: {e:?}"))?;
    let counts = section.counts();
    if counts.clips != clip_names.len() || counts.vertices != mesh.positions.len() {
        return Err(format!(
            "readback mismatch: clips={}/{} verts={}/{}",
            counts.clips,
            clip_names.len(),
            counts.vertices,
            mesh.positions.len()
        ));
    }
    for (i, name) in clip_names.iter().enumerate() {
        let clip = section.clip(i).ok_or("missing clip")?;
        if clip.id != q_hash(name) {
            return Err(format!("clip {i} hash mismatch for {name}"));
        }
    }
    fs::write(&args[3], &out[..written]).map_err(|e| e.to_string())?;
    println!(
        "{{\"ok\":true,\"archetype\":\"{}\",\"joints\":{},\"vertices\":{},\"clips\":{},\"bytes\":{}}}",
        archetype, counts.joints, counts.vertices, counts.clips, written
    );
    Ok(())
}

fn attach_with_resize(input: &[u8], payload: &[u8], out: &mut Vec<u8>) -> Result<usize, String> {
    match attach_skeletal_section_into(input, payload, out) {
        Ok(n) => Ok(n),
        Err(SkeletalContainerError::Sections(SectionTableError::OutputBufferTooSmall {
            needed,
            ..
        })) => {
            out.resize(needed, 0);
            attach_skeletal_section_into(input, payload, out).map_err(|e| format!("attach: {e:?}"))
        }
        Err(e) => Err(format!("attach: {e:?}")),
    }
}

struct BBox {
    min: [f32; 3],
    max: [f32; 3],
}

impl BBox {
    fn from_positions(pos: &[[f32; 3]]) -> Self {
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for p in pos {
            for i in 0..3 {
                if p[i] < min[i] { min[i] = p[i]; }
                if p[i] > max[i] { max[i] = p[i]; }
            }
        }
        Self { min, max }
    }
    fn norm(&self, p: [f32; 3]) -> [f32; 3] {
        let mut out = [0.5f32; 3];
        for i in 0..3 {
            let span = (self.max[i] - self.min[i]).max(1e-5);
            out[i] = ((p[i] - self.min[i]) / span).clamp(0.0, 1.0);
        }
        out
    }
}

fn rot_x(a: f64) -> Motor {
    let h = a * 0.5;
    Motor::from_rotation_translation([h.cos(), h.sin(), 0.0, 0.0], [0.0, 0.0, 0.0])
}
fn rot_y(a: f64) -> Motor {
    let h = a * 0.5;
    Motor::from_rotation_translation([h.cos(), 0.0, h.sin(), 0.0], [0.0, 0.0, 0.0])
}
fn rot_z(a: f64) -> Motor {
    let h = a * 0.5;
    Motor::from_rotation_translation([h.cos(), 0.0, 0.0, h.sin()], [0.0, 0.0, 0.0])
}
fn root_bob(yaw: f64, dy: f64) -> Motor {
    let h = yaw * 0.5;
    Motor::from_rotation_translation([h.cos(), 0.0, h.sin(), 0.0], [0.0, dy, 0.0])
}

fn encode_rig(
    joints: &[Joint],
    joint_names: &[&str],
    skin: &[SkinWeight],
    clip_names: &[&str],
    motor_fn: impl Fn(usize, usize, f64) -> Motor,
) -> Result<(Vec<u8>, Vec<&'static str>), String> {
    let joint_ids: Vec<u64> = joint_names.iter().map(|n| q_hash(n)).collect();
    let n_keys = KEY_TIMES_9.len();
    let tracks_per = joints.len();
    let mut clips = Vec::with_capacity(clip_names.len());
    let mut tracks = Vec::with_capacity(tracks_per * clip_names.len());
    let mut keys = Vec::with_capacity(tracks_per * clip_names.len() * n_keys);

    for (ci, cname) in clip_names.iter().enumerate() {
        clips.push(ClipRecord {
            id: q_hash(cname),
            duration: DURATION,
            first_track: (ci * tracks_per) as u32,
            track_count: tracks_per as u32,
            looping: true,
        });
        for ji in 0..tracks_per {
            tracks.push(Track {
                joint: ji as u16,
                first_key: keys.len() as u32,
                key_count: n_keys as u16,
            });
            for &t in &KEY_TIMES_9 {
                keys.push(Key {
                    time: t,
                    local: motor_fn(ci, ji, t),
                });
            }
        }
    }

    let counts = Counts {
        joints: joints.len(),
        vertices: skin.len(),
        clips: clips.len(),
        tracks: tracks.len(),
        keys: keys.len(),
    };
    let len = counts.encoded_len().ok_or("counts out of range")?;
    let data = SkeletalData {
        joints,
        joint_ids: &joint_ids,
        skin,
        clips: &clips,
        tracks: &tracks,
        keys: &keys,
    };
    let mut payload = vec![0u8; len];
    let written = encode_skeletal_section_into(&data, &mut payload)
        .map_err(|e| format!("encode SKL1: {e:?}"))?;
    payload.truncate(written);
    Ok((payload, clip_names.iter().map(|s| match *s {
        "active" => "active",
        "rest" => "rest",
        "play" => "play",
        "flight" => "flight",
        "walk" => "walk",
        "bound" => "bound",
        "drive" => "drive",
        "idle" => "idle",
        _ => "sway",
    }).collect()))
}

fn build_bird_skl1(pos: &[[f32; 3]]) -> Result<(Vec<u8>, Vec<&'static str>), String> {
    let id = Motor::identity();
    let joints = [
        Joint { parent: None, rest_local: id, inverse_bind: id },    // 0 root
        Joint { parent: Some(0), rest_local: id, inverse_bind: id }, // 1 torso
        Joint { parent: Some(1), rest_local: id, inverse_bind: id }, // 2 neck
        Joint { parent: Some(2), rest_local: id, inverse_bind: id }, // 3 head
        Joint { parent: Some(1), rest_local: id, inverse_bind: id }, // 4 wing_l
        Joint { parent: Some(1), rest_local: id, inverse_bind: id }, // 5 wing_r
        Joint { parent: Some(1), rest_local: id, inverse_bind: id }, // 6 tail
        Joint { parent: Some(0), rest_local: id, inverse_bind: id }, // 7 leg_l
        Joint { parent: Some(0), rest_local: id, inverse_bind: id }, // 8 leg_r
    ];
    let names = [
        "urn:webizen:bird:joint:root",
        "urn:webizen:bird:joint:torso",
        "urn:webizen:bird:joint:neck",
        "urn:webizen:bird:joint:head",
        "urn:webizen:bird:joint:wing_l",
        "urn:webizen:bird:joint:wing_r",
        "urn:webizen:bird:joint:tail",
        "urn:webizen:bird:joint:leg_l",
        "urn:webizen:bird:joint:leg_r",
    ];
    let bb = BBox::from_positions(pos);
    let skin: Vec<SkinWeight> = pos.iter().map(|&p| {
        let [nx, ny, nz] = bb.norm(p);
        let (a, b, wa, wb) = if ny < 0.24 {
            let leg = if nx >= 0.5 { 7 } else { 8 };
            (leg, 0, 0.85, 0.15)
        } else if ny > 0.68 && nz > 0.45 {
            (3, 2, 0.85, 0.15)
        } else if ny > 0.56 && nz > 0.42 {
            (2, 1, 0.70, 0.30)
        } else if nz < 0.28 {
            (6, 1, 0.85, 0.15)
        } else if (nx - 0.5).abs() > 0.24 {
            let w = if nx >= 0.5 { 4 } else { 5 };
            (w, 1, 0.80, 0.20)
        } else {
            (1, 0, 0.75, 0.25)
        };
        SkinWeight { joints: [a, b, 0, 0], weights: [wa, wb, 0.0, 0.0] }
    }).collect();

    encode_rig(&joints, &names, &skin, &["active", "rest", "play", "flight"], |clip, j, t| {
        let s = (TAU * t / DURATION).sin();
        let c = (TAU * t / DURATION).cos();
        match clip {
            0 => match j { // active: foraging walk, head-bob, tail balance
                0 => root_bob(0.05 * s, 0.012 * s.abs()),
                1 => rot_x(0.06 * s),
                2 => rot_x(0.10 * s),
                3 => rot_y(0.18 * c),
                4 => rot_z(0.06 * s.abs()),
                5 => rot_z(-0.06 * s.abs()),
                6 => rot_x(-0.12 * s),
                7 => rot_x(0.32 * s),
                8 => rot_x(-0.32 * s),
                _ => Motor::identity(),
            },
            1 => match j { // rest: gentle breathing + alert head scan
                1 => rot_x(0.025 * s),
                3 => rot_y(0.22 * s),
                6 => rot_x(-0.04 * s),
                _ => Motor::identity(),
            },
            2 => match j { // play: exuberant flutter-hop & tail-cock (magpie juveniles / fairy-wrens)
                0 => root_bob(0.14 * s, 0.045 * s.abs()),
                1 => rot_x(0.12 * s),
                3 => rot_y(0.28 * c),
                4 => rot_z(0.38 * s.abs()),
                5 => rot_z(-0.38 * s.abs()),
                6 => rot_x(-0.32 - 0.14 * s),
                7 => rot_x(0.28 * s),
                8 => rot_x(-0.28 * s),
                _ => Motor::identity(),
            },
            _ => match j { // flight: rhythmic wingbeat
                0 => root_bob(0.0, 0.03 * c),
                4 => rot_z(0.65 * s),
                5 => rot_z(-0.65 * s),
                6 => rot_x(0.10 * c),
                _ => Motor::identity(),
            },
        }
    })
}

fn build_quadruped_skl1(pos: &[[f32; 3]]) -> Result<(Vec<u8>, Vec<&'static str>), String> {
    let id = Motor::identity();
    let joints = [
        Joint { parent: None, rest_local: id, inverse_bind: id },    // 0 root
        Joint { parent: Some(0), rest_local: id, inverse_bind: id }, // 1 spine
        Joint { parent: Some(1), rest_local: id, inverse_bind: id }, // 2 neck
        Joint { parent: Some(2), rest_local: id, inverse_bind: id }, // 3 head
        Joint { parent: Some(0), rest_local: id, inverse_bind: id }, // 4 tail
        Joint { parent: Some(1), rest_local: id, inverse_bind: id }, // 5 leg_fl
        Joint { parent: Some(1), rest_local: id, inverse_bind: id }, // 6 leg_fr
        Joint { parent: Some(0), rest_local: id, inverse_bind: id }, // 7 leg_bl
        Joint { parent: Some(0), rest_local: id, inverse_bind: id }, // 8 leg_br
    ];
    let names = [
        "urn:webizen:quadruped:joint:root",
        "urn:webizen:quadruped:joint:spine",
        "urn:webizen:quadruped:joint:neck",
        "urn:webizen:quadruped:joint:head",
        "urn:webizen:quadruped:joint:tail",
        "urn:webizen:quadruped:joint:leg_fl",
        "urn:webizen:quadruped:joint:leg_fr",
        "urn:webizen:quadruped:joint:leg_bl",
        "urn:webizen:quadruped:joint:leg_br",
    ];
    let bb = BBox::from_positions(pos);
    let skin: Vec<SkinWeight> = pos.iter().map(|&p| {
        let [nx, ny, nz] = bb.norm(p);
        let (a, b, wa, wb) = if ny < 0.34 {
            let leg = match (nz >= 0.5, nx >= 0.5) {
                (true, true) => 5,
                (true, false) => 6,
                (false, true) => 7,
                (false, false) => 8,
            };
            (leg, 0, 0.82, 0.18)
        } else if nz > 0.74 {
            (3, 2, 0.85, 0.15)
        } else if nz > 0.62 {
            (2, 1, 0.70, 0.30)
        } else if nz < 0.22 {
            (4, 0, 0.88, 0.12)
        } else {
            (1, 0, 0.70, 0.30)
        };
        SkinWeight { joints: [a, b, 0, 0], weights: [wa, wb, 0.0, 0.0] }
    }).collect();

    encode_rig(&joints, &names, &skin, &["active", "rest", "play", "walk"], |clip, j, t| {
        let s = (TAU * t / DURATION).sin();
        let s2 = (TAU * 2.0 * t / DURATION).sin();
        match clip {
            0 => match j { // active: lively trot + happy tail wag
                0 => root_bob(0.04 * s, 0.018 * s.abs()),
                1 => rot_x(0.05 * s),
                3 => rot_y(0.14 * s),
                4 => rot_y(0.32 * s2),
                5 => rot_x(0.34 * s),
                6 => rot_x(-0.34 * s),
                7 => rot_x(-0.34 * s),
                8 => rot_x(0.34 * s),
                _ => Motor::identity(),
            },
            1 => match j { // rest: calm breathing + gentle look + tail sway
                1 => rot_x(0.02 * s),
                3 => rot_y(0.18 * s),
                4 => rot_y(0.14 * s),
                _ => Motor::identity(),
            },
            2 => match j { // play: herding crouch / play-bow + rapid tail wag (Buddy!)
                0 => root_bob(0.06 * s, -0.02 + 0.015 * s.abs()),
                1 => rot_x(0.16 + 0.05 * s),
                3 => rot_x(-0.14),
                4 => rot_y(0.48 * s2),
                5 => rot_x(-0.22 + 0.08 * s),
                6 => rot_x(-0.22 - 0.08 * s),
                _ => Motor::identity(),
            },
            _ => match j { // walk: smooth 4-beat stride
                0 => root_bob(0.02 * s, 0.010 * s.abs()),
                4 => rot_y(0.12 * s),
                5 => rot_x(0.24 * s),
                6 => rot_x(-0.24 * s),
                7 => rot_x(-0.22 * s),
                8 => rot_x(0.22 * s),
                _ => Motor::identity(),
            },
        }
    })
}

fn build_macropod_skl1(pos: &[[f32; 3]]) -> Result<(Vec<u8>, Vec<&'static str>), String> {
    let id = Motor::identity();
    let joints = [
        Joint { parent: None, rest_local: id, inverse_bind: id },    // 0 root
        Joint { parent: Some(0), rest_local: id, inverse_bind: id }, // 1 torso
        Joint { parent: Some(1), rest_local: id, inverse_bind: id }, // 2 head
        Joint { parent: Some(0), rest_local: id, inverse_bind: id }, // 3 tail_base
        Joint { parent: Some(3), rest_local: id, inverse_bind: id }, // 4 tail_tip
        Joint { parent: Some(0), rest_local: id, inverse_bind: id }, // 5 hind_l
        Joint { parent: Some(0), rest_local: id, inverse_bind: id }, // 6 hind_r
        Joint { parent: Some(1), rest_local: id, inverse_bind: id }, // 7 forearms
    ];
    let names = [
        "urn:webizen:macropod:joint:root",
        "urn:webizen:macropod:joint:torso",
        "urn:webizen:macropod:joint:head",
        "urn:webizen:macropod:joint:tail_base",
        "urn:webizen:macropod:joint:tail_tip",
        "urn:webizen:macropod:joint:hind_l",
        "urn:webizen:macropod:joint:hind_r",
        "urn:webizen:macropod:joint:forearms",
    ];
    let bb = BBox::from_positions(pos);
    let skin: Vec<SkinWeight> = pos.iter().map(|&p| {
        let [nx, ny, nz] = bb.norm(p);
        let (a, b, wa, wb) = if nz < 0.28 {
            if nz < 0.14 { (4, 3, 0.85, 0.15) } else { (3, 0, 0.80, 0.20) }
        } else if ny < 0.36 {
            let h = if nx >= 0.5 { 5 } else { 6 };
            (h, 0, 0.85, 0.15)
        } else if ny > 0.74 {
            (2, 1, 0.88, 0.12)
        } else if nz > 0.68 && ny > 0.40 && ny < 0.68 {
            (7, 1, 0.78, 0.22)
        } else {
            (1, 0, 0.72, 0.28)
        };
        SkinWeight { joints: [a, b, 0, 0], weights: [wa, wb, 0.0, 0.0] }
    }).collect();

    encode_rig(&joints, &names, &skin, &["walk", "rest", "active", "bound"], |clip, j, t| {
        let s = (TAU * t / DURATION).sin();
        match clip {
            0 => match j { // walk: pentapedal grazing vault
                0 => root_bob(0.0, 0.02 * s.abs()),
                1 => rot_x(0.18 + 0.08 * s),
                2 => rot_x(0.12 * s),
                3 => rot_x(-0.10 * s),
                5 | 6 => rot_x(0.24 * s),
                7 => rot_x(-0.18 * s),
                _ => Motor::identity(),
            },
            1 => match j { // rest: upright grazing & alert ear-scan
                1 => rot_x(0.03 * s),
                2 => rot_y(0.24 * s),
                _ => Motor::identity(),
            },
            2 => match j { // active: rhythmic kangaroo hop
                0 => root_bob(0.0, 0.075 * s.max(0.0)),
                1 => rot_x(0.10 * s),
                3 => rot_x(-0.18 * s),
                4 => rot_x(-0.14 * s),
                5 | 6 => rot_x(-0.36 * s),
                _ => Motor::identity(),
            },
            _ => match j { // bound: high-speed saltatorial bound
                0 => root_bob(0.0, 0.12 * s.max(0.0)),
                1 => rot_x(0.16 * s),
                3 => rot_x(-0.28 * s),
                4 => rot_x(-0.22 * s),
                5 | 6 => rot_x(-0.52 * s),
                _ => Motor::identity(),
            },
        }
    })
}

fn build_vehicle_skl1(pos: &[[f32; 3]]) -> Result<(Vec<u8>, Vec<&'static str>), String> {
    let id = Motor::identity();
    let joints = [
        Joint { parent: None, rest_local: id, inverse_bind: id },    // 0 chassis
        Joint { parent: Some(0), rest_local: id, inverse_bind: id }, // 1 wheel_fl
        Joint { parent: Some(0), rest_local: id, inverse_bind: id }, // 2 wheel_fr
        Joint { parent: Some(0), rest_local: id, inverse_bind: id }, // 3 wheel_rl
        Joint { parent: Some(0), rest_local: id, inverse_bind: id }, // 4 wheel_rr
        Joint { parent: Some(0), rest_local: id, inverse_bind: id }, // 5 suspension/body
    ];
    let names = [
        "urn:webizen:vehicle:joint:chassis",
        "urn:webizen:vehicle:joint:wheel_fl",
        "urn:webizen:vehicle:joint:wheel_fr",
        "urn:webizen:vehicle:joint:wheel_rl",
        "urn:webizen:vehicle:joint:wheel_rr",
        "urn:webizen:vehicle:joint:suspension",
    ];
    let bb = BBox::from_positions(pos);
    let skin: Vec<SkinWeight> = pos.iter().map(|&p| {
        let [nx, ny, nz] = bb.norm(p);
        let (a, b, wa, wb) = if ny < 0.34 && (nx < 0.25 || nx > 0.75) {
            let w = match (nz >= 0.5, nx >= 0.5) {
                (true, true) => 1,
                (true, false) => 2,
                (false, true) => 3,
                (false, false) => 4,
            };
            (w, 0, 0.90, 0.10)
        } else {
            (5, 0, 0.85, 0.15)
        };
        SkinWeight { joints: [a, b, 0, 0], weights: [wa, wb, 0.0, 0.0] }
    }).collect();

    encode_rig(&joints, &names, &skin, &["drive", "idle", "rest"], |clip, j, t| {
        let s = (TAU * t / DURATION).sin();
        match clip {
            0 => match j { // drive: wheel roll + road suspension heave
                1 | 2 | 3 | 4 => rot_x(TAU * (t / DURATION)),
                5 => root_bob(0.0, 0.012 * s),
                _ => Motor::identity(),
            },
            1 => match j { // idle: subtle engine idle heave
                5 => root_bob(0.0, 0.003 * s),
                _ => Motor::identity(),
            },
            _ => Motor::identity(),
        }
    })
}

fn build_flora_skl1(pos: &[[f32; 3]]) -> Result<(Vec<u8>, Vec<&'static str>), String> {
    let id = Motor::identity();
    let joints = [
        Joint { parent: None, rest_local: id, inverse_bind: id },    // 0 root
        Joint { parent: Some(0), rest_local: id, inverse_bind: id }, // 1 trunk
        Joint { parent: Some(1), rest_local: id, inverse_bind: id }, // 2 crown_mid
        Joint { parent: Some(2), rest_local: id, inverse_bind: id }, // 3 crown_top
    ];
    let names = [
        "urn:webizen:flora:joint:root",
        "urn:webizen:flora:joint:trunk",
        "urn:webizen:flora:joint:crown_mid",
        "urn:webizen:flora:joint:crown_top",
    ];
    let bb = BBox::from_positions(pos);
    let skin: Vec<SkinWeight> = pos.iter().map(|&p| {
        let [_nx, ny, _nz] = bb.norm(p);
        let (a, b, wa, wb) = if ny < 0.25 {
            (0, 1, 0.90, 0.10)
        } else if ny < 0.55 {
            (1, 2, 0.70, 0.30)
        } else if ny < 0.80 {
            (2, 3, 0.65, 0.35)
        } else {
            (3, 2, 0.85, 0.15)
        };
        SkinWeight { joints: [a, b, 0, 0], weights: [wa, wb, 0.0, 0.0] }
    }).collect();

    encode_rig(&joints, &names, &skin, &["active", "rest", "sway"], |clip, j, t| {
        let s = (TAU * t / DURATION).sin();
        let amp = if clip == 1 { 0.015 } else { 0.045 };
        match j {
            1 => rot_z(amp * 0.4 * s),
            2 => rot_z(amp * 0.8 * s),
            3 => rot_z(amp * 1.2 * s),
            _ => Motor::identity(),
        }
    })
}
