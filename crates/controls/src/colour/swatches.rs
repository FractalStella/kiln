//! Colours to look at and to click: one swatch, or rows of them.
use super::opaque;
use crate::by_hand;
use egui::{Color32, Id, Painter, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, vec2};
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
    swatch_with(ui, side, colour, picked, Sense::click())
}

fn swatch_with(ui: &mut Ui, side: f32, colour: Option<[u8; 4]>, picked: bool, sense: Sense) -> Response {
    let name = colour.map_or("No colour".to_owned(), |[r, g, b, _]| rgb_hex([r, g, b]));
    let resp = by_hand::area_chosen(ui, Vec2::splat(side), sense, &name, picked);
    let rect = resp.rect;
    swatch(ui.painter(), rect, colour);
    if picked || resp.hovered() {
        let edge = Stroke::new(if picked { EDGE } else { BORDER }, TEXT);
        ui.painter().rect_stroke(rect, SWATCH_ROUND, edge, StrokeKind::Inside);
    }
    states::focus_ring(ui, &resp);
    resp
}

/// How much of a swatch the corner takes that shows how the colour began.
const WAS: f32 = 0.45;

/// What was done to one of `Swatches`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Press {
    /// A click.
    Pick([u8; 3]),
    /// The right button, for a second colour.
    Second([u8; 3]),
    /// Shift and a click.
    Remove(usize),
    /// Another colour for the one at this place, from its picker.
    Change(usize, [u8; 3]),
    /// Ctrl and a click: the one at this place becomes the current colour.
    Give(usize),
    /// The one at the first place goes to the second, which is its place once it has left the first.
    Move(usize, usize),
}

/// A swatch that is dragged in its rows.
#[derive(Clone, Copy)]
struct Dragged {
    rows: Id,
    from: usize,
}

/// Rows of swatches, as many in a row as fit.
#[must_use = "call `show`"]
pub struct Swatches<'a> {
    list: &'a [[u8; 3]],
    side: f32,
    picked: Option<[u8; 3]>,
    second: bool,
    removable: bool,
    edits: bool,
    changes: bool,
    gives: bool,
    moves: bool,
    began: &'a [[u8; 3]],
    notes: &'a [String],
    tip: &'a str,
}

impl<'a> Swatches<'a> {
    /// `side` is how large each is.
    pub fn new(list: &'a [[u8; 3]], side: f32) -> Self {
        Self {
            list,
            side,
            picked: None,
            second: false,
            removable: false,
            edits: false,
            changes: false,
            gives: false,
            moves: false,
            began: &[],
            notes: &[],
            tip: "",
        }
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
    /// A click opens the picker to change the colour. Ctrl or Alt and a click pick it: some desktops keep Alt for themselves. One that is not as it began, by its place in
    /// `began`, shows that in a corner.
    pub fn edits(mut self, began: &'a [[u8; 3]]) -> Self {
        (self.edits, self.began) = (true, began);
        self
    }
    /// A click picks, and Alt and a click or a double click open the picker to change the colour.
    pub fn changes(mut self) -> Self {
        self.changes = true;
        self
    }
    /// Ctrl and a click give it the current colour.
    pub fn gives(mut self, can: bool) -> Self {
        self.gives = can;
        self
    }
    /// They can be dragged into another order.
    pub fn moves(mut self) -> Self {
        self.moves = true;
        self
    }
    /// What the tip says of each, after the colour.
    pub fn notes(mut self, notes: &'a [String]) -> Self {
        self.notes = notes;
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
            let sense = if self.moves { Sense::click_and_drag() } else { Sense::click() };
            let mut resp = swatch_with(ui, self.side, Some(opaque(*c)), self.picked == Some(*c), sense);
            if self.moves {
                press = self.moved(ui, &resp, i).or(press);
            }
            if let Some(was) = self.began.get(i).filter(|was| *was != c) {
                let (at, side) = (resp.rect.left_top(), self.side * WAS);
                let cut = SWATCH_ROUND * (1.0 - std::f32::consts::FRAC_1_SQRT_2);
                let round = [vec2(0.0, SWATCH_ROUND), vec2(cut, cut), vec2(SWATCH_ROUND, 0.0)];
                let ends = [at + vec2(side, 0.0), at + vec2(0.0, side)];
                let corner = round.into_iter().map(|by| at + by).chain(ends).collect();
                ui.painter().add(Shape::convex_polygon(corner, Color32::from_rgb(was[0], was[1], was[2]), Stroke::NONE));
                // Two that are alike are still told apart.
                ui.painter().line_segment(ends, Stroke::new(BORDER, TEXT));
                by_hand::say(ui, &resp, &format!("{}, was {}", rgb_hex(*c), rgb_hex(*was)));
            }
            let mut tip = rgb_hex(*c);
            if let Some(note) = self.notes.get(i).filter(|note| !note.is_empty()) {
                tip += ", ";
                tip += note;
            }
            if self.edits {
                tip += ". Click: change it. Ctrl+click or Alt+click: paint with it";
            }
            if !self.tip.is_empty() {
                tip += ": ";
                tip += self.tip;
            }
            if self.second {
                tip += ". Right-click: second colour";
            }
            if self.removable {
                tip += ". Shift+click: take it out";
            }
            if self.changes {
                tip += ". Alt+click or double-click: change it";
            }
            if self.gives {
                tip += ". Ctrl+click: give it the colour that you paint with";
            }
            if self.moves {
                tip += ". Drag: move it";
            }
            resp = resp.on_hover_text(tip);
            let keys = ui.input(|i| i.modifiers);
            let is_picked = resp.clicked() && (keys.alt || keys.command);
            let opens = !resp.clicked() || keys.alt || resp.double_clicked();
            if self.gives && resp.clicked() && keys.command {
                press = Some(Press::Give(i));
            } else if self.edits && !is_picked || self.changes && opens {
                let mut colour = *c;
                super::pick(ui, &mut colour, &mut resp);
                if resp.changed() {
                    press = Some(Press::Change(i, colour));
                }
            } else if resp.clicked() {
                let remove = self.removable && ui.input(|i| i.modifiers.shift);
                press = Some(if remove { Press::Remove(i) } else { Press::Pick(*c) });
            }
            if self.second && resp.secondary_clicked() {
                press = Some(Press::Second(*c));
            }
        }
        press
    }

    /// Shows where the one that is dragged lands beside the one at place `i`, and gives the move when it is let go there.
    fn moved(&self, ui: &Ui, resp: &Response, i: usize) -> Option<Press> {
        let rows = ui.scope_id();
        if resp.drag_started() {
            resp.dnd_set_drag_payload(Dragged { rows, from: i });
        }
        let from = resp.dnd_hover_payload::<Dragged>().filter(|dragged| dragged.rows == rows)?.from;
        let is_after = ui.ctx().pointer_latest_pos()?.x > resp.rect.center().x;
        let gap = i + usize::from(is_after);
        let to = if gap > from { gap - 1 } else { gap };
        let x = if is_after { resp.rect.right() + gap::XS / 2.0 } else { resp.rect.left() - gap::XS / 2.0 };
        ui.painter().vline(x, resp.rect.y_range(), Stroke::new(EDGE, ACCENT));
        (resp.dnd_release_payload::<Dragged>().is_some() && to != from).then_some(Press::Move(from, to))
    }
}
