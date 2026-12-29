// Which folders suit what a module saves. Each module takes its own lines along and gives them to `SaveInto::kinds`
// (`crates/saving/src/save_into.rs`). The rest of this file is in `crates/game/src/folders.rs`.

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
