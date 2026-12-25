//! Small shared building blocks.

use gpui_kit::component::{
    ActiveTheme, IconName, Sizable, Size, v_flex,
    button::{Button, ButtonVariants},
    input::{Input, InputState},
};
use gpui_kit::*;

use crate::scale;
use crate::ui::CONTROL_HEIGHT;

/// A square ghost button with a 44px hit target.
pub(crate) fn icon_button(
    id: &'static str,
    icon: IconName,
    tooltip: &'static str,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    Button::new(id)
        .ghost()
        .with_size(Size::Large)
        .icon(icon)
        .tooltip(tooltip)
        .accessibility_label(tooltip)
        .w(scale::rem(CONTROL_HEIGHT))
        .h(scale::rem(CONTROL_HEIGHT))
        .on_click(on_click)
}

/// A single-line input with a label above it. The input itself has a 44px
/// hit target.
pub(crate) fn labeled_input(
    label: &'static str,
    input: &Entity<InputState>,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();

    v_flex()
        .w_full()
        .gap_1()
        .child(
            div()
                .text_size(scale::rem(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.muted_foreground)
                .child(label),
        )
        .child(
            Input::new(input)
                .w_full()
                .h(scale::rem(CONTROL_HEIGHT))
                .px_3(),
        )
}
