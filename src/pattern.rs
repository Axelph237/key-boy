use regex::Regex;

const FIELDS: [&str; 4] = ["keys", "action", "mode", "desc"];

#[derive(Clone, Debug)]
enum Part {
    Lit(String),
    Field(&'static str),
}

/// A `line` or `section` template such as `map {keys} {action}`.
/// One template both matches existing lines and renders new ones.
#[derive(Clone, Debug)]
pub struct Pattern {
    parts: Vec<Part>,
    regex: Regex,
}

#[derive(Debug, Default, PartialEq)]
pub struct Fields {
    pub keys: Option<String>,
    pub action: Option<String>,
    pub mode: Option<String>,
    pub desc: Option<String>,
}

impl Pattern {
    pub fn new(template: &str) -> Result<Pattern, String> {
        let parts = split(template)?;
        let mut re = String::from(r"^\s*");
        for (i, part) in parts.iter().enumerate() {
            match part {
                Part::Field(name) => {
                    let last = i == parts.len() - 1;
                    re.push_str(&format!("(?P<{name}>.+?)"));
                    if last {
                        re.push_str(r"\s*$");
                    }
                }
                Part::Lit(lit) => {
                    let before = i.checked_sub(1).map(|j| &parts[j]);
                    let after = parts.get(i + 1);
                    re.push_str(&lit_regex(lit, before, after));
                    if i == parts.len() - 1 {
                        re.push_str(r"\s*$");
                    }
                }
            }
        }
        let regex = Regex::new(&re).map_err(|e| format!("bad pattern `{template}`: {e}"))?;
        Ok(Pattern { parts, regex })
    }

    pub fn matches(&self, line: &str) -> Option<Fields> {
        let caps = self.regex.captures(line)?;
        let get = |n: &str| caps.name(n).map(|m| m.as_str().to_string());
        Some(Fields { keys: get("keys"), action: get("action"), mode: get("mode"), desc: get("desc") })
    }

    pub fn render(&self, f: &Fields) -> String {
        self.parts
            .iter()
            .map(|p| match p {
                Part::Lit(s) => s.as_str(),
                Part::Field("keys") => f.keys.as_deref().unwrap_or(""),
                Part::Field("action") => f.action.as_deref().unwrap_or(""),
                Part::Field("mode") => f.mode.as_deref().unwrap_or(""),
                Part::Field(_) => f.desc.as_deref().unwrap_or(""),
            })
            .collect()
    }
}

fn split(template: &str) -> Result<Vec<Part>, String> {
    let mut parts = Vec::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let close = rest[open..]
            .find('}')
            .map(|c| open + c)
            .ok_or_else(|| format!("unclosed `{{` in `{template}`"))?;
        let name = &rest[open + 1..close];
        let field = FIELDS
            .iter()
            .find(|f| **f == name)
            .ok_or_else(|| format!("unknown field `{{{name}}}` in `{template}`"))?;
        if open > 0 {
            parts.push(Part::Lit(rest[..open].to_string()));
        }
        if matches!(parts.last(), Some(Part::Field(_))) {
            return Err(format!("two fields with nothing between them in `{template}`"));
        }
        parts.push(Part::Field(field));
        rest = &rest[close + 1..];
    }
    if !rest.is_empty() {
        parts.push(Part::Lit(rest.to_string()));
    }
    Ok(parts)
}

/// Whitespace between two word-ish things must be present; next to punctuation it's optional.
fn lit_regex(lit: &str, before: Option<&Part>, after: Option<&Part>) -> String {
    let wordish_end = |p: Option<&Part>, at_start: bool| match p {
        Some(Part::Field(_)) => true,
        Some(Part::Lit(s)) => {
            let c = if at_start { s.chars().last() } else { s.chars().next() };
            c.is_some_and(|c| c.is_alphanumeric() || c == '_')
        }
        None => false,
    };
    let chars: Vec<char> = lit.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_whitespace() {
            let start = i;
            while i < chars.len() && chars[i].is_whitespace() {
                i += 1;
            }
            let left = if start == 0 {
                wordish_end(before, true)
            } else {
                chars[start - 1].is_alphanumeric()
            };
            let right = if i == chars.len() {
                wordish_end(after, false)
            } else {
                chars[i].is_alphanumeric()
            };
            out.push_str(if left && right { r"\s+" } else { r"\s*" });
        } else {
            out.push_str(&regex::escape(&chars[i].to_string()));
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip(template: &str, line: &str) -> Fields {
        let p = Pattern::new(template).unwrap();
        let f = p.matches(line).unwrap_or_else(|| panic!("`{template}` didn't match `{line}`"));
        assert_eq!(p.render(&f), line);
        f
    }

    #[test]
    fn kitty() {
        let f = round_trip("map {keys} {action}", "map ctrl+enter>s swap_with_window");
        assert_eq!(f.keys.as_deref(), Some("ctrl+enter>s"));
        assert_eq!(f.action.as_deref(), Some("swap_with_window"));
        let p = Pattern::new("map {keys} {action}").unwrap();
        let f = p.matches("  map   kitty_mod+f   launch --location=hsplit kitty  ").unwrap();
        assert_eq!(f.action.as_deref(), Some("launch --location=hsplit kitty"));
        assert!(p.matches("#map ctrl+f x").is_none());
    }

    #[test]
    fn rift() {
        let f = round_trip(r#""{keys}" = {action}"#, r#""Alt + Shift + H" = { move_node = "left" }"#);
        assert_eq!(f.keys.as_deref(), Some("Alt + Shift + H"));
        let p = Pattern::new(r#""{keys}" = {action}"#).unwrap();
        assert!(p.matches(r#""a"="b""#).is_some());
        let sec = Pattern::new("[binding_modes.{mode}]").unwrap();
        assert_eq!(sec.matches("[binding_modes.resize]").unwrap().mode.as_deref(), Some("resize"));
        assert!(sec.matches("[keys]").is_none());
    }

    #[test]
    fn nvim() {
        let f = round_trip(
            r#"vim.keymap.set("{mode}", "{keys}", "{action}")"#,
            r#"vim.keymap.set("n", "<leader>ff", "<cmd>Telescope find_files<cr>")"#,
        );
        assert_eq!(f.mode.as_deref(), Some("n"));
    }

    #[test]
    fn rejects_bad_templates() {
        assert!(Pattern::new("map {keys}{action}").is_err());
        assert!(Pattern::new("map {nope}").is_err());
    }
}
