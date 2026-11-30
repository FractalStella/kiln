use super::*;
use ab_glyph::{Font, FontArc, PxScale, ScaleFont};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug, Default)]
pub enum Bubble {
    #[default]
    Speech,
    Round,
    Thought,
    Shout,
    Whisper,
    Caption,
    Plain,
}
impl Bubble {
    pub const ALL: [Bubble; 7] =
        [Bubble::Speech, Bubble::Round, Bubble::Thought, Bubble::Shout, Bubble::Whisper, Bubble::Caption, Bubble::Plain];
    pub fn label(self) -> &'static str {
        match self {
            Bubble::Speech => "Speech",
            Bubble::Round => "Round box",
            Bubble::Thought => "Thought",
            Bubble::Shout => "Shout",
            Bubble::Whisper => "Whisper",
            Bubble::Caption => "Caption",
            Bubble::Plain => "Plain text",
        }
    }
    fn has_tail(self) -> bool {
        matches!(self, Bubble::Speech | Bubble::Round | Bubble::Thought | Bubble::Shout | Bubble::Whisper)
    }
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct TextDef {
    pub text: String,
    pub font: String,
    pub size: f32,
    pub color: [u8; 3],
    pub outline: f32,
    pub outline_color: [u8; 3],
    pub italic: f32,
    pub line: f32,
    pub wrap: f32,
    pub bubble: Bubble,
    pub fill: [u8; 3],
    pub border: [u8; 3],
    pub border_w: f32,
    pub pad: f32,
    pub spikes: f32,
    pub tail: [f32; 2],
    pub tail_w: f32,
}
impl Default for TextDef {
    fn default() -> Self {
        TextDef {
            text: "Hello!".into(),
            font: String::new(),
            size: 42.0,
            color: [20, 20, 24],
            outline: 0.0,
            outline_color: [255, 255, 255],
            italic: 0.0,
            line: 1.15,
            wrap: 420.0,
            bubble: Bubble::Speech,
            fill: [255, 255, 255],
            border: [20, 20, 24],
            border_w: 4.0,
            pad: 22.0,
            spikes: 14.0,
            tail: [-60.0, -110.0],
            tail_w: 0.28,
        }
    }
}
pub fn preset(name: &str) -> TextDef {
    let mut t = TextDef::default();
    match name {
        "Thought" => {
            t.bubble = Bubble::Thought;
            t.text = "Hmm…".into();
            t.tail = [-70.0, -120.0];
        }
        "Shout" => {
            t.bubble = Bubble::Shout;
            t.text = "WHAT?!".into();
            t.size = 56.0;
            t.italic = 0.18;
            t.fill = [255, 244, 120];
            t.border_w = 5.0;
        }
        "Whisper" => {
            t.bubble = Bubble::Whisper;
            t.text = "psst…".into();
            t.size = 34.0;
            t.color = [70, 70, 80];
            t.border_w = 3.0;
        }
        "Caption" => {
            t.bubble = Bubble::Caption;
            t.text = "Meanwhile…".into();
            t.fill = [250, 236, 180];
            t.size = 34.0;
            t.pad = 14.0;
        }
        "Round" => {
            t.bubble = Bubble::Round;
        }
        "SFX" => {
            t.bubble = Bubble::Plain;
            t.text = "BOOM".into();
            t.size = 96.0;
            t.color = [255, 90, 40];
            t.outline = 7.0;
            t.outline_color = [20, 10, 10];
            t.italic = 0.22;
        }
        "Title" => {
            t.bubble = Bubble::Plain;
            t.text = "Title".into();
            t.size = 72.0;
            t.color = [255, 255, 255];
            t.outline = 5.0;
            t.outline_color = [0, 0, 0];
        }
        _ => {}
    }
    t
}
pub const PRESETS: [&str; 7] = ["Speech", "Round", "Thought", "Shout", "Whisper", "Caption", "SFX"];

static BUILTIN: &[(&str, &[u8])] = &[
    ("Chakra Petch SemiBold", include_bytes!("../../../assets/fonts/ChakraPetch-SemiBold.ttf")),
    ("Chakra Petch", include_bytes!("../../../assets/fonts/ChakraPetch-Regular.ttf")),
    ("JetBrains Mono", include_bytes!("../../../assets/fonts/JetBrainsMono.ttf")),
];
pub fn font_list() -> &'static Vec<(String, String)> {
    static L: std::sync::OnceLock<Vec<(String, String)>> = std::sync::OnceLock::new();
    L.get_or_init(|| {
        let mut v: Vec<(String, String)> = BUILTIN.iter().map(|(n, _)| (n.to_string(), format!("builtin:{n}"))).collect();
        let mut sys = vec![];
        let home = std::env::var("HOME").unwrap_or_default();
        let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
        let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
        for dir in [
            "/usr/share/fonts".to_string(),
            "/usr/local/share/fonts".into(),
            format!("{home}/.local/share/fonts"),
            format!("{home}/.fonts"),
            "/Library/Fonts".into(),
            format!("{home}/Library/Fonts"),
            format!("{windir}\\Fonts"),
            format!("{local}\\Microsoft\\Windows\\Fonts"),
        ] {
            let mut st = vec![std::path::PathBuf::from(dir)];
            while let Some(d) = st.pop() {
                let Ok(rd) = std::fs::read_dir(&d) else { continue };
                for e in rd.flatten() {
                    let p = e.path();
                    if p.is_dir() {
                        st.push(p);
                        continue;
                    }
                    if p.extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| e.eq_ignore_ascii_case("ttf") || e.eq_ignore_ascii_case("otf"))
                    {
                        if let Some(n) = p.file_stem().and_then(|s| s.to_str()) {
                            sys.push((n.to_string(), p.display().to_string()));
                        }
                    }
                }
            }
        }
        sys.sort();
        sys.dedup_by(|a, b| a.0 == b.0);
        v.extend(sys);
        v
    })
}
fn load_font(key: &str) -> FontArc {
    thread_local! { static CACHE: std::cell::RefCell<HashMap<String, FontArc>> = Default::default(); }
    CACHE.with(|c| {
        if let Some(f) = c.borrow().get(key) {
            return f.clone();
        }
        let f = key
            .strip_prefix("builtin:")
            .and_then(|n| BUILTIN.iter().find(|b| b.0 == n))
            .and_then(|b| FontArc::try_from_slice(b.1).ok())
            .or_else(|| if key.is_empty() { None } else { std::fs::read(key).ok().and_then(|b| FontArc::try_from_vec(b).ok()) })
            .unwrap_or_else(|| FontArc::try_from_slice(BUILTIN[0].1).unwrap());
        c.borrow_mut().insert(key.to_string(), f.clone());
        f
    })
}
pub fn font_name(key: &str) -> String {
    font_list().iter().find(|f| f.1 == key).map_or("Chakra Petch SemiBold".into(), |f| f.0.clone())
}

fn letter(t: &TextDef) -> (usize, usize, Vec<f32>) {
    let font = load_font(&t.font);
    let sf = font.as_scaled(PxScale::from(t.size.max(4.0)));
    let wrap = if t.wrap > 20.0 { t.wrap } else { f32::MAX };
    let adv = |s: &str| {
        let mut x = 0.0;
        let mut prev = None;
        for ch in s.chars() {
            let g = sf.glyph_id(ch);
            if let Some(p) = prev {
                x += sf.kern(p, g);
            }
            x += sf.h_advance(g);
            prev = Some(g);
        }
        x
    };
    let mut lines: Vec<String> = vec![];
    for para in t.text.split('\n') {
        let mut cur = String::new();
        for word in para.split(' ') {
            let cand = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
            if adv(&cand) > wrap && !cur.is_empty() {
                lines.push(std::mem::take(&mut cur));
                cur = word.to_string();
            } else {
                cur = cand;
            }
        }
        lines.push(cur);
    }
    let lh = (sf.height() * t.line.max(0.5)).ceil();
    let pad = (t.outline.ceil() + 2.0 + t.size * t.italic.abs()) as usize;
    let tw = lines.iter().map(|l| adv(l)).fold(1.0f32, f32::max).ceil() as usize;
    let (w, h) = (tw + pad * 2, (lh * lines.len() as f32).ceil() as usize + pad * 2);
    let mut a = vec![0f32; w * h];
    for (k, line) in lines.iter().enumerate() {
        let base = pad as f32 + k as f32 * lh + sf.ascent();
        let mut x = pad as f32 + (tw as f32 - adv(line)) / 2.0;
        let mut prev = None;
        for ch in line.chars() {
            let gid = sf.glyph_id(ch);
            if let Some(p) = prev {
                x += sf.kern(p, gid);
            }
            let g = gid.with_scale_and_position(sf.scale(), ab_glyph::point(x, base));
            x += sf.h_advance(gid);
            prev = Some(gid);
            if let Some(o) = font.outline_glyph(g) {
                let bb = o.px_bounds();
                o.draw(|gx, gy, c| {
                    let py = bb.min.y as i32 + gy as i32;
                    let shear = (base - py as f32) * t.italic;
                    let px = (bb.min.x + shear).round() as i32 + gx as i32;
                    if px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h {
                        let i = py as usize * w + px as usize;
                        a[i] = (a[i] + c).min(1.0);
                    }
                });
            }
        }
    }
    (w, h, a)
}
fn dilate(a: &[f32], w: usize, h: usize, r: f32) -> Vec<f32> {
    if r <= 0.0 {
        return a.to_vec();
    }
    const BIG: f64 = 1e18;
    let mut d: Vec<f64> = a.iter().map(|c| if *c >= 0.5 { 0.0 } else { BIG }).collect();
    fn edt1(f: &[f64], out: &mut [f64], v: &mut [usize], z: &mut [f64]) {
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
            loop {
                let p = v[k];
                let pf = p as f64;
                let s = ((f[q] + qf * qf) - (f[p] + pf * pf)) / (2.0 * (qf - pf));
                if s <= z[k] && k > 0 {
                    k -= 1;
                    continue;
                }
                if s <= z[k] {
                    v[0] = q;
                    z[1] = f64::INFINITY;
                    break;
                }
                k += 1;
                v[k] = q;
                z[k] = s;
                z[k + 1] = f64::INFINITY;
                break;
            }
        }
        k = 0;
        for q in 0..n {
            while z[k + 1] < q as f64 {
                k += 1;
            }
            let p = v[k];
            let dq = q as f64 - p as f64;
            out[q] = dq * dq + f[p];
        }
    }
    let m = w.max(h);
    let (mut f, mut o, mut v, mut z) = (vec![0f64; m], vec![0f64; m], vec![0usize; m], vec![0f64; m + 1]);
    for x in 0..w {
        for y in 0..h {
            f[y] = d[y * w + x];
        }
        edt1(&f[..h], &mut o[..h], &mut v, &mut z);
        for y in 0..h {
            d[y * w + x] = o[y];
        }
    }
    for y in 0..h {
        f[..w].copy_from_slice(&d[y * w..(y + 1) * w]);
        edt1(&f[..w], &mut o[..w], &mut v, &mut z);
        d[y * w..(y + 1) * w].copy_from_slice(&o[..w]);
    }
    a.iter().zip(&d).map(|(c, dd)| c.max((r + 0.5 - (dd.min(1e12) as f32).sqrt()).clamp(0.0, 1.0))).collect()
}
type Letters = std::rc::Rc<(usize, usize, Vec<f32>, Option<Vec<f32>>)>;
fn letters(t: &TextDef) -> Letters {
    thread_local! { static CACHE: std::cell::RefCell<Vec<(Vec<u32>, String, String, Letters)>> = const { std::cell::RefCell::new(Vec::new()) }; }
    let key: Vec<u32> = [t.size, t.outline, t.italic, t.line, t.wrap].iter().map(|f| f.to_bits()).collect();
    if let Some(hit) = CACHE.with(|c| c.borrow().iter().find(|e| e.0 == key && e.1 == t.text && e.2 == t.font).map(|e| e.3.clone())) {
        return hit;
    }
    let (lw, lh, la) = letter(t);
    let outl = if t.outline > 0.0 { Some(dilate(&la, lw, lh, t.outline)) } else { None };
    let v: Letters = std::rc::Rc::new((lw, lh, la, outl));
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        c.insert(0, (key, t.text.clone(), t.font.clone(), v.clone()));
        c.truncate(6);
    });
    v
}
fn sd_ellipse(p: [f32; 2], r: [f32; 2]) -> f32 {
    let k = ((p[0] / r[0]).powi(2) + (p[1] / r[1]).powi(2)).sqrt();
    (k - 1.0) * r[0].min(r[1])
}
fn sd_round_rect(p: [f32; 2], b: [f32; 2], rad: f32) -> f32 {
    let q = [p[0].abs() - b[0] + rad, p[1].abs() - b[1] + rad];
    let o = [q[0].max(0.0), q[1].max(0.0)];
    o[0].hypot(o[1]) + q[0].max(q[1]).min(0.0) - rad
}
fn sd_tri(p: [f32; 2], a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> f32 {
    let seg = |p: [f32; 2], a: [f32; 2], b: [f32; 2]| {
        let (e, w) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
        let t = ((w[0] * e[0] + w[1] * e[1]) / (e[0] * e[0] + e[1] * e[1]).max(1e-6)).clamp(0.0, 1.0);
        (w[0] - e[0] * t).hypot(w[1] - e[1] * t)
    };
    let d = seg(p, a, b).min(seg(p, b, c)).min(seg(p, c, a));
    let cr = |a: [f32; 2], b: [f32; 2]| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
    let (s1, s2, s3) = (cr(a, b), cr(b, c), cr(c, a));
    if (s1 >= 0.0 && s2 >= 0.0 && s3 >= 0.0) || (s1 <= 0.0 && s2 <= 0.0 && s3 <= 0.0) { -d } else { d }
}
pub fn render(t: &TextDef) -> (u32, u32, Vec<u8>, [f32; 2]) {
    let lt = letters(t);
    let (lw, lh, la, outl) = (lt.0, lt.1, &lt.2, &lt.3);
    let (hw, hh) = (lw as f32 / 2.0, lh as f32 / 2.0);
    let pad = t.pad.max(0.0);
    let (bw, bh) = match t.bubble {
        Bubble::Speech | Bubble::Whisper | Bubble::Thought => ((hw + pad) * 1.3, (hh + pad) * 1.3),
        Bubble::Shout => ((hw + pad) * 1.45, (hh + pad) * 1.5),
        Bubble::Plain => (hw, hh),
        _ => (hw + pad, hh + pad),
    };
    let tail = if t.bubble.has_tail() { Some([t.tail[0], -t.tail[1]]) } else { None };
    let bw_ = t.border_w.max(0.0);
    let m = bw_ + 4.0 + if t.bubble == Bubble::Shout { t.spikes.max(0.0) * 1.5 } else { 0.0 };
    let (mut x0, mut y0, mut x1, mut y1) = (-bw - m, -bh - m, bw + m, bh + m);
    if let Some(tp) = tail {
        x0 = x0.min(tp[0] - m);
        x1 = x1.max(tp[0] + m);
        y0 = y0.min(tp[1] - m);
        y1 = y1.max(tp[1] + m);
    }
    let (w, h) = (((x1 - x0).ceil() as usize).clamp(2, 4096), ((y1 - y0).ceil() as usize).clamp(2, 4096));
    let c = [-x0, -y0];
    let tail_tri = tail.map(|tp| {
        let l = tp[0].hypot(tp[1]).max(1.0);
        let n = [-tp[1] / l, tp[0] / l];
        let base = bw.min(bh) * t.tail_w.clamp(0.05, 0.9);
        ([n[0] * base, n[1] * base], [-n[0] * base, -n[1] * base], tp)
    });
    let puffs: Vec<([f32; 2], f32)> = if t.bubble == Bubble::Thought {
        let n = ((bw + bh) / 22.0).clamp(7.0, 22.0) as usize;
        (0..n)
            .map(|i| {
                let a = i as f32 / n as f32 * std::f32::consts::TAU;
                ([a.cos() * bw * 0.86, a.sin() * bh * 0.86], (bw + bh) * 0.5 * 0.42 * std::f32::consts::PI / n as f32 * 2.0)
            })
            .collect()
    } else {
        vec![]
    };
    let trail: Vec<([f32; 2], f32)> = match (t.bubble, tail) {
        (Bubble::Thought, Some(tp)) => (1..=3)
            .map(|k| {
                let f = 0.45 + k as f32 * 0.17;
                ([tp[0] * f, tp[1] * f], (bw.min(bh) * 0.16 / k as f32).max(4.0))
            })
            .collect(),
        _ => vec![],
    };
    let sd = |p: [f32; 2]| -> f32 {
        let mut d = match t.bubble {
            Bubble::Speech | Bubble::Whisper => sd_ellipse(p, [bw, bh]),
            Bubble::Round => sd_round_rect(p, [bw, bh], bh.min(bw) * 0.45),
            Bubble::Caption => sd_round_rect(p, [bw, bh], 3.0),
            Bubble::Thought => {
                let mut d = sd_ellipse(p, [bw * 0.86, bh * 0.86]);
                for (q, r) in &puffs {
                    d = d.min((p[0] - q[0]).hypot(p[1] - q[1]) - r);
                }
                d
            }
            Bubble::Shout => {
                let a = p[1].atan2(p[0]);
                let n = t.spikes.max(3.0).round();
                let saw = (a / std::f32::consts::TAU * n).fract().abs();
                let tri = 1.0 - (saw * 2.0 - 1.0).abs();
                let k = 1.0 + 0.35 * tri;
                let r = (p[0] / (bw * k)).hypot(p[1] / (bh * k));
                (r - 1.0) * bw.min(bh) * 0.8
            }
            Bubble::Plain => 1e9,
        };
        if let (Some((a, b, tp)), true) = (tail_tri, t.bubble != Bubble::Thought) {
            d = d.min(sd_tri(p, a, b, tp));
        }
        for (q, r) in &trail {
            d = d.min((p[0] - q[0]).hypot(p[1] - q[1]) - r);
        }
        d
    };
    let mut px = vec![0u8; w * h * 4];
    let over = |dst: &mut [u8], c: [u8; 3], a: f32| {
        if a <= 0.0 {
            return;
        }
        let da = dst[3] as f32 / 255.0;
        let oa = a + da * (1.0 - a);
        for k in 0..3 {
            dst[k] = ((c[k] as f32 * a + dst[k] as f32 * da * (1.0 - a)) / oa.max(1e-6)).round() as u8;
        }
        dst[3] = (oa * 255.0).round() as u8;
    };
    for y in 0..h {
        for x in 0..w {
            let p = [x as f32 + 0.5 - c[0], y as f32 + 0.5 - c[1]];
            let i = (y * w + x) * 4;
            let dst = &mut px[i..i + 4];
            if t.bubble != Bubble::Plain {
                let d = sd(p);
                let fill = (0.5 - d).clamp(0.0, 1.0);
                over(dst, t.fill, fill);
                let mut band = (0.5 - (d.abs() - bw_ / 2.0)).clamp(0.0, 1.0) * (bw_ > 0.0) as u32 as f32;
                if t.bubble == Bubble::Whisper {
                    let a = p[1].atan2(p[0]);
                    if ((a * (bw + bh) / 14.0).sin()) < 0.0 {
                        band = 0.0;
                    }
                }
                over(dst, t.border, band);
            }
            let (lx, ly) = (x as f32 - (c[0] - hw), y as f32 - (c[1] - hh));
            if lx >= 0.0 && ly >= 0.0 && (lx as usize) < lw && (ly as usize) < lh {
                let j = ly as usize * lw + lx as usize;
                if let Some(o) = outl {
                    over(dst, t.outline_color, o[j]);
                }
                over(dst, t.color, la[j]);
            }
        }
    }
    (w as u32, h as u32, px, c)
}

pub fn layer_name(td: &TextDef) -> String {
    let nm = td.text.lines().next().unwrap_or("").chars().take(40).collect::<String>();
    if td.bubble == Bubble::Plain { format!("Text: {nm}") } else { format!("{}: {nm}", td.bubble.label()) }
}
impl Doc {
    pub fn apply_text(&mut self, g: &Gpu, id: Id, sharp: f32, live: bool) -> bool {
        let Some(td) = self.ext.texts.get(&id).cloned() else { return false };
        if id >= self.nodes.len() || self.layer(id).is_none() {
            return false;
        }
        let (w, h, px, c) = render(&td);
        let contour = {
            let l = self.layer_mut(id).unwrap();
            l.color = GpuTex::rgba8(g, w, h, &px);
            l.w = w;
            l.h = h;
            l.pick = PickMask::from_rgba(w, h, &px);
            l.pivot = [c[0] / w as f32, 1.0 - c[1] / h as f32];
            if live && l.mesh.is_contour() {
                Some((l.mesh.detail, l.mesh.density, l.mesh.margin))
            } else {
                l.rebuild_geo(g);
                None
            }
        };
        if let Some((d, de, m)) = contour {
            let a: Vec<u8> = px.chunks_exact(4).map(|p| p[3]).collect();
            if self.set_contour_alpha(g, id, &a, d, de, m, sharp).is_err() {
                if let Some(l) = self.layer_mut(id) {
                    l.rebuild_geo(g);
                }
            }
        }
        self.update_src(id);
        self.ext.text_drawn.insert(id, td);
        true
    }
    pub fn fix_texts(&mut self, g: &Gpu) {
        let texts = &self.ext.texts;
        self.ext.text_drawn.retain(|k, _| texts.contains_key(k));
        let stale: Vec<Id> = self.ext.texts.iter().filter(|(id, td)| self.ext.text_drawn.get(id) != Some(*td)).map(|(id, _)| *id).collect();
        for id in stale {
            self.apply_text(g, id, 2.0, false);
        }
    }
}

impl Rig2d {
    pub(super) fn rebuild_text(&mut self, id: Id) {
        let (g, sharp) = (self.gpu.clone(), self.sharp);
        let Some(doc) = self.doc.as_mut() else { return };
        if doc.apply_text(&g, id, sharp, true) {
            bump_rev();
            self.dirty = true;
            self.refresh_pose();
        }
    }
    pub(super) fn add_text(&mut self, at: V2, td: TextDef) {
        let g = self.gpu.clone();
        let (w, h, px, c) = render(&td);
        let sel = self.sel;
        let Some(doc) = self.doc.as_ref() else { return };
        let parent = match sel {
            Sel::Node(i) if i < doc.nodes.len() => {
                if matches!(doc.nodes[i].kind, Kind::Group { .. }) {
                    Some(i)
                } else {
                    doc.nodes[i].parent
                }
            }
            _ => None,
        };
        let pw = parent.and_then(|p| self.pose.as_ref().and_then(|ps| ps.nodes.get(p)).map(|n| n.world)).unwrap_or(IDENT);
        let l = apply(&inv(&pw), at[0], at[1]);
        let name = layer_name(&td);
        let mut node =
            self.blank_layer(&name, parent, Xf { x: l[0], y: l[1], ..Default::default() }, w, h, GpuTex::rgba8(&g, w, h, &px), Some(&px));
        if let Kind::Layer(ld) = &mut node.kind {
            ld.pivot = [c[0] / w as f32, 1.0 - c[1] / h as f32];
        }
        let doc = self.doc.as_mut().unwrap();
        let id = doc.nodes.len();
        doc.nodes.push(node);
        match parent {
            Some(p) => {
                if let Kind::Group { children } = &mut doc.nodes[p].kind {
                    children.push(id)
                }
            }
            None => doc.roots.push(id),
        }
        doc.update_src(id);
        doc.ext.text_drawn.insert(id, td.clone());
        doc.ext.texts.insert(id, td);
        self.sel_only(Sel::Node(id));
        self.text_edit = Some(id);
        self.status = "Text added: type in the box, drag the white dot to aim the tail. Styles in the bar above / the inspector.".into();
        bump_rev();
        self.dirty = true;
        self.refresh_pose();
        self.commit();
    }
    pub(super) fn text_tail_world(&self, id: Id) -> Option<V2> {
        let td = self.doc.as_ref()?.ext.texts.get(&id)?;
        if !td.bubble.has_tail() {
            return None;
        }
        let m = self.pose.as_ref()?.nodes.get(id)?.world;
        Some(apply(&m, td.tail[0], td.tail[1]))
    }
    fn text_editor_open(&self) -> bool {
        let Sel::Node(id) = self.sel else { return false };
        (self.text_edit == Some(id) || self.tool == Tool::Text) && self.doc.as_ref().is_some_and(|d| d.ext.texts.contains_key(&id))
    }
    pub(super) fn text_interact(&mut self, ui: &egui::Ui, resp: &egui::Response, origin: Pos2) -> bool {
        if self.tool == Tool::Text && resp.clicked() && self.text_editor_open() {
            if let Some(p) = resp.interact_pointer_pos() {
                let hit = self.pick(self.s2w(origin, p)).filter(|i| self.doc.as_ref().is_some_and(|d| d.ext.texts.contains_key(i)));
                if hit.is_none() {
                    self.text_edit = None;
                    self.text_drag = false;
                    self.sel_only(Sel::None);
                    self.status = "Text editor closed. Click again to place a new bubble.".into();
                    return true;
                }
            }
        }
        let Sel::Node(id) = self.sel else {
            self.text_edit = None;
            return false;
        };
        if !self.doc.as_ref().is_some_and(|d| d.ext.texts.contains_key(&id)) {
            self.text_edit = None;
            return false;
        }
        if resp.double_clicked() {
            if let Some(p) = resp.interact_pointer_pos() {
                if self.pick(self.s2w(origin, p)) == Some(id) {
                    self.text_edit = Some(id);
                    self.text_focus = true;
                    return true;
                }
            }
        }
        if let Some(tp) = self.text_tail_world(id) {
            if resp.drag_started()
                && ui.input(|i| i.pointer.press_origin()).is_some_and(|p| (self.w2s(origin, tp) - p).length() < 12.0)
                && !self.clean
            {
                self.text_drag = true;
            }
            if self.text_drag {
                if resp.dragged() {
                    if let (Some(p), Some(m)) =
                        (resp.interact_pointer_pos(), self.pose.as_ref().and_then(|ps| ps.nodes.get(id)).map(|n| n.world))
                    {
                        let w = self.s2w(origin, p);
                        let l = apply(&inv(&m), w[0], w[1]);
                        if let Some(td) = self.doc.as_mut().and_then(|d| d.ext.texts.get_mut(&id)) {
                            td.tail = l;
                        }
                        self.rebuild_text(id);
                    }
                }
                if resp.drag_stopped() {
                    self.text_drag = false;
                    self.commit();
                }
                return true;
            }
        }
        false
    }
    pub(super) fn text_overlay(&mut self, ui: &egui::Ui, painter: &egui::Painter, origin: Pos2) {
        let Sel::Node(id) = self.sel else { return };
        let Some(td) = self.doc.as_ref().and_then(|d| d.ext.texts.get(&id)).cloned() else { return };
        if let Some(tp) = self.text_tail_world(id) {
            let s = self.w2s(origin, tp);
            painter.circle_filled(s, 6.0, Color32::WHITE);
            painter.circle_stroke(s, 6.0, Stroke::new(1.5, Color32::BLACK));
        }
        if self.text_edit != Some(id) && self.tool != Tool::Text {
            return;
        }
        let Some(m) = self.pose.as_ref().and_then(|ps| ps.nodes.get(id)).map(|n| n.world) else { return };
        let pts: Vec<Pos2> = match self.layer_world.iter().find(|(i, _)| *i == id) {
            Some((_, v)) if !v.is_empty() => v.iter().map(|q| self.w2s(origin, *q)).collect(),
            _ => vec![self.w2s(origin, [m[4], m[5]])],
        };
        let (x0, x1, y1) = pts.iter().fold((f32::MAX, f32::MIN, f32::MIN), |a, p| (a.0.min(p.x), a.1.max(p.x), a.2.max(p.y)));
        let clip = painter.clip_rect();
        let at = pos2(
            ((x0 + x1) / 2.0 - 140.0).clamp(clip.min.x + 4.0, (clip.max.x - 290.0).max(clip.min.x + 4.0)),
            (y1 + 12.0).min(clip.max.y - 110.0).max(clip.min.y + 4.0),
        );
        let mut txt = td.text.clone();
        let mut changed = false;
        let mut done = false;
        egui::Area::new(egui::Id::unique(("rig2d_textedit", id))).fixed_pos(at).order(egui::Order::Foreground).show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                let r = ui.add(
                    egui::TextEdit::multiline(&mut txt).desired_width(260.0).desired_rows(2).hint_text("Type here (Enter = new line)"),
                );
                if self.text_focus {
                    r.request_focus();
                    self.text_focus = false;
                }
                changed = r.changed();
                done = r.lost_focus();
                ui.horizontal(|ui| {
                    for b in Bubble::ALL {
                        if ui.selectable_label(td.bubble == b, b.label()).clicked() {
                            if let Some(t) = self.doc.as_mut().and_then(|d| d.ext.texts.get_mut(&id)) {
                                t.bubble = b;
                            }
                            changed = true;
                            done = true;
                        }
                    }
                });
            });
        });
        if changed {
            if let Some(d) = self.doc.as_mut() {
                if let Some(t) = d.ext.texts.get_mut(&id) {
                    t.text = txt.clone();
                    let nm = layer_name(t);
                    d.nodes[id].name = nm;
                }
            }
            self.rebuild_text(id);
        }
        if done {
            self.commit();
        }
    }
    pub(super) fn text_options_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.strong("Text");
            ui.label("click to place:");
            for p in PRESETS {
                if ui.selectable_label(self.text_preset == p, p).clicked() {
                    self.text_preset = p.to_string();
                }
            }
            crate::forge_ui::callout(
                ui,
                crate::forge_ui::Tone::Teal,
                "then type in the box. Select an existing text and click its words to edit them.",
            );
        });
    }
    pub(super) fn text_inspector(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(t0) = self.doc.as_ref().and_then(|d| d.ext.texts.get(&id)).cloned() else { return };
        let mut t = t0.clone();
        let mut done = false;
        if !chrome::sec(ui, "text", "Text & bubble", true) {
            return;
        }
        let r = ui.add(egui::TextEdit::multiline(&mut t.text).desired_rows(2).desired_width(f32::INFINITY));
        done |= r.lost_focus();
        ui.horizontal_wrapped(|ui| {
            ui.label("style");
            for p in PRESETS {
                if crate::theme::small(ui, p).on_hover_text("Apply this look (keeps your words and tail)").clicked() {
                    let keep = (t.text.clone(), t.tail);
                    t = preset(p);
                    t.text = keep.0;
                    t.tail = keep.1;
                    done = true;
                }
            }
        });
        egui::ComboBox::from_label("bubble").selected_text(t.bubble.label()).show_ui(ui, |ui| {
            for b in Bubble::ALL {
                if ui.selectable_value(&mut t.bubble, b, b.label()).clicked() {
                    done = true;
                }
            }
        });
        let mut q = self.font_query.clone();
        ui.horizontal(|ui| {
            ui.label("font");
            egui::ComboBox::from_id_salt(("tfont", id)).selected_text(font_name(&t.font)).width(170.0).height(320.0).show_ui(ui, |ui| {
                ui.add(egui::TextEdit::singleline(&mut q).hint_text("search fonts"));
                for (n, k) in font_list().iter().filter(|f| q.is_empty() || f.0.to_lowercase().contains(&q.to_lowercase())).take(200) {
                    if ui.selectable_label(t.font == *k, n).clicked() {
                        t.font = k.clone();
                        done = true;
                    }
                }
            });
        });
        self.font_query = q;
        let col = |ui: &mut egui::Ui, c: &mut [u8; 3], l: &str| -> bool {
            ui.label(l);
            ui.color_edit_button_srgb(c).changed()
        };
        macro_rules! sl {
            ($f:expr, $r:expr, $l:expr) => {{
                let r = ui.add(crate::theme::slider(&mut $f, $r).text($l));
                done |= r.drag_stopped() || r.lost_focus();
            }};
        }
        ui.horizontal(|ui| {
            done |= col(ui, &mut t.color, "letters");
            done |= col(ui, &mut t.outline_color, "letter outline");
        });
        sl!(t.size, 8.0..=300.0, "size");
        sl!(t.outline, 0.0..=16.0, "letter outline px");
        sl!(t.italic, -0.4..=0.4, "slant");
        sl!(t.wrap, 0.0..=2000.0, "wrap width (0 = none)");
        sl!(t.line, 0.7..=2.0, "line spacing");
        if t.bubble != Bubble::Plain {
            ui.horizontal(|ui| {
                done |= col(ui, &mut t.fill, "bubble");
                done |= col(ui, &mut t.border, "border");
            });
            sl!(t.border_w, 0.0..=16.0, "border px");
            sl!(t.pad, 0.0..=120.0, "padding");
            if t.bubble == Bubble::Shout {
                sl!(t.spikes, 4.0..=40.0, "spikes");
            }
            if t.bubble.has_tail() && t.bubble != Bubble::Thought {
                sl!(t.tail_w, 0.05..=0.9, "tail width");
            }
        }
        if t != t0 {
            let rename = t.text != t0.text || t.bubble != t0.bubble;
            if let Some(d) = self.doc.as_mut() {
                let first = t0.text.lines().next().unwrap_or("");
                let auto = [layer_name(&t0), format!("Text: {first}"), format!("{}: {first}", t0.bubble.label())];
                if rename && d.nodes.get(id).is_some_and(|n| auto.contains(&n.name)) {
                    d.nodes[id].name = layer_name(&t);
                }
                if let Some(x) = d.ext.texts.get_mut(&id) {
                    *x = t;
                }
            }
            self.rebuild_text(id);
        }
        if done {
            self.commit();
        }
    }
}
