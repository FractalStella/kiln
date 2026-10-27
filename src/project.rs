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

pub fn write_zip(path: &Path, entries: &[(String, Vec<u8>)]) -> Result<()> {
    let tmp = path.with_extension("kiln.tmp"); let f = std::fs::File::create(&tmp)?; let mut z = zip::ZipWriter::new(f);
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (n, b) in entries { z.start_file(n, opt)?; z.write_all(b)?; }
    z.finish()?; std::fs::rename(&tmp, path)?; Ok(())
}
pub fn read_zip(path: &Path) -> Result<HashMap<String, Vec<u8>>> {
    let f = std::fs::File::open(path)?; let mut z = zip::ZipArchive::new(f)?; let mut out = HashMap::new();
    let names: Vec<String> = z.file_names().filter_map(|s| s.ok().map(|c| c.to_string())).collect();
    for n in names { let mut b = Vec::new(); z.by_name(&n)?.read_to_end(&mut b)?; out.insert(n, b); }
    Ok(out)
}
