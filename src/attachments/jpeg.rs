use super::model::{MAX_EDGE_PX, MAX_UPLOAD_BYTES, ValidatedImage};

const MARKER_PREFIX: u8 = 0xFF;
const MARKER_SOI: u8 = 0xD8;
const MARKER_EOI: u8 = 0xD9;
const MARKER_SOS: u8 = 0xDA;
const MARKER_DQT: u8 = 0xDB;
const MARKER_DRI: u8 = 0xDD;
const MARKER_DHT: u8 = 0xC4;
const MARKER_DAC: u8 = 0xCC;
const MARKER_APP0: u8 = 0xE0;
const MARKER_APP1: u8 = 0xE1;
const MARKER_APP2: u8 = 0xE2;
const MARKER_APP14: u8 = 0xEE;
const MARKER_APP15: u8 = 0xEF;
const MARKER_COM: u8 = 0xFE;

const ICC_PROFILE_HEADER: &[u8] = b"ICC_PROFILE\0";
const ADOBE_APP14_HEADER: &[u8] = b"Adobe\0";
const ADOBE_APP14_MIN_LEN: usize = 12;

const INVALID_JPEG_ERROR: &str = "Choose a valid JPEG image.";
const UNSUPPORTED_COLOR_ERROR: &str = "Choose a standard RGB or grayscale JPEG image.";
const OVERSIZED_DIMENSIONS_ERROR: &str = "Attachment dimensions must not exceed 1600x1600 pixels.";
const OVERSIZED_BYTES_ERROR: &str = "Attachment must not exceed 2 MB.";

/// Validates raw bytes as a complete baseline or progressive JPEG, extracts real `width`/`height`
/// from the `SOF` frame header, enforces `1..=1600` pixel bounds, and strips metadata segments that
/// can carry location or personal information (`APP1` EXIF/GPS/XMP, `APP13` IPTC, `COM`, and
/// unrecognized `APPn` segments) while keeping `APP0`, `APP2` ICC profiles, and `APP14` Adobe
/// color-transform markers (FR-AT-01, FR-AT-03, FR-AT-07, NFR-07).
pub fn parse_and_strip(input: &[u8]) -> Result<ValidatedImage, &'static str> {
    if input.len() as u64 > MAX_UPLOAD_BYTES {
        return Err(OVERSIZED_BYTES_ERROR);
    }
    if input.get(..2) != Some(&[MARKER_PREFIX, MARKER_SOI]) {
        return Err(INVALID_JPEG_ERROR);
    }

    let mut output = Vec::with_capacity(input.len());
    output.extend_from_slice(&[MARKER_PREFIX, MARKER_SOI]);

    let mut pos: usize = 2;
    let mut dimensions: Option<(u16, u16)> = None;
    let mut saw_scan = false;

    loop {
        let marker = read_next_marker(input, &mut pos)?;

        if marker == MARKER_EOI {
            let Some((width, height)) = dimensions else {
                return Err(INVALID_JPEG_ERROR);
            };
            if !saw_scan || pos != input.len() {
                return Err(INVALID_JPEG_ERROR);
            }
            output.extend_from_slice(&[MARKER_PREFIX, MARKER_EOI]);
            return Ok(ValidatedImage {
                bytes: output,
                width: i32::from(width),
                height: i32::from(height),
            });
        }

        if is_standalone_marker(marker) || marker == 0x00 || marker == MARKER_SOI {
            return Err(INVALID_JPEG_ERROR);
        }

        let segment = read_segment(input, &mut pos)?;
        let payload = &segment[2..];

        if is_sof_marker(marker) {
            if dimensions.is_some() {
                return Err(INVALID_JPEG_ERROR);
            }
            dimensions = Some(parse_sof_dimensions(segment, payload)?);
            write_segment(&mut output, marker, segment);
        } else if marker == MARKER_SOS {
            if dimensions.is_none() {
                return Err(INVALID_JPEG_ERROR);
            }
            validate_sos_header(segment, payload)?;
            write_segment(&mut output, marker, segment);
            let scan_bytes = read_entropy_scan(input, &mut pos)?;
            output.extend_from_slice(scan_bytes);
            saw_scan = true;
        } else if should_keep_marker(marker, payload) {
            write_segment(&mut output, marker, segment);
        } else if is_strippable_metadata(marker) {
            // Drop EXIF/GPS/XMP/IPTC/COM and unrecognized APPn payloads (NFR-07).
        } else {
            return Err(INVALID_JPEG_ERROR);
        }
    }
}

fn read_next_marker(input: &[u8], pos: &mut usize) -> Result<u8, &'static str> {
    if input.get(*pos).copied() != Some(MARKER_PREFIX) {
        return Err(INVALID_JPEG_ERROR);
    }
    while input.get(*pos).copied() == Some(MARKER_PREFIX) {
        *pos += 1;
    }
    let marker = *input.get(*pos).ok_or(INVALID_JPEG_ERROR)?;
    *pos += 1;
    Ok(marker)
}

fn read_segment<'a>(input: &'a [u8], pos: &mut usize) -> Result<&'a [u8], &'static str> {
    let len_bytes = input.get(*pos..pos.saturating_add(2)).ok_or(INVALID_JPEG_ERROR)?;
    let seg_len = usize::from(u16::from_be_bytes([len_bytes[0], len_bytes[1]]));
    if seg_len < 2 {
        return Err(INVALID_JPEG_ERROR);
    }
    let end = pos.checked_add(seg_len).ok_or(INVALID_JPEG_ERROR)?;
    let segment = input.get(*pos..end).ok_or(INVALID_JPEG_ERROR)?;
    *pos = end;
    Ok(segment)
}

fn parse_sof_dimensions(segment: &[u8], payload: &[u8]) -> Result<(u16, u16), &'static str> {
    if payload.len() < 6 {
        return Err(INVALID_JPEG_ERROR);
    }
    let precision = payload[0];
    // Browsers only decode 8-bit samples; canvas exports are always 8-bit (FR-AT-03).
    if precision != 8 {
        return Err(INVALID_JPEG_ERROR);
    }
    let height = u16::from_be_bytes([payload[1], payload[2]]);
    let width = u16::from_be_bytes([payload[3], payload[4]]);
    let num_components = payload[5];

    if num_components != 1 && num_components != 3 {
        return Err(UNSUPPORTED_COLOR_ERROR);
    }
    let expected_len = 8 + 3 * usize::from(num_components);
    if segment.len() != expected_len {
        return Err(INVALID_JPEG_ERROR);
    }
    if width == 0 || height == 0 {
        return Err(INVALID_JPEG_ERROR);
    }
    if width > MAX_EDGE_PX || height > MAX_EDGE_PX {
        return Err(OVERSIZED_DIMENSIONS_ERROR);
    }

    Ok((width, height))
}

fn validate_sos_header(segment: &[u8], payload: &[u8]) -> Result<(), &'static str> {
    let num_components = *payload.first().ok_or(INVALID_JPEG_ERROR)?;
    if num_components == 0 {
        return Err(INVALID_JPEG_ERROR);
    }
    let expected_len = 6 + 2 * usize::from(num_components);
    if segment.len() != expected_len {
        return Err(INVALID_JPEG_ERROR);
    }
    Ok(())
}

fn read_entropy_scan<'a>(input: &'a [u8], pos: &mut usize) -> Result<&'a [u8], &'static str> {
    let start = *pos;
    let mut cursor = start;

    while cursor < input.len() {
        if input[cursor] != MARKER_PREFIX {
            cursor += 1;
            continue;
        }

        let ff_start = cursor;
        while input.get(cursor).copied() == Some(MARKER_PREFIX) {
            cursor += 1;
        }
        let next = *input.get(cursor).ok_or(INVALID_JPEG_ERROR)?;

        if next == 0x00 {
            // Byte stuffing (`FF 00`) must have a single `FF` prefix.
            if cursor - ff_start != 1 {
                return Err(INVALID_JPEG_ERROR);
            }
            cursor += 1;
        } else if (0xD0..=0xD7).contains(&next) {
            // Restart marker (`RST0..RST7`) stays inside the entropy scan.
            cursor += 1;
        } else {
            // Reached the next top-level marker (EOI or another scan/table marker).
            if ff_start == start {
                return Err(INVALID_JPEG_ERROR);
            }
            *pos = ff_start;
            return Ok(&input[start..ff_start]);
        }
    }

    Err(INVALID_JPEG_ERROR)
}

fn write_segment(output: &mut Vec<u8>, marker: u8, segment: &[u8]) {
    output.push(MARKER_PREFIX);
    output.push(marker);
    output.extend_from_slice(segment);
}

fn is_standalone_marker(marker: u8) -> bool {
    marker == 0x01 || (0xD0..=0xD7).contains(&marker)
}

/// Huffman baseline (`SOF0`), extended sequential (`SOF1`) and progressive (`SOF2`) only: the
/// frame types browsers render and canvas produces. Lossless, hierarchical and arithmetic-coded
/// frames are rejected because a stored receipt would show as a broken image.
fn is_sof_marker(marker: u8) -> bool {
    matches!(marker, 0xC0..=0xC2)
}

fn should_keep_marker(marker: u8, payload: &[u8]) -> bool {
    match marker {
        MARKER_APP0 | MARKER_DQT | MARKER_DHT | MARKER_DAC | MARKER_DRI => true,
        MARKER_APP2 => payload.starts_with(ICC_PROFILE_HEADER),
        MARKER_APP14 => payload.starts_with(ADOBE_APP14_HEADER) && payload.len() >= ADOBE_APP14_MIN_LEN,
        _ => false,
    }
}

fn is_strippable_metadata(marker: u8) -> bool {
    (MARKER_APP1..=MARKER_APP15).contains(&marker) || marker == MARKER_COM
}

#[cfg(test)]
mod tests {
    use super::*;

    fn segment(marker: u8, payload: &[u8]) -> Vec<u8> {
        let len = u16::try_from(payload.len() + 2).expect("segment length fits in u16");
        let mut out = Vec::with_capacity(payload.len() + 4);
        out.push(0xFF);
        out.push(marker);
        out.extend_from_slice(&len.to_be_bytes());
        out.extend_from_slice(payload);
        out
    }

    fn sof_segment(marker: u8, width: u16, height: u16, components: u8) -> Vec<u8> {
        let mut payload = vec![8];
        payload.extend_from_slice(&height.to_be_bytes());
        payload.extend_from_slice(&width.to_be_bytes());
        payload.push(components);
        for id in 1..=components {
            payload.extend_from_slice(&[id, 0x11, 0x00]);
        }
        segment(marker, &payload)
    }

    fn sos_segment(components: u8) -> Vec<u8> {
        let mut payload = vec![components];
        for id in 1..=components {
            payload.extend_from_slice(&[id, 0x00]);
        }
        payload.extend_from_slice(&[0x00, 0x3F, 0x00]);
        segment(MARKER_SOS, &payload)
    }

    fn build_baseline_jpeg(width: u16, height: u16, extra_segments: &[Vec<u8>]) -> Vec<u8> {
        let mut bytes = vec![0xFF, MARKER_SOI];
        bytes.extend_from_slice(&segment(MARKER_APP0, b"JFIF\0\x01\x01\x00\x00\x01\x00\x01\x00\x00"));
        for extra in extra_segments {
            bytes.extend_from_slice(extra);
        }
        bytes.extend_from_slice(&segment(MARKER_DQT, &[0x00; 65]));
        bytes.extend_from_slice(&sof_segment(0xC0, width, height, 3));
        bytes.extend_from_slice(&segment(MARKER_DHT, &[0x00, 0x01, 0x02]));
        bytes.extend_from_slice(&sos_segment(3));
        // Entropy-coded scan data with stuffed 0xFF 0x00 and a restart marker RST0.
        bytes.extend_from_slice(&[0x12, 0x34, 0xFF, 0x00, 0x56, 0xFF, 0xD0, 0x78]);
        bytes.extend_from_slice(&[0xFF, MARKER_EOI]);
        bytes
    }

    #[test]
    fn parses_baseline_jpeg_and_extracts_real_dimensions() {
        let jpeg = build_baseline_jpeg(1600, 1200, &[]);
        let parsed = parse_and_strip(&jpeg).expect("valid baseline JPEG should pass");
        assert_eq!((parsed.width, parsed.height), (1600, 1200));
        assert_eq!(parsed.bytes, jpeg);
    }

    fn jpeg_with_frame(sof_marker: u8, precision: u8) -> Vec<u8> {
        let mut jpeg = vec![0xFF, 0xD8];
        let mut sof = sof_segment(sof_marker, 16, 16, 3);
        sof[4] = precision;
        jpeg.extend_from_slice(&sof);
        jpeg.extend_from_slice(&sos_segment(3));
        jpeg.extend_from_slice(&[0x12, 0x34]);
        jpeg.extend_from_slice(&[0xFF, 0xD9]);
        jpeg
    }

    #[test]
    fn accepts_only_8_bit_frames_that_browsers_render() {
        for marker in [0xC0, 0xC1, 0xC2] {
            assert!(
                parse_and_strip(&jpeg_with_frame(marker, 8)).is_ok(),
                "SOF {marker:#04x} should pass"
            );
        }
        for marker in [0xC3, 0xC5, 0xC6, 0xC7, 0xC9, 0xCA, 0xCB, 0xCD, 0xCE, 0xCF] {
            assert_eq!(
                parse_and_strip(&jpeg_with_frame(marker, 8)).unwrap_err(),
                INVALID_JPEG_ERROR
            );
        }
        assert_eq!(
            parse_and_strip(&jpeg_with_frame(0xC1, 12)).unwrap_err(),
            INVALID_JPEG_ERROR
        );
    }

    #[test]
    fn parses_progressive_multi_scan_jpeg_with_fill_bytes() {
        let mut jpeg = vec![0xFF, MARKER_SOI, 0xFF, 0xFF];
        jpeg.extend_from_slice(&segment(MARKER_APP0, b"JFIF\0\x01\x01\x00\x00\x01\x00\x01\x00\x00"));
        jpeg.extend_from_slice(&sof_segment(0xC2, 800, 600, 3));
        jpeg.extend_from_slice(&segment(MARKER_DRI, &[0x00, 0x10]));
        jpeg.extend_from_slice(&segment(MARKER_DHT, &[0x00, 0x01]));
        jpeg.extend_from_slice(&sos_segment(1));
        jpeg.extend_from_slice(&[0xAA, 0xFF, 0x00, 0xBB]);
        jpeg.extend_from_slice(&segment(MARKER_COM, b"inter-scan comment"));
        jpeg.extend_from_slice(&segment(MARKER_DHT, &[0x10, 0x02]));
        jpeg.extend_from_slice(&sos_segment(1));
        jpeg.extend_from_slice(&[0xCC, 0xDD]);
        jpeg.extend_from_slice(&[0xFF, MARKER_EOI]);

        let parsed = parse_and_strip(&jpeg).expect("progressive JPEG should pass");
        assert_eq!((parsed.width, parsed.height), (800, 600));
        assert!(!parsed.bytes.windows(18).any(|w| w == b"inter-scan comment"));
        // Output stays a valid JPEG when parsed again.
        let reparsed = parse_and_strip(&parsed.bytes).expect("stripped output must remain valid");
        assert_eq!(reparsed.bytes, parsed.bytes);
    }

    #[test]
    fn strips_location_and_personal_metadata_while_keeping_icc_and_adobe_color_markers() {
        let exif_gps = segment(MARKER_APP1, b"Exif\0\0GPSLatitude=13.7563,GPSLongitude=100.5018");
        let xmp = segment(MARKER_APP1, b"http://ns.adobe.com/xap/1.0/\0<x:xmpmeta/>");
        let icc = segment(MARKER_APP2, b"ICC_PROFILE\0\x01\x01DisplayP3");
        let mpf = segment(MARKER_APP2, b"MPF\0secret-thumbnail");
        let iptc = segment(0xED, b"Photoshop 3.0\0IPTC");
        let adobe_ok = segment(MARKER_APP14, b"Adobe\0\x00\x64\x00\x00\x00\x01");
        let adobe_other = segment(MARKER_APP14, b"NotAdobe");
        let comment = segment(MARKER_COM, b"Camera Serial 12345");

        let jpeg = build_baseline_jpeg(
            640,
            480,
            &[exif_gps, xmp, icc, mpf, iptc, adobe_ok, adobe_other, comment],
        );

        let parsed = parse_and_strip(&jpeg).expect("JPEG with metadata should be sanitized");
        assert_eq!((parsed.width, parsed.height), (640, 480));

        // Stripped markers must be completely absent (NFR-07).
        for forbidden in [
            b"Exif".as_slice(),
            b"GPSLatitude",
            b"xmpmeta",
            b"MPF\0",
            b"Photoshop",
            b"NotAdobe",
            b"Camera Serial",
        ] {
            assert!(
                !parsed.bytes.windows(forbidden.len()).any(|w| w == forbidden),
                "expected {:?} to be stripped",
                String::from_utf8_lossy(forbidden)
            );
        }

        // Color-management and JFIF segments must remain intact.
        for preserved in [b"JFIF\0".as_slice(), b"ICC_PROFILE\0", b"Adobe\0"] {
            assert!(
                parsed.bytes.windows(preserved.len()).any(|w| w == preserved),
                "expected {:?} to be preserved",
                String::from_utf8_lossy(preserved)
            );
        }

        // Sanitized output re-parses identically.
        let reparsed = parse_and_strip(&parsed.bytes).expect("sanitized output must stay valid");
        assert_eq!(reparsed.bytes, parsed.bytes);
    }

    #[test]
    fn rejects_non_jpeg_oversized_cmyk_empty_scan_and_trailing_polyglot_inputs() {
        // Non-JPEG formats (PNG, WebP, HTML, empty)
        assert!(parse_and_strip(b"").is_err());
        assert!(parse_and_strip(b"\x89PNG\r\n\x1a\nfake png").is_err());
        assert!(parse_and_strip(b"RIFF\x00\x00\x00\x00WEBP").is_err());
        assert!(parse_and_strip(b"<html><body>not jpeg</body></html>").is_err());

        // Oversized dimensions (> 1600 px on either edge) and 0 dimensions
        assert_eq!(
            parse_and_strip(&build_baseline_jpeg(1601, 800, &[])).unwrap_err(),
            OVERSIZED_DIMENSIONS_ERROR
        );
        assert_eq!(
            parse_and_strip(&build_baseline_jpeg(800, 1601, &[])).unwrap_err(),
            OVERSIZED_DIMENSIONS_ERROR
        );
        assert!(parse_and_strip(&build_baseline_jpeg(0, 400, &[])).is_err());
        assert!(parse_and_strip(&build_baseline_jpeg(400, 0, &[])).is_err());

        // 4-component CMYK rejected
        let mut cmyk = vec![0xFF, MARKER_SOI];
        cmyk.extend_from_slice(&sof_segment(0xC0, 100, 100, 4));
        cmyk.extend_from_slice(&sos_segment(4));
        cmyk.extend_from_slice(&[0x01, 0xFF, MARKER_EOI]);
        assert_eq!(parse_and_strip(&cmyk).unwrap_err(), UNSUPPORTED_COLOR_ERROR);

        // Empty entropy scan (SOS immediately followed by EOI)
        let mut empty_scan = vec![0xFF, MARKER_SOI];
        empty_scan.extend_from_slice(&sof_segment(0xC0, 100, 100, 3));
        empty_scan.extend_from_slice(&sos_segment(3));
        empty_scan.extend_from_slice(&[0xFF, MARKER_EOI]);
        assert!(parse_and_strip(&empty_scan).is_err());

        // Trailing polyglot bytes after EOI
        let mut polyglot = build_baseline_jpeg(100, 100, &[]);
        polyglot.extend_from_slice(b"<script>alert(1)</script>");
        assert!(parse_and_strip(&polyglot).is_err());
    }

    #[test]
    fn truncated_and_corrupted_jpegs_never_panic() {
        let exif = segment(MARKER_APP1, b"Exif\0\0GPS");
        let valid = build_baseline_jpeg(320, 240, &[exif]);

        // Truncating at every single byte offset before the full file must return Err, never panic.
        for len in 0..valid.len() {
            assert!(
                parse_and_strip(&valid[..len]).is_err(),
                "truncated JPEG at len {len} should fail"
            );
        }

        // Single-byte corruptions across the entire file must never panic.
        for idx in 0..valid.len() {
            for replacement in [0x00u8, 0x01, 0xD8, 0xD9, 0xFF] {
                let mut mutated = valid.clone();
                mutated[idx] = replacement;
                let _ = parse_and_strip(&mutated);
            }
        }
    }
}
