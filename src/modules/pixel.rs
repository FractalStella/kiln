use crate::{
    tabs::{Level, Tab, TabCtx, fd, notify},
    texgen::animenc,
    theme,
};
use eframe::egui::{self, Color32, Rect, Vec2, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[path = "pixel/retro.rs"]
mod retro;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
struct Meta {
    w: u32,
    h: u32,
    layers: Vec<(String, bool)>,
    ms: Vec<u32>,
    palette: Vec<[u8; 4]>,
    indexed: bool,
    machine: Option<String>,
}
impl Default for Meta {
    fn default() -> Self {
        Meta {
            w: 32,
            h: 32,
            layers: vec![("Layer 1".into(), true)],
            ms: vec![100],
            palette: PALETTES[0].1.iter().map(|c| [c[0], c[1], c[2], 255]).collect(),
            indexed: false,
            machine: None,
        }
    }
}
const PALETTES: [(&str, &[[u8; 3]]); 3] = [
    (
        "PICO-8",
        &[
            [0, 0, 0],
            [29, 43, 83],
            [126, 37, 83],
            [0, 135, 81],
            [171, 82, 54],
            [95, 87, 79],
            [194, 195, 199],
            [255, 241, 232],
            [255, 0, 77],
            [255, 163, 0],
            [255, 236, 39],
            [0, 228, 54],
            [41, 173, 255],
            [131, 118, 156],
            [255, 119, 168],
            [255, 204, 170],
        ],
    ),
    ("Game Boy", &[[15, 56, 15], [48, 98, 48], [139, 172, 15], [155, 188, 15]]),
    (
        "Greys",
        &[[0, 0, 0], [36, 36, 36], [73, 73, 73], [109, 109, 109], [146, 146, 146], [182, 182, 182], [219, 219, 219], [255, 255, 255]],
    ),
];
#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Pencil,
    Eraser,
    Fill,
    Line,
    Rect,
    Pick,
}
const TOOLS: [(Tool, &str, &str); 6] = [
    (Tool::Pencil, "Pencil", "B"),
    (Tool::Eraser, "Eraser", "E"),
    (Tool::Fill, "Fill", "G"),
    (Tool::Line, "Line", "L"),
    (Tool::Rect, "Box", "U"),
    (Tool::Pick, "Picker", "I"),
];

const UNDO_BYTES: usize = 256 << 20;
type Cels = Vec<Vec<Vec<u8>>>;
enum Past {
    Cel(usize, usize, Vec<u8>),
    Frame(usize, Option<(Vec<Vec<u8>>, u32)>),
    Layer(usize, Option<((String, bool), Vec<Vec<u8>>)>),
    Swap(usize, usize),
    Whole(Box<(Meta, Cels)>),
}
impl Past {
    fn bytes(&self) -> usize {
        match self {
            Past::Cel(_, _, px) => px.len(),
            Past::Frame(_, Some((cels, _))) | Past::Layer(_, Some((_, cels))) => cels.iter().map(Vec::len).sum(),
            Past::Whole(whole) => whole.1.iter().flatten().map(Vec::len).sum(),
            _ => 0,
        }
    }
}
pub struct Pixel {
    meta: Meta,
    cels: Vec<Vec<Vec<u8>>>,
    rev: u64,
    frame: usize,
    layer: usize,
    tool: Tool,
    color: [u8; 4],
    zoom: f32,
    pan: Vec2,
    mirror: bool,
    onion: bool,
    play_at: Option<f64>,
    undo: Vec<Past>,
    redo: Vec<Past>,
    recolouring: bool,
    tex: Option<(egui::TextureHandle, (u64, usize, bool))>,
    last: Option<(i32, i32)>,
    shape: Option<((i32, i32), Vec<u8>)>,
    scale: u32,
    fill_box: bool,
    new_size: (u32, u32),
    todo: Vec<&'static str>,
    filled: (u64, Vec<Vec<bool>>),
    checked: (u64, &'static str, Vec<String>),
}
pub fn new() -> Box<dyn Tab> {
    Box::new(Pixel::fresh())
}
fn blank(w: u32, h: u32) -> Vec<u8> {
    vec![0; (w * h * 4) as usize]
}
pub fn upscale(px: &[u8], w: u32, h: u32, s: u32) -> Vec<u8> {
    let mut o = Vec::with_capacity((w * h * s * s * 4) as usize);
    for y in 0..h * s {
        for x in 0..w * s {
            let i = (((y / s) * w + x / s) * 4) as usize;
            o.extend_from_slice(&px[i..i + 4]);
        }
    }
    o
}
impl Pixel {
    fn fresh() -> Pixel {
        let meta = Meta::default();
        Pixel {
            cels: vec![vec![blank(meta.w, meta.h)]],
            meta,
            rev: 0,
            frame: 0,
            layer: 0,
            tool: Tool::Pencil,
            color: [255, 241, 232, 255],
            zoom: 12.0,
            fill_box: false,
            checked: (u64::MAX, "", vec![]),
            pan: Vec2::ZERO,
            mirror: false,
            onion: true,
            play_at: None,
            undo: vec![],
            redo: vec![],
            recolouring: false,
            tex: None,
            last: None,
            shape: None,
            scale: 4,
            new_size: (32, 32),
            todo: vec![],
            filled: (u64::MAX, vec![]),
        }
    }
    fn touch(&mut self) {
        self.rev += 1;
    }
    fn cel(&mut self) -> &mut Vec<u8> {
        &mut self.cels[self.frame][self.layer]
    }
    fn keep(&mut self, past: Past) {
        self.undo.push(past);
        let mut held: usize = self.undo.iter().map(Past::bytes).sum();
        while self.undo.len() > 1 && (self.undo.len() > 80 || held > UNDO_BYTES) {
            held -= self.undo.remove(0).bytes();
        }
        self.redo.clear();
    }
    fn checkpoint(&mut self) {
        let past = Past::Cel(self.frame, self.layer, self.cels[self.frame][self.layer].clone());
        self.keep(past);
    }
    fn keep_whole(&mut self) {
        let past = Past::Whole(Box::new((self.meta.clone(), self.cels.clone())));
        self.keep(past);
    }
    fn put(&mut self, past: Past) -> Option<Past> {
        match past {
            Past::Cel(f, l, px) => {
                if self.cels.get(f).and_then(|frame| frame.get(l)).is_none_or(|cel| cel.len() != px.len()) {
                    return None;
                }
                self.frame = f;
                self.layer = l;
                Some(Past::Cel(f, l, std::mem::replace(&mut self.cels[f][l], px)))
            }
            Past::Frame(at, Some((cels, ms))) => {
                if at > self.cels.len() {
                    return None;
                }
                self.meta.ms.resize(self.cels.len(), 100);
                self.cels.insert(at, cels);
                self.meta.ms.insert(at, ms);
                self.frame = at;
                Some(Past::Frame(at, None))
            }
            Past::Frame(at, None) => {
                if at >= self.cels.len() || self.cels.len() < 2 {
                    return None;
                }
                self.meta.ms.resize(self.cels.len(), 100);
                let cels = self.cels.remove(at);
                let ms = self.meta.ms.remove(at);
                self.frame = at.saturating_sub(1);
                Some(Past::Frame(at, Some((cels, ms))))
            }
            Past::Layer(at, Some((entry, cels))) => {
                if at > self.meta.layers.len() || cels.len() != self.cels.len() {
                    return None;
                }
                self.meta.layers.insert(at, entry);
                for (frame, cel) in self.cels.iter_mut().zip(cels) {
                    frame.insert(at, cel);
                }
                self.layer = at;
                Some(Past::Layer(at, None))
            }
            Past::Layer(at, None) => {
                if at >= self.meta.layers.len() || self.meta.layers.len() < 2 {
                    return None;
                }
                let entry = self.meta.layers.remove(at);
                let cels = self.cels.iter_mut().map(|frame| frame.remove(at)).collect();
                self.layer = at.saturating_sub(1);
                Some(Past::Layer(at, Some((entry, cels))))
            }
            Past::Swap(a, b) => {
                if a.max(b) >= self.meta.layers.len() {
                    return None;
                }
                self.meta.layers.swap(a, b);
                for frame in &mut self.cels {
                    frame.swap(a, b);
                }
                self.layer = a;
                Some(Past::Swap(b, a))
            }
            Past::Whole(whole) => {
                let (meta, cels) = *whole;
                let old = (std::mem::replace(&mut self.meta, meta), std::mem::replace(&mut self.cels, cels));
                self.frame = self.frame.min(self.cels.len() - 1);
                self.layer = self.layer.min(self.meta.layers.len() - 1);
                self.new_size = (self.meta.w, self.meta.h);
                Some(Past::Whole(Box::new(old)))
            }
        }
    }
    fn step(&mut self, back: bool) {
        let Some(past) = (if back { self.undo.pop() } else { self.redo.pop() }) else { return };
        let Some(inverse) = self.put(past) else { return };
        if back {
            self.redo.push(inverse);
        } else {
            self.undo.push(inverse);
        }
        self.recolouring = false;
        self.touch();
    }
    fn machine(&self) -> Option<&'static retro::Machine> {
        let want = self.meta.machine.as_ref()?;
        retro::MACHINES.iter().find(|m| m.name == want)
    }
    fn paint_colour(&self, c: [u8; 4]) -> [u8; 4] {
        if c[3] == 0 {
            return c;
        }
        if self.meta.indexed {
            return retro::nearest(c, &self.meta.palette).map_or(c, |k| self.meta.palette[k]);
        }
        self.machine().map_or(c, |m| retro::on_machine(c, m))
    }
    fn every_cel(&mut self, mut change: impl FnMut(&mut Vec<u8>)) {
        for cel in self.cels.iter_mut().flatten() {
            change(cel);
        }
        self.touch();
    }
    fn set_indexed(&mut self, on: bool) {
        self.meta.indexed = on;
        if !on {
            self.touch();
            return;
        }
        if self.meta.palette.is_empty() {
            self.meta.palette = retro::reduce(&retro::used(self.cels.iter().flatten()), 256);
        }
        if self.meta.palette.is_empty() {
            self.meta.palette.push([0, 0, 0, 255]);
        }
        let palette = self.meta.palette.clone();
        self.every_cel(|cel| retro::snap_cel(cel, &palette));
        self.color = self.paint_colour(self.color);
    }
    fn recolour(&mut self, index: usize, to: [u8; 4]) {
        let Some(from) = self.meta.palette.get(index).copied() else { return };
        if from == to || to[3] == 0 || self.meta.palette.contains(&to) {
            return;
        }
        if !self.recolouring {
            self.keep_whole();
            self.recolouring = true;
        }
        self.meta.palette[index] = to;
        if self.color == from {
            self.color = to;
        }
        self.every_cel(|cel| retro::swap_colour(cel, from, to));
    }
    fn fit_machine(&mut self) {
        let Some(m) = self.machine() else { return };
        let mut shown: Vec<([u8; 4], usize)> = vec![];
        for (c, n) in retro::used(self.cels.iter().flatten()) {
            let to = retro::on_machine(c, m);
            match shown.iter_mut().find(|x| x.0 == to) {
                Some(x) => x.1 += n,
                None => shown.push((to, n)),
            }
        }
        shown.sort_by(|a, b| b.1.cmp(&a.1));
        let palette = retro::reduce(&shown, m.colours);
        if palette.is_empty() {
            return;
        }
        self.keep_whole();
        self.every_cel(|cel| retro::snap_cel(cel, &palette));
        self.meta.palette = palette;
        self.color = self.paint_colour(self.color);
    }
    fn plot(&mut self, x: i32, y: i32, c: [u8; 4]) {
        let (w, h, m) = (self.meta.w as i32, self.meta.h as i32, self.mirror);
        let cel = self.cel();
        for x in if m { vec![x, w - 1 - x] } else { vec![x] } {
            if x >= 0 && y >= 0 && x < w && y < h {
                let i = ((y * w + x) * 4) as usize;
                cel[i..i + 4].copy_from_slice(&c);
            }
        }
    }
    fn line(&mut self, a: (i32, i32), b: (i32, i32), c: [u8; 4]) {
        let (dx, dy) = ((b.0 - a.0).abs(), -(b.1 - a.1).abs());
        let (sx, sy) = (if a.0 < b.0 { 1 } else { -1 }, if a.1 < b.1 { 1 } else { -1 });
        let (mut x, mut y, mut e) = (a.0, a.1, dx + dy);
        loop {
            self.plot(x, y, c);
            if (x, y) == b {
                break;
            }
            let e2 = 2 * e;
            if e2 >= dy {
                e += dy;
                x += sx;
            }
            if e2 <= dx {
                e += dx;
                y += sy;
            }
        }
    }
    fn fill(&mut self, x: i32, y: i32, c: [u8; 4]) {
        let (w, h) = (self.meta.w as i32, self.meta.h as i32);
        if x < 0 || y < 0 || x >= w || y >= h {
            return;
        }
        let cel = self.cel();
        let at = |x: i32, y: i32| ((y * w + x) * 4) as usize;
        let old: [u8; 4] = cel[at(x, y)..at(x, y) + 4].try_into().unwrap_or([0; 4]);
        if old == c {
            return;
        }
        let mut stack = vec![(x, y)];
        while let Some((x, y)) = stack.pop() {
            if x < 0 || y < 0 || x >= w || y >= h || cel[at(x, y)..at(x, y) + 4] != old {
                continue;
            }
            cel[at(x, y)..at(x, y) + 4].copy_from_slice(&c);
            stack.extend([(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]);
        }
    }
    fn compose(&self, f: usize) -> Vec<u8> {
        let mut o = blank(self.meta.w, self.meta.h);
        for (l, cel) in self.cels[f].iter().enumerate() {
            if !self.meta.layers.get(l).is_some_and(|x| x.1) {
                continue;
            }
            for (d, s) in o.chunks_exact_mut(4).zip(cel.chunks_exact(4)) {
                let a = s[3] as u32;
                if a == 255 {
                    d.copy_from_slice(s);
                } else if a > 0 {
                    let da = d[3] as u32;
                    let oa = a + da * (255 - a) / 255;
                    for k in 0..3 {
                        d[k] = ((s[k] as u32 * a + d[k] as u32 * da * (255 - a) / 255) / oa.max(1)) as u8;
                    }
                    d[3] = oa as u8;
                }
            }
        }
        o
    }
    fn resize_doc(&mut self, w: u32, h: u32, frames: Cels) {
        self.keep_whole();
        self.meta.w = w;
        self.meta.h = h;
        self.meta.layers.truncate(frames[0].len().max(1));
        while self.meta.layers.len() < frames[0].len() {
            self.meta.layers.push((format!("Layer {}", self.meta.layers.len() + 1), true));
        }
        self.meta.ms.resize(frames.len(), 100);
        self.cels = frames;
        self.frame = 0;
        self.layer = 0;
        self.new_size = (w, h);
        self.touch();
    }
    fn sheet(&self) -> (u32, u32, Vec<u8>, String) {
        let (w, h, n, s) = (self.meta.w, self.meta.h, self.cels.len() as u32, self.scale.max(1));
        let mut o = vec![0u8; (w * n * h * 4) as usize];
        for f in 0..n {
            let px = self.compose(f as usize);
            for y in 0..h {
                let (a, b) = (((y * w * n + f * w) * 4) as usize, ((y * w) * 4) as usize);
                o[a..a + (w * 4) as usize].copy_from_slice(&px[b..b + (w * 4) as usize]);
            }
        }
        let frames: Vec<serde_json::Value> = (0..n).map(|f| serde_json::json!({ "x": f * w * s, "y": 0, "w": w * s, "h": h * s, "ms": self.meta.ms.get(f as usize).copied().unwrap_or(100) })).collect();
        (
            w * n * s,
            h * s,
            upscale(&o, w * n, h, s),
            serde_json::to_string_pretty(&serde_json::json!({ "frames": frames })).unwrap_or_default(),
        )
    }
    fn run(&mut self, what: &str) {
        let (w, h) = (self.meta.w, self.meta.h);
        match what {
            "undo" => self.step(true),
            "redo" => self.step(false),
            "frame" => {
                self.keep(Past::Frame(self.frame + 1, None));
                let c = self.cels[self.frame].clone();
                self.cels.insert(self.frame + 1, c);
                let ms = self.meta.ms.get(self.frame).copied().unwrap_or(100);
                self.meta.ms.insert((self.frame + 1).min(self.meta.ms.len()), ms);
                self.frame += 1;
                self.touch();
            }
            "blank" => {
                self.keep(Past::Frame(self.frame + 1, None));
                let n = self.meta.layers.len();
                self.cels.insert(self.frame + 1, vec![blank(w, h); n]);
                self.meta.ms.insert((self.frame + 1).min(self.meta.ms.len()), 100);
                self.frame += 1;
                self.touch();
            }
            "delframe" if self.cels.len() > 1 => {
                self.meta.ms.resize(self.cels.len(), 100);
                let held = (self.cels.remove(self.frame), self.meta.ms.remove(self.frame));
                self.keep(Past::Frame(self.frame, Some(held)));
                self.frame = self.frame.min(self.cels.len() - 1);
                self.touch();
            }
            "layer" => {
                self.keep(Past::Layer(self.meta.layers.len(), None));
                self.meta.layers.push((format!("Layer {}", self.meta.layers.len() + 1), true));
                for f in &mut self.cels {
                    f.push(blank(w, h));
                }
                self.layer = self.meta.layers.len() - 1;
                self.touch();
            }
            "dellayer" if self.meta.layers.len() > 1 => {
                let entry = self.meta.layers.remove(self.layer);
                let held = self.cels.iter_mut().map(|f| f.remove(self.layer)).collect();
                self.keep(Past::Layer(self.layer, Some((entry, held))));
                self.layer = self.layer.min(self.meta.layers.len() - 1);
                self.touch();
            }
            "raise" if self.layer + 1 < self.meta.layers.len() => {
                self.keep(Past::Swap(self.layer, self.layer + 1));
                self.meta.layers.swap(self.layer, self.layer + 1);
                for f in &mut self.cels {
                    f.swap(self.layer, self.layer + 1);
                }
                self.layer += 1;
                self.touch();
            }
            "lower" if self.layer > 0 => {
                self.keep(Past::Swap(self.layer, self.layer - 1));
                self.meta.layers.swap(self.layer, self.layer - 1);
                for f in &mut self.cels {
                    f.swap(self.layer, self.layer - 1);
                }
                self.layer -= 1;
                self.touch();
            }
            "new" => {
                let (w, h) = (self.new_size.0.clamp(1, 1024), self.new_size.1.clamp(1, 1024));
                self.resize_doc(w, h, vec![vec![blank(w, h)]]);
                self.meta.layers = vec![("Layer 1".into(), true)];
            }
            "psd" => {
                let s = self.scale.max(1);
                let items: Vec<crate::psd::Node> = self
                    .meta
                    .layers
                    .iter()
                    .enumerate()
                    .rev()
                    .map(|(i, (n, vis))| crate::psd::Node::Layer {
                        name: n.clone(),
                        x: 0,
                        y: 0,
                        w: w * s,
                        h: h * s,
                        rgba: upscale(&self.cels[self.frame][i], w, h, s),
                        opacity: 1.0,
                        hidden: !vis,
                        blend: crate::model::Blend::Normal,
                    })
                    .collect();
                let b = crate::psd::write(w * s, h * s, &items, Some(&upscale(&self.compose(self.frame), w, h, s)));
                fd::save_bytes(
                    || {
                        crate::tabs::fd::Dialog::new()
                            .set_title("Export this frame with layers")
                            .add_filter("PSD", &["psd"])
                            .set_file_name("sprite.psd")
                    },
                    b,
                );
            }
            "png" => {
                let s = self.scale.max(1);
                match crate::project::png(w * s, h * s, &upscale(&self.compose(self.frame), w, h, s), image::ExtendedColorType::Rgba8) {
                    Ok(b) => fd::save_bytes(
                        || {
                            crate::tabs::fd::Dialog::new()
                                .set_title("Export this frame")
                                .add_filter("PNG", &["png"])
                                .set_file_name("sprite.png")
                        },
                        b,
                    ),
                    Err(e) => notify(Level::Error, e.to_string()),
                }
            }
            "sheet" => {
                let (sw, sh, px, json) = self.sheet();
                fd::save_into(
                    || crate::tabs::fd::Dialog::new().set_title("Folder for the sprite sheet (sheet.png + sheet.json)"),
                    move |dir| {
                        let b = crate::project::png(sw, sh, &px, image::ExtendedColorType::Rgba8).map_err(|e| e.to_string())?;
                        std::fs::write(dir.join("sheet.png"), b).map_err(|e| e.to_string())?;
                        std::fs::write(dir.join("sheet.json"), json).map_err(|e| e.to_string())?;
                        Ok(format!("Saved sheet.png and sheet.json to {}", dir.display()))
                    },
                );
            }
            "gif" => {
                let s = self.scale.max(1);
                let clip = animenc::Clip {
                    w: w * s,
                    h: h * s,
                    frames: (0..self.cels.len()).map(|f| upscale(&self.compose(f), w, h, s)).collect(),
                    delays_ms: (0..self.cels.len()).map(|f| self.meta.ms.get(f).copied().unwrap_or(100) as f32).collect(),
                };
                match animenc::gif_opts(&clip, false) {
                    Ok(b) => fd::save_bytes(
                        || {
                            crate::tabs::fd::Dialog::new()
                                .set_title("Export the animation")
                                .add_filter("GIF", &["gif"])
                                .set_file_name("sprite.gif")
                        },
                        b,
                    ),
                    Err(e) => notify(Level::Error, e.to_string()),
                }
            }
            "import" => fd::pick("pixel_png", || {
                crate::tabs::fd::Dialog::new().set_title("Open a picture as a new sprite").add_filter("Images", &crate::imgfmt::EXTS)
            }),
            _ => {}
        }
    }
    fn open_image(&mut self, p: &std::path::Path) -> bool {
        match std::fs::read(p).ok().and_then(|b| crate::project::decode_rgba(&b)) {
            Some((w, h, px)) if w <= 1024 && h <= 1024 => {
                self.resize_doc(w, h, vec![vec![px]]);
                self.meta.layers = vec![("Layer 1".into(), true)];
                self.zoom = (480.0 / w.max(h) as f32).clamp(1.0, 32.0).floor();
                true
            }
            Some(_) => {
                notify(Level::Warn, "That picture is larger than 1024 px; Pixel is for small sprites");
                true
            }
            None => false,
        }
    }
    fn timeline(&mut self, ui: &mut egui::Ui) {
        self.meta.ms.resize(self.cels.len(), 100);
        if self.filled.0 != self.rev || self.filled.1.len() != self.cels.len() {
            self.filled = (self.rev, self.cels.iter().map(|f| f.iter().map(|c| c.chunks_exact(4).any(|p| p[3] > 0)).collect()).collect());
        }
        const NAME_W: f32 = 170.0;
        const CELL_W: f32 = 26.0;
        const ROW_H: f32 = 24.0;
        let n = self.cels.len();
        let mut below = false;
        let layer_buttons = |this: &mut Self, ui: &mut egui::Ui, from_right: bool| {
            let nl = this.meta.layers.len();
            let mut list = [
                ("Delete layer", "dellayer", "Remove the selected layer", nl > 1, "The only layer has to stay"),
                ("Down", "lower", "Move the layer down", this.layer > 0, "Already at the bottom"),
                ("Up", "raise", "Move the layer up", this.layer + 1 < nl, "Already at the top"),
                ("+ Layer", "layer", "New layer on top", true, ""),
            ];
            if !from_right {
                list.reverse();
            }
            for (l, id, tip, on, why) in list {
                if ui.add_enabled(on, egui::Button::new(l)).on_disabled_hover_text(why).on_hover_text(tip).clicked() {
                    this.todo.push(id);
                }
            }
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let playing = self.play_at.is_some();
            if theme::tool_button(ui, if playing { "stop" } else { "play" }, playing, if playing { "Stop" } else { "Play" }, "Space", "")
                .clicked()
            {
                self.play_at = if playing { None } else { Some(ui.input(|i| i.time)) };
            }
            ui.label(egui::RichText::new(format!("Frame {} of {n}", self.frame + 1)).color(theme::BONE2));
            let before = self.meta.ms[self.frame];
            ui.add(theme::drag_value(&mut self.meta.ms[self.frame]).range(10..=5000).suffix(" ms"))
                .on_hover_text("How long this frame shows");
            if self.meta.ms[self.frame] != before {
                self.rev += 1;
            }
            ui.separator();
            for (l, id, tip) in [
                ("+ Frame", "frame", "New frame, a copy of this one"),
                ("+ Empty", "blank", "New empty frame"),
                ("Delete frame", "delframe", "Remove this frame"),
            ] {
                if ui
                    .add_enabled(id != "delframe" || n > 1, egui::Button::new(l))
                    .on_disabled_hover_text("The only frame has to stay")
                    .on_hover_text(tip)
                    .clicked()
                {
                    self.todo.push(id);
                }
            }
            let font = egui::TextStyle::Button.resolve(ui.style());
            let need: f32 = ["Delete layer", "Down", "Up", "+ Layer"]
                .iter()
                .map(|l| {
                    ui.painter().layout_no_wrap(l.to_string(), font.clone(), Color32::WHITE).size().x
                        + ui.spacing().button_padding.x * 2.0
                        + 4.0
                })
                .sum();
            if ui.available_width() < need + 8.0 {
                below = true;
            } else {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| layer_buttons(self, ui, true));
            }
        });
        if below {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                layer_buttons(self, ui, false);
            });
        }
        ui.add_space(2.0);
        egui::ScrollArea::both()
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
                ui.horizontal(|ui| {
                    ui.add_space(NAME_W);
                    for f in 0..n {
                        let (r, resp) = ui.allocate_exact_size(vec2(CELL_W, 16.0), egui::Sense::click());
                        let on = f == self.frame;
                        if on {
                            ui.painter().rect_filled(r, 3.0, theme::a_ember(40));
                        }
                        ui.painter().text(
                            r.center(),
                            egui::Align2::CENTER_CENTER,
                            (f + 1).to_string(),
                            egui::FontId::proportional(11.0),
                            if on { theme::EMBER_HI } else { theme::BONE3 },
                        );
                        if resp.clicked() {
                            self.frame = f;
                        }
                    }
                });
                if self.meta.layers.len() > 1
                    && ui.rect_contains_pointer(egui::Rect::from_min_size(
                        ui.cursor().min,
                        vec2(NAME_W, ROW_H * self.meta.layers.len() as f32),
                    ))
                    && !ui.ctx().text_edit_focused()
                    && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Delete))
                {
                    self.todo.push("dellayer");
                }
                let mut changed = false;
                for l in (0..self.meta.layers.len()).rev() {
                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(vec2(NAME_W - 2.0, ROW_H), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.set_min_width(NAME_W - 2.0);
                            if theme::eye_toggle(ui, self.meta.layers[l].1).on_hover_text("Show or hide this layer").clicked() {
                                self.meta.layers[l].1 ^= true;
                                changed = true;
                            }
                            if l == self.layer {
                                changed |= ui
                                    .add(
                                        egui::TextEdit::singleline(&mut self.meta.layers[l].0)
                                            .id(egui::Id::new("pixel_layer_name"))
                                            .desired_width(NAME_W - 44.0),
                                    )
                                    .changed();
                            } else if ui
                                .selectable_label(false, self.meta.layers[l].0.as_str())
                                .on_hover_text("Click to draw on this layer")
                                .clicked()
                            {
                                self.layer = l;
                            }
                        });
                        for f in 0..n {
                            let (r, resp) = ui.allocate_exact_size(vec2(CELL_W, ROW_H), egui::Sense::click());
                            let p = ui.painter();
                            let cur = f == self.frame && l == self.layer;
                            p.rect_filled(
                                r,
                                3.0,
                                if f == self.frame {
                                    theme::INK3
                                } else if resp.hovered() {
                                    theme::INK2
                                } else {
                                    theme::INK1
                                },
                            );
                            if cur {
                                p.rect_stroke(r, 3.0, egui::Stroke::new(1.5, theme::EMBER_HI), egui::StrokeKind::Inside);
                            }
                            if self.filled.1.get(f).and_then(|x| x.get(l)).copied().unwrap_or(false) {
                                p.circle_filled(r.center(), 4.0, theme::BONE2);
                            } else {
                                p.circle_stroke(r.center(), 3.5, egui::Stroke::new(1.0, theme::BONE3.gamma_multiply(0.6)));
                            }
                            if resp.clicked() {
                                self.frame = f;
                                self.layer = l;
                            }
                        }
                    });
                }
                if changed {
                    self.touch();
                }
            });
    }
}
fn tool_icon(p: &egui::Painter, t: Tool, c: egui::Pos2, col: Color32) {
    let s = egui::Stroke::new(1.6, col);
    match t {
        Tool::Pencil => theme::glyph(p, "pen", c, col),
        Tool::Eraser => theme::glyph(p, "eraser", c, col),
        Tool::Fill => theme::glyph(p, "bucket", c, col),
        Tool::Line => {
            p.line_segment([c + vec2(-6.0, 6.0), c + vec2(6.0, -6.0)], s);
            p.circle_filled(c + vec2(-6.0, 6.0), 1.8, col);
            p.circle_filled(c + vec2(6.0, -6.0), 1.8, col);
        }
        Tool::Rect => {
            p.rect_stroke(Rect::from_center_size(c, vec2(13.0, 10.0)), 1.0, s, egui::StrokeKind::Middle);
        }
        Tool::Pick => {
            p.line_segment([c + vec2(-6.0, 6.0), c + vec2(1.5, -1.5)], egui::Stroke::new(2.0, col));
            p.circle_filled(c + vec2(3.5, -3.5), 3.2, col);
        }
    }
}
fn tool_btn(ui: &mut egui::Ui, t: Tool, selected: bool, title: &str, key: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 28.0), egui::Sense::click());
    let p = ui.painter();
    let hot = resp.hovered();
    if selected {
        p.rect_filled(rect, 6.0, theme::a_ember(30));
        p.rect_stroke(rect, 6.0, egui::Stroke::new(1.0, theme::a_ember(110)), egui::StrokeKind::Inside);
    } else if hot {
        p.rect_filled(rect, 6.0, theme::INK3);
    }
    tool_icon(
        p,
        t,
        rect.center() - vec2(0.0, 0.5),
        if selected {
            theme::EMBER_HI
        } else if hot {
            Color32::WHITE
        } else {
            theme::BONE2
        },
    );
    resp.on_hover_ui(|ui| {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(title).font(egui::FontId::new(13.0, theme::semibold())).color(theme::BONE));
            ui.label(egui::RichText::new(key).monospace().color(theme::BONE3));
        });
        ui.label(egui::RichText::new("The right mouse button erases with any tool").small().color(theme::BONE2));
    })
}
impl Tab for Pixel {
    fn undo_step(&mut self, redo: bool) -> bool {
        self.step(!redo);
        true
    }
    fn forge_files(&mut self, stem: &str, _cx: &mut TabCtx) -> Vec<crate::auto_export::ForgeFile> {
        if self.cels.iter().all(|f| f.iter().all(|cel| cel.chunks_exact(4).all(|p| p[3] == 0))) {
            return vec![];
        }
        let (w, h, px, frames) = self.sheet();
        let Ok(png) = crate::project::png(w, h, &px, image::ExtendedColorType::Rgba8) else { return vec![] };
        let mut out = vec![crate::auto_export::ForgeFile::new("sprites", format!("{stem}.png"), png)];
        if self.cels.len() > 1 {
            out.push(crate::auto_export::ForgeFile::new("sprites", format!("{stem}.frames.json"), frames.into_bytes()));
        }
        out
    }
    fn assets(&self) -> Vec<crate::tabs::library::Provided> {
        if self.meta == Meta::default() && self.cels.iter().flatten().all(|c| c.iter().all(|v| *v == 0)) {
            return vec![];
        }
        let (w, h, n) = (self.meta.w, self.meta.h, self.cels.len());
        let ms = self.meta.ms.first().copied().unwrap_or(100);
        let frames: Vec<Vec<u8>> = (0..n).map(|f| self.compose(f)).collect();
        let name = format!("Sprite {w}x{h}");
        let detail = if n > 1 { format!("{n} frames") } else { "1 frame".to_string() };
        let files = std::sync::Arc::new(move || {
            let mut out: Vec<(String, Vec<u8>)> = vec![];
            for (i, f) in frames.iter().enumerate() {
                if let Ok(b) = crate::project::png(w, h, f, image::ExtendedColorType::Rgba8) {
                    out.push((format!("pixel_{i}.png"), b));
                }
            }
            if frames.len() > 1 {
                let fps = 1000.0 / ms.max(1) as f32;
                let mut tres = format!(
                    "[gd_resource type=\"SpriteFrames\" load_steps={} format=3]\n\n[ext_resource type=\"Texture2D\" path=\"{{{{RES}}}}pixel_sheet.png\" id=\"1\"]\n",
                    frames.len() + 2
                );
                for i in 0..frames.len() {
                    tres += &format!(
                        "\n[sub_resource type=\"AtlasTexture\" id=\"f{i}\"]\natlas = ExtResource(\"1\")\nregion = Rect2({}, 0, {w}, {h})\n",
                        i as u32 * w
                    );
                }
                tres += &format!(
                    "\n[resource]\nanimations = [{{\n\"frames\": [{}],\n\"loop\": true,\n\"name\": &\"default\",\n\"speed\": {fps:.3}\n}}]\n",
                    (0..frames.len())
                        .map(|i| format!("{{\n\"duration\": 1.0,\n\"texture\": SubResource(\"f{i}\")\n}}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                );
                out.push(("pixel.tres".to_string(), tres.into_bytes()));
                let mut sheet = vec![0u8; (w * h * 4) as usize * frames.len()];
                let sw = w as usize * frames.len();
                for (i, f) in frames.iter().enumerate() {
                    for y in 0..h as usize {
                        let (d, s) = ((y * sw + i * w as usize) * 4, y * w as usize * 4);
                        sheet[d..d + w as usize * 4].copy_from_slice(&f[s..s + w as usize * 4]);
                    }
                }
                if let Ok(b) = crate::project::png(sw as u32, h, &sheet, image::ExtendedColorType::Rgba8) {
                    out.push(("pixel_sheet.png".to_string(), b));
                }
            }
            out
        });
        vec![crate::tabs::library::Provided { source: "pixel".into(), kind: crate::tabs::library::AssetKind::Tex, name, detail, files }]
    }
    fn id(&self) -> &'static str {
        "pixel"
    }
    fn title(&self) -> &'static str {
        "PIXEL"
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        if let Some(p) = fd::take("pixel_png") {
            self.open_image(&p);
        }
        let ctx = ui.ctx().clone();
        self.frame = self.frame.min(self.cels.len() - 1);
        self.layer = self.layer.min(self.meta.layers.len() - 1);
        if !ctx.input(|i| i.pointer.any_down() || i.pointer.any_released()) {
            self.recolouring = false;
        }
        if !ctx.text_edit_focused() {
            ctx.input_mut(|i| {
                use egui::{Key, Modifiers};
                if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || i.consume_key(Modifiers::COMMAND, Key::Y) {
                    self.todo.push("redo");
                } else if i.consume_key(Modifiers::COMMAND, Key::Z) {
                    self.todo.push("undo");
                }
                if i.consume_key(Modifiers::NONE, Key::F2) {
                    self.todo.push("rename_layer");
                }
                for (t, _, k) in TOOLS {
                    if Key::from_name(k).is_some_and(|k| i.modifiers.is_none() && i.key_pressed(k)) {
                        self.tool = t;
                    }
                }
                if i.key_pressed(Key::ArrowRight) {
                    self.frame = (self.frame + 1) % self.cels.len();
                }
                if i.key_pressed(Key::ArrowLeft) {
                    self.frame = (self.frame + self.cels.len() - 1) % self.cels.len();
                }
                if i.key_pressed(Key::Space) {
                    self.play_at = if self.play_at.is_some() { None } else { Some(i.time) };
                }
            });
        }
        if let Some(t) = self.play_at {
            let now = ctx.input(|i| i.time);
            let ms = self.meta.ms.get(self.frame).copied().unwrap_or(100).max(10) as f64 / 1000.0;
            if now - t >= ms {
                self.frame = (self.frame + 1) % self.cels.len();
                self.play_at = Some(now);
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(15));
        }
        egui::Panel::top("pixel_top").frame(theme::bar_card()).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(
                    egui::RichText::new(format!("{} × {}", self.meta.w, self.meta.h))
                        .font(egui::FontId::new(16.0, theme::semibold()))
                        .color(theme::BONE),
                )
                .on_hover_text("Sprite size in pixels. ⋯ > New sprite changes it");
                ui.label(egui::RichText::new(format!("{:.0}x", self.zoom)).color(theme::BONE3))
                    .on_hover_text("Zoom. Scroll on the canvas to change it");
                ui.separator();
                ui.separator();
                crate::forge_ui::toggle(ui, &mut self.mirror, "Mirror", "Draw the same on the other half");
                crate::forge_ui::toggle(
                    ui,
                    &mut self.fill_box,
                    "Filled box",
                    "The Box tool paints a solid rectangle instead of an outline",
                );
                crate::forge_ui::toggle(ui, &mut self.onion, "Onion skin", "Show the previous frame faintly");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let r = theme::primary_button(ui, "export", "Export", "Save the sprite as a PNG, a sprite sheet or an animated GIF");
                    let mut want: Option<&'static str> = None;
                    let (w, h, n) = (self.meta.w, self.meta.h, self.cels.len());
                    crate::theme::export_window(&r, |ui| {
                        ui.set_min_width(260.0);
                        theme::section(ui, "Size");
                        theme::segmented(ui, &mut self.scale, &[(1, "1x", "Actual pixels"), (2, "2x", ""), (4, "4x", ""), (8, "8x", "")]);
                        let s = self.scale.max(1);
                        ui.label(
                            egui::RichText::new(format!("Each frame {} × {}, pixels stay crisp", w * s, h * s)).small().color(theme::BONE3),
                        );
                        theme::section(ui, "Save as");
                        let big = |ui: &mut egui::Ui, t: &str| ui.add_sized([ui.available_width(), 28.0], egui::Button::new(t));
                        if big(ui, "This frame (PNG)…").clicked() {
                            want = Some("png");
                            ui.close();
                        }
                        if big(ui, "This frame with layers (PSD)…").clicked() {
                            want = Some("psd");
                            ui.close();
                        }
                        if big(ui, &format!("Sprite sheet, {n} {} (PNG + JSON)…", if n == 1 { "frame" } else { "frames" }))
                            .on_hover_text("All frames side by side, with a JSON of where each one is and how long it shows")
                            .clicked()
                        {
                            want = Some("sheet");
                            ui.close();
                        }
                        if big(ui, "Animation (GIF)…").clicked() {
                            want = Some("gif");
                            ui.close();
                        }
                    });
                    let mut size = self.new_size;
                    theme::more_menu(ui, "More", |ui| {
                        if crate::theme::btn(ui, "Open a picture…").on_hover_text("Starts a new sprite from a picture").clicked() {
                            want = Some("import");
                            ui.close();
                        }
                        ui.separator();
                        ui.label(egui::RichText::new("New sprite (starts over)").small().color(theme::BONE3));
                        ui.horizontal(|ui| {
                            ui.add(theme::drag_value(&mut size.0).range(1..=1024));
                            ui.label("×");
                            ui.add(theme::drag_value(&mut size.1).range(1..=1024));
                            if crate::theme::btn(ui, "New sprite").clicked() {
                                want = Some("new");
                                ui.close();
                            }
                        });
                    });
                    self.new_size = size;
                    if let Some(w) = want {
                        self.todo.push(w);
                    }
                });
            })
        });
        egui::Panel::left("pixel_tools")
            .exact_size(46.0)
            .resizable(false)
            .frame(theme::card().inner_margin(egui::Margin::symmetric(4, 8)))
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    for (t, name, key) in TOOLS {
                        if tool_btn(ui, t, self.tool == t, name, key).clicked() {
                            self.tool = t;
                        }
                    }
                })
            });
        egui::Panel::left("pixel_pal").default_size(176.0).size_range(150.0..=280.0).frame(theme::card()).show(ui, |ui| theme::fixed_panel(ui, |ui| {
            theme::section(ui, "Colour");
            ui.horizontal(|ui| { let c = self.color;
                ui.spacing_mut().interact_size = vec2(46.0, 30.0); ui.color_edit_button_srgba_unmultiplied(&mut self.color).on_hover_text("Drawing colour. Click to change it");
                ui.label(egui::RichText::new(format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])).monospace().color(theme::BONE3));
            });
            theme::section(ui, "Palette");
            let mut drop = None; ui.horizontal_wrapped(|ui| { ui.spacing_mut().item_spacing = vec2(3.0, 3.0); for (k, c) in self.meta.palette.iter().enumerate() { let (r, resp) = ui.allocate_exact_size(vec2(20.0, 20.0), egui::Sense::click()); ui.painter().rect_filled(r, 3.0, Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])); if *c == self.color { ui.painter().rect_stroke(r, 3.0, egui::Stroke::new(2.0, theme::EMBER_HI), egui::StrokeKind::Outside); } if resp.clicked() { self.color = *c; } if resp.secondary_clicked() { drop = Some(k); } }
                if crate::theme::icon_btn(ui, "plus", "").on_hover_text("Add the drawing colour. Right-click a colour to remove it").clicked() && !self.meta.palette.contains(&self.color) { self.meta.palette.push(self.color); self.rev += 1; } });
            if let Some(k) = drop { if self.meta.indexed { self.keep_whole(); } self.meta.palette.remove(k); self.touch(); if self.meta.indexed { self.set_indexed(true); } }
            ui.add_space(4.0);
            let mut indexed = self.meta.indexed;
            if ui.checkbox(&mut indexed, "Indexed colour").on_hover_text("Pixels can only be palette colours. Changing a palette colour recolours every pixel that uses it. Turning it on moves each pixel to the closest palette colour").changed() { if indexed { self.keep_whole(); } self.set_indexed(indexed); }
            if self.meta.indexed && let Some(k) = self.meta.palette.iter().position(|c| *c == self.color) {
                let mut to = self.meta.palette[k];
                ui.horizontal(|ui| { let picker = ui.color_edit_button_srgba_unmultiplied(&mut to); ui.label(egui::RichText::new(format!("Change colour {} everywhere", k + 1)).small().color(theme::BONE2)); picker.on_hover_text("Every pixel using this palette entry changes with it"); });
                if to != self.meta.palette[k] { self.recolour(k, to); }
            }
            ui.add_space(4.0);
            egui::ComboBox::from_id_salt("pixel_pal").width(ui.available_width() - 8.0).selected_text("Load a palette…").show_ui(ui, |ui| { for (n, cols) in PALETTES { if ui.selectable_label(false, n).clicked() { if self.meta.indexed { self.keep_whole(); } self.meta.palette = cols.iter().map(|c| [c[0], c[1], c[2], 255]).collect(); self.touch(); if self.meta.indexed { self.set_indexed(true); } } } });
            theme::section(ui, "Old hardware");
            let picked = self.meta.machine.clone().unwrap_or_else(|| "No limits".into());
            egui::ComboBox::from_id_salt("pixel_machine").width(ui.available_width() - 8.0).selected_text(picked).show_ui(ui, |ui| {
                if ui.selectable_label(self.meta.machine.is_none(), "No limits").clicked() { self.meta.machine = None; self.touch(); }
                for m in &retro::MACHINES { if ui.selectable_label(self.meta.machine.as_deref() == Some(m.name), m.name).on_hover_text(m.note).clicked() { self.meta.machine = Some(m.name.to_string()); self.touch(); } }
            });
            if let Some(m) = self.machine() {
                ui.label(egui::RichText::new(m.note).small().color(theme::BONE3));
                if self.checked.0 != self.rev || self.checked.1 != m.name { self.checked = (self.rev, m.name, retro::problems(m, (self.meta.w, self.meta.h), &retro::used(self.cels.iter().flatten()))); }
                if self.checked.2.is_empty() { ui.label(egui::RichText::new("✔ Fits this machine").color(theme::MOSS)); }
                for problem in &self.checked.2 { ui.label(egui::RichText::new(format!("• {problem}")).small().color(theme::EMBER_HI)); }
                if !self.checked.2.is_empty() && crate::theme::btn(ui, "Fit the colours").on_hover_text("Moves every pixel to a colour the machine can show and merges colours down to its palette size. Undo puts the old colours back").clicked() { self.fit_machine(); }
                if crate::theme::btn_any(ui, format!("Screen size {} × {}", m.screen.0, m.screen.1)).on_hover_text("Starts a new empty sprite the size of the screen").clicked() { self.new_size = m.screen; self.todo.push("new"); }
            }
        }));
        let rows = self.meta.layers.len() as f32;
        egui::Panel::bottom("pixel_frames")
            .default_size((rows * 26.0 + 92.0).clamp(118.0, 300.0))
            .size_range(80.0..=420.0)
            .resizable(true)
            .frame(theme::card().inner_margin(egui::Margin::symmetric(8, 6)))
            .show(ui, |ui| self.timeline(ui));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::INK0)).show(ui, |ui| {
            let (rect, resp) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
            crate::wallpaper::exclude(rect);
            let p = ui.painter_at(rect);
            let (w, h) = (self.meta.w as f32, self.meta.h as f32);
            if resp.hovered() {
                let s = ui.input(|i| i.smooth_scroll_delta.y);
                if s != 0.0 {
                    self.zoom = (self.zoom * (1.0 + s * 0.004)).clamp(1.0, 64.0);
                }
            }
            if ui.input(|i| i.pointer.middle_down()) && resp.hovered() {
                self.pan += ui.input(|i| i.pointer.delta());
            }
            let z = self.zoom;
            let area = Rect::from_center_size(rect.center() + self.pan, vec2(w, h) * z);
            let cs = (z * 4.0).max(8.0);
            let mut y = area.top();
            let mut row = 0;
            while y < area.bottom() {
                let mut x = area.left();
                let mut col = row;
                while x < area.right() {
                    p.rect_filled(
                        Rect::from_min_max(pos2(x, y), pos2((x + cs).min(area.right()), (y + cs).min(area.bottom()))),
                        0.0,
                        if col % 2 == 0 { Color32::from_gray(52) } else { Color32::from_gray(66) },
                    );
                    x += cs;
                    col += 1;
                }
                y += cs;
                row += 1;
            }
            let key = (self.rev, self.frame, self.onion);
            if self.tex.as_ref().is_none_or(|t| t.1 != key) {
                let mut px = self.compose(self.frame);
                if self.onion && self.play_at.is_none() && self.cels.len() > 1 {
                    let prev = self.compose((self.frame + self.cels.len() - 1) % self.cels.len());
                    for (d, s) in px.chunks_exact_mut(4).zip(prev.chunks_exact(4)) {
                        if d[3] == 0 && s[3] > 0 {
                            d.copy_from_slice(&[s[0], s[1] / 2, (s[2] as u16 + 255) as u8 / 2 + 60, 70]);
                        }
                    }
                }
                let img = egui::ColorImage::from_rgba_unmultiplied([self.meta.w as usize, self.meta.h as usize], &px);
                match &mut self.tex {
                    Some(t) => {
                        t.0.set(img, egui::TextureOptions::NEAREST);
                        t.1 = key;
                    }
                    None => self.tex = Some((ctx.load_texture("pixel_canvas", img, egui::TextureOptions::NEAREST), key)),
                }
            }
            if let Some(t) = &self.tex {
                p.image(t.0.id(), area, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            if z >= 8.0 && w + h <= 256.0 {
                let g = egui::Stroke::new(1.0, Color32::from_black_alpha(46));
                for x in 1..self.meta.w {
                    let px = area.left() + x as f32 * z;
                    p.line_segment([pos2(px, area.top()), pos2(px, area.bottom())], g);
                }
                for y in 1..self.meta.h {
                    let py = area.top() + y as f32 * z;
                    p.line_segment([pos2(area.left(), py), pos2(area.right(), py)], g);
                }
            }
            p.rect_stroke(area, 0.0, egui::Stroke::new(1.0, theme::LINE), egui::StrokeKind::Outside);
            let Some(pos) = resp.interact_pointer_pos().or_else(|| resp.hover_pos()) else { return };
            let at = (((pos.x - area.left()) / z).floor() as i32, ((pos.y - area.top()) / z).floor() as i32);
            let (down, pressed, released, second) = ui.input(|i| {
                (
                    i.pointer.primary_down() || i.pointer.secondary_down(),
                    i.pointer.primary_pressed() || i.pointer.secondary_pressed(),
                    i.pointer.any_released(),
                    i.pointer.secondary_down(),
                )
            });
            let ink = if second || self.tool == Tool::Eraser { [0, 0, 0, 0] } else { self.paint_colour(self.color) };
            if pressed && resp.hovered() {
                match self.tool {
                    Tool::Pick => {
                        let px = self.compose(self.frame);
                        if at.0 >= 0 && at.1 >= 0 && at.0 < self.meta.w as i32 && at.1 < self.meta.h as i32 {
                            let i = ((at.1 * self.meta.w as i32 + at.0) * 4) as usize;
                            if px[i + 3] > 0 {
                                self.color = [px[i], px[i + 1], px[i + 2], px[i + 3]];
                            }
                        }
                    }
                    Tool::Fill => {
                        self.checkpoint();
                        self.fill(at.0, at.1, ink);
                        self.touch();
                    }
                    Tool::Line | Tool::Rect => {
                        self.checkpoint();
                        self.shape = Some((at, self.cels[self.frame][self.layer].clone()));
                    }
                    _ => {
                        self.checkpoint();
                        self.plot(at.0, at.1, ink);
                        self.last = Some(at);
                        self.touch();
                    }
                }
            } else if down && resp.dragged() {
                match (&self.shape, self.last) {
                    (Some((from, base)), _) => {
                        let (from, base) = (*from, base.clone());
                        *self.cel() = base;
                        if self.tool == Tool::Line {
                            self.line(from, at, ink);
                        } else {
                            if self.fill_box {
                                for y in from.1.min(at.1)..=from.1.max(at.1) {
                                    self.line((from.0, y), (at.0, y), ink);
                                }
                            }
                            for (a, b) in [
                                ((from.0, from.1), (at.0, from.1)),
                                ((at.0, from.1), (at.0, at.1)),
                                ((at.0, at.1), (from.0, at.1)),
                                ((from.0, at.1), (from.0, from.1)),
                            ] {
                                self.line(a, b, ink);
                            }
                        }
                        self.touch();
                    }
                    (None, Some(l)) if l != at => {
                        self.line(l, at, ink);
                        self.last = Some(at);
                        self.touch();
                    }
                    _ => {}
                }
            }
            if released {
                self.last = None;
                self.shape = None;
            }
        });
        for t in std::mem::take(&mut self.todo) {
            if t == "rename_layer" {
                theme::focus_field(ui.ctx(), "pixel_layer_name");
            } else {
                self.run(t);
            }
        }
    }
    fn help(&self) -> &'static str {
        "B pencil, E eraser, G fill, L line, U box, I colour picker; the right mouse button erases with any tool\nScroll - zoom      Middle mouse drag - move the view\nCtrl+Z / Ctrl+Shift+Z - undo / redo (per stroke)\nLeft / Right - previous / next frame      Space - play\nMirror draws both halves at once; Onion skin shows the previous frame in blue\nFile: open a picture, export the frame, a sprite sheet with frame data, or a GIF, at 1x to 8x"
    }
    fn open_path(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool {
        if p.extension().and_then(|e| e.to_str()).is_some_and(|e| crate::imgfmt::is_ext(e)) { self.open_image(p) } else { false }
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        if self.meta == Meta::default() && self.cels.iter().flatten().all(|c| c.iter().all(|v| *v == 0)) {
            return vec![];
        }
        let mut out = vec![("pixel.json".to_string(), serde_json::to_vec(&self.meta).unwrap_or_default())];
        for (f, layers) in self.cels.iter().enumerate() {
            for (l, px) in layers.iter().enumerate() {
                if let Ok(b) = crate::project::png(self.meta.w, self.meta.h, px, image::ExtendedColorType::Rgba8) {
                    out.push((format!("c/{f}_{l}.png"), b));
                }
            }
        }
        out
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let rev = self.rev + 1;
        *self = Pixel { rev, ..Pixel::fresh() };
        let Some(meta) = e.get("pixel.json").and_then(|b| crate::project::parse::<Meta>(b)) else { return };
        if meta.w == 0 || meta.h == 0 || meta.w > 1024 || meta.h > 1024 || meta.layers.is_empty() {
            return;
        }
        let frames = meta.ms.len().max(1);
        self.cels = (0..frames)
            .map(|f| {
                (0..meta.layers.len())
                    .map(|l| {
                        e.get(&format!("c/{f}_{l}.png"))
                            .and_then(|b| crate::project::decode_rgba(b))
                            .filter(|d| d.0 == meta.w && d.1 == meta.h)
                            .map_or_else(|| blank(meta.w, meta.h), |d| d.2)
                    })
                    .collect()
            })
            .collect();
        self.new_size = (meta.w, meta.h);
        self.meta = meta;
    }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        self.checkpoint();
        for i in 6..26 {
            self.plot(i, 16, [255, 163, 0, 255]);
            self.plot(16, i, [255, 163, 0, 255]);
        }
        self.run("layer");
        self.line((6, 6), (25, 25), [41, 173, 255, 255]);
        self.run("frame");
        self.run("blank");
        self.frame = 1;
        self.layer = 0;
        self.touch();
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool {
        let rev = self.rev + 1;
        *self = Pixel { rev, ..Pixel::fresh() };
        true
    }
    fn revision(&self) -> Option<u64> {
        Some(self.rev)
    }
    fn commands(&self) -> Vec<(String, String)> {
        [
            ("Export frame as PNG", "png"),
            ("Export frame as layered PSD", "psd"),
            ("Export sprite sheet", "sheet"),
            ("Export animation as GIF", "gif"),
            ("New frame (copy)", "frame"),
            ("New layer", "layer"),
        ]
        .iter()
        .map(|(l, i)| (l.to_string(), i.to_string()))
        .collect()
    }
    fn run_command(&mut self, id: &str) {
        if let Some(t) = ["png", "sheet", "gif", "frame", "layer"].iter().find(|t| **t == id) {
            self.todo.push(t);
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/modules/pixel/tests.rs"]
mod tests;
