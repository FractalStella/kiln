//! How the tools are set that select, fill and move.
use crate::scribbling::Says;
use kiln_base::gradient::{Shape, Stop};
use kiln_selections::bend::MOST_POINTS;
use kiln_selections::find::{MOST_REACH, Reach};
use kiln_selections::liquify::Does;
use kiln_selections::transform::{Mode, Tip};
use kiln_selections::{Join, liquify};
use serde::{Deserialize, Serialize};
use std::ops::RangeInclusive;

/// How many pixels a selection can be grown or softened by in one go.
pub(crate) const PIXELS: RangeInclusive<u32> = 1..=200;
/// The brush of Liquify, in pixels of the canvas.
pub(crate) const LIQUIFY: RangeInclusive<f32> = 2.0..=1000.0;
/// How many points a side of the grid has that bends a picture.
pub(crate) const GRIDS: RangeInclusive<usize> = 4..=MOST_POINTS;

/// Which colours a tool looks at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Look {
    /// Those of the current layer.
    #[default]
    Layer,
    /// Those that show.
    All,
    /// Those of the folder that the current layer is in.
    Folder,
    /// Those of the layers that are picked.
    Picked,
}

/// What a gradient goes from and to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Ends {
    /// The two colours that are painted with.
    #[default]
    Both,
    /// The first colour, which fades out.
    ToClear,
    /// It fades in.
    FromClear,
}

/// See the top of the file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Picks {
    /// What a new selection does with the one that is there.
    pub join: Join,
    pub ellipse: bool,
    /// The lasso goes from click to click.
    pub polygon: bool,
    /// The lasso paints what is in the loop.
    pub fills: bool,
    /// How different a colour may be for the fill tool and the wand, in percent.
    pub tolerance: f32,
    /// See [`Reach`].
    pub gap: u32,
    pub grow: u32,
    pub wand: Look,
    pub range: Look,
    pub fill: Look,
    pub shape: Shape,
    pub ends: Ends,
    /// Colours of its own, when there are two or more.
    pub stops: Vec<Stop>,
    /// What a stroke of Scribble flats says, and whether the strokes show while that tool is in hand.
    pub says: Says,
    pub shows_scribbles: bool,
    /// In a pattern of dots.
    pub dots: bool,
    /// The Move tool takes the layer that was painted on where it is pressed.
    pub takes_layer: bool,
    /// How far a selection is softened, and how far it is grown, shrunk, or its edge is painted.
    pub soft: u32,
    pub by: u32,
    pub grid: usize,
    pub liquify: Does,
    pub liquify_size: f32,
    /// In percent.
    pub liquify_strength: f32,
}

impl Default for Picks {
    fn default() -> Picks {
        Picks {
            join: Join::Replace,
            ellipse: false,
            polygon: false,
            fills: false,
            tolerance: 0.0,
            gap: 0,
            grow: 0,
            wand: Look::Layer,
            range: Look::Layer,
            fill: Look::Layer,
            shape: Shape::Linear,
            ends: Ends::Both,
            stops: vec![],
            says: Says::default(),
            shows_scribbles: true,
            dots: false,
            takes_layer: false,
            soft: 8,
            by: 4,
            grid: *GRIDS.start(),
            liquify: liquify::Does::Push,
            liquify_size: 80.0,
            liquify_strength: 50.0,
        }
    }
}

impl Picks {
    /// With numbers that there are, for what was read from a file.
    pub fn in_reach(mut self) -> Picks {
        self.tolerance = self.tolerance.clamp(0.0, 100.0);
        (self.gap, self.grow) = (self.gap.min(MOST_REACH), self.grow.min(MOST_REACH));
        for pixels in [&mut self.soft, &mut self.by] {
            *pixels = (*pixels).clamp(*PIXELS.start(), *PIXELS.end());
        }
        self.grid = self.grid.clamp(*GRIDS.start(), *GRIDS.end());
        self.liquify_size = self.liquify_size.clamp(*LIQUIFY.start(), *LIQUIFY.end());
        self.liquify_strength = self.liquify_strength.clamp(1.0, 100.0);
        self
    }

    pub fn reach(&self, grows: bool) -> Reach {
        Reach { tolerance: self.tolerance / 100.0, gap: self.gap, grow: if grows { self.grow } else { 0 } }
    }

    pub fn tip(&self) -> Tip {
        Tip { does: self.liquify, size: self.liquify_size, strength: self.liquify_strength / 100.0 }
    }
}

/// The modes of the box, in the order of the bar.
pub(crate) const MODES: [Mode; 6] = [Mode::Free, Mode::Skew, Mode::Distort, Mode::Perspective, Mode::Warp, Mode::Liquify];
