use crate::modules::texture::tabs::generate::{
    anim_export, anim_tick, anim_ui, inspector_title, linked_chip, name_field, project_items, stage, stage_frame, theme, toggle, view_bar,
};
mod hd;
use crate::gpu::Gpu;
use crate::modules::*;
use crate::texgen::{
    Family, Lab, LabTex,
    anim::QuickOpts,
    cube::{CubeOpts, CubePreview},
    defs::{self, FilterDef, Group},
    ui::{self, AnimPanel, FlipSettings, PrevOpts, Preview, SharedGpu, Thumbs, Vals},
};
#[allow(unused_imports)]
use eframe::{egui, egui_wgpu};
use serde::{Deserialize, Serialize};
#[allow(unused_imports)]
use std::{any::Any, collections::HashMap, path::Path, sync::Arc, sync::Mutex};

pub fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Box<dyn Tab> {
    Box::new(PatternsTab::new(gpu, rs))
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Mode {
    Design,
    Generate,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    Pencil,
    Soft,
    Eraser,
    Fill,
    Recolor,
    Line,
    Rect,
    Ellipse,
    Stamp,
    Spray,
    Dither,
    Hatch,
    Shade,
    Smudge,
    Picker,
    Pattern,
}
const TOOLS: &[(Tool, &str, char, &str)] = &[
    (Tool::Pencil, "Pencil", 'B', "Hard pixels in the primary color (right mouse: secondary)"),
    (Tool::Soft, "Airbrush", 'A', "Soft round brush that builds up color with a falloff - good on big cells"),
    (Tool::Eraser, "Eraser", 'E', "Makes pixels transparent"),
    (Tool::Smudge, "Smudge", 'U', "Drags colors along the stroke"),
    (Tool::Line, "Line", 'L', "Straight line"),
    (Tool::Rect, "Rect", 'R', "Rectangle, Shift = filled"),
    (Tool::Ellipse, "Ellipse", 'O', "Ellipse, Shift = filled"),
    (Tool::Stamp, "Stamp", 'K', "HD shapes at any size / angle (drag to scatter), or the pixel motifs"),
    (Tool::Pattern, "Pattern", 'P', "Paints a repeating pattern (stripes, dots, scales...) that stays seamless across the tile"),
    (Tool::Spray, "Spray", 'S', "Random speckles around the cursor"),
    (Tool::Dither, "Dither", 'D', "Ordered Bayer dither at the chosen density"),
    (Tool::Hatch, "Hatch", 'N', "Diagonal hatching lines at the chosen spacing"),
    (Tool::Fill, "Fill", 'G', "Flood fill the connected area (follows the tiling, half-drop / brick included)"),
    (Tool::Recolor, "Recolor", 'C', "Replace every pixel of the clicked color with the primary"),
    (Tool::Shade, "Shade", 'W', "Lighten what is there (right mouse darkens), once per stroke"),
    (Tool::Picker, "Picker", 'I', "Pick a color (or hold Alt / hold I with any tool)"),
];
const TOOL_GROUPS: &[(&str, &[Tool])] = &[
    ("Draw", &[Tool::Pencil, Tool::Soft, Tool::Eraser, Tool::Smudge]),
    ("Shapes", &[Tool::Line, Tool::Rect, Tool::Ellipse, Tool::Stamp]),
    ("Texture", &[Tool::Spray, Tool::Dither, Tool::Hatch, Tool::Pattern]),
    ("Color", &[Tool::Fill, Tool::Recolor, Tool::Shade, Tool::Picker]),
];
fn tool_info(t: Tool) -> &'static (Tool, &'static str, char, &'static str) {
    TOOLS.iter().find(|x| x.0 == t).unwrap_or(&TOOLS[0])
}
const BAYER: [[i32; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
const CELLS: &[u32] = &[8, 12, 16, 24, 32, 48, 64, 96, 128, 192, 256, 384, 512, 768, 1024, 1536, 2048];
const UNDO_BYTES: usize = 256 << 20;
const SPRING: std::time::Duration = std::time::Duration::from_millis(250);
#[derive(Clone, Copy)]
enum Op {
    Set([u8; 4]),
    Dither([u8; 4]),
    Hatch([u8; 4]),
    Soft([u8; 4]),
    Shade(f32),
    Smudge,
    Pattern,
}
const SYMS: &[(&str, &str)] = &[
    ("p1", "None"),
    ("mx", "Mirror left-right"),
    ("my", "Mirror top-bottom"),
    ("pmm", "Mirror both ways"),
    ("diag", "Mirror diagonally"),
    ("p4", "Rotate x4"),
    ("p4m", "Rotate x4 + mirror"),
    ("kal", "Kaleidoscope"),
    ("kalm", "Kaleidoscope + mirror"),
];
const LAYOUTS: &[&str] = &["Straight grid", "Half-drop (columns offset)", "Brick (rows offset)"];
const D_LAYOUTS: &[(&str, u8, i32)] = &[
    ("Straight grid", 0, 1),
    ("Half-drop (columns 1/2)", 1, 2),
    ("Brick (rows 1/2)", 2, 2),
    ("Brick (rows 1/3)", 2, 3),
    ("Brick (rows 1/4)", 2, 4),
    ("Drop (columns 1/3)", 1, 3),
    ("Drop (columns 1/4)", 1, 4),
];
const VARY: &[(&str, &str)] = &[
    ("Same", "Every tile identical"),
    ("Mirror", "Neighbours mirrored left-right / top-bottom: edges always meet"),
    ("Pinwheel", "2x2 blocks turned 0 / 90 / 270 / 180 deg"),
    ("Random flips", "Each tile flipped at random (Reroll for another mix)"),
    ("Random turns", "Each tile turned by a random quarter turn"),
    ("Random flips + turns", "Both at random - breaks up visible repetition"),
];
const MAX_OUT: i32 = 4096;
fn gcd(a: i32, b: i32) -> i32 {
    if b == 0 { a } else { gcd(b, a % b) }
}
fn tsrc(t: (u8, bool, bool), u: i32, v: i32, n: i32) -> Pt {
    let (mut u, mut v) = (u, v);
    if t.1 {
        u = n - 1 - u;
    }
    if t.2 {
        v = n - 1 - v;
    }
    match t.0 & 3 {
        1 => (v, n - 1 - u),
        2 => (n - 1 - u, n - 1 - v),
        3 => (n - 1 - v, u),
        _ => (u, v),
    }
}
fn tuv(t: (u8, bool, bool), u: f32, v: f32) -> (f32, f32) {
    let (mut u, mut v) = (u, v);
    if t.1 {
        u = 1.0 - u;
    }
    if t.2 {
        v = 1.0 - v;
    }
    match t.0 & 3 {
        1 => (v, 1.0 - u),
        2 => (1.0 - u, 1.0 - v),
        3 => (1.0 - v, u),
        _ => (u, v),
    }
}
fn hash3(a: i32, b: i32, c: u32) -> u32 {
    let mut h = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA77) ^ c.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h
}
type Pt = (i32, i32);
type Bb = [i32; 4];
type Fp = (i32, i32, f32, f32);
fn md(a: i32, n: i32) -> i32 {
    ((a % n) + n) % n
}
fn bb_union(a: Option<Bb>, b: Option<Bb>) -> Option<Bb> {
    match (a, b) {
        (Some(a), Some(b)) => Some([a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]),
        (a, None) => a,
        (None, b) => b,
    }
}

#[derive(Clone, Copy)]
struct Pts {
    p: [Pt; 24],
    n: usize,
}
impl Pts {
    fn push(&mut self, q: Pt) {
        if self.n < 24 && !self.p[..self.n].contains(&q) {
            self.p[self.n] = q;
            self.n += 1;
        }
    }
    fn as_slice(&self) -> &[Pt] {
        &self.p[..self.n]
    }
}
fn sym_points(mode: &str, x: i32, y: i32, s: i32, n: i32) -> Pts {
    let m = s - 1;
    let mut o = Pts { p: [(0, 0); 24], n: 0 };
    match mode {
        "mx" => {
            for q in [(x, y), (m - x, y)] {
                o.push(q);
            }
        }
        "my" => {
            for q in [(x, y), (x, m - y)] {
                o.push(q);
            }
        }
        "pmm" => {
            for q in [(x, y), (m - x, y), (x, m - y), (m - x, m - y)] {
                o.push(q);
            }
        }
        "diag" => {
            for q in [(x, y), (y, x)] {
                o.push(q);
            }
        }
        "p4" => {
            for q in [(x, y), (m - y, x), (m - x, m - y), (y, m - x)] {
                o.push(q);
            }
        }
        "p4m" => {
            for q in [(x, y), (m - y, x), (m - x, m - y), (y, m - x), (m - x, y), (x, m - y), (y, x), (m - y, m - x)] {
                o.push(q);
            }
        }
        "kal" | "kalm" => {
            let n = n.clamp(1, 12);
            let c = (s - 1) as f32 / 2.0;
            let (dx, dy) = (x as f32 - c, y as f32 - c);
            let mut add = |q: Pt| {
                if q.0 >= 0 && q.1 >= 0 && q.0 < s && q.1 < s {
                    o.push(q);
                }
            };
            for k in 0..n {
                let a = k as f32 * std::f32::consts::TAU / n as f32;
                let (co, si) = (a.cos(), a.sin());
                add(((c + dx * co - dy * si).round() as i32, (c + dx * si + dy * co).round() as i32));
                if mode == "kalm" {
                    add(((c - dx * co - dy * si).round() as i32, (c - dx * si + dy * co).round() as i32));
                }
            }
        }
        _ => o.push((x, y)),
    }
    o
}
fn line_pts(mut x0: i32, mut y0: i32, x1: i32, y1: i32) -> Vec<Pt> {
    let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
    let (sx, sy) = (if x0 < x1 { 1 } else { -1 }, if y0 < y1 { 1 } else { -1 });
    let mut e = dx + dy;
    let mut v = vec![];
    loop {
        v.push((x0, y0));
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * e;
        if e2 >= dy {
            e += dy;
            x0 += sx;
        }
        if e2 <= dx {
            e += dx;
            y0 += sy;
        }
    }
    v
}
fn rect_pts(x0: i32, y0: i32, x1: i32, y1: i32, fill: bool) -> Vec<Pt> {
    let (a, b, c, d) = (x0.min(x1), x0.max(x1), y0.min(y1), y0.max(y1));
    let mut v = vec![];
    for y in c..=d {
        for x in a..=b {
            if fill || x == a || x == b || y == c || y == d {
                v.push((x, y));
            }
        }
    }
    v
}
fn ellipse_pts(x0: i32, y0: i32, x1: i32, y1: i32, fill: bool) -> Vec<Pt> {
    let (cx, cy) = ((x0 + x1) as f32 / 2.0, (y0 + y1) as f32 / 2.0);
    let (rx, ry) = ((x1 - x0).abs() as f32 / 2.0, (y1 - y0).abs() as f32 / 2.0);
    let mut v = vec![];
    if fill {
        for y in (cy - ry).ceil() as i32..=(cy + ry).floor() as i32 {
            let t = if ry > 0.0 { 1.0 - ((y as f32 - cy) / ry).powi(2) } else { 1.0 };
            let w = rx * t.max(0.0).sqrt();
            for x in (cx - w).ceil() as i32..=(cx + w).floor() as i32 {
                v.push((x, y));
            }
        }
        return v;
    }
    let steps = 16.max(((rx + ry) * 6.0).ceil() as i32);
    let mut prev: Option<Pt> = None;
    for k in 0..=steps {
        let a = k as f32 / steps as f32 * std::f32::consts::TAU;
        let p = ((cx + rx * a.cos()).round() as i32, (cy + ry * a.sin()).round() as i32);
        if let Some(q) = prev {
            v.extend(line_pts(q.0, q.1, p.0, p.1));
        }
        prev = Some(p);
    }
    v
}
fn stamp_pixels(s: usize, rot: u32, flip: bool, scale: i32) -> Vec<(i32, i32, u8)> {
    let (w, h) = defs::stamp_dims(s);
    let mut out = vec![];
    let (cx, cy) = ((w / 2) as i32, (h / 2) as i32);
    for y in 0..h {
        for x in 0..w {
            let k = defs::stamp_cell(s, x, y);
            if k == 0 {
                continue;
            }
            let (mut dx, mut dy) = (x as i32 - cx, y as i32 - cy);
            if flip {
                dx = -dx;
            }
            for _ in 0..rot {
                let t = dx;
                dx = -dy;
                dy = t;
            }
            for sy in 0..scale {
                for sx in 0..scale {
                    out.push((dx * scale + sx - scale / 2, dy * scale + sy - scale / 2, k));
                }
            }
        }
    }
    out
}
fn over_px(dst: &mut [u8], di: usize, src: &[u8]) {
    let sa = src[3] as f32 / 255.0;
    let da = dst[di + 3] as f32 / 255.0;
    let oa = sa + da * (1.0 - sa);
    if oa <= 0.0 {
        return;
    }
    for k in 0..3 {
        dst[di + k] = ((src[k] as f32 * sa + dst[di + k] as f32 * da * (1.0 - sa)) / oa).round() as u8;
    }
    dst[di + 3] = (oa * 255.0).round() as u8;
}
fn make_footprint(r: i32, aa: bool, round: bool) -> Vec<Fp> {
    let lo = (r - 1) / 2;
    let c = (r - 1) as f32 / 2.0;
    let rad = (r as f32 / 2.0).max(0.5);
    let mut v = vec![];
    if aa && r > 1 {
        for dy in -1..r + 1 {
            for dx in -1..r + 1 {
                let (ax, ay) = ((dx as f32 - c).abs(), (dy as f32 - c).abs());
                let d = ax.hypot(ay);
                let cov = if round {
                    (rad + 0.5 - d).clamp(0.0, 1.0)
                } else {
                    (rad + 0.5 - ax).clamp(0.0, 1.0) * (rad + 0.5 - ay).clamp(0.0, 1.0)
                };
                if cov <= 0.0 {
                    continue;
                }
                v.push((dx - lo, dy - lo, (d / rad).min(1.0), cov));
            }
        }
        return v;
    }
    for dy in 0..r {
        for dx in 0..r {
            let d = (dx as f32 - c).hypot(dy as f32 - c) / rad;
            if round && r > 2 && d > 1.0 {
                continue;
            }
            v.push((dx - lo, dy - lo, d.min(1.0), 1.0));
        }
    }
    v
}

struct Stroke {
    x0: i32,
    y0: i32,
    last: Pt,
    rgba: [u8; 4],
    base: Vec<u8>,
    shape: bool,
    carry: Option<[f32; 4]>,
    sec: bool,
    touched: Vec<bool>,
    cov: Vec<f32>,
    since: i32,
    drawn: Option<Bb>,
}
struct Design {
    n: u32,
    img: Vec<u8>,
    undo: Vec<(u32, Vec<u8>)>,
    redo: Vec<(u32, Vec<u8>)>,
    tool: Tool,
    size: i32,
    round: bool,
    filled: bool,
    c1: [u8; 3],
    c2: [u8; 3],
    stamp: usize,
    srot: u32,
    sflip: bool,
    sscale: i32,
    sym: usize,
    kal: i32,
    grid: bool,
    layout: u32,
    pal: usize,
    palette: Vec<[u8; 3]>,
    name: String,
    bake: u32,
    tex: Option<LabTex>,
    tex_id: Option<egui::TextureId>,
    tex_lin: Option<egui::TextureId>,
    stroke: Option<Stroke>,
    mouse: Option<Pt>,
    linked: Option<u32>,
    bake_tex: Option<LabTex>,
    rev: u32,
    baked_rev: u32,
    rng: u64,
    dirty: Option<Bb>,
    fp: Option<((i32, bool, bool), Arc<Vec<Fp>>)>,
    spring: Option<(Tool, std::time::Instant, bool)>,
    view: crate::ui::canvas2d::View2D,
    dens: i32,
    gap: i32,
    flow: f32,
    aa: bool,
    vary: u32,
    seed: u32,
    show_out: bool,
    custom: Vec<(String, Vec<[u8; 3]>)>,
    pal_q: String,
    pal_name: String,
    hd: bool,
    hds: usize,
    st_size: i32,
    st_angle: f32,
    st_flip: bool,
    st_out: i32,
    st_space: f32,
    st_jrot: f32,
    st_jsize: f32,
    st_jpos: f32,
    st_cache: HashMap<(usize, i32, i32, bool, i32), Arc<hd::Raster>>,
    st_icons: Vec<egui::TextureHandle>,
    pat: usize,
    pat_size: i32,
    pat_w: f32,
    pat_two: bool,
    fill_pat: bool,
    stab: f32,
    stab_pt: Option<(f32, f32)>,
}
impl Design {
    fn new() -> Self {
        let n = 32;
        let c2 = defs::hex_rgb("#2b3a55");
        Design {
            n,
            img: Self::blank(n, c2),
            undo: vec![],
            redo: vec![],
            tool: Tool::Pencil,
            size: 1,
            round: true,
            filled: false,
            c1: defs::hex_rgb("#e8dec4"),
            c2,
            stamp: 0,
            srot: 0,
            sflip: false,
            sscale: 1,
            sym: 0,
            kal: 6,
            grid: true,
            layout: 0,
            pal: 0,
            palette: defs::PALETTES[0].1.iter().map(|h| defs::hex_rgb(h)).collect(),
            name: "pattern".into(),
            bake: 1,
            tex: None,
            tex_id: None,
            tex_lin: None,
            stroke: None,
            mouse: None,
            linked: None,
            bake_tex: None,
            rev: 1,
            baked_rev: 0,
            rng: ui::seed_from_time(),
            dirty: Some([0, 0, n as i32 - 1, n as i32 - 1]),
            fp: None,
            spring: None,
            view: {
                let mut v = crate::ui::canvas2d::View2D::new(crate::ui::canvas2d::Anchor::Center, 8.0, 0.05, 64.0).rate(0.0015);
                v.request_fit();
                v
            },
            dens: 8,
            gap: 4,
            flow: 0.35,
            aa: true,
            vary: 0,
            seed: 1,
            show_out: true,
            custom: vec![],
            pal_q: String::new(),
            pal_name: String::new(),
            hd: true,
            hds: 2,
            st_size: 24,
            st_angle: 0.0,
            st_flip: false,
            st_out: 0,
            st_space: 0.0,
            st_jrot: 0.0,
            st_jsize: 0.0,
            st_jpos: 0.0,
            st_cache: HashMap::new(),
            st_icons: vec![],
            pat: 0,
            pat_size: 8,
            pat_w: 0.5,
            pat_two: false,
            fill_pat: false,
            stab: 0.0,
            stab_pt: None,
        }
    }
    fn blank(n: u32, c: [u8; 3]) -> Vec<u8> {
        (0..n * n).flat_map(|_| [c[0], c[1], c[2], 255]).collect()
    }
    fn snapshot(&self) -> (u32, Vec<u8>) {
        (self.n, self.img.clone())
    }
    fn max_size(&self) -> i32 {
        256.min(self.n as i32)
    }
    fn trim_history(&mut self) {
        while self.undo.len() > 60 {
            self.undo.remove(0);
        }
        let bytes = |v: &Vec<(u32, Vec<u8>)>| v.iter().map(|u| u.1.len()).sum::<usize>();
        while bytes(&self.undo) + bytes(&self.redo) > UNDO_BYTES {
            if self.undo.len() > 1 {
                self.undo.remove(0);
            } else if !self.redo.is_empty() {
                self.redo.remove(0);
            } else {
                break;
            }
        }
    }
    fn push_undo(&mut self) {
        let s = self.snapshot();
        self.undo.push(s);
        self.redo.clear();
        self.trim_history();
    }
    fn touch(&mut self) {
        self.dirty = Some([0, 0, self.n as i32 - 1, self.n as i32 - 1]);
    }
    fn rebake(&mut self) {
        self.rev = self.rev.wrapping_add(1);
    }
    fn do_undo(&mut self) {
        if self.stroke.is_some() {
            return;
        }
        if let Some((n, d)) = self.undo.pop() {
            let s = self.snapshot();
            self.redo.push(s);
            self.n = n;
            self.img = d;
            self.touch();
            self.trim_history();
        }
    }
    fn do_redo(&mut self) {
        if self.stroke.is_some() {
            return;
        }
        if let Some((n, d)) = self.redo.pop() {
            let s = self.snapshot();
            self.undo.push(s);
            self.n = n;
            self.img = d;
            self.touch();
            self.trim_history();
        }
    }
    fn cell_of(&self, x: i32, y: i32) -> Pt {
        let (i, j, u, v) = self.locate(x, y);
        tsrc(self.tile_t(i, j), u, v, self.n as i32)
    }
    fn locate(&self, x: i32, y: i32) -> (i32, i32, i32, i32) {
        let n = self.n as i32;
        let (dir, den) = {
            let l = D_LAYOUTS[(self.layout as usize).min(D_LAYOUTS.len() - 1)];
            (l.1, l.2)
        };
        let step = n / den;
        match dir {
            2 => {
                let j = y.div_euclid(n);
                let xs = x - md(j, den) * step;
                (xs.div_euclid(n), j, md(xs, n), md(y, n))
            }
            1 => {
                let i = x.div_euclid(n);
                let ys = y - md(i, den) * step;
                (i, ys.div_euclid(n), md(x, n), md(ys, n))
            }
            _ => (x.div_euclid(n), y.div_euclid(n), md(x, n), md(y, n)),
        }
    }
    fn tile_origin(&self, i: i32, j: i32) -> Pt {
        let n = self.n as i32;
        let (dir, den) = {
            let l = D_LAYOUTS[(self.layout as usize).min(D_LAYOUTS.len() - 1)];
            (l.1, l.2)
        };
        let step = n / den;
        match dir {
            2 => (i * n + md(j, den) * step, j * n),
            1 => (i * n, j * n + md(i, den) * step),
            _ => (i * n, j * n),
        }
    }
    fn tile_t(&self, i: i32, j: i32) -> (u8, bool, bool) {
        match self.vary {
            1 => (0, i & 1 == 1, j & 1 == 1),
            2 => ([0u8, 1, 3, 2][((i & 1) + 2 * (j & 1)) as usize], false, false),
            3..=5 => {
                let k = self.bake_k();
                let (a, b) = (md(i, k), md(j, k));
                if a == 0 && b == 0 {
                    return (0, false, false);
                }
                let h = hash3(a, b, self.seed);
                let r = if self.vary >= 4 { (h & 3) as u8 } else { 0 };
                if self.vary == 4 { (r, false, false) } else { (r, h & 4 != 0, h & 8 != 0) }
            }
            _ => (0, false, false),
        }
    }
    fn period(&self) -> i32 {
        let l = D_LAYOUTS[(self.layout as usize).min(D_LAYOUTS.len() - 1)];
        let a = if l.1 == 0 { 1 } else { l.2 };
        let b = if matches!(self.vary, 1 | 2) { 2 } else { 1 };
        a / gcd(a, b) * b
    }
    fn idx(&self, c: Pt) -> usize {
        ((md(c.1, self.n as i32) * self.n as i32 + md(c.0, self.n as i32)) * 4) as usize
    }
    fn get(&self, x: i32, y: i32) -> [u8; 4] {
        let i = self.idx(self.cell_of(x, y));
        self.img[i..i + 4].try_into().unwrap()
    }
    fn targets(&self, x: i32, y: i32) -> Pts {
        let (cx, cy) = self.cell_of(x, y);
        sym_points(SYMS[self.sym].0, cx, cy, self.n as i32, self.kal)
    }
    fn mark(&mut self, t: Pt) {
        let n = self.n as i32;
        let (x, y) = (md(t.0, n), md(t.1, n));
        self.dirty = bb_union(self.dirty, Some([x, y, x, y]));
    }
    fn write(&mut self, t: Pt, c: [u8; 4]) {
        let i = self.idx(t);
        if self.img[i..i + 4] != c {
            self.img[i..i + 4].copy_from_slice(&c);
            self.mark(t);
        }
    }
    fn put_raw(&mut self, x: i32, y: i32, c: [u8; 4]) {
        let ts = self.targets(x, y);
        for &t in ts.as_slice() {
            self.write(t, c);
        }
    }
    fn footprint(&mut self) -> Arc<Vec<Fp>> {
        let key = (self.size.max(1), self.aa, self.round);
        if let Some((k, f)) = &self.fp {
            if *k == key {
                return f.clone();
            }
        }
        let f = Arc::new(make_footprint(key.0, key.1, key.2));
        self.fp = Some((key, f.clone()));
        f
    }
    fn spacing(&self) -> i32 {
        let s = self.size.max(1);
        match self.tool {
            Tool::Soft | Tool::Smudge => (s / 12).max(1),
            Tool::Spray | Tool::Stamp => 1,
            _ => (s / 8).max(1),
        }
    }
    fn smooth(&self) -> bool {
        ((matches!(self.tool, Tool::Pencil | Tool::Eraser) && self.aa) || self.tool == Tool::Pattern) && self.round && self.size > 1
    }
    fn segment(&mut self, a: Pt, b: Pt, c: [u8; 4], st: &mut Stroke) {
        let r = self.size.max(1);
        let lo = (r - 1) / 2;
        let cf = (r - 1) as f32 / 2.0 - lo as f32;
        let rad = (r as f32 / 2.0).max(0.5);
        let (ax, ay, bx, by) = (a.0 as f32 + cf, a.1 as f32 + cf, b.0 as f32 + cf, b.1 as f32 + cf);
        let (dx, dy) = (bx - ax, by - ay);
        let l2 = (dx * dx + dy * dy).max(1e-6);
        let pad = rad.ceil() as i32 + 1;
        for py in a.1.min(b.1) - pad..=a.1.max(b.1) + pad {
            for px in a.0.min(b.0) - pad..=a.0.max(b.0) + pad {
                let (qx, qy) = (px as f32, py as f32);
                let t = (((qx - ax) * dx + (qy - ay) * dy) / l2).clamp(0.0, 1.0);
                let d = (qx - ax - dx * t).hypot(qy - ay - dy * t);
                let cov = (rad + 0.5 - d).clamp(0.0, 1.0);
                if cov <= 0.0 {
                    continue;
                }
                let ts = self.targets(px, py);
                for &tp in ts.as_slice() {
                    if self.tool == Tool::Pattern {
                        let (pc, m) = self.pat_color(tp, st.sec);
                        self.set_cov(tp, pc, cov * m, st);
                    } else {
                        self.set_cov(tp, c, cov, st);
                    }
                }
            }
        }
    }
    fn set_cov(&mut self, t: Pt, c: [u8; 4], cov: f32, s: &mut Stroke) {
        let i = self.idx(t);
        let npx = (self.n * self.n) as usize;
        if s.base.len() != self.img.len() {
            if cov >= 0.5 {
                self.write(t, c);
            }
            return;
        }
        if s.cov.len() != npx {
            s.cov = vec![0.0; npx];
        }
        let best = &mut s.cov[i / 4];
        if cov <= *best {
            return;
        }
        *best = cov;
        let mut q: [u8; 4] = s.base[i..i + 4].try_into().unwrap();
        let out = if c[3] == 0 {
            q[3] = (q[3] as f32 * (1.0 - cov)).round() as u8;
            q
        } else {
            over_px(&mut q, 0, &[c[0], c[1], c[2], (cov * 255.0).round() as u8]);
            q
        };
        self.write(t, out);
    }
    fn put(&mut self, x: i32, y: i32, c: [u8; 4]) {
        self.brush(x, y, Op::Set(c), None);
    }
    fn brush(&mut self, x: i32, y: i32, op: Op, mut st: Option<&mut Stroke>) {
        let fp = self.footprint();
        let npx = (self.n * self.n) as usize;
        if let (Op::Smudge, Some(s)) = (op, st.as_deref_mut()) {
            let mut acc = [0f32; 4];
            for (dx, dy, _, _) in fp.iter() {
                let p = self.get(x + dx, y + dy);
                for k in 0..4 {
                    acc[k] += p[k] as f32;
                }
            }
            for a in acc.iter_mut() {
                *a /= fp.len().max(1) as f32;
            }
            let c = s.carry.get_or_insert(acc);
            for k in 0..4 {
                c[k] += (acc[k] - c[k]) * 0.3;
            }
        }
        let carry = st.as_ref().and_then(|s| s.carry);
        let sec = st.as_ref().is_some_and(|s| s.sec);
        for &(dx, dy, dd, cov) in fp.iter() {
            let ts = self.targets(x + dx, y + dy);
            for &t in ts.as_slice() {
                if let Op::Pattern = op {
                    let (c, m) = self.pat_color(t, sec);
                    match st.as_deref_mut() {
                        Some(s) => self.set_cov(t, c, cov * m, s),
                        None => {
                            if cov * m >= 0.5 {
                                self.write(t, c)
                            }
                        }
                    }
                    continue;
                }
                let i = self.idx(t);
                let p: [u8; 4] = self.img[i..i + 4].try_into().unwrap();
                let out = match op {
                    Op::Set(c) => match st.as_deref_mut() {
                        Some(s) if s.base.len() == self.img.len() => {
                            if s.cov.len() != npx {
                                s.cov = vec![0.0; npx];
                            }
                            let best = &mut s.cov[i / 4];
                            if cov <= *best {
                                continue;
                            }
                            *best = cov;
                            let mut q: [u8; 4] = s.base[i..i + 4].try_into().unwrap();
                            if c[3] == 0 {
                                q[3] = (q[3] as f32 * (1.0 - cov)).round() as u8;
                                q
                            } else {
                                over_px(&mut q, 0, &[c[0], c[1], c[2], (cov * 255.0).round() as u8]);
                                q
                            }
                        }
                        _ => {
                            if cov >= 0.5 {
                                c
                            } else {
                                continue;
                            }
                        }
                    },
                    Op::Dither(c) => {
                        if BAYER[md(t.1, 4) as usize][md(t.0, 4) as usize] < self.dens {
                            c
                        } else {
                            continue;
                        }
                    }
                    Op::Hatch(c) => {
                        if md(t.0 + t.1, self.gap.max(2)) == 0 {
                            c
                        } else {
                            continue;
                        }
                    }
                    Op::Soft(c) => {
                        let a = self.flow * (1.0 - dd).powi(2);
                        if a <= 0.002 {
                            continue;
                        }
                        let mut q = p;
                        over_px(&mut q, 0, &[c[0], c[1], c[2], (a * 255.0).round() as u8]);
                        q
                    }
                    Op::Shade(k) => {
                        if let Some(s) = st.as_deref_mut() {
                            if s.touched.len() != npx {
                                s.touched = vec![false; npx];
                            }
                            if std::mem::replace(&mut s.touched[i / 4], true) {
                                continue;
                            }
                        }
                        let f = |v: u8| {
                            (if k > 0.0 { v as f32 + (255.0 - v as f32) * k } else { v as f32 * (1.0 + k) }).round().clamp(0.0, 255.0) as u8
                        };
                        [f(p[0]), f(p[1]), f(p[2]), p[3]]
                    }
                    Op::Pattern => continue,
                    Op::Smudge => {
                        let Some(c) = carry else { continue };
                        let a = 0.5 * (1.0 - dd * 0.6);
                        let m = |k: usize| (p[k] as f32 + (c[k] - p[k] as f32) * a).round().clamp(0.0, 255.0) as u8;
                        [m(0), m(1), m(2), m(3)]
                    }
                };
                self.write(t, out);
            }
        }
    }
    fn flood(&mut self, x: i32, y: i32, c: [u8; 4]) {
        let n = self.n as i32;
        let (x, y) = self.cell_of(x, y);
        let at = |p: Pt| ((p.1 * n + p.0) * 4) as usize;
        let t: [u8; 4] = self.img[at((x, y))..at((x, y)) + 4].try_into().unwrap();
        if t == c {
            return;
        }
        let mut st = vec![(x, y)];
        while let Some(p) = st.pop() {
            let i = at(p);
            if self.img[i..i + 4] != t {
                continue;
            }
            self.img[i..i + 4].copy_from_slice(&c);
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                st.push(self.cell_of(p.0 + dx, p.1 + dy));
            }
        }
    }
    fn pat_color(&self, t: Pt, sec: bool) -> ([u8; 4], f32) {
        let n = self.n as i32;
        let k = hd::repeats(self.pat, n, self.pat_size);
        let pc = hd::pattern(self.pat, md(t.0, n), md(t.1, n), n, k, self.pat_w);
        let (fg, bg) = if sec { (self.c2, self.c1) } else { (self.c1, self.c2) };
        if self.pat_two {
            let m = |i: usize| (bg[i] as f32 + (fg[i] as f32 - bg[i] as f32) * pc).round() as u8;
            ([m(0), m(1), m(2), 255], 1.0)
        } else {
            ([fg[0], fg[1], fg[2], 255], pc)
        }
    }
    fn flood_pattern(&mut self, x: i32, y: i32, sec: bool) {
        let n = self.n as i32;
        let (x, y) = self.cell_of(x, y);
        let at = |p: Pt| ((p.1 * n + p.0) * 4) as usize;
        let t: [u8; 4] = self.img[at((x, y))..at((x, y)) + 4].try_into().unwrap();
        let mut seen = vec![false; (n * n) as usize];
        let mut region = vec![];
        let mut st = vec![(x, y)];
        while let Some(p) = st.pop() {
            let k = (p.1 * n + p.0) as usize;
            if seen[k] || self.img[at(p)..at(p) + 4] != t {
                continue;
            }
            seen[k] = true;
            region.push(p);
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                st.push(self.cell_of(p.0 + dx, p.1 + dy));
            }
        }
        for p in region {
            let (c, m) = self.pat_color(p, sec);
            let i = at(p);
            let mut q: [u8; 4] = self.img[i..i + 4].try_into().unwrap();
            over_px(&mut q, 0, &[c[0], c[1], c[2], (m * 255.0).round() as u8]);
            self.write(p, q);
        }
    }
    fn blend_raw(&mut self, x: i32, y: i32, c: [u8; 4]) {
        if c[3] == 0 {
            return;
        }
        let ts = self.targets(x, y);
        for &t in ts.as_slice() {
            let i = self.idx(t);
            let mut q: [u8; 4] = self.img[i..i + 4].try_into().unwrap();
            over_px(&mut q, 0, &c);
            self.write(t, q);
        }
    }
    fn stamp_hd(&mut self, x: i32, y: i32, angle: f32, scale: f32, c: [u8; 4]) {
        let size = ((self.st_size as f32 * scale).round() as i32).clamp(2, (self.n as i32).max(8));
        let a = ((angle / 3.0).round() * 3.0) as i32;
        let key = (self.hds, size, a, self.st_flip, self.st_out);
        let r = match self.st_cache.get(&key) {
            Some(r) => r.clone(),
            None => {
                if self.st_cache.len() > 48 {
                    self.st_cache.clear();
                }
                let r = Arc::new(hd::render(self.hds, size, a as f32, self.st_flip, self.st_out));
                self.st_cache.insert(key, r.clone());
                r
            }
        };
        let main = [c[0], c[1], c[2]];
        let other = if main == self.c1 { self.c2 } else { self.c1 };
        for &(dx, dy, cv) in &r.outline {
            self.blend_raw(x + dx, y + dy, [other[0], other[1], other[2], (cv * 255.0).round() as u8]);
        }
        for &(dx, dy, cv, dt) in &r.px {
            let m = |i: usize| (main[i] as f32 + (other[i] as f32 - main[i] as f32) * dt).round() as u8;
            self.blend_raw(x + dx, y + dy, [m(0), m(1), m(2), (cv * 255.0).round() as u8]);
        }
    }
    fn scatter_stamp(&mut self, x: i32, y: i32, c: [u8; 4]) {
        let mut r = || ui::rand01(&mut self.rng) * 2.0 - 1.0;
        let (ra, rs, rx, ry) = (r(), r(), r(), r());
        let a = self.st_angle + ra * self.st_jrot;
        let sc = (1.0 + rs * self.st_jsize).max(0.1);
        let sp = self.st_jpos * self.st_size as f32;
        self.stamp_hd(x + (rx * sp).round() as i32, y + (ry * sp).round() as i32, a, sc, c);
    }
    fn freehand(&self) -> bool {
        !matches!(self.tool, Tool::Fill | Tool::Recolor | Tool::Picker | Tool::Line | Tool::Rect | Tool::Ellipse)
            && (self.tool != Tool::Stamp || (self.hd && self.st_space > 0.0))
    }
    fn recolor(&mut self, x: i32, y: i32, c: [u8; 4]) {
        let t = self.get(x, y);
        if t == c {
            return;
        }
        for p in self.img.chunks_exact_mut(4) {
            if p == t {
                p.copy_from_slice(&c);
            }
        }
    }
    fn apply_at(&mut self, x: i32, y: i32, c: [u8; 4], first: bool) {
        self.apply_stroke(x, y, c, first, None);
    }
    fn apply_stroke(&mut self, x: i32, y: i32, c: [u8; 4], first: bool, st: Option<&mut Stroke>) {
        let sec = st.as_ref().is_some_and(|s| s.sec);
        match self.tool {
            Tool::Pencil | Tool::Line | Tool::Rect | Tool::Ellipse => self.brush(x, y, Op::Set(c), st),
            Tool::Eraser => self.brush(x, y, Op::Set([0; 4]), st),
            Tool::Dither => self.brush(x, y, Op::Dither(c), st),
            Tool::Hatch => self.brush(x, y, Op::Hatch(c), st),
            Tool::Soft => self.brush(x, y, Op::Soft(c), st),
            Tool::Shade => self.brush(x, y, Op::Shade(if sec { -0.18 } else { 0.18 }), st),
            Tool::Smudge => self.brush(x, y, Op::Smudge, st),
            Tool::Spray => {
                let r = (self.size * 3).max(2);
                for _ in 0..r * 2 {
                    let a = ui::rand01(&mut self.rng) * 6.283;
                    let d = ui::rand01(&mut self.rng) * r as f32;
                    self.put_raw((x as f32 + a.cos() * d).round() as i32, (y as f32 + a.sin() * d).round() as i32, c);
                }
            }
            Tool::Pattern => self.brush(x, y, Op::Pattern, st),
            Tool::Stamp if first && self.hd => {
                let a = self.st_angle;
                self.stamp_hd(x, y, a, 1.0, c);
            }
            Tool::Stamp if first => {
                let c2 = [self.c2[0], self.c2[1], self.c2[2], 255];
                for (dx, dy, k) in stamp_pixels(self.stamp, self.srot, self.sflip, self.sscale) {
                    self.put_raw(x + dx, y + dy, if k == 2 { c2 } else { c });
                }
            }
            _ => {}
        }
    }
    fn restore(&mut self, base: &[u8], r: Bb) {
        let n = self.n as usize;
        for y in r[1] as usize..=r[3] as usize {
            let (a, b) = ((y * n + r[0] as usize) * 4, (y * n + r[2] as usize + 1) * 4);
            self.img[a..b].copy_from_slice(&base[a..b]);
        }
        self.dirty = bb_union(self.dirty, Some(r));
    }
    fn transform(&mut self, f: impl Fn(i32, i32, i32) -> (i32, i32)) {
        self.push_undo();
        let n = self.n as i32;
        let mut o = vec![0u8; self.img.len()];
        for y in 0..n {
            for x in 0..n {
                let (sx, sy) = f(x, y, n);
                let a = ((md(sy, n) * n + md(sx, n)) * 4) as usize;
                let b = ((y * n + x) * 4) as usize;
                o[b..b + 4].copy_from_slice(&self.img[a..a + 4]);
            }
        }
        self.img = o;
        self.touch();
    }
    fn resize(&mut self, n: u32) {
        self.push_undo();
        let old = self.n;
        let mut o = vec![0u8; (n * n * 4) as usize];
        for y in 0..n {
            for x in 0..n {
                let (sx, sy) = (x * old / n, y * old / n);
                let a = ((sy * old + sx) * 4) as usize;
                let b = ((y * n + x) * 4) as usize;
                o[b..b + 4].copy_from_slice(&self.img[a..a + 4]);
            }
        }
        self.view.zoom *= old as f32 / n as f32;
        self.n = n;
        self.img = o;
        self.size = self.size.min(self.max_size());
        self.touch();
    }
    fn bake_k(&self) -> i32 {
        let n = self.n as i32;
        let p = self.period();
        let cap = (MAX_OUT / n).max(1);
        let k = (self.bake as i32).max(1);
        let k = (k + p - 1) / p * p;
        if k <= cap {
            k
        } else if cap >= p {
            cap / p * p
        } else {
            cap
        }
    }
    fn bake_size(&self) -> u32 {
        self.n * self.bake_k() as u32
    }
    fn bake_image(&self) -> (u32, Vec<u8>) {
        let n = self.n as i32;
        let k = self.bake_k();
        let sz = n * k;
        let mut out = vec![0u8; (sz * sz * 4) as usize];
        let rb = (n * 4) as usize;
        let szu = sz as usize;
        for j in 0..k {
            for i in 0..k {
                let (x, y) = self.tile_origin(i, j);
                let t = self.tile_t(i, j);
                let px = md(x, sz) as usize;
                if t == (0, false, false) {
                    let a = ((szu - px).min(n as usize)) * 4;
                    for cy in 0..n as usize {
                        let src = &self.img[cy * rb..(cy + 1) * rb];
                        let row = md(y + cy as i32, sz) as usize * szu * 4;
                        out[row + px * 4..row + px * 4 + a].copy_from_slice(&src[..a]);
                        if a < rb {
                            out[row..row + rb - a].copy_from_slice(&src[a..]);
                        }
                    }
                } else {
                    for v in 0..n {
                        let row = md(y + v, sz) as usize * szu;
                        for u in 0..n {
                            let (cx, cy) = tsrc(t, u, v, n);
                            let s = ((cy * n + cx) * 4) as usize;
                            let o = (row + md(x + u, sz) as usize) * 4;
                            out[o..o + 4].copy_from_slice(&self.img[s..s + 4]);
                        }
                    }
                }
            }
        }
        (sz as u32, out)
    }
    fn set_color(&mut self, n: u8, c: [u8; 3]) {
        if n == 1 { self.c1 = c } else { self.c2 = c }
    }
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct DesignState {
    cell: u32,
    sym: usize,
    kal: i32,
    grid: bool,
    layout: u32,
    c1: [u8; 3],
    c2: [u8; 3],
    palette: Vec<[u8; 3]>,
    name: String,
    bake: u32,
    linked: Option<u32>,
    stamp: usize,
    tool: Option<String>,
    size: Option<i32>,
    aa: Option<bool>,
    round: Option<bool>,
    filled: Option<bool>,
    flow: Option<f32>,
    dens: Option<i32>,
    gap: Option<i32>,
    srot: Option<u32>,
    sflip: Option<bool>,
    sscale: Option<i32>,
    pal: Option<usize>,
    vary: Option<u32>,
    seed: Option<u32>,
    show_out: Option<bool>,
    custom: Vec<(String, Vec<[u8; 3]>)>,
    hd: Option<bool>,
    hds: Option<usize>,
    st: Option<(i32, f32, bool, i32, f32, f32, f32, f32)>,
    pat: Option<(usize, i32, f32, bool, bool)>,
    stab: Option<f32>,
}
#[derive(Serialize, Deserialize, Default)]
struct GenSaved {
    sel: usize,
    size: u32,
    tiles: u32,
    layout: u32,
    rot: f32,
    pvals: HashMap<String, Vals>,
    fvals: HashMap<String, Vals>,
    name: String,
    linked: Option<u32>,
    src: Option<u32>,
    auto_update: bool,
}
#[derive(Serialize, Deserialize)]
struct State {
    mode: Mode,
    design: DesignState,
    genr: GenSaved,
    quick_d: Option<QuickOpts>,
    quick_g: Option<QuickOpts>,
    flip: Option<FlipSettings>,
}

struct GenState {
    sel: usize,
    size: u32,
    tiles: u32,
    layout: u32,
    rot: f32,
    pvals: Vec<Vals>,
    fvals: Vec<Vals>,
    name: String,
    linked: Option<u32>,
    src: Option<u32>,
    auto_update: bool,
    res: Option<LabTex>,
    dirty: bool,
    ms: f32,
}

#[derive(Serialize, Deserialize)]
struct GenLook {
    sel: usize,
    size: u32,
    tiles: u32,
    layout: u32,
    rot: f32,
    pvals: Vec<Vals>,
    fvals: Vec<Vals>,
    src: Option<u32>,
}

struct PatternsTab {
    gpu: Gpu,
    rs: egui_wgpu::RenderState,
    lab: Arc<Lab>,
    mode: Mode,
    d: Design,
    g: GenState,
    thumbs: Thumbs,
    anim_d: AnimPanel,
    anim_g: AnimPanel,
    sgpu: SharedGpu,
    pv_gen: Preview,
    status: String,
    rng: u64,
    cube: CubePreview,
    cube_on: bool,
    cube_o: CubeOpts,
    gundo: Vec<String>,
    gredo: Vec<String>,
    gseen: Option<String>,
}
fn run_filter(lab: &Lab, f: &FilterDef, v: &Vals, src: &LabTex) -> LabTex {
    let (dw, dh) = match f.kind {
        defs::F_MIRROR => (src.w * 2, src.h * 2),
        defs::F_TRANSFORM if v.p[0].round() as i32 == 2 => (src.h, src.w),
        _ => (src.w, src.h),
    };
    let pal: Vec<[u8; 3]> = if f.kind == defs::F_PALETTE {
        defs::PALETTES[(v.p[0].round() as usize).min(defs::PALETTES.len() - 1)].1.iter().map(|h| defs::hex_rgb(h)).collect()
    } else {
        vec![]
    };
    let seed = if f.kind == defs::F_NOISE { v.p[1] as u32 } else { 0 };
    if f.kind == defs::F_BLUR_H {
        let a = LabTex::new(&lab.gpu, dw, dh);
        lab.filter(defs::F_BLUR_H, &v.p, &v.c, &pal, 0, src, &a);
        let b = LabTex::new(&lab.gpu, dw, dh);
        lab.filter(defs::F_BLUR_V, &v.p, &v.c, &pal, 0, &a, &b);
        return b;
    }
    let d = LabTex::new(&lab.gpu, dw, dh);
    lab.filter(f.kind, &v.p, &v.c, &pal, seed, src, &d);
    d
}

impl PatternsTab {
    fn gen_look(&self) -> String {
        let g = &self.g;
        serde_json::to_string(&GenLook {
            sel: g.sel,
            size: g.size,
            tiles: g.tiles,
            layout: g.layout,
            rot: g.rot,
            pvals: g.pvals.clone(),
            fvals: g.fvals.clone(),
            src: g.src,
        })
        .unwrap_or_default()
    }
    fn gen_remember(&mut self) {
        let now = self.gen_look();
        if self.gseen.as_ref() == Some(&now) {
            return;
        }
        if let Some(was) = self.gseen.replace(now) {
            self.gundo.push(was);
            if self.gundo.len() > 100 {
                self.gundo.remove(0);
            }
            self.gredo.clear();
        }
    }
    fn gen_history(&mut self, redo: bool) {
        self.gen_remember();
        let Some(next) = (if redo { self.gredo.pop() } else { self.gundo.pop() }) else { return };
        let Ok(look) = serde_json::from_str::<GenLook>(&next) else { return };
        let now = self.gen_look();
        if redo {
            self.gundo.push(now);
        } else {
            self.gredo.push(now);
        }
        let g = &mut self.g;
        g.sel = look.sel;
        g.size = look.size;
        g.tiles = look.tiles;
        g.layout = look.layout;
        g.rot = look.rot;
        g.pvals = look.pvals;
        g.fvals = look.fvals;
        g.src = look.src;
        g.dirty = true;
        self.gseen = Some(next);
    }
    fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Self {
        let g = GenState {
            sel: 0,
            size: 256,
            tiles: 2,
            layout: 0,
            rot: 0.0,
            pvals: defs::PATTERNS.iter().map(|d| Vals::new(d.params, d.colors)).collect(),
            fvals: defs::FILTERS.iter().map(|f| Vals::new(f.params, f.colors)).collect(),
            name: "stripes".into(),
            linked: None,
            src: None,
            auto_update: true,
            res: None,
            dirty: true,
            ms: 0.0,
        };
        Self {
            gpu: gpu.clone(),
            rs: rs.clone(),
            lab: Lab::global(gpu),
            mode: Mode::Design,
            d: Design::new(),
            g,
            thumbs: Thumbs::default(),
            anim_d: AnimPanel::default(),
            anim_g: AnimPanel::default(),
            sgpu: SharedGpu::default(),
            pv_gen: Preview::default(),
            status: String::new(),
            rng: ui::seed_from_time(),
            cube: CubePreview::default(),
            cube_on: false,
            cube_o: CubeOpts::default(),
            gundo: vec![],
            gredo: vec![],
            gseen: None,
        }
    }
    fn np(&self) -> usize {
        defs::PATTERNS.len()
    }
    fn sync_cell_tex(&mut self) {
        let d = &mut self.d;
        if d.tex.as_ref().map_or(true, |t| t.w != d.n) {
            let t = LabTex::new(&self.gpu, d.n, d.n);
            let mut r = self.rs.renderer.write();
            for old in [d.tex_id.take(), d.tex_lin.take()].into_iter().flatten() {
                r.free_texture(&old);
            }
            d.tex_id = Some(r.register_native_texture(&self.gpu.device, &t.view, eframe::wgpu::FilterMode::Nearest));
            d.tex_lin = Some(r.register_native_texture(&self.gpu.device, &t.view, eframe::wgpu::FilterMode::Linear));
            d.tex = Some(t);
            d.touch();
        }
        if let Some(b) = d.dirty.take() {
            d.tex.as_ref().unwrap().upload_rect(
                &self.gpu,
                &d.img,
                b[0] as u32,
                b[1] as u32,
                (b[2] - b[0] + 1) as u32,
                (b[3] - b[1] + 1) as u32,
            );
            d.rev = d.rev.wrapping_add(1);
        }
        if d.baked_rev != d.rev && d.stroke.is_none() {
            let (n, px) = d.bake_image();
            match &d.bake_tex {
                Some(t) if t.w == n => t.upload(&self.gpu, &px),
                _ => d.bake_tex = Some(LabTex::from_rgba(&self.gpu, n, n, &px)),
            }
            d.baked_rev = d.rev;
        }
    }
    fn gen_render(&mut self, cx: &mut TabCtx) {
        let t0 = std::time::Instant::now();
        let np = self.np();
        let g = &mut self.g;
        if g.sel < np {
            let d = &defs::PATTERNS[g.sel];
            let _ = d;
            let v = &g.pvals[g.sel];
            if g.res.as_ref().map_or(true, |r| r.w != g.size || r.h != g.size) {
                g.res = Some(LabTex::new(&self.gpu, g.size, g.size));
            }
            self.lab.render_gen(Family::Pat, g.sel as u32, 0, &v.p, &v.c, g.res.as_ref().unwrap());
        } else {
            let f = &defs::FILTERS[g.sel - np];
            g.res = g.src.and_then(|id| self.sgpu.get(&self.lab, cx, id)).map(|s| run_filter(&self.lab, f, &g.fvals[g.sel - np], &s));
        }
        self.lab.sync();
        g.ms = t0.elapsed().as_secs_f32() * 1000.0;
        g.dirty = false;
    }
    fn publish_gen(&mut self, cx: &mut TabCtx, create: bool) {
        let Some(t) = &self.g.res else {
            self.status = "Nothing to publish yet (filters need a source texture)".into();
            return;
        };
        let (w, h) = (t.w, t.h);
        let rgba = t.read(&self.gpu);
        match (create, self.g.linked.filter(|id| cx.shared.texture(*id).is_some())) {
            (false, Some(id)) => {
                cx.shared.update_texture(id, w, h, rgba);
                self.status = format!("Updated shared texture #{id}");
            }
            _ => {
                let id = cx.shared.add_texture(if self.g.name.trim().is_empty() { "pattern" } else { self.g.name.trim() }, w, h, rgba);
                self.g.linked = Some(id);
                self.anim_g.apply_to(id);
                self.status = format!("Created \"{}\" ({w}x{h})", cx.shared.texture(id).map_or("", |t| t.name.as_str()));
            }
        }
    }
    fn publish_design(&mut self, cx: &mut TabCtx, create: bool) {
        let (n, px) = self.d.bake_image();
        match (create, self.d.linked.filter(|id| cx.shared.texture(*id).is_some())) {
            (false, Some(id)) => {
                cx.shared.update_texture(id, n, n, px);
                self.status = format!("Replaced texture #{id}");
            }
            _ => {
                let id = cx.shared.add_texture(if self.d.name.trim().is_empty() { "pattern" } else { self.d.name.trim() }, n, n, px);
                self.d.linked = Some(id);
                self.anim_d.apply_to(id);
                self.status = format!("Created \"{}\" ({n}px, tiles seamlessly)", cx.shared.texture(id).map_or("", |t| t.name.as_str()));
            }
        }
    }

    fn design_keys(&mut self, ctx: &egui::Context) {
        use egui::Key as K;
        if ctx.text_edit_focused() {
            return;
        }
        let d = &mut self.d;
        let ev = ctx.input(|i| i.events.clone());
        for e in &ev {
            let egui::Event::Key { key, pressed, repeat, modifiers, .. } = e else { continue };
            if !*pressed {
                if *key == K::I {
                    if let Some((t, at, used)) = d.spring.take() {
                        if used || at.elapsed() > SPRING {
                            d.tool = t;
                        }
                    }
                }
                continue;
            }
            if modifiers.command {
                match key {
                    K::Z => {
                        if modifiers.shift {
                            d.do_redo()
                        } else {
                            d.do_undo()
                        }
                    }
                    K::Y => d.do_redo(),
                    _ => {}
                }
                continue;
            }
            if modifiers.alt {
                continue;
            }
            match key {
                K::OpenBracket if d.tool == Tool::Stamp && d.hd => d.st_size = (d.st_size - (d.st_size / 8).max(1)).max(4),
                K::CloseBracket if d.tool == Tool::Stamp && d.hd => {
                    d.st_size = (d.st_size + (d.st_size / 8).max(1)).min((d.n as i32).max(8))
                }
                K::OpenBracket => d.size = (d.size - (d.size / 8).max(1)).max(1),
                K::CloseBracket => d.size = (d.size + (d.size / 8).max(1)).min(d.max_size()),
                _ if *repeat => {}
                K::F => d.view.request_fit(),
                K::X => std::mem::swap(&mut d.c1, &mut d.c2),
                K::H => d.grid = !d.grid,
                K::I => {
                    if d.tool != Tool::Picker && d.spring.is_none() {
                        d.spring = Some((d.tool, std::time::Instant::now(), false));
                    }
                    d.tool = Tool::Picker;
                }
                k => {
                    if let Some(t) = TOOLS.iter().find(|t| k.name().eq_ignore_ascii_case(&t.2.to_string())) {
                        d.tool = t.0;
                        d.spring = None;
                    }
                }
            }
        }
    }
    fn design_ui(&mut self, ui: &mut egui::Ui) {
        self.sync_cell_tex();
        self.design_keys(&ui.ctx().clone());
        if self.anim_d.target != self.d.linked {
            self.anim_d.set_target(self.d.linked);
        }
        let w = ui.available_width();
        egui::Panel::left("pd_left").default_size((w * 0.18).clamp(200.0, 250.0)).size_range(180.0..=320.0).frame(theme::card()).show(ui, |ui| theme::fixed_panel(ui, |ui| { egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let d = &mut self.d;
            let w = ((ui.available_width() - 3.0 * ui.spacing().item_spacing.x) / 4.0).floor().max(40.0);
            for (g, tools) in TOOL_GROUPS { theme::section(ui, g);
                ui.horizontal_wrapped(|ui| { for t in tools.iter() { let (_, l, k, tip) = tool_info(*t); if ui.add_sized([w, 24.0], crate::theme::kit::Button::selectable(d.tool == *t, *l)).on_hover_text(format!("{tip}  [{k}]")).clicked() { d.tool = *t; d.spring = None; } } }); }
            if d.st_icons.len() != hd::HD.len() { let ctx = ui.ctx().clone(); d.st_icons = (0..hd::HD.len()).map(|i| shape_icon(&ctx, i)).collect(); }
            let t = d.tool; let sized = !matches!(t, Tool::Fill | Tool::Recolor | Tool::Picker | Tool::Stamp); let set_op = matches!(t, Tool::Pencil | Tool::Eraser | Tool::Line | Tool::Rect | Tool::Ellipse);
            ui.add_space(4.0); ui.separator();
            theme::section(ui, &format!("{} options", tool_info(t).1));
            if sized { let mx = d.max_size(); ui.horizontal_wrapped(|ui| { ui.label("size"); ui.add(theme::drag_value(&mut d.size).range(1..=mx)).on_hover_text(format!("[ and ] change it while drawing (up to {mx} px for this cell)")); if t != Tool::Spray { crate::forge_ui::toggle(ui, &mut d.round, "round", ""); } }); }
            if set_op { crate::forge_ui::toggle(ui, &mut d.aa, "anti-alias", "Smooth brush and shape edges. Off = hard pixels for pixel art"); }
            if matches!(t, Tool::Rect | Tool::Ellipse) { crate::forge_ui::toggle(ui, &mut d.filled, "filled (or hold Shift)", ""); }
            match t {
                Tool::Dither => { ui.add(theme::slider(&mut d.dens, 1..=15).text("density")); } Tool::Hatch => { ui.add(theme::slider(&mut d.gap, 2..=16).text("spacing")); } Tool::Soft => { ui.add(theme::slider(&mut d.flow, 0.05..=1.0).text("flow")); }
                Tool::Stamp => {
                    ui.horizontal_wrapped(|ui| { if crate::theme::kit::selectable_label(ui, d.hd, "HD shapes").on_hover_text("Smooth vector shapes at any size and angle").clicked() { d.hd = true; } if crate::theme::kit::selectable_label(ui, !d.hd, "Pixel stamps").on_hover_text("The small pixel-art motifs").clicked() { d.hd = false; } });
                    if d.hd {
                        ui.horizontal_wrapped(|ui| { ui.spacing_mut().item_spacing = egui::vec2(2.0, 2.0); for (i, tex) in d.st_icons.iter().enumerate() {
                            if ui.add(crate::theme::kit::Button::image(egui::Image::new(tex).fit_to_exact_size(egui::vec2(24.0, 24.0))).selected(d.hds == i)).on_hover_text(hd::HD[i].0).clicked() { d.hds = i; } } });
                        ui.label(egui::RichText::new(hd::HD[d.hds].0).strong());
                        let mx = (d.n as i32).max(8); ui.horizontal_wrapped(|ui| { ui.label("size"); ui.add(theme::drag_value(&mut d.st_size).range(4..=mx).suffix(" px")).on_hover_text("[ and ] work too"); crate::forge_ui::toggle(ui, &mut d.st_flip, "mirror", ""); });
                        ui.horizontal_wrapped(|ui| { ui.add(theme::slider(&mut d.st_angle, -180.0..=180.0).suffix(" deg").text("turn")); if crate::theme::small(ui, "+90").clicked() { d.st_angle = (d.st_angle + 90.0 + 180.0).rem_euclid(360.0) - 180.0; } });
                        ui.add(theme::slider(&mut d.st_out, 0..=16).suffix(" px").text("outline")).on_hover_text("Ring around the shape in the other color");
                        ui.separator(); ui.label(egui::RichText::new("Drag to scatter").small().weak());
                        ui.add(theme::slider(&mut d.st_space, 0.0..=3.0).text("spacing")).on_hover_text("0 = one stamp per click. Otherwise one stamp every (spacing x size) px along the drag");
                        if d.st_space > 0.0 { ui.add(theme::slider(&mut d.st_jrot, 0.0..=180.0).suffix(" deg").text("random turn")); ui.add(theme::slider(&mut d.st_jsize, 0.0..=0.8).text("random size")); ui.add(theme::slider(&mut d.st_jpos, 0.0..=1.5).text("spread")); }
                        ui::hint(ui, "Left click: primary with secondary details / outline. Right click: the other way round.");
                    } else {
                        ui.horizontal_wrapped(|ui| { for (i, s) in defs::STAMPS.iter().enumerate() { if crate::theme::kit::selectable_label(ui, d.stamp == i, s.0).clicked() { d.stamp = i; } } });
                        ui.horizontal_wrapped(|ui| { if crate::theme::btn(ui, "Rotate").clicked() { d.srot = (d.srot + 1) % 4; } crate::forge_ui::toggle(ui, &mut d.sflip, "flip", ""); ui.label("scale"); ui.add(theme::drag_value(&mut d.sscale).range(1..=6).prefix("x")); });
                        ui::hint(ui, &format!("rot {} deg - uses primary + secondary (accent) colors", d.srot * 90));
                    }
                }
                Tool::Pattern => { pattern_ui(ui, d); }
                Tool::Fill => { crate::forge_ui::toggle(ui, &mut d.fill_pat, "fill with a pattern", ""); if d.fill_pat { pattern_ui(ui, d); } ui::hint(ui, "Fills the connected area of one color; continues across tile edges the way the tiles repeat."); }
                Tool::Recolor => ui::hint(ui, "Swaps every pixel of the clicked color for the primary (right mouse: secondary)."),
                Tool::Picker => ui::hint(ui, "Left click: primary - right click: secondary. Hold Alt or I to pick with any tool."),
                _ => {}
            }
            if d.freehand() { ui.add(theme::slider(&mut d.stab, 0.0..=1.0).custom_formatter(|v, _| format!("{:.0}%", v * 100.0)).text("stabilizer")).on_hover_text("Smooths shaky strokes: the brush follows the pointer on a string and only moves once it is pulled taut. Higher = smoother, more lag"); }
            ui::hint(ui, "Right mouse: secondary color · hold Alt: pick · [ ] size · X swap");
        }); }));
        egui::Panel::right("pd_right").default_size((w * 0.23).clamp(250.0, 320.0)).size_range(230.0..=400.0).frame(theme::card()).show(ui, |ui| theme::fixed_panel(ui, |ui| { egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let d = &mut self.d;
            theme::section(ui, "Colors");
            ui.horizontal_wrapped(|ui| { ui.label("primary"); crate::theme::kit::color_edit_button_srgb(ui, &mut d.c1); ui.label("secondary"); crate::theme::kit::color_edit_button_srgb(ui, &mut d.c2); if crate::theme::btn(ui, "swap").on_hover_text("[X]").clicked() { std::mem::swap(&mut d.c1, &mut d.c2); } });
            palette_menus(ui, d);
            let mut pick: Option<(u8, [u8; 3])> = None; let mut rm = None;
            ui.horizontal_wrapped(|ui| { for (i, c) in d.palette.iter().enumerate() { let (r, resp) = crate::theme::kit::hand_drawn(ui, egui::vec2(20.0, 20.0), egui::Sense::click(), "Palette colour"); ui.painter().rect_filled(r, 2.0, egui::Color32::from_rgb(c[0], c[1], c[2]));
                if resp.clicked() { if ui.input(|i| i.modifiers.shift) { rm = Some(i); } else { pick = Some((1, *c)); } } if resp.secondary_clicked() { pick = Some((2, *c)); } } });
            if let Some(i) = rm { d.palette.remove(i); } if let Some((n, c)) = pick { d.set_color(n, c); }
            ui.horizontal_wrapped(|ui| { if crate::theme::btn(ui, "+ Primary").clicked() && !d.palette.contains(&d.c1) { d.palette.push(d.c1); } if crate::theme::btn(ui, "Clear").clicked() { d.palette.clear(); } });
            ui.horizontal_wrapped(|ui| { ui.add(crate::theme::kit::TextEdit::singleline(&mut d.pal_name).hint_text("name").desired_width(110.0));
                if ui.add_enabled(!d.palette.is_empty(), crate::theme::kit::Button::new("Save palette")).on_disabled_hover_text("Add colours to the palette first").on_hover_text("Keep these colors under 'Your palettes' (saved with the project)").clicked() {
                    let nm = if d.pal_name.trim().is_empty() { format!("Palette {}", d.custom.len() + 1) } else { d.pal_name.trim().to_string() }; d.custom.retain(|c| c.0 != nm); d.custom.push((nm, d.palette.clone())); d.pal_name.clear(); } });
            theme::section(ui, "Tile");
            ui.horizontal_wrapped(|ui| {
                ui.label("size"); let mut n = d.n; crate::theme::kit::ComboBox::from_id_salt("pd_cell").selected_text(format!("{n} px")).width(80.0).show_ui(ui, |ui| { for s in CELLS { crate::theme::kit::selectable_value(ui, &mut n, *s, format!("{s} px")); } }).response.on_hover_text("The one tile you paint; the canvas and the export repeat it"); if n != d.n { d.resize(n); }
                crate::theme::kit::menu_button(ui, "Edit tile", |ui| {
                    if crate::ui::menu::item(ui, "wrap", "Shift by half").on_hover_text("Moves the tile seams to the middle so you can paint over them").clicked() { d.transform(|x, y, n| (x + n / 2, y + n / 2)); ui.close(); }
                    if crate::ui::menu::item(ui, "mirror", "Flip left-right").clicked() { d.transform(|x, y, n| (n - 1 - x, y)); ui.close(); } if crate::ui::menu::item(ui, "mirror", "Flip top-bottom").clicked() { d.transform(|x, y, n| (x, n - 1 - y)); ui.close(); }
                    if crate::ui::menu::item(ui, "rotate", "Rotate 90 deg").clicked() { d.transform(|x, y, n| (y, n - 1 - x)); ui.close(); }
                    ui.separator();
                    if crate::ui::menu::item(ui, "bucket", "Fill with secondary").clicked() { d.push_undo(); d.img = Design::blank(d.n, d.c2); d.touch(); ui.close(); } if crate::ui::menu::item(ui, "eraser", "Clear to transparent").clicked() { d.push_undo(); d.img = vec![0; d.img.len()]; d.touch(); ui.close(); }
                });
            });
            if d.n >= 1024 { ui::hint(ui, &format!("Large cell: each undo step keeps a {} MB copy and big brushes get slower.", d.n as u64 * d.n as u64 * 4 >> 20)); }
            ui.horizontal_wrapped(|ui| { ui.label("symmetry"); crate::theme::kit::ComboBox::from_id_salt("pd_sym").selected_text(SYMS[d.sym].1).width(150.0).show_ui(ui, |ui| { for (i, s) in SYMS.iter().enumerate() { crate::theme::kit::selectable_value(ui, &mut d.sym, i, s.1); } }); })
                .response.on_hover_text("Every stroke is mirrored / rotated inside the tile");
            if SYMS[d.sym].0.starts_with("kal") { ui.horizontal_wrapped(|ui| { ui.label("folds"); ui.add(theme::drag_value(&mut d.kal).range(2..=12)); }); }
            let (lay, vary) = (d.layout, d.vary);
            ui.horizontal_wrapped(|ui| { ui.label("layout"); crate::theme::kit::ComboBox::from_id_salt("pd_layout").selected_text(D_LAYOUTS[d.layout as usize].0).width(150.0).show_ui(ui, |ui| { for (i, s) in D_LAYOUTS.iter().enumerate() { crate::theme::kit::selectable_value(ui, &mut d.layout, i as u32, s.0); } }); })
                .response.on_hover_text("How tiles sit next to each other: a straight grid, or every other row / column shifted by a half, third or quarter tile");
            ui.horizontal_wrapped(|ui| { ui.label("neighbours"); crate::theme::kit::ComboBox::from_id_salt("pd_vary").selected_text(VARY[d.vary as usize].0).width(150.0).show_ui(ui, |ui| { for (i, v) in VARY.iter().enumerate() { crate::theme::kit::selectable_value(ui, &mut d.vary, i as u32, v.0).on_hover_text(v.1); } }); })
                .response.on_hover_text(VARY[d.vary as usize].1);
            if d.vary >= 3 { ui.horizontal_wrapped(|ui| { if crate::theme::btn(ui, "Reroll").on_hover_text("Another random arrangement").clicked() { d.seed = d.seed.wrapping_add(1).max(1); d.rebake(); } ui.weak(format!("seed {}", d.seed)); }); }
            if d.layout != lay || d.vary != vary { d.rebake(); }
            ui.add_space(6.0);
            ui::section(ui, "Animation", false, |ui| { anim_ui(ui, &mut self.anim_d); });
        }); }));
        egui::CentralPanel::default().frame(stage_frame()).show(ui, |ui| {
            let n = self.d.n;
            let info = format!("{n} × {n} tile · {} · zoom {:.1}×", SYMS[self.d.sym].1, self.d.view.zoom);
            view_bar(
                ui,
                |ui| {
                    if ui
                        .add(crate::theme::kit::Button::new("Recentre").min_size(egui::vec2(0.0, 24.0)))
                        .on_hover_text("Fit the tile in view (F)")
                        .clicked()
                    {
                        self.d.view.request_fit();
                    }
                    toggle(ui, &mut self.d.grid, "Grid", "Pixel grid and tile edges (H)");
                    toggle(ui, &mut self.d.show_out, "Export area", "Outline the area the exported texture covers");
                    toggle(ui, &mut self.cube_on, "3D cube", "Show the tiled texture on a cube");
                },
                &info,
            );
            let av = ui.available_size();
            let on = self.cube_on;
            let cw = if on { (av.x * 0.3).clamp(180.0, 300.0) } else { 0.0 };
            let mut cube = std::mem::take(&mut self.cube);
            let (rs, lab, mut o) = (self.rs.clone(), self.lab.clone(), self.cube_o);
            let (graph, at) = (self.anim_d.graph.clone(), self.anim_d.t);
            ui.horizontal_top(|ui| {
                self.canvas(ui, egui::vec2(av.x - if on { cw + 12.0 } else { 0.0 }, av.y));
                if on {
                    if let Some(t) = self.d.bake_tex.as_ref().or(self.d.tex.as_ref()) {
                        ui.add_space(12.0);
                        ui.vertical(|ui| {
                            ui.add_space(((av.y - cw - 60.0) / 2.0).max(0.0));
                            cube.column(ui, &rs, &lab, t, graph.as_ref(), at, &mut o, cw);
                        });
                    }
                }
            });
            self.cube = cube;
            self.cube_o = o;
        });
        anim_tick(ui, &mut self.anim_d);
    }
    fn design_export(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        let d = &mut self.d;
        theme::section(ui, "Size");
        let cap = (MAX_OUT / d.n as i32).max(1) as u32;
        let mut b = d.bake.min(cap);
        ui.horizontal_wrapped(|ui| {
            for px in [256u32, 512, 1024, 2048, 4096] {
                if px < d.n || px > MAX_OUT as u32 {
                    continue;
                }
                if crate::theme::kit::selectable_label(ui, d.bake_size() == px, format!("{px}"))
                    .on_hover_text(format!("{} tiles of {} px across", px / d.n, d.n))
                    .clicked()
                {
                    b = (px / d.n).max(1);
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label("tiles across");
            ui.add(theme::drag_value(&mut b).range(1..=cap).speed(0.2))
                .on_hover_text("How many tiles the texture holds per side (it always tiles seamlessly)");
        });
        if b != d.bake {
            d.bake = b;
            d.rebake();
        }
        let k = d.bake_k();
        ui::hint(
            ui,
            &format!(
                "{0} × {0} px, {1} × {1} tiles{2}",
                d.bake_size(),
                k,
                if k as u32 != d.bake { format!(" (rounded to {k} so the layout repeats cleanly)") } else { String::new() }
            ),
        );
        theme::section(ui, "Image");
        if crate::theme::btn(ui, "PNG image…").on_hover_text("Save the texture as a picture").clicked() {
            let (n, px) = self.d.bake_image();
            ui::save_png(n, n, &px, &ui::slug(&self.d.name));
            ui.close();
        }
        let linked = self.d.linked.and_then(|id| cx.shared.texture(id).map(|t| t.name.clone()));
        let (c, u) = project_items(ui, linked.as_deref(), None);
        if c {
            self.publish_design(cx, true);
            ui.close();
        }
        if u {
            self.publish_design(cx, false);
            ui.close();
        }
        self.sync_cell_tex();
        let nm = self.d.name.clone();
        let src = self.d.bake_tex.as_ref();
        anim_export(ui, &mut self.anim_d, cx, &self.lab, src, &nm);
    }
    fn canvas(&mut self, ui: &mut egui::Ui, size: egui::Vec2) {
        use egui::{Rect, pos2, vec2};
        let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        crate::wallpaper::exclude(rect);
        let d = &mut self.d;
        let n = d.n as i32;
        let nf = n as f32;
        let min_z = (6.0 / nf).max(0.05);
        d.view.min = min_z;
        if d.view.fit_pending {
            d.view.fit(rect, vec2(nf * 2.5, nf * 2.5), 0.0);
            d.view.zoom = d.view.zoom.min(48.0);
        }
        let over = resp.hovered() || resp.dragged();
        let mods = ui.input(|i| i.modifiers);
        let panning = d.view.input(ui, &resp, rect);
        let z = d.view.zoom;
        let origin = d.view.origin(rect, vec2(nf, nf));
        let ts = nf * z;
        let cs = 24.0;
        let (c0, c1) = (crate::theme::CONTROL, crate::theme::SELECTED);
        let (gx0, gy0) = (((rect.min.x - origin.x) / cs).floor() as i32, ((rect.min.y - origin.y) / cs).floor() as i32);
        for j in gy0..=gy0 + (rect.height() / cs) as i32 + 1 {
            for i in gx0..=gx0 + (rect.width() / cs) as i32 + 1 {
                painter.rect_filled(
                    Rect::from_min_size(origin + vec2(i as f32 * cs, j as f32 * cs), vec2(cs, cs)),
                    0.0,
                    if (i + j) & 1 == 0 { c0 } else { c1 },
                );
            }
        }
        let (i0, j0) = (((rect.min.x - origin.x) / ts).floor() as i32 - 1, ((rect.min.y - origin.y) / ts).floor() as i32 - 1);
        let (i1, j1) = (((rect.max.x - origin.x) / ts).ceil() as i32, ((rect.max.y - origin.y) / ts).ceil() as i32);
        let (i0, j0) = (i0 - 1, j0 - 1);
        let tile = |i: i32, j: i32| {
            let o = d.tile_origin(i, j);
            Rect::from_min_size(origin + vec2(o.0 as f32, o.1 as f32) * z, vec2(ts, ts))
        };
        if let Some(id) = if z < 1.0 { d.tex_lin } else { d.tex_id } {
            if ((i1 - i0 + 1) * (j1 - j0 + 1)) < 60000 {
                let mut mesh = egui::Mesh::with_texture(id);
                for j in j0..=j1 {
                    for i in i0..=i1 {
                        let r = tile(i, j);
                        if !r.intersects(rect) {
                            continue;
                        }
                        let t = d.tile_t(i, j);
                        let b = mesh.vertices.len() as u32;
                        for (p, (u, v)) in [
                            (r.left_top(), (0.0, 0.0)),
                            (r.right_top(), (1.0, 0.0)),
                            (r.right_bottom(), (1.0, 1.0)),
                            (r.left_bottom(), (0.0, 1.0)),
                        ] {
                            let (su, sv) = tuv(t, u, v);
                            mesh.vertices.push(egui::epaint::Vertex { pos: p, uv: pos2(su, sv), color: crate::theme::NO_TINT });
                        }
                        mesh.indices.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
                    }
                }
                painter.add(egui::Shape::mesh(mesh));
            }
        }
        if d.grid {
            if z >= 6.0 {
                let st = egui::Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 18));
                let (x0, x1) = (((rect.min.x - origin.x) / z).floor() as i32, ((rect.max.x - origin.x) / z).ceil() as i32);
                for x in x0..=x1 {
                    let sx = origin.x + x as f32 * z;
                    painter.line_segment([pos2(sx, rect.min.y), pos2(sx, rect.max.y)], st);
                }
                let (y0, y1) = (((rect.min.y - origin.y) / z).floor() as i32, ((rect.max.y - origin.y) / z).ceil() as i32);
                for y in y0..=y1 {
                    let sy = origin.y + y as f32 * z;
                    painter.line_segment([pos2(rect.min.x, sy), pos2(rect.max.x, sy)], st);
                }
            }
            if ts >= 24.0 {
                let st = egui::Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 40));
                for j in j0..=j1 {
                    for i in i0..=i1 {
                        painter.rect_stroke(tile(i, j), 0.0, st, egui::StrokeKind::Inside);
                    }
                }
            }
        }
        let home = tile(0, 0);
        let g = egui::Stroke::new(1.0, crate::theme::a(crate::theme::WARNING, 150));
        let s = SYMS[d.sym].0;
        let (mx, my) = (home.center().x, home.center().y);
        if ["mx", "pmm", "p4m"].contains(&s) {
            painter.line_segment([pos2(mx, home.top()), pos2(mx, home.bottom())], g);
        }
        if ["my", "pmm", "p4m"].contains(&s) {
            painter.line_segment([pos2(home.left(), my), pos2(home.right(), my)], g);
        }
        if ["diag", "p4m"].contains(&s) {
            painter.line_segment([home.left_top(), home.right_bottom()], g);
        }
        if s.starts_with("kal") || s.starts_with("p4") {
            painter.circle_stroke(home.center(), 3.0, g);
        }
        painter.rect_stroke(home, 0.0, egui::Stroke::new(1.5, crate::theme::ACCENT.gamma_multiply(0.8)), egui::StrokeKind::Outside);
        if d.show_out {
            let k = d.bake_k();
            let out = Rect::from_min_size(origin, vec2((k * n) as f32 * z, (k * n) as f32 * z));
            let c = crate::theme::GROUP_6;
            painter.rect_stroke(out, 0.0, egui::Stroke::new(1.5, c), egui::StrokeKind::Outside);
            painter.text(
                out.left_top() + vec2(0.0, -4.0),
                egui::Align2::LEFT_BOTTOM,
                format!("output {0} x {0} px  ({1} x {1} tiles)", k * n, k),
                egui::FontId::proportional(crate::theme::text::SMALL),
                c,
            );
        }
        let cell = |p: egui::Pos2| ((((p.x - origin.x) / z).floor()) as i32, (((p.y - origin.y) / z).floor()) as i32);
        let ptr = resp.hover_pos().or(resp.interact_pointer_pos()).filter(|p| rect.contains(*p));
        let hover = ptr.map(cell);
        d.mouse = hover;
        let fpos = ptr.map(|p| ((p.x - origin.x) / z, (p.y - origin.y) / z));
        let stab_on = d.stab > 0.0 && d.freehand() && d.stroke.as_ref().is_some_and(|s| !s.shape);
        let draw_at = if stab_on {
            if let (Some(sp), Some(f)) = (d.stab_pt.as_mut(), fpos) {
                let len = d.stab * 80.0 / z;
                let (dx, dy) = (f.0 - sp.0, f.1 - sp.1);
                let dl = dx.hypot(dy);
                if dl > len {
                    let k = (dl - len) / dl;
                    sp.0 += dx * k;
                    sp.1 += dy * k;
                }
                let (a, b) = (pos2(origin.x + sp.0 * z, origin.y + sp.1 * z), pos2(origin.x + f.0 * z, origin.y + f.1 * z));
                painter.line_segment([a, b], egui::Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 120)));
                painter.circle_filled(a, 3.0, crate::theme::ACCENT);
                Some((sp.0.floor() as i32, sp.1.floor() as i32))
            } else {
                hover
            }
        } else {
            hover
        };
        let picking = d.tool == Tool::Picker || mods.alt;
        if picking && d.stroke.is_some() {
            d.stroke = None;
        }
        if let (Some((hx, hy)), false) = (hover, panning) {
            if picking {
                let px = Rect::from_min_size(pos2(origin.x + hx as f32 * z, origin.y + hy as f32 * z), vec2(z, z));
                ui::loupe(&painter, px, rect, d.c1, d.get(hx, hy));
                ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            } else {
                let r = if d.tool == Tool::Stamp && d.hd {
                    d.st_size
                } else if matches!(d.tool, Tool::Stamp | Tool::Fill | Tool::Recolor) {
                    1
                } else if d.tool == Tool::Spray {
                    (d.size * 3).max(2) * 2 + 1
                } else {
                    d.size
                };
                let lo = (r - 1) / 2;
                let br = Rect::from_min_size(
                    pos2(origin.x + (hx - lo) as f32 * z, origin.y + (hy - lo) as f32 * z),
                    vec2(r as f32 * z, r as f32 * z),
                );
                if (d.round && r > 2) || d.tool == Tool::Spray {
                    painter.circle_stroke(br.center(), br.width() / 2.0, egui::Stroke::new(1.0, crate::theme::TEXT));
                } else {
                    painter.rect_stroke(br, 0.0, egui::Stroke::new(1.0, crate::theme::TEXT), egui::StrokeKind::Inside);
                }
            }
        }
        if panning {
            if over {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            }
            return;
        }
        let (pp, sp, pd, sd, pr, sr) = ui.input(|i| {
            (
                i.pointer.button_pressed(egui::PointerButton::Primary),
                i.pointer.button_pressed(egui::PointerButton::Secondary),
                i.pointer.button_down(egui::PointerButton::Primary),
                i.pointer.button_down(egui::PointerButton::Secondary),
                i.pointer.button_released(egui::PointerButton::Primary),
                i.pointer.button_released(egui::PointerButton::Secondary),
            )
        });
        let shift = mods.shift;
        if picking && (pd || sd) && over {
            if let Some((x, y)) = hover {
                let c = d.get(x, y);
                d.set_color(if sd { 2 } else { 1 }, [c[0], c[1], c[2]]);
                if let Some(s) = &mut d.spring {
                    s.2 = true;
                }
            }
        } else if (pp || sp) && resp.hovered() && !picking {
            if let Some((x, y)) = hover {
                let col = if sp { d.c2 } else { d.c1 };
                let rgba = [col[0], col[1], col[2], 255];
                d.push_undo();
                match d.tool {
                    Tool::Fill if d.fill_pat => {
                        let ts = d.targets(x, y);
                        for &t in ts.as_slice() {
                            d.flood_pattern(t.0, t.1, sp);
                        }
                        d.touch();
                    }
                    Tool::Fill => {
                        let ts = d.targets(x, y);
                        for &t in ts.as_slice() {
                            d.flood(t.0, t.1, rgba);
                        }
                        d.touch();
                    }
                    Tool::Recolor => {
                        d.recolor(x, y, rgba);
                        d.touch();
                    }
                    _ => {
                        let shape = matches!(d.tool, Tool::Line | Tool::Rect | Tool::Ellipse);
                        let base = if shape || (d.aa && matches!(d.tool, Tool::Pencil | Tool::Eraser)) || d.tool == Tool::Pattern {
                            d.img.clone()
                        } else {
                            vec![]
                        };
                        d.stab_pt = fpos;
                        let mut st = Stroke {
                            x0: x,
                            y0: y,
                            last: (x, y),
                            rgba,
                            base,
                            shape,
                            carry: None,
                            sec: sp,
                            touched: vec![],
                            cov: vec![],
                            since: 0,
                            drawn: None,
                        };
                        if !shape {
                            d.apply_stroke(x, y, rgba, true, Some(&mut st));
                        }
                        d.stroke = Some(st);
                    }
                }
            }
        }
        if (pd || sd) && self.d.stroke.is_some() {
            if let Some((x, y)) = draw_at {
                let d = &mut self.d;
                let mut st = d.stroke.take().unwrap();
                let sp = d.spacing();
                if st.shape {
                    if (x, y) != st.last || st.drawn.is_none() {
                        if let Some(r) = st.drawn.take() {
                            d.restore(&st.base, r);
                            if !st.cov.is_empty() {
                                let nn = d.n as usize;
                                for y in r[1] as usize..=r[3] as usize {
                                    st.cov[y * nn + r[0] as usize..=y * nn + r[2] as usize].fill(0.0);
                                }
                            }
                        }
                        let prev = d.dirty.take();
                        let fill = d.filled || shift;
                        let pts = match d.tool {
                            Tool::Line => line_pts(st.x0, st.y0, x, y),
                            Tool::Rect => rect_pts(st.x0, st.y0, x, y, fill),
                            _ => ellipse_pts(st.x0, st.y0, x, y, fill),
                        };
                        let cheb = |a: Pt, b: Pt| (a.0 - b.0).abs().max((a.1 - b.1).abs());
                        let (c, m) = (st.rgba, pts.len());
                        let mut lastd: Option<Pt> = None;
                        for k in 0..m {
                            let p = pts[k];
                            let edge = k == 0 || k + 1 == m || cheb(p, pts[k - 1]) > 1 || cheb(p, pts[k + 1]) > 1;
                            if sp > 1 && !edge && lastd.is_some_and(|q| cheb(p, q) < sp) {
                                continue;
                            }
                            lastd = Some(p);
                            d.apply_stroke(p.0, p.1, c, false, Some(&mut st));
                        }
                        st.drawn = d.dirty;
                        d.dirty = bb_union(prev, d.dirty);
                    }
                } else if d.tool == Tool::Stamp && d.hd && d.st_space > 0.0 && (x, y) != st.last {
                    let (l, c) = (st.last, st.rgba);
                    let gap = ((d.st_space * d.st_size as f32).round() as i32).max(1);
                    for (a, b) in line_pts(l.0, l.1, x, y).into_iter().skip(1) {
                        st.since += 1;
                        if st.since >= gap {
                            st.since = 0;
                            d.scatter_stamp(a, b, c);
                        }
                    }
                } else if d.tool != Tool::Stamp && (x, y) != st.last {
                    let (l, c) = (st.last, st.rgba);
                    if d.smooth() {
                        let c = if d.tool == Tool::Eraser { [0; 4] } else { c };
                        d.segment(l, (x, y), c, &mut st);
                    } else {
                        for (a, b) in line_pts(l.0, l.1, x, y).into_iter().skip(1) {
                            st.since += 1;
                            if st.since >= sp {
                                st.since = 0;
                                d.apply_stroke(a, b, c, false, Some(&mut st));
                            }
                        }
                    }
                }
                st.last = (x, y);
                d.stroke = Some(st);
            }
        }
        if pr || sr {
            let d = &mut self.d;
            if let Some(mut st) = d.stroke.take() {
                if !st.shape && st.since > 0 && d.tool != Tool::Stamp {
                    let (l, c) = (st.last, st.rgba);
                    d.apply_stroke(l.0, l.1, c, false, Some(&mut st));
                }
            }
        }
    }

    fn generate_ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        self.thumbs.new_frame();
        let np = self.np();
        let w = ui.available_width();
        if self.anim_g.target != self.g.linked {
            self.anim_g.set_target(self.g.linked);
        }
        egui::Panel::left("pg_left").default_size((w * 0.17).clamp(180.0, 250.0)).size_range(160.0..=320.0).frame(theme::card()).show(
            ui,
            |ui| {
                theme::fixed_panel(ui, |ui| {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        for (grp, title) in
                            [(Some(Group::Patterns), "Patterns"), (Some(Group::Motifs), "Motif scatter"), (None, "Filters (on a texture)")]
                        {
                            theme::section(ui, title);
                            if let Some(gp) = grp {
                                for (i, d) in defs::PATTERNS.iter().enumerate().filter(|(_, d)| d.group == gp) {
                                    let v = Vals::new(d.params, d.colors);
                                    let tex = self
                                        .thumbs
                                        .get(&self.rs, &self.lab, d.id, |t| self.lab.render_gen(Family::Pat, i as u32, 0, &v.p, &v.c, t));
                                    if ui::thumb_row(ui, tex, d.name, self.g.sel == i).clicked() {
                                        self.g.sel = i;
                                        self.g.name = d.id.into();
                                        self.g.dirty = true;
                                    }
                                }
                            } else {
                                for (i, f) in defs::FILTERS.iter().enumerate() {
                                    if ui
                                        .with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
                                            ui.add(
                                                crate::theme::kit::Button::selectable(self.g.sel == np + i, f.name)
                                                    .min_size(egui::vec2(0.0, 24.0)),
                                            )
                                        })
                                        .inner
                                        .clicked()
                                    {
                                        self.g.sel = np + i;
                                        self.g.name = f.id.into();
                                        self.g.dirty = true;
                                    }
                                }
                            }
                        }
                    });
                })
            },
        );
        egui::Panel::right("pg_right").default_size((w * 0.24).clamp(250.0, 330.0)).size_range(230.0..=400.0).frame(theme::card()).show(
            ui,
            |ui| {
                theme::fixed_panel(ui, |ui| {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        let sel = self.g.sel;
                        let is_f = sel >= np;
                        let mut released = false;
                        inspector_title(ui, if is_f { defs::FILTERS[sel - np].name } else { defs::PATTERNS[sel].name });
                        ui.horizontal_wrapped(|ui| {
                            if !is_f && theme::quiet_button(ui, "Randomize", "Random settings").clicked() {
                                let d = &defs::PATTERNS[sel];
                                let mut r = self.rng;
                                self.g.pvals[sel].randomize(d.params, &["dir", "style"], &mut r);
                                self.rng = r;
                                self.g.dirty = true;
                                released = true;
                            }
                            if theme::quiet_button(ui, "Reset", "Back to the defaults").clicked() {
                                if is_f {
                                    let f = &defs::FILTERS[sel - np];
                                    self.g.fvals[sel - np] = Vals::new(f.params, f.colors);
                                } else {
                                    let d = &defs::PATTERNS[sel];
                                    self.g.pvals[sel] = Vals::new(d.params, d.colors);
                                }
                                self.g.dirty = true;
                                released = true;
                            }
                        });
                        if is_f {
                            theme::section(ui, "Source");
                            let names: Vec<(u32, String)> =
                                cx.shared.textures.iter().map(|t| (t.id, format!("{} ({}px)", t.name, t.w))).collect();
                            ui.horizontal_wrapped(|ui| {
                                crate::theme::kit::ComboBox::from_id_salt("pg_src")
                                    .width(170.0)
                                    .selected_text(
                                        names.iter().find(|n| Some(n.0) == self.g.src).map_or("- choose a texture -", |n| n.1.as_str()),
                                    )
                                    .show_ui(ui, |ui| {
                                        for (id, n) in &names {
                                            if crate::theme::kit::selectable_value(ui, &mut self.g.src, Some(*id), n).clicked() {
                                                self.g.dirty = true;
                                            }
                                        }
                                    });
                                if crate::theme::btn_any(ui, "Re-read")
                                    .on_hover_text("Read the source texture again (after you changed it elsewhere)")
                                    .clicked()
                                {
                                    self.g.dirty = true;
                                }
                            });
                            ui::hint(ui, "Filters read the source texture and never change it.");
                        } else {
                            theme::section(ui, "Output");
                            ui.horizontal(|ui| {
                                ui.label("Tile size");
                                if ui::size_combo(ui, &self.gpu.device, "pg_size", &mut self.g.size, |s| format!("{s} px")) {
                                    self.g.dirty = true;
                                }
                            });
                        }
                        theme::section(ui, "Parameters");
                        let ch = if is_f {
                            let f = &defs::FILTERS[sel - np];
                            if f.kind == defs::F_PALETTE {
                                let mut i = self.g.fvals[sel - np].p[0].round() as usize;
                                let mut c = ui::Change::default();
                                crate::theme::kit::ComboBox::from_id_salt("pg_pal").selected_text(defs::PALETTES[i].0).show_ui(ui, |ui| {
                                    for (k, p) in defs::PALETTES.iter().enumerate() {
                                        if crate::theme::kit::selectable_value(ui, &mut i, k, p.0).clicked() {
                                            c = ui::Change { changed: true, released: true };
                                        }
                                    }
                                });
                                self.g.fvals[sel - np].p[0] = i as f32;
                                c
                            } else {
                                ui::params_ui(ui, f.params, f.colors, &mut self.g.fvals[sel - np])
                            }
                        } else {
                            let d = &defs::PATTERNS[sel];
                            let c = ui::params_ui(ui, d.params, d.colors, &mut self.g.pvals[sel]);
                            if d.group == Group::Motifs {
                                let i = self.g.pvals[sel].p[5] as usize;
                                ui::hint(
                                    ui,
                                    &format!("Motif {}: {}", i, if i == 0 { "mix" } else { defs::STAMPS[(i - 1) % defs::STAMPS.len()].0 }),
                                );
                            }
                            c
                        };
                        self.g.dirty |= ch.changed;
                        released |= ch.released;
                        ui.add_space(6.0);
                        ui::section(ui, "Animation", false, |ui| {
                            anim_ui(ui, &mut self.anim_g);
                        });
                        if released && self.g.auto_update && self.g.linked.is_some() {
                            if self.g.dirty {
                                self.gen_render(cx);
                            }
                            self.publish_gen(cx, false);
                            self.status.clear();
                        }
                    });
                })
            },
        );
        if self.g.dirty {
            self.gen_render(cx);
        }
        anim_tick(ui, &mut self.anim_g);
        egui::CentralPanel::default().frame(stage_frame()).show(ui, |ui| {
            let info = match &self.g.res {
                Some(r) if theme::dev() => format!("{}×{} tile · {:.1} ms GPU", r.w, r.h, self.g.ms),
                Some(r) => format!("{} × {} tile", r.w, r.h),
                None => String::new(),
            };
            view_bar(
                ui,
                |ui| {
                    ui.label(egui::RichText::new("Repeat").color(theme::TEXT_MUTED));
                    crate::theme::kit::ComboBox::from_id_salt("pg_tiles")
                        .width(56.0)
                        .selected_text(format!("{0}×{0}", self.g.tiles))
                        .show_ui(ui, |ui| {
                            for n in 1..=6u32 {
                                crate::theme::kit::selectable_value(ui, &mut self.g.tiles, n, format!("{n}×{n}"));
                            }
                        });
                    crate::theme::kit::ComboBox::from_id_salt("pg_layout")
                        .width(150.0)
                        .selected_text(LAYOUTS[self.g.layout as usize])
                        .show_ui(ui, |ui| {
                            for (i, s) in LAYOUTS.iter().enumerate() {
                                crate::theme::kit::selectable_value(ui, &mut self.g.layout, i as u32, *s);
                            }
                        })
                        .response
                        .on_hover_text("How the tiles sit next to each other in the preview");
                    ui.label(egui::RichText::new("Turn").color(theme::TEXT_MUTED));
                    ui.add(theme::drag_value(&mut self.g.rot).range(0.0..=359.0).max_decimals(0).suffix("°"))
                        .on_hover_text("Turn the preview");
                    toggle(ui, &mut self.cube_on, "3D cube", "Show it on a cube (drag to turn)");
                },
                &info,
            );
            let (rs, lab, graph, at) = (&self.rs, &self.lab, self.anim_g.graph.as_ref(), self.anim_g.t);
            let (pv, cube, o) = (&mut self.pv_gen, &mut self.cube, &mut self.cube_o);
            let po = PrevOpts { reps: self.g.tiles, layout: self.g.layout, rot: self.g.rot, guides: true, t: at };
            match &self.g.res {
                Some(t) => stage(
                    ui,
                    self.cube_on,
                    |ui, side| {
                        pv.show(ui, rs, lab, t, &po, graph, side);
                    },
                    |ui, cw| cube.column(ui, rs, lab, t, graph, at, o, cw),
                ),
                None => {
                    let r = ui.max_rect();
                    theme::empty_state(ui, r, "Choose a source texture", "Pick one under Source, on the right.", &[]);
                }
            }
        });
    }
    fn gen_export(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        if self.g.dirty {
            self.gen_render(cx);
        }
        theme::section(ui, "Image");
        let dims = self.g.res.as_ref().map(|t| format!("   {} × {}", t.w, t.h)).unwrap_or_default();
        if ui
            .add_enabled(self.g.res.is_some(), crate::theme::kit::Button::new(format!("PNG image…{dims}")))
            .on_disabled_hover_text("Make a pattern first")
            .on_hover_text("Save one tile as a picture (it tiles seamlessly)")
            .clicked()
        {
            if let Some(t) = &self.g.res {
                let px = t.read(&self.gpu);
                ui::save_png(t.w, t.h, &px, &ui::slug(&self.g.name));
            }
            ui.close();
        }
        let linked = self.g.linked.and_then(|id| cx.shared.texture(id).map(|t| t.name.clone()));
        let (c, u) = project_items(ui, linked.as_deref(), Some(&mut self.g.auto_update));
        if c {
            self.publish_gen(cx, true);
            ui.close();
        }
        if u {
            self.publish_gen(cx, false);
            ui.close();
        }
        let nm = self.g.name.clone();
        anim_export(ui, &mut self.anim_g, cx, &self.lab, self.g.res.as_ref(), &nm);
    }
}

impl Tab for PatternsTab {
    fn undo_step(&mut self, redo: bool) -> bool {
        if self.mode == Mode::Generate {
            self.gen_history(redo)
        } else if redo {
            self.d.do_redo()
        } else {
            self.d.do_undo()
        }
        true
    }
    fn forge_files(&mut self, stem: &str, cx: &mut TabCtx) -> Vec<crate::auto_export::ForgeFile> {
        [self.d.linked, self.g.linked].into_iter().filter_map(|id| crate::auto_export::picture(cx.shared, id, stem)).collect()
    }
    fn id(&self) -> &'static str {
        "patterns"
    }
    fn help(&self) -> &'static str {
        "B pencil, A airbrush, E eraser, U smudge, L line, R rect, O ellipse, K stamp (HD shapes)\nS spray, D dither, N hatch, P pattern, G fill, C recolor, W shade, I picker\nStabilizer (tool options): the brush trails the pointer on a string for smooth lines\nLeft / right mouse - draw primary / secondary color\nHold Alt or I - pick a color (tap I = Picker tool)      X - swap colors\n[ ] - brush size      H - grid      F - recentre\nSpace+drag / middle drag - pan      Wheel / pinch - zoom\nCtrl+Z / Ctrl+Y (Ctrl+Shift+Z) - undo / redo\nStrokes mirror / wrap per the symmetry group"
    }
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        if self.d.linked.is_some_and(|id| cx.shared.texture(id).is_none()) {
            self.d.linked = None;
        }
        if self.g.linked.is_some_and(|id| cx.shared.texture(id).is_none()) {
            self.g.linked = None;
        }
        let mut mode = self.mode;
        let mut exp = None;
        let linked =
            if mode == Mode::Design { self.d.linked } else { self.g.linked }.and_then(|id| cx.shared.texture(id).map(|t| t.name.clone()));
        let live = mode == Mode::Generate && self.g.auto_update;
        theme::top_bar(
            ui,
            "patterns",
            |ui| {
                theme::segmented(
                    ui,
                    &mut mode,
                    &[
                        (Mode::Design, "Draw", "Draw one tile: symmetry and wrap-around make it repeat perfectly"),
                        (Mode::Generate, "Generate", "Ready-made seamless patterns, motif scatter and texture filters"),
                    ],
                );
                ui.add_space(8.0);
                name_field(ui, if mode == Mode::Design { &mut self.d.name } else { &mut self.g.name });
                linked_chip(ui, linked.as_deref(), live);
            },
            |ui| {
                exp = Some(theme::primary_button(
                    ui,
                    "export",
                    "Export",
                    "Save a PNG, add it to the project's textures, or export the animation",
                ));
            },
        );
        if mode != self.mode {
            self.mode = mode;
            if mode == Mode::Generate {
                self.g.dirty = true;
            }
        }
        if let Some(r) = exp {
            crate::theme::export_window(&r, |ui| match self.mode {
                Mode::Design => self.design_export(ui, cx),
                Mode::Generate => self.gen_export(ui, cx),
            });
        }
        match self.mode {
            Mode::Design => self.design_ui(ui),
            Mode::Generate => self.generate_ui(ui, cx),
        }
        if self.mode == Mode::Generate {
            if !ui.ctx().text_edit_focused() {
                let (undo, redo) = ui.input_mut(|i| {
                    let redo = i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z)
                        || i.consume_key(egui::Modifiers::COMMAND, egui::Key::Y);
                    (i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z), redo)
                });
                if redo {
                    self.gen_history(true);
                } else if undo {
                    self.gen_history(false);
                }
            }
            if !ui.input(|i| i.pointer.any_down()) {
                self.gen_remember();
            }
        }
        flush_status(&mut self.status);
    }
    fn loaded(&self) -> bool {
        self.d.tex.is_some()
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        let d = &self.d;
        let g = &self.g;
        let st = State {
            mode: self.mode,
            design: DesignState {
                cell: d.n,
                sym: d.sym,
                kal: d.kal,
                grid: d.grid,
                layout: d.layout,
                c1: d.c1,
                c2: d.c2,
                palette: d.palette.clone(),
                name: d.name.clone(),
                bake: d.bake,
                linked: d.linked,
                stamp: d.stamp,
                tool: Some(tool_info(d.tool).1.to_string()),
                size: Some(d.size),
                aa: Some(d.aa),
                round: Some(d.round),
                filled: Some(d.filled),
                flow: Some(d.flow),
                dens: Some(d.dens),
                gap: Some(d.gap),
                srot: Some(d.srot),
                sflip: Some(d.sflip),
                sscale: Some(d.sscale),
                pal: Some(d.pal),
                vary: Some(d.vary),
                seed: Some(d.seed),
                show_out: Some(d.show_out),
                custom: d.custom.clone(),
                hd: Some(d.hd),
                hds: Some(d.hds),
                st: Some((d.st_size, d.st_angle, d.st_flip, d.st_out, d.st_space, d.st_jrot, d.st_jsize, d.st_jpos)),
                pat: Some((d.pat, d.pat_size, d.pat_w, d.pat_two, d.fill_pat)),
                stab: Some(d.stab),
            },
            genr: GenSaved {
                sel: g.sel,
                size: g.size,
                tiles: g.tiles,
                layout: g.layout,
                rot: g.rot,
                pvals: defs::PATTERNS.iter().enumerate().map(|(i, p)| (p.id.to_string(), g.pvals[i].clone())).collect(),
                fvals: defs::FILTERS.iter().enumerate().map(|(i, f)| (f.id.to_string(), g.fvals[i].clone())).collect(),
                name: g.name.clone(),
                linked: g.linked,
                src: g.src,
                auto_update: g.auto_update,
            },
            quick_d: Some(self.anim_d.o.clone()),
            quick_g: Some(self.anim_g.o.clone()),
            flip: Some(self.anim_g.flip.clone()),
        };
        let mut v = vec![];
        if let Ok(b) = serde_json::to_vec_pretty(&st) {
            v.push(("state.json".to_string(), b));
        }
        if let Ok(b) = crate::imgfmt::png(d.n, d.n, &d.img, image::ExtendedColorType::Rgba8) {
            v.push(("design.png".to_string(), b));
        }
        v
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        self.gundo.clear();
        self.gredo.clear();
        self.gseen = None;
        if let Some(st) = e.get("state.json").and_then(|b| crate::project::parse::<State>(b)) {
            self.mode = st.mode;
            let s = st.design;
            let d = &mut self.d;
            d.n = s.cell.clamp(4, 2048);
            d.sym = s.sym.min(SYMS.len() - 1);
            d.kal = s.kal.clamp(2, 12);
            d.grid = s.grid;
            d.layout = s.layout.min(D_LAYOUTS.len() as u32 - 1);
            d.c1 = s.c1;
            d.c2 = s.c2;
            d.palette = s.palette;
            d.name = s.name;
            d.bake = s.bake.max(1);
            d.linked = s.linked;
            d.stamp = s.stamp.min(defs::STAMPS.len() - 1);
            if let Some(t) = s.tool.and_then(|t| TOOLS.iter().find(|x| x.1 == t)) {
                d.tool = t.0;
            }
            if let Some(v) = s.aa {
                d.aa = v;
            }
            if let Some(v) = s.round {
                d.round = v;
            }
            if let Some(v) = s.filled {
                d.filled = v;
            }
            if let Some(v) = s.flow {
                d.flow = v.clamp(0.05, 1.0);
            }
            if let Some(v) = s.dens {
                d.dens = v.clamp(1, 15);
            }
            if let Some(v) = s.gap {
                d.gap = v.clamp(2, 16);
            }
            if let Some(v) = s.srot {
                d.srot = v % 4;
            }
            if let Some(v) = s.sflip {
                d.sflip = v;
            }
            if let Some(v) = s.sscale {
                d.sscale = v.clamp(1, 6);
            }
            if let Some(v) = s.pal {
                d.pal = v.min(defs::PALETTES.len() - 1);
            }
            if let Some(v) = s.size {
                d.size = v.max(1);
            }
            if let Some(v) = s.vary {
                d.vary = v.min(VARY.len() as u32 - 1);
            }
            if let Some(v) = s.seed {
                d.seed = v.max(1);
            }
            if let Some(v) = s.show_out {
                d.show_out = v;
            }
            d.custom = s.custom;
            if let Some(v) = s.hd {
                d.hd = v;
            }
            if let Some(v) = s.hds {
                d.hds = v.min(hd::HD.len() - 1);
            }
            if let Some(v) = s.stab {
                d.stab = v.clamp(0.0, 1.0);
            }
            if let Some(v) = s.st {
                (d.st_size, d.st_angle, d.st_flip, d.st_out, d.st_space, d.st_jrot, d.st_jsize, d.st_jpos) =
                    (v.0.max(4), v.1, v.2, v.3.clamp(0, 16), v.4.clamp(0.0, 3.0), v.5, v.6, v.7);
            }
            if let Some(v) = s.pat {
                (d.pat, d.pat_size, d.pat_w, d.pat_two, d.fill_pat) =
                    (v.0.min(hd::PATS.len() - 1), v.1.max(2), v.2.clamp(0.02, 0.98), v.3, v.4);
            }
            let gs = st.genr;
            let g = &mut self.g;
            g.sel = gs.sel.min(defs::PATTERNS.len() + defs::FILTERS.len() - 1);
            g.size = ui::fit_size(&self.gpu.device, gs.size);
            g.tiles = gs.tiles.clamp(1, 6);
            g.layout = gs.layout.min(2);
            g.rot = gs.rot;
            g.name = gs.name;
            g.linked = gs.linked;
            g.src = gs.src;
            g.auto_update = gs.auto_update;
            for (i, p) in defs::PATTERNS.iter().enumerate() {
                if let Some(v) = gs.pvals.get(p.id) {
                    let mut v = v.clone();
                    v.fit(p.params, p.colors);
                    g.pvals[i] = v;
                }
            }
            for (i, f) in defs::FILTERS.iter().enumerate() {
                if let Some(v) = gs.fvals.get(f.id) {
                    let mut v = v.clone();
                    v.fit(f.params, f.colors);
                    g.fvals[i] = v;
                }
            }
            if let Some(q) = st.quick_d {
                self.anim_d.o = q;
            }
            if let Some(q) = st.quick_g {
                self.anim_g.o = q;
            }
            if let Some(f) = st.flip {
                self.anim_g.flip = f;
            }
            self.anim_d.set_target(self.d.linked);
            self.anim_g.set_target(self.g.linked);
            self.g.dirty = true;
        }
        let png = e
            .get("design.png")
            .and_then(|b| crate::imgfmt::decode_rgba(b))
            .filter(|(w, h, px)| w == h && (4..=2048).contains(w) && px.len() == (*w as usize) * (*h as usize) * 4);
        let d = &mut self.d;
        match png {
            Some((w, _, px)) => {
                d.n = w;
                d.img = px;
            }
            None => d.img = Design::blank(d.n, d.c2),
        }
        d.size = d.size.min(d.max_size());
        d.undo.clear();
        d.redo.clear();
        d.stroke = None;
        d.spring = None;
        d.view.request_fit();
        d.tex = None;
        d.touch();
        d.rebake();
    }
    fn test_scenario(&mut self, cx: &mut TabCtx) {
        let d = &mut self.d;
        d.sym = 6;
        d.n = 32;
        d.img = Design::blank(32, d.c2);
        d.push_undo();
        for (a, b) in line_pts(3, 2, 12, 14) {
            d.put(a, b, [232, 222, 196, 255]);
        }
        for (a, b) in ellipse_pts(5, 3, 14, 12, false) {
            d.put(a, b, [200, 80, 60, 255]);
        }
        d.tool = Tool::Stamp;
        d.stamp = 11;
        d.apply_at(22, 20, [232, 222, 196, 255], true);
        d.sym = 3;
        d.stamp = 0;
        d.apply_at(8, 24, [255, 210, 63, 255], true);
        d.sym = 6;
        d.touch();
        d.layout = 1;
        let (n, px) = d.bake_image();
        println!("design bake {n}px ({} bytes)", px.len());
        self.publish_design(cx, true);
        let t0 = std::time::Instant::now();
        let big = LabTex::new(&self.gpu, 2048, 2048);
        for (i, p) in defs::PATTERNS.iter().enumerate() {
            let v = Vals::new(p.params, p.colors);
            self.lab.render_gen(Family::Pat, i as u32, 0, &v.p, &v.c, &big);
        }
        self.lab.sync();
        println!("bench: all {} patterns at 2048x2048 in {:.1} ms total", defs::PATTERNS.len(), t0.elapsed().as_secs_f32() * 1000.0);
        let t0 = std::time::Instant::now();
        let b2 = run_filter(&self.lab, &defs::FILTERS[4], &Vals::new(defs::FILTERS[4].params, defs::FILTERS[4].colors), &big);
        self.lab.sync();
        println!("bench: blur r3 at 2048x2048 {:.1} ms ({}x{})", t0.elapsed().as_secs_f32() * 1000.0, b2.w, b2.h);
        self.mode = Mode::Generate;
        self.g.sel = defs::PATTERNS.iter().position(|p| p.id == "hex").unwrap();
        self.g.size = 512;
        self.g.tiles = 3;
        self.g.dirty = true;
        self.g.name = "hex".into();
        self.gen_render(cx);
        self.publish_gen(cx, true);
        self.anim_g.o.kind = "scroll".into();
        self.anim_g.rebuild();
        if let Some(id) = self.g.linked {
            self.anim_g.apply_to(id);
        }
        self.cube_on = !cfg!(test);
        self.cube.yaw = 0.9;
        if crate::dev_env("KILN_PAT_MODE").is_ok_and(|v| v == "design") {
            self.mode = Mode::Design;
        }
    }
}

fn rgb_hsv(c: [u8; 3]) -> (f32, f32, f32) {
    let h: egui::ecolor::Hsva = egui::Color32::from_rgb(c[0], c[1], c[2]).into();
    (h.h, h.s, h.v)
}
fn hsv_rgb(h: f32, s: f32, v: f32) -> [u8; 3] {
    let c: egui::Color32 = egui::ecolor::Hsva::new(h.rem_euclid(1.0), s.clamp(0.0, 1.0), v.clamp(0.0, 1.0), 1.0).into();
    [c.r(), c.g(), c.b()]
}
fn ramp(h: f32, s: f32, n: usize, shift: bool) -> Vec<[u8; 3]> {
    (0..n)
        .map(|k| {
            let t = if n < 2 { 0.5 } else { k as f32 / (n - 1) as f32 };
            let hh = if shift {
                let toward = |target: f32, a: f32| {
                    let d = (target - h + 0.5).rem_euclid(1.0) - 0.5;
                    h + d * a
                };
                if t < 0.5 { toward(0.70, (0.5 - t) * 0.35) } else { toward(0.14, (t - 0.5) * 0.35) }
            } else {
                h
            };
            hsv_rgb(hh, s * (1.0 - 0.35 * (t - 0.4).max(0.0) / 0.6) * if shift { 1.0 } else { 0.9 }, 0.12 + 0.86 * t)
        })
        .collect()
}
fn tile_palette(img: &[u8]) -> Vec<[u8; 3]> {
    let mut m: HashMap<u16, (u32, [u32; 3])> = HashMap::new();
    for p in img.chunks_exact(4) {
        if p[3] < 128 {
            continue;
        }
        let k = ((p[0] as u16 >> 3) << 10) | ((p[1] as u16 >> 3) << 5) | (p[2] as u16 >> 3);
        let e = m.entry(k).or_insert((0, [0; 3]));
        e.0 += 1;
        for c in 0..3 {
            e.1[c] += p[c] as u32;
        }
    }
    let mut v: Vec<(u32, [u8; 3])> = m.into_values().map(|(n, s)| (n, [(s[0] / n) as u8, (s[1] / n) as u8, (s[2] / n) as u8])).collect();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    let mut out: Vec<[u8; 3]> = vec![];
    for (_, c) in v {
        if out.iter().all(|o| (0..3).map(|i| (o[i] as i32 - c[i] as i32).abs()).sum::<i32>() > 30) {
            out.push(c);
        }
        if out.len() >= 16 {
            break;
        }
    }
    out.sort_by(|a, b| rgb_hsv(*a).2.total_cmp(&rgb_hsv(*b).2));
    out
}
fn swatch_strip(ui: &mut egui::Ui, cols: &[[u8; 3]], w: f32) -> egui::Response {
    let (r, resp) = crate::theme::kit::hand_drawn(ui, egui::vec2(w, 14.0), egui::Sense::click(), "Palette strip");
    let n = cols.len().max(1);
    let cw = w / n as f32;
    for (i, c) in cols.iter().enumerate() {
        ui.painter().rect_filled(
            egui::Rect::from_min_size(egui::pos2(r.min.x + i as f32 * cw, r.min.y), egui::vec2(cw.ceil(), 14.0)),
            0.0,
            egui::Color32::from_rgb(c[0], c[1], c[2]),
        );
    }
    if resp.hovered() {
        ui.painter().rect_stroke(r, 0.0, egui::Stroke::new(1.0, crate::theme::TEXT), egui::StrokeKind::Outside);
    }
    resp
}
fn palette_menus(ui: &mut egui::Ui, d: &mut Design) {
    ui.horizontal(|ui| {
        let cur = defs::PALETTES.get(d.pal).map_or("Palette", |p| p.0);
        crate::theme::kit::menu_button(ui, format!("{cur}…"), |ui| {
            ui.set_min_width(330.0);
            ui.add(crate::theme::kit::TextEdit::singleline(&mut d.pal_q).hint_text("search palettes").desired_width(f32::INFINITY));
            let q = d.pal_q.to_lowercase();
            let mut pick: Option<Vec<[u8; 3]>> = None;
            let mut del = None;
            egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                if !d.custom.is_empty() {
                    ui.label(egui::RichText::new("Your palettes").small().weak());
                    for (k, (nm, cols)) in d.custom.iter().enumerate() {
                        if !q.is_empty() && !nm.to_lowercase().contains(&q) {
                            continue;
                        }
                        ui.horizontal(|ui| {
                            ui.add_sized([110.0, 14.0], egui::Label::new(egui::RichText::new(nm).small()).truncate());
                            if swatch_strip(ui, cols, 170.0).clicked() {
                                pick = Some(cols.clone());
                            }
                            if crate::theme::icon_btn(ui, "close", "").on_hover_text("Delete this palette").clicked() {
                                del = Some(k);
                            }
                        });
                    }
                    ui.separator();
                }
                for (i, (nm, hx)) in defs::PALETTES.iter().enumerate() {
                    if !q.is_empty() && !nm.to_lowercase().contains(&q) {
                        continue;
                    }
                    let cols: Vec<[u8; 3]> = hx.iter().map(|h| defs::hex_rgb(h)).collect();
                    ui.horizontal(|ui| {
                        let sel = d.pal == i;
                        let l = ui.add_sized([110.0, 14.0], crate::theme::kit::Button::selectable(sel, egui::RichText::new(*nm).small()));
                        if swatch_strip(ui, &cols, 190.0).on_hover_text(format!("{} colors", cols.len())).clicked() || l.clicked() {
                            d.pal = i;
                            pick = Some(cols);
                        }
                    });
                }
            });
            if let Some(k) = del {
                d.custom.remove(k);
            }
            if let Some(c) = pick {
                d.palette = c;
                ui.close();
            }
        })
        .response
        .on_hover_text("Choose a palette: every preset shows its colors");
        crate::theme::kit::menu_button(ui, "Make…", |ui| {
            let (h, s, _) = rgb_hsv(d.c1);
            let s = s.max(0.25);
            let mut out: Option<Vec<[u8; 3]>> = None;
            ui.label(egui::RichText::new("From the primary color").small().weak());
            if crate::ui::menu::item(ui, "sparkle", "Shade ramp (8)").on_hover_text("Dark to light in one hue").clicked() {
                out = Some(ramp(h, s, 8, false));
            }
            if crate::ui::menu::item(ui, "sparkle", "Hue-shifted ramp (8)")
                .on_hover_text("Shadows lean violet, highlights warm: the pixel-art way")
                .clicked()
            {
                out = Some(ramp(h, s, 8, true));
            }
            for (nm, offs) in [
                ("Complementary", &[0.0, 0.5][..]),
                ("Analogous", &[-0.083, 0.0, 0.083]),
                ("Triadic", &[0.0, 0.333, 0.667]),
                ("Split complementary", &[0.0, 0.417, 0.583]),
                ("Tetradic", &[0.0, 0.25, 0.5, 0.75]),
            ] {
                if crate::ui::menu::item(ui, "", &format!("{nm} (ramps)")).clicked() {
                    out = Some(offs.iter().flat_map(|o| ramp(h + o, s, if offs.len() > 3 { 4 } else { 5 }, true)).collect());
                }
            }
            ui.separator();
            ui.label(egui::RichText::new("From the picture").small().weak());
            if crate::ui::menu::item(ui, "sparkle", "Colours of the tile")
                .on_hover_text("Up to 16 colors that cover the most of the tile")
                .clicked()
            {
                out = Some(tile_palette(&d.img));
            }
            if let Some(o) = out {
                d.palette = o;
                ui.close();
            }
        })
        .response
        .on_hover_text("Generate a palette from the primary color or from the tile");
    });
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/texture/tabs/patterns/tests.rs"]
mod tests;

fn shape_icon(ctx: &egui::Context, i: usize) -> egui::TextureHandle {
    let n = 48usize;
    let mut img = egui::ColorImage::filled([n, n], egui::Color32::TRANSPARENT);
    let r = hd::render(i, 44, 0.0, false, 0);
    let c = (n / 2) as i32;
    for (dx, dy, cv, dt) in r.px {
        let (x, y) = (c + dx, c + dy);
        if x < 0 || y < 0 || x >= n as i32 || y >= n as i32 {
            continue;
        }
        let g = (235.0 - 120.0 * dt) as u8;
        img.pixels[y as usize * n + x as usize] = egui::Color32::from_rgba_unmultiplied(g, g, g, (cv * 255.0) as u8);
    }
    ctx.load_texture(format!("pat_hd_{i}"), img, egui::TextureOptions::LINEAR)
}
fn pattern_ui(ui: &mut egui::Ui, d: &mut Design) {
    crate::theme::kit::ComboBox::from_id_salt("pd_pat").selected_text(hd::PATS[d.pat].0).width(170.0).show_ui(ui, |ui| {
        for (i, p) in hd::PATS.iter().enumerate() {
            crate::theme::kit::selectable_value(ui, &mut d.pat, i, p.0);
        }
    });
    let n = d.n as i32;
    ui.horizontal(|ui| {
        ui.label("repeat");
        ui.add(crate::theme::drag_value(&mut d.pat_size).range(2..=n.max(2)).suffix(" px"));
    })
    .response
    .on_hover_text("Size of one repeat; it is fitted so a whole number of repeats spans the tile");
    ui.add(crate::theme::slider(&mut d.pat_w, 0.05..=0.95).text("weight")).on_hover_text("Line / dot thickness");
    crate::forge_ui::toggle(
        ui,
        &mut d.pat_two,
        "over the secondary color",
        "Off: the gaps keep what is already painted. On: the gaps get the secondary color",
    );
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width().min(200.0), 40.0), egui::Sense::hover());
    let px = 4.0;
    let (w, h) = ((r.width() / px) as i32, (r.height() / px) as i32);
    let k = hd::repeats(d.pat, n, d.pat_size);
    let rep = (n / k).max(1);
    let sc = rep as f32 * 2.0 / h.max(1) as f32;
    for y in 0..h {
        for x in 0..w {
            let pc = hd::pattern(d.pat, (x as f32 * sc) as i32 % n, (y as f32 * sc) as i32 % n, n, k, d.pat_w);
            let m = |i: usize| (d.c2[i] as f32 + (d.c1[i] as f32 - d.c2[i] as f32) * pc) as u8;
            ui.painter().rect_filled(
                egui::Rect::from_min_size(egui::pos2(r.min.x + x as f32 * px, r.min.y + y as f32 * px), egui::vec2(px, px)),
                0.0,
                egui::Color32::from_rgb(m(0), m(1), m(2)),
            );
        }
    }
    ui::hint(ui, &format!("{k} repeats across the {n} px tile"));
}
