use super::*;

pub(super) struct TabDef {
    pub(super) id: &'static str,
    // The tab's name everywhere in Kiln (tab strip, menus, crash cards); the module's name is in suite.rs.
    pub(super) title: &'static str,
    pub(super) needs: Option<&'static str>,
    pub(super) blurb: &'static str,
    pub(super) make: fn(&Gpu, &egui_wgpu::RenderState) -> Box<dyn Tab>,
}

pub(super) const TABS: &[TabDef] = &[
    TabDef { id: "customize", title: "Settings", needs: None, blurb: "", make: |_, _| crate::modules::settings::tabs::customize::new() },
    TabDef {
        id: "rig2d",
        title: "Rig 2D",
        needs: Some("rig"),
        blurb: "Rig and animate 2D characters from layered pictures: bones, meshes and a timeline",
        make: |g, rs| Box::new(crate::modules::rig::tabs::rig2d::Rig2d::new(g, rs)),
    },
    TabDef {
        id: "model",
        title: "Model",
        needs: Some("model"),
        blurb: "3D modelling: meshes, edit modes, UVs, bones, painting",
        make: |g, rs| crate::modules::model::tabs::model::new(g, rs),
    },
    TabDef {
        id: "level",
        title: "Level",
        needs: Some("level"),
        blurb: "Brush level editor: blocks, rooms, face textures, colliders, fog, lights",
        make: |g, rs| crate::modules::level::tabs::level::new(g, rs),
    },
    TabDef {
        id: "paint",
        title: "Paint",
        needs: Some("paint"),
        blurb: "Paint layered pictures and textures with brushes",
        make: crate::modules::paint::tabs::paint::new,
    },
    TabDef {
        id: "generate",
        title: "Generate",
        needs: Some("texture"),
        blurb: "Generate textures procedurally",
        make: crate::modules::texture::tabs::generate::new,
    },
    TabDef {
        id: "patterns",
        title: "Patterns",
        needs: Some("texture"),
        blurb: "Tileable patterns",
        make: crate::modules::texture::tabs::patterns::new,
    },
    TabDef {
        id: "shaders",
        title: "Shaders",
        needs: Some("texture"),
        blurb: "Shaders and screen effects",
        make: crate::modules::texture::tabs::shaders::new,
    },
    TabDef {
        id: "nodes",
        title: "Anim nodes",
        needs: Some("texture"),
        blurb: "Animation node graphs",
        make: crate::modules::texture::tabs::nodes::new,
    },
    TabDef {
        id: "dialogue",
        title: "Dialogue",
        needs: Some("story"),
        blurb: "Branching dialogue",
        make: crate::modules::story::tabs::dialogue::new,
    },
    TabDef {
        id: "studio",
        title: "Record",
        needs: Some("audio"),
        blurb: "Record and clean up voice lines",
        make: crate::modules::audio::tabs::studio::new,
    },
    TabDef {
        id: "music",
        title: "Compose",
        needs: Some("audio"),
        blurb: "Tracker: compose music and sounds",
        make: crate::modules::audio::tabs::music::new,
    },
    TabDef {
        id: "daw",
        title: "Arrange",
        needs: Some("audio"),
        blurb: "Arrange audio tracks and mix",
        make: crate::modules::audio::tabs::music::new_daw,
    },
    TabDef {
        id: "soundfx",
        title: "Sound FX",
        needs: Some("audio"),
        blurb: "Retro game sound maker",
        make: |_, _| crate::modules::audio::tabs::music::new_sfx(),
    },
    TabDef {
        id: "library",
        title: "Library",
        needs: Some("assets"),
        blurb: "Every asset made in Kiln, ready to export",
        make: crate::modules::assets::tabs::library::new,
    },
    TabDef {
        id: "particles",
        title: "Particles",
        needs: None,
        blurb: "2D particle effects",
        make: |_, _| crate::modules::particles::tabs::particles::new(),
    },
    TabDef {
        id: "brushes",
        title: "Brushes",
        needs: None,
        blurb: "Brush maker for Clip Studio, Photoshop and Procreate",
        make: |_, _| crate::modules::brushes::tabs::brushes::new(),
    },
    TabDef {
        id: "ref",
        title: "Ref",
        needs: None,
        blurb: "Reference pictures on a board",
        make: |_, _| crate::modules::refboard::tabs::refboard::new(),
    },
    TabDef { id: "tiles", title: "Tiles", needs: None, blurb: "2D tile maps", make: |_, _| crate::modules::tiles::tabs::tiles::new() },
    TabDef {
        id: "rooms",
        title: "Rooms",
        needs: None,
        blurb: "Room backgrounds for visual novels",
        make: |_, _| crate::modules::model::tabs::rooms::new(),
    },
    TabDef {
        id: "pose",
        title: "Pose",
        needs: None,
        blurb: "Posing stage with a mannequin",
        make: |_, _| crate::modules::model::tabs::pose::new(),
    },
    TabDef {
        id: "foley",
        title: "Sounds",
        needs: None,
        blurb: "A library of short sounds",
        make: |_, _| crate::modules::audio::tabs::foley::new(),
    },
    TabDef {
        id: "playtest",
        title: "Playtest",
        needs: None,
        blurb: "Tester feedback and bugs",
        make: |_, _| crate::modules::playtest::tabs::playtest::new(),
    },
    TabDef {
        id: "jams",
        title: "Jams",
        needs: None,
        blurb: "Game jams: deadlines, themes, rules and your entries",
        make: |_, _| crate::modules::jams::tabs::jams::new(),
    },
    TabDef {
        id: "projects",
        title: "Git Tracker",
        needs: None,
        blurb: "Your projects: git status, commits, history, new projects",
        make: |_, _| crate::modules::git::tabs::projects::new(),
    },
    TabDef {
        id: "code",
        title: "Code",
        needs: None,
        blurb: "Write, run and debug code in any folder",
        make: |_, _| crate::modules::code::tabs::code::new(),
    },
    TabDef {
        id: "uidesign",
        title: "UI",
        needs: None,
        blurb: "Game menus and HUDs, exported as game scenes",
        make: |_, _| crate::modules::uidesign::tabs::uidesign::new(),
    },
    TabDef {
        id: "translate",
        title: "Translate",
        needs: None,
        blurb: "Translate a game into many languages (coming)",
        make: |_, _| crate::modules::translate::tabs::translate::new(),
    },
    TabDef {
        id: "scenes",
        title: "Scenes",
        needs: None,
        blurb: "Click-through scene viewers: menu, Rig characters, clips, dialogue, sounds",
        make: |_, _| crate::modules::scenes::tabs::scenes::new(),
    },
    TabDef { id: "team", title: "Team", needs: None, blurb: "Your teammates", make: |_, _| crate::modules::team::tabs::team::new() },
    TabDef {
        id: "photo",
        title: "Photo",
        needs: None,
        blurb: "Edit pictures and screenshots",
        make: |_, _| crate::modules::photo::tabs::photo::new(),
    },
    TabDef {
        id: "texmix",
        title: "Build",
        needs: None,
        blurb: "Build your own textures from layers",
        make: |_, _| crate::modules::texture::tabs::texmix::new(),
    },
    TabDef { id: "vector", title: "Vector", needs: None, blurb: "SVG drawing", make: |_, _| crate::modules::vector::tabs::vector::new() },
    TabDef {
        id: "wavedit",
        title: "Edit",
        needs: None,
        blurb: "Cut, trim and clean up recorded sounds",
        make: |_, _| crate::modules::audio::tabs::wavedit::new(),
    },
    #[cfg(feature = "m-engine")]
    TabDef {
        id: "engine",
        title: "Forge",
        needs: None,
        blurb: "A game engine for 2D and 3D: scenes, scripts, play and export",
        make: |_, _| crate::modules::forge::tabs::forge::new(),
    },
    TabDef {
        id: "font",
        title: "Font",
        needs: None,
        blurb: "Make a font: draw each character here, or print a template, fill it in and scan it. Exports .ttf",
        make: crate::modules::fonts::tabs::font::new,
    },
    TabDef {
        id: "scribe",
        title: "Scribe",
        needs: None,
        blurb: "Write documents in Markdown with a page header and footer",
        make: |_, _| crate::modules::scribe::tabs::scribe::new(),
    },
    TabDef {
        id: "present",
        title: "Present",
        needs: None,
        blurb: "Slides and a presenter view",
        make: |_, _| crate::modules::present::tabs::present::new(),
    },
    TabDef {
        id: "database",
        title: "Database",
        needs: None,
        blurb: "Tables with formulas, sorting and CSV",
        make: |_, _| crate::modules::database::tabs::database::new(),
    },
    TabDef {
        id: "board",
        title: "Artboards",
        needs: None,
        blurb: "Task board: cards, labels, due dates",
        make: |_, _| crate::modules::board::tabs::board::new(),
    },
    TabDef {
        id: "notes",
        title: "Notes",
        needs: None,
        blurb: "Linked notes and a project wiki",
        make: |_, _| crate::modules::notes::tabs::notes::new(),
    },
    TabDef {
        id: "mind",
        title: "Mind",
        needs: None,
        blurb: "Mind maps and idea boards",
        make: |_, _| crate::modules::mind::tabs::mind::new(),
    },
    TabDef {
        id: "pixel",
        title: "Pixel",
        needs: None,
        blurb: "Pixel art and sprite animation",
        make: |_, _| crate::modules::pixel::tabs::pixel::new(),
    },
    TabDef {
        id: "cut",
        title: "Cut",
        needs: None,
        blurb: "Video editor for trailers and cutscenes",
        make: |_, _| crate::modules::cut::tabs::cut::new(),
    },
];

pub(super) fn find(id: &str) -> Option<&'static TabDef> {
    TABS.iter().find(|t| t.id == id)
}

pub(super) fn tab_blurb(id: &str) -> &'static str {
    find(id).map_or("", |t| t.blurb)
}

#[cfg(test)]
#[path = "../../../tests/unit/app/shell/tab_table/tests.rs"]
mod tests;

// A tab's name by its id ("foley" -> "Sounds"); empty if the id is not in the table.
pub(crate) fn tab_title(id: &str) -> &'static str {
    TABS.iter().find(|t| t.id == id).map_or("", |t| t.title)
}
