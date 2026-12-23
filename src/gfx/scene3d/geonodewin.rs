use super::geonodes;
use super::*;
use crate::ui::window;

#[derive(Default)]
pub struct GeoView {
    pub open: Option<(ObjId, usize)>,
    view: nodeui::View,
    settled: bool,
    problem: Option<String>,
    checked: u64,
}

impl BuildTab {
    pub(super) fn geometry_node_window(&mut self, ctx: &egui::Context, scene: &mut BuildScene) {
        let Some((id, at)) = self.geo_view.open else { return };
        let Some(o) = scene.obj(id) else {
            self.geo_view.open = None;
            return;
        };
        let Some(mut graph) = o.mods.get(at).and_then(|m| m.graph.clone()) else {
            self.geo_view.open = None;
            return;
        };
        let name = o.name.clone();
        if self.geo_view.checked != o.rev {
            self.geo_view.checked = o.rev;
            self.geo_view.problem = geonodes::evaluate(&graph, &o.mesh).1;
        }
        let mut open = true;
        let mut changed = false;
        window::Window::new(format!("Geometry nodes: {name}"))
            .id(egui::Id::unique("geometry_nodes"))
            .open(&mut open)
            .esc_closes(false)
            .default_size(vec2(900.0, 480.0))
            .show(ctx, |ui| {
                match &self.geo_view.problem {
                    Some(why) => {
                        ui.label(egui::RichText::new(why).color(crate::theme::WARNING));
                    }
                    None => {
                        ui.small("The result shows on the model as you wire. Apply the modifier to turn it into an ordinary mesh.");
                    }
                }
                changed = nodeui::show(ui, &mut graph, &geonodes::BOOK, &mut self.geo_view.view, &[]);
            });
        if changed {
            if let Some(o) = scene.obj_mut(id) {
                if let Some(m) = o.mods.get_mut(at) {
                    m.graph = Some(graph);
                }
                o.rev = model::next_gen();
            }
            scene.touch();
            self.geo_view.settled = false;
            self.picker.invalidate();
        }
        if !self.geo_view.settled && !ctx.input(|i| i.pointer.any_down()) && !ctx.text_edit_focused() {
            let saved = self.undo.get(self.undo_idx).and_then(|p| p.scene.obj(id)).map(|o| o.mods.clone());
            if saved.is_some() && saved != scene.obj(id).map(|o| o.mods.clone()) {
                self.commit(scene, "geometry nodes");
            }
            self.geo_view.settled = true;
        }
        if !open {
            self.geo_view.open = None;
        }
    }
}
