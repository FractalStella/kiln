//! The bar of the tool in use, always in the same order: which tool it is, its values, its switches, then Cancel and Apply
//! while there is something to apply, and at the end what belongs to the view.
use super::line::{Slots, wrapping};
use super::strip::Strip;
use egui::{Color32, Key, Painter, Pos2, Rect, RichText, Sense, Ui, vec2};
use kiln_controls::{Button, keyboard, tabs};
use kiln_look::Icon;
use kiln_look::colours::TEXT;
use kiln_look::sizes::{BAR, CONTROL, ICON, gap};

/// What to do with a change that waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pending {
    Apply,
    Cancel,
}

type Draw<'a> = Option<Box<dyn FnOnce(&mut Ui) + 'a>>;
type Picture<'a> = Box<dyn FnOnce(&Painter, Pos2, Color32) + 'a>;

/// ```ignore
/// let asked = Tool::new(Icon::Crop, "Crop", CROP).values(|ui| sizes(ui)).pending(changed).show(ui, "paint");
/// ```
#[must_use = "call `show`"]
pub struct Tool<'a> {
    name: &'a str,
    colour: Color32,
    picture: Picture<'a>,
    values: Draw<'a>,
    switches: Draw<'a>,
    view: Draw<'a>,
    pending: bool,
}

impl<'a> Tool<'a> {
    /// The bar of a tool with this icon and name.
    pub fn new(icon: Icon, name: &'a str, colour: Color32) -> Self {
        Self::drawn(name, colour, move |p, at, ink| icon.draw(p, at, ink))
    }

    /// One whose module draws the icon itself, around a point in a colour.
    pub fn drawn(name: &'a str, colour: Color32, picture: impl FnOnce(&Painter, Pos2, Color32) + 'a) -> Self {
        Tool { name, colour, picture: Box::new(picture), values: None, switches: None, view: None, pending: false }
    }

    /// Its main values.
    pub fn values(mut self, add: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.values = Some(Box::new(add));
        self
    }

    /// What is on or off in it.
    pub fn switches(mut self, add: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.switches = Some(Box::new(add));
        self
    }

    /// What stands at the end whatever the tool (the zoom), laid out from the end.
    pub fn view(mut self, add: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.view = Some(Box::new(add));
        self
    }

    /// Whether a change waits: then Cancel and Apply are there, and Esc and Enter do the same.
    pub fn pending(mut self, pending: bool) -> Self {
        self.pending = pending;
        self
    }

    /// Draws it at the top of what is left in `ui`. `id` is the same for every tool of the module: the bar stays as high as
    /// the highest of them, so the work does not jump when another tool is taken.
    pub fn show(self, ui: &mut Ui, id: &str) -> Option<Pending> {
        let mut clicked = None;
        let pending = self.pending;
        let left = |ui: &mut Ui| {
            let room = ui.allocate_exact_size(vec2(ICON, CONTROL), Sense::hover()).0;
            (self.picture)(ui.painter(), room.center(), self.colour);
            ui.label(RichText::new(self.name).font(tabs::font(true)).color(TEXT));
            for add in [self.values, self.switches].into_iter().flatten() {
                ui.add_space(gap::M);
                add(ui);
            }
        };
        let right = |ui: &mut Ui| {
            if let Some(view) = self.view {
                view(ui);
            }
            if pending {
                if Button::quiet("Apply").with_icon(Icon::Apply).keys("Enter").show(ui).clicked() {
                    clicked = Some(Pending::Apply);
                }
                if Button::quiet("Cancel").with_icon(Icon::Close).keys("Esc").show(ui).clicked() {
                    clicked = Some(Pending::Cancel);
                }
            }
        };
        Strip::top(id).show(ui, |ui| {
            let top = ui.cursor().min;
            wrapping(ui, id, BAR, Slots::new().left(left).right(right));
            keep_height(ui, Rect::from_min_max(top, ui.min_rect().max));
        });
        if !pending || clicked.is_some() {
            return clicked;
        }
        if keyboard::pressed(ui.ctx(), Key::Escape) {
            return Some(Pending::Cancel);
        }
        keyboard::pressed(ui.ctx(), Key::Enter).then_some(Pending::Apply)
    }
}

/// Keeps the bar as high as it once was at this width.
fn keep_height(ui: &mut Ui, bar: Rect) {
    let key = ui.scope_id().with("kiln_tool_bar_height");
    let (width, before): (f32, f32) = ui.data(|data| data.get_temp(key)).unwrap_or_default();
    let highest = if width == bar.width() { before.max(bar.height()) } else { bar.height() };
    ui.data_mut(|data| data.insert_temp(key, (bar.width(), highest)));
    if highest > bar.height() {
        ui.advance_cursor_after_rect(Rect::from_min_size(bar.min, vec2(bar.width(), highest)));
    }
}
