use std::env;
use std::fs;
use std::io;
use std::path::PathBuf;

use crate::entry::{Sort, SortField};
use crate::keymap::{Action, KeyChord, Keymap};
use crate::theme::Theme;

/// User preferences persisted between runs.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Settings {
    pub theme: Theme,
    pub keymap: Keymap,
    pub sort: Sort,
}

impl Settings {
    /// Read settings from the user's config file. Missing or unreadable files
    /// fall back to defaults so fex always starts.
    pub fn load() -> Self {
        let Some(path) = config_path() else {
            return Self::default();
        };
        Self::load_from(&path).unwrap_or_default()
    }

    pub fn save(&self) -> io::Result<()> {
        let Some(path) = config_path() else {
            return Ok(());
        };
        self.save_to(&path)
    }

    fn load_from(path: &PathBuf) -> io::Result<Self> {
        let contents = fs::read_to_string(path)?;
        Ok(Self::parse(&contents))
    }

    fn save_to(&self, path: &PathBuf) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, self.serialize())
    }

    fn parse(contents: &str) -> Self {
        let mut method = Self::default();
        let mut overrides: Vec<(Action, Vec<KeyChord>)> = Vec::new();
        for (index, line) in contents.lines().enumerate() {
            let line = if index == 0 {
                line.trim_start_matches('\u{feff}').trim()
            } else {
                line.trim()
            };
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim();
            let value = value.trim();
            if key.eq_ignore_ascii_case("theme") {
                if let Some(theme) = Theme::from_id(value) {
                    method.theme = theme;
                }
            } else if key.eq_ignore_ascii_case("sort") {
                if let Some(field) = SortField::from_id(value) {
                    method.sort.field = field;
                }
            } else if key.eq_ignore_ascii_case("sort-dir") {
                match value.to_ascii_lowercase().as_str() {
                    "asc" | "ascending" => method.sort.descending = false,
                    "desc" | "descending" => method.sort.descending = true,
                    _ => {}
                }
            } else if let Some(action_id) = key.strip_prefix("key.")
                && let Some(action) = Action::from_id(action_id)
            {
                let chords = if value.is_empty() {
                    Some(Vec::new())
                } else {
                    value
                        .split(',')
                        .map(|part| KeyChord::parse(part.trim()))
                        .collect::<Option<Vec<_>>>()
                };
                if let Some(chords) = chords {
                    overrides.push((action, chords));
                }
            }
        }
        method.keymap = Keymap::with_overrides(&overrides);
        method
    }

    fn serialize(&self) -> String {
        let mut text = format!(
            "# fex settings\n# theme: {}\n# sort: {}\ntheme={}\nsort={}\nsort-dir={}\n# key.<action>=<key>[,<key>...] — only remapped actions are stored\n",
            Theme::ALL
                .iter()
                .map(|theme| theme.id())
                .collect::<Vec<_>>()
                .join(", "),
            SortField::ALL
                .iter()
                .map(|field| field.id())
                .collect::<Vec<_>>()
                .join(", "),
            self.theme.id(),
            self.sort.field.id(),
            if self.sort.descending { "desc" } else { "asc" }
        );
        for line in self.keymap.config_lines() {
            text.push_str(&line);
            text.push('\n');
        }
        text
    }
}

fn config_path() -> Option<PathBuf> {
    if let Some(xdg) = env::var_os("XDG_CONFIG_HOME").filter(|value| !value.is_empty()) {
        return Some(PathBuf::from(xdg).join("fex").join("settings.conf"));
    }
    env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(|home| {
            PathBuf::from(home)
                .join(".config")
                .join("fex")
                .join("settings.conf")
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::crossterm::event::KeyCode;

    #[test]
    fn parses_theme_and_ignores_unknown_values() {
        assert_eq!(Settings::parse("theme=dracula\n").theme, Theme::Dracula);
        assert_eq!(
            Settings::parse("# comment\nTHEME = Catppuccin-Mocha\n").theme,
            Theme::CatppuccinMocha
        );
        assert_eq!(
            Settings::parse("theme=no-such-theme\n").theme,
            Theme::default()
        );
        assert_eq!(Settings::parse("\u{feff}theme=nord\n").theme, Theme::Nord);
        assert_eq!(Settings::parse("nonsense").theme, Theme::default());
    }

    #[test]
    fn parses_key_overrides_and_ignores_bad_ones() {
        let settings = Settings::parse(
            "theme=nord\nkey.help=ctrl+h\nkey.open=f12\nkey.bogus=x\nkey.filter=not-a-key\nkey.quit=\n",
        );
        assert_eq!(settings.theme, Theme::Nord);
        assert_eq!(
            settings.keymap.chords(Action::Help),
            &[KeyChord::ctrl(KeyCode::Char('h'))]
        );
        assert_eq!(
            settings.keymap.chords(Action::Open),
            &[KeyChord::plain(KeyCode::F(12))]
        );
        assert_eq!(
            settings.keymap.chords(Action::Filter),
            Action::Filter.default_chords()
        );
        assert!(settings.keymap.chords(Action::Quit).is_empty());
    }

    #[test]
    fn serialized_settings_round_trip() {
        for theme in Theme::ALL {
            let settings = Settings {
                theme,
                ..Settings::default()
            };
            let text = settings.serialize();
            assert!(text.contains(&format!("theme={}", theme.id())));
            assert_eq!(Settings::parse(&text), settings);
        }

        let mut keymap = Keymap::default();
        keymap.rebind(Action::Help, KeyChord::ctrl(KeyCode::Char('h')));
        keymap.rebind(Action::Quit, KeyChord::alt(KeyCode::Char('q')));
        let settings = Settings {
            theme: Theme::Dracula,
            keymap,
            sort: Sort::default(),
        };
        let text = settings.serialize();
        assert!(text.contains("key.help=ctrl+h"));
        assert!(text.contains("key.quit=alt+q"));
        assert_eq!(Settings::parse(&text), settings);
    }

    #[test]
    fn parses_and_serializes_sort_preferences() {
        let parsed = Settings::parse("sort=created\nsort-dir=desc\n");
        assert_eq!(parsed.sort.field, SortField::Created);
        assert!(parsed.sort.descending);

        let parsed = Settings::parse("sort=date\nsort-dir=asc\n");
        assert_eq!(parsed.sort.field, SortField::Modified);
        assert!(!parsed.sort.descending);

        let ignored = Settings::parse("sort=bogus\nsort-dir=sideways\n");
        assert_eq!(ignored.sort, Sort::default());

        let settings = Settings {
            theme: Theme::Nord,
            keymap: Keymap::default(),
            sort: Sort {
                field: SortField::Type,
                descending: true,
            },
        };
        let text = settings.serialize();
        assert!(text.contains("sort=type"));
        assert!(text.contains("sort-dir=desc"));
        assert_eq!(Settings::parse(&text), settings);
    }

    #[test]
    fn saves_and_loads_through_the_config_file() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("fex-settings-{}-{stamp}", std::process::id()));
        let path = dir.join("nested").join("fex").join("settings.conf");
        assert!(Settings::load_from(&path).is_err());

        let mut settings = Settings {
            theme: Theme::SolarizedLight,
            ..Settings::default()
        };
        settings
            .keymap
            .rebind(Action::Help, KeyChord::plain(KeyCode::Char('h')));
        settings.save_to(&path).unwrap();
        assert_eq!(Settings::load_from(&path).unwrap(), settings);

        fs::write(&path, "theme=not-real\n").unwrap();
        assert_eq!(Settings::load_from(&path).unwrap(), Settings::default());

        let _ = fs::remove_dir_all(&dir);
    }
}
