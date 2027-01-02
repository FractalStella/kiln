//! What a filter works on.

use rayon::prelude::*;

/// Red, green, blue and opacity. Colours are not multiplied by the opacity.
pub type Pixel = [u8; 4];

/// A picture, or a part of one.
#[derive(Clone, Debug)]
pub struct Picture {
    pub size: [usize; 2],
    /// Row by row: width times height.
    pub pixels: Vec<Pixel>,
    /// Where it begins on the canvas: dots, squares and grain are the same there, whatever part is filtered.
    pub at: [i32; 2],
    /// The picture that this is a part of. None when it is all of it.
    pub whole: Option<Whole>,
}

/// What a filter needs to know of a whole picture to run on a part of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Whole {
    pub size: [i32; 2],
    /// Its main colours, from [`Filter::colours`](crate::Filter::colours).
    pub colours: Vec<[u8; 3]>,
}

impl Picture {
    /// A whole picture. None when there are more or fewer pixels than its size says.
    pub fn new(size: [usize; 2], pixels: Vec<Pixel>) -> Option<Picture> {
        (pixels.len() == size[0] * size[1]).then_some(Picture { size, pixels, at: [0; 2], whole: None })
    }

    /// A whole picture with nothing on it.
    pub(crate) fn clear(size: [usize; 2]) -> Picture {
        Picture { size, pixels: vec![[0; 4]; size[0] * size[1]], at: [0; 2], whole: None }
    }

    /// Does something to each pixel, with its place in the picture. Several rows are worked on at once.
    pub(crate) fn each(&mut self, f: impl Fn([i32; 2], &mut Pixel) + Sync) {
        self.pixels.par_chunks_mut(self.size[0]).enumerate().for_each(|(y, row)| {
            row.iter_mut().enumerate().for_each(|(x, pixel)| f([x as i32, y as i32], pixel));
        });
    }

    /// The pixel there, or the nearest one of the edge.
    pub(crate) fn near(&self, x: i32, y: i32) -> Pixel {
        let inside = |at: i32, side: usize| at.clamp(0, side as i32 - 1) as usize;
        self.pixels[inside(y, self.size[1]) * self.size[0] + inside(x, self.size[0])]
    }
}

/// How light a pixel is, 0 to 1, whatever its opacity.
pub(crate) fn light([r, g, b, _]: Pixel) -> f32 {
    kiln_base::colour::luma([r, g, b].map(f32::from)) / 255.0
}
