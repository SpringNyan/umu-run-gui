//! Launch controls shared by the landscape side panel and the portrait bottom
//! sheet: selected file summary, Run button, quick-argument checkboxes and the
//! collapsible advanced fields.

use gpui_kit::component::{
    ActiveTheme, Disableable, Icon, IconName, Sizable, Size,
    button::{Button, ButtonVariants},
    checkbox::Checkbox,
    h_flex,
    scroll::ScrollableElement,
    v_flex, Theme,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::UmuApp;
use crate::browser::display_path;
use crate::options::QuickArg;
use crate::scale;
use crate::ui::widgets::labeled_input;
use crate::ui::{RUN_BUTTON_HEIGHT, CONTROL_HEIGHT};

impl UmuApp {
    /// Landscape: fixed-width right panel with its own vertical scroll.
    pub(crate) fn render_side_panel(
        &self,
        width: Rems,
        columns: u16,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme().clone();

        v_flex()
            .w(width)
            .flex_shrink_0()
            .h_full()
            .min_h_0()
            .border_l_1()
            .border_color(theme.border)
            .bg(theme.sidebar)
            .child(
                v_flex()
                    .id("side-panel-scroll")
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_y_scrollbar()
                    .p_3()
                    .child(self.render_controls(columns, true, cx)),
            )
    }

    /// The controls themselves. `columns` is the number of columns in each
    /// quick-argument checkbox row.
    pub(crate) fn render_controls(
        &self,
        columns: u16,
        show_selection: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme().clone();

        let selected_runnable = self.selected.as_ref().filter(|entry| entry.is_runnable());
        let running = self.is_running();
        let can_run = selected_runnable.is_some() && self.runner.is_some() && !running;

        let run_label: SharedString = if running {
            "Running...".into()
        } else if let Some(entry) = selected_runnable {
            if self.runner.is_some() {
                format!("Run {}", entry.name).into()
            } else {
                "umu-run not found".into()
            }
        } else if let Some(entry) = &self.selected {
            format!("{} is a folder", entry.name).into()
        } else {
            "Select a file to run".into()
        };

        let run_button = Button::new("run-selected")
            .primary()
            .with_size(Size::Large)
            .w_full()
            .h(scale::rem(RUN_BUTTON_HEIGHT))
            .icon(IconName::Play)
            .label(run_label.clone())
            .accessibility_label(run_label)
            .disabled(!can_run)
            .on_click(cx.listener(|this, _, window, cx| this.launch_selected(window, cx)));

        let angle_args: Vec<QuickArg> = QuickArg::ANGLES.to_vec();
        let angle_grid = self.render_quick_grid(&angle_args, columns, cx);
        let env_args: Vec<QuickArg> = QuickArg::ENV_TOGGLES.to_vec();
        let env_grid = self.render_quick_grid(&env_args, 1, cx);

        let quick_args = v_flex()
            .w_full()
            .gap_2()
            .child(
                div()
                    .text_size(scale::rem(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.foreground)
                    .child("Quick arguments"),
            )
            .child(angle_grid)
            .child(env_grid);

        let advanced = self.advanced_open.then(|| {
            v_flex()
                .w_full()
                .gap_3()
                .child(
                    Checkbox::new("allow-updates")
                        .label("Allow Proton & runtime updates")
                        .checked(self.allow_updates)
                        .with_size(Size::Large)
                        .text_size(scale::rem(15.))
                        .h(scale::rem(CONTROL_HEIGHT))
                        .items_center()
                        .on_click(cx.listener(|this, checked: &bool, _window, cx| {
                            this.allow_updates = *checked;
                            cx.notify();
                        })),
                )
                .child(labeled_input(
                    "Extra arguments",
                    &self.extra_args_input,
                    cx,
                ))
                .child(labeled_input(
                    "Extra environment",
                    &self.extra_env_input,
                    cx,
                ))
                .child(labeled_input("GAMEID", &self.gameid_input, cx))
                .child(labeled_input("WINEPREFIX", &self.wineprefix_input, cx))
                .child(labeled_input("PROTONPATH", &self.protonpath_input, cx))
        });

        let advanced_toggle = Button::new("advanced-toggle")
            .outline()
            .w_full()
            .h(scale::rem(CONTROL_HEIGHT))
            .icon(if self.advanced_open {
                IconName::ChevronUp
            } else {
                IconName::ChevronDown
            })
            .label(if self.advanced_open {
                "Hide advanced options"
            } else {
                "Advanced options"
            })
            .aria_expanded(self.advanced_open)
            .on_click(cx.listener(|this, _, _, cx| {
                this.advanced_open = !this.advanced_open;
                cx.notify();
            }));

        let mut controls = v_flex().w_full().gap_2();

        if show_selection {
            controls = controls.child(self.render_selection_card(&theme));
        }

        controls
            .child(run_button)
            .child(quick_args)
            .child(advanced_toggle)
            .when_some(advanced, |this, advanced| this.child(advanced))
    }

    /// Lay out quick-argument checkboxes as flex rows, padding the last row
    /// with empty cells so columns stay aligned.
    fn render_quick_grid(
        &self,
        args: &[QuickArg],
        columns: u16,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let columns = columns.max(1) as usize;
        let mut rows = v_flex().w_full().gap_2();

        for chunk in args.chunks(columns) {
            let mut row = h_flex().w_full().gap_2();

            for &arg in chunk {
                row = row.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(self.render_quick_arg(arg, cx)),
                );
            }

            for _ in chunk.len()..columns {
                row = row.child(div().flex_1().min_w_0());
            }

            rows = rows.child(row);
        }

        rows
    }

    fn render_quick_arg(&self, arg: QuickArg, cx: &mut Context<Self>) -> Checkbox {
        let entity = cx.entity().downgrade();
        let theme = cx.theme().clone();

        Checkbox::new(arg.id())
            .label(arg.flag())
            .checked(arg.is_checked(&self.quick))
            .with_size(Size::Large)
            .text_size(scale::rem(15.))
            .w_full()
            .h(scale::rem(CONTROL_HEIGHT))
            .items_center()
            .rounded(scale::rem(8.))
            .bg(theme.background.opacity(0.35))
            .px_2()
            .on_click(move |checked, _window, cx| {
                let _ = entity.update(cx, |app, cx| {
                    app.set_quick_arg(arg, *checked, cx);
                });
            })
    }

    fn render_selection_card(&self, theme: &Theme) -> impl IntoElement {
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
            None => "Nothing selected".into(),
        };
        let subtitle: SharedString = match &self.selected {
            Some(entry) if entry.is_dir() => {
                format!("Folder: {}", display_path(&entry.path)).into()
            }
            Some(entry) => display_path(&entry.path).into(),
            None => "Select a file in the file list to get started.".into(),
        };
        let title_color = if self
            .selected
            .as_ref()
            .is_some_and(|entry| entry.is_runnable())
        {
            theme.primary
        } else {
            theme.foreground
        };

        v_flex()
            .w_full()
            .gap_1()
            .px_3()
            .py_2()
            .rounded(theme.radius)
            .border_1()
            .border_color(theme.border)
            .bg(theme.background)
            .child(
                div()
                    .text_size(scale::rem(11.))
                    .text_color(theme.muted_foreground)
                    .child("Selected file"),
            )
            .child(
                h_flex()
                    .w_full()
                    .min_w_0()
                    .gap_2()
                    .items_center()
                    .child(
                        Icon::new(icon)
                            .size_5()
                            .flex_shrink_0()
                            .text_color(icon_color),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(scale::rem(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(title_color)
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(title),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .text_size(scale::rem(12.))
                    .text_color(theme.muted_foreground)
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(subtitle),
            )
    }
}
