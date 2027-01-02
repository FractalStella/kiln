//! The guides of a canvas: lines to lay things out by. They are in no picture.

/// Places in pixels of the canvas.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Guides {
    /// How far each upright line is from the left edge.
    pub upright: Vec<f32>,
    /// How far each level line is from the top edge.
    pub level: Vec<f32>,
}

impl Guides {
    pub fn is_empty(&self) -> bool {
        self.upright.is_empty() && self.level.is_empty()
    }

    pub fn list(&self, upright: bool) -> &Vec<f32> {
        if upright { &self.upright } else { &self.level }
    }

    pub fn list_mut(&mut self, upright: bool) -> &mut Vec<f32> {
        if upright { &mut self.upright } else { &mut self.level }
    }

    /// The guide nearest to a place, when it is not farther than `reach`: whether it is upright, and its number.
    pub fn near(&self, (x, y): (f32, f32), reach: f32) -> Option<(bool, usize)> {
        let of = |upright: bool, at: f32| self.list(upright).iter().enumerate().map(move |(n, guide)| ((guide - at).abs(), upright, n));
        let all = of(true, x).chain(of(false, y)).filter(|(far, ..)| *far <= reach);
        all.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, upright, n)| (upright, n))
    }
}
