//! The dots at the sides of things, where wires are joined.
use super::laid::{LaidDot, Owner};
use super::pull::{Pull, ink};
use super::view::{BoardView, Frame};
use super::{Desk, Thing};
use egui::{PointerButton, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use kiln_controls::{by_hand, tip};
use kiln_look::colours::{BACKGROUND, TEXT, faded};
use kiln_look::sizes::gap;
use kiln_nodes::logic::REROUTE;

/// How large a dot is on screen, its ring, and what the pointer feels of it.
const RADIUS: f32 = 5.0;
const RING: f32 = 1.5;
const GRAB: f32 = 9.0;
/// Something smaller than this on screen has no dots: they would cover it.
const LEAST: f32 = 48.0;
/// The same for a reroute, which is little more than its dots.
const LEAST_REROUTE: f32 = 10.0;

impl BoardView {
    /// Draws the dots of one thing, and begins a wire at them. `units` are where the layer of `ui` begins on screen, and
    /// how many points one of its units has.
    pub(super) fn show_dots(&mut self, ui: &Ui, desk: &mut Desk, frame: &Frame, owner: Owner, (origin, scale): (Pos2, f32)) {
        let (at, thing) = match owner {
            Owner::Item(place) => (frame.laid.shown.get(&place).copied(), Thing::Item(place)),
            Owner::Box(key) => {
                (frame.laid.groups.iter().find(|group| group.key() == key).map(|group| group.at), Thing::Group(key.0, key.1))
            }
        };
        let Some(at) = at.filter(|at| at.expand(GRAB).intersects(frame.area)) else { return };
        // One that is pressed stays: a quick hand is far away before the press counts as a drag.
        let pressed = ui.input(|i| i.pointer.press_origin());
        let holds = |p: Option<Pos2>| p.is_some_and(|p| at.expand(gap::XL).contains(p));
        let is_near = holds(frame.pointer) || holds(pressed) || self.picked.contains(&thing);
        let is_reroute = matches!(owner, Owner::Item(place) if desk.whole().node(place).is_some_and(|node| node.kind == REROUTE));
        let is_large = at.height() >= if is_reroute { LEAST_REROUTE } else { LEAST };
        for dot in frame.laid.dots_of(owner) {
            let fits = self.pull.as_mut().map(|pull| pull.fits(desk, dot));
            let is_shown = match fits {
                // While a wire is pulled, only those that it can go to count.
                Some(fits) => fits == Some(true) || (is_large && (dot.wired || dot.steady)),
                None => is_large && (dot.wired || dot.steady || is_near),
            };
            if is_shown && frame.area.expand(GRAB).contains(dot.at) {
                self.show_dot(ui, desk, frame, dot, (origin, scale), fits.flatten());
            }
        }
    }

    fn show_dot(&mut self, ui: &Ui, desk: &mut Desk, frame: &Frame, dot: &LaidDot, (origin, scale): (Pos2, f32), fits: Option<bool>) {
        let at = ((dot.at - origin) / scale).to_pos2();
        let points = |points: f32| points / scale;
        let item = desk.whole().name(dot.place);
        let name = match (dot.on.is_some(), dot.out) {
            (true, _) => dot.name.clone(),
            (_, true) => format!("{} out of {item}", dot.name),
            (_, false) => format!("{} into {item}", dot.name),
        };
        let grab = Rect::from_center_size(at, Vec2::splat(points(2.0 * GRAB)));
        let salt = (dot.place, dot.dot.clone(), dot.out, "dot");
        let hit = by_hand::at(ui, grab, frame.id.with(salt), Sense::click_and_drag(), &name);
        let ink = ink(desk, frame, dot);
        let p = ui.painter();
        let is_dull = self.pull.is_some() && fits != Some(true);
        if fits == Some(true) || (self.pull.is_none() && hit.hovered()) {
            p.circle_filled(at, points(GRAB), faded(ink, 110));
        }
        let fill = if dot.wired { ink } else { BACKGROUND };
        let (fill, ring) = if is_dull { (fill, faded(ink, 120)) } else { (fill, if hit.hovered() { TEXT } else { ink }) };
        p.circle(at, points(RADIUS), fill, Stroke::new(points(RING), ring));
        if !frame.moves_view && hit.drag_started_by(PointerButton::Primary) {
            self.in_hand = false;
            self.pull = Some(Pull::begin(desk, frame, dot));
        }
        if self.pull.is_none() {
            let about = match (dot.out, dot.wired) {
                (true, _) => "Drag to where it goes",
                (_, true) => "Drag it elsewhere, or away to cut the wire",
                (_, false) => "Drag to where it comes from, or drop a wire here",
            };
            tip::titled(hit, &name, about);
        }
    }
}
