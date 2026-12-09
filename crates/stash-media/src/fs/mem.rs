//! [`MemFs`]: an in-memory [`Fs`] for tests.

use std::{
    cell::RefCell,
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use anyhow::Result;

use super::Fs;
use crate::MediaError;

/// Files held in a map; folders exist implicitly.
#[derive(Debug, Default)]
pub struct MemFs {
    files: RefCell<BTreeMap<PathBuf, Vec<u8>>>,
}

impl MemFs {
    /// Every file path, sorted.
    pub fn paths(&self) -> Vec<PathBuf> {
        self.files.borrow().keys().cloned().collect()
    }
}

impl Fs for MemFs {
    fn read(&self, path: &Path) -> Result<Vec<u8>> {
        self.files
            .borrow()
            .get(path)
            .cloned()
            .ok_or_else(|| MediaError::NotFound(path.display().to_string()).into())
    }

    fn write_atomic(&self, path: &Path, bytes: &[u8]) -> Result<()> {
        self.files
            .borrow_mut()
            .insert(path.to_owned(), bytes.to_vec());
        Ok(())
    }

    fn move_file(&self, from: &Path, to: &Path) -> Result<()> {
        let mut files = self.files.borrow_mut();
        if !files.contains_key(from) {
            return Err(MediaError::NotFound(from.display().to_string()).into());
        }
        if files.contains_key(to) {
            return Err(MediaError::DestinationExists {
                path: to.display().to_string(),
            }
            .into());
        }
        let bytes = files.remove(from).unwrap_or_default();
        files.insert(to.to_owned(), bytes);
        Ok(())
    }

    fn exists(&self, path: &Path) -> bool {
        self.files.borrow().contains_key(path)
    }

    fn remove_file(&self, path: &Path) -> Result<()> {
        self.files
            .borrow_mut()
            .remove(path)
            .map(drop)
            .ok_or_else(|| MediaError::NotFound(path.display().to_string()).into())
    }
}
