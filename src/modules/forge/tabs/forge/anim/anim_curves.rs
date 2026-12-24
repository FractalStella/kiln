//! The curves under Forge's timeline: the values of one track on the timeline's own scale, with dots and bezier
//! handles to drag.
use super::dope_sheet::{Clip, Held, KeyId, Track, ease_curve, kind, ms, part_name, text_of};
use super::*;
use crate::theme::size;
use crate::ui::timeline::{self, Axis};
use eframe::egui::{Align2, FontId, Painter, Pos2, Rect, Sense, Shape, Stroke, pos2, vec2};

const PARTS: [Color32; 4] = [theme::AXIS_X, theme::AXIS_Y, theme::AXIS_Z, theme::TEXT_SECONDARY];
/// The share of the values' range left free over and under the curves.
const MARGIN: f32 = 0.12;
/// How many straight pieces an eased curve between two keys is drawn with.
const PIECES: usize = 20;
const LINE_W: f32 = 1.8;
const DOT: f32 = 4.5;
/// How far from a dot or a handle a press still takes it.
const REACH: f32 = 9.0;

/// Values to places and back, on a plot whose times are the timeline's.
struct Plot<'a> {
    rect: Rect,
    axis: &'a Axis,
    low: f32,
    high: f32,
}

impl Plot<'_> {
    fn y(&self, value: f32) -> f32 {
        self.rect.bottom() - (value - self.low) / (self.high - self.low) * self.rect.height()
    }
    fn at(&self, time: f32, value: f32) -> Pos2 {
        pos2(self.axis.x(time), self.y(value))
    }
    fn value(&self, y: f32) -> f32 {
        self.low + (self.rect.bottom() - y) / self.rect.height() * (self.high - self.low)
    }
}

/// The least and the most of `values` with room around them.
fn range(values: impl Iterator<Item = f32>) -> (f32, f32) {
    let (low, high) = values.fold((f32::MAX, f32::MIN), |(low, high), v| (low.min(v), high.max(v)));
    let (low, high) = if high - low < 1e-4 { (low - 1.0, high + 1.0) } else { (low, high) };
    let margin = (high - low) * MARGIN;
    (low - margin, high + margin)
}

/// The points of the line from key `at` of `track` to the next, `(time, value)`; `values` are the two keys' values.
fn between(track: &Track, at: usize, values: (f32, f32), handles: ([f32; 4], [f32; 4])) -> Vec<(f32, f32)> {
    let (from, to) = (track.keys[at].time, track.keys[at + 1].time);
    if track.jumps() {
        return vec![(from, values.0), (to, values.0), (to, values.1)];
    }
    let step = |i: usize| i as f32 / PIECES as f32;
    if track.kind == kind::BEZIER {
        let points = [
            (from, values.0),
            (from + handles.0[2], values.0 + handles.0[3]),
            (to + handles.1[0], values.1 + handles.1[1]),
            (to, values.1),
        ];
        let bend = |t: f32, part: fn(&(f32, f32)) -> f32| {
            let u = 1.0 - t;
            let share = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
            points.iter().zip(share).map(|(p, share)| part(p) * share).sum::<f32>()
        };
        return (0..=PIECES).map(|i| (bend(step(i), |p| p.0).clamp(from, to), bend(step(i), |p| p.1))).collect();
    }
    let ease = track.keys[at].ease;
    (0..=PIECES).map(|i| (from + (to - from) * step(i), values.0 + (values.1 - values.0) * ease_curve(step(i), ease))).collect()
}

impl Engine {
    /// The track whose curves show: the chosen one, else the first of the selected node with numbers, else the first.
    fn curve_track(&self, clip: &Clip) -> Option<usize> {
        let has = |index: &usize| clip.tracks[*index].numbers().is_some();
        let of_node = |index: &usize| dope_sheet::from_root(&self.anim_for, clip.tracks[*index].node()) == self.sel;
        self.chosen_track(clip).or_else(|| (0..clip.tracks.len()).filter(of_node).find(has)).or_else(|| (0..clip.tracks.len()).find(has))
    }

    /// Draws the curves in `foot`, under the timeline's `lanes` and on its `axis`.
    pub(super) fn anim_curves(&mut self, ui: &mut egui::Ui, foot: Rect, lanes: Rect, axis: &Axis, clip: &Clip, acts: &mut Vec<Act>) {
        let response = ui.interact(foot, ui.scope_id().with("anim_curves"), Sense::click_and_drag());
        let response = theme::kit::name(ui, response, "Curves");
        let p = ui.painter_at(foot);
        p.rect_filled(foot, 0.0, theme::BACKGROUND);
        let lane = Rect::from_x_y_ranges(lanes.x_range(), foot.y_range());
        let track = self.curve_track(clip);
        let Some((index, (head, values))) = track.and_then(|index| Some((index, clip.tracks[index].numbers()?))) else {
            let text = match track {
                Some(index) if !clip.tracks[index].keys.is_empty() => "The values of this track are not numbers",
                _ => "Choose a track with keys to see its curve",
            };
            let font = FontId::proportional(theme::text::BODY);
            theme::text_fit(&p, lane.center(), Align2::CENTER_CENTER, text, font, theme::TEXT_MUTED, lane.width(), false);
            return;
        };
        let track = &clip.tracks[index];
        let (low, high) = range(values.iter().flatten().copied());
        let plot = Plot { rect: lane.shrink2(vec2(0.0, size::GAP_M)), axis, low, high };
        let id = |key: usize| KeyId { track: index, ms: ms(track.keys[key].time) };
        let value = |key: usize, part: usize| match self.xf.x.dope.held {
            Some(Held::Value { key: held, part: of, value }) if held == id(key) && of == part => value,
            _ => values[key][part],
        };
        let handles = |key: usize| {
            let mut handles = track.keys[key].handles;
            if let Some(Held::Handle { key: held, out, at }) = self.xf.x.dope.held
                && held == id(key)
            {
                let first = if out { 2 } else { 0 };
                (handles[first], handles[first + 1]) = at;
            }
            handles
        };

        let clipped = p.with_clip_rect(lane);
        timeline::grid(&clipped, lane, axis);
        legend(&p, foot.with_max_x(lane.left()), &plot, &head, values[0].len());
        for part in 0..values[0].len() {
            for key in 0..track.keys.len().saturating_sub(1) {
                let line = between(track, key, (value(key, part), value(key + 1, part)), (handles(key), handles(key + 1)));
                let points = line.into_iter().map(|(time, value)| plot.at(time, value)).collect();
                clipped.add(Shape::line(points, Stroke::new(LINE_W, PARTS[part])));
            }
        }
        // What can be dragged, and where it is.
        let mut spots: Vec<(Held, Pos2)> = vec![];
        for key in 0..track.keys.len() {
            let time = self.xf.x.dope.time(id(key), &track.keys[key]);
            for part in 0..values[key].len() {
                let (value, at) = (value(key, part), plot.at(time, value(key, part)));
                let picked = self.xf.x.dope.picked.contains(&id(key));
                clipped.circle(at, DOT, if picked { theme::TEXT } else { theme::BACKGROUND }, Stroke::new(LINE_W, PARTS[part]));
                spots.push((Held::Value { key: id(key), part, value }, at));
                if track.kind != kind::BEZIER || !picked {
                    continue;
                }
                let of = handles(key);
                for (out, by) in [(false, (of[0], of[1])), (true, (of[2], of[3]))] {
                    let end = plot.at(time + by.0, value + by.1);
                    clipped.line_segment([at, end], Stroke::new(theme::BORDER_WIDTH, theme::TEXT_MUTED));
                    clipped.circle_filled(end, DOT - 1.0, theme::TEXT);
                    spots.push((Held::Handle { key: id(key), out, at: by }, end));
                }
            }
        }
        timeline::playhead_line(&clipped, axis, lane.top(), lane.bottom(), self.anim_time);

        // The last drawn is on top: a handle over its own key.
        let near = |at: Pos2| {
            let reached = spots.iter().rev().filter(|spot| spot.1.distance(at) < REACH);
            reached.min_by(|a, b| a.1.distance(at).total_cmp(&b.1.distance(at))).map(|spot| spot.0)
        };
        let pointer = response.interact_pointer_pos();
        if response.drag_started()
            && let Some(held) = ui.input(|i| i.pointer.press_origin()).and_then(near)
        {
            self.xf.x.dope.held = Some(held);
            if let Held::Value { key, .. } = held {
                self.xf.x.dope.pick(vec![key], false);
            }
        }
        if response.dragged()
            && let Some(at) = pointer
        {
            match &mut self.xf.x.dope.held {
                Some(Held::Value { value, .. }) => *value = plot.value(at.y),
                Some(Held::Handle { key, out, at: by }) => {
                    if let Some((found, values)) = track.find(key.ms).and_then(|k| Some((&track.keys[k], values.get(k)?))) {
                        let along = axis.at(at.x) - found.time;
                        *by = (if *out { along.max(0.0) } else { along.min(0.0) }, plot.value(at.y) - values[0]);
                    }
                }
                None => self.anim_seek_to(axis.time(at.x), acts),
            }
        }
        if response.drag_stopped()
            && let Some(held) = self.xf.x.dope.held.take()
        {
            self.let_curve_go(held, clip, index, (&head, &values), acts);
        }
        if response.clicked()
            && let Some(at) = pointer
        {
            match near(at) {
                Some(Held::Value { key, .. }) => self.xf.x.dope.pick(vec![key], ui.input(|i| i.modifiers.shift || i.modifiers.command)),
                Some(Held::Handle { .. }) => {}
                None => self.anim_seek_to(axis.time(at.x), acts),
            }
        }
    }

    /// Sends what was dragged on the curves to the engine.
    fn let_curve_go(&mut self, held: Held, clip: &Clip, index: usize, (head, values): (&str, &[Vec<f32>]), acts: &mut Vec<Act>) {
        let (Held::Value { key, .. } | Held::Handle { key, .. }) = held;
        let Some(at) = clip.tracks[index].find(key.ms) else { return };
        match held {
            Held::Value { part, value, .. } => {
                let mut next = values[at].clone();
                next[part] = value;
                self.set_value(clip, key, text_of(head, &next), acts);
            }
            Held::Handle { out, at: (time, value), .. } => {
                let side = if out { "out" } else { "in" };
                acts.push(Act::Call("anim_handle", json!([self.anim_for, clip.name, index, at, side, time, value]), Rk::Toast));
                self.anim_reload(acts);
            }
        }
    }
}

/// The names of the curves in their colours, and the values the plot goes from and to, left of it.
fn legend(p: &Painter, area: Rect, plot: &Plot, head: &str, parts: usize) {
    let small = FontId::proportional(theme::text::SMALL);
    for (part, colour) in PARTS.iter().enumerate().take(parts) {
        let at = pos2(area.left() + size::INSET, area.top() + size::GAP_M + (part as f32 + 0.5) * size::ICON);
        p.text(at, Align2::LEFT_CENTER, part_name(head, part), small.clone(), *colour);
    }
    let right = area.right() - size::GAP_S;
    for (y, value, align) in [(plot.rect.top(), plot.high, Align2::RIGHT_TOP), (plot.rect.bottom(), plot.low, Align2::RIGHT_BOTTOM)] {
        p.text(pos2(right, y), align, format!("{value:.1}"), small.clone(), theme::TEXT_MUTED);
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/anim/anim_curves/tests.rs"]
mod tests;
