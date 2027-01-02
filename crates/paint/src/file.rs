//! The file of a drawing: a document of Kiln with a text, and a picture for each layer and each mask.
//!
//! ```text
//! drawing.json              the canvases, layers, nodes and all else
//! pixels/<canvas>/<layer>   a PNG. A layer that is one colour everywhere has none
//! mask/<canvas>/<layer>     the same for its mask
//! ```
//! Anything else in it belongs to a later step or a newer Kiln, and is saved again as it was.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Result;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use image::ExtendedColorType;
use kiln_documents::document::{self, Document, Missing};
use kiln_documents::entries::Entries;
use kiln_documents::pieces::damaged;
use kiln_layers::{Kind, Layer, Pixels};
use kiln_nodes::fields::Wrong;
use kiln_nodes::id::Id;
use kiln_pictures::{open::decode_rgba, save::png};
use rayon::iter::Either;
use rayon::prelude::*;
use semver::Version;
use serde_json::{Map, Value};

use crate::drawing::Drawing;
use crate::layer::{Pictures, Seen, mask_of, picture_of};
use crate::text;
pub use crate::text::Read;

/// The kind of document that it is.
pub const KIND: &str = "paint";
/// What its files end with.
pub const EXTENSION: &str = "kpaint";
const TEXT: &str = "drawing.json";
/// The starts of the names of pictures: see `picture_of` and `mask_of`.
const PICTURES: [&str; 2] = ["pixels/", "mask/"];

/// Pictures with their PNGs, by the names of their entries.
type Encoded = BTreeMap<String, (Pixels, Arc<Vec<u8>>)>;

/// The pictures of a drawing as they were last saved or opened, so that only those that changed are made into PNGs again. Keep
/// one beside each open drawing.
#[derive(Default)]
pub struct Saved(Mutex<Encoded>);

impl Saved {
    /// The PNG of a picture that did not change.
    fn get(&self, entry: &str, pixels: &Pixels) -> Option<Arc<Vec<u8>>> {
        let all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.get(entry).filter(|(saved, _)| pixels.changed_since(saved).is_empty()).map(|(_, png)| png.clone())
    }

    fn set(&self, all: Encoded) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = all;
    }
}

/// Makes the entries of a file. Fails when they would not open again as the same drawing: then the old file has to stay.
pub fn to_entries(drawing: &Drawing, saved: &Saved) -> Result<Entries> {
    let drawing = &text::tidy(drawing);
    let (file, pictures) = text::write(drawing);
    check(drawing, &file, &pictures)?;
    let encode = |(entry, pixels): (String, Pixels)| -> Result<_> {
        let bytes = match saved.get(&entry, &pixels) {
            Some(bytes) => bytes,
            None => {
                let [w, h] = pixels.size();
                let rows = pixels.read(pixels.area());
                Arc::new(png(w, h, rows.as_flattened(), ExtendedColorType::Rgba8).map_err(std::io::Error::other)?)
            }
        };
        Ok((entry, (pixels, bytes)))
    };
    let encoded: Encoded = pictures.into_par_iter().map(encode).collect::<Result<_>>()?;
    let mut entries = drawing.files.as_ref().clone();
    entries.add_json(TEXT, &file)?;
    encoded.iter().for_each(|(entry, (_, bytes))| entries.add(entry, bytes.as_ref().clone()));
    saved.set(encoded);
    Ok(entries)
}

/// Reads the text back before it is saved.
fn check(drawing: &Drawing, file: &Map<String, Value>, pictures: &Pictures) -> Result<()> {
    let refuse = |why: String| damaged(format!("it would not open again as it is now, so the file from before was left alone ({why})"));
    let read = text::read(file.clone(), Seen::All(pictures)).map_err(refuse)?;
    if let Some(wrong) = read.wrongs.iter().chain(&read.mended).next() {
        return Err(refuse(wrong.to_string()));
    }
    let again = Drawing { files: drawing.files.clone(), ..read.drawing };
    if again == *drawing { Ok(()) } else { Err(refuse("something in it reads back differently".into())) }
}

/// The text of a drawing. With an id, it is that of another drawing, as a copy of a file has to be.
fn text_of(entries: &Entries, id: Option<Id>) -> Result<Map<String, Value>> {
    let file: Value = entries.json(TEXT)?.ok_or_else(|| damaged("it has no drawing in it"))?;
    let Value::Object(mut file) = file else { return Err(damaged("its drawing cannot be read")) };
    if let Some(id) = id {
        file.insert("id".into(), id.to_string().into());
    }
    Ok(file)
}

/// Reads the text alone, which takes no time: the layers have no pixels then. What is wrong with the pictures is not told.
pub fn look(entries: &Entries, id: Option<Id>) -> Result<Read> {
    text::read(text_of(entries, id)?, Seen::Nobody).map_err(damaged)
}

/// Reads the entries of a file, as another drawing when there is an id. Fails only when nothing can be made of them.
pub fn from_entries(mut entries: Entries, id: Option<Id>, saved: &Saved) -> Result<Read> {
    let file = text_of(&entries, id)?;
    entries.0.remove(TEXT);
    let (pictures, mut files): (BTreeMap<_, _>, BTreeMap<_, _>) =
        entries.0.into_iter().partition(|(entry, _)| PICTURES.iter().any(|start| entry.starts_with(start)));
    let decode = |(entry, bytes): (String, Vec<u8>)| {
        let rows = decode_rgba(&bytes);
        let pixels = rows.and_then(|(w, h, rows)| Some(Pixels::from_rows([w, h], rows.as_chunks().0)?.packed()));
        match pixels {
            Some(pixels) => Either::Left((entry, (pixels, Arc::new(bytes)))),
            // It is missing for its layer, which tells it.
            None => Either::Right((entry, bytes)),
        }
    };
    let (mut decoded, unread): (Encoded, BTreeMap<_, _>) = pictures.into_par_iter().partition_map(decode);
    let pictures = decoded.iter().map(|(entry, (pixels, _))| (entry.clone(), pixels.clone())).collect();
    let mut read = text::read(file, Seen::All(&pictures)).map_err(damaged)?;
    // Those that no layer here has can be of something that only a newer Kiln knows.
    let owned = owned(&read.drawing);
    files.extend(unread.into_iter().filter(|(entry, _)| !owned.contains(entry)));
    let loose = decoded.extract_if(.., |entry, _| !owned.contains(entry));
    files.extend(loose.map(|(entry, (_, bytes))| (entry, Arc::unwrap_or_clone(bytes))));
    read.drawing.files = Arc::new(Entries(files));
    saved.set(decoded);
    Ok(read)
}

/// The pictures that the layers of a drawing say they have. Not those of a kind that this Kiln does not know and could not read.
fn owned(drawing: &Drawing) -> BTreeSet<String> {
    let of_layer = |canvas: Id, layer: &Layer| {
        let is_nothing = match &layer.kind {
            Kind::Unknown(_, pixels) => *pixels == Pixels::new(pixels.size()),
            Kind::Received(_) => true,
            _ => false,
        };
        [(!is_nothing).then(|| picture_of(canvas, layer.id)), layer.mask.as_ref().map(|_| mask_of(canvas, layer.id))]
    };
    let all = drawing.canvases.iter().flat_map(|(canvas, layers)| layers.list().iter().flat_map(|layer| of_layer(*canvas, layer)));
    all.flatten().collect()
}

/// Opens a drawing. What in it is wrong is told, and the user is asked before the file is saved over.
pub fn open(path: &Path, saved: &Saved) -> Result<Read> {
    let opened = document::open(path)?;
    if opened.document.kind != KIND {
        return Err(damaged("it is no drawing"));
    }
    let mut read = from_entries(opened.document.entries, None, saved)?;
    let lost: Vec<Wrong> = opened.missing.iter().filter_map(|missing| lost(&read.drawing, missing)).collect();
    read.wrongs.extend(lost);
    Ok(read)
}

/// Says that a part of a picture is gone. None for one that is gone as a whole: its layer told that already.
fn lost(drawing: &Drawing, Missing { entry, pieces }: &Missing) -> Option<Wrong> {
    if *pieces == 0 {
        return None;
    }
    let owner = drawing.canvases.iter().find_map(|(canvas, layers)| {
        layers.list().iter().find(|layer| [picture_of(*canvas, layer.id), mask_of(*canvas, layer.id)].contains(entry))
    });
    let says = format!("{} of its picture could not be found. They show as a checkerboard", kiln_base::text::count(*pieces, "square"));
    Some(Wrong { at: owner.map_or_else(|| entry.clone(), |layer| layer.name.clone()), says })
}

/// Saves a drawing, in the form that fits the place. `version` is that of this Kiln.
pub fn save(path: &Path, drawing: &Drawing, saved: &Saved, version: &Version) -> Result<()> {
    document::save(path, &Document { kind: KIND.into(), kiln_version: version.clone(), entries: to_entries(drawing, saved)? })
}
