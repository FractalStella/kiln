//! The property row: the name at the left, the value in its column at the right, everything on one middle line. Every
//! panel of settings is made of these, so the columns line up from row to row and from module to module.
use crate::menu::MENU_WIDEST;
use crate::slider::BAR_LEAST;
use crate::steady;
use egui::containers::menu::is_in_menu;
use egui::{Align, Color32, Frame, InnerResponse, Label, Layout, Margin, Response, RichText, Sense, TextStyle, Ui, UiBuilder, vec2};
use kiln_look::Icon;
use kiln_look::colours::{HOVER, TEXT, TEXT_MUTED, TEXT_SECONDARY};
use kiln_look::sizes::{ICON, gap};

/// The widest the names get.
pub const NAMES_WIDEST: f32 = 150.0;
/// The least room for a value, wide enough for "2000.0 px".
const VALUE_LEAST: f32 = 76.0;
/// The widest a row grows: on a wide page the value stays near its name.
const WIDEST: f32 = 480.0;
/// The widest a slider or field that fills its column grows, also on a page.
const VALUE_WIDEST: f32 = WIDEST - NAMES_WIDEST;
/// The part of a settings page's width the names take.
const ABOUT_SHARE: f32 = 0.5;
/// The part of a panel's width the names take, up to NAMES_WIDEST.
const NAMES_SHARE: f32 = 0.36;
/// The dot at the end of a changed setting's name, and the room it takes from the name.
const DOT: f32 = 2.0;
const DOT_ROOM: f32 = 8.0;

/// ```ignore
/// Property::new("Width").tip("In pixels").show(ui, |ui| Number::new(&mut width, "Width").show(ui));
/// ```
#[must_use = "call `show`"]
pub struct Property<'a> {
    label: &'a str,
    tip: &'a str,
    about: &'a str,
    unit: &'a str,
    icon: Option<(Icon, Color32)>,
    ink: Color32,
    wide: bool,
    page: bool,
    changed: bool,
}

impl<'a> Property<'a> {
    pub fn new(label: &'a str) -> Self {
        Property { label, tip: "", about: "", unit: "", icon: None, ink: TEXT_SECONDARY, wide: false, page: false, changed: false }
    }
    /// What the setting does, for the tooltip on the name.
    pub fn tip(mut self, tip: &'a str) -> Self {
        self.tip = tip;
        self
    }
    /// For a row of a settings page: a line about the setting stands under its name, the names take half the width, the
    /// control the other half, and a line closes the row. Both texts wrap; no icon or unit.
    pub fn about(mut self, about: &'a str) -> Self {
        self.about = about;
        self.page_row()
    }
    /// A row like those with [`Property::about`], for one whose name says it all.
    pub fn page_row(mut self) -> Self {
        self.page = true;
        self.wide = true;
        self
    }
    /// The unit after the name, for a row of several numbers ("Position m").
    pub fn unit(mut self, unit: &'a str) -> Self {
        self.unit = unit;
        self
    }
    /// An icon before the name, in the colour of its group.
    pub fn icon(mut self, icon: Icon, colour: Color32) -> Self {
        self.icon = Some((icon, colour));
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
    /// For a page instead of a panel: a name column of NAMES_WIDEST and all the room that is left for the value.
    pub fn wide(mut self) -> Self {
        self.wide = true;
        self
    }

    /// Its name and its tooltip.
    pub(crate) fn said(&self) -> (&'a str, &'a str) {
        (self.label, self.tip)
    }

    /// Draws the row; `add` lays out the value from the left of its column.
    pub fn show<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
        self.show_row(ui, add).inner
    }

    /// [`Property::show`], with the row itself too.
    pub fn show_row<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        let most = if is_in_menu(ui) {
            MENU_WIDEST
        } else if self.wide {
            f32::INFINITY
        } else {
            WIDEST
        };
        let width = ui.available_width().min(most);
        // A page that scrolls sideways has no end.
        let width = if width.is_finite() { width } else { WIDEST };
        let described = self.page;
        let line = ui.spacing().interact_size.y;
        // A name and its line under it.
        let height = if !self.about.is_empty() { line.max(2.0 * ui.text_style_height(&TextStyle::Body) + gap::XS) } else { line };
        let out = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap::M;
            let names = match (described, self.wide) {
                (true, _) => (width * ABOUT_SHARE).floor(),
                (false, true) => NAMES_WIDEST,
                (false, false) => names_width(width),
            };
            let icon = self.icon;
            let left = if icon.is_some() { ICON + gap::S } else { 0.0 };
            let name = |ui: &mut Ui| {
                if !self.about.is_empty() {
                    ui.vertical(|ui| {
                        // Narrower than `names` where the changed dot takes its room.
                        ui.set_width(ui.available_width().min(names));
                        ui.spacing_mut().item_spacing.y = gap::XS;
                        let name = ui.add(Label::new(RichText::new(self.label).color(TEXT)).wrap());
                        if !self.tip.is_empty() {
                            name.on_hover_text(self.tip);
                        }
                        ui.add(Label::new(RichText::new(self.about).color(TEXT_MUTED)).wrap());
                    });
                    return;
                }
                ui.spacing_mut().item_spacing.x = gap::S;
                if let Some((icon, tint)) = icon {
                    let (at, _) = ui.allocate_exact_size(vec2(left - gap::S, height), Sense::hover());
                    icon.draw(ui.painter(), at.center(), if ui.is_enabled() { tint } else { TEXT_MUTED });
                }
                let name = ui.add(
                    Label::new(RichText::new(self.label).color(if described { TEXT } else { self.ink })).truncate().sense(Sense::hover()),
                );
                if !self.tip.is_empty() {
                    name.on_hover_text(self.tip);
                }
                if !self.unit.is_empty() {
                    ui.add(Label::new(RichText::new(self.unit).color(TEXT_MUTED)).truncate());
                }
            };
            ui.allocate_ui_with_layout(vec2(names, height), Layout::left_to_right(Align::Center), |ui| {
                ui.set_min_size(vec2(names, height));
                if !self.changed {
                    return name(ui);
                }
                let mut room = ui.max_rect();
                ui.painter().circle_filled(room.right_center() - vec2(DOT, 0.0), DOT, TEXT);
                room.max.x -= DOT_ROOM;
                name(&mut ui.new_child(UiBuilder::new().max_rect(room).layout(Layout::left_to_right(Align::Center))));
            });
            let values = (width - names - gap::M).max(BAR_LEAST);
            // The room that stood after the slider or drop-down last frame (a reset button, a key): it gives way to it.
            let id = ui.next_auto_id().with("after_the_value");
            let rest: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(0.0);
            let column = ui.allocate_ui_with_layout(vec2(values, height), Layout::left_to_right(Align::Center), |ui| {
                ui.set_min_height(height);
                ui.spacing_mut().item_spacing.x = gap::S;
                // A slider, drop-down or text field fills the column.
                let alone = (values.min(VALUE_WIDEST) - rest).max(BAR_LEAST);
                ui.spacing_mut().slider_width = alone;
                ui.spacing_mut().combo_width = alone;
                ui.spacing_mut().text_edit_width = alone;
                add(ui)
            });
            let now = (rest + column.response.rect.width() - values.min(VALUE_WIDEST)).min(values - BAR_LEAST).max(0.0);
            // One that takes the whole column leaves nothing to learn: more room for the rest would not make it narrower.
            let fills = rest == 0.0 && (column.response.rect.width() - values).abs() < 0.5;
            if !fills && (now - rest).abs() > 0.5 {
                ui.data_mut(|d| d.insert_temp(id, now));
                // Laid out again before it shows, so a new row never jumps; the repaint is for a pass that has to show.
                steady::draw_again(ui.ctx(), "a row learns what stands after its value");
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
pub fn names_width(width: f32) -> f32 {
    (width * NAMES_SHARE).min(NAMES_WIDEST).min((width - VALUE_LEAST - BAR_LEAST - gap::M).max(0.0))
}

/// Only the name of a row, in a column `width` wide, where the caller lays out the rest itself.
pub fn name(ui: &mut Ui, text: &str, width: f32) -> Response {
    let height = ui.spacing().interact_size.y;
    ui.allocate_ui_with_layout(vec2(width, height), Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_width(width);
        ui.add(Label::new(RichText::new(text).color(TEXT_SECONDARY)).truncate().sense(Sense::hover()))
    })
    .inner
}

/// A value that is only shown, not edited. Brighter when it `differs` from what is usual.
pub fn shown_value(ui: &mut Ui, text: &str, differs: bool) -> Response {
    let ink = if differs { TEXT } else { TEXT_SECONDARY };
    Frame::NONE
        .fill(HOVER)
        .corner_radius(gap::S)
        .inner_margin(Margin::symmetric(gap::M as i8, gap::XS as i8))
        .show(ui, |ui| ui.add(Label::new(RichText::new(text).monospace().color(ink))))
        .response
}
