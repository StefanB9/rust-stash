//! A still turned into what the Windows clipboard holds for a picture: a
//! bitmap that every program can paste, and a PNG that keeps transparency
//! for the programs that look for one (browsers, chat apps).

use std::io::Cursor;

use anyhow::{Context, Result};
use image::{
    DynamicImage, ExtendedColorType, ImageDecoder, ImageEncoder, ImageReader, Rgb, RgbImage,
    RgbaImage,
    codecs::{
        bmp::BmpEncoder,
        png::{CompressionType, FilterType, PngEncoder},
    },
};

/// A picture ready for the clipboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pasteable {
    /// A BMP file: 24-bit, no alpha, transparent parts on white.
    pub bitmap: Vec<u8>,
    /// A PNG file with the original's transparency.
    pub png: Vec<u8>,
}

/// Decodes a still (JPEG, PNG, WebP or a GIF's first frame), turns it the
/// way its EXIF orientation says, and encodes it for the clipboard.
pub fn pasteable(bytes: &[u8]) -> Result<Pasteable> {
    let mut decoder = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .context("cannot guess the format")?
        .into_decoder()
        .context("cannot read the picture")?;
    let orientation = decoder
        .orientation()
        .context("cannot read the orientation")?;
    let mut image = DynamicImage::from_decoder(decoder).context("cannot decode")?;
    image.apply_orientation(orientation);
    let (width, height) = (image.width(), image.height());

    let (png, flat) = if image.color().has_alpha() {
        let rgba = image.into_rgba8();
        (
            png_of(rgba.as_raw(), width, height, ExtendedColorType::Rgba8)?,
            on_white(&rgba),
        )
    } else {
        let rgb = image.into_rgb8();
        (
            png_of(rgb.as_raw(), width, height, ExtendedColorType::Rgb8)?,
            rgb,
        )
    };

    // 54 header bytes, then rows padded to whole 4-byte words.
    let row = (u64::from(width) * 3).div_ceil(4) * 4;
    let size = usize::try_from(54 + row * u64::from(height)).unwrap_or(0);
    let mut bitmap = Vec::with_capacity(size);
    BmpEncoder::new(&mut bitmap)
        .write_image(flat.as_raw(), width, height, ExtendedColorType::Rgb8)
        .context("cannot encode the bitmap")?;
    Ok(Pasteable { bitmap, png })
}

/// Fast compression: the PNG lives only on the clipboard, and a large
/// photo must not keep the user waiting.
fn png_of(pixels: &[u8], width: u32, height: u32, color: ExtendedColorType) -> Result<Vec<u8>> {
    let mut png = Vec::new();
    PngEncoder::new_with_quality(&mut png, CompressionType::Fast, FilterType::Adaptive)
        .write_image(pixels, width, height, color)
        .context("cannot encode the PNG")?;
    Ok(png)
}

/// `image` laid on white: what a picture without transparency shows.
pub fn on_white(image: &RgbaImage) -> RgbImage {
    RgbImage::from_fn(image.width(), image.height(), |x, y| {
        let [r, g, b, a] = image.get_pixel(x, y).0;
        let alpha = u16::from(a);
        let blend = |channel: u8| {
            let blended = (u16::from(channel) * alpha + 255 * (255 - alpha) + 127) / 255;
            // SAFETY: a weighted mean of two bytes is a byte.
            #[allow(clippy::cast_possible_truncation)]
            let byte = blended as u8;
            byte
        };
        Rgb([blend(r), blend(g), blend(b)])
    })
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use anyhow::{Context, Result};
    use image::{ImageFormat, ImageReader, Rgba};
    use proptest::prelude::*;

    use super::*;

    fn encoded(image: &RgbaImage, format: ImageFormat) -> Result<Vec<u8>> {
        let mut bytes = Cursor::new(Vec::new());
        image
            .write_to(&mut bytes, format)
            .context("cannot encode the sample")?;
        Ok(bytes.into_inner())
    }

    fn decoded(bytes: &[u8]) -> Result<image::DynamicImage> {
        ImageReader::new(Cursor::new(bytes))
            .with_guessed_format()
            .context("cannot guess the format")?
            .decode()
            .context("cannot decode")
    }

    /// A 3 × 2 picture: opaque red, half-transparent black, fully
    /// transparent, then opaque green, blue and white.
    fn sample() -> RgbaImage {
        let pixels = [
            [255, 0, 0, 255],
            [0, 0, 0, 128],
            [10, 20, 30, 0],
            [0, 255, 0, 255],
            [0, 0, 255, 255],
            [255, 255, 255, 255],
        ];
        RgbaImage::from_fn(3, 2, |x, y| {
            Rgba(pixels[usize::try_from(y * 3 + x).unwrap_or(0)])
        })
    }

    #[test]
    fn test_pasteable_bitmap_is_a_24_bit_bmp_on_white() -> Result<()> {
        let pasted = pasteable(&encoded(&sample(), ImageFormat::Png)?)?;
        assert_eq!(pasted.bitmap.get(..2), Some(&b"BM"[..]));
        // The DIB header must be the plain 40-byte BITMAPINFOHEADER that
        // the clipboard's CreateDIBitmap reads, with 24 bits per pixel.
        assert_eq!(pasted.bitmap.get(14..18), Some(&40_u32.to_le_bytes()[..]));
        assert_eq!(pasted.bitmap.get(28..30), Some(&24_u16.to_le_bytes()[..]));
        let back = decoded(&pasted.bitmap)?.to_rgb8();
        assert_eq!(back, on_white(&sample()));
        Ok(())
    }

    #[test]
    fn test_pasteable_png_keeps_transparency() -> Result<()> {
        let pasted = pasteable(&encoded(&sample(), ImageFormat::Png)?)?;
        let back = decoded(&pasted.png)?.to_rgba8();
        assert_eq!(back, sample());
        Ok(())
    }

    #[test]
    fn test_pasteable_reads_jpeg() -> Result<()> {
        let opaque = RgbaImage::from_pixel(16, 8, Rgba([200, 100, 50, 255]));
        let jpeg = {
            let mut bytes = Cursor::new(Vec::new());
            image::DynamicImage::ImageRgba8(opaque)
                .to_rgb8()
                .write_to(&mut bytes, ImageFormat::Jpeg)
                .context("cannot encode the sample")?;
            bytes.into_inner()
        };
        let pasted = pasteable(&jpeg)?;
        let back = decoded(&pasted.png)?;
        assert_eq!((back.width(), back.height()), (16, 8));
        Ok(())
    }

    #[test]
    fn test_pasteable_rejects_garbage() {
        assert!(pasteable(b"not a picture").is_err());
    }

    #[test]
    fn test_on_white_blends_by_alpha() {
        let flat = on_white(&sample());
        assert_eq!(flat.get_pixel(0, 0).0, [255, 0, 0]);
        assert_eq!(flat.get_pixel(1, 0).0, [127, 127, 127]);
        assert_eq!(flat.get_pixel(2, 0).0, [255, 255, 255]);
        assert_eq!(flat.get_pixel(1, 1).0, [0, 0, 255]);
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn test_on_white_keeps_opaque_pixels_and_whitens_clear_ones(
            r in any::<u8>(), g in any::<u8>(), b in any::<u8>(), a in any::<u8>(),
        ) {
            let flat = on_white(&RgbaImage::from_pixel(1, 1, Rgba([r, g, b, a])));
            let [fr, fg, fb] = flat.get_pixel(0, 0).0;
            match a {
                255 => prop_assert_eq!([fr, fg, fb], [r, g, b]),
                0 => prop_assert_eq!([fr, fg, fb], [255, 255, 255]),
                _ => {
                    // Each channel lies between the colour and white.
                    for (flat, colour) in [(fr, r), (fg, g), (fb, b)] {
                        prop_assert!(flat >= colour);
                    }
                }
            }
        }
    }
}
