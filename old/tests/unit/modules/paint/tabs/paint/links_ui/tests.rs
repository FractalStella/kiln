use super::super::slots::Slots;
use super::*;

/// The booklet of the pictures and the tests: a cover, pages of panels and a back cover, joined in order.
pub(in crate::modules::paint::tabs::paint) fn sample_book(paint: &mut Paint, cx: &mut TabCtx, inside: u32) -> Vec<u32> {
    const SIZE: (i32, i32) = (300, 424);
    let inks: [[u8; 3]; 5] = [[214, 74, 62], [64, 112, 158], [240, 190, 84], [70, 140, 104], [128, 84, 150]];
    let ids: Vec<u32> = (0..inside + 2)
        .map(|n| {
            let whole = n == 0 || n == inside + 1;
            let panels: &[[i32; 4]] = if whole {
                &[[0, 0, 300, 424], [40, 150, 220, 230]]
            } else if n % 2 == 0 {
                &[[20, 20, 260, 120], [20, 152, 124, 130], [156, 152, 124, 130], [20, 294, 260, 110]]
            } else {
                &[[20, 20, 124, 180], [156, 20, 124, 180], [20, 212, 260, 192]]
            };
            let mut px = vec![250u8; (SIZE.0 * SIZE.1 * 4) as usize];
            for (k, [x, y, w, h]) in panels.iter().enumerate() {
                let ink = inks[(n as usize + k) % inks.len()];
                for yy in *y..y + h {
                    for xx in *x..x + w {
                        let edge = !whole && (xx < x + 3 || yy < y + 3 || xx >= x + w - 3 || yy >= y + h - 3);
                        // A tone that gets darker downwards, so a picture that is upside down shows.
                        let shade = 1.0 - 0.45 * (yy - y) as f32 / *h as f32;
                        let c = if edge { [30, 24, 22] } else { ink.map(|v| (f32::from(v) * shade) as u8) };
                        let i = ((yy * SIZE.0 + xx) * 4) as usize;
                        px[i..i + 3].copy_from_slice(&c);
                    }
                }
            }
            px.chunks_exact_mut(4).for_each(|p| p[3] = 255);
            paint.add_tex(cx, &format!("Page {}", n + 1), SIZE.0, SIZE.1, px)
        })
        .collect();
    let links = &mut paint.joined.links;
    for pair in ids.windows(2) {
        links.connect(End::Canvas(pair[0]), End::Canvas(pair[1])).unwrap();
    }
    links.set_role(ids[0], Role::Cover);
    links.set_role(ids[ids.len() - 1], Role::BackCover);
    paint.board.board_on = true;
    ids
}

/// Paint as Kiln draws it: the first frame only takes the fonts, which are there from the next one.
pub(in crate::modules::paint::tabs::paint) fn paint_ui(ui: &mut egui::Ui, paint: &mut Paint, cx: &mut TabCtx) {
    if ui.ctx().cumulative_pass_nr() == 0 {
        crate::theme::apply(ui.ctx());
    } else {
        paint.ui(ui, cx);
    }
}

/// Where the first dot on that side is, and which way its wire leaves.
fn dot(paint: &Paint, end: End, way: Way) -> Option<(Pos2, egui::Vec2)> {
    paint.joined.dots.iter().find(|d| d.end == end && d.way == way).map(|d| (d.at, d.out))
}

fn picture_of(canvas: u32) -> Held {
    Held { end: End::Canvas(canvas), way: Way::Give, dot: Dot::Main }
}

struct Bench<'a> {
    h: egui_kittest::Harness<'a, (Paint, Shared)>,
}

/// Paint with two canvases that are not joined, on the board.
fn bench<'a>(gpu: &'a Gpu, rs: &'a egui_wgpu::RenderState) -> Bench<'a> {
    let (mut paint, mut shared) = (Paint::new(gpu, rs), Shared::default());
    let mut cx = TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 };
    for name in ["a", "b"] {
        paint.add_tex(&mut cx, name, 200, 300, vec![255; 200 * 300 * 4]);
    }
    paint.board.board_on = true;
    let h = egui_kittest::Harness::builder().with_size(vec2(1400.0, 900.0)).build_ui_state(
        |ui, (paint, shared): &mut (Paint, Shared)| paint_ui(ui, paint, &mut TabCtx { gpu, rs, shared, dt: 0.016 }),
        (paint, shared),
    );
    let mut b = Bench { h };
    b.h.run_steps(3);
    b
}

impl Bench<'_> {
    fn paint(&self) -> &Paint {
        &self.h.state().0
    }
    fn ids(&self) -> [u32; 2] {
        [self.paint().canvases.open[0], self.paint().canvases.open[1]]
    }
    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.h.hover_at(from);
        self.h.step();
        self.h.drag_at(from);
        self.h.step();
        for k in 1..=4 {
            self.h.hover_at(from.lerp(to, k as f32 / 4.0));
            self.h.step();
        }
        self.h.drop_at(to);
        self.h.run_steps(2);
    }

    /// `drag` with a pen: it leaves the tablet's reach as it lifts, so both arrive in one frame.
    fn pen_drag(&mut self, from: Pos2, to: Pos2) {
        self.h.hover_at(from);
        self.h.step();
        self.h.drag_at(from);
        self.h.step();
        for k in 1..=4 {
            self.h.hover_at(from.lerp(to, k as f32 / 4.0));
            self.h.step();
        }
        let lift =
            egui::Event::PointerButton { pos: to, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() };
        self.h.input_mut().events.extend([lift, egui::Event::PointerGone]);
        self.h.run_steps(2);
    }
}

#[test]
fn an_arrow_joins_two_canvases_and_comes_off_again() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut b = bench(&gpu, &rs);
    let [one, two] = b.ids();
    let (from, _) = dot(b.paint(), End::Canvas(one), Way::Out).unwrap();
    let (r, zoom) = (b.paint().board_rect(two).unwrap(), b.paint().view.zoom);
    let middle = b.paint().board_centre(r);
    b.drag(from, middle);
    assert_eq!(b.paint().joined.links.chain(two), [one, two]);
    assert_eq!(b.paint().page_label(two), "p. 2");
    let (into, _) = dot(b.paint(), End::Canvas(two), Way::In).unwrap();
    b.drag(into, middle + vec2(0.0, r.height() * zoom * 0.5 + 60.0));
    assert_eq!(b.paint().joined.links.chain(two), [two], "let go over nothing, the arrow is gone");
    assert!(b.paint().joined.drop.is_none(), "and no menu asks for a page");
}

#[test]
fn an_arrow_let_go_over_nothing_makes_a_page_there() {
    use egui_kittest::kittest::Queryable as _;
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut b = bench(&gpu, &rs);
    let [_, two] = b.ids();
    let (from, _) = dot(b.paint(), End::Canvas(two), Way::Out).unwrap();
    b.drag(from, from + vec2(60.0, 90.0));
    assert!(b.paint().joined.drop.is_some());
    b.h.get_by_label("New page").click();
    b.h.run_steps(3);
    let paint = b.paint();
    let new = paint.canvases.cur.unwrap();
    assert_ne!(new, two);
    assert_eq!(paint.joined.links.chain(two), [two, new]);
    assert!(paint.joined.drop.is_none());
    let (to, _) = dot(paint, End::Canvas(new), Way::In).unwrap();
    let (from, _) = dot(paint, End::Canvas(two), Way::Out).unwrap();
    assert!((to - from - vec2(60.0, 90.0)).length() < 3.0, "its pin is where the arrow was let go: {from:?} {to:?}");
    // The step is on the new canvas, which is the one in front.
    b.h.state_mut().0.wanted_history = Some(false);
    b.h.run_steps(2);
    assert_eq!(b.paint().joined.links.chain(two), [two]);
}

/// "Same size" once brought the picture along (QA-0288): it is blank, and the picture comes only when asked for.
#[test]
fn a_picture_let_go_over_nothing_makes_a_blank_canvas_or_one_with_it() {
    use egui_kittest::kittest::Queryable as _;
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    for (row, wired) in [("New canvas, same size", false), ("New canvas with this picture", true)] {
        let mut b = bench(&gpu, &rs);
        let [_, two] = b.ids();
        let menu = DropMenu { from: Some(picture_of(two)), at: pos2(500.0, 200.0), place: None, ready: false };
        b.h.state_mut().0.joined.drop = Some(menu);
        b.h.run_steps(3);
        b.h.get_by_label(row).click();
        b.h.run_steps(4);
        let paint = b.paint();
        let new = paint.canvases.cur.unwrap();
        assert_ne!(new, two, "{row}");
        assert_eq!(paint.board_rect(new).unwrap().size(), vec2(200.0, 300.0), "{row}");
        let from: Vec<End> = paint.joined.links.arrows.iter().filter(|a| a.to == End::Canvas(new)).map(|a| a.from).collect();
        assert_eq!(from, if wired { vec![End::Canvas(two)] } else { vec![] }, "{row}");
        let layers = paint.canvases.docs[&new].stack.list.len();
        assert_eq!(layers, 1 + usize::from(wired), "{row}");
    }
}

#[test]
fn a_pen_lifted_over_empty_space_opens_the_menu() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut b = bench(&gpu, &rs);
    let [one, _] = b.ids();
    let (from, out) = dot(b.paint(), End::Canvas(one), Way::Out).unwrap();
    b.pen_drag(from, from + out * 40.0 + vec2(0.0, -120.0));
    assert!(b.paint().joined.drop.is_some(), "the menu of what to make at the wire's end");
}

/// The picture dot goes to the first dot that fits and is free, or to the one it is let go on, and nowhere else.
#[test]
fn a_wire_goes_to_the_dot_it_is_let_go_on() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut b = bench(&gpu, &rs);
    let [one, two] = b.ids();
    let paint = &mut b.h.state_mut().0;
    let links = &mut paint.joined.links;
    let (palette, recolour) = (links.add_node(Kind::Palette, [0, 500], 100), links.add_node(Kind::Recolour, [200, 500], 100));
    let to = |paint: &Paint, held: Held, end: End, dot: Option<Dot>| paint.wire_to(held, end, dot).map(|a| a.into);
    let colours = Held { end: End::Node(palette), way: Way::Out, dot: Dot::Main };
    assert_eq!(to(paint, picture_of(one), End::Node(recolour), None), Ok(Dot::Main));
    assert_eq!(to(paint, colours, End::Node(recolour), None), Ok(Dot::nth(1)));
    assert!(to(paint, colours, End::Node(recolour), Some(Dot::Main)).is_err(), "colours do not go into a picture dot");
    assert_eq!(to(paint, picture_of(one), End::Canvas(two), None), Ok(Dot::NEW_LAYER));
    assert_eq!(to(paint, colours, End::Canvas(two), None), Ok(Dot::Palette));
    assert_eq!(to(paint, colours, End::Canvas(two), Some(Dot::NEW_LAYER)), Ok(Dot::Palette), "colours are no layer");
    let page = Held { way: Way::Out, ..picture_of(one) };
    assert_eq!(to(paint, page, End::Canvas(two), None), Ok(Dot::Main));
    assert!(to(paint, page, End::Node(palette), None).is_err(), "a pin only says which page is next");
    // A refusal says why, and what to do instead.
    let mask = Held { end: End::Node(paint.joined.links.add_node(Kind::LightMask, [400, 500], 100)), ..colours };
    let why = to(paint, mask, End::Canvas(two), None).unwrap_err();
    assert!(why.ends_with("join this to a node instead"), "{why}");
    let why = to(paint, colours, End::Node(recolour), Some(Dot::Main)).unwrap_err();
    assert_eq!(why, "That dot does not take a palette: drop the wire on the node itself");
}

/// A page put in between moves the pages after it on, so no canvas lies on another.
#[test]
fn a_page_added_from_a_socket_makes_its_own_room() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    for rtl in [false, true] {
        let mut b = bench(&gpu, &rs);
        let [one, two] = b.ids();
        let (paint, shared) = b.h.state_mut();
        paint.joined.links.right_to_left = rtl;
        let (from, to) = if rtl { (two, one) } else { (one, two) };
        paint.joined.links.connect(End::Canvas(from), End::Canvas(to)).unwrap();
        let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared, dt: 0.016 };
        paint.add_page(&mut cx, from, Way::Out, Role::Double, None);
        paint.place_on_board(&cx);
        let new = paint.canvases.cur.unwrap();
        assert_eq!(paint.joined.links.chain(from), [from, new, to]);
        let rects = paint.board.board_rects.clone();
        assert_eq!(paint.board_rect(new).unwrap().width(), 400.0, "a double page is two pages wide");
        for (n, (id, r)) in rects.iter().enumerate() {
            assert!(rects[n + 1..].iter().all(|(_, o)| !o.intersects(*r)), "canvas {id} lies on another: {rects:?}");
        }
    }
}

#[test]
fn joining_undoes_as_one_step_and_a_file_keeps_it() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut b = bench(&gpu, &rs);
    let [one, two] = b.ids();
    b.h.state_mut().0.joined.edit().connect(End::Canvas(one), End::Canvas(two)).unwrap();
    b.h.step();
    let (paint, _) = b.h.state();
    let saved: Saved = serde_json::from_value(serde_json::to_value(paint.saved()).unwrap()).unwrap();
    assert_eq!(saved.links, paint.joined.links);
    b.h.state_mut().0.wanted_history = Some(false);
    b.h.run_steps(2);
    assert_eq!(b.paint().joined.links.chain(one), [one]);
    b.h.state_mut().0.wanted_history = Some(true);
    b.h.run_steps(2);
    assert_eq!(b.paint().joined.links.chain(one), [one, two]);
}

#[test]
fn a_canvas_made_from_another_goes_on_with_its_name() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut b = bench(&gpu, &rs);
    let [one, _] = b.ids();
    let (paint, shared) = b.h.state_mut();
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared, dt: 0.016 };
    let mut made = |from: u32, role: Role| {
        paint.add_page(&mut cx, from, Way::Out, role, None);
        let new = paint.canvases.cur.unwrap();
        (new, cx.shared.texture(new).unwrap().name.clone())
    };
    let (second, name) = made(one, Role::Page);
    assert_eq!(name, "a 2");
    assert_eq!(made(second, Role::Double).1, "a 3");
    let (cover, name) = made(second, Role::Cover);
    assert_eq!(name, "a cover");
    assert_eq!(made(cover, Role::Page).1, "a 4", "a page after the cover is one of the pages");
    assert_eq!(made(one, Role::BackCover).1, "a back cover");
}

/// A blank canvas asked for beside a page that has a next one is no page between them.
#[test]
fn a_blank_canvas_moves_no_page() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut b = bench(&gpu, &rs);
    let [one, two] = b.ids();
    let (paint, shared) = b.h.state_mut();
    paint.joined.links.connect(End::Canvas(one), End::Canvas(two)).unwrap();
    let before = [one, two].map(|id| paint.board.board_pos[&id]);
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared, dt: 0.016 };
    paint.add_canvas(&mut cx, picture_of(one), None, true);
    paint.place_on_board(&cx);
    let new = paint.canvases.cur.unwrap();
    assert_eq!([one, two].map(|id| paint.board.board_pos[&id]), before);
    let (_, at) = *paint.board.board_rects.iter().find(|(id, _)| *id == new).unwrap();
    assert!(paint.board.board_rects.iter().all(|(id, r)| *id == new || !r.intersects(at)));
}

/// What a node makes of nothing has no canvas to be named after.
#[test]
fn a_canvas_of_a_generated_picture_is_called_what_its_node_is() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut b = bench(&gpu, &rs);
    let (paint, shared) = b.h.state_mut();
    let node = End::Node(paint.joined.links.add_node(Kind::Generate, [0, 500], 100));
    let cx = TabCtx { gpu: &gpu, rs: &rs, shared, dt: 0.016 };
    assert_eq!(paint.name_after(&cx, node, 0, Role::Page), paint.end_name(node, &cx));
}

/// Every letter of a note would else be a step, and push the canvas's strokes out of its history.
#[test]
fn a_note_is_one_undo_step_however_long() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut b = bench(&gpu, &rs);
    let [_, two] = b.ids();
    let note = nodes::GROUPS.iter().flat_map(|g| g.offers).find(|o| o.kind() == Kind::Note).unwrap();
    b.h.state_mut().0.add_node(note, picture_of(two), None);
    b.h.run_steps(3);
    for letter in ["r", "a", "i", "n"] {
        b.h.event(egui::Event::Text(letter.into()));
        b.h.step();
    }
    assert_eq!(b.paint().joined.links.nodes[0].text, "rain");
    b.h.state_mut().0.joined.writing = None;
    b.h.run_steps(2);
    let (done, _) = b.paint().canvases.docs[&two].stack.steps();
    assert_eq!(done.len(), 1);
}

#[test]
#[ignore = "screenshots: tools/shots.sh"]
fn shots_paint_story() {
    crate::test_support::shots::window("paint_story", |gpu, rs| {
        let (mut paint, mut shared) = (Paint::new(gpu, rs), Shared::default());
        let ids = sample_book(&mut paint, &mut TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 }, 2);
        let links = &mut paint.joined.links;
        let mut put = |kind: Kind, x: i32, y: i32| links.add_node(kind, [x, y], 210);
        let [filter, palette, recolour] = [put(Kind::Filter, 0, 560), put(Kind::Palette, 300, 560), put(Kind::Recolour, 600, 560)];
        let [light, file, book] = [put(Kind::LightMask, 0, 1140), put(Kind::File, 900, 560), put(Kind::Booklet, 900, 1140)];
        let list = put(Kind::Layers, 1200, 560);
        for (from, to) in [(0, filter), (0, light), (1, palette), (2, palette), (2, recolour), (3, book)] {
            links.connect(End::Canvas(ids[from]), End::Node(to)).unwrap();
        }
        links.connect(End::Node(palette), End::Node(recolour)).unwrap();
        links.connect(End::Node(recolour), End::Node(file)).unwrap();
        links.join(Arrow { into: Dot::nth(1), ..Arrow::new(End::Node(light), End::Node(filter)) }).unwrap();
        // Two of its pages in a canvas of their own, one of them only a guide.
        let mut cx = TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 };
        let poster = paint.add_tex(&mut cx, "Poster", 640, 424, vec![255; 640 * 424 * 4]);
        let doc = paint.load_doc(&cx, poster).unwrap();
        paint.canvases.docs.insert(poster, doc);
        for (id, x) in [(ids[1], -150.0), (ids[0], 150.0)] {
            paint.wire_into(&cx, &mut None, Arrow { into: Dot::NEW_LAYER, ..Arrow::new(End::Canvas(id), End::Canvas(poster)) });
            let d = paint.canvases.docs.get_mut(&poster).unwrap();
            d.stack.place_linked(&mut d.buf, |l| l.place(|(px, py)| (px + x, py)));
            if x < 0.0 {
                d.stack.turn_guide();
            }
            d.stack.list[d.stack.active].gives = true;
        }
        paint.joined.links.connect(End::Canvas(poster), End::Node(list)).unwrap();
        move |ui, gpu, rs| drawn(&mut paint, ui, &mut TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 })
    });
}

/// Draws Paint and gives the nodes' workers time, so the pictures show what they made.
pub(in crate::modules::paint::tabs::paint) fn drawn(paint: &mut Paint, ui: &mut egui::Ui, cx: &mut TabCtx) {
    paint.ui(ui, cx);
    std::thread::sleep(std::time::Duration::from_millis(250));
}

/// A row of nodes, `kinds` of them, large enough for their settings.
fn shot_nodes(name: &str, kinds: &[Kind]) {
    const WIDE: i32 = 256;
    const STEP: i32 = 290;
    const TOP: i32 = 1200;
    const ZOOM: f32 = 1.0;
    crate::test_support::shots::window(name, |gpu, rs| {
        let (mut paint, mut shared) = (Paint::new(gpu, rs), Shared::default());
        let ids = sample_book(&mut paint, &mut TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 }, 2);
        let links = &mut paint.joined.links;
        // What gives the others colours, masks and frames stands out of the picture.
        let [palette, light, slice] = [Kind::Palette, Kind::LightMask, Kind::Slice].map(|k| {
            let id = links.add_node(k, [links.nodes.len() as i32 * STEP, 560], WIDE);
            links.connect(End::Canvas(ids[1]), End::Node(id)).unwrap();
            id
        });
        links.node_mut(slice).unwrap().values = vec![150.0, 140.0];
        let yes = links.add_node(Kind::YesNo, [links.nodes.len() as i32 * STEP, 560], WIDE);
        for (n, kind) in kinds.iter().enumerate() {
            let id = links.add_node(*kind, [n as i32 * STEP, TOP], WIDE);
            for (n, takes) in kind.takes().iter().enumerate() {
                let into = takes.dot(n);
                let (from, out) = match takes.what[0] {
                    Carries::Page => (End::Canvas(ids[3]), Dot::Main),
                    Carries::Colours => (End::Node(palette), Dot::Main),
                    Carries::Mask => (End::Node(light), Dot::nth(n % 3)),
                    Carries::Frames => (End::Node(slice), Dot::Main),
                    Carries::Truth => (End::Node(yes), Dot::Main),
                    _ => (End::Canvas(ids[(n + 1) % 3]), Dot::Main),
                };
                links.join(Arrow { from, out, to: End::Node(id), into, guide: false }).unwrap();
            }
        }
        let first = links.nodes.iter().find(|n| n.at[1] == TOP).unwrap().clone();
        move |ui, gpu, rs| {
            drawn(&mut paint, ui, &mut TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 });
            // Once it has fitted the board, the row in place of all of it.
            paint.view.zoom = ZOOM;
            let corner = paint.view.canvas_rect.min + vec2(24.0, 40.0);
            paint.view.pan += corner - paint.node_rect(&first).min;
        }
    });
}

#[test]
#[ignore = "screenshots: tools/shots.sh"]
fn shots_paint_nodes() {
    const ROW: usize = 4;
    let kinds: Vec<Kind> = Kind::all().collect();
    for (n, row) in kinds.chunks(ROW).enumerate() {
        shot_nodes(&format!("paint_nodes_{}", n + 1), row);
    }
}

/// A design in two variations: one node picks Day or Night, and a switch, a colour and a part that is left out follow.
#[test]
#[ignore = "screenshots: tools/shots.sh"]
fn shots_paint_variations() {
    const WIDE: i32 = 256;
    const STEP: i32 = 320;
    const TOP: i32 = 1200;
    const BELOW: i32 = 460;
    for (name, picked) in [("day", 0.0), ("night", 1.0)] {
        crate::test_support::shots::window(&format!("paint_variations_{name}"), |gpu, rs| {
            let (mut paint, mut shared) = (Paint::new(gpu, rs), Shared::default());
            let ids = sample_book(&mut paint, &mut TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 }, 2);
            let links = &mut paint.joined.links;
            let mut add = |kind: Kind, across: i32, down: i32| links.add_node(kind, [across * STEP, TOP + down], WIDE);
            let names = add(Kind::Variations, 0, 0);
            let switch = add(Kind::Switch, 1, 0);
            let part = add(Kind::IfPicture, 2, 0);
            let colour = add(Kind::IfColour, 1, BELOW);
            let solid = add(Kind::Solid, 2, BELOW);
            let n = links.node_mut(names).unwrap();
            n.text = "Day, Night".into();
            n.set(0, picked);
            let mut join = |from: End, out: Dot, to: u32, into: Dot| {
                links.join(Arrow { from, out, to: End::Node(to), into, guide: false }).unwrap();
            };
            join(End::Canvas(ids[1]), Dot::Main, switch, Dot::Main);
            join(End::Canvas(ids[2]), Dot::Main, switch, Dot::Main);
            join(End::Node(names), Dot::Main, switch, Dot::Set(0));
            join(End::Canvas(ids[1]), Dot::Main, part, Dot::Main);
            join(End::Node(names), Dot::Slot(1), part, Dot::Set(0));
            join(End::Node(names), Dot::Slot(1), colour, Dot::Set(0));
            join(End::Node(colour), Dot::Main, solid, Dot::Set(0));
            let first = links.node(names).unwrap().clone();
            move |ui, gpu, rs| {
                drawn(&mut paint, ui, &mut TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 });
                paint.view.zoom = 1.0;
                let corner = paint.view.canvas_rect.min + vec2(24.0, 40.0);
                paint.view.pan += corner - paint.node_rect(&first).min;
            }
        });
    }
}

/// Palette swap and Index colours with only a picture: their own colours, one of them changed.
#[test]
#[ignore = "screenshots: tools/shots.sh"]
fn shots_paint_own_colours() {
    const WIDE: i32 = 256;
    const STEP: i32 = 290;
    const TOP: i32 = 1200;
    const CHANGED: [u8; 3] = [255, 0, 51];
    crate::test_support::shots::window("paint_own_colours", |gpu, rs| {
        let (mut paint, mut shared) = (Paint::new(gpu, rs), Shared::default());
        let ids = sample_book(&mut paint, &mut TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 }, 2);
        let links = &mut paint.joined.links;
        let nodes = [(Kind::Recolour, 2.0), (Kind::Index, 16.0)].map(|(kind, set)| {
            let id = links.add_node(kind, [links.nodes.len() as i32 * STEP, TOP], WIDE);
            links.node_mut(id).unwrap().set(0, set);
            links.connect(End::Canvas(ids[1]), End::Node(id)).unwrap();
            id
        });
        move |ui, gpu, rs| {
            drawn(&mut paint, ui, &mut TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 });
            for id in nodes {
                let node = paint.joined.links.node(id).unwrap().clone();
                if node.slots.is_none()
                    && let Some(to) = paint.joined.nodes.slots(&node).and_then(|s| s.with_colour(0, CHANGED))
                {
                    paint.joined.links.node_mut(id).unwrap().hold(to);
                }
            }
            paint.view.zoom = 1.0;
            let first = paint.joined.links.node(nodes[0]).unwrap().clone();
            let corner = paint.view.canvas_rect.min + vec2(24.0, 40.0);
            paint.view.pan += corner - paint.node_rect(&first).min;
        }
    });
}

/// Templates put on a page of the booklet, each with its picture worked out.
#[test]
#[ignore = "screenshots: tools/shots.sh"]
fn shots_paint_templates() {
    const WIDE: i32 = 150;
    const HIGH: i32 = 620;
    crate::test_support::shots::window("paint_templates", |gpu, rs| {
        let (mut paint, mut shared) = (Paint::new(gpu, rs), Shared::default());
        let ids = sample_book(&mut paint, &mut TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 }, 2);
        for (row, name) in ["Night scene", "Comic print", "Three colour versions"].into_iter().enumerate() {
            let t = templates::ready().iter().find(|r| r.template().name == name).unwrap().template();
            let links = &mut paint.joined.links;
            let at = [(row / 2) as i32 * 900, 700 + (row % 2) as i32 * HIGH];
            let new = links.put_template(t, at, WIDE);
            for (id, dot) in t.takes(&[Carries::Picture]) {
                links.join(Arrow { into: dot, ..Arrow::new(End::Canvas(ids[1]), End::Node(new[&id])) }).unwrap();
            }
        }
        move |ui, gpu, rs| {
            drawn(&mut paint, ui, &mut TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 });
            paint.view.zoom = 0.75;
            let first = paint.joined.links.nodes[0].clone();
            let corner = paint.view.canvas_rect.min + vec2(40.0, 60.0);
            paint.view.pan += corner - paint.node_rect(&first).min;
        }
    });
}

/// The menu that adds a node, as a wire from a canvas's picture opens it: its groups, one of them open, and a search.
#[test]
#[ignore = "screenshots: tools/shots.sh"]
fn shots_paint_node_menu() {
    use crate::test_support::shots::{Driver, SIZES, dir, gpu};
    let (gpu, rs) = gpu();
    for size in SIZES {
        let Some(dir) = dir(size) else { return };
        for (name, group, words) in [
            ("groups", "", ""),
            ("templates", "Templates", ""),
            ("colour", "Colour and light", ""),
            ("effects", "Effects", ""),
            ("make", "Make a picture", ""),
            ("masks", "Masks", ""),
            ("logic", "Variations and logic", ""),
            ("search", "", "gradient"),
        ] {
            let (mut paint, mut shared) = (Paint::new(&gpu, &rs), Shared::default());
            let ids = sample_book(&mut paint, &mut TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 }, 2);
            let from = Held { end: End::Canvas(ids[1]), way: Way::Give, dot: Dot::Main };
            let mut driver = Driver::themed(&rs, size);
            let mut frame = |ui: &mut egui::Ui| {
                let at = pos2(size.0 as f32 * 0.2, size.1 as f32 * 0.25);
                paint.joined.drop.get_or_insert(DropMenu { from: Some(from), at, place: None, ready: false });
                paint.ui(ui, &mut TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 });
            };
            driver.run(8, vec![], &mut frame);
            if !words.is_empty() {
                driver.run(8, vec![egui::Event::Text(words.into())], &mut frame);
            }
            if !group.is_empty() {
                let row = driver.nodes().into_iter().find(|n| n.label == group).expect("the group is in the menu").rect;
                driver.hover(row.center(), &mut frame);
                driver.run(30, vec![], &mut frame);
            }
            driver.save(&dir.join(format!("window_paint_node_menu_{name}.png")));
        }
    }
}

/// Nodes with their preview shown and put away (the eye in the title), and the menu of a right-click on the empty board.
#[test]
#[ignore = "screenshots: tools/shots.sh"]
fn shots_paint_board_menu() {
    use crate::test_support::shots::{Driver, SIZES, dir, gpu};
    const WIDE: i32 = 256;
    const STEP: i32 = 290;
    const TOP: i32 = 1200;
    let (gpu, rs) = gpu();
    for size in SIZES {
        let Some(dir) = dir(size) else { return };
        let (mut paint, mut shared) = (Paint::new(&gpu, &rs), Shared::default());
        let ids = sample_book(&mut paint, &mut TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 }, 2);
        let links = &mut paint.joined.links;
        let [flats, _, note] =
            [(Kind::Flats, 0), (Kind::Recolour, 1), (Kind::Note, 2)].map(|(kind, n)| links.add_node(kind, [n * STEP, TOP], WIDE));
        links.connect(End::Canvas(ids[1]), End::Node(flats)).unwrap();
        links.node_mut(note).unwrap().text = "Flats go under the lines. The hair keeps its own colour on every page.".into();
        let first = links.node(flats).unwrap().clone();
        links.nodes.iter_mut().filter(|n| n.kind == Kind::Recolour).for_each(|n| n.folded = true);
        let mut driver = Driver::themed(&rs, size);
        let mut place = true;
        let mut menu = false;
        for _ in 0..2 {
            let mut frame = |ui: &mut egui::Ui| {
                if menu {
                    let at = pos2(size.0 as f32 * 0.35, size.1 as f32 * 0.55);
                    paint.joined.drop.get_or_insert(DropMenu { from: None, at, place: None, ready: false });
                }
                drawn(&mut paint, ui, &mut TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 });
                // Once it has fitted the board, the nodes in place of all of it.
                if std::mem::take(&mut place) {
                    paint.view.zoom = 1.0;
                    let corner = paint.view.canvas_rect.min + vec2(24.0, 40.0);
                    paint.view.pan += corner - paint.node_rect(&first).min;
                }
            };
            driver.run(8, vec![], &mut frame);
            let name = if menu { "menu" } else { "eyes" };
            driver.save(&dir.join(format!("window_paint_board_{name}.png")));
            menu = true;
        }
    }
}

/// Two sprites on one Palette node, then the same after two of its colours changed.
#[test]
#[ignore = "screenshots: tools/shots.sh"]
fn shots_paint_indexed() {
    // A sprite of 16 pixels a side, each drawn as a square of this many.
    const DOT: i32 = 16;
    const SIDE: i32 = 16 * DOT;
    const INKS: [[u8; 3]; 4] = [[38, 43, 68], [190, 74, 47], [254, 174, 52], [234, 212, 170]];
    const NEW: [[u8; 3]; 4] = [[38, 43, 68], [0, 135, 81], [99, 199, 77], [234, 212, 170]];
    let sprite = |ink: fn(i32, i32) -> usize| -> Vec<u8> {
        let at = |k: i32| ink(k % SIDE / DOT - 8, k / SIDE / DOT - 8);
        (0..SIDE * SIDE).map(|k| INKS[at(k)]).flat_map(|[r, g, b]| [r, g, b, 255]).collect()
    };
    for (name, colours) in [("paint_indexed", INKS), ("paint_indexed_changed", NEW)] {
        crate::test_support::shots::window(name, |gpu, rs| {
            let (mut paint, mut shared) = (Paint::new(gpu, rs), Shared::default());
            let mut cx = TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 };
            let ball = sprite(|x, y| match x * x + y * y {
                0..16 => 2,
                16..36 => 1,
                36..49 => 0,
                _ => 3,
            });
            let bricks = sprite(|x, y| match (x + (y.div_euclid(4) & 1) * 4).rem_euclid(8) {
                _ if y % 4 == 0 => 0,
                0 => 0,
                _ => 1 + usize::from(y.rem_euclid(4) == 1),
            });
            let ids = [("Ball", ball), ("Bricks", bricks)].map(|(name, px)| paint.add_tex(&mut cx, name, SIDE, SIDE, px));
            paint.board.board_on = true;
            let node = paint.joined.links.add_node(Kind::Palette, [140, 380], SIDE);
            paint.joined.links.node_mut(node).unwrap().hold(Slots::of(&INKS));
            for id in ids {
                paint.joined.wanted.push(Want::Link(Arrow { into: Dot::Palette, ..Arrow::new(End::Node(node), End::Canvas(id)) }));
            }
            paint.show_panel("palettes");
            move |ui, gpu, rs| {
                drawn(&mut paint, ui, &mut TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 });
                // Both canvases are on it: now its colours change.
                let node = paint.joined.links.node(node).cloned().unwrap();
                if paint.joined.links.arrows.len() == 2 && node.slots.as_ref().is_some_and(|h| h.colours != colours) {
                    let slots = Slots::of(&INKS).placed(&colours).unwrap();
                    paint.joined.links.node_mut(node.id).unwrap().hold(slots);
                }
            }
        });
    }
}
