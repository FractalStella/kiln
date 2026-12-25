//! The one slider: a bar filled up to its value with the number in it, the way painting apps show brush settings
//! (QA-0126). In a panel it is a property row, its name in the label column; in a tool bar the name stands inside the
//! bar. Press or drag anywhere on it to set the value, hold Shift to move it slowly, double-click (or Enter while it has
//! the keys) to type a number. A range that crosses zero fills from zero.

use super::kit::{PropRow, TextEdit, finish};
use super::{
    CONTROL, CONTROL_HOVER, ROW_RAIL_MIN, SLIDER_FILL, SPACE_M, TEXT, TEXT_SECONDARY, a, elide, focus_ring, glyph, parse_number, size,
};
use eframe::egui::{self, Align2, Color32, Key, Rect, Sense, Ui, accesskit, emath::Numeric, pos2, vec2};
use std::ops::RangeInclusive;

/// Room for the icon in front of the bar.
const ICON_W: f32 = 22.0;
/// The bar's corner and the gap between its edge and its words.
const CORNER: f32 = 4.0;
const TEXT_PAD: f32 = SPACE_M;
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

type Formatter<'a> = Box<dyn 'a + Fn(f64, RangeInclusive<usize>) -> String>;
type Parser<'a> = Box<dyn 'a + Fn(&str) -> Option<f64>>;

/// Where the name stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Name {
    /// In the label column of a property row; inside the bar where things stand side by side.
    Column,
    Inside,
    /// Somewhere else already: only screen readers and feature usage need it.
    Given,
}

#[must_use]
pub struct Slider<'a> {
    get_set: Box<dyn 'a + FnMut(Option<f64>) -> f64>,
    range: RangeInclusive<f64>,
    label: String,
    name: Name,
    icon: Option<(&'a str, Color32)>,
    suffix: String,
    /// The fewest and the most decimals; None leaves it to the range.
    decimals: (Option<usize>, Option<usize>),
    integer: bool,
    step: Option<f64>,
    log: bool,
    vertical: bool,
    show_value: bool,
    formatter: Option<Formatter<'a>>,
    parser: Parser<'a>,
}

impl<'a> Slider<'a> {
    pub fn new<Num: Numeric>(value: &'a mut Num, range: impl Into<RangeInclusive<Num>>) -> Self {
        let range = range.into();
        let ends = range.start().to_f64()..=range.end().to_f64();
        let slider = Self::from_get_set(ends, move |new| {
            if let Some(new) = new {
                *value = Num::from_f64(new);
            }
            value.to_f64()
        });
        if Num::INTEGRAL { slider.integer() } else { slider }
    }
    /// For a value that is not a plain number: called with `None` to read it and `Some` to set it.
    pub fn from_get_set(range: RangeInclusive<f64>, get_set: impl 'a + FnMut(Option<f64>) -> f64) -> Self {
        Slider {
            get_set: Box::new(get_set),
            range,
            label: String::new(),
            name: Name::Column,
            icon: None,
            suffix: String::new(),
            decimals: (None, None),
            integer: false,
            step: None,
            log: false,
            vertical: false,
            show_value: true,
            formatter: None,
            parser: Box::new(parse_number),
        }
    }
    /// What it sets.
    pub fn text(mut self, text: impl Into<egui::WidgetText>) -> Self {
        self.label = text.into().text().to_string();
        self
    }
    /// What it sets, when its name already stands beside it.
    pub fn named(mut self, text: &str) -> Self {
        self.label = text.to_string();
        self.name = Name::Given;
        self
    }
    /// An icon in front of the name, in its group's colour.
    pub fn icon(mut self, id: &'a str, tint: Color32) -> Self {
        self.icon = Some((id, tint));
        self
    }
    /// The unit after the value (" px", " %").
    pub fn suffix(mut self, suffix: impl Into<String>) -> Self {
        self.suffix = suffix.into();
        self
    }
    /// Whole numbers only.
    pub fn integer(mut self) -> Self {
        self.integer = true;
        self
    }
    /// The value moves in steps of this size, counted from the start of the range.
    pub fn step_by(mut self, step: f64) -> Self {
        self.step = (step > 0.0).then_some(step);
        self
    }
    /// Spreads small values over more of the bar (sizes from 1 to 500 px). Needs a range above zero.
    pub fn logarithmic(mut self, on: bool) -> Self {
        self.log = on && *self.range.start() > 0.0;
        self
    }
    /// Stands upright and fills from the bottom, without its number (a mixer's fader).
    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self
    }
    /// Whether the number shows in the bar.
    pub fn show_value(mut self, show: bool) -> Self {
        self.show_value = show;
        self
    }
    pub fn max_decimals(mut self, most: usize) -> Self {
        self.decimals.1 = Some(most);
        self
    }
    pub fn fixed_decimals(mut self, decimals: usize) -> Self {
        self.decimals = (Some(decimals), Some(decimals));
        self
    }
    /// Shows a value from 0 to 1 as a percentage (0.35 reads "35 %") and reads what is typed the same way.
    pub fn percent(self) -> Self {
        self.fixed_decimals(2)
            .custom_formatter(|v, _| format!("{:.0} %", v * 100.0))
            .custom_parser(|text| parse_number(text.trim().trim_end_matches('%')).map(|v| v / 100.0))
    }
    pub fn custom_formatter(mut self, formatter: impl 'a + Fn(f64, RangeInclusive<usize>) -> String) -> Self {
        self.formatter = Some(Box::new(formatter));
        self
    }
    pub fn custom_parser(mut self, parser: impl 'a + Fn(&str) -> Option<f64>) -> Self {
        self.parser = Box::new(parser);
        self
    }

    fn get(&mut self) -> f64 {
        (self.get_set)(None)
    }
    fn set(&mut self, value: f64) {
        let value = self.inside(value);
        (self.get_set)(Some(value));
    }
    /// `value` kept in the range. Not `clamp`: a range made from the user's things can be empty or upside down.
    fn inside(&self, value: f64) -> f64 {
        value.min(*self.range.end()).max(*self.range.start())
    }
    fn to_t(&self, v: f64) -> f32 {
        let (lo, hi) = (*self.range.start(), *self.range.end());
        if hi <= lo {
            return 0.0;
        }
        let v = self.inside(v);
        let t = if self.log { (v / lo).ln() / (hi / lo).ln() } else { (v - lo) / (hi - lo) };
        t.max(0.0).min(1.0) as f32
    }
    fn from_t(&self, t: f32) -> f64 {
        let (lo, hi) = (*self.range.start(), *self.range.end());
        let t = f64::from(t.max(0.0).min(1.0));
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
    fn own_decimals(&self) -> usize {
        if self.integer {
            return 0;
        }
        // A logarithmic bar is finest at its low end.
        let reach = if self.log { *self.range.start() * STEPS / 10.0 } else { self.range.end() - self.range.start() };
        // A little under a whole decimal is not worth another digit: 0 to 0.9 reads like 0 to 1.
        let auto = if reach > 0.0 { ((STEPS / reach).log10() - 0.2).ceil().max(0.0).min(6.0) as usize } else { 0 };
        let auto = auto.max(self.decimals.0.unwrap_or(0));
        self.decimals.1.map_or(auto, |most| auto.min(most))
    }
    fn number(&self, ui: &Ui, value: f64) -> String {
        let fewest = self.own_decimals();
        let most = if self.integer { 0 } else { self.decimals.1.unwrap_or(fewest + TYPED_DECIMALS).max(fewest) };
        match &self.formatter {
            Some(show) => show(value, fewest..=most),
            None => ui.style().number_formatter.format(value, fewest..=most),
        }
    }

    fn font(ui: &Ui) -> egui::FontId {
        egui::TextStyle::Body.resolve(ui.style())
    }

    /// The number typed into the bar: shows the field while it is open. Returns its response, for focus.
    fn typing(&mut self, ui: &mut Ui, bar: Rect, id: egui::Id) -> Option<egui::Response> {
        let mut text: String = ui.data(|d| d.get_temp(id))?;
        let edit =
            ui.put(bar, TextEdit::singleline(&mut text).id(id.with("box")).align(Align2::RIGHT_CENTER).margin(vec2(TEXT_PAD, ROW_PAD)));
        let (enter, escape) = ui.input(|i| (i.key_pressed(Key::Enter), i.key_pressed(Key::Escape)));
        if !escape && (enter || edit.lost_focus()) {
            let unit = self.suffix.trim();
            let bare = if unit.is_empty() { text.trim() } else { text.trim().trim_end_matches(unit) };
            if let Some(v) = (self.parser)(bare) {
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

    fn start_typing(&mut self, ui: &Ui, id: egui::Id) {
        let value = self.get();
        let shown = self.number(ui, value);
        let field = id.with("box");
        let mut state = egui::text_edit::TextEditState::default();
        let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(shown.chars().count()));
        state.cursor.set_char_range(Some(all));
        state.store(ui.ctx(), field);
        ui.memory_mut(|m| m.request_focus(field));
        ui.data_mut(|d| d.insert_temp(id, shown));
    }

    /// Follows the pointer: the value under it, or with Shift a slow move from where it was.
    fn drag(&mut self, ui: &Ui, resp: &egui::Response, bar: Rect, id: egui::Id) {
        let Some(at) = resp.interact_pointer_pos().filter(|_| resp.dragged_by(egui::PointerButton::Primary)) else { return };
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
        let (at, length, moved) = if self.vertical {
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
            let t = (from + moved / length * FINE).max(0.0).min(1.0);
            ui.data_mut(|d| d.insert_temp(place, t));
            t
        } else {
            ui.data_mut(|d| d.remove::<f32>(place));
            at / length
        };
        self.set(self.from_t(t));
    }

    /// The arrow keys step the bar that has the keys, or the one under the pointer while nothing else has them (Shift:
    /// ten steps). The keys are taken, so a tool or canvas shortcut does not also act. A greyed bar takes none: the
    /// pointer still counts as over it, so it has to be asked.
    fn keys(&mut self, ui: &Ui, resp: &egui::Response, id: egui::Id) {
        if !ui.is_enabled() {
            return;
        }
        let focused = resp.has_focus();
        let mut steps = 0.0;
        if focused {
            let filter = egui::EventFilter { horizontal_arrows: true, vertical_arrows: self.vertical, ..Default::default() };
            ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, filter));
        }
        if focused || (resp.hovered() && !resp.dragged() && ui.memory(|m| m.focused()).is_none()) {
            let (less, more) = if self.vertical { (Key::ArrowDown, Key::ArrowUp) } else { (Key::ArrowLeft, Key::ArrowRight) };
            for (mods, size) in [(egui::Modifiers::SHIFT, 10.0), (egui::Modifiers::NONE, 1.0)] {
                for (key, sign) in [(less, -1.0), (more, 1.0)] {
                    steps += ui.input_mut(|i| i.count_and_consume_key(mods, key)) as f64 * sign * size;
                }
            }
        }
        // What a screen reader asks for.
        steps += ui.input(|i| {
            i.num_accesskit_action_requests(resp.id, accesskit::Action::Increment) as f64
                - i.num_accesskit_action_requests(resp.id, accesskit::Action::Decrement) as f64
        });
        if steps != 0.0 {
            let value = self.get();
            self.set(value + steps * self.nudge());
        }
        let asked = ui.input(|i| {
            i.accesskit_action_requests(resp.id, accesskit::Action::SetValue)
                .filter_map(|r| match r.data {
                    Some(accesskit::ActionData::NumericValue(v)) => Some(v),
                    _ => None,
                })
                .last()
        });
        if let Some(v) = asked {
            self.set(self.rounded(v));
        }
        if focused && !self.vertical && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter)) {
            self.start_typing(ui, id);
        }
    }

    /// The bar itself, `room` wide, with its name in it when `named`.
    fn bar(mut self, ui: &mut Ui, room: egui::Vec2, named: bool) -> egui::Response {
        let (outer, mut resp) = ui.allocate_exact_size(room, Sense::drag());
        // Clicks are felt apart from the drag (a right-click menu, `Response::context_menu`): one widget that senses both
        // would not move until the pointer has travelled. No stop of its own for the Tab key: the slider has the name.
        let click = ui.interact(outer, resp.id.with("click"), Sense::CLICK);
        let icon = self.icon.filter(|_| named);
        let bar = if icon.is_some() { Rect::from_min_max(outer.min + vec2(ICON_W, 0.0), outer.max) } else { outer };
        let bar = if self.vertical { bar } else { bar.shrink2(vec2(0.0, ROW_PAD)) };
        let id = resp.id.with("typing");
        let old = self.get();
        if self.inside(old) != old {
            self.set(old);
        }
        let field = self.typing(ui, bar, id);
        if field.is_none() {
            let twice = ui.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Primary)) && resp.contains_pointer();
            if twice && !self.vertical && ui.is_enabled() {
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
        resp.widget_info(|| egui::WidgetInfo::slider(ui.is_enabled(), value, &self.label));
        let (lo, hi, nudge) = (*self.range.start(), *self.range.end(), self.nudge());
        ui.ctx().accesskit_node_builder(resp.id, |node| {
            node.set_min_numeric_value(lo);
            node.set_max_numeric_value(hi);
            node.set_numeric_value_step(nudge);
            node.add_action(accesskit::Action::SetValue);
            node.add_action(accesskit::Action::Increment);
            node.add_action(accesskit::Action::Decrement);
        });
        if ui.is_rect_visible(outer) {
            if let Some((id, tint)) = icon {
                let at = pos2(outer.left() + size::ICON / 2.0, outer.center().y);
                glyph(ui.painter(), id, at, if ui.is_enabled() { tint } else { a(tint, OFF_TEXT) });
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
        finish(ui, resp).on_hover_cursor(if self.vertical { egui::CursorIcon::ResizeVertical } else { egui::CursorIcon::ResizeHorizontal })
    }

    fn paint(&mut self, ui: &Ui, resp: &egui::Response, bar: Rect, named: bool) {
        let value = self.get();
        let p = ui.painter();
        let zero = if *self.range.start() < 0.0 { self.to_t(0.0) } else { 0.0 };
        let (from, to) = (zero.min(self.to_t(value)), zero.max(self.to_t(value)));
        let fill = if self.vertical {
            Rect::from_x_y_ranges(bar.x_range(), bar.bottom() - bar.height() * to..=bar.bottom() - bar.height() * from)
        } else {
            Rect::from_x_y_ranges(bar.left() + bar.width() * from..=bar.left() + bar.width() * to, bar.y_range())
        };
        p.rect_filled(bar, CORNER, CONTROL);
        p.rect_filled(fill, CORNER, SLIDER_FILL);
        if self.vertical || !self.show_value {
            // Nothing else shows where it stands: at its low end it looked like an empty box.
            let colour = if ui.is_enabled() { TEXT_SECONDARY } else { a(TEXT_SECONDARY, OFF_TEXT) };
            p.rect_filled(thumb(bar, self.to_t(value), self.vertical), THUMB / 2.0, colour);
        }
        if resp.hovered() || resp.dragged() {
            p.rect_stroke(bar, CORNER, egui::Stroke::new(super::BORDER_WIDTH, CONTROL_HOVER), egui::StrokeKind::Inside);
        }
        focus_ring(ui, resp);
        if self.vertical {
            return;
        }
        let ink = |colour: Color32| if ui.is_enabled() { colour } else { a(colour, OFF_TEXT) };
        let font = Self::font(ui);
        let mut room = bar.shrink2(vec2(TEXT_PAD, 0.0));
        if self.show_value {
            let shown = p.layout_no_wrap(self.number(ui, value) + &self.suffix, font.clone(), ink(TEXT));
            let at = pos2(room.right() - shown.size().x, room.center().y - shown.size().y / 2.0);
            room.max.x = at.x - TEXT_PAD;
            p.with_clip_rect(bar.intersect(ui.clip_rect())).galley(at, shown, TEXT);
        }
        if named {
            // The name gives way to the value in a narrow place.
            let name = elide(p, &self.label, &font, room.width().max(0.0), false);
            p.text(room.left_center(), Align2::LEFT_CENTER, name, font, ink(TEXT_SECONDARY));
        }
    }

    /// The width of a bar that holds its name as well as its number.
    fn named_width(&self, ui: &Ui) -> f32 {
        let wide = |text: String| ui.painter().layout_no_wrap(text, Self::font(ui), TEXT).size().x;
        let number = if self.show_value { wide(self.number(ui, *self.range.end()) + &self.suffix) + TEXT_PAD } else { 0.0 };
        let icon = if self.icon.is_some() { ICON_W } else { 0.0 };
        (wide(self.label.clone()) + number + 2.0 * TEXT_PAD + icon).max(ui.spacing().slider_width)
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

impl egui::Widget for Slider<'_> {
    fn ui(self, ui: &mut Ui) -> egui::Response {
        let (width, height) = (ui.spacing().slider_width, ui.spacing().interact_size.y);
        if self.vertical {
            return self.bar(ui, vec2(size::CONTROL, width), false);
        }
        if self.name == Name::Inside {
            return self.bar(ui, vec2(ui.available_width(), height), true);
        }
        if self.label.is_empty() || self.name == Name::Given {
            return self.bar(ui, vec2(width, height), false);
        }
        if ui.layout().is_horizontal() {
            // A row that wraps gives a whole new line to what does not fit.
            let room = if ui.layout().main_wrap() { ui.max_rect().width() } else { ui.available_width() };
            let width = self.named_width(ui).min(room.max(ROW_RAIL_MIN));
            return self.bar(ui, vec2(width, height), true);
        }
        let label = self.label.clone();
        let mut row = PropRow::new(&label);
        if let Some((id, tint)) = self.icon {
            row = row.icon(id, tint);
        }
        let row = row.show(ui, |ui| self.bar(ui, vec2(ui.available_width(), height), false));
        // With the row, so a tooltip shows over the name too.
        row.inner.union(row.response)
    }
}

/// The slider with its name inside the bar, as wide as the room it is given: for tool bars and narrow docks.
#[must_use]
pub struct BarSlider<'a>(Slider<'a>);

impl<'a> BarSlider<'a> {
    pub fn new(value: &'a mut f32, range: RangeInclusive<f32>, label: &'a str) -> Self {
        let mut slider = Slider::new(value, range).fixed_decimals(0).text(label);
        slider.name = Name::Inside;
        BarSlider(slider)
    }
    /// An icon in front of the bar, in its group's colour.
    pub fn icon(self, id: &'a str, tint: Color32) -> Self {
        BarSlider(self.0.icon(id, tint))
    }
    /// The unit after the value (" px", " %").
    pub fn suffix(self, suffix: &str) -> Self {
        BarSlider(self.0.suffix(suffix))
    }
    pub fn decimals(self, decimals: usize) -> Self {
        BarSlider(self.0.fixed_decimals(decimals))
    }
    /// Spreads small values over more of the bar (sizes from 1 to 500 px). Needs a range above zero.
    pub fn logarithmic(self) -> Self {
        BarSlider(self.0.logarithmic(true))
    }
    /// The form for panels: a property row, its name in the label column.
    pub fn in_row(self) -> Self {
        BarSlider(Slider { name: Name::Column, ..self.0 })
    }
}

impl egui::Widget for BarSlider<'_> {
    fn ui(self, ui: &mut Ui) -> egui::Response {
        ui.add(self.0)
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/theme/bar_slider/tests.rs"]
mod tests;
