//! The one Export button and the card under it. Every module draws it at the right end of the top bar, so it is always in the
//! same place and reads the same way: what is exported, the format, the size, where it goes, one main button.
//!
//! - [`ExportCard::show`] draws both, and says when the main button was pressed.
//! - Fill the card in this order: [`name`], [`formats`], the module's own rows ([`Property`]), then what [`End`] says.
//! - With [nothing to export](ExportCard::nothing_when) it says so, and how to go on.
//! - [`open`] is for a key or another screen that leads here.
use egui::{Align, Context, Id, Label, Layout, Popup, Response, RichText, TextStyle, TextWrapMode, Ui, WidgetText, vec2};
use kiln_controls::menu::{self, Item};
use kiln_controls::{Button, DropDown, Field, Property, message, property, section};
use kiln_look::Icon;
use kiln_look::colours::TEXT_MUTED;
use kiln_look::sizes::gap;

/// Wide enough for a name, a list and a number beside each other. Rows in a menu do not grow wider.
const WIDTH: f32 = 320.0;

/// The id of the card of a module.
fn id(module: &str) -> Id {
    Id::unique(("kiln_export_card", module))
}

/// Opens the card of a module, when its button is on the screen.
pub fn open(ctx: &Context, module: &str) {
    Popup::open_id(ctx, id(module));
    ctx.request_repaint();
}

/// Whether the card of a module is open.
pub fn is_open(ctx: &Context, module: &str) -> bool {
    Popup::is_id_open(ctx, id(module))
}

/// Closes the card of a module, such as when an export that it showed is done.
pub fn close(ctx: &Context, module: &str) {
    Popup::close_id(ctx, id(module));
}

/// How the card ends: where the export goes, and the main button.
#[derive(Debug, Default)]
pub struct End {
    label: String,
    off: Option<String>,
    place: String,
    stays: bool,
}

impl End {
    /// What the main button says: "Export" and the format, with … when a place is asked for.
    pub fn main(&mut self, label: impl Into<String>) {
        self.label = label.into();
    }

    /// Greys the main button while `off`, and says why. The first reason counts.
    pub fn off_when(&mut self, off: bool, why: impl Into<String>) {
        if off && self.off.is_none() {
            self.off = Some(why.into());
        }
    }

    /// Where the export goes, when that is not asked next.
    pub fn place(&mut self, place: impl Into<String>) {
        self.place = place.into();
    }

    /// Keeps the card open after the main button, to show how far the export is.
    pub fn stays(&mut self) {
        self.stays = true;
    }

    /// Draws it, and tells whether the main button was pressed.
    fn show(self, ui: &mut Ui) -> bool {
        let place = if self.place.is_empty() { "You choose the place next" } else { &self.place };
        Property::new("Where").show(ui, |ui| ui.add(Label::new(RichText::new(place).color(TEXT_MUTED)).wrap()));
        ui.add_space(gap::M);
        let label = if self.label.is_empty() { "Export…" } else { &self.label };
        let main = Button::main(label).with_icon(Icon::Export).on_if(self.off.is_none()).why_off(self.off.unwrap_or_default());
        let row = vec2(ui.available_width(), ui.spacing().interact_size.y);
        let pressed = ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| main.show(ui).clicked()).inner;
        if pressed && !self.stays {
            ui.close();
        }
        pressed
    }
}

/// The button and its card.
#[must_use = "call `show`"]
pub struct ExportCard<'a> {
    module: &'a str,
    tip: &'a str,
    nothing: Option<&'a str>,
    more: f32,
    quiet: bool,
}

impl<'a> ExportCard<'a> {
    /// That of a module. `tip` says what the button exports.
    pub fn new(module: &'a str, tip: &'a str) -> Self {
        ExportCard { module, tip, nothing: None, more: 0.0, quiet: false }
    }

    /// While there is `nothing` to export, the card only says so, and `how` to get something.
    pub fn nothing_when(mut self, nothing: bool, how: &'a str) -> Self {
        self.nothing = nothing.then_some(how);
        self
    }

    /// How many rows more than now another format has. Their room is kept free, so that an open card never changes size.
    pub fn keep_rows(mut self, rows: usize) -> Self {
        self.more = rows as f32;
        self
    }

    /// For a module where another button is the filled one of the screen.
    pub fn quiet(mut self) -> Self {
        self.quiet = true;
        self
    }

    /// Draws the button, and the card while it is open. True when the main button was pressed.
    pub fn show(self, ui: &mut Ui, add: impl FnOnce(&mut Ui, &mut End)) -> bool {
        // With nothing to export, the filled button of the screen is the one that makes something.
        let button = button(ui, self.quiet || self.nothing.is_some(), false, self.tip);
        let card = menu::under(&button).id(id(self.module)).stays_open();
        let pressed = card.show(|ui| {
            ui.set_width(WIDTH.min(ui.ctx().content_rect().width() - 2.0 * gap::XL));
            section::heading(ui, "Export");
            if let Some(how) = self.nothing {
                message::empty_note(ui, Icon::Export, "Nothing to export yet", how);
                return false;
            }
            let mut end = End::default();
            add(ui, &mut end);
            ui.add_space(self.more * (ui.spacing().interact_size.y + ui.spacing().item_spacing.y));
            end.show(ui)
        });
        pressed == Some(true)
    }
}

/// The Export button of a module whose export is a page of its own, too much for a card. While that page is `open`, its own
/// main button is the filled one.
pub fn page_button(ui: &mut Ui, open: bool, tip: &str) -> Response {
    button(ui, open, open, tip)
}

/// The button, which looks the same in every module.
fn button(ui: &mut Ui, quiet: bool, chosen: bool, tip: &str) -> Response {
    let button = if quiet { Button::new("Export").chosen(chosen) } else { Button::main("Export") };
    button.with_icon(Icon::Export).tip(tip).show(ui)
}

/// The row with the name of the file or folder, without its ending.
pub fn name(ui: &mut Ui, name: &mut String, hint: &str) -> Response {
    Property::new("Name").show(ui, |ui| Field::line(name, "Name").hint(hint).width(f32::INFINITY).show(ui))
}

/// One format that a module can export.
#[derive(Clone, Copy, Debug)]
pub struct Format<'a, T> {
    pub value: T,
    pub name: &'a str,
    /// One line on what it is good for, shown under the list.
    pub about: &'a str,
    /// The heading it stands under in a long list, or "".
    pub group: &'a str,
    /// Why it cannot be picked now.
    pub off: Option<&'a str>,
}

impl<'a, T> Format<'a, T> {
    /// One that can always be picked.
    pub fn new(value: T, name: &'a str, about: &'a str) -> Self {
        Format { value, name, about, group: "", off: None }
    }

    /// Puts it under a heading.
    pub fn group(mut self, group: &'a str) -> Self {
        self.group = group;
        self
    }

    /// Cannot be picked while `off`, and says why.
    pub fn off_when(mut self, off: bool, why: &'a str) -> Self {
        self.off = off.then_some(why);
        self
    }
}

/// The row with the format, and what it is good for. Gives the format in use: while the `picked` one cannot be exported it
/// is the first that can, and the user's own choice is kept for later. `list` is never empty.
pub fn formats<T: PartialEq + Copy>(ui: &mut Ui, picked: &mut T, list: &[Format<T>]) -> T {
    let mut now = in_use(picked, list);
    Property::new("Format").show(ui, |ui| {
        if list.len() == 1 {
            property::shown_value(ui, list[0].name, false);
            return;
        }
        let width = ui.available_width();
        DropDown::new("Format", list[now].name).width(width).show(ui, |ui| {
            let mut group = "";
            for (i, format) in list.iter().enumerate() {
                if format.group != group {
                    group = format.group;
                    section::heading(ui, group);
                }
                let row = Item::round(i == now, format.name).tip(format.about);
                let row = row.on_if(format.off.is_none()).why_off(format.off.unwrap_or_default());
                if row.show(ui).clicked() {
                    (*picked, now) = (format.value, i);
                }
            }
        });
    });
    // As tall as the longest of them, so that the rows below stay in place whatever is picked.
    let words = |format: &Format<T>| WidgetText::from(RichText::new(format.about).small().color(TEXT_MUTED));
    let height = |format| words(format).into_galley(ui, Some(TextWrapMode::Wrap), ui.available_width(), TextStyle::Small).size().y;
    let tallest = list.iter().map(height).fold(0.0, f32::max);
    ui.scope(|ui| {
        ui.set_min_height(tallest);
        ui.add(Label::new(words(&list[now])).wrap());
    });
    list[now].value
}

/// The place in the list of the picked format, or of the first that can be exported when that one cannot.
fn in_use<T: PartialEq>(picked: &T, list: &[Format<T>]) -> usize {
    let own = list.iter().position(|format| format.value == *picked && format.off.is_none());
    own.or_else(|| list.iter().position(|format| format.off.is_none())).unwrap_or(0)
}
