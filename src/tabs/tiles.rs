//! Tiles: 2D tile maps, in the style of Tiled or LDtk. Tilesets come from PNG sheets; maps have layers; paint with a brush (one
//! tile or a stamp of several), erase, fill, draw rectangles, pick. Tiles can be marked solid for collisions. Exports a PNG of the
//! map, JSON, CSV per layer, or a Godot scene with TileMapLayer nodes and a TileSet.
use crate::{tabs::{fd, notify, Level, Tab, TabCtx}, theme};
use eframe::egui::{self, pos2, vec2, Color32, Pos2, Rect, Stroke, Vec2};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::Arc};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)] #[serde(default)]
struct Tileset { name: String, w: u32, h: u32, tile: u32, spacing: u32, solid: Vec<u32> }
impl Default for Tileset { fn default() -> Self { Tileset { name: "Tiles".into(), w: 0, h: 0, tile: 16, spacing: 0, solid: vec![] } } }
impl Tileset {
    fn cols(&self) -> u32 { ((self.w + self.spacing) / (self.tile + self.spacing).max(1)).max(1) }
    fn rows(&self) -> u32 { ((self.h + self.spacing) / (self.tile + self.spacing).max(1)).max(1) }
    /// Pixel rectangle of tile `i` in the sheet.
    fn src(&self, i: u32) -> (u32, u32) { let c = self.cols(); ((i % c) * (self.tile + self.spacing), (i / c) * (self.tile + self.spacing)) }
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)] #[serde(default)]
struct Layer { name: String, visible: bool, opacity: f32, /** -1 empty, else tileset << 16 | tile */ cells: Vec<i32> }
impl Default for Layer { fn default() -> Self { Layer { name: "Ground".into(), visible: true, opacity: 1.0, cells: vec![] } } }
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)] #[serde(default)]
struct Map { w: u32, h: u32, sets: Vec<Tileset>, layers: Vec<Layer> }
impl Default for Map { fn default() -> Self { Map { w: 40, h: 24, sets: vec![], layers: vec![Layer { cells: vec![-1; 40 * 24], ..Layer::default() }] } } }
impl Map {
    fn tile(&self) -> u32 { self.sets.first().map_or(16, |s| s.tile) }
    fn get(&self, l: usize, x: i32, y: i32) -> Option<i32> { (x >= 0 && y >= 0 && (x as u32) < self.w && (y as u32) < self.h).then(|| self.layers[l].cells[(y as u32 * self.w + x as u32) as usize]) }
    fn set(&mut self, l: usize, x: i32, y: i32, v: i32) { if x >= 0 && y >= 0 && (x as u32) < self.w && (y as u32) < self.h { let w = self.w; self.layers[l].cells[(y as u32 * w + x as u32) as usize] = v; } }
    fn resize(&mut self, w: u32, h: u32) { for l in &mut self.layers { let mut c = vec![-1; (w * h) as usize]; for y in 0..h.min(self.h) { for x in 0..w.min(self.w) { c[(y * w + x) as usize] = l.cells[(y * self.w + x) as usize]; } } l.cells = c; } self.w = w; self.h = h; }
    /// The tile a stamp puts at map cell (x, y) when it is laid with its corner at (ox, oy): the stamp repeats like a pattern.
    fn stamp_at(st: &Stamp, ox: i32, oy: i32, x: i32, y: i32) -> i32 { let (dx, dy) = ((x - ox).rem_euclid(st.w as i32) as u32, (y - oy).rem_euclid(st.h as i32) as u32); st.tiles[(dy * st.w + dx) as usize] }
    fn fill(&mut self, l: usize, x: i32, y: i32, st: &Stamp) {
        let Some(old) = self.get(l, x, y) else { return }; let mut seen = vec![false; (self.w * self.h) as usize]; let mut stack = vec![(x, y)];
        while let Some((cx, cy)) = stack.pop() { if self.get(l, cx, cy) != Some(old) { continue; } let i = (cy as u32 * self.w + cx as u32) as usize; if seen[i] { continue; } seen[i] = true; let v = Map::stamp_at(st, x, y, cx, cy); self.set(l, cx, cy, v); if v == old { continue; } stack.extend([(cx + 1, cy), (cx - 1, cy), (cx, cy + 1), (cx, cy - 1)]); }
    }
    /// Godot `tile_map_data` for one layer: a format number, then per cell its position, source, atlas position and alternative.
    fn godot_cells(&self, l: usize) -> Vec<u8> {
        let mut b = vec![0u8, 0]; for (i, c) in self.layers[l].cells.iter().enumerate() { if *c < 0 { continue; } let (x, y) = ((i as u32 % self.w) as i16, (i as u32 / self.w) as i16); let (set, t) = ((*c >> 16) as u16, (*c & 0xffff) as u32);
            let cols = self.sets.get(set as usize).map_or(1, |s| s.cols()); for v in [x as u16, y as u16, set, (t % cols) as u16, (t / cols) as u16, 0] { b.extend_from_slice(&v.to_le_bytes()); } }
        b
    }
    fn godot_tileset(&self, name: &str) -> String {
        let mut s = format!("[gd_resource type=\"TileSet\" load_steps={} format=3]\n\n", self.sets.len() * 2 + 1); let t = self.tile(); let half = t as f32 / 2.0;
        for (i, _) in self.sets.iter().enumerate() { s += &format!("[ext_resource type=\"Texture2D\" path=\"res://{name}_{i}.png\" id=\"{}\"]\n", i + 1); }
        for (i, set) in self.sets.iter().enumerate() { s += &format!("\n[sub_resource type=\"TileSetAtlasSource\" id=\"atlas_{i}\"]\ntexture = ExtResource(\"{}\")\ntexture_region_size = Vector2i({t}, {t})\nseparation = Vector2i({}, {})\n", i + 1, set.spacing, set.spacing);
            for k in 0..set.cols() * set.rows() { let (cx, cy) = (k % set.cols(), k / set.cols()); s += &format!("{cx}:{cy}/0 = 0\n"); if set.solid.contains(&k) { s += &format!("{cx}:{cy}/0/physics_layer_0/polygon_0/points = PackedVector2Array({0}, {0}, {1}, {0}, {1}, {1}, {0}, {1})\n", -half, half); } } }
        s += &format!("\n[resource]\ntile_size = Vector2i({t}, {t})\nphysics_layer_0/collision_layer = 1\n"); for i in 0..self.sets.len() { s += &format!("sources/{i} = SubResource(\"atlas_{i}\")\n"); } s
    }
    fn godot_scene(&self, name: &str) -> String {
        let mut s = format!("[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"TileSet\" path=\"res://{name}.tres\" id=\"1\"]\n\n[node name=\"{}\" type=\"Node2D\"]\n", if name.is_empty() { "Map" } else { name });
        for (i, l) in self.layers.iter().enumerate() { let data: Vec<String> = self.godot_cells(i).iter().map(|b| b.to_string()).collect();
            s += &format!("\n[node name=\"{}\" type=\"TileMapLayer\" parent=\".\"]\n{}tile_map_data = PackedByteArray({})\ntile_set = ExtResource(\"1\")\n", l.name.replace('"', ""), if l.visible { "" } else { "visible = false\n" }, data.join(", ")); }
        s
    }
}
/// What the brush lays down: a block of tiles picked from a tileset.
#[derive(Clone, PartialEq, Debug)] struct Stamp { w: u32, h: u32, tiles: Vec<i32> }
#[derive(Clone, Copy, PartialEq)] enum Tool { Brush, Erase, Fill, Rect, Pick }
const TOOLS: [(Tool, &str, &str); 5] = [(Tool::Brush, "Brush", "B"), (Tool::Erase, "Eraser", "E"), (Tool::Fill, "Fill", "G"), (Tool::Rect, "Box", "R"), (Tool::Pick, "Picker", "I")];
struct Sheet { png: Arc<Vec<u8>>, rgba: Arc<Vec<u8>>, tex: Option<egui::TextureHandle> }

pub struct Tiles { map: Map, seen: Map, rev: u64, sheets: Vec<Sheet>, set: usize, layer: usize, stamp: Stamp, tool: Tool, zoom: f32, pan: Vec2, grid: bool, solid_mode: bool, pal_drag: Option<(u32, u32)>, rect_from: Option<(i32, i32)>, undo: Vec<Vec<Layer>>, redo: Vec<Vec<Layer>>, stroke: bool, size: (u32, u32), todo: Vec<&'static str>, renaming: bool }
pub fn new() -> Box<dyn Tab> { Box::new(Tiles::fresh()) }
impl Tiles {
    fn fresh() -> Tiles { Tiles { map: Map::default(), seen: Map::default(), rev: 0, sheets: vec![], set: 0, layer: 0, stamp: Stamp { w: 1, h: 1, tiles: vec![0] }, tool: Tool::Brush, zoom: 2.0, pan: vec2(24.0, 24.0), grid: true, solid_mode: false, pal_drag: None, rect_from: None, undo: vec![], redo: vec![], stroke: false, size: (40, 24), todo: vec![], renaming: false } }
    fn checkpoint(&mut self) { self.undo.push(self.map.layers.clone()); if self.undo.len() > 80 { self.undo.remove(0); } self.redo.clear(); }
    fn add_sheet(&mut self, p: &std::path::Path) {
        match std::fs::read(p).ok().and_then(|b| crate::project::decode_rgba(&b).map(|d| (d, b))) {
            Some(((w, h, px), b)) => { let tile = if self.map.sets.is_empty() { [16u32, 32, 48, 64, 24, 8].into_iter().find(|t| w % t == 0 && h % t == 0).unwrap_or(16) } else { self.map.tile() };
                self.map.sets.push(Tileset { name: p.file_stem().map_or_else(|| "Tiles".into(), |s| s.to_string_lossy().to_string()), w, h, tile, ..Tileset::default() }); self.sheets.push(Sheet { png: Arc::new(b), rgba: Arc::new(px), tex: None }); self.set = self.map.sets.len() - 1; self.stamp = Stamp { w: 1, h: 1, tiles: vec![(self.set as i32) << 16] }; }
            None => notify(Level::Warn, format!("{} is not a picture Kiln can read", p.display())),
        }
    }
    fn tex(&mut self, ctx: &egui::Context, i: usize) -> Option<egui::TextureId> { let (s, set) = (self.sheets.get_mut(i)?, self.map.sets.get(i)?); Some(s.tex.get_or_insert_with(|| ctx.load_texture(format!("tiles_{i}"), egui::ColorImage::from_rgba_unmultiplied([set.w as usize, set.h as usize], &s.rgba), egui::TextureOptions::NEAREST)).id()) }
    /// The whole map flattened into one picture (visible layers, bottom first).
    fn render(&self) -> (u32, u32, Vec<u8>) {
        let t = self.map.tile(); let (w, h) = (self.map.w * t, self.map.h * t); let mut out = vec![0u8; (w * h * 4) as usize];
        for l in self.map.layers.iter().filter(|l| l.visible) { for (i, c) in l.cells.iter().enumerate() { if *c < 0 { continue; } let (set, tile) = ((*c >> 16) as usize, (*c & 0xffff) as u32); let (Some(ts), Some(sh)) = (self.map.sets.get(set), self.sheets.get(set)) else { continue };
            let (sx, sy) = ts.src(tile); let (mx, my) = ((i as u32 % self.map.w) * t, (i as u32 / self.map.w) * t);
            for y in 0..t { for x in 0..t { if sx + x >= ts.w || sy + y >= ts.h { continue; } let si = (((sy + y) * ts.w + sx + x) * 4) as usize; let a = sh.rgba[si + 3] as f32 / 255.0 * l.opacity; if a <= 0.0 { continue; } let di = (((my + y) * w + mx + x) * 4) as usize;
                for k in 0..3 { out[di + k] = (sh.rgba[si + k] as f32 * a + out[di + k] as f32 * (1.0 - a)) as u8; } out[di + 3] = ((a + out[di + 3] as f32 / 255.0 * (1.0 - a)) * 255.0) as u8; } } } }
        (w, h, out)
    }
    fn json(&self) -> String {
        let sets: Vec<serde_json::Value> = self.map.sets.iter().map(|s| serde_json::json!({ "name": s.name, "image_width": s.w, "image_height": s.h, "tile": s.tile, "spacing": s.spacing, "columns": s.cols(), "count": s.cols() * s.rows(), "solid": s.solid })).collect();
        let layers: Vec<serde_json::Value> = self.map.layers.iter().map(|l| serde_json::json!({ "name": l.name, "visible": l.visible, "opacity": l.opacity, "cells": l.cells.iter().map(|c| if *c < 0 { serde_json::Value::Null } else { serde_json::json!({ "set": c >> 16, "tile": c & 0xffff }) }).collect::<Vec<_>>() })).collect();
        serde_json::to_string_pretty(&serde_json::json!({ "width": self.map.w, "height": self.map.h, "tile": self.map.tile(), "tilesets": sets, "layers": layers })).unwrap_or_default()
    }
    fn run(&mut self, what: &str) {
        let name = "map".to_string();
        match what {
            "sheet" => fd::pick("tiles_sheet", || rfd::FileDialog::new().set_title("A tileset picture").add_filter("Pictures", &["png", "webp"])),
            "undo" => if let Some(l) = self.undo.pop() { self.redo.push(std::mem::replace(&mut self.map.layers, l)); },
            "redo" => if let Some(l) = self.redo.pop() { self.undo.push(std::mem::replace(&mut self.map.layers, l)); },
            "layer" => { self.map.layers.push(Layer { name: format!("Layer {}", self.map.layers.len() + 1), cells: vec![-1; (self.map.w * self.map.h) as usize], ..Layer::default() }); self.layer = self.map.layers.len() - 1; }
            "dellayer" => if self.map.layers.len() > 1 { self.checkpoint(); self.map.layers.remove(self.layer); self.layer = self.layer.saturating_sub(1); },
            "up" => if self.layer + 1 < self.map.layers.len() { self.map.layers.swap(self.layer, self.layer + 1); self.layer += 1; },
            "down" => if self.layer > 0 { self.map.layers.swap(self.layer, self.layer - 1); self.layer -= 1; },
            "resize" => { self.checkpoint(); let (w, h) = (self.size.0.clamp(1, 1024), self.size.1.clamp(1, 1024)); self.map.resize(w, h); }
            "png" => { let (w, h, px) = self.render(); match crate::project::png(w, h, &px, image::ExtendedColorType::Rgba8) { Ok(b) => fd::save_bytes(|| rfd::FileDialog::new().set_title("Save the map as a picture").add_filter("PNG", &["png"]).set_file_name("map.png"), b), Err(e) => notify(Level::Error, e.to_string()) } }
            "json" => { let b = self.json().into_bytes(); fd::save_bytes(|| rfd::FileDialog::new().set_title("Save the map as JSON").add_filter("JSON", &["json"]).set_file_name("map.json"), b); }
            "csv" => { let files: Vec<(String, String)> = self.map.layers.iter().map(|l| { let firsts: Vec<i32> = self.map.sets.iter().scan(1i32, |acc, s| { let f = *acc; *acc += (s.cols() * s.rows()) as i32; Some(f) }).collect();
                    (format!("{}.csv", l.name.replace(['/', '\\'], "_")), l.cells.chunks(self.map.w as usize).map(|row| row.iter().map(|c| if *c < 0 { "0".to_string() } else { (firsts.get((*c >> 16) as usize).copied().unwrap_or(1) + (*c & 0xffff)).to_string() }).collect::<Vec<_>>().join(",")).collect::<Vec<_>>().join("\n") + "\n") }).collect();
                fd::save_into(|| rfd::FileDialog::new().set_title("Folder for one CSV per layer"), move |dir| { for (n, t) in &files { std::fs::write(dir.join(n), t).map_err(|e| e.to_string())?; } Ok(format!("Saved {} layers as CSV (0 = empty, then tile numbers across the tilesets, starting at 1)", files.len())) }); }
            "godot" => { if self.map.sets.is_empty() { notify(Level::Warn, "Add a tileset first"); return; } let (tres, tscn) = (self.map.godot_tileset(&name), self.map.godot_scene(&name)); let pngs: Vec<Vec<u8>> = self.sheets.iter().map(|s| s.png.to_vec()).collect();
                fd::save_into(|| rfd::FileDialog::new().set_title("Folder in your Godot project for the map"), move |dir| { std::fs::write(dir.join(format!("{name}.tres")), &tres).map_err(|e| e.to_string())?; std::fs::write(dir.join(format!("{name}.tscn")), &tscn).map_err(|e| e.to_string())?; for (i, b) in pngs.iter().enumerate() { std::fs::write(dir.join(format!("{name}_{i}.png")), b).map_err(|e| e.to_string())?; } Ok(format!("Saved {name}.tscn, {name}.tres and the tileset pictures. If the folder is not the project root, fix the res:// paths")) }); }
            _ => {}
        }
    }
}
impl Tab for Tiles {
    fn id(&self) -> &'static str { "tiles" }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        // a small tileset drawn in code: grass, grass with tufts, dirt, stone, water, sand, flowers, rock
        let cols: [[u8; 3]; 8] = [[86, 150, 70], [78, 140, 64], [150, 110, 70], [128, 128, 132], [60, 120, 190], [214, 190, 130], [86, 150, 70], [110, 110, 116]];
        let (n, t) = (8u32, 16u32); let mut px = vec![0u8; (n * t * t * 4) as usize];
        for k in 0..n { for y in 0..t { for x in 0..t { let hsh = ((x * 73 + y * 151 + k * 31) ^ (x * y + k)) % 17; let mut c = cols[k as usize]; let d = hsh as i32 - 8; for ch in &mut c { *ch = (*ch as i32 + d * 2).clamp(0, 255) as u8; }
            if k == 6 && (x % 6 == 2 && y % 5 == 2) { c = [230, 120, 160]; } if k == 7 && (x as i32 - 8).pow(2) + (y as i32 - 9).pow(2) < 30 { c = [90, 90, 96]; } if k == 4 && y % 6 == 0 && (x + y) % 4 < 2 { c = [120, 170, 230]; }
            let i = ((y * n * t + k * t + x) * 4) as usize; px[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]); } } }
        let p = std::env::temp_dir().join("kiln_sample_tiles.png"); if let Ok(b) = crate::project::png(n * t, t, &px, image::ExtendedColorType::Rgba8) { let _ = std::fs::write(&p, b); self.add_sheet(&p); }
        let (w, h) = (self.map.w as i32, self.map.h as i32); let cell = |x: i32, y: i32| -> i32 { let pond = ((x - 28) * (x - 28)) as f32 / 30.0 + ((y - 8) * (y - 8)) as f32 / 12.0 < 1.0; let sand = ((x - 28) * (x - 28)) as f32 / 46.0 + ((y - 8) * (y - 8)) as f32 / 20.0 < 1.0;
            if pond { 4 } else if sand { 5 } else if (y - 14 - (x / 6) % 2).abs() <= 1 { 2 } else if (x * 7 + y * 3) % 11 == 0 { 1 } else { 0 } };
        self.map.layers[0].cells = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| cell(x, y)).collect();
        let mut det = Layer { name: "Details".into(), cells: vec![-1; (w * h) as usize], ..Layer::default() }; for (x, y, k) in [(5, 4, 6), (6, 5, 6), (12, 20, 7), (19, 6, 6), (34, 18, 7), (8, 19, 6), (22, 21, 6), (37, 3, 7)] { det.cells[(y * w + x) as usize] = k; } self.map.layers.push(det);
    }
    fn title(&self) -> &'static str { "TILES" }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        let ctx = ui.ctx().clone();
        if let Some(p) = fd::take("tiles_sheet") { self.add_sheet(&p); }
        self.layer = self.layer.min(self.map.layers.len().saturating_sub(1)); self.set = self.set.min(self.map.sets.len().saturating_sub(1));
        if ctx.memory(|m| m.focused().is_none()) { ctx.input_mut(|i| { use egui::{Key, Modifiers}; if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) { self.todo.push("redo"); } else if i.consume_key(Modifiers::COMMAND, Key::Z) { self.todo.push("undo"); }
            for (t, _, k) in TOOLS { if Key::from_name(k).is_some_and(|k| i.modifiers.is_none() && i.key_pressed(k)) { self.tool = t; } } }); }
        let mut exp = None; let (can_undo, can_redo) = (!self.undo.is_empty(), !self.redo.is_empty()); let mut more: Vec<&'static str> = vec![];
        theme::top_bar(ui, "tiles", |ui| {
            let items: Vec<(Tool, &str, String)> = TOOLS.iter().map(|(t, n, k)| (*t, *n, format!("{n} ({k}). The right mouse button erases with any tool"))).collect();
            let refs: Vec<(Tool, &str, &str)> = items.iter().map(|(t, n, tip)| (*t, *n, tip.as_str())).collect();
            theme::segmented(ui, &mut self.tool, &refs);
            ui.add_space(8.0);
            ui.add_enabled_ui(can_undo, |ui| { if theme::quiet_button(ui, "Undo", "Ctrl+Z").clicked() { self.todo.push("undo"); } });
            ui.add_enabled_ui(can_redo, |ui| { if theme::quiet_button(ui, "Redo", "Ctrl+Shift+Z").clicked() { self.todo.push("redo"); } });
            ui.add_space(4.0);
            if ui.add(egui::Button::selectable(self.grid, "Grid").min_size(vec2(0.0, 28.0))).on_hover_text("Show the tile grid on the map").clicked() { self.grid = !self.grid; }
        }, |ui| {
            exp = Some(theme::primary_button(ui, "export", "Export", "A Godot scene, a PNG of the map, JSON or CSV"));
            theme::more_menu(ui, "Map", |ui| {
                if ui.button("Add a tileset…").clicked() { more.push("sheet"); ui.close(); }
                if ui.button("Add a layer").clicked() { more.push("layer"); ui.close(); }
            });
        });
        self.todo.extend(more);
        if let Some(r) = exp { egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| { ui.set_min_width(280.0);
            theme::section(ui, "Game engine");
            if ui.add_enabled(!self.map.sets.is_empty(), egui::Button::new("Godot scene (TileMapLayer + TileSet)…")).on_hover_text("One TileMapLayer per layer, a TileSet with the solid tiles as collisions, and the tileset pictures").on_disabled_hover_text("Add a tileset first").clicked() { self.todo.push("godot"); ui.close(); }
            theme::section(ui, "Files");
            for (l, id, tip) in [("PNG of the whole map…", "png", "Every visible layer drawn into one picture"), ("JSON…", "json", "Size, tilesets and every layer's tiles, for your own loader"), ("CSV, one per layer…", "csv", "0 = empty, then tile numbers across the tilesets starting at 1 (Tiled style)")] { if ui.button(l).on_hover_text(tip).clicked() { self.todo.push(id); ui.close(); } }
        }); }
        let w = ui.available_width();
        egui::Panel::left("tiles_sets").default_size((w * 0.24).clamp(240.0, 380.0)).size_range(200.0..=560.0).frame(theme::card()).show(ui, |ui| theme::fixed_panel(ui, |ui| {
            ui.horizontal(|ui| { ui.label(egui::RichText::new("TILESET").size(10.0).extra_letter_spacing(1.4).color(theme::BONE3)); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if theme::tool_button(ui, "plus", false, "Add a tileset", "", "A PNG sheet of equal-sized tiles").clicked() { self.todo.push("sheet"); } }); });
            if self.map.sets.is_empty() { ui.add_space(10.0); ui.label(egui::RichText::new("No tileset yet: add a PNG sheet of equal-sized tiles.").color(theme::BONE2)); return; }
            egui::ComboBox::from_id_salt("tiles_set").width(ui.available_width() - 8.0).selected_text(self.map.sets[self.set].name.clone()).show_ui(ui, |ui| { for i in 0..self.map.sets.len() { let n = self.map.sets[i].name.clone(); ui.selectable_value(&mut self.set, i, n); } });
            { let s = &mut self.map.sets[self.set]; ui.horizontal(|ui| { ui.label(egui::RichText::new("Tile size").color(theme::BONE2)); ui.add(theme::drag_value(&mut s.tile).range(4..=256).suffix(" px")); ui.label(egui::RichText::new("gap").color(theme::BONE2)); ui.add(theme::drag_value(&mut s.spacing).range(0..=16)); }); }
            ui.horizontal(|ui| { theme::segmented(ui, &mut self.solid_mode, &[(false, "Pick tiles", "Click a tile, or drag over several for a stamp"), (true, "Mark solid", "Click tiles to make them block the player (a collision box in Godot). Solid tiles show red")]); });
            ui.label(egui::RichText::new(if self.solid_mode { "Click tiles to toggle solid" } else { "Click a tile, or drag over several for a stamp" }).small().color(theme::BONE3));
            egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                let Some(tid) = self.tex(&ctx, self.set) else { return }; let s = self.map.sets[self.set].clone(); let k = ((ui.available_width() - 8.0) / s.w as f32).clamp(1.0, 4.0).floor().max(1.0);
                let (rect, resp) = ui.allocate_exact_size(vec2(s.w as f32, s.h as f32) * k, egui::Sense::click_and_drag()); let p = ui.painter(); p.rect_filled(rect, 0.0, theme::INK0); p.image(tid, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                let cell = (s.tile + s.spacing) as f32 * k; let at = |q: Pos2| (((q.x - rect.left()) / cell).floor().clamp(0.0, (s.cols() - 1) as f32) as u32, ((q.y - rect.top()) / cell).floor().clamp(0.0, (s.rows() - 1) as f32) as u32);
                for i in &s.solid { let (x, y) = (i % s.cols(), i / s.cols()); p.rect_filled(Rect::from_min_size(rect.min + vec2(x as f32, y as f32) * cell, vec2(s.tile as f32 * k, s.tile as f32 * k)), 0.0, Color32::from_rgba_unmultiplied(220, 60, 50, 90)); }
                if self.stamp.tiles.first().is_some_and(|t| (*t >> 16) as usize == self.set) { let t0 = (self.stamp.tiles[0] & 0xffff) as u32; let (x, y) = (t0 % s.cols(), t0 / s.cols()); p.rect_stroke(Rect::from_min_size(rect.min + vec2(x as f32, y as f32) * cell, vec2(self.stamp.w as f32 * cell - s.spacing as f32 * k, self.stamp.h as f32 * cell - s.spacing as f32 * k)), 0.0, Stroke::new(2.0, theme::EMBER_HI), egui::StrokeKind::Outside); }
                if let Some(q) = resp.interact_pointer_pos() { let (cx, cy) = at(q);
                    if self.solid_mode { if resp.clicked() { let i = cy * s.cols() + cx; let sol = &mut self.map.sets[self.set].solid; if let Some(k) = sol.iter().position(|x| *x == i) { sol.remove(k); } else { sol.push(i); } } }
                    else { if resp.drag_started() || resp.clicked() { self.pal_drag = Some((cx, cy)); } if let Some((ax, ay)) = self.pal_drag { let (x0, y0, x1, y1) = (ax.min(cx), ay.min(cy), ax.max(cx), ay.max(cy)); let set = (self.set as i32) << 16;
                        self.stamp = Stamp { w: x1 - x0 + 1, h: y1 - y0 + 1, tiles: { let cols = s.cols(); (y0..=y1).flat_map(|y| (x0..=x1).map(move |x| set | (y * cols + x) as i32)).collect() } }; if self.tool == Tool::Erase || self.tool == Tool::Pick { self.tool = Tool::Brush; } } } }
                if resp.drag_stopped() || resp.clicked() { self.pal_drag = None; }
            });
        }));
        egui::Panel::right("tiles_layers").default_size((w * 0.17).clamp(200.0, 260.0)).size_range(170.0..=320.0).frame(theme::card()).show(ui, |ui| theme::fixed_panel(ui, |ui| {
            ui.horizontal(|ui| { ui.label(egui::RichText::new("LAYERS").size(10.0).extra_letter_spacing(1.4).color(theme::BONE3)); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if theme::tool_button(ui, "plus", false, "Add a layer", "", "A new empty layer on top").clicked() { self.todo.push("layer"); } }); });
            ui.label(egui::RichText::new("Top of the list is drawn on top. Double-click to rename").small().color(theme::BONE3)); ui.add_space(4.0);
            for i in (0..self.map.layers.len()).rev() { ui.horizontal(|ui| {
                let on = self.map.layers[i].visible;
                if ui.add(egui::Button::new(egui::RichText::new(if on { "●" } else { "○" }).color(if on { theme::EMBER_HI } else { theme::BONE3 })).frame(false).min_size(vec2(22.0, 26.0))).on_hover_text(if on { "Shown: click to hide" } else { "Hidden: click to show" }).clicked() { self.map.layers[i].visible = !on; }
                if i == self.layer && self.renaming { let r = ui.add(egui::TextEdit::singleline(&mut self.map.layers[i].name).desired_width(f32::INFINITY)); if !r.has_focus() && !r.lost_focus() { r.request_focus(); } if r.lost_focus() { self.renaming = false; } }
                else { let r = ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| ui.add(egui::Button::selectable(i == self.layer, self.map.layers[i].name.clone()).min_size(vec2(0.0, 26.0)))).inner;
                    if r.double_clicked() { self.layer = i; self.renaming = true; } else if r.clicked() { self.layer = i; }
                    r.context_menu(|ui| { self.layer = i; if ui.button("Rename").clicked() { self.renaming = true; ui.close(); } if ui.button("Move up").clicked() { self.todo.push("up"); ui.close(); } if ui.button("Move down").clicked() { self.todo.push("down"); ui.close(); } if ui.button("Delete").clicked() { self.todo.push("dellayer"); ui.close(); } }); }
            }); }
            ui.horizontal_wrapped(|ui| { for (l, id, tip) in [("Up", "up", "Draw it later (above)"), ("Down", "down", "Draw it earlier (below)"), ("Delete", "dellayer", "Remove the selected layer")] { if theme::quiet_button(ui, l, tip).clicked() { self.todo.push(id); } } });
            if let Some(l) = self.map.layers.get_mut(self.layer) { ui.horizontal(|ui| { ui.label(egui::RichText::new("Opacity").color(theme::BONE2)); ui.add(theme::slider(&mut l.opacity, 0.0..=1.0).show_value(false)); }); }
            ui.add_space(6.0); ui.separator();
            theme::section(ui, "Map size");
            ui.horizontal(|ui| { ui.add(theme::drag_value(&mut self.size.0).range(1..=1024)); ui.label("×"); ui.add(theme::drag_value(&mut self.size.1).range(1..=1024)); ui.label(egui::RichText::new("tiles").color(theme::BONE3)); });
            let changed = (self.size.0, self.size.1) != (self.map.w, self.map.h);
            ui.add_enabled_ui(changed, |ui| { if ui.button("Resize the map").on_hover_text("Keeps the tiles at the top left; cuts what falls outside").clicked() { self.todo.push("resize"); } });
        }));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::INK0)).show(ui, |ui| {
            let (rect, resp) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag()); let p = ui.painter_at(rect); let t = self.map.tile() as f32; let z = self.zoom; let org = rect.min + self.pan;
            if self.map.sets.is_empty() { if theme::empty_state(ui, rect, "Start with a tileset", "A PNG sheet of equal-sized tiles. Pick tiles from it on the left, then paint the map here.", &["Add a tileset…"]).is_some() { self.todo.push("sheet"); } return; }
            if resp.hovered() { let (sc, at) = ctx.input(|i| (i.smooth_scroll_delta.y, i.pointer.hover_pos())); if sc != 0.0 { if let Some(at) = at { let nz = (z * (1.0 + sc * 0.002)).clamp(0.25, 12.0); let w = (at - org) / z; self.pan = at - rect.min - w * nz; self.zoom = nz; } } }
            if ctx.input(|i| i.pointer.middle_down()) && resp.hovered() { self.pan += ctx.input(|i| i.pointer.delta()); }
            let map_r = Rect::from_min_size(org, vec2(self.map.w as f32, self.map.h as f32) * t * z); p.rect_filled(map_r, 0.0, theme::INK1);
            for li in 0..self.map.layers.len() { if !self.map.layers[li].visible { continue; } let op = self.map.layers[li].opacity; let mut meshes: HashMap<usize, egui::Mesh> = HashMap::new();
                for (i, c) in self.map.layers[li].cells.iter().enumerate() { if *c < 0 { continue; } let (set, tile) = ((*c >> 16) as usize, (*c & 0xffff) as u32); let Some(ts) = self.map.sets.get(set) else { continue };
                    let r = Rect::from_min_size(org + vec2((i as u32 % self.map.w) as f32, (i as u32 / self.map.w) as f32) * t * z, vec2(t, t) * z); if !r.intersects(rect) { continue; }
                    let (sx, sy) = ts.src(tile); let uv = Rect::from_min_size(pos2(sx as f32 / ts.w as f32, sy as f32 / ts.h as f32), vec2(ts.tile as f32 / ts.w as f32, ts.tile as f32 / ts.h as f32)); meshes.entry(set).or_default().add_rect_with_uv(r, uv, Color32::WHITE.gamma_multiply(op)); }
                for (set, mut m) in meshes { if let Some(tid) = self.tex(&ctx, set) { m.texture_id = tid; p.add(m); } } }
            if self.grid && t * z >= 6.0 { let g = Stroke::new(1.0, Color32::from_white_alpha(14)); for x in 0..=self.map.w { let px = map_r.left() + x as f32 * t * z; p.line_segment([pos2(px, map_r.top()), pos2(px, map_r.bottom())], g); } for y in 0..=self.map.h { let py = map_r.top() + y as f32 * t * z; p.line_segment([pos2(map_r.left(), py), pos2(map_r.right(), py)], g); } }
            p.rect_stroke(map_r, 0.0, Stroke::new(1.0, theme::LINE), egui::StrokeKind::Outside);
            let note = |p: &egui::Painter, t: String| { let g = p.layout_no_wrap(t, egui::FontId::proportional(11.5), theme::BONE2); let r = Rect::from_min_size(rect.left_bottom() + vec2(8.0, -8.0 - g.size().y - 6.0), g.size() + vec2(12.0, 6.0)); p.rect_filled(r, 4.0, Color32::from_black_alpha(170)); p.galley(r.min + vec2(6.0, 3.0), g, theme::BONE2); };
            let info = |cell: Option<(i32, i32)>| format!("{}{} × {} tiles · {:.0}%", cell.map_or(String::new(), |c| format!("x {}  y {}   ", c.0, c.1)), self.map.w, self.map.h, z * 100.0);
            let Some(q) = resp.hover_pos().or(resp.interact_pointer_pos()) else { note(&p, info(None)); return }; let cell = (((q.x - org.x) / (t * z)).floor() as i32, ((q.y - org.y) / (t * z)).floor() as i32);
            note(&p, info(Some(cell)));
            let ghost = Rect::from_min_size(org + vec2(cell.0 as f32, cell.1 as f32) * t * z, vec2(self.stamp.w as f32, self.stamp.h as f32) * t * z); p.rect_stroke(ghost, 0.0, Stroke::new(1.5, theme::EMBER_HI), egui::StrokeKind::Inside);
            let (down, second, pressed, released) = ctx.input(|i| (i.pointer.primary_down() || i.pointer.secondary_down(), i.pointer.secondary_down(), i.pointer.primary_pressed() || i.pointer.secondary_pressed(), i.pointer.any_released()));
            if !resp.hovered() && !self.stroke { return; } let l = self.layer;
            match (self.tool, second) {
                (Tool::Pick, false) => if pressed { if let Some(v) = self.map.get(l, cell.0, cell.1).filter(|v| *v >= 0) { self.stamp = Stamp { w: 1, h: 1, tiles: vec![v] }; self.set = (v >> 16) as usize; self.tool = Tool::Brush; } },
                (Tool::Fill, false) => if pressed { self.checkpoint(); let st = self.stamp.clone(); self.map.fill(l, cell.0, cell.1, &st); },
                (Tool::Fill, true) => if pressed { self.checkpoint(); self.map.fill(l, cell.0, cell.1, &Stamp { w: 1, h: 1, tiles: vec![-1] }); },
                (Tool::Rect, er) => { if pressed { self.checkpoint(); self.rect_from = Some(cell); }
                    if let Some(a) = self.rect_from { let (x0, y0, x1, y1) = (a.0.min(cell.0), a.1.min(cell.1), a.0.max(cell.0), a.1.max(cell.1)); p.rect_stroke(Rect::from_min_max(org + vec2(x0 as f32, y0 as f32) * t * z, org + vec2(x1 as f32 + 1.0, y1 as f32 + 1.0) * t * z), 0.0, Stroke::new(2.0, if er { theme::DANGER } else { theme::EMBER }), egui::StrokeKind::Inside);
                        if released { for y in y0..=y1 { for x in x0..=x1 { let v = if er { -1 } else { Map::stamp_at(&self.stamp, x0, y0, x, y) }; self.map.set(l, x, y, v); } } self.rect_from = None; } } }
                (tool, er) => { if pressed { self.checkpoint(); self.stroke = true; } if down && self.stroke { if er || tool == Tool::Erase { self.map.set(l, cell.0, cell.1, -1); } else { for dy in 0..self.stamp.h as i32 { for dx in 0..self.stamp.w as i32 { let v = self.stamp.tiles[(dy * self.stamp.w as i32 + dx) as usize]; self.map.set(l, cell.0 + dx, cell.1 + dy, v); } } } } }
            }
            if released { self.stroke = false; }
        });
        for t in std::mem::take(&mut self.todo) { self.run(t); }
        if self.map != self.seen { self.rev += 1; self.seen = self.map.clone(); }
    }
    fn help(&self) -> &'static str { "Add a tileset (a PNG sheet), click a tile or drag over several, then paint on the map\nB brush, E eraser, G fill, R box, I picker; the right mouse button erases with any tool\nScroll zooms, middle mouse drag moves the map; Ctrl+Z / Ctrl+Shift+Z undo / redo\nTilesets on the left, layers on the right: the top of the list is drawn on top\nMark solid tiles: those tiles collide in Godot\nExport: Godot scene with TileMapLayer nodes and a TileSet, a PNG of the map, JSON, or CSV per layer" }
    fn open_path_active(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool { if p.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "png" | "webp")) { self.add_sheet(p); self.rev += 1; true } else { false } }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> { if self.map == Map::default() { return vec![]; } let mut v = vec![("map.json".to_string(), serde_json::to_vec(&self.map).unwrap_or_default())]; for (i, s) in self.sheets.iter().enumerate() { v.push((format!("set/{i}.png"), s.png.to_vec())); } v }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let rev = self.rev + 1; *self = Tiles { rev, ..Tiles::fresh() }; self.map = e.get("map.json").and_then(|b| crate::project::parse(b)).unwrap_or_default();
        for i in 0..self.map.sets.len() { let b = e.get(&format!("set/{i}.png")).cloned().unwrap_or_default(); let px = crate::project::decode_rgba(&b).map(|d| d.2).unwrap_or_else(|| vec![0; (self.map.sets[i].w * self.map.sets[i].h * 4) as usize]); self.sheets.push(Sheet { png: Arc::new(b), rgba: Arc::new(px), tex: None }); }
        let n = (self.map.w * self.map.h) as usize; for l in &mut self.map.layers { l.cells.resize(n, -1); } self.size = (self.map.w, self.map.h); self.seen = self.map.clone();
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool { let rev = self.rev + 1; *self = Tiles { rev, ..Tiles::fresh() }; true }
    fn revision(&self) -> Option<u64> { Some(self.rev) }
    fn commands(&self) -> Vec<(String, String)> { [("Add a tileset", "sheet"), ("Add a layer", "layer"), ("Export Godot scene", "godot"), ("Export map as PNG", "png"), ("Export JSON", "json"), ("Export CSV per layer", "csv")].iter().map(|(l, i)| (l.to_string(), i.to_string())).collect() }
    fn run_command(&mut self, id: &str) { if let Some(t) = ["sheet", "layer", "godot", "png", "json", "csv"].iter().find(|t| **t == id) { self.todo.push(t); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn painting_filling_and_godot_data() {
        let mut m = Map { w: 4, h: 3, sets: vec![Tileset { name: "t".into(), w: 32, h: 16, tile: 16, solid: vec![1], ..Tileset::default() }], layers: vec![Layer { cells: vec![-1; 12], ..Layer::default() }] };
        assert_eq!((m.sets[0].cols(), m.sets[0].rows(), m.sets[0].src(1)), (2, 1, (16, 0)));
        m.set(0, 1, 1, 1); m.fill(0, 0, 0, &Stamp { w: 1, h: 1, tiles: vec![0] }); assert_eq!(m.layers[0].cells.iter().filter(|c| **c == 0).count(), 11); assert_eq!(m.get(0, 1, 1), Some(1));
        let st = Stamp { w: 2, h: 1, tiles: vec![0, 1] }; assert_eq!((Map::stamp_at(&st, 0, 0, 0, 0), Map::stamp_at(&st, 0, 0, 3, 2)), (0, 1));
        let b = m.godot_cells(0); assert_eq!(b.len(), 2 + 12 * 12); assert_eq!(&b[2..14], &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        let ts = m.godot_tileset("map"); assert!(ts.contains("1:0/0/physics_layer_0/polygon_0/points") && !ts.contains("0:0/0/physics") && ts.contains("sources/0 = SubResource(\"atlas_0\")"));
        assert!(m.godot_scene("map").contains("type=\"TileMapLayer\""));
        m.resize(2, 2); assert_eq!(m.layers[0].cells.len(), 4); assert_eq!(m.get(0, 1, 1), Some(1));
    }
}
