use crate::gfx::rig2d::model::*;
use anyhow::{Context, Result, anyhow, bail};
use rayon::prelude::*;
use rusqlite::{Connection, OpenFlags};
use std::{collections::HashMap, io::Read, path::Path, sync::Arc};

fn be32(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(o..o.checked_add(4)?)?.try_into().ok()?))
}
fn be64(b: &[u8], o: usize) -> Option<u64> {
    Some(u64::from_be_bytes(b.get(o..o.checked_add(8)?)?.try_into().ok()?))
}
const MAX_PIXELS: usize = 1 << 28;

#[derive(Clone)]
struct Row {
    id: i64,
    name: String,
    ltype: i64,
    folder: i64,
    vis: i64,
    opacity: i64,
    comp: i64,
    clip: i64,
    masking: i64,
    next: i64,
    first_child: i64,
    render_mip: i64,
    mask_mip: i64,
    /// Where a moved layer's pixels and mask start on the canvas. Both are zero until the layer is moved.
    at: (i32, i32),
    mask_at: (i32, i32),
    /// The colour of a solid layer (the paper, a fill layer): it has no pixels of its own.
    fill: Option<[u8; 3]>,
}

/// An offset column of a row, in canvas pixels.
fn column(r: &rusqlite::Row, i: usize) -> rusqlite::Result<i32> {
    Ok(r.get::<_, Option<i64>>(i)?.unwrap_or(0).clamp(-(MAX_PIXELS as i64), MAX_PIXELS as i64) as i32)
}
/// The sum of two offset columns: a layer's own and that of its pixels.
fn offset(r: &rusqlite::Row, a: usize, b: usize) -> rusqlite::Result<i32> {
    Ok(column(r, a)?.saturating_add(column(r, b)?))
}

// Column meanings as documented by dobrokot/clip_to_psd (MIT). An older file may lack them: then the layers keep
// their defaults.
fn read_places(db: &Connection, layers: &mut HashMap<i64, Row>) -> Result<()> {
    if let Ok(mut st) =
        db.prepare("select MainId, LayerOffsetX, LayerRenderOffscrOffsetX, LayerOffsetY, LayerRenderOffscrOffsetY from Layer")
    {
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, offset(r, 1, 2)?, offset(r, 3, 4)?)))? {
            let (id, x, y) = r?;
            if let Some(l) = layers.get_mut(&id) {
                l.at = (x, y);
            }
        }
    }
    if let Ok(mut st) = db.prepare("select MainId, LayerOffsetX, LayerMaskOffsetX, LayerMaskOffscrOffsetX, LayerOffsetY, LayerMaskOffsetY, LayerMaskOffscrOffsetY from Layer") {
        for r in st.query_map([], |r| {
            let x = offset(r, 1, 2)?.saturating_add(column(r, 3)?);
            let y = offset(r, 4, 5)?.saturating_add(column(r, 6)?);
            Ok((r.get::<_, i64>(0)?, x, y))
        })? {
            let (id, x, y) = r?;
            if let Some(l) = layers.get_mut(&id) {
                l.mask_at = (x, y);
            }
        }
    }
    if let Ok(mut st) = db.prepare("select MainId, DrawColorEnable, DrawColorMainRed, DrawColorMainGreen, DrawColorMainBlue from Layer") {
        // Each channel is a 32-bit number; its top byte is the 8-bit value.
        let part = |r: &rusqlite::Row, i: usize| r.get::<_, Option<i64>>(i).map(|v| (v.unwrap_or(0) >> 24) as u8);
        for r in st.query_map([], |r| {
            let on = r.get::<_, Option<i64>>(1)?.unwrap_or(0) != 0;
            Ok((r.get::<_, i64>(0)?, on.then_some([part(r, 2)?, part(r, 3)?, part(r, 4)?])))
        })? {
            let (id, fill) = r?;
            if let Some(l) = layers.get_mut(&id) {
                l.fill = fill;
            }
        }
    }
    Ok(())
}

struct Tile {
    idx: usize,
    bw: usize,
    bh: usize,
    z: std::ops::Range<usize>,
}
struct Offscreen {
    w: usize,
    h: usize,
    gw: usize,
    init: u8,
    tiles: Vec<Tile>,
    eo: usize,
}

fn find16(a: &[u8], s: &str) -> Option<usize> {
    let pat: Vec<u8> = s.bytes().flat_map(|c| [0u8, c]).collect();
    a.windows(pat.len()).position(|w| w == &pat[..]).map(|i| i + pat.len())
}

fn blend_of(id: i64) -> (Blend, bool) {
    use Blend::*;
    match id {
        0 => (Normal, true),
        1 => (Darken, true),
        2 => (Multiply, true),
        3 => (ColorBurn, true),
        4 => (LinearBurn, true),
        5 => (Subtract, true),
        6 => (DarkerColor, true),
        7 => (Lighten, true),
        8 => (Screen, true),
        9 => (ColorDodge, true),
        10 => (ColorDodge, false),
        11 => (LinearDodge, true),
        12 => (LinearDodge, false),
        13 => (LighterColor, true),
        14 => (Overlay, true),
        15 => (SoftLight, true),
        16 => (HardLight, true),
        17 => (VividLight, true),
        18 => (LinearLight, true),
        19 => (PinLight, true),
        20 => (HardMix, true),
        21 => (Difference, true),
        22 => (Exclusion, true),
        23 => (Hue, true),
        24 => (Saturation, true),
        25 => (Color, true),
        26 => (Luminosity, true),
        27 => (Divide, true),
        _ => (Normal, false),
    }
}

pub fn read(path: &Path, opts: &ImportOpts) -> Result<ImpDoc> {
    let buf = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    if buf.len() < 24 || &buf[0..8] != b"CSFCHUNK" {
        bail!("not a Clip Studio Paint file");
    }
    let (mut pos, mut sql) = (24usize, None);
    while pos + 16 <= buf.len() {
        let id = &buf[pos..pos + 8];
        if !id.starts_with(b"CHNK") {
            break;
        }
        let sz = usize::try_from(be64(&buf, pos + 8).ok_or_else(|| anyhow!("truncated chunk header"))?).unwrap_or(usize::MAX);
        let Some(end) = (pos + 16).checked_add(sz).filter(|e| *e <= buf.len()) else {
            if id == b"CHNKSQLi" {
                bail!("truncated layer database");
            }
            break;
        };
        if id == b"CHNKSQLi" {
            sql = Some(pos + 16..end);
        }
        pos = end;
    }
    let sql = sql.ok_or_else(|| anyhow!("no layer database"))?;
    let tmp = tempfile::Builder::new().prefix("kiln-clip-").suffix(".db").tempfile()?.into_temp_path();
    std::fs::write(&tmp, buf.get(sql).ok_or_else(|| anyhow!("layer database out of range"))?)?;
    let r = (|| -> Result<ImpDoc> {
        let db = Connection::open_with_flags(&tmp, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let (cw, ch, root): (f64, f64, i64) =
            db.query_row("select CanvasWidth, CanvasHeight, CanvasRootFolder from Canvas", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        let mut layers: HashMap<i64, Row> = HashMap::new();
        {
            let mut st = db.prepare("select MainId, LayerName, LayerType, LayerFolder, LayerVisibility, LayerOpacity, LayerComposite, LayerClip, LayerMasking, LayerNextIndex, LayerFirstChildIndex, LayerRenderMipmap, LayerLayerMaskMipmap from Layer")?;
            for r in st.query_map([], |r| {
                Ok(Row {
                    id: r.get(0)?,
                    name: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    ltype: r.get(2)?,
                    folder: r.get(3)?,
                    vis: r.get(4)?,
                    opacity: r.get(5)?,
                    comp: r.get(6)?,
                    clip: r.get(7)?,
                    masking: r.get(8)?,
                    next: r.get(9)?,
                    first_child: r.get(10)?,
                    render_mip: r.get::<_, Option<i64>>(11)?.unwrap_or(0),
                    mask_mip: r.get::<_, Option<i64>>(12)?.unwrap_or(0),
                    at: (0, 0),
                    mask_at: (0, 0),
                    fill: None,
                })
            })? {
                let r = r?;
                layers.insert(r.id, r);
            }
        }
        read_places(&db, &mut layers)?;
        let mut ext: HashMap<String, usize> = HashMap::new();
        for r in db
            .prepare("select ExternalID, Offset from ExternalChunk")?
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?
        {
            let (k, v) = r?;
            ext.insert(k, v as usize);
        }
        let mut mips: HashMap<i64, i64> = HashMap::new();
        for r in
            db.prepare("select MainId, BaseMipmapInfo from Mipmap")?.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?
        {
            let (k, v) = r?;
            mips.insert(k, v);
        }
        let mut infos: HashMap<i64, i64> = HashMap::new();
        for r in
            db.prepare("select MainId, Offscreen from MipmapInfo")?.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?
        {
            let (k, v) = r?;
            infos.insert(k, v);
        }
        let mut offs: HashMap<i64, (Vec<u8>, Vec<u8>)> = HashMap::new();
        for r in db
            .prepare("select MainId, Attribute, BlockData from Offscreen")?
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Vec<u8>>(1)?, r.get::<_, Vec<u8>>(2)?)))?
        {
            let (k, a, b) = r?;
            offs.insert(k, (a, b));
        }

        let offscreen = |mip: i64| -> Option<Offscreen> {
            let info = mips.get(&mip).and_then(|m| infos.get(m))?;
            let (attr, bd) = offs.get(info)?;
            let at = find16(attr, "Parameter")?;
            let (w, h, gw) = (be32(attr, at)? as usize, be32(attr, at.checked_add(4)?)? as usize, be32(attr, at.checked_add(8)?)? as usize);
            let init = find16(attr, "InitColor")
                .filter(|&ic| be32(attr, ic.saturating_add(4)).is_some_and(|v| v != 0))
                .and_then(|ic| be32(attr, ic.checked_add(8)?))
                .map(|v| (v & 255) as u8)
                .unwrap_or(0);
            let eo = *ext.get(std::str::from_utf8(bd).ok()?)?;
            if w == 0 || h == 0 || gw == 0 || w.checked_mul(h).is_none_or(|n| n > MAX_PIXELS) {
                return None;
            }
            let nl = usize::try_from(be64(&buf, eo.checked_add(16)?)?).ok()?;
            let h0 = eo.checked_add(24)?.checked_add(nl)?;
            let start = h0.checked_add(8)?;
            let end = start.checked_add(usize::try_from(be64(&buf, h0)?).ok()?)?.min(buf.len());
            let mut tiles = Vec::new();
            let mut p = start;
            while p.checked_add(8)? < end {
                let (rl, nm) = (be32(&buf, p)? as usize, be32(&buf, p + 4)? as usize);
                if nm != 19 || rl < 8 {
                    break;
                }
                let b = p.checked_add(8)?.checked_add(nm * 2)?;
                let (idx, bw, bh, has) =
                    (be32(&buf, b)? as usize, be32(&buf, b + 8)? as usize, be32(&buf, b + 12)? as usize, be32(&buf, b + 16)?);
                if has != 0 {
                    if bw == 0 || bh == 0 || bw > 256 || bh > 256 {
                        return None;
                    }
                    let zl = u32::from_le_bytes(buf.get(b + 24..b + 28)?.try_into().ok()?) as usize;
                    let zend = (b + 28).checked_add(zl)?;
                    if zend > buf.len() {
                        return None;
                    }
                    tiles.push(Tile { idx, bw, bh, z: b + 28..zend });
                }
                p = p.checked_add(rl)?;
            }
            Some(Offscreen { w, h, gw, init, tiles, eo })
        };
        let inflate = |z: &[u8], cap: usize| -> Option<Vec<u8>> {
            let mut o = Vec::with_capacity(cap);
            flate2::read::ZlibDecoder::new(z).take(cap as u64 + 1).read_to_end(&mut o).ok()?;
            Some(o)
        };
        let decode_mask = |row: &Row| -> Option<Arc<Mask>> {
            let o = offscreen(row.mask_mip)?;
            let mut a = vec![o.init; o.w * o.h];
            // A tile that cannot be read stays out; each of the others keeps its own place.
            let tiles: Vec<(&Tile, Vec<u8>)> = o
                .tiles
                .par_iter()
                .filter_map(|t| inflate(&buf[t.z.clone()], t.bw * t.bh).filter(|r| r.len() == t.bw * t.bh).map(|r| (t, r)))
                .collect();
            for (t, raw) in tiles {
                let (gx, gy) = ((t.idx % o.gw) * 256, (t.idx / o.gw) * 256);
                for y in 0..t.bh.min(o.h.saturating_sub(gy)) {
                    let n = t.bw.min(o.w.saturating_sub(gx));
                    a[(gy + y) * o.w + gx..(gy + y) * o.w + gx + n].copy_from_slice(&raw[y * t.bw..y * t.bw + n]);
                }
            }
            let _ = o.eo;
            Some(Arc::new(Mask { x: row.mask_at.0, y: row.mask_at.1, w: o.w as u32, h: o.h as u32, a, init: o.init }))
        };
        let decode_color = |mip: i64| -> Option<(Vec<u8>, i32, i32, u32, u32)> {
            let o = offscreen(mip)?;
            if o.tiles.is_empty() {
                return None;
            }
            let (mut minx, mut miny, mut maxx, mut maxy) = (usize::MAX, usize::MAX, 0usize, 0usize);
            for t in &o.tiles {
                let (tx, ty) = (t.idx % o.gw, t.idx / o.gw);
                minx = minx.min(tx);
                maxx = maxx.max(tx);
                miny = miny.min(ty);
                maxy = maxy.max(ty);
            }
            let (cx0, cy0) = (minx * 256, miny * 256);
            let (cw, chh) = (((maxx + 1) * 256).min(o.w).saturating_sub(cx0), ((maxy + 1) * 256).min(o.h).saturating_sub(cy0));
            if cw == 0 || chh == 0 || cw.checked_mul(chh).is_none_or(|n| n > MAX_PIXELS) {
                return None;
            }
            let tiles: Vec<(usize, Vec<u8>)> = o
                .tiles
                .par_iter()
                .filter_map(|t| {
                    let n = t.bw * t.bh;
                    let raw = inflate(&buf[t.z.clone()], n * 5)?;
                    if raw.len() != n * 5 {
                        return None;
                    }
                    let (a, c) = raw.split_at(n);
                    let mut out = vec![0u8; n * 4];
                    for i in 0..n {
                        out[i * 4] = c[i * 4 + 2];
                        out[i * 4 + 1] = c[i * 4 + 1];
                        out[i * 4 + 2] = c[i * 4];
                        out[i * 4 + 3] = a[i];
                    }
                    Some((t.idx, out))
                })
                .collect();
            let mut rgba = vec![0u8; cw * chh * 4];
            for (idx, px) in &tiles {
                let Some(t) = o.tiles.iter().find(|t| t.idx == *idx) else { continue };
                let (gx, gy) = ((idx % o.gw) * 256 - cx0, (idx / o.gw) * 256 - cy0);
                for y in 0..t.bh {
                    if gy + y >= chh {
                        break;
                    }
                    let n = t.bw.min(cw.saturating_sub(gx));
                    rgba[((gy + y) * cw + gx) * 4..((gy + y) * cw + gx + n) * 4].copy_from_slice(&px[y * t.bw * 4..(y * t.bw + n) * 4]);
                }
            }
            Some((rgba, cx0 as i32, cy0 as i32, cw as u32, chh as u32))
        };

        let pixels = |row: &Row| -> Option<(Vec<u8>, i32, i32, u32, u32)> {
            let Some([r, g, b]) = row.fill else {
                let (rgba, x, y, w, h) = decode_color(row.render_mip)?;
                return Some((rgba, x.saturating_add(row.at.0), y.saturating_add(row.at.1), w, h));
            };
            let (w, h) = (cw as usize, ch as usize);
            let count = w.checked_mul(h).filter(|n| (1..=MAX_PIXELS).contains(n))?;
            Some(([r, g, b, 255].repeat(count), 0, 0, w as u32, h as u32))
        };

        let mut notes: Vec<String> = Vec::new();
        #[allow(clippy::too_many_arguments)]
        fn walk(
            first: i64,
            hidden_above: bool,
            masks: &[Arc<Mask>],
            depth: usize,
            layers: &HashMap<i64, Row>,
            opts: &ImportOpts,
            notes: &mut Vec<String>,
            decode_mask: &dyn Fn(&Row) -> Option<Arc<Mask>>,
            pixels: &dyn Fn(&Row) -> Option<(Vec<u8>, i32, i32, u32, u32)>,
        ) -> Vec<ImpNode> {
            let mut out: Vec<ImpNode> = Vec::new();
            let mut base: Option<usize> = None;
            let mut base_skipped = false;
            let mut i = first;
            let mut guard = 0;
            while i != 0 && layers.contains_key(&i) && guard < 100_000 {
                guard += 1;
                let r = &layers[&i];
                i = r.next;
                let hidden = hidden_above || r.vis & 1 == 0;
                let op = r.opacity as f32 / 256.0;
                let own_mask = if opts.masks && r.mask_mip != 0 && r.masking & 1 != 0 { decode_mask(r) } else { None };
                if r.folder & 1 != 0 {
                    if (hidden && !opts.hidden) || r.first_child == 0 || depth > 64 {
                        base = None;
                        continue;
                    }
                    let mut sub = masks.to_vec();
                    if let Some(m) = own_mask {
                        sub.push(m);
                    }
                    let kids = walk(r.first_child, hidden, &sub, depth + 1, layers, opts, notes, decode_mask, pixels);
                    let next_clipped = opts.clip && layers.get(&r.next).is_some_and(|n| n.clip != 0 && n.folder & 1 == 0);
                    let clip_node = if next_clipped { super::groupclip::union_alpha(&kids, &r.name) } else { None };
                    let through = r.comp == 30;
                    let (gb, exact) = if through { (Blend::Normal, true) } else { blend_of(r.comp) };
                    if !exact {
                        notes.push(format!("{}: folder blend mode {} approximated", r.name, r.comp));
                    }
                    if !kids.is_empty() {
                        out.push(ImpNode::Group {
                            name: r.name.clone(),
                            opacity: op,
                            hidden: r.vis & 1 == 0,
                            blend: gb,
                            isolated: !through,
                            children: kids,
                        });
                    }
                    base = None;
                    if let Some(n) = clip_node {
                        out.push(n);
                        base = Some(out.len() - 1);
                    }
                    continue;
                }
                let clipped = r.clip != 0 && opts.clip;
                if r.ltype == 1584 && !opts.paper {
                    continue;
                }
                if hidden && !opts.hidden {
                    if !clipped {
                        base = None;
                        base_skipped = true;
                    }
                    continue;
                }
                if clipped && base_skipped {
                    continue;
                }
                if !clipped {
                    base_skipped = false;
                }
                let Some((rgba, x, y, w, h)) = pixels(r) else {
                    if !clipped {
                        base = None;
                    }
                    continue;
                };
                let (blend, exact) = blend_of(r.comp);
                if !exact {
                    notes.push(format!("{}: blend mode {} approximated", r.name, r.comp));
                }
                let mut m = masks.to_vec();
                if let Some(k) = own_mask {
                    m.push(k);
                }
                let node = ImpNode::Layer {
                    name: r.name.clone(),
                    opacity: op,
                    hidden: r.vis & 1 == 0 || hidden_above,
                    blend,
                    x,
                    y,
                    w,
                    h,
                    rgba,
                    masks: m,
                    clip_base: if clipped { base } else { None },
                };
                out.push(node);
                if !clipped {
                    base = Some(out.len() - 1);
                }
            }
            out
        }
        let root_row = layers.get(&root).ok_or_else(|| anyhow!("no root folder"))?;
        let nodes = walk(root_row.first_child, false, &[], 0, &layers, opts, &mut notes, &decode_mask, &pixels);
        Ok(ImpDoc { rig: None, width: cw as u32, height: ch as u32, nodes, notes })
    })();
    r
}

#[cfg(test)]
#[path = "../../../tests/unit/formats/import/clip/tests.rs"]
mod tests;
