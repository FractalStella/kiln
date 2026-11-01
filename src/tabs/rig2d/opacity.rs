//! Opacity controls: a 0-100% slider in the Layer / Group inspector and the multi-selection summary, and a compact drag value on every layer tree row.
//! Opacity is the node's `Alpha` channel: SETUP edits the base value, ANIMATE records a key at the playhead. Every layer kind (plain, effect, liquid, switch folder, group) honours it.
use super::*;
use crate::theme;

impl Rig2d {
    /// Current opacity (0..1) of a node as posed (keys / drive included).
    pub(super) fn node_opacity(&self, id: Id) -> f32 { self.pose.as_ref().and_then(|p| p.nodes.get(id)).map_or(1.0, |p| p.xf.alpha) }
    /// Set the opacity of every node in `nodes` (percent 0..100). Records keys in ANIMATE mode.
    pub(super) fn set_opacity(&mut self, nodes: &[Id], pct: f32) {
        let v = (pct / 100.0).clamp(0.0, 1.0);
        for &i in nodes { if self.doc.as_ref().is_some_and(|d| i < d.nodes.len()) { self.set_chan_nr(Target::Node(i), Chan::Alpha, v); } }
        bump_rev(); self.dirty = true; self.refresh_pose();
    }
    /// The inspector slider: sets all of `nodes`; shows "mixed" when their values differ.
    pub(super) fn opacity_slider(&mut self, ui: &mut egui::Ui, nodes: &[Id]) {
        if nodes.is_empty() { return; }
        let vals: Vec<f32> = nodes.iter().map(|i| self.node_opacity(*i)).collect();
        let (lo, hi) = vals.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(*v), b.max(*v))); let mixed = hi - lo > 1e-3; let mut pct = vals[0] * 100.0;
        let keyed = self.mode == Mode::Animate && nodes.iter().any(|i| self.cur_anim().is_some_and(|a| a.nodes.get(i).is_some_and(|t| !t.alpha.is_empty())));
        let mut ch = false; let mut done = false;
        ui.horizontal(|ui| {
            ui.add_sized([62.0, 18.0], egui::Label::new(egui::RichText::new("Opacity").color(if keyed { theme::EMBER_HI } else { theme::BONE }))).on_hover_text("How see-through the layer (or the whole group) is: 100% = solid, 0% = invisible. In Animate mode moving the slider records a key.");
            let w = (ui.available_width() - if self.mode == Mode::Animate { 46.0 } else { 6.0 }).max(80.0); ui.spacing_mut().slider_width = w - 64.0;
            let r = ui.add(crate::theme::slider(&mut pct, 0.0..=100.0).custom_formatter(move |n, _| if mixed { "mixed".into() } else { format!("{n:.0}%") }).custom_parser(|s| s.trim().trim_end_matches('%').parse::<f64>().ok()));
            ch = r.changed(); done = r.drag_stopped() || r.lost_focus();
            if self.mode == Mode::Animate && ui.small_button("Key").on_hover_text("Record an opacity key at the playhead").clicked() { ch = true; done = true; }
        });
        if ch { self.set_opacity(nodes, pct); } if done { self.commit(); }
    }
    /// Compact drag value for a layer tree row. Applies to the whole selection when the row is part of a multi-selection.
    pub(super) fn tree_opacity(&mut self, ui: &mut egui::Ui, id: Id, selected: bool, sn: &[Id]) {
        let mut pct = (self.node_opacity(id) * 100.0).round(); let faded = pct < 99.5;
        let col = if faded { theme::EMBER_HI } else { theme::BONE3 };
        // a column of "100%" on every row is noise: shown only when not 100 %, on the selected row, or while the pointer is on the row
        if !faded && !selected && !ui.rect_contains_pointer(ui.max_rect()) { ui.add_space(44.0); return; }
        let r = ui.scope(|ui| { ui.visuals_mut().override_text_color = Some(col); ui.spacing_mut().interact_size.y = 16.0; ui.add(crate::theme::drag_value(&mut pct).range(0.0..=100.0).speed(0.6).fixed_decimals(0).suffix("%")) }).inner
            .on_hover_text("Opacity: drag left / right or double-click to type (0-100%). Applies to every selected layer when this row is selected. Keys in Animate mode.");
        if r.changed() { let targets: Vec<Id> = if selected && sn.len() > 1 { sn.to_vec() } else { vec![id] }; self.set_opacity(&targets, pct); }
        if r.drag_stopped() || r.lost_focus() { self.commit(); }
    }
}
