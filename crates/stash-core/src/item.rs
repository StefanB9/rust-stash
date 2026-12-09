//! [`Item`]: one file (or link) in the library, and its labels.

use std::{collections::BTreeSet, fmt};

use anyhow::Result;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::{CoreError, Dimensions, ItemId, MediaKind, PersonId, Rating, Tag, Timestamp};

/// A path inside the library folder: relative, `/`-separated, with no empty,
/// `.` or `..` segments, no backslashes and no drive letters.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RelPath(String);

impl RelPath {
    /// Validates `text` as a library-relative path.
    pub fn new(text: &str) -> Result<Self> {
        let reject = |reason| CoreError::InvalidPath {
            input: text.to_owned(),
            reason,
        };
        if text.is_empty() {
            return Err(reject("is empty").into());
        }
        if text.contains('\\') || text.contains(':') {
            return Err(reject("may not hold '\\' or ':'").into());
        }
        if text
            .split('/')
            .any(|segment| segment.is_empty() || segment == "." || segment == "..")
        {
            return Err(reject("must be relative, with no empty, '.' or '..' parts").into());
        }
        Ok(Self(text.to_owned()))
    }

    /// The path as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The last segment.
    pub fn file_name(&self) -> &str {
        self.0.rsplit('/').next().unwrap_or(&self.0)
    }

    /// The text after the file name's last `.`, if any.
    pub fn extension(&self) -> Option<&str> {
        let name = self.file_name();
        name.rfind('.').map(|dot| &name[dot + 1..])
    }
}

impl fmt::Display for RelPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Serialize for RelPath {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for RelPath {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::new(&text).map_err(serde::de::Error::custom)
    }
}

/// What import learned about an item's file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemFile {
    /// Where the file is, inside the library.
    pub path: RelPath,
    /// The file name it was imported under.
    pub original_name: String,
    /// What it is.
    pub kind: MediaKind,
    /// Pixel size, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dimensions: Option<Dimensions>,
    /// Running time of a video or GIF, in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    /// File size.
    pub bytes: u64,
    /// 64-bit difference hash of the picture, for near-duplicate detection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dhash: Option<u64>,
}

/// One file in the library, with its labels.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    id: ItemId,
    file: ItemFile,
    added: Timestamp,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(crate) people: BTreeSet<PersonId>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(crate) tags: BTreeSet<Tag>,
    #[serde(default)]
    pub(crate) rating: Rating,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) near_duplicate_of: Option<ItemId>,
}

impl Item {
    /// An unlabelled item.
    pub fn new(id: ItemId, file: ItemFile, added: Timestamp) -> Self {
        Self {
            id,
            file,
            added,
            people: BTreeSet::new(),
            tags: BTreeSet::new(),
            rating: Rating::default(),
            near_duplicate_of: None,
        }
    }

    /// Content hash.
    pub const fn id(&self) -> ItemId {
        self.id
    }

    /// File facts.
    pub const fn file(&self) -> &ItemFile {
        &self.file
    }

    /// When it was imported.
    pub const fn added(&self) -> Timestamp {
        self.added
    }

    /// Who is in it.
    pub const fn people(&self) -> &BTreeSet<PersonId> {
        &self.people
    }

    /// Its tags.
    pub const fn tags(&self) -> &BTreeSet<Tag> {
        &self.tags
    }

    /// Its rating.
    pub const fn rating(&self) -> Rating {
        self.rating
    }

    /// An item that looked nearly the same when this one was imported.
    pub const fn near_duplicate_of(&self) -> Option<ItemId> {
        self.near_duplicate_of
    }

    pub(crate) fn set_path(&mut self, path: RelPath) {
        self.file.path = path;
    }
}

/// Number of differing bits between two difference hashes: 0 for the same
/// picture, small for a resized or recompressed copy.
pub const fn dhash_distance(a: u64, b: u64) -> u32 {
    (a ^ b).count_ones()
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};
    use proptest::prelude::*;

    use super::*;

    pub(crate) fn file(path: &str, dhash: Option<u64>) -> Result<ItemFile> {
        Ok(ItemFile {
            path: RelPath::new(path)?,
            original_name: "orig.jpg".to_owned(),
            kind: MediaKind::Still,
            dimensions: Some(Dimensions::new(800, 600)),
            duration_ms: None,
            bytes: 1234,
            dhash,
        })
    }

    #[test]
    fn test_rel_path_accepts_relative_slash_paths() -> Result<()> {
        let path = RelPath::new("_unfiled/a b-1234abcd.jpg").context("valid")?;
        assert_eq!(path.as_str(), "_unfiled/a b-1234abcd.jpg");
        assert_eq!(path.file_name(), "a b-1234abcd.jpg");
        assert_eq!(path.extension(), Some("jpg"));
        assert_eq!(path.to_string(), "_unfiled/a b-1234abcd.jpg");
        assert_eq!(RelPath::new("x")?.extension(), None);
        Ok(())
    }

    #[test]
    fn test_rel_path_rejects_absolute_parent_and_backslash_paths() {
        for bad in [
            "", "/etc/x", "a/../b", "..", "a\\b", "C:/x", "a//b", "a/", "./a",
        ] {
            let error = RelPath::new(bad).err();
            assert!(
                matches!(
                    error.as_ref().and_then(|e| e.downcast_ref::<CoreError>()),
                    Some(CoreError::InvalidPath { .. })
                ),
                "{bad}"
            );
        }
    }

    #[test]
    fn test_item_new_starts_unlabelled() -> Result<()> {
        let id = ItemId::from_bytes([1; 32]);
        let item = Item::new(id, file("a.jpg", None)?, Timestamp(5));
        assert_eq!(item.id(), id);
        assert_eq!(item.added(), Timestamp(5));
        assert_eq!(item.file().bytes, 1234);
        assert!(item.people().is_empty());
        assert!(item.tags().is_empty());
        assert_eq!(item.rating(), Rating::default());
        assert_eq!(item.near_duplicate_of(), None);
        Ok(())
    }

    #[test]
    fn test_dhash_distance_counts_differing_bits() {
        assert_eq!(dhash_distance(0, 0), 0);
        assert_eq!(dhash_distance(0b1011, 0b0001), 2);
        assert_eq!(dhash_distance(u64::MAX, 0), 64);
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn test_dhash_distance_is_a_metric(a in any::<u64>(), b in any::<u64>(), c in any::<u64>()) {
            prop_assert_eq!(dhash_distance(a, b), dhash_distance(b, a));
            prop_assert_eq!(dhash_distance(a, a), 0);
            prop_assert!(dhash_distance(a, c) <= dhash_distance(a, b) + dhash_distance(b, c));
        }

        #[test]
        fn test_rel_path_round_trips_serde(segments in proptest::collection::vec("[a-z0-9 _-]{1,8}", 1..4)) {
            let text = segments.join("/");
            let path = RelPath::new(&text).map_err(|e| TestCaseError::fail(e.to_string()))?;
            let json = serde_json::to_string(&path).map_err(|e| TestCaseError::fail(e.to_string()))?;
            let back: RelPath = serde_json::from_str(&json).map_err(|e| TestCaseError::fail(e.to_string()))?;
            prop_assert_eq!(back, path);
        }
    }
}
