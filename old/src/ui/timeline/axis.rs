//! Time to pixels and back. Pure, so it is tested without a window.
use crate::ui::touchpad::Scroll;
use eframe::egui;

/// The least room between two numbers on the ruler.
const LABEL_ROOM: f32 = 48.0;
/// The least room between two dots on the ruler.
const DOT_ROOM: f32 = 10.0;
/// The most one frame is zoomed in to.
const FRAME_MOST: f32 = 60.0;
/// How fast the wheel zooms.
const WHEEL_ZOOM: f32 = 0.004;
/// The step of the ruler past one second, in seconds.
const LONG_STEPS: [i64; 8] = [2, 5, 10, 30, 60, 120, 300, 600];

/// Where a time stands on screen, this frame. Times are in seconds; frames count from 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Axis {
    /// The pixels the time runs over.
    pub left: f32,
    pub right: f32,
    /// The time at `left`.
    pub start: f32,
    /// Pixels per second.
    pub scale: f32,
    pub length: f32,
    pub fps: f32,
}

impl Axis {
    pub fn x(&self, time: f32) -> f32 {
        self.left + (time - self.start) * self.scale
    }
    /// The time at `x`, also outside the clip.
    pub fn at(&self, x: f32) -> f32 {
        (x - self.left) / self.scale + self.start
    }
    /// The time at `x`, kept inside the clip.
    pub fn time(&self, x: f32) -> f32 {
        self.at(x).min(self.length).max(0.0)
    }
    /// The nearest frame to `time`, as a time inside the clip.
    pub fn snap(&self, time: f32) -> f32 {
        ((time * self.fps).round() / self.fps).min(self.length).max(0.0)
    }
    /// The frame nearest to `time`.
    pub fn frame(&self, time: f32) -> i64 {
        (time * self.fps).round() as i64
    }
    /// Whether `x` is on the visible part, with `slack` pixels over at both ends.
    pub fn shows(&self, x: f32, slack: f32) -> bool {
        x >= self.left - slack && x <= self.right + slack
    }
    /// How many frames apart the ruler's numbers and its dots are: whole parts of a second, then whole seconds.
    pub fn steps(&self) -> (i64, i64) {
        let second = self.fps.round().max(1.0) as i64;
        let steps: Vec<i64> = (1..=second).filter(|f| second % f == 0).chain(LONG_STEPS.map(|s| s * second)).collect();
        let frame = self.scale / self.fps;
        let first = |room: f32| steps.iter().copied().find(|s| *s as f32 * frame >= room).unwrap_or(LONG_STEPS[7] * second);
        let label = first(LABEL_ROOM);
        let dot = steps.iter().copied().find(|s| label % s == 0 && *s as f32 * frame >= DOT_ROOM).unwrap_or(label);
        (label, dot)
    }
}

/// How far a timeline is zoomed in and scrolled; the module keeps it. At zoom 1 the whole clip fits.
#[derive(Clone, Debug)]
pub struct View {
    zoom: f32,
    start: f32,
    most: f32,
    /// The scale while the clip's end is dragged: without it the clip would shrink under the pointer.
    held: Option<f32>,
    last: Option<Axis>,
}

impl Default for View {
    fn default() -> Self {
        View { zoom: 1.0, start: 0.0, most: 1.0, held: None, last: None }
    }
}

impl View {
    /// The scale for a clip drawn from `left` to `right`. Keeps the zoom and the scroll inside the clip.
    pub fn axis(&mut self, left: f32, right: f32, length: f32, fps: f32) -> Axis {
        let room = (right - left).max(1.0);
        let fps = fps.max(1.0);
        let fit = room / length.max(1.0 / fps);
        self.most = (FRAME_MOST * fps / fit).max(1.0);
        self.zoom = self.zoom.min(self.most).max(1.0);
        let scale = self.held.unwrap_or(fit * self.zoom);
        if self.held.is_none() {
            self.start = self.start.min(length - room / scale).max(0.0);
        }
        let axis = Axis { left, right, start: self.start, scale, length, fps };
        self.last = Some(axis);
        axis
    }
    /// Shows the whole clip.
    pub fn fit(&mut self) {
        self.zoom = 1.0;
        self.start = 0.0;
    }
    pub fn zoom(&self) -> f32 {
        self.zoom
    }
    /// The most this clip can be zoomed in.
    pub fn most(&self) -> f32 {
        self.most
    }
    pub(super) fn hold(&mut self, scale: Option<f32>) {
        self.held = scale;
    }
    pub(super) fn scroll_to(&mut self, start: f32) {
        self.start = start;
    }
    /// Zooms to `zoom`, keeping the time under `x` where it is.
    pub fn zoom_at(&mut self, zoom: f32, axis: &Axis, x: f32) {
        let zoom = zoom.min(self.most).max(1.0);
        let scale = axis.scale * zoom / self.zoom;
        self.start = axis.at(x) - (x - axis.left) / scale;
        self.zoom = zoom;
    }
    /// Zooms around the middle of what is visible.
    pub fn zoom_to(&mut self, zoom: f32) {
        if let Some(axis) = self.last {
            self.zoom_at(zoom, &axis, (axis.left + axis.right) / 2.0);
        }
    }
    /// A wheel over the lanes zooms around the pointer at `x`, a touchpad scrolls. Returns the up and down part of the
    /// touchpad's scroll, for the rows.
    pub fn wheel(&mut self, ui: &egui::Ui, axis: &Axis, x: f32) -> f32 {
        let scroll = Scroll::of(ui.ctx());
        let factor = (scroll.wheel * WHEEL_ZOOM).exp() * ui.input(|i| i.zoom_delta());
        // Shift turns a wheel sideways; that scrolls like a touchpad.
        let sideways = if scroll.pan.x != 0.0 { scroll.pan.x } else { ui.input(|i| i.smooth_scroll_delta.x) };
        if factor != 1.0 {
            self.zoom_at(self.zoom * factor, axis, x);
        }
        self.start -= sideways / axis.scale;
        scroll.pan.y
    }
}
