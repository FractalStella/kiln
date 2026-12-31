//! The developer overlay's timings (Ctrl+Shift+D): how fast Kiln's window is drawn, how much of a frame is Kiln's own
//! work, and how old the pen's points are when a frame takes them. The rest of a frame is spent on the graphics card
//! and waiting for the screen, so a slow frame with little work of Kiln's points there.
use super::theme;
use crate::util::text::pl;
use eframe::{egui, egui_wgpu};
use std::collections::VecDeque;
use std::time::Instant;

/// How many frames the figures are taken over.
const KEPT: usize = 120;
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sample {
    /// From the frame before to this one, in milliseconds.
    pub gap: f32,
    /// Kiln's own work, without the wait for the screen.
    pub work: f32,
    /// The pen points the frame took, and how long the oldest had waited, in milliseconds.
    pub points: u32,
    pub waited: f32,
}

#[derive(Default)]
pub struct FrameStats {
    last: Option<Instant>,
    frame: u64,
    samples: VecDeque<Sample>,
    /// The widest the text was, so the card does not change size as the figures do.
    width: f32,
}

impl FrameStats {
    /// Called at the end of every pass of the main window: notes the frame, and shows the overlay while it is on.
    /// `work` is eframe's time for the frame before, in seconds; `lift` keeps clear of what else is in the corner.
    pub fn frame(&mut self, ctx: &egui::Context, work: Option<f32>, card: &egui_wgpu::wgpu::Adapter, lift: f32) {
        if !theme::dev() {
            *self = Self::default();
            return;
        }
        let frame = ctx.cumulative_frame_nr();
        if self.frame != frame {
            self.frame = frame;
            let (points, waited) = crate::platform::tablet::take_fed();
            // Kiln draws only when something changes, so only frames in a row with a moving pointer are timed: the
            // time before the first of them was spent idle.
            // Not egui's `is_moving`: it forgets the movement within a slow frame, so a freeze was left out.
            let moving = points > 0 || ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::PointerMoved(_))));
            let now = Instant::now();
            let before = std::mem::replace(&mut self.last, moving.then_some(now));
            if let Some(before) = before.filter(|_| moving) {
                let gap = (now - before).as_secs_f32() * 1000.0;
                self.samples.push_back(Sample { gap, work: work.unwrap_or(0.0) * 1000.0, points, waited });
                if self.samples.len() > KEPT {
                    self.samples.pop_front();
                }
            }
        }
        let (windows, size) = ctx.input(|i| (i.raw.viewports.len(), i.content_rect().size() * i.pixels_per_point()));
        let plural = if windows == 1 { "" } else { "s" };
        let place = format!("{}, {windows} window{plural}, {:.0} × {:.0}", card.get_info().name, size.x, size.y);
        let lines = summary(self.samples.make_contiguous(), crate::platform::tablet::counts_points());
        egui::Area::new(egui::Id::unique("kiln_frame_stats"))
            .anchor(egui::Align2::LEFT_BOTTOM, egui::vec2(theme::PAGE_GAP, -theme::PAGE_GAP * 2.0 - lift))
            .order(egui::Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                theme::card().show(ui, |ui| {
                    ui.set_min_width(self.width);
                    for line in lines.into_iter().chain([place]) {
                        ui.add(egui::Label::new(egui::RichText::new(line).color(theme::TEXT)).extend());
                    }
                    self.width = ui.min_rect().width();
                });
            });
    }
}

/// The figures as lines of text. `counts` is false where Kiln cannot count the pen's points.
pub fn summary(samples: &[Sample], counts: bool) -> [String; 3] {
    let pen: Vec<&Sample> = samples.iter().filter(|s| s.points > 0).collect();
    let pen = if !counts {
        "Pen points are only counted on Wayland".into()
    } else if pen.is_empty() {
        "No pen points".into()
    } else {
        let points = pen.iter().map(|s| s.points).sum::<u32>() as f32 / pen.len() as f32;
        let waited = pen.iter().map(|s| s.waited).fold(0.0, f32::max);
        pl(format!("Pen {points:.1} point(s) a frame, longest wait {waited:.0} ms"))
    };
    if samples.is_empty() {
        return ["Draw or move the pointer to time frames".into(), "Kiln's work not timed yet".into(), pen];
    }
    let mean = |f: fn(&Sample) -> f32| samples.iter().map(f).sum::<f32>() / samples.len() as f32;
    let (gap, work) = (mean(|s| s.gap), mean(|s| s.work));
    let slowest = samples.iter().map(|s| s.gap).fold(0.0, f32::max);
    [
        pl(format!("{:.0} frame(s) a second, slowest frame {slowest:.0} ms", 1000.0 / gap.max(0.1))),
        format!("Kiln's work {work:.1} ms, graphics card and screen {:.1} ms", (gap - work).max(0.0)),
        pen,
    ]
}

#[cfg(test)]
#[path = "../../tests/unit/ui/frame_stats/tests.rs"]
mod tests;
