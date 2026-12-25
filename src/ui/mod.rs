//! Presentation layer.
//!
//! The shell is assembled here; each file owns one part of the interface:
//! the browser, the launch controls, the portrait bottom sheet, and small
//! shared widgets. Every layout uses flex/grid and normal flow, never absolute
//! positioning, so it adapts cleanly to any phone-sized window.

mod browser_view;
mod control_panel;
pub mod log_dialog;
mod sheet;
mod widgets;

use gpui_kit::component::{ActiveTheme, Icon, IconName, TitleBar, h_flex, label::Label};
use gpui_kit::*;

use crate::app::UmuApp;
use crate::scale;

/// Minimum height for interactive controls.
pub(crate) const CONTROL_HEIGHT: f32 = 44.0;
/// The Run button gets a taller target because it is the primary action.
pub(crate) const RUN_BUTTON_HEIGHT: f32 = 56.0;
/// Height of the portrait sheet's always-visible header.
pub(crate) const SHEET_HEADER_HEIGHT: f32 = 60.0;

/// Landscape needs enough room for a usable browser beside the side panel.
/// Below this width the stacked (sheet) layout is more usable even when the
/// window is slightly wider than tall.
const MIN_LANDSCAPE_WIDTH: f32 = 560.0;
const WIDE_SIDE_PANEL_MIN_WIDTH: f32 = 760.0;
const WIDE_SIDE_PANEL_WIDTH: f32 = 400.0;
const NARROW_SIDE_PANEL_WIDTH: f32 = 280.0;
const SHEET_TWO_COLUMN_MIN_WIDTH: f32 = 480.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LayoutMode {
    /// Browser on the left, launch controls in a side panel on the right.
    Landscape,
    /// Browser on top, launch controls in a collapsible bottom sheet.
    Portrait,
}

impl LayoutMode {
    pub(crate) fn for_window(window: &Window) -> Self {
        let (width, height) = baseline_size(window);
        if width > height && width >= MIN_LANDSCAPE_WIDTH {
            Self::Landscape
        } else {
            Self::Portrait
        }
    }
}

/// Window size in design pixels, so layout breakpoints stay in absolute
/// units regardless of the platform scale factor.
pub(crate) fn baseline_size(window: &Window) -> (f32, f32) {
    let platform_scale = window.scale_factor();
    let size = window.bounds().size;
    (
        scale::baseline(size.width, platform_scale),
        scale::baseline(size.height, platform_scale),
    )
}

pub(crate) fn side_panel_width(baseline_width: f32) -> Rems {
    if baseline_width >= WIDE_SIDE_PANEL_MIN_WIDTH {
        scale::rem(WIDE_SIDE_PANEL_WIDTH)
    } else {
        scale::rem(NARROW_SIDE_PANEL_WIDTH)
    }
}

pub(crate) fn side_panel_columns(baseline_width: f32) -> u16 {
    if baseline_width >= WIDE_SIDE_PANEL_MIN_WIDTH {
        2
    } else {
        1
    }
}

pub(crate) fn sheet_columns(baseline_width: f32) -> u16 {
    if baseline_width >= SHEET_TWO_COLUMN_MIN_WIDTH {
        2
    } else {
        1
    }
}

impl UmuApp {
    pub(crate) fn render_title_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();

        TitleBar::new()
            .h(scale::rem(36.))
            .child(
            h_flex()
                .w_full()
                .px_3()
                .py_1()
                .items_center()
                .gap_2()
                .child(
                    h_flex()
                        .min_w_0()
                        .items_center()
                        .gap_2()
                        .child(
                            Icon::new(IconName::Play)
                                .size_4()
                                .flex_shrink_0()
                                .text_color(theme.primary),
                        )
                        .child(
                            Label::new("umu-run-gui")
                                .text_size(scale::rem(15.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.foreground),
                        ),
                    )
            )
    }

    pub(crate) fn render_status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let color = if self.status_is_error {
            theme.danger
        } else {
            theme.muted_foreground
        };
        let icon = if self.status_is_error {
            IconName::TriangleAlert
        } else {
            IconName::SquareTerminal
        };

        h_flex()
            .w_full()
            .flex_shrink_0()
            .px_3()
            .py_1()
            .gap_2()
            .items_center()
            .border_t_1()
            .border_color(theme.border)
            .bg(theme.background)
            .child(Icon::new(icon).size_4().flex_shrink_0().text_color(color))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(scale::rem(12.))
                    .text_color(color)
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(self.status.clone()),
            )
    }
}
