//! The one slider: a bar filled up to its value with the number in it, the way painting apps show brush settings.
//! In a panel it is a property row, its name in the column of names; in a tool bar the name stands inside the bar.
//! Press or drag anywhere on it to set the value, hold Shift to move it slowly, double-click (or Enter while it has the
//! keys) to type a number. A range that crosses zero fills from zero.
use crate::field::Field;
use crate::number::read_number;
use crate::tip::{Words, word_methods};
use crate::{Property, keyboard, text};
use egui::accesskit::{Action, ActionData};
use egui::emath::Numeric;
use egui::{
    Align2, Color32, CursorIcon, EventFilter, FontId, Id, Key, Modifiers, PointerButton, Rect, Response, Sense, Stroke, StrokeKind,
    TextStyle, Ui, Vec2, WidgetInfo, pos2, vec2,
};
use kiln_look::colours::*;
use kiln_look::sizes::{BORDER, CONTROL as HIGH, ICON, ROUND, gap};
use kiln_look::{Icon, states};
use std::borrow::Cow;
use std::ops::RangeInclusive;

/// The least room for a bar in a row; the names give way first.
pub(crate) const BAR_LEAST: f32 = 48.0;
/// Room for the icon in front of the bar.
const ICON_W: f32 = 22.0;
/// The gap between the bar's edge and its words.
const TEXT_PAD: f32 = gap::M;
/// The handle of a bar without its number.
const THUMB: f32 = 4.0;
/// The air above and below the bar in its row.
const ROW_PAD: f32 = 2.0;
/// With Shift held, dragging the whole bar moves the value by this part of its range.
const FINE: f32 = 0.1;
/// Two presses within this many seconds are a double click: the value goes back to what it was before the first.
const DOUBLE_CLICK: f64 = 0.5;
/// How see-through the words and the icon of a greyed bar are.
const OFF_TEXT: u8 = 110;
/// About how many steps a bar without its own step has, which decides its decimals (0 to 1 gets two).
const STEPS: f64 = 100.0;
/// Extra decimals shown for a value that was typed finer than the bar's own steps.
const TYPED_DECIMALS: usize = 2;

type Shown<'a> = Box<dyn 'a + Fn(f64) -> String>;
type Read<'a> = Box<dyn 'a + Fn(&str) -> Option<f64>>;

/// Where the name stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Place {
    /// In the column of names of a property row; inside the bar where things stand side by side.
    Around,
    /// Inside the bar.
    Inside,
    /// Somewhere else already.
    Elsewhere,
}

/// ```ignore
/// Slider::new(&mut size, 1.0..=500.0, "Size").unit(" px").logarithmic().show(ui);
/// ```
#[must_use = "call `show`"]
pub struct Slider<'a> {
    get_set: Box<dyn 'a + FnMut(Option<f64>) -> f64>,
    range: RangeInclusive<f64>,
    name: Cow<'a, str>,
    words: Words<'a>,
    place: Place,
    icon: Option<(Icon, Color32)>,
    unit: Cow<'a, str>,
    /// The fewest and the most decimals; None leaves it to the range.
    decimals: (Option<usize>, Option<usize>),
    integer: bool,
    step: Option<f64>,
    log: bool,
    upright: bool,
    numbered: bool,
    shown: Option<Shown<'a>>,
    read: Read<'a>,
}
word_methods!(Slider<'a>);

impl<'a> Slider<'a> {
    /// `name` is what it sets.
    pub fn new<N: Numeric>(value: &'a mut N, range: RangeInclusive<N>, name: impl Into<Cow<'a, str>>) -> Self {
        let ends = range.start().to_f64()..=range.end().to_f64();
        let get_set = move |new: Option<f64>| {
            if let Some(new) = new {
                *value = N::from_f64(new);
            }
            value.to_f64()
        };
        Slider {
            get_set: Box::new(get_set),
            range: ends,
            name: name.into(),
            words: Words::default(),
            place: Place::Around,
            icon: None,
            unit: "".into(),
            decimals: (None, None),
            integer: N::INTEGRAL,
            step: None,
            log: false,
            upright: false,
            numbered: true,
            shown: None,
            read: Box::new(read_number),
        }
    }
    /// The name stands inside the bar, which takes all the room there is: for a narrow panel.
    pub fn name_inside(mut self) -> Self {
        self.place = Place::Inside;
        self
    }
    /// Only the bar, where its name already stands beside it.
    pub fn bare(mut self) -> Self {
        self.place = Place::Elsewhere;
        self
    }
    /// An icon in front of the name, in the colour of its group.
    pub fn icon(mut self, icon: Icon, colour: Color32) -> Self {
        self.icon = Some((icon, colour));
        self
    }
    /// The unit after the value (" px", " %").
    pub fn unit(mut self, unit: impl Into<Cow<'a, str>>) -> Self {
        self.unit = unit.into();
        self
    }
    /// The value moves in steps of this size, counted from the start of the range.
    pub fn step(mut self, step: f64) -> Self {
        self.step = (step > 0.0).then_some(step);
        self
    }
    /// Spreads small values over more of the bar (sizes from 1 to 500 px). Needs a range above zero.
    pub fn logarithmic(mut self) -> Self {
        self.log = *self.range.start() > 0.0;
        self
    }
    /// Stands upright and fills from the bottom, without its number (a mixer's fader).
    pub fn upright(mut self) -> Self {
        self.upright = true;
        self
    }
    /// Without the number in the bar: a handle shows where it stands.
    pub fn without_number(mut self) -> Self {
        self.numbered = false;
        self
    }
    /// The most decimals it shows.
    pub fn most_decimals(mut self, most: usize) -> Self {
        self.decimals.1 = Some(most);
        self
    }
    /// Always shows this many decimals.
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = (Some(decimals), Some(decimals));
        self
    }
    /// Shows a value from 0 to 1 as a percentage (0.35 reads "35 %") and reads what is typed the same way.
    pub fn percent(self) -> Self {
        let read = |typed: &str| read_number(typed.trim().trim_end_matches('%')).map(|v| v / 100.0);
        self.decimals(2).written(|v| format!("{:.0} %", v * 100.0), read)
    }
    /// Shows and reads the value in a way of its own (a time, a fraction).
    pub fn written(mut self, shown: impl 'a + Fn(f64) -> String, read: impl 'a + Fn(&str) -> Option<f64>) -> Self {
        self.shown = Some(Box::new(shown));
        self.read = Box::new(read);
        self
    }

    /// Draws it. `changed` says that the value did.
    pub fn show(mut self, ui: &mut Ui) -> Response {
        let words = std::mem::take(&mut self.words);
        words.around(ui, "", |ui| self.placed(ui))
    }

    /// The value now.
    fn get(&mut self) -> f64 {
        (self.get_set)(None)
    }
    /// Sets it, kept in the range.
    fn set(&mut self, value: f64) {
        let value = self.inside(value);
        (self.get_set)(Some(value));
    }
    /// `value` kept in the range. Not `clamp`: a range made from the user's things can be empty or upside down.
    fn inside(&self, value: f64) -> f64 {
        value.min(*self.range.end()).max(*self.range.start())
    }
    /// Where a value stands on the bar, 0 to 1.
    fn to_t(&self, v: f64) -> f32 {
        let (lo, hi) = (*self.range.start(), *self.range.end());
        if hi <= lo {
            return 0.0;
        }
        let v = self.inside(v);
        let t = if self.log { (v / lo).ln() / (hi / lo).ln() } else { (v - lo) / (hi - lo) };
        t.clamp(0.0, 1.0) as f32
    }
    /// The value at a place on the bar.
    fn at_t(&self, t: f32) -> f64 {
        let (lo, hi) = (*self.range.start(), *self.range.end());
        let t = f64::from(t.clamp(0.0, 1.0));
        let v = if self.log { lo * (hi / lo).powf(t) } else { lo + (hi - lo) * t };
        self.rounded(v)
    }
    /// `v` on the nearest step, inside the range.
    fn rounded(&self, v: f64) -> f64 {
        let (from, step) = match self.step {
            Some(step) => (*self.range.start(), step),
            None => (0.0, self.nudge()),
        };
        self.inside(from + ((v - from) / step).round() * step)
    }
    /// What one press of an arrow key moves the value by.
    fn nudge(&self) -> f64 {
        self.step.unwrap_or_else(|| 10f64.powi(-(self.own_decimals() as i32)))
    }
    /// How many decimals its range asks for.
    fn own_decimals(&self) -> usize {
        if self.integer {
            return 0;
        }
        // A logarithmic bar is finest at its low end.
        let reach = if self.log { *self.range.start() * STEPS / 10.0 } else { self.range.end() - self.range.start() };
        // A little under a whole decimal is not worth another digit: 0 to 0.9 reads like 0 to 1.
        let auto = if reach > 0.0 { ((STEPS / reach).log10() - 0.2).ceil().clamp(0.0, 6.0) as usize } else { 0 };
        let auto = auto.max(self.decimals.0.unwrap_or(0));
        self.decimals.1.map_or(auto, |most| auto.min(most))
    }
    /// The value as it is written in the bar.
    fn number(&self, ui: &Ui, value: f64) -> String {
        let fewest = self.own_decimals();
        let most = if self.integer { 0 } else { self.decimals.1.unwrap_or(fewest + TYPED_DECIMALS).max(fewest) };
        match &self.shown {
            Some(show) => show(value),
            None => ui.style().number_formatter.format(value, fewest..=most),
        }
    }

    /// The font of its words.
    fn font(ui: &Ui) -> FontId {
        TextStyle::Body.resolve(ui.style())
    }

    /// The number typed into the bar: shows the field while it is open. Returns its response, for focus.
    fn typing(&mut self, ui: &mut Ui, bar: Rect, id: Id) -> Option<Response> {
        let mut text: String = ui.data(|d| d.get_temp(id))?;
        let field = Field::line(&mut text, &*self.name).id(id.with("box"));
        let field = field.with(|edit| edit.align(Align2::RIGHT_CENTER).margin(vec2(TEXT_PAD, ROW_PAD)));
        let edit = ui.put(bar, |ui: &mut Ui| field.show(ui));
        let (enter, escape) = ui.input(|i| (i.key_pressed(Key::Enter), i.key_pressed(Key::Escape)));
        if !escape && (enter || edit.lost_focus()) {
            let unit = self.unit.trim();
            let bare = if unit.is_empty() { text.trim() } else { text.trim().trim_end_matches(unit) };
            if let Some(v) = (self.read)(bare) {
                self.set(if self.integer { v.round() } else { v });
            }
        }
        if escape || enter || edit.lost_focus() {
            ui.data_mut(|d| d.remove::<String>(id));
        } else {
            ui.data_mut(|d| d.insert_temp(id, text));
        }
        Some(edit)
    }

    /// Opens the field to type a number, with the value in it.
    fn start_typing(&mut self, ui: &Ui, id: Id) {
        let value = self.get();
        let shown = self.number(ui, value);
        let field = id.with("box");
        keyboard::select_from(ui.ctx(), field, 0);
        ui.data_mut(|d| d.insert_temp(id, shown));
    }

    /// Follows the pointer: the value under it, or with Shift a slow move from where it was.
    fn drag(&mut self, ui: &Ui, resp: &Response, bar: Rect, id: Id) {
        let Some(at) = resp.interact_pointer_pos().filter(|_| resp.dragged_by(PointerButton::Primary)) else { return };
        let (before, place) = (id.with("before"), id.with("place"));
        if resp.drag_started() {
            let now = ui.input(|i| i.time);
            let first: Option<(f64, f64)> = ui.data(|d| d.get_temp(before));
            if first.is_none_or(|(_, when)| now - when > DOUBLE_CLICK) {
                let value = self.get();
                ui.data_mut(|d| d.insert_temp(before, (value, now)));
            }
            ui.data_mut(|d| d.remove::<f32>(place));
        }
        let (at, length, moved) = if self.upright {
            (bar.bottom() - at.y, bar.height(), -resp.drag_delta().y)
        } else {
            (at.x - bar.left(), bar.width(), resp.drag_delta().x)
        };
        let length = length.max(1.0);
        let t = if ui.input(|i| i.modifiers.shift) {
            // Kept apart from the value: a slow move is smaller than one step of it.
            let from = ui.data(|d| d.get_temp::<f32>(place)).unwrap_or_else(|| {
                let value = self.get();
                self.to_t(value)
            });
            let t = (from + moved / length * FINE).clamp(0.0, 1.0);
            ui.data_mut(|d| d.insert_temp(place, t));
            t
        } else {
            ui.data_mut(|d| d.remove::<f32>(place));
            at / length
        };
        self.set(self.at_t(t));
    }

    /// The arrow keys step the bar that has the keys, or the one under the pointer while nothing else has them (Shift:
    /// ten steps). The keys are taken, so a tool or canvas shortcut does not also act. A greyed bar takes none: the
    /// pointer still counts as over it, so it has to be asked.
    fn keys(&mut self, ui: &Ui, resp: &Response, id: Id) {
        if !ui.is_enabled() {
            return;
        }
        let focused = resp.has_focus();
        let mut steps = 0.0;
        if focused {
            let filter = EventFilter { horizontal_arrows: true, vertical_arrows: self.upright, ..Default::default() };
            ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, filter));
        }
        if focused || (resp.hovered() && !resp.dragged() && ui.memory(|m| m.focused()).is_none()) {
            let (less, more) = if self.upright { (Key::ArrowDown, Key::ArrowUp) } else { (Key::ArrowLeft, Key::ArrowRight) };
            for (mods, size) in [(Modifiers::SHIFT, 10.0), (Modifiers::NONE, 1.0)] {
                for (key, sign) in [(less, -1.0), (more, 1.0)] {
                    steps += ui.input_mut(|i| i.count_and_consume_key(mods, key)) as f64 * sign * size;
                }
            }
        }
        // What a screen reader asks for.
        steps += ui.input(|i| {
            i.num_accesskit_action_requests(resp.id, Action::Increment) as f64
                - i.num_accesskit_action_requests(resp.id, Action::Decrement) as f64
        });
        if steps != 0.0 {
            let value = self.get();
            self.set(value + steps * self.nudge());
        }
        let asked = ui.input(|i| {
            i.accesskit_action_requests(resp.id, Action::SetValue)
                .filter_map(|r| match r.data {
                    Some(ActionData::NumericValue(v)) => Some(v),
                    _ => None,
                })
                .last()
        });
        if let Some(v) = asked {
            self.set(self.rounded(v));
        }
        if focused && !self.upright && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
            self.start_typing(ui, id);
        }
    }

    /// The bar itself, `room` wide, with its name in it when `named`.
    fn bar(mut self, ui: &mut Ui, room: Vec2, named: bool) -> Response {
        let (outer, mut resp) = ui.allocate_exact_size(room, Sense::drag());
        // Clicks are felt apart from the drag (a right-click menu, `Response::context_menu`): one widget that senses both
        // would not move until the pointer has travelled. No stop of its own for the Tab key: the slider has the name.
        let click = ui.interact(outer, resp.id.with("click"), Sense::CLICK);
        let icon = self.icon.filter(|_| named);
        let bar = if icon.is_some() { Rect::from_min_max(outer.min + vec2(ICON_W, 0.0), outer.max) } else { outer };
        let bar = if self.upright { bar } else { bar.shrink2(vec2(0.0, ROW_PAD)) };
        let id = resp.id.with("typing");
        let old = self.get();
        if self.inside(old) != old {
            self.set(old);
        }
        let field = self.typing(ui, bar, id);
        if field.is_none() {
            let twice = ui.input(|i| i.pointer.button_double_clicked(PointerButton::Primary)) && resp.contains_pointer();
            if twice && !self.upright && ui.is_enabled() {
                // The first press of the double click moved the value: put it back before typing.
                if let Some((first, _)) = ui.data(|d| d.get_temp::<(f64, f64)>(id.with("before"))) {
                    self.set(first);
                }
                self.start_typing(ui, id);
            } else {
                self.drag(ui, &resp, bar, id);
                self.keys(ui, &resp, id);
            }
        }
        let value = self.get();
        if value != old {
            resp.mark_changed();
        }
        resp.widget_info(|| WidgetInfo::slider(ui.is_enabled(), value, &self.name));
        let (lo, hi, nudge) = (*self.range.start(), *self.range.end(), self.nudge());
        ui.ctx().accesskit_node_builder(resp.id, |node| {
            node.set_min_numeric_value(lo);
            node.set_max_numeric_value(hi);
            node.set_numeric_value_step(nudge);
            node.add_action(Action::SetValue);
            node.add_action(Action::Increment);
            node.add_action(Action::Decrement);
        });
        if ui.is_rect_visible(outer) {
            if let Some((icon, tint)) = icon {
                let at = pos2(outer.left() + ICON / 2.0, outer.center().y);
                icon.draw(ui.painter(), at, if ui.is_enabled() { tint } else { faded(tint, OFF_TEXT) });
            }
            if field.is_none() {
                self.paint(ui, &resp, bar, named);
            }
        }
        // While the number is typed the field is the slider: callers wait for it to lose the keys.
        let resp = match field {
            Some(field) => field.union(resp),
            None => resp.union(click),
        };
        resp.on_hover_cursor(if self.upright { CursorIcon::ResizeVertical } else { CursorIcon::ResizeHorizontal })
    }

    /// Draws the bar, its number and its name.
    fn paint(&mut self, ui: &Ui, resp: &Response, bar: Rect, named: bool) {
        let value = self.get();
        let p = ui.painter();
        let zero = if *self.range.start() < 0.0 { self.to_t(0.0) } else { 0.0 };
        let (from, to) = (zero.min(self.to_t(value)), zero.max(self.to_t(value)));
        let fill = if self.upright {
            Rect::from_x_y_ranges(bar.x_range(), bar.bottom() - bar.height() * to..=bar.bottom() - bar.height() * from)
        } else {
            Rect::from_x_y_ranges(bar.left() + bar.width() * from..=bar.left() + bar.width() * to, bar.y_range())
        };
        p.rect_filled(bar, ROUND, CONTROL);
        p.rect_filled(fill, ROUND, SLIDER_FILL);
        if self.upright || !self.numbered {
            // Nothing else shows where it stands: at its low end it looked like an empty box.
            let colour = if ui.is_enabled() { TEXT_SECONDARY } else { faded(TEXT_SECONDARY, OFF_TEXT) };
            p.rect_filled(thumb(bar, self.to_t(value), self.upright), THUMB / 2.0, colour);
        }
        if resp.hovered() || resp.dragged() {
            p.rect_stroke(bar, ROUND, Stroke::new(BORDER, CONTROL_HOVER), StrokeKind::Inside);
        }
        states::focus_ring(ui, resp);
        if self.upright {
            return;
        }
        let ink = |colour: Color32| if ui.is_enabled() { colour } else { faded(colour, OFF_TEXT) };
        let font = Self::font(ui);
        let mut room = bar.shrink2(vec2(TEXT_PAD, 0.0));
        if self.numbered {
            let shown = p.layout_no_wrap(self.number(ui, value) + &self.unit, font.clone(), ink(TEXT));
            let at = pos2(room.right() - shown.size().x, room.center().y - shown.size().y / 2.0);
            room.max.x = at.x - TEXT_PAD;
            p.with_clip_rect(bar.intersect(ui.clip_rect())).galley(at, shown, TEXT);
        }
        if named {
            // The name gives way to the value in a narrow place.
            let name = text::one_line(p, &self.name, font, ink(TEXT_SECONDARY), room.width());
            p.galley(pos2(room.left(), room.center().y - name.size().y / 2.0), name, TEXT);
        }
    }

    /// The width of a bar that holds its name as well as its number.
    fn named_width(&self, ui: &Ui) -> f32 {
        let wide = |words: &str| text::width(ui.painter(), words, Self::font(ui));
        let number = if self.numbered { wide(&(self.number(ui, *self.range.end()) + &self.unit)) + TEXT_PAD } else { 0.0 };
        let icon = if self.icon.is_some() { ICON_W } else { 0.0 };
        (wide(&self.name) + number + 2.0 * TEXT_PAD + icon).max(ui.spacing().slider_width)
    }

    /// Finds its place: a row of its own, a bar among others, or only the bar.
    fn placed(self, ui: &mut Ui) -> Response {
        let (width, height) = (ui.spacing().slider_width, ui.spacing().interact_size.y);
        if self.upright {
            return self.bar(ui, vec2(HIGH, width), false);
        }
        match self.place {
            Place::Inside => self.bar(ui, vec2(ui.available_width(), height), true),
            Place::Elsewhere => self.bar(ui, vec2(width, height), false),
            Place::Around if ui.layout().is_horizontal() => {
                // A row that wraps gives a whole new line to what does not fit.
                let room = if ui.layout().main_wrap() { ui.max_rect().width() } else { ui.available_width() };
                let width = self.named_width(ui).min(room.max(BAR_LEAST));
                self.bar(ui, vec2(width, height), true)
            }
            Place::Around => {
                let name = self.name.clone();
                let mut row = Property::new(&name);
                if let Some((icon, tint)) = self.icon {
                    row = row.icon(icon, tint);
                }
                let row = row.show_row(ui, |ui| self.bar(ui, vec2(ui.available_width(), height), false));
                // With the row, so a tooltip shows over the name too.
                row.inner.union(row.response)
            }
        }
    }
}

/// The handle of `bar` at `t` (0 to 1) of its length, whole inside it at both ends. Pure.
fn thumb(bar: Rect, t: f32, upright: bool) -> Rect {
    let along = |length: f32| THUMB / 2.0 + t * (length - THUMB).max(0.0);
    let (at, size) = if upright {
        (pos2(bar.center().x, bar.bottom() - along(bar.height())), vec2(bar.width(), THUMB))
    } else {
        (pos2(bar.left() + along(bar.width()), bar.center().y), vec2(THUMB, bar.height()))
    };
    Rect::from_center_size(at, size)
}
