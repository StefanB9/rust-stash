//! Guessing people and tags from junk file names.
//!
//! Re-saved files look like `belle_delphine_nude (3).jpg`,
//! `BelleDelphine-2019-x8f7sd9.png` or `reddit_6xk2p1_bd_official.gif`. The
//! name is split into words (on separators, camelCase and letter/digit
//! steps), and every run of up to four consecutive words is compared with
//! every known name and alias, and with every known tag.

use std::collections::BTreeSet;

use crate::{PersonId, Roster, Tag, person::name_key};

/// What a file name says about its content.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FilenameGuess {
    /// Known people named in the file name.
    pub people: BTreeSet<PersonId>,
    /// Known tags named in the file name.
    pub tags: BTreeSet<Tag>,
    /// Words that matched nothing and are not junk: a hint for a new person.
    pub leftover: Vec<String>,
}

impl FilenameGuess {
    /// Whether the name settles who is in the file: exactly one person.
    /// Anything else is unclear and lands in the unfiled pile.
    pub fn is_clear(&self) -> bool {
        self.people.len() == 1
    }
}

/// The longest run of words tried as one name.
const MAX_RUN: usize = 4;

/// Splits a file stem into words: on anything that is not a letter or digit,
/// at lowercase→uppercase steps and at letter↔digit steps.
pub fn words(stem: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    let mut previous: Option<char> = None;
    for c in stem.chars() {
        if !c.is_alphanumeric() {
            flush(&mut current, &mut words);
            previous = None;
            continue;
        }
        if let Some(p) = previous {
            let camel = p.is_lowercase() && c.is_uppercase();
            let digit_step = p.is_ascii_digit() != c.is_ascii_digit();
            if camel || digit_step {
                flush(&mut current, &mut words);
            }
        }
        current.push(c);
        previous = Some(c);
    }
    flush(&mut current, &mut words);
    words
}

fn flush(current: &mut String, words: &mut Vec<String>) {
    if !current.is_empty() {
        words.push(std::mem::take(current));
    }
}

/// Whether a word is noise: numbers, camera and site prefixes, extensions,
/// random hashes.
pub fn is_junk(word: &str) -> bool {
    const NOISE: [&str; 20] = [
        "img",
        "image",
        "vid",
        "video",
        "dsc",
        "pxl",
        "screenshot",
        "reddit",
        "redd",
        "imgur",
        "copy",
        "final",
        "edit",
        "jpg",
        "jpeg",
        "png",
        "gif",
        "mp4",
        "webm",
        "webp",
    ];
    let lower = word.to_lowercase();
    if lower.chars().count() < 2 || lower.chars().all(|c| c.is_ascii_digit()) {
        return true;
    }
    if NOISE.contains(&lower.as_str()) {
        return true;
    }
    // A long run with no vowels, or one mixing in many digits, is a hash.
    let length = lower.chars().count();
    let vowels = lower.chars().filter(|c| "aeiouy".contains(*c)).count();
    let digits = lower.chars().filter(char::is_ascii_digit).count();
    (length >= 5 && vowels == 0) || digits * 3 >= length
}

/// Reads people and tags out of a file stem (the name without extension).
/// Longer runs of words win: "belle delphine" before "belle".
pub fn guess(stem: &str, roster: &Roster, known_tags: &BTreeSet<Tag>) -> FilenameGuess {
    let words = words(stem);
    let keys: Vec<String> = words.iter().map(|word| name_key(word)).collect();
    let mut used = vec![false; words.len()];
    let mut out = FilenameGuess::default();

    for run in (1..=MAX_RUN.min(words.len())).rev() {
        for start in 0..=words.len() - run {
            let span = start..start + run;
            if used[span.clone()].iter().any(|&u| u) {
                continue;
            }
            let joined: String = keys[span.clone()].concat();
            if joined.len() < Roster::MIN_KEY_LEN {
                continue;
            }
            if let Some(id) = roster.resolve(&joined) {
                out.people.insert(id);
                used[span].fill(true);
                continue;
            }
            if let Ok(tag) = Tag::new(&words[span.clone()].join(" "))
                && known_tags.contains(&tag)
            {
                out.tags.insert(tag);
                used[span].fill(true);
            }
        }
    }
    out.leftover = words
        .into_iter()
        .zip(used)
        .filter(|(word, used)| !used && !is_junk(word))
        .map(|(word, _)| word)
        .collect();
    out
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use anyhow::{Context, Result};
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn test_words_splits_on_separators_camel_case_and_digits() {
        assert_eq!(
            words("BelleDelphine-2019_x8f (3)"),
            ["Belle", "Delphine", "2019", "x", "8", "f", "3"]
        );
        assert_eq!(words("___"), Vec::<String>::new());
        assert_eq!(words("ÉmilieDupont"), ["Émilie", "Dupont"]);
    }

    #[test]
    fn test_is_junk_flags_numbers_hashes_and_noise() {
        for junk in ["IMG", "20190312", "x", "kq7z9d2", "bcdfgh", "reddit", "jpg"] {
            assert!(is_junk(junk), "{junk}");
        }
        for word in ["belle", "Delphine", "nude", "Ana", "Mystery"] {
            assert!(!is_junk(word), "{word}");
        }
    }

    fn fixture() -> Result<(Roster, PersonId, PersonId, BTreeSet<Tag>)> {
        let mut roster = Roster::default();
        let belle = roster.add("Belle Delphine").context("belle")?;
        roster.add_alias(belle, "bd_official").context("alias")?;
        let ana = roster.add("Ana").context("ana")?;
        let tags = ["nude", "big ass"]
            .into_iter()
            .map(Tag::new)
            .collect::<Result<BTreeSet<_>>>()?;
        Ok((roster, belle, ana, tags))
    }

    #[test]
    fn test_guess_finds_people_by_name_and_alias() -> Result<()> {
        let (roster, belle, ana, tags) = fixture()?;
        let found = guess("belle_delphine_nude (3)", &roster, &tags);
        assert_eq!(found.people, BTreeSet::from([belle]));
        assert_eq!(found.tags, BTreeSet::from([Tag::new("nude")?]));
        assert_eq!(found.leftover, Vec::<String>::new());

        let found = guess("reddit_6xk2p1_BdOfficial", &roster, &tags);
        assert_eq!(found.people, BTreeSet::from([belle]));

        let found = guess("Ana-and-BelleDelphine-big-ass", &roster, &tags);
        assert_eq!(found.people, BTreeSet::from([belle, ana]));
        assert_eq!(found.tags, BTreeSet::from([Tag::new("big ass")?]));
        assert_eq!(found.leftover, ["and"]);
        Ok(())
    }

    #[test]
    fn test_guess_prefers_the_longest_match() -> Result<()> {
        let mut roster = Roster::default();
        let belle = roster.add("Belle").context("belle")?;
        let full = roster.add("Belle Delphine").context("full")?;
        let found = guess("belle_delphine", &roster, &BTreeSet::new());
        assert_eq!(found.people, BTreeSet::from([full]));
        assert!(!found.people.contains(&belle));
        Ok(())
    }

    #[test]
    fn test_guess_leaves_unknown_names_as_leftover() -> Result<()> {
        let (roster, _, _, tags) = fixture()?;
        let found = guess("IMG_20190312_Mystery_Girl", &roster, &tags);
        assert_eq!(found.people, BTreeSet::new());
        assert_eq!(found.leftover, ["Mystery", "Girl"]);
        assert!(!found.is_clear());
        Ok(())
    }

    #[test]
    fn test_guess_is_clear_only_with_exactly_one_person() -> Result<()> {
        let (roster, _, _, tags) = fixture()?;
        assert!(guess("ana_nude", &roster, &tags).is_clear());
        assert!(!guess("ana_belle_delphine", &roster, &tags).is_clear());
        assert!(!guess("IMG_2034", &roster, &tags).is_clear());
        Ok(())
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn test_guess_finds_a_known_name_amid_junk(
            prefix in "[0-9]{0,8}",
            sep in "[ _.-]",
            suffix in "[a-z0-9]{0,6}",
        ) {
            let (roster, belle, _, tags) = fixture()
                .map_err(|e| TestCaseError::fail(e.to_string()))?;
            let stem = format!("{prefix}{sep}belle{sep}delphine{sep}{suffix}");
            prop_assert!(guess(&stem, &roster, &tags).people.contains(&belle));
        }

        #[test]
        fn test_guess_never_panics_and_is_deterministic(stem in "\\PC{0,60}") {
            let (roster, _, _, tags) = fixture()
                .map_err(|e| TestCaseError::fail(e.to_string()))?;
            prop_assert_eq!(guess(&stem, &roster, &tags), guess(&stem, &roster, &tags));
        }
    }
}
