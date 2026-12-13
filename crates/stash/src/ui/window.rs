//! The window's state and key handling.

use std::path::PathBuf;

use gpui::{
    ClickEvent, Context, Entity, FocusHandle, KeyDownEvent, ListAlignment, ListState,
    PathPromptOptions, Render, SharedString, Window, div, prelude::*, px,
};
use stash_core::{Action, Chord, ItemId, Keymap, Library, keymap::Mods};
use stash_media::{RealFs, Store};
use tracing::{info, warn};

use super::{Launch, image_cache::LruImageCache, theme};
use crate::{
    browser::{Browser, Mode, Outcome},
    clipboard::SystemClipboard,
    config::Config,
    copy::{CopyAs, Job, deliver},
    layout::{Grid, justify},
};

/// Decoded thumbnails kept in memory: several screens' worth.
const THUMBNAILS_KEPT: usize = 600;

/// Full-size images kept, so stepping back in the viewer is instant.
const ORIGINALS_KEPT: usize = 4;

/// What the grid was last laid out for; a change means laying it out again.
#[derive(Debug, Clone, Copy, PartialEq)]
struct LaidOut {
    width: f32,
    row_height: f32,
    generation: u64,
}

/// The one window.
pub struct StashWindow {
    pub(super) keymap: Keymap,
    config_path: PathBuf,
    pub(super) focus: FocusHandle,
    /// The open library folder; `None` until one is chosen.
    pub(super) root: Option<PathBuf>,
    pub(super) library: Library,
    pub(super) browser: Browser,
    /// The last problem worth showing, such as a library that would not load.
    pub(super) message: Option<SharedString>,
    /// What the last copy did, shown in the status bar.
    pub(super) notice: Option<SharedString>,
    /// Copies started so far; a finished copy older than the newest is
    /// dropped.
    copies: u64,
    pub(super) list: ListState,
    pub(super) grid: Grid,
    laid_out: Option<LaidOut>,
    /// Bumped whenever the order changes.
    generation: u64,
    pub(super) hovered: Option<usize>,
    pub(super) thumbnails: Entity<LruImageCache>,
    pub(super) originals: Entity<LruImageCache>,
    picking: bool,
}

impl StashWindow {
    pub(super) fn new(
        launch: Launch,
        keymap: Keymap,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let library = Library::default();
        let mut this = Self {
            keymap,
            config_path: launch.config_path,
            focus,
            root: None,
            browser: Browser::new(&library, launch.seed),
            library,
            message: None,
            notice: None,
            copies: 0,
            list: ListState::new(0, ListAlignment::Top, px(800.0)),
            grid: Grid::default(),
            laid_out: None,
            generation: 0,
            hovered: None,
            thumbnails: cx.new(|cx| LruImageCache::new(THUMBNAILS_KEPT, cx)),
            originals: cx.new(|cx| LruImageCache::new(ORIGINALS_KEPT, cx)),
            picking: false,
        };
        let remembered = || match Config::load(&RealFs, &this.config_path) {
            Ok(config) => config.library,
            Err(failure) => {
                warn!(error = %format!("{failure:#}"), "cannot read the settings");
                None
            }
        };
        if let Some(folder) = launch.library.or_else(remembered) {
            this.open_library(folder);
        }
        this
    }

    /// Loads the library in `folder` and remembers it for next time.
    fn open_library(&mut self, folder: PathBuf) {
        // A copied file must carry a full path, also when `--library` was
        // given a relative one.
        let folder = std::path::absolute(&folder).unwrap_or(folder);
        match Store::new(RealFs, &folder).load() {
            Ok(library) => {
                info!(folder = %folder.display(), items = library.len(), "library opened");
                self.library = library;
                self.browser.refresh(&self.library);
                self.root = Some(folder.clone());
                self.message = None;
                self.reordered();
                let config = Config {
                    library: Some(folder),
                };
                if let Err(failure) = config.save(&RealFs, &self.config_path) {
                    warn!(error = %format!("{failure:#}"), "cannot save the settings");
                }
            }
            Err(failure) => {
                warn!(folder = %folder.display(), error = %format!("{failure:#}"), "cannot open the library");
                self.message =
                    Some(format!("Cannot open {}: {failure:#}", folder.display()).into());
            }
        }
    }

    fn reordered(&mut self) {
        self.generation += 1;
        self.laid_out = None;
        self.hovered = None;
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let mods = Mods {
            ctrl: keystroke.modifiers.control,
            shift: keystroke.modifiers.shift,
            alt: keystroke.modifiers.alt,
        };
        let Some(chord) = Chord::from_event(&keystroke.key, mods) else {
            return;
        };
        let Some(action) = self.keymap.lookup(self.browser.scope(), chord) else {
            return;
        };
        cx.stop_propagation();
        self.perform(action, window, cx);
    }

    fn perform(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        let outcome = self
            .browser
            .apply(action, &self.library, &self.grid, self.page_rows(window));
        if !matches!(outcome, Outcome::Unchanged | Outcome::Copy { .. }) {
            self.notice = None;
        }
        match outcome {
            Outcome::Unchanged => return,
            Outcome::Moved => self.reveal(),
            Outcome::Reordered => self.reordered(),
            Outcome::Resized => self.laid_out = None,
            Outcome::ChooseLibrary => self.choose_library(cx),
            Outcome::Copy { item, how, moved } => {
                if moved {
                    self.reveal();
                }
                self.copy(item, how, cx);
            }
        }
        cx.notify();
    }

    /// Puts `item` on the clipboard. The file is read and, for a picture,
    /// decoded off the UI thread; only the newest copy reaches the
    /// clipboard, so pressing N quickly never pastes an older item.
    fn copy(&mut self, item: ItemId, how: CopyAs, cx: &mut Context<Self>) {
        let Some(root) = &self.root else {
            return;
        };
        let job = match Job::new(&self.library, root, item, how) {
            Ok(job) => job,
            Err(refusal) => {
                self.notice = Some(format!("{refusal:#}").into());
                return;
            }
        };
        self.copies += 1;
        let ticket = self.copies;
        self.notice = (how == CopyAs::Picture).then(|| "Copying the picture…".into());
        let prepared = cx.background_spawn(async move {
            let payload = job.prepare(&RealFs);
            (job, payload)
        });
        cx.spawn(async move |this, cx| {
            let (job, payload) = prepared.await;
            let updated = this.update(cx, |this, cx| {
                if ticket != this.copies {
                    return;
                }
                let notice = match payload.and_then(|p| deliver(&mut SystemClipboard, &p)) {
                    Ok(()) => job.done(),
                    Err(failure) => {
                        warn!(error = %format!("{failure:#}"), "cannot copy");
                        format!("Cannot copy: {failure:#}")
                    }
                };
                this.notice = Some(notice.into());
                cx.notify();
            });
            if let Err(failure) = updated {
                warn!(error = %failure, "the window closed during a copy");
            }
        })
        .detach();
    }

    /// How many grid rows fit on screen, for Page Up and Page Down.
    fn page_rows(&self, window: &Window) -> usize {
        let height = f32::from(window.viewport_size().height) - theme::STATUS_HEIGHT;
        let rows = height / (self.browser.row_height() + theme::GAP);
        // SAFETY: a non-negative screen height over a row height is small.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let rows = rows.max(1.0) as usize;
        rows
    }

    /// Scrolls the grid so the selection shows.
    fn reveal(&self) {
        if let Some(row) = self.grid.row_of(self.browser.cursor()) {
            self.list.scroll_to_reveal_item(row);
        }
    }

    /// Lays the grid out again if the width, row height or order changed.
    fn lay_out(&mut self, window: &Window) {
        let wanted = LaidOut {
            width: f32::from(window.viewport_size().width) - 2.0 * theme::GAP,
            row_height: self.browser.row_height(),
            generation: self.generation,
        };
        if self.laid_out == Some(wanted) {
            return;
        }
        let aspects = self.browser.aspects(&self.library);
        self.grid = justify(&aspects, wanted.width, wanted.row_height, theme::GAP);
        self.list.reset(self.grid.rows().len());
        self.laid_out = Some(wanted);
        self.reveal();
    }

    fn choose_library(&mut self, cx: &mut Context<Self>) {
        if self.picking {
            return;
        }
        self.picking = true;
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Open library".into()),
        });
        cx.spawn(async move |this, cx| {
            let picked = picked.await;
            let updated = this.update(cx, |this, cx| {
                this.picking = false;
                match picked {
                    Ok(Ok(Some(paths))) => {
                        if let Some(folder) = paths.into_iter().next() {
                            this.open_library(folder);
                        }
                    }
                    Ok(Ok(None)) | Err(_) => {}
                    Ok(Err(failure)) => {
                        this.message =
                            Some(format!("Cannot show the folder picker: {failure:#}").into());
                    }
                }
                cx.notify();
            });
            if let Err(failure) = updated {
                warn!(error = %failure, "the window closed during the folder picker");
            }
        })
        .detach();
    }

    /// A click on tile `index`: select it, and open it on a double click.
    pub(super) fn click(
        &mut self,
        index: usize,
        event: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.browser.select(index);
        if event.click_count() >= 2 {
            self.perform(Action::Open, window, cx);
        }
        cx.notify();
    }

    /// The pointer entered or left tile `index`.
    pub(super) fn hover(&mut self, index: usize, hovered: bool, cx: &mut Context<Self>) {
        let now = if hovered {
            Some(index)
        } else if self.hovered == Some(index) {
            None
        } else {
            self.hovered
        };
        if now != self.hovered {
            self.hovered = now;
            cx.notify();
        }
    }
}

impl Render for StashWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.lay_out(window);
        let main = match (&self.root, self.browser.mode()) {
            (None, _) => self.render_welcome().into_any_element(),
            (Some(_), Mode::Viewer) => self.render_viewer().into_any_element(),
            (Some(_), Mode::Grid) => self.render_grid(cx).into_any_element(),
        };
        div()
            .id("stash")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(theme::background())
            .text_color(theme::text())
            .child(div().flex_1().min_h_0().child(main))
            .child(self.render_status())
            .when_some(
                self.browser.help_open().then(|| self.render_help()),
                ParentElement::child,
            )
    }
}
