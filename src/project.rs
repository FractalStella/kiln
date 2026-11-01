//! `.kiln` project files: one zip holding every tab's entries (namespaced by tab id) plus the shared texture library.
use crate::{doc::*, gpu::*};
use anyhow::Result;
use rayon::prelude::*;
use std::{collections::HashMap, io::{Read, Write}, path::Path, sync::Arc};

pub fn png(w: u32, h: u32, px: &[u8], color: image::ExtendedColorType) -> Result<Vec<u8>> { use image::ImageEncoder; let mut o = Vec::new(); image::codecs::png::PngEncoder::new_with_quality(&mut o, image::codecs::png::CompressionType::Fast, image::codecs::png::FilterType::Sub).write_image(px, w, h, color)?; Ok(o) }
pub fn decode_rgba(b: &[u8]) -> Option<(u32, u32, Vec<u8>)> { let r = image::load_from_memory(b).ok()?.to_rgba8(); Some((r.width(), r.height(), r.into_raw())) }

/// Rig 2D document -> entries (doc.json, layer/N.png, mask/N.png); pixels are read back from the GPU.
pub fn entries(g: &Gpu, doc: &Doc) -> Vec<(String, Vec<u8>)> {
    let mut masks: Vec<Arc<GpuMask>> = vec![]; let json = doc.project_json(&mut masks);
    let layer_px: Vec<(usize, u32, u32, Vec<u8>)> = doc.nodes.iter().enumerate().filter_map(|(i, n)| if let Kind::Layer(l) = &n.kind { Some((i, l.w, l.h, g.read_tex(&l.color, 4))) } else { None }).collect();
    let mask_px: Vec<(usize, u32, u32, Vec<u8>)> = masks.iter().enumerate().map(|(i, m)| (i, m.tex.w, m.tex.h, g.read_tex(&m.tex, 1))).collect();
    let mut out = vec![("doc.json".to_string(), json.into_bytes())];
    out.extend(layer_px.into_par_iter().map(|(i, w, h, px)| (format!("layer/{i}.png"), png(w, h, &px, image::ExtendedColorType::Rgba8).unwrap_or_default())).collect::<Vec<_>>());
    out.extend(mask_px.into_par_iter().map(|(i, w, h, px)| (format!("mask/{i}.png"), png(w, h, &px, image::ExtendedColorType::L8).unwrap_or_default())).collect::<Vec<_>>());
    out
}
pub fn from_entries(g: &Gpu, e: &HashMap<String, Vec<u8>>) -> Result<Doc> {
    let json = std::str::from_utf8(e.get("doc.json").ok_or_else(|| anyhow::anyhow!("no doc.json"))?)?;
    let dec: HashMap<&String, (u32, u32, Vec<u8>)> = e.par_iter().filter(|(n, _)| n.ends_with(".png")).filter_map(|(n, b)| { let im = image::load_from_memory(b).ok()?; if n.starts_with("mask/") { let l = im.to_luma8(); Some((n, (l.width(), l.height(), l.into_raw()))) } else { let r = im.to_rgba8(); Some((n, (r.width(), r.height(), r.into_raw()))) } }).collect();
    Doc::from_project(g, json, &|id| dec.get(&format!("layer/{id}.png")).cloned(), &|i| dec.get(&format!("mask/{i}.png")).map(|(w, h, a)| LoadedMask { w: *w, h: *h, a: a.clone() }))
}

static DAMAGE: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
/// Note that part of the project being opened could not be read; the shell tells the user and protects the file from being saved over.
pub fn note_damage(what: impl Into<String>) { if let Ok(mut d) = DAMAGE.lock() { d.push(what.into()); } }
pub fn take_damage() -> Vec<String> { DAMAGE.lock().map(|mut d| std::mem::take(&mut *d)).unwrap_or_default() }
/// Read a piece of a project. A failure is recorded instead of silently dropping the data.
pub fn parse<T: serde::de::DeserializeOwned>(b: &[u8]) -> Option<T> { match serde_json::from_slice(b) { Ok(v) => Some(v), Err(e) => { note_damage(e.to_string()); None } } }
/// Keep what is at `path` as `<name>.bak` before it is replaced. Costs nothing: the old data just gets a second name.
pub fn keep_backup(path: &Path) { if !path.exists() { return; } let Some(n) = path.file_name() else { return }; let bak = path.with_file_name(format!("{}.bak", n.to_string_lossy())); let _ = std::fs::remove_file(&bak); let _ = std::fs::hard_link(path, &bak); }
/// Crash-safe write: `fill` writes into a temp file next to `path`, which is flushed to disk (`sync_all`) and renamed over `path`.
/// On any error the temp file is removed and `path` is left untouched.
pub fn write_atomic(path: &Path, fill: impl FnOnce(&mut std::fs::File) -> Result<()>) -> Result<()> {
    if let Some(d) = path.parent().filter(|d| !d.as_os_str().is_empty()) { std::fs::create_dir_all(d)?; }
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "file".into());
    let tmp = path.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    let r = (|| -> Result<()> { let mut f = std::fs::File::create(&tmp)?; fill(&mut f)?; f.sync_all()?; drop(f); std::fs::rename(&tmp, path)?; Ok(()) })();
    if r.is_err() { let _ = std::fs::remove_file(&tmp); }
    #[cfg(unix)] if r.is_ok() { if let Some(d) = path.parent().filter(|d| !d.as_os_str().is_empty()) { if let Ok(f) = std::fs::File::open(d) { let _ = f.sync_all(); } } }
    r
}
/// [`write_atomic`] for a byte buffer.
pub fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> Result<()> { write_atomic(path, |f| { f.write_all(bytes)?; Ok(()) }) }

pub fn write_zip(path: &Path, entries: &[(String, Vec<u8>)]) -> Result<()> {
    write_atomic(path, |f| {
        let mut z = zip::ZipWriter::new(std::io::BufWriter::new(f)); let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored).large_file(entries.iter().any(|e| e.1.len() as u64 >= u32::MAX as u64));
        for (n, b) in entries { z.start_file(n, opt)?; z.write_all(b)?; }
        z.finish()?.flush()?; Ok(())
    })
}
pub fn read_zip(path: &Path) -> Result<HashMap<String, Vec<u8>>> {
    let f = std::fs::File::open(path)?; let mut z = zip::ZipArchive::new(f)?; let mut out = HashMap::new();
    let names: Vec<String> = z.file_names().filter_map(|s| s.ok().map(|c| c.to_string())).collect();
    for n in names { let mut b = Vec::new(); z.by_name(&n)?.read_to_end(&mut b)?; out.insert(n, b); }
    Ok(out)
}
