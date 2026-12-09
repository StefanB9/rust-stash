//! Domain errors.

use thiserror::Error;

/// Recoverable, matchable errors raised by the core library.
///
/// Public functions return `anyhow::Result`; callers match on a variant with
/// `error.downcast_ref::<CoreError>()`.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum CoreError {
    /// Text is not a valid [`Name`](crate::Name).
    #[error("invalid name {input:?}: {reason}")]
    InvalidName {
        /// The rejected text.
        input: String,
        /// What is wrong with it.
        reason: &'static str,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_core_error_invalid_name_display() {
        let error = CoreError::InvalidName {
            input: "a b".to_owned(),
            reason: "contains a space",
        };
        assert_eq!(error.to_string(), "invalid name \"a b\": contains a space");
    }
}
