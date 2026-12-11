//! Command-line interface.

use std::path::PathBuf;

use clap::Parser;

/// stash: a keyboard-first media library for picking pools.
#[derive(Debug, Parser)]
#[command(name = "stash", version, about)]
pub(crate) struct Cli {
    /// The library folder to open; by default the last one opened.
    pub(crate) library: Option<PathBuf>,
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use anyhow::{Context, Result};

    use super::*;

    #[test]
    fn test_cli_parses_with_no_arguments() -> Result<()> {
        Cli::try_parse_from(["stash"]).context("parse")?;
        Ok(())
    }

    #[test]
    fn test_cli_without_a_folder_opens_the_last_library() -> Result<()> {
        let cli = Cli::try_parse_from(["stash"]).context("parse")?;
        assert_eq!(cli.library, None);
        Ok(())
    }

    #[test]
    fn test_cli_takes_a_library_folder() -> Result<()> {
        let cli = Cli::try_parse_from(["stash", "D:/stash"]).context("parse")?;
        assert_eq!(cli.library, Some(PathBuf::from("D:/stash")));
        Ok(())
    }

    #[test]
    fn test_cli_rejects_unknown_arguments() {
        assert!(Cli::try_parse_from(["stash", "a", "b"]).is_err());
        assert!(Cli::try_parse_from(["stash", "--bogus"]).is_err());
    }
}
