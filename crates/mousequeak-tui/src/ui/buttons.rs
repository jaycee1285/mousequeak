//! Buttons screen: a table of button id → name → type → assignment. ↑↓ pick a
//! row, ↵ opens the action picker, d restores default, x disables, m macro.

use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{List, ListItem, ListState, Paragraph, Wrap},
};

use crate::app::App;
use mousequeak_core::proto::buttons::{friendly_name, is_present};
use mousequeak_core::remap::host_index;

pub fn render(f: &mut Frame, area: Rect, app: &App) {
    let th = app.theme();
    if app.buttons.is_empty() {
        f.render_widget(
            Paragraph::new(vec![
                Line::styled("loading buttons…", Style::default().fg(th.dim)),
                Line::styled("no read-only button rows yet", Style::default().fg(th.dim)),
            ]),
            area,
        );
        return;
    }

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Length(2), Constraint::Min(0), Constraint::Length(2)])
        .split(area);

    f.render_widget(
        Paragraph::new(app.remap.status.as_str())
            .style(Style::default().fg(if app.remap.active { th.accent } else { th.dim }))
            .wrap(Wrap { trim: true }),
        rows[0],
    );
    f.render_widget(
        Paragraph::new(vec![
            Line::styled("Host rows apply while running. Onboard rows are read-only.", Style::default().fg(th.dim)),
            Line::styled("   id  button     type         assignment", Style::default().fg(th.dim)),
        ]),
        rows[1],
    );

    let items: Vec<ListItem> = app
        .buttons
        .iter()
        .map(|b| {
            let locked = b.id == 0 && app.left_lock;
            let name = if b.display_type == "0x8100" || host_index(b.id).is_some() {
                ""
            } else {
                friendly_name(b.id).unwrap_or("")
            };
            let text = format!(
                "{id:>2}  {name:<9}  {ty:<11}  {label}{lock}",
                id = if host_index(b.id).is_some() { "-".to_string() } else { b.id.to_string() },
                name = name,
                ty = b.display_type,
                label = b.label,
                lock = if locked { "   🔒 locked" } else { "" },
            );
            let fg = if is_present(b) { th.fg } else { th.dim };
            ListItem::new(Line::styled(text, Style::default().fg(fg)))
        })
        .collect();

    let list = List::new(items)
        .highlight_style(Style::default().bg(th.sel_bg).add_modifier(Modifier::BOLD))
        .highlight_symbol("▸ ");
    let mut state = ListState::default();
    state.select(Some(app.button_cursor));
    f.render_stateful_widget(list, rows[2], &mut state);

    let hint = Line::from(vec![
        Span::styled("  ↵", Style::default().fg(th.accent)),
        Span::styled(" remap   ", Style::default().fg(th.dim)),
        Span::styled("d", Style::default().fg(th.accent)),
        Span::styled(" default   ", Style::default().fg(th.dim)),
        Span::styled("x", Style::default().fg(th.accent)),
        Span::styled(" disable   ", Style::default().fg(th.dim)),
        Span::styled("q", Style::default().fg(th.accent)),
        Span::styled(" quit / restore mouse", Style::default().fg(th.dim)),
    ]);
    f.render_widget(Paragraph::new(vec![hint, Line::styled(
        "Start with Back -> forward; test in a browser. d restores the selected row.",
        Style::default().fg(th.dim),
    )]), rows[3]);
}
