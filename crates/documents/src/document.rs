//! Saves and opens documents: drawings, 3D models, boards. In a project, a document is a text that git can show and merge, and
//! its big data is in `project-data/`. Anywhere else, and as a copy to send to someone, it is one file with everything in it.

use std::fs;
use std::io::{Cursor, Read, Result, Write};
use std::path::{Path, PathBuf, absolute};
use std::time::Duration;

use kiln_base::files::save_file;
use semver::Version;
use serde_json::{Value, json};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::data;
use crate::document_text::to_text;
use crate::entries::Entries;
use crate::pieces::{Kind, Loose, Lost, Pieces, damaged, put_together, take_apart};
use kiln_project::project::{About, Project};

/// The first bytes of a file that is not text. They are chosen like those of a PNG, so that every program sees it is not text,
/// and a transfer that changes line ends shows.
const MAGIC: [u8; 8] = *b"\x89KILN\r\n\x1a";
/// The version of the format.
const FORMAT: u16 = 3;
/// The bytes before the data of a file that is not text: `MAGIC`, `FORMAT`, two that are free, and 20 for the kind.
pub(crate) const HEADER: usize = 32;
/// The text of a document that is one file. Its pieces are beside it, in `PIECES`.
const TEXT: &str = "doc.json";
const PIECES: &str = "blob/";
/// A document that is saved often gets one safety copy in this time.
const COPY_EVERY: Duration = Duration::from_secs(10 * 60);

/// A document, as a module fills it.
#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    /// The module it belongs to, such as `paint`.
    pub kind: String,
    /// The Kiln that saved it. When it is newer than this one, the user must be told: it can hold things that are lost here.
    pub kiln_version: Version,
    pub entries: Entries,
}

/// A document that was opened.
#[derive(Clone, Debug, PartialEq)]
pub struct Opened {
    pub document: Document,
    /// What could not be found or read. The user must be told, and the file must not be saved over without asking.
    pub missing: Vec<Missing>,
}

/// An entry of a document that is not whole.
#[derive(Clone, Debug, PartialEq)]
pub struct Missing {
    pub entry: String,
    /// How many of its pieces are missing. 0 when the entry itself cannot be read.
    pub pieces: usize,
}

/// The two forms of a document.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Form {
    /// Everything in one file.
    Single,
    /// A text, with its big data in the project.
    InProject,
}

/// Tells from its first bytes whether a file is one of Kiln's, in which form, and of which kind. 256 bytes are enough.
pub fn identify(start: &[u8]) -> Option<(Form, String)> {
    if start.starts_with(&MAGIC) {
        let kind = String::from_utf8_lossy(start.get(12..HEADER)?);
        return Some((Form::Single, kind.trim_end_matches('\0').into()));
    }
    let start = String::from_utf8_lossy(start);
    let after = |text: &'_ str, part: &str| text.trim_start().strip_prefix(part).map(String::from);
    let kind = after(&after(&after(&after(&start, "{")?, "\"kiln\"")?, ":")?, "\"")?;
    Some((Form::InProject, kind.split_once('"')?.0.into()))
}

/// The first bytes of a file that is not text.
pub(crate) fn header(kind: &str) -> [u8; HEADER] {
    let mut header = [0; HEADER];
    header[..8].copy_from_slice(&MAGIC);
    header[8..10].copy_from_slice(&FORMAT.to_le_bytes());
    header[12..].iter_mut().zip(kind.bytes()).for_each(|(place, byte)| *place = byte);
    header
}

/// Saves a document in the form that fits the place. What it replaces is kept as a safety copy.
pub fn save(path: &Path, document: &Document) -> Result<()> {
    let path = absolute(path)?;
    let Some(project) = project_of(&path) else {
        keep_old(&path);
        return save_single(&path, document);
    };
    // Saving matters more than the copy, so a copy that fails does not stop it.
    let _ = project.back_up_every(COPY_EVERY, "project", &path);
    save_file(&path, write_in(&project, document)?)
}

/// The text of a document that is in a project. Its big data is in `project-data/` then.
pub fn write_in(project: &Project, document: &Document) -> Result<String> {
    data::with(project, |data| {
        let text = to_text(&to_value(document, data)?);
        data.finish()?;
        Ok(text)
    })
}

/// Saves a document as one file with everything in it, also in a project.
pub fn save_single(path: &Path, document: &Document) -> Result<()> {
    let mut pieces = Loose::default();
    let text = to_text(&to_value(document, &mut pieces)?);
    let mut file = Cursor::new(vec![]);
    file.write_all(&header(&document.kind))?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored).large_file(true);
    zip.start_file(TEXT, options)?;
    zip.write_all(text.as_bytes())?;
    for (name, (kind, bytes)) in &pieces.0 {
        let extension = if *kind == Kind::Png { "png" } else { "bin" };
        zip.start_file(format!("{PIECES}{}.{extension}", hex::encode(name)), options)?;
        zip.write_all(bytes)?;
    }
    save_file(path, zip.finish()?.into_inner())
}

/// Opens a document in either form.
pub fn open(path: &Path) -> Result<Opened> {
    let path = absolute(path)?;
    read(&fs::read(&path)?, project_of(&path).as_ref())
}

/// Reads a document that is not in a file of its own, such as an older version that git has. `project` is the one it is of.
pub fn read(bytes: &[u8], project: Option<&Project>) -> Result<Opened> {
    let (form, kind) = identify(&bytes[..bytes.len().min(256)]).ok_or_else(|| damaged("this is not a file of Kiln"))?;
    let (text, (entries, lost)) = match form {
        Form::Single => {
            let (text, pieces) = read_single(bytes)?;
            let entries = put_together(entries_of(&text)?, &pieces);
            (text, entries)
        }
        Form::InProject => {
            let text: Value = serde_json::from_slice(bytes)?;
            let texts = entries_of(&text)?;
            let project = project.ok_or_else(|| {
                damaged("its pictures and sounds are in its project. Open it there, or save it as a single file there first")
            })?;
            let entries = data::with(project, |data| {
                let done = put_together(texts, data);
                let lost: Vec<_> = done.1.iter().flat_map(|lost| &lost.pieces).copied().collect();
                if lost.is_empty() {
                    return Ok(done);
                }
                // When this fails, for example because the disk is full, the document still opens with what is there.
                let _ = data.recover(&lost);
                Ok(if lost.iter().any(|name| data.has(name)) { put_together(texts, data) } else { done })
            })?;
            (text, entries)
        }
    };
    check_format(&text)?;
    let kiln_version = version_of(&text);
    let missing = lost.into_iter().map(|Lost { entry, pieces }| Missing { entry, pieces: pieces.len() }).collect();
    Ok(Opened { document: Document { kind, kiln_version, entries }, missing })
}

/// Opens only the entries of a document that are text: what stands on its board, for example. Its pictures and sounds stay
/// where they are, so this is quick also for a large one.
pub fn open_texts(path: &Path) -> Result<Document> {
    let bytes = fs::read(path)?;
    let (form, kind) = identify(&bytes[..bytes.len().min(256)]).ok_or_else(|| damaged("this is not a file of Kiln"))?;
    let text = if form == Form::Single { read_single(&bytes)?.0 } else { serde_json::from_slice(&bytes)? };
    check_format(&text)?;
    let mut texts = entries_of(&text)?.clone();
    texts.retain(|_, entry| entry.get("json").is_some() || entry.get("text").is_some());
    Ok(Document { kind, kiln_version: version_of(&text), entries: put_together(&texts, &Loose::default()).0 })
}

/// Fails for a document that a newer Kiln saved in another way.
fn check_format(text: &Value) -> Result<()> {
    if text["format"].as_u64().is_none_or(|format| format > u64::from(FORMAT)) {
        return Err(damaged("a newer Kiln saved it, in a way that this one cannot read. Update Kiln first"));
    }
    Ok(())
}

/// The Kiln that saved a document.
fn version_of(text: &Value) -> Version {
    text["version"].as_str().and_then(|version| version.parse().ok()).unwrap_or(Version::new(0, 0, 0))
}

/// The JSON of a document. Its big data goes into `pieces`.
fn to_value(document: &Document, pieces: &mut dyn Pieces) -> Result<Value> {
    let entries = take_apart(&document.entries, pieces)?;
    Ok(json!({ "kiln": document.kind, "format": FORMAT, "version": document.kiln_version.to_string(), "entries": entries }))
}

/// The entries in the JSON of a document.
fn entries_of(text: &Value) -> Result<&serde_json::Map<String, Value>> {
    text["entries"].as_object().ok_or_else(|| damaged("it has no entries"))
}

/// Reads a document that is one file: its JSON and its pieces.
fn read_single(bytes: &[u8]) -> Result<(Value, Loose)> {
    let mut zip = ZipArchive::new(Cursor::new(bytes))?;
    let mut text = None;
    let mut pieces = Loose::default();
    for n in 0..zip.len() {
        let mut file = zip.by_index(n)?;
        let name = file.name()?.to_string();
        let mut bytes = vec![];
        file.read_to_end(&mut bytes)?;
        if name == TEXT {
            text = Some(serde_json::from_slice(&bytes)?);
        } else if let Some((name, extension)) = name.strip_prefix(PIECES).and_then(|name| name.split_once('.')) {
            let kind = if extension == "png" { Kind::Png } else { Kind::Raw };
            let mut id = [0; 16];
            hex::decode_to_slice(name, &mut id).map_err(damaged)?;
            pieces.0.insert(id, (kind, bytes));
        }
    }
    Ok((text.ok_or_else(|| damaged("it has no text"))?, pieces))
}

/// The project that a document is in. It is also found when its `project.kproject` cannot be read, because the user must be
/// able to save their work then.
fn project_of(path: &Path) -> Option<Project> {
    let folder = Project::folder_of(path)?;
    Some(Project { folder: folder.into(), about: About::default() })
}

/// Keeps the file that a save replaces, as `<name>.bak` beside it. Saving matters more, so it does not matter when this fails.
fn keep_old(path: &Path) {
    // The file itself, when the path is a link to it.
    let Ok(file) = fs::canonicalize(path) else { return };
    let mut name = path.as_os_str().to_owned();
    name.push(".bak");
    let copy = PathBuf::from(name);
    let _ = fs::remove_file(&copy);
    // A link takes no time and no space: the save makes a new file and leaves this one alone. Not every disk has them.
    if fs::hard_link(&file, &copy).is_err() {
        let _ = fs::copy(&file, &copy);
    }
}
