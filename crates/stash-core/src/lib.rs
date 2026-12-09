//! Core library for stash: the domain types and logic of the media library,
//! shared by every front end.
//!
//! The core has no I/O and never reads real time or global randomness: time
//! comes through [`WallClock`] and [`Timestamp`]s supplied by the caller, so
//! the same inputs give the same results.

pub mod clock;
pub mod error;
pub mod filename;
pub mod filter;
pub mod id;
pub mod item;
pub mod keymap;
pub mod library;
pub mod media;
pub mod person;
pub mod sort;
pub mod tag;

pub use clock::{Stopwatch, WallClock, WallInstant};
pub use error::CoreError;
pub use filter::{Chip, Filter};
pub use id::ItemId;
pub use item::{Item, ItemFile, RelPath};
pub use keymap::{Action, Chord, Keymap, Scope};
pub use library::Library;
pub use media::{Dimensions, MediaKind, Orientation, Rating, Timestamp};
pub use person::{Person, PersonId, Roster};
pub use sort::Sort;
pub use tag::Tag;
