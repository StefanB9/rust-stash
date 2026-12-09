//! `RealFs` against a temporary directory: the one place the media layer
//! touches the real disk in tests.

use anyhow::{Context, Result};
use stash_media::{Fs, MediaError, RealFs};

#[test]
fn test_real_fs_write_read_move_remove() -> Result<()> {
    let dir = tempfile::tempdir().context("tempdir")?;
    let fs = RealFs;
    let a = dir.path().join("nested").join("a.bin");
    let b = dir.path().join("other").join("deeper").join("b.bin");
    fs.write_atomic(&a, b"first").context("write")?;
    fs.write_atomic(&a, b"second").context("overwrite")?;
    assert_eq!(fs.read(&a).context("read")?, b"second");
    fs.move_file(&a, &b).context("move")?;
    assert!(!fs.exists(&a));
    assert_eq!(fs.read(&b).context("read moved")?, b"second");
    fs.remove_file(&b).context("remove")?;
    assert!(!fs.exists(&b));
    Ok(())
}

#[test]
fn test_real_fs_move_refuses_to_overwrite() -> Result<()> {
    let dir = tempfile::tempdir().context("tempdir")?;
    let fs = RealFs;
    let a = dir.path().join("a");
    let b = dir.path().join("b");
    fs.write_atomic(&a, b"a")?;
    fs.write_atomic(&b, b"b")?;
    let error = fs.move_file(&a, &b).err().context("refused")?;
    assert!(matches!(
        error.downcast_ref::<MediaError>(),
        Some(MediaError::DestinationExists { .. })
    ));
    assert_eq!(fs.read(&b)?, b"b");
    Ok(())
}

#[test]
fn test_real_fs_write_atomic_leaves_no_temp_files() -> Result<()> {
    let dir = tempfile::tempdir().context("tempdir")?;
    let fs = RealFs;
    fs.write_atomic(&dir.path().join("lib.json"), b"{}")?;
    let names: Vec<String> = std::fs::read_dir(dir.path())?
        .map(|entry| entry.map(|e| e.file_name().to_string_lossy().into_owned()))
        .collect::<std::io::Result<_>>()?;
    assert_eq!(names, ["lib.json"]);
    Ok(())
}
