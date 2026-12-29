//! What stands in the bar above a timeline: the play buttons, the frame, the length and speed of the clip, the zoom.
use super::{On, Shape, TimeView, draw};
use egui::{Align, Layout, Response, RichText, Sense, Shape as Drawn, Stroke, Ui, pos2, vec2};
use kiln_controls::{Button, Number, Slider, button, by_hand, tip};
use kiln_look::Icon;
use kiln_look::colours::{TEXT, TEXT_MUTED, TEXT_SECONDARY};
use kiln_look::sizes::{CONTROL, FIELD, ICON, gap};

const FASTEST: f32 = 240.0;
/// The longest clip that can be typed or dragged, in seconds.
pub(super) const LONGEST: f32 = 600.0;
const ZOOM_WIDE: f32 = 80.0;

/// The keys that the tooltips of the play buttons name. Each module has its own; empty for none.
#[derive(Clone, Copy, Debug, Default)]
pub struct PlayKeys {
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
    /// The time was changed.
    pub time: bool,
    /// Play or Pause was pressed: the module starts or stops.
    pub play: bool,
    /// The length, the speed or the loop was changed.
    pub clip: bool,
    /// The change is over: time for a step of undo.
    pub done: bool,
}

/// Start, key before, a frame back, play, a frame on, key after, end. `keys` are the times of the keys, in order; `None`
/// leaves the two buttons for them out. `clip` is its length in seconds and its frames per second. The time stays inside
/// the clip.
pub fn play_buttons(ui: &mut Ui, time: &mut f32, playing: bool, clip: (f32, f32), keys: Option<&[f32]>, names: &PlayKeys) -> Moved {
    let mut moved = Moved::default();
    let (length, frame) = (clip.0, 1.0 / clip.1.max(1.0));
    let now = *time;
    let mut step = |ui: &mut Ui, icon: Icon, name: &str, keys: &str, to: Option<f32>| {
        let clicked = Button::icon(icon, name).keys(keys).on_if(to.is_some()).why_off("There is no key on that side").show(ui).clicked();
        if let Some(to) = to.filter(|_| clicked) {
            *time = to.min(length).max(0.0);
            moved.time = true;
        }
    };
    step(ui, Icon::SkipStart, "Go to the start", names.start, Some(0.0));
    if let Some(keys) = keys {
        let before = keys.iter().rev().copied().find(|k| *k < now - 1e-4);
        step(ui, Icon::KeyBefore, "Go to the key before", names.key_before, before);
    }
    step(ui, Icon::FrameBack, "One frame back", names.back, Some(now - frame));
    let (icon, name) = if playing { (Icon::Pause, "Pause") } else { (Icon::Play, "Play") };
    let play = Button::icon(icon, name).keys(names.play).chosen(playing).show(ui).clicked();
    step(ui, Icon::FrameOn, "One frame on", names.on, Some(now + frame));
    if let Some(keys) = keys {
        let after = keys.iter().copied().find(|k| *k > now + 1e-4);
        step(ui, Icon::KeyAfter, "Go to the key after", names.key_after, after);
    }
    step(ui, Icon::SkipEnd, "Go to the end", names.end, Some(length));
    moved.play = play;
    moved
}

/// What a clip lets the user change beside its keys. The length is in seconds, and shown in frames.
pub struct Clip<'a> {
    pub length: &'a mut f32,
    pub fps: &'a mut f32,
    pub looped: &'a mut bool,
}

impl Moved {
    /// Both together.
    pub fn and(self, other: Moved) -> Moved {
        Moved { time: self.time || other.time, play: self.play || other.play, clip: self.clip || other.clip, done: self.done || other.done }
    }
}

/// Loop, then "Frame 9 of 24 at 24 fps", each number a field. `locked` greys the frame and says why. `short` leaves out
/// "Frame" and "at", for a narrow window.
pub fn clip_fields(ui: &mut Ui, time: &mut f32, clip: Clip, locked: Option<&str>, short: bool) -> Moved {
    let mut moved = Moved::default();
    if Button::icon(Icon::Loop, "Loop").tip("Plays the clip again and again, here and in the game").switches(clip.looped).show(ui).changed()
    {
        (moved.clip, moved.done) = (true, true);
    }
    let word = |ui: &mut Ui, text: &str| _ = ui.label(RichText::new(text).color(TEXT_MUTED));
    let over = |field: &Response| field.drag_stopped() || field.lost_focus();
    let fps = clip.fps.max(1.0);
    let mut last = (*clip.length * fps).round() as i64;
    let mut frame = (*time * fps).round() as i64;
    if !short {
        word(ui, "Frame");
    }
    tip::group_on_if(ui, locked.is_none(), locked.unwrap_or_default(), |ui| {
        let about = format!("Where the playhead is: {:.2} s", *time);
        if Number::new(&mut frame, "Frame").range(0..=last.max(0)).speed(0.2).tip(about).show(ui).changed() {
            *time = (frame as f32 / fps).min(*clip.length);
            moved.time = true;
        }
    });
    word(ui, "of");
    let about = format!("The last frame of the clip: {:.2} s", *clip.length);
    let field = Number::new(&mut last, "Last frame").range(1..=(LONGEST * fps) as i64).speed(0.2).tip(about).show(ui);
    if field.changed() {
        *clip.length = last as f32 / fps;
        moved.clip = true;
    }
    moved.done |= over(&field);
    if !short {
        word(ui, "at");
    }
    let field = Number::new(clip.fps, "Frames per second").range(1.0..=FASTEST).speed(0.2).most_decimals(0).unit(" fps");
    let field = field.tip("The clip stays as many seconds long").show(ui);
    moved.clip |= field.changed();
    moved.done |= over(&field);
    moved
}

/// The zoom of a timeline, a magnifier and a bar: at the left end the whole clip fits.
pub fn zoom_slider(ui: &mut Ui, view: &mut TimeView) {
    let most = view.most().ln();
    let mut at = if most > 0.0 { view.zoom().ln() / most } else { 0.0 };
    let room = vec2(ICON + gap::S + ZOOM_WIDE, ui.spacing().interact_size.y);
    // Its own direction: the right end of a bar is laid out from the end.
    let slid = ui.allocate_ui_with_layout(room, Layout::left_to_right(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = gap::S;
        ui.spacing_mut().slider_width = ZOOM_WIDE;
        button::mark(ui, Icon::Search, TEXT_SECONDARY);
        let slider = Slider::new(&mut at, 0.0..=1.0, "Zoom").bare().without_number().on_if(most > 0.0);
        slider.tip("The wheel zooms too. A double click on the ruler shows the whole clip").why_off("The whole clip shows already").show(ui)
    });
    if slid.inner.changed() {
        view.zoom_to((at * most).exp());
    }
}

/// The small diamond beside a value: filled when the value has a key at the playhead. A click sets or takes away the
/// key; `name` says which of the two.
pub fn key_button(ui: &mut Ui, keyed: bool, name: &str) -> Response {
    let resp = by_hand::area(ui, vec2(CONTROL, FIELD), Sense::click(), name);
    let c = resp.rect.center();
    if keyed {
        draw::key(ui.painter(), c, Shape::Diamond, resp.hovered(), On::No);
    } else {
        const R: f32 = 5.0;
        let points = vec![pos2(c.x, c.y - R), pos2(c.x + R, c.y), pos2(c.x, c.y + R), pos2(c.x - R, c.y)];
        let ink = if resp.hovered() { TEXT } else { TEXT_MUTED };
        ui.painter().add(Drawn::closed_line(points, Stroke::new(1.3, ink)));
    }
    kiln_look::states::focus_ring(ui, &resp);
    tip::titled(resp, name, "")
}
