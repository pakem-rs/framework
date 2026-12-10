use base64::Engine;

/// Potong header OLE warisan Delphi / VB / MS Access jika membungkus gambar (PNG, JPEG, GIF, WebP, BMP).
/// Mengembalikan irisan byte asli jika tidak ditemukan pembungkus OLE.
pub fn strip_ole_header(bytes: &[u8]) -> &[u8] {
    if has_image_magic(bytes) {
        return bytes;
    }

    let looks_like_ole = bytes.starts_with(&[0x15, 0x1C])
        || contains_subslice(&bytes[..bytes.len().min(256)], b"PBrush")
        || contains_subslice(&bytes[..bytes.len().min(256)], b"Bitmap Image")
        || contains_subslice(&bytes[..bytes.len().min(256)], b"Paint.Picture")
        || contains_subslice(&bytes[..bytes.len().min(256)], b"Package");

    if !looks_like_ole {
        return bytes;
    }

    let scan_limit = bytes.len().min(512);
    for i in 1..scan_limit {
        let slice = &bytes[i..];
        if has_image_magic(slice) {
            return slice;
        }
    }

    bytes
}

fn contains_subslice(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || haystack.len() < needle.len() {
        return false;
    }
    haystack.windows(needle.len()).any(|w| w == needle)
}

fn has_image_magic(data: &[u8]) -> bool {
    if data.starts_with(b"\x89PNG\r\n\x1a\n")
        || data.starts_with(b"\xFF\xD8\xFF")
        || data.starts_with(b"GIF87a")
        || data.starts_with(b"GIF89a")
        || data.starts_with(b"\x00\x00\x01\x00")
        || (data.len() >= 12 && &data[..4] == b"RIFF" && &data[8..12] == b"WEBP")
    {
        return true;
    }
    if data.starts_with(b"BM") && data.len() >= 14 {
        let declared_size = u32::from_le_bytes([data[2], data[3], data[4], data[5]]) as usize;
        if declared_size >= 14 && declared_size <= data.len() + 16 {
            return true;
        }
    }
    false
}

/// Deteksi MIME type gambar dari magic bytes (otomatis memotong header OLE warisan bila ada).
pub fn sniff_mime(bytes: &[u8]) -> &'static str {
    let data = strip_ole_header(bytes);

    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        "image/png"
    } else if data.starts_with(b"\xFF\xD8\xFF") {
        "image/jpeg"
    } else if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
        "image/gif"
    } else if data.len() >= 12 && &data[..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        "image/webp"
    } else if data.starts_with(b"BM") && data.len() >= 14 {
        "image/bmp"
    } else if data.starts_with(b"\x00\x00\x01\x00") {
        "image/x-icon"
    } else if let Ok(text) = std::str::from_utf8(&data[..data.len().min(256)]) {
        let trimmed = text.trim_start();
        if trimmed.starts_with("<svg")
            || (trimmed.starts_with("<?xml") && trimmed.contains("<svg"))
        {
            "image/svg+xml"
        } else {
            "application/octet-stream"
        }
    } else {
        "application/octet-stream"
    }
}

/// Konversi byte gambar menjadi `data:<mime>;base64,...` siap pakai di atribut `src` HTML.
/// Header OLE warisan Delphi/VB otomatis dipotong sebelum encoding.
pub fn data_url(bytes: &[u8]) -> String {
    let clean = strip_ole_header(bytes);
    let mime = sniff_mime(clean);
    let b64 = base64::engine::general_purpose::STANDARD.encode(clean);
    format!("data:{mime};base64,{b64}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniff_mime_detects_png_jpeg_gif_webp_bmp_and_fallback() {
        assert_eq!(sniff_mime(b"\x89PNG\r\n\x1a\n\x00\x00"), "image/png");
        assert_eq!(sniff_mime(b"\xFF\xD8\xFF\xE0"), "image/jpeg");
        assert_eq!(sniff_mime(b"GIF89a\x01\x00"), "image/gif");
        assert_eq!(sniff_mime(b"RIFF\x00\x00\x00\x00WEBP"), "image/webp");
        assert_eq!(sniff_mime(b"BM\x10\x00\x00\x00\x00\x00\x00\x00\x0e\x00\x00\x00\x00\x00"), "image/bmp");
        assert_eq!(sniff_mime(b"unknown-binary"), "application/octet-stream");
    }

    #[test]
    fn strip_ole_header_strips_delphi_vb_prefix_and_builds_data_url() {
        let mut ole = vec![0x15, 0x1C, 0x20, 0x00];
        ole.extend_from_slice(b"Bitmap Image\0\0\0\0");
        ole.extend_from_slice(b"\x89PNG\r\n\x1a\n\x01\x02\x03");

        let stripped = strip_ole_header(&ole);
        assert_eq!(stripped, b"\x89PNG\r\n\x1a\n\x01\x02\x03");
        assert_eq!(sniff_mime(&ole), "image/png");

        let url = data_url(&ole);
        assert!(url.starts_with("data:image/png;base64,"));
    }
}
