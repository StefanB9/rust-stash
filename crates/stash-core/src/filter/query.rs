//! The filter bar's query language.
//!
//! A query is whitespace-separated terms; double quotes group words:
//!
//! | Term | Chip |
//! |---|---|
//! | `@belle`, `@"belle delphine"` | that person (any name or alias) |
//! | `#feet`, `#"big ass"` | items with the tag |
//! | `-#feet` | items without the tag |
//! | `kind:gif` (`still`, `gif`, `video`, `link`) | that kind |
//! | `rating>=4`, `rating:4` | at least 4 stars |
//! | `portrait`, `landscape`, `square` | that orientation |
//! | `res>=1080` | short side at least 1080 px |
//! | `after:2025-01-01`, `before:2025-06-01` | added in that range |
//! | `unfiled` | nobody assigned |
//! | any other word | a person with that name, else a known tag |

use std::collections::BTreeMap;

use anyhow::Result;

use crate::{
    Chip, CoreError, Library, MediaKind, Orientation, Rating, Roster, Tag, Timestamp,
    tag::autocomplete,
};

/// The names the query language knows: people and tags in use.
#[derive(Debug, Clone)]
pub struct Vocabulary<'a> {
    roster: &'a Roster,
    tags: BTreeMap<&'a Tag, usize>,
}

impl<'a> Vocabulary<'a> {
    /// The people and tags of a library.
    pub fn of(library: &'a Library) -> Self {
        Self {
            roster: library.roster(),
            tags: library.tag_counts(),
        }
    }
}

/// Keywords offered by [`complete`], in the order offered.
const KEYWORDS: [&str; 12] = [
    "unfiled",
    "portrait",
    "landscape",
    "square",
    "kind:still",
    "kind:gif",
    "kind:video",
    "kind:link",
    "rating>=",
    "res>=",
    "after:",
    "before:",
];

/// Splits a query into terms on whitespace; double quotes group words and
/// are dropped (an unterminated quote runs to the end).
pub fn tokenize(text: &str) -> Vec<String> {
    let mut terms = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    for c in text.chars() {
        if c == '"' {
            quoted = !quoted;
        } else if c.is_whitespace() && !quoted {
            if !current.is_empty() {
                terms.push(std::mem::take(&mut current));
            }
        } else {
            current.push(c);
        }
    }
    if !current.is_empty() {
        terms.push(current);
    }
    terms
}

/// Reads one term (as [`tokenize`] gives it) into a chip.
pub fn parse_term(term: &str, vocab: &Vocabulary<'_>) -> Result<Chip> {
    let reject = |reason| -> anyhow::Error {
        CoreError::InvalidQuery {
            term: term.to_owned(),
            reason,
        }
        .into()
    };
    if let Some(name) = term.strip_prefix('@') {
        return vocab
            .roster
            .resolve(name)
            .map(Chip::Person)
            .ok_or_else(|| reject("no person has this name"));
    }
    if let Some(tag) = term.strip_prefix("-#") {
        return Tag::new(tag)
            .map(Chip::NotTag)
            .map_err(|_| reject("not a valid tag"));
    }
    if let Some(tag) = term.strip_prefix('#') {
        return Tag::new(tag)
            .map(Chip::Tag)
            .map_err(|_| reject("not a valid tag"));
    }
    let lower = term.to_lowercase();
    if let Some(kind) = lower.strip_prefix("kind:") {
        return MediaKind::parse(kind)
            .map(Chip::Kind)
            .ok_or_else(|| reject("kinds are still, gif, video and link"));
    }
    if let Some(stars) = lower
        .strip_prefix("rating>=")
        .or_else(|| lower.strip_prefix("rating:"))
    {
        return stars
            .parse::<u8>()
            .ok()
            .and_then(|stars| Rating::new(stars).ok())
            .map(Chip::MinRating)
            .ok_or_else(|| reject("ratings run from 0 to 5"));
    }
    if let Some(pixels) = lower.strip_prefix("res>=") {
        return pixels
            .parse()
            .map(Chip::MinShortSide)
            .map_err(|_| reject("expected a number of pixels"));
    }
    for (prefix, make) in [
        ("after:", Chip::AddedAfter as fn(Timestamp) -> Chip),
        ("before:", Chip::AddedBefore),
    ] {
        if let Some(date) = lower.strip_prefix(prefix) {
            return Timestamp::parse_date(date)
                .map(make)
                .ok_or_else(|| reject("expected a date as YYYY-MM-DD"));
        }
    }
    if lower == "unfiled" {
        return Ok(Chip::Unfiled);
    }
    if let Some(orientation) = Orientation::parse(&lower) {
        return Ok(Chip::Orientation(orientation));
    }
    if let Some(person) = vocab.roster.resolve(term) {
        return Ok(Chip::Person(person));
    }
    match Tag::new(term) {
        Ok(tag) if vocab.tags.contains_key(&tag) => Ok(Chip::Tag(tag)),
        _ => Err(reject("no person or known tag has this name")),
    }
}

/// Reads a whole query: one result per term, errors kept in place so the
/// bar can mark the terms it could not read.
pub fn parse(text: &str, vocab: &Vocabulary<'_>) -> Vec<Result<Chip>> {
    tokenize(text)
        .iter()
        .map(|term| parse_term(term, vocab))
        .collect()
}

/// Completions for a partly typed term: whole terms, people first, then
/// tags, then keywords; at most `limit`.
pub fn complete(partial: &str, vocab: &Vocabulary<'_>, limit: usize) -> Vec<String> {
    let partial = partial.trim();
    if partial.is_empty() {
        return Vec::new();
    }
    let people = |typed: &str| {
        vocab
            .roster
            .search(typed, limit)
            .into_iter()
            .map(|id| Chip::Person(id).to_query(vocab.roster))
            .collect::<Vec<_>>()
    };
    let tags = |typed: &str, prefix: &str| {
        autocomplete(
            typed,
            vocab.tags.iter().map(|(tag, uses)| (*tag, *uses)),
            limit,
        )
        .into_iter()
        .map(|tag| format!("{prefix}{}", quoted(tag.as_str())))
        .collect::<Vec<_>>()
    };
    let mut out = if let Some(name) = partial.strip_prefix('@') {
        people(name)
    } else if let Some(tag) = partial.strip_prefix("-#") {
        tags(tag, "-#")
    } else if let Some(tag) = partial.strip_prefix('#') {
        tags(tag, "#")
    } else {
        let lower = partial.to_lowercase();
        let keywords = KEYWORDS
            .iter()
            .filter(|keyword| keyword.starts_with(&lower))
            .map(|keyword| (*keyword).to_owned());
        if partial.contains([':', '>', '<', '=']) {
            keywords.collect()
        } else {
            let mut all = people(partial);
            all.extend(tags(partial, "#"));
            all.extend(keywords);
            all
        }
    };
    out.truncate(limit);
    out
}

/// `text`, in double quotes if it holds whitespace.
fn quoted(text: &str) -> String {
    if text.contains(char::is_whitespace) {
        format!("\"{text}\"")
    } else {
        text.to_owned()
    }
}

impl Chip {
    /// The query term that reads back as this chip.
    pub fn to_query(&self, roster: &Roster) -> String {
        match self {
            Self::Person(id) => {
                let name = roster.name_of(*id);
                if name.contains('"') {
                    format!("@{}", crate::person::name_key(name))
                } else {
                    format!("@{}", quoted(name))
                }
            }
            Self::Tag(tag) => format!("#{}", quoted(tag.as_str())),
            Self::NotTag(tag) => format!("-#{}", quoted(tag.as_str())),
            Self::Kind(kind) => format!("kind:{}", kind.as_str()),
            Self::MinRating(rating) => format!("rating>={}", rating.stars()),
            Self::Orientation(orientation) => orientation.as_str().to_owned(),
            Self::MinShortSide(pixels) => format!("res>={pixels}"),
            Self::AddedAfter(time) => format!("after:{time}"),
            Self::AddedBefore(time) => format!("before:{time}"),
            Self::Unfiled => "unfiled".to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};
    use proptest::prelude::*;

    use super::*;
    use crate::filter::tests::fixture;

    fn query_error(result: Result<Chip>) -> Option<&'static str> {
        match result.err()?.downcast_ref::<CoreError>()? {
            CoreError::InvalidQuery { reason, .. } => Some(reason),
            _ => None,
        }
    }

    #[test]
    fn test_tokenize_splits_on_spaces_and_groups_quotes() {
        assert_eq!(
            tokenize(r#"  @"belle  delphine" #feet -#"big ass" kind:gif "#),
            ["@belle  delphine", "#feet", "-#big ass", "kind:gif"]
        );
        assert_eq!(tokenize(r#"#"unterminated quote"#), ["#unterminated quote"]);
        assert_eq!(tokenize("   "), Vec::<String>::new());
    }

    #[test]
    fn test_parse_term_reads_every_term_form() -> Result<()> {
        let (library, ana, _) = fixture()?;
        let vocab = Vocabulary::of(&library);
        let cases = [
            ("@ana_lopez", Chip::Person(ana)),
            ("@Ana Lopez", Chip::Person(ana)),
            ("#Feet", Chip::Tag(Tag::new("feet")?)),
            ("#new tag", Chip::Tag(Tag::new("new tag")?)),
            ("-#feet", Chip::NotTag(Tag::new("feet")?)),
            ("kind:GIF", Chip::Kind(MediaKind::Gif)),
            ("rating>=4", Chip::MinRating(Rating::new(4)?)),
            ("rating:2", Chip::MinRating(Rating::new(2)?)),
            ("portrait", Chip::Orientation(Orientation::Portrait)),
            ("res>=1080", Chip::MinShortSide(1080)),
            (
                "after:2024-02-29",
                Chip::AddedAfter(Timestamp(1_709_164_800)),
            ),
            ("before:1970-01-02", Chip::AddedBefore(Timestamp(86_400))),
            ("unfiled", Chip::Unfiled),
            ("analopez", Chip::Person(ana)),
            ("outdoor", Chip::Tag(Tag::new("outdoor")?)),
        ];
        for (term, chip) in cases {
            assert_eq!(parse_term(term, &vocab).context(term)?, chip, "{term}");
        }
        Ok(())
    }

    #[test]
    fn test_parse_term_explains_what_is_wrong() -> Result<()> {
        let (library, _, _) = fixture()?;
        let vocab = Vocabulary::of(&library);
        let cases = [
            ("@nobody", "no person has this name"),
            ("@", "no person has this name"),
            ("#", "not a valid tag"),
            ("kind:audio", "kinds are still, gif, video and link"),
            ("rating>=9", "ratings run from 0 to 5"),
            ("rating>=x", "ratings run from 0 to 5"),
            ("res>=big", "expected a number of pixels"),
            ("after:2024-13-01", "expected a date as YYYY-MM-DD"),
            ("before:soon", "expected a date as YYYY-MM-DD"),
            ("mystery", "no person or known tag has this name"),
        ];
        for (term, reason) in cases {
            assert_eq!(
                query_error(parse_term(term, &vocab)),
                Some(reason),
                "{term}"
            );
        }
        Ok(())
    }

    #[test]
    fn test_parse_reads_a_whole_query_and_keeps_errors() -> Result<()> {
        let (library, ana, _) = fixture()?;
        let vocab = Vocabulary::of(&library);
        let results = parse(r#"@"ana lopez" bogus kind:gif"#, &vocab);
        assert_eq!(results.len(), 3);
        assert_eq!(results[0].as_ref().ok(), Some(&Chip::Person(ana)));
        assert!(results[1].is_err());
        assert_eq!(results[2].as_ref().ok(), Some(&Chip::Kind(MediaKind::Gif)));
        Ok(())
    }

    #[test]
    fn test_complete_offers_people_tags_and_keywords() -> Result<()> {
        let (library, _, _) = fixture()?;
        let vocab = Vocabulary::of(&library);
        assert_eq!(complete("@an", &vocab, 5), ["@\"Ana Lopez\""]);
        assert_eq!(complete("#ou", &vocab, 5), ["#outdoor"]);
        assert_eq!(complete("-#fe", &vocab, 5), ["-#feet"]);
        assert_eq!(complete("kind:g", &vocab, 5), ["kind:gif"]);
        assert_eq!(complete("por", &vocab, 5), ["portrait"]);
        assert_eq!(complete("be", &vocab, 5), ["@Bea", "before:"]);
        assert_eq!(complete("fe", &vocab, 5), ["#feet"]);
        assert_eq!(complete("", &vocab, 5), Vec::<String>::new());
        assert_eq!(complete("zzz", &vocab, 5), Vec::<String>::new());
        Ok(())
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn test_every_chip_round_trips_through_its_query(
            pick in 0_usize..10,
            stars in 0_u8..=5,
            pixels in 1_u32..10_000,
            days in 0_i64..30_000,
            tag in "[a-z]{1,8}( [a-z]{1,8})?",
        ) {
            let (library, ana, _) = fixture().map_err(|e| TestCaseError::fail(e.to_string()))?;
            let to_fail = |e: anyhow::Error| TestCaseError::fail(e.to_string());
            let tag = Tag::new(&tag).map_err(to_fail)?;
            let chip = match pick {
                0 => Chip::Person(ana),
                1 => Chip::Tag(tag),
                2 => Chip::NotTag(tag),
                3 => Chip::Kind(MediaKind::Video),
                4 => Chip::MinRating(Rating::new(stars).map_err(to_fail)?),
                5 => Chip::Orientation(Orientation::Landscape),
                6 => Chip::MinShortSide(pixels),
                7 => Chip::AddedAfter(Timestamp(days * 86_400)),
                8 => Chip::AddedBefore(Timestamp(days * 86_400)),
                _ => Chip::Unfiled,
            };
            let vocab = Vocabulary::of(&library);
            let text = chip.to_query(library.roster());
            let tokens = tokenize(&text);
            prop_assert_eq!(tokens.len(), 1, "{}", text);
            let back = parse_term(&tokens[0], &vocab).map_err(to_fail)?;
            prop_assert_eq!(back, chip);
        }

        #[test]
        fn test_parse_never_panics(text in "\\PC{0,40}") {
            let (library, _, _) = fixture().map_err(|e| TestCaseError::fail(e.to_string()))?;
            let vocab = Vocabulary::of(&library);
            let _ = parse(&text, &vocab);
            let _ = complete(&text, &vocab, 5);
        }
    }
}
