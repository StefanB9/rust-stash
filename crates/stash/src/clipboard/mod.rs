//! The system clipboard behind a trait, so copying is tested without one.

#[cfg(windows)]
mod windows;

use std::path::PathBuf;

use anyhow::Result;
use stash_media::Pasteable;

/// What the app puts on the clipboard. Each call replaces what was there.
pub trait Clipboard {
    /// Files, as Explorer copies them: pastes into upload fields, folders
    /// and chat apps.
    fn put_files(&mut self, paths: &[PathBuf]) -> Result<()>;

    /// A picture.
    fn put_picture(&mut self, picture: &Pasteable) -> Result<()>;

    /// Text.
    fn put_text(&mut self, text: &str) -> Result<()>;
}

/// The machine's clipboard. Windows only for now: elsewhere every copy
/// fails with a message saying so.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClipboard;

#[cfg(not(windows))]
impl Clipboard for SystemClipboard {
    fn put_files(&mut self, _paths: &[PathBuf]) -> Result<()> {
        unsupported()
    }

    fn put_picture(&mut self, _picture: &Pasteable) -> Result<()> {
        unsupported()
    }

    fn put_text(&mut self, _text: &str) -> Result<()> {
        unsupported()
    }
}

#[cfg(not(windows))]
fn unsupported() -> Result<()> {
    anyhow::bail!("copying works on Windows only for now")
}

#[cfg(all(test, not(windows)))]
mod tests {
    use anyhow::Result;

    use super::*;

    #[test]
    fn test_system_clipboard_says_it_needs_windows() -> Result<()> {
        let mut clipboard = SystemClipboard;
        let picture = Pasteable {
            bitmap: Vec::new(),
            png: Vec::new(),
        };
        for failure in [
            clipboard.put_files(&[PathBuf::from("/a.png")]),
            clipboard.put_picture(&picture),
            clipboard.put_text("a"),
        ] {
            let Err(failure) = failure else {
                anyhow::bail!("copied without a clipboard");
            };
            assert!(failure.to_string().contains("Windows"));
        }
        Ok(())
    }
}
