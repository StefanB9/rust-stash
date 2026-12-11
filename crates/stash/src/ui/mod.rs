//! The GPUI front end: one window that draws a [`crate::browser::Browser`]
//! and turns keys into its actions. Logic lives in the plain-Rust modules;
//! these views only draw and forward.

mod grid;
mod help;
mod image_cache;
mod status;
mod theme;
mod viewer;
mod window;

use std::path::PathBuf;

use anyhow::{Context as _, Result};
use gpui::{App, AppContext as _, Bounds, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use stash_core::Keymap;
use tracing::error;

use self::window::StashWindow;

/// What the window starts with.
pub struct Launch {
    /// Where the app's settings live.
    pub config_path: PathBuf,
    /// A library folder to open instead of the last one.
    pub library: Option<PathBuf>,
    /// Starts the shuffles; taken from the clock.
    pub seed: u64,
}

/// Opens the window and runs until it is closed.
pub fn run(launch: Launch) -> Result<()> {
    let keymap = Keymap::standard().context("the built-in key map is broken")?;
    gpui_platform::application().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1280.0), px(820.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("stash".into()),
                ..TitlebarOptions::default()
            }),
            ..WindowOptions::default()
        };
        let opened = cx.open_window(options, |window, cx| {
            cx.new(|cx| StashWindow::new(launch, keymap, window, cx))
        });
        cx.spawn(async move |cx| {
            if let Err(failure) = opened.await {
                error!(error = %format!("{failure:#}"), "cannot open the window");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.activate(true);
    });
    Ok(())
}
