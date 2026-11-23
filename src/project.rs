use crate::{doc::*, gpu::*};
use anyhow::Result;
use rayon::prelude::*;
use std::{collections::HashMap, io::{Read, Write}, path::Path, sync::Arc};

pub fn png(w: u32, h: u32, px: &[u8], color: image::ExtendedColorType) -> Result<Vec<u8>> { use image::ImageEncoder; let mut o = Vec::new(); image::codecs::png::PngEncoder::new_with_quality(&mut o, image::codecs::png::CompressionType::Fast, image::codecs::png::FilterType::Sub).write_image(px, w, h, color)?; Ok(o) }
pub fn decode_rgba(b: &[u8]) -> Option<(u32, u32, Vec<u8>)> { let r = image::load_from_memory(b).ok()?.to_rgba8(); Some((r.width(), r.height(), r.into_raw())) }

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
pub fn note_damage(what: impl Into<String>) { if let Ok(mut d) = DAMAGE.lock() { d.push(what.into()); } }
pub fn take_damage() -> Vec<String> { DAMAGE.lock().map(|mut d| std::mem::take(&mut *d)).unwrap_or_default() }
pub fn parse<T: serde::de::DeserializeOwned>(b: &[u8]) -> Option<T> { match serde_json::from_slice(b) { Ok(v) => Some(v), Err(e) => { note_damage(e.to_string()); None } } }
pub fn keep_backup(path: &Path) { if !path.exists() { return; } let Some(n) = path.file_name() else { return }; let bak = path.with_file_name(format!("{}.bak", n.to_string_lossy())); let _ = std::fs::remove_file(&bak); let _ = std::fs::hard_link(path, &bak); }
pub fn write_atomic(path: &Path, fill: impl FnOnce(&mut std::fs::File) -> Result<()>) -> Result<()> {
    if let Some(d) = path.parent().filter(|d| !d.as_os_str().is_empty()) { std::fs::create_dir_all(d)?; }
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "file".into());
    let tmp = path.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    let r = (|| -> Result<()> { let mut f = std::fs::File::create(&tmp)?; fill(&mut f)?; f.sync_all()?; drop(f); std::fs::rename(&tmp, path)?; Ok(()) })();
    if r.is_err() { let _ = std::fs::remove_file(&tmp); }
    #[cfg(unix)] if r.is_ok() { if let Some(d) = path.parent().filter(|d| !d.as_os_str().is_empty()) { if let Ok(f) = std::fs::File::open(d) { let _ = f.sync_all(); } } }
    r
}
pub fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> Result<()> { write_atomic(path, |f| { f.write_all(bytes)?; Ok(()) }) }

/// Project files are format 2: a zip with a `manifest.json` that says which Kiln wrote it. Files without one are format 1 and load as before.
pub const FORMAT: u32 = 2;
pub fn manifest() -> Vec<u8> { serde_json::to_vec_pretty(&serde_json::json!({"format": FORMAT, "kiln": crate::update::VERSION})).unwrap_or_default() }
pub fn format_of(e: &HashMap<String, Vec<u8>>) -> u32 { e.get("manifest.json").and_then(|b| serde_json::from_slice::<serde_json::Value>(b).ok()).and_then(|v| v["format"].as_u64()).unwrap_or(1) as u32 }

pub fn write_zip(path: &Path, entries: &[(String, Vec<u8>)]) -> Result<()> {
    let mut all: Vec<(String, Vec<u8>)> = entries.to_vec(); all.retain(|e| e.0 != "manifest.json"); all.push(("manifest.json".into(), manifest())); let entries = &all[..];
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
    if format_of(&out) > FORMAT { note_damage(format!("This project was saved by a newer Kiln (format {}). Some of it may not load; update Kiln before saving over it", format_of(&out))); }
    Ok(out)
}

#[cfg(test)]
mod format_tests {
    use super::*;
    #[test] fn zip_gets_a_manifest_and_old_files_still_load() {
        let d = std::env::temp_dir().join(format!("kiln-fmt-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap();
        let p = d.join("a.kiln"); write_zip(&p, &[("doc.json".into(), b"{}".to_vec()), ("manifest.json".into(), b"stale".to_vec())]).unwrap(); let e = read_zip(&p).unwrap(); assert_eq!(format_of(&e), 2); assert_eq!(e["doc.json"], b"{}".to_vec()); assert_eq!(e.len(), 2);
        let old = d.join("old.kiln"); { let f = std::fs::File::create(&old).unwrap(); let mut z = zip::ZipWriter::new(f); z.start_file("doc.json", zip::write::SimpleFileOptions::default()).unwrap(); z.write_all(b"{}").unwrap(); z.finish().unwrap(); } assert_eq!(format_of(&read_zip(&old).unwrap()), 1);
        let _ = take_damage(); let fut = d.join("fut.kiln"); { let f = std::fs::File::create(&fut).unwrap(); let mut z = zip::ZipWriter::new(f); z.start_file("manifest.json", zip::write::SimpleFileOptions::default()).unwrap(); z.write_all(br#"{"format":9}"#).unwrap(); z.finish().unwrap(); } read_zip(&fut).unwrap(); assert!(take_damage().iter().any(|m| m.contains("newer Kiln")));
        let _ = std::fs::remove_dir_all(&d);
    }
}
