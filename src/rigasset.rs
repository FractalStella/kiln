//! Rig assets: a Rig 2D character baked into sprite sheets (one per clip, all the same frame size so clips line up) and kept in Kiln's
//! data folder (`rig_assets/<name>/asset.json` + `<clip>.png`). Level places them as animated Sprite3D props (moving trees, flags...),
//! Scenes plays them as the characters of a scene viewer. Both export them to Godot as SpriteFrames (`sprite_frames`).
use crate::{doc::Doc, export, gpu::Compositor};
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Clip { pub name: String, /** sheet file next to asset.json */ pub file: String, pub frames: usize, pub cols: usize, pub fps: f32, pub looping: bool }
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Asset { pub name: String, /** frame size in px */ pub fw: u32, pub fh: u32, /** where the rig's origin sits in a frame, px from the top-left */ pub origin: [f32; 2], pub clips: Vec<Clip> }
impl Asset {
    pub fn clip(&self, name: &str) -> Option<&Clip> { self.clips.iter().find(|c| c.name == name) }
    pub fn dir(&self) -> Option<PathBuf> { root().map(|r| r.join(export::slug(&self.name))) }
}

/// The folder holding every rig asset.
pub fn root() -> Option<PathBuf> { crate::shell::data_dir(false).map(|d| d.join("rig_assets")) }
/// Every saved rig asset, by name.
pub fn list() -> Vec<Asset> {
    let Some(r) = root() else { return vec![] }; let Ok(rd) = std::fs::read_dir(r) else { return vec![] };
    let mut v: Vec<Asset> = rd.flatten().filter_map(|e| std::fs::read(e.path().join("asset.json")).ok()).filter_map(|b| serde_json::from_slice(&b).ok()).collect();
    v.sort_by_key(|a| a.name.to_lowercase()); v
}
pub fn load(name: &str) -> Option<Asset> { let d = root()?.join(export::slug(name)); serde_json::from_slice(&std::fs::read(d.join("asset.json")).ok()?).ok() }
/// A clip's sheet as RGBA.
pub fn sheet(a: &Asset, clip: &Clip) -> Option<(u32, u32, Vec<u8>)> { crate::project::decode_rgba(&std::fs::read(a.dir()?.join(&clip.file)).ok()?) }
/// One frame of a clip (straight RGBA, `fw x fh`).
pub fn frame(a: &Asset, clip: &Clip, f: usize) -> Option<(u32, u32, Vec<u8>)> {
    let (sw, _, px) = sheet(a, clip)?; let cols = clip.cols.max(1); let (cx, cy) = ((f % cols) as u32 * a.fw, (f / cols) as u32 * a.fh);
    let mut out = vec![0u8; (a.fw * a.fh * 4) as usize];
    for y in 0..a.fh { let s = (((cy + y) * sw + cx) * 4) as usize; let d = (y * a.fw * 4) as usize; if s + (a.fw * 4) as usize <= px.len() { out[d..d + (a.fw * 4) as usize].copy_from_slice(&px[s..s + (a.fw * 4) as usize]); } }
    Some((a.fw, a.fh, out))
}
/// The first frame of the first clip: the asset's thumbnail and its still in the Level view.
pub fn thumb(a: &Asset) -> Option<(u32, u32, Vec<u8>)> { frame(a, a.clips.first()?, 0) }

/// Bake every clip of a rig into sheets at `scale` (lowered so no sheet passes 8192 px) and save it as the asset `name`.
pub fn bake(c: &mut Compositor, doc: &Doc, name: &str, scale: f32, prog: Option<&export::Progress>) -> Result<Asset> {
    if doc.anims.is_empty() { bail!("the rig has no animation clips yet"); }
    // one rectangle for every clip, so switching clips never makes the character jump
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for a in &doc.anims { if let Some(b) = export::anim_bounds(doc, a) { x0 = x0.min(b.0); y0 = y0.min(b.1); x1 = x1.max(b.2); y1 = y1.max(b.3); } }
    if x0 > x1 { bail!("nothing to render"); }
    let mut scale = scale.max(0.02);
    for a in &doc.anims { let nf = a.frames().max(1); let cols = (nf as f32).sqrt().ceil(); let rows = (nf as f32 / cols).ceil(); scale = scale.min(8192.0 / (cols * (x1 - x0)).max(1.0)).min(8192.0 / (rows * (y1 - y0)).max(1.0)); }
    let Some(dir) = root().map(|r| r.join(export::slug(name))) else { bail!("no data folder") };
    let _ = std::fs::remove_dir_all(&dir); std::fs::create_dir_all(&dir)?;
    let (fw, fh) = (((x1 - x0) * scale).round().max(1.0) as u32, ((y1 - y0) * scale).round().max(1.0) as u32);
    let mut clips = vec![]; let mut used = std::collections::HashSet::new();
    for a in &doc.anims {
        let nf = a.frames().max(1); let cols = (nf as f32).sqrt().ceil() as usize; let rows = nf.div_ceil(cols);
        let mut px = vec![0u8; cols * fw as usize * rows * fh as usize * 4];
        export::render_frames_in(c, doc, a, scale, nf, a.fps, prog, (x0, y0, x1, y1), |f, fr| {
            let (cx, cy) = ((f % cols) * fw as usize, (f / cols) * fh as usize);
            for y in 0..fh as usize { let d = ((cy + y) * cols * fw as usize + cx) * 4; px[d..d + fw as usize * 4].copy_from_slice(&fr[y * fw as usize * 4..(y + 1) * fw as usize * 4]); }
            Ok(()) })?;
        let mut file = format!("{}.png", export::slug(&a.name)); let mut k = 2; while !used.insert(file.clone()) { file = format!("{}_{k}.png", export::slug(&a.name)); k += 1; }
        std::fs::write(dir.join(&file), crate::project::png(cols as u32 * fw, rows as u32 * fh, &px, image::ExtendedColorType::Rgba8)?)?;
        clips.push(Clip { name: a.name.clone(), file, frames: nf, cols, fps: a.fps, looping: a.looping });
    }
    let asset = Asset { name: name.to_string(), fw, fh, origin: [-x0 * scale, y1 * scale], clips };
    std::fs::write(dir.join("asset.json"), serde_json::to_vec_pretty(&asset)?)?; Ok(asset)
}

/// Godot files for an asset placed under `rel` (a folder relative to the export root, e.g. "rigs/tree") whose res path is `res`:
/// the sheets and `<rel>/<slug>.tres`, a SpriteFrames with one animation per clip. Returns the files and the .tres res path.
pub fn sprite_frames(a: &Asset, rel: &str, res: &str) -> Result<(Vec<(String, Vec<u8>)>, String)> {
    let Some(dir) = a.dir() else { bail!("no data folder") }; let rel = rel.trim_end_matches('/'); let res = res.trim_end_matches('/');
    let mut files = vec![]; let (mut ext, mut subs, mut anims) = (String::new(), String::new(), vec![]); let mut n = 1usize;
    for (i, c) in a.clips.iter().enumerate() {
        let bytes = std::fs::read(dir.join(&c.file)).map_err(|e| anyhow::anyhow!("{}: {e}", c.file))?; files.push((format!("{rel}/{}", c.file), bytes));
        ext += &format!("[ext_resource type=\"Texture2D\" path=\"{res}/{}\" id=\"t{i}\"]\n", c.file);
        let mut list = vec![];
        for f in 0..c.frames { subs += &format!("[sub_resource type=\"AtlasTexture\" id=\"a{i}_{f}\"]\natlas = ExtResource(\"t{i}\")\nregion = Rect2({}, {}, {}, {})\n\n", (f % c.cols.max(1)) as u32 * a.fw, (f / c.cols.max(1)) as u32 * a.fh, a.fw, a.fh); list.push(format!("{{\n\"duration\": 1.0,\n\"texture\": SubResource(\"a{i}_{f}\")\n}}")); n += 1; }
        anims.push(format!("{{\n\"frames\": [{}],\n\"loop\": {},\n\"name\": &\"{}\",\n\"speed\": {}\n}}", list.join(", "), c.looping, c.name.replace('"', "'"), num(c.fps)));
        n += 1;
    }
    let tres = format!("[gd_resource type=\"SpriteFrames\" load_steps={n} format=3]\n\n{ext}\n{subs}[resource]\nanimations = [{}]\n", anims.join(", "));
    let name = format!("{}.tres", export::slug(&a.name)); files.push((format!("{rel}/{name}"), tres.into_bytes()));
    Ok((files, format!("{res}/{name}")))
}
pub fn num(v: f32) -> String { let s = format!("{v:.4}"); let s = s.trim_end_matches('0'); if s.ends_with('.') { format!("{s}0") } else { s.to_string() } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn frames_tres_has_every_clip() {
        let a = Asset { name: "Tree".into(), fw: 4, fh: 4, origin: [2.0, 4.0], clips: vec![Clip { name: "sway".into(), file: "sway.png".into(), frames: 3, cols: 2, fps: 12.0, looping: true }] };
        assert_eq!(num(12.0), "12.0"); assert_eq!(a.clip("sway").map(|c| c.frames), Some(3)); assert!(a.clip("x").is_none());
    }
}
