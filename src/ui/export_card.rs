//! The one Export (docs/architecture.md, "Shared pieces"): the main button at the right end of Kiln's top bar and the
//! card under it (quiet where another action is the screen's main one). Every module draws it from `Tab::bar_end`, so it is always in the same place and reads the same way:
//! what is exported, the format, the size, where it goes, one main button.
//!
//! - `ExportCard::new(module, tip).show(ui, |ui, end| ..)` draws both and answers true when the main button is pressed.
//! - With nothing to export (`nothing_when`) the card says so first, and how to go on, instead of showing settings.
//! - Fill it, in this order: `name_row`, `formats`, the module's own rows (`kit::prop_row`), then what `end` says.
//! - `open` is for a key, a command or another screen that leads here.
use crate::theme::{self, kit, size};
use eframe::egui::{self, Align, Id, Layout, Margin, Response, RichText, Ui};

/// Wide enough for a name, a list and a number beside each other.
const WIDTH: f32 = 340.0;
/// Where a file goes when the module does not say.
const ASKED_NEXT: &str = "You choose the place next";

/// The card that is open: one at a time.
#[derive(Clone)]
struct Open {
    module: String,
    /// The window its button is in: each counts its own passes.
    window: egui::ViewportId,
    /// The pass its button was last drawn in: the card closes with it (another module, another window).
    seen: u64,
}

fn key() -> Id {
    Id::unique("export_card_open")
}

/// Opens the card of `module` as soon as its button is drawn.
pub fn open(ctx: &egui::Context, module: &str) {
    keep(ctx, module);
    ctx.request_repaint();
}

fn keep(ctx: &egui::Context, module: &str) {
    // Read before data_mut: the context is locked inside it.
    let now = Open { module: module.to_string(), window: ctx.viewport_id(), seen: ctx.cumulative_pass_nr() };
    ctx.data_mut(|d| d.insert_temp(key(), now));
}

pub fn is_open(ctx: &egui::Context, module: &str) -> bool {
    let (window, now) = (ctx.viewport_id(), ctx.cumulative_pass_nr());
    ctx.data(|d| d.get_temp::<Open>(key())).is_some_and(|o| o.module == module && o.window == window && o.seen + 1 >= now)
}

/// Closes the card of `module`, when it is the open one.
pub fn close(ctx: &egui::Context, module: &str) {
    if is_open(ctx, module) {
        ctx.data_mut(|d| d.remove::<Open>(key()));
    }
}

/// How the card ends: where the export goes and the main button.
#[derive(Default)]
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
    /// Greys the main button while `off`, and says why.
    pub fn off_when(&mut self, off: bool, why: impl Into<String>) {
        if off && self.off.is_none() {
            self.off = Some(why.into());
        }
    }
    /// Where the export goes, when it is not simply asked for next.
    pub fn place(&mut self, place: impl Into<String>) {
        self.place = place.into();
    }
    /// Keeps the card open after the main button, to show how far the export is.
    pub fn stays(&mut self) {
        self.stays = true;
    }
}

#[must_use = "call `show`"]
pub struct ExportCard<'a> {
    module: &'a str,
    tip: &'a str,
    nothing: Option<&'a str>,
    room: f32,
    quiet: bool,
}

impl<'a> ExportCard<'a> {
    /// `module` is the tab's id, `tip` the tooltip of the button.
    pub fn new(module: &'a str, tip: &'a str) -> Self {
        ExportCard { module, tip, nothing: None, room: 0.0, quiet: false }
    }

    /// While there is `nothing` to export the card only says so, and `how` to get something.
    pub fn nothing_when(mut self, nothing: bool, how: &'a str) -> Self {
        self.nothing = nothing.then_some(how);
        self
    }

    /// How many rows another format has more than the one shown: their height is kept free, as an open card never changes size.
    pub fn keep_rows(mut self, rows: usize) -> Self {
        self.room = rows as f32 * (size::CONTROL + size::GAP_S);
        self
    }

    /// For a module whose accepted picture fills another main action (Board: New card): the button is not filled, so
    /// the screen still has one filled button. The card's own main button is.
    pub fn quiet(mut self) -> Self {
        self.quiet = true;
        self
    }

    /// Draws the button, and the card while it is open. True when the main button was pressed.
    pub fn show(self, ui: &mut Ui, add: impl FnOnce(&mut Ui, &mut End)) -> bool {
        // With nothing to export the filled button of the screen is the one that makes something.
        let button = match self.nothing.is_some() || self.quiet {
            true => theme::icon_text_button(ui, "export", "Export", false, self.tip),
            false => theme::primary_button(ui, "export", "Export", self.tip),
        };
        let ctx = ui.ctx().clone();
        let was_open = is_open(&ctx, self.module);
        if was_open == button.clicked() {
            close(&ctx, self.module);
            return false;
        }
        let mut end = End::default();
        let mut pressed = false;
        // A card that only says there is nothing is another, smaller card: it is measured on its own.
        let id = format!("export_{}{}", self.module, if self.nothing.is_some() { "_nothing" } else { "" });
        let room = if self.nothing.is_some() { 0.0 } else { self.room };
        let width = theme::fit_width(&ctx, WIDTH);
        let inset = Margin::same(size::INSET as i8);
        let (stays, _) = super::dock::drop_panel(&ctx, &id, button.rect, width, inset, room, |ui| {
            theme::section(ui, "Export");
            match self.nothing {
                Some(how) => theme::empty_note(ui, "export", "Nothing to export yet", how),
                None => {
                    add(ui, &mut end);
                    pressed = end.show(ui);
                }
            }
        });
        if !stays || (pressed && !end.stays) {
            close(&ctx, self.module);
        } else {
            keep(&ctx, self.module);
        }
        pressed
    }
}

impl End {
    fn show(&self, ui: &mut Ui) -> bool {
        let place = if self.place.is_empty() { ASKED_NEXT } else { &self.place };
        kit::prop_row(ui, "Where", "", |ui| ui.add(egui::Label::new(RichText::new(place).color(theme::TEXT_MUTED)).wrap()));
        ui.add_space(size::GAP_M);
        super::window::footer_block(ui, |ui| {
            let label = if self.label.is_empty() { "Export…" } else { &self.label };
            let row = egui::vec2(ui.available_width(), size::CONTROL);
            ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
                let main = theme::primary_button_if(ui, self.off.is_none(), "export", label);
                main.on_disabled_hover_text(self.off.as_deref().unwrap_or_default()).clicked()
            })
            .inner
        })
    }
}

/// The width of the Export button, which the top bar keeps free in a module without one.
pub fn button_width(ui: &Ui) -> f32 {
    theme::button_width(ui, "Export")
}

/// The Export button of a module whose export is a page of its own (Forge: a game has a budget, profiles and builds, too
/// much for a card). While that page is `open` its own main button is the filled one. True when it was pressed.
pub fn page_button(ui: &mut Ui, open: bool, tip: &str) -> bool {
    let button = match open {
        true => theme::icon_text_button(ui, "export", "Export", true, tip),
        false => theme::primary_button(ui, "export", "Export", tip),
    };
    button.clicked()
}

/// What the export is called: the name of the file or folder, without its ending.
pub fn name_row(ui: &mut Ui, name: &mut String, hint: &str) -> Response {
    kit::prop_row(ui, "Name", "", |ui| ui.add(kit::TextEdit::singleline(name).hint_text(hint).desired_width(f32::INFINITY)))
}

/// One format of a module's list.
pub struct Format<'a, T> {
    pub value: T,
    /// The heading it stands under in a long list, or "".
    pub group: &'a str,
    pub name: &'a str,
    /// One line on what it is good for, shown under the list.
    pub about: &'a str,
    /// Why it cannot be picked now.
    pub off: Option<&'a str>,
}

impl<'a, T> Format<'a, T> {
    pub fn new(value: T, name: &'a str, about: &'a str) -> Self {
        Format { value, group: "", name, about, off: None }
    }
    pub fn group(mut self, group: &'a str) -> Self {
        self.group = group;
        self
    }
    pub fn off_when(mut self, off: bool, why: &'a str) -> Self {
        self.off = off.then_some(why);
        self
    }
}

/// The place in `list` of the format in use: the picked one, or the first that can be exported when it cannot be. Pure.
fn in_use<T: PartialEq>(picked: &T, list: &[Format<T>]) -> usize {
    let free = |f: &Format<T>| f.off.is_none();
    list.iter().position(|f| f.value == *picked && free(f)).or_else(|| list.iter().position(free)).unwrap_or(0)
}

/// The Format row and what the format is good for. The answer is the format in use, which is another than `picked` while
/// that one has nothing to export: the user's own choice is kept for when it has. `list` is never empty.
pub fn formats<T: PartialEq + Copy>(ui: &mut Ui, picked: &mut T, list: &[Format<T>]) -> T {
    let mut now = in_use(picked, list);
    kit::prop_row(ui, "Format", "", |ui| {
        if list.len() == 1 {
            kit::shown_value(ui, list[0].name, false);
            return;
        }
        let width = ui.available_width();
        kit::ComboBox::from_id_salt("export_format").width(width).selected_text(list[now].name).show_ui(ui, |ui| {
            let mut group = "";
            for (i, f) in list.iter().enumerate() {
                if f.group != group {
                    group = f.group;
                    theme::section(ui, group);
                }
                let why = f.off.unwrap_or_default();
                let row = theme::enabled_group(ui, f.off.is_none(), why, |ui| kit::selectable_label(ui, i == now, f.name)).inner;
                if row.on_hover_text(f.about).clicked() {
                    *picked = f.value;
                    now = i;
                }
            }
        });
    });
    // As tall as the longest of them: the rows below stay in place, and the last one in the card, whatever is picked.
    let small = |f: &Format<T>| egui::WidgetText::from(RichText::new(f.about).small().color(theme::TEXT_MUTED));
    let wrapped = |ui: &Ui, f| small(f).into_galley(ui, Some(egui::TextWrapMode::Wrap), ui.available_width(), egui::TextStyle::Small);
    let tall = list.iter().map(|f| wrapped(ui, f).size().y).fold(0.0, f32::max);
    ui.scope(|ui| {
        ui.set_min_height(tall);
        ui.add(egui::Label::new(small(&list[now])).wrap());
    });
    list[now].value
}

/// The same look for a hidden module's list of export buttons, under the button in its own bar. Each moves to
/// `ExportCard` with its own task (UI plan, phase 8); nothing new uses this.
pub fn buttons_under(button: &Response, add: impl FnOnce(&mut Ui)) {
    super::menu::of(button).stays_open().show(|ui| {
        ui.set_width(WIDTH);
        theme::section(ui, "Export");
        add(ui);
    });
}

#[cfg(test)]
#[path = "../../tests/unit/ui/export_card.rs"]
mod tests;
