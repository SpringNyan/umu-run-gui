//! Portrait layout: a flat bottom sheet that expands and collapses.
//!
//! The header is always visible. Clicking it toggles the controls; selecting a
//! file in the browser expands the sheet automatically.

use gpui_kit::component::{
    ActiveTheme, Icon, IconName, Theme, h_flex,
    button::{Button, ButtonVariants},
    scroll::ScrollableElement,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::UmuApp;
use crate::browser::display_path;
use crate::scale;
use crate::ui::SHEET_HEADER_HEIGHT;

impl UmuApp {
    pub(crate) fn render_portrait_sheet(
        &self,
        columns: u16,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme().clone();
        let open = self.sheet_open;

        let header = self.render_sheet_header(&theme, cx);

        let content = open.then(|| {
            v_flex()
                .id("sheet-scroll")
                .w_full()
                .flex_1()
                .min_h_0()
                .overflow_y_scrollbar()
                .p_3()
                .child(self.render_controls(columns, false, cx))
        });

        v_flex()
            .w_full()
            .flex_none()
            .when(open, |this| this.h(relative(0.48)))
            .bg(theme.sidebar)
            .border_t_1()
            .border_color(theme.border)
            .child(header)
            .when_some(content, |this, content| this.child(content))
    }

    fn render_sheet_header(&self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let (icon, icon_color) = match &self.selected {
            Some(entry) if entry.is_exe() || entry.is_script() => {
                (IconName::Play, theme.primary)
            }
            Some(entry) if entry.is_dir() => (IconName::Folder, theme.foreground),
            Some(_) => (IconName::File, theme.muted_foreground),
            None => (IconName::Play, theme.muted_foreground),
        };

        let title: SharedString = match &self.selected {
            Some(entry) => entry.name.clone(),
            None => "Launch controls".into(),
        };
        let subtitle: SharedString = match &self.selected {
            Some(entry) if entry.is_dir() => {
                format!("Folder: {}", display_path(&entry.path)).into()
            }
            Some(entry) => display_path(&entry.path).into(),
            None => "Select a file in the list to run it".into(),
        };

        Button::new("portrait-sheet-toggle")
            .ghost()
            .w_full()
            .h(scale::rem(SHEET_HEADER_HEIGHT))
            .px_3()
            .aria_expanded(self.sheet_open)
            .accessibility_label(if self.sheet_open {
                "Hide launch controls"
            } else {
                "Show launch controls"
            })
            .on_click(cx.listener(|this, _, _, cx| {
                this.sheet_open = !this.sheet_open;
                cx.notify();
            }))
            .child(
                h_flex()
                    .w_full()
                    .min_w_0()
                    .gap_3()
                    .items_center()
                    .child(
                        Icon::new(icon)
                            .size_5()
                            .flex_shrink_0()
                            .text_color(icon_color),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_0()
                            .child(
                                div()
                                    .w_full()
                                    .text_size(scale::rem(14.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.foreground)
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .child(title),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .text_size(scale::rem(11.))
                                    .text_color(theme.muted_foreground)
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .child(subtitle),
                            ),
                    )
                    .child(
                        Icon::new(if self.sheet_open {
                            IconName::ChevronDown
                        } else {
                            IconName::ChevronUp
                        })
                        .size_5()
                        .flex_shrink_0()
                        .text_color(theme.muted_foreground),
                    ),
            )
    }
}
