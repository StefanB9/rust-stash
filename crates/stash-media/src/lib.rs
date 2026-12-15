//! The library on disk: files behind the [`Fs`] trait, the JSON store,
//! probing media for size, duration, thumbnails and near-duplicate hashes,
//! and importing files into the library folder.
//!
//! Everything here is I/O around [`stash_core`]'s pure domain model.

pub mod error;
pub mod fs;
pub mod import;
pub mod layout;
pub mod paste;
pub mod probe;
pub mod store;

pub use error::MediaError;
pub use fs::{Fs, RealFs};
pub use import::{Added, Outcome, import_file, relocate};
pub use paste::{Pasteable, pasteable};
pub use store::Store;
