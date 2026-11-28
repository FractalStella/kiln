use super::pcfg;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct CustomType {
    pub name: String,
    pub base: String,
    pub script: String,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Report {
    pub types: Vec<CustomType>,
    pub autoloads: Vec<(String, String)>,
    pub missing: Vec<&'static str>,
}

const EDITOR_ONLY: [(&str, &str); 9] = [
    ("add_control_to_dock", "its dock panels"),
    ("add_dock(", "its dock panels"),
    ("add_control_to_bottom_panel", "its bottom panel"),
    ("add_inspector_plugin", "its inspector extensions"),
    ("add_tool_menu_item", "its menu items"),
    ("add_import_plugin", "its importers"),
    ("add_node_3d_gizmo_plugin", "its 3D gizmos"),
    ("add_export_plugin", "its export steps"),
    ("_has_main_screen", "its main screen"),
];

fn arguments(text: &str, call: &str) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = vec![];
    let head: String = format!("{call}(");
    let mut rest: &str = text;
    while let Some(at) = rest.find(&head) {
        rest = &rest[at + head.len()..];
        let (mut depth, mut quote, mut parts, mut current): (i32, Option<char>, Vec<String>, String) = (0, None, vec![], String::new());
        for c in rest.chars() {
            match quote {
                Some(q) => {
                    current.push(c);
                    if c == q {
                        quote = None;
                    }
                }
                None => match c {
                    '"' | '\'' => {
                        quote = Some(c);
                        current.push(c);
                    }
                    '(' | '[' => {
                        depth += 1;
                        current.push(c);
                    }
                    ')' | ']' if depth > 0 => {
                        depth -= 1;
                        current.push(c);
                    }
                    ')' => break,
                    ',' if depth == 0 => parts.push(std::mem::take(&mut current)),
                    other => current.push(other),
                },
            }
        }
        parts.push(current);
        out.push(parts.into_iter().map(|p| p.trim().to_string()).collect());
    }
    out
}

fn literal(text: &str) -> Option<String> {
    let inner: &str = text.trim();
    let inner: &str = inner.strip_prefix("preload(").or_else(|| inner.strip_prefix("load(")).map(|s| s.trim_end_matches(')')).unwrap_or(inner).trim();
    let quote: char = inner.chars().next()?;
    ((quote == '"' || quote == '\'') && inner.len() >= 2 && inner.ends_with(quote)).then(|| inner[1..inner.len() - 1].to_string())
}

fn resolve(folder: &str, path: &str) -> String {
    if path.starts_with("res://") || path.starts_with("uid://") {
        path.to_string()
    } else {
        format!("res://addons/{folder}/{}", path.trim_start_matches("./"))
    }
}

fn constants(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| line.trim().strip_prefix("const "))
        .filter_map(|line| line.split_once('='))
        .filter_map(|(name, value)| literal(value).map(|v| (name.split(':').next().unwrap_or("").trim().to_string(), v)))
        .collect()
}

pub(super) fn analyse(folder: &str, source: &str) -> Report {
    let known: Vec<(String, String)> = constants(source);
    let value = |text: &str| literal(text).or_else(|| known.iter().find(|k| k.0 == text.trim()).map(|k| k.1.clone()));
    let mut report: Report = Report::default();
    for call in arguments(source, "add_custom_type") {
        if call.len() >= 3 {
            if let (Some(name), Some(base), Some(script)) = (value(&call[0]), value(&call[1]), value(&call[2])) {
                report.types.push(CustomType { name, base, script: resolve(folder, &script) });
            }
        }
    }
    for call in arguments(source, "add_autoload_singleton") {
        if call.len() >= 2 {
            if let (Some(name), Some(path)) = (value(&call[0]), value(&call[1])) {
                report.autoloads.push((name, resolve(folder, &path)));
            }
        }
    }
    for (needle, label) in EDITOR_ONLY {
        if source.contains(needle) && !report.missing.contains(&label) {
            report.missing.push(label);
        }
    }
    report
}

pub(super) fn report_for(project: &Path, folder: &str) -> Report {
    let base: PathBuf = project.join("addons").join(folder);
    let config: String = std::fs::read_to_string(base.join("plugin.cfg")).unwrap_or_default();
    let script: String = pcfg::get(&config, "plugin/script").map(|v| pcfg::unquote(&v)).unwrap_or_default();
    let source: String = std::fs::read_to_string(base.join(&script)).unwrap_or_default();
    analyse(folder, &source)
}

pub(super) fn enabled_types(project: &Path) -> Vec<CustomType> {
    let text: String = std::fs::read_to_string(project.join("project.godot")).unwrap_or_default();
    pcfg::get(&text, "editor_plugins/enabled")
        .map(|v| pcfg::psa_parse(&v))
        .unwrap_or_default()
        .iter()
        .filter_map(|path| path.strip_prefix("res://addons/").and_then(|p| p.strip_suffix("/plugin.cfg")))
        .flat_map(|folder| report_for(project, folder).types)
        .collect()
}

pub(super) fn apply_autoloads(text: &str, report: &Report, on: bool) -> String {
    let mut out: String = text.to_string();
    for (name, path) in &report.autoloads {
        let key: String = format!("autoload/{name}");
        if on {
            if pcfg::get(&out, &key).is_none() {
                out = pcfg::set(&out, &key, &pcfg::quote(&format!("*{path}")));
            }
        } else if pcfg::get(&out, &key).is_some_and(|v| pcfg::unquote(&v).trim_start_matches('*') == path) {
            out = pcfg::remove(&out, &key);
        }
    }
    out
}

pub(super) fn editor_script(source: &str) -> Option<String> {
    let line: &str = source.lines().find(|line| line.trim() == "extends EditorScript")?;
    let stand_in: &str = "extends RefCounted\nvar _kiln_scene: Node\nfunc get_scene() -> Node:\n\treturn _kiln_scene\n";
    let body: String = source.replacen(line, stand_in, 1);
    Some(body.replace("EditorInterface.get_edited_scene_root()", "_kiln_scene").replace("@tool\n", ""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plugin_scripts_are_read_for_types_and_autoloads() {
        let source: &str = "@tool\nextends EditorPlugin\nconst NAME = \"Talk\"\nfunc _enter_tree():\n\tadd_custom_type(\"Door\", \"Area2D\", preload(\"door.gd\"), preload(\"icon.png\"))\n\tadd_autoload_singleton(NAME, \"res://addons/talk/talk.gd\")\n\tadd_control_to_dock(0, dock)\n";
        let report: Report = analyse("talk", source);
        assert_eq!(report.types, vec![CustomType { name: "Door".into(), base: "Area2D".into(), script: "res://addons/talk/door.gd".into() }]);
        assert_eq!(report.autoloads, vec![("Talk".to_string(), "res://addons/talk/talk.gd".to_string())]);
        assert_eq!(report.missing, vec!["its dock panels"]);
        let on: String = apply_autoloads("config_version=5\n", &report, true);
        assert!(on.contains("Talk=\"*res://addons/talk/talk.gd\""));
        assert!(!apply_autoloads(&on, &report, false).contains("Talk="));
    }

    #[test]
    fn editor_scripts_get_a_stand_in_base() {
        let out: String = editor_script("@tool\nextends EditorScript\n\nfunc _run():\n\tprint(get_scene())\n").unwrap();
        assert!(out.starts_with("extends RefCounted") && out.contains("func _run()"));
        assert!(editor_script("extends Node\n").is_none());
    }
}
