//! How every control, row and tile looks in each state: the one place that decides it (docs/design.md, "One selected
//! look"). A screen asks for a shape in a `State`; it never picks its own colour for hovered or chosen.
//!
//! | Shape | Selected | Used for |
//! |---|---|---|
//! | `row` | SELECTED and a light edge at the left | an item of a list, a tree or a menu |
//! | `tile` | SELECTED and a light outline | an item of a grid, a card |
//! | `choice` | SELECTED | one of a few options, a tool (its icon in `tool_ink`), a button without a fill at rest |
//! | `press_tile` | SELECTED and a light outline | a tile that opens something, on a page of its own (Home) |
//! | `control` | SELECTED and a light edge | a button or drop-down that has a fill at rest |
//! | `main` | none | the one filled button of a screen |
use super::*;

pub const FOCUS_RING_WIDTH: f32 = 2.0;
/// The corner of a control or a tile.
pub const ROUND: f32 = 4.0;
/// The corner of a row: rows touch each other and the panel's edges.
const ROW_ROUND: f32 = 2.0;
/// How much of a greyed control's own colour is left: enough to still read its label (contrast_tests.rs).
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
    (fill, Rect::from_min_size(fill.min, vec2(size::SELECTED_EDGE.min(fill.width()), fill.height())))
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
pub fn row_slot(ui: &egui::Ui) -> egui::layers::ShapeIdx {
    ui.painter().add(Shape::Noop)
}

/// Paints the row kept by `row_slot` across the whole panel.
pub fn row_in_slot(ui: &egui::Ui, slot: egui::layers::ShapeIdx, rect: Rect, state: State) {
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
        p.rect_stroke(rect, round, Stroke::new(BORDER_WIDTH, ink), StrokeKind::Inside);
    }
}

/// Only the outline of a tile, for one covered by its picture.
pub fn tile_edge(p: &Painter, rect: Rect, state: State) {
    let ink = match state {
        State::Selected => SELECTED_EDGE,
        State::Error => DANGER,
        _ => return,
    };
    p.rect_stroke(rect, ROUND, Stroke::new(size::SELECTED_EDGE, ink), StrokeKind::Inside);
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

fn filled(p: &Painter, rect: Rect, state: State, colour: Color32) {
    let fill = match state {
        State::Off => CONTROL,
        State::Pressed => colour.lerp_to_gamma(SHADOW, 0.3),
        _ => colour,
    };
    p.rect_filled(rect, ROUND, fill);
    if state == State::Hover {
        p.rect_stroke(rect, ROUND, Stroke::new(BORDER_WIDTH, TEXT_ON_ACCENT), StrokeKind::Inside);
    }
}

/// The key-focus ring around a hand-drawn control: two pixels of TEXT outside it, shown only while it has focus.
pub fn focus_ring(ui: &egui::Ui, resp: &egui::Response) {
    if resp.has_focus() {
        ui.painter().rect_stroke(resp.rect.expand(1.0), ROUND + 1.0, Stroke::new(FOCUS_RING_WIDTH, TEXT), StrokeKind::Outside);
    }
}

/// Runs `add` with the colour of selected text. egui has one setting for chosen rows, selected text and the filled part
/// of a slider; the theme gives it to the rows, so fields and sliders are drawn through this.
pub fn with_text_selection<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let rows = std::mem::replace(&mut ui.visuals_mut().selection.bg_fill, TEXT_SELECTION);
    let out = add(ui);
    ui.visuals_mut().selection.bg_fill = rows;
    out
}

/// A progress bar, `done` from 0 to 1, with a fill that shows on every surface and still carries a label.
pub fn progress(done: f32) -> egui::ProgressBar {
    egui::ProgressBar::new(done).fill(TEXT_SELECTION)
}

/// egui's own controls in the same states (`theme::apply`).
pub(super) fn visuals(v: &mut egui::Visuals) {
    v.panel_fill = DOCK;
    v.window_fill = DOCK;
    v.extreme_bg_color = BAR;
    v.text_edit_bg_color = Some(FIELD);
    v.faint_bg_color = BAR;
    v.code_bg_color = BAR;
    v.window_stroke = Stroke::new(1.0, SEPARATOR);
    v.hyperlink_color = INFO;
    v.warn_fg_color = WARNING;
    v.error_fg_color = DANGER;
    v.window_shadow = Shadow { offset: [0, 12], blur: 32, spread: 0, color: a(SHADOW, 120) };
    v.popup_shadow = Shadow { offset: [0, 6], blur: 18, spread: 0, color: a(SHADOW, 110) };
    // Chosen rows and choices. Selected text has its own colour: `with_text_selection`.
    v.selection.bg_fill = SELECTED;
    v.selection.stroke = Stroke::new(FOCUS_RING_WIDTH, TEXT);
    v.weak_text_color = Some(TEXT_MUTED);
    v.disabled_alpha = OFF_ALPHA;
    v.text_cursor.stroke = Stroke::new(2.0, ACCENT);
    let r = CornerRadius::from(ROUND);
    let w = &mut v.widgets;
    let set = |to: &mut egui::style::WidgetVisuals, fill: Color32, edge: Stroke, ink: Stroke| {
        to.bg_fill = fill;
        to.weak_bg_fill = fill;
        to.bg_stroke = edge;
        to.fg_stroke = ink;
        to.corner_radius = r;
        to.expansion = 0.0;
    };
    set(&mut w.noninteractive, DOCK, Stroke::new(1.0, SEPARATOR), Stroke::new(1.0, TEXT_SECONDARY));
    // No edge here: egui would give it to fields and numbers too. The kit draws a button's (`control_edge`).
    set(&mut w.inactive, State::Rest.control_fill(), Stroke::NONE, Stroke::new(1.0, TEXT));
    set(&mut w.hovered, State::Hover.control_fill(), Stroke::NONE, Stroke::new(1.5, TEXT));
    // Pressed and key focus share egui's active look: this edge is the focus ring of egui's own controls.
    set(&mut w.active, State::Pressed.control_fill(), Stroke::new(FOCUS_RING_WIDTH, TEXT), Stroke::new(1.5, TEXT));
    set(&mut w.open, State::Selected.control_fill(), Stroke::NONE, Stroke::new(1.0, TEXT));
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
    let gap = size::GAP_S / 2.0;
    let line = match edge {
        DropEdge::Above => [pos2(r.left(), r.top() - gap), pos2(r.right(), r.top() - gap)],
        DropEdge::Below => [pos2(r.left(), r.bottom() + gap), pos2(r.right(), r.bottom() + gap)],
        DropEdge::Left => [pos2(r.left() - gap, r.top()), pos2(r.left() - gap, r.bottom())],
        DropEdge::Right => [pos2(r.right() + gap, r.top()), pos2(r.right() + gap, r.bottom())],
    };
    p.line_segment(line, Stroke::new(size::SELECTED_EDGE, TEXT));
}

/// What is being dragged (a tab, layers), as a see-through chip under the pointer: its icon and its name.
pub fn drag_ghost(p: &Painter, at: Pos2, icon: &str, colour: Color32, name: &str) {
    let galley = p.layout_no_wrap(name.to_string(), egui::FontId::proportional(super::text::BODY), TEXT);
    let text_x = size::GAP_S * 3.0 + size::ICON;
    let r = Rect::from_min_size(at + vec2(size::GAP_M, size::GAP_M), vec2(text_x + galley.size().x + size::GAP_M, size::HEADER));
    p.rect_filled(r, size::GAP_S, super::a(super::chrome(super::PANEL_HEADER), 200));
    super::glyph(p, icon, pos2(r.left() + size::GAP_S * 2.0 + size::ICON / 2.0, r.center().y), colour);
    p.galley(pos2(r.left() + text_x, r.center().y - galley.size().y / 2.0), galley, TEXT);
}
