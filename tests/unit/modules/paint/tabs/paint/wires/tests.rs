use super::super::dots::Carries;
use super::super::layers::LayerKind;
use super::super::nodes::Kind;
use super::*;

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const WHITE: [u8; 4] = [255; 4];
const SIDE: i32 = 16;

struct Bench {
    gpu: Gpu,
    rs: egui_wgpu::RenderState,
    paint: Paint,
    shared: Shared,
}

fn filled(c: [u8; 4]) -> Vec<u8> {
    c.repeat((SIDE * SIDE) as usize)
}

impl Bench {
    /// A canvas of each colour, on the board.
    fn new(colours: &[[u8; 4]]) -> (Bench, Vec<u32>) {
        let (gpu, rs) = crate::shell::dogfood::headless_rs();
        let (mut paint, mut shared) = (Paint::new(&gpu, &rs), Shared::default());
        paint.board.board_on = true;
        let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
        let ids = colours.iter().enumerate().map(|(n, c)| paint.add_tex(&mut cx, &format!("c{n}"), SIDE, SIDE, filled(*c))).collect();
        let mut b = Bench { gpu, rs, paint, shared };
        b.frames(1);
        (b, ids)
    }
    /// What Paint does at the start of a frame, with every stroke long over.
    fn frames(&mut self, n: usize) {
        for _ in 0..n {
            let mut cx = TabCtx { gpu: &self.gpu, rs: &self.rs, shared: &mut self.shared, dt: 0.016 };
            for d in self.paint.canvases.docs.values() {
                d.push_at.set(d.push_at.get().and_then(|t| t.checked_sub(PUBLISH_DELAY)));
            }
            if let Some(d) = self.paint.sync(&mut cx) {
                self.paint.canvases.docs.insert(d.id, d);
            }
        }
    }
    /// Lets the nodes work until `done`.
    fn until(&mut self, done: impl Fn(&mut Bench) -> bool) {
        const TRIES: usize = 400;
        let ctx = egui::Context::default();
        for _ in 0..TRIES {
            let cx = TabCtx { gpu: &self.gpu, rs: &self.rs, shared: &mut self.shared, dt: 0.016 };
            self.paint.refresh_nodes(&ctx, &cx);
            self.frames(1);
            if done(self) {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("the nodes did not get there");
    }
    /// A node that inverts, with canvas `from` wired to it.
    fn invert(&mut self, kind: Kind, from: Option<u32>) -> u32 {
        let links = &mut self.paint.joined.links;
        let id = links.add_node(kind, [0, 0], 100);
        self.adjust(id, adjust::Kind::Invert);
        if let Some(from) = from {
            self.paint.joined.links.connect(End::Canvas(from), End::Node(id)).unwrap();
        }
        id
    }
    fn adjust(&mut self, node: u32, kind: adjust::Kind) {
        let node = self.paint.joined.links.node_mut(node).unwrap();
        node.adjust = Some(nodes::Adjust { kind, params: adjust::Params::default() });
    }
    /// Asks for a wire as the board does, which waits for the node's work.
    fn want(&mut self, a: Arrow) {
        self.paint.joined.wanted.push(links_ui::Want::Link(a));
        self.until(|b| {
            let mut cx = TabCtx { gpu: &b.gpu, rs: &b.rs, shared: &mut b.shared, dt: 0.016 };
            b.paint.run_links(&mut cx, &mut None);
            b.paint.joined.wanted.is_empty()
        });
    }
    fn wire(&mut self, from: u32, to: u32) {
        self.wire_from(End::Canvas(from), Dot::Main, to);
    }
    fn wire_from(&mut self, from: End, out: Dot, to: u32) {
        let a = Arrow { out, into: Dot::NEW_LAYER, ..Arrow::new(from, End::Canvas(to)) };
        let cx = TabCtx { gpu: &self.gpu, rs: &self.rs, shared: &mut self.shared, dt: 0.016 };
        self.paint.wire_into(&cx, &mut None, a);
        self.frames(3);
    }
    fn doc(&mut self, id: u32) -> &mut Doc {
        self.paint.canvases.docs.get_mut(&id).unwrap()
    }
    fn fill(&mut self, id: u32, c: [u8; 4]) {
        let d = self.doc(id);
        d.buf.replace_all(SIDE, SIDE, filled(c));
        d.stack.wrote();
        d.stale = Some(d.buf.full());
        Paint::mark_changed(d);
        self.frames(4);
    }
    /// The first pixel others see of a canvas.
    fn seen(&self, id: u32) -> [u8; 4] {
        self.shared.texture(id).unwrap().rgba[..4].try_into().unwrap()
    }
    fn kind(&mut self, id: u32) -> LayerKind {
        let s = &self.doc(id).stack;
        s.list[s.active].kind()
    }
}

#[test]
fn what_is_painted_shows_down_the_line_without_an_undo_step() {
    let (mut b, ids) = Bench::new(&[RED, WHITE, WHITE]);
    b.wire(ids[0], ids[1]);
    b.wire(ids[1], ids[2]);
    assert_eq!([b.seen(ids[1]), b.seen(ids[2])], [RED, RED]);
    assert!(b.kind(ids[1]) == LayerKind::Linked);
    let steps = b.doc(ids[1]).stack.steps().0.len();
    b.fill(ids[0], BLUE);
    assert_eq!([b.seen(ids[1]), b.seen(ids[2])], [BLUE, BLUE]);
    assert_eq!(b.doc(ids[1]).stack.steps().0.len(), steps);
}

#[test]
fn a_canvas_that_is_closed_gets_the_new_picture_too() {
    let (mut b, ids) = Bench::new(&[RED, WHITE]);
    b.wire(ids[0], ids[1]);
    b.paint.select_tex(ids[0]);
    b.paint.canvases.open.retain(|id| *id != ids[1]);
    let d = b.paint.canvases.docs.remove(&ids[1]).unwrap();
    let kept = Paint::save_stack(&b.paint.canvases.pngs, &d.stack, &d.buf, None).unwrap().unwrap();
    b.paint.canvases.kept.insert(ids[1], kept);
    b.frames(1);
    b.fill(ids[0], BLUE);
    b.frames(2);
    assert_eq!(b.seen(ids[1]), BLUE);
}

#[test]
fn a_guide_is_passed_on_to_nothing() {
    let (mut b, ids) = Bench::new(&[RED, WHITE]);
    b.wire(ids[0], ids[1]);
    let mut d = b.paint.canvases.docs.remove(&ids[1]).unwrap();
    b.paint.turn_guide(&mut d);
    b.paint.canvases.docs.insert(ids[1], d);
    b.frames(3);
    assert_eq!(b.seen(ids[1]), WHITE);
    assert!(b.paint.joined.links.arrows[0].guide);
}

#[test]
fn a_cut_wire_takes_its_layer_and_undo_brings_both_back() {
    let (mut b, ids) = Bench::new(&[RED, WHITE]);
    b.wire(ids[0], ids[1]);
    let Dot::Layer(uid) = b.paint.joined.links.arrows[0].into else { panic!("a wire into a canvas goes to a layer") };
    let cx = TabCtx { gpu: &b.gpu, rs: &b.rs, shared: &mut b.shared, dt: 0.016 };
    b.paint.unwire(&cx, &mut None, ids[1], Dot::Layer(uid));
    b.frames(1);
    assert!(b.paint.joined.links.arrows.is_empty());
    assert!(b.doc(ids[1]).stack.list.iter().all(|l| l.uid != uid && l.linked.is_none()));
    b.fill(ids[0], BLUE);
    assert_eq!(b.seen(ids[1]), WHITE);
    let d = b.doc(ids[1]);
    d.stack.undo(&mut d.buf);
    b.frames(4);
    assert_eq!(b.paint.joined.links.arrows.len(), 1);
    assert_eq!(b.seen(ids[1]), BLUE);
}

#[test]
fn a_canvas_that_goes_leaves_an_ordinary_layer() {
    let (mut b, ids) = Bench::new(&[RED, WHITE]);
    b.wire(ids[0], ids[1]);
    b.shared.remove_texture(ids[0]);
    let mut cx = TabCtx { gpu: &b.gpu, rs: &b.rs, shared: &mut b.shared, dt: 0.016 };
    b.paint.consume_shared_events(&mut cx);
    b.frames(2);
    assert!(b.kind(ids[1]) == LayerKind::Pixels);
    assert_eq!(b.seen(ids[1]), RED);
}

/// Undo can bring back a wire that closes a circle by now: it stays off, and its layer is an ordinary one.
#[test]
fn pictures_never_go_round_in_a_circle() {
    let (mut b, ids) = Bench::new(&[RED, WHITE]);
    b.wire(ids[0], ids[1]);
    b.wire(ids[1], ids[0]);
    assert_eq!(b.paint.joined.links.arrows.len(), 1);
    let kinds = [b.kind(ids[0]), b.kind(ids[1])];
    assert_eq!(kinds.iter().filter(|k| **k == LayerKind::Linked).count(), 1);
}

/// Red over white in the first canvas: a wire from the red layer brings only that, straight or through a Layers node.
#[test]
fn a_layer_goes_on_without_the_rest_of_its_canvas() {
    let (mut b, ids) = Bench::new(&[WHITE, BLUE, BLUE]);
    let half = [RED.repeat((SIDE * SIDE / 2) as usize), [0; 4].repeat((SIDE * SIDE / 2) as usize)].concat();
    let d = b.doc(ids[0]);
    d.stack.add(&mut d.buf, Some(half), Some("Boat".into()));
    let boat = d.stack.list[d.stack.active].uid;
    Paint::mark_changed(d);
    let node = b.paint.joined.links.add_node(Kind::Layers, [0, 0], 100);
    b.paint.joined.links.connect(End::Canvas(ids[0]), End::Node(node)).unwrap();
    b.frames(3);
    b.wire_from(End::Canvas(ids[0]), Dot::Layer(boat), ids[1]);
    b.wire_from(End::Node(node), Dot::Layer(boat), ids[2]);
    for id in &ids[1..] {
        let px = &b.shared.texture(*id).unwrap().rgba;
        assert_eq!((&px[..4], &px[px.len() - 4..]), (&RED[..], &BLUE[..]), "the white under the boat stays behind");
        let s = &b.paint.canvases.docs[id].stack;
        assert_eq!(s.list[s.active].name, "Boat");
    }
    // Its name can change, and what is painted under it is no news; hidden, it carries nothing.
    let d = b.doc(ids[0]);
    d.stack.list[1].name = "Ship".into();
    d.stack.list[1].shown = false;
    d.stale = Some(d.buf.full());
    Paint::mark_changed(d);
    b.frames(4);
    assert_eq!([b.seen(ids[1]), b.seen(ids[2])], [BLUE, BLUE]);
    assert_eq!(b.paint.layer_name(End::Node(node), Dot::Layer(boat)).as_deref(), Some("Ship"));
}

/// A deleted layer leaves its wire, and what was made from it stays as it was.
#[test]
fn a_layer_that_goes_leaves_its_last_picture() {
    let (mut b, ids) = Bench::new(&[WHITE, BLUE]);
    let d = b.doc(ids[0]);
    d.stack.add(&mut d.buf, Some(filled(RED)), None);
    let uid = d.stack.list[d.stack.active].uid;
    Paint::mark_changed(d);
    b.frames(3);
    b.wire_from(End::Canvas(ids[0]), Dot::Layer(uid), ids[1]);
    let d = b.doc(ids[0]);
    d.stack.remove(&mut d.buf);
    d.stale = Some(d.buf.full());
    Paint::mark_changed(d);
    b.frames(4);
    assert_eq!([b.seen(ids[0]), b.seen(ids[1])], [WHITE, RED]);
    assert_eq!(b.paint.joined.links.arrows.len(), 1);
}

#[test]
fn a_picture_goes_through_nodes_into_a_canvas() {
    let (mut b, ids) = Bench::new(&[RED, WHITE]);
    let first = b.invert(Kind::Correction, Some(ids[0]));
    let second = b.invert(Kind::Correction, None);
    let picture = Dot::nth(1);
    b.paint.joined.links.join(Arrow { out: picture, ..Arrow::new(End::Node(first), End::Node(second)) }).unwrap();
    b.want(Arrow { out: picture, into: Dot::NEW_LAYER, ..Arrow::new(End::Node(second), End::Canvas(ids[1])) });
    b.until(|b| b.seen(ids[1]) == RED);
    assert!(b.kind(ids[1]) == LayerKind::Linked);
    // With the board put away too.
    b.paint.board.board_on = false;
    b.fill(ids[0], BLUE);
    b.until(|b| b.seen(ids[1]) == BLUE);
    assert!(b.paint.joined.links.join(Arrow { into: Dot::NEW_LAYER, ..Arrow::new(End::Canvas(ids[1]), End::Canvas(ids[0])) }).is_err());
}

/// Every node that gives a picture can be wired on before it has one.
#[test]
fn a_node_with_nothing_yet_takes_its_wire() {
    for kind in Kind::all().filter(|k| *k != Kind::Layers) {
        let Some(out) = kind.gives().iter().position(|g| g.what == Carries::Picture) else { continue };
        let (mut b, ids) = Bench::new(&[WHITE]);
        let node = b.paint.joined.links.add_node(kind, [0, 0], 100);
        b.want(Arrow { out: Dot::nth(out), into: Dot::NEW_LAYER, ..Arrow::new(End::Node(node), End::Canvas(ids[0])) });
        b.frames(3);
        assert_eq!(b.paint.joined.links.arrows.len(), 1, "{}", kind.label());
        assert!(b.kind(ids[0]) == LayerKind::Linked, "{}", kind.label());
    }
}

#[test]
fn the_picture_arrives_once_the_node_has_one() {
    let (mut b, ids) = Bench::new(&[RED, WHITE, BLUE]);
    let node = b.paint.joined.links.add_node(Kind::Recolour, [0, 0], 100);
    b.paint.joined.links.connect(End::Canvas(ids[0]), End::Node(node)).unwrap();
    b.want(Arrow { into: Dot::NEW_LAYER, ..Arrow::new(End::Node(node), End::Canvas(ids[1])) });
    b.frames(3);
    assert_eq!(b.seen(ids[1]), WHITE);
    // The canvas is opened for the first picture, also once it was closed.
    b.paint.select_tex(ids[0]);
    b.paint.canvases.open.retain(|id| *id != ids[1]);
    let d = b.paint.canvases.docs.remove(&ids[1]).unwrap();
    let kept = Paint::save_stack(&b.paint.canvases.pngs, &d.stack, &d.buf, None).unwrap().unwrap();
    b.paint.canvases.kept.insert(ids[1], kept);
    b.frames(1);
    b.paint.joined.links.join(Arrow { into: Dot::nth(1), ..Arrow::new(End::Canvas(ids[2]), End::Node(node)) }).unwrap();
    b.until(|b| b.seen(ids[1]) == BLUE);
}

#[test]
fn one_correction_node_corrects_a_canvas_as_a_layer() {
    let (mut b, ids) = Bench::new(&[RED]);
    let node = b.invert(Kind::Correction, None);
    b.want(Arrow { into: Dot::NEW_LAYER, ..Arrow::new(End::Node(node), End::Canvas(ids[0])) });
    b.until(|b| b.seen(ids[0]) == [0, 255, 255, 255]);
    assert!(b.kind(ids[0]) == LayerKind::Correction);
    let steps = b.doc(ids[0]).stack.steps().0.len();
    b.adjust(node, adjust::Kind::Curves);
    b.until(|b| b.seen(ids[0]) == RED);
    assert_eq!(b.doc(ids[0]).stack.steps().0.len(), steps, "undo goes by the node");
    // Its layer stays as it is when the node goes.
    b.adjust(node, adjust::Kind::Invert);
    b.until(|b| b.seen(ids[0]) == [0, 255, 255, 255]);
    b.paint.joined.links.remove_node(node);
    b.frames(2);
    assert_eq!(b.seen(ids[0]), [0, 255, 255, 255]);
    assert!(b.paint.joined.links.arrows.is_empty());
}

/// A wire that comes back takes only a layer nobody painted on meanwhile.
#[test]
fn paint_on_a_layer_without_its_wire_is_kept() {
    let (mut b, ids) = Bench::new(&[RED, WHITE]);
    let node = b.invert(Kind::Filter, Some(ids[0]));
    b.want(Arrow { into: Dot::NEW_LAYER, ..Arrow::new(End::Node(node), End::Canvas(ids[1])) });
    b.frames(3);
    assert!(b.kind(ids[1]) == LayerKind::Linked);
    let links = b.paint.joined.links.clone();
    b.paint.joined.links.remove_node(node);
    b.frames(3);
    assert!(b.kind(ids[1]) != LayerKind::Linked);
    b.fill(ids[1], BLUE);
    b.paint.joined.links = links;
    b.frames(3);
    assert!(b.kind(ids[1]) != LayerKind::Linked);
    assert_eq!(b.seen(ids[1]), BLUE);
}

#[test]
fn a_wire_into_a_closed_canvas_is_cut() {
    let (mut b, ids) = Bench::new(&[RED, WHITE]);
    b.wire(ids[0], ids[1]);
    let s = &b.doc(ids[1]).stack;
    let uid = s.list[s.active].uid;
    b.paint.select_tex(ids[0]);
    b.paint.canvases.open.retain(|id| *id != ids[1]);
    let d = b.paint.canvases.docs.remove(&ids[1]).unwrap();
    let kept = Paint::save_stack(&b.paint.canvases.pngs, &d.stack, &d.buf, None).unwrap().unwrap();
    b.paint.canvases.kept.insert(ids[1], kept);
    let cx = TabCtx { gpu: &b.gpu, rs: &b.rs, shared: &mut b.shared, dt: 0.016 };
    b.paint.unwire(&cx, &mut None, ids[1], Dot::Layer(uid));
    b.frames(2);
    assert!(b.paint.joined.links.arrows.is_empty());
}

#[test]
fn a_booklet_node_reads_the_pages_joined_with_its_own() {
    let (mut b, ids) = Bench::new(&[RED, WHITE]);
    let links = &mut b.paint.joined.links;
    links.connect(End::Canvas(ids[0]), End::Canvas(ids[1])).unwrap();
    let book = links.add_node(Kind::Booklet, [0, 0], 100);
    links.connect(End::Canvas(ids[1]), End::Node(book)).unwrap();
    b.paint.board.board_on = true;
    b.until(|b| matches!(b.paint.joined.nodes.made(book), Some(nodes::Made::Print(_))));
    assert!(b.paint.has_book_node(ids[0]) && b.paint.has_book_node(ids[1]));
}

#[test]
fn canvases_on_one_palette_change_with_it() {
    let (mut b, ids) = Bench::new(&[RED, BLUE]);
    let node = b.paint.joined.edit().add_node(Kind::Palette, [0, 0], SIDE);
    let three = Slots::of(&[[255, 0, 0], [0, 0, 255], [0, 0, 0]]);
    b.paint.joined.edit().node_mut(node).unwrap().hold(three.clone());
    for id in &ids {
        b.paint.joined.wanted.push(links_ui::Want::Link(Arrow {
            from: End::Node(node),
            out: Dot::Main,
            to: End::Canvas(*id),
            into: Dot::Palette,
            guide: false,
        }));
    }
    let run = |b: &mut Bench| {
        let mut cx = TabCtx { gpu: &b.gpu, rs: &b.rs, shared: &mut b.shared, dt: 0.016 };
        let mut doc = None;
        b.paint.run_links(&mut cx, &mut doc);
    };
    let first = |b: &Bench, id: u32| b.paint.canvases.docs[&id].stack.pixels(0, &b.paint.canvases.docs[&id].buf).get(0, 0);
    b.until(|b| {
        run(b);
        ids.iter().all(|id| b.paint.canvases.docs.get(id).is_some_and(|d| d.stack.colours.is_some()))
    });
    b.frames(1);
    assert_eq!((first(&b, ids[0]), first(&b, ids[1])), (RED, BLUE));
    assert_eq!(b.paint.joined.links.arrows.iter().filter(|a| a.into == Dot::Palette).count(), 2, "the canvases hold their wires");
    // Both slots change places with others, which matching by colour would get wrong.
    b.paint.joined.edit().node_mut(node).unwrap().hold(three.placed(&[[0, 0, 255], [255; 3], [0, 0, 0]]).unwrap());
    b.until(|b| first(b, ids[0]) == BLUE && first(b, ids[1]) == WHITE);
    let mut d = b.paint.canvases.docs.remove(&ids[1]).unwrap();
    assert!(d.stack.undo(&mut d.buf), "back to before the wire");
    assert_eq!((d.buf.get(0, 0), d.stack.colours.is_none()), (BLUE, true));
    b.paint.canvases.docs.insert(ids[1], d);
    b.frames(1);
    assert_eq!(b.paint.joined.links.arrows.iter().filter(|a| a.into == Dot::Palette).count(), 1, "its wire went too");
}
