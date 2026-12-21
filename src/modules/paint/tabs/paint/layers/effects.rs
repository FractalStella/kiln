use super::super::buf::{PixBuf, Rect};
use super::{BlendSpace, Layer, Merge, Stack, mask, mix};
use std::sync::Arc;

/// The largest outline and glow, and the largest shadow blur, in pixels.
pub const MAX_SIZE: u32 = 128;
/// How far a shadow may sit from its layer, in pixels.
pub const MAX_OFFSET: i32 = 512;

/// An outline around what the layer shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Outline {
    pub on: bool,
    pub colour: [u8; 4],
    pub size: u32,
}

/// A soft copy of the layer's shape under it, moved by `dx`, `dy`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Shadow {
    pub on: bool,
    pub colour: [u8; 4],
    pub dx: i32,
    pub dy: i32,
    pub blur: u32,
}

/// Light around the layer's shape that fades out over `size` pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Glow {
    pub on: bool,
    pub colour: [u8; 4],
    pub size: u32,
}

/// A layer's effects (QA-0204). They stay settings: the picture under the layer is made from its pixels each time
/// they or the settings change, so painting on the layer moves the outline, shadow and glow with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Effects {
    pub outline: Outline,
    pub shadow: Shadow,
    pub glow: Glow,
}

impl Default for Effects {
    /// All off, with usual starting values ready for when one is turned on.
    fn default() -> Self {
        Effects {
            outline: Outline { on: false, colour: [0, 0, 0, 255], size: 3 },
            shadow: Shadow { on: false, colour: [0, 0, 0, 191], dx: 5, dy: 5, blur: 5 },
            glow: Glow { on: false, colour: [255, 255, 190, 191], size: 8 },
        }
    }
}

impl Effects {
    pub fn any(&self) -> bool {
        self.outline.on || self.shadow.on || self.glow.on
    }
    /// How far past the layer's paint the effects reach, in pixels.
    pub fn reach(&self) -> i32 {
        let mut r = 0;
        if self.outline.on {
            r = r.max(self.outline.size as i32 + 1);
        }
        if self.glow.on {
            r = r.max(self.glow.size as i32 + 1);
        }
        if self.shadow.on {
            // `blur` runs three box passes of radius ceil(blur / 3), so it spreads 3 * ceil(blur / 3), up to blur + 2.
            r = r.max(self.shadow.dx.abs().max(self.shadow.dy.abs()) + 3 * self.shadow.blur.div_ceil(3) as i32 + 1);
        }
        r
    }
    pub fn json(&self) -> serde_json::Value {
        let (o, s, g) = (&self.outline, &self.shadow, &self.glow);
        serde_json::json!({
            "outline": { "on": o.on, "colour": o.colour, "size": o.size },
            "shadow": { "on": s.on, "colour": s.colour, "dx": s.dx, "dy": s.dy, "blur": s.blur },
            "glow": { "on": g.on, "colour": g.colour, "size": g.size },
        })
    }
    /// Reads `json`'s output; anything missing keeps its default, so a file without effects has them all off.
    pub fn from_json(v: &serde_json::Value) -> Effects {
        let mut e = Effects::default();
        let colour = |v: &serde_json::Value, or: [u8; 4]| serde_json::from_value::<[u8; 4]>(v.clone()).unwrap_or(or);
        let size = |v: &serde_json::Value, or: u32| v.as_u64().map_or(or, |n| n.min(MAX_SIZE as u64) as u32);
        let offset = |v: &serde_json::Value, or: i32| v.as_i64().map_or(or, |n| n.clamp(-MAX_OFFSET as i64, MAX_OFFSET as i64) as i32);
        let (o, s, g) = (&v["outline"], &v["shadow"], &v["glow"]);
        e.outline.on = o["on"].as_bool().unwrap_or(false);
        e.outline.colour = colour(&o["colour"], e.outline.colour);
        e.outline.size = size(&o["size"], e.outline.size);
        e.shadow.on = s["on"].as_bool().unwrap_or(false);
        e.shadow.colour = colour(&s["colour"], e.shadow.colour);
        e.shadow.dx = offset(&s["dx"], e.shadow.dx);
        e.shadow.dy = offset(&s["dy"], e.shadow.dy);
        e.shadow.blur = size(&s["blur"], e.shadow.blur);
        e.glow.on = g["on"].as_bool().unwrap_or(false);
        e.glow.colour = colour(&g["colour"], e.glow.colour);
        e.glow.size = size(&g["size"], e.glow.size);
        e
    }
}

/// Far for a pixel with no shape in its row or column; finite so the parabola sums below stay exact in f64.
const FAR: f64 = 1e12;

/// One pass of the exact squared distance transform (Felzenszwalb and Huttenlocher, "Distance Transforms of Sampled
/// Functions"): `f` in, the lower envelope of the parabolas it starts in `out`, and in `near` the index whose
/// parabola that is.
fn envelope(f: &[f64], out: &mut [f64], near: &mut [usize], v: &mut [usize], z: &mut [f64]) {
    let n = f.len();
    if n == 0 {
        return;
    }
    let mut k = 0usize;
    v[0] = 0;
    z[0] = f64::NEG_INFINITY;
    z[1] = f64::INFINITY;
    for q in 1..n {
        let qf = q as f64;
        let mut s;
        loop {
            let p = v[k] as f64;
            s = ((f[q] + qf * qf) - (f[v[k]] + p * p)) / (2.0 * qf - 2.0 * p);
            if s <= z[k] && k > 0 {
                k -= 1;
            } else {
                break;
            }
        }
        k += 1;
        v[k] = q;
        z[k] = s;
        z[k + 1] = f64::INFINITY;
    }
    k = 0;
    for (q, (o, at)) in out.iter_mut().zip(near.iter_mut()).enumerate() {
        while z[k + 1] < q as f64 {
            k += 1;
        }
        let d = q as f64 - v[k] as f64;
        *o = d * d + f[v[k]];
        *at = v[k];
    }
}

/// How far each pixel is from the nearest pixel at least half covered by `alpha`, in pixels (0 inside).
pub fn distance(alpha: &[u8], w: usize, h: usize) -> Vec<f32> {
    field(alpha, w, h, false).0
}

/// How far each pixel is from the nearest pixel at least half covered by `alpha` or, when `soft`, with any paint
/// at all; with `soft` also how strong that nearest paint is (its alpha against half cover, at most 1).
fn field(alpha: &[u8], w: usize, h: usize, soft: bool) -> (Vec<f32>, Vec<f32>) {
    let n = w.max(h);
    let (mut v, mut z) = (vec![0usize; n], vec![0f64; n + 1]);
    let (mut f, mut out, mut near) = (vec![0f64; n], vec![0f64; n], vec![0usize; n]);
    let seed = |a: u8| if soft { a > 0 } else { a >= 128 };
    let mut grid: Vec<f64> = alpha.iter().map(|a| if seed(*a) { 0.0 } else { FAR }).collect();
    // The row of the nearest paint in each pixel's column, to find which pixel the nearest paint is.
    let mut row_of = if soft { vec![0u32; w * h] } else { vec![] };
    for x in 0..w {
        for y in 0..h {
            f[y] = grid[y * w + x];
        }
        envelope(&f[..h], &mut out[..h], &mut near[..h], &mut v, &mut z);
        for y in 0..h {
            grid[y * w + x] = out[y];
            if soft {
                row_of[y * w + x] = near[y] as u32;
            }
        }
    }
    let mut strength = if soft { vec![0f32; w * h] } else { vec![] };
    for y in 0..h {
        f[..w].copy_from_slice(&grid[y * w..(y + 1) * w]);
        envelope(&f[..w], &mut out[..w], &mut near[..w], &mut v, &mut z);
        grid[y * w..(y + 1) * w].copy_from_slice(&out[..w]);
        if soft {
            for x in 0..w {
                let sx = near[x];
                let a = alpha[row_of[y * w + sx] as usize * w + sx];
                strength[y * w + x] = (a as f32 / 128.0).min(1.0);
            }
        }
    }
    (grid.into_iter().map(|d| (d.min(FAR) as f32).sqrt()).collect(), strength)
}

/// One box blur pass of radius `r` along rows (`step` 1) or columns (`step` w), by running sums.
fn box_pass(src: &[f32], dst: &mut [f32], w: usize, h: usize, r: usize, rows: bool) {
    let (lines, len) = if rows { (h, w) } else { (w, h) };
    let at = |line: usize, i: usize| if rows { line * w + i } else { i * w + line };
    let span = (2 * r + 1) as f32;
    for line in 0..lines {
        let mut sum = 0.0f32;
        for i in 0..=r.min(len.saturating_sub(1)) {
            sum += src[at(line, i)];
        }
        for i in 0..len {
            dst[at(line, i)] = sum / span;
            if i + r + 1 < len {
                sum += src[at(line, i + r + 1)];
            }
            if i >= r {
                sum -= src[at(line, i - r)];
            }
        }
    }
}

/// `a` blurred by three box passes each way (close to a Gaussian) reaching about `blur` pixels.
pub fn blur(a: &[f32], w: usize, h: usize, blur: u32) -> Vec<f32> {
    let r = (blur as usize).div_ceil(3);
    if r == 0 || w == 0 || h == 0 {
        return a.to_vec();
    }
    let (mut x, mut y) = (a.to_vec(), vec![0f32; a.len()]);
    for _ in 0..3 {
        box_pass(&x, &mut y, w, h, r, true);
        box_pass(&y, &mut x, w, h, r, false);
    }
    x
}

/// `colour` laid over `under` at coverage `cover` (0..1).
fn lay(under: [u8; 4], colour: [u8; 4], cover: f32) -> [u8; 4] {
    let a = (colour[3] as f32 * cover.clamp(0.0, 1.0)).round() as u8;
    // The effect's own picture (shadow, outline, glow) is built in plain numbers; it meets the layer in the
    // canvas's blending space in `Stack::composed`.
    mix(under, [colour[0], colour[1], colour[2], a], 1.0, 0, BlendSpace::Gamma)
}

/// The picture the effects make under a layer whose alpha (mask applied) is `alpha`: shadow at the bottom, glow
/// over it, the outline on top, RGBA. The layer's own pixels go over this.
pub fn render(fx: &Effects, alpha: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut out = vec![0u8; w * h * 4];
    if !fx.any() || alpha.len() < w * h {
        return out;
    }
    if fx.shadow.on {
        let s = &fx.shadow;
        let mut moved = vec![0f32; w * h];
        for y in 0..h as i64 {
            let sy = y - s.dy as i64;
            if sy < 0 || sy >= h as i64 {
                continue;
            }
            for x in 0..w as i64 {
                let sx = x - s.dx as i64;
                if sx >= 0 && sx < w as i64 {
                    moved[y as usize * w + x as usize] = alpha[sy as usize * w + sx as usize] as f32 / 255.0;
                }
            }
        }
        let soft = blur(&moved, w, h, s.blur);
        for (o, c) in out.chunks_exact_mut(4).zip(soft) {
            o.copy_from_slice(&lay([o[0], o[1], o[2], o[3]], s.colour, c));
        }
    }
    if !(fx.glow.on || fx.outline.on) {
        return out;
    }
    let dist = distance(alpha, w, h);
    // Paint under half cover (a soft brush's edge, a faint stroke) gets the effects too, as strongly as it is covered.
    let soft = alpha.iter().any(|a| (1..128).contains(a)).then(|| field(alpha, w, h, true));
    for (i, o) in out.chunks_exact_mut(4).enumerate() {
        let (d, own) = (dist[i], alpha[i] as f32 / 255.0);
        let soft_here = soft.as_ref().map(|(sd, st)| (sd[i], st[i]));
        let cover = |by: &dyn Fn(f32) -> f32| soft_here.map_or(by(d), |(sd, st)| by(d).max(by(sd) * st)).max(own);
        let mut p = [o[0], o[1], o[2], o[3]];
        if fx.glow.on {
            let size = fx.glow.size.max(1) as f32;
            let glow = cover(&|d| {
                let fade = (1.0 - d / size).clamp(0.0, 1.0);
                fade * fade
            });
            p = lay(p, fx.glow.colour, glow);
        }
        if fx.outline.on {
            // Full out to `size` pixels, then a one pixel soft rim so diagonal edges are smooth.
            let outline = cover(&|d| (fx.outline.size as f32 + 1.0 - d).clamp(0.0, 1.0));
            if fx.outline.size > 0 {
                p = lay(p, fx.outline.colour, outline);
            }
        }
        o.copy_from_slice(&p);
    }
    out
}

/// The effects picture kept for one layer, with the key of what it was made from.
pub(super) struct Made {
    uid: u32,
    key: u64,
    /// The key without the pixels' version: while only the pixels change, the picture is made again where they did.
    look: u64,
    px: Arc<Vec<u8>>,
    /// Changes whenever the picture is made again from scratch (not when it is patched where the pixels changed), so
    /// the GPU stack knows when to copy all of it.
    serial: u64,
    /// Where the picture was patched since the GPU stack last read it (`fx_pictures` takes it): a CPU frame can patch
    /// a layer that is no longer current when the GPU next reads, so the GPU cannot work this out itself.
    unread: Option<Rect>,
}
/// An effects picture for the GPU stack: the pixels, `Made::serial`, and where they were patched since the last read.
pub type FxPicture = (Arc<Vec<u8>>, u64, Option<Rect>);
/// The next `Made::serial`.
static NEXT_SERIAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

impl Stack {
    /// What layer `k`'s effects are made from: its pixels' and mask's versions, the size and the settings.
    fn fx_key(&self, k: usize, live: &PixBuf) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (self.pixels(k, live).version, self.fx_look(k, live)).hash(&mut h);
        h.finish()
    }
    /// `fx_key` short of the pixels' version: the settings, the size and the mask.
    fn fx_look(&self, k: usize, live: &PixBuf) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        let l = &self.list[k];
        let px = self.pixels(k, live);
        (px.w, px.h, l.effects, l.masked, l.mask_on, self.mask_px(k, live).map(|b| b.version)).hash(&mut h);
        h.finish()
    }
    /// Makes layer `k`'s effects picture `px` again inside `area` only, from a window wide enough for every effect
    /// to see all the paint that reaches into `area`.
    fn fx_patch(&self, k: usize, live: &PixBuf, px: &mut [u8], area: Rect) {
        let l = &self.list[k];
        let src = self.pixels(k, live);
        let (w, h) = (src.w, src.h);
        let area = area.clip(w, h);
        let margin = l.effects.reach() * 2 + 4;
        let win = Rect::new(area.x - margin, area.y - margin, area.w + 2 * margin, area.h + 2 * margin).clip(w, h);
        if area.is_empty() || win.is_empty() {
            return;
        }
        let mask = if l.mask_on { self.mask_px(k, live) } else { None };
        let mut alpha = Vec::with_capacity((win.w * win.h) as usize);
        for y in win.y..win.y + win.h {
            for x in win.x..win.x + win.w {
                let i = ((y * w + x) * 4) as usize;
                let a = src.px[i + 3];
                alpha.push(match mask {
                    Some(m) => ((a as u32 * mask::mask_value(&m.px[i..i + 4]) as u32) / 255) as u8,
                    None => a,
                });
            }
        }
        let made = render(&l.effects, &alpha, win.w as usize, win.h as usize);
        for y in area.y..area.y + area.h {
            let from = (((y - win.y) * win.w + (area.x - win.x)) * 4) as usize;
            let to = ((y * w + area.x) * 4) as usize;
            let n = (area.w * 4) as usize;
            px[to..to + n].copy_from_slice(&made[from..from + n]);
        }
    }
    /// Layer `k`'s alpha with its mask applied: the shape its effects follow.
    fn fx_alpha(&self, k: usize, live: &PixBuf) -> Vec<u8> {
        let alpha: Vec<u8> = self.pixels(k, live).px.chunks_exact(4).map(|p| p[3]).collect();
        mask::times(Some(alpha), self.mask_values(k, live)).unwrap_or_default()
    }
    /// The effects picture of every layer that has effects on (None for the rest and for folders), made again only
    /// where the layer or its settings changed since the last call.
    pub fn fx_images(&self, live: &PixBuf) -> Vec<Option<Arc<Vec<u8>>>> {
        self.fx_images_in(live, None)
    }
    /// `fx_images`, for showing `area`: when only the current layer's pixels changed, and only inside `area` (its
    /// changed rectangle grown by `fx_reach`), its picture is made again there instead of over the whole canvas,
    /// which made painting on a layer with effects lag (hundreds of milliseconds a frame on a big canvas).
    pub fn fx_images_in(&self, live: &PixBuf, area: Option<Rect>) -> Vec<Option<Arc<Vec<u8>>>> {
        self.fx_made(live, area, false).into_iter().map(|p| p.map(|(px, _, _)| px)).collect()
    }
    /// `fx_images_in` for the GPU stack, each picture with its serial (changes when the picture is made again from
    /// scratch, stays while it is only patched) and the area patched since the last call, which this call forgets.
    pub fn fx_pictures(&self, live: &PixBuf, area: Option<Rect>) -> Vec<Option<FxPicture>> {
        self.fx_made(live, area, true)
    }
    fn fx_made(&self, live: &PixBuf, area: Option<Rect>, gpu_reads: bool) -> Vec<Option<FxPicture>> {
        let wanted = |l: &Layer| !l.folder && l.effects.any();
        if !self.list.iter().any(|l| wanted(l)) {
            if let Ok(mut c) = self.fx_cache.lock() {
                c.clear();
            }
            return vec![None; self.list.len()];
        }
        let Ok(mut cache) = self.fx_cache.lock() else { return vec![None; self.list.len()] };
        cache.retain(|m| self.list.iter().any(|l| l.uid == m.uid && wanted(l)));
        let (w, h) = (live.w.max(0) as usize, live.h.max(0) as usize);
        (0..self.list.len())
            .map(|k| {
                let l = &self.list[k];
                if !wanted(l) {
                    return None;
                }
                let key = self.fx_key(k, live);
                let read = |m: &mut Made| {
                    let unread = if gpu_reads { m.unread.take() } else { m.unread };
                    Some((m.px.clone(), m.serial, unread))
                };
                if let Some(m) = cache.iter_mut().find(|m| m.uid == l.uid && m.key == key) {
                    return read(m);
                }
                let look = self.fx_look(k, live);
                if let Some(area) = area
                    && k == self.active
                    && !self.mask_edit
                    && let Some(m) = cache.iter_mut().find(|m| m.uid == l.uid && m.look == look)
                {
                    // Unshared again once the last frame's composing let go of it, so this copies nothing.
                    self.fx_patch(k, live, &mut Arc::make_mut(&mut m.px)[..], area);
                    m.key = key;
                    m.unread = Some(m.unread.map_or(area, |u| u.union(&area)));
                    return read(m);
                }
                let px = Arc::new(render(&l.effects, &self.fx_alpha(k, live), w, h));
                cache.retain(|m| m.uid != l.uid);
                let serial = NEXT_SERIAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                cache.push(Made { uid: l.uid, key, look, px: px.clone(), serial, unread: None });
                Some((px, serial, None))
            })
            .collect()
    }
    /// How far the current layer's effects reach past its paint: a stroke on it changes the picture that far out.
    pub fn fx_reach(&self) -> i32 {
        let l = &self.list[self.active];
        if l.folder { 0 } else { l.effects.reach() }
    }
    /// `area` grown by `fx_reach`, for redrawing after the current layer changed there.
    pub fn fx_area(&self, area: Rect) -> Rect {
        let r = self.fx_reach();
        if r == 0 { area } else { Rect::new(area.x - r, area.y - r, area.w + 2 * r, area.h + 2 * r) }
    }
    /// Bakes layer `low`'s effects into `out` (its pixels, mask already baked) and turns them off; the uid and the
    /// effects it had, for undo. `low` must be the current layer.
    pub(super) fn bake_fx_into(&mut self, low: usize, out: &mut [u8], w: i32, h: i32) -> Option<(u32, Effects)> {
        let l = &self.list[low];
        if l.folder || !l.effects.any() {
            return None;
        }
        let alpha: Vec<u8> = out.chunks_exact(4).map(|p| p[3]).collect();
        let fx = render(&l.effects, &alpha, w.max(0) as usize, h.max(0) as usize);
        for (p, f) in out.chunks_exact_mut(4).zip(fx.chunks_exact(4)) {
            p.copy_from_slice(&mix([f[0], f[1], f[2], f[3]], [p[0], p[1], p[2], p[3]], 1.0, 0, self.blend));
        }
        self.fx_off(low)
    }
    /// Turns layer `k`'s effects off, its settings kept; the uid and the effects it had, for undo. None without any.
    pub(super) fn fx_off(&mut self, k: usize) -> Option<(u32, Effects)> {
        let l = &mut self.list[k];
        if l.folder || !l.effects.any() {
            return None;
        }
        let had = l.effects;
        (l.effects.outline.on, l.effects.shadow.on, l.effects.glow.on) = (false, false, false);
        Some((l.uid, had))
    }
    /// Apply effects: the current layer's pixels take its effects as they show,
    /// and the effects turn off, as one undo step.
    pub fn apply_effects(&mut self, live: &mut PixBuf) {
        self.edit_mask(live, false);
        let a = self.active;
        if self.list[a].folder || !self.list[a].effects.any() {
            return;
        }
        self.track(true);
        // The pixels now hold more than a fill or text layer's settings make, so it becomes an ordinary layer.
        let low_set = self.drop_settings(a);
        let mut out = live.px.clone();
        let low_mask = self.bake_mask_into(a, &mut out);
        let low_fx = self.bake_fx_into(a, &mut out, live.w, live.h);
        live.replace_all(live.w, live.h, out);
        self.wrote();
        self.merges.push(Merge { pos: self.history.len() - 1, uids: vec![], low_mask, low_fx, low_set, look: None });
        self.resync();
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/paint/tabs/paint/layers/effects/tests.rs"]
mod tests;
