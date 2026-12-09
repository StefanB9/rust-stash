//! The help overlay, generated from the key map the window dispatches on.

use gpui::{SharedString, div, prelude::*, px};
use stash_core::keymap::{Group, HelpLine};

use super::{theme, window::StashWindow};

impl StashWindow {
    pub(super) fn render_help(&self) -> impl IntoElement {
        let lines = self.keymap.help();
        let groups = [Group::Move, Group::View, Group::Library];
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme::scrim())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_8()
                    .p(px(24.0))
                    .rounded(px(6.0))
                    .bg(theme::panel())
                    .children(groups.into_iter().map(|group| {
                        let rows = lines.iter().filter(|line| line.group == group);
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_lg().pb(px(4.0)).child(group.label()))
                            .children(rows.map(help_row))
                    })),
            )
    }
}

fn help_row(line: &HelpLine) -> impl IntoElement {
    let keys = line
        .chords
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(" / ");
    div()
        .flex()
        .flex_row()
        .gap_4()
        .text_sm()
        .child(
            div()
                .w(px(130.0))
                .text_color(theme::accent())
                .child(SharedString::from(keys)),
        )
        .child(line.action.description())
}
