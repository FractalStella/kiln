use super::*;
use eframe::egui::{Color32, Rect, TextureHandle, TextureOptions};
use std::cell::RefCell;
use std::collections::BTreeMap;

const ATLAS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/godot_icons/atlas.png"));
const NAMES: &str = include_str!(concat!(env!("OUT_DIR"), "/godot_icons/names.txt"));
const COLS: usize = 32;

struct Atlas {
    tex: TextureHandle,
    index: HashMap<&'static str, usize>,
    rows: usize,
}
thread_local! { static ATLAS_CELL: RefCell<Option<Atlas>> = const { RefCell::new(None) }; }

fn load(ctx: &egui::Context) -> Option<Atlas> {
    let img = image::load_from_memory(ATLAS).ok()?.to_rgba8();
    let (w, h) = (img.width() as usize, img.height() as usize);
    let tex = crate::ui::texture::upload(ctx, "godot_icons", [w, h], img.as_raw(), TextureOptions::LINEAR);
    let index = NAMES.lines().enumerate().map(|(i, n)| (n, i)).collect();
    Some(Atlas { tex, index, rows: h / 32 })
}

pub(super) fn paint(ctx: &egui::Context, painter: &egui::Painter, rect: Rect, name: &str, tint: Color32) {
    ATLAS_CELL.with(|c| {
        let mut c = c.borrow_mut();
        if c.is_none() {
            *c = load(ctx);
        }
        let Some(a) = c.as_ref() else { return };
        let Some(&i) = a.index.get(name).or_else(|| a.index.get("Object")) else { return };
        let (cx, cy) = (i % COLS, i / COLS);
        let uv = Rect::from_min_max(
            egui::pos2(cx as f32 / COLS as f32, cy as f32 / a.rows as f32),
            egui::pos2((cx + 1) as f32 / COLS as f32, (cy + 1) as f32 / a.rows as f32),
        );
        painter.image(a.tex.id(), rect, uv, tint);
    });
}

#[cfg(test)]
pub(super) fn file_icon(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "tscn" | "scn" | "glb" | "gltf" | "fbx" | "obj" => "PackedScene",
        "gd" => "GDScript",
        "kn" => "GDScript",
        "tres" | "res" => "Object",
        "png" | "jpg" | "jpeg" | "webp" | "svg" | "bmp" | "tga" | "exr" | "hdr" => "ImageTexture",
        "gdshader" | "gdshaderinc" | "shader" => "Shader",
        "ogg" => "AudioStreamOggVorbis",
        "wav" => "AudioStreamWAV",
        "mp3" => "AudioStreamMP3",
        "ttf" | "otf" | "woff" | "woff2" => "Font",
        "json" | "txt" | "md" | "csv" | "cfg" | "ini" | "godot" | "import" | "kdlg" | "vdf" => "TextFile",
        "zip" => "File",
        _ => "File",
    }
}

pub(super) const FOLDER_PALETTE: &[(&str, [u8; 3])] = &[
    ("red", [255, 69, 69]),
    ("orange", [255, 143, 69]),
    ("yellow", [255, 227, 69]),
    ("green", [128, 255, 69]),
    ("teal", [69, 255, 162]),
    ("blue", [69, 215, 255]),
    ("purple", [128, 69, 255]),
    ("pink", [255, 69, 150]),
    ("gray", [157, 157, 157]),
];
/// The colour a folder gets by itself from what it holds: scenes orange, pictures pink, models blue, sounds green.
pub(super) fn icon_color(icon: &str) -> Option<Color32> {
    Some(match icon {
        "PackedScene" => Color32::from_rgb(236, 122, 62),
        "ImageTexture" | "Sprite2D" => Color32::from_rgb(222, 108, 156),
        "MeshInstance3D" | "Camera3D" => Color32::from_rgb(96, 166, 236),
        "AudioStreamPlayer" => Color32::from_rgb(132, 200, 104),
        "GDScript" => Color32::from_rgb(78, 176, 186),
        "Shader" | "Theme" => Color32::from_rgb(190, 124, 226),
        "Font" | "Key" => Color32::from_rgb(236, 192, 88),
        "Control" => Color32::from_rgb(110, 190, 230),
        "Animation" | "Skeleton3D" => Color32::from_rgb(150, 210, 96),
        "TileMapLayer" => Color32::from_rgb(190, 150, 100),
        "CharacterBody2D" => Color32::from_rgb(232, 108, 104),
        "GPUParticles2D" => Color32::from_rgb(244, 160, 80),
        "Environment" => Color32::from_rgb(120, 200, 190),
        "Tools" => Color32::from_rgb(160, 165, 178),
        _ => return None,
    })
}

pub(super) const FOLDER_DEFAULT: Color32 = Color32::from_rgb(170, 195, 235);

pub(super) fn palette_color(name: &str) -> Option<Color32> {
    FOLDER_PALETTE.iter().find(|p| p.0 == name).map(|p| Color32::from_rgb(p.1[0], p.1[1], p.1[2]))
}

fn folder_key(proj: &Path, dir: &Path) -> String {
    let relative: String = dir.strip_prefix(proj).unwrap_or(dir).to_string_lossy().replace('\\', "/");
    if relative.is_empty() { "res://".to_string() } else { format!("res://{relative}/") }
}

#[derive(Default)]
pub(super) struct FolderColors {
    proj: PathBuf,
    pub map: BTreeMap<String, String>,
    pub icons: BTreeMap<String, String>,
}

fn meta_path(proj: &Path) -> PathBuf {
    proj.join(".godot").join("editor").join("project_metadata.cfg")
}

fn parse_section(text: &str, section: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut inside = false;
    let head = format!("[{section}]");
    for l in text.lines() {
        let t = l.trim();
        if t.starts_with('[') {
            inside = t == head;
            continue;
        }
        if inside {
            if let Some((k, v)) = t.split_once('=') {
                out.insert(k.trim().trim_matches('"').to_string(), v.trim().trim_matches('"').to_string());
            }
        }
    }
    out
}

fn write_sections(text: &str, sections: &[(&str, &BTreeMap<String, String>)]) -> String {
    let mut rest = String::new();
    let mut skip = false;
    for l in text.lines() {
        let t = l.trim();
        if t.starts_with('[') {
            skip = sections.iter().any(|(name, _)| t == format!("[{name}]"));
        }
        if !skip {
            rest.push_str(l);
            rest.push('\n');
        }
    }
    let mut out = rest.trim_end().to_string();
    if !out.is_empty() {
        out.push_str("\n\n");
    }
    for (name, map) in sections {
        if map.is_empty() {
            continue;
        }
        out.push_str(&format!("[{name}]\n\n"));
        for (k, v) in map.iter() {
            out.push_str(&format!("\"{k}\"=\"{v}\"\n"));
        }
        out.push('\n');
    }
    out.trim_end().to_string() + "\n"
}

#[cfg(test)]
pub(super) fn parse_folder_colors(text: &str) -> BTreeMap<String, String> {
    parse_section(text, "folder_colors")
}

#[cfg(test)]
pub(super) fn write_folder_colors(text: &str, map: &BTreeMap<String, String>) -> String {
    write_sections(text, &[("folder_colors", map)])
}

pub(super) const FOLDER_ICONS: &[(&str, &str)] = &[
    ("Folder", "Plain folder"),
    ("PackedScene", "Scenes"),
    ("ImageTexture", "Pictures"),
    ("Sprite2D", "Sprites"),
    ("MeshInstance3D", "3D models"),
    ("AudioStreamPlayer", "Sounds"),
    ("GDScript", "Scripts"),
    ("Shader", "Shaders"),
    ("Font", "Fonts"),
    ("Control", "Interface"),
    ("Animation", "Animations"),
    ("TileMapLayer", "Maps and tiles"),
    ("CharacterBody2D", "Characters"),
    ("Camera3D", "Cameras"),
    ("Environment", "Worlds"),
    ("GPUParticles2D", "Effects"),
    ("Skeleton3D", "Rigs"),
    ("Theme", "Themes"),
    ("Heart", "Favourites"),
    ("Key", "Data and keys"),
    ("Tools", "Tools"),
    ("Lock", "Locked"),
];

pub(super) fn auto_icon(name: &str) -> &'static str {
    match name.to_ascii_lowercase().as_str() {
        "scenes" | "levels" | "rooms" | "stages" => "PackedScene",
        "maps" | "tilemaps" | "tiles" | "tilesets" => "TileMapLayer",
        "layers" | "sheets" | "atlases" | "art" | "images" | "pictures" | "graphics" | "gfx" | "textures" | "backgrounds" | "cg" => {
            "ImageTexture"
        }
        "sprites" => "Sprite2D",
        "models" | "meshes" | "3d" | "props" => "MeshInstance3D",
        "audio" | "sounds" | "sound" | "sfx" | "music" | "voices" | "voice" => "AudioStreamPlayer",
        "scripts" | "src" | "code" | "source" => "GDScript",
        "shaders" | "materials" => "Shader",
        "fonts" | "font" => "Font",
        "ui" | "gui" | "menus" | "hud" | "interface" => "Control",
        "animations" | "anims" | "animation" | "clips" | "animated" => "Animation",
        "characters" | "actors" | "cast" | "npcs" | "enemies" | "players" => "CharacterBody2D",
        "effects" | "fx" | "particles" | "vfx" => "GPUParticles2D",
        "themes" => "Theme",
        "cameras" => "Camera3D",
        "worlds" | "environments" | "skies" => "Environment",
        "rigs" | "skeletons" => "Skeleton3D",
        "data" | "config" | "saves" => "Key",
        "tools" | "utils" | "kiln_kit" | "kiln" | "kiln_samples" | "addons" | "plugins" | "builds" | "export" | "exports" | "templates" => {
            "Tools"
        }
        "dialogue" | "dialog" | "dialogues" | "story" | "stories" | "cutscenes" | "cinematics" | "videos" | "movies" => "PackedScene",
        "portraits" | "faces" | "avatars" => "CharacterBody2D",
        "poses" | "rig" | "bones" => "Skeleton3D",
        "palettes" | "brushes" | "patterns" | "icons" | "decals" | "stickers" | "paintings" => "ImageTexture",
        "songs" | "soundfx" | "ambience" | "ambient" | "tracks" => "AudioStreamPlayer",
        "locale" | "locales" | "i18n" | "translations" | "text" | "docs" | "notes" | "levels_data" => "Key",
        "lights" | "lighting" => "Environment",
        "weapons" | "items" | "inventory" | "pickups" => "CharacterBody2D",
        _ => "Folder",
    }
}

impl FolderColors {
    pub fn ensure(&mut self, proj: &Path) {
        if self.proj != proj {
            self.proj = proj.to_path_buf();
            let text = std::fs::read_to_string(meta_path(proj)).unwrap_or_default();
            self.map = parse_section(&text, "folder_colors");
            self.icons = parse_section(&text, "kiln_folder_icons");
        }
    }
    fn key_of(&self, dir: &Path) -> String {
        folder_key(&self.proj, dir)
    }
    pub fn icon_of(&self, dir: &Path) -> &'static str {
        if let Some(name) = self.icons.get(&self.key_of(dir)) {
            if let Some(known) = FOLDER_ICONS.iter().find(|i| i.0 == name) {
                return known.0;
            }
        }
        if dir == self.proj {
            return "Folder";
        }
        auto_icon(&dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
    }
    pub fn has_icon_override(&self, dir: &Path) -> bool {
        self.icons.contains_key(&self.key_of(dir))
    }
    pub fn has_color_override(&self, dir: &Path) -> bool {
        self.map.contains_key(&self.key_of(dir))
    }
    pub fn set_icon(&mut self, dir: &Path, icon: Option<&str>) {
        let key = self.key_of(dir);
        match icon {
            Some(i) => {
                self.icons.insert(key, i.to_string());
            }
            None => {
                self.icons.remove(&key);
            }
        }
        self.save();
    }
    fn save(&self) {
        let p = meta_path(&self.proj);
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let old = std::fs::read_to_string(&p).unwrap_or_default();
        let _ =
            crate::util::files::save_file(&p, write_sections(&old, &[("folder_colors", &self.map), ("kiln_folder_icons", &self.icons)]));
    }
    pub fn color_of(&self, proj: &Path, dir: &Path) -> Color32 {
        let picked: Color32 = self.picked_color(proj, dir);
        if picked != FOLDER_DEFAULT || dir == proj {
            return picked;
        }
        let mut cur = Some(dir);
        while let Some(d) = cur {
            if d == proj {
                break;
            }
            let icon: &str = auto_icon(&d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
            if let Some(c) = icon_color(icon) {
                return c;
            }
            cur = d.parent();
        }
        FOLDER_DEFAULT
    }
    fn picked_color(&self, proj: &Path, dir: &Path) -> Color32 {
        if dir == proj {
            return self.map.get("res://").and_then(|n| palette_color(n)).unwrap_or(FOLDER_DEFAULT);
        }
        let mut cur = Some(dir);
        while let Some(d) = cur {
            if d == proj {
                break;
            }
            let key = folder_key(proj, d);
            if let Some(c) = self.map.get(&key).and_then(|n| palette_color(n)) {
                return c;
            }
            cur = d.parent();
        }
        FOLDER_DEFAULT
    }
    pub fn moved(&mut self, from: &Path, to: &Path) {
        let (old, new): (String, String) = (self.key_of(from), self.key_of(to));
        let rekey = |map: &mut BTreeMap<String, String>| {
            let hits: Vec<String> = map.keys().filter(|k| k.starts_with(&old)).cloned().collect();
            for key in hits {
                if let Some(value) = map.remove(&key) {
                    map.insert(format!("{new}{}", &key[old.len()..]), value);
                }
            }
        };
        rekey(&mut self.map);
        rekey(&mut self.icons);
        self.save();
    }
    pub fn set(&mut self, dir: &Path, color: Option<&str>) {
        let key = self.key_of(dir);
        match color {
            Some(c) => {
                self.map.insert(key, c.to_string());
            }
            None => {
                self.map.remove(&key);
            }
        }
        self.save();
    }
}

#[cfg(test)]
pub(super) fn has(name: &str) -> bool {
    NAMES.lines().any(|n| n == name)
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/icons/tests.rs"]
mod tests;
