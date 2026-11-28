use super::*;
use eframe::egui::{Color32, RichText};
use serde_json::{json, Value};

#[derive(Clone, Debug, PartialEq, Default)]
pub(super) struct Plugin { pub id: String, pub name: String, pub description: String, pub version: String, pub requires: Vec<String>, pub autoloads: Vec<(String, String)>, pub enabled: bool }

fn autoload_path(id: &str, file: &str) -> String { format!("res://addons/{id}/{file}") }

pub(super) fn scan(project: &Path) -> Vec<Plugin> {
    let text = std::fs::read_to_string(project.join("project.godot")).unwrap_or_default(); let have = super::projset::read_autoloads(&text); let mut out = vec![];
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(project.join("addons")).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.join("kiln_plugin.json").is_file()).collect(); dirs.sort();
    for d in dirs {
        let Some(v) = std::fs::read_to_string(d.join("kiln_plugin.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { continue };
        let folder = d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(); let id = v["id"].as_str().unwrap_or(&folder).to_string();
        let autoloads: Vec<(String, String)> = v["autoload"].as_object().into_iter().flatten().filter_map(|(n, f)| f.as_str().map(|f| (n.clone(), autoload_path(&folder, f)))).collect();
        let enabled = !autoloads.is_empty() && autoloads.iter().all(|(n, p)| have.iter().any(|(hn, hp)| hn == n && hp == p));
        out.push(Plugin { id: folder.clone(), name: v["name"].as_str().filter(|s| !s.is_empty()).unwrap_or(&id).to_string(), description: v["description"].as_str().unwrap_or("").to_string(), version: v["version"].as_str().unwrap_or("1").to_string(), requires: v["requires"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect(), autoloads, enabled });
    }
    out
}

pub(super) fn set_enabled(project: &Path, id: &str, on: bool) -> Result<(), String> {
    let p = scan(project).into_iter().find(|p| p.id == id).ok_or("Plugin not found")?;
    if on {
        let mut need: HashSet<&'static str> = HashSet::new(); for r in &p.requires { if let Some(k) = super::hub::KITS.iter().find(|k| k.0 == r) { need.insert(k.0); } }
        if !need.is_empty() { super::hub::install_kits(project, &need)?; }
    }
    let pg = project.join("project.godot"); let text = std::fs::read_to_string(&pg).map_err(|e| e.to_string())?;
    let new = if on { super::hub::set_autoloads(&text, &p.autoloads, &[]) } else { super::hub::set_autoloads(&text, &[], &p.autoloads.iter().map(|a| a.0.clone()).collect::<Vec<_>>()) };
    if new != text { std::fs::write(&pg, new).map_err(|e| e.to_string())?; } Ok(())
}

pub(super) fn valid_id(id: &str) -> bool { !id.is_empty() && id.len() <= 40 && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') && !id.starts_with(|c: char| c.is_ascii_digit()) && id != "kiln_kit" }

fn class_of(id: &str) -> String { id.split('_').map(|w| { let mut c = w.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }).collect() }

pub(super) fn scaffold(project: &Path, id: &str, name: &str) -> Result<String, String> {
    if !valid_id(id) { return Err("Use lowercase letters, digits and underscores, starting with a letter".into()); }
    let dir = project.join("addons").join(id); if dir.exists() { return Err(format!("addons/{id} already exists")); }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?; let class = format!("Plugin{}", class_of(id));
    let manifest = json!({"id": id, "name": if name.trim().is_empty() { id } else { name.trim() }, "description": "", "version": "1", "requires": [], "autoload": {class.clone(): format!("{id}.gd")}});
    std::fs::write(dir.join("kiln_plugin.json"), serde_json::to_string_pretty(&manifest).unwrap_or_default() + "\n").map_err(|e| e.to_string())?;
    let script = format!("extends Node\n\nfunc _ready() -> void:\n\tvar events := get_node_or_null(\"/root/KilnEvents\")\n\tif events != null:\n\t\tevents.register_command(\"{id}_hello\", func(c: Dictionary) -> void:\n\t\t\tprint(\"{id}: \", c.get(\"text\", \"hello\")))\n");
    std::fs::write(dir.join(format!("{id}.gd")), script).map_err(|e| e.to_string())?; Ok(class)
}

#[derive(Clone, Debug, Default)]
pub(super) struct PluginUi { pub new_id: String, pub new_name: String, pub msg: String }

pub(super) fn ui(ui: &mut egui::Ui, st: &mut PluginUi, proj: &Path) -> bool {
    let mut changed = false;
    ui.add_space(8.0);
    crate::forge_ui::slab(ui, "Your plugins", "Folders in addons/ that Kiln can switch on and off", "setup", |ui| {
    crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "A plugin is a folder in addons/ with a kiln_plugin.json and a script. Switch it on to register its autoload; switched-off plugins stay out of exports. Plugins can add event commands with KilnEvents.register_command.");
    for p in scan(proj) {
        crate::forge_ui::card(ui, "plug", if p.enabled { theme::MOSS } else { theme::BONE3 }, p.enabled, |ui| {
            theme::row(ui, |ui| {
                let mut on = p.enabled; if crate::forge_ui::toggle(ui, &mut on, "", "") { st.msg = match set_enabled(proj, &p.id, on) { Ok(_) => { changed = true; if on { "Switched on: restart the engine so the autoload loads".into() } else { "Switched off".into() } } Err(e) => e }; }
                ui.label(RichText::new(&p.name).font(egui::FontId::new(13.5, theme::semibold())).color(theme::BONE));
                crate::forge_ui::tip(crate::forge_ui::chip(ui, if p.enabled { "On" } else { "Off" }, if p.enabled { crate::forge_ui::Tone::Moss } else { crate::forge_ui::Tone::Plain }), if p.enabled { "Switched on" } else { "Switched off" }, if p.enabled { "Its autoload runs in the game and it is part of exports." } else { "Not loaded, and left out of exports." });
            });
            ui.label(RichText::new(format!("addons/{}  v{}", p.id, p.version)).size(10.5).color(theme::BONE3));
            if !p.description.is_empty() { ui.add(egui::Label::new(RichText::new(&p.description).size(11.5).color(theme::BONE2)).wrap()); }
            if !p.requires.is_empty() { ui.add(egui::Label::new(RichText::new(format!("Needs: {}", p.requires.join(", "))).size(10.5).color(theme::BONE3)).wrap()); }
        });
    }
    theme::row(ui, |ui| {
        ui.add(egui::TextEdit::singleline(&mut st.new_id).hint_text("plugin_id").desired_width(130.0)); ui.add(egui::TextEdit::singleline(&mut st.new_name).hint_text("Name").desired_width(150.0));
        if crate::forge_ui::tip(ui.button("+ New plugin"), "Make a plugin", "Creates addons/<id>/ with a manifest and a starter script that adds an event command. Switch it on when you are ready.").clicked() { st.msg = match scaffold(proj, st.new_id.trim(), &st.new_name) { Ok(_) => { let m = format!("Created addons/{}: edit its script, then switch it on", st.new_id.trim()); st.new_id.clear(); st.new_name.clear(); changed = true; m } Err(e) => e }; }
    });
    if !st.msg.is_empty() { ui.label(RichText::new(&st.msg).size(11.5).color(theme::BONE2)); }
    });
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    fn project(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("kiln-plug-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); std::fs::write(d.join("project.godot"), "config_version=5\n[application]\nconfig/name=\"x\"\n").unwrap(); d }
    #[test] fn ids_are_checked() { assert!(valid_id("my_plugin2") && !valid_id("My") && !valid_id("2x") && !valid_id("") && !valid_id("a-b") && !valid_id("kiln_kit")); assert_eq!(class_of("my_plugin"), "MyPlugin"); }
    #[test] fn a_new_plugin_starts_off_and_switches_on_and_off() {
        let d = project("flow"); let class = scaffold(&d, "sparkle", "Sparkle").unwrap(); assert_eq!(class, "PluginSparkle");
        assert!(d.join("addons/sparkle/sparkle.gd").is_file()); assert!(scaffold(&d, "sparkle", "x").is_err());
        let p = scan(&d); assert_eq!(p.len(), 1); assert!(!p[0].enabled && p[0].name == "Sparkle");
        set_enabled(&d, "sparkle", true).unwrap(); assert!(scan(&d)[0].enabled); let t = std::fs::read_to_string(d.join("project.godot")).unwrap(); assert!(t.contains("PluginSparkle=\"*res://addons/sparkle/sparkle.gd\""));
        set_enabled(&d, "sparkle", false).unwrap(); assert!(!scan(&d)[0].enabled); assert!(!std::fs::read_to_string(d.join("project.godot")).unwrap().contains("PluginSparkle"));
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test] fn a_plugin_that_needs_a_kit_brings_it() {
        let d = project("req"); std::fs::create_dir_all(d.join("addons/shopper")).unwrap(); std::fs::write(d.join("addons/shopper/kiln_plugin.json"), r#"{"id":"shopper","requires":["items"],"autoload":{"Shopper":"s.gd"}}"#).unwrap(); std::fs::write(d.join("addons/shopper/s.gd"), "extends Node\n").unwrap();
        set_enabled(&d, "shopper", true).unwrap(); assert!(d.join("addons/kiln_kit/items.gd").is_file() && d.join("addons/kiln_kit/save.gd").is_file());
        let _ = std::fs::remove_dir_all(&d);
    }
}
