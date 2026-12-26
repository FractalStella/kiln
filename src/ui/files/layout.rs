use crate::workspace;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

pub struct Kind {
    pub key: &'static str,
    pub label: &'static str,
    pub folder: &'static str,
}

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

pub fn kind(key: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.key == key)
}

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
        "texture" => &["textures", "materials"],
        "model" => &["textures", "sprites"],
        "rooms" | "pose" => &["backgrounds", "sprites"],
        "particles" => &["effects", "sprites"],
        "tiles" => &["tilesets", "levels", "backgrounds"],
        "rig" | "animate" => &["animations", "sprites"],
        "level" => &["textures", "levels"],
        "vector" => &["ui", "sprites", "textures", "backgrounds"],
        "mind" | "present" | "board" | "notes" | "scribe" | "database" | "jams" | "playtest" | "story" => &["docs"],
        "brushes" | "fonts" => &["source_art", "textures"],
        _ => &["sprites", "textures", "backgrounds", "ui"],
    }
}

fn sounds(module: &str, title: &str) -> &'static [&'static str] {
    if title.contains("clip") || title.contains("voice") {
        return &["voice", "sfx", "music"];
    }
    match module {
        "sfx" => &["sfx", "music"],
        "cut" => &["music", "sfx", "voice"],
        _ => &["sfx", "music", "voice"],
    }
}

// A new export or file type must be added here (with a test), or it opens on the documents or project folder.
pub fn candidates(module: &str, extension: &str, title: &str, folder_only: bool) -> Vec<&'static str> {
    let title = title.to_lowercase();
    if let Some(owner) = crate::suite::MODULES.iter().find(|m| !m.ext.is_empty() && m.ext == extension) {
        return vec![source_of(owner.id)];
    }
    let list: &[&'static str] = if folder_only {
        match module {
            "particles" => &["effects"],
            "tiles" => &["levels", "tilesets"],
            "present" | "notes" | "mind" | "scribe" | "database" | "board" => &["docs"],
            "texture" => &["materials", "textures"],
            "sfx" => &["sfx"],
            "audio" => sounds(module, &title),
            "level" => &["levels", "meshes"],
            "model" => &["meshes", "levels"],
            "rig" | "animate" => &["animations", "meshes"],
            "story" => &["dialogue"],
            "fonts" => &["source_art", "fonts"],
            _ => &[],
        }
    } else {
        match extension {
            "png" | "jpg" | "jpeg" | "webp" | "bmp" | "tga" => pictures(module),
            "svg" => {
                if matches!(module, "mind" | "board" | "notes") {
                    &["docs"]
                } else {
                    &["ui", "sprites"]
                }
            }
            "gif" | "apng" => {
                if module == "particles" {
                    &["effects", "animations"]
                } else {
                    &["animations", "sprites"]
                }
            }
            "glb" | "gltf" | "vrm" | "obj" | "fbx" => match module {
                "level" => &["levels", "meshes"],
                "animate" | "rig" | "pose" => &["animations", "meshes"],
                _ => &["meshes", "animations", "levels"],
            },
            "wav" | "ogg" | "mp3" | "flac" => sounds(module, &title),
            "mid" | "midi" => &["music"],
            "mp4" | "webm" | "mov" | "ogv" => &["video"],
            "ttf" | "otf" => &["fonts"],
            "gdshader" | "shader" | "gdshaderinc" => &["materials"],
            "tres" | "tscn" => match module {
                "particles" => &["effects"],
                "tiles" => &["levels", "tilesets"],
                "level" => &["levels"],
                "story" => &["dialogue"],
                _ => &["materials", "levels"],
            },
            "ink" | "inkjson" | "kdlg" => &["dialogue"],
            "psd" | "clip" | "hex" | "sut" | "abr" | "brush" | "brushset" | "kbrush" => &["source_art"],
            "kchar" => &["source_models"],
            "json" => match module {
                "story" => &["dialogue"],
                "tiles" => &["levels"],
                "audio" | "sfx" => &["source_audio"],
                _ => &["docs"],
            },
            "md" | "txt" | "csv" | "docx" | "html" | "pdf" | "pptx" | "ics" => &["docs"],
            "zip" => match module {
                "rig" | "animate" => &["animations"],
                "story" => &["dialogue"],
                "audio" | "sfx" => &["music", "sfx"],
                "brushes" => &["source_art"],
                _ => &[],
            },
            _ => &[],
        }
    };
    list.to_vec()
}

fn as_already_there(base: &Path, relative: &str) -> PathBuf {
    let mut out = base.to_path_buf();
    for part in relative.split('/').filter(|p| !p.is_empty()) {
        let alike: Vec<std::ffi::OsString> = std::fs::read_dir(&out)
            .ok()
            .map(|found| {
                found
                    .flatten()
                    .filter(|e| e.path().is_dir() && e.file_name().to_string_lossy().eq_ignore_ascii_case(part))
                    .map(|e| e.file_name())
                    .collect()
            })
            .unwrap_or_default();
        match alike.iter().find(|name| name.to_str() == Some(part)).or_else(|| alike.first()) {
            Some(name) => out.push(name),
            None => out.push(part),
        }
    }
    out
}

pub fn asset_base(project: &Path) -> PathBuf {
    let games = workspace::games_in(project);
    if games.len() == 1 { games[0].clone() } else { project.to_path_buf() }
}

fn about(project: &Path) -> workspace::About {
    std::fs::read(project.join(workspace::MARK)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn overrides(project: &Path) -> BTreeMap<String, String> {
    about(project).folders
}

pub fn own_kinds(project: &Path) -> Vec<(String, String)> {
    about(project)
        .own_kinds
        .into_iter()
        .map(|(name, folder)| (name.trim().to_string(), folder.trim().trim_matches('/').to_string()))
        .filter(|(name, folder)| !name.is_empty() && !folder.is_empty() && super::place::inside(project, folder).is_ok())
        .collect()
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
    (matches!(first.as_str(), "source" | "docs") && project.join(crate::project::godot::GAME_FILE).is_file() && !top.exists())
        .then_some(top)
}

/// Whether what is saved in `folder` becomes part of one of the project's `games`: inside it, and not where Godot does
/// not look.
pub fn in_a_game(project: &Path, games: &[PathBuf], folder: &Path) -> bool {
    let seen = |game: &PathBuf| {
        let Ok(inside) = folder.strip_prefix(game) else { return false };
        let mut at = game.clone();
        inside.components().all(|part| {
            at.push(part);
            !part.as_os_str().to_string_lossy().starts_with('.') && !at.join(".gdignore").exists()
        })
    };
    newly_made_outside_the_game(project, folder).is_none() && games.iter().any(seen)
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/files/layout/tests.rs"]
mod tests;
