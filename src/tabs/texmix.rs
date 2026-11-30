use crate::{
    tabs::{Level, Tab, TabCtx, fd, notify},
    theme,
};
use eframe::egui::{self, Color32, Rect, RichText, pos2, vec2};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const KINDS: [(&str, &str); 11] = [
    ("Soft noise", "Smooth blobs: clouds, dirt, stains"),
    ("Perlin noise", "Natural, detailed noise: rock, ground"),
    ("Cells", "Round cells: pebbles, scales, bubbles"),
    ("Cracks", "The lines between cells: cracked earth, stone joints"),
    ("Gradient", "A smooth ramp that repeats"),
    ("Bricks", "Bricks or planks with gaps"),
    ("Grid", "Thin lines: tiles, panels"),
    ("Dots", "Round dots in rows"),
    ("Stripes", "Straight bands at an angle"),
    ("Checker", "Alternating squares"),
    ("Flat colour", "One even colour"),
];
pub const BLENDS: [&str; 7] = ["Normal", "Multiply", "Add", "Screen", "Overlay", "Subtract", "Difference"];

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Layer {
    pub kind: u8,
    pub on: bool,
    pub across: u32,
    pub down: u32,
    pub seed: u32,
    pub detail: u32,
    pub rough: f32,
    pub amount: f32,
    pub warp: f32,
    pub contrast: f32,
    pub bright: f32,
    pub invert: bool,
    pub low: [u8; 3],
    pub high: [u8; 3],
    pub blend: u8,
    pub opacity: f32,
    pub cover: bool,
}
impl Default for Layer {
    fn default() -> Self {
        Layer {
            kind: 1,
            on: true,
            across: 4,
            down: 4,
            seed: 1,
            detail: 4,
            rough: 0.5,
            amount: 0.3,
            warp: 0.0,
            contrast: 1.0,
            bright: 0.0,
            invert: false,
            low: [40, 34, 30],
            high: [200, 184, 164],
            blend: 0,
            opacity: 1.0,
            cover: false,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Mix {
    pub layers: Vec<Layer>,
    pub bump: f32,
}

fn hash(x: i64, y: i64, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ seed.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 16;
    h = h.wrapping_mul(0x7FEB_352D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846C_A68B);
    h ^ (h >> 16)
}
fn unit(x: i64, y: i64, seed: u32) -> f32 {
    (hash(x, y, seed) >> 8) as f32 / 16_777_216.0
}
fn smooth(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn noise(u: f32, v: f32, px: i64, py: i64, seed: u32, gradient: bool) -> f32 {
    let (x, y) = (u * px as f32, v * py as f32);
    let (ix, iy) = (x.floor() as i64, y.floor() as i64);
    let (fx, fy) = (x - ix as f32, y - iy as f32);
    let corner = |dx: i64, dy: i64| {
        let (cx, cy) = ((ix + dx).rem_euclid(px), (iy + dy).rem_euclid(py));
        if gradient {
            let a = unit(cx, cy, seed) * std::f32::consts::TAU;
            a.cos() * (fx - dx as f32) + a.sin() * (fy - dy as f32)
        } else {
            unit(cx, cy, seed)
        }
    };
    let value = lerp(lerp(corner(0, 0), corner(1, 0), smooth(fx)), lerp(corner(0, 1), corner(1, 1), smooth(fx)), smooth(fy));
    if gradient { value * 0.72 + 0.5 } else { value }
}
fn layered(u: f32, v: f32, l: &Layer, gradient: bool) -> f32 {
    let (mut sum, mut weight, mut amp) = (0.0, 0.0, 1.0);
    for octave in 0..l.detail.clamp(1, 7) {
        let k = 1i64 << octave;
        sum += noise(u, v, l.across.max(1) as i64 * k, l.down.max(1) as i64 * k, l.seed.wrapping_add(octave * 101), gradient) * amp;
        weight += amp;
        amp *= l.rough.clamp(0.05, 1.0);
    }
    sum / weight
}
fn cells(u: f32, v: f32, l: &Layer) -> (f32, f32) {
    let (px, py) = (l.across.max(1) as i64, l.down.max(1) as i64);
    let (x, y) = (u * px as f32, v * py as f32);
    let (ix, iy) = (x.floor() as i64, y.floor() as i64);
    let (mut first, mut second) = (9.0f32, 9.0f32);
    let spread = l.amount.clamp(0.0, 1.0);
    for dy in -2..=2 {
        for dx in -2..=2 {
            let (cx, cy) = (ix + dx, iy + dy);
            let (wx, wy) = (cx.rem_euclid(px), cy.rem_euclid(py));
            let at =
                (cx as f32 + 0.5 + (unit(wx, wy, l.seed) - 0.5) * spread, cy as f32 + 0.5 + (unit(wx, wy, l.seed ^ 0x5555) - 0.5) * spread);
            let d = ((x - at.0).powi(2) + (y - at.1).powi(2)).sqrt();
            if d < first {
                second = first;
                first = d;
            } else if d < second {
                second = d;
            }
        }
    }
    (first, second)
}

pub fn value(l: &Layer, u: f32, v: f32) -> f32 {
    let (mut u, mut v) = (u, v);
    if l.warp > 0.0 {
        let bend = Layer { across: 3, down: 3, detail: 3, rough: 0.5, seed: l.seed ^ 0xABCD, ..Layer::default() };
        let du = layered(u, v, &bend, true) - 0.5;
        let dv = layered(u, v, &Layer { seed: bend.seed ^ 0x1111, ..bend }, true) - 0.5;
        u = (u + du * l.warp * 0.5).rem_euclid(1.0);
        v = (v + dv * l.warp * 0.5).rem_euclid(1.0);
    }
    let (x, y) = (u * l.across.max(1) as f32, v * l.down.max(1) as f32);
    let raw = match l.kind {
        0 => layered(u, v, l, false),
        1 => layered(u, v, l, true),
        2 => 1.0 - cells(u, v, l).0.min(1.0),
        3 => {
            let (a, b) = cells(u, v, l);
            ((b - a) * 3.0).clamp(0.0, 1.0)
        }
        4 => {
            let t = y.rem_euclid(1.0);
            1.0 - (t * 2.0 - 1.0).abs()
        }
        5 => {
            let rows = l.down.max(1) as i64;
            let row = (y.floor() as i64).rem_euclid(rows);
            let shift = if row % 2 == 1 { 0.5 } else { 0.0 };
            let bx = (x + shift).rem_euclid(1.0);
            let by = y.rem_euclid(1.0);
            let gap = (l.amount * 0.25).max(0.01);
            let (gx, gy) = (gap * l.across.max(1) as f32 / rows as f32, gap);
            if bx < gx || by < gy {
                0.0
            } else {
                0.7 + 0.3 * unit(((x + shift).floor() as i64).rem_euclid(l.across.max(1) as i64), row, l.seed)
            }
        }
        6 => {
            let w = (l.amount * 0.2).max(0.005);
            if x.rem_euclid(1.0) < w || y.rem_euclid(1.0) < w { 1.0 } else { 0.0 }
        }
        7 => {
            let d = ((x.rem_euclid(1.0) - 0.5).powi(2) + (y.rem_euclid(1.0) - 0.5).powi(2)).sqrt();
            let r = (l.amount * 0.7).clamp(0.02, 0.7);
            ((r - d) * 24.0 + 0.5).clamp(0.0, 1.0)
        }
        8 => {
            let t = (u * l.across as f32 + v * l.down as f32).rem_euclid(1.0);
            let half = l.amount.clamp(0.02, 0.98);
            if t < half { 1.0 } else { 0.0 }
        }
        9 => {
            if (x.floor() as i64 + y.floor() as i64).rem_euclid(2) == 0 {
                1.0
            } else {
                0.0
            }
        }
        _ => 1.0,
    };
    let shaped = ((raw - 0.5) * l.contrast + 0.5 + l.bright).clamp(0.0, 1.0);
    if l.invert { 1.0 - shaped } else { shaped }
}

fn blend(mode: u8, under: f32, over: f32) -> f32 {
    match mode {
        1 => under * over,
        2 => under + over,
        3 => 1.0 - (1.0 - under) * (1.0 - over),
        4 => {
            if under < 0.5 {
                2.0 * under * over
            } else {
                1.0 - 2.0 * (1.0 - under) * (1.0 - over)
            }
        }
        5 => under - over,
        6 => (under - over).abs(),
        _ => over,
    }
    .clamp(0.0, 1.0)
}

pub fn render(mix: &Mix, size: usize) -> Vec<u8> {
    let mut out = vec![0u8; size * size * 4];
    out.par_chunks_mut(size * 4).enumerate().for_each(|(y, row)| {
        for x in 0..size {
            let (u, v) = ((x as f32 + 0.5) / size as f32, (y as f32 + 0.5) / size as f32);
            let mut c = [0.5f32; 3];
            for l in mix.layers.iter().filter(|l| l.on) {
                let t = value(l, u, v);
                let top: [f32; 3] = if l.cover {
                    std::array::from_fn(|k| l.high[k] as f32 / 255.0)
                } else {
                    std::array::from_fn(|k| lerp(l.low[k] as f32, l.high[k] as f32, t) / 255.0)
                };
                let alpha = l.opacity.clamp(0.0, 1.0) * if l.cover { t } else { 1.0 };
                for k in 0..3 {
                    c[k] = lerp(c[k], blend(l.blend, c[k], top[k]), alpha);
                }
            }
            for k in 0..3 {
                row[x * 4 + k] = (c[k] * 255.0).round() as u8;
            }
            row[x * 4 + 3] = 255;
        }
    });
    out
}

pub fn normal_map(rgba: &[u8], size: usize, strength: f32) -> Vec<u8> {
    let height = |x: i64, y: i64| {
        let i = (y.rem_euclid(size as i64) as usize * size + x.rem_euclid(size as i64) as usize) * 4;
        (0.2126 * rgba[i] as f32 + 0.7152 * rgba[i + 1] as f32 + 0.0722 * rgba[i + 2] as f32) / 255.0
    };
    let mut out = vec![255u8; size * size * 4];
    let k = strength * size as f32 / 128.0;
    for y in 0..size as i64 {
        for x in 0..size as i64 {
            let dx = (height(x + 1, y) - height(x - 1, y)) * k;
            let dy = (height(x, y + 1) - height(x, y - 1)) * k;
            let n = glam::Vec3::new(-dx, dy, 1.0).normalize();
            let i = (y as usize * size + x as usize) * 4;
            for (j, v) in [n.x, n.y, n.z].iter().enumerate() {
                out[i + j] = ((v * 0.5 + 0.5) * 255.0).round() as u8;
            }
        }
    }
    out
}

pub const STARTS: [&str; 6] = ["Blank", "Rock", "Brick wall", "Wooden planks", "Cracked earth", "Metal panels"];
pub fn start(which: usize) -> Mix {
    let l = |kind: u8, across: u32, down: u32, low: [u8; 3], high: [u8; 3]| Layer { kind, across, down, low, high, ..Layer::default() };
    let layers = match which {
        1 => vec![
            Layer { detail: 6, rough: 0.6, warp: 0.4, contrast: 1.3, ..l(1, 3, 3, [52, 48, 46], [164, 156, 146]) },
            Layer { blend: 1, opacity: 0.6, amount: 0.9, contrast: 1.6, warp: 0.5, ..l(3, 5, 5, [60, 54, 50], [255, 255, 255]) },
            Layer { blend: 4, opacity: 0.4, detail: 3, ..l(1, 24, 24, [90, 90, 90], [170, 170, 170]) },
        ],
        2 => vec![
            Layer { amount: 0.28, ..l(5, 4, 10, [188, 178, 164], [166, 78, 56]) },
            Layer { blend: 4, opacity: 0.5, detail: 5, rough: 0.65, ..l(1, 8, 8, [80, 80, 80], [180, 180, 180]) },
        ],
        3 => vec![
            Layer { amount: 0.06, ..l(5, 2, 8, [48, 30, 18], [156, 106, 62]) },
            Layer { blend: 4, opacity: 0.7, detail: 4, warp: 0.12, ..l(0, 2, 48, [78, 78, 78], [182, 182, 182]) },
        ],
        4 => vec![
            Layer { detail: 4, ..l(1, 4, 4, [128, 92, 58], [188, 148, 102]) },
            Layer {
                cover: true,
                invert: true,
                contrast: 2.4,
                bright: -0.35,
                amount: 0.95,
                warp: 0.25,
                ..l(3, 6, 6, [0, 0, 0], [58, 38, 24])
            },
        ],
        5 => vec![
            Layer { detail: 2, ..l(0, 2, 96, [128, 132, 138], [166, 170, 176]) },
            Layer { cover: true, amount: 0.1, ..l(6, 2, 2, [0, 0, 0], [58, 60, 66]) },
            Layer { cover: true, amount: 0.09, opacity: 0.9, ..l(7, 16, 16, [0, 0, 0], [200, 204, 210]) },
        ],
        _ => vec![Layer::default()],
    };
    Mix { layers, bump: 2.0 }
}

pub struct TexMix {
    mix: Mix,
    seen: Mix,
    last: Mix,
    undo: Vec<Mix>,
    redo: Vec<Mix>,
    rev: u64,
    sel: usize,
    size: usize,
    tiles: u8,
    normals: bool,
    shown: Option<(Mix, usize, bool, egui::TextureHandle)>,
    name: String,
}
pub fn new() -> Box<dyn Tab> {
    Box::new(TexMix::fresh())
}
impl TexMix {
    fn fresh() -> TexMix {
        let mix = start(1);
        TexMix {
            seen: mix.clone(),
            last: mix.clone(),
            mix,
            undo: vec![],
            redo: vec![],
            rev: 0,
            sel: 0,
            size: 512,
            tiles: 2,
            normals: false,
            shown: None,
            name: "texture".into(),
        }
    }
    fn file(&self, what: &str) -> String {
        let n: String = self.name.chars().filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-').collect();
        format!("{}{what}.png", if n.is_empty() { "texture".to_string() } else { n })
    }
    fn save_png(&self, normals: bool) {
        let base = render(&self.mix, self.size);
        let px = if normals { normal_map(&base, self.size, self.mix.bump) } else { base };
        match crate::project::png(self.size as u32, self.size as u32, &px, image::ExtendedColorType::Rgba8) {
            Ok(b) => {
                let name = self.file(if normals { "_normal" } else { "" });
                fd::save_bytes(
                    move || crate::tabs::fd::Dialog::new().set_title("Save the texture").add_filter("PNG", &["png"]).set_file_name(name),
                    b,
                )
            }
            Err(e) => notify(Level::Error, e.to_string()),
        }
    }
}
impl Tab for TexMix {
    fn undo_step(&mut self, redo: bool) -> bool {
        let (from, to) = if redo { (&mut self.redo, &mut self.undo) } else { (&mut self.undo, &mut self.redo) };
        if let Some(m) = from.pop() {
            to.push(std::mem::replace(&mut self.mix, m));
            self.last = self.mix.clone();
        }
        true
    }
    fn forge_files(&mut self, stem: &str, _cx: &mut TabCtx) -> Vec<crate::auto_export::ForgeFile> {
        if self.mix == TexMix::fresh().mix {
            return vec![];
        }
        let base = render(&self.mix, self.size);
        let mut out = vec![];
        if let Ok(b) = crate::project::png(self.size as u32, self.size as u32, &base, image::ExtendedColorType::Rgba8) {
            out.push(crate::auto_export::ForgeFile::new("textures", format!("{stem}.png"), b));
        }
        if self.normals
            && let Ok(b) = crate::project::png(
                self.size as u32,
                self.size as u32,
                &normal_map(&base, self.size, self.mix.bump),
                image::ExtendedColorType::Rgba8,
            )
        {
            out.push(crate::auto_export::ForgeFile::new("textures", format!("{stem}_normal.png"), b));
        }
        out
    }
    fn id(&self) -> &'static str {
        "texmix"
    }
    fn title(&self) -> &'static str {
        "BUILD"
    }
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        let ctx = ui.ctx().clone();
        self.sel = self.sel.min(self.mix.layers.len().saturating_sub(1));
        let (mut save, mut normals_out, mut library, mut back, mut forward) = (false, false, false, false, false);
        let (name, size, tiles, normals) = (&mut self.name, &mut self.size, &mut self.tiles, &mut self.normals);
        theme::top_bar(
            ui,
            "texmix",
            |ui| {
                ui.add(egui::TextEdit::singleline(name).desired_width(150.0).hint_text("name"));
                ui.label(RichText::new("Size").color(theme::BONE3));
                theme::segmented(
                    ui,
                    size,
                    &[(128usize, "128", "Pixel style"), (256, "256", ""), (512, "512", "Usual"), (1024, "1024", "Large")],
                );
                theme::segmented(ui, tiles, &[(1u8, "1×", "One tile"), (2, "2×2", "See that it repeats"), (4, "4×4", "From further away")]);
                ui.toggle_value(normals, "Normal map").on_hover_text("See the bumps made from brightness");
            },
            |ui| {
                if theme::primary_button(ui, "export", "Export", "A PNG of the texture, seamless in both directions").clicked() {
                    save = true;
                }
                if ui.button("Normal map…").on_hover_text("Bumps for 3D lighting, made from brightness").clicked() {
                    normals_out = true;
                }
                if ui.button("Send to Assets").clicked() {
                    library = true;
                }
            },
        );
        if !ctx.text_edit_focused() {
            if ctx.input_mut(|i| {
                i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z)
                    || i.consume_key(egui::Modifiers::COMMAND, egui::Key::Y)
            }) {
                forward = true;
            } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z)) {
                back = true;
            }
        }
        if back && let Some(m) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.mix, m));
            self.last = self.mix.clone();
        }
        if forward && let Some(m) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.mix, m));
            self.last = self.mix.clone();
        }
        if save {
            self.save_png(false);
        }
        if normals_out {
            self.save_png(true);
        }
        if library {
            let px = render(&self.mix, self.size);
            let name = self.file("").trim_end_matches(".png").to_string();
            cx.shared.add_texture(&name, self.size as u32, self.size as u32, px);
            notify(Level::Success, "Added to Assets");
        }
        let w = ui.available_width();
        egui::Panel::left("texmix_layers")
            .default_size((w * 0.18).clamp(200.0, 270.0))
            .size_range(180.0..=340.0)
            .frame(theme::card())
            .show(ui, |ui| {
                theme::fixed_panel(ui, |ui| {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        theme::section(ui, "Layers (top drawn last)");
                        let count = self.mix.layers.len();
                        let mut act: Option<(usize, u8)> = None;
                        for k in (0..count).rev() {
                            ui.horizontal(|ui| {
                                let l = &mut self.mix.layers[k];
                                ui.checkbox(&mut l.on, "");
                                let label =
                                    format!("{}  ·  {}", KINDS[l.kind as usize % KINDS.len()].0, BLENDS[l.blend as usize % BLENDS.len()]);
                                if ui
                                    .add(
                                        egui::Button::selectable(k == self.sel, label)
                                            .truncate()
                                            .min_size(vec2((ui.available_width() - 4.0).max(40.0), 24.0)),
                                    )
                                    .clicked()
                                {
                                    self.sel = k;
                                }
                            });
                        }
                        ui.menu_button("+ Add a layer", |ui| {
                            for (k, (n, tip)) in KINDS.iter().enumerate() {
                                if ui.button(*n).on_hover_text(*tip).clicked() {
                                    self.mix.layers.push(Layer {
                                        kind: k as u8,
                                        blend: if self.mix.layers.is_empty() { 0 } else { 4 },
                                        opacity: if self.mix.layers.is_empty() { 1.0 } else { 0.6 },
                                        across: 6,
                                        down: 6,
                                        seed: self.mix.layers.len() as u32 + 7,
                                        ..Layer::default()
                                    });
                                    self.sel = self.mix.layers.len() - 1;
                                    ui.close();
                                }
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add_enabled(self.sel + 1 < count, egui::Button::new("Up"))
                                .on_disabled_hover_text("Already at the top")
                                .clicked()
                            {
                                act = Some((self.sel, 0));
                            }
                            if ui
                                .add_enabled(self.sel > 0, egui::Button::new("Down"))
                                .on_disabled_hover_text("Already at the bottom")
                                .clicked()
                            {
                                act = Some((self.sel, 1));
                            }
                            if ui
                                .add_enabled(count > 0, egui::Button::new("Duplicate"))
                                .on_disabled_hover_text("There are no layers")
                                .clicked()
                            {
                                act = Some((self.sel, 2));
                            }
                            if ui
                                .add_enabled(count > 0, egui::Button::new("Delete"))
                                .on_disabled_hover_text("There are no layers")
                                .clicked()
                            {
                                act = Some((self.sel, 3));
                            }
                        });
                        if count > 0 && act.is_none() && theme::delete_here(ui) {
                            act = Some((self.sel, 3));
                        }
                        if let Some((k, what)) = act {
                            match what {
                                0 => {
                                    self.mix.layers.swap(k, k + 1);
                                    self.sel = k + 1;
                                }
                                1 => {
                                    self.mix.layers.swap(k, k - 1);
                                    self.sel = k - 1;
                                }
                                2 => {
                                    let c = self.mix.layers[k].clone();
                                    self.mix.layers.insert(k + 1, c);
                                    self.sel = k + 1;
                                }
                                _ => {
                                    self.mix.layers.remove(k);
                                    self.sel = k.saturating_sub(1);
                                }
                            }
                        }
                        theme::section(ui, "Start again from");
                        ui.horizontal_wrapped(|ui| {
                            for (k, n) in STARTS.iter().enumerate() {
                                if ui.button(*n).on_hover_text("Replaces the layers (Undo brings them back)").clicked() {
                                    self.mix = start(k);
                                    self.sel = 0;
                                }
                            }
                        });
                    });
                })
            });
        egui::Panel::right("texmix_props").default_size((w * 0.23).clamp(260.0, 330.0)).size_range(240.0..=420.0).frame(theme::card()).show(ui, |ui| theme::fixed_panel(ui, |ui| { egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let Some(l) = self.mix.layers.get_mut(self.sel) else { ui.label("Add a layer to begin"); return };
            ui.spacing_mut().slider_width = (ui.available_width() - 158.0).clamp(60.0, 170.0);
            theme::section(ui, "Pattern");
            egui::ComboBox::from_id_salt("texmix_kind").width(200.0).selected_text(KINDS[l.kind as usize % KINDS.len()].0).show_ui(ui, |ui| { for (k, (n, tip)) in KINDS.iter().enumerate() { ui.selectable_value(&mut l.kind, k as u8, *n).on_hover_text(*tip); } });
            ui.add(egui::Label::new(RichText::new(KINDS[l.kind as usize % KINDS.len()].1).small().color(theme::BONE3)).wrap());
            if l.kind != 10 { ui.add(theme::slider(&mut l.across, if l.kind == 8 { 0..=64 } else { 1..=64 }).text("Across")); ui.add(theme::slider(&mut l.down, if l.kind == 8 { 0..=96 } else { 1..=96 }).text("Down")); }
            if matches!(l.kind, 0..=3 | 5) { ui.horizontal(|ui| { ui.add(theme::drag_value(&mut l.seed).prefix("Variation ")); if ui.button("Shuffle").clicked() { l.seed = l.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223) % 100_000; } }); }
            if l.kind <= 1 { ui.add(theme::slider(&mut l.detail, 1..=7).text("Detail")); ui.add(theme::slider(&mut l.rough, 0.1..=1.0).text("Roughness")); }
            if let Some(label) = match l.kind { 2 | 3 => Some("Irregularity"), 5 => Some("Gap"), 6 => Some("Line width"), 7 => Some("Dot size"), 8 => Some("Band width"), _ => None } { ui.add(theme::slider(&mut l.amount, 0.0..=1.0).text(label)); }
            if l.kind != 10 { ui.add(theme::slider(&mut l.warp, 0.0..=1.0).text("Warp")).on_hover_text("Bend the pattern so it looks less regular"); ui.add(theme::slider(&mut l.contrast, 0.0..=4.0).text("Contrast")); ui.add(theme::slider(&mut l.bright, -1.0..=1.0).text("Lighten")); ui.checkbox(&mut l.invert, "Invert"); }
            theme::section(ui, "Colour");
            ui.checkbox(&mut l.cover, "Paint only where the pattern is").on_hover_text("On: one colour, showing through where the pattern is bright. Off: dark parts get the first colour, bright parts the second");
            ui.horizontal(|ui| { if !l.cover { ui.color_edit_button_srgb(&mut l.low); ui.label("dark"); } ui.color_edit_button_srgb(&mut l.high); ui.label(if l.cover { "paint" } else { "bright" }); });
            theme::section(ui, "Mixing with what is under it");
            ui.horizontal_wrapped(|ui| { for (k, n) in BLENDS.iter().enumerate() { ui.selectable_value(&mut l.blend, k as u8, *n); } });
            ui.add(theme::slider(&mut l.opacity, 0.0..=1.0).text("Strength"));
            theme::section(ui, "Bumps");
            ui.add(theme::slider(&mut self.mix.bump, 0.0..=8.0).text("Depth")).on_hover_text("How deep the normal map looks");
        }); }));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::INK0)).show(ui, |ui| {
            let busy = ctx.input(|i| i.pointer.any_down());
            let size = if busy { self.size.min(192) } else { self.size.min(768) };
            if self.shown.as_ref().is_none_or(|s| s.0 != self.mix || s.1 != size || s.2 != self.normals) {
                let base = render(&self.mix, size);
                let px = if self.normals { normal_map(&base, size, self.mix.bump) } else { base };
                let img = egui::ColorImage::from_rgba_unmultiplied([size, size], &px);
                self.shown =
                    Some((self.mix.clone(), size, self.normals, ctx.load_texture("texmix_view", img, egui::TextureOptions::LINEAR_REPEAT)));
            }
            let area = ui.max_rect().shrink(16.0);
            let side = area.width().min(area.height()).max(32.0);
            let r = Rect::from_center_size(area.center(), vec2(side, side));
            crate::wallpaper::exclude(r);
            if let Some(s) = &self.shown {
                ui.painter().image(
                    s.3.id(),
                    r,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(self.tiles as f32, self.tiles as f32)),
                    Color32::WHITE,
                );
            }
        });
        if !ctx.input(|i| i.pointer.any_down()) && self.mix != self.last {
            self.undo.push(std::mem::replace(&mut self.last, self.mix.clone()));
            if self.undo.len() > 100 {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
        if self.mix != self.seen {
            self.rev += 1;
            self.seen = self.mix.clone();
        }
    }
    fn help(&self) -> &'static str {
        "Stack layers of noise, cells, bricks, lines and colour; each mixes with what is under it\nEverything tiles seamlessly. Pick a layer to change its size, warp, colours and mixing\nStart from Rock, Brick wall and others, or Blank\nSave PNG, save a normal map for 3D lighting, or send it to Assets"
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        if self.mix == start(1) { vec![] } else { vec![("texmix.json".to_string(), serde_json::to_vec(&self.mix).unwrap_or_default())] }
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let rev = self.rev + 1;
        *self = TexMix { rev, ..TexMix::fresh() };
        if let Some(m) = e.get("texmix.json").and_then(|b| crate::project::parse::<Mix>(b)) {
            self.mix = m;
            self.seen = self.mix.clone();
            self.last = self.mix.clone();
        }
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool {
        let rev = self.rev + 1;
        *self = TexMix { rev, ..TexMix::fresh() };
        true
    }
    fn revision(&self) -> Option<u64> {
        Some(self.rev)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/tabs/texmix/tests.rs"]
mod tests;
