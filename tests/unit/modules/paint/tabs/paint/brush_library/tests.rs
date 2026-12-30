use super::*;

#[test]
fn every_built_in_brush_has_one_kind_and_every_pack_brush_one_pack() {
    let shelf = library::Shelf::default();
    let mine = HashSet::new();
    let [ways, packs, kinds] = categories();
    for b in kiln::builtins() {
        let count = |block: &[Category]| block.iter().filter(|c| in_category(b, **c, &shelf, &mine)).count();
        assert_eq!(count(&ways), 1, "{} is under All brushes only", b.name);
        assert_eq!(count(&packs), usize::from(!b.pack.is_empty()), "{}: packs", b.name);
        assert_eq!(count(&kinds), 1, "{}: kinds", b.name);
    }
    for c in packs.iter().chain(&kinds) {
        assert!(kiln::builtins().iter().any(|b| in_category(b, *c, &shelf, &mine)), "{} is empty", c.name());
    }
}

#[test]
fn one_of_mine_shows_under_mine_not_under_its_group_and_a_star_adds_favourites() {
    let b = Brush { uuid: "mine-1".into(), group: "Ink".into(), ..Brush::default() };
    let mut shelf = library::Shelf::default();
    let mine: HashSet<String> = ["mine-1".to_string()].into();
    assert!(in_category(&b, Category::Mine, &shelf, &mine));
    assert!(!in_category(&b, Category::Group("Ink"), &shelf, &mine));
    assert!(!in_category(&b, Category::Favourites, &shelf, &mine));
    shelf.toggle_favourite("mine-1");
    assert!(in_category(&b, Category::Favourites, &shelf, &mine));
}

/// Presses and lets go on a brush tile in a real egui pass, after hovering it for `rest` seconds first (a pen rests
/// over a tile before it taps; long enough and the tile's tooltip is open). True when the tile asked to pick its brush.
fn tile_picks_after(rest: f32) -> bool {
    use egui_kittest::Harness;
    let picked = std::rc::Rc::new(std::cell::Cell::new(false));
    let seen = picked.clone();
    let brush = kiln::default_brush();
    let mut h = Harness::builder().with_size(vec2(320.0, 200.0)).with_step_dt(0.05).build_ui(move |ui| {
        crate::theme::apply(ui.ctx());
        let (rect, r) = ui.allocate_exact_size(vec2(280.0, size::ROW_TALL), Sense::click_and_drag());
        if matches!(tile(ui, rect, &r, &brush, None, false, false, ListMode::Names), Some(Act::Pick(_))) {
            seen.set(true);
        }
    });
    let at = egui::pos2(60.0, 14.0);
    h.event(egui::Event::PointerMoved(at));
    h.run_steps(1 + (rest / 0.05) as usize);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
        h.run_steps(2);
    }
    picked.get()
}

/// QA-0254: a tap on a brush tile picks its brush, also once the pointer rested on it long enough to open its tip.
#[test]
fn a_tap_on_a_brush_tile_picks_it_even_with_its_tip_open() {
    assert!(tile_picks_after(0.0), "a quick click on a tile picks its brush");
    assert!(tile_picks_after(2.0), "a tap after resting on the tile (its tooltip open) picks its brush");
}

/// The star of a brush in the whole Brushes dock, pressed with the pointer as the user does.
#[test]
fn a_press_on_a_star_in_the_brushes_dock_makes_the_brush_a_favourite() {
    use super::super::blanks::tests::bench;
    use egui_kittest::kittest::Queryable as _;
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut h = bench(&gpu, &rs);
    h.state_mut().0.show_panel("brushes");
    h.run_steps(4);
    let at = h.get_all_by_label("Star").next().expect("a star in the dock").rect().center();
    for n in h.get_all_by_label("Star") {
        eprintln!("DBG star {:?}", n.rect());
    }
    eprintln!("DBG at {at:?} mode {:?}", crate::ui::list_view::ListMode::default());
    let before = h.state().0.brushes.brush_shelf.favourites.len();
    h.event(egui::Event::PointerMoved(at));
    h.run_steps(2);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
        h.run_steps(2);
    }
    eprintln!("DBG end before={before} after={:?}", h.state().0.brushes.brush_shelf.favourites);
    panic!("DBG show the output");
}

#[test]
fn a_press_on_a_star_of_one_tile_stars_it() {
    use egui_kittest::Harness;
    let brush = kiln::default_brush();
    let mut h = Harness::builder().with_size(vec2(320.0, 200.0)).with_step_dt(0.05).build_ui(move |ui| {
        crate::theme::apply(ui.ctx());
        let (rect, r) = ui.allocate_exact_size(vec2(280.0, size::ROW_TALL), Sense::click_and_drag());
        let got = matches!(tile(ui, rect, &r, &brush, None, false, false, ListMode::Strokes), Some(Act::Star(_)));
        if got {
            eprintln!("DBG one tile starred");
        }
    });
    h.run_steps(2);
    use egui_kittest::kittest::Queryable as _;
    let at = h.get_by_label("Star").rect().center();
    h.event(egui::Event::PointerMoved(at));
    h.run_steps(2);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
        h.run_steps(2);
    }
    panic!("DBG show the output");
}
