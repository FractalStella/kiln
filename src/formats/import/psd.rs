use crate::gfx::rig2d::model::*;
use anyhow::{Result, anyhow, bail};
use rayon::prelude::*;
use std::{io::Read, path::Path, sync::Arc};

struct R<'a> {
    b: &'a [u8],
    p: usize,
}
impl<'a> R<'a> {
    fn u8(&mut self) -> Result<u8> {
        let v = *self.b.get(self.p).ok_or_else(|| anyhow!("PSD truncated"))?;
        self.p += 1;
        Ok(v)
    }
    fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_be_bytes(self.take(2)?.try_into()?))
    }
    fn i16(&mut self) -> Result<i16> {
        Ok(self.u16()? as i16)
    }
    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_be_bytes(self.take(4)?.try_into()?))
    }
    fn i32(&mut self) -> Result<i32> {
        Ok(self.u32()? as i32)
    }
    fn u64(&mut self) -> Result<u64> {
        Ok(u64::from_be_bytes(self.take(8)?.try_into()?))
    }
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let e = self.p.checked_add(n).filter(|e| *e <= self.b.len()).ok_or_else(|| anyhow!("PSD truncated"))?;
        let s = &self.b[self.p..e];
        self.p = e;
        Ok(s)
    }
    fn skip(&mut self, n: usize) {
        self.p = self.p.saturating_add(n);
    }
    fn len(&mut self, big: bool) -> Result<usize> {
        Ok(if big { usize::try_from(self.u64()?).unwrap_or(usize::MAX) } else { self.u32()? as usize })
    }
}

fn blend_of(key: &[u8]) -> (Blend, bool) {
    use Blend::*;
    match key {
        b"norm" | b"pass" => (Normal, true),
        b"dark" => (Darken, true),
        b"mul " => (Multiply, true),
        b"idiv" => (ColorBurn, true),
        b"lbrn" => (LinearBurn, true),
        b"dkCl" => (DarkerColor, true),
        b"lite" => (Lighten, true),
        b"scrn" => (Screen, true),
        b"div " => (ColorDodge, true),
        b"lddg" => (LinearDodge, true),
        b"lgCl" => (LighterColor, true),
        b"diss" => (Dissolve, true),
        b"over" => (Overlay, true),
        b"sLit" => (SoftLight, true),
        b"hLit" => (HardLight, true),
        b"vLit" => (VividLight, true),
        b"lLit" => (LinearLight, true),
        b"pLit" => (PinLight, true),
        b"hMix" => (HardMix, true),
        b"hue " => (Hue, true),
        b"sat " => (Saturation, true),
        b"colr" => (Color, true),
        b"lum " => (Luminosity, true),
        b"diff" => (Difference, true),
        b"smud" => (Exclusion, true),
        b"fsub" => (Subtract, true),
        b"fdiv" => (Divide, true),
        _ => (Normal, false),
    }
}

struct Chan {
    id: i16,
    len: usize,
}
struct Rec {
    top: i32,
    left: i32,
    bottom: i32,
    right: i32,
    chans: Vec<Chan>,
    blend: [u8; 4],
    opacity: u8,
    clipping: bool,
    hidden: bool,
    name: String,
    divider: u32,
    mask: Option<(i32, i32, i32, i32, u8, u8)>,
}

fn unpack_bits(src: &[u8], dst: &mut [u8]) {
    let (mut i, mut o) = (0, 0);
    while i < src.len() && o < dst.len() {
        let n = src[i] as i8;
        i += 1;
        if n >= 0 {
            let c = (n as usize + 1).min(dst.len() - o).min(src.len() - i);
            dst[o..o + c].copy_from_slice(&src[i..i + c]);
            i += n as usize + 1;
            o += n as usize + 1;
        } else if n != -128 {
            let c = (1 - n as isize) as usize;
            let v = *src.get(i).unwrap_or(&0);
            i += 1;
            let e = (o + c).min(dst.len());
            dst[o..e].fill(v);
            o += c;
        }
    }
}
/// One channel as 8-bit values: `data` is its compression (u16) and its bytes. Brush files (`formats::brushes::abr`) pack
/// their tips the same way.
pub(crate) fn decode_plane(data: &[u8], w: usize, h: usize, depth: usize, big: bool) -> Option<Vec<u8>> {
    if w == 0 || h == 0 {
        return None;
    }
    let bps = depth / 8;
    let row = w.checked_mul(bps)?;
    let total = row.checked_mul(h)?;
    if total > 1 << 31 || w.checked_mul(h)? > 1 << 29 {
        return None;
    }
    let mut raw = vec![0u8; total];
    let comp = u16::from_be_bytes(data.get(0..2)?.try_into().ok()?);
    let d = &data[2..];
    match comp {
        0 => {
            let n = raw.len().min(d.len());
            raw[..n].copy_from_slice(&d[..n]);
        }
        1 => {
            let cs = if big { 4 } else { 2 };
            let mut off = h * cs;
            for y in 0..h {
                let c = if big {
                    u32::from_be_bytes(d.get(y * 4..y * 4 + 4)?.try_into().ok()?) as usize
                } else {
                    u16::from_be_bytes(d.get(y * 2..y * 2 + 2)?.try_into().ok()?) as usize
                };
                unpack_bits(d.get(off..off.checked_add(c)?)?, &mut raw[y * row..(y + 1) * row]);
                off = off.checked_add(c)?;
            }
        }
        2 | 3 => {
            let mut o = Vec::with_capacity(raw.len());
            flate2::read::ZlibDecoder::new(d).take(raw.len() as u64).read_to_end(&mut o).ok()?;
            let n = raw.len().min(o.len());
            raw[..n].copy_from_slice(&o[..n]);
            if comp == 3 {
                if bps == 1 {
                    for y in 0..h {
                        for x in 1..w {
                            let i = y * row + x;
                            raw[i] = raw[i].wrapping_add(raw[i - 1]);
                        }
                    }
                } else if bps == 2 {
                    for y in 0..h {
                        for x in 1..w {
                            let i = y * row + x * 2;
                            let v = u16::from_be_bytes([raw[i], raw[i + 1]]).wrapping_add(u16::from_be_bytes([raw[i - 2], raw[i - 1]]));
                            raw[i..i + 2].copy_from_slice(&v.to_be_bytes());
                        }
                    }
                }
            }
        }
        _ => return None,
    }
    Some(if bps == 1 {
        raw
    } else if bps == 2 {
        (0..w * h).map(|i| raw[i * 2]).collect()
    } else {
        (0..w * h).map(|i| (f32::from_be_bytes(raw[i * 4..i * 4 + 4].try_into().unwrap()).clamp(0.0, 1.0) * 255.0) as u8).collect()
    })
}

pub fn read(path: &Path, opts: &ImportOpts) -> Result<ImpDoc> {
    let buf = std::fs::read(path)?;
    let mut r = R { b: &buf, p: 0 };
    if r.take(4)? != b"8BPS" {
        bail!("not a Photoshop file");
    }
    let big = match r.u16()? {
        1 => false,
        2 => true,
        _ => bail!("unknown PSD version"),
    };
    r.take(6)?;
    let _nch = r.u16()?;
    let height = r.u32()?;
    let width = r.u32()?;
    let depth = r.u16()? as usize;
    let mode = r.u16()?;
    if ![8, 16, 32].contains(&depth) {
        bail!("unsupported bit depth {depth}");
    }
    if mode != 3 && mode != 1 {
        bail!("unsupported colour mode {mode} (only RGB and greyscale)");
    }
    let n = r.u32()? as usize;
    r.take(n)?;
    let n = r.u32()? as usize;
    r.take(n)?;
    let lm_len = r.len(big)?;
    let lm_end = r.p.saturating_add(lm_len).min(buf.len());
    let mut info_range: Option<(usize, usize)> = None;
    if lm_len > 0 {
        let il = r.len(big)?;
        if il > 0 {
            info_range = Some((r.p, r.p.saturating_add(il).min(lm_end)));
        }
        let after = r.p.saturating_add(il);
        r.p = after.min(lm_end);
        if info_range.is_none() && r.p + 4 <= lm_end {
            let gl = r.u32()? as usize;
            r.p = r.p.saturating_add(gl).min(lm_end);
            while r.p + 12 <= lm_end {
                let sig = r.take(4)?;
                if sig != b"8BIM" && sig != b"8B64" {
                    break;
                }
                let key = r.take(4)?.to_vec();
                let l = r.len(
                    big && matches!(
                        &key[..],
                        b"LMsk"
                            | b"Lr16"
                            | b"Lr32"
                            | b"Layr"
                            | b"Mt16"
                            | b"Mt32"
                            | b"Mtrn"
                            | b"Alph"
                            | b"FMsk"
                            | b"lnk2"
                            | b"FEid"
                            | b"FXid"
                            | b"PxSD"
                    ),
                )?;
                if &key[..] == b"Lr16" || &key[..] == b"Lr32" || &key[..] == b"Layr" {
                    info_range = Some((r.p, r.p.saturating_add(l).min(lm_end)));
                    break;
                }
                r.p = r.p.saturating_add(l).saturating_add(l & 1).min(lm_end);
            }
        }
    }
    let Some((is, ie)) = info_range else {
        return flat(&buf, lm_end, width, height, depth, mode, big, path);
    };
    if is > ie {
        bail!("PSD layer section out of range");
    }
    let mut r = R { b: &buf[..ie], p: is };
    let count = r.i16()?.unsigned_abs() as usize;
    let mut recs: Vec<Rec> = Vec::with_capacity(count);
    for _ in 0..count {
        let (top, left, bottom, right) = (r.i32()?, r.i32()?, r.i32()?, r.i32()?);
        if (bottom as i64 - top as i64).unsigned_abs() > 1 << 20 || (right as i64 - left as i64).unsigned_abs() > 1 << 20 {
            bail!("PSD layer size is not plausible");
        }
        let nc = r.u16()? as usize;
        let mut chans = Vec::new();
        for _ in 0..nc {
            let id = r.i16()?;
            let len = r.len(big)?;
            chans.push(Chan { id, len });
        }
        r.take(4)?;
        let blend: [u8; 4] = r.take(4)?.try_into()?;
        let opacity = r.u8()?;
        let clipping = r.u8()? != 0;
        let flags = r.u8()?;
        r.u8()?;
        let extra = r.u32()? as usize;
        let end = r.p.saturating_add(extra).min(r.b.len());
        let mut rec = Rec {
            top,
            left,
            bottom,
            right,
            chans,
            blend,
            opacity,
            clipping,
            hidden: flags & 2 != 0,
            name: String::new(),
            divider: 0,
            mask: None,
        };
        let ml = r.u32()? as usize;
        if ml >= 18 {
            let mend = r.p.saturating_add(ml);
            let (t, l, b, rr) = (r.i32()?, r.i32()?, r.i32()?, r.i32()?);
            let dc = r.u8()?;
            let fl = r.u8()?;
            rec.mask = Some((t, l, b, rr, dc, fl));
            r.p = mend;
        } else {
            r.skip(ml);
        }
        let bl = r.u32()? as usize;
        r.skip(bl);
        let nl = r.u8()? as usize;
        let pname = r.take(nl)?;
        rec.name = String::from_utf8_lossy(pname).into_owned();
        r.skip((4 - ((nl + 1) % 4)) % 4);
        while r.p.saturating_add(12) <= end {
            let sig = r.take(4)?;
            if sig != b"8BIM" && sig != b"8B64" {
                break;
            }
            let key: [u8; 4] = r.take(4)?.try_into()?;
            let l = r.len(
                big && matches!(
                    &key,
                    b"LMsk"
                        | b"Lr16"
                        | b"Lr32"
                        | b"Layr"
                        | b"Mt16"
                        | b"Mt32"
                        | b"Mtrn"
                        | b"Alph"
                        | b"FMsk"
                        | b"lnk2"
                        | b"FEid"
                        | b"FXid"
                        | b"PxSD"
                ),
            )?;
            let ds = r.p;
            match &key {
                b"luni" if l >= 4 && ds.saturating_add(4) <= buf.len() => {
                    let n = u32::from_be_bytes(buf[ds..ds + 4].try_into()?) as usize;
                    let u: Vec<u16> =
                        (0..n).filter_map(|i| buf.get(ds + 4 + i * 2..ds + 6 + i * 2).map(|c| u16::from_be_bytes([c[0], c[1]]))).collect();
                    rec.name = String::from_utf16_lossy(&u).trim_end_matches('\0').to_string();
                }
                b"lsct" | b"lsdk" if l >= 4 && ds.saturating_add(4) <= buf.len() => {
                    rec.divider = u32::from_be_bytes(buf[ds..ds + 4].try_into()?)
                }
                _ => {}
            }
            r.p = ds.saturating_add(l).min(end);
        }
        r.p = end;
        recs.push(rec);
    }
    let mut slices: Vec<Vec<(i16, usize, usize)>> = Vec::new();
    let mut p = r.p;
    for rec in &recs {
        let mut v = Vec::new();
        for c in &rec.chans {
            v.push((c.id, p, c.len));
            p = p.saturating_add(c.len);
        }
        slices.push(v);
    }
    let dims = |rec: &Rec, id: i16| -> (usize, usize) {
        if id == -2 || id == -3 {
            if let Some((t, l, b, rr, ..)) = rec.mask {
                return (rr.saturating_sub(l).max(0) as usize, b.saturating_sub(t).max(0) as usize);
            }
        }
        (rec.right.saturating_sub(rec.left).max(0) as usize, rec.bottom.saturating_sub(rec.top).max(0) as usize)
    };
    type Planes = Vec<(i16, Option<Vec<u8>>)>;
    let planes: Vec<Planes> = recs
        .par_iter()
        .zip(slices.par_iter())
        .map(|(rec, sl)| {
            sl.iter()
                .map(|&(id, off, len)| {
                    let (w, h) = dims(rec, id);
                    (
                        id,
                        if len > 2 && off.checked_add(len).is_some_and(|e| e <= buf.len()) && (id >= -2 || id == -3) {
                            decode_plane(&buf[off..off + len], w, h, depth, big)
                        } else {
                            None
                        },
                    )
                })
                .collect()
        })
        .collect();

    let mut notes = Vec::new();
    // Some apps (Krita among them) write a clipped layer without the clipping flag but keep the clipping in the merged image.
    // When no layer has the flag, a layer that is named "Inherit Alpha ..." is clipped, as its name says.
    if opts.clip && recs.iter().all(|r| !r.clipping) {
        let mut named = 0;
        for rec in recs.iter_mut().filter(|r| r.divider == 0 && r.name.to_lowercase().starts_with("inherit alpha")) {
            rec.clipping = true;
            named += 1;
        }
        if named > 0 {
            notes.push(format!(
                "{named} {} clipped to the layer below (named \"Inherit Alpha\")",
                if named == 1 { "layer" } else { "layers" }
            ));
        }
    }
    let mut stack: Vec<Vec<ImpNode>> = vec![vec![]];
    let mut bases: Vec<Option<usize>> = vec![None];
    for (i, rec) in recs.iter().enumerate() {
        match rec.divider {
            3 => {
                stack.push(vec![]);
                bases.push(None);
                continue;
            }
            1 | 2 => {
                let kids = stack.pop().unwrap_or_default();
                bases.pop();
                if bases.is_empty() {
                    bases.push(None);
                }
                if stack.is_empty() {
                    stack.push(vec![]);
                }
                let mask = group_mask(rec, &planes[i], opts);
                let hidden = rec.hidden;
                if kids.is_empty() || (hidden && !opts.hidden) {
                    continue;
                }
                let mut kids = kids;
                if let Some(m) = mask {
                    push_mask_front(&mut kids, &m);
                }
                stack.last_mut().unwrap().push(ImpNode::Group {
                    name: rec.name.clone(),
                    opacity: rec.opacity as f32 / 255.0,
                    hidden,
                    blend: if &rec.blend == b"pass" { Blend::Normal } else { blend_of(&rec.blend).0 },
                    isolated: &rec.blend != b"pass",
                    children: kids,
                });
                *bases.last_mut().unwrap() = None;
                continue;
            }
            _ => {}
        }
        let (w, h) = (rec.right.saturating_sub(rec.left).max(0) as usize, rec.bottom.saturating_sub(rec.top).max(0) as usize);
        let top = stack.len() - 1;
        if w == 0 || h == 0 {
            if !rec.clipping {
                bases[top] = None;
            }
            continue;
        }
        if rec.hidden && !opts.hidden {
            if !rec.clipping {
                bases[top] = None;
            }
            continue;
        }
        let get = |id: i16| planes[i].iter().find(|(c, _)| *c == id).and_then(|(_, p)| p.as_ref());
        let (rp, gp, bp) = (get(0), get(1), get(2));
        let gray = mode == 1;
        let ap = get(-1);
        if rp.is_none() && !gray {
            if !rec.clipping {
                bases[top] = None;
            }
            continue;
        }
        let rp = match rp {
            Some(p) => p,
            None => continue,
        };
        let mut rgba = vec![0u8; w * h * 4];
        rgba.par_chunks_mut(w * 4).enumerate().for_each(|(y, row)| {
            for x in 0..w {
                let k = y * w + x;
                let r0 = rp[k];
                let (g0, b0) = if gray { (r0, r0) } else { (gp.map_or(0, |p| p[k]), bp.map_or(0, |p| p[k])) };
                row[x * 4] = r0;
                row[x * 4 + 1] = g0;
                row[x * 4 + 2] = b0;
                row[x * 4 + 3] = ap.map_or(255, |p| p[k]);
            }
        });
        let (blend, exact) = blend_of(&rec.blend);
        if !exact {
            notes.push(format!("{}: blend mode '{}' unsupported", rec.name, String::from_utf8_lossy(&rec.blend)));
        }
        let mut masks = Vec::new();
        if opts.masks {
            if let (Some((t, l, b, rr, dc, fl)), Some(Some(mp))) = (rec.mask, planes[i].iter().find(|(c, _)| *c == -2).map(|(_, p)| p)) {
                if fl & 2 == 0 {
                    let (ox, oy) = if fl & 1 != 0 { (rec.left, rec.top) } else { (0, 0) };
                    masks.push(Arc::new(Mask {
                        x: l.saturating_add(ox),
                        y: t.saturating_add(oy),
                        w: rr.saturating_sub(l).max(0) as u32,
                        h: b.saturating_sub(t).max(0) as u32,
                        a: mp.clone(),
                        init: dc,
                    }));
                }
            }
        }
        let clip_base = if rec.clipping && opts.clip { bases[top] } else { None };
        stack[top].push(ImpNode::Layer {
            name: rec.name.clone(),
            opacity: rec.opacity as f32 / 255.0,
            hidden: rec.hidden,
            blend,
            x: rec.left,
            y: rec.top,
            w: w as u32,
            h: h as u32,
            rgba,
            masks,
            clip_base,
        });
        if !rec.clipping {
            bases[top] = Some(stack[top].len() - 1);
        }
    }
    while stack.len() > 1 {
        let kids = stack.pop().unwrap();
        stack.last_mut().unwrap().extend(kids);
    }
    Ok(ImpDoc { rig: None, width, height, nodes: stack.pop().unwrap_or_default(), notes })
}

fn group_mask(rec: &Rec, planes: &[(i16, Option<Vec<u8>>)], opts: &ImportOpts) -> Option<Arc<Mask>> {
    if !opts.masks {
        return None;
    }
    let (t, l, b, rr, dc, fl) = rec.mask?;
    if fl & 2 != 0 {
        return None;
    }
    let a = planes.iter().find(|(c, _)| *c == -2)?.1.as_ref()?;
    Some(Arc::new(Mask { x: l, y: t, w: rr.saturating_sub(l).max(0) as u32, h: b.saturating_sub(t).max(0) as u32, a: a.clone(), init: dc }))
}
fn push_mask_front(nodes: &mut [ImpNode], m: &Arc<Mask>) {
    for n in nodes {
        match n {
            ImpNode::Layer { masks, .. } => masks.insert(0, m.clone()),
            ImpNode::Group { children, .. } => push_mask_front(children, m),
        }
    }
}

fn flat(buf: &[u8], lm_end: usize, w: u32, h: u32, depth: usize, mode: u16, big: bool, path: &Path) -> Result<ImpDoc> {
    let mut r = R { b: buf, p: lm_end };
    let comp = r.u16()?;
    let ch = if mode == 1 { 1 } else { 3 };
    let rest = buf.get(r.p..).ok_or_else(|| anyhow!("PSD truncated"))?;
    let (wu, hu) = (w as usize, h as usize);
    let bps = depth / 8;
    if wu.checked_mul(hu).is_none_or(|n| n == 0 || n > 1 << 29) {
        bail!("PSD canvas size is not plausible");
    }
    let plane = wu * hu * bps;
    let mut data: Vec<Vec<u8>> = Vec::new();
    if comp == 0 {
        for c in 0..ch {
            let mut d = vec![0, 0];
            d.extend_from_slice(rest.get(c * plane..(c + 1) * plane).ok_or_else(|| anyhow!("truncated"))?);
            data.push(d);
        }
    } else if comp == 1 {
        let cs = if big { 4 } else { 2 };
        let counts_len = hu * ch * cs;
        let mut off = counts_len;
        for c in 0..ch {
            let mut d = vec![0u8, 1];
            let mut sizes = Vec::new();
            let mut tot = 0usize;
            for y in 0..hu {
                let i = (c * hu + y) * cs;
                let n = if big {
                    u32::from_be_bytes(rest.get(i..i + 4).ok_or_else(|| anyhow!("truncated"))?.try_into()?) as usize
                } else {
                    u16::from_be_bytes(rest.get(i..i + 2).ok_or_else(|| anyhow!("truncated"))?.try_into()?) as usize
                };
                sizes.push(n);
                tot = tot.checked_add(n).ok_or_else(|| anyhow!("truncated"))?;
            }
            for &n in &sizes {
                if big {
                    d.extend_from_slice(&(n as u32).to_be_bytes());
                } else {
                    d.extend_from_slice(&(n as u16).to_be_bytes());
                }
            }
            d.extend_from_slice(
                rest.get(off..off.checked_add(tot).ok_or_else(|| anyhow!("truncated"))?).ok_or_else(|| anyhow!("truncated"))?,
            );
            off += tot;
            data.push(d);
        }
        let planes: Vec<Option<Vec<u8>>> = data.iter().map(|d| decode_plane(d, wu, hu, depth, big)).collect();
        return finish_flat(planes, w, h, path);
    } else {
        bail!("unsupported merged-image compression {comp}");
    }
    let planes: Vec<Option<Vec<u8>>> = data.iter().map(|d| decode_plane(d, wu, hu, depth, big)).collect();
    finish_flat(planes, w, h, path)
}
fn finish_flat(planes: Vec<Option<Vec<u8>>>, w: u32, h: u32, path: &Path) -> Result<ImpDoc> {
    let n = w as usize * h as usize;
    let mut rgba = vec![255u8; n * 4];
    let p0 = planes.first().and_then(|p| p.as_ref()).ok_or_else(|| anyhow!("could not decode image"))?;
    for i in 0..n {
        rgba[i * 4] = p0[i];
        rgba[i * 4 + 1] = planes.get(1).and_then(|p| p.as_ref()).map_or(p0[i], |p| p[i]);
        rgba[i * 4 + 2] = planes.get(2).and_then(|p| p.as_ref()).map_or(p0[i], |p| p[i]);
    }
    Ok(ImpDoc {
        rig: None,
        width: w,
        height: h,
        nodes: vec![ImpNode::Layer {
            name: path.file_stem().map(|s| s.to_string_lossy().into()).unwrap_or_default(),
            opacity: 1.0,
            hidden: false,
            blend: Blend::Normal,
            x: 0,
            y: 0,
            w,
            h,
            rgba,
            masks: vec![],
            clip_base: None,
        }],
        notes: vec!["flat PSD: imported the merged image".into()],
    })
}
