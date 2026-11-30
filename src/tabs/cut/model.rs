use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)]
#[serde(default)]
pub struct Media {
    pub path: String,
    pub dur: f32,
    pub video: bool,
    pub audio: bool,
    pub still: bool,
    pub vw: u32,
    pub vh: u32,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(default)]
pub struct Xf {
    pub x: f32,
    pub y: f32,
    pub s: f32,
    pub r: f32,
    pub crop: [f32; 4],
}
impl Default for Xf {
    fn default() -> Self {
        Xf { x: 0.0, y: 0.0, s: 1.0, r: 0.0, crop: [0.0; 4] }
    }
}
impl Xf {
    pub fn lerp(&self, b: &Xf, k: f32) -> Xf {
        let l = |a: f32, b: f32| a + (b - a) * k;
        Xf {
            x: l(self.x, b.x),
            y: l(self.y, b.y),
            s: l(self.s, b.s),
            r: l(self.r, b.r),
            crop: [0, 1, 2, 3].map(|i| l(self.crop[i], b.crop[i])),
        }
    }
    pub fn moves(&self) -> bool {
        self.x.abs() > 1e-4 || self.y.abs() > 1e-4 || (self.s - 1.0).abs() > 1e-4 || self.r.abs() > 1e-3
    }
    pub fn framing(f: [f32; 4], crop: [f32; 4]) -> Xf {
        let s = 1.0 / f[2].max(0.02);
        Xf { x: -s * (f[0] + f[2] * 0.5 - 0.5), y: -s * (f[1] + f[3] * 0.5 - 0.5), s, r: 0.0, crop }
    }
}
pub fn ease(e: u8, u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    match e {
        1 => u * u,
        2 => u * (2.0 - u),
        3 => u * u * (3.0 - 2.0 * u),
        _ => u,
    }
}
pub const EASES: [&str; 4] = ["Linear", "Ease in", "Ease out", "Ease in and out"];
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Key {
    pub t: f32,
    pub xf: Xf,
    pub ease: u8,
}
impl Default for Key {
    fn default() -> Self {
        Key { t: 0.0, xf: Xf::default(), ease: 3 }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Keyer {
    pub mode: u8,
    pub color: [u8; 3],
    pub sim: f32,
    pub blend: f32,
    pub spill: f32,
    pub luma: f32,
    pub tol: f32,
    pub soft: f32,
}
impl Default for Keyer {
    fn default() -> Self {
        Keyer { mode: 0, color: [0, 255, 0], sim: 0.15, blend: 0.08, spill: 0.5, luma: 0.0, tol: 0.1, soft: 0.1 }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Mask {
    pub shape: u8,
    pub pts: Vec<[f32; 2]>,
    pub feather: f32,
    pub invert: bool,
    pub keys: Vec<MaskKey>,
}
impl Default for Mask {
    fn default() -> Self {
        Mask { shape: 0, pts: vec![], feather: 0.02, invert: false, keys: vec![] }
    }
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)]
#[serde(default)]
pub struct MaskKey {
    pub t: f32,
    pub pts: Vec<[f32; 2]>,
}
pub const SHAPES: [&str; 3] = ["Rectangle", "Ellipse", "Freehand"];
impl Mask {
    pub fn pts_at(&self, t: f32) -> Vec<[f32; 2]> {
        let k = &self.keys;
        if k.is_empty() {
            return self.pts.clone();
        }
        if t <= k[0].t {
            return k[0].pts.clone();
        }
        for w in k.windows(2) {
            if t < w[1].t {
                if w[0].pts.len() != w[1].pts.len() {
                    return w[0].pts.clone();
                }
                let u = ease(3, (t - w[0].t) / (w[1].t - w[0].t).max(1e-4));
                return w[0].pts.iter().zip(&w[1].pts).map(|(a, b)| [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u]).collect();
            }
        }
        k[k.len() - 1].pts.clone()
    }
    pub fn poly(shape: u8, pts: &[[f32; 2]]) -> Vec<[f32; 2]> {
        if shape == 2 || pts.len() < 2 {
            return pts.to_vec();
        }
        let (a, b) = (pts[0], pts[1]);
        let (x0, y0, x1, y1) = (a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1]));
        if shape == 0 {
            return vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
        }
        let (cx, cy, rx, ry) = ((x0 + x1) * 0.5, (y0 + y1) * 0.5, (x1 - x0) * 0.5, (y1 - y0) * 0.5);
        (0..64)
            .map(|i| {
                let a = i as f32 / 64.0 * std::f32::consts::TAU;
                [cx + rx * a.cos(), cy + ry * a.sin()]
            })
            .collect()
    }
    pub fn set_pts_at(&mut self, t: f32, pts: Vec<[f32; 2]>, snap: f32) {
        if self.keys.is_empty() {
            self.pts = pts;
            return;
        }
        match self.keys.iter_mut().find(|k| (k.t - t).abs() <= snap) {
            Some(k) => k.pts = pts,
            None => {
                self.keys.push(MaskKey { t, pts });
                self.keys.sort_by(|a, b| a.t.total_cmp(&b.t));
            }
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Trans {
    pub kind: String,
    pub dur: f32,
}
impl Default for Trans {
    fn default() -> Self {
        Trans { kind: "fade".into(), dur: 0.8 }
    }
}
pub const TRANSITIONS: [(&str, &str); 14] = [
    ("fade", "Cross dissolve"),
    ("fadeblack", "Dip to black"),
    ("fadewhite", "Dip to white"),
    ("dissolve", "Speckle dissolve"),
    ("wipeleft", "Wipe left"),
    ("wiperight", "Wipe right"),
    ("slideleft", "Slide left"),
    ("slideright", "Slide right"),
    ("slideup", "Slide up"),
    ("circleopen", "Circle open"),
    ("circleclose", "Circle close"),
    ("radial", "Clock wipe"),
    ("smoothleft", "Smooth wipe"),
    ("pixelize", "Pixelate"),
];
pub fn trans_name(k: &str) -> &'static str {
    TRANSITIONS.iter().find(|t| t.0 == k).map_or("Transition", |t| t.1)
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Fx {
    pub kind: String,
    pub v: Vec<f32>,
    pub on: bool,
}
impl Default for Fx {
    fn default() -> Self {
        Fx { kind: String::new(), v: vec![], on: true }
    }
}
pub struct FxDef {
    pub id: &'static str,
    pub name: &'static str,
    pub group: &'static str,
    pub tip: &'static str,
    pub params: &'static [(&'static str, f32, f32, f32)],
}
pub const FX: &[FxDef] = &[
    FxDef {
        id: "color",
        name: "Colour adjust",
        group: "Colour",
        tip: "Brightness, contrast, saturation, warmth and tint",
        params: &[
            ("Brightness", -0.5, 0.5, 0.0),
            ("Contrast", 0.2, 2.5, 1.0),
            ("Saturation", 0.0, 3.0, 1.0),
            ("Warmth", -1.0, 1.0, 0.0),
            ("Tint", -1.0, 1.0, 0.0),
        ],
    },
    FxDef { id: "bw", name: "Black & white", group: "Colour", tip: "Takes the colour out", params: &[("Amount", 0.0, 1.0, 1.0)] },
    FxDef { id: "sepia", name: "Sepia", group: "Colour", tip: "Old brown photo tone", params: &[("Amount", 0.0, 1.0, 1.0)] },
    FxDef { id: "vintage", name: "Vintage film", group: "Colour", tip: "Faded film colours", params: &[] },
    FxDef { id: "cross", name: "Cross process", group: "Colour", tip: "Punchy shifted colours", params: &[] },
    FxDef { id: "invert", name: "Invert", group: "Colour", tip: "Negative image", params: &[] },
    FxDef { id: "blur", name: "Blur", group: "Blur and detail", tip: "Soft gaussian blur", params: &[("Amount", 0.0, 40.0, 8.0)] },
    FxDef { id: "sharpen", name: "Sharpen", group: "Blur and detail", tip: "Crisper edges", params: &[("Amount", 0.0, 3.0, 1.0)] },
    FxDef { id: "vignette", name: "Vignette", group: "Blur and detail", tip: "Darker corners", params: &[("Strength", 0.0, 1.0, 0.5)] },
    FxDef {
        id: "grain",
        name: "Film grain",
        group: "Blur and detail",
        tip: "Moving noise like film",
        params: &[("Amount", 0.0, 60.0, 18.0)],
    },
    FxDef { id: "pixelate", name: "Pixelate", group: "Stylise", tip: "Big square pixels", params: &[("Block size", 2.0, 80.0, 16.0)] },
    FxDef { id: "posterize", name: "Posterize", group: "Stylise", tip: "Few flat colour steps", params: &[("Levels", 2.0, 12.0, 4.0)] },
    FxDef { id: "sketch", name: "Sketch", group: "Stylise", tip: "Coloured edge drawing", params: &[] },
    FxDef { id: "mirror", name: "Mirror", group: "Stylise", tip: "Flip left and right", params: &[] },
    FxDef {
        id: "rgbsplit",
        name: "RGB split",
        group: "Stylise",
        tip: "Red and blue drift apart, glitch look",
        params: &[("Distance", 0.0, 40.0, 8.0)],
    },
    FxDef { id: "trails", name: "Echo trails", group: "Stylise", tip: "Bright things leave trails", params: &[("Length", 0.5, 0.98, 0.9)] },
    FxDef {
        id: "shake",
        name: "Camera shake",
        group: "Stylise",
        tip: "Handheld / impact shake",
        params: &[("Strength", 0.0, 1.0, 0.3), ("Speed", 0.2, 3.0, 1.0)],
    },
];
pub fn fx_def(id: &str) -> Option<&'static FxDef> {
    FX.iter().find(|d| d.id == id)
}
impl Fx {
    pub fn new(id: &str) -> Fx {
        Fx { kind: id.into(), v: fx_def(id).map_or(vec![], |d| d.params.iter().map(|p| p.3).collect()), on: true }
    }
    pub fn val(&self, i: usize) -> f32 {
        self.v.get(i).copied().or_else(|| fx_def(&self.kind).and_then(|d| d.params.get(i)).map(|p| p.3)).unwrap_or(0.0)
    }
}

pub const ANIMS: [(&str, &str, &str); 5] = [
    ("zoomon", "Zoom in on…", "Draw where it starts and where it ends on the viewer (Ken Burns)"),
    ("zoomin", "Slow zoom in", "Push in towards the centre over the clip"),
    ("zoomout", "Slow zoom out", "Pull back from the centre over the clip"),
    ("panright", "Pan right", "Slide across the picture left to right"),
    ("panleft", "Pan left", "Slide across the picture right to left"),
];

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Clip {
    pub media: usize,
    pub track: u8,
    pub start: f32,
    pub off: f32,
    pub len: f32,
    pub vol: f32,
    pub fade: f32,
    pub mute: bool,
    pub layer: u8,
    pub fin: f32,
    pub fout: f32,
    pub speed: f32,
    pub reverse: bool,
    pub opacity: f32,
    pub fx: Vec<Fx>,
    pub xf: Xf,
    pub keys: Vec<Key>,
    pub key: Keyer,
    pub masks: Vec<Mask>,
    pub trans: Option<Trans>,
}
impl Default for Clip {
    fn default() -> Self {
        Clip {
            media: 0,
            track: 0,
            start: 0.0,
            off: 0.0,
            len: 1.0,
            vol: 1.0,
            fade: 0.0,
            mute: false,
            layer: 0,
            fin: 0.0,
            fout: 0.0,
            speed: 1.0,
            reverse: false,
            opacity: 1.0,
            fx: vec![],
            xf: Xf::default(),
            keys: vec![],
            key: Keyer::default(),
            masks: vec![],
            trans: None,
        }
    }
}
impl Clip {
    pub fn speed(&self) -> f32 {
        if self.speed.is_finite() && self.speed > 0.01 { self.speed.clamp(0.1, 16.0) } else { 1.0 }
    }
    pub fn xf_at(&self, t: f32) -> Xf {
        let k = &self.keys;
        if k.is_empty() {
            return self.xf;
        }
        if t <= k[0].t {
            return k[0].xf;
        }
        for w in k.windows(2) {
            if t < w[1].t {
                return w[0].xf.lerp(&w[1].xf, ease(w[0].ease, (t - w[0].t) / (w[1].t - w[0].t).max(1e-4)));
            }
        }
        k[k.len() - 1].xf
    }
    pub fn set_xf_at(&mut self, t: f32, xf: Xf, snap: f32) {
        if self.keys.is_empty() {
            self.xf = xf;
            return;
        }
        match self.keys.iter_mut().find(|k| (k.t - t).abs() <= snap) {
            Some(k) => k.xf = xf,
            None => {
                self.keys.push(Key { t, xf, ease: 3 });
                self.keys.sort_by(|a, b| a.t.total_cmp(&b.t));
            }
        }
    }
    pub fn key_at(&self, t: f32, snap: f32) -> Option<usize> {
        self.keys.iter().position(|k| (k.t - t).abs() <= snap)
    }
    pub fn add_key(&mut self, t: f32, snap: f32) {
        let xf = self.xf_at(t);
        if self.keys.is_empty() && t > snap {
            self.keys.push(Key { t: 0.0, xf, ease: 3 });
        }
        if self.key_at(t, snap).is_none() {
            self.keys.push(Key { t, xf, ease: 3 });
            self.keys.sort_by(|a, b| a.t.total_cmp(&b.t));
        }
    }
    pub fn crop_moves(&self) -> bool {
        self.keys.windows(2).any(|w| w[0].xf.crop != w[1].xf.crop)
    }
    pub fn moves(&self) -> bool {
        if self.keys.is_empty() { self.xf.moves() } else { self.keys.iter().any(|k| k.xf.moves()) }
    }
    pub fn migrate(&mut self) {
        if self.fade > 0.0 {
            if self.fin == 0.0 && self.fout == 0.0 {
                self.fin = self.fade;
                self.fout = self.fade;
            }
            self.fade = 0.0;
        }
    }
    pub fn apply(&mut self, item: &str) -> Result<(), &'static str> {
        if self.track != 0 && !item.starts_with("tr:") {
            return Err("Effects work on video clips; drop it on a clip in a video track");
        }
        let (kind, id) = item.split_once(':').unwrap_or(("", item));
        let len = self.len;
        match kind {
            "fx" => self.fx.push(Fx::new(id)),
            "tr" => {
                if self.track != 0 {
                    return Err("Transitions go between two video clips");
                }
                self.trans = Some(Trans { kind: id.into(), dur: self.trans.as_ref().map_or(0.8, |t| t.dur).min(len * 0.5) });
            }
            "key" => {
                self.key.mode = if id == "luma" { 2 } else { 1 };
            }
            "mask" => {
                let shape = SHAPES.iter().position(|s| s.to_lowercase() == id).unwrap_or(0) as u8;
                self.masks.push(Mask {
                    shape,
                    pts: if shape == 2 {
                        vec![[0.3, 0.25], [0.7, 0.25], [0.8, 0.6], [0.5, 0.8], [0.2, 0.6]]
                    } else {
                        vec![[0.25, 0.25], [0.75, 0.75]]
                    },
                    ..Mask::default()
                });
            }
            "anim" => {
                let crop = self.xf.crop;
                let (a, b) = match id {
                    "zoomin" => ([0.0, 0.0, 1.0, 1.0], [0.15, 0.15, 0.7, 0.7]),
                    "zoomout" => ([0.15, 0.15, 0.7, 0.7], [0.0, 0.0, 1.0, 1.0]),
                    "panright" => ([0.0, 0.1, 0.8, 0.8], [0.2, 0.1, 0.8, 0.8]),
                    "panleft" => ([0.2, 0.1, 0.8, 0.8], [0.0, 0.1, 0.8, 0.8]),
                    _ => return Ok(()),
                };
                self.keys = vec![Key { t: 0.0, xf: Xf::framing(a, crop), ease: 3 }, Key { t: len, xf: Xf::framing(b, crop), ease: 3 }];
            }
            _ => {}
        }
        Ok(())
    }
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)]
#[serde(default)]
pub struct Adjust {
    pub start: f32,
    pub len: f32,
    pub fx: Fx,
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)]
#[serde(default)]
pub struct Title {
    pub text: String,
    pub start: f32,
    pub len: f32,
    pub size: f32,
    pub y: f32,
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Doc {
    pub media: Vec<Media>,
    pub clips: Vec<Clip>,
    pub titles: Vec<Title>,
    pub adjust: Vec<Adjust>,
    pub w: u32,
    pub h: u32,
    pub fps: u32,
}
impl Default for Doc {
    fn default() -> Self {
        Doc { media: vec![], clips: vec![], titles: vec![], adjust: vec![], w: 1920, h: 1080, fps: 30 }
    }
}
impl Doc {
    pub fn end(&self) -> f32 {
        self.clips
            .iter()
            .map(|c| c.start + c.len)
            .chain(self.titles.iter().map(|t| t.start + t.len))
            .chain(self.adjust.iter().map(|a| a.start + a.len))
            .fold(0.0, f32::max)
    }
    pub fn layers(&self) -> usize {
        self.clips.iter().filter(|c| c.track == 0).map(|c| c.layer as usize + 1).max().unwrap_or(1)
    }
    pub fn layer_order(&self, layer: u8) -> Vec<(usize, f32)> {
        let mut v: Vec<usize> = (0..self.clips.len()).filter(|i| self.clips[*i].track == 0 && self.clips[*i].layer == layer).collect();
        v.sort_by(|a, b| self.clips[*a].start.total_cmp(&self.clips[*b].start));
        let mut t = 0.0f32;
        v.into_iter()
            .map(|i| {
                let s = self.clips[i].start.max(t);
                t = s + self.clips[i].len;
                (i, s)
            })
            .collect()
    }
    pub fn video_order(&self) -> Vec<(usize, f32)> {
        self.layer_order(0)
    }
    pub fn top_at(&self, t: f32) -> Option<(usize, f32)> {
        (0..self.layers() as u8).rev().find_map(|l| self.layer_order(l).into_iter().find(|(i, s)| t >= *s && t < *s + self.clips[*i].len))
    }
    pub fn plane(&self, i: usize) -> [f32; 4] {
        let (w, h) = self.fit(i, self.w, self.h);
        let (fw, fh) = (w as f32 / self.w.max(1) as f32, h as f32 / self.h.max(1) as f32);
        [(1.0 - fw) * 0.5, (1.0 - fh) * 0.5, fw, fh]
    }
    pub fn fit(&self, i: usize, w: u32, h: u32) -> (u32, u32) {
        let m = self.clips.get(i).and_then(|c| self.media.get(c.media));
        let ev = |v: f32| ((v / 2.0).round() as u32 * 2).max(2);
        match m {
            Some(m) if m.vw > 0 && m.vh > 0 => {
                let k = (w as f32 / m.vw as f32).min(h as f32 / m.vh as f32);
                (ev(m.vw as f32 * k).min(w), ev(m.vh as f32 * k).min(h))
            }
            _ => (w, h),
        }
    }
    pub fn migrate(&mut self) {
        for c in &mut self.clips {
            c.migrate();
        }
    }
}
