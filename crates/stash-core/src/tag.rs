//! [`Tag`]: a free-form, normalised kink tag, and tag autocompletion.

use std::{cmp::Reverse, fmt};

use anyhow::Result;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::CoreError;

/// A free-form tag: lowercase, single spaces, 1 to [`Tag::MAX_LEN`] bytes.
///
/// "  Big   Tits " and "big tits" are the same tag. Commas, `#` and `"` are
/// rejected because the tag entry splits on commas and the filter bar marks
/// tags with `#` and groups words with quotes.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Tag(String);

impl Tag {
    /// The longest tag, in bytes.
    pub const MAX_LEN: usize = 48;

    /// Normalises and validates `input` as a tag.
    pub fn new(input: &str) -> Result<Self> {
        let reject = |reason| CoreError::InvalidTag {
            input: input.to_owned(),
            reason,
        };
        if input
            .chars()
            .any(|c| matches!(c, ',' | '#' | '"') || (c.is_control() && !c.is_whitespace()))
        {
            return Err(reject("may not hold commas, '#', '\"' or control characters").into());
        }
        let mut normal = String::with_capacity(input.len());
        for word in input.split_whitespace() {
            if !normal.is_empty() {
                normal.push(' ');
            }
            normal.extend(word.chars().flat_map(char::to_lowercase));
        }
        if normal.is_empty() {
            return Err(reject("is empty").into());
        }
        if normal.len() > Self::MAX_LEN {
            return Err(reject("is longer than 48 bytes").into());
        }
        Ok(Self(normal))
    }

    /// The tag as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Tag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Serialize for Tag {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for Tag {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::new(&text).map_err(serde::de::Error::custom)
    }
}

/// Ranks known tags (with their use counts) for what has been typed so far.
///
/// Tags starting with `typed` come first, then tags with a later word starting
/// with it, then tags containing it; within each group the most used first,
/// then alphabetical. At most `limit` results.
pub fn autocomplete<'a>(
    typed: &str,
    known: impl IntoIterator<Item = (&'a Tag, usize)>,
    limit: usize,
) -> Vec<&'a Tag> {
    let needle: String = typed.trim().chars().flat_map(char::to_lowercase).collect();
    let mut ranked: Vec<(u8, Reverse<usize>, &Tag)> = known
        .into_iter()
        .filter_map(|(tag, uses)| {
            let text = tag.as_str();
            let group = if text.starts_with(&needle) {
                0
            } else if text.split(' ').any(|word| word.starts_with(&needle)) {
                1
            } else if text.contains(&needle) {
                2
            } else {
                return None;
            };
            Some((group, Reverse(uses), tag))
        })
        .collect();
    ranked.sort_unstable();
    ranked
        .into_iter()
        .take(limit)
        .map(|(_, _, tag)| tag)
        .collect()
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};
    use proptest::prelude::*;

    use super::*;

    fn reason(input: &str) -> Option<&'static str> {
        match Tag::new(input).err()?.downcast_ref::<CoreError>()? {
            CoreError::InvalidTag { reason, .. } => Some(reason),
            _ => None,
        }
    }

    #[test]
    fn test_tag_new_normalises_case_and_spaces() -> Result<()> {
        let tag = Tag::new("  Big   TITS ").context("tag")?;
        assert_eq!(tag.as_str(), "big tits");
        assert_eq!(tag.to_string(), "big tits");
        Ok(())
    }

    #[test]
    fn test_tag_new_rejects_empty_long_and_bad_characters() {
        assert_eq!(reason("   "), Some("is empty"));
        assert!(Tag::new(&"a".repeat(Tag::MAX_LEN)).is_ok());
        assert_eq!(
            reason(&"a".repeat(Tag::MAX_LEN + 1)),
            Some("is longer than 48 bytes")
        );
        for bad in ["a,b", "#a", "a\u{7}b", "a\"b"] {
            assert_eq!(
                reason(bad),
                Some("may not hold commas, '#', '\"' or control characters"),
                "{bad}"
            );
        }
    }

    #[test]
    fn test_tag_serde_round_trips_and_rejects_invalid() -> Result<()> {
        let tag = Tag::new("feet").context("tag")?;
        let json = serde_json::to_string(&tag).context("ser")?;
        assert_eq!(json, "\"feet\"");
        assert_eq!(serde_json::from_str::<Tag>(&json).context("de")?, tag);
        assert!(serde_json::from_str::<Tag>("\"\"").is_err());
        Ok(())
    }

    #[test]
    fn test_autocomplete_ranks_prefix_then_word_then_substring() -> Result<()> {
        let tags = ["ass", "big ass", "glasses", "asian", "feet"]
            .map(Tag::new)
            .into_iter()
            .collect::<Result<Vec<_>>>()?;
        let uses = [1, 5, 9, 3, 100];
        let ranked = autocomplete("As", tags.iter().zip(uses), 10);
        let names: Vec<&str> = ranked.iter().map(|tag| tag.as_str()).collect();
        // Same group: most used first.
        assert_eq!(names, ["asian", "ass", "big ass", "glasses"]);
        assert_eq!(autocomplete("as", tags.iter().zip(uses), 1).len(), 1);
        assert_eq!(
            autocomplete("zzz", tags.iter().zip(uses), 10),
            Vec::<&Tag>::new()
        );
        Ok(())
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn test_tag_new_is_idempotent(input in "[ A-Za-z0-9-]{0,40}") {
            if let Ok(tag) = Tag::new(&input) {
                let again = Tag::new(tag.as_str())
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                prop_assert_eq!(again, tag);
            }
        }

        #[test]
        fn test_autocomplete_results_all_contain_the_typed_text(
            typed in "[a-c]{1,2}",
            names in proptest::collection::btree_set("[a-c ]{1,6}", 0..12),
        ) {
            let tags: Vec<Tag> = names.iter().filter_map(|n| Tag::new(n).ok()).collect();
            let ranked = autocomplete(&typed, tags.iter().map(|t| (t, 1)), 20);
            for tag in ranked {
                prop_assert!(tag.as_str().contains(typed.as_str()));
            }
        }
    }
}
