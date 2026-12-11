//! Domain errors.

use thiserror::Error;

/// Recoverable, matchable errors raised by the core library.
///
/// Public functions return `anyhow::Result`; callers match on a variant with
/// `error.downcast_ref::<CoreError>()`.
#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum CoreError {
    /// Text is not a valid [`Tag`](crate::Tag).
    #[error("invalid tag {input:?}: {reason}")]
    InvalidTag {
        /// The rejected text.
        input: String,
        /// What is wrong with it.
        reason: &'static str,
    },
    /// Text is not a valid person name or alias.
    #[error("invalid person name {input:?}: {reason}")]
    InvalidPersonName {
        /// The rejected text.
        input: String,
        /// What is wrong with it.
        reason: &'static str,
    },
    /// A name or alias already belongs to someone.
    #[error("{input:?} already names {owner:?}")]
    NameTaken {
        /// The rejected name.
        input: String,
        /// The person it already names.
        owner: String,
    },
    /// No person has this id.
    #[error("no person with id {0}")]
    UnknownPerson(u32),
    /// No item has this id.
    #[error("no item {0}")]
    UnknownItem(String),
    /// An item with these bytes is already in the library.
    #[error("item {0} is already in the library")]
    DuplicateItem(String),
    /// Text is not a hex-encoded item id.
    #[error("invalid item id {0:?}")]
    InvalidItemId(String),
    /// Text is not a valid library-relative path.
    #[error("invalid library path {input:?}: {reason}")]
    InvalidPath {
        /// The rejected text.
        input: String,
        /// What is wrong with it.
        reason: &'static str,
    },
    /// A filter query term could not be read.
    #[error("cannot read filter term {term:?}: {reason}")]
    InvalidQuery {
        /// The term.
        term: String,
        /// What is wrong with it.
        reason: &'static str,
    },
    /// A rating outside 0 to 5.
    #[error("invalid rating {0}: ratings run from 0 to 5")]
    InvalidRating(u8),
    /// Text is not a key chord such as `Ctrl+Shift+C`.
    #[error("invalid key {input:?}: {reason}")]
    InvalidKey {
        /// The rejected text.
        input: String,
        /// What is wrong with it.
        reason: &'static str,
    },
    /// A key map binds one chord to two actions in the same place.
    #[error("{chord} is bound twice in the {scope}")]
    DuplicateBinding {
        /// The chord, as the help overlay shows it.
        chord: String,
        /// Where it is bound twice.
        scope: &'static str,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_core_error_display_of_every_variant() {
        let cases = [
            (
                CoreError::InvalidTag {
                    input: String::new(),
                    reason: "is empty",
                },
                "invalid tag \"\": is empty",
            ),
            (
                CoreError::InvalidPersonName {
                    input: "!".to_owned(),
                    reason: "needs at least two letters or digits",
                },
                "invalid person name \"!\": needs at least two letters or digits",
            ),
            (
                CoreError::NameTaken {
                    input: "bd".to_owned(),
                    owner: "Belle".to_owned(),
                },
                "\"bd\" already names \"Belle\"",
            ),
            (CoreError::UnknownPerson(7), "no person with id 7"),
            (CoreError::UnknownItem("ab12".to_owned()), "no item ab12"),
            (
                CoreError::DuplicateItem("ab12".to_owned()),
                "item ab12 is already in the library",
            ),
            (
                CoreError::InvalidItemId("zz".to_owned()),
                "invalid item id \"zz\"",
            ),
            (
                CoreError::InvalidPath {
                    input: "/x".to_owned(),
                    reason: "is empty",
                },
                "invalid library path \"/x\": is empty",
            ),
            (
                CoreError::InvalidQuery {
                    term: "rating>=x".to_owned(),
                    reason: "ratings run from 0 to 5",
                },
                "cannot read filter term \"rating>=x\": ratings run from 0 to 5",
            ),
            (
                CoreError::InvalidRating(9),
                "invalid rating 9: ratings run from 0 to 5",
            ),
            (
                CoreError::InvalidKey {
                    input: "Ctrl+Banana".to_owned(),
                    reason: "unknown key",
                },
                "invalid key \"Ctrl+Banana\": unknown key",
            ),
            (
                CoreError::DuplicateBinding {
                    chord: "Ctrl+L".to_owned(),
                    scope: "grid",
                },
                "Ctrl+L is bound twice in the grid",
            ),
        ];
        for (error, expected) in cases {
            assert_eq!(error.to_string(), expected);
        }
    }
}
