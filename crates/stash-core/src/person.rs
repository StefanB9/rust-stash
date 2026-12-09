//! People, their aliases, and the [`Roster`] that resolves names to people.

use std::fmt;

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::CoreError;

/// A person's stable id within one library; never reused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PersonId(pub u32);

impl fmt::Display for PersonId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Someone who appears in the library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    /// Stable id.
    pub id: PersonId,
    /// Display name.
    pub name: String,
    /// Other names: usernames, stage names, misspellings.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
}

impl Person {
    /// The display name, then every alias.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.name.as_str()).chain(self.aliases.iter().map(String::as_str))
    }

    /// A folder name: lowercase letters and digits, words joined by `-`.
    pub fn slug(&self) -> String {
        let mut slug = String::with_capacity(self.name.len());
        for c in self.name.chars().flat_map(char::to_lowercase) {
            if c.is_alphanumeric() {
                slug.push(c);
            } else if !slug.is_empty() && !slug.ends_with('-') {
                slug.push('-');
            }
        }
        while slug.ends_with('-') {
            slug.pop();
        }
        slug
    }
}

/// The comparison key of a name: lowercase letters and digits only, so
/// `Belle_Delphine`, `belle delphine` and `BelleDelphine` all match.
pub fn name_key(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Everyone in the library. Every name and alias has a distinct
/// [`name_key`], so a name always resolves to at most one person.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Roster {
    people: Vec<Person>,
    next_id: u32,
}

impl Roster {
    /// The shortest name key: shorter ones match too much junk.
    pub const MIN_KEY_LEN: usize = 2;

    /// Everyone, in the order they were added.
    pub fn people(&self) -> &[Person] {
        &self.people
    }

    /// The person with this id.
    pub fn get(&self, id: PersonId) -> Option<&Person> {
        self.people.iter().find(|person| person.id == id)
    }

    /// The display name of `id`, or `"?"` if there is no such person.
    pub fn name_of(&self, id: PersonId) -> &str {
        self.get(id).map_or("?", |person| person.name.as_str())
    }

    /// The person one of whose names has the same [`name_key`] as `name`.
    pub fn resolve(&self, name: &str) -> Option<PersonId> {
        let key = name_key(name);
        if key.is_empty() {
            return None;
        }
        self.people
            .iter()
            .find(|person| person.names().any(|n| name_key(n) == key))
            .map(|person| person.id)
    }

    /// Adds a person; fails if the name is too short or already taken.
    pub fn add(&mut self, name: &str) -> Result<PersonId> {
        let name = self.check_free(name)?;
        let id = PersonId(self.next_id);
        self.next_id += 1;
        self.people.push(Person {
            id,
            name,
            aliases: Vec::new(),
        });
        Ok(id)
    }

    /// Resolves `name`, adding a new person if nobody has it.
    pub fn resolve_or_add(&mut self, name: &str) -> Result<PersonId> {
        match self.resolve(name) {
            Some(id) => Ok(id),
            None => self.add(name),
        }
    }

    /// Gives `id` another name.
    pub fn add_alias(&mut self, id: PersonId, alias: &str) -> Result<()> {
        let alias = self.check_free(alias)?;
        self.person_mut(id)?.aliases.push(alias);
        Ok(())
    }

    /// Renames `id`. The old name stays as an alias, so that old file names
    /// still match; a new name that was one of their aliases stops being one.
    pub fn rename(&mut self, id: PersonId, new_name: &str) -> Result<()> {
        let new_name = new_name.trim();
        let new_key = name_key(new_name);
        if self.resolve(new_name) != Some(id) {
            self.check_free(new_name)?;
        }
        let person = self.person_mut(id)?;
        if name_key(&person.name) == new_key {
            new_name.clone_into(&mut person.name);
            return Ok(());
        }
        person.aliases.retain(|alias| name_key(alias) != new_key);
        let old = std::mem::replace(&mut person.name, new_name.to_owned());
        person.aliases.push(old);
        Ok(())
    }

    /// People with a name whose key starts with the key of `typed` (first) or
    /// contains it, then alphabetical; at most `limit`.
    pub fn search(&self, typed: &str, limit: usize) -> Vec<PersonId> {
        let key = name_key(typed);
        let mut ranked: Vec<(u8, String, PersonId)> = self
            .people
            .iter()
            .filter_map(|person| {
                let rank = person
                    .names()
                    .filter_map(|name| {
                        let name = name_key(name);
                        if name.starts_with(&key) {
                            Some(0)
                        } else if name.contains(&key) {
                            Some(1)
                        } else {
                            None
                        }
                    })
                    .min()?;
                Some((rank, person.name.to_lowercase(), person.id))
            })
            .collect();
        ranked.sort_unstable();
        ranked
            .into_iter()
            .take(limit)
            .map(|(_, _, id)| id)
            .collect()
    }

    fn person_mut(&mut self, id: PersonId) -> Result<&mut Person> {
        self.people
            .iter_mut()
            .find(|person| person.id == id)
            .ok_or_else(|| CoreError::UnknownPerson(id.0).into())
    }

    /// The trimmed name, if it is long enough and nobody has it.
    fn check_free(&self, name: &str) -> Result<String> {
        let trimmed = name.trim();
        if name_key(trimmed).len() < Self::MIN_KEY_LEN {
            return Err(CoreError::InvalidPersonName {
                input: name.to_owned(),
                reason: "needs at least two letters or digits",
            }
            .into());
        }
        if let Some(owner) = self.resolve(trimmed) {
            return Err(CoreError::NameTaken {
                input: trimmed.to_owned(),
                owner: self.name_of(owner).to_owned(),
            }
            .into());
        }
        Ok(trimmed.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn test_name_key_ignores_case_and_separators() {
        assert_eq!(name_key("Belle_Delphine"), "belledelphine");
        assert_eq!(name_key("belle delphine"), "belledelphine");
        assert_eq!(name_key("..."), "");
    }

    #[test]
    fn test_person_slug_and_names() {
        let person = Person {
            id: PersonId(0),
            name: "  Belle  Delphine! ".to_owned(),
            aliases: vec!["bd".to_owned()],
        };
        assert_eq!(person.slug(), "belle-delphine");
        assert_eq!(person.names().count(), 2);
        assert_eq!(PersonId(4).to_string(), "4");
    }

    #[test]
    fn test_roster_add_resolve_and_alias() -> Result<()> {
        let mut roster = Roster::default();
        let belle = roster.add("Belle Delphine").context("add")?;
        roster.add_alias(belle, "bd_official").context("alias")?;
        assert_eq!(roster.resolve("BELLE_DELPHINE"), Some(belle));
        assert_eq!(roster.resolve("bd-official"), Some(belle));
        assert_eq!(roster.resolve("someone"), None);
        assert_eq!(roster.resolve("__"), None);
        assert_eq!(roster.name_of(belle), "Belle Delphine");
        assert_eq!(roster.name_of(PersonId(99)), "?");
        assert_eq!(roster.people().len(), 1);
        assert!(roster.get(belle).is_some());
        Ok(())
    }

    #[test]
    fn test_roster_rejects_taken_and_too_short_names() -> Result<()> {
        let mut roster = Roster::default();
        let belle = roster.add("Belle").context("add")?;
        let taken = roster.add("belle").err().context("taken")?;
        assert!(matches!(
            taken.downcast_ref::<CoreError>(),
            Some(CoreError::NameTaken { .. })
        ));
        let short = roster.add("x").err().context("short")?;
        assert!(matches!(
            short.downcast_ref::<CoreError>(),
            Some(CoreError::InvalidPersonName { .. })
        ));
        assert!(roster.add_alias(belle, "BELLE").is_err());
        let unknown = roster
            .add_alias(PersonId(42), "other")
            .err()
            .context("unknown")?;
        assert_eq!(
            unknown.downcast_ref::<CoreError>(),
            Some(&CoreError::UnknownPerson(42))
        );
        Ok(())
    }

    #[test]
    fn test_roster_resolve_or_add_reuses_existing() -> Result<()> {
        let mut roster = Roster::default();
        let first = roster.resolve_or_add("Ana Lopez").context("first")?;
        let again = roster.resolve_or_add("ana_lopez").context("again")?;
        assert_eq!(first, again);
        assert_eq!(roster.people().len(), 1);
        Ok(())
    }

    #[test]
    fn test_roster_ids_are_never_reused() -> Result<()> {
        let mut roster = Roster::default();
        let a = roster.add("Ana").context("ana")?;
        let b = roster.add("Bea").context("bea")?;
        assert_ne!(a, b);
        Ok(())
    }

    #[test]
    fn test_roster_rename_keeps_old_name_as_alias() -> Result<()> {
        let mut roster = Roster::default();
        let id = roster.add("ana_x").context("add")?;
        roster.rename(id, "Ana X").context("same key")?;
        assert_eq!(roster.name_of(id), "Ana X");
        assert!(roster.get(id).is_some_and(|p| p.aliases.is_empty()));
        roster.rename(id, "Ana Lopez").context("rename")?;
        assert_eq!(roster.name_of(id), "Ana Lopez");
        assert_eq!(roster.resolve("Ana X"), Some(id));
        roster.add("Bea").context("bea")?;
        assert!(roster.rename(id, "bea").is_err());
        assert!(roster.rename(PersonId(77), "Zed").is_err());
        Ok(())
    }

    #[test]
    fn test_roster_rename_to_own_alias_swaps_them() -> Result<()> {
        let mut roster = Roster::default();
        let id = roster.add("Ana").context("add")?;
        roster.add_alias(id, "ana_official").context("alias")?;
        roster.rename(id, "Ana Official").context("rename")?;
        let person = roster.get(id).context("person")?;
        assert_eq!(person.name, "Ana Official");
        assert_eq!(person.aliases, ["Ana"]);
        Ok(())
    }

    #[test]
    fn test_roster_search_prefers_prefix_matches() -> Result<()> {
        let mut roster = Roster::default();
        let joanna = roster.add("Joanna").context("joanna")?;
        let anna = roster.add("Anna").context("anna")?;
        let bob = roster.add("Bob").context("bob")?;
        roster.add_alias(bob, "annabelle_b").context("alias")?;
        assert_eq!(roster.search("an", 10), [anna, bob, joanna]);
        assert_eq!(roster.search("an", 1), [anna]);
        assert_eq!(roster.search("zz", 10), Vec::<PersonId>::new());
        Ok(())
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn test_roster_resolves_any_spelling_of_an_added_name(
            name in "[A-Za-z]{2,12}( [A-Za-z]{2,12})?",
            sep in "[ _.-]",
        ) {
            let mut roster = Roster::default();
            let id = roster.add(&name).map_err(|e| TestCaseError::fail(e.to_string()))?;
            let respelled = name.to_uppercase().replace(' ', &sep);
            prop_assert_eq!(roster.resolve(&respelled), Some(id));
        }

        #[test]
        fn test_roster_never_holds_two_people_with_one_key(
            names in proptest::collection::vec("[A-Za-z _]{1,8}", 0..20),
        ) {
            let mut roster = Roster::default();
            for name in &names {
                let _ = roster.resolve_or_add(name);
            }
            let mut keys: Vec<String> = roster
                .people()
                .iter()
                .flat_map(|p| p.names().map(name_key).collect::<Vec<_>>())
                .collect();
            let total = keys.len();
            keys.sort();
            keys.dedup();
            prop_assert_eq!(keys.len(), total);
        }
    }
}
