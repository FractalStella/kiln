use super::refs::{ini_get, ini_set};
use super::*;
use eframe::egui::RichText;

pub enum Kind {
    Bool,
    Choice(&'static [&'static str]),
    Number(f64, f64),
}

pub struct Param {
    pub key: &'static str,
    pub label: &'static str,
    pub tip: &'static str,
    pub kind: Kind,
}

const IMAGE: &[Param] = &[
    Param { key: "compress/mode", label: "Compression", tip: "How the picture is stored in the game", kind: Kind::Choice(&["Lossless", "Lossy", "Compressed for the GPU", "Uncompressed for the GPU", "Basis Universal"]) },
    Param { key: "mipmaps/generate", label: "Mipmaps", tip: "Smaller copies so far-away pictures do not shimmer", kind: Kind::Bool },
    Param { key: "process/fix_alpha_border", label: "Fix edges", tip: "Removes the light halo around cut-out pictures", kind: Kind::Bool },
    Param { key: "process/premult_alpha", label: "Premultiply alpha", tip: "Blends transparent pictures more accurately", kind: Kind::Bool },
    Param { key: "process/size_limit", label: "Size limit", tip: "Shrinks anything bigger than this many pixels (0 keeps it)", kind: Kind::Number(0.0, 16384.0) },
];

const MODEL: &[Param] = &[
    Param { key: "nodes/root_scale", label: "Scale", tip: "Multiplies the whole model", kind: Kind::Number(0.001, 1000.0) },
    Param { key: "meshes/ensure_tangents", label: "Tangents", tip: "Needed for normal maps", kind: Kind::Bool },
    Param { key: "meshes/generate_lods", label: "Levels of detail", tip: "Simpler copies for when it is far away", kind: Kind::Bool },
    Param { key: "meshes/light_baking", label: "Light baking", tip: "How baked lighting treats it", kind: Kind::Choice(&["Disabled", "Static", "Static with lightmaps", "Dynamic"]) },
    Param { key: "animation/import", label: "Animations", tip: "Bring the animations in", kind: Kind::Bool },
];

const WAV: &[Param] = &[
    Param { key: "edit/loop_mode", label: "Loop", tip: "What happens when the sound ends", kind: Kind::Choice(&["Detect from the file", "Off", "Forward", "Ping-pong", "Backward"]) },
    Param { key: "force/mono", label: "Mono", tip: "Mix to one channel", kind: Kind::Bool },
];

const COMPRESSED_AUDIO: &[Param] = &[
    Param { key: "loop", label: "Loop", tip: "Start over when it ends", kind: Kind::Bool },
    Param { key: "loop_offset", label: "Loop from", tip: "Seconds into the sound to restart from", kind: Kind::Number(0.0, 3600.0) },
];

pub fn params_for(path: &Path) -> &'static [Param] {
    match path.extension().and_then(|extension| extension.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "bmp" | "tga" | "svg" => IMAGE,
        "glb" | "gltf" | "fbx" | "obj" | "dae" => MODEL,
        "wav" => WAV,
        "ogg" | "mp3" => COMPRESSED_AUDIO,
        _ => &[],
    }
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

impl Engine {
    pub(super) fn import_card(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let Some(path) = self.file_sel.clone() else {
            ui.label(RichText::new("Select a picture, model or sound to edit its import settings.").color(theme::BONE3).size(11.5));
            return;
        };
        let params: &'static [Param] = params_for(&path);
        let name: String = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        ui.label(RichText::new(&name).strong().color(theme::BONE));
        if params.is_empty() {
            ui.label(RichText::new("No import settings for this file type.").color(theme::BONE3).size(11.5));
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
            let current: String = read_value(&text, param.key).unwrap_or_default();
            ui.horizontal(|ui| {
                ui.add_sized([110.0, 18.0], egui::Label::new(RichText::new(param.label).color(theme::BONE2).size(12.0))).on_hover_text(param.tip);
                match &param.kind {
                    Kind::Bool => {
                        let mut on: bool = current == "true";
                        if ui.checkbox(&mut on, "").changed() {
                            updated = write_value(&updated, param.key, if on { "true" } else { "false" });
                        }
                    }
                    Kind::Choice(options) => {
                        let index: usize = current.parse().unwrap_or(0).min(options.len() - 1);
                        egui::ComboBox::from_id_salt(("import", param.key)).selected_text(options[index]).width(ui.available_width() - 6.0).show_ui(ui, |ui| {
                            for (choice, label) in options.iter().enumerate() {
                                if ui.selectable_label(choice == index, *label).clicked() {
                                    updated = write_value(&updated, param.key, &choice.to_string());
                                }
                            }
                        });
                    }
                    Kind::Number(low, high) => {
                        let mut value: f64 = current.parse().unwrap_or(0.0);
                        if ui.add(egui::DragValue::new(&mut value).range(*low..=*high).speed(0.05)).changed() {
                            updated = write_value(&updated, param.key, &format!("{value}"));
                        }
                    }
                }
            });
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
        assert_eq!(params_for(Path::new("a.PNG")).len(), 5);
        assert_eq!(params_for(Path::new("a.glb")).len(), 5);
        assert_eq!(params_for(Path::new("a.wav")).len(), 2);
        assert_eq!(params_for(Path::new("a.ogg")).len(), 2);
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
