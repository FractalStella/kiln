//! Controls on one line, in three places: from the left, in the middle, from the right.
use egui::{Align, Layout, Rect, Ui, UiBuilder, pos2, vec2};
use kiln_controls::steady::draw_again;
use kiln_look::sizes::{BAR, gap};
use std::fmt::Debug;
use std::hash::Hash;

type Draw<'a> = Box<dyn FnOnce(&mut Ui) + 'a>;

/// What is on a bar. A place that is left out takes no room.
#[derive(Default)]
pub struct Slots<'a> {
    left: Option<Draw<'a>>,
    middle: Option<Draw<'a>>,
    right: Option<Draw<'a>>,
}

impl<'a> Slots<'a> {
    /// A bar with nothing on it yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// From the left.
    pub fn left(mut self, add: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.left = Some(Box::new(add));
        self
    }

    /// In the middle of the bar, or as near to it as the other two allow.
    pub fn middle(mut self, add: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.middle = Some(Box::new(add));
        self
    }

    /// From the right: what comes first stands at the end.
    pub fn right(mut self, add: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.right = Some(Box::new(add));
        self
    }
}

/// The width each place had when it was last drawn on one line, or more than there is when it needs several.
type Widths = [f32; 3];

/// Where the middle starts and where the right does, on a line from `left` to `right`; `None` when they do not all fit.
fn starts(line: Rect, [left, middle, right]: Widths) -> Option<[f32; 2]> {
    let used = [left, middle, right].iter().filter(|width| **width > 0.0).count();
    let gaps = gap::L * used.saturating_sub(1) as f32;
    if left + middle + right + gaps > line.width() + 0.5 {
        return None;
    }
    let beside = |width: f32| if width > 0.0 { width + gap::L } else { 0.0 };
    let least = line.left() + beside(left);
    let most = line.right() - beside(right) - middle;
    Some([(line.center().x - middle / 2.0).min(most).max(least), line.right() - right])
}

/// Draws in `rect` along a line, from its left or its right end. The answer is what it took.
fn draw(ui: &mut Ui, rect: Rect, layout: Layout, add: Draw) -> Rect {
    let mut line = ui.new_child(UiBuilder::new().max_rect(rect).layout(layout));
    line.spacing_mut().item_spacing = vec2(gap::S, gap::S);
    add(&mut line);
    // What drew nothing took nothing.
    let drawn = line.min_rect();
    if drawn.width() > 0.0 { drawn } else { Rect::from_min_size(rect.min, vec2(0.0, 0.0)) }
}

/// A bar at least `height` high. What does not fit beside each other goes on lines of its own.
pub(super) fn wrapping(ui: &mut Ui, id: &str, height: f32, slots: Slots) {
    let key = ui.scope_id().with(("kiln_bar", id));
    let before: Widths = ui.data(|data| data.get_temp(key)).unwrap_or_default();
    let full = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), height));
    let line = full.shrink2(vec2(gap::M, 0.0));
    let wanted = [&slots.left, &slots.middle, &slots.right].map(Option::is_some);
    let known = [0, 1, 2].map(|i| if wanted[i] { before[i] } else { 0.0 });
    let from_left = Layout::left_to_right(Align::Center);
    let from_right = Layout::right_to_left(Align::Center);
    let mut now = Widths::default();
    let bottom = if let Some([middle, right]) = starts(line, known) {
        let (mut end, mut bottom) = (line.left(), full.bottom());
        let places = [(slots.left, line.left()), (slots.middle, middle)];
        for (i, (add, start)) in places.into_iter().enumerate() {
            if let Some(add) = add {
                let drawn = draw(ui, line.with_min_x(start), from_left, add);
                now[i] = drawn.width();
                (end, bottom) = (end.max(drawn.right() + gap::L), bottom.max(drawn.bottom()));
            }
        }
        if let Some(add) = slots.right {
            // All the room there is, for a field that takes what it gets.
            let drawn = draw(ui, line.with_min_x(end.min(right)), from_right, add);
            now[2] = if drawn.width() > 0.0 { line.right() - drawn.left() } else { 0.0 };
            bottom = bottom.max(drawn.bottom());
        }
        bottom
    } else {
        lines(ui, line, [slots.left, slots.middle, slots.right], known, &mut now)
    };
    ui.advance_cursor_after_rect(full.with_max_y(bottom));
    if now != before {
        ui.data_mut(|data| data.insert_temp(key, now));
        // The places come from these widths: without this the first picture would be wrong.
        if now.iter().zip(before).any(|(now, before)| (now - before).abs() > 0.5) {
            draw_again(ui.ctx(), "what is on a bar changed its width");
        }
    }
}

/// Each place on a line of its own, or on several; the right one shares the last line when it fits there. The answer is
/// where it ends.
fn lines(ui: &mut Ui, line: Rect, slots: [Option<Draw>; 3], known: Widths, now: &mut Widths) -> f32 {
    let height = line.height();
    let mut bottom = line.top();
    // What is left of the last line.
    let mut free = line.with_max_x(line.left());
    for (i, add) in slots.into_iter().enumerate() {
        let Some(add) = add else { continue };
        let shares = i == 2 && known[2] > 0.0 && known[2] + gap::L <= free.width();
        let top = if shares { free.top() } else { bottom };
        let room = Rect::from_min_size(pos2(line.left(), top), line.size());
        let direction = if i == 2 { Layout::right_to_left(Align::Center) } else { Layout::left_to_right(Align::Center) };
        let mut end = pos2(line.left(), top);
        let row = |ui: &mut Ui| {
            ui.set_row_height(height);
            add(ui);
            end = ui.cursor().left_top();
        };
        let drawn = draw(ui, if shares { free } else { room }, direction.with_main_wrap(true), Box::new(row));
        if drawn.width() <= 0.0 {
            continue;
        }
        let several = drawn.height() > height * 1.5;
        // On several lines a width says nothing: it is kept as too wide for one, or the bar would change on every frame.
        now[i] = match (several, i) {
            (true, _) => known[i].max(line.width() + 1.0),
            (false, 2) => line.right() - drawn.left(),
            (false, _) => drawn.width(),
        };
        if !shares {
            let last = drawn.bottom().max(top + height);
            free = Rect::from_min_max(pos2(if i == 2 { line.right() } else { end.x }, last - height), pos2(line.right(), last));
            bottom = last;
        }
    }
    bottom.max(line.bottom())
}

/// The two ends of a [`folding`] bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Left,
    /// From the end: what comes first stands there.
    Right,
}

/// A bar that stays on one line and shows less when there is no room. `add` draws an end at a fold: 0 with every name,
/// up to `folds - 1` with only icons and menus. The first one that fits is used. `content` says what is on the bar now, so
/// that it opens again when something else is.
pub fn folding(ui: &mut Ui, id: &str, content: impl Hash + Debug, folds: usize, mut add: impl FnMut(&mut Ui, End, usize)) {
    let key = ui.scope_id().with(("kiln_folding_bar", id, content));
    // The width at each fold. One that was not drawn yet counts as fitting, and is measured now.
    let mut widths: Vec<f32> = ui.data(|data| data.get_temp(key)).unwrap_or_default();
    widths.resize(folds.max(1), 0.0);
    let full = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), BAR));
    let line = full.shrink2(vec2(gap::M, 0.0));
    let fits = |width: f32| width <= line.width() + 0.5;
    let fold = widths.iter().position(|width| fits(*width)).unwrap_or(widths.len() - 1);
    let right = draw(ui, line, Layout::right_to_left(Align::Center), Box::new(|ui| add(ui, End::Right, fold)));
    let right = if right.width() > 0.0 { line.right() - right.left() + gap::L } else { 0.0 };
    let room = line.with_max_x((line.right() - right).max(line.left()));
    // Too narrow even for the last fold, the left end is cut; it is never drawn over the right one.
    let clip = ui.clip_rect();
    ui.set_clip_rect(clip.with_max_x(room.right().min(clip.right())));
    let left = draw(ui, room, Layout::left_to_right(Align::Center), Box::new(|ui| add(ui, End::Left, fold))).width();
    ui.set_clip_rect(clip);
    widths[fold] = left + right;
    if !fits(left + right) && fold + 1 < widths.len() {
        draw_again(ui.ctx(), "a bar shows less to fit");
    }
    ui.data_mut(|data| data.insert_temp(key, widths));
    ui.advance_cursor_after_rect(full);
}
