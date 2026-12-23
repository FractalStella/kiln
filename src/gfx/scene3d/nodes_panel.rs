//! The Nodes panel: the nodes of a material or of a geometry nodes modifier, whichever was opened last, under one bar.
use super::*;
use crate::theme::{self, size};

impl BuildTab {
    /// Whether a change of the nodes is not an undo step yet. The scene then differs from the last one on purpose.
    pub(super) fn nodes_waiting(&self) -> bool {
        self.material_nodes_waiting() || self.geometry_nodes_waiting()
    }

    pub(super) fn nodes_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, shared: &Shared) {
        let (material, shape) = (self.material_nodes_open(scene), self.geometry_nodes_open(scene));
        if !material && !shape {
            docks::inset(ui, |ui| {
                let how = "A material's nodes open from Shader and nodes in its settings, a shape's from its Geometry nodes modifier.";
                theme::empty_note(ui, "nodes", "No nodes open", how);
            });
            return;
        }
        let of_shape = shape && (self.geo_view.front || !material);
        theme::tool_strip(ui, "nodes_bar", |ui| {
            let left = |ui: &mut egui::Ui| {
                if material && shape {
                    let which = [(false, "Material", "The nodes of the material"), (true, "Shape", "The nodes of the modifier")];
                    theme::segmented(ui, &mut self.geo_view.front, &which);
                }
                if of_shape {
                    let name = self.geo_view.open.and_then(|(id, _)| scene.obj(id)).map_or("", |o| o.name.as_str());
                    ui.label(egui::RichText::new(name).color(theme::TEXT))
                        .on_hover_text("The result shows on the model as you wire. Apply the modifier to turn it into an ordinary mesh");
                    if let Some(why) = self.geometry_nodes_problem(scene) {
                        ui.label(egui::RichText::new(why).color(theme::WARNING));
                    }
                } else {
                    let name = self.matnodes.open.and_then(|id| scene.mat(id)).map_or("", |m| m.name.as_str());
                    ui.label(egui::RichText::new(name).color(theme::TEXT));
                    self.material_nodes_bar(ui, scene);
                }
            };
            theme::bar(ui, "nodes_bar", size::BAR, theme::Slots { left: Some(Box::new(left)), ..Default::default() });
        });
        if of_shape {
            self.geometry_nodes_ui(ui, scene);
        } else {
            self.material_nodes_ui(ui, scene, shared);
        }
    }
}
