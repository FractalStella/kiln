use super::*;
mod input;
use crate::formats::dialogue::model::*;
use crate::modules::{particles::tabs::particles, story::tabs::dialogue::addon};
use eframe::wgpu;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};

type E = Vec<(String, Vec<u8>)>;
const BLACK: [u8; 3] = [0, 0, 0];
const NAVY: [u8; 3] = [29, 43, 83];
const PLUM: [u8; 3] = [126, 37, 83];
const BROWN: [u8; 3] = [171, 82, 54];
const DGREY: [u8; 3] = [95, 87, 79];
const LGREY: [u8; 3] = [194, 195, 199];
const CREAM: [u8; 3] = [255, 241, 232];
const RED: [u8; 3] = [255, 0, 77];
const ORANGE: [u8; 3] = [255, 163, 0];
const YELLOW: [u8; 3] = [255, 236, 39];
const PEACH: [u8; 3] = [255, 204, 170];
const GREEN: [u8; 3] = [0, 135, 81];
const BLUE: [u8; 3] = [41, 173, 255];
const VIOLET: [u8; 3] = [131, 118, 156];

struct Img {
    w: u32,
    h: u32,
    px: Vec<u8>,
}
impl Img {
    fn new(w: u32, h: u32) -> Img {
        Img { w, h, px: vec![0; (w * h * 4) as usize] }
    }
    fn set(&mut self, x: i32, y: i32, c: [u8; 3]) {
        if x >= 0 && y >= 0 && (x as u32) < self.w && (y as u32) < self.h {
            let i = ((y as u32 * self.w + x as u32) * 4) as usize;
            self.px[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
    fn rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: [u8; 3]) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                self.set(x, y, c);
            }
        }
    }
    fn circle(&mut self, cx: i32, cy: i32, r: i32, c: [u8; 3]) {
        for y in -r..=r {
            for x in -r..=r {
                if x * x + y * y <= r * r {
                    self.set(cx + x, cy + y, c);
                }
            }
        }
    }
    fn paste(&mut self, o: &Img, ox: u32) {
        for y in 0..o.h {
            for x in 0..o.w {
                let (s, d) = (((y * o.w + x) * 4) as usize, ((y * self.w + x + ox) * 4) as usize);
                self.px[d..d + 4].copy_from_slice(&o.px[s..s + 4]);
            }
        }
    }
    fn png(&self) -> Vec<u8> {
        crate::imgfmt::png(self.w, self.h, &self.px, image::ExtendedColorType::Rgba8).unwrap()
    }
}

fn keeper(f: u32) -> Img {
    let mut i = Img::new(32, 32);
    i.rect(11, 5, 20, 7, BROWN);
    i.rect(12, 8, 19, 13, PEACH);
    i.set(14, 10, BLACK);
    i.set(17, 10, BLACK);
    i.rect(15, 12, 16, 12, BROWN);
    i.rect(10, 14, 21, 22, ORANGE);
    i.rect(10, 19, 21, 19, DGREY);
    i.rect(15, 19, 16, 19, YELLOW);
    i.rect(8, 15, 9, 20, PEACH);
    i.rect(22, 15, 23, 20, PEACH);
    if f == 0 {
        i.rect(12, 23, 14, 27, NAVY);
        i.rect(17, 23, 19, 27, NAVY);
        i.rect(12, 28, 14, 29, BROWN);
        i.rect(17, 28, 19, 29, BROWN);
    } else {
        i.rect(12, 23, 14, 25, NAVY);
        i.rect(12, 26, 14, 27, BROWN);
        i.rect(17, 23, 19, 28, NAVY);
        i.rect(17, 29, 19, 30, BROWN);
    }
    i
}
fn ember(f: u32) -> Img {
    let mut i = Img::new(32, 32);
    let r = 7 + f as i32;
    i.circle(16, 16, r, RED);
    i.circle(16, 16, r - 2, ORANGE);
    i.circle(16, 16, r - 4, YELLOW);
    i.circle(16, 16, 2, CREAM);
    i
}
fn slag(f: u32) -> Img {
    let mut i = Img::new(32, 32);
    let d = f as i32;
    i.rect(7, 14 + d, 24, 26, DGREY);
    i.rect(9, 12 + d, 22, 14 + d, DGREY);
    i.rect(7, 26, 24, 27, BLACK);
    i.rect(11, 17, 13, 19, RED);
    i.rect(18, 17, 20, 19, RED);
    i.rect(12, 23, 19, 23, BLACK);
    i
}
fn smith() -> Img {
    let mut i = Img::new(32, 32);
    i.rect(11, 5, 20, 8, LGREY);
    i.rect(12, 9, 19, 14, PEACH);
    i.set(14, 11, BLACK);
    i.set(17, 11, BLACK);
    i.rect(12, 14, 19, 18, LGREY);
    i.rect(10, 19, 21, 27, RED);
    i.rect(8, 19, 9, 24, PEACH);
    i.rect(22, 19, 23, 24, PEACH);
    i.rect(12, 28, 14, 30, BROWN);
    i.rect(17, 28, 19, 30, BROWN);
    i
}
fn tiles() -> Img {
    let mut t = Img::new(128, 32);
    let mut s = 7u32;
    let mut rnd = move || {
        s = s.wrapping_mul(1664525).wrapping_add(1013904223);
        (s >> 24) as i32
    };
    for k in 0..2u32 {
        let mut a = Img::new(32, 32);
        a.rect(0, 0, 31, 31, if k == 0 { [52, 40, 36] } else { [60, 46, 40] });
        for _ in 0..40 {
            let (x, y) = (rnd() % 32, rnd() % 32);
            a.set(x, y, if k == 0 { [70, 54, 46] } else { [44, 34, 30] });
        }
        t.paste(&a, k * 32);
    }
    let mut w = Img::new(32, 32);
    w.rect(0, 0, 31, 31, DGREY);
    for y in [0, 10, 21, 31] {
        w.rect(0, y, 31, y, [60, 54, 50]);
    }
    for (x, y0, y1) in [(15, 0, 10), (6, 10, 21), (24, 10, 21), (15, 21, 31)] {
        w.rect(x, y0, x, y1, [60, 54, 50]);
    }
    t.paste(&w, 64);
    let mut f = Img::new(32, 32);
    f.rect(0, 0, 31, 31, [60, 20, 20]);
    f.rect(4, 6, 27, 31, BLACK);
    f.rect(7, 10, 24, 31, RED);
    f.rect(10, 15, 21, 31, ORANGE);
    f.rect(13, 21, 18, 31, YELLOW);
    t.paste(&f, 96);
    t
}

fn wav(s: &[f32]) -> Vec<u8> {
    let mut o = Vec::new();
    let n = (s.len() * 2) as u32;
    o.extend(b"RIFF");
    o.extend((36 + n).to_le_bytes());
    o.extend(b"WAVEfmt ");
    o.extend(16u32.to_le_bytes());
    o.extend(1u16.to_le_bytes());
    o.extend(1u16.to_le_bytes());
    o.extend(44100u32.to_le_bytes());
    o.extend(88200u32.to_le_bytes());
    o.extend(2u16.to_le_bytes());
    o.extend(16u16.to_le_bytes());
    o.extend(b"data");
    o.extend(n.to_le_bytes());
    for v in s {
        o.extend(((v.clamp(-1.0, 1.0) * 30000.0) as i16).to_le_bytes());
    }
    o
}
fn synth(secs: f32, f: impl Fn(f32) -> f32) -> Vec<f32> {
    (0..(44100.0 * secs) as usize).map(|i| f(i as f32 / 44100.0)).collect()
}
fn sounds() -> Vec<(&'static str, &'static str, u8, Vec<f32>)> {
    let tau = std::f32::consts::TAU;
    let mut s = 1u32;
    let mut noise = move || {
        s = s.wrapping_mul(1664525).wrapping_add(1013904223);
        ((s >> 16) as f32 / 32768.0) - 1.0
    };
    let pickup = synth(0.28, |t| {
        let f = 600.0 + 800.0 * (t / 0.28);
        (t * f * tau).sin() * (1.0 - t / 0.28).powf(1.5) * 0.6
    });
    let hit: Vec<f32> = (0..(44100.0 * 0.35) as usize)
        .map(|i| {
            let t = i as f32 / 44100.0;
            ((t * 70.0 * tau).sin() * 0.6 + noise() * 0.5) * (-t * 14.0).exp()
        })
        .collect();
    let win = synth(1.0, |t| {
        let n = [523.0, 659.0, 784.0, 1046.0][((t / 0.22) as usize).min(3)];
        (t * n * tau).sin() * (1.0 - t).max(0.0) * 0.5
    });
    let step: Vec<f32> = (0..(44100.0 * 0.07) as usize)
        .map(|i| {
            let t = i as f32 / 44100.0;
            noise() * 0.35 * (-t * 60.0).exp()
        })
        .collect();
    vec![
        ("Ember pickup", "magic,pickup", 6, pickup),
        ("Slag hit", "impact,hurt", 1, hit),
        ("Furnace win jingle", "magic,win", 6, win),
        ("Step", "footstep", 0, step),
    ]
}

struct Rig {
    app: Shell,
    rs: egui_wgpu::RenderState,
    ctx: egui::Context,
}
pub(crate) use crate::test_support::gpu::headless as headless_rs;
fn rig() -> Rig {
    let (_, rs) = crate::test_support::gpu::headless();
    let ctx = egui::Context::default();
    let mut cc = eframe::CreationContext::_new_kittest(ctx.clone());
    cc.wgpu_render_state = Some(rs.clone());
    let app = Shell::new(&cc, None, None, None, None, None);
    Rig { app, rs, ctx }
}
impl Rig {
    fn idx(&mut self, id: &str) -> usize {
        let i = self.app.tabs.iter().position(|t| t.id() == id).unwrap_or_else(|| panic!("no tab {id}"));
        if self.app.tabs[i].placeholder() {
            let g = self.app.gpu.clone();
            self.app.tabs[i] = make_tab(i, &g, &self.rs);
        }
        i
    }
    fn load(&mut self, id: &str, e: &E) {
        let i = self.idx(id);
        let g = self.app.gpu.clone();
        let mut cx = TabCtx { gpu: &g, rs: &self.rs, shared: &mut self.app.shared, dt: 0.016 };
        let m: HashMap<String, Vec<u8>> = e.iter().cloned().collect();
        self.app.tabs[i].load_entries(&m, &mut cx);
    }
    fn save(&mut self, id: &str) -> E {
        let i = self.idx(id);
        let g = self.app.gpu.clone();
        let mut cx = TabCtx { gpu: &g, rs: &self.rs, shared: &mut self.app.shared, dt: 0.016 };
        self.app.tabs[i].save_entries(&mut cx)
    }
    fn provided(&mut self, id: &str) -> usize {
        let i = self.idx(id);
        self.app.tabs[i].assets().len()
    }
    fn frames(&mut self, id: &str, n: usize) {
        let i = self.idx(id);
        let g = self.app.gpu.clone();
        for f in 0..n {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 900.0))),
                time: Some(f as f64 * 0.033),
                ..Default::default()
            };
            let mut cx = TabCtx { gpu: &g, rs: &self.rs, shared: &mut self.app.shared, dt: 0.016 };
            let tab = &mut self.app.tabs[i];
            let _ = crate::theme::run_headless(&self.ctx, input, |ui| {
                tab.ui(ui, &mut cx);
            });
        }
    }
    fn export(&mut self, id: &str, cmd: &str, dir: &Path) {
        std::fs::create_dir_all(dir).unwrap();
        *crate::ui::files::TEST_OUT.lock().unwrap() = Some(dir.to_path_buf());
        let i = self.idx(id);
        self.app.tabs[i].run_command(cmd);
        self.frames(id, 4);
        *crate::ui::files::TEST_OUT.lock().unwrap() = None;
    }
}
fn ext(module: &str) -> &'static str {
    suite::module(module).map_or("kdoc", |m| m.ext)
}
fn doc(root: &Path, module: &str, name: &str, e: E) -> PathBuf {
    let dir = root.join("kiln");
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join(format!("{name}.{}", ext(module)));
    project::save_doc(&p, &e).unwrap();
    p
}
fn put(root: &Path, rel: &str, b: &[u8]) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, b).unwrap();
}

fn pixel_doc(frames: &[Img], ms: u32) -> E {
    let pal: Vec<[u8; 4]> =
        [BLACK, NAVY, PLUM, GREEN, BROWN, DGREY, LGREY, CREAM, RED, ORANGE, YELLOW, [0, 228, 54], BLUE, VIOLET, [255, 119, 168], PEACH]
            .iter()
            .map(|c| [c[0], c[1], c[2], 255])
            .collect();
    let mut e: E = vec![(
        "pixel.json".into(),
        serde_json::to_vec(
            &serde_json::json!({"w": 32, "h": 32, "layers": [["Layer 1", true]], "ms": vec![ms; frames.len()], "palette": pal}),
        )
        .unwrap(),
    )];
    for (f, i) in frames.iter().enumerate() {
        e.push((format!("c/{f}_0.png"), i.png()));
    }
    e
}

#[test]
#[ignore = "needs KILN_DOGFOOD"]
fn dogfood_keeper() {
    let Ok(root) = std::env::var("KILN_DOGFOOD") else { return };
    let root = PathBuf::from(root);
    crate::ui::files::set_game_project(Some(root.clone()));
    let mut r = rig();
    let mut report: Vec<String> = vec![];

    for (name, frames, ms) in [
        ("keeper", vec![keeper(0), keeper(1)], 150u32),
        ("ember", vec![ember(0), ember(1)], 200),
        ("slag", vec![slag(0), slag(1)], 300),
        ("smith", vec![smith()], 100),
    ] {
        r.load("pixel", &pixel_doc(&frames, ms));
        r.frames("pixel", 2);
        let saved = r.save("pixel");
        report.push(format!("pixel {name}: saved {} entries", saved.len()));
        assert!(r.provided("pixel") > 0, "pixel does not offer its sprite to the Library");
        doc(&root, "pixel", name, saved);
        for (f, i) in frames.iter().enumerate() {
            put(&root, &format!("assets/sprites/{name}_{f}.png"), &i.png());
        }
        let idx = r.idx("pixel");
        for pr in r.app.tabs[idx].assets() {
            for (n, b) in (pr.files)() {
                if n == "pixel.tres" || n == "pixel_sheet.png" {
                    let text_fix = |b: Vec<u8>| {
                        if n.ends_with(".tres") {
                            String::from_utf8(b)
                                .unwrap()
                                .replace("{{RES}}pixel_sheet.png", &format!("res://assets/sprites/{name}_pixel_sheet.png"))
                                .into_bytes()
                        } else {
                            b
                        }
                    };
                    put(&root, &format!("assets/sprites/{name}_{n}"), &text_fix(b).iter().copied().collect::<Vec<u8>>());
                }
            }
        }
    }

    let t = tiles();
    let mut cells = vec![0i32; 20 * 11];
    for y in 0..11 {
        for x in 0..20 {
            cells[y * 20 + x] = if y == 0 || y == 10 || x == 0 || x == 19 { 2 } else { ((x + y) % 2) as i32 };
        }
    }
    for (x, y) in [(5, 3), (5, 4), (13, 6), (14, 6), (13, 7)] {
        cells[y * 20 + x] = 2;
    }
    cells[9] = 3;
    cells[10] = 3;
    let pal: Vec<[u8; 4]> = vec![[255, 163, 0, 255]];
    let map = serde_json::json!({"w": 20, "h": 11, "sets": [{"name": "Forge", "w": 128, "h": 32, "tile": 32, "spacing": 0, "solid": [2, 3], "template": 0}], "layers": [{"name": "Ground", "visible": true, "opacity": 1.0, "cells": cells}], "palette": pal});
    r.load("tiles", &vec![("map.json".into(), serde_json::to_vec(&map).unwrap()), ("set/0.png".into(), t.png())]);
    r.frames("tiles", 2);
    assert!(r.provided("tiles") > 0, "tiles does not offer its tileset to the Library");
    doc(&root, "tiles", "forge_room", r.save("tiles"));
    r.export("tiles", "godot", &root.join("assets/tiles"));

    let snds = sounds();
    let list: Vec<serde_json::Value> = snds.iter().enumerate().map(|(i, (n, tags, cat, s))| serde_json::json!({"id": i + 1, "name": n, "ext": "wav", "tags": tags.split(',').collect::<Vec<_>>(), "cat": cat, "rating": 4, "notes": "", "trim": [0.0, 0.0], "gain_db": 0.0, "fade": [0.0, 0.0], "normalise": false, "len": s.len() as f32 / 44100.0})).collect();
    let mut fe: E = vec![("sounds.json".into(), serde_json::to_vec(&serde_json::json!({"sounds": list, "next": snds.len() + 1})).unwrap())];
    for (i, (n, _, _, s)) in snds.iter().enumerate() {
        fe.push((format!("s/{}.wav", i + 1), wav(s)));
        put(&root, &format!("assets/audio/{}.wav", n.to_lowercase().replace(' ', "_")), &wav(s));
    }
    r.load("foley", &fe);
    r.frames("foley", 2);
    assert_eq!(r.provided("foley"), snds.len(), "foley should offer every sound to the Library");
    let fs = r.save("foley");
    report.push(format!("foley: saved {} entries (expected {})", fs.len(), 1 + snds.len()));
    doc(&root, "foley", "keeper_sounds", fs);

    let mut fx = serde_json::to_value(particles::sample_effect()).unwrap();
    fx["name"] = "FurnaceFire".into();
    r.load("particles", &vec![("effect.json".into(), serde_json::to_vec(&fx).unwrap())]);
    r.frames("particles", 2);
    assert!(r.provided("particles") > 0, "particles does not offer its effect to the Library");
    doc(&root, "particles", "furnace_fire", r.save("particles"));
    r.export("particles", "godot", &root.join("assets/fx"));
    let tscn = std::fs::read_to_string(root.join("assets/tiles/map.tscn")).unwrap();
    assert!(tscn.contains("res://assets/tiles/map.tres"), "tiles export did not use project-relative res:// paths: {tscn:.200}");
    let fxs = std::fs::read_to_string(root.join("assets/fx/furnacefire.tscn")).unwrap();
    assert!(fxs.contains("res://assets/fx/furnacefire_0.png"), "particles export paths");

    {
        let rows: [(char, [&str; 7]); 10] = [
            ('K', ["10001", "10010", "10100", "11000", "10100", "10010", "10001"]),
            ('I', ["11111", "00100", "00100", "00100", "00100", "00100", "11111"]),
            ('L', ["10000", "10000", "10000", "10000", "10000", "10000", "11111"]),
            ('N', ["10001", "11001", "10101", "10011", "10001", "10001", "10001"]),
            ('E', ["11111", "10000", "10000", "11110", "10000", "10000", "11111"]),
            ('P', ["11110", "10001", "10001", "11110", "10000", "10000", "10000"]),
            ('R', ["11110", "10001", "10001", "11110", "10100", "10010", "10001"]),
            ('M', ["10001", "11011", "10101", "10101", "10001", "10001", "10001"]),
            ('B', ["11110", "10001", "10001", "11110", "10001", "10001", "11110"]),
            ('U', ["10001", "10001", "10001", "10001", "10001", "10001", "01110"]),
        ];
        let mut fe: E = vec![("font.json".into(), serde_json::to_vec(&serde_json::json!({"name": "Kiln Pixel"})).unwrap())];
        for (ch, bits) in rows {
            let mut m = vec![0u8; 512 * 512];
            for (y, row) in bits.iter().enumerate() {
                for (x, b) in row.chars().enumerate() {
                    if b == '1' {
                        for yy in 0..50 {
                            for xx in 0..50 {
                                m[(10 + y * 50 + yy) * 512 + 100 + x * 50 + xx] = 255;
                            }
                        }
                    }
                }
            }
            fe.push((format!("g/{:04X}.png", ch as u32), crate::imgfmt::png(512, 512, &m, image::ExtendedColorType::L8).unwrap()));
        }
        r.load("font", &fe);
        r.frames("font", 1);
        assert!(r.provided("font") > 0, "fonts does not offer the font to the Library");
        let i = r.idx("font");
        let ttf: Vec<u8> =
            r.app.tabs[i].assets().iter().flat_map(|p| (p.files)()).find(|f| f.0.ends_with(".ttf")).map(|f| f.1).unwrap_or_default();
        assert!(ttf.len() > 500 && &ttf[0..4] == [0, 1, 0, 0], "the Library's font is not a TrueType file ({} bytes)", ttf.len());
        put(&root, "assets/fonts/kiln_pixel.ttf", &ttf);
        report.push(format!("font: {} bytes TrueType from {} glyphs", ttf.len(), 10));
        doc(&root, "fonts", "kiln_pixel", r.save("font"));
    }
    {
        let i = r.idx("rig2d");
        let g = r.app.gpu.clone();
        let png = root.join("assets/sprites/keeper_0.png");
        let opened = {
            let mut cx = TabCtx { gpu: &g, rs: &r.rs, shared: &mut r.app.shared, dt: 0.016 };
            r.app.tabs[i].open(&png, crate::modules::OpenAs::Other, &mut cx)
        };
        assert!(opened, "Rig 2D did not accept a PNG sprite");
        let t = std::time::Instant::now();
        while !r.app.tabs[i].loaded() && t.elapsed().as_secs() < 20 {
            r.frames("rig2d", 2);
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(r.app.tabs[i].loaded(), "Rig 2D never finished importing the sprite");
        let saved = r.save("rig2d");
        assert!(!saved.is_empty(), "Rig 2D saved nothing after importing a sprite");
        report.push(format!("rig2d: imported keeper_0.png, saved {} entries", saved.len()));
        doc(&root, "rig", "keeper_rig", saved);
    }
    let mut d = Dialogue::default();
    let sm = Character::new("Smith", "#e8400c");
    let sid = sm.id.clone();
    d.characters.push(sm);
    let mut g = Graph::new("smith_intro");
    let mk = |t: &str, s: &str, x: f32| {
        let mut n = Node::new(Ty::Line, x, 60.0);
        n.speaker = s.into();
        n.text = t.into();
        n
    };
    let mut l1 = mk("Welcome, keeper. Five embers escaped the furnace.", &sid, 260.0);
    let mut l2 = mk("Gather them before the slag does, then feed them back to the fire.", &sid, 480.0);
    let mut ch = Node::new(Ty::Choice, 700.0, 60.0);
    let end = Node::new(Ty::End, 920.0, 60.0);
    let mut l3 = mk("Cold waste that woke up angry. Do not let it touch you.", &sid, 700.0);
    l3.y = 220.0;
    l3.next = ch.id.clone();
    ch.options = vec![
        Opt { text: "I will.".into(), cond: String::new(), next: end.id.clone(), once: false },
        Opt { text: "What is slag?".into(), cond: String::new(), next: l3.id.clone(), once: false },
    ];
    l1.next = l2.id.clone();
    l2.next = ch.id.clone();
    let start = g.start.clone();
    if let Some(s) = g.node_mut(&start) {
        s.next = l1.id.clone();
    }
    g.nodes.extend([l1, l2, ch, l3, end]);
    let gid = g.id.clone();
    d.graphs.push(g);
    let meta = serde_json::json!({"dialogue": d, "images": [], "next_img": 0, "gid": gid, "charid": sid});
    r.load("dialogue", &vec![("doc.json".into(), serde_json::to_vec(&meta).unwrap())]);
    r.frames("dialogue", 2);
    let ds = r.save("dialogue");
    report.push(format!("dialogue: saved {} entries", ds.len()));
    doc(&root, "story", "smith_intro", ds);
    let files = addon::build_files(&d, "kiln_keeper", &|_| None);
    report.push(format!("dialogue addon: {} files", files.len()));
    addon::write_dir(&root, &files).unwrap();

    {
        use crate::modules::assets::tabs::library::{
            export::{self, ExportOpts, Plan},
            items,
        };
        let mut provided = vec![];
        for id in ["pixel", "tiles", "foley", "particles", "dialogue"] {
            let i = r.idx(id);
            provided.extend(r.app.tabs[i].assets());
        }
        let scene = crate::gfx::scene3d::model::BuildScene::default();
        let anims = HashMap::new();
        let list = items::build_items(&r.app.shared, &scene, &HashMap::new(), &[], &provided);
        let mut plan = Plan::new(&r.app.shared, &scene, &anims, ExportOpts::default());
        for it in &list {
            plan.add_item(it, &[]);
        }
        let dest = root.join("assets/kiln");
        let _ = std::fs::remove_dir_all(&dest);
        let progress = std::sync::atomic::AtomicUsize::new(0);
        let rep = export::run(&plan, &dest, &r.app.gpu, &progress);
        report.push(format!("library send: {} files, errors {:?}", rep.files, rep.errors));
        assert!(rep.errors.is_empty(), "{:?}", rep.errors);
        let tres = std::fs::read_dir(dest.join("textures"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .find(|p| p.extension().is_some_and(|x| x == "tres"));
        if let Some(t) = tres {
            let txt = std::fs::read_to_string(&t).unwrap();
            assert!(txt.contains("res://assets/kiln/textures/") && !txt.contains("{{RES}}"), "sprite frames path not patched: {txt}");
        }
        assert!(walk_files(&dest).iter().any(|f| f.ends_with(".wav")), "no sounds were sent to the game");
    }
    {
        let pf = root.join("game.kgame");
        let t = std::fs::read_to_string(&pf).unwrap_or_default();
        if !t.contains("default_texture_filter") {
            std::fs::write(&pf, format!("{}\n[rendering]\n\n2d/snap/snap_2d_transforms_to_pixel=true\n2d/snap/snap_2d_vertices_to_pixel=true\ntextures/canvas_textures/default_texture_filter=0\n", t.trim_end())).unwrap();
        }
    }
    put(&root, "scripts/main.gd", include_bytes!("../../../../dogfood/keeper_main.gd"));
    put(&root, "scenes/main.tscn", include_bytes!("../../../../dogfood/keeper_main.tscn"));
    put(&root, "README.md", include_bytes!("../../../../dogfood/keeper_README.md"));
    put(&root, "export_presets.cfg", include_bytes!("../../../../dogfood/export_presets_linux.cfg"));
    std::fs::write(root.join("kiln/dogfood_report.txt"), report.join("\n")).unwrap();
    println!("{}", report.join("\n"));
}

fn walk_files(d: &Path) -> Vec<String> {
    let mut v = vec![];
    if let Ok(rd) = std::fs::read_dir(d) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                v.extend(walk_files(&p));
            } else {
                v.push(p.display().to_string());
            }
        }
    }
    v
}

#[test]
#[ignore = "needs KILN_DOGFOOD"]
fn dogfood_ember() {
    use crate::gfx::scene3d::{
        glb,
        levelgen::{self, GenKind, GenOpts},
        model::BuildScene,
        ops::{self, Place},
        sel::Sel,
    };
    use crate::modules::forge::tabs::forge::newgame;
    use crate::texgen::{
        defs,
        lab::{Family, Lab, LabTex},
        ui::Vals,
    };
    let Ok(parent) = std::env::var("KILN_DOGFOOD3D") else { return };
    let parent = PathBuf::from(parent);
    let mut r = rig();
    let mut report: Vec<String> = vec![];
    let root = parent.join("EmberRun");
    let _ = std::fs::remove_dir_all(&root);
    let t = newgame::TEMPLATES.iter().find(|t| t.id == "three_d").expect("3d template");
    newgame::create(&parent, "EmberRun", t, false).unwrap();
    crate::ui::files::set_game_project(Some(root.clone()));

    let lab = Lab::global(&r.app.gpu);
    let mut shared = tabs::Shared::default();
    let mut tex = |key: &str, name: &str| {
        let i = defs::GENS.iter().position(|d| d.id == key).unwrap_or_else(|| panic!("no generator {key}"));
        let d = &defs::GENS[i];
        let v = Vals::new(d.params, d.colors);
        let t = LabTex::new(&lab.gpu, 256, 256);
        lab.render_gen(Family::Gen, i as u32, 3, &v.p, &v.c, &t);
        let px = t.read(&lab.gpu);
        (shared.add_texture(name, 256, 256, px.clone()), px)
    };
    let (floor_tex, floor_px) = tex("cobble", "Stone floor");
    let (wall_tex, wall_px) = tex("brick", "Brick wall");
    report.push(format!("texture: generated cobble + brick ({} + {} bytes)", floor_px.len(), wall_px.len()));
    put(&root, "assets/textures/cobble.png", &crate::imgfmt::png(256, 256, &floor_px, image::ExtendedColorType::Rgba8).unwrap());

    let mut scene = BuildScene::default();
    scene.name = "ember_arena".into();
    let mut sel = Sel::default();
    let mat_floor = scene.new_material("StoneFloor", Some(floor_tex));
    let mat_wall = scene.new_material("BrickWall", Some(wall_tex));
    let mat_gem = scene.new_material("EmberGem", None);
    {
        let m = scene.mat_mut(mat_gem).unwrap();
        m.color = [1.0, 0.55, 0.1];
        m.emissive = [1.0, 0.45, 0.05];
        m.emissive_strength = 2.0;
    }
    let mut o = GenOpts::default();
    o.kind = GenKind::Maze;
    o.w = 15;
    o.h = 15;
    o.cell = 3.0;
    o.height = 3.0;
    o.wall = 0.3;
    o.ceiling = false;
    o.lights = false;
    o.spawn = false;
    o.seed = 7;
    let plan = levelgen::make_plan(&o);
    let [floors, walls, _] = levelgen::plan_boxes(&plan, o.cell, o.height, o.wall, false);
    let span = |m: &glam::Mat4| {
        let c = m.w_axis.truncate();
        let h = glam::Vec3::new(m.x_axis.x, m.y_axis.y, m.z_axis.z) * 0.5;
        (c - h, c + h)
    };
    for m in &floors {
        let (a, b) = span(m);
        ops::add_block(&mut scene, &mut sel, a, b, false, Some(mat_floor), 0.0, false);
    }
    for m in &walls {
        let (a, b) = span(m);
        ops::add_block(&mut scene, &mut sel, a, b, false, Some(mat_wall), 0.0, false);
    }
    report.push(format!("level: maze {}x{} -> {} floor runs, {} wall runs", plan.w, plan.h, floors.len(), walls.len()));
    let open: Vec<(usize, usize)> = (0..plan.h).flat_map(|z| (0..plan.w).map(move |x| (x, z))).filter(|(x, z)| plan.f[*z][*x]).collect();
    let at = |(x, z): (usize, usize)| {
        (-(plan.w as f32) * o.cell * 0.5 + (x as f32 + 0.5) * o.cell, -(plan.h as f32) * o.cell * 0.5 + (z as f32 + 0.5) * o.cell)
    };
    let start = open[0];
    let (sx, sz) = at(start);
    ops::add_entity(&mut scene, &mut sel, "spawn", &Place { x: sx, y: 0.0, z: sz, rot_y: 0.0, snap: false });
    ops::add_entity(&mut scene, &mut sel, "dir", &Place { x: 0.0, y: 8.0, z: 0.0, rot_y: 0.6, snap: false });
    for k in 0..8 {
        let cell = open[(k + 1) * open.len() / 9];
        let (gx, gz) = at(cell);
        if let Some(id) = ops::add_primitive(
            &mut scene,
            &mut sel,
            &mut shared,
            "sphere",
            &Place { x: gx, y: 0.7, z: gz, rot_y: 0.0, snap: false },
            Some(mat_gem),
        ) {
            let ob = scene.obj_mut(id).unwrap();
            ob.name = format!("Gem{k}");
            ob.scl = [0.45; 3];
        }
    }
    scene.reindex();
    scene.touch();
    let files = glb::godot_bundle(&scene, &shared, "res://assets/arena").unwrap();
    report.push(format!(
        "model/level export: {} files ({})",
        files.len(),
        files.iter().map(|f| f.0.as_str()).collect::<Vec<_>>().join(", ")
    ));
    for (n, b) in &files {
        put(&root, &format!("assets/arena/{n}"), b);
    }
    for (name, frames, ms) in [("gem", vec![ember(0), ember(1)], 200u32)] {
        r.load("pixel", &pixel_doc(&frames, ms));
        r.frames("pixel", 1);
        doc(&root, "pixel", name, r.save("pixel"));
    }
    let snds = sounds();
    for (n, _, _, s) in &snds {
        put(&root, &format!("assets/audio/{}.wav", n.to_lowercase().replace(' ', "_")), &wav(s));
    }
    r.load("foley", &{ let list: Vec<serde_json::Value> = snds.iter().enumerate().map(|(i, (n, tags, cat, s))| serde_json::json!({"id": i + 1, "name": n, "ext": "wav", "tags": tags.split(',').collect::<Vec<_>>(), "cat": cat, "rating": 4, "notes": "", "trim": [0.0, 0.0], "gain_db": 0.0, "fade": [0.0, 0.0], "normalise": false, "len": s.len() as f32 / 44100.0})).collect();
        let mut e: E = vec![("sounds.json".into(), serde_json::to_vec(&serde_json::json!({"sounds": list, "next": snds.len() + 1})).unwrap())]; for (i, (_, _, _, s)) in snds.iter().enumerate() { e.push((format!("s/{}.wav", i + 1), wav(s))); } e });
    doc(&root, "foley", "ember_sounds", r.save("foley"));

    let mut d = Dialogue::default();
    let nar = Character::new("Warden", "#ffa300");
    let nid = nar.id.clone();
    d.characters.push(nar);
    let mut g = Graph::new("intro");
    let mut l1 = Node::new(Ty::Line, 260.0, 60.0);
    l1.speaker = nid.clone();
    l1.text = "The maze woke up. Collect every ember gem before the slag finds you.".into();
    let mut l2 = Node::new(Ty::Line, 480.0, 60.0);
    l2.speaker = nid.clone();
    l2.text = "Move with WASD. Walls are solid, gems are not.".into();
    let end = Node::new(Ty::End, 700.0, 60.0);
    l1.next = l2.id.clone();
    l2.next = end.id.clone();
    let st = g.start.clone();
    if let Some(s) = g.node_mut(&st) {
        s.next = l1.id.clone();
    }
    g.nodes.extend([l1, l2, end]);
    d.graphs.push(g);
    addon::write_dir(&root, &addon::build_files(&d, "ember_run", &|_| None)).unwrap();
    doc(
        &root,
        "story",
        "intro",
        vec![(
            "doc.json".into(),
            serde_json::to_vec(&serde_json::json!({"dialogue": d, "images": [], "next_img": 0, "gid": "", "charid": ""})).unwrap(),
        )],
    );

    put(&root, "scripts/main.gd", include_bytes!("../../../../dogfood/ember_main.gd"));
    put(&root, "README.md", include_bytes!("../../../../dogfood/ember_README.md"));
    put(&root, "export_presets.cfg", include_bytes!("../../../../dogfood/export_presets_linux.cfg"));
    put(&root, "scenes/main.tscn", b"[gd_scene load_steps=3 format=3]\n\n[ext_resource type=\"Script\" path=\"res://scripts/main.gd\" id=\"1\"]\n[ext_resource type=\"PackedScene\" path=\"res://assets/arena/ember_arena.tscn\" id=\"2\"]\n\n[node name=\"Main\" type=\"Node3D\"]\nscript = ExtResource(\"1\")\n\n[node name=\"Arena\" parent=\".\" instance=ExtResource(\"2\")]\n");
    std::fs::write(root.join("kiln/dogfood_report.txt"), report.join("\n")).unwrap();
    println!("{}", report.join("\n"));
}

#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn library_offers_the_latest_edit_not_a_stale_copy() {
    let mut r = rig();
    let sheet = || -> Vec<u8> {
        let (_, list) = crate::project::assets::provided_snapshot();
        list.iter()
            .filter(|p| p.source == "pixel")
            .flat_map(|p| (p.files)())
            .find(|f| f.0 == "pixel_sheet.png")
            .map(|f| f.1)
            .unwrap_or_default()
    };
    r.load("pixel", &pixel_doc(&[keeper(0), keeper(1)], 150));
    r.frames("pixel", 2);
    r.app.publish_assets();
    let first = sheet();
    assert!(!first.is_empty(), "pixel offered nothing to the Library");
    r.load("pixel", &pixel_doc(&[slag(0), slag(1)], 150));
    r.frames("pixel", 2);
    r.app.publish_assets();
    let second = sheet();
    assert_ne!(first, second, "the Library still offers the old sprite after it was edited (same name, same frame count)");
}

#[test]
#[ignore = "needs KILN_DOGFOOD_SHADERS"]
fn dogfood_animated_texture_shader_compiles_in_the_engine() {
    use crate::modules::assets::tabs::library::{
        export::{self, ExportOpts, Plan},
        items,
    };
    use crate::texgen::anim::{QuickOpts, build_quick};
    let Ok(dir) = std::env::var("KILN_DOGFOOD_SHADERS") else { return };
    let dir = PathBuf::from(dir);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let r = rig();
    let mut s = tabs::Shared::default();
    let a = s.add_texture("Lava", 8, 8, vec![200; 256]);
    let mut anims = HashMap::new();
    let mut ids = HashMap::new();
    for kind in ["scroll", "pulse", "flicker", "wave"] {
        if let Some(g) = build_quick(&QuickOpts { kind: kind.into(), ..Default::default() }) {
            if kind == "scroll" {
                anims.insert(a, Arc::new(g));
                ids.insert(a, kind.to_string());
            }
        }
    }
    let scene = crate::gfx::scene3d::model::BuildScene::default();
    let list = items::build_items(&s, &scene, &ids, &[], &[]);
    let mut plan = Plan::new(&s, &scene, &anims, ExportOpts::shader_only());
    for it in &list {
        plan.add_item(it, &[]);
    }
    let progress = std::sync::atomic::AtomicUsize::new(0);
    let rep = export::run(&plan, &dir, &r.app.gpu, &progress);
    println!("exported {} files, errors {:?}", rep.files, rep.errors);
    for f in walk_files(&dir) {
        println!("  {f}");
    }
}

#[test]
#[ignore = "needs KILN_DOGFOOD_PLAN"]
fn dogfood_planning_modules() {
    let Ok(root) = std::env::var("KILN_DOGFOOD_PLAN") else { return };
    let root = PathBuf::from(root);
    let mut r = rig();
    let mut report: Vec<String> = vec![];
    let tmp = root.join("kiln/source");
    std::fs::create_dir_all(&tmp).unwrap();
    let design = "# Kiln Keeper design\n\nA small top-down game about feeding a furnace.\n\n## Loop\n- Collect 5 embers\n- Avoid the slag\n- Feed the furnace\n\n## Characters\n**Smith**: gives the goal.\n**Slag**: chases the player.\n";
    let items = "id,name,kind,value\n1,Ember,pickup,1\n2,Slag,enemy,0\n3,Furnace,goal,5\n4,Smith,npc,0\n";
    let tasks = "task,status\nDraw the keeper,done\nBuild the room,done\nWrite the smith dialogue,done\nAdd a second room,todo\n";
    let pitch = "# Kiln Keeper\n\n## One line\nFeed the furnace before the slag finds you\n\n## Why it works\n- Tiny rules, instant restart\n- Made entirely in Kiln\n";
    for (n, t) in [("design.md", design), ("items.csv", items), ("tasks.csv", tasks), ("pitch.md", pitch), ("lore.md", design)] {
        std::fs::write(tmp.join(n), t).unwrap();
    }
    for tab in ["scribe", "database", "notes", "board", "mind", "present"] {
        let i = r.idx(tab);
        let g = r.app.gpu.clone();
        let mut accepted: Vec<&str> = vec![];
        let want: &[&str] = match tab {
            "scribe" | "mind" => &["design.md"],
            "database" => &["items.csv"],
            "notes" => &["lore.md"],
            "board" => &["tasks.csv"],
            _ => &["pitch.md"],
        };
        for f in want.iter().copied() {
            let mut cx = TabCtx { gpu: &g, rs: &r.rs, shared: &mut r.app.shared, dt: 0.016 };
            if r.app.tabs[i].open(&tmp.join(f), crate::modules::OpenAs::Here, &mut cx) {
                accepted.push(f);
                r.frames(tab, 2);
                break;
            }
        }
        let saved = r.save(tab);
        report.push(format!("{tab}: accepted {:?}, saved {} entries", accepted, saved.len()));
        assert!(
            !accepted.is_empty() && !saved.is_empty(),
            "{tab} did not import {want:?} (accepted {accepted:?}, saved {} entries)",
            saved.len()
        );
        if !saved.is_empty() {
            let m = match tab {
                "database" => "database",
                "present" => "present",
                "scribe" => "scribe",
                other => other,
            };
            doc(&root, m, &format!("keeper_{tab}"), saved);
        }
    }
    for tab in ["notes", "board", "mind", "present", "playtest", "scenes", "cut", "rooms", "pose", "rig2d", "model"] {
        let i = r.idx(tab);
        let g = r.app.gpu.clone();
        {
            let mut cx = TabCtx { gpu: &g, rs: &r.rs, shared: &mut r.app.shared, dt: 0.016 };
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| r.app.tabs[i].example(&mut cx)));
        }
        r.frames(tab, 2);
        let saved = r.save(tab);
        report.push(format!("{tab}: sample scenario, saved {} entries", saved.len()));
        if !saved.is_empty() {
            let m = suite::MODULES.iter().find(|m| m.tabs.contains(&tab)).map_or(tab, |m| m.id);
            let dir = root.join("kiln/samples");
            std::fs::create_dir_all(&dir).unwrap();
            let e = saved;
            project::save_doc(&dir.join(format!("{tab}.{}", ext(m))), &e).unwrap();
        }
    }
    println!("{}", report.join("\n"));
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_library_send_to_game_button_writes_every_module_asset_into_the_game() {
    use egui_kittest::{Harness, kittest::Queryable};
    // The Library, Pixel and Audio are hidden for now (suite::HIDDEN): a hidden tab draws nothing to press.
    if ["assets", "pixel", "audio"].iter().any(|m| suite::hidden(m)) {
        eprintln!("skipped: the Library, Pixel or Audio is hidden in suite::HIDDEN");
        return;
    }
    let game = std::env::temp_dir().join(format!("kiln-send-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&game);
    std::fs::create_dir_all(&game).unwrap();
    crate::ui::files::set_game_project(Some(game.clone()));
    let mut r = rig();
    r.load("pixel", &pixel_doc(&[keeper(0), keeper(1)], 150));
    r.frames("pixel", 2);
    let snds = sounds();
    let list: Vec<serde_json::Value> = snds.iter().enumerate().map(|(i, (n, tags, cat, s))| serde_json::json!({"id": i + 1, "name": n, "ext": "wav", "tags": tags.split(',').collect::<Vec<_>>(), "cat": cat, "rating": 4, "notes": "", "trim": [0.0, 0.0], "gain_db": 0.0, "fade": [0.0, 0.0], "normalise": false, "len": s.len() as f32 / 44100.0})).collect();
    let mut fe: E = vec![("sounds.json".into(), serde_json::to_vec(&serde_json::json!({"sounds": list, "next": snds.len() + 1})).unwrap())];
    for (i, (_, _, _, s)) in snds.iter().enumerate() {
        fe.push((format!("s/{}.wav", i + 1), wav(s)));
    }
    r.load("foley", &fe);
    r.frames("foley", 2);
    r.app.frame = 60;
    r.app.publish_assets();
    let lib = r.idx("library");
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 900.0))
        .with_context_setup(|ctx| theme::apply(ctx))
        .allow_missing_glyphs()
        .with_accessibility_check(false)
        .build_ui_state(
            move |ui, r: &mut Rig| {
                let g = r.app.gpu.clone();
                let mut cx = TabCtx { gpu: &g, rs: &r.rs, shared: &mut r.app.shared, dt: 0.016 };
                r.app.tabs[lib].ui(ui, &mut cx);
            },
            r,
        );
    h.run_steps(6);
    let n = h.query_all_by_label("Send to game").next().expect("the Library has no Send to game button while a game is open");
    n.click();
    h.run_steps(4);
    let t = std::time::Instant::now();
    let mut files: Vec<String> = vec![];
    while t.elapsed().as_secs() < 20 {
        h.run_steps(2);
        std::thread::sleep(std::time::Duration::from_millis(50));
        files = walk_files(&game.join("assets/kiln"));
        if files.iter().any(|f| f.ends_with(".wav")) && files.iter().any(|f| f.ends_with(".png")) {
            break;
        }
    }
    println!("sent: {files:?}");
    assert!(files.iter().any(|f| f.ends_with(".png")), "no sprite arrived in assets/kiln: {files:?}");
    assert!(files.iter().filter(|f| f.ends_with(".wav")).count() >= 4, "not every sound arrived in assets/kiln: {files:?}");
    assert!(files.iter().any(|f| f.ends_with(".tres")), "no SpriteFrames resource arrived: {files:?}");
    assert!(
        !files.iter().any(|f| f.ends_with(".abr") || f.ends_with(".sut") || f.ends_with(".kbrush")),
        "painting-app brush files were copied into the game: {files:?}"
    );
}

#[test]
#[ignore = "needs KILN_AUDIT_ONLY"]
fn audit_every_tab_for_widgets_without_an_accessible_name() {
    use egui_kittest::Harness;
    let only = std::env::var("KILN_AUDIT_ONLY").ok();
    let ids: Vec<&'static str> = crate::suite::tab_ids().into_iter().filter(|id| only.as_deref().is_none_or(|o| o == *id)).collect();
    let mut report: Vec<String> = vec![];
    for id in ids {
        let mut r = rig();
        let i = r.idx(id);
        {
            let g = r.app.gpu.clone();
            let mut cx = TabCtx { gpu: &g, rs: &r.rs, shared: &mut r.app.shared, dt: 0.016 };
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| r.app.tabs[i].example(&mut cx)));
        }
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            let mut h = Harness::builder()
                .with_size(egui::vec2(1600.0, 900.0))
                .with_context_setup(|ctx| theme::apply(ctx))
                .allow_missing_glyphs()
                .with_accessibility_check(true)
                .build_ui_state(
                    move |ui, r: &mut Rig| {
                        let g = r.app.gpu.clone();
                        let mut cx = TabCtx { gpu: &g, rs: &r.rs, shared: &mut r.app.shared, dt: 0.016 };
                        r.app.tabs[i].ui(ui, &mut cx);
                    },
                    r,
                );
            h.run_steps(4);
        }));
        if let Err(e) = res {
            let msg = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
            report.push(format!("{id}: {}", msg.lines().take(5).collect::<Vec<_>>().join(" | ")));
        }
    }
    report.retain(|l| !l.contains("Cannot get"));
    println!("ACCESSIBILITY AUDIT ({} tabs with unnamed widgets)\n{}", report.len(), report.join("\n"));
    assert!(report.is_empty(), "controls without an accessible name:\n{}", report.join("\n"));
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_shell_keyboard_reaches_the_game_through_the_real_shell() {
    use crate::modules::forge::tabs::forge::newgame;
    use egui_kittest::{Harness, kittest::Queryable};
    let Some(bin) = std::env::var_os("KILN_GODOT") else {
        eprintln!("skipped: set KILN_GODOT");
        return;
    };
    let dir = std::env::temp_dir().join(format!("kiln-shellkeys-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let t = newgame::TEMPLATES.iter().find(|t| t.id == "two_d").unwrap();
    let proj = newgame::create(&dir, "ShellKeys", t, false).unwrap();
    let marker = dir.join("keys.txt");
    std::fs::write(proj.join("k.gd"), format!("extends Node2D\nvar seen := {{}}\nfunc note(n):\n\tif not seen.has(n):\n\t\tseen[n] = true\n\t\tvar f = FileAccess.open(\"{m}\", FileAccess.READ_WRITE if FileAccess.file_exists(\"{m}\") else FileAccess.WRITE)\n\t\tf.seek_end()\n\t\tf.store_line(n)\n\t\tf.close()\nfunc _unhandled_input(e):\n\tif e is InputEventKey and e.pressed:\n\t\tif e.keycode == KEY_SPACE: note(\"SPACE\")\n\t\tif e.keycode == KEY_ENTER: note(\"ENTER\")\n\t\tif e.keycode == KEY_TAB: note(\"TAB\")\nfunc _process(_d):\n\tif Input.is_physical_key_pressed(KEY_LEFT): note(\"LEFT\")\n\tif Input.is_physical_key_pressed(KEY_D): note(\"D\")\n", m = marker.display())).unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://k.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\n").unwrap();
    unsafe {
        std::env::set_var("KILN_ENGINE_SHOT", &proj);
        std::env::set_var("KILN_GODOT", &bin);
    }
    let _env = input::EnvGuard;
    let mut r = rig();
    r.app.switch_to(suite::module("engine"));
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 900.0))
        .with_context_setup(|ctx| theme::apply(ctx))
        .allow_missing_glyphs()
        .with_accessibility_check(false)
        .build_ui_state(
            move |ui, r: &mut Rig| {
                let mut frame = eframe::Frame::_new_kittest();
                eframe::App::ui(&mut r.app, ui, &mut frame);
            },
            r,
        );
    let step = |h: &mut Harness<Rig>, secs: u64| {
        let t = std::time::Instant::now();
        while t.elapsed().as_secs() < secs {
            h.run_steps(2);
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
    };
    let t0 = std::time::Instant::now();
    while h.query_all_by_label("Play").next().is_none() {
        h.run_steps(2);
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert!(t0.elapsed().as_secs() < 90, "the Engine never became ready inside the Shell");
    }
    h.query_all_by_label("Play").next().unwrap().click();
    h.run_steps(3);
    step(&mut h, 6);
    for k in [egui::Key::Space, egui::Key::Enter, egui::Key::Tab] {
        h.key_press(k);
        h.run_steps(3);
    }
    h.key_down(egui::Key::ArrowLeft);
    h.key_down(egui::Key::D);
    step(&mut h, 2);
    h.key_up(egui::Key::ArrowLeft);
    h.key_up(egui::Key::D);
    step(&mut h, 1);
    let seen = std::fs::read_to_string(&marker).unwrap_or_default();
    println!("keys the game saw: {seen:?}");
    for want in ["SPACE", "ENTER", "TAB", "LEFT", "D"] {
        assert!(
            seen.lines().any(|l| l == want),
            "the game never saw {want}: it saw {seen:?} (focus is probably taken away from the game, or egui eats the key)"
        );
    }
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_shell_clipboard_and_composed_text_reach_the_running_game() {
    use crate::modules::forge::tabs::forge::newgame;
    use egui_kittest::{Harness, kittest::Queryable};
    let Some(bin) = std::env::var_os("KILN_GODOT") else {
        eprintln!("skipped: set KILN_GODOT");
        return;
    };
    let dir = std::env::temp_dir().join(format!("kiln-shellclip-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let t = newgame::TEMPLATES.iter().find(|t| t.id == "two_d").unwrap();
    let proj = newgame::create(&dir, "ShellClip", t, false).unwrap();
    let marker = dir.join("keys.txt");
    std::fs::write(proj.join("k.gd"), format!("extends Node2D\nvar typed := \"\"\nfunc note(n):\n\tvar f = FileAccess.open(\"{m}\", FileAccess.READ_WRITE if FileAccess.file_exists(\"{m}\") else FileAccess.WRITE)\n\tf.seek_end()\n\tf.store_line(n)\n\tf.close()\nfunc _unhandled_input(e):\n\tif e is InputEventKey and e.pressed:\n\t\tif e.ctrl_pressed and e.keycode == KEY_V: note(\"PASTE \" + DisplayServer.clipboard_get())\n\t\telif e.ctrl_pressed and e.keycode == KEY_C:\n\t\t\tDisplayServer.clipboard_set(\"from the game \u{e9}\")\n\t\t\tnote(\"COPY\")\n\t\telif e.unicode > 0:\n\t\t\ttyped += char(e.unicode)\n\t\t\tnote(\"TYPED \" + typed)\n", m = marker.display())).unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://k.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\n").unwrap();
    unsafe {
        std::env::set_var("KILN_ENGINE_SHOT", &proj);
        std::env::set_var("KILN_GODOT", &bin);
    }
    let _env = input::EnvGuard;
    let mut r = rig();
    r.app.switch_to(suite::module("engine"));
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 900.0))
        .with_context_setup(|ctx| theme::apply(ctx))
        .allow_missing_glyphs()
        .with_accessibility_check(false)
        .build_ui_state(
            move |ui, r: &mut Rig| {
                let mut frame = eframe::Frame::_new_kittest();
                eframe::App::ui(&mut r.app, ui, &mut frame);
            },
            r,
        );
    let step = |h: &mut Harness<Rig>, secs: u64| {
        let t = std::time::Instant::now();
        while t.elapsed().as_secs() < secs {
            h.run_steps(2);
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
    };
    let t0 = std::time::Instant::now();
    while h.query_all_by_label("Play").next().is_none() {
        h.run_steps(2);
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert!(t0.elapsed().as_secs() < 90, "the Engine never became ready inside the Shell");
    }
    h.query_all_by_label("Play").next().unwrap().click();
    h.run_steps(3);
    step(&mut h, 6);
    h.event(egui::Event::Paste("from kiln \u{e5} \"quoted\"".into()));
    step(&mut h, 1);
    h.event(egui::Event::Ime(egui::ImeEvent::Commit("\u{65e5}\u{672c}".into())));
    step(&mut h, 1);
    h.event(egui::Event::Copy);
    let mut copied = None;
    let started = std::time::Instant::now();
    while started.elapsed().as_secs() < 5 && copied.is_none() {
        h.run_steps(1);
        std::thread::sleep(std::time::Duration::from_millis(30));
        copied = h.output().platform_output.commands.iter().find_map(|c| match c {
            egui::OutputCommand::CopyText(text) => Some(text.clone()),
            _ => None,
        });
    }
    let seen = std::fs::read_to_string(&marker).unwrap_or_default();
    for want in ["PASTE from kiln \u{e5} \"quoted\"", "TYPED \u{65e5}\u{672c}", "COPY"] {
        assert!(seen.lines().any(|l| l == want), "missing {want:?} in {seen:?}");
    }
    assert_eq!(copied.as_deref(), Some("from the game \u{e9}"));
    use egui_kittest::kittest::NodeT;
    // Reads the tool from what is on screen: the stage tool button shown as selected.
    let tool = |h: &mut Harness<Rig>| -> u8 {
        let names = ["Select", "Move", "Rotate", "Scale", "Rect"];
        h.root()
            .children_recursive()
            .find_map(|n| {
                let a = n.accesskit_node();
                (a.is_selected() == Some(true) || a.toggled() == Some(egui::accesskit::Toggled::True))
                    .then(|| a.label())
                    .flatten()
                    .and_then(|l| names.iter().position(|x| *x == l.as_str()))
            })
            .map_or(u8::MAX, |i| i as u8)
    };
    h.query_all_by_label("Scene").next().expect("no Scene workspace button").click();
    step(&mut h, 2);
    h.hover_at(egui::pos2(800.0, 330.0));
    step(&mut h, 1);
    for (key, want) in [(egui::Key::W, 1u8), (egui::Key::E, 2), (egui::Key::R, 3), (egui::Key::Q, 0)] {
        h.key_press(key);
        h.run_steps(3);
        assert_eq!(tool(&mut h), want, "{key:?} did not change the Stage tool inside the Shell");
    }
    h.query_all_by_label("Game").next().expect("no Game workspace button").click();
    step(&mut h, 2);
    h.event(egui::Event::Paste("back again".into()));
    step(&mut h, 2);
    let seen = std::fs::read_to_string(&marker).unwrap_or_default();
    assert!(seen.lines().any(|l| l == "PASTE back again"), "the game did not get the keyboard back: {seen:?}");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_quick_open_finds_a_recent_document_of_any_module() {
    use egui_kittest::Harness;
    let dir = std::env::temp_dir().join(format!("kiln-qo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut r = rig();
    let board = r.save("board");
    let path = doc(&dir, "board", "keeper_plan", board);
    r.app.prefs.add_recent("board", &path);
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 900.0))
        .with_context_setup(|ctx| theme::apply(ctx))
        .allow_missing_glyphs()
        .with_accessibility_check(false)
        .build_ui_state(
            move |ui, r: &mut Rig| {
                let mut frame = eframe::Frame::_new_kittest();
                eframe::App::ui(&mut r.app, ui, &mut frame);
            },
            r,
        );
    h.run_steps(3);
    assert!(h.state().app.module.is_none(), "the app should start on the wall");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::P);
    h.run_steps(3);
    assert!(h.state().app.palette.is_some(), "Ctrl+P did not open Quick Open");
    h.event(egui::Event::Text("keeper".into()));
    h.run_steps(3);
    h.key_press(egui::Key::Enter);
    h.run_steps(6);
    assert_eq!(h.state().app.module.map(|m| m.id), Some("board"), "choosing the recent file did not open its module");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_home_wall_is_usable_when_full_sparse_and_empty() {
    use egui_kittest::{Harness, kittest::Queryable};
    let build = |wall: Vec<String>, w: f32, h: f32| {
        let mut r = rig();
        r.app.prefs.wall = wall;
        r.app.prefs.recent_by.clear();
        Harness::builder()
            .with_size(egui::vec2(w, h))
            .with_context_setup(|ctx| theme::apply(ctx))
            .allow_missing_glyphs()
            .with_accessibility_check(false)
            .build_ui_state(
                move |ui, r: &mut Rig| {
                    let mut frame = eframe::Frame::_new_kittest();
                    eframe::App::ui(&mut r.app, ui, &mut frame);
                },
                r,
            )
    };
    let all: Vec<String> = suite::MODULES.iter().filter(|m| suite::built(m.id)).map(|m| m.id.to_string()).collect();
    let mut h = build(all.clone(), 1440.0, 820.0);
    h.run_steps(4);
    assert!(h.query_all_by_label("Pinned Paint").next().is_some(), "full wall: no pinned row");
    assert!(
        h.query_all_by_label_contains("Rig ").next().is_some() && h.query_all_by_label_contains("Model ").next().is_some(),
        "full wall: the drawer is missing modules"
    );
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Num2);
    h.run_steps(4);
    assert_eq!(h.state().app.module.map(|m| m.id), Some("paint"), "Ctrl+2 did not open the second pin");
    h.state_mut().app.switch_to(None);
    h.run_steps(4);
    h.state_mut().app.home.find = "dialogue".into();
    h.run_steps(4);
    assert!(h.query_all_by_label_contains("Story").next().is_some(), "search 'dialogue' found no dialogue module");
    assert!(h.query_all_by_label_contains("Rig ").next().is_none(), "search 'dialogue' did not dim/hide unrelated modules");
    h.state_mut().app.home.find = "zzzznothing".into();
    h.run_steps(4);
    assert!(h.query_all_by_label_contains("No module or recent file matches").next().is_some(), "no empty-search message");
    h.state_mut().app.home.find.clear();
    h.run_steps(4);
    let spots: Vec<(String, egui::Pos2)> = suite::MODULES
        .iter()
        .filter(|m| suite::built(m.id))
        .filter_map(|m| {
            let label = format!("{} {}", m.title, m.tagline);
            let centre = h.query_all_by_label(&label).next().map(|n| n.rect().center());
            centre.map(|c| (label, c))
        })
        .collect();
    let focused = |h: &Harness<Rig>| spots.iter().find(|s| h.query_all_by_label(&s.0).next().is_some_and(|n| n.is_focused())).cloned();
    h.query_all_by_role(egui::accesskit::Role::TextInput).next().expect("no search box").focus();
    h.run_steps(3);
    h.key_press(egui::Key::ArrowDown);
    h.run_steps(1);
    h.run_steps(3);
    let mut seen = std::collections::HashSet::new();
    seen.insert(focused(&h).expect("the brick did not take focus").0);
    for key in [egui::Key::ArrowDown, egui::Key::ArrowRight, egui::Key::ArrowUp, egui::Key::ArrowLeft] {
        let from = focused(&h).expect("focus left the wall");
        h.key_press(key);
        h.run_steps(3);
        let to = focused(&h).unwrap_or_else(|| panic!("{key:?} from {} left the wall", from.0));
        let delta = to.1 - from.1;
        let right_way = match key {
            egui::Key::ArrowDown => delta.y > 1.0,
            egui::Key::ArrowUp => delta.y < -1.0,
            egui::Key::ArrowRight => delta.x > 1.0,
            _ => delta.x < -1.0,
        };
        assert!(right_way, "{key:?}: {} -> {} moved {delta:?}", from.0, to.0);
        seen.insert(to.0);
    }
    assert!(seen.len() >= 3);
    h.query_all_by_label("Arrange modules").next().expect("no Arrange button").click();
    h.run_steps(4);
    let at = |h: &Harness<Rig>, id: &str| {
        let m = suite::MODULES.iter().find(|m| m.id == id).unwrap();
        h.get_by_label(&format!("{} {}", m.title, m.tagline)).rect().center()
    };
    let wall_now = h.state().app.prefs.wall.clone();
    let shelf = |id: &str| suite::module(id).unwrap().group;
    let (first, second) = wall_now
        .iter()
        .enumerate()
        .find_map(|(i, a)| wall_now[i + 1..].iter().find(|b| shelf(b) == shelf(a)).map(|b| (a.clone(), b.clone())))
        .expect("no two modules share a shelf");
    let (from, onto) = (at(&h, &second), at(&h, &first));
    h.drag_at(from);
    h.run_steps(2);
    h.hover_at(onto);
    h.run_steps(3);
    h.drop_at(onto);
    h.run_steps(4);
    let after = h.state().app.prefs.wall.clone();
    let place = |id: &String| after.iter().position(|x| x == id).unwrap();
    assert!(place(&second) < place(&first), "dragging did not reorder: {after:?}");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.run_steps(3);
    assert_eq!(h.state().app.prefs.wall, wall_now, "Ctrl+Z did not put the wall order back");
    h.key_press_modifiers(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z);
    h.run_steps(3);
    assert_eq!(h.state().app.prefs.wall, after, "Ctrl+Shift+Z did not redo the reorder");
    let mut h = build(all.clone(), 480.0, 600.0);
    h.run_steps(4);
    assert!(h.query_all_by_label_contains("What are you making").next().is_some(), "narrow window broke the Home");
    let mut h = build(vec!["paint".into()], 1440.0, 820.0);
    h.run_steps(4);
    assert!(h.query_all_by_label_contains("Paint ").next().is_some(), "one-brick wall: the brick is missing");
    assert!(h.query_all_by_label("Pinned Paint").next().is_none(), "one-brick wall should not show a pinned row");
    let brick = h.query_all_by_label_contains("Paint ").next().unwrap().rect();
    let hole = h.query_all_by_label("Add module").next().expect("one-brick wall: no Add module brick").rect();
    assert!((hole.width() - brick.width()).abs() < 1.0, "Add module should be one wall column wide: {hole:?} vs {brick:?}");
    assert!((hole.left() - brick.left()).abs() < 1.0, "Add module should line up with the wall's first column: {hole:?} vs {brick:?}");
    h.query_all_by_label("Add module").next().unwrap().click();
    h.run_steps(4);
    assert!(h.state().app.home.adding, "Add module did not open the picker");
    let mut h = build(vec![], 1440.0, 820.0);
    h.run_steps(4);
    assert!(h.query_all_by_label_contains("Nothing on the wall yet").next().is_some(), "empty wall: no empty state");
    h.query_all_by_label("Add modules").next().expect("empty wall: no Add modules button").click();
    h.run_steps(4);
    assert!(h.state().app.home.adding, "Add modules did not open the picker");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_no_text_overlaps_on_home_and_every_module() {
    let mut r = rig();
    let mut report: Vec<String> = Vec::new();
    let mut tiny: Vec<String> = Vec::new();
    const SCALED_PREVIEWS: [&str; 5] = ["dialogue", "mind", "present", "scenes", "uidesign"];
    let mut frame = eframe::Frame::_new_kittest();
    let draw = |r: &mut Rig, frame: &mut eframe::Frame, w: f32, h: f32, tiny: &mut Vec<String>| -> Vec<String> {
        let mut out = None;
        for f in 0..8 {
            let _ = tabs::take_notes();
            r.app.toasts.clear();
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h))),
                time: Some(f as f64 * 0.033),
                ..Default::default()
            };
            out = Some(crate::theme::run_headless(&r.ctx, input, |ui| eframe::App::ui(&mut r.app, ui, frame)));
        }
        let out = out.unwrap();
        tiny.extend(theme::small_text(&out, 9.95));
        tiny.extend(theme::long_text(&out, 110).into_iter().map(|line| format!("too long: {line:?}")));
        theme::text_overlaps(&out)
    };
    let only = std::env::var("KILN_OVERLAP_TABS").ok();
    let all: Vec<String> = suite::MODULES.iter().filter(|m| suite::built(m.id)).map(|m| m.id.to_string()).collect();
    for (name, wall) in [("home-full", all.clone()), ("home-few", vec!["paint".to_string(), "board".to_string()]), ("home-empty", vec![])] {
        r.app.prefs.wall = wall;
        r.app.switch_to(None);
        for (w, h) in [(1600.0, 900.0), (1280.0, 720.0), (900.0, 600.0), (520.0, 600.0)] {
            let mut here = vec![];
            for l in draw(&mut r, &mut frame, w, h, &mut here) {
                report.push(format!("{name} {w}x{h}: {l}"));
            }
            for l in here {
                tiny.push(format!("{name}: {l}"));
            }
        }
    }
    for i in 0..r.app.tabs.len() {
        let id = r.app.tabs[i].id();
        if only.as_ref().is_some_and(|o| !o.split(',').any(|x| x == id)) {
            continue;
        }
        if suite::MODULES.iter().find(|m| m.tabs.contains(&id)).is_some_and(|m| suite::hidden(m.id)) {
            continue;
        }
        if r.app.tabs[i].placeholder() {
            let g = r.app.gpu.clone();
            r.app.tabs[i] = make_tab(i, &g, &r.rs);
        }
        if let Some(m) = suite::MODULES.iter().find(|m| m.tabs.contains(&id)) {
            r.app.switch_to(Some(m));
        }
        r.app.sheet = None;
        r.app.cur = i;
        {
            let g = r.app.gpu.clone();
            let mut cx = TabCtx { gpu: &g, rs: &r.rs, shared: &mut r.app.shared, dt: 0.016 };
            let t = &mut r.app.tabs[i];
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| t.example(&mut cx)));
        }
        for (w, h) in [(1600.0, 900.0), (1366.0, 768.0), (1280.0, 720.0), (1100.0, 700.0), (960.0, 600.0), (900.0, 600.0)] {
            let mut here = vec![];
            for l in draw(&mut r, &mut frame, w, h, &mut here) {
                report.push(format!("{id} {w}x{h}: {l}"));
            }
            if !SCALED_PREVIEWS.contains(&id) {
                for l in here {
                    tiny.push(format!("{id}: {l}"));
                }
            }
        }
    }
    report.sort();
    report.dedup();
    tiny.sort();
    tiny.dedup();
    println!("TEXT OVERLAPS ({}):\n{}", report.len(), report.join("\n"));
    println!("TINY OR LONG TEXT ({}):\n{}", tiny.len(), tiny.join("\n"));
    assert!(report.is_empty() && tiny.is_empty(), "{} text overlaps, {} texts under 10 pt or over 110 letters", report.len(), tiny.len());
}

fn shoot_png(r: &mut Rig, frame: &mut eframe::Frame, w: u32, h: u32, dir: &str, id: &str) {
    shoot_png_of(r, w, h, dir, id, |app, ui| eframe::App::ui(app, ui, frame));
}

/// Like `shoot_png`, drawing what `draw` draws instead of the whole app (a window on its own, for example).
fn shoot_png_of(r: &mut Rig, w: u32, h: u32, dir: &str, id: &str, mut draw: impl FnMut(&mut Shell, &mut egui::Ui)) {
    let mut out = None;
    for f in 0..8 {
        let _ = tabs::take_notes();
        r.app.toasts.clear();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w as f32, h as f32))),
            time: Some(f as f64 * 0.033),
            ..Default::default()
        };
        let mut result = r.ctx.run_ui(input, |ui| draw(&mut r.app, ui));
        {
            let mut rend = r.rs.renderer.write();
            for (tid, deltas) in &result.textures_delta.set {
                for d in deltas.iter() {
                    rend.update_texture(&r.rs.device, &r.rs.queue, *tid, d);
                }
            }
        }
        result.textures_delta.clear();
        out = Some(result);
    }
    let output = out.unwrap();
    let primitives = r.ctx.tessellate(output.shapes, 1.0);
    let desc = egui_wgpu::ScreenDescriptor { size_in_pixels: [w, h], pixels_per_point: 1.0 };
    let tex = r.rs.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Bgra8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = tex.create_view(&Default::default());
    let mut enc = r.rs.device.create_command_encoder(&Default::default());
    {
        let mut rend = r.rs.renderer.write();
        rend.update_buffers(&r.rs.device, &r.rs.queue, &mut enc, &primitives, &desc);
        let pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        rend.render(&mut pass.forget_lifetime(), &primitives, &desc);
    }
    let stride = (w * 4 + 255) & !255;
    let buf = r.rs.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (stride * h) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    enc.copy_texture_to_buffer(
        tex.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buf,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: None },
        },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
    r.rs.queue.submit([enc.finish()]);
    let slice = buf.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    let _ = r.rs.device.poll(wgpu::PollType::wait_indefinitely());
    let data = slice.get_mapped_range().unwrap();
    let mut px: Vec<u8> = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        let row = &data[(y * stride) as usize..(y * stride + w * 4) as usize];
        for c in row.chunks(4) {
            px.extend_from_slice(&[c[2], c[1], c[0], 255]);
        }
    }
    image::save_buffer(std::path::Path::new(&dir).join(format!("{id}.png")), &px, w, h, image::ExtendedColorType::Rgba8).unwrap();
}

#[test]
#[ignore = "screenshots: run by hand and look at the pictures"]
fn screenshot_every_module() {
    let Ok(dir) = std::env::var("KILN_SHOTS") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let mut r = rig();
    let mut frame = eframe::Frame::_new_kittest();
    let only = std::env::var("KILN_SHOT_TABS").ok();
    let (w, h) = std::env::var("KILN_SHOT_SIZE")
        .ok()
        .and_then(|v| v.split_once('x').and_then(|(a, b)| Some((a.parse::<u32>().ok()?, b.parse::<u32>().ok()?))))
        .unwrap_or((1280u32, 760u32));
    if only.as_ref().is_some_and(|o| o.split(',').any(|x| x == "wall")) {
        r.app.prefs.wall = suite::MODULES.iter().filter(|m| suite::built(m.id)).map(|m| m.id.to_string()).collect();
        r.app.switch_to(None);
        shoot_png(&mut r, &mut frame, w, h, &dir, "wall");
    }
    // Home inside a project: the wall with the overview column beside it.
    if only.as_ref().is_some_and(|o| o.split(',').any(|x| x == "wall_project")) {
        let root = std::env::temp_dir().join(format!("kiln-shot-project-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        r.app.prefs.wall = suite::MODULES.iter().filter(|m| suite::built(m.id)).map(|m| m.id.to_string()).collect();
        r.app.ws.save_root = Some(root.clone());
        let folder = r.app.ws.create("Shot project", &root, false).unwrap();
        let ctx = r.ctx.clone();
        r.app.request(Act::Project(Some(folder)), &ctx);
        r.app.switch_to(None);
        shoot_png(&mut r, &mut frame, w, h, &dir, "wall_project");
        r.app.request(Act::Project(None), &ctx);
        let _ = std::fs::remove_dir_all(&root);
    }
    if only.as_ref().is_some_and(|o| o.split(',').any(|x| x == "guide")) {
        r.app.switch_to(None);
        for (name, plan) in [("guide", None), ("guide_plan", Some(0))] {
            r.app.home.guide.show_at(plan);
            shoot_png(&mut r, &mut frame, w, h, &dir, name);
        }
        r.app.home.guide.open = false;
    }
    // Preferences with its preview pane (QA-0054), over the wall.
    if only.as_ref().is_some_and(|o| o.split(',').any(|x| x == "prefs")) {
        r.app.switch_to(None);
        r.app.show_prefs = true;
        shoot_png(&mut r, &mut frame, w, h, &dir, "prefs");
        r.app.show_prefs = false;
    }
    // Paint's New canvas window on its own.
    // Paint's built-in workspace templates, each on a canvas with the example picture (needs the dev feature).
    if only.as_ref().is_some_and(|o| o.split(',').any(|x| x == "paint_templates")) {
        let paint = suite::module("paint").unwrap();
        r.app.switch_to(Some(paint));
        let i = r.idx("paint");
        {
            let g = r.app.gpu.clone();
            let mut cx = TabCtx { gpu: &g, rs: &r.rs, shared: &mut r.app.shared, dt: 0.016 };
            r.app.tabs[i].test_scenario(&mut cx);
        }
        for name in ["Painting", "Pixel art", "Focus", "Inking", "Review", "Canvas only"] {
            // SAFETY: the test is single threaded while it sets the variable.
            unsafe { std::env::set_var("KILN_PAINT_TEMPLATE", name) };
            shoot_png(&mut r, &mut frame, w, h, &dir, &format!("paint_template_{}", name.to_lowercase().replace(' ', "_")));
        }
        unsafe { std::env::remove_var("KILN_PAINT_TEMPLATE") };
    }
    if only.as_ref().is_some_and(|o| o.split(',').any(|x| x == "paint_new")) {
        use crate::modules::paint::tabs::paint::new_texture;
        let mut form = new_texture::Form::new("texture_1".into(), Default::default());
        for (name, size) in [
            ("paint_new", None),
            ("paint_new_a4", Some(new_texture::PRINT[1].size(300))),
            ("paint_new_landscape", Some(new_texture::PRINT[5].size(300).turned())),
        ] {
            if let Some(size) = size {
                form.size = size;
            }
            shoot_png_of(&mut r, w, h, &dir, name, |_, ui| {
                ui.painter().rect_filled(ui.max_rect(), 0.0, theme::BACKGROUND);
                let _ = form.window(ui.ctx(), [232, 222, 196], [37, 31, 25], new_texture::MAX_SIDE as u32);
            });
        }
    }
    // The colour wheel with each shape inside the ring (QA-0128).
    if only.as_ref().is_some_and(|o| o.split(',').any(|x| x == "colour_wheel")) {
        use crate::theme::colour_wheel::{self, Shape};
        for (name, shape) in [("colour_wheel_square", Shape::Square), ("colour_wheel_triangle", Shape::Triangle)] {
            shoot_png_of(&mut r, w, h, &dir, name, |_, ui| {
                ui.painter().rect_filled(ui.max_rect(), 0.0, theme::DOCK);
                let mut hsv = [0.6, 0.7, 0.8];
                let _ = colour_wheel::wheel(ui, &mut hsv, shape, 220.0);
            });
        }
    }
    // Paint's gradient presets and preview strip on their own, one shot per preset.
    if only.as_ref().is_some_and(|o| o.split(',').any(|x| x == "paint_gradient")) {
        use crate::modules::paint::tabs::paint::gradient::{self, Fade};
        for (name, mut mode) in
            [("paint_gradient", Fade::Colours), ("paint_gradient_to_clear", Fade::ToClear), ("paint_gradient_from_clear", Fade::FromClear)]
        {
            shoot_png_of(&mut r, w, h, &dir, name, |_, ui| {
                ui.painter().rect_filled(ui.max_rect(), 0.0, theme::DOCK);
                ui.allocate_ui(egui::vec2(224.0, 90.0), |ui| gradient::panel(ui, &mut mode, [255, 122, 46, 255], [40, 90, 200, 255]));
            });
        }
    }
    // The colour wheel alone, both shapes.
    if only.as_ref().is_some_and(|o| o.split(',').any(|x| x == "colour_wheel")) {
        use crate::theme::colour_wheel::{self, Shape};
        let mut hsv = colour_wheel::hsv_from_rgb([255, 122, 46]);
        shoot_png_of(&mut r, w, h, &dir, "colour_wheel", |_, ui| {
            ui.painter().rect_filled(ui.max_rect(), 0.0, theme::DOCK);
            ui.horizontal(|ui| {
                for shape in [Shape::Square, Shape::Triangle] {
                    colour_wheel::wheel(ui, &mut hsv, shape, 240.0);
                }
            });
        });
    }
    for i in 0..r.app.tabs.len() {
        let id = r.app.tabs[i].id().to_string();
        if only.as_ref().is_some_and(|o| !o.split(',').any(|x| x == id)) {
            continue;
        }
        if r.app.tabs[i].placeholder() {
            let g = r.app.gpu.clone();
            r.app.tabs[i] = make_tab(i, &g, &r.rs);
        }
        if let Some(m) = suite::MODULES.iter().find(|m| m.tabs.contains(&id.as_str())) {
            r.app.switch_to(Some(m));
        }
        r.app.cur = i;
        {
            let g = r.app.gpu.clone();
            let mut cx = TabCtx { gpu: &g, rs: &r.rs, shared: &mut r.app.shared, dt: 0.016 };
            let t = &mut r.app.tabs[i];
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| t.example(&mut cx)));
        }
        shoot_png(&mut r, &mut frame, w, h, &dir, &id);
    }
}

#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn projects_keep_their_own_files_and_tabs() {
    let root = std::env::temp_dir().join(format!("kiln-switch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let mut r = rig();
    r.app.data_dir = Some(root.join("data"));
    r.app.ws = Default::default();
    r.app.ws.save_root = Some(root.join("files"));
    let ctx = r.ctx.clone();
    let notes = suite::module("notes").unwrap();
    let paint = suite::module("paint").unwrap();
    let one = r.app.ws.create("One", &root.join("files"), true).unwrap();
    let two = r.app.ws.create("Two", &root.join("files"), false).unwrap();
    r.app.request(Act::Project(Some(one.clone())), &ctx);
    assert_eq!(r.app.ws.current.as_ref(), Some(&one));
    r.app.switch_to(Some(notes));
    assert_eq!(r.app.dialog_dir(), Some(one.clone()), "new files are offered the project folder");
    let design = r.app.tabs[r.app.cur].id();
    assert_eq!(design, "notes");
    let i = r.app.cur;
    let md = root.join("plan.md");
    std::fs::write(&md, "# Plan\n- ferry\n- storm\n").unwrap();
    {
        let g = r.app.gpu.clone();
        let mut cx = TabCtx { gpu: &g, rs: &r.rs, shared: &mut r.app.shared, dt: 0.016 };
        assert!(r.app.tabs[i].open(&md, crate::modules::OpenAs::Other, &mut cx));
    }
    assert!(r.app.save_to(one.join("plan.knotes")));
    let saved = r.save("notes");
    assert!(!saved.is_empty());
    assert!(
        !String::from_utf8_lossy(&saved.iter().find(|e| e.0 == "notes.json").unwrap().1).contains("null"),
        "importing before the first draw must not place things nowhere"
    );
    r.app.request(Act::Project(Some(two.clone())), &ctx);
    assert_eq!(r.app.ws.current.as_ref(), Some(&two));
    assert!(r.app.open.is_empty(), "the other project starts with nothing open");
    r.app.switch_to(Some(notes));
    assert!(r.app.project_path.is_none() && r.save("notes").is_empty(), "project two must not see project one's notes");
    r.app.switch_to(Some(paint));
    assert_eq!(r.app.dialog_dir(), Some(two.clone()));
    r.app.request(Act::Project(Some(one.clone())), &ctx);

    assert_eq!(r.app.open.iter().map(|m| m.id).collect::<Vec<_>>(), vec!["notes"], "project one comes back as it was left");
    r.app.switch_to(Some(notes));
    assert_eq!(r.app.project_path.as_deref(), Some(one.join("plan.knotes").as_path()));
    assert_eq!(r.save("notes"), saved);
    r.app.request(Act::Project(None), &ctx);
    r.app.switch_to(Some(notes));
    assert!(r.app.project_path.is_none(), "outside a project the project's file is not reopened");
    assert_eq!(r.app.dialog_dir(), Some(root.join("files").join("Notes")));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn nothing_follows_you_into_another_project() {
    let root = std::env::temp_dir().join(format!("kiln-leak-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let mut r = rig();
    r.app.data_dir = Some(root.join("data"));
    r.app.ws = Default::default();
    r.app.ws.save_root = Some(root.join("files"));
    let ctx = r.ctx.clone();
    let one = r.app.ws.create("One", &root.join("files"), false).unwrap();
    let two = r.app.ws.create("Two", &root.join("files"), false).unwrap();
    let modules: Vec<&'static suite::Module> = suite::MODULES
        .iter()
        .filter(|m| {
            suite::built(m.id) && !m.tabs.is_empty() && !["forge", "engine", "projects", "team", "jams", "customize"].contains(&m.id)
        })
        .collect();
    let look = |r: &mut Rig, m: &'static suite::Module| -> std::collections::BTreeMap<String, usize> {
        r.app.switch_to(Some(m));
        let (entries, textures) = r.app.collect_entries();
        let mut found: std::collections::BTreeMap<String, usize> = entries
            .into_iter()
            .map(|(name, bytes)| {
                let size = if name.ends_with(".kbrush") { 0 } else { bytes.len() };
                (name, size)
            })
            .collect();
        found.insert("(pictures)".into(), textures.len());
        found
    };
    r.app.request(Act::Project(Some(two.clone())), &ctx);
    let mut fresh = std::collections::BTreeMap::new();
    for m in &modules {
        fresh.insert(m.id, look(&mut r, m));
        r.app.perform(Act::CloseTab(m.id), &ctx);
    }
    r.app.request(Act::Project(Some(one.clone())), &ctx);
    for m in &modules {
        r.app.switch_to(Some(m));
        let i = r.app.cur;
        let g = r.app.gpu.clone();
        let mut cx = TabCtx { gpu: &g, rs: &r.rs, shared: &mut r.app.shared, dt: 0.016 };
        let tab = &mut r.app.tabs[i];
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tab.example(&mut cx)));
        r.app.shared.sync_events();
        r.app.touched = false;
    }
    r.app.baseline = None;
    r.app.docs.clear();
    r.app.switch_project(Some(two.clone()), &ctx);
    let mut leaks = vec![];
    for m in &modules {
        let now = look(&mut r, m);
        let was = &fresh[m.id];
        let differs: Vec<String> = now
            .keys()
            .chain(was.keys())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .filter(|k| now.get(*k) != was.get(*k))
            .map(|k| format!("{k} {:?}->{:?}", was.get(k), now.get(k)))
            .collect();
        if !differs.is_empty() {
            leaks.push(format!("{}: {}", m.id, differs.iter().take(6).cloned().collect::<Vec<_>>().join(", ")));
        }
        r.app.perform(Act::CloseTab(m.id), &ctx);
    }
    let _ = std::fs::remove_dir_all(root);
    assert!(leaks.is_empty(), "project One showed up in project Two:\n{}", leaks.join("\n"));
}

#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn reopening_and_recovering_stay_inside_the_project() {
    let root = std::env::temp_dir().join(format!("kiln-resume-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let mut r = rig();
    r.app.data_dir = Some(root.join("data"));
    r.app.ws = Default::default();
    r.app.ws.save_root = Some(root.join("files"));
    r.app.prefs.last_by.clear();
    r.app.prefs.recent_by.clear();
    let ctx = r.ctx.clone();
    let paint = suite::module("paint").unwrap();
    let outer = r.app.ws.create("Outer", &root.join("files"), false).unwrap();
    let one = r.app.ws.create("One", &root.join("files"), false).unwrap();
    let two = r.app.ws.create("Two", &root.join("files"), false).unwrap();
    let inner = r.app.ws.create("Inner", &outer, false).unwrap();
    let draw = |r: &mut Rig, name: &str, shade: u8| {
        r.app.shared.add_texture(name, 4, 4, vec![shade; 64]);
        r.app.shared.sync_events();
    };
    let names = |r: &Rig| -> Vec<String> { r.app.shared.textures.iter().map(|t| t.name.clone()).collect() };
    for (folder, name, shade) in [(&one, "from_one", 40u8), (&two, "from_two", 90), (&inner, "from_inner", 140)] {
        r.app.request(Act::Project(Some(folder.clone())), &ctx);
        r.app.switch_to(Some(paint));
        draw(&mut r, name, shade);
        assert!(r.app.save_to(folder.join(format!("{name}.kpaint"))));
        r.app.perform(Act::CloseTab("paint"), &ctx);
    }
    for (folder, name) in [(&one, "from_one"), (&two, "from_two"), (&one, "from_one"), (&inner, "from_inner")] {
        r.app.request(Act::Project(Some(folder.clone())), &ctx);
        r.app.switch_to(Some(paint));
        assert_eq!(r.app.project_path, Some(folder.join(format!("{name}.kpaint"))), "paint reopens this project's own file");
        assert_eq!(names(&r), vec![name.to_string()]);
        r.app.perform(Act::CloseTab("paint"), &ctx);
    }
    r.app.request(Act::Project(Some(outer.clone())), &ctx);
    r.app.switch_to(Some(paint));
    assert_eq!(r.app.project_path, None, "a project inside this one keeps its files to itself");
    assert!(names(&r).is_empty());
    r.app.perform(Act::CloseTab("paint"), &ctx);
    r.app.request(Act::Project(Some(two.clone())), &ctx);
    r.app.switch_to(Some(paint));
    assert_eq!(names(&r), vec!["from_two".to_string()]);
    r.app.perform(Act::New, &ctx);
    assert!(names(&r).is_empty(), "New (or Don't save on its ask) puts the old file's canvases away");
    r.app.perform(Act::CloseTab("paint"), &ctx);
    r.app.switch_to(Some(paint));
    assert_eq!(r.app.project_path, None, "New is not undone by closing the module");
    r.app.perform(Act::CloseTab("paint"), &ctx);

    r.app.request(Act::Project(Some(one.clone())), &ctx);
    r.app.switch_to(Some(paint));
    r.app.new_instance(paint);
    r.app.switch_to(Some(paint));
    r.app.request(Act::Project(Some(two.clone())), &ctx);
    r.app.request(Act::Project(Some(one.clone())), &ctx);
    r.app.switch_to(Some(paint));
    r.app.new_instance(paint);
    let copy = r.app.module.unwrap().id;
    assert!(suite::is_instance(copy));
    r.app.perform(Act::CloseTab(copy), &ctx);
    r.app.new_instance(paint);
    r.app.perform(Act::CloseTab(copy), &ctx);
    r.app.switch_to(Some(paint));
    draw(&mut r, "unsaved_in_one", 200);
    r.app.new_instance(paint);
    let kept = r.app.module.unwrap().id;
    let (mut entries, textures) = r.app.autosave_entries();
    entries.extend(encode_shared(textures));
    assert!(entries.iter().any(|e| e.0.starts_with(&format!("copy/{kept}/paint/"))), "a second copy is autosaved under its own name");
    let crash = root.join("crash.kiln");
    crate::project::save_doc(&crash, &entries).unwrap();
    r.app.request(Act::Project(Some(two.clone())), &ctx);
    assert!(r.app.recover_all(&crash, &ctx));
    assert_eq!(r.app.ws.current.as_ref(), Some(&one), "recovered work goes back to the project it came from");
    assert!(r.app.open.iter().any(|m| suite::is_instance(m.id)), "the second copy comes back");
    r.app.switch_to(Some(paint));
    assert!(names(&r).contains(&"unsaved_in_one".to_string()));
    assert!(!names(&r).contains(&"from_two".to_string()));
    let _ = std::fs::remove_dir_all(root);
}

/// How a tap on a brush tile reaches Kiln (QA-0254).
#[derive(Clone, Copy, Debug)]
struct Tap {
    /// The tap comes from Kiln's tablet reader (`tablet::pen_events`); else it is a mouse.
    pen: bool,
    /// The pen says it is there while it hovers (a touch with no force, as a Windows pen sends), so the hover
    /// filter (`ui::pointer::steady_hover`) works on it.
    seen_hovering: bool,
    /// The hand shivers a pixel or so while it rests and while the tip is down.
    shiver: bool,
    /// The system's mouse copy of the pen comes too, as on Linux and Windows.
    copy: bool,
    /// A mouse that moves once onto the tile and then rests, sending no more moves.
    still: bool,
    /// Canvases are open (Paint's test scenario), as when painting.
    canvas: bool,
}

/// The brush Paint's Brush tool draws with, as Paint saves it.
fn paint_brush(r: &mut Rig) -> String {
    let saved = r.save("paint");
    let state = saved.iter().find(|(k, _)| k == "state.json").map(|(_, b)| b.clone()).unwrap_or_default();
    let v: serde_json::Value = serde_json::from_slice(&state).unwrap_or_default();
    v["kit"]["brush"]["uuid"].as_str().unwrap_or_default().to_string()
}

/// Taps a tile of Paint's Brushes dock through the whole Shell, its raw input hook included (the pen's hover
/// filter and touch handling). Returns the brush Paint draws with afterwards, the tile's brush, and whether egui
/// reported a click.
fn tap_a_brush_tile(how: Tap) -> (String, String, bool) {
    use crate::platform::tablet::{PenFrame, PenState, pen_events};
    use egui_kittest::{Harness, kittest::Queryable};
    let mut r = rig();
    r.app.switch_to(suite::module("paint"));
    if how.canvas {
        let i = r.idx("paint");
        let g = r.app.gpu.clone();
        let mut cx = TabCtx { gpu: &g, rs: &r.rs, shared: &mut r.app.shared, dt: 0.016 };
        r.app.tabs[i].test_scenario(&mut cx);
    }
    let before = paint_brush(&mut r);
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 900.0))
        // One pass per 60 Hz frame: at kittest's default step a tap held for four passes lasts a second, past
        // egui's longest click, and becomes a drag.
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(|ctx| theme::apply(ctx))
        .allow_missing_glyphs()
        .with_accessibility_check(false)
        .build_ui_state(
            move |ui, r: &mut Rig| {
                let mut frame = eframe::Frame::_new_kittest();
                eframe::App::ui(&mut r.app, ui, &mut frame);
            },
            r,
        );
    h.run_steps(10);
    // The first tile whose name names one control only (the pinned brushes' buttons carry their names too).
    let (uuid, at) = crate::gfx::brush::kiln::builtins()
        .iter()
        .filter(|b| b.uuid != before)
        .find_map(|b| {
            let mut found = h.query_all_by_label(&b.name);
            let one = found.next()?;
            found.next().is_none().then(|| (b.uuid.clone(), one.rect().center()))
        })
        .expect("no brush tile in the Brushes dock");
    let clicked = std::cell::Cell::new(false);
    // One pass: the events go through the Shell's raw input hook first, as eframe does.
    let pass = |h: &mut Harness<Rig>, events: Vec<egui::Event>| {
        let ctx = h.ctx.clone();
        let time = ctx.input(|i| i.time) + 1.0 / 60.0;
        let mut raw = egui::RawInput { events, time: Some(time), ..Default::default() };
        eframe::App::raw_input_hook(&mut h.state_mut().app, &ctx, &mut raw);
        for e in raw.events {
            h.event(e);
        }
        h.run_steps(1);
        clicked.set(clicked.get() || ctx.input(|i| i.pointer.any_click()));
    };
    let mut pen = PenState::default();
    let frame = |pos: egui::Pos2, tip: Option<bool>| PenFrame {
        pos: Some((pos.x, pos.y)),
        // Pressure comes with the touch and stays while the tip is down; a hovering pen has none.
        pressure: tip.map(|down| if down { 0.4 } else { 0.0 }),
        tip,
        buttons: vec![],
        gone: false,
        tool: 0,
        viewport: egui::ViewportId::ROOT,
    };
    let button =
        |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    let spot = |n: usize| if how.shiver { at + egui::vec2([0.0, 1.0, -1.0, 0.5][n % 4], [0.0, -1.0, 0.5, 1.0][n % 4]) } else { at };
    // One pass of the hand at `n`: `tip` touches (true), lifts (false) or neither.
    let mut hand = |h: &mut Harness<Rig>, n: usize, tip: Option<bool>| {
        let pos = spot(n);
        let mut e = vec![];
        if how.pen {
            e = pen_events(&mut pen, &frame(pos, tip), 1.0, egui::Modifiers::NONE);
            if how.seen_hovering && tip.is_none() {
                e.push(egui::Event::Touch {
                    device_id: egui::TouchDeviceId(1),
                    id: egui::TouchId(0),
                    phase: egui::TouchPhase::Move,
                    pos,
                    force: Some(0.0),
                });
            }
        }
        if !how.pen || how.copy {
            if !how.still || n == 0 {
                e.push(egui::Event::PointerMoved(pos));
            }
            if let Some(down) = tip {
                e.push(button(pos, down));
            }
        }
        pass(h, e);
    };
    for n in 0..60 {
        hand(&mut h, n, None);
    }
    hand(&mut h, 1, Some(true));
    for n in 2..5 {
        hand(&mut h, n, None);
    }
    hand(&mut h, 5, Some(false));
    for n in 6..10 {
        hand(&mut h, n, None);
    }
    (paint_brush(h.state_mut()), uuid, clicked.get())
}

/// QA-0254: a tap on a tile of the Brushes dock picks its brush with a mouse and with a pen, through the whole app.
#[test]
fn a_tap_on_a_brush_tile_in_the_brushes_dock_picks_it() {
    let mut failed = vec![];
    let still = Tap { pen: false, seen_hovering: false, shiver: false, copy: false, still: true, canvas: false };
    let (now, want, clicked) = tap_a_brush_tile(still);
    println!("{still:?}: egui click {clicked}, brush {now} (tile {want})");
    if now != want {
        failed.push(still);
    }
    for canvas in [Tap { canvas: true, ..still }, Tap { canvas: true, still: false, ..still }] {
        let (now, want, clicked) = tap_a_brush_tile(canvas);
        println!("{canvas:?}: egui click {clicked}, brush {now} (tile {want})");
        if now != want {
            failed.push(canvas);
        }
    }
    for pen in [false, true] {
        for seen_hovering in [false, true] {
            for shiver in [false, true] {
                for copy in [false, true] {
                    if !pen && (seen_hovering || copy) {
                        continue;
                    }
                    let how = Tap { pen, seen_hovering, shiver, copy, still: false, canvas: false };
                    let (now, want, clicked) = tap_a_brush_tile(how);
                    println!("{how:?}: egui click {clicked}, brush {now} (tile {want})");
                    if now != want {
                        failed.push(how);
                    }
                }
            }
        }
    }
    assert!(failed.is_empty(), "these taps on a tile did not pick its brush: {failed:?}");
}
