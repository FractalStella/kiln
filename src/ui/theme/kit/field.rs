//! The fields: a line or block of text, a search, a number. All of them have the soft FIELD fill, a little lighter than
//! the panel, and keep what they hold on the middle line of their row. The builder methods are egui's, forwarded one for
//! one (see `kit`).

use super::{finish, name};
use crate::theme::{TEXT, TEXT_SECONDARY, glyph, look, size};
#[allow(unused_imports)]
use eframe::egui::{self, widgets::*, *};
use std::ops::RangeInclusive;
use std::sync::Arc;

/// Room at the left of a search field for its icon, and at the right for the button that clears it.
const SEARCH_PAD: i8 = (size::ICON + size::GAP_M) as i8;

#[must_use]
pub struct DragValue<'a>(egui::DragValue<'a>);
impl Widget for DragValue<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let resp = look::with_text_selection(ui, |ui| Widget::ui(self.0, ui));
        finish(ui, resp)
    }
}

#[must_use]
pub struct TextEdit<'t> {
    edit: egui::TextEdit<'t>,
    /// One line that nothing gave a height or a frame of its own: it is as tall as the controls beside it.
    own_height: bool,
    search: bool,
}
impl Widget for TextEdit<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        self.show(ui).response.response
    }
}

impl<'a> DragValue<'a> {
    pub fn new<Num: emath::Numeric>(value: &'a mut Num) -> Self {
        Self(egui::DragValue::new(value))
    }
    pub fn from_get_set(get_set_value: impl 'a + FnMut(Option<f64>) -> f64) -> Self {
        Self(egui::DragValue::from_get_set(get_set_value))
    }
    pub fn min_size(self, min_size: Vec2) -> Self {
        Self(self.0.min_size(min_size))
    }
    pub fn speed(self, speed: impl Into<f64>) -> Self {
        Self(self.0.speed(speed))
    }
    pub fn range<Num: emath::Numeric>(self, range: RangeInclusive<Num>) -> Self {
        Self(self.0.range(range))
    }
    pub fn clamp_existing_to_range(self, clamp_existing_to_range: bool) -> Self {
        Self(self.0.clamp_existing_to_range(clamp_existing_to_range))
    }
    pub fn format(self, format: ValueFormat<'a>) -> Self {
        Self(self.0.format(format))
    }
    pub fn prefix(self, prefix: impl IntoAtoms<'a>) -> Self {
        Self(self.0.prefix(prefix))
    }
    pub fn suffix(self, suffix: impl IntoAtoms<'a>) -> Self {
        Self(self.0.suffix(suffix))
    }
    pub fn min_decimals(self, min_decimals: usize) -> Self {
        Self(self.0.min_decimals(min_decimals))
    }
    pub fn max_decimals(self, max_decimals: usize) -> Self {
        Self(self.0.max_decimals(max_decimals))
    }
    pub fn max_decimals_opt(self, max_decimals: Option<usize>) -> Self {
        Self(self.0.max_decimals_opt(max_decimals))
    }
    pub fn fixed_decimals(self, num_decimals: usize) -> Self {
        Self(self.0.fixed_decimals(num_decimals))
    }
    pub fn custom_formatter(self, formatter: impl 'a + Fn(f64, RangeInclusive<usize>) -> String) -> Self {
        Self(self.0.custom_formatter(formatter))
    }
    pub fn custom_parser(self, parser: impl 'a + Fn(&str) -> Option<f64>) -> Self {
        Self(self.0.custom_parser(parser))
    }
    pub fn binary(self, min_width: usize, twos_complement: bool) -> Self {
        Self(self.0.binary(min_width, twos_complement))
    }
    pub fn octal(self, min_width: usize, twos_complement: bool) -> Self {
        Self(self.0.octal(min_width, twos_complement))
    }
    pub fn hexadecimal(self, min_width: usize, twos_complement: bool, upper: bool) -> Self {
        Self(self.0.hexadecimal(min_width, twos_complement, upper))
    }
    pub fn update_while_editing(self, update: bool) -> Self {
        Self(self.0.update_while_editing(update))
    }
    pub fn clip_text(self, clip_text: bool) -> Self {
        Self(self.0.clip_text(clip_text))
    }
}

impl<'t> TextEdit<'t> {
    pub fn singleline(text: &'t mut dyn TextBuffer) -> Self {
        // egui puts the text at the top of a field taller than one line of it.
        Self { edit: egui::TextEdit::singleline(text).align(Align2::LEFT_CENTER), own_height: true, search: false }
    }
    pub fn multiline(text: &'t mut dyn TextBuffer) -> Self {
        Self { edit: egui::TextEdit::multiline(text), own_height: false, search: false }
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
        crate::ui::dialog::first_field(&resp);
        out.response.response = finish(ui, resp);
        out
    }
}
