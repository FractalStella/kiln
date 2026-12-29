//! Two or three numbers that belong together, joined in one row: position, rotation, scale, size.
use crate::{Number, Property};
use egui::emath::Numeric;
use egui::{Align, Color32, Layout, Rect, Response, Sense, Ui, UiBuilder, vec2};
use kiln_look::colours::{AXIS_X, AXIS_Y, AXIS_Z};
use kiln_look::sizes::{SELECTED_EDGE, gap};

/// The names of the numbers, and the colours of their edges.
const AXES: [(&str, Color32); 3] = [("X", AXIS_X), ("Y", AXIS_Y), ("Z", AXIS_Z)];
/// The air at each side of a number: three of them share one column.
const PAD: f32 = 6.0;

/// What happened to a [`Vector`] this frame.
pub struct Changes {
    /// All its fields together.
    pub response: Response,
    pub changed: bool,
    /// A drag ended or a field was left: the moment for one undo step.
    pub done: bool,
}

/// A row of numbers. A thin edge marks x, y and z in the axis colours.
#[must_use = "call `show`"]
pub struct Vector<'a, N> {
    row: Property<'a>,
    values: &'a mut [N],
    speed: f64,
    decimals: usize,
    each: &'a str,
    range: Option<std::ops::RangeInclusive<N>>,
}

impl<'a, N: Numeric> Vector<'a, N> {
    /// `values` in the order they are shown: x, y, z.
    pub fn new(label: &'a str, values: &'a mut [N]) -> Self {
        Vector { row: Property::new(label), values, speed: 0.01, decimals: 3, each: "", range: None }
    }
    /// What the setting does, for its tooltip.
    pub fn tip(mut self, tip: &'a str) -> Self {
        self.row = self.row.tip(tip);
        self
    }
    /// The unit, once, after the name.
    pub fn unit(mut self, unit: &'a str) -> Self {
        self.row = self.row.unit(unit);
        self
    }
    /// The name in another colour, for what the module marks (a value with a key at the playhead).
    pub fn ink(mut self, ink: Color32) -> Self {
        self.row = self.row.ink(ink);
        self
    }
    /// A short unit after each number ("°").
    pub fn unit_each(mut self, unit: &'a str) -> Self {
        self.each = unit;
        self
    }
    /// How much a number changes for each point of a drag.
    pub fn speed(mut self, speed: f64) -> Self {
        self.speed = speed;
        self
    }
    /// The most decimals a number shows.
    pub fn most_decimals(mut self, most: usize) -> Self {
        self.decimals = most;
        self
    }
    /// The least and the most each can be.
    pub fn range(mut self, range: std::ops::RangeInclusive<N>) -> Self {
        self.range = Some(range);
        self
    }

    /// Draws the row.
    pub fn show(self, ui: &mut Ui) -> Changes {
        let Vector { row, values, speed, decimals, each: unit, range } = self;
        let (name, tip) = row.said();
        row.show(ui, |ui| {
            let count = values.len().max(1) as f32;
            let each = ((ui.available_width() - gap::XS * (count - 1.0)) / count).floor().max(0.0);
            let (all, response) = ui.allocate_exact_size(vec2(ui.available_width(), ui.spacing().interact_size.y), Sense::hover());
            let mut out = Changes { response, changed: false, done: false };
            for (i, value) in values.iter_mut().enumerate() {
                let rect = Rect::from_min_size(all.min + vec2(i as f32 * (each + gap::XS), 0.0), vec2(each, all.height()));
                let mut cell = ui.new_child(UiBuilder::new().id_salt(i).max_rect(rect).layout(Layout::left_to_right(Align::Center)));
                // A long number is cut at its field's edge, never drawn over the next one.
                cell.set_clip_rect(rect.intersect(ui.clip_rect()));
                cell.spacing_mut().button_padding.x = PAD;
                let axis = AXES.get(i);
                let full = axis.map_or(name.to_owned(), |(axis, _)| format!("{name} {axis}"));
                let said = if tip.is_empty() { full.clone() } else { format!("{full}: {tip}") };
                let mut field = Number::new(value, full).speed(speed).most_decimals(decimals).unit(unit).size(rect.size()).tip(said);
                if let Some(range) = &range {
                    field = field.range(range.clone());
                }
                let one = field.show(&mut cell);
                if let Some((_, colour)) = axis {
                    let edge = Rect::from_min_size(rect.min, vec2(SELECTED_EDGE, rect.height()));
                    cell.painter().rect_filled(edge, 0.0, *colour);
                }
                out.changed |= one.changed();
                out.done |= one.drag_stopped() || one.lost_focus();
                out.response = out.response.union(one);
            }
            out
        })
    }
}
