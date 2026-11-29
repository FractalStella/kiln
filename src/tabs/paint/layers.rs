use super::buf::{PixBuf, Rect};

pub const MODES: [&str; 7] = ["Normal", "Multiply", "Screen", "Overlay", "Add", "Darken", "Lighten"];

pub struct Layer { pub uid: u32, pub name: String, pub shown: bool, pub opacity: f32, pub mode: u8, pub clipped: bool, pub keep_alpha: bool, pub buf: Option<PixBuf> }
impl Layer {
    pub fn plain(uid: u32, name: impl Into<String>) -> Layer { Layer { uid, name: name.into(), shown: true, opacity: 1.0, mode: 0, clipped: false, keep_alpha: false, buf: None } }
    fn is_plain(&self) -> bool { self.shown && self.opacity >= 0.999 && self.mode == 0 && !self.clipped }
}

pub struct Stack { pub list: Vec<Layer>, pub active: usize, next: u32, history: Vec<u32>, undone: Vec<u32>, pub removed: Option<(usize, Layer)> }
impl Default for Stack { fn default() -> Self { Stack { list: vec![Layer::plain(1, "Layer 1")], active: 0, next: 1, history: vec![], undone: vec![], removed: None } } }

fn blend(mode: u8, under: f32, top: f32) -> f32 {
    match mode { 1 => under * top, 2 => 1.0 - (1.0 - under) * (1.0 - top), 3 => if under < 0.5 { 2.0 * under * top } else { 1.0 - 2.0 * (1.0 - under) * (1.0 - top) }, 4 => (under + top).min(1.0), 5 => under.min(top), 6 => under.max(top), _ => top }
}
pub fn mix(under: [u8; 4], top: [u8; 4], opacity: f32, mode: u8) -> [u8; 4] {
    let sa = top[3] as f32 / 255.0 * opacity.clamp(0.0, 1.0); if sa <= 0.0 { return under; }
    let da = under[3] as f32 / 255.0; let out = sa + da * (1.0 - sa);
    let c: [u8; 3] = std::array::from_fn(|k| {
        let (u, t) = (under[k] as f32 / 255.0, top[k] as f32 / 255.0);
        let seen = (1.0 - da) * t + da * blend(mode, u, t);
        (((seen * sa + u * da * (1.0 - sa)) / out) * 255.0).round().clamp(0.0, 255.0) as u8
    });
    [c[0], c[1], c[2], (out * 255.0).round() as u8]
}

impl Stack {
    pub fn simple(&self) -> bool { self.list.len() == 1 && self.list[0].is_plain() }
    fn pixels<'a>(&'a self, k: usize, live: &'a PixBuf) -> &'a PixBuf { if k == self.active { live } else { self.list[k].buf.as_ref().unwrap_or(live) } }
    pub fn compose_into(&self, live: &PixBuf, out: &mut [u8], area: Rect) {
        let r = area.clip(live.w, live.h);
        let w = live.w as usize;
        for y in r.y..r.y + r.h { for x in r.x..r.x + r.w {
            let i = (y as usize * w + x as usize) * 4;
            let mut seen = [0u8; 4]; let mut base_alpha = 0u8;
            for (k, layer) in self.list.iter().enumerate() {
                let px = self.pixels(k, live);
                if !layer.clipped { base_alpha = if layer.shown { px.px[i + 3] } else { 0 }; }
                if !layer.shown { continue; }
                let mut top = [px.px[i], px.px[i + 1], px.px[i + 2], px.px[i + 3]];
                if layer.clipped { top[3] = ((top[3] as u32 * base_alpha as u32) / 255) as u8; }
                seen = mix(seen, top, layer.opacity, layer.mode);
            }
            out[i..i + 4].copy_from_slice(&seen);
        } }
    }
    pub fn flat(&self, live: &PixBuf) -> Vec<u8> { if self.simple() { return live.px.clone(); } let mut out = vec![0u8; live.px.len()]; self.compose_into(live, &mut out, live.full()); out }

    pub fn same_size(&mut self, w: i32, h: i32) {
        for l in &mut self.list { if let Some(b) = &mut l.buf && (b.w, b.h) != (w, h) {
            let mut px = vec![0u8; (w * h * 4) as usize];
            for y in 0..h { for x in 0..w { let (sx, sy) = ((x as i64 * b.w as i64 / w.max(1) as i64) as i32, (y as i64 * b.h as i64 / h.max(1) as i64) as i32); let c = b.get(sx.min(b.w - 1), sy.min(b.h - 1)); let i = ((y * w + x) * 4) as usize; px[i..i + 4].copy_from_slice(&c); } }
            b.replace_all(w, h, px);
        } }
    }

    pub fn switch(&mut self, live: &mut PixBuf, to: usize) {
        if to == self.active || to >= self.list.len() { return; }
        live.end();
        let Some(mut incoming) = self.list[to].buf.take() else { return };
        incoming.resized = true; incoming.dirty = Some(incoming.full());
        incoming.version = live.version + 1;
        let outgoing = std::mem::replace(live, incoming);
        self.list[self.active].buf = Some(outgoing); self.active = to;
    }
    pub fn add(&mut self, live: &mut PixBuf, pixels: Option<Vec<u8>>, name: Option<String>) {
        self.next += 1; let mut layer = Layer::plain(self.next, name.unwrap_or_else(|| format!("Layer {}", self.next)));
        let px = pixels.filter(|p| p.len() == live.px.len()).unwrap_or_else(|| vec![0u8; live.px.len()]);
        layer.buf = Some(PixBuf::new(live.w, live.h, px));
        let at = self.active + 1; self.list.insert(at, layer); self.switch(live, at);
    }
    pub fn duplicate(&mut self, live: &mut PixBuf) { let (px, name, from) = (live.px.clone(), format!("{} copy", self.list[self.active].name), self.active); let (o, m, c) = (self.list[from].opacity, self.list[from].mode, self.list[from].clipped); self.add(live, Some(px), Some(name)); let l = &mut self.list[self.active]; l.opacity = o; l.mode = m; l.clipped = c; }
    pub fn remove(&mut self, live: &mut PixBuf) {
        if self.list.len() < 2 { return; }
        let gone = self.active; let to = if gone == 0 { 1 } else { gone - 1 };
        self.switch(live, to);
        let layer = self.list.remove(gone); if self.active > gone { self.active -= 1; }
        self.removed = Some((gone, layer)); live.dirty = Some(live.full()); live.version += 1;
    }
    pub fn restore(&mut self, live: &mut PixBuf) { if let Some((at, layer)) = self.removed.take() { let at = at.min(self.list.len()); self.list.insert(at, layer); if at <= self.active { self.active += 1; } self.switch(live, at); self.same_size(live.w, live.h); } }
    pub fn shift(&mut self, live: &mut PixBuf, up: bool) {
        let to = if up { self.active + 1 } else { self.active.wrapping_sub(1) }; if to >= self.list.len() { return; }
        self.list.swap(self.active, to); self.active = to; live.dirty = Some(live.full()); live.version += 1;
    }
    pub fn merge_down(&mut self, live: &mut PixBuf) {
        if self.active == 0 { return; }
        let top = self.active; let (o, m, shown) = (self.list[top].opacity, self.list[top].mode, self.list[top].shown);
        let upper = live.px.clone();
        self.switch(live, top - 1);
        let mut out = live.px.clone();
        if shown { for (u, t) in out.chunks_exact_mut(4).zip(upper.chunks_exact(4)) { let c = mix([u[0], u[1], u[2], u[3]], [t[0], t[1], t[2], t[3]], o, m); u.copy_from_slice(&c); } }
        live.replace_all(live.w, live.h, out); self.wrote();
        let layer = self.list.remove(top); self.removed = Some((top, layer));
    }
    pub fn wrote(&mut self) { self.history.push(self.list[self.active].uid); if self.history.len() > 400 { self.history.remove(0); } self.undone.clear(); }
    fn step(&mut self, live: &mut PixBuf, back: bool) -> bool {
        loop {
            let Some(uid) = (if back { self.history.pop() } else { self.undone.pop() }) else { return if back { live.undo() } else { live.redo() } };
            let Some(at) = self.list.iter().position(|l| l.uid == uid) else { continue };
            self.switch(live, at);
            let done = if back { live.undo() } else { live.redo() };
            if done { if back { self.undone.push(uid) } else { self.history.push(uid) } return true; }
        }
    }
    pub fn undo(&mut self, live: &mut PixBuf) -> bool { self.step(live, true) }
    pub fn can_undo(&self, live: &PixBuf) -> bool { !self.history.is_empty() || live.can_undo() }
    pub fn can_redo(&self, live: &PixBuf) -> bool { !self.undone.is_empty() || live.can_redo() }
    pub fn redo(&mut self, live: &mut PixBuf) -> bool { self.step(live, false) }

    pub fn save(&self, live: &PixBuf) -> Option<(serde_json::Value, Vec<Vec<u8>>)> {
        if self.simple() { return None; }
        let meta = serde_json::json!({ "active": self.active, "layers": self.list.iter().map(|l| serde_json::json!({ "name": l.name, "shown": l.shown, "opacity": l.opacity, "mode": l.mode, "clipped": l.clipped, "keep_alpha": l.keep_alpha })).collect::<Vec<_>>() });
        let pictures = (0..self.list.len()).map(|k| { let b = self.pixels(k, live); crate::project::png(b.w as u32, b.h as u32, &b.px, image::ExtendedColorType::Rgba8).unwrap_or_default() }).collect();
        Some((meta, pictures))
    }
    pub fn load(meta: &serde_json::Value, pictures: &[Vec<u8>], flat: &[u8], w: i32, h: i32) -> Option<(Stack, PixBuf)> {
        let list = meta["layers"].as_array()?; if list.is_empty() || list.len() != pictures.len() { return None; }
        let mut stack = Stack { list: vec![], active: 0, next: 0, history: vec![], undone: vec![], removed: None };
        for (k, (m, bytes)) in list.iter().zip(pictures).enumerate() {
            let (pw, ph, px) = crate::project::decode_rgba(bytes)?; if (pw as i32, ph as i32) != (w, h) { return None; }
            stack.next += 1; let mut l = Layer::plain(stack.next, m["name"].as_str().unwrap_or("Layer"));
            l.shown = m["shown"].as_bool().unwrap_or(true); l.opacity = m["opacity"].as_f64().unwrap_or(1.0) as f32; l.mode = m["mode"].as_u64().unwrap_or(0) as u8; l.clipped = m["clipped"].as_bool().unwrap_or(false); l.keep_alpha = m["keep_alpha"].as_bool().unwrap_or(false);
            l.buf = Some(PixBuf::new(w, h, px)); stack.list.push(l); let _ = k;
        }
        let active = (meta["active"].as_u64().unwrap_or(0) as usize).min(stack.list.len() - 1);
        let live = stack.list[active].buf.take()?; stack.active = active;
        let made = stack.flat(&live);
        let close = made.len() == flat.len() && made.iter().zip(flat).all(|(a, b)| a.abs_diff(*b) <= 2);
        close.then_some((stack, live))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn live() -> PixBuf { PixBuf::new(4, 4, [200u8, 200, 200, 255].repeat(16)) }
    #[test] fn layers_composite_with_modes_opacity_and_clipping() {
        let mut b = live(); let mut s = Stack::default(); assert!(s.simple());
        s.add(&mut b, None, None); b.put(1, 1, [100, 0, 0, 255]);
        assert_eq!(&s.flat(&b)[(5 * 4)..(5 * 4 + 4)], &[100, 0, 0, 255]);
        s.list[1].mode = 1; assert_eq!(&s.flat(&b)[20..24], &[78, 0, 0, 255]);
        s.list[1].mode = 0; s.list[1].opacity = 0.5; assert_eq!(&s.flat(&b)[20..24], &[150, 100, 100, 255]);
        s.list[1].shown = false; assert_eq!(&s.flat(&b)[20..24], &[200, 200, 200, 255]);
        let mut base = PixBuf::new(4, 4, vec![0; 64]); base.put(0, 0, [0, 0, 0, 255]); let mut c = Stack::default(); c.add(&mut base, Some([255u8, 0, 0, 255].repeat(16)), None); c.list[1].clipped = true;
        let flat = c.flat(&base); assert_eq!(&flat[0..4], &[255, 0, 0, 255]); assert_eq!(flat[4 * 5 + 3], 0, "clipped paint only shows where the layer below has paint");
    }
    #[test] fn undo_follows_the_order_you_worked_in_across_layers() {
        let mut b = live(); let mut s = Stack::default();
        let paint = |s: &mut Stack, b: &mut PixBuf, x: i32| { b.begin(); b.put(x, 0, [1, 2, 3, 255]); if b.end() { s.wrote(); } };
        paint(&mut s, &mut b, 0); s.add(&mut b, None, None); paint(&mut s, &mut b, 1); s.switch(&mut b, 0); paint(&mut s, &mut b, 2);
        assert!(s.undo(&mut b)); assert_eq!(s.active, 0); assert_eq!(b.get(2, 0), [200, 200, 200, 255]);
        assert!(s.undo(&mut b)); assert_eq!(s.active, 1); assert_eq!(b.get(1, 0)[3], 0);
        assert!(s.redo(&mut b)); assert_eq!(b.get(1, 0), [1, 2, 3, 255]);
    }
    #[test] fn merge_delete_restore_resize_and_saving() {
        let mut b = live(); let mut s = Stack::default(); s.add(&mut b, None, None); b.put(1, 1, [10, 20, 30, 255]);
        let before = s.flat(&b); let (meta, pics) = s.save(&b).unwrap(); let (back, buf) = Stack::load(&meta, &pics, &before, 4, 4).unwrap(); assert_eq!(back.list.len(), 2); assert_eq!(back.flat(&buf), before);
        assert!(Stack::load(&meta, &pics, &vec![9; 64], 4, 4).is_none(), "a picture changed elsewhere drops the old layers");
        s.remove(&mut b); assert_eq!(s.list.len(), 1); s.restore(&mut b); assert_eq!(s.flat(&b), before);
        s.merge_down(&mut b); assert_eq!(s.list.len(), 1); assert_eq!(b.px, before);
        s.add(&mut b, None, None); b.replace_all(8, 8, vec![0; 256]); s.same_size(8, 8); assert_eq!(s.flat(&b).len(), 256);
    }
}
