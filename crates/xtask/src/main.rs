//! Project tooling, run as `cargo xtask <task>` (alias in
//! `.cargo/config.toml`).
//!
//! All tooling is Rust: no shell, Python or other scripts in the project.

mod check;
mod cli;
mod demo;
mod host;

use std::{
    env,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result};
use clap::Parser;
use tracing_subscriber::EnvFilter;

use crate::{
    cli::{Cli, Command},
    host::SystemHost,
};

fn main() -> Result<()> {
    let cli = Cli::parse();
    init_tracing().context("failed to initialise tracing")?;
    // Folders typed on the command line are meant from where it was typed.
    let typed_from = env::current_dir().context("cannot read the current folder")?;
    // Tasks use paths relative to the workspace root, wherever cargo was run
    // from.
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .context("xtask is not inside the workspace")?;
    env::set_current_dir(root).with_context(|| format!("cannot enter {}", root.display()))?;
    // Cargo sets CARGO for the programs it runs: use the same toolchain.
    let cargo = env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());

    match cli.command {
        Command::Check => check::check(&mut SystemHost, &cargo),
        Command::Demo { folder, count } => demo(&typed_from.join(folder), count),
    }
}

/// Fills the absolute `folder` with `count` generated samples, staged under
/// `target/` (the current folder is the workspace root).
fn demo(folder: &Path, count: usize) -> Result<()> {
    let staging = absolute(Path::new("target/demo-staging"))?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX)
        });
    let samples = demo::samples(count, demo::FULL_SIDE).context("cannot make the samples")?;
    let store = stash_media::Store::new(stash_media::RealFs, folder);
    let report = demo::fill(&store, &staging, &samples, stash_core::Timestamp(now))?;
    tracing::info!(
        folder = %folder.display(),
        added = report.added,
        duplicates = report.duplicates,
        "open it with `cargo run -p stash -- <folder>` or Ctrl+L"
    );
    Ok(())
}

/// `path` made absolute against the current folder.
fn absolute(path: &Path) -> Result<PathBuf> {
    std::path::absolute(path).with_context(|| format!("cannot resolve {}", path.display()))
}

/// Logs to the console; `RUST_LOG` overrides the default filter.
fn init_tracing() -> Result<()> {
    let filter = EnvFilter::try_from_default_env()
        .or_else(|_| EnvFilter::try_new("info"))
        .context("invalid log filter")?;
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .without_time()
        .try_init()
        .map_err(|error| anyhow::anyhow!(error))
        .context("a global subscriber is already set")
}
