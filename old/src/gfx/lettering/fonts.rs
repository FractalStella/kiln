//! The fonts lettering can use: Kiln's own, the ones drawn in the Fonts module, the computer's, and font files. A look names
//! its font by an id (`kiln/Inter`, `made/My hand`, `pc/Georgia`, `file/<path>`), so a saved picture opens anywhere; where a
//! font is not there, the default stands in for it and the id is kept.
use crate::gfx::letters::Letters;
use eframe::egui::FontData;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};

/// The font new text starts with, which also stands in for one that is not there.
pub const DEFAULT: &str = "kiln/Inter Medium";

/// Kiln's own, by name. Layers from before the ids name them by their place here, so new ones go at the end.
const KILN: [(&str, &[u8]); 5] = [
    ("Inter Medium", include_bytes!("../../../assets/fonts/Inter-Medium.ttf")),
    ("Inter", include_bytes!("../../../assets/fonts/Inter-Regular.ttf")),
    ("Chakra Petch", include_bytes!("../../../assets/fonts/ChakraPetch-Regular.ttf")),
    ("Chakra Petch Semibold", include_bytes!("../../../assets/fonts/ChakraPetch-SemiBold.ttf")),
    ("JetBrains Mono", include_bytes!("../../../assets/fonts/JetBrainsMono.ttf")),
];

/// The id of the font older layers called number `n`.
pub fn from_old(n: usize) -> Option<String> {
    KILN.get(n).map(|(name, _)| format!("kiln/{name}"))
}

/// Where a font comes from, in the order the picker lists them.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Source {
    /// Drawn in this project's Fonts module.
    Made,
    Kiln,
    File,
    Computer,
}

/// A font to pick.
#[derive(Clone, PartialEq, Debug)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub from: Source,
}

/// One file of a family: how heavy and whether it leans.
#[derive(Clone, Debug)]
struct Cut {
    path: PathBuf,
    index: u32,
    weight: u16,
    leans: bool,
}

/// The heaviness of ordinary and of bold letters, as font files count it.
const PLAIN: u16 = 400;
const BOLD: u16 = 700;
/// A cut at least this heavy passes for bold.
const HEAVY: u16 = 600;

/// A font ready to draw, and what of the asked look it does not have and has to be drawn: bold, a slant.
#[derive(Clone)]
pub struct Ready {
    pub letters: Arc<Letters>,
    pub thicken: bool,
    pub slant: bool,
}

/// Whether a font can be used now.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Ready,
    /// Being read or made; the default stands in for a moment.
    Coming,
    Missing,
}

/// A font of the Fonts module, made in the background: what it was made from, and its file.
struct Made {
    from: usize,
    bytes: Option<Arc<Vec<u8>>>,
}

#[derive(Default)]
struct Shelf {
    /// None until the computer's fonts have been read.
    computer: Option<Arc<BTreeMap<String, Vec<Cut>>>>,
    made: HashMap<String, Made>,
    /// Fonts picked as files, to keep them in the list.
    files: Vec<PathBuf>,
    /// The names in their own letters for the picker, by id; None while one is being drawn.
    samples: HashMap<String, Option<Arc<Sample>>>,
    /// By id, bold and italic.
    ready: HashMap<(String, bool, bool), Option<Ready>>,
}

static SHELF: LazyLock<Mutex<Shelf>> = LazyLock::new(Mutex::default);
/// Goes up when a font arrives or changes: what was laid out before may look different now.
static TURN: AtomicU64 = AtomicU64::new(0);
static LOOKING: AtomicBool = AtomicBool::new(false);

fn shelf() -> MutexGuard<'static, Shelf> {
    SHELF.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn turn() -> u64 {
    TURN.load(Ordering::Relaxed)
}

fn folders() -> Vec<PathBuf> {
    let home = |var: &str, rest: &str| std::env::var_os(var).map(|h| PathBuf::from(h).join(rest));
    if cfg!(windows) {
        [home("WINDIR", "Fonts"), home("LOCALAPPDATA", "Microsoft/Windows/Fonts")].into_iter().flatten().collect()
    } else {
        let shared = ["/usr/share/fonts", "/usr/local/share/fonts"].map(PathBuf::from);
        shared.into_iter().chain([home("HOME", ".local/share/fonts"), home("HOME", ".fonts")].into_iter().flatten()).collect()
    }
}

/// The family name of a font and its cut, from what its file says.
fn read_names(face: &ttf_parser::Face, path: &Path, index: u32) -> Option<(String, Cut)> {
    let named = |id: u16| face.names().into_iter().filter(|n| n.name_id == id).find_map(|n| n.to_string()).filter(|n| !n.is_empty());
    // The typographic family keeps all cuts together; the old one splits them into fours.
    let family = named(ttf_parser::name_id::TYPOGRAPHIC_FAMILY).or_else(|| named(ttf_parser::name_id::FAMILY))?;
    // Hidden system fonts.
    if family.starts_with('.') {
        return None;
    }
    let leans = face.is_italic() || face.is_oblique();
    Some((family, Cut { path: path.to_path_buf(), index, weight: face.weight().to_number(), leans }))
}

fn read_computer() -> BTreeMap<String, Vec<Cut>> {
    let mut files = vec![];
    let is_font = |p: &Path| p.extension().and_then(|e| e.to_str()).is_some_and(|e| EXTS.contains(&e.to_ascii_lowercase().as_str()));
    for dir in folders() {
        crate::util::files::files_into(&dir, &|_| false, &is_font, &mut files);
    }
    let mut out: BTreeMap<String, Vec<Cut>> = BTreeMap::new();
    for path in files {
        let Ok(bytes) = std::fs::read(&path) else { continue };
        for index in 0..ttf_parser::fonts_in_collection(&bytes).unwrap_or(1) {
            if let Some((family, cut)) = ttf_parser::Face::parse(&bytes, index).ok().and_then(|f| read_names(&f, &path, index)) {
                out.entry(family).or_default().push(cut);
            }
        }
    }
    out
}

/// The kinds of file a font can be picked from.
pub const EXTS: [&str; 4] = ["ttf", "otf", "ttc", "otc"];

/// Starts reading the computer's fonts, once. `list` has them when it is done.
pub fn look_for_fonts() {
    if LOOKING.swap(true, Ordering::Relaxed) {
        return;
    }
    // A test sees the same fonts on every computer.
    if cfg!(test) {
        shelf().computer = Some(Arc::default());
        return;
    }
    std::thread::spawn(|| {
        let found = Arc::new(read_computer());
        let mut shelf = shelf();
        shelf.computer = Some(found);
        shelf.ready.retain(|_, r| r.is_some());
        drop(shelf);
        TURN.fetch_add(1, Ordering::Relaxed);
    });
}

/// True once the computer's fonts are in `list`.
pub fn all_found() -> bool {
    shelf().computer.is_some()
}

/// What the Fonts module offers: each font's name, and what makes its file.
fn offered() -> Vec<(String, crate::project::assets::Provided)> {
    let all = crate::project::assets::provided_snapshot().1.into_iter().filter(|p| p.source == "fonts");
    all.map(|p| (p.name.strip_prefix("Font ").unwrap_or(&p.name).to_string(), p)).collect()
}

/// Every font there is: the project's own first, then Kiln's, files picked before, and the computer's by name.
pub fn list() -> Vec<Entry> {
    look_for_fonts();
    let entry = |id: String, name: &str, from| Entry { id, name: name.to_string(), from };
    let mut out: Vec<Entry> = offered().iter().map(|(name, _)| entry(format!("made/{name}"), name, Source::Made)).collect();
    out.extend(KILN.iter().map(|(name, _)| entry(format!("kiln/{name}"), name, Source::Kiln)));
    let shelf = shelf();
    out.extend(shelf.files.iter().map(|p| entry(format!("file/{}", p.display()), &file_name(p), Source::File)));
    if let Some(all) = &shelf.computer {
        out.extend(all.keys().map(|name| entry(format!("pc/{name}"), name, Source::Computer)));
    }
    out
}

fn file_name(p: &Path) -> String {
    p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The name a font is shown by.
pub fn name(id: &str) -> String {
    match id.split_once('/') {
        Some(("file", path)) => file_name(Path::new(path)),
        Some((_, name)) => name.to_string(),
        None => id.to_string(),
    }
}

/// Adds a font file to the list and gives its id.
pub fn add_file(path: &Path) -> anyhow::Result<String> {
    use anyhow::Context;
    let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    ttf_parser::Face::parse(&bytes, 0).with_context(|| format!("{} is not a font Kiln can read", path.display()))?;
    let mut shelf = shelf();
    if !shelf.files.iter().any(|p| p == path) {
        shelf.files.push(path.to_path_buf());
    }
    let id = format!("file/{}", path.display());
    shelf.ready.retain(|k, _| k.0 != id);
    Ok(id)
}

/// The cut of a family closest to what is asked.
fn closest(cuts: &[Cut], bold: bool, italic: bool) -> Option<&Cut> {
    let want = if bold { BOLD } else { PLAIN };
    cuts.iter().min_by_key(|c| (c.leans != italic, c.weight.abs_diff(want)))
}

fn from_bytes(bytes: Vec<u8>, index: u32) -> Option<Arc<Letters>> {
    Letters::with(FontData { index, ..FontData::from_owned(bytes) }).map(Arc::new)
}

/// Makes a font of the Fonts module in the background when it is new or was drawn on since.
fn watch_made(name: &str) {
    let Some((_, font)) = offered().into_iter().find(|(n, _)| n == name) else { return };
    let from = Arc::as_ptr(&font.files).cast::<()>() as usize;
    {
        let mut shelf = shelf();
        if shelf.made.get(name).is_some_and(|m| m.from == from) {
            return;
        }
        let bytes = shelf.made.remove(name).and_then(|m| m.bytes);
        shelf.made.insert(name.to_string(), Made { from, bytes });
    }
    let name = name.to_string();
    std::thread::spawn(move || {
        let bytes = (font.files)().into_iter().next().map(|f| Arc::new(f.1));
        let mut shelf = shelf();
        let Some(m) = shelf.made.get_mut(&name).filter(|m| m.from == from) else { return };
        if bytes.is_none() || m.bytes == bytes {
            return;
        }
        m.bytes = bytes;
        let id = format!("made/{name}");
        shelf.ready.retain(|k, _| k.0 != id);
        drop(shelf);
        TURN.fetch_add(1, Ordering::Relaxed);
    });
}

fn make(id: &str, bold: bool, italic: bool) -> Option<Ready> {
    let drawn = |letters| Ready { letters, thicken: bold, slant: italic };
    let cut = |cuts: &[Cut]| {
        let c = closest(cuts, bold, italic)?;
        let letters = from_bytes(std::fs::read(&c.path).ok()?, c.index)?;
        Some(Ready { letters, thicken: bold && c.weight < HEAVY, slant: italic && !c.leans })
    };
    match id.split_once('/')? {
        ("kiln", name) => {
            // Its bold is a font of its own where there is one.
            let heavier = if name == "Chakra Petch" && bold { "Chakra Petch Semibold" } else { name };
            let (_, bytes) = KILN.iter().find(|(n, _)| *n == heavier)?;
            let letters = Letters::with(FontData::from_static(bytes)).map(Arc::new)?;
            Some(Ready { letters, thicken: bold && heavier == name, slant: italic })
        }
        ("made", name) => {
            let bytes = shelf().made.get(name)?.bytes.clone()?;
            from_bytes(bytes.to_vec(), 0).map(drawn)
        }
        ("file", path) => from_bytes(font_file(path)?, 0).map(drawn),
        ("pc", name) => {
            let all = shelf().computer.clone()?;
            cut(all.get(name)?)
        }
        _ => None,
    }
}

/// The bytes of a font file a document names. The document may come from anyone, so nothing is read from other computers
/// (a network share), nor from what is no ordinary file, nor more than a font can be.
fn font_file(path: &str) -> Option<Vec<u8>> {
    /// Fonts with every Chinese, Japanese and Korean letter are around 100 MB.
    const MOST: u64 = 256 << 20;
    if path.starts_with(r"\\") || path.starts_with("//") {
        return None;
    }
    let about = std::fs::metadata(path).ok()?;
    if !about.is_file() || about.len() > MOST { None } else { std::fs::read(path).ok() }
}

fn find(id: &str, bold: bool, italic: bool) -> Option<Ready> {
    match id.split_once('/') {
        Some(("made", name)) => watch_made(name),
        Some(("pc", _)) => look_for_fonts(),
        _ => {}
    }
    let key = (id.to_string(), bold, italic);
    if let Some(known) = shelf().ready.get(&key) {
        return known.clone();
    }
    let made = make(id, bold, italic);
    shelf().ready.insert(key, made.clone());
    made
}

/// A font's name in its own letters: how much of each pixel they cover.
pub struct Sample {
    pub w: usize,
    pub h: usize,
    pub cover: Vec<u8>,
}

/// The name of font `id` in its own letters, `em` pixels big; None until it is drawn, which happens in the background. The
/// font is not kept, so looking through hundreds of them costs no memory.
pub fn sample(id: &str, em: f32) -> Option<Arc<Sample>> {
    let key = format!("{id} {em}");
    {
        let mut shelf = shelf();
        if let Some(known) = shelf.samples.get(&key) {
            return known.clone();
        }
        shelf.samples.insert(key.clone(), None);
    }
    let id = id.to_string();
    rayon::spawn(move || {
        let made =
            if id.starts_with("made/") { get(&id, false, false) } else { make(&id, false, false).or_else(|| get(&id, false, false)) };
        let Some(font) = made else { return };
        let shown = name(&id);
        let (up, wide) = (font.letters.ascent(em), font.letters.width(&shown, em));
        // Some fonts reach far past their line.
        let (w, h) = ((wide.ceil() as usize + 4).clamp(1, 2048), (font.letters.line(em).ceil() as usize + 4).clamp(1, 512));
        let mut cover = vec![0; w * h];
        font.letters.draw(&shown, (2.0, up + 2.0), em, |x, y, c| {
            if let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y))
                && x < w
                && y < h
            {
                let p = &mut cover[y * w + x];
                *p = (*p).max((c.clamp(0.0, 1.0) * 255.0) as u8);
            }
        });
        shelf().samples.insert(key, Some(Arc::new(Sample { w, h, cover })));
    });
    None
}

/// The font `id` to draw with; the default where it is not there (yet). None only when not even that can be read.
pub fn get(id: &str, bold: bool, italic: bool) -> Option<Ready> {
    find(id, bold, italic).or_else(|| find(DEFAULT, bold, italic))
}

pub fn state(id: &str) -> State {
    if find(id, false, false).is_some() {
        return State::Ready;
    }
    let coming = match id.split_once('/') {
        Some(("made", name)) => offered().iter().any(|(n, _)| n == name),
        Some(("pc", _)) => !all_found(),
        _ => false,
    };
    if coming { State::Coming } else { State::Missing }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/lettering/fonts/tests.rs"]
mod tests;
