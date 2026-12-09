//! Command-line interface of `cargo xtask`.

use clap::{Parser, Subcommand};

/// Project tooling for stash.
#[derive(Debug, Parser)]
#[command(name = "cargo xtask", about)]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub(crate) command: Command,
}

/// Tasks.
#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    /// The pre-merge checks: fmt, clippy, check and nextest.
    Check,
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;

    #[test]
    fn test_cli_parses_check() -> Result<()> {
        let cli = Cli::try_parse_from(["xtask", "check"]).context("parse")?;
        assert!(matches!(cli.command, Command::Check));
        Ok(())
    }

    #[test]
    fn test_cli_rejects_unknown_tasks() {
        assert!(Cli::try_parse_from(["xtask"]).is_err());
        assert!(Cli::try_parse_from(["xtask", "deploy"]).is_err());
    }
}
