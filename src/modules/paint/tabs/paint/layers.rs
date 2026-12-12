use super::buf::{PixBuf, Rect};

pub const MODES: [&str; 7] = ["Normal", "Multiply", "Screen", "Overlay", "Add", "Darken", "Lighten"];

pub struct Layer {
    pub uid: u32,
    pub name: String,
    pub shown: bool,
    pub opacity: f32,
    pub mode: u8,
    pub clipped: bool,
    pub keep_alpha: bool,
    /// Layer colour (QA-0081, as in Clip Studio): while on, the layer shows in `tint`, dark parts in the colour and
    /// light parts fading to white, without changing its pixels. Merging down bakes it in, as it is seen.
    pub tint_on: bool,
    pub tint: [u8; 3],
    pub buf: Option<PixBuf>,
}

/// A new layer's colour: blue, the usual first layer colour of painting apps.
pub fn default_tint() -> [u8; 3] {
    let c = crate::theme::GROUP_6;
    [c.r(), c.g(), c.b()]
}

/// `px` as a layer coloured `tint` shows it: its darkness becomes the colour, its alpha stays.
pub fn tinted(px: [u8; 4], tint: [u8; 3]) -> [u8; 4] {
    // Rec. 601 luma weights, in thousandths.
    let light = (299 * px[0] as u32 + 587 * px[1] as u32 + 114 * px[2] as u32) / 1000;
    let c = |k: usize| (tint[k] as u32 + (255 - tint[k] as u32) * light / 255) as u8;
    [c(0), c(1), c(2), px[3]]
}
impl Layer {
    pub fn plain(uid: u32, name: impl Into<String>) -> Layer {
        Layer {
            uid,
            name: name.into(),
            shown: true,
            opacity: 1.0,
            mode: 0,
            clipped: false,
            keep_alpha: false,
            tint_on: false,
            tint: default_tint(),
            buf: None,
        }
    }
    fn is_plain(&self) -> bool {
        self.shown && self.opacity >= 0.999 && self.mode == 0 && !self.clipped && !self.tint_on
    }
}

pub struct Stack {
    pub list: Vec<Layer>,
    pub active: usize,
    next: u32,
    history: Vec<u32>,
    undone: Vec<u32>,
    pub removed: Option<(usize, Layer)>,
}
impl Default for Stack {
    fn default() -> Self {
        Stack { list: vec![Layer::plain(1, "Layer 1")], active: 0, next: 1, history: vec![], undone: vec![], removed: None }
    }
}

fn blend(mode: u8, under: f32, top: f32) -> f32 {
    match mode {
        1 => under * top,
        2 => 1.0 - (1.0 - under) * (1.0 - top),
        3 => {
            if under < 0.5 {
                2.0 * under * top
            } else {
                1.0 - 2.0 * (1.0 - under) * (1.0 - top)
            }
        }
        4 => (under + top).min(1.0),
        5 => under.min(top),
        6 => under.max(top),
        _ => top,
    }
}
pub fn mix(under: [u8; 4], top: [u8; 4], opacity: f32, mode: u8) -> [u8; 4] {
    let sa = top[3] as f32 / 255.0 * opacity.clamp(0.0, 1.0);
    if sa <= 0.0 {
        return under;
    }
    let da = under[3] as f32 / 255.0;
    let out = sa + da * (1.0 - sa);
    let c: [u8; 3] = std::array::from_fn(|k| {
        let (u, t) = (under[k] as f32 / 255.0, top[k] as f32 / 255.0);
        let seen = (1.0 - da) * t + da * blend(mode, u, t);
        (((seen * sa + u * da * (1.0 - sa)) / out) * 255.0).round().clamp(0.0, 255.0) as u8
    });
    [c[0], c[1], c[2], (out * 255.0).round() as u8]
}

impl Stack {
    pub fn simple(&self) -> bool {
        self.list.len() == 1 && self.list[0].is_plain()
    }
    fn pixels<'a>(&'a self, k: usize, live: &'a PixBuf) -> &'a PixBuf {
        if k == self.active { live } else { self.list[k].buf.as_ref().unwrap_or(live) }
    }
    pub fn compose_into(&self, live: &PixBuf, out: &mut [u8], area: Rect) {
        let r = area.clip(live.w, live.h);
        let w = live.w as usize;
        for y in r.y..r.y + r.h {
            for x in r.x..r.x + r.w {
                let i = (y as usize * w + x as usize) * 4;
                out[i..i + 4].copy_from_slice(&self.seen_at(live, i));
            }
        }
    }
    /// The pixel at byte offset `i` as every shown layer makes it.
    fn seen_at(&self, live: &PixBuf, i: usize) -> [u8; 4] {
        let mut seen = [0u8; 4];
        let mut base_alpha = 0u8;
        for (k, layer) in self.list.iter().enumerate() {
            let px = self.pixels(k, live);
            if !layer.clipped {
                base_alpha = if layer.shown { px.px[i + 3] } else { 0 };
            }
            if !layer.shown {
                continue;
            }
            let mut top = [px.px[i], px.px[i + 1], px.px[i + 2], px.px[i + 3]];
            if layer.clipped {
                top[3] = ((top[3] as u32 * base_alpha as u32) / 255) as u8;
            }
            if layer.tint_on {
                top = tinted(top, layer.tint);
            }
            seen = mix(seen, top, layer.opacity, layer.mode);
        }
        seen
    }
    /// The pixel at (x, y) as it shows on the canvas, all layers together: what the colour picker takes, so an empty
    /// layer over the Background (QA-0053) still picks the colour seen.
    pub fn seen(&self, live: &PixBuf, x: i32, y: i32) -> [u8; 4] {
        if x < 0 || y < 0 || x >= live.w || y >= live.h {
            return [0; 4];
        }
        self.seen_at(live, (y as usize * live.w as usize + x as usize) * 4)
    }
    /// Feeds everything `save` would write into `h`, without encoding a picture: the layers' settings and each
    /// one's pixel version (QA-0122).
    pub fn revision(&self, live: &PixBuf, h: &mut impl std::hash::Hasher) {
        use std::hash::Hash;
        (self.active, self.list.len(), live.w, live.h).hash(h);
        for (k, l) in self.list.iter().enumerate() {
            (l.uid, &l.name, l.shown, l.opacity.to_bits(), l.mode, l.clipped, l.keep_alpha, self.pixels(k, live).version).hash(h);
        }
    }
    pub fn flat(&self, live: &PixBuf) -> Vec<u8> {
        if self.simple() {
            return live.px.clone();
        }
        let mut out = vec![0u8; live.px.len()];
        self.compose_into(live, &mut out, live.full());
        out
    }

    pub fn same_size(&mut self, w: i32, h: i32) {
        for l in &mut self.list {
            if let Some(b) = &mut l.buf
                && (b.w, b.h) != (w, h)
            {
                let mut px = vec![0u8; (w * h * 4) as usize];
                for y in 0..h {
                    for x in 0..w {
                        let (sx, sy) = ((x as i64 * b.w as i64 / w.max(1) as i64) as i32, (y as i64 * b.h as i64 / h.max(1) as i64) as i32);
                        let c = b.get(sx.min(b.w - 1), sy.min(b.h - 1));
                        let i = ((y * w + x) * 4) as usize;
                        px[i..i + 4].copy_from_slice(&c);
                    }
                }
                b.replace_all(w, h, px);
            }
        }
    }

    pub fn switch(&mut self, live: &mut PixBuf, to: usize) {
        if to == self.active || to >= self.list.len() {
            return;
        }
        live.end();
        let Some(mut incoming) = self.list[to].buf.take() else { return };
        incoming.resized = true;
        incoming.dirty = Some(incoming.full());
        incoming.version = live.version + 1;
        let outgoing = std::mem::replace(live, incoming);
        self.list[self.active].buf = Some(outgoing);
        self.active = to;
    }
    /// A new canvas (QA-0053): its fill as a Background layer under an empty Layer 1, which is the one drawn on.
    pub fn with_background(w: i32, h: i32, fill: Vec<u8>) -> (Stack, PixBuf) {
        let mut background = Layer::plain(1, "Background");
        background.buf = Some(PixBuf::new(w, h, fill));
        let list = vec![background, Layer::plain(2, "Layer 1")];
        let stack = Stack { list, active: 1, next: 2, history: vec![], undone: vec![], removed: None };
        (stack, PixBuf::new(w, h, vec![0; (w * h * 4) as usize]))
    }
    /// The first "Layer N" no layer is called yet, so a canvas with a Background still gets Layer 2 next.
    fn free_name(&self) -> String {
        (1..).map(|n| format!("Layer {n}")).find(|name| self.list.iter().all(|l| l.name != *name)).unwrap_or_default()
    }
    pub fn add(&mut self, live: &mut PixBuf, pixels: Option<Vec<u8>>, name: Option<String>) {
        self.next += 1;
        let mut layer = Layer::plain(self.next, name.unwrap_or_else(|| self.free_name()));
        let px = pixels.filter(|p| p.len() == live.px.len()).unwrap_or_else(|| vec![0u8; live.px.len()]);
        layer.buf = Some(PixBuf::new(live.w, live.h, px));
        let at = self.active + 1;
        self.list.insert(at, layer);
        self.switch(live, at);
    }
    pub fn duplicate(&mut self, live: &mut PixBuf) {
        let (px, name, from) = (live.px.clone(), format!("{} copy", self.list[self.active].name), self.active);
        let (o, m, c) = (self.list[from].opacity, self.list[from].mode, self.list[from].clipped);
        let (tint_on, tint) = (self.list[from].tint_on, self.list[from].tint);
        self.add(live, Some(px), Some(name));
        let l = &mut self.list[self.active];
        l.opacity = o;
        l.mode = m;
        l.clipped = c;
        l.tint_on = tint_on;
        l.tint = tint;
    }
    pub fn remove(&mut self, live: &mut PixBuf) {
        if self.list.len() < 2 {
            return;
        }
        let gone = self.active;
        let to = if gone == 0 { 1 } else { gone - 1 };
        self.switch(live, to);
        let layer = self.list.remove(gone);
        if self.active > gone {
            self.active -= 1;
        }
        self.removed = Some((gone, layer));
        live.dirty = Some(live.full());
        live.version += 1;
    }
    pub fn restore(&mut self, live: &mut PixBuf) {
        if let Some((at, layer)) = self.removed.take() {
            let at = at.min(self.list.len());
            self.list.insert(at, layer);
            if at <= self.active {
                self.active += 1;
            }
            self.switch(live, at);
            self.same_size(live.w, live.h);
        }
    }
    pub fn shift(&mut self, live: &mut PixBuf, up: bool) {
        let to = if up { self.active + 1 } else { self.active.wrapping_sub(1) };
        if to >= self.list.len() {
            return;
        }
        self.list.swap(self.active, to);
        self.active = to;
        live.dirty = Some(live.full());
        live.version += 1;
    }
    /// Moves layer `from` to index `to` (QA-0137, dragged in the list); the active layer stays the one drawn on.
    pub fn move_to(&mut self, live: &mut PixBuf, from: usize, to: usize) {
        if from == to || from >= self.list.len() || to >= self.list.len() {
            return;
        }
        let uid = self.list[self.active].uid;
        let l = self.list.remove(from);
        self.list.insert(to, l);
        self.active = self.list.iter().position(|l| l.uid == uid).unwrap_or(0);
        live.dirty = Some(live.full());
        live.version += 1;
    }
    pub fn merge_down(&mut self, live: &mut PixBuf) {
        if self.active == 0 {
            return;
        }
        let top = self.active;
        let (o, m, shown) = (self.list[top].opacity, self.list[top].mode, self.list[top].shown);
        let tint = self.list[top].tint_on.then_some(self.list[top].tint);
        let upper = live.px.clone();
        self.switch(live, top - 1);
        let mut out = live.px.clone();
        if shown {
            for (u, t) in out.chunks_exact_mut(4).zip(upper.chunks_exact(4)) {
                let mut t = [t[0], t[1], t[2], t[3]];
                if let Some(tint) = tint {
                    t = tinted(t, tint);
                }
                let c = mix([u[0], u[1], u[2], u[3]], t, o, m);
                u.copy_from_slice(&c);
            }
        }
        live.replace_all(live.w, live.h, out);
        self.wrote();
        let layer = self.list.remove(top);
        self.removed = Some((top, layer));
    }
    /// Merges the layers at `at` (QA-0151) into the lowest of them, bottom to top as each one is seen; the others are
    /// removed (Undo Layer brings back the last one). Layers in between that are not listed keep their place.
    pub fn merge_many(&mut self, live: &mut PixBuf, at: &[usize]) {
        let mut at: Vec<usize> = at.iter().copied().filter(|k| *k < self.list.len()).collect();
        at.sort_unstable();
        at.dedup();
        let Some((&low, rest)) = at.split_first() else { return };
        if rest.is_empty() {
            return;
        }
        let tops: Vec<(Vec<u8>, f32, u8, bool, Option<[u8; 3]>)> = rest
            .iter()
            .map(|&k| {
                let l = &self.list[k];
                (self.pixels(k, live).px.clone(), l.opacity, l.mode, l.shown, l.tint_on.then_some(l.tint))
            })
            .collect();
        self.switch(live, low);
        let mut out = live.px.clone();
        for (upper, o, m, shown, tint) in tops {
            if !shown {
                continue;
            }
            for (u, t) in out.chunks_exact_mut(4).zip(upper.chunks_exact(4)) {
                let mut t = [t[0], t[1], t[2], t[3]];
                if let Some(tint) = tint {
                    t = tinted(t, tint);
                }
                u.copy_from_slice(&mix([u[0], u[1], u[2], u[3]], t, o, m));
            }
        }
        live.replace_all(live.w, live.h, out);
        self.wrote();
        for &k in rest.iter().rev() {
            let layer = self.list.remove(k);
            self.removed = Some((k, layer));
        }
    }
    /// Merge visible (QA-0151): every shown layer into the lowest shown one.
    pub fn merge_visible(&mut self, live: &mut PixBuf) {
        let shown: Vec<usize> = (0..self.list.len()).filter(|k| self.list[*k].shown).collect();
        self.merge_many(live, &shown);
    }
    pub fn wrote(&mut self) {
        self.history.push(self.list[self.active].uid);
        if self.history.len() > 400 {
            self.history.remove(0);
        }
        self.undone.clear();
    }
    fn step(&mut self, live: &mut PixBuf, back: bool) -> bool {
        loop {
            let Some(uid) = (if back { self.history.pop() } else { self.undone.pop() }) else {
                return if back { live.undo() } else { live.redo() };
            };
            let Some(at) = self.list.iter().position(|l| l.uid == uid) else { continue };
            self.switch(live, at);
            let done = if back { live.undo() } else { live.redo() };
            if done {
                if back {
                    self.undone.push(uid)
                } else {
                    self.history.push(uid)
                }
                return true;
            }
        }
    }
    pub fn undo(&mut self, live: &mut PixBuf) -> bool {
        self.step(live, true)
    }
    pub fn redo(&mut self, live: &mut PixBuf) -> bool {
        self.step(live, false)
    }

    pub fn save(&self, live: &PixBuf) -> Option<(serde_json::Value, Vec<Vec<u8>>)> {
        if self.simple() {
            return None;
        }
        let meta = serde_json::json!({ "active": self.active, "layers": self.list.iter().map(|l| serde_json::json!({ "name": l.name, "shown": l.shown, "opacity": l.opacity, "mode": l.mode, "clipped": l.clipped, "keep_alpha": l.keep_alpha, "tint_on": l.tint_on, "tint": l.tint })).collect::<Vec<_>>() });
        let pictures = (0..self.list.len())
            .map(|k| {
                let b = self.pixels(k, live);
                crate::imgfmt::png(b.w as u32, b.h as u32, &b.px, image::ExtendedColorType::Rgba8).unwrap_or_default()
            })
            .collect();
        Some((meta, pictures))
    }
    pub fn load(meta: &serde_json::Value, pictures: &[Vec<u8>], flat: &[u8], w: i32, h: i32) -> Option<(Stack, PixBuf)> {
        let list = meta["layers"].as_array()?;
        if list.is_empty() || list.len() != pictures.len() {
            return None;
        }
        let mut stack = Stack { list: vec![], active: 0, next: 0, history: vec![], undone: vec![], removed: None };
        for (k, (m, bytes)) in list.iter().zip(pictures).enumerate() {
            let (pw, ph, px) = crate::imgfmt::decode_rgba(bytes)?;
            if (pw as i32, ph as i32) != (w, h) {
                return None;
            }
            stack.next += 1;
            let mut l = Layer::plain(stack.next, m["name"].as_str().unwrap_or("Layer"));
            l.shown = m["shown"].as_bool().unwrap_or(true);
            l.opacity = m["opacity"].as_f64().unwrap_or(1.0) as f32;
            l.mode = m["mode"].as_u64().unwrap_or(0) as u8;
            l.clipped = m["clipped"].as_bool().unwrap_or(false);
            l.keep_alpha = m["keep_alpha"].as_bool().unwrap_or(false);
            l.tint_on = m["tint_on"].as_bool().unwrap_or(false);
            if let Ok(t) = serde_json::from_value::<[u8; 3]>(m["tint"].clone()) {
                l.tint = t;
            }
            l.buf = Some(PixBuf::new(w, h, px));
            stack.list.push(l);
            let _ = k;
        }
        let active = (meta["active"].as_u64().unwrap_or(0) as usize).min(stack.list.len() - 1);
        let live = stack.list[active].buf.take()?;
        stack.active = active;
        let made = stack.flat(&live);
        // Layers are kept beside the shared texture: if another module changed the texture, the saved layers no longer match and are dropped (the flat picture wins).
        let close = made.len() == flat.len() && made.iter().zip(flat).all(|(a, b)| a.abs_diff(*b) <= 2);
        close.then_some((stack, live))
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/layers/tests.rs"]
mod tests;
