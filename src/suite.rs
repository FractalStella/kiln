use std::path::Path;

pub struct Module { pub id: &'static str,  pub group: &'static str, pub title: &'static str,  pub tagline: &'static str, pub blurb: &'static str,  pub tabs: &'static [&'static str],  pub ext: &'static str }

pub const GROUPS: &[(&str, &str)] = &[("art", "ART"), ("3d", "3D"), ("levels", "LEVELS"), ("sound", "SOUND"), ("game", "GAME"), ("writing", "WRITING"), ("planning", "PLANNING"), ("kiln", "KILN")];
pub const MODULES: &[Module] = &[
    Module { id: "rig", group: "art", title: "Rig", tagline: "Rig and animate 2D", blurb: "Turn layered character art (PSD, CLIP) into a rigged, animated 2D character for your game", tabs: &["rig2d"], ext: "krig" },
    Module { id: "model", group: "3d", title: "Model", tagline: "Model, UV, rig, paint", blurb: "A 3D modeller: shape meshes in vertex, edge and face modes, lay out UVs, add bones, paint; export glTF", tabs: &["model"], ext: "kmodel" },
    Module { id: "animate", group: "3d", title: "Animate", tagline: "Animate 3D models", blurb: "Pose and keyframe what you model: walk cycles, attacks and cutscene motion", tabs: &["animate", "model"], ext: "kanim" },
    Module { id: "level", group: "levels", title: "Level", tagline: "Brush level editor", blurb: "Block out 3D levels with brushes and rooms, texture faces, add colliders, fog and lights, export to Godot or Unity", tabs: &["level", "world"], ext: "klevel" },
    Module { id: "paint", group: "art", title: "Paint", tagline: "Textures and sprites", blurb: "Paint and touch up textures, sprites and backgrounds", tabs: &["paint"], ext: "kpaint" },
    Module { id: "texture", group: "art", title: "Texture", tagline: "Tiling textures", blurb: "Generate seamless textures, patterns and shaders without painting them by hand", tabs: &["texmix", "generate", "patterns", "shaders", "nodes"], ext: "ktex" },
    Module { id: "story", group: "writing", title: "Story", tagline: "Branching dialogue", blurb: "Write branching conversations and choices, and export them for your game", tabs: &["dialogue"], ext: "kstory" },
    Module { id: "fonts", group: "art", title: "Fonts", tagline: "Draw your own font", blurb: "Make your own font: draw the letters here, or print a sheet, fill it in by hand and scan it", tabs: &["font"], ext: "kfont" },
    Module { id: "audio", group: "sound", title: "Audio", tagline: "Voice, music, mixing", blurb: "Edit sounds, record voice lines, keep a shelf of short sounds, compose music and mix tracks", tabs: &["studio", "wavedit", "foley", "music", "daw"], ext: "kaudio" },
    Module { id: "assets", group: "3d", title: "Assets", tagline: "Export everything", blurb: "Browse everything a project has produced and export it in one go", tabs: &["library"], ext: "kassets" },
    Module { id: "scribe", group: "writing", title: "Scribe", tagline: "Write documents", blurb: "Write documents such as design docs and scripts, with headings and page headers", tabs: &["scribe"], ext: "kscribe" },
    Module { id: "present", group: "writing", title: "Present", tagline: "Build slide decks", blurb: "Build a slide deck for a pitch or a devlog and present it full screen", tabs: &["present"], ext: "kslides" },
    Module { id: "cut", group: "sound", title: "Cut", tagline: "Trailers, cutscenes", blurb: "Edit video: cut clips into a trailer or cutscene and export an MP4. Needs ffmpeg", tabs: &["cut"], ext: "kcut" },
    Module { id: "pixel", group: "art", title: "Pixel", tagline: "Pixel art, sprites", blurb: "Draw pixel art and animate sprites frame by frame", tabs: &["pixel"], ext: "kpixel" },
    Module { id: "board", group: "planning", title: "Board", tagline: "Plan tasks", blurb: "Plan the work on several boards: task cards with types, priorities, sub-tasks and due dates, in columns, swimlanes, a list or a calendar", tabs: &["board"], ext: "kboard" },
    Module { id: "notes", group: "planning", title: "Notes", tagline: "Lore and design notes", blurb: "Keep linked notes: a private wiki for lore, characters and design decisions", tabs: &["notes"], ext: "knotes" },
    Module { id: "mind", group: "planning", title: "Mind", tagline: "Maps and flowcharts", blurb: "Map out ideas: mind maps, flowcharts and quest trees on an endless canvas", tabs: &["mind"], ext: "kmind" },
    Module { id: "particles", group: "art", title: "Particles", tagline: "Fire, smoke, magic FX", blurb: "Make 2D effects from layered emitters with a live preview; export to Godot, a sprite sheet or a GIF", tabs: &["particles"], ext: "kfx" },
    Module { id: "brushes", group: "art", title: "Brushes", tagline: "Brushes for 3 apps", blurb: "Make a brush and see it as Clip Studio Paint, Photoshop and Procreate draw it; export .sut, .abr, .brush and packs", tabs: &["brushes"], ext: "kbrushes" },
    Module { id: "customize", group: "kiln", title: "Settings", tagline: "Looks and storage", blurb: "Wallpapers and looks for every module, and what you imported with the space it takes", tabs: &["customize"], ext: "" },
    Module { id: "ref", group: "art", title: "Ref", tagline: "Reference board", blurb: "Pin reference pictures on an endless board, pick colours off them, keep it floating over your drawing app", tabs: &["ref"], ext: "kref" },
    Module { id: "tiles", group: "levels", title: "Tiles", tagline: "2D tile maps", blurb: "Paint 2D levels from tilesets in layers, mark solid tiles, export to Godot, PNG, JSON or CSV", tabs: &["tiles"], ext: "ktiles" },
    Module { id: "rooms", group: "3d", title: "Rooms", tagline: "Room backgrounds", blurb: "Furnish a room and render it as a visual novel background, by day, evening or night", tabs: &["rooms"], ext: "kroom" },
    Module { id: "pose", group: "3d", title: "Pose", tagline: "Posing stage", blurb: "Pose a mannequin with your own proportions among boxes and furniture, fly round it, and render shaded or line art references", tabs: &["pose"], ext: "kpose" },
    Module { id: "sfx", group: "sound", title: "Sound FX", tagline: "Make game sounds", blurb: "Make coins, lasers, explosions and jumps with one click, in the style of sfxr and bfxr, then shape them and export WAV files", tabs: &["soundfx"], ext: "ksfx" },
    Module { id: "photo", group: "art", title: "Photo", tagline: "Crop, resize, mark up", blurb: "Edit pictures: paste screenshots, crop, resize, draw arrows and text, hide private parts and adjust colours", tabs: &["photo"], ext: "kphoto" },
    Module { id: "vector", group: "art", title: "Vector", tagline: "SVG drawing", blurb: "Draw shapes and curves that stay sharp at any size: pen tool, points, align, group; opens and saves SVG", tabs: &["vector"], ext: "kvector" },
    Module { id: "team", group: "planning", title: "Team", tagline: "Who does what", blurb: "Keep your teammates in one list: the Board offers them as card owners, and commit history shows them by name", tabs: &["team"], ext: "" },
    Module { id: "playtest", group: "planning", title: "Playtest", tagline: "Bugs and feedback", blurb: "Log tester feedback and bugs with screenshots, and send them to the Board as cards", tabs: &["playtest"], ext: "kplay" },
    Module { id: "jams", group: "planning", title: "Jams", tagline: "Game jam tracker", blurb: "Track the game jams you are in: paste an itch.io link for the dates, theme and rules, see which deadline needs you first", tabs: &["jams"], ext: "" },
    Module { id: "projects", group: "planning", title: "Projects", tagline: "Projects and git", blurb: "Every project on your PC in one list: git status, commits, history and new projects from templates, with git built in", tabs: &["projects"], ext: "" },
    Module { id: "engine", group: "game", title: "Forge", tagline: "2D and 3D games", blurb: "A general-purpose game engine: build scenes on the Stage, write scripts, play and export for every platform", tabs: &["engine"], ext: "" },
    Module { id: "ui", group: "game", title: "UI", tagline: "Menus for Godot", blurb: "Design title, pause and options menus and HUDs, with working buttons, and export them as Godot Control scenes", tabs: &["uidesign"], ext: "kui" },
    Module { id: "scenes", group: "game", title: "Scenes", tagline: "Click-through scenes", blurb: "Assemble small games fast: a main menu and scenes where a Rig character plays clip after clip with next / back buttons, dialogue and sounds; export a ready Godot project", tabs: &["scenes"], ext: "kscenes" },
    Module { id: "database", group: "planning", title: "Database", tagline: "Tables and formulas", blurb: "Keep tables of data (items, stats, budgets) with formulas, sorting and CSV", tabs: &["database"], ext: "kdata" },
];
pub const ALL_TABS: &[&str] = &["customize", "rig2d", "model", "level", "world", "animate", "paint", "generate", "patterns", "shaders", "nodes", "dialogue", "studio", "music", "daw", "font", "scribe", "present", "database", "board", "notes", "mind", "pixel", "cut", "particles", "brushes", "ref", "tiles", "rooms", "pose", "foley", "playtest", "jams", "projects", "engine", "uidesign", "scenes", "library", "soundfx", "team", "photo", "texmix", "vector", "wavedit"];

pub fn built(id: &str) -> bool { let id = base_id(id); (compiled(id) && !crate::plugins::separate(id)) || crate::plugins::loaded(id) }
fn compiled(id: &str) -> bool {
    match id {
        "customize" => true, "rig" => cfg!(feature = "m-rig"), "engine" => cfg!(feature = "m-engine"), "model" | "level" => cfg!(feature = "m-build"), "particles" | "brushes" | "ref" | "tiles" | "rooms" | "pose" | "foley" | "playtest" | "jams" | "projects" | "ui" | "scenes" | "team" | "photo" | "vector" => true, "animate" => cfg!(feature = "m-animate"), "paint" => cfg!(feature = "m-paint"),
        "texture" => cfg!(feature = "m-texture"), "story" => cfg!(feature = "m-story"), "fonts" => cfg!(feature = "m-fonts"), "audio" | "sfx" => cfg!(feature = "m-audio"),
        "assets" => cfg!(feature = "m-assets"), "scribe" => cfg!(feature = "m-scribe"), "present" => cfg!(feature = "m-present"), "database" => cfg!(feature = "m-database"), "cut" => cfg!(feature = "m-cut"), "pixel" => cfg!(feature = "m-pixel"), "board" => cfg!(feature = "m-board"), "notes" => cfg!(feature = "m-notes"), "mind" => cfg!(feature = "m-mind"), _ => false,
    }
}
pub fn renamed(id: &str) -> &str { if id == "foley" { "audio" } else { id } }
pub fn module(id: &str) -> Option<&'static Module> { let id = renamed(id); MODULES.iter().find(|m| m.id == id).or_else(|| INSTANCES.lock().ok().and_then(|v| v.iter().find(|m| m.id == id).copied())) }
static INSTANCES: std::sync::Mutex<Vec<&'static Module>> = std::sync::Mutex::new(Vec::new());
pub fn register_instance(m: &'static Module) { if let Ok(mut v) = INSTANCES.lock() { if !v.iter().any(|x| x.id == m.id) { v.push(m); } } }
pub fn base_id(id: &str) -> &str { id.split(':').next().unwrap_or(id) }
pub fn is_instance(id: &str) -> bool { id.contains(':') }
pub fn multi(id: &str) -> bool { matches!(base_id(id), "rig" | "engine") }

static CURRENT: std::sync::Mutex<Option<&'static Module>> = std::sync::Mutex::new(None);
pub fn set_current(m: Option<&'static Module>) { if let Ok(mut c) = CURRENT.lock() { *c = m; } }
pub fn current() -> Option<&'static Module> { CURRENT.lock().ok().and_then(|c| *c) }
pub fn tab_ids() -> Vec<&'static str> { ALL_TABS.to_vec() }
pub fn ext() -> &'static str { current().map_or("kiln", |m| m.ext) }
pub fn module_for(p: &Path) -> Option<&'static Module> { let e = p.extension()?.to_str()?.to_ascii_lowercase(); let e = match e.as_str() { "kbuild" => "klevel".to_string(), "kfoley" => "kaudio".to_string(), _ => e }; MODULES.iter().find(|m| m.ext == e && built(m.id)) }
pub fn is_project(p: &Path) -> bool { module_for(p).is_some() || p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("kiln")) }
pub fn window_title() -> String { current().map_or("Kiln".to_string(), |m| format!("Kiln {}", m.title)) }
pub fn own_asset() -> String { if cfg!(windows) { "kiln-windows-x86_64.exe".into() } else { "kiln-linux-x86_64".into() } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn table_is_consistent() {
        let mut ids: Vec<&str> = MODULES.iter().map(|m| m.id).collect(); let n = ids.len(); ids.sort(); ids.dedup(); assert_eq!(ids.len(), n);
        let mut exts: Vec<&str> = MODULES.iter().map(|m| m.ext).filter(|e| !e.is_empty()).collect(); let en = exts.len(); exts.sort(); exts.dedup(); assert_eq!(exts.len(), en, "two modules share a file extension");
        for m in MODULES { assert!(GROUPS.iter().any(|g| g.0 == m.group), "{} has no shelf", m.id); assert!(m.tagline.len() <= 21, "{} tagline too long for its brick", m.id); assert!(!m.tabs.is_empty()); for t in m.tabs { assert!(ALL_TABS.contains(t), "{t}"); } }
        for t in ALL_TABS { assert!(MODULES.iter().any(|m| m.tabs.contains(t)), "{t} belongs to no module"); }
        assert_eq!(tab_ids().len(), ALL_TABS.len()); assert!(is_project(Path::new("a.KILN"))); assert!(is_project(Path::new("x.kfont"))); assert!(!is_project(Path::new("a.png")));
        assert_eq!(module_for(Path::new("a.KRIG")).map(|m| m.id), Some("rig"));
    }
}
