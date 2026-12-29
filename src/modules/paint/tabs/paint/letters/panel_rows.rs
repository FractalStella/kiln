//! The Panels tool's settings: what is done with the picked panel in the tool bar, the page in the drop-down "Panel settings".
use super::rows::{THUMB, bar, colour};
use super::*;
use crate::gfx::lettering::panels::{Frame, LAYOUTS};
use crate::theme::{self, kit};
use eframe::egui::{Sense, Shape, Stroke, pos2, vec2};

/// The settings' name in the dock tree (`docks::PANELS`).
pub(in super::super) const PANELS: &str = "panels";

/// The size a layout's little page is worked out at.
const PAGE: egui::Vec2 = vec2(300.0, 400.0);

impl Paint {
    pub(in super::super) fn panel_values(&mut self, ui: &mut egui::Ui) {
        let t = &mut self.text;
        let picked = t.panel.is_some();
        let why = "Click a panel on the canvas first";
        theme::enabled_group(ui, picked, why, |ui| {
            theme::enabled_group(ui, !t.lowest || !picked, "Put a layer under the panels first: the art goes below them", |ui| {
                let tip = "A new layer under the panels, with this panel selected";
                if theme::icon_text_button(ui, "brush", "Draw in panel", false, tip).clicked() {
                    t.wants.push(Want::DrawInPanel);
                }
            });
            if theme::icon_text_button(ui, "select", "Select panel", false, "Selects the inside of the panel").clicked() {
                t.wants.push(Want::SelectPanel);
            }
            if theme::icon_text_button(ui, "delete", "Delete panel", false, "Takes the panel off the page").clicked() {
                t.wants.push(Want::DeletePanel);
            }
            let panel = t.panel.and_then(|n| t.sheet.panels.get_mut(n));
            let mut framed = panel.as_ref().is_none_or(|p| !p.bare);
            if kit::switch(ui, &mut framed, "Frame", "The line round this panel").changed()
                && let Some(p) = panel
            {
                p.bare = !framed;
            }
        });
    }

    pub(in super::super) fn panel_drop(&mut self, ui: &mut egui::Ui) {
        if self.tool != Tool::Panel {
            theme::empty_note(ui, "columns", "Pick the Panels tool", "");
            return;
        }
        let t = &mut self.text;
        theme::section(ui, "Layouts");
        ui.horizontal_wrapped(|ui| {
            for (n, layout) in LAYOUTS.iter().enumerate() {
                let (r, resp) = kit::hand_drawn(ui, vec2(THUMB.y, THUMB.x), Sense::click(), layout.name);
                let mut s = Sheet { gutter: [14.0, 22.0], margin: 24.0, ..Sheet::default() };
                s.arrange(layout, PAGE.x, PAGE.y);
                let ink = if resp.hovered() { theme::TEXT } else { theme::TEXT_SECONDARY };
                theme::look::tile(ui.painter(), r, theme::look::State::of(&resp, false), theme::BAR);
                for p in &s.panels {
                    let at = p.pts.iter().map(|p| pos2(r.left() + p[0] / PAGE.x * r.width(), r.top() + p[1] / PAGE.y * r.height()));
                    ui.painter().add(Shape::closed_line(at.collect(), Stroke::new(1.2, ink)));
                }
                if resp.on_hover_text(layout.name).clicked() {
                    t.wants.push(Want::Layout(n));
                }
            }
        });
        let s = &mut t.sheet;
        theme::section(ui, "Page");
        let most = s.margin.max(s.gutter[0]).max(s.gutter[1]).max(200.0);
        bar(ui, &mut s.margin, 0.0..=most, " px", "Margin", "Room round the page; used by the next layout");
        bar(ui, &mut s.gutter[0], 0.0..=most, " px", "Gap across", "Between panels side by side; used by the next cut or layout");
        bar(ui, &mut s.gutter[1], 0.0..=most, " px", "Gap down", "Between panels above each other; used by the next cut or layout");
        colour(ui, &mut s.paper, "Paper", "What is between the panels; no opacity shows the art there too");
        theme::section(ui, "Frames");
        colour(ui, &mut s.ink, "Line", "The colour of the frames");
        bar(ui, &mut s.line, 0.0..=60.0, " px", "Line width", "How thick the frames are; 0 for none");
        let ways = [(Frame::Solid, "", "Single", "One line"), (Frame::Double, "", "Double", "A second thin line inside")];
        kit::prop_row(ui, "Line style", "How the frames are drawn", |ui| theme::segmented_icons(ui, &mut s.frame, &ways));
        bar(ui, &mut s.round, 0.0..=300.0, " px", "Corners", "How round the corners are");
        bar(ui, &mut s.wobble, 0.0..=100.0, " %", "Hand-drawn", "Unsteady frames, as drawn by hand");
    }
}
