//! Every key the app answers to: one table that the app dispatches on and
//! that the help overlay is generated from, so the two cannot disagree.

mod action;
mod chord;

pub use action::{Action, Group, Scope};
pub use chord::{Chord, Key, Mods, Named};

use crate::CoreError;

/// One entry of the key map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Binding {
    /// Where the chord works.
    pub scope: Scope,
    /// The keys.
    pub chord: Chord,
    /// What they do.
    pub action: Action,
}

/// One line of the help overlay: an action and every chord for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelpLine {
    /// The section it is listed in.
    pub group: Group,
    /// The action.
    pub action: Action,
    /// Its chords, in table order, without repeats.
    pub chords: Vec<Chord>,
}

/// The default bindings: the one table that both dispatch and help read.
const STANDARD: &[(Scope, &str, Action)] = &[
    (Scope::Grid, "Left", Action::Left),
    (Scope::Grid, "Right", Action::Right),
    (Scope::Grid, "Up", Action::Up),
    (Scope::Grid, "Down", Action::Down),
    (Scope::Grid, "PageUp", Action::PageUp),
    (Scope::Grid, "PageDown", Action::PageDown),
    (Scope::Grid, "Home", Action::First),
    (Scope::Grid, "End", Action::Last),
    (Scope::Grid, "Enter", Action::Open),
    (Scope::Grid, "Space", Action::Open),
    (Scope::Grid, "Ctrl+=", Action::Bigger),
    (Scope::Grid, "Ctrl++", Action::Bigger),
    (Scope::Grid, "Ctrl+-", Action::Smaller),
    (Scope::Grid, "S", Action::CycleSort),
    (Scope::Grid, "R", Action::Reshuffle),
    (Scope::Grid, "?", Action::Help),
    (Scope::Grid, "C", Action::CopyFile),
    (Scope::Grid, "Shift+C", Action::CopyPicture),
    (Scope::Grid, "Ctrl+Shift+C", Action::CopyPath),
    (Scope::Grid, "N", Action::CopyNext),
    (Scope::Grid, "Ctrl+L", Action::ChooseLibrary),
    (Scope::Viewer, "Left", Action::Left),
    (Scope::Viewer, "Right", Action::Right),
    (Scope::Viewer, "Home", Action::First),
    (Scope::Viewer, "End", Action::Last),
    (Scope::Viewer, "Esc", Action::Back),
    (Scope::Viewer, "Enter", Action::Back),
    (Scope::Viewer, "Space", Action::Back),
    (Scope::Viewer, "?", Action::Help),
    (Scope::Viewer, "C", Action::CopyFile),
    (Scope::Viewer, "Shift+C", Action::CopyPicture),
    (Scope::Viewer, "Ctrl+Shift+C", Action::CopyPath),
    (Scope::Viewer, "N", Action::CopyNext),
    (Scope::Help, "Esc", Action::Back),
    (Scope::Help, "?", Action::Help),
];

/// Which action each chord triggers where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keymap {
    bindings: Vec<Binding>,
}

impl Keymap {
    /// The app's default key map.
    ///
    /// # Errors
    ///
    /// Only if the built-in table is broken, which the tests rule out.
    pub fn standard() -> Result<Self, CoreError> {
        Self::from_table(STANDARD)
    }

    /// A key map from `(scope, chord text, action)` rows.
    ///
    /// # Errors
    ///
    /// [`CoreError::InvalidKey`] for unreadable chord text,
    /// [`CoreError::DuplicateBinding`] when a chord is bound twice in one
    /// scope.
    pub fn from_table(table: &[(Scope, &str, Action)]) -> Result<Self, CoreError> {
        let mut bindings: Vec<Binding> = Vec::with_capacity(table.len());
        for &(scope, text, action) in table {
            let chord: Chord = text.parse()?;
            if bindings
                .iter()
                .any(|b| b.scope == scope && b.chord == chord)
            {
                return Err(CoreError::DuplicateBinding {
                    chord: chord.to_string(),
                    scope: scope.label(),
                });
            }
            bindings.push(Binding {
                scope,
                chord,
                action,
            });
        }
        Ok(Self { bindings })
    }

    /// Every binding, in table order.
    pub fn bindings(&self) -> &[Binding] {
        &self.bindings
    }

    /// The action `chord` triggers in `scope`, if any.
    pub fn lookup(&self, scope: Scope, chord: Chord) -> Option<Action> {
        self.bindings
            .iter()
            .find(|b| b.scope == scope && b.chord == chord)
            .map(|b| b.action)
    }

    /// The help overlay's lines: one per bound action, by group then in
    /// [`Action::ALL`] order.
    pub fn help(&self) -> Vec<HelpLine> {
        let mut lines: Vec<HelpLine> = Action::ALL
            .into_iter()
            .filter_map(|action| {
                let mut chords: Vec<Chord> = Vec::new();
                for binding in self.bindings.iter().filter(|b| b.action == action) {
                    if !chords.contains(&binding.chord) {
                        chords.push(binding.chord);
                    }
                }
                (!chords.is_empty()).then_some(HelpLine {
                    group: action.group(),
                    action,
                    chords,
                })
            })
            .collect();
        lines.sort_by_key(|line| line.group);
        lines
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use anyhow::{Context, Result, bail};

    use super::*;

    fn chord(text: &str) -> Result<Chord> {
        text.parse::<Chord>()
            .with_context(|| format!("cannot parse {text:?}"))
    }

    #[test]
    fn test_keymap_standard_builds() -> Result<()> {
        let keymap = Keymap::standard()?;
        assert_eq!(keymap.bindings().len(), STANDARD.len());
        Ok(())
    }

    #[test]
    fn test_keymap_lookup_finds_bound_action() -> Result<()> {
        let keymap = Keymap::standard()?;
        assert_eq!(
            keymap.lookup(Scope::Grid, chord("Right")?),
            Some(Action::Right)
        );
        assert_eq!(
            keymap.lookup(Scope::Grid, chord("Enter")?),
            Some(Action::Open)
        );
        assert_eq!(
            keymap.lookup(Scope::Viewer, chord("Esc")?),
            Some(Action::Back)
        );
        assert_eq!(keymap.lookup(Scope::Help, chord("?")?), Some(Action::Help));
        Ok(())
    }

    #[test]
    fn test_keymap_lookup_respects_scope() -> Result<()> {
        let keymap = Keymap::standard()?;
        assert_eq!(keymap.lookup(Scope::Help, chord("Right")?), None);
        assert_eq!(keymap.lookup(Scope::Grid, chord("Esc")?), None);
        Ok(())
    }

    #[test]
    fn test_keymap_lookup_requires_exact_modifiers() -> Result<()> {
        let keymap = Keymap::standard()?;
        assert_eq!(keymap.lookup(Scope::Grid, chord("L")?), None);
        assert_eq!(
            keymap.lookup(Scope::Grid, chord("Ctrl+L")?),
            Some(Action::ChooseLibrary)
        );
        Ok(())
    }

    #[test]
    fn test_keymap_standard_has_no_conflicts() -> Result<()> {
        let keymap = Keymap::standard()?;
        let mut seen = BTreeSet::new();
        for binding in keymap.bindings() {
            assert!(
                seen.insert((binding.scope, binding.chord)),
                "{} is bound twice in {:?}",
                binding.chord,
                binding.scope
            );
        }
        Ok(())
    }

    #[test]
    fn test_keymap_standard_binds_every_action() -> Result<()> {
        let keymap = Keymap::standard()?;
        for action in Action::ALL {
            assert!(
                keymap.bindings().iter().any(|b| b.action == action),
                "{action:?} has no key"
            );
        }
        Ok(())
    }

    #[test]
    fn test_keymap_copy_keys_work_in_grid_and_viewer() -> Result<()> {
        let keymap = Keymap::standard()?;
        for scope in [Scope::Grid, Scope::Viewer] {
            assert_eq!(keymap.lookup(scope, chord("C")?), Some(Action::CopyFile));
            assert_eq!(
                keymap.lookup(scope, chord("Shift+C")?),
                Some(Action::CopyPicture)
            );
            assert_eq!(
                keymap.lookup(scope, chord("Ctrl+Shift+C")?),
                Some(Action::CopyPath)
            );
            assert_eq!(keymap.lookup(scope, chord("N")?), Some(Action::CopyNext));
        }
        assert_eq!(keymap.lookup(Scope::Help, chord("C")?), None);
        Ok(())
    }

    #[test]
    fn test_keymap_rejects_duplicate_binding() -> Result<()> {
        let table = [
            (Scope::Grid, "S", Action::CycleSort),
            (Scope::Grid, "S", Action::Reshuffle),
        ];
        let Err(error) = Keymap::from_table(&table) else {
            bail!("accepted a chord bound twice");
        };
        assert!(error.to_string().contains('S'));
        Ok(())
    }

    #[test]
    fn test_keymap_help_lists_every_action_once() -> Result<()> {
        let keymap = Keymap::standard()?;
        let help = keymap.help();
        let actions: Vec<Action> = help.iter().map(|line| line.action).collect();
        let unique: BTreeSet<Action> = actions.iter().copied().collect();
        assert_eq!(actions.len(), unique.len());
        assert_eq!(unique.len(), Action::ALL.len());
        Ok(())
    }

    #[test]
    fn test_keymap_help_merges_chords_of_one_action() -> Result<()> {
        let keymap = Keymap::standard()?;
        let help = keymap.help();
        let open = help
            .iter()
            .find(|line| line.action == Action::Open)
            .context("no help line for open")?;
        assert!(open.chords.contains(&chord("Enter")?));
        assert!(open.chords.contains(&chord("Space")?));
        Ok(())
    }

    #[test]
    fn test_keymap_help_is_grouped_in_order() -> Result<()> {
        let keymap = Keymap::standard()?;
        let groups: Vec<Group> = keymap.help().iter().map(|line| line.group).collect();
        let mut sorted = groups.clone();
        sorted.sort();
        assert_eq!(groups, sorted);
        Ok(())
    }
}
