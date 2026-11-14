//! Modules that come as separate files. On Linux, Kiln's engine is a shared library and these modules are small files linked
//! against it (crates under `modules/`). They are downloaded into `<data>/plugins/` when the user adds one to the wall, loaded into
//! the running window, and fetched again automatically after Kiln updates (a module file only fits the exact engine it was built
//! with). In the all-in-one build (Windows, tests) every module is compiled in and nothing here is used.
use crate::{gpu::Gpu, tabs::Tab};
use eframe::egui_wgpu;
use std::{path::{Path, PathBuf}, sync::{mpsc, Mutex}};

/// Modules that are separate files when the engine is built with the `plugins` feature.
pub const SEPARATE: &[&str] = &["fonts", "scribe", "present", "database", "board", "notes", "mind", "pixel", "cut"];
/// A module file must say it was built for exactly this engine.
pub const ABI: &str = concat!("kiln-", env!("CARGO_PKG_VERSION"));
pub type Make = fn(&Gpu, &egui_wgpu::RenderState) -> Box<dyn Tab>;
/// What a module file hands over: which engine it was built for, its module id and a constructor per workspace.
pub struct Export { pub abi: &'static str, pub module: &'static str, pub tabs: Vec<(&'static str, Make)> }
/// The function every module file exports.
pub const ENTRY: &[u8] = b"kiln_module";

struct Loaded { module: &'static str, tabs: Vec<(&'static str, Make)> }
static LOADED: Mutex<Vec<Loaded>> = Mutex::new(Vec::new());
/// Loaded libraries are never closed: their code may be running in the window at any time.
static LIBS: Mutex<Vec<libloading::Library>> = Mutex::new(Vec::new());

/// Is this module a separate file in this build?
pub fn separate(id: &str) -> bool { cfg!(feature = "plugins") && SEPARATE.contains(&id) }
pub fn loaded(id: &str) -> bool { LOADED.lock().is_ok_and(|l| l.iter().any(|x| x.module == id)) }
/// The constructor of a workspace that came from a module file.
pub fn maker(tab: &str) -> Option<Make> { LOADED.lock().ok()?.iter().flat_map(|l| l.tabs.iter()).find(|t| t.0 == tab).map(|t| t.1) }

pub fn dir(data: &Path) -> PathBuf { data.join("plugins") }
pub fn file_name(id: &str) -> String { if cfg!(windows) { format!("kiln_{id}.dll") } else { format!("libkiln_{id}.so") } }
/// The release download for a module, for this exact version of Kiln.
pub fn asset(id: &str) -> String { format!("kiln-{id}-{}-{}", env!("CARGO_PKG_VERSION"), if cfg!(windows) { "windows-x86_64.dll" } else { "linux-x86_64.so" }) }

/// Load one module file. Returns the module id it provides.
pub fn load(path: &Path) -> Result<&'static str, String> {
    // Safety: module files are built from this repository against this exact engine (checked by `ABI` below and by the dynamic linker,
    // which refuses a file whose engine symbols do not match). Loading runs no code besides the entry point.
    let lib = unsafe { libloading::Library::new(path) }.map_err(|e| format!("built for another version of Kiln, or damaged ({e})"))?;
    let entry: libloading::Symbol<fn() -> Export> = unsafe { lib.get(ENTRY) }.map_err(|_| "not a Kiln module".to_string())?;
    let ex = entry();
    if ex.abi != ABI { return Err(format!("built for {} but this is {ABI}", ex.abi)); }
    let id = ex.module;
    if let Ok(mut l) = LOADED.lock() { if !l.iter().any(|x| x.module == id) { l.push(Loaded { module: id, tabs: ex.tabs }); } }
    if let Ok(mut libs) = LIBS.lock() { libs.push(lib); }
    Ok(id)
}
/// Load every module file in the data folder; files that do not fit this engine are left for `fetch` to replace.
pub fn load_all(data: &Path) -> Vec<(String, String)> {
    let mut bad = vec![]; if !cfg!(feature = "plugins") { return bad; }
    let Ok(rd) = std::fs::read_dir(dir(data)) else { return bad };
    for e in rd.flatten() { let p = e.path(); if p.extension().is_some_and(|x| x == "so" || x == "dll") { if let Err(err) = load(&p) { bad.push((p.display().to_string(), err)); } } }
    bad
}

/// Download a module file for this version and load it (on a worker thread). The answer arrives on the returned channel.
pub fn fetch(id: &'static str, data: PathBuf, ctx: eframe::egui::Context) -> mpsc::Receiver<Result<(), String>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let r = (|| -> Result<(), String> {
            let url = format!("https://github.com/{}/releases/download/v{}/{}", crate::update::REPO, env!("CARGO_PKG_VERSION"), asset(id));
            let mut resp = ureq::get(&url).header("User-Agent", "kiln").call().map_err(|e| match e { ureq::Error::StatusCode(404) => format!("there is no download of it for Kiln {} yet", env!("CARGO_PKG_VERSION")), e => e.to_string() })?;
            let bytes = resp.body_mut().with_config().limit(256 << 20).read_to_vec().map_err(|e| e.to_string())?;
            if bytes.len() < 4096 { return Err("the download was incomplete".into()); }
            // written beside its final name and renamed, so a half-written file is never loaded
            let to = dir(&data).join(file_name(id)); crate::project::write_bytes_atomic(&to, &bytes).map_err(|e| e.to_string())?;
            load(&to).map(|_| ())
        })();
        let _ = tx.send(r); ctx.request_repaint();
    });
    rx
}
