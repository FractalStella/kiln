//! All that is in the file of a drawing.

use std::collections::BTreeMap;
use std::sync::Arc;

use kiln_documents::entries::Entries;
use kiln_layers::Layers;
use kiln_nodes::board::{Board, Canvas};
use kiln_nodes::id::Id;
use kiln_paint_nodes::kinds;
use serde_json::{Map, Value};

/// A drawing. A copy costs almost nothing, as the copies share their pixels: that is how one is saved while the user goes on.
#[derive(Clone, Debug)]
pub struct Drawing {
    /// What stands on its board: the names and places of its canvases, its nodes, groups and comments. What a canvas has that
    /// Paint does not use yet, such as its guides, is in `Canvas::other`, as it is in the file.
    pub board: Board,
    /// The layers of each canvas on the board.
    pub canvases: BTreeMap<Id, Layers>,
    /// The canvas that stands for the whole file.
    pub main: Option<Id>,
    /// The colours that everyone who works on it shares.
    pub palette: Vec<[u8; 3]>,
    /// The fields that Paint does not use yet, and those of a newer Kiln, as they are in the file.
    pub other: Map<String, Value>,
    /// What else is in the file, such as the pictures of something that Paint does not use yet.
    pub files: Arc<Entries>,
}

/// How the canvases of a drawing are laid out, the same for everyone who works on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    /// How many pixels the lines of the layout grid are apart.
    pub grid_step: u32,
    /// What is cut off at every edge of a printed page, and how far from there on nothing important should stand.
    pub bleed_mm: f32,
    pub margin_mm: f32,
    /// Every pixel shows as a square at any zoom.
    pub hard_pixels: bool,
}

impl Default for Layout {
    fn default() -> Layout {
        Layout { grid_step: 32, bleed_mm: 3.0, margin_mm: 5.0, hard_pixels: false }
    }
}

impl Drawing {
    pub fn layout(&self) -> Layout {
        let usual = Layout::default();
        let amount = |key: &str, usual: f32| self.other.get(key).and_then(Value::as_f64).map_or(usual, |value| value as f32);
        Layout {
            grid_step: self.other.get("grid_step").and_then(Value::as_u64).map_or(usual.grid_step, |step| step as u32),
            bleed_mm: amount("bleed_mm", usual.bleed_mm),
            margin_mm: amount("margin_mm", usual.margin_mm),
            hard_pixels: self.other.get("hard_pixels").and_then(Value::as_bool).unwrap_or_default(),
        }
    }

    /// Keeps it. As in the file, what is usual is left out.
    pub fn set_layout(&mut self, layout: Layout) {
        let usual = Layout::default();
        // The shortest way to write it, or 6.1 would be 6.0999999 in the file.
        let amount = |value: f32| value.to_string().parse::<f64>().unwrap_or_default().into();
        let all: [(&str, Value, bool); 4] = [
            ("grid_step", layout.grid_step.into(), layout.grid_step == usual.grid_step),
            ("bleed_mm", amount(layout.bleed_mm), layout.bleed_mm == usual.bleed_mm),
            ("margin_mm", amount(layout.margin_mm), layout.margin_mm == usual.margin_mm),
            ("hard_pixels", layout.hard_pixels.into(), layout.hard_pixels == usual.hard_pixels),
        ];
        for (key, value, is_usual) in all {
            if is_usual {
                self.other.remove(key);
            } else {
                self.other.insert(key.into(), value);
            }
        }
    }

    /// One without a canvas.
    pub fn empty(id: Id) -> Drawing {
        let board = Board::new(id, kinds());
        Drawing { board, canvases: BTreeMap::new(), main: None, palette: vec![], other: Map::new(), files: Arc::default() }
    }

    /// A new one with a canvas of these layers. Gives the canvas too.
    pub fn new(name: &str, layers: Layers) -> (Drawing, Id) {
        let mut drawing = Drawing::empty(Id::random());
        let canvas = drawing.add(name, [0, 0], layers);
        drawing.main = Some(canvas);
        (drawing, canvas)
    }

    /// Adds a canvas at a place of the board.
    pub fn add(&mut self, name: &str, at: [i32; 2], layers: Layers) -> Id {
        let id = Id::random();
        self.board.canvases.insert(id, Canvas { name: name.into(), at, ..Canvas::default() });
        self.canvases.insert(id, layers);
        id
    }
}

/// Whether both would be the same file.
impl PartialEq for Drawing {
    fn eq(&self, other: &Drawing) -> bool {
        let board = |drawing: &Drawing| {
            // The name is that of the file.
            let Board { id, name: _, kinds: _, canvases, nodes, comments, groups, documents } = drawing.board.clone();
            (id, canvases, nodes, comments, groups, documents)
        };
        (self.main, &self.palette, &self.other, &self.files) == (other.main, &other.palette, &other.other, &other.files)
            && board(self) == board(other)
            && self.canvases == other.canvases
    }
}
