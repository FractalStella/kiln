//! What the user paints with: the tool in use, the brush of each, the two colours, and how the picker looks.
use crate::actions::{ACTIONS, BRUSH, ERASER, PICKER};
use egui::{Vec2, ViewportId};
use kiln_brushes::settings::key;
use kiln_brushes::stroke::Paints;
use kiln_brushes::{Brush, packs};
use kiln_commands::Action;
use kiln_look::Icon;
use std::ops::RangeInclusive;

/// The two colours that a new user paints with.
const COLOURS: [[u8; 3]; 2] = [[0xe8, 0xde, 0xc4], [0x25, 0x1f, 0x19]];
/// How large a brush can be, in pixels of the canvas, and how opaque, in percent.
pub(crate) const SIZES: RangeInclusive<f32> = 1.0..=500.0;
pub(crate) const OPACITIES: RangeInclusive<f32> = 1.0..=100.0;
/// A step of the keys for the size is this part of it, and at least a pixel.
const STEP: f32 = 1.0 / 8.0;
/// Dragging the size: pixels for each point to the side, and percent of opacity for each point up.
const SIZE_RATE: f32 = 1.0;
const OPACITY_RATE: f32 = 0.5;
/// A key of the picker that is held for longer than this gives the tool of before back when it is let go, in seconds.
const MOMENT: f64 = 0.25;

/// A tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tool {
    Brush,
    Eraser,
    Picker,
}

impl Tool {
    pub const ALL: [Tool; 3] = [Tool::Brush, Tool::Eraser, Tool::Picker];

    /// The action that takes it, which has its name, its icon and its keys.
    pub fn action(self) -> &'static Action {
        ACTIONS.get(match self {
            Tool::Brush => BRUSH,
            Tool::Eraser => ERASER,
            Tool::Picker => PICKER,
        })
    }
    pub fn icon(self) -> Icon {
        self.action().icon.unwrap_or(Icon::Brush)
    }
}

/// The tool that comes back when the key of the picker is let go.
#[derive(Clone, Copy, Debug)]
struct Before {
    tool: Tool,
    since: f64,
    /// The picker was used meanwhile.
    was_used: bool,
    /// The window in which the key is down.
    window: ViewportId,
}

/// See the top of the file.
pub(crate) struct Kit {
    tool: Tool,
    brush: Brush,
    eraser: Brush,
    /// None is see-through: it takes paint away.
    pub colours: [Option<[u8; 3]>; 2],
    /// How many pixels across the picker takes the mean of.
    pub pick_size: i32,
    /// The picker and the brushes that copy look at every layer as it shows, and not at the current one alone.
    pub picks_all: bool,
    pub copies_all: bool,
    /// A copying brush keeps its distance to what it copies from one stroke to the next.
    pub copies_along: bool,
    before: Option<Before>,
    /// When another tool was taken last.
    pub taken: Option<f64>,
}

impl Default for Kit {
    fn default() -> Self {
        let brush = packs::find(packs::USUAL).unwrap_or(&packs::all()[0]);
        Kit {
            tool: Tool::Brush,
            brush: brush.clone(),
            eraser: brush.clone(),
            colours: COLOURS.map(Some),
            pick_size: 1,
            picks_all: true,
            copies_all: false,
            copies_along: true,
            before: None,
            taken: None,
        }
    }
}

impl Kit {
    pub fn tool(&self) -> Tool {
        self.tool
    }

    /// Takes another tool, at this time. The picker is taken for a moment only as long as its key is held in a window.
    pub fn take(&mut self, tool: Tool, now: f64, window: ViewportId) {
        if tool == self.tool {
            return;
        }
        self.before = (tool == Tool::Picker).then_some(Before { tool: self.tool, since: now, was_used: false, window });
        (self.tool, self.taken) = (tool, Some(now));
    }

    /// The picker did something while its key was held.
    pub fn used(&mut self) {
        if let Some(before) = &mut self.before {
            before.was_used = true;
        }
    }

    /// Gives the tool of before back when the key of the picker was let go after a while, or after the picker was used.
    pub fn settle(&mut self, is_held: bool, now: f64, window: ViewportId) {
        if let Some(before) = self.before.take_if(|before| before.window == window && !is_held)
            && (before.was_used || now - before.since > MOMENT)
        {
            (self.tool, self.taken) = (before.tool, Some(now));
        }
    }

    /// The brush of the tool in use. None for the picker.
    pub fn brush(&self) -> Option<&Brush> {
        match self.tool {
            Tool::Brush => Some(&self.brush),
            Tool::Eraser => Some(&self.eraser),
            Tool::Picker => None,
        }
    }
    pub fn brush_mut(&mut self) -> Option<&mut Brush> {
        match self.tool {
            Tool::Brush => Some(&mut self.brush),
            Tool::Eraser => Some(&mut self.eraser),
            Tool::Picker => None,
        }
    }

    /// What the tool in use paints with. An eraser only takes away, whatever its brush does.
    pub fn paints(&self) -> Option<Paints> {
        match self.tool {
            Tool::Brush => Some(Paints::of(&self.brush)),
            Tool::Eraser => Some(Paints::Colour),
            Tool::Picker => None,
        }
    }
    /// Whether it copies from another place.
    pub fn copies(&self) -> bool {
        matches!(self.paints(), Some(Paints::Clone | Paints::Heal))
    }

    /// The size and the opacity of the brush.
    pub fn size(&self) -> Option<(f32, f32)> {
        self.brush().map(|brush| (brush.num(key::SIZE), brush.num(key::OPACITY)))
    }
    pub fn set_size(&mut self, size: f32) {
        if let Some(brush) = self.brush_mut() {
            brush.values.set(key::SIZE, size.clamp(*SIZES.start(), *SIZES.end()));
        }
    }
    pub fn set_opacity(&mut self, percent: f32) {
        if let Some(brush) = self.brush_mut() {
            brush.values.set(key::OPACITY, percent.clamp(*OPACITIES.start(), *OPACITIES.end()));
        }
    }
    /// One step smaller or larger.
    pub fn step_size(&mut self, larger: bool) {
        let Some((size, _)) = self.size() else { return };
        let step = (size * STEP).max(1.0);
        self.set_size(if larger { size + step } else { size - step });
    }
    /// Sets both from what they were when a drag began, and how far it went: to the right is larger, up is more opaque.
    pub fn drag_size(&mut self, (size, opacity): (f32, f32), by: Vec2) {
        self.set_size(size + by.x * SIZE_RATE);
        self.set_opacity(opacity - by.y * OPACITY_RATE);
    }

    /// The colours for a new canvas, which has to have one.
    pub fn fills(&self) -> [[u8; 3]; 2] {
        std::array::from_fn(|n| self.colours[n].unwrap_or(COLOURS[n]))
    }
}
