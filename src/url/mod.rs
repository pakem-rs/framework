//! Codec URL mandiri Pakem: RFC 3986 percent-encoding dan RFC 4648 Base64URL tanpa padding.
//! Pakem's standalone URL codec: RFC 3986 percent-encoding and unpadded Base64URL tokens.
//!
//! Catatan keamanan / Security note:
//! `token_encode` adalah **encoding**, bukan enkripsi. Selalu lakukan cek otorisasi sebelum
//! mengakses data berdasarkan hasil `token_decode`.

use std::fmt;

#[cfg(test)]
mod tests;

const B64URL_TABLE: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
const HEX_UPPER: &[u8; 16] = b"0123456789ABCDEF";

/// Error saat melakukan decode percent-encoding atau Base64URL token.
///
/// Error returned when decoding percent-encoded strings or Base64URL tokens fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UrlCodecError {
    /// Urutan `%XX` tidak lengkap atau bukan karakter hex valid. / Invalid `%XX` escape sequence.
    InvalidPercentEscape,
    /// Panjang token Base64URL tidak valid (mis. sisa 1 karakter). / Invalid Base64URL length.
    InvalidTokenLength,
    /// Terdapat karakter di luar alfabet Base64URL. / Unexpected character outside Base64URL alphabet.
    InvalidTokenByte(u8),
    /// Byte hasil decode bukan UTF-8 valid. / Decoded bytes are not valid UTF-8.
    InvalidUtf8,
}

impl fmt::Display for UrlCodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPercentEscape => write!(f, "Urutan percent-encoding tidak valid"),
            Self::InvalidTokenLength => write!(f, "Panjang token URL tidak valid"),
            Self::InvalidTokenByte(b) => write!(f, "Karakter token URL tidak valid: 0x{b:02X}"),
            Self::InvalidUtf8 => write!(f, "Hasil decode bukan UTF-8 valid"),
        }
    }
}

impl std::error::Error for UrlCodecError {}

/// Encode teks memakai RFC 3986 (hanya `A-Z a-z 0-9 - . _ ~` yang dibiarkan mentah; spasi jadi `%20`).
///
/// Percent-encodes text per RFC 3986 (unreserved chars stay raw; spaces become `%20`).
pub fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for &byte in input.as_bytes() {
        if is_unreserved(byte) {
            out.push(byte as char);
        } else {
            out.push('%');
            out.push(HEX_UPPER[(byte >> 4) as usize] as char);
            out.push(HEX_UPPER[(byte & 0x0F) as usize] as char);
        }
    }
    out
}

/// Decode teks percent-encoded secara ketat. Karakter `+` tetap dipertahankan sebagai `+` (aman untuk path).
///
/// Strictly decodes percent-encoded text. Literal `+` stays `+` (safe for path segments).
pub fn percent_decode(input: &str) -> Result<String, UrlCodecError> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err(UrlCodecError::InvalidPercentEscape);
            }
            let hi = hex_val(bytes[i + 1]).ok_or(UrlCodecError::InvalidPercentEscape)?;
            let lo = hex_val(bytes[i + 2]).ok_or(UrlCodecError::InvalidPercentEscape)?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }

    String::from_utf8(out).map_err(|_| UrlCodecError::InvalidUtf8)
}

/// Encode teks menjadi token URL-safe (Base64URL tanpa padding `=`) agar bebas karakter `/`, `+`, `?`, `#`, `%`.
///
/// Encodes text into an unpadded Base64URL token free of `/`, `+`, `?`, `#`, `%`.
pub fn token_encode(input: &str) -> String {
    let bytes = input.as_bytes();
    if bytes.is_empty() {
        return String::new();
    }

    let mut out = String::with_capacity((bytes.len() * 4).div_ceil(3));
    let mut chunks = bytes.chunks_exact(3);

    for chunk in &mut chunks {
        let triple = ((chunk[0] as u32) << 16) | ((chunk[1] as u32) << 8) | (chunk[2] as u32);
        out.push(B64URL_TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(B64URL_TABLE[((triple >> 12) & 0x3F) as usize] as char);
        out.push(B64URL_TABLE[((triple >> 6) & 0x3F) as usize] as char);
        out.push(B64URL_TABLE[(triple & 0x3F) as usize] as char);
    }

    let rem = chunks.remainder();
    match rem.len() {
        1 => {
            let b0 = rem[0] as u32;
            out.push(B64URL_TABLE[(b0 >> 2) as usize] as char);
            out.push(B64URL_TABLE[((b0 & 0x03) << 4) as usize] as char);
        }
        2 => {
            let b0 = rem[0] as u32;
            let b1 = rem[1] as u32;
            out.push(B64URL_TABLE[(b0 >> 2) as usize] as char);
            out.push(B64URL_TABLE[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
            out.push(B64URL_TABLE[((b1 & 0x0F) << 2) as usize] as char);
        }
        _ => {}
    }

    out
}

/// Decode token Base64URL tanpa padding (juga mengizinkan `=` di akhir bila dikirim klien eksternal).
///
/// Strictly decodes a Base64URL token (accepts optional trailing `=` padding).
pub fn token_decode(input: &str) -> Result<String, UrlCodecError> {
    let trimmed = input.trim().trim_end_matches('=');
    if trimmed.is_empty() {
        return Ok(String::new());
    }

    let bytes = trimmed.as_bytes();
    if bytes.len() % 4 == 1 {
        return Err(UrlCodecError::InvalidTokenLength);
    }

    let mut out = Vec::with_capacity((bytes.len() * 3) / 4);
    let mut chunks = bytes.chunks_exact(4);

    for chunk in &mut chunks {
        let v0 = b64url_val(chunk[0]).ok_or(UrlCodecError::InvalidTokenByte(chunk[0]))? as u32;
        let v1 = b64url_val(chunk[1]).ok_or(UrlCodecError::InvalidTokenByte(chunk[1]))? as u32;
        let v2 = b64url_val(chunk[2]).ok_or(UrlCodecError::InvalidTokenByte(chunk[2]))? as u32;
        let v3 = b64url_val(chunk[3]).ok_or(UrlCodecError::InvalidTokenByte(chunk[3]))? as u32;
        let triple = (v0 << 18) | (v1 << 12) | (v2 << 6) | v3;
        out.push(((triple >> 16) & 0xFF) as u8);
        out.push(((triple >> 8) & 0xFF) as u8);
        out.push((triple & 0xFF) as u8);
    }

    let rem = chunks.remainder();
    match rem.len() {
        2 => {
            let v0 = b64url_val(rem[0]).ok_or(UrlCodecError::InvalidTokenByte(rem[0]))? as u32;
            let v1 = b64url_val(rem[1]).ok_or(UrlCodecError::InvalidTokenByte(rem[1]))? as u32;
            let triple = (v0 << 18) | (v1 << 12);
            out.push(((triple >> 16) & 0xFF) as u8);
        }
        3 => {
            let v0 = b64url_val(rem[0]).ok_or(UrlCodecError::InvalidTokenByte(rem[0]))? as u32;
            let v1 = b64url_val(rem[1]).ok_or(UrlCodecError::InvalidTokenByte(rem[1]))? as u32;
            let v2 = b64url_val(rem[2]).ok_or(UrlCodecError::InvalidTokenByte(rem[2]))? as u32;
            let triple = (v0 << 18) | (v1 << 12) | (v2 << 6);
            out.push(((triple >> 16) & 0xFF) as u8);
            out.push(((triple >> 8) & 0xFF) as u8);
        }
        _ => {}
    }

    String::from_utf8(out).map_err(|_| UrlCodecError::InvalidUtf8)
}

/// Helper kompatibilitas mundur: decode token Base64URL, atau kembalikan teks asli bila gagal decode
/// (mis. URL lama yang masih mengandung `/` atau nomor mentah seperti `SPJ/2026/11/160`).
///
/// Backward-compatibility helper: decodes a Base64URL token, falling back to the raw trimmed string
/// if decoding fails (e.g. legacy raw IDs like `SPJ/2026/11/160`).
pub fn decode_token_or_raw(input: &str) -> String {
    let trimmed = input.trim();
    if trimmed.contains('/') {
        return trimmed.to_string();
    }
    token_decode(trimmed).unwrap_or_else(|_| trimmed.to_string())
}

#[inline]
fn is_unreserved(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~')
}

#[inline]
fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[inline]
fn b64url_val(b: u8) -> Option<u8> {
    match b {
        b'A'..=b'Z' => Some(b - b'A'),
        b'a'..=b'z' => Some(b - b'a' + 26),
        b'0'..=b'9' => Some(b - b'0' + 52),
        b'-' => Some(62),
        b'_' => Some(63),
        _ => None,
    }
}
