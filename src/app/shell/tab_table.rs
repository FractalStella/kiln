use super::*;

pub(super) struct TabDef {
    pub(super) id: &'static str,
    pub(super) needs: Option<&'static str>,
    pub(super) blurb: &'static str,
    pub(super) make: fn(&Gpu, &egui_wgpu::RenderState) -> Box<dyn Tab>,
}

pub(super) const TABS: &[TabDef] = &[
    TabDef { id: "customize", needs: None, blurb: "", make: |_, _| customize::new() },
    TabDef {
        id: "rig2d",
        needs: Some("rig"),
        blurb: "2D character rigging and animation (PSD / CLIP layers, bones, meshes, timeline), Moho / Spine style",
        make: |g, rs| Box::new(rig2d::Rig2d::new(g, rs)),
    },
    TabDef {
        id: "model",
        needs: Some("model"),
        blurb: "3D modelling: meshes, edit modes, UVs, bones, painting",
        make: |g, rs| build::new_model(g, rs),
    },
    TabDef {
        id: "level",
        needs: Some("level"),
        blurb: "Brush level editor: blocks, rooms, face textures, colliders, fog, lights",
        make: |g, rs| build::new_level(g, rs),
    },
    TabDef { id: "paint", needs: Some("paint"), blurb: "Paint textures", make: paint::new },
    TabDef { id: "generate", needs: Some("texture"), blurb: "Generate textures procedurally", make: generate::new },
    TabDef { id: "patterns", needs: Some("texture"), blurb: "Tileable patterns", make: patterns::new },
    TabDef { id: "shaders", needs: Some("texture"), blurb: "Shaders and screen effects", make: shaders::new },
    TabDef { id: "nodes", needs: Some("texture"), blurb: "Animation node graphs", make: nodes::new },
    TabDef { id: "dialogue", needs: Some("story"), blurb: "Branching dialogue", make: dialogue::new },
    TabDef { id: "studio", needs: Some("audio"), blurb: "Record and clean up voice lines", make: studio::new },
    TabDef { id: "music", needs: Some("audio"), blurb: "Tracker: compose music and sounds", make: music::new },
    TabDef { id: "daw", needs: Some("audio"), blurb: "Arrange audio tracks and mix", make: music::new_daw },
    TabDef { id: "soundfx", needs: Some("audio"), blurb: "Retro game sound maker", make: |_, _| music::new_sfx() },
    TabDef { id: "library", needs: Some("assets"), blurb: "Every asset made in Kiln, ready to export", make: library::new },
    TabDef { id: "particles", needs: None, blurb: "2D particle effects", make: |_, _| particles::new() },
    TabDef { id: "brushes", needs: None, blurb: "Brush maker for Clip Studio, Photoshop and Procreate", make: |_, _| brushes::new() },
    TabDef { id: "ref", needs: None, blurb: "Reference pictures on a board", make: |_, _| refboard::new() },
    TabDef { id: "tiles", needs: None, blurb: "2D tile maps", make: |_, _| tiles::new() },
    TabDef { id: "rooms", needs: None, blurb: "Room backgrounds for visual novels", make: |_, _| rooms::new() },
    TabDef { id: "pose", needs: None, blurb: "Posing stage with a mannequin", make: |_, _| pose::new() },
    TabDef { id: "foley", needs: None, blurb: "A library of short sounds", make: |_, _| foley::new() },
    TabDef { id: "playtest", needs: None, blurb: "Tester feedback and bugs", make: |_, _| playtest::new() },
    TabDef { id: "jams", needs: None, blurb: "Game jams: deadlines, themes, rules and your entries", make: |_, _| jams::new() },
    TabDef {
        id: "projects",
        needs: None,
        blurb: "Your projects: git status, commits, history, new projects",
        make: |_, _| projects::new(),
    },
    TabDef { id: "uidesign", needs: None, blurb: "Game menus and HUDs, exported as Godot Control scenes", make: |_, _| uidesign::new() },
    TabDef {
        id: "scenes",
        needs: None,
        blurb: "Click-through scene viewers: menu, Rig characters, clips, dialogue, sounds",
        make: |_, _| scenes::new(),
    },
    TabDef { id: "team", needs: None, blurb: "Your teammates", make: |_, _| crate::tabs::teamtab::new() },
    TabDef { id: "photo", needs: None, blurb: "Edit pictures and screenshots", make: |_, _| crate::tabs::photo::new() },
    TabDef { id: "texmix", needs: None, blurb: "Build your own textures from layers", make: |_, _| crate::tabs::texmix::new() },
    TabDef { id: "vector", needs: None, blurb: "SVG drawing", make: |_, _| crate::tabs::vector::new() },
    TabDef { id: "wavedit", needs: None, blurb: "Edit sounds like in Audacity", make: |_, _| crate::tabs::wavedit::new() },
    #[cfg(feature = "m-engine")]
    TabDef {
        id: "engine",
        needs: None,
        blurb: "A game engine for 2D and 3D: scenes, scripts, play and export",
        make: |_, _| engine::new(),
    },
    #[cfg(not(feature = "plugins"))]
    TabDef {
        id: "font",
        needs: None,
        blurb: "Make a font: draw each character here, or print a template, fill it in and scan it. Exports .ttf",
        make: font::new,
    },
    #[cfg(not(feature = "plugins"))]
    TabDef {
        id: "scribe",
        needs: None,
        blurb: "Write documents in Markdown with a page header and footer",
        make: |_, _| office::scribe::new(),
    },
    #[cfg(not(feature = "plugins"))]
    TabDef { id: "present", needs: None, blurb: "Slides and a presenter view", make: |_, _| office::present::new() },
    #[cfg(not(feature = "plugins"))]
    TabDef { id: "database", needs: None, blurb: "Tables with formulas, sorting and CSV", make: |_, _| office::database::new() },
    #[cfg(not(feature = "plugins"))]
    TabDef { id: "board", needs: None, blurb: "Task board: cards, labels, due dates", make: |_, _| desk::board::new() },
    #[cfg(not(feature = "plugins"))]
    TabDef { id: "notes", needs: None, blurb: "Linked notes and a project wiki", make: |_, _| desk::notes::new() },
    #[cfg(not(feature = "plugins"))]
    TabDef { id: "mind", needs: None, blurb: "Mind maps and idea boards", make: |_, _| desk::mind::new() },
    #[cfg(not(feature = "plugins"))]
    TabDef { id: "pixel", needs: None, blurb: "Pixel art and sprite animation", make: |_, _| pixel::new() },
    #[cfg(not(feature = "plugins"))]
    TabDef { id: "cut", needs: None, blurb: "Video editor for trailers and cutscenes", make: |_, _| cut::new() },
];

pub(super) fn find(id: &str) -> Option<&'static TabDef> {
    TABS.iter().find(|t| t.id == id)
}

pub(super) fn tab_blurb(id: &str) -> &'static str {
    find(id).map_or("", |t| t.blurb)
}

#[cfg(test)]
#[path = "../../../tests/unit/app/shell/tab_table.rs"]
mod tests;
