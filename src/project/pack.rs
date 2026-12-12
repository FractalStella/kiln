//! Kiln's file identity and the two forms of a document (docs/file-formats.md):
//! a project document is canonical JSON text whose binary data lives in the
//! project store; a single file is the 32-byte Kiln header plus a Stored zip
//! holding the same JSON (`doc.json`) and its blobs.

use super::doc::{self, Blobs, Hash};
use anyhow::{Context, Result, bail};
use std::{
    collections::HashMap,
    io::{Read, Write},
    path::{Path, PathBuf},
};

/// PNG-style: a high byte so no tool takes it for text, then CR LF and ^Z, which
/// a text-mode copy or a cut-off transfer would change.
pub const MAGIC: [u8; 8] = *b"\x89KILN\r\n\x1a";
pub const FORMAT: u16 = 3;
pub const HEADER_LEN: usize = 32;
const KIND_LEN: usize = 20;
const KIND_AT: usize = 12;
const PEEK_LEN: usize = 256;
pub const DOC_ENTRY: &str = "doc.json";
const BLOB_DIR: &str = "blob/";
pub const AUTOSAVE_KIND: &str = "session/autosave";

#[derive(Debug, Clone, PartialEq)]
pub enum Ident {
    /// Header + body: single-file documents, store packs, brushes, assets, autosaves.
    Binary {
        kind: String,
        format: u16,
    },
    /// Canonical JSON whose first key is `"kiln"`: project documents and Kiln's text files.
    Text {
        kind: String,
        format: u16,
    },
    Foreign,
}

pub fn header(kind: &str) -> [u8; HEADER_LEN] {
    let mut h = [0u8; HEADER_LEN];
    h[..8].copy_from_slice(&MAGIC);
    h[8..10].copy_from_slice(&FORMAT.to_le_bytes());
    let k = kind.as_bytes();
    let n = k.len().min(KIND_LEN);
    h[KIND_AT..KIND_AT + n].copy_from_slice(&k[..n]);
    h
}

pub fn identify(first: &[u8]) -> Ident {
    if first.len() >= HEADER_LEN && first[..8] == MAGIC {
        let format = u16::from_le_bytes([first[8], first[9]]);
        let kind = String::from_utf8_lossy(&first[KIND_AT..KIND_AT + KIND_LEN]).trim_end_matches('\0').to_string();
        return Ident::Binary { kind, format };
    }
    text_ident(first).unwrap_or(Ident::Foreign)
}

// Reads `{ "kiln": "<kind>", "format": <n>` from the start of a text file, which
// canonical JSON always writes first.
fn text_ident(first: &[u8]) -> Option<Ident> {
    let s = std::str::from_utf8(first).ok().or_else(|| {
        // A peek can cut a multi-byte character in two.
        let ok = std::str::from_utf8(first).err()?.valid_up_to();
        std::str::from_utf8(&first[..ok]).ok()
    })?;
    let rest = s.trim_start().strip_prefix('{')?.trim_start().strip_prefix("\"kiln\"")?.trim_start().strip_prefix(':')?.trim_start();
    let rest = rest.strip_prefix('"')?;
    let end = rest.find('"')?;
    let kind = rest[..end].to_string();
    let after = rest[end + 1..].trim_start().strip_prefix(',')?.trim_start();
    let format = after
        .strip_prefix("\"format\"")
        .and_then(|r| r.trim_start().strip_prefix(':'))
        .map(|r| r.trim_start().chars().take_while(|c| c.is_ascii_digit()).collect::<String>())
        .and_then(|d| d.parse().ok())
        .unwrap_or(1);
    Some(Ident::Text { kind, format })
}

pub fn peek(path: &Path) -> Result<Ident> {
    let mut f = std::fs::File::open(path)?;
    let mut b = vec![0u8; PEEK_LEN];
    let n = read_up_to(&mut f, &mut b)?;
    Ok(identify(&b[..n]))
}

fn read_up_to(f: &mut impl Read, b: &mut [u8]) -> std::io::Result<usize> {
    let mut n = 0;
    while n < b.len() {
        match f.read(&mut b[n..])? {
            0 => break,
            k => n += k,
        }
    }
    Ok(n)
}

/// The Kiln project a path is in: the nearest folder above it with project.kproject.
pub fn project_of(path: &Path) -> Option<PathBuf> {
    path.ancestors().skip(1).find(|d| d.join(super::workspace::MARK).is_file()).map(Path::to_path_buf)
}

/// What a document's module is called in its identity: the module that owns its extension.
pub fn kind_for(path: &Path) -> String {
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("kiln")) {
        return AUTOSAVE_KIND.into();
    }
    crate::suite::module_for(path).map_or_else(|| "kiln".to_string(), |m| m.id.to_string())
}

#[derive(Debug)]
pub struct Loaded {
    pub kind: String,
    pub format: u16,
    /// The Kiln version that saved it.
    pub version: Option<String>,
    pub entries: HashMap<String, Vec<u8>>,
}

/// Saves a document: inside a Kiln project as text with its data in the project
/// store, anywhere else as one self-contained file.
pub fn save(path: &Path, kind: &str, entries: &[(String, Vec<u8>)]) -> Result<()> {
    match project_of(path) {
        Some(root) => save_in_project(path, &root, kind, entries),
        None => save_single(path, kind, entries),
    }
}

pub fn save_in_project(path: &Path, root: &Path, kind: &str, entries: &[(String, Vec<u8>)]) -> Result<()> {
    let store = super::store::Store::shared(root)?;
    let mut s = store.lock().map_err(|_| anyhow::anyhow!("the project store is unusable after an earlier error"))?;
    let doc = doc::to_doc(kind, project_id(root).as_deref(), entries, &mut *s)?;
    s.flush().context("writing the project store")?;
    drop(s);
    crate::util::files::save_file(path, super::canonical::to_vec(&doc)).context("writing the document")?;
    Ok(())
}

/// One file with everything inside: for documents outside a project, Save as
/// single file, brushes, assets and the session autosave.
pub fn save_single(path: &Path, kind: &str, entries: &[(String, Vec<u8>)]) -> Result<()> {
    let mut blobs = doc::Collected::default();
    let doc = doc::to_doc(kind, path_project_id(path).as_deref(), entries, &mut blobs)?;
    let bytes = single_bytes(kind, &doc, &blobs)?;
    crate::util::files::save_file(path, bytes).context("writing the file")?;
    Ok(())
}

pub fn single_bytes(kind: &str, doc: &serde_json::Value, blobs: &doc::Collected) -> Result<Vec<u8>> {
    let mut cur = std::io::Cursor::new(Vec::new());
    cur.write_all(&header(kind))?;
    // The zip writer counts offsets from where it starts, so they stay absolute after the header.
    let mut z = zip::ZipWriter::new(cur);
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored).large_file(true);
    z.start_file(DOC_ENTRY, opt)?;
    z.write_all(&super::canonical::to_vec(doc))?;
    for (h, (enc, b)) in blobs.sorted() {
        z.start_file(format!("{BLOB_DIR}{}.{}", doc::hex(&h), doc::enc_ext(*enc)), opt)?;
        z.write_all(b)?;
    }
    Ok(z.finish()?.into_inner())
}

fn project_id(root: &Path) -> Option<String> {
    super::workspace::project_id(root)
}

fn path_project_id(path: &Path) -> Option<String> {
    project_of(path).and_then(|r| project_id(&r))
}

/// Opens any Kiln document, in either form.
pub fn load(path: &Path) -> Result<Loaded> {
    let bytes = std::fs::read(path)?;
    load_bytes(path, &bytes)
}

pub fn load_bytes(path: &Path, bytes: &[u8]) -> Result<Loaded> {
    match identify(&bytes[..bytes.len().min(PEEK_LEN)]) {
        Ident::Binary { kind, format } => {
            newer(format);
            let (doc, blobs) = read_single(bytes)?;
            let entries = doc::from_doc(&doc, &blobs);
            Ok(Loaded { kind, format, version: version_of(&doc), entries })
        }
        Ident::Text { kind, format } => {
            newer(format);
            let doc: serde_json::Value = serde_json::from_slice(bytes).context("reading the document")?;
            let root = project_of(path)
                .context("it is outside its Kiln project. Open it from the project, or save a copy with File > Save as single file")?;
            let store = super::store::Store::shared(&root)?;
            let mut s = store.lock().map_err(|_| anyhow::anyhow!("the project store is unusable after an earlier error"))?;
            let missing: Vec<Hash> = doc::hashes(&doc).into_iter().filter(|h| !s.has(h)).collect();
            if !missing.is_empty() {
                s.recover(&missing);
            }
            let entries = doc::from_doc(&doc, &*s);
            Ok(Loaded { kind, format, version: version_of(&doc), entries })
        }
        Ident::Foreign => {
            bail!("This is not a Kiln file, or it was saved by an older Kiln that this version no longer opens")
        }
    }
}

fn version_of(doc: &serde_json::Value) -> Option<String> {
    doc["version"].as_str().map(String::from)
}

fn newer(format: u16) {
    if format > FORMAT {
        // A warning, not damage: nothing was lost yet, and Save keeps its file name.
        crate::modules::notify(
            crate::modules::Level::Warn,
            "This file was saved by a newer Kiln. Some of it may not load; update Kiln before saving over it",
        );
    }
}

/// The JSON and blobs of a single file.
pub fn read_single(bytes: &[u8]) -> Result<(serde_json::Value, doc::Collected)> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).context("reading the file's contents")?;
    let mut doc = None;
    let mut blobs = doc::Collected::default();
    for i in 0..z.len() {
        let mut f = z.by_index(i)?;
        let name = f.name()?.to_string();
        let mut b = Vec::with_capacity(f.size() as usize);
        f.read_to_end(&mut b)?;
        if name == DOC_ENTRY {
            doc = Some(serde_json::from_slice(&b).context("reading doc.json")?);
        } else if let Some(rest) = name.strip_prefix(BLOB_DIR) {
            let (h, ext) = rest.split_once('.').unwrap_or((rest, ""));
            if let Some(h) = doc::parse_hex(h) {
                blobs.insert(h, doc::ext_enc(ext), b);
            }
        }
    }
    Ok((doc.context("the file has no doc.json")?, blobs))
}

/// Writes a copy of a project document with everything inside (File > Save as single file).
pub fn export_single(from: &Path, to: &Path) -> Result<()> {
    let l = load(from)?;
    let mut entries: Vec<(String, Vec<u8>)> = l.entries.into_iter().collect();
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    save_single(to, &l.kind, &entries)
}

/// Every blob a document refers to, read from its text. Used by the store's
/// seal-time compaction and by commit checks.
pub fn referenced(path: &Path) -> Vec<Hash> {
    std::fs::read(path).map(|b| referenced_bytes(&b)).unwrap_or_default()
}

/// The blobs a text document's bytes use (none for any other file).
pub fn referenced_bytes(b: &[u8]) -> Vec<Hash> {
    if !matches!(identify(&b[..b.len().min(PEEK_LEN)]), Ident::Text { .. }) {
        return vec![];
    }
    serde_json::from_slice::<serde_json::Value>(b).map(|v| doc::hashes(&v)).unwrap_or_default()
}

#[cfg(test)]
#[path = "../../tests/unit/project/pack/tests.rs"]
mod tests;
