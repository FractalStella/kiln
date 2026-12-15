//! The global pen pressure curve (QA-0183): one shaping of the pen's raw pressure for every brush, set by hand or by
//! drawing a test stroke. It runs before the brush's own per-setting dynamics, so a pen that never reaches full pressure, or feels too stiff or too
//! soft, is fixed once for all brushes.

use super::Paint;
use crate::theme::{GROUP_2, GROUP_5};
use eframe::egui::{self, pos2, vec2};
use serde::{Deserialize, Serialize};

const GRAPH_SIDE: f32 = 180.0;
const PAD_H: f32 = 70.0;
/// The key the saved curve is stored under.
const CURVE_KEY: &str = "paint_pen_curve";
/// A test stroke needs this many readings to say anything about the pen.
const MIN_SAMPLES: usize = 8;
/// The share of the test stroke's readings the hardest press may sit above: a stray spike must not set "full".
const HARD_PERCENTILE: f32 = 0.97;
const GAMMA_RANGE: (f32, f32) = (0.4, 2.5);
const HI_MIN: f32 = 0.3;
const CURVE_STEPS: usize = 48;

/// Raw pen pressure (0..1) to the pressure the brushes see: the lightest reading that counts (`lo`), the reading that
/// counts as full (`hi`) and the bend between them (`gamma`: below 1 is softer, above 1 is firmer).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PenCurve {
    pub lo: f32,
    pub hi: f32,
    pub gamma: f32,
}

impl Default for PenCurve {
    fn default() -> Self {
        PenCurve { lo: 0.0, hi: 1.0, gamma: 1.0 }
    }
}

impl PenCurve {
    pub fn is_default(&self) -> bool {
        *self == PenCurve::default()
    }

    pub fn apply(&self, p: f32) -> f32 {
        let span = (self.hi - self.lo).max(0.05);
        ((p - self.lo) / span).clamp(0.0, 1.0).powf(self.gamma.clamp(GAMMA_RANGE.0, GAMMA_RANGE.1))
    }

    /// The curve a test stroke asks for: its hardest press becomes full, its lightest the floor, and its middle
    /// reading comes out at half. None while the stroke has too few readings.
    pub fn calibrated(samples: &[f32]) -> Option<PenCurve> {
        let mut s: Vec<f32> = samples.iter().copied().filter(|p| p.is_finite() && *p > 0.0).map(|p| p.min(1.0)).collect();
        if s.len() < MIN_SAMPLES {
            return None;
        }
        s.sort_by(|a, b| a.total_cmp(b));
        let at = |q: f32| s[((s.len() - 1) as f32 * q).round() as usize];
        let hi = at(HARD_PERCENTILE).max(HI_MIN);
        let lo = s[0].min(hi - 0.05).max(0.0);
        let t = ((at(0.5) - lo) / (hi - lo).max(0.05)).clamp(0.02, 0.98);
        let gamma = (0.5f32.ln() / t.ln()).clamp(GAMMA_RANGE.0, GAMMA_RANGE.1);
        Some(PenCurve { lo, hi, gamma })
    }
}

impl Paint {
    /// The pen's pressure after the global curve; the brushes and the outline use this, never the raw reading.
    pub(super) fn shaped_pressure(&self) -> Option<f32> {
        self.pressure.map(|p| self.pen_curve.apply(p))
    }

    /// The button that shows the Pen pressure tab; lit while it is the tab showing, and a click then goes back to
    /// Tool properties.
    pub(super) fn pen_curve_button(&mut self, ui: &mut egui::Ui, label: &str, tip: &str) {
        let shown = self.dock_tab_shown(ui.ctx(), super::docks::PROPS, super::docks::PEN_TAB);
        if crate::theme::icon_text_button(ui, "curve", label, shown, tip).clicked() {
            let tab = if shown { 0 } else { super::docks::PEN_TAB };
            self.show_dock_tab(ui.ctx(), super::docks::PROPS, tab);
        }
    }

    /// Loads the saved curve once, before anything shapes a pressure reading.
    pub(super) fn pen_curve_load(&mut self, ctx: &egui::Context) {
        if !self.pen_curve_loaded {
            self.pen_curve_loaded = true;
            if let Some(c) = ctx.data_mut(|m| m.get_persisted::<PenCurve>(egui::Id::unique(CURVE_KEY))) {
                self.pen_curve = c;
            }
        }
    }

    /// The Pen pressure tab of the Tool properties dock: the curve, its two settings and the calibration pad.
    pub(super) fn pen_curve_page(&mut self, ui: &mut egui::Ui) {
        let before = self.pen_curve;
        super::docks::dock_form(ui, |ui| {
            self.curve_graph(ui);
            ui.add_space(crate::theme::SPACE_M);
            let c = &mut self.pen_curve;
            ui.add(crate::theme::BarSlider::new(&mut c.gamma, GAMMA_RANGE.0..=GAMMA_RANGE.1, "Curve").icon("curve", GROUP_2).decimals(2))
                .on_hover_text("Below 1 a light touch draws strongly; above 1 it needs a harder press");
            let mut full = c.hi * 100.0;
            let bar = crate::theme::BarSlider::new(&mut full, HI_MIN * 100.0..=100.0, "Full at").icon("pen", GROUP_5).suffix(" %");
            if ui.add(bar).on_hover_text("The pressure your pen reaches at its hardest counts as full").changed() {
                c.hi = (full / 100.0).max(c.lo + 0.05);
            }
            self.calibration_pad(ui);
            if !self.pen_curve.is_default() && crate::theme::btn_icon(ui, "undo", GROUP_5, "Reset").clicked() {
                self.pen_curve = PenCurve::default();
            }
        });
        if self.pen_curve != before {
            ui.ctx().data_mut(|m| m.insert_persisted(egui::Id::unique(CURVE_KEY), self.pen_curve));
        }
    }

    fn curve_graph(&self, ui: &mut egui::Ui) {
        let (rect, _) = ui.allocate_exact_size(vec2(GRAPH_SIDE, GRAPH_SIDE), egui::Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, 0.0, crate::theme::BACKGROUND);
        let faint = egui::Stroke::new(1.0, crate::theme::a(crate::theme::TEXT_MUTED, 50));
        p.line_segment([rect.left_bottom(), rect.right_top()], faint);
        let at = |x: f32, y: f32| pos2(rect.left() + x * rect.width(), rect.bottom() - y * rect.height());
        let line: Vec<_> = (0..=CURVE_STEPS)
            .map(|i| {
                let x = i as f32 / CURVE_STEPS as f32;
                at(x, self.pen_curve.apply(x))
            })
            .collect();
        p.add(egui::Shape::line(line, egui::Stroke::new(1.5, GROUP_2)));
        if let Some(raw) = self.pressure {
            let dot = at(raw.clamp(0.0, 1.0), self.pen_curve.apply(raw));
            p.circle_filled(dot, 4.0, GROUP_5);
        }
    }

    /// The test stroke: draw on the pad with the pen as hard and as light as usual; lifting the pen sets the curve.
    fn calibration_pad(&mut self, ui: &mut egui::Ui) {
        let (rect, resp) = ui.allocate_exact_size(vec2(GRAPH_SIDE, PAD_H), egui::Sense::click_and_drag());
        let active = resp.dragged();
        if resp.drag_started() {
            self.pen_cal.clear();
        }
        if active && let Some(p) = self.pressure {
            self.pen_cal.push(p);
        }
        if resp.drag_stopped()
            && let Some(c) = PenCurve::calibrated(&self.pen_cal)
        {
            self.pen_curve = c;
        }
        let p = ui.painter();
        p.rect_filled(rect, 0.0, crate::theme::BACKGROUND);
        p.rect_stroke(rect, 0.0, egui::Stroke::new(1.0, if active { GROUP_5 } else { crate::theme::TEXT_MUTED }), egui::StrokeKind::Inside);
        crate::theme::glyph(p, "pen", rect.center(), crate::theme::TEXT_MUTED);
        resp.on_hover_text("Scribble here, light to hard, and the curve fits your pen");
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/pen_curve/tests.rs"]
mod tests;
