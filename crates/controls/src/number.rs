//! The one number field: drag it sideways, or click and type. It reads "1,5" and "1.5" alike.
use crate::field::with_text_selection;
use crate::steady;
use crate::text;
use crate::tip::{Words, word_methods};
use egui::emath::Numeric;
use egui::{DragValue, Event, Id, Key, Response, Ui, Vec2, vec2};
use std::borrow::Cow;
use std::ops::RangeInclusive;

/// The widest a number makes its own field.
const WIDEST: f32 = 74.0;

type Shown<'a> = Box<dyn 'a + Fn(f64) -> String>;
type Read<'a> = Box<dyn 'a + Fn(&str) -> Option<f64>>;

/// ```ignore
/// Number::new(&mut width, "Width").range(1..=4096).unit(" px").show(ui);
/// ```
#[must_use = "call `show`"]
pub struct Number<'a> {
    field: DragValue<'a>,
    name: Cow<'a, str>,
    words: Words<'a>,
    range: Option<(f64, f64)>,
    decimals: Option<usize>,
    before: &'a str,
    unit: &'a str,
    size: Vec2,
    read: Read<'a>,
}
word_methods!(Number<'a>);

impl<'a> Number<'a> {
    /// `name` is what it sets: screen readers say it.
    pub fn new<N: Numeric>(value: &'a mut N, name: impl Into<Cow<'a, str>>) -> Self {
        Number {
            field: DragValue::new(value),
            name: name.into(),
            words: Words::default(),
            range: None,
            decimals: None,
            before: "",
            unit: "",
            size: Vec2::ZERO,
            read: Box::new(read_number),
        }
    }
    /// The least and the most it can be.
    pub fn range<N: Numeric>(mut self, range: RangeInclusive<N>) -> Self {
        self.range = Some((range.start().to_f64(), range.end().to_f64()));
        self.field = self.field.range(range);
        self
    }
    /// How much it changes for each point of a drag.
    pub fn speed(mut self, speed: f64) -> Self {
        self.field = self.field.speed(speed);
        self
    }
    /// The most decimals it shows.
    pub fn most_decimals(mut self, most: usize) -> Self {
        self.decimals = Some(most);
        self.field = self.field.max_decimals(most);
        self
    }
    /// Always shows this many decimals.
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = Some(decimals);
        self.field = self.field.fixed_decimals(decimals);
        self
    }
    /// What stands after it (" px"). Typing it too does no harm.
    pub fn unit(mut self, unit: &'a str) -> Self {
        self.unit = unit;
        self
    }
    /// What stands before it ("H ").
    pub fn before(mut self, before: &'a str) -> Self {
        self.before = before;
        self
    }
    /// At least this large; without it, as wide as its longest number.
    pub fn size(mut self, size: Vec2) -> Self {
        self.size = size;
        self
    }
    /// Shows and reads the number in a way of its own (a time, a fraction).
    pub fn written(mut self, shown: impl 'a + Fn(f64) -> String, read: impl 'a + Fn(&str) -> Option<f64>) -> Self {
        let shown: Shown = Box::new(shown);
        self.field = self.field.custom_formatter(move |value, _| shown(value));
        self.read = Box::new(read);
        self
    }

    /// Draws it: as wide as the longest number of its range and never narrower than it was, so what stands beside it
    /// keeps its place while the number changes.
    pub fn show(self, ui: &mut Ui) -> Response {
        let Number { field, name, words, range, decimals, before, unit, size, read } = self;
        let shown_name = name.clone();
        words.around(ui, "", |ui| {
            let key = ui.next_auto_id().with("number_width");
            let longest = range.map_or(0.0, |range| {
                let widest = format!("{before}{}{unit}", longest_number(range, decimals.unwrap_or(0)));
                let font = ui.style().drag_value_text_style.resolve(ui.style());
                let wide = text::width(ui.painter(), &widest, font) + 2.0 * ui.spacing().button_padding.x;
                wide.min(WIDEST).min(ui.available_width())
            });
            let own = ui.spacing().interact_size.max(size).max(vec2(longest, 0.0));
            let least = vec2(steady::width(ui, key, own.x), own.y);
            let parse = move |typed: &str| read(typed.trim().trim_end_matches(unit.trim()));
            let field = field.prefix(before).suffix(unit).custom_parser(parse).min_size(least);
            let own_events = hand_over_typed(ui, key);
            let resp = with_text_selection(ui, |ui| ui.add(field));
            if let Some(events) = own_events {
                ui.input_mut(|i| i.events = events);
            }
            if resp.clicked() {
                keep_typed(ui, key);
            }
            steady::keep(ui, key, resp.rect.width(), least.x);
            ui.ctx().accesskit_node_builder(resp.id, |node| node.set_label(&*shown_name));
            resp
        })
    }
}

/// A number as people write it: "1,5", "1.5", "- 3", "1 000". Nothing for what is no number.
pub fn read_number(typed: &str) -> Option<f64> {
    let plain: String = typed.chars().filter(|c| !c.is_whitespace()).map(|c| if c == ',' { '.' } else { c }).collect();
    plain.replace('\u{2212}', "-").parse().ok().filter(|value: &f64| value.is_finite())
}

/// Typed text and the keys that edit it.
fn is_typing(event: &Event) -> bool {
    matches!(event, Event::Text(_) | Event::Paste(_) | Event::Key { key: Key::Backspace | Key::Delete | Key::Enter, .. })
}

/// egui turns a number into a text field in the frame after the click. When a frame is slow, what was typed right after
/// the click arrives together with it and would be lost: it is taken out of this frame and kept for the next.
fn keep_typed(ui: &Ui, key: Id) {
    let typed: Vec<Event> = ui.input_mut(|i| {
        let released = i.events.iter().rposition(|e| matches!(e, Event::PointerButton { pressed: false, .. }));
        let after = i.events.split_off(released.map_or(i.events.len(), |at| at + 1));
        let (typed, rest): (Vec<_>, Vec<_>) = after.into_iter().partition(is_typing);
        i.events.extend(rest);
        typed
    });
    if !typed.is_empty() {
        ui.data_mut(|d| d.insert_temp(key.with("typed"), typed));
        ui.ctx().request_repaint();
    }
}

/// Puts what [`keep_typed`] kept in front of this frame's events, and gives those alone to put back once the field has
/// read them: nothing else may hear a key twice.
fn hand_over_typed(ui: &Ui, key: Id) -> Option<Vec<Event>> {
    let mut typed = ui.data_mut(|d| d.remove_temp::<Vec<Event>>(key.with("typed")))?;
    Some(ui.input_mut(|i| {
        let own = i.events.clone();
        typed.append(&mut i.events);
        i.events = typed;
        own
    }))
}

/// The widest number of a range, with 0 for every digit. Nothing for a range without a useful end.
fn longest_number((low, high): (f64, f64), decimals: usize) -> String {
    /// More digits than any number that is typed; such a range is only a guard.
    const DIGITS: usize = 6;
    let digits = |value: f64| format!("{:.0}", value.abs().trunc()).len();
    let most = digits(low).max(digits(high));
    if !low.is_finite() || !high.is_finite() || most > DIGITS {
        return String::new();
    }
    let sign = if low < 0.0 { "-" } else { "" };
    let part = if decimals > 0 { format!(".{}", "0".repeat(decimals)) } else { String::new() };
    format!("{sign}{}{part}", "0".repeat(most))
}
