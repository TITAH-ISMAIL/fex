use std::collections::BTreeSet;
#[cfg(target_os = "linux")]
use std::collections::HashSet;
use std::env;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Rect;
use ratatui::widgets::TableState;
use ratatui_image::picker::Picker;

use crate::entry::{
    Entry, SearchResult, Sort, SortField, read_entries, search_entries, sort_entries,
};
use crate::format::display_path;
use crate::keymap::{Action, KeyChord, Keymap};
use crate::preview::{Preview, build_preview};
use crate::theme::Theme;

const DOUBLE_CLICK_TIME: Duration = Duration::from_millis(450);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Normal,
    Filter,
    Search,
    Help,
    Location,
    Prompt(PromptKind),
    Confirm(ConfirmKind),
    Menu,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptKind {
    NewFolder,
    NewFile,
    Rename,
    OpenWith,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmKind {
    Delete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsSection {
    Themes,
    Keys,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusKind {
    Info,
    Success,
    Error,
}

#[derive(Debug, Clone)]
pub struct Status {
    pub text: String,
    pub kind: StatusKind,
}

#[derive(Debug, Clone)]
pub struct FileClipboard {
    pub paths: Vec<PathBuf>,
    pub cut: bool,
}

impl FileClipboard {
    pub fn is_cut(&self, path: &Path) -> bool {
        self.cut && self.paths.iter().any(|candidate| candidate == path)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceKind {
    Location,
    Partition,
    Heading,
}

#[derive(Debug, Clone)]
pub struct Place {
    pub label: String,
    pub icon: &'static str,
    pub path: PathBuf,
    pub kind: PlaceKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolbarAction {
    Back,
    Forward,
    Up,
    Home,
    Refresh,
    NewTab,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogButton {
    Confirm,
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    Open,
    OpenInTab,
    OpenInKitty,
    OpenWith,
    Copy,
    Cut,
    Paste,
    Duplicate,
    Rename,
    CopyPath,
    Delete,
    Separator,
    NewFolder,
    NewFile,
    Refresh,
    Settings,
    KeySettings,
    SortByName,
    SortBySize,
    SortByModified,
    SortByCreated,
    SortByAccessed,
    SortByType,
    SortReverse,
}

#[derive(Debug, Clone)]
pub struct MenuItem {
    pub action: MenuAction,
    pub label: &'static str,
    pub hint: String,
}

impl MenuItem {
    fn action(action: MenuAction, label: &'static str, hint: impl Into<String>) -> Self {
        Self {
            action,
            label,
            hint: hint.into(),
        }
    }

    fn separator() -> Self {
        Self {
            action: MenuAction::Separator,
            label: "",
            hint: String::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct MenuState {
    pub anchor: (u16, u16),
    pub target: Option<PathBuf>,
    pub items: Vec<MenuItem>,
    pub selected: usize,
}

/// Screen regions recorded during rendering so mouse events can be hit-tested.
#[derive(Debug, Clone, Default)]
pub struct Hits {
    pub tabs: Vec<(Rect, usize)>,
    pub tab_close: Vec<(Rect, usize)>,
    pub toolbar: Vec<(Rect, ToolbarAction)>,
    pub breadcrumbs: Vec<(Rect, PathBuf)>,
    pub places: Vec<(Rect, PathBuf)>,
    pub headers: Vec<(Rect, SortField)>,
    pub rows: Vec<(Rect, usize)>,
    pub dialog_buttons: Vec<(Rect, DialogButton)>,
    pub menu_items: Vec<(Rect, MenuAction)>,
    pub settings_rows: Vec<(Rect, usize)>,
    pub settings_tabs: Vec<(Rect, SettingsSection)>,
    pub key_rows: Vec<(Rect, Action)>,
    pub search_field: Option<Rect>,
    pub address_bar: Rect,
    pub search_rows: Vec<(Rect, usize)>,
    pub search_area: Rect,
    pub list_area: Rect,
    pub preview_area: Rect,
    pub sidebar_area: Rect,
    pub menu_area: Rect,
}

impl Hits {
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

pub struct Tab {
    pub cwd: PathBuf,
    pub all_entries: Vec<Entry>,
    pub visible: Vec<usize>,
    pub selected: usize,
    pub filter: String,
    pub preview: Option<Preview>,
    pub back: Vec<PathBuf>,
    pub forward: Vec<PathBuf>,
    pub selected_paths: BTreeSet<PathBuf>,
    pub selection_anchor: Option<PathBuf>,
    pub table_state: TableState,
    pub viewport_rows: usize,
}

impl Tab {
    fn load(
        cwd: PathBuf,
        show_hidden: bool,
        sort: Sort,
        select_name: Option<&str>,
    ) -> io::Result<Self> {
        let mut all_entries = read_entries(&cwd, show_hidden)?;
        sort_entries(&mut all_entries, sort);
        let mut tab = Self {
            cwd,
            all_entries,
            visible: Vec::new(),
            selected: 0,
            filter: String::new(),
            preview: None,
            back: Vec::new(),
            forward: Vec::new(),
            selected_paths: BTreeSet::new(),
            selection_anchor: None,
            table_state: TableState::default(),
            viewport_rows: 10,
        };
        tab.rebuild_visible(select_name, show_hidden);
        Ok(tab)
    }

    pub fn selected_entry(&self) -> Option<&Entry> {
        self.visible
            .get(self.selected)
            .and_then(|&index| self.all_entries.get(index))
    }

    pub fn title(&self, home: Option<&Path>) -> String {
        if let Some(home) = home
            && self.cwd == home
        {
            return "Home".to_string();
        }
        self.cwd
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| self.cwd.display().to_string())
    }

    fn refresh_preview(&mut self, show_hidden: bool) {
        self.preview = self
            .selected_entry()
            .map(|entry| build_preview(entry, show_hidden));
    }

    fn rebuild_visible(&mut self, select_name: Option<&str>, show_hidden: bool) {
        let needle = self.filter.to_lowercase();
        self.visible = self
            .all_entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| needle.is_empty() || entry.name.to_lowercase().contains(&needle))
            .map(|(index, _)| index)
            .collect();

        let target = select_name
            .and_then(|name| {
                self.visible
                    .iter()
                    .position(|&index| self.all_entries[index].name == name)
            })
            .unwrap_or(0);

        self.selected = target.min(self.visible.len().saturating_sub(1));
        self.table_state = TableState::default();
        self.refresh_preview(show_hidden);
    }

    fn retain_existing_selection(&mut self) {
        let existing: BTreeSet<PathBuf> = self
            .all_entries
            .iter()
            .map(|entry| entry.path.clone())
            .collect();
        self.selected_paths.retain(|path| existing.contains(path));
        if self
            .selection_anchor
            .as_ref()
            .is_some_and(|path| !existing.contains(path))
        {
            self.selection_anchor = None;
        }
    }
}

pub struct App {
    pub mode: Mode,
    pub tabs: Vec<Tab>,
    pub active_tab: usize,
    pub home: Option<PathBuf>,
    pub places: Vec<Place>,
    pub show_hidden: bool,
    pub sort: Sort,
    pub status: Option<Status>,
    pub input: String,
    pub dialog_error: Option<String>,
    pub pending_delete: Vec<PathBuf>,
    pub pending_open_with: Option<PathBuf>,
    pub theme: Theme,
    /// Last applied/confirmed theme. Live previews never change it, so saving
    /// an unrelated keybinding cannot persist an unconfirmed preview.
    pub settings_original: Theme,
    pub keymap: Keymap,
    pub settings_section: SettingsSection,
    pub settings_selected: usize,
    pub settings_key_selected: usize,
    pub keys_capturing: bool,
    pub key_notice: Option<String>,
    pub settings_dirty: bool,
    pub file_clipboard: Option<FileClipboard>,
    /// Terminal graphics protocol selected at startup (or halfblocks in tests).
    pub picker: Picker,
    pub menu: Option<MenuState>,
    pub search_query: String,
    pub search_results: Vec<SearchResult>,
    pub search_selected: usize,
    pub search_truncated: bool,
    pub hits: Hits,
    pub should_quit: bool,
    filter_backup: String,
    last_click: Option<(Instant, PathBuf)>,
}

impl App {
    pub fn new(start: PathBuf) -> io::Result<Self> {
        let mut select_name = None;
        let mut start = start;

        if start.is_file() {
            select_name = start
                .file_name()
                .map(|name| name.to_string_lossy().into_owned());
            if let Some(parent) = start.parent() {
                start = parent.to_path_buf();
            }
        }

        let home = env::var_os("HOME")
            .map(PathBuf::from)
            .filter(|path| !path.as_os_str().is_empty());
        let places = build_places(home.as_deref());
        let tab = Tab::load(start, false, Sort::default(), select_name.as_deref())?;

        Ok(Self {
            mode: Mode::Normal,
            tabs: vec![tab],
            active_tab: 0,
            home,
            places,
            show_hidden: false,
            sort: Sort::default(),
            status: None,
            input: String::new(),
            dialog_error: None,
            pending_delete: Vec::new(),
            pending_open_with: None,
            theme: Theme::default(),
            settings_original: Theme::default(),
            keymap: Keymap::default(),
            settings_section: SettingsSection::Themes,
            settings_selected: Theme::default().index(),
            settings_key_selected: 0,
            keys_capturing: false,
            key_notice: None,
            settings_dirty: false,
            file_clipboard: None,
            picker: Picker::halfblocks(),
            menu: None,
            search_query: String::new(),
            search_results: Vec::new(),
            search_selected: 0,
            search_truncated: false,
            hits: Hits::default(),
            should_quit: false,
            filter_backup: String::new(),
            last_click: None,
        })
    }

    pub fn active(&self) -> &Tab {
        &self.tabs[self.active_tab]
    }

    pub fn active_mut(&mut self) -> &mut Tab {
        &mut self.tabs[self.active_tab]
    }

    pub fn cwd(&self) -> &Path {
        &self.active().cwd
    }

    #[cfg(test)]
    pub fn selected_entry(&self) -> Option<&Entry> {
        self.active().selected_entry()
    }

    // -----------------------------------------------------------------------
    // Keyboard input
    // -----------------------------------------------------------------------

    pub fn on_key(&mut self, key: KeyEvent) {
        // While capturing a new shortcut every key (including Esc and Ctrl+C)
        // belongs to the capture dialog; Esc cancels it there.
        if self.mode == Mode::Settings && self.keys_capturing {
            self.on_key_capture(key);
            return;
        }
        if self.is_global_quit_key(&key) {
            self.should_quit = true;
            return;
        }

        match self.mode {
            Mode::Normal => self.on_normal_key(key),
            Mode::Filter => self.on_filter_key(key),
            Mode::Search => self.on_search_key(key),
            Mode::Help => self.on_help_key(key),
            Mode::Location => self.on_location_key(key),
            Mode::Prompt(kind) => self.on_prompt_key(kind, key),
            Mode::Confirm(_) => self.on_confirm_key(key),
            Mode::Menu => self.on_menu_key(key),
            Mode::Settings => self.on_settings_key(key),
        }
    }

    /// A Ctrl/Alt-modified binding for Quit works from every mode, including
    /// dialogs; plain keys such as `q` still only quit from the main view.
    fn is_global_quit_key(&self, key: &KeyEvent) -> bool {
        if !key
            .modifiers
            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
        {
            return false;
        }
        let event = KeyEvent::new(key.code, key.modifiers);
        let Some(chord) = KeyChord::from_event(event) else {
            return false;
        };
        self.keymap.lookup(chord) == Some(Action::Quit)
    }

    fn on_normal_key(&mut self, key: KeyEvent) {
        let Some(chord) = KeyChord::from_event(key) else {
            return;
        };
        let Some(action) = self.keymap.lookup(chord) else {
            return;
        };
        self.perform_action(action);
    }

    fn perform_action(&mut self, action: Action) {
        match action {
            Action::Quit => self.should_quit = true,
            Action::Help => {
                self.mode = Mode::Help;
                self.menu = None;
                self.status = None;
            }
            Action::Filter => self.begin_filter(),
            Action::GlobalSearch => self.begin_search(),
            Action::ToggleHidden => self.toggle_hidden(),
            Action::Refresh => self.refresh(),
            Action::MoveDown => self.move_selection(1),
            Action::MoveUp => self.move_selection(-1),
            Action::JumpTop => self.jump_to(0),
            Action::JumpBottom => self.jump_to_last(),
            Action::PageDown => {
                let step = self.page_step();
                self.move_selection(step);
            }
            Action::PageUp => {
                let step = self.page_step();
                self.move_selection(-step);
            }
            Action::Open => self.enter_selected(),
            Action::Parent => self.go_parent(),
            Action::Back => self.go_back(),
            Action::Forward => self.go_forward(),
            Action::HomeFolder => self.go_home(),
            Action::Location => self.begin_location(),
            Action::ToggleSelect => self.toggle_multiselect_current(),
            Action::SelectAll => self.select_all_visible(),
            Action::ActionsMenu => self.open_menu_for_selected(),
            Action::CopyPath => self.copy_selected_paths(),
            Action::CopyFiles => self.copy_to_file_clipboard(),
            Action::CutFiles => self.cut_to_file_clipboard(),
            Action::PasteFiles => self.paste_clipboard(),
            Action::DuplicateFiles => self.duplicate_selected(),
            Action::NewFolder => self.begin_new_folder(),
            Action::NewFile => self.begin_new_file(),
            Action::Rename => self.begin_rename(),
            Action::Delete => self.begin_delete(),
            Action::OpenWith => self.begin_open_with(),
            Action::OpenInKitty => {
                let folder = self.kitty_target();
                self.open_in_kitty(&folder);
            }
            Action::ThemeSettings => self.open_settings(),
            Action::KeySettings => self.open_settings_keys(),
            Action::SortCycle => self.cycle_sort(),
            Action::SortReverse => self.toggle_sort_direction(),
            Action::NewTab => self.new_tab(),
            Action::CloseTab => self.close_active_tab(),
            Action::NextTab => self.next_tab(1),
            Action::PrevTab => self.next_tab(-1),
            Action::OpenInNewTab => self.enter_selected_in_new_tab(),
            Action::SwitchTab(number) => {
                if (1..=self.tabs.len()).contains(&number) {
                    self.switch_tab(number - 1);
                }
            }
            Action::Clear => {
                if !self.active().filter.is_empty() {
                    self.clear_filter();
                } else if !self.active().selected_paths.is_empty() {
                    self.clear_multi_selection();
                    self.status = None;
                }
            }
        }
    }

    fn on_filter_key(&mut self, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            if matches!(key.code, KeyCode::Char('u') | KeyCode::Char('U')) {
                self.active_mut().filter.clear();
                self.reapply_filter();
                self.status = None;
            }
            return;
        }
        if key.modifiers.contains(KeyModifiers::ALT) {
            return;
        }

        match key.code {
            KeyCode::Esc => {
                let backup = std::mem::take(&mut self.filter_backup);
                self.active_mut().filter = backup;
                self.mode = Mode::Normal;
                self.status = None;
                self.reapply_filter();
            }
            KeyCode::Enter => {
                self.mode = Mode::Normal;
                self.status = None;
            }
            KeyCode::Backspace => {
                if self.active_mut().filter.pop().is_some() {
                    self.status = None;
                    self.reapply_filter();
                }
            }
            KeyCode::Char(ch) => {
                self.active_mut().filter.push(ch);
                self.status = None;
                self.reapply_filter();
            }
            _ => {}
        }
    }

    fn on_search_key(&mut self, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            if matches!(key.code, KeyCode::Char('u') | KeyCode::Char('U')) {
                self.search_query.clear();
                self.search_results.clear();
                self.search_selected = 0;
                self.search_truncated = false;
                self.status = None;
            }
            return;
        }
        if key.modifiers.contains(KeyModifiers::ALT) {
            return;
        }
        match key.code {
            KeyCode::Esc => self.cancel_search(),
            KeyCode::Enter => self.open_search_selected(),
            KeyCode::Up => self.move_search_selection(-1),
            KeyCode::Down => self.move_search_selection(1),
            KeyCode::PageUp => self.move_search_selection(-10),
            KeyCode::PageDown => self.move_search_selection(10),
            KeyCode::Home => {
                if !self.search_results.is_empty() {
                    self.search_selected = 0;
                }
            }
            KeyCode::End => {
                if !self.search_results.is_empty() {
                    self.search_selected = self.search_results.len() - 1;
                }
            }
            KeyCode::Backspace => {
                if self.search_query.pop().is_some() {
                    self.run_search();
                }
            }
            KeyCode::Char(ch) => {
                self.search_query.push(ch);
                self.run_search();
            }
            _ => {}
        }
    }

    fn on_help_key(&mut self, key: KeyEvent) {
        if matches!(
            key.code,
            KeyCode::Esc | KeyCode::Enter | KeyCode::Char('?') | KeyCode::Char('q')
        ) {
            self.mode = Mode::Normal;
        }
    }

    fn on_location_key(&mut self, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            if matches!(key.code, KeyCode::Char('u') | KeyCode::Char('U')) {
                self.input.clear();
                self.dialog_error = None;
            }
            return;
        }
        if key.modifiers.contains(KeyModifiers::ALT) {
            return;
        }
        match key.code {
            KeyCode::Esc => self.cancel_modal(),
            KeyCode::Enter => self.submit_location(),
            KeyCode::Backspace => {
                if self.input.pop().is_some() {
                    self.dialog_error = None;
                }
            }
            KeyCode::Char(ch) => {
                self.input.push(ch);
                self.dialog_error = None;
            }
            _ => {}
        }
    }

    fn on_prompt_key(&mut self, _kind: PromptKind, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            if matches!(key.code, KeyCode::Char('u') | KeyCode::Char('U')) {
                self.input.clear();
                self.dialog_error = None;
            }
            return;
        }
        if key.modifiers.contains(KeyModifiers::ALT) {
            return;
        }
        match key.code {
            KeyCode::Esc => self.cancel_modal(),
            KeyCode::Enter => self.submit_prompt(),
            KeyCode::Backspace => {
                if self.input.pop().is_some() {
                    self.dialog_error = None;
                }
            }
            KeyCode::Char(ch) => {
                self.input.push(ch);
                self.dialog_error = None;
            }
            _ => {}
        }
    }

    fn on_confirm_key(&mut self, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL)
            || key.modifiers.contains(KeyModifiers::ALT)
        {
            return;
        }
        match key.code {
            KeyCode::Enter | KeyCode::Char('y') | KeyCode::Char('Y') => self.confirm_delete(),
            KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Char('q') => {
                self.cancel_modal();
            }
            _ => {}
        }
    }

    fn on_menu_key(&mut self, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL)
            || key.modifiers.contains(KeyModifiers::ALT)
        {
            return;
        }
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') | KeyCode::Left => self.close_menu(),
            KeyCode::Up | KeyCode::Char('k') => self.menu_move(-1),
            KeyCode::Down | KeyCode::Char('j') => self.menu_move(1),
            KeyCode::Enter | KeyCode::Right | KeyCode::Char('l') | KeyCode::Char(' ') => {
                self.menu_confirm()
            }
            _ => {}
        }
    }

    fn on_settings_key(&mut self, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL)
            && matches!(key.code, KeyCode::Char('s') | KeyCode::Char('S'))
        {
            self.confirm_settings();
            return;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL)
            || key.modifiers.contains(KeyModifiers::ALT)
        {
            return;
        }
        match key.code {
            KeyCode::Tab if key.modifiers.contains(KeyModifiers::SHIFT) => {
                self.switch_settings_section(-1);
                return;
            }
            KeyCode::Tab => {
                self.switch_settings_section(1);
                return;
            }
            KeyCode::BackTab => {
                self.switch_settings_section(-1);
                return;
            }
            _ => {}
        }
        match self.settings_section {
            SettingsSection::Themes => self.on_theme_settings_key(key),
            SettingsSection::Keys => self.on_key_settings_key(key),
        }
    }

    fn on_theme_settings_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => self.cancel_settings(),
            KeyCode::Enter | KeyCode::Char(' ') | KeyCode::Char('l') | KeyCode::Right => {
                self.confirm_settings()
            }
            KeyCode::Up | KeyCode::Char('k') | KeyCode::Left => self.settings_move(-1),
            KeyCode::Down | KeyCode::Char('j') => self.settings_move(1),
            KeyCode::Home | KeyCode::Char('g') => self.select_settings_theme(0),
            KeyCode::End | KeyCode::Char('G') => self.select_settings_theme(Theme::ALL.len() - 1),
            KeyCode::Char(ch) if ch.is_ascii_digit() => {
                let number = ch.to_digit(10).unwrap_or(0) as usize;
                if (1..=Theme::ALL.len()).contains(&number) {
                    self.select_settings_theme(number - 1);
                }
            }
            _ => {}
        }
    }

    fn on_key_settings_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => self.cancel_settings(),
            KeyCode::Up | KeyCode::Char('k') => self.key_settings_move(-1),
            KeyCode::Down | KeyCode::Char('j') => self.key_settings_move(1),
            KeyCode::Home | KeyCode::Char('g') => self.select_key_action(0),
            KeyCode::End | KeyCode::Char('G') => {
                self.select_key_action(Action::ALL.len().saturating_sub(1))
            }
            KeyCode::PageUp => self.key_settings_move(-10),
            KeyCode::PageDown => self.key_settings_move(10),
            KeyCode::Enter | KeyCode::Char(' ') | KeyCode::Char('l') | KeyCode::Right => {
                self.keys_capturing = true;
                self.key_notice = None;
            }
            KeyCode::Delete | KeyCode::Backspace => self.reset_selected_key_action(),
            KeyCode::Char('R') => self.reset_all_key_actions(),
            _ => {}
        }
    }

    fn on_key_capture(&mut self, key: KeyEvent) {
        if key.code == KeyCode::Esc
            && !key
                .modifiers
                .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
        {
            self.keys_capturing = false;
            self.key_notice = Some("Rebind cancelled".to_string());
            return;
        }
        let Some(chord) = KeyChord::from_event(key) else {
            self.key_notice = Some("That key cannot be bound — press another or Esc".to_string());
            return;
        };
        self.keys_capturing = false;
        let index = self
            .settings_key_selected
            .min(Action::ALL.len().saturating_sub(1));
        let action = Action::ALL[index];
        if self.keymap.chords(action).contains(&chord) {
            self.key_notice = Some(format!("{} already uses {}", action.label(), chord.short()));
            return;
        }
        let outcome = self.keymap.rebind(action, chord);
        if !outcome.changed {
            return;
        }
        self.settings_dirty = true;
        let notice = match outcome.conflict {
            Some(other) if outcome.swapped => format!(
                "{} → {} · {} took its old keys",
                action.label(),
                chord.short(),
                other.label()
            ),
            Some(other) => format!(
                "{} → {} · moved from {}",
                action.label(),
                chord.short(),
                other.label()
            ),
            None => format!("{} → {}", action.label(), chord.short()),
        };
        self.key_notice = Some(notice);
    }

    fn selected_key_action(&self) -> Action {
        let index = self
            .settings_key_selected
            .min(Action::ALL.len().saturating_sub(1));
        Action::ALL[index]
    }

    fn key_settings_move(&mut self, delta: isize) {
        let len = Action::ALL.len() as isize;
        let next = (self.settings_key_selected as isize + delta).rem_euclid(len.max(1)) as usize;
        self.settings_key_selected = next;
        self.key_notice = None;
    }

    fn select_key_action(&mut self, index: usize) {
        if index < Action::ALL.len() {
            self.settings_key_selected = index;
            self.key_notice = None;
        }
    }

    fn reset_selected_key_action(&mut self) {
        let action = self.selected_key_action();
        let label = action.label();
        if self.keymap.reset_action(action) {
            self.settings_dirty = true;
            self.key_notice = Some(format!("{label} reset to defaults"));
        } else {
            self.key_notice = Some(format!("{label} already has default keys"));
        }
    }

    fn reset_all_key_actions(&mut self) {
        if self.keymap.reset_all() {
            self.settings_dirty = true;
            self.key_notice = Some("All shortcuts reset to defaults".to_string());
        } else {
            self.key_notice = Some("All shortcuts already use defaults".to_string());
        }
    }

    fn switch_settings_section(&mut self, delta: isize) {
        let current = match self.settings_section {
            SettingsSection::Themes => 0isize,
            SettingsSection::Keys => 1,
        };
        let next = (current + delta).rem_euclid(2);
        self.set_settings_section(if next == 0 {
            SettingsSection::Themes
        } else {
            SettingsSection::Keys
        });
    }

    fn set_settings_section(&mut self, section: SettingsSection) {
        if self.settings_section != section {
            self.settings_section = section;
            self.keys_capturing = false;
            self.key_notice = None;
        }
    }

    fn on_settings_mouse(&mut self, mouse: MouseEvent) {
        if !matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
            return;
        }
        if self.keys_capturing {
            // Clicking while capturing cancels the capture rather than closing
            // the overlay or accidentally activating a button.
            self.keys_capturing = false;
            self.key_notice = Some("Rebind cancelled".to_string());
            return;
        }
        let button = self
            .hits
            .dialog_buttons
            .iter()
            .find(|(rect, _)| rect_contains(*rect, mouse.column, mouse.row))
            .map(|(_, button)| *button);
        if let Some(button) = button {
            match button {
                DialogButton::Confirm => self.confirm_settings(),
                DialogButton::Cancel => self.cancel_settings(),
            }
            return;
        }
        let tab = self
            .hits
            .settings_tabs
            .iter()
            .find(|(rect, _)| rect_contains(*rect, mouse.column, mouse.row))
            .map(|(_, section)| *section);
        if let Some(section) = tab {
            self.set_settings_section(section);
            return;
        }
        match self.settings_section {
            SettingsSection::Themes => {
                let index = self
                    .hits
                    .settings_rows
                    .iter()
                    .find(|(rect, _)| rect_contains(*rect, mouse.column, mouse.row))
                    .map(|(_, index)| *index);
                if let Some(index) = index {
                    self.select_settings_theme(index);
                }
            }
            SettingsSection::Keys => {
                let action = self
                    .hits
                    .key_rows
                    .iter()
                    .find(|(rect, _)| rect_contains(*rect, mouse.column, mouse.row))
                    .map(|(_, action)| *action);
                if let Some(action) = action
                    && let Some(index) = Action::ALL.iter().position(|item| *item == action)
                {
                    self.select_key_action(index);
                    self.keys_capturing = true;
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // Settings (themes and keyboard shortcuts)
    // -----------------------------------------------------------------------

    fn open_settings(&mut self) {
        self.open_settings_section(SettingsSection::Themes);
    }

    fn open_settings_keys(&mut self) {
        self.open_settings_section(SettingsSection::Keys);
    }

    fn open_settings_section(&mut self, section: SettingsSection) {
        self.settings_selected = self.theme.index();
        self.settings_original = self.theme;
        self.settings_section = section;
        self.settings_key_selected = 0;
        self.keys_capturing = false;
        self.key_notice = None;
        self.mode = Mode::Settings;
        self.status = None;
        self.menu = None;
        self.input.clear();
        self.dialog_error = None;
        self.pending_open_with = None;
        self.filter_backup.clear();
    }

    fn settings_move(&mut self, delta: isize) {
        let len = Theme::ALL.len() as isize;
        let next = (self.settings_selected as isize + delta).rem_euclid(len) as usize;
        self.select_settings_theme(next);
    }

    fn select_settings_theme(&mut self, index: usize) {
        if let Some(&theme) = Theme::ALL.get(index) {
            self.settings_selected = index;
            // Themes are previewed live; Esc restores the original selection.
            self.theme = theme;
        }
    }

    fn confirm_settings(&mut self) {
        self.mode = Mode::Normal;
        self.keys_capturing = false;
        self.key_notice = None;
        if self.theme != self.settings_original {
            self.settings_original = self.theme;
            self.settings_dirty = true;
            self.set_status(
                format!("Theme set to {}", self.theme.name()),
                StatusKind::Success,
            );
        } else {
            self.status = None;
        }
    }

    fn cancel_settings(&mut self) {
        self.theme = self.settings_original;
        self.mode = Mode::Normal;
        self.keys_capturing = false;
        self.key_notice = None;
        self.status = None;
    }

    // -----------------------------------------------------------------------
    // Mouse input
    // -----------------------------------------------------------------------

    pub fn on_mouse(&mut self, mouse: MouseEvent) {
        match self.mode {
            Mode::Normal => self.on_normal_mouse(mouse),
            Mode::Menu => self.on_menu_mouse(mouse),
            Mode::Prompt(_) | Mode::Confirm(_) => self.on_dialog_mouse(mouse),
            Mode::Help => {
                if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                    self.mode = Mode::Normal;
                }
            }
            Mode::Settings => self.on_settings_mouse(mouse),
            Mode::Search => self.on_search_mouse(mouse),
            Mode::Filter | Mode::Location => {}
        }
    }

    fn on_search_mouse(&mut self, mouse: MouseEvent) {
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                if let Some(index) = self
                    .hits
                    .search_rows
                    .iter()
                    .find(|(rect, _)| rect_contains(*rect, mouse.column, mouse.row))
                    .map(|(_, index)| *index)
                {
                    if index < self.search_results.len() {
                        self.search_selected = index;
                        self.open_search_selected();
                    }
                }
            }
            MouseEventKind::ScrollDown => self.move_search_selection(3),
            MouseEventKind::ScrollUp => self.move_search_selection(-3),
            _ => {}
        }
    }

    fn on_normal_mouse(&mut self, mouse: MouseEvent) {
        let column = mouse.column;
        let row = mouse.row;
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                self.on_left_click(column, row, mouse.modifiers);
            }
            MouseEventKind::Down(MouseButton::Right) => {
                if let Some(index) = self.hit_row(column, row) {
                    self.right_click_row(index, column, row);
                } else if rect_contains(self.hits.list_area, column, row) {
                    self.active_mut().selected_paths.clear();
                    self.active_mut().selection_anchor = None;
                    self.open_menu_at((column, row), None);
                }
            }
            MouseEventKind::Down(MouseButton::Middle) => {
                if let Some(index) = self.hit_row(column, row) {
                    let target = {
                        let tab = self.active();
                        tab.visible.get(index).and_then(|&ei| {
                            let entry = tab.all_entries.get(ei)?;
                            entry.is_dir.then(|| entry.path.clone())
                        })
                    };
                    if let Some(path) = target {
                        self.open_in_new_tab(path);
                    }
                }
            }
            MouseEventKind::ScrollDown if rect_contains(self.hits.list_area, column, row) => {
                self.move_selection(3);
            }
            MouseEventKind::ScrollUp if rect_contains(self.hits.list_area, column, row) => {
                self.move_selection(-3);
            }
            _ => {}
        }
    }

    fn on_left_click(&mut self, column: u16, row: u16, modifiers: KeyModifiers) {
        if let Some(&(_, action)) = self
            .hits
            .toolbar
            .iter()
            .find(|(rect, _)| rect_contains(*rect, column, row))
        {
            self.perform_toolbar(action);
            return;
        }
        if let Some(&(_, index)) = self
            .hits
            .tab_close
            .iter()
            .find(|(rect, _)| rect_contains(*rect, column, row))
        {
            self.close_tab(index);
            return;
        }
        if let Some(&(_, index)) = self
            .hits
            .tabs
            .iter()
            .find(|(rect, _)| rect_contains(*rect, column, row))
        {
            self.switch_tab(index);
            return;
        }
        if let Some(path) = self
            .hits
            .breadcrumbs
            .iter()
            .find(|(rect, _)| rect_contains(*rect, column, row))
            .map(|(_, path)| path.clone())
        {
            if path != self.active().cwd {
                self.navigate_report(path);
            }
            return;
        }
        if let Some(path) = self
            .hits
            .places
            .iter()
            .find(|(rect, _)| rect_contains(*rect, column, row))
            .map(|(_, path)| path.clone())
        {
            if path != self.active().cwd {
                self.navigate_report(path);
            }
            return;
        }
        if self
            .hits
            .search_field
            .is_some_and(|rect| rect_contains(rect, column, row))
        {
            self.begin_search();
            return;
        }
        if rect_contains(self.hits.address_bar, column, row) {
            self.begin_location();
            return;
        }
        if let Some(&(_, field)) = self
            .hits
            .headers
            .iter()
            .find(|(rect, _)| rect_contains(*rect, column, row))
        {
            self.toggle_sort(field);
            return;
        }
        if let Some(index) = self.hit_row(column, row) {
            self.mouse_click_row(index, modifiers);
            return;
        }
        if rect_contains(self.hits.list_area, column, row) {
            self.active_mut().selected_paths.clear();
            self.active_mut().selection_anchor = None;
            self.status = None;
        }
    }

    fn on_dialog_mouse(&mut self, mouse: MouseEvent) {
        if !matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
            return;
        }
        let Some(&(_, button)) = self
            .hits
            .dialog_buttons
            .iter()
            .find(|(rect, _)| rect_contains(*rect, mouse.column, mouse.row))
        else {
            return;
        };
        match button {
            DialogButton::Confirm => self.dialog_confirm(),
            DialogButton::Cancel => self.cancel_modal(),
        }
    }

    fn on_menu_mouse(&mut self, mouse: MouseEvent) {
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                if let Some(&(_, action)) = self
                    .hits
                    .menu_items
                    .iter()
                    .find(|(rect, _)| rect_contains(*rect, mouse.column, mouse.row))
                {
                    let target = self.menu.as_ref().and_then(|menu| menu.target.clone());
                    self.execute_menu_action(action, target);
                    return;
                }
                if !rect_contains(self.hits.menu_area, mouse.column, mouse.row) {
                    self.close_menu();
                }
            }
            MouseEventKind::Down(MouseButton::Right) => self.close_menu(),
            _ => {}
        }
    }

    fn hit_row(&self, column: u16, row: u16) -> Option<usize> {
        self.hits
            .rows
            .iter()
            .find(|(rect, _)| rect_contains(*rect, column, row))
            .map(|(_, index)| *index)
    }

    fn mouse_click_row(&mut self, index: usize, modifiers: KeyModifiers) {
        let Some(path) = ({
            let tab = self.active();
            tab.visible.get(index).and_then(|&entry_index| {
                tab.all_entries
                    .get(entry_index)
                    .map(|entry| entry.path.clone())
            })
        }) else {
            return;
        };

        let now = Instant::now();
        let plain = modifiers.is_empty();
        let is_double = plain
            && self.last_click.as_ref().is_some_and(|(then, last_path)| {
                *last_path == path && now.duration_since(*then) <= DOUBLE_CLICK_TIME
            });

        self.click_row(index, modifiers);
        if is_double {
            self.last_click = None;
            self.enter_selected();
        } else {
            self.last_click = Some((now, path));
        }
    }

    fn right_click_row(&mut self, index: usize, column: u16, row: u16) {
        let Some(path) = ({
            let tab = self.active();
            tab.visible.get(index).and_then(|&entry_index| {
                tab.all_entries
                    .get(entry_index)
                    .map(|entry| entry.path.clone())
            })
        }) else {
            return;
        };
        let show_hidden = self.show_hidden;
        let tab = self.active_mut();
        if !tab.selected_paths.contains(&path) {
            tab.selected_paths.clear();
            tab.selection_anchor = Some(path.clone());
        }
        tab.selected = index;
        tab.refresh_preview(show_hidden);
        self.status = None;
        self.open_menu_at((column, row), Some(path));
    }

    fn click_row(&mut self, index: usize, modifiers: KeyModifiers) {
        let show_hidden = self.show_hidden;
        let tab = self.active_mut();
        if index >= tab.visible.len() {
            return;
        }
        let entry_index = tab.visible[index];
        let path = tab.all_entries[entry_index].path.clone();

        if modifiers.contains(KeyModifiers::SHIFT) {
            let anchor_index = tab
                .selection_anchor
                .clone()
                .and_then(|anchor| {
                    tab.visible
                        .iter()
                        .position(|&ei| tab.all_entries[ei].path == anchor)
                })
                .unwrap_or(tab.selected);
            let (start, end) = if anchor_index <= index {
                (anchor_index, index)
            } else {
                (index, anchor_index)
            };
            tab.selected_paths.clear();
            for pos in start..=end {
                if let Some(&entry_index) = tab.visible.get(pos) {
                    let selected_path = tab.all_entries[entry_index].path.clone();
                    tab.selected_paths.insert(selected_path);
                }
            }
            tab.selected = index;
        } else if modifiers.contains(KeyModifiers::CONTROL) {
            if !tab.selected_paths.remove(&path) {
                tab.selected_paths.insert(path.clone());
            }
            tab.selection_anchor = Some(path);
            tab.selected = index;
        } else {
            tab.selected_paths.clear();
            tab.selection_anchor = Some(path);
            tab.selected = index;
        }
        tab.refresh_preview(show_hidden);
        self.status = None;
    }

    fn perform_toolbar(&mut self, action: ToolbarAction) {
        match action {
            ToolbarAction::Back => self.go_back(),
            ToolbarAction::Forward => self.go_forward(),
            ToolbarAction::Up => self.go_parent(),
            ToolbarAction::Home => self.go_home(),
            ToolbarAction::Refresh => self.refresh(),
            ToolbarAction::NewTab => self.new_tab(),
            ToolbarAction::Settings => self.open_settings(),
        }
    }

    // -----------------------------------------------------------------------
    // Navigation
    // -----------------------------------------------------------------------

    fn begin_filter(&mut self) {
        self.filter_backup = self.active().filter.clone();
        self.mode = Mode::Filter;
        self.status = None;
    }

    fn begin_search(&mut self) {
        self.mode = Mode::Search;
        self.menu = None;
        self.status = None;
        self.dialog_error = None;
        self.filter_backup.clear();
        self.search_query.clear();
        self.search_results.clear();
        self.search_selected = 0;
        self.search_truncated = false;
    }

    fn cancel_search(&mut self) {
        self.mode = Mode::Normal;
        self.search_query.clear();
        self.search_results.clear();
        self.search_selected = 0;
        self.search_truncated = false;
        self.status = None;
    }

    fn run_search(&mut self) {
        let query = self.search_query.trim().to_string();
        if query.is_empty() {
            self.search_results.clear();
            self.search_selected = 0;
            self.search_truncated = false;
            return;
        }
        let root = self.active().cwd.clone();
        let show_hidden = self.show_hidden;
        let (results, truncated) = search_entries(&root, &query, show_hidden, 300);
        self.search_results = results;
        self.search_selected = self
            .search_selected
            .min(self.search_results.len().saturating_sub(1));
        self.search_truncated = truncated;
    }

    fn move_search_selection(&mut self, delta: isize) {
        if self.search_results.is_empty() {
            return;
        }
        let last = self.search_results.len() - 1;
        let next = (self.search_selected as isize + delta).clamp(0, last as isize) as usize;
        self.search_selected = next;
    }

    fn open_search_selected(&mut self) {
        let Some(hit) = self.search_results.get(self.search_selected).cloned() else {
            return;
        };
        let entry = hit.entry;
        self.cancel_search();
        if entry.is_dir {
            if let Err(error) = self.navigate_to(entry.path.clone()) {
                self.set_status(
                    format!("Cannot open {}: {error}", entry.name),
                    StatusKind::Error,
                );
            }
        } else {
            let parent = entry
                .path
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| self.cwd().to_path_buf());
            if let Err(error) = self.navigate_to_select(parent, Some(&entry.name)) {
                self.set_status(
                    format!("Cannot open {}: {error}", entry.name),
                    StatusKind::Error,
                );
            }
        }
    }

    fn clear_filter(&mut self) {
        self.active_mut().filter.clear();
        self.filter_backup.clear();
        self.mode = Mode::Normal;
        self.reapply_filter();
        self.set_status("Filter cleared", StatusKind::Info);
    }

    fn reapply_filter(&mut self) {
        let select_name = self
            .active()
            .selected_entry()
            .map(|entry| entry.name.clone());
        let show_hidden = self.show_hidden;
        self.active_mut()
            .rebuild_visible(select_name.as_deref(), show_hidden);
    }

    fn load_dir(
        &mut self,
        path: &Path,
        select_name: Option<&str>,
        clear_filter: bool,
    ) -> io::Result<()> {
        let show_hidden = self.show_hidden;
        let sort = self.sort;
        let mut all_entries = read_entries(path, show_hidden)?;
        sort_entries(&mut all_entries, sort);

        let tab = self.active_mut();
        tab.cwd = path.to_path_buf();
        tab.all_entries = all_entries;
        if clear_filter {
            tab.filter.clear();
            tab.selected_paths.clear();
            tab.selection_anchor = None;
        } else {
            tab.retain_existing_selection();
        }
        tab.rebuild_visible(select_name, show_hidden);
        Ok(())
    }

    fn navigate_to_select(&mut self, path: PathBuf, select_name: Option<&str>) -> io::Result<()> {
        let old = self.active().cwd.clone();
        self.load_dir(&path, select_name, true)?;
        if old != path {
            let tab = self.active_mut();
            tab.back.push(old);
            tab.forward.clear();
        }
        self.mode = Mode::Normal;
        self.menu = None;
        self.input.clear();
        self.dialog_error = None;
        self.filter_backup.clear();
        self.status = None;
        Ok(())
    }

    fn navigate_to(&mut self, path: PathBuf) -> io::Result<()> {
        self.navigate_to_select(path, None)
    }

    fn navigate_report(&mut self, path: PathBuf) -> bool {
        let name = folder_label(&path);
        match self.navigate_to(path) {
            Ok(()) => true,
            Err(error) => {
                self.set_status(format!("Cannot open {name}: {error}"), StatusKind::Error);
                false
            }
        }
    }

    fn go_parent(&mut self) {
        let Some(parent) = self.active().cwd.parent().map(Path::to_path_buf) else {
            self.set_status("Already at the filesystem root", StatusKind::Info);
            return;
        };
        let came_from = self
            .active()
            .cwd
            .file_name()
            .map(|name| name.to_string_lossy().into_owned());

        if let Err(error) = self.navigate_to_select(parent, came_from.as_deref()) {
            self.set_status(
                format!("Cannot read parent folder: {error}"),
                StatusKind::Error,
            );
        }
    }

    fn go_back(&mut self) {
        let Some(previous) = self.active().back.last().cloned() else {
            return;
        };
        let current = self.active().cwd.clone();
        let select = current
            .file_name()
            .map(|name| name.to_string_lossy().into_owned());
        match self.load_dir(&previous, select.as_deref(), true) {
            Ok(()) => {
                let tab = self.active_mut();
                tab.back.pop();
                tab.forward.push(current);
                self.mode = Mode::Normal;
                self.menu = None;
                self.filter_backup.clear();
                self.status = None;
            }
            Err(error) => {
                self.set_status(format!("Cannot open folder: {error}"), StatusKind::Error)
            }
        }
    }

    fn go_forward(&mut self) {
        let Some(next) = self.active().forward.last().cloned() else {
            return;
        };
        let current = self.active().cwd.clone();
        let select = current
            .file_name()
            .map(|name| name.to_string_lossy().into_owned());
        match self.load_dir(&next, select.as_deref(), true) {
            Ok(()) => {
                let tab = self.active_mut();
                tab.forward.pop();
                tab.back.push(current);
                self.mode = Mode::Normal;
                self.menu = None;
                self.filter_backup.clear();
                self.status = None;
            }
            Err(error) => {
                self.set_status(format!("Cannot open folder: {error}"), StatusKind::Error)
            }
        }
    }

    fn go_home(&mut self) {
        let Some(home) = self.home.clone() else {
            self.set_status("Home folder is not available", StatusKind::Info);
            return;
        };
        if self.active().cwd == home {
            return;
        }
        self.navigate_report(home);
    }

    fn enter_selected(&mut self) {
        let Some(entry) = self.active().selected_entry().cloned() else {
            return;
        };
        if entry.is_dir {
            self.navigate_report(entry.path);
        } else {
            self.open_entry(&entry);
        }
    }

    fn enter_selected_in_new_tab(&mut self) {
        let Some(entry) = self.active().selected_entry().cloned() else {
            return;
        };
        if entry.is_dir {
            if self.open_tab(entry.path, None) {
                self.status = None;
            }
        } else {
            self.open_entry(&entry);
        }
    }

    fn open_path(&mut self, path: &Path) {
        if path.is_dir() {
            self.navigate_report(path.to_path_buf());
        } else {
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string());
            match open_with_system(path) {
                Ok(()) => self.set_status(format!("Opening {name}…"), StatusKind::Info),
                Err(error) => {
                    self.set_status(format!("Could not open {name}: {error}"), StatusKind::Error)
                }
            }
        }
    }

    fn open_entry(&mut self, entry: &Entry) {
        match open_with_system(&entry.path) {
            Ok(()) => self.set_status(format!("Opening {}…", entry.name), StatusKind::Info),
            Err(error) => self.set_status(
                format!("Could not open {}: {error}", entry.name),
                StatusKind::Error,
            ),
        }
    }

    /// The folder opened by the kitty action: the selected folder when there
    /// is one, otherwise the current folder (for files or empty listings).
    fn kitty_target(&self) -> PathBuf {
        self.active()
            .selected_entry()
            .filter(|entry| entry.is_dir)
            .map(|entry| entry.path.clone())
            .unwrap_or_else(|| self.active().cwd.clone())
    }

    fn open_in_kitty(&mut self, folder: &Path) {
        let label = item_label(folder);
        if !folder.is_dir() {
            self.set_status(
                format!("Cannot open {label} in kitty: folder no longer exists"),
                StatusKind::Error,
            );
            return;
        }
        match launch_in_kitty(folder) {
            Ok(()) => self.set_status(format!("Opening {label} in kitty…"), StatusKind::Info),
            Err(error) => self.set_status(
                format!("Could not open {label} in kitty: {error}"),
                StatusKind::Error,
            ),
        }
    }

    // -----------------------------------------------------------------------
    // Tabs
    // -----------------------------------------------------------------------

    fn open_tab(&mut self, path: PathBuf, select_name: Option<&str>) -> bool {
        let name = folder_label(&path);
        match Tab::load(path, self.show_hidden, self.sort, select_name) {
            Ok(tab) => {
                let insert_at = self.active_tab + 1;
                self.tabs.insert(insert_at, tab);
                self.active_tab = insert_at;
                self.mode = Mode::Normal;
                self.menu = None;
                self.filter_backup.clear();
                self.input.clear();
                self.dialog_error = None;
                self.status = None;
                true
            }
            Err(error) => {
                self.set_status(format!("Cannot open {name}: {error}"), StatusKind::Error);
                false
            }
        }
    }

    fn new_tab(&mut self) {
        let (cwd, select_name) = {
            let tab = self.active();
            (
                tab.cwd.clone(),
                tab.selected_entry().map(|entry| entry.name.clone()),
            )
        };
        if self.open_tab(cwd, select_name.as_deref()) {
            self.status = None;
        }
    }

    fn open_in_new_tab(&mut self, path: PathBuf) {
        if path.is_dir() {
            if self.open_tab(path, None) {
                self.status = None;
            }
        } else {
            self.open_path(&path);
        }
    }

    fn close_active_tab(&mut self) {
        self.close_tab(self.active_tab);
    }

    fn close_tab(&mut self, index: usize) {
        if index >= self.tabs.len() {
            return;
        }
        if self.tabs.len() == 1 {
            self.set_status("At least one tab stays open", StatusKind::Info);
            return;
        }
        self.tabs.remove(index);
        if index < self.active_tab {
            self.active_tab -= 1;
        } else if self.active_tab >= self.tabs.len() {
            self.active_tab = self.tabs.len().saturating_sub(1);
        }
        self.mode = Mode::Normal;
        self.menu = None;
        self.filter_backup.clear();
        self.input.clear();
        self.dialog_error = None;
        self.status = None;
    }

    fn switch_tab(&mut self, index: usize) {
        if index >= self.tabs.len() || index == self.active_tab {
            return;
        }
        self.active_tab = index;
        self.mode = Mode::Normal;
        self.menu = None;
        self.filter_backup.clear();
        self.input.clear();
        self.dialog_error = None;
        self.status = None;
    }

    fn next_tab(&mut self, delta: isize) {
        let count = self.tabs.len();
        if count <= 1 {
            return;
        }
        let next = (self.active_tab as isize + delta).rem_euclid(count as isize) as usize;
        self.switch_tab(next);
    }

    // -----------------------------------------------------------------------
    // Sorting, selection and view options
    // -----------------------------------------------------------------------

    fn toggle_hidden(&mut self) {
        let selected_name = self
            .active()
            .selected_entry()
            .map(|entry| entry.name.clone());
        let cwd = self.active().cwd.clone();
        let next = !self.show_hidden;
        let sort = self.sort;
        match read_entries(&cwd, next) {
            Ok(mut entries) => {
                sort_entries(&mut entries, sort);
                self.show_hidden = next;
                let show_hidden = self.show_hidden;
                let tab = self.active_mut();
                tab.all_entries = entries;
                tab.retain_existing_selection();
                tab.rebuild_visible(selected_name.as_deref(), show_hidden);
                self.set_status(
                    if self.show_hidden {
                        "Hidden files shown"
                    } else {
                        "Hidden files hidden"
                    },
                    StatusKind::Info,
                );
            }
            Err(error) => self.set_status(
                format!("Cannot reload this folder: {error}"),
                StatusKind::Error,
            ),
        }
    }

    fn refresh(&mut self) {
        let selected_name = self
            .active()
            .selected_entry()
            .map(|entry| entry.name.clone());
        match self.reload_active(selected_name.as_deref(), false) {
            Ok(()) => self.set_status("Folder refreshed", StatusKind::Success),
            Err(error) => self.set_status(
                format!("Cannot refresh this folder: {error}"),
                StatusKind::Error,
            ),
        }
    }

    fn reload_active(&mut self, select_name: Option<&str>, clear_filter: bool) -> io::Result<()> {
        let path = self.active().cwd.clone();
        self.load_dir(&path, select_name, clear_filter)
    }

    pub fn set_sort(&mut self, sort: Sort) {
        self.sort = sort;
        self.apply_sort();
    }

    fn apply_sort(&mut self) {
        let show_hidden = self.show_hidden;
        let sort = self.sort;
        for tab in &mut self.tabs {
            let selected_name = tab.selected_entry().map(|entry| entry.name.clone());
            sort_entries(&mut tab.all_entries, sort);
            tab.rebuild_visible(selected_name.as_deref(), show_hidden);
        }
    }

    fn toggle_sort(&mut self, field: SortField) {
        if self.sort.field == field {
            self.sort.descending = !self.sort.descending;
        } else {
            self.sort.field = field;
            self.sort.descending = false;
        }
        self.apply_sort();
        self.set_sort_status();
        self.settings_dirty = true;
    }

    fn cycle_sort(&mut self) {
        self.sort.field = self.sort.field.next();
        self.sort.descending = false;
        self.apply_sort();
        self.set_sort_status();
        self.settings_dirty = true;
    }

    fn toggle_sort_direction(&mut self) {
        self.sort.descending = !self.sort.descending;
        self.apply_sort();
        self.set_sort_status();
        self.settings_dirty = true;
    }

    fn set_sort_status(&mut self) {
        let field = sort_field_label(self.sort.field);
        let direction = if self.sort.descending {
            "descending"
        } else {
            "ascending"
        };
        self.set_status(
            format!("Sorted by {} ({direction})", field.to_lowercase()),
            StatusKind::Info,
        );
    }

    fn toggle_multiselect_current(&mut self) {
        let Some(entry) = self.active().selected_entry().cloned() else {
            return;
        };
        let tab = self.active_mut();
        if !tab.selected_paths.remove(&entry.path) {
            tab.selected_paths.insert(entry.path.clone());
        }
        tab.selection_anchor = Some(entry.path);
        self.status = None;
    }

    fn select_all_visible(&mut self) {
        let paths: BTreeSet<PathBuf> = {
            let tab = self.active();
            tab.visible
                .iter()
                .filter_map(|&index| tab.all_entries.get(index))
                .map(|entry| entry.path.clone())
                .collect()
        };
        if paths.is_empty() {
            return;
        }
        let anchor = self
            .active()
            .selected_entry()
            .map(|entry| entry.path.clone());
        let tab = self.active_mut();
        tab.selected_paths = paths;
        tab.selection_anchor = anchor;
        self.status = None;
    }

    fn clear_multi_selection(&mut self) -> bool {
        let tab = self.active_mut();
        let had_any = !tab.selected_paths.is_empty();
        tab.selected_paths.clear();
        tab.selection_anchor = None;
        had_any
    }

    fn action_entries(&self) -> Vec<Entry> {
        let tab = self.active();
        if !tab.selected_paths.is_empty() {
            tab.all_entries
                .iter()
                .filter(|entry| tab.selected_paths.contains(&entry.path))
                .cloned()
                .collect()
        } else {
            tab.selected_entry().cloned().into_iter().collect()
        }
    }

    fn copy_selected_paths(&mut self) {
        let entries = self.action_entries();
        if entries.is_empty() {
            return;
        }
        let text = entries
            .iter()
            .map(|entry| entry.path.display().to_string())
            .collect::<Vec<_>>()
            .join("\n");
        match write_clipboard(&text) {
            Ok(()) => {
                let message = if entries.len() == 1 {
                    "Copied path to clipboard".to_string()
                } else {
                    format!("Copied {} paths to clipboard", entries.len())
                };
                self.set_status(message, StatusKind::Success);
            }
            Err(error) => {
                self.set_status(format!("Could not copy path: {error}"), StatusKind::Error)
            }
        }
    }

    // -----------------------------------------------------------------------
    // File clipboard: copy, cut, paste and duplicate
    // -----------------------------------------------------------------------

    fn copy_to_file_clipboard(&mut self) {
        self.set_file_clipboard(false);
    }

    fn cut_to_file_clipboard(&mut self) {
        self.set_file_clipboard(true);
    }

    fn set_file_clipboard(&mut self, cut: bool) {
        let paths: Vec<PathBuf> = self
            .action_entries()
            .into_iter()
            .map(|entry| entry.path)
            .collect();
        if paths.is_empty() {
            self.set_status("Nothing selected", StatusKind::Info);
            return;
        }
        let count = paths.len();
        let noun = if count == 1 { "item" } else { "items" };
        self.file_clipboard = Some(FileClipboard { paths, cut });
        let paste_key = self.primary_key(Action::PasteFiles);
        let message = if cut {
            format!("Cut {count} {noun} — {paste_key} to move")
        } else {
            format!("Copied {count} {noun} — {paste_key} to paste")
        };
        self.set_status(message, StatusKind::Success);
    }

    fn primary_key(&self, action: Action) -> String {
        self.keymap
            .primary_short(action)
            .unwrap_or_else(|| "—".to_string())
    }

    fn paste_clipboard(&mut self) {
        let Some(clipboard) = self.file_clipboard.clone() else {
            let copy_key = self.primary_key(Action::CopyFiles);
            let cut_key = self.primary_key(Action::CutFiles);
            self.set_status(
                format!("File clipboard is empty — {copy_key} copies, {cut_key} cuts"),
                StatusKind::Info,
            );
            return;
        };
        if clipboard.paths.is_empty() {
            self.file_clipboard = None;
            self.set_status("File clipboard is empty", StatusKind::Info);
            return;
        }

        let dest_dir = self.active().cwd.clone();
        let filter_empty = self.active().filter.is_empty();
        let previous_name = self
            .active()
            .selected_entry()
            .map(|entry| entry.name.clone());
        let mut done = 0usize;
        let mut renamed_count = 0usize;
        let mut skipped = 0usize;
        let mut errors: Vec<(PathBuf, String)> = Vec::new();
        let mut pasted_name: Option<String> = None;

        for source in &clipboard.paths {
            match paste_entry(source, &dest_dir, clipboard.cut) {
                Ok(PasteOutcome::Skipped) => skipped += 1,
                Ok(PasteOutcome::Done { dest, renamed }) => {
                    done += 1;
                    if renamed {
                        renamed_count += 1;
                    }
                    if filter_empty {
                        pasted_name = dest
                            .file_name()
                            .map(|name| name.to_string_lossy().into_owned());
                    }
                }
                Err(message) => errors.push((source.clone(), message)),
            }
        }

        if clipboard.cut {
            if errors.is_empty() {
                self.file_clipboard = None;
            } else {
                let remaining = errors
                    .iter()
                    .map(|(path, _)| path.clone())
                    .collect::<Vec<_>>();
                self.file_clipboard = Some(FileClipboard {
                    paths: remaining,
                    cut: true,
                });
            }
        }

        let select_name = pasted_name.as_deref().or(previous_name.as_deref());
        let reload = self.reload_active(select_name, false);
        self.mode = Mode::Normal;
        self.menu = None;
        self.status = None;

        if let Err(error) = reload {
            self.set_status(
                format!("Pasted items, but could not refresh: {error}"),
                StatusKind::Error,
            );
            return;
        }

        if done == 0 && errors.is_empty() {
            let message = if skipped > 0 {
                "Already in this folder"
            } else {
                "Nothing to paste"
            };
            self.set_status(message, StatusKind::Info);
        } else if errors.is_empty() {
            let verb = if clipboard.cut { "Moved" } else { "Pasted" };
            let noun = if done == 1 { "item" } else { "items" };
            let mut message = format!("{verb} {done} {noun}");
            if renamed_count > 0 {
                message.push_str(&format!(" ({renamed_count} renamed to avoid overwrite)"));
            }
            self.set_status(message, StatusKind::Success);
        } else if done == 0 {
            self.set_status(
                format!("Could not paste — {}", errors[0].1),
                StatusKind::Error,
            );
        } else {
            let verb = if clipboard.cut { "Moved" } else { "Pasted" };
            self.set_status(
                format!(
                    "{verb} {done} {}, {} failed — {}",
                    if done == 1 { "item" } else { "items" },
                    errors.len(),
                    errors[0].1
                ),
                StatusKind::Error,
            );
        }
    }

    fn duplicate_selected(&mut self) {
        let entries = self.action_entries();
        if entries.is_empty() {
            self.set_status("Nothing selected to duplicate", StatusKind::Info);
            return;
        }

        let dest_dir = self.active().cwd.clone();
        let filter_empty = self.active().filter.is_empty();
        let previous_name = self
            .active()
            .selected_entry()
            .map(|entry| entry.name.clone());
        let mut done = 0usize;
        let mut errors: Vec<String> = Vec::new();
        let mut last_dest: Option<PathBuf> = None;

        for entry in &entries {
            match duplicate_path(&entry.path, &dest_dir) {
                Ok(dest) => {
                    done += 1;
                    last_dest = Some(dest);
                }
                Err(error) => errors.push(format!("{}: {error}", entry.name)),
            }
        }

        let duplicate_name = if filter_empty {
            last_dest
                .as_ref()
                .and_then(|path| path.file_name())
                .map(|name| name.to_string_lossy().into_owned())
        } else {
            None
        };
        let select_name = duplicate_name.as_deref().or(previous_name.as_deref());
        let reload = self.reload_active(select_name, false);
        self.mode = Mode::Normal;
        self.menu = None;
        self.status = None;

        if let Err(error) = reload {
            self.set_status(
                format!("Duplicated items, but could not refresh: {error}"),
                StatusKind::Error,
            );
            return;
        }

        if errors.is_empty() {
            if done == 1 {
                let name = last_dest
                    .as_ref()
                    .and_then(|path| path.file_name())
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default();
                self.set_status(format!("Duplicated as “{name}”"), StatusKind::Success);
            } else {
                self.set_status(format!("Duplicated {done} items"), StatusKind::Success);
            }
        } else if done == 0 {
            self.set_status(
                format!("Could not duplicate — {}", errors[0]),
                StatusKind::Error,
            );
        } else {
            self.set_status(
                format!(
                    "Duplicated {done} {}, {} failed — {}",
                    if done == 1 { "item" } else { "items" },
                    errors.len(),
                    errors[0]
                ),
                StatusKind::Error,
            );
        }
    }

    // -----------------------------------------------------------------------
    // Location bar, rename, new folder and delete
    // -----------------------------------------------------------------------

    fn begin_location(&mut self) {
        self.input = display_path(&self.active().cwd, self.home.as_deref());
        self.dialog_error = None;
        self.status = None;
        self.menu = None;
        self.filter_backup.clear();
        self.mode = Mode::Location;
    }

    fn submit_location(&mut self) {
        let raw = self.input.trim().to_string();
        if raw.is_empty() {
            self.dialog_error = Some("Enter a folder path".to_string());
            return;
        }
        let Some(path) = self.resolve_path(&raw) else {
            self.dialog_error = Some("Home folder is not available".to_string());
            return;
        };

        let result = if path.is_file() {
            let parent = path
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("/"));
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned());
            self.navigate_to_select(parent, name.as_deref())
        } else {
            self.navigate_to(path)
        };

        if let Err(error) = result {
            let name = folder_label(
                &self
                    .resolve_path(&raw)
                    .unwrap_or_else(|| PathBuf::from(&raw)),
            );
            self.dialog_error = Some(format!("Cannot open {name}: {error}"));
        }
    }

    fn resolve_path(&self, raw: &str) -> Option<PathBuf> {
        if raw == "~" {
            return self.home.clone();
        }
        if let Some(rest) = raw.strip_prefix("~/") {
            return Some(self.home.as_ref()?.join(rest));
        }
        let path = PathBuf::from(raw);
        if path.is_absolute() {
            Some(path)
        } else {
            Some(self.active().cwd.join(path))
        }
    }

    fn begin_new_folder(&mut self) {
        self.begin_name_prompt(PromptKind::NewFolder);
    }

    fn begin_new_file(&mut self) {
        self.begin_name_prompt(PromptKind::NewFile);
    }

    fn begin_name_prompt(&mut self, kind: PromptKind) {
        self.input.clear();
        self.dialog_error = None;
        self.status = None;
        self.menu = None;
        self.pending_open_with = None;
        self.filter_backup.clear();
        self.mode = Mode::Prompt(kind);
    }

    fn begin_rename(&mut self) {
        let Some(entry) = self.active().selected_entry() else {
            self.set_status("Nothing selected to rename", StatusKind::Info);
            return;
        };
        self.input = entry.name.clone();
        self.dialog_error = None;
        self.status = None;
        self.menu = None;
        self.pending_open_with = None;
        self.filter_backup.clear();
        self.mode = Mode::Prompt(PromptKind::Rename);
    }

    fn begin_open_with(&mut self) {
        let Some(entry) = self.active().selected_entry() else {
            self.set_status("Nothing selected to open", StatusKind::Info);
            return;
        };
        self.pending_open_with = Some(entry.path.clone());
        self.input.clear();
        self.dialog_error = None;
        self.status = None;
        self.menu = None;
        self.filter_backup.clear();
        self.mode = Mode::Prompt(PromptKind::OpenWith);
    }

    fn submit_prompt(&mut self) {
        let kind = match self.mode {
            Mode::Prompt(kind) => kind,
            _ => return,
        };
        if kind == PromptKind::OpenWith {
            self.submit_open_with();
            return;
        }

        let name = self.input.trim().to_string();
        if let Err(message) = validate_name(&name) {
            self.dialog_error = Some(message);
            return;
        }

        match kind {
            PromptKind::NewFolder => {
                let target = self.active().cwd.join(&name);
                if path_exists(&target) {
                    self.dialog_error = Some(format!("An item named “{name}” already exists"));
                    return;
                }
                match fs::create_dir(&target) {
                    Ok(()) => {
                        self.input.clear();
                        self.dialog_error = None;
                        self.mode = Mode::Normal;
                        if let Err(error) = self.reload_active(Some(&name), true) {
                            self.set_status(
                                format!("Created folder, but could not refresh: {error}"),
                                StatusKind::Error,
                            );
                            return;
                        }
                        self.set_status(format!("Created folder “{name}”"), StatusKind::Success);
                    }
                    Err(error) => {
                        self.dialog_error = Some(format!("Cannot create folder: {error}"));
                    }
                }
            }
            PromptKind::NewFile => {
                let target = self.active().cwd.join(&name);
                if path_exists(&target) {
                    self.dialog_error = Some(format!("An item named “{name}” already exists"));
                    return;
                }
                match fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&target)
                {
                    Ok(_) => {
                        self.input.clear();
                        self.dialog_error = None;
                        self.mode = Mode::Normal;
                        if let Err(error) = self.reload_active(Some(&name), true) {
                            self.set_status(
                                format!("Created file, but could not refresh: {error}"),
                                StatusKind::Error,
                            );
                            return;
                        }
                        self.set_status(format!("Created file “{name}”"), StatusKind::Success);
                    }
                    Err(error) => {
                        self.dialog_error = Some(format!("Cannot create file: {error}"));
                    }
                }
            }
            PromptKind::Rename => {
                let Some(entry) = self.active().selected_entry().cloned() else {
                    self.cancel_modal();
                    return;
                };
                if name == entry.name {
                    self.cancel_modal();
                    return;
                }
                let parent = entry
                    .path
                    .parent()
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| self.active().cwd.clone());
                let target = parent.join(&name);
                if path_exists(&target) {
                    self.dialog_error = Some(format!("An item named “{name}” already exists"));
                    return;
                }
                match fs::rename(&entry.path, &target) {
                    Ok(()) => {
                        self.input.clear();
                        self.dialog_error = None;
                        self.mode = Mode::Normal;
                        if let Err(error) = self.reload_active(Some(&name), true) {
                            self.set_status(
                                format!("Renamed, but could not refresh: {error}"),
                                StatusKind::Error,
                            );
                            return;
                        }
                        self.set_status(format!("Renamed to “{name}”"), StatusKind::Success);
                    }
                    Err(error) => {
                        self.dialog_error = Some(format!("Cannot rename: {error}"));
                    }
                }
            }
            PromptKind::OpenWith => unreachable!("handled above"),
        }
    }

    fn submit_open_with(&mut self) {
        let args = parse_command(self.input.trim());
        let Some(program) = args.first().cloned() else {
            self.dialog_error = Some("Enter an application or command".to_string());
            return;
        };
        if program.is_empty() {
            self.dialog_error = Some("Enter an application or command".to_string());
            return;
        }
        let Some(target) = self.pending_open_with.clone() else {
            self.dialog_error = Some("Nothing selected to open".to_string());
            return;
        };
        match launch_with_command(&program, &args[1..], &target) {
            Ok(()) => {
                let label = item_label(&target);
                self.input.clear();
                self.dialog_error = None;
                self.pending_open_with = None;
                self.mode = Mode::Normal;
                self.set_status(format!("Opening {label} with {program}…"), StatusKind::Info);
            }
            Err(error) => {
                self.dialog_error = Some(format!("Cannot open with {program}: {error}"));
            }
        }
    }

    fn begin_delete(&mut self) {
        let targets: Vec<PathBuf> = self
            .action_entries()
            .iter()
            .map(|entry| entry.path.clone())
            .collect();
        if targets.is_empty() {
            return;
        }
        self.pending_delete = targets;
        self.dialog_error = None;
        self.status = None;
        self.menu = None;
        self.filter_backup.clear();
        self.mode = Mode::Confirm(ConfirmKind::Delete);
    }

    fn confirm_delete(&mut self) {
        let targets = std::mem::take(&mut self.pending_delete);
        if targets.is_empty() {
            self.mode = Mode::Normal;
            return;
        }
        let mut deleted = 0usize;
        let mut errors: Vec<(PathBuf, io::Error)> = Vec::new();
        for path in &targets {
            let result = match fs::symlink_metadata(path) {
                Ok(meta) if meta.is_dir() => fs::remove_dir_all(path),
                Ok(_) => fs::remove_file(path),
                Err(error) => Err(error),
            };
            match result {
                Ok(()) => deleted += 1,
                Err(error) => errors.push((path.clone(), error)),
            }
        }

        let selected_name = self
            .active()
            .selected_entry()
            .map(|entry| entry.name.clone());
        let reload_result = self.reload_active(selected_name.as_deref(), false);
        self.mode = Mode::Normal;
        self.input.clear();
        self.dialog_error = None;
        self.status = None;

        if let Err(error) = reload_result {
            self.set_status(
                format!("Deleted items, but could not refresh: {error}"),
                StatusKind::Error,
            );
            return;
        }

        if errors.is_empty() {
            let noun = if deleted == 1 { "item" } else { "items" };
            self.set_status(format!("Deleted {deleted} {noun}"), StatusKind::Success);
        } else {
            let (path, error) = &errors[0];
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string());
            self.set_status(
                format!("Could not delete {name}: {error}"),
                StatusKind::Error,
            );
        }
    }

    fn cancel_modal(&mut self) {
        self.mode = Mode::Normal;
        self.input.clear();
        self.dialog_error = None;
        self.pending_delete.clear();
        self.pending_open_with = None;
        self.status = None;
    }

    fn dialog_confirm(&mut self) {
        match self.mode {
            Mode::Prompt(_) => self.submit_prompt(),
            Mode::Confirm(_) => self.confirm_delete(),
            _ => {}
        }
    }

    // -----------------------------------------------------------------------
    // Context menu
    // -----------------------------------------------------------------------

    fn open_menu_for_selected(&mut self) {
        let target = self
            .active()
            .selected_entry()
            .map(|entry| entry.path.clone());
        let selected = self.active().selected;
        let mut anchor = (2u16, 3u16);
        if rect_contains(self.hits.list_area, anchor.0, anchor.1) {
            anchor = (self.hits.list_area.x + 2, self.hits.list_area.y + 1);
        }
        if let Some((rect, _)) = self.hits.rows.iter().find(|(_, index)| *index == selected) {
            anchor = (rect.x + 2, rect.y);
        }
        self.open_menu_at(anchor, target);
    }

    fn menu_hint(&self, action: Action) -> String {
        self.keymap.primary_short(action).unwrap_or_default()
    }

    fn sort_menu_item(
        &self,
        action: MenuAction,
        label: &'static str,
        field: SortField,
    ) -> MenuItem {
        let hint = if self.sort.field == field {
            if self.sort.descending { "↓" } else { "↑" }.to_string()
        } else {
            String::new()
        };
        MenuItem::action(action, label, hint)
    }

    fn open_menu_at(&mut self, anchor: (u16, u16), target: Option<PathBuf>) {
        let is_dir = target.as_ref().is_some_and(|path| path.is_dir());
        let mut items = Vec::new();
        if target.is_some() {
            items.push(MenuItem::action(
                MenuAction::Open,
                "Open",
                self.menu_hint(Action::Open),
            ));
            if is_dir {
                items.push(MenuItem::action(
                    MenuAction::OpenInTab,
                    "Open in new tab",
                    self.menu_hint(Action::OpenInNewTab),
                ));
                items.push(MenuItem::action(
                    MenuAction::OpenInKitty,
                    "Open in kitty",
                    self.menu_hint(Action::OpenInKitty),
                ));
            }
            items.push(MenuItem::action(
                MenuAction::OpenWith,
                if is_dir {
                    "Open folder with…"
                } else {
                    "Open file with…"
                },
                self.menu_hint(Action::OpenWith),
            ));
            items.push(MenuItem::action(
                MenuAction::Copy,
                "Copy",
                self.menu_hint(Action::CopyFiles),
            ));
            items.push(MenuItem::action(
                MenuAction::Cut,
                "Cut",
                self.menu_hint(Action::CutFiles),
            ));
            items.push(MenuItem::action(
                MenuAction::Duplicate,
                "Duplicate",
                self.menu_hint(Action::DuplicateFiles),
            ));
        }
        if target.is_none() {
            items.push(MenuItem::action(
                MenuAction::OpenInKitty,
                "Open folder in kitty",
                self.menu_hint(Action::OpenInKitty),
            ));
        }
        items.push(MenuItem::action(
            MenuAction::Paste,
            "Paste",
            self.menu_hint(Action::PasteFiles),
        ));
        if target.is_some() {
            items.push(MenuItem::action(
                MenuAction::Rename,
                "Rename…",
                self.menu_hint(Action::Rename),
            ));
            items.push(MenuItem::action(
                MenuAction::CopyPath,
                "Copy path",
                self.menu_hint(Action::CopyPath),
            ));
            items.push(MenuItem::action(
                MenuAction::Delete,
                "Delete…",
                self.menu_hint(Action::Delete),
            ));
            items.push(MenuItem::separator());
        }
        items.push(MenuItem::action(
            MenuAction::NewFolder,
            "New folder…",
            self.menu_hint(Action::NewFolder),
        ));
        items.push(MenuItem::action(
            MenuAction::NewFile,
            "New file…",
            self.menu_hint(Action::NewFile),
        ));
        items.push(MenuItem::action(
            MenuAction::Refresh,
            "Refresh",
            self.menu_hint(Action::Refresh),
        ));
        items.push(MenuItem::separator());
        items.push(self.sort_menu_item(MenuAction::SortByName, "Sort by name", SortField::Name));
        items.push(self.sort_menu_item(MenuAction::SortBySize, "Sort by size", SortField::Size));
        items.push(self.sort_menu_item(
            MenuAction::SortByModified,
            "Sort by date modified",
            SortField::Modified,
        ));
        items.push(self.sort_menu_item(
            MenuAction::SortByCreated,
            "Sort by date created",
            SortField::Created,
        ));
        items.push(self.sort_menu_item(
            MenuAction::SortByAccessed,
            "Sort by date accessed",
            SortField::Accessed,
        ));
        items.push(self.sort_menu_item(MenuAction::SortByType, "Sort by type", SortField::Type));
        items.push(MenuItem::action(
            MenuAction::SortReverse,
            "Reverse sort order",
            self.menu_hint(Action::SortReverse),
        ));
        items.push(MenuItem::separator());
        items.push(MenuItem::action(
            MenuAction::Settings,
            "Theme settings…",
            self.menu_hint(Action::ThemeSettings),
        ));
        items.push(MenuItem::action(
            MenuAction::KeySettings,
            "Keyboard shortcuts…",
            self.menu_hint(Action::KeySettings),
        ));

        self.menu = Some(MenuState {
            anchor,
            target,
            items,
            selected: 0,
        });
        self.mode = Mode::Menu;
        self.status = None;
    }

    fn menu_move(&mut self, delta: isize) {
        let Some(menu) = self.menu.as_mut() else {
            return;
        };
        let len = menu.items.len();
        if len == 0 {
            return;
        }
        let mut index = menu.selected as isize;
        for _ in 0..len {
            index = (index + delta).rem_euclid(len as isize);
            if menu.items[index as usize].action != MenuAction::Separator {
                menu.selected = index as usize;
                break;
            }
        }
    }

    fn menu_confirm(&mut self) {
        let Some(menu) = self.menu.as_ref() else {
            return;
        };
        let action = menu.items.get(menu.selected).map(|item| item.action);
        let target = menu.target.clone();
        if let Some(action) = action
            && action != MenuAction::Separator
        {
            self.execute_menu_action(action, target);
        }
    }

    fn close_menu(&mut self) {
        self.menu = None;
        self.mode = Mode::Normal;
    }

    fn ensure_selected_path(&mut self, path: Option<&Path>) {
        let Some(path) = path else {
            return;
        };
        let show_hidden = self.show_hidden;
        let tab = self.active_mut();
        if let Some(index) = tab
            .visible
            .iter()
            .position(|&entry_index| tab.all_entries[entry_index].path == path)
        {
            tab.selected = index;
            tab.refresh_preview(show_hidden);
        }
    }

    fn execute_menu_action(&mut self, action: MenuAction, target: Option<PathBuf>) {
        self.menu = None;
        self.mode = Mode::Normal;
        match action {
            MenuAction::Open => {
                if let Some(path) = target {
                    self.open_path(&path);
                }
            }
            MenuAction::OpenInTab => {
                if let Some(path) = target {
                    self.open_in_new_tab(path);
                }
            }
            MenuAction::OpenInKitty => {
                let folder = target.unwrap_or_else(|| self.cwd().to_path_buf());
                self.open_in_kitty(&folder);
            }
            MenuAction::OpenWith => {
                self.ensure_selected_path(target.as_deref());
                self.begin_open_with();
            }
            MenuAction::Copy => {
                self.ensure_selected_path(target.as_deref());
                self.copy_to_file_clipboard();
            }
            MenuAction::Cut => {
                self.ensure_selected_path(target.as_deref());
                self.cut_to_file_clipboard();
            }
            MenuAction::Paste => self.paste_clipboard(),
            MenuAction::Duplicate => {
                self.ensure_selected_path(target.as_deref());
                self.duplicate_selected();
            }
            MenuAction::Rename => {
                self.ensure_selected_path(target.as_deref());
                self.begin_rename();
            }
            MenuAction::CopyPath => {
                self.ensure_selected_path(target.as_deref());
                self.copy_selected_paths();
            }
            MenuAction::Delete => {
                self.ensure_selected_path(target.as_deref());
                self.begin_delete();
            }
            MenuAction::NewFolder => self.begin_new_folder(),
            MenuAction::NewFile => self.begin_new_file(),
            MenuAction::Refresh => self.refresh(),
            MenuAction::Settings => self.open_settings(),
            MenuAction::KeySettings => self.open_settings_keys(),
            MenuAction::SortByName => self.toggle_sort(SortField::Name),
            MenuAction::SortBySize => self.toggle_sort(SortField::Size),
            MenuAction::SortByModified => self.toggle_sort(SortField::Modified),
            MenuAction::SortByCreated => self.toggle_sort(SortField::Created),
            MenuAction::SortByAccessed => self.toggle_sort(SortField::Accessed),
            MenuAction::SortByType => self.toggle_sort(SortField::Type),
            MenuAction::SortReverse => self.toggle_sort_direction(),
            MenuAction::Separator => {}
        }
    }

    // -----------------------------------------------------------------------
    // Helpers
    // -----------------------------------------------------------------------

    fn move_selection(&mut self, delta: isize) {
        let show_hidden = self.show_hidden;
        let tab = self.active_mut();
        if tab.visible.is_empty() {
            return;
        }
        let last = tab.visible.len() - 1;
        let next = (tab.selected as isize + delta).clamp(0, last as isize) as usize;
        if next != tab.selected {
            tab.selected = next;
            tab.refresh_preview(show_hidden);
            self.status = None;
        }
    }

    fn jump_to(&mut self, index: usize) {
        let show_hidden = self.show_hidden;
        let tab = self.active_mut();
        if tab.visible.is_empty() {
            return;
        }
        let next = index.min(tab.visible.len() - 1);
        if next != tab.selected {
            tab.selected = next;
            tab.refresh_preview(show_hidden);
            self.status = None;
        }
    }

    fn jump_to_last(&mut self) {
        let last = self.active().visible.len().saturating_sub(1);
        self.jump_to(last);
    }

    fn page_step(&self) -> isize {
        self.active().viewport_rows.max(1) as isize
    }

    pub(crate) fn set_status(&mut self, text: impl Into<String>, kind: StatusKind) {
        self.status = Some(Status {
            text: text.into(),
            kind,
        });
    }
}

const ICON_HOME: &str = "\u{f015}";
const ICON_DESKTOP: &str = "\u{f108}";
const ICON_DOCUMENTS: &str = "\u{f02d}";
const ICON_DOWNLOADS: &str = "\u{f019}";
const ICON_PICTURES: &str = "\u{f03e}";
const ICON_ROOT: &str = "\u{f17c}";
#[cfg(target_os = "linux")]
const ICON_PARTITION: &str = "\u{f0a0}";

fn build_places(home: Option<&Path>) -> Vec<Place> {
    let mut places = Vec::new();
    if let Some(home) = home {
        places.push(place("Home", ICON_HOME, home.to_path_buf()));
        for (label, icon, dir) in [
            ("Desktop", ICON_DESKTOP, "Desktop"),
            ("Documents", ICON_DOCUMENTS, "Documents"),
            ("Downloads", ICON_DOWNLOADS, "Downloads"),
            ("Pictures", ICON_PICTURES, "Pictures"),
        ] {
            let path = home.join(dir);
            if path.is_dir() {
                places.push(place(label, icon, path));
            }
        }
    }
    places.push(place("Root", ICON_ROOT, PathBuf::from("/")));

    let partitions = mounted_partitions();
    if !partitions.is_empty() {
        places.push(Place {
            label: "Drives".to_string(),
            icon: "",
            path: PathBuf::new(),
            kind: PlaceKind::Heading,
        });
        places.extend(partitions);
    }
    places
}

fn place(label: &str, icon: &'static str, path: PathBuf) -> Place {
    Place {
        label: label.to_string(),
        icon,
        path,
        kind: PlaceKind::Location,
    }
}

#[cfg(target_os = "linux")]
fn mounted_partitions() -> Vec<Place> {
    fs::read_to_string("/proc/mounts")
        .map(|contents| parse_mounts(&contents))
        .unwrap_or_default()
}

#[cfg(not(target_os = "linux"))]
fn mounted_partitions() -> Vec<Place> {
    Vec::new()
}

#[cfg(target_os = "linux")]
fn parse_mounts(contents: &str) -> Vec<Place> {
    const MAX_PARTITIONS: usize = 8;
    let mut entries: Vec<(String, String, &str)> = Vec::new();

    for line in contents.lines() {
        let mut fields = line.split_whitespace();
        let (Some(device), Some(mount_point), Some(fstype)) =
            (fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        entries.push((
            decode_mount_field(device),
            decode_mount_field(mount_point),
            fstype,
        ));
    }

    let root_devices: HashSet<&str> = entries
        .iter()
        .filter(|(_, mount_point, _)| mount_point == "/")
        .map(|(device, _, _)| device.as_str())
        .collect();
    let mut seen_devices = HashSet::new();
    let mut seen_mounts = HashSet::new();
    let mut found: Vec<(String, PathBuf)> = Vec::new();

    for (device, mount_point, fstype) in &entries {
        if !device.starts_with("/dev/") || device.starts_with("/dev/loop") {
            continue;
        }
        if matches!(
            *fstype,
            "squashfs" | "tmpfs" | "devtmpfs" | "overlay" | "proc" | "sysfs" | "cgroup" | "cgroup2"
        ) {
            continue;
        }
        if mount_point == "/"
            || root_devices.contains(device.as_str())
            || mount_point.starts_with("/snap/")
            || mount_point.starts_with("/var/lib/")
            || mount_point.starts_with("/run/containers/")
        {
            continue;
        }
        let path = PathBuf::from(mount_point);
        if !seen_devices.insert(device.as_str()) || !seen_mounts.insert(path.clone()) {
            continue;
        }
        found.push((folder_label(&path), path));
    }

    found.sort_by(|a, b| {
        a.0.to_lowercase()
            .cmp(&b.0.to_lowercase())
            .then_with(|| a.1.cmp(&b.1))
    });
    found.truncate(MAX_PARTITIONS);
    found
        .into_iter()
        .map(|(label, path)| Place {
            label,
            icon: ICON_PARTITION,
            path,
            kind: PlaceKind::Partition,
        })
        .collect()
}

#[cfg(target_os = "linux")]
fn decode_mount_field(field: &str) -> String {
    let bytes = field.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'\\' && index + 3 < bytes.len() {
            let digits = &bytes[index + 1..index + 4];
            if digits.iter().all(|digit| (b'0'..=b'7').contains(digit)) {
                let value = (digits[0] - b'0') as u16 * 64
                    + (digits[1] - b'0') as u16 * 8
                    + (digits[2] - b'0') as u16;
                if value <= u8::MAX as u16 {
                    decoded.push(value as u8);
                    index += 4;
                    continue;
                }
            }
        }
        decoded.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

fn folder_label(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| path.display().to_string())
}

fn sort_field_label(field: SortField) -> &'static str {
    field.label()
}

fn validate_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("Name cannot be empty".to_string());
    }
    if name == "." || name == ".." {
        return Err("That name is reserved".to_string());
    }
    if name.contains('/') || name.contains('\0') {
        return Err("Name cannot contain “/”".to_string());
    }
    Ok(())
}

enum PasteOutcome {
    Done { dest: PathBuf, renamed: bool },
    Skipped,
}

#[derive(Debug, Clone, Copy)]
enum CollisionStyle {
    Copy,
    Move,
}

fn item_label(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

fn path_exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

fn same_directory(left: &Path, right: &Path) -> bool {
    match (fs::canonicalize(left), fs::canonicalize(right)) {
        (Ok(left), Ok(right)) => left == right,
        _ => left == right,
    }
}

fn path_is_within(source: &Path, dest_dir: &Path) -> bool {
    let source = fs::canonicalize(source).unwrap_or_else(|_| source.to_path_buf());
    let dest = fs::canonicalize(dest_dir).unwrap_or_else(|_| dest_dir.to_path_buf());
    dest.starts_with(source)
}

fn unique_destination(
    directory: &Path,
    name: &OsStr,
    is_dir: bool,
    style: CollisionStyle,
) -> PathBuf {
    let direct = directory.join(name);
    if !path_exists(&direct) {
        return direct;
    }

    let (stem, extension) = if is_dir {
        (name.to_os_string(), None)
    } else {
        let path = Path::new(name);
        match (path.file_stem(), path.extension()) {
            (Some(stem), Some(extension)) => (stem.to_os_string(), Some(extension.to_os_string())),
            _ => (name.to_os_string(), None),
        }
    };

    let mut index = 1usize;
    loop {
        let suffix = match style {
            CollisionStyle::Copy if index == 1 => " (copy)".to_string(),
            CollisionStyle::Copy => format!(" (copy {index})"),
            CollisionStyle::Move => format!(" ({})", index + 1),
        };
        let mut candidate_name: OsString = stem.clone();
        candidate_name.push(&suffix);
        if let Some(extension) = &extension {
            candidate_name.push(".");
            candidate_name.push(extension);
        }
        let candidate = directory.join(candidate_name);
        if !path_exists(&candidate) {
            return candidate;
        }
        index += 1;
    }
}

fn copy_path(source: &Path, target: &Path) -> io::Result<()> {
    let metadata = fs::symlink_metadata(source)?;
    if metadata.file_type().is_symlink() {
        return copy_symlink(source, target);
    }
    if metadata.is_dir() {
        fs::create_dir(target)?;
        let result = (|| -> io::Result<()> {
            for entry in fs::read_dir(source)? {
                let entry = entry?;
                copy_path(&entry.path(), &target.join(entry.file_name()))?;
            }
            Ok(())
        })();
        if let Err(error) = result {
            let _ = remove_path(target);
            return Err(error);
        }
        let _ = fs::set_permissions(target, metadata.permissions());
        return Ok(());
    }
    fs::copy(source, target).map(|_| ())
}

#[cfg(unix)]
fn copy_symlink(source: &Path, target: &Path) -> io::Result<()> {
    let link = fs::read_link(source)?;
    std::os::unix::fs::symlink(link, target)
}

#[cfg(windows)]
fn copy_symlink(source: &Path, target: &Path) -> io::Result<()> {
    let link = fs::read_link(source)?;
    let is_dir = fs::metadata(source).is_ok_and(|metadata| metadata.is_dir());
    if is_dir {
        std::os::windows::fs::symlink_dir(link, target)
    } else {
        std::os::windows::fs::symlink_file(link, target)
    }
}

#[cfg(not(any(unix, windows)))]
fn copy_symlink(_source: &Path, _target: &Path) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "copying symlinks is not supported on this platform",
    ))
}

fn remove_path(path: &Path) -> io::Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    if metadata.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

#[cfg(unix)]
fn is_cross_device(error: &io::Error) -> bool {
    error.raw_os_error() == Some(18)
}

#[cfg(windows)]
fn is_cross_device(error: &io::Error) -> bool {
    error.raw_os_error() == Some(17)
}

#[cfg(not(any(unix, windows)))]
fn is_cross_device(_error: &io::Error) -> bool {
    false
}

fn move_path(source: &Path, target: &Path) -> io::Result<()> {
    match fs::rename(source, target) {
        Ok(()) => Ok(()),
        Err(error) if is_cross_device(&error) => {
            copy_path(source, target)?;
            if let Err(error) = remove_path(source) {
                let _ = remove_path(target);
                return Err(error);
            }
            Ok(())
        }
        Err(error) => Err(error),
    }
}

fn duplicate_path(source: &Path, dest_dir: &Path) -> io::Result<PathBuf> {
    let metadata = fs::symlink_metadata(source)?;
    let name = source.file_name().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{} has no file name", source.display()),
        )
    })?;
    let target = unique_destination(dest_dir, name, metadata.is_dir(), CollisionStyle::Copy);
    if let Err(error) = copy_path(source, &target) {
        if path_exists(&target) {
            let _ = remove_path(&target);
        }
        return Err(error);
    }
    Ok(target)
}

fn paste_entry(source: &Path, dest_dir: &Path, cut: bool) -> Result<PasteOutcome, String> {
    let metadata =
        fs::symlink_metadata(source).map_err(|error| format!("{}: {error}", item_label(source)))?;
    let name = source
        .file_name()
        .ok_or_else(|| format!("{} has no file name", source.display()))?;
    let same_dir = source
        .parent()
        .is_some_and(|parent| same_directory(parent, dest_dir));
    if cut && same_dir {
        return Ok(PasteOutcome::Skipped);
    }
    if metadata.is_dir() && path_is_within(source, dest_dir) {
        return Err(format!(
            "cannot {} folder “{}” into itself",
            if cut { "move" } else { "copy" },
            name.to_string_lossy()
        ));
    }

    let style = if cut {
        CollisionStyle::Move
    } else {
        CollisionStyle::Copy
    };
    let raw_target = dest_dir.join(name);
    let target = unique_destination(dest_dir, name, metadata.is_dir(), style);
    let renamed = target != raw_target;
    let result = if cut {
        move_path(source, &target)
    } else {
        copy_path(source, &target)
    };
    match result {
        Ok(()) => Ok(PasteOutcome::Done {
            dest: target,
            renamed,
        }),
        Err(error) => {
            if path_exists(&target) {
                let _ = remove_path(&target);
            }
            Err(format!("{}: {error}", item_label(source)))
        }
    }
}

fn rect_contains(rect: Rect, column: u16, row: u16) -> bool {
    rect.width > 0
        && rect.height > 0
        && column >= rect.x
        && column < rect.right()
        && row >= rect.y
        && row < rect.bottom()
}

fn clipboard_commands() -> Vec<(&'static str, &'static [&'static str])> {
    const NONE: &[&str] = &[];
    const XCLIP: &[&str] = &["-selection", "clipboard"];
    const XSEL: &[&str] = &["--clipboard", "--input"];
    if cfg!(target_os = "macos") {
        vec![("pbcopy", NONE)]
    } else if env::var_os("WAYLAND_DISPLAY").is_some_and(|value| !value.is_empty()) {
        vec![("wl-copy", NONE), ("xclip", XCLIP), ("xsel", XSEL)]
    } else {
        vec![("xclip", XCLIP), ("xsel", XSEL), ("wl-copy", NONE)]
    }
}

fn write_clipboard(text: &str) -> io::Result<()> {
    for (command, args) in clipboard_commands() {
        let spawned = Command::new(command)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        if let Ok(mut child) = spawned {
            if let Some(mut stdin) = child.stdin.take() {
                let wrote = stdin.write_all(text.as_bytes());
                drop(stdin);
                if wrote.is_ok() {
                    let _ = std::thread::spawn(move || {
                        let _ = child.wait();
                    });
                    return Ok(());
                }
            }
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    let sequence = osc52_sequence(text);
    let mut stdout = io::stdout();
    stdout.write_all(sequence.as_bytes())?;
    stdout.flush()
}

fn osc52_sequence(text: &str) -> String {
    format!("\x1b]52;c;{}\x07", base64_encode(text.as_bytes()))
}

fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// Split an "open with" command into a program and arguments. Supports
/// single/double quotes and backslash escapes outside single quotes.
fn parse_command(input: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut has_token = false;

    for ch in input.chars() {
        if escaped {
            current.push(ch);
            has_token = true;
            escaped = false;
            continue;
        }
        if ch == '\\' && quote != Some('\'') {
            escaped = true;
            continue;
        }
        if let Some(delimiter) = quote {
            if ch == delimiter {
                quote = None;
            } else {
                current.push(ch);
                has_token = true;
            }
        } else if ch == '\'' || ch == '"' {
            quote = Some(ch);
            has_token = true;
        } else if ch.is_whitespace() {
            if has_token {
                args.push(std::mem::take(&mut current));
                has_token = false;
            }
        } else {
            current.push(ch);
            has_token = true;
        }
    }

    if escaped {
        current.push('\\');
        has_token = true;
    }
    if has_token {
        args.push(current);
    }
    args
}

fn launch_with_command(program: &str, args: &[String], path: &Path) -> io::Result<()> {
    let mut child = Command::new(program)
        .args(args)
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    // Reap the child in the background so GUI apps and test helpers do not
    // leave zombies behind.
    let _ = std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// Build the command that opens `folder` in a fresh kitty terminal window.
fn kitty_command(folder: &Path) -> Command {
    let mut command = Command::new("kitty");
    command.arg("--directory").arg(folder);
    command
}

fn launch_in_kitty(folder: &Path) -> io::Result<()> {
    let mut child = kitty_command(folder)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let _ = std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn open_with_system(path: &Path) -> io::Result<()> {
    Command::new("xdg-open")
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
}

#[cfg(target_os = "macos")]
fn open_with_system(path: &Path) -> io::Result<()> {
    Command::new("open")
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
}

#[cfg(target_os = "windows")]
fn open_with_system(path: &Path) -> io::Result<()> {
    Command::new("cmd")
        .args(["/C", "start", ""])
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;
    use crate::preview::PreviewBody;

    struct TestDir(PathBuf);

    impl TestDir {
        fn new() -> Self {
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = env::temp_dir().join(format!("fex-test-{}-{stamp}", std::process::id()));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn press(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn press_mod(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
        KeyEvent::new(code, modifiers)
    }

    fn type_text(app: &mut App, text: &str) {
        for ch in text.chars() {
            app.on_key(press(KeyCode::Char(ch)));
        }
    }

    fn fixture() -> TestDir {
        let dir = TestDir::new();
        fs::create_dir(dir.0.join("Alpha")).unwrap();
        fs::create_dir(dir.0.join("beta")).unwrap();
        fs::write(dir.0.join("note.txt"), "hello\nworld\n").unwrap();
        fs::write(dir.0.join("zeta.rs"), "fn main() {}\n").unwrap();
        fs::write(dir.0.join(".secret"), "hidden\n").unwrap();
        dir
    }

    fn visible_names(app: &App) -> Vec<String> {
        let tab = app.active();
        tab.visible
            .iter()
            .map(|&index| tab.all_entries[index].name.clone())
            .collect()
    }

    fn select_named(app: &mut App, name: &str) {
        let show_hidden = app.show_hidden;
        let tab = app.active_mut();
        let index = tab
            .visible
            .iter()
            .position(|&entry_index| tab.all_entries[entry_index].name == name)
            .unwrap_or_else(|| panic!("{name} should be visible"));
        tab.selected = index;
        tab.selected_paths.clear();
        tab.selection_anchor = None;
        tab.refresh_preview(show_hidden);
        app.status = None;
    }

    #[test]
    fn sorts_folders_first_and_hides_dotfiles() {
        let dir = fixture();
        let app = App::new(dir.0.clone()).unwrap();
        assert_eq!(
            visible_names(&app),
            ["Alpha", "beta", "note.txt", "zeta.rs"]
        );
    }

    #[test]
    fn hidden_toggle_and_filter_flow() {
        let dir = fixture();
        let mut app = App::new(dir.0.clone()).unwrap();

        app.on_key(press(KeyCode::Char('.')));
        assert!(app.show_hidden);
        assert!(visible_names(&app).contains(&".secret".to_string()));

        app.on_key(press(KeyCode::Char('/')));
        for ch in "zeta".chars() {
            app.on_key(press(KeyCode::Char(ch)));
        }
        assert_eq!(app.mode, Mode::Filter);
        assert_eq!(visible_names(&app), ["zeta.rs"]);

        app.on_key(press(KeyCode::Esc));
        assert_eq!(app.mode, Mode::Normal);
        assert_eq!(visible_names(&app).len(), 5);

        app.on_key(press(KeyCode::Char('/')));
        for ch in "note".chars() {
            app.on_key(press(KeyCode::Char(ch)));
        }
        app.on_key(press(KeyCode::Enter));
        assert_eq!(visible_names(&app), ["note.txt"]);
        assert_eq!(app.mode, Mode::Normal);

        app.on_key(press(KeyCode::Esc));
        assert!(app.active().filter.is_empty());
        assert_eq!(visible_names(&app).len(), 5);
    }

    #[test]
    fn entering_and_leaving_a_folder_selects_it_again() {
        let dir = fixture();
        let mut app = App::new(dir.0.clone()).unwrap();
        let root = app.cwd().to_path_buf();

        app.on_key(press(KeyCode::Enter));
        assert_eq!(app.cwd(), root.join("Alpha"));
        assert!(app.active().all_entries.is_empty());

        app.on_key(press(KeyCode::Backspace));
        assert_eq!(app.cwd(), root);
        assert_eq!(app.selected_entry().unwrap().name, "Alpha");
    }

    #[test]
    fn history_back_and_forward_work() {
        let dir = fixture();
        let mut app = App::new(dir.0.clone()).unwrap();
        let root = app.cwd().to_path_buf();

        app.on_key(press(KeyCode::Enter));
        assert_eq!(app.cwd(), root.join("Alpha"));

        app.on_key(press_mod(KeyCode::Left, KeyModifiers::ALT));
        assert_eq!(app.cwd(), root);
        assert_eq!(app.selected_entry().unwrap().name, "Alpha");
        assert!(app.active().forward.contains(&root.join("Alpha")));

        app.on_key(press_mod(KeyCode::Right, KeyModifiers::ALT));
        assert_eq!(app.cwd(), root.join("Alpha"));
        assert!(app.active().back.contains(&root));
    }

    #[test]
    fn sorting_cycles_and_reverses() {
        let dir = TestDir::new();
        fs::write(dir.0.join("a.txt"), "1").unwrap();
        fs::write(dir.0.join("b.txt"), "123456").unwrap();
        fs::write(dir.0.join("c.txt"), "123").unwrap();
        let mut app = App::new(dir.0.clone()).unwrap();

        app.on_key(press(KeyCode::Char('s')));
        assert_eq!(app.sort.field, SortField::Size);
        assert!(!app.sort.descending);
        assert_eq!(visible_names(&app), ["a.txt", "c.txt", "b.txt"]);

        app.on_key(press(KeyCode::Char('S')));
        assert!(app.sort.descending);
        assert_eq!(visible_names(&app), ["b.txt", "c.txt", "a.txt"]);

        app.toggle_sort(SortField::Name);
        assert_eq!(app.sort.field, SortField::Name);
        assert!(!app.sort.descending);
        assert_eq!(visible_names(&app), ["a.txt", "b.txt", "c.txt"]);
    }

    #[test]
    fn sorts_by_creation_access_and_type_fields() {
        assert_eq!(SortField::Name.next(), SortField::Size);
        assert_eq!(SortField::Size.next(), SortField::Modified);
        assert_eq!(SortField::Modified.next(), SortField::Created);
        assert_eq!(SortField::Created.next(), SortField::Accessed);
        assert_eq!(SortField::Accessed.next(), SortField::Type);
        assert_eq!(SortField::Type.next(), SortField::Name);
        for field in SortField::ALL {
            assert_eq!(SortField::from_id(field.id()), Some(*field));
        }
        assert_eq!(SortField::from_id("date"), Some(SortField::Modified));
        assert_eq!(SortField::from_id("extension"), Some(SortField::Type));

        let dir = TestDir::new();
        fs::write(dir.0.join("b.rs"), "1").unwrap();
        fs::write(dir.0.join("a.txt"), "12345").unwrap();
        fs::write(dir.0.join("c.txt"), "123").unwrap();
        fs::write(dir.0.join("z.zzz"), "12").unwrap();
        let mut app = App::new(dir.0.clone()).unwrap();

        app.toggle_sort(SortField::Type);
        assert_eq!(visible_names(&app), ["b.rs", "a.txt", "c.txt", "z.zzz"]);
        app.toggle_sort(SortField::Type);
        assert!(app.sort.descending);
        assert_eq!(visible_names(&app), ["z.zzz", "a.txt", "c.txt", "b.rs"]);

        app.on_key(press(KeyCode::Char('s')));
        assert_eq!(app.sort.field, SortField::Name);
        assert!(!app.sort.descending);
        for expected in [
            SortField::Size,
            SortField::Modified,
            SortField::Created,
            SortField::Accessed,
            SortField::Type,
            SortField::Name,
        ] {
            app.on_key(press(KeyCode::Char('s')));
            assert_eq!(app.sort.field, expected);
        }
        assert!(app.settings_dirty);
    }

    #[test]
    fn context_menu_offers_sort_fields_and_applies_them() {
        let dir = fixture();
        let mut app = App::new(dir.0.clone()).unwrap();
        app.on_key(press(KeyCode::Char('m')));
        let actions: Vec<MenuAction> = app
            .menu
            .as_ref()
            .unwrap()
            .items
            .iter()
            .map(|item| item.action)
            .collect();
        for action in [
            MenuAction::SortByName,
            MenuAction::SortBySize,
            MenuAction::SortByModified,
            MenuAction::SortByCreated,
            MenuAction::SortByAccessed,
            MenuAction::SortByType,
            MenuAction::SortReverse,
        ] {
            assert!(actions.contains(&action), "menu should offer {action:?}");
        }

        let index = actions
            .iter()
            .position(|action| *action == MenuAction::SortByModified)
            .unwrap();
        app.menu.as_mut().unwrap().selected = index;
        app.on_key(press(KeyCode::Enter));
        assert_eq!(app.sort.field, SortField::Modified);
        assert!(!app.sort.descending);
        assert!(app.settings_dirty);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn mount_table_lists_real_partitions_only() {
        let table = "\
/dev/nvme0n1p2 / ext4 rw,relatime 0 0
/dev/nvme0n1p2 /home ext4 rw 0 0
proc /proc proc rw 0 0
/dev/nvme0n1p1 /boot/efi vfat rw 0 0
/dev/loop0 /snap/core/1 squashfs ro 0 0
/dev/sda1 /run/media/user/My\\040Disk exfat rw 0 0
/dev/sda1 /var/lib/waydroid btrfs rw 0 0
tmpfs /tmp tmpfs rw 0 0
";
        let places = parse_mounts(table);
        assert_eq!(places.len(), 2);
        assert!(
            places
                .iter()
                .all(|place| place.kind == PlaceKind::Partition)
        );
        assert_eq!(places[0].label, "efi");
        assert_eq!(places[1].label, "My Disk");
        assert_eq!(places[1].path, PathBuf::from("/run/media/user/My Disk"));
    }

    #[test]
    fn multi_selection_toggles_selects_all_and_clears() {
        let dir = fixture();
        let mut app = App::new(dir.0.clone()).unwrap();

        app.on_key(press(KeyCode::Char(' ')));
        assert_eq!(app.active().selected_paths.len(), 1);
        assert!(app.active().selected_paths.contains(&dir.0.join("Alpha")));

        app.on_key(press(KeyCode::Char(' ')));
        assert!(app.active().selected_paths.is_empty());

        app.on_key(press_mod(KeyCode::Char('a'), KeyModifiers::CONTROL));
        assert_eq!(app.active().selected_paths.len(), 4);

        app.on_key(press(KeyCode::Esc));
        assert!(app.active().selected_paths.is_empty());
    }

    #[test]
    fn creates_renames_and_deletes_items() {
        let dir = fixture();
        let mut app = App::new(dir.0.clone()).unwrap();

        // New folder via the prompt dialog.
        app.on_key(press(KeyCode::F(7)));
        assert_eq!(app.mode, Mode::Prompt(PromptKind::NewFolder));
        type_text(&mut app, "Fresh");
        app.on_key(press(KeyCode::Enter));
        assert_eq!(app.mode, Mode::Normal);
        assert!(dir.0.join("Fresh").is_dir());
        assert_eq!(app.selected_entry().unwrap().name, "Fresh");

        // Rename it via F2.
        app.on_key(press(KeyCode::F(2)));
        assert_eq!(app.mode, Mode::Prompt(PromptKind::Rename));
        assert_eq!(app.input, "Fresh");
        app.on_key(press_mod(KeyCode::Char('u'), KeyModifiers::CONTROL));
        type_text(&mut app, "Renamed");
        app.on_key(press(KeyCode::Enter));
        assert_eq!(app.mode, Mode::Normal);
        assert!(!dir.0.join("Fresh").exists());
        assert!(dir.0.join("Renamed").is_dir());
        assert_eq!(app.selected_entry().unwrap().name, "Renamed");

        // Delete requires confirmation.
        app.on_key(press(KeyCode::Delete));
        assert_eq!(app.mode, Mode::Confirm(ConfirmKind::Delete));
        app.on_key(press(KeyCode::Enter));
        assert_eq!(app.mode, Mode::Normal);
        assert!(!dir.0.join("Renamed").exists());
    }

    #[test]
    fn copy_paste_copies_files_and_folders_recursively() {
        let dir = fixture();
        fs::create_dir_all(dir.0.join("Alpha/nested")).unwrap();
        fs::write(dir.0.join("Alpha/nested/deep.txt"), "deep\n").unwrap();
        let mut app = App::new(dir.0.clone()).unwrap();

        // Copy a file, paste it in a folder, then paste again without overwrite.
        select_named(&mut app, "note.txt");
        app.on_key(press(KeyCode::Char('y')));
        let clipboard = app.file_clipboard.as_ref().expect("file clipboard");
        assert!(!clipboard.cut);
        assert_eq!(clipboard.paths, vec![dir.0.join("note.txt")]);
        assert!(app.status.as_ref().unwrap().text.contains("Copied 1 item"));

        select_named(&mut app, "Alpha");
        app.on_key(press(KeyCode::Enter));
        app.on_key(press(KeyCode::Char('p')));
        assert_eq!(
            fs::read_to_string(dir.0.join("Alpha/note.txt")).unwrap(),
            "hello\nworld\n"
        );
        assert_eq!(app.selected_entry().unwrap().name, "note.txt");
        assert!(
            app.status
                .as_ref()
                .unwrap()
                .text
                .starts_with("Pasted 1 item")
        );

        app.on_key(press(KeyCode::Char('p')));
        assert!(dir.0.join("Alpha/note (copy).txt").is_file());
        assert_eq!(app.selected_entry().unwrap().name, "note (copy).txt");
        assert!(app.status.as_ref().unwrap().text.contains("renamed"));
        assert!(app.file_clipboard.is_some());

        // Copy a folder tree into another folder; nested files and dirs follow.
        app.on_key(press(KeyCode::Backspace));
        select_named(&mut app, "Alpha");
        app.on_key(press(KeyCode::Char('y')));
        select_named(&mut app, "beta");
        app.on_key(press(KeyCode::Enter));
        app.on_key(press(KeyCode::Char('p')));
        assert_eq!(
            fs::read_to_string(dir.0.join("beta/Alpha/nested/deep.txt")).unwrap(),
            "deep\n"
        );
        assert!(dir.0.join("beta/Alpha/note.txt").is_file());
    }

    #[test]
    fn cut_paste_moves_items_and_handles_collisions() {
        let dir = fixture();
        fs::write(dir.0.join("beta/note.txt"), "old beta\n").unwrap();
        let mut app = App::new(dir.0.clone()).unwrap();

        // Cut zeta.rs and paste it into Alpha: it disappears from the root.
        select_named(&mut app, "zeta.rs");
        app.on_key(press(KeyCode::Char('x')));
        assert!(app.file_clipboard.as_ref().unwrap().cut);
        assert!(app.status.as_ref().unwrap().text.contains("Cut 1 item"));

        select_named(&mut app, "Alpha");
        app.on_key(press(KeyCode::Enter));
        app.on_key(press(KeyCode::Char('p')));
        assert!(!dir.0.join("zeta.rs").exists());
        assert!(dir.0.join("Alpha/zeta.rs").is_file());
        assert!(app.file_clipboard.is_none());
        assert!(
            app.status
                .as_ref()
                .unwrap()
                .text
                .starts_with("Moved 1 item")
        );

        // Cutting and pasting in the same folder is a no-op that clears cut mode.
        select_named(&mut app, "zeta.rs");
        app.on_key(press(KeyCode::Char('x')));
        app.on_key(press(KeyCode::Char('p')));
        assert!(dir.0.join("Alpha/zeta.rs").is_file());
        assert!(app.file_clipboard.is_none());
        assert_eq!(app.status.as_ref().unwrap().text, "Already in this folder");

        // Moving into a folder that already has the name auto-renames (2).
        app.on_key(press(KeyCode::Backspace));
        select_named(&mut app, "note.txt");
        app.on_key(press(KeyCode::Char('x')));
        select_named(&mut app, "beta");
        app.on_key(press(KeyCode::Enter));
        app.on_key(press(KeyCode::Char('p')));
        assert!(!dir.0.join("note.txt").exists());
        assert_eq!(
            fs::read_to_string(dir.0.join("beta/note (2).txt")).unwrap(),
            "hello\nworld\n"
        );
        assert_eq!(
            fs::read_to_string(dir.0.join("beta/note.txt")).unwrap(),
            "old beta\n"
        );
        assert!(app.status.as_ref().unwrap().text.contains("renamed"));
    }

    #[test]
    fn duplicate_creates_unique_copy_and_ctrl_d_works() {
        let dir = fixture();
        let mut app = App::new(dir.0.clone()).unwrap();

        select_named(&mut app, "note.txt");
        app.on_key(press(KeyCode::Char('D')));
        assert_eq!(
            fs::read_to_string(dir.0.join("note (copy).txt")).unwrap(),
            "hello\nworld\n"
        );
        assert_eq!(app.selected_entry().unwrap().name, "note (copy).txt");

        select_named(&mut app, "note.txt");
        app.on_key(press_mod(KeyCode::Char('d'), KeyModifiers::CONTROL));
        assert!(dir.0.join("note (copy 2).txt").is_file());
        assert!(app.status.as_ref().unwrap().text.starts_with("Duplicated"));
    }

    #[test]
    fn cut_and_paste_rejects_moving_a_folder_into_itself() {
        let dir = fixture();
        fs::create_dir_all(dir.0.join("Alpha/sub")).unwrap();
        let mut app = App::new(dir.0.clone()).unwrap();

        select_named(&mut app, "Alpha");
        app.on_key(press(KeyCode::Char('x')));
        app.on_key(press(KeyCode::Enter));
        select_named(&mut app, "sub");
        app.on_key(press(KeyCode::Enter));
        app.on_key(press(KeyCode::Char('p')));
        assert!(dir.0.join("Alpha").is_dir());
        assert!(
            app.file_clipboard
                .as_ref()
                .is_some_and(|clipboard| clipboard.cut)
        );
        assert!(
            app.status
                .as_ref()
                .unwrap()
                .text
                .contains("cannot move folder")
        );
    }

    #[cfg(unix)]
    #[test]
    fn copy_paste_preserves_symlinks() {
        let dir = fixture();
        std::os::unix::fs::symlink("note.txt", dir.0.join("link")).unwrap();
        let mut app = App::new(dir.0.clone()).unwrap();

        select_named(&mut app, "link");
        app.on_key(press(KeyCode::Char('y')));
        select_named(&mut app, "Alpha");
        app.on_key(press(KeyCode::Enter));
        app.on_key(press(KeyCode::Char('p')));
        let dest = dir.0.join("Alpha/link");
        let metadata = fs::symlink_metadata(&dest).unwrap();
        assert!(metadata.file_type().is_symlink());
        assert_eq!(fs::read_link(&dest).unwrap(), PathBuf::from("note.txt"));
    }

    #[test]
    fn context_menu_offers_copy_cut_paste_and_duplicate() {
        let dir = fixture();
        let mut app = App::new(dir.0.clone()).unwrap();
        app.on_key(press(KeyCode::Char('m')));
        let actions: Vec<MenuAction> = app
            .menu
            .as_ref()
            .unwrap()
            .items
            .iter()
            .map(|item| item.action)
            .collect();
        for action in [
            MenuAction::Copy,
            MenuAction::Cut,
            MenuAction::Paste,
            MenuAction::Duplicate,
        ] {
            assert!(actions.contains(&action), "menu should offer {action:?}");
        }
    }

    #[test]
    fn global_search_finds_nested_entries_and_jumps_to_them() {
        let dir = fixture();
        fs::create_dir_all(dir.0.join("Alpha/deep")).unwrap();
        fs::write(dir.0.join("Alpha/deep/target-file.txt"), "found\n").unwrap();
        let mut app = App::new(dir.0.clone()).unwrap();

        app.on_key(press_mod(KeyCode::Char('f'), KeyModifiers::CONTROL));
        assert_eq!(app.mode, Mode::Search);
        type_text(&mut app, "target");
        assert_eq!(app.search_results.len(), 1);
        assert_eq!(app.search_results[0].relative, "Alpha/deep/target-file.txt");

        app.on_key(press(KeyCode::Down));
        app.on_key(press(KeyCode::Enter));
        assert_eq!(app.mode, Mode::Normal);
        assert!(app.search_query.is_empty());
        assert_eq!(app.cwd(), dir.0.join("Alpha/deep"));
        assert_eq!(app.selected_entry().unwrap().name, "target-file.txt");

        // Esc closes search without changing the folder.
        app.on_key(press_mod(KeyCode::Char('f'), KeyModifiers::CONTROL));
        type_text(&mut app, "nothing-matches-this");
        assert!(app.search_results.is_empty());
        let cwd = app.cwd().to_path_buf();
        app.on_key(press(KeyCode::Esc));
        assert_eq!(app.mode, Mode::Normal);
        assert_eq!(app.cwd(), cwd);
    }

    #[test]
    fn location_bar_navigates_and_reports_errors() {
        let dir = fixture();
        let mut app = App::new(dir.0.clone()).unwrap();

        app.on_key(press_mod(KeyCode::Char('l'), KeyModifiers::CONTROL));
        assert_eq!(app.mode, Mode::Location);
        app.on_key(press_mod(KeyCode::Char('u'), KeyModifiers::CONTROL));
        type_text(&mut app, "Alpha");
        app.on_key(press(KeyCode::Enter));
        assert_eq!(app.mode, Mode::Normal);
        assert_eq!(app.cwd(), dir.0.join("Alpha"));

        app.on_key(press_mod(KeyCode::Char('l'), KeyModifiers::CONTROL));
        app.on_key(press_mod(KeyCode::Char('u'), KeyModifiers::CONTROL));
        type_text(&mut app, "does-not-exist");
        app.on_key(press(KeyCode::Enter));
        assert_eq!(app.mode, Mode::Location);
        assert!(app.dialog_error.is_some());
        app.on_key(press(KeyCode::Esc));
        assert_eq!(app.mode, Mode::Normal);
    }

    #[test]
    fn tabs_can_be_opened_switched_and_closed() {
        let dir = fixture();
        let mut app = App::new(dir.0.clone()).unwrap();
        let root = app.cwd().to_path_buf();

        // Open a second tab in the same folder and navigate it into Alpha.
        app.on_key(press_mod(KeyCode::Char('t'), KeyModifiers::CONTROL));
        assert_eq!(app.tabs.len(), 2);
        assert_eq!(app.cwd(), root);
        app.on_key(press(KeyCode::Enter));
        assert_eq!(app.cwd(), root.join("Alpha"));

        app.on_key(press_mod(KeyCode::BackTab, KeyModifiers::CONTROL));
        assert_eq!(app.active_tab, 0);
        assert_eq!(app.cwd(), root);

        app.on_key(press_mod(KeyCode::Char('w'), KeyModifiers::CONTROL));
        assert_eq!(app.tabs.len(), 1);
        assert_eq!(app.active_tab, 0);

        app.on_key(press_mod(KeyCode::Char('w'), KeyModifiers::CONTROL));
        assert_eq!(app.tabs.len(), 1);
    }

    #[test]
    fn context_menu_actions_work_with_keyboard() {
        let dir = fixture();
        let mut app = App::new(dir.0.clone()).unwrap();

        app.on_key(press(KeyCode::Char('m')));
        assert_eq!(app.mode, Mode::Menu);
        assert!(app.menu.is_some());

        // First action is Open; Esc closes the menu.
        app.on_key(press(KeyCode::Esc));
        assert_eq!(app.mode, Mode::Normal);
        assert!(app.menu.is_none());
    }

    #[test]
    fn base64_encoding_matches_rfc4648_vectors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
        assert_eq!(osc52_sequence("hi"), "\x1b]52;c;aGk=\x07");
    }

    #[test]
    fn previews_decoded_images_and_reports_their_dimensions() {
        let dir = fixture();
        let path = dir.0.join("photo.png");
        image::RgbImage::from_pixel(4, 3, image::Rgb([220, 40, 20]))
            .save(&path)
            .unwrap();
        let app = App::new(path).unwrap();

        let preview = app.active().preview.as_ref().unwrap();
        assert_eq!(preview.subtitle, "PNG image");
        assert!(
            preview
                .facts
                .iter()
                .any(|(label, value)| *label == "Pixels" && value == "4 × 3")
        );
        match &preview.body {
            PreviewBody::Image(image) => {
                assert_eq!((image.width, image.height), (4, 3));
            }
            other => panic!("expected image preview, got {other:?}"),
        }
    }

    #[test]
    fn invalid_image_bytes_become_a_readable_preview_note() {
        let dir = fixture();
        let path = dir.0.join("broken.png");
        fs::write(&path, b"this is not a png").unwrap();
        let app = App::new(path).unwrap();

        let preview = app.active().preview.as_ref().unwrap();
        assert!(preview.facts.iter().all(|(label, _)| *label != "Pixels"));
        match &preview.body {
            PreviewBody::Note(note) => {
                assert!(
                    note.contains("Could not decode this image preview."),
                    "unexpected note: {note}"
                );
            }
            other => panic!("expected an image error note, got {other:?}"),
        }
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_with_image_extensions_get_image_previews() {
        use std::os::unix::fs::symlink;

        let dir = fixture();
        let target = dir.0.join("source.png");
        image::RgbImage::from_pixel(2, 2, image::Rgb([0, 120, 255]))
            .save(&target)
            .unwrap();
        let link = dir.0.join("avatar.png");
        symlink(&target, &link).unwrap();

        let app = App::new(link).unwrap();
        let preview = app.active().preview.as_ref().unwrap();
        assert_eq!(preview.subtitle, "Symbolic link · PNG");
        assert!(matches!(preview.body, PreviewBody::Image(_)));
    }

    #[test]
    fn opens_a_file_argument_and_previews_text() {
        let dir = fixture();
        let file = dir.0.join("note.txt");
        let app = App::new(file).unwrap();

        assert_eq!(app.cwd(), dir.0);
        assert_eq!(app.selected_entry().unwrap().name, "note.txt");

        match &app.active().preview.as_ref().unwrap().body {
            PreviewBody::Text { lines, truncated } => {
                assert_eq!(lines, &["hello", "world"]);
                assert!(!truncated);
            }
            other => panic!("expected text preview, got {other:?}"),
        }
    }

    #[test]
    fn page_and_boundary_navigation_are_clamped() {
        let dir = fixture();
        let mut app = App::new(dir.0.clone()).unwrap();

        app.on_key(press(KeyCode::PageDown));
        assert_eq!(app.active().selected, 3);
        app.on_key(press(KeyCode::PageDown));
        assert_eq!(app.active().selected, 3);
        app.on_key(press(KeyCode::Char('g')));
        assert_eq!(app.active().selected, 0);
        app.on_key(press(KeyCode::Char('k')));
        assert_eq!(app.active().selected, 0);
        app.on_key(press(KeyCode::Char('G')));
        assert_eq!(app.active().selected, 3);
    }

    #[test]
    fn creates_new_files_and_rejects_invalid_or_duplicate_names() {
        let dir = fixture();
        let mut app = App::new(dir.0.clone()).unwrap();

        app.on_key(press(KeyCode::Char('N')));
        assert_eq!(app.mode, Mode::Prompt(PromptKind::NewFile));
        type_text(&mut app, "fresh.txt");
        app.on_key(press(KeyCode::Enter));
        assert_eq!(app.mode, Mode::Normal);
        assert!(dir.0.join("fresh.txt").is_file());
        assert_eq!(fs::metadata(dir.0.join("fresh.txt")).unwrap().len(), 0);
        assert_eq!(app.selected_entry().unwrap().name, "fresh.txt");
        assert!(app.status.as_ref().unwrap().text.contains("Created file"));

        // Existing item: the prompt stays open with an inline error.
        app.on_key(press(KeyCode::Char('N')));
        type_text(&mut app, "fresh.txt");
        app.on_key(press(KeyCode::Enter));
        assert_eq!(app.mode, Mode::Prompt(PromptKind::NewFile));
        assert!(
            app.dialog_error
                .as_deref()
                .unwrap()
                .contains("already exists")
        );
        app.on_key(press(KeyCode::Esc));
        assert_eq!(app.mode, Mode::Normal);

        // Invalid names and empty input are rejected too.
        app.on_key(press(KeyCode::Char('N')));
        type_text(&mut app, "bad/name");
        app.on_key(press(KeyCode::Enter));
        assert_eq!(app.mode, Mode::Prompt(PromptKind::NewFile));
        assert!(
            app.dialog_error
                .as_deref()
                .unwrap()
                .contains("cannot contain")
        );
        app.on_key(press_mod(KeyCode::Char('u'), KeyModifiers::CONTROL));
        app.on_key(press(KeyCode::Enter));
        assert_eq!(app.mode, Mode::Prompt(PromptKind::NewFile));
        assert!(app.dialog_error.as_deref().unwrap().contains("empty"));
        app.on_key(press(KeyCode::Esc));
        assert!(!dir.0.join("bad").exists());
    }

    #[test]
    fn parses_open_with_commands_with_quotes_and_escapes() {
        assert_eq!(parse_command("  "), Vec::<String>::new());
        assert_eq!(parse_command("code --new-window"), ["code", "--new-window"]);
        assert_eq!(
            parse_command("\"visual studio code\" --wait 'my folder' plain\\ file"),
            ["visual studio code", "--wait", "my folder", "plain file"]
        );
        assert_eq!(parse_command("prog 'a\\b'"), ["prog", "a\\b"]);
        assert_eq!(parse_command("prog\\"), ["prog\\"]);
        assert_eq!(parse_command("\"\""), [""]);
    }

    #[test]
    fn open_with_prompt_requires_a_command_and_reports_spawn_errors() {
        let dir = fixture();
        let mut app = App::new(dir.0.clone()).unwrap();
        select_named(&mut app, "Alpha");

        app.on_key(press(KeyCode::Char('o')));
        assert_eq!(app.mode, Mode::Prompt(PromptKind::OpenWith));
        assert_eq!(
            app.pending_open_with.as_deref(),
            Some(dir.0.join("Alpha").as_path())
        );
        app.on_key(press(KeyCode::Enter));
        assert_eq!(app.mode, Mode::Prompt(PromptKind::OpenWith));
        assert!(
            app.dialog_error
                .as_deref()
                .unwrap()
                .contains("Enter an application")
        );

        type_text(&mut app, "fex-command-that-does-not-exist-xyz");
        app.on_key(press(KeyCode::Enter));
        assert_eq!(app.mode, Mode::Prompt(PromptKind::OpenWith));
        assert!(
            app.dialog_error
                .as_deref()
                .unwrap()
                .contains("Cannot open with")
        );

        #[cfg(unix)]
        {
            app.on_key(press_mod(KeyCode::Char('u'), KeyModifiers::CONTROL));
            type_text(&mut app, "/bin/true --ignored");
            app.on_key(press(KeyCode::Enter));
            assert_eq!(app.mode, Mode::Normal);
            assert!(app.pending_open_with.is_none());
            assert!(app.dialog_error.is_none());
            let status = &app.status.as_ref().unwrap().text;
            assert!(status.contains("Opening Alpha with /bin/true"), "{status}");
        }

        #[cfg(not(unix))]
        {
            app.on_key(press(KeyCode::Esc));
            assert_eq!(app.mode, Mode::Normal);
            assert!(app.pending_open_with.is_none());
        }
    }

    #[test]
    fn kitty_command_builds_directory_invocation() {
        let command = kitty_command(Path::new("/tmp/my folder"));
        assert_eq!(command.get_program(), OsStr::new("kitty"));
        let args: Vec<&OsStr> = command.get_args().collect();
        assert_eq!(
            args,
            [OsStr::new("--directory"), OsStr::new("/tmp/my folder")]
        );
    }

    #[test]
    fn open_in_kitty_targets_selected_folder_and_falls_back_to_current() {
        let dir = fixture();
        let mut app = App::new(dir.0.clone()).unwrap();
        // The first selection in the fixture is the Alpha folder.
        assert_eq!(app.kitty_target(), dir.0.join("Alpha"));

        // A selected file falls back to the current folder.
        select_named(&mut app, "note.txt");
        assert_eq!(app.kitty_target(), dir.0);

        // Entering an empty folder falls back to that folder.
        select_named(&mut app, "Alpha");
        app.on_key(press(KeyCode::Enter));
        assert_eq!(app.cwd(), dir.0.join("Alpha"));
        assert_eq!(app.kitty_target(), dir.0.join("Alpha"));
    }

    #[test]
    fn open_in_kitty_reports_missing_folder_without_spawning() {
        let dir = fixture();
        let mut app = App::new(dir.0.clone()).unwrap();
        fs::remove_dir_all(dir.0.join("Alpha")).unwrap();

        app.on_key(press(KeyCode::Char('K')));
        assert_eq!(app.mode, Mode::Normal);
        let status = app.status.as_ref().expect("kitty error status");
        assert_eq!(status.kind, StatusKind::Error);
        assert!(
            status.text.contains("Cannot open Alpha in kitty"),
            "{}",
            status.text
        );
        assert!(status.text.contains("no longer exists"), "{}", status.text);
    }

    #[test]
    fn context_menu_open_in_kitty_targets_folder_and_empty_background() {
        let dir = fixture();
        let mut app = App::new(dir.0.clone()).unwrap();

        // Folder target: label, hint and action wiring.
        app.on_key(press(KeyCode::Char('m')));
        let menu = app.menu.as_ref().unwrap();
        let item = menu
            .items
            .iter()
            .find(|item| item.action == MenuAction::OpenInKitty)
            .expect("folder kitty menu item");
        assert_eq!(item.label, "Open in kitty");
        assert_eq!(item.hint, "K");

        // Executing it after the folder disappears reports the inline error
        // instead of trying to spawn kitty.
        fs::remove_dir_all(dir.0.join("Alpha")).unwrap();
        let index = menu
            .items
            .iter()
            .position(|item| item.action == MenuAction::OpenInKitty)
            .unwrap();
        app.menu.as_mut().unwrap().selected = index;
        app.on_key(press(KeyCode::Enter));
        assert_eq!(app.mode, Mode::Normal);
        let status = app.status.as_ref().unwrap();
        assert_eq!(status.kind, StatusKind::Error);
        assert!(status.text.contains("Cannot open Alpha in kitty"));

        // File target has no folder-specific kitty entry.
        select_named(&mut app, "note.txt");
        app.on_key(press(KeyCode::Char('m')));
        assert!(
            !app.menu
                .as_ref()
                .unwrap()
                .items
                .iter()
                .any(|item| item.action == MenuAction::OpenInKitty)
        );
        app.on_key(press(KeyCode::Esc));

        // Background/empty menu opens the current folder.
        let empty = TestDir::new();
        fs::create_dir(empty.0.join("Sub")).unwrap();
        let mut empty_app = App::new(empty.0.clone()).unwrap();
        empty_app.on_key(press(KeyCode::Enter));
        assert_eq!(empty_app.cwd(), empty.0.join("Sub"));
        empty_app.on_key(press(KeyCode::Char('m')));
        let item = empty_app
            .menu
            .as_ref()
            .unwrap()
            .items
            .iter()
            .find(|item| item.action == MenuAction::OpenInKitty)
            .expect("background kitty menu item");
        assert_eq!(item.label, "Open folder in kitty");
        assert_eq!(item.hint, "K");
    }

    #[test]
    fn theme_settings_preview_apply_and_cancel() {
        let dir = fixture();
        let mut app = App::new(dir.0.clone()).unwrap();
        assert_eq!(app.theme, Theme::TokyoNight);
        assert!(!app.settings_dirty);

        app.on_key(press(KeyCode::Char('t')));
        assert_eq!(app.mode, Mode::Settings);
        assert_eq!(app.settings_selected, 0);
        app.on_key(press(KeyCode::Down));
        assert_eq!(app.theme, Theme::Dracula);
        assert_eq!(app.settings_selected, 1);
        assert!(!app.settings_dirty);
        app.on_key(press(KeyCode::Esc));
        assert_eq!(app.mode, Mode::Normal);
        assert_eq!(app.theme, Theme::TokyoNight);

        app.on_key(press(KeyCode::Char('t')));
        app.on_key(press(KeyCode::Down));
        app.on_key(press(KeyCode::Down));
        app.on_key(press(KeyCode::Char('4')));
        assert_eq!(app.theme, Theme::ALL[3]);
        app.on_key(press(KeyCode::Enter));
        assert_eq!(app.mode, Mode::Normal);
        assert_eq!(app.theme, Theme::Nord);
        assert!(app.settings_dirty);
        assert!(app.status.as_ref().unwrap().text.contains("Nord"));

        // Reopening starts at the saved theme; cancelling restores it.
        app.on_key(press(KeyCode::Char('t')));
        assert_eq!(app.settings_selected, Theme::Nord.index());
        app.on_key(press(KeyCode::End));
        assert_eq!(app.theme, Theme::SolarizedLight);
        app.on_key(press(KeyCode::Esc));
        assert_eq!(app.theme, Theme::Nord);
    }

    #[test]
    fn context_menu_offers_open_with_new_file_and_theme_settings() {
        let dir = fixture();
        let mut app = App::new(dir.0.clone()).unwrap();
        select_named(&mut app, "Alpha");
        app.on_key(press(KeyCode::Char('m')));
        let menu = app.menu.as_ref().unwrap();
        let labels: Vec<&str> = menu.items.iter().map(|item| item.label).collect();
        assert!(labels.contains(&"Open folder with…"));
        assert!(labels.contains(&"Open in kitty"));
        assert!(labels.contains(&"New file…"));
        assert!(labels.contains(&"Theme settings…"));
        let actions: Vec<MenuAction> = menu.items.iter().map(|item| item.action).collect();
        for action in [
            MenuAction::OpenInKitty,
            MenuAction::OpenWith,
            MenuAction::NewFile,
            MenuAction::Settings,
        ] {
            assert!(actions.contains(&action));
        }

        let index = menu
            .items
            .iter()
            .position(|item| item.action == MenuAction::OpenWith)
            .unwrap();
        app.menu.as_mut().unwrap().selected = index;
        app.on_key(press(KeyCode::Enter));
        assert_eq!(app.mode, Mode::Prompt(PromptKind::OpenWith));
        assert_eq!(app.pending_open_with, Some(dir.0.join("Alpha")));
        app.on_key(press(KeyCode::Esc));

        app.on_key(press(KeyCode::Char('m')));
        let index = app
            .menu
            .as_ref()
            .unwrap()
            .items
            .iter()
            .position(|item| item.action == MenuAction::NewFile)
            .unwrap();
        app.menu.as_mut().unwrap().selected = index;
        app.on_key(press(KeyCode::Enter));
        assert_eq!(app.mode, Mode::Prompt(PromptKind::NewFile));
        app.on_key(press(KeyCode::Esc));

        app.on_key(press(KeyCode::Char('m')));
        let index = app
            .menu
            .as_ref()
            .unwrap()
            .items
            .iter()
            .position(|item| item.action == MenuAction::Settings)
            .unwrap();
        app.menu.as_mut().unwrap().selected = index;
        app.on_key(press(KeyCode::Enter));
        assert_eq!(app.mode, Mode::Settings);
    }

    #[test]
    fn keyboard_shortcuts_are_rebindable_from_settings_and_quit_is_global() {
        let dir = fixture();
        let mut app = App::new(dir.0.clone()).unwrap();

        // Ctrl+K opens the shortcut editor directly on the Keys section.
        app.on_key(press_mod(KeyCode::Char('k'), KeyModifiers::CONTROL));
        assert_eq!(app.mode, Mode::Settings);
        assert_eq!(app.settings_section, SettingsSection::Keys);
        assert!(!app.keys_capturing);

        let help_index = Action::ALL
            .iter()
            .position(|action| *action == Action::Help)
            .unwrap();
        app.on_key(press(KeyCode::Home));
        for _ in 0..help_index {
            app.on_key(press(KeyCode::Down));
        }
        assert_eq!(app.settings_key_selected, help_index);
        app.on_key(press(KeyCode::Enter));
        assert!(app.keys_capturing);
        app.on_key(press_mod(KeyCode::Char('h'), KeyModifiers::CONTROL));
        assert!(!app.keys_capturing);
        assert_eq!(
            app.keymap.chords(Action::Help),
            &[KeyChord::ctrl(KeyCode::Char('h'))]
        );
        assert!(app.settings_dirty);

        // Tab / BackTab switch sections without closing the overlay.
        app.on_key(press(KeyCode::Tab));
        assert_eq!(app.settings_section, SettingsSection::Themes);
        assert_eq!(app.mode, Mode::Settings);
        app.on_key(press(KeyCode::BackTab));
        assert_eq!(app.settings_section, SettingsSection::Keys);

        // Cancelling the theme preview keeps the keymap change.
        app.on_key(press(KeyCode::Esc));
        assert_eq!(app.mode, Mode::Normal);
        assert_eq!(app.theme, Theme::TokyoNight);
        app.on_key(press(KeyCode::Char('?')));
        assert_eq!(app.mode, Mode::Normal);
        app.on_key(press_mod(KeyCode::Char('h'), KeyModifiers::CONTROL));
        assert_eq!(app.mode, Mode::Help);
        app.on_key(press(KeyCode::Esc));
        assert_eq!(app.mode, Mode::Normal);

        // Rebind Quit to Ctrl+Q, taking over the default from Ctrl+C.
        app.on_key(press_mod(KeyCode::Char('k'), KeyModifiers::CONTROL));
        app.on_key(press(KeyCode::Home));
        assert_eq!(app.settings_key_selected, 0);
        assert_eq!(Action::ALL[0], Action::Quit);
        app.on_key(press(KeyCode::Enter));
        app.on_key(press_mod(KeyCode::Char('q'), KeyModifiers::CONTROL));
        assert_eq!(
            app.keymap.chords(Action::Quit),
            &[KeyChord::ctrl(KeyCode::Char('q'))]
        );
        app.on_key(press(KeyCode::Esc));

        app.should_quit = false;
        app.on_key(press(KeyCode::Char('q')));
        assert!(!app.should_quit, "old plain q binding should be gone");
        app.on_key(press_mod(KeyCode::Char('q'), KeyModifiers::CONTROL));
        assert!(app.should_quit);

        // Ctrl-modified Quit bindings also work from modal modes.
        app.should_quit = false;
        app.on_key(press(KeyCode::Char('/')));
        assert_eq!(app.mode, Mode::Filter);
        app.on_key(press_mod(KeyCode::Char('q'), KeyModifiers::CONTROL));
        assert!(app.should_quit);
    }

    #[test]
    fn key_settings_capture_notices_reset_and_conflicts() {
        let dir = fixture();
        let mut app = App::new(dir.0.clone()).unwrap();
        app.on_key(press_mod(KeyCode::Char('k'), KeyModifiers::CONTROL));
        app.on_key(press(KeyCode::Home));
        assert_eq!(app.settings_key_selected, 0);

        // Esc during capture only cancels the capture, keeping Settings open.
        app.on_key(press(KeyCode::Enter));
        assert!(app.keys_capturing);
        app.on_key(press(KeyCode::Esc));
        assert!(!app.keys_capturing);
        assert_eq!(app.mode, Mode::Settings);
        assert!(
            app.key_notice
                .as_deref()
                .unwrap()
                .contains("Rebind cancelled")
        );

        // Binding an already-owned key reports the owner and avoids duplicates.
        app.on_key(press(KeyCode::Enter));
        app.on_key(press(KeyCode::Char('q')));
        assert!(!app.keys_capturing);
        assert!(
            app.keymap
                .chords(Action::Quit)
                .contains(&KeyChord::plain(KeyCode::Char('q')))
        );
        assert!(app.key_notice.as_deref().unwrap().contains("already uses"));

        // Rebinding Quit to 'x' takes it from Cut; Cut keeps Ctrl+X.
        app.on_key(press(KeyCode::Enter));
        app.on_key(press(KeyCode::Char('x')));
        assert_eq!(
            app.keymap.chords(Action::Quit),
            &[KeyChord::plain(KeyCode::Char('x'))]
        );
        assert_eq!(
            app.keymap.chords(Action::CutFiles),
            &[KeyChord::ctrl(KeyCode::Char('x'))]
        );
        assert!(app.key_notice.as_deref().unwrap().contains("Cut items"));

        // Del resets only the selected action (Quit returns to q + Ctrl+C).
        app.on_key(press(KeyCode::Delete));
        assert_eq!(
            app.keymap.chords(Action::Quit),
            Action::Quit.default_chords()
        );
        assert!(
            app.key_notice
                .as_deref()
                .unwrap()
                .contains("Quit reset to defaults")
        );

        // R resets the whole keymap, including Cut's lost plain 'x'.
        app.on_key(press(KeyCode::Char('R')));
        assert_eq!(app.keymap, Keymap::default());
        assert!(
            app.key_notice
                .as_deref()
                .unwrap()
                .contains("All shortcuts reset to defaults")
        );
    }
}
