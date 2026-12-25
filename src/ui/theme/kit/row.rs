//! The property row: the name left, the value in its column on the right, everything on one middle line. Every panel of
//! settings is made of these, so the columns line up from row to row and from module to module.

use super::{DragValue, Slider};
use crate::theme::{
    AXIS_X, AXIS_Y, AXIS_Z, HOVER, LABEL_W, MENU_SECTION_MAX_W, SPACE_XS, TEXT, TEXT_MUTED, TEXT_SECONDARY, drag_value, glyph, size,
};
use eframe::egui::{self, Align, Color32, InnerResponse, Layout, Rect, Response, RichText, Sense, Ui, vec2};

/// The least room for the number in a bar, wide enough for "2000.0 px" (QA-0242), and for the bar beside it. The names
/// give way first.
pub const ROW_VALUE_W: f32 = 76.0;
pub const ROW_RAIL_MIN: f32 = 48.0;
/// The widest a row grows: on a wide page the value stays near its name.
pub const ROW_MAX_W: f32 = 480.0;
/// The widest a slider or field that fills its column grows, also on a page.
const VALUE_MAX_W: f32 = ROW_MAX_W - LABEL_W;
/// The part of a settings page's width the names take.
const ABOUT_SHARE: f32 = 0.5;
/// The part of a panel's width the names take, up to LABEL_W.
const LABEL_SHARE: f32 = 0.36;
/// The edge colours of the fields of a `VecRow`, in the order they are shown.
const AXES: [Color32; 3] = [AXIS_X, AXIS_Y, AXIS_Z];
/// The air at each side of a number in the joined fields of a `VecRow`: three of them share one column.
const VEC_PAD: f32 = 6.0;
/// The dot at the end of a changed setting's name, and the room it takes from the name.
const DOT_R: f32 = 2.0;
const DOT_ROOM: f32 = 8.0;

/// One row of settings. `prop_row` and `form_row` are the short ways to make one.
#[must_use]
pub struct PropRow<'a> {
    label: &'a str,
    help: &'a str,
    about: &'a str,
    unit: &'a str,
    icon: Option<(&'a str, Color32)>,
    ink: Color32,
    wide: bool,
    changed: bool,
}

impl<'a> PropRow<'a> {
    pub fn new(label: &'a str) -> Self {
        PropRow { label, help: "", about: "", unit: "", icon: None, ink: TEXT_SECONDARY, wide: false, changed: false }
    }
    /// The tooltip on the name.
    pub fn help(mut self, help: &'a str) -> Self {
        self.help = help;
        self
    }
    /// For a row of a settings page: a line about the setting stands under its name, the names take half the width, the
    /// control the other half, and a line closes the row. Both texts wrap; no icon or unit.
    pub fn about(mut self, about: &'a str) -> Self {
        self.about = about;
        self.wide = true;
        self
    }
    /// The unit after the name, for a row of several numbers ("Position m").
    pub fn unit(mut self, unit: &'a str) -> Self {
        self.unit = unit;
        self
    }
    pub fn icon(mut self, id: &'a str, tint: Color32) -> Self {
        self.icon = Some((id, tint));
        self
    }
    /// A brighter name: the setting differs from its default.
    pub fn strong(self, strong: bool) -> Self {
        if strong { self.ink(TEXT) } else { self }
    }
    /// A small dot after the name: the setting differs from its default. For a long list of settings, where a brighter
    /// name alone does not say why.
    pub fn changed(mut self, changed: bool) -> Self {
        self.changed = changed;
        self
    }
    /// The name in another colour, for what the module marks (a value with a key at the playhead).
    pub fn ink(mut self, ink: Color32) -> Self {
        self.ink = ink;
        self
    }
    /// For a page instead of a panel: a name column of LABEL_W and all the room that is left for the value.
    pub fn wide(mut self) -> Self {
        self.wide = true;
        self
    }

    /// Draws the row; `add` lays out the value from the left of its column.
    pub fn show<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        let most = if egui::containers::menu::is_in_menu(ui) {
            MENU_SECTION_MAX_W
        } else if self.wide {
            f32::INFINITY
        } else {
            ROW_MAX_W
        };
        let width = ui.available_width().min(most);
        #[cfg(test)]
        let label = self.label;
        // A page that scrolls sideways has no end.
        let width = if width.is_finite() { width } else { ROW_MAX_W };
        let described = !self.about.is_empty();
        let line = ui.spacing().interact_size.y;
        // A name and its line under it.
        let height = if described { line.max(2.0 * ui.text_style_height(&egui::TextStyle::Body) + SPACE_XS) } else { line };
        let out = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = size::GAP_M;
            let names = match (described, self.wide) {
                (true, _) => (width * ABOUT_SHARE).floor(),
                (false, true) => LABEL_W,
                (false, false) => label_width(width),
            };
            let icon = self.icon;
            let left = if icon.is_some() { size::ICON + size::GAP_S } else { 0.0 };
            let name = |ui: &mut Ui| {
                if described {
                    ui.vertical(|ui| {
                        // Narrower than `names` where the changed dot takes its room.
                        ui.set_width(ui.available_width().min(names));
                        ui.spacing_mut().item_spacing.y = SPACE_XS;
                        let name = ui.add(egui::Label::new(RichText::new(self.label).color(TEXT)).wrap());
                        if !self.help.is_empty() {
                            name.on_hover_text(self.help);
                        }
                        ui.add(egui::Label::new(RichText::new(self.about).color(TEXT_MUTED)).wrap());
                    });
                    return;
                }
                ui.spacing_mut().item_spacing.x = size::GAP_S;
                if let Some((id, tint)) = icon {
                    let (at, _) = ui.allocate_exact_size(vec2(left - size::GAP_S, height), Sense::hover());
                    glyph(ui.painter(), id, at.center(), if ui.is_enabled() { tint } else { TEXT_MUTED });
                }
                let name = ui.add(egui::Label::new(RichText::new(self.label).color(self.ink)).truncate().sense(Sense::hover()));
                if !self.help.is_empty() {
                    name.on_hover_text(self.help);
                }
                if !self.unit.is_empty() {
                    ui.add(egui::Label::new(RichText::new(self.unit).color(TEXT_MUTED)).truncate());
                }
            };
            ui.allocate_ui_with_layout(vec2(names, height), Layout::left_to_right(Align::Center), |ui| {
                ui.set_min_size(vec2(names, height));
                if !self.changed {
                    return name(ui);
                }
                let mut room = ui.max_rect();
                ui.painter().circle_filled(room.right_center() - vec2(DOT_R, 0.0), DOT_R, TEXT);
                room.max.x -= DOT_ROOM;
                name(&mut ui.new_child(egui::UiBuilder::new().max_rect(room).layout(Layout::left_to_right(Align::Center))));
            });
            let values = (width - names - size::GAP_M).max(ROW_RAIL_MIN);
            // The room that stood after the slider or drop-down last frame (a reset button, a key): it gives way to it.
            let id = ui.next_auto_id().with("kiln_row_rest");
            let rest: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(0.0);
            let column = ui.allocate_ui_with_layout(vec2(values, height), Layout::left_to_right(Align::Center), |ui| {
                ui.set_min_height(height);
                ui.spacing_mut().item_spacing.x = size::GAP_S;
                // A slider, drop-down or text field fills the column.
                let alone = (values.min(VALUE_MAX_W) - rest).max(ROW_RAIL_MIN);
                ui.spacing_mut().slider_width = alone;
                ui.spacing_mut().combo_width = alone;
                ui.spacing_mut().text_edit_width = alone;
                add(ui)
            });
            #[cfg(test)]
            if column.response.rect.width() > values.min(VALUE_MAX_W) + 1.0 {
                eprintln!("OVERFLOW ROW {} width {width} names {names} values {values} rest {rest} column {:?} discard {}", label, column.response.rect.width(), ui.ctx().will_discard());
            }
            let now = (rest + column.response.rect.width() - values.min(VALUE_MAX_W)).min(values - ROW_RAIL_MIN).max(0.0);
            if (now - rest).abs() > 0.5 {
                ui.data_mut(|d| d.insert_temp(id, now));
                // Laid out again before it shows, so a new row never jumps; the repaint is for a pass that has to show.
                crate::ui::pointer::discard_pass(ui.ctx(), "a row learns what stands after its value");
                ui.ctx().request_repaint();
            }
            column.inner
        });
        if described {
            ui.separator();
        }
        out
    }
}

/// How wide the names are in a row of `width`: the value column gets its least width first.
pub fn label_width(width: f32) -> f32 {
    (width * LABEL_SHARE).min(LABEL_W).min((width - ROW_VALUE_W - ROW_RAIL_MIN - size::GAP_M).max(0.0))
}

/// A row in a panel: `label` with its tooltip, then what `add` draws.
pub fn prop_row<R>(ui: &mut Ui, label: &str, help: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    PropRow::new(label).help(help).show(ui, add).inner
}

/// A slider's row: `prop_row` with the slider filling the value column. `strong` draws the name brighter (a setting changed
/// from its default); `help` is the tooltip on the name and the bar.
pub fn slider_row(ui: &mut Ui, label: &str, help: &str, strong: bool, slider: Slider<'_>) -> Response {
    let bar = PropRow::new(label).help(help).strong(strong).show(ui, |ui| ui.add(slider.named(label))).inner;
    if help.is_empty() { bar } else { bar.on_hover_text(help) }
}

/// A row on a page or in a window: `prop_row` with a fixed name column and the rest of the width for the value.
pub fn form_row<R>(ui: &mut Ui, label: &str, help: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    PropRow::new(label).help(help).wide().show(ui, add).inner
}

/// A row of a settings page: the name with a line `about` it at the left, what `add` draws in the right half.
pub fn setting_row<R>(ui: &mut Ui, label: &str, about: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    PropRow::new(label).about(about).show(ui, add).inner
}

/// Only the name of a row, in a column `width` wide, where the caller lays out the rest itself.
pub fn row_label(ui: &mut Ui, text: &str, width: f32) -> Response {
    let height = ui.spacing().interact_size.y;
    ui.allocate_ui_with_layout(vec2(width, height), Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_width(width);
        ui.add(egui::Label::new(RichText::new(text).color(TEXT_SECONDARY)).truncate().sense(Sense::hover()))
    })
    .inner
}

/// A value that is only shown, not edited. Brighter when it `differs` from what is usual.
pub fn shown_value(ui: &mut Ui, text: &str, differs: bool) -> Response {
    let ink = if differs { TEXT } else { TEXT_SECONDARY };
    egui::Frame::NONE
        .fill(HOVER)
        .corner_radius(size::GAP_S)
        .inner_margin(egui::Margin::symmetric(size::GAP_M as i8, SPACE_XS as i8))
        .show(ui, |ui| ui.add(egui::Label::new(RichText::new(text).monospace().color(ink))))
        .response
}

/// What happened to a `VecRow` this frame.
pub struct VecResponse {
    /// All its fields together.
    pub response: Response,
    pub changed: bool,
    /// A drag ended or a field was left: the moment for one undo step.
    pub done: bool,
}

/// Two or three numbers that belong together, joined in one row: position, rotation, scale, size. A thin edge marks
/// x, y and z in the axis colours.
#[must_use]
pub struct VecRow<'a, N> {
    row: PropRow<'a>,
    values: &'a mut [N],
    speed: f64,
    decimals: usize,
    suffix: &'a str,
    range: Option<std::ops::RangeInclusive<N>>,
}

impl<'a, N: egui::emath::Numeric> VecRow<'a, N> {
    /// `values` in the order they are shown: x, y, z.
    pub fn new(label: &'a str, values: &'a mut [N]) -> Self {
        VecRow { row: PropRow::new(label), values, speed: 0.01, decimals: 3, suffix: "", range: None }
    }
    pub fn help(mut self, help: &'a str) -> Self {
        self.row = self.row.help(help);
        self
    }
    /// The unit, once, after the name.
    pub fn unit(mut self, unit: &'a str) -> Self {
        self.row = self.row.unit(unit);
        self
    }
    pub fn ink(mut self, ink: Color32) -> Self {
        self.row = self.row.ink(ink);
        self
    }
    /// A short unit after each number ("°").
    pub fn suffix(mut self, suffix: &'a str) -> Self {
        self.suffix = suffix;
        self
    }
    pub fn speed(mut self, speed: f64) -> Self {
        self.speed = speed;
        self
    }
    pub fn max_decimals(mut self, most: usize) -> Self {
        self.decimals = most;
        self
    }
    pub fn range(mut self, range: std::ops::RangeInclusive<N>) -> Self {
        self.range = Some(range);
        self
    }

    pub fn show(self, ui: &mut Ui) -> VecResponse {
        let VecRow { row, values, speed, decimals, suffix, range } = self;
        let help = row.help;
        let name = row.label;
        row.show(ui, |ui| {
            let count = values.len().max(1) as f32;
            let each = ((ui.available_width() - SPACE_XS * (count - 1.0)) / count).floor().max(0.0);
            let (all, response) = ui.allocate_exact_size(vec2(ui.available_width(), ui.spacing().interact_size.y), Sense::hover());
            let mut out = VecResponse { response, changed: false, done: false };
            for (i, value) in values.iter_mut().enumerate() {
                let at = all.min + vec2(i as f32 * (each + SPACE_XS), 0.0);
                let rect = Rect::from_min_size(at, vec2(each, all.height()));
                let mut cell = ui.new_child(egui::UiBuilder::new().id_salt(i).max_rect(rect).layout(Layout::left_to_right(Align::Center)));
                // A long number is cut at its field's edge, never drawn over the next one.
                cell.set_clip_rect(rect.intersect(ui.clip_rect()));
                cell.spacing_mut().button_padding.x = VEC_PAD;
                let mut field: DragValue = drag_value(value).speed(speed).max_decimals(decimals).suffix(suffix).min_size(rect.size());
                if let Some(range) = &range {
                    field = field.range(range.clone());
                }
                let one = cell.add(field).on_hover_text(match ["X", "Y", "Z"].get(i) {
                    Some(axis) if help.is_empty() => format!("{name} {axis}"),
                    Some(axis) => format!("{name} {axis}. {help}"),
                    None => help.to_string(),
                });
                if let Some(ink) = AXES.get(i) {
                    cell.painter().rect_filled(Rect::from_min_size(rect.min, vec2(size::SELECTED_EDGE, rect.height())), 0.0, *ink);
                }
                out.changed |= one.changed();
                out.done |= one.drag_stopped() || one.lost_focus();
                out.response = out.response.union(one);
            }
            out
        })
        .inner
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/ui/theme/row_tests.rs"]
mod tests;
