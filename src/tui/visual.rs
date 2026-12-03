use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Paragraph};
use ratatui::Frame;

use super::keyboard::{row_quarters, ROWS};
use super::{app_color, State};
use crate::binding::Binding;
use crate::keys::{fmt_mods, parse_mod};

const IDLE: Color = Color::Rgb(202, 211, 245);
const EDGE: Color = Color::Rgb(110, 115, 141);
const HELD: Color = Color::Rgb(238, 212, 159);
const HEAT: [Color; 4] = [
    Color::Rgb(99, 140, 108),
    Color::Rgb(121, 172, 120),
    Color::Rgb(145, 200, 132),
    Color::Rgb(166, 228, 149),
];

fn visible<'a>(st: &'a State) -> impl Iterator<Item = &'a Binding> {
    st.model.bindings.iter().filter(|b| st.app.as_ref().is_none_or(|a| &b.app == a))
}

fn under_held<'a>(st: &'a State) -> impl Iterator<Item = &'a Binding> {
    visible(st).filter(|b| b.keys.first().mods == st.held)
}

pub fn draw(f: &mut Frame, st: &State) {
    let [body, footer] = Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(f.area());
    let s = scale(body.width);
    let kb_width = (row_quarters() * s + 2).min(body.width);
    let [left, right] = Layout::horizontal([Constraint::Length(kb_width), Constraint::Min(20)]).areas(body);
    draw_keyboard(f, st, left, s);
    draw_list(f, st, right);
    draw_footer(f, st, footer);
}

fn scale(width: u16) -> u16 {
    (width * 3 / 5 / row_quarters()).clamp(1, 2)
}

fn draw_keyboard(f: &mut Frame, st: &State, area: Rect, s: u16) {
    let title = match &st.app {
        Some(a) => format!(" {a} "),
        None => " all apps ".to_string(),
    };
    let block = Block::default().borders(Borders::ALL).title(title);
    let inner = block.inner(area);
    f.render_widget(block, area);
    let held_key = st.key.map(|k| k.cap());
    let left = inner.x + inner.width.saturating_sub(row_quarters() * s) / 2;
    for (r, row) in ROWS.iter().enumerate() {
        let y = inner.y + r as u16 * 3;
        let mut x = left;
        for &(id, label, quarters) in row.iter() {
            let w = quarters * s;
            let rect = Rect { x, y, width: w.saturating_sub(1), height: 3 };
            x += w;
            if id.is_empty() || rect.intersection(inner) != rect || rect.width < 3 {
                continue;
            }
            let color = match parse_mod(id) {
                Some(m) => if st.held.contains(m) { HELD } else { IDLE },
                None => {
                    let n = under_held(st).filter(|b| b.keys.first().key.cap() == id).count();
                    if held_key == Some(id) {
                        HELD
                    } else if n == 0 {
                        IDLE
                    } else {
                        HEAT[(n - 1).min(3)]
                    }
                }
            };
            draw_cap(f, rect, color, label);
        }
    }
}

/// A key drawn as a rounded box with no fill. Border and label share the state color; held keys are bold.
fn draw_cap(f: &mut Frame, r: Rect, color: Color, label: &str) {
    let edge = if color == IDLE { EDGE } else { color };
    let mut text = Style::default().fg(color);
    if color == HELD {
        text = text.add_modifier(Modifier::BOLD);
    }
    let block = Block::bordered().border_type(BorderType::Rounded).border_style(Style::default().fg(edge));
    let inner = block.inner(r);
    f.render_widget(block, r);
    f.render_widget(Paragraph::new(label).alignment(Alignment::Center).style(text), inner);
}

fn draw_list(f: &mut Frame, st: &State, area: Rect) {
    let mut hits: Vec<&Binding> = under_held(st)
        .filter(|b| st.key.is_none_or(|k| b.keys.first().key.cap() == k.cap()))
        .collect();
    hits.sort_by(|a, b| (&a.keys, &a.app).cmp(&(&b.keys, &b.app)));
    let chord = format!("{}{}", fmt_mods(st.held), st.key.map(|k| k.0).unwrap_or("_"));
    let block = Block::default().borders(Borders::ALL).title(format!(" {chord}  {} binds ", hits.len()));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let app_w = hits.iter().map(|b| b.app.len()).max().unwrap_or(0);
    let keys_w = hits.iter().map(|b| b.keys.to_string().len()).max().unwrap_or(0).min(24);
    let rows = inner.height as usize;
    let mut lines: Vec<Line> = hits
        .iter()
        .take(rows)
        .map(|b| {
            let mode = b.mode.as_deref().map(|m| format!(" [{m}]")).unwrap_or_default();
            Line::from(vec![
                Span::styled(format!("{:app_w$}  ", b.app), Style::default().fg(app_color(st, &b.app))),
                Span::styled(format!("{:keys_w$}  ", b.keys.to_string()), Style::default().add_modifier(Modifier::BOLD)),
                Span::raw(b.label().to_string()),
                Span::styled(mode, Style::default().add_modifier(Modifier::DIM)),
            ])
        })
        .collect();
    if hits.len() > rows && rows > 0 {
        lines.truncate(rows - 1);
        lines.push(Line::styled(format!("... {} more", hits.len() - rows + 1), Style::default().add_modifier(Modifier::DIM)));
    }
    f.render_widget(Paragraph::new(lines), inner);
}

fn draw_footer(f: &mut Frame, st: &State, area: Rect) {
    let mut parts = vec!["hold keys to explore".to_string(), "tab app".into(), "/ search".into(), "r reload".into(), "esc quit".into()];
    if !st.enhanced {
        parts.push("terminal can't report held keys: showing the last chord".into());
    }
    if !st.model.diags.is_empty() {
        let n = st.model.diags.len();
        parts.push(format!("{n} problem{} (kb check)", if n == 1 { "" } else { "s" }));
    }
    f.render_widget(Paragraph::new(parts.join("  ·  ")).style(Style::default().add_modifier(Modifier::DIM)), area);
}
