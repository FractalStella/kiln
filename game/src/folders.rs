//! Where each kind of file goes in a project when the user chose nothing else.

/// A kind of file, such as sprites.
pub struct Kind {
    pub key: &'static str,
    pub label: &'static str,
    pub folder: &'static str,
}

/// The kinds that every project has. Those in `assets/` are in the folder of the game.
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

/// Finds a kind by its key.
pub fn kind(key: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|kind| kind.key == key)
}
