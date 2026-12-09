use anyhow::Result;
use proptest::prelude::*;

use super::*;
use crate::{Dimensions, ItemFile, ItemId, Library, MediaKind, Rating, RelPath, Tag, Timestamp};

/// One fixture item: seed, kind, size, added, stars, tags, people.
type Spec<'a> = (
    u8,
    MediaKind,
    (u32, u32),
    i64,
    u8,
    &'a [&'a str],
    &'a [PersonId],
);

/// Library fixture: items 1..=4 with assorted labels; Ana and Bea.
pub(crate) fn fixture() -> Result<(Library, PersonId, PersonId)> {
    let mut library = Library::default();
    let ana = library.roster_mut().add("Ana Lopez")?;
    let bea = library.roster_mut().add("Bea")?;
    let specs: [Spec<'_>; 4] = [
        (
            1,
            MediaKind::Still,
            (1080, 1920),
            100,
            5,
            &["feet", "outdoor"],
            &[ana],
        ),
        (2, MediaKind::Gif, (640, 480), 200, 3, &["feet"], &[bea]),
        (3, MediaKind::Video, (1920, 1080), 300, 0, &[], &[ana, bea]),
        (4, MediaKind::Still, (1000, 1000), 400, 4, &["outdoor"], &[]),
    ];
    for (seed, kind, (w, h), added, stars, tags, people) in specs {
        let id = ItemId::from_bytes([seed; 32]);
        let file = ItemFile {
            path: RelPath::new(&format!("x/{seed}"))?,
            original_name: format!("{seed}"),
            kind,
            dimensions: Some(Dimensions::new(w, h)),
            duration_ms: None,
            bytes: 1,
            dhash: None,
        };
        library.insert(Item::new(id, file, Timestamp(added)))?;
        library.set_rating(id, Rating::new(stars)?)?;
        for tag in tags {
            library.add_tag(id, Tag::new(tag)?)?;
        }
        for &person in people {
            library.assign_person(id, person)?;
        }
    }
    Ok((library, ana, bea))
}

fn seeds(library: &Library, filter: &Filter) -> Vec<u8> {
    filter
        .apply(library)
        .iter()
        .map(|id| id.as_bytes()[0])
        .collect()
}

#[test]
fn test_empty_filter_matches_everything() -> Result<()> {
    let (library, _, _) = fixture()?;
    let filter = Filter::default();
    assert!(filter.is_empty());
    assert_eq!(seeds(&library, &filter), [1, 2, 3, 4]);
    Ok(())
}

#[test]
fn test_people_are_ored_tags_are_anded() -> Result<()> {
    let (library, ana, bea) = fixture()?;
    let mut filter = Filter::default();
    filter.add(Chip::Person(ana));
    assert_eq!(seeds(&library, &filter), [1, 3]);
    filter.add(Chip::Person(bea));
    assert_eq!(seeds(&library, &filter), [1, 2, 3]);

    let mut filter = Filter::default();
    filter.add(Chip::Tag(Tag::new("feet")?));
    assert_eq!(seeds(&library, &filter), [1, 2]);
    filter.add(Chip::Tag(Tag::new("outdoor")?));
    assert_eq!(seeds(&library, &filter), [1]);
    Ok(())
}

#[test]
fn test_each_chip_kind_filters() -> Result<()> {
    let (library, _, _) = fixture()?;
    let cases: Vec<(Chip, Vec<u8>)> = vec![
        (Chip::NotTag(Tag::new("feet")?), vec![3, 4]),
        (Chip::Kind(MediaKind::Still), vec![1, 4]),
        (Chip::MinRating(Rating::new(4)?), vec![1, 4]),
        (Chip::Orientation(Orientation::Portrait), vec![1]),
        (Chip::Orientation(Orientation::Square), vec![4]),
        (Chip::MinShortSide(1000), vec![1, 3, 4]),
        (Chip::AddedAfter(Timestamp(250)), vec![3, 4]),
        (Chip::AddedBefore(Timestamp(250)), vec![1, 2]),
        (Chip::Unfiled, vec![4]),
    ];
    for (chip, expected) in cases {
        let mut filter = Filter::default();
        filter.add(chip.clone());
        assert_eq!(seeds(&library, &filter), expected, "{chip:?}");
    }
    Ok(())
}

#[test]
fn test_kinds_are_ored() -> Result<()> {
    let (library, _, _) = fixture()?;
    let mut filter = Filter::default();
    filter.add(Chip::Kind(MediaKind::Gif));
    filter.add(Chip::Kind(MediaKind::Video));
    assert_eq!(seeds(&library, &filter), [2, 3]);
    Ok(())
}

#[test]
fn test_items_without_dimensions_fail_size_chips() -> Result<()> {
    let mut library = Library::default();
    let file = ItemFile {
        path: RelPath::new("a")?,
        original_name: "a".to_owned(),
        kind: MediaKind::Video,
        dimensions: None,
        duration_ms: None,
        bytes: 1,
        dhash: None,
    };
    library.insert(Item::new(ItemId::from_bytes([1; 32]), file, Timestamp(0)))?;
    for chip in [
        Chip::MinShortSide(1),
        Chip::Orientation(Orientation::Square),
    ] {
        let mut filter = Filter::default();
        filter.add(chip);
        assert_eq!(filter.apply(&library), Vec::<ItemId>::new());
    }
    Ok(())
}

#[test]
fn test_add_keeps_order_dedups_and_replaces_single_valued_chips() -> Result<()> {
    let feet = Tag::new("feet")?;
    let mut filter = Filter::default();
    assert!(filter.add(Chip::Tag(feet.clone())));
    assert!(!filter.add(Chip::Tag(feet.clone())));
    filter.add(Chip::MinRating(Rating::new(2)?));
    filter.add(Chip::Unfiled);
    filter.add(Chip::MinRating(Rating::new(4)?));
    assert_eq!(
        filter.chips(),
        [
            Chip::Tag(feet.clone()),
            Chip::Unfiled,
            Chip::MinRating(Rating::new(4)?)
        ]
    );
    // A tag and its exclusion contradict: the newer wins.
    filter.add(Chip::NotTag(feet.clone()));
    assert!(!filter.chips().contains(&Chip::Tag(feet.clone())));
    assert!(filter.chips().contains(&Chip::NotTag(feet)));
    Ok(())
}

#[test]
fn test_remove_pop_and_clear() {
    let mut filter = Filter::default();
    filter.add(Chip::Unfiled);
    filter.add(Chip::Kind(MediaKind::Gif));
    assert!(filter.remove(&Chip::Unfiled));
    assert!(!filter.remove(&Chip::Unfiled));
    assert_eq!(filter.pop(), Some(Chip::Kind(MediaKind::Gif)));
    assert_eq!(filter.pop(), None);
    filter.add(Chip::Unfiled);
    filter.clear();
    assert!(filter.is_empty());
}

#[test]
fn test_chip_labels() -> Result<()> {
    let (library, ana, _) = fixture()?;
    let roster = library.roster();
    let cases = [
        (Chip::Person(ana), "Ana Lopez"),
        (Chip::Tag(Tag::new("big ass")?), "#big ass"),
        (Chip::NotTag(Tag::new("feet")?), "not #feet"),
        (Chip::Kind(MediaKind::Gif), "gif"),
        (Chip::MinRating(Rating::new(4)?), "★4+"),
        (Chip::Orientation(Orientation::Portrait), "portrait"),
        (Chip::MinShortSide(1080), "≥1080p"),
        (Chip::AddedAfter(Timestamp(0)), "after 1970-01-01"),
        (Chip::AddedBefore(Timestamp(0)), "before 1970-01-01"),
        (Chip::Unfiled, "unfiled"),
    ];
    for (chip, label) in cases {
        assert_eq!(chip.label(roster), label);
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    #[test]
    fn test_adding_a_chip_never_widens_the_result_except_people_and_kinds(
        picks in proptest::collection::vec(0_usize..9, 0..6),
        extra in 0_usize..9,
    ) {
        let (library, ana, _) = fixture().map_err(|e| TestCaseError::fail(e.to_string()))?;
        let to_fail = |e: anyhow::Error| TestCaseError::fail(e.to_string());
        let palette = [
            Chip::Tag(Tag::new("feet").map_err(to_fail)?),
            Chip::NotTag(Tag::new("outdoor").map_err(to_fail)?),
            Chip::MinRating(Rating::new(3).map_err(to_fail)?),
            Chip::Orientation(Orientation::Portrait),
            Chip::MinShortSide(700),
            Chip::AddedAfter(Timestamp(150)),
            Chip::AddedBefore(Timestamp(350)),
            Chip::Unfiled,
            Chip::Person(ana),
        ];
        let mut filter = Filter::default();
        for pick in picks {
            filter.add(palette[pick].clone());
        }
        let before: std::collections::BTreeSet<ItemId> = filter.apply(&library).into_iter().collect();
        let had_person = filter.chips().iter().any(|c| matches!(c, Chip::Person(_)));
        let chip = palette[extra].clone();
        let replaces = !matches!(chip, Chip::Tag(_) | Chip::NotTag(_) | Chip::Person(_) | Chip::Kind(_));
        let widens = matches!(chip, Chip::Person(_)) && had_person;
        filter.add(chip);
        let after: std::collections::BTreeSet<ItemId> = filter.apply(&library).into_iter().collect();
        if !replaces && !widens {
            prop_assert!(after.is_subset(&before));
        }
    }

    #[test]
    fn test_apply_agrees_with_matches(picks in proptest::collection::vec(0_usize..4, 0..4)) {
        let (library, ana, bea) = fixture().map_err(|e| TestCaseError::fail(e.to_string()))?;
        let palette = [Chip::Person(ana), Chip::Person(bea), Chip::Unfiled, Chip::Kind(MediaKind::Still)];
        let mut filter = Filter::default();
        for pick in picks {
            filter.add(palette[pick].clone());
        }
        let expected: Vec<ItemId> = library.items().filter(|i| filter.matches(i)).map(Item::id).collect();
        prop_assert_eq!(filter.apply(&library), expected);
    }
}
