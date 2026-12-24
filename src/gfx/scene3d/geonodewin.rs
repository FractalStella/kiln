use super::geonodes;
use super::*;

/// The geometry nodes that are open in the Nodes panel.
#[derive(Default)]
pub struct GeoView {
    pub open: Option<(ObjId, usize)>,
    /// Whether the panel shows these and not the material's, when both are open.
    pub front: bool,
    view: nodeui::View,
    settled: bool,
    problem: Option<String>,
    checked: u64,
}

impl BuildTab {
    pub(super) fn open_geometry_nodes(&mut self, id: ObjId, at: usize) {
        self.geo_view = GeoView { open: Some((id, at)), front: true, settled: true, ..Default::default() };
        self.want_panel = Some(docks::NODES);
    }

    /// The modifier whose nodes are open, while it still exists.
    pub(super) fn geometry_nodes_open(&self, scene: &BuildScene) -> bool {
        self.geo_view.open.is_some_and(|(id, at)| scene.obj(id).and_then(|o| o.mods.get(at)).is_some_and(|m| m.graph.is_some()))
    }

    /// Whether a change of the nodes waits to become one undo step.
    pub(super) fn geometry_nodes_waiting(&self) -> bool {
        self.geo_view.open.is_some() && !self.geo_view.settled
    }

    /// Why the nodes give no shape.
    pub(super) fn geometry_nodes_problem(&mut self, scene: &BuildScene) -> Option<String> {
        let (id, at) = self.geo_view.open?;
        let o = scene.obj(id)?;
        let graph = o.mods.get(at)?.graph.as_ref()?;
        if self.geo_view.checked != o.rev {
            self.geo_view.checked = o.rev;
            self.geo_view.problem = geonodes::evaluate(graph, &o.mesh).1;
        }
        self.geo_view.problem.clone()
    }

    pub(super) fn geometry_nodes_ui(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        let Some((id, at)) = self.geo_view.open else { return };
        let Some(mut graph) = scene.obj(id).and_then(|o| o.mods.get(at)).and_then(|m| m.graph.clone()) else { return };
        if !nodeui::show(ui, &mut graph, &geonodes::BOOK, &mut self.geo_view.view, &[]) {
            return;
        }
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

    /// Makes one undo step of a change once the pointer is let go. Every frame, so a panel put away in the middle of a
    /// change leaves nothing behind.
    pub(super) fn geometry_nodes_settle(&mut self, ctx: &egui::Context, scene: &mut BuildScene) {
        let Some((id, _)) = self.geo_view.open else { return };
        if !self.geometry_nodes_open(scene) {
            self.geo_view.open = None;
            return;
        }
        if !self.geo_view.settled && !ctx.input(|i| i.pointer.any_down()) && !ctx.text_edit_focused() {
            let saved = self.undo.get(self.undo_idx).and_then(|p| p.scene.obj(id)).map(|o| o.mods.clone());
            if saved.is_some() && saved != scene.obj(id).map(|o| o.mods.clone()) {
                self.commit(scene, "change geometry nodes");
            } else {
                // Changed and changed back: no step, and no edit from elsewhere either.
                self.key = (scene.sgen, scene.xgen);
            }
            self.geo_view.settled = true;
        }
    }
}
