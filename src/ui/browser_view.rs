//! Browser view: navigation toolbar, browse toggles and the virtual file list.

use gpui_kit::component::{
    ActiveTheme, Icon, IconName, Sizable, Size, h_flex, v_flex,
    checkbox::Checkbox,
    label::Label,
    list::List,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::UmuApp;
use crate::browser::display_path;
use crate::scale;
use crate::ui::widgets::icon_button;
use crate::ui::CONTROL_HEIGHT;

impl UmuApp {
    pub(crate) fn render_browser(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();

        let toolbar = h_flex()
            .w_full()
            .flex_shrink_0()
            .px_2()
            .py_2()
            .gap_1()
            .items_center()
            .border_b_1()
            .border_color(theme.border)
            .child(icon_button(
                "browser-parent",
                IconName::ArrowUp,
                "Parent folder",
                cx.listener(|this, _, window, cx| this.go_parent(window, cx)),
            ))
            .child(icon_button(
                "browser-home",
                IconName::HardDrive,
                "Home folder",
                cx.listener(|this, _, window, cx| this.go_home(window, cx)),
            ))
            .child(icon_button(
                "browser-refresh",
                IconName::RefreshCw,
                "Refresh",
                cx.listener(|this, _, window, cx| this.reload(window, cx)),
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .px_1()
                    .text_size(scale::rem(13.))
                    .text_color(theme.muted_foreground)
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(display_path(&self.cwd)),
            );

        let toggles = h_flex()
            .w_full()
            .flex_shrink_0()
            .flex_wrap()
            .items_center()
            .gap_x_4()
            .gap_y_1()
            .px_2()
            .pb_2()
            .child(
                Checkbox::new("browser-only-exe")
                    .label("Only .exe/.bat/.cmd")
                    .checked(self.only_exe)
                    .with_size(Size::Large)
                    .text_size(scale::rem(15.))
                    .h(scale::rem(CONTROL_HEIGHT))
                    .items_center()
                    .on_click(cx.listener(|this, checked: &bool, window, cx| {
                        this.only_exe = *checked;
                        this.reload(window, cx);
                    })),
            )
            .child(
                Checkbox::new("browser-show-hidden")
                    .label("Show hidden files")
                    .checked(self.show_hidden)
                    .with_size(Size::Large)
                    .text_size(scale::rem(15.))
                    .h(scale::rem(CONTROL_HEIGHT))
                    .items_center()
                    .on_click(cx.listener(|this, checked: &bool, window, cx| {
                        this.show_hidden = *checked;
                        this.reload(window, cx);
                    })),
            );

        let list_area = v_flex()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .p_1()
            .when(self.dir_error.is_none(), |this| {
                this.child(List::new(&self.list).flex_1())
            })
            .when_some(self.dir_error.clone(), |this, error| {
                this.child(
                    v_flex()
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .p_4()
                        .text_color(theme.danger)
                        .child(Icon::new(IconName::TriangleAlert).size_8())
                        .child(
                            Label::new(error)
                                .text_size(scale::rem(14.))
                                .text_color(theme.danger),
                        ),
                )
            });

        v_flex()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .bg(theme.background)
            .child(toolbar)
            .child(toggles)
            .child(list_area)
    }
}
