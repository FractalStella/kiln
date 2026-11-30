use crate::workspace;
use std::{collections::BTreeMap, path::{Path, PathBuf}};

pub struct Kind { pub key: &'static str, pub label: &'static str, pub folder: &'static str }

pub const KINDS: [Kind; 21] = [
    Kind { key: "sprites", label: "Sprites", folder: "assets/sprites" },
    Kind { key: "textures", label: "Textures", folder: "assets/textures" },
    Kind { key: "backgrounds", label: "Backgrounds", folder: "assets/backgrounds" },
    Kind { key: "ui", label: "UI", folder: "assets/ui" },
    Kind { key: "tilesets", label: "Tilesets", folder: "assets/tilesets" },
    Kind { key: "meshes", label: "Meshes", folder: "assets/meshes" },
    Kind { key: "animations", label: "Animations", folder: "assets/animations" },
    Kind { key: "materials", label: "Materials and shaders", folder: "assets/materials" },
    Kind { key: "effects", label: "Effects", folder: "assets/effects" },
    Kind { key: "fonts", label: "Fonts", folder: "assets/fonts" },
    Kind { key: "sfx", label: "Sound effects", folder: "assets/audio/sfx" },
    Kind { key: "music", label: "Music", folder: "assets/audio/music" },
    Kind { key: "voice", label: "Voice", folder: "assets/audio/voice" },
    Kind { key: "video", label: "Video", folder: "assets/video" },
    Kind { key: "dialogue", label: "Dialogue", folder: "assets/dialogue" },
    Kind { key: "levels", label: "Levels", folder: "assets/levels" },
    Kind { key: "source_art", label: "Art source files", folder: "source/art" },
    Kind { key: "source_models", label: "Model source files", folder: "source/models" },
    Kind { key: "source_audio", label: "Audio source files", folder: "source/audio" },
    Kind { key: "source_levels", label: "Level source files", folder: "source/levels" },
    Kind { key: "docs", label: "Documents", folder: "docs" },
];

pub fn kind(key: &str) -> Option<&'static Kind> { KINDS.iter().find(|k| k.key == key) }

fn source_of(module: &str) -> &'static str {
    match module {
        "story" | "scribe" | "present" | "database" | "board" | "notes" | "mind" | "playtest" | "assets" => "docs",
        "model" | "animate" | "rooms" | "pose" => "source_models",
        "audio" | "sfx" => "source_audio",
        "level" | "tiles" => "source_levels",
        _ => "source_art",
    }
}

fn pictures(module: &str) -> &'static [&'static str] {
    match module {
        "pixel" => &["sprites", "tilesets", "ui", "textures", "backgrounds"],
        "texture" => &["textures", "materials"],
        "model" => &["textures", "sprites"],
        "rooms" | "pose" => &["backgrounds", "sprites"],
        "particles" => &["effects", "sprites"],
        "tiles" => &["tilesets", "levels", "backgrounds"],
        "rig" | "animate" => &["animations", "sprites"],
        "level" => &["textures", "levels"],
        "ui" => &["ui", "sprites"],
        "vector" => &["ui", "sprites", "textures", "backgrounds"],
        "mind" | "present" | "board" | "notes" | "scribe" | "database" | "jams" | "playtest" | "story" => &["docs"],
        "brushes" | "fonts" => &["source_art", "textures"],
        _ => &["sprites", "textures", "backgrounds", "ui"],
    }
}

fn sounds(module: &str, title: &str) -> &'static [&'static str] {
    if title.contains("clip") || title.contains("voice") { return &["voice", "sfx", "music"]; }
    match module { "sfx" => &["sfx", "music"], "cut" => &["music", "sfx", "voice"], _ => &["sfx", "music", "voice"] }
}

pub fn candidates(module: &str, extension: &str, title: &str, folder_only: bool) -> Vec<&'static str> {
    let title = title.to_lowercase();
    if let Some(owner) = crate::suite::MODULES.iter().find(|m| !m.ext.is_empty() && m.ext == extension) { return vec![source_of(owner.id)]; }
    let list: &[&'static str] = if folder_only {
        match module {
            "pixel" => &["sprites", "tilesets", "animations"],
            "particles" => &["effects"],
            "tiles" => &["levels", "tilesets"],
            "present" | "notes" | "mind" | "scribe" | "database" | "board" => &["docs"],
            "texture" => &["materials", "textures"],
            "sfx" => &["sfx"],
            "audio" => sounds(module, &title),
            "level" => &["levels", "meshes"],
            "model" => &["meshes", "levels"],
            "rig" | "animate" => &["animations", "meshes"],
            "ui" => &["ui"],
            "story" => &["dialogue"],
            "fonts" => &["source_art", "fonts"],
            _ => &[],
        }
    } else {
        match extension {
            "png" | "jpg" | "jpeg" | "webp" | "bmp" | "tga" => pictures(module),
            "svg" => if matches!(module, "mind" | "board" | "notes") { &["docs"] } else { &["ui", "sprites"] },
            "gif" | "apng" => if module == "particles" { &["effects", "animations"] } else { &["animations", "sprites"] },
            "glb" | "gltf" | "vrm" | "obj" | "fbx" => match module { "level" => &["levels", "meshes"], "animate" | "rig" | "pose" => &["animations", "meshes"], _ => &["meshes", "animations", "levels"] },
            "wav" | "ogg" | "mp3" | "flac" => sounds(module, &title),
            "mid" | "midi" => &["music"],
            "mp4" | "webm" | "ogv" => &["video"],
            "ttf" | "otf" => &["fonts"],
            "gdshader" | "shader" | "gdshaderinc" => &["materials"],
            "tres" | "tscn" => match module { "particles" => &["effects"], "tiles" => &["levels", "tilesets"], "level" => &["levels"], "ui" => &["ui"], "story" => &["dialogue"], _ => &["materials", "levels"] },
            "ink" | "kdlg" => &["dialogue"],
            "psd" | "clip" | "hex" | "sut" | "abr" | "brush" | "brushset" | "kbrush" => &["source_art"],
            "kchar" => &["source_models"],
            "json" => match module { "story" => &["dialogue"], "tiles" => &["levels"], "audio" | "sfx" => &["source_audio"], _ => &["docs"] },
            "md" | "txt" | "csv" | "docx" | "html" | "pdf" | "pptx" | "ics" => &["docs"],
            "zip" => match module { "rig" | "animate" => &["animations"], "pixel" => &["sprites", "animations"], "story" => &["dialogue"], "audio" | "sfx" => &["music", "sfx"], "brushes" => &["source_art"], _ => &[] },
            _ => &[],
        }
    };
    list.to_vec()
}

fn as_already_there(base: &Path, relative: &str) -> PathBuf {
    let mut out = base.to_path_buf();
    for part in relative.split('/').filter(|p| !p.is_empty()) {
        let alike: Vec<std::ffi::OsString> = std::fs::read_dir(&out).ok().map(|found| found.flatten().filter(|e| e.path().is_dir() && e.file_name().to_string_lossy().eq_ignore_ascii_case(part)).map(|e| e.file_name()).collect()).unwrap_or_default();
        match alike.iter().find(|name| name.to_str() == Some(part)).or_else(|| alike.first()) { Some(name) => out.push(name), None => out.push(part) }
    }
    out
}

pub fn asset_base(project: &Path) -> PathBuf {
    let games = workspace::games_in(project);
    if games.len() == 1 { games[0].clone() } else { project.to_path_buf() }
}

pub fn overrides(project: &Path) -> BTreeMap<String, String> {
    std::fs::read(project.join(workspace::MARK)).ok().and_then(|b| serde_json::from_slice::<workspace::About>(&b).ok()).map(|a| a.folders).unwrap_or_default()
}

pub fn default_folder(project: &Path, key: &str) -> String {
    let Some(k) = kind(key) else { return String::new() };
    let base = if k.folder.starts_with("assets") { asset_base(project) } else { project.to_path_buf() };
    super::place::relative(project, &as_already_there(&base, k.folder)).unwrap_or_else(|| k.folder.to_string())
}

pub fn folder(project: &Path, key: &str, own: &BTreeMap<String, String>) -> String {
    match own.get(key).map(|v| v.trim().trim_matches('/')).filter(|v| !v.is_empty()) {
        Some(chosen) if super::place::inside(project, chosen).is_ok() => chosen.to_string(),
        _ => default_folder(project, key),
    }
}

pub fn newly_made_outside_the_game(project: &Path, folder: &Path) -> Option<PathBuf> {
    let first = folder.strip_prefix(project).ok()?.components().next()?.as_os_str().to_string_lossy().into_owned();
    let top = project.join(&first);
    (matches!(first.as_str(), "source" | "docs") && project.join("project.godot").is_file() && !top.exists()).then_some(top)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn temp(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("kiln-layout-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }

    #[test] fn what_a_file_is_decides_its_folder_whatever_made_it() {
        for module in ["paint", "pixel", "photo", "vector"] { let list = candidates(module, "png", "Export", false); assert!(list.contains(&"sprites") && list.contains(&"ui"), "{module}: {list:?}"); }
        assert_eq!(candidates("sfx", "wav", "Export the sound", false)[0], "sfx"); assert_eq!(candidates("audio", "wav", "Export clips to this folder", false)[0], "voice");
        assert_eq!(candidates("model", "glb", "", false)[0], "meshes"); assert_eq!(candidates("fonts", "ttf", "", false), ["fonts"]); assert_eq!(candidates("cut", "mp4", "", false), ["video"]);
        assert_eq!(candidates("texture", "gdshader", "", false), ["materials"]); assert_eq!(candidates("scribe", "docx", "", false), ["docs"]); assert_eq!(candidates("story", "ink", "", false), ["dialogue"]);
        assert_eq!(candidates("particles", "", "Folder in your Godot project for the effect", true), ["effects"]);
        for module in crate::suite::MODULES.iter().filter(|m| !m.ext.is_empty()) { let list = candidates("paint", module.ext, "", false); assert_eq!(list.len(), 1); assert!(list[0] == "docs" || list[0].starts_with("source_"), "{} saves its own file to {}", module.id, list[0]); }
        for module in crate::suite::MODULES { for ext in ["png", "wav", "glb", "json", "zip", "", "tres", "svg", "gif"] { for key in candidates(module.id, ext, "", ext.is_empty()) { assert!(kind(key).is_some(), "{key}"); } } }
        let mut keys: Vec<&str> = KINDS.iter().map(|k| k.key).collect(); keys.sort(); keys.dedup(); assert_eq!(keys.len(), KINDS.len());
    }
    #[test] fn the_projects_own_folders_win() {
        let project = temp("own");
        assert_eq!(default_folder(&project, "sfx"), "assets/audio/sfx"); assert_eq!(default_folder(&project, "docs"), "docs");
        std::fs::create_dir_all(project.join("Assets/Sprites")).unwrap();
        assert_eq!(default_folder(&project, "sprites"), "Assets/Sprites", "folders that exist keep their spelling");
        let about = workspace::About { name: "P".into(), folders: [("sprites".to_string(), "art/characters/".to_string()), ("meshes".to_string(), "../outside".to_string())].into(), ..Default::default() };
        std::fs::write(project.join(workspace::MARK), serde_json::to_vec(&about).unwrap()).unwrap();
        let own = overrides(&project);
        assert_eq!(folder(&project, "sprites", &own), "art/characters"); assert_eq!(folder(&project, "meshes", &own), "Assets/meshes", "a folder outside the project is ignored");
        assert!(!String::from_utf8(serde_json::to_vec(&workspace::About::default()).unwrap()).unwrap().contains("folders"));
        let _ = std::fs::remove_dir_all(project);
    }
    #[test] fn in_a_game_project_assets_go_inside_and_sources_are_hidden_from_it() {
        let project = temp("game"); std::fs::create_dir_all(project.join("Game")).unwrap(); std::fs::write(project.join("Game/project.godot"), "config_version=5\n").unwrap();
        assert_eq!(default_folder(&project, "sprites"), "Game/assets/sprites"); assert_eq!(default_folder(&project, "source_art"), "source/art");
        assert_eq!(newly_made_outside_the_game(&project, &project.join("source/art")), None, "the game is in its own folder, so nothing to hide");
        std::fs::write(project.join("project.godot"), "config_version=5\n").unwrap();
        assert_eq!(newly_made_outside_the_game(&project, &project.join("source/art")), Some(project.join("source")));
        std::fs::create_dir_all(project.join("docs")).unwrap();
        assert_eq!(newly_made_outside_the_game(&project, &project.join("docs/x")), None, "a folder that was already there is left alone");
        assert_eq!(newly_made_outside_the_game(&project, &project.join("assets/ui")), None);
        let _ = std::fs::remove_dir_all(project);
    }
}
