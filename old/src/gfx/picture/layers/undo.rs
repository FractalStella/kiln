use super::super::buf::PixBuf;
use super::super::ops::{self, Img};
use super::aside::{self, Aside, Pair};
use super::settings::Meta;
use super::{BlendSpace, Decal, Fill, Flats, Layer, Linked, Merge, Remap, RulerLayer, Slots, Stack, TextLayer};
use std::sync::Arc;

impl Stack {
    /// Changes every picture of every layer with `f` (Resize, Crop, Rotate, Flip): pixels and masks, the layers
    /// waiting for a redo and those in "Bring back" too, as one undo step named `label` (icon, words). `f` gives
    /// pictures of one size for pictures of one size. No stroke may be open.
    /// `place` is where `f` puts a point: fill, text and ruler settings follow it, in the same step.
    pub fn reshape(&mut self, live: &mut PixBuf, label: (&'static str, &'static str), place: Remap, f: impl Fn(&Img) -> Img) {
        self.track(true);
        let size = (live.w, live.h);
        let looks =
            self.every_layer().filter(|l| l.kind().made() || l.rulers.is_some() || l.linked.is_some()).map(|l| Look::of(l)).collect();
        let colours = self.colours.clone();
        let slots = colours.clone();
        let parked = self.park(live);
        let mut pics = vec![];
        for l in self.every_layer() {
            let uid = l.uid;
            for (part, b) in parts(l) {
                let mut out = f(&b.crop(b.full()));
                // A smooth resize blends colours an indexed canvas does not have.
                if part == Part::Pixels
                    && let Some(c) = &colours
                {
                    c.snap(&mut out);
                }
                let (w, h, px) = b.swap_picture(out.w, out.h, out.d);
                pics.push(Pic { uid, part, w, h, px });
            }
        }
        self.unpark(live, parked);
        // A flip or a turn has no fill or text setting to match it: those keep theirs.
        if let Some((scale, shift)) = place.frame() {
            self.reframe(scale, shift);
        }
        // The next edit of a text layer makes all its pixels again: these only look like its settings.
        for t in self.every_layer().filter_map(|l| l.text.as_mut()) {
            t.stale = true;
        }
        for r in self.every_layer().filter_map(|l| l.rulers.as_mut()) {
            r.follow(&place, size, (live.w, live.h));
        }
        for l in self.every_layer().filter_map(|l| l.linked.as_mut()) {
            l.place(|p| place.at(p));
        }
        self.every_layer().filter_map(|l| l.decal.as_mut()).for_each(|d| Decal::follow(d, &place));
        // The pixels went along, so they still are what the scribbles make: they are not made again, which on a cropped or
        // smaller picture could come out otherwise.
        for l in self.every_layer().filter(|l| l.flats.is_some()) {
            l.follow_flats(|f| f.moved(&place));
        }
        self.push(Step::Canvas(Box::new(Canvas {
            glyph: label.0,
            text: label.1,
            size,
            pics,
            looks,
            colours: None,
            by_slot: false,
            slots,
            aside: None,
        })));
        self.resync();
    }
    /// The canvas-wide step just made also turned `before` into `after`: one undo takes both back.
    pub fn reshaped_with(&mut self, before: impl Aside, after: impl Aside) {
        if let Some((Step::Canvas(c), _)) = self.history.last_mut() {
            c.aside = Some(aside::pair(before, after));
        }
    }
    /// Makes `colours` the canvas's slots and runs `f`, which recolours a picture in place, on every layer's
    /// pixels, as one undo step. Masks stay as they are.
    pub fn repaint(&mut self, live: &mut PixBuf, label: (&'static str, &'static str), colours: Option<Arc<Slots>>, f: impl Fn(&mut Img)) {
        self.track(true);
        let size = (live.w, live.h);
        let looks = self.every_layer().filter(|l| l.kind().made()).map(|l| Look::of(l)).collect();
        let parked = self.park(live);
        let one = |c: [u8; 4]| {
            let mut px = Img { w: 1, h: 1, d: c.to_vec() };
            f(&mut px);
            [px.d[0], px.d[1], px.d[2], px.d[3]]
        };
        // A shared palette recolours pictures without a step (`follow`): this one has to bring back all of them.
        let all = colours.as_ref().is_some_and(|c| c.from.is_some());
        let mut pics = vec![];
        for l in self.every_layer() {
            let uid = l.uid;
            recolour_made(l, one);
            let Some(b) = l.buf.as_mut() else { continue };
            let mut out = b.crop(b.full());
            f(&mut out);
            if all || out.d != b.px {
                let (w, h, px) = b.swap_picture(out.w, out.h, out.d);
                pics.push(Pic { uid, part: Part::Pixels, w, h, px });
            }
        }
        let was = std::mem::replace(&mut self.colours, colours);
        self.lend_all();
        self.unpark(live, parked);
        self.lend_colours(live);
        let (glyph, text) = label;
        let step = Canvas { glyph, text, size, pics, looks, colours: Some(was), by_slot: false, slots: None, aside: None };
        self.push(Step::Canvas(Box::new(step)));
        self.resync();
    }
    /// Moves every layer of folder `k`, the folder included (pixels and masks), by `dx`, `dy` as one undo step: Move
    /// on a folder (audit D19). Paint pushed off the canvas is cut, as Move does on one layer; text settings move with
    /// their pixels. Fill layers stay: they cover the whole canvas, so a moved one would leave an empty strip. Masks
    /// move too, showing what comes in.
    pub fn shift_folder(&mut self, live: &mut PixBuf, k: usize, dx: i32, dy: i32) {
        if (dx, dy) == (0, 0) || !self.list.get(k).is_some_and(|l| l.folder) {
            return;
        }
        self.track(true);
        let size = (live.w, live.h);
        let uids: Vec<u32> = self.block(k).map(|j| self.list[j].uid).collect();
        let inside = |l: &Layer| uids.contains(&l.uid) && l.fill.is_none();
        let made = |l: &Layer| l.text.is_some() || l.linked.is_some() || l.flats.is_some() || l.decal.is_some();
        let looks = self.list.iter().filter(|l| inside(l) && made(l)).map(|l| Look::of(l)).collect();
        let parked = self.park(live);
        let place = Remap::framed((1.0, 1.0), (dx, dy));
        let mut pics = vec![];
        for l in self.list.iter_mut().filter(|l| inside(l)) {
            let uid = l.uid;
            for (part, b) in parts(l) {
                // A mask's new strip shows (white), like a new mask; pixels come in clear.
                let fill = if part == Part::Pixels { [0; 4] } else { [255; 4] };
                let out = shifted(&b.crop(b.full()), dx, dy, fill);
                let (w, h, px) = b.swap_picture(out.w, out.h, out.d);
                pics.push(Pic { uid, part, w, h, px });
            }
            if let Some(t) = l.text.as_mut() {
                t.reframe([1.0; 2], [dx as f32, dy as f32]);
                // What was off the canvas and comes into view has no pixels yet.
                t.stale = true;
            }
            if let Some(l) = l.linked.as_mut() {
                l.place(|(x, y)| (x + dx as f32, y + dy as f32));
            }
            if let Some(d) = l.decal.as_mut() {
                Decal::follow(d, &place);
            }
            l.follow_flats(|f| f.moved(&place));
        }
        self.unpark(live, parked);
        let slots = self.colours.clone();
        let step = Canvas { glyph: "move", text: "Move folder", size, pics, looks, colours: None, by_slot: false, slots, aside: None };
        self.push(Step::Canvas(Box::new(step)));
        self.resync();
    }
}

/// `img` moved by `dx`, `dy` on a picture of the same size; what moves off it is cut, what comes in is `fill`.
fn shifted(img: &Img, dx: i32, dy: i32, fill: [u8; 4]) -> Img {
    let mut out = Img { w: img.w, h: img.h, d: fill.repeat((img.w * img.h) as usize) };
    let (x0, x1) = (dx.max(0), (img.w + dx).min(img.w));
    if x0 >= x1 {
        return out;
    }
    for y in 0..img.h {
        let from = y - dy;
        if from < 0 || from >= img.h {
            continue;
        }
        let (src, dst) = (((from * img.w + x0 - dx) * 4) as usize, ((y * img.w + x0) * 4) as usize);
        let n = ((x1 - x0) * 4) as usize;
        out.d[dst..dst + n].copy_from_slice(&img.d[src..src + n]);
    }
    out
}
