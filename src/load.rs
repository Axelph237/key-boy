use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use crate::binding::{Binding, Origin};
use crate::keys::{parse_fragment, KeySeq};
use crate::notation::{Notation, Symbols};
use crate::pattern::Pattern;

const BUILTINS: &[(&str, &str)] = &[
    ("kitty", include_str!("../builtin/kitty.conf")),
    ("rift", include_str!("../builtin/rift.conf")),
    ("nvim", include_str!("../builtin/nvim.conf")),
    ("fish", include_str!("../builtin/fish.conf")),
];

/// Setting words, and whether each one can repeat.
const SETTINGS: &[(&str, bool)] = &[
    ("config", false),
    ("line", true),
    ("section", true),
    ("get", false),
    ("reload", false),
    ("notation", false),
    ("mods", false),
    ("seq", false),
    ("sym", true),
    ("write", false),
    ("anchor", false),
    ("comment", false),
];

#[derive(Clone, Debug)]
pub struct Diag {
    pub at: String,
    pub msg: String,
}

impl fmt::Display for Diag {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}: {}", self.at, self.msg)
    }
}

#[derive(Clone, Debug)]
pub struct WriteSpec {
    pub target: PathBuf,
    pub anchor: Option<String>,
    pub comment: String,
}

#[derive(Debug)]
pub struct App {
    pub name: String,
    pub config: Option<PathBuf>,
    pub lines: Vec<Pattern>,
    pub sections: Vec<Pattern>,
    pub get: Option<String>,
    pub reload: Option<String>,
    pub notation: Notation,
    pub symbols: Symbols,
    pub write: Option<WriteSpec>,
    pub custom: Vec<Binding>,
}

#[derive(Clone, Debug)]
struct Setting {
    value: String,
    file: PathBuf,
    line: usize,
}

impl Setting {
    fn at(&self) -> String {
        format!("{}:{}", self.file.display(), self.line)
    }
}

#[derive(Default)]
struct Raw {
    settings: BTreeMap<&'static str, Vec<Setting>>,
    maps: Vec<Binding>,
}

pub fn config_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("KB_CONFIG_DIR") {
        return PathBuf::from(d);
    }
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".config"));
    base.join("key-boy")
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

pub fn load(dir: &Path) -> (Vec<App>, Vec<Diag>) {
    let mut diags = Vec::new();
    let mut builtin: BTreeMap<String, Raw> = BTreeMap::new();
    for (name, text) in BUILTINS {
        parse_file(text, Path::new(&format!("<builtin>/{name}.conf")), name, &mut builtin, &mut diags);
    }

    let mut user: BTreeMap<String, Raw> = BTreeMap::new();
    let mut files = Vec::new();
    collect_confs(dir, &mut files);
    files.sort();
    for path in files {
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                parse_file(&text, &path, &stem, &mut user, &mut diags);
            }
            Err(e) => diags.push(Diag { at: path.display().to_string(), msg: e.to_string() }),
        }
    }

    let mut names: Vec<String> = builtin.keys().chain(user.keys()).cloned().collect();
    names.sort();
    names.dedup();
    let apps = names
        .into_iter()
        .map(|name| {
            let mut raw = builtin.remove(&name).unwrap_or_default();
            if let Some(u) = user.remove(&name) {
                for (word, values) in u.settings {
                    raw.settings.insert(word, values);
                }
                raw.maps = u.maps;
            }
            build(name, raw, &mut diags)
        })
        .collect();
    (apps, diags)
}

fn collect_confs(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_confs(&path, out);
        } else if path.extension().is_some_and(|e| e == "conf") {
            out.push(path);
        }
    }
}

fn parse_file(text: &str, path: &Path, default_app: &str, raws: &mut BTreeMap<String, Raw>, diags: &mut Vec<Diag>) {
    let mut app = default_app.to_string();
    let mut mode: Option<String> = None;
    for (i, line) in text.lines().enumerate() {
        let n = i + 1;
        let at = || format!("{}:{n}", path.display());
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if t.starts_with('[') && t.ends_with(']') {
            let inner = t[1..t.len() - 1].trim();
            mode = (!inner.is_empty()).then(|| inner.to_string());
            continue;
        }
        let (word, rest) = t.split_once(char::is_whitespace).unwrap_or((t, ""));
        let rest = rest.trim();
        match word {
            "app" => {
                app = rest.to_string();
                mode = None;
            }
            "map" => match parse_map(rest) {
                Ok((keys, action, nickname)) => raws.entry(app.clone()).or_default().maps.push(Binding {
                    app: app.clone(),
                    keys,
                    action,
                    mode: mode.clone(),
                    nickname,
                    origin: Origin::Custom { path: path.to_path_buf(), line: n },
                }),
                Err(msg) => diags.push(Diag { at: at(), msg }),
            },
            _ => match SETTINGS.iter().find(|(w, _)| *w == word) {
                Some((w, repeatable)) => {
                    let list = raws.entry(app.clone()).or_default().settings.entry(w).or_default();
                    if !repeatable
                        && let Some(prev) = list.last()
                        && prev.value != rest
                    {
                        diags.push(Diag {
                            at: at(),
                            msg: format!("`{w}` already set at {} for {app}; this one wins", prev.at()),
                        });
                    }
                    list.push(Setting { value: rest.to_string(), file: path.to_path_buf(), line: n });
                }
                None => diags.push(Diag { at: at(), msg: format!("unknown word `{word}`") }),
            },
        }
    }
}

/// `<keys> [action] [# nickname]`
fn parse_map(rest: &str) -> Result<(KeySeq, Option<String>, Option<String>), String> {
    let (keys, tail) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    if keys.is_empty() {
        return Err("`map` needs keys".into());
    }
    let keys: KeySeq = keys.parse()?;
    let tail = tail.trim();
    let bytes = tail.as_bytes();
    let hash = (0..bytes.len()).find(|&i| bytes[i] == b'#' && (i == 0 || bytes[i - 1].is_ascii_whitespace()));
    let (action, nickname) = match hash {
        Some(i) => (&tail[..i], Some(tail[i + 1..].trim())),
        None => (tail, None),
    };
    let action = action.trim().replace(r"\#", "#");
    Ok((
        keys,
        (!action.is_empty()).then_some(action),
        nickname.filter(|s| !s.is_empty()).map(str::to_string),
    ))
}

fn unquote(s: &str) -> &str {
    s.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(s)
}

pub fn expand(value: &str, relative_to: &Path) -> PathBuf {
    let mut out = String::new();
    let mut rest = value;
    if let Some(r) = rest.strip_prefix("~/") {
        out.push_str(&home().to_string_lossy());
        out.push('/');
        rest = r;
    }
    while let Some(i) = rest.find('$') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        let (name, next) = if let Some(b) = after.strip_prefix('{') {
            let end = b.find('}').unwrap_or(b.len());
            (&b[..end], &b[(end + 1).min(b.len())..])
        } else {
            let end = after.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(after.len());
            (&after[..end], &after[end..])
        };
        out.push_str(&std::env::var(name).unwrap_or_default());
        rest = next;
    }
    out.push_str(rest);
    let p = PathBuf::from(out);
    if p.is_relative() { relative_to.join(p) } else { p }
}

fn build(name: String, raw: Raw, diags: &mut Vec<Diag>) -> App {
    let one = |w: &str| raw.settings.get(w).and_then(|v| v.last());
    let all = |w: &str| raw.settings.get(w).map(Vec::as_slice).unwrap_or(&[]);
    let path_of = |s: &Setting| expand(&s.value, s.file.parent().unwrap_or(Path::new(".")));

    let patterns = |w: &str, diags: &mut Vec<Diag>| -> Vec<Pattern> {
        all(w)
            .iter()
            .filter_map(|s| Pattern::new(&s.value).map_err(|msg| diags.push(Diag { at: s.at(), msg })).ok())
            .collect()
    };
    let lines = patterns("line", diags);
    let sections = patterns("section", diags);

    let notation = match one("notation").map(|s| (s, s.value.as_str())) {
        Some((_, "vim")) => Notation::Vim,
        None | Some((_, "plus")) => Notation::Plus {
            mods: one("mods").map(|s| unquote(&s.value).to_string()).unwrap_or_else(|| "+".into()),
            seq: one("seq").map(|s| unquote(&s.value).to_string()).unwrap_or_else(|| ">".into()),
        },
        Some((s, other)) => {
            diags.push(Diag { at: s.at(), msg: format!("unknown notation `{other}`, using plus") });
            Notation::default()
        }
    };

    let symbols = Symbols(
        all("sym")
            .iter()
            .filter_map(|s| {
                let pair = s.value.split_once(char::is_whitespace).map(|(c, a)| (c.trim(), unquote(a.trim())));
                match pair {
                    Some((canon, token)) if parse_fragment(canon).is_some() => Some((canon.to_string(), token.to_string())),
                    _ => {
                        diags.push(Diag { at: s.at(), msg: format!("`sym {}` needs a canonical key and the app's token", s.value) });
                        None
                    }
                }
            })
            .collect(),
    );

    let config = one("config").map(path_of);
    let write = one("write").map(path_of).or_else(|| config.clone()).filter(|_| !lines.is_empty()).map(|target| WriteSpec {
        target,
        anchor: one("anchor").map(|s| s.value.clone()),
        comment: one("comment").map(|s| s.value.clone()).unwrap_or_else(|| "#".into()),
    });

    App {
        name,
        config,
        lines,
        sections,
        get: one("get").map(|s| s.value.clone()),
        reload: one("reload").map(|s| s.value.clone()),
        notation,
        symbols,
        write,
        custom: raw.maps,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kb-load-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for (path, text) in files {
            let p = d.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        d
    }

    fn app<'a>(apps: &'a [App], name: &str) -> &'a App {
        apps.iter().find(|a| a.name == name).unwrap()
    }

    #[test]
    fn settings_binds_apps_and_layering() {
        let d = dir("layering", &[
            ("kitty.conf", "config ./kitty.conf\nmap cmd+shift+enter new_window_with_cwd # New window here\nmap ctrl+c # Copy\n"),
            ("nested/all.conf", "app nvim\n[n]\nmap space>f>f <cmd>Telescope find_files<cr> # Find files\napp myapp\nline bind {keys} {action}\nline also {keys} {action}\nmap a echo \\# hi\n"),
            ("z.conf", "app kitty\nconfig ./other.conf\nbogus value\n"),
        ]);
        let (apps, diags) = load(&d);

        let kitty = app(&apps, "kitty");
        assert_eq!(kitty.config.as_deref(), Some(d.join("./other.conf").as_path()), "later path wins");
        assert_eq!(kitty.lines.len(), 2, "built-in lines kept when not overridden");
        assert_eq!(kitty.custom.len(), 2);
        assert_eq!(kitty.custom[0].nickname.as_deref(), Some("New window here"));
        assert_eq!(kitty.custom[1].action, None);

        let nvim = app(&apps, "nvim");
        assert_eq!(nvim.custom[0].mode.as_deref(), Some("n"));
        assert_eq!(nvim.custom[0].keys.to_string(), "space>f>f");
        assert_eq!(nvim.notation, Notation::Vim);

        let my = app(&apps, "myapp");
        assert_eq!(my.lines.len(), 2);
        assert_eq!(my.custom[0].action.as_deref(), Some("echo # hi"));
        assert!(my.custom[0].mode.is_none(), "app switch resets mode");

        let msgs: Vec<String> = diags.iter().map(|d| d.to_string()).collect();
        assert!(msgs.iter().any(|m| m.contains("z.conf:2") && m.contains("already set")), "{msgs:?}");
        assert!(msgs.iter().any(|m| m.contains("z.conf:3") && m.contains("unknown word `bogus`")), "{msgs:?}");
    }

    #[test]
    fn user_line_replaces_builtin_lines() {
        let d = dir("replace", &[("rift.conf", "line {keys} -> {action}\n")]);
        let (apps, _) = load(&d);
        let rift = app(&apps, "rift");
        assert_eq!(rift.lines.len(), 1);
        assert!(rift.lines[0].matches("a -> b").is_some());
        assert_eq!(rift.sections.len(), 2, "untouched built-in settings stay");
    }
}
