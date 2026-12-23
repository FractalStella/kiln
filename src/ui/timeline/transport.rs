//! The play buttons, the clip's frame, length and speed, and the zoom: what stands in the bar above a timeline.
use super::{Shape, View};
use crate::theme::{self, size};
use eframe::egui::{self, Stroke, pos2, vec2};

const FPS_MOST: f32 = 240.0;
/// The longest clip that can be typed, in seconds.
const LONGEST: f32 = 600.0;
const ZOOM_W: f32 = 80.0;

/// The keys of the play buttons, for their tooltips. Each module has its own; empty for none.
#[derive(Clone, Copy, Default)]
pub struct Hints {
    pub start: &'static str,
    pub key_before: &'static str,
    pub back: &'static str,
    pub play: &'static str,
    pub on: &'static str,
    pub key_after: &'static str,
    pub end: &'static str,
}

/// What the bar changed.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Moved {
    /// `time` was changed.
    pub time: bool,
    /// Play or Pause was pressed: the module starts or stops.
    pub play: bool,
    /// The length, the speed or the loop was changed.
    pub clip: bool,
    /// The change is finished: time for an undo step.
    pub done: bool,
}

/// Start, key before, a frame back, play, a frame on, key after, end. `keys` are the times of the clip's keys, in
/// order; None leaves the two key buttons out. "A frame on" may pass `length`: a module that stops there clamps it.
pub fn play_buttons(
    ui: &mut egui::Ui,
    time: &mut f32,
    playing: bool,
    (length, fps): (f32, f32),
    keys: Option<&[f32]>,
    hints: &Hints,
) -> Moved {
    let mut moved = Moved::default();
    let frame = 1.0 / fps.max(1.0);
    let now = *time;
    let mut step = |ui: &mut egui::Ui, icon: &str, name: &str, key: &str, to: Option<f32>| {
        let tip = if key.is_empty() { name.to_string() } else { format!("{name}  {key}") };
        if theme::symbol_button(ui, false, name, |p, c, ink| theme::glyph(p, icon, c, ink)).on_hover_text(tip).clicked()
            && let Some(to) = to
        {
            *time = to;
            moved.time = true;
        }
    };
    step(ui, "skip_start", "Go to the start", hints.start, Some(0.0));
    if let Some(keys) = keys {
        step(ui, "key_before", "Go to the key before", hints.key_before, key_before(keys, now));
    }
    step(ui, "frame_back", "One frame back", hints.back, Some((now - frame).max(0.0)));
    let (icon, name, tip) = if playing { ("pause", "Pause", "Stop here") } else { ("play", "Play", "Play from the playhead") };
    let play = theme::tool_button(ui, icon, playing, name, hints.play, tip).clicked();
    step(ui, "frame_on", "One frame on", hints.on, Some(now + frame));
    if let Some(keys) = keys {
        step(ui, "key_after", "Go to the key after", hints.key_after, key_after(keys, now));
    }
    step(ui, "skip_end", "Go to the end", hints.end, Some(length));
    moved.play = play;
    moved
}

/// The last of `keys` before `time`.
pub(super) fn key_before(keys: &[f32], time: f32) -> Option<f32> {
    keys.iter().rev().copied().find(|k| *k < time - 1e-4)
}
/// The first of `keys` after `time`.
pub(super) fn key_after(keys: &[f32], time: f32) -> Option<f32> {
    keys.iter().copied().find(|k| *k > time + 1e-4)
}

/// What a clip lets the user change beside its keys. The length is in seconds, and shown in frames.
pub struct Clip<'a> {
    pub length: &'a mut f32,
    pub fps: &'a mut f32,
    pub looped: &'a mut bool,
}

impl Moved {
    pub fn and(self, other: Moved) -> Moved {
        Moved { time: self.time || other.time, play: self.play || other.play, clip: self.clip || other.clip, done: self.done || other.done }
    }
}

/// Loop, then "Frame 9 of 24 at 24 fps", each number a field. `locked` greys the frame and says why. `short`
/// leaves out "Frame" and "at", for a narrow window.
pub fn clip_fields(ui: &mut egui::Ui, time: &mut f32, clip: Clip, locked: Option<&str>, short: bool) -> Moved {
    let mut moved = Moved::default();
    if theme::icon_toggle(ui, clip.looped, "loop", "Play the clip in a loop, here and in the game").changed() {
        moved.clip = true;
        moved.done = true;
    }
    let muted = |ui: &mut egui::Ui, text: &str| ui.label(egui::RichText::new(text).color(theme::TEXT_MUTED));
    let fps = clip.fps.max(1.0);
    let last = (*clip.length * fps).round() as i64;
    let mut frame = (*time * fps).round() as i64;
    if !short {
        muted(ui, "Frame");
    }
    theme::enabled_group(ui, locked.is_none(), locked.unwrap_or_default(), |ui| {
        let tip = format!("The playhead's frame, {:.2} s", *time);
        let field = ui.add(theme::drag_value(&mut frame).range(0..=last.max(0)).speed(0.2)).on_hover_text(tip);
        if field.changed() {
            *time = (frame as f32 / fps).min(*clip.length);
            moved.time = true;
        }
    });
    muted(ui, "of");
    let mut frames = last;
    let most = (LONGEST * fps) as i64;
    let tip = format!("The clip's last frame, {:.2} s", *clip.length);
    let field = ui.add(theme::drag_value(&mut frames).range(1..=most).speed(0.2)).on_hover_text(tip);
    if field.changed() {
        *clip.length = frames as f32 / fps;
        moved.clip = true;
    }
    moved.done |= field.drag_stopped() || field.lost_focus();
    if !short {
        muted(ui, "at");
    }
    let field = ui
        .add(theme::drag_value(clip.fps).range(1.0..=FPS_MOST).speed(0.2).max_decimals(0).suffix(" fps"))
        .on_hover_text("Frames per second. The clip keeps its length in seconds");
    moved.clip |= field.changed();
    moved.done |= field.drag_stopped() || field.lost_focus();
    moved
}

/// The zoom of a timeline, a magnifier and a bar: at the left end the whole clip fits.
pub fn zoom_slider(ui: &mut egui::Ui, view: &mut View) {
    let most = view.most().ln();
    let mut at = if most > 0.0 { view.zoom().ln() / most } else { 0.0 };
    let room = vec2(size::ICON + size::GAP_S + ZOOM_W, ui.spacing().interact_size.y);
    // Its own direction: the bars lay their right slot out from the end, a menu from the start.
    let changed = ui.allocate_ui_with_layout(room, egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = size::GAP_S;
        ui.spacing_mut().slider_width = ZOOM_W;
        let (icon, _) = ui.allocate_exact_size(egui::Vec2::splat(size::ICON), egui::Sense::hover());
        theme::glyph(ui.painter(), "search", icon.center(), theme::TEXT_SECONDARY);
        let slider = theme::slider(&mut at, 0.0..=1.0).named("Zoom").show_value(false);
        ui.add_enabled(most > 0.0, slider)
            .on_hover_text("Zoom the timeline (wheel). Double-click the ruler to fit the clip")
            .on_disabled_hover_text("The whole clip shows already")
            .changed()
    });
    if changed.inner {
        view.zoom_to((at * most).exp());
    }
}

/// The small diamond beside a value: filled when the value has a key at the playhead.
pub fn key_button(ui: &mut egui::Ui, keyed: bool, tip: &str) -> egui::Response {
    let (rect, resp) = theme::kit::hand_drawn(ui, vec2(size::CONTROL, size::FIELD_H), egui::Sense::click(), tip);
    let c = rect.center();
    if keyed {
        super::key(ui.painter(), c, Shape::Diamond, resp.hovered(), false, false);
    } else {
        const R: f32 = 5.0;
        let points = vec![pos2(c.x, c.y - R), pos2(c.x + R, c.y), pos2(c.x, c.y + R), pos2(c.x - R, c.y)];
        let ink = if resp.hovered() { theme::TEXT } else { theme::TEXT_MUTED };
        ui.painter().add(egui::Shape::closed_line(points, Stroke::new(1.3, ink)));
    }
    resp.on_hover_text(tip)
}
