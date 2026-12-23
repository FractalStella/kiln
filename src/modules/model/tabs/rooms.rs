use crate::{
    modules::{Level, Tab, TabCtx, notify},
    theme,
};
use anyhow::Context as _;
use eframe::egui::{self, Color32, Rect, pos2, vec2};
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::Arc};
const LIB_TAB: &[crate::ui::dock::PanelTab<'static>] =
    &[crate::ui::dock::PanelTab { glyph: "library", name: "Rooms", colour: theme::GROUP_2 }];
const PROPS_TAB: &[crate::ui::dock::PanelTab<'static>] =
    &[crate::ui::dock::PanelTab { glyph: "obj", name: "Properties", colour: theme::GROUP_6 }];
mod plan;
fn shot_mode() -> u8 {
    1
}

const PATTERNS: [&str; 5] = ["Plain", "Planks", "Tiles", "Stripes", "Checker"];
const CAMS: [&str; 6] = ["Front", "Corner left", "Corner right", "Low", "High", "Free"];
const LIGHTS: [&str; 3] = ["Day", "Evening", "Night"];
const SIZES: [(u32, u32); 3] = [(1280, 720), (1920, 1080), (2560, 1440)];
const KINDS: [(&str, &str, bool, [u8; 3], [u8; 3]); 19] = [
    ("Bed", "Bedroom", false, [120, 150, 200], [150, 105, 70]),
    ("Nightstand", "Bedroom", false, [150, 105, 70], [60, 50, 45]),
    ("Wardrobe", "Bedroom", false, [160, 118, 80], [60, 50, 45]),
    ("Sofa", "Living", false, [170, 80, 70], [90, 70, 60]),
    ("Armchair", "Living", false, [90, 120, 100], [90, 70, 60]),
    ("TV", "Living", false, [40, 40, 44], [110, 80, 60]),
    ("Rug", "Living", false, [170, 120, 90], [120, 70, 50]),
    ("Plant", "Living", false, [70, 140, 70], [170, 110, 80]),
    ("Bookcase", "Living", false, [140, 100, 66], [180, 80, 60]),
    ("Table", "Kitchen and study", false, [160, 118, 80], [120, 86, 60]),
    ("Chair", "Kitchen and study", false, [160, 118, 80], [120, 86, 60]),
    ("Desk", "Kitchen and study", false, [180, 150, 110], [80, 70, 64]),
    ("Counter", "Kitchen and study", false, [200, 196, 188], [110, 90, 70]),
    ("Window", "On the walls", true, [235, 235, 230], [150, 190, 230]),
    ("Door", "On the walls", true, [150, 108, 72], [200, 180, 120]),
    ("Painting", "On the walls", true, [190, 130, 90], [70, 50, 40]),
    ("Wall shelf", "On the walls", true, [150, 110, 76], [180, 80, 60]),
    ("Floor lamp", "Lights", false, [245, 220, 170], [50, 46, 44]),
    ("Ceiling light", "Lights", false, [250, 240, 220], [200, 200, 200]),
];

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
struct Surface {
    color: [u8; 3],
    pattern: u8,
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
struct Item {
    kind: u8,
    x: f32,
    z: f32,
    rot: f32,
    scale: f32,
    lift: f32,
    tall: f32,
    color: [u8; 3],
    color2: [u8; 3],
    on: bool,
    mesh: Option<usize>,
}
impl Default for Item {
    fn default() -> Self {
        Item {
            kind: 0,
            x: 2.0,
            z: 2.0,
            rot: 0.0,
            scale: 1.0,
            lift: 0.0,
            tall: 1.0,
            color: [200, 200, 200],
            color2: [120, 90, 60],
            on: true,
            mesh: None,
        }
    }
}
impl Default for Surface {
    fn default() -> Self {
        Surface { color: [180, 170, 150], pattern: 0 }
    }
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
struct Doc {
    #[serde(default)]
    plan: plan::Plan,
    #[serde(default = "shot_mode")]
    mode: u8,
    w: f32,
    d: f32,
    h: f32,
    floor: Surface,
    walls: Surface,
    ceiling: bool,
    items: Vec<Item>,
    cam: u8,
    fov: f32,
    light: u8,
    size: u8,
    orbit: [f32; 3],
    #[serde(default)]
    lift: f32,
    snap: bool,
    style: u8,
    guides: bool,
    guides_file: bool,
}
impl Default for Doc {
    fn default() -> Self {
        Doc {
            plan: Default::default(),
            mode: 0,
            w: 5.0,
            d: 4.0,
            h: 2.7,
            floor: Surface { color: [150, 108, 74], pattern: 1 },
            walls: Surface { color: [214, 200, 178], pattern: 0 },
            ceiling: true,
            items: starter(),
            cam: 1,
            fov: 60.0,
            light: 1,
            size: 1,
            orbit: [-30.0, 28.0, 1.25],
            lift: 0.0,
            snap: true,
            style: 0,
            guides: false,
            guides_file: true,
        }
    }
}
fn starter() -> Vec<Item> {
    let it = |kind: u8, x: f32, z: f32, rot: f32| {
        let k = KINDS[kind as usize];
        Item { kind, x, z, rot, color: k.3, color2: k.4, ..Item::default() }
    };
    vec![
        it(0, 1.4, 3.1, 0.0),
        it(1, 2.65, 3.6, 0.0),
        it(13, 3.7, 4.0, 0.0),
        it(6, 1.9, 2.0, 0.0),
        it(8, 4.6, 2.4, -90.0),
        it(17, 4.4, 3.6, 0.0),
        it(15, 1.4, 4.0, 0.0),
        it(7, 0.35, 0.9, 0.0),
    ]
}

struct Part {
    lo: Vec3,
    hi: Vec3,
    slot: u8,
}
fn b(lo: [f32; 3], hi: [f32; 3], slot: u8) -> Part {
    Part { lo: Vec3::from(lo), hi: Vec3::from(hi), slot }
}
fn parts(kind: u8) -> Vec<Part> {
    match kind {
        0 => vec![
            b([-0.75, 0.0, -1.0], [0.75, 0.32, 1.0], 1),
            b([-0.72, 0.32, -0.95], [0.72, 0.52, 0.95], 2),
            b([-0.74, 0.5, -0.95], [0.74, 0.58, 0.3], 0),
            b([-0.6, 0.52, 0.5], [-0.06, 0.66, 0.85], 2),
            b([0.06, 0.52, 0.5], [0.6, 0.66, 0.85], 2),
            b([-0.78, 0.0, 0.96], [0.78, 1.05, 1.04], 1),
        ],
        1 => vec![b([-0.25, 0.0, -0.22], [0.25, 0.55, 0.22], 0), b([-0.22, 0.3, -0.23], [0.22, 0.32, -0.22], 3)],
        2 => vec![
            b([-0.6, 0.0, -0.3], [0.6, 2.05, 0.3], 0),
            b([-0.01, 0.1, -0.31], [0.01, 1.95, -0.3], 3),
            b([-0.08, 0.95, -0.33], [-0.04, 1.15, -0.3], 1),
            b([0.04, 0.95, -0.33], [0.08, 1.15, -0.3], 1),
        ],
        3 => vec![
            b([-1.0, 0.1, -0.45], [1.0, 0.45, 0.45], 0),
            b([-1.0, 0.45, 0.2], [1.0, 0.9, 0.45], 0),
            b([-1.0, 0.1, -0.45], [-0.82, 0.65, 0.45], 0),
            b([0.82, 0.1, -0.45], [1.0, 0.65, 0.45], 0),
            b([-0.95, 0.0, -0.4], [0.95, 0.1, 0.4], 1),
        ],
        4 => vec![
            b([-0.42, 0.1, -0.42], [0.42, 0.45, 0.42], 0),
            b([-0.42, 0.45, 0.22], [0.42, 0.95, 0.42], 0),
            b([-0.42, 0.1, -0.42], [-0.3, 0.65, 0.42], 0),
            b([0.3, 0.1, -0.42], [0.42, 0.65, 0.42], 0),
            b([-0.38, 0.0, -0.38], [0.38, 0.1, 0.38], 1),
        ],
        5 => vec![
            b([-0.55, 0.0, -0.18], [0.55, 0.45, 0.18], 1),
            b([-0.62, 0.5, -0.04], [0.62, 1.2, 0.04], 0),
            b([-0.58, 0.54, -0.045], [0.58, 1.16, -0.04], 3),
        ],
        6 => vec![b([-0.9, 0.0, -1.2], [0.9, 0.012, 1.2], 0), b([-0.8, 0.012, -1.1], [0.8, 0.016, 1.1], 1)],
        7 => vec![
            b([-0.18, 0.0, -0.18], [0.18, 0.35, 0.18], 1),
            b([-0.32, 0.35, -0.32], [0.32, 0.7, 0.32], 0),
            b([-0.24, 0.7, -0.24], [0.24, 1.05, 0.24], 0),
            b([-0.14, 1.05, -0.14], [0.14, 1.3, 0.14], 0),
        ],
        8 => {
            let mut v = vec![b([-0.5, 0.0, -0.17], [0.5, 1.9, 0.17], 0)];
            for (k, y) in [0.08f32, 0.52, 0.96, 1.4].iter().enumerate() {
                for i in 0..9 {
                    let x = -0.44 + i as f32 * 0.098;
                    let tall = 0.3 + ((i * 7 + k * 3) % 5) as f32 * 0.02;
                    v.push(b(
                        [x, *y, -0.18],
                        [x + 0.08, y + tall, -0.12],
                        if (i + k) % 3 == 0 {
                            1
                        } else if (i + k) % 3 == 1 {
                            3
                        } else {
                            2
                        },
                    ));
                }
            }
            v
        }
        9 => vec![
            b([-0.8, 0.72, -0.45], [0.8, 0.78, 0.45], 0),
            b([-0.75, 0.0, -0.4], [-0.69, 0.72, -0.34], 1),
            b([0.69, 0.0, -0.4], [0.75, 0.72, -0.34], 1),
            b([-0.75, 0.0, 0.34], [-0.69, 0.72, 0.4], 1),
            b([0.69, 0.0, 0.34], [0.75, 0.72, 0.4], 1),
        ],
        10 => vec![
            b([-0.22, 0.43, -0.22], [0.22, 0.48, 0.22], 0),
            b([-0.22, 0.48, 0.18], [0.22, 0.95, 0.22], 0),
            b([-0.2, 0.0, -0.2], [-0.16, 0.43, -0.16], 1),
            b([0.16, 0.0, -0.2], [0.2, 0.43, -0.16], 1),
            b([-0.2, 0.0, 0.16], [-0.16, 0.43, 0.2], 1),
            b([0.16, 0.0, 0.16], [0.2, 0.43, 0.2], 1),
        ],
        11 => vec![
            b([-0.7, 0.72, -0.35], [0.7, 0.76, 0.35], 0),
            b([-0.68, 0.0, -0.33], [-0.62, 0.72, 0.33], 1),
            b([0.2, 0.0, -0.33], [0.68, 0.72, 0.33], 1),
            b([0.24, 0.42, -0.34], [0.64, 0.6, -0.33], 0),
        ],
        12 => vec![b([-0.9, 0.0, -0.3], [0.9, 0.86, 0.3], 1), b([-0.92, 0.86, -0.32], [0.92, 0.9, 0.32], 0)],
        13 => vec![
            b([-0.6, 0.9, -0.06], [0.6, 2.1, 0.0], 0),
            b([-0.55, 0.95, -0.04], [-0.02, 2.05, 0.0], 4),
            b([0.02, 0.95, -0.04], [0.55, 2.05, 0.0], 4),
            b([-0.66, 0.86, -0.12], [0.66, 0.92, 0.0], 0),
        ],
        14 => vec![b([-0.48, 0.0, -0.05], [0.48, 2.05, 0.0], 0), b([0.3, 0.95, -0.08], [0.38, 1.0, -0.05], 1)],
        15 => vec![b([-0.45, 1.25, -0.04], [0.45, 1.85, 0.0], 1), b([-0.4, 1.3, -0.045], [0.4, 1.8, -0.04], 0)],
        16 => {
            let mut v = vec![b([-0.5, 1.4, -0.22], [0.5, 1.44, 0.0], 0)];
            for i in 0..7 {
                let x = -0.45 + i as f32 * 0.12;
                v.push(b([x, 1.44, -0.2], [x + 0.09, 1.44 + 0.2 + (i % 3) as f32 * 0.03, -0.04], if i % 2 == 0 { 1 } else { 3 }));
            }
            v
        }
        17 => vec![
            b([-0.18, 0.0, -0.18], [0.18, 0.04, 0.18], 1),
            b([-0.02, 0.04, -0.02], [0.02, 1.35, 0.02], 1),
            b([-0.2, 1.3, -0.2], [0.2, 1.6, 0.2], 4),
        ],
        _ => vec![b([-0.25, -0.08, -0.25], [0.25, 0.0, 0.25], 4)],
    }
}

#[derive(Clone, Copy)]
enum Mat {
    Floor,
    Back,
    Left,
    Right,
    Ceil,
    Solid { c: [f32; 3], glow: f32, item: u32 },
}
struct Tri {
    v: [Vec3; 3],
    n: Vec3,
    mat: Mat,
}
pub(crate) use crate::gfx::gfx3d::camera::Pinhole as Cam;
fn room_cam(doc: &Doc) -> Cam {
    let (w, d, h) = (doc.w, doc.d, doc.h);
    let fov = doc.fov.clamp(25.0, 110.0);
    let f = 1.0 / (fov.to_radians() * 0.5).tan();
    let (eye, at) = match doc.cam {
        1 => (Vec3::new(w * 0.08, 1.65, d * 0.05), Vec3::new(w * 0.65, 1.0, d * 0.8)),
        2 => (Vec3::new(w * 0.92, 1.65, d * 0.05), Vec3::new(w * 0.35, 1.0, d * 0.8)),
        3 => (Vec3::new(w * 0.5, 0.55, -d * 0.1), Vec3::new(w * 0.5, 1.25, d)),
        4 => (Vec3::new(w * 0.5, h * 0.94, -d * 0.05), Vec3::new(w * 0.5, 0.2, d * 0.7)),
        5 => {
            let c = Vec3::new(w * 0.5, (1.0 + doc.lift).clamp(-2.0, doc.h.max(1.0) * 3.0), d * 0.5);
            return Cam::orbit(c, doc.orbit[0], doc.orbit[1].clamp(-60.0, 89.0), doc.orbit[2].clamp(0.3, 4.0) * w.max(d), fov, true);
        }
        _ => (Vec3::new(w * 0.5, 1.5, -d * 0.18), Vec3::new(w * 0.5, 1.15, d)),
    };
    Cam::look(eye, at, f, true)
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)]
#[serde(default)]
pub struct Mesh {
    pub name: String,
    pub(crate) tris: Vec<[f32; 9]>,
    pub(crate) cols: Vec<[u8; 3]>,
    pub(crate) lo: [f32; 3],
    pub(crate) hi: [f32; 3],
}
impl Mesh {
    fn bounds(&mut self) {
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for t in &self.tris {
            for k in 0..3 {
                let q = Vec3::new(t[k * 3], t[k * 3 + 1], t[k * 3 + 2]);
                lo = lo.min(q);
                hi = hi.max(q);
            }
        }
        if lo.x > hi.x {
            lo = Vec3::ZERO;
            hi = Vec3::ZERO;
        }
        self.lo = lo.into();
        self.hi = hi.into();
    }
    fn settle(mut self) -> Mesh {
        self.bounds();
        let (lo, hi) = (Vec3::from(self.lo), Vec3::from(self.hi));
        let size = (hi - lo).max_element();
        let k = if size > 12.0 || (size < 0.05 && size > 0.0) { 1.5 / size } else { 1.0 };
        let shift = Vec3::new((lo.x + hi.x) * 0.5, lo.y, (lo.z + hi.z) * 0.5);
        for t in &mut self.tris {
            for i in 0..3 {
                for a in 0..3 {
                    t[i * 3 + a] = (t[i * 3 + a] - shift[a]) * k;
                }
            }
        }
        self.bounds();
        self
    }
}
pub(crate) fn mesh_from_scene(
    sc: &crate::gfx::scene3d::model::BuildScene,
    shared: &crate::modules::Shared,
    ids: Option<&[u32]>,
    name: &str,
) -> Mesh {
    use crate::gfx::scene3d::import::srgb_enc;
    let avg = |t: u32| {
        shared
            .textures
            .iter()
            .find(|x| x.id == t)
            .map(|x| {
                let n = (x.rgba.len() / 4).max(1);
                let st = (n / 4096).max(1);
                let (mut a, mut c) = ([0f32; 3], 0f32);
                for i in (0..n).step_by(st) {
                    for k in 0..3 {
                        a[k] += x.rgba[i * 4 + k] as f32;
                    }
                    c += 1.0;
                }
                a.map(|v| v / c.max(1.0) / 255.0)
            })
            .unwrap_or([1.0; 3])
    };
    let mut m = Mesh { name: name.to_string(), ..Mesh::default() };
    let keep = |id: u32| match ids {
        None => true,
        Some(roots) => {
            let mut cur = Some(id);
            while let Some(c) = cur {
                if roots.contains(&c) {
                    return true;
                }
                cur = sc.objects.iter().find(|o| o.id == c).and_then(|o| o.parent);
            }
            false
        }
    };
    for o in sc.objects.iter().filter(|o| o.is_mesh() && o.visible && keep(o.id)) {
        let w = sc.world_of(o.id);
        for f in &o.mesh.faces {
            if f.v.len() < 3 {
                continue;
            }
            let col = match f.m.and_then(|id| sc.mat(id)) {
                Some(mt) => {
                    let t = mt.tex.map_or([1.0; 3], avg);
                    [0, 1, 2].map(|k| (srgb_enc(mt.color[k]) * t[k] * 255.0) as u8)
                }
                None => [210, 210, 210],
            };
            let p = |i: u32| w.transform_point3(Vec3::from(o.mesh.verts[i as usize]));
            for k in 1..f.v.len() - 1 {
                let (a, b, c) = (p(f.v[0]), p(f.v[k]), p(f.v[k + 1]));
                m.tris.push([a.x, a.y, a.z, b.x, b.y, b.z, c.x, c.y, c.z]);
                m.cols.push(col);
            }
        }
    }
    m.settle()
}
fn mesh_from_obj(p: &std::path::Path) -> anyhow::Result<Mesh> {
    let txt = std::fs::read_to_string(p)?;
    let dir = p.parent().map(|d| d.to_path_buf()).unwrap_or_default();
    let mut kd: HashMap<String, [u8; 3]> = HashMap::new();
    let mut v: Vec<Vec3> = vec![];
    let mut m = Mesh { name: p.file_stem().map_or_else(|| "Mesh".into(), |s| s.to_string_lossy().to_string()), ..Mesh::default() };
    let mut col = [210u8, 210, 210];
    for line in txt.lines() {
        let mut w = line.split_whitespace();
        match w.next() {
            Some("mtllib") => {
                if let Ok(mt) = std::fs::read_to_string(dir.join(w.collect::<Vec<_>>().join(" "))) {
                    let mut cur = String::new();
                    for l in mt.lines() {
                        let mut q = l.split_whitespace();
                        match q.next() {
                            Some("newmtl") => cur = q.collect::<Vec<_>>().join(" "),
                            Some("Kd") => {
                                let c: Vec<f32> = q.filter_map(|x| x.parse().ok()).collect();
                                if c.len() >= 3 {
                                    kd.insert(cur.clone(), [c[0], c[1], c[2]].map(|x| (x.clamp(0.0, 1.0) * 255.0) as u8));
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
            Some("usemtl") => col = kd.get(&w.collect::<Vec<_>>().join(" ")).copied().unwrap_or([210, 210, 210]),
            Some("v") => {
                let c: Vec<f32> = w.take(3).filter_map(|x| x.parse().ok()).collect();
                if c.len() == 3 {
                    v.push(Vec3::new(c[0], c[1], c[2]));
                }
            }
            Some("f") => {
                let ix: Vec<usize> = w
                    .filter_map(|t| t.split('/').next()?.parse::<i64>().ok())
                    .filter_map(|i| {
                        let n = v.len() as i64;
                        let j = if i < 0 { n + i } else { i - 1 };
                        (0..n).contains(&j).then_some(j as usize)
                    })
                    .collect();
                for k in 1..ix.len().saturating_sub(1) {
                    let (a, b, c) = (v[ix[0]], v[ix[k]], v[ix[k + 1]]);
                    m.tris.push([a.x, a.y, a.z, b.x, b.y, b.z, c.x, c.y, c.z]);
                    m.cols.push(col);
                }
            }
            _ => {}
        }
    }
    Ok(m.settle())
}
pub(crate) fn mesh_from_file(p: &std::path::Path) -> anyhow::Result<Mesh> {
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if ext == "obj" {
        return mesh_from_obj(p);
    }
    let mut sc = crate::gfx::scene3d::model::BuildScene::default();
    let mut sh = crate::modules::Shared::default();
    crate::gfx::scene3d::import::import_file(&mut sc, &mut sh, p)?;
    Ok(mesh_from_scene(&sc, &sh, None, &p.file_stem().map_or_else(|| "Mesh".into(), |s| s.to_string_lossy().to_string())))
}
fn placed(doc: &Doc, it: &Item) -> (Vec<([Vec3; 8], u8)>, f32) {
    let (s, c) = it.rot.to_radians().sin_cos();
    let sc = it.scale.clamp(0.3, 3.0);
    let y0 = if it.kind == 18 && it.mesh.is_none() { doc.h } else { 0.0 };
    (
        parts(it.kind)
            .iter()
            .map(|p| {
                let q = std::array::from_fn(|i| {
                    let (x, y, z) = (
                        if i & 1 != 0 { p.hi.x } else { p.lo.x },
                        if i & 2 != 0 { p.hi.y } else { p.lo.y },
                        if i & 4 != 0 { p.hi.z } else { p.lo.z },
                    );
                    Vec3::new((x * c - z * s) * sc + it.x, y0 + it.lift + y * sc * it.tall.clamp(0.1, 10.0), (x * s + z * c) * sc + it.z)
                });
                (q, p.slot)
            })
            .collect(),
        sc,
    )
}
fn mesh_point(it: &Item, x: f32, y: f32, z: f32) -> Vec3 {
    let (s, c) = it.rot.to_radians().sin_cos();
    let sc = it.scale.clamp(0.05, 20.0);
    let x = -x;
    Vec3::new((x * c - z * s) * sc + it.x, it.lift + y * sc * it.tall.clamp(0.1, 10.0), (x * s + z * c) * sc + it.z)
}
fn is_wall(it: &Item) -> bool {
    it.mesh.is_none() && KINDS[it.kind as usize % KINDS.len()].2
}
fn rgbf(c: [u8; 3]) -> [f32; 3] {
    [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0]
}
fn scene(doc: &Doc, meshes: &[Arc<Mesh>]) -> (Vec<Tri>, Vec<(Vec3, f32)>) {
    let mut tris = vec![];
    let (w, d, h) = (doc.w, doc.d, doc.h);
    let mut quad = |a: Vec3, b: Vec3, c: Vec3, e: Vec3, mat: Mat| {
        let n = (b - a).cross(e - a).normalize_or_zero();
        tris.push(Tri { v: [a, b, c], n, mat });
        tris.push(Tri { v: [a, c, e], n, mat });
    };
    quad(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, d), Vec3::new(w, 0.0, d), Vec3::new(w, 0.0, 0.0), Mat::Floor);
    quad(Vec3::new(0.0, 0.0, d), Vec3::new(0.0, h, d), Vec3::new(w, h, d), Vec3::new(w, 0.0, d), Mat::Back);
    quad(Vec3::new(0.0, 0.0, -2.0), Vec3::new(0.0, h, -2.0), Vec3::new(0.0, h, d), Vec3::new(0.0, 0.0, d), Mat::Left);
    quad(Vec3::new(w, 0.0, d), Vec3::new(w, h, d), Vec3::new(w, h, -2.0), Vec3::new(w, 0.0, -2.0), Mat::Right);
    if doc.ceiling {
        quad(Vec3::new(0.0, h, -2.0), Vec3::new(w, h, -2.0), Vec3::new(w, h, d), Vec3::new(0.0, h, d), Mat::Ceil);
    }
    let mut lights = vec![];
    let mut more: Vec<Tri> = vec![];
    for (k, it) in doc.items.iter().enumerate() {
        if let Some(m) = it.mesh.and_then(|i| meshes.get(i)) {
            let tint = rgbf(it.color);
            let plain = it.color == [255, 255, 255];
            for (t, c) in m.tris.iter().zip(&m.cols) {
                let v = [mesh_point(it, t[0], t[1], t[2]), mesh_point(it, t[3], t[4], t[5]), mesh_point(it, t[6], t[7], t[8])];
                let n = (v[1] - v[0]).cross(v[2] - v[0]).normalize_or_zero();
                let base = rgbf(*c);
                more.push(Tri {
                    v,
                    n,
                    mat: Mat::Solid {
                        c: if plain { base } else { [base[0] * tint[0], base[1] * tint[1], base[2] * tint[2]] },
                        glow: 0.0,
                        item: k as u32 + 1,
                    },
                });
            }
            continue;
        }
        let (blocks, sc) = placed(doc, it);
        let (c1, c2) = (rgbf(it.color), rgbf(it.color2));
        let lamp = matches!(it.kind, 17 | 18);
        for (q, slot) in blocks {
            let glass = slot == 4;
            let c = match slot {
                0 => c1,
                1 => c2,
                2 => [0.92, 0.9, 0.86],
                3 => [0.16, 0.15, 0.15],
                _ => {
                    if lamp {
                        c1
                    } else {
                        c2
                    }
                }
            };
            let glow = if glass && (it.on || !lamp) { if lamp { 1.0 } else { 0.85 } } else { 0.0 };
            let mat = Mat::Solid { c, glow, item: k as u32 + 1 };
            let p = |x: f32, y: f32, z: f32| q[(x > 0.0) as usize | ((y > 0.0) as usize) << 1 | ((z > 0.0) as usize) << 2];
            quad(p(-1., 1., -1.), p(-1., 1., 1.), p(1., 1., 1.), p(1., 1., -1.), mat);
            quad(p(-1., -1., -1.), p(1., -1., -1.), p(1., -1., 1.), p(-1., -1., 1.), mat);
            quad(p(-1., -1., -1.), p(-1., 1., -1.), p(1., 1., -1.), p(1., -1., -1.), mat);
            quad(p(1., -1., 1.), p(1., 1., 1.), p(-1., 1., 1.), p(-1., -1., 1.), mat);
            quad(p(-1., -1., 1.), p(-1., 1., 1.), p(-1., 1., -1.), p(-1., -1., -1.), mat);
            quad(p(1., -1., -1.), p(1., 1., -1.), p(1., 1., 1.), p(1., -1., 1.), mat);
        }
        if lamp && it.on {
            lights.push((Vec3::new(it.x, if it.kind == 18 { doc.h - 0.15 } else { 1.45 * sc }, it.z), sc));
        }
    }
    drop(quad);
    tris.extend(more);
    (tris, lights)
}
fn pattern_k(s: &Surface, a: f32, b: f32) -> f32 {
    let h = |i: i32, j: i32| {
        let mut v = (i as u32).wrapping_mul(0x9E37_79B1) ^ (j as u32).wrapping_mul(0x85EB_CA77);
        v ^= v >> 15;
        v = v.wrapping_mul(0x2C1B_3C6D);
        v ^= v >> 13;
        (v >> 8) as f32 / 16_777_216.0
    };
    match s.pattern {
        1 => {
            let row = (b / 0.18).floor();
            let off = h(row as i32, 3) * 1.4;
            let col = ((a + off) / 1.4).floor();
            let seam = (b / 0.18).fract() < 0.05 || ((a + off) / 1.4).fract() < 0.008;
            if seam { 0.62 } else { 0.86 + 0.24 * h(row as i32, col as i32) }
        }
        2 => {
            let (fa, fb) = ((a / 0.5).fract(), (b / 0.5).fract());
            if fa < 0.03 || fb < 0.03 { 0.72 } else { 0.96 + 0.06 * h((a / 0.5) as i32, (b / 0.5) as i32) }
        }
        3 => {
            if (a / 0.16).floor() as i32 % 2 == 0 {
                1.0
            } else {
                0.88
            }
        }
        4 => {
            if ((a / 0.5).floor() as i32 + (b / 0.5).floor() as i32) % 2 == 0 {
                1.0
            } else {
                0.62
            }
        }
        _ => 1.0,
    }
}
fn pattern(s: &Surface, a: f32, b: f32) -> [f32; 3] {
    let c = rgbf(s.color);
    let k = pattern_k(s, a, b);
    [c[0] * k, c[1] * k, c[2] * k]
}

fn render(doc: &Doc, meshes: &[Arc<Mesh>], w: usize, h: usize) -> (Vec<u8>, Vec<u32>) {
    render_sel(doc, meshes, w, h, 0)
}
fn render_sel(doc: &Doc, meshes: &[Arc<Mesh>], w: usize, h: usize, sel: u32) -> (Vec<u8>, Vec<u32>) {
    let cam = room_cam(doc);
    let (tris, lights) = scene(doc, meshes);
    let aspect = w as f32 / h as f32;
    let line_art = doc.style == 1;
    let mut zbuf = vec![f32::MAX; w * h];
    let mut out = vec![[0f32; 3]; w * h];
    let mut ids = vec![0u32; w * h];
    let mut surf = vec![0u32; w * h];
    let mut nbuf = vec![Vec3::ZERO; w * h];
    let (amb, sun_c, sun_d, sky) = match doc.light {
        0 => ([0.55, 0.56, 0.6], [0.55, 0.53, 0.48], Vec3::new(0.45, -0.75, 0.5).normalize(), [0.75, 0.88, 1.0]),
        1 => ([0.3, 0.25, 0.26], [0.55, 0.32, 0.16], Vec3::new(0.8, -0.35, 0.45).normalize(), [1.0, 0.62, 0.38]),
        _ => ([0.06, 0.07, 0.11], [0.05, 0.07, 0.12], Vec3::new(0.3, -0.8, 0.5).normalize(), [0.1, 0.13, 0.25]),
    };
    let foot: Vec<(Vec2, Vec2)> = doc
        .items
        .iter()
        .filter(|it| !is_wall(it) && (it.mesh.is_some() || (it.kind != 18 && it.kind != 6)))
        .map(|it| {
            let fp = footprint(doc, meshes, it);
            (fp.iter().fold(Vec2::splat(f32::MAX), |m, q| m.min(*q)), fp.iter().fold(Vec2::splat(f32::MIN), |m, q| m.max(*q)))
        })
        .collect();
    let shade = |p: Vec3, n: Vec3, mat: Mat| -> [f32; 3] {
        if line_art {
            let k = match mat {
                Mat::Floor => pattern_k(&doc.floor, p.x, p.z),
                Mat::Back => pattern_k(&doc.walls, p.x, p.y),
                Mat::Left | Mat::Right => pattern_k(&doc.walls, p.z, p.y),
                _ => 1.0,
            };
            let v = if k < 0.75 && matches!(mat, Mat::Floor | Mat::Back | Mat::Left | Mat::Right) { 0.72 } else { 1.0 };
            return [v, v, v];
        }
        let (base, glow) = match mat {
            Mat::Floor => (pattern(&doc.floor, p.x, p.z), 0.0),
            Mat::Back => (pattern(&doc.walls, p.x, p.y), 0.0),
            Mat::Left | Mat::Right => (pattern(&doc.walls, p.z, p.y), 0.0),
            Mat::Ceil => (rgbf([236, 232, 224]), 0.0),
            Mat::Solid { c, glow, .. } => (c, glow),
        };
        if glow > 0.0 {
            let tint = if base[2] > base[0] { sky } else { [1.0, 0.92, 0.75] };
            return [0, 1, 2].map(|i| base[i] * (1.0 - glow) + tint[i] * glow * 1.15);
        }
        let mut ao = 1.0f32;
        match mat {
            Mat::Floor => {
                let edge = p.x.min(doc.w - p.x).min(doc.d - p.z).max(0.0);
                ao *= 1.0 - 0.32 * (-edge / 0.3).exp();
                let mut occ = 0.0f32;
                for (lo, hi) in &foot {
                    let dx = (lo.x - p.x).max(p.x - hi.x).max(0.0);
                    let dz = (lo.y - p.z).max(p.z - hi.y).max(0.0);
                    occ += (1.0 - (dx * dx + dz * dz).sqrt() / 0.4).max(0.0) * 0.38;
                }
                ao *= 1.0 - occ.min(0.55);
            }
            Mat::Back | Mat::Left | Mat::Right => {
                let side = match mat {
                    Mat::Back => p.x.min(doc.w - p.x),
                    _ => doc.d - p.z,
                };
                ao *= (1.0 - 0.3 * (-p.y / 0.35).exp())
                    * (1.0 - 0.25 * (-side.max(0.0) / 0.3).exp())
                    * (1.0 - 0.2 * (-(doc.h - p.y).max(0.0) / 0.3).exp());
            }
            _ => {}
        }
        let mut l = [amb[0] * ao, amb[1] * ao, amb[2] * ao];
        let sun = n.dot(-sun_d).max(0.0);
        for i in 0..3 {
            l[i] += sun_c[i] * sun * (0.6 + 0.4 * ao);
        }
        for (lp, s) in &lights {
            let dv = *lp - p;
            let dist = dv.length().max(0.05);
            let lam = (n.dot(dv / dist)).max(0.0) * 0.8 + 0.2;
            let k = 1.7 * s / (1.0 + (dist / 1.25).powi(2)) * lam * ao;
            for (i, c) in [1.0, 0.76, 0.48].iter().enumerate() {
                l[i] += c * k;
            }
        }
        [0, 1, 2].map(|i| {
            let v = base[i] * l[i];
            1.0 - (-v * 1.6).exp()
        })
    };
    let near = 0.05;
    for t in &tris {
        let vs: Vec<(Vec3, Vec3)> = t.v.iter().map(|p| (cam.view(*p), *p)).collect();
        let mut poly: Vec<(Vec3, Vec3)> = vec![];
        for i in 0..3 {
            let (a, b) = (vs[i], vs[(i + 1) % 3]);
            if a.0.z >= near {
                poly.push(a);
            }
            if (a.0.z >= near) != (b.0.z >= near) {
                let k = (near - a.0.z) / (b.0.z - a.0.z);
                poly.push((a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k));
            }
        }
        if poly.len() < 3 {
            continue;
        }
        if (cam.eye - t.v[0]).dot(t.n) < 0.0 && !matches!(t.mat, Mat::Solid { .. }) {
            continue;
        }
        let sid = match t.mat {
            Mat::Floor => 1,
            Mat::Back => 2,
            Mat::Left => 3,
            Mat::Right => 4,
            Mat::Ceil => 5,
            Mat::Solid { item, .. } => 100 + item,
        };
        let proj = |v: Vec3| Vec2::new((v.x / v.z * cam.f / aspect * 0.5 + 0.5) * w as f32, (0.5 - v.y / v.z * cam.f * 0.5) * h as f32);
        for k in 1..poly.len() - 1 {
            let tri = [poly[0], poly[k], poly[k + 1]];
            let s = tri.map(|v| proj(v.0));
            let iz = tri.map(|v| 1.0 / v.0.z);
            let area = (s[1] - s[0]).perp_dot(s[2] - s[0]);
            if area.abs() < 1e-6 {
                continue;
            }
            let (x0, x1) = (
                s.iter().map(|q| q.x).fold(f32::MAX, f32::min).floor().max(0.0) as usize,
                (s.iter().map(|q| q.x).fold(f32::MIN, f32::max).ceil() as usize).min(w),
            );
            let (y0, y1) = (
                s.iter().map(|q| q.y).fold(f32::MAX, f32::min).floor().max(0.0) as usize,
                (s.iter().map(|q| q.y).fold(f32::MIN, f32::max).ceil() as usize).min(h),
            );
            for y in y0..y1 {
                for x in x0..x1 {
                    let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let w0 = (s[2] - s[1]).perp_dot(q - s[1]) / area;
                    let w1 = (s[0] - s[2]).perp_dot(q - s[2]) / area;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                        continue;
                    }
                    let inv = w0 * iz[0] + w1 * iz[1] + w2 * iz[2];
                    let z = 1.0 / inv;
                    let i = y * w + x;
                    // A tie keeps what is there: two pieces with faces in one plane would otherwise swap
                    // pixel by pixel, and the selection outline turned that into orange speckle.
                    if z >= zbuf[i] * (1.0 - 1e-4) {
                        continue;
                    }
                    zbuf[i] = z;
                    let wp = (tri[0].1 * (w0 * iz[0]) + tri[1].1 * (w1 * iz[1]) + tri[2].1 * (w2 * iz[2])) * z;
                    let n = if t.n.dot(cam.eye - wp) < 0.0 { -t.n } else { t.n };
                    out[i] = shade(wp, n, t.mat);
                    ids[i] = if let Mat::Solid { item, .. } = t.mat { item } else { 0 };
                    surf[i] = sid;
                    nbuf[i] = n;
                }
            }
        }
    }
    let mut px = vec![0u8; w * h * 4];
    let r = if line_art { ((w as f32 / 1100.0).round() as i32).max(1) } else { 1 };
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let z = zbuf[i];
            let mut edge = 0.0f32;
            if line_art {
                'nb: for dy in -r..=r {
                    for dx in -r..=r {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                        if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                            continue;
                        }
                        let j = ny as usize * w + nx as usize;
                        if surf[i] != surf[j] || (zbuf[j] - z).abs() > 0.03 * z.min(zbuf[j]) || nbuf[i].dot(nbuf[j]) < 0.8 {
                            edge = 1.0;
                            break 'nb;
                        }
                    }
                }
            } else {
                for (dx, dy) in [(1i32, 0i32), (0, 1)] {
                    let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                    if nx < w as i32 && ny < h as i32 {
                        let j = ny as usize * w + nx as usize;
                        if ids[i] != ids[j] && (ids[i] != 0 || ids[j] != 0) && (zbuf[j] - z).abs() > 0.02 * z.min(zbuf[j]) {
                            edge = 0.35;
                        }
                    }
                }
            }
            let ring = sel > 0
                && [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dy)| {
                    let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                    nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32 && (ids[i] == sel) != (ids[ny as usize * w + nx as usize] == sel)
                });
            if ring {
                px[i * 4..i * 4 + 4].copy_from_slice(&[255, 166, 92, 255]);
                continue;
            }
            let c = out[i];
            px[i * 4..i * 4 + 4].copy_from_slice(&[
                ((c[0] * (1.0 - edge)).clamp(0.0, 1.0) * 255.0) as u8,
                ((c[1] * (1.0 - edge)).clamp(0.0, 1.0) * 255.0) as u8,
                ((c[2] * (1.0 - edge)).clamp(0.0, 1.0) * 255.0) as u8,
                255,
            ]);
        }
    }
    (px, ids)
}

fn guide_lines(doc: &Doc, w: f32, h: f32) -> Vec<([f32; 2], [f32; 2], [u8; 4])> {
    guides_cam(&room_cam(doc), w, h)
}
pub(crate) fn guides_cam(cam: &Cam, w: f32, h: f32) -> Vec<([f32; 2], [f32; 2], [u8; 4])> {
    let aspect = w / h;
    let big = w.max(h) * 6.0;
    let mut out = vec![];
    let screen = |v: Vec3| [(v.x / v.z * cam.f / aspect * 0.5 + 0.5) * w, (0.5 - v.y / v.z * cam.f * 0.5) * h];
    let vp = |d: Vec3| -> Option<[f32; 2]> {
        let mut v = cam.view(cam.eye + d);
        if v.z.abs() < 1e-3 {
            return None;
        }
        if v.z < 0.0 {
            v = -v;
        }
        let p = screen(v);
        (p[0].abs() < big && p[1].abs() < big).then_some(p)
    };
    let dir2 = |d: Vec3| -> [f32; 2] {
        let c = cam.view(cam.eye + cam.fwd * 4.0);
        let e = cam.view(cam.eye + cam.fwd * 4.0 + d * 0.5);
        let (a, b) = (screen(c), screen(e));
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l = (dx * dx + dy * dy).sqrt().max(1e-6);
        [dx / l, dy / l]
    };
    let (vx, vz) = (vp(Vec3::X), vp(Vec3::Z));
    let hz = match (vx, vz) {
        (Some(a), Some(b)) if (a[0] - b[0]).abs() > 1.0 => Some((a, b)),
        (Some(a), _) | (_, Some(a)) => {
            let d = dir2(Vec3::X);
            Some((a, [a[0] + d[0] * 100.0, a[1] + d[1] * 100.0]))
        }
        _ => None,
    };
    if let Some((a, b)) = hz {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l = (dx * dx + dy * dy).sqrt().max(1e-6);
        let (ux, uy) = (dx / l * big, dy / l * big);
        out.push(([a[0] - ux, a[1] - uy], [a[0] + ux, a[1] + uy], [250, 210, 70, 230]));
    }
    for (d, col) in [(Vec3::X, [235u8, 80, 70, 170]), (Vec3::Z, [80, 140, 240, 170]), (Vec3::Y, [90, 200, 120, 150])] {
        match vp(d) {
            Some(c) => {
                for k in 0..36 {
                    let a = k as f32 / 36.0 * std::f32::consts::TAU;
                    out.push((c, [c[0] + a.cos() * big, c[1] + a.sin() * big], col));
                }
            }
            None => {
                let dd = dir2(d);
                let nrm = [-dd[1], dd[0]];
                for k in -8..=8 {
                    let o = [w * 0.5 + nrm[0] * k as f32 * w / 14.0, h * 0.5 + nrm[1] * k as f32 * w / 14.0];
                    out.push(([o[0] - dd[0] * big, o[1] - dd[1] * big], [o[0] + dd[0] * big, o[1] + dd[1] * big], col));
                }
            }
        }
    }
    out
}
fn guide_png(doc: &Doc, w: usize, h: usize) -> Vec<u8> {
    lines_png(guide_lines(doc, w as f32, h as f32), w, h)
}
pub(crate) fn lines_png(lines: Vec<([f32; 2], [f32; 2], [u8; 4])>, w: usize, h: usize) -> Vec<u8> {
    let mut px = vec![0u8; w * h * 4];
    let lw = ((w as f32 / 900.0).round() as i32).max(1);
    for (a, b, c) in lines {
        let (mut t0, mut t1) = (0.0f32, 1.0f32);
        let d = [b[0] - a[0], b[1] - a[1]];
        for (p, q) in [(-d[0], a[0]), (d[0], w as f32 - 1.0 - a[0]), (-d[1], a[1]), (d[1], h as f32 - 1.0 - a[1])] {
            if p.abs() < 1e-9 {
                if q < 0.0 {
                    t1 = -1.0;
                }
            } else {
                let r = q / p;
                if p < 0.0 {
                    t0 = t0.max(r);
                } else {
                    t1 = t1.min(r);
                }
            }
        }
        if t0 > t1 {
            continue;
        }
        let (sx, sy, ex, ey) = (a[0] + d[0] * t0, a[1] + d[1] * t0, a[0] + d[0] * t1, a[1] + d[1] * t1);
        let n = ((ex - sx).abs().max((ey - sy).abs()).ceil() as usize).max(1);
        for k in 0..=n {
            let t = k as f32 / n as f32;
            let (x, y) = ((sx + (ex - sx) * t) as i32, (sy + (ey - sy) * t) as i32);
            for oy in 0..lw {
                for ox in 0..lw {
                    let (xx, yy) = (x + ox, y + oy);
                    if xx >= 0 && yy >= 0 && (xx as usize) < w && (yy as usize) < h {
                        let i = (yy as usize * w + xx as usize) * 4;
                        if px[i + 3] < c[3] {
                            px[i..i + 4].copy_from_slice(&c);
                        }
                    }
                }
            }
        }
    }
    px
}

pub struct Rooms {
    pu: plan::PlanUi,
    split: f32,
    doc: Doc,
    seen: Doc,
    meshes: Vec<Arc<Mesh>>,
    carry_mesh: Option<usize>,
    from_model: bool,
    rev: u64,
    sel: Option<usize>,
    tex: Option<(egui::TextureHandle, (u64, usize, Option<usize>))>,
    ids: Vec<u32>,
    drag: Option<Drag>,
    carry: Option<u8>,
    hist: crate::ui::history::History<Doc>,
    view: u8,
    todo: Vec<&'static str>,
    /// The format picked in the floor plan's Export card.
    plan_format: &'static str,
    thumbs: Vec<egui::TextureHandle>,
}
#[derive(Clone, Copy, PartialEq)]
enum Drag {
    Item(usize, f32, f32),
    Turn(usize),
    Orbit,
}
pub fn new() -> Box<dyn Tab> {
    Box::new(Rooms::fresh())
}
fn mode_switch(ui: &mut egui::Ui, mode: &mut u8) {
    theme::segmented(
        ui,
        mode,
        &[
            (0u8, "Floor plan", "Draw many rooms, block them out and plan the level"),
            (1, "Background shot", "Furnish one room and render it as a background picture"),
        ],
    );
}
fn footprint(doc: &Doc, meshes: &[Arc<Mesh>], it: &Item) -> [Vec2; 4] {
    let (lo, hi, k) = match it.mesh.and_then(|i| meshes.get(i)) {
        Some(m) => (Vec2::new(-m.hi[0], m.lo[2]), Vec2::new(-m.lo[0], m.hi[2]), it.scale.clamp(0.05, 20.0)),
        None => {
            let ps = parts(it.kind);
            let (lo, hi) = ps.iter().fold((Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)), |a, p| {
                (a.0.min(Vec2::new(p.lo.x, p.lo.z)), a.1.max(Vec2::new(p.hi.x, p.hi.z)))
            });
            (lo, hi, it.scale.clamp(0.3, 3.0))
        }
    };
    let (s, c) = it.rot.to_radians().sin_cos();
    let _ = doc;
    [Vec2::new(lo.x, lo.y), Vec2::new(hi.x, lo.y), Vec2::new(hi.x, hi.y), Vec2::new(lo.x, hi.y)]
        .map(|q| Vec2::new(q.x * c - q.y * s, q.x * s + q.y * c) * k + Vec2::new(it.x, it.z))
}
fn inside(pt: Vec2, poly: &[Vec2; 4]) -> bool {
    (0..4).all(|i| {
        let (a, b) = (poly[i], poly[(i + 1) % 4]);
        (b - a).perp_dot(pt - a) >= 0.0
    }) || (0..4).all(|i| {
        let (a, b) = (poly[i], poly[(i + 1) % 4]);
        (b - a).perp_dot(pt - a) <= 0.0
    })
}
impl Rooms {
    fn fresh() -> Rooms {
        Rooms {
            pu: Default::default(),
            split: 0.4,
            meshes: vec![],
            carry_mesh: None,
            from_model: false,
            doc: Doc::default(),
            seen: Doc::default(),
            rev: 0,
            sel: None,
            tex: None,
            ids: vec![],
            drag: None,
            carry: None,
            hist: crate::ui::history::History::new(Doc::default(), 100),
            view: 1,
            todo: vec![],
            plan_format: "",
            thumbs: vec![],
        }
    }
    fn snap(doc: &Doc, it: &mut Item) {
        if !is_wall(it) {
            it.x = it.x.clamp(0.1, doc.w - 0.1);
            it.z = it.z.clamp(0.1, doc.d - 0.1);
            return;
        }
        let (dl, dr, db) = (it.x, doc.w - it.x, doc.d - it.z);
        if db <= dl && db <= dr {
            it.z = doc.d;
            it.rot = 0.0;
            it.x = it.x.clamp(0.5, doc.w - 0.5);
        } else if dl < dr {
            it.x = 0.0;
            it.rot = 90.0;
            it.z = it.z.clamp(0.5, doc.d - 0.5);
        } else {
            it.x = doc.w;
            it.rot = -90.0;
            it.z = it.z.clamp(0.5, doc.d - 0.5);
        }
    }
    fn grid(&self, v: f32) -> f32 {
        if self.doc.snap { (v / 0.05).round() * 0.05 } else { v }
    }
    fn label(&self, it: &Item) -> String {
        match it.mesh {
            Some(m) => self.meshes.get(m).map_or_else(|| "Missing mesh".into(), |m| m.name.clone()),
            None => KINDS[it.kind as usize % KINDS.len()].0.to_string(),
        }
    }
    fn add_mesh_at(&mut self, m: usize, x: f32, z: f32) {
        let mut it = Item { mesh: Some(m), x, z, color: [255, 255, 255], ..Item::default() };
        Rooms::snap(&self.doc, &mut it);
        self.doc.items.push(it);
        self.sel = Some(self.doc.items.len() - 1);
    }
    fn add_mesh(&mut self, m: Mesh) {
        if m.tris.is_empty() {
            notify(Level::Warn, "That file has no 3D mesh Kiln can use. Export it again as .glb with the model included");
            return;
        }
        let n = m.tris.len();
        self.meshes.push(Arc::new(m));
        let i = self.meshes.len() - 1;
        let (x, z) = (self.doc.w * 0.5, self.doc.d * 0.5);
        self.add_mesh_at(i, x, z);
        self.rev += 1;
        if n > 60_000 {
            notify(
                Level::Warn,
                format!("{} has {n} triangles: the view will be slow; a lighter version works better here", self.meshes[i].name),
            );
        }
    }
    fn add_at(&mut self, kind: u8, x: f32, z: f32) {
        let k = KINDS[kind as usize];
        let mut it = Item { kind, x, z, color: k.3, color2: k.4, ..Item::default() };
        Rooms::snap(&self.doc, &mut it);
        self.doc.items.push(it);
        self.sel = Some(self.doc.items.len() - 1);
    }
    fn run(&mut self, what: &str) {
        match what {
            "render" => {
                let (w, h) = SIZES[self.doc.size as usize % 3];
                let doc = self.doc.clone();
                let meshes = self.meshes.clone();
                crate::ui::files::save(
                    || {
                        crate::ui::files::Dialog::new()
                            .for_module(Some("rooms"))
                            .set_title("Save the background")
                            .add_filter("PNG", &["png"])
                            .set_file_name("room.png")
                    },
                    move |path| {
                        let (px, _) = render(&doc, &meshes, w as usize * 2, h as usize * 2);
                        let big = image::RgbaImage::from_raw(w * 2, h * 2, px).context("render failed")?;
                        let small = image::imageops::resize(&big, w, h, image::imageops::FilterType::Triangle);
                        let b = crate::imgfmt::png(w, h, small.as_raw(), image::ExtendedColorType::Rgba8)?;
                        std::fs::write(path, b)?;
                        let extra = if doc.guides_file {
                            let g = guide_png(&doc, w as usize, h as usize);
                            let gp = path.with_file_name(format!(
                                "{}_guides.png",
                                path.file_stem().map_or_else(|| "room".into(), |s| s.to_string_lossy().to_string())
                            ));
                            std::fs::write(&gp, crate::imgfmt::png(w, h, &g, image::ExtendedColorType::Rgba8)?)?;
                            format!(" and the guides to {}", gp.display())
                        } else {
                            String::new()
                        };
                        Ok(format!("Rendered {} × {} to {}{extra}", w, h, path.display()))
                    },
                );
            }
            "dup" => {
                if let Some(k) = self.sel {
                    let mut it = self.doc.items[k].clone();
                    it.x += 0.4;
                    it.z -= 0.3;
                    Rooms::snap(&self.doc, &mut it);
                    self.doc.items.push(it);
                    self.sel = Some(self.doc.items.len() - 1);
                }
            }
            "delete" => {
                if let Some(k) = self.sel.take() {
                    if k < self.doc.items.len() {
                        self.doc.items.remove(k);
                    }
                }
            }
            "turn" | "turnback" => {
                if let Some(k) = self.sel {
                    if !is_wall(&self.doc.items[k]) {
                        let d = if what == "turn" { 90.0 } else { -90.0 };
                        self.doc.items[k].rot = (self.doc.items[k].rot + d).rem_euclid(360.0);
                    }
                }
            }
            "undo" => {
                if self.hist.step(&mut self.doc, false) {
                    self.sel = self.sel.filter(|k| *k < self.doc.items.len());
                }
            }
            "redo" => if self.hist.step(&mut self.doc, true) {},
            "empty" => {
                self.doc.items.clear();
                self.sel = None;
            }
            _ => {}
        }
    }
    fn make_thumbs(&mut self, ctx: &egui::Context) {
        if self.thumbs.len() == KINDS.len() {
            return;
        }
        self.thumbs = (0..KINDS.len() as u8)
            .map(|k| {
                let ps = parts(k);
                let (lo, hi) = ps.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |a, p| (a.0.min(p.lo), a.1.max(p.hi)));
                let ext = hi - lo;
                let side = (ext.x.max(ext.z) * 1.5).max(1.4);
                let h = if k == 18 { 1.5 } else { (hi.y + 0.4).max(1.4) };
                let kd = KINDS[k as usize];
                let it =
                    Item { kind: k, x: side * 0.5, z: if kd.2 { side } else { side * 0.5 }, color: kd.3, color2: kd.4, ..Item::default() };
                let doc = Doc {
                    w: side,
                    d: side,
                    h,
                    ceiling: false,
                    items: vec![it],
                    cam: 5,
                    orbit: [-32.0, 24.0, 0.95],
                    light: 0,
                    floor: Surface { color: [120, 98, 80], pattern: 0 },
                    walls: Surface { color: [96, 82, 70], pattern: 0 },
                    ..Doc::default()
                };
                let (tw, th) = (128usize, 96usize);
                let (px, _) = render(&doc, &[], tw, th);
                crate::ui::texture::upload(ctx, format!("rooms_thumb_{k}"), [tw, th], &px, egui::TextureOptions::LINEAR)
            })
            .collect();
    }
    fn catalogue(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        crate::theme::note(ui, crate::theme::Tone::Teal, "Click to add, or drag onto the plan or the 3D view");
        let mut shelf = "";
        let gap = 6.0;
        let tw = ((ui.available_width() - gap) / 2.0).floor();
        let th = (tw * 0.75).round();
        let mut k = 0usize;
        while k < KINDS.len() {
            let group = KINDS[k].1;
            if group != shelf {
                shelf = group;
                theme::section(ui, group);
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for _ in 0..2 {
                    if k >= KINDS.len() || KINDS[k].1 != shelf {
                        break;
                    }
                    let (name, _, wall, _, _) = KINDS[k];
                    let (r, resp) = ui.allocate_exact_size(vec2(tw, th + 20.0), egui::Sense::click_and_drag());
                    let hot = resp.hovered() || self.carry == Some(k as u8);
                    let p = ui.painter();
                    p.rect_filled(r, 6.0, if hot { theme::CONTROL } else { theme::BAR });
                    let pic = Rect::from_min_size(r.min + vec2(3.0, 3.0), vec2(tw - 6.0, th - 6.0));
                    if let Some(t) = self.thumbs.get(k) {
                        p.image(t.id(), pic, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), crate::theme::NO_TINT);
                    }
                    if hot {
                        p.rect_stroke(r, 6.0, egui::Stroke::new(1.0, theme::ACCENT), egui::StrokeKind::Inside);
                    }
                    p.text(
                        pos2(r.center().x, r.bottom() - 10.0),
                        egui::Align2::CENTER_CENTER,
                        name,
                        egui::FontId::proportional(crate::theme::text::BODY),
                        if hot { crate::theme::TEXT } else { theme::TEXT_SECONDARY },
                    );
                    if resp.drag_started() {
                        self.carry = Some(k as u8);
                    }
                    if resp.clicked() {
                        let (x, z) = (self.doc.w * 0.5, self.doc.d * 0.55);
                        self.add_at(k as u8, x, z);
                    }
                    resp.on_hover_text(if wall { "Goes on the nearest wall" } else { "Stands on the floor" })
                        .on_hover_cursor(egui::CursorIcon::Grab);
                    k += 1;
                }
            });
        }
        theme::section(ui, "Your meshes");
        ui.horizontal_wrapped(|ui| {
            if crate::theme::btn(ui, "Import…").on_hover_text("A .glb, .gltf or .obj file").clicked() {
                crate::ui::files::pick("rooms_mesh", || {
                    crate::ui::files::Dialog::new()
                        .for_module(Some("rooms"))
                        .set_title("A mesh for the room")
                        .add_filter("Meshes", &["glb", "gltf", "obj"])
                });
            }
            if crate::theme::kit::selectable_label(ui, self.from_model, "From Model")
                .on_hover_text("Bring in what's in the Model tab")
                .clicked()
            {
                self.from_model = !self.from_model;
            }
        });
        if self.from_model {
            let sc = crate::gfx::scene3d::scene_handle();
            let sc = sc.read().ok();
            if let Some(sc) = sc {
                let roots: Vec<(u32, String)> = sc
                    .objects
                    .iter()
                    .filter(|o| o.parent.is_none() && (o.is_mesh() || sc.objects.iter().any(|c| c.parent == Some(o.id))))
                    .map(|o| (o.id, o.name.clone()))
                    .collect();
                if roots.is_empty() {
                    ui.label(egui::RichText::new("The Model tab is empty").small().color(theme::TEXT_MUTED));
                } else {
                    let mut pick = None;
                    if crate::theme::small(ui, "Everything as one").clicked() {
                        pick = Some(None);
                    }
                    for (id, n) in &roots {
                        if crate::theme::small(ui, n).clicked() {
                            pick = Some(Some((*id, n.clone())));
                        }
                    }
                    if let Some(pk) = pick {
                        let m = match &pk {
                            None => mesh_from_scene(&sc, &cx.shared, None, "Model scene"),
                            Some((id, n)) => mesh_from_scene(&sc, &cx.shared, Some(&[*id]), n),
                        };
                        drop(sc);
                        self.add_mesh(m);
                        self.from_model = false;
                    }
                }
            }
        }
        if self.meshes.is_empty() && !self.from_model {
            crate::theme::note(ui, crate::theme::Tone::Teal, "Your own furniture appears here");
        }
        for i in 0..self.meshes.len() {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), egui::Sense::click_and_drag());
            let hot = resp.hovered() || self.carry_mesh == Some(i);
            if hot {
                ui.painter().rect_filled(r, 5.0, theme::DOCK);
            }
            let c = self.meshes[i].cols.first().copied().unwrap_or([200, 200, 200]);
            ui.painter().rect_filled(
                Rect::from_center_size(pos2(r.left() + 12.0, r.center().y), vec2(12.0, 12.0)),
                3.0,
                Color32::from_rgb(c[0], c[1], c[2]),
            );
            ui.painter().text(
                pos2(r.left() + 26.0, r.center().y),
                egui::Align2::LEFT_CENTER,
                &self.meshes[i].name,
                egui::FontId::proportional(crate::theme::text::BODY),
                theme::TEXT,
            );
            if resp.drag_started() {
                self.carry_mesh = Some(i);
            }
            if resp.clicked() {
                let (x, z) = (self.doc.w * 0.5, self.doc.d * 0.55);
                self.add_mesh_at(i, x, z);
            }
            resp.on_hover_text(format!("{} triangles", self.meshes[i].tris.len())).on_hover_cursor(egui::CursorIcon::Grab);
        }
    }
    fn inspector(&mut self, ui: &mut egui::Ui) {
        match self.sel {
            Some(k) => {
                let (w, d) = (self.doc.w, self.doc.d);
                let name = self.label(&self.doc.items[k]);
                let mut todo = vec![];
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(&name).size(crate::theme::text::HEADING).strong().color(theme::TEXT));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        if theme::tool_button(ui, "delete", false, "Delete", "Del", "Take this piece out of the room").clicked() {
                            todo.push("delete");
                        }
                        if theme::tool_button(ui, "duplicate", false, "Duplicate", "Ctrl+D", "Another one next to it").clicked() {
                            todo.push("dup");
                        }
                    });
                });
                let it = &mut self.doc.items[k];
                let wall = is_wall(it);
                theme::section(ui, "Place");
                theme::kit::prop_row(ui, "Position", "", |ui| {
                    ui.add(theme::drag_value(&mut it.x).range(0.0..=w).speed(0.01).suffix(" m"));
                    ui.add(theme::drag_value(&mut it.z).range(0.0..=d).speed(0.01).suffix(" m"));
                });
                if !wall {
                    theme::kit::prop_row(ui, "Turn", "", |ui| {
                        if crate::theme::icon_btn(ui, "rotate_left", "90° left (Shift+E)").clicked() {
                            it.rot = (it.rot - 90.0).rem_euclid(360.0);
                        }
                        ui.add(theme::drag_value(&mut it.rot).range(0.0..=360.0).speed(1.0).suffix("°"));
                        if crate::theme::icon_btn(ui, "rotate", "90° right (E)").clicked() {
                            it.rot = (it.rot + 90.0).rem_euclid(360.0);
                        }
                    });
                }
                let hmax = self.doc.h;
                theme::kit::prop_row(ui, "Raise", "", |ui| {
                    ui.add(theme::drag_value(&mut it.lift).range(-hmax..=hmax).speed(0.01).suffix(" m"))
                        .on_hover_text("Lift it off the floor (a shelf, a painting, a lamp on a table); negative lowers it");
                    if crate::theme::small(ui, "Floor").clicked() {
                        it.lift = 0.0;
                    }
                });
                theme::section(ui, "Size");
                if it.mesh.is_some() {
                    theme::kit::prop_row(ui, "Size", "", |ui| {
                        ui.add(theme::drag_value(&mut it.scale).range(0.05..=20.0).speed(0.005))
                            .on_hover_text("1 = its size when imported");
                    });
                } else {
                    theme::kit::prop_row(ui, "Size", "", |ui| {
                        ui.add(theme::slider(&mut it.scale, 0.5..=2.0).show_value(false));
                    });
                }
                theme::kit::prop_row(ui, "Height", "", |ui| {
                    ui.add(theme::slider(&mut it.tall, 0.3..=3.0).custom_formatter(|v, _| format!("{:.0}%", v * 100.0)))
                        .on_hover_text("Stretch it taller or shorter (100% = as designed)");
                    if crate::theme::small(ui, "Reset").clicked() {
                        it.tall = 1.0;
                    }
                });
                theme::section(ui, "Look");
                if it.mesh.is_some() {
                    theme::kit::prop_row(ui, "Tint", "", |ui| {
                        crate::ui::colour::button(ui, &mut it.color).on_hover_text("White keeps the mesh's own colours");
                    });
                } else {
                    theme::kit::prop_row(ui, "Colours", "", |ui| {
                        crate::ui::colour::button(ui, &mut it.color).on_hover_text("Main colour");
                        crate::ui::colour::button(ui, &mut it.color2).on_hover_text("Second colour");
                    });
                }
                if it.mesh.is_none() && matches!(it.kind, 17 | 18) {
                    crate::forge_ui::toggle(ui, &mut it.on, "Light on", "");
                }
                ui.add_space(12.0);
                if theme::icon_text_button(
                    ui,
                    "left",
                    "Room settings",
                    false,
                    "Size, floor and walls of the room (Esc, or click empty floor)",
                )
                .clicked()
                {
                    self.sel = None;
                }
                self.todo.extend(todo);
            }
            None => {
                ui.label(egui::RichText::new("Room").size(crate::theme::text::HEADING).strong().color(theme::TEXT));
                crate::theme::empty_note(ui, "select", "Nothing selected", "Click a piece on the plan or in the 3D view to edit it.");
                let d = &mut self.doc;
                theme::section(ui, "Size");
                theme::kit::prop_row(ui, "Floor", "", |ui| {
                    ui.add(theme::drag_value(&mut d.w).range(2.0..=12.0).speed(0.02).suffix(" m")).on_hover_text("Width");
                    ui.label(egui::RichText::new("x").color(theme::TEXT_MUTED));
                    ui.add(theme::drag_value(&mut d.d).range(2.0..=12.0).speed(0.02).suffix(" m")).on_hover_text("Depth");
                });
                theme::kit::prop_row(ui, "Height", "", |ui| {
                    ui.add(theme::drag_value(&mut d.h).range(2.2..=5.0).speed(0.01).suffix(" m"));
                });
                theme::section(ui, "Surfaces");
                for (l, s, id) in [("Floor", &mut d.floor, "rf"), ("Walls", &mut d.walls, "rw")] {
                    theme::kit::prop_row(ui, l, "", |ui| {
                        crate::ui::colour::button(ui, &mut s.color);
                        crate::theme::kit::ComboBox::from_id_salt(id).width(100.0).selected_text(PATTERNS[s.pattern as usize % 5]).show_ui(
                            ui,
                            |ui| {
                                for (i, p) in PATTERNS.iter().enumerate() {
                                    crate::theme::kit::selectable_value(ui, &mut s.pattern, i as u8, *p);
                                }
                            },
                        );
                    });
                }
                crate::forge_ui::toggle(ui, &mut d.ceiling, "Ceiling", "");
                theme::section(ui, "Placing");
                crate::forge_ui::toggle(
                    ui,
                    &mut d.snap,
                    "Snap to 5 cm",
                    "Moving pieces steps in 5 cm; turning steps in 15° (hold Shift for 1°)",
                );
            }
        }
    }
    fn plan(&mut self, ui: &mut egui::Ui, rect: Rect) {
        crate::wallpaper::exclude(rect);
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 6.0, theme::BAR);
        let (w, d) = (self.doc.w, self.doc.d);
        let k = ((rect.width() - 40.0) / w).min((rect.height() - 40.0) / d);
        let org = pos2(rect.center().x - w * k * 0.5, rect.center().y - d * k * 0.5);
        let to = |q: Vec2| pos2(org.x + q.x * k, org.y + (d - q.y) * k);
        let from = |q: egui::Pos2| Vec2::new((q.x - org.x) / k, d - (q.y - org.y) / k);
        let room = Rect::from_min_max(to(Vec2::new(0.0, d)), to(Vec2::new(w, 0.0)));
        p.rect_filled(
            room,
            0.0,
            Color32::from_rgb(
                rgbf(self.doc.floor.color).map(|v| (v * 120.0) as u8)[0],
                rgbf(self.doc.floor.color).map(|v| (v * 120.0) as u8)[1],
                rgbf(self.doc.floor.color).map(|v| (v * 120.0) as u8)[2],
            ),
        );
        let mut g = 0.5;
        while g < w {
            p.line_segment([to(Vec2::new(g, 0.0)), to(Vec2::new(g, d))], egui::Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 10)));
            g += 0.5;
        }
        let mut g = 0.5;
        while g < d {
            p.line_segment([to(Vec2::new(0.0, g)), to(Vec2::new(w, g))], egui::Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 10)));
            g += 0.5;
        }
        let wall = egui::Stroke::new(5.0, theme::TEXT_SECONDARY);
        p.line_segment([room.left_bottom(), room.left_top()], wall);
        p.line_segment([room.left_top(), room.right_top()], wall);
        p.line_segment([room.right_top(), room.right_bottom()], wall);
        p.extend(egui::Shape::dashed_line(&[room.left_bottom(), room.right_bottom()], egui::Stroke::new(1.5, theme::TEXT_MUTED), 6.0, 5.0));
        p.text(
            room.center_bottom() + vec2(0.0, 12.0),
            egui::Align2::CENTER_CENTER,
            "open side (the camera looks in from here)",
            egui::FontId::proportional(crate::theme::text::SMALL),
            theme::TEXT_MUTED,
        );
        let resp = ui.interact(rect, ui.scope_id().with("rooms_plan"), egui::Sense::click_and_drag());
        let ptr = resp.interact_pointer_pos().or(resp.hover_pos());
        let mut order: Vec<usize> = (0..self.doc.items.len()).collect();
        order.sort_by_key(|i| {
            let it = &self.doc.items[*i];
            if it.mesh.is_some() {
                1
            } else {
                match it.kind {
                    6 => 0,
                    18 => 3,
                    k if KINDS[k as usize % KINDS.len()].2 => 2,
                    _ => 1,
                }
            }
        });
        let mut hit = None;
        let mut handle = None;
        for &i in &order {
            let it = &self.doc.items[i];
            let kind = KINDS[it.kind as usize % KINDS.len()];
            let name = self.label(it);
            let wall = is_wall(it);
            let fp = footprint(&self.doc, &self.meshes, it);
            let pts: Vec<egui::Pos2> = fp.iter().map(|q| to(*q)).collect();
            let c = Color32::from_rgb(it.color[0], it.color[1], it.color[2]);
            let on = self.sel == Some(i);
            p.add(egui::Shape::convex_polygon(
                pts.clone(),
                if it.kind == 18 { c.gamma_multiply(0.35) } else { c },
                egui::Stroke::new(if on { 2.5 } else { 1.0 }, if on { theme::ACCENT } else { crate::theme::a(crate::theme::SHADOW, 140) }),
            ));
            let ctr = pos2(pts.iter().map(|q| q.x).sum::<f32>() / 4.0, pts.iter().map(|q| q.y).sum::<f32>() / 4.0);
            let box_w = (pts[0] - pts[1]).length().max((pts[1] - pts[2]).length());
            if box_w > 46.0 {
                p.text(ctr, egui::Align2::CENTER_CENTER, &name, egui::FontId::proportional(crate::theme::text::SMALL), crate::hearth::INK);
            }
            if let Some(q) = ptr {
                if inside(from(q), &fp) {
                    hit = Some(i);
                }
            }
            let _ = kind;
            if on && !wall {
                let (s, c2) = it.rot.to_radians().sin_cos();
                let lo_z = match it.mesh.and_then(|m| self.meshes.get(m)) {
                    Some(m) => m.lo[2] * it.scale,
                    None => parts(it.kind).iter().map(|p| p.lo.z).fold(f32::MAX, f32::min) * it.scale,
                } - 0.35;
                let hp = to(Vec2::new(it.x - lo_z * s, it.z + lo_z * c2));
                p.line_segment([ctr, hp], egui::Stroke::new(1.5, theme::ACCENT));
                p.circle_filled(hp, 6.0, theme::ACCENT);
                p.circle_stroke(hp, 6.0, egui::Stroke::new(1.5, theme::BACKGROUND));
                if let Some(q) = ptr {
                    if q.distance(hp) < 10.0 {
                        handle = Some(i);
                    }
                }
            }
        }
        if let Some(q) = ptr {
            if resp.hovered() && self.drag.is_none() {
                if handle.is_some() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Alias);
                } else if hit.is_some() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                }
            }
            if resp.drag_started() {
                self.drag = match (handle, hit) {
                    (Some(i), _) => Some(Drag::Turn(i)),
                    (None, Some(i)) => {
                        self.sel = Some(i);
                        let f = from(q);
                        Some(Drag::Item(i, self.doc.items[i].x - f.x, self.doc.items[i].z - f.y))
                    }
                    _ => None,
                };
            }
            if resp.clicked() {
                self.sel = handle.or(hit);
            }
            match self.drag {
                Some(Drag::Item(i, ox, oz)) if resp.dragged() => {
                    let f = from(q);
                    let (x, z) = (self.grid(f.x + ox), self.grid(f.y + oz));
                    let doc = self.doc.clone();
                    let it = &mut self.doc.items[i];
                    it.x = x;
                    it.z = z;
                    Rooms::snap(&doc, it);
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                }
                Some(Drag::Turn(i)) if resp.dragged() => {
                    let it = &mut self.doc.items[i];
                    let v = from(q) - Vec2::new(it.x, it.z);
                    let a = v.x.atan2(-v.y).to_degrees();
                    let step = if ui.input(|i| i.modifiers.shift) { 1.0 } else { 15.0 };
                    it.rot = ((a / step).round() * step).rem_euclid(360.0);
                }
                _ => {}
            }
            if let Some(kind) = self.carry {
                if ui.input(|i| i.pointer.any_released()) && rect.contains(q) {
                    let f = from(q);
                    let (x, z) = (self.grid(f.x), self.grid(f.y));
                    self.add_at(kind, x, z);
                    self.carry = None;
                }
            }
            if let Some(m) = self.carry_mesh {
                if ui.input(|i| i.pointer.any_released()) && rect.contains(q) {
                    let f = from(q);
                    let (x, z) = (self.grid(f.x), self.grid(f.y));
                    self.add_mesh_at(m, x, z);
                    self.carry_mesh = None;
                }
            }
        }
        if resp.drag_stopped() {
            self.drag = None;
        }
        p.text(
            rect.left_top() + vec2(10.0, 8.0),
            egui::Align2::LEFT_TOP,
            format!("Floor plan  ·  {:.1} × {:.1} m", w, d),
            egui::FontId::new(crate::theme::text::BODY, theme::semibold()),
            theme::TEXT_SECONDARY,
        );
    }
    fn finish(&mut self, ctx: &egui::Context) {
        for t in std::mem::take(&mut self.todo) {
            self.run(t);
        }
        if !ctx.input(|i| i.pointer.any_down()) && self.hist.changed(&self.doc) {
            self.hist.record(&self.doc);
        }
        if self.doc != self.seen {
            self.rev += 1;
            self.seen = self.doc.clone();
        }
    }
    fn status_bar(&self, ui: &mut egui::Ui) {
        let d = &self.doc;
        let (count, size) = if d.mode == 0 {
            (
                crate::util::text::pl(format!(
                    "{} room(s), {} openings, {} blocks",
                    d.plan.areas.len(),
                    d.plan.openings.len(),
                    d.plan.blocks.len()
                )),
                None,
            )
        } else {
            (format!("{} things", d.items.len()), Some(format!("{:.1} × {:.1} m, {:.1} m high", d.w, d.d, d.h)))
        };
        theme::status_bar(
            ui,
            "rooms",
            |ui| {
                theme::fact(ui, "count", count);
            },
            |ui| {
                if let Some(size) = size {
                    theme::fact(ui, "size", size);
                }
            },
        );
    }
    fn plan_screen(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let mut mode = self.doc.mode;
        let mut todo: Vec<&'static str> = vec![];
        theme::module_bar(
            ui,
            "rooms_plan",
            |ui| {
                mode_switch(ui, &mut mode);
                ui.separator();
                theme::segmented(
                    ui,
                    &mut self.pu.three_d,
                    &[
                        (false, "Plan", "Draw and arrange from above"),
                        (true, "3D blockout", "Walls, doors, windows and boxes with prototype textures"),
                    ],
                );
                ui.separator();
                ui.label(egui::RichText::new("Snap").color(theme::TEXT_SECONDARY));
                theme::segmented(
                    ui,
                    &mut self.pu.snap,
                    &[(0.05f32, "5 cm", "Fine"), (0.25, "25 cm", "Usual"), (1.0, "1 m", "Blockout grid")],
                );
            },
            |_ui| {},
        );
        self.status_bar(ui);
        self.plan_mode(ui);
        if !ctx.text_edit_focused() {
            ctx.input_mut(|i| {
                use egui::{Key, Modifiers};
                if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) {
                    todo.push("redo");
                } else if i.consume_key(Modifiers::COMMAND, Key::Z) {
                    todo.push("undo");
                }
            });
        }
        self.todo.extend(todo);
        if mode != 0 {
            self.doc.mode = mode;
            self.hist.last_mut().mode = mode;
        }
        self.finish(&ctx);
    }
}
impl Rooms {
    /// Export: the background picture, or the floor plan as a drawing or as plain 3D boxes.
    fn export_card(&mut self, ui: &mut egui::Ui) {
        use crate::ui::export_card::{self, ExportCard, Format};
        if self.doc.mode == 0 {
            let card = ExportCard::new("rooms", "The floor plan as a drawing, or as 3D boxes")
                .nothing_when(self.doc.plan.areas.is_empty(), "Draw a room first");
            let mut what = "";
            let pressed = card.show(ui, |ui, end| {
                let list = [
                    Format::new("svg", "Drawing (SVG)", "The floor plan with names and sizes, for sharing"),
                    Format::new("obj", "3D boxes (OBJ)", "Floors, walls and boxes in metres, to build on in a 3D program"),
                ];
                what = export_card::formats(ui, &mut self.plan_format, &list);
                end.main(format!("Export {}…", what.to_uppercase()));
            });
            match what {
                "svg" if pressed => self.save_text("floorplan.svg", "svg", self.doc.plan.svg()),
                "obj" if pressed => self.save_text("blockout.obj", "obj", self.doc.plan.obj()),
                _ => {}
            }
            return;
        }
        let card = ExportCard::new("rooms", "The background as a picture")
            .nothing_when(self.doc.items.is_empty(), "Put a piece in the room first");
        let pressed = card.show(ui, |ui, end| {
            let light = LIGHTS[self.doc.light as usize % LIGHTS.len()].to_lowercase();
            let about = format!("{}, {light} light, as in the view", ["Shaded", "Line art"][self.doc.style as usize % 2]);
            export_card::formats(ui, &mut (), &[Format::new((), "PNG picture", &about)]);
            theme::kit::prop_row(ui, "Size", "", |ui| {
                let label = |i: usize| format!("{} × {}", SIZES[i].0, SIZES[i].1);
                let now = label(self.doc.size as usize % SIZES.len());
                theme::kit::ComboBox::from_id_salt("rooms_size").width(ui.available_width()).selected_text(now).show_ui(ui, |ui| {
                    for i in 0..SIZES.len() {
                        theme::kit::selectable_value(ui, &mut self.doc.size, i as u8, label(i));
                    }
                });
            });
            let tip = "Writes NAME_guides.png beside it, a see-through layer for your drawing program";
            theme::kit::switch(ui, &mut self.doc.guides_file, "Perspective guides too", tip);
            end.main("Export PNG…");
        });
        if pressed {
            self.todo.push("render");
        }
    }
}
impl Tab for Rooms {
    fn undo_step(&mut self, redo: bool) -> bool {
        self.todo.push(if redo { "redo" } else { "undo" });
        true
    }
    fn forge_files(&mut self, stem: &str, cx: &mut TabCtx) -> Vec<crate::auto_export::ForgeFile> {
        if self.doc.items.is_empty() || self.save_entries(cx).is_empty() {
            return vec![];
        }
        let (w, h) = SIZES[self.doc.size as usize % 3];
        let (w, h) = (w as u32, h as u32);
        let (doc, meshes) = (self.doc.clone(), self.meshes.clone());
        vec![crate::auto_export::ForgeFile::later("backgrounds", format!("{stem}.png"), move || {
            let (px, _) = render(&doc, &meshes, w as usize * 2, h as usize * 2);
            let Some(big) = image::RgbaImage::from_raw(w * 2, h * 2, px) else { return vec![] };
            let small = image::imageops::resize(&big, w, h, image::imageops::FilterType::Triangle);
            crate::imgfmt::png(w, h, small.as_raw(), image::ExtendedColorType::Rgba8).unwrap_or_default()
        })]
    }
    fn id(&self) -> &'static str {
        "rooms"
    }
    fn key_lists(&self, _ctx: &egui::Context) -> &'static [&'static crate::ui::key_list::KeyList] {
        if self.doc.mode == 0 { crate::modules::model::key_lists::ON_PLAN } else { crate::modules::model::key_lists::ON_SHOT }
    }
    fn menus(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        // The floor plan is another document: it has nothing to empty here.
        if self.doc.mode == 0 {
            return;
        }

        if crate::ui::menu::item(ui, "delete", "Empty the room").on_hover_text("Take every piece out (Ctrl+Z brings them back)").clicked() {
            self.todo.push("empty");
            ui.close();
        }
    }
    fn bar_end(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        self.export_card(ui);
    }
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        if crate::theme::rename_key(ui.ctx()) {
            crate::theme::focus_field(ui.ctx(), "rooms_name");
        }
        if let Some(p) = crate::ui::files::take("rooms_mesh") {
            match mesh_from_file(&p) {
                Ok(m) => self.add_mesh(m),
                Err(e) => notify(Level::Error, format!("Couldn't read {}: {e}", p.display())),
            }
        }
        let ctx = ui.ctx().clone();
        self.sel = self.sel.filter(|k| *k < self.doc.items.len());
        if self.doc.mode == 0 {
            self.plan_screen(ui);
            return;
        }
        let ctx2 = ctx.clone();
        self.make_thumbs(&ctx2);
        let (mut view, mut cam, mut fov, mut light, mut style, mut guides) =
            (self.view, self.doc.cam, self.doc.fov, self.doc.light, self.doc.style, self.doc.guides);
        let mut mode = self.doc.mode;
        theme::module_bar(
            ui,
            "rooms",
            |ui| {
                mode_switch(ui, &mut mode);
                ui.separator();
                theme::segmented(
                    ui,
                    &mut view,
                    &[
                        (0u8, "Plan", "The floor plan only"),
                        (1, "Plan + 3D", "The plan and the finished picture side by side"),
                        (2, "3D", "The finished picture only"),
                    ],
                );
                ui.separator();
                let r = theme::quiet_button(
                    ui,
                    &format!("Camera: {}  ▾", CAMS[cam as usize % CAMS.len()]),
                    "Where the picture is taken from, and the lens",
                );
                crate::ui::menu::of(&r).stays_open().show(|ui| {
                    ui.set_min_width(220.0);
                    theme::section(ui, "Camera");
                    for (i, c) in CAMS.iter().enumerate() {
                        crate::ui::menu::value(ui, &mut cam, i as u8, &c).on_hover_text(if i == 5 {
                            "Drag empty space in the 3D view to turn round the room, scroll to come closer"
                        } else {
                            ""
                        });
                    }
                    theme::section(ui, "Lens");
                    ui.add(theme::slider(&mut fov, 30.0..=100.0).suffix("°")).on_hover_text("Narrow (flat) to wide (strong perspective)");
                });
                theme::segmented(
                    ui,
                    &mut light,
                    &[
                        (0u8, "Day", "Daylight through the windows"),
                        (1, "Evening", "Low warm sun, lamps glowing"),
                        (2, "Night", "Dark outside; only the lamps light the room"),
                    ],
                );
                theme::segmented(
                    ui,
                    &mut style,
                    &[(0u8, "Shaded", "Colours and light"), (1, "Line art", "White with black outlines, ready to colour")],
                );
                crate::theme::kit::toggle_value(ui, &mut guides, "Guides")
                    .on_hover_text("Perspective lines through the vanishing points, to line up drawings");
            },
            |_| {},
        );
        self.status_bar(ui);
        (self.view, self.doc.cam, self.doc.fov, self.doc.light, self.doc.style, self.doc.guides) = (view, cam, fov, light, style, guides);
        let spec = crate::ui::dock::PanelSpec {
            id: "rooms_lib_dock",
            tabs: LIB_TAB,
            active: 0,
            menu: false,
            fold: false,
            control_rows: 0,
            footer: false,
        };
        crate::ui::dock::movable::movable(
            ui,
            "rooms_lib",
            crate::ui::dock::Edge::Left,
            crate::theme::size::DOCK_NARROW,
            &spec,
            Default::default(),
            |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    egui::Frame::NONE.inner_margin(egui::Margin::same(theme::size::INSET as i8)).show(ui, |ui| self.catalogue(ui, cx))
                });
            },
        );
        let spec = crate::ui::dock::PanelSpec {
            id: "rooms_props_dock",
            tabs: PROPS_TAB,
            active: 0,
            menu: false,
            fold: false,
            control_rows: 0,
            footer: false,
        };
        crate::ui::dock::movable::movable(
            ui,
            "rooms_props",
            crate::ui::dock::Edge::Right,
            crate::theme::size::DOCK_MEDIUM,
            &spec,
            Default::default(),
            |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    egui::Frame::NONE.inner_margin(egui::Margin::same(theme::size::INSET as i8)).show(ui, |ui| self.inspector(ui))
                });
            },
        );
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::BACKGROUND).inner_margin(egui::Margin::same(12))).show(
            ui,
            |ui| {
                let full = ui.max_rect();
                let (plan_r, view_r) = match self.view {
                    0 => (Some(full), None),
                    2 => (None, Some(full)),
                    _ => {
                        let tall = full.height() > full.width() * 0.75;
                        let (a, b) = if tall { (full.top(), full.height()) } else { (full.left(), full.width()) };
                        let at = a + b * self.split.clamp(0.15, 0.85);
                        let bar = if tall {
                            Rect::from_min_max(pos2(full.left(), at - 5.0), pos2(full.right(), at + 5.0))
                        } else {
                            Rect::from_min_max(pos2(at - 5.0, full.top()), pos2(at + 5.0, full.bottom()))
                        };
                        let r = ui.interact(bar, egui::Id::unique("rooms_split"), egui::Sense::drag());
                        if r.hovered() || r.dragged() {
                            ui.ctx().set_cursor_icon(if tall {
                                egui::CursorIcon::ResizeVertical
                            } else {
                                egui::CursorIcon::ResizeHorizontal
                            });
                        }
                        if r.dragged()
                            && let Some(q) = r.interact_pointer_pos()
                        {
                            self.split = (((if tall { q.y } else { q.x }) - a) / b).clamp(0.15, 0.85);
                        }
                        ui.painter().rect_filled(
                            bar.shrink(3.5),
                            2.0,
                            if r.hovered() || r.dragged() { theme::ACCENT } else { theme::SEPARATOR },
                        );
                        if tall {
                            (
                                Some(Rect::from_min_max(full.min, pos2(full.max.x, at - 6.0))),
                                Some(Rect::from_min_max(pos2(full.min.x, at + 6.0), full.max)),
                            )
                        } else {
                            (
                                Some(Rect::from_min_max(full.min, pos2(at - 6.0, full.max.y))),
                                Some(Rect::from_min_max(pos2(at + 6.0, full.min.y), full.max)),
                            )
                        }
                    }
                };
                if let Some(r) = plan_r {
                    self.plan(ui, r);
                }
                if let Some(area) = view_r {
                    let (sw, sh) = SIZES[self.doc.size as usize % 3];
                    let aspect = sw as f32 / sh as f32;
                    let vw = area.width().min(area.height() * aspect);
                    let rect = Rect::from_center_size(area.center(), vec2(vw, vw / aspect));
                    let busy = self.drag.is_some() || ctx.input(|i| i.pointer.any_down());
                    let ppp = ctx.pixels_per_point();
                    let pw = (((vw * ppp) as usize) / if busy { 2 } else { 1 }).clamp(64, 1400);
                    let ph = (pw as f32 / aspect) as usize;
                    let key = (self.rev, pw, self.sel);
                    if self.tex.as_ref().is_none_or(|t| t.1 != key) {
                        let (px, ids) = render_sel(&self.doc, &self.meshes, pw, ph, self.sel.map_or(0, |k| k as u32 + 1));
                        self.ids = ids;
                        let img = egui::ColorImage::from_rgba_unmultiplied([pw, ph], &px);
                        match &mut self.tex {
                            Some(t) => {
                                t.0.set(img, egui::TextureOptions::LINEAR);
                                t.1 = key;
                            }
                            None => self.tex = Some((ctx.load_texture("rooms_view", img, egui::TextureOptions::LINEAR), key)),
                        }
                    }
                    crate::wallpaper::exclude(rect);
                    if let Some(t) = &self.tex {
                        ui.painter().image(t.0.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), crate::theme::NO_TINT);
                    }
                    if self.doc.guides {
                        let gp = ui.painter_at(rect);
                        for (a, b, c) in guide_lines(&self.doc, rect.width(), rect.height()) {
                            gp.line_segment(
                                [rect.min + vec2(a[0], a[1]), rect.min + vec2(b[0], b[1])],
                                egui::Stroke::new(1.0, Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])),
                            );
                        }
                    }
                    let resp = ui.interact(rect, ui.scope_id().with("rooms_view"), egui::Sense::click_and_drag());
                    let pick = |q: egui::Pos2| -> Option<usize> {
                        let (u, v) = ((q.x - rect.left()) / rect.width(), (q.y - rect.top()) / rect.height());
                        if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
                            return None;
                        }
                        let (x, y) = ((u * pw as f32) as usize, (v * ph as f32) as usize);
                        self.ids.get(y * pw + x).filter(|i| **i > 0).map(|i| *i as usize - 1)
                    };
                    let floor_at = |doc: &Doc, q: egui::Pos2| -> Option<Vec3> {
                        let cam = room_cam(doc);
                        let dir = cam.ray((q.x - rect.left()) / rect.width(), (q.y - rect.top()) / rect.height(), aspect);
                        (dir.y < -0.01).then(|| cam.eye + dir * (-cam.eye.y / dir.y))
                    };
                    if let Some(q) = resp.interact_pointer_pos().or(resp.hover_pos()) {
                        if resp.drag_started() {
                            self.drag = match pick(q) {
                                Some(i) => {
                                    self.sel = Some(i);
                                    floor_at(&self.doc, q).map(|f| Drag::Item(i, self.doc.items[i].x - f.x, self.doc.items[i].z - f.z))
                                }
                                None => {
                                    if self.doc.cam != 5 {
                                        self.doc.cam = 5;
                                    }
                                    Some(Drag::Orbit)
                                }
                            };
                        }
                        if resp.clicked() {
                            self.sel = pick(q);
                        }
                        match self.drag {
                            Some(Drag::Item(i, ox, oz)) if resp.dragged() => {
                                if let Some(f) = floor_at(&self.doc, q) {
                                    let (x, z) = (self.grid(f.x + ox), self.grid(f.z + oz));
                                    let doc = self.doc.clone();
                                    let it = &mut self.doc.items[i];
                                    it.x = x;
                                    it.z = z;
                                    Rooms::snap(&doc, it);
                                }
                            }
                            Some(Drag::Orbit) if resp.dragged() => {
                                let d = resp.drag_delta();
                                if ctx.input(|i| i.modifiers.shift || i.pointer.middle_down() || i.pointer.secondary_down()) {
                                    self.doc.lift = (self.doc.lift + d.y * 0.01).clamp(-3.0, 6.0);
                                    self.doc.orbit[0] += d.x * 0.1;
                                } else {
                                    self.doc.orbit[0] += d.x * 0.4;
                                    self.doc.orbit[1] = (self.doc.orbit[1] + d.y * 0.3).clamp(-60.0, 89.0);
                                }
                            }
                            _ => {}
                        }
                        if resp.hovered() {
                            let (up, dn) = ctx.input(|i| {
                                // As in every 3D view, Q and E fly only while the right button is down: E alone turns the piece.
                                let fly = i.pointer.secondary_down();
                                (
                                    fly && i.key_down(egui::Key::E) || i.key_down(egui::Key::PageUp),
                                    fly && i.key_down(egui::Key::Q) || i.key_down(egui::Key::PageDown),
                                )
                            });
                            if (up || dn) && !ctx.text_edit_focused() {
                                if self.doc.cam != 5 {
                                    self.doc.cam = 5;
                                }
                                self.doc.lift = (self.doc.lift + if up { 0.03 } else { -0.03 }).clamp(-3.0, 6.0);
                                ctx.request_repaint();
                            }
                        }
                        if resp.hovered() {
                            let sc = ctx.input(|i| i.smooth_scroll_delta.y);
                            if sc != 0.0 {
                                if self.doc.cam != 5 {
                                    self.doc.cam = 5;
                                }
                                self.doc.orbit[2] = (self.doc.orbit[2] * (1.0 - sc * 0.0015)).clamp(0.3, 4.0);
                            }
                        }
                        if let Some(kind) = self.carry {
                            if ctx.input(|i| i.pointer.any_released()) && rect.contains(q) {
                                if let Some(f) = floor_at(&self.doc, q) {
                                    let (x, z) = (self.grid(f.x), self.grid(f.z));
                                    self.add_at(kind, x, z);
                                }
                                self.carry = None;
                            }
                        }
                        if let Some(m) = self.carry_mesh {
                            if ctx.input(|i| i.pointer.any_released()) && rect.contains(q) {
                                if let Some(f) = floor_at(&self.doc, q) {
                                    let (x, z) = (self.grid(f.x), self.grid(f.z));
                                    self.add_mesh_at(m, x, z);
                                }
                                self.carry_mesh = None;
                            }
                        }
                    }
                    if resp.drag_stopped() {
                        self.drag = None;
                    }
                    resp.on_hover_text(
                        "Click a piece to pick it, drag it to move it; drag empty space to turn round the room, scroll to zoom",
                    );
                }
                if let (Some(kind), Some(q)) = (self.carry, ctx.input(|i| i.pointer.interact_pos())) {
                    ui.painter().text(
                        q + vec2(14.0, 4.0),
                        egui::Align2::LEFT_CENTER,
                        KINDS[kind as usize].0,
                        egui::FontId::new(crate::theme::text::BODY, theme::semibold()),
                        theme::ACCENT,
                    );
                    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                }
                if let (Some(m), Some(q)) = (self.carry_mesh, ctx.input(|i| i.pointer.interact_pos())) {
                    if let Some(mm) = self.meshes.get(m) {
                        ui.painter().text(
                            q + vec2(14.0, 4.0),
                            egui::Align2::LEFT_CENTER,
                            &mm.name,
                            egui::FontId::new(crate::theme::text::BODY, theme::semibold()),
                            theme::ACCENT,
                        );
                        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                    }
                }
                if ctx.input(|i| i.pointer.any_released()) {
                    self.carry = None;
                    self.carry_mesh = None;
                }
            },
        );
        if !ctx.text_edit_focused() {
            ctx.input_mut(|i| {
                use egui::{Key, Modifiers};
                if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) {
                    self.todo.push("redo");
                } else if i.consume_key(Modifiers::COMMAND, Key::Z) {
                    self.todo.push("undo");
                }
                if i.consume_key(Modifiers::COMMAND, Key::D) {
                    self.todo.push("dup");
                }
                if i.key_pressed(Key::Delete) {
                    self.todo.push("delete");
                }
                if i.key_pressed(Key::Escape) {
                    self.sel = None;
                }
                if i.key_pressed(Key::E) && !i.modifiers.command && !i.pointer.secondary_down() {
                    self.todo.push(if i.modifiers.shift { "turnback" } else { "turn" });
                }
                if let Some(k) = self.sel {
                    let step = if i.modifiers.shift { 0.25 } else { 0.05 };
                    let (dx, dz) = (
                        i.key_pressed(Key::ArrowRight) as i32 - i.key_pressed(Key::ArrowLeft) as i32,
                        i.key_pressed(Key::ArrowUp) as i32 - i.key_pressed(Key::ArrowDown) as i32,
                    );
                    if dx != 0 || dz != 0 {
                        let doc = self.doc.clone();
                        let it = &mut self.doc.items[k];
                        it.x += dx as f32 * step;
                        it.z += dz as f32 * step;
                        Rooms::snap(&doc, it);
                    }
                }
            });
        }
        if mode != self.doc.mode {
            self.doc.mode = mode;
            self.hist.last_mut().mode = mode;
        }
        self.finish(&ctx);
    }
    fn help(&self) -> &'static str {
        "Floor plan: draw square rooms (R) or any shape (P), add doors (D) and windows (W) on walls, labelled blockout boxes (B) and connections (L). Give rooms a purpose, what the player finds and what is locked; the level check says what cannot be reached. 3D blockout shows it with prototype textures, and it saves as SVG or OBJ\nBackground shot: 3D view: drag turns and tilts, Shift / middle / right drag, Page Up / Page Down, or Q / E with the right button held raise and lower the camera, wheel goes nearer; drag the bar between plan and 3D to resize them\nThe floor plan and the finished picture; Plan, Plan + 3D and 3D (top left) switch between them\nAdd furniture: click its picture in the catalogue on the left, or drag it onto the plan or the view; windows, doors, paintings and shelves go on the nearest wall\nDrag a piece to move it (snaps to 5 cm); on the plan, drag its orange handle to turn it (15° steps, Shift for 1°)\nE / Shift+E turn 90°, arrow keys nudge (Shift for bigger steps), Ctrl+D duplicate, Del delete, Ctrl+Z / Ctrl+Shift+Z undo / redo\nIn the view, drag empty space to turn round the room and scroll to come closer (the Free camera); the presets frame the usual shots\nRender (top right) picks the size and saves the background as PNG\nWith nothing selected (Esc, or click empty floor) the right panel edits the room itself"
    }
    fn load_example(&mut self, _cx: &mut TabCtx) {
        let square = |x: f32, y: f32, w: f32, h: f32| vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
        let plan = &mut self.doc.plan;
        let start = plan.add_area(square(0.0, 0.0, 5.0, 4.0));
        let hall = plan.add_area(square(5.0, 0.0, 6.0, 4.0));
        let treasure = plan.add_area(square(5.0, 4.0, 6.0, 4.0));
        for (id, name, purpose) in [(start, "Entrance", 1u8), (hall, "Guard hall", 3), (treasure, "Treasure room", 6)] {
            if let Some(a) = plan.areas.iter_mut().find(|a| Some(a.id) == id) {
                a.name = name.into();
                a.purpose = purpose;
            }
        }
        for at in [glam::vec2(5.0, 2.0), glam::vec2(8.0, 4.0)] {
            plan.add_opening(at, false, 0.5);
        }
        plan.add_opening(glam::vec2(2.5, 0.0), true, 0.5);
        plan.add_block(glam::vec2(9.5, 0.3), glam::vec2(1.2, 1.2)); // in a corner, clear of the room name drawn at the centre
        plan.add_block(glam::vec2(9.2, 6.2), glam::vec2(1.0, 0.8));
        self.doc.mode = 0;
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        if self.doc == Doc::default() && self.meshes.is_empty() {
            vec![]
        } else {
            let mut v = vec![("room.json".to_string(), serde_json::to_vec(&self.doc).unwrap_or_default())];
            for (i, m) in self.meshes.iter().enumerate() {
                v.push((format!("mesh/{i}.json"), serde_json::to_vec(&**m).unwrap_or_default()));
            }
            v
        }
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let rev = self.rev + 1;
        *self = Rooms { rev, ..Rooms::fresh() };
        self.doc = e.get("room.json").and_then(|b| crate::project::parse(b)).unwrap_or_default();
        let mut i = 0;
        while let Some(m) = e.get(&format!("mesh/{i}.json")).and_then(|b| crate::project::parse::<Mesh>(b)) {
            self.meshes.push(Arc::new(m));
            i += 1;
        }
        self.seen = self.doc.clone();
        self.hist.sync(&self.doc);
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool {
        let rev = self.rev + 1;
        *self = Rooms { rev, ..Rooms::fresh() };
        true
    }
    fn revision(&self) -> Option<u64> {
        Some(self.rev)
    }
    fn commands(&self) -> Vec<(String, String)> {
        [("Render the background", "render"), ("Empty the room", "empty")].iter().map(|(l, i)| (l.to_string(), i.to_string())).collect()
    }
    fn run_command(&mut self, id: &str) {
        if let Some(t) = ["render", "empty"].iter().find(|t| **t == id) {
            self.todo.push(t);
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/tabs/rooms/tests.rs"]
mod tests;
