//! Reading facts out of media bytes: size, running time, a thumbnail and a
//! difference hash for near-duplicate detection.

pub mod mp4;
pub mod picture;
pub mod webm;

use anyhow::{Context, Result};
use stash_core::{Dimensions, MediaKind};

use crate::MediaError;

/// What probing found. Fields stay `None` where the kind has no such fact
/// or the file does not say.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Facts {
    /// Picture size.
    pub dimensions: Option<Dimensions>,
    /// Running time of a GIF or video, in milliseconds.
    pub duration_ms: Option<u64>,
    /// Difference hash of the (first) picture.
    pub dhash: Option<u64>,
    /// A JPEG thumbnail for the grid.
    pub thumbnail: Option<Vec<u8>>,
}

/// Probes the bytes of an item of `kind`.
pub fn probe(kind: MediaKind, bytes: &[u8]) -> Result<Facts> {
    match kind {
        MediaKind::Still => picture::still(bytes).context("cannot read the picture"),
        MediaKind::Gif => picture::animation(bytes).context("cannot read the GIF"),
        MediaKind::Video => {
            let info = if mp4::is_mp4(bytes) {
                mp4::read(bytes)?
            } else if webm::is_webm(bytes) {
                webm::read(bytes)?
            } else {
                return Err(MediaError::BadContainer {
                    format: "video",
                    reason: "neither MP4 nor WebM",
                }
                .into());
            };
            Ok(Facts {
                dimensions: info.dimensions,
                duration_ms: info.duration_ms,
                ..Facts::default()
            })
        }
        MediaKind::Link => Ok(Facts::default()),
    }
}

/// What a video container says.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct VideoInfo {
    /// Running time.
    pub duration_ms: Option<u64>,
    /// Picture size, upright.
    pub dimensions: Option<Dimensions>,
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;
    use crate::probe::picture::tests::png;

    #[test]
    fn test_probe_still_gives_size_hash_and_thumbnail() -> Result<()> {
        let facts = probe(MediaKind::Still, &png(40, 30)?).context("probe")?;
        assert_eq!(facts.dimensions, Some(Dimensions::new(40, 30)));
        assert!(facts.dhash.is_some());
        assert!(facts.thumbnail.is_some());
        assert_eq!(facts.duration_ms, None);
        Ok(())
    }

    #[test]
    fn test_probe_video_reads_mp4_and_webm_containers() -> Result<()> {
        let mp4 = probe(
            MediaKind::Video,
            include_bytes!("../../tests/fixtures/clip-64x48-1500ms.mp4"),
        )?;
        assert_eq!(mp4.dimensions, Some(Dimensions::new(64, 48)));
        assert_eq!(mp4.duration_ms, Some(1500));
        assert_eq!(mp4.thumbnail, None);
        let webm = probe(
            MediaKind::Video,
            include_bytes!("../../tests/fixtures/clip-48x64-2000ms.webm"),
        )?;
        assert_eq!(webm.dimensions, Some(Dimensions::new(48, 64)));
        assert_eq!(webm.duration_ms, Some(2000));
        Ok(())
    }

    #[test]
    fn test_probe_video_rejects_unknown_containers() {
        let error = probe(MediaKind::Video, b"definitely not a video").err();
        assert!(matches!(
            error.as_ref().and_then(|e| e.downcast_ref::<MediaError>()),
            Some(MediaError::BadContainer {
                format: "video",
                ..
            })
        ));
    }

    #[test]
    fn test_probe_link_has_no_facts() -> Result<()> {
        assert_eq!(probe(MediaKind::Link, b"")?, Facts::default());
        Ok(())
    }
}
