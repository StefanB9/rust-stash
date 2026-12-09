//! [`Store`]: loads and saves the library file.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use stash_core::Library;

use crate::{Fs, MediaError, layout};

/// A library folder: its root and the files it is read and written through.
#[derive(Debug)]
pub struct Store<F> {
    fs: F,
    root: PathBuf,
}

impl<F: Fs> Store<F> {
    /// The library rooted at `root`.
    pub fn new(fs: F, root: impl Into<PathBuf>) -> Self {
        Self {
            fs,
            root: root.into(),
        }
    }

    /// The library folder.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The file system.
    pub const fn fs(&self) -> &F {
        &self.fs
    }

    /// Reads the library file; a folder without one is an empty library.
    pub fn load(&self) -> Result<Library> {
        let path = layout::library_file(&self.root);
        let bytes = match self.fs.read(&path) {
            Ok(bytes) => bytes,
            Err(error) if matches!(error.downcast_ref(), Some(MediaError::NotFound(_))) => {
                return Ok(Library::default());
            }
            Err(error) => return Err(error).context("cannot read the library file"),
        };
        serde_json::from_slice(&bytes)
            .with_context(|| format!("cannot understand {}", path.display()))
    }

    /// Writes the library file atomically.
    pub fn save(&self, library: &Library) -> Result<()> {
        let path = layout::library_file(&self.root);
        let json = serde_json::to_vec_pretty(library).context("cannot encode the library")?;
        self.fs
            .write_atomic(&path, &json)
            .with_context(|| format!("cannot save {}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use anyhow::{Context, Result};
    use stash_core::Tag;

    use super::*;
    use crate::fs::mem::MemFs;

    #[test]
    fn test_store_loads_an_empty_library_when_none_exists() -> Result<()> {
        let store = Store::new(MemFs::default(), "/lib");
        let library = store.load().context("load")?;
        assert!(library.is_empty());
        assert_eq!(store.root(), Path::new("/lib"));
        Ok(())
    }

    #[test]
    fn test_store_save_then_load_round_trips() -> Result<()> {
        let store = Store::new(MemFs::default(), "/lib");
        let mut library = Library::default();
        library.roster_mut().add("Ana").context("ana")?;
        store.save(&library).context("save")?;
        assert!(store.fs().exists(Path::new("/lib/.stash/library.json")));
        assert_eq!(store.load().context("load")?, library);
        let _ = Tag::new("unused")?;
        Ok(())
    }

    #[test]
    fn test_store_load_reports_a_corrupt_file() -> Result<()> {
        let store = Store::new(MemFs::default(), "/lib");
        store
            .fs()
            .write_atomic(Path::new("/lib/.stash/library.json"), b"{ not json")?;
        let error = store.load().err().context("corrupt")?;
        assert!(format!("{error:#}").contains("library.json"), "{error:#}");
        Ok(())
    }
}
