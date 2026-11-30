use super::*;
use eframe::egui::{Color32, Rect, TextureHandle, TextureOptions};
use std::cell::RefCell;
use std::collections::BTreeMap;

const ATLAS: &[u8] = include_bytes!("../../../assets/godot_icons/atlas.png");
const NAMES: &str = include_str!("../../../assets/godot_icons/names.txt");
const COLS: usize = 32;

struct Atlas { tex: TextureHandle, index: HashMap<&'static str, usize>, rows: usize }
thread_local! { static ATLAS_CELL: RefCell<Option<Atlas>> = const { RefCell::new(None) }; }

fn load(ctx: &egui::Context) -> Option<Atlas> {
    let img = image::load_from_memory(ATLAS).ok()?.to_rgba8(); let (w, h) = (img.width() as usize, img.height() as usize);
    let tex = ctx.load_texture("godot_icons", egui::ColorImage::from_rgba_unmultiplied([w, h], img.as_raw()), TextureOptions::LINEAR);
    let index = NAMES.lines().enumerate().map(|(i, n)| (n, i)).collect(); Some(Atlas { tex, index, rows: h / 32 })
}

pub(super) fn has(name: &str) -> bool { NAMES.lines().any(|n| n == name) }

pub(super) fn paint(ctx: &egui::Context, painter: &egui::Painter, rect: Rect, name: &str, tint: Color32) {
    ATLAS_CELL.with(|c| {
        let mut c = c.borrow_mut(); if c.is_none() { *c = load(ctx); } let Some(a) = c.as_ref() else { return };
        let Some(&i) = a.index.get(name).or_else(|| a.index.get("Object")) else { return };
        let (cx, cy) = (i % COLS, i / COLS); let uv = Rect::from_min_max(egui::pos2(cx as f32 / COLS as f32, cy as f32 / a.rows as f32), egui::pos2((cx + 1) as f32 / COLS as f32, (cy + 1) as f32 / a.rows as f32));
        painter.image(a.tex.id(), rect, uv, tint);
    });
}

pub(super) fn icon_button(ui: &mut egui::Ui, name: &str, on: bool, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(26.0, 24.0), egui::Sense::click());
    if on || resp.hovered() { ui.painter().rect_filled(rect, 4.0, if on { theme::EMBER_DIM } else { theme::INK2 }); }
    paint(ui.ctx(), ui.painter(), Rect::from_center_size(rect.center(), egui::vec2(16.0, 16.0)), name, if on { Color32::WHITE } else { Color32::from_gray(205) }); resp.on_hover_text(tip)
}


#[cfg(test)] pub(super) fn file_icon(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "tscn" | "scn" | "glb" | "gltf" | "fbx" | "obj" => "PackedScene", "gd" => "GDScript", "kn" => "GDScript", "tres" | "res" => "Object",
        "png" | "jpg" | "jpeg" | "webp" | "svg" | "bmp" | "tga" | "exr" | "hdr" => "ImageTexture", "gdshader" | "gdshaderinc" | "shader" => "Shader",
        "ogg" => "AudioStreamOggVorbis", "wav" => "AudioStreamWAV", "mp3" => "AudioStreamMP3", "ttf" | "otf" | "woff" | "woff2" => "Font",
        "json" | "txt" | "md" | "csv" | "cfg" | "ini" | "godot" | "import" | "kdlg" | "vdf" => "TextFile", "zip" => "File", _ => "File",
    }
}

pub(super) const FOLDER_PALETTE: &[(&str, [u8; 3])] = &[("red", [255, 69, 69]), ("orange", [255, 143, 69]), ("yellow", [255, 227, 69]), ("green", [128, 255, 69]), ("teal", [69, 255, 162]), ("blue", [69, 215, 255]), ("purple", [128, 69, 255]), ("pink", [255, 69, 150]), ("gray", [157, 157, 157])];
pub(super) const FOLDER_DEFAULT: Color32 = Color32::from_rgb(170, 195, 235);

pub(super) fn palette_color(name: &str) -> Option<Color32> { FOLDER_PALETTE.iter().find(|p| p.0 == name).map(|p| Color32::from_rgb(p.1[0], p.1[1], p.1[2])) }

fn folder_key(proj: &Path, dir: &Path) -> String {
    let relative: String = dir.strip_prefix(proj).unwrap_or(dir).to_string_lossy().replace('\\', "/");
    if relative.is_empty() { "res://".to_string() } else { format!("res://{relative}/") }
}

#[derive(Default)]
pub(super) struct FolderColors { proj: PathBuf, pub map: BTreeMap<String, String>, pub icons: BTreeMap<String, String> }

fn meta_path(proj: &Path) -> PathBuf { proj.join(".godot").join("editor").join("project_metadata.cfg") }

fn parse_section(text: &str, section: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new(); let mut inside = false; let head = format!("[{section}]");
    for l in text.lines() { let t = l.trim(); if t.starts_with('[') { inside = t == head; continue; } if inside { if let Some((k, v)) = t.split_once('=') { out.insert(k.trim().trim_matches('"').to_string(), v.trim().trim_matches('"').to_string()); } } }
    out
}

fn write_sections(text: &str, sections: &[(&str, &BTreeMap<String, String>)]) -> String {
    let mut rest = String::new(); let mut skip = false;
    for l in text.lines() { let t = l.trim(); if t.starts_with('[') { skip = sections.iter().any(|(name, _)| t == format!("[{name}]")); } if !skip { rest.push_str(l); rest.push('\n'); } }
    let mut out = rest.trim_end().to_string(); if !out.is_empty() { out.push_str("\n\n"); }
    for (name, map) in sections { if map.is_empty() { continue; } out.push_str(&format!("[{name}]\n\n")); for (k, v) in map.iter() { out.push_str(&format!("\"{k}\"=\"{v}\"\n")); } out.push('\n'); }
    out.trim_end().to_string() + "\n"
}

#[cfg(test)] pub(super) fn parse_folder_colors(text: &str) -> BTreeMap<String, String> { parse_section(text, "folder_colors") }

#[cfg(test)] pub(super) fn write_folder_colors(text: &str, map: &BTreeMap<String, String>) -> String { write_sections(text, &[("folder_colors", map)]) }

pub(super) const FOLDER_ICONS: &[(&str, &str)] = &[("Folder", "Plain folder"), ("PackedScene", "Scenes"), ("ImageTexture", "Pictures"), ("Sprite2D", "Sprites"), ("MeshInstance3D", "3D models"), ("AudioStreamPlayer", "Sounds"), ("GDScript", "Scripts"), ("Shader", "Shaders"), ("Font", "Fonts"), ("Control", "Interface"), ("Animation", "Animations"), ("TileMapLayer", "Maps and tiles"), ("CharacterBody2D", "Characters"), ("Camera3D", "Cameras"), ("Environment", "Worlds"), ("GPUParticles2D", "Effects"), ("Skeleton3D", "Rigs"), ("Theme", "Themes"), ("Heart", "Favourites"), ("Key", "Data and keys"), ("Tools", "Tools"), ("Lock", "Locked")];

pub(super) fn auto_icon(name: &str) -> &'static str {
    match name.to_ascii_lowercase().as_str() {
        "scenes" | "levels" | "rooms" | "stages" => "PackedScene", "maps" | "tilemaps" | "tiles" | "tilesets" => "TileMapLayer",
        "art" | "images" | "pictures" | "graphics" | "gfx" | "textures" | "backgrounds" | "cg" => "ImageTexture", "sprites" => "Sprite2D",
        "models" | "meshes" | "3d" | "props" => "MeshInstance3D", "audio" | "sounds" | "sound" | "sfx" | "music" | "voices" | "voice" => "AudioStreamPlayer",
        "scripts" | "src" | "code" | "source" => "GDScript", "shaders" | "materials" => "Shader", "fonts" | "font" => "Font", "ui" | "gui" | "menus" | "hud" | "interface" => "Control",
        "animations" | "anims" | "animation" | "clips" => "Animation", "characters" | "actors" | "cast" | "npcs" | "enemies" | "players" => "CharacterBody2D",
        "effects" | "fx" | "particles" | "vfx" => "GPUParticles2D", "themes" => "Theme", "cameras" => "Camera3D", "worlds" | "environments" | "skies" => "Environment", "rigs" | "skeletons" => "Skeleton3D", "data" | "config" | "saves" => "Key", "tools" | "utils" => "Tools",
        _ => "Folder",
    }
}

impl FolderColors {
    pub fn ensure(&mut self, proj: &Path) { if self.proj != proj { self.proj = proj.to_path_buf(); let text = std::fs::read_to_string(meta_path(proj)).unwrap_or_default(); self.map = parse_section(&text, "folder_colors"); self.icons = parse_section(&text, "kiln_folder_icons"); } }
    fn key_of(&self, dir: &Path) -> String { folder_key(&self.proj, dir) }
    pub fn icon_of(&self, dir: &Path) -> &'static str {
        if let Some(name) = self.icons.get(&self.key_of(dir)) { if let Some(known) = FOLDER_ICONS.iter().find(|i| i.0 == name) { return known.0; } }
        if dir == self.proj { return "Folder"; }
        auto_icon(&dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
    }
    pub fn has_icon_override(&self, dir: &Path) -> bool { self.icons.contains_key(&self.key_of(dir)) }
    pub fn has_color_override(&self, dir: &Path) -> bool { self.map.contains_key(&self.key_of(dir)) }
    pub fn set_icon(&mut self, dir: &Path, icon: Option<&str>) {
        let key = self.key_of(dir); match icon { Some(i) => { self.icons.insert(key, i.to_string()); } None => { self.icons.remove(&key); } } self.save();
    }
    fn save(&self) { let p = meta_path(&self.proj); if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); } let old = std::fs::read_to_string(&p).unwrap_or_default(); let _ = std::fs::write(&p, write_sections(&old, &[("folder_colors", &self.map), ("kiln_folder_icons", &self.icons)])); }
    pub fn color_of(&self, proj: &Path, dir: &Path) -> Color32 {
        if dir == proj { return self.map.get("res://").and_then(|n| palette_color(n)).unwrap_or(FOLDER_DEFAULT); }
        let mut cur = Some(dir); while let Some(d) = cur { if d == proj { break; } let key = folder_key(proj, d); if let Some(c) = self.map.get(&key).and_then(|n| palette_color(n)) { return c; } cur = d.parent(); } FOLDER_DEFAULT
    }
    pub fn moved(&mut self, from: &Path, to: &Path) {
        let (old, new): (String, String) = (self.key_of(from), self.key_of(to));
        let rekey = |map: &mut BTreeMap<String, String>| { let hits: Vec<String> = map.keys().filter(|k| k.starts_with(&old)).cloned().collect(); for key in hits { if let Some(value) = map.remove(&key) { map.insert(format!("{new}{}", &key[old.len()..]), value); } } };
        rekey(&mut self.map); rekey(&mut self.icons); self.save();
    }
    pub fn set(&mut self, dir: &Path, color: Option<&str>) {
        let key = self.key_of(dir);
        match color { Some(c) => { self.map.insert(key, c.to_string()); } None => { self.map.remove(&key); } }
        self.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn atlas_matches_names() { let img = image::load_from_memory(ATLAS).unwrap(); assert_eq!(img.width() as usize, COLS * 32); assert!(NAMES.lines().count() <= COLS * (img.height() as usize / 32)); for n in ["Node", "Node2D", "Node3D", "Control", "PackedScene", "GDScript", "Object", "File", "TextFile", "ImageTexture", "Folder", "GuiTreeArrowDown", "GuiTreeArrowRight", "GuiVisibilityVisible", "GuiVisibilityHidden", "Script"] { assert!(has(n), "{n}"); } }
    #[test] fn every_mapped_file_icon_exists() { for e in ["tscn", "gd", "kn", "tres", "png", "gdshader", "ogg", "wav", "mp3", "ttf", "json", "zip", "xyz"] { let n = file_icon(Path::new(&format!("a.{e}"))); assert!(has(n), "{n}"); } }
    #[test] fn folder_colors_keep_other_sections() {
        let t = "[editor_metadata]\n\nexecutable_path=\"x\"\n\n[folder_colors]\n\n\"res://art/\"=\"red\"\n"; let mut m = parse_folder_colors(t); assert_eq!(m["res://art/"], "red"); m.insert("res://art/sub/".into(), "blue".into());
        let w = write_folder_colors(t, &m); assert!(w.contains("[editor_metadata]") && w.contains("executable_path") && w.contains("\"res://art/sub/\"=\"blue\"")); assert_eq!(parse_folder_colors(&w).len(), 2);
    }
    #[test] fn the_project_root_has_its_own_colour_and_icon() {
        let mut f = FolderColors { proj: PathBuf::from("/p"), map: BTreeMap::new(), icons: BTreeMap::new() };
        f.map.insert("res://".into(), "green".into()); f.icons.insert("res://".into(), "Heart".into());
        assert_eq!(f.color_of(Path::new("/p"), Path::new("/p")), palette_color("green").unwrap());
        assert_eq!(f.color_of(Path::new("/p"), Path::new("/p/art")), FOLDER_DEFAULT);
        assert_eq!(f.icon_of(Path::new("/p")), "Heart");
    }
    #[test] fn subfolders_inherit_colour() { let mut f = FolderColors { proj: PathBuf::from("/p"), map: BTreeMap::new(), icons: BTreeMap::new() }; f.map.insert("res://art/".into(), "green".into()); assert_eq!(f.color_of(Path::new("/p"), Path::new("/p/art/chars")), palette_color("green").unwrap()); assert_eq!(f.color_of(Path::new("/p"), Path::new("/p/code")), FOLDER_DEFAULT); }
    #[test] fn icons_are_found_by_folder_name_and_can_be_overridden() {
        let mut f = FolderColors { proj: PathBuf::from("/p"), map: BTreeMap::new(), icons: BTreeMap::new() };
        assert_eq!(f.icon_of(Path::new("/p/scenes")), "PackedScene"); assert_eq!(f.icon_of(Path::new("/p/Audio")), "AudioStreamPlayer"); assert_eq!(f.icon_of(Path::new("/p/misc")), "Folder");
        f.icons.insert("res://scenes/".into(), "Heart".into()); assert_eq!(f.icon_of(Path::new("/p/scenes")), "Heart"); f.icons.insert("res://scenes/".into(), "nope".into()); assert_eq!(f.icon_of(Path::new("/p/scenes")), "PackedScene");
        for (name, _) in FOLDER_ICONS { assert!(has(name), "{name} is not in the icon atlas"); }
    }
    #[test] fn icons_and_colours_share_the_file_without_losing_other_sections() {
        let t = "[editor_metadata]\n\nexecutable_path=\"x\"\n"; let mut c = BTreeMap::new(); c.insert("res://art/".to_string(), "red".to_string()); let mut i = BTreeMap::new(); i.insert("res://art/".to_string(), "Heart".to_string());
        let w = write_sections(t, &[("folder_colors", &c), ("kiln_folder_icons", &i)]); assert!(w.contains("executable_path") && w.contains("[kiln_folder_icons]"));
        assert_eq!(parse_section(&w, "folder_colors")["res://art/"], "red"); assert_eq!(parse_section(&w, "kiln_folder_icons")["res://art/"], "Heart");
        let again = write_sections(&w, &[("folder_colors", &c), ("kiln_folder_icons", &BTreeMap::new())]); assert!(!again.contains("kiln_folder_icons") && again.contains("folder_colors"));
    }
}
