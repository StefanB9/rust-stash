//! `cargo xtask check`: the pre-merge checklist, in order, stopping at the
//! first failure.

use std::ffi::OsString;

use anyhow::{Context, Result};
use tracing::info;

use crate::host::Host;

/// The checks, as cargo arguments, cheapest first. The Windows type-check
/// catches code that only breaks the shipped platform when working on
/// another one; `rust-toolchain.toml` installs the target.
const STEPS: [&[&str]; 5] = [
    &["fmt", "--all", "--", "--check"],
    &[
        "clippy",
        "--workspace",
        "--all-targets",
        "--",
        "-D",
        "warnings",
    ],
    &["check", "--workspace", "--all-targets"],
    &[
        "check",
        "--workspace",
        "--all-targets",
        "--target",
        "x86_64-pc-windows-msvc",
    ],
    &["nextest", "run", "--workspace"],
];

/// Runs every check with `cargo`, stopping at the first failure.
pub(crate) fn check(host: &mut impl Host, cargo: &str) -> Result<()> {
    for step in STEPS {
        let args: Vec<OsString> = step.iter().map(OsString::from).collect();
        host.run(cargo, &args)
            .with_context(|| format!("cargo {} failed", step.join(" ")))?;
    }
    info!("all checks passed");
    Ok(())
}

#[cfg(test)]
mod tests {
    use anyhow::{Result, bail};

    use super::*;
    use crate::host::join_args;

    /// Records the commands it is asked to run; fails the one named.
    #[derive(Default)]
    struct FakeHost {
        ran: Vec<String>,
        fail: Option<&'static str>,
    }

    impl Host for FakeHost {
        fn run(&mut self, program: &str, args: &[OsString]) -> Result<()> {
            let line = format!("{program} {}", join_args(args));
            self.ran.push(line);
            if self
                .fail
                .is_some_and(|fail| args.first().is_some_and(|a| a == fail))
            {
                bail!("failed");
            }
            Ok(())
        }
    }

    #[test]
    fn test_check_runs_every_step_in_order() -> Result<()> {
        let mut host = FakeHost::default();
        check(&mut host, "cargo")?;
        assert_eq!(
            host.ran,
            [
                "cargo fmt --all -- --check",
                "cargo clippy --workspace --all-targets -- -D warnings",
                "cargo check --workspace --all-targets",
                "cargo check --workspace --all-targets --target x86_64-pc-windows-msvc",
                "cargo nextest run --workspace",
            ]
        );
        Ok(())
    }

    #[test]
    fn test_check_stops_at_the_first_failure() {
        let mut host = FakeHost {
            fail: Some("clippy"),
            ..FakeHost::default()
        };
        let error = check(&mut host, "cargo").err();
        assert_eq!(host.ran.len(), 2);
        assert!(error.is_some_and(|e| e.to_string().contains("cargo clippy")));
    }
}
