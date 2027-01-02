//! What is read and written of a project, on threads. Without a screen.
use crate::hands::words_of;
use crate::module::{Files, Kind, Loaded, Look};
use kiln_base::files::{files_in, is_not_source, is_same_place, save_file};
use kiln_base::text::numbered_name;
use kiln_documents::document::{self, Document};
use kiln_documents::entries::Entries;
use kiln_nodes::board::Board;
use kiln_nodes::grid::{self, Grid};
use kiln_nodes::id::Id;
use kiln_pictures::save::png_small;
use kiln_project::project::Project;
use semver::Version;
use serde_json::{Map, Value};
use std::collections::BTreeSet;
use std::fs;
use std::io::{Error, Result};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// How many pixels wide or high a saved picture of a canvas is at most.
pub(crate) const PICTURE: u32 = 512;
/// The folder with what others made for the engine.
const ADDONS: &str = "addons";

/// What the disk says of a file: when it was written, and its size.
pub(crate) type Stamp = Option<(SystemTime, u64)>;

/// Reads it. None when the file is not there.
pub(crate) fn stamp(file: &Path) -> Stamp {
    let about = fs::metadata(file).ok()?;
    Some((about.modified().ok()?, about.len()))
}

/// A document that was found in the project.
pub(crate) struct Found {
    pub kind: &'static Kind,
    pub file: PathBuf,
    /// Before it was read, so that a change meanwhile is seen.
    pub stamp: Stamp,
    pub look: Result<Look>,
    /// Its file has the id of another one, and it got a new one.
    pub is_copy: bool,
}

/// Everything that stands on the big canvas of a project.
pub(crate) struct Scan {
    pub grid: Grid,
    pub grid_stamp: Stamp,
    pub found: Vec<Found>,
}

/// The files in a project that the modules made.
pub(crate) fn documents_in(folder: &Path, kinds: &[&'static Kind]) -> Vec<(&'static Kind, PathBuf)> {
    let kinds: Vec<_> = kinds.iter().copied().filter(|kind| kind.files.is_some()).collect();
    if kinds.is_empty() {
        return vec![];
    }
    let kind_of = |file: &Path| kinds.iter().copied().find(|kind| kind.opens(file));
    let skip = |name: &str| name == ADDONS || is_not_source(name, false);
    let files = files_in(folder, skip, |file| kind_of(file).is_some());
    files.into_iter().filter_map(|file| Some((kind_of(&file)?, file))).collect()
}

/// Reads the big canvas and looks at every document.
pub(crate) fn scan(project: &Project, id: Id, kinds: &[&'static Kind]) -> Result<Scan> {
    let file = grid::file_of(project);
    let grid_stamp = stamp(&file);
    let grid = grid::read(&file, id)?;
    Ok(Scan { grid, grid_stamp, found: look_at(documents_in(&project.folder, kinds), &mut BTreeSet::from([id])) })
}

/// The same for a file that is in no project: it stands on a big canvas that nobody sees and that is never saved.
pub(crate) fn scan_file(id: Id, kind: &'static Kind, file: PathBuf) -> Scan {
    Scan { grid: Grid::empty(id), grid_stamp: None, found: look_at(vec![(kind, file)], &mut BTreeSet::from([id])) }
}

/// Looks at these files. `taken`: the ids that there are already. Of two files with one id, the copy gets a new one.
pub(crate) fn look_at(mut files: Vec<(&'static Kind, PathBuf)>, taken: &mut BTreeSet<Id>) -> Vec<Found> {
    // A copy has a longer name than what it was copied from: "Hero (2)", "Hero copy".
    files.sort_by_cached_key(|(_, file)| (file.file_name().unwrap_or_default().len(), file.clone()));
    let mut found = vec![];
    for (kind, file) in files {
        let Some(files) = kind.files else { continue };
        let stamp = stamp(&file);
        let mut look = look(&files, &file, None);
        let is_copy = look.as_ref().is_ok_and(|look| taken.contains(&look.board.id));
        if is_copy {
            look = self::look(&files, &file, Some(Id::random()));
        }
        taken.extend(look.as_ref().ok().map(|look| look.board.id));
        found.push(Found { kind, file, stamp, look, is_copy });
    }
    found
}

/// The ids of documents whose files are there. One that is gone can have another name now.
pub(crate) fn ids_there(documents: Vec<(Id, PathBuf)>) -> BTreeSet<Id> {
    documents.into_iter().filter(|(_, file)| file.exists()).map(|(id, _)| id).collect()
}

/// Lets a module work on a file. When it panics, only that file fails, and not all that is read or written with it.
fn guarded<R>(job: impl FnOnce() -> Result<R>) -> Result<R> {
    catch_unwind(AssertUnwindSafe(job)).unwrap_or_else(|why| Err(Error::other(format!("its module stopped: {}", words_of(why)))))
}

/// Looks at one document.
pub(crate) fn look(files: &Files, file: &Path, id: Option<Id>) -> Result<Look> {
    look_in(files, &document::open_texts(file)?.entries, id).or_else(|e| match document::open(file) {
        // A very large text is kept in pieces, as pictures are.
        Ok(opened) => look_in(files, &opened.document.entries, id),
        Err(_) => Err(e),
    })
}

/// The same for what was read.
pub(crate) fn look_in(files: &Files, entries: &Entries, id: Option<Id>) -> Result<Look> {
    guarded(|| (files.look)(id, entries))
}

/// Makes what a module works with of what was read.
pub(crate) fn load_from(files: &Files, entries: Entries, id: Id) -> Result<Read> {
    let (loaded, wrongs) = guarded(|| (files.load)(id, entries))?;
    Ok((loaded, wrongs.iter().map(ToString::to_string).collect()))
}

/// All of a document, and what of its large data is missing or could not be used.
pub(crate) type Read = (Loaded, Vec<String>);

/// Reads all of a document, with what others gave it the last time.
pub(crate) fn load(project: &Project, kind: &Kind, file: &Path, id: Id) -> Result<Read> {
    let files = kind.files.ok_or_else(|| Error::other("this module opens no files"))?;
    let opened = document::open(file)?;
    let (mut loaded, mut lost) = load_from(&files, opened.document.entries, id)?;
    if let Some(results) = files.results
        && let Ok(folder) = results_of(project, kind, id)
        && folder.is_dir()
    {
        guarded(|| {
            (results.recall)(&mut loaded, &folder);
            Ok(())
        })?;
    }
    lost.extend(opened.missing.into_iter().map(|missing| missing.entry));
    Ok((loaded, lost))
}

/// Makes the document of what a module has.
pub(crate) fn document_of(kind: &Kind, loaded: &Loaded, board: &Board, version: &Version) -> Result<Document> {
    let files = kind.files.ok_or_else(|| Error::other("this module saves nothing"))?;
    Ok(Document { kind: kind.id.into(), kiln_version: version.clone(), entries: guarded(|| (files.write)(loaded, board))? })
}

/// Where the results of a document are.
fn results_of(project: &Project, kind: &Kind, document: Id) -> Result<PathBuf> {
    Ok(project.cache(kind.id)?.join("results").join(document.to_string()))
}

/// Keeps what a document was given, and then its pictures. They can be made again at any time.
pub(crate) fn keep_cache(project: &Project, kind: &Kind, loaded: &Loaded, board: &Board) -> Result<()> {
    if let Some(results) = kind.files.and_then(|files| files.results) {
        let folder = results_of(project, kind, board.id)?;
        guarded(|| (results.keep)(loaded, &folder))?;
    }
    keep_pictures(project, kind, loaded, board)
}

/// Where the small picture of a canvas is.
pub(crate) fn picture_of(project: &Project, kind: &Kind, canvas: Id) -> Result<PathBuf> {
    Ok(project.cache(kind.id)?.join("previews").join(format!("{canvas}.png")))
}

/// Draws every canvas of a document and keeps the pictures. One that fails is made again when it is asked for.
pub(crate) fn keep_pictures(project: &Project, kind: &Kind, loaded: &Loaded, board: &Board) -> Result<()> {
    let Some(files) = kind.files else { return Ok(()) };
    for id in board.canvases.keys() {
        let Some(picture) = guarded(|| Ok((files.picture)(loaded, board, *id, PICTURE)))? else { continue };
        let [w, h] = picture.size;
        save_file(picture_of(project, kind, *id)?, png_small(w, h, &picture.rgba).map_err(Error::other)?)?;
    }
    Ok(())
}

/// What a document is written from.
pub(crate) enum Source {
    /// What the module gave.
    Module(Loaded),
    /// Nobody opened it: only what stands on its board changed.
    File,
}

/// A document to write.
pub(crate) struct ToWrite {
    pub id: Id,
    pub kind: &'static Kind,
    /// Where to. One that is new or gets another name goes beside it when the place is taken.
    pub file: PathBuf,
    /// Where it was. None for a new one.
    pub before: Option<PathBuf>,
    pub source: Source,
    pub board: Board,
    /// Parts of the old file could not be read, so it is kept.
    pub backs_up: bool,
}

/// All that is saved at once.
pub(crate) struct Todo {
    pub project: Project,
    pub version: Version,
    pub documents: Vec<ToWrite>,
    /// Documents that stay as they are but show something of others: what they were given is kept.
    pub follow: Vec<(&'static Kind, Loaded, Board)>,
    /// The files of documents that were deleted.
    pub gone: Vec<(Id, &'static Kind, PathBuf)>,
    /// The big canvas, with what a newer Kiln wrote in its file, and whether the old one is kept.
    pub grid: Option<(Board, Map<String, Value>, bool)>,
}

/// A document that was written.
pub(crate) struct Saved {
    pub stamp: Stamp,
    /// What of the old file could not be read, which only showed now that all of it was. The old file is kept.
    pub lost: Vec<String>,
}

/// What came of it.
pub(crate) struct Written {
    /// Each document with where it is now. One that could not be written is where it was.
    pub documents: Vec<(Id, PathBuf, Result<Saved>)>,
    pub gone: Vec<(Id, PathBuf, Result<()>)>,
    pub grid: Option<Result<Stamp>>,
    /// The Kiln that saved last is noted in the project.
    pub project: Project,
}

/// Writes everything. The big canvas goes last: a document that is written is found again without it.
pub(crate) fn write(todo: Todo) -> Written {
    let Todo { mut project, version, documents, follow, gone, grid } = todo;
    let documents = documents.into_iter().map(|one| {
        let (file, written) = write_at(&project, &version, &one);
        (one.id, file, written)
    });
    let documents: Vec<_> = documents.collect();
    // After what they show, so that their pictures are newer.
    for (kind, loaded, board) in &follow {
        let _ = keep_cache(&project, kind, loaded, board);
    }
    let aside = |kind: &Kind, file: &Path| if file.exists() { project.put_aside(kind.id, file).map(drop) } else { Ok(()) };
    let gone = gone.into_iter().map(|(id, kind, file)| (id, file.clone(), aside(kind, &file))).collect();
    let grid = grid.map(|(board, other, backs_up)| {
        let file = grid::file_of(&project);
        if backs_up {
            project.back_up("project", &file)?;
        }
        grid::write(&project, &board, &other, &version)?;
        Ok(stamp(&file))
    });
    // Only who reads the list of projects misses it.
    let _ = project.saved_with(&version);
    Written { documents, gone, grid, project }
}

/// Writes a document, and gives its file another name first when it has to have one.
fn write_at(project: &Project, version: &Version, one: &ToWrite) -> (PathBuf, Result<Saved>) {
    let Some(before) = &one.before else {
        let file = free_beside(&one.file);
        let written = write_one(project, version, one, &file);
        return (file, written);
    };
    if *before == one.file || !before.exists() {
        return (one.file.clone(), write_one(project, version, one, &one.file));
    }
    // Where small and large letters are the same, "hero" has the place of "Hero" already.
    let file = if is_same_place(before, &one.file) { one.file.clone() } else { free_beside(&one.file) };
    if let Err(e) = fs::rename(before, &file) {
        return (before.clone(), Err(e));
    }
    match write_one(project, version, one, &file) {
        Ok(saved) => (file, Ok(saved)),
        // It keeps its old name as long as it has its old text.
        Err(e) if fs::rename(&file, before).is_ok() => (before.clone(), Err(e)),
        Err(e) => (file, Err(e)),
    }
}

fn write_one(project: &Project, version: &Version, one: &ToWrite, file: &Path) -> Result<Saved> {
    let read;
    let (loaded, lost) = match &one.source {
        Source::Module(loaded) => (loaded, vec![]),
        Source::File => {
            let (all, lost) = load(project, one.kind, file, one.id)?;
            read = all;
            (&read, lost)
        }
    };
    if (one.backs_up || !lost.is_empty()) && file.exists() {
        project.back_up(one.kind.id, file)?;
    }
    document::save(file, &document_of(one.kind, loaded, &one.board, version)?)?;
    let _ = keep_cache(project, one.kind, loaded, &one.board);
    Ok(Saved { stamp: stamp(file), lost })
}

/// This file, or the first one beside it that is not there: "Hero 2".
pub(crate) fn free_beside(file: &Path) -> PathBuf {
    let (name, end) = (file.file_stem().unwrap_or_default().to_string_lossy(), file.extension().unwrap_or_default().to_string_lossy());
    let path = |name: &str| file.with_file_name(format!("{name}.{end}"));
    path(&numbered_name(&name, " ", |name| path(name).exists()))
}
