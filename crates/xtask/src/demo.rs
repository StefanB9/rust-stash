//! `cargo xtask demo`: fills a library folder with generated pictures, GIFs
//! and the test clips, through the real import, so the app has something to
//! show before importing exists in the UI.

use std::{io::Cursor, path::Path};

use anyhow::{Context, Result};
use image::{
    Delay, Frame, ImageFormat, Rgba, RgbaImage,
    codecs::gif::{GifEncoder, Repeat},
};
use stash_core::{Library, Timestamp};
use stash_media::{Fs, Outcome, Store, import_file};
use tracing::info;

/// The test clips from stash-media, so the grid shows video tiles too.
const CLIPS: [(&str, &[u8]); 2] = [
    (
        "demo-clip.mp4",
        include_bytes!("../../stash-media/tests/fixtures/clip-64x48-1500ms.mp4"),
    ),
    (
        "demo-clip.webm",
        include_bytes!("../../stash-media/tests/fixtures/clip-48x64-2000ms.webm"),
    ),
];

/// Picture sizes the samples cycle through, at a longest side of 900:
/// portrait, landscape, square, widescreen, tall phone shots and a panorama.
const SHAPES: [(u32, u32); 7] = [
    (800, 600),
    (600, 800),
    (700, 700),
    (900, 506),
    (450, 800),
    (900, 338),
    (600, 900),
];

/// Every seventh sample is a GIF.
const GIF_EVERY: usize = 7;

/// A file to import.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Sample {
    /// Its file name.
    pub(crate) name: String,
    /// Its content.
    pub(crate) bytes: Vec<u8>,
}

/// What a fill did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Report {
    /// Files imported.
    pub(crate) added: usize,
    /// Files already in the library.
    pub(crate) duplicates: usize,
}

/// The longest side of the pictures [`SHAPES`] lists.
const SHAPE_SIDE: u32 = 900;

/// The longest side of the pictures `cargo xtask demo` makes.
pub(crate) const FULL_SIDE: u32 = 900;

/// The size of sample `index` with a longest side of `side`.
fn shape(index: usize, side: u32) -> (u32, u32) {
    let (width, height) = SHAPES[index % SHAPES.len()];
    let scale = |length: u32| (length * side / SHAPE_SIDE).max(1);
    (scale(width), scale(height))
}

/// `count` generated pictures and GIFs whose longest side is `side`
/// pixels, then the clips. The same arguments always give the same bytes,
/// so a second run finds only duplicates.
pub(crate) fn samples(count: usize, side: u32) -> Result<Vec<Sample>> {
    let mut samples = Vec::with_capacity(count + CLIPS.len());
    for index in 0..count {
        let sample = if index % GIF_EVERY == GIF_EVERY - 1 {
            Sample {
                name: format!("demo-{index:03}.gif"),
                bytes: gif(index, side).with_context(|| format!("cannot make GIF {index}"))?,
            }
        } else {
            Sample {
                name: format!("demo-{index:03}.png"),
                bytes: png(index, side).with_context(|| format!("cannot make picture {index}"))?,
            }
        };
        samples.push(sample);
    }
    samples.extend(CLIPS.iter().map(|(name, bytes)| Sample {
        name: (*name).to_owned(),
        bytes: bytes.to_vec(),
    }));
    Ok(samples)
}

/// Imports `samples` into the library of `store`, staging each file in
/// `staging` first since importing moves files. Item `n` is added at
/// `now + n` seconds, so the newest-first order is the sample order reversed.
pub(crate) fn fill<F: Fs>(
    store: &Store<F>,
    staging: &Path,
    samples: &[Sample],
    now: Timestamp,
) -> Result<Report> {
    let mut library: Library = store.load().context("cannot load the library")?;
    let mut report = Report::default();
    for (offset, sample) in (0_i64..).zip(samples) {
        let source = staging.join(&sample.name);
        store
            .fs()
            .write_atomic(&source, &sample.bytes)
            .with_context(|| format!("cannot stage {}", sample.name))?;
        let added = Timestamp(now.0.saturating_add(offset));
        match import_file(store, &mut library, &source, added)
            .with_context(|| format!("cannot import {}", sample.name))?
        {
            Outcome::Added(_) => report.added += 1,
            Outcome::Duplicate { .. } => {
                report.duplicates += 1;
                store
                    .fs()
                    .remove_file(&source)
                    .with_context(|| format!("cannot clean up {}", source.display()))?;
            }
        }
    }
    store.save(&library).context("cannot save the library")?;
    info!(
        added = report.added,
        duplicates = report.duplicates,
        "demo library filled"
    );
    Ok(report)
}

/// A colour from a hue in degrees, fully saturated, at `value` brightness.
fn hue(degrees: u32, value: u8) -> Rgba<u8> {
    let sector = (degrees % 360) / 60;
    let rise = u8::try_from((degrees % 60) * u32::from(value) / 60).unwrap_or(value);
    let fall = value - rise;
    let (r, g, b) = match sector {
        0 => (value, rise, 0),
        1 => (fall, value, 0),
        2 => (0, value, rise),
        3 => (0, fall, value),
        4 => (rise, 0, value),
        _ => (value, 0, fall),
    };
    Rgba([r, g, b, 255])
}

/// The hue of sample `index`: far apart for neighbours.
fn hue_of(index: usize) -> u32 {
    u32::try_from(index % 360).unwrap_or(0) * 47
}

/// Diagonal bands in the sample's hue, light and dark.
fn png(index: usize, side: u32) -> Result<Vec<u8>> {
    let (width, height) = shape(index, side);
    let base = hue_of(index);
    let band = (side / 20).max(2) + u32::try_from(index % 5).unwrap_or(0) * (side / 75).max(1);
    let image = RgbaImage::from_fn(width, height, |x, y| {
        let light = ((x + y) / band) % 2 == 0;
        let shade = u8::try_from(120 + y * 120 / height).unwrap_or(240);
        hue(
            base + if light { 0 } else { 30 },
            if light { shade } else { shade / 2 },
        )
    });
    let mut bytes = Vec::new();
    image
        .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
        .context("cannot encode the PNG")?;
    Ok(bytes)
}

/// A bar sweeping across, so hovering visibly plays it. It moves in 50
/// small steps a second, so choppy playback in the app is the app's fault,
/// not the sample's.
fn gif(index: usize, side: u32) -> Result<Vec<u8>> {
    const FRAMES: u32 = 50;
    /// The bar is a twelfth of the width, wide enough to see at any size.
    const BAR: u32 = 12;
    let (width, height) = ((side * 4 / 9).max(FRAMES), (side / 3).max(1));
    let base = hue_of(index);
    let mut bytes = Vec::new();
    {
        let mut encoder = GifEncoder::new(&mut bytes);
        encoder
            .set_repeat(Repeat::Infinite)
            .context("cannot make the GIF loop")?;
        for frame in 0..FRAMES {
            let bar = frame * width / FRAMES;
            let image = RgbaImage::from_fn(width, height, |x, _| {
                if x >= bar && x < bar + width / BAR {
                    Rgba([255, 255, 255, 255])
                } else {
                    hue(base, 160)
                }
            });
            encoder
                .encode_frame(Frame::from_parts(
                    image,
                    0,
                    0,
                    Delay::from_numer_denom_ms(20, 1),
                ))
                .context("cannot encode a GIF frame")?;
        }
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeSet, path::PathBuf};

    use anyhow::{Context, Result};
    use stash_media::{Fs, Store, fs::mem::MemFs, layout};

    use super::*;

    /// Small pictures keep the tests fast in debug builds.
    const SMALL: u32 = 72;

    #[test]
    fn test_samples_scale_to_the_side() {
        assert_eq!(shape(0, FULL_SIDE), (800, 600));
        assert_eq!(shape(0, 90), (80, 60));
    }

    #[test]
    fn test_gif_sweeps_in_small_quick_steps() -> Result<()> {
        use image::{AnimationDecoder, codecs::gif::GifDecoder};

        let bytes = gif(6, FULL_SIDE)?;
        let frames = GifDecoder::new(Cursor::new(bytes))
            .context("read the GIF")?
            .into_frames()
            .collect_frames()
            .context("decode the GIF")?;
        // 50 steps a second looks like motion; 12 looked like a slideshow.
        assert!(frames.len() >= 48, "{} frames", frames.len());
        for frame in &frames {
            assert_eq!(frame.delay(), Delay::from_numer_denom_ms(20, 1));
        }
        Ok(())
    }

    #[test]
    fn test_samples_has_the_requested_count_plus_the_clips() -> Result<()> {
        let samples = samples(12, SMALL)?;
        assert_eq!(samples.len(), 12 + CLIPS.len());
        Ok(())
    }

    #[test]
    fn test_samples_have_unique_names_and_bytes() -> Result<()> {
        let samples = samples(30, SMALL)?;
        let names: BTreeSet<&str> = samples.iter().map(|s| s.name.as_str()).collect();
        let bytes: BTreeSet<&[u8]> = samples.iter().map(|s| s.bytes.as_slice()).collect();
        assert_eq!(names.len(), samples.len());
        assert_eq!(bytes.len(), samples.len());
        Ok(())
    }

    #[test]
    fn test_samples_mix_kinds_and_shapes() -> Result<()> {
        let samples = samples(30, SMALL)?;
        let extensions: BTreeSet<&str> = samples
            .iter()
            .filter_map(|s| s.name.rsplit_once('.').map(|(_, ext)| ext))
            .collect();
        assert_eq!(extensions, BTreeSet::from(["gif", "mp4", "png", "webm"]));
        let shapes: BTreeSet<(u32, u32)> = (0..30).map(|index| shape(index, FULL_SIDE)).collect();
        assert!(shapes.len() >= 4, "only {} shapes", shapes.len());
        Ok(())
    }

    #[test]
    fn test_samples_are_deterministic() -> Result<()> {
        assert_eq!(samples(8, SMALL)?, samples(8, SMALL)?);
        Ok(())
    }

    #[test]
    fn test_fill_imports_every_sample_and_saves() -> Result<()> {
        let store = Store::new(MemFs::default(), "/lib");
        let staging = PathBuf::from("/staging");
        let samples = samples(6, SMALL)?;
        let report = fill(&store, &staging, &samples, Timestamp(1_000))?;
        assert_eq!(report.added, samples.len());
        assert_eq!(report.duplicates, 0);
        let library = store.load().context("load")?;
        assert_eq!(library.len(), samples.len());
        let still = library
            .items()
            .find(|item| item.file().kind == stash_core::MediaKind::Still)
            .context("no still")?;
        assert!(
            store
                .fs()
                .exists(&layout::thumbnail_path(store.root(), still.id()))
        );
        Ok(())
    }

    #[test]
    fn test_fill_twice_reports_duplicates() -> Result<()> {
        let store = Store::new(MemFs::default(), "/lib");
        let staging = PathBuf::from("/staging");
        let samples = samples(4, SMALL)?;
        fill(&store, &staging, &samples, Timestamp(1_000))?;
        let again = fill(&store, &staging, &samples, Timestamp(2_000))?;
        assert_eq!(again.added, 0);
        assert_eq!(again.duplicates, samples.len());
        assert_eq!(store.load().context("load")?.len(), samples.len());
        Ok(())
    }

    #[test]
    fn test_fill_spaces_out_the_added_times() -> Result<()> {
        let store = Store::new(MemFs::default(), "/lib");
        let samples = samples(5, SMALL)?;
        fill(
            &store,
            &PathBuf::from("/staging"),
            &samples,
            Timestamp(1_000),
        )?;
        let library = store.load().context("load")?;
        let times: BTreeSet<Timestamp> = library.items().map(stash_core::Item::added).collect();
        assert_eq!(times.len(), samples.len());
        Ok(())
    }
}
