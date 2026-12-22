use crate::ui::window;
use crate::{
    modules::{Level, Tab, TabCtx, mailbox, notify},
    theme,
};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::Arc};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
struct Tileset {
    name: String,
    w: u32,
    h: u32,
    tile: u32,
    spacing: u32,
    solid: Vec<u32>,
    template: u8,
}
impl Default for Tileset {
    fn default() -> Self {
        Tileset { name: "Tiles".into(), w: 0, h: 0, tile: 16, spacing: 0, solid: vec![], template: 0 }
    }
}
impl Tileset {
    fn cols(&self) -> u32 {
        ((self.w + self.spacing) / (self.tile + self.spacing).max(1)).max(1)
    }
    fn rows(&self) -> u32 {
        ((self.h + self.spacing) / (self.tile + self.spacing).max(1)).max(1)
    }
    fn src(&self, i: u32) -> (u32, u32) {
        let c = self.cols();
        ((i % c) * (self.tile + self.spacing), (i / c) * (self.tile + self.spacing))
    }
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
struct Layer {
    name: String,
    visible: bool,
    opacity: f32,
    cells: Vec<i32>,
}
impl Default for Layer {
    fn default() -> Self {
        Layer { name: "Ground".into(), visible: true, opacity: 1.0, cells: vec![] }
    }
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
struct Map {
    w: u32,
    h: u32,
    sets: Vec<Tileset>,
    layers: Vec<Layer>,
    palette: Vec<[u8; 4]>,
}
impl Default for Map {
    fn default() -> Self {
        Map {
            w: 40,
            h: 24,
            sets: vec![],
            layers: vec![Layer { cells: vec![-1; 40 * 24], ..Layer::default() }],
            palette: PALETTES[0].1.iter().map(|c| [c[0], c[1], c[2], 255]).collect(),
        }
    }
}
impl Map {
    fn tile(&self) -> u32 {
        self.sets.first().map_or(16, |s| s.tile)
    }
    fn get(&self, l: usize, x: i32, y: i32) -> Option<i32> {
        (x >= 0 && y >= 0 && (x as u32) < self.w && (y as u32) < self.h)
            .then(|| self.layers[l].cells[(y as u32 * self.w + x as u32) as usize])
    }
    fn set(&mut self, l: usize, x: i32, y: i32, v: i32) {
        if x >= 0 && y >= 0 && (x as u32) < self.w && (y as u32) < self.h {
            let w = self.w;
            self.layers[l].cells[(y as u32 * w + x as u32) as usize] = v;
        }
    }
    fn resize(&mut self, w: u32, h: u32) {
        for l in &mut self.layers {
            let mut c = vec![-1; (w * h) as usize];
            for y in 0..h.min(self.h) {
                for x in 0..w.min(self.w) {
                    c[(y * w + x) as usize] = l.cells[(y * self.w + x) as usize];
                }
            }
            l.cells = c;
        }
        self.w = w;
        self.h = h;
    }
    fn stamp_at(st: &Stamp, ox: i32, oy: i32, x: i32, y: i32) -> i32 {
        let (dx, dy) = ((x - ox).rem_euclid(st.w as i32) as u32, (y - oy).rem_euclid(st.h as i32) as u32);
        st.tiles[(dy * st.w + dx) as usize]
    }
    fn fill(&mut self, l: usize, x: i32, y: i32, st: &Stamp) {
        let Some(old) = self.get(l, x, y) else { return };
        let mut seen = vec![false; (self.w * self.h) as usize];
        let mut stack = vec![(x, y)];
        while let Some((cx, cy)) = stack.pop() {
            if self.get(l, cx, cy) != Some(old) {
                continue;
            }
            let i = (cy as u32 * self.w + cx as u32) as usize;
            if seen[i] {
                continue;
            }
            seen[i] = true;
            let v = Map::stamp_at(st, x, y, cx, cy);
            self.set(l, cx, cy, v);
            if v == old {
                continue;
            }
            stack.extend([(cx + 1, cy), (cx - 1, cy), (cx, cy + 1), (cx, cy - 1)]);
        }
    }
    fn godot_cells(&self, l: usize) -> Vec<u8> {
        let mut b = vec![0u8, 0];
        for (i, c) in self.layers[l].cells.iter().enumerate() {
            if *c < 0 {
                continue;
            }
            let (x, y) = ((i as u32 % self.w) as i16, (i as u32 / self.w) as i16);
            let (set, t) = ((*c >> 16) as u16, (*c & 0xffff) as u32);
            let cols = self.sets.get(set as usize).map_or(1, |s| s.cols());
            for v in [x as u16, y as u16, set, (t % cols) as u16, (t / cols) as u16, 0] {
                b.extend_from_slice(&v.to_le_bytes());
            }
        }
        b
    }
    fn godot_tileset(&self, name: &str) -> String {
        let mut s = format!("[gd_resource type=\"TileSet\" load_steps={} format=3]\n\n", self.sets.len() * 2 + 1);
        let t = self.tile();
        let half = t as f32 / 2.0;
        for (i, _) in self.sets.iter().enumerate() {
            s += &format!("[ext_resource type=\"Texture2D\" path=\"res://{name}_{i}.png\" id=\"{}\"]\n", i + 1);
        }
        let sep = |set: &Tileset| if set.tile == t { set.spacing } else { 0 };
        let tsets: Vec<usize> = self.sets.iter().enumerate().filter(|(_, x)| x.template > 0).map(|(i, _)| i).collect();
        for (i, set) in self.sets.iter().enumerate() {
            s += &format!(
                "\n[sub_resource type=\"TileSetAtlasSource\" id=\"atlas_{i}\"]\ntexture = ExtResource(\"{}\")\ntexture_region_size = Vector2i({t}, {t})\nseparation = Vector2i({}, {})\n",
                i + 1,
                sep(set),
                sep(set)
            );
            let tn = tsets.iter().position(|x| *x == i);
            for k in 0..set.cols() * set.rows() {
                let (cx, cy) = (k % set.cols(), k / set.cols());
                s += &format!("{cx}:{cy}/0 = 0\n");
                if set.solid.contains(&k) {
                    s += &format!(
                        "{cx}:{cy}/0/physics_layer_0/polygon_0/points = PackedVector2Array({0}, {0}, {1}, {0}, {1}, {1}, {0}, {1})\n",
                        -half, half
                    );
                }
                if let (Some(n), Some(bits)) = (tn, peering(set.template, k)) {
                    s += &format!("{cx}:{cy}/0/terrain_set = {n}\n");
                    if set.template == 2 || !bits.is_empty() {
                        s += &format!("{cx}:{cy}/0/terrain = 0\n");
                    }
                    for b in bits {
                        s += &format!("{cx}:{cy}/0/terrains_peering_bit/{b} = 0\n");
                    }
                }
            }
        }
        s += &format!("\n[resource]\ntile_size = Vector2i({t}, {t})\nphysics_layer_0/collision_layer = 1\n");
        for (n, i) in tsets.iter().enumerate() {
            s += &format!(
                "terrain_set_{n}/mode = {}\nterrain_set_{n}/terrain_0/name = \"{}\"\nterrain_set_{n}/terrain_0/color = Color(1, 0.48, 0.18, 1)\n",
                if self.sets[*i].template == 2 { 0 } else { 1 },
                self.sets[*i].name.replace('"', "")
            );
        }
        for i in 0..self.sets.len() {
            s += &format!("sources/{i} = SubResource(\"atlas_{i}\")\n");
        }
        s
    }
    fn godot_sheet(&self, i: usize, png: &[u8], rgba: &[u8]) -> Vec<u8> {
        let (t, Some(ts)) = (self.tile(), self.sets.get(i)) else { return png.to_vec() };
        if ts.tile == t || ts.tile == 0 {
            return png.to_vec();
        }
        let (c, r) = (ts.cols(), ts.rows());
        let (w, h) = (c * t, r * t);
        let mut o = vec![0u8; (w * h * 4) as usize];
        for k in 0..c * r {
            let (sx, sy) = ts.src(k);
            let (dx, dy) = ((k % c) * t, (k / c) * t);
            for y in 0..t {
                for x in 0..t {
                    let (px, py) = (sx + x * ts.tile / t, sy + y * ts.tile / t);
                    if px >= ts.w || py >= ts.h {
                        continue;
                    }
                    let si = ((py * ts.w + px) * 4) as usize;
                    let di = (((dy + y) * w + dx + x) * 4) as usize;
                    if si + 4 <= rgba.len() {
                        o[di..di + 4].copy_from_slice(&rgba[si..si + 4]);
                    }
                }
            }
        }
        crate::imgfmt::png(w, h, &o, image::ExtendedColorType::Rgba8).unwrap_or_else(|_| png.to_vec())
    }
    fn godot_scene(&self, name: &str) -> String {
        let mut s = format!(
            "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"TileSet\" path=\"res://{name}.tres\" id=\"1\"]\n\n[node name=\"{}\" type=\"Node2D\"]\n",
            if name.is_empty() { "Map" } else { name }
        );
        let mut used: Vec<String> = vec![];
        for (i, l) in self.layers.iter().enumerate() {
            let data: Vec<String> = self.godot_cells(i).iter().map(|b| b.to_string()).collect();
            let base: String =
                l.name.chars().filter(|c| !matches!(c, '.' | ':' | '@' | '/' | '%' | '"')).collect::<String>().trim().to_string();
            let base = if base.is_empty() { format!("Layer{}", i + 1) } else { base };
            let mut nm = base.clone();
            let mut k = 2;
            while used.contains(&nm) {
                nm = format!("{base}{k}");
                k += 1;
            }
            used.push(nm.clone());
            let op =
                if l.opacity < 0.999 { format!("modulate = Color(1, 1, 1, {:.3})\n", l.opacity.clamp(0.0, 1.0)) } else { String::new() };
            s += &format!(
                "\n[node name=\"{nm}\" type=\"TileMapLayer\" parent=\".\"]\n{}{op}texture_filter = 1\ntile_map_data = PackedByteArray({})\ntile_set = ExtResource(\"1\")\n",
                if l.visible { "" } else { "visible = false\n" },
                data.join(", ")
            );
        }
        s
    }
}
#[derive(Clone, PartialEq, Debug)]
struct Stamp {
    w: u32,
    h: u32,
    tiles: Vec<i32>,
}
#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Brush,
    Erase,
    Fill,
    Rect,
    Pick,
}
const TOOLS: [(Tool, &str, &str); 5] = [
    (Tool::Brush, "Brush", "B"),
    (Tool::Erase, "Eraser", "E"),
    (Tool::Fill, "Fill", "G"),
    (Tool::Rect, "Box", "R"),
    (Tool::Pick, "Picker", "I"),
];
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Map,
    Draw,
}
#[derive(Clone, Copy, PartialEq)]
enum Pen {
    Pencil,
    Eraser,
    Fill,
    Line,
    Rect,
    Pick,
}
const PENS: [(Pen, &str, &str); 6] = [
    (Pen::Pencil, "Pencil", "B"),
    (Pen::Eraser, "Eraser", "E"),
    (Pen::Fill, "Fill", "G"),
    (Pen::Line, "Line", "L"),
    (Pen::Rect, "Box", "R"),
    (Pen::Pick, "Picker", "I"),
];
#[derive(Clone, Copy, PartialEq)]
enum View {
    Tile,
    OnMap,
}
const PALETTES: [(&str, &[[u8; 3]]); 4] = [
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
    (
        "Earth",
        &[
            [34, 28, 26],
            [68, 52, 40],
            [110, 78, 52],
            [150, 110, 70],
            [196, 156, 104],
            [60, 84, 46],
            [86, 120, 60],
            [124, 158, 76],
            [72, 96, 120],
            [110, 140, 160],
            [128, 128, 132],
            [180, 176, 168],
        ],
    ),
    ("Game Boy", &[[15, 56, 15], [48, 98, 48], [139, 172, 15], [155, 188, 15]]),
    (
        "Greys",
        &[[0, 0, 0], [36, 36, 36], [73, 73, 73], [109, 109, 109], [146, 146, 146], [182, 182, 182], [219, 219, 219], [255, 255, 255]],
    ),
];
const TEMPLATES: [(u8, &str, &str); 3] = [
    (0, "Blank", "Any number of tiles, no guides"),
    (1, "Terrain 16", "16 tiles, one for each mix of the four corners (Godot terrain: match corners)"),
    (2, "Blob 47", "47 tiles, one for each mix of sides and corners (Godot terrain: match corners and sides)"),
];
fn blob_masks() -> &'static [u8] {
    static M: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    M.get_or_init(|| {
        (0u16..256)
            .map(|m| m as u8)
            .filter(|&m| {
                let (n, e, s, w) = (m & 1 != 0, m & 4 != 0, m & 16 != 0, m & 64 != 0);
                (m & 2 == 0 || (n && e)) && (m & 8 == 0 || (s && e)) && (m & 32 == 0 || (s && w)) && (m & 128 == 0 || (n && w))
            })
            .collect()
    })
}
fn template_size(t: u8) -> (u32, u32) {
    match t {
        1 => (4, 4),
        2 => (8, 6),
        _ => (8, 8),
    }
}
fn template_inside(template: u8, idx: u32, fx: f32, fy: f32) -> Option<bool> {
    let q = |f: f32| {
        if f < 0.25 {
            0
        } else if f < 0.75 {
            1
        } else {
            2
        }
    };
    match template {
        1 if idx < 16 => Some(
            idx & match (fx < 0.5, fy < 0.5) {
                (true, true) => 1,
                (false, true) => 2,
                (true, false) => 4,
                (false, false) => 8,
            } != 0,
        ),
        2 => {
            let m = *blob_masks().get(idx as usize)? as u32;
            let bit = match (q(fx), q(fy)) {
                (1, 1) => return Some(true),
                (1, 0) => 1,
                (2, 0) => 2,
                (2, 1) => 4,
                (2, 2) => 8,
                (1, 2) => 16,
                (0, 2) => 32,
                (0, 1) => 64,
                _ => 128,
            };
            Some(m & bit != 0)
        }
        _ => None,
    }
}
#[cfg(test)]
pub fn godot_sample_files(name: &str) -> Vec<(String, Vec<u8>)> {
    let a = Tileset { name: "Ground".into(), w: 64, h: 64, tile: 16, solid: vec![0], template: 1, ..Tileset::default() };
    let b = Tileset { name: "Big".into(), w: 66, h: 32, tile: 32, spacing: 2, ..Tileset::default() };
    let mut m = Map { w: 4, h: 4, sets: vec![a, b], ..Map::default() };
    let mut l0 = Layer { name: "Ground".into(), cells: vec![-1; 16], ..Layer::default() };
    l0.cells[0] = 1;
    l0.cells[5] = 1 << 16 | 1;
    let l1 = Layer {
        name: "Ground".into(),
        opacity: 0.5,
        cells: {
            let mut c = vec![-1; 16];
            c[3] = 0;
            c
        },
        ..Layer::default()
    };
    m.layers = vec![l0, l1];
    let px_a = vec![0u8, 255, 0, 255].repeat(64 * 64);
    let mut px_b = vec![0u8, 255, 0, 255].repeat(66 * 32);
    for y in 0..32 {
        for x in 34..66 {
            let k = (y * 66 + x) * 4;
            px_b[k..k + 4].copy_from_slice(&[255, 0, 0, 255]);
        }
    }
    let enc = |w, h, px: &[u8]| crate::imgfmt::png(w, h, px, image::ExtendedColorType::Rgba8).unwrap();
    let (pa, pb) = (enc(64, 64, &px_a), enc(66, 32, &px_b));
    vec![
        (format!("{name}.tres"), m.godot_tileset(name).into_bytes()),
        (format!("{name}.tscn"), m.godot_scene(name).into_bytes()),
        (format!("{name}_0.png"), m.godot_sheet(0, &pa, &px_a)),
        (format!("{name}_1.png"), m.godot_sheet(1, &pb, &px_b)),
    ]
}
fn peering(template: u8, idx: u32) -> Option<Vec<&'static str>> {
    match template {
        1 if idx < 16 => Some(
            [(1, "top_left_corner"), (2, "top_right_corner"), (4, "bottom_left_corner"), (8, "bottom_right_corner")]
                .into_iter()
                .filter(|(b, _)| idx & b != 0)
                .map(|x| x.1)
                .collect(),
        ),
        2 => {
            let m = *blob_masks().get(idx as usize)?;
            Some(
                [
                    (1, "top_side"),
                    (2, "top_right_corner"),
                    (4, "right_side"),
                    (8, "bottom_right_corner"),
                    (16, "bottom_side"),
                    (32, "bottom_left_corner"),
                    (64, "left_side"),
                    (128, "top_left_corner"),
                ]
                .into_iter()
                .filter(|(b, _)| m & b != 0)
                .map(|x| x.1)
                .collect(),
            )
        }
        _ => None,
    }
}
fn line_pts(a: (i32, i32), b: (i32, i32)) -> Vec<(i32, i32)> {
    let (dx, dy) = ((b.0 - a.0).abs(), -(b.1 - a.1).abs());
    let (sx, sy) = (if a.0 < b.0 { 1 } else { -1 }, if a.1 < b.1 { 1 } else { -1 });
    let (mut x, mut y, mut e) = (a.0, a.1, dx + dy);
    let mut o = vec![];
    loop {
        o.push((x, y));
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
    o
}
fn rect_pts(a: (i32, i32), b: (i32, i32)) -> Vec<(i32, i32)> {
    [(a, (b.0, a.1)), ((b.0, a.1), b), (b, (a.0, b.1)), ((a.0, b.1), a)].into_iter().flat_map(|(p, q)| line_pts(p, q)).collect()
}
struct Sheet {
    png: Arc<Vec<u8>>,
    rgba: Arc<Vec<u8>>,
    tex: Option<egui::TextureHandle>,
    stale: bool,
}
struct Snap {
    layers: Option<Vec<Layer>>,
    sheet: Option<(usize, Tileset, Arc<Vec<u8>>)>,
}
struct PStroke {
    set: usize,
    from: (i32, i32),
    last: (i32, i32),
    base: Option<Arc<Vec<u8>>>,
    ink: [u8; 4],
}
struct NewSet {
    name: String,
    tile: u32,
    cols: u32,
    rows: u32,
    template: u8,
    block: bool,
}

pub struct Tiles {
    map: Map,
    seen: Map,
    rev: u64,
    sheets: Vec<Sheet>,
    set: usize,
    layer: usize,
    stamp: Stamp,
    tool: Tool,
    cam: crate::ui::canvas2d::View2D,
    grid: bool,
    solid_mode: bool,
    pal_drag: Option<(u32, u32)>,
    rect_from: Option<(i32, i32)>,
    undo: Vec<Snap>,
    redo: Vec<Snap>,
    stroke: bool,
    size: (u32, u32),
    todo: Vec<&'static str>,
    renaming: bool,
    mode: Mode,
    view: View,
    pen: Pen,
    color: [u8; 4],
    edit: u32,
    same: bool,
    guides: bool,
    ps: Option<PStroke>,
    new_set: Option<NewSet>,
}
pub fn new() -> Box<dyn Tab> {
    Box::new(Tiles::fresh())
}
impl Tiles {
    fn fresh() -> Tiles {
        Tiles {
            map: Map::default(),
            seen: Map::default(),
            rev: 0,
            sheets: vec![],
            set: 0,
            layer: 0,
            stamp: Stamp { w: 1, h: 1, tiles: vec![0] },
            tool: Tool::Brush,
            cam: {
                let mut v = crate::ui::canvas2d::View2D::new(crate::ui::canvas2d::Anchor::TopLeft, 2.0, 0.25, 40.0);
                v.pan = vec2(24.0, 24.0);
                v
            },
            grid: true,
            solid_mode: false,
            pal_drag: None,
            rect_from: None,
            undo: vec![],
            redo: vec![],
            stroke: false,
            size: (40, 24),
            todo: vec![],
            renaming: false,
            mode: Mode::Map,
            view: View::Tile,
            pen: Pen::Pencil,
            color: [86, 150, 70, 255],
            edit: 0,
            same: true,
            guides: true,
            ps: None,
            new_set: None,
        }
    }
    fn push_undo(&mut self, s: Snap) {
        self.undo.push(s);
        if self.undo.len() > 80 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }
    fn checkpoint(&mut self) {
        let l = self.map.layers.clone();
        self.push_undo(Snap { layers: Some(l), sheet: None });
    }
    fn sheet_snap(&self, i: usize) -> Option<(usize, Tileset, Arc<Vec<u8>>)> {
        Some((i, self.map.sets.get(i)?.clone(), self.sheets.get(i)?.rgba.clone()))
    }
    fn sheet_checkpoint(&mut self, i: usize) {
        let s = self.sheet_snap(i);
        self.push_undo(Snap { layers: None, sheet: s });
    }
    fn restore(&mut self, s: Snap) -> Snap {
        let cur =
            Snap { layers: s.layers.as_ref().map(|_| self.map.layers.clone()), sheet: s.sheet.as_ref().and_then(|x| self.sheet_snap(x.0)) };
        if let Some(l) = s.layers {
            self.map.layers = l;
            self.layer = self.layer.min(self.map.layers.len().saturating_sub(1));
        }
        if let Some((i, ts, px)) = s.sheet {
            if i < self.sheets.len() {
                self.map.sets[i] = ts;
                self.sheets[i].rgba = px;
                self.sheets[i].stale = true;
                self.encode(i);
            }
        }
        cur
    }
    fn add_sheet(&mut self, p: &std::path::Path) {
        match std::fs::read(p).ok().and_then(|b| crate::imgfmt::decode_rgba(&b).map(|d| (d, b))) {
            Some(((w, h, px), b)) => {
                let tile = if self.map.sets.is_empty() {
                    [16u32, 32, 48, 64, 24, 8].into_iter().find(|t| w % t == 0 && h % t == 0).unwrap_or(16)
                } else {
                    self.map.tile()
                };
                self.map.sets.push(Tileset {
                    name: p.file_stem().map_or_else(|| "Tiles".into(), |s| s.to_string_lossy().to_string()),
                    w,
                    h,
                    tile,
                    ..Tileset::default()
                });
                self.sheets.push(Sheet { png: Arc::new(b), rgba: Arc::new(px), tex: None, stale: false });
                self.set = self.map.sets.len() - 1;
                self.edit = 0;
                self.stamp = Stamp { w: 1, h: 1, tiles: vec![(self.set as i32) << 16] };
            }
            None => notify(Level::Warn, format!("{} is not a picture Kiln can read", p.display())),
        }
    }
    fn open_new_set(&mut self) {
        let n = self.map.sets.len();
        self.new_set = Some(NewSet {
            name: format!("Tileset {}", n + 1),
            tile: if n == 0 { 16 } else { self.map.tile() },
            cols: 8,
            rows: 8,
            template: 0,
            block: true,
        });
    }
    fn create_set(&mut self, n: &NewSet) {
        let (cols, rows) = if n.template == 0 { (n.cols.clamp(1, 64), n.rows.clamp(1, 64)) } else { template_size(n.template) };
        let t = n.tile.clamp(4, 128);
        let (w, h) = (cols * t, rows * t);
        let mut px = vec![0u8; (w * h * 4) as usize];
        if n.template > 0 && n.block {
            for idx in 0..cols * rows {
                let (ox, oy) = ((idx % cols) * t, (idx / cols) * t);
                for y in 0..t {
                    for x in 0..t {
                        if template_inside(n.template, idx, (x as f32 + 0.5) / t as f32, (y as f32 + 0.5) / t as f32) == Some(true) {
                            let i = (((oy + y) * w + ox + x) * 4) as usize;
                            px[i..i + 4].copy_from_slice(&self.color);
                        }
                    }
                }
            }
        }
        let name = if n.name.trim().is_empty() { "Tileset".to_string() } else { n.name.trim().to_string() };
        self.map.sets.push(Tileset { name, w, h, tile: t, template: n.template, ..Tileset::default() });
        self.sheets.push(Sheet { png: Arc::new(vec![]), rgba: Arc::new(px), tex: None, stale: false });
        self.set = self.map.sets.len() - 1;
        self.encode(self.set);
        self.edit = 0;
        self.stamp = Stamp { w: 1, h: 1, tiles: vec![(self.set as i32) << 16] };
        self.mode = Mode::Draw;
        self.view = View::Tile;
    }
    fn encode(&mut self, i: usize) {
        let Some(ts) = self.map.sets.get(i) else { return };
        if let Ok(b) = crate::imgfmt::png(ts.w, ts.h, &self.sheets[i].rgba, image::ExtendedColorType::Rgba8) {
            self.sheets[i].png = Arc::new(b);
        }
    }
    fn px_get(&self, i: usize, x: u32, y: u32) -> [u8; 4] {
        let ts = &self.map.sets[i];
        if x >= ts.w || y >= ts.h {
            return [0; 4];
        }
        let k = ((y * ts.w + x) * 4) as usize;
        self.sheets[i].rgba[k..k + 4].try_into().unwrap_or([0; 4])
    }
    fn px_put(&mut self, i: usize, x: u32, y: u32, c: [u8; 4]) {
        let (w, h) = (self.map.sets[i].w, self.map.sets[i].h);
        if x >= w || y >= h {
            return;
        }
        let k = ((y * w + x) * 4) as usize;
        let s = &mut self.sheets[i];
        Arc::make_mut(&mut s.rgba)[k..k + 4].copy_from_slice(&c);
        s.stale = true;
    }
    fn grow(&mut self, i: usize, dc: u32, dr: u32) {
        let Some(ts) = self.map.sets.get(i).cloned() else { return };
        let snap = Snap { layers: Some(self.map.layers.clone()), sheet: self.sheet_snap(i) };
        self.push_undo(snap);
        let step = ts.tile + ts.spacing;
        let (oc, nw, nh) = (ts.cols(), ts.w + dc * step, ts.h + dr * step);
        let nc = oc + dc;
        let old = self.sheets[i].rgba.clone();
        let mut px = vec![0u8; (nw * nh * 4) as usize];
        for y in 0..ts.h {
            let (a, b, n) = (((y * ts.w) * 4) as usize, ((y * nw) * 4) as usize, (ts.w * 4) as usize);
            px[b..b + n].copy_from_slice(&old[a..a + n]);
        }
        let re = |t: u32| (t / oc) * nc + t % oc;
        let tag = (i as i32) << 16;
        if dc > 0 {
            for l in &mut self.map.layers {
                for c in &mut l.cells {
                    if *c >= 0 && (*c >> 16) as usize == i {
                        *c = tag | re((*c & 0xffff) as u32) as i32;
                    }
                }
            }
            self.map.sets[i].solid = ts.solid.iter().map(|t| re(*t)).collect();
            if self.set == i {
                self.edit = re(self.edit);
            }
            for c in &mut self.stamp.tiles {
                if *c >= 0 && (*c >> 16) as usize == i {
                    *c = tag | re((*c & 0xffff) as u32) as i32;
                }
            }
        }
        self.map.sets[i].w = nw;
        self.map.sets[i].h = nh;
        self.sheets[i].rgba = Arc::new(px);
        self.sheets[i].stale = true;
        self.encode(i);
    }
    fn v2s(&self, v: (i32, i32)) -> Option<(usize, u32, u32, u32, u32)> {
        match self.view {
            View::Tile => {
                let s = self.set;
                let ts = self.map.sets.get(s)?;
                let t = ts.tile as i32;
                let (i, j) = (v.0.div_euclid(t), v.1.div_euclid(t));
                if !(0..3).contains(&i) || !(0..3).contains(&j) {
                    return None;
                }
                let tile = self.ring_tile(ts, i, j)?;
                let (ox, oy) = ts.src(tile);
                Some((s, ox + v.0.rem_euclid(t) as u32, oy + v.1.rem_euclid(t) as u32, ox, oy))
            }
            View::OnMap => {
                let mt = self.map.tile() as i32;
                let (cx, cy) = (v.0.div_euclid(mt), v.1.div_euclid(mt));
                let c = self.map.get(self.layer, cx, cy).filter(|c| *c >= 0).or_else(|| {
                    (0..self.map.layers.len())
                        .rev()
                        .filter(|l| self.map.layers[*l].visible)
                        .find_map(|l| self.map.get(l, cx, cy).filter(|c| *c >= 0))
                })?;
                let (s, tile) = ((c >> 16) as usize, (c & 0xffff) as u32);
                let ts = self.map.sets.get(s)?;
                let (lx, ly) = (v.0.rem_euclid(mt) as u32, v.1.rem_euclid(mt) as u32);
                if lx >= ts.tile || ly >= ts.tile {
                    return None;
                }
                let (ox, oy) = ts.src(tile);
                Some((s, ox + lx, oy + ly, ox, oy))
            }
        }
    }
    fn ring_tile(&self, ts: &Tileset, i: i32, j: i32) -> Option<u32> {
        if self.same || (i, j) == (1, 1) {
            return Some(self.edit);
        }
        let (ex, ey) = ((self.edit % ts.cols()) as i32 + i - 1, (self.edit / ts.cols()) as i32 + j - 1);
        (ex >= 0 && ey >= 0 && ex < ts.cols() as i32 && ey < ts.rows() as i32).then(|| ey as u32 * ts.cols() + ex as u32)
    }
    fn plot_v(&mut self, set: usize, v: (i32, i32), ink: [u8; 4]) {
        if let Some((s, x, y, ..)) = self.v2s(v) {
            if s == set {
                self.px_put(s, x, y, ink);
            }
        }
    }
    fn pen_press(&mut self, v: (i32, i32), erase: bool) {
        let Some((s, x, y, ox, oy)) = self.v2s(v) else { return };
        let ink = if erase || self.pen == Pen::Eraser { [0; 4] } else { self.color };
        match self.pen {
            Pen::Pick => {
                let c = self.px_get(s, x, y);
                if c[3] > 0 {
                    self.color = c;
                }
            }
            Pen::Fill => {
                self.sheet_checkpoint(s);
                self.flood(s, x, y, ox, oy, ink);
                self.encode(s);
            }
            p => {
                self.sheet_checkpoint(s);
                let base = matches!(p, Pen::Line | Pen::Rect).then(|| self.sheets[s].rgba.clone());
                if base.is_none() {
                    self.px_put(s, x, y, ink);
                }
                self.ps = Some(PStroke { set: s, from: v, last: v, base, ink });
            }
        }
    }
    fn pen_drag(&mut self, v: (i32, i32)) {
        let Some((s, from, last, base, ink)) = self.ps.as_ref().map(|p| (p.set, p.from, p.last, p.base.clone(), p.ink)) else { return };
        match base {
            Some(b) => {
                if s < self.sheets.len() {
                    self.sheets[s].rgba = b;
                    self.sheets[s].stale = true;
                }
                for p in if self.pen == Pen::Line { line_pts(from, v) } else { rect_pts(from, v) } {
                    self.plot_v(s, p, ink);
                }
            }
            None => {
                if last != v {
                    for p in line_pts(last, v) {
                        self.plot_v(s, p, ink);
                    }
                }
            }
        }
        if let Some(p) = &mut self.ps {
            p.last = v;
        }
    }
    fn pen_release(&mut self) {
        if let Some(p) = self.ps.take() {
            self.encode(p.set);
        }
    }
    fn flood(&mut self, s: usize, x: u32, y: u32, ox: u32, oy: u32, ink: [u8; 4]) {
        let old = self.px_get(s, x, y);
        if old == ink {
            return;
        }
        let ts = &self.map.sets[s];
        let (t, w, h) = (ts.tile, ts.w, ts.h);
        let px = Arc::make_mut(&mut self.sheets[s].rgba);
        let mut st = vec![(x, y)];
        while let Some((x, y)) = st.pop() {
            if x < ox || y < oy || x >= (ox + t).min(w) || y >= (oy + t).min(h) {
                continue;
            }
            let i = ((y * w + x) * 4) as usize;
            if px[i..i + 4] != old {
                continue;
            }
            px[i..i + 4].copy_from_slice(&ink);
            if x > 0 {
                st.push((x - 1, y));
            }
            if y > 0 {
                st.push((x, y - 1));
            }
            st.extend([(x + 1, y), (x, y + 1)]);
        }
        self.sheets[s].stale = true;
    }
    fn tex(&mut self, ctx: &egui::Context, i: usize) -> Option<egui::TextureId> {
        let (s, set) = (self.sheets.get_mut(i)?, self.map.sets.get(i)?);
        let (rgba, tex) = (&s.rgba, &mut s.tex);
        let img = || egui::ColorImage::from_rgba_unmultiplied([set.w as usize, set.h as usize], rgba);
        if s.stale {
            if let Some(t) = tex.as_mut() {
                t.set(img(), egui::TextureOptions::NEAREST);
            }
            s.stale = false;
        }
        Some(tex.get_or_insert_with(|| ctx.load_texture(format!("tiles_{i}"), img(), egui::TextureOptions::NEAREST)).id())
    }
    fn draw_map(&mut self, ctx: &egui::Context, p: &egui::Painter, org: Pos2, px: f32, clip: Rect) -> Rect {
        let t = self.map.tile() as f32;
        let map_r = Rect::from_min_size(org, vec2(self.map.w as f32, self.map.h as f32) * t * px);
        p.rect_filled(map_r, 0.0, theme::FIELD);
        for li in 0..self.map.layers.len() {
            if !self.map.layers[li].visible {
                continue;
            }
            let op = self.map.layers[li].opacity;
            let mut meshes: HashMap<usize, egui::Mesh> = HashMap::new();
            for (i, c) in self.map.layers[li].cells.iter().enumerate() {
                if *c < 0 {
                    continue;
                }
                let (set, tile) = ((*c >> 16) as usize, (*c & 0xffff) as u32);
                let Some(ts) = self.map.sets.get(set) else { continue };
                let r = Rect::from_min_size(
                    org + vec2((i as u32 % self.map.w) as f32, (i as u32 / self.map.w) as f32) * t * px,
                    vec2(t, t) * px,
                );
                if !r.intersects(clip) {
                    continue;
                }
                let (sx, sy) = ts.src(tile);
                let uv = Rect::from_min_size(
                    pos2(sx as f32 / ts.w as f32, sy as f32 / ts.h as f32),
                    vec2(ts.tile as f32 / ts.w as f32, ts.tile as f32 / ts.h as f32),
                );
                meshes.entry(set).or_default().add_rect_with_uv(r, uv, crate::theme::NO_TINT.gamma_multiply(op));
            }
            for (set, mut m) in meshes {
                if let Some(tid) = self.tex(ctx, set) {
                    m.texture_id = tid;
                    p.add(m);
                }
            }
        }
        map_r
    }
    fn draw_guides(p: &egui::Painter, ts: &Tileset, tile: u32, r: Rect, alpha: u8) {
        if ts.template == 0 {
            return;
        }
        let q = r.size() / 4.0;
        for j in 0..4 {
            for i in 0..4 {
                if template_inside(ts.template, tile, (i as f32 + 0.5) / 4.0, (j as f32 + 0.5) / 4.0) == Some(true) {
                    p.rect_filled(
                        Rect::from_min_size(r.min + vec2(i as f32 * q.x, j as f32 * q.y), q),
                        0.0,
                        crate::theme::a(crate::theme::ACCENT, alpha),
                    );
                }
            }
        }
    }
    fn pen_input(&mut self, ctx: &egui::Context, resp: &egui::Response, to_v: impl Fn(Pos2) -> (i32, i32)) {
        let (pressed, down, released, second) = ctx.input(|i| {
            (
                i.pointer.primary_pressed() || i.pointer.secondary_pressed(),
                i.pointer.primary_down() || i.pointer.secondary_down(),
                i.pointer.any_released(),
                i.pointer.secondary_down(),
            )
        });
        if let Some(q) = resp.interact_pointer_pos().or(resp.hover_pos()) {
            let v = to_v(q);
            if pressed && resp.hovered() {
                self.pen_press(v, second);
            } else if down && self.ps.is_some() {
                self.pen_drag(v);
            }
        }
        if released {
            self.pen_release();
        }
    }
    fn tile_editor(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, rect: Rect, resp: &egui::Response) {
        let p = ui.painter_at(rect);
        let Some(ts) = self.map.sets.get(self.set).cloned() else { return };
        let t = ts.tile as f32;
        let side_w = if rect.width() > 760.0 { (rect.width() * 0.26).clamp(200.0, 320.0) } else { 0.0 };
        let area = Rect::from_min_max(rect.min, pos2(rect.right() - side_w, rect.bottom()));
        let k = ((area.width().min(area.height()) - 64.0) / (3.0 * t)).floor().clamp(1.0, 64.0);
        let blk = 3.0 * t * k;
        let o = area.center() - vec2(blk, blk) / 2.0;
        let block = Rect::from_min_size(o, vec2(blk, blk));
        crate::ui::canvas2d::checker(&p, block, (k * 2.0).max(6.0));
        let tid = self.tex(ctx, self.set);
        for j in 0..3 {
            for i in 0..3 {
                let r = Rect::from_min_size(o + vec2(i as f32, j as f32) * t * k, vec2(t, t) * k);
                let Some(tile) = self.ring_tile(&ts, i, j) else {
                    p.rect_filled(r, 0.0, theme::BACKGROUND);
                    continue;
                };
                let (sx, sy) = ts.src(tile);
                if let Some(tid) = tid {
                    p.image(
                        tid,
                        r,
                        Rect::from_min_size(pos2(sx as f32 / ts.w as f32, sy as f32 / ts.h as f32), vec2(t / ts.w as f32, t / ts.h as f32)),
                        crate::theme::TEXT,
                    );
                }
                if self.guides {
                    Self::draw_guides(&p, &ts, tile, r, if (i, j) == (1, 1) { 34 } else { 18 });
                }
                if (i, j) != (1, 1) {
                    p.rect_filled(r, 0.0, crate::theme::a(crate::theme::BACKGROUND, if self.same { 40 } else { 90 }));
                }
            }
        }
        let mid = Rect::from_min_size(o + vec2(t, t) * k, vec2(t, t) * k);
        if self.grid && k >= 6.0 {
            let g = egui::Stroke::new(1.0, crate::theme::a(crate::theme::BACKGROUND, 50));
            for n in 1..(3 * ts.tile) {
                let d = n as f32 * k;
                p.line_segment([pos2(o.x + d, block.top()), pos2(o.x + d, block.bottom())], g);
                p.line_segment([pos2(block.left(), o.y + d), pos2(block.right(), o.y + d)], g);
            }
        }
        for n in 1..3 {
            let d = n as f32 * t * k;
            let g = Stroke::new(1.0, theme::SEPARATOR);
            p.line_segment([pos2(o.x + d, block.top()), pos2(o.x + d, block.bottom())], g);
            p.line_segment([pos2(block.left(), o.y + d), pos2(block.right(), o.y + d)], g);
        }
        p.rect_stroke(mid, 0.0, Stroke::new(1.5, theme::ACCENT), egui::StrokeKind::Outside);
        p.rect_stroke(block, 0.0, Stroke::new(1.0, theme::SEPARATOR), egui::StrokeKind::Outside);
        let (c, r) = (self.edit % ts.cols(), self.edit / ts.cols());
        p.text(
            pos2(block.left(), block.top() - 8.0),
            egui::Align2::LEFT_BOTTOM,
            format!("Tile {}  ·  column {}, row {}", self.edit + 1, c + 1, r + 1),
            egui::FontId::proportional(crate::theme::text::BODY),
            theme::TEXT_SECONDARY,
        );
        p.text(
            pos2(block.left(), block.bottom() + 8.0),
            egui::Align2::LEFT_TOP,
            if self.same {
                "The ring repeats this tile: draw across an edge and it wraps, so seams line up"
            } else {
                "The ring shows its neighbours in the sheet: you can draw on them too"
            },
            egui::FontId::proportional(crate::theme::text::BODY),
            theme::TEXT_MUTED,
        );
        let to_v = move |q: Pos2| (((q.x - o.x) / k).floor() as i32, ((q.y - o.y) / k).floor() as i32);
        if let Some(q) = resp.hover_pos() {
            let v = to_v(q);
            if block.contains(q) {
                let cr = Rect::from_min_size(o + vec2(v.0 as f32, v.1 as f32) * k, vec2(k, k));
                p.rect_stroke(cr, 0.0, Stroke::new(1.0, crate::theme::TEXT), egui::StrokeKind::Inside);
            }
        }
        self.pen_input(ctx, resp, to_v);
        if side_w > 0.0 {
            let sr = Rect::from_min_max(pos2(area.right() + 8.0, rect.top() + 12.0), pos2(rect.right() - 12.0, rect.bottom() - 12.0));
            p.text(sr.min, egui::Align2::LEFT_TOP, "MAP, LIVE", egui::FontId::proportional(crate::theme::text::SMALL), theme::TEXT_MUTED);
            let mt = self.map.tile() as f32;
            let (mw, mh) = (self.map.w as f32 * mt, self.map.h as f32 * mt);
            let z = (sr.width() / mw).min((sr.height() - 60.0) / mh).max(0.01);
            let mo = pos2(sr.left(), sr.top() + 18.0);
            let mr = self.draw_map(ctx, &p, mo, z, sr);
            p.rect_stroke(mr, 0.0, Stroke::new(1.0, theme::SEPARATOR), egui::StrokeKind::Outside);
            let hit = crate::theme::kit::name(
                ui,
                ui.interact(mr, ui.scope_id().with("tiles_live"), egui::Sense::click()),
                "Click to draw straight on the map",
            )
            .on_hover_text("Click to draw straight on the map");
            if hit.clicked() {
                self.view = View::OnMap;
            }
            if hit.hovered() {
                p.rect_stroke(mr, 0.0, Stroke::new(1.5, theme::ACCENT), egui::StrokeKind::Outside);
            }
        }
    }
    fn sheet_panel(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let draw = self.mode == Mode::Draw;
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Tileset").size(crate::theme::text::SMALL).color(theme::TEXT_MUTED));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let r = theme::tool_button(ui, "plus", false, "Add a tileset", "", "Draw a new one, or import a PNG sheet");
                egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                    if crate::theme::btn(ui, "New tileset…")
                        .on_hover_text("A blank sheet to draw tiles in, or a terrain template")
                        .clicked()
                    {
                        self.todo.push("newset");
                        ui.close();
                    }
                    if crate::theme::btn(ui, "Import a PNG sheet…").clicked() {
                        self.todo.push("sheet");
                        ui.close();
                    }
                });
            });
        });
        if self.map.sets.is_empty() {
            ui.add_space(10.0);
            crate::forge_ui::empty(ui, "plus", "No tileset yet: draw one (+ › New tileset) or import a PNG sheet of equal-sized tiles", "");
            return;
        }
        crate::theme::kit::ComboBox::from_id_salt("tiles_set")
            .width(ui.available_width() - 8.0)
            .selected_text(self.map.sets[self.set].name.clone())
            .show_ui(ui, |ui| {
                for i in 0..self.map.sets.len() {
                    let n = self.map.sets[i].name.clone();
                    if crate::theme::kit::selectable_value(ui, &mut self.set, i, n).clicked() {
                        self.edit = 0;
                    }
                }
            });
        {
            let s = &mut self.map.sets[self.set];
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Tile size").color(theme::TEXT_SECONDARY));
                ui.add(theme::drag_value(&mut s.tile).range(4..=256).suffix(" px"));
                ui.label(egui::RichText::new("gap").color(theme::TEXT_SECONDARY));
                ui.add(theme::drag_value(&mut s.spacing).range(0..=16));
            });
        }
        if draw {
            ui.horizontal(|ui| {
                let i = self.set;
                if theme::quiet_button(ui, "+ Column", "One more column of tiles on the right").clicked() {
                    self.grow(i, 1, 0);
                }
                if theme::quiet_button(ui, "+ Row", "One more row of tiles at the bottom").clicked() {
                    self.grow(i, 0, 1);
                }
            });
            ui.horizontal(|ui| {
                let s = &mut self.map.sets[self.set];
                ui.label(egui::RichText::new("Guides").color(theme::TEXT_SECONDARY));
                crate::theme::kit::ComboBox::from_id_salt("tiles_tpl")
                    .width(110.0)
                    .selected_text(TEMPLATES[s.template.min(2) as usize].1)
                    .show_ui(ui, |ui| {
                        for (v, l, tip) in TEMPLATES {
                            crate::theme::kit::selectable_value(ui, &mut s.template, v, l).on_hover_text(tip);
                        }
                    })
                    .response
                    .on_hover_text(
                        "Which terrain layout this sheet follows: shows where each tile's terrain reaches, and exports a Godot terrain set",
                    );
                crate::forge_ui::toggle(ui, &mut self.guides, "Show", "");
            });
            ui.label(egui::RichText::new("Click the tile to draw. It is also the map brush").small().color(theme::TEXT_MUTED));
        } else {
            ui.horizontal(|ui| {
                theme::segmented(
                    ui,
                    &mut self.solid_mode,
                    &[
                        (false, "Pick tiles", "Click a tile, or drag over several for a stamp"),
                        (true, "Mark solid", "Click tiles to make them block the player (a collision box in Godot). Solid tiles show red"),
                    ],
                );
            });
            ui.label(
                egui::RichText::new(if self.solid_mode {
                    "Click tiles to toggle solid"
                } else {
                    "Click a tile, or drag over several for a stamp"
                })
                .small()
                .color(theme::TEXT_MUTED),
            );
        }
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            let Some(tid) = self.tex(ctx, self.set) else { return };
            let s = self.map.sets[self.set].clone();
            let k = ((ui.available_width() - 8.0) / s.w as f32).clamp(1.0, 8.0).floor().max(1.0);
            let (rect, resp) = ui.allocate_exact_size(vec2(s.w as f32, s.h as f32) * k, egui::Sense::click_and_drag());
            let p = ui.painter();
            crate::ui::canvas2d::checker(p, rect, 4.0);
            p.image(tid, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), crate::theme::NO_TINT);
            let cell = (s.tile + s.spacing) as f32 * k;
            let at = |q: Pos2| {
                (
                    ((q.x - rect.left()) / cell).floor().clamp(0.0, (s.cols() - 1) as f32) as u32,
                    ((q.y - rect.top()) / cell).floor().clamp(0.0, (s.rows() - 1) as f32) as u32,
                )
            };
            let tr = |i: u32, w: u32, h: u32| {
                Rect::from_min_size(
                    rect.min + vec2((i % s.cols()) as f32, (i / s.cols()) as f32) * cell,
                    vec2(w as f32 * cell - s.spacing as f32 * k, h as f32 * cell - s.spacing as f32 * k),
                )
            };
            if self.guides && s.template > 0 {
                for i in 0..s.cols() * s.rows() {
                    Self::draw_guides(p, &s, i, tr(i, 1, 1), 26);
                }
            }
            for i in &s.solid {
                p.rect_filled(tr(*i, 1, 1), 0.0, crate::theme::a(crate::theme::DANGER, 90));
            }
            if draw {
                p.rect_stroke(tr(self.edit, 1, 1), 0.0, Stroke::new(2.0, theme::ACCENT), egui::StrokeKind::Outside);
            } else if self.stamp.tiles.first().is_some_and(|t| (*t >> 16) as usize == self.set) {
                let t0 = (self.stamp.tiles[0] & 0xffff) as u32;
                p.rect_stroke(tr(t0, self.stamp.w, self.stamp.h), 0.0, Stroke::new(2.0, theme::ACCENT), egui::StrokeKind::Outside);
            }
            if let Some(q) = resp.interact_pointer_pos() {
                let (cx, cy) = at(q);
                let set = (self.set as i32) << 16;
                if draw {
                    if resp.clicked() || resp.drag_started() {
                        self.edit = cy * s.cols() + cx;
                        self.stamp = Stamp { w: 1, h: 1, tiles: vec![set | self.edit as i32] };
                    }
                } else if self.solid_mode {
                    if resp.clicked() {
                        let i = cy * s.cols() + cx;
                        let sol = &mut self.map.sets[self.set].solid;
                        if let Some(k) = sol.iter().position(|x| *x == i) {
                            sol.remove(k);
                        } else {
                            sol.push(i);
                        }
                    }
                } else {
                    if resp.drag_started() || resp.clicked() {
                        self.pal_drag = Some((cx, cy));
                    }
                    if let Some((ax, ay)) = self.pal_drag {
                        let (x0, y0, x1, y1) = (ax.min(cx), ay.min(cy), ax.max(cx), ay.max(cy));
                        self.stamp = Stamp {
                            w: x1 - x0 + 1,
                            h: y1 - y0 + 1,
                            tiles: {
                                let cols = s.cols();
                                (y0..=y1).flat_map(|y| (x0..=x1).map(move |x| set | (y * cols + x) as i32)).collect()
                            },
                        };
                        self.edit = y0 * s.cols() + x0;
                        if self.tool == Tool::Erase || self.tool == Tool::Pick {
                            self.tool = Tool::Brush;
                        }
                    }
                }
            }
            if resp.drag_stopped() || resp.clicked() {
                self.pal_drag = None;
            }
        });
    }
    fn layers_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Layers").size(crate::theme::text::SMALL).color(theme::TEXT_MUTED));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::tool_button(ui, "plus", false, "Add a layer", "", "A new empty layer on top").clicked() {
                    self.todo.push("layer");
                }
            });
        });
        ui.add_space(4.0);
        let lh = (ui.available_height() * 0.5).max(120.0);
        theme::scroll_list(ui, "tiles_layers", lh, |ui| {
            for i in (0..self.map.layers.len()).rev() {
                ui.horizontal(|ui| {
                    let on = self.map.layers[i].visible;
                    if ui
                        .add_sized(
                            [22.0, 26.0],
                            crate::theme::kit::Button::new(egui::RichText::new(if on { "●" } else { "○" }).color(if on {
                                theme::ACCENT
                            } else {
                                theme::TEXT_MUTED
                            }))
                            .wrap_mode(egui::TextWrapMode::Extend)
                            .frame(false)
                            .min_size(vec2(22.0, crate::theme::size::CONTROL)),
                        )
                        .on_hover_text(if on { "Shown: click to hide" } else { "Hidden: click to show" })
                        .clicked()
                    {
                        self.map.layers[i].visible = !on;
                    }
                    if i == self.layer && self.renaming {
                        let r = ui.add(crate::theme::kit::TextEdit::singleline(&mut self.map.layers[i].name).desired_width(f32::INFINITY));
                        if !r.has_focus() && !r.lost_focus() {
                            r.request_focus();
                        }
                        if r.lost_focus() {
                            self.renaming = false;
                        }
                    } else {
                        let r = ui
                            .with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
                                ui.add(
                                    crate::theme::kit::Button::selectable(i == self.layer, self.map.layers[i].name.clone())
                                        .min_size(vec2(0.0, crate::theme::size::CONTROL)),
                                )
                            })
                            .inner;
                        if r.double_clicked() {
                            self.layer = i;
                            self.renaming = true;
                        } else if r.clicked() {
                            self.layer = i;
                        }
                        r.context_menu(|ui| {
                            self.layer = i;
                            if crate::theme::btn(ui, "Rename").clicked() {
                                self.renaming = true;
                                ui.close();
                            }
                            if crate::theme::btn(ui, "Move up").clicked() {
                                self.todo.push("up");
                                ui.close();
                            }
                            if crate::theme::btn(ui, "Move down").clicked() {
                                self.todo.push("down");
                                ui.close();
                            }
                            if crate::theme::btn_any(ui, eframe::egui::RichText::new("Delete").color(crate::theme::DANGER)).clicked() {
                                self.todo.push("dellayer");
                                ui.close();
                            }
                        });
                    }
                });
            }
        });
        if self.map.layers.len() > 1 && theme::delete_here(ui) {
            self.todo.push("dellayer");
        }
        ui.horizontal_wrapped(|ui| {
            for (l, id, tip) in [
                ("Up", "up", "Draw it later (above)"),
                ("Down", "down", "Draw it earlier (below)"),
                ("Delete", "dellayer", "Remove the selected layer"),
            ] {
                if theme::quiet_button(ui, l, tip).clicked() {
                    self.todo.push(id);
                }
            }
        });
        if let Some(l) = self.map.layers.get_mut(self.layer) {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Opacity").color(theme::TEXT_SECONDARY));
                ui.add(theme::slider(&mut l.opacity, 0.0..=1.0).show_value(false));
            });
        }
        ui.add_space(6.0);
        ui.separator();
        theme::section(ui, "Map size");
        ui.horizontal(|ui| {
            ui.add(theme::drag_value(&mut self.size.0).range(1..=1024));
            ui.label("×");
            ui.add(theme::drag_value(&mut self.size.1).range(1..=1024));
            ui.label(egui::RichText::new("tiles").color(theme::TEXT_MUTED));
        });
        let changed = (self.size.0, self.size.1) != (self.map.w, self.map.h);
        crate::theme::enabled_group(ui, changed, "The size is what the map already has", |ui| {
            if crate::theme::btn(ui, "Resize the map").on_hover_text("Keeps the tiles at the top left; cuts what falls outside").clicked() {
                self.todo.push("resize");
            }
        });
    }
    fn ink_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.spacing_mut().interact_size = vec2(40.0, 24.0);
            crate::theme::kit::color_edit_button_srgba_unmultiplied(ui, &mut self.color)
                .on_hover_text("Drawing colour. The right mouse button erases");
            let c = self.color;
            ui.label(egui::RichText::new(format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])).monospace().color(theme::TEXT_MUTED));
            let room = (ui.available_width() - 560.0).max(60.0);
            let mut drop = None;
            egui::ScrollArea::horizontal().id_salt("tiles_pal").max_width(room).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for (k, c) in self.map.palette.iter().enumerate() {
                        let (r, resp) = crate::theme::kit::hand_drawn(
                            ui,
                            vec2(18.0, 18.0),
                            egui::Sense::click(),
                            "Click to draw with it, right-click to remove",
                        );
                        ui.painter().rect_filled(r, 2.0, Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]));
                        if *c == self.color {
                            ui.painter().rect_stroke(r, 2.0, Stroke::new(2.0, theme::ACCENT), egui::StrokeKind::Outside);
                        }
                        let resp = resp.on_hover_text("Click to draw with it, right-click to remove");
                        if resp.clicked() {
                            self.color = *c;
                        }
                        if resp.secondary_clicked() {
                            drop = Some(k);
                        }
                    }
                });
            });
            if let Some(k) = drop {
                self.map.palette.remove(k);
            }
            if crate::theme::icon_btn(ui, "plus", "").on_hover_text("Add the drawing colour to the palette").clicked()
                && !self.map.palette.contains(&self.color)
            {
                self.map.palette.push(self.color);
            }
            crate::theme::kit::ComboBox::from_id_salt("tiles_palset").selected_text("Palettes").width(84.0).show_ui(ui, |ui| {
                for (n, cols) in PALETTES {
                    if crate::theme::kit::selectable_label(ui, false, n).clicked() {
                        self.map.palette = cols.iter().map(|c| [c[0], c[1], c[2], 255]).collect();
                    }
                }
                if crate::theme::kit::selectable_label(ui, false, "From this tileset")
                    .on_hover_text("The colours already used in the sheet (up to 32)")
                    .clicked()
                {
                    if let Some(s) = self.sheets.get(self.set) {
                        let mut v: Vec<[u8; 4]> = vec![];
                        for p in s.rgba.chunks_exact(4) {
                            if p[3] > 0 && v.len() < 32 {
                                let c = [p[0], p[1], p[2], 255];
                                if !v.contains(&c) {
                                    v.push(c);
                                }
                            }
                        }
                        if !v.is_empty() {
                            self.map.palette = v;
                        }
                    }
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.view == View::Tile {
                    theme::segmented(
                        ui,
                        &mut self.same,
                        &[
                            (
                                true,
                                "Same tile",
                                "The ring around the tile repeats it, to check and fix seams; drawing across an edge wraps",
                            ),
                            (false, "Neighbours", "The ring shows the tiles next to it in the sheet, and you can draw on them"),
                        ],
                    );
                }
                theme::segmented(
                    ui,
                    &mut self.view,
                    &[
                        (View::Tile, "Tile", "One tile zoomed in, with what is around it"),
                        (View::OnMap, "On the map", "Draw straight on the map: the tile under the pointer changes everywhere it is used"),
                    ],
                );
            });
        });
    }
    fn new_set_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut n) = self.new_set.take() else { return };
        if theme::esc(ctx) {
            return;
        }
        let (mut keep, mut make) = (true, false);
        let map_tile = (!self.map.sets.is_empty()).then(|| self.map.tile());
        window::Window::new("New tileset").room(theme::ROW_H).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.set_width(360.0);
            ui.horizontal(|ui| { ui.label("Name"); let name_box = crate::theme::kit::text_edit_singleline(ui, &mut n.name); theme::autofocus(&name_box); if theme::submitted(ui, &name_box) { make = true; } });
            ui.horizontal(|ui| { ui.label("Tile size"); theme::segmented(ui, &mut n.tile, &[(8, "8", ""), (16, "16", ""), (24, "24", ""), (32, "32", ""), (48, "48", "")]); ui.add(theme::drag_value(&mut n.tile).range(4..=128).suffix(" px")); });
            theme::section(ui, "Layout");
            let tips: Vec<(u8, &str, &str)> = TEMPLATES.to_vec(); theme::segmented(ui, &mut n.template, &tips);
            if n.template == 0 { ui.horizontal(|ui| { ui.add(theme::drag_value(&mut n.cols).range(1..=64)); ui.label("×"); ui.add(theme::drag_value(&mut n.rows).range(1..=64)); ui.label(egui::RichText::new("tiles").color(theme::TEXT_MUTED)); }); }
            else { let (c, r) = template_size(n.template); ui.label(egui::RichText::new(format!("{c} × {r} tiles with guides showing where each tile's terrain reaches. The Godot export fills in the terrain set, so autotiling works there.")).small().color(theme::TEXT_SECONDARY));
                crate::forge_ui::toggle(ui, &mut n.block, "Block in the shapes with the drawing colour", ""); }
            if let Some(t) = map_tile.filter(|t| *t != n.tile) { ui.label(egui::RichText::new(format!("The map uses {t} px tiles; other sizes are scaled on it")).small().color(theme::WARNING)); }
            ui.add_space(6.0);
            window::footer(ui, |ui| { if crate::theme::btn(ui, "Cancel").clicked() { keep = false; } if ui.add(crate::theme::kit::Button::new(egui::RichText::new("Create").strong().color(crate::theme::TEXT)).fill(theme::ACCENT_FILL)).clicked() { make = true; } });
        });
        if make {
            self.create_set(&n);
        } else if keep {
            self.new_set = Some(n);
        }
    }
    fn render(&self) -> (u32, u32, Vec<u8>) {
        let t = self.map.tile();
        let (w, h) = (self.map.w * t, self.map.h * t);
        let mut out = vec![0u8; (w * h * 4) as usize];
        for l in self.map.layers.iter().filter(|l| l.visible) {
            for (i, c) in l.cells.iter().enumerate() {
                if *c < 0 {
                    continue;
                }
                let (set, tile) = ((*c >> 16) as usize, (*c & 0xffff) as u32);
                let (Some(ts), Some(sh)) = (self.map.sets.get(set), self.sheets.get(set)) else { continue };
                let (sx, sy) = ts.src(tile);
                let (mx, my) = ((i as u32 % self.map.w) * t, (i as u32 / self.map.w) * t);
                for y in 0..t {
                    for x in 0..t {
                        if sx + x >= ts.w || sy + y >= ts.h {
                            continue;
                        }
                        let si = (((sy + y) * ts.w + sx + x) * 4) as usize;
                        let a = sh.rgba[si + 3] as f32 / 255.0 * l.opacity;
                        if a <= 0.0 {
                            continue;
                        }
                        let di = (((my + y) * w + mx + x) * 4) as usize;
                        for k in 0..3 {
                            out[di + k] = (sh.rgba[si + k] as f32 * a + out[di + k] as f32 * (1.0 - a)) as u8;
                        }
                        out[di + 3] = ((a + out[di + 3] as f32 / 255.0 * (1.0 - a)) * 255.0) as u8;
                    }
                }
            }
        }
        (w, h, out)
    }
    fn json(&self) -> String {
        let sets: Vec<serde_json::Value> = self.map.sets.iter().map(|s| serde_json::json!({ "name": s.name, "image_width": s.w, "image_height": s.h, "tile": s.tile, "spacing": s.spacing, "template": (["none", "terrain16", "blob47"][s.template.min(2) as usize]), "columns": s.cols(), "count": s.cols() * s.rows(), "solid": s.solid })).collect();
        let layers: Vec<serde_json::Value> = self.map.layers.iter().map(|l| serde_json::json!({ "name": l.name, "visible": l.visible, "opacity": l.opacity, "cells": l.cells.iter().map(|c| if *c < 0 { serde_json::Value::Null } else { serde_json::json!({ "set": c >> 16, "tile": c & 0xffff }) }).collect::<Vec<_>>() })).collect();
        serde_json::to_string_pretty(
            &serde_json::json!({ "width": self.map.w, "height": self.map.h, "tile": self.map.tile(), "tilesets": sets, "layers": layers }),
        )
        .unwrap_or_default()
    }
    fn run(&mut self, what: &str) {
        let name = "map".to_string();
        match what {
            "sheet" => crate::ui::files::pick("tiles_sheet", || {
                crate::ui::files::Dialog::new().set_title("A tileset picture").add_filter("Pictures", &crate::imgfmt::EXTS)
            }),
            "undo" => {
                if let Some(st) = self.undo.pop() {
                    let c = self.restore(st);
                    self.redo.push(c);
                }
            }
            "redo" => {
                if let Some(st) = self.redo.pop() {
                    let c = self.restore(st);
                    self.undo.push(c);
                }
            }
            "newset" => self.open_new_set(),
            "savesheet" => {
                if let (Some(ts), Some(sh)) = (self.map.sets.get(self.set), self.sheets.get(self.set)) {
                    let (n, b) = (format!("{}.png", ts.name.replace(['/', '\\'], "_")), sh.png.to_vec());
                    crate::ui::files::save_bytes(
                        move || {
                            crate::ui::files::Dialog::new()
                                .set_title("Save the tileset as a picture")
                                .add_filter("PNG", &["png"])
                                .set_file_name(&n)
                        },
                        b,
                    );
                }
            }
            "layer" => {
                self.checkpoint();
                self.map.layers.push(Layer {
                    name: format!("Layer {}", self.map.layers.len() + 1),
                    cells: vec![-1; (self.map.w * self.map.h) as usize],
                    ..Layer::default()
                });
                self.layer = self.map.layers.len() - 1;
            }
            "dellayer" => {
                if self.map.layers.len() > 1 {
                    self.checkpoint();
                    self.map.layers.remove(self.layer);
                    self.layer = self.layer.saturating_sub(1);
                }
            }
            "up" => {
                if self.layer + 1 < self.map.layers.len() {
                    self.checkpoint();
                    self.map.layers.swap(self.layer, self.layer + 1);
                    self.layer += 1;
                }
            }
            "down" => {
                if self.layer > 0 {
                    self.checkpoint();
                    self.map.layers.swap(self.layer, self.layer - 1);
                    self.layer -= 1;
                }
            }
            "resize" => {
                self.checkpoint();
                let (w, h) = (self.size.0.clamp(1, 1024), self.size.1.clamp(1, 1024));
                self.map.resize(w, h);
            }
            "png" => {
                let (w, h, px) = self.render();
                match crate::imgfmt::png(w, h, &px, image::ExtendedColorType::Rgba8) {
                    Ok(b) => crate::ui::files::save_bytes(
                        || {
                            crate::ui::files::Dialog::new()
                                .set_title("Save the map as a picture")
                                .add_filter("PNG", &["png"])
                                .set_file_name("map.png")
                        },
                        b,
                    ),
                    Err(e) => notify(Level::Error, e.to_string()),
                }
            }
            "json" => {
                let b = self.json().into_bytes();
                crate::ui::files::save_bytes(
                    || {
                        crate::ui::files::Dialog::new()
                            .set_title("Save the map as JSON")
                            .add_filter("JSON", &["json"])
                            .set_file_name("map.json")
                    },
                    b,
                );
            }
            "csv" => {
                let files: Vec<(String, String)> = self
                    .map
                    .layers
                    .iter()
                    .map(|l| {
                        let firsts: Vec<i32> = self
                            .map
                            .sets
                            .iter()
                            .scan(1i32, |acc, s| {
                                let f = *acc;
                                *acc += (s.cols() * s.rows()) as i32;
                                Some(f)
                            })
                            .collect();
                        (
                            format!("{}.csv", l.name.replace(['/', '\\'], "_")),
                            l.cells
                                .chunks(self.map.w as usize)
                                .map(|row| {
                                    row.iter()
                                        .map(|c| {
                                            if *c < 0 {
                                                "0".to_string()
                                            } else {
                                                (firsts.get((*c >> 16) as usize).copied().unwrap_or(1) + (*c & 0xffff)).to_string()
                                            }
                                        })
                                        .collect::<Vec<_>>()
                                        .join(",")
                                })
                                .collect::<Vec<_>>()
                                .join("\n")
                                + "\n",
                        )
                    })
                    .collect();
                crate::ui::files::save_into(
                    || crate::ui::files::Dialog::new().set_title("Folder for one CSV per layer"),
                    move |dir| {
                        for (n, t) in &files {
                            std::fs::write(dir.join(n), t).map_err(|e| e.to_string()).map_err(anyhow::Error::msg)?;
                        }
                        Ok(format!("Saved {} layers as CSV (0 = empty, then tile numbers across the tilesets, starting at 1)", files.len()))
                    },
                );
            }
            "godot" => {
                if self.map.sets.is_empty() {
                    notify(Level::Warn, "Add a tileset first");
                    return;
                }
                let (tres, tscn) = (self.map.godot_tileset(&name), self.map.godot_scene(&name));
                let pngs: Vec<Vec<u8>> = self.sheets.iter().enumerate().map(|(i, s)| self.map.godot_sheet(i, &s.png, &s.rgba)).collect();
                crate::ui::files::save_into(
                    || crate::ui::files::Dialog::new().set_title("Folder in your Godot project for the map"),
                    move |dir| {
                        let pre: String = crate::ui::files::res_prefix(dir);
                        let swap = |t: &str| t.replace(&format!("res://{name}"), &format!("{pre}{name}"));
                        let (tres, tscn): (String, String) = (swap(&tres), swap(&tscn));
                        let pngs: Vec<Vec<u8>> = pngs;
                        std::fs::write(dir.join(format!("{name}.tres")), &tres).map_err(|e| e.to_string()).map_err(anyhow::Error::msg)?;
                        std::fs::write(dir.join(format!("{name}.tscn")), &tscn).map_err(|e| e.to_string()).map_err(anyhow::Error::msg)?;
                        for (i, b) in pngs.iter().enumerate() {
                            std::fs::write(dir.join(format!("{name}_{i}.png")), b)
                                .map_err(|e| e.to_string())
                                .map_err(anyhow::Error::msg)?;
                        }
                        Ok(format!(
                            "Saved {name}.tscn, {name}.tres and the tileset pictures. If the folder is not the project root, fix the res:// paths"
                        ))
                    },
                );
            }
            _ => {}
        }
    }
}
impl Tab for Tiles {
    fn undo_step(&mut self, redo: bool) -> bool {
        self.todo.push(if redo { "redo" } else { "undo" });
        true
    }
    fn forge_files(&mut self, stem: &str, _cx: &mut TabCtx) -> Vec<crate::auto_export::ForgeFile> {
        if self.map.sets.is_empty() {
            return vec![];
        }
        let Some((project, game)) = crate::auto_export::game_folder() else { return vec![] };
        let res = crate::auto_export::res_dir(&project, &game, "levels");
        let name: String = stem.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect();
        let swap = |t: String| t.replace(&format!("res://{name}"), &format!("{res}/{name}")).into_bytes();
        let mut out = vec![
            crate::auto_export::ForgeFile::new("levels", format!("{name}.tres"), swap(self.map.godot_tileset(&name))),
            crate::auto_export::ForgeFile::new("levels", format!("{name}.tscn"), swap(self.map.godot_scene(&name))),
        ];
        for (i, sheet) in self.sheets.iter().enumerate() {
            out.push(crate::auto_export::ForgeFile::new(
                "levels",
                format!("{name}_{i}.png"),
                self.map.godot_sheet(i, &sheet.png, &sheet.rgba),
            ));
        }
        out
    }
    fn assets(&self) -> Vec<crate::project::assets::Provided> {
        self.map
            .sets
            .iter()
            .enumerate()
            .filter_map(|(i, set)| {
                let sheet = self.sheets.get(i)?;
                let png = sheet.png.clone();
                if png.is_empty() {
                    return None;
                }
                let file = format!("{}.png", crate::gfx::scene3d::glb::slug(&set.name));
                Some(crate::project::assets::Provided {
                    source: "tiles".into(),
                    kind: crate::project::assets::Kind::Tex,
                    name: format!("Tileset {}", set.name),
                    detail: format!("{}x{} tiles of {} px", set.cols(), set.rows(), set.tile),
                    files: std::sync::Arc::new(move || vec![(file.clone(), png.to_vec())]),
                })
            })
            .collect()
    }
    fn id(&self) -> &'static str {
        "tiles"
    }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        let cols: [[u8; 3]; 8] = [
            [86, 150, 70],
            [78, 140, 64],
            [150, 110, 70],
            [128, 128, 132],
            [60, 120, 190],
            [214, 190, 130],
            [86, 150, 70],
            [110, 110, 116],
        ];
        let (n, t) = (8u32, 16u32);
        let mut px = vec![0u8; (n * t * t * 4) as usize];
        for k in 0..n {
            for y in 0..t {
                for x in 0..t {
                    let hsh = ((x * 73 + y * 151 + k * 31) ^ (x * y + k)) % 17;
                    let mut c = cols[k as usize];
                    let d = hsh as i32 - 8;
                    for ch in &mut c {
                        *ch = (*ch as i32 + d * 2).clamp(0, 255) as u8;
                    }
                    if k == 6 && (x % 6 == 2 && y % 5 == 2) {
                        c = [230, 120, 160];
                    }
                    if k == 7 && (x as i32 - 8).pow(2) + (y as i32 - 9).pow(2) < 30 {
                        c = [90, 90, 96];
                    }
                    if k == 4 && y % 6 == 0 && (x + y) % 4 < 2 {
                        c = [120, 170, 230];
                    }
                    let i = ((y * n * t + k * t + x) * 4) as usize;
                    px[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
                }
            }
        }
        let p = std::env::temp_dir().join("kiln_sample_tiles.png");
        if let Ok(b) = crate::imgfmt::png(n * t, t, &px, image::ExtendedColorType::Rgba8) {
            let _ = std::fs::write(&p, b);
            self.add_sheet(&p);
        }
        let (w, h) = (self.map.w as i32, self.map.h as i32);
        let cell = |x: i32, y: i32| -> i32 {
            let pond = ((x - 28) * (x - 28)) as f32 / 30.0 + ((y - 8) * (y - 8)) as f32 / 12.0 < 1.0;
            let sand = ((x - 28) * (x - 28)) as f32 / 46.0 + ((y - 8) * (y - 8)) as f32 / 20.0 < 1.0;
            if pond {
                4
            } else if sand {
                5
            } else if (y - 14 - (x / 6) % 2).abs() <= 1 {
                2
            } else if (x * 7 + y * 3) % 11 == 0 {
                1
            } else {
                0
            }
        };
        self.map.layers[0].cells = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| cell(x, y)).collect();
        if crate::dev_env("KILN_TILES_DRAW").is_ok() {
            self.mode = Mode::Draw;
            self.edit = 4;
            self.same = crate::dev_env("KILN_TILES_DRAW").is_ok_and(|v| v != "n");
        }
        let mut det = Layer { name: "Details".into(), cells: vec![-1; (w * h) as usize], ..Layer::default() };
        for (x, y, k) in [(5, 4, 6), (6, 5, 6), (12, 20, 7), (19, 6, 6), (34, 18, 7), (8, 19, 6), (22, 21, 6), (37, 3, 7)] {
            det.cells[(y * w + x) as usize] = k;
        }
        self.map.layers.push(det);
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        if !self.map.layers.is_empty()
            && !ui.ctx().text_edit_focused()
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F2))
        {
            self.renaming = true;
        }
        let ctx = ui.ctx().clone();
        if let Some(p) = crate::ui::files::take("tiles_sheet") {
            self.add_sheet(&p);
        }
        for (k, v) in mailbox::take("tiles") {
            if k != "sheet" {
                continue;
            }
            let Ok(j) = serde_json::from_str::<serde_json::Value>(&v) else { continue };
            let Some(path) = j["path"].as_str() else { continue };
            let n = self.map.sets.len();
            self.add_sheet(std::path::Path::new(path));
            if self.map.sets.len() > n {
                if let Some(t) = j["tile"].as_u64() {
                    self.map.sets[n].tile = (t as u32).clamp(4, 256);
                }
                if let Some(nm) = j["name"].as_str() {
                    self.map.sets[n].name = nm.to_string();
                }
                notify(Level::Success, "The sprite is a tileset in Tiles now");
            }
        }
        self.layer = self.layer.min(self.map.layers.len().saturating_sub(1));
        self.set = self.set.min(self.map.sets.len().saturating_sub(1));
        if let Some(ts) = self.map.sets.get(self.set) {
            self.edit = self.edit.min(ts.cols() * ts.rows() - 1);
        }
        let draw = self.mode == Mode::Draw;
        if !ctx.text_edit_focused() {
            ctx.input_mut(|i| {
                use egui::{Key, Modifiers};
                if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) {
                    self.todo.push("redo");
                } else if i.consume_key(Modifiers::COMMAND, Key::Z) {
                    self.todo.push("undo");
                }
                if draw {
                    for (t, _, k) in PENS {
                        if Key::from_name(k).is_some_and(|k| i.modifiers.is_none() && i.key_pressed(k)) {
                            self.pen = t;
                        }
                    }
                } else {
                    for (t, _, k) in TOOLS {
                        if Key::from_name(k).is_some_and(|k| i.modifiers.is_none() && i.key_pressed(k)) {
                            self.tool = t;
                        }
                    }
                }
            });
        }
        let mut exp = None;
        let mut more: Vec<&'static str> = vec![];
        let has = !self.map.sets.is_empty();
        theme::top_bar(
            ui,
            "tiles",
            |ui| {
                theme::segmented(
                    ui,
                    &mut self.mode,
                    &[
                        (Mode::Map, "Map", "Paint the map with tiles"),
                        (
                            Mode::Draw,
                            "Draw tiles",
                            "Paint the pixels of the tiles themselves; every place a tile is used on the map updates live",
                        ),
                    ],
                );
                ui.add_space(8.0);
                if draw {
                    let items: Vec<(Pen, &str, String)> =
                        PENS.iter().map(|(t, n, k)| (*t, *n, format!("{n} ({k}). The right mouse button erases with any tool"))).collect();
                    let refs: Vec<(Pen, &str, &str)> = items.iter().map(|(t, n, tip)| (*t, *n, tip.as_str())).collect();
                    theme::segmented(ui, &mut self.pen, &refs);
                } else {
                    let items: Vec<(Tool, &str, String)> =
                        TOOLS.iter().map(|(t, n, k)| (*t, *n, format!("{n} ({k}). The right mouse button erases with any tool"))).collect();
                    let refs: Vec<(Tool, &str, &str)> = items.iter().map(|(t, n, tip)| (*t, *n, tip.as_str())).collect();
                    theme::segmented(ui, &mut self.tool, &refs);
                }
                ui.add_space(8.0);
                ui.add_space(4.0);
                if ui
                    .add(crate::theme::kit::Button::selectable(self.grid, "Grid").min_size(vec2(0.0, 28.0)))
                    .on_hover_text(if draw { "Pixel grid in the tile" } else { "Show the tile grid on the map" })
                    .clicked()
                {
                    self.grid = !self.grid;
                }
            },
            |ui| {
                exp = Some(theme::primary_button(ui, "export", "Export", "A Godot scene, a PNG of the map, JSON or CSV"));
                theme::more_menu(ui, "Map", |ui| {
                    if crate::theme::btn(ui, "New tileset…")
                        .on_hover_text("A blank sheet to draw tiles in, or a terrain template")
                        .clicked()
                    {
                        more.push("newset");
                        ui.close();
                    }
                    if crate::theme::btn(ui, "Import a PNG sheet…").clicked() {
                        more.push("sheet");
                        ui.close();
                    }
                    if ui
                        .add_enabled(has, crate::theme::kit::Button::new("Save this tileset as PNG…"))
                        .on_disabled_hover_text("Make or import a tileset first")
                        .clicked()
                    {
                        more.push("savesheet");
                        ui.close();
                    }
                    ui.separator();
                    if crate::theme::btn(ui, "Add a layer").clicked() {
                        more.push("layer");
                        ui.close();
                    }
                });
            },
        );
        self.todo.extend(more);
        if let Some(r) = exp {
            crate::theme::export_window(&r, |ui| {
                theme::section(ui, "Game engine");
                if ui.add_enabled(has, crate::theme::kit::Button::new("Godot scene (TileMapLayer + TileSet)…")).on_hover_text("One TileMapLayer per layer, a TileSet with the solid tiles as collisions and terrain templates as terrain sets, and the tileset pictures").on_disabled_hover_text("Add a tileset first").clicked() { self.todo.push("godot"); ui.close(); }
                theme::section(ui, "Files");
                for (l, id, tip) in [
                    ("PNG of the whole map…", "png", "Every visible layer drawn into one picture"),
                    ("JSON…", "json", "Size, tilesets and every layer's tiles, for your own loader"),
                    ("CSV, one per layer…", "csv", "0 = empty, then tile numbers across the tilesets starting at 1 (Tiled style)"),
                    ("This tileset as PNG…", "savesheet", "The sheet of the tileset shown on the left"),
                ] {
                    if ui
                        .add_enabled(id != "savesheet" || has, crate::theme::kit::Button::new(l))
                        .on_disabled_hover_text("Make or import a tileset first")
                        .on_hover_text(tip)
                        .clicked()
                    {
                        self.todo.push(id);
                        ui.close();
                    }
                }
            });
        }
        self.new_set_dialog(&ctx);
        let w = ui.available_width();
        egui::Panel::left("tiles_sets")
            .default_size((w * 0.24).clamp(240.0, 380.0))
            .size_range(200.0..=560.0)
            .frame(theme::card())
            .show(ui, |ui| theme::fixed_panel(ui, |ui| self.sheet_panel(ui, &ctx)));
        if draw {
            egui::Panel::bottom("tiles_ink").frame(theme::bar_card()).show(ui, |ui| self.ink_bar(ui));
        } else {
            egui::Panel::right("tiles_layers")
                .default_size((w * 0.17).clamp(200.0, 260.0))
                .size_range(170.0..=320.0)
                .frame(theme::card())
                .show(ui, |ui| theme::fixed_panel(ui, |ui| self.layers_panel(ui)));
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::BACKGROUND)).show(ui, |ui| {
            let (rect, resp) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
            crate::wallpaper::exclude(rect);
            if self.map.sets.is_empty() {
                match theme::empty_state(
                    ui,
                    rect,
                    "Start a tileset",
                    "Draw tiles or import a PNG sheet.",
                    &["New tileset…", "Import a PNG sheet…"],
                ) {
                    Some(0) => self.open_new_set(),
                    Some(_) => self.todo.push("sheet"),
                    None => {}
                }
                return;
            }
            if draw && self.view == View::Tile {
                self.tile_editor(ui, &ctx, rect, &resp);
                return;
            }
            let p = ui.painter_at(rect);
            let t = self.map.tile() as f32;
            let panning = self.cam.input(ui, &resp, rect);
            let z = self.cam.zoom;
            let org = rect.min + self.cam.pan;
            let map_r = self.draw_map(&ctx, &p, org, z, rect);
            if self.grid && t * z >= 6.0 {
                crate::ui::canvas2d::unit_grid(
                    &p,
                    map_r,
                    self.map.w as u32,
                    self.map.h as u32,
                    t * z,
                    Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 14)),
                );
            }
            p.rect_stroke(map_r, 0.0, Stroke::new(1.0, theme::SEPARATOR), egui::StrokeKind::Outside);
            let note = |p: &egui::Painter, t: String| {
                let g = p.layout_no_wrap(t, egui::FontId::proportional(crate::theme::text::BODY), theme::TEXT_SECONDARY);
                let r = Rect::from_min_size(rect.left_bottom() + vec2(8.0, -8.0 - g.size().y - 6.0), g.size() + vec2(12.0, 6.0));
                p.rect_filled(r, 4.0, crate::theme::a(crate::theme::BACKGROUND, 170));
                p.galley(r.min + vec2(6.0, 3.0), g, theme::TEXT_SECONDARY);
            };
            let info = |cell: Option<(i32, i32)>| {
                format!(
                    "{}{} × {} tiles · {:.0}%{}",
                    cell.map_or(String::new(), |c| format!("x {}  y {}   ", c.0, c.1)),
                    self.map.w,
                    self.map.h,
                    z * 100.0,
                    if draw { "   ·   drawing on the tiles: every use of a tile changes" } else { "" }
                )
            };
            if panning {
                return;
            }
            let Some(q) = resp.hover_pos().or(resp.interact_pointer_pos()) else {
                note(&p, info(None));
                return;
            };
            let cell = (((q.x - org.x) / (t * z)).floor() as i32, ((q.y - org.y) / (t * z)).floor() as i32);
            note(&p, info(Some(cell)));
            if draw {
                let to_v = move |q: Pos2| (((q.x - org.x) / z).floor() as i32, ((q.y - org.y) / z).floor() as i32);
                let v = to_v(q);
                if map_r.contains(q) {
                    p.rect_stroke(
                        Rect::from_min_size(org + vec2(cell.0 as f32, cell.1 as f32) * t * z, vec2(t, t) * z),
                        0.0,
                        Stroke::new(1.0, crate::theme::a(crate::theme::ACCENT, 140)),
                        egui::StrokeKind::Inside,
                    );
                    p.rect_stroke(
                        Rect::from_min_size(org + vec2(v.0 as f32, v.1 as f32) * z, vec2(z, z)),
                        0.0,
                        Stroke::new(1.0, crate::theme::TEXT),
                        egui::StrokeKind::Inside,
                    );
                }
                self.pen_input(&ctx, &resp, to_v);
                return;
            }
            let ghost = Rect::from_min_size(
                org + vec2(cell.0 as f32, cell.1 as f32) * t * z,
                vec2(self.stamp.w as f32, self.stamp.h as f32) * t * z,
            );
            p.rect_stroke(ghost, 0.0, Stroke::new(1.5, theme::ACCENT), egui::StrokeKind::Inside);
            let (down, second, pressed, released) = ctx.input(|i| {
                (
                    i.pointer.primary_down() || i.pointer.secondary_down(),
                    i.pointer.secondary_down(),
                    i.pointer.primary_pressed() || i.pointer.secondary_pressed(),
                    i.pointer.any_released(),
                )
            });
            if !resp.hovered() && !self.stroke {
                return;
            }
            let l = self.layer;
            match (self.tool, second) {
                (Tool::Pick, false) => {
                    if pressed {
                        if let Some(v) = self.map.get(l, cell.0, cell.1).filter(|v| *v >= 0) {
                            self.stamp = Stamp { w: 1, h: 1, tiles: vec![v] };
                            self.set = (v >> 16) as usize;
                            self.edit = (v & 0xffff) as u32;
                            self.tool = Tool::Brush;
                        }
                    }
                }
                (Tool::Fill, false) => {
                    if pressed {
                        self.checkpoint();
                        let st = self.stamp.clone();
                        self.map.fill(l, cell.0, cell.1, &st);
                    }
                }
                (Tool::Fill, true) => {
                    if pressed {
                        self.checkpoint();
                        self.map.fill(l, cell.0, cell.1, &Stamp { w: 1, h: 1, tiles: vec![-1] });
                    }
                }
                (Tool::Rect, er) => {
                    if pressed {
                        self.checkpoint();
                        self.rect_from = Some(cell);
                    }
                    if let Some(a) = self.rect_from {
                        let (x0, y0, x1, y1) = (a.0.min(cell.0), a.1.min(cell.1), a.0.max(cell.0), a.1.max(cell.1));
                        p.rect_stroke(
                            Rect::from_min_max(
                                org + vec2(x0 as f32, y0 as f32) * t * z,
                                org + vec2(x1 as f32 + 1.0, y1 as f32 + 1.0) * t * z,
                            ),
                            0.0,
                            Stroke::new(2.0, if er { theme::DANGER } else { theme::ACCENT }),
                            egui::StrokeKind::Inside,
                        );
                        if released {
                            for y in y0..=y1 {
                                for x in x0..=x1 {
                                    let v = if er { -1 } else { Map::stamp_at(&self.stamp, x0, y0, x, y) };
                                    self.map.set(l, x, y, v);
                                }
                            }
                            self.rect_from = None;
                        }
                    }
                }
                (tool, er) => {
                    if pressed {
                        self.checkpoint();
                        self.stroke = true;
                    }
                    if down && self.stroke {
                        if er || tool == Tool::Erase {
                            self.map.set(l, cell.0, cell.1, -1);
                        } else {
                            for dy in 0..self.stamp.h as i32 {
                                for dx in 0..self.stamp.w as i32 {
                                    let v = self.stamp.tiles[(dy * self.stamp.w as i32 + dx) as usize];
                                    self.map.set(l, cell.0 + dx, cell.1 + dy, v);
                                }
                            }
                        }
                    }
                }
            }
            if released {
                self.stroke = false;
            }
        });
        for t in std::mem::take(&mut self.todo) {
            self.run(t);
        }
        if self.map != self.seen || self.ps.is_some() {
            self.rev += 1;
            self.seen = self.map.clone();
        }
    }
    fn help(&self) -> &'static str {
        "Add a tileset (draw a new one, or import a PNG sheet), click a tile or drag over several, then paint on the map\nDraw tiles: B pencil, E eraser, G fill, L line, R box, I picker; Tile view (with Same tile / Neighbours around it) or On the map\nB brush, E eraser, G fill, R box, I picker; the right mouse button erases with any tool\nScroll zooms, middle mouse drag moves the map; Ctrl+Z / Ctrl+Shift+Z undo / redo\nTilesets on the left, layers on the right: the top of the list is drawn on top\nMark solid tiles: those tiles collide in Godot\nExport: Godot scene with TileMapLayer nodes and a TileSet, a PNG of the map, JSON, or CSV per layer"
    }
    fn open_path_active(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool {
        if p.extension().and_then(|e| e.to_str()).is_some_and(|e| crate::imgfmt::is_ext(e)) {
            self.add_sheet(p);
            self.rev += 1;
            true
        } else {
            false
        }
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        if self.map == Map::default() {
            return vec![];
        }
        let mut v = vec![("map.json".to_string(), serde_json::to_vec(&self.map).unwrap_or_default())];
        for (i, s) in self.sheets.iter().enumerate() {
            v.push((format!("set/{i}.png"), s.png.to_vec()));
        }
        v
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let rev = self.rev + 1;
        *self = Tiles { rev, ..Tiles::fresh() };
        self.map = e.get("map.json").and_then(|b| crate::project::parse(b)).unwrap_or_default();
        for i in 0..self.map.sets.len() {
            let b = e.get(&format!("set/{i}.png")).cloned().unwrap_or_default();
            let px = crate::imgfmt::decode_rgba(&b)
                .map(|d| d.2)
                .unwrap_or_else(|| vec![0; (self.map.sets[i].w * self.map.sets[i].h * 4) as usize]);
            self.sheets.push(Sheet { png: Arc::new(b), rgba: Arc::new(px), tex: None, stale: false });
        }
        let n = (self.map.w * self.map.h) as usize;
        for l in &mut self.map.layers {
            l.cells.resize(n, -1);
        }
        self.size = (self.map.w, self.map.h);
        self.seen = self.map.clone();
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool {
        let rev = self.rev + 1;
        *self = Tiles { rev, ..Tiles::fresh() };
        true
    }
    fn revision(&self) -> Option<u64> {
        Some(self.rev)
    }
    fn commands(&self) -> Vec<(String, String)> {
        [
            ("New tileset", "newset"),
            ("Import a tileset", "sheet"),
            ("Save tileset as PNG", "savesheet"),
            ("Add a layer", "layer"),
            ("Export Godot scene", "godot"),
            ("Export map as PNG", "png"),
            ("Export JSON", "json"),
            ("Export CSV per layer", "csv"),
        ]
        .iter()
        .map(|(l, i)| (l.to_string(), i.to_string()))
        .collect()
    }
    fn run_command(&mut self, id: &str) {
        if let Some(t) = ["newset", "sheet", "savesheet", "layer", "godot", "png", "json", "csv"].iter().find(|t| **t == id) {
            self.todo.push(t);
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/tiles/tabs/tiles/tests.rs"]
mod tests;
