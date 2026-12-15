//! The Windows clipboard, through `clipboard-win`.

use std::path::PathBuf;

use anyhow::{Context, Result, anyhow};
use clipboard_win::{Clipboard as Opened, raw};
use stash_media::Pasteable;

use super::{Clipboard, SystemClipboard};

/// How often to retry when another program holds the clipboard open; 5 ms
/// apart, as Chrome does.
const OPEN_ATTEMPTS: usize = 10;

impl Clipboard for SystemClipboard {
    fn put_files(&mut self, paths: &[PathBuf]) -> Result<()> {
        let paths = paths
            .iter()
            .map(|path| {
                path.to_str()
                    .with_context(|| format!("{} is not valid Unicode", path.display()))
            })
            .collect::<Result<Vec<&str>>>()?;
        let _open = open()?;
        empty()?;
        raw::set_file_list(&paths).map_err(|code| anyhow!("cannot put the file there: {code}"))
    }

    fn put_picture(&mut self, picture: &Pasteable) -> Result<()> {
        let png = raw::register_format("PNG").context("cannot register the PNG format")?;
        let _open = open()?;
        empty()?;
        raw::set_bitmap(&picture.bitmap)
            .map_err(|code| anyhow!("cannot put the bitmap there: {code}"))?;
        raw::set_without_clear(png.get(), &picture.png)
            .map_err(|code| anyhow!("cannot put the PNG there: {code}"))
    }

    fn put_text(&mut self, text: &str) -> Result<()> {
        let _open = open()?;
        empty()?;
        raw::set_string(text).map_err(|code| anyhow!("cannot put the text there: {code}"))
    }
}

/// Opens the clipboard until the guard drops.
fn open() -> Result<Opened> {
    Opened::new_attempts(OPEN_ATTEMPTS).map_err(|code| anyhow!("cannot open the clipboard: {code}"))
}

/// `set_file_list` and `set_bitmap` add to what is there rather than replace
/// it, so the old content goes first.
fn empty() -> Result<()> {
    raw::empty().map_err(|code| anyhow!("cannot empty the clipboard: {code}"))
}
