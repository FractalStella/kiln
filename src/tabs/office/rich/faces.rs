use eframe::egui::{self, FontFamily};
use std::{cell::RefCell, collections::{BTreeMap, HashSet}, path::{Path, PathBuf}, sync::{Arc, Mutex, OnceLock}};

#[derive(Clone, Debug, Default)]
pub struct Face { pub regular: PathBuf, pub bold: Option<PathBuf> }

pub fn folders() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = ["/usr/share/fonts", "/usr/local/share/fonts", "C:\\Windows\\Fonts", "/System/Library/Fonts", "/Library/Fonts"].iter().map(PathBuf::from).collect();
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) { out.push(home.join(".local/share/fonts")); out.push(home.join(".fonts")); out.push(home.join("Library/Fonts")); }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") { out.push(PathBuf::from(local).join("Microsoft\\Windows\\Fonts")); }
    out
}
pub fn own_folder() -> Option<PathBuf> { crate::shell::data_dir(cfg!(test)).map(|d| d.join("fonts")) }

pub fn identify(bytes: &[u8]) -> Option<(String, bool, bool)> {
    let face = ttf_parser::Face::parse(bytes, 0).ok()?;
    let name = |id: u16| face.names().into_iter().filter(|n| n.name_id == id && n.is_unicode()).find_map(|n| n.to_string());
    let family = name(ttf_parser::name_id::TYPOGRAPHIC_FAMILY).or_else(|| name(ttf_parser::name_id::FAMILY))?;
    let style = name(ttf_parser::name_id::TYPOGRAPHIC_SUBFAMILY).or_else(|| name(ttf_parser::name_id::SUBFAMILY)).unwrap_or_default().to_lowercase();
    let italic = face.is_italic() || style.contains("italic") || style.contains("oblique");
    let plain = matches!(style.as_str(), "regular" | "book" | "roman" | "normal" | "");
    let bold = style == "bold";
    if !plain && !bold && !italic { return None; }
    face.glyph_index('a')?;
    ab_glyph::FontRef::try_from_slice(bytes).ok()?;
    Some((family, bold, italic))
}

pub fn scan(dirs: &[PathBuf]) -> BTreeMap<String, Face> {
    let mut files = vec![]; let mut left: Vec<(PathBuf, u8)> = dirs.iter().map(|d| (d.clone(), 0)).collect();
    while let Some((dir, depth)) = left.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for e in entries.flatten() { let p = e.path(); if p.is_dir() { if depth < 4 { left.push((p, depth + 1)); } } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("ttf") || x.eq_ignore_ascii_case("otf")) { files.push(p); } }
        if files.len() > 6000 { break; }
    }
    files.sort();
    let mut found: BTreeMap<String, (Option<PathBuf>, Option<PathBuf>)> = BTreeMap::new();
    for path in files {
        if std::fs::metadata(&path).map_or(true, |m| m.len() > 8_000_000) { continue; }
        let Ok(bytes) = std::fs::read(&path) else { continue };
        let Some((family, bold, italic)) = identify(&bytes) else { continue };
        if italic { continue; }
        let slot = found.entry(family).or_default();
        let at = if bold { &mut slot.1 } else { &mut slot.0 };
        if at.is_none() { *at = Some(path); }
    }
    found.into_iter().filter_map(|(name, (regular, bold))| regular.map(|regular| (name, Face { regular, bold }))).collect()
}

static LIST: OnceLock<Mutex<Option<Arc<BTreeMap<String, Face>>>>> = OnceLock::new();
static SCANNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn all(ctx: &egui::Context) -> Option<Arc<BTreeMap<String, Face>>> {
    let list = LIST.get_or_init(|| Mutex::new(None));
    let have = list.lock().ok()?.clone();
    if have.is_none() && !SCANNING.swap(true, std::sync::atomic::Ordering::SeqCst) {
        let wake = ctx.clone(); let mut dirs = folders(); dirs.extend(own_folder());
        std::thread::spawn(move || { let made = Arc::new(scan(&dirs)); if let Some(l) = LIST.get() && let Ok(mut l) = l.lock() { *l = Some(made); } SCANNING.store(false, std::sync::atomic::Ordering::SeqCst); wake.request_repaint(); });
    }
    have
}

pub fn import(path: &Path, into: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let (family, _, _) = identify(&bytes).ok_or("That file is not a TrueType or OpenType font Kiln can use")?;
    std::fs::create_dir_all(into).map_err(|e| e.to_string())?;
    std::fs::write(into.join(path.file_name().ok_or("That path has no file name")?), &bytes).map_err(|e| e.to_string())?;
    if let Some(l) = LIST.get() && let Ok(mut l) = l.lock() { *l = None; }
    Ok(family)
}

thread_local! {
    static WANTED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static READY: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}
fn key(name: &str, bold: bool) -> String { format!("face{}:{name}", if bold { "-b" } else { "" }) }

pub fn family(name: &str, bold: bool) -> Option<FontFamily> {
    if READY.with(|r| r.borrow().contains(name)) { return Some(FontFamily::Name(key(name, bold).into())); }
    WANTED.with(|w| w.borrow_mut().insert(name.to_string()));
    None
}

pub fn begin_frame(ctx: &egui::Context) {
    let wanted: Vec<String> = WANTED.with(|w| w.borrow().iter().cloned().collect());
    if wanted.is_empty() { return; }
    let present: HashSet<String> = ctx.fonts(|f| wanted.iter().filter(|n| f.definitions().families.contains_key(&FontFamily::Name(key(n, false).into()))).cloned().collect());
    READY.with(|r| *r.borrow_mut() = present.clone());
    let missing: Vec<&String> = wanted.iter().filter(|n| !present.contains(*n)).collect();
    if missing.is_empty() { return; }
    let Some(list) = all(ctx) else { return };
    let mut defs = ctx.fonts(|f| f.definitions().clone()); let mut changed = false;
    for name in missing {
        let Some(face) = list.get(name.as_str()) else { continue };
        let Ok(regular) = std::fs::read(&face.regular) else { continue };
        let bold = face.bold.as_ref().and_then(|p| std::fs::read(p).ok());
        for (is_bold, bytes) in [(false, regular.clone()), (true, bold.unwrap_or(regular))] {
            let id = key(name, is_bold);
            defs.font_data.insert(id.clone(), egui::FontData::from_owned(bytes).into());
            defs.families.insert(FontFamily::Name(id.clone().into()), vec![id, "inter".into(), "jbmono".into()]);
        }
        changed = true;
    }
    if changed { ctx.set_fonts(defs); ctx.request_repaint(); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn bundled_fonts_are_named_and_a_folder_scan_pairs_bold_with_regular() {
        let regular = include_bytes!("../../../../assets/fonts/ChakraPetch-Regular.ttf"); let (family, bold, italic) = identify(regular).unwrap(); assert!(family.contains("Chakra") && !bold && !italic, "{family}");
        assert!(identify(b"not a font").is_none());
        let d = std::env::temp_dir().join(format!("kiln-faces-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(d.join("sub")).unwrap();
        std::fs::write(d.join("sub/a.ttf"), regular).unwrap(); std::fs::write(d.join("junk.ttf"), b"junk").unwrap();
        let list = scan(std::slice::from_ref(&d)); assert_eq!(list.len(), 1); assert_eq!(list.keys().next(), Some(&family));
        let target = d.join("mine"); assert_eq!(import(&d.join("sub/a.ttf"), &target).unwrap(), family); assert!(target.join("a.ttf").is_file()); assert!(import(&d.join("junk.ttf"), &target).is_err());
        let _ = std::fs::remove_dir_all(d);
    }
}
