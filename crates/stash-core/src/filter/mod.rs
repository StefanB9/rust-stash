//! [`Filter`]: what the filter bar selects, as an ordered list of [`Chip`]s.
//!
//! People and kinds are alternatives (any of them matches); every other chip
//! must hold. The chips keep the order they were added in, so the bar can
//! show them as typed and Backspace can take off the last one.

pub mod query;

use serde::{Deserialize, Serialize};

use crate::{
    Item, ItemId, Library, MediaKind, Orientation, PersonId, Rating, Roster, Tag, Timestamp,
};

/// One condition in the filter bar.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "chip", content = "value")]
pub enum Chip {
    /// The person is in the item (people are alternatives).
    Person(PersonId),
    /// The item has the tag.
    Tag(Tag),
    /// The item does not have the tag.
    NotTag(Tag),
    /// The item is of this kind (kinds are alternatives).
    Kind(MediaKind),
    /// At least this many stars.
    MinRating(Rating),
    /// This orientation.
    Orientation(Orientation),
    /// The shorter side has at least this many pixels.
    MinShortSide(u32),
    /// Added at or after this time.
    AddedAfter(Timestamp),
    /// Added before this time.
    AddedBefore(Timestamp),
    /// Nobody assigned.
    Unfiled,
}

impl Chip {
    /// What the chip shows in the filter bar.
    pub fn label(&self, roster: &Roster) -> String {
        match self {
            Self::Person(id) => roster.name_of(*id).to_owned(),
            Self::Tag(tag) => format!("#{tag}"),
            Self::NotTag(tag) => format!("not #{tag}"),
            Self::Kind(kind) => kind.as_str().to_owned(),
            Self::MinRating(rating) => format!("★{}+", rating.stars()),
            Self::Orientation(orientation) => orientation.as_str().to_owned(),
            Self::MinShortSide(pixels) => format!("≥{pixels}p"),
            Self::AddedAfter(time) => format!("after {time}"),
            Self::AddedBefore(time) => format!("before {time}"),
            Self::Unfiled => "unfiled".to_owned(),
        }
    }

    /// Whether only one chip of this variant makes sense at a time.
    const fn is_single_valued(&self) -> bool {
        matches!(
            self,
            Self::MinRating(_)
                | Self::Orientation(_)
                | Self::MinShortSide(_)
                | Self::AddedAfter(_)
                | Self::AddedBefore(_)
                | Self::Unfiled
        )
    }

    /// The chip this one contradicts, if any: a tag and its exclusion.
    fn opposite(&self) -> Option<Self> {
        match self {
            Self::Tag(tag) => Some(Self::NotTag(tag.clone())),
            Self::NotTag(tag) => Some(Self::Tag(tag.clone())),
            _ => None,
        }
    }

    /// Whether a single-condition chip holds for an item. People and kinds
    /// are combined across chips by [`Filter::matches`].
    fn holds(&self, item: &Item) -> bool {
        let dimensions = item.file().dimensions;
        match self {
            Self::Person(id) => item.people().contains(id),
            Self::Tag(tag) => item.tags().contains(tag),
            Self::NotTag(tag) => !item.tags().contains(tag),
            Self::Kind(kind) => item.file().kind == *kind,
            Self::MinRating(rating) => item.rating() >= *rating,
            Self::Orientation(orientation) => {
                dimensions.is_some_and(|d| d.orientation() == *orientation)
            }
            Self::MinShortSide(pixels) => dimensions.is_some_and(|d| d.short_side() >= *pixels),
            Self::AddedAfter(time) => item.added() >= *time,
            Self::AddedBefore(time) => item.added() < *time,
            Self::Unfiled => item.people().is_empty(),
        }
    }
}

/// The filter bar's chips, in the order they were added.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Filter {
    chips: Vec<Chip>,
}

impl Filter {
    /// The chips, oldest first.
    pub fn chips(&self) -> &[Chip] {
        &self.chips
    }

    /// Whether there are no chips: everything matches.
    pub fn is_empty(&self) -> bool {
        self.chips.is_empty()
    }

    /// Adds a chip at the end; `false` if it is already there. A chip of a
    /// single-valued variant replaces the earlier one, and a tag replaces its
    /// exclusion (and the other way round).
    pub fn add(&mut self, chip: Chip) -> bool {
        if self.chips.contains(&chip) {
            return false;
        }
        let opposite = chip.opposite();
        let single = chip.is_single_valued();
        self.chips.retain(|existing| {
            let same_variant =
                single && std::mem::discriminant(existing) == std::mem::discriminant(&chip);
            !same_variant && Some(existing) != opposite.as_ref()
        });
        self.chips.push(chip);
        true
    }

    /// Removes a chip; `false` if it was not there.
    pub fn remove(&mut self, chip: &Chip) -> bool {
        let before = self.chips.len();
        self.chips.retain(|existing| existing != chip);
        self.chips.len() != before
    }

    /// Removes and returns the newest chip.
    pub fn pop(&mut self) -> Option<Chip> {
        self.chips.pop()
    }

    /// Removes every chip.
    pub fn clear(&mut self) {
        self.chips.clear();
    }

    /// Whether an item passes: any person chip, any kind chip, and every
    /// other chip.
    pub fn matches(&self, item: &Item) -> bool {
        let any_of = |pick: fn(&Chip) -> bool| {
            let mut relevant = self.chips.iter().filter(|chip| pick(chip)).peekable();
            relevant.peek().is_none() || relevant.any(|chip| chip.holds(item))
        };
        any_of(|chip| matches!(chip, Chip::Person(_)))
            && any_of(|chip| matches!(chip, Chip::Kind(_)))
            && self
                .chips
                .iter()
                .filter(|chip| !matches!(chip, Chip::Person(_) | Chip::Kind(_)))
                .all(|chip| chip.holds(item))
    }

    /// The ids of every item in the library that passes, in id order.
    pub fn apply(&self, library: &Library) -> Vec<ItemId> {
        library
            .items()
            .filter(|item| self.matches(item))
            .map(Item::id)
            .collect()
    }
}

#[cfg(test)]
pub(crate) mod tests;
