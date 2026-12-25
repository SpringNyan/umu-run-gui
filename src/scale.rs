//! UI scaling.
//!
//! By default the UI follows the platform scale factor like any other app:
//! one design pixel is one logical pixel. `UMU_RUN_GUI_ABSOLUTE_SCALE` opts
//! into an absolute physical multiplier instead: the internal rem size is
//! `target / platform_scale`, so the physical result stays at `target` even
//! when the system DPI changes. The game launched by umu-run never sees any of
//! this because it is not exported to child processes and does not touch the
//! system DPI.

use std::sync::OnceLock;

use gpui_kit::base::{ScrollbarTheme, Theme as BaseTheme};
use gpui_kit::component::Theme;
use gpui_kit::{App, Pixels, Rems, Window, px, rems};

/// Design pixels per rem.
pub const BASE_FONT_SIZE: f32 = 16.0;

const MIN_SCALE: f32 = 0.5;
const MAX_SCALE: f32 = 4.0;

static ABSOLUTE_SCALE: OnceLock<Option<f32>> = OnceLock::new();

/// Parse `UMU_RUN_GUI_ABSOLUTE_SCALE` once at startup. Unset or invalid input
/// means following the platform scale factor; values are clamped to
/// `[0.5, 4.0]`.
pub fn init_from_env() {
    let _ = ABSOLUTE_SCALE.get_or_init(|| {
        std::env::var("UMU_RUN_GUI_ABSOLUTE_SCALE")
            .ok()
            .and_then(|spec| parse_scale(&spec))
    });
}

/// The explicitly configured absolute scale, if any. `None` follows the
/// platform scale factor.
pub fn absolute() -> Option<f32> {
    *ABSOLUTE_SCALE.get().unwrap_or(&None)
}

/// Logical-to-design ratio for this platform scale. Without an absolute scale
/// the ratio is 1, so the UI follows system DPI; with one it becomes
/// `target / platform_scale`, keeping the physical size at `target`.
fn ratio_for(platform_scale: f32, absolute: Option<f32>) -> f32 {
    absolute.unwrap_or(platform_scale) / platform_scale
}

/// Accepts `3`, `3.0` or `300%`. Rejects non-positive or non-finite values.
pub fn parse_scale(spec: &str) -> Option<f32> {
    let spec = spec.trim();
    if spec.is_empty() {
        return None;
    }

    let value = if let Some(percent) = spec.strip_suffix('%') {
        percent.trim().parse::<f32>().ok()? / 100.0
    } else {
        spec.parse::<f32>().ok()?
    };

    if !value.is_finite() || value <= 0.0 {
        return None;
    }
    Some(value.clamp(MIN_SCALE, MAX_SCALE))
}

/// Convert design pixels into rems. Every size in our own UI goes through
/// this so it follows the absolute scale.
pub fn rem(design_px: f32) -> Rems {
    rems(design_px / BASE_FONT_SIZE)
}

/// Apply the UI scale to the theme and window for the current platform scale
/// factor. Safe to call whenever the platform scale changes: the internal rem
/// size follows the platform unless an absolute scale is configured.
pub fn apply(platform_scale: f32, window: &mut Window, cx: &mut App) {
    let platform_scale = if platform_scale.is_finite() && platform_scale > 0.0 {
        platform_scale
    } else {
        1.0
    };
    let ratio = ratio_for(platform_scale, absolute());
    let font_size = BASE_FONT_SIZE * ratio;

    Theme::update(cx, |theme| {
        theme.font_size = px(font_size);
        theme.mono_font_size = px(13. * ratio);
        theme.radius = px(6. * ratio);
        theme.radius_lg = px(8. * ratio);
    });

    apply_scrollbar_theme(cx, ratio);
    // Theme::update can schedule a deferred font-resolution pass that rebuilds
    // the base theme again. Queue our scrollbar metrics after it so they are
    // not reset, and refresh so the window paints the new widths.
    cx.defer(move |cx| {
        apply_scrollbar_theme(cx, ratio);
        cx.refresh_windows();
    });

    window.set_rem_size(px(font_size));
}

/// Keep the scrollbar wide enough to grab on a touch screen. The base theme is
/// rebuilt by Theme::update, so this has to run after every sync. Sizes are in
/// design pixels multiplied by `ratio`: with an absolute scale the physical
/// width stays independent of the system scale factor, without one `ratio` is 1
/// and it follows the system like the rest of the UI.
fn apply_scrollbar_theme(cx: &mut App, ratio: f32) {
    let scrollbar = BaseTheme::global(cx).scrollbar;
    let styles = scrollbar
        .styles()
        .clone()
        .track(|style| style.width(px(16. * ratio)))
        .track_hover(|style| style.width(px(16. * ratio)))
        .track_active(|style| style.width(px(16. * ratio)))
        .thumb(|style| style.width(px(12. * ratio)).inset(px(2. * ratio)))
        .thumb_hover(|style| style.width(px(14. * ratio)).inset(px(1. * ratio)))
        .thumb_active(|style| style.width(px(14. * ratio)).inset(px(1. * ratio)));
    BaseTheme::global_mut(cx).scrollbar = ScrollbarTheme::new()
        .with_mode(scrollbar.mode())
        .with_motion(scrollbar.motion())
        .with_styles(styles);
}

/// Convert a logical window length into the design-pixel space used by
/// layout breakpoints. Without an absolute scale, design pixels are logical
/// pixels; with one they are physical pixels divided by the target.
pub fn baseline(length: Pixels, platform_scale: f32) -> f32 {
    baseline_for(length, platform_scale, absolute())
}

fn baseline_for(length: Pixels, platform_scale: f32, absolute: Option<f32>) -> f32 {
    let target = absolute.unwrap_or(platform_scale);
    f32::from(length) * platform_scale / target
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_scale_accepts_plain_and_percent() {
        assert_eq!(parse_scale("3"), Some(3.0));
        assert_eq!(parse_scale("3.0"), Some(3.0));
        assert_eq!(parse_scale("300%"), Some(3.0));
        assert_eq!(parse_scale(" 1.5 "), Some(1.5));
    }

    #[test]
    fn parse_scale_rejects_invalid_and_clamps() {
        assert_eq!(parse_scale(""), None);
        assert_eq!(parse_scale("abc"), None);
        assert_eq!(parse_scale("0"), None);
        assert_eq!(parse_scale("-2"), None);
        assert_eq!(parse_scale("10"), Some(MAX_SCALE));
        assert_eq!(parse_scale("10%"), Some(MIN_SCALE));
    }

    #[test]
    fn baseline_follows_the_platform_without_an_absolute_scale() {
        assert_eq!(baseline_for(px(540.), 1.0, None), 540.0);
        assert_eq!(baseline_for(px(270.), 2.0, None), 270.0);
        assert_eq!(ratio_for(2.0, None), 1.0);
    }

    #[test]
    fn baseline_divides_out_an_absolute_target_scale() {
        // With an absolute target, the same physical window gives the same
        // design size regardless of the platform scale factor.
        assert_eq!(baseline_for(px(540.), 1.0, Some(3.0)), 180.0);
        assert_eq!(baseline_for(px(270.), 2.0, Some(3.0)), 180.0);
        assert_eq!(ratio_for(2.0, Some(3.0)), 1.5);
    }
}
