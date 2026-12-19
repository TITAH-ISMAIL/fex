use std::path::Path;
use std::time::SystemTime;

use chrono::{DateTime, Datelike, Local};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// Compact, human-friendly file size (binary units, e.g. `1.4 MB`).
pub fn human_size(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }

    const UNITS: [&str; 6] = ["KB", "MB", "GB", "TB", "PB", "EB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }

    let suffix = UNITS[unit - 1];
    if value < 10.0 {
        format!("{value:.1} {suffix}")
    } else {
        format!("{value:.0} {suffix}")
    }
}

/// Short modification date: time for this year's files, date otherwise.
pub fn short_modified(time: Option<SystemTime>) -> String {
    let Some(time) = time else {
        return "—".to_string();
    };
    let dt: DateTime<Local> = time.into();
    if dt.year() == Local::now().year() {
        dt.format("%b %d %H:%M").to_string()
    } else {
        dt.format("%Y-%m-%d").to_string()
    }
}

/// Full modification date used in the preview panel.
pub fn full_modified(time: Option<SystemTime>) -> String {
    let Some(time) = time else {
        return "—".to_string();
    };
    let dt: DateTime<Local> = time.into();
    dt.format("%Y-%m-%d %H:%M").to_string()
}

/// Abbreviate the home directory to `~`.
pub fn display_path(path: &Path, home: Option<&Path>) -> String {
    if let Some(home) = home
        && let Ok(relative) = path.strip_prefix(home)
    {
        if relative.as_os_str().is_empty() {
            return "~".to_string();
        }
        let relative = relative.to_string_lossy().replace('\\', "/");
        return format!("~/{relative}");
    }
    path.to_string_lossy().into_owned()
}

/// Clip text from the left, keeping the tail visible (useful for paths).
pub fn truncate_left(text: &str, max_width: usize) -> String {
    if max_width == 0 {
        return String::new();
    }
    if UnicodeWidthStr::width(text) <= max_width {
        return text.to_string();
    }
    keep_right(text, max_width.saturating_sub(1), "…")
}

/// Clip text from the right, adding an ellipsis.
pub fn truncate_right(text: &str, max_width: usize) -> String {
    if max_width == 0 {
        return String::new();
    }
    if UnicodeWidthStr::width(text) <= max_width {
        return text.to_string();
    }
    keep_left(text, max_width.saturating_sub(1), "…")
}

fn keep_right(text: &str, budget: usize, prefix: &str) -> String {
    let mut used = 0;
    let mut kept: Vec<char> = Vec::new();
    for ch in text.chars().rev() {
        let width = UnicodeWidthChar::width(ch).unwrap_or(0);
        if used + width > budget {
            break;
        }
        used += width;
        kept.push(ch);
    }
    kept.reverse();
    let tail: String = kept.into_iter().collect();
    format!("{prefix}{tail}")
}

fn keep_left(text: &str, budget: usize, suffix: &str) -> String {
    let mut used = 0;
    let mut kept = String::new();
    for ch in text.chars() {
        let width = UnicodeWidthChar::width(ch).unwrap_or(0);
        if used + width > budget {
            break;
        }
        used += width;
        kept.push(ch);
    }
    format!("{kept}{suffix}")
}

/// Pad text on the right up to a display width.
pub fn pad_right(text: &str, width: usize) -> String {
    let current = UnicodeWidthStr::width(text);
    if current >= width {
        text.to_string()
    } else {
        format!("{text}{}", " ".repeat(width - current))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_human_readable() {
        assert_eq!(human_size(0), "0 B");
        assert_eq!(human_size(1023), "1023 B");
        assert_eq!(human_size(1024), "1.0 KB");
        assert_eq!(human_size(10 * 1024), "10 KB");
        assert_eq!(human_size(1024 * 1024), "1.0 MB");
        assert_eq!(human_size(5 * 1024 * 1024 * 1024), "5.0 GB");
    }

    #[test]
    fn truncation_respects_width() {
        assert_eq!(truncate_left("~/projects/fex", 10), "…jects/fex");
        assert_eq!(truncate_right("~/projects/fex", 10), "~/project…");
        assert_eq!(truncate_left("short", 10), "short");
        assert_eq!(truncate_right("short", 0), "");
    }

    #[test]
    fn padding_is_visual() {
        assert_eq!(pad_right("abc", 6), "abc   ");
        assert_eq!(pad_right("abcdef", 3), "abcdef");
    }
}
