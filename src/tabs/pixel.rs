//! Pixel: pixel art and sprite animation. Layers, frames with onion skin, palettes, mirror drawing; exports PNG, sprite sheets, GIF.
use crate::{tabs::{fd, notify, Level, Tab, TabCtx}, texgen::animenc, theme};
use eframe::egui::{self, pos2, vec2, Color32, Rect, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)] #[serde(default)]
struct Meta { w: u32, h: u32, /** name, visible; first is the bottom one */ layers: Vec<(String, bool)>, /** time each frame shows, milliseconds */ ms: Vec<u32>, palette: Vec<[u8; 4]> }
impl Default for Meta { fn default() -> Self { Meta { w: 32, h: 32, layers: vec![("Layer 1".into(), true)], ms: vec![100], palette: PALETTES[0].1.iter().map(|c| [c[0], c[1], c[2], 255]).collect() } } }
const PALETTES: [(&str, &[[u8; 3]]); 3] = [
    ("PICO-8", &[[0, 0, 0], [29, 43, 83], [126, 37, 83], [0, 135, 81], [171, 82, 54], [95, 87, 79], [194, 195, 199], [255, 241, 232], [255, 0, 77], [255, 163, 0], [255, 236, 39], [0, 228, 54], [41, 173, 255], [131, 118, 156], [255, 119, 168], [255, 204, 170]]),
    ("Game Boy", &[[15, 56, 15], [48, 98, 48], [139, 172, 15], [155, 188, 15]]),
    ("Greys", &[[0, 0, 0], [36, 36, 36], [73, 73, 73], [109, 109, 109], [146, 146, 146], [182, 182, 182], [219, 219, 219], [255, 255, 255]]),
];
#[derive(Clone, Copy, PartialEq)] enum Tool { Pencil, Eraser, Fill, Line, Rect, Pick }
const TOOLS: [(Tool, &str, &str); 6] = [(Tool::Pencil, "Pencil", "B"), (Tool::Eraser, "Eraser", "E"), (Tool::Fill, "Fill", "G"), (Tool::Line, "Line", "L"), (Tool::Rect, "Box", "U"), (Tool::Pick, "Picker", "I")];

pub struct Pixel {
    meta: Meta, /** [frame][layer] RGBA */ cels: Vec<Vec<Vec<u8>>>, rev: u64, frame: usize, layer: usize, tool: Tool, color: [u8; 4], zoom: f32, pan: Vec2, mirror: bool, onion: bool,
    play_at: Option<f64>, undo: Vec<(usize, usize, Vec<u8>)>, redo: Vec<(usize, usize, Vec<u8>)>, tex: Option<(egui::TextureHandle, (u64, usize, bool))>,
    last: Option<(i32, i32)>, shape: Option<((i32, i32), Vec<u8>)>, scale: u32, new_size: (u32, u32), todo: Vec<&'static str>,
}
pub fn new() -> Box<dyn Tab> { Box::new(Pixel::fresh()) }
fn blank(w: u32, h: u32) -> Vec<u8> { vec![0; (w * h * 4) as usize] }
pub fn upscale(px: &[u8], w: u32, h: u32, s: u32) -> Vec<u8> { let mut o = Vec::with_capacity((w * h * s * s * 4) as usize); for y in 0..h * s { for x in 0..w * s { let i = (((y / s) * w + x / s) * 4) as usize; o.extend_from_slice(&px[i..i + 4]); } } o }
impl Pixel {
    fn fresh() -> Pixel { let meta = Meta::default(); Pixel { cels: vec![vec![blank(meta.w, meta.h)]], meta, rev: 0, frame: 0, layer: 0, tool: Tool::Pencil, color: [255, 241, 232, 255], zoom: 12.0, pan: Vec2::ZERO, mirror: false, onion: true, play_at: None, undo: vec![], redo: vec![], tex: None, last: None, shape: None, scale: 4, new_size: (32, 32), todo: vec![] } }
    fn touch(&mut self) { self.rev += 1; }
    fn cel(&mut self) -> &mut Vec<u8> { &mut self.cels[self.frame][self.layer] }
    fn checkpoint(&mut self) { let c = self.cels[self.frame][self.layer].clone(); self.undo.push((self.frame, self.layer, c)); if self.undo.len() > 80 { self.undo.remove(0); } self.redo.clear(); }
    fn step(&mut self, back: bool) { let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) }; let Some((f, l, px)) = from.pop() else { return }; if f >= self.cels.len() || l >= self.cels[f].len() || px.len() != self.cels[f][l].len() { return; } to.push((f, l, std::mem::replace(&mut self.cels[f][l], px))); self.frame = f; self.layer = l; self.touch(); }
    fn plot(&mut self, x: i32, y: i32, c: [u8; 4]) { let (w, h, m) = (self.meta.w as i32, self.meta.h as i32, self.mirror); let cel = self.cel(); for x in if m { vec![x, w - 1 - x] } else { vec![x] } { if x >= 0 && y >= 0 && x < w && y < h { let i = ((y * w + x) * 4) as usize; cel[i..i + 4].copy_from_slice(&c); } } }
    fn line(&mut self, a: (i32, i32), b: (i32, i32), c: [u8; 4]) { let (dx, dy) = ((b.0 - a.0).abs(), -(b.1 - a.1).abs()); let (sx, sy) = (if a.0 < b.0 { 1 } else { -1 }, if a.1 < b.1 { 1 } else { -1 }); let (mut x, mut y, mut e) = (a.0, a.1, dx + dy); loop { self.plot(x, y, c); if (x, y) == b { break; } let e2 = 2 * e; if e2 >= dy { e += dy; x += sx; } if e2 <= dx { e += dx; y += sy; } } }
    fn fill(&mut self, x: i32, y: i32, c: [u8; 4]) { let (w, h) = (self.meta.w as i32, self.meta.h as i32); if x < 0 || y < 0 || x >= w || y >= h { return; } let cel = self.cel(); let at = |x: i32, y: i32| ((y * w + x) * 4) as usize; let old: [u8; 4] = cel[at(x, y)..at(x, y) + 4].try_into().unwrap_or([0; 4]); if old == c { return; }
        let mut stack = vec![(x, y)]; while let Some((x, y)) = stack.pop() { if x < 0 || y < 0 || x >= w || y >= h || cel[at(x, y)..at(x, y) + 4] != old { continue; } cel[at(x, y)..at(x, y) + 4].copy_from_slice(&c); stack.extend([(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]); } }
    /// Every visible layer of a frame, flattened.
    fn compose(&self, f: usize) -> Vec<u8> { let mut o = blank(self.meta.w, self.meta.h); for (l, cel) in self.cels[f].iter().enumerate() { if !self.meta.layers.get(l).is_some_and(|x| x.1) { continue; } for (d, s) in o.chunks_exact_mut(4).zip(cel.chunks_exact(4)) { let a = s[3] as u32; if a == 255 { d.copy_from_slice(s); } else if a > 0 { let da = d[3] as u32; let oa = a + da * (255 - a) / 255; for k in 0..3 { d[k] = ((s[k] as u32 * a + d[k] as u32 * da * (255 - a) / 255) / oa.max(1)) as u8; } d[3] = oa as u8; } } } o }
    fn resize_doc(&mut self, w: u32, h: u32, frames: Vec<Vec<Vec<u8>>>) { self.meta.w = w; self.meta.h = h; self.meta.layers.truncate(frames[0].len().max(1)); while self.meta.layers.len() < frames[0].len() { self.meta.layers.push((format!("Layer {}", self.meta.layers.len() + 1), true)); } self.meta.ms.resize(frames.len(), 100); self.cels = frames; self.frame = 0; self.layer = 0; self.undo.clear(); self.redo.clear(); self.new_size = (w, h); self.touch(); }
    fn sheet(&self) -> (u32, u32, Vec<u8>, String) { let (w, h, n, s) = (self.meta.w, self.meta.h, self.cels.len() as u32, self.scale.max(1)); let mut o = vec![0u8; (w * n * h * 4) as usize]; for f in 0..n { let px = self.compose(f as usize); for y in 0..h { let (a, b) = (((y * w * n + f * w) * 4) as usize, ((y * w) * 4) as usize); o[a..a + (w * 4) as usize].copy_from_slice(&px[b..b + (w * 4) as usize]); } }
        let frames: Vec<serde_json::Value> = (0..n).map(|f| serde_json::json!({ "x": f * w * s, "y": 0, "w": w * s, "h": h * s, "ms": self.meta.ms.get(f as usize).copied().unwrap_or(100) })).collect();
        (w * n * s, h * s, upscale(&o, w * n, h, s), serde_json::to_string_pretty(&serde_json::json!({ "frames": frames })).unwrap_or_default()) }
    fn run(&mut self, what: &str) {
        let (w, h) = (self.meta.w, self.meta.h);
        match what {
            "undo" => self.step(true), "redo" => self.step(false),
            "frame" => { let c = self.cels[self.frame].clone(); self.cels.insert(self.frame + 1, c); let ms = self.meta.ms.get(self.frame).copied().unwrap_or(100); self.meta.ms.insert((self.frame + 1).min(self.meta.ms.len()), ms); self.frame += 1; self.undo.clear(); self.redo.clear(); self.touch(); }
            "blank" => { let n = self.meta.layers.len(); self.cels.insert(self.frame + 1, vec![blank(w, h); n]); self.meta.ms.insert((self.frame + 1).min(self.meta.ms.len()), 100); self.frame += 1; self.undo.clear(); self.redo.clear(); self.touch(); }
            "delframe" if self.cels.len() > 1 => { self.cels.remove(self.frame); if self.frame < self.meta.ms.len() { self.meta.ms.remove(self.frame); } self.frame = self.frame.min(self.cels.len() - 1); self.undo.clear(); self.redo.clear(); self.touch(); }
            "layer" => { self.meta.layers.push((format!("Layer {}", self.meta.layers.len() + 1), true)); for f in &mut self.cels { f.push(blank(w, h)); } self.layer = self.meta.layers.len() - 1; self.undo.clear(); self.redo.clear(); self.touch(); }
            "dellayer" if self.meta.layers.len() > 1 => { self.meta.layers.remove(self.layer); for f in &mut self.cels { f.remove(self.layer); } self.layer = self.layer.min(self.meta.layers.len() - 1); self.undo.clear(); self.redo.clear(); self.touch(); }
            "raise" if self.layer + 1 < self.meta.layers.len() => { self.meta.layers.swap(self.layer, self.layer + 1); for f in &mut self.cels { f.swap(self.layer, self.layer + 1); } self.layer += 1; self.undo.clear(); self.redo.clear(); self.touch(); }
            "lower" if self.layer > 0 => { self.meta.layers.swap(self.layer, self.layer - 1); for f in &mut self.cels { f.swap(self.layer, self.layer - 1); } self.layer -= 1; self.undo.clear(); self.redo.clear(); self.touch(); }
            "new" => { let (w, h) = (self.new_size.0.clamp(1, 1024), self.new_size.1.clamp(1, 1024)); self.resize_doc(w, h, vec![vec![blank(w, h)]]); self.meta.layers = vec![("Layer 1".into(), true)]; }
            "png" => { let s = self.scale.max(1); match crate::project::png(w * s, h * s, &upscale(&self.compose(self.frame), w, h, s), image::ExtendedColorType::Rgba8) { Ok(b) => fd::save_bytes(|| rfd::FileDialog::new().set_title("Export this frame").add_filter("PNG", &["png"]).set_file_name("sprite.png"), b), Err(e) => notify(Level::Error, e.to_string()) } }
            "sheet" => { let (sw, sh, px, json) = self.sheet(); fd::save_into(|| rfd::FileDialog::new().set_title("Folder for the sprite sheet (sheet.png + sheet.json)"), move |dir| { let b = crate::project::png(sw, sh, &px, image::ExtendedColorType::Rgba8).map_err(|e| e.to_string())?; std::fs::write(dir.join("sheet.png"), b).map_err(|e| e.to_string())?; std::fs::write(dir.join("sheet.json"), json).map_err(|e| e.to_string())?; Ok(format!("Saved sheet.png and sheet.json to {}", dir.display())) }); }
            "gif" => { let s = self.scale.max(1); let clip = animenc::Clip { w: w * s, h: h * s, frames: (0..self.cels.len()).map(|f| upscale(&self.compose(f), w, h, s)).collect(), delays_ms: (0..self.cels.len()).map(|f| self.meta.ms.get(f).copied().unwrap_or(100) as f32).collect() }; match animenc::gif_opts(&clip, false) { Ok(b) => fd::save_bytes(|| rfd::FileDialog::new().set_title("Export the animation").add_filter("GIF", &["gif"]).set_file_name("sprite.gif"), b), Err(e) => notify(Level::Error, e.to_string()) } }
            "import" => fd::pick("pixel_png", || rfd::FileDialog::new().set_title("Open a picture as a new sprite").add_filter("Images", &["png", "jpg", "jpeg", "webp", "gif"])),
            _ => {}
        }
    }
    fn open_image(&mut self, p: &std::path::Path) -> bool { match std::fs::read(p).ok().and_then(|b| crate::project::decode_rgba(&b)) { Some((w, h, px)) if w <= 1024 && h <= 1024 => { self.resize_doc(w, h, vec![vec![px]]); self.meta.layers = vec![("Layer 1".into(), true)]; self.zoom = (480.0 / w.max(h) as f32).clamp(1.0, 32.0).floor(); true } Some(_) => { notify(Level::Warn, "That picture is larger than 1024 px; Pixel is for small sprites"); true } None => false } }
}
impl Tab for Pixel {
    fn id(&self) -> &'static str { "pixel" }
    fn title(&self) -> &'static str { "PIXEL" }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        if let Some(p) = fd::take("pixel_png") { self.open_image(&p); }
        let ctx = ui.ctx().clone(); self.frame = self.frame.min(self.cels.len() - 1); self.layer = self.layer.min(self.meta.layers.len() - 1);
        if ctx.memory(|m| m.focused().is_none()) { ctx.input_mut(|i| { use egui::{Key, Modifiers};
            if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || i.consume_key(Modifiers::COMMAND, Key::Y) { self.todo.push("redo"); } else if i.consume_key(Modifiers::COMMAND, Key::Z) { self.todo.push("undo"); }
            for (t, _, k) in TOOLS { if Key::from_name(k).is_some_and(|k| i.modifiers.is_none() && i.key_pressed(k)) { self.tool = t; } }
            if i.key_pressed(Key::ArrowRight) { self.frame = (self.frame + 1) % self.cels.len(); } if i.key_pressed(Key::ArrowLeft) { self.frame = (self.frame + self.cels.len() - 1) % self.cels.len(); } if i.key_pressed(Key::Space) { self.play_at = if self.play_at.is_some() { None } else { Some(i.time) }; } }); }
        if let Some(t) = self.play_at { let now = ctx.input(|i| i.time); let ms = self.meta.ms.get(self.frame).copied().unwrap_or(100).max(10) as f64 / 1000.0; if now - t >= ms { self.frame = (self.frame + 1) % self.cels.len(); self.play_at = Some(now); } ctx.request_repaint_after(std::time::Duration::from_millis(15)); }
        egui::Panel::top("pixel_top").frame(theme::bar_card()).show(ui, |ui| { ui.horizontal_wrapped(|ui| {
            for (t, name, key) in TOOLS { if ui.selectable_label(self.tool == t, name).on_hover_text(format!("{key}. The right mouse button erases")).clicked() { self.tool = t; } }
            ui.separator(); ui.color_edit_button_srgba_unmultiplied(&mut self.color).on_hover_text("Drawing colour"); ui.checkbox(&mut self.mirror, "Mirror").on_hover_text("Draw the same on the other half"); ui.checkbox(&mut self.onion, "Onion skin").on_hover_text("Show the previous frame faintly");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.menu_button("File", |ui| { for (l, id) in [("Open a picture…", "import"), ("Export this frame (PNG)…", "png"), ("Export sprite sheet…", "sheet"), ("Export animation (GIF)…", "gif")] { if ui.button(l).clicked() { self.todo.push(id); ui.close(); } }
                    ui.separator(); ui.horizontal(|ui| { ui.label("Export size"); for s in [1, 2, 4, 8] { ui.selectable_value(&mut self.scale, s, format!("{s}x")); } });
                    ui.separator(); ui.horizontal(|ui| { ui.add(theme::drag_value(&mut self.new_size.0).range(1..=1024)); ui.label("x"); ui.add(theme::drag_value(&mut self.new_size.1).range(1..=1024)); if ui.button("New sprite").on_hover_text("Starts over at this size").clicked() { self.todo.push("new"); ui.close(); } }); });
                if ui.button("Redo").clicked() { self.todo.push("redo"); } if ui.button("Undo").clicked() { self.todo.push("undo"); }
                ui.label(egui::RichText::new(format!("{} x {}   {:.0}x", self.meta.w, self.meta.h, self.zoom)).color(theme::BONE3));
            });
        }); });
        egui::Panel::right("pixel_right").default_size(200.0).size_range(170.0..=320.0).frame(theme::card()).show(ui, |ui| theme::fixed_panel(ui, |ui| {
            let head = |ui: &mut egui::Ui, t: &str| { ui.label(egui::RichText::new(t).font(egui::FontId::new(13.0, theme::semibold())).color(theme::BONE)); };
            head(ui, "Palette");
            egui::ComboBox::from_id_salt("pixel_pal").width(ui.available_width() - 8.0).selected_text("Load a palette").show_ui(ui, |ui| { for (n, cols) in PALETTES { if ui.selectable_label(false, n).clicked() { self.meta.palette = cols.iter().map(|c| [c[0], c[1], c[2], 255]).collect(); self.touch(); } } });
            let mut drop = None; ui.horizontal_wrapped(|ui| { ui.spacing_mut().item_spacing = vec2(3.0, 3.0); for (k, c) in self.meta.palette.iter().enumerate() { let (r, resp) = ui.allocate_exact_size(vec2(20.0, 20.0), egui::Sense::click()); ui.painter().rect_filled(r, 3.0, Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])); if *c == self.color { ui.painter().rect_stroke(r, 3.0, egui::Stroke::new(1.5, theme::BONE), egui::StrokeKind::Outside); } if resp.clicked() { self.color = *c; } if resp.secondary_clicked() { drop = Some(k); } }
                if ui.small_button("+").on_hover_text("Add the drawing colour. Right-click a colour to remove it").clicked() && !self.meta.palette.contains(&self.color) { self.meta.palette.push(self.color); self.rev += 1; } });
            if let Some(k) = drop { self.meta.palette.remove(k); self.touch(); }
            ui.add_space(10.0); head(ui, "Layers");
            ui.horizontal_wrapped(|ui| { for (l, id, tip) in [("+", "layer", "New layer on top"), ("Delete", "dellayer", "Remove the selected layer"), ("Up", "raise", "Move the layer up"), ("Down", "lower", "Move the layer down")] { if ui.button(l).on_hover_text(tip).clicked() { self.todo.push(id); } } });
            let mut changed = false; for l in (0..self.meta.layers.len()).rev() { ui.horizontal(|ui| { changed |= ui.checkbox(&mut self.meta.layers[l].1, "").on_hover_text("Visible").changed(); if l == self.layer { changed |= ui.add(egui::TextEdit::singleline(&mut self.meta.layers[l].0).desired_width(f32::INFINITY)).changed(); } else if ui.selectable_label(false, &self.meta.layers[l].0).clicked() { self.layer = l; } }); }
            if changed { self.touch(); }
        }));
        egui::Panel::bottom("pixel_frames").frame(theme::bar_card()).show(ui, |ui| { ui.horizontal_wrapped(|ui| {
            if ui.button(if self.play_at.is_some() { "Stop" } else { "Play" }).on_hover_text("Space").clicked() { self.play_at = if self.play_at.is_some() { None } else { Some(ui.input(|i| i.time)) }; }
            for f in 0..self.cels.len() { if ui.selectable_label(f == self.frame, format!("{}", f + 1)).clicked() { self.frame = f; } }
            for (l, id, tip) in [("+ Copy", "frame", "New frame, a copy of this one"), ("+ Empty", "blank", "New empty frame"), ("Delete", "delframe", "Remove this frame")] { if ui.button(l).on_hover_text(tip).clicked() { self.todo.push(id); } }
            ui.separator(); self.meta.ms.resize(self.cels.len(), 100); let before = self.meta.ms[self.frame]; ui.add(theme::drag_value(&mut self.meta.ms[self.frame]).range(10..=5000).suffix(" ms")).on_hover_text("How long this frame shows"); if self.meta.ms[self.frame] != before { self.rev += 1; }
        }); });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::INK0)).show(ui, |ui| {
            let (rect, resp) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag()); let p = ui.painter_at(rect); let (w, h) = (self.meta.w as f32, self.meta.h as f32);
            if resp.hovered() { let s = ui.input(|i| i.smooth_scroll_delta.y); if s != 0.0 { self.zoom = (self.zoom * (1.0 + s * 0.004)).clamp(1.0, 64.0); } }
            if ui.input(|i| i.pointer.middle_down()) && resp.hovered() { self.pan += ui.input(|i| i.pointer.delta()); }
            let z = self.zoom; let area = Rect::from_center_size(rect.center() + self.pan, vec2(w, h) * z);
            let cs = (z * 4.0).max(8.0); let mut y = area.top(); let mut row = 0; while y < area.bottom() { let mut x = area.left(); let mut col = row; while x < area.right() { p.rect_filled(Rect::from_min_max(pos2(x, y), pos2((x + cs).min(area.right()), (y + cs).min(area.bottom()))), 0.0, if col % 2 == 0 { Color32::from_gray(52) } else { Color32::from_gray(66) }); x += cs; col += 1; } y += cs; row += 1; }
            let key = (self.rev, self.frame, self.onion);
            if self.tex.as_ref().is_none_or(|t| t.1 != key) {
                let mut px = self.compose(self.frame);
                if self.onion && self.play_at.is_none() && self.cels.len() > 1 { let prev = self.compose((self.frame + self.cels.len() - 1) % self.cels.len()); for (d, s) in px.chunks_exact_mut(4).zip(prev.chunks_exact(4)) { if d[3] == 0 && s[3] > 0 { d.copy_from_slice(&[s[0], s[1] / 2, (s[2] as u16 + 255) as u8 / 2 + 60, 70]); } } }
                let img = egui::ColorImage::from_rgba_unmultiplied([self.meta.w as usize, self.meta.h as usize], &px);
                match &mut self.tex { Some(t) => { t.0.set(img, egui::TextureOptions::NEAREST); t.1 = key; } None => self.tex = Some((ctx.load_texture("pixel_canvas", img, egui::TextureOptions::NEAREST), key)) }
            }
            if let Some(t) = &self.tex { p.image(t.0.id(), area, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE); }
            if z >= 8.0 && w + h <= 256.0 { let g = egui::Stroke::new(1.0, Color32::from_black_alpha(46)); for x in 1..self.meta.w { let px = area.left() + x as f32 * z; p.line_segment([pos2(px, area.top()), pos2(px, area.bottom())], g); } for y in 1..self.meta.h { let py = area.top() + y as f32 * z; p.line_segment([pos2(area.left(), py), pos2(area.right(), py)], g); } }
            p.rect_stroke(area, 0.0, egui::Stroke::new(1.0, theme::LINE), egui::StrokeKind::Outside);
            let Some(pos) = resp.interact_pointer_pos().or_else(|| resp.hover_pos()) else { return }; let at = (((pos.x - area.left()) / z).floor() as i32, ((pos.y - area.top()) / z).floor() as i32);
            let (down, pressed, released, second) = ui.input(|i| (i.pointer.primary_down() || i.pointer.secondary_down(), i.pointer.primary_pressed() || i.pointer.secondary_pressed(), i.pointer.any_released(), i.pointer.secondary_down()));
            let ink = if second || self.tool == Tool::Eraser { [0, 0, 0, 0] } else { self.color };
            if pressed && resp.hovered() { match self.tool {
                Tool::Pick => { let px = self.compose(self.frame); if at.0 >= 0 && at.1 >= 0 && at.0 < self.meta.w as i32 && at.1 < self.meta.h as i32 { let i = ((at.1 * self.meta.w as i32 + at.0) * 4) as usize; if px[i + 3] > 0 { self.color = [px[i], px[i + 1], px[i + 2], px[i + 3]]; } } }
                Tool::Fill => { self.checkpoint(); self.fill(at.0, at.1, ink); self.touch(); }
                Tool::Line | Tool::Rect => { self.checkpoint(); self.shape = Some((at, self.cels[self.frame][self.layer].clone())); }
                _ => { self.checkpoint(); self.plot(at.0, at.1, ink); self.last = Some(at); self.touch(); } } }
            else if down && resp.dragged() { match (&self.shape, self.last) {
                (Some((from, base)), _) => { let (from, base) = (*from, base.clone()); *self.cel() = base; if self.tool == Tool::Line { self.line(from, at, ink); } else { for (a, b) in [((from.0, from.1), (at.0, from.1)), ((at.0, from.1), (at.0, at.1)), ((at.0, at.1), (from.0, at.1)), ((from.0, at.1), (from.0, from.1))] { self.line(a, b, ink); } } self.touch(); }
                (None, Some(l)) if l != at => { self.line(l, at, ink); self.last = Some(at); self.touch(); } _ => {} } }
            if released { self.last = None; self.shape = None; }
        });
        for t in std::mem::take(&mut self.todo) { self.run(t); }
    }
    fn help(&self) -> &'static str { "B pencil, E eraser, G fill, L line, U box, I colour picker; the right mouse button erases with any tool\nScroll - zoom      Middle mouse drag - move the view\nCtrl+Z / Ctrl+Shift+Z - undo / redo (per stroke)\nLeft / Right - previous / next frame      Space - play\nMirror draws both halves at once; Onion skin shows the previous frame in blue\nFile: open a picture, export the frame, a sprite sheet with frame data, or a GIF, at 1x to 8x" }
    fn open_path(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool { if p.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "png" | "gif" | "webp")) { self.open_image(p) } else { false } }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        if self.meta == Meta::default() && self.cels.iter().flatten().all(|c| c.iter().all(|v| *v == 0)) { return vec![]; }
        let mut out = vec![("pixel.json".to_string(), serde_json::to_vec(&self.meta).unwrap_or_default())];
        for (f, layers) in self.cels.iter().enumerate() { for (l, px) in layers.iter().enumerate() { if let Ok(b) = crate::project::png(self.meta.w, self.meta.h, px, image::ExtendedColorType::Rgba8) { out.push((format!("c/{f}_{l}.png"), b)); } } }
        out
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let rev = self.rev + 1; *self = Pixel { rev, ..Pixel::fresh() }; let Some(meta) = e.get("pixel.json").and_then(|b| crate::project::parse::<Meta>(b)) else { return };
        if meta.w == 0 || meta.h == 0 || meta.w > 1024 || meta.h > 1024 || meta.layers.is_empty() { return; } let frames = meta.ms.len().max(1);
        self.cels = (0..frames).map(|f| (0..meta.layers.len()).map(|l| e.get(&format!("c/{f}_{l}.png")).and_then(|b| crate::project::decode_rgba(b)).filter(|d| d.0 == meta.w && d.1 == meta.h).map_or_else(|| blank(meta.w, meta.h), |d| d.2)).collect()).collect();
        self.new_size = (meta.w, meta.h); self.meta = meta;
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool { let rev = self.rev + 1; *self = Pixel { rev, ..Pixel::fresh() }; true }
    fn revision(&self) -> Option<u64> { Some(self.rev) }
    fn commands(&self) -> Vec<(String, String)> { [("Export frame as PNG", "png"), ("Export sprite sheet", "sheet"), ("Export animation as GIF", "gif"), ("New frame (copy)", "frame"), ("New layer", "layer")].iter().map(|(l, i)| (l.to_string(), i.to_string())).collect() }
    fn run_command(&mut self, id: &str) { if let Some(t) = ["png", "sheet", "gif", "frame", "layer"].iter().find(|t| **t == id) { self.todo.push(t); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn drawing_layers_frames_and_sheet() {
        let mut p = Pixel::fresh(); p.new_size = (8, 4); p.run("new"); let red = [255, 0, 0, 255];
        p.mirror = true; p.checkpoint(); p.line((0, 0), (2, 2), red); let px = |p: &Pixel, x: usize, y: usize| -> [u8; 4] { let i = (y * 8 + x) * 4; p.compose(p.frame)[i..i + 4].try_into().unwrap() };
        assert_eq!(px(&p, 1, 1), red); assert_eq!(px(&p, 6, 1), red); assert_eq!(px(&p, 3, 1), [0; 4]);
        p.mirror = false; p.checkpoint(); p.fill(4, 0, [0, 0, 255, 255]); assert_eq!(px(&p, 4, 3), [0, 0, 255, 255]); assert_eq!(px(&p, 0, 3), [0, 0, 255, 255]); p.step(true); assert_eq!(px(&p, 4, 3), [0; 4]); p.step(false); assert_eq!(px(&p, 4, 3), [0, 0, 255, 255]);
        p.run("layer"); p.plot(1, 1, [0, 255, 0, 255]); assert_eq!(px(&p, 1, 1), [0, 255, 0, 255]); p.meta.layers[1].1 = false; assert_eq!(px(&p, 1, 1), red);
        p.run("frame"); p.run("blank"); assert_eq!((p.cels.len(), p.meta.ms.len(), p.frame), (3, 3, 2)); p.scale = 2; let (w, h, sheet, json) = p.sheet(); assert_eq!((w, h, sheet.len()), (48, 8, 48 * 8 * 4)); assert!(json.contains("\"x\": 32"));
        assert_eq!(upscale(&[1, 2, 3, 4], 1, 1, 2), vec![1, 2, 3, 4, 1, 2, 3, 4, 1, 2, 3, 4, 1, 2, 3, 4]); p.run("delframe"); p.run("dellayer"); assert_eq!((p.cels.len(), p.cels[0].len()), (2, 1));
    }
}
