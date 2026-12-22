//! Nothing visible may lead to a hidden module.
use super::*;
use std::path::Path;

/// Names a module's tabs go by on screen, besides its title.
const TAB_NAMES: &[(&str, &[&str])] = &[
    ("texture", &["Generate", "Patterns", "Anim nodes", "Shaders"]),
    ("audio", &["Sound bank", "Sound FX"]),
    ("assets", &["Library module"]),
    ("ui", &["UI design"]),
];

fn hidden_names() -> Vec<&'static str> {
    let mut names: Vec<&str> = HIDDEN.iter().filter_map(|id| module(id)).map(|m| m.title).filter(|t| *t != "UI").collect();
    names.extend(TAB_NAMES.iter().filter(|(id, _)| hidden(id)).flat_map(|(_, n)| n.iter().copied()));
    names
}

/// The words that make a sentence or a button lead somewhere.
const LEADS: &[&str] = &[
    "Open in ",
    "Open ",
    "Edit in ",
    "Open it in ",
    "add it in ",
    "made in ",
    "draw some in ",
    "as in ",
    "Paint or ",
    "Paint / ",
    "Paint, ",
    "Level, ",
    "> Rig sprite) or ",
];

/// Whether `line` has `name` (as a whole word) right after a leading phrase, or as "Name >" or "(Name tab)".
fn leads_to(line: &str, name: &str) -> bool {
    let whole = |at: usize| !line[at + name.len()..].starts_with(|c: char| c.is_alphanumeric());
    line.match_indices(name).any(|(at, _)| {
        let (before, after) = (&line[..at], &line[at + name.len()..]);
        whole(at)
            && line[..at].contains('"')
            && (LEADS.iter().any(|l| before.ends_with(l))
                || after.starts_with(" > ")
                || (after.starts_with(" / ") && before.ends_with('('))
                || (after.starts_with(" tab") && (before.ends_with('(') || before.ends_with("in the "))))
    })
}

/// Screens of an open module that share a name with a hidden one.
const OWN: &[&str] = &["Copy in the Texture tab"];

/// A link is fine when the code around it asks `reachable` about the module first.
const GATE: usize = 8;

fn scan(dir: &Path, names: &[&str], found: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            // A hidden module's own screens may name themselves and each other: nobody can open them.
            let own = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            let in_modules = path.parent().is_some_and(|p| p.ends_with("modules"));
            if !(in_modules && (hidden(own) || own == "uidesign")) {
                scan(&path, names, found);
            }
        } else if path.extension().is_some_and(|e| e == "rs") {
            let text = std::fs::read_to_string(&path).unwrap();
            let lines: Vec<&str> = text.lines().collect();
            for (i, line) in lines.iter().enumerate() {
                if line.trim_start().starts_with("//") {
                    continue;
                }
                let gated = lines[i.saturating_sub(GATE)..=i].iter().any(|l| l.contains("reachable("));
                if !gated && !OWN.iter().any(|o| line.contains(o)) && names.iter().any(|n| leads_to(line, n)) {
                    found.push(format!("{}:{}: {}", path.display(), i + 1, line.trim()));
                }
            }
        }
    }
}

#[test]
fn no_visible_label_leads_to_a_hidden_module() {
    let mut found = Vec::new();
    scan(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &hidden_names(), &mut found);
    assert!(found.is_empty(), "these lead to a hidden module; ask suite::reachable first:\n{}", found.join("\n"));
}

#[test]
fn the_scan_sees_a_link_and_a_gate_lifts_it() {
    assert!(leads_to(r#"menu_item(ui, "Open in Generate")"#, "Generate"));
    assert!(leads_to(r#""add it in Shaders > Screen FX""#, "Shaders"));
    assert!(leads_to(r#""Create shaders in the Shaders tab""#, "Shaders"));
    assert!(leads_to(r#""animated texture (Generate / Library)""#, "Generate"));
    assert!(!leads_to(r#""Open Codex""#, "Code"));
}

#[test]
fn guide_plans_and_file_editors_stay_in_open_modules() {
    use crate::app::home::guide;
    for i in guide::offered() {
        for step in guide::PATHS[i].open_steps() {
            assert!(reachable(step.module), "{}: {}", guide::PATHS[i].title, step.module);
        }
    }
    #[cfg(feature = "m-engine")]
    for ext in ["png", "gif", "jpg", "wav", "ogg", "kdlg", "glb", "kpixel", "kcode"] {
        for (_, tab, _) in crate::modules::forge::tabs::forge::editors_for(Path::new(&format!("a.{ext}"))) {
            assert!(reachable(tab), "{ext} opens in {tab}");
        }
    }
}
