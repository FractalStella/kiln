//! A canvas's layers in the project file: a JSON record of their settings and a PNG of each layer and mask.
use super::super::buf::PixBuf;
use super::settings::Meta;
use super::{BlendSpace, Layer, Slots, Stack};

/// A canvas's layers as saved: their settings and their pictures (PNG), masks after the layers' own.
pub type Kept = (serde_json::Value, Vec<Vec<u8>>);

/// A layer's or mask's pixels as a PNG file.
pub fn png_of(b: &PixBuf) -> Result<Vec<u8>, String> {
    crate::imgfmt::png(b.w as u32, b.h as u32, &b.px, image::ExtendedColorType::Rgba8).map_err(|e| e.to_string())
}

/// Names the flat picture `px`: saved beside the layers, it tells whether another module changed the picture since when
/// not every layer can be read to compare.
pub fn picture_mark(px: &[u8]) -> u64 {
    crate::auto_export::hash(px)
}
/// Whether the saved layers make an animation: more than one of them is a frame, or one shakes.
pub fn moves(meta: &serde_json::Value) -> bool {
    let on = |v: &serde_json::Value| v.as_bool() == Some(true);
    meta["layers"].as_array().is_some_and(|l| {
        l.iter().filter(|l| !l["frame"].is_null()).count() > 1 || l.iter().any(|l| on(&l["shown"]) && on(&l["fx"]["wiggle"]["on"]))
    })
}
/// Puts the mark of the flat picture saved with these layers in their record.
pub fn put_mark(meta: &mut serde_json::Value, mark: u64) {
    meta["flat"] = mark_text(mark).into();
}
/// As text: not every JSON reader keeps all 64 bits of a number.
fn mark_text(mark: u64) -> String {
    format!("{mark:016x}")
}
/// Whether two pictures are the same but for rounding.
fn near(a: &[u8], b: &[u8]) -> bool {
    const ROUNDING: u8 = 2;
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.abs_diff(*b) <= ROUNDING)
}

impl Layer {
    /// The saved picture of the mask in use, when it could not be read.
    fn unread_mask(&self) -> Option<&Vec<u8>> {
        self.mask_unread.as_ref().filter(|(id, _)| *id == self.mask_id).map(|(_, bytes)| bytes)
    }
}

impl Stack {
    /// The layers and masks whose saved picture could not be read, in words.
    pub fn unread(&self) -> Vec<String> {
        let mut out = vec![];
        for l in &self.list {
            if l.unread.is_some() {
                out.push(l.name.clone());
            }
            if l.unread_mask().is_some() {
                out.push(format!("the mask of {}", l.name));
            }
        }
        out
    }
    pub fn save(&self, live: &PixBuf) -> Result<Option<Kept>, String> {
        self.save_with(live, &mut png_of)
    }
    /// The layers to keep beside the flat picture; None when the flat picture loses nothing. An error when a picture
    /// could not be encoded: an empty one in its place would lose that layer. `png` makes each layer's and mask's
    /// picture (Paint keeps them by version, B9), or what makes it later (`packing.rs`).
    pub fn save_with<T: From<Vec<u8>>>(
        &self,
        live: &PixBuf,
        png: &mut dyn FnMut(&PixBuf) -> Result<T, String>,
    ) -> Result<Option<(serde_json::Value, Vec<T>)>, String> {
        if self.flat_keeps_all() {
            return Ok(None);
        }
        let layer = |l: &Layer| {
            let mut saved = Meta::of(l).json(self.index_of(l.parent));
            saved["open"] = l.open.into();
            // Wires name layers by their number.
            saved["uid"] = l.uid.into();
            // Its colours were still being worked out: opened again, they are.
            if l.flats_due().is_some() {
                saved["flats_due"] = true.into();
            }
            saved
        };
        let layers: Vec<serde_json::Value> = self.list.iter().map(layer).collect();
        let mut meta = serde_json::json!({ "blend": self.blend.key(), "active": self.active, "layers": layers });
        // The number of a layer that is gone is never given again: a wire may still name it.
        meta["next"] = self.next.into();
        if let Some(c) = &self.colours {
            meta["colours"] = serde_json::to_value(&**c).map_err(|e| e.to_string())?;
        }
        if let Some(f) = self.frame_at() {
            meta["frame"] = f.into();
        }
        if let Some(mark) = self.mark {
            put_mark(&mut meta, mark);
        }
        let mut masks = vec![];
        for k in 0..self.list.len() {
            if let Some(b) = self.mask_px(k, live) {
                meta["layers"][k]["mask"] = serde_json::json!(self.list.len() + masks.len());
                let kept = self.list[k].unread_mask().filter(|_| !b.drawn_on() && b.px.iter().all(|v| *v == 255));
                masks.push(match kept {
                    Some(bytes) => bytes.clone().into(),
                    None => png(b).map_err(|e| format!("the mask of {}: {e}", self.list[k].name))?,
                });
            }
        }
        let mut pictures = (0..self.list.len())
            .map(|k| {
                let b = self.pixels(k, live);
                // What could not be read goes back as it was, unless the layer was drawn on since.
                match self.list[k].unread.as_ref().filter(|_| !b.drawn_on() && b.px.iter().all(|v| *v == 0)) {
                    Some(bytes) => Ok(bytes.clone().into()),
                    None => png(b).map_err(|e| format!("{}: {e}", self.list[k].name)),
                }
            })
            .collect::<Result<Vec<_>, _>>()?;
        pictures.extend(masks);
        Ok(Some((meta, pictures)))
    }
    /// Every buffer a save packs, with its layer's place and whether it is the mask. Not those that could not be read:
    /// their saved pictures go back as they are.
    pub fn saved_bufs<'a>(&'a self, live: &'a PixBuf) -> impl Iterator<Item = (usize, bool, &'a PixBuf)> {
        (0..self.list.len()).flat_map(move |k| {
            let l = &self.list[k];
            let own = l.unread.is_none().then(|| (k, false, self.pixels(k, live)));
            let mask = self.mask_px(k, live).filter(|_| l.unread_mask().is_none()).map(|b| (k, true, b));
            own.into_iter().chain(mask)
        })
    }
    /// The saved layers and the current one's pixels. A picture that is missing, damaged or of another size loses only
    /// its own layer's or mask's pixels: that one comes back blank with the saved data beside it (`unread`). None when
    /// no picture fits the canvas, or `flat` is no longer the picture the layers were saved with.
    pub fn load(meta: &serde_json::Value, pictures: &[Vec<u8>], flat: &[u8], w: i32, h: i32) -> Option<(Stack, PixBuf)> {
        let list = meta["layers"].as_array()?;
        if list.is_empty() {
            return None;
        }
        let mut stack = Stack {
            list: vec![],
            // Saved as the folder's index; uids here are index + 1 until `renumber`.
            frame: meta["frame"].as_u64().map_or(0, |k| k as u32 + 1),
            next: 0,
            colours: Slots::read(&meta["colours"]),
            blend: meta["blend"].as_str().and_then(BlendSpace::from_key).unwrap_or(BlendSpace::Gamma),
            ..Stack::default()
        };
        let read = |k: usize| {
            let (pw, ph, px) = crate::imgfmt::decode_rgba(pictures.get(k)?)?;
            ((pw as i32, ph as i32) == (w, h)).then(|| PixBuf::new(w, h, px))
        };
        let bytes = |k: usize| pictures.get(k).cloned().unwrap_or_default();
        let blank = |v: u8| PixBuf::new(w, h, vec![v; (w * h * 4) as usize]);
        let mut any = false;
        for (k, m) in list.iter().enumerate() {
            stack.next += 1;
            let mut l = Layer::plain(stack.next, "");
            Meta::read(stack.next, m).put(&mut l);
            if m["flats_due"].as_bool() != Some(true) {
                l.flats_fit();
            }
            l.open = m["open"].as_bool().unwrap_or(true);
            let buf = read(k);
            any |= buf.is_some();
            // A folder, a ruler or a correction layer has no pixels to lose.
            if buf.is_none() && !l.folder && l.rulers.is_none() && l.correction.is_none() {
                l.unread = Some(bytes(k));
            }
            l.buf = Some(buf.unwrap_or_else(|| blank(0)));
            if let Some(at) = m["mask"].as_u64() {
                // Mask pictures follow the layers' own (QA-0194).
                let mask = read(at as usize);
                let lost = mask.is_none().then(|| bytes(at as usize));
                l.give_mask(mask.unwrap_or_else(|| blank(255)));
                l.mask_unread = lost.map(|b| (l.mask_id, b));
            }
            stack.list.push(l);
        }
        if !any {
            return None;
        }
        stack.renumber(&list.iter().map(|m| m["uid"].as_u64().unwrap_or(0) as u32).collect::<Vec<_>>());
        stack.next = stack.next.max(meta["next"].as_u64().unwrap_or(0) as u32);
        // One reference layer at a time: a hand-edited file with more keeps only the first.
        let mut kept = false;
        for l in stack.list.iter_mut() {
            if l.reference && kept {
                l.reference = false;
            }
            kept |= l.reference;
        }
        stack.tidy();
        let active = (meta["active"].as_u64().unwrap_or(0) as usize).min(stack.list.len() - 1);
        let mut live = stack.list[active].buf.take()?;
        stack.active = active;
        stack.lend_colours(&mut live);
        // Layers are kept beside the shared texture: if another module changed the texture, the saved layers no longer match and are dropped (the flat picture wins).
        let made = stack.flat(&live);
        let mut fits = near(&made, flat);
        if !stack.unread().is_empty() {
            // Without all its pixels the stack cannot make the picture it was saved with, but the mark knows that one.
            let mark = picture_mark(flat);
            fits = fits
                || match meta["flat"].as_str() {
                    Some(saved) => saved == mark_text(mark),
                    None => stack.fits_where_read(&live, &made, flat),
                };
            stack.mark = Some(mark);
        }
        fits.then_some((stack, live))
    }
    /// Gives freshly read layers, numbered from 1, the numbers they were saved with. Files from before those were saved
    /// keep the new ones.
    fn renumber(&mut self, saved: &[u32]) {
        let all: std::collections::HashSet<u32> = saved.iter().copied().filter(|n| *n != 0).collect();
        if all.len() != self.list.len() {
            return;
        }
        let new = |uid: u32| uid.checked_sub(1).and_then(|k| saved.get(k as usize)).copied().unwrap_or(0);
        for l in &mut self.list {
            (l.uid, l.parent) = (new(l.uid), new(l.parent));
        }
        self.frame = new(self.frame);
        self.next = all.into_iter().max().unwrap_or(self.next);
    }
    /// For files saved before the mark: whether `flat` is the picture these layers make (`made`) wherever the unread ones
    /// cannot show, which is where filling them in black and in white changes nothing.
    fn fits_where_read(&self, live: &PixBuf, made: &[u8], flat: &[u8]) -> bool {
        let filled = |v: u8| {
            let (mut stack, mut live) = self.copy(live);
            let full = |b: &PixBuf| PixBuf::new(b.w, b.h, [v, v, v, 255].repeat(b.px.len() / 4));
            for (k, l) in self.list.iter().enumerate() {
                if l.unread.is_some() {
                    let b = full(&live);
                    if k == stack.active {
                        live = b;
                    } else {
                        stack.list[k].buf = Some(b);
                    }
                }
                if l.unread_mask().is_some() {
                    stack.list[k].copy_mask(Some(full(&live)));
                }
            }
            stack.flat(&live)
        };
        let (black, white) = (filled(0), filled(255));
        made.len() == flat.len()
            && (0..made.len()).step_by(4).map(|i| i..i + 4).all(|px| {
                let shows = made[px.clone()] != black[px.clone()] || made[px.clone()] != white[px.clone()];
                shows || near(&made[px.clone()], &flat[px])
            })
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/picture/layers/saving/tests.rs"]
mod tests;
