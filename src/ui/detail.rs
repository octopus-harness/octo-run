use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph, Wrap},
    Frame,
};

use super::theme;
use crate::app::{App, Pane, ViewMode};
use crate::format::{format_bytes, word_and_line_count};
use crate::models::parse_numbered_step_prefix;

pub fn render(f: &mut Frame, app: &App, area: Rect) {
    let is_focused = app.focused_pane == Pane::Detail;
    let border_color = if is_focused {
        theme::BLUE
    } else {
        theme::COMMENT
    };
    let border_type = if is_focused {
        BorderType::Double
    } else {
        BorderType::Rounded
    };

    let title_style = if is_focused {
        Style::default()
            .fg(theme::BLUE)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(theme::FG_MUTED)
    };

    let block_title = format!(" [2] Command Detail [{}] ", app.view_mode.label());

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(border_type)
        .border_style(Style::default().fg(border_color))
        .title(Span::styled(block_title, title_style));

    let inner = block.inner(area);
    f.render_widget(block, area);

    let doc = match app.current_command() {
        Some(d) => d,
        None => {
            let empty = Paragraph::new(Line::from(Span::styled(
                "No command selected",
                Style::default().fg(theme::COMMENT),
            )));
            f.render_widget(empty, inner);
            return;
        }
    };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(5),
            Constraint::Length(1),
            Constraint::Min(0),
        ])
        .split(inner);

    let (words, total_lines) = word_and_line_count(&doc.raw_content);
    let header_badge = if doc.has_executable_command() {
        Span::styled(" ✓ Runnable ", Style::default().fg(theme::GREEN))
    } else {
        Span::styled(
            " ⚠ No Command ('e' to set) ",
            Style::default().fg(theme::YELLOW),
        )
    };

    let (display_body, missing_vars) = match app.view_mode {
        ViewMode::PreviewMerged => {
            let res = app.vars.interpolate(&doc.body);
            (res.rendered, res.missing)
        }
        ViewMode::PreviewTemplate => (doc.body.clone(), Vec::new()),
        ViewMode::Raw => (String::new(), Vec::new()),
    };

    let mut meta_spans = vec![
        Span::styled(
            doc.name.clone(),
            Style::default()
                .fg(theme::PURPLE)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!(" ({})", doc.filename),
            Style::default().fg(theme::COMMENT),
        ),
        Span::raw(" · "),
        header_badge,
    ];

    if app.view_mode == ViewMode::PreviewMerged && !missing_vars.is_empty() {
        meta_spans.push(Span::raw(" · "));
        meta_spans.push(Span::styled(
            format!(" ⚠ {} missing var(s) ", missing_vars.len()),
            Style::default()
                .fg(theme::YELLOW)
                .add_modifier(Modifier::BOLD),
        ));
    }

    meta_spans.push(Span::styled(
        format!(
            " · {}w / {}L · {} · {}",
            words,
            total_lines,
            format_bytes(doc.size_bytes),
            doc.updated_at
        ),
        Style::default().fg(theme::COMMENT),
    ));

    let mut meta_lines = Vec::new();
    meta_lines.push(Line::from(meta_spans));

    let args_display = doc.display_args().unwrap_or("-");
    meta_lines.push(Line::from(vec![
        Span::styled("Usage:       ", Style::default().fg(theme::COMMENT)),
        Span::styled(
            doc.display_usage(),
            Style::default()
                .fg(theme::FG)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("   Args: ", Style::default().fg(theme::COMMENT)),
        Span::styled(args_display, Style::default().fg(theme::CYAN)),
    ]));

    let cwd_display = doc.display_cwd().unwrap_or("-");
    meta_lines.push(Line::from(vec![
        Span::styled("Category:    ", Style::default().fg(theme::COMMENT)),
        Span::styled(doc.display_category(), Style::default().fg(theme::BLUE)),
        Span::styled("   Cwd: ", Style::default().fg(theme::COMMENT)),
        Span::styled(cwd_display, Style::default().fg(theme::FG_MUTED)),
    ]));

    let cmd_preview = match doc.resolve_command_template() {
        Some(tpl) => {
            let text = if app.view_mode == ViewMode::PreviewMerged {
                app.vars.interpolate(&tpl).rendered
            } else {
                tpl
            };
            text.lines().next().unwrap_or("-").to_string()
        }
        None => "(none)".to_string(),
    };
    meta_lines.push(Line::from(vec![
        Span::styled("Command:     ", Style::default().fg(theme::COMMENT)),
        Span::styled(
            cmd_preview,
            Style::default()
                .fg(theme::GREEN)
                .add_modifier(Modifier::BOLD),
        ),
    ]));

    meta_lines.push(Line::from(vec![
        Span::styled("Description: ", Style::default().fg(theme::COMMENT)),
        Span::styled(
            doc.display_description(),
            Style::default().fg(theme::YELLOW),
        ),
    ]));

    f.render_widget(
        Paragraph::new(meta_lines).wrap(Wrap { trim: false }),
        chunks[0],
    );

    let divider = Paragraph::new(Line::from(Span::styled(
        "─".repeat(chunks[1].width as usize),
        Style::default().fg(theme::COMMENT),
    )));
    f.render_widget(divider, chunks[1]);

    let rendered_lines = match app.view_mode {
        ViewMode::PreviewMerged => {
            render_markdown_preview(&display_body, chunks[2].width as usize, false)
        }
        ViewMode::PreviewTemplate => {
            render_markdown_preview(&display_body, chunks[2].width as usize, true)
        }
        ViewMode::Raw => render_markdown_raw(&doc.raw_content),
    };

    let scroll_y = app.detail_scroll as u16;
    let body_paragraph = Paragraph::new(rendered_lines)
        .wrap(Wrap { trim: false })
        .scroll((scroll_y, 0));
    f.render_widget(body_paragraph, chunks[2]);
}

fn render_markdown_raw(raw: &str) -> Vec<Line<'static>> {
    let lines: Vec<&str> = raw.lines().collect();
    if lines.is_empty() {
        return vec![Line::from(Span::styled(
            "(empty file)",
            Style::default().fg(theme::COMMENT),
        ))];
    }

    let width = lines.len().to_string().len().max(2);
    lines
        .into_iter()
        .enumerate()
        .map(|(i, line)| {
            Line::from(vec![
                Span::styled(
                    format!("{:>width$} │ ", i + 1, width = width),
                    Style::default().fg(theme::COMMENT),
                ),
                Span::styled(line.to_string(), Style::default().fg(theme::FG)),
            ])
        })
        .collect()
}

fn render_markdown_preview(
    body: &str,
    width: usize,
    highlight_vars: bool,
) -> Vec<Line<'static>> {
    if body.trim().is_empty() {
        return vec![Line::from(Span::styled(
            "(no notes or body — press 'E' to edit in $EDITOR)",
            Style::default().fg(theme::COMMENT),
        ))];
    }

    let mut out = Vec::new();
    let mut in_code_block = false;

    for raw_line in body.lines() {
        let trimmed = raw_line.trim_start();

        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_code_block = !in_code_block;
            let label = trimmed.trim_start_matches('`').trim_start_matches('~').trim();
            let fence_text = if in_code_block && !label.is_empty() {
                format!("─── {} ───", label)
            } else {
                "──────────".to_string()
            };
            out.push(Line::from(Span::styled(
                fence_text,
                Style::default().fg(theme::COMMENT),
            )));
            continue;
        }

        if in_code_block {
            out.push(Line::from(Span::styled(
                format!("  {}", raw_line),
                Style::default().fg(theme::GREEN),
            )));
            continue;
        }

        if trimmed.is_empty() {
            out.push(Line::from(""));
            continue;
        }

        if let Some(rest) = trimmed.strip_prefix("### ") {
            out.push(Line::from(Span::styled(
                format!("   {}", rest),
                Style::default()
                    .fg(theme::CYAN)
                    .add_modifier(Modifier::BOLD),
            )));
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("## ") {
            out.push(Line::from(Span::styled(
                format!("  {}", rest),
                Style::default()
                    .fg(theme::BLUE)
                    .add_modifier(Modifier::BOLD),
            )));
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("# ") {
            out.push(Line::from(Span::styled(
                rest.to_string(),
                Style::default()
                    .fg(theme::PURPLE)
                    .add_modifier(Modifier::BOLD),
            )));
            continue;
        }

        if trimmed == "---" || trimmed == "***" || trimmed == "___" {
            out.push(Line::from(Span::styled(
                "─".repeat(width.max(10)),
                Style::default().fg(theme::COMMENT),
            )));
            continue;
        }

        if let Some((num, rest)) = parse_numbered_step_prefix(trimmed) {
            let mut spans = vec![Span::styled(
                format!("{}. ", num),
                Style::default()
                    .fg(theme::BLUE)
                    .add_modifier(Modifier::BOLD),
            )];
            spans.extend(parse_inline_spans(rest, highlight_vars));
            out.push(Line::from(spans));
            continue;
        }

        if let Some(rest) = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("* ")) {
            let mut spans = vec![Span::styled("  • ", Style::default().fg(theme::CYAN))];
            spans.extend(parse_inline_spans(rest, highlight_vars));
            out.push(Line::from(spans));
            continue;
        }

        out.push(Line::from(parse_inline_spans(raw_line, highlight_vars)));
    }

    out
}

fn parse_inline_spans(text: &str, highlight_vars: bool) -> Vec<Span<'static>> {
    let mut spans = Vec::new();
    let mut rem = text;

    while !rem.is_empty() {
        let next_tick = rem.find('`');
        let next_var = if highlight_vars { rem.find("{{") } else { None };

        match (next_tick, next_var) {
            (Some(t), v) if v.map(|vi| t < vi).unwrap_or(true) => {
                if t > 0 {
                    spans.push(Span::styled(
                        rem[..t].to_string(),
                        Style::default().fg(theme::FG),
                    ));
                }
                let after = &rem[t + 1..];
                if let Some(end_t) = after.find('`') {
                    spans.push(Span::styled(
                        after[..end_t].to_string(),
                        Style::default().fg(theme::CYAN),
                    ));
                    rem = &after[end_t + 1..];
                } else {
                    spans.push(Span::styled(
                        rem[t..].to_string(),
                        Style::default().fg(theme::FG),
                    ));
                    break;
                }
            }
            (_, Some(v)) => {
                if v > 0 {
                    spans.push(Span::styled(
                        rem[..v].to_string(),
                        Style::default().fg(theme::FG),
                    ));
                }
                let after = &rem[v..];
                if let Some(end_v) = after.find("}}") {
                    spans.push(Span::styled(
                        after[..end_v + 2].to_string(),
                        Style::default()
                            .fg(theme::CYAN)
                            .add_modifier(Modifier::BOLD),
                    ));
                    rem = &after[end_v + 2..];
                } else {
                    spans.push(Span::styled(
                        after.to_string(),
                        Style::default().fg(theme::FG),
                    ));
                    break;
                }
            }
            _ => {
                spans.push(Span::styled(rem.to_string(), Style::default().fg(theme::FG)));
                break;
            }
        }
    }

    spans
}
