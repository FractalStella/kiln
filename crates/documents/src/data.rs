//! `project-data/`: the pieces of a project's documents, in files called packs. A pack has at most 48 MB, because GitHub
//! refuses files over 100 MB and warns from 50.
//!
//! Pieces are only added at the end of a pack, until the pack is sealed. That happens before a commit, and a sealed pack never
//! changes again. So two people never change the same one, and git never has to merge them.
//!
//! One Kiln at a time uses the folder, and it looks first for what changed: another Kiln, a pull or another branch can have
//! changed any of it.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read, Result, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use kiln_base::files::{has_ext, save_file, slashed};
use kiln_git::run::Git;
use walkdir::WalkDir;

use crate::document::{HEADER, header};
use crate::pieces::{Kind, Name, Pieces, damaged, names_in};
use kiln_project::project::Project;

/// The folder in a project. It goes into git.
pub const FOLDER: &str = "project-data";
pub(crate) const EXTENSION: &str = "kblob";
/// What a pack says it is, in its header.
const PACK: &str = "store/pack";
/// The most bytes in a pack.
const MOST: u64 = 48 << 20;
/// Random bytes after the header, so that no two packs begin the same. Then git does not take one for a renamed other one.
const RANDOM: usize = 16;
/// Where the first piece of a pack begins.
const START: u64 = (HEADER + RANDOM) as u64;
/// What comes before each piece: `KR`, a checksum of the rest, the name, the kind and the length.
const BEFORE: usize = 2 + 4 + 16 + 1 + 4;
/// The list of packs that are not sealed, in `.kiln/state/project/`.
const OPEN: &str = "open.txt";

/// The pieces of one project.
#[derive(Default)]
pub struct Data {
    project: PathBuf,
    /// By name, which is the path in the folder.
    packs: BTreeMap<String, Pack>,
    /// The pack that this save adds to.
    adding: Option<(String, File)>,
    /// What git's history does not have either. It is not searched again until Kiln starts again.
    not_in_git: HashSet<Name>,
}

/// What is known about a pack.
#[derive(Default)]
struct Pack {
    size: u64,
    written: Option<SystemTime>,
    pieces: HashMap<Name, Place>,
}

/// Where a piece is in its pack: its first byte, without what comes before it.
#[derive(Clone, Copy)]
struct Place {
    start: u64,
    size: u32,
}

/// The projects that were used since Kiln started. Without this, every save would read all packs again.
static KNOWN: Mutex<BTreeMap<PathBuf, Arc<Mutex<Data>>>> = Mutex::new(BTreeMap::new());

/// Uses the pieces of a project. Others that want to, in this Kiln or another one, wait until `job` is done. Do not call it from
/// a thread of rayon: `job` waits for rayon, which could give that same thread a second one to wait for.
pub fn with<T>(project: &Project, job: impl FnOnce(&mut Data) -> Result<T>) -> Result<T> {
    let folder = fs::canonicalize(&project.folder)?;
    let known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner).entry(folder).or_default().clone();
    let mut data = known.lock().unwrap_or_else(|crashed| {
        let mut data = crashed.into_inner();
        *data = Data::default();
        known.clear_poison();
        data
    });
    data.project = project.folder.clone();
    // Free again when it goes out of scope.
    let _lock = match lock(project) {
        // Reading is possible in a project that cannot be written to. Saving fails by itself.
        Err(e) if matches!(e.kind(), ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem) => None,
        lock => Some(lock?),
    };
    data.look_again()?;
    let done = job(&mut data);
    // A save that failed can have left half a piece.
    if let Some((name, _)) = data.adding.take() {
        data.packs.remove(&name);
    }
    done
}

/// Waits until no other Kiln uses the pieces of this project.
fn lock(project: &Project) -> Result<File> {
    let lock = OpenOptions::new().write(true).create(true).truncate(false).open(project.state("project")?.join("project-data.lock"))?;
    lock.lock()?;
    Ok(lock)
}

impl Data {
    /// Makes what was added safe from a power cut. The document that uses it is saved after this.
    pub fn finish(&mut self) -> Result<()> {
        if let Some((name, file)) = self.adding.take() {
            file.sync_all()?;
            drop(file);
            let state = fs::metadata(self.path(&name))?;
            if let Some(pack) = self.packs.get_mut(&name) {
                (pack.size, pack.written) = (state.len(), state.modified().ok());
            }
        }
        Ok(())
    }

    /// Seals every pack, so that none changes again. For everything that git does with the files, except a commit.
    pub fn seal(&mut self) -> Result<()> {
        self.change_open(|open| open.clear())
    }

    /// Takes everything but `used` out of the packs that are not sealed, and seals them. For a commit: they were never shared,
    /// so what was drawn over since the last one does not make the project bigger for ever.
    pub fn trim_and_seal(&mut self, used: &HashSet<Name>) -> Result<()> {
        for name in self.open_packs()? {
            let path = self.path(&name);
            // Read again, and not from memory, where a piece can be missing that could not be read for a moment.
            let bytes = match fs::read(&path) {
                Err(e) if e.kind() == ErrorKind::NotFound => continue,
                bytes => bytes?,
            };
            if !bytes.starts_with(&header(PACK)) {
                continue;
            }
            let mut kept = bytes[..bytes.len().min(START as usize)].to_vec();
            for (start, _, _, piece) in pieces_in(&bytes).filter(|(_, name, ..)| used.contains(name)) {
                kept.extend_from_slice(&bytes[start - BEFORE..start + piece.len()]);
            }
            if kept.len() <= START as usize {
                fs::remove_file(&path)?;
            } else if kept.len() < bytes.len() {
                save_file(&path, kept)?;
            }
        }
        self.look_again()?;
        self.seal()
    }

    /// Looks for pieces that could not be read, in every pack that git ever had, and adds those it finds.
    pub fn recover(&mut self, names: &[Name]) -> Result<()> {
        // What is damaged does not count as there any more, so that it is stored again.
        self.packs.values_mut().for_each(|pack| pack.pieces.retain(|name, _| !names.contains(name)));
        let mut wanted: HashSet<_> = names.iter().copied().filter(|name| !self.not_in_git.contains(name)).collect();
        if wanted.is_empty() || !kiln_git::folder::is_repo(&self.project) {
            return Ok(());
        }
        // Without an answer from git they stay missing, and the document opens with what is there.
        let list = Git::at(&self.project, ["rev-list", "--all", "--reflog", "--objects", "--", FOLDER]).text().unwrap_or_default();
        for (id, _) in list.lines().filter_map(|line| line.split_once(' ')).filter(|(_, path)| has_ext(Path::new(path), &[EXTENSION])) {
            if wanted.is_empty() {
                break;
            }
            let Ok(bytes) = Git::at(&self.project, ["cat-file", "blob", id]).bytes() else { continue };
            for (_, name, kind, piece) in pieces_in(&bytes) {
                if wanted.remove(&name) {
                    self.put(name, kind, piece)?;
                }
            }
        }
        self.not_in_git.extend(wanted);
        self.finish()
    }

    /// The names of all pieces that the documents in the project use, and those that its safety copies use.
    pub fn used(&self) -> Result<HashSet<Name>> {
        let own = self.project.join(".kiln");
        let skipped = [self.project.join(".git"), self.project.join(FOLDER), own.join("cache"), own.join("state")];
        let mut used = HashSet::new();
        // Through links too: a folder with drawings can be one.
        let files = WalkDir::new(&self.project).follow_links(true).into_iter();
        for file in files.filter_entry(|entry| !skipped.iter().any(|skip| skip == entry.path())) {
            let file = match file {
                // A link that leads nowhere, or into a folder that it is in. Anything else that cannot be read stops the
                // commit, because it could be a document.
                Err(e) if e.loop_ancestor().is_some() || e.io_error().is_some_and(|e| e.kind() == ErrorKind::NotFound) => continue,
                file => file?,
            };
            if file.file_type().is_file() {
                let mut open = File::open(file.path())?;
                let mut bytes = vec![];
                Read::by_ref(&mut open).take(256).read_to_end(&mut bytes)?;
                // Not only at the very beginning: the marks of a clash in git can come first.
                if bytes.windows(6).any(|part| part == b"\"kiln\"") {
                    open.read_to_end(&mut bytes)?;
                    used.extend(names_in(&bytes));
                }
            }
        }
        Ok(used)
    }

    /// The pieces that only packs that are not sealed have.
    pub(crate) fn in_open_packs(&self) -> Result<HashSet<Name>> {
        let open = self.open_packs()?;
        Ok(self.only_in(|pack| open.iter().any(|open| open == pack)))
    }

    /// The pieces that are in no other packs than these.
    pub(crate) fn only_in(&self, chosen: impl Fn(&str) -> bool) -> HashSet<Name> {
        let (inside, outside): (Vec<_>, Vec<_>) = self.packs.iter().partition(|(name, _)| chosen(name));
        let others: HashSet<_> = outside.into_iter().flat_map(|(_, pack)| pack.pieces.keys()).collect();
        inside.into_iter().flat_map(|(_, pack)| pack.pieces.keys()).filter(|name| !others.contains(name)).copied().collect()
    }

    /// The file of a pack.
    fn path(&self, name: &str) -> PathBuf {
        self.project.join(FOLDER).join(name)
    }

    /// Reads the packs that are new or that changed, and forgets those that are gone.
    fn look_again(&mut self) -> Result<()> {
        let folder = self.project.join(FOLDER);
        let mut old = std::mem::take(&mut self.packs);
        for file in WalkDir::new(&folder).into_iter().flatten().filter(|file| has_ext(file.path(), &[EXTENSION])) {
            let state = file.metadata()?;
            let (size, written) = (state.len(), state.modified().ok());
            let name = slashed(file.path().strip_prefix(&folder).unwrap_or(file.path()));
            let pack = match old.remove(&name).filter(|pack| (pack.size, pack.written) == (size, written)) {
                Some(pack) => pack,
                None => read_pack(file.path())?,
            };
            self.packs.insert(name, pack);
        }
        Ok(())
    }

    /// The packs that are not sealed.
    fn open_packs(&self) -> Result<Vec<String>> {
        let list = kiln_base::files::read_or_empty(self.project.join(".kiln/state/project").join(OPEN))?;
        Ok(list.lines().map(String::from).collect())
    }

    /// Changes the list of packs that are not sealed.
    fn change_open(&self, change: impl FnOnce(&mut Vec<String>)) -> Result<()> {
        let mut open = self.open_packs()?;
        let old = open.clone();
        change(&mut open);
        if open != old {
            save_file(self.project.join(".kiln/state/project").join(OPEN), open.join("\n"))?;
        }
        Ok(())
    }

    /// Opens a pack with room for this many bytes: one that is not sealed, or a new one.
    fn open_pack(&mut self, room: u64) -> Result<(String, File)> {
        let has_room = |name: &String| self.packs.get(name).is_some_and(|pack| pack.size + room <= MOST);
        let name = match self.open_packs()?.into_iter().find(has_room) {
            Some(name) => name,
            None => self.new_pack()?,
        };
        let file = OpenOptions::new().append(true).open(self.path(&name))?;
        Ok((name, file))
    }

    /// Makes an empty pack with a name that nobody else picks.
    fn new_pack(&mut self) -> Result<String> {
        let mut random = [[0; RANDOM]; 2];
        random.iter_mut().try_for_each(|bytes| getrandom::fill(bytes)).map_err(std::io::Error::other)?;
        let name = pack_name(&random[0]);
        // The engine leaves the folder alone, git never changes or merges a pack, and what a crash leaves stays out of git.
        for (file, text) in [(".gdignore", ""), (".gitattributes", "* binary\n"), (".gitignore", "*.kiln-tmp\n")] {
            if !self.path(file).exists() {
                save_file(self.path(file), text)?;
            }
        }
        self.change_open(|open| open.push(name.clone()))?;
        save_file(self.path(&name), [header(PACK).as_slice(), &random[1]].concat())?;
        self.packs.insert(name.clone(), Pack { size: START, ..Pack::default() });
        Ok(name)
    }
}

impl Pieces for Data {
    fn has(&self, name: &Name) -> bool {
        self.packs.values().any(|pack| pack.pieces.contains_key(name))
    }

    fn get(&self, name: &Name) -> Option<Vec<u8>> {
        self.packs.iter().find_map(|(pack_name, pack)| {
            let place = pack.pieces.get(name)?;
            // Opened each time: a file that stays open keeps git from replacing it on Windows.
            let mut file = File::open(self.path(pack_name)).ok()?;
            file.seek(SeekFrom::Start(place.start - BEFORE as u64)).ok()?;
            let mut bytes = vec![0; BEFORE + place.size as usize];
            file.read_exact(&mut bytes).ok()?;
            let (found, _, piece) = first_piece(&bytes)?;
            (found == *name).then(|| piece.to_vec())
        })
    }

    fn put(&mut self, name: Name, kind: Kind, bytes: &[u8]) -> Result<()> {
        if self.has(&name) {
            return Ok(());
        }
        let size = (BEFORE + bytes.len()) as u64;
        if START + size > MOST {
            return Err(damaged("a piece is too big for project-data"));
        }
        let is_full = |(pack, _): &(String, File)| self.packs.get(pack).is_none_or(|pack| pack.size + size > MOST);
        if self.adding.as_ref().is_some_and(is_full) {
            self.finish()?;
        }
        let (pack, mut file) = match self.adding.take() {
            Some(open) => open,
            None => self.open_pack(size)?,
        };
        let written = file.write_all(&[&before(&name, kind, bytes), bytes].concat());
        if let Some(pack) = self.packs.get_mut(&pack) {
            pack.pieces.insert(name, Place { start: pack.size + BEFORE as u64, size: bytes.len() as u32 });
            pack.size += size;
        }
        self.adding = Some((pack, file));
        written
    }
}

/// The name of a new pack.
pub(crate) fn pack_name(random: &[u8; RANDOM]) -> String {
    let id = hex::encode(random);
    format!("{}/{id}.{EXTENSION}", &id[..2])
}

/// What comes before a piece in a pack.
fn before(name: &Name, kind: Kind, bytes: &[u8]) -> Vec<u8> {
    let rest = [name.as_slice(), &[kind as u8], &(bytes.len() as u32).to_le_bytes()].concat();
    let mut check = crc32fast::Hasher::new();
    check.update(&rest);
    check.update(bytes);
    [b"KR".as_slice(), &check.finalize().to_le_bytes(), &rest].concat()
}

/// Reads what comes before a piece: its name, kind and length.
fn read_before(bytes: &[u8]) -> Option<(Name, Kind, u32)> {
    let bytes: &[u8; BEFORE] = bytes.first_chunk()?;
    let kind = if bytes[22] == Kind::Png as u8 { Kind::Png } else { Kind::Raw };
    let name = std::array::from_fn(|n| bytes[6 + n]);
    bytes.starts_with(b"KR").then(|| (name, kind, u32::from_le_bytes([bytes[23], bytes[24], bytes[25], bytes[26]])))
}

/// The piece that these bytes begin with. None when it is damaged or not whole.
fn first_piece(bytes: &[u8]) -> Option<(Name, Kind, &[u8])> {
    let (name, kind, size) = read_before(bytes)?;
    let piece = bytes[BEFORE..].get(..size as usize)?;
    bytes.starts_with(&before(&name, kind, piece)).then_some((name, kind, piece))
}

/// The pieces in the bytes of a pack, each with the place of its first byte. What is damaged is skipped: a power cut can leave
/// half a piece, and other pieces can come after it.
fn pieces_in(bytes: &[u8]) -> impl Iterator<Item = (usize, Name, Kind, &[u8])> {
    let mut at = if bytes.starts_with(&header(PACK)) { START as usize } else { bytes.len() };
    std::iter::from_fn(move || {
        loop {
            let rest = bytes.get(at..)?;
            if let Some((name, kind, piece)) = first_piece(rest) {
                let start = at + BEFORE;
                at = start + piece.len();
                return Some((start, name, kind, piece));
            }
            at += 1 + rest.get(1..)?.windows(2).position(|part| part == b"KR")?;
        }
    })
}

/// Reads which pieces are in a pack.
fn read_pack(path: &Path) -> Result<Pack> {
    let mut file = File::open(path)?;
    let state = file.metadata()?;
    let mut pack = Pack { size: state.len(), written: state.modified().ok(), pieces: HashMap::new() };
    let mut start = vec![];
    Read::by_ref(&mut file).take(START).read_to_end(&mut start)?;
    if !start.starts_with(&header(PACK)) {
        return Ok(pack);
    }
    // There can be gigabytes of them, so it only reads what comes before each piece. `get` checks the piece itself.
    let mut end = START;
    let mut bytes = [0; BEFORE];
    while end + BEFORE as u64 <= pack.size {
        file.seek(SeekFrom::Start(end))?;
        file.read_exact(&mut bytes)?;
        let Some((name, _, size)) = read_before(&bytes) else { break };
        let start = end + BEFORE as u64;
        end = start + u64::from(size);
        pack.pieces.insert(name, Place { start, size });
    }
    if end != pack.size {
        // Something in it is damaged, so all of it is read.
        let bytes = fs::read(path)?;
        pack.pieces =
            pieces_in(&bytes).map(|(start, name, _, piece)| (name, Place { start: start as u64, size: piece.len() as u32 })).collect();
    }
    Ok(pack)
}
