//! Importing a file: hash, check for duplicates, probe, guess who is in it
//! from its name, move it into the library folder, and record it.

use std::{collections::BTreeSet, path::Path};

use anyhow::{Context, Result};
use stash_core::{ItemFile, ItemId, Library, MediaKind, Tag, Timestamp, filename, item::Item};

use crate::{Fs, MediaError, Store, layout, probe::probe};

/// What importing one file did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The file is now in the library.
    Added(Added),
    /// The same bytes are already in the library; the file was left alone.
    Duplicate {
        /// The item it duplicates.
        existing: ItemId,
    },
}

/// A newly imported item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Added {
    /// Its id.
    pub id: ItemId,
    /// An item that looks nearly the same, if any.
    pub near_duplicate_of: Option<ItemId>,
    /// Whether the file name named exactly one known person, who was
    /// assigned; otherwise it is in the unfiled pile.
    pub filed: bool,
}

/// Imports `source`: hashes it, skips exact duplicates, probes it, assigns
/// the one person and any known tags its name gives, writes its thumbnail
/// and moves it into the library folder. The caller saves the library.
///
/// A file that cannot be read or decoded is left where it is.
pub fn import_file<F: Fs>(
    store: &Store<F>,
    library: &mut Library,
    source: &Path,
    now: Timestamp,
) -> Result<Outcome> {
    let name = source
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .with_context(|| format!("{} has no file name", source.display()))?;
    let kind = Path::new(&name)
        .extension()
        .and_then(|extension| MediaKind::from_extension(&extension.to_string_lossy()))
        .ok_or_else(|| MediaError::Unsupported { name: name.clone() })?;
    let bytes = store
        .fs()
        .read(source)
        .with_context(|| format!("cannot read {}", source.display()))?;
    let id = ItemId::from_bytes(*blake3::hash(&bytes).as_bytes());
    if library.get(id).is_some() {
        return Ok(Outcome::Duplicate { existing: id });
    }
    let facts = probe(kind, &bytes).with_context(|| format!("cannot import {name}"))?;

    let stem = Path::new(&name)
        .file_stem()
        .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
    let known_tags: BTreeSet<Tag> = library.tag_counts().into_keys().cloned().collect();
    let guess = filename::guess(&stem, library.roster(), &known_tags);

    let file_name = layout::file_name(&name, id);
    let file = ItemFile {
        path: layout::item_path(Library::UNFILED, &file_name)?,
        original_name: name.clone(),
        kind,
        dimensions: facts.dimensions,
        duration_ms: facts.duration_ms,
        bytes: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
        dhash: facts.dhash,
    };
    let near_duplicate_of = library
        .insert(Item::new(id, file, now))
        .context("cannot record the item")?;
    let filed = guess.is_clear();
    if filed {
        for &person in &guess.people {
            library
                .assign_person(id, person)
                .context("cannot assign the person")?;
        }
    }
    for tag in guess.tags {
        library.add_tag(id, tag).context("cannot tag the item")?;
    }
    let folder = library.folder_for(id)?;
    let path = layout::item_path(&folder, &file_name)?;
    library.set_path(id, path.clone())?;

    if let Err(error) = place(store, source, &path, id, facts.thumbnail.as_deref()) {
        let _ = library.remove(id);
        return Err(error).with_context(|| format!("cannot import {name}"));
    }
    Ok(Outcome::Added(Added {
        id,
        near_duplicate_of,
        filed,
    }))
}

/// Writes the thumbnail and moves the file in; undoes the thumbnail if the
/// move fails.
fn place<F: Fs>(
    store: &Store<F>,
    source: &Path,
    path: &stash_core::RelPath,
    id: ItemId,
    thumbnail: Option<&[u8]>,
) -> Result<()> {
    let thumb_path = layout::thumbnail_path(store.root(), id);
    if let Some(thumbnail) = thumbnail {
        store
            .fs()
            .write_atomic(&thumb_path, thumbnail)
            .context("cannot write the thumbnail")?;
    }
    let target = layout::on_disk(store.root(), path);
    if let Err(error) = store.fs().move_file(source, &target) {
        if thumbnail.is_some() {
            let _ = store.fs().remove_file(&thumb_path);
        }
        return Err(error).context("cannot move the file into the library");
    }
    Ok(())
}

/// Moves an item's file to the folder its people now call for (after
/// people were assigned or unassigned). Returns whether it moved.
pub fn relocate<F: Fs>(store: &Store<F>, library: &mut Library, id: ItemId) -> Result<bool> {
    let folder = library.folder_for(id)?;
    let current = library
        .get(id)
        .map(|item| item.file().path.clone())
        .with_context(|| format!("no item {id}"))?;
    if current.as_str().split('/').next() == Some(folder.as_str()) {
        return Ok(false);
    }
    let path = layout::item_path(&folder, current.file_name())?;
    store
        .fs()
        .move_file(
            &layout::on_disk(store.root(), &current),
            &layout::on_disk(store.root(), &path),
        )
        .with_context(|| format!("cannot move {current} to {path}"))?;
    library.set_path(id, path)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use anyhow::{Context, Result, bail};
    use stash_core::{Tag, Timestamp};

    use super::*;
    use crate::{fs::mem::MemFs, probe::picture::tests::png};

    const NOW: Timestamp = Timestamp(1_700_000_000);

    fn setup() -> Result<(Store<MemFs>, Library)> {
        let store = Store::new(MemFs::default(), "/lib");
        let mut library = Library::default();
        let belle = library
            .roster_mut()
            .add("Belle Delphine")
            .context("belle")?;
        library
            .roster_mut()
            .add_alias(belle, "bd_official")
            .context("alias")?;
        Ok((store, library))
    }

    fn added(outcome: Outcome) -> Result<Added> {
        match outcome {
            Outcome::Added(added) => Ok(added),
            Outcome::Duplicate { .. } => bail!("expected Added, got {outcome:?}"),
        }
    }

    #[test]
    fn test_import_moves_a_clearly_named_file_into_its_persons_folder() -> Result<()> {
        let (store, mut library) = setup()?;
        let source = Path::new("/downloads/bd_official_x8s7d6f (2).png");
        store.fs().write_atomic(source, &png(120, 90)?)?;

        let added = added(import_file(&store, &mut library, source, NOW).context("import")?)?;
        assert!(added.filed);
        assert_eq!(added.near_duplicate_of, None);

        let item = library.get(added.id).context("recorded")?;
        let path = item.file().path.as_str();
        assert!(
            path.starts_with("belle-delphine/bd_official_x8s7d6f (2)-"),
            "{path}"
        );
        assert_eq!(item.file().path.extension(), Some("png"));
        assert_eq!(item.file().original_name, "bd_official_x8s7d6f (2).png");
        assert_eq!(item.file().kind, MediaKind::Still);
        assert_eq!(
            item.file().dimensions,
            Some(stash_core::Dimensions::new(120, 90))
        );
        assert_eq!(item.added(), NOW);
        assert!(item.file().dhash.is_some());
        assert_eq!(item.people().len(), 1);

        assert!(!store.fs().exists(source), "moved, not copied");
        assert!(
            store
                .fs()
                .exists(&layout::on_disk(store.root(), &item.file().path))
        );
        assert!(
            store
                .fs()
                .exists(&layout::thumbnail_path(store.root(), added.id))
        );
        Ok(())
    }

    #[test]
    fn test_import_files_unclear_names_as_unfiled() -> Result<()> {
        let (store, mut library) = setup()?;
        let source = Path::new("/downloads/IMG_2034.png");
        store.fs().write_atomic(source, &png(50, 50)?)?;
        let added = added(import_file(&store, &mut library, source, NOW)?)?;
        assert!(!added.filed);
        let item = library.get(added.id).context("item")?;
        assert!(item.file().path.as_str().starts_with("_unfiled/IMG_2034-"));
        assert!(item.people().is_empty());
        Ok(())
    }

    #[test]
    fn test_import_applies_known_tags_from_the_name() -> Result<()> {
        let (store, mut library) = setup()?;
        let first = Path::new("/d/one.png");
        store.fs().write_atomic(first, &png(10, 10)?)?;
        let one = added(import_file(&store, &mut library, first, NOW)?)?;
        library.add_tag(one.id, Tag::new("feet")?)?;

        let second = Path::new("/d/belle_delphine_feet.png");
        store.fs().write_atomic(second, &png(20, 10)?)?;
        let two = added(import_file(&store, &mut library, second, NOW)?)?;
        assert!(
            library
                .get(two.id)
                .context("item")?
                .tags()
                .contains(&Tag::new("feet")?)
        );
        Ok(())
    }

    #[test]
    fn test_import_skips_exact_duplicates_and_leaves_the_source() -> Result<()> {
        let (store, mut library) = setup()?;
        let bytes = png(30, 20)?;
        store.fs().write_atomic(Path::new("/d/a.png"), &bytes)?;
        store
            .fs()
            .write_atomic(Path::new("/d/copy of a.png"), &bytes)?;
        let first = added(import_file(
            &store,
            &mut library,
            Path::new("/d/a.png"),
            NOW,
        )?)?;
        let second = import_file(&store, &mut library, Path::new("/d/copy of a.png"), NOW)?;
        assert_eq!(second, Outcome::Duplicate { existing: first.id });
        assert!(store.fs().exists(Path::new("/d/copy of a.png")));
        assert_eq!(library.len(), 1);
        Ok(())
    }

    #[test]
    fn test_import_flags_near_duplicates() -> Result<()> {
        let (store, mut library) = setup()?;
        store
            .fs()
            .write_atomic(Path::new("/d/big.png"), &png(400, 300)?)?;
        store
            .fs()
            .write_atomic(Path::new("/d/small.png"), &png(200, 150)?)?;
        let big = added(import_file(
            &store,
            &mut library,
            Path::new("/d/big.png"),
            NOW,
        )?)?;
        let small = added(import_file(
            &store,
            &mut library,
            Path::new("/d/small.png"),
            NOW,
        )?)?;
        assert_eq!(small.near_duplicate_of, Some(big.id));
        Ok(())
    }

    #[test]
    fn test_import_reads_video_containers_without_thumbnails() -> Result<()> {
        let (store, mut library) = setup()?;
        let source = Path::new("/d/clip.mp4");
        store.fs().write_atomic(
            source,
            include_bytes!("../tests/fixtures/clip-64x48-1500ms.mp4"),
        )?;
        let added = added(import_file(&store, &mut library, source, NOW)?)?;
        let item = library.get(added.id).context("item")?;
        assert_eq!(item.file().kind, MediaKind::Video);
        assert_eq!(item.file().duration_ms, Some(1500));
        assert!(
            !store
                .fs()
                .exists(&layout::thumbnail_path(store.root(), added.id))
        );
        Ok(())
    }

    #[test]
    fn test_import_rejects_unsupported_and_unreadable_files_untouched() -> Result<()> {
        let (store, mut library) = setup()?;
        store
            .fs()
            .write_atomic(Path::new("/d/notes.txt"), b"hello")?;
        let error = import_file(&store, &mut library, Path::new("/d/notes.txt"), NOW)
            .err()
            .context("unsupported")?;
        assert!(matches!(
            error.downcast_ref::<MediaError>(),
            Some(MediaError::Unsupported { .. })
        ));
        store
            .fs()
            .write_atomic(Path::new("/d/broken.jpg"), b"not a jpeg")?;
        assert!(import_file(&store, &mut library, Path::new("/d/broken.jpg"), NOW).is_err());
        assert!(store.fs().exists(Path::new("/d/broken.jpg")));
        assert!(library.is_empty());
        Ok(())
    }

    #[test]
    fn test_relocate_moves_a_file_after_relabelling() -> Result<()> {
        let (store, mut library) = setup()?;
        let source = Path::new("/d/IMG_1.png");
        store.fs().write_atomic(source, &png(10, 10)?)?;
        let added = added(import_file(&store, &mut library, source, NOW)?)?;
        assert!(
            !relocate(&store, &mut library, added.id)?,
            "already in place"
        );

        let ana = library.roster_mut().add("Ana")?;
        library.assign_person(added.id, ana)?;
        assert!(relocate(&store, &mut library, added.id)?);
        let path = library.get(added.id).context("item")?.file().path.clone();
        assert!(path.as_str().starts_with("ana/IMG_1-"), "{path}");
        assert!(store.fs().exists(&layout::on_disk(store.root(), &path)));
        assert!(
            !store
                .fs()
                .exists(Path::new("/lib/_unfiled").join(path.file_name()).as_path())
        );
        Ok(())
    }
}
