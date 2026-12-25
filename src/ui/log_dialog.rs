//! In-window log viewer used by the launch dialog.

use std::io::{BufRead, BufReader, Read};
use std::sync::mpsc::Sender;

use gpui_kit::component::{
    ActiveTheme as _, WindowExt as _, button::{Button, ButtonVariants as _},
    dialog::DialogId, h_flex, label::Label, scroll::ScrollableElement as _, v_flex,
};
use gpui_kit::*;

use crate::app::UmuApp;
use crate::scale;

/// Maximum number of log lines kept in memory. Very chatty Proton logs are
/// truncated from the top so the UI stays responsive.
const MAX_LOG_LINES: usize = 4000;

/// Scrollable text view that shows the captured umu-run output.
pub struct LaunchLogView {
    lines: Vec<String>,
    scroll: ScrollHandle,
}

impl LaunchLogView {
    pub fn new() -> Self {
        Self {
            lines: Vec::new(),
            scroll: ScrollHandle::new(),
        }
    }

    pub fn push_line(&mut self, line: String, cx: &mut Context<Self>) {
        self.lines.push(line);

        if self.lines.len() > MAX_LOG_LINES {
            let overflow = self.lines.len() - MAX_LOG_LINES;
            self.lines.drain(..overflow);
        }

        self.scroll.scroll_to_bottom();
        cx.notify();
    }
}

impl Render for LaunchLogView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let mut log = v_flex()
            .id("launch-log-scroll")
            .size_full()
            .min_h_0()
            .relative()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .vertical_scrollbar(&self.scroll)
            .rounded(theme.radius)
            .border_1()
            .border_color(theme.border)
            .bg(theme.background)
            .p_2()
            .font_family(theme.mono_font_family.clone())
            .text_size(scale::rem(12.))
            .text_color(theme.foreground);

        if self.lines.is_empty() {
            log = log.child(
                div()
                    .text_color(theme.muted_foreground)
                    .child("Waiting for output..."),
            );
        } else {
            // Render the whole log as one selectable text run so a drag can
            // span lines and Ctrl/Cmd+C copies the selected output.
            let text: SharedString = self.lines.join("\n").into();
            log = log.child(
                Label::new(text)
                    .id("launch-log-text")
                    .selectable(true)
                    .w_full()
                    .flex_shrink_0()
                    .font_family(theme.mono_font_family.clone())
                    .text_size(scale::rem(12.))
                    .text_color(theme.foreground),
            );
        }

        log
    }
}

/// Start two reader threads that forward lines from a child pipe to the UI
/// channel. Invalid UTF-8 is replaced rather than dropping the line.
pub fn spawn_reader(mut stream: impl Read + Send + 'static, tx: Sender<String>) {
    std::thread::spawn(move || {
        let mut reader = BufReader::new(&mut stream);
        let mut buf = Vec::new();

        loop {
            buf.clear();
            match reader.read_until(b'\n', &mut buf) {
                Ok(0) => break,
                Ok(_) => {
                    while matches!(buf.last(), Some(b'\n' | b'\r')) {
                        buf.pop();
                    }
                    let line = String::from_utf8_lossy(&buf);
                    if tx.send(strip_ansi(&line)).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });
}

/// Remove ANSI escape sequences and carriage returns so the log is readable
/// as plain text.
fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();

    while let Some(ch) = chars.next() {
        match ch {
            '\u{1b}' => {
                // CSI sequence: ESC [ ... final byte in @..~
                if chars.peek() == Some(&'[') {
                    chars.next();
                    while let Some(&next) = chars.peek() {
                        chars.next();
                        if ('@'..='~').contains(&next) {
                            break;
                        }
                    }
                } else {
                    chars.next();
                }
            }
            '\r' => {}
            other => out.push(other),
        }
    }

    out
}

/// Title-bar action for the log dialog: red `Quit` while the launcher is
/// running, normal `Close` once it has exited.
pub struct LogDialogAction {
    app: WeakEntity<UmuApp>,
    running: bool,
}

impl LogDialogAction {
    pub fn new(app: WeakEntity<UmuApp>, running: bool) -> Self {
        Self { app, running }
    }

    pub fn set_running(&mut self, running: bool, cx: &mut Context<Self>) {
        if self.running != running {
            self.running = running;
            cx.notify();
        }
    }
}

impl Render for LogDialogAction {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let app = self.app.clone();
        let running = self.running;

        if running {
            Button::new("log-dialog-quit")
                .danger()
                .label("Quit")
                .on_click(move |_, _, cx| {
                    let _ = app.update(cx, |app, cx| app.quit_running(cx));
                })
        } else {
            Button::new("log-dialog-close")
                .label("Close")
                .on_click(move |_, window, cx| {
                    let _ = app.update(cx, |app, cx| app.close_log_dialog(window, cx));
                })
        }
    }
}

/// Open the in-window modal log dialog. It cannot be dismissed by clicking
/// the overlay or pressing Escape; the title-bar action closes it after the
/// launched process has exited.
pub fn open_log_dialog(
    window: &mut Window,
    cx: &mut App,
    log_view: Entity<LaunchLogView>,
    action: Entity<LogDialogAction>,
    title: SharedString,
    pid: u32,
) -> DialogId {
    window.open_dialog(cx, move |dialog, window, _cx| {
        let log_view = log_view.clone();
        let action = action.clone();
        let viewport = window.viewport_size();
        // Stretch the dialog to the available window area while leaving the
        // same 1rem margin on every side, so the log gets all available space
        // in both portrait and landscape and the margin scales with the UI.
        let margin = scale::rem(16.).to_pixels(window.rem_size());
        let dialog_width = (viewport.width - margin * 2.).max(px(0.));
        let dialog_height = (viewport.height - margin * 2.).max(px(0.));

        dialog
            .title(
                h_flex()
                    .w_full()
                    .min_w_0()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .min_w_0()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(title.clone()),
                    )
                    .child(action),
            )
            .w(dialog_width)
            .h(dialog_height)
            .margin_top(margin)
            .close_button(false)
            .overlay_closable(false)
            .keyboard(false)
            // Use DialogContent rather than `.child()` so the log view sits in
            // the fixed-height dialog surface instead of the dialog's own
            // scroll area. That gives our log scroll container a bounded
            // height, so it scrolls internally and can auto-scroll to the end.
            .content(move |content, _window, cx| {
                let log_view = log_view.clone();
                let theme = cx.theme().clone();
                content
                    .w_full()
                    .min_h_0()
                    .gap_2()
                    .child(
                        div()
                            .text_size(scale::rem(12.))
                            .text_color(theme.muted_foreground)
                            .child(format!(
                                "umu-run is running (PID {pid}). Output is shown live."
                            )),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .child(log_view),
                    )
            })
    })
}
