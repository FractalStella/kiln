//! The way of a wire: always one smooth curve. Only a reroute leads it elsewhere.
use super::laid::REROUTE_SIDE;
use super::view::{BoardView, Frame};
use super::{Desk, Thing, colour};
use egui::epaint::CubicBezierShape;
use egui::{Color32, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2, vec2};
use kiln_base::geom::segment_distance;
use kiln_controls::by_hand;
use kiln_controls::menu::{self, Item};
use kiln_look::Icon;
use kiln_look::colours::{ACCENT, TEXT_MUTED};
use kiln_nodes::board::Node;
use kiln_nodes::logic::REROUTE;
use kiln_nodes::wires::Wire;
use kiln_undo::Step;

/// How many straight pieces a wire is measured with.
const PIECES: usize = 24;
/// How far a wire goes sideways at least before it turns.
const LEAST_REACH: f32 = 40.0;
/// How wide a wire is, and how near the pointer has to be to mean it.
const WIDTH: f32 = 2.0;
const NEAR: f32 = 7.0;
/// How strong a wire is drawn that brings something only to look at.
const GUIDE: f32 = 0.45;

/// The four points of the curve from a dot on the right of something to one on the left.
fn points(a: Pos2, b: Pos2) -> [Pos2; 4] {
    // Two dots close to each other need no large bow.
    let least = a.distance(b).min(LEAST_REACH);
    let reach = vec2(((b.x - a.x).abs() * 0.5).max(least), 0.0);
    [a, a + reach, b - reach, b]
}

/// Where a wire can be.
pub fn room(a: Pos2, b: Pos2) -> Rect {
    Rect::from_points(&points(a, b))
}

/// What is drawn.
pub fn shape(a: Pos2, b: Pos2, width: f32, colour: Color32) -> CubicBezierShape {
    CubicBezierShape::from_points_stroke(points(a, b), false, Color32::TRANSPARENT, Stroke::new(width, colour))
}

/// How far `p` is from the wire.
pub fn distance(a: Pos2, b: Pos2, p: Pos2) -> f32 {
    let curve = CubicBezierShape::from_points_stroke(points(a, b), false, Color32::TRANSPARENT, Stroke::NONE);
    let at = |n: usize| curve.sample(n as f32 / PIECES as f32);
    (0..PIECES).map(|n| segment_distance(p.into(), at(n).into(), at(n + 1).into())).fold(f32::MAX, f32::min)
}

impl BoardView {
    /// Draws the wires. Away from everything else, one can be pointed at: a double click puts a reroute in it, a right click
    /// shows what else can be done.
    pub(super) fn show_wires(&mut self, ui: &Ui, desk: &mut Desk, frame: &Frame, back: &Response) {
        let laid = &frame.laid;
        let taken = self.pull.as_ref().and_then(|pull| pull.taken.clone());
        let pointer = frame.pointer.filter(|p| {
            self.pull.is_none() && self.moving.is_none() && !self.select.is_open() && back.contains_pointer() && laid.thing_at(*p).is_none()
        });
        let mut near: Option<(f32, usize)> = None;
        let mut drawn = vec![];
        for (n, wire) in laid.wires.iter().enumerate().filter(|(_, wire)| Some(*wire) != taken.as_ref()) {
            let Some((a, b)) = laid.ends(wire) else { continue };
            let room = room(a, b);
            if !room.expand(WIDTH).intersects(frame.area) {
                continue;
            }
            if let Some(p) = pointer.filter(|p| room.expand(NEAR).contains(*p)) {
                let far = distance(a, b, p);
                if far < NEAR && near.is_none_or(|(least, _)| far < least) {
                    near = Some((far, n));
                }
            }
            drawn.push((n, a, b));
        }
        let held = self.on_wire.take().and_then(|held| laid.wires.iter().position(|wire| *wire == held));
        let marked = held.or(near.map(|(_, n)| n));
        let goes_in = self.moving.as_ref().and_then(|moving| moving.wire.as_ref());
        for (n, a, b) in drawn {
            let wire = &laid.wires[n];
            let ink = desk.whole().form(&wire.from).map_or(TEXT_MUTED, |form| colour(form.colour));
            let ink = if wire.is_guide { ink.gamma_multiply(GUIDE) } else { ink };
            let is_marked = marked == Some(n) || goes_in == Some(wire);
            let is_picked = [wire.from.place, wire.to.place].iter().any(|place| self.picked.contains(&Thing::Item(*place)));
            let width = if is_marked {
                2.0 * WIDTH
            } else if is_picked {
                1.5 * WIDTH
            } else {
                WIDTH
            };
            ui.painter().add(shape(a, b, width, if is_marked { ACCENT } else { ink }));
        }
        let Some(wire) = marked.map(|n| laid.wires[n].clone()) else { return };
        let at = pointer.unwrap_or(frame.area.center());
        let (from, to) = { (desk.whole().name(wire.from.place), desk.whole().name(wire.to.place)) };
        let grab = Rect::from_center_size(at, Vec2::splat(2.0 * NEAR));
        let hit = by_hand::at(ui, grab, frame.id.with((&wire, "wire")), Sense::click(), &format!("Wire from {from} to {to}"));
        let mut adds = hit.double_clicked();
        let shown = menu::right_click(&hit, |ui| {
            adds |= Item::new("Add a reroute").icon(Icon::Connector).tip("A point that leads the wire round things").show(ui).clicked();
            if Item::new("Cut").icon(Icon::Cut).removes().show(ui).clicked() {
                let change = desk.whole().cut(&wire.to);
                self.did("Cut wire", change);
            }
        });
        let spot = ui.data(|d| d.get_temp::<Pos2>(hit.id)).unwrap_or(at);
        if shown.is_some() && menu::is_open_on(&hit) {
            self.on_wire = Some(wire.clone());
        } else {
            // Where the menu was opened is where the reroute goes.
            ui.data_mut(|d| d.insert_temp(hit.id, at));
        }
        if adds {
            self.add_reroute(ui, desk, frame, &wire, if hit.double_clicked() { at } else { spot });
        }
    }

    /// Puts a reroute in a wire.
    fn add_reroute(&mut self, ui: &Ui, desk: &mut Desk, frame: &Frame, wire: &Wire, at: Pos2) {
        let document = wire.to.place.document;
        let half = REROUTE_SIDE * 0.5;
        let on_board = frame.view.to_picture(at) - Vec2::splat(half) - frame.laid.stands.corner(wire.to.place.document);
        let group = frame.laid.group_at(at, |group| group.document == document && !group.is_closed).map(|group| group.id);
        let node = Node { kind: REROUTE.into(), at: [on_board.x.round() as i32, on_board.y.round() as i32], group, ..Node::default() };
        let (place, mut change) = desk.whole().add_node(document, node);
        match desk.whole().insert(place, wire) {
            Ok(joined) => {
                change.and(joined);
                self.picked = [Thing::Item(place)].into();
                self.did("Add a reroute", change);
            }
            Err(why) => {
                change.undo(&mut desk.whole());
                self.refuse(ui, &why);
            }
        }
    }
}
