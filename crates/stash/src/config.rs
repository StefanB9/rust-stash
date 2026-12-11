//! The app's own settings: which library folder to open. Kept in
//! `%APPDATA%\stash\config.json`, outside any library.

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use stash_media::{Fs, MediaError};

/// The settings file's name inside the app's folder.
const FILE: &str = "config.json";

/// The app's folder inside the platform's settings folder.
const APP_DIR: &str = "stash";

/// The app's settings.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Config {
    /// The library folder opened at start; `None` until one is chosen.
    pub library: Option<PathBuf>,
}

/// Where the settings live: `%APPDATA%\stash\config.json` on Windows,
/// `$XDG_CONFIG_HOME/stash` or `~/.config/stash` elsewhere. `var` reads an
/// environment variable, so tests need not touch the real environment.
pub fn config_path(var: impl Fn(&str) -> Option<OsString>) -> Result<PathBuf> {
    let set = |name: &str| {
        var(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    let base = set("APPDATA")
        .or_else(|| set("XDG_CONFIG_HOME"))
        .or_else(|| set("HOME").map(|home| home.join(".config")));
    let Some(base) = base else {
        bail!("neither APPDATA, XDG_CONFIG_HOME nor HOME is set");
    };
    Ok(base.join(APP_DIR).join(FILE))
}

impl Config {
    /// Reads the settings; a missing file means defaults.
    pub fn load(fs: &impl Fs, path: &Path) -> Result<Self> {
        let bytes = match fs.read(path) {
            Ok(bytes) => bytes,
            Err(error) if matches!(error.downcast_ref(), Some(MediaError::NotFound(_))) => {
                return Ok(Self::default());
            }
            Err(error) => return Err(error).context("cannot read the settings"),
        };
        serde_json::from_slice(&bytes)
            .with_context(|| format!("cannot understand {}", path.display()))
    }

    /// Writes the settings, replacing the file in one step.
    pub fn save(&self, fs: &impl Fs, path: &Path) -> Result<()> {
        let bytes = serde_json::to_vec_pretty(self).context("cannot encode the settings")?;
        fs.write_atomic(path, &bytes)
            .with_context(|| format!("cannot write {}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use std::{ffi::OsString, path::PathBuf};

    use anyhow::{Context, Result};
    use stash_media::{Fs, fs::mem::MemFs};

    use super::*;

    fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
        move |name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| OsString::from(value))
        }
    }

    #[test]
    fn test_config_path_uses_appdata() -> Result<()> {
        let path = config_path(env(&[("APPDATA", "C:/Users/me/AppData/Roaming")]))?;
        assert_eq!(
            path,
            PathBuf::from("C:/Users/me/AppData/Roaming/stash/config.json")
        );
        Ok(())
    }

    #[test]
    fn test_config_path_falls_back_to_xdg_then_home() -> Result<()> {
        let xdg = config_path(env(&[("XDG_CONFIG_HOME", "/cfg"), ("HOME", "/home/me")]))?;
        assert_eq!(xdg, PathBuf::from("/cfg/stash/config.json"));
        let home = config_path(env(&[("HOME", "/home/me")]))?;
        assert_eq!(home, PathBuf::from("/home/me/.config/stash/config.json"));
        Ok(())
    }

    #[test]
    fn test_config_path_ignores_empty_variables() -> Result<()> {
        let path = config_path(env(&[("APPDATA", ""), ("HOME", "/home/me")]))?;
        assert_eq!(path, PathBuf::from("/home/me/.config/stash/config.json"));
        Ok(())
    }

    #[test]
    fn test_config_path_without_any_home_fails() {
        assert!(config_path(env(&[])).is_err());
    }

    #[test]
    fn test_config_load_missing_is_default() -> Result<()> {
        let fs = MemFs::default();
        let config = Config::load(&fs, &PathBuf::from("/c/config.json"))?;
        assert_eq!(config, Config::default());
        assert_eq!(config.library, None);
        Ok(())
    }

    #[test]
    fn test_config_round_trips() -> Result<()> {
        let fs = MemFs::default();
        let path = PathBuf::from("/c/config.json");
        let config = Config {
            library: Some(PathBuf::from("/media/stash")),
        };
        config.save(&fs, &path)?;
        assert_eq!(Config::load(&fs, &path)?, config);
        Ok(())
    }

    #[test]
    fn test_config_load_rejects_garbage() -> Result<()> {
        let fs = MemFs::default();
        let path = PathBuf::from("/c/config.json");
        fs.write_atomic(&path, b"{not json").context("write")?;
        let error = Config::load(&fs, &path)
            .err()
            .context("garbage was accepted")?;
        assert!(format!("{error:#}").contains("config.json"));
        Ok(())
    }

    #[test]
    fn test_config_load_ignores_unknown_fields() -> Result<()> {
        let fs = MemFs::default();
        let path = PathBuf::from("/c/config.json");
        fs.write_atomic(&path, br#"{"library":"/l","later":1}"#)
            .context("write")?;
        let config = Config::load(&fs, &path)?;
        assert_eq!(config.library, Some(PathBuf::from("/l")));
        Ok(())
    }
}
