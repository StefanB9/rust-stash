//! Small media value types: kind, size, orientation, rating and timestamps.

use std::fmt;

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::CoreError;

/// What an item is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaKind {
    /// A still image.
    Still,
    /// An animated GIF.
    Gif,
    /// A short video clip.
    Video,
    /// A saved link that could not be archived as a file.
    Link,
}

impl MediaKind {
    /// Every kind, in display order.
    pub const ALL: [Self; 4] = [Self::Still, Self::Gif, Self::Video, Self::Link];

    /// The kind's name as used in filter queries.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Still => "still",
            Self::Gif => "gif",
            Self::Video => "video",
            Self::Link => "link",
        }
    }

    /// The kind with this query name.
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == text)
    }

    /// The kind of a file with this extension (any case), if it is one the
    /// library takes.
    pub fn from_extension(extension: &str) -> Option<Self> {
        match extension.to_ascii_lowercase().as_str() {
            "jpg" | "jpeg" | "png" | "webp" => Some(Self::Still),
            "gif" => Some(Self::Gif),
            "mp4" | "m4v" | "mov" | "webm" => Some(Self::Video),
            _ => None,
        }
    }
}

/// The shape of an image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Orientation {
    /// Taller than wide.
    Portrait,
    /// Wider than tall.
    Landscape,
    /// Within 5% of square.
    Square,
}

impl Orientation {
    /// Every orientation.
    pub const ALL: [Self; 3] = [Self::Portrait, Self::Landscape, Self::Square];

    /// The orientation's query name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Portrait => "portrait",
            Self::Landscape => "landscape",
            Self::Square => "square",
        }
    }

    /// The orientation with this query name.
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|o| o.as_str() == text)
    }
}

/// Pixel dimensions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Dimensions {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
}

impl Dimensions {
    /// Dimensions of `width` by `height`.
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }

    /// Portrait, landscape or (within 5%) square.
    pub fn orientation(self) -> Orientation {
        let (w, h) = (u64::from(self.width), u64::from(self.height));
        if w * 100 > h * 105 {
            Orientation::Landscape
        } else if h * 100 > w * 105 {
            Orientation::Portrait
        } else {
            Orientation::Square
        }
    }

    /// The shorter side: what "1080p" means for any orientation.
    pub fn short_side(self) -> u32 {
        self.width.min(self.height)
    }

    /// Number of pixels.
    pub fn pixels(self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }

    /// Width over height; 1 for a degenerate image.
    pub fn aspect(self) -> f32 {
        if self.height == 0 || self.width == 0 {
            return 1.0;
        }
        // SAFETY: lossy by design; an aspect ratio needs no exact pixels.
        #[allow(clippy::cast_precision_loss)]
        let ratio = self.width as f32 / self.height as f32;
        ratio
    }
}

impl fmt::Display for Dimensions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}×{}", self.width, self.height)
    }
}

/// A 0 to 5 star rating; 0 means unrated.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(try_from = "u8", into = "u8")]
pub struct Rating(u8);

impl Rating {
    /// The highest rating.
    pub const MAX: u8 = 5;

    /// A rating of `stars`, 0 to 5.
    pub fn new(stars: u8) -> Result<Self> {
        if stars > Self::MAX {
            return Err(CoreError::InvalidRating(stars).into());
        }
        Ok(Self(stars))
    }

    /// The number of stars.
    pub const fn stars(self) -> u8 {
        self.0
    }
}

impl TryFrom<u8> for Rating {
    type Error = anyhow::Error;

    fn try_from(stars: u8) -> Result<Self> {
        Self::new(stars)
    }
}

impl From<Rating> for u8 {
    fn from(rating: Rating) -> Self {
        rating.0
    }
}

/// Calendar time: whole seconds since the Unix epoch, UTC.
///
/// Supplied by the binaries: the core never reads a clock.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub struct Timestamp(pub i64);

impl Timestamp {
    /// Midnight UTC at the start of `year-month-day`, or `None` for a date
    /// that does not exist.
    pub fn from_date(year: i32, month: u32, day: u32) -> Option<Self> {
        let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
        let days_in_month = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if leap => 29,
            2 => 28,
            _ => return None,
        };
        if day == 0 || day > days_in_month {
            return None;
        }
        // Howard Hinnant's days_from_civil.
        let y = i64::from(year) - i64::from(month <= 2);
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let m = i64::from(month);
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(day) - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        Some(Self((era * 146_097 + doe - 719_468) * 86_400))
    }

    /// Parses `YYYY-MM-DD`.
    pub fn parse_date(text: &str) -> Option<Self> {
        let mut parts = text.split('-');
        let year = parts.next()?.parse().ok()?;
        let month = parts.next()?.parse().ok()?;
        let day = parts.next()?.parse().ok()?;
        if parts.next().is_some() {
            return None;
        }
        Self::from_date(year, month, day)
    }

    /// The UTC calendar date `(year, month, day)`.
    pub fn date(self) -> (i32, u32, u32) {
        // Howard Hinnant's civil_from_days.
        let z = self.0.div_euclid(86_400) + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = doy - (153 * mp + 2) / 5 + 1;
        let month = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = yoe + era * 400 + i64::from(month <= 2);
        // SAFETY: month is 1..=12 and day 1..=31 by construction; years
        // outside i32 saturate, which no real timestamp reaches.
        (
            i32::try_from(year).unwrap_or(i32::MAX),
            u32::try_from(month).unwrap_or(1),
            u32::try_from(day).unwrap_or(1),
        )
    }
}

impl fmt::Display for Timestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (year, month, day) = self.date();
        write!(f, "{year:04}-{month:02}-{day:02}")
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn test_media_kind_names_round_trip() {
        for kind in MediaKind::ALL {
            assert_eq!(MediaKind::parse(kind.as_str()), Some(kind));
        }
        assert_eq!(MediaKind::parse("audio"), None);
    }

    #[test]
    fn test_media_kind_from_extension() {
        assert_eq!(MediaKind::from_extension("JPG"), Some(MediaKind::Still));
        assert_eq!(MediaKind::from_extension("webp"), Some(MediaKind::Still));
        assert_eq!(MediaKind::from_extension("gif"), Some(MediaKind::Gif));
        assert_eq!(MediaKind::from_extension("mp4"), Some(MediaKind::Video));
        assert_eq!(MediaKind::from_extension("webm"), Some(MediaKind::Video));
        assert_eq!(MediaKind::from_extension("txt"), None);
    }

    #[test]
    fn test_orientation_names_round_trip() {
        for orientation in Orientation::ALL {
            assert_eq!(Orientation::parse(orientation.as_str()), Some(orientation));
        }
        assert_eq!(Orientation::parse("tall"), None);
    }

    #[test]
    fn test_dimensions_orientation_short_side_and_aspect() {
        assert_eq!(
            Dimensions::new(1080, 1920).orientation(),
            Orientation::Portrait
        );
        assert_eq!(
            Dimensions::new(1920, 1080).orientation(),
            Orientation::Landscape
        );
        assert_eq!(
            Dimensions::new(1000, 1040).orientation(),
            Orientation::Square
        );
        assert_eq!(Dimensions::new(1920, 1080).short_side(), 1080);
        assert_eq!(Dimensions::new(3, 2).pixels(), 6);
        assert!((Dimensions::new(200, 100).aspect() - 2.0).abs() < f32::EPSILON);
        assert!((Dimensions::new(0, 100).aspect() - 1.0).abs() < f32::EPSILON);
        assert_eq!(Dimensions::new(3, 2).to_string(), "3×2");
    }

    #[test]
    fn test_rating_accepts_zero_to_five_only() -> Result<()> {
        assert_eq!(Rating::new(5).context("five")?.stars(), 5);
        let error = Rating::new(6).err().context("six rejected")?;
        assert_eq!(
            error.downcast_ref::<CoreError>(),
            Some(&CoreError::InvalidRating(6))
        );
        assert_eq!(Rating::default().stars(), 0);
        assert!(serde_json::from_str::<Rating>("7").is_err());
        assert_eq!(serde_json::to_string(&Rating::new(3)?).context("ser")?, "3");
        Ok(())
    }

    #[test]
    fn test_timestamp_known_dates() {
        assert_eq!(Timestamp::from_date(1970, 1, 1), Some(Timestamp(0)));
        assert_eq!(
            Timestamp::from_date(2024, 2, 29),
            Some(Timestamp(1_709_164_800))
        );
        assert_eq!(Timestamp::from_date(2023, 2, 29), None);
        assert_eq!(Timestamp::from_date(2023, 13, 1), None);
        assert_eq!(Timestamp::from_date(2023, 4, 0), None);
        assert_eq!(
            Timestamp::parse_date("2024-02-29"),
            Timestamp::from_date(2024, 2, 29)
        );
        assert_eq!(Timestamp::parse_date("2024-02"), None);
        assert_eq!(Timestamp::parse_date("2024-02-01-1"), None);
        assert_eq!(Timestamp(1_709_164_800).to_string(), "2024-02-29");
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn test_timestamp_date_round_trips(days in -200_000_i64..200_000) {
            let stamp = Timestamp(days * 86_400);
            let (year, month, day) = stamp.date();
            prop_assert_eq!(Timestamp::from_date(year, month, day), Some(stamp));
        }

        #[test]
        fn test_orientation_flips_with_the_sides(w in 1_u32..10_000, h in 1_u32..10_000) {
            let flipped = match Dimensions::new(w, h).orientation() {
                Orientation::Portrait => Orientation::Landscape,
                Orientation::Landscape => Orientation::Portrait,
                Orientation::Square => Orientation::Square,
            };
            prop_assert_eq!(Dimensions::new(h, w).orientation(), flipped);
        }
    }
}
