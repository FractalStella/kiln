//! The project store (docs/file-formats.md 2.5): the binary data of a project's
//! documents, once per project, in `kiln-store/` packs of at most 48 MiB. A pack
//! only grows while this copy of the project owns it and it is not committed;
//! once sealed it never changes, so packs never clash in a merge.

use super::doc::{Blobs, Hash};
use super::pack;
use anyhow::{Context, Result, bail};
use std::{
    collections::{HashMap, HashSet},
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

pub const DIR: &str = "kiln-store";
pub const KIND: &str = "store/pack";
pub const EXT: &str = "kblob";
/// Under GitHub's 50 MB warning, header included.
pub const PACK_MAX: u64 = 48 << 20;
const REC_MAGIC: [u8; 2] = *b"KR";
// magic, crc, hash, encoding, length
const REC_HEAD: u64 = 2 + 4 + 16 + 1 + 4;
const WRITER_LEN: u64 = 16;
const BODY_AT: u64 = pack::HEADER_LEN as u64 + WRITER_LEN;
const OPEN_LIST: &str = "open.txt";

#[derive(Clone, Copy)]
struct Loc {
    pack: usize,
    at: u64,
    len: u32,
    enc: u8,
}

struct Open {
    pack: usize,
    file: std::fs::File,
    size: u64,
    // Held while this Kiln writes the pack. A separate file: on Windows a lock on
    // the pack itself would keep every other reader (git too) out of it.
    _lock: std::fs::File,
}

pub struct Store {
    root: PathBuf,
    packs: Vec<PathBuf>,
    sizes: Vec<u64>,
    index: HashMap<Hash, Loc>,
    open: Option<Open>,
    // Packs this copy made and has not sealed yet, by name relative to kiln-store/.
    own: Vec<String>,
    // Blobs already looked for in git history this session, so a document with
    // truly lost data does not search again on every open.
    tried: HashSet<Hash>,
}

static STORES: Mutex<Vec<(PathBuf, Arc<Mutex<Store>>)>> = Mutex::new(Vec::new());

fn private(root: &Path) -> PathBuf {
    root.join(".kiln").join("store")
}

/// 128 random bits as hex: pack names and project ids. Never zeros on failure.
pub(crate) fn random_hex() -> Result<String> {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).map_err(|e| anyhow::anyhow!("no random numbers: {e}"))?;
    Ok(super::doc::hex(&b))
}

fn read_own(root: &Path) -> Vec<String> {
    std::fs::read_to_string(private(root).join(OPEN_LIST))
        .map(|t| t.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect())
        .unwrap_or_default()
}

fn crc(hash: &Hash, enc: u8, bytes: &[u8]) -> u32 {
    let mut c = crc32fast::Hasher::new();
    c.update(hash);
    c.update(&[enc]);
    c.update(&(bytes.len() as u32).to_le_bytes());
    c.update(bytes);
    c.finalize()
}

fn sync_folder(dir: &Path) {
    #[cfg(unix)]
    if let Ok(f) = std::fs::File::open(dir) {
        let _ = f.sync_all();
    }
    #[cfg(not(unix))]
    let _ = dir;
}

impl Store {
    /// The one store of a project, shared by every save and load in this Kiln.
    pub fn shared(root: &Path) -> Result<Arc<Mutex<Store>>> {
        let root = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
        let mut all = STORES.lock().map_err(|_| anyhow::anyhow!("the store list is unusable after an earlier error"))?;
        if let Some((_, s)) = all.iter().find(|(r, _)| *r == root) {
            return Ok(s.clone());
        }
        let s = Arc::new(Mutex::new(Store::open(&root)?));
        all.push((root, s.clone()));
        Ok(s)
    }

    pub fn open(root: &Path) -> Result<Store> {
        let own = read_own(root);
        let mut s =
            Store { root: root.to_path_buf(), packs: vec![], sizes: vec![], index: HashMap::new(), open: None, own, tried: HashSet::new() };
        s.rescan();
        Ok(s)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn dir(&self) -> PathBuf {
        self.root.join(DIR)
    }

    fn rel(&self, p: &Path) -> String {
        p.strip_prefix(self.dir()).unwrap_or(p).to_string_lossy().replace('\\', "/")
    }

    /// Reads every pack again: after a pull, a checkout or a missing hash.
    pub fn rescan(&mut self) {
        let mut found = vec![];
        crate::util::files::files_into(&self.dir(), &|_| false, &|p| p.extension().is_some_and(|e| e == EXT), &mut found);
        found.sort();
        // A pack gone or shorter (a checkout, a reset, a pull) leaves stale entries: start over.
        let stale = self.packs.iter().zip(&self.sizes).any(|(p, &size)| std::fs::metadata(p).map_or(true, |m| m.len() < size));
        if stale {
            self.open = None;
            self.packs.clear();
            self.sizes.clear();
            self.index.clear();
        }
        for p in found {
            let size = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            match self.packs.iter().position(|q| *q == p) {
                Some(i) if self.sizes[i] == size => continue,
                Some(i) => {
                    self.sizes[i] = size;
                    self.walk(i);
                }
                None => {
                    self.packs.push(p);
                    self.sizes.push(size);
                    self.walk(self.packs.len() - 1);
                }
            }
        }
    }

    // Indexes one pack by its record headers. Our own unsealed packs are checked
    // record by record and cut at the first bad one: a power loss can leave a tail
    // of zeros that must never be taken for data.
    fn walk(&mut self, i: usize) {
        let path = self.packs[i].clone();
        let mine = self.own.contains(&self.rel(&path));
        let Ok(mut f) = std::fs::File::open(&path) else { return };
        let mut head = [0u8; pack::HEADER_LEN];
        if f.read_exact(&mut head).is_err() || !matches!(pack::identify(&head), pack::Ident::Binary { ref kind, .. } if kind == KIND) {
            crate::modules::notify(crate::modules::Level::Warn, format!("{} is not a Kiln store pack and was skipped", path.display()));
            return;
        }
        let size = self.sizes[i];
        let mut at = BODY_AT;
        let mut good_end = at;
        while at + REC_HEAD <= size {
            let mut rh = [0u8; REC_HEAD as usize];
            if f.seek(SeekFrom::Start(at)).is_err() || f.read_exact(&mut rh).is_err() || rh[..2] != REC_MAGIC {
                break;
            }
            let want = u32::from_le_bytes([rh[2], rh[3], rh[4], rh[5]]);
            let mut hash = [0u8; 16];
            hash.copy_from_slice(&rh[6..22]);
            let enc = rh[22];
            let len = u32::from_le_bytes([rh[23], rh[24], rh[25], rh[26]]);
            let end = at + REC_HEAD + len as u64;
            if end > size {
                break;
            }
            if mine {
                let mut b = vec![0u8; len as usize];
                if f.read_exact(&mut b).is_err() || crc(&hash, enc, &b) != want {
                    break;
                }
            }
            self.index.entry(hash).or_insert(Loc { pack: i, at: at + REC_HEAD, len, enc });
            at = end;
            good_end = end;
        }
        if good_end < size {
            let rel = self.rel(&path);
            // Only cut a pack no other Kiln window is writing to right now.
            match mine.then(|| self.lock_pack(&rel)).flatten() {
                Some(_held) => {
                    if let Ok(f) = std::fs::OpenOptions::new().write(true).open(&path) {
                        let _ = f.set_len(good_end);
                        let _ = f.sync_all();
                    }
                    self.sizes[i] = good_end;
                }
                None if mine => {}
                None => crate::modules::notify(
                    crate::modules::Level::Warn,
                    format!("{} is damaged; some pictures may be missing.", path.display()),
                ),
            }
        }
    }

    // The pack new records go to: one this copy owns that another Kiln is not
    // writing to, or a new one.
    fn open_pack(&mut self, need: u64) -> Result<&mut Open> {
        if self.open.as_ref().is_some_and(|o| o.size + need > PACK_MAX) {
            let name = self.rel(&self.packs[self.open.as_ref().map_or(0, |o| o.pack)]);
            self.open = None;
            self.seal_named(&[name])?;
        }
        if self.open.is_none() {
            self.own = read_own(&self.root);
            for name in self.own.clone() {
                let path = self.dir().join(&name);
                let Some(i) = self.packs.iter().position(|p| *p == path) else { continue };
                if self.sizes[i] + need > PACK_MAX {
                    continue;
                }
                // Two Kiln windows on one project each get a pack of their own.
                let Some(lock) = self.lock_pack(&name) else { continue };
                let Ok(file) = std::fs::OpenOptions::new().read(true).write(true).open(&path) else { continue };
                self.open = Some(Open { pack: i, file, size: self.sizes[i], _lock: lock });
                break;
            }
        }
        if self.open.is_none() {
            self.open = Some(self.new_pack()?);
        }
        self.open.as_mut().context("no open pack")
    }

    fn new_pack(&mut self) -> Result<Open> {
        let name = random_hex()?;
        let dir = self.dir();
        let sub = dir.join(&name[..2]);
        std::fs::create_dir_all(&sub).context("making the project store folder")?;
        let gdignore = dir.join(".gdignore");
        if !gdignore.exists() {
            let _ = std::fs::write(&gdignore, "");
            // A crash can leave save_file's temporary files; they are never data.
            let _ = std::fs::write(dir.join(".gitignore"), "*.kiln-tmp\n");
            ensure_attributes(&self.root);
        }
        let path = sub.join(format!("{name}.{EXT}"));
        let rel_name = format!("{}/{name}.{EXT}", &name[..2]);
        let lock = self.lock_pack(&rel_name).context("locking a new store pack")?;
        let mut file = std::fs::OpenOptions::new().read(true).write(true).create_new(true).open(&path).context("making a store pack")?;
        file.write_all(&pack::header(KIND))?;
        let mut writer = [0u8; WRITER_LEN as usize];
        getrandom::fill(&mut writer).map_err(|e| anyhow::anyhow!("no random numbers: {e}"))?;
        file.write_all(&writer)?;
        file.sync_all()?;
        sync_folder(&sub);
        sync_folder(&dir);
        let rel = self.rel(&path);
        self.change_own(&[rel.clone()], &[])?;
        self.packs.push(path.clone());
        self.sizes.push(BODY_AT);
        Ok(Open { pack: self.packs.len() - 1, file, size: BODY_AT, _lock: lock })
    }

    // The lock that says a Kiln is writing this pack: None when another one is.
    fn lock_pack(&self, name: &str) -> Option<std::fs::File> {
        let dir = private(&self.root).join("locks");
        std::fs::create_dir_all(&dir).ok()?;
        let f = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(dir.join(format!("{}.lock", name.replace('/', "_"))))
            .ok()?;
        f.try_lock().ok()?;
        Some(f)
    }

    // Another Kiln window may change the list too, so it is read again before each change.
    fn change_own(&mut self, add: &[String], remove: &[String]) -> Result<()> {
        let dir = private(&self.root);
        std::fs::create_dir_all(&dir)?;
        let mut list = read_own(&self.root);
        list.retain(|n| !remove.contains(n));
        for n in add {
            if !list.contains(n) {
                list.push(n.clone());
            }
        }
        crate::util::files::save_file(dir.join(OPEN_LIST), list.join("\n"))?;
        self.own = list;
        Ok(())
    }

    /// Makes what was put so far durable.
    pub fn flush(&mut self) -> Result<()> {
        if let Some(o) = &self.open {
            o.file.sync_data()?;
        }
        Ok(())
    }

    /// Packs this copy may still write to.
    pub fn unsealed(&self) -> Vec<String> {
        self.own.clone()
    }

    fn seal_named(&mut self, names: &[String]) -> Result<()> {
        self.change_own(&[], names)
    }

    /// Seals every pack this copy owns, so it never changes again. With `compact`,
    /// each is first rewritten with only the records the project's documents use:
    /// it was never shared, so intermediate saves never reach git history. Kiln
    /// compacts only on commit; before a stash or checkout it seals as it is, since
    /// stashed documents may still use those records.
    pub fn seal_all(&mut self, compact: bool) -> Result<()> {
        // The open pack's lock is kept, not dropped and taken again: a child process
        // started meanwhile (git, a language server) may briefly share the old handle.
        let mine = self.open.take().map(|o| (self.rel(&self.packs[o.pack]), o._lock));
        let names = read_own(&self.root);
        if names.is_empty() {
            return Ok(());
        }
        // A pack another Kiln window is writing to stays open: it seals it itself.
        let mut mine = mine;
        let held: Vec<(String, std::fs::File)> = names
            .iter()
            .filter_map(|n| match mine.take_if(|(m, _)| m == n) {
                Some(own) => Some(own),
                None => self.lock_pack(n).map(|l| (n.clone(), l)),
            })
            .collect();
        let mut result = Ok(());
        if compact {
            let used: HashSet<Hash> = referenced_for_commit(&self.root).into_iter().collect();
            for (name, _) in &held {
                if let Err(e) = self.compact_pack(name, &used) {
                    result = Err(e);
                    break;
                }
            }
            // Offsets changed in every rewritten pack, whatever happened.
            self.packs.clear();
            self.sizes.clear();
            self.index.clear();
            self.rescan();
        }
        result?;
        let sealed: Vec<String> = held.into_iter().map(|(n, _)| n).collect();
        self.seal_named(&sealed)
    }

    fn compact_pack(&mut self, name: &str, used: &HashSet<Hash>) -> Result<()> {
        let path = self.dir().join(name);
        let Some(i) = self.packs.iter().position(|p| *p == path) else { return Ok(()) };
        let mut keep: Vec<(Hash, Loc)> =
            self.index.iter().filter(|(h, l)| l.pack == i && used.contains(*h)).map(|(h, l)| (*h, *l)).collect();
        keep.sort_by_key(|(_, l)| l.at);
        if keep.is_empty() {
            let _ = std::fs::remove_file(&path);
            if crate::platform::git::is_repo(&self.root) {
                let _ =
                    crate::platform::git::run(&self.root, &["rm", "--cached", "-q", "--ignore-unmatch", "--", &format!("{DIR}/{name}")]);
            }
            return Ok(());
        }
        let mut src = std::fs::File::open(&path)?;
        let mut head = vec![0u8; BODY_AT as usize];
        src.read_exact(&mut head)?;
        let mut out = head;
        for (h, l) in keep {
            let mut b = vec![0u8; l.len as usize];
            src.seek(SeekFrom::Start(l.at))?;
            src.read_exact(&mut b)?;
            push_record(&mut out, &h, l.enc, &b);
        }
        drop(src);
        crate::util::files::save_file(&path, out).context("compacting a store pack")?;
        Ok(())
    }

    /// Looks for blobs that are not here: in packs that arrived since the last
    /// scan, then in every pack git ever saw. Found records are copied in.
    pub fn recover(&mut self, missing: &[Hash]) -> usize {
        let mut want: HashSet<Hash> = missing.iter().filter(|h| !self.index.contains_key(*h)).copied().collect();
        if want.is_empty() {
            return 0;
        }
        self.rescan();
        want.retain(|h| !self.index.contains_key(h) && !self.tried.contains(h));
        self.tried.extend(want.iter().copied());
        if want.is_empty() || !crate::platform::git::is_repo(&self.root) {
            return missing.len() - want.len();
        }
        let Ok(list) = crate::platform::git::run(&self.root, &["rev-list", "--all", "--objects", "--", DIR]) else {
            return missing.len() - want.len();
        };
        let mut seen = HashSet::new();
        for line in list.lines() {
            let Some((oid, p)) = line.split_once(' ') else { continue };
            if !p.ends_with(EXT) || !seen.insert(oid.to_string()) {
                continue;
            }
            let Ok(bytes) = crate::platform::git::run_bytes(&self.root, &["cat-file", "blob", oid]) else { continue };
            for (h, enc, b) in records(&bytes) {
                if want.remove(&h) {
                    let _ = self.put(h, enc, b);
                }
            }
            if want.is_empty() {
                break;
            }
        }
        let _ = self.flush();
        missing.len() - want.len()
    }

    /// Rewrites the whole store with only what documents at every branch and tag
    /// use (Project menu, Rewrite store). Returns the bytes freed.
    pub fn rewrite(&mut self, keep: &HashSet<Hash>) -> Result<u64> {
        self.seal_all(false)?;
        let before: u64 = self.sizes.iter().sum();
        let old = self.packs.clone();
        let mut fresh: Vec<(Hash, u8, Vec<u8>)> = vec![];
        let mut index: Vec<(Hash, Loc)> = self.index.iter().filter(|(h, _)| keep.contains(*h)).map(|(h, l)| (*h, *l)).collect();
        // Records read back are checked: a damaged one is not carried into the new store.
        index.sort_by_key(|(_, l)| (l.pack, l.at));
        for (h, l) in index {
            let mut f = std::fs::File::open(&self.packs[l.pack])?;
            let mut b = vec![0u8; l.len as usize];
            f.seek(SeekFrom::Start(l.at))?;
            f.read_exact(&mut b)?;
            fresh.push((h, l.enc, b));
        }
        self.packs.clear();
        self.sizes.clear();
        self.index.clear();
        for (h, enc, b) in &fresh {
            self.put(*h, *enc, b)?;
        }
        self.flush()?;
        let made: HashSet<PathBuf> = self.packs.iter().cloned().collect();
        self.seal_all(false)?;
        for p in old.into_iter().filter(|p| !made.contains(p)) {
            std::fs::remove_file(&p).with_context(|| format!("removing {}", p.display()))?;
        }
        self.rescan();
        let after: u64 = self.sizes.iter().sum();
        Ok(before.saturating_sub(after))
    }

    pub fn len(&self) -> usize {
        self.index.len()
    }
}

fn push_record(out: &mut Vec<u8>, h: &Hash, enc: u8, b: &[u8]) {
    out.extend_from_slice(&REC_MAGIC);
    out.extend_from_slice(&crc(h, enc, b).to_le_bytes());
    out.extend_from_slice(h);
    out.push(enc);
    out.extend_from_slice(&(b.len() as u32).to_le_bytes());
    out.extend_from_slice(b);
}

/// The records of a pack held in memory (a pack read from git history).
pub fn records(bytes: &[u8]) -> Vec<(Hash, u8, &[u8])> {
    let mut out = vec![];
    if !matches!(pack::identify(&bytes[..bytes.len().min(pack::HEADER_LEN)]), pack::Ident::Binary { ref kind, .. } if kind == KIND) {
        return out;
    }
    let mut at = BODY_AT as usize;
    while at + REC_HEAD as usize <= bytes.len() && bytes[at..at + 2] == REC_MAGIC {
        let want = u32::from_le_bytes([bytes[at + 2], bytes[at + 3], bytes[at + 4], bytes[at + 5]]);
        let mut h = [0u8; 16];
        h.copy_from_slice(&bytes[at + 6..at + 22]);
        let enc = bytes[at + 22];
        let len = u32::from_le_bytes([bytes[at + 23], bytes[at + 24], bytes[at + 25], bytes[at + 26]]) as usize;
        let start = at + REC_HEAD as usize;
        let Some(b) = bytes.get(start..start + len) else { break };
        if crc(&h, enc, b) != want {
            break;
        }
        out.push((h, enc, b));
        at = start + len;
    }
    out
}

impl Blobs for Store {
    fn has(&self, h: &Hash) -> bool {
        self.index.contains_key(h)
    }

    fn put(&mut self, h: Hash, enc: u8, bytes: &[u8]) -> Result<()> {
        if self.index.contains_key(&h) {
            return Ok(());
        }
        let need = REC_HEAD + bytes.len() as u64;
        if need + BODY_AT > PACK_MAX {
            bail!("a piece of data is too big for the project store ({} bytes)", bytes.len());
        }
        let mut rec = Vec::with_capacity(need as usize);
        push_record(&mut rec, &h, enc, bytes);
        let o = self.open_pack(need)?;
        o.file.seek(SeekFrom::Start(o.size))?;
        o.file.write_all(&rec)?;
        let (pack, at) = (o.pack, o.size + REC_HEAD);
        o.size += need;
        let size = o.size;
        self.sizes[pack] = size;
        self.index.insert(h, Loc { pack, at, len: bytes.len() as u32, enc });
        Ok(())
    }

    fn get(&self, h: &Hash) -> Option<(u8, Vec<u8>)> {
        let l = self.index.get(h)?;
        // A short-lived handle and a plain read: a memory map would keep git from
        // replacing the file on Windows.
        let mut f = std::fs::File::open(&self.packs[l.pack]).ok()?;
        f.seek(SeekFrom::Start(l.at)).ok()?;
        let mut b = vec![0u8; l.len as usize];
        f.read_exact(&mut b).ok()?;
        Some((l.enc, b))
    }
}

/// Every blob the project's documents in the working tree use.
pub fn referenced_in(root: &Path) -> Vec<Hash> {
    let mut files = vec![];
    crate::util::files::files_into(
        root,
        &|name| name == DIR || name == ".kiln" || name == ".git" || name == ".godot",
        &|p| crate::suite::module_for(p).is_some(),
        &mut files,
    );
    files.iter().flat_map(|f| pack::referenced(f)).collect()
}

/// Every blob a commit may still need from this project: the documents in the
/// working tree, their staged versions, and their versions in each stash.
pub fn referenced_for_commit(root: &Path) -> Vec<Hash> {
    use crate::platform::git;
    let mut out = referenced_in(root);
    if !git::is_repo(root) {
        return out;
    }
    let is_doc = |n: &&str| crate::suite::module_for(Path::new(n)).is_some();
    let mut add = |names: String, rev: &str| {
        for n in names.lines().filter(is_doc) {
            if let Ok(b) = git::run_bytes(root, &["show", &format!("{rev}:./{n}")]) {
                out.extend(pack::referenced_bytes(&b));
            }
        }
    };
    if let Ok(names) = git::run(root, &["diff", "--cached", "--name-only", "--relative"]) {
        add(names, "");
    }
    // The empty tree: diffing against it lists every file of a stash's untracked part.
    const EMPTY: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
    for s in git::run(root, &["stash", "list", "--format=%gd"]).unwrap_or_default().lines() {
        for (from, to) in [(format!("{s}^1"), s.to_string()), (format!("{s}^1"), format!("{s}^2")), (EMPTY.into(), format!("{s}^3"))] {
            if let Ok(names) = git::run(root, &["diff", "--name-only", "--relative", &from, &to]) {
                add(names, &to);
            }
        }
    }
    out
}

/// The Kiln projects of a git work tree that have a store: the project the tree
/// is in, and projects inside it.
pub fn roots_in(repo: &Path) -> Vec<PathBuf> {
    // Projects above the work tree are not in this repository: their store is not ours to stage.
    let top = crate::platform::git::run(repo, &["rev-parse", "--show-toplevel"])
        .ok()
        .map(|t| PathBuf::from(t.trim()))
        .and_then(|t| std::fs::canonicalize(t).ok());
    let inside = |d: &Path| top.as_ref().is_none_or(|t| std::fs::canonicalize(d).is_ok_and(|d| d.starts_with(t)));
    let mut out: Vec<PathBuf> =
        repo.ancestors().filter(|d| d.join(super::workspace::MARK).is_file() && inside(d)).map(Path::to_path_buf).collect();
    let mut marks = vec![];
    crate::util::files::files_into(
        repo,
        &|name| matches!(name, ".git" | ".godot" | ".kiln" | DIR | "node_modules" | "target"),
        &|p| p.file_name().is_some_and(|n| n == super::workspace::MARK),
        &mut marks,
    );
    out.extend(marks.iter().filter_map(|m| m.parent().map(Path::to_path_buf)));
    out.sort();
    out.dedup();
    out.retain(|r| r.join(DIR).is_dir());
    out
}

fn rel_to(repo: &Path, path: &Path) -> String {
    let repo = std::fs::canonicalize(repo).unwrap_or_else(|_| repo.to_path_buf());
    let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    path.strip_prefix(&repo).map_or_else(|_| path.display().to_string(), |r| r.to_string_lossy().replace('\\', "/"))
}

/// Before Kiln runs a git command that changes the working tree (stash,
/// checkout, reset, revert, cherry-pick, merge, pull): seal every pack, so none
/// grows on two branches. Before a commit (`commit`), packs are first trimmed to
/// what the documents use and then staged with them.
pub fn before_git(repo: &Path, commit: bool) -> Result<()> {
    for root in roots_in(repo) {
        let store = Store::shared(&root)?;
        let mut s = store.lock().map_err(|_| anyhow::anyhow!("the project store is unusable after an earlier error"))?;
        if commit {
            let missing: Vec<Hash> = referenced_in(&root).into_iter().filter(|h| !s.has(h)).collect();
            if !missing.is_empty() {
                let found = s.recover(&missing);
                if found < missing.len() {
                    crate::modules::notify(
                        crate::modules::Level::Warn,
                        format!("{} pieces of picture data used by documents in {} are missing", missing.len() - found, root.display()),
                    );
                }
            }
        }
        s.seal_all(commit)?;
        drop(s);
        let dir = rel_to(repo, &root.join(DIR));
        if commit {
            crate::platform::git::run(repo, &["add", "-A", "--", &dir])?;
        } else {
            // Staged but uncommitted packs leave the index, so a stash, reset or
            // checkout never moves or deletes them: packs only gain records, and
            // the files stay where they are.
            let has_head = crate::platform::git::run(repo, &["rev-parse", "-q", "--verify", "HEAD"]).is_ok();
            let _ = if has_head {
                crate::platform::git::run(repo, &["reset", "-q", "--", &dir])
            } else {
                crate::platform::git::run(repo, &["rm", "-r", "--cached", "-q", "--ignore-unmatch", "--", &dir])
            };
        }
    }
    Ok(())
}

/// Stages the stores with a document, so a commit never lacks the data it uses. The commit form stages
/// everything, so only the tests stage one document.
#[cfg(test)]
pub fn stage_with(repo: &Path) {
    for root in roots_in(repo) {
        let _ = crate::platform::git::run(repo, &["add", "-A", "--", &rel_to(repo, &root.join(DIR))]);
    }
}

/// After a revert: packs are add-only, so the store comes back as it was.
pub fn restore_after_revert(repo: &Path) {
    for root in roots_in(repo) {
        let _ = crate::platform::git::run(repo, &["checkout", "HEAD", "--", &rel_to(repo, &root.join(DIR))]);
    }
}

/// Pathspecs that keep stores out of a stash: packs only ever gain records, so
/// leaving them in place is always safe, and stashing one would take it from
/// under a running Kiln.
pub fn stash_pathspecs(repo: &Path) -> Vec<String> {
    // git refuses a pathspec that matches no file, so only stores that exist are named.
    let mut out = vec![".".to_string()];
    out.extend(roots_in(repo).iter().map(|r| format!(":(exclude){}", rel_to(repo, &r.join(DIR)))));
    out
}

const ATTR_START: &str = "# Kiln (written by Kiln, do not edit this block)";
const ATTR_END: &str = "# end Kiln";

/// The project's .gitattributes block: documents are merged by Kiln's driver
/// where it is set up (git's own merge elsewhere), packs are binary. No eol
/// rule: a single-file document is binary and must never be converted.
pub fn ensure_attributes(root: &Path) {
    let mut exts: Vec<&str> = crate::suite::MODULES.iter().map(|m| m.ext).filter(|e| !e.is_empty()).collect();
    exts.extend(["kbuild", "kfoley", "ksfx", "kanim", "kpose", "kroom"]);
    exts.sort();
    exts.dedup();
    let mut block = format!("{ATTR_START}\n");
    for e in exts {
        block.push_str(&format!("*.{e} merge=kiln\n"));
    }
    block.push_str(&format!("{DIR}/** binary\n{ATTR_END}\n"));
    let path = root.join(".gitattributes");
    let Ok(old) = crate::util::files::read_or_empty(&path) else { return };
    let new = match (old.find(ATTR_START), old.find(ATTR_END)) {
        (Some(a), Some(b)) if b > a => {
            let end = old[b..].find('\n').map_or(old.len(), |n| b + n + 1);
            format!("{}{block}{}", &old[..a], &old[end..])
        }
        _ if old.is_empty() || old.ends_with('\n') => format!("{old}{block}"),
        _ => format!("{old}\n{block}"),
    };
    if new != old {
        let _ = crate::util::files::save_file(&path, new);
    }
}

#[cfg(test)]
#[path = "../../tests/unit/project/store/tests.rs"]
mod tests;
