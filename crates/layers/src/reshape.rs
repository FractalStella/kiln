//! Changes to a whole canvas: another size, another frame, mirrored or turned by a quarter. All that is on it goes along: every
//! layer with its mask, the guides and the rulers. Also layers that are moved with all that is on them.

use std::f32::consts::FRAC_PI_2;

use kiln_nodes::id::Id;

use crate::area::Area;
use crate::fill::Filled;
use crate::guides::Guides;
use crate::layer::{Kind, Layer};
use crate::layers::Layers;
use crate::pixels::{Pixel, Pixels};
use crate::resample::resized;
use crate::turns::{framed, mirrored, quarter};

/// What is new on a mask hides nothing, and what is new on a layer is clear.
const OPEN: Pixel = [u8::MAX; 4];
const CLEAR: Pixel = [0; 4];

/// What is done to a canvas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reshape {
    /// The picture is made larger or smaller. Smooth, or with hard pixels.
    Size {
        size: [u32; 2],
        smooth: bool,
    },
    /// Only what is in this area stays, which can reach past the canvas. Its corner is the new corner.
    Frame(Area),
    /// Left to right, or top to bottom.
    Mirror {
        left_right: bool,
    },
    Quarter {
        clockwise: bool,
    },
}

/// Where a place of a canvas is after it was reshaped.
#[derive(Clone, Copy, Debug)]
struct Way {
    /// Row by row: what of x and y makes the new x, and the same for the new y.
    by: [f32; 4],
    shift: [f32; 2],
}

impl Way {
    fn place(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let ([a, b, c, d], [across, down]) = (self.by, self.shift);
        [a * x + b * y + across, c * x + d * y + down]
    }
    fn swaps(&self) -> bool {
        self.by[0] == 0.0
    }
}

impl Reshape {
    /// How large a canvas is after it.
    pub fn size(&self, [w, h]: [u32; 2]) -> [u32; 2] {
        match self {
            Reshape::Size { size, .. } => *size,
            Reshape::Frame(area) => [area.w, area.h].map(|side| side.max(0) as u32),
            Reshape::Mirror { .. } => [w, h],
            Reshape::Quarter { .. } => [h, w],
        }
    }

    fn way(&self, size: [u32; 2]) -> Way {
        let [w, h] = size.map(|side| side as f32);
        match self {
            Reshape::Size { size: new, .. } => {
                let by = [0, 1].map(|n| new[n] as f32 / size[n].max(1) as f32);
                Way { by: [by[0], 0.0, 0.0, by[1]], shift: [0.0; 2] }
            }
            Reshape::Frame(area) => Way { by: [1.0, 0.0, 0.0, 1.0], shift: [-area.x as f32, -area.y as f32] },
            Reshape::Mirror { left_right: true } => Way { by: [-1.0, 0.0, 0.0, 1.0], shift: [w, 0.0] },
            Reshape::Mirror { left_right: false } => Way { by: [1.0, 0.0, 0.0, -1.0], shift: [0.0, h] },
            Reshape::Quarter { clockwise: true } => Way { by: [0.0, -1.0, 1.0, 0.0], shift: [h, 0.0] },
            Reshape::Quarter { clockwise: false } => Way { by: [0.0, 1.0, -1.0, 0.0], shift: [0.0, w] },
        }
    }

    /// Does it to a picture as large as the canvas.
    fn picture(&self, picture: &Pixels, around: Pixel) -> Pixels {
        match self {
            Reshape::Size { size, smooth } => resized(picture, *size, *smooth),
            Reshape::Frame(area) => framed(picture, *area, around),
            Reshape::Mirror { left_right } => mirrored(picture, *left_right),
            Reshape::Quarter { clockwise } => quarter(picture, *clockwise),
        }
    }
}

impl Layers {
    /// Reshapes the canvas with all that is on it. Nothing happens when nothing would be left.
    pub fn reshape(&mut self, how: &Reshape) {
        let was = self.size();
        let size = how.size(was);
        if size.contains(&0) {
            return;
        }
        let way = how.way(was);
        let colours = self.colours().cloned();
        for layer in &mut self.list {
            match &mut layer.kind {
                Kind::Paint(pixels) | Kind::Unknown(_, pixels) => {
                    *pixels = how.picture(pixels, CLEAR);
                    // A smooth one has colours between those of a canvas with few.
                    if let (Some(colours), Reshape::Size { smooth: true, .. }) = (&colours, how) {
                        *pixels = colours.snap(pixels);
                    }
                }
                Kind::Fill(filled) => *filled = Filled::new(filled.fill().reshaped(how, was), size),
                Kind::Received(received) => {
                    let lies = received.lies().moved(|corner| way.place(corner));
                    received.reframe(lies, size, colours.as_deref());
                }
                Kind::Flats(flats) => {
                    // The pixels go along: made again from lines that were cut, they could come out otherwise.
                    let [a, b, c, d] = way.by;
                    let scribbles = flats.scribbles().moved((a * d - b * c).abs().sqrt(), |point| way.place(point));
                    let pixels = how.picture(flats.pixels(), CLEAR);
                    let snaps = colours.as_ref().filter(|_| matches!(how, Reshape::Size { smooth: true, .. }));
                    flats.follow(scribbles, snaps.map_or_else(|| pixels.clone(), |colours| colours.snap(&pixels)));
                }
                Kind::Rulers(rulers) => {
                    for point in rulers.list.iter_mut().flat_map(|ruler| &mut ruler.points) {
                        *point = way.place((*point).into()).into();
                    }
                    let symmetry = &mut rulers.symmetry;
                    let middle = way.place([0, 1].map(|n| symmetry.middle[n] * was[n] as f32));
                    symmetry.middle = [0, 1].map(|n| middle[n] / size[n] as f32);
                    // Its line stands upright at 0 degrees.
                    let (x, y) = (symmetry.angle.to_radians() - FRAC_PI_2).sin_cos();
                    let [a, b, c, d] = way.by;
                    let (x, y) = (a * y + b * x, c * y + d * x);
                    symmetry.angle = x.atan2(-y).to_degrees();
                }
                Kind::Folder { .. } | Kind::Correction(_) => {}
            }
            if let Some(mask) = &mut layer.mask {
                mask.pixels = how.picture(&mask.pixels, OPEN);
            }
        }
        self.guides = follow(&self.guides, &way, size);
        self.set_size(size);
    }

    /// Puts layers, each with all that is in it, back to where they are in `was`. What wires brought meanwhile stays.
    pub fn back_to(&mut self, was: &Layers, ids: &[Id]) {
        let colours = self.colours().cloned();
        for before in ids.iter().flat_map(|id| was.with_inside(*id)) {
            let Some(layer) = self.list.iter_mut().find(|layer| layer.id == before.id) else { continue };
            match (&mut layer.kind, &before.kind) {
                (Kind::Received(now), Kind::Received(before)) => now.place(before.lies(), colours.as_deref()),
                (Kind::Paint(now), Kind::Paint(before)) | (Kind::Unknown(_, now), Kind::Unknown(_, before)) => now.clone_from(before),
                (Kind::Flats(now), Kind::Flats(before)) => now.clone_from(before),
                _ => {}
            }
            layer.mask.clone_from(&before.mask);
        }
    }

    /// Moves layers by so many pixels, each with its mask and a folder with all that is in it. What goes over the edge is lost.
    /// Fills and rulers stay, a fill with its mask.
    pub fn move_by(&mut self, ids: &[Id], [x, y]: [i32; 2]) {
        let colours = self.colours().cloned();
        let area = Area { x: -x, y: -y, ..Area::whole(self.size()) };
        let all: Vec<Id> = ids.iter().flat_map(|id| self.with_inside(*id)).map(|layer| layer.id).collect();
        for layer in self.list.iter_mut().filter(|layer| all.contains(&layer.id)) {
            match &mut layer.kind {
                Kind::Paint(pixels) | Kind::Unknown(_, pixels) => *pixels = framed(pixels, area, CLEAR),
                Kind::Received(received) => {
                    let lies = received.lies().moved(|[across, down]| [across + x as f32, down + y as f32]);
                    received.place(lies, colours.as_deref());
                }
                Kind::Flats(flats) => {
                    let scribbles = flats.scribbles().moved(1.0, |[across, down]| [across + x as f32, down + y as f32]);
                    flats.follow(scribbles, framed(flats.pixels(), area, CLEAR));
                }
                Kind::Fill(_) => continue,
                Kind::Folder { .. } | Kind::Correction(_) | Kind::Rulers(_) => {}
            }
            if let Some(mask) = &mut layer.mask {
                mask.pixels = framed(&mask.pixels, area, OPEN);
            }
        }
    }
}

/// The guides of a canvas that was reshaped to this size. What is not on it any more goes.
fn follow(guides: &Guides, way: &Way, size: [u32; 2]) -> Guides {
    let mut new = Guides::default();
    for upright in [true, false] {
        for at in guides.list(upright) {
            let [x, y] = way.place(if upright { [*at, 0.0] } else { [0.0, *at] });
            let upright = upright != way.swaps();
            let (at, most) = if upright { (x, size[0]) } else { (y, size[1]) };
            if (0.0..=most as f32).contains(&at) {
                new.list_mut(upright).push(at);
            }
        }
    }
    new
}

impl Layer {
    /// For a canvas that has another size than when this layer was made: what fits of it, from the upper left corner on.
    pub(crate) fn fit(&mut self, size: [u32; 2]) {
        let layer = self;
        let area = Area::whole(size);
        match &mut layer.kind {
            Kind::Paint(pixels) | Kind::Unknown(_, pixels) if pixels.size() != size => *pixels = framed(pixels, area, CLEAR),
            Kind::Fill(filled) if filled.pixels().size() != size => *filled = Filled::new(filled.fill(), size),
            Kind::Flats(flats) if flats.pixels().size() != size => {
                flats.follow(flats.scribbles().as_ref().clone(), framed(flats.pixels(), area, CLEAR));
            }
            Kind::Received(received) if received.pixels().size() != size => received.reframe(received.lies(), size, None),
            _ => {}
        }
        if let Some(mask) = layer.mask.as_mut().filter(|mask| mask.pixels.size() != size) {
            mask.pixels = framed(&mask.pixels, area, OPEN);
        }
    }
}
