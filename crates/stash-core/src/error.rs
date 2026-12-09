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
        ];
        for (error, expected) in cases {
            assert_eq!(error.to_string(), expected);
        }
    }
}
