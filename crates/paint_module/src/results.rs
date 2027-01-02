//! What the canvases of a drawing were given by others, kept on this computer in `.kiln/cache/`. So a drawing that is opened
//! again shows all of it at once. Without these files it is only made again.
use crate::files::Work;
use kiln_base::files::{has_ext, save_file};
use kiln_layers::{Kind, Layer, Pixels};
use kiln_nodes::board::{Board, Item};
use kiln_nodes::id::Id;
use kiln_nodes::wires::{From, Took};
use kiln_pictures::{open::decode_rgba, save::png_small};
use kiln_window::{Loaded, Results};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Error, Result};
use std::path::Path;
use std::sync::{Mutex, PoisonError};

pub(crate) const RESULTS: Results = Results { keep, recall, take_in };

/// The pictures that are in the files now, by canvas and layer: only one that changed is written.
pub(crate) type Kept = Mutex<BTreeMap<(Id, Id), Pixels>>;

const PNG: &str = "png";

fn file_name(canvas: Id, layer: Id) -> String {
    format!("{canvas}-{layer}.{PNG}")
}

fn keep(loaded: &Loaded, folder: &Path) -> Result<()> {
    let Work { drawing, kept, .. } = loaded.downcast_ref().ok_or_else(|| Error::other("this is no drawing"))?;
    let mut kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
    let mut used = BTreeMap::new();
    for (canvas, layers) in &drawing.canvases {
        for layer in layers.list() {
            if let Kind::Received(received) = &layer.kind {
                used.insert((*canvas, layer.id), received.source());
            }
        }
    }
    for (place, pixels) in used.iter().filter_map(|(place, pixels)| Some((*place, (*pixels)?))) {
        if kept.get(&place).is_some_and(|before| before == pixels) {
            continue;
        }
        let [w, h] = pixels.size();
        let png = png_small(w, h, pixels.read(pixels.area()).as_flattened()).map_err(Error::other)?;
        fs::create_dir_all(folder)?;
        save_file(folder.join(file_name(place.0, place.1)), png)?;
        kept.insert(place, pixels.clone());
    }
    kept.retain(|place, _| used.contains_key(place));
    let names: BTreeSet<String> = used.keys().map(|(canvas, layer)| file_name(*canvas, *layer)).collect();
    let files = fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
    for file in files.filter(|file| has_ext(file, &[PNG])) {
        if !file.file_name().is_some_and(|name| names.contains(name.to_string_lossy().as_ref())) {
            fs::remove_file(file)?;
        }
    }
    Ok(())
}

fn recall(loaded: &mut Loaded, folder: &Path) {
    let Some(Work { drawing, kept, .. }) = loaded.downcast_mut() else { return };
    let mut kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
    for (canvas, layers) in &mut drawing.canvases {
        let received: Vec<Id> =
            layers.list().iter().filter(|layer| matches!(layer.kind, Kind::Received(_))).map(|layer| layer.id).collect();
        for layer in received {
            // One that cannot be read is made again.
            let read = fs::read(folder.join(file_name(*canvas, layer))).ok().and_then(|png| decode_rgba(&png));
            let Some(pixels) = read.and_then(|(w, h, rgba)| Pixels::from_rows([w, h], rgba.as_chunks().0)) else { continue };
            kept.insert((*canvas, layer), pixels.clone());
            layers.receive(layer, Some(pixels), None);
        }
    }
}

fn take_in(loaded: &mut Loaded, board: &Board) -> usize {
    let Some(Work { drawing, .. }) = loaded.downcast_mut() else { return 0 };
    let mut missing = 0;
    for layers in drawing.canvases.values_mut() {
        // The colours that a palette brought stay as its own.
        layers.palette.take_if(|palette| needs_others(board, &palette.from, &mut BTreeSet::new()));
        // Where no picture came yet the layer stays as it is, and says that its source is missing: not an empty one of its own.
        // The settings of a correction are in the file.
        let is_there = |layer: &Layer| match &layer.kind {
            Kind::Received(received) => received.source().is_some(),
            kind => matches!(kind, Kind::Correction(_)),
        };
        let is_outside = |layer: &Layer| layer.from.as_ref().is_some_and(|from| needs_others(board, from, &mut BTreeSet::new()));
        let (there, gone): (Vec<&Layer>, Vec<&Layer>) =
            layers.list().iter().filter(|layer| is_outside(layer)).partition(|layer| is_there(layer));
        missing += gone.len();
        let there: Vec<Id> = there.iter().map(|layer| layer.id).collect();
        there.into_iter().for_each(|id| _ = layers.to_paint(id));
    }
    missing
}

/// Whether it comes from another document, if need be through nodes of this one. What a canvas gives is its own. `seen` are
/// the nodes that were looked at.
fn needs_others(board: &Board, from: &From, seen: &mut BTreeSet<Id>) -> bool {
    if from.place.document != board.id {
        return true;
    }
    let Item::Node(id) = from.place.item else { return false };
    let Some(node) = board.nodes.get(&id).filter(|_| seen.insert(id)) else { return false };
    node.takes.values().any(|took| match took {
        Took::One(from) => needs_others(board, from, seen),
        Took::Many(all) => all.iter().any(|(_, from)| needs_others(board, from, seen)),
    })
}
