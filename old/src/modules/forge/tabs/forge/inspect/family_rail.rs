//! The column of icons beside the properties: the picked node with the nodes that belong together with it, one click apart.
use super::kind_glyphs;
use super::kinds;
use super::scene_tree;
use super::*;
use crate::theme::{kit, look, size};
use eframe::egui::vec2;

pub(super) const WIDTH: f32 = size::ICON_BUTTON;

/// The nodes shown for `sel`: the node that holds others and its children. A leaf shows its parent's, so moving between
/// them never changes the column.
pub(super) fn family<'a>(tree: &'a Value, sel: &str) -> Vec<&'a Value> {
    let holds = |n: &&Value| n["k"].as_array().is_some_and(|kids| !kids.is_empty());
    let Some(node) = find(tree, sel) else { return vec![] };
    let parent = sel.rsplit_once('/').map_or(".", |(parent, _)| parent);
    let head = Some(node).filter(holds).or_else(|| find(tree, parent)).unwrap_or(node);
    std::iter::once(head).chain(head["k"].as_array().into_iter().flatten()).collect()
}

/// One icon of the column.
fn spot(ui: &mut egui::Ui, name: &str, selected: bool, draw: impl FnOnce(&egui::Painter, egui::Pos2)) -> egui::Response {
    let (rect, resp) = kit::hand_drawn_selected(ui, vec2(WIDTH, size::ROW), egui::Sense::click(), name, selected);
    look::row(ui.painter(), rect, look::State::of(&resp, selected));
    draw(ui.painter(), rect.center());
    theme::focus_ring(ui, &resp);
    resp.on_hover_text(name)
}

// Not `theme::rail`: that one grows a second column when it is too tall, which would push the properties aside.
impl Engine {
    pub(super) fn family_rail(&self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let Some(scene) = &self.scene else { return };
        let nodes = family(&scene.tree, &self.sel);
        let Some(head) = nodes.first().copied() else { return };
        let path = |n: &Value| n["p"].as_str().unwrap_or(".").to_string();
        egui::ScrollArea::vertical().id_salt("insp_rail_scroll").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            crate::ui::usage::as_one("Node beside the properties", || {
                for node in &nodes {
                    let class = node["c"].as_str().unwrap_or("");
                    let name = format!("{}: {}", node["n"].as_str().unwrap_or("?"), kinds::label(class));
                    let draw = |p: &egui::Painter, at| kind_glyphs::paint(p, at, scene_tree::glyph(node), kinds::thing_of(class).colour());
                    if spot(ui, &name, path(node) == self.sel, draw).clicked() {
                        acts.push(Act::Select(path(node)));
                    }
                }
            });
            let owner = head["n"].as_str().unwrap_or("?");
            if head["s"].as_bool() == Some(true)
                && spot(ui, &format!("Script of {owner}"), false, |p, at| theme::glyph(p, "script", at, theme::TOOL)).clicked()
            {
                acts.push(Act::Select(path(head)));
                acts.push(Act::ShowScript(path(head)));
            }
            if head["sg"].as_str().is_some()
                && spot(ui, &format!("Links of {owner}"), false, |p, at| theme::glyph(p, "linked", at, theme::TOOL)).clicked()
            {
                acts.push(Act::Select(path(head)));
                acts.push(Act::ShowWiring);
            }
        });
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/inspect/family_rail/tests.rs"]
mod tests;
