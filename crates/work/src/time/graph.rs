//! The graph of values: every line shows how one value changes over time, with its keys and their handles.
use super::board::draw_locked;
use super::{Act, Axis, Out, Timeline, adds, draw};
use crate::canvas::round_step;
use crate::canvas::{Dragged, SelectBox, draw_box};
use crate::hand::{self, drag_start, shows_grab};
use egui::{Align2, Color32, FontId, Painter, PointerButton, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, pos2, vec2};
use kiln_controls::text::one_line;
use kiln_controls::{by_hand, tip};
use kiln_look::colours::{ACCENT, BAR, CONTROL, DOCK, SELECTED, TEXT, TEXT_MUTED, TEXT_SECONDARY};
use kiln_look::sizes::{BORDER, ROW, SELECTED_EDGE, gap, text};
use kiln_look::{State, states};
use std::collections::BTreeSet;

/// The share of the height left free over and under the lines.
const MARGIN: f32 = 0.12;
/// The strip between the names and the lines with the numbers of the values. The wheel on it zooms the values.
const NUMBERS: f32 = 48.0;
const NUMBER_ROOM: f32 = 34.0;
/// A line is looked up again after this many points on screen.
const PIECE: f32 = 3.0;
const THICK: f32 = 1.6;
const DOT: f32 = 4.0;
/// How near a press has to be to a key or a handle.
const REACH: f32 = 9.0;

/// How one value changes over time.
pub struct Line<'a, K> {
    /// "Head, turn X". It stands in the list at the left, where a click hides the line.
    pub name: String,
    pub colour: Color32,
    /// The value at a time; `None` where there is none.
    pub value: Box<dyn Fn(f32) -> Option<f32> + 'a>,
    /// Its keys, in the order of time.
    pub keys: Vec<Dot<K>>,
}

/// A key on a line.
pub struct Dot<K> {
    /// What the module calls it; it comes back in an [`Act`].
    pub id: K,
    pub time: f32,
    pub value: f32,
    pub selected: bool,
    /// Its handles, as seconds and value from the key: towards the key before and the one after. `None` on a side that
    /// is not a curve. They show while the key is selected.
    pub before: Option<[f32; 2]>,
    pub after: Option<[f32; 2]>,
}

#[derive(Clone, Copy, Debug)]
enum Held<K> {
    /// The time the dragged key is at now, and the value under the pointer.
    Keys { time: f32, value: f32 },
    /// A handle of the key at `from`, which may go from `low` to `high` seconds from it.
    Handle { key: K, after: bool, from: Pos2, low: f32, high: f32 },
}

/// The state of one graph between frames. The module keeps it, beside the [`Timeline`] it stands under.
pub struct Graph<K> {
    /// The values at the bottom and at the top.
    low: f32,
    high: f32,
    /// The user zoomed or moved the values, so they are not fitted any more.
    own: bool,
    /// The names of the lines that are hidden.
    hidden: BTreeSet<String>,
    /// The first line in the list at the left.
    top: f32,
    held: Option<Held<K>>,
    select: SelectBox,
}

impl<K> Default for Graph<K> {
    fn default() -> Self {
        Self::new()
    }
}

/// Values and times to places on screen and back.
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

/// What can be taken hold of.
struct Spot<K> {
    at: Pos2,
    key: Pos2,
    id: K,
    /// A handle, towards the next key when true, and how far it may go.
    handle: Option<(bool, f32, f32)>,
}

impl<K> Graph<K> {
    /// All lines show, and fit.
    pub fn new() -> Self {
        Graph { low: -1.0, high: 1.0, own: false, hidden: BTreeSet::new(), top: 0.0, held: None, select: SelectBox::default() }
    }
    /// Shows every value again.
    pub fn fit(&mut self) {
        self.own = false;
    }
    /// The module moved the dragged keys by `by` seconds: less than asked at the ends of the clip.
    pub fn moved(&mut self, by: f32) {
        if let Some(Held::Keys { time, .. }) = &mut self.held {
            *time += by;
        }
    }
}

impl<K: Clone + PartialEq> Graph<K> {
    /// Draws the lines at the foot of `timeline`, which showed `out` in this frame, on the same scale. `name` is what
    /// screen readers call it. What the user did comes as the acts of a timeline.
    pub fn show(
        &mut self,
        ui: &Ui,
        name: &str,
        timeline: &mut Timeline,
        out: &Out<K>,
        time: f32,
        lines: &[Line<K>],
    ) -> (Response, Vec<Act<K>>) {
        let foot = out.foot;
        let resp = by_hand::at(ui, foot, out.resp.id.with("graph"), Sense::click_and_drag(), name);
        let p = ui.painter_at(foot);
        p.rect_filled(foot, 0.0, BAR);
        let area = Rect::from_x_y_ranges(out.lanes.x_range(), foot.y_range());
        let mut acts = vec![];
        if !area.is_positive() {
            return (resp, acts);
        }
        let mut moves_view = false;
        if out.locked.is_none() {
            moves_view = self.hand(ui, &resp, timeline, &out.axis, area);
        }
        let numbers = Rect::from_x_y_ranges(area.left() - NUMBERS..=area.left(), foot.y_range());
        self.list(ui, &p, &resp, foot.with_max_x(numbers.left()), lines);
        let lines: Vec<&Line<K>> = lines.iter().filter(|l| !self.hidden.contains(&l.name)).collect();
        if !self.own && self.held.is_none() {
            (self.low, self.high) = range(&lines);
        }
        let plot = Plot { rect: area, axis: &out.axis, low: self.low, high: self.high };
        let clipped = p.with_clip_rect(area);
        draw_ground(&clipped, &plot);
        draw_numbers(&p.with_clip_rect(numbers), numbers, &plot);
        states::focus_ring(ui, &resp);
        let spots: Vec<Spot<K>> = lines.iter().flat_map(|line| draw_line(&clipped, &plot, line)).collect();
        draw::playhead_line(&clipped, &out.axis, area.top(), area.bottom(), time);
        if let Some(why) = &out.locked {
            (self.held, self.select) = (None, SelectBox::default());
            if out.lanes.height() < ROW {
                draw_locked(&p, foot, why);
            }
            if resp.clicked() || resp.drag_started() {
                acts.push(Act::Locked);
            }
            return (resp, acts);
        }
        if moves_view {
            return (resp, acts);
        }
        let over = resp.hover_pos().is_some_and(|at| area.contains(at) && hit(&spots, at).is_some());
        shows_grab(ui, over, self.held.is_some());
        self.press(ui, &resp, &plot, &spots, &mut acts);
        self.drag(ui, &clipped, timeline, &plot, &spots, &mut acts);
        self.click(ui, &resp, timeline, &plot, &spots, &mut acts);
        (resp, acts)
    }

    /// The wheel and a pinch zoom the time, or over the numbers the values; everything else slides both. True while the
    /// view is moved.
    fn hand(&mut self, ui: &Ui, resp: &Response, timeline: &mut Timeline, axis: &Axis, area: Rect) -> bool {
        let pointer = ui.input(|i| i.pointer.latest_pos()).unwrap_or_default();
        let over = resp.hovered() && pointer.x >= area.left() - NUMBERS;
        let on_numbers = over && pointer.x < area.left();
        let height = area.height().max(1.0);
        let mut hand = hand::read(ui, resp.id, area, over);
        if hand.did_something() {
            // The timeline above was drawn already, and follows in the next frame.
            ui.ctx().request_repaint();
        }
        if on_numbers && hand.zoom != 1.0 {
            let share = (area.bottom() - pointer.y) / height;
            let under = self.low + (self.high - self.low) * share;
            let span = ((self.high - self.low) / hand.zoom).clamp(1e-4, 1e7);
            (self.low, self.high, self.own) = (under - span * share, under + span * (1.0 - share), true);
            hand.zoom = 1.0;
        }
        timeline.view.follow(&hand, axis);
        if hand.slide.y != 0.0 {
            let by = hand.slide.y / height * (self.high - self.low);
            (self.low, self.high, self.own) = (self.low + by, self.high + by, true);
        }
        hand.moves_view
    }

    /// The names of the lines at the left. A click hides a line or shows it.
    fn list(&mut self, ui: &Ui, p: &Painter, resp: &Response, area: Rect, lines: &[Line<K>]) {
        let p = p.with_clip_rect(area);
        p.rect_filled(area, 0.0, DOCK);
        let pointer = ui.input(|i| i.pointer.latest_pos()).filter(|at| area.contains(*at) && resp.contains_pointer());
        let most = (lines.len() as f32 * ROW - area.height()).max(0.0);
        if pointer.is_some() {
            self.top -= ui.input(|i| i.smooth_scroll_delta.y);
        }
        self.top = self.top.min(most).max(0.0);
        for (n, line) in lines.iter().enumerate() {
            let row = Rect::from_min_size(pos2(area.left(), area.top() - self.top + n as f32 * ROW), vec2(area.width(), ROW));
            if !row.intersects(area) {
                continue;
            }
            let hit = by_hand::at(ui, row.intersect(area), resp.id.with(("line", n)), Sense::click(), &line.name);
            let shown = !self.hidden.contains(&line.name);
            states::row(&p, row, State::row(false, hit.hovered()));
            let dot = pos2(row.left() + gap::M + gap::S, row.center().y);
            if shown {
                p.circle_filled(dot, DOT, line.colour);
            } else {
                p.circle_stroke(dot, DOT, Stroke::new(BORDER, line.colour));
            }
            let left = dot.x + gap::M + gap::S;
            let ink = if shown { TEXT } else { TEXT_MUTED };
            let words = one_line(&p, &line.name, FontId::proportional(text::BODY), ink, (row.right() - gap::S - left).max(0.0));
            p.galley(Align2::LEFT_CENTER.anchor_size(pos2(left, row.center().y), words.size()).min, words, ink);
            states::focus_ring(ui, &hit);
            let hit = tip::titled(hit, &line.name, if shown { "Click to hide this line" } else { "Click to show this line" });
            if hit.clicked() && !self.hidden.remove(&line.name) {
                self.hidden.insert(line.name.clone());
            }
        }
    }

    /// A drag that begins on a handle, on a key, or beside them.
    fn press(&mut self, ui: &Ui, resp: &Response, plot: &Plot, spots: &[Spot<K>], acts: &mut Vec<Act<K>>) {
        if !resp.drag_started_by(PointerButton::Primary) {
            return;
        }
        let Some(from) = drag_start(resp).filter(|at| plot.rect.contains(*at)) else { return };
        match hit(spots, from) {
            Some(Spot { id, key, handle: Some((after, low, high)), .. }) => {
                self.held = Some(Held::Handle { key: id.clone(), after: *after, from: *key, low: *low, high: *high });
            }
            Some(spot) => {
                acts.push(Act::Grab { key: spot.id.clone(), add: adds(ui) });
                self.held = Some(Held::Keys { time: plot.axis.at(spot.key.x), value: plot.value(from.y) });
            }
            None => {
                self.select.start(from, adds(ui));
            }
        }
    }

    /// Shift moves keys only in time, Ctrl only their values. Alt moves one handle alone.
    fn drag(&mut self, ui: &Ui, p: &Painter, timeline: &Timeline, plot: &Plot, spots: &[Spot<K>], acts: &mut Vec<Act<K>>) {
        let Some(at) = ui.input(|i| i.pointer.latest_pos()) else { return };
        match self.select.step(ui, at) {
            Some(Dragged::Open(area)) => draw_box(p, area, BORDER),
            Some(Dragged::Done(area, add)) => {
                let keys = spots.iter().filter(|s| s.handle.is_none() && area.contains(s.at)).map(|s| s.id.clone()).collect();
                acts.push(Act::Box { keys, add });
            }
            None => {}
        }
        let (down, keys) = ui.input(|i| (i.pointer.primary_down(), i.modifiers));
        match &mut self.held {
            Some(Held::Keys { time, value }) => {
                let by_time = if keys.command { 0.0 } else { timeline.stop(plot.axis, at.x) - *time };
                let now = plot.value(at.y);
                let by_value = if keys.shift { 0.0 } else { now - *value };
                *value = now;
                if by_time.abs() > 1e-5 || by_value != 0.0 {
                    acts.push(Act::Move { time: by_time, value: by_value });
                }
            }
            Some(Held::Handle { key, after, from, low, high }) => {
                let along = (plot.axis.at(at.x) - plot.axis.at(from.x)).min(*high).max(*low);
                let to = [along, plot.value(at.y) - plot.value(from.y)];
                acts.push(Act::Handle { key: key.clone(), after: *after, to, alone: keys.alt });
            }
            None => return,
        }
        if !down {
            self.held = None;
            acts.push(Act::Drop);
        }
    }

    /// Clicks on keys and beside them. A double click on the numbers fits the values again.
    fn click(&mut self, ui: &Ui, resp: &Response, timeline: &Timeline, plot: &Plot, spots: &[Spot<K>], acts: &mut Vec<Act<K>>) {
        let Some(at) = resp.interact_pointer_pos() else { return };
        if resp.double_clicked() && at.x < plot.rect.left() {
            self.fit();
        }
        if !plot.rect.contains(at) {
            return;
        }
        let key = spots.iter().filter(|s| s.handle.is_none());
        let key = nearest(key, at).map(|s| s.id.clone());
        if resp.secondary_clicked() {
            acts.extend(key.map(Act::Menu));
            return;
        }
        if !resp.clicked() {
            return;
        }
        let add = adds(ui);
        match key {
            Some(key) => acts.push(Act::Click { key, add }),
            None => {
                acts.push(Act::Empty { add });
                acts.push(Act::Time(timeline.stop(plot.axis, at.x)));
            }
        }
    }
}

/// The lowest and the highest value of the keys and of the lines between them, with room around.
fn range<K>(lines: &[&Line<K>]) -> (f32, f32) {
    const LOOKS: usize = 8;
    let mut all = (f32::MAX, f32::MIN);
    let mut add = |v: f32| {
        if v.is_finite() {
            all = (all.0.min(v), all.1.max(v));
        }
    };
    for line in lines {
        line.keys.iter().for_each(|k| add(k.value));
        // An eased line goes over and under its keys.
        for pair in line.keys.windows(2) {
            let look = |n: usize| pair[0].time + (pair[1].time - pair[0].time) * n as f32 / LOOKS as f32;
            (1..LOOKS).filter_map(|n| (line.value)(look(n))).for_each(&mut add);
        }
    }
    let (low, high) = if all.0 > all.1 { (0.0, 0.0) } else { all };
    let (low, high) = if high - low < 1e-4 { (low - 1.0, high + 1.0) } else { (low, high) };
    let margin = (high - low) * MARGIN;
    (low - margin, high + margin)
}

impl Plot<'_> {
    /// The step between two numbers, and the numbers in view as steps from zero.
    fn numbers(&self) -> (f32, std::ops::RangeInclusive<i64>) {
        let step = round_step((self.high - self.low) * NUMBER_ROOM / self.rect.height().max(1.0));
        (step, (self.low / step).ceil() as i64..=(self.high / step).floor() as i64)
    }
}

/// The numbers of the values, each beside its line.
fn draw_numbers(p: &Painter, strip: Rect, plot: &Plot) {
    p.rect_filled(strip, 0.0, DOCK);
    let (step, numbers) = plot.numbers();
    let decimals = (-step.log10().floor()).max(0.0) as usize;
    for n in numbers {
        let words = format!("{:.decimals$}", n as f32 * step);
        let words = p.layout_no_wrap(words, FontId::proportional(text::SMALL), TEXT_MUTED);
        let at = Align2::RIGHT_CENTER.anchor_size(pos2(strip.right() - gap::S, plot.y(n as f32 * step)), words.size());
        // Half a number would be read as another one.
        if strip.y_range().contains(at.top()) && strip.y_range().contains(at.bottom()) {
            p.galley(at.min, words, TEXT_MUTED);
        }
    }
}

/// The times, the values, and what is past the end of the clip.
fn draw_ground(p: &Painter, plot: &Plot) {
    draw::grid(p, plot.rect, plot.axis);
    let (step, numbers) = plot.numbers();
    for n in numbers {
        let line = Stroke::new(BORDER, if n == 0 { SELECTED } else { CONTROL });
        p.hline(plot.rect.x_range(), plot.y(n as f32 * step), line);
    }
    let end = plot.axis.x(plot.axis.length);
    if end < plot.rect.right() {
        p.rect_filled(plot.rect.with_min_x(end), 0.0, DOCK);
    }
}

/// Draws one line with its keys, and gives what can be taken hold of.
fn draw_line<K: Clone>(p: &Painter, plot: &Plot, line: &Line<K>) -> Vec<Spot<K>> {
    if line.keys.is_empty() {
        return vec![];
    }
    let pieces = (plot.rect.width() / PIECE).ceil() as usize;
    let mut times: Vec<f32> = (0..=pieces).map(|n| plot.axis.at(plot.rect.left() + n as f32 * PIECE)).collect();
    // Just before and at every key, so a value that jumps goes straight up.
    let in_view = |k: &&Dot<K>| plot.axis.in_view(plot.axis.x(k.time), PIECE);
    times.extend(line.keys.iter().filter(in_view).flat_map(|k| [k.time - 1e-4, k.time]));
    times.sort_by(f32::total_cmp);
    let points: Vec<Pos2> = times.into_iter().filter_map(|t| (line.value)(t).map(|v| plot.at(t, v))).collect();
    p.add(Shape::line(points, Stroke::new(THICK, line.colour)));
    let mut spots = vec![];
    for (n, key) in line.keys.iter().enumerate() {
        let at = plot.at(key.time, key.value);
        // The handles of a selected key can reach into view from outside.
        if !key.selected && !plot.axis.in_view(at.x, REACH) {
            continue;
        }
        let spot = |at, spot_at, handle| Spot { at: spot_at, key: at, id: key.id.clone(), handle };
        if key.selected {
            let back = n.checked_sub(1).map_or(0.0, |b| line.keys[b].time - key.time);
            let on = line.keys.get(n + 1).map_or(0.0, |a| a.time - key.time);
            for (handle, room) in [(key.before, (false, back, 0.0)), (key.after, (true, 0.0, on))] {
                let Some([time, value]) = handle else { continue };
                let end = plot.at(key.time + time, key.value + value);
                p.line_segment([at, end], Stroke::new(BORDER, TEXT_SECONDARY));
                p.circle(end, DOT - 0.5, BAR, Stroke::new(THICK, line.colour));
                spots.push(spot(at, end, Some(room)));
            }
        }
        // Selected as on the lanes: light, with an orange edge.
        let (size, ink, edge) =
            if key.selected { (DOT + 1.0, TEXT, Stroke::new(SELECTED_EDGE, ACCENT)) } else { (DOT, line.colour, Stroke::new(BORDER, BAR)) };
        p.circle(at, size, ink, edge);
        spots.push(spot(at, at, None));
    }
    spots
}

/// The spot a press takes: the nearest within reach, a handle before a key.
fn hit<K>(spots: &[Spot<K>], at: Pos2) -> Option<&Spot<K>> {
    let handles = spots.iter().filter(|s| s.handle.is_some() && s.at.distance(s.key) > DOT);
    nearest(handles, at).or_else(|| nearest(spots.iter().filter(|s| s.handle.is_none()), at))
}

fn nearest<'a, K>(spots: impl Iterator<Item = &'a Spot<K>>, at: Pos2) -> Option<&'a Spot<K>> {
    spots.filter(|s| s.at.distance(at) < REACH).min_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at)))
}

/// Where the `other` handle of a key goes when one is moved to `to`: in line with it, as many seconds long as it was.
pub fn in_line(to: [f32; 2], other: [f32; 2]) -> [f32; 2] {
    if to[0].abs() < 1e-5 { other } else { [other[0], other[0] * to[1] / to[0]] }
}
