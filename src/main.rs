mod apply;
mod binding;
mod filter;
mod keys;
mod load;
mod notation;
mod pattern;
mod read;
mod tui;

use std::io::{BufRead, Write};
use std::process::ExitCode;

use binding::{Binding, Origin};
use read::Model;

const USAGE: &str = "\
kb: browse and manage keybinds across apps

usage:
  kb                          keyboard view
  kb search [query]           search view
  kb list [query]             print matching binds
  kb apply [app...] [--yes] [--force]
                              write your `map` lines into each app's config
  kb check                    report config problems

query: free text, app:<name>, mode:<mode>
config: every *.conf under $KB_CONFIG_DIR or ~/.config/key-boy";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (cmd, rest) = args.split_first().map(|(c, r)| (c.as_str(), r)).unwrap_or(("", &[]));
    let dir = load::config_dir();
    let result = match cmd {
        "" => tui::run(&dir, tui::Screen::Visual, String::new()),
        "search" => tui::run(&dir, tui::Screen::Search, rest.join(" ")),
        "list" => {
            list(&read::load_model(&dir), &rest.join(" "));
            Ok(())
        }
        "apply" => apply_cmd(&dir, rest),
        "check" => return check(&read::load_model(&dir)),
        "-h" | "--help" | "help" => {
            println!("{USAGE}");
            Ok(())
        }
        other => Err(format!("unknown command `{other}`\n\n{USAGE}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("kb: {e}");
            ExitCode::FAILURE
        }
    }
}

fn list(model: &Model, query: &str) {
    let hits = filter::search(&model.bindings, &filter::parse(query));
    let rows: Vec<[String; 5]> = hits
        .iter()
        .map(|b| {
            [
                b.app.clone(),
                b.mode.clone().unwrap_or_default(),
                b.keys.to_string(),
                b.label().to_string(),
                b.origin.to_string(),
            ]
        })
        .collect();
    let width = |i: usize| rows.iter().map(|r| r[i].chars().count()).max().unwrap_or(0);
    let w = [width(0), width(1), width(2), width(3).min(60)];
    for r in rows {
        println!("{:w0$}  {:w1$}  {:w2$}  {:w3$}  {}", r[0], r[1], r[2], r[3], r[4], w0 = w[0], w1 = w[1], w2 = w[2], w3 = w[3]);
    }
}

fn check(model: &Model) -> ExitCode {
    let mut problems = model.diags.len();
    for d in &model.diags {
        println!("error  {d}");
    }
    for app in &model.apps {
        let st = &model.stats[&app.name];
        println!("{:8} {} binds, {} skipped", app.name, st.parsed, st.skipped.len());
        for s in st.skipped.iter().take(5) {
            println!("         skipped {s}");
        }
        if st.skipped.len() > 5 {
            println!("         ... {} more", st.skipped.len() - 5);
        }
        let current: Vec<Binding> = model
            .bindings
            .iter()
            .filter(|b| b.app == app.name && !matches!(b.origin, Origin::Custom { .. }))
            .cloned()
            .collect();
        match apply::plan(app, &current, false) {
            Ok(Some(p)) => {
                for o in &p.overlaps {
                    problems += 1;
                    print_overlap(o);
                }
            }
            Ok(None) => {}
            Err(e) => {
                problems += 1;
                println!("error  {e}");
            }
        }
    }
    if problems == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

fn print_overlap(o: &apply::Overlap) {
    let verdict = if o.written { "written anyway" } else { "skipped" };
    println!("overlap {} `{}` ({}), {verdict}:", o.bind.app, o.bind.keys, o.bind.origin);
    for e in &o.existing {
        println!("         {}  {}  {}", e.origin, e.keys, e.action.as_deref().unwrap_or(""));
    }
}

fn apply_cmd(dir: &std::path::Path, args: &[String]) -> Result<(), String> {
    let yes = args.iter().any(|a| a == "--yes" || a == "-y");
    let force = args.iter().any(|a| a == "--force");
    let only: Vec<&String> = args.iter().filter(|a| !a.starts_with('-')).collect();
    let model = read::load_model(dir);
    let mut failed = false;
    for app in &model.apps {
        if !only.is_empty() && !only.contains(&&app.name) {
            continue;
        }
        let current = read::read_app(app, &mut Vec::new(), &mut Default::default());
        let plan = match apply::plan(app, &current, force) {
            Ok(Some(p)) => p,
            Ok(None) => continue,
            Err(e) => {
                eprintln!("kb: {e}");
                failed = true;
                continue;
            }
        };
        println!("{} -> {}", plan.app, plan.target.display());
        for o in &plan.overlaps {
            print_overlap(o);
        }
        if !plan.changed {
            println!("  no changes");
            continue;
        }
        for l in plan.old_block.iter().filter(|l| !plan.new_block.contains(l)) {
            println!("  - {l}");
        }
        for l in plan.new_block.iter().filter(|l| !plan.old_block.contains(l)) {
            println!("  + {l}");
        }
        if !yes && !confirm(&format!("write {}?", plan.target.display())) {
            println!("  skipped");
            continue;
        }
        std::fs::write(&plan.target, &plan.new_text).map_err(|e| format!("{}: {e}", plan.target.display()))?;
        println!("  written");
        if let Some(cmd) = &app.reload {
            match read::run(cmd) {
                Ok(_) => println!("  reloaded"),
                Err(e) => println!("  reload failed: {e}"),
            }
        }
    }
    if failed { Err("some apps could not be applied".into()) } else { Ok(()) }
}

fn confirm(q: &str) -> bool {
    print!("  {q} [y/N] ");
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    let _ = std::io::stdin().lock().read_line(&mut line);
    matches!(line.trim(), "y" | "Y" | "yes")
}
