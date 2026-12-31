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
pub use field::{DragValue, TextEdit, focus_all, focus_from};
pub use row::{
    PropRow, ROW_MAX_W, ROW_RAIL_MIN, ROW_VALUE_W, VecResponse, VecRow, form_row, label_width, prop_row, row_label, setting_row,
    shown_value, slider_row,
};
pub(super) use section::fold_arrow;
pub use section::{
    Fold, FoldResponse, MENU_SECTION_MAX_W, SECTION_ROW, disclosure, fold, group, group_frame, heading_end, item_card, section,
    section_card, section_card_fold, section_row, section_title,
};

/// Every control's response passes here once it is drawn: the seam for behaviour all controls share. Feature usage
/// (`ui::usage`) needs nothing more than the control's name, which egui already reports.
pub(super) fn finish(ui: &Ui, resp: Response) -> Response {
    crate::ui::usage::note(ui.ctx(), &resp);
    resp
}

/// The edge that says a control can be pressed, over one that egui drew. Not where the place takes a control's fill
/// away (a menu's rows), nor while egui draws its ring of key focus.
fn control_edge(ui: &Ui, resp: &Response, round: CornerRadius, chosen: bool) {
    let bare = ui.visuals().widgets.inactive.weak_bg_fill == Color32::TRANSPARENT;
    if !bare && !resp.has_focus() && !resp.is_pointer_button_down_on() {
        crate::theme::look::control_edge(ui.painter(), resp.rect, round, crate::theme::look::State::of(resp, chosen));
    }
}

/// `control_edge` for the button of a drop-down egui drew in this `Ui`. Answers with where the button is: the
/// drop-down's own answer holds its label too.
fn combo_edge(ui: &Ui, button: Id) -> Option<Rect> {
    let resp = ui.ctx().read_response(button)?;
    control_edge(ui, &resp, crate::theme::look::ROUND.into(), false);
    Some(resp.rect)
}

mod chip;
mod choice;
mod crumbs;
pub(super) mod steady;
mod switch;
pub use chip::{chip, chip_at, chip_removable, chip_size};
pub use choice::{Tile, even_widths, segmented, segmented_even, segmented_icons, segmented_rows, segmented_str, side_row, tiles};
pub use crumbs::crumbs;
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
    /// Whether it has the kit's own fill at rest, and with it the edge of a control.
    filled: bool,
    round: CornerRadius,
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
        } else if self.filled {
            control_edge(ui, &resp, self.round, self.chosen);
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
pub struct ComboBox<'a> {
    inner: egui::ComboBox<'a>,
    /// What egui makes the button's id from, in the same way as its own constructors.
    salt: IdSalt,
    width: Option<f32>,
    cut: bool,
}

// Builder methods, forwarded one for one from egui 0.37 (written once by a script, now kept by hand): after an egui
// upgrade, compare them with the new builders and add or drop methods to match.
impl<'a> Button<'a> {
    /// Exactly this wide with its label in the middle; the kit gives the height. (`min_size` leaves the label at the
    /// side the layout starts from.)
    pub fn wide(self, width: f32) -> Self {
        Self { width: Some(width), ..self }
    }
    /// Every constructor ends here, so all buttons start with one corner.
    fn made(inner: egui::Button<'a>, chosen: bool, filled: bool) -> Self {
        let round = crate::theme::look::ROUND.into();
        Self { inner: inner.corner_radius(round), chosen, width: None, filled, round }
    }
    pub fn new(atoms: impl IntoAtoms<'a>) -> Self {
        Self::made(egui::Button::new(with_arrow(atoms)), false, true)
    }
    pub fn selectable(selected: bool, atoms: impl IntoAtoms<'a>) -> Self {
        Self::made(egui::Button::selectable(selected, with_arrow(atoms)), selected, false)
    }
    pub fn image(image: impl Into<Image<'a>>) -> Self {
        Self::made(egui::Button::image(image), false, true)
    }
    pub fn image_and_text(image: impl Into<Image<'a>>, text: impl Into<WidgetText>) -> Self {
        Self::made(egui::Button::image_and_text(image, text), false, true)
    }
    pub fn opt_image_and_text(image: Option<Image<'a>>, text: Option<WidgetText>) -> Self {
        Self::made(egui::Button::opt_image_and_text(image, text), false, true)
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
        Self { inner: self.inner.fill(fill), filled: false, ..self }
    }
    pub fn stroke(self, stroke: impl Into<Stroke>) -> Self {
        Self { inner: self.inner.stroke(stroke), filled: false, ..self }
    }
    pub fn small(self) -> Self {
        Self { inner: self.inner.small(), ..self }
    }
    pub fn frame(self, frame: bool) -> Self {
        Self { inner: self.inner.frame(frame), filled: self.filled && frame, ..self }
    }
    pub fn frame_when_inactive(self, frame_when_inactive: bool) -> Self {
        Self { inner: self.inner.frame_when_inactive(frame_when_inactive), filled: self.filled && frame_when_inactive, ..self }
    }
    pub fn sense(self, sense: Sense) -> Self {
        Self { inner: self.inner.sense(sense), ..self }
    }
    pub fn min_size(self, min_size: Vec2) -> Self {
        Self { inner: self.inner.min_size(min_size), ..self }
    }
    pub fn corner_radius(self, corner_radius: impl Into<CornerRadius>) -> Self {
        let round = corner_radius.into();
        Self { inner: self.inner.corner_radius(round), round, ..self }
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
    fn made(salt: IdSalt, inner: egui::ComboBox<'a>) -> Self {
        Self { inner: inner.icon(closed_arrow), salt, width: None, cut: false }
    }
    pub fn new(id_salt: impl AsIdSalt, label: impl IntoAtoms<'a>) -> Self {
        Self::made(IdSalt::new(&id_salt), egui::ComboBox::new(id_salt, label))
    }
    pub fn from_label(label: impl IntoAtoms<'a>) -> Self {
        let label = label.into_atoms();
        Self::made(label.salt(), egui::ComboBox::from_label(label))
    }
    pub fn from_id_salt(id_salt: impl AsIdSalt) -> Self {
        Self::made(IdSalt::new(&id_salt), egui::ComboBox::from_id_salt(id_salt))
    }
    pub fn width(self, width: f32) -> Self {
        Self { width: Some(width), ..self }
    }
    pub fn height(self, height: f32) -> Self {
        Self { inner: self.inner.height(height), ..self }
    }
    pub fn selected_text(self, selected_text: impl IntoAtoms<'a>) -> Self {
        Self { inner: self.inner.selected_text(selected_text), ..self }
    }
    pub fn wrap_mode(self, wrap_mode: TextWrapMode) -> Self {
        Self { inner: self.inner.wrap_mode(wrap_mode), ..self }
    }
    pub fn wrap(self) -> Self {
        Self { inner: self.inner.wrap(), ..self }
    }
    /// Cuts a long choice at the control's own width.
    pub fn truncate(self) -> Self {
        Self { inner: self.inner.truncate(), cut: true, ..self }
    }
    pub fn close_behavior(self, close_behavior: PopupCloseBehavior) -> Self {
        Self { inner: self.inner.close_behavior(close_behavior), ..self }
    }
}

impl<'a> ComboBox<'a> {
    pub fn show_ui<R>(self, ui: &mut Ui, menu_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<Option<R>> {
        self.steady(ui, |combo, ui| {
            let out = combo.show_ui(ui, menu_contents);
            (out.response.clone(), out)
        })
    }

    pub fn show_index<Text: IntoAtoms<'a>>(self, ui: &mut Ui, selected: &mut usize, len: usize, get: impl Fn(usize) -> Text) -> Response {
        self.steady(ui, |combo, ui| {
            let resp = combo.show_index(ui, selected, len, get);
            (resp.clone(), resp)
        })
    }

    /// Shows the control as wide as the longest choice it has shown, so a choice does not move what is beside it.
    fn steady<R>(self, ui: &mut Ui, show: impl FnOnce(egui::ComboBox<'a>, &mut Ui) -> (Response, R)) -> R {
        if self.cut {
            // egui lets a long choice fill the room that is left, over what stands beside the control.
            let width = self.width.unwrap_or(ui.spacing().combo_width);
            let combo = self.inner.width(width).popup_style(crate::ui::menu::style.into());
            let (resp, out) = crate::theme::at_most(ui, width, |ui| {
                // The button's id comes from the `Ui` it is drawn in, which is this one.
                let button = ui.make_persistent_id(self.salt);
                let shown = show(combo, ui);
                combo_edge(ui, button);
                shown
            });
            finish(ui, resp);
            return out;
        }
        let button = ui.make_persistent_id(self.salt);
        let key = button.with("choice_width");
        let least = steady::width(ui, key, self.width.unwrap_or(ui.spacing().combo_width));
        let (resp, out) = show(self.inner.width(least).popup_style(crate::ui::menu::style.into()), ui);
        let drawn = combo_edge(ui, button).map_or(least, |rect| rect.width());
        steady::keep(ui, key, drawn, least);
        finish(ui, resp);
        out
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

/// A button that opens a menu under it. In a menu it is a submenu row: give that one its icon with `ui::menu::sub`.
pub fn menu_button<'a, R>(ui: &mut Ui, atoms: impl IntoAtoms<'a>, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<Option<R>> {
    let atoms = atoms.into_atoms();
    if egui::containers::menu::is_in_menu(ui) {
        let text = atoms.text().map(String::from).unwrap_or_default();
        return crate::ui::menu::sub(ui, "", &text, add_contents);
    }
    let (response, inner) = MenuButton::new(atoms).ui(ui, add_contents);
    InnerResponse::new(inner.map(|i| i.inner), response)
}

/// A button that opens a menu below it.
#[must_use]
pub struct MenuButton<'a> {
    button: Button<'a>,
    stays: bool,
}

impl<'a> MenuButton<'a> {
    pub fn new(atoms: impl IntoAtoms<'a>) -> Self {
        Self::from_button(Button::new(atoms))
    }

    pub fn from_button(button: Button<'a>) -> Self {
        Self { button, stays: false }
    }

    /// A click inside keeps the menu open, so several settings can be changed in a row; rows that act call `ui.close()`.
    pub fn stays_open(mut self) -> Self {
        self.stays = true;
        self
    }

    pub fn ui<R>(self, ui: &mut Ui, content: impl FnOnce(&mut Ui) -> R) -> (Response, Option<InnerResponse<R>>) {
        let resp = ui.add(self.button);
        let inner = crate::ui::menu::under_button(ui, &resp, self.stays, content);
        (resp, inner)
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

/// `name` for a row or tab that can be the chosen one.
pub fn name_selected(ui: &Ui, resp: Response, name: &str, selected: bool) -> Response {
    resp.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), selected, name));
    finish(ui, resp)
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
