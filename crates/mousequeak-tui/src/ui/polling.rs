//! Polling screen: single-select rate list. ↑↓ pick, ↵ apply. `●` marks the
//! rate currently set on the device, `○` the others.

use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::Line,
    widgets::{List, ListItem, ListState, Paragraph},
};

use crate::app::App;
use mousequeak_core::proto::g305::report_rate_hz_from_code;

pub fn render(f: &mut Frame, area: Rect, app: &App) {
    let th = app.theme();
    let active_hz = app
        .settings
        .as_ref()
        .and_then(|s| report_rate_hz_from_code(s.polling.levels[0]));
    let rates = app.polling_rates();

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(2), Constraint::Min(0), Constraint::Length(1)])
        .split(area);

    f.render_widget(
        Paragraph::new(vec![
            Line::styled("  read-only: supported rates from device", Style::default().fg(th.dim)),
            Line::from(""),
        ]),
        rows[0],
    );

    let items: Vec<ListItem> = rates
        .iter()
        .map(|hz| {
            let mark = if Some(*hz) == active_hz { "●" } else { "○" };
            ListItem::new(Line::raw(format!("{mark} {hz} Hz")))
        })
        .collect();

    let list = List::new(items)
        .style(Style::default().fg(th.fg))
        .highlight_style(Style::default().bg(th.sel_bg).add_modifier(Modifier::BOLD))
        .highlight_symbol("▸ ");
    let mut state = ListState::default();
    state.select(Some(app.poll_sel));
    f.render_stateful_widget(list, rows[1], &mut state);

    f.render_widget(
        Paragraph::new(Line::styled("  supported rates from device", Style::default().fg(th.dim))),
        rows[2],
    );
}
