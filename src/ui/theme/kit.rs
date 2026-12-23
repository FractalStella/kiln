//! Kiln's own controls: every button, check box, radio button, slider, number field, text field, drop-down and colour
//! button a screen shows comes from here or from the kit helpers built on it (`btn`, `icon_btn`, `kit::switch`...),
//! never from egui directly (owner, 2026-12-21; `tests/unit/ui/theme/kit` refuses raw egui controls elsewhere). Each one
//! goes through `finish`, the one place to change how every control behaves. The types mirror egui's builders method
//! for method, so a call site reads the same as before.

// The forwarded signatures name egui's types unqualified, as egui writes them.
#[allow(unused_imports)]
use eframe::egui::{
    self,
    containers::*,
    style::{StyleModifier, WidgetVisuals},
    widgets::*,
    *,
};

mod field;
mod row;
mod section;
pub use super::bar_slider::Slider;
pub use field::{DragValue, TextEdit};
pub use row::{
    PropRow, ROW_MAX_W, ROW_RAIL_MIN, ROW_VALUE_W, VecResponse, VecRow, form_row, label_width, prop_row, row_label, shown_value, slider_row,
};
pub use section::{
    Fold, FoldResponse, MENU_SECTION_MAX_W, SECTION_ROW, disclosure, fold, group, group_frame, item_card, section, section_card,
    section_card_fold, section_row, section_title,
};

/// Every control's response passes here once it is drawn: the seam for behaviour all controls share. Feature usage
/// (`ui::usage`) needs nothing more than the control's name, which egui already reports.
pub(super) fn finish(ui: &Ui, resp: Response) -> Response {
    crate::ui::usage::note(ui.ctx(), &resp);
    resp
}

mod chip;
mod choice;
mod switch;
pub use chip::{chip, chip_at, chip_size};
pub use choice::{Tile, segmented, segmented_icons, segmented_rows, segmented_str, tiles};
pub use switch::{Mark, switch, tick};

/// The one arrow of everything that opens a list below it: drop-downs, menu buttons, and any button whose label
/// ends in "▾". Beside a styled label, give it as its own part: `(RichText::new(name).strong(), kit::arrow())`.
pub fn arrow() -> Atom<'static> {
    let side = crate::theme::size::BADGE;
    Atom::paint(Vec2::splat(side), move |ui, args| {
        crate::theme::glyph_sized(ui.painter(), "down", args.rect.center(), args.fallback_text_color, side);
    })
}

/// The arrow of a closed drop-down.
fn closed_arrow(ui: &Ui, rect: Rect, look: &WidgetVisuals, _open: bool) {
    crate::theme::glyph_sized(ui.painter(), "down", rect.center(), look.fg_stroke.color, crate::theme::size::BADGE);
}

/// `atoms` with a "▾" typed at the end of a plain label drawn as `arrow`.
fn with_arrow<'a>(atoms: impl IntoAtoms<'a>) -> Atoms<'a> {
    let mut atoms = Atoms::new(atoms);
    let mut found = false;
    if let Some(WidgetText::Text(label)) = atoms.iter_texts_mut().last()
        && let (name, true) = crate::theme::split_arrow(label)
    {
        *label = name.to_owned();
        found = true;
    }
    if found {
        atoms.push_right(arrow());
    }
    atoms
}

#[must_use]
pub struct Button<'a> {
    inner: egui::Button<'a>,
    chosen: bool,
    width: Option<f32>,
}
impl Widget for Button<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        // In a column a chosen button is a row of a list, so it has the row's light edge; beside others it is a choice.
        let row = self.chosen && ui.layout().is_vertical();
        let resp = match self.width {
            Some(width) => ui.add_sized([width, ui.spacing().interact_size.y], self.inner),
            None => ui.add(self.inner),
        };
        if row {
            crate::theme::look::row_edge(ui.painter(), resp.rect);
        }
        finish(ui, resp)
    }
}

#[must_use]
pub struct Checkbox<'a> {
    checked: &'a mut bool,
    atoms: Atoms<'a>,
    some: bool,
}
impl Widget for Checkbox<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let Self { checked, atoms, some } = self;
        let resp = switch::marked(ui, switch::Label { atoms, name: "", cut: false }, false, |r| {
            if r.clicked() {
                *checked = !*checked;
                r.mark_changed();
            }
            if some { Mark::Some } else { (*checked).into() }
        });
        finish(ui, resp)
    }
}

#[must_use]
pub struct RadioButton<'a> {
    checked: bool,
    atoms: Atoms<'a>,
}
impl Widget for RadioButton<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let Self { checked, atoms } = self;
        let resp = switch::marked(ui, switch::Label { atoms, name: "", cut: false }, true, |_| checked.into());
        finish(ui, resp)
    }
}

#[must_use]
pub struct ComboBox<'a>(egui::ComboBox<'a>);

// Builder methods, forwarded one for one from egui 0.37 (written once by a script, now kept by hand): after an egui
// upgrade, compare them with the new builders and add or drop methods to match.
impl<'a> Button<'a> {
    /// Exactly this wide with its label in the middle; the kit gives the height. (`min_size` leaves the label at the
    /// side the layout starts from.)
    pub fn wide(self, width: f32) -> Self {
        Self { width: Some(width), ..self }
    }
    pub fn new(atoms: impl IntoAtoms<'a>) -> Self {
        Self { inner: egui::Button::new(with_arrow(atoms)).corner_radius(crate::theme::look::ROUND), chosen: false, width: None }
    }
    pub fn selectable(selected: bool, atoms: impl IntoAtoms<'a>) -> Self {
        Self {
            inner: egui::Button::selectable(selected, with_arrow(atoms)).corner_radius(crate::theme::look::ROUND),
            chosen: selected,
            width: None,
        }
    }
    pub fn image(image: impl Into<Image<'a>>) -> Self {
        Self { inner: egui::Button::image(image), chosen: false, width: None }
    }
    pub fn image_and_text(image: impl Into<Image<'a>>, text: impl Into<WidgetText>) -> Self {
        Self { inner: egui::Button::image_and_text(image, text), chosen: false, width: None }
    }
    pub fn opt_image_and_text(image: Option<Image<'a>>, text: Option<WidgetText>) -> Self {
        Self { inner: egui::Button::opt_image_and_text(image, text), chosen: false, width: None }
    }
    pub fn wrap_mode(self, wrap_mode: TextWrapMode) -> Self {
        Self { inner: self.inner.wrap_mode(wrap_mode), ..self }
    }
    pub fn wrap(self) -> Self {
        Self { inner: self.inner.wrap(), ..self }
    }
    pub fn truncate(self) -> Self {
        Self { inner: self.inner.truncate(), ..self }
    }
    pub fn fill(self, fill: impl Into<Color32>) -> Self {
        Self { inner: self.inner.fill(fill), ..self }
    }
    pub fn stroke(self, stroke: impl Into<Stroke>) -> Self {
        Self { inner: self.inner.stroke(stroke), ..self }
    }
    pub fn small(self) -> Self {
        Self { inner: self.inner.small(), ..self }
    }
    pub fn frame(self, frame: bool) -> Self {
        Self { inner: self.inner.frame(frame), ..self }
    }
    pub fn frame_when_inactive(self, frame_when_inactive: bool) -> Self {
        Self { inner: self.inner.frame_when_inactive(frame_when_inactive), ..self }
    }
    pub fn sense(self, sense: Sense) -> Self {
        Self { inner: self.inner.sense(sense), ..self }
    }
    pub fn min_size(self, min_size: Vec2) -> Self {
        Self { inner: self.inner.min_size(min_size), ..self }
    }
    pub fn corner_radius(self, corner_radius: impl Into<CornerRadius>) -> Self {
        Self { inner: self.inner.corner_radius(corner_radius), ..self }
    }
    pub fn image_tint_follows_text_color(self, image_tint_follows_text_color: bool) -> Self {
        Self { inner: self.inner.image_tint_follows_text_color(image_tint_follows_text_color), ..self }
    }
    pub fn shortcut_text(self, shortcut_text: impl IntoAtoms<'a>) -> Self {
        Self { inner: self.inner.shortcut_text(shortcut_text), ..self }
    }
    pub fn left_text(self, left_text: impl IntoAtoms<'a>) -> Self {
        Self { inner: self.inner.left_text(left_text), ..self }
    }
    pub fn right_text(self, right_text: impl IntoAtoms<'a>) -> Self {
        Self { inner: self.inner.right_text(right_text), ..self }
    }
    pub fn selected(self, selected: bool) -> Self {
        Self { inner: self.inner.selected(selected), chosen: selected, ..self }
    }
    pub fn gap(self, gap: f32) -> Self {
        Self { inner: self.inner.gap(gap), ..self }
    }
}

impl<'a> Checkbox<'a> {
    pub fn new(checked: &'a mut bool, atoms: impl IntoAtoms<'a>) -> Self {
        Self { checked, atoms: Atoms::new(atoms), some: false }
    }
    pub fn without_text(checked: &'a mut bool) -> Self {
        Self { checked, atoms: Atoms::default(), some: false }
    }
    pub fn indeterminate(self, some: bool) -> Self {
        Self { some, ..self }
    }
}

impl<'a> RadioButton<'a> {
    pub fn new(checked: bool, atoms: impl IntoAtoms<'a>) -> Self {
        Self { checked, atoms: Atoms::new(atoms) }
    }
}

impl<'a> ComboBox<'a> {
    pub fn new(id_salt: impl AsIdSalt, label: impl IntoAtoms<'a>) -> Self {
        Self(egui::ComboBox::new(id_salt, label).icon(closed_arrow))
    }
    pub fn from_label(label: impl IntoAtoms<'a>) -> Self {
        Self(egui::ComboBox::from_label(label).icon(closed_arrow))
    }
    pub fn from_id_salt(id_salt: impl AsIdSalt) -> Self {
        Self(egui::ComboBox::from_id_salt(id_salt).icon(closed_arrow))
    }
    pub fn width(self, width: f32) -> Self {
        Self(self.0.width(width))
    }
    pub fn height(self, height: f32) -> Self {
        Self(self.0.height(height))
    }
    pub fn selected_text(self, selected_text: impl IntoAtoms<'a>) -> Self {
        Self(self.0.selected_text(selected_text))
    }
    pub fn wrap_mode(self, wrap_mode: TextWrapMode) -> Self {
        Self(self.0.wrap_mode(wrap_mode))
    }
    pub fn wrap(self) -> Self {
        Self(self.0.wrap())
    }
    pub fn truncate(self) -> Self {
        Self(self.0.truncate())
    }
    pub fn close_behavior(self, close_behavior: PopupCloseBehavior) -> Self {
        Self(self.0.close_behavior(close_behavior))
    }
    pub fn popup_style(self, popup_style: StyleModifier) -> Self {
        Self(self.0.popup_style(popup_style))
    }
}

impl<'a> ComboBox<'a> {
    pub fn show_ui<R>(self, ui: &mut Ui, menu_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<Option<R>> {
        let mut out = self.0.show_ui(ui, menu_contents);
        out.response = finish(ui, out.response);
        out
    }

    pub fn show_index<Text: IntoAtoms<'a>>(self, ui: &mut Ui, selected: &mut usize, len: usize, get: impl Fn(usize) -> Text) -> Response {
        let resp = self.0.show_index(ui, selected, len, get);
        finish(ui, resp)
    }
}

pub fn checkbox<'a>(ui: &mut Ui, checked: &'a mut bool, atoms: impl IntoAtoms<'a>) -> Response {
    ui.add(Checkbox::new(checked, atoms))
}

pub fn radio<'a>(ui: &mut Ui, selected: bool, atoms: impl IntoAtoms<'a>) -> Response {
    ui.add(RadioButton::new(selected, atoms))
}

pub fn radio_value<'a, V: PartialEq>(ui: &mut Ui, current: &mut V, alternative: V, atoms: impl IntoAtoms<'a>) -> Response {
    let mut resp = radio(ui, *current == alternative, atoms);
    if resp.clicked() && *current != alternative {
        *current = alternative;
        resp.mark_changed();
    }
    resp
}

pub fn selectable_label<'a>(ui: &mut Ui, checked: bool, text: impl IntoAtoms<'a>) -> Response {
    ui.add(Button::selectable(checked, text))
}

pub fn selectable_value<'a, V: PartialEq>(ui: &mut Ui, current: &mut V, selected: V, text: impl IntoAtoms<'a>) -> Response {
    let mut resp = selectable_label(ui, *current == selected, text);
    if resp.clicked() && *current != selected {
        *current = selected;
        resp.mark_changed();
    }
    resp
}

pub fn toggle_value<'a>(ui: &mut Ui, selected: &mut bool, atoms: impl IntoAtoms<'a>) -> Response {
    let mut resp = selectable_label(ui, *selected, atoms);
    if resp.clicked() {
        *selected = !*selected;
        resp.mark_changed();
    }
    resp
}

pub fn small_button<'a>(ui: &mut Ui, atoms: impl IntoAtoms<'a>) -> Response {
    ui.add(Button::new(atoms).small())
}

pub fn link(ui: &mut Ui, text: impl Into<WidgetText>) -> Response {
    let resp = ui.link(text);
    finish(ui, resp)
}

pub fn text_edit_singleline<S: TextBuffer>(ui: &mut Ui, text: &mut S) -> Response {
    ui.add(TextEdit::singleline(text))
}

pub fn color_edit_button_srgba(ui: &mut Ui, srgba: &mut Color32) -> Response {
    let resp = ui.color_edit_button_srgba(srgba);
    finish(ui, resp)
}

pub fn color_edit_button_srgb(ui: &mut Ui, srgb: &mut [u8; 3]) -> Response {
    let resp = ui.color_edit_button_srgb(srgb);
    finish(ui, resp)
}

pub fn color_edit_button_rgb(ui: &mut Ui, rgb: &mut [f32; 3]) -> Response {
    let resp = ui.color_edit_button_rgb(rgb);
    finish(ui, resp)
}

pub fn color_edit_button_rgba_unmultiplied(ui: &mut Ui, rgba: &mut [f32; 4]) -> Response {
    let resp = ui.color_edit_button_rgba_unmultiplied(rgba);
    finish(ui, resp)
}

pub fn color_edit_button_srgba_unmultiplied(ui: &mut Ui, srgba: &mut [u8; 4]) -> Response {
    let resp = ui.color_edit_button_srgba_unmultiplied(srgba);
    finish(ui, resp)
}

pub fn menu_button<'a, R>(ui: &mut Ui, atoms: impl IntoAtoms<'a>, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<Option<R>> {
    let mut out = ui.menu_button(with_arrow(atoms), add_contents);
    out.response = finish(ui, out.response);
    out
}

/// How a menu of settings closes: switches and choices keep it open, so several can be changed in a row; entries
/// that act call `ui.close()`. egui's default closes a menu on any click inside it.
pub fn settings_menu_config() -> egui::containers::menu::MenuConfig {
    egui::containers::menu::MenuConfig::new().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
}

/// A menu of settings opened from `button` (see `settings_menu_config`). A press on the plain background closes it.
pub fn settings_menu<R>(button: &Response, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    let out = egui::Popup::menu(button).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(add).map(|r| r.inner);
    crate::theme::close_menu_on_background_press(&button.ctx, button);
    out
}

/// A button that opens a menu below it.
#[must_use]
pub struct MenuButton<'a>(egui::containers::menu::MenuButton<'a>);

impl<'a> MenuButton<'a> {
    pub fn new(atoms: impl IntoAtoms<'a>) -> Self {
        Self(egui::containers::menu::MenuButton::new(with_arrow(atoms)))
    }

    pub fn from_button(button: Button<'a>) -> Self {
        Self(egui::containers::menu::MenuButton::from_button(button.inner))
    }

    pub fn config(self, config: egui::containers::menu::MenuConfig) -> Self {
        Self(self.0.config(config))
    }

    pub fn ui<R>(self, ui: &mut Ui, content: impl FnOnce(&mut Ui) -> R) -> (Response, Option<InnerResponse<R>>) {
        let (resp, inner) = self.0.ui(ui, content);
        (finish(ui, resp), inner)
    }
}

/// A control drawn by hand (a card, a swatch, a row): its area, named for screen readers and feature usage, so it
/// is a control like any other. `name` is what it does ("Open Forest.png"), usually its tooltip.
pub fn hand_drawn(ui: &mut Ui, size: Vec2, sense: Sense, name: &str) -> (Rect, Response) {
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
    (rect, finish(ui, resp))
}

/// `hand_drawn` for a row or tab that can be the chosen one: screen readers hear whether it is selected.
pub fn hand_drawn_selected(ui: &mut Ui, size: Vec2, sense: Sense, name: &str, selected: bool) -> (Rect, Response) {
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    resp.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), selected, name));
    (rect, finish(ui, resp))
}

/// Names a hand-drawn control made with `ui.interact` or a sensing `Ui`, for screen readers and feature usage.
pub fn name(ui: &Ui, resp: Response, name: &str) -> Response {
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
    finish(ui, resp)
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/theme/kit_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../tests/unit/ui/theme/controls_tests.rs"]
mod controls_tests;
