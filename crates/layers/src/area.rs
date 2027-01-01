//! A part of a canvas.

/// A rectangle of whole pixels. It can reach outside the canvas.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Area {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Area {
        Area { x, y, w, h }
    }

    /// All of a canvas of this size.
    pub fn whole([w, h]: [u32; 2]) -> Area {
        Area::new(0, 0, w as i32, h as i32)
    }

    pub fn is_empty(&self) -> bool {
        self.w <= 0 || self.h <= 0
    }

    /// The first pixel that is past it on the right, and the first below it.
    pub fn end(&self) -> [i32; 2] {
        [self.x + self.w, self.y + self.h]
    }

    /// Whether a pixel is in it.
    pub fn contains(&self, [x, y]: [i32; 2]) -> bool {
        let [right, bottom] = self.end();
        (self.x..right).contains(&x) && (self.y..bottom).contains(&y)
    }

    /// The part that both have. It is empty when they do not meet.
    pub fn meet(&self, other: &Area) -> Area {
        let ([x, y], [right, bottom]) = ([self.x.max(other.x), self.y.max(other.y)], self.end());
        let [other_right, other_bottom] = other.end();
        Area::new(x, y, (right.min(other_right) - x).max(0), (bottom.min(other_bottom) - y).max(0))
    }

    /// The smallest one with both in it. An empty one adds nothing.
    pub fn join(&self, other: &Area) -> Area {
        if self.is_empty() {
            return *other;
        }
        if other.is_empty() {
            return *self;
        }
        let ([x, y], [right, bottom]) = ([self.x.min(other.x), self.y.min(other.y)], self.end());
        let [other_right, other_bottom] = other.end();
        Area::new(x, y, right.max(other_right) - x, bottom.max(other_bottom) - y)
    }

    /// The same with so many pixels more on every side. An empty one stays empty.
    pub fn grown(&self, by: i32) -> Area {
        if self.is_empty() { *self } else { Area::new(self.x - by, self.y - by, self.w + 2 * by, self.h + 2 * by) }
    }
}
