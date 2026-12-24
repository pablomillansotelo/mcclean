// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod menus;
mod platform;
mod theme;
mod titlebar;
mod tray;
mod views;

use app::McCleanApp;
#[cfg(target_os = "macos")]
use gpui::point;
use gpui::{px, size, App, AppContext, Application, Bounds, TitlebarOptions, WindowBounds, WindowOptions};

fn main() {
    Application::new().run(|cx: &mut App| {
        menus::setup_menus_and_keys(cx);

        #[cfg(target_os = "macos")]
        let titlebar = Some(TitlebarOptions {
            title: Some("McClean".into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(14.0), px(14.0))),
        });

        #[cfg(not(target_os = "macos"))]
        let titlebar = Some(TitlebarOptions {
            title: Some("McClean".into()),
            // The app draws its own caption buttons (see `titlebar.rs`).
            appears_transparent: true,
            traffic_light_position: None,
        });

        let bounds = Bounds::centered(None, size(px(1160.0), px(760.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                // Low minimum size so OS window tiling / Snap Layouts work smoothly.
                window_min_size: Some(size(px(460.0), px(360.0))),
                titlebar,
                ..Default::default()
            },
            |window, cx| cx.new(|cx| McCleanApp::new(window, cx)),
        )
        .unwrap();
        cx.activate(true);
    });
}
