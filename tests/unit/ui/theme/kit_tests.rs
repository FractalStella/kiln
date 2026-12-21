use std::path::{Path, PathBuf};

// Hand-drawn controls not yet named (`kit::hand_drawn` / `kit::name`), by file, as of 2026-12-21. A file may only go
// down: name its controls, then lower or remove its line here.
const UNNAMED_ALLOWED: &[(&str, usize)] = &[
    ("src/app/home/add.rs", 1),
    ("src/app/home/mod.rs", 1),
    ("src/app/overview.rs", 1),
    ("src/app/shell.rs", 1),
    ("src/app/shell/menus.rs", 1),
    ("src/app/shell/projects_ui.rs", 1),
    ("src/app/shell/tab_strip.rs", 6),
    ("src/app/shell/windows.rs", 1),
    ("src/gfx/brush/badge.rs", 1),
    ("src/gfx/brush/editor/pictures.rs", 1),
    ("src/gfx/scene3d/animate.rs", 2),
    ("src/gfx/scene3d/checker.rs", 1),
    ("src/gfx/scene3d/viewport.rs", 1),
    ("src/gfx/texgen/ui.rs", 1),
    ("src/modules/assets/tabs/library/insight.rs", 2),
    ("src/modules/audio/tabs/foley.rs", 1),
    ("src/modules/audio/tabs/music.rs", 1),
    ("src/modules/audio/tabs/music/arrange.rs", 1),
    ("src/modules/audio/tabs/music/sfxtab.rs", 2),
    ("src/modules/audio/tabs/music/tracker.rs", 2),
    ("src/modules/audio/tabs/studio.rs", 3),
    ("src/modules/audio/tabs/studio/kit.rs", 4),
    ("src/modules/board/tabs/board.rs", 3),
    ("src/modules/board/tabs/board/roadmap.rs", 3),
    ("src/modules/brushes/tabs/brushes.rs", 2),
    ("src/modules/code/tabs/code.rs", 3),
    ("src/modules/code/tabs/code/checks.rs", 1),
    ("src/modules/code/tabs/code/debug.rs", 1),
    ("src/modules/code/tabs/code/files.rs", 2),
    ("src/modules/code/tabs/code/search.rs", 1),
    ("src/modules/cut/tabs/cut/panels.rs", 1),
    ("src/modules/database/tabs/database.rs", 5),
    ("src/modules/fonts/tabs/font.rs", 2),
    ("src/modules/forge/tabs/forge.rs", 2),
    ("src/modules/forge/tabs/forge/anim/anim_ed.rs", 1),
    ("src/modules/forge/tabs/forge/assets/add_part.rs", 1),
    ("src/modules/forge/tabs/forge/assets/library.rs", 6),
    ("src/modules/forge/tabs/forge/assets/library_bar.rs", 1),
    ("src/modules/forge/tabs/forge/core/forge.rs", 2),
    ("src/modules/forge/tabs/forge/core/gate.rs", 1),
    ("src/modules/forge/tabs/forge/core/home.rs", 4),
    ("src/modules/forge/tabs/forge/core/panels.rs", 7),
    ("src/modules/forge/tabs/forge/core/welcome.rs", 2),
    ("src/modules/forge/tabs/forge/debug/console.rs", 2),
    ("src/modules/forge/tabs/forge/inspect/inspector_pages.rs", 1),
    ("src/modules/forge/tabs/forge/inspect/projset.rs", 1),
    ("src/modules/forge/tabs/forge/inspect/special_cards.rs", 1),
    ("src/modules/forge/tabs/forge/inspect/sprite_card.rs", 2),
    ("src/modules/forge/tabs/forge/inspect/state_editor.rs", 1),
    ("src/modules/forge/tabs/forge/inspect/traits_card.rs", 2),
    ("src/modules/forge/tabs/forge/project/scene_ops.rs", 1),
    ("src/modules/forge/tabs/forge/script/docs_ui.rs", 5),
    ("src/modules/forge/tabs/forge/script/ide_ui.rs", 1),
    ("src/modules/forge/tabs/forge/script/scripts.rs", 3),
    ("src/modules/forge/tabs/forge/stage/stage_overlay.rs", 7),
    ("src/modules/forge/tabs/forge/stage/tile_ed.rs", 2),
    ("src/modules/forge/tabs/forge/stage/view.rs", 4),
    ("src/modules/forge/tabs/forge/stage/viewcube.rs", 2),
    ("src/modules/git/tabs/projects.rs", 2),
    ("src/modules/jams/tabs/jams.rs", 3),
    ("src/modules/jams/tabs/jams/browse.rs", 2),
    ("src/modules/model/tabs/pose/panels.rs", 1),
    ("src/modules/model/tabs/rooms/plan.rs", 1),
    ("src/modules/paint/tabs/paint/brush_library.rs", 1),
    ("src/modules/paint/tabs/paint/canvas_tabs.rs", 2),
    ("src/modules/paint/tabs/paint/chrome.rs", 4),
    ("src/modules/paint/tabs/paint/colour_panel.rs", 4),
    ("src/modules/paint/tabs/paint/dialogs.rs", 1),
    ("src/modules/paint/tabs/paint/gradient.rs", 1),
    ("src/modules/paint/tabs/paint/layer_panel.rs", 2),
    ("src/modules/paint/tabs/paint/new_texture.rs", 1),
    ("src/modules/paint/tabs/paint/references.rs", 2),
    ("src/modules/particles/tabs/particles.rs", 1),
    ("src/modules/photo/tabs/photo.rs", 1),
    ("src/modules/pixel/tabs/pixel.rs", 4),
    ("src/modules/playtest/tabs/playtest.rs", 2),
    ("src/modules/present/tabs/present.rs", 1),
    ("src/modules/refboard/tabs/refboard/docks.rs", 2),
    ("src/modules/rig/tabs/rig2d/assets.rs", 1),
    ("src/modules/rig/tabs/rig2d/bonesui.rs", 1),
    ("src/modules/rig/tabs/rig2d/chrome.rs", 2),
    ("src/modules/rig/tabs/rig2d/exportui.rs", 1),
    ("src/modules/rig/tabs/rig2d/fx_layers.rs", 1),
    ("src/modules/rig/tabs/rig2d/liquid2ui.rs", 1),
    ("src/modules/rig/tabs/rig2d/lists.rs", 1),
    ("src/modules/rig/tabs/rig2d/qa.rs", 1),
    ("src/modules/rig/tabs/rig2d/switch.rs", 1),
    ("src/modules/rig/tabs/rig2d/tools.rs", 1),
    ("src/modules/scenes/tabs/scenes.rs", 1),
    ("src/modules/settings/tabs/customize.rs", 1),
    ("src/modules/story/tabs/dialogue.rs", 1),
    ("src/modules/story/tabs/dialogue/canvas.rs", 1),
    ("src/modules/team/tabs/team.rs", 1),
    ("src/modules/texture/tabs/patterns.rs", 2),
    ("src/modules/tiles/tabs/tiles.rs", 2),
    ("src/modules/uidesign/tabs/uidesign.rs", 3),
    ("src/modules/vector/tabs/vector.rs", 1),
    ("src/ui/code/view.rs", 1),
    ("src/ui/forge_ui.rs", 2),
    ("src/ui/nodekit.rs", 1),
    ("src/ui/shortcuts_window.rs", 1),
    ("src/ui/theme/glyphs.rs", 2),
    ("src/ui/theme/widgets.rs", 2),
];

fn files() -> Vec<PathBuf> {
    let mut out = Vec::new();
    crate::ui::theme::type_scale_tests::walk(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src")), &mut out);
    out.retain(|f| !f.ends_with("ui/theme/kit.rs"));
    out
}

fn rel(f: &Path) -> String {
    f.strip_prefix(env!("CARGO_MANIFEST_DIR")).unwrap_or(f).display().to_string().replace('\\', "/")
}

/// Raw egui controls in `code`: (line, what).
pub(super) fn raw_controls(code: &str) -> Vec<(usize, String)> {
    let types = regex::Regex::new(
        r"egui::(Button|Checkbox|RadioButton|Slider|DragValue|ComboBox|Hyperlink|Link)::|egui::TextEdit::(singleline|multiline)|menu::MenuButton::",
    )
    .unwrap();
    let calls = regex::Regex::new(
        r"\b(ui|ui\d+|\w+_ui|ui_\w+|child|row|cols?\[\d+\])\s*\.\s*(checkbox|radio|radio_value|selectable_label|selectable_value|toggle_value|small_button|button|text_edit_singleline|text_edit_multiline|menu_button|hyperlink|hyperlink_to|link|color_edit_button_\w+)\(",
    )
    .unwrap();
    let mut off = Vec::new();
    for (i, line) in code.lines().enumerate() {
        let code = line.split("//").next().unwrap_or("");
        for m in types.find_iter(code).chain(calls.find_iter(code)) {
            off.push((i + 1, m.as_str().to_string()));
        }
    }
    off
}

/// Lines with a hand-drawn click area (`Sense::click()`) that no `widget_info` or kit call names nearby.
pub(super) fn unnamed_hand_drawn(code: &str) -> Vec<usize> {
    let lines: Vec<&str> = code.lines().collect();
    (0..lines.len())
        .filter(|&i| {
            let code = lines[i].split("//").next().unwrap_or("");
            code.contains("Sense::click()")
                && !lines[i..(i + 9).min(lines.len())]
                    .iter()
                    .any(|l| l.contains("widget_info") || l.contains("kit::hand_drawn") || l.contains("kit::name("))
        })
        .map(|i| i + 1)
        .collect()
}

#[test]
fn every_control_comes_from_the_kit() {
    let mut off = Vec::new();
    for f in files() {
        for (line, what) in raw_controls(&std::fs::read_to_string(&f).unwrap()) {
            off.push(format!("{}:{line}: {what}", rel(&f)));
        }
    }
    assert!(off.is_empty(), "{} raw egui controls, use theme::kit (CLAUDE.md, Kiln's controls):\n{}", off.len(), off.join("\n"));
}

#[test]
fn hand_drawn_controls_are_named() {
    let mut wrong = Vec::new();
    for f in files() {
        let found = unnamed_hand_drawn(&std::fs::read_to_string(&f).unwrap());
        let name = rel(&f);
        let allowed = UNNAMED_ALLOWED.iter().find(|a| a.0 == name).map_or(0, |a| a.1);
        if found.len() > allowed {
            wrong.push(format!("{name}: {} unnamed (allowed {allowed}), lines {found:?}: use kit::hand_drawn or kit::name", found.len()));
        } else if found.len() < allowed {
            wrong.push(format!("{name}: now {} unnamed, lower its UNNAMED_ALLOWED line from {allowed}", found.len()));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_guards_see_raw_controls() {
    assert_eq!(raw_controls("if ui.checkbox(&mut on, \"Snap\").changed() {}").len(), 1);
    assert_eq!(raw_controls("ui.add(egui::Slider::new(&mut v, 0.0..=1.0));").len(), 1);
    assert_eq!(raw_controls("let t = egui::TextEdit::singleline(&mut s);").len(), 1);
    assert!(raw_controls("crate::theme::kit::checkbox(ui, &mut on, \"Snap\");").is_empty());
    assert!(raw_controls("self.doc.link(a, b);").is_empty());
    assert_eq!(unnamed_hand_drawn("let (r, resp) = ui.allocate_exact_size(s, egui::Sense::click());\nlet x = 1;"), vec![1]);
    assert!(unnamed_hand_drawn("let (r, resp) = ui.allocate_exact_size(s, egui::Sense::click());\nresp.widget_info(|| info);").is_empty());
}
