//! A minimal `WebM` / Matroska reader: running time from `Segment/Info`,
//! picture size from the first `Tracks/TrackEntry/Video`.

use anyhow::Result;
use stash_core::Dimensions;

use super::VideoInfo;
use crate::MediaError;

const EBML: u32 = 0x1A45_DFA3;
const SEGMENT: u32 = 0x1853_8067;
const INFO: u32 = 0x1549_A966;
const TIMECODE_SCALE: u32 = 0x2A_D7B1;
const DURATION: u32 = 0x4489;
const TRACKS: u32 = 0x1654_AE6B;
const TRACK_ENTRY: u32 = 0xAE;
const VIDEO: u32 = 0xE0;
const PIXEL_WIDTH: u32 = 0xB0;
const PIXEL_HEIGHT: u32 = 0xBA;

/// Nanoseconds per timecode unit when `Info` does not say.
const DEFAULT_TIMECODE_SCALE: u64 = 1_000_000;

/// Whether the bytes start with the EBML magic.
pub fn is_webm(bytes: &[u8]) -> bool {
    bytes.starts_with(&EBML.to_be_bytes())
}

/// Reads running time and picture size.
pub fn read(bytes: &[u8]) -> Result<VideoInfo> {
    let segment = elements(bytes)
        .find(|e| e.id == SEGMENT)
        .ok_or(MediaError::BadContainer {
            format: "WebM",
            reason: "no segment",
        })?;
    let mut info = VideoInfo::default();
    for element in elements(segment.body) {
        match element.id {
            INFO => info.duration_ms = duration_ms(element.body),
            TRACKS => info.dimensions = video_size(element.body),
            _ => {}
        }
        if info.duration_ms.is_some() && info.dimensions.is_some() {
            break;
        }
    }
    Ok(info)
}

/// `Info`: duration times timecode scale, in milliseconds.
fn duration_ms(info: &[u8]) -> Option<u64> {
    let mut scale = DEFAULT_TIMECODE_SCALE;
    let mut duration = None;
    for element in elements(info) {
        match element.id {
            TIMECODE_SCALE => scale = uint(element.body)?,
            DURATION => duration = float(element.body),
            _ => {}
        }
    }
    // SAFETY: lossy by design; a millisecond count needs no more precision
    // than an f64 of the timecode scale gives.
    #[allow(clippy::cast_precision_loss)]
    let ms = duration? * scale as f64 / 1e6;
    if !ms.is_finite() || ms < 0.0 || ms > 1e15 {
        return None;
    }
    // SAFETY: `ms` is finite, non-negative and below 2^53 here.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let rounded = ms.round() as u64;
    Some(rounded)
}

/// `Tracks`: the size of the first track that has a `Video` element.
fn video_size(tracks: &[u8]) -> Option<Dimensions> {
    elements(tracks)
        .filter(|e| e.id == TRACK_ENTRY)
        .filter_map(|entry| elements(entry.body).find(|e| e.id == VIDEO))
        .find_map(|video| {
            let mut width = None;
            let mut height = None;
            for element in elements(video.body) {
                match element.id {
                    PIXEL_WIDTH => width = uint(element.body),
                    PIXEL_HEIGHT => height = uint(element.body),
                    _ => {}
                }
            }
            let width = u32::try_from(width?).ok()?;
            let height = u32::try_from(height?).ok()?;
            (width > 0 && height > 0).then(|| Dimensions::new(width, height))
        })
}

/// One EBML element: its id (marker bits kept) and its body.
struct Element<'a> {
    id: u32,
    body: &'a [u8],
}

/// The elements laid end to end in `data`. An element of unknown size, or
/// one cut short, runs to the end of `data`.
fn elements(data: &[u8]) -> impl Iterator<Item = Element<'_>> {
    let mut rest = data;
    std::iter::from_fn(move || {
        let (id, id_len) = read_id(rest)?;
        let (size, size_len) = read_size(rest.get(id_len..)?)?;
        let start = id_len + size_len;
        let available = rest.len().checked_sub(start)?;
        let length = size.map_or(available, |size| {
            usize::try_from(size).map_or(available, |size| size.min(available))
        });
        let body = rest.get(start..start + length)?;
        rest = rest.get(start + length..)?;
        Some(Element { id, body })
    })
}

/// The length of a variable-length integer from its first byte: one more
/// than the number of leading zero bits.
fn vint_length(data: &[u8], max: usize) -> Option<(&[u8], usize)> {
    let length = usize::try_from(data.first()?.leading_zeros()).ok()? + 1;
    if length > max {
        return None;
    }
    Some((data.get(..length)?, length))
}

/// An element id: 1 to 4 bytes, marker bit kept (as ids are written).
fn read_id(data: &[u8]) -> Option<(u32, usize)> {
    let (bytes, length) = vint_length(data, 4)?;
    let id = bytes
        .iter()
        .fold(0_u32, |acc, &b| (acc << 8) | u32::from(b));
    Some((id, length))
}

/// An element size: 1 to 8 bytes, marker bit removed; all value bits set
/// means "unknown" (`None`).
fn read_size(data: &[u8]) -> Option<(Option<u64>, usize)> {
    let (bytes, length) = vint_length(data, 8)?;
    let raw = bytes
        .iter()
        .fold(0_u64, |acc, &b| (acc << 8) | u64::from(b));
    let all_ones = (1_u64 << (7 * length)) - 1;
    let value = raw & all_ones;
    Some(((value != all_ones).then_some(value), length))
}

fn uint(body: &[u8]) -> Option<u64> {
    if body.len() > 8 {
        return None;
    }
    Some(body.iter().fold(0_u64, |acc, &b| (acc << 8) | u64::from(b)))
}

fn float(body: &[u8]) -> Option<f64> {
    match body.len() {
        4 => Some(f64::from(f32::from_be_bytes(body.try_into().ok()?))),
        8 => Some(f64::from_be_bytes(body.try_into().ok()?)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};
    use proptest::prelude::*;

    use super::*;

    /// An element with a 1-byte size (bodies under 127 bytes).
    fn element(id: &[u8], body: &[u8]) -> Vec<u8> {
        let mut out = id.to_vec();
        out.push(0x80 | u8::try_from(body.len()).unwrap_or(0x7F));
        out.extend_from_slice(body);
        out
    }

    fn file(segment: &[Vec<u8>], unknown_size: bool) -> Vec<u8> {
        let mut out = element(&[0x1A, 0x45, 0xDF, 0xA3], &element(&[0x42, 0x82], b"webm"));
        out.extend_from_slice(&[0x18, 0x53, 0x80, 0x67]);
        let body = segment.concat();
        if unknown_size {
            out.push(0xFF);
        } else {
            out.extend_from_slice(&[0x40, u8::try_from(body.len()).unwrap_or(0)]);
        }
        out.extend(body);
        out
    }

    fn info(scale: Option<u32>, duration: f64) -> Vec<u8> {
        let mut body = Vec::new();
        if let Some(scale) = scale {
            body.extend(element(&[0x2A, 0xD7, 0xB1], &scale.to_be_bytes()));
        }
        body.extend(element(&[0x44, 0x89], &duration.to_be_bytes()));
        element(&[0x15, 0x49, 0xA9, 0x66], &body)
    }

    fn tracks(width: u16, height: u16) -> Vec<u8> {
        let video = element(
            &[0xE0],
            &[
                element(&[0xB0], &width.to_be_bytes()),
                element(&[0xBA], &height.to_be_bytes()),
            ]
            .concat(),
        );
        let entry = element(&[0xAE], &[element(&[0xD7], &[1]), video].concat());
        element(&[0x16, 0x54, 0xAE, 0x6B], &entry)
    }

    #[test]
    fn test_read_takes_duration_and_size() -> Result<()> {
        let bytes = file(&[info(Some(1_000_000), 4321.0), tracks(720, 1280)], false);
        let found = read(&bytes).context("read")?;
        assert_eq!(found.duration_ms, Some(4321));
        assert_eq!(found.dimensions, Some(Dimensions::new(720, 1280)));
        Ok(())
    }

    #[test]
    fn test_read_defaults_the_timecode_scale_and_handles_unknown_sizes() -> Result<()> {
        let bytes = file(&[info(None, 1500.0), tracks(64, 48)], true);
        let found = read(&bytes)?;
        assert_eq!(found.duration_ms, Some(1500));
        assert_eq!(found.dimensions, Some(Dimensions::new(64, 48)));
        Ok(())
    }

    #[test]
    fn test_read_applies_other_timecode_scales() -> Result<()> {
        let bytes = file(&[info(Some(1_000), 2_000_000.0)], false);
        assert_eq!(read(&bytes)?.duration_ms, Some(2000));
        Ok(())
    }

    #[test]
    fn test_read_reads_a_real_file() -> Result<()> {
        let found = read(include_bytes!(
            "../../tests/fixtures/clip-48x64-2000ms.webm"
        ))?;
        assert_eq!(found.duration_ms, Some(2000));
        assert_eq!(found.dimensions, Some(Dimensions::new(48, 64)));
        Ok(())
    }

    #[test]
    fn test_read_rejects_files_without_a_segment() {
        let bytes = element(&[0x1A, 0x45, 0xDF, 0xA3], b"");
        let error = read(&bytes).err();
        assert!(matches!(
            error.as_ref().and_then(|e| e.downcast_ref::<MediaError>()),
            Some(MediaError::BadContainer {
                format: "WebM",
                reason: "no segment"
            })
        ));
    }

    #[test]
    fn test_is_webm_sniffs_the_ebml_magic() {
        assert!(is_webm(&[0x1A, 0x45, 0xDF, 0xA3, 0x80]));
        assert!(!is_webm(b"\0\0\0\x18ftyp"));
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn test_read_never_panics_on_garbage(bytes in proptest::collection::vec(any::<u8>(), 0..300)) {
            let _ = read(&bytes);
        }

        #[test]
        fn test_read_never_panics_on_damaged_files(cut in 0_usize..120, flip in 0_usize..120) {
            let mut bytes = file(&[info(Some(1_000_000), 4321.0), tracks(720, 1280)], false);
            if let Some(byte) = bytes.get_mut(flip) {
                *byte ^= 0xFF;
            }
            bytes.truncate(cut);
            let _ = read(&bytes);
        }
    }
}
