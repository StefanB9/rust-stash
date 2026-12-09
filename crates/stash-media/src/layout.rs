//! Where things live inside the library folder.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use stash_core::{ItemId, RelPath};

/// The app's own folder inside the library.
pub const STASH_DIR: &str = ".stash";

/// Longest kept part of an original file name, in characters.
const MAX_STEM_CHARS: usize = 60;

/// The library file.
pub fn library_file(root: &Path) -> PathBuf {
    root.join(STASH_DIR).join("library.json")
}

/// An item's grid thumbnail.
pub fn thumbnail_path(root: &Path, id: ItemId) -> PathBuf {
    root.join(STASH_DIR)
        .join("thumbs")
        .join(format!("{id}.jpg"))
}

/// Where a library path is on disk.
pub fn on_disk(root: &Path, path: &RelPath) -> PathBuf {
    let mut out = root.to_path_buf();
    out.extend(path.as_str().split('/'));
    out
}

/// The file name an imported file gets: its original stem made safe on
/// every file system (and cut to 60 characters), a dash, the first 8 hex
/// digits of its hash, and its lowercased extension.
pub fn file_name(original: &str, id: ItemId) -> String {
    let (stem, extension) = match original.rfind('.') {
        Some(dot) => (&original[..dot], &original[dot + 1..]),
        None => (original, ""),
    };
    let mut safe: String = stem
        .chars()
        .take(MAX_STEM_CHARS)
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '(' | ')' | '[' | ']') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = safe.trim_matches(' ');
    safe = if trimmed.chars().any(char::is_alphanumeric) {
        trimmed.to_owned()
    } else {
        "item".to_owned()
    };
    let extension: String = extension.to_ascii_lowercase();
    let mut name = String::with_capacity(safe.len() + 15);
    name.push_str(&safe);
    name.push('-');
    name.push_str(&id.short());
    if !extension.is_empty()
        && extension.len() <= 5
        && extension.chars().all(|c| c.is_ascii_alphanumeric())
    {
        name.push('.');
        name.push_str(&extension);
    }
    name
}

/// `folder/name` as a library path.
pub fn item_path(folder: &str, name: &str) -> Result<RelPath> {
    RelPath::new(&format!("{folder}/{name}"))
        .with_context(|| format!("cannot place {name:?} in {folder:?}"))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use anyhow::{Context, Result};
    use proptest::prelude::*;
    use stash_core::ItemId;

    use super::*;

    fn id() -> ItemId {
        ItemId::from_bytes([0xab; 32])
    }

    #[test]
    fn test_layout_paths() -> Result<()> {
        let root = Path::new("/lib");
        assert_eq!(library_file(root), Path::new("/lib/.stash/library.json"));
        assert_eq!(
            thumbnail_path(root, id()),
            Path::new("/lib/.stash/thumbs").join(format!("{}.jpg", id()))
        );
        let rel = RelPath::new("ana/a.jpg").context("rel")?;
        assert_eq!(on_disk(root, &rel), Path::new("/lib/ana/a.jpg"));
        Ok(())
    }

    #[test]
    fn test_file_name_keeps_a_readable_stem_and_adds_the_short_hash() {
        assert_eq!(
            file_name("Belle Delphine (3).JPG", id()),
            "Belle Delphine (3)-abababab.jpg"
        );
        assert_eq!(
            file_name("we/ird:na*me?.png", id()),
            "we_ird_na_me_-abababab.png"
        );
        assert_eq!(file_name("...", id()), "item-abababab");
        assert_eq!(file_name("noext", id()), "noext-abababab");
        let long = format!("{}.gif", "x".repeat(200));
        assert_eq!(
            file_name(&long, id()),
            format!("{}-abababab.gif", "x".repeat(60))
        );
    }

    #[test]
    fn test_item_path_joins_folder_and_name() -> Result<()> {
        let path = item_path("ana-lopez", "a-abababab.jpg").context("path")?;
        assert_eq!(path.as_str(), "ana-lopez/a-abababab.jpg");
        Ok(())
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn test_file_name_is_always_a_safe_path_segment(name in "\\PC{0,80}") {
            let made = file_name(&name, id());
            prop_assert!(RelPath::new(&made).is_ok(), "{made}");
            prop_assert!(!made.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']));
            prop_assert!(!made.starts_with(['.', ' ']));
            prop_assert!(made.contains("-abababab"));
        }
    }
}
