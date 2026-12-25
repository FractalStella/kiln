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
    Param {
        key: "compress/mode",
        label: "Compression",
        tip: "How the picture is stored in the game",
        kind: Kind::Choice(&["Lossless", "Lossy", "Compressed for the GPU", "Uncompressed for the GPU", "Basis Universal"]),
    },
    Param {
        key: "compress/lossy_quality",
        label: "Lossy quality",
        tip: "0 is smallest, 1 is best (lossy only)",
        kind: Kind::Number(0.0, 1.0),
    },
    Param {
        key: "compress/normal_map",
        label: "Normal map",
        tip: "Treat the picture as a normal map",
        kind: Kind::Choice(&["Detect", "Enable", "Disabled"]),
    },
    Param { key: "mipmaps/generate", label: "Mipmaps", tip: "Smaller copies so far-away pictures do not shimmer", kind: Kind::Bool },
    Param {
        key: "mipmaps/limit",
        label: "Mipmap limit",
        tip: "Stop making smaller copies after this many (-1 for all)",
        kind: Kind::Number(-1.0, 32.0),
    },
    Param { key: "process/fix_alpha_border", label: "Fix edges", tip: "Removes the light halo around cut-out pictures", kind: Kind::Bool },
    Param {
        key: "process/premult_alpha",
        label: "Premultiply alpha",
        tip: "Blends transparent pictures more accurately",
        kind: Kind::Bool,
    },
    Param { key: "process/normal_map_invert_y", label: "Flip normal Y", tip: "For normal maps made for other tools", kind: Kind::Bool },
    Param {
        key: "process/size_limit",
        label: "Size limit",
        tip: "Shrinks anything bigger than this many pixels (0 keeps it)",
        kind: Kind::Number(0.0, 16384.0),
    },
    Param {
        key: "detect_3d/compress_to",
        label: "When used in 3D",
        tip: "What to do when a 3D material uses this picture",
        kind: Kind::Choice(&["Disabled", "Compressed for the GPU", "Basis Universal"]),
    },
];

const MODEL: &[Param] = &[
    Param { key: "nodes/root_type", label: "Root type", tip: "Kind of the top node, blank keeps the default", kind: Kind::Text },
    Param { key: "nodes/root_name", label: "Root name", tip: "Name of the top node, blank keeps the file name", kind: Kind::Text },
    Param { key: "nodes/root_scale", label: "Scale", tip: "Multiplies the whole model", kind: Kind::Number(0.001, 1000.0) },
    Param { key: "nodes/apply_root_scale", label: "Apply scale", tip: "Bake the scale into the meshes", kind: Kind::Bool },
    Param { key: "meshes/ensure_tangents", label: "Tangents", tip: "Needed for normal maps", kind: Kind::Bool },
    Param { key: "meshes/generate_lods", label: "Levels of detail", tip: "Simpler copies for when it is far away", kind: Kind::Bool },
    Param {
        key: "meshes/create_shadow_meshes",
        label: "Shadow meshes",
        tip: "Simpler copies used only for casting shadows",
        kind: Kind::Bool,
    },
    Param {
        key: "meshes/light_baking",
        label: "Light baking",
        tip: "How baked lighting treats it",
        kind: Kind::Choice(&["Disabled", "Static", "Static with lightmaps", "Dynamic"]),
    },
    Param {
        key: "meshes/lightmap_texel_size",
        label: "Lightmap texel",
        tip: "Lightmap detail, smaller is sharper",
        kind: Kind::Number(0.001, 100.0),
    },
    Param {
        key: "gltf/embedded_image_handling",
        label: "Embedded pictures",
        tip: "What to do with pictures and materials inside the file",
        kind: Kind::Choice(&["Discard", "Extract to files", "Embed"]),
    },
    Param { key: "animation/import", label: "Animations", tip: "Bring the animations in", kind: Kind::Bool },
    Param { key: "animation/fps", label: "Animation rate", tip: "Frames per second to sample at", kind: Kind::Number(1.0, 240.0) },
    Param { key: "animation/trimming", label: "Trim animations", tip: "Cut empty time from the start and end", kind: Kind::Bool },
];

const MODEL_ADV: &[Param] = &[
    Param {
        key: "nodes/import_as_skeleton_bones",
        label: "Skeleton bones",
        tip: "Treat every node as a bone, for rigs exported without skins",
        kind: Kind::Bool,
    },
    Param { key: "skins/use_named_skins", label: "Named skins", tip: "Keep the skin names from the file", kind: Kind::Bool },
    Param {
        key: "meshes/force_disable_compression",
        label: "No mesh compression",
        tip: "Store meshes at full precision",
        kind: Kind::Bool,
    },
    Param {
        key: "animation/remove_immutable_tracks",
        label: "Drop still tracks",
        tip: "Leave out animation tracks that never change",
        kind: Kind::Bool,
    },
    Param {
        key: "animation/import_rest_as_RESET",
        label: "Rest pose as RESET",
        tip: "Add a RESET animation holding the rest pose",
        kind: Kind::Bool,
    },
    Param {
        key: "gltf/naming_version",
        label: "Naming rules",
        tip: "Which engine version's rules name the nodes",
        kind: Kind::Choice(&["Godot 4.0 or 4.1", "Godot 4.2 or later"]),
    },
    Param { key: "import_script/path", label: "Import script", tip: "A script that edits the model while it imports", kind: Kind::Text },
];

const WAV: &[Param] = &[
    Param {
        key: "edit/loop_mode",
        label: "Loop",
        tip: "What happens when the sound ends",
        kind: Kind::Choice(&["Detect from the file", "Off", "Forward", "Ping-pong", "Backward"]),
    },
    Param { key: "edit/loop_begin", label: "Loop begin", tip: "Sample to restart from", kind: Kind::Number(0.0, 1.0e9) },
    Param { key: "edit/loop_end", label: "Loop end", tip: "Sample to loop back at (-1 for the end)", kind: Kind::Number(-1.0, 1.0e9) },
    Param { key: "edit/trim", label: "Trim silence", tip: "Cut quiet bits from the ends", kind: Kind::Bool },
    Param { key: "edit/normalize", label: "Normalise", tip: "Make it as loud as it can be without clipping", kind: Kind::Bool },
    Param { key: "force/mono", label: "Mono", tip: "Mix to one channel", kind: Kind::Bool },
    Param { key: "force/8_bit", label: "8 bit", tip: "Smaller and rougher", kind: Kind::Bool },
    Param { key: "force/max_rate", label: "Limit sample rate", tip: "Lower the sample rate to the value below", kind: Kind::Bool },
    Param { key: "force/max_rate_hz", label: "Max rate (Hz)", tip: "Highest sample rate to keep", kind: Kind::Number(11025.0, 192000.0) },
    Param {
        key: "compress/mode",
        label: "Format",
        tip: "How it is stored",
        kind: Kind::Choice(&["Uncompressed", "Compressed in memory (ADPCM)", "Quite OK Audio"]),
    },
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
    (
        "2D pixel art",
        &[("compress/mode", "0"), ("mipmaps/generate", "false"), ("process/fix_alpha_border", "false"), ("detect_3d/compress_to", "0")],
    ),
    (
        "3D texture",
        &[("compress/mode", "2"), ("mipmaps/generate", "true"), ("process/fix_alpha_border", "true"), ("compress/normal_map", "0")],
    ),
    (
        "UI",
        &[("compress/mode", "0"), ("mipmaps/generate", "false"), ("process/fix_alpha_border", "true"), ("process/premult_alpha", "false")],
    ),
    (
        "Normal map",
        &[("compress/mode", "2"), ("compress/normal_map", "1"), ("mipmaps/generate", "true"), ("process/fix_alpha_border", "false")],
    ),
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
    if is_model(path)
        && matches!(path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref(), Some("glb" | "gltf"))
    {
        MODEL_ADV
    } else {
        &[]
    }
}

pub fn importer_defaults(project_text: &str) -> Vec<(String, Vec<(String, String)>)> {
    let mut out: Vec<(String, Vec<(String, String)>)> = Vec::new();
    for importer in ["texture", "scene", "wav", "oggvorbisstr", "mp3", "csv_translation"] {
        if let Some(raw) = ini_get(project_text, "importer_defaults", importer) {
            let entries: Vec<(String, String)> = parse_dict(&raw);
            if !entries.is_empty() {
                out.push((importer.to_string(), entries));
            }
        }
    }
    out
}

pub fn parse_dict(raw: &str) -> Vec<(String, String)> {
    let body: &str = raw.trim().trim_start_matches('{').trim_end_matches('}');
    let (mut parts, mut depth, mut quoted, mut start): (Vec<&str>, i32, bool, usize) = (Vec::new(), 0, false, 0);
    for (index, character) in body.char_indices() {
        match character {
            '"' => quoted = !quoted,
            '{' | '[' | '(' if !quoted => depth += 1,
            '}' | ']' | ')' if !quoted => depth -= 1,
            ',' if !quoted && depth == 0 => {
                parts.push(&body[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    parts.push(&body[start..]);
    parts
        .into_iter()
        .filter_map(|part| {
            let part: &str = part.trim();
            let rest: &str = part.strip_prefix('"')?;
            let end: usize = rest.find('"')?;
            let value: &str = rest[end + 1..].trim_start().strip_prefix(':')?;
            Some((rest[..end].to_string(), value.trim().to_string()))
        })
        .collect()
}

pub fn format_dict(entries: &[(String, String)]) -> String {
    format!("{{{}}}", entries.iter().map(|(key, value)| format!("\"{key}\": {value}")).collect::<Vec<_>>().join(", "))
}

pub fn write_importer_defaults(project_text: &str, importer: &str, entries: &[(String, String)]) -> String {
    if entries.is_empty() {
        return super::pcfg::remove(project_text, &format!("importer_defaults/{importer}"));
    }
    ini_set(project_text, "importer_defaults", importer, &format_dict(entries))
}

pub fn apply_preset_defaults(project_text: &str, preset: &str) -> Option<String> {
    let keys: &[(&str, &str)] = IMAGE_PRESETS.iter().find(|entry| entry.0 == preset)?.1;
    let mut entries: Vec<(String, String)> =
        importer_defaults(project_text).into_iter().find(|entry| entry.0 == "texture").map(|entry| entry.1).unwrap_or_default();
    for (key, value) in keys {
        match entries.iter_mut().find(|entry| entry.0 == *key) {
            Some(entry) => entry.1 = value.to_string(),
            None => entries.push((key.to_string(), value.to_string())),
        }
    }
    let mut text: String = write_importer_defaults(project_text, "texture", &entries);
    if preset == "2D pixel art" {
        text = ini_set(&text, PIXEL_FILTER.0, PIXEL_FILTER.1, PIXEL_FILTER.2);
    }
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
    doc["animations"]
        .as_array()
        .map(|list| {
            list.iter()
                .enumerate()
                .map(|(index, animation)| animation["name"].as_str().map(String::from).unwrap_or_else(|| format!("animation_{index}")))
                .collect()
        })
        .unwrap_or_default()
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
    let entries: Vec<String> = params
        .iter()
        .filter_map(|param| read_value(sidecar_text, param.key).map(|value| format!("\"{}\": {}", param.key, value)))
        .collect();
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
    format!(
        "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"PackedScene\" path=\"{base_res}\" id=\"1\"]\n\n[node name=\"{root_name}\" instance=ExtResource(\"1\")]\n"
    )
}

pub fn create_variant(project: &Path, base: &Path) -> anyhow::Result<PathBuf> {
    let stem: String = base.file_stem().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    if stem.is_empty() || !base.is_file() {
        return Err(anyhow::anyhow!("Pick a scene to make a variant of"));
    }
    let folder: PathBuf = base.parent().map(Path::to_path_buf).unwrap_or_else(|| project.to_path_buf());
    let mut target: PathBuf = folder.join(format!("{stem}_variant.tscn"));
    let mut number: usize = 2;
    while target.exists() {
        target = folder.join(format!("{stem}_variant{number}.tscn"));
        number += 1;
    }
    let root_name: String = crate::gdscript::names::to_pascal(&stem);
    crate::util::files::save_file(&target, variant_scene_text(&res_path(project, base), &root_name))?;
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
    let label = |ui: &mut egui::Ui| {
        ui.add(egui::Label::new(RichText::new(param.label).color(theme::TEXT_SECONDARY).size(crate::theme::text::BODY)).truncate())
            .on_hover_text(param.tip);
    };
    ui.add_space(2.0);
    match &param.kind {
        Kind::Bool => {
            let mut on: bool = current == "true";
            ui.horizontal(|ui| {
                if crate::forge_ui::toggle(ui, &mut on, "", "") {
                    *updated = write_value(updated, param.key, if on { "true" } else { "false" });
                }
                label(ui);
            });
        }
        Kind::Choice(options) => {
            label(ui);
            let index: usize = current.parse().unwrap_or(0).min(options.len() - 1);
            crate::theme::kit::ComboBox::from_id_salt(("import", param.key))
                .selected_text(options[index])
                .width((ui.available_width() - 30.0).max(60.0))
                .show_ui(ui, |ui| {
                    for (choice, label) in options.iter().enumerate() {
                        if crate::theme::kit::selectable_label(ui, choice == index, *label).clicked() {
                            *updated = write_value(updated, param.key, &choice.to_string());
                        }
                    }
                });
        }
        Kind::Text => {
            label(ui);
            let mut value: String = current.trim_matches('"').to_string();
            if ui.add(crate::theme::kit::TextEdit::singleline(&mut value).desired_width((ui.available_width() - 8.0).max(60.0))).changed() {
                *updated = write_value(updated, param.key, &format!("\"{value}\""));
            }
        }
        Kind::Number(low, high) => {
            ui.horizontal(|ui| {
                label(ui);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let mut value: f64 = current.parse().unwrap_or(0.0);
                    if ui.add(crate::theme::kit::DragValue::new(&mut value).range(*low..=*high).speed(0.05)).changed() {
                        *updated = write_value(updated, param.key, &format!("{value}"));
                    }
                });
            });
        }
    }
}

impl Engine {
    pub(super) fn import_card(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let Some(path) = self.file_sel.clone() else {
            crate::theme::empty_note(ui, "select", "Nothing selected", "Select a picture, model or sound.");
            return;
        };
        let params: &'static [Param] = params_for(&path);
        let name: String = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        ui.label(RichText::new(&name).strong().color(theme::TEXT));
        if params.is_empty() {
            crate::theme::empty_note(ui, "sliders", "No import settings", "");
            return;
        }
        let side: PathBuf = sidecar(&path);
        let Ok(text) = std::fs::read_to_string(&side) else {
            ui.label(RichText::new("Not imported yet. Run Import first.").color(theme::TEXT_MUTED).size(crate::theme::text::BODY));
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
            crate::theme::kit::Fold::new("Advanced").show(ui, |ui| {
                for param in advanced {
                    param_row(ui, param, &text, &mut updated);
                }
            });
        }
        let mut set_default: bool = false;
        let mut reimport: bool = false;
        if is_image(&path) {
            ui.vertical(|ui| {
                ui.label(RichText::new("Preset").color(theme::TEXT_SECONDARY).size(crate::theme::text::BODY));
                crate::theme::kit::ComboBox::from_id_salt("import_preset")
                    .selected_text("Choose...")
                    .width((ui.available_width() - 30.0).max(60.0))
                    .show_ui(ui, |ui| {
                        for (name, keys) in IMAGE_PRESETS {
                            if crate::theme::kit::selectable_label(ui, false, *name).clicked() {
                                for (key, value) in *keys {
                                    updated = write_value(&updated, key, value);
                                }
                                if *name == "2D pixel art" {
                                    self.set_project_setting(PIXEL_FILTER.0, PIXEL_FILTER.1, PIXEL_FILTER.2);
                                }
                            }
                        }
                    });
            })
            .response
            .on_hover_text("Fills the settings below. Pixel art also sets the project's default texture filter to Nearest");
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
            crate::theme::note(
                ui,
                crate::theme::Tone::Teal,
                "Translations: add the imported file under Game settings, Languages, to use it.",
            );
        }
        ui.add_space(4.0);
        let wide: f32 = ui.available_width();
        if crate::theme::btn_icon_wide(ui, "refresh", "Reimport", wide).on_hover_text("Import it again now").clicked() {
            reimport = true;
        }
        if crate::theme::btn_icon_wide(ui, "check", "Set as default for this type", wide)
            .on_hover_text("New files of this kind will start with these settings")
            .clicked()
        {
            set_default = true;
        }
        if set_default {
            self.save_import_default(&updated, params);
        }
        if reimport {
            self.xf.x.import_dirty = false;
            acts.push(Act::Reimport);
        }
        if updated != text {
            match crate::util::files::save_file(&side, &updated) {
                Ok(()) => self.xf.x.import_dirty = true,
                Err(e) => notify(Level::Error, format!("Could not save the import settings: {e}")),
            }
        }
        if self.xf.x.import_dirty && crate::theme::btn(ui, "Apply").on_hover_text("Import it again with these settings").clicked() {
            self.xf.x.import_dirty = false;
            acts.push(Act::Reimport);
        }
    }

    pub(super) fn import_defaults_page(&mut self, ui: &mut egui::Ui) {
        let Some(project) = self.project() else {
            ui.label(RichText::new("Open a project first.").color(theme::TEXT_MUTED));
            return;
        };
        let path: PathBuf = project.join(crate::project::godot::GAME_FILE);
        let text: String = match crate::util::files::read_or_empty(&path) {
            Ok(text) => text,
            Err(e) => {
                theme::note(ui, theme::Tone::Rust, &format!("The game's settings could not be read: {e}"));
                return;
            }
        };
        theme::section(ui, "Picture presets");
        let mut updated: Option<String> = None;
        theme::row(ui, |ui| {
            for (name, _) in IMAGE_PRESETS {
                if theme::sbtn(ui, *name).on_hover_text("Make this the default for new pictures").clicked() {
                    updated = apply_preset_defaults(&text, name);
                }
            }
        });
        let defaults = importer_defaults(&text);
        if defaults.is_empty() {
            crate::theme::empty_note(
                ui,
                "sliders",
                "No defaults yet",
                "Pick a preset above, or use Set as default for this type in the file import settings.",
            );
        }
        for (importer, entries) in &defaults {
            theme::section(ui, &format!("{} importer", importer));
            let mut edited: Vec<(String, String)> = entries.clone();
            let mut changed: bool = false;
            theme::grid(("import_defaults", importer)).show(ui, |ui| {
                let mut remove: Option<usize> = None;
                for (index, (key, value)) in edited.iter_mut().enumerate() {
                    theme::cell_label(ui, key.as_str());
                    let response = ui.add(crate::theme::kit::TextEdit::singleline(value).desired_width(160.0));
                    if response.lost_focus() {
                        changed = true;
                    }
                    if theme::sbtn(ui, "Remove").clicked() {
                        remove = Some(index);
                    }
                    ui.end_row();
                }
                if let Some(index) = remove {
                    edited.remove(index);
                    changed = true;
                }
            });
            if theme::sbtn(ui, "Clear all for this importer").clicked() {
                edited.clear();
                changed = true;
            }
            if changed {
                updated = Some(write_importer_defaults(&text, importer, &edited));
            }
        }
        if let Some(new_text) = updated {
            if new_text != text {
                match crate::util::files::save_file(&path, new_text) {
                    Ok(_) => notify(Level::Success, "Import defaults saved"),
                    Err(error) => notify(Level::Error, error.to_string()),
                }
            }
        }
    }

    fn set_project_setting(&mut self, section: &str, key: &str, value: &str) {
        let Some(project) = self.project() else { return };
        if let Err(e) = crate::project::godot::edit_settings(&project, |text| ini_set(text, section, key, value)) {
            notify(Level::Error, format!("Could not save the setting: {e}"));
        }
    }

    fn save_import_default(&mut self, sidecar_text: &str, params: &[Param]) {
        let Some(project) = self.project() else { return };
        let saved = crate::project::godot::edit_settings(&project, |text| {
            set_import_default(text, sidecar_text, params).unwrap_or_else(|| text.to_string())
        });
        match saved {
            Ok(true) => notify(Level::Success, "Saved as the default for this type"),
            Ok(false) => notify(Level::Info, "Nothing new to save"),
            Err(e) => notify(Level::Error, format!("Could not save the default: {e}")),
        }
    }

    pub(crate) fn import_dropped(&mut self, file: &Path) -> bool {
        let Some(project) = self.project() else { return false };
        let folder = self.xf.x.lib_dir.clone();
        if copy_into_project(&[file.to_path_buf()], &if folder.is_empty() { project.join("assets") } else { project.join(&folder) })
            .is_empty()
        {
            return false;
        }
        notify(Level::Success, format!("Added to {}", if folder.is_empty() { "assets/".to_string() } else { format!("{folder}/") }));
        self.run(Act::Reimport);
        self.run(Act::RefreshFiles);
        true
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/assets/assets/tests.rs"]
mod tests;
