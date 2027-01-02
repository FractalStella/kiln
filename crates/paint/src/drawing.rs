//! All that is in the file of a drawing.

use std::collections::BTreeMap;
use std::sync::Arc;

use kiln_documents::entries::Entries;
use kiln_layers::Layers;
use kiln_nodes::board::{Board, Canvas};
use kiln_nodes::id::Id;
use kiln_nodes::kind::Kinds;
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

/// Paint's kinds of nodes. Its own come with step 6 of the rework; until then those of a file are kept as they are.
fn kinds() -> Arc<Kinds> {
    Arc::new(Kinds::new(&[], &[]))
}

impl Drawing {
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
