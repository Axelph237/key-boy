mod keyboard;
mod search;
mod visual;

use std::path::Path;

use ratatui::crossterm::event::{
    self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, KeyboardEnhancementFlags, ModifierKeyCode,
    PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
};
use ratatui::crossterm::{execute, terminal};
use ratatui::style::Color;

use crate::keys::{Key, Mods};
use crate::read::{self, Model};

#[derive(Clone, Copy, PartialEq)]
pub enum Screen {
    Visual,
    Search,
}

pub struct State {
    model: Model,
    screen: Screen,
    started_in: Screen,
    app: Option<String>,
    held: Mods,
    key: Option<Key>,
    enhanced: bool,
    query: String,
    selected: usize,
    quit: bool,
}

pub fn run(dir: &Path, screen: Screen, query: String) -> Result<(), String> {
    let model = read::load_model(dir);
    let mut terminal = ratatui::try_init().map_err(|e| e.to_string())?;
    let enhanced = terminal::supports_keyboard_enhancement().unwrap_or(false);
    let mut st = State {
        model,
        screen,
        started_in: screen,
        app: None,
        held: Mods::empty(),
        key: None,
        enhanced,
        query,
        selected: 0,
        quit: false,
    };
    set_enhancement(&st, true);
    let result = (|| -> std::io::Result<()> {
        while !st.quit {
            terminal.draw(|f| match st.screen {
                Screen::Visual => visual::draw(f, &st),
                Screen::Search => search::draw(f, &st),
            })?;
            if let Event::Key(k) = event::read()? {
                match st.screen {
                    Screen::Visual => visual_key(&mut st, k),
                    Screen::Search => search_key(&mut st, k),
                }
            }
        }
        Ok(())
    })();
    set_enhancement(&st, false);
    ratatui::restore();
    result.map_err(|e| e.to_string())
}

/// Bare-modifier reporting only makes sense in the keyboard view; search wants plain text input.
fn set_enhancement(st: &State, on: bool) {
    if !st.enhanced || st.screen != Screen::Visual {
        return;
    }
    let mut out = std::io::stdout();
    let _ = if on {
        execute!(
            out,
            PushKeyboardEnhancementFlags(
                KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES
                    | KeyboardEnhancementFlags::REPORT_EVENT_TYPES
                    | KeyboardEnhancementFlags::REPORT_ALL_KEYS_AS_ESCAPE_CODES
            )
        )
    } else {
        execute!(out, PopKeyboardEnhancementFlags)
    };
}

fn switch(st: &mut State, to: Screen) {
    set_enhancement(st, false);
    st.screen = to;
    st.held = Mods::empty();
    st.key = None;
    st.selected = 0;
    set_enhancement(st, true);
}

fn reload(st: &mut State) {
    st.model = read::load_model(&crate::load::config_dir());
    if st.app.as_ref().is_some_and(|a| !st.model.apps.iter().any(|x| &x.name == a)) {
        st.app = None;
    }
}

fn mods_of(m: KeyModifiers) -> Mods {
    let mut out = Mods::empty();
    for (k, v) in [
        (KeyModifiers::CONTROL, Mods::CTRL),
        (KeyModifiers::ALT, Mods::ALT),
        (KeyModifiers::SHIFT, Mods::SHIFT),
        (KeyModifiers::SUPER, Mods::CMD),
        (KeyModifiers::META, Mods::CMD),
    ] {
        if m.contains(k) {
            out |= v;
        }
    }
    out
}

fn modifier_bit(m: ModifierKeyCode) -> Option<Mods> {
    use ModifierKeyCode::*;
    Some(match m {
        LeftShift | RightShift => Mods::SHIFT,
        LeftControl | RightControl => Mods::CTRL,
        LeftAlt | RightAlt => Mods::ALT,
        LeftSuper | RightSuper | LeftMeta | RightMeta => Mods::CMD,
        _ => return None,
    })
}

fn key_of(code: KeyCode) -> Option<Key> {
    let name = match code {
        KeyCode::Char(c) => return Key::from_char(c.to_ascii_lowercase()),
        KeyCode::F(n) => return Key::parse(&format!("f{n}")),
        KeyCode::Enter => "enter",
        KeyCode::Esc => "esc",
        KeyCode::Tab | KeyCode::BackTab => "tab",
        KeyCode::Backspace => "backspace",
        KeyCode::Delete => "delete",
        KeyCode::Insert => "insert",
        KeyCode::Home => "home",
        KeyCode::End => "end",
        KeyCode::PageUp => "pageup",
        KeyCode::PageDown => "pagedown",
        KeyCode::Up => "up",
        KeyCode::Down => "down",
        KeyCode::Left => "left",
        KeyCode::Right => "right",
        KeyCode::CapsLock => "capslock",
        _ => return None,
    };
    Key::parse(name)
}

fn app_names(st: &State) -> Vec<String> {
    let mut names: Vec<String> = st.model.bindings.iter().map(|b| b.app.clone()).collect();
    names.sort();
    names.dedup();
    names
}

fn cycle_app(st: &mut State) {
    let names = app_names(st);
    st.app = match &st.app {
        None => names.first().cloned(),
        Some(cur) => names.iter().position(|n| n == cur).and_then(|i| names.get(i + 1)).cloned(),
    };
}

fn visual_key(st: &mut State, k: KeyEvent) {
    if let KeyCode::Modifier(m) = k.code {
        if let Some(bit) = modifier_bit(m) {
            st.held.set(bit, k.kind != KeyEventKind::Release);
        }
        return;
    }
    if k.kind == KeyEventKind::Release {
        if st.enhanced && key_of(k.code) == st.key {
            st.key = None;
        }
        return;
    }
    let mods = mods_of(k.modifiers);
    if mods.is_empty() {
        match k.code {
            KeyCode::Esc => return st.quit = true,
            KeyCode::Tab => return cycle_app(st),
            KeyCode::Char('/') => return switch(st, Screen::Search),
            KeyCode::Char('r') => return reload(st),
            _ => {}
        }
    }
    st.held = mods;
    st.key = key_of(k.code);
}

fn search_key(st: &mut State, k: KeyEvent) {
    if k.kind == KeyEventKind::Release {
        return;
    }
    match k.code {
        KeyCode::Esc => {
            if st.started_in == Screen::Visual {
                switch(st, Screen::Visual);
            } else {
                st.quit = true;
            }
        }
        KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => st.quit = true,
        KeyCode::Char('r') if k.modifiers.contains(KeyModifiers::CONTROL) => reload(st),
        KeyCode::Up => st.selected = st.selected.saturating_sub(1),
        KeyCode::Down => st.selected += 1,
        KeyCode::Backspace => {
            st.query.pop();
            st.selected = 0;
        }
        KeyCode::Char(c) => {
            st.query.push(c);
            st.selected = 0;
        }
        _ => {}
    }
}

const APP_COLORS: [Color; 6] = [
    Color::Rgb(138, 173, 244),
    Color::Rgb(166, 218, 149),
    Color::Rgb(245, 169, 127),
    Color::Rgb(198, 160, 246),
    Color::Rgb(139, 213, 202),
    Color::Rgb(238, 212, 159),
];

pub fn app_color(st: &State, app: &str) -> Color {
    let i = app_names(st).iter().position(|n| n == app).unwrap_or(0);
    APP_COLORS[i % APP_COLORS.len()]
}
