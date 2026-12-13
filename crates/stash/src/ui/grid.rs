//! The thumbnail grid, and what shows when there is nothing to grid.

use gpui::{AnyElement, Context, ObjectFit, SharedString, Window, div, img, list, prelude::*, px};
use stash_core::{Item, MediaKind};
use stash_media::layout;

use super::{theme, window::StashWindow};
use crate::layout::Row;

impl StashWindow {
    pub(super) fn render_grid(&self, cx: &mut Context<Self>) -> impl IntoElement {
        if self.browser.order().is_empty() {
            return centred(
                "This library has no items yet.",
                "Importing by drag and drop or Ctrl+O comes in a later step.",
                self.message.clone(),
            )
            .into_any_element();
        }
        div()
            .size_full()
            .px(px(theme::GAP))
            .pt(px(theme::GAP))
            .image_cache(self.thumbnails.clone())
            .child(
                list(
                    self.list.clone(),
                    cx.processor(|this, row: usize, window, cx| this.render_row(row, window, cx)),
                )
                .size_full(),
            )
            .into_any_element()
    }

    pub(super) fn render_welcome(&self) -> impl IntoElement {
        centred(
            "No library open.",
            "Press Ctrl+L to choose a library folder. Press ? for every key.",
            self.message.clone(),
        )
    }

    fn render_row(&self, index: usize, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(row) = self.grid.rows().get(index).copied() else {
            return div().into_any_element();
        };
        div()
            .flex()
            .flex_row()
            .gap(px(theme::GAP))
            .pb(px(theme::GAP))
            .h(px(row.height + theme::GAP))
            .children((row.start..row.end).map(|item| self.render_tile(item, row, cx)))
            .into_any_element()
    }

    fn render_tile(&self, index: usize, row: Row, cx: &mut Context<Self>) -> AnyElement {
        let width = self.grid.tile(index).map_or(row.height, |tile| tile.width);
        let selected = index == self.browser.cursor();
        let item = self
            .browser
            .order()
            .get(index)
            .and_then(|&id| self.library.get(id));
        div()
            .id(("tile", index))
            .w(px(width))
            .h(px(row.height))
            .flex_none()
            .relative()
            .overflow_hidden()
            .rounded(px(3.0))
            .bg(theme::panel())
            .border_2()
            .border_color(if selected {
                theme::accent().into()
            } else {
                theme::clear()
            })
            .on_click(cx.listener(move |this, event, window, cx| {
                this.click(index, event, window, cx);
            }))
            .on_hover(cx.listener(move |this, hovered: &bool, _window, cx| {
                this.hover(index, *hovered, cx);
            }))
            .children(item.map(|item| self.render_thumbnail(index, item)))
            .into_any_element()
    }

    fn render_thumbnail(&self, index: usize, item: &Item) -> AnyElement {
        let Some(root) = &self.root else {
            return div().into_any_element();
        };
        let file = item.file();
        match file.kind {
            MediaKind::Still | MediaKind::Gif => {
                let id = item.id();
                let thumbnail = img(layout::thumbnail_path(root, id))
                    .size_full()
                    .object_fit(ObjectFit::Cover)
                    .with_fallback(move || placeholder(&id.short(), None));
                // A hovered GIF plays on top of its thumbnail, which stays
                // underneath so nothing blinks while the GIF loads. GPUI keeps
                // an image's current frame under its element id: without one
                // it never leaves the first frame.
                let playing =
                    (file.kind == MediaKind::Gif && self.hovered == Some(index)).then(|| {
                        div().absolute().inset_0().child(
                            img(layout::on_disk(root, &file.path))
                                .size_full()
                                .object_fit(ObjectFit::Cover)
                                .id(("gif", index)),
                        )
                    });
                div()
                    .size_full()
                    .relative()
                    .child(thumbnail)
                    .children(playing)
                    .when(file.kind == MediaKind::Gif, |tile| tile.child(badge("GIF")))
                    .into_any_element()
            }
            MediaKind::Video => placeholder("video", file.duration_ms.map(clock)),
            MediaKind::Link => placeholder("link", None),
        }
    }
}

/// A tile with no picture: what it is, and how long for videos.
fn placeholder(what: &str, detail: Option<String>) -> AnyElement {
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_1()
        .bg(theme::panel())
        .text_color(theme::muted())
        .text_sm()
        .child(SharedString::from(what.to_owned()))
        .children(detail.map(SharedString::from))
        .into_any_element()
}

/// A small label in a tile's corner.
fn badge(text: &'static str) -> impl IntoElement {
    div()
        .absolute()
        .bottom(px(4.0))
        .left(px(4.0))
        .px(px(4.0))
        .rounded(px(2.0))
        .bg(theme::scrim())
        .text_xs()
        .child(text)
}

/// `m:ss`, or `h:mm:ss` past an hour.
pub(super) fn clock(duration_ms: u64) -> String {
    let seconds = duration_ms / 1000;
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// A centred message with a hint, and an error underneath if there is one.
fn centred(
    title: &'static str,
    hint: &'static str,
    error: Option<SharedString>,
) -> impl IntoElement {
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .child(div().text_xl().child(title))
        .child(div().text_color(theme::muted()).child(hint))
        .children(error.map(|error| div().text_color(theme::error()).child(error)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clock_formats_minutes_and_hours() {
        assert_eq!(clock(0), "0:00");
        assert_eq!(clock(1_500), "0:01");
        assert_eq!(clock(83_000), "1:23");
        assert_eq!(clock(3_723_000), "1:02:03");
    }
}
