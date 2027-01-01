//! What the copies of one stroke share.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use kiln_layers::Pixels;
use rayon::prelude::*;

use super::brings::{Block, Brought};
use super::cells::{Grid, Tile, new_tile};
use super::show::write_tiles;
use super::tiles::{Span, overlap, union};
use crate::copied::drop_spares;
use crate::filter::Whole;

/// What the copies of one stroke share, such as mirrored ones: one random seed, so they match, and one
/// map of touched pixels, so where copies overlap they paint as one stroke and redrawing one never undoes another.
#[derive(Clone)]
pub struct Group(Arc<Mutex<Shared>>);

impl Group {
    /// One with a seed that no other stroke has.
    pub fn new() -> Group {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        Group::seeded(NEXT.fetch_add(1, Ordering::Relaxed))
    }

    /// One whose chance always falls the same way, so that a stroke can be drawn again.
    pub fn seeded(seed: u32) -> Group {
        let shared = Shared {
            seed,
            cells: Grid::default(),
            laid: vec![],
            tail: None,
            left: None,
            spare: vec![],
            brought: HashMap::new(),
            whole: None,
        };
        Group(Arc::new(Mutex::new(shared)))
    }

    /// What picks its random numbers.
    pub(super) fn seed(&self) -> u32 {
        self.with(|g| g.seed)
    }

    /// Does something with what the copies share. It stays locked while the work runs on all cores, so strokes must not be
    /// drawn from inside a job of rayon: it could wait for itself.
    pub(super) fn with<R>(&self, f: impl FnOnce(&mut Shared) -> R) -> R {
        let mut g = self.0.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut g)
    }
}

impl Default for Group {
    fn default() -> Self {
        Group::new()
    }
}

/// What is in a group.
pub(super) struct Shared {
    pub(super) seed: u32,
    pub(super) cells: Grid,
    /// Where stamps were laid that the picture does not show yet (`Stroke::show_laid`).
    pub(super) laid: Vec<Span>,
    pub(super) tail: Option<Tail>,
    /// Where tails were that are taken out again. They can leave squares of the picture with nothing in them.
    pub(super) left: Option<Span>,
    /// Tiles taken out of the paint, to copy into again: new memory for every frame's tail is what costs.
    pub(super) spare: Vec<Tile>,
    /// What a copying, blurring or filtering brush brings in, worked out once per block (`Brings`).
    pub(super) brought: HashMap<Block, Brought>,
    /// What a filter brush's filter needs to know of the whole picture, from before the stroke.
    pub(super) whole: Option<Arc<Whole>>,
}

impl Drop for Shared {
    fn drop(&mut self) {
        drop_spares();
    }
}

impl Shared {
    /// Copies `tiles` before a tail is laid on them. The tail of a mirrored copy may lie on another's: what was there
    /// before both is what counts.
    pub(super) fn keep(&mut self, mut tiles: Vec<usize>) {
        let Some(tail) = &mut self.tail else { return };
        tiles.sort_unstable();
        tiles.dedup();
        tiles.retain(|t| !tail.kept.contains_key(t));
        let used: Vec<_> = tiles.iter().map(|t| self.cells.tiles[*t].as_ref().map(|_| self.spare.pop().unwrap_or_else(new_tile))).collect();
        let cells = &self.cells;
        tail.kept.par_extend(tiles.into_par_iter().zip(used).map(|(t, copy)| {
            let copy = copy.zip(cells.tiles[t].as_ref()).map(|(mut copy, tile)| {
                copy.copy_from_slice(tile);
                copy
            });
            (t, copy)
        }));
    }

    /// Takes the tails out again, before anything else is laid or the paint is read. A pixel only they reached goes
    /// back to the picture at once and is forgotten, as wet edges run into every pixel the stroke knows.
    pub(super) fn drop_tail(&mut self, c: &mut Pixels) {
        let Some(tail) = self.tail.take() else { return };
        let mut with: HashMap<usize, Tile> = Default::default();
        for (t, kept) in tail.kept {
            with.extend(std::mem::replace(&mut self.cells.tiles[t], kept).map(|tile| (t, tile)));
        }
        let cells = &self.cells;
        let all = tail.at.iter().copied().reduce(union);
        let parts = with.keys().filter_map(|t| Some((*t, overlap(cells.tile_area(*t), all?)?))).collect();
        write_tiles(
            c,
            parts,
            &mut (),
            || (),
            |_, t, square| {
                let kept = cells.tiles[t].as_ref();
                square.each(|x, y, pixel| {
                    let i = cells.place(x, y);
                    if let (Some(cell), None) = (with[&t][i], kept.and_then(|k| k[i])) {
                        *pixel = cell.base;
                    }
                });
            },
        );
        // No more than one tail's tiles are kept to use again.
        self.spare = with.into_values().collect();
        self.cells.bounds = tail.bounds;
        self.left = [self.left, all].into_iter().flatten().reduce(union);
        self.laid.extend(tail.at);
    }
}

/// The tails of a stroke's copies shown last (`Stroke::lay_tail`), so they can be taken out again.
pub(super) struct Tail {
    /// The tiles under them, as they were without them.
    pub(super) kept: HashMap<usize, Option<Tile>>,
    pub(super) bounds: Option<Span>,
    pub(super) at: Vec<Span>,
}
