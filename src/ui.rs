use std::path::{Component, Path, PathBuf};

use image::imageops::FilterType;
use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyModifiers};
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Block, BorderType, Cell, Clear, Paragraph, Row, Table, Wrap};
use ratatui_image::picker::Picker;
use ratatui_image::{Resize, StatefulImage};
use unicode_width::UnicodeWidthStr;

use crate::app::{
    App, DialogButton, Hits, MenuAction, MenuState, Mode, PlaceKind, PromptKind, SettingsSection,
    StatusKind, ToolbarAction,
};
use crate::entry::{Entry, SortField};
use crate::format::{pad_right, short_modified, truncate_left, truncate_right};
use crate::keymap::{Action, KeyChord, Keymap};
use crate::preview::{ImagePreview, Preview, PreviewBody};
use crate::theme::{self, Theme, colors, kind_color, kind_style};

const MIN_WIDTH: u16 = 36;
const MIN_HEIGHT: u16 = 9;
const PREVIEW_MIN_WIDTH: u16 = 90;
const PREVIEW_MIN_HEIGHT: u16 = 16;
const SIDEBAR_WIDTH: u16 = 16;
const SIDEBAR_MIN_WIDTH: u16 = 104;
const SIDEBAR_MIN_HEIGHT: u16 = 12;

pub fn render(frame: &mut Frame, app: &mut App) {
    let area = frame.area();
    theme::set_theme(app.theme);
    app.hits.clear();
    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        render_too_small(frame, area);
        return;
    }

    let show_tabs = app.tabs.len() > 1;
    let header_height = if show_tabs { 3 } else { 2 };
    let [header_area, body_area, footer_area] = Layout::vertical([
        Constraint::Length(header_height),
        Constraint::Min(5),
        Constraint::Length(2),
    ])
    .areas(area);

    render_header(frame, app, header_area, show_tabs);

    let show_sidebar = area.width >= SIDEBAR_MIN_WIDTH && area.height >= SIDEBAR_MIN_HEIGHT;
    let show_preview = area.width >= PREVIEW_MIN_WIDTH && area.height >= PREVIEW_MIN_HEIGHT;

    let mut constraints = Vec::new();
    if show_sidebar {
        constraints.push(Constraint::Length(SIDEBAR_WIDTH));
    }
    if show_preview {
        constraints.push(Constraint::Fill(56));
        constraints.push(Constraint::Fill(44));
    } else {
        constraints.push(Constraint::Fill(1));
    }
    let chunks: Vec<Rect> = Layout::horizontal(constraints)
        .spacing(1)
        .split(body_area)
        .to_vec();

    let mut chunk_index = 0;
    if show_sidebar {
        let sidebar_area = chunks[chunk_index];
        chunk_index += 1;
        render_sidebar(frame, app, sidebar_area);
    }
    let list_area = chunks[chunk_index];
    chunk_index += 1;
    render_list(frame, app, list_area);
    if show_preview {
        let preview_area = chunks[chunk_index];
        app.hits.preview_area = preview_area;
        render_preview(frame, app, preview_area);
    }

    render_footer(frame, app, footer_area);

    match app.mode {
        Mode::Help => render_help(frame, area, &app.keymap),
        Mode::Menu => render_menu(frame, app, area),
        Mode::Search => render_search_results(frame, app, area),
        Mode::Prompt(kind) => render_prompt(frame, app, kind, area),
        Mode::Confirm(_) => render_confirm(frame, app, area),
        Mode::Settings => render_settings(frame, app, area),
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// Header: tabs, toolbar and address bar
// ---------------------------------------------------------------------------

fn render_header(frame: &mut Frame, app: &mut App, area: Rect, show_tabs: bool) {
    if show_tabs {
        let [tabs_area, toolbar_area, address_area] =
            Layout::vertical([Constraint::Length(1); 3]).areas(area);
        render_tabs(frame, app, tabs_area);
        render_toolbar(frame, app, toolbar_area);
        render_address_bar(frame, app, address_area);
    } else {
        let [toolbar_area, address_area] = Layout::vertical([Constraint::Length(1); 2]).areas(area);
        render_toolbar(frame, app, toolbar_area);
        render_address_bar(frame, app, address_area);
    }
}

fn render_tabs(frame: &mut Frame, app: &mut App, area: Rect) {
    frame.render_widget(
        Block::default().style(Style::default().bg(colors().header_bg)),
        area,
    );
    if area.width < 4 || area.height == 0 {
        return;
    }

    let home = app.home.as_deref();
    let active = app.active_tab;
    let labels: Vec<(String, u16, u16)> = app
        .tabs
        .iter()
        .enumerate()
        .map(|(index, tab)| {
            let title = truncate_right(&tab.title(home), 16);
            let label = format!(" {} {} ", index + 1, title);
            let label_width = UnicodeWidthStr::width(label.as_str()) as u16;
            (label, label_width, label_width + 2)
        })
        .collect();

    let budget = area.width.saturating_sub(2) as usize;
    let mut start = 0usize;
    while start < active && start + 1 < labels.len() {
        let used: usize = labels[start..=active]
            .iter()
            .map(|(_, _, width)| *width as usize + 1)
            .sum();
        if used <= budget {
            break;
        }
        start += 1;
    }

    let end = area.right().saturating_sub(1);
    let mut x = area.x + 1;
    let hits = &mut app.hits;
    for (index, (label, label_width, total_width)) in labels.iter().enumerate().skip(start) {
        if x.saturating_add(*total_width) > end {
            break;
        }
        let is_active = index == active;
        let (label_style, close_style, background) = if is_active {
            (
                Style::default()
                    .fg(colors().select_fg)
                    .bg(colors().select_bg)
                    .add_modifier(Modifier::BOLD),
                Style::default()
                    .fg(colors().accent_soft)
                    .bg(colors().select_bg)
                    .add_modifier(Modifier::BOLD),
                colors().select_bg,
            )
        } else {
            (
                Style::default().fg(colors().text_soft).bg(colors().chip_bg),
                Style::default().fg(colors().muted).bg(colors().chip_bg),
                colors().chip_bg,
            )
        };
        let tab_rect = Rect::new(x, area.y, *total_width, 1);
        let line = Line::from(vec![
            Span::styled(label.clone(), label_style),
            Span::styled("× ", close_style),
        ]);
        frame.render_widget(
            Paragraph::new(line).style(Style::default().bg(background)),
            tab_rect,
        );
        hits.tabs
            .push((Rect::new(x, area.y, *label_width, 1), index));
        hits.tab_close
            .push((Rect::new(x + *label_width, area.y, 2, 1), index));
        x = x.saturating_add(*total_width + 1);
    }
}

fn render_toolbar(frame: &mut Frame, app: &mut App, area: Rect) {
    frame.render_widget(
        Block::default().style(Style::default().bg(colors().header_bg)),
        area,
    );
    if area.width == 0 || area.height == 0 {
        return;
    }

    let count = item_count_label(app);
    let count_width = UnicodeWidthStr::width(count.as_str()) as u16;
    let right_width = (count_width + 2).min(area.width);
    let [left_area, right_area] =
        Layout::horizontal([Constraint::Min(0), Constraint::Length(right_width)]).areas(area);

    let badge_width = 5.min(left_area.width);
    if badge_width > 0 {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                truncate_right(" fex ", badge_width as usize),
                Style::default()
                    .fg(colors().on_accent)
                    .bg(colors().accent)
                    .add_modifier(Modifier::BOLD),
            ))),
            Rect::new(left_area.x, left_area.y, badge_width, 1),
        );
    }

    let active = app.active();
    let can_back = !active.back.is_empty();
    let can_forward = !active.forward.is_empty();
    let can_up = active.cwd.parent().is_some();
    let can_home = app.home.as_ref().is_some_and(|home| active.cwd != *home);
    let filtered = !active.filter.is_empty();

    let buttons: [(ToolbarAction, &str, &str, bool); 7] = [
        (ToolbarAction::Back, "\u{f060}", "Back", can_back),
        (ToolbarAction::Forward, "\u{f061}", "Forward", can_forward),
        (ToolbarAction::Up, "\u{f062}", "Up", can_up),
        (ToolbarAction::Home, "\u{f015}", "Home", can_home),
        (ToolbarAction::Refresh, "\u{f021}", "Refresh", true),
        (ToolbarAction::NewTab, "\u{f067}", "New tab", true),
        (ToolbarAction::Settings, "\u{f013}", "Theme", true),
    ];
    let expanded = area.width >= 88;
    let mut x = left_area.x.saturating_add(badge_width + 1);
    let hits = &mut app.hits;
    for (action, icon, label, enabled) in buttons {
        let text = if expanded {
            format!(" {icon} {label} ")
        } else {
            format!(" {icon} ")
        };
        let width = UnicodeWidthStr::width(text.as_str()) as u16;
        if x.saturating_add(width) > left_area.right() {
            break;
        }
        let style = if enabled {
            Style::default().fg(colors().text).bg(colors().button_bg)
        } else {
            Style::default().fg(colors().subtle).bg(colors().button_bg)
        };
        let rect = Rect::new(x, area.y, width, 1);
        frame.render_widget(Paragraph::new(Line::from(Span::styled(text, style))), rect);
        hits.toolbar.push((rect, action));
        x = x.saturating_add(width + 1);
    }

    let count_style = if filtered {
        Style::default()
            .fg(colors().accent)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(colors().muted)
    };
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(format!("{count}  "), count_style)))
            .alignment(Alignment::Right),
        right_area,
    );
}

fn item_count_label(app: &App) -> String {
    let tab = app.active();
    let visible = tab.visible.len();
    let total = tab.all_entries.len();
    let filtered = !tab.filter.is_empty();
    let noun = if filtered || total != 1 {
        "items"
    } else {
        "item"
    };
    if filtered {
        format!("{visible} / {total} {noun}")
    } else {
        format!("{total} {noun}")
    }
}

fn render_address_bar(frame: &mut Frame, app: &mut App, area: Rect) {
    frame.render_widget(
        Block::default().style(Style::default().bg(colors().address_bg)),
        area,
    );
    if area.width == 0 || area.height == 0 {
        return;
    }

    if app.mode == Mode::Location {
        let edited = app.input.clone();
        let prefix = "/ ";
        let prefix_width = UnicodeWidthStr::width(prefix);
        let budget = (area.width as usize).saturating_sub(2 + prefix_width + 1);
        let shown = truncate_left(&edited, budget.max(1));
        let line = Line::from(vec![
            Span::raw(" "),
            Span::styled(
                prefix,
                Style::default()
                    .fg(colors().accent)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(shown, Style::default().fg(colors().text)),
            Span::styled(
                " ",
                Style::default()
                    .fg(colors().address_bg)
                    .bg(colors().accent_soft),
            ),
        ]);
        frame.render_widget(
            Paragraph::new(line).style(Style::default().bg(colors().address_bg)),
            area,
        );
        return;
    }

    if app.mode == Mode::Search {
        let query = app.search_query.clone();
        let prefix = "\u{f002} ";
        let prefix_width = UnicodeWidthStr::width(prefix);
        let budget = (area.width as usize).saturating_sub(2 + prefix_width + 1);
        let (shown, query_style) = if query.is_empty() {
            (
                truncate_right("Search all subfolders…", budget.max(1)),
                Style::default().fg(colors().muted),
            )
        } else {
            (
                truncate_left(&query, budget.max(1)),
                Style::default().fg(colors().text),
            )
        };
        let line = Line::from(vec![
            Span::raw(" "),
            Span::styled(
                prefix,
                Style::default()
                    .fg(colors().accent)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(shown, query_style),
            Span::styled(
                " ",
                Style::default()
                    .fg(colors().address_bg)
                    .bg(colors().accent_soft),
            ),
        ]);
        frame.render_widget(
            Paragraph::new(line).style(Style::default().bg(colors().address_bg)),
            area,
        );
        return;
    }

    let segments = breadcrumb_segments(app.cwd(), app.home.as_deref());
    if segments.is_empty() || area.width < 6 {
        return;
    }
    let n = segments.len();
    let mut labels: Vec<String> = segments.iter().map(|(label, _)| label.clone()).collect();

    const SEP_WIDTH: usize = 3;
    const CRUMB_SEPARATOR: &str = " \u{f105} ";
    let search_label = if area.width >= 46 {
        " \u{f002} Search "
    } else {
        " \u{f002} "
    };
    let search_width = UnicodeWidthStr::width(search_label) as u16;
    let search_rect = Rect::new(
        area.right().saturating_sub(search_width),
        area.y,
        search_width,
        1,
    );
    app.hits.address_bar = area;
    app.hits.search_field = Some(search_rect);
    let available = area.width.saturating_sub(2 + search_width + 1) as usize;
    let chip_width = |label: &str| UnicodeWidthStr::width(label) + 2;
    let suffix_width = |from: usize, ellipsis: bool| -> usize {
        let chips: usize = labels[from..].iter().map(|label| chip_width(label)).sum();
        let separators = SEP_WIDTH * (n - from - 1);
        let lead = if ellipsis {
            chip_width("…") + SEP_WIDTH
        } else {
            0
        };
        lead + chips + separators
    };

    let start = (0..n).find(|&candidate| suffix_width(candidate, candidate > 0) <= available);
    let hits = &mut app.hits;
    let mut x = area.x + 1;

    let current_style = Style::default()
        .fg(colors().on_accent)
        .bg(colors().accent_soft)
        .add_modifier(Modifier::BOLD);
    let chip_style = Style::default().fg(colors().text_soft).bg(colors().chip_bg);

    if let Some(start) = start {
        if start > 0 {
            frame.render_widget(
                Paragraph::new(Line::from(Span::styled(
                    " … ",
                    Style::default().fg(colors().muted).bg(colors().chip_bg),
                ))),
                Rect::new(x, area.y, 3, 1),
            );
            x += 3;
            frame.render_widget(
                Paragraph::new(Line::from(Span::styled(
                    CRUMB_SEPARATOR,
                    Style::default().fg(colors().subtle).bg(colors().address_bg),
                ))),
                Rect::new(x, area.y, 3, 1),
            );
            x += 3;
        }
        for (index, label) in labels.iter().enumerate().skip(start) {
            if index > start {
                frame.render_widget(
                    Paragraph::new(Line::from(Span::styled(
                        CRUMB_SEPARATOR,
                        Style::default().fg(colors().subtle).bg(colors().address_bg),
                    ))),
                    Rect::new(x, area.y, 3, 1),
                );
                x += 3;
            }
            let is_current = index + 1 == n;
            let width = chip_width(label) as u16;
            let rect = Rect::new(x, area.y, width, 1);
            let text = format!(" {label} ");
            let style = if is_current {
                current_style
            } else {
                chip_style
            };
            frame.render_widget(
                Paragraph::new(Line::from(Span::styled(text, style))).style(Style::default().bg(
                    if is_current {
                        colors().accent_soft
                    } else {
                        colors().chip_bg
                    },
                )),
                rect,
            );
            if let Some((_, path)) = segments.get(index)
                && !is_current
            {
                hits.breadcrumbs.push((rect, path.clone()));
            }
            x += width;
        }
    } else {
        let last = labels.pop().unwrap_or_default();
        let truncated = truncate_right(&last, available.saturating_sub(2).max(1));
        let width = (chip_width(&truncated) as u16).min(area.width.saturating_sub(1));
        let rect = Rect::new(x, area.y, width, 1);
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                format!(" {truncated} "),
                current_style,
            )))
            .style(Style::default().bg(colors().accent_soft)),
            rect,
        );
    }

    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            search_label,
            Style::default().fg(colors().text_soft).bg(colors().chip_bg),
        ))),
        search_rect,
    );
}

fn breadcrumb_segments(path: &Path, home: Option<&Path>) -> Vec<(String, PathBuf)> {
    let mut segments = Vec::new();
    if let Some(home) = home
        && let Ok(rest) = path.strip_prefix(home)
    {
        segments.push(("~".to_string(), home.to_path_buf()));
        let mut current = home.to_path_buf();
        for component in rest.components() {
            if let Component::Normal(part) = component {
                current.push(part);
                segments.push((part.to_string_lossy().into_owned(), current.clone()));
            }
        }
        return segments;
    }

    let mut current = PathBuf::new();
    for component in path.components() {
        match component {
            Component::RootDir => {
                current.push("/");
                segments.push(("/".to_string(), current.clone()));
            }
            Component::Normal(part) => {
                current.push(part);
                segments.push((part.to_string_lossy().into_owned(), current.clone()));
            }
            Component::CurDir => {}
            Component::ParentDir => {
                current.push("..");
                segments.push(("..".to_string(), current.clone()));
            }
            Component::Prefix(prefix) => {
                current.push(prefix.as_os_str());
                segments.push((
                    prefix.as_os_str().to_string_lossy().into_owned(),
                    current.clone(),
                ));
            }
        }
    }
    if segments.is_empty() {
        segments.push((path.to_string_lossy().into_owned(), path.to_path_buf()));
    }
    segments
}

// ---------------------------------------------------------------------------
// Sidebar
// ---------------------------------------------------------------------------

fn render_sidebar(frame: &mut Frame, app: &mut App, area: Rect) {
    app.hits.sidebar_area = area;
    let block = panel_block("Places");
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.width < 4 || inner.height == 0 {
        return;
    }

    let places = app.places.clone();
    let cwd = app.cwd().to_path_buf();
    let active_place = places
        .iter()
        .enumerate()
        .filter(|(_, place)| {
            place.kind != PlaceKind::Heading && (cwd == place.path || cwd.starts_with(&place.path))
        })
        .max_by_key(|(_, place)| place.path.as_os_str().len())
        .map(|(index, _)| index);
    let hits = &mut app.hits;

    for (index, place) in places.iter().enumerate() {
        let y = inner.y + index as u16;
        if y >= inner.bottom() {
            break;
        }
        let row_rect = Rect::new(inner.x, y, inner.width, 1);
        if place.kind == PlaceKind::Heading {
            let line = Line::from(Span::styled(
                format!(" {} ", place.label.to_uppercase()),
                Style::default()
                    .fg(colors().muted)
                    .add_modifier(Modifier::BOLD),
            ));
            frame.render_widget(Paragraph::new(line), row_rect);
            continue;
        }
        let active = active_place == Some(index);
        let icon_color = if active {
            colors().accent_soft
        } else {
            place_color(&place.label)
        };
        let icon_style = Style::default().fg(icon_color).add_modifier(Modifier::BOLD);
        let label_style = if active {
            Style::default()
                .fg(colors().select_fg)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(colors().text_soft)
        };
        let line = Line::from(vec![
            Span::raw(" "),
            Span::styled(format!("{} ", place.icon), icon_style),
            Span::styled(place.label.clone(), label_style),
        ]);
        let row_style = if active {
            Style::default().bg(colors().select_bg)
        } else {
            Style::default()
        };
        frame.render_widget(Paragraph::new(line).style(row_style), row_rect);
        hits.places.push((row_rect, place.path.clone()));
    }
}

fn place_color(label: &str) -> ratatui::style::Color {
    match label {
        "Home" => colors().accent_soft,
        "Desktop" => colors().cyan,
        "Documents" => colors().green,
        "Downloads" => colors().yellow,
        "Pictures" => colors().purple,
        "Root" => colors().muted,
        _ => colors().text_soft,
    }
}

// ---------------------------------------------------------------------------
// File list
// ---------------------------------------------------------------------------

fn render_list(frame: &mut Frame, app: &mut App, area: Rect) {
    let title = {
        let tab = app.active();
        if tab.selected_paths.is_empty() {
            "Files".to_string()
        } else {
            format!("Files · {} selected", tab.selected_paths.len())
        }
    };
    let block = panel_block(&title);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    app.hits.list_area = area;

    let tab_index = app.active_tab;
    let show_hidden = app.show_hidden;
    let sort = app.sort;
    let file_clipboard = app.file_clipboard.clone();
    let hidden_key = app
        .keymap
        .primary_short(Action::ToggleHidden)
        .unwrap_or_else(|| "—".to_string());
    let clear_key = app
        .keymap
        .primary_short(Action::Clear)
        .unwrap_or_else(|| "—".to_string());
    let tab = &mut app.tabs[tab_index];
    let hits = &mut app.hits;

    if inner.width < 8 || inner.height < 2 {
        tab.viewport_rows = 1;
        return;
    }

    // One row for the column headings and one for its bottom margin.
    tab.viewport_rows = inner.height.saturating_sub(2).max(1) as usize;

    if tab.visible.is_empty() {
        tab.table_state.select(None);
        render_empty_list(
            frame,
            &tab.filter,
            show_hidden,
            inner,
            &hidden_key,
            &clear_key,
        );
        return;
    }

    // A little breathing room between the table and the panel border.
    let table_area = Rect {
        x: inner.x + 1,
        y: inner.y,
        width: inner.width.saturating_sub(2),
        height: inner.height,
    };
    if table_area.width < 8 {
        return;
    }

    let table_width = table_area.width as usize;
    let show_size = table_width >= 32;
    let show_modified = table_width >= 46;

    let mut widths = vec![Constraint::Length(2), Constraint::Fill(1)];
    if show_size {
        widths.push(Constraint::Length(8));
    }
    if show_modified {
        widths.push(Constraint::Length(12));
    }

    let columns_available = table_area.width.saturating_sub(2);
    let fixed_columns =
        2u16 + 1 + if show_size { 9 } else { 0 } + if show_modified { 13 } else { 0 };
    let name_fill = columns_available.saturating_sub(fixed_columns);

    let heading_style = |field: SortField| -> Style {
        if sort.field == field {
            Style::default()
                .fg(colors().accent_soft)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(colors().muted)
        }
    };
    let heading_label = |field: SortField, label: &str| -> String {
        if sort.field == field {
            format!(
                "{label} {}",
                if sort.descending {
                    "\u{f0d7}"
                } else {
                    "\u{f0d8}"
                }
            )
        } else {
            label.to_string()
        }
    };
    let name_heading = heading_label(SortField::Name, "Name");
    let size_heading = heading_label(SortField::Size, "Size");
    let modified_heading = heading_label(SortField::Modified, "Modified");
    let mut heading_cells = vec![Cell::from("")];
    heading_cells.push(Cell::from(
        Text::from(name_heading).style(heading_style(SortField::Name)),
    ));
    if show_size {
        heading_cells.push(Cell::from(
            Text::from(size_heading)
                .alignment(Alignment::Right)
                .style(heading_style(SortField::Size)),
        ));
    }
    if show_modified {
        heading_cells.push(Cell::from(
            Text::from(modified_heading).style(heading_style(SortField::Modified)),
        ));
    }
    let header = Row::new(heading_cells).bottom_margin(1);

    let rows: Vec<Row> = {
        let visible = &tab.visible;
        let all_entries = &tab.all_entries;
        let selected_paths = &tab.selected_paths;
        let selected = tab.selected;
        visible
            .iter()
            .enumerate()
            .map(|(row_index, &entry_index)| {
                let entry = &all_entries[entry_index];
                let is_multi = selected_paths.contains(&entry.path);
                let is_cursor = row_index == selected;
                let is_cut = file_clipboard
                    .as_ref()
                    .is_some_and(|clipboard| clipboard.is_cut(&entry.path));
                let mut cells = Vec::with_capacity(4);

                let first_cell = if is_multi {
                    Cell::from(Text::from(Span::styled(
                        "\u{f00c} ",
                        Style::default()
                            .fg(colors().green)
                            .add_modifier(Modifier::BOLD),
                    )))
                } else {
                    Cell::from(Text::from(Span::styled(
                        entry.kind.icon(),
                        kind_style(entry.kind),
                    )))
                };
                cells.push(first_cell);

                let name_style = if is_cut {
                    Style::default()
                        .fg(colors().muted)
                        .add_modifier(Modifier::ITALIC)
                } else if entry.is_dir {
                    Style::default()
                        .fg(colors().text)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(colors().text)
                };
                let mut name_spans = vec![Span::styled(entry.name.clone(), name_style)];
                if is_cut {
                    name_spans.push(Span::styled(" \u{f0c4}", Style::default().fg(colors().red)));
                }
                if entry.is_symlink {
                    name_spans.push(Span::styled(" @", Style::default().fg(colors().subtle)));
                }
                cells.push(Cell::from(Line::from(name_spans)));

                if show_size {
                    let (label, style) = entry_size(entry);
                    cells.push(Cell::from(
                        Text::from(label).alignment(Alignment::Right).style(style),
                    ));
                }
                if show_modified {
                    cells.push(Cell::from(Text::from(Span::styled(
                        short_modified(entry.modified),
                        Style::default().fg(colors().muted),
                    ))));
                }

                let mut row = Row::new(cells);
                if is_multi && !is_cursor {
                    row = row.style(Style::default().bg(colors().multi_bg));
                }
                row
            })
            .collect()
    };

    tab.table_state.select(Some(tab.selected));
    let table = Table::new(rows, widths)
        .header(header)
        .column_spacing(1)
        .row_highlight_style(Style::default().bg(colors().select_bg))
        .highlight_symbol(Line::from(Span::styled(
            "▌ ",
            Style::default()
                .fg(colors().accent)
                .add_modifier(Modifier::BOLD),
        )));

    frame.render_stateful_widget(table, table_area, &mut tab.table_state);

    let offset = tab.table_state.offset();
    let data_y = table_area.y + 2;
    for visible_index in 0..tab.viewport_rows {
        let row_index = offset + visible_index;
        if row_index >= tab.visible.len() {
            break;
        }
        let y = data_y + visible_index as u16;
        if y >= table_area.bottom() {
            break;
        }
        hits.rows
            .push((Rect::new(table_area.x, y, table_area.width, 1), row_index));
    }

    let columns_x = table_area.x + 2;
    let header_y = table_area.y;
    let name_rect = Rect::new(columns_x + 2, header_y, 1 + name_fill, 1);
    hits.headers.push((name_rect, SortField::Name));
    let name_end = columns_x + 3 + name_fill;
    if show_size {
        let size_x = name_end + 1;
        hits.headers
            .push((Rect::new(size_x, header_y, 8, 1), SortField::Size));
        if show_modified {
            let modified_x = size_x + 8 + 1;
            hits.headers
                .push((Rect::new(modified_x, header_y, 12, 1), SortField::Modified));
        }
    } else if show_modified {
        let modified_x = name_end + 1;
        hits.headers
            .push((Rect::new(modified_x, header_y, 12, 1), SortField::Modified));
    }
}

fn entry_size(entry: &Entry) -> (String, Style) {
    if entry.is_dir {
        ("—".to_string(), Style::default().fg(colors().muted))
    } else {
        (
            crate::format::human_size(entry.size),
            Style::default().fg(colors().text_soft),
        )
    }
}

fn render_empty_list(
    frame: &mut Frame,
    filter: &str,
    show_hidden: bool,
    inner: Rect,
    hidden_key: &str,
    clear_key: &str,
) {
    let filtering = !filter.is_empty();
    let symbol = if filtering { "⌕" } else { "∅" };
    let title = if filtering {
        format!("No matches for “{}”", truncate_right(filter, 40))
    } else {
        "This folder is empty".to_string()
    };
    let hint = if filtering {
        format!("Try another filter, or press {clear_key} to clear it")
    } else if show_hidden {
        "There is nothing here yet".to_string()
    } else if hidden_key == "—" {
        "Hidden files are not shown".to_string()
    } else {
        format!("Press {hidden_key} to show hidden files")
    };

    let lines = vec![
        Line::from(Span::styled(
            symbol,
            Style::default()
                .fg(colors().accent)
                .add_modifier(Modifier::BOLD),
        )),
        Line::default(),
        Line::from(Span::styled(title, Style::default().fg(colors().text))),
        Line::from(Span::styled(hint, Style::default().fg(colors().muted))),
    ];
    let height = lines.len() as u16;
    let area = if inner.height >= height {
        Rect {
            x: inner.x,
            y: inner.y + (inner.height - height) / 2,
            width: inner.width,
            height,
        }
    } else {
        inner
    };

    frame.render_widget(
        Paragraph::new(Text::from(lines))
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
        area,
    );
}

// ---------------------------------------------------------------------------
// Preview panel
// ---------------------------------------------------------------------------

fn render_preview(frame: &mut Frame, app: &mut App, area: Rect) {
    let block = panel_block("Preview");
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let active_tab = app.active_tab;
    let Some(preview) = app.tabs[active_tab].preview.as_mut() else {
        render_preview_message(frame, inner, "Nothing selected");
        return;
    };

    if inner.width < 8 || inner.height < 2 {
        return;
    }

    let content = Rect {
        x: inner.x + 1,
        y: inner.y,
        width: inner.width.saturating_sub(2),
        height: inner.height,
    };

    let facts_height = preview.facts.len() as u16;
    let [
        title_area,
        subtitle_area,
        _gap_area,
        facts_area,
        rule_area,
        body_area,
    ] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(facts_height),
        Constraint::Length(1),
        Constraint::Min(0),
    ])
    .areas(content);

    render_preview_title(frame, preview, content.width, title_area);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            truncate_right(&preview.subtitle, content.width as usize),
            Style::default().fg(kind_color(preview.kind)),
        ))),
        subtitle_area,
    );
    render_preview_facts(frame, preview, content.width, facts_area);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            "─".repeat(content.width as usize),
            Style::default().fg(colors().subtle),
        ))),
        rule_area,
    );
    render_preview_body(
        frame,
        &mut preview.body,
        body_area,
        &app.keymap,
        &app.picker,
    );
}

fn render_preview_title(frame: &mut Frame, preview: &Preview, width: u16, area: Rect) {
    let icon_width = UnicodeWidthStr::width(preview.icon);
    let title_width = (width as usize).saturating_sub(icon_width + 1);
    let title = truncate_right(&preview.title, title_width);
    let line = Line::from(vec![
        Span::styled(preview.icon, kind_style(preview.kind)),
        Span::raw(" "),
        Span::styled(
            title,
            Style::default()
                .fg(colors().select_fg)
                .add_modifier(Modifier::BOLD),
        ),
    ]);
    frame.render_widget(Paragraph::new(line), area);
}

fn render_preview_facts(frame: &mut Frame, preview: &Preview, width: u16, area: Rect) {
    if area.height == 0 {
        return;
    }

    let lines: Vec<Line> = preview
        .facts
        .iter()
        .map(|(label, value)| {
            let label = pad_right(label, 9);
            let value_width = (width as usize).saturating_sub(label.len());
            Line::from(vec![
                Span::styled(label, Style::default().fg(colors().muted)),
                Span::styled(
                    truncate_left(value, value_width),
                    Style::default().fg(colors().text_soft),
                ),
            ])
        })
        .collect();
    frame.render_widget(Paragraph::new(Text::from(lines)), area);
}

fn render_preview_body(
    frame: &mut Frame,
    body: &mut PreviewBody,
    area: Rect,
    keymap: &Keymap,
    picker: &Picker,
) {
    if area.height == 0 || area.width == 0 {
        return;
    }

    match body {
        PreviewBody::Text { lines, truncated } => {
            render_text_preview(
                frame,
                lines,
                *truncated,
                area,
                &primary_key(keymap, Action::Open),
            );
        }
        PreviewBody::Names { entries, more } => {
            render_names_preview(frame, entries, *more, area);
        }
        PreviewBody::Image(image) => {
            render_image_preview(frame, image, area, picker);
        }
        PreviewBody::Note(note) => {
            let lines: Vec<Line> = note
                .lines()
                .enumerate()
                .map(|(index, text)| {
                    let style = if index == 0 {
                        Style::default().fg(colors().text_soft)
                    } else {
                        Style::default().fg(colors().muted)
                    };
                    Line::from(Span::styled(text.to_string(), style))
                })
                .collect();
            frame.render_widget(
                Paragraph::new(Text::from(lines)).wrap(Wrap { trim: false }),
                area,
            );
        }
    }
}

fn render_image_preview(frame: &mut Frame, image: &mut ImagePreview, area: Rect, picker: &Picker) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    let resize = Resize::Scale(Some(FilterType::Triangle));
    let protocol = image.protocol(picker);
    let available = area.as_size();
    let fitted = protocol.size_for(resize.clone(), available);
    let width = fitted.width.clamp(1, area.width);
    let height = fitted.height.clamp(1, area.height);
    let target = Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    };

    // Clear the previous preview text under the picture first. Half-blocks
    // overwrite every target cell; graphics protocols skip cells on purpose.
    frame.render_widget(Clear, target);
    frame.render_stateful_widget(
        StatefulImage::<ratatui_image::protocol::StatefulProtocol>::default().resize(resize),
        target,
        protocol,
    );
}

fn render_text_preview(
    frame: &mut Frame,
    lines: &[String],
    truncated: bool,
    area: Rect,
    open_key: &str,
) {
    if lines.is_empty() {
        render_preview_message(frame, area, "This file is empty");
        return;
    }

    let row_budget = area.height as usize;
    let needs_note = truncated || lines.len() > row_budget;
    let text_rows = if needs_note {
        row_budget.saturating_sub(1)
    } else {
        row_budget
    };

    let number_width = lines.len().max(10).to_string().len();
    let mut rendered: Vec<Line> = Vec::new();

    for (index, line) in lines.iter().take(text_rows).enumerate() {
        rendered.push(Line::from(vec![
            Span::styled(
                format!("{:>width$}", index + 1, width = number_width),
                Style::default().fg(colors().subtle),
            ),
            Span::styled(" │ ", Style::default().fg(colors().subtle)),
            Span::styled(line.clone(), Style::default().fg(colors().text_soft)),
        ]));
    }

    if needs_note {
        let remaining = lines.len().saturating_sub(text_rows);
        let note = if remaining > 0 {
            let noun = if remaining == 1 { "line" } else { "lines" };
            format!("… {remaining} more {noun} · {open_key} to open")
        } else {
            format!("… preview truncated · {open_key} to open")
        };
        rendered.push(Line::from(Span::styled(
            note,
            Style::default().fg(colors().muted),
        )));
    }

    frame.render_widget(Paragraph::new(Text::from(rendered)), area);
}

fn render_names_preview(
    frame: &mut Frame,
    entries: &[crate::preview::NamePreview],
    more: usize,
    area: Rect,
) {
    let row_budget = area.height as usize;
    let total = entries.len() + more;
    if total == 0 {
        render_preview_message(frame, area, "This folder is empty");
        return;
    }

    let needs_more = total > row_budget;
    let rows = if needs_more {
        row_budget.saturating_sub(1)
    } else {
        row_budget
    };
    let shown = rows.min(entries.len());

    let mut rendered: Vec<Line> = Vec::new();
    for entry in entries.iter().take(shown) {
        let (icon, icon_color, name_style) = if entry.is_dir {
            (
                "\u{f07b} ",
                colors().folder,
                Style::default()
                    .fg(colors().text)
                    .add_modifier(Modifier::BOLD),
            )
        } else if entry.is_symlink {
            (
                "\u{f0c1} ",
                colors().accent,
                Style::default().fg(colors().text_soft),
            )
        } else {
            (
                "\u{f15b} ",
                colors().muted,
                Style::default().fg(colors().text_soft),
            )
        };
        rendered.push(Line::from(vec![
            Span::styled(icon, Style::default().fg(icon_color)),
            Span::styled(entry.name.clone(), name_style),
        ]));
    }

    if needs_more {
        let remaining = total.saturating_sub(shown);
        let noun = if remaining == 1 { "item" } else { "items" };
        rendered.push(Line::from(Span::styled(
            format!("… {remaining} more {noun}"),
            Style::default().fg(colors().muted),
        )));
    }

    frame.render_widget(Paragraph::new(Text::from(rendered)), area);
}

fn render_preview_message(frame: &mut Frame, area: Rect, message: &str) {
    if area.height == 0 {
        return;
    }
    let row = area.y + area.height.saturating_sub(1) / 2;
    let target = Rect {
        x: area.x,
        y: row,
        width: area.width,
        height: 1,
    };
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            message.to_string(),
            Style::default().fg(colors().muted),
        )))
        .alignment(Alignment::Center),
        target,
    );
}

// ---------------------------------------------------------------------------
// Footer
// ---------------------------------------------------------------------------

fn render_footer(frame: &mut Frame, app: &App, area: Rect) {
    let [top_area, bottom_area] =
        Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).areas(area);

    match app.mode {
        Mode::Filter => {
            let tab = app.active();
            render_filter_input(frame, &tab.filter, top_area);
            render_filter_help(frame, tab.visible.len(), bottom_area);
        }
        Mode::Search => {
            render_search_help(
                frame,
                app.search_results.len(),
                app.search_truncated,
                top_area,
            );
            render_status(frame, app, bottom_area);
        }
        Mode::Location => {
            let full: &[(&str, &str)] = &[
                ("Enter", "go"),
                ("Esc", "cancel"),
                ("Ctrl+U", "clear"),
                ("~", "home folder"),
            ];
            let compact: &[(&str, &str)] = &[("Enter", "go"), ("Esc", "cancel")];
            let hints = if area.width >= 58 { full } else { compact };
            frame.render_widget(Paragraph::new(hints_line(hints)), top_area);
            if let Some(error) = &app.dialog_error {
                render_error_status(frame, error, bottom_area);
            } else {
                render_status(frame, app, bottom_area);
            }
        }
        _ => {
            render_hints(frame, area.width, top_area, &app.keymap);
            render_status(frame, app, bottom_area);
        }
    }
}

fn primary_key(keymap: &Keymap, action: Action) -> String {
    keymap
        .primary_short(action)
        .unwrap_or_else(|| "—".to_string())
}

fn move_hint(keymap: &Keymap) -> String {
    let up = primary_key(keymap, Action::MoveUp);
    let down = primary_key(keymap, Action::MoveDown);
    if UnicodeWidthStr::width(up.as_str()) == 1 && UnicodeWidthStr::width(down.as_str()) == 1 {
        format!("{up}{down}")
    } else {
        format!("{up}/{down}")
    }
}

fn file_action_hint(keymap: &Keymap) -> String {
    [Action::CopyFiles, Action::CutFiles, Action::PasteFiles]
        .into_iter()
        .map(|action| primary_key(keymap, action))
        .collect::<Vec<_>>()
        .join("/")
}

fn render_hints(frame: &mut Frame, width: u16, area: Rect, keymap: &Keymap) {
    type Hint = (String, &'static str);
    let move_keys = move_hint(keymap);
    let open_key = primary_key(keymap, Action::Open);
    let up_key = primary_key(keymap, Action::Parent);
    let filter_key = primary_key(keymap, Action::Filter);
    let actions_key = primary_key(keymap, Action::ActionsMenu);
    let files_key = file_action_hint(keymap);
    let hidden_key = primary_key(keymap, Action::ToggleHidden);
    let help_key = primary_key(keymap, Action::Help);
    let quit_key = primary_key(keymap, Action::Quit);

    let full: Vec<Hint> = vec![
        (move_keys.clone(), "move"),
        (open_key.clone(), "open"),
        (up_key, "up"),
        (filter_key.clone(), "filter"),
        (actions_key.clone(), "actions"),
        (files_key, "copy/cut/paste"),
        (hidden_key, "hidden"),
        (help_key.clone(), "help"),
        (quit_key.clone(), "quit"),
    ];
    let compact: Vec<Hint> = vec![
        (move_keys.clone(), "move"),
        (open_key.clone(), "open"),
        (filter_key, "filter"),
        (actions_key, "actions"),
        (help_key.clone(), "help"),
        (quit_key.clone(), "quit"),
    ];
    let mid: Vec<Hint> = vec![
        (move_keys, "move"),
        (open_key, "open"),
        (help_key.clone(), "help"),
        (quit_key.clone(), "quit"),
    ];
    let tiny: Vec<Hint> = vec![(help_key, "help"), (quit_key, "quit")];

    let budget = width.saturating_sub(1) as usize;
    let hints = [full, compact, mid, tiny.clone()]
        .into_iter()
        .find(|hints| hints_width(hints) <= budget)
        .unwrap_or(tiny);

    frame.render_widget(Paragraph::new(hints_line(&hints)), area);
}

fn hints_width(hints: &[(String, &str)]) -> usize {
    hints
        .iter()
        .map(|(key, desc)| UnicodeWidthStr::width(key.as_str()) + 1 + UnicodeWidthStr::width(*desc))
        .sum::<usize>()
        + hints.len().saturating_sub(1) * 3
}

fn hints_line<S: AsRef<str>>(hints: &[(S, &str)]) -> Line<'static> {
    let key_style = Style::default()
        .fg(colors().accent)
        .add_modifier(Modifier::BOLD);
    let desc_style = Style::default().fg(colors().muted);
    let mut spans = vec![Span::raw(" ")];

    for (index, (key, desc)) in hints.iter().enumerate() {
        if index > 0 {
            spans.push(Span::raw("   "));
        }
        spans.push(Span::styled(key.as_ref().to_string(), key_style));
        spans.push(Span::raw(" "));
        spans.push(Span::styled((*desc).to_string(), desc_style));
    }
    Line::from(spans)
}

fn render_error_status(frame: &mut Frame, text: &str, area: Rect) {
    let max_width = (area.width as usize).saturating_sub(3);
    let line = Line::from(vec![
        Span::raw(" "),
        Span::styled(
            "● ",
            Style::default()
                .fg(colors().red)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            truncate_right(text, max_width),
            Style::default().fg(colors().red),
        ),
    ]);
    frame.render_widget(Paragraph::new(line), area);
}

fn render_status(frame: &mut Frame, app: &App, area: Rect) {
    let max_width = (area.width as usize).saturating_sub(3);
    let mut spans = vec![Span::raw(" ")];
    let tab = app.active();

    if let Some(status) = &app.status {
        let color = match status.kind {
            StatusKind::Info => colors().accent,
            StatusKind::Success => colors().green,
            StatusKind::Error => colors().red,
        };
        let text = truncate_right(&status.text, max_width);
        spans.push(Span::styled(
            "● ",
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(text, Style::default().fg(color)));
    } else if !tab.selected_paths.is_empty() {
        let count = tab.selected_paths.len();
        let noun = if count == 1 { "item" } else { "items" };
        let copy_path = primary_key(&app.keymap, Action::CopyPath);
        let clear = primary_key(&app.keymap, Action::Clear);
        let text = truncate_right(
            &format!("{count} {noun} selected · {copy_path} copy path · {clear} clear"),
            max_width,
        );
        spans.push(Span::styled(
            "● ",
            Style::default()
                .fg(colors().accent)
                .add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(text, Style::default().fg(colors().text_soft)));
    } else if !tab.filter.is_empty() {
        let clear = primary_key(&app.keymap, Action::Clear);
        let text = fit_filter_status(
            &tab.filter,
            tab.visible.len(),
            tab.all_entries.len(),
            max_width,
            &clear,
        );
        spans.push(Span::styled(
            "● ",
            Style::default()
                .fg(colors().accent)
                .add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(text, Style::default().fg(colors().text_soft)));
    } else if let Some(clipboard) = &app.file_clipboard {
        let count = clipboard.paths.len();
        let noun = if count == 1 { "item" } else { "items" };
        let paste = primary_key(&app.keymap, Action::PasteFiles);
        let (color, action) = if clipboard.cut {
            (colors().yellow, format!("cut — {paste} to move"))
        } else {
            (colors().accent, format!("copied — {paste} to paste"))
        };
        let text = truncate_right(&format!("Clipboard: {count} {noun} {action}"), max_width);
        spans.push(Span::styled(
            "● ",
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(text, Style::default().fg(colors().text_soft)));
    } else if app.show_hidden {
        spans.push(Span::styled(
            "● ",
            Style::default()
                .fg(colors().yellow)
                .add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(
            "Hidden files shown",
            Style::default().fg(colors().yellow),
        ));
    }

    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn fit_filter_status(
    query: &str,
    visible: usize,
    total: usize,
    max_width: usize,
    clear_key: &str,
) -> String {
    let full_suffix = format!(" · {visible} of {total} shown · {clear_key} to clear");
    let compact_suffix = format!(" · {visible}/{total} · {clear_key}");
    let prefix = "Filter “";
    let closing = "”";

    let full_fixed = UnicodeWidthStr::width(prefix)
        + UnicodeWidthStr::width(closing)
        + UnicodeWidthStr::width(full_suffix.as_str());
    let (suffix, fixed) = if max_width >= full_fixed + 8 {
        (full_suffix, full_fixed)
    } else {
        let compact_fixed = UnicodeWidthStr::width(prefix)
            + UnicodeWidthStr::width(closing)
            + UnicodeWidthStr::width(compact_suffix.as_str());
        (compact_suffix, compact_fixed)
    };

    let query_budget = max_width.saturating_sub(fixed).max(1);
    let query = truncate_right(query, query_budget);
    format!("{prefix}{query}{closing}{suffix}")
}

fn render_filter_input(frame: &mut Frame, filter: &str, area: Rect) {
    let max_width = (area.width as usize).saturating_sub(5);
    let shown = truncate_left(filter, max_width);
    let line = Line::from(vec![
        Span::raw(" "),
        Span::styled(
            "/ ",
            Style::default()
                .fg(colors().accent)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(shown, Style::default().fg(colors().text)),
        Span::styled(
            " ",
            Style::default().fg(colors().on_accent).bg(colors().text),
        ),
    ]);
    frame.render_widget(Paragraph::new(line), area);
}

fn render_filter_help(frame: &mut Frame, count: usize, area: Rect) {
    let key_style = Style::default()
        .fg(colors().accent)
        .add_modifier(Modifier::BOLD);
    let text_style = Style::default().fg(colors().muted);
    let noun = if count == 1 { "match" } else { "matches" };
    let sep = if area.width < 44 { "  " } else { "   " };

    let mut spans = vec![
        Span::raw(" "),
        Span::styled("Enter", key_style),
        Span::styled(" apply", text_style),
        Span::raw(sep),
        Span::styled("Esc", key_style),
        Span::styled(" cancel", text_style),
    ];
    if area.width >= 58 {
        spans.push(Span::raw(sep));
        spans.push(Span::styled("Ctrl+U", key_style));
        spans.push(Span::styled(" clear", text_style));
    }
    spans.push(Span::raw(sep));
    spans.push(Span::styled(
        format!("{count} {noun}"),
        Style::default().fg(colors().accent),
    ));

    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn render_search_help(frame: &mut Frame, count: usize, truncated: bool, area: Rect) {
    let key_style = Style::default()
        .fg(colors().accent)
        .add_modifier(Modifier::BOLD);
    let text_style = Style::default().fg(colors().muted);
    let noun = if count == 1 { "match" } else { "matches" };
    let plus = if truncated { "+" } else { "" };
    let sep = if area.width < 52 { "  " } else { "   " };

    let mut spans = vec![
        Span::raw(" "),
        Span::styled("Enter", key_style),
        Span::styled(" open", text_style),
        Span::raw(sep),
        Span::styled("Esc", key_style),
        Span::styled(" close", text_style),
    ];
    if area.width >= 58 {
        spans.push(Span::raw(sep));
        spans.push(Span::styled("Ctrl+U", key_style));
        spans.push(Span::styled(" clear", text_style));
    }
    spans.push(Span::raw(sep));
    spans.push(Span::styled(
        format!("{count}{plus} {noun}"),
        Style::default().fg(colors().accent),
    ));

    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn render_search_results(frame: &mut Frame, app: &mut App, area: Rect) {
    let query = app.search_query.trim().to_string();
    let results = app.search_results.clone();
    let selected = app.search_selected.min(results.len().saturating_sub(1));
    let truncated = app.search_truncated;

    let width = 82u16.min(area.width.saturating_sub(4)).max(30);
    let rows = if query.is_empty() {
        1
    } else if results.is_empty() {
        2
    } else {
        results.len().min(12) as u16
    };
    let height = (rows + 2).min(area.height);
    if width < 24 || height < 3 || area.height < 7 {
        return;
    }
    let popup = centered_fixed(area, width, height);

    frame.render_widget(Clear, popup);
    let title = if query.is_empty() {
        " Global search ".to_string()
    } else if truncated {
        format!(" Global search · {}+ matches ", results.len())
    } else {
        format!(" Global search · {} matches ", results.len())
    };
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(colors().accent))
        .style(Style::default().bg(colors().popup_bg))
        .title(Line::from(Span::styled(
            title,
            Style::default()
                .fg(colors().accent)
                .add_modifier(Modifier::BOLD),
        )));
    let inner = block.inner(popup);
    frame.render_widget(block, popup);
    app.hits.search_area = popup;

    if inner.width < 6 || inner.height == 0 {
        return;
    }

    if query.is_empty() {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                format!(" Type to search all subfolders of {}", app.cwd().display()),
                Style::default().fg(colors().muted),
            ))),
            inner,
        );
        return;
    }

    if results.is_empty() {
        let text = format!(" No matches for “{query}” in subfolders");
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                truncate_right(&text, inner.width as usize),
                Style::default().fg(colors().muted),
            ))),
            inner,
        );
        return;
    }

    let visible_rows = inner.height as usize;
    let offset = if selected >= visible_rows {
        selected + 1 - visible_rows
    } else {
        0
    };
    let hits = &mut app.hits;
    for (row_index, result) in results.iter().enumerate().skip(offset).take(visible_rows) {
        let row_y = inner.y + (row_index - offset) as u16;
        let row_rect = Rect::new(inner.x, row_y, inner.width, 1);
        let is_selected = row_index == selected;
        let marker = if is_selected { "\u{f105} " } else { "  " };
        let name_style = if is_selected {
            Style::default()
                .fg(colors().select_fg)
                .add_modifier(Modifier::BOLD)
        } else if result.entry.is_dir {
            Style::default()
                .fg(colors().text)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(colors().text)
        };
        let dir_hint = if result.entry.is_dir { "/" } else { "" };
        let relative = format!("{}{}", result.relative, dir_hint);
        let label_budget = inner
            .width
            .saturating_sub(2 + 2 + 1)
            .saturating_sub(UnicodeWidthStr::width(relative.as_str()) as u16)
            .max(8);
        let name = truncate_right(&result.entry.name, label_budget as usize);
        let used = 4 + UnicodeWidthStr::width(name.as_str());
        let gap =
            (inner.width as usize).saturating_sub(used + UnicodeWidthStr::width(relative.as_str()));
        let line = Line::from(vec![
            Span::styled(
                marker,
                Style::default()
                    .fg(colors().accent)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(result.entry.kind.icon(), kind_style(result.entry.kind)),
            Span::styled(name, name_style),
            Span::raw(" ".repeat(gap)),
            Span::styled(
                relative,
                Style::default().fg(if is_selected {
                    colors().text_soft
                } else {
                    colors().muted
                }),
            ),
        ]);
        let row_style = if is_selected {
            Style::default().bg(colors().select_bg)
        } else {
            Style::default().bg(colors().popup_bg)
        };
        frame.render_widget(Paragraph::new(line).style(row_style), row_rect);
        hits.search_rows.push((row_rect, row_index));
    }
}

// ---------------------------------------------------------------------------
// Overlays: help, menu, dialogs, fallbacks
// ---------------------------------------------------------------------------

const HELP_KEY_WIDTH: usize = 28;

fn help_chords(keymap: &Keymap, action: Action, separator: &str) -> String {
    let chords = keymap.chords(action);
    if chords.is_empty() {
        "∅".to_string()
    } else {
        chords
            .iter()
            .map(KeyChord::short)
            .collect::<Vec<_>>()
            .join(separator)
    }
}

fn help_group(
    keymap: &Keymap,
    actions: &[Action],
    chord_separator: &str,
    action_separator: &str,
) -> String {
    actions
        .iter()
        .map(|action| help_chords(keymap, *action, chord_separator))
        .collect::<Vec<_>>()
        .join(action_separator)
}

fn help_primary_group(keymap: &Keymap, actions: &[Action]) -> String {
    actions
        .iter()
        .map(|action| {
            keymap
                .chords(*action)
                .first()
                .map(KeyChord::short)
                .unwrap_or_else(|| "∅".to_string())
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn help_switch_tabs(keymap: &Keymap) -> String {
    let chords: Vec<Option<KeyChord>> = (1..=9)
        .map(|number| keymap.chords(Action::SwitchTab(number)).first().copied())
        .collect();
    let default_alt_digits = chords.iter().enumerate().all(|(index, chord)| {
        chord.is_some_and(|chord| {
            chord.modifiers == KeyModifiers::ALT
                && chord.code
                    == KeyCode::Char(char::from_digit((index + 1) as u32, 10).unwrap_or('1'))
        })
    });
    if default_alt_digits {
        return "Alt+1…9".to_string();
    }
    let parts: Vec<String> = chords
        .iter()
        .map(|chord| {
            chord
                .map(|chord| chord.short())
                .unwrap_or_else(|| "∅".to_string())
        })
        .collect();
    let joined = parts.join("/");
    if UnicodeWidthStr::width(joined.as_str()) <= HELP_KEY_WIDTH {
        joined
    } else {
        format!(
            "{}/…",
            parts.iter().take(3).cloned().collect::<Vec<_>>().join("/")
        )
    }
}

fn render_help(frame: &mut Frame, area: Rect, keymap: &Keymap) {
    const POPUP_WIDTH: u16 = 70;
    const CHORD_SEP: &str = "/";
    const ACTION_SEP: &str = " / ";

    let width = POPUP_WIDTH.min(area.width.saturating_sub(2));
    let max_height = area.height.saturating_sub(2);
    if width < 12 || max_height < 4 {
        return;
    }

    let mut lines: Vec<Line> = Vec::new();
    push_help_section(&mut lines, "NAVIGATION");
    push_help_line(
        &mut lines,
        &help_group(
            keymap,
            &[Action::MoveDown, Action::MoveUp],
            CHORD_SEP,
            ACTION_SEP,
        ),
        "Move selection",
    );
    push_help_line(
        &mut lines,
        &help_group(
            keymap,
            &[
                Action::JumpTop,
                Action::JumpBottom,
                Action::PageUp,
                Action::PageDown,
            ],
            CHORD_SEP,
            ACTION_SEP,
        ),
        "Top / bottom, page up / down",
    );
    push_help_line(
        &mut lines,
        &help_group(
            keymap,
            &[Action::Open, Action::OpenWith, Action::OpenInKitty],
            CHORD_SEP,
            ACTION_SEP,
        ),
        "Open default / chosen app / kitty",
    );
    push_help_line(
        &mut lines,
        &help_group(
            keymap,
            &[Action::Parent, Action::HomeFolder],
            CHORD_SEP,
            ACTION_SEP,
        ),
        "Parent / home folder",
    );
    push_help_line(
        &mut lines,
        &help_group(
            keymap,
            &[Action::Back, Action::Forward],
            CHORD_SEP,
            ACTION_SEP,
        ),
        "Go back / forward",
    );
    push_help_section(&mut lines, "FILES");
    push_help_line(
        &mut lines,
        &help_group(
            keymap,
            &[Action::ToggleSelect, Action::SelectAll],
            CHORD_SEP,
            ACTION_SEP,
        ),
        "Select item / select all",
    );
    push_help_line(
        &mut lines,
        &help_group(
            keymap,
            &[Action::CopyFiles, Action::CutFiles, Action::PasteFiles],
            CHORD_SEP,
            ACTION_SEP,
        ),
        "Copy / cut / paste files & folders",
    );
    push_help_line(
        &mut lines,
        &help_chords(keymap, Action::DuplicateFiles, CHORD_SEP),
        "Duplicate selection",
    );
    push_help_line(
        &mut lines,
        &help_group(
            keymap,
            &[Action::Rename, Action::NewFolder, Action::NewFile],
            CHORD_SEP,
            ACTION_SEP,
        ),
        "Rename / new folder / new file",
    );
    push_help_line(
        &mut lines,
        &help_group(
            keymap,
            &[Action::Delete, Action::CopyPath],
            CHORD_SEP,
            ACTION_SEP,
        ),
        "Delete items / copy path",
    );
    push_help_line(
        &mut lines,
        &help_chords(keymap, Action::ActionsMenu, CHORD_SEP),
        "Actions menu (also right-click)",
    );
    push_help_section(&mut lines, "TABS & VIEW");
    push_help_line(
        &mut lines,
        &help_chords(keymap, Action::Location, CHORD_SEP),
        "Edit location",
    );
    push_help_line(
        &mut lines,
        &help_group(
            keymap,
            &[Action::Filter, Action::GlobalSearch],
            CHORD_SEP,
            ACTION_SEP,
        ),
        "Filter folder / search subfolders",
    );
    push_help_line(
        &mut lines,
        &help_group(
            keymap,
            &[Action::ToggleHidden, Action::Refresh],
            CHORD_SEP,
            ACTION_SEP,
        ),
        "Toggle hidden files / refresh",
    );
    push_help_line(
        &mut lines,
        &help_group(
            keymap,
            &[Action::SortCycle, Action::SortReverse],
            CHORD_SEP,
            ACTION_SEP,
        ),
        "Cycle sort / reverse direction",
    );
    push_help_line(
        &mut lines,
        &help_group(
            keymap,
            &[Action::ThemeSettings, Action::KeySettings],
            CHORD_SEP,
            ACTION_SEP,
        ),
        "Theme / keyboard settings",
    );
    push_help_line(
        &mut lines,
        &help_group(
            keymap,
            &[Action::NewTab, Action::CloseTab],
            CHORD_SEP,
            ACTION_SEP,
        ),
        "New tab / close tab",
    );
    push_help_line(
        &mut lines,
        &help_primary_group(keymap, &[Action::NextTab, Action::PrevTab]),
        "Next / previous tab",
    );
    push_help_line(&mut lines, &help_switch_tabs(keymap), "Switch to tab 1–9");
    push_help_line(
        &mut lines,
        &help_chords(keymap, Action::OpenInNewTab, CHORD_SEP),
        "Open folder in a new tab",
    );
    push_help_line(
        &mut lines,
        &help_group(keymap, &[Action::Help, Action::Quit], CHORD_SEP, ACTION_SEP),
        "Help / quit",
    );

    let height = (lines.len() as u16 + 2).min(max_height);
    let popup = centered_fixed(area, width, height);

    frame.render_widget(Clear, popup);
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(colors().accent))
        .style(Style::default().bg(colors().popup_bg))
        .title(Line::from(Span::styled(
            " Help · ? or Esc to close ",
            Style::default()
                .fg(colors().accent)
                .add_modifier(Modifier::BOLD),
        )));
    let inner = block.inner(popup);
    frame.render_widget(block, popup);

    if inner.height == 0 {
        return;
    }
    lines.truncate(inner.height as usize);
    frame.render_widget(
        Paragraph::new(Text::from(lines)).style(Style::default().bg(colors().popup_bg)),
        inner,
    );
}

fn push_help_section(lines: &mut Vec<Line<'static>>, title: &str) {
    lines.push(Line::from(Span::styled(
        format!("  {title}"),
        Style::default()
            .fg(colors().accent)
            .add_modifier(Modifier::BOLD),
    )));
}

fn push_help_line(lines: &mut Vec<Line<'static>>, keys: &str, description: &str) {
    let key_cell = pad_right(&truncate_right(keys, HELP_KEY_WIDTH), HELP_KEY_WIDTH);
    lines.push(Line::from(vec![
        Span::raw("  "),
        Span::styled(
            key_cell,
            Style::default()
                .fg(colors().accent_soft)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            description.to_string(),
            Style::default().fg(colors().text_soft),
        ),
    ]));
}

fn menu_inner_width(menu: &MenuState) -> u16 {
    let mut max_label = 0usize;
    let mut max_hint = 0usize;
    for item in &menu.items {
        if item.action == MenuAction::Separator {
            continue;
        }
        max_label = max_label.max(UnicodeWidthStr::width(item.label));
        max_hint = max_hint.max(UnicodeWidthStr::width(item.hint.as_str()));
    }
    (2 + max_label + 2 + max_hint + 1).max(22) as u16
}

fn render_menu(frame: &mut Frame, app: &mut App, area: Rect) {
    let Some(menu) = app.menu.clone() else {
        return;
    };

    let width = (menu_inner_width(&menu) + 2).min(area.width);
    let height = (menu.items.len() as u16 + 2).min(area.height);
    if width < 8 || height < 3 {
        return;
    }

    let max_x = area.right().saturating_sub(width).max(area.x);
    let max_y = area.bottom().saturating_sub(height).max(area.y);
    let x = menu.anchor.0.clamp(area.x, max_x);
    let y = menu.anchor.1.clamp(area.y, max_y);
    let popup = Rect::new(x, y, width, height);

    frame.render_widget(Clear, popup);
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(colors().border))
        .style(Style::default().bg(colors().popup_bg))
        .title(Line::from(Span::styled(
            " Actions ",
            Style::default()
                .fg(colors().muted)
                .add_modifier(Modifier::BOLD),
        )));
    let inner = block.inner(popup);
    frame.render_widget(block, popup);
    app.hits.menu_area = popup;

    let visible_rows = inner.height as usize;
    let selected_index = menu.selected.min(menu.items.len().saturating_sub(1));
    // Keep the highlighted row visible when the menu is taller than the
    // available terminal height (e.g. the full item menu at 44x12).
    let offset = if visible_rows > 0 && selected_index >= visible_rows {
        selected_index + 1 - visible_rows
    } else {
        0
    };

    let hits = &mut app.hits;
    for (row_index, item) in menu
        .items
        .iter()
        .enumerate()
        .skip(offset)
        .take(visible_rows)
    {
        let row_y = inner.y + (row_index - offset) as u16;
        let row_rect = Rect::new(inner.x, row_y, inner.width, 1);
        if item.action == MenuAction::Separator {
            let rule = "─".repeat(inner.width as usize);
            frame.render_widget(
                Paragraph::new(Line::from(Span::styled(
                    rule,
                    Style::default().fg(colors().subtle),
                ))),
                row_rect,
            );
            continue;
        }

        let selected = row_index == menu.selected;
        let hint_width = UnicodeWidthStr::width(item.hint.as_str());
        let label_budget = (inner.width as usize)
            .saturating_sub(2 + 1 + hint_width)
            .max(1);
        let label = truncate_right(item.label, label_budget);
        let label_width = UnicodeWidthStr::width(label.as_str());
        let gap = (inner.width as usize).saturating_sub(2 + label_width + hint_width);
        let marker_style = if selected {
            Style::default()
                .fg(colors().accent)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(colors().muted)
        };
        let label_style = if selected {
            Style::default()
                .fg(colors().select_fg)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(colors().text)
        };
        let hint_style = Style::default().fg(if selected {
            colors().text_soft
        } else {
            colors().muted
        });
        let marker = if selected { "\u{f105} " } else { "  " };
        let line = Line::from(vec![
            Span::styled(marker, marker_style),
            Span::styled(label, label_style),
            Span::raw(" ".repeat(gap)),
            Span::styled(item.hint.clone(), hint_style),
        ]);
        let row_style = if selected {
            Style::default().bg(colors().select_bg)
        } else {
            Style::default().bg(colors().popup_bg)
        };
        frame.render_widget(Paragraph::new(line).style(row_style), row_rect);
        hits.menu_items.push((row_rect, item.action));
    }
}

fn render_settings(frame: &mut Frame, app: &mut App, area: Rect) {
    let themes = Theme::ALL;
    let width = 72u16.min(area.width.saturating_sub(4)).max(30);
    let height = (themes.len() as u16 + 6).min(area.height);
    if width < 24 || height < 8 {
        return;
    }
    let popup = centered_fixed(area, width, height);

    frame.render_widget(Clear, popup);
    let title = match app.settings_section {
        SettingsSection::Themes => " Settings · themes ",
        SettingsSection::Keys => " Settings · keys ",
    };
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(colors().accent))
        .style(Style::default().bg(colors().popup_bg))
        .title(Line::from(Span::styled(
            title,
            Style::default()
                .fg(colors().accent)
                .add_modifier(Modifier::BOLD),
        )));
    let inner = block.inner(popup);
    frame.render_widget(block, popup);
    if inner.width < 20 || inner.height < 6 {
        return;
    }

    let content = Rect {
        x: inner.x + 1,
        y: inner.y,
        width: inner.width.saturating_sub(2),
        height: inner.height,
    };
    let content_width = content.width as usize;

    let active_section = app.settings_section;
    let tabs = settings_tab_hits(frame, content, active_section);
    app.hits.settings_tabs.extend(tabs);

    let subtitle = match active_section {
        SettingsSection::Themes => "Themes — preview live:".to_string(),
        SettingsSection::Keys if app.keys_capturing => {
            let action = Action::ALL[app
                .settings_key_selected
                .min(Action::ALL.len().saturating_sub(1))];
            format!("Press a new shortcut for {} — Esc cancels", action.label())
        }
        SettingsSection::Keys => "Keyboard shortcuts — changes apply immediately".to_string(),
    };
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            truncate_right(&subtitle, content_width),
            Style::default().fg(colors().text_soft),
        ))),
        Rect::new(content.x, content.y + 1, content.width, 1),
    );

    let rows_top = content.y + 2;
    let buttons_y = content.y + content.height.saturating_sub(1);
    let hint_y = buttons_y.saturating_sub(1);
    let rows_available = hint_y.saturating_sub(rows_top) as usize;

    match active_section {
        SettingsSection::Themes => {
            let selected_index = app.settings_selected.min(themes.len().saturating_sub(1));
            let offset = if rows_available > 0 && selected_index >= rows_available {
                selected_index + 1 - rows_available
            } else {
                0
            };

            // 2 marker + 2 check + name + 1 gap + four colour swatches (7 cells).
            let name_budget = content_width.saturating_sub(2 + 2 + 1 + 7).max(1);
            let selected_settings = app.settings_selected;
            let current_theme = app.theme;
            let hits = &mut app.hits;
            for (index, theme) in themes.iter().enumerate().skip(offset).take(rows_available) {
                let row_y = rows_top + (index - offset) as u16;
                let row_rect = Rect::new(content.x, row_y, content.width, 1);
                let selected = index == selected_settings;
                let active = *theme == current_theme;
                let row_bg = if selected {
                    colors().select_bg
                } else {
                    colors().popup_bg
                };

                let marker_style = if selected {
                    Style::default()
                        .fg(colors().accent)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(colors().muted)
                };
                let marker = if selected { "\u{f105} " } else { "  " };
                let check_style = Style::default().fg(colors().green);
                let check = if active {
                    "\u{f00c} ".to_string()
                } else {
                    "  ".to_string()
                };
                let label_style = if selected {
                    Style::default()
                        .fg(colors().select_fg)
                        .add_modifier(Modifier::BOLD)
                } else if active {
                    Style::default()
                        .fg(colors().accent)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(colors().text)
                };
                let label = pad_right(&truncate_right(theme.name(), name_budget), name_budget);

                let palette = theme.palette();
                let mut spans = vec![
                    Span::styled(marker, marker_style),
                    Span::styled(check, check_style),
                    Span::styled(label, label_style),
                    Span::raw(" "),
                ];
                for (dot_index, color) in [
                    palette.accent,
                    palette.folder,
                    palette.green,
                    palette.yellow,
                ]
                .into_iter()
                .enumerate()
                {
                    if dot_index > 0 {
                        spans.push(Span::raw(" "));
                    }
                    spans.push(Span::styled("●", Style::default().fg(color).bg(row_bg)));
                }
                frame.render_widget(
                    Paragraph::new(Line::from(spans)).style(Style::default().bg(row_bg)),
                    row_rect,
                );
                hits.settings_rows.push((row_rect, index));
            }
        }
        SettingsSection::Keys => {
            let selected_index = app
                .settings_key_selected
                .min(Action::ALL.len().saturating_sub(1));
            let offset = if rows_available > 0 && selected_index >= rows_available {
                selected_index + 1 - rows_available
            } else {
                0
            };
            let label_budget = 26usize.min(content_width.saturating_sub(2 + 2 + 10).max(8));
            let key_budget = content_width.saturating_sub(2 + label_budget + 2).max(1);
            let rows: Vec<(usize, Action, bool, String, String)> = Action::ALL
                .iter()
                .enumerate()
                .skip(offset)
                .take(rows_available)
                .map(|(index, action)| {
                    let chords = app.keymap.chords(*action);
                    let unbound = chords.is_empty();
                    let keys = if unbound {
                        "— unbound —".to_string()
                    } else {
                        chords
                            .iter()
                            .map(KeyChord::display)
                            .collect::<Vec<_>>()
                            .join(", ")
                    };
                    let label =
                        pad_right(&truncate_right(&action.label(), label_budget), label_budget);
                    let keys = pad_right(&truncate_right(&keys, key_budget), key_budget);
                    (index, *action, unbound, label, keys)
                })
                .collect();
            let hits = &mut app.hits;
            for (index, action, unbound, label, keys) in rows {
                let row_y = rows_top + (index - offset) as u16;
                let row_rect = Rect::new(content.x, row_y, content.width, 1);
                let selected = index == selected_index;
                let row_bg = if selected {
                    colors().select_bg
                } else {
                    colors().popup_bg
                };
                let marker_style = if selected {
                    Style::default()
                        .fg(colors().accent)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(colors().muted)
                };
                let marker = if selected { "\u{f105} " } else { "  " };
                let label_style = if selected {
                    Style::default()
                        .fg(colors().select_fg)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(colors().text)
                };
                let keys_style = if unbound {
                    Style::default()
                        .fg(colors().muted)
                        .add_modifier(Modifier::ITALIC)
                } else if selected {
                    Style::default()
                        .fg(colors().accent_soft)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(colors().text_soft)
                };
                let line = Line::from(vec![
                    Span::styled(marker, marker_style),
                    Span::styled(label, label_style),
                    Span::raw("  "),
                    Span::styled(keys, keys_style),
                ]);
                frame.render_widget(
                    Paragraph::new(line).style(Style::default().bg(row_bg)),
                    row_rect,
                );
                hits.key_rows.push((row_rect, action));
            }
        }
    }

    let (hint, hint_style) = match active_section {
        SettingsSection::Themes => {
            let text = if content_width >= 50 {
                "↑↓ preview · Enter apply · Esc cancel · Tab shortcuts"
            } else if content_width >= 37 {
                "↑↓ preview · Enter apply · Esc cancel"
            } else {
                "↑↓ preview · Enter · Esc"
            };
            (text.to_string(), Style::default().fg(colors().muted))
        }
        SettingsSection::Keys if app.keys_capturing => (
            "Press a shortcut · Esc cancels".to_string(),
            Style::default()
                .fg(colors().yellow)
                .add_modifier(Modifier::BOLD),
        ),
        SettingsSection::Keys => {
            if let Some(notice) = &app.key_notice {
                (
                    notice.clone(),
                    Style::default()
                        .fg(colors().accent_soft)
                        .add_modifier(Modifier::BOLD),
                )
            } else if content_width >= 60 {
                (
                    "Enter rebind · Del reset · R reset all · Ctrl+S apply · Tab section"
                        .to_string(),
                    Style::default().fg(colors().muted),
                )
            } else {
                (
                    "Enter rebind · Del reset · Tab section".to_string(),
                    Style::default().fg(colors().muted),
                )
            }
        }
    };
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            truncate_right(&hint, content_width),
            hint_style,
        ))),
        Rect::new(content.x, hint_y, content.width, 1),
    );

    render_dialog_buttons(frame, content, buttons_y, "Apply", false, &mut app.hits);
}

fn settings_tab_hits(
    frame: &mut Frame,
    content: Rect,
    active: SettingsSection,
) -> Vec<(Rect, SettingsSection)> {
    let tabs = [
        (SettingsSection::Themes, " Themes "),
        (SettingsSection::Keys, " Keyboard shortcuts "),
    ];
    let mut hits = Vec::new();
    let mut spans = Vec::new();
    let mut x = content.x;
    let content_right = content.x.saturating_add(content.width);
    for (index, (section, label)) in tabs.into_iter().enumerate() {
        if index > 0 {
            spans.push(Span::raw(" "));
            x = x.saturating_add(1);
        }
        let width = UnicodeWidthStr::width(label) as u16;
        let style = if section == active {
            Style::default()
                .fg(colors().on_accent)
                .bg(colors().accent)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
                .fg(colors().text_soft)
                .bg(colors().button_bg)
        };
        spans.push(Span::styled(label, style));
        let hit_width = width.min(content_right.saturating_sub(x));
        if hit_width > 0 {
            hits.push((Rect::new(x, content.y, hit_width, 1), section));
        }
        x = x.saturating_add(width);
    }
    frame.render_widget(
        Paragraph::new(Line::from(spans)).style(Style::default().bg(colors().popup_bg)),
        Rect::new(content.x, content.y, content.width, 1),
    );
    hits
}

fn render_prompt(frame: &mut Frame, app: &mut App, kind: PromptKind, area: Rect) {
    let input = app.input.clone();
    let error = app.dialog_error.clone();
    let pending_target = app.pending_open_with.clone();
    let (title, description, confirm_label): (String, String, &str) = match kind {
        PromptKind::NewFolder => (
            "New folder".to_string(),
            "Create a new folder here:".to_string(),
            "Create",
        ),
        PromptKind::NewFile => (
            "New file".to_string(),
            "Create an empty file here:".to_string(),
            "Create",
        ),
        PromptKind::Rename => (
            "Rename".to_string(),
            "Enter a new name:".to_string(),
            "Rename",
        ),
        PromptKind::OpenWith => {
            let (title, description) = match pending_target.as_deref() {
                Some(path) => {
                    let name = path
                        .file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.display().to_string());
                    if path.is_dir() {
                        (
                            "Open folder with",
                            format!("Open “{name}” with an application or command:"),
                        )
                    } else {
                        (
                            "Open file with",
                            format!("Open “{name}” with an application or command:"),
                        )
                    }
                }
                None => (
                    "Open with",
                    "Open with an application or command:".to_string(),
                ),
            };
            (title.to_string(), description, "Open")
        }
    };

    let width = 54.min(area.width.saturating_sub(4)).max(24);
    let height = 9.min(area.height);
    if width < 16 || height < 5 {
        return;
    }
    let popup = centered_fixed(area, width, height);

    frame.render_widget(Clear, popup);
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(colors().accent))
        .style(Style::default().bg(colors().popup_bg))
        .title(Line::from(Span::styled(
            format!(" {title} "),
            Style::default()
                .fg(colors().accent)
                .add_modifier(Modifier::BOLD),
        )));
    let inner = block.inner(popup);
    frame.render_widget(block, popup);
    if inner.width < 12 || inner.height < 5 {
        return;
    }

    let content = Rect {
        x: inner.x + 1,
        y: inner.y,
        width: inner.width.saturating_sub(2),
        height: inner.height,
    };
    let content_width = content.width as usize;

    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            truncate_right(&description, content_width),
            Style::default().fg(colors().text_soft),
        ))),
        Rect::new(content.x, content.y, content.width, 1),
    );

    let field = Rect::new(content.x, content.y + 2, content.width, 1);
    frame.render_widget(
        Paragraph::new(Span::styled(
            " ".repeat(field.width as usize),
            Style::default().bg(colors().input_bg),
        )),
        field,
    );
    let shown = truncate_left(&input, field.width.saturating_sub(2) as usize);
    let field_line = Line::from(vec![
        Span::raw(" "),
        Span::styled(
            shown,
            Style::default().fg(colors().text).bg(colors().input_bg),
        ),
        Span::styled(
            " ",
            Style::default()
                .fg(colors().input_bg)
                .bg(colors().accent_soft),
        ),
    ]);
    frame.render_widget(
        Paragraph::new(field_line).style(Style::default().bg(colors().input_bg)),
        field,
    );

    let feedback_row = content.y + 3;
    if let Some(error) = &error {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                truncate_right(error, content_width),
                Style::default().fg(colors().red),
            ))),
            Rect::new(content.x, feedback_row, content.width, 1),
        );
    } else {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                truncate_right(
                    if kind == PromptKind::OpenWith {
                        "Enter to open · Esc to cancel"
                    } else {
                        "Enter to confirm · Esc to cancel"
                    },
                    content_width,
                ),
                Style::default().fg(colors().muted),
            ))),
            Rect::new(content.x, feedback_row, content.width, 1),
        );
    }

    if content.height >= 6 {
        let row_y = content.y + content.height - 1;
        render_dialog_buttons(frame, content, row_y, confirm_label, false, &mut app.hits);
    }
}

fn render_confirm(frame: &mut Frame, app: &mut App, area: Rect) {
    let targets = app.pending_delete.clone();
    let count = targets.len();

    let question = if count == 1 {
        "Permanently delete this item?".to_string()
    } else {
        format!("Permanently delete {count} items?")
    };
    let warning = "This cannot be undone.";
    let mut name_lines: Vec<(String, bool)> = Vec::new();
    if count > 2 {
        if let Some(first) = targets.first() {
            name_lines.push((format!("  {}", dialog_item_name(first)), false));
        }
        name_lines.push((format!("  … and {} more", count.saturating_sub(1)), true));
    } else {
        for path in &targets {
            name_lines.push((format!("  {}", dialog_item_name(path)), false));
        }
    }

    let mut max_text =
        UnicodeWidthStr::width(question.as_str()).max(UnicodeWidthStr::width(warning));
    for (text, _) in &name_lines {
        max_text = max_text.max(UnicodeWidthStr::width(text.as_str()));
    }
    let content_need = (max_text.min(54) as u16).max(22);
    let max_width = area.width.saturating_sub(4).max(20);
    let width = (content_need + 4).clamp(30, 58).min(max_width);

    let rendered_line_count = 1 + name_lines.len() + 1 + 1 + 1; // question, names, blank, warning, blank
    let height = ((rendered_line_count + 1 + 2) as u16).min(area.height);
    if width < 16 || height < 5 {
        return;
    }
    let popup = centered_fixed(area, width, height);

    frame.render_widget(Clear, popup);
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(colors().red))
        .style(Style::default().bg(colors().popup_bg))
        .title(Line::from(Span::styled(
            " Delete items ",
            Style::default()
                .fg(colors().red)
                .add_modifier(Modifier::BOLD),
        )));
    let inner = block.inner(popup);
    frame.render_widget(block, popup);
    if inner.width < 12 || inner.height < 3 {
        return;
    }

    let content = Rect {
        x: inner.x + 1,
        y: inner.y,
        width: inner.width.saturating_sub(2),
        height: inner.height,
    };
    let content_width = content.width as usize;

    let mut lines: Vec<Line<'static>> = Vec::new();
    lines.push(Line::from(Span::styled(
        truncate_right(&question, content_width),
        Style::default().fg(colors().text),
    )));
    for (text, more) in &name_lines {
        let style = if *more {
            Style::default().fg(colors().muted)
        } else {
            Style::default().fg(colors().text_soft)
        };
        lines.push(Line::from(Span::styled(
            truncate_right(text, content_width),
            style,
        )));
    }
    lines.push(Line::default());
    lines.push(Line::from(Span::styled(
        truncate_right(warning, content_width),
        Style::default().fg(colors().red),
    )));

    let lines_area = Rect {
        x: content.x,
        y: content.y,
        width: content.width,
        height: content.height.saturating_sub(1),
    };
    frame.render_widget(
        Paragraph::new(Text::from(lines)).style(Style::default().bg(colors().popup_bg)),
        lines_area,
    );

    let row_y = content.y + content.height - 1;
    render_dialog_buttons(frame, content, row_y, "Delete", true, &mut app.hits);
}

fn dialog_item_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

fn render_dialog_buttons(
    frame: &mut Frame,
    content: Rect,
    row_y: u16,
    confirm_label: &str,
    danger: bool,
    hits: &mut Hits,
) {
    let cancel = "[ Cancel ]";
    let confirm = format!("[ {confirm_label} ]");
    let cancel_width = UnicodeWidthStr::width(cancel) as u16;
    let confirm_width = UnicodeWidthStr::width(confirm.as_str()) as u16;
    let gap = 2u16;
    let total = cancel_width + gap + confirm_width;
    if content.width < total || row_y < content.y || row_y >= content.bottom() {
        return;
    }
    let x = (content.x + content.width)
        .saturating_sub(total + 1)
        .max(content.x);
    let cancel_rect = Rect::new(x, row_y, cancel_width, 1);
    let confirm_rect = Rect::new(x + cancel_width + gap, row_y, confirm_width, 1);

    let cancel_style = Style::default()
        .fg(colors().text_soft)
        .bg(colors().button_bg);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(cancel, cancel_style))),
        cancel_rect,
    );
    let confirm_style = if danger {
        Style::default()
            .fg(colors().on_accent)
            .bg(colors().red)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default()
            .fg(colors().on_accent)
            .bg(colors().accent)
            .add_modifier(Modifier::BOLD)
    };
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(confirm, confirm_style))),
        confirm_rect,
    );

    hits.dialog_buttons
        .push((cancel_rect, DialogButton::Cancel));
    hits.dialog_buttons
        .push((confirm_rect, DialogButton::Confirm));
}

fn render_too_small(frame: &mut Frame, area: Rect) {
    frame.render_widget(Clear, area);
    let lines = vec![
        Line::from(Span::styled(
            "Terminal too small",
            Style::default()
                .fg(colors().text)
                .add_modifier(Modifier::BOLD),
        )),
        Line::default(),
        Line::from(Span::styled(
            format!("Resize to at least {MIN_WIDTH} × {MIN_HEIGHT}"),
            Style::default().fg(colors().muted),
        )),
    ];
    let content_height = if area.height >= 3 { 3 } else { area.height };
    let target = Rect {
        x: area.x,
        y: area.y + area.height.saturating_sub(content_height) / 2,
        width: area.width,
        height: content_height,
    };
    frame.render_widget(
        Paragraph::new(Text::from(lines))
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
        target,
    );
}

// ---------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------

fn panel_block(title: &str) -> Block<'static> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(colors().border))
        .title(Line::from(Span::styled(
            format!(" {title} "),
            Style::default()
                .fg(colors().accent)
                .add_modifier(Modifier::BOLD),
        )))
}

fn centered_fixed(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);
    Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::crossterm::event::{
        KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
    };

    use super::*;

    struct TestDir(PathBuf);

    impl TestDir {
        fn new() -> Self {
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir().join(format!("fex-ui-{}-{stamp}", std::process::id()));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn draw(app: &mut App, width: u16, height: u16) {
        let _ = draw_text(app, width, height);
    }

    fn draw_text(app: &mut App, width: u16, height: u16) -> String {
        let backend = TestBackend::new(width, height);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| render(frame, app))
            .expect("render should not fail");

        let buffer = terminal.backend().buffer();
        let mut text = String::new();
        for y in 0..buffer.area.height {
            for x in 0..buffer.area.width {
                if let Some(cell) = buffer.cell((x, y)) {
                    text.push_str(cell.symbol());
                }
            }
            text.push('\n');
        }
        text
    }

    fn press(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn press_mod(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
        KeyEvent::new(code, modifiers)
    }

    fn mouse_event(kind: MouseEventKind, column: u16, row: u16) -> MouseEvent {
        MouseEvent {
            kind,
            column,
            row,
            modifiers: KeyModifiers::NONE,
        }
    }

    fn left_click(column: u16, row: u16) -> MouseEvent {
        mouse_event(MouseEventKind::Down(MouseButton::Left), column, row)
    }

    fn right_click(column: u16, row: u16) -> MouseEvent {
        mouse_event(MouseEventKind::Down(MouseButton::Right), column, row)
    }

    #[test]
    fn renders_expected_content_and_adapts_to_width() {
        let dir = TestDir::new();
        fs::write(
            dir.0.join("main.rs"),
            "fn main() {\n    println!(\"hi\");\n}\n",
        )
        .unwrap();

        let mut app = App::new(dir.0.clone()).unwrap();

        let wide = draw_text(&mut app, 110, 28);
        assert!(wide.contains("Files"), "missing Files panel title");
        assert!(wide.contains("Preview"), "missing Preview panel title");
        assert!(wide.contains("Places"), "missing Places sidebar");
        assert!(wide.contains("main.rs"));
        assert!(wide.contains("Rust source"));
        assert!(wide.contains("println!"));

        let narrow = draw_text(&mut app, 80, 24);
        assert!(narrow.contains("Files"));
        assert!(
            !narrow.contains("Preview"),
            "preview panel should be hidden on narrow terminals"
        );

        app.mode = Mode::Help;
        let help = draw_text(&mut app, 100, 28);
        assert!(help.contains("NAVIGATION"));
        assert!(help.contains("Toggle hidden files"));
        assert!(help.contains("kitty"));
        assert!(help.contains("Help / quit"));
    }

    #[test]
    fn renders_at_multiple_terminal_sizes() {
        let dir = TestDir::new();
        fs::create_dir(dir.0.join("docs")).unwrap();
        fs::write(dir.0.join("README.md"), "# fex\n\nA small file explorer.\n").unwrap();
        fs::write(dir.0.join("main.rs"), "fn main() {}\n").unwrap();

        let mut app = App::new(dir.0.clone()).unwrap();
        for (width, height) in [(120, 32), (90, 16), (80, 24), (40, 10), (30, 6)] {
            draw(&mut app, width, height);
        }
    }

    #[test]
    fn renders_filter_and_help_modes() {
        let dir = TestDir::new();
        fs::write(dir.0.join("alpha.txt"), "alpha\n").unwrap();
        fs::write(dir.0.join("beta.txt"), "beta\n").unwrap();

        let mut app = App::new(dir.0.clone()).unwrap();
        draw(&mut app, 100, 28);

        app.on_key(press(KeyCode::Char('/')));
        app.on_key(press(KeyCode::Char('z')));
        draw(&mut app, 100, 28);
        draw(&mut app, 44, 12);

        app.mode = Mode::Help;
        draw(&mut app, 100, 28);
        draw(&mut app, 44, 12);
    }

    #[test]
    fn path_click_edits_location_and_search_field_finds_nested_files() {
        let dir = TestDir::new();
        fs::create_dir_all(dir.0.join("docs/deep")).unwrap();
        fs::write(dir.0.join("docs/deep/needle-file.txt"), "found\n").unwrap();
        let mut app = App::new(dir.0.clone()).unwrap();
        draw(&mut app, 120, 32);

        // Clicking the current path (or blank address bar space) edits it.
        let address = app.hits.address_bar;
        let search = app.hits.search_field.expect("search field hit box");
        app.on_mouse(left_click(search.x.saturating_sub(2), address.y));
        assert_eq!(app.mode, Mode::Location);
        assert!(app.input.contains("fex-ui-") || app.input.contains("~"));
        app.on_key(press(KeyCode::Esc));
        assert_eq!(app.mode, Mode::Normal);

        draw(&mut app, 120, 32);
        let search = app.hits.search_field.expect("search field hit box");
        app.on_mouse(left_click(search.x + 1, search.y));
        assert_eq!(app.mode, Mode::Search);
        for ch in "needle".chars() {
            app.on_key(press(KeyCode::Char(ch)));
        }
        let text = draw_text(&mut app, 120, 32);
        assert!(text.contains("Global search"));
        assert!(text.contains("needle-file.txt"));
        assert!(text.contains("docs/deep/needle-file.txt"));

        let row = app.hits.search_rows.first().expect("search result row").0;
        app.on_mouse(left_click(row.x + 1, row.y));
        assert_eq!(app.mode, Mode::Normal);
        assert_eq!(app.cwd(), dir.0.join("docs/deep"));
        assert_eq!(app.selected_entry().unwrap().name, "needle-file.txt");
    }

    #[test]
    fn toolbar_places_and_breadcrumb_mouse_clicks_work() {
        let dir = TestDir::new();
        fs::create_dir(dir.0.join("docs")).unwrap();
        let mut app = App::new(dir.0.clone()).unwrap();

        let text = draw_text(&mut app, 120, 32);
        assert!(text.contains("Places"));
        assert!(text.contains("Back"));
        assert!(text.contains("New tab"));
        assert!(text.contains('\u{f021}'));
        assert!(text.contains('\u{f105}'));

        // Toolbar refresh.
        let refresh = app
            .hits
            .toolbar
            .iter()
            .find(|(_, action)| *action == ToolbarAction::Refresh)
            .expect("refresh button")
            .0;
        app.on_mouse(left_click(refresh.x + 1, refresh.y));
        assert_eq!(
            app.status.as_ref().map(|status| status.text.as_str()),
            Some("Folder refreshed")
        );

        // Sort header.
        let size_header = app
            .hits
            .headers
            .iter()
            .find(|(_, field)| *field == SortField::Size)
            .expect("size header")
            .0;
        app.on_mouse(left_click(size_header.x + 1, size_header.y));
        assert_eq!(app.sort.field, SortField::Size);

        // Breadcrumb: click the parent segment.
        let parent_path = dir.0.parent().expect("temp dir has parent").to_path_buf();
        let (crumb_rect, crumb_path) = app
            .hits
            .breadcrumbs
            .iter()
            .find(|(_, path)| *path == parent_path)
            .cloned()
            .expect("parent breadcrumb segment");
        app.on_mouse(left_click(crumb_rect.x + 1, crumb_rect.y));
        assert_eq!(app.cwd(), crumb_path.as_path());

        // Sidebar: click Root.
        draw(&mut app, 120, 32);
        let root = app
            .hits
            .places
            .iter()
            .find(|(_, path)| path == &PathBuf::from("/"))
            .expect("root place")
            .0;
        app.on_mouse(left_click(root.x + 1, root.y));
        assert_eq!(app.cwd(), Path::new("/"));
    }

    #[test]
    fn rows_support_click_double_click_middle_click_and_wheel() {
        let dir = TestDir::new();
        fs::create_dir(dir.0.join("Alpha")).unwrap();
        fs::create_dir(dir.0.join("Beta")).unwrap();
        fs::write(dir.0.join("note.txt"), "hello\n").unwrap();
        let mut app = App::new(dir.0.clone()).unwrap();
        draw(&mut app, 120, 32);

        // Single click on the third row selects it.
        let third = app.hits.rows[2].0;
        app.on_mouse(left_click(third.x + 6, third.y));
        assert_eq!(app.selected_entry().unwrap().name, "note.txt");

        // Wheel scrolls by three (clamped).
        app.on_mouse(mouse_event(MouseEventKind::ScrollUp, third.x + 4, third.y));
        assert_eq!(app.active().selected, 0);

        // Double click on Alpha opens it.
        let first = app.hits.rows[0].0;
        app.on_mouse(left_click(first.x + 6, first.y));
        app.on_mouse(left_click(first.x + 6, first.y));
        assert_eq!(app.cwd(), dir.0.join("Alpha"));
        assert_eq!(app.tabs.len(), 1);

        // Back at root via the breadcrumb, then middle-click Beta opens a tab.
        draw(&mut app, 120, 32);
        let (crumb_rect, crumb_path) = app
            .hits
            .breadcrumbs
            .iter()
            .find(|(_, path)| path == &dir.0)
            .cloned()
            .expect("parent breadcrumb");
        app.on_mouse(left_click(crumb_rect.x + 1, crumb_rect.y));
        assert_eq!(app.cwd(), crumb_path);
        draw(&mut app, 120, 32);
        let beta_row = app
            .hits
            .rows
            .iter()
            .find(|(_, index)| {
                let tab = app.active();
                tab.visible
                    .get(*index)
                    .and_then(|&ei| tab.all_entries.get(ei))
                    .is_some_and(|entry| entry.name == "Beta")
            })
            .expect("beta row")
            .0;
        app.on_mouse(mouse_event(
            MouseEventKind::Down(MouseButton::Middle),
            beta_row.x + 6,
            beta_row.y,
        ));
        assert_eq!(app.tabs.len(), 2);
        assert_eq!(app.cwd(), dir.0.join("Beta"));
    }

    #[test]
    fn context_menu_opens_on_right_click_and_runs_actions() {
        let dir = TestDir::new();
        fs::write(dir.0.join("alpha.txt"), "alpha\n").unwrap();
        let mut app = App::new(dir.0.clone()).unwrap();
        draw(&mut app, 120, 32);

        let row = app.hits.rows[0].0;
        app.on_mouse(right_click(row.x + 6, row.y));
        assert_eq!(app.mode, Mode::Menu);
        let menu_text = draw_text(&mut app, 120, 32);
        assert!(menu_text.contains("Actions"));
        assert!(menu_text.contains("Open in new tab") || menu_text.contains("Copy path"));
        assert!(menu_text.contains("Copy path"));
        assert!(menu_text.contains("New folder"));
        for action in [
            MenuAction::Copy,
            MenuAction::Cut,
            MenuAction::Paste,
            MenuAction::Duplicate,
        ] {
            assert!(
                app.hits.menu_items.iter().any(|(_, item)| *item == action),
                "menu should render {action:?}"
            );
        }

        let refresh = app
            .hits
            .menu_items
            .iter()
            .find(|(_, action)| *action == MenuAction::Refresh)
            .expect("refresh item")
            .0;
        app.on_mouse(left_click(refresh.x + 3, refresh.y));
        assert_eq!(app.mode, Mode::Normal);
        assert!(app.menu.is_none());
        assert_eq!(
            app.status.as_ref().map(|status| status.text.as_str()),
            Some("Folder refreshed")
        );
    }

    #[test]
    fn tabs_render_and_respond_to_mouse() {
        let dir = TestDir::new();
        fs::write(dir.0.join("alpha.txt"), "alpha\n").unwrap();
        let mut app = App::new(dir.0.clone()).unwrap();
        let single = draw_text(&mut app, 110, 28);
        assert!(!single.contains('×'));

        app.on_key(press_mod(KeyCode::Char('t'), KeyModifiers::CONTROL));
        let text = draw_text(&mut app, 110, 28);
        assert!(text.contains('×'));
        assert_eq!(app.hits.tabs.len(), 2);
        assert_eq!(app.active_tab, 1);

        let first_tab = app.hits.tabs[0].0;
        app.on_mouse(left_click(first_tab.x + 2, first_tab.y));
        assert_eq!(app.active_tab, 0);

        draw(&mut app, 110, 28);
        let close_second = app.hits.tab_close[1].0;
        app.on_mouse(left_click(close_second.x, close_second.y));
        assert_eq!(app.tabs.len(), 1);
    }

    #[test]
    fn prompt_and_delete_dialogs_render_and_accept_mouse() {
        let dir = TestDir::new();
        fs::write(dir.0.join("alpha.txt"), "alpha\n").unwrap();
        let mut app = App::new(dir.0.clone()).unwrap();
        app.on_key(press(KeyCode::F(7)));
        let prompt_text = draw_text(&mut app, 100, 28);
        assert!(prompt_text.contains("New folder"));
        assert!(prompt_text.contains("Create a new folder here:"));
        assert!(prompt_text.contains("[ Cancel ]"));
        assert!(prompt_text.contains("[ Create ]"));

        for ch in "Notes".chars() {
            app.on_key(press(KeyCode::Char(ch)));
        }
        draw(&mut app, 100, 28);
        let create = app
            .hits
            .dialog_buttons
            .iter()
            .find(|(_, button)| *button == DialogButton::Confirm)
            .expect("create button")
            .0;
        app.on_mouse(left_click(create.x + 1, create.y));
        assert_eq!(app.mode, Mode::Normal);
        assert!(dir.0.join("Notes").is_dir());
        assert_eq!(app.selected_entry().unwrap().name, "Notes");

        // Delete confirmation dialog with mouse confirm.
        app.on_key(press(KeyCode::Delete));
        let confirm_text = draw_text(&mut app, 100, 28);
        assert!(confirm_text.contains("Delete items"));
        assert!(confirm_text.contains("Permanently delete this item?"));
        assert!(confirm_text.contains("This cannot be undone."));
        assert!(confirm_text.contains("[ Delete ]"));

        let delete = app
            .hits
            .dialog_buttons
            .iter()
            .find(|(_, button)| *button == DialogButton::Confirm)
            .expect("delete button")
            .0;
        app.on_mouse(left_click(delete.x + 1, delete.y));
        assert_eq!(app.mode, Mode::Normal);
        assert!(!dir.0.join("Notes").exists());
    }

    #[test]
    fn location_mode_renders_input_and_error() {
        let dir = TestDir::new();
        fs::create_dir(dir.0.join("docs")).unwrap();
        fs::write(dir.0.join("alpha.txt"), "alpha\n").unwrap();
        let mut app = App::new(dir.0.clone()).unwrap();

        app.on_key(press_mod(KeyCode::Char('l'), KeyModifiers::CONTROL));
        let text = draw_text(&mut app, 100, 28);
        assert!(text.contains("clear"));
        assert!(text.contains("home folder"));

        app.on_key(press_mod(KeyCode::Char('u'), KeyModifiers::CONTROL));
        for ch in "missing-dir".chars() {
            app.on_key(press(KeyCode::Char(ch)));
        }
        app.on_key(press(KeyCode::Enter));
        let error_text = draw_text(&mut app, 100, 28);
        assert!(error_text.contains("Cannot open"));
    }

    #[test]
    fn cut_items_are_marked_with_scissors_and_clipboard_status() {
        let dir = TestDir::new();
        fs::write(dir.0.join("alpha.txt"), "alpha\n").unwrap();
        let mut app = App::new(dir.0.clone()).unwrap();
        app.on_key(press(KeyCode::Char('x')));
        let text = draw_text(&mut app, 100, 28);
        assert!(text.contains('\u{f0c4}'), "cut row should show scissors");
        assert!(text.contains("Cut 1 item"));
        app.status = None;
        let text = draw_text(&mut app, 100, 28);
        assert!(text.contains("Clipboard: 1 item cut"));
        assert!(text.contains("copy/cut/paste"));
    }

    #[test]
    fn multi_selection_is_marked_in_list_and_status() {
        let dir = TestDir::new();
        fs::write(dir.0.join("alpha.txt"), "alpha\n").unwrap();
        fs::write(dir.0.join("beta.txt"), "beta\n").unwrap();
        let mut app = App::new(dir.0.clone()).unwrap();
        app.on_key(press(KeyCode::Char(' ')));
        app.on_key(press(KeyCode::Down));
        app.on_key(press(KeyCode::Char(' ')));
        let text = draw_text(&mut app, 120, 32);
        assert!(text.contains("2 selected"));
        assert!(text.contains('\u{f00c}'));
        assert!(text.contains("2 items selected"));
    }

    #[test]
    fn new_file_and_open_with_prompts_render() {
        let dir = TestDir::new();
        fs::create_dir(dir.0.join("docs")).unwrap();
        fs::write(dir.0.join("alpha.txt"), "alpha\n").unwrap();
        let mut app = App::new(dir.0.clone()).unwrap();

        app.on_key(press(KeyCode::Char('N')));
        let text = draw_text(&mut app, 100, 28);
        assert!(text.contains("New file"));
        assert!(text.contains("Create an empty file here:"));
        assert!(text.contains("[ Create ]"));
        app.on_key(press(KeyCode::Esc));

        // Folder sorted first and selected: "Open folder with".
        assert_eq!(app.selected_entry().unwrap().name, "docs");
        app.on_key(press(KeyCode::Char('o')));
        let text = draw_text(&mut app, 100, 28);
        assert!(text.contains("Open folder with"));
        assert!(text.contains("Open “docs” with an application or command:"));
        assert!(text.contains("Enter to open · Esc to cancel"));
        assert!(text.contains("[ Open ]"));
        app.on_key(press(KeyCode::Esc));

        app.on_key(press(KeyCode::Down));
        assert_eq!(app.selected_entry().unwrap().name, "alpha.txt");
        app.on_key(press(KeyCode::Char('o')));
        let text = draw_text(&mut app, 100, 28);
        assert!(text.contains("Open file with"));
        assert!(text.contains("Open “alpha.txt” with an application or command:"));
    }

    #[test]
    fn theme_settings_overlay_renders_and_responds_to_mouse() {
        let dir = TestDir::new();
        fs::write(dir.0.join("alpha.txt"), "alpha\n").unwrap();
        let mut app = App::new(dir.0.clone()).unwrap();
        draw(&mut app, 120, 30);
        let theme_button = app
            .hits
            .toolbar
            .iter()
            .find(|(_, action)| *action == ToolbarAction::Settings)
            .expect("theme toolbar button")
            .0;
        app.on_mouse(left_click(theme_button.x + 1, theme_button.y));
        assert_eq!(app.mode, Mode::Settings);

        let text = draw_text(&mut app, 100, 28);
        assert!(text.contains("Settings · themes"));
        assert!(text.contains("Themes — preview live:"));
        for theme in Theme::ALL {
            assert!(text.contains(theme.name()), "missing {}", theme.name());
        }
        assert!(text.contains("[ Apply ]"));
        assert!(text.contains("[ Cancel ]"));
        assert_eq!(colors().accent, Theme::TokyoNight.palette().accent);

        let dracula = app
            .hits
            .settings_rows
            .iter()
            .find(|(_, index)| Theme::ALL[*index] == Theme::Dracula)
            .expect("dracula row")
            .0;
        app.on_mouse(left_click(dracula.x + 4, dracula.y));
        assert_eq!(app.theme, Theme::Dracula);
        assert!(!app.settings_dirty);
        let text = draw_text(&mut app, 100, 28);
        assert!(text.contains("Settings · themes"));
        assert_eq!(colors().accent, Theme::Dracula.palette().accent);

        let cancel = app
            .hits
            .dialog_buttons
            .iter()
            .find(|(_, button)| *button == DialogButton::Cancel)
            .expect("cancel button")
            .0;
        app.on_mouse(left_click(cancel.x + 1, cancel.y));
        assert_eq!(app.mode, Mode::Normal);
        assert_eq!(app.theme, Theme::TokyoNight);
        assert!(!app.settings_dirty);

        app.on_key(press(KeyCode::Char('t')));
        app.on_key(press(KeyCode::Down));
        draw(&mut app, 100, 28);
        let apply = app
            .hits
            .dialog_buttons
            .iter()
            .find(|(_, button)| *button == DialogButton::Confirm)
            .expect("apply button")
            .0;
        app.on_mouse(left_click(apply.x + 1, apply.y));
        assert_eq!(app.mode, Mode::Normal);
        assert_eq!(app.theme, Theme::Dracula);
        assert!(app.settings_dirty);
        assert!(app.status.as_ref().unwrap().text.contains("Dracula"));
    }

    #[test]
    fn menus_and_settings_scroll_at_small_heights() {
        let dir = TestDir::new();
        fs::create_dir(dir.0.join("docs")).unwrap();
        fs::write(dir.0.join("alpha.txt"), "alpha\n").unwrap();
        let mut app = App::new(dir.0.clone()).unwrap();
        draw(&mut app, 44, 12);
        let row = app.hits.rows[0].0;
        app.on_mouse(right_click(row.x + 2, row.y));
        assert_eq!(app.mode, Mode::Menu);

        let settings_index = app
            .menu
            .as_ref()
            .unwrap()
            .items
            .iter()
            .position(|item| item.action == MenuAction::Settings)
            .unwrap();
        for _ in 0..app.menu.as_ref().unwrap().items.len() + 1 {
            if app.menu.as_ref().unwrap().selected == settings_index {
                break;
            }
            app.on_key(press(KeyCode::Down));
        }
        assert_eq!(app.menu.as_ref().unwrap().selected, settings_index);

        let text = draw_text(&mut app, 44, 12);
        assert!(text.contains("Theme settings"));
        let settings_item = app
            .hits
            .menu_items
            .iter()
            .find(|(_, action)| *action == MenuAction::Settings)
            .expect("scrolled settings item should be hit-testable")
            .0;
        app.on_mouse(left_click(settings_item.x + 2, settings_item.y));
        assert_eq!(app.mode, Mode::Settings);

        // At 44x12 only six of seven themes fit; End scrolls the list.
        draw(&mut app, 44, 12);
        assert!(app.hits.settings_rows.len() < Theme::ALL.len());
        app.on_key(press(KeyCode::End));
        let text = draw_text(&mut app, 44, 12);
        assert!(text.contains("Solarized Light"));
        assert!(
            app.hits
                .settings_rows
                .iter()
                .any(|(_, index)| Theme::ALL[*index] == Theme::SolarizedLight)
        );
    }

    #[test]
    fn active_theme_colors_folder_icons_in_list_and_preview() {
        let dir = TestDir::new();
        fs::create_dir_all(dir.0.join("docs").join("nested")).unwrap();

        let mut app = App::new(dir.0.clone()).unwrap();
        app.theme = Theme::Dracula;
        let backend = TestBackend::new(110, 30);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| render(frame, &mut app))
            .expect("render should not fail");
        let buffer = terminal.backend().buffer();
        let expected = Theme::Dracula.palette().folder;
        let mut folder_cells = 0;
        for y in 0..buffer.area.height {
            for x in 0..buffer.area.width {
                let Some(cell) = buffer.cell((x, y)) else {
                    continue;
                };
                if cell.symbol().contains('\u{f07b}') {
                    folder_cells += 1;
                    assert_eq!(
                        cell.fg, expected,
                        "folder glyph at ({x},{y}) should use the Dracula folder colour"
                    );
                }
            }
        }
        assert!(
            folder_cells >= 3,
            "expected folder glyphs in list and preview, found {folder_cells}"
        );
        assert_ne!(expected, Theme::TokyoNight.palette().folder);
    }

    #[test]
    fn decodes_images_into_centered_colored_halfblocks_in_the_preview() {
        let dir = TestDir::new();
        let image_path = dir.0.join("red.png");
        image::RgbImage::from_pixel(24, 16, image::Rgb([255, 0, 0]))
            .save(&image_path)
            .unwrap();

        let mut app = App::new(dir.0.clone()).unwrap();
        let backend = TestBackend::new(110, 30);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| render(frame, &mut app))
            .expect("render should not fail");

        let preview_area = app.hits.preview_area;
        assert!(preview_area.width > 0 && preview_area.height > 0);
        let buffer = terminal.backend().buffer();
        let mut red_cells = 0usize;
        for y in preview_area.top()..preview_area.bottom() {
            for x in preview_area.left()..preview_area.right() {
                let Some(cell) = buffer.cell((x, y)) else {
                    continue;
                };
                let red = ratatui::style::Color::Rgb(255, 0, 0);
                if cell.fg == red || cell.bg == red {
                    red_cells += 1;
                }
            }
        }
        assert!(
            red_cells > 40,
            "expected a colored half-block image, found {red_cells} red cells"
        );

        let text = draw_text(&mut app, 110, 30);
        assert!(text.contains("PNG image"));
        assert!(text.contains("Pixels"));
        assert!(text.contains("24 × 16"));
        assert!(!text.contains("Image preview is not available"));
    }

    #[test]
    fn key_settings_overlay_tabs_capture_and_keymap_driven_hints() {
        let dir = TestDir::new();
        fs::write(dir.0.join("alpha.txt"), "alpha\n").unwrap();
        let mut app = App::new(dir.0.clone()).unwrap();

        app.on_key(press_mod(KeyCode::Char('k'), KeyModifiers::CONTROL));
        assert_eq!(app.mode, Mode::Settings);
        assert_eq!(app.settings_section, SettingsSection::Keys);
        let text = draw_text(&mut app, 100, 28);
        assert!(text.contains("Settings · keys"));
        assert!(text.contains("Themes"));
        assert!(text.contains("Keyboard shortcuts"));
        assert!(text.contains("Keyboard shortcuts — changes apply immediately"));
        assert!(text.contains("Quit"));
        assert!(text.contains("q, Ctrl+C"));
        assert!(
            text.contains("Enter rebind · Del reset · R reset all · Ctrl+S apply · Tab section")
        );
        assert_eq!(app.hits.key_rows.len(), 7);

        // Tabs switch between theme settings and the shortcut editor.
        let themes_tab = app
            .hits
            .settings_tabs
            .iter()
            .find(|(_, section)| *section == SettingsSection::Themes)
            .expect("Themes tab")
            .0;
        app.on_mouse(left_click(themes_tab.x + 1, themes_tab.y));
        assert_eq!(app.mode, Mode::Settings);
        assert_eq!(app.settings_section, SettingsSection::Themes);
        let text = draw_text(&mut app, 100, 28);
        assert!(text.contains("Settings · themes"));
        assert!(text.contains("Themes — preview live:"));

        let keys_tab = app
            .hits
            .settings_tabs
            .iter()
            .find(|(_, section)| *section == SettingsSection::Keys)
            .expect("Keyboard shortcuts tab")
            .0;
        app.on_mouse(left_click(keys_tab.x + 1, keys_tab.y));
        assert_eq!(app.settings_section, SettingsSection::Keys);
        let _ = draw_text(&mut app, 100, 28);

        // Clicking a shortcut row selects it and starts key capture.
        let help_row = app
            .hits
            .key_rows
            .iter()
            .find(|(_, action)| *action == Action::Help)
            .expect("Help row")
            .0;
        app.on_mouse(left_click(help_row.x + 6, help_row.y));
        assert!(app.keys_capturing);
        assert_eq!(app.settings_key_selected, 1);
        let text = draw_text(&mut app, 100, 28);
        assert!(text.contains("Press a new shortcut for Show help — Esc cancels"));
        assert!(text.contains("Press a shortcut · Esc cancels"));

        app.on_key(press(KeyCode::F(1)));
        assert!(!app.keys_capturing);
        assert_eq!(
            app.keymap.chords(Action::Help),
            &[KeyChord::plain(KeyCode::F(1))]
        );
        let text = draw_text(&mut app, 100, 28);
        assert!(text.contains("Show help → F1"));
        assert!(text.contains("F1"));

        // Direct keymap changes are reflected in footer hints, help and menus.
        assert!(
            app.keymap
                .rebind(Action::CopyFiles, KeyChord::plain(KeyCode::Char('Y')))
                .changed
        );
        app.on_key(press(KeyCode::Esc));
        assert_eq!(app.mode, Mode::Normal);

        let text = draw_text(&mut app, 100, 28);
        assert!(text.contains("F1 help"), "footer should show F1 help");
        assert!(
            text.contains("Y/x/p copy/cut/paste"),
            "footer should use rebound copy key"
        );

        app.on_key(press(KeyCode::F(1)));
        assert_eq!(app.mode, Mode::Help);
        let text = draw_text(&mut app, 100, 28);
        assert!(text.contains("Y / x/Ctrl+X / p/Ctrl+V"));
        assert!(text.contains("F1 / q/Ctrl+C"));
        app.on_key(press(KeyCode::Esc));

        app.on_key(press(KeyCode::Char('m')));
        assert_eq!(app.mode, Mode::Menu);
        let copy_hint = app
            .menu
            .as_ref()
            .unwrap()
            .items
            .iter()
            .find(|item| item.action == MenuAction::Copy)
            .expect("Copy menu item")
            .hint
            .clone();
        assert_eq!(copy_hint, "Y");
        let text = draw_text(&mut app, 100, 28);
        assert!(text.contains("Copy"));
        assert!(text.contains("Y"));
    }
}
