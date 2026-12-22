use crate::{
    modules::{Level, Tab, TabCtx, notify},
    texgen::animenc,
    theme,
};
use eframe::egui::{self, Color32, Rect, Vec2, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

const SHAPES: [&str; 5] = ["Point", "Circle", "Ring", "Box", "Line"];
const LOOKS: [&str; 6] = ["Dot", "Glow", "Spark", "Smoke", "Star", "Picture"];
const TEX: usize = 64;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Emitter {
    name: String,
    on: bool,
    shape: u8,
    area: [f32; 2],
    rate: f32,
    burst: u32,
    life: [f32; 2],
    speed: [f32; 2],
    angle: f32,
    spread: f32,
    gravity: [f32; 2],
    drag: f32,
    size: [f32; 2],
    colors: [[u8; 4]; 3],
    spin: [f32; 2],
    look: u8,
    additive: bool,
    offset: [f32; 2],
}
impl Default for Emitter {
    fn default() -> Self {
        Emitter {
            name: "Emitter".into(),
            on: true,
            shape: 1,
            area: [12.0, 12.0],
            rate: 40.0,
            burst: 0,
            life: [0.6, 1.2],
            speed: [40.0, 90.0],
            angle: 90.0,
            spread: 30.0,
            gravity: [0.0, 0.0],
            drag: 0.0,
            size: [14.0, 2.0],
            colors: [[255, 220, 140, 255], [255, 120, 40, 200], [120, 30, 10, 0]],
            spin: [0.0, 0.0],
            look: 1,
            additive: true,
            offset: [0.0, 0.0],
        }
    }
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Effect {
    name: String,
    emitters: Vec<Emitter>,
    duration: f32,
    bg: u8,
}
impl Default for Effect {
    fn default() -> Self {
        Effect { name: "Fire".into(), emitters: vec![preset("Fire").remove(0)], duration: 2.0, bg: 0 }
    }
}

pub fn preset(name: &str) -> Vec<Emitter> {
    let e = Emitter::default();
    match name {
        "Fire" => vec![
            Emitter { name: "Flames".into(), ..e.clone() },
            Emitter {
                name: "Embers".into(),
                rate: 8.0,
                life: [1.0, 2.0],
                speed: [40.0, 110.0],
                spread: 50.0,
                size: [3.0, 1.0],
                look: 0,
                colors: [[255, 230, 160, 255], [255, 140, 50, 255], [255, 80, 20, 0]],
                ..e.clone()
            },
        ],
        "Smoke" => vec![Emitter {
            name: "Smoke".into(),
            rate: 14.0,
            life: [2.0, 3.5],
            speed: [20.0, 40.0],
            spread: 25.0,
            size: [18.0, 70.0],
            look: 3,
            additive: false,
            spin: [-30.0, 30.0],
            colors: [[90, 86, 84, 0], [110, 106, 104, 150], [140, 136, 134, 0]],
            drag: 0.3,
            ..e.clone()
        }],
        "Sparks" => vec![Emitter {
            name: "Sparks".into(),
            shape: 0,
            rate: 0.0,
            burst: 40,
            life: [0.3, 0.8],
            speed: [120.0, 320.0],
            spread: 360.0,
            gravity: [0.0, 400.0],
            drag: 1.0,
            size: [4.0, 1.0],
            look: 2,
            colors: [[255, 255, 220, 255], [255, 190, 80, 255], [255, 90, 20, 0]],
            ..e.clone()
        }],
        "Magic" => vec![
            Emitter {
                name: "Motes".into(),
                shape: 2,
                area: [40.0, 40.0],
                rate: 30.0,
                life: [0.8, 1.6],
                speed: [10.0, 30.0],
                spread: 360.0,
                size: [6.0, 0.0],
                look: 4,
                spin: [-180.0, 180.0],
                colors: [[200, 160, 255, 0], [150, 120, 255, 255], [80, 200, 255, 0]],
                ..e.clone()
            },
            Emitter {
                name: "Glow".into(),
                shape: 0,
                rate: 6.0,
                life: [0.6, 1.0],
                speed: [0.0, 5.0],
                size: [60.0, 90.0],
                look: 1,
                colors: [[120, 100, 255, 0], [110, 90, 255, 90], [60, 140, 255, 0]],
                ..e.clone()
            },
        ],
        "Hit" => vec![
            Emitter {
                name: "Flash".into(),
                shape: 0,
                rate: 0.0,
                burst: 1,
                life: [0.15, 0.15],
                speed: [0.0, 0.0],
                size: [20.0, 90.0],
                look: 1,
                colors: [[255, 255, 255, 255], [255, 220, 160, 160], [255, 160, 80, 0]],
                ..e.clone()
            },
            Emitter {
                name: "Bits".into(),
                shape: 0,
                rate: 0.0,
                burst: 16,
                life: [0.2, 0.45],
                speed: [180.0, 380.0],
                spread: 360.0,
                drag: 4.0,
                size: [5.0, 1.0],
                look: 2,
                colors: [[255, 255, 255, 255], [255, 210, 120, 255], [255, 120, 40, 0]],
                ..e.clone()
            },
        ],
        "Rain" => vec![Emitter {
            name: "Rain".into(),
            shape: 4,
            area: [320.0, 0.0],
            offset: [0.0, -200.0],
            rate: 160.0,
            life: [1.0, 1.2],
            speed: [420.0, 520.0],
            angle: 260.0,
            spread: 4.0,
            size: [3.0, 3.0],
            look: 2,
            additive: false,
            colors: [[170, 200, 255, 150], [170, 200, 255, 150], [170, 200, 255, 0]],
            ..e.clone()
        }],
        "Snow" => vec![Emitter {
            name: "Snow".into(),
            shape: 4,
            area: [320.0, 0.0],
            offset: [0.0, -200.0],
            rate: 40.0,
            life: [4.0, 6.0],
            speed: [30.0, 60.0],
            angle: 270.0,
            spread: 30.0,
            size: [5.0, 3.0],
            look: 0,
            additive: false,
            spin: [-60.0, 60.0],
            colors: [[255, 255, 255, 230], [255, 255, 255, 230], [255, 255, 255, 0]],
            ..e.clone()
        }],
        "Hearts" => vec![Emitter {
            name: "Hearts".into(),
            shape: 3,
            area: [40.0, 6.0],
            rate: 6.0,
            life: [1.5, 2.5],
            speed: [30.0, 60.0],
            spread: 30.0,
            size: [14.0, 20.0],
            look: 4,
            additive: false,
            spin: [-40.0, 40.0],
            colors: [[255, 110, 160, 0], [255, 90, 140, 255], [255, 160, 200, 0]],
            ..e
        }],
        _ => vec![e],
    }
}
const PRESETS: [&str; 8] = ["Fire", "Smoke", "Sparks", "Magic", "Hit", "Rain", "Snow", "Hearts"];

const GUIDE: [(&str, &str); 5] = [
    (
        "Look",
        "What one particle is. Pick a shape for it, or your own picture. Turn Glow on for light such as fire and magic, off for smoke or rain.",
    ),
    (
        "Where they start",
        "The area new particles appear in. Point makes a fountain, Circle a puff, Line with a wide width makes rain or snow.",
    ),
    (
        "How many",
        "Per second gives a steady stream. Burst throws a handful at once, good for hits and explosions. Life is how long each one lasts.",
    ),
    (
        "Movement",
        "Speed and Direction set how they leave. Spread widens the fan (360° goes every way). Gravity pulls them: positive falls, negative rises.",
    ),
    (
        "Over its life",
        "Set the size at birth and at death, then three colours: start, middle, end. Fading the last one to see-through makes them vanish softly.",
    ),
];
pub fn blank_emitter() -> Emitter {
    Emitter {
        name: "My particles".into(),
        shape: 0,
        area: [12.0, 12.0],
        rate: 12.0,
        burst: 0,
        life: [1.5, 1.5],
        speed: [70.0, 70.0],
        angle: 90.0,
        spread: 30.0,
        gravity: [0.0, 0.0],
        drag: 0.0,
        size: [10.0, 10.0],
        colors: [[255, 255, 255, 255], [255, 255, 255, 255], [255, 255, 255, 0]],
        spin: [0.0, 0.0],
        look: 0,
        additive: false,
        offset: [0.0, 0.0],
        on: true,
    }
}

#[derive(Clone, Copy)]
struct P {
    pos: Vec2,
    vel: Vec2,
    age: f32,
    life: f32,
    rot: f32,
    spin: f32,
    em: usize,
}
#[derive(Clone)]
pub struct Sim {
    ps: Vec<P>,
    acc: Vec<f32>,
    t: f32,
    seed: u32,
}
impl Sim {
    pub fn new() -> Sim {
        Sim { ps: vec![], acc: vec![], t: 0.0, seed: 0x1234_5679 }
    }
    fn rnd(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / 16_777_216.0
    }
    fn range(&mut self, r: [f32; 2]) -> f32 {
        r[0] + (r[1] - r[0]) * self.rnd()
    }
    fn spawn(&mut self, e: &Emitter, em: usize) {
        let (a, b) = (self.rnd(), self.rnd());
        let ang = a * std::f32::consts::TAU;
        let at = match e.shape {
            1 => vec2(ang.cos(), ang.sin()) * e.area[0] * b.sqrt(),
            2 => vec2(ang.cos(), ang.sin()) * e.area[0],
            3 => vec2((a - 0.5) * 2.0 * e.area[0], (b - 0.5) * 2.0 * e.area[1]),
            4 => vec2((a - 0.5) * e.area[0], 0.0),
            _ => Vec2::ZERO,
        } + vec2(e.offset[0], e.offset[1]);
        let dir = (e.angle + (self.rnd() - 0.5) * e.spread).to_radians();
        let speed = self.range(e.speed);
        let (life, spin) = (self.range(e.life).max(0.02), self.range(e.spin));
        let rot = self.rnd() * 360.0;
        self.ps.push(P { pos: at, vel: vec2(dir.cos(), -dir.sin()) * speed, age: 0.0, life, rot, spin, em });
    }
    pub fn step(&mut self, fx: &Effect, dt: f32) {
        self.acc.resize(fx.emitters.len(), 0.0);
        let looped = self.t == 0.0 || (self.t + dt) % fx.duration.max(0.05) < self.t % fx.duration.max(0.05);
        for (k, e) in fx.emitters.iter().enumerate() {
            if !e.on {
                continue;
            }
            if looped {
                for _ in 0..e.burst {
                    self.spawn(e, k);
                }
            }
            self.acc[k] += e.rate * dt;
            while self.acc[k] >= 1.0 {
                self.acc[k] -= 1.0;
                self.spawn(e, k);
            }
        }
        self.t += dt;
        for p in &mut self.ps {
            let Some(e) = fx.emitters.get(p.em) else {
                p.age = p.life;
                continue;
            };
            p.vel += vec2(e.gravity[0], e.gravity[1]) * dt;
            p.vel *= (1.0 - e.drag * dt).max(0.0);
            p.pos += p.vel * dt;
            p.rot += p.spin * dt;
            p.age += dt;
        }
        self.ps.retain(|p| p.age < p.life);
        if self.ps.len() > 6000 {
            let n = self.ps.len() - 6000;
            self.ps.drain(..n);
        }
    }
}
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn color(e: &Emitter, t: f32) -> [f32; 4] {
    let (a, b, u) = if t < 0.5 { (e.colors[0], e.colors[1], t * 2.0) } else { (e.colors[1], e.colors[2], (t - 0.5) * 2.0) };
    [0, 1, 2, 3].map(|i| lerp(a[i] as f32, b[i] as f32, u) / 255.0)
}

pub fn look_texture(look: u8) -> Vec<u8> {
    let mut px = vec![0u8; TEX * TEX * 4];
    let h = |x: i32, y: i32| {
        let mut v = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
        v ^= v >> 15;
        v = v.wrapping_mul(0x2C1B_3C6D);
        v ^= v >> 13;
        (v >> 8) as f32 / 16_777_216.0
    };
    for y in 0..TEX {
        for x in 0..TEX {
            let (u, v) = ((x as f32 + 0.5) / TEX as f32 * 2.0 - 1.0, (y as f32 + 0.5) / TEX as f32 * 2.0 - 1.0);
            let r = (u * u + v * v).sqrt();
            let a = match look {
                0 => (1.0 - (r - 0.82) * 12.0).clamp(0.0, 1.0),
                2 => {
                    let d = (u * u * 0.08 + v * v * 3.5).sqrt();
                    (1.0 - d).max(0.0).powi(2)
                }
                3 => {
                    let n = (h(x as i32 / 6, y as i32 / 6) * 0.5 + h(x as i32 / 3 + 9, y as i32 / 3) * 0.5) * 0.6 + 0.4;
                    ((1.0 - r).max(0.0).powf(1.5) * n * 1.6).min(1.0)
                }
                4 => {
                    let ang = v.atan2(u);
                    let edge = 0.25 + 0.75 * (ang * 2.0).cos().abs().powf(8.0);
                    (1.0 - (r / edge - 0.85) * 10.0).clamp(0.0, 1.0)
                }
                _ => (1.0 - r).max(0.0).powi(2),
            };
            let i = (y * TEX + x) * 4;
            px[i..i + 4].copy_from_slice(&[255, 255, 255, (a * 255.0) as u8]);
        }
    }
    px
}

fn raster(
    fx: &Effect,
    sim: &Sim,
    looks: &[Vec<u8>],
    custom: Option<&(u32, u32, Vec<u8>)>,
    w: usize,
    h: usize,
    org: Vec2,
    scale: f32,
) -> Vec<u8> {
    let mut acc = vec![0f32; w * h * 4];
    for p in &sim.ps {
        let Some(e) = fx.emitters.get(p.em) else { continue };
        let t = p.age / p.life;
        let c = color(e, t);
        let size = lerp(e.size[0], e.size[1], t).max(0.0) * scale;
        if size < 0.3 || c[3] <= 0.0 {
            continue;
        }
        let (tw, th, tex): (usize, usize, &[u8]) = match (e.look, custom) {
            (5, Some(cp)) => (cp.0 as usize, cp.1 as usize, &cp.2),
            (l, _) => (TEX, TEX, &looks[(l as usize).min(4)]),
        };
        let ctr = org + p.pos * scale;
        let (s, co) = p.rot.to_radians().sin_cos();
        let half = size;
        let (x0, x1, y0, y1) =
            ((ctr.x - half * 1.5) as i32, (ctr.x + half * 1.5) as i32, (ctr.y - half * 1.5) as i32, (ctr.y + half * 1.5) as i32);
        for y in y0.max(0)..=y1.min(h as i32 - 1) {
            for x in x0.max(0)..=x1.min(w as i32 - 1) {
                let d = vec2(x as f32 + 0.5, y as f32 + 0.5) - ctr;
                let l = vec2(d.x * co + d.y * s, -d.x * s + d.y * co) / (half * 2.0) + vec2(0.5, 0.5);
                if l.x < 0.0 || l.y < 0.0 || l.x >= 1.0 || l.y >= 1.0 {
                    continue;
                }
                let ti = (((l.y * th as f32) as usize).min(th - 1) * tw + ((l.x * tw as f32) as usize).min(tw - 1)) * 4;
                let a = tex[ti + 3] as f32 / 255.0 * c[3];
                if a <= 0.0 {
                    continue;
                }
                let src = [tex[ti] as f32 / 255.0 * c[0], tex[ti + 1] as f32 / 255.0 * c[1], tex[ti + 2] as f32 / 255.0 * c[2]];
                let i = (y as usize * w + x as usize) * 4;
                if e.additive {
                    for k in 0..3 {
                        acc[i + k] += src[k] * a;
                    }
                    acc[i + 3] = (acc[i + 3] + a).min(1.0);
                } else {
                    for k in 0..3 {
                        acc[i + k] = acc[i + k] * (1.0 - a) + src[k] * a;
                    }
                    acc[i + 3] = acc[i + 3] * (1.0 - a) + a;
                }
            }
        }
    }
    acc.chunks_exact(4)
        .flat_map(|c| {
            let a = c[3].clamp(0.0, 1.0);
            let k = if a > 0.0 { 1.0 / a } else { 0.0 };
            [
                ((c[0] * k).min(1.0) * 255.0) as u8,
                ((c[1] * k).min(1.0) * 255.0) as u8,
                ((c[2] * k).min(1.0) * 255.0) as u8,
                (a * 255.0) as u8,
            ]
        })
        .collect()
}

#[cfg(test)]
pub fn sample_effect() -> Effect {
    Effect { name: "Fire".into(), emitters: preset("Fire"), duration: 2.0, bg: 0 }
}
pub fn godot_scene(fx: &Effect, name: &str) -> String {
    let live: Vec<(usize, &Emitter)> = fx.emitters.iter().enumerate().filter(|(_, e)| e.on).collect();
    let mut s = format!("[gd_scene load_steps={} format=3]\n\n", live.len() * 4 + 1);
    let mut subs = String::new();
    let mut nodes = format!("[node name=\"{}\" type=\"Node2D\"]\n\n", if name.is_empty() { "Effect" } else { name });
    for (k, (i, e)) in live.iter().enumerate() {
        s += &format!("[ext_resource type=\"Texture2D\" path=\"res://{name}_{i}.png\" id=\"t{k}\"]\n");
        let c: Vec<String> = e.colors.iter().flat_map(|c| c.iter().map(|v| format!("{:.3}", *v as f32 / 255.0))).collect();
        let big = e.size[0].max(e.size[1]).max(0.01);
        nodes += &format!(
            "[node name=\"{}\" type=\"CPUParticles2D\" parent=\".\"]\n",
            if e.name.trim().is_empty() { format!("Emitter{i}") } else { e.name.replace('"', "") }
        );
        if e.additive {
            nodes += &format!("material = SubResource(\"m{k}\")\n");
        }
        let life = (e.life[0] + e.life[1]) * 0.5;
        let shape = match e.shape {
            1 => "emission_shape = 1\nemission_sphere_radius = ".to_string() + &format!("{:.1}\n", e.area[0]),
            2 => format!("emission_shape = 2\nemission_sphere_radius = {:.1}\n", e.area[0]),
            3 => format!("emission_shape = 3\nemission_rect_extents = Vector2({:.1}, {:.1})\n", e.area[0], e.area[1]),
            4 => format!("emission_shape = 3\nemission_rect_extents = Vector2({:.1}, 0.5)\n", e.area[0] * 0.5),
            _ => String::new(),
        };
        let dir = e.angle.to_radians();
        nodes += &format!(
            "position = Vector2({:.1}, {:.1})\namount = {}\nlifetime = {:.3}\n{}texture = ExtResource(\"t{k}\")\n{}direction = Vector2({:.3}, {:.3})\nspread = {:.1}\ngravity = Vector2({:.1}, {:.1})\ninitial_velocity_min = {:.1}\ninitial_velocity_max = {:.1}\ndamping_min = {:.1}\ndamping_max = {:.1}\nangular_velocity_min = {:.1}\nangular_velocity_max = {:.1}\nangle_min = -180.0\nangle_max = 180.0\nscale_amount_min = {:.3}\nscale_amount_max = {:.3}\nscale_amount_curve = SubResource(\"c{k}\")\ncolor_ramp = SubResource(\"g{k}\")\n\n",
            e.offset[0],
            e.offset[1],
            ((e.rate * life).ceil() as u32 + e.burst).max(1),
            life,
            if e.rate <= 0.0 && e.burst > 0 { "explosiveness = 1.0\n" } else { "" },
            shape,
            dir.cos(),
            -dir.sin(),
            e.spread * 0.5,
            e.gravity[0],
            e.gravity[1],
            e.speed[0],
            e.speed[1],
            e.drag * (e.speed[0] + e.speed[1]) * 0.5,
            e.drag * (e.speed[0] + e.speed[1]) * 0.5,
            e.spin[0],
            e.spin[1],
            big * 2.0 / TEX as f32,
            big * 2.0 / TEX as f32
        );
        subs += &format!(
            "\n[sub_resource type=\"Gradient\" id=\"g{k}\"]\noffsets = PackedFloat32Array(0, 0.5, 1)\ncolors = PackedColorArray({})\n",
            c.join(", ")
        );
        subs += &format!(
            "\n[sub_resource type=\"Curve\" id=\"c{k}\"]\n_data = [Vector2(0, {:.3}), 0.0, 0.0, 0, 0, Vector2(1, {:.3}), 0.0, 0.0, 0, 0]\npoint_count = 2\n",
            e.size[0] / big,
            e.size[1] / big
        );
        if e.additive {
            subs += &format!("\n[sub_resource type=\"CanvasItemMaterial\" id=\"m{k}\"]\nblend_mode = 1\n");
        }
    }
    s + &subs + "\n" + &nodes
}

pub struct Particles {
    replaced: Option<Effect>,
    guide: Option<usize>,
    guide_shown: Option<usize>,
    fx: Effect,
    seen: Effect,
    rev: u64,
    sim: Sim,
    cur: usize,
    playing: bool,
    speed: f32,
    view: crate::ui::canvas2d::View2D,
    looks: Vec<Vec<u8>>,
    texs: HashMap<u8, egui::TextureHandle>,
    custom: Option<(u32, u32, Vec<u8>)>,
    custom_png: Vec<u8>,
    frames: u32,
    todo: Vec<&'static str>,
    thumbs: Vec<egui::TextureHandle>,
}
pub fn new() -> Box<dyn Tab> {
    Box::new(Particles::fresh())
}
impl Particles {
    fn fresh() -> Particles {
        Particles {
            replaced: None,
            guide: None,
            guide_shown: None,
            fx: Effect::default(),
            seen: Effect::default(),
            rev: 0,
            sim: Sim::new(),
            cur: 0,
            playing: true,
            speed: 1.0,
            view: crate::ui::canvas2d::View2D::new(crate::ui::canvas2d::Anchor::Center, 1.5, 0.2, 5.0),
            looks: (0..5).map(look_texture).collect(),
            texs: HashMap::new(),
            custom: None,
            custom_png: vec![],
            frames: 24,
            todo: vec![],
            thumbs: vec![],
        }
    }
    fn tex(&mut self, ctx: &egui::Context, look: u8) -> egui::TextureId {
        if look == 5 {
            if let Some((w, h, px)) = &self.custom {
                let (w, h, px) = (*w, *h, px.clone());
                return self
                    .texs
                    .entry(5)
                    .or_insert_with(|| {
                        crate::ui::texture::upload(ctx, "fx_custom", [w as usize, h as usize], &px, egui::TextureOptions::LINEAR)
                    })
                    .id();
            }
        }
        let l = look.min(4);
        let px = self.looks[l as usize].clone();
        self.texs
            .entry(l)
            .or_insert_with(|| crate::ui::texture::upload(ctx, format!("fx_{l}"), [TEX, TEX], &px, egui::TextureOptions::LINEAR))
            .id()
    }
    fn render_loop(&self, size: usize) -> Vec<Vec<u8>> {
        let mut sim = Sim::new();
        let n = self.frames.max(2) as usize;
        let dt = self.fx.duration.max(0.1) / n as f32;
        for _ in 0..n {
            sim.step(&self.fx, dt);
        }
        (0..n)
            .map(|_| {
                sim.step(&self.fx, dt);
                raster(
                    &self.fx,
                    &sim,
                    &self.looks,
                    self.custom.as_ref(),
                    size,
                    size,
                    vec2(size as f32 * 0.5, size as f32 * 0.62),
                    size as f32 / 420.0,
                )
            })
            .collect()
    }
    fn preset_thumbs(&mut self, ctx: &egui::Context) {
        if !self.thumbs.is_empty() {
            return;
        }
        let s = 112usize;
        for n in PRESETS {
            let fx = Effect { name: n.into(), emitters: preset(n), duration: 2.0, bg: 0 };
            let mut sim = Sim::new();
            let mut best = sim.clone();
            for _ in 0..60 {
                sim.step(&fx, 1.0 / 30.0);
                if sim.ps.len() >= best.ps.len() {
                    best = sim.clone();
                }
            }
            let px = raster(&fx, &best, &self.looks, None, s, s, vec2(s as f32 * 0.5, s as f32 * 0.62), s as f32 / 170.0);
            self.thumbs.push(crate::ui::texture::upload(ctx, format!("fx_preset_{n}"), [s, s], &px, egui::TextureOptions::LINEAR));
        }
    }
    fn file_name(&self) -> String {
        let n: String = self.fx.name.chars().filter(|c| c.is_alphanumeric() || *c == '_').collect();
        if n.is_empty() { "effect".into() } else { n.to_lowercase() }
    }
    fn run(&mut self, what: &str) {
        if what == "scratch" {
            self.replaced = Some(self.fx.clone());
            self.fx.emitters = vec![blank_emitter()];
            self.fx.name = "My effect".into();
            self.cur = 0;
            self.sim = Sim::new();
            self.playing = true;
            self.guide = Some(0);
            self.guide_shown = None;
            return;
        }
        match what {
            "godot" => {
                let (scene, name) = (godot_scene(&self.fx, &self.file_name()), self.file_name());
                let pngs: Vec<(String, Vec<u8>)> = self
                    .fx
                    .emitters
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| e.on)
                    .map(|(i, e)| {
                        (
                            format!("{name}_{i}.png"),
                            if e.look == 5 && !self.custom_png.is_empty() {
                                self.custom_png.clone()
                            } else {
                                crate::imgfmt::png(
                                    TEX as u32,
                                    TEX as u32,
                                    &self.looks[(e.look as usize).min(4)],
                                    image::ExtendedColorType::Rgba8,
                                )
                                .unwrap_or_default()
                            },
                        )
                    })
                    .collect();
                crate::ui::files::save_into(
                    || crate::ui::files::Dialog::new().set_title("Folder in your Godot project for the effect"),
                    move |dir| {
                        let scene: String =
                            scene.replace(&format!("res://{name}_"), &format!("{}{name}_", crate::ui::files::res_prefix(dir)));
                        std::fs::write(dir.join(format!("{name}.tscn")), &scene).map_err(|e| e.to_string()).map_err(anyhow::Error::msg)?;
                        for (n, b) in &pngs {
                            std::fs::write(dir.join(n), b).map_err(|e| e.to_string()).map_err(anyhow::Error::msg)?;
                        }
                        Ok(format!(
                            "Saved {name}.tscn and its textures. If the folder is not the Godot project root, fix the res:// paths in the scene"
                        ))
                    },
                );
            }
            "sheet" => {
                let frames = self.render_loop(256);
                let n = frames.len();
                let cols = (n as f32).sqrt().ceil() as usize;
                let rows = n.div_ceil(cols);
                let (w, h) = (cols * 256, rows * 256);
                let mut sheet = vec![0u8; w * h * 4];
                for (k, f) in frames.iter().enumerate() {
                    let (cx, cy) = ((k % cols) * 256, (k / cols) * 256);
                    for y in 0..256 {
                        let a = ((cy + y) * w + cx) * 4;
                        sheet[a..a + 1024].copy_from_slice(&f[y * 1024..(y + 1) * 1024]);
                    }
                }
                match crate::imgfmt::png(w as u32, h as u32, &sheet, image::ExtendedColorType::Rgba8) {
                    Ok(b) => {
                        let name = format!("{}_sheet_{cols}x{rows}.png", self.file_name());
                        crate::ui::files::save_bytes(
                            move || {
                                crate::ui::files::Dialog::new()
                                    .set_title("Save the sprite sheet")
                                    .add_filter("PNG", &["png"])
                                    .set_file_name(name)
                            },
                            b,
                        );
                    }
                    Err(e) => notify(Level::Error, e.to_string()),
                }
            }
            "gif" => {
                let frames = self.render_loop(256);
                let clip = animenc::Clip::fixed_fps(256, 256, frames, self.frames as f32 / self.fx.duration.max(0.1));
                match animenc::gif_opts(&clip, false) {
                    Ok(b) => {
                        let name = format!("{}.gif", self.file_name());
                        crate::ui::files::save_bytes(
                            move || {
                                crate::ui::files::Dialog::new().set_title("Save the GIF").add_filter("GIF", &["gif"]).set_file_name(name)
                            },
                            b,
                        );
                    }
                    Err(e) => notify(Level::Error, e.to_string()),
                }
            }
            "picture" => crate::ui::files::pick("fx_pic", || {
                crate::ui::files::Dialog::new().set_title("A picture to use as the particle").add_filter("Pictures", &crate::imgfmt::EXTS)
            }),
            "add" => {
                self.fx.emitters.push(Emitter { name: format!("Emitter {}", self.fx.emitters.len() + 1), ..Emitter::default() });
                self.cur = self.fx.emitters.len() - 1;
            }
            "dup" => {
                if let Some(e) = self.fx.emitters.get(self.cur).cloned() {
                    self.fx.emitters.insert(self.cur + 1, Emitter { name: format!("{} copy", e.name), ..e });
                    self.cur += 1;
                }
            }
            "del" => {
                if self.fx.emitters.len() > 1 {
                    notify(Level::Info, format!("Removed “{}”. Ctrl+Z brings it back", self.fx.emitters[self.cur].name));
                    self.fx.emitters.remove(self.cur);
                    self.cur = self.cur.saturating_sub(1);
                }
            }
            "restart" => self.sim = Sim::new(),
            _ => {}
        }
    }
}
impl Tab for Particles {
    fn shell_undo(&self) -> bool {
        true
    }
    fn undo_restore(&mut self, e: &HashMap<String, Vec<u8>>, cx: &mut TabCtx) {
        let (cur, playing, speed) = (self.cur, self.playing, self.speed);
        self.load_entries(e, cx);
        self.cur = cur.min(self.fx.emitters.len().saturating_sub(1));
        self.playing = playing;
        self.speed = speed;
    }
    fn forge_files(&mut self, stem: &str, _cx: &mut TabCtx) -> Vec<crate::auto_export::ForgeFile> {
        if !self.fx.emitters.iter().any(|e| e.on) {
            return vec![];
        }
        let Some((project, game)) = crate::auto_export::game_folder() else { return vec![] };
        let res = crate::auto_export::res_dir(&project, &game, "effects");
        let name: String = stem.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect();
        let scene = godot_scene(&self.fx, &name).replace(&format!("res://{name}_"), &format!("{res}/{name}_"));
        let mut out = vec![crate::auto_export::ForgeFile::new("effects", format!("{name}.tscn"), scene.into_bytes())];
        for (i, e) in self.fx.emitters.iter().enumerate().filter(|(_, e)| e.on) {
            let png = if e.look == 5 && !self.custom_png.is_empty() {
                self.custom_png.clone()
            } else {
                crate::imgfmt::png(TEX as u32, TEX as u32, &self.looks[(e.look as usize).min(4)], image::ExtendedColorType::Rgba8)
                    .unwrap_or_default()
            };
            out.push(crate::auto_export::ForgeFile::new("effects", format!("{name}_{i}.png"), png));
        }
        out
    }
    fn assets(&self) -> Vec<crate::project::assets::Provided> {
        if self.fx == Effect::default() && self.custom_png.is_empty() {
            return vec![];
        }
        let name = self.file_name();
        let scene = godot_scene(&self.fx, &name).replace(&format!("res://{name}_"), &format!("{{{{RES}}}}{name}_"));
        let mut files: Vec<(String, Vec<u8>)> = vec![(format!("{name}.tscn"), scene.into_bytes())];
        for (i, e) in self.fx.emitters.iter().enumerate().filter(|(_, e)| e.on) {
            files.push((
                format!("{name}_{i}.png"),
                if e.look == 5 && !self.custom_png.is_empty() {
                    self.custom_png.clone()
                } else {
                    crate::imgfmt::png(TEX as u32, TEX as u32, &self.looks[(e.look as usize).min(4)], image::ExtendedColorType::Rgba8)
                        .unwrap_or_default()
                },
            ));
        }
        vec![crate::project::assets::Provided {
            source: "particles".into(),
            kind: crate::project::assets::Kind::Other,
            name: format!("Effect {}", self.fx.name),
            detail: crate::pl(format!("{} emitter(s)", self.fx.emitters.iter().filter(|e| e.on).count())),
            files: std::sync::Arc::new(move || files.clone()),
        }]
    }
    fn id(&self) -> &'static str {
        "particles"
    }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        let mut e = preset("Fire");
        e.extend(preset("Sparks"));
        self.fx.emitters = e;
        self.fx.name = "Campfire".into();
        self.sim = Sim::new();
        for _ in 0..90 {
            self.sim.step(&self.fx, 1.0 / 30.0);
        }
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        {
            let (delete, rename) = theme::list_keys(ui.ctx());
            if delete {
                self.todo.push("del");
            }
            if rename {
                theme::focus_field(ui.ctx(), "particles_emitter_name");
            }
        }
        let ctx = ui.ctx().clone();
        if let Some(p) = crate::ui::files::take("fx_pic") {
            match std::fs::read(&p).ok().and_then(|b| crate::imgfmt::decode_rgba(&b).map(|d| (d, b))) {
                Some((d, b)) => {
                    self.custom = Some(d);
                    self.custom_png = b;
                    self.texs.remove(&5);
                    if let Some(e) = self.fx.emitters.get_mut(self.cur) {
                        e.look = 5;
                    }
                }
                None => notify(Level::Warn, "That picture could not be read. Use a PNG, JPG, WebP, GIF or BMP file"),
            }
        }
        self.cur = self.cur.min(self.fx.emitters.len().saturating_sub(1));
        let mut exp = None;
        theme::top_bar(
            ui,
            "particles",
            |ui| {
                ui.add(
                    crate::theme::kit::TextEdit::singleline(&mut self.fx.name)
                        .desired_width(170.0)
                        .hint_text("effect name")
                        .font(egui::FontId::new(crate::theme::text::BODY, theme::semibold())),
                )
                .on_hover_text("Name of the effect: used for the exported files");
                ui.label(
                    egui::RichText::new(format!(
                        "{} emitter{}",
                        self.fx.emitters.len(),
                        if self.fx.emitters.len() == 1 { "" } else { "s" }
                    ))
                    .size(crate::theme::text::BODY)
                    .color(theme::TEXT_MUTED),
                );
            },
            |ui| {
                exp = Some(theme::primary_button(ui, "export", "Export", "A Godot particle scene, a sprite sheet or a GIF of one loop"));
                theme::more_menu(ui, "Effect", |ui| {
                    if crate::theme::btn(ui, "Use my own picture as the particle…")
                        .on_hover_text("A PNG for the selected emitter's look")
                        .clicked()
                    {
                        self.todo.push("picture");
                        ui.close();
                    }
                    if crate::theme::btn(ui, "Add an emitter").clicked() {
                        self.todo.push("add");
                        ui.close();
                    }
                });
            },
        );
        if let Some(r) = exp {
            crate::theme::export_window(&r, |ui| {
                theme::section(ui, "Game engine");
                if crate::theme::btn_any(ui, "Godot scene (CPUParticles2D)…")
                    .on_hover_text("A .tscn with one emitter node per layer, plus their textures")
                    .clicked()
                {
                    self.todo.push("godot");
                    ui.close();
                }
                theme::section(ui, "Rendered loop");
                ui.horizontal(|ui| {
                    ui.label("Frames");
                    ui.add(theme::drag_value(&mut self.frames).range(4..=64));
                    ui.label(egui::RichText::new(format!("over {:.2} s", self.fx.duration)).color(theme::TEXT_MUTED));
                });
                if crate::theme::btn(ui, "Sprite sheet PNG…").on_hover_text("Every frame of one loop in a grid, 256 px each").clicked() {
                    self.todo.push("sheet");
                    ui.close();
                }
                if crate::theme::btn(ui, "GIF…").on_hover_text("One loop as an animated GIF, 256 px").clicked() {
                    self.todo.push("gif");
                    ui.close();
                }
            });
        }
        let w = ui.available_width();
        egui::Panel::left("fx_layers").default_size((w * 0.17).clamp(190.0, 250.0)).size_range(170.0..=320.0).frame(theme::card()).show(
            ui,
            |ui| {
                theme::fixed_panel(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Emitters").size(crate::theme::text::SMALL).color(theme::TEXT_MUTED));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if theme::tool_button(
                                ui,
                                "plus",
                                false,
                                "Add an emitter",
                                "",
                                "Another layer: flames plus embers, glow plus motes",
                            )
                            .clicked()
                            {
                                self.todo.push("add");
                            }
                        });
                    });
                    ui.add_space(2.0);
                    let n = self.fx.emitters.len();
                    let mut mv: Option<(usize, bool)> = None;
                    for i in 0..n {
                        ui.horizontal(|ui| {
                            let on = self.fx.emitters[i].on;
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
                                    .min_size(egui::vec2(22.0, crate::theme::size::CONTROL)),
                                )
                                .on_hover_text(if on { "Shown: click to hide" } else { "Hidden: click to show" })
                                .clicked()
                            {
                                self.fx.emitters[i].on = !on;
                            }
                            let e = &self.fx.emitters[i];
                            let mut label = egui::text::LayoutJob::default();
                            let f = egui::FontId::proportional(crate::theme::text::BODY);
                            label.append(
                                &e.name,
                                0.0,
                                egui::TextFormat::simple(f.clone(), if on { theme::TEXT } else { theme::TEXT_MUTED }),
                            );
                            label.append(
                                LOOKS[(e.look as usize).min(5)],
                                8.0,
                                egui::TextFormat::simple(
                                    egui::FontId::proportional(crate::theme::text::BODY),
                                    if i == self.cur { theme::TEXT_SECONDARY } else { theme::TEXT_MUTED },
                                ),
                            );
                            let r = ui
                                .with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
                                    ui.add(
                                        crate::theme::kit::Button::selectable(i == self.cur, label)
                                            .min_size(egui::vec2(0.0, crate::theme::size::CONTROL)),
                                    )
                                })
                                .inner;
                            if r.clicked() {
                                self.cur = i;
                            }
                            r.context_menu(|ui| {
                                self.cur = i;
                                if crate::theme::btn(ui, "Duplicate").clicked() {
                                    self.todo.push("dup");
                                    ui.close();
                                }
                                if ui
                                    .add_enabled(i + 1 < n, crate::theme::kit::Button::new("Move up (drawn later)"))
                                    .on_disabled_hover_text("Already at the top")
                                    .clicked()
                                {
                                    mv = Some((i, true));
                                    ui.close();
                                }
                                if ui
                                    .add_enabled(i > 0, crate::theme::kit::Button::new("Move down"))
                                    .on_disabled_hover_text("Already at the bottom")
                                    .clicked()
                                {
                                    mv = Some((i, false));
                                    ui.close();
                                }
                                if crate::theme::btn_if(ui, n > 1, crate::theme::danger("Delete"))
                                    .on_disabled_hover_text("The last emitter has to stay")
                                    .clicked()
                                {
                                    self.todo.push("del");
                                    ui.close();
                                }
                            });
                        });
                    }
                    if let Some((i, up)) = mv {
                        let j = if up { i + 1 } else { i - 1 };
                        self.fx.emitters.swap(i, j);
                        self.cur = j;
                    }
                    ui.horizontal(|ui| {
                        if theme::quiet_button(ui, "Duplicate", "A copy of the selected emitter").clicked() {
                            self.todo.push("dup");
                        }
                        crate::theme::enabled_group(ui, n > 1, "There is only one to work with", |ui| {
                            if theme::quiet_button(ui, "Delete", "Remove the selected emitter").clicked() {
                                self.todo.push("del");
                            }
                        });
                    });
                    ui.add_space(6.0);
                    ui.separator();
                    if ui
                        .add_sized(
                            [ui.available_width(), 30.0],
                            crate::theme::kit::Button::new(egui::RichText::new("Make one from scratch").strong()),
                        )
                        .on_hover_text("Five guided steps from plain dots. Your current effect can be restored")
                        .clicked()
                    {
                        self.todo.push("scratch");
                    }
                    if self.replaced.is_some()
                        && theme::quiet_button(
                            ui,
                            "Bring back my last effect",
                            "Put back what you had before starting over or picking a preset",
                        )
                        .clicked()
                        && let Some(old) = self.replaced.take()
                    {
                        self.replaced = Some(std::mem::replace(&mut self.fx, old));
                        self.cur = 0;
                        self.sim = Sim::new();
                        self.guide = None;
                    }
                    ui.add_space(4.0);
                    theme::section(ui, "Presets");
                    ui.add_space(2.0);
                    self.preset_thumbs(&ctx);
                    egui::ScrollArea::vertical().id_salt("fx_presets").auto_shrink([false, false]).show(ui, |ui| {
                        let cw = ((ui.available_width() - 6.0) / 2.0).floor();
                        let mut pick: Option<(usize, bool)> = None;
                        egui::Grid::new("fx_preset_grid").spacing([6.0, 6.0]).show(ui, |ui| {
                            for (i, name) in PRESETS.iter().enumerate() {
                                let (rect, r) =
                                    crate::theme::kit::hand_drawn(ui, egui::vec2(cw, cw * 0.72 + 20.0), egui::Sense::click(), "Preset");
                                let p = ui.painter();
                                let img = Rect::from_min_size(rect.min, egui::vec2(cw, cw * 0.72));
                                p.rect_filled(img, 4.0, crate::theme::BACKGROUND);
                                if let Some(t) = self.thumbs.get(i) {
                                    let s = img.height();
                                    p.image(
                                        t.id(),
                                        Rect::from_center_size(img.center(), egui::vec2(s, s)),
                                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                                        crate::theme::TEXT,
                                    );
                                }
                                p.rect_stroke(
                                    img,
                                    4.0,
                                    egui::Stroke::new(1.0, if r.hovered() { theme::ACCENT } else { theme::SEPARATOR }),
                                    egui::StrokeKind::Inside,
                                );
                                p.text(
                                    pos2(rect.min.x + 2.0, img.max.y + 10.0),
                                    egui::Align2::LEFT_CENTER,
                                    *name,
                                    egui::FontId::proportional(crate::theme::text::BODY),
                                    if r.hovered() { theme::TEXT } else { theme::TEXT_SECONDARY },
                                );
                                if r.clicked() {
                                    pick = Some((i, false));
                                }
                                r.context_menu(|ui| {
                                    if crate::theme::btn_any(ui, format!("Start from {name}")).clicked() {
                                        pick = Some((i, false));
                                        ui.close();
                                    }
                                    if crate::theme::btn(ui, "Add its layers to this effect").clicked() {
                                        pick = Some((i, true));
                                        ui.close();
                                    }
                                });
                                if i % 2 == 1 {
                                    ui.end_row();
                                }
                            }
                        });
                        if let Some((i, add)) = pick {
                            let n = PRESETS[i];
                            if add {
                                self.fx.emitters.extend(preset(n));
                                self.cur = self.fx.emitters.len() - 1;
                            } else {
                                self.replaced = Some(self.fx.clone());
                                self.fx.emitters = preset(n);
                                self.fx.name = n.to_string();
                                self.cur = 0;
                            }
                            self.sim = Sim::new();
                        }
                    });
                })
            },
        );
        egui::Panel::right("fx_props").default_size((w * 0.23).clamp(270.0, 340.0)).size_range(250.0..=420.0).frame(theme::card()).show(
            ui,
            |ui| {
                theme::fixed_panel(ui, |ui| {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        let Some(e) = self.fx.emitters.get_mut(self.cur) else { return };
                        let mut pick = false;
                        let mut marks: Vec<Rect> = vec![];
                        fn pair(ui: &mut egui::Ui, v: &mut [f32; 2], lo: f32, hi: f32, sp: f32, suf: &str) {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            let each = ((ui.available_width() - 34.0) / 2.0).floor().clamp(36.0, 52.0);
                            ui.add_sized([each, 20.0], theme::drag_value(&mut v[0]).range(lo..=hi).speed(sp).suffix(suf));
                            ui.label("to");
                            ui.add_sized([each, 20.0], theme::drag_value(&mut v[1]).range(lo..=hi).speed(sp).suffix(suf));
                        }
                        ui.add(
                            crate::theme::kit::TextEdit::singleline(&mut e.name)
                                .id(egui::Id::unique("particles_emitter_name"))
                                .desired_width(f32::INFINITY)
                                .font(egui::FontId::new(crate::theme::text::HEADING, theme::semibold())),
                        )
                        .on_hover_text("Emitter name");
                        marks.push(ui.scope(|ui| theme::section(ui, "Look")).response.rect);
                        let each = ((ui.available_width() - 2.0 * ui.spacing().item_spacing.x) / 3.0).floor();
                        let looks: Vec<(usize, &str)> = LOOKS.iter().copied().enumerate().collect();
                        for row in looks.chunks(3) {
                            ui.horizontal(|ui| {
                                for &(i, l) in row {
                                    let picture = i == 5;
                                    let button =
                                        crate::theme::kit::Button::selectable(e.look == i as u8, if picture { "Picture…" } else { l });
                                    let made = ui.add_sized([each, 26.0], button);
                                    if picture {
                                        if made.on_hover_text("Use your own PNG").clicked() {
                                            pick = true;
                                        }
                                    } else if made.clicked() {
                                        e.look = i as u8;
                                    }
                                }
                            });
                        }
                        crate::forge_ui::toggle(
                            ui,
                            &mut e.additive,
                            "Glow (additive blending)",
                            "Overlapping particles brighten each other: fire, magic, sparks. Off for smoke, rain, snow",
                        );
                        marks.push(ui.scope(|ui| theme::section(ui, "Where they start")).response.rect);
                        theme::kit::prop_row(ui, "Shape", "", |ui| {
                            crate::theme::kit::ComboBox::from_id_salt("fx_shape")
                                .width(110.0)
                                .selected_text(SHAPES[e.shape as usize % 5])
                                .show_ui(ui, |ui| {
                                    for (i, s) in SHAPES.iter().enumerate() {
                                        crate::theme::kit::selectable_value(ui, &mut e.shape, i as u8, *s);
                                    }
                                });
                        });
                        if e.shape == 1 || e.shape == 2 {
                            theme::kit::prop_row(ui, "Radius", "", |ui| {
                                ui.add(theme::drag_value(&mut e.area[0]).range(0.0..=600.0));
                            });
                        }
                        if e.shape == 3 {
                            theme::kit::prop_row(ui, "Half size", "", |ui| {
                                ui.add(theme::drag_value(&mut e.area[0]).range(0.0..=600.0));
                                ui.label("x");
                                ui.add(theme::drag_value(&mut e.area[1]).range(0.0..=600.0));
                            });
                        }
                        if e.shape == 4 {
                            theme::kit::prop_row(ui, "Width", "", |ui| {
                                ui.add(theme::drag_value(&mut e.area[0]).range(0.0..=1200.0));
                            });
                        }
                        theme::kit::prop_row(ui, "Offset", "", |ui| {
                            ui.add(theme::drag_value(&mut e.offset[0]).range(-600.0..=600.0));
                            ui.add(theme::drag_value(&mut e.offset[1]).range(-600.0..=600.0));
                        });
                        marks.push(ui.scope(|ui| theme::section(ui, "How many")).response.rect);
                        theme::kit::prop_row(ui, "Per second", "", |ui| {
                            ui.add(theme::drag_value(&mut e.rate).range(0.0..=2000.0).speed(0.5));
                        });
                        theme::kit::prop_row(ui, "Burst", "", |ui| {
                            ui.add(theme::drag_value(&mut e.burst).range(0..=1000))
                                .on_hover_text("This many at once, each time the loop starts");
                        });
                        theme::kit::prop_row(ui, "Life (s)", "", |ui| pair(ui, &mut e.life, 0.02, 30.0, 0.01, ""));
                        marks.push(ui.scope(|ui| theme::section(ui, "Movement")).response.rect);
                        theme::kit::prop_row(ui, "Speed", "", |ui| pair(ui, &mut e.speed, 0.0, 3000.0, 1.0, ""));
                        theme::kit::prop_row(ui, "Direction", "", |ui| {
                            ui.add(theme::drag_value(&mut e.angle).range(-360.0..=360.0).suffix("°"))
                                .on_hover_text("90 is straight up, 0 is right");
                            ui.label("spread");
                            ui.add(theme::drag_value(&mut e.spread).range(0.0..=360.0).suffix("°"));
                        });
                        theme::kit::prop_row(ui, "Gravity", "", |ui| {
                            ui.add(theme::drag_value(&mut e.gravity[0]).range(-3000.0..=3000.0));
                            ui.add(theme::drag_value(&mut e.gravity[1]).range(-3000.0..=3000.0)).on_hover_text("Positive pulls down");
                        });
                        theme::kit::prop_row(ui, "Drag", "", |ui| {
                            ui.add(theme::drag_value(&mut e.drag).range(0.0..=20.0).speed(0.02));
                        });
                        theme::kit::prop_row(ui, "Spin", "", |ui| pair(ui, &mut e.spin, -1440.0, 1440.0, 1.0, "°/s"));
                        marks.push(ui.scope(|ui| theme::section(ui, "Over its life")).response.rect);
                        theme::kit::prop_row(ui, "Size", "", |ui| pair(ui, &mut e.size, 0.0, 600.0, 0.2, ""));
                        theme::kit::prop_row(ui, "Colour", "", |ui| {
                            for c in e.colors.iter_mut() {
                                crate::theme::kit::color_edit_button_srgba_unmultiplied(ui, c);
                            }
                        });
                        ui.label(
                            egui::RichText::new("Start, middle and end of life; alpha fades it in and out")
                                .small()
                                .color(theme::TEXT_MUTED),
                        );
                        if pick {
                            self.todo.push("picture");
                        }
                        if let Some(step) = self.guide
                            && self.guide_shown != Some(step)
                        {
                            self.guide_shown = Some(step);
                            if let Some(r) = marks.get(step) {
                                ui.scroll_to_rect(*r, Some(egui::Align::TOP));
                            }
                        }
                        if let Some(step) = self.guide
                            && let Some(r) = marks.get(step)
                        {
                            ui.painter().rect_stroke(
                                r.expand2(vec2(4.0, 2.0)),
                                4.0,
                                egui::Stroke::new(2.0, theme::ACCENT),
                                egui::StrokeKind::Outside,
                            );
                        }
                    });
                })
            },
        );
        // No side margin of its own: the bar keeps size::INSET at each end.
        egui::Panel::bottom("fx_transport").frame(theme::bar_card().inner_margin(egui::Margin::symmetric(0, 6))).show(ui, |ui| {
            theme::bar(
                ui,
                "fx_transport",
                theme::size::CONTROL,
                theme::Slots {
                    left: Some(Box::new(|ui| {
                        if ui
                            .add_sized(
                                [64.0, 26.0],
                                crate::theme::kit::Button::new(if self.playing { "Pause" } else { "Play" })
                                    .wrap_mode(egui::TextWrapMode::Extend)
                                    .min_size(egui::vec2(64.0, crate::theme::size::CONTROL)),
                            )
                            .on_hover_text("Space")
                            .clicked()
                        {
                            self.playing = !self.playing;
                        }
                        if ui
                            .add(crate::theme::kit::Button::new("Restart").min_size(egui::vec2(0.0, crate::theme::size::CONTROL)))
                            .on_hover_text("Start the loop again (bursts fire)")
                            .clicked()
                        {
                            self.todo.push("restart");
                        }
                        ui.label(egui::RichText::new("Speed").color(theme::TEXT_MUTED));
                        ui.add(theme::slider(&mut self.speed, 0.1..=2.0).show_value(false)).on_hover_text("Preview speed only");
                        ui.label(egui::RichText::new("Loop").color(theme::TEXT_MUTED));
                        ui.add(theme::drag_value(&mut self.fx.duration).range(0.1..=20.0).speed(0.02).suffix(" s"))
                            .on_hover_text("Length of one cycle: bursts fire each loop, exports render one loop");
                        ui.add_space(8.0);
                        theme::segmented(
                            ui,
                            &mut self.fx.bg,
                            &[
                                (0, "Dark", "Dark background"),
                                (1, "Light", "Light background"),
                                (2, "Checker", "Checkerboard: see transparency"),
                            ],
                        );
                    })),
                    centre: None,
                    right: Some(Box::new(|ui| {
                        if ui
                            .add(crate::theme::kit::Button::new(format!("{:.0}%", self.view.zoom * 100.0)).frame(false))
                            .on_hover_text("Zoom (scroll on the preview). Click for 100%")
                            .clicked()
                        {
                            self.view.zoom = 1.0;
                            self.view.pan = egui::Vec2::ZERO;
                        }
                        ui.label(egui::RichText::new(format!("{} particles", self.sim.ps.len())).color(theme::TEXT_MUTED));
                    })),
                },
            );
        });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(match self.fx.bg {
                1 => crate::theme::TEXT_SECONDARY,
                _ => crate::theme::BACKGROUND,
            }))
            .show(ui, |ui| {
                let (rect, resp) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
                crate::wallpaper::exclude(rect);
                let p = ui.painter_at(rect);
                if self.fx.bg == 2 {
                    crate::ui::canvas2d::checker_with(&p, rect, 16.0, crate::theme::SELECTED, crate::theme::BACKGROUND);
                }
                let base = pos2(rect.center().x, rect.top() + rect.height() * 0.62);
                self.view.input(ui, &resp, Rect::from_center_size(base, rect.size()));
                let dt = ctx.input(|i| i.stable_dt).min(0.05);
                if self.playing {
                    self.sim.step(&self.fx, dt * self.speed);
                    ctx.request_repaint();
                }
                let org = base + self.view.pan;
                let z = self.view.zoom;
                p.line_segment([org - vec2(8.0, 0.0), org + vec2(8.0, 0.0)], egui::Stroke::new(1.0, theme::SEPARATOR));
                p.line_segment([org - vec2(0.0, 8.0), org + vec2(0.0, 8.0)], egui::Stroke::new(1.0, theme::SEPARATOR));
                let mut meshes: HashMap<u8, egui::Mesh> = HashMap::new();
                let tids: Vec<egui::TextureId> =
                    (0..6u8).map(|l| self.tex(&ctx, if l == 5 && self.custom.is_none() { 1 } else { l })).collect();
                for k in 0..self.sim.ps.len() {
                    let q = self.sim.ps[k];
                    let Some(e) = self.fx.emitters.get(q.em) else { continue };
                    let t = q.age / q.life;
                    let c = color(e, t);
                    let size = lerp(e.size[0], e.size[1], t).max(0.0) * z;
                    if size < 0.3 || c[3] <= 0.004 {
                        continue;
                    }
                    let look = if e.look == 5 && self.custom.is_none() { 1 } else { e.look };
                    let tid = tids[(look as usize).min(5)];
                    let m = meshes.entry(look).or_insert_with(|| egui::Mesh::with_texture(tid));
                    let boost = if e.additive { 1.25 } else { 1.0 };
                    let col = Color32::from_rgba_unmultiplied(
                        (c[0] * 255.0 * boost).min(255.0) as u8,
                        (c[1] * 255.0 * boost).min(255.0) as u8,
                        (c[2] * 255.0 * boost).min(255.0) as u8,
                        (c[3] * 255.0) as u8,
                    );
                    let ctr = org + q.pos * z;
                    let (s, co) = q.rot.to_radians().sin_cos();
                    let (ax, ay) = (vec2(co, s) * size, vec2(-s, co) * size);
                    let (ax, ay) = if look == 2 {
                        let v = q.vel.normalized();
                        let long = (q.vel.length() * 0.025 * z).max(size);
                        (v * long, vec2(-v.y, v.x) * size * 0.5)
                    } else {
                        (ax, ay)
                    };
                    let base = m.vertices.len() as u32;
                    for (pp, uv) in [
                        (ctr - ax - ay, pos2(0.0, 0.0)),
                        (ctr + ax - ay, pos2(1.0, 0.0)),
                        (ctr + ax + ay, pos2(1.0, 1.0)),
                        (ctr - ax + ay, pos2(0.0, 1.0)),
                    ] {
                        m.vertices.push(egui::epaint::Vertex { pos: pp, uv, color: col });
                    }
                    m.add_triangle(base, base + 1, base + 2);
                    m.add_triangle(base, base + 2, base + 3);
                }
                for (_, m) in meshes {
                    p.add(m);
                }
                if !ctx.text_edit_focused() && ctx.input(|i| i.key_pressed(egui::Key::Space)) {
                    self.playing = !self.playing;
                }
                if let Some(step) = self.guide {
                    let (title, text) = GUIDE[step.min(4)];
                    let card = Rect::from_min_size(rect.min + vec2(12.0, 12.0), vec2((rect.width() - 24.0).min(430.0), 150.0));
                    ui.scope_builder(egui::UiBuilder::new().max_rect(card), |ui| {
                        theme::card().show(ui, |ui| {
                            ui.set_width(card.width() - 24.0);
                            ui.label(egui::RichText::new(format!("Step {} of 5 · {title}", step + 1)).strong().color(theme::ACCENT));
                            ui.add(egui::Label::new(egui::RichText::new(text).color(theme::TEXT_SECONDARY)).wrap());
                            ui.label(
                                egui::RichText::new("Change the settings outlined on the right and watch the preview")
                                    .small()
                                    .color(theme::TEXT_MUTED),
                            );
                            ui.horizontal(|ui| {
                                if ui
                                    .add_enabled(step > 0, crate::theme::kit::Button::new("Back"))
                                    .on_disabled_hover_text("This is the first step")
                                    .clicked()
                                {
                                    self.guide = Some(step - 1);
                                }
                                if crate::theme::btn_any(ui, if step == 4 { "Done" } else { "Next" }).clicked() {
                                    self.guide = (step < 4).then_some(step + 1);
                                    self.guide_shown = None;
                                }
                                if step < 4 && crate::theme::btn(ui, "Close guide").clicked() {
                                    self.guide = None;
                                }
                            });
                        });
                    });
                }
            });
        for t in std::mem::take(&mut self.todo) {
            self.run(t);
        }
        if self.fx != self.seen {
            self.rev += 1;
            self.seen = self.fx.clone();
        }
    }
    fn help(&self) -> &'static str {
        "Start from a preset, then change the emitters on the right; the preview updates as you go\nEach emitter is a layer: tick to show it, + Add for another (flames plus embers, glow plus motes)\nSpace pauses, scroll zooms the preview, Loop is the length of one cycle (bursts fire each loop)\nExport: a Godot CPUParticles2D scene with its textures, a sprite sheet, or a GIF of one loop"
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        if self.fx == Effect::default() && self.custom_png.is_empty() {
            return vec![];
        }
        let mut v = vec![("effect.json".to_string(), serde_json::to_vec(&self.fx).unwrap_or_default())];
        if !self.custom_png.is_empty() {
            v.push(("picture.png".into(), self.custom_png.clone()));
        }
        v
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let rev = self.rev + 1;
        *self = Particles { rev, ..Particles::fresh() };
        self.fx = e.get("effect.json").and_then(|b| crate::project::parse(b)).unwrap_or_default();
        if let Some(b) = e.get("picture.png") {
            self.custom = crate::imgfmt::decode_rgba(b);
            self.custom_png = b.clone();
        }
        self.seen = self.fx.clone();
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool {
        let rev = self.rev + 1;
        *self = Particles { rev, ..Particles::fresh() };
        true
    }
    fn revision(&self) -> Option<u64> {
        Some(self.rev)
    }
    fn commands(&self) -> Vec<(String, String)> {
        [("Export Godot scene", "godot"), ("Export sprite sheet", "sheet"), ("Export GIF", "gif"), ("Add an emitter", "add")]
            .iter()
            .map(|(l, i)| (l.to_string(), i.to_string()))
            .collect()
    }
    fn run_command(&mut self, id: &str) {
        if let Some(t) = ["godot", "sheet", "gif", "add"].iter().find(|t| **t == id) {
            self.todo.push(t);
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/particles/tabs/particles/tests.rs"]
mod tests;
