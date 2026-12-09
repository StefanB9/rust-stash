//! Command-line interface of `cargo xtask`.

use std::path::PathBuf;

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
    /// Fills a library folder with generated pictures, GIFs and test clips,
    /// imported as the app would, to try the app before it can import.
    Demo {
        /// The library folder; created if missing, added to if not.
        folder: PathBuf,
        /// How many pictures and GIFs to make.
        #[arg(long, default_value_t = 60)]
        count: usize,
    },
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use anyhow::{Context, Result};

    use super::*;

    #[test]
    fn test_cli_parses_check() -> Result<()> {
        let cli = Cli::try_parse_from(["xtask", "check"]).context("parse")?;
        assert!(matches!(cli.command, Command::Check));
        Ok(())
    }

    #[test]
    fn test_cli_parses_demo_with_default_count() -> Result<()> {
        let cli = Cli::try_parse_from(["xtask", "demo", "D:/demo"]).context("parse")?;
        let Command::Demo { folder, count } = cli.command else {
            anyhow::bail!("not the demo task");
        };
        assert_eq!(folder, PathBuf::from("D:/demo"));
        assert_eq!(count, 60);
        Ok(())
    }

    #[test]
    fn test_cli_parses_demo_count() -> Result<()> {
        let cli = Cli::try_parse_from(["xtask", "demo", "x", "--count", "5"]).context("parse")?;
        assert!(matches!(cli.command, Command::Demo { count: 5, .. }));
        Ok(())
    }

    #[test]
    fn test_cli_demo_needs_a_folder() {
        assert!(Cli::try_parse_from(["xtask", "demo"]).is_err());
    }

    #[test]
    fn test_cli_rejects_unknown_tasks() {
        assert!(Cli::try_parse_from(["xtask"]).is_err());
        assert!(Cli::try_parse_from(["xtask", "deploy"]).is_err());
    }
}
