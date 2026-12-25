//! umu-run-gui: a GUI front end for umu-run.
//!
//! Layout depends on the window shape, not on a fixed assumption about the
//! device:
//!
//! * Landscape: file browser on the left, launch controls (Run button, quick
//!   argument checkboxes, advanced fields) in a side panel on the right.
//! * Portrait: file browser on top, and a flat bottom sheet that expands with
//!   a click or automatically when a file is selected.
//!
//! The project is intentionally split into a small number of modules:
//! `browser` owns the filesystem model, `launcher` finds and runs umu-run,
//! `options` builds the command arguments, and `ui` renders the interface.

mod app;
mod browser;
mod launcher;
mod options;
mod scale;
mod ui;

use gpui_kit::component::{Theme, ThemeMode, TitleBar, scroll::ScrollbarMode};
use gpui_kit::*;

fn main() {
    scale::init_from_env();

    let app = gpui_kit::application().with_assets(gpui_kit::assets::Assets);

    app.run(move |cx| {
        gpui_kit::init(cx);

        // Dark theme fits a handheld console OLED screen. Keep scrollbars
        // visible at all times so a touch screen can grab them to scroll.
        Theme::update(cx, |theme| {
            theme.mode = ThemeMode::Dark;
            theme.scrollbar_mode = ScrollbarMode::Always;
        });

        let restore_size = {
            let screen = cx
                .primary_display()
                .map(|display| display.bounds().size)
                .unwrap_or(size(px(540.), px(960.)));

            if screen.width > screen.height {
                size(px(880.), px(520.))
            } else {
                size(px(540.), px(960.))
            }
        };

        let requested_size = std::env::var("UMU_RUN_GUI_SIZE")
            .ok()
            .and_then(|spec| parse_window_size(&spec));

        let maximize_on_start = requested_size.is_none();
        let window_size = requested_size.unwrap_or(restore_size);

        let mut options = TitleBar::window_options();
        options.window_bounds = Some(WindowBounds::centered(None, window_size, cx));
        // Keep the minimum usable design size when an absolute scale is set.
        let min_size = 360. * scale::absolute().unwrap_or(1.0);
        options.window_min_size = Some(size(px(min_size), px(min_size)));
        options.titlebar = Some(TitlebarOptions {
            title: Some("umu-run-gui".into()),
            ..TitleBar::title_bar_options()
        });

        gpui_kit::open_window(options, cx, move |window, cx| {
            cx.new(|cx| app::UmuApp::new(window, cx, maximize_on_start))
        })
        .detach_and_log_err(cx);
    });
}

fn parse_window_size(spec: &str) -> Option<Size<Pixels>> {
    let (width, height) = spec.split_once('x')?;
    let width: f32 = width.trim().parse().ok()?;
    let height: f32 = height.trim().parse().ok()?;
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    Some(size(px(width), px(height)))
}
