//! Modul atomic hex encoding/decoding pure-`std` Pakem (`&[u8]` <-> hex lowercase).
//! Pakem's zero-dependency pure-`std` hex encoding/decoding module.

use std::fmt;

const HEX_LOWER: &[u8; 16] = b"0123456789abcdef";

/// Error saat mendecode string hex.
/// Error returned when decoding a hexadecimal string fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HexError {
    /// Panjang input ganjil. / Input has an odd number of hex characters.
    OddLength,
    /// Terdapat karakter non-hex. / Input contains a non-hexadecimal byte.
    InvalidByte(u8),
}

impl fmt::Display for HexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OddLength => f.write_str("Panjang string hex harus genap"),
            Self::InvalidByte(b) => write!(f, "Karakter hex tidak valid: 0x{b:02X}"),
        }
    }
}

impl std::error::Error for HexError {}

/// Encode slice byte menjadi string hex huruf kecil.
/// Encodes a byte slice into a lowercase hexadecimal `String`.
#[inline]
pub fn encode(bytes: impl AsRef<[u8]>) -> String {
    let raw = bytes.as_ref();
    let mut out = String::with_capacity(raw.len() * 2);
    for &b in raw {
        out.push(HEX_LOWER[(b >> 4) as usize] as char);
        out.push(HEX_LOWER[(b & 0x0F) as usize] as char);
    }
    out
}

/// Decode string hex (huruf besar/kecil) menjadi `Vec<u8>`.
/// Decodes an ASCII hex string (upper or lower case) into `Vec<u8>`.
#[inline]
pub fn decode(input: impl AsRef<[u8]>) -> Result<Vec<u8>, HexError> {
    let raw = input.as_ref();
    if raw.len() % 2 != 0 {
        return Err(HexError::OddLength);
    }
    let mut out = Vec::with_capacity(raw.len() / 2);
    for pair in raw.chunks_exact(2) {
        let hi = nibble(pair[0]).ok_or(HexError::InvalidByte(pair[0]))?;
        let lo = nibble(pair[1]).ok_or(HexError::InvalidByte(pair[1]))?;
        out.push((hi << 4) | lo);
    }
    Ok(out)
}

#[inline]
const fn nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{HexError, decode, encode};

    #[test]
    fn hex_roundtrip_and_error_cases() {
        assert_eq!(encode(b""), "");
        assert_eq!(encode([0x00, 0x0f, 0xab, 0xff]), "000fabff");
        assert_eq!(decode("000FABff").unwrap(), vec![0x00, 0x0f, 0xab, 0xff]);
        assert_eq!(decode("abc"), Err(HexError::OddLength));
        assert_eq!(decode("zz"), Err(HexError::InvalidByte(b'z')));
    }
}
