//! Node templates on the board: put down at the end of a wire or on the empty board, and made from a group.
use super::super::dots::Dot;
use super::super::links::{Arrow, End, Way};
use super::super::node_menu::Pick;
use super::super::nodes::Value;
use super::super::templates::{self, Template};
use super::super::*;
use super::Held;
use crate::ui::nodekit::{self, NodeGroup};
use std::collections::BTreeSet;

impl Paint {
    /// What was picked among the templates in the menu, which opened at `at` on screen.
    pub(super) fn template_picked(&mut self, cx: &TabCtx, pick: Pick, held: Option<Held>, place: Option<Pos2>, at: Pos2) {
        let template = match pick {
            Pick::Node(_) => return,
            Pick::Ready(r) => r.sized(held.and_then(|h| self.size_through(cx, h))),
            Pick::Own(n) => match self.joined.templates.get(n) {
                Some((_, t)) => t.clone(),
                None => return,
            },
            Pick::Delete(n) => {
                if let Some((path, t)) = self.joined.templates.get(n) {
                    self.dialog = Some(Dialog::DeleteTemplate { path: path.clone(), name: t.name.clone() });
                }
                return;
            }
        };
        // Asked before the template's own frame is there to take it.
        let round = place.and_then(|_| self.drop_target(at)).map(|t| t.0);
        let new = self.add_template(&template, held, place);
        let mut groups = self.joined.links.groups.clone();
        if round.is_some() && nodekit::drop_into(&mut groups, &new, round, true) {
            self.joined.edit().groups = groups;
        }
    }

    /// The size of the picture that goes through a dot, once it is there.
    fn size_through(&self, cx: &TabCtx, held: Held) -> Option<[u32; 2]> {
        match held.end {
            End::Canvas(id) => cx.shared.texture(id).map(|t| [t.w, t.h]),
            End::Node(id) if held.way.goes_out() => match &self.joined.nodes.out(id, held.dot.place()?)?.value {
                Value::Picture(p) => Some([p.w, p.h]),
                _ => None,
            },
            End::Node(_) => None,
        }
    }

    /// Puts `t` on the board, joined to the dot it was asked from; its new nodes, which are picked.
    fn add_template(&mut self, t: &Template, held: Option<Held>, place: Option<Pos2>) -> BTreeSet<u32> {
        let shape = t.shape();
        let spot = match held {
            Some(h) => self.spot(h.end, place, shape.into()),
            None => place.map(|p| (p, self.free_width())),
        };
        let Some((mut at, width)) = spot else { return BTreeSet::new() };
        if held.is_some_and(|h| h.way == Way::In) && place.is_some() {
            // What it makes comes out at its right, where the wire was let go.
            at.x -= shape[0] * width;
        }
        let new = self.joined.edit().put_template(t, [at.x as i32, at.y as i32], width as i32);
        if let Some(held) = held {
            let passes = self.passes(held);
            let dots = if held.way.goes_out() { t.takes(passes) } else { t.gives(passes).into_iter().collect() };
            for (id, dot) in dots {
                // A booklet's dot is found by what it takes.
                let dot = Some(dot).filter(|d| *d != Dot::Page);
                let wire: Option<Arrow> = new.get(&id).and_then(|id| self.wire_to(held, End::Node(*id), dot).ok());
                if wire.is_some() {
                    self.joined.rewire(None, wire);
                }
            }
        }
        let new: BTreeSet<u32> = new.into_values().collect();
        self.board.sel.clear();
        self.board.sel.nodes.set.extend(&new);
        if held.is_some() && place.is_none() {
            self.show_nodes(&new.iter().copied().collect::<Vec<_>>());
        }
        new
    }

    /// The row in the menu of the group `g` that keeps it as a template; true when it was picked.
    pub(in super::super) fn template_row(ui: &mut egui::Ui, g: &NodeGroup) -> bool {
        let filled = g.members.iter().any(|m| m & (links::CANVAS | nodekit::SLOT) == 0);
        let row = crate::ui::menu::item_if(ui, filled, "save", "Save as template");
        let row = row.on_disabled_hover_text("Put a node in the group first");
        let picked = row.on_hover_text("Its nodes, wires and settings, to add again from Templates in the menu that adds a node").clicked();
        if picked {
            ui.close();
        }
        picked
    }

    /// Keeps the group `g` as a template by its name. One with that name already is replaced only after a yes.
    pub(in super::super) fn save_template(&mut self, g: &NodeGroup) {
        let Some(t) = Template::of(&self.joined.links, g) else { return };
        if templates::list().iter().any(|(_, old)| templates::same_name(&old.name, &t.name)) {
            self.dialog = Some(Dialog::ReplaceTemplate(Box::new(t)));
        } else {
            self.keep_template(&t);
        }
    }

    pub(in super::super) fn keep_template(&mut self, t: &Template) {
        match templates::save(t) {
            Ok(()) => self.note(format!("Saved the template {}: it is under Templates in the menu that adds a node", t.name)),
            Err(e) => notify(Level::Error, format!("Could not save the template: {e:#}")),
        }
    }
}
