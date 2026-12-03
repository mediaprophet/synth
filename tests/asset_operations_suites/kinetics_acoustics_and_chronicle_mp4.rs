use super::*;

#[test]
fn kinetics_ik_lottie_acoustics_biquad_mix_aac_and_chronicle_mp4_roundtrip() {
    let registry = ProducerRegistry::with_builtins();
    let cancel = AtomicBool::new(false);
    let mut session = registry
        .session("files", Vec::new(), ProductionLimits::default())
        .unwrap();
    let source = r#"
        requires [capability("capability.invoke")];
        let ikSolve = capability.invoke("hypermedia.kinetics.solve_two_bone_ik", {
            root: [0.0, 0.0, 0.0],
            target: [0.0, 1.2, 0.8],
            pole: [0.0, 1.0, 1.0],
            upper_length: 1.0,
            lower_length: 1.0
        });
        let kfCurve = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {
            keyframes: [
                {time: 0.0, value: [64.0, 128.0, 0.0]},
                {time: 0.5, value: [192.0, 128.0, 0.0]}
            ],
            fps: 24,
            duration: 0.5,
            easing: "smoothstep",
            property: "position"
        });
        let lottieDoc = capability.invoke("hypermedia.kinetics.export_lottie", {
            width: 256,
            height: 256,
            fps: 24,
            frames: 48,
            name: "ik_motion_preview",
            shapes: [
                {
                    name: "effector_node",
                    color: [0.15, 0.75, 0.95, 1.0],
                    start_pos: [64.0, 128.0],
                    end_pos: [192.0, 128.0],
                    size: [48.0, 48.0]
                }
            ]
        });

        let toneA = capability.invoke("hypermedia.acoustics.synthesize_tone", {
            frequency: 440.0,
            sample_rate: 48000,
            frames: 12000,
            amplitude: 0.6
        });
        let toneB = capability.invoke("hypermedia.acoustics.synthesize_tone", {
            frequency: 880.0,
            sample_rate: 48000,
            frames: 12000,
            amplitude: 0.4
        });
        let filteredA = capability.invoke("hypermedia.acoustics.filter_biquad", {
            audio: toneA,
            mode: "lowpass",
            cutoff_hz: 1800.0,
            q: 0.707
        });
        let eqB = capability.invoke("hypermedia.acoustics.filter_biquad", {
            audio: toneB,
            mode: "peaking",
            cutoff_hz: 900.0,
            q: 1.2,
            gain_db: 3.0
        });
        let mixedStem = capability.invoke("hypermedia.acoustics.mix_tracks", {
            tracks: [
                {audio: filteredA, gain: 0.85, offset_seconds: 0.0, fade_in_seconds: 0.02, fade_out_seconds: 0.02},
                {audio: eqB, gain: 0.55, offset_seconds: 0.02, fade_in_seconds: 0.01, fade_out_seconds: 0.02}
            ],
            master_gain: 0.9
        });
        let aacStream = capability.invoke("hypermedia.acoustics.encode_aac", {
            audio: mixedStem,
            bitrate: 128000
        });

        let frame0 = capability.invoke("hypermedia.radiance.create_rgba", {
            width: 32,
            height: 32,
            color: [28, 52, 104, 255]
        });
        let frame1 = capability.invoke("hypermedia.radiance.create_rgba", {
            width: 32,
            height: 32,
            color: [52, 204, 128, 255]
        });
        let mp4Clip = capability.invoke("hypermedia.chronicle.mux_mp4", {
            frames: [frame0, frame1],
            fps: 24
        });
        let decodedFrame1 = capability.invoke("hypermedia.chronicle.decode_mp4_frame", {
            mp4: mp4Clip,
            frame_index: 1
        });
        let decodedPng = capability.invoke("hypermedia.radiance.encode_rgba_png", {
            image: decodedFrame1
        });

        let asset = {files: [
            {key: "motion.lottie.json", resource: lottieDoc},
            {key: "stem.aac", resource: aacStream},
            {key: "clip.mp4", resource: mp4Clip},
            {key: "clip-frame1.png", resource: decodedPng}
        ]};
    "#;
    session.submit(source, &cancel).unwrap();
    let candidate = session.candidate().unwrap();
    assert_eq!(candidate.outputs().len(), 4);
    let lottie_bytes = &candidate
        .outputs()
        .iter()
        .find(|r| r.key == "motion.lottie.json")
        .unwrap()
        .bytes;
    let lottie_str = std::str::from_utf8(lottie_bytes).unwrap();
    assert!(lottie_str.contains("\"v\":\"5.7.4\""));
    let aac_bytes = &candidate
        .outputs()
        .iter()
        .find(|r| r.key == "stem.aac")
        .unwrap()
        .bytes;
    assert!(aac_bytes.len() > 7);
    assert_eq!(aac_bytes[0], 0xFF);
    assert_eq!(aac_bytes[1] & 0xF0, 0xF0);
    let mp4_bytes = &candidate
        .outputs()
        .iter()
        .find(|r| r.key == "clip.mp4")
        .unwrap()
        .bytes;
    assert_eq!(&mp4_bytes[4..8], b"ftyp");
}
