//! Colours to look at and to click: one swatch, or rows of them.
use super::opaque;
use crate::by_hand;
use egui::{Color32, Painter, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2};
use kiln_base::colour::rgb_hex;
use kiln_look::colours::*;
use kiln_look::sizes::{BORDER, SELECTED_EDGE as EDGE, gap};
use kiln_look::{see_through, states};

/// One square of the checkerboard that shows see-through.
const CHECK: f32 = 5.0;
/// The corner of a swatch.
pub const SWATCH_ROUND: f32 = 3.0;

/// A checkerboard of squares `side` wide, behind what can be see-through.
pub fn checker(p: &Painter, area: Rect, side: f32, a: Color32, b: Color32) {
    let side = side.max(2.0);
    let (columns, rows) = ((area.width() / side).ceil() as i32, (area.height() / side).ceil() as i32);
    for row in 0..rows {
        for column in 0..columns {
            let square = Rect::from_min_size(area.min + side * egui::vec2(column as f32, row as f32), Vec2::splat(side));
            p.rect_filled(square.intersect(area), 0.0, if (row + column) % 2 == 0 { a } else { b });
        }
    }
}

/// Draws a colour: over a checkerboard when it is see-through, crossed out when it is none.
pub fn swatch(p: &Painter, rect: Rect, colour: Option<[u8; 4]>) {
    // A colour is never mixed with the picture behind the panels; only the swatch is backed, not the panel.
    if see_through::is_on(p.ctx()) {
        p.rect_filled(rect, SWATCH_ROUND, DOCK);
    }
    let Some([r, g, b, a]) = colour else {
        let line = Stroke::new(BORDER, TEXT_MUTED);
        p.rect_stroke(rect, SWATCH_ROUND, line, StrokeKind::Inside);
        p.line_segment([rect.left_bottom(), rect.right_top()], line);
        return;
    };
    if a < 255 {
        checker(p, rect, CHECK, TEXT_MUTED, CONTROL);
    }
    if a == 0 {
        return;
    }
    p.rect_filled(rect, SWATCH_ROUND, Color32::from_rgba_unmultiplied(r, g, b, a));
    // A thin light edge on dark colours and a dark one on light colours, so the swatch shows on the dark dock.
    let dark = kiln_base::colour::luma([r, g, b].map(|v| f32::from(v) / 255.0)) < 0.5;
    let edge = if dark { faded(TEXT, 140) } else { faded(SHADOW, 110) };
    p.rect_stroke(rect, SWATCH_ROUND, Stroke::new(BORDER, edge), StrokeKind::Inside);
}

/// A swatch to click, with the light outline of a chosen tile when it is the current one.
pub(super) fn swatch_button(ui: &mut Ui, side: f32, colour: Option<[u8; 4]>, picked: bool) -> Response {
    let name = colour.map_or("No colour".to_owned(), |[r, g, b, _]| rgb_hex([r, g, b]));
    let resp = by_hand::area_chosen(ui, Vec2::splat(side), Sense::click(), &name, picked);
    let rect = resp.rect;
    swatch(ui.painter(), rect, colour);
    if picked || resp.hovered() {
        let edge = Stroke::new(if picked { EDGE } else { BORDER }, TEXT);
        ui.painter().rect_stroke(rect, SWATCH_ROUND, edge, StrokeKind::Inside);
    }
    states::focus_ring(ui, &resp);
    resp
}

/// What was done to one of `Swatches`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Press {
    /// A click.
    Pick([u8; 3]),
    /// The right button, for a second colour.
    Second([u8; 3]),
    /// Shift and a click.
    Remove(usize),
}

/// Rows of swatches, as many in a row as fit.
#[must_use = "call `show`"]
pub struct Swatches<'a> {
    list: &'a [[u8; 3]],
    side: f32,
    picked: Option<[u8; 3]>,
    second: bool,
    removable: bool,
    tip: &'a str,
}

impl<'a> Swatches<'a> {
    /// `side` is how large each is.
    pub fn new(list: &'a [[u8; 3]], side: f32) -> Self {
        Self { list, side, picked: None, second: false, removable: false, tip: "" }
    }
    /// Marks the current colour.
    pub fn picked(mut self, colour: Option<[u8; 3]>) -> Self {
        self.picked = colour;
        self
    }
    /// A right click picks the second colour.
    pub fn second(mut self) -> Self {
        self.second = true;
        self
    }
    /// Shift and a click take one out.
    pub fn removable(mut self) -> Self {
        self.removable = true;
        self
    }
    /// What a click does, when it does not pick the colour.
    pub fn tip(mut self, tip: &'a str) -> Self {
        self.tip = tip;
        self
    }
    /// Draws them. Gives what was done.
    pub fn show(self, ui: &mut Ui) -> Option<Press> {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(gap::XS);
            self.each(ui)
        })
        .inner
    }
    /// The swatches alone, in the row that is being laid out.
    pub(super) fn each(&self, ui: &mut Ui) -> Option<Press> {
        let mut press = None;
        for (i, c) in self.list.iter().enumerate() {
            let resp = swatch_button(ui, self.side, Some(opaque(*c)), self.picked == Some(*c));
            let mut tip = rgb_hex(*c);
            if !self.tip.is_empty() {
                tip += ": ";
                tip += self.tip;
            }
            if self.second {
                tip += "  ·  click = primary, right-click = secondary";
            }
            if self.removable {
                tip += ", Shift+click = remove";
            }
            let resp = resp.on_hover_text(tip);
            if resp.clicked() {
                let remove = self.removable && ui.input(|i| i.modifiers.shift);
                press = Some(if remove { Press::Remove(i) } else { Press::Pick(*c) });
            }
            if self.second && resp.secondary_clicked() {
                press = Some(Press::Second(*c));
            }
        }
        press
    }
}
