//! Speech bubble settings, a part of the text settings.
use super::rows::{bar, colour, tile};
use super::*;
use crate::gfx::lettering::bubble::{Bubble, Shape, Stroke, Tail, TailKind};
use crate::theme::{self, kit};

const SHAPES: [(Shape, &str); 8] = [
    (Shape::Oval, "Speech"),
    (Shape::Round, "Rounded box"),
    (Shape::Caption, "Caption box"),
    (Shape::Cloud, "Thought cloud"),
    (Shape::Shout, "Shout"),
    (Shape::Flash, "Flash"),
    (Shape::Wavy, "Wavy"),
    (Shape::Electric, "Electric"),
];

/// A small bubble with nothing in it, for its tile.
fn empty(ui: &egui::Ui, bubble: Bubble) -> Block {
    let scale = ui.ctx().pixels_per_point();
    let mut b = Block::new([0.0, -3.0 * scale], Look { size: 13.0 * scale, ..Look::default() });
    let tails = vec![Tail { tip: [-9.0 * scale, 19.0 * scale], kind: bubble.tail_kind(), ..Tail::default() }];
    b.bubble = Some(Bubble { line: 1.4 * scale, stretch: [2.0, 1.15], tails, ..bubble });
    b
}

impl Letters {
    pub(super) fn bubble_rows(&mut self, ui: &mut egui::Ui) {
        theme::section(ui, "Speech bubble");
        let now = self.block.bubble.as_ref().map(|b| b.shape);
        let mut pick = None;
        ui.horizontal_wrapped(|ui| {
            for (shape, name) in SHAPES {
                let b = empty(ui, Bubble::of(shape));
                if tile(ui, &mut self.previews, &b, ("bubble", name), now == Some(shape)).clicked() {
                    pick = Some(shape);
                }
            }
        });
        if let Some(shape) = pick {
            // The colours, the line and the tails stay with another shape; a click on the one it has takes it away.
            let new = Bubble::of(shape);
            let made = match &self.block.bubble {
                Some(b) if b.shape == shape => None,
                Some(b) => Some(Bubble { shape, spikes: new.spikes, reach: new.reach, pad: new.pad, ..b.clone() }),
                None => {
                    let size = self.block.size();
                    let tip = [-size * 1.2, size * 3.2];
                    let tails = if shape == Shape::Caption { vec![] } else { vec![Tail { tip, kind: new.tail_kind(), ..Tail::default() }] };
                    Some(Bubble { line: (size * 0.07).max(1.0).round(), tails, ..new })
                }
            };
            self.set_bubble(made);
        }
        let Some(b) = &mut self.block.bubble else { return };
        colour(ui, &mut b.fill, "Fill", "The bubble's colour; make it see-through with its opacity");
        colour(ui, &mut b.ink, "Line", "The line's colour");
        bar(ui, &mut b.line, 0.0..=40.0, " px", "Line width", "How thick the line is; 0 for none");
        let ways = [
            (Stroke::Solid, "", "Solid", "One plain line"),
            (Stroke::Dashed, "", "Dashed", "Dashes, for a whisper"),
            (Stroke::Double, "", "Double", "A second thin line inside"),
            (Stroke::Pen, "", "Pen", "Thicker on one side, as a pen draws it"),
        ];
        kit::prop_row(ui, "Line style", "How the line is drawn", |ui| theme::segmented_icons(ui, &mut b.stroke, &ways));
        bar(ui, &mut b.pad, 0.0..=200.0, " %", "Room", "Room between the words and the bubble's edge");
        bar(ui, &mut b.wobble, 0.0..=100.0, " %", "Hand-drawn", "An unsteady line, as drawn by hand");
        if b.spiky() {
            let mut spikes = b.spikes as f32;
            bar(ui, &mut spikes, 5.0..=160.0, "", "Points", "How many bumps or spikes it has");
            b.spikes = spikes.round() as u32;
        }
        if b.shape != Shape::Oval && b.shape != Shape::Caption {
            let (name, tip) =
                if b.spiky() { ("Reach", "How far the bumps or spikes stand out") } else { ("Corners", "How round the corners are") };
            bar(ui, &mut b.reach, 0.0..=100.0, " %", name, tip);
        }
        if b.shape != Shape::Oval && theme::icon_text_button(ui, "refresh", "Redraw edge", false, "Draws the edge another way").clicked() {
            b.seed = b.seed.wrapping_add(1);
        }
        self.tail_rows(ui);
    }

    fn tail_rows(&mut self, ui: &mut egui::Ui) {
        let Some(b) = &mut self.block.bubble else { return };
        theme::section(ui, "Tails");
        let mut drop = None;
        for (n, t) in b.tails.iter_mut().enumerate() {
            let ways = [
                (TailKind::Point, "", "Point", "A pointed tail to the speaker"),
                (TailKind::Dots, "", "Dots", "Small bubbles, for a thought"),
                (TailKind::Thread, "", "Line", "A single line, for a voice from afar"),
            ];
            kit::prop_row(
                ui,
                &format!("Tail {}", n + 1),
                "Drag its tip on the canvas; drag the + under the bubble for another tail",
                |ui| {
                    theme::segmented_icons(ui, &mut t.kind, &ways);
                    if theme::icon_btn(ui, "delete", "Remove this tail").clicked() {
                        drop = Some(n);
                    }
                },
            );
            ui.push_id(n, |ui| {
                bar(ui, &mut t.bend, -100.0..=100.0, " %", "Bend", "How far it curves, and which way");
                if t.kind != TailKind::Thread {
                    bar(ui, &mut t.width, 5.0..=100.0, " %", "Thickness", "How thick it is where it leaves the bubble");
                }
            });
        }
        if let Some(n) = drop {
            b.tails.remove(n);
        }
    }
}
