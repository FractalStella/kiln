//! How fast Kiln draws, over everything else (Ctrl+Shift+D): to see what makes it slow.
use egui::{Align2, Area, Context, FontId, Id, Order, Sense, vec2};
use kiln_commands::Fixed;
use kiln_look::card;
use kiln_look::colours::TEXT;
use kiln_look::sizes::{TOP_BAR, gap, text};
use std::collections::VecDeque;

/// How many frames it looks back.
const FRAMES: usize = 120;

/// The numbers of the last frames.
#[derive(Default)]
pub struct Timings {
    open: bool,
    /// How long each took on the processor, in seconds, and when it was drawn.
    frames: VecDeque<(f32, f64)>,
}

impl Timings {
    /// Notes how long the last frame took, hears the key, and draws the numbers while they are on.
    pub fn show(&mut self, ctx: &Context, took: Option<f32>) {
        if Fixed::Timings.pressed(ctx) {
            self.open = !self.open;
        }
        self.frames.push_back((took.unwrap_or_default(), ctx.input(|i| i.time)));
        if self.frames.len() > FRAMES {
            self.frames.pop_front();
        }
        if !self.open {
            return;
        }
        let area = Area::new(Id::unique("kiln_timings")).order(Order::Tooltip).interactable(false).sense(Sense::hover());
        area.anchor(Align2::RIGHT_TOP, vec2(-gap::M, TOP_BAR + gap::M)).show(ctx, |ui| {
            card().inner_margin(gap::M).show(ui, |ui| {
                ui.label(egui::RichText::new(self.words()).font(FontId::monospace(text::SMALL)).color(TEXT));
            });
        });
    }

    /// What it says. Kiln only draws when something changes, so few frames in a second are no fault.
    pub fn words(&self) -> String {
        let times = || self.frames.iter().map(|(took, _)| took * 1000.0);
        let count = self.frames.len().max(1);
        let average = times().sum::<f32>() / count as f32;
        let span = self.frames.back().zip(self.frames.front()).map_or(0.0, |((_, last), (_, first))| last - first);
        let rate = if span > 0.0 { (count - 1) as f64 / span } else { 0.0 };
        let slowest = times().fold(0.0, f32::max);
        format!("Frame    {average:.1} ms\nSlowest  {slowest:.1} ms\nFrames   {rate:.0} per second")
    }
}
