//! The bar along the bottom: library, position, sort, and the help key.

use gpui::{SharedString, div, prelude::*, px};

use super::{theme, window::StashWindow};

impl StashWindow {
    pub(super) fn render_status(&self) -> impl IntoElement {
        let library = self.root.as_ref().map_or_else(
            || "no library".to_owned(),
            |root| root.display().to_string(),
        );
        let count = self.browser.order().len();
        let position = if count == 0 {
            "no items".to_owned()
        } else {
            format!("{} / {count}", self.browser.cursor() + 1)
        };
        div()
            .h(px(theme::STATUS_HEIGHT))
            .flex_none()
            .flex()
            .flex_row()
            .items_center()
            .gap_4()
            .px(px(12.0))
            .bg(theme::panel())
            .text_sm()
            .text_color(theme::muted())
            .child(div().flex_1().truncate().child(SharedString::from(library)))
            .when_some(self.notice.clone(), |bar, notice| {
                bar.child(div().text_color(theme::text()).child(notice))
            })
            .child(SharedString::from(position))
            .child(SharedString::from(format!(
                "sort: {}",
                self.browser.sort().label()
            )))
            .child("? help")
    }
}
