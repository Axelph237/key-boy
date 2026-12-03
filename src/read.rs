use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use crate::binding::{Binding, Origin};
use crate::load::{self, App, Diag};
use crate::notation;

#[derive(Debug, Default)]
pub struct Stats {
    pub parsed: usize,
    pub skipped: Vec<String>,
}

pub struct Model {
    pub apps: Vec<App>,
    pub bindings: Vec<Binding>,
    pub diags: Vec<Diag>,
    pub stats: BTreeMap<String, Stats>,
}

pub fn load_model(dir: &Path) -> Model {
    let (apps, mut diags) = load::load(dir);
    let mut bindings = Vec::new();
    let mut stats = BTreeMap::new();
    for app in &apps {
        let mut st = Stats::default();
        let mut found = read_app(app, &mut diags, &mut st);
        merge_custom(app, &mut found, &mut diags);
        bindings.extend(found);
        stats.insert(app.name.clone(), st);
    }
    Model { apps, bindings, diags, stats }
}

/// Bindings the app has right now, from its config file and its `get` command.
pub fn read_app(app: &App, diags: &mut Vec<Diag>, st: &mut Stats) -> Vec<Binding> {
    let mut out = Vec::new();
    if let Some(path) = &app.config
        && !app.lines.is_empty()
    {
        match std::fs::read_to_string(path) {
            Ok(text) => read_config(app, path, &text, &mut out, st),
            Err(e) => diags.push(Diag { at: path.display().to_string(), msg: format!("{} config: {e}", app.name) }),
        }
    }
    if let Some(cmd) = &app.get {
        let mut got = Vec::new();
        match run(cmd) {
            Ok(text) => read_get(app, &text, &mut got, diags, st),
            Err(msg) => diags.push(Diag { at: format!("{} get", app.name), msg }),
        }
        got.retain(|g| !out.iter().any(|f| f.keys == g.keys && f.mode == g.mode && f.action == g.action));
        out.extend(got);
    }
    out
}

pub fn run(cmd: &str) -> Result<String, String> {
    let out = Command::new("sh").arg("-c").arg(cmd).output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("`{cmd}` failed ({}): {}", out.status, err.trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

pub const BEGIN: &str = ">>> key-boy >>>";
pub const END: &str = "<<< key-boy <<<";

fn read_config(app: &App, path: &Path, text: &str, out: &mut Vec<Binding>, st: &mut Stats) {
    let mut in_section = app.sections.is_empty();
    let mut section_mode: Option<String> = None;
    let mut managed = false;
    for (i, line) in text.lines().enumerate() {
        let n = i + 1;
        let t = line.trim();
        if t.ends_with(BEGIN) {
            managed = true;
            continue;
        }
        if t.ends_with(END) {
            managed = false;
            continue;
        }
        if !app.sections.is_empty() && t.starts_with('[') && t.ends_with(']') {
            let hit = app.sections.iter().find_map(|s| s.matches(t));
            in_section = hit.is_some();
            section_mode = hit.and_then(|f| f.mode);
            continue;
        }
        if !in_section {
            continue;
        }
        // Several patterns may match one line; the first whose keys parse wins.
        let mut first_err = None;
        let mut hit = None;
        for f in app.lines.iter().filter_map(|p| p.matches(line)) {
            match notation::parse(&app.notation, &app.symbols, f.keys.as_deref().unwrap_or("")) {
                Ok(keys) => {
                    hit = Some((keys, f));
                    break;
                }
                Err(e) => {
                    first_err.get_or_insert(e);
                }
            }
        }
        match (hit, first_err) {
            (Some((keys, f)), _) => {
                st.parsed += 1;
                let origin = if managed {
                    Origin::Managed { path: path.to_path_buf(), line: n }
                } else {
                    Origin::File { path: path.to_path_buf(), line: n }
                };
                out.push(Binding {
                    app: app.name.clone(),
                    keys,
                    action: f.action,
                    mode: f.mode.or_else(|| section_mode.clone()),
                    nickname: f.desc,
                    origin,
                });
            }
            (None, Some(e)) => st.skipped.push(format!("{}:{n}: {e}", path.display())),
            (None, None) => {}
        }
    }
}

fn read_get(app: &App, text: &str, out: &mut Vec<Binding>, diags: &mut Vec<Diag>, st: &mut Stats) {
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() < 2 {
            diags.push(Diag { at: format!("{} get line {}", app.name, i + 1), msg: format!("expected `keys<TAB>action`, got `{line}`") });
            continue;
        }
        let field = |j: usize| fields.get(j).map(|s| s.trim()).filter(|s| !s.is_empty()).map(str::to_string);
        match notation::parse(&app.notation, &app.symbols, fields[0]) {
            Ok(keys) => {
                st.parsed += 1;
                out.push(Binding {
                    app: app.name.clone(),
                    keys,
                    action: field(1),
                    mode: field(2),
                    nickname: field(3),
                    origin: Origin::Get,
                });
            }
            Err(e) => st.skipped.push(format!("get line {}: {e}", i + 1)),
        }
    }
}

pub fn same_action(a: &str, b: &str) -> bool {
    let norm = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    norm(a) == norm(b)
}

fn merge_custom(app: &App, found: &mut Vec<Binding>, diags: &mut Vec<Diag>) {
    for c in &app.custom {
        let at = || c.origin.to_string();
        match &c.action {
            Some(action) => {
                let applied = found.iter_mut().find(|b| {
                    b.keys == c.keys && b.same_mode(c) && b.action.as_deref().is_some_and(|a| same_action(a, action))
                });
                match applied {
                    Some(b) => b.nickname = c.nickname.clone().or(b.nickname.take()),
                    None => found.push(c.clone()),
                }
            }
            None => {
                let mut hit = false;
                for b in found.iter_mut().filter(|b| b.keys == c.keys && b.same_mode(c) && !matches!(b.origin, Origin::Custom { .. })) {
                    b.nickname = c.nickname.clone();
                    hit = true;
                }
                if !hit {
                    diags.push(Diag { at: at(), msg: format!("no {} binding on `{}` to name", app.name, c.keys) });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fixtures() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
    }

    fn model(name: &str, conf: &str) -> Model {
        let d = std::env::temp_dir().join(format!("kb-read-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("conf.conf"), conf.replace("FIX", &fixtures().display().to_string())).unwrap();
        load_model(&d)
    }

    fn of<'a>(m: &'a Model, app: &str) -> Vec<&'a Binding> {
        m.bindings.iter().filter(|b| b.app == app).collect()
    }

    #[test]
    fn fixtures_parse() {
        let m = model("fixtures", "app kitty\nconfig FIX/kitty.conf\nget true\napp rift\nconfig FIX/rift.toml\nsym alt+shift comb1\napp nvim\nget true\napp fish\nget true\n");
        let kitty = of(&m, "kitty");
        assert_eq!(kitty.len(), 38, "{:#?}", m.stats["kitty"]);
        assert!(m.stats["kitty"].skipped.is_empty(), "{:#?}", m.stats["kitty"]);
        let passthrough = kitty.iter().find(|b| b.keys.to_string() == "cmd+c").unwrap();
        assert_eq!(passthrough.mode.as_deref(), Some("var:in_editor"), "second line pattern reads --when-focus-on");
        assert_eq!(passthrough.action, None);
        let swap = kitty.iter().find(|b| b.keys.to_string() == "ctrl+enter>s").unwrap();
        assert_eq!(swap.action.as_deref(), Some("swap_with_window"));
        assert_eq!(swap.origin.to_string(), "kitty.conf:36");
        assert!(kitty.iter().any(|b| b.keys.to_string() == "ctrl+shift+f"));

        let rift = of(&m, "rift");
        assert_eq!(rift.len(), 41, "{:#?}", m.stats["rift"]);
        assert!(m.stats["rift"].skipped.is_empty(), "{:#?}", m.stats["rift"]);
        let mv = rift.iter().find(|b| b.keys.to_string() == "alt+shift+h").unwrap();
        assert_eq!(mv.action.as_deref(), Some(r#"{ move_node = "left" }"#));
        assert!(rift.iter().any(|b| b.keys.to_string() == "ctrl+alt+shift+space"));
        assert!(m.diags.is_empty(), "{:?}", m.diags);
    }

    #[test]
    fn get_format() {
        let m = model(
            "get",
            "app t\nget printf 'ctrl+a\\tone\\n# comment\\n\\nctrl+b\\ttwo\\tn\\tNick\\nbroken-line\\nctrl+nope\\tx\\n'\nmap ctrl+b two # Mine\nmap ctrl+y new # New\nmap ctrl+y # Named\nmap ctrl+z # Ghost\n",
        );
        let t = of(&m, "t");
        assert_eq!(t.len(), 3);
        assert_eq!(t[2].nickname.as_deref(), Some("New"), "nickname-only lines don't rename unapplied binds");
        assert_eq!(t[1].mode.as_deref(), Some("n"));
        assert_eq!(t[1].nickname.as_deref(), Some("Mine"), "custom nickname overrides desc");
        assert_eq!(m.stats["t"].skipped.len(), 1);
        let msgs: Vec<String> = m.diags.iter().map(|d| d.to_string()).collect();
        assert!(msgs.iter().any(|d| d.contains("broken-line")), "{msgs:?}");
        assert!(msgs.iter().any(|d| d.contains("no t binding on `ctrl+z`")), "{msgs:?}");
        assert!(msgs.iter().any(|d| d.contains("no t binding on `ctrl+y`")), "{msgs:?}");
    }

    #[test]
    fn failing_get_is_reported() {
        let m = model("getfail", "app t\nget exit 3\n");
        assert!(m.diags.iter().any(|d| d.at == "t get" && d.msg.contains("failed")), "{:?}", m.diags);
    }
}
