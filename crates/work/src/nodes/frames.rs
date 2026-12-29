//! What lies between the cards: the frames of groups, and the wires with their bends.
use super::cards::Placed;
use super::view::{Did, Frame};
use super::wire::{self, Wire};
use super::{Graph, Group, Layout, NodeCanvas, ROUND};
use crate::hand::drag_step;
use egui::{Align2, CursorIcon, FontId, Key, PointerButton, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use kiln_controls::menu::{self, Item};
use kiln_controls::text::one_line;
use kiln_controls::{Field, by_hand, keyboard, tip};
use kiln_look::Icon;
use kiln_look::colours::{ACCENT, TEXT, faded};
use kiln_look::sizes::{BORDER, gap, text};

/// The room between a group's cards and its frame, and the height of its title.
const AROUND: f32 = 16.0;
const TITLE: f32 = 26.0;
/// What catches the pointer on a bend and near a wire.
const BEND_GRAB: f32 = 14.0;
const WIRE_NEAR: f32 = 8.0;

/// A wire of a graph of what comes next that was pressed. Once it is dragged it gets a bend that follows the pointer.
pub(super) struct HeldWire {
    key: String,
    /// Which of its bends that is, or between which two it will come.
    at: usize,
    placed: bool,
}

/// The frame around the cards of a group; `None` when none of them is there.
fn frame_of(group: &Group, cards: &[Placed]) -> Option<Rect> {
    let mine = cards.iter().filter(|c| group.members.contains(&c.id));
    let all = mine.fold(Rect::NOTHING, |all, c| all.union(c.rect));
    all.is_positive().then(|| Rect::from_min_max(all.min - vec2(AROUND, AROUND + TITLE), all.max + Vec2::splat(AROUND)))
}

/// Draws the groups, under the wires and the cards.
pub(super) fn draw(ui: &Ui, layout: &Layout, cards: &[Placed]) {
    for group in &layout.groups {
        let Some(rect) = frame_of(group, cards) else { continue };
        let p = ui.painter();
        p.rect(rect, ROUND, faded(ACCENT, 18), Stroke::new(BORDER, faded(ACCENT, 90)), StrokeKind::Inside);
        let name = one_line(p, &group.name, FontId::proportional(text::BODY), TEXT, rect.width() - 2.0 * gap::M);
        let left = rect.left_top() + vec2(gap::M, TITLE / 2.0);
        p.galley(Align2::LEFT_CENTER.anchor_size(left, name.size()).min, name, TEXT);
    }
}

impl NodeCanvas {
    /// The titles of the groups: drag to move, click to select, double click to rename, right click for more.
    pub(super) fn show_frames(
        &mut self,
        ui: &mut Ui,
        g: &mut impl Graph,
        frame: &Frame,
        layout: &mut Layout,
        cards: &[Placed],
        did: &mut Did,
    ) {
        let mut dissolve = None;
        for (k, group) in layout.groups.iter_mut().enumerate() {
            let Some(rect) = frame_of(group, cards) else { continue };
            let title = Rect::from_min_size(rect.min, vec2(rect.width(), TITLE));
            if !title.intersects(frame.seen) {
                continue;
            }
            if self.renaming.as_ref().is_some_and(|r| r.0 == k) {
                if self.rename(ui, frame, group, title) {
                    did.what = Some("Rename group");
                }
                continue;
            }
            let hit = by_hand::at(ui, title, frame.id.with(("group", k)), Sense::click_and_drag(), &group.name);
            let hit = tip::titled(hit.on_hover_cursor(CursorIcon::Grab), &group.name, "Drag to move the group. Double-click to rename");
            if hit.dragged_by(PointerButton::Primary) && drag_step(&hit) != Vec2::ZERO {
                g.shift(&group.members, drag_step(&hit));
                did.what = Some("Move group");
            }
            let mut rename = hit.double_clicked();
            let mut select = hit.clicked();
            menu::right_click(&hit, |ui| {
                rename |= Item::new("Rename").icon(Icon::Rename).show(ui).clicked();
                select |= Item::new("Select its nodes").icon(Icon::Select).show(ui).clicked();
                if Item::new("Ungroup").icon(Icon::Ungroup).tip("The nodes stay; only the frame goes").show(ui).clicked() {
                    dissolve = Some(k);
                }
            });
            if select {
                self.picked = group.members.iter().copied().collect();
            }
            if rename {
                self.renaming = Some((k, group.name.clone()));
            }
        }
        if let Some(k) = dissolve {
            layout.groups.remove(k);
            self.renaming = None;
            did.what = Some("Ungroup nodes");
        }
    }

    /// The field for the name of a group. True when it has a new one.
    fn rename(&mut self, ui: &mut Ui, frame: &Frame, group: &mut Group, title: Rect) -> bool {
        let Some((k, name)) = self.renaming.as_mut() else { return false };
        let id = frame.id.with(("group name", *k));
        // Asked before the field is drawn: Esc also takes the keyboard from it.
        let dropped = ui.input(|i| i.key_pressed(Key::Escape));
        let fresh = !ui.memory(|m| m.had_focus_last_frame(id) || m.has_focus(id));
        let place = title.shrink2(vec2(gap::S, BORDER));
        let field = ui.place(place, |ui: &mut Ui| Field::line(name, "Name of the group").id(id).width(place.width()).show(ui));
        if fresh && !field.lost_focus() {
            // Selected, so that typing replaces the name.
            keyboard::select_from(ui.ctx(), id, 0);
            return false;
        }
        if !field.lost_focus() {
            return false;
        }
        let name = name.trim().to_string();
        self.renaming = None;
        if dropped || name.is_empty() || name == group.name {
            return false;
        }
        group.name = name;
        true
    }

    /// The bends of the wires, and what a click or a drag on a wire does.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn show_wires(
        &mut self,
        ui: &Ui,
        g: &mut impl Graph,
        frame: &Frame,
        layout: &mut Layout,
        cards: &[Placed],
        wires: &[Wire],
        back: &Response,
        on_socket: bool,
        did: &mut Did,
    ) {
        let on_bend = move_bends(ui, frame, layout, wires, did);
        let on_title = |p: Pos2| {
            let title = |rect: Rect| Rect::from_min_size(rect.min, vec2(rect.width(), TITLE));
            layout.groups.iter().filter_map(|group| frame_of(group, cards)).any(|rect| title(rect).contains(p))
        };
        let free = |p: &Pos2| !on_socket && !on_bend && !on_title(*p) && !cards.iter().any(|c| c.rect.contains(*p));
        let near = frame.pointer.filter(free).and_then(|p| wire::nearest(layout, wires, p)).filter(|n| n.0 <= WIRE_NEAR * frame.ease);
        if frame.habits.flow {
            self.use_flow_wire(ui, g, frame, layout, wires, near, did);
        } else if back.double_clicked()
            && let (Some((_, n, stretch)), Some(at)) = (near, frame.pointer)
        {
            wire::bend(layout, &wires[n], stretch, at);
            did.what = Some("Bend wire");
        }
    }

    /// In a graph of what comes next: a drag bends the wire, a double click cuts it.
    #[allow(clippy::too_many_arguments)]
    fn use_flow_wire(
        &mut self,
        ui: &Ui,
        g: &mut impl Graph,
        frame: &Frame,
        layout: &mut Layout,
        wires: &[Wire],
        near: Option<(f32, usize, usize)>,
        did: &mut Did,
    ) {
        // A held wire follows the pointer over the cards and off the canvas too.
        let held = self.held_wire.is_some();
        let anywhere = ui.input(|i| i.pointer.latest_pos()).filter(|_| held).map(|p| frame.view.to_picture(p));
        let Some(at) = anywhere.or(frame.pointer.filter(|_| near.is_some())) else { return };
        let id = frame.id.with("wire");
        let hit = by_hand::at(ui, wire::around(at, BEND_GRAB * frame.ease), id, Sense::click_and_drag(), "Wire");
        let hit = hit.on_hover_cursor(CursorIcon::Move);
        if let Some((_, n, stretch)) = near {
            if hit.is_pointer_button_down_on() && !held && ui.input(|i| i.pointer.primary_pressed()) {
                self.held_wire = Some(HeldWire { key: wires[n].key.clone(), at: stretch, placed: false });
            }
            if hit.double_clicked() {
                g.cut(wires[n].link);
                did.what = Some("Cut wire");
            }
        }
        if hit.clicked() {
            self.picked.clear();
        }
        if hit.secondary_clicked() {
            self.adding = Some(super::add::Adding { screen: frame.view.to_screen(at), world: at, from: None });
        }
        let Some(held) = self.held_wire.as_mut() else { return };
        let (down, dragging) = ui.input(|i| (i.pointer.primary_down(), i.pointer.is_decidedly_dragging()));
        if dragging && !held.placed {
            if let Some(w) = wires.iter().find(|w| w.key == held.key) {
                held.at = wire::bend(layout, w, held.at, at);
                held.placed = true;
                did.what = Some("Bend wire");
            }
        } else if held.placed
            && let Some(bend) = layout.bends.get_mut(&held.key).and_then(|b| b.get_mut(held.at))
            && *bend != wire::on_grid(at)
        {
            *bend = wire::on_grid(at);
            did.what = Some("Bend wire");
        }
        if !down {
            self.held_wire = None;
        }
    }
}

/// The dots on the bends of the user: drag to move, double or right click to take away. True when the pointer is on one.
fn move_bends(ui: &Ui, frame: &Frame, layout: &mut Layout, wires: &[Wire], did: &mut Did) -> bool {
    let mut on_one = false;
    for wire in wires {
        let Some(bends) = layout.bends.get_mut(&wire.key) else { continue };
        let mut gone = None;
        for (k, bend) in bends.iter_mut().enumerate() {
            let place = wire::around(pos2(bend[0], bend[1]), BEND_GRAB * frame.ease);
            on_one |= frame.pointer.is_some_and(|p| place.contains(p));
            let id = frame.id.with(("bend", &wire.key, k));
            let hit = by_hand::at(ui, place, id, Sense::click_and_drag(), "Bend of a wire").on_hover_cursor(CursorIcon::Move);
            if hit.dragged_by(PointerButton::Primary)
                && let Some(at) = hit.interact_pointer_pos()
            {
                *bend = wire::on_grid(at);
                did.what = Some("Bend wire");
            }
            if hit.double_clicked() || hit.secondary_clicked() {
                gone = Some(k);
            }
        }
        if let Some(k) = gone {
            bends.remove(k);
            did.what = Some("Straighten wire");
        }
        if bends.is_empty() {
            layout.bends.remove(&wire.key);
        }
    }
    on_one
}
