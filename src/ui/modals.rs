use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap},
    Frame,
};

use super::theme;
use crate::app::{App, InputMode, Modal, TextInput};
use crate::models::{format_usage_line, highest_numbered_step};

pub fn render(f: &mut Frame, app: &App) {
    let modal = match &app.modal {
        Some(m) => m,
        None => return,
    };

    match modal {
        Modal::Search { input } => render_search(f, input),
        Modal::CreateCommand {
            name_input,
            category_input,
            command_input,
            args_input,
            desc_input,
            cwd_input,
            focus_field,
        } => render_command_form(
            f,
            " Create New Command (n) ",
            name_input,
            category_input,
            command_input,
            args_input,
            desc_input,
            cwd_input,
            *focus_field,
            theme::GREEN,
        ),
        Modal::EditHeader {
            original_name,
            name_input,
            category_input,
            command_input,
            args_input,
            desc_input,
            cwd_input,
            focus_field,
        } => render_command_form(
            f,
            &format!(" Edit Command Header: {} (e) ", original_name),
            name_input,
            category_input,
            command_input,
            args_input,
            desc_input,
            cwd_input,
            *focus_field,
            theme::BLUE,
        ),
        Modal::QuickAppend {
            content_input,
            as_step,
            focus_field,
        } => render_quick_append(f, app, content_input, *as_step, *focus_field),
        Modal::ConfirmDelete { name, filename } => render_confirm_delete(f, name, filename),
        Modal::Help => render_help(f),
    }
}

fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}

fn render_input_spans(
    input: &TextInput,
    is_focused: bool,
    text_color: Color,
) -> Vec<Span<'static>> {
    if !is_focused {
        return vec![Span::styled(
            input.value.clone(),
            Style::default().fg(text_color),
        )];
    }

    let chars: Vec<char> = input.value.chars().collect();
    let cursor = input.cursor.min(chars.len());
    let before: String = chars[..cursor].iter().collect();
    let cursor_str: String = if cursor < chars.len() {
        chars[cursor].to_string()
    } else {
        " ".to_string()
    };
    let after: String = if cursor < chars.len() {
        chars[cursor + 1..].iter().collect()
    } else {
        String::new()
    };

    let cursor_bg = match input.mode {
        InputMode::Insert => theme::PURPLE,
        InputMode::Normal => theme::BLUE,
    };

    let mut spans = Vec::new();
    if !before.is_empty() {
        spans.push(Span::styled(before, Style::default().fg(text_color)));
    }
    spans.push(Span::styled(
        cursor_str,
        Style::default()
            .fg(theme::BG_DARK)
            .bg(cursor_bg)
            .add_modifier(Modifier::BOLD),
    ));
    if !after.is_empty() {
        spans.push(Span::styled(after, Style::default().fg(text_color)));
    }
    spans
}

fn render_search(f: &mut Frame, input: &TextInput) {
    let area = centered_rect(55, 22, f.area());
    f.render_widget(Clear, area);

    let block = Block::default()
        .title(" Search Commands (/) ")
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::PURPLE));

    let inner = block.inner(area);
    f.render_widget(block, area);

    let mut search_spans = vec![Span::styled(
        " ▶ ",
        Style::default()
            .fg(theme::PURPLE)
            .add_modifier(Modifier::BOLD),
    )];
    search_spans.extend(render_input_spans(input, true, theme::FG));

    let mode_hint = match input.mode {
        InputMode::Insert => "[INSERT] Esc:Normal │ Enter:Apply",
        InputMode::Normal => "[NORMAL] h/l/w/b/x/i/a │ Enter:Apply │ Esc:Cancel",
    };

    let lines = vec![
        Line::from(Span::styled(
            "Filter by command name, shell command, args, description, or body:",
            Style::default().fg(theme::FG_MUTED),
        )),
        Line::from(""),
        Line::from(search_spans),
        Line::from(""),
        Line::from(Span::styled(mode_hint, Style::default().fg(theme::COMMENT))),
    ];

    f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
}

#[allow(clippy::too_many_arguments)]
fn render_command_form(
    f: &mut Frame,
    title: &str,
    name_input: &TextInput,
    category_input: &TextInput,
    command_input: &TextInput,
    args_input: &TextInput,
    desc_input: &TextInput,
    cwd_input: &TextInput,
    focus_field: usize,
    border_color: Color,
) {
    let area = centered_rect(68, 62, f.area());
    f.render_widget(Clear, area);

    let block = Block::default()
        .title(title.to_string())
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border_color));

    let inner = block.inner(area);
    f.render_widget(block, area);

    let marker = |idx: usize| -> Span<'static> {
        if focus_field == idx {
            Span::styled("▶ ", Style::default().fg(border_color))
        } else {
            Span::raw("  ")
        }
    };

    let preview_name = if name_input.value.trim().is_empty() {
        "<name>"
    } else {
        name_input.value.trim()
    };
    let usage_preview = format_usage_line(preview_name, &args_input.value);

    let mut lines = vec![
        Line::from(vec![
            marker(0),
            Span::styled("Name:        ", Style::default().fg(theme::FG_MUTED)),
            Span::raw(""),
        ]),
        Line::from(vec![
            marker(1),
            Span::styled("Category:    ", Style::default().fg(theme::FG_MUTED)),
        ]),
        Line::from(vec![
            marker(2),
            Span::styled("Command:     ", Style::default().fg(theme::FG_MUTED)),
        ]),
        Line::from(vec![
            marker(3),
            Span::styled("Args:        ", Style::default().fg(theme::FG_MUTED)),
        ]),
        Line::from(vec![
            marker(4),
            Span::styled("Description: ", Style::default().fg(theme::FG_MUTED)),
        ]),
        Line::from(vec![
            marker(5),
            Span::styled("Cwd:         ", Style::default().fg(theme::FG_MUTED)),
        ]),
    ];

    lines[0]
        .spans
        .extend(render_input_spans(name_input, focus_field == 0, theme::PURPLE));
    lines[1]
        .spans
        .extend(render_input_spans(category_input, focus_field == 1, theme::BLUE));
    lines[2]
        .spans
        .extend(render_input_spans(command_input, focus_field == 2, theme::GREEN));
    lines[3]
        .spans
        .extend(render_input_spans(args_input, focus_field == 3, theme::CYAN));
    lines[4]
        .spans
        .extend(render_input_spans(desc_input, focus_field == 4, theme::YELLOW));
    lines[5]
        .spans
        .extend(render_input_spans(cwd_input, focus_field == 5, theme::FG));

    lines.push(Line::from(""));
    lines.push(Line::from(vec![
        Span::styled("  Usage Preview: ", Style::default().fg(theme::COMMENT)),
        Span::styled(usage_preview, Style::default().fg(theme::FG_MUTED)),
    ]));
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "Tab/↑/↓: Switch Field │ Enter: Save │ Esc: Normal/Cancel",
        Style::default().fg(theme::COMMENT),
    )));

    f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
}

fn render_quick_append(
    f: &mut Frame,
    app: &App,
    content_input: &TextInput,
    as_step: bool,
    focus_field: usize,
) {
    let area = centered_rect(65, 32, f.area());
    f.render_widget(Clear, area);

    let cmd_name = app
        .current_command()
        .map(|c| c.name.as_str())
        .unwrap_or("");
    let next_step = app
        .current_command()
        .map(|c| highest_numbered_step(&c.body) + 1)
        .unwrap_or(1);

    let block = Block::default()
        .title(format!(" Quick Append to {} (a) ", cmd_name))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::CYAN));

    let inner = block.inner(area);
    f.render_widget(block, area);

    let mut content_spans = vec![
        Span::styled(
            if focus_field == 0 { "▶ " } else { "  " },
            Style::default().fg(theme::CYAN),
        ),
        Span::styled("Text: ", Style::default().fg(theme::FG_MUTED)),
    ];
    content_spans.extend(render_input_spans(content_input, focus_field == 0, theme::FG));

    let checkbox = if as_step {
        format!("[x] Prefix as numbered step ({}. ...)", next_step)
    } else {
        "[ ] Append as plain paragraph".to_string()
    };

    let lines = vec![
        Line::from(content_spans),
        Line::from(""),
        Line::from(vec![
            Span::styled(
                if focus_field == 1 { "▶ " } else { "  " },
                Style::default().fg(theme::CYAN),
            ),
            Span::styled(checkbox, Style::default().fg(theme::GREEN)),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "Tab: Switch │ Space: Toggle Step │ Enter: Append │ Esc: Cancel",
            Style::default().fg(theme::COMMENT),
        )),
    ];

    f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
}

fn render_confirm_delete(f: &mut Frame, name: &str, filename: &str) {
    let area = centered_rect(50, 22, f.area());
    f.render_widget(Clear, area);

    let block = Block::default()
        .title(" Confirm Delete (d) ")
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::RED));

    let inner = block.inner(area);
    f.render_widget(block, area);

    let lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled("Delete command ", Style::default().fg(theme::FG)),
            Span::styled(
                name.to_string(),
                Style::default()
                    .fg(theme::RED)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!(" ({})?", filename), Style::default().fg(theme::COMMENT)),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "[y/Enter] Yes, delete   │   [n/Esc] Cancel",
            Style::default().fg(theme::FG_MUTED),
        )),
    ];

    f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
}

fn render_help(f: &mut Frame) {
    let area = centered_rect(70, 72, f.area());
    f.render_widget(Clear, area);

    let block = Block::default()
        .title(" octo-run Keyboard Shortcuts (?) ")
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::PURPLE));

    let inner = block.inner(area);
    f.render_widget(block, area);

    let row = |k: &'static str, d: &'static str| -> Line<'static> {
        Line::from(vec![
            Span::styled(
                format!("  {:<16}", k),
                Style::default()
                    .fg(theme::CYAN)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(d, Style::default().fg(theme::FG)),
        ])
    };

    let lines = vec![
        Line::from(Span::styled(
            "Navigation & Execution",
            Style::default()
                .fg(theme::PURPLE)
                .add_modifier(Modifier::BOLD),
        )),
        row("1 / 2 / Tab", "Switch focus between Commands and Detail panes"),
        row("j / k / ↑ / ↓", "Move selection or scroll detail pane"),
        row("J / K / PgDn/Up", "Fast-scroll detail pane"),
        row("g / G", "Jump to top / bottom"),
        row("Enter / x", "Run selected command (suspends TUI & returns on Enter)"),
        row("v / m", "Cycle Preview (Merged) / Preview (Template) / Raw"),
        Line::from(""),
        Line::from(Span::styled(
            "Authoring & Management",
            Style::default()
                .fg(theme::GREEN)
                .add_modifier(Modifier::BOLD),
        )),
        row("n", "New command"),
        row("e", "Edit command header / rename file"),
        row("a", "Quick-append note or step to body"),
        row("E", "Open selected .md file in $EDITOR"),
        row("d", "Delete selected command"),
        row("/", "Fuzzy filter commands"),
        row("y / c", "Copy 'run <name>' / Copy resolved command or markdown"),
        row("r", "Reload ./runs and vars.yml from disk"),
        row("q / Esc", "Clear filter or quit"),
    ];

    f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
}
