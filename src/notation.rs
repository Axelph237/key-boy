use crate::keys::{parse_fragment, parse_mod, Chord, Key, KeySeq, Mods, MOD_NAMES};

#[derive(Clone, Debug, PartialEq)]
pub enum Notation {
    Plus { mods: String, seq: String },
    Vim,
}

impl Default for Notation {
    fn default() -> Self {
        Notation::Plus { mods: "+".into(), seq: ">".into() }
    }
}

/// Canonical fragment <-> app token pairs from `sym` settings.
#[derive(Clone, Debug, Default)]
pub struct Symbols(pub Vec<(String, String)>);

impl Symbols {
    fn from_app(&self, token: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(_, app)| app.eq_ignore_ascii_case(token))
            .map(|(c, _)| c.as_str())
    }

    fn to_app<'a>(&'a self, canonical: &'a str) -> &'a str {
        self.0
            .iter()
            .find(|(c, _)| c == canonical)
            .map(|(_, a)| a.as_str())
            .unwrap_or(canonical)
    }
}

pub fn parse(n: &Notation, syms: &Symbols, s: &str) -> Result<KeySeq, String> {
    match n {
        Notation::Plus { mods, seq } => parse_plus(mods, seq, syms, s),
        Notation::Vim => parse_vim(s),
    }
}

pub fn format(n: &Notation, syms: &Symbols, keys: &KeySeq) -> String {
    match n {
        Notation::Plus { mods, seq } => keys
            .0
            .iter()
            .map(|c| {
                let mut parts: Vec<&str> = MOD_NAMES
                    .iter()
                    .filter(|(m, _)| c.mods.contains(*m))
                    .map(|(_, name)| syms.to_app(name))
                    .collect();
                parts.push(syms.to_app(c.key.0));
                parts.join(mods)
            })
            .collect::<Vec<_>>()
            .join(seq),
        Notation::Vim => keys.0.iter().map(format_vim_chord).collect(),
    }
}

fn parse_plus(mods_sep: &str, seq_sep: &str, syms: &Symbols, s: &str) -> Result<KeySeq, String> {
    let msep = match mods_sep.trim() {
        "" => "+",
        m => m,
    };
    let normalized = s.split(msep).map(str::trim).collect::<Vec<_>>().join(msep);
    let chords: Vec<&str> = if seq_sep.trim().is_empty() {
        normalized.split_whitespace().collect()
    } else {
        normalized.split(seq_sep.trim()).collect()
    };
    if chords.is_empty() {
        return Err(format!("empty key `{s}`"));
    }
    let chords = chords
        .iter()
        .map(|c| plus_chord(msep, syms, c).ok_or_else(|| format!("can't map key `{c}`")))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(KeySeq(chords))
}

fn plus_chord(msep: &str, syms: &Symbols, chord: &str) -> Option<Chord> {
    let doubled = format!("{msep}{msep}");
    let tokens: Vec<&str> = if chord == msep {
        vec![msep]
    } else if let Some(head) = chord.strip_suffix(doubled.as_str()) {
        head.split(msep).chain([msep]).collect()
    } else {
        chord.split(msep).collect()
    };
    let mut mods = Mods::empty();
    let mut key = None;
    for t in tokens {
        if let Some(frag) = syms.from_app(t) {
            let (m, k) = parse_fragment(frag)?;
            mods |= m;
            if k.is_some() {
                if key.is_some() {
                    return None;
                }
                key = k;
            }
        } else if let Some(m) = parse_mod(t) {
            mods |= m;
        } else {
            if key.is_some() {
                return None;
            }
            key = Some(Key::parse(t)?);
        }
    }
    Some(Chord { mods, key: key? })
}

const VIM_NAMES: &[(&str, &str)] = &[
    ("cr", "enter"),
    ("enter", "enter"),
    ("return", "enter"),
    ("esc", "esc"),
    ("tab", "tab"),
    ("space", "space"),
    ("bs", "backspace"),
    ("del", "delete"),
    ("insert", "insert"),
    ("home", "home"),
    ("end", "end"),
    ("pageup", "pageup"),
    ("pagedown", "pagedown"),
    ("up", "up"),
    ("down", "down"),
    ("left", "left"),
    ("right", "right"),
    ("lt", "less"),
    ("bslash", "backslash"),
    ("bar", "bar"),
];

fn parse_vim(s: &str) -> Result<KeySeq, String> {
    let mut chords = Vec::new();
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        if c == '<'
            && let Some(end) = rest.find('>')
            && end > 1
        {
            let inner = &rest[1..end];
            chords.push(vim_special(inner).ok_or_else(|| format!("can't map `<{inner}>`"))?);
            rest = &rest[end + 1..];
            continue;
        }
        chords.push(vim_char(c).ok_or_else(|| format!("can't map `{c}` in `{s}`"))?);
        rest = &rest[c.len_utf8()..];
    }
    if chords.is_empty() {
        return Err("empty key".into());
    }
    Ok(KeySeq(chords))
}

fn vim_char(c: char) -> Option<Chord> {
    if c.is_ascii_uppercase() {
        return Some(Chord { mods: Mods::SHIFT, key: Key::from_char(c.to_ascii_lowercase())? });
    }
    Some(Chord { mods: Mods::empty(), key: Key::from_char(c)? })
}

fn vim_special(inner: &str) -> Option<Chord> {
    let (mod_part, name) = match inner.strip_suffix("--") {
        Some(head) => (format!("{head}-"), "-"),
        None => match inner.rfind('-') {
            Some(i) => (inner[..=i].to_string(), &inner[i + 1..]),
            None => (String::new(), inner),
        },
    };
    let mut mods = Mods::empty();
    for m in mod_part.split('-').filter(|m| !m.is_empty()) {
        mods |= match m.to_ascii_uppercase().as_str() {
            "C" => Mods::CTRL,
            "S" => Mods::SHIFT,
            "A" | "M" => Mods::ALT,
            "D" => Mods::CMD,
            _ => return None,
        };
    }
    let lower = name.to_ascii_lowercase();
    if let Some((_, canon)) = VIM_NAMES.iter().find(|(v, _)| *v == lower) {
        return Some(Chord { mods, key: Key::parse(canon)? });
    }
    let mut chars = name.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        if c.is_ascii_uppercase() && !mods.contains(Mods::CTRL) {
            mods |= Mods::SHIFT;
        }
        return Some(Chord { mods, key: Key::from_char(c.to_ascii_lowercase())? });
    }
    if lower.starts_with('f') && lower[1..].parse::<u8>().is_ok() {
        return Some(Chord { mods, key: Key::parse(&lower)? });
    }
    None
}

fn vim_key_name(key: Key) -> String {
    if let Some((v, _)) = VIM_NAMES.iter().find(|(_, c)| *c == key.0) {
        return match *v {
            "cr" => "CR".into(),
            "bs" => "BS".into(),
            "lt" => "lt".into(),
            other => capitalize(other),
        };
    }
    match key.as_char() {
        Some(c) => c.to_string(),
        None => capitalize(key.0),
    }
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_ascii_uppercase().to_string() + c.as_str(),
        None => String::new(),
    }
}

fn format_vim_chord(c: &Chord) -> String {
    let plain = c.key.as_char().filter(|ch| !matches!(ch, '<' | ' ' | '|' | '\\'));
    if c.mods.is_empty()
        && let Some(ch) = plain
    {
        return ch.to_string();
    }
    if c.mods == Mods::SHIFT
        && let Some(ch) = plain.filter(char::is_ascii_lowercase)
    {
        return ch.to_ascii_uppercase().to_string();
    }
    let mut out = String::from("<");
    for (m, p) in [(Mods::CTRL, "C-"), (Mods::ALT, "M-"), (Mods::SHIFT, "S-"), (Mods::CMD, "D-")] {
        if c.mods.contains(m) {
            out.push_str(p);
        }
    }
    out.push_str(&vim_key_name(c.key));
    out.push('>');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plus(m: &str, s: &str) -> Notation {
        Notation::Plus { mods: m.into(), seq: s.into() }
    }

    fn syms(pairs: &[(&str, &str)]) -> Symbols {
        Symbols(pairs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect())
    }

    #[test]
    fn kitty() {
        let s = syms(&[("ctrl+shift", "kitty_mod")]);
        let n = plus("+", ">");
        assert_eq!(parse(&n, &s, "ctrl+enter>s").unwrap().to_string(), "ctrl+enter>s");
        assert_eq!(parse(&n, &s, "kitty_mod+f").unwrap().to_string(), "ctrl+shift+f");
        assert_eq!(parse(&n, &s, "page_up").unwrap().to_string(), "pageup");
        assert_eq!(parse(&n, &s, "ctrl++").unwrap().to_string(), "ctrl+plus");
        assert_eq!(format(&n, &s, &"cmd+shift+enter".parse().unwrap()), "shift+cmd+enter");
    }

    #[test]
    fn rift() {
        let s = syms(&[("alt", "Alt"), ("shift", "Shift"), ("alt+shift", "comb1")]);
        let n = plus(" + ", " ");
        assert_eq!(parse(&n, &s, "Alt + Shift + H").unwrap().to_string(), "alt+shift+h");
        assert_eq!(parse(&n, &s, "comb1 + Ctrl + Space").unwrap().to_string(), "ctrl+alt+shift+space");
        assert_eq!(parse(&n, &s, "Alt+Comma").unwrap().to_string(), "alt+comma");
        assert_eq!(format(&n, &s, &"alt+shift+h".parse().unwrap()), "Alt + Shift + h");
    }

    #[test]
    fn fish() {
        let n = plus("-", ">");
        let s = Symbols::default();
        assert_eq!(parse(&n, &s, "ctrl-c").unwrap().to_string(), "ctrl+c");
        assert_eq!(parse(&n, &s, "alt-left").unwrap().to_string(), "alt+left");
        assert_eq!(parse(&n, &s, "ctrl-alt-f").unwrap().to_string(), "ctrl+alt+f");
    }

    #[test]
    fn vim() {
        let s = Symbols::default();
        let p = |x: &str| parse(&Notation::Vim, &s, x).map(|k| k.to_string());
        assert_eq!(p("<C-S-x>").unwrap(), "ctrl+shift+x");
        assert_eq!(p(" ff").unwrap(), "space>f>f");
        assert_eq!(p("G").unwrap(), "shift+g");
        assert_eq!(p("[<C-T>").unwrap(), "bracketleft>ctrl+t");
        assert_eq!(p("<lt>").unwrap(), "less");
        assert_eq!(p("<C-->").unwrap(), "ctrl+minus");
        assert_eq!(p("<M-CR>").unwrap(), "alt+enter");
        assert!(p("<Plug>(Foo)").is_err());
        for x in ["<C-S-X>", "<Space>ff", "G", "<lt>", "<M-CR>", "<F5>", "gg"] {
            let k = parse(&Notation::Vim, &s, x).unwrap();
            let back = format(&Notation::Vim, &s, &k);
            assert_eq!(parse(&Notation::Vim, &s, &back).unwrap(), k, "{x} -> {back}");
        }
    }
}
