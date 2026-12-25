//! Filesystem browsing model and the virtual list delegate used by the
//! browser view.

use std::path::{Path, PathBuf};

use gpui_kit::component::{
    ActiveTheme, Icon, IconName, IndexPath, Selectable, h_flex,
    label::Label,
    list::{ListDelegate, ListItem, ListState},
    v_flex,
};
use gpui_kit::*;

use crate::scale;

/// The kinds of entries the browser distinguishes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind {
    Directory,
    Exe,
    /// Windows batch/command script (.bat / .cmd).
    Script,
    File,
}

/// One row in the file list.
#[derive(Clone, Debug)]
pub struct FileEntry {
    pub path: PathBuf,
    pub name: SharedString,
    pub kind: EntryKind,
}

impl FileEntry {
    pub fn is_dir(&self) -> bool {
        self.kind == EntryKind::Directory
    }

    pub fn is_exe(&self) -> bool {
        self.kind == EntryKind::Exe
    }

    pub fn is_script(&self) -> bool {
        self.kind == EntryKind::Script
    }

    /// Any non-folder entry can be handed to umu-run; wine/proton decides
    /// whether the file type is actually executable.
    pub fn is_runnable(&self) -> bool {
        !self.is_dir()
    }
}

pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

/// Show the home folder as `~` so long paths fit on phone-sized screens.
pub fn display_path(path: &Path) -> String {
    let Some(home) = home_dir() else {
        return path.display().to_string();
    };

    match path.strip_prefix(&home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}

/// Read one directory. Folders come first, then entries in
/// case-insensitive name order.
pub fn read_directory(
    dir: &Path,
    only_exe: bool,
    show_hidden: bool,
) -> std::io::Result<Vec<FileEntry>> {
    let mut entries = Vec::new();

    for dir_entry in std::fs::read_dir(dir)?.flatten() {
        let path = dir_entry.path();
        let name = dir_entry.file_name().to_string_lossy().into_owned();

        if !show_hidden && name.starts_with('.') {
            continue;
        }

        // Follow symlinks so a link to a folder stays navigable.
        let is_dir = std::fs::metadata(&path)
            .map(|metadata| metadata.is_dir())
            .unwrap_or(false);
        let extension = Path::new(&name).extension().and_then(|ext| ext.to_str());
        let is_exe = !is_dir
            && extension.is_some_and(|ext| ext.eq_ignore_ascii_case("exe"));
        let is_script = !is_dir
            && extension.is_some_and(|ext| {
                ext.eq_ignore_ascii_case("bat") || ext.eq_ignore_ascii_case("cmd")
            });

        if only_exe && !is_dir && !is_exe && !is_script {
            continue;
        }
        let kind = if is_dir {
            EntryKind::Directory
        } else if is_exe {
            EntryKind::Exe
        } else if is_script {
            EntryKind::Script
        } else {
            EntryKind::File
        };

        entries.push(FileEntry {
            path,
            name: name.into(),
            kind,
        });
    }

    entries.sort_by(|a, b| {
        b.is_dir()
            .cmp(&a.is_dir())
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    Ok(entries)
}

/// Data behind the virtual file list.
pub struct FileListDelegate {
    pub items: Vec<FileEntry>,
    pub selected: Option<IndexPath>,
    pub empty_message: SharedString,
}

impl FileListDelegate {
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            selected: None,
            empty_message: "This folder is empty".into(),
        }
    }
}

impl ListDelegate for FileListDelegate {
    type Item = FileListItem;

    fn items_count(&self, _section: usize, _cx: &App) -> usize {
        self.items.len()
    }

    fn render_item(
        &mut self,
        ix: IndexPath,
        _window: &mut Window,
        _cx: &mut Context<ListState<Self>>,
    ) -> Option<Self::Item> {
        let entry = self.items.get(ix.row)?.clone();
        Some(FileListItem {
            entry,
            selected: self.selected == Some(ix),
        })
    }

    fn set_selected_index(
        &mut self,
        ix: Option<IndexPath>,
        _window: &mut Window,
        _cx: &mut Context<ListState<Self>>,
    ) {
        self.selected = ix;
    }

    fn item_accessibility_label(&self, ix: IndexPath, _cx: &App) -> Option<SharedString> {
        let entry = self.items.get(ix.row)?;
        let suffix = match entry.kind {
            EntryKind::Directory => "folder",
            EntryKind::Exe => "Windows executable",
            EntryKind::Script => "Windows batch script",
            EntryKind::File => "file",
        };
        Some(format!("{} ({suffix})", entry.name).into())
    }

    fn render_empty(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> impl IntoElement {
        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .gap_2()
            .p_4()
            .child(
                Icon::new(IconName::Inbox)
                    .size_8()
                    .text_color(cx.theme().muted_foreground),
            )
            .child(
                Label::new(self.empty_message.clone())
                    .text_size(scale::rem(14.))
                    .text_color(cx.theme().muted_foreground),
            )
    }
}

/// One file row: icon + name, a badge for `.exe`/`.bat`/`.cmd` files, and a
/// chevron for folders. It has a fixed height because the virtual list
/// requires every row to be the same size.
#[derive(IntoElement)]
pub struct FileListItem {
    entry: FileEntry,
    selected: bool,
}

impl Selectable for FileListItem {
    fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.selected
    }
}

impl RenderOnce for FileListItem {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();

        let FileListItem { entry, selected } = self;

        let (icon, icon_color, name_color, weight) = if entry.is_dir() {
            (
                IconName::Folder,
                theme.foreground,
                theme.foreground,
                FontWeight::SEMIBOLD,
            )
        } else if entry.is_exe() || entry.is_script() {
            (
                IconName::Play,
                theme.primary,
                theme.primary,
                FontWeight::SEMIBOLD,
            )
        } else {
            (
                IconName::File,
                theme.muted_foreground,
                theme.foreground,
                FontWeight::NORMAL,
            )
        };

        let mut row = h_flex()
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
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(scale::rem(16.))
                    .font_weight(weight)
                    .text_color(name_color)
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(entry.name.clone()),
            );

        let badge: Option<String> = if entry.is_exe() {
            Some("EXE".to_string())
        } else if entry.is_script() {
            Path::new(entry.name.as_ref())
                .extension()
                .and_then(|ext| ext.to_str())
                .map(|ext| ext.to_ascii_uppercase())
        } else {
            None
        };
        if let Some(badge) = badge {
            row = row.child(
                div()
                    .flex_shrink_0()
                    .px_2()
                    .py_1()
                    .rounded(scale::rem(6.))
                    .bg(theme.primary.opacity(0.15))
                    .text_size(scale::rem(10.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme.primary)
                    .child(badge),
            );
        }

        if entry.is_dir() {
            row = row.child(
                Icon::new(IconName::ChevronRight)
                    .size_4()
                    .flex_shrink_0()
                    .text_color(theme.muted_foreground),
            );
        }

        ListItem::new(SharedString::from(format!(
            "file-row-{}",
            entry.path.display()
        )))
        .selected(selected)
        .h(scale::rem(52.))
        .px_3()
        .overflow_x_hidden()
        .child(row)
    }
}
