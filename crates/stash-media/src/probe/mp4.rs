//! A minimal MP4 / `QuickTime` reader: running time from `moov/mvhd`, picture
//! size from the first video track's `tkhd`, turned upright when the track
//! is rotated a quarter turn.

use anyhow::Result;
use stash_core::Dimensions;

use super::VideoInfo;
use crate::MediaError;

/// Whether the bytes start like an MP4 or `QuickTime` file.
pub fn is_mp4(bytes: &[u8]) -> bool {
    bytes.get(4..8) == Some(b"ftyp")
}

/// Reads running time and picture size.
pub fn read(bytes: &[u8]) -> Result<VideoInfo> {
    let moov = children(bytes)
        .find(|b| &b.kind == b"moov")
        .ok_or(MediaError::BadContainer {
            format: "MP4",
            reason: "no moov box",
        })?;
    let duration_ms = children(moov.body)
        .find(|b| &b.kind == b"mvhd")
        .and_then(|mvhd| duration_ms(mvhd.body));
    let dimensions = children(moov.body)
        .filter(|b| &b.kind == b"trak")
        .filter_map(|trak| children(trak.body).find(|b| &b.kind == b"tkhd"))
        .find_map(|tkhd| upright_size(tkhd.body));
    Ok(VideoInfo {
        duration_ms,
        dimensions,
    })
}

/// One box: its four-letter type and its body.
struct Mp4Box<'a> {
    kind: [u8; 4],
    body: &'a [u8],
}

/// The boxes laid end to end in `data`; stops at the first malformed one.
fn children(data: &[u8]) -> impl Iterator<Item = Mp4Box<'_>> {
    let mut rest = data;
    std::iter::from_fn(move || {
        let size = u64::from(be_u32(rest, 0)?);
        let kind: [u8; 4] = rest.get(4..8)?.try_into().ok()?;
        let (header, total) = match size {
            0 => (8, rest.len() as u64),
            1 => (16, be_u64(rest, 8)?),
            _ => (8, size),
        };
        let total = usize::try_from(total).ok()?;
        if total < header || total > rest.len() {
            rest = &[];
            return None;
        }
        let body = rest.get(header..total)?;
        rest = rest.get(total..)?;
        Some(Mp4Box { kind, body })
    })
}

/// `mvhd`: duration over timescale, in milliseconds.
fn duration_ms(mvhd: &[u8]) -> Option<u64> {
    let (timescale, duration) = match *mvhd.first()? {
        1 => (be_u32(mvhd, 20)?, be_u64(mvhd, 24)?),
        _ => (be_u32(mvhd, 12)?, u64::from(be_u32(mvhd, 16)?)),
    };
    // All ones means "unknown" (fragmented files).
    if timescale == 0 || duration == u64::MAX || duration == u64::from(u32::MAX) {
        return None;
    }
    let ms = u128::from(duration) * 1000 / u128::from(timescale);
    u64::try_from(ms).ok()
}

/// `tkhd`: the track's size, swapped when its matrix turns it a quarter.
fn upright_size(tkhd: &[u8]) -> Option<Dimensions> {
    let matrix = match *tkhd.first()? {
        1 => 52,
        _ => 40,
    };
    let a = be_u32(tkhd, matrix)?;
    let b = be_u32(tkhd, matrix + 4)?;
    let width = be_u32(tkhd, matrix + 36)? >> 16;
    let height = be_u32(tkhd, matrix + 40)? >> 16;
    if width == 0 || height == 0 {
        return None;
    }
    let quarter_turn = a == 0 && b != 0;
    Some(if quarter_turn {
        Dimensions::new(height, width)
    } else {
        Dimensions::new(width, height)
    })
}

fn be_u32(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

fn be_u64(data: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_be_bytes(data.get(at..at + 8)?.try_into().ok()?))
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};
    use proptest::prelude::*;

    use super::*;

    fn boxed(kind: [u8; 4], body: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(body.len() + 8);
        let size = u32::try_from(body.len() + 8).unwrap_or(u32::MAX);
        out.extend_from_slice(&size.to_be_bytes());
        out.extend_from_slice(&kind);
        out.extend_from_slice(body);
        out
    }

    fn mvhd_v0(timescale: u32, duration: u32) -> Vec<u8> {
        let mut body = vec![0_u8; 4 + 8];
        body.extend_from_slice(&timescale.to_be_bytes());
        body.extend_from_slice(&duration.to_be_bytes());
        body.extend_from_slice(&[0; 80]);
        boxed(*b"mvhd", &body)
    }

    fn mvhd_v1(timescale: u32, duration: u64) -> Vec<u8> {
        let mut body = vec![1_u8, 0, 0, 0];
        body.extend_from_slice(&[0; 16]);
        body.extend_from_slice(&timescale.to_be_bytes());
        body.extend_from_slice(&duration.to_be_bytes());
        body.extend_from_slice(&[0; 80]);
        boxed(*b"mvhd", &body)
    }

    /// A v0 `tkhd` with the given 2×2 matrix part (16.16 fixed) and size.
    fn tkhd(width: u32, height: u32, matrix_ab: (i32, i32)) -> Vec<u8> {
        let mut body = vec![0_u8; 4 + 4 + 4 + 4 + 4 + 4 + 8 + 2 + 2 + 2 + 2];
        let mut matrix = [0_i32; 9];
        matrix[0] = matrix_ab.0;
        matrix[1] = matrix_ab.1;
        matrix[3] = -matrix_ab.1;
        matrix[4] = matrix_ab.0;
        matrix[8] = 0x4000_0000;
        for value in matrix {
            body.extend_from_slice(&value.to_be_bytes());
        }
        body.extend_from_slice(&(width << 16).to_be_bytes());
        body.extend_from_slice(&(height << 16).to_be_bytes());
        boxed(*b"tkhd", &body)
    }

    fn file(moov_children: &[Vec<u8>]) -> Vec<u8> {
        let mut out = boxed(*b"ftyp", b"isom\0\0\0\0isom");
        out.extend(boxed(*b"mdat", &[0; 32]));
        out.extend(boxed(*b"moov", &moov_children.concat()));
        out
    }

    const UPRIGHT: (i32, i32) = (0x0001_0000, 0);
    const QUARTER_TURN: (i32, i32) = (0, 0x0001_0000);

    #[test]
    fn test_read_takes_duration_and_size() -> Result<()> {
        let bytes = file(&[
            mvhd_v0(1000, 2500),
            boxed(*b"trak", &tkhd(640, 360, UPRIGHT)),
        ]);
        let info = read(&bytes).context("read")?;
        assert_eq!(info.duration_ms, Some(2500));
        assert_eq!(info.dimensions, Some(Dimensions::new(640, 360)));
        Ok(())
    }

    #[test]
    fn test_read_handles_version_1_and_other_timescales() -> Result<()> {
        let bytes = file(&[mvhd_v1(90_000, 270_000)]);
        let info = read(&bytes)?;
        assert_eq!(info.duration_ms, Some(3000));
        assert_eq!(info.dimensions, None);
        Ok(())
    }

    #[test]
    fn test_read_turns_rotated_tracks_upright() -> Result<()> {
        let bytes = file(&[
            mvhd_v0(1000, 1),
            boxed(*b"trak", &tkhd(1920, 1080, QUARTER_TURN)),
        ]);
        assert_eq!(read(&bytes)?.dimensions, Some(Dimensions::new(1080, 1920)));
        Ok(())
    }

    #[test]
    fn test_read_skips_audio_tracks_without_size() -> Result<()> {
        let bytes = file(&[
            mvhd_v0(1000, 1),
            boxed(*b"trak", &tkhd(0, 0, UPRIGHT)),
            boxed(*b"trak", &tkhd(320, 240, UPRIGHT)),
        ]);
        assert_eq!(read(&bytes)?.dimensions, Some(Dimensions::new(320, 240)));
        Ok(())
    }

    #[test]
    fn test_read_reads_a_real_file() -> Result<()> {
        let info = read(include_bytes!("../../tests/fixtures/clip-64x48-1500ms.mp4"))?;
        assert_eq!(info.duration_ms, Some(1500));
        assert_eq!(info.dimensions, Some(Dimensions::new(64, 48)));
        Ok(())
    }

    #[test]
    fn test_read_rejects_files_without_moov() {
        let mut bytes = boxed(*b"ftyp", b"isom");
        bytes.extend(boxed(*b"mdat", &[0; 4]));
        let error = read(&bytes).err();
        assert!(matches!(
            error.as_ref().and_then(|e| e.downcast_ref::<MediaError>()),
            Some(MediaError::BadContainer {
                format: "MP4",
                reason: "no moov box"
            })
        ));
    }

    #[test]
    fn test_is_mp4_sniffs_ftyp() {
        assert!(is_mp4(&boxed(*b"ftyp", b"isom")));
        assert!(!is_mp4(b"\x1a\x45\xdf\xa3"));
        assert!(!is_mp4(b""));
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn test_read_never_panics_on_garbage(bytes in proptest::collection::vec(any::<u8>(), 0..300)) {
            let _ = read(&bytes);
        }

        #[test]
        fn test_read_never_panics_on_damaged_files(cut in 0_usize..400, flip in 0_usize..400) {
            let mut bytes = file(&[mvhd_v0(1000, 2500), boxed(*b"trak", &tkhd(640, 360, UPRIGHT))]);
            if let Some(byte) = bytes.get_mut(flip) {
                *byte ^= 0xFF;
            }
            bytes.truncate(cut);
            let _ = read(&bytes);
        }
    }
}
