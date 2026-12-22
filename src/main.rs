mod app;
mod entry;
mod format;
mod keymap;
mod preview;
mod settings;
mod theme;
mod ui;

use std::env;
use std::ffi::OsString;
use std::io;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyEventKind,
};
use ratatui::crossterm::execute;
use ratatui_image::picker::{Picker, cap_parser::QueryStdioOptions};

use crate::app::{App, StatusKind};
use crate::settings::Settings;

const HELP: &str = "\
fex — a small, polished terminal file explorer

USAGE:
    fex [PATH]

ARGS:
    <PATH>    Folder (or file) to open. Defaults to the current directory.

NAVIGATION:
    j / k, arrows      Move selection
    g / G, Home / End  Jump to top / bottom
    PgUp / PgDn        Move by a page
    Enter / l          Enter folder, or open file with the default app
    o                  Open selected file or folder with a chosen app/command
    K                  Open selected/current folder in kitty
    Backspace / h      Parent folder
    Alt+← / Alt+→      Back / forward in history
    Alt+↑ / Alt+Home   Parent / home folder
    r / F5             Refresh folder

FILES & SELECTION:
    Space              Toggle multi-selection
    Ctrl+A             Select all items
    y / x / p          Copy / cut / paste selected items (files & folders)
    Ctrl+X / Ctrl+V    Cut / paste selected items
    D / Ctrl+D         Duplicate selected items (auto-renamed on collision)
    F2                 Rename selected item
    F7 / n             New folder
    N                  New file (empty file)
    Delete             Delete selected items (with confirmation)
    c                  Copy path(s) to clipboard
    m                  Actions menu (also right-click)

VIEW & THEMES:
    /                  Filter current folder
    Ctrl+F             Global search (all subfolders of current folder)
    .                  Toggle hidden files
    s / S              Cycle sort field / reverse sort
                       (name, size, modified, created, accessed, type; m menu)
    t                  Theme settings (live preview, saved to config)
    Ctrl+K             Keyboard shortcut settings (remap every action)
    Ctrl+T / Ctrl+W    New tab / close tab
    Ctrl+Tab           Next tab (Ctrl+Shift+Tab previous, Alt+1..9 jump)
    Ctrl+Enter         Open folder in a new tab
    Ctrl+L             Edit location
    ?                  Show help
    q / Ctrl+C         Quit

PREVIEWS:
    Selecting a file shows metadata plus a text/code preview (first 64 KiB,
    first 300 lines) or a folder summary. Images (PNG, JPEG, GIF, WebP, BMP,
    TIFF, ICO, PNM) are scaled to fit the Preview pane using Kitty, Sixel or
    iTerm2 graphics when detected, with coloured Unicode half-blocks as the
    universal fallback.

CONFIG:
    Themes and remapped shortcuts are saved to $XDG_CONFIG_HOME/fex/settings.conf
    (or ~/.config/fex/settings.conf). Settings → Keyboard shortcuts (Tab switches
    section) lets you capture, reset and persist bindings; the in-app help, footer
    and context-menu hints follow the active keymap. Keys listed above are defaults.

MOUSE:
    Click              Select items, press toolbar, breadcrumb and place buttons
    Click path / bar   Edit the current path in the location field
    Click Search field Open global search (or press Ctrl+F)
    Double-click       Open folder or file
    Right-click        Context menu
    Middle-click       Open folder in a new tab
    Wheel              Scroll the list

EXAMPLES:
    fex
    fex ~/projects
    fex ./Cargo.toml
";

fn main() -> Result<()> {
    let start = parse_start()?;
    let mut settings = Settings::load();
    let mut app = App::new(start).context("cannot open starting folder")?;
    app.theme = settings.theme;
    app.settings_original = settings.theme;
    app.keymap = settings.keymap.clone();
    app.set_sort(settings.sort);

    // Probe the terminal before entering raw/alternate mode or reading events.
    // A short timeout keeps startup snappy on terminals that do not answer;
    // they still get the coloured Unicode half-block fallback.
    let query = QueryStdioOptions {
        timeout_ms: 350,
        kitty_shared_memory_object: None,
        ..QueryStdioOptions::default()
    };
    app.picker = Picker::from_query_stdio_with_options(query)
        .map(|(picker, _)| picker)
        .unwrap_or_else(|_| Picker::halfblocks());

    let mut terminal = ratatui::init();
    let previous_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = execute!(io::stdout(), DisableMouseCapture);
        previous_hook(info);
    }));
    let _ = execute!(io::stdout(), EnableMouseCapture);
    let result = run(&mut terminal, &mut app, &mut settings);
    let _ = execute!(io::stdout(), DisableMouseCapture);
    ratatui::restore();
    result
}

fn parse_start() -> Result<PathBuf> {
    let mut args = env::args_os().skip(1);
    let first: Option<OsString> = args.next();

    if let Some(arg) = &first {
        let flag = arg.to_string_lossy();
        if flag == "--help" || flag == "-h" {
            print!("{HELP}");
            std::process::exit(0);
        }
        if flag == "--version" || flag == "-V" {
            println!("fex {}", env!("CARGO_PKG_VERSION"));
            std::process::exit(0);
        }
        if flag.starts_with('-') {
            bail!("unknown option: {flag}\n\n{HELP}");
        }
    }

    if let Some(extra) = args.next() {
        bail!("unexpected argument: {}\n\n{HELP}", extra.to_string_lossy());
    }

    let path = match first {
        Some(arg) => PathBuf::from(arg),
        None => env::current_dir().context("cannot determine current directory")?,
    };

    if path.is_relative() {
        let cwd = env::current_dir().context("cannot determine current directory")?;
        Ok(cwd.join(path))
    } else {
        Ok(path)
    }
}

fn run(terminal: &mut DefaultTerminal, app: &mut App, settings: &mut Settings) -> Result<()> {
    terminal.draw(|frame| ui::render(frame, app))?;

    loop {
        match event::read()? {
            Event::Key(key) if matches!(key.kind, KeyEventKind::Press | KeyEventKind::Repeat) => {
                app.on_key(key);
            }
            Event::Mouse(mouse) => app.on_mouse(mouse),
            _ => {}
        }

        if app.settings_dirty {
            // Save the last confirmed theme, never an unconfirmed preview that
            // merely happens to be on screen while shortcuts are being edited.
            settings.theme = app.settings_original;
            settings.keymap = app.keymap.clone();
            settings.sort = app.sort;
            app.settings_dirty = false;
            if let Err(error) = settings.save() {
                app.set_status(
                    format!("Settings changed, but could not be saved: {error}"),
                    StatusKind::Error,
                );
            }
        }

        if app.should_quit {
            break;
        }

        terminal.draw(|frame| ui::render(frame, app))?;
    }

    Ok(())
}
