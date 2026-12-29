use super::{
    UrlCodecError, decode_token_or_raw, percent_decode, percent_encode, token_decode, token_encode,
};

#[test]
fn token_roundtrip_matches_rfc4648_vectors() {
    let cases = [
        ("SPJ/2026/11/160", "U1BKLzIwMjYvMTEvMTYw"),
        (
            "OBAT+BHP=100% #1?a=b&c=d",
            "T0JBVCtCSFA9MTAwJSAjMT9hPWImYz1k",
        ),
        (
            "Resep Pasien — Pekalongan",
            "UmVzZXAgUGFzaWVuIOKAlCBQZWthbG9uZ2Fu",
        ),
        ("a", "YQ"),
        ("ab", "YWI"),
        ("abc", "YWJj"),
        ("", ""),
    ];

    for (raw, expected) in cases {
        let encoded = token_encode(raw);
        assert_eq!(encoded, expected, "encode mismatch for {raw}");
        assert!(!encoded.contains('/'));
        assert!(!encoded.contains('+'));
        assert!(!encoded.contains('='));
        assert_eq!(token_decode(&encoded).unwrap(), raw);
    }

    // Trailing '=' padding remains accepted for external clients
    assert_eq!(token_decode("YQ==").unwrap(), "a");
    assert_eq!(token_decode("YWI=").unwrap(), "ab");
}

#[test]
fn token_rejects_invalid_inputs_cleanly() {
    assert_eq!(token_decode("a"), Err(UrlCodecError::InvalidTokenLength));
    assert_eq!(
        token_decode("ab+c"),
        Err(UrlCodecError::InvalidTokenByte(b'+'))
    );
    assert_eq!(
        token_decode("ab=c"),
        Err(UrlCodecError::InvalidTokenByte(b'='))
    );
    assert_eq!(
        token_decode("//8"),
        Err(UrlCodecError::InvalidTokenByte(b'/'))
    );
}

#[test]
fn percent_roundtrip_preserves_plus_and_utf8() {
    let cases = [
        ("SPJ/2026/11/160", "SPJ%2F2026%2F11%2F160"),
        (
            "OBAT+BHP=100% #1?a=b&c=d",
            "OBAT%2BBHP%3D100%25%20%231%3Fa%3Db%26c%3Dd",
        ),
        (
            "Resep Pasien — Pekalongan",
            "Resep%20Pasien%20%E2%80%94%20Pekalongan",
        ),
        ("a", "a"),
        ("ab", "ab"),
        ("abc", "abc"),
        ("", ""),
    ];

    for (raw, expected) in cases {
        let enc = percent_encode(raw);
        assert_eq!(enc, expected, "percent encode mismatch for {raw}");
        assert_eq!(percent_decode(&enc).unwrap(), raw);
    }

    // Literal '+' stays '+' in path segment decoding (not converted to space)
    assert_eq!(percent_decode("A+B%20C").unwrap(), "A+B C");
    assert_eq!(
        percent_decode("bad%2"),
        Err(UrlCodecError::InvalidPercentEscape)
    );
    assert_eq!(
        percent_decode("bad%ZZ"),
        Err(UrlCodecError::InvalidPercentEscape)
    );
}

#[test]
fn decode_token_or_raw_handles_legacy_ids() {
    assert_eq!(
        decode_token_or_raw("U1BKLzIwMjYvMTEvMTYw"),
        "SPJ/2026/11/160"
    );
    assert_eq!(
        decode_token_or_raw("SPJ/2026/11/160"),
        "SPJ/2026/11/160"
    );
}
