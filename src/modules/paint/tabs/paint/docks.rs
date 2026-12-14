//! Paint's docks on the shared adaptive host (crate::ui::dock::adaptive) and its saved workspaces (QA-0202).
use super::*;
use crate::ui::dock::adaptive::{self, Need, Plan, Side};
use crate::ui::dock::workspace::{Layout, Place, Workspace};

pub(super) const MODULE: &str = "paint";
const PANELS: [&str; 4] = ["colour", "brushes", "layers", "props"];
const FOLD_IDS: [&str; 4] = ["paint_colour_dock", "paint_brushes_dock", "paint_layers_dock", "paint_tool_props"];

pub(super) fn lay_id() -> egui::Id {
    egui::Id::unique("paint_dock_layout")
}

pub(super) type DockLay = ([usize; 3], [bool; 3]);

pub(super) fn read_lay(ctx: &egui::Context) -> DockLay {
    ctx.data_mut(|m| *m.get_persisted_mut_or(lay_id(), ([0, 1, 2], [false; 3])))
}

fn preset(name: &str, places: [(usize, bool, bool); 4]) -> Workspace {
    let places = places.iter().map(|&(k, left, open)| Place { panel: PANELS[k].to_string(), left, open, folded: false }).collect();
    Workspace { name: name.to_string(), layout: Layout { places } }
}

pub(super) fn presets() -> Vec<Workspace> {
    vec![
        preset("Painting", [(0, false, true), (1, false, true), (2, false, true), (3, false, true)]),
        preset("Pixel art", [(0, true, true), (2, false, true), (1, false, false), (3, false, true)]),
        preset("Compact", [(2, false, true), (0, false, true), (1, false, false), (3, false, false)]),
    ]
}

/// The panels of one side in the order they show: the column's docks, then Tool properties on the right.
fn side_panels(lay: &DockLay, open: &[bool; 4], left: bool) -> Vec<usize> {
    let mut out: Vec<usize> = lay.0.iter().copied().filter(|k| open[*k] && lay.1[*k] == left).collect();
    if !left && open[3] {
        out.push(3);
    }
    out
}

fn panel_w(ui: &egui::Ui, id: &str) -> f32 {
    egui::PanelState::load(ui, ui.scope_id().with_salt(egui::IdSalt::new(id))).map_or(DOCK_W, |s| s.size().x)
}

impl Paint {
    fn open_flags(&self) -> [bool; 4] {
        [self.colour_open, self.brushes_open, self.layers_open, self.props_open]
    }

    pub(super) fn layout_now(&self, ctx: &egui::Context) -> Layout {
        let lay = read_lay(ctx);
        let open = self.open_flags();
        let place = |k: usize| Place {
            panel: PANELS[k].to_string(),
            left: k < 3 && lay.1[k],
            open: open[k],
            folded: crate::ui::dock::folded(ctx, FOLD_IDS[k]),
        };
        Layout { places: lay.0.iter().copied().chain([3]).map(place).collect() }
    }

    pub(super) fn apply_layout(&mut self, ctx: &egui::Context, layout: &Layout) {
        let mut lay = read_lay(ctx);
        let mut open = self.open_flags();
        let order: Vec<usize> = layout.places.iter().filter_map(|p| PANELS.iter().position(|n| *n == p.panel)).filter(|k| *k < 3).collect();
        let mut seen: Vec<usize> = Vec::new();
        for k in order.into_iter().chain(lay.0) {
            if !seen.contains(&k) {
                seen.push(k);
            }
        }
        lay.0 = [seen[0], seen[1], seen[2]];
        for (k, name) in PANELS.iter().enumerate() {
            if let Some(p) = layout.place(name) {
                open[k] = p.open;
                if k < 3 {
                    lay.1[k] = p.left;
                    crate::ui::dock::set_folded(ctx, FOLD_IDS[k], p.folded);
                }
            }
        }
        [self.colour_open, self.brushes_open, self.layers_open, self.props_open] = open;
        ctx.data_mut(|m| m.insert_persisted(lay_id(), lay));
    }

    /// Where the docks go this frame: the shared plan for the room `width` leaves.
    pub(super) fn dock_plan(&self, ui: &egui::Ui, width: f32, has_doc: bool, hidden: bool) -> Plan {
        let ctx = ui.ctx();
        let lay = read_lay(ctx);
        let open = self.open_flags();
        let left = side_panels(&lay, &open, true);
        let right = side_panels(&lay, &open, false);
        let column = right.iter().any(|k| *k < 3).then(|| panel_w(ui, "paint_layers")).unwrap_or(0.0);
        let props = if open[3] { panel_w(ui, "paint_tool_props") } else { 0.0 };
        let need = Need {
            width,
            fixed: if hidden { 0.0 } else { TOOL_COLUMN_W },
            left: (has_doc && !left.is_empty()).then(|| panel_w(ui, "paint_docks_left")),
            right: (has_doc && !right.is_empty()).then_some(column + props),
        };
        adaptive::plan(adaptive::fit(ctx, MODULE, width), need, hidden)
    }

    fn dock_body(&mut self, ui: &mut egui::Ui, k: usize, doc: &mut Option<Doc>) {
        match k {
            0 => self.colour_panel(ui),
            1 => self.brush_panel(ui),
            2 => {
                if let Some(d) = doc.as_mut() {
                    self.layer_panel(ui, d);
                }
            }
            _ => {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.tool_panel(ui, doc));
            }
        }
    }

    /// The sides the plan does not dock as Wide: one tabbed right dock (Laptop) and icon strips with their cards.
    pub(super) fn adaptive_docks(&mut self, ui: &mut egui::Ui, plan: &Plan, doc: &mut Option<Doc>) {
        if doc.is_none() {
            return;
        }
        let ctx = ui.ctx().clone();
        let lay = read_lay(&ctx);
        let open = self.open_flags();
        for left in [false, true] {
            let side = if left { plan.left } else { plan.right };
            let ks = side_panels(&lay, &open, left);
            let tabs: Vec<crate::ui::dock::PanelTab> = ks.iter().map(|k| DOCK_TABS[*k]).collect();
            match side {
                Side::Dock { tabbed: true, .. } => {
                    let id = "paint_right_tabs";
                    let active = crate::ui::dock::active(&ctx, id, tabs.len());
                    let spec =
                        crate::ui::dock::PanelSpec { id, tabs: &tabs, active, menu: false, fold: false, control_rows: 0, footer: false };
                    egui::Panel::right(id).default_size(DOCK_W).size_range(DOCK_MIN_W..=DOCK_MAX_W).frame(crate::theme::flush_dock()).show(
                        ui,
                        |ui| {
                            let out = crate::ui::dock::show(ui, &spec, Default::default(), |ui| self.dock_body(ui, ks[active], doc));
                            if let Some(i) = out.picked {
                                crate::ui::dock::set_active(&ctx, id, i);
                            }
                        },
                    );
                }
                Side::Strip => {
                    let id = if left { "paint_strip_left" } else { "paint_strip_right" };
                    let panel = if left { egui::Panel::left(id) } else { egui::Panel::right(id) };
                    let mut state = crate::ui::dock::card_state(&ctx, id);
                    state.open = state.open.filter(|i| *i < ks.len());
                    let (clicked, slots) = panel
                        .exact_size(crate::theme::size::STRIP)
                        .resizable(false)
                        .frame(crate::theme::flush_dock())
                        .show(ui, |ui| crate::ui::dock::icon_strip(ui, id, &tabs, state.open))
                        .inner;
                    if let Some(i) = clicked {
                        state.toggle(i);
                    }
                    if let Some(i) = state.open {
                        let strip = slots.iter().fold(slots[i], |a, b| a.union(*b));
                        let rect = crate::ui::dock::card_rect(slots[i], left, ctx.content_rect());
                        let card_id = FOLD_IDS[ks[i]];
                        let mut pinned = state.pinned;
                        let k = ks[i];
                        let keep = crate::ui::dock::card(&ctx, card_id, rect, strip, tabs[i], &mut pinned, |ui| self.dock_body(ui, k, doc));
                        state.pinned = pinned;
                        if !keep {
                            state = Default::default();
                        }
                    }
                    crate::ui::dock::set_card_state(&ctx, id, state);
                }
                _ => {}
            }
        }
    }
}
