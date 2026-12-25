use mipc::*;

#[test]
fn totp_rfc6238_vector() {
    // Secreto RFC 6238 SHA-1: "12345678901234567890", T=59 -> 94287082 (8 dígitos) -> 287082
    assert_eq!(totp_code(b"12345678901234567890", 59), "287082");
}

#[test]
fn totp_verify_window() {
    let secret = base32_encode(b"12345678901234567890");
    assert!(totp_verify(&secret, "287082", 59));
    assert!(totp_verify(&secret, "287082", 89)); // +1 paso
    assert!(!totp_verify(&secret, "000000", 59));
    assert!(!totp_verify(&secret, "28708", 59));
}

#[test]
fn base32_roundtrip() {
    for data in [&b"hola"[..], b"12345678901234567890", b"\x00\xff\x10"] {
        assert_eq!(base32_decode(&base32_encode(data)).unwrap(), data);
    }
}

#[test]
fn wol_packet_shape() {
    let p = wol_packet("AA:BB:CC:DD:EE:FF").unwrap();
    assert_eq!(&p[0..6], &[0xff; 6]);
    assert_eq!(&p[6..12], &[0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff]);
    assert_eq!(&p[96..102], &[0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff]);
    assert!(wol_packet("no-es-mac").is_none());
}

#[test]
fn safe_join_blocks_traversal() {
    let root = std::env::temp_dir();
    assert!(safe_join(&root, "../etc/passwd").is_none());
    assert!(safe_join(&root, "/etc/passwd").is_none());
    assert!(safe_join(&root, "archivo-nuevo.txt").is_some());
}

#[test]
fn power_parse() {
    assert_eq!(PowerAction::parse("shutdown"), Some(PowerAction::Shutdown));
    assert_eq!(PowerAction::parse("lock"), Some(PowerAction::Lock));
    assert_eq!(PowerAction::parse("format"), None);
}

#[test] fn wol_rejects_public_broadcast(){assert!(mipc::send_wol("AA:BB:CC:DD:EE:FF","8.8.8.8").is_err());}
