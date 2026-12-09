//! Keys and modifiers: read from text like `Ctrl+Shift+C`, from the GUI's
//! key events, and shown in the help overlay.

use std::{fmt, str::FromStr};

use crate::CoreError;

/// A key without a printable character.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Named {
    /// Arrow up.
    Up,
    /// Arrow down.
    Down,
    /// Arrow left.
    Left,
    /// Arrow right.
    Right,
    /// Home.
    Home,
    /// End.
    End,
    /// Page up.
    PageUp,
    /// Page down.
    PageDown,
    /// Enter.
    Enter,
    /// The space bar.
    Space,
    /// Escape.
    Escape,
    /// Backspace.
    Backspace,
    /// Tab.
    Tab,
    /// Delete.
    Delete,
}

impl Named {
    /// Every named key.
    pub const ALL: [Self; 14] = [
        Self::Up,
        Self::Down,
        Self::Left,
        Self::Right,
        Self::Home,
        Self::End,
        Self::PageUp,
        Self::PageDown,
        Self::Enter,
        Self::Space,
        Self::Escape,
        Self::Backspace,
        Self::Tab,
        Self::Delete,
    ];

    /// The name the GUI toolkit reports, lowercase.
    const fn event_name(self) -> &'static str {
        match self {
            Self::Up => "up",
            Self::Down => "down",
            Self::Left => "left",
            Self::Right => "right",
            Self::Home => "home",
            Self::End => "end",
            Self::PageUp => "pageup",
            Self::PageDown => "pagedown",
            Self::Enter => "enter",
            Self::Space => "space",
            Self::Escape => "escape",
            Self::Backspace => "backspace",
            Self::Tab => "tab",
            Self::Delete => "delete",
        }
    }

    /// The name the help overlay shows.
    const fn display_name(self) -> &'static str {
        match self {
            Self::Up => "Up",
            Self::Down => "Down",
            Self::Left => "Left",
            Self::Right => "Right",
            Self::Home => "Home",
            Self::End => "End",
            Self::PageUp => "PgUp",
            Self::PageDown => "PgDn",
            Self::Enter => "Enter",
            Self::Space => "Space",
            Self::Escape => "Esc",
            Self::Backspace => "Backspace",
            Self::Tab => "Tab",
            Self::Delete => "Del",
        }
    }

    /// Reads a key name in any case, including the short display names.
    fn from_name(name: &str) -> Option<Self> {
        let lower = name.to_ascii_lowercase();
        let aliased = match lower.as_str() {
            "esc" => "escape",
            "pgup" => "pageup",
            "pgdn" => "pagedown",
            "del" => "delete",
            "return" => "enter",
            other => other,
        };
        Self::ALL
            .into_iter()
            .find(|key| key.event_name() == aliased)
    }
}

/// A key: a printable character or a named key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Key {
    /// A printable character; letters are kept lowercase.
    Char(char),
    /// A key without a character.
    Named(Named),
}

impl Key {
    /// Reads a key name: one printable character or a named key.
    fn from_name(name: &str) -> Option<Self> {
        let mut chars = name.chars();
        if let (Some(only), None) = (chars.next(), chars.next())
            && !only.is_control()
            && !only.is_whitespace()
        {
            return Some(Self::Char(only.to_ascii_lowercase()));
        }
        Named::from_name(name).map(Self::Named)
    }

    /// Whether the key is a symbol, whose character already shows the shift
    /// that typed it.
    fn is_symbol(self) -> bool {
        matches!(self, Self::Char(c) if !c.is_alphanumeric())
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Char(c) => write!(f, "{}", c.to_uppercase()),
            Self::Named(named) => f.write_str(named.display_name()),
        }
    }
}

/// The modifier keys held with a key.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[allow(clippy::struct_excessive_bools)] // one flag per physical modifier key
pub struct Mods {
    /// Control.
    pub ctrl: bool,
    /// Shift.
    pub shift: bool,
    /// Alt.
    pub alt: bool,
}

/// A key with its modifiers, such as `Ctrl+Shift+C`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Chord {
    key: Key,
    mods: Mods,
}

impl Chord {
    /// A chord. Shift is dropped for symbol keys: `?` already is Shift+/, and
    /// keyboards differ in which symbols need it.
    pub fn new(key: Key, mods: Mods) -> Self {
        let key = match key {
            Key::Char(c) => Key::Char(c.to_ascii_lowercase()),
            named @ Key::Named(_) => named,
        };
        let shift = mods.shift && !key.is_symbol();
        Self {
            key,
            mods: Mods { shift, ..mods },
        }
    }

    /// The chord of a key event, from the toolkit's lowercase key name;
    /// `None` for keys no binding can use, such as a lone modifier.
    pub fn from_event(key: &str, mods: Mods) -> Option<Self> {
        Key::from_name(key).map(|key| Self::new(key, mods))
    }

    /// The key.
    pub const fn key(self) -> Key {
        self.key
    }

    /// The modifiers.
    pub const fn mods(self) -> Mods {
        self.mods
    }
}

impl fmt::Display for Chord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.mods.ctrl {
            f.write_str("Ctrl+")?;
        }
        if self.mods.shift {
            f.write_str("Shift+")?;
        }
        if self.mods.alt {
            f.write_str("Alt+")?;
        }
        write!(f, "{}", self.key)
    }
}

impl FromStr for Chord {
    type Err = CoreError;

    /// Reads `Ctrl+Shift+C`, `PageUp`, `Ctrl++`: modifiers, then one key,
    /// joined by `+`, in any case.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let invalid = |reason| CoreError::InvalidKey {
            input: text.to_owned(),
            reason,
        };
        // A lone `+`, or a trailing `++`, is the plus key itself.
        let (mods_text, key_text) = match text.strip_suffix("++") {
            Some(rest) => (Some(rest), "+"),
            None if text == "+" => (None, text),
            None => match text.rsplit_once('+') {
                Some((rest, key)) => (Some(rest), key),
                None => (None, text),
            },
        };
        let key = Key::from_name(key_text).ok_or_else(|| invalid("unknown key"))?;
        let mut mods = Mods::default();
        for name in mods_text.into_iter().flat_map(|rest| rest.split('+')) {
            match name.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => mods.ctrl = true,
                "shift" => mods.shift = true,
                "alt" => mods.alt = true,
                _ => return Err(invalid("unknown modifier")),
            }
        }
        Ok(Self::new(key, mods))
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result, bail};
    use proptest::prelude::*;

    use super::*;

    fn chord(text: &str) -> Result<Chord> {
        text.parse::<Chord>()
            .with_context(|| format!("cannot parse {text:?}"))
    }

    #[test]
    fn test_chord_parses_modifiers_and_letter() -> Result<()> {
        let parsed = chord("Ctrl+Shift+C")?;
        assert_eq!(parsed.key(), Key::Char('c'));
        assert_eq!(
            parsed.mods(),
            Mods {
                ctrl: true,
                shift: true,
                alt: false
            }
        );
        Ok(())
    }

    #[test]
    fn test_chord_parse_is_case_insensitive() -> Result<()> {
        assert_eq!(chord("ctrl+l")?, chord("CTRL+L")?);
        assert_eq!(chord("pageup")?, chord("PageUp")?);
        Ok(())
    }

    #[test]
    fn test_chord_parses_named_keys() -> Result<()> {
        assert_eq!(chord("Esc")?.key(), Key::Named(Named::Escape));
        assert_eq!(chord("Escape")?.key(), Key::Named(Named::Escape));
        assert_eq!(chord("Space")?.key(), Key::Named(Named::Space));
        assert_eq!(chord("PageDown")?.key(), Key::Named(Named::PageDown));
        assert_eq!(chord("Up")?.key(), Key::Named(Named::Up));
        Ok(())
    }

    #[test]
    fn test_chord_parses_plus_as_key() -> Result<()> {
        let parsed = chord("Ctrl++")?;
        assert_eq!(parsed.key(), Key::Char('+'));
        assert!(parsed.mods().ctrl);
        Ok(())
    }

    #[test]
    fn test_chord_parse_rejects_unknown_key() {
        assert!("Ctrl+Banana".parse::<Chord>().is_err());
        assert!("".parse::<Chord>().is_err());
        assert!("Hyper+A".parse::<Chord>().is_err());
    }

    #[test]
    fn test_chord_parse_error_is_invalid_key() -> Result<()> {
        let Err(error) = "Ctrl+Banana".parse::<Chord>() else {
            bail!("parsed an unknown key");
        };
        assert!(matches!(error, CoreError::InvalidKey { .. }));
        Ok(())
    }

    #[test]
    fn test_chord_ignores_shift_on_symbols() -> Result<()> {
        // A symbol already shows the shift that typed it: `?` is Shift+/.
        assert_eq!(chord("Shift+?")?, chord("?")?);
        assert_ne!(chord("Shift+C")?, chord("C")?);
        Ok(())
    }

    #[test]
    fn test_chord_display_is_readable() -> Result<()> {
        assert_eq!(chord("ctrl+shift+c")?.to_string(), "Ctrl+Shift+C");
        assert_eq!(chord("pagedown")?.to_string(), "PgDn");
        assert_eq!(chord("ctrl+=")?.to_string(), "Ctrl+=");
        assert_eq!(chord("?")?.to_string(), "?");
        Ok(())
    }

    #[test]
    fn test_chord_from_event_matches_parsed() -> Result<()> {
        let mods = Mods {
            ctrl: true,
            shift: false,
            alt: false,
        };
        assert_eq!(Chord::from_event("l", mods), Some(chord("Ctrl+L")?));
        assert_eq!(
            Chord::from_event("pageup", Mods::default()),
            Some(chord("PageUp")?)
        );
        assert_eq!(Chord::from_event("shift", Mods::default()), None);
        Ok(())
    }

    fn any_key() -> impl Strategy<Value = Key> {
        prop_oneof![
            proptest::char::range('a', 'z').prop_map(Key::Char),
            proptest::char::range('0', '9').prop_map(Key::Char),
            proptest::sample::select(vec!['?', '=', '-', '+', '/', ',', '.']).prop_map(Key::Char),
            proptest::sample::select(Named::ALL.to_vec()).prop_map(Key::Named),
        ]
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn test_chord_display_round_trips(
            key in any_key(),
            ctrl in any::<bool>(),
            shift in any::<bool>(),
            alt in any::<bool>(),
        ) {
            let original = Chord::new(key, Mods { ctrl, shift, alt });
            let parsed: Chord = original.to_string().parse()?;
            prop_assert_eq!(parsed, original);
        }
    }
}
