use super::*;

fn app() -> Rig2d {
    let (gpu, rs) = crate::test_support::gpu::headless();
    Rig2d::new(&gpu, &rs)
}

/// A file with one bone, so that the Weights tool has its whole row.
fn doc() -> Doc {
    let bone = Bone {
        id: 1,
        name: "left upper arm bone".into(),
        parent: None,
        x: 0.0,
        y: 0.0,
        rot: 0.0,
        sx: 1.0,
        sy: 1.0,
        len: 100.0,
        phys: Default::default(),
    };
    Doc {
        pictures: Default::default(),
        width: 100,
        height: 100,
        nodes: vec![],
        roots: vec![],
        notes: vec![],
        bones: vec![bone],
        anims: vec![],
        next_id: 100,
        ext: Default::default(),
        fx: Default::default(),
    }
}

/// Lays out one frame of `add` at the narrowest window Kiln has to look right in, and gives its height.
fn height_at_1024(app: &mut Rig2d, mut add: impl FnMut(&mut Rig2d, &mut egui::Ui)) -> f32 {
    let ctx = egui::Context::default();
    ctx.set_fonts(theme::fonts(true));
    theme::apply(&ctx);
    let mut high = 0.0;
    // The first frame only measures the text.
    for _ in 0..3 {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1024.0, 700.0));
        let _ = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
            let before = ui.available_height();
            add(app, ui);
            high = before - ui.available_height();
        });
    }
    high
}

#[test]
fn every_panel_has_one_place() {
    let t = default_tree();
    for (panel, ..) in PANELS {
        assert_ne!(t.shown(panel), t.hidden.iter().any(|h| h == panel), "{panel}");
    }
    assert_eq!(t.hidden[..SCENE.len()], SCENE);
}

#[test]
fn a_scene_panel_opens_beside_the_inspector() {
    let ctx = egui::Context::default();
    HOST.bring(&ctx, default_tree, LOOK, |t| home(t, LOOK));
    let t = HOST.load(&ctx, default_tree);
    assert!(t.shown(LOOK));
    HOST.put_away(&ctx, default_tree, LOOK);
    assert!(!HOST.load(&ctx, default_tree).shown(LOOK));
}

#[test]
fn events_and_the_preview_are_tabs_of_the_timeline() {
    let t = default_tree();
    assert_eq!(t.edge(Side::Bottom).unwrap().names(), [TIMELINE, EVENTS, PREVIEW]);
    assert_eq!(t.fronts().iter().filter(|p| *p == TIMELINE).count(), 1);
    assert_eq!(home(&t, PREVIEW), Drop::Into(TIMELINE.into()));
    assert_eq!(home(&Tree::default(), EVENTS), Drop::Edge(Side::Bottom));
}

#[test]
fn an_old_layout_gets_the_new_tabs_behind_the_timeline() {
    let mut old = default_tree();
    old.take(EVENTS);
    old.hide(PREVIEW);
    assert!(adopt_tabs(&mut old));
    assert_eq!(old.edge(Side::Bottom).unwrap().names(), [TIMELINE, EVENTS, PREVIEW]);
    assert!(old.fronts().iter().any(|p| p == TIMELINE), "the timeline stays in front");
    assert!(!old.hidden.iter().any(|h| h == PREVIEW));
    // Events put away by the user stays away.
    old.hide(EVENTS);
    assert!(!adopt_tabs(&mut old));
}

#[test]
fn picking_a_tool_moves_nothing_at_1024() {
    let mut app = app();
    let empty = height_at_1024(&mut app, |a, ui| a.options_row(ui));
    app.doc = Some(doc());
    app.wp_bone = Some(1);
    // The mask with the most settings.
    app.ext_ui.mask_kind = tools::MaskKind::Brush;
    for mode in [Mode::Setup, Mode::Animate] {
        app.mode = mode;
        for t in chrome::BASIC_TOOLS.iter().chain(&chrome::MORE_TOOLS) {
            app.tool = t.tool;
            let high = height_at_1024(&mut app, |a, ui| a.options_row(ui));
            assert_eq!(high, empty, "the options of tool {}", t.title);
        }
    }
}

#[test]
fn the_bar_is_one_row_at_1024() {
    let mut app = app();
    app.doc = Some(doc());
    let bar = height_at_1024(&mut app, |a, ui| a.toolbar(ui));
    let plain = height_at_1024(&mut app, |_, ui| theme::module_bar(ui, "plain", |_| {}, |_| {}));
    assert_eq!(bar, plain);
}

#[test]
fn the_timeline_bar_is_one_row_at_1024() {
    /// The width beside the tool column and the right docks, inside the panel's margins.
    const ROOM: f32 = 618.0;
    let mut app = app();
    let mut file = doc();
    let mut clip = Anim::new(1, "a clip with a long name");
    (clip.length, clip.fps) = (20.0, 24.0);
    file.anims.push(clip);
    app.doc = Some(file);
    app.anim = Some(1);
    app.mode = Mode::Animate;
    let within = |ui: &mut egui::Ui, add: &mut dyn FnMut(&mut egui::Ui)| {
        ui.allocate_ui(vec2(ROOM, 200.0), |ui| add(ui));
    };
    let bar = height_at_1024(&mut app, |a, ui| within(ui, &mut |ui| a.timeline_bar(ui)));
    let button = theme::size::BAR.max(theme::size::TOOL_BUTTON_H);
    assert!(bar < button * 1.5, "{bar} is more than one row");
}
