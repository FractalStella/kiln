//! The open canvases' layers on their way into a file. Packing a big layer as PNG takes a tenth of a second, so an autosave
//! only copies the pixels on the window's thread and packs them on its own.
use super::*;

/// Names one picture of one buffer: its pixel storage, length and version (`PixBuf::new`).
pub(super) type Key = (usize, usize, u64);
/// Packed layer and mask pictures: a save packs only what changed (B9).
pub(super) type Pngs = Arc<Mutex<HashMap<Key, Arc<Vec<u8>>>>>;

pub(super) fn key(b: &PixBuf) -> Key {
    (b.px.as_ptr() as usize, b.px.len(), b.version)
}
pub(super) fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The picture of a layer or mask for the file.
enum Picture {
    Packed(Arc<Vec<u8>>),
    /// Copied pixels, still to be packed.
    Pixels {
        key: Key,
        w: u32,
        h: u32,
        px: Arc<Vec<u8>>,
    },
}
impl From<Vec<u8>> for Picture {
    fn from(png: Vec<u8>) -> Self {
        Picture::Packed(Arc::new(png))
    }
}
impl Picture {
    fn pack(self, pngs: &Pngs) -> Result<Arc<Vec<u8>>, String> {
        match self {
            Picture::Packed(png) => Ok(png),
            Picture::Pixels { key, w, h, px } => {
                let png = crate::imgfmt::png(w, h, &px, image::ExtendedColorType::Rgba8).map_err(|e| e.to_string())?;
                let png = Arc::new(png);
                lock(pngs).insert(key, png.clone());
                Ok(png)
            }
        }
    }
}

/// The mark of a canvas's flat picture (`layers::picture_mark`), or the picture to read it from.
pub(super) enum Mark {
    Known(u64),
    Of(Arc<Vec<u8>>),
}
impl Mark {
    fn read(self) -> u64 {
        match self {
            Mark::Known(mark) => mark,
            Mark::Of(px) => layers::picture_mark(&px),
        }
    }
}

struct Canvas {
    id: u32,
    name: String,
    meta: serde_json::Value,
    pictures: Vec<Picture>,
    mark: Option<Mark>,
}

impl Canvas {
    /// The layers' record and pictures. An error names the layer that could not be packed.
    fn pack(mut self, pngs: &Pngs) -> Result<(serde_json::Value, Vec<Arc<Vec<u8>>>), String> {
        use rayon::prelude::*;
        let pictures = self.pictures.into_par_iter().map(|p| p.pack(pngs)).collect::<Result<Vec<_>, _>>()?;
        if let Some(mark) = self.mark {
            layers::put_mark(&mut self.meta, mark.read());
        }
        Ok((self.meta, pictures))
    }
}

/// No layers rather than wrong ones: an empty picture in place of one would lose that layer unseen.
fn tell_lost(name: &str, e: &str) {
    crate::modules::notify(
        crate::modules::Level::Error,
        format!("This save holds {name} as one flat picture: a layer could not be written ({e}). Keep Paint open and save again"),
    );
}

fn put<'a>(out: &mut Vec<(String, Vec<u8>)>, id: u32, meta: &serde_json::Value, pictures: impl Iterator<Item = &'a Vec<u8>>) {
    out.push((format!("layers/{id}.json"), serde_json::to_vec(meta).unwrap_or_default()));
    for (k, png) in pictures.enumerate() {
        out.push((format!("layers/{id}_{k}.png"), png.clone()));
    }
}

impl Paint {
    /// The entries of every canvas's layers, the deleted ones' too. `held` has the pictures of canvases that are saved
    /// without the preview on them. With `aside` the pixels that are not packed yet are only copied here; else they are
    /// packed here and the entries are quick to make.
    pub(super) fn layer_files(&self, cx: &TabCtx, held: &HashMap<u32, PixBuf>, aside: bool) -> LaterEntries {
        let deleted = || self.canvases.trash.iter().filter(|(_, t)| !t.blank);
        let mut closed: std::collections::BTreeMap<u32, Arc<layers::Kept>> =
            self.canvases.kept.iter().map(|(id, v)| (*id, v.clone())).collect();
        closed.extend(deleted().filter_map(|(id, t)| Some((*id, t.kept.clone()?))));
        let mut copies = std::mem::take(&mut *lock(&self.canvases.copies));
        let mut used = std::collections::HashSet::new();
        let mut open = vec![];
        for (id, d) in self.canvases.docs.iter().chain(deleted().filter_map(|(id, t)| Some((id, t.doc.as_ref()?)))) {
            let shared = cx.shared.texture(*id);
            let mut take = |b: &PixBuf| -> Result<Picture, String> {
                let key = key(b);
                used.insert(key);
                if let Some(png) = lock(&self.canvases.pngs).get(&key) {
                    return Ok(Picture::Packed(png.clone()));
                }
                if aside {
                    let px = copies.remove(&key).unwrap_or_else(|| Arc::new(crate::util::bytes::copied(&b.px)));
                    return Ok(Picture::Pixels { key, w: b.w as u32, h: b.h as u32, px });
                }
                let png = Arc::new(layers::png_of(b)?);
                lock(&self.canvases.pngs).insert(key, png.clone());
                Ok(Picture::Packed(png))
            };
            let name = shared.map_or("a canvas", |t| t.name.as_str()).to_string();
            match d.stack.save_with(held.get(id).unwrap_or(&d.buf), &mut take) {
                Ok(Some((meta, pictures))) => {
                    let mark = shared.and_then(|t| if aside { d.mark_later(t) } else { d.picture_mark(t).map(Mark::Known) });
                    let mark = mark.or_else(|| self.canvases.trash.get(id)?.mark());
                    open.push(Canvas { id: *id, name, meta, pictures, mark });
                }
                Ok(None) => {
                    closed.remove(id);
                }
                Err(e) => tell_lost(&name, &e),
            }
        }
        lock(&self.canvases.pngs).retain(|k, _| used.contains(k));
        let pngs = self.canvases.pngs.clone();
        Box::new(move || {
            let mut out = vec![];
            for canvas in open {
                let (id, name) = (canvas.id, canvas.name.clone());
                match canvas.pack(&pngs) {
                    Ok((meta, pictures)) => {
                        closed.remove(&id);
                        put(&mut out, id, &meta, pictures.iter().map(|png| &**png));
                    }
                    Err(e) => tell_lost(&name, &e),
                }
            }
            for (id, kept) in &closed {
                put(&mut out, *id, &kept.0, kept.1.iter());
            }
            out
        })
    }

    /// Copies one layer or mask that the coming autosave will need, so that it never has to copy many in one frame.
    pub(super) fn copy_for_autosave(&self, cx: &mut TabCtx) {
        let mut copies = lock(&self.canvases.copies);
        if !cx.shared.autosave.soon {
            // The autosave they were made for took place, or found nothing to save.
            copies.clear();
            return;
        }
        // A save right after a stroke would compose the whole picture for the other modules in one frame (`sync` spreads it).
        let previewing = self.live.as_ref().map(|l| l.doc);
        if self.canvases.docs.values().any(|d| d.push_at.get().is_some() && previewing != Some(d.id)) {
            cx.shared.autosave.copying = true;
        }
        let pngs = lock(&self.canvases.pngs);
        let mut done = false;
        let deleted = self.canvases.trash.values().filter(|t| !t.blank).filter_map(|t| t.doc.as_ref());
        for d in self.canvases.docs.values().chain(deleted).filter(|d| !d.stack.flat_keeps_all()) {
            for (_, _, b) in d.stack.saved_bufs(&d.buf) {
                let key = key(b);
                if pngs.contains_key(&key) || copies.contains_key(&key) {
                    continue;
                }
                if done {
                    cx.shared.autosave.copying = true;
                    return;
                }
                copies.insert(key, Arc::new(crate::util::bytes::copied(&b.px)));
                done = true;
            }
        }
    }

    /// Remembers the saved pictures of a canvas just read, so the first save after opening a file packs only what changed.
    pub(super) fn remember_pngs(&self, stack: &layers::Stack, live: &PixBuf, (meta, saved): &layers::Kept) {
        let mut pngs = lock(&self.canvases.pngs);
        for (k, mask, b) in stack.saved_bufs(live) {
            let at = if mask { meta["layers"][k]["mask"].as_u64().map(|at| at as usize) } else { Some(k) };
            if let Some(png) = at.and_then(|at| saved.get(at)).filter(|png| !png.is_empty()) {
                pngs.insert(key(b), Arc::new(png.clone()));
            }
        }
    }
}

#[cfg(all(test, feature = "m-engine"))]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/packing/tests.rs"]
mod tests;
