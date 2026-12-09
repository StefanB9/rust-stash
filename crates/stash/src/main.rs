//! stash entry point.

mod cli;
mod clock;

use anyhow::{Context, Result};
use clap::Parser;
use stash_core::{Name, Stopwatch};
use tracing::info;
use tracing_subscriber::EnvFilter;

use crate::{
    cli::{Cli, Command},
    clock::SystemClock,
};

fn main() -> Result<()> {
    let cli = Cli::parse();
    init_tracing().context("failed to initialise tracing")?;
    info!(version = env!("CARGO_PKG_VERSION"), "stash starting");
    match cli.command {
        Command::Run(args) => {
            let clock = SystemClock::new();
            let stopwatch = Stopwatch::start(&clock);
            let name = Name::new(&args.name).context("invalid --name")?;
            info!(%name, "run started");
            info!(wall_ms = stopwatch.elapsed().as_millis(), "run finished");
        }
    }
    Ok(())
}

/// Logs to the console; `RUST_LOG` overrides the default filter.
fn init_tracing() -> Result<()> {
    let filter = EnvFilter::try_from_default_env()
        .or_else(|_| EnvFilter::try_new("info,stash=debug,stash_core=debug"))
        .context("invalid log filter")?;
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .try_init()
        .map_err(|error| anyhow::anyhow!(error))
        .context("a global subscriber is already set")
}
