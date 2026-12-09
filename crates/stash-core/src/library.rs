//! [`Library`]: every item and person, and the edits the app makes to them.

use std::collections::BTreeMap;

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::{
    CoreError, ItemId, PersonId, Rating, Roster, Tag,
    item::{Item, RelPath, dhash_distance},
};

/// The library format this build reads and writes.
const VERSION: u32 = 1;

/// Every item and person in one library folder.
///
/// Edits go through methods that keep it consistent: an item names only
/// people in the roster, and no two items share an id.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Stored", into = "Stored")]
pub struct Library {
    items: BTreeMap<ItemId, Item>,
    roster: Roster,
}

/// The serialized form, with a format version.
#[derive(Serialize, Deserialize)]
struct Stored {
    version: u32,
    roster: Roster,
    items: Vec<Item>,
}

impl TryFrom<Stored> for Library {
    type Error = String;

    fn try_from(stored: Stored) -> Result<Self, String> {
        if stored.version != VERSION {
            return Err(format!(
                "library format {} is not supported (this build reads {VERSION})",
                stored.version
            ));
        }
        let mut library = Self {
            items: BTreeMap::new(),
            roster: stored.roster,
        };
        for item in stored.items {
            if let Some(&person) = item
                .people
                .iter()
                .find(|p| library.roster.get(**p).is_none())
            {
                return Err(format!("item {} names unknown person {person}", item.id()));
            }
            if library.items.insert(item.id(), item).is_some() {
                return Err("an item is listed twice".to_owned());
            }
        }
        Ok(library)
    }
}

impl From<Library> for Stored {
    fn from(library: Library) -> Self {
        Self {
            version: VERSION,
            roster: library.roster,
            items: library.items.into_values().collect(),
        }
    }
}

impl Library {
    /// The folder of items with several people assigned.
    pub const MULTIPLE: &str = "_multiple";
    /// Largest [`dhash_distance`] at which two pictures count as near
    /// duplicates.
    pub const NEAR_DUPLICATE_DISTANCE: u32 = 6;
    /// The folder of items with nobody assigned.
    pub const UNFILED: &str = "_unfiled";

    /// Number of items.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether there are no items.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// The item with this id.
    pub fn get(&self, id: ItemId) -> Option<&Item> {
        self.items.get(&id)
    }

    /// Every item, by id.
    pub fn items(&self) -> impl Iterator<Item = &Item> {
        self.items.values()
    }

    /// Everyone.
    pub const fn roster(&self) -> &Roster {
        &self.roster
    }

    /// Everyone, for adding, aliasing and renaming people.
    pub const fn roster_mut(&mut self) -> &mut Roster {
        &mut self.roster
    }

    /// Adds an item. Fails if one with the same id (the same bytes) exists.
    /// Returns, and records on the item, the closest existing item that
    /// looks nearly the same, if any.
    pub fn insert(&mut self, mut item: Item) -> Result<Option<ItemId>> {
        if self.items.contains_key(&item.id()) {
            return Err(CoreError::DuplicateItem(item.id().to_string()).into());
        }
        let near = item.file().dhash.and_then(|hash| {
            self.items
                .values()
                .filter_map(|other| {
                    let distance = dhash_distance(hash, other.file().dhash?);
                    (distance <= Self::NEAR_DUPLICATE_DISTANCE).then_some((distance, other.id()))
                })
                .min()
                .map(|(_, id)| id)
        });
        item.near_duplicate_of = near;
        self.items.insert(item.id(), item);
        Ok(near)
    }

    /// Removes an item and returns it.
    pub fn remove(&mut self, id: ItemId) -> Result<Item> {
        self.items.remove(&id).ok_or_else(|| unknown(id))
    }

    /// Records that an item's file moved.
    pub fn set_path(&mut self, id: ItemId, path: RelPath) -> Result<()> {
        self.item_mut(id)?.set_path(path);
        Ok(())
    }

    /// Rates an item.
    pub fn set_rating(&mut self, id: ItemId, rating: Rating) -> Result<()> {
        self.item_mut(id)?.rating = rating;
        Ok(())
    }

    /// Tags an item; `false` if it already had the tag.
    pub fn add_tag(&mut self, id: ItemId, tag: Tag) -> Result<bool> {
        Ok(self.item_mut(id)?.tags.insert(tag))
    }

    /// Untags an item; `false` if it did not have the tag.
    pub fn remove_tag(&mut self, id: ItemId, tag: &Tag) -> Result<bool> {
        Ok(self.item_mut(id)?.tags.remove(tag))
    }

    /// Says `person` is in an item; `false` if already recorded.
    pub fn assign_person(&mut self, id: ItemId, person: PersonId) -> Result<bool> {
        if self.roster.get(person).is_none() {
            return Err(CoreError::UnknownPerson(person.0).into());
        }
        Ok(self.item_mut(id)?.people.insert(person))
    }

    /// Says `person` is not in an item; `false` if they were not recorded.
    pub fn unassign_person(&mut self, id: ItemId, person: PersonId) -> Result<bool> {
        Ok(self.item_mut(id)?.people.remove(&person))
    }

    /// How many items carry each tag.
    pub fn tag_counts(&self) -> BTreeMap<&Tag, usize> {
        let mut counts = BTreeMap::new();
        for tag in self.items.values().flat_map(|item| &item.tags) {
            *counts.entry(tag).or_insert(0) += 1;
        }
        counts
    }

    /// The folder an item belongs in: its one person's slug,
    /// [`Self::UNFILED`] or [`Self::MULTIPLE`].
    pub fn folder_for(&self, id: ItemId) -> Result<String> {
        let item = self.items.get(&id).ok_or_else(|| unknown(id))?;
        let mut people = item.people.iter();
        Ok(match (people.next(), people.next()) {
            (None, _) => Self::UNFILED.to_owned(),
            (Some(&only), None) => self
                .roster
                .get(only)
                .map_or_else(|| Self::UNFILED.to_owned(), crate::Person::slug),
            (Some(_), Some(_)) => Self::MULTIPLE.to_owned(),
        })
    }

    fn item_mut(&mut self, id: ItemId) -> Result<&mut Item> {
        self.items.get_mut(&id).ok_or_else(|| unknown(id))
    }
}

fn unknown(id: ItemId) -> anyhow::Error {
    CoreError::UnknownItem(id.to_string()).into()
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};
    use proptest::prelude::*;

    use super::*;
    use crate::{Dimensions, MediaKind, Timestamp, item::ItemFile};

    fn item(seed: u8, dhash: Option<u64>) -> Result<Item> {
        let file = ItemFile {
            path: RelPath::new(&format!("_unfiled/{seed}.jpg"))?,
            original_name: format!("{seed}.jpg"),
            kind: MediaKind::Still,
            dimensions: Some(Dimensions::new(800, 600)),
            duration_ms: None,
            bytes: 10,
            dhash,
        };
        Ok(Item::new(
            ItemId::from_bytes([seed; 32]),
            file,
            Timestamp(i64::from(seed)),
        ))
    }

    fn core_error(result: Result<impl std::fmt::Debug>) -> Option<CoreError> {
        result.err()?.downcast_ref::<CoreError>().cloned()
    }

    #[test]
    fn test_library_insert_rejects_exact_duplicates() -> Result<()> {
        let mut library = Library::default();
        assert!(library.is_empty());
        library.insert(item(1, None)?).context("first")?;
        let id = ItemId::from_bytes([1; 32]);
        assert_eq!(
            core_error(library.insert(item(1, None)?)),
            Some(CoreError::DuplicateItem(id.to_string()))
        );
        assert_eq!(library.len(), 1);
        assert!(library.get(id).is_some());
        assert_eq!(library.items().count(), 1);
        Ok(())
    }

    #[test]
    fn test_library_insert_flags_near_duplicates() -> Result<()> {
        let mut library = Library::default();
        library.insert(item(1, Some(0b1111_0000))?)?;
        library.insert(item(2, Some(u64::MAX))?)?;
        let near = library.insert(item(3, Some(0b1111_0011))?)?;
        assert_eq!(near, Some(ItemId::from_bytes([1; 32])));
        let far = library.insert(item(4, Some(0x00FF_00FF_00FF_00FF))?)?;
        assert_eq!(far, None);
        let unhashed = library.insert(item(5, None)?)?;
        assert_eq!(unhashed, None);
        let stored = library.get(ItemId::from_bytes([3; 32])).context("stored")?;
        assert_eq!(
            stored.near_duplicate_of(),
            Some(ItemId::from_bytes([1; 32]))
        );
        Ok(())
    }

    #[test]
    fn test_library_labels_items() -> Result<()> {
        let mut library = Library::default();
        library.insert(item(1, None)?)?;
        let id = ItemId::from_bytes([1; 32]);
        let feet = Tag::new("feet")?;
        assert!(library.add_tag(id, feet.clone())?);
        assert!(!library.add_tag(id, feet.clone())?);
        library.set_rating(id, Rating::new(4)?)?;
        let ana = library.roster_mut().add("Ana")?;
        assert!(library.assign_person(id, ana)?);
        assert!(!library.assign_person(id, ana)?);

        let stored = library.get(id).context("item")?;
        assert!(stored.tags().contains(&feet));
        assert_eq!(stored.rating().stars(), 4);
        assert!(stored.people().contains(&ana));

        assert!(library.remove_tag(id, &feet)?);
        assert!(!library.remove_tag(id, &feet)?);
        assert!(library.unassign_person(id, ana)?);
        assert!(library.get(id).context("item")?.people().is_empty());
        Ok(())
    }

    #[test]
    fn test_library_edits_fail_for_unknown_items_and_people() -> Result<()> {
        let mut library = Library::default();
        let missing = ItemId::from_bytes([9; 32]);
        let unknown = Some(CoreError::UnknownItem(missing.to_string()));
        assert_eq!(
            core_error(library.add_tag(missing, Tag::new("x y")?)),
            unknown
        );
        assert_eq!(
            core_error(library.remove_tag(missing, &Tag::new("x y")?)),
            unknown
        );
        assert_eq!(
            core_error(library.set_rating(missing, Rating::default())),
            unknown
        );
        assert_eq!(
            core_error(library.set_path(missing, RelPath::new("a")?)),
            unknown
        );
        assert_eq!(core_error(library.folder_for(missing)), unknown);
        assert_eq!(core_error(library.remove(missing)), unknown);
        library.insert(item(1, None)?)?;
        let id = ItemId::from_bytes([1; 32]);
        assert_eq!(
            core_error(library.assign_person(id, PersonId(3))),
            Some(CoreError::UnknownPerson(3))
        );
        Ok(())
    }

    #[test]
    fn test_library_folder_for_follows_people() -> Result<()> {
        let mut library = Library::default();
        library.insert(item(1, None)?)?;
        let id = ItemId::from_bytes([1; 32]);
        assert_eq!(library.folder_for(id)?, Library::UNFILED);
        let ana = library.roster_mut().add("Ana Lopez")?;
        library.assign_person(id, ana)?;
        assert_eq!(library.folder_for(id)?, "ana-lopez");
        let bea = library.roster_mut().add("Bea")?;
        library.assign_person(id, bea)?;
        assert_eq!(library.folder_for(id)?, Library::MULTIPLE);
        Ok(())
    }

    #[test]
    fn test_library_set_path_and_remove() -> Result<()> {
        let mut library = Library::default();
        library.insert(item(1, None)?)?;
        let id = ItemId::from_bytes([1; 32]);
        library.set_path(id, RelPath::new("ana/1.jpg")?)?;
        assert_eq!(
            library.get(id).context("item")?.file().path.as_str(),
            "ana/1.jpg"
        );
        let removed = library.remove(id)?;
        assert_eq!(removed.id(), id);
        assert!(library.is_empty());
        Ok(())
    }

    #[test]
    fn test_library_tag_counts() -> Result<()> {
        let mut library = Library::default();
        let feet = Tag::new("feet")?;
        let ass = Tag::new("ass")?;
        for seed in 1..=3 {
            library.insert(item(seed, None)?)?;
            library.add_tag(ItemId::from_bytes([seed; 32]), feet.clone())?;
        }
        library.add_tag(ItemId::from_bytes([1; 32]), ass.clone())?;
        let counts = library.tag_counts();
        assert_eq!(counts.get(&feet), Some(&3));
        assert_eq!(counts.get(&ass), Some(&1));
        Ok(())
    }

    #[test]
    fn test_library_serde_round_trip_and_version_check() -> Result<()> {
        let mut library = Library::default();
        library.insert(item(1, Some(7))?)?;
        let ana = library.roster_mut().add("Ana")?;
        library.assign_person(ItemId::from_bytes([1; 32]), ana)?;
        library.add_tag(ItemId::from_bytes([1; 32]), Tag::new("feet")?)?;
        let json = serde_json::to_string(&library).context("ser")?;
        let back: Library = serde_json::from_str(&json).context("de")?;
        assert_eq!(back, library);

        let future = json.replacen("\"version\":1", "\"version\":99", 1);
        assert!(serde_json::from_str::<Library>(&future).is_err());
        Ok(())
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn test_tag_counts_match_a_recount(
            labels in proptest::collection::vec(proptest::collection::btree_set(0_usize..4, 0..4), 1..10),
        ) {
            let names = ["a1", "b2", "c3", "d4"];
            let mut library = Library::default();
            for (index, tags) in labels.iter().enumerate() {
                let seed = u8::try_from(index).map_err(|e| TestCaseError::fail(e.to_string()))?;
                let to_fail = |e: anyhow::Error| TestCaseError::fail(e.to_string());
                library.insert(item(seed, None).map_err(to_fail)?).map_err(to_fail)?;
                for &tag in tags {
                    let tag = Tag::new(names[tag]).map_err(to_fail)?;
                    library.add_tag(ItemId::from_bytes([seed; 32]), tag).map_err(to_fail)?;
                }
            }
            let counts = library.tag_counts();
            for (index, name) in names.iter().enumerate() {
                let expected = labels.iter().filter(|tags| tags.contains(&index)).count();
                let tag = Tag::new(name).map_err(|e| TestCaseError::fail(e.to_string()))?;
                prop_assert_eq!(counts.get(&tag).copied().unwrap_or(0), expected);
            }
        }
    }
}
