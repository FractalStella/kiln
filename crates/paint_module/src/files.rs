//! What Kiln's window does with the files of drawings, on threads.
use crate::results::Kept;
use kiln_documents::entries::Entries;
use kiln_layers::{Area, Layers, Made};
use kiln_nodes::board::Board;
use kiln_nodes::id::Id;
use kiln_paint::Drawing;
use kiln_paint::file::{self, Saved};
use kiln_pictures::small::small;
use kiln_window::{Loaded, Look, Opened, Picture};
use std::io::{Error, Result};
use std::sync::Arc;

/// A drawing with what is known of its file. It goes between the module and the threads.
pub(crate) struct Work {
    /// Its board is the one in Kiln, and not this one, once it is open.
    pub drawing: Drawing,
    pub saved: Arc<Saved>,
    /// What of others is kept beside it.
    pub kept: Arc<Kept>,
}

/// Reads the text alone: no pixels, so that a project with many drawings opens at once.
pub(crate) fn look(id: Option<Id>, entries: &Entries) -> Result<Look> {
    let read = file::look(entries, id)?;
    let work = Work { saved: Arc::default(), kept: Arc::default(), drawing: read.drawing };
    let board = work.drawing.board.clone();
    Ok(Look { board, light: Box::new(work), wrongs: read.wrongs, mended: read.mended, kept: read.kept })
}

pub(crate) fn load(id: Id, entries: Entries) -> Result<Opened> {
    // What is wrong in the text was told when it was looked at.
    let told = file::look(&entries, Some(id))?.wrongs.len();
    let saved = Arc::new(Saved::default());
    let mut read = file::from_entries(entries, Some(id), &saved)?;
    let wrongs = if read.wrongs.len() > told { std::mem::take(&mut read.wrongs) } else { vec![] };
    Ok((Box::new(Work { drawing: read.drawing, saved, kept: Arc::default() }), wrongs))
}

pub(crate) fn write(loaded: &Loaded, board: &Board) -> Result<Entries> {
    let Work { drawing, saved, .. } = loaded.downcast_ref().ok_or_else(|| Error::other("this is no drawing"))?;
    let mut drawing = Drawing { board: board.clone(), ..drawing.clone() };
    drawing.canvases.retain(|id, _| board.canvases.contains_key(id));
    drawing.main = drawing.main.filter(|main| board.canvases.contains_key(main));
    file::to_entries(&drawing, saved)
}

/// Draws a canvas, each pixel of the small picture the mean of those that it stands for.
pub(crate) fn picture(loaded: &Loaded, _: &Board, canvas: Id, most: u32) -> Option<Picture> {
    let layers: &Layers = loaded.downcast_ref::<Work>()?.drawing.canvases.get(&canvas)?;
    let size = layers.size();
    let mixed = layers.picture(&mut Made::default(), None).read(Area::whole(size));
    let (size, pixels) = small(size, &mixed, most);
    Some(Picture { size, rgba: pixels.into_flattened() })
}
