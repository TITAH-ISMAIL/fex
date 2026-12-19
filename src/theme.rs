use std::cell::Cell;

use ratatui::style::{Color, Style};

use crate::entry::FileKind;

/// A complete colour palette used by every part of the interface.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub accent: Color,
    pub accent_soft: Color,
    pub cyan: Color,
    /// Colour used for folder icons in the list and preview.
    pub folder: Color,
    pub green: Color,
    pub yellow: Color,
    pub orange: Color,
    pub red: Color,
    pub purple: Color,
    pub pink: Color,
    pub text: Color,
    pub text_soft: Color,
    pub muted: Color,
    pub subtle: Color,
    pub border: Color,
    pub header_bg: Color,
    pub address_bg: Color,
    pub chip_bg: Color,
    pub button_bg: Color,
    pub input_bg: Color,
    pub multi_bg: Color,
    pub select_bg: Color,
    pub select_fg: Color,
    pub popup_bg: Color,
    /// Foreground used on top of `accent` / `red` fills (badges, primary buttons).
    pub on_accent: Color,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Theme {
    #[default]
    TokyoNight,
    Dracula,
    GruvboxDark,
    Nord,
    CatppuccinMocha,
    SolarizedDark,
    SolarizedLight,
}

impl Theme {
    pub const ALL: [Theme; 7] = [
        Theme::TokyoNight,
        Theme::Dracula,
        Theme::GruvboxDark,
        Theme::Nord,
        Theme::CatppuccinMocha,
        Theme::SolarizedDark,
        Theme::SolarizedLight,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::TokyoNight => "tokyo-night",
            Self::Dracula => "dracula",
            Self::GruvboxDark => "gruvbox-dark",
            Self::Nord => "nord",
            Self::CatppuccinMocha => "catppuccin-mocha",
            Self::SolarizedDark => "solarized-dark",
            Self::SolarizedLight => "solarized-light",
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::TokyoNight => "Tokyo Night",
            Self::Dracula => "Dracula",
            Self::GruvboxDark => "Gruvbox Dark",
            Self::Nord => "Nord",
            Self::CatppuccinMocha => "Catppuccin Mocha",
            Self::SolarizedDark => "Solarized Dark",
            Self::SolarizedLight => "Solarized Light",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        let id = id.trim();
        Self::ALL
            .into_iter()
            .find(|theme| theme.id().eq_ignore_ascii_case(id))
    }

    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|theme| *theme == self)
            .unwrap_or(0)
    }

    pub fn palette(self) -> &'static Palette {
        match self {
            Self::TokyoNight => &TOKYO_NIGHT,
            Self::Dracula => &DRACULA,
            Self::GruvboxDark => &GRUVBOX_DARK,
            Self::Nord => &NORD,
            Self::CatppuccinMocha => &CATPPUCCIN_MOCHA,
            Self::SolarizedDark => &SOLARIZED_DARK,
            Self::SolarizedLight => &SOLARIZED_LIGHT,
        }
    }
}

const TOKYO_NIGHT: Palette = Palette {
    accent: Color::Rgb(0x7a, 0xa2, 0xf7),
    accent_soft: Color::Rgb(0x89, 0xb4, 0xfa),
    cyan: Color::Rgb(0x7d, 0xcf, 0xff),
    folder: Color::Rgb(0x7d, 0xcf, 0xff),
    green: Color::Rgb(0x9e, 0xce, 0x6a),
    yellow: Color::Rgb(0xe0, 0xaf, 0x68),
    orange: Color::Rgb(0xff, 0x9e, 0x64),
    red: Color::Rgb(0xf7, 0x76, 0x8e),
    purple: Color::Rgb(0xbb, 0x9a, 0xf7),
    pink: Color::Rgb(0xff, 0x79, 0xc6),
    text: Color::Rgb(0xc0, 0xca, 0xf5),
    text_soft: Color::Rgb(0xa9, 0xb1, 0xd6),
    muted: Color::Rgb(0x56, 0x5f, 0x89),
    subtle: Color::Rgb(0x3b, 0x42, 0x61),
    border: Color::Rgb(0x2f, 0x35, 0x4f),
    header_bg: Color::Rgb(0x1f, 0x23, 0x35),
    address_bg: Color::Rgb(0x16, 0x1a, 0x29),
    chip_bg: Color::Rgb(0x24, 0x29, 0x40),
    button_bg: Color::Rgb(0x28, 0x2e, 0x49),
    input_bg: Color::Rgb(0x24, 0x29, 0x40),
    multi_bg: Color::Rgb(0x21, 0x2e, 0x45),
    select_bg: Color::Rgb(0x2a, 0x2f, 0x4a),
    select_fg: Color::Rgb(0xf0, 0xf4, 0xff),
    popup_bg: Color::Rgb(0x1a, 0x1d, 0x2e),
    on_accent: Color::Rgb(0x1f, 0x23, 0x35),
};

const DRACULA: Palette = Palette {
    accent: Color::Rgb(0xbd, 0x93, 0xf9),
    accent_soft: Color::Rgb(0xc9, 0xa6, 0xff),
    cyan: Color::Rgb(0x8b, 0xe9, 0xfd),
    folder: Color::Rgb(0xbd, 0x93, 0xf9),
    green: Color::Rgb(0x50, 0xfa, 0x7b),
    yellow: Color::Rgb(0xf1, 0xfa, 0x8c),
    orange: Color::Rgb(0xff, 0xb8, 0x6c),
    red: Color::Rgb(0xff, 0x55, 0x55),
    purple: Color::Rgb(0xbd, 0x93, 0xf9),
    pink: Color::Rgb(0xff, 0x79, 0xc6),
    text: Color::Rgb(0xf8, 0xf8, 0xf2),
    text_soft: Color::Rgb(0xd7, 0xd7, 0xe0),
    muted: Color::Rgb(0x62, 0x72, 0xa4),
    subtle: Color::Rgb(0x4b, 0x4e, 0x68),
    border: Color::Rgb(0x3b, 0x3e, 0x52),
    header_bg: Color::Rgb(0x21, 0x22, 0x2c),
    address_bg: Color::Rgb(0x19, 0x1a, 0x21),
    chip_bg: Color::Rgb(0x34, 0x37, 0x46),
    button_bg: Color::Rgb(0x44, 0x47, 0x5a),
    input_bg: Color::Rgb(0x34, 0x37, 0x46),
    multi_bg: Color::Rgb(0x2f, 0x31, 0x45),
    select_bg: Color::Rgb(0x44, 0x47, 0x5a),
    select_fg: Color::Rgb(0xf8, 0xf8, 0xf2),
    popup_bg: Color::Rgb(0x1e, 0x1f, 0x29),
    on_accent: Color::Rgb(0x1e, 0x1f, 0x29),
};

const GRUVBOX_DARK: Palette = Palette {
    accent: Color::Rgb(0x83, 0xa5, 0x98),
    accent_soft: Color::Rgb(0xa9, 0xc9, 0xbd),
    cyan: Color::Rgb(0x8e, 0xc0, 0x7c),
    folder: Color::Rgb(0xfa, 0xbd, 0x2f),
    green: Color::Rgb(0xb8, 0xbb, 0x26),
    yellow: Color::Rgb(0xfa, 0xbd, 0x2f),
    orange: Color::Rgb(0xfe, 0x80, 0x19),
    red: Color::Rgb(0xfb, 0x49, 0x34),
    purple: Color::Rgb(0xd3, 0x86, 0x9b),
    pink: Color::Rgb(0xe7, 0x8a, 0xae),
    text: Color::Rgb(0xeb, 0xdb, 0xb2),
    text_soft: Color::Rgb(0xd5, 0xc4, 0xa1),
    muted: Color::Rgb(0x92, 0x83, 0x74),
    subtle: Color::Rgb(0x50, 0x49, 0x45),
    border: Color::Rgb(0x3c, 0x38, 0x36),
    header_bg: Color::Rgb(0x28, 0x28, 0x28),
    address_bg: Color::Rgb(0x1d, 0x20, 0x21),
    chip_bg: Color::Rgb(0x3c, 0x38, 0x36),
    button_bg: Color::Rgb(0x50, 0x49, 0x45),
    input_bg: Color::Rgb(0x3c, 0x38, 0x36),
    multi_bg: Color::Rgb(0x32, 0x3b, 0x36),
    select_bg: Color::Rgb(0x50, 0x49, 0x45),
    select_fg: Color::Rgb(0xfe, 0xf4, 0xd8),
    popup_bg: Color::Rgb(0x1d, 0x20, 0x21),
    on_accent: Color::Rgb(0x1d, 0x20, 0x21),
};

const NORD: Palette = Palette {
    accent: Color::Rgb(0x88, 0xc0, 0xd0),
    accent_soft: Color::Rgb(0x8f, 0xbc, 0xbb),
    cyan: Color::Rgb(0x88, 0xc0, 0xd0),
    folder: Color::Rgb(0x88, 0xc0, 0xd0),
    green: Color::Rgb(0xa3, 0xbe, 0x8c),
    yellow: Color::Rgb(0xeb, 0xcb, 0x8b),
    orange: Color::Rgb(0xd0, 0x87, 0x70),
    red: Color::Rgb(0xbf, 0x61, 0x6a),
    purple: Color::Rgb(0xb4, 0x8e, 0xad),
    pink: Color::Rgb(0xb4, 0x8e, 0xad),
    text: Color::Rgb(0xec, 0xef, 0xf4),
    text_soft: Color::Rgb(0xd8, 0xde, 0xe9),
    muted: Color::Rgb(0x7b, 0x88, 0xa1),
    subtle: Color::Rgb(0x43, 0x4c, 0x5e),
    border: Color::Rgb(0x3b, 0x42, 0x52),
    header_bg: Color::Rgb(0x2e, 0x34, 0x40),
    address_bg: Color::Rgb(0x27, 0x2c, 0x36),
    chip_bg: Color::Rgb(0x3b, 0x42, 0x52),
    button_bg: Color::Rgb(0x43, 0x4c, 0x5e),
    input_bg: Color::Rgb(0x3b, 0x42, 0x52),
    multi_bg: Color::Rgb(0x34, 0x3c, 0x4d),
    select_bg: Color::Rgb(0x43, 0x4c, 0x5e),
    select_fg: Color::Rgb(0xec, 0xef, 0xf4),
    popup_bg: Color::Rgb(0x24, 0x29, 0x33),
    on_accent: Color::Rgb(0x2e, 0x34, 0x40),
};

const CATPPUCCIN_MOCHA: Palette = Palette {
    accent: Color::Rgb(0x89, 0xb4, 0xfa),
    accent_soft: Color::Rgb(0xb4, 0xbe, 0xfe),
    cyan: Color::Rgb(0x89, 0xdc, 0xeb),
    folder: Color::Rgb(0xf9, 0xe2, 0xaf),
    green: Color::Rgb(0xa6, 0xe3, 0xa1),
    yellow: Color::Rgb(0xf9, 0xe2, 0xaf),
    orange: Color::Rgb(0xfa, 0xb3, 0x87),
    red: Color::Rgb(0xf3, 0x8b, 0xa8),
    purple: Color::Rgb(0xcb, 0xa6, 0xf7),
    pink: Color::Rgb(0xf5, 0xc2, 0xe7),
    text: Color::Rgb(0xcd, 0xd6, 0xf4),
    text_soft: Color::Rgb(0xa6, 0xad, 0xc8),
    muted: Color::Rgb(0x7f, 0x84, 0x9c),
    subtle: Color::Rgb(0x58, 0x5b, 0x70),
    border: Color::Rgb(0x45, 0x47, 0x5a),
    header_bg: Color::Rgb(0x18, 0x18, 0x25),
    address_bg: Color::Rgb(0x11, 0x11, 0x1b),
    chip_bg: Color::Rgb(0x31, 0x32, 0x44),
    button_bg: Color::Rgb(0x45, 0x47, 0x5a),
    input_bg: Color::Rgb(0x31, 0x32, 0x44),
    multi_bg: Color::Rgb(0x2b, 0x2c, 0x40),
    select_bg: Color::Rgb(0x45, 0x47, 0x5a),
    select_fg: Color::Rgb(0xf5, 0xe0, 0xdc),
    popup_bg: Color::Rgb(0x18, 0x18, 0x25),
    on_accent: Color::Rgb(0x11, 0x11, 0x1b),
};

const SOLARIZED_DARK: Palette = Palette {
    accent: Color::Rgb(0x26, 0x8b, 0xd2),
    accent_soft: Color::Rgb(0x6a, 0xa9, 0xe0),
    cyan: Color::Rgb(0x2a, 0xa1, 0x98),
    folder: Color::Rgb(0x26, 0x8b, 0xd2),
    green: Color::Rgb(0x85, 0x99, 0x00),
    yellow: Color::Rgb(0xb5, 0x89, 0x00),
    orange: Color::Rgb(0xcb, 0x4b, 0x16),
    red: Color::Rgb(0xdc, 0x32, 0x2f),
    purple: Color::Rgb(0x6c, 0x71, 0xc4),
    pink: Color::Rgb(0xd3, 0x36, 0x82),
    text: Color::Rgb(0x93, 0xa1, 0xa1),
    text_soft: Color::Rgb(0x83, 0x94, 0x96),
    muted: Color::Rgb(0x65, 0x7b, 0x83),
    subtle: Color::Rgb(0x0b, 0x46, 0x54),
    border: Color::Rgb(0x0b, 0x4a, 0x58),
    header_bg: Color::Rgb(0x00, 0x2b, 0x36),
    address_bg: Color::Rgb(0x00, 0x21, 0x2b),
    chip_bg: Color::Rgb(0x07, 0x36, 0x42),
    button_bg: Color::Rgb(0x0b, 0x46, 0x54),
    input_bg: Color::Rgb(0x07, 0x36, 0x42),
    multi_bg: Color::Rgb(0x09, 0x38, 0x45),
    select_bg: Color::Rgb(0x0b, 0x46, 0x54),
    select_fg: Color::Rgb(0xfd, 0xf6, 0xe3),
    popup_bg: Color::Rgb(0x00, 0x21, 0x2b),
    on_accent: Color::Rgb(0x00, 0x21, 0x2b),
};

const SOLARIZED_LIGHT: Palette = Palette {
    accent: Color::Rgb(0x26, 0x8b, 0xd2),
    accent_soft: Color::Rgb(0x1a, 0x6f, 0xb0),
    cyan: Color::Rgb(0x2a, 0xa1, 0x98),
    folder: Color::Rgb(0x26, 0x8b, 0xd2),
    green: Color::Rgb(0x85, 0x99, 0x00),
    yellow: Color::Rgb(0xb5, 0x89, 0x00),
    orange: Color::Rgb(0xcb, 0x4b, 0x16),
    red: Color::Rgb(0xdc, 0x32, 0x2f),
    purple: Color::Rgb(0x6c, 0x71, 0xc4),
    pink: Color::Rgb(0xd3, 0x36, 0x82),
    text: Color::Rgb(0x07, 0x36, 0x42),
    text_soft: Color::Rgb(0x58, 0x6e, 0x75),
    muted: Color::Rgb(0x65, 0x7b, 0x83),
    subtle: Color::Rgb(0xee, 0xe8, 0xd5),
    border: Color::Rgb(0xd3, 0xcb, 0xb8),
    header_bg: Color::Rgb(0xee, 0xe8, 0xd5),
    address_bg: Color::Rgb(0xe6, 0xdf, 0xcc),
    chip_bg: Color::Rgb(0xf7, 0xf1, 0xde),
    button_bg: Color::Rgb(0xd9, 0xd2, 0xc1),
    input_bg: Color::Rgb(0xfd, 0xf6, 0xe3),
    multi_bg: Color::Rgb(0xdf, 0xe7, 0xe0),
    select_bg: Color::Rgb(0xd9, 0xe4, 0xea),
    select_fg: Color::Rgb(0x00, 0x2b, 0x36),
    popup_bg: Color::Rgb(0xfd, 0xf6, 0xe3),
    on_accent: Color::Rgb(0xfd, 0xf6, 0xe3),
};

thread_local! {
    static ACTIVE_THEME: Cell<Theme> = const { Cell::new(Theme::TokyoNight) };
}

/// Select the theme used by [`colors`] for subsequent rendering on this thread.
pub fn set_theme(theme: Theme) {
    ACTIVE_THEME.with(|active| active.set(theme));
}

/// The palette of the theme currently being rendered.
pub fn colors() -> &'static Palette {
    ACTIVE_THEME.with(|active| active.get().palette())
}

pub fn kind_color(kind: FileKind) -> Color {
    let colors = colors();
    match kind {
        FileKind::Directory => colors.folder,
        FileKind::Symlink => colors.accent,
        FileKind::Image => colors.purple,
        FileKind::Audio => colors.pink,
        FileKind::Video => colors.orange,
        FileKind::Archive => colors.yellow,
        FileKind::Code => colors.green,
        FileKind::Document => colors.accent,
        FileKind::Text => colors.text_soft,
        FileKind::Executable => colors.green,
        FileKind::Other => colors.muted,
    }
}

pub fn kind_style(kind: FileKind) -> Style {
    Style::default().fg(kind_color(kind))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_ids_round_trip_and_default_to_tokyo_night() {
        assert_eq!(Theme::default(), Theme::TokyoNight);
        for theme in Theme::ALL {
            assert_eq!(Theme::from_id(theme.id()), Some(theme));
            assert_eq!(Theme::from_id(&theme.id().to_uppercase()), Some(theme));
            assert_eq!(Theme::ALL[theme.index()], theme);
            assert!(!theme.name().is_empty());
        }
        assert_eq!(Theme::from_id("not-a-theme"), None);
    }

    #[test]
    fn folder_icons_follow_the_active_theme() {
        for theme in Theme::ALL {
            set_theme(theme);
            assert_eq!(
                kind_color(FileKind::Directory),
                theme.palette().folder,
                "{} folder colour",
                theme.name()
            );
        }
        set_theme(Theme::TokyoNight);
        let tokyo_folder = kind_color(FileKind::Directory);
        set_theme(Theme::Dracula);
        let dracula_folder = kind_color(FileKind::Directory);
        assert_ne!(tokyo_folder, dracula_folder);
        assert_eq!(dracula_folder, Color::Rgb(0xbd, 0x93, 0xf9));
        set_theme(Theme::TokyoNight);
    }

    #[test]
    fn active_theme_changes_the_rendered_palette() {
        set_theme(Theme::Dracula);
        assert_eq!(colors().accent, Theme::Dracula.palette().accent);
        set_theme(Theme::TokyoNight);
        assert_eq!(colors().accent, Theme::TokyoNight.palette().accent);
    }
}
