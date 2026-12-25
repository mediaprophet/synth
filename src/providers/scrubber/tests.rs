// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use qualia_core_db::crypto::network::qecp::QecpSecretKey87;
use qualia_core_db::q_hash;
use qualia_core_db::story_bible::{
    SignedVoiceConsentVaultEntry, VoiceConsentGrant, CONSENT_SCOPE_EXTERNAL_BURST,
    SIGNED_VOICE_CONSENT_WIRE_LEN,
};
use std::time::{SystemTime, UNIX_EPOCH};

fn adler32(data: &[u8]) -> u32 {
    let mut a = 1u32;
    let mut b = 0u32;
    for &byte in data {
        a = (a + u32::from(byte)) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

pub(crate) fn build_test_png_with_metadata() -> (Vec<u8>, Vec<u8>) {
    // Valid 2x2 RGBA PNG with real stored-deflate IDAT + tEXt, iTXt, zTXt, eXIf
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&2u32.to_be_bytes());
    ihdr.extend_from_slice(&2u32.to_be_bytes());
    ihdr.push(8); // bit depth
    ihdr.push(6); // RGBA
    ihdr.push(0); // compression
    ihdr.push(0); // filter
    ihdr.push(0); // interlace

    // 2 rows * (1 filter byte + 2*4 RGBA bytes) = 18 bytes
    let raw_scanlines = [
        0u8, 255, 10, 20, 255, 128, 64, 32, 255, // row 0
        0u8, 10, 200, 30, 255, 40, 50, 220, 255, // row 1
    ];
    let mut zlib = Vec::new();
    zlib.push(0x78);
    zlib.push(0x01);
    zlib.push(0x01); // BFINAL=1, BTYPE=00 (stored)
    let len = raw_scanlines.len() as u16;
    zlib.extend_from_slice(&len.to_le_bytes());
    zlib.extend_from_slice(&(!len).to_le_bytes());
    zlib.extend_from_slice(&raw_scanlines);
    zlib.extend_from_slice(&adler32(&raw_scanlines).to_be_bytes());

    let mut png = Vec::new();
    png.extend_from_slice(&PNG_SIGNATURE);
    png.extend_from_slice(&build_png_chunk(*b"IHDR", &ihdr));
    png.extend_from_slice(&build_png_chunk(
        *b"tEXt",
        b"Author\0Timothy at /home/alice/secret.png",
    ));
    png.extend_from_slice(&build_png_chunk(
        *b"iTXt",
        b"XML:com.adobe.xmp\0\0\0\0\0<x:xmpmeta>alice@example.com</x:xmpmeta>",
    ));
    png.extend_from_slice(&build_png_chunk(
        *b"zTXt",
        b"Comment\0\x00\x78\x9c\x03\x00\x00\x00\x00\x01",
    ));
    png.extend_from_slice(&build_png_chunk(
        *b"eXIf",
        b"MM\x00*\x00\x00\x00\x08\x00\x00\x00\x00",
    ));
    let idat_chunk = build_png_chunk(*b"IDAT", &zlib);
    png.extend_from_slice(&idat_chunk);
    png.extend_from_slice(&build_png_chunk(*b"IEND", &[]));
    (png, zlib)
}

pub(crate) fn make_signed_test_disclosure_override(
    reason: &str,
    attestation_id: &str,
) -> ExplicitExternalDisclosureOverride {
    let (sk, _) = QecpSecretKey87::derive_from_master_seed(&[0x33u8; 32], b"custodian-01");
    let now_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let grant = VoiceConsentGrant {
        principal_did_hash: q_hash("did:q42:person:custodian-01"),
        character_did_hash: q_hash("char:narrator"),
        project_did_hash: q_hash("did:q42:story:creek"),
        issued_at_unix: now_unix.saturating_sub(60),
        expires_at_unix: now_unix.saturating_add(86_400),
        scope_flags: CONSENT_SCOPE_EXTERNAL_BURST,
        depicts_living_natural_person: false,
        typed_as_owl_thing_or_artifact: false,
        revoked: false,
        _pad: 0,
    };
    let signed = SignedVoiceConsentVaultEntry::sign_deterministic(&sk, grant).unwrap();
    let mut wire = [0u8; SIGNED_VOICE_CONSENT_WIRE_LEN];
    signed.encode_into(&mut wire);
    ExplicitExternalDisclosureOverride::new(reason, attestation_id, now_unix)
        .with_qecp_consent_wire(wire.to_vec())
}

pub(crate) fn build_test_jpeg_with_metadata() -> Vec<u8> {
    let mut jpeg = Vec::new();
    jpeg.extend_from_slice(&[0xFF, 0xD8]); // SOI
    // APP0 JFIF (must be preserved)
    jpeg.extend_from_slice(&[0xFF, 0xE0, 0x00, 0x10]);
    jpeg.extend_from_slice(b"JFIF\x00\x01\x01\x00\x00\x01\x00\x01\x00\x00");
    // APP1 EXIF (must be stripped)
    let exif = b"Exif\x00\x00GPS:192.168.1.42:/Users/alice/cam.raw";
    jpeg.extend_from_slice(&[0xFF, 0xE1]);
    jpeg.extend_from_slice(&((exif.len() + 2) as u16).to_be_bytes());
    jpeg.extend_from_slice(exif);
    // APP2 ICC/Extended XMP (must be stripped)
    let app2 = b"ICC_PROFILE_SECRET_SERIAL_9911";
    jpeg.extend_from_slice(&[0xFF, 0xE2]);
    jpeg.extend_from_slice(&((app2.len() + 2) as u16).to_be_bytes());
    jpeg.extend_from_slice(app2);
    // APP12 PictureInfo / Ducky (must be stripped)
    let app12 = b"Ducky_APP12_DEVICE_SERIAL_42";
    jpeg.extend_from_slice(&[0xFF, 0xEC]);
    jpeg.extend_from_slice(&((app12.len() + 2) as u16).to_be_bytes());
    jpeg.extend_from_slice(app12);
    // APP13 IPTC (must be stripped)
    let iptc = b"Photoshop 3.0\0IPTC_AUTHOR";
    jpeg.extend_from_slice(&[0xFF, 0xED]);
    jpeg.extend_from_slice(&((iptc.len() + 2) as u16).to_be_bytes());
    jpeg.extend_from_slice(iptc);
    // APP14 Adobe vendor tag (must be stripped)
    let app14 = b"Adobe\x00\x64\x80\x00\x00\x00\x00_APP14";
    jpeg.extend_from_slice(&[0xFF, 0xEE]);
    jpeg.extend_from_slice(&((app14.len() + 2) as u16).to_be_bytes());
    jpeg.extend_from_slice(app14);
    // COM comment (must be stripped)
    let com = b"captured on C:\\Users\\Alice\\Desktop\\rig.cfg";
    jpeg.extend_from_slice(&[0xFF, 0xFE]);
    jpeg.extend_from_slice(&((com.len() + 2) as u16).to_be_bytes());
    jpeg.extend_from_slice(com);
    // SOF0 header (must be preserved)
    jpeg.extend_from_slice(&[
        0xFF, 0xC0, 0x00, 0x0B, 0x08, 0x00, 0x02, 0x00, 0x02, 0x01, 0x01, 0x11, 0x00,
    ]);
    // SOS + entropy scan with stuffed 0xFF 0x00 and RST0 0xFF 0xD0
    jpeg.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3F, 0x00]);
    jpeg.extend_from_slice(&[0x12, 0xFF, 0x00, 0x34, 0xFF, 0xD0, 0x56, 0x78]);
    jpeg.extend_from_slice(&[0xFF, 0xD9]); // EOI
    // Trailing post-EOI payload (must be stripped)
    jpeg.extend_from_slice(b"TRAILING_POST_EOI_SECRET");
    jpeg
}

#[test]
fn scrub_strips_windows_unc_unix_paths_emails_ipv4_tokens_and_person_dids_while_keeping_urls_and_story_dids(
) {
    let prompt = concat!(
        "Scene from C:\\Users\\Alice\\Secret\\shot.exr and \\\\nas01\\sanctuary\\vault\\ref.png ",
        "and /home/alice/projects/key.pem plus file:///tmp/render_01.exr. ",
        "Contact alice.mercer@example.org or node 192.168.14.22:8443. ",
        "Auth Bearer sk-proj-abcd1234567890efghij and api_key=wf_secret_token_99887766. ",
        "Owner did:q42:person:alice-mercer and did:webizen:person:bob-smith ",
        "for did:q42:story:creek-restoration at https://ns.webcivics.net/home/ontology"
    );

    let res = scrub_outbound_prompt_and_paths(prompt);
    assert_eq!(res.counts.paths_redacted, 4);
    assert_eq!(res.counts.emails_redacted, 1);
    assert_eq!(res.counts.ipv4_redacted, 1);
    assert!(res.counts.tokens_redacted >= 2);
    assert_eq!(res.counts.natural_person_dids_redacted, 2);

    assert!(!res.scrubbed_text.contains("C:\\Users\\Alice"));
    assert!(!res.scrubbed_text.contains("nas01"));
    assert!(!res.scrubbed_text.contains("/home/alice"));
    assert!(!res.scrubbed_text.contains("render_01.exr"));
    assert!(!res.scrubbed_text.contains("alice.mercer@example.org"));
    assert!(!res.scrubbed_text.contains("192.168.14.22"));
    assert!(!res.scrubbed_text.contains("sk-proj-abcd1234567890efghij"));
    assert!(!res.scrubbed_text.contains("wf_secret_token_99887766"));
    assert!(!res.scrubbed_text.contains("did:q42:person:alice-mercer"));
    assert!(!res.scrubbed_text.contains("did:webizen:person:bob-smith"));

    // Non-PII story DID and public HTTPS URL remain intact
    assert!(res.scrubbed_text.contains("did:q42:story:creek-restoration"));
    assert!(res
        .scrubbed_text
        .contains("https://ns.webcivics.net/home/ontology"));
    assert_eq!(res.audit_blake3_hex.len(), 64);
}

#[test]
fn strip_png_removes_text_itxt_ztxt_exif_and_preserves_pixels_and_crc() {
    let (png, expected_zlib_idat) = build_test_png_with_metadata();
    let cleaned = strip_image_metadata_chunks(&png).expect("strip PNG metadata");
    let kept_chunks = verify_png_crc_integrity(&cleaned).expect("valid PNG CRCs after strip");

    assert_eq!(kept_chunks, vec![*b"IHDR", *b"IDAT", *b"IEND"]);
    let cleaned_lossy = String::from_utf8_lossy(&cleaned);
    assert!(!cleaned_lossy.contains("alice@example.com"));
    assert!(!cleaned_lossy.contains("/home/alice"));

    // Verify exact IDAT zlib payload survived untouched
    assert!(cleaned
        .windows(expected_zlib_idat.len())
        .any(|w| w == expected_zlib_idat.as_slice()));

    // Corrupt a CRC byte and confirm fail-closed rejection
    let mut corrupt = png.clone();
    let last_idx = corrupt.len() - 1;
    corrupt[last_idx] ^= 0xFF;
    assert!(strip_image_metadata_chunks(&corrupt).is_err());
}

#[test]
fn scrub_redacts_basic_auth_and_prefixed_snake_kebab_keys() {
    let prompt = concat!(
        "Authorization: Basic dXNlcjpwYXNz and standalone Basic YWRtaW46cGFzcw== ",
        "with my_api_key=abc123456, synth_token=xyz987654, openai_secret=opsec_9911, ",
        "and user-password=secretpass. Basic lighting in a basic forest stays intact."
    );
    let res = scrub_outbound_prompt_and_paths(prompt);
    assert!(!res.scrubbed_text.contains("dXNlcjpwYXNz"));
    assert!(!res.scrubbed_text.contains("YWRtaW46cGFzcw=="));
    assert!(!res.scrubbed_text.contains("abc123456"));
    assert!(!res.scrubbed_text.contains("xyz987654"));
    assert!(!res.scrubbed_text.contains("opsec_9911"));
    assert!(!res.scrubbed_text.contains("secretpass"));
    assert!(res
        .scrubbed_text
        .contains("Authorization: Basic [REDACTED_TOKEN]"));
    assert!(res.scrubbed_text.contains("my_api_key=[REDACTED_TOKEN]"));
    assert!(res.scrubbed_text.contains("synth_token=[REDACTED_TOKEN]"));
    assert!(res
        .scrubbed_text
        .contains("openai_secret=[REDACTED_TOKEN]"));
    assert!(res
        .scrubbed_text
        .contains("user-password=[REDACTED_TOKEN]"));
    assert!(res
        .scrubbed_text
        .contains("Basic lighting in a basic forest stays intact."));
    assert_eq!(res.counts.tokens_redacted, 6);
}

#[test]
fn strip_jpeg_removes_app1_app2_app12_app13_app14_com_and_trailing_bytes() {
    let jpeg = build_test_jpeg_with_metadata();
    let cleaned = strip_image_metadata_chunks(&jpeg).expect("strip JPEG metadata");

    assert!(!cleaned.windows(4).any(|w| w == b"Exif"));
    assert!(!cleaned.windows(11).any(|w| w == b"ICC_PROFILE"));
    assert!(!cleaned.windows(11).any(|w| w == b"Ducky_APP12"));
    assert!(!cleaned.windows(9).any(|w| w == b"Photoshop"));
    assert!(!cleaned.windows(5).any(|w| w == b"Adobe"));
    assert!(!cleaned.windows(7).any(|w| w == b"rig.cfg"));
    assert!(!cleaned.windows(8).any(|w| w == b"TRAILING"));

    // Preserved JFIF, SOF0, SOS + stuffed 0xFF 0x00 + RST0 0xFF 0xD0 + EOI
    assert!(cleaned.windows(4).any(|w| w == b"JFIF"));
    assert!(cleaned
        .windows(8)
        .any(|w| w == [0x12, 0xFF, 0x00, 0x34, 0xFF, 0xD0, 0x56, 0x78]));
    assert_eq!(&cleaned[cleaned.len() - 2..], &[0xFF, 0xD9]);
}

#[test]
fn disclosure_override_requires_reason_and_attestation_and_never_bypasses_sanctuary_taint() {
    // Missing override fails closed
    assert!(enforce_external_disclosure_gate(false, None).is_err());

    // Blank reason or attestation fails closed
    let bad = ExplicitExternalDisclosureOverride::new("   ", "attest-01", 1_700_000_000);
    assert!(enforce_external_disclosure_gate(false, Some(&bad)).is_err());
    let bad2 = ExplicitExternalDisclosureOverride::new("Approved burst", "", 1_700_000_000);
    assert!(enforce_external_disclosure_gate(false, Some(&bad2)).is_err());

    // Missing qecp_consent_wire or unverified qecp87_signature_hex MUST fail closed
    let mut unsigned = ExplicitExternalDisclosureOverride::new(
        "Approved storyboard external cloud render",
        "qecp:custodian:001",
        1_700_000_000,
    );
    assert!(enforce_external_disclosure_gate(false, Some(&unsigned)).is_err());
    unsigned.qecp87_signature_hex = Some("deadbeefcafebabe".to_string());
    assert!(enforce_external_disclosure_gate(false, Some(&unsigned)).is_err());

    // Valid QECP-87 consent bundle passes non-tainted egress
    let good = make_signed_test_disclosure_override(
        "Approved storyboard external cloud render",
        "qecp:custodian:001",
    );

    let receipt = enforce_external_disclosure_gate(false, Some(&good))
        .expect("valid QECP override permitted for non-tainted shot");
    assert!(receipt.qecp_cryptographically_verified);

    // Tampered QECP-87 signature byte MUST fail closed
    let mut tampered = good.clone();
    let wire = tampered.qecp_consent_wire.as_mut().unwrap();
    let last = wire.len() - 1;
    wire[last] ^= 0xFF;
    assert!(enforce_external_disclosure_gate(false, Some(&tampered)).is_err());

    // Revoked QECP-87 consent MUST fail closed
    let (sk, _) = QecpSecretKey87::derive_from_master_seed(&[0x33u8; 32], b"custodian-01");
    let now_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let revoked_grant = VoiceConsentGrant {
        principal_did_hash: q_hash("did:q42:person:custodian-01"),
        character_did_hash: q_hash("char:narrator"),
        project_did_hash: q_hash("did:q42:story:creek"),
        issued_at_unix: now_unix.saturating_sub(60),
        expires_at_unix: now_unix.saturating_add(86_400),
        scope_flags: CONSENT_SCOPE_EXTERNAL_BURST,
        depicts_living_natural_person: false,
        typed_as_owl_thing_or_artifact: false,
        revoked: true,
        _pad: 0,
    };
    let signed_revoked = SignedVoiceConsentVaultEntry::sign_deterministic(&sk, revoked_grant).unwrap();
    let mut revoked_wire = [0u8; SIGNED_VOICE_CONSENT_WIRE_LEN];
    signed_revoked.encode_into(&mut revoked_wire);
    let revoked_ov = ExplicitExternalDisclosureOverride::new(
        "Revoked burst",
        "qecp:custodian:001",
        now_unix,
    )
    .with_qecp_consent_wire(revoked_wire.to_vec());
    assert!(enforce_external_disclosure_gate(false, Some(&revoked_ov)).is_err());

    // Even with a valid QECP-signed override, TaintedLocalOnly MUST STILL FAIL CLOSED!
    let blocked = enforce_external_disclosure_gate(true, Some(&good))
        .expect_err("TaintedLocalOnly must ALWAYS be blocked fail-closed");
    assert!(blocked.contains("permission_denied"));
}
