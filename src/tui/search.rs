use ratatui::layout::{Constraint, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::Frame;

use super::{app_color, State};
use crate::filter;

pub fn draw(f: &mut Frame, st: &State) {
    let [input, list, detail] =
        Layout::vertical([Constraint::Length(3), Constraint::Min(0), Constraint::Length(4)]).areas(f.area());
    let hits = filter::search(&st.model.bindings, &filter::parse(&st.query));
    let selected = st.selected.min(hits.len().saturating_sub(1));

    let prompt = Paragraph::new(Line::from(vec![Span::styled("> ", Style::default().fg(Color::Yellow)), Span::raw(&st.query)]))
        .block(Block::default().borders(Borders::ALL).title(format!(" search  {} binds ", hits.len())));
    f.render_widget(prompt, input);
    f.set_cursor_position((input.x + 3 + st.query.chars().count() as u16, input.y + 1));

    let rows = list.height as usize;
    let first = selected.saturating_sub(rows.saturating_sub(1));
    let app_w = hits.iter().map(|b| b.app.len()).max().unwrap_or(0);
    let keys_w = hits.iter().map(|b| b.keys.to_string().len()).max().unwrap_or(0).min(28);
    let lines: Vec<Line> = hits
        .iter()
        .enumerate()
        .skip(first)
        .take(rows)
        .map(|(i, b)| {
            let mode = b.mode.as_deref().map(|m| format!(" [{m}]")).unwrap_or_default();
            let line = Line::from(vec![
                Span::styled(format!(" {:app_w$}  ", b.app), Style::default().fg(app_color(st, &b.app))),
                Span::styled(format!("{:keys_w$}  ", b.keys.to_string()), Style::default().add_modifier(Modifier::BOLD)),
                Span::raw(b.label().to_string()),
                Span::styled(mode, Style::default().add_modifier(Modifier::DIM)),
            ]);
            if i == selected { line.style(Style::default().bg(Color::Rgb(54, 58, 79))) } else { line }
        })
        .collect();
    f.render_widget(Paragraph::new(lines), list);

    let info = match hits.get(selected) {
        Some(b) => vec![
            Line::from(format!("{}  {}", b.keys, b.origin)),
            Line::from(b.action.clone().unwrap_or_default()).style(Style::default().add_modifier(Modifier::DIM)),
        ],
        None => vec![Line::from("no matches")],
    };
    f.render_widget(
        Paragraph::new(info).block(Block::default().borders(Borders::TOP).title(" ↑↓ select · app:<name> mode:<m> · ctrl+r reload · esc back ")),
        detail,
    );
}
