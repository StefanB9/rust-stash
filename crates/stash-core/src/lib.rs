//! Core library for stash: domain types and logic shared by all binaries.
//!
//! The core has no I/O and never reads real time: time comes through
//! [`WallClock`], implemented by each front end, so tests are deterministic.

pub mod clock;
pub mod error;
pub mod name;

pub use clock::{Stopwatch, WallClock, WallInstant};
pub use error::CoreError;
pub use name::Name;
