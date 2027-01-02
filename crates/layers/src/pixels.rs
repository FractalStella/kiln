//! The pixels of a layer or a mask, in squares. A square with nothing in it takes no memory, and a copy shares every square
//! until one of the two changes it: undo, saving and the graphics card find what changed by that, and nobody has to note it.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use rayon::prelude::*;

use crate::area::Area;

/// A stored pixel: red, green, blue and opacity.
pub type Pixel = [u8; 4];

/// How many pixels a square has across and down.
pub const SIDE: usize = 64;
/// The pixels of a square, row by row. Past the edge of the canvas they are always as in an empty square.
pub type Square = [Pixel; SIDE * SIDE];

/// A picture in squares.
#[derive(Clone)]
pub struct Pixels {
    size: [u32; 2],
    /// Every pixel of a square that is not there.
    empty: Pixel,
    /// Row by row. None for an empty one.
    squares: Arc<Vec<Option<Arc<Square>>>>,
}

/// A part of one square.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    /// Which square it is, across and down.
    pub square: [u32; 2],
    /// Where the square begins on the canvas.
    pub at: [i32; 2],
    /// The part, on the canvas.
    pub area: Area,
}

impl Part {
    /// The rows of the part on the canvas, from the top: where each begins, and its place in the square.
    pub fn rows(self) -> impl Iterator<Item = ([i32; 2], Range<usize>)> {
        let Part { at: [left, top], area, .. } = self;
        (area.y..area.y + area.h).map(move |y| {
            let first = (y - top) as usize * SIDE + (area.x - left) as usize;
            ([area.x, y], first..first + area.w as usize)
        })
    }
}

impl Pixels {
    /// A clear picture.
    pub fn new(size: [u32; 2]) -> Pixels {
        Pixels::filled(size, [0; 4])
    }

    /// A picture in one colour. It takes no memory until something is drawn on it.
    pub fn filled(size: [u32; 2], colour: Pixel) -> Pixels {
        let [across, down] = count(size);
        Pixels { size, empty: colour, squares: Arc::new(vec![None; (across * down) as usize]) }
    }

    /// From the pixels of a whole picture, row by row. None when there are too few or too many.
    pub fn from_rows(size: [u32; 2], rows: &[Pixel]) -> Option<Pixels> {
        let mut pixels = Pixels::new(size);
        (rows.len() == size[0] as usize * size[1] as usize).then(|| {
            pixels.write(Area::whole(size), rows);
            pixels
        })
    }

    /// The same picture in less memory: the plain colour that most of its squares have becomes that of the empty ones. For one
    /// that was just opened, such as a white background.
    pub fn packed(self) -> Pixels {
        let plain = |part: &Part| {
            let Some(square) = self.square(part.square) else { return Some(self.empty) };
            let first = square[part.rows().next()?.1.start];
            part.rows().all(|(_, row)| square[row].iter().all(|pixel| *pixel == first)).then_some(first)
        };
        let mut counts: HashMap<Pixel, usize> = HashMap::new();
        let parts: Vec<Part> = self.parts(self.area()).collect();
        let found: Vec<Pixel> = parts.par_iter().filter_map(plain).collect();
        found.into_iter().for_each(|colour| *counts.entry(colour).or_default() += 1);
        // Two that are there as often: always the same one wins.
        let most = counts.into_iter().max_by_key(|(colour, count)| (*count, *colour)).map_or(self.empty, |(colour, _)| colour);
        if most == self.empty {
            return self;
        }
        let mut packed = Pixels::filled(self.size, most);
        packed.write(self.area(), &self.read(self.area()));
        packed
    }

    /// Makes every pixel from its place, on all cores. `f` gets a square to fill, which is as the empty ones are, and the part
    /// of the canvas it covers.
    pub fn make(size: [u32; 2], empty: Pixel, f: impl Fn(&Part, &mut Square) + Sync) -> Pixels {
        let mut pixels = Pixels::filled(size, empty);
        pixels.change(Area::whole(size), f);
        pixels
    }

    /// How many pixels it has across and down.
    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    /// All of it.
    pub fn area(&self) -> Area {
        Area::whole(self.size)
    }

    /// What every pixel of an empty square is.
    pub fn empty(&self) -> Pixel {
        self.empty
    }

    /// Whether every pixel is that of an empty square.
    pub fn is_empty(&self) -> bool {
        self.squares.iter().flatten().all(|square| square.iter().all(|pixel| *pixel == self.empty))
    }

    /// The place of a square in the list.
    fn index(&self, [x, y]: [u32; 2]) -> usize {
        (y * count(self.size)[0] + x) as usize
    }

    /// A square. None when it is empty, or outside.
    pub fn square(&self, at: [u32; 2]) -> Option<&Square> {
        let count = count(self.size);
        (at[0] < count[0] && at[1] < count[1]).then(|| self.squares[self.index(at)].as_deref()).flatten()
    }

    /// A square to change. An empty one is made. It must be one of this picture, and what is past the edge of the canvas stays
    /// as it is.
    pub fn square_mut(&mut self, at: [u32; 2]) -> &mut Square {
        let (index, empty) = (self.index(at), self.empty);
        Arc::make_mut(Arc::make_mut(&mut self.squares)[index].get_or_insert_with(|| Arc::new([empty; SIDE * SIDE])))
    }

    /// The parts of squares that make up an area, as far as it is on the canvas.
    pub fn parts(&self, area: Area) -> impl Iterator<Item = Part> + use<> {
        let area = area.meet(&self.area());
        let side = SIDE as i32;
        let range = |from: i32, length: i32| if area.is_empty() { 0..0 } else { from / side..(from + length - 1) / side + 1 };
        let across = range(area.x, area.w);
        range(area.y, area.h).flat_map(move |y| across.clone().map(move |x| (x, y))).map(move |(x, y)| {
            let at = [x * side, y * side];
            Part { square: [x as u32, y as u32], at, area: area.meet(&Area::new(at[0], at[1], side, side)) }
        })
    }

    /// The pixel at a place; clear outside the canvas.
    pub fn get(&self, at: [i32; 2]) -> Pixel {
        if !self.area().contains(at) {
            return [0; 4];
        }
        let [x, y] = at.map(|v| v as usize);
        let square = self.square([(x / SIDE) as u32, (y / SIDE) as u32]);
        square.map_or(self.empty, |square| square[y % SIDE * SIDE + x % SIDE])
    }

    /// Changes one pixel. Nothing happens outside the canvas. For many, [`Pixels::change`] is much faster.
    pub fn set(&mut self, at: [i32; 2], pixel: Pixel) {
        if self.area().contains(at) {
            let [x, y] = at.map(|v| v as usize);
            self.square_mut([(x / SIDE) as u32, (y / SIDE) as u32])[y % SIDE * SIDE + x % SIDE] = pixel;
        }
    }

    /// Changes an area, its squares on all cores. `f` gets each square with the part of it that is in the area.
    pub fn change(&mut self, area: Area, f: impl Fn(&Part, &mut Square) + Sync) {
        self.change_where(area, |_| true, f);
    }

    /// The same for the squares of an area where something is to be done, which `is_meant` says. The others stay untouched, and
    /// empty ones empty: a thin line can lie across a large area.
    pub fn change_where(&mut self, area: Area, is_meant: impl Fn(&Part) -> bool, f: impl Fn(&Part, &mut Square) + Sync) {
        let parts: Vec<([u32; 2], Part)> = self.parts(area).filter(is_meant).map(|part| (part.square, part)).collect();
        let is_shared = parts.len() >= PARALLEL;
        self.change_squares(parts, is_shared, &mut (), || (), |_, _, square, part| f(&part, square));
    }

    /// Changes some squares, each with what `f` needs for it, on all cores when `is_shared`. `f` can keep something from one
    /// square to the next: `own`, or on all cores what `more` makes for each. Each square comes once. Those at the right and the
    /// bottom can reach past the picture, and what is there has to stay as it is.
    pub fn change_squares<J: Send, K>(
        &mut self,
        mut jobs: Vec<([u32; 2], J)>,
        is_shared: bool,
        own: &mut K,
        more: impl Fn() -> K + Sync + Send,
        f: impl Fn(&mut K, [u32; 2], &mut Square, J) + Sync,
    ) {
        if jobs.is_empty() {
            return;
        }
        let most = count(self.size);
        assert!(jobs.iter().all(|([x, y], _)| *x < most[0] && *y < most[1]), "a square outside of the picture");
        jobs.sort_by_key(|(at, _)| self.index(*at));
        assert!(jobs.windows(2).all(|two| two[0].0 != two[1].0), "a square that comes twice");
        let (places, empty): (Vec<usize>, _) = (jobs.iter().map(|(at, _)| self.index(*at)).collect(), self.empty);
        let (mut rest, mut passed) = (Arc::make_mut(&mut self.squares).as_mut_slice(), 0);
        let mut squares = Vec::with_capacity(jobs.len());
        for place in places {
            let (square, after) = rest[place - passed..].split_first_mut().expect("it was checked above");
            squares.push(square);
            (rest, passed) = (after, place + 1);
        }
        let job = |own: &mut K, ((at, job), square): (([u32; 2], J), &mut Option<Arc<Square>>)| {
            f(own, at, Arc::make_mut(square.get_or_insert_with(|| Arc::new([empty; SIDE * SIDE]))), job);
        };
        if is_shared {
            jobs.into_par_iter().zip(squares).for_each_init(more, job);
        } else {
            jobs.into_iter().zip(squares).for_each(|one| job(own, one));
        }
    }

    /// The pixels of an area, row by row. Those outside the canvas are clear.
    pub fn read(&self, area: Area) -> Vec<Pixel> {
        let mut rows = vec![[0; 4]; (area.w.max(0) * area.h.max(0)) as usize];
        for part in self.parts(area) {
            let square = self.square(part.square);
            for ([x, y], from) in part.rows() {
                let first = ((y - area.y) * area.w + x - area.x) as usize;
                let to = &mut rows[first..first + from.len()];
                match square {
                    Some(square) => to.copy_from_slice(&square[from]),
                    None => to.fill(self.empty),
                }
            }
        }
        rows
    }

    /// Puts pixels in an area, row by row. Those outside the canvas are left out.
    pub fn write(&mut self, area: Area, rows: &[Pixel]) {
        assert_eq!(rows.len(), (area.w.max(0) * area.h.max(0)) as usize, "a pixel for each place of the area");
        self.change(area, |part, square| {
            for ([x, y], to) in part.rows() {
                let first = ((y - area.y) * area.w + x - area.x) as usize;
                square[to.clone()].copy_from_slice(&rows[first..first + to.len()]);
            }
        });
        self.tidy(area);
    }

    /// An area made larger, to whole squares.
    pub(crate) fn in_squares(&self, area: Area) -> Area {
        let squares = self.parts(area).map(|part| Area::new(part.at[0], part.at[1], SIDE as i32, SIDE as i32).meet(&self.area()));
        squares.fold(Area::default(), |all, square| all.join(&square))
    }

    /// Takes the squares in an area from a picture of the same size and with the same empty squares. Those that look the same
    /// stay, so that nobody takes them for new ones.
    pub(crate) fn take_squares(&mut self, from: &Pixels, area: Area) {
        debug_assert_eq!((self.size, self.empty), (from.size, from.empty));
        let index = |part: Part| self.index(part.square);
        let new: Vec<usize> = self.parts(area).map(index).filter(|k| self.squares[*k] != from.squares[*k]).collect();
        if !new.is_empty() {
            let squares = Arc::make_mut(&mut self.squares);
            new.into_iter().for_each(|k| squares[k].clone_from(&from.squares[k]));
        }
    }

    /// Lets go of the squares in an area where nothing is left. Call it when a stroke is over.
    pub fn tidy(&mut self, area: Area) {
        let is_bare = |part: &Part| self.square(part.square).is_some_and(|square| square.iter().all(|pixel| *pixel == self.empty));
        let bare: Vec<usize> = self.parts(area).filter(is_bare).map(|part| self.index(part.square)).collect();
        if !bare.is_empty() {
            let squares = Arc::make_mut(&mut self.squares);
            bare.into_iter().for_each(|index| squares[index] = None);
        }
    }

    /// The squares that are not those of `other`, each as a part of the canvas. It does not look at the pixels: squares that
    /// were made apart count, also when they look the same. All of them when the sizes differ.
    pub fn changed_since(&self, other: &Pixels) -> Vec<Part> {
        let is_other = self.size != other.size || self.empty != other.empty;
        if !is_other && Arc::ptr_eq(&self.squares, &other.squares) {
            return vec![];
        }
        self.parts(self.area())
            .filter(|part| {
                let index = self.index(part.square);
                is_other || !is_same_square(&self.squares[index], &other.squares[index])
            })
            .collect()
    }

    /// The smallest area with every square in it that is not empty, in whole squares. Empty when there is none.
    pub fn used(&self) -> Area {
        let parts = self.parts(self.area()).filter(|part| self.square(part.square).is_some());
        parts.fold(Area::default(), |all, part| all.join(&part.area))
    }

    /// The smallest area with every pixel in it that is not all clear. Empty when there is none.
    pub fn drawn(&self) -> Area {
        if self.empty[3] > 0 {
            return self.area();
        }
        self.parts(self.area()).fold(Area::default(), |all, part| {
            let Some(square) = self.square(part.square) else { return all };
            part.rows().fold(all, |all, ([x, y], row)| {
                let row = &square[row];
                let Some(first) = row.iter().position(|pixel| pixel[3] > 0) else { return all };
                let last = row.iter().rposition(|pixel| pixel[3] > 0).unwrap_or(first);
                all.join(&Area::new(x + first as i32, y, (last - first) as i32 + 1, 1))
            })
        })
    }

    /// Changes every pixel by itself, asking once for the same pixel in each square. Squares that stay the same are shared.
    pub fn map(&self, f: impl Fn(Pixel) -> Pixel + Sync) -> Pixels {
        let mut out = Pixels { empty: f(self.empty), ..self.clone() };
        // A square that is not there changes with `empty`, and so does what is past the edge.
        out.map_places(self.area(), |_| std::iter::once(0..SIDE * SIDE).collect(), f);
        out
    }

    /// The same for an area only. Squares that are not there stay so.
    pub fn map_in(&mut self, area: Area, f: impl Fn(Pixel) -> Pixel + Sync) {
        self.map_places(area, |part| part.rows().map(|(_, row)| row).collect(), f);
    }

    /// The same for the places of each square in an area that `places` gives.
    fn map_places(&mut self, area: Area, places: impl Fn(Part) -> Vec<Range<usize>> + Sync, f: impl Fn(Pixel) -> Pixel + Sync) {
        let parts: Vec<Part> = self.parts(area).filter(|part| self.square(part.square).is_some()).collect();
        let changed: Vec<(usize, Option<Arc<Square>>)> = parts
            .into_par_iter()
            .filter_map(|part| {
                let old = self.square(part.square)?;
                let mut known: HashMap<Pixel, Pixel> = HashMap::new();
                // Pixels beside each other are mostly the same.
                let mut last = (self.empty, f(self.empty));
                let mut new: Option<Arc<Square>> = None;
                let index = self.index(part.square);
                for place in places(part).into_iter().flatten() {
                    let pixel = old[place];
                    if pixel != last.0 {
                        last = (pixel, *known.entry(pixel).or_insert_with(|| f(pixel)));
                    }
                    if pixel != last.1 {
                        Arc::make_mut(new.get_or_insert_with(|| Arc::new(*old)))[place] = last.1;
                    }
                }
                Some((index, Some(new?)))
            })
            .collect();
        if !changed.is_empty() {
            let squares = Arc::make_mut(&mut self.squares);
            changed.into_iter().for_each(|(index, square)| squares[index] = square);
        }
    }

    /// Every pixel it has that is not all clear, with how many there are of each.
    pub fn used_pixels(&self) -> HashMap<Pixel, usize> {
        let mut used: HashMap<Pixel, usize> = HashMap::new();
        for part in self.parts(self.area()) {
            match self.square(part.square) {
                Some(square) => part.rows().flat_map(|(_, row)| &square[row]).for_each(|pixel| *used.entry(*pixel).or_default() += 1),
                None => *used.entry(self.empty).or_default() += (part.area.w * part.area.h) as usize,
            }
        }
        used.retain(|pixel, _| pixel[3] > 0);
        used
    }

    /// The memory it takes, in bytes, without the squares that `other` has too.
    pub fn bytes_beside(&self, other: Option<&Pixels>) -> usize {
        let other = other.filter(|other| other.squares.len() == self.squares.len());
        let is_own = |(index, square): &(usize, &Option<Arc<Square>>)| {
            square.is_some() && other.is_none_or(|other| !is_same_square(square, &other.squares[*index]))
        };
        self.squares.iter().enumerate().filter(is_own).count() * size_of::<Square>()
    }
}

/// Fewer squares than this are changed on one core: handing them out costs more.
const PARALLEL: usize = 16;

/// How many squares a canvas of this size has across and down.
fn count(size: [u32; 2]) -> [u32; 2] {
    size.map(|v| v.div_ceil(SIDE as u32))
}

/// Whether two are one and the same in memory, or both empty.
fn is_same_square(a: &Option<Arc<Square>>, b: &Option<Arc<Square>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}

/// Whether they look the same.
impl PartialEq for Pixels {
    fn eq(&self, other: &Pixels) -> bool {
        let same = |part: Part| {
            let one = |pixels: &Pixels| pixels.square(part.square).copied().unwrap_or([pixels.empty; SIDE * SIDE]);
            part.rows().all(|(_, row)| one(self)[row.clone()] == one(other)[row])
        };
        self.size == other.size && self.changed_since(other).into_iter().all(same)
    }
}

/// Only what it is, not its pixels: there are too many.
impl std::fmt::Debug for Pixels {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Pixels({} x {}, {} squares)", self.size[0], self.size[1], self.squares.iter().flatten().count())
    }
}
