use super::*;

/// Model with `meshes` boxes, nothing selected.
fn model(meshes: usize) -> (BuildTab, BuildScene) {
    let (gpu, rs) = crate::test_support::gpu::headless();
    let tab = new_with(&gpu, &rs, Arc::new(RwLock::new(BuildScene::default())));
    let mut scene = BuildScene::default();
    for _ in 0..meshes {
        scene.add_mesh_object("Box", emesh::make_box(1.0, 1.0, 1.0));
    }
    (tab, scene)
}

/// The height `add` takes at the narrowest window Kiln has to look right in.
fn height_at_1024(mut add: impl FnMut(&mut egui::Ui)) -> f32 {
    let ctx = egui::Context::default();
    ctx.set_fonts(theme::fonts(true));
    theme::apply(&ctx);
    let mut high = 0.0;
    // The first frame only measures the text.
    for _ in 0..3 {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1024.0, 700.0));
        let _ = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
            let before = ui.available_height();
            add(ui);
            high = before - ui.available_height();
        });
    }
    high
}

#[test]
fn the_bar_is_one_row_at_1024() {
    let (gpu, rs) = crate::test_support::gpu::headless();
    let (mut tab, mut scene) = model(1);
    let mut shared = Shared::default();
    let plain = height_at_1024(|ui| theme::module_bar(ui, "plain", |_| {}, |_| {}));
    // The longest words the bar can show.
    scene.grid = 0.0625;
    tab.cam.flat = true;
    for snap_to in SnapTo::ALL {
        tab.mk.snap_to = snap_to;
        for edit in [false, true] {
            tab.set_editing(&scene, edit);
            assert_eq!(tab.editing(), edit);
            let bar = height_at_1024(|ui| {
                let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.0 };
                tab.model_bar(ui, &mut scene, &mut cx);
            });
            assert_eq!(bar, plain, "edit {edit}, {}", snap_to.label());
        }
    }
}

#[test]
fn edit_and_its_tools_do_not_move_the_view() {
    let (mut tab, mut scene) = model(1);
    let object = height_at_1024(|ui| tab.model_options(ui, &mut scene));
    tab.set_editing(&scene, true);
    let edit = height_at_1024(|ui| tab.model_options(ui, &mut scene));
    assert_eq!(object, edit);
    for (tool, ..) in EDIT_TOOLS.iter().copied().flatten() {
        tab.set_tool(*tool);
        let high = height_at_1024(|ui| tab.model_options(ui, &mut scene));
        assert_eq!(high, object, "{}", tool.name());
    }
}

#[test]
fn edit_takes_the_only_mesh_and_never_guesses_between_two() {
    let (mut tab, scene) = model(1);
    tab.set_editing(&scene, true);
    assert!(tab.editing());
    assert_eq!(tab.sel.objs, [scene.objects[0].id]);

    // A picked light stays picked.
    let (mut tab, mut scene) = model(1);
    let light = scene.add_object("Light", ObjKind::Light);
    tab.sel.set_objs(vec![light], &scene);
    tab.set_editing(&scene, true);
    assert!(!tab.editing());
    assert_eq!(tab.sel.objs, [light]);

    let (mut tab, scene) = model(2);
    assert_eq!(tab.only_mesh(&scene), None);
    tab.set_editing(&scene, true);
    assert!(!tab.editing() && tab.sel.objs.is_empty());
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

#[test]
fn every_tool_of_model_has_one_place_and_its_own_icon() {
    let column: Vec<Tool> = OBJECT_TOOLS.iter().chain(&EDIT_TOOLS).copied().flatten().map(|t| t.0).collect();
    for tool in sel::TOOLS.into_iter().filter(|t| Kind::Model.allows(*t)) {
        let places = column.iter().filter(|t| **t == tool).count();
        // Select is always there; the bar has Extrude and Inset.
        let elsewhere = matches!(tool, Tool::Select | Tool::Extrude | Tool::Inset);
        assert_eq!(places, usize::from(!elsewhere), "{}", tool.name());
    }
    let icons: HashSet<&str> = column.iter().map(|t| docks::tool_glyph(*t)).collect();
    assert_eq!(icons.len(), column.len());
}
