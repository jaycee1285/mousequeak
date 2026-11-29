//! DPI screen for the G305 current-DPI value. The G305 HID++ path currently
//! exposes one active DPI value here, not Squeak's five preset slots.

use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::app::App;
use mousequeak_core::proto::dpi::{DPI_MAX, DPI_MIN};

pub fn render(f: &mut Frame, area: Rect, app: &App) {
    let th = app.theme();
    let Some(s) = &app.settings else {
        f.render_widget(
            Paragraph::new(Line::styled("connecting…", Style::default().fg(th.dim))),
            area,
        );
        return;
    };

    let current = s.dpi.presets[0];
    let scale = if s.dpi.max > 0 { s.dpi.max } else { DPI_MAX };
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(2), Constraint::Min(0), Constraint::Length(1)])
        .split(area);

    f.render_widget(
        Paragraph::new(vec![
            Line::styled("  Current DPI · Enter to set a new value", Style::default().fg(th.dim)),
            Line::from(""),
        ]),
        rows[0],
    );

    let bar_w = (area.width as usize).saturating_sub(18).clamp(8, 48);
    let filled = (current as usize * bar_w / scale as usize).min(bar_w);
    let body = vec![
        Line::from(vec![
            Span::styled("  DPI  ", Style::default().fg(th.dim)),
            Span::styled(
                format!("{current:>5}  "),
                Style::default().fg(th.fg).add_modifier(Modifier::BOLD),
            ),
            Span::styled("█".repeat(filled), Style::default().fg(th.accent)),
            Span::styled("─".repeat(bar_w - filled), Style::default().fg(th.border)),
        ]),
        Line::from(""),
        Line::styled(
            "  Writes the mouse's active DPI, then refreshes from device read-back.",
            Style::default().fg(th.dim),
        ),
    ];
    f.render_widget(Paragraph::new(body), rows[1]);

    f.render_widget(Paragraph::new(footer(app)), rows[2]);
}

fn footer(app: &App) -> Line<'static> {
    let th = app.theme();
    let max = app
        .settings
        .as_ref()
        .map(|s| if s.dpi.max > 0 { s.dpi.max } else { DPI_MAX })
        .unwrap_or(DPI_MAX);
    Line::styled(
        format!("  range {DPI_MIN}–{max} · step 50 · current DPI"),
        Style::default().fg(th.dim),
    )
}
