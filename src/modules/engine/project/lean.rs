use super::*;
use eframe::egui::RichText;

pub(super) const EDITOR_ONLY: &[&str] = &[
    "builds/*",
    "kiln/stage.json",
    "kiln/web/*",
    "kiln/web_export.json",
    "kiln/parts.json",
    "kiln/builds.json",
    "kiln/ledger.json",
    "kiln/fire.json",
    "kiln/i18n/*.csv",
    "kiln/i18n/*.po",
    "kiln/i18n/*.pot",
    "*_optimised/*",
    "atlas/*.json",
    "*.kn",
    "*.bak",
    "*.md",
];

/// Plain data files games read with FileAccess: Godot leaves them out of exports unless the preset includes them.
pub(super) const RUNTIME_DATA: &[&str] = &["*.json", "*.txt", "*.kdlg"];

pub(super) fn glob(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti, mut star, mut mark) = (0usize, 0usize, None::<usize>, 0usize);
    while ti < t.len() {
        if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            mark = ti;
            pi += 1;
        } else if pi < p.len() && (p[pi] == t[ti] || p[pi] == '?') {
            pi += 1;
            ti += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

pub(super) fn left_out(patterns: &[String], rel: &str) -> bool {
    patterns.iter().any(|p| {
        let p = p.trim();
        !p.is_empty()
            && (glob(p, rel) || (!p.contains('*') && rel == p) || (!p.contains('/') && glob(p, rel.rsplit('/').next().unwrap_or(rel))))
    })
}

pub(super) fn managed(project: &Path) -> Vec<String> {
    let mut out: Vec<String> = EDITOR_ONLY.iter().map(|s| s.to_string()).collect();
    for p in super::plugins::scan(project) {
        if !p.enabled {
            out.push(format!("addons/{}/*", p.id));
        }
    }
    out
}

fn split(list: &str) -> Vec<String> {
    list.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
}

pub(super) fn merged_filter(project: &Path, existing: &str) -> String {
    let ours = managed(project);
    let all_known: Vec<&str> = EDITOR_ONLY.to_vec();
    let mut keep: Vec<String> = split(existing)
        .into_iter()
        .filter(|e| {
            !all_known.contains(&e.as_str())
                && !(e.starts_with("addons/")
                    && e.ends_with("/*")
                    && project.join(e.trim_end_matches("/*")).join("kiln_plugin.json").is_file())
        })
        .collect();
    for o in ours {
        if !keep.contains(&o) {
            keep.push(o);
        }
    }
    keep.join(", ")
}

pub(super) fn apply(project: &Path) -> Result<usize, String> {
    let f = project.join("export_presets.cfg");
    let Ok(text) = std::fs::read_to_string(&f) else { return Ok(0) };
    let mut changed = 0;
    let mut out: Vec<String> = vec![];
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("include_filter=") {
            let old = rest.trim().trim_matches('"');
            let mut list = split(old);
            for wanted in RUNTIME_DATA {
                if !list.iter().any(|x| x == wanted) {
                    list.push(wanted.to_string());
                }
            }
            let new = list.join(", ");
            if new != old {
                changed += 1;
            }
            out.push(format!("include_filter=\"{new}\""));
        } else if let Some(rest) = line.strip_prefix("exclude_filter=") {
            let old = rest.trim().trim_matches('"');
            let new = merged_filter(project, old);
            if new != old {
                changed += 1;
            }
            out.push(format!("exclude_filter=\"{new}\""));
        } else {
            out.push(line.to_string());
        }
    }
    if changed > 0 {
        let mut t = out.join("\n");
        if text.ends_with('\n') {
            t.push('\n');
        }
        crate::util::files::save_file(&f, t).map_err(|e| e.to_string())?;
    }
    Ok(changed)
}

#[derive(Clone, Debug, Default)]
pub(super) struct Report {
    pub kept: u64,
    pub left: u64,
    pub folders: Vec<(String, u64)>,
    pub plugins: Vec<(String, bool)>,
    pub biggest_left: Vec<(String, u64)>,
}

pub(super) fn report(project: &Path) -> Report {
    let patterns = managed(project);
    let mut r = Report::default();
    let mut by: std::collections::BTreeMap<String, u64> = Default::default();
    let mut files = vec![];
    fn walk(d: &Path, out: &mut Vec<PathBuf>) {
        crate::util::files::files_into(d, &crate::util::files::hidden, &|_| true, out)
    }
    walk(project, &mut files);
    for f in files {
        let rel = f.strip_prefix(project).unwrap_or(&f).to_string_lossy().replace('\\', "/");
        let size = std::fs::metadata(&f).map(|m| m.len()).unwrap_or(0);
        if rel == "export_presets.cfg" || rel.ends_with(".import") || rel.ends_with(".uid") {
            continue;
        }
        if left_out(&patterns, &rel) {
            r.left += size;
            r.biggest_left.push((rel, size));
        } else {
            r.kept += size;
            *by.entry(rel.split('/').next().filter(|_| rel.contains('/')).unwrap_or("(project root)").to_string()).or_default() += size;
        }
    }
    r.folders = by.into_iter().collect();
    r.folders.sort_by(|a, b| b.1.cmp(&a.1));
    r.biggest_left.sort_by(|a, b| b.1.cmp(&a.1));
    r.biggest_left.truncate(6);
    r.plugins = super::hub::installed_kits(project)
        .into_iter()
        .filter_map(|k| super::hub::KITS.iter().find(|x| x.0 == k).map(|x| (x.1.to_string(), true)))
        .collect();
    for p in super::plugins::scan(project) {
        r.plugins.push((p.name, p.enabled));
    }
    r
}

fn mb(b: u64) -> String {
    if b >= 1_000_000 { format!("{:.1} MB", b as f64 / 1e6) } else { format!("{:.0} KB", (b as f64 / 1e3).max(0.0)) }
}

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
            line(
                ui,
                "Biggest folders",
                "Where the exported size comes from",
                r.folders.iter().take(6).map(|(f, b)| format!("{f} {}", mb(*b))).collect::<Vec<_>>().join(",  "),
            );
        }
        if !r.biggest_left.is_empty() {
            line(
                ui,
                "Biggest left out",
                "The largest files that are not exported",
                r.biggest_left.iter().map(|(f, b)| format!("{f} ({})", mb(*b))).collect::<Vec<_>>().join(",  "),
            );
        }
    });
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/engine/lean/tests.rs"]
mod tests;
