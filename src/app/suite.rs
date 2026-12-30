use crate::{formats, imgfmt};
use std::path::Path;

pub struct Module {
    pub id: &'static str,
    pub group: &'static str,
    pub title: &'static str,
    pub tagline: &'static str,
    pub blurb: &'static str,
    pub tabs: &'static [&'static str],
    pub ext: &'static str,
    /// Other file types the module opens (dropped, or opened with Kiln), by kind
    /// lists from `crate::formats`. Its tab's `open` still has the final say.
    pub opens: &'static [&'static [&'static str]],
    /// Godot add-ons (folders under the game's `addons/`) that what this module
    /// exports into a game relies on. After an export, what is left there of one
    /// that was an editor plugin goes (`godot::retire_plugin`).
    pub kit: &'static [&'static str],
    // True once the module has been through the architecture rework (docs/modules/<Name>.md rewritten, code reviewed).
    pub reworked: bool,
}

// A group of modules on the Home wall. Every module names its group and takes the group's colour,
// so related tools look related. The order here is the wall's default order.
pub struct Group {
    pub id: &'static str,
    pub name: &'static str,
    pub colour: eframe::egui::Color32,
}

pub const GROUPS: &[Group] = &[
    Group { id: "art", name: "Art", colour: crate::theme::Thing::Picture.colour() },
    Group { id: "planning", name: "Planning", colour: crate::theme::GROUP_3 },
    Group { id: "3d", name: "3D", colour: crate::theme::Thing::Model.colour() },
    Group { id: "levels", name: "Levels", colour: crate::theme::Thing::Zone.colour() },
    Group { id: "game", name: "Game", colour: crate::theme::GROUP_1 },
    Group { id: "sound", name: "Sound", colour: crate::theme::Thing::Sound.colour() },
    Group { id: "writing", name: "Writing", colour: crate::theme::GROUP_5 },
    Group { id: "kiln", name: "Kiln", colour: crate::theme::GROUP_2 },
];

pub fn group(id: &str) -> Option<&'static Group> {
    GROUPS.iter().find(|g| g.id == id)
}

// A module's colour is its group's colour.
pub fn colour_of(module_id: &str) -> Option<eframe::egui::Color32> {
    module(module_id).and_then(|m| group(m.group)).map(|g| g.colour)
}
pub const MODULES: &[Module] = &[
    Module {
        id: "rig",
        group: "art",
        title: "Rig",
        tagline: "Rig and animate 2D",
        blurb: "Turn layered character art (PSD, CLIP) into a rigged, animated 2D character for your game",
        tabs: &["rig2d"],
        ext: "krig",
        opens: &[formats::LAYERED, formats::MESHES],
        kit: &[],
        reworked: false,
    },
    Module {
        id: "model",
        group: "3d",
        title: "Model",
        tagline: "Model, rig, animate",
        blurb: "A 3D modeller: shape meshes, lay out UVs, add bones, paint and animate walk cycles, attacks and cutscenes; export glTF",
        tabs: &["model"],
        ext: "kmodel",
        opens: &[formats::MESHES, formats::MORE_MESHES],
        kit: &[],
        reworked: false,
    },
    Module {
        id: "modelling",
        group: "3d",
        title: "Model (new)",
        tagline: "Model, rig and animate",
        blurb: "Shape 3D models for games: objects, meshes and their tools, with Blender's keys",
        tabs: &["modelling"],
        ext: "kmodelling",
        opens: &[],
        kit: &[],
        reworked: false,
    },
    Module {
        id: "level",
        group: "levels",
        title: "Level",
        tagline: "Brush level editor",
        blurb: "Block out 3D levels with brushes and rooms, texture faces, add colliders, fog and lights, export to Godot",
        tabs: &["level"],
        ext: "klevel",
        opens: &[],
        kit: &["kiln_entities"],
        reworked: false,
    },
    Module {
        id: "paint",
        group: "art",
        title: "Paint",
        tagline: "Textures and sprites",
        blurb: "Paint and touch up textures, sprites and backgrounds",
        tabs: &["paint"],
        ext: "kpaint",
        opens: &[&imgfmt::EXTS, formats::LAYERED],
        kit: &[],
        reworked: false,
    },
    Module {
        id: "texture",
        group: "art",
        title: "Texture",
        tagline: "Tiling textures",
        blurb: "Generate seamless textures, patterns and shaders without painting them by hand",
        tabs: &["texmix", "generate", "patterns", "shaders", "nodes"],
        ext: "ktex",
        opens: &[],
        kit: &[],
        reworked: false,
    },
    Module {
        id: "story",
        group: "writing",
        title: "Story",
        tagline: "Branching dialogue",
        blurb: "Write branching conversations and choices, and export them for your game",
        tabs: &["dialogue"],
        ext: "kstory",
        opens: &[&["ink"]],
        kit: &["kiln_dialogue", "kiln_narration", "kiln_base"],
        reworked: false,
    },
    Module {
        id: "fonts",
        group: "art",
        title: "Fonts",
        tagline: "Draw your own font",
        blurb: "Make your own font: draw the letters here, or print a sheet, fill it in by hand and scan it",
        tabs: &["font"],
        ext: "kfont",
        opens: &[],
        kit: &[],
        reworked: false,
    },
    Module {
        id: "audio",
        group: "sound",
        title: "Audio",
        tagline: "Voice, music, mixing",
        blurb: "Edit sounds, record voice lines, keep a shelf of short sounds, make game sound effects, compose music and mix tracks",
        tabs: &["studio", "wavedit", "foley", "music", "daw", "soundfx"],
        ext: "kaudio",
        opens: &[formats::AUDIO],
        kit: &[],
        reworked: false,
    },
    Module {
        id: "assets",
        group: "3d",
        title: "Assets",
        tagline: "Export everything",
        blurb: "Browse everything a project has produced and export it in one go",
        tabs: &["library"],
        ext: "kassets",
        opens: &[],
        kit: &[],
        reworked: false,
    },
    Module {
        id: "scribe",
        group: "writing",
        title: "Scribe",
        tagline: "Write documents",
        blurb: "Write documents such as design docs and scripts, with headings and page headers",
        tabs: &["scribe"],
        ext: "kscribe",
        opens: &[formats::TEXT],
        kit: &[],
        reworked: false,
    },
    Module {
        id: "present",
        group: "writing",
        title: "Present",
        tagline: "Build slide decks",
        blurb: "Build a slide deck for a pitch or a devlog and present it full screen",
        tabs: &["present"],
        ext: "kslides",
        opens: &[],
        kit: &[],
        reworked: false,
    },
    Module {
        id: "cut",
        group: "sound",
        title: "Cut",
        tagline: "Trailers, cutscenes",
        blurb: "Edit video: cut clips into a trailer or cutscene and export an MP4. Needs ffmpeg",
        tabs: &["cut"],
        ext: "kcut",
        opens: &[&imgfmt::EXTS, formats::AUDIO, formats::VIDEO],
        kit: &[],
        reworked: false,
    },
    Module {
        id: "board",
        group: "planning",
        title: "Board",
        tagline: "Plan tasks",
        blurb: "Plan the work on several boards: task cards with types, priorities, sub-tasks and due dates, in columns, swimlanes, a list or a calendar",
        tabs: &["board"],
        ext: "kboard",
        opens: &[],
        kit: &[],
        reworked: false,
    },
    Module {
        id: "notes",
        group: "planning",
        title: "Notes",
        tagline: "Lore and design notes",
        blurb: "Keep linked notes: a private wiki for lore, characters and design decisions",
        tabs: &["notes"],
        ext: "knotes",
        opens: &[&imgfmt::EXTS, formats::TEXT],
        kit: &[],
        reworked: false,
    },
    Module {
        id: "mind",
        group: "planning",
        title: "Mind",
        tagline: "Maps and flowcharts",
        blurb: "Map out ideas: mind maps, flowcharts and quest trees on an endless canvas",
        tabs: &["mind"],
        ext: "kmind",
        opens: &[&imgfmt::EXTS, formats::TEXT],
        kit: &[],
        reworked: false,
    },
    Module {
        id: "particles",
        group: "art",
        title: "Particles",
        tagline: "Fire, smoke, magic FX",
        blurb: "Make 2D effects from layered emitters with a live preview; export to Godot, a sprite sheet or a GIF",
        tabs: &["particles"],
        ext: "kfx",
        opens: &[],
        kit: &[],
        reworked: false,
    },
    Module {
        id: "brushes",
        group: "art",
        title: "Brushes",
        tagline: "Make your own brushes",
        blurb: "Make a brush, try it on paper, and use it in Paint",
        tabs: &["brushes"],
        ext: "kbrushes",
        opens: &[],
        kit: &[],
        reworked: false,
    },
    Module {
        id: "customize",
        group: "kiln",
        title: "Settings",
        tagline: "Look, keys, storage",
        blurb: "How Kiln looks, sounds and behaves, its keys, updates and licences, and what you imported with the space it takes",
        tabs: &["customize"],
        ext: "",
        opens: &[],
        kit: &[],
        reworked: false,
    },
    Module {
        id: "ref",
        group: "art",
        title: "Ref",
        tagline: "Reference board",
        blurb: "Pin reference pictures on an endless board, pick colours off them, keep it floating over your drawing app",
        tabs: &["ref"],
        ext: "kref",
        opens: &[&imgfmt::EXTS],
        kit: &[],
        reworked: false,
    },
    Module {
        id: "tiles",
        group: "levels",
        title: "Tiles",
        tagline: "2D tile maps",
        blurb: "Paint 2D levels from tilesets in layers, mark solid tiles, export to Godot, PNG, JSON or CSV",
        tabs: &["tiles"],
        ext: "ktiles",
        opens: &[],
        kit: &[],
        reworked: false,
    },
    Module {
        id: "vector",
        group: "art",
        title: "Vector",
        tagline: "SVG drawing",
        blurb: "Draw shapes and curves that stay sharp at any size: pen tool, points, align, group; opens and saves SVG",
        tabs: &["vector"],
        ext: "kvector",
        opens: &[],
        kit: &[],
        reworked: false,
    },
    Module {
        id: "team",
        group: "planning",
        title: "Team",
        tagline: "Who does what",
        blurb: "Keep your teammates in one list: Board offers them as card owners, and commit history shows them by name",
        tabs: &["team"],
        ext: "",
        opens: &[],
        kit: &[],
        reworked: false,
    },
    Module {
        id: "playtest",
        group: "planning",
        title: "Playtest",
        tagline: "Bugs and feedback",
        blurb: "Log tester feedback and bugs with screenshots, and send them to Board as cards",
        tabs: &["playtest"],
        ext: "kplay",
        opens: &[],
        kit: &[],
        reworked: false,
    },
    Module {
        id: "jams",
        group: "planning",
        title: "Jams",
        tagline: "Game jam tracker",
        blurb: "Track the game jams you are in: paste an itch.io link for the dates, theme and rules, see which deadline needs you first",
        tabs: &["jams"],
        ext: "",
        opens: &[],
        kit: &[],
        reworked: false,
    },
    Module {
        id: "projects",
        group: "planning",
        title: "Git Tracker",
        tagline: "Changes and history",
        blurb: "What changed in the project you are working in: commit, pull and push, branches and history. It can also list every repository on your PC",
        tabs: &["projects"],
        ext: "",
        opens: &[],
        kit: &[],
        reworked: false,
    },
    Module {
        id: "engine",
        group: "game",
        title: "Forge",
        tagline: "2D and 3D games",
        blurb: "A general-purpose game engine: build scenes, write scripts, play and export for every platform",
        tabs: &["engine"],
        // A game is a folder, not one document: Forge opens game.kgame (the game's settings) instead of owning an ext.
        ext: "",
        opens: &[&["kgame"]],
        kit: &[],
        reworked: false,
    },
    Module {
        id: "code",
        group: "game",
        title: "Code",
        tagline: "Write and run code",
        blurb: "A code editor for any folder: Ember, GDScript and C# with errors, hover and go to definition, run with one key, output with clickable errors",
        tabs: &["code"],
        ext: "",
        opens: &[],
        kit: &[],
        reworked: false,
    },
    Module {
        id: "scenes",
        group: "game",
        title: "Scenes",
        tagline: "Click-through scenes",
        blurb: "Assemble small games fast: a main menu and scenes where a Rig character plays clip after clip with next / back buttons, dialogue and sounds; export a ready Godot project",
        tabs: &["scenes"],
        ext: "kscenes",
        opens: &[],
        kit: &["kiln_scenes"],
        reworked: false,
    },
    Module {
        id: "database",
        group: "planning",
        title: "Database",
        tagline: "Tables and formulas",
        blurb: "Keep tables of data (items, stats, budgets) with formulas, sorting and CSV",
        tabs: &["database"],
        ext: "kdata",
        opens: &[&["csv", "tsv"]],
        kit: &[],
        reworked: false,
    },
];
pub const ALL_TABS: &[&str] = &[
    "code",
    "customize",
    "rig2d",
    "model",
    "modelling",
    "level",
    "paint",
    "generate",
    "patterns",
    "shaders",
    "nodes",
    "dialogue",
    "studio",
    "music",
    "daw",
    "font",
    "scribe",
    "present",
    "database",
    "board",
    "notes",
    "mind",
    "cut",
    "particles",
    "brushes",
    "ref",
    "tiles",
    "foley",
    "playtest",
    "jams",
    "projects",
    "engine",
    "scenes",
    "library",
    "soundfx",
    "team",
    "texmix",
    "vector",
    "wavedit",
];

/// Modules with a place of their own in the top bar, whatever is open: they serve the whole project, so they never stand
/// on the Home wall or in its list of modules.
pub fn is_panel(id: &str) -> bool {
    matches!(base_id(id), "customize" | "projects" | "team")
}
// Modules kept in the code but hidden from users until they are reworked or merged into a visible one.
// The one list: take an id out of it to show the module again.
pub const HIDDEN: &[&str] = &[
    // Takes the old Model's place once it can do as much (docs/status/tasks.md).
    "modelling",
    "texture",
    "audio",
    "assets",
    "scribe",
    "present",
    "cut",
    "mind",
    "particles",
    "tiles",
    "vector",
    "playtest",
    "jams",
    "scenes",
    "database",
    "foley",
];
pub fn hidden(id: &str) -> bool {
    HIDDEN.contains(&base_id(id))
}
pub fn built(id: &str) -> bool {
    if hidden(id) {
        return false;
    }
    match base_id(id) {
        "engine" => cfg!(feature = "m-engine"),
        "foley" => true,
        id => MODULES.iter().any(|m| m.id == id),
    }
}
/// Whether a link to a module or one of its tabs may be shown: every button, menu item and sentence that
/// leads somewhere asks this, so nothing visible leads to a hidden module.
pub fn reachable(id: &str) -> bool {
    !hidden(id) && module(id).is_some_and(|m| built(m.id))
}
// A module by its own id, or by the id of one of its tabs (foley is a tab of Audio).
/// Built modules that open files of type `ext`, in catalogue order.
pub fn opening(ext: &str) -> Vec<&'static Module> {
    let ext = ext.to_ascii_lowercase();
    MODULES.iter().filter(|m| built(m.id) && m.opens.iter().any(|kind| kind.contains(&ext.as_str()))).collect()
}

pub fn module(id: &str) -> Option<&'static Module> {
    MODULES
        .iter()
        .find(|m| m.id == id)
        .or_else(|| MODULES.iter().find(|m| m.tabs.contains(&id)))
        .or_else(|| INSTANCES.lock().ok().and_then(|v| v.iter().find(|m| m.id == id).copied()))
}
static INSTANCES: std::sync::Mutex<Vec<&'static Module>> = std::sync::Mutex::new(Vec::new());
pub fn register_instance(m: &'static Module) {
    if let Ok(mut v) = INSTANCES.lock() {
        if !v.iter().any(|x| x.id == m.id) {
            v.push(m);
        }
    }
}
pub fn base_id(id: &str) -> &str {
    id.split(':').next().unwrap_or(id)
}
pub fn is_instance(id: &str) -> bool {
    id.contains(':')
}
/// The modules whose open files stand as tabs over their work (`ui::open_items`), each a copy of the module. The top bar
/// shows such a module once.
pub fn file_tabs(id: &str) -> bool {
    matches!(base_id(id), "rig" | "fonts" | "ref")
}
pub fn multi(id: &str) -> bool {
    file_tabs(id) || base_id(id) == "engine"
}

static CURRENT: std::sync::Mutex<Option<&'static Module>> = std::sync::Mutex::new(None);
pub fn set_current(m: Option<&'static Module>) {
    if let Ok(mut c) = CURRENT.lock() {
        *c = m;
    }
}
pub fn current() -> Option<&'static Module> {
    CURRENT.lock().ok().and_then(|c| *c)
}
pub fn tab_ids() -> Vec<&'static str> {
    ALL_TABS.to_vec()
}
pub fn ext() -> &'static str {
    current().map_or("kiln", |m| m.ext)
}
/// Document types that are now another module's, and that module's own.
const ALIASES: &[(&str, &str)] = &[("kbuild", "klevel"), ("kfoley", "kaudio"), ("ksfx", "kaudio"), ("kanim", "kmodel")];
pub fn module_for(p: &Path) -> Option<&'static Module> {
    let e = p.extension()?.to_str()?.to_ascii_lowercase();
    let e = ALIASES.iter().find(|(old, _)| *old == e).map_or(e.as_str(), |(_, now)| *now);
    MODULES.iter().find(|m| m.ext == e && built(m.id))
}
/// Tabs Kiln no longer has: their id (the folder of their work in an old document), their name and their file type.
const RETIRED: &[(&str, &str, &str)] = &[("pose", "Pose", "kpose"), ("rooms", "Rooms", "kroom")];
/// Every type of document a Kiln has written, also those of hidden modules and of tabs that are gone: the project's
/// store must keep their data although this Kiln does not open them.
pub fn document_types() -> Vec<&'static str> {
    let own = MODULES.iter().map(|m| m.ext).filter(|ext| !ext.is_empty());
    own.chain(ALIASES.iter().map(|(old, _)| *old)).chain(RETIRED.iter().map(|(_, _, ext)| *ext)).collect()
}
pub fn is_document(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| document_types().iter().any(|ext| ext.eq_ignore_ascii_case(e)))
}
/// The tab this file is from, when Kiln no longer has it.
pub fn retired_file(p: &Path) -> Option<&'static str> {
    let e = p.extension()?.to_str()?;
    RETIRED.iter().find(|(_, _, ext)| ext.eq_ignore_ascii_case(e)).map(|(_, name, _)| *name)
}
/// The tabs Kiln no longer has whose work is in a document with these entries.
pub fn retired_work<'a>(entries: impl Iterator<Item = &'a String> + Clone) -> Vec<&'static str> {
    // An autosave keeps a module's second file under `copy/<module>/`.
    let folder = |entry: &'a String| match entry.strip_prefix("copy/") {
        Some(copy) => copy.split('/').nth(1),
        None => entry.split('/').next(),
    };
    RETIRED.iter().filter(|(id, _, _)| entries.clone().any(|entry| folder(entry) == Some(*id))).map(|(_, name, _)| *name).collect()
}
pub fn tab_for(p: &Path) -> Option<&'static str> {
    match p.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "kanim" | "kmodel" => Some("model"),
        _ => None,
    }
}
pub fn is_project(p: &Path) -> bool {
    module_for(p).is_some() || p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("kiln"))
}
pub fn window_title() -> String {
    let app = crate::update::app_name();
    current().map_or(app.to_string(), |m| format!("{app} {}", m.title))
}
pub fn own_asset() -> String {
    if cfg!(windows) { "kiln-windows-x86_64.exe".into() } else { "kiln-linux-x86_64".into() }
}

#[cfg(test)]
#[path = "../../tests/unit/app/links.rs"]
mod link_tests;
#[cfg(test)]
#[path = "../../tests/unit/app/suite/tests.rs"]
mod tests;
