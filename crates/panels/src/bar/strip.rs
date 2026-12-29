//! A row at the top or bottom of a module, a panel or a page.
use egui::{Align, Color32, Frame, InnerResponse, Layout, Margin, Ui, vec2};
use kiln_look::colours::{BAR, DOCK};
use kiln_look::see_through;
use kiln_look::sizes::{FOOTER, gap};

/// A strip along the top or bottom of what is left in a `Ui`, as high as what is in it. What is drawn after it has the
/// rest.
///
/// ```ignore
/// Strip::bottom("commit").of_panel().padded().show(ui, |ui| commit_form(ui));
/// Strip::bottom("list").bare().row(ui, |ui| add_and_delete(ui));
/// ```
#[must_use = "call `show` or `row`"]
pub struct Strip<'a> {
    id: &'a str,
    top: bool,
    fill: Color32,
    padded: bool,
}

impl<'a> Strip<'a> {
    /// At the top, in the colour of bars.
    pub fn top(id: &'a str) -> Self {
        Strip { id, top: true, fill: BAR, padded: false }
    }

    /// At the bottom, in the colour of bars.
    pub fn bottom(id: &'a str) -> Self {
        Strip { top: false, ..Self::top(id) }
    }

    /// In the colour of a panel, for one that belongs to it.
    pub fn of_panel(mut self) -> Self {
        self.fill = DOCK;
        self
    }

    /// Nothing drawn behind it, for the buttons under a list or a form.
    pub fn bare(mut self) -> Self {
        self.fill = Color32::TRANSPARENT;
        self
    }

    /// With the margins of a bar, for rows that do not come from this module.
    pub fn padded(mut self) -> Self {
        self.padded = true;
        self
    }

    /// Draws it with `add` in it.
    pub fn show<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        let id = ui.scope_id().with(("kiln_strip", self.id));
        let panel = if self.top { egui::Panel::top(id) } else { egui::Panel::bottom(id) };
        let margin = if self.padded { Margin::symmetric(gap::M as i8, gap::S as i8) } else { Margin::ZERO };
        let fill = if self.fill == Color32::TRANSPARENT { self.fill } else { see_through::fill(ui.ctx(), self.fill) };
        panel.frame(Frame::NONE.fill(fill).inner_margin(margin)).resizable(false).show_separator_line(false).show(ui, add)
    }

    /// Draws it as one row of buttons.
    pub fn row<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        self.show(ui, |ui| {
            let room = vec2(ui.available_width(), FOOTER);
            ui.allocate_ui_with_layout(room, Layout::left_to_right(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = gap::S;
                add(ui)
            })
            .inner
        })
    }
}
