use super::*;
use eframe::egui::RichText;

pub(super) const EDITOR_ONLY: &[&str] = &["builds/*", "kiln/stage.json", "kiln/web/*", "kiln/web_export.json", "kiln/parts.json", "kiln/builds.json", "kiln/ledger.json", "kiln/fire.json", "kiln/i18n/*.csv", "kiln/i18n/*.po", "kiln/i18n/*.pot", "*_optimised/*", "atlas/*.json", "*.kn", "*.bak", "*.md"];

pub(super) fn glob(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect(); let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti, mut star, mut mark) = (0usize, 0usize, None::<usize>, 0usize);
    while ti < t.len() {
        if pi < p.len() && p[pi] == '*' { star = Some(pi); mark = ti; pi += 1; }
        else if pi < p.len() && (p[pi] == t[ti] || p[pi] == '?') { pi += 1; ti += 1; }
        else if let Some(s) = star { pi = s + 1; mark += 1; ti = mark; }
        else { return false; }
    }
    while pi < p.len() && p[pi] == '*' { pi += 1; }
    pi == p.len()
}

pub(super) fn left_out(patterns: &[String], rel: &str) -> bool { patterns.iter().any(|p| { let p = p.trim(); !p.is_empty() && (glob(p, rel) || (!p.contains('*') && rel == p) || (!p.contains('/') && glob(p, rel.rsplit('/').next().unwrap_or(rel)))) }) }

pub(super) fn managed(project: &Path) -> Vec<String> {
    let mut out: Vec<String> = EDITOR_ONLY.iter().map(|s| s.to_string()).collect();
    for p in super::plugins::scan(project) { if !p.enabled { out.push(format!("addons/{}/*", p.id)); } }
    out
}

fn split(list: &str) -> Vec<String> { list.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect() }

pub(super) fn merged_filter(project: &Path, existing: &str) -> String {
    let ours = managed(project); let all_known: Vec<&str> = EDITOR_ONLY.to_vec();
    let mut keep: Vec<String> = split(existing).into_iter().filter(|e| !all_known.contains(&e.as_str()) && !(e.starts_with("addons/") && e.ends_with("/*") && project.join(e.trim_end_matches("/*")).join("kiln_plugin.json").is_file())).collect();
    for o in ours { if !keep.contains(&o) { keep.push(o); } }
    keep.join(", ")
}

pub(super) fn apply(project: &Path) -> Result<usize, String> {
    let f = project.join("export_presets.cfg"); let Ok(text) = std::fs::read_to_string(&f) else { return Ok(0) };
    let mut changed = 0; let mut out: Vec<String> = vec![];
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("exclude_filter=") { let old = rest.trim().trim_matches('"'); let new = merged_filter(project, old); if new != old { changed += 1; } out.push(format!("exclude_filter=\"{new}\"")); } else { out.push(line.to_string()); }
    }
    if changed > 0 { let mut t = out.join("\n"); if text.ends_with('\n') { t.push('\n'); } std::fs::write(&f, t).map_err(|e| e.to_string())?; }
    Ok(changed)
}

#[derive(Clone, Debug, Default)]
pub(super) struct Report { pub kept: u64, pub left: u64, pub folders: Vec<(String, u64)>, pub plugins: Vec<(String, bool)>, pub biggest_left: Vec<(String, u64)> }

pub(super) fn report(project: &Path) -> Report {
    let patterns = managed(project); let mut r = Report::default(); let mut by: std::collections::BTreeMap<String, u64> = Default::default(); let mut files = vec![];
    fn walk(d: &Path, out: &mut Vec<PathBuf>) { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); let n = e.file_name().to_string_lossy().into_owned(); if n.starts_with('.') { continue; } if p.is_dir() { walk(&p, out); } else { out.push(p); } } }
    walk(project, &mut files);
    for f in files {
        let rel = f.strip_prefix(project).unwrap_or(&f).to_string_lossy().replace('\\', "/"); let size = std::fs::metadata(&f).map(|m| m.len()).unwrap_or(0);
        if rel == "export_presets.cfg" || rel.ends_with(".import") || rel.ends_with(".uid") { continue; }
        if left_out(&patterns, &rel) { r.left += size; r.biggest_left.push((rel, size)); } else { r.kept += size; *by.entry(rel.split('/').next().filter(|_| rel.contains('/')).unwrap_or("(project root)").to_string()).or_default() += size; }
    }
    r.folders = by.into_iter().collect(); r.folders.sort_by(|a, b| b.1.cmp(&a.1)); r.biggest_left.sort_by(|a, b| b.1.cmp(&a.1)); r.biggest_left.truncate(6);
    r.plugins = super::hub::installed_kits(project).into_iter().filter_map(|k| super::hub::KITS.iter().find(|x| x.0 == k).map(|x| (x.1.to_string(), true))).collect();
    for p in super::plugins::scan(project) { r.plugins.push((p.name, p.enabled)); }
    r
}

fn mb(b: u64) -> String { if b >= 1_000_000 { format!("{:.1} MB", b as f64 / 1e6) } else { format!("{:.0} KB", (b as f64 / 1e3).max(0.0)) } }

pub(super) fn ui(ui: &mut egui::Ui, r: &Report) {
    use crate::forge_ui::{field, slab};
    slab(ui, "Lean report", "What goes into the exported game and what stays out", "setup", |ui| {
        let line = |ui: &mut egui::Ui, label: &str, tip: &str, text: String| {
            field(ui, label, tip, |ui| {
                ui.add(egui::Label::new(RichText::new(text).size(12.0).color(theme::BONE)).wrap());
            });
        };
        line(ui, "In the game", "The size of your files that are exported", mb(r.kept));
        line(ui, "Left out", "Editor notes, copies, translator files and switched-off plugins", mb(r.left));
        let on: Vec<&str> = r.plugins.iter().filter(|p| p.1).map(|p| p.0.as_str()).collect();
        line(ui, "Plugins included", "Only switched-on plugins add code", if on.is_empty() { "none".to_string() } else { on.join(", ") });
        if !r.folders.is_empty() {
            line(ui, "Biggest folders", "Where the exported size comes from", r.folders.iter().take(6).map(|(f, b)| format!("{f} {}", mb(*b))).collect::<Vec<_>>().join(",  "));
        }
        if !r.biggest_left.is_empty() {
            line(ui, "Biggest left out", "The largest files that are not exported", r.biggest_left.iter().map(|(f, b)| format!("{f} ({})", mb(*b))).collect::<Vec<_>>().join(",  "));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn project(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("kiln-lean-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
    #[test] fn globs_match_like_the_exporter() { assert!(glob("builds/*", "builds/linux/game.x86_64")); assert!(glob("*.kn", "scripts/a.kn")); assert!(!glob("*.kn", "scripts/a.gd")); assert!(glob("*_optimised/*", "cg_optimised/a.png")); assert!(glob("kiln/i18n/*.po", "kiln/i18n/es.po")); assert!(!glob("kiln/i18n/*.po", "kiln/i18n/es.json")); }
    #[test] fn editor_files_are_left_out_and_game_files_stay() { let p: Vec<String> = EDITOR_ONLY.iter().map(|s| s.to_string()).collect(); for f in ["kiln/stage.json", "notes.md", "scripts/a.kn", "scripts/a.gd.bak", "kiln/i18n/es.csv"] { assert!(left_out(&p, f), "{f}"); } for f in ["scenes/main.tscn", "scripts/a.gd", "kiln/i18n/es.json", "kiln/items.json", "addons/kiln_kit/save.gd"] { assert!(!left_out(&p, f), "{f}"); } }
    #[test] fn presets_get_the_filter_and_user_entries_survive_twice() {
        let d = project("apply"); std::fs::write(d.join("export_presets.cfg"), "[preset.0]\n\nname=\"Linux\"\nexclude_filter=\"builds/*, secret/*\"\nexport_path=\"x\"\n").unwrap();
        assert_eq!(apply(&d).unwrap(), 1); let t = std::fs::read_to_string(d.join("export_presets.cfg")).unwrap(); assert!(t.contains("secret/*") && t.contains("*.kn") && t.contains("kiln/stage.json") && t.contains("export_path=\"x\""));
        assert_eq!(t.matches("builds/*").count(), 1); assert_eq!(apply(&d).unwrap(), 0);
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test] fn disabled_plugins_are_left_out_of_the_export() {
        let d = project("plug"); std::fs::create_dir_all(d.join("addons/mine")).unwrap(); std::fs::write(d.join("addons/mine/kiln_plugin.json"), r#"{"id":"mine","name":"Mine","autoload":{"Mine":"mine.gd"}}"#).unwrap(); std::fs::write(d.join("addons/mine/mine.gd"), "extends Node\n").unwrap(); std::fs::write(d.join("project.godot"), "config_version=5\n").unwrap();
        std::fs::write(d.join("export_presets.cfg"), "[preset.0]\nexclude_filter=\"\"\n").unwrap(); apply(&d).unwrap(); assert!(std::fs::read_to_string(d.join("export_presets.cfg")).unwrap().contains("addons/mine/*"));
        super::super::plugins::set_enabled(&d, "mine", true).unwrap(); apply(&d).unwrap(); assert!(!std::fs::read_to_string(d.join("export_presets.cfg")).unwrap().contains("addons/mine/*"));
        let r = report(&d); assert!(r.plugins.iter().any(|p| p.0 == "Mine" && p.1));
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test] fn a_new_project_exports_almost_nothing() {
        let d = project("blank"); std::fs::write(d.join("project.godot"), "config_version=5\n[application]\nconfig/name=\"x\"\n").unwrap(); std::fs::create_dir_all(d.join("scenes")).unwrap(); std::fs::write(d.join("scenes/main.tscn"), "[gd_scene format=3]\n[node name=\"Main\" type=\"Node2D\"]\n").unwrap(); std::fs::create_dir_all(d.join("kiln")).unwrap(); std::fs::write(d.join("kiln/stage.json"), "{}".repeat(5000)).unwrap(); std::fs::write(d.join("notes.md"), "hello").unwrap();
        let r = report(&d); assert!(r.kept < 400 && r.left > 9000, "{r:?}"); assert!(r.plugins.is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }
}
