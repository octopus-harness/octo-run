use ratatui::{
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, List, ListItem, ListState, Paragraph},
    Frame,
};

use super::theme;
use crate::app::{App, Pane};
use crate::format::truncate_width;

pub fn render(f: &mut Frame, app: &App, area: Rect) {
    let is_focused = app.focused_pane == Pane::CommandList;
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

    let title = format!(" [1] Commands ({}) ", app.filtered_commands.len());

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(border_type)
        .border_style(Style::default().fg(border_color))
        .title(Span::styled(title, title_style));

    let inner = block.inner(area);
    f.render_widget(block, area);

    if app.filtered_commands.is_empty() {
        let msg = if app.search_query.is_some() {
            "No matching commands (press Esc to clear filter)"
        } else {
            "No commands in ./runs (press 'n' to create one)"
        };
        let empty = Paragraph::new(Line::from(Span::styled(
            msg,
            Style::default().fg(theme::COMMENT),
        )));
        f.render_widget(empty, inner);
        return;
    }

    let max_w = inner.width as usize;

    let items: Vec<ListItem> = app
        .filtered_commands
        .iter()
        .enumerate()
        .map(|(idx, doc)| {
            let is_selected = idx == app.selected_index;
            let cursor = if is_selected { "▶ " } else { "  " };

            let name_style = if is_selected && is_focused {
                Style::default()
                    .fg(theme::CYAN)
                    .add_modifier(Modifier::BOLD)
            } else if is_selected {
                Style::default()
                    .fg(theme::FG)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme::PURPLE)
            };

            let mut line1_spans = vec![
                Span::styled(
                    cursor,
                    if is_selected {
                        Style::default()
                            .fg(theme::BLUE)
                            .add_modifier(Modifier::BOLD)
                    } else {
                        Style::default().fg(theme::COMMENT)
                    },
                ),
                Span::styled(doc.name.clone(), name_style),
            ];

            if !doc.has_executable_command() {
                line1_spans.push(Span::raw(" "));
                line1_spans.push(Span::styled(
                    "[!no cmd]",
                    Style::default().fg(theme::YELLOW),
                ));
            }

            let sub_text = match doc.display_command() {
                Some(cmd) => {
                    let first_line = cmd.lines().next().unwrap_or("");
                    match doc.display_args() {
                        Some(args) => format!("→ {} {}", first_line, args),
                        None => format!("→ {}", first_line),
                    }
                }
                None => doc.display_description().to_string(),
            };
            let line2_text = truncate_width(&sub_text, max_w.saturating_sub(4));
            let line2_style = if is_selected {
                Style::default().fg(theme::GREEN)
            } else {
                Style::default().fg(theme::COMMENT)
            };

            let line2 = Line::from(vec![
                Span::raw("    "),
                Span::styled(line2_text, line2_style),
            ]);

            ListItem::new(vec![Line::from(line1_spans), line2])
        })
        .collect();

    let mut state = ListState::default();
    state.select(Some(app.selected_index));

    let list = List::new(items);
    f.render_stateful_widget(list, inner, &mut state);
}
