//! Colours and sizes shared by the views.

use gpui::{Hsla, Rgba, rgb, rgba};

/// The window's background.
pub fn background() -> Rgba {
    rgb(0x0016_161a)
}

/// Bars, tiles and the help panel.
pub fn panel() -> Rgba {
    rgb(0x0024_2429)
}

/// Body text.
pub fn text() -> Rgba {
    rgb(0x00e6_e6ea)
}

/// Secondary text.
pub fn muted() -> Rgba {
    rgb(0x008a_8a96)
}

/// The selection.
pub fn accent() -> Rgba {
    rgb(0x004f_8cff)
}

/// Errors.
pub fn error() -> Rgba {
    rgb(0x00ff_6b6b)
}

/// Dims what is behind the help overlay.
pub fn scrim() -> Rgba {
    rgba(0x0000_00c0)
}

/// No colour, for borders that only show on the selection.
pub fn clear() -> Hsla {
    gpui::transparent_black()
}

/// Pixels between thumbnails and around the grid.
pub const GAP: f32 = 4.0;

/// The status bar's height in pixels.
pub const STATUS_HEIGHT: f32 = 28.0;
