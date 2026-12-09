//! Files behind a trait, so that store and import logic are tested against
//! an in-memory file system.

#[cfg(any(test, feature = "test-support"))]
pub mod mem;

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};

use crate::MediaError;

/// The file operations the library needs. Paths are absolute.
pub trait Fs {
    /// The whole file.
    fn read(&self, path: &Path) -> Result<Vec<u8>>;

    /// Replaces (or creates) a file so that a crash leaves either the old or
    /// the new content, never a mix; creates missing parent folders.
    fn write_atomic(&self, path: &Path, bytes: &[u8]) -> Result<()>;

    /// Moves a file, also across drives; creates missing parent folders.
    /// Refuses to overwrite an existing file.
    fn move_file(&self, from: &Path, to: &Path) -> Result<()>;

    /// Whether a file exists at `path`.
    fn exists(&self, path: &Path) -> bool;

    /// Deletes a file.
    fn remove_file(&self, path: &Path) -> Result<()>;
}

/// The machine's real file system.
#[derive(Debug, Clone, Copy, Default)]
pub struct RealFs;

impl Fs for RealFs {
    fn read(&self, path: &Path) -> Result<Vec<u8>> {
        fs::read(path).map_err(|error| not_found_or(error, path))
    }

    fn write_atomic(&self, path: &Path, bytes: &[u8]) -> Result<()> {
        make_parent(path)?;
        let temp = temp_sibling(path);
        fs::write(&temp, bytes).with_context(|| format!("cannot write {}", temp.display()))?;
        // SAFETY: a rename within one folder replaces the target in one step
        // on Windows (MoveFileExW with REPLACE_EXISTING) and on POSIX.
        if let Err(error) = fs::rename(&temp, path) {
            let _ = fs::remove_file(&temp);
            return Err(error).with_context(|| format!("cannot replace {}", path.display()));
        }
        Ok(())
    }

    fn move_file(&self, from: &Path, to: &Path) -> Result<()> {
        if !from.exists() {
            return Err(MediaError::NotFound(from.display().to_string()).into());
        }
        if to.exists() {
            return Err(MediaError::DestinationExists {
                path: to.display().to_string(),
            }
            .into());
        }
        make_parent(to)?;
        if fs::rename(from, to).is_ok() {
            return Ok(());
        }
        // Another drive: copy, then delete the original only once the copy
        // is complete.
        fs::copy(from, to)
            .with_context(|| format!("cannot copy {} to {}", from.display(), to.display()))?;
        fs::remove_file(from).with_context(|| format!("cannot remove {}", from.display()))
    }

    fn exists(&self, path: &Path) -> bool {
        path.is_file()
    }

    fn remove_file(&self, path: &Path) -> Result<()> {
        fs::remove_file(path).map_err(|error| not_found_or(error, path))
    }
}

fn not_found_or(error: io::Error, path: &Path) -> anyhow::Error {
    if error.kind() == io::ErrorKind::NotFound {
        MediaError::NotFound(path.display().to_string()).into()
    } else {
        anyhow::Error::new(error).context(format!("cannot access {}", path.display()))
    }
}

fn make_parent(path: &Path) -> Result<()> {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => fs::create_dir_all(parent)
            .with_context(|| format!("cannot create folder {}", parent.display())),
        _ => Ok(()),
    }
}

/// `<dir>/.<name>.tmp`, next to the target so that the rename stays on one
/// drive.
fn temp_sibling(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map_or_else(|| "file".into(), |name| name.to_string_lossy());
    path.with_file_name(format!(".{name}.tmp"))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use anyhow::{Context, Result};

    use super::{mem::MemFs, *};
    use crate::MediaError;

    #[test]
    fn test_mem_fs_write_read_move_remove() -> Result<()> {
        let fs = MemFs::default();
        let a = Path::new("/lib/a.jpg");
        let b = Path::new("/lib/sub/b.jpg");
        assert!(!fs.exists(a));
        fs.write_atomic(a, b"one").context("write")?;
        assert!(fs.exists(a));
        assert_eq!(fs.read(a).context("read")?, b"one");
        fs.move_file(a, b).context("move")?;
        assert!(!fs.exists(a));
        assert_eq!(fs.read(b).context("read moved")?, b"one");
        fs.remove_file(b).context("remove")?;
        assert!(!fs.exists(b));
        Ok(())
    }

    #[test]
    fn test_mem_fs_move_refuses_to_overwrite() -> Result<()> {
        let fs = MemFs::default();
        fs.write_atomic(Path::new("/a"), b"a")?;
        fs.write_atomic(Path::new("/b"), b"b")?;
        let error = fs
            .move_file(Path::new("/a"), Path::new("/b"))
            .err()
            .context("refused")?;
        assert!(matches!(
            error.downcast_ref::<MediaError>(),
            Some(MediaError::DestinationExists { .. })
        ));
        assert_eq!(fs.read(Path::new("/b"))?, b"b");
        assert_eq!(fs.read(Path::new("/a"))?, b"a");
        Ok(())
    }

    #[test]
    fn test_mem_fs_missing_files_fail() {
        let fs = MemFs::default();
        let missing = Path::new("/nope");
        for error in [
            fs.read(missing).err(),
            fs.remove_file(missing).err(),
            fs.move_file(missing, Path::new("/x")).err(),
        ] {
            assert!(matches!(
                error.as_ref().and_then(|e| e.downcast_ref::<MediaError>()),
                Some(MediaError::NotFound(_))
            ));
        }
    }
}
