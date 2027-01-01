//! The big canvas of a project, in `project.kgrid`: the modules that were added, where each document stands, the groups and
//! the comments. It is a board like that of a document, whose id is the one of the project.

use std::fs;
use std::io::{ErrorKind, Result};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use kiln_base::files::save_file;
use kiln_documents::document::Document;
use kiln_documents::document_text::to_text;
use kiln_documents::entries::Entries;
use kiln_documents::pieces::damaged;
use kiln_project::project::Project;
use semver::Version;
use serde_json::{Map, Value};

use crate::board::Board;
use crate::fields::Wrong;
use crate::id::Id;
use crate::kind::Kinds;
use crate::save::{self, reads_back};

/// The file, in the folder of the project.
pub const FILE: &str = "project.kgrid";
/// What its first line says it is. No module has this name.
pub const KIND: &str = "grid";
/// The version of the format.
const FORMAT: u64 = 1;
/// The first fields: what the file is, and who saved it.
const HEADER: [&str; 3] = ["kiln", "format", "kiln_version"];
/// The fields that hold the board.
const LISTS: [&str; 5] = ["canvases", "nodes", "comments", "groups", "documents"];
/// When it is saved often, it gets one safety copy in this time.
const COPY_EVERY: Duration = Duration::from_secs(10 * 60);
/// Its entry in a safety copy.
const ENTRY: &str = "grid.json";

/// The big canvas, as it was read.
#[derive(Debug)]
pub struct Grid {
    pub board: Board,
    /// Fields that a newer Kiln wrote.
    pub other: Map<String, Value>,
    /// What could not be used. The user is told, and the old file is kept before this one is saved over it.
    pub wrongs: Vec<Wrong>,
    /// What was mended without losing anything.
    pub mended: Vec<Wrong>,
}

impl Grid {
    /// One with nothing on it, for this project.
    pub fn empty(id: Id) -> Grid {
        Grid { board: Board::new(id, no_kinds()), other: Map::new(), wrongs: vec![], mended: vec![] }
    }

    /// Reads what [`to_document`] made.
    pub fn from_document(id: Id, document: &Document) -> Result<Grid> {
        let bytes = document.entries.0.get(ENTRY).ok_or_else(|| damaged("it has no grid"))?;
        read_text(id, bytes)
    }
}

/// Only documents, groups and comments stand on it: it has no nodes of its own.
fn no_kinds() -> Arc<Kinds> {
    Arc::new(Kinds::new(&[], &[]))
}

/// Where the file of a project is.
pub fn file_of(project: &Project) -> PathBuf {
    project.folder.join(FILE)
}

/// Reads the big canvas of a project. A file that is damaged gives what can be read of it, and one that is not there an
/// empty canvas. It fails when a newer Kiln saved it in another way: that must not be saved over.
pub fn read(file: &Path, id: Id) -> Result<Grid> {
    match fs::read(file) {
        Ok(bytes) => read_text(id, &bytes),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Grid::empty(id)),
        Err(e) => Err(e),
    }
}

fn read_text(id: Id, bytes: &[u8]) -> Result<Grid> {
    let mut file = match serde_json::from_slice::<Value>(bytes) {
        Ok(Value::Object(file)) => file,
        read => {
            let why = read.err().map_or("it is no list of fields".into(), |e| e.to_string());
            let says = format!("It cannot be read ({why}). Your drawings are all there, without their places, groups and comments");
            return Ok(Grid { wrongs: vec![Wrong { at: FILE.into(), says }], ..Grid::empty(id) });
        }
    };
    if file.get("kiln").and_then(Value::as_str) != Some(KIND) {
        return Err(damaged("project.kgrid does not say that it is a big canvas. Kiln leaves it alone"));
    }
    // Only Kiln writes it, so anything but a whole number is of a newer one.
    if file.get("format").and_then(Value::as_u64).is_none_or(|format| format > FORMAT) {
        return Err(damaged("a newer Kiln saved its big canvas, in a way that this one cannot read. Update Kiln first"));
    }
    HEADER.iter().for_each(|key| _ = file.shift_remove(*key));
    let save::Read { board, wrongs, mended } = save::read(id, no_kinds(), &file);
    file.retain(|key, _| !LISTS.contains(&key.as_str()));
    Ok(Grid { board, other: file, wrongs, mended })
}

/// The text of the file. Fails when it does not read back as the same canvas: then the old file has to stay.
fn text_of(board: &Board, other: &Map<String, Value>, kiln: &Version) -> Result<String> {
    let lists = save::write(board);
    if !reads_back(board, &lists) {
        return Err(damaged("it would not open again as it is now, so the file from before was left alone"));
    }
    let mut file =
        Map::from_iter([("kiln".into(), KIND.into()), ("format".into(), FORMAT.into()), ("kiln_version".into(), kiln.to_string().into())]);
    file.extend(lists);
    file.extend(other.clone());
    Ok(to_text(&file.into()))
}

/// Saves the big canvas of a project, with a safety copy of the file that it replaces.
pub fn write(project: &Project, board: &Board, other: &Map<String, Value>, kiln: &Version) -> Result<()> {
    let text = text_of(board, other, kiln)?;
    let file = file_of(project);
    // Saving matters more than the copy, so a copy that fails does not stop it.
    let _ = project.back_up_every(COPY_EVERY, "project", &file);
    save_file(&file, text)
}

/// The same as a document, for a safety copy of work that is not saved.
pub fn to_document(board: &Board, other: &Map<String, Value>, kiln: &Version) -> Result<Document> {
    let mut entries = Entries::default();
    entries.add(ENTRY, text_of(board, other, kiln)?.into_bytes());
    Ok(Document { kind: KIND.into(), kiln_version: kiln.clone(), entries })
}
