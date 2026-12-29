//! How every control, row and tile looks in each state: the one place that decides it (`docs/design.md`, "One
//! selected look"). A screen asks for a shape in a `State`; it never picks its own colour for hovered or chosen.
//!
//! | Shape | Selected | Used for |
//! |---|---|---|
//! | `row` | SELECTED and a light edge at the left | an item of a list, a tree or a menu |
//! | `tile` | SELECTED and a light outline | an item of a grid, a card |
//! | `choice` | SELECTED | one of a few options, a tool (its icon in `tool_ink`), a button without a fill at rest |
//! | `press_tile` | SELECTED and a light outline | a tile that opens something, on a page of its own (Home) |
//! | `control` | SELECTED and a light edge | a button or drop-down that has a fill at rest |
//! | `main` | none | the one filled button of a screen |
use crate::colours::*;
use crate::sizes::{BORDER, FOCUS_RING, ROUND, SELECTED_EDGE as EDGE, gap};
use egui::{Color32, CornerRadius, Painter, Rect, Shape, Stroke, StrokeKind, Ui, layers::ShapeIdx, pos2, vec2};

/// The corner of a row: rows touch each other and the panel's edges.
const ROW_ROUND: f32 = 2.0;
/// How much of a greyed control's own colour is left: enough to still read its label (`tests/contrast.rs`).
pub const OFF_ALPHA: f32 = 0.6;

/// What a control or row is doing. When several hold at once, the first that applies in this order wins: off,
/// selected, pressed, hovered.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Rest,
    Hover,
    Pressed,
    Selected,
    /// Greyed: it does not apply now.
    Off,
    /// Its value is wrong. Never found by `of`: the screen knows.
    Error,
}

impl State {
    /// The state of the control that gave `resp`.
    pub fn of(resp: &egui::Response, selected: bool) -> State {
        if !resp.enabled() {
            State::Off
        } else if selected {
            State::Selected
        } else if resp.is_pointer_button_down_on() {
            State::Pressed
        } else if resp.hovered() {
            State::Hover
        } else {
            State::Rest
        }
    }

    /// The state of a row painted from plain flags, where there is no response at hand.
    pub fn row(selected: bool, hovered: bool) -> State {
        match (selected, hovered) {
            (true, _) => State::Selected,
            (_, true) => State::Hover,
            _ => State::Rest,
        }
    }

    /// The fill of something that is bare at rest: a row, a tile, a choice, a tool.
    pub fn fill(self) -> Color32 {
        match self {
            State::Hover => HOVER,
            State::Selected | State::Pressed => SELECTED,
            State::Rest | State::Off | State::Error => Color32::TRANSPARENT,
        }
    }

    /// The fill of a control that has one at rest.
    pub fn control_fill(self) -> Color32 {
        match self {
            State::Hover => CONTROL_HOVER,
            State::Selected | State::Pressed => SELECTED,
            State::Rest | State::Off | State::Error => CONTROL,
        }
    }

    /// The edge of a control that has a fill at rest: it says "press me" where the fill alone is too close to the panel.
    /// Greyed it has none.
    pub fn control_edge(self) -> Option<Color32> {
        match self {
            State::Rest | State::Pressed => Some(CONTROL_EDGE),
            State::Hover => Some(TEXT_SECONDARY),
            State::Selected => Some(SELECTED_EDGE),
            State::Error => Some(DANGER),
            State::Off => None,
        }
    }

    /// The colour of a label or a neutral icon.
    pub fn ink(self) -> Color32 {
        match self {
            State::Hover | State::Selected | State::Pressed => TEXT,
            State::Rest | State::Error => TEXT_SECONDARY,
            State::Off => TEXT_MUTED,
        }
    }

    /// The colour of a tool's icon: the ember marks the tool in use.
    pub fn tool_ink(self) -> Color32 {
        if self == State::Selected { ACCENT } else { self.ink() }
    }
}

/// Where a row's fill and its light edge go: `left..right` at the height of `row`. Pure.
pub fn row_rects(row: Rect, left: f32, right: f32) -> (Rect, Rect) {
    let fill = Rect::from_min_max(pos2(left, row.top()), pos2(right.max(left), row.bottom()));
    (fill, Rect::from_min_size(fill.min, vec2(EDGE.min(fill.width()), fill.height())))
}

/// A row of a list, drawn before what stands on it. With the row's height only known afterwards, use `row_slot`.
pub fn row(p: &Painter, rect: Rect, state: State) {
    p.rect_filled(rect, ROW_ROUND, state.fill());
    if state == State::Selected {
        row_edge(p, rect);
    }
}

/// Only the light edge of a chosen row, for a row whose fill something else draws.
pub fn row_edge(p: &Painter, rect: Rect) {
    p.rect_filled(row_rects(rect, rect.left(), rect.right()).1, 0.0, SELECTED_EDGE);
}

/// Keeps a place behind a row that is still to be laid out; give it to `row_in_slot` once its rectangle is known.
pub fn row_slot(ui: &Ui) -> ShapeIdx {
    ui.painter().add(Shape::Noop)
}

/// Paints the row kept by `row_slot` across the whole panel.
pub fn row_in_slot(ui: &Ui, slot: ShapeIdx, rect: Rect, state: State) {
    let (fill, _) = row_rects(rect, ui.min_rect().left(), ui.max_rect().right());
    ui.painter().set(slot, Shape::rect_filled(fill, ROW_ROUND, state.fill()));
    if state == State::Selected {
        row_edge(ui.painter(), fill);
    }
}

/// A tile or card, drawn before its picture and name; `rest` is its own fill while nothing happens to it.
pub fn tile(p: &Painter, rect: Rect, state: State, rest: Color32) {
    let fill = match state {
        // A tile as light as a control must not darken under the pointer.
        State::Hover if rest == CONTROL => CONTROL_HOVER,
        _ if state.fill() == Color32::TRANSPARENT => rest,
        _ => state.fill(),
    };
    p.rect_filled(rect, ROUND, fill);
    tile_edge(p, rect, state);
}

/// A tile that opens something, on a page rather than in a grid of content: the fill and edge of a button.
pub fn press_tile(p: &Painter, rect: Rect, state: State) {
    p.rect_filled(rect, ROUND, state.control_fill());
    match state {
        State::Selected | State::Error => tile_edge(p, rect, state),
        _ => control_edge(p, rect, ROUND, state),
    }
}

/// Only the edge of a control, for one whose fill something else draws.
pub fn control_edge(p: &Painter, rect: Rect, round: impl Into<CornerRadius>, state: State) {
    if let Some(ink) = state.control_edge() {
        p.rect_stroke(rect, round, Stroke::new(BORDER, ink), StrokeKind::Inside);
    }
}

/// Only the outline of a tile, for one covered by its picture.
pub fn tile_edge(p: &Painter, rect: Rect, state: State) {
    let ink = match state {
        State::Selected => SELECTED_EDGE,
        State::Error => DANGER,
        _ => return,
    };
    p.rect_stroke(rect, ROUND, Stroke::new(EDGE, ink), StrokeKind::Inside);
}

/// One of a few choices, a tool, or a button that is bare at rest.
pub fn choice(p: &Painter, rect: Rect, state: State) {
    p.rect_filled(rect, ROUND, state.fill());
}

/// A control with a fill at rest. A wrong value outlines it wider.
pub fn control(p: &Painter, rect: Rect, state: State) {
    p.rect_filled(rect, ROUND, state.control_fill());
    if state == State::Error {
        tile_edge(p, rect, state);
    } else {
        control_edge(p, rect, ROUND, state);
    }
}

/// The one filled button of a screen. Its label is TEXT_ON_ACCENT while it can be pressed: hovered it gains an outline
/// and pressed it darkens, because a lighter orange would swallow the label. Off it is a grey control with a muted
/// label, so it does not look pressable.
pub fn main(p: &Painter, rect: Rect, state: State) {
    filled(p, rect, state, ACCENT_FILL);
}

/// `main` for a button that removes something for good.
pub fn danger(p: &Painter, rect: Rect, state: State) {
    filled(p, rect, state, DANGER_FILL);
}

/// The fill of `main` and `danger` in each state.
fn filled(p: &Painter, rect: Rect, state: State, colour: Color32) {
    let fill = match state {
        State::Off => CONTROL,
        State::Pressed => colour.lerp_to_gamma(SHADOW, 0.3),
        _ => colour,
    };
    p.rect_filled(rect, ROUND, fill);
    if state == State::Hover {
        p.rect_stroke(rect, ROUND, Stroke::new(BORDER, TEXT_ON_ACCENT), StrokeKind::Inside);
    }
}

/// The key-focus ring around a hand-drawn control: two pixels of TEXT outside it, shown only while it has focus.
pub fn focus_ring(ui: &Ui, resp: &egui::Response) {
    if resp.has_focus() {
        ui.painter().rect_stroke(resp.rect.expand(1.0), ROUND + 1.0, Stroke::new(FOCUS_RING, TEXT), StrokeKind::Outside);
    }
}

/// Which edge of a dragged-onto item a drop lands at.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DropEdge {
    Above,
    Below,
    Left,
    Right,
}

/// The line that shows where a dragged item lands: along `edge` of `r`, half a small gap outside it. Every reorderable
/// list and column draws this one line, so a drop looks the same everywhere.
pub fn drop_line(p: &Painter, r: Rect, edge: DropEdge) {
    let gap = gap::S / 2.0;
    let line = match edge {
        DropEdge::Above => [pos2(r.left(), r.top() - gap), pos2(r.right(), r.top() - gap)],
        DropEdge::Below => [pos2(r.left(), r.bottom() + gap), pos2(r.right(), r.bottom() + gap)],
        DropEdge::Left => [pos2(r.left() - gap, r.top()), pos2(r.left() - gap, r.bottom())],
        DropEdge::Right => [pos2(r.right() + gap, r.top()), pos2(r.right() + gap, r.bottom())],
    };
    p.line_segment(line, Stroke::new(EDGE, TEXT));
}
