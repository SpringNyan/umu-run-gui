//! Application state and event handling.

use std::{
    path::PathBuf,
    process::Child,
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant},
};

use gpui_kit::component::{
    ActiveTheme, IndexPath, v_flex,
    dialog::DialogId,
    input::InputState,
    list::{ListEvent, ListState},
    WindowExt as _,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::browser::{self, FileEntry, FileListDelegate};
use crate::launcher::{self, UmuRunner};
use crate::options::{LaunchOptions, QuickArg, QuickOptions};
use crate::scale;
use crate::ui::log_dialog::{
    open_log_dialog, spawn_reader, LaunchLogView, LogDialogAction,
};
use crate::ui::{self, LayoutMode};

/// Ignore a second activation this soon after a folder navigation. In the
/// single-selection list a pointer click emits Confirm on every click, so a
/// double-click on a folder would otherwise navigate and then immediately act
/// on whatever row now sits under the pointer.
const NAVIGATION_GUARD: Duration = Duration::from_millis(300);

/// The launcher process currently owned by the GUI, along with its log pipes
/// and the dialog showing them.
struct RunningLaunch {
    name: SharedString,
    pid: u32,
    child: Child,
    log_rx: Receiver<String>,
    log_view: Entity<LaunchLogView>,
    action: Entity<LogDialogAction>,
    dialog_id: DialogId,
    stopping: bool,
    exited: bool,
}

pub struct UmuApp {
    pub(crate) cwd: PathBuf,
    pub(crate) dir_error: Option<String>,

    pub(crate) list: Entity<ListState<FileListDelegate>>,
    pub(crate) only_exe: bool,
    pub(crate) show_hidden: bool,

    pub(crate) extra_args_input: Entity<InputState>,
    pub(crate) extra_env_input: Entity<InputState>,
    pub(crate) gameid_input: Entity<InputState>,
    pub(crate) wineprefix_input: Entity<InputState>,
    pub(crate) protonpath_input: Entity<InputState>,

    pub(crate) quick: QuickOptions,
    pub(crate) advanced_open: bool,
    /// Whether umu is allowed to check for / download updates (network).
    pub(crate) allow_updates: bool,

    /// Whether the bottom launch sheet is expanded in the portrait layout.
    pub(crate) sheet_open: bool,

    pub(crate) selected: Option<FileEntry>,
    pub(crate) runner: Option<UmuRunner>,
    pub(crate) status: SharedString,
    pub(crate) status_is_error: bool,

    running: Option<RunningLaunch>,
    platform_scale: f32,
    last_navigation: Option<Instant>,
    _subscriptions: Vec<Subscription>,
}

impl UmuApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>, maximize_on_start: bool) -> Self {
        let platform_scale = window.scale_factor();
        scale::apply(platform_scale, window, cx);

        let extra_args_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Extra arguments, e.g. -windowed")
        });
        let extra_env_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Extra environment, e.g. PROTON_LOG=1")
        });
        let gameid_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("GAMEID (default: umu-default)")
        });
        let wineprefix_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("WINEPREFIX (default: ~/Games/umu/<GAMEID>)")
        });
        let protonpath_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("PROTONPATH (default: UMU-Proton)")
        });

        let list = cx.new(|cx| ListState::new(FileListDelegate::new(), window, cx));

        let subscriptions = vec![cx.subscribe_in(
            &list,
            window,
            |this, _, event: &ListEvent, window, cx| {
                this.on_list_event(event, window, cx);
            },
        )];

        let cwd = browser::home_dir().unwrap_or_else(|| PathBuf::from("/"));
        let runner = launcher::find_umu_runner();
        let (status, status_is_error) = match &runner {
            Some(runner) => (format!("umu-run: {}", runner.describe()).into(), false),
            None => (
                "umu-run not found. Put it beside this app or install it on PATH.".into(),
                true,
            ),
        };

        let mut app = Self {
            cwd,
            dir_error: None,
            list,
            only_exe: true,
            show_hidden: false,
            extra_args_input,
            extra_env_input,
            gameid_input,
            wineprefix_input,
            protonpath_input,
            quick: QuickOptions::default(),
            advanced_open: false,
            allow_updates: false,
            sheet_open: false,
            selected: None,
            runner,
            status,
            status_is_error,
            running: None,
            platform_scale,
            last_navigation: None,
            _subscriptions: subscriptions,
        };
        app.reload(window, cx);

        if maximize_on_start {
            // Some window managers ignore a maximize request made before the
            // window is mapped, so request it after the first event loop
            // turn and only if the window is still windowed.
            cx.spawn_in(window, async move |_, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
                cx.update(|window, _| {
                    if !window.is_maximized() {
                        window.zoom_window();
                    }
                })
                .ok();
            })
            .detach();
        }

        app
    }

    // -- browser state ------------------------------------------------------

    /// Re-read the current folder, applying the browse toggles.
    pub(crate) fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (items, dir_error) =
            match browser::read_directory(&self.cwd, self.only_exe, self.show_hidden) {
                Ok(items) => (items, None),
                Err(err) => (Vec::new(), Some(format!("Could not read this folder: {err}"))),
            };

        self.dir_error = dir_error;

        let empty_message: SharedString = if self.only_exe {
            "No .exe/.bat/.cmd files in this folder".into()
        } else {
            "This folder is empty".into()
        };

        self.selected = None;

        self.list.update(cx, |state, cx| {
            let delegate = state.delegate_mut();
            delegate.items = items;
            delegate.empty_message = empty_message;
            state.set_selected_index(None, window, cx);
            cx.notify();
        });
        cx.notify();
    }

    pub(crate) fn navigate_to(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.cwd = path;
        self.selected = None;

        if LayoutMode::for_window(window) == LayoutMode::Portrait {
            self.sheet_open = false;
        }

        self.reload(window, cx);
    }

    pub(crate) fn go_parent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let parent = self
            .cwd
            .parent()
            .map(|path| path.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("/"));

        if parent != self.cwd {
            self.navigate_to(parent, window, cx);
        } else {
            self.reload(window, cx);
        }
    }

    pub(crate) fn go_home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(home) = browser::home_dir() else {
            return;
        };

        if home != self.cwd {
            self.navigate_to(home, window, cx);
        } else {
            self.reload(window, cx);
        }
    }

    // -- list events --------------------------------------------------------

    fn entry_at(&self, ix: IndexPath, cx: &App) -> Option<FileEntry> {
        self.list.read(cx).delegate().items.get(ix.row).cloned()
    }

    fn on_list_event(
        &mut self,
        event: &ListEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            // A pointer click on an item, or Enter on the highlighted item.
            ListEvent::Confirm(ix) => {
                if self
                    .last_navigation
                    .is_some_and(|at| at.elapsed() < NAVIGATION_GUARD)
                {
                    return;
                }

                let Some(entry) = self.entry_at(*ix, cx) else {
                    return;
                };

                if entry.is_dir() {
                    self.last_navigation = Some(Instant::now());
                    self.navigate_to(entry.path, window, cx);
                    return;
                }

                let is_runnable = entry.is_runnable();
                self.selected = Some(entry);
                if is_runnable && LayoutMode::for_window(window) == LayoutMode::Portrait {
                    self.sheet_open = true;
                }
                cx.notify();
            }
            // Keyboard highlight movement; do not navigate, only update which
            // file the Run button refers to.
            ListEvent::Select(ix) => {
                let Some(entry) = self.entry_at(*ix, cx) else {
                    return;
                };
                let is_runnable = entry.is_runnable();
                self.selected = Some(entry);
                if is_runnable && LayoutMode::for_window(window) == LayoutMode::Portrait {
                    self.sheet_open = true;
                }
                cx.notify();
            }
            ListEvent::Cancel => {
                self.selected = None;
                cx.notify();
            }
        }
    }

    // -- launch options -----------------------------------------------------

    pub(crate) fn is_running(&self) -> bool {
        self.running.as_ref().is_some_and(|running| !running.exited)
    }

    pub(crate) fn set_quick_arg(&mut self, arg: QuickArg, checked: bool, cx: &mut Context<Self>) {
        arg.apply(&mut self.quick, checked);
        cx.notify();
    }

    fn launch_options(&self, cx: &App) -> LaunchOptions {
        LaunchOptions {
            quick: self.quick.clone(),
            extra_args: self.extra_args_input.read(cx).value().to_string(),
            extra_env: self.extra_env_input.read(cx).value().to_string(),
            game_id: self.gameid_input.read(cx).value().to_string(),
            wine_prefix: self.wineprefix_input.read(cx).value().to_string(),
            proton_path: self.protonpath_input.read(cx).value().to_string(),
            allow_updates: self.allow_updates,
        }
    }

    pub(crate) fn launch_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.running.is_some() {
            return;
        }

        let Some(entry) = self.selected.clone().filter(FileEntry::is_runnable) else {
            self.status = "Select a file first.".into();
            self.status_is_error = true;
            cx.notify();
            return;
        };

        let Some(runner) = self.runner.clone() else {
            self.status = "umu-run not found. Cannot launch.".into();
            self.status_is_error = true;
            cx.notify();
            return;
        };

        let options = self.launch_options(cx);
        match runner.spawn_captured(&entry.path, &options) {
            Ok(mut child) => {
                let pid = child.id();
                let (tx, log_rx) = mpsc::channel::<String>();
                if let Some(stdout) = child.stdout.take() {
                    spawn_reader(stdout, tx.clone());
                }
                if let Some(stderr) = child.stderr.take() {
                    spawn_reader(stderr, tx.clone());
                }
                drop(tx);

                let log_view = cx.new(|_| LaunchLogView::new());
                let title: SharedString = format!("Running {}", entry.name).into();
                let weak_app = cx.entity().downgrade();
                let action = cx.new(|_| LogDialogAction::new(weak_app, true));
                let dialog_id = open_log_dialog(
                    window,
                    cx,
                    log_view.clone(),
                    action.clone(),
                    title,
                    pid,
                );

                self.running = Some(RunningLaunch {
                    name: entry.name.clone(),
                    pid,
                    child,
                    log_rx,
                    log_view,
                    action,
                    dialog_id,
                    stopping: false,
                    exited: false,
                });
                self.status = format!("Running {} (PID {pid})", entry.name).into();
                self.status_is_error = false;
                cx.notify();

                // Poll the log channel and the child status on the UI thread.
                cx.spawn_in(window, async move |this, cx| {
                    loop {
                        cx.background_executor()
                            .timer(Duration::from_millis(100))
                            .await;
                        let keep_running = this
                            .update_in(cx, |app, _, cx| app.poll_launch(cx))
                            .unwrap_or(false);
                        if !keep_running {
                            break;
                        }
                    }
                })
                .detach();
            }
            Err(err) => {
                self.status = format!("Failed to launch {}: {err}", entry.name).into();
                self.status_is_error = true;
                cx.notify();
            }
        }
    }

    /// Drain log output and check whether the launcher has exited. Returns
    /// true while the process is still running. The dialog stays open after
    /// exit and switches its title action from Quit to Close.
    fn poll_launch(&mut self, cx: &mut Context<Self>) -> bool {
        let exited = {
            let Some(running) = self.running.as_mut() else {
                return false;
            };

            while let Ok(line) = running.log_rx.try_recv() {
                running
                    .log_view
                    .update(cx, |view, cx| view.push_line(line, cx));
            }

            match running.child.try_wait() {
                Ok(Some(status)) => Some(Ok(status)),
                Ok(None) => None,
                Err(err) => Some(Err(err)),
            }
        };

        let Some(result) = exited else {
            return true;
        };

        let Some(running) = self.running.as_mut() else {
            return false;
        };

        // Flush any lines that arrived between the last drain and the exit.
        while let Ok(line) = running.log_rx.try_recv() {
            running
                .log_view
                .update(cx, |view, cx| view.push_line(line, cx));
        }

        running.exited = true;
        running
            .action
            .update(cx, |action, cx| action.set_running(false, cx));

        let name = running.name.clone();
        let pid = running.pid;
        let stopping = running.stopping;

        match result {
            Ok(status) => {
                if stopping {
                    self.status = format!("Stopped {name} (PID {pid})").into();
                    self.status_is_error = false;
                } else {
                    self.status = format!("{name} (PID {pid}) exited: {status}").into();
                    self.status_is_error = !status.success();
                }
            }
            Err(err) => {
                self.status = format!("{name} (PID {pid}) status error: {err}").into();
                self.status_is_error = true;
            }
        }

        cx.notify();
        false
    }

    /// Close the log dialog after the launched process has exited.
    pub(crate) fn close_log_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(running) = self.running.as_ref() else {
            return;
        };
        if !running.exited {
            return;
        }
        let dialog_id = running.dialog_id;
        self.running = None;
        window.close_dialog_by_id(dialog_id, cx);
        cx.notify();
    }

    /// Quit the running application launched by this GUI (the game window and
    /// its launcher), leaving the GUI itself open.
    pub(crate) fn quit_running(&mut self, cx: &mut Context<Self>) {
        let Some(running) = self.running.as_mut() else {
            return;
        };
        if running.exited {
            return;
        }

        launcher::terminate_process_tree(running.pid);
        running.stopping = true;
        self.status = format!("Stopping {}...", running.name).into();
        self.status_is_error = false;
        cx.notify();
    }
}

impl Render for UmuApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let platform_scale = window.scale_factor();
        if (platform_scale - self.platform_scale).abs() > 0.001 {
            self.platform_scale = platform_scale;
            scale::apply(platform_scale, window, cx);
        }

        let theme = cx.theme().clone();
        let layout = LayoutMode::for_window(window);
        let (baseline_width, _) = ui::baseline_size(window);

        let title_bar = self.render_title_bar(cx);
        let browser = self.render_browser(cx);

        let side_panel = (layout == LayoutMode::Landscape).then(|| {
            self.render_side_panel(
                ui::side_panel_width(baseline_width),
                ui::side_panel_columns(baseline_width),
                cx,
            )
        });
        let sheet = (layout == LayoutMode::Portrait)
            .then(|| self.render_portrait_sheet(ui::sheet_columns(baseline_width), cx));

        let status_bar = self.render_status_bar(cx);

        let body = div()
            .flex()
            .flex_1()
            .min_h_0()
            .when(layout == LayoutMode::Landscape, |this| {
                this.flex_row().items_stretch()
            })
            .when(layout == LayoutMode::Portrait, |this| this.flex_col())
            .child(browser)
            .when_some(side_panel, |this, panel| this.child(panel))
            .when_some(sheet, |this, sheet| this.child(sheet));

        v_flex()
            .size_full()
            .bg(theme.background)
            .child(title_bar)
            .child(body)
            .child(status_bar)
    }
}
