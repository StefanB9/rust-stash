//! stash entry point.

// A release build is a windowed app with no console behind it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod browser;
mod cli;
mod clipboard;
mod config;
mod copy;
mod layout;
mod recency;
mod ui;

use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use clap::Parser;
use tracing::info;
use tracing_subscriber::EnvFilter;

use crate::{cli::Cli, ui::Launch};

fn main() -> Result<()> {
    let cli = Cli::parse();
    init_tracing().context("failed to initialise tracing")?;
    info!(version = env!("CARGO_PKG_VERSION"), "stash starting");
    let config_path = config::config_path(|name| std::env::var_os(name))
        .context("cannot find where to keep the settings")?;
    ui::run(Launch {
        config_path,
        library: cli.library,
        seed: clock_seed(),
    })
}

/// Seeds the shuffles from the clock, so each start shuffles differently.
/// The core stays deterministic: it only ever sees this number.
fn clock_seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            elapsed.as_secs() ^ u64::from(elapsed.subsec_nanos()) << 32
        })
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
