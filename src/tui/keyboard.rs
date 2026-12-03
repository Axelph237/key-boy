/// US ANSI layout with an inverted-T arrow cluster. Each cap is (id, label, width in quarter units).
/// `id` is a canonical key name, a modifier name for the modifier caps, or "" for a gap.
pub type Cap = (&'static str, &'static str, u16);

pub const ROWS: &[&[Cap]] = &[
    &[
        ("esc", "esc", 8), ("f1", "f1", 4), ("f2", "f2", 4), ("f3", "f3", 4), ("f4", "f4", 4),
        ("f5", "f5", 4), ("f6", "f6", 4), ("f7", "f7", 4), ("f8", "f8", 4), ("f9", "f9", 4),
        ("f10", "f10", 4), ("f11", "f11", 4), ("f12", "f12", 8),
    ],
    &[
        ("grave", "`", 4), ("1", "1", 4), ("2", "2", 4), ("3", "3", 4), ("4", "4", 4),
        ("5", "5", 4), ("6", "6", 4), ("7", "7", 4), ("8", "8", 4), ("9", "9", 4),
        ("0", "0", 4), ("minus", "-", 4), ("equal", "=", 4), ("backspace", "bksp", 8),
    ],
    &[
        ("tab", "tab", 6), ("q", "q", 4), ("w", "w", 4), ("e", "e", 4), ("r", "r", 4),
        ("t", "t", 4), ("y", "y", 4), ("u", "u", 4), ("i", "i", 4), ("o", "o", 4),
        ("p", "p", 4), ("bracketleft", "[", 4), ("bracketright", "]", 4), ("backslash", "\\", 6),
    ],
    &[
        ("capslock", "caps", 7), ("a", "a", 4), ("s", "s", 4), ("d", "d", 4), ("f", "f", 4),
        ("g", "g", 4), ("h", "h", 4), ("j", "j", 4), ("k", "k", 4), ("l", "l", 4),
        ("semicolon", ";", 4), ("apostrophe", "'", 4), ("enter", "enter", 9),
    ],
    &[
        ("shift", "shift", 7), ("z", "z", 4), ("x", "x", 4), ("c", "c", 4), ("v", "v", 4),
        ("b", "b", 4), ("n", "n", 4), ("m", "m", 4), ("comma", ",", 4), ("period", ".", 4),
        ("slash", "/", 4), ("shift", "shift", 5), ("up", "↑", 4), ("", "", 4),
    ],
    &[
        ("fn", "fn", 4), ("ctrl", "ctrl", 4), ("alt", "alt", 4), ("cmd", "cmd", 5),
        ("space", "space", 21), ("cmd", "cmd", 5), ("alt", "alt", 5), ("left", "←", 4),
        ("down", "↓", 4), ("right", "→", 4),
    ],
];

pub fn row_quarters() -> u16 {
    ROWS.iter().map(|r| r.iter().map(|c| c.2).sum::<u16>()).max().unwrap_or(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn start_of(row: &[Cap], id: &str) -> u16 {
        row.iter().take_while(|c| c.0 != id).map(|c| c.2).sum()
    }

    #[test]
    fn rows_are_flush_and_up_sits_over_down() {
        assert!(ROWS.iter().all(|r| r.iter().map(|c| c.2).sum::<u16>() == 60), "every row spans the same width");
        assert_eq!(start_of(ROWS[4], "up"), start_of(ROWS[5], "down"));
    }
}
