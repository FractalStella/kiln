//! The developer overlay's timings (Ctrl+Shift+D): how fast Kiln's window is drawn, how much of a frame is Kiln's own
//! work, and how old the pen's points are when a frame takes them. The rest of a frame is spent on the graphics card
//! and waiting for the screen, so a slow frame with little work of Kiln's points there.
use super::theme;
use eframe::{egui, egui_wgpu};
use std::collections::VecDeque;
use std::time::Instant;

/// How many frames the figures are taken over.
const KEPT: usize = 120;
/// Frames further apart than this had nothing to draw in between: the gap is no frame time.
const IDLE_MS: f32 = 250.0;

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
}

impl FrameStats {
    /// Called at the end of every pass of the main window: notes the frame, and shows the overlay while it is on.
    /// `work` is eframe's time for the frame before, in seconds.
    pub fn frame(&mut self, ctx: &egui::Context, work: Option<f32>, card: &egui_wgpu::wgpu::Adapter) {
        if !theme::dev() {
            *self = Self::default();
            return;
        }
        let frame = ctx.cumulative_frame_nr();
        if self.frame != frame {
            self.frame = frame;
            let now = Instant::now();
            let gap = self.last.replace(now).map_or(f32::MAX, |t| (now - t).as_secs_f32() * 1000.0);
            let (points, waited) = crate::platform::tablet::take_fed();
            if gap < IDLE_MS {
                self.samples.push_back(Sample { gap, work: work.unwrap_or(0.0) * 1000.0, points, waited });
                if self.samples.len() > KEPT {
                    self.samples.pop_front();
                }
            }
        }
        let (windows, size) = ctx.input(|i| (i.raw.viewports.len(), i.content_rect().size() * i.pixels_per_point()));
        let mut lines = summary(self.samples.make_contiguous());
        lines.push(format!(
            "{}, {windows} window{}, {:.0} × {:.0}",
            card.get_info().name,
            if windows == 1 { "" } else { "s" },
            size.x,
            size.y
        ));
        egui::Area::new(egui::Id::unique("kiln_frame_stats"))
            .anchor(egui::Align2::LEFT_BOTTOM, egui::vec2(theme::PAGE_GAP, -theme::PAGE_GAP * 2.0))
            .order(egui::Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                theme::card().show(ui, |ui| {
                    for line in lines {
                        ui.add(egui::Label::new(egui::RichText::new(line).color(theme::TEXT)).extend());
                    }
                });
            });
    }
}

/// The figures as lines of text; one line when there are none yet.
pub fn summary(samples: &[Sample]) -> Vec<String> {
    if samples.is_empty() {
        return vec!["No frames timed yet".into()];
    }
    let mean = |f: fn(&Sample) -> f32| samples.iter().map(f).sum::<f32>() / samples.len() as f32;
    let (gap, work) = (mean(|s| s.gap), mean(|s| s.work));
    let slowest = samples.iter().map(|s| s.gap).fold(0.0, f32::max);
    let mut out = vec![
        format!("{:.0} frames a second, slowest frame {slowest:.0} ms", 1000.0 / gap.max(0.1)),
        format!("Kiln {work:.1} ms, graphics card and screen {:.1} ms", (gap - work).max(0.0)),
    ];
    let pen: Vec<&Sample> = samples.iter().filter(|s| s.points > 0).collect();
    out.push(if pen.is_empty() {
        "No pen points".into()
    } else {
        let points = pen.iter().map(|s| s.points).sum::<u32>() as f32 / pen.len() as f32;
        let waited = pen.iter().map(|s| s.waited).fold(0.0, f32::max);
        format!("Pen {points:.1} points a frame, longest wait {waited:.0} ms")
    });
    out
}

#[cfg(test)]
#[path = "../../tests/unit/ui/frame_stats/tests.rs"]
mod tests;
