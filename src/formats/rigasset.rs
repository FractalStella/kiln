use crate::{export, gfx::rig2d::doc::Doc, gpu::Compositor};
use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Clip {
    pub name: String,
    pub file: String,
    pub frames: usize,
    pub cols: usize,
    pub fps: f32,
    pub looping: bool,
}
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Asset {
    pub name: String,
    pub fw: u32,
    pub fh: u32,
    pub origin: [f32; 2],
    pub clips: Vec<Clip>,
}
impl Asset {
    pub fn clip(&self, name: &str) -> Option<&Clip> {
        self.clips.iter().find(|c| c.name == name)
    }
    pub fn dir(&self) -> Option<PathBuf> {
        root().map(|r| r.join(export::slug(&self.name)))
    }
}

pub fn root() -> Option<PathBuf> {
    crate::workspace::library_dir(crate::shell::data_dir(false).map(|d| d.join("rig_assets")), "rig_assets")
}
pub fn list() -> Vec<Asset> {
    let Some(r) = root() else { return vec![] };
    let Ok(rd) = std::fs::read_dir(r) else { return vec![] };
    let mut v: Vec<Asset> = rd
        .flatten()
        // A bake that is not finished (`bake`).
        .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
        .filter_map(|e| std::fs::read(e.path().join("asset.json")).ok())
        .filter_map(|b| serde_json::from_slice(&b).ok())
        .collect();
    v.sort_by_key(|a| a.name.to_lowercase());
    v
}
pub fn load(name: &str) -> Option<Asset> {
    let d = root()?.join(export::slug(name));
    serde_json::from_slice(&std::fs::read(d.join("asset.json")).ok()?).ok()
}
pub fn sheet(a: &Asset, clip: &Clip) -> Option<(u32, u32, Vec<u8>)> {
    crate::imgfmt::decode_rgba(&std::fs::read(a.dir()?.join(&clip.file)).ok()?)
}
pub fn frame(a: &Asset, clip: &Clip, f: usize) -> Option<(u32, u32, Vec<u8>)> {
    let (sw, _, px) = sheet(a, clip)?;
    let cols = clip.cols.max(1);
    let (cx, cy) = ((f % cols) as u32 * a.fw, (f / cols) as u32 * a.fh);
    let mut out = vec![0u8; (a.fw * a.fh * 4) as usize];
    for y in 0..a.fh {
        let s = (((cy + y) * sw + cx) * 4) as usize;
        let d = (y * a.fw * 4) as usize;
        if s + (a.fw * 4) as usize <= px.len() {
            out[d..d + (a.fw * 4) as usize].copy_from_slice(&px[s..s + (a.fw * 4) as usize]);
        }
    }
    Some((a.fw, a.fh, out))
}
pub fn thumb(a: &Asset) -> Option<(u32, u32, Vec<u8>)> {
    frame(a, a.clips.first()?, 0)
}

/// Puts the finished folder in the place of `to`; the old one comes back when that fails.
fn replace_folder(fresh: tempfile::TempDir, to: &std::path::Path) -> Result<()> {
    let old = fresh.path().with_extension("old");
    let had = to.exists();
    if had {
        std::fs::rename(to, &old)?;
    }
    let from = fresh.keep();
    if let Err(e) = std::fs::rename(&from, to) {
        let _ = std::fs::remove_dir_all(&from);
        if had {
            std::fs::rename(&old, to)?;
        }
        return Err(e.into());
    }
    let _ = std::fs::remove_dir_all(&old);
    Ok(())
}

pub fn bake(c: &mut Compositor, doc: &Doc, name: &str, scale: f32, prog: Option<&export::Progress>) -> Result<Asset> {
    if doc.anims.is_empty() {
        bail!("the rig has no animation clips yet");
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for a in &doc.anims {
        if let Some(b) = export::anim_bounds(doc, a) {
            x0 = x0.min(b.0);
            y0 = y0.min(b.1);
            x1 = x1.max(b.2);
            y1 = y1.max(b.3);
        }
    }
    if x0 > x1 {
        bail!("nothing to render");
    }
    let mut scale = scale.max(0.02);
    for a in &doc.anims {
        let nf = a.picture_frames(a.fps);
        let cols = (nf as f32).sqrt().ceil();
        let rows = (nf as f32 / cols).ceil();
        scale = scale.min(8192.0 / (cols * (x1 - x0)).max(1.0)).min(8192.0 / (rows * (y1 - y0)).max(1.0));
    }
    let Some(root) = root() else { bail!("no data folder") };
    let done = root.join(export::slug(name));
    if let Some(other) = load(name).filter(|a| a.name != name) {
        bail!("\"{}\" and \"{name}\" would share one folder. Give this one another name", other.name);
    }
    // Drawn beside the old asset and swapped in at the end, so stopping or an error keeps the old one.
    let fresh = tempfile::Builder::new().prefix(".bake-").tempdir_in({
        std::fs::create_dir_all(&root)?;
        &root
    })?;
    let dir = fresh.path();
    let (fw, fh) = (((x1 - x0) * scale).round().max(1.0) as u32, ((y1 - y0) * scale).round().max(1.0) as u32);
    let mut clips = vec![];
    let mut used = std::collections::HashSet::new();
    for a in &doc.anims {
        let nf = a.picture_frames(a.fps);
        let cols = (nf as f32).sqrt().ceil() as usize;
        let rows = nf.div_ceil(cols);
        let mut px = vec![0u8; cols * fw as usize * rows * fh as usize * 4];
        export::render_frames_in(c, doc, a, scale, nf, a.fps, prog, (x0, y0, x1, y1), |f, fr| {
            let (cx, cy) = ((f % cols) * fw as usize, (f / cols) * fh as usize);
            for y in 0..fh as usize {
                let d = ((cy + y) * cols * fw as usize + cx) * 4;
                px[d..d + fw as usize * 4].copy_from_slice(&fr[y * fw as usize * 4..(y + 1) * fw as usize * 4]);
            }
            Ok(())
        })?;
        let mut file = format!("{}.png", export::slug(&a.name));
        let mut k = 2;
        while !used.insert(file.clone()) {
            file = format!("{}_{k}.png", export::slug(&a.name));
            k += 1;
        }
        crate::util::files::save_file(
            dir.join(&file),
            crate::imgfmt::png(cols as u32 * fw, rows as u32 * fh, &px, image::ExtendedColorType::Rgba8)?,
        )?;
        clips.push(Clip { name: a.name.clone(), file, frames: nf, cols, fps: a.fps, looping: a.looping });
    }
    let asset = Asset { name: name.to_string(), fw, fh, origin: [-x0 * scale, y1 * scale], clips };
    crate::util::files::save_file(dir.join("asset.json"), serde_json::to_vec_pretty(&asset)?)?;
    replace_folder(fresh, &done)?;
    Ok(asset)
}

pub fn sprite_frames(a: &Asset, rel: &str, res: &str) -> Result<(Vec<(String, Vec<u8>)>, String)> {
    let Some(dir) = a.dir() else { bail!("no data folder") };
    let rel = rel.trim_end_matches('/');
    let res = res.trim_end_matches('/');
    let mut files = vec![];
    let mut names = std::collections::HashSet::new();
    let (mut ext, mut subs, mut anims) = (String::new(), String::new(), vec![]);
    let mut n = 1usize;
    for (i, c) in a.clips.iter().enumerate() {
        let bytes = std::fs::read(dir.join(&c.file)).map_err(|e| anyhow::anyhow!("{}: {e}", c.file))?;
        files.push((format!("{rel}/{}", c.file), bytes));
        ext += &format!("[ext_resource type=\"Texture2D\" path=\"{res}/{}\" id=\"t{i}\"]\n", c.file);
        let mut list = vec![];
        for f in 0..c.frames {
            subs += &format!(
                "[sub_resource type=\"AtlasTexture\" id=\"a{i}_{f}\"]\natlas = ExtResource(\"t{i}\")\nregion = Rect2({}, {}, {}, {})\n\n",
                (f % c.cols.max(1)) as u32 * a.fw,
                (f / c.cols.max(1)) as u32 * a.fh,
                a.fw,
                a.fh
            );
            list.push(format!("{{\n\"duration\": 1.0,\n\"texture\": SubResource(\"a{i}_{f}\")\n}}"));
            n += 1;
        }
        let plain = c.name.replace('"', "'");
        let mut clip = plain.clone();
        let mut k = 2;
        while !names.insert(clip.clone()) {
            clip = format!("{plain}_{k}");
            k += 1;
        }
        anims.push(format!(
            "{{\n\"frames\": [{}],\n\"loop\": {},\n\"name\": &\"{}\",\n\"speed\": {}\n}}",
            list.join(", "),
            c.looping,
            clip,
            num(c.fps)
        ));
        n += 1;
    }
    let tres = format!(
        "[gd_resource type=\"SpriteFrames\" load_steps={n} format=3]\n\n{ext}\n{subs}[resource]\nanimations = [{}]\n",
        anims.join(", ")
    );
    let name = format!("{}.tres", export::slug(&a.name));
    files.push((format!("{rel}/{name}"), tres.into_bytes()));
    Ok((files, format!("{res}/{name}")))
}
pub fn num(v: f32) -> String {
    let s = format!("{v:.4}");
    let s = s.trim_end_matches('0');
    if s.ends_with('.') { format!("{s}0") } else { s.to_string() }
}

#[cfg(test)]
#[path = "../../tests/unit/formats/rigasset/tests.rs"]
mod tests;
