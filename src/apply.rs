use std::path::PathBuf;

use crate::binding::{Binding, Origin};
use crate::keys::overlaps;
use crate::load::App;
use crate::notation;
use crate::pattern::Fields;
use crate::read::{same_action, BEGIN, END};

pub struct Overlap {
    pub bind: Binding,
    pub existing: Vec<Binding>,
    pub written: bool,
}

pub struct Plan {
    pub app: String,
    pub target: PathBuf,
    pub old_block: Vec<String>,
    pub new_block: Vec<String>,
    pub new_text: String,
    pub changed: bool,
    pub overlaps: Vec<Overlap>,
}

/// Works out the new managed block for `app`. `current` is what the app has now (`read::read_app`).
pub fn plan(app: &App, current: &[Binding], force: bool) -> Result<Option<Plan>, String> {
    let binds: Vec<&Binding> = app.custom.iter().filter(|b| b.action.is_some()).collect();
    let Some(spec) = &app.write else {
        if binds.is_empty() {
            return Ok(None);
        }
        return Err(format!("{}: no write target (needs `line` and `config` or `write`)", app.name));
    };
    let text = match std::fs::read_to_string(&spec.target) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("{}: {e}", spec.target.display())),
    };
    let lines: Vec<&str> = text.lines().collect();
    let block = find_block(&lines);
    if binds.is_empty() && block.is_none() {
        return Ok(None);
    }
    let old_block: Vec<String> = block.map(|(b, e)| lines[b + 1..e].iter().map(|s| s.to_string()).collect()).unwrap_or_default();
    let old_parsed: Vec<Binding> = old_block.iter().filter_map(|l| parse_line(app, l)).collect();

    let existing: Vec<&Binding> = current
        .iter()
        .filter(|b| !matches!(b.origin, Origin::Managed { .. }))
        .filter(|b| !old_parsed.iter().any(|o| is_same(o, b)))
        .collect();

    let mut new_block = Vec::new();
    let mut found_overlaps = Vec::new();
    for bind in binds {
        let clashing: Vec<Binding> = existing
            .iter()
            .filter(|e| e.same_mode(bind) && overlaps(&e.keys, &bind.keys) && !is_same(e, bind))
            .map(|e| (*e).clone())
            .collect();
        let write = clashing.is_empty() || force;
        if !clashing.is_empty() {
            found_overlaps.push(Overlap { bind: bind.clone(), existing: clashing, written: force });
        }
        if write {
            let pattern = &app.lines[0];
            new_block.push(pattern.render(&Fields {
                keys: Some(notation::format(&app.notation, &app.symbols, &bind.keys)),
                action: bind.action.clone(),
                mode: bind.mode.clone(),
                desc: bind.nickname.clone(),
            }));
        }
    }

    let new_text = splice(&text, &lines, block, &new_block, &spec.comment, spec.anchor.as_deref());
    Ok(Some(Plan {
        app: app.name.clone(),
        target: spec.target.clone(),
        changed: new_text != text,
        old_block,
        new_block,
        new_text,
        overlaps: found_overlaps,
    }))
}

fn is_same(a: &Binding, b: &Binding) -> bool {
    a.keys == b.keys
        && a.same_mode(b)
        && match (&a.action, &b.action) {
            (Some(x), Some(y)) => same_action(x, y),
            _ => false,
        }
}

fn parse_line(app: &App, line: &str) -> Option<Binding> {
    let f = app.lines.iter().find_map(|p| p.matches(line))?;
    let keys = notation::parse(&app.notation, &app.symbols, &f.keys?).ok()?;
    Some(Binding { app: app.name.clone(), keys, action: f.action, mode: f.mode, nickname: None, origin: Origin::Get })
}

fn find_block(lines: &[&str]) -> Option<(usize, usize)> {
    let b = lines.iter().position(|l| l.trim().ends_with(BEGIN))?;
    let e = lines[b..].iter().position(|l| l.trim().ends_with(END))? + b;
    Some((b, e))
}

fn splice(text: &str, lines: &[&str], block: Option<(usize, usize)>, body: &[String], comment: &str, anchor: Option<&str>) -> String {
    let mut out: Vec<String> = lines.iter().map(|s| s.to_string()).collect();
    match block {
        Some((b, e)) => {
            out.splice(b + 1..e, body.iter().cloned());
        }
        None => {
            let mut new = vec![format!("{comment} {BEGIN}")];
            new.extend(body.iter().cloned());
            new.push(format!("{comment} {END}"));
            let at = anchor
                .and_then(|a| lines.iter().position(|l| l.trim() == a.trim()))
                .map(|i| i + 1)
                .unwrap_or(out.len());
            out.splice(at..at, new);
        }
    }
    let mut s = out.join("\n");
    if text.is_empty() || text.ends_with('\n') {
        s.push('\n');
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::read;
    use std::path::Path;

    struct Fixture {
        dir: PathBuf,
    }

    impl Fixture {
        fn new(name: &str, conf: &str, files: &[(&str, &str)]) -> Fixture {
            let dir = std::env::temp_dir().join(format!("kb-apply-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(dir.join("kb")).unwrap();
            let fix = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
            for (dest, src) in files {
                std::fs::copy(fix.join(src), dir.join(dest)).unwrap();
            }
            std::fs::write(dir.join("kb/main.conf"), conf.replace("DIR", &dir.display().to_string())).unwrap();
            Fixture { dir }
        }

        fn apply(&self, app: &str, force: bool) -> Plan {
            let model = read::load_model(&self.dir.join("kb"));
            let a = model.apps.iter().find(|a| a.name == app).unwrap();
            let current = read::read_app(a, &mut vec![], &mut Default::default());
            let p = plan(a, &current, force).unwrap().unwrap();
            std::fs::write(&p.target, &p.new_text).unwrap();
            p
        }

        fn read(&self, f: &str) -> String {
            std::fs::read_to_string(self.dir.join(f)).unwrap()
        }
    }

    const KITTY: &str = "app kitty\nconfig DIR/kitty.conf\nget true\nreload true\nmap cmd+shift+n new_os_window # New OS window\nmap ctrl+c copy_to_clipboard\nmap ctrl+enter something\n";

    #[test]
    fn kitty_overlap_skip_and_idempotence() {
        let f = Fixture::new("kitty", KITTY, &[("kitty.conf", "kitty.conf")]);
        let before = f.read("kitty.conf");
        let p = f.apply("kitty", false);
        assert_eq!(p.new_block, vec!["map shift+cmd+n new_os_window"]);
        let clash: Vec<String> = p.overlaps.iter().map(|o| format!("{} {}", o.bind.keys, o.existing[0].origin)).collect();
        assert_eq!(clash, vec!["ctrl+c kitty.conf:31", "ctrl+enter kitty.conf:36"], "exact and prefix overlaps");

        let after = f.read("kitty.conf");
        assert!(after.starts_with(&before), "nothing above the block changed");
        assert!(after.ends_with("# >>> key-boy >>>\nmap shift+cmd+n new_os_window\n# <<< key-boy <<<\n"));

        let again = f.apply("kitty", false);
        assert!(!again.changed);
        assert_eq!(f.read("kitty.conf"), after, "second apply is byte-identical");

        let forced = f.apply("kitty", true);
        assert_eq!(forced.new_block.len(), 3);
        assert!(forced.overlaps.iter().all(|o| o.written));
    }

    #[test]
    fn rift_block_lands_under_anchor() {
        let conf = "app rift\nconfig DIR/rift.toml\nmap alt+shift+x \"toggle_stack\" # Stack\n";
        let f = Fixture::new("rift", conf, &[("rift.toml", "rift.toml")]);
        f.apply("rift", false);
        let text = f.read("rift.toml");
        let lines: Vec<&str> = text.lines().collect();
        let k = lines.iter().position(|l| *l == "[keys]").unwrap();
        assert_eq!(lines[k + 1], "# >>> key-boy >>>");
        assert_eq!(lines[k + 2], r#""Alt + Shift + x" = "toggle_stack""#);
        assert_eq!(lines[k + 3], "# <<< key-boy <<<");

        let model = read::load_model(&f.dir.join("kb"));
        let b = model.bindings.iter().find(|b| b.keys.to_string() == "alt+shift+x").unwrap();
        assert!(matches!(b.origin, Origin::Managed { .. }));
        assert_eq!(b.nickname.as_deref(), Some("Stack"));
    }

    #[test]
    fn deleted_block_comes_back() {
        let f = Fixture::new("readd", KITTY, &[("kitty.conf", "kitty.conf")]);
        let before = f.read("kitty.conf");
        f.apply("kitty", false);
        let applied = f.read("kitty.conf");
        std::fs::write(f.dir.join("kitty.conf"), &before).unwrap();
        f.apply("kitty", false);
        assert_eq!(f.read("kitty.conf"), applied);
    }

    #[test]
    fn changed_action_replaces_own_line_without_overlap() {
        let f = Fixture::new("change", KITTY, &[("kitty.conf", "kitty.conf")]);
        f.apply("kitty", false);
        let conf = KITTY.replace("new_os_window", "new_tab");
        std::fs::write(f.dir.join("kb/main.conf"), conf.replace("DIR", &f.dir.display().to_string())).unwrap();
        let p = f.apply("kitty", false);
        assert_eq!(p.new_block, vec!["map shift+cmd+n new_tab"]);
        assert!(p.overlaps.iter().all(|o| o.bind.keys.to_string() != "shift+cmd+n"));
    }
}
