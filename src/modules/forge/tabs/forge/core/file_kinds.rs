use super::*;
use eframe::egui::Color32;

const TEXT: [&str; 28] = [
    "md",
    "markdown",
    "txt",
    "json",
    "cfg",
    "ini",
    "toml",
    "yml",
    "yaml",
    "xml",
    "html",
    "css",
    "js",
    "ts",
    "py",
    "sh",
    "glsl",
    "hlsl",
    "tres",
    "godot",
    "log",
    "gitignore",
    "gitattributes",
    "editorconfig",
    "csproj",
    "sln",
    "props",
    "import",
];

fn ext(path: &Path) -> String {
    path.extension()
        .or_else(|| path.file_name().filter(|n| n.to_string_lossy().starts_with('.')))
        .map_or_else(String::new, |e| e.to_string_lossy().trim_start_matches('.').to_ascii_lowercase())
}

pub fn module_of(path: &Path) -> Option<&'static str> {
    let e = ext(path);
    match e.as_str() {
        "ink" => Some("story"),
        "csv" | "tsv" => Some("database"),
        _ => crate::suite::module_for(path).map(|m| m.id),
    }
}

pub fn is_text(path: &Path) -> bool {
    TEXT.contains(&ext(path).as_str())
}

pub fn tint(path: &Path) -> Color32 {
    if let Some(m) = module_of(path) {
        return crate::hearth::glaze(m);
    }
    match ext(path).as_str() {
        "tscn" | "scn" => Color32::from_rgb(236, 122, 62),
        "png" | "jpg" | "jpeg" | "webp" | "svg" | "bmp" | "tga" | "exr" | "hdr" => Color32::from_rgb(214, 96, 150),
        "glb" | "gltf" | "fbx" | "obj" | "dae" | "vrm" => Color32::from_rgb(92, 160, 232),
        "ogg" | "wav" | "mp3" => Color32::from_rgb(130, 196, 100),
        "gd" => Color32::from_rgb(72, 170, 180),
        "kn" => Color32::from_rgb(236, 186, 72),
        "cs" => Color32::from_rgb(168, 120, 220),
        "gdshader" | "gdshaderinc" | "shader" => Color32::from_rgb(220, 100, 190),
        "md" | "markdown" | "txt" => Color32::from_rgb(214, 204, 190),
        "tres" | "res" | "material" => Color32::from_rgb(120, 200, 170),
        "ttf" | "otf" => Color32::from_rgb(180, 160, 230),
        _ => Color32::from_rgb(150, 140, 132),
    }
}

pub fn head(ctx: &egui::Context, path: &Path, lines: usize) -> Option<String> {
    if !(is_text(path) || matches!(ext(path).as_str(), "gd" | "kn" | "cs" | "gdshader" | "gdshaderinc" | "ink" | "csv")) {
        return None;
    }
    let id = egui::Id::unique(("file_head", path));
    let now = ctx.input(|i| i.time);
    if let Some((at, text)) = ctx.data(|d| d.get_temp::<(f64, String)>(id))
        && now - at < 3.0
    {
        return Some(text);
    }
    let mut buffer = vec![0u8; 3000];
    let n = std::io::Read::read(&mut std::fs::File::open(path).ok()?, &mut buffer).ok()?;
    buffer.truncate(n);
    let text: String = String::from_utf8_lossy(&buffer)
        .lines()
        .take(lines)
        .map(|l| l.replace('\t', "  ").chars().take(80).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n");
    ctx.data_mut(|d| d.insert_temp(id, (now, text.clone())));
    Some(text)
}

pub fn hover_preview(ui: &mut egui::Ui, path: &Path) {
    if super::previews::hover(ui, path, tint(path)) {
        return;
    }
    if let Some(text) = head(ui.ctx(), path, 16).filter(|t| !t.trim().is_empty()) {
        egui::Frame::NONE.fill(theme::INK0).corner_radius(4.0).inner_margin(egui::Margin::same(6)).show(ui, |ui| {
            ui.add(egui::Label::new(egui::RichText::new(text).monospace().size(crate::theme::text::SMALL).color(theme::BONE2)).extend());
        });
    }
}

impl Engine {
    pub(super) fn files_pick(&mut self, path: &Path) {
        self.xf.x.files_cursor = Some(path.to_path_buf());
        self.xf.x.files_focus = true;
    }

    pub(super) fn files_keys(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) -> bool {
        if !self.xf.x.files_focus || ctx.memory(|m| m.focused().is_some()) || self.dlg.is_some() {
            return false;
        }
        let Some(path) = self.xf.x.files_cursor.clone().filter(|p| p.exists()) else { return false };
        use egui::{Key, Modifiers};
        let (rename, delete, open, leave, copy) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::F2),
                i.consume_key(Modifiers::NONE, Key::Delete) || i.consume_key(Modifiers::COMMAND, Key::Backspace),
                i.consume_key(Modifiers::NONE, Key::Enter),
                i.consume_key(Modifiers::NONE, Key::Escape),
                i.events.iter().any(|e| matches!(e, egui::Event::Copy)),
            )
        });
        if rename {
            acts.push(Act::Dlg(Dlg::RenameFile {
                path: path.clone(),
                name: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            }));
        }
        if delete {
            acts.push(Act::Dlg(Dlg::DeleteFile(path.clone())));
        }
        if copy {
            if let Some(root) = self.project() {
                ctx.copy_text(res_path(&root, &path));
                notify(Level::Info, "Copied the file's path");
            }
        }
        if open && path.is_file() {
            if path.extension().is_some_and(|e| e == "tscn" || e == "scn") {
                if let Some(root) = self.project() {
                    acts.push(Act::OpenScene(res_path(&root, &path)));
                }
            } else if Self::asset_has_editor(&path) && !is_text(&path) && module_of(&path).is_none() {
                acts.push(Act::EditAsset(path.clone()));
            } else {
                acts.push(Act::OpenFile(path.clone()));
            }
        }
        if leave {
            self.xf.x.files_focus = false;
            self.xf.x.lib.picked.clear();
            self.xf.x.lib.anchor = None;
        }
        rename || delete || open || leave || copy
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/file_kinds/tests.rs"]
mod tests;
