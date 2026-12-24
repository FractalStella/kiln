use super::*;
use crate::test_support::bar::height_at;

/// Level with one box.
fn level(tab_of: (&Gpu, &egui_wgpu::RenderState)) -> (BuildTab, BuildScene) {
    let mut tab = new_with(tab_of.0, tab_of.1, Arc::new(RwLock::new(BuildScene::default())));
    tab.kind = Kind::Level;
    let mut scene = BuildScene::default();
    scene.add_mesh_object("Box", emesh::make_box(1.0, 1.0, 1.0));
    (tab, scene)
}

#[test]
fn the_bar_is_one_row() {
    let (gpu, rs) = crate::test_support::gpu::headless();
    let (mut tab, mut scene) = level((&gpu, &rs));
    let mut shared = Shared::default();
    // The longest words the bar can show.
    scene.grid = 0.0625;
    tab.view.shading = render::SHADINGS[1].0;
    // The narrowest window, and the narrowest one that shows the words.
    for width in [1024.0, ROOMY] {
        let plain = height_at(width, |ui| theme::module_bar(ui, "plain", |_| {}, |_| {}));
        for edit in [false, true] {
            tab.set_editing(&scene, edit);
            assert_eq!(tab.editing(), edit);
            let bar = height_at(width, |ui| {
                let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.0 };
                tab.level_bar(ui, &mut scene, &mut cx);
            });
            assert_eq!(bar, plain, "width {width}, edit {edit}");
        }
    }
}

#[test]
fn every_tool_of_level_has_one_place_and_its_own_icon() {
    let column: Vec<Tool> = OBJECT_TOOLS.iter().chain(&EDIT_TOOLS).copied().flatten().map(|t| t.0).collect();
    for tool in sel::TOOLS.into_iter().filter(|t| Kind::Level.allows(*t)) {
        let places = column.iter().filter(|t| **t == tool).count();
        // Select is always there; Annotate had no button in Level before either (Search reaches it).
        let elsewhere = matches!(tool, Tool::Select | Tool::Annotate);
        assert_eq!(places, usize::from(!elsewhere), "{}", tool.name());
    }
    let icons: HashSet<&str> = column.iter().map(|t| docks::tool_glyph(*t)).collect();
    assert_eq!(icons.len(), column.len());
}

#[test]
fn the_column_shows_only_what_the_mode_can_use() {
    for (tool, ..) in OBJECT_TOOLS.iter().copied().flatten() {
        assert!(tool.modes().contains(&Mode::Object), "{}", tool.name());
    }
    for (tool, ..) in EDIT_TOOLS.iter().copied().flatten() {
        assert!(!tool.modes().contains(&Mode::Object), "{}", tool.name());
    }
}
