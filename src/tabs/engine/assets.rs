use super::refs::{ini_get, ini_set};
use super::*;
use eframe::egui::RichText;

pub enum Kind {
    Bool,
    Choice(&'static [&'static str]),
    Number(f64, f64),
    Text,
}

pub struct Param {
    pub key: &'static str,
    pub label: &'static str,
    pub tip: &'static str,
    pub kind: Kind,
}

const IMAGE: &[Param] = &[
    Param { key: "compress/mode", label: "Compression", tip: "How the picture is stored in the game", kind: Kind::Choice(&["Lossless", "Lossy", "Compressed for the GPU", "Uncompressed for the GPU", "Basis Universal"]) },
    Param { key: "compress/lossy_quality", label: "Lossy quality", tip: "0 is smallest, 1 is best (lossy only)", kind: Kind::Number(0.0, 1.0) },
    Param { key: "compress/normal_map", label: "Normal map", tip: "Treat the picture as a normal map", kind: Kind::Choice(&["Detect", "Enable", "Disabled"]) },
    Param { key: "mipmaps/generate", label: "Mipmaps", tip: "Smaller copies so far-away pictures do not shimmer", kind: Kind::Bool },
    Param { key: "mipmaps/limit", label: "Mipmap limit", tip: "Stop making smaller copies after this many (-1 for all)", kind: Kind::Number(-1.0, 32.0) },
    Param { key: "process/fix_alpha_border", label: "Fix edges", tip: "Removes the light halo around cut-out pictures", kind: Kind::Bool },
    Param { key: "process/premult_alpha", label: "Premultiply alpha", tip: "Blends transparent pictures more accurately", kind: Kind::Bool },
    Param { key: "process/normal_map_invert_y", label: "Flip normal Y", tip: "For normal maps made for other tools", kind: Kind::Bool },
    Param { key: "process/size_limit", label: "Size limit", tip: "Shrinks anything bigger than this many pixels (0 keeps it)", kind: Kind::Number(0.0, 16384.0) },
    Param { key: "detect_3d/compress_to", label: "When used in 3D", tip: "What to do when a 3D material uses this picture", kind: Kind::Choice(&["Disabled", "Compressed for the GPU", "Basis Universal"]) },
];

const MODEL: &[Param] = &[
    Param { key: "nodes/root_type", label: "Root type", tip: "Kind of the top node, blank keeps the default", kind: Kind::Text },
    Param { key: "nodes/root_name", label: "Root name", tip: "Name of the top node, blank keeps the file name", kind: Kind::Text },
    Param { key: "nodes/root_scale", label: "Scale", tip: "Multiplies the whole model", kind: Kind::Number(0.001, 1000.0) },
    Param { key: "nodes/apply_root_scale", label: "Apply scale", tip: "Bake the scale into the meshes", kind: Kind::Bool },
    Param { key: "meshes/ensure_tangents", label: "Tangents", tip: "Needed for normal maps", kind: Kind::Bool },
    Param { key: "meshes/generate_lods", label: "Levels of detail", tip: "Simpler copies for when it is far away", kind: Kind::Bool },
    Param { key: "meshes/create_shadow_meshes", label: "Shadow meshes", tip: "Simpler copies used only for casting shadows", kind: Kind::Bool },
    Param { key: "meshes/light_baking", label: "Light baking", tip: "How baked lighting treats it", kind: Kind::Choice(&["Disabled", "Static", "Static with lightmaps", "Dynamic"]) },
    Param { key: "meshes/lightmap_texel_size", label: "Lightmap texel", tip: "Lightmap detail, smaller is sharper", kind: Kind::Number(0.001, 100.0) },
    Param { key: "gltf/embedded_image_handling", label: "Embedded pictures", tip: "What to do with pictures and materials inside the file", kind: Kind::Choice(&["Discard", "Extract to files", "Embed"]) },
    Param { key: "animation/import", label: "Animations", tip: "Bring the animations in", kind: Kind::Bool },
    Param { key: "animation/fps", label: "Animation rate", tip: "Frames per second to sample at", kind: Kind::Number(1.0, 240.0) },
    Param { key: "animation/trimming", label: "Trim animations", tip: "Cut empty time from the start and end", kind: Kind::Bool },
];

const MODEL_ADV: &[Param] = &[
    Param { key: "nodes/import_as_skeleton_bones", label: "Skeleton bones", tip: "Treat every node as a bone, for rigs exported without skins", kind: Kind::Bool },
    Param { key: "skins/use_named_skins", label: "Named skins", tip: "Keep the skin names from the file", kind: Kind::Bool },
    Param { key: "meshes/force_disable_compression", label: "No mesh compression", tip: "Store meshes at full precision", kind: Kind::Bool },
    Param { key: "animation/remove_immutable_tracks", label: "Drop still tracks", tip: "Leave out animation tracks that never change", kind: Kind::Bool },
    Param { key: "animation/import_rest_as_RESET", label: "Rest pose as RESET", tip: "Add a RESET animation holding the rest pose", kind: Kind::Bool },
    Param { key: "gltf/naming_version", label: "Naming rules", tip: "Which engine version's rules name the nodes", kind: Kind::Choice(&["Godot 4.0 or 4.1", "Godot 4.2 or later"]) },
    Param { key: "import_script/path", label: "Import script", tip: "A script that edits the model while it imports", kind: Kind::Text },
];

const WAV: &[Param] = &[
    Param { key: "edit/loop_mode", label: "Loop", tip: "What happens when the sound ends", kind: Kind::Choice(&["Detect from the file", "Off", "Forward", "Ping-pong", "Backward"]) },
    Param { key: "edit/loop_begin", label: "Loop begin", tip: "Sample to restart from", kind: Kind::Number(0.0, 1.0e9) },
    Param { key: "edit/loop_end", label: "Loop end", tip: "Sample to loop back at (-1 for the end)", kind: Kind::Number(-1.0, 1.0e9) },
    Param { key: "edit/trim", label: "Trim silence", tip: "Cut quiet bits from the ends", kind: Kind::Bool },
    Param { key: "edit/normalize", label: "Normalise", tip: "Make it as loud as it can be without clipping", kind: Kind::Bool },
    Param { key: "force/mono", label: "Mono", tip: "Mix to one channel", kind: Kind::Bool },
    Param { key: "force/8_bit", label: "8 bit", tip: "Smaller and rougher", kind: Kind::Bool },
    Param { key: "force/max_rate", label: "Limit sample rate", tip: "Lower the sample rate to the value below", kind: Kind::Bool },
    Param { key: "force/max_rate_hz", label: "Max rate (Hz)", tip: "Highest sample rate to keep", kind: Kind::Number(11025.0, 192000.0) },
    Param { key: "compress/mode", label: "Format", tip: "How it is stored", kind: Kind::Choice(&["Uncompressed", "Compressed in memory (ADPCM)", "Quite OK Audio"]) },
];

const COMPRESSED_AUDIO: &[Param] = &[
    Param { key: "loop", label: "Loop", tip: "Start over when it ends", kind: Kind::Bool },
    Param { key: "loop_offset", label: "Loop from", tip: "Seconds into the sound to restart from", kind: Kind::Number(0.0, 3600.0) },
    Param { key: "bpm", label: "Tempo", tip: "Beats per minute, for music that syncs", kind: Kind::Number(0.0, 400.0) },
    Param { key: "beat_count", label: "Beats", tip: "How many beats long", kind: Kind::Number(0.0, 100000.0) },
    Param { key: "bar_beats", label: "Beats per bar", tip: "Time signature top number", kind: Kind::Number(1.0, 32.0) },
];

const CSV: &[Param] = &[
    Param { key: "compress", label: "Compress", tip: "Store the table smaller", kind: Kind::Bool },
    Param { key: "delimiter", label: "Separator", tip: "Character between columns", kind: Kind::Choice(&["Comma", "Semicolon", "Tab"]) },
];

pub const IMAGE_PRESETS: &[(&str, &[(&str, &str)])] = &[
    ("2D pixel art", &[("compress/mode", "0"), ("mipmaps/generate", "false"), ("process/fix_alpha_border", "false"), ("detect_3d/compress_to", "0")]),
    ("3D texture", &[("compress/mode", "2"), ("mipmaps/generate", "true"), ("process/fix_alpha_border", "true"), ("compress/normal_map", "0")]),
    ("UI", &[("compress/mode", "0"), ("mipmaps/generate", "false"), ("process/fix_alpha_border", "true"), ("process/premult_alpha", "false")]),
    ("Normal map", &[("compress/mode", "2"), ("compress/normal_map", "1"), ("mipmaps/generate", "true"), ("process/fix_alpha_border", "false")]),
];

pub const PIXEL_FILTER: (&str, &str, &str) = ("rendering", "textures/canvas_textures/default_texture_filter", "0");

pub fn params_for(path: &Path) -> &'static [Param] {
    match path.extension().and_then(|extension| extension.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "bmp" | "tga" | "svg" => IMAGE,
        "glb" | "gltf" | "fbx" | "obj" | "dae" => MODEL,
        "wav" => WAV,
        "ogg" | "mp3" => COMPRESSED_AUDIO,
        "csv" => CSV,
        _ => &[],
    }
}

pub fn advanced_for(path: &Path) -> &'static [Param] {
    if is_model(path) && matches!(path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref(), Some("glb" | "gltf")) { MODEL_ADV } else { &[] }
}

pub fn importer_defaults(project_text: &str) -> Vec<(String, Vec<(String, String)>)> {
    let mut out: Vec<(String, Vec<(String, String)>)> = Vec::new();
    for importer in ["texture", "scene", "wav", "oggvorbisstr", "mp3", "csv_translation"] {
        if let Some(raw) = ini_get(project_text, "importer_defaults", importer) {
            let entries: Vec<(String, String)> = parse_dict(&raw);
            if !entries.is_empty() { out.push((importer.to_string(), entries)); }
        }
    }
    out
}

pub fn parse_dict(raw: &str) -> Vec<(String, String)> {
    let body: &str = raw.trim().trim_start_matches('{').trim_end_matches('}');
    let (mut parts, mut depth, mut quoted, mut start): (Vec<&str>, i32, bool, usize) = (Vec::new(), 0, false, 0);
    for (index, character) in body.char_indices() {
        match character { '"' => quoted = !quoted, '{' | '[' | '(' if !quoted => depth += 1, '}' | ']' | ')' if !quoted => depth -= 1, ',' if !quoted && depth == 0 => { parts.push(&body[start..index]); start = index + 1; } _ => {} }
    }
    parts.push(&body[start..]);
    parts.into_iter().filter_map(|part| { let part: &str = part.trim(); let rest: &str = part.strip_prefix('"')?; let end: usize = rest.find('"')?; let value: &str = rest[end + 1..].trim_start().strip_prefix(':')?; Some((rest[..end].to_string(), value.trim().to_string())) }).collect()
}

pub fn format_dict(entries: &[(String, String)]) -> String {
    format!("{{{}}}", entries.iter().map(|(key, value)| format!("\"{key}\": {value}")).collect::<Vec<_>>().join(", "))
}

pub fn write_importer_defaults(project_text: &str, importer: &str, entries: &[(String, String)]) -> String {
    if entries.is_empty() { return super::pcfg::remove(project_text, &format!("importer_defaults/{importer}")); }
    ini_set(project_text, "importer_defaults", importer, &format_dict(entries))
}

pub fn apply_preset_defaults(project_text: &str, preset: &str) -> Option<String> {
    let keys: &[(&str, &str)] = IMAGE_PRESETS.iter().find(|entry| entry.0 == preset)?.1;
    let mut entries: Vec<(String, String)> = importer_defaults(project_text).into_iter().find(|entry| entry.0 == "texture").map(|entry| entry.1).unwrap_or_default();
    for (key, value) in keys {
        match entries.iter_mut().find(|entry| entry.0 == *key) { Some(entry) => entry.1 = value.to_string(), None => entries.push((key.to_string(), value.to_string())) }
    }
    let mut text: String = write_importer_defaults(project_text, "texture", &entries);
    if preset == "2D pixel art" { text = ini_set(&text, PIXEL_FILTER.0, PIXEL_FILTER.1, PIXEL_FILTER.2); }
    Some(text)
}

pub fn is_model(path: &Path) -> bool {
    params_for(path).as_ptr() == MODEL.as_ptr()
}

pub fn is_image(path: &Path) -> bool {
    params_for(path).as_ptr() == IMAGE.as_ptr()
}

pub fn animation_names(path: &Path) -> Vec<String> {
    let Ok(bytes) = std::fs::read(path) else { return Vec::new() };
    let json_bytes: &[u8] = if bytes.starts_with(b"glTF") && bytes.len() > 20 {
        let length: usize = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as usize;
        bytes.get(20..20 + length).unwrap_or(&[])
    } else {
        &bytes
    };
    let Ok(doc) = serde_json::from_slice::<Value>(json_bytes) else { return Vec::new() };
    doc["animations"].as_array().map(|list| list.iter().enumerate().map(|(index, animation)| animation["name"].as_str().map(String::from).unwrap_or_else(|| format!("animation_{index}"))).collect()).unwrap_or_default()
}

pub fn loop_subresources(names: &[String]) -> String {
    let entries: Vec<String> = names.iter().map(|name| format!("\"{name}\": {{\"settings/loop_mode\": 1}}")).collect();
    format!("{{\"animations\": {{{}}}}}", entries.join(", "))
}

pub fn importer_name(sidecar_text: &str) -> Option<String> {
    ini_get(sidecar_text, "remap", "importer").map(|name| name.trim_matches('"').to_string()).filter(|name| !name.is_empty())
}

pub fn set_import_default(project_text: &str, sidecar_text: &str, params: &[Param]) -> Option<String> {
    let importer: String = importer_name(sidecar_text)?;
    let entries: Vec<String> = params.iter().filter_map(|param| read_value(sidecar_text, param.key).map(|value| format!("\"{}\": {}", param.key, value))).collect();
    if entries.is_empty() {
        return None;
    }
    Some(ini_set(project_text, "importer_defaults", &importer, &format!("{{{}}}", entries.join(", "))))
}

pub fn sidecar(path: &Path) -> PathBuf {
    PathBuf::from(format!("{}.import", path.display()))
}

pub fn read_value(import_text: &str, key: &str) -> Option<String> {
    ini_get(import_text, "params", key)
}

pub fn write_value(import_text: &str, key: &str, value: &str) -> String {
    ini_set(import_text, "params", key, value)
}

pub fn variant_scene_text(base_res: &str, root_name: &str) -> String {
    format!("[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"PackedScene\" path=\"{base_res}\" id=\"1\"]\n\n[node name=\"{root_name}\" instance=ExtResource(\"1\")]\n")
}

pub fn create_variant(project: &Path, base: &Path) -> Result<PathBuf, String> {
    let stem: String = base.file_stem().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    if stem.is_empty() || !base.is_file() {
        return Err("Pick a scene to make a variant of".into());
    }
    let folder: PathBuf = base.parent().map(Path::to_path_buf).unwrap_or_else(|| project.to_path_buf());
    let mut target: PathBuf = folder.join(format!("{stem}_variant.tscn"));
    let mut number: usize = 2;
    while target.exists() {
        target = folder.join(format!("{stem}_variant{number}.tscn"));
        number += 1;
    }
    let root_name: String = crate::ember::names::to_pascal(&stem);
    std::fs::write(&target, variant_scene_text(&res_path(project, base), &root_name)).map_err(|error| error.to_string())?;
    Ok(target)
}

pub fn copy_into_project(files: &[PathBuf], destination: &Path) -> Vec<PathBuf> {
    let _ = std::fs::create_dir_all(destination);
    let mut made: Vec<PathBuf> = Vec::new();
    for source in files {
        let Some(name) = source.file_name() else { continue };
        if !source.is_file() {
            continue;
        }
        let stem: String = source.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let extension: String = source.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
        let mut target: PathBuf = destination.join(name);
        let mut number: usize = 2;
        while target.exists() {
            target = destination.join(format!("{stem}_{number}{extension}"));
            number += 1;
        }
        if std::fs::copy(source, &target).is_ok() {
            made.push(target);
        }
    }
    made
}

fn param_row(ui: &mut egui::Ui, param: &Param, text: &str, updated: &mut String) {
    let current: String = read_value(text, param.key).unwrap_or_default();
    theme::row(ui, |ui| {
        ui.add_sized([110.0, theme::ROW_H], egui::Label::new(RichText::new(param.label).color(theme::BONE2).size(12.0)).truncate()).on_hover_text(param.tip);
        match &param.kind {
            Kind::Bool => {
                let mut on: bool = current == "true";
                if crate::forge_ui::toggle(ui, &mut on, "", "") {
                    *updated = write_value(updated, param.key, if on { "true" } else { "false" });
                }
            }
            Kind::Choice(options) => {
                let index: usize = current.parse().unwrap_or(0).min(options.len() - 1);
                egui::ComboBox::from_id_salt(("import", param.key)).selected_text(options[index]).width(ui.available_width() - 6.0).show_ui(ui, |ui| {
                    for (choice, label) in options.iter().enumerate() {
                        if ui.selectable_label(choice == index, *label).clicked() {
                            *updated = write_value(updated, param.key, &choice.to_string());
                        }
                    }
                });
            }
            Kind::Text => {
                let mut value: String = current.trim_matches('"').to_string();
                if ui.add(egui::TextEdit::singleline(&mut value).desired_width(ui.available_width() - 6.0)).changed() {
                    *updated = write_value(updated, param.key, &format!("\"{value}\""));
                }
            }
            Kind::Number(low, high) => {
                let mut value: f64 = current.parse().unwrap_or(0.0);
                if ui.add(egui::DragValue::new(&mut value).range(*low..=*high).speed(0.05)).changed() {
                    *updated = write_value(updated, param.key, &format!("{value}"));
                }
            }
        }
    });
}

impl Engine {
    pub(super) fn import_card(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let Some(path) = self.file_sel.clone() else {
            crate::forge_ui::empty(ui, "select", "Nothing selected", "Select a picture, model or sound to edit its import settings.");
            return;
        };
        let params: &'static [Param] = params_for(&path);
        let name: String = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        ui.label(RichText::new(&name).strong().color(theme::BONE));
        if params.is_empty() {
            crate::forge_ui::empty(ui, "setup", "No import settings", "This file type has no import settings.");
            return;
        }
        let side: PathBuf = sidecar(&path);
        let Ok(text) = std::fs::read_to_string(&side) else {
            ui.label(RichText::new("Not imported yet. Run Import first.").color(theme::BONE3).size(11.5));
            if theme::quiet_button(ui, "Import", "Import new files").clicked() {
                acts.push(Act::Reimport);
            }
            return;
        };
        let mut updated: String = text.clone();
        for param in params {
            param_row(ui, param, &text, &mut updated);
        }
        let advanced: &'static [Param] = advanced_for(&path);
        if !advanced.is_empty() {
            ui.collapsing("Advanced", |ui| {
                for param in advanced {
                    param_row(ui, param, &text, &mut updated);
                }
            });
        }
        let mut set_default: bool = false;
        let mut reimport: bool = false;
        if is_image(&path) {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Preset").color(theme::BONE2).size(12.0));
                egui::ComboBox::from_id_salt("import_preset").selected_text("Choose...").show_ui(ui, |ui| {
                    for (name, keys) in IMAGE_PRESETS {
                        if ui.selectable_label(false, *name).clicked() {
                            for (key, value) in *keys {
                                updated = write_value(&updated, key, value);
                            }
                            if *name == "2D pixel art" {
                                self.set_project_setting(PIXEL_FILTER.0, PIXEL_FILTER.1, PIXEL_FILTER.2);
                            }
                        }
                    }
                });
            }).response.on_hover_text("Fills the settings below. Pixel art also sets the project's default texture filter to Nearest");
        }
        if is_model(&path) && theme::quiet_button(ui, "Loop all animations", "Mark every animation in the file as looping").clicked() {
            let names: Vec<String> = animation_names(&path);
            if names.is_empty() {
                notify(Level::Info, "No animations found in this file");
            } else {
                updated = write_value(&updated, "_subresources", &loop_subresources(&names));
            }
        }
        if matches!(path.extension().and_then(|e| e.to_str()), Some("csv" | "po")) {
            crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Translations: add the imported file under Project settings, Localization, to use it.");
        }
        ui.horizontal(|ui| {
            if theme::quiet_button(ui, "Reimport", "Import it again now").clicked() {
                reimport = true;
            }
            if theme::quiet_button(ui, "Set as default for this type", "New files of this kind will start with these settings").clicked() {
                set_default = true;
            }
        });
        if set_default {
            self.save_import_default(&updated, params);
        }
        if reimport {
            self.xf.x.import_dirty = false;
            acts.push(Act::Reimport);
        }
        if updated != text {
            let _ = std::fs::write(&side, &updated);
            self.xf.x.import_dirty = true;
        }
        if self.xf.x.import_dirty && theme::primary_button(ui, "", "Apply", "Import it again with these settings").clicked() {
            self.xf.x.import_dirty = false;
            acts.push(Act::Reimport);
        }
    }

    pub(super) fn import_defaults_page(&mut self, ui: &mut egui::Ui) {
        let Some(project) = self.project() else { ui.label(RichText::new("Open a project first.").color(theme::BONE3)); return };
        let path: PathBuf = project.join("project.godot");
        let text: String = std::fs::read_to_string(&path).unwrap_or_default();
        crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "New files of each kind start with these settings. Saved in project.godot.");
        theme::section(ui, "Picture presets");
        let mut updated: Option<String> = None;
        theme::row(ui, |ui| {
            for (name, _) in IMAGE_PRESETS {
                if theme::sbtn(ui, *name).on_hover_text("Make this the default for new pictures").clicked() { updated = apply_preset_defaults(&text, name); }
            }
        });
        let defaults = importer_defaults(&text);
        if defaults.is_empty() { crate::forge_ui::empty(ui, "setup", "No defaults yet", "Pick a preset above, or use Set as default for this type in the file import settings."); }
        for (importer, entries) in &defaults {
            theme::section(ui, &format!("{} importer", importer));
            let mut edited: Vec<(String, String)> = entries.clone();
            let mut changed: bool = false;
            theme::grid(("import_defaults", importer)).show(ui, |ui| {
                let mut remove: Option<usize> = None;
                for (index, (key, value)) in edited.iter_mut().enumerate() {
                    theme::cell_label(ui, key.as_str());
                    let response = ui.add(egui::TextEdit::singleline(value).desired_width(160.0));
                    if response.lost_focus() { changed = true; }
                    if theme::sbtn(ui, "Remove").clicked() { remove = Some(index); }
                    ui.end_row();
                }
                if let Some(index) = remove { edited.remove(index); changed = true; }
            });
            if theme::sbtn(ui, "Clear all for this importer").clicked() { edited.clear(); changed = true; }
            if changed { updated = Some(write_importer_defaults(&text, importer, &edited)); }
        }
        if let Some(new_text) = updated {
            if new_text != text { match std::fs::write(&path, new_text) { Ok(_) => notify(Level::Success, "Import defaults saved"), Err(error) => notify(Level::Error, error.to_string()) } }
        }
    }

    fn set_project_setting(&mut self, section: &str, key: &str, value: &str) {
        let Some(project) = self.project() else { return };
        let path: PathBuf = project.join("project.godot");
        let text: String = std::fs::read_to_string(&path).unwrap_or_default();
        let updated: String = ini_set(&text, section, key, value);
        if updated != text {
            let _ = std::fs::write(&path, updated);
        }
    }

    fn save_import_default(&mut self, sidecar_text: &str, params: &[Param]) {
        let Some(project) = self.project() else { return };
        let path: PathBuf = project.join("project.godot");
        let text: String = std::fs::read_to_string(&path).unwrap_or_default();
        match set_import_default(&text, sidecar_text, params) {
            Some(updated) => {
                let _ = std::fs::write(&path, updated);
                notify(Level::Success, "Saved as the default for this type");
            }
            None => notify(Level::Info, "Nothing to save yet"),
        }
    }

    pub(super) fn take_dropped_files(&mut self, ui: &egui::Ui, acts: &mut Vec<Act>) {
        let dropped: Vec<PathBuf> = ui.ctx().input(|input| input.raw.dropped_files.iter().map(|file| file.path().to_path_buf()).collect());
        if dropped.is_empty() || !ui.rect_contains_pointer(ui.max_rect()) {
            return;
        }
        let Some(project) = self.project() else { return };
        let made: Vec<PathBuf> = copy_into_project(&dropped, &if self.xf.x.lib_dir.is_empty() { project.join("assets") } else { project.join(&self.xf.x.lib_dir) });
        if !made.is_empty() {
            notify(Level::Success, format!("Added {} file(s) to {}", made.len(), if self.xf.x.lib_dir.is_empty() { "assets/".to_string() } else { format!("{}/", self.xf.x.lib_dir) }));
            acts.push(Act::Reimport);
            acts.push(Act::RefreshFiles);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(label: &str) -> PathBuf {
        let dir: PathBuf = std::env::temp_dir().join(format!("kiln-assets-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn each_kind_of_file_has_its_settings() {
        assert_eq!(params_for(Path::new("a.PNG")).len(), 10);
        assert!(params_for(Path::new("a.glb")).len() > 10 && params_for(Path::new("a.wav")).len() > 5);
        assert_eq!(params_for(Path::new("a.csv")).len(), 2);
        assert!(is_model(Path::new("a.glb")) && is_image(Path::new("a.png")) && !is_image(Path::new("a.wav")));
        assert!(params_for(Path::new("a.json")).is_empty());
        assert_eq!(sidecar(Path::new("art/a.png")), PathBuf::from("art/a.png.import"));
    }

    #[test]
    fn import_settings_edit_only_their_line() {
        let text: &str = "[remap]\n\nimporter=\"texture\"\n\n[params]\n\ncompress/mode=0\nmipmaps/generate=false\n";
        let edited: String = write_value(text, "mipmaps/generate", "true");
        assert_eq!(read_value(&edited, "mipmaps/generate").as_deref(), Some("true"));
        assert_eq!(read_value(&edited, "compress/mode").as_deref(), Some("0"));
        assert!(edited.contains("importer=\"texture\""));
        let added: String = write_value(text, "process/fix_alpha_border", "true");
        assert_eq!(read_value(&added, "process/fix_alpha_border").as_deref(), Some("true"));
    }

    #[test]
    fn defaults_go_into_importer_defaults_and_loops_name_every_animation() {
        let sidecar: &str = "[remap]\n\nimporter=\"texture\"\n\n[params]\n\ncompress/mode=0\nmipmaps/generate=true\n";
        let project: String = set_import_default("[application]\n\nconfig/name=\"X\"\n", sidecar, IMAGE).unwrap();
        assert_eq!(ini_get(&project, "importer_defaults", "texture").unwrap(), "{\"compress/mode\": 0, \"mipmaps/generate\": true}");
        assert!(set_import_default("", "[remap]\n", IMAGE).is_none());
        assert_eq!(loop_subresources(&["Walk".into(), "Run".into()]), "{\"animations\": {\"Walk\": {\"settings/loop_mode\": 1}, \"Run\": {\"settings/loop_mode\": 1}}}");
        let dir: PathBuf = temp("gltf");
        let file: PathBuf = dir.join("a.gltf");
        std::fs::write(&file, "{\"animations\": [{\"name\": \"Idle\"}, {}]}").unwrap();
        assert_eq!(animation_names(&file), vec!["Idle".to_string(), "animation_1".to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn model_advanced_and_default_pages_read_and_write_dicts() {
        assert!(!advanced_for(Path::new("a.glb")).is_empty() && advanced_for(Path::new("a.png")).is_empty() && advanced_for(Path::new("a.fbx")).is_empty());
        let dict: Vec<(String, String)> = parse_dict("{\"compress/mode\": 0, \"mipmaps/generate\": false, \"_subresources\": {\"a\": {\"x\": 1, \"y\": 2}}}");
        assert_eq!(dict.len(), 3); assert_eq!(dict[2].0, "_subresources"); assert_eq!(parse_dict(&format_dict(&dict)), dict);
        let project: String = apply_preset_defaults("config_version=5\n", "2D pixel art").unwrap();
        assert!(project.contains("importer_defaults") && project.contains("default_texture_filter"));
        let read: Vec<(String, Vec<(String, String)>)> = importer_defaults(&project); assert_eq!(read[0].0, "texture"); assert!(read[0].1.iter().any(|e| e.0 == "mipmaps/generate" && e.1 == "false"));
        let again: String = apply_preset_defaults(&project, "UI").unwrap(); let back = importer_defaults(&again); assert!(back[0].1.iter().any(|e| e.0 == "process/fix_alpha_border" && e.1 == "true"));
        let cleared: String = write_importer_defaults(&again, "texture", &[]); assert!(importer_defaults(&cleared).is_empty());
        assert!(apply_preset_defaults("", "nope").is_none());
    }

    #[test]
    fn variants_inherit_and_never_overwrite() {
        let dir: PathBuf = temp("variant");
        let base: PathBuf = dir.join("enemy.tscn");
        std::fs::write(&base, "[gd_scene format=3]\n\n[node name=\"Enemy\" type=\"Node2D\"]\n").unwrap();
        let first: PathBuf = create_variant(&dir, &base).unwrap();
        let second: PathBuf = create_variant(&dir, &base).unwrap();
        assert_ne!(first, second);
        let text: String = std::fs::read_to_string(&first).unwrap();
        assert!(text.contains("instance=ExtResource") && text.contains("res://enemy.tscn"));
        assert!(create_variant(&dir, &dir.join("missing.tscn")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dropped_files_are_copied_without_clobbering() {
        let dir: PathBuf = temp("drop");
        let source: PathBuf = dir.join("hero.png");
        std::fs::write(&source, b"x").unwrap();
        let target: PathBuf = dir.join("assets");
        assert_eq!(copy_into_project(&[source.clone()], &target).len(), 1);
        let again: Vec<PathBuf> = copy_into_project(&[source.clone()], &target);
        assert_eq!(again.len(), 1);
        assert!(again[0].file_name().unwrap().to_string_lossy().contains("hero_2"));
        assert!(copy_into_project(&[dir.join("nothing.png")], &target).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
