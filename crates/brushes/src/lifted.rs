//! The picture under a run of smearing or deforming stamps, taken out of the stroke once and put back when they are done.
//! Each stamp reads what the last one left over an area as wide as the tip, and a fast stroke lays hundreds of them a
//! second: looking every pixel up in the stroke's tiles, and writing it back there, cost more than the smearing.

use rayon::prelude::*;

use crate::copied::Copied;
use crate::dab::Dab;
use crate::lay::Shown;

/// A box of pixels as (x0, y0, x1, y1), inclusive.
pub type Area = (usize, usize, usize, usize);

/// See the module's note.
pub struct Lifted {
    pic: Copied,
    /// Which of its pixels the stamps moved, and the box they lie in.
    moved: Vec<bool>,
    changed: Option<Area>,
}

/// Fills in how much a stamp covers each pixel of its row `y`, below 0 where it lays nothing.
pub type CoverRow<'a> = dyn Fn(usize, &mut [f32]) + Sync + 'a;

/// What working out a row needs room for: the stamp's cover and the picture it reads.
#[derive(Default)]
pub struct Room {
    pub cover: Vec<f32>,
    pub read: Vec<[f32; 4]>,
}

/// Moves the pixels of one row of a stamp: its `y`, room to work in, its pixels, and which of them moved.
pub type MoveRow<'a> = dyn Fn(usize, &mut Room, &mut [[f32; 4]], &mut [bool]) + Sync + 'a;

/// A stamp with fewer pixels than this is moved on one core.
const PARALLEL_MOVE: usize = 96 * 96;

impl Lifted {
    /// Takes up the area between two corners.
    pub fn of<S: Shown>(buf: &S, from: (f32, f32), to: (f32, f32)) -> Lifted {
        let pic = Copied::of(buf, from, to);
        Lifted { moved: vec![false; pic.px.len()], pic, changed: None }
    }

    /// The picture as it stands now, to read from.
    pub fn now(&self) -> &Copied {
        &self.pic
    }

    /// Has `row` move the picture in `area`, on every core when it is big.
    pub fn move_rows(&mut self, area: Area, row: &MoveRow) {
        let (x0, y0, x1, y1) = area;
        let ((left, top), across) = (self.pic.at, self.pic.across);
        let (from, to) = (x0 - left, x1 + 1 - left);
        let (first, last) = ((y0 - top) * across, (y1 + 1 - top) * across);
        let (px, moved) = (&mut self.pic.px[first..last], &mut self.moved[first..last]);
        let line = |room: &mut Room, (i, (px, moved)): (usize, (&mut [[f32; 4]], &mut [bool]))| {
            row(y0 + i, room, &mut px[from..to], &mut moved[from..to]);
        };
        if (x1 + 1 - x0) * (y1 + 1 - y0) < PARALLEL_MOVE {
            let mut room = Room::default();
            px.chunks_mut(across).zip(moved.chunks_mut(across)).enumerate().for_each(|r| line(&mut room, r));
        } else {
            px.par_chunks_mut(across).zip(moved.par_chunks_mut(across)).enumerate().for_each_init(Room::default, line);
        }
        self.changed = Some(self.changed.map_or(area, |c| (c.0.min(x0), c.1.min(y0), c.2.max(x1), c.3.max(y1))));
    }

    /// The box the moved pixels lie in.
    pub fn changed(&self) -> Option<Area> {
        self.changed
    }

    /// The moved pixels of row `y` from `x0` to `x1`: where each is and what it holds now (premultiplied).
    pub fn moved(&self, y: usize, x0: usize, x1: usize) -> impl Iterator<Item = (usize, [f32; 4])> + '_ {
        let at = (y - self.pic.at.1) * self.pic.across + x0 - self.pic.at.0;
        let n = x1 + 1 - x0;
        self.moved[at..][..n].iter().zip(&self.pic.px[at..][..n]).enumerate().filter(|(_, (m, _))| **m).map(move |(i, (_, p))| (x0 + i, *p))
    }
}

/// How many stamps follow each other, and the corners of the area they read and write.
pub type Run = (usize, (f32, f32), (f32, f32));

/// Splits `stamps` into runs to lift the picture once for: how many stamps each has and the area they read and write, up
/// to `far` pixels from a stamp's middle. A long line of small stamps makes several, as the box around all of it is
/// mostly picture that none of them touches.
pub fn runs<'a>(stamps: impl Iterator<Item = &'a Dab>, far: impl Fn(&Dab) -> f32) -> Vec<Run> {
    let mut runs: Vec<Run> = vec![];
    // About how much the stamps of the last run cover together: what each adds to the one before it.
    let mut own = 0.0;
    let mut before = ((0.0f32, 0.0f32), (0.0f32, 0.0f32));
    for d in stamps {
        let r = far(d);
        let (from, to) = ((d.x - r, d.y - r), (d.x + r, d.y + r));
        let shared = (to.0.min(before.1.0) - from.0.max(before.0.0)).max(0.0) * (to.1.min(before.1.1) - from.1.max(before.0.1)).max(0.0);
        before = (from, to);
        if let Some((n, f, t)) = runs.last_mut() {
            let (all_from, all_to) = ((f.0.min(from.0), f.1.min(from.1)), (t.0.max(to.0), t.1.max(to.1)));
            let whole = (all_to.0 - all_from.0) * (all_to.1 - all_from.1);
            let adds = 4.0 * r * r - shared;
            if whole <= (own + adds).max(PARALLEL_MOVE as f32) * 2.0 {
                (*n, *f, *t) = (*n + 1, all_from, all_to);
                own += adds;
                continue;
            }
        }
        runs.push((1, from, to));
        own = 4.0 * r * r;
    }
    runs
}
