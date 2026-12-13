//! Copying an item: what goes on the clipboard is worked out from the
//! library on the UI thread, read from disk off it, then handed to a
//! [`Clipboard`].

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use stash_core::{ItemId, Library, MediaKind};
use stash_media::{Fs, Pasteable, layout, pasteable};

use crate::clipboard::Clipboard;

/// What of an item a copy puts on the clipboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyAs {
    /// The file itself: pastes into upload fields, Explorer and chat apps.
    File,
    /// The picture, for programs that take pictures but not files.
    Picture,
    /// The file's full path, as text.
    Path,
}

/// One copy to make.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    how: CopyAs,
    path: PathBuf,
}

/// What a job puts on the clipboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Payload {
    /// Files, as Explorer copies them.
    Files(Vec<PathBuf>),
    /// A picture.
    Picture(Pasteable),
    /// Text.
    Text(String),
}

impl Job {
    /// Copying `item`, from the library in the folder `root`, as `how`.
    /// Refuses a picture copy of anything but a still: a GIF would paste
    /// as its first frame, which is never what was meant.
    pub fn new(library: &Library, root: &Path, item: ItemId, how: CopyAs) -> Result<Self> {
        let file = library
            .get(item)
            .with_context(|| format!("item {item} is not in the library"))?
            .file();
        if how == CopyAs::Picture && file.kind != MediaKind::Still {
            bail!(
                "Shift+C copies stills only: press C to copy this {} as a file",
                file.kind.as_str()
            );
        }
        Ok(Self {
            how,
            path: layout::on_disk(root, &file.path),
        })
    }

    /// Reads what the clipboard needs. Slow for a large picture, so the app
    /// runs it off the UI thread.
    pub fn prepare<F: Fs>(&self, fs: &F) -> Result<Payload> {
        if !fs.exists(&self.path) {
            bail!("{} is missing", self.path.display());
        }
        Ok(match self.how {
            CopyAs::File => Payload::Files(vec![self.path.clone()]),
            CopyAs::Path => Payload::Text(self.path.display().to_string()),
            CopyAs::Picture => {
                let bytes = fs.read(&self.path)?;
                let picture = pasteable(&bytes)
                    .with_context(|| format!("cannot read {}", self.path.display()))?;
                Payload::Picture(picture)
            }
        })
    }

    /// The status line once the copy is on the clipboard.
    pub fn done(&self) -> String {
        let name = self
            .path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        match self.how {
            CopyAs::File => format!("Copied the file {name}"),
            CopyAs::Picture => format!("Copied the picture {name}"),
            CopyAs::Path => format!("Copied the path of {name}"),
        }
    }
}

/// Puts `payload` on `clipboard`.
pub fn deliver<C: Clipboard>(clipboard: &mut C, payload: &Payload) -> Result<()> {
    match payload {
        Payload::Files(paths) => clipboard.put_files(paths),
        Payload::Picture(picture) => clipboard.put_picture(picture),
        Payload::Text(text) => clipboard.put_text(text),
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use anyhow::{Context, Result};
    use image::{ImageFormat, Rgba, RgbaImage};
    use stash_core::{Dimensions, Item, ItemFile, MediaKind, RelPath, Timestamp};
    use stash_media::{fs::mem::MemFs, layout};

    use super::*;

    /// One item of each kind: 1 a still, 2 a GIF, 3 a video.
    fn library() -> Result<Library> {
        let mut library = Library::default();
        for (n, kind, name) in [
            (1, MediaKind::Still, "beach-0101.png"),
            (2, MediaKind::Gif, "wave-0202.gif"),
            (3, MediaKind::Video, "clip-0303.mp4"),
        ] {
            let file = ItemFile {
                path: RelPath::new(&format!("belle/{name}"))?,
                original_name: name.to_owned(),
                kind,
                dimensions: Some(Dimensions::new(4, 2)),
                duration_ms: None,
                bytes: 1,
                dhash: None,
            };
            library.insert(Item::new(id(n), file, Timestamp(i64::from(n))))?;
        }
        Ok(library)
    }

    fn id(n: u8) -> ItemId {
        ItemId::from_bytes([n; 32])
    }

    fn root() -> PathBuf {
        PathBuf::from("/library")
    }

    fn on_disk(name: &str) -> Result<PathBuf> {
        Ok(layout::on_disk(
            &root(),
            &RelPath::new(&format!("belle/{name}"))?,
        ))
    }

    fn png() -> Result<Vec<u8>> {
        let mut bytes = Cursor::new(Vec::new());
        RgbaImage::from_pixel(4, 2, Rgba([1, 2, 3, 255]))
            .write_to(&mut bytes, ImageFormat::Png)
            .context("cannot encode the sample")?;
        Ok(bytes.into_inner())
    }

    /// The library's files on an in-memory disk.
    fn disk() -> Result<MemFs> {
        let fs = MemFs::default();
        fs.write_atomic(&on_disk("beach-0101.png")?, &png()?)?;
        fs.write_atomic(&on_disk("wave-0202.gif")?, b"gif")?;
        fs.write_atomic(&on_disk("clip-0303.mp4")?, b"mp4")?;
        Ok(fs)
    }

    /// Remembers what was put on it.
    #[derive(Debug, Default)]
    struct FakeClipboard {
        files: Vec<PathBuf>,
        picture: Option<Pasteable>,
        text: Option<String>,
    }

    impl Clipboard for FakeClipboard {
        fn put_files(&mut self, paths: &[PathBuf]) -> Result<()> {
            self.files = paths.to_vec();
            Ok(())
        }

        fn put_picture(&mut self, picture: &Pasteable) -> Result<()> {
            self.picture = Some(picture.clone());
            Ok(())
        }

        fn put_text(&mut self, text: &str) -> Result<()> {
            self.text = Some(text.to_owned());
            Ok(())
        }
    }

    #[test]
    fn test_job_file_copies_the_file_on_disk() -> Result<()> {
        let job = Job::new(&library()?, &root(), id(3), CopyAs::File)?;
        let payload = job.prepare(&disk()?)?;
        assert_eq!(payload, Payload::Files(vec![on_disk("clip-0303.mp4")?]));
        assert_eq!(job.done(), "Copied the file clip-0303.mp4");
        Ok(())
    }

    #[test]
    fn test_job_path_copies_the_full_path_as_text() -> Result<()> {
        let job = Job::new(&library()?, &root(), id(1), CopyAs::Path)?;
        let payload = job.prepare(&disk()?)?;
        let expected = on_disk("beach-0101.png")?.display().to_string();
        assert_eq!(payload, Payload::Text(expected));
        assert_eq!(job.done(), "Copied the path of beach-0101.png");
        Ok(())
    }

    #[test]
    fn test_job_picture_decodes_the_still() -> Result<()> {
        let job = Job::new(&library()?, &root(), id(1), CopyAs::Picture)?;
        let Payload::Picture(picture) = job.prepare(&disk()?)? else {
            anyhow::bail!("not a picture");
        };
        assert_eq!(picture, stash_media::pasteable(&png()?)?);
        assert_eq!(job.done(), "Copied the picture beach-0101.png");
        Ok(())
    }

    #[test]
    fn test_job_picture_refuses_gifs_and_videos() -> Result<()> {
        let library = library()?;
        for (n, kind) in [(2, "gif"), (3, "video")] {
            let Err(refusal) = Job::new(&library, &root(), id(n), CopyAs::Picture) else {
                anyhow::bail!("item {n} was copied as a picture");
            };
            let text = refusal.to_string();
            assert!(text.contains("stills only"), "{text}");
            assert!(text.contains(kind), "{text}");
        }
        Ok(())
    }

    #[test]
    fn test_job_new_refuses_an_unknown_item() -> Result<()> {
        assert!(Job::new(&library()?, &root(), id(9), CopyAs::File).is_err());
        Ok(())
    }

    #[test]
    fn test_job_prepare_reports_a_missing_file() -> Result<()> {
        let job = Job::new(&library()?, &root(), id(3), CopyAs::File)?;
        let Err(failure) = job.prepare(&MemFs::default()) else {
            anyhow::bail!("copied a file that is not there");
        };
        assert!(format!("{failure:#}").contains("clip-0303.mp4"));
        Ok(())
    }

    #[test]
    fn test_deliver_puts_each_payload_on_the_clipboard() -> Result<()> {
        let mut clipboard = FakeClipboard::default();
        let files = vec![on_disk("clip-0303.mp4")?];
        deliver(&mut clipboard, &Payload::Files(files.clone()))?;
        assert_eq!(clipboard.files, files);

        let picture = stash_media::pasteable(&png()?)?;
        deliver(&mut clipboard, &Payload::Picture(picture.clone()))?;
        assert_eq!(clipboard.picture, Some(picture));

        deliver(&mut clipboard, &Payload::Text("C:\\x.png".to_owned()))?;
        assert_eq!(clipboard.text.as_deref(), Some("C:\\x.png"));
        Ok(())
    }
}
