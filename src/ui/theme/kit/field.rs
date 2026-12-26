//! The fields: a line or block of text, a search, a number. All of them have the soft FIELD fill, a little lighter than
//! the panel, and keep what they hold on the middle line of their row. The builder methods are egui's, forwarded one for
//! one (see `kit`).

use super::{finish, name, steady};
use crate::theme::{TEXT, TEXT_SECONDARY, glyph, look, size};
#[allow(unused_imports)]
use eframe::egui::{self, widgets::*, *};
use std::ops::RangeInclusive;
use std::sync::Arc;

/// Room at the left of a search field for its icon, and at the right for the button that clears it.
const SEARCH_PAD: i8 = (size::ICON + size::GAP_M) as i8;

#[must_use]
pub struct DragValue<'a> {
    inner: egui::DragValue<'a>,
    range: Option<(f64, f64)>,
    decimals: usize,
    /// What stands before and after the number.
    around: String,
    min_size: Vec2,
}
impl Widget for DragValue<'_> {
    /// As wide as the longest number of its range, and never narrower than it was, so what stands beside it keeps its
    /// place while the number changes.
    fn ui(self, ui: &mut Ui) -> Response {
        let key = ui.next_auto_id().with(("number_width", &self.around));
        let longest = self.range.map_or(0.0, |range| {
            let font = ui.style().drag_value_text_style.resolve(ui.style());
            let text = longest_number(range, self.decimals) + &self.around;
            let text = ui.painter().layout_no_wrap(text, font, TEXT).size().x + 2.0 * ui.spacing().button_padding.x;
            text.min(size::NUMBER_W).min(ui.available_width())
        });
        let own = ui.spacing().interact_size.max(self.min_size).max(vec2(longest, 0.0));
        let least = vec2(steady::width(ui, key, own.x), own.y);
        let own_events = hand_over_typed(ui, key);
        let resp = look::with_text_selection(ui, |ui| Widget::ui(self.inner.min_size(least), ui));
        if let Some(events) = own_events {
            ui.input_mut(|i| i.events = events);
        }
        if resp.clicked() {
            keep_typed(ui, key);
        }
        steady::keep(ui, key, resp.rect.width(), least.x);
        finish(ui, resp)
    }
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
        let (typed, rest) = after.into_iter().partition(is_typing);
        i.events.extend::<Vec<Event>>(rest);
        typed
    });
    if !typed.is_empty() {
        ui.data_mut(|d| d.insert_temp(key.with("typed"), typed));
        ui.ctx().request_repaint();
    }
}

/// Puts what `keep_typed` kept in front of this frame's events, and returns those alone to put back after the field has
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

/// The widest text a number of `range` can have, with 0 for every digit. Nothing for a range without a useful end.
fn longest_number((low, high): (f64, f64), decimals: usize) -> String {
    /// More digits than any number that is typed; such a range is only a guard.
    const DIGITS: usize = 6;
    let digits = |v: f64| format!("{:.0}", v.abs().trunc()).len();
    let most = digits(low).max(digits(high));
    if !low.is_finite() || !high.is_finite() || most > DIGITS {
        return String::new();
    }
    let sign = if low < 0.0 { "-" } else { "" };
    let part = if decimals > 0 { format!(".{}", "0".repeat(decimals)) } else { String::new() };
    format!("{sign}{}{part}", "0".repeat(most))
}

/// Gives the text field `id` the keyboard with all of its text selected, so typing replaces it.
pub fn focus_all(ctx: &egui::Context, id: Id) {
    focus_from(ctx, id, 0);
}

/// Like `focus_all`, but the first `keep` letters stay when something is typed.
pub fn focus_from(ctx: &egui::Context, id: Id, keep: usize) {
    let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
    // egui keeps a cursor inside the text it finds.
    let part = egui::text::CCursorRange::two(egui::text::CCursor::new(keep), egui::text::CCursor::new(usize::MAX));
    state.cursor.set_char_range(Some(part));
    state.store(ctx, id);
    ctx.memory_mut(|m| m.request_focus(id));
}

#[must_use]
pub struct TextEdit<'t> {
    edit: egui::TextEdit<'t>,
    /// One line that nothing gave a height or a frame of its own: it is as tall as the controls beside it.
    own_height: bool,
    line: bool,
    search: bool,
}
impl Widget for TextEdit<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        self.show(ui).response.response
    }
}

impl<'a> DragValue<'a> {
    fn from(inner: egui::DragValue<'a>) -> Self {
        Self { inner, range: None, decimals: 0, around: String::new(), min_size: Vec2::ZERO }
    }
    pub fn new<Num: emath::Numeric>(value: &'a mut Num) -> Self {
        Self::from(egui::DragValue::new(value))
    }
    pub fn from_get_set(get_set_value: impl 'a + FnMut(Option<f64>) -> f64) -> Self {
        Self::from(egui::DragValue::from_get_set(get_set_value))
    }
    pub fn min_size(self, min_size: Vec2) -> Self {
        Self { min_size, ..self }
    }
    pub fn speed(self, speed: impl Into<f64>) -> Self {
        Self { inner: self.inner.speed(speed), ..self }
    }
    pub fn range<Num: emath::Numeric>(self, range: RangeInclusive<Num>) -> Self {
        let ends = (range.start().to_f64(), range.end().to_f64());
        Self { inner: self.inner.range(range), range: Some(ends), ..self }
    }
    pub fn clamp_existing_to_range(self, clamp_existing_to_range: bool) -> Self {
        Self { inner: self.inner.clamp_existing_to_range(clamp_existing_to_range), ..self }
    }
    pub fn format(self, format: ValueFormat<'a>) -> Self {
        Self { inner: self.inner.format(format), ..self }
    }
    pub fn prefix(self, prefix: impl IntoAtoms<'a>) -> Self {
        let prefix = prefix.into_atoms();
        let around = self.around + &prefix.text().unwrap_or_default();
        Self { inner: self.inner.prefix(prefix), around, ..self }
    }
    pub fn suffix(self, suffix: impl IntoAtoms<'a>) -> Self {
        let suffix = suffix.into_atoms();
        let around = self.around + &suffix.text().unwrap_or_default();
        Self { inner: self.inner.suffix(suffix), around, ..self }
    }
    pub fn min_decimals(self, min_decimals: usize) -> Self {
        Self { inner: self.inner.min_decimals(min_decimals), decimals: self.decimals.max(min_decimals), ..self }
    }
    pub fn max_decimals(self, max_decimals: usize) -> Self {
        Self { inner: self.inner.max_decimals(max_decimals), ..self }
    }
    pub fn max_decimals_opt(self, max_decimals: Option<usize>) -> Self {
        Self { inner: self.inner.max_decimals_opt(max_decimals), ..self }
    }
    pub fn fixed_decimals(self, num_decimals: usize) -> Self {
        Self { inner: self.inner.fixed_decimals(num_decimals), decimals: num_decimals, ..self }
    }
    pub fn custom_formatter(self, formatter: impl 'a + Fn(f64, RangeInclusive<usize>) -> String) -> Self {
        Self { inner: self.inner.custom_formatter(formatter), ..self }
    }
    pub fn custom_parser(self, parser: impl 'a + Fn(&str) -> Option<f64>) -> Self {
        Self { inner: self.inner.custom_parser(parser), ..self }
    }
    /// Shows a value from 0 to 1 as a percentage, as `Slider::percent` does.
    pub fn percent(self) -> Self {
        self.custom_formatter(|v, _| format!("{:.0} %", v * 100.0))
            .custom_parser(|text| crate::theme::parse_number(text.trim().trim_end_matches('%')).map(|v| v / 100.0))
    }
    pub fn binary(self, min_width: usize, twos_complement: bool) -> Self {
        Self { inner: self.inner.binary(min_width, twos_complement), ..self }
    }
    pub fn octal(self, min_width: usize, twos_complement: bool) -> Self {
        Self { inner: self.inner.octal(min_width, twos_complement), ..self }
    }
    pub fn hexadecimal(self, min_width: usize, twos_complement: bool, upper: bool) -> Self {
        Self { inner: self.inner.hexadecimal(min_width, twos_complement, upper), ..self }
    }
    pub fn update_while_editing(self, update: bool) -> Self {
        Self { inner: self.inner.update_while_editing(update), ..self }
    }
    pub fn clip_text(self, clip_text: bool) -> Self {
        Self { inner: self.inner.clip_text(clip_text), ..self }
    }
}

impl<'t> TextEdit<'t> {
    pub fn singleline(text: &'t mut dyn TextBuffer) -> Self {
        // egui puts the text at the top of a field taller than one line of it.
        Self { edit: egui::TextEdit::singleline(text).align(Align2::LEFT_CENTER), own_height: true, line: true, search: false }
    }
    pub fn multiline(text: &'t mut dyn TextBuffer) -> Self {
        Self { edit: egui::TextEdit::multiline(text), own_height: false, line: false, search: false }
    }
    /// A search or filter field: its icon in front, `hint` while it is empty, and a cross that empties it.
    pub fn search(text: &'t mut dyn TextBuffer, hint: impl IntoAtoms<'static>) -> Self {
        Self { search: true, ..Self::singleline(text).hint_text(hint) }.margin(Margin::symmetric(0, 2))
    }
    fn with(self, change: impl FnOnce(egui::TextEdit<'t>) -> egui::TextEdit<'t>) -> Self {
        Self { edit: change(self.edit), ..self }
    }
    pub fn code_editor(self) -> Self {
        self.with(|e| e.code_editor())
    }
    pub fn id(self, id: Id) -> Self {
        self.with(|e| e.id(id))
    }
    pub fn id_source(self, id_salt: impl AsIdSalt) -> Self {
        self.with(|e| e.id_source(id_salt))
    }
    pub fn id_salt(self, id_salt: impl AsIdSalt) -> Self {
        self.with(|e| e.id_salt(id_salt))
    }
    pub fn hint_text(self, hint_text: impl IntoAtoms<'static>) -> Self {
        self.with(|e| e.hint_text(hint_text))
    }
    pub fn prefix(self, prefix: impl IntoAtoms<'static>) -> Self {
        self.with(|e| e.prefix(prefix))
    }
    pub fn suffix(self, suffix: impl IntoAtoms<'static>) -> Self {
        self.with(|e| e.suffix(suffix))
    }
    pub fn background_color(self, color: Color32) -> Self {
        self.with(|e| e.background_color(color))
    }
    pub fn password(self, password: bool) -> Self {
        self.with(|e| e.password(password))
    }
    pub fn font(self, font_selection: impl Into<FontSelection>) -> Self {
        self.with(|e| e.font(font_selection))
    }
    pub fn text_color(self, text_color: Color32) -> Self {
        self.with(|e| e.text_color(text_color))
    }
    pub fn text_color_opt(self, text_color: Option<Color32>) -> Self {
        self.with(|e| e.text_color_opt(text_color))
    }
    pub fn layouter(self, layouter: &'t mut dyn FnMut(&Ui, &dyn TextBuffer, f32) -> Arc<Galley>) -> Self {
        self.with(|e| e.layouter(layouter))
    }
    pub fn interactive(self, interactive: bool) -> Self {
        self.with(|e| e.interactive(interactive))
    }
    pub fn frame(self, frame: Frame) -> Self {
        TextEdit { own_height: false, ..self.with(|e| e.frame(frame)) }
    }
    pub fn margin(self, margin: impl Into<Margin>) -> Self {
        let mut margin = margin.into();
        if self.search {
            // The icon and the cross stand at the ends.
            margin.left = margin.left.max(SEARCH_PAD);
            margin.right = margin.right.max(SEARCH_PAD);
        }
        self.with(|e| e.margin(margin))
    }
    pub fn desired_width(self, desired_width: f32) -> Self {
        self.with(|e| e.desired_width(desired_width))
    }
    pub fn desired_rows(self, desired_height_rows: usize) -> Self {
        self.with(|e| e.desired_rows(desired_height_rows))
    }
    pub fn lock_focus(self, tab_will_indent: bool) -> Self {
        self.with(|e| e.lock_focus(tab_will_indent))
    }
    pub fn event_filter(self, event_filter: EventFilter) -> Self {
        self.with(|e| e.event_filter(event_filter))
    }
    pub fn cursor_at_end(self, b: bool) -> Self {
        self.with(|e| e.cursor_at_end(b))
    }
    pub fn clip_text(self, b: bool) -> Self {
        self.with(|e| e.clip_text(b))
    }
    pub fn char_limit(self, limit: usize) -> Self {
        self.with(|e| e.char_limit(limit))
    }
    pub fn align(self, align: Align2) -> Self {
        self.with(|e| e.align(align))
    }
    pub fn min_size(self, min_size: Vec2) -> Self {
        TextEdit { own_height: false, ..self.with(|e| e.min_size(min_size)) }
    }
    pub fn return_key(self, return_key: impl Into<Option<KeyboardShortcut>>) -> Self {
        self.with(|e| e.return_key(return_key))
    }

    pub fn show(self, ui: &mut Ui) -> egui::text_edit::TextEditOutput {
        let mut edit = self.edit;
        if self.own_height {
            // In a rectangle of its own (`ui.put`, `add_sized`) the field never grows past it.
            edit = edit.min_size(vec2(0.0, ui.spacing().interact_size.y.min(ui.available_height())));
        }
        let (mut out, text) = look::with_text_selection(ui, |ui| edit.show_returning_text(ui));
        let mut resp = out.response.response.clone();
        if self.search {
            let side = f32::from(SEARCH_PAD);
            let end = |left: f32| Rect::from_min_size(pos2(left, resp.rect.top()), vec2(side, resp.rect.height()));
            glyph(ui.painter(), "search", end(resp.rect.left()).center(), TEXT_SECONDARY);
            if !text.as_str().is_empty() {
                let at = end(resp.rect.right() - side);
                let cross = ui.interact(at, resp.id.with("clear"), Sense::click()).on_hover_cursor(CursorIcon::Default);
                let cross = name(ui, cross, "Clear the search");
                glyph(ui.painter(), "close", at.center(), if cross.hovered() { TEXT } else { TEXT_SECONDARY });
                if cross.clicked() {
                    text.clear();
                    resp.mark_changed();
                }
            }
        }
        crate::ui::dialog::first_field(&resp, self.line);
        out.response.response = finish(ui, resp);
        out
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/ui/theme/number_tests.rs"]
mod number_tests;
