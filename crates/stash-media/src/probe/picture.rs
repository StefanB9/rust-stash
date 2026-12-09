//! Stills and GIFs, through the `image` crate.

use std::io::Cursor;

use anyhow::{Context, Result};
use image::{
    AnimationDecoder, DynamicImage, ImageReader,
    codecs::{gif::GifDecoder, jpeg::JpegEncoder},
    imageops::FilterType,
};
use stash_core::Dimensions;

use super::Facts;

/// Height of grid thumbnails: room for justified rows on high-density
/// screens.
pub const THUMBNAIL_HEIGHT: u32 = 400;

/// JPEG quality of thumbnails.
const THUMBNAIL_QUALITY: u8 = 82;

/// Facts about a still image in any supported format.
pub fn still(bytes: &[u8]) -> Result<Facts> {
    let image = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .context("cannot guess the format")?
        .decode()
        .context("cannot decode")?;
    facts_of(&image, None)
}

/// Facts about an animated GIF: the first frame's picture, every frame's
/// delay summed.
pub fn animation(bytes: &[u8]) -> Result<Facts> {
    let decoder = GifDecoder::new(Cursor::new(bytes)).context("not a GIF")?;
    let mut duration_ms = 0_u64;
    let mut first = None;
    for frame in decoder.into_frames() {
        let frame = frame.context("cannot decode a frame")?;
        let (numer, denom) = frame.delay().numer_denom_ms();
        duration_ms += u64::from(numer) / u64::from(denom.max(1));
        if first.is_none() {
            first = Some(DynamicImage::ImageRgba8(frame.into_buffer()));
        }
    }
    let first = first.context("the GIF has no frames")?;
    facts_of(&first, Some(duration_ms))
}

fn facts_of(image: &DynamicImage, duration_ms: Option<u64>) -> Result<Facts> {
    Ok(Facts {
        dimensions: Some(Dimensions::new(image.width(), image.height())),
        duration_ms,
        dhash: Some(dhash(image)),
        thumbnail: Some(thumbnail(image)?),
    })
}

/// The size of a thumbnail of a `width` × `height` picture:
/// [`THUMBNAIL_HEIGHT`] tall, or the original size if smaller.
pub fn thumbnail_size(width: u32, height: u32) -> (u32, u32) {
    let h = height.clamp(1, THUMBNAIL_HEIGHT);
    let w = (u64::from(width) * u64::from(h) + u64::from(height) / 2) / u64::from(height.max(1));
    (u32::try_from(w).unwrap_or(u32::MAX).max(1), h)
}

/// A JPEG thumbnail.
pub fn thumbnail(image: &DynamicImage) -> Result<Vec<u8>> {
    let (w, h) = thumbnail_size(image.width(), image.height());
    let small = if (w, h) == (image.width(), image.height()) {
        image.to_rgb8()
    } else {
        image.resize_exact(w, h, FilterType::Triangle).to_rgb8()
    };
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, THUMBNAIL_QUALITY)
        .encode_image(&small)
        .context("cannot encode the thumbnail")?;
    Ok(out)
}

/// The 64-bit difference hash: the picture shrunk to 9 × 8 grey pixels,
/// one bit per pair of horizontal neighbours (is the left one brighter?).
/// Resizing and recompressing barely change it.
pub fn dhash(image: &DynamicImage) -> u64 {
    let grey = image.resize_exact(9, 8, FilterType::Triangle).to_luma8();
    let mut hash = 0_u64;
    for y in 0..8 {
        for x in 0..8 {
            let left = grey.get_pixel(x, y).0[0];
            let right = grey.get_pixel(x + 1, y).0[0];
            hash = (hash << 1) | u64::from(left > right);
        }
    }
    hash
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::Cursor;

    use anyhow::{Context, Result};
    use image::{Delay, Frame, ImageFormat, Rgba, RgbaImage, codecs::gif::GifEncoder};
    use proptest::prelude::*;

    use super::*;

    /// A PNG of a diagonal gradient.
    pub(crate) fn png(width: u32, height: u32) -> Result<Vec<u8>> {
        let image = RgbaImage::from_fn(width, height, |x, y| {
            let v = u8::try_from(u32::midpoint(
                x * 255 / width.max(1),
                y * 255 / height.max(1),
            ))
            .unwrap_or(0);
            Rgba([v, 255 - v, v / 2, 255])
        });
        let mut bytes = Vec::new();
        image
            .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
            .context("encode png")?;
        Ok(bytes)
    }

    /// A GIF of `frames` frames, each shown for `delay_ms`.
    pub(crate) fn gif(frames: u32, delay_ms: u32) -> Result<Vec<u8>> {
        let mut bytes = Vec::new();
        {
            let mut encoder = GifEncoder::new(&mut bytes);
            for index in 0..frames {
                let shade = u8::try_from(index * 40 % 256).unwrap_or(0);
                let image = RgbaImage::from_pixel(16, 12, Rgba([shade, 0, 0, 255]));
                let delay = Delay::from_numer_denom_ms(delay_ms, 1);
                encoder
                    .encode_frame(Frame::from_parts(image, 0, 0, delay))
                    .context("encode frame")?;
            }
        }
        Ok(bytes)
    }

    #[test]
    fn test_still_reads_size_and_makes_a_jpeg_thumbnail() -> Result<()> {
        let facts = still(&png(1200, 900)?).context("still")?;
        assert_eq!(facts.dimensions, Some(Dimensions::new(1200, 900)));
        let thumb = facts.thumbnail.context("thumbnail")?;
        assert_eq!(&thumb[..2], [0xFF, 0xD8], "JPEG magic");
        let decoded = image::load_from_memory(&thumb).context("decode thumbnail")?;
        assert_eq!((decoded.width(), decoded.height()), (533, THUMBNAIL_HEIGHT));
        Ok(())
    }

    #[test]
    fn test_thumbnail_never_upscales() -> Result<()> {
        let facts = still(&png(80, 60)?)?;
        let decoded = image::load_from_memory(&facts.thumbnail.context("thumb")?)?;
        assert_eq!((decoded.width(), decoded.height()), (80, 60));
        Ok(())
    }

    #[test]
    fn test_still_rejects_garbage() {
        assert!(still(b"not an image").is_err());
    }

    #[test]
    fn test_gif_sums_frame_delays() -> Result<()> {
        let facts = animation(&gif(3, 100)?).context("gif")?;
        assert_eq!(facts.duration_ms, Some(300));
        assert_eq!(facts.dimensions, Some(Dimensions::new(16, 12)));
        assert!(facts.thumbnail.is_some());
        Ok(())
    }

    #[test]
    fn test_dhash_matches_rescaled_copies_and_differs_for_other_pictures() -> Result<()> {
        let big = image::load_from_memory(&png(400, 300)?)?;
        let small = big.resize_exact(200, 150, image::imageops::FilterType::Triangle);
        let flipped = big.fliph();
        let distance = |a: u64, b: u64| (a ^ b).count_ones();
        assert!(distance(dhash(&big), dhash(&small)) <= 6);
        assert!(distance(dhash(&big), dhash(&flipped)) > 6);
        Ok(())
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn test_thumbnail_size_keeps_the_aspect_and_never_upscales(
            width in 1_u32..20_000,
            height in 1_u32..20_000,
        ) {
            let (w, h) = thumbnail_size(width, height);
            prop_assert!(h <= THUMBNAIL_HEIGHT && h <= height && w <= width);
            prop_assert!(w >= 1 && h >= 1);
            let exact = f64::from(width) * f64::from(h) / f64::from(height);
            prop_assert!((f64::from(w) - exact).abs() <= 1.0, "{w}×{h} for {width}×{height}");
        }
    }
}
