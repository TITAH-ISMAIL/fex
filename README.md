# fex

A small, polished, GUI-flavoured file explorer for the terminal, written in Rust.

`fex` keeps the feature set deliberately tight while feeling like a desktop file
manager in the terminal: a toolbar, clickable breadcrumb address bar, Places
sidebar, inline preview, tabs, browsing history, multi-selection, context menu,
sorting, inline dialogs, switchable colour themes and fully remappable keyboard
shortcuts. No plugins, no fuss.

> **Fonts:** icons are Nerd Font glyphs. Use a Nerd Font patched monospace font
> in your terminal (for example JetBrainsMono Nerd Font, FiraCode Nerd Font or
> Iosevka Nerd Font) so folder, file-type, drive and toolbar icons render
> correctly.

## Screenshots

![fex running in kitty, showing the Places sidebar, file list and preview pane](screenshots/screenshot-2026-12-19_19-36-27.png)

```text
 fex   Back   Forward   Up   Home   Refresh   New tab   Theme        4 items
 /tmp/projects/fex/src  ui.rs
╭─ Places ───────╮ ╭─ Files ──────────────────────────────╮ ╭─ Preview ─────────────────────────╮
│  Home         │ │   Name                   Size Modified│ │  main.rs                       │
│  Desktop      │ │ ▌  main.rs            1.2 KB 12:40   │ │ Rust source                      │
│  Documents    │ │    ui.rs             14.8 KB 12:38   │ │                                  │
│  Downloads    │ │    theme.rs           2.1 KB 12:30   │ │ Size      1.2 KB                 │
│  Pictures     │ │    README.md          3.4 KB 12:20   │ │ Modified  2026-12-19 12:40       │
│  Root         │ │                                      │ │ ──────────────────────────────── │
│                │ │                                      │ │  1 │ fn main() -> Result<()> {    │
│                │ │                                      │ │  2 │     let start = ...          │
╰────────────────╯ ╰──────────────────────────────────────╯ ╰──────────────────────────────────╯
 ↑↓ move   ↵ open   ⌫ up   / filter   m actions   . hidden   ? help   q quit
 ● Folder refreshed
```

The **Places sidebar** appears on terminals at least 104 columns wide and 12 rows
tall. It lists your usual folders and, on Linux, mounted partitions under
**Drives** (read from `/proc/mounts`, excluding pseudo filesystems, snap/loop
mounts and duplicates of the root device). The **Preview pane** appears at 90
columns and 16 rows tall. A **tab bar** is shown whenever more than one tab is
open. Narrower terminals get an adapting layout with a full-width file list.

## Features

- **Desktop-style chrome** — top toolbar with Nerd Font icon buttons for Back,
  Forward, Up, Home, Refresh, New tab and Theme settings, a clickable breadcrumb
  address bar, Places sidebar with a **Drives** section for mounted partitions,
  item counter, status line and contextual footer hints.
- **Nerd Font icons** — dedicated glyphs for folders, code, text, documents,
  images, audio, video, archives, executables, symlinks, places, drives and UI
  affordances, with a matching colour for each file kind. Folder icons use a
  dedicated per-theme folder colour (for example purple in Dracula, yellow in
  Gruvbox and Catppuccin, blue in Solarized, frost in Nord), applied consistently
  in the file list and the preview pane.
- **Full mouse support** — click toolbar buttons, breadcrumbs, places, sort
  headers and tabs; click rows to select, double-click to open, right-click for
  the actions menu, middle-click a folder to open it in a new tab, and scroll the
  list with the wheel. Everything also works from the keyboard.
- **Tabs and history** — open, close and switch tabs (`Ctrl+T`, `Ctrl+W`,
  `Ctrl+Tab`, `Alt+1..9`), open a folder in a new tab (`Ctrl+Enter` or
  middle-click), and move through per-tab Back/Forward history with
  `Alt+←`/`Alt+→` or the toolbar.
- **Files and multi-selection** — toggle selection with `Space`, `Ctrl+click`,
  `Shift+click` or `Ctrl+A`. A persistent file clipboard supports copy (`y`),
  cut/move (`x`, `Ctrl+X`), paste (`p`, `Ctrl+V`) and duplicate (`D`, `Ctrl+D`):
  files and folders are copied recursively, symlinks are preserved, collisions
  are auto-renamed (`name (copy).ext`, `name (2).ext`) instead of overwriting,
  cross-device moves fall back to copy + delete, and cut items are marked with a
  scissors icon. Paths can still be copied to the system clipboard (`c`,
  `wl-copy`/`xclip`/`xsel` with an OSC 52 fallback). Create folders (`F7`/`n`),
  create empty files (`N`), rename (`F2`) and delete with confirmation
  (`Delete`).
- **Open with…** — press `o` or choose **Open file with… / Open folder with…**
  from the context menu to open the selected item with an application or
  command of your choice. Arguments and simple quotes/escapes are supported
  (`code --new-window`, `"visual studio code"`, `thunar`); the selected path is
  passed as the final argument. Spawn errors stay inline in the dialog so you
  can correct the command.
- **Open in kitty** — press `K` or choose **Open in kitty** from a folder's
  context menu (or **Open folder in kitty** from the background menu) to launch
  `kitty --directory <folder>`. It opens the selected folder, falling back to
  the current folder when a file is selected or the list is empty. Kitty must
  be on `PATH`; spawn errors appear in the status line.
- **Themes and settings** — press `t`, click the gear button, or pick **Theme
  settings…** from the actions menu. Seven built-in palettes (Tokyo Night,
  Dracula, Gruvbox Dark, Nord, Catppuccin Mocha, Solarized Dark, Solarized
  Light) preview live as you move through the list; `Enter`/`Apply` saves the
  choice and `Esc`/`Cancel` restores the previous theme. The overlay has two
  tabs — **Themes** and **Keyboard shortcuts** — switched with `Tab`/`Shift+Tab`
  or by clicking the tab labels. Both theme and shortcut changes are saved to
  `$XDG_CONFIG_HOME/fex/settings.conf` (or `~/.config/fex/settings.conf`) and
  loaded on the next launch.
- **Remappable keyboard shortcuts** — press `Ctrl+K`, choose **Keyboard
  shortcuts…** from the actions menu, or open Settings and switch to the
  **Keyboard shortcuts** tab. Every explorer command in the main view is
  listed with its keys and can be changed: select an action and press
  `Enter`/`Space` (or click the row), then press the new key combination;
  `Esc` cancels capture. Rebinding to a key used by another action takes it
  over, and if that would leave the other action unbound the two actions swap
  keys. `Delete`/`Backspace` resets the selected action, `R` resets all
  shortcuts, `Ctrl+S` applies and closes. The in-app help overlay, footer hints,
  status messages, context-menu hints and Settings labels all follow the active
  keymap. Modal text-entry keys (typing, `Enter`, `Esc` in prompts) remain
  fixed; `Quit` bindings with `Ctrl` or `Alt` also work globally from dialogs.
- **Context menu** — `m` or right-click opens an actions menu for Open, Open in
  new tab, Open in kitty, Open with…, Copy, Cut, Paste, Duplicate, Rename, Copy
  path, Delete, New folder, New file, Refresh, Theme settings and Keyboard
  shortcuts. Shortcut hints update with your keymap. The menu scrolls to keep
  the highlighted row visible on short terminals.
- **Inline editing and dialogs** — a location bar (`Ctrl+L`, supports `~`,
  absolute and relative paths) that you can also open by clicking the current
  path or blank address-bar space, plus New folder / New file / Rename / Open
  with prompts with validation errors, and a red danger-styled delete
  confirmation.
- **Sorting** — click the Name, Size or Modified headings, press `s` to cycle
  fields (`Name`, `Size`, `Modified`, `Created`, `Accessed`, `Type`) and `S` to
  reverse direction, or pick any field plus **Reverse sort order** from the
  actions menu. Folders always stay first, and the chosen field and direction
  persist in `settings.conf`.
- **Inline previews** — metadata plus a numbered text/code preview for files
  (first 64 KiB and 300 lines), or a folder summary with a peek at its contents.
  Images (PNG, JPEG, GIF first frame, WebP, BMP, TIFF, ICO, PNM; also via
  symlinks with an image extension) are decoded and scaled to fit the Preview
  pane (`Pixels` fact shows their dimensions). When the terminal advertises
  Kitty, Sixel or iTerm2 graphics at startup, that protocol is used; otherwise
  images render as coloured Unicode half-blocks, centred and aspect-correct,
  so they work in any true-colour terminal. Unsupported or corrupt files show
  a readable decode note instead of failing silently.
- **Live filter** — press `/`, type to narrow the list, `Enter` to keep it,
  `Esc` to cancel, and `Esc` again to clear an applied filter.
- **Global search** — press `Ctrl+F` or click the `⌕ Search` field on the
  right side of the address bar to search every subfolder of the current
  folder recursively (case-insensitive, up to 300 matches, symlinked folders
  not followed). Move with arrows or the mouse, `Enter` or click opens the
  selected result, `Esc` closes, and `Ctrl+U` clears the query. Relative paths
  are shown next to each hit.
- **Hidden files** — toggle dotfiles with `.`.
- **Open with the system default app** — `Enter` on a file launches it with
  `xdg-open` (Linux/BSD), `open` (macOS), or `start` (Windows). Use `o` for a
  specific application or command (works for folders too).
- **Help overlay** — press `?` (or your rebound Help key) for the full key map,
  generated from the active keymap.
- **Resilient terminal handling** — raw mode, mouse capture and the alternate
  screen are restored on exit or panic; tiny terminals and resizes are handled
  gracefully.

## Run

```bash
# from this directory
cargo run --release

# or open a specific folder / file
cargo run --release -- ~/projects
cargo run --release -- ./Cargo.toml
```

Or build a binary and put it on your `PATH`:

```bash
cargo build --release
install -Dm755 target/release/fex ~/.local/bin/fex
fex ~/Downloads
```

Requires Rust 1.88+ (edition 2024).

## Keys

| Key | Action |
| --- | --- |
| `j` / `k` or `↓` / `↑` | Move selection |
| `g` / `G` or `Home` / `End` | Jump to first / last item |
| `PgUp` / `PgDn` | Move by a page |
| `Enter`, `l`, or `→` | Enter folder, or open file with default app |
| `o` | Open selected file or folder with a chosen app or command |
| `K` | Open selected/current folder in kitty |
| `Backspace`, `h`, or `←` | Go to parent folder |
| `Alt+←` / `Alt+→` | Back / forward in history |
| `Alt+↑` / `Alt+Home` | Parent folder / home folder |
| `r` or `F5` | Refresh folder |
| `Space` | Toggle current item in multi-selection |
| `Ctrl+A` | Select all visible items |
| `y` | Copy selected item(s) to the file clipboard |
| `x` or `Ctrl+X` | Cut selected item(s) (move on paste) |
| `p` or `Ctrl+V` | Paste the file clipboard into the current folder |
| `D` or `Ctrl+D` | Duplicate selected item(s) in the current folder |
| `c` | Copy selected path(s) to the system clipboard |
| `F2` | Rename selected item |
| `F7` or `n` | New folder |
| `N` | New empty file |
| `Delete` | Delete selected item(s), with confirmation |
| `m` | Open actions menu for the current item |
| `t` | Open theme settings (live preview) |
| `Ctrl+K` | Open Settings directly on the Keyboard shortcuts tab |
| `s` / `S` | Cycle sort field / reverse sort direction |
| `/` | Filter current folder (live, case-insensitive) |
| `Ctrl+F` | Global search across all subfolders of the current folder |
| Click current path / address bar | Edit the path in the location field |
| Click `⌕ Search` field | Open global search |
| `Enter` / `Esc` in filter | Apply / cancel typing |
| `Ctrl+U` | Clear the input in filter, location and prompt fields |
| `.` | Toggle hidden files |
| `Ctrl+L` | Edit location (`~`, absolute or relative path) |
| `Ctrl+T` / `Ctrl+W` | New tab / close tab |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Next / previous tab |
| `Ctrl+PgDn` / `Ctrl+PgUp` | Next / previous tab |
| `Alt+1` … `Alt+9` | Switch directly to a tab |
| `Ctrl+Enter` | Open selected folder in a new tab |
| `Esc` | Clear selection / applied filter, close menu, dialog or help |
| `?` | Toggle help overlay |
| `q` or `Ctrl+C` | Quit |

These are the default bindings. Every action in the table (apart from fixed
modal text-entry keys such as `Enter`/`Esc` inside prompts, filter typing and
dialog controls) can be rebound from **Settings → Keyboard shortcuts**; see
below.

In Settings, `Tab`/`Shift+Tab` switch between the **Themes** and **Keyboard
shortcuts** tabs.

In theme settings: `↑`/`↓` or `j`/`k` preview themes, `Home`/`End` or
`g`/`G` jump, `1`–`7` pick a theme directly, `Enter`/`Space` or `l`/`→`
applies and saves, and `Esc`/`q` cancels and restores the previous theme.

In keyboard shortcuts: `↑`/`↓` or `k`/`j` move through actions (`Home`/`End`,
`g`/`G` and `PgUp`/`PgDn` also work), `Enter`/`Space` or `→` starts capturing
a new binding, `Esc` cancels capture, `Delete`/`Backspace` resets the selected
action to its defaults, `R` resets every action, `Ctrl+S` applies and closes,
and `Esc`/`q` cancels theme preview and closes (saved shortcut changes remain).

### Configuration

Settings are stored as a plain text file and updated whenever you apply a theme
or remap/reset a shortcut:

```ini
# fex settings
# theme: tokyo-night, dracula, gruvbox-dark, nord,
#        catppuccin-mocha, solarized-dark, solarized-light
theme=dracula
# key.<action>=<key>[,<key>...] — only remapped actions are stored
key.help=ctrl+h,f1
key.quit=ctrl+q
```

Location: `$XDG_CONFIG_HOME/fex/settings.conf`, falling back to
`~/.config/fex/settings.conf`. Missing, unreadable or unknown theme values fall
back to Tokyo Night. No config file is required to use `fex`.

Shortcut overrides use stable action IDs (`help`, `copy`, `quit`, `tab-1`,
`new-folder`, `open-with`, etc.) and key tokens joined with `,`. Tokens are
case-sensitive for plain characters (`s` and `S` are different defaults), with
modifier prefixes `ctrl+`, `alt+` and `shift+`; supported key names include
`enter`, `esc`, `tab`, `backtab`, `space`, `comma`, `plus`, `up`, `down`,
`left`, `right`, `home`, `end`, `pageup`, `pagedown`, `backspace`, `delete`,
`insert`, `f1`–`f24`. An empty value (`key.help=`) leaves that action unbound;
malformed lines are ignored and fall back to the defaults. Bindings shown in
the generated config use canonical tokens (`ctrl+tab`, `shift+tab` for
BackTab, uppercase for shifted characters).

Only actions that differ from their defaults are written. To change a binding
you do not need to edit the file by hand — use the Settings overlay. Rebinding
to a key owned by another action takes it from that action; if the other
action would be left with no keys, it receives the old bindings of the action
you are editing. Resetting a single action restores only that action's default
keys, while `R` restores every action.

### Theme and shortcut settings

Click the gear **Theme** toolbar button, press `t`, or choose **Theme
settings…** in the actions menu. The overlay opens on the **Themes** tab and
lists all themes with a checkmark for the active one and four palette swatches
for each (including the theme's dedicated folder colour). The whole interface
updates live while you move the selection. Mouse: click a theme row to preview
it, then click **Apply** to save or **Cancel** to restore. Numbers `1`–`7`
select in list order, which also works when the list is scrolled on a short
terminal.

The **Keyboard shortcuts** tab lists every remappable action and its current
keys. Click a row (or select it with the keyboard and press `Enter`/`Space`) to
capture a new binding; the status line above the buttons explains conflicts and
resets. Use `Tab`/`Shift+Tab` or click the tab labels to switch sections. See
[Configuration](#configuration) for the on-disk format.

### Mouse

| Input | Action |
| --- | --- |
| Left-click toolbar button | Back, Forward, Up, Home, Refresh, New tab, Theme |
| Left-click breadcrumb / place | Navigate to that folder (current path edits it) |
| Left-click Search field | Open global search |
| Left-click tab / `×` | Switch to / close that tab |
| Left-click column heading | Sort by that column (again to reverse) |
| Left-click row | Select; `Ctrl` toggles, `Shift` selects a range |
| Double-click row | Enter folder or open file |
| Right-click row or empty list | Open context menu at pointer |
| Middle-click folder | Open it in a new tab |
| Click dialog button | Confirm or cancel the dialog |
| Click Settings tab | Switch between Themes and Keyboard shortcuts |
| Click theme row / Apply / Cancel | Preview, save or revert a theme |
| Click shortcut row | Select it and start capturing a new binding |
| Mouse wheel over list | Scroll selection by three rows |

## How it is put together

```text
src/
├── main.rs      terminal setup, mouse capture, argument parsing, event loop, config sync
├── app.rs       tabs, history, selection, dialogs, menu, clipboard, settings/theme/key input
├── entry.rs     entry metadata, file classification, sorting
├── keymap.rs    actions, key chords, defaults, rebinding/conflicts and config tokens
├── preview.rs   text / folder / binary / decoded image preview building
├── format.rs    size, date, path and width-aware text helpers
├── settings.rs  settings.conf load/save (theme and key overrides) and parsing
├── theme.rs     7 palettes (Tokyo Night default), folder colours and file-kind colors
└── ui.rs        all ratatui rendering: chrome, sidebar, list, preview, overlays
```

- **State** (`App`) owns tabs (each with its own folder, filter, selection,
  multi-selection, preview and Back/Forward stacks), sorting, view options,
  status, file clipboard, active dialog/menu/settings tab, theme preview,
  shortcut-capture state, and a `Hits` map of clickable screen regions. File
  operations copy directory trees recursively, recreate symlinks, pick
  collision-free names, and fall back to copy + delete when a move crosses
  filesystems. On Linux, mounted partitions are discovered from `/proc/mounts`
  with mount path escapes decoded and real `/dev/*` devices deduplicated. `o`
  parses a small shell-like command line (quotes and backslash escapes, no shell
  interpolation) and appends the selected path. The app also owns the terminal
  image `Picker` probed once at startup; image previews keep their lazily
  encoded protocol state between frames.
- **Keymap** (`keymap.rs`) maps normalized `KeyChord`s to `Action`s. Shift is
  folded into character keys (so `S` and `Ctrl+Shift+S` normalize to `S` and
  `Ctrl+S`), BackTab is represented as Shift+Tab, and Ctrl/Alt-modified Quit
  bindings are handled globally from every mode. Rebinding moves a key from its
  previous owner, swapping the edited action's old keys when the owner would
  otherwise be left empty. Config tokens are canonical and round-trip through
  `settings.rs`.
- **Themes** are a palette struct swapped at render time via a thread-local
  active theme; every UI helper reads colours from the active palette. Folder
  icons use a dedicated `folder` palette colour in the list and preview, and
  each row in the settings overlay previews its own palette's swatches.
  `settings.rs` reads/writes `theme=` and `key.<action>=` lines, falling back
  safely for missing, malformed or unknown entries.
- **Rendering** is a function of that state plus `&mut App` for layout state
  (table scroll offset, measured viewport height used by PgUp/PgDn, and the hit
  boxes recorded during each frame so mouse clicks map exactly to what was
  drawn). Help, footer, status and context-menu shortcut hints are generated
  from the active keymap. Image previews ask the picker for a fitted cell size,
  centre that rectangle in the preview body, clear leftover text, and render
  through the terminal's stateful image widget. The actions menu, theme list
  and shortcut list scroll to keep the selection visible when vertical space
  is tight.
- **Overlays** (help, actions menu, New folder / New file / Rename / Open with
  prompts, delete confirmation, and the Settings overlay with Themes and
  Keyboard shortcuts tabs) are centered popups with recorded button/tab/row
  rectangles, so mouse and keyboard paths share the same actions.
- **File types** are inferred from extensions for glyphs and labels; image
  contents are sniffed and decoded with format-appropriate decoders, text
  previews are validated as UTF-8 and rejected when they look binary; sorting
  keeps folders first and compares names case-insensitively.
- A deliberately small dependency set: `ratatui` with its crossterm backend
  (UI, input, terminal control), `ratatui-image` (terminal image protocol
  detection and rendering, pinned to the release compatible with ratatui 0.30),
  `image` with only the decoders used by previews, `chrono` (local dates),
  `unicode-width` (accurate truncation and alignment), and `anyhow` (startup
  errors). No async runtime, no config crate, and no system graphics/chafa
  library — the half-block fallback is pure Rust.

## Brainstorming: what could come next

Implemented in this round alongside the requested features:

- Theme settings with live preview, palette swatches, seven themes and config
  persistence.
- Distinct per-theme folder-icon colours, so changing from Tokyo Night to
  Dracula (purple folders), Gruvbox/Catppuccin (yellow folders), Solarized (blue
  folders) and so on is immediately visible in the list and preview.
- A full keyboard shortcut editor with capture, conflict handling, per-action
  and global reset, mouse support, Settings tabs, persistence, and dynamic help,
  footer, status and context-menu hints.
- Inline image previews with protocol detection, aspect-correct scaling,
  half-block fallback, dimension metadata and readable decode errors.
- New empty file (`N`) and **Open with…** (`o`) for both files and folders,
  with quote-aware command parsing and inline spawn errors.
- **Open in kitty** (`K` and context-menu entries) to launch
  `kitty --directory <folder>` for the selected or current folder.
- Theme toolbar button, context-menu entries, and scrollable menu/settings
  overlays so short terminals stay usable.
- Background reaping for launched applications so `fex` does not leave zombie
  processes.

Good next steps, roughly in order of impact:

1. **Command palette** (`Ctrl+P` / `:`) that searches actions, places and recent
   folders — makes every feature discoverable without memorising keys.
2. **More configurable settings** in the same overlay: default hidden-file
   visibility, default sort field/direction, preview on/off, icon style and an
   "open with" app presets list.
3. **Bookmarks and recent folders** persisted in config (pin any folder to a
   Places section, reopen last folder on launch).
4. **Tabs polish**: reorder tabs by dragging, restore tabs between sessions,
   rename tabs, duplicate tab, close-others.
5. **Transfer feedback**: progress/cancel for large recursive copies, overwrite
   vs skip prompt, undo for move/rename, and true trash support
   (`gio trash`/XDG trash) instead of permanent delete.
6. **Richer previews**: syntax-highlighted code with the active theme, animated
   GIF/WebP playback, EXIF orientation/rotation and zoom for images, archive
   listing, and Markdown rendering.
7. **Recursive search and filter** (`Ctrl+F`): walk subdirectories with glob or
   fuzzy matching, show match paths and jump to the containing folder.
8. **Batch rename** with pattern preview, plus permissions/owner editing in a
   properties dialog.
9. **User themes**: load custom palette files from the config folder, import
   common terminal palettes, and add a high-contrast/colour-blind-safe theme.
10. **Split-pane dual-pane mode** and a file-operation queue for keyboard-driven
    copy/move between two folders.

## Tests

```bash
cargo test
```

The test suite covers sorting and filtering, filter commit/cancel/clear,
entering and leaving folders, history, multi-selection, tabs, copy/cut/paste and
duplicate operations (recursive folders, symlinks, collision renaming,
moving a folder into itself), New folder / New file / rename / delete flows,
Open with command parsing, spawn error handling and prompt rendering, Open in
kitty command building/target selection and error handling, location bar
errors, context menu actions, theme preview/apply/cancel and persistence
parsing, per-theme folder-icon colours in list and preview rendering, keymap
defaults/token round-trips/rebinding conflicts/swaps/resets and settings
round-trips, shortcut capture and global-quit behaviour, dynamic help/footer/
context-menu hints, base64/OSC 52 clipboard encoding, previews, boundary
navigation, image decoding/dimensions/errors/symlink previews and coloured
half-block rendering in the preview pane, mouse hit-testing for toolbar,
breadcrumbs, places, sort headers, rows, tabs, menu, Settings tabs and shortcut
rows, theme rows and dialogs, scrolling at short heights, and rendering at
several terminal sizes including filter, help, settings and dialog modes.
