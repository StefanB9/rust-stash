//! One item, as large as the window allows, with its facts above it.

use gpui::{AnyElement, ObjectFit, SharedString, div, img, prelude::*, px};
use stash_core::{Item, Library, MediaKind};
use stash_media::layout;

use super::{grid::clock, theme, window::StashWindow};

impl StashWindow {
    pub(super) fn render_viewer(&self) -> impl IntoElement {
        let item = self.browser.selected().and_then(|id| self.library.get(id));
        let (Some(item), Some(root)) = (item, &self.root) else {
            return div().into_any_element();
        };
        let position = format!(
            "{} / {}",
            self.browser.cursor() + 1,
            self.browser.order().len()
        );
        let file = item.file();
        let picture: AnyElement = match file.kind {
            MediaKind::Still | MediaKind::Gif => img(layout::on_disk(root, &file.path))
                .size_full()
                .object_fit(ObjectFit::Contain)
                .into_any_element(),
            MediaKind::Video => notice(&format!(
                "Video{}: playback comes in a later milestone.",
                file.duration_ms
                    .map_or_else(String::new, |ms| format!(", {}", clock(ms)))
            )),
            MediaKind::Link => notice("Saved link."),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap_4()
                    .px(px(12.0))
                    .py(px(6.0))
                    .bg(theme::panel())
                    .text_sm()
                    .child(div().text_color(theme::muted()).child(position))
                    .children(
                        facts(item, &self.library)
                            .into_iter()
                            .map(SharedString::from),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .p(px(theme::GAP))
                    .image_cache(self.originals.clone())
                    .child(picture),
            )
            .into_any_element()
    }
}

/// The item's name, size, stars, people and tags, each one entry.
pub(super) fn facts(item: &Item, library: &Library) -> Vec<String> {
    let file = item.file();
    let mut facts = Vec::with_capacity(6);
    facts.push(file.original_name.clone());
    facts.push(file.kind.as_str().to_owned());
    if let Some(dimensions) = file.dimensions {
        facts.push(format!("{}×{}", dimensions.width, dimensions.height));
    }
    let stars = item.rating().stars();
    if stars > 0 {
        facts.push("★".repeat(usize::from(stars)));
    }
    let people: Vec<&str> = item
        .people()
        .iter()
        .map(|&id| library.roster().name_of(id))
        .collect();
    if !people.is_empty() {
        facts.push(people.join(", "));
    }
    let tags: Vec<String> = item.tags().iter().map(|tag| format!("#{tag}")).collect();
    if !tags.is_empty() {
        facts.push(tags.join(" "));
    }
    facts
}

fn notice(text: &str) -> AnyElement {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .text_color(theme::muted())
        .child(SharedString::from(text.to_owned()))
        .into_any_element()
}
