//! The machine's processes, behind a trait so that xtask's logic is tested
//! with fakes.

use std::{ffi::OsString, process::Command};

use anyhow::{Context, Result, bail};
use tracing::info;

/// Side effects of a task, so that task logic can be tested with a fake.
pub(crate) trait Host {
    /// Runs a program to completion, failing on a non-zero exit.
    fn run(&mut self, program: &str, args: &[OsString]) -> Result<()>;
}

/// Formats command-line arguments for human-readable logging.
pub(crate) fn join_args(args: &[OsString]) -> String {
    let mut rendered = String::new();
    for (index, arg) in args.iter().enumerate() {
        if index > 0 {
            rendered.push(' ');
        }
        rendered.push_str(&arg.to_string_lossy());
    }
    rendered
}

/// The real machine.
pub(crate) struct SystemHost;

impl Host for SystemHost {
    fn run(&mut self, program: &str, args: &[OsString]) -> Result<()> {
        info!(program, args = %join_args(args), "running");
        let status = Command::new(program)
            .args(args)
            .status()
            .with_context(|| format!("cannot start {program}"))?;
        if !status.success() {
            bail!("{program} failed with {status}");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_join_args_separates_with_spaces() {
        let args: Vec<OsString> = ["fmt", "--all"].into_iter().map(OsString::from).collect();
        assert_eq!(join_args(&args), "fmt --all");
        assert_eq!(join_args(&[]), "");
    }
}
