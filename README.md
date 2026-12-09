# stash

A Rust workspace skeleton, carved from the engineering setup of
[aerocosm](https://github.com/StefanB9/aerocosm): nightly toolchain, strict workspace lints,
a pure core library, a CLI binary with tracing, and Rust-only project tooling (`cargo xtask`).

Plans live in [`docs/plan/`](docs/plan/), engineering rules in [`CLAUDE.md`](CLAUDE.md).

## Prerequisites

- **Rust nightly.** `rust-toolchain.toml` selects it; `rustup` installs it on first use.
- **cargo-nextest**, the test runner:

  ```bash
  curl -LsSf https://get.nexte.st/latest/linux | tar zxf - -C ~/.cargo/bin
  ```

## Automated checks

```bash
cargo xtask check
```

runs, in order and stopping at the first failure: `cargo fmt --all -- --check`,
`cargo clippy --workspace --all-targets -- -D warnings`, `cargo check --workspace --all-targets`,
the same check for `--target x86_64-pc-windows-msvc` (the shipped platform; `rust-toolchain.toml`
installs the target) and `cargo nextest run --workspace`.

## Running

```bash
cargo run -p stash
```

`RUST_LOG` overrides the default log filter (`info,stash=debug,stash_core=debug`).

## Workspace

| Crate | Role |
|-------|------|
| `stash-core` | Library: domain types and logic, no I/O, no real time |
| `stash` | Command-line binary, tracing setup |
| `xtask` | Project tooling: `cargo xtask check` |

## Starting a new project from it

1. Rename the crates (`stash`, `stash-core`) in `Cargo.toml`, their manifests, the `use`
   paths, the log filter in `crates/stash/src/main.rs`, and this README and `CLAUDE.md`.
2. Replace the example domain code (`Name`, `Stopwatch`) with your own; keep the patterns:
   validated newtypes, `thiserror` domain errors, side effects behind traits.
