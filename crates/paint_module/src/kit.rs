//! What the user paints with: the tool in use, the brush of each, the two colours, and how the picker looks.
use crate::actions::{
    ACTIONS, BRUSH, COLOUR_RANGE, CROP, ERASER, FILL, FLATS, GRADIENT, LASSO, LINE, MOVE, PENCIL, PICKER, SELECT, SHAPE, WAND,
};
use crate::picks::Picks;
use egui::{Vec2, ViewportId};
use kiln_brushes::hard::Tip;
use kiln_brushes::settings::key;
use kiln_brushes::shapes::{self, Outline};
use kiln_brushes::stroke::Paints;
use kiln_brushes::{Brush, packs};
use kiln_commands::Action;
use kiln_controls::colour::wheel::{Hsv, Shape, hsv_from_rgb};
use kiln_look::Icon;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::ops::RangeInclusive;

/// The two colours that a new user paints with.
const COLOURS: [[u8; 3]; 2] = [[0xe8, 0xde, 0xc4], [0x25, 0x1f, 0x19]];
/// How large a brush can be, in pixels of the canvas, and how opaque, in percent.
pub(crate) const SIZES: RangeInclusive<f32> = 1.0..=500.0;
pub(crate) const OPACITIES: RangeInclusive<f32> = 1.0..=100.0;
/// How much of a shaky hand a brush can take out, in percent: with all of it, it would not move.
pub(crate) const STEADY: RangeInclusive<f32> = 0.0..=95.0;
/// A step of the keys for the size is this part of it, and at least a pixel.
const STEP: f32 = 1.0 / 8.0;
/// Dragging the size: pixels for each point to the side, and percent of opacity for each point up.
const SIZE_RATE: f32 = 1.0;
const OPACITY_RATE: f32 = 0.5;
/// A key of the picker that is held for longer than this gives the tool of before back when it is let go, in seconds.
const MOMENT: f64 = 0.25;
/// How many colours that were painted with are kept.
const RECENT: usize = 24;

/// A tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tool {
    Brush,
    Eraser,
    Pencil,
    Line,
    Shape,
    Fill,
    Gradient,
    /// Rough strokes that become flat colours below the lines.
    Flats,
    Select,
    Lasso,
    Wand,
    ColourRange,
    Move,
    Crop,
    Picker,
}

impl Tool {
    pub const ALL: [Tool; 15] = [
        Tool::Brush,
        Tool::Eraser,
        Tool::Pencil,
        Tool::Line,
        Tool::Shape,
        Tool::Fill,
        Tool::Gradient,
        Tool::Flats,
        Tool::Select,
        Tool::Lasso,
        Tool::Wand,
        Tool::ColourRange,
        Tool::Move,
        Tool::Crop,
        Tool::Picker,
    ];

    /// The action that takes it, which has its name, its icon and its keys.
    pub fn action(self) -> &'static Action {
        ACTIONS.get(match self {
            Tool::Brush => BRUSH,
            Tool::Eraser => ERASER,
            Tool::Pencil => PENCIL,
            Tool::Line => LINE,
            Tool::Shape => SHAPE,
            Tool::Fill => FILL,
            Tool::Gradient => GRADIENT,
            Tool::Flats => FLATS,
            Tool::Select => SELECT,
            Tool::Lasso => LASSO,
            Tool::Wand => WAND,
            Tool::ColourRange => COLOUR_RANGE,
            Tool::Move => MOVE,
            Tool::Crop => CROP,
            Tool::Picker => PICKER,
        })
    }
    pub fn icon(self) -> Icon {
        self.action().icon.unwrap_or(Icon::Brush)
    }
    /// It draws from where it is pressed to where it is let go.
    pub fn draws_shape(self) -> bool {
        matches!(self, Tool::Line | Tool::Shape)
    }
    /// What it does is drawn on a layer as strokes: it takes the symmetry, and goes round the edges.
    pub fn draws(self) -> bool {
        matches!(self, Tool::Brush | Tool::Eraser | Tool::Pencil | Tool::Line | Tool::Shape)
    }
    /// It says what is selected. Alt and Shift say how that joins what is there.
    pub fn selects(self) -> bool {
        matches!(self, Tool::Select | Tool::Lasso | Tool::Wand | Tool::ColourRange)
    }
}

/// How the tools without a brush draw.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Plain {
    pub pencil: Tip,
    pub eraser: Tip,
    pub line: Tip,
    pub shape: Tip,
    /// How wide the strokes are that become flat colours.
    pub flats: Tip,
    /// The eraser takes away with its brush, and lines and shapes have soft edges. Else all of them draw whole pixels.
    pub smooth: bool,
    /// A line ends in an arrow.
    pub arrow: bool,
    pub ellipse: bool,
    pub filled: bool,
}

impl Default for Plain {
    fn default() -> Plain {
        let pixel = Tip { size: 1, round: false };
        let eraser = Tip { size: 8, ..pixel };
        Plain {
            pencil: pixel,
            eraser,
            line: pixel,
            shape: pixel,
            flats: Tip { size: 16, round: true },
            smooth: true,
            arrow: false,
            ellipse: false,
            filled: false,
        }
    }
}

impl Plain {
    /// With sizes that there are, for what was read from a file.
    pub fn in_reach(mut self) -> Plain {
        for tip in [&mut self.pencil, &mut self.eraser, &mut self.line, &mut self.shape, &mut self.flats] {
            tip.size = tip.size.clamp(*SIZES.start() as i32, *SIZES.end() as i32);
        }
        self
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
    /// The brushes that were changed while painting and are not in use, by their id: picked again, they are as they were left.
    changed: BTreeMap<String, Brush>,
    /// None is see-through: it takes paint away.
    pub colours: [Option<[u8; 3]>; 2],
    /// Where the colour wheel stands. It follows the first colour, and remembers the hue of a grey and the colour from before it
    /// was see-through.
    pub wheel: Hsv,
    pub shape: Shape,
    /// Which colours go with the first one, by its place in the list of the Colour panel.
    pub harmony: usize,
    /// The colours that were painted with, the last one first.
    pub recent: Vec<[u8; 3]>,
    /// How many pixels across the picker takes the mean of.
    pub pick_size: i32,
    /// The picker and the brushes that copy look at every layer as it shows, and not at the current one alone.
    pub picks_all: bool,
    pub copies_all: bool,
    /// A copying brush keeps its distance to what it copies from one stroke to the next.
    pub copies_along: bool,
    pub plain: Plain,
    pub picks: Picks,
    before: Option<Before>,
    /// When another tool was taken last.
    pub taken: Option<f64>,
}

impl Default for Kit {
    fn default() -> Self {
        let brush = packs::usual();
        Kit {
            tool: Tool::Brush,
            brush: brush.clone(),
            eraser: brush.clone(),
            changed: BTreeMap::new(),
            colours: COLOURS.map(Some),
            wheel: hsv_from_rgb(COLOURS[0]),
            shape: Shape::default(),
            harmony: 0,
            recent: vec![],
            pick_size: 1,
            picks_all: true,
            copies_all: false,
            copies_along: true,
            plain: Plain::default(),
            picks: Picks::default(),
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

    /// The brush of the tool in use. None for one that paints without.
    pub fn brush(&self) -> Option<&Brush> {
        match self.tool {
            Tool::Brush => Some(&self.brush),
            Tool::Eraser if self.plain.smooth => Some(&self.eraser),
            _ => None,
        }
    }
    pub fn brush_mut(&mut self) -> Option<&mut Brush> {
        match self.tool {
            Tool::Brush => Some(&mut self.brush),
            Tool::Eraser if self.plain.smooth => Some(&mut self.eraser),
            _ => None,
        }
    }

    /// The tip of the tool in use, when it paints without a brush.
    pub fn tip(&self) -> Option<Tip> {
        let plain = &self.plain;
        match self.tool {
            Tool::Eraser if !plain.smooth => Some(plain.eraser),
            Tool::Pencil => Some(plain.pencil),
            Tool::Line => Some(plain.line),
            Tool::Shape => Some(plain.shape),
            Tool::Flats => Some(plain.flats),
            _ => None,
        }
    }
    pub fn tip_mut(&mut self) -> Option<&mut Tip> {
        let plain = &mut self.plain;
        match self.tool {
            Tool::Eraser if !plain.smooth => Some(&mut plain.eraser),
            Tool::Pencil => Some(&mut plain.pencil),
            Tool::Line => Some(&mut plain.line),
            Tool::Shape => Some(&mut plain.shape),
            Tool::Flats => Some(&mut plain.flats),
            _ => None,
        }
    }
    /// What the tool in use draws, when that is a line or a shape.
    pub fn shape_to_draw(&self) -> Option<shapes::Shape> {
        let outline = match self.tool {
            Tool::Line => Outline::Line,
            Tool::Shape if self.plain.ellipse => Outline::Ellipse,
            Tool::Shape => Outline::Box,
            _ => return None,
        };
        let is_line = outline == Outline::Line;
        Some(shapes::Shape { outline, tip: self.tip()?, filled: self.plain.filled && !is_line, arrow: self.plain.arrow && is_line })
    }

    /// The brush of the Brush tool, whatever tool is in use.
    pub fn own_brush(&self) -> &Brush {
        &self.brush
    }
    pub fn own_brush_mut(&mut self) -> &mut Brush {
        &mut self.brush
    }
    pub fn eraser(&self) -> &Brush {
        &self.eraser
    }
    /// The brushes that were changed and are not in use.
    pub fn changed(&self) -> impl Iterator<Item = &Brush> {
        self.changed.values()
    }
    pub fn keep_changed(&mut self, brush: Brush) {
        self.changed.insert(brush.id.clone(), brush);
    }
    /// Begins with what was remembered.
    pub fn start(&mut self, tool: Tool, brush: Brush, eraser: Brush) {
        (self.tool, self.brush, self.eraser, self.before) = (tool, brush, eraser, None);
    }

    /// Takes another brush for the Brush tool. The one before keeps what was changed on it; `was` is how that one is stored.
    pub fn pick(&mut self, brush: &Brush, was: Option<&Brush>) {
        let next = self.changed.remove(&brush.id).unwrap_or_else(|| brush.clone());
        if self.brush.id == next.id {
            return;
        }
        let before = std::mem::replace(&mut self.brush, next);
        if was.is_some_and(|was| *was != before) {
            self.keep_changed(before);
        }
    }
    /// The brush of the Brush tool is stored like this now: it was saved, or what was changed on it goes.
    pub fn set_stored(&mut self, brush: Brush) {
        self.changed.remove(&brush.id);
        self.brush = brush;
    }
    /// A brush as it is here: with what was changed on it.
    pub fn held(&self, id: &str) -> Option<&Brush> {
        if self.brush.id == id { Some(&self.brush) } else { self.changed.get(id) }
    }
    /// A brush was deleted. The usual one takes its place.
    pub fn forget(&mut self, id: &str) {
        self.changed.remove(id);
        for brush in [&mut self.brush, &mut self.eraser] {
            if brush.id == id {
                brush.clone_from(packs::usual());
            }
        }
    }

    /// Notes a colour that is painted with.
    pub fn painted_with(&mut self, colour: [u8; 3]) {
        if self.recent.first() != Some(&colour) {
            self.recent.retain(|other| *other != colour);
            self.recent.insert(0, colour);
            self.recent.truncate(RECENT);
        }
    }

    /// What the tool in use paints with. An eraser only takes away, whatever its brush does.
    pub fn paints(&self) -> Option<Paints> {
        match self.tool {
            Tool::Brush => Some(Paints::of(&self.brush)),
            tool => tool.draws().then_some(Paints::Colour),
        }
    }
    /// Whether it copies from another place.
    pub fn copies(&self) -> bool {
        matches!(self.paints(), Some(Paints::Clone | Paints::Heal))
    }

    /// The size of what the tool in use paints with, and the opacity when it has one.
    pub fn size(&self) -> Option<(f32, Option<f32>)> {
        let of_brush = |brush: &Brush| (brush.num(key::SIZE), Some(brush.num(key::OPACITY)));
        self.brush().map(of_brush).or_else(|| self.tip().map(|tip| (tip.size as f32, None)))
    }
    pub fn set_size(&mut self, size: f32) {
        if let Some(brush) = self.brush_mut() {
            brush.values.set(key::SIZE, size.clamp(*SIZES.start(), *SIZES.end()));
        } else if let Some(tip) = self.tip_mut() {
            tip.size = size.clamp(*SIZES.start(), *SIZES.end()).round() as i32;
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
    pub fn drag_size(&mut self, (size, opacity): (f32, Option<f32>), by: Vec2) {
        self.set_size(size + by.x * SIZE_RATE);
        if let Some(opacity) = opacity {
            self.set_opacity(opacity - by.y * OPACITY_RATE);
        }
    }

    /// The two colours as pixels: a see-through one is clear.
    pub fn pixels(&self) -> [[u8; 4]; 2] {
        self.colours.map(|ink| ink.map_or([0; 4], |[r, g, b]| [r, g, b, u8::MAX]))
    }

    /// The colours for a new canvas, which has to have one.
    pub fn fills(&self) -> [[u8; 3]; 2] {
        std::array::from_fn(|n| self.colours[n].unwrap_or(COLOURS[n]))
    }
}
