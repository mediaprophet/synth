// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::tests_pdf_c2pa::verify_pdf_xref_and_structure;
use super::*;
use crate::story::audio_pipeline::{
    align_transcript_to_audio_flicks, format_flicks_clock_hms_ms, AudioBufferF32,
};
use crate::story::bible_and_script::ParsedSceneAst;

fn extract_pdf_content_streams(pdf: &[u8]) -> Vec<String> {
    let mut streams = Vec::new();
    let mut idx = 0usize;
    while let Some(rel_start) = pdf[idx..]
        .windows(b" >>\nstream\n".len())
        .position(|w| w == b" >>\nstream\n")
    {
        let dict_end = idx + rel_start;
        let s_start = dict_end + b" >>\nstream\n".len();
        let dict_slice = &pdf[idx..dict_end];
        let dict_str = String::from_utf8_lossy(dict_slice);
        let len: usize = dict_str
            .rsplit("/Length ")
            .next()
            .and_then(|s| s.split_whitespace().next())
            .and_then(|s| s.parse().ok())
            .expect("valid PDF /Length before stream");
        let s_end = s_start + len;
        let payload = &pdf[s_start..s_end];
        if let Ok(text) = std::str::from_utf8(payload) {
            if text.contains("PAGE ") && text.contains("PDF/X-4 FOGRA39 CMYK") {
                streams.push(text.to_string());
            }
        }
        idx = s_end + b"\nendstream".len();
    }
    streams
}

fn extract_stored_zip_entry(zip: &[u8], target_name: &str) -> Option<Vec<u8>> {
    let mut pos = 0usize;
    while pos + 30 <= zip.len() && zip.get(pos..pos + 4) == Some([0x50, 0x4B, 0x03, 0x04].as_slice()) {
        let comp_method = u16::from_le_bytes([zip[pos + 8], zip[pos + 9]]);
        assert_eq!(comp_method, 0, "EPUB stored entry must use Store method 0");
        let comp_size =
            u32::from_le_bytes([zip[pos + 18], zip[pos + 19], zip[pos + 20], zip[pos + 21]])
                as usize;
        let name_len = u16::from_le_bytes([zip[pos + 26], zip[pos + 27]]) as usize;
        let extra_len = u16::from_le_bytes([zip[pos + 28], zip[pos + 29]]) as usize;
        let name_start = pos + 30;
        let data_start = name_start + name_len + extra_len;
        let data_end = data_start + comp_size;
        let name = std::str::from_utf8(&zip[name_start..name_start + name_len]).ok()?;
        if name == target_name {
            return Some(zip[data_start..data_end].to_vec());
        }
        pos = data_end;
    }
    None
}

#[test]
fn six_panel_two_up_pdfx4_layout_has_zero_overlap_and_clears_footer_and_trimbox() {
    let mut six_panels = Vec::with_capacity(6);
    // Mix tall (4:3), square (1:1), and 16:9 panels to exercise the 2-up aspect_h <= 240 pt cap
    let dims = [(128u32, 96u32), (96, 96), (128, 72), (100, 120), (160, 90), (80, 60)];
    for (i, &(w, h)) in dims.iter().enumerate() {
        let rgba = vec![[0.18f32 + 0.08 * (i as f32), 0.32, 0.44, 1.0]; (w * h) as usize];
        six_panels.push(PdfX4PanelArtwork {
            label: format!("PANEL {:02}", i + 1),
            caption: format!("SIX-PANEL TWO-UP VERIFICATION ({w}x{h})"),
            width: w,
            height: h,
            rgba_linear: rgba,
            chart_values: vec![2.0, 5.0, 3.5, 7.2],
        });
    }

    let scenes: Vec<ParsedSceneAst> = (0..6)
        .map(|i| ParsedSceneAst {
            scene_id: format!("scene_{:02}", i + 1),
            heading: format!("EXT. CREEK REACH {:02} - DAY", i + 1),
            dialogue_lines: vec![(
                "NARRATOR".to_string(),
                format!("Riparian monitoring reach {} recorded stable dissolved oxygen.", i + 1),
            )],
            custom_vibe_blocking: String::new(),
            duration_seconds: 3.5,
            camera_xz: [0.2 * (i as f64), -2.0],
        })
        .collect();

    // Also confirm legacy-signature builder emits ISO 15930-7 %PDF-1.6
    let compat_pdf = build_pdf_x4_cmyk_graphic_novel(
        "Six-Scene Field Dossier",
        "Timothy Charles Holborn",
        &scenes,
        "0123456789abcdef0123456789abcdef",
    );
    verify_pdf_xref_and_structure(&compat_pdf, b"%PDF-1.6\n");

    let (pdf, summary) = try_build_pdf_x4_cmyk_graphic_novel(
        "Six-Panel Two-Up Proof",
        "Timothy Charles Holborn",
        &scenes,
        &six_panels,
        "0123456789abcdef0123456789abcdef",
    )
    .expect("build 6-panel 2-up PDF/X-4");
    assert_eq!(summary.pdf_version, "%PDF-1.6");
    assert_eq!(summary.page_count, 3);
    assert_eq!(summary.image_xobject_count, 6);
    assert!(summary.max_measured_tac_pct <= 300.0);
    verify_pdf_xref_and_structure(&pdf, b"%PDF-1.6\n");

    let trim_box_bottom = 18.0f32;
    let trim_box_top = 774.0f32;
    let footer_y = 28.0f32;
    let page_streams = extract_pdf_content_streams(&pdf);
    assert_eq!(page_streams.len(), 3, "expected 3 two-up page content streams");

    for (page_i, stream) in page_streams.iter().enumerate() {
        // Parse placed image `cm` rects (`q {w} 0 0 {h} 36 {y} cm /Im... Do Q`)
        let mut img_rects: Vec<(f32, f32)> = Vec::new();
        let mut card_rects: Vec<(f32, f32)> = Vec::new();
        let mut saw_footer = false;
        for line in stream.lines() {
            let toks: Vec<&str> = line.split_whitespace().collect();
            if toks.len() >= 8 && toks[0] == "q" && toks[7] == "cm" {
                let h: f32 = toks[4].parse().expect("cm height");
                let y: f32 = toks[6].parse().expect("cm img_y");
                img_rects.push((y, y + h));
            } else if toks.len() >= 10
                && toks[0] == "0.03"
                && toks[1] == "0.02"
                && toks[5] == "36"
                && toks[9] == "re"
            {
                let cy: f32 = toks[6].parse().expect("card y");
                let ch: f32 = toks[8].parse().expect("card h");
                card_rects.push((cy, cy + ch));
            } else if line.contains("36 28 Td (PDF/X-4 FOGRA39 CMYK") {
                saw_footer = true;
            }
        }
        assert!(saw_footer, "page {page_i} missing footer at y=28");
        assert_eq!(img_rects.len(), 2, "page {page_i} must place 2 images");
        assert_eq!(card_rects.len(), 2, "page {page_i} must place 2 caption cards");

        let (img0_bot, img0_top) = img_rects[0];
        let (card0_bot, card0_top) = card_rects[0];
        let (img1_bot, img1_top) = img_rects[1];
        let (card1_bot, card1_top) = card_rects[1];

        assert!(
            (img0_top - 706.0).abs() < 0.2,
            "Slot 0 panel_top must be 706.0, got {img0_top}"
        );
        assert!(
            img0_top - img0_bot <= 240.05,
            "Slot 0 aspect_h must be <= 240.0 pt, got {}",
            img0_top - img0_bot
        );
        assert!(img0_bot >= 465.9, "Slot 0 img_y must be >= 466.0, got {img0_bot}");
        assert!(
            card0_bot >= 419.9 && card0_top <= img0_bot,
            "Slot 0 card [{card0_bot}..{card0_top}] must sit cleanly below image bottom {img0_bot}"
        );

        assert!(
            (img1_top - 394.0).abs() < 0.2,
            "Slot 1 panel_top must be 394.0, got {img1_top}"
        );
        assert!(
            img1_top - img1_bot <= 240.05,
            "Slot 1 aspect_h must be <= 240.0 pt, got {}",
            img1_top - img1_bot
        );
        assert!(
            card0_bot - img1_top >= 25.9,
            "Slot 0 card bottom ({card0_bot}) must leave >= 26 pt clearance above Slot 1 top ({img1_top})"
        );
        assert!(img1_bot >= 153.9, "Slot 1 img_y must be >= 154.0, got {img1_bot}");
        assert!(
            card1_bot >= 107.9 && card1_top <= img1_bot,
            "Slot 1 card [{card1_bot}..{card1_top}] must sit cleanly below image bottom {img1_bot}"
        );
        assert!(
            card1_bot - footer_y >= 60.0,
            "Slot 1 card bottom ({card1_bot}) must leave >= 60 pt clearance above footer ({footer_y})"
        );
        assert!(
            card1_bot > trim_box_bottom && img0_top < trim_box_top,
            "All two-up panels must remain strictly inside TrimBox [{trim_box_bottom}..{trim_box_top}]"
        );
    }
}

#[test]
fn epub3_aligned_smil_overlays_bind_exact_flick_word_timestamps() {
    let transcript = "Riparian canopy cools water. Gravel riffles hold oxygen.";
    // Synthesize speech-envelope waveform with distinct pauses and unequal word lengths
    let sr = 48_000u32;
    let total_samples = sr as usize * 3; // 3.0 s
    let mut samples = vec![0.0f32; total_samples];
    let active_windows = [
        (0.10f32, 0.45f32),
        (0.52, 0.80),
        (0.86, 1.05),
        (1.12, 1.48),
        (1.65, 1.98),
        (2.05, 2.36),
        (2.42, 2.60),
        (2.68, 2.95),
    ];
    for (idx, &(t0, t1)) in active_windows.iter().enumerate() {
        let s0 = (t0 * (sr as f32)) as usize;
        let s1 = ((t1 * (sr as f32)) as usize).min(total_samples);
        let freq = 140.0 + (idx as f32) * 25.0;
        for i in s0..s1 {
            let phase = ((i - s0) as f32) * core::f32::consts::TAU * freq / (sr as f32);
            samples[i] = phase.sin() * 0.35;
        }
    }
    let audio = AudioBufferF32::new(sr, 1, samples).expect("valid audio buffer");
    let spans = align_transcript_to_audio_flicks(transcript, &audio, 0)
        .expect("align transcript to audio flicks");
    assert_eq!(spans.len(), 8);

    let scenes = vec![
        ParsedSceneAst {
            scene_id: "scene_01".into(),
            heading: "COTTER CREEK".into(),
            dialogue_lines: vec![
                ("NARRATOR".into(), "Riparian canopy cools water.".into()),
                ("ECOLOGIST".into(), "Gravel riffles hold oxygen.".into()),
            ],
            custom_vibe_blocking: String::new(),
            duration_seconds: 3.0,
            camera_xz: [0.0, -2.0],
        },
    ];

    let epub = build_epub3_with_aligned_smil_overlays(
        "cotter-creek",
        "Cotter Creek Story",
        "Timothy Charles Holborn",
        &scenes,
        b"qac\0\0\0\0\0",
        &spans,
    );
    let fallback_epub = build_epub3_with_smil_media_overlays(
        "cotter-creek",
        "Cotter Creek Story",
        "Timothy Charles Holborn",
        &scenes,
        b"qac\0\0\0\0\0",
    );
    let xhtml_bytes =
        extract_stored_zip_entry(&epub, "OEBPS/chapter1.xhtml").expect("chapter1.xhtml");
    let smil_bytes =
        extract_stored_zip_entry(&epub, "OEBPS/chapter1.smil").expect("chapter1.smil");
    let fallback_smil_bytes =
        extract_stored_zip_entry(&fallback_epub, "OEBPS/chapter1.smil").expect("fallback smil");
    let xhtml = std::str::from_utf8(&xhtml_bytes).expect("utf8 xhtml");
    let smil = std::str::from_utf8(&smil_bytes).expect("utf8 smil");
    let fallback_smil = std::str::from_utf8(&fallback_smil_bytes).expect("utf8 fallback smil");

    assert_ne!(
        smil, fallback_smil,
        "flick-aligned SMIL must differ from non-aligned line-level fallback"
    );
    assert!(
        spans.iter().map(|s| s.end_flick - s.start_flick).min()
            != spans.iter().map(|s| s.end_flick - s.start_flick).max(),
        "acoustic word alignment must reflect unequal word/audio durations"
    );

    for (i, span) in spans.iter().enumerate() {
        let expected_begin = format_flicks_clock_hms_ms(span.start_flick);
        let expected_end = format_flicks_clock_hms_ms(span.end_flick);
        let expected_clip = format!("clipBegin=\"{expected_begin}\" clipEnd=\"{expected_end}\"");
        assert!(
            smil.contains(&expected_clip),
            "SMIL missing flick-aligned span {i} (`{expected_clip}`) in:\n{smil}"
        );
        let expected_id = if i < 4 {
            format!("sc_1_l1_w{}", i + 1)
        } else {
            format!("sc_1_l2_w{}", i - 3)
        };
        assert!(
            xhtml.contains(&format!("id=\"{expected_id}\"")),
            "XHTML missing word span `{expected_id}`"
        );
        assert!(
            smil.contains(&format!("chapter1.xhtml#{expected_id}")),
            "SMIL missing textref `chapter1.xhtml#{expected_id}`"
        );
    }
}
