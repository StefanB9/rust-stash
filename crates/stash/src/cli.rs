//! Command-line interface.

use clap::{Args, Parser, Subcommand};

/// stash command-line runner.
#[derive(Debug, Parser)]
#[command(name = "stash", version, about)]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub(crate) command: Command,
}

/// Commands.
#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    /// Run once and exit.
    Run(RunArgs),
}

/// Options for `run`.
#[derive(Debug, Args)]
pub(crate) struct RunArgs {
    /// Name of the run: ASCII letters, digits, '-' and '_'.
    #[arg(long, default_value = "default")]
    pub(crate) name: String,
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;

    #[test]
    fn test_cli_run_defaults_and_name() -> Result<()> {
        let Command::Run(args) = Cli::try_parse_from(["stash", "run"])
            .context("parse")?
            .command;
        assert_eq!(args.name, "default");
        let Command::Run(args) = Cli::try_parse_from(["stash", "run", "--name", "x"])
            .context("parse")?
            .command;
        assert_eq!(args.name, "x");
        Ok(())
    }

    #[test]
    fn test_cli_rejects_unknown_commands() {
        assert!(Cli::try_parse_from(["stash"]).is_err());
        assert!(Cli::try_parse_from(["stash", "deploy"]).is_err());
    }
}
