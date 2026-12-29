//! Modul atomic Base64 pure-`std` Pakem (RFC 4648 Standard dengan padding `=` dan Base64URL tanpa padding).
//! Pakem's zero-dependency pure-`std` Base64 module (RFC 4648 Standard padded & URL-safe unpadded).

use std::fmt;

const B64_STD_TABLE: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const B64_URL_TABLE: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Error saat mendecode string Base64.
/// Error returned when decoding a Base64 string fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Base64Error {
    /// Panjang input Base64 tidak valid. / Invalid Base64 input length.
    InvalidLength,
    /// Terdapat karakter di luar alfabet Base64 yang diharapkan. / Invalid Base64 byte.
    InvalidByte(u8),
}

impl fmt::Display for Base64Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLength => f.write_str("Panjang string Base64 tidak valid"),
            Self::InvalidByte(b) => write!(f, "Karakter Base64 tidak valid: 0x{b:02X}"),
        }
    }
}

impl std::error::Error for Base64Error {}

/// Encode byte ke Base64 standar (RFC 4648, dengan padding `=`).
/// Encodes bytes into standard Base64 with `=` padding.
pub fn encode(input: impl AsRef<[u8]>) -> String {
    encode_with_table(input.as_ref(), B64_STD_TABLE, true)
}

/// Encode byte ke Base64URL tanpa padding `=`.
/// Encodes bytes into unpadded URL-safe Base64.
pub fn encode_url(input: impl AsRef<[u8]>) -> String {
    encode_with_table(input.as_ref(), B64_URL_TABLE, false)
}

/// Decode Base64 standar (`+`, `/`, optional `=` padding) ke `Vec<u8>`.
/// Decodes standard Base64 (`+`, `/`, optional `=` padding) into `Vec<u8>`.
pub fn decode(input: impl AsRef<[u8]>) -> Result<Vec<u8>, Base64Error> {
    decode_with_alphabet(input.as_ref(), false)
}

/// Decode Base64URL (`-`, `_`, optional `=` padding) ke `Vec<u8>`.
/// Decodes URL-safe Base64 (`-`, `_`, optional `=` padding) into `Vec<u8>`.
pub fn decode_url(input: impl AsRef<[u8]>) -> Result<Vec<u8>, Base64Error> {
    decode_with_alphabet(input.as_ref(), true)
}

fn encode_with_table(bytes: &[u8], table: &[u8; 64], pad: bool) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    let mut chunks = bytes.chunks_exact(3);
    for chunk in &mut chunks {
        let triple = ((chunk[0] as u32) << 16) | ((chunk[1] as u32) << 8) | (chunk[2] as u32);
        out.push(table[((triple >> 18) & 0x3F) as usize] as char);
        out.push(table[((triple >> 12) & 0x3F) as usize] as char);
        out.push(table[((triple >> 6) & 0x3F) as usize] as char);
        out.push(table[(triple & 0x3F) as usize] as char);
    }
    let rem = chunks.remainder();
    match rem.len() {
        1 => {
            let b0 = rem[0] as u32;
            out.push(table[(b0 >> 2) as usize] as char);
            out.push(table[((b0 & 0x03) << 4) as usize] as char);
            if pad {
                out.push_str("==");
            }
        }
        2 => {
            let b0 = rem[0] as u32;
            let b1 = rem[1] as u32;
            out.push(table[(b0 >> 2) as usize] as char);
            out.push(table[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
            out.push(table[((b1 & 0x0F) << 2) as usize] as char);
            if pad {
                out.push('=');
            }
        }
        _ => {}
    }
    out
}

fn decode_with_alphabet(bytes: &[u8], url_safe: bool) -> Result<Vec<u8>, Base64Error> {
    let mut end = bytes.len();
    while end > 0 && bytes[end - 1] == b'=' {
        end -= 1;
    }
    let trimmed = &bytes[..end];
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    if trimmed.len() % 4 == 1 {
        return Err(Base64Error::InvalidLength);
    }

    let mut out = Vec::with_capacity((trimmed.len() * 3) / 4);
    let mut chunks = trimmed.chunks_exact(4);
    for chunk in &mut chunks {
        let v0 = b64_val(chunk[0], url_safe).ok_or(Base64Error::InvalidByte(chunk[0]))? as u32;
        let v1 = b64_val(chunk[1], url_safe).ok_or(Base64Error::InvalidByte(chunk[1]))? as u32;
        let v2 = b64_val(chunk[2], url_safe).ok_or(Base64Error::InvalidByte(chunk[2]))? as u32;
        let v3 = b64_val(chunk[3], url_safe).ok_or(Base64Error::InvalidByte(chunk[3]))? as u32;
        let triple = (v0 << 18) | (v1 << 12) | (v2 << 6) | v3;
        out.push(((triple >> 16) & 0xFF) as u8);
        out.push(((triple >> 8) & 0xFF) as u8);
        out.push((triple & 0xFF) as u8);
    }
    let rem = chunks.remainder();
    match rem.len() {
        2 => {
            let v0 = b64_val(rem[0], url_safe).ok_or(Base64Error::InvalidByte(rem[0]))? as u32;
            let v1 = b64_val(rem[1], url_safe).ok_or(Base64Error::InvalidByte(rem[1]))? as u32;
            let triple = (v0 << 18) | (v1 << 12);
            out.push(((triple >> 16) & 0xFF) as u8);
        }
        3 => {
            let v0 = b64_val(rem[0], url_safe).ok_or(Base64Error::InvalidByte(rem[0]))? as u32;
            let v1 = b64_val(rem[1], url_safe).ok_or(Base64Error::InvalidByte(rem[1]))? as u32;
            let v2 = b64_val(rem[2], url_safe).ok_or(Base64Error::InvalidByte(rem[2]))? as u32;
            let triple = (v0 << 18) | (v1 << 12) | (v2 << 6);
            out.push(((triple >> 16) & 0xFF) as u8);
            out.push(((triple >> 8) & 0xFF) as u8);
        }
        _ => {}
    }
    Ok(out)
}

#[inline]
const fn b64_val(b: u8, url_safe: bool) -> Option<u8> {
    match b {
        b'A'..=b'Z' => Some(b - b'A'),
        b'a'..=b'z' => Some(b - b'a' + 26),
        b'0'..=b'9' => Some(b - b'0' + 52),
        b'+' if !url_safe => Some(62),
        b'/' if !url_safe => Some(63),
        b'-' if url_safe => Some(62),
        b'_' if url_safe => Some(63),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{Base64Error, decode, decode_url, encode, encode_url};

    #[test]
    fn base64_std_and_url_roundtrip() {
        assert_eq!(encode(b""), "");
        assert_eq!(encode(b"f"), "Zg==");
        assert_eq!(encode(b"fo"), "Zm8=");
        assert_eq!(encode(b"foo"), "Zm9v");
        assert_eq!(encode(b"foobar"), "Zm9vYmFy");
        assert_eq!(decode("Zm9vYmFy").unwrap(), b"foobar");
        assert_eq!(decode("Zg==").unwrap(), b"f");

        let raw = [0xff, 0xee, 0xdd];
        assert_eq!(encode(raw), "/+7d");
        assert_eq!(encode_url(raw), "_-7d");
        assert_eq!(decode_url("_-7d").unwrap(), raw);
        assert_eq!(decode("a"), Err(Base64Error::InvalidLength));
        assert_eq!(decode("ab-c"), Err(Base64Error::InvalidByte(b'-')));
    }
}
