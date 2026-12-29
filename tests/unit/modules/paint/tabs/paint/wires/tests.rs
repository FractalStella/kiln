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
fn a_cut_wire_leaves_the_picture_and_undo_brings_it_back() {
    let (mut b, ids) = Bench::new(&[RED, WHITE]);
    b.wire(ids[0], ids[1]);
    let Dot::Layer(uid) = b.paint.joined.links.arrows[0].into else { panic!("a wire into a canvas goes to a layer") };
    b.paint.unwire(&mut None, ids[1], uid);
    b.frames(1);
    assert!(b.paint.joined.links.arrows.is_empty());
    assert!(b.kind(ids[1]) == LayerKind::Pixels);
    b.fill(ids[0], BLUE);
    assert_eq!(b.seen(ids[1]), RED);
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
