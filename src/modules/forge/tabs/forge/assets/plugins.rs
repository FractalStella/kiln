use super::*;
use anyhow::Context as _;
use eframe::egui::RichText;
use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq, Default)]
pub(super) struct Plugin {
    pub id: String,
    pub name: String,
    pub description: String,
    pub version: String,
    pub requires: Vec<String>,
    pub autoloads: Vec<(String, String)>,
    pub enabled: bool,
}

fn autoload_path(id: &str, file: &str) -> String {
    format!("res://addons/{id}/{file}")
}

pub(super) fn scan(project: &Path) -> Vec<Plugin> {
    let text = crate::project::godot::settings_text(project);
    let have = super::projset::read_autoloads(&text);
    let mut out = vec![];
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(project.join("addons"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join("kiln_plugin.json").is_file())
        // Kiln's own packages are listed with the Kit, not as the user's plugins.
        .filter(|p| !crate::project::packages::PACKAGES.iter().any(|k| p.ends_with(k.dir)))
        .collect();
    dirs.sort();
    for d in dirs {
        let Some(v) = std::fs::read_to_string(d.join("kiln_plugin.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else {
            continue;
        };
        let folder = d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let id = v["id"].as_str().unwrap_or(&folder).to_string();
        let autoloads: Vec<(String, String)> = v["autoload"]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(n, f)| f.as_str().map(|f| (n.clone(), autoload_path(&folder, f))))
            .collect();
        let enabled = !autoloads.is_empty() && autoloads.iter().all(|(n, p)| have.iter().any(|(hn, hp)| hn == n && hp == p));
        out.push(Plugin {
            id: folder.clone(),
            name: v["name"].as_str().filter(|s| !s.is_empty()).unwrap_or(&id).to_string(),
            description: v["description"].as_str().unwrap_or("").to_string(),
            version: v["version"].as_str().unwrap_or("1").to_string(),
            requires: v["requires"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect(),
            autoloads,
            enabled,
        });
    }
    out
}

pub(super) fn set_enabled(project: &Path, id: &str, on: bool) -> anyhow::Result<()> {
    let p = scan(project).into_iter().find(|p| p.id == id).context("Plugin not found")?;
    if on {
        let mut need: HashSet<&'static str> = HashSet::new();
        for r in &p.requires {
            if let Some(k) = super::hub::KITS.iter().find(|k| k.0 == r) {
                need.insert(k.0);
            }
        }
        if !need.is_empty() {
            super::hub::install_kits(project, &need)?;
        }
    }
    let pg = project.join(crate::project::godot::GAME_FILE);
    let text = std::fs::read_to_string(&pg)?;
    let new = if on {
        super::hub::set_autoloads(&text, &p.autoloads, &[])
    } else {
        super::hub::set_autoloads(&text, &[], &p.autoloads.iter().map(|a| a.0.clone()).collect::<Vec<_>>())
    };
    if new != text {
        crate::util::files::save_file(&pg, new)?;
    }
    Ok(())
}

pub(super) fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 40
        && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && !id.starts_with(|c: char| c.is_ascii_digit())
        && !kilns_own(id)
}

/// Whether Kiln's own packages use the name.
fn kilns_own(id: &str) -> bool {
    use crate::project::packages::{PACKAGES, PREFIX};
    id.starts_with(PREFIX) || PACKAGES.iter().any(|p| p.id == id)
}

fn class_of(id: &str) -> String {
    id.split('_')
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        })
        .collect()
}

pub(super) fn scaffold(project: &Path, id: &str, name: &str) -> anyhow::Result<String> {
    if kilns_own(id) {
        return Err(anyhow::anyhow!("Kiln's own packages use this name. Pick another, and do not start it with kiln_"));
    }
    if !valid_id(id) {
        return Err(anyhow::anyhow!("Use up to 40 lowercase letters, digits and underscores, starting with a letter"));
    }
    let dir = project.join("addons").join(id);
    if dir.exists() {
        return Err(anyhow::anyhow!("addons/{id} already exists"));
    }
    std::fs::create_dir_all(&dir)?;
    let class = format!("Plugin{}", class_of(id));
    let manifest = json!({"id": id, "name": if name.trim().is_empty() { id } else { name.trim() }, "description": "", "version": "1", "requires": [], "autoload": {class.clone(): format!("{id}.gd")}});
    crate::util::files::save_file(dir.join("kiln_plugin.json"), serde_json::to_string_pretty(&manifest).unwrap_or_default() + "\n")?;
    let script = format!(
        "extends Node\n\nfunc _ready() -> void:\n\tvar events := get_node_or_null(\"/root/KilnEvents\")\n\tif events != null:\n\t\tevents.register_command(\"{id}_hello\", func(c: Dictionary) -> void:\n\t\t\tprint(\"{id}: \", c.get(\"text\", \"hello\")))\n"
    );
    crate::util::files::save_file(dir.join(format!("{id}.gd")), script)?;
    Ok(class)
}

#[derive(Clone, Debug, Default)]
pub(crate) struct PluginUi {
    pub new_id: String,
    pub new_name: String,
    pub msg: String,
}

pub(super) fn ui(ui: &mut egui::Ui, st: &mut PluginUi, proj: &Path) -> bool {
    let mut changed = false;
    ui.add_space(8.0);
    crate::theme::kit::section_card(ui, "Your plugins", "Folders in addons/ that Kiln can switch on and off", "sliders", |ui| {
        for p in scan(proj) {
            crate::theme::kit::item_card(ui, "plug", if p.enabled { theme::SUCCESS } else { theme::TEXT_MUTED }, false, false, |ui| {
                theme::row(ui, |ui| {
                    let mut on = p.enabled;
                    if crate::forge_ui::toggle(ui, &mut on, "", "") {
                        st.msg = match set_enabled(proj, &p.id, on) {
                            Ok(_) => {
                                changed = true;
                                if on { "Switched on: restart the engine so the autoload loads".into() } else { "Switched off".into() }
                            }
                            Err(e) => format!("{e:#}"),
                        };
                    }
                    ui.label(
                        RichText::new(&p.name).font(egui::FontId::new(crate::theme::text::BODY, theme::semibold())).color(theme::TEXT),
                    );
                    crate::ui::tip::titled(
                        crate::theme::kit::chip(
                            ui,
                            if p.enabled { "On" } else { "Off" },
                            if p.enabled { crate::theme::Tone::Moss } else { crate::theme::Tone::Plain },
                        ),
                        if p.enabled { "Switched on" } else { "Switched off" },
                        if p.enabled {
                            "Its autoload runs in the game and it is part of exports."
                        } else {
                            "Not loaded, and left out of exports."
                        },
                    );
                });
                ui.label(
                    RichText::new(format!("addons/{}  v{}", p.id, p.version)).size(crate::theme::text::SMALL).color(theme::TEXT_MUTED),
                );
                if !p.description.is_empty() {
                    ui.add(
                        egui::Label::new(RichText::new(&p.description).size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY)).wrap(),
                    );
                }
                if !p.requires.is_empty() {
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("Needs: {}", p.requires.join(", ")))
                                .size(crate::theme::text::SMALL)
                                .color(theme::TEXT_MUTED),
                        )
                        .wrap(),
                    );
                }
            });
        }
        theme::row(ui, |ui| {
            ui.add(crate::theme::kit::TextEdit::singleline(&mut st.new_id).hint_text("plugin_id").desired_width(130.0));
            ui.add(crate::theme::kit::TextEdit::singleline(&mut st.new_name).hint_text("Name").desired_width(150.0));
            if crate::ui::tip::titled(
                crate::theme::btn(ui, "+ New plugin"),
                "Make a plugin",
                "Creates addons/<id>/ with a manifest and a starter script that adds an event command. Switch it on when you are ready.",
            )
            .clicked()
            {
                st.msg = match scaffold(proj, st.new_id.trim(), &st.new_name) {
                    Ok(_) => {
                        let m = format!("Created addons/{}: edit its script, then switch it on", st.new_id.trim());
                        st.new_id.clear();
                        st.new_name.clear();
                        changed = true;
                        m
                    }
                    Err(e) => format!("{e:#}"),
                };
            }
        });
        if !st.msg.is_empty() {
            ui.label(RichText::new(&st.msg).size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY));
        }
    });
    changed
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/assets/plugins/tests.rs"]
mod tests;
