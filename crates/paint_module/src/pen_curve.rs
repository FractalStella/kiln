//! How hard the pen counts as pressing, the same for every brush: a pen that never reaches its full pressure, or that feels too
//! stiff or too soft, is set right once.
use crate::module::Paint;
use egui::{Sense, Stroke, StrokeKind, Ui, vec2};
use kiln_controls::{Button, Slider, by_hand, tip};
use kiln_look::Icon;
use kiln_look::colours::{BACKGROUND, GROUP_2, GROUP_5, TEXT_MUTED};
use kiln_look::sizes::{BORDER, ROUND, gap};
use kiln_work::curve::CurveView;
use serde::{Deserialize, Serialize};
use std::ops::RangeInclusive;

/// So many readings a test stroke has to have to say something about the pen.
const LEAST_READINGS: usize = 8;
/// Its hardest press is the one that this part of the readings are below: a single spike does not count.
const HARDEST: f32 = 0.97;
/// What can be set for the bend, and the least pressure that counts as full.
const BENDS: RangeInclusive<f32> = 0.4..=2.5;
const LEAST_FULL: f32 = 0.3;
/// The least room between the lightest and the hardest press.
const ROOM: f32 = 0.05;
/// How large the graph is, how high the pad, and in how many pieces the curve is drawn.
const GRAPH: f32 = 180.0;
const PAD: f32 = 70.0;
const PIECES: usize = 48;

/// What the brushes see of a pressure.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PenCurve {
    /// The pressure counts at all. Else every press is a full one.
    pub counts: bool,
    /// The lightest reading that counts, and the one that counts as full.
    pub lightest: f32,
    pub full: f32,
    /// Below 1 a light touch draws strongly, above 1 it takes a harder press.
    pub bend: f32,
}

impl Default for PenCurve {
    fn default() -> PenCurve {
        PenCurve { counts: true, lightest: 0.0, full: 1.0, bend: 1.0 }
    }
}

impl PenCurve {
    pub fn shape(&self, pressure: f32) -> f32 {
        if !self.counts {
            return 1.0;
        }
        let room = (self.full - self.lightest).max(ROOM);
        ((pressure - self.lightest) / room).clamp(0.0, 1.0).powf(self.bend.clamp(*BENDS.start(), *BENDS.end()))
    }

    /// The curve for a test stroke: its hardest press becomes a full one, its lightest the least that counts, and the one in the
    /// middle comes out at half. None when it has too few readings.
    pub fn fitting(readings: &[f32]) -> Option<PenCurve> {
        let mut all: Vec<f32> = readings.iter().copied().filter(|one| one.is_finite() && *one > 0.0).map(|one| one.min(1.0)).collect();
        if all.len() < LEAST_READINGS {
            return None;
        }
        all.sort_by(f32::total_cmp);
        let at = |part: f32| all[((all.len() - 1) as f32 * part).round() as usize];
        let full = at(HARDEST).max(LEAST_FULL);
        let lightest = all[0].min(full - ROOM).max(0.0);
        let middle = ((at(0.5) - lightest) / (full - lightest).max(ROOM)).clamp(0.02, 0.98);
        let bend = (0.5f32.ln() / middle.ln()).clamp(*BENDS.start(), *BENDS.end());
        Some(PenCurve { counts: true, lightest, full, bend })
    }
}

impl Paint {
    /// The button in the bar, whose menu has all of it. Gives what the user changed it to.
    pub(crate) fn pen_button(ui: &mut Ui, now: PenCurve, pressure: Option<f32>) -> Option<PenCurve> {
        let mut new = now;
        let button = Button::icon(Icon::Pressure, "Pen pressure").tip("How hard the pen has to press, for every brush");
        button.menu_that_stays(ui, |ui| {
            ui.set_width(GRAPH + 2.0 * gap::XXL);
            ui.spacing_mut().item_spacing.y = gap::S;
            Button::quiet("The pen's pressure counts").with_icon(Icon::Pen).switches(&mut new.counts).show(ui);
            let places = (0..=PIECES).map(|n| n as f32 / PIECES as f32);
            let line: Vec<[f32; 2]> = places.map(|x| [x, new.shape(x)]).collect();
            let marker = pressure.map(|raw| [raw.clamp(0.0, 1.0), new.shape(raw)]);
            let graph = CurveView::new("Pressure of the pen", 0.0..=1.0, 0.0..=1.0, &line, GRAPH);
            graph.square().diagonal().colour(GROUP_2).marker(marker).show(ui);
            let (on, why) = (new.counts, "The pressure does not count");
            let bend = Slider::new(&mut new.bend, BENDS, "Curve").decimals(2);
            bend.tip("Below 1 a light touch draws strongly, above 1 it takes a harder press").on_if(on).why_off(why).show(ui);
            let full = Slider::new(&mut new.full, LEAST_FULL..=1.0, "Full at").percent();
            if full.tip("This pressure of your pen counts as a full one").on_if(on).why_off(why).show(ui).changed() {
                new.full = new.full.max(new.lightest + ROOM);
            }
            if on && let Some(fitting) = pad(ui, pressure) {
                new = fitting;
            }
            let usual = PenCurve::default();
            let reset = Button::quiet("Reset").with_icon(Icon::Reset).on_if(new != usual).why_off("This is how it is at first");
            if reset.show(ui).clicked() {
                new = usual;
            }
        });
        (new != now).then_some(new)
    }
}

/// A place to scribble on with the pen, light and hard. Gives the curve that fits it once the pen lifts.
fn pad(ui: &mut Ui, pressure: Option<f32>) -> Option<PenCurve> {
    let (name, readings) = ("Scribble here", ui.scope_id().with("readings"));
    let resp = by_hand::area(ui, vec2(ui.available_width(), PAD), Sense::click_and_drag(), name);
    if resp.drag_started() {
        ui.data_mut(|data| data.insert_temp(readings, Vec::<f32>::new()));
    }
    if let Some(pressure) = pressure.filter(|_| resp.dragged()) {
        ui.data_mut(|data| data.get_temp_mut_or_default::<Vec<f32>>(readings).push(pressure));
    }
    let p = ui.painter();
    let edge = if resp.dragged() { GROUP_5 } else { TEXT_MUTED };
    p.rect(resp.rect, ROUND, BACKGROUND, Stroke::new(BORDER, edge), StrokeKind::Inside);
    Icon::Pen.draw(p, resp.rect.center(), TEXT_MUTED);
    let is_over = resp.drag_stopped();
    tip::titled(resp, name, "With your pen, from light to hard: the curve then fits it");
    is_over.then(|| ui.data(|data| data.get_temp::<Vec<f32>>(readings))).flatten().and_then(|all| PenCurve::fitting(&all))
}
