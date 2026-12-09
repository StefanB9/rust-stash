//! Command-line interface.

use clap::Parser;

/// stash: a keyboard-first media library for picking pools.
///
/// The app arrives with milestone 1; until then the binary only starts and
/// logs its version.
#[derive(Debug, Parser)]
#[command(name = "stash", version, about)]
pub(crate) struct Cli {}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;

    #[test]
    fn test_cli_parses_with_no_arguments() -> Result<()> {
        Cli::try_parse_from(["stash"]).context("parse")?;
        Ok(())
    }

    #[test]
    fn test_cli_rejects_unknown_arguments() {
        assert!(Cli::try_parse_from(["stash", "run"]).is_err());
        assert!(Cli::try_parse_from(["stash", "--bogus"]).is_err());
    }
}
