use std::fmt;

bitflags::bitflags! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, PartialOrd, Ord)]
    pub struct Mods: u8 {
        const CTRL = 1;
        const ALT = 2;
        const SHIFT = 4;
        const CMD = 8;
    }
}

pub const MOD_NAMES: [(Mods, &str); 4] = [
    (Mods::CTRL, "ctrl"),
    (Mods::ALT, "alt"),
    (Mods::SHIFT, "shift"),
    (Mods::CMD, "cmd"),
];

pub fn parse_mod(s: &str) -> Option<Mods> {
    Some(match s.to_ascii_lowercase().as_str() {
        "ctrl" | "control" => Mods::CTRL,
        "alt" | "opt" | "option" => Mods::ALT,
        "shift" => Mods::SHIFT,
        "cmd" | "super" | "command" => Mods::CMD,
        _ => return None,
    })
}

const NAMED: &[&str] = &[
    "enter", "esc", "tab", "space", "backspace", "delete", "insert", "home", "end", "pageup",
    "pagedown", "up", "down", "left", "right", "capslock", "f1", "f2", "f3", "f4", "f5", "f6",
    "f7", "f8", "f9", "f10", "f11", "f12", "f13", "f14", "f15", "f16", "f17", "f18", "f19",
    "f20", "f21", "f22", "f23", "f24", "minus", "equal", "comma", "period", "slash",
    "backslash", "semicolon", "apostrophe", "grave", "bracketleft", "bracketright", "plus",
    "underscore", "colon", "question", "exclam", "at", "hash", "dollar", "percent", "caret",
    "ampersand", "asterisk", "parenleft", "parenright", "less", "greater", "quotedbl", "tilde",
    "bar", "braceleft", "braceright", "kp_0", "kp_1", "kp_2", "kp_3", "kp_4", "kp_5", "kp_6",
    "kp_7", "kp_8", "kp_9", "kp_add", "kp_subtract", "kp_multiply", "kp_divide", "kp_enter",
    "kp_decimal", "kp_equal",
];

const SINGLE: &[&str] = &[
    "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "r",
    "s", "t", "u", "v", "w", "x", "y", "z", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9",
];

const ALIASES: &[(&str, &str)] = &[
    ("return", "enter"),
    ("cr", "enter"),
    ("escape", "esc"),
    ("bs", "backspace"),
    ("del", "delete"),
    ("ins", "insert"),
    ("page_up", "pageup"),
    ("page_down", "pagedown"),
    ("pgup", "pageup"),
    ("pgdn", "pagedown"),
    ("arrowup", "up"),
    ("arrowdown", "down"),
    ("arrowleft", "left"),
    ("arrowright", "right"),
    ("caps_lock", "capslock"),
    ("dash", "minus"),
    ("equals", "equal"),
    ("dot", "period"),
    ("quote", "apostrophe"),
    ("singlequote", "apostrophe"),
    ("backtick", "grave"),
    ("lbracket", "bracketleft"),
    ("rbracket", "bracketright"),
    ("left_bracket", "bracketleft"),
    ("right_bracket", "bracketright"),
    ("bslash", "backslash"),
    ("lt", "less"),
    ("gt", "greater"),
    ("pipe", "bar"),
    ("-", "minus"),
    ("=", "equal"),
    (",", "comma"),
    (".", "period"),
    ("/", "slash"),
    ("\\", "backslash"),
    (";", "semicolon"),
    ("'", "apostrophe"),
    ("`", "grave"),
    ("[", "bracketleft"),
    ("]", "bracketright"),
    ("+", "plus"),
    ("_", "underscore"),
    (":", "colon"),
    ("?", "question"),
    ("!", "exclam"),
    ("@", "at"),
    ("#", "hash"),
    ("$", "dollar"),
    ("%", "percent"),
    ("^", "caret"),
    ("&", "ampersand"),
    ("*", "asterisk"),
    ("(", "parenleft"),
    (")", "parenright"),
    ("<", "less"),
    (">", "greater"),
    ("\"", "quotedbl"),
    ("~", "tilde"),
    ("|", "bar"),
    ("{", "braceleft"),
    ("}", "braceright"),
    (" ", "space"),
];

/// Physical cap a shifted symbol lives on, for the keyboard diagram.
const SHIFTED: &[(&str, &str)] = &[
    ("plus", "equal"),
    ("underscore", "minus"),
    ("colon", "semicolon"),
    ("question", "slash"),
    ("exclam", "1"),
    ("at", "2"),
    ("hash", "3"),
    ("dollar", "4"),
    ("percent", "5"),
    ("caret", "6"),
    ("ampersand", "7"),
    ("asterisk", "8"),
    ("parenleft", "9"),
    ("parenright", "0"),
    ("less", "comma"),
    ("greater", "period"),
    ("quotedbl", "apostrophe"),
    ("tilde", "grave"),
    ("bar", "backslash"),
    ("braceleft", "bracketleft"),
    ("braceright", "bracketright"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Key(pub &'static str);

impl Key {
    pub fn parse(s: &str) -> Option<Key> {
        let lower = s.to_ascii_lowercase();
        let name = ALIASES
            .iter()
            .find(|(a, _)| *a == lower)
            .map(|(_, c)| *c)
            .unwrap_or(&lower);
        SINGLE
            .iter()
            .chain(NAMED)
            .find(|k| **k == name)
            .map(|k| Key(k))
    }

    /// The canonical key for a typed character, if it has one.
    pub fn from_char(c: char) -> Option<Key> {
        Key::parse(c.encode_utf8(&mut [0; 4]))
    }

    /// The character this key types, for notations that write plain characters.
    pub fn as_char(self) -> Option<char> {
        if self.0.len() == 1 {
            return self.0.chars().next();
        }
        ALIASES
            .iter()
            .find(|(a, c)| *c == self.0 && a.chars().count() == 1)
            .and_then(|(a, _)| a.chars().next())
    }

    pub fn cap(self) -> &'static str {
        SHIFTED
            .iter()
            .find(|(k, _)| *k == self.0)
            .map(|(_, c)| *c)
            .unwrap_or(self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Chord {
    pub mods: Mods,
    pub key: Key,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct KeySeq(pub Vec<Chord>);

impl KeySeq {
    pub fn first(&self) -> &Chord {
        &self.0[0]
    }
}

pub fn fmt_mods(mods: Mods) -> String {
    MOD_NAMES
        .iter()
        .filter(|(m, _)| mods.contains(*m))
        .map(|(_, n)| format!("{n}+"))
        .collect()
}

impl fmt::Display for Chord {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}{}", fmt_mods(self.mods), self.key.0)
    }
}

impl fmt::Display for KeySeq {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for (i, c) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_str(">")?;
            }
            write!(f, "{c}")?;
        }
        Ok(())
    }
}

/// Parses one chord written canonically, e.g. `ctrl+shift+enter`.
/// A fragment of only mods (`ctrl+shift`) yields `key: None`.
pub fn parse_fragment(s: &str) -> Option<(Mods, Option<Key>)> {
    let mut mods = Mods::empty();
    let mut key = None;
    let parts: Vec<&str> = split_keep_plus(s);
    for (i, part) in parts.iter().enumerate() {
        if let Some(m) = parse_mod(part) {
            mods |= m;
        } else if i == parts.len() - 1 {
            key = Some(Key::parse(part)?);
        } else {
            return None;
        }
    }
    Some((mods, key))
}

/// Splits on `+`, treating a trailing `+` as the key itself (`ctrl++`).
fn split_keep_plus(s: &str) -> Vec<&str> {
    if s == "+" {
        return vec!["+"];
    }
    if let Some(head) = s.strip_suffix("++") {
        let mut v: Vec<&str> = head.split('+').collect();
        v.push("+");
        return v;
    }
    s.split('+').collect()
}

impl std::str::FromStr for KeySeq {
    type Err = String;

    fn from_str(s: &str) -> Result<KeySeq, String> {
        let s = s.trim();
        if s.is_empty() {
            return Err("empty key expression".into());
        }
        let chords = s
            .split('>')
            .map(|c| match parse_fragment(c.trim()) {
                Some((mods, Some(key))) => Ok(Chord { mods, key }),
                _ => Err(format!("bad key `{c}` in `{s}`")),
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(KeySeq(chords))
    }
}

/// True when one sequence is a prefix of the other, equal sequences included.
pub fn overlaps(a: &KeySeq, b: &KeySeq) -> bool {
    a.0.iter().zip(&b.0).all(|(x, y)| x == y)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seq(s: &str) -> KeySeq {
        s.parse().unwrap()
    }

    #[test]
    fn canonical_round_trip() {
        for s in ["ctrl+enter>s", "shift+cmd+enter", "space>f>f", "ctrl+alt+shift+cmd+f12"] {
            assert_eq!(seq(s).to_string(), s);
        }
        assert_eq!(seq("Shift+Ctrl+A").to_string(), "ctrl+shift+a");
        assert_eq!(seq("super+return").to_string(), "cmd+enter");
        assert!("ctrl+nope".parse::<KeySeq>().is_err());
        assert!("ctrl".parse::<KeySeq>().is_err());
    }

    #[test]
    fn overlap_rules() {
        assert!(overlaps(&seq("ctrl+a"), &seq("ctrl+a")));
        assert!(overlaps(&seq("ctrl+a"), &seq("ctrl+a>b")));
        assert!(overlaps(&seq("ctrl+a>b"), &seq("ctrl+a")));
        assert!(!overlaps(&seq("ctrl+a>b"), &seq("ctrl+a>c")));
        assert!(!overlaps(&seq("ctrl+a"), &seq("ctrl+shift+a")));
    }

    #[test]
    fn caps() {
        assert_eq!(Key::parse("+").unwrap().cap(), "equal");
        assert_eq!(Key::parse("plus").unwrap().cap(), "equal");
        assert_eq!(Key::parse("h").unwrap().cap(), "h");
        assert_eq!(Key::parse("lt").unwrap().as_char(), Some('<'));
    }
}
