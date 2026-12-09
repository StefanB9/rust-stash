//! [`Name`]: a validated identifier, the pattern for domain newtypes.

use std::fmt;

use anyhow::Result;

use crate::CoreError;

/// A short identifier: 1 to [`Name::MAX_LEN`] ASCII letters, digits, `-` or
/// `_`.
///
/// Validated at construction, so every `Name` in the program is well formed.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Name(String);

impl Name {
    /// The longest name, in bytes.
    pub const MAX_LEN: usize = 64;

    /// Validates `input` as a name.
    pub fn new(input: &str) -> Result<Self> {
        let reject = |reason| CoreError::InvalidName {
            input: input.to_owned(),
            reason,
        };
        if input.is_empty() {
            return Err(reject("is empty").into());
        }
        if input.len() > Self::MAX_LEN {
            return Err(reject("is longer than 64 bytes").into());
        }
        if !input
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
        {
            return Err(reject("may only hold ASCII letters, digits, '-' and '_'").into());
        }
        Ok(Self(input.to_owned()))
    }

    /// The name as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};
    use proptest::prelude::*;

    use super::*;

    fn reason(input: &str) -> Option<&'static str> {
        match Name::new(input).err()?.downcast_ref::<CoreError>()? {
            CoreError::InvalidName { reason, .. } => Some(reason),
        }
    }

    #[test]
    fn test_name_new_accepts_letters_digits_dash_underscore() -> Result<()> {
        let name = Name::new("stash-01_a").context("valid name")?;
        assert_eq!(name.as_str(), "stash-01_a");
        assert_eq!(name.to_string(), "stash-01_a");
        Ok(())
    }

    #[test]
    fn test_name_new_rejects_empty_input() {
        assert_eq!(reason(""), Some("is empty"));
    }

    #[test]
    fn test_name_new_rejects_overlong_input() {
        assert!(Name::new(&"a".repeat(Name::MAX_LEN)).is_ok());
        assert_eq!(
            reason(&"a".repeat(Name::MAX_LEN + 1)),
            Some("is longer than 64 bytes")
        );
    }

    #[test]
    fn test_name_new_rejects_other_characters() {
        for input in ["a b", "ä", "a.b", "a/b"] {
            assert_eq!(
                reason(input),
                Some("may only hold ASCII letters, digits, '-' and '_'"),
                "{input}"
            );
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn test_name_new_round_trips_valid_names(input in "[A-Za-z0-9_-]{1,64}") {
            let name = Name::new(&input).map_err(|error| TestCaseError::fail(error.to_string()))?;
            prop_assert_eq!(name.as_str(), input.as_str());
        }

        #[test]
        fn test_name_new_rejects_any_forbidden_character(
            prefix in "[a-z]{0,10}",
            bad in "[^A-Za-z0-9_-]",
            suffix in "[a-z]{0,10}",
        ) {
            let input = format!("{prefix}{bad}{suffix}");
            prop_assert!(Name::new(&input).is_err());
        }
    }
}
