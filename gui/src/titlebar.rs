//! Title bar merged with the content, used everywhere except macOS (which keeps
//! its native traffic lights). GPUI maps each `WindowControlArea` to the system
//! hit-test codes, so dragging, double-click, and Snap Layouts stay native.
//!
//! Every area must `occlude()`: the root's `track_focus` would otherwise consume
//! the mouse-down and GPUI would never hand the click to Windows.

use crate::theme::*;
use gpui::{
    div, prelude::*, px, rgb, Div, FontWeight, Pixels, Point, Rgba, Stateful, Window,
    WindowControlArea,
};

pub const HEIGHT: Pixels = px(36.0);
/// Strip left free along the top so the window can still be resized from there.
pub const RESIZE_EDGE: Pixels = px(6.0);
const BUTTON_WIDTH: Pixels = px(46.0);

/// Empty region that moves the window.
pub fn drag_area() -> Div {
    div().h_full().flex_shrink_0().pt(RESIZE_EDGE).child(
        div()
            .size_full()
            .occlude()
            .window_control_area(WindowControlArea::Drag),
    )
}

pub fn over_caption_buttons(position: Point<Pixels>, window: &Window) -> bool {
    position.y < HEIGHT && position.x > window.viewport_size().width - BUTTON_WIDTH * 3.0
}

/// Minimize, maximize/restore and close; `None` in full screen (F11).
pub fn caption_buttons(window: &Window) -> Option<Div> {
    if window.is_fullscreen() {
        return None;
    }
    // Glyphs from Segoe MDL2 Assets, included in Windows 10 and 11.
    let maximize = if window.is_maximized() {
        "\u{E923}"
    } else {
        "\u{E922}"
    };
    let hover = rgb(BG_ELEVATED);
    Some(
        div()
            .flex()
            .flex_shrink_0()
            .h_full()
            .child(button("caption-min", "\u{E921}", WindowControlArea::Min, hover))
            .child(button("caption-max", maximize, WindowControlArea::Max, hover))
            .child(button(
                "caption-close",
                "\u{E8BB}",
                WindowControlArea::Close,
                rgb(0xc42b1c),
            )),
    )
}

fn button(
    id: &'static str,
    glyph: &'static str,
    area: WindowControlArea,
    hover: Rgba,
) -> Stateful<Div> {
    div()
        .id(id)
        .w(BUTTON_WIDTH)
        .h(HEIGHT)
        .flex()
        .items_center()
        .justify_center()
        .font_family("Segoe MDL2 Assets")
        .font_weight(FontWeight::NORMAL)
        .text_size(px(10.0))
        .text_color(rgb(TEXT_PRIMARY))
        .hover(move |s| s.bg(hover))
        .occlude()
        .window_control_area(area)
        .child(glyph)
}
