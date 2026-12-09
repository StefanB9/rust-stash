//! Media-layer errors.

use thiserror::Error;

/// Recoverable, matchable errors of the media layer.
///
/// Public functions return `anyhow::Result`; callers match on a variant with
/// `error.downcast_ref::<MediaError>()`.
#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum MediaError {
    /// The file's extension is not one the library takes.
    #[error("{name:?} is not a file type the library takes")]
    Unsupported {
        /// The file name.
        name: String,
    },
    /// A move would overwrite a file.
    #[error("{path} already exists")]
    DestinationExists {
        /// The path that is taken.
        path: String,
    },
    /// A video container could not be read.
    #[error("not a readable {format} file: {reason}")]
    BadContainer {
        /// The container format.
        format: &'static str,
        /// What is wrong.
        reason: &'static str,
    },
    /// There is no file at a path.
    #[error("no file at {0}")]
    NotFound(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_media_error_display_of_every_variant() {
        let cases = [
            (
                MediaError::Unsupported {
                    name: "notes.txt".to_owned(),
                },
                "\"notes.txt\" is not a file type the library takes",
            ),
            (
                MediaError::DestinationExists {
                    path: "ana/a.jpg".to_owned(),
                },
                "ana/a.jpg already exists",
            ),
            (
                MediaError::BadContainer {
                    format: "MP4",
                    reason: "no moov box",
                },
                "not a readable MP4 file: no moov box",
            ),
            (MediaError::NotFound("x/y".to_owned()), "no file at x/y"),
        ];
        for (error, expected) in cases {
            assert_eq!(error.to_string(), expected);
        }
    }
}
