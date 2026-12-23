mod app;
mod menus;
mod theme;
mod tray;
mod views;

use app::McCleanApp;
use gpui::{
    point, px, size, App, AppContext, Application, Bounds, TitlebarOptions, WindowBounds,
    WindowOptions,
};

fn main() {
    Application::new().run(|cx: &mut App| {
        menus::setup_menus_and_keys(cx);

        let bounds = Bounds::centered(None, size(px(1160.0), px(760.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                // Low minimum size so macOS window tiling (Left, Right, Top, Bottom, Quarters)
                // works smoothly on every screen size.
                window_min_size: Some(size(px(460.0), px(360.0))),
                titlebar: Some(TitlebarOptions {
                    title: Some("McClean".into()),
                    appears_transparent: true,
                    traffic_light_position: Some(point(px(14.0), px(14.0))),
                }),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| McCleanApp::new(window, cx)),
        )
        .unwrap();
        cx.activate(true);
    });
}
