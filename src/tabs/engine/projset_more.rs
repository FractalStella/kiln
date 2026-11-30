use super::pcfg;
use eframe::egui::{self, RichText};
use std::path::Path;
use crate::theme;

pub(super) const REMAPS_KEY: &str = "internationalization/locale/translation_remaps";
const FEATURE_TAGS: [&str; 11] = ["mobile", "web", "pc", "windows", "linux", "macos", "android", "ios", "debug", "release", "editor"];
const GLOBAL_TYPES: [(&str, &str); 9] = [("float", "0.0"), ("int", "0"), ("bool", "false"), ("vec2", "Vector2(0, 0)"), ("vec3", "Vector3(0, 0, 0)"), ("vec4", "Vector4(0, 0, 0, 0)"), ("color", "Color(1, 1, 1, 1)"), ("transform", "Transform3D(1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0)"), ("sampler2D", "\"\"")];

#[derive(Default)]
pub(super) struct More {
    pub remap_from: String,
    pub remap_to: String,
    pub remap_locale: String,
    pub global_name: String,
    pub global_type: usize,
    pub over_setting: String,
    pub over_feature: String,
    pub over_value: String,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Remap {
    pub from: String,
    pub to: Vec<(String, String)>,
}

fn quoted(text: &str) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = vec![];
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '"' {
            continue;
        }
        let mut word: String = String::new();
        while let Some(next) = chars.next() {
            match next {
                '\\' => word.extend(chars.next()),
                '"' => break,
                other => word.push(other),
            }
        }
        while chars.peek().is_some_and(|c| c.is_whitespace()) {
            chars.next();
        }
        out.push((word, chars.peek() == Some(&':')));
    }
    out
}

pub(super) fn read_remaps(text: &str) -> Vec<Remap> {
    let Some(value) = pcfg::get(text, REMAPS_KEY) else { return vec![] };
    let mut out: Vec<Remap> = vec![];
    for (word, is_key) in quoted(&value) {
        if is_key {
            out.push(Remap { from: word, to: vec![] });
        } else if let Some(last) = out.last_mut() {
            if let Some((path, locale)) = word.rsplit_once(':') {
                last.to.push((path.to_string(), locale.to_string()));
            }
        }
    }
    out
}

pub(super) fn write_remaps(text: &str, remaps: &[Remap]) -> String {
    if remaps.iter().all(|r| r.to.is_empty()) {
        return pcfg::remove(text, REMAPS_KEY);
    }
    let body: Vec<String> = remaps
        .iter()
        .filter(|r| !r.to.is_empty())
        .map(|r| {
            let list: Vec<String> = r.to.iter().map(|(path, locale)| format!("{path}:{locale}")).collect();
            format!("{}: {}", pcfg::quote(&r.from), pcfg::psa_fmt(&list))
        })
        .collect();
    pcfg::set(text, REMAPS_KEY, &format!("{{\n{}\n}}", body.join(",\n")))
}

pub(super) fn read_globals(text: &str) -> Vec<(String, String, String)> {
    pcfg::section(text, "shader_globals")
        .into_iter()
        .map(|(name, body)| {
            let mut kind: String = String::new();
            let mut value: String = String::new();
            for line in body.lines() {
                let line: &str = line.trim().trim_end_matches(',');
                if let Some(rest) = line.strip_prefix("\"type\":") {
                    kind = pcfg::unquote(rest.trim());
                } else if let Some(rest) = line.strip_prefix("\"value\":") {
                    value = rest.trim().to_string();
                }
            }
            (name, kind, value)
        })
        .collect()
}

pub(super) fn write_globals(text: &str, list: &[(String, String, String)]) -> String {
    let lines: Vec<String> = list.iter().map(|(name, kind, value)| format!("{name}={{\n\"type\": {},\n\"value\": {value}\n}}", pcfg::quote(kind))).collect();
    pcfg::replace_section(text, "shader_globals", &lines)
}

pub(super) fn read_overrides(text: &str) -> Vec<(String, String)> {
    pcfg::parse(text)
        .items
        .into_iter()
        .filter(|item| !matches!(item.section.as_str(), "input" | "shader_globals" | "autoload" | "global_group" | "layer_names"))
        .filter(|item| item.name.rsplit('/').next().is_some_and(|last| last.contains('.')))
        .map(|item| (item.name, item.value))
        .collect()
}

fn project_text(project: &Path) -> String {
    std::fs::read_to_string(project.join("project.godot")).unwrap_or_default()
}

pub(super) type Edit = Box<dyn Fn(&str) -> String>;

pub(super) fn globals_ui(ui: &mut egui::Ui, more: &mut More, project: &Path) -> Option<Edit> {
    let text: String = project_text(project);
    let list: Vec<(String, String, String)> = read_globals(&text);
    let mut next: Option<Vec<(String, String, String)>> = None;
    theme::grid("ps_globals_grid").show(ui, |ui| {
        for (index, (name, kind, value)) in list.iter().enumerate() {
            ui.label(RichText::new(name).monospace().color(theme::EMBER_HI));
            ui.label(RichText::new(kind).size(11.5).color(theme::BONE3));
            let id: egui::Id = egui::Id::new(("ps_global_value", name));
            let mut buffer: String = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| value.clone());
            let field = ui.add(egui::TextEdit::singleline(&mut buffer).desired_width(280.0));
            if !field.has_focus() && !field.lost_focus() {
                buffer = value.clone();
            }
            if field.lost_focus() && buffer != *value {
                let mut changed = list.clone();
                changed[index].2 = buffer.clone();
                next = Some(changed);
            }
            ui.data_mut(|d| d.insert_temp(id, buffer));
            if theme::sbtn(ui, "Remove").clicked() {
                let mut changed = list.clone();
                changed.remove(index);
                next = Some(changed);
            }
            ui.end_row();
        }
    });
    if list.is_empty() {
        ui.label(RichText::new("No shader globals yet. A shader reads one with: global uniform float name;").size(11.5).color(theme::BONE3));
    }
    theme::row(ui, |ui| {
        ui.add(egui::TextEdit::singleline(&mut more.global_name).hint_text("name").desired_width(theme::LABEL_W));
        let current: usize = more.global_type.min(GLOBAL_TYPES.len() - 1);
        egui::ComboBox::from_id_salt("ps_global_type").selected_text(GLOBAL_TYPES[current].0).show_ui(ui, |ui| {
            for (index, (label, _)) in GLOBAL_TYPES.iter().enumerate() {
                ui.selectable_value(&mut more.global_type, index, *label);
            }
        });
        let name: String = more.global_name.trim().replace(' ', "_");
        let fits: bool = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !list.iter().any(|entry| entry.0 == name);
        if ui.add_enabled(fits, egui::Button::new("Add shader global")).on_disabled_hover_text("Type a new name using letters, numbers and _").clicked() {
            let mut changed = list.clone();
            changed.push((name, GLOBAL_TYPES[current].0.to_string(), GLOBAL_TYPES[current].1.to_string()));
            next = Some(changed);
            more.global_name.clear();
        }
    });
    next.map(|list| Box::new(move |text: &str| write_globals(text, &list)) as Edit)
}

pub(super) fn overrides_ui(ui: &mut egui::Ui, more: &mut More, project: &Path, settings: &[(String, String)]) -> Option<Edit> {
    let text: String = project_text(project);
    let list: Vec<(String, String)> = read_overrides(&text);
    let mut out: Option<Edit> = None;
    let title: String = format!("Per-platform overrides ({})", list.len());
    egui::CollapsingHeader::new(title).id_salt("ps_overrides").show(ui, |ui| {
        ui.label(RichText::new("A different value for one platform or build type, such as a lighter renderer on mobile.").size(11.5).color(theme::BONE3));
        theme::grid("ps_override_grid").show(ui, |ui| {
            for (name, value) in &list {
                ui.label(RichText::new(name).monospace().size(11.5));
                ui.add(egui::Label::new(RichText::new(value).size(11.5).color(theme::BONE2)).truncate());
                if theme::sbtn(ui, "Remove").clicked() {
                    let name: String = name.clone();
                    out = Some(Box::new(move |text: &str| pcfg::remove(text, &name)));
                }
                ui.end_row();
            }
        });
        ui.horizontal_wrapped(|ui| {
            let wanted: String = more.over_setting.to_lowercase();
            ui.add(egui::TextEdit::singleline(&mut more.over_setting).hint_text("setting, e.g. rendering/renderer/rendering_method").desired_width(330.0));
            ui.menu_button("Pick ▾", |ui| {
                egui::ScrollArea::vertical().max_height(260.0).min_scrolled_height(240.0).show(ui, |ui| {
                    for (name, value) in settings.iter().filter(|entry| entry.0.to_lowercase().contains(&wanted)).take(200) {
                        if ui.button(name).clicked() {
                            more.over_setting = name.clone();
                            more.over_value = value.clone();
                            ui.close();
                        }
                    }
                });
            });
            egui::ComboBox::from_id_salt("ps_override_tag").selected_text(if more.over_feature.is_empty() { "platform" } else { more.over_feature.as_str() }).show_ui(ui, |ui| {
                for tag in FEATURE_TAGS {
                    if ui.selectable_label(more.over_feature == tag, tag).clicked() {
                        more.over_feature = tag.to_string();
                    }
                }
            });
            ui.add(egui::TextEdit::singleline(&mut more.over_value).hint_text("value as written in the file").desired_width(180.0));
            let ready: bool = more.over_setting.contains('/') && !more.over_feature.is_empty() && !more.over_value.trim().is_empty();
            if ui.add_enabled(ready, egui::Button::new("Add override")).on_disabled_hover_text("Fill in a setting with a / in it, a feature and a value").clicked() {
                let name: String = format!("{}.{}", more.over_setting.trim(), more.over_feature);
                let value: String = more.over_value.trim().to_string();
                out = Some(Box::new(move |text: &str| pcfg::set(text, &name, &value)));
                more.over_setting.clear();
                more.over_value.clear();
            }
        });
    });
    out
}

pub(super) fn remaps_ui(ui: &mut egui::Ui, more: &mut More, project: &Path) -> Option<Edit> {
    let list: Vec<Remap> = read_remaps(&project_text(project));
    let mut next: Option<Vec<Remap>> = None;
    theme::grid("ps_remap_grid").show(ui, |ui| {
        for (at, remap) in list.iter().enumerate() {
            for (to_at, (path, locale)) in remap.to.iter().enumerate() {
                ui.add(egui::Label::new(RichText::new(&remap.from).size(11.5)).truncate());
                ui.label(RichText::new(format!("{locale} →")).size(11.5).color(theme::EMBER_HI));
                ui.add(egui::Label::new(RichText::new(path).size(11.5).color(theme::BONE2)).truncate());
                if theme::sbtn(ui, "Remove").clicked() {
                    let mut changed = list.clone();
                    changed[at].to.remove(to_at);
                    next = Some(changed);
                }
                ui.end_row();
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.add(egui::TextEdit::singleline(&mut more.remap_from).hint_text("res://sign.png").desired_width(190.0));
        ui.add(egui::TextEdit::singleline(&mut more.remap_to).hint_text("res://sign_es.png").desired_width(190.0));
        ui.add(egui::TextEdit::singleline(&mut more.remap_locale).hint_text("es").desired_width(50.0));
        let ready: bool = more.remap_from.starts_with("res://") && more.remap_to.starts_with("res://") && !more.remap_locale.trim().is_empty();
        if ui.add_enabled(ready, egui::Button::new("Add remap")).on_disabled_hover_text("Both paths must start with res://, with a language code").clicked() {
            let mut changed = list.clone();
            let pair: (String, String) = (more.remap_to.trim().to_string(), more.remap_locale.trim().to_string());
            match changed.iter_mut().find(|r| r.from == more.remap_from.trim()) {
                Some(found) => found.to.push(pair),
                None => changed.push(Remap { from: more.remap_from.trim().to_string(), to: vec![pair] }),
            }
            next = Some(changed);
            more.remap_to.clear();
        }
    });
    next.map(|list| Box::new(move |text: &str| write_remaps(text, &list)) as Edit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remaps_round_trip() {
        let list: Vec<Remap> = vec![Remap { from: "res://a.png".into(), to: vec![("res://a_es.png".into(), "es".into()), ("res://a_fr.png".into(), "fr".into())] }];
        let text: String = write_remaps("config_version=5\n", &list);
        assert_eq!(read_remaps(&text), list);
        assert!(read_remaps(&write_remaps(&text, &[])).is_empty());
    }

    #[test]
    fn shader_globals_round_trip() {
        let list: Vec<(String, String, String)> = vec![("wind".into(), "vec2".into(), "Vector2(1, 0)".into())];
        let text: String = write_globals("config_version=5\n", &list);
        assert_eq!(read_globals(&text), list);
    }

    #[test]
    fn overrides_are_the_dotted_names() {
        let text: &str = "[rendering]\n\nrenderer/rendering_method.mobile=\"mobile\"\nrenderer/rendering_method=\"forward_plus\"\n";
        assert_eq!(read_overrides(text), vec![("rendering/renderer/rendering_method.mobile".to_string(), "\"mobile\"".to_string())]);
    }
}
