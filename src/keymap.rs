use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// Every command reachable from the main file view. Each one can be rebound
/// from the Settings overlay and persisted in `settings.conf`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Quit,
    Help,
    Filter,
    GlobalSearch,
    ToggleHidden,
    Refresh,
    MoveDown,
    MoveUp,
    JumpTop,
    JumpBottom,
    PageDown,
    PageUp,
    Open,
    Parent,
    Back,
    Forward,
    HomeFolder,
    Location,
    ToggleSelect,
    SelectAll,
    ActionsMenu,
    CopyPath,
    CopyFiles,
    CutFiles,
    PasteFiles,
    DuplicateFiles,
    NewFolder,
    NewFile,
    Rename,
    Delete,
    OpenWith,
    OpenInKitty,
    ThemeSettings,
    KeySettings,
    SortCycle,
    SortReverse,
    NewTab,
    CloseTab,
    NextTab,
    PrevTab,
    OpenInNewTab,
    SwitchTab(usize),
    Clear,
}

impl Action {
    /// Stable display order for the shortcut editor, help overlay and config.
    pub const ALL: &'static [Action] = &[
        Action::Quit,
        Action::Help,
        Action::Filter,
        Action::GlobalSearch,
        Action::ToggleHidden,
        Action::Refresh,
        Action::MoveDown,
        Action::MoveUp,
        Action::JumpTop,
        Action::JumpBottom,
        Action::PageDown,
        Action::PageUp,
        Action::Open,
        Action::Parent,
        Action::Back,
        Action::Forward,
        Action::HomeFolder,
        Action::Location,
        Action::ToggleSelect,
        Action::SelectAll,
        Action::ActionsMenu,
        Action::CopyPath,
        Action::CopyFiles,
        Action::CutFiles,
        Action::PasteFiles,
        Action::DuplicateFiles,
        Action::NewFolder,
        Action::NewFile,
        Action::Rename,
        Action::Delete,
        Action::OpenWith,
        Action::OpenInKitty,
        Action::ThemeSettings,
        Action::KeySettings,
        Action::SortCycle,
        Action::SortReverse,
        Action::NewTab,
        Action::CloseTab,
        Action::NextTab,
        Action::PrevTab,
        Action::OpenInNewTab,
        Action::SwitchTab(1),
        Action::SwitchTab(2),
        Action::SwitchTab(3),
        Action::SwitchTab(4),
        Action::SwitchTab(5),
        Action::SwitchTab(6),
        Action::SwitchTab(7),
        Action::SwitchTab(8),
        Action::SwitchTab(9),
        Action::Clear,
    ];

    /// Stable identifier used in `key.<id>=...` config lines.
    pub fn id(self) -> String {
        match self {
            Action::Quit => "quit".into(),
            Action::Help => "help".into(),
            Action::Filter => "filter".into(),
            Action::GlobalSearch => "search".into(),
            Action::ToggleHidden => "hidden".into(),
            Action::Refresh => "refresh".into(),
            Action::MoveDown => "down".into(),
            Action::MoveUp => "up".into(),
            Action::JumpTop => "top".into(),
            Action::JumpBottom => "bottom".into(),
            Action::PageDown => "page-down".into(),
            Action::PageUp => "page-up".into(),
            Action::Open => "open".into(),
            Action::Parent => "parent".into(),
            Action::Back => "back".into(),
            Action::Forward => "forward".into(),
            Action::HomeFolder => "home-folder".into(),
            Action::Location => "location".into(),
            Action::ToggleSelect => "select".into(),
            Action::SelectAll => "select-all".into(),
            Action::ActionsMenu => "menu".into(),
            Action::CopyPath => "copy-path".into(),
            Action::CopyFiles => "copy".into(),
            Action::CutFiles => "cut".into(),
            Action::PasteFiles => "paste".into(),
            Action::DuplicateFiles => "duplicate".into(),
            Action::NewFolder => "new-folder".into(),
            Action::NewFile => "new-file".into(),
            Action::Rename => "rename".into(),
            Action::Delete => "delete".into(),
            Action::OpenWith => "open-with".into(),
            Action::OpenInKitty => "open-in-kitty".into(),
            Action::ThemeSettings => "theme-settings".into(),
            Action::KeySettings => "key-settings".into(),
            Action::SortCycle => "sort-cycle".into(),
            Action::SortReverse => "sort-reverse".into(),
            Action::NewTab => "new-tab".into(),
            Action::CloseTab => "close-tab".into(),
            Action::NextTab => "next-tab".into(),
            Action::PrevTab => "prev-tab".into(),
            Action::OpenInNewTab => "open-in-new-tab".into(),
            Action::SwitchTab(number) => format!("tab-{number}"),
            Action::Clear => "clear".into(),
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        let id = id.trim().to_ascii_lowercase();
        if let Some(rest) = id.strip_prefix("tab-")
            && let Ok(number) = rest.parse::<usize>()
            && (1..=9).contains(&number)
        {
            return Some(Action::SwitchTab(number));
        }
        Some(match id.as_str() {
            "quit" => Action::Quit,
            "help" => Action::Help,
            "filter" => Action::Filter,
            "search" => Action::GlobalSearch,
            "hidden" => Action::ToggleHidden,
            "refresh" => Action::Refresh,
            "down" => Action::MoveDown,
            "up" => Action::MoveUp,
            "top" => Action::JumpTop,
            "bottom" => Action::JumpBottom,
            "page-down" => Action::PageDown,
            "page-up" => Action::PageUp,
            "open" => Action::Open,
            "parent" => Action::Parent,
            "back" => Action::Back,
            "forward" => Action::Forward,
            "home-folder" => Action::HomeFolder,
            "location" => Action::Location,
            "select" => Action::ToggleSelect,
            "select-all" => Action::SelectAll,
            "menu" => Action::ActionsMenu,
            "copy-path" => Action::CopyPath,
            "copy" => Action::CopyFiles,
            "cut" => Action::CutFiles,
            "paste" => Action::PasteFiles,
            "duplicate" => Action::DuplicateFiles,
            "new-folder" => Action::NewFolder,
            "new-file" => Action::NewFile,
            "rename" => Action::Rename,
            "delete" => Action::Delete,
            "open-with" => Action::OpenWith,
            "open-in-kitty" => Action::OpenInKitty,
            "theme-settings" => Action::ThemeSettings,
            "key-settings" => Action::KeySettings,
            "sort-cycle" => Action::SortCycle,
            "sort-reverse" => Action::SortReverse,
            "new-tab" => Action::NewTab,
            "close-tab" => Action::CloseTab,
            "next-tab" => Action::NextTab,
            "prev-tab" => Action::PrevTab,
            "open-in-new-tab" => Action::OpenInNewTab,
            "clear" => Action::Clear,
            _ => return None,
        })
    }

    pub fn label(self) -> String {
        match self {
            Action::Quit => "Quit".into(),
            Action::Help => "Show help".into(),
            Action::Filter => "Filter folder".into(),
            Action::GlobalSearch => "Global search".into(),
            Action::ToggleHidden => "Toggle hidden files".into(),
            Action::Refresh => "Refresh folder".into(),
            Action::MoveDown => "Move selection down".into(),
            Action::MoveUp => "Move selection up".into(),
            Action::JumpTop => "Jump to first item".into(),
            Action::JumpBottom => "Jump to last item".into(),
            Action::PageDown => "Move one page down".into(),
            Action::PageUp => "Move one page up".into(),
            Action::Open => "Open item".into(),
            Action::Parent => "Go to parent folder".into(),
            Action::Back => "Back in history".into(),
            Action::Forward => "Forward in history".into(),
            Action::HomeFolder => "Go to home folder".into(),
            Action::Location => "Edit location".into(),
            Action::ToggleSelect => "Toggle selection".into(),
            Action::SelectAll => "Select all".into(),
            Action::ActionsMenu => "Actions menu".into(),
            Action::CopyPath => "Copy path".into(),
            Action::CopyFiles => "Copy items".into(),
            Action::CutFiles => "Cut items".into(),
            Action::PasteFiles => "Paste items".into(),
            Action::DuplicateFiles => "Duplicate items".into(),
            Action::NewFolder => "New folder".into(),
            Action::NewFile => "New file".into(),
            Action::Rename => "Rename".into(),
            Action::Delete => "Delete items".into(),
            Action::OpenWith => "Open with…".into(),
            Action::OpenInKitty => "Open folder in kitty".into(),
            Action::ThemeSettings => "Theme settings".into(),
            Action::KeySettings => "Keyboard shortcuts".into(),
            Action::SortCycle => "Cycle sort field".into(),
            Action::SortReverse => "Reverse sort direction".into(),
            Action::NewTab => "New tab".into(),
            Action::CloseTab => "Close tab".into(),
            Action::NextTab => "Next tab".into(),
            Action::PrevTab => "Previous tab".into(),
            Action::OpenInNewTab => "Open in new tab".into(),
            Action::SwitchTab(number) => format!("Switch to tab {number}"),
            Action::Clear => "Clear filter / selection".into(),
        }
    }

    /// Default bindings for this action. Several keys can share one action.
    pub fn default_chords(self) -> Vec<KeyChord> {
        let plain = KeyChord::plain;
        let ctrl = |ch: char| KeyChord::ctrl(KeyCode::Char(ch));
        let alt = KeyChord::alt;
        match self {
            Action::Quit => vec![plain(KeyCode::Char('q')), ctrl('c')],
            Action::Help => vec![plain(KeyCode::Char('?'))],
            Action::Filter => vec![plain(KeyCode::Char('/'))],
            Action::GlobalSearch => vec![ctrl('f')],
            Action::ToggleHidden => vec![plain(KeyCode::Char('.'))],
            Action::Refresh => vec![plain(KeyCode::Char('r')), plain(KeyCode::F(5))],
            Action::MoveDown => vec![plain(KeyCode::Char('j')), plain(KeyCode::Down)],
            Action::MoveUp => vec![plain(KeyCode::Char('k')), plain(KeyCode::Up)],
            Action::JumpTop => vec![plain(KeyCode::Char('g')), plain(KeyCode::Home)],
            Action::JumpBottom => vec![plain(KeyCode::Char('G')), plain(KeyCode::End)],
            Action::PageDown => vec![plain(KeyCode::PageDown)],
            Action::PageUp => vec![plain(KeyCode::PageUp)],
            Action::Open => vec![
                plain(KeyCode::Enter),
                plain(KeyCode::Char('l')),
                plain(KeyCode::Right),
            ],
            Action::Parent => vec![
                plain(KeyCode::Backspace),
                plain(KeyCode::Char('h')),
                plain(KeyCode::Left),
                alt(KeyCode::Up),
            ],
            Action::Back => vec![alt(KeyCode::Left)],
            Action::Forward => vec![alt(KeyCode::Right)],
            Action::HomeFolder => vec![alt(KeyCode::Home)],
            Action::Location => vec![ctrl('l')],
            Action::ToggleSelect => vec![plain(KeyCode::Char(' '))],
            Action::SelectAll => vec![ctrl('a')],
            Action::ActionsMenu => vec![plain(KeyCode::Char('m'))],
            Action::CopyPath => vec![plain(KeyCode::Char('c'))],
            Action::CopyFiles => vec![plain(KeyCode::Char('y'))],
            Action::CutFiles => vec![plain(KeyCode::Char('x')), ctrl('x')],
            Action::PasteFiles => vec![plain(KeyCode::Char('p')), ctrl('v')],
            Action::DuplicateFiles => vec![ctrl('d'), plain(KeyCode::Char('D'))],
            Action::NewFolder => vec![plain(KeyCode::F(7)), plain(KeyCode::Char('n'))],
            Action::NewFile => vec![plain(KeyCode::Char('N'))],
            Action::Rename => vec![plain(KeyCode::F(2))],
            Action::Delete => vec![plain(KeyCode::Delete)],
            Action::OpenWith => vec![plain(KeyCode::Char('o'))],
            Action::OpenInKitty => vec![plain(KeyCode::Char('K'))],
            Action::ThemeSettings => vec![plain(KeyCode::Char('t'))],
            Action::KeySettings => vec![ctrl('k')],
            Action::SortCycle => vec![plain(KeyCode::Char('s'))],
            Action::SortReverse => vec![plain(KeyCode::Char('S'))],
            Action::NewTab => vec![ctrl('t')],
            Action::CloseTab => vec![ctrl('w')],
            Action::NextTab => vec![
                KeyChord::ctrl(KeyCode::Tab),
                KeyChord::ctrl(KeyCode::PageDown),
            ],
            Action::PrevTab => vec![
                KeyChord::new(KeyCode::BackTab, KeyModifiers::CONTROL),
                KeyChord::ctrl(KeyCode::PageUp),
            ],
            Action::OpenInNewTab => vec![KeyChord::new(KeyCode::Enter, KeyModifiers::CONTROL)],
            Action::SwitchTab(number) => {
                let digit = char::from_digit((number.clamp(1, 9)) as u32, 10).unwrap_or('1');
                vec![KeyChord::alt(KeyCode::Char(digit))]
            }
            Action::Clear => vec![plain(KeyCode::Esc)],
        }
    }
}

/// A normalized key press: the modifier bits we support are Ctrl, Alt and
/// Shift. For character keys Shift is folded into the character itself, so
/// `S` and `Ctrl+S` round-trip independently of how the terminal reports Shift.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyChord {
    pub code: KeyCode,
    pub modifiers: KeyModifiers,
}

impl KeyChord {
    const ALLOWED: KeyModifiers = KeyModifiers::CONTROL
        .union(KeyModifiers::ALT)
        .union(KeyModifiers::SHIFT);

    pub fn new(code: KeyCode, modifiers: KeyModifiers) -> Self {
        let mut modifiers = modifiers & Self::ALLOWED;
        let mut code = code;
        match code {
            KeyCode::Char(ch) => {
                let had_shift = modifiers.contains(KeyModifiers::SHIFT);
                modifiers.remove(KeyModifiers::SHIFT);
                if modifiers.contains(KeyModifiers::CONTROL)
                    && !modifiers.contains(KeyModifiers::ALT)
                {
                    code = KeyCode::Char(ch.to_ascii_lowercase());
                } else if had_shift
                    && !modifiers.contains(KeyModifiers::CONTROL)
                    && !modifiers.contains(KeyModifiers::ALT)
                {
                    // Some terminals report Shift+S as lowercase 's' with the
                    // Shift modifier; fold it into the uppercase character.
                    code = KeyCode::Char(ch.to_ascii_uppercase());
                }
            }
            KeyCode::BackTab => modifiers.remove(KeyModifiers::SHIFT),
            KeyCode::Tab if modifiers.contains(KeyModifiers::SHIFT) => {
                modifiers.remove(KeyModifiers::SHIFT);
                code = KeyCode::BackTab;
            }
            _ => {}
        }
        Self { code, modifiers }
    }

    pub fn plain(code: KeyCode) -> Self {
        Self::new(code, KeyModifiers::empty())
    }

    pub fn ctrl(code: KeyCode) -> Self {
        Self::new(code, KeyModifiers::CONTROL)
    }

    pub fn alt(code: KeyCode) -> Self {
        Self::new(code, KeyModifiers::ALT)
    }

    pub fn from_event(key: KeyEvent) -> Option<Self> {
        if !supported_code(key.code) {
            return None;
        }
        Some(Self::new(key.code, key.modifiers))
    }

    /// Parse a config token such as `j`, `S`, `ctrl+tab`, `shift+tab` or
    /// `ctrl+shift+tab`, `alt+left`, `f5`, `space`.
    pub fn parse(token: &str) -> Option<Self> {
        let token = token.trim();
        if token.is_empty() {
            return None;
        }
        if token == "+" {
            return Some(Self::plain(KeyCode::Char('+')));
        }
        let mut modifiers = KeyModifiers::empty();
        let mut key_part = token;
        while let Some((prefix, rest)) = key_part.split_once('+') {
            if prefix.is_empty() || rest.is_empty() {
                return None;
            }
            match prefix.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => modifiers |= KeyModifiers::CONTROL,
                "alt" | "option" | "opt" => modifiers |= KeyModifiers::ALT,
                "shift" => modifiers |= KeyModifiers::SHIFT,
                _ => return None,
            }
            key_part = rest;
        }
        let code = parse_code(key_part)?;
        Some(Self::new(code, modifiers))
    }

    /// Canonical config token; the inverse of [`KeyChord::parse`].
    pub fn token(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.modifiers.contains(KeyModifiers::CONTROL) {
            parts.push("ctrl".into());
        }
        if self.modifiers.contains(KeyModifiers::ALT) {
            parts.push("alt".into());
        }
        if self.modifiers.contains(KeyModifiers::SHIFT) || self.code == KeyCode::BackTab {
            parts.push("shift".into());
        }
        parts.push(match self.code {
            KeyCode::BackTab | KeyCode::Tab => "tab".into(),
            KeyCode::Char(' ') => "space".into(),
            KeyCode::Char('+') => "plus".into(),
            KeyCode::Char(',') => "comma".into(),
            KeyCode::Char(ch) => ch.to_string(),
            KeyCode::Enter => "enter".into(),
            KeyCode::Esc => "esc".into(),
            KeyCode::Backspace => "backspace".into(),
            KeyCode::Delete => "delete".into(),
            KeyCode::Insert => "insert".into(),
            KeyCode::Home => "home".into(),
            KeyCode::End => "end".into(),
            KeyCode::PageUp => "pageup".into(),
            KeyCode::PageDown => "pagedown".into(),
            KeyCode::Up => "up".into(),
            KeyCode::Down => "down".into(),
            KeyCode::Left => "left".into(),
            KeyCode::Right => "right".into(),
            KeyCode::F(number) => format!("f{number}"),
            _ => String::new(),
        });
        parts.join("+")
    }

    /// Readable label for dialogs, key rows and help.
    pub fn display(&self) -> String {
        self.format(false)
    }

    /// Compact label for footer hints, context menus and notices.
    pub fn short(&self) -> String {
        self.format(true)
    }

    fn format(&self, compact: bool) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.modifiers.contains(KeyModifiers::CONTROL) {
            parts.push("Ctrl".into());
        }
        if self.modifiers.contains(KeyModifiers::ALT) {
            parts.push("Alt".into());
        }
        if self.modifiers.contains(KeyModifiers::SHIFT) {
            parts.push("Shift".into());
        }
        let has_prefix = !parts.is_empty();
        let key = match self.code {
            KeyCode::BackTab => {
                parts.push("Shift".into());
                "Tab".to_string()
            }
            KeyCode::Char(' ') => "Space".to_string(),
            KeyCode::Char('+') => "+".to_string(),
            KeyCode::Char(ch) => {
                if has_prefix && ch.is_ascii_lowercase() {
                    ch.to_ascii_uppercase().to_string()
                } else {
                    ch.to_string()
                }
            }
            KeyCode::Enter => {
                if compact {
                    "↵".into()
                } else {
                    "Enter".into()
                }
            }
            KeyCode::Esc => "Esc".into(),
            KeyCode::Tab => "Tab".into(),
            KeyCode::Backspace => {
                if compact {
                    "⌫".into()
                } else {
                    "Backspace".into()
                }
            }
            KeyCode::Delete => {
                if compact {
                    "Del".into()
                } else {
                    "Delete".into()
                }
            }
            KeyCode::Insert => {
                if compact {
                    "Ins".into()
                } else {
                    "Insert".into()
                }
            }
            KeyCode::Home => "Home".into(),
            KeyCode::End => "End".into(),
            KeyCode::PageUp => "PgUp".into(),
            KeyCode::PageDown => "PgDn".into(),
            KeyCode::Up => "↑".into(),
            KeyCode::Down => "↓".into(),
            KeyCode::Left => "←".into(),
            KeyCode::Right => "→".into(),
            KeyCode::F(number) => format!("F{number}"),
            _ => "?".into(),
        };
        parts.push(key);
        parts.join("+")
    }
}

fn supported_code(code: KeyCode) -> bool {
    matches!(
        code,
        KeyCode::Char(_)
            | KeyCode::Enter
            | KeyCode::Esc
            | KeyCode::Tab
            | KeyCode::BackTab
            | KeyCode::Backspace
            | KeyCode::Delete
            | KeyCode::Insert
            | KeyCode::Home
            | KeyCode::End
            | KeyCode::PageUp
            | KeyCode::PageDown
            | KeyCode::Up
            | KeyCode::Down
            | KeyCode::Left
            | KeyCode::Right
            | KeyCode::F(1..=24)
    )
}

fn parse_code(part: &str) -> Option<KeyCode> {
    let lower = part.to_ascii_lowercase();
    match lower.as_str() {
        "enter" | "return" => Some(KeyCode::Enter),
        "esc" | "escape" => Some(KeyCode::Esc),
        "tab" => Some(KeyCode::Tab),
        "backtab" => Some(KeyCode::BackTab),
        "backspace" | "bs" => Some(KeyCode::Backspace),
        "delete" | "del" => Some(KeyCode::Delete),
        "insert" | "ins" => Some(KeyCode::Insert),
        "home" => Some(KeyCode::Home),
        "end" => Some(KeyCode::End),
        "pageup" | "pgup" => Some(KeyCode::PageUp),
        "pagedown" | "pgdn" => Some(KeyCode::PageDown),
        "up" | "arrowup" => Some(KeyCode::Up),
        "down" | "arrowdown" => Some(KeyCode::Down),
        "left" | "arrowleft" => Some(KeyCode::Left),
        "right" | "arrowright" => Some(KeyCode::Right),
        "space" | "spacebar" => Some(KeyCode::Char(' ')),
        "plus" => Some(KeyCode::Char('+')),
        "comma" => Some(KeyCode::Char(',')),
        _ => {
            if let Some(number) = lower.strip_prefix('f')
                && let Ok(number) = number.parse::<u8>()
                && (1..=24).contains(&number)
            {
                return Some(KeyCode::F(number));
            }
            let mut chars = part.chars();
            let ch = chars.next()?;
            if chars.next().is_none() {
                Some(KeyCode::Char(ch))
            } else {
                None
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RebindOutcome {
    pub changed: bool,
    /// The other action that used to own the key, if any.
    pub conflict: Option<Action>,
    /// True when the displaced action received this action's previous keys.
    pub swapped: bool,
}

/// All action bindings. Lookup is intentionally linear: the table is small
/// and keeping actions in display order makes config/help output deterministic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keymap {
    bindings: Vec<(Action, Vec<KeyChord>)>,
}

impl Default for Keymap {
    fn default() -> Self {
        Self {
            bindings: Action::ALL
                .iter()
                .map(|action| (*action, action.default_chords()))
                .collect(),
        }
    }
}

impl Keymap {
    pub fn chords(&self, action: Action) -> &[KeyChord] {
        self.bindings
            .iter()
            .find(|(candidate, _)| *candidate == action)
            .map(|(_, chords)| chords.as_slice())
            .unwrap_or(&[])
    }

    pub fn lookup(&self, chord: KeyChord) -> Option<Action> {
        self.bindings
            .iter()
            .find(|(_, chords)| chords.contains(&chord))
            .map(|(action, _)| *action)
    }

    pub fn primary_short(&self, action: Action) -> Option<String> {
        self.chords(action).first().map(KeyChord::short)
    }

    fn set_exact(&mut self, action: Action, chords: Vec<KeyChord>) {
        if let Some((_, current)) = self
            .bindings
            .iter_mut()
            .find(|(candidate, _)| *candidate == action)
        {
            *current = chords;
        }
    }

    /// Replace an action's keys with one key. If another action owns that key
    /// it is removed from the other action; when that would leave the other
    /// action unbound it receives this action's previous keys instead.
    pub fn rebind(&mut self, action: Action, chord: KeyChord) -> RebindOutcome {
        if self.chords(action).contains(&chord) {
            return RebindOutcome {
                changed: false,
                conflict: None,
                swapped: false,
            };
        }
        let old = self.chords(action).to_vec();
        let owner_index = self
            .bindings
            .iter()
            .position(|(candidate, chords)| *candidate != action && chords.contains(&chord));
        let conflict = owner_index.map(|index| self.bindings[index].0);
        let mut swapped = false;
        if let Some(index) = owner_index {
            self.bindings[index].1.retain(|existing| *existing != chord);
            if self.bindings[index].1.is_empty() {
                self.bindings[index].1 = old;
                swapped = true;
            }
        }
        self.set_exact(action, vec![chord]);
        RebindOutcome {
            changed: true,
            conflict,
            swapped,
        }
    }

    /// Restore one action to its default keys. Default keys claimed from other
    /// actions are removed there (possibly leaving them unbound).
    pub fn reset_action(&mut self, action: Action) -> bool {
        let defaults = action.default_chords();
        if self.chords(action) == defaults.as_slice() {
            return false;
        }
        for chord in &defaults {
            for (candidate, chords) in &mut self.bindings {
                if *candidate != action {
                    chords.retain(|existing| existing != chord);
                }
            }
        }
        self.set_exact(action, defaults);
        true
    }

    pub fn reset_all(&mut self) -> bool {
        if *self == Self::default() {
            return false;
        }
        *self = Self::default();
        true
    }

    /// Apply `key.<action>=...` overrides on top of the defaults. Later
    /// overrides win, and any key claimed by an override is released by the
    /// other actions so the loaded table never contains duplicate bindings.
    pub fn with_overrides(overrides: &[(Action, Vec<KeyChord>)]) -> Self {
        let mut keymap = Self::default();
        for (action, chords) in overrides {
            // Tolerate duplicate keys in hand-edited config values.
            let mut cleaned: Vec<KeyChord> = Vec::new();
            for chord in chords {
                if !cleaned.contains(chord) {
                    cleaned.push(*chord);
                }
            }
            for (candidate, existing) in &mut keymap.bindings {
                if candidate != action {
                    existing.retain(|chord| !cleaned.contains(chord));
                }
            }
            keymap.set_exact(*action, cleaned);
        }
        keymap
    }

    /// Lines to write into `settings.conf` for actions that differ from the
    /// defaults. Empty key lists serialize as `key.<id>=` (unbound).
    pub fn config_lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        for action in Action::ALL {
            let chords = self.chords(*action);
            let defaults = action.default_chords();
            if chords != defaults.as_slice() {
                let value = chords
                    .iter()
                    .map(KeyChord::token)
                    .collect::<Vec<_>>()
                    .join(",");
                lines.push(format!("key.{}={value}", action.id()));
            }
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
        KeyEvent::new(code, modifiers)
    }

    #[test]
    fn defaults_are_unique_complete_and_cover_every_action() {
        let keymap = Keymap::default();
        let mut seen: Vec<KeyChord> = Vec::new();
        for action in Action::ALL {
            let chords = keymap.chords(*action);
            assert!(!chords.is_empty(), "{} has no default", action.id());
            for chord in chords {
                assert!(
                    !seen.contains(chord),
                    "duplicate default {} for {}",
                    chord.token(),
                    action.id()
                );
                seen.push(*chord);
            }
            assert_eq!(Action::from_id(&action.id()), Some(*action));
            assert!(!action.label().is_empty());
            assert!(keymap.lookup(chords[0]).is_some());
        }
        assert_eq!(keymap.config_lines(), Vec::<String>::new());
    }

    #[test]
    fn tokens_and_labels_round_trip_for_every_default_chord() {
        let keymap = Keymap::default();
        for action in Action::ALL {
            for chord in keymap.chords(*action) {
                let token = chord.token();
                let parsed = KeyChord::parse(&token)
                    .unwrap_or_else(|| panic!("cannot parse {token:?} from {}", action.id()));
                assert_eq!(parsed, *chord, "token {token:?}");
                assert_eq!(parsed.token(), token);
                assert!(!chord.display().is_empty());
                assert!(!chord.short().is_empty());
                let key = KeyEvent::new(chord.code, chord.modifiers);
                assert_eq!(KeyChord::from_event(key), Some(*chord));
            }
        }
    }

    #[test]
    fn parses_named_special_and_modifier_keys() {
        assert_eq!(
            KeyChord::parse("shift+tab"),
            Some(KeyChord::new(KeyCode::BackTab, KeyModifiers::empty()))
        );
        assert_eq!(
            KeyChord::parse("ctrl+shift+tab"),
            Some(KeyChord::new(KeyCode::BackTab, KeyModifiers::CONTROL))
        );
        assert_eq!(
            KeyChord::parse("ctrl+tab"),
            Some(KeyChord::new(KeyCode::Tab, KeyModifiers::CONTROL))
        );
        assert_eq!(
            KeyChord::parse("alt+left"),
            Some(KeyChord::new(KeyCode::Left, KeyModifiers::ALT))
        );
        assert_eq!(
            KeyChord::parse("f12"),
            Some(KeyChord::new(KeyCode::F(12), KeyModifiers::empty()))
        );
        assert_eq!(
            KeyChord::parse("ctrl+plus"),
            Some(KeyChord::new(KeyCode::Char('+'), KeyModifiers::CONTROL))
        );
        assert_eq!(
            KeyChord::parse("comma"),
            Some(KeyChord::new(KeyCode::Char(','), KeyModifiers::empty()))
        );
        assert_eq!(KeyChord::parse("nonsense"), None);
        assert_eq!(KeyChord::parse("ctrl+"), None);
        assert_eq!(KeyChord::parse("hyper+a"), None);
    }

    #[test]
    fn normalizes_shifted_characters_and_control_letters() {
        let upper = KeyChord::from_event(event(KeyCode::Char('G'), KeyModifiers::SHIFT));
        assert_eq!(upper, Some(KeyChord::plain(KeyCode::Char('G'))));
        // Terminals that report a lowercase char plus Shift still normalize.
        let upper_from_lower = KeyChord::from_event(event(KeyCode::Char('s'), KeyModifiers::SHIFT));
        assert_eq!(upper_from_lower, Some(KeyChord::plain(KeyCode::Char('S'))));
        // Ctrl+Shift+T reports an uppercase 'T'; it still matches Ctrl+T.
        let ctrl_shift = KeyChord::from_event(event(
            KeyCode::Char('T'),
            KeyModifiers::CONTROL | KeyModifiers::SHIFT,
        ));
        assert_eq!(ctrl_shift, Some(KeyChord::ctrl(KeyCode::Char('t'))));
        let backtab = KeyChord::from_event(event(
            KeyCode::BackTab,
            KeyModifiers::CONTROL | KeyModifiers::SHIFT,
        ));
        assert_eq!(
            backtab,
            Some(KeyChord::new(KeyCode::BackTab, KeyModifiers::CONTROL))
        );
    }

    #[test]
    fn rebind_replaces_keys_and_swaps_when_displaced_action_would_be_empty() {
        let mut keymap = Keymap::default();
        // Open has several keys, so taking 'l' just trims Open.
        let outcome = keymap.rebind(Action::Help, KeyChord::plain(KeyCode::Char('l')));
        assert!(outcome.changed);
        assert_eq!(outcome.conflict, Some(Action::Open));
        assert!(!outcome.swapped);
        assert_eq!(
            keymap.chords(Action::Help),
            &[KeyChord::plain(KeyCode::Char('l'))]
        );
        assert!(
            !keymap
                .chords(Action::Open)
                .contains(&KeyChord::plain(KeyCode::Char('l')))
        );
        assert!(
            keymap
                .chords(Action::Open)
                .contains(&KeyChord::plain(KeyCode::Enter))
        );

        // Help has only one key; taking it for Filter swaps Filter's old key.
        let outcome = keymap.rebind(Action::Filter, KeyChord::plain(KeyCode::Char('l')));
        assert_eq!(outcome.conflict, Some(Action::Help));
        assert!(outcome.swapped);
        assert_eq!(
            keymap.chords(Action::Help),
            &[KeyChord::plain(KeyCode::Char('/'))]
        );
        assert_eq!(
            keymap.chords(Action::Filter),
            &[KeyChord::plain(KeyCode::Char('l'))]
        );

        // Rebinding to a key the action already has is a no-op.
        let outcome = keymap.rebind(Action::Filter, KeyChord::plain(KeyCode::Char('l')));
        assert!(!outcome.changed);
    }

    #[test]
    fn config_overrides_round_trip_and_reset() {
        let mut keymap = Keymap::default();
        keymap.rebind(Action::Help, KeyChord::ctrl(KeyCode::Char('h')));
        keymap.rebind(Action::Quit, KeyChord::plain(KeyCode::Esc));
        let lines = keymap.config_lines();
        assert!(lines.iter().any(|line| line.starts_with("key.help=ctrl+h")));
        assert!(lines.iter().any(|line| line.starts_with("key.quit=esc")));

        let overrides: Vec<(Action, Vec<KeyChord>)> = lines
            .iter()
            .filter_map(|line| {
                let (key, value) = line.split_once('=')?;
                let action = Action::from_id(key.strip_prefix("key.")?)?;
                let chords = if value.trim().is_empty() {
                    Some(Vec::new())
                } else {
                    value
                        .split(',')
                        .map(|part| KeyChord::parse(part.trim()))
                        .collect::<Option<Vec<_>>>()
                }?;
                Some((action, chords))
            })
            .collect();
        assert_eq!(Keymap::with_overrides(&overrides), keymap);

        // Unbound actions survive serialization.
        let mut unbound = Keymap::default();
        unbound.set_exact(Action::Help, Vec::new());
        let lines = unbound.config_lines();
        assert!(lines.contains(&"key.help=".to_string()));
        let duplicates = Keymap::with_overrides(&[(
            Action::Help,
            vec![
                KeyChord::ctrl(KeyCode::Char('z')),
                KeyChord::ctrl(KeyCode::Char('z')),
            ],
        )]);
        assert_eq!(
            duplicates.chords(Action::Help),
            &[KeyChord::ctrl(KeyCode::Char('z'))]
        );
        let parsed = Keymap::with_overrides(&[(Action::Help, Vec::new())]);
        assert!(parsed.chords(Action::Help).is_empty());
        assert_eq!(parsed.lookup(KeyChord::plain(KeyCode::Char('?'))), None);
    }

    #[test]
    fn reset_action_and_reset_all_restore_defaults() {
        let mut keymap = Keymap::default();
        // Rebinding to an unused chord leaves every other action untouched.
        let unused = KeyChord::ctrl(KeyCode::Char('z'));
        assert!(keymap.rebind(Action::Help, unused).changed);
        assert!(keymap.reset_action(Action::Help));
        assert!(!keymap.reset_action(Action::Help));
        assert_eq!(keymap, Keymap::default());
        assert!(!keymap.reset_all());

        // Taking an existing key changes the owner too; reset-all restores both.
        assert!(
            keymap
                .rebind(Action::Help, KeyChord::plain(KeyCode::Char('x')))
                .changed
        );
        assert!(keymap.reset_all());
        assert_eq!(keymap, Keymap::default());
    }
}
