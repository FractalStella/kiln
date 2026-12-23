use super::*;
use eframe::egui::{Pos2, Rect, RichText, Sense, Stroke, StrokeKind, pos2, vec2};

pub const TOOLS: [(&str, &str); 8] = [
    ("Paint", "Place the picked tile. Shift erases."),
    ("Line", "Drag a straight line of tiles"),
    ("Box", "Drag a filled box of tiles"),
    ("Fill", "Replace every joined tile of the same kind"),
    ("Pick", "Click a tile in the view to select it"),
    ("Terrain", "Paint a terrain: the right edge tiles are chosen for you"),
    ("Copy", "Drag a box to keep it as a pattern"),
    ("Stamp", "Place the picked pattern"),
];

#[derive(Default)]
pub struct Tiles {
    pub tool: u8,
    pub tab: u8,
    pub source: i64,
    pub scene_tile: i64,
    pub pattern: i64,
    pub terrain_set: i64,
    pub terrain: i64,
    pub from: Option<(f32, f32)>,
    pub to: (f32, f32),
    pub chosen: Option<(i64, i64)>,
    pub points: Vec<(f32, f32)>,
    pub started: bool,
}

#[derive(Default)]
pub struct Handles {
    pub list: Value,
    pub asked_at: Option<Instant>,
    pub active: Option<String>,
    pub adding: bool,
}

pub(super) fn has_handles(class: &str) -> bool {
    matches!(
        class,
        "Skeleton3D" | "Path3D" | "CSGBox3D" | "CSGSphere3D" | "CSGCylinder3D" | "CollisionShape3D" | "OmniLight3D" | "SpotLight3D"
    )
}

impl Engine {
    pub(super) fn tile_args(&self, tool: &str, from: (f32, f32), to: (f32, f32), erase: bool) -> Value {
        let state: &Tiles = &self.xf.x.tiles;
        let extra: i64 = if tool == "stamp" { state.pattern } else { (state.terrain_set.max(0) << 8) | state.terrain.max(0) };
        let source: i64 = if self.xf.x.tiles.started { state.source } else { -1 };
        json!([self.sel, tool, from.0, from.1, to.0, to.1, self.xf.tsel.0, self.xf.tsel.1, erase, source, state.scene_tile, extra])
    }

    pub(super) fn tile_info_args(&self) -> Value {
        let state: &Tiles = &self.xf.x.tiles;
        let source: i64 = if state.started { state.source } else { -1 };
        match state.chosen {
            Some(at) => json!([self.sel, source, [at.0, at.1]]),
            None => json!([self.sel, source]),
        }
    }

    pub(super) fn tile_press(&mut self, at: (f32, f32), erase: bool) {
        let tool: u8 = self.xf.x.tiles.tool;
        self.xf.x.tiles.from = Some(at);
        self.xf.x.tiles.to = at;
        let scene: bool = self.xf.x.tiles.scene_tile >= 0;
        match tool {
            0 if !scene => {
                let selected: String = self.sel.clone();
                self.call("tile_begin", json!([selected.clone()]), Rk::Quiet);
                let source: i64 = if self.xf.x.tiles.started { self.xf.x.tiles.source } else { -1 };
                let tile: (i64, i64) = self.xf.tsel;
                self.call("tile_paint", json!([selected, at.0, at.1, tile.0, tile.1, erase, self.xf.x.autotile, source]), Rk::Quiet);
            }
            0 => {
                let args: Value = self.tile_args("line", at, at, erase);
                self.call("tile_shape", args, Rk::Mut);
            }
            3 | 7 => {
                let args: Value = self.tile_args(if tool == 3 { "fill" } else { "stamp" }, at, at, erase);
                self.call("tile_shape", args, Rk::Mut);
            }
            4 => {
                let args: Value = self.tile_args("pick", at, at, erase);
                self.call("tile_shape", args, Rk::TilePick);
            }
            5 => {
                let args: Value = self.tile_args("terrain", at, at, erase);
                self.call("tile_shape", args, Rk::Mut);
            }
            _ => {}
        }
    }

    pub(super) fn tile_move(&mut self, at: (f32, f32), erase: bool) {
        let tool: u8 = self.xf.x.tiles.tool;
        let scene: bool = self.xf.x.tiles.scene_tile >= 0;
        let before: (f32, f32) = self.xf.x.tiles.to;
        self.xf.x.tiles.to = at;
        match tool {
            0 if !scene => {
                let selected: String = self.sel.clone();
                let source: i64 = if self.xf.x.tiles.started { self.xf.x.tiles.source } else { -1 };
                let tile: (i64, i64) = self.xf.tsel;
                self.call("tile_paint", json!([selected, at.0, at.1, tile.0, tile.1, erase, self.xf.x.autotile, source]), Rk::Quiet);
            }
            0 | 5 => {
                let args: Value = self.tile_args(if tool == 5 { "terrain" } else { "line" }, before, at, erase);
                self.call("tile_shape", args, Rk::Mut);
            }
            _ => {}
        }
    }

    pub(super) fn tile_release(&mut self, erase: bool) {
        let tool: u8 = self.xf.x.tiles.tool;
        let Some(from) = self.xf.x.tiles.from.take() else { return };
        let to: (f32, f32) = self.xf.x.tiles.to;
        if tool == 0 && self.xf.x.tiles.scene_tile < 0 {
            let selected: String = self.sel.clone();
            self.call("tile_end", json!([selected]), Rk::Quiet);
        }
        let shape: Option<&str> = match tool {
            1 => Some("line"),
            2 => Some("rect"),
            6 => Some("copy"),
            _ => None,
        };
        if let Some(name) = shape {
            let args: Value = self.tile_args(name, from, to, erase);
            self.call("tile_shape", args, Rk::Mut);
        }
        self.need_refresh = true;
    }

    pub(super) fn draw_tile_drag(&self, painter: &egui::Painter, to_screen: &dyn Fn(f32, f32) -> Pos2) {
        let Some(from) = self.xf.x.tiles.from else { return };
        let to: (f32, f32) = self.xf.x.tiles.to;
        let (a, b): (Pos2, Pos2) = (to_screen(from.0, from.1), to_screen(to.0, to.1));
        match self.xf.x.tiles.tool {
            1 => {
                painter.line_segment([a, b], Stroke::new(2.0, theme::ACCENT));
            }
            2 | 6 => {
                let area: Rect = Rect::from_two_pos(a, b);
                painter.rect_filled(area, 0.0, theme::ACCENT.gamma_multiply(0.15));
                painter.rect_stroke(area, 0.0, Stroke::new(1.5, theme::ACCENT), StrokeKind::Inside);
            }
            _ => {}
        }
    }

    pub(super) fn tile_extra_panel(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let info: Value = self.xf.tinfo.clone();
        let has_set: bool = info["has_set"].as_bool() == Some(true);
        if !has_set {
            return;
        }
        let sources: Vec<Value> = info["sources"].as_array().cloned().unwrap_or_default();
        if !self.xf.x.tiles.started {
            self.xf.x.tiles.started = true;
            self.xf.x.tiles.scene_tile = -1;
            self.xf.x.tiles.source = info["source"].as_i64().unwrap_or(-1);
        }
        ui.horizontal_wrapped(|ui| {
            theme::segmented(
                ui,
                &mut self.xf.x.tiles.tab,
                &[(0u8, "Paint", "Place tiles"), (1u8, "Tile set", "Collision, terrain and other layers of each tile")],
            );
            if sources.len() > 1 {
                let now: String = sources
                    .iter()
                    .find(|s| s["id"].as_i64() == Some(self.xf.x.tiles.source))
                    .and_then(|s| s["name"].as_str())
                    .unwrap_or("source")
                    .to_string();
                crate::theme::kit::ComboBox::from_id_salt("tile_source").selected_text(now).show_ui(ui, |ui| {
                    for source in &sources {
                        let id: i64 = source["id"].as_i64().unwrap_or(0);
                        if crate::theme::kit::selectable_label(
                            ui,
                            self.xf.x.tiles.source == id,
                            source["name"].as_str().unwrap_or("source"),
                        )
                        .clicked()
                        {
                            self.xf.x.tiles.source = id;
                            self.xf.x.tiles.scene_tile = -1;
                            self.xf.x.tiles.chosen = None;
                        }
                    }
                });
            }
        });
        if self.xf.x.tiles.tab == 1 {
            self.tile_set_page(ui, &info, acts);
            return;
        }
        ui.horizontal_wrapped(|ui| {
            for (index, (name, tip)) in TOOLS.iter().enumerate() {
                if crate::theme::kit::selectable_label(ui, self.xf.x.tiles.tool == index as u8, *name).on_hover_text(*tip).clicked() {
                    self.xf.x.tiles.tool = index as u8;
                    self.xf.paint = true;
                }
            }
        });
        if self.xf.x.tiles.tool == 5 {
            let sets: Vec<Value> = info["terrain_sets"].as_array().cloned().unwrap_or_default();
            ui.horizontal_wrapped(|ui| {
                if sets.is_empty() {
                    ui.label(
                        RichText::new("Add a terrain set on the Tile set page first.")
                            .size(crate::theme::text::BODY)
                            .color(theme::TEXT_MUTED),
                    );
                }
                for (set_at, set) in sets.iter().enumerate() {
                    for (terrain_at, terrain) in set["terrains"].as_array().into_iter().flatten().enumerate() {
                        let on: bool = self.xf.x.tiles.terrain_set == set_at as i64 && self.xf.x.tiles.terrain == terrain_at as i64;
                        if crate::theme::kit::selectable_label(ui, on, terrain["name"].as_str().unwrap_or("Terrain")).clicked() {
                            self.xf.x.tiles.terrain_set = set_at as i64;
                            self.xf.x.tiles.terrain = terrain_at as i64;
                        }
                    }
                }
            });
        }
        if self.xf.x.tiles.tool == 7 {
            let count: i64 = info["patterns"].as_i64().unwrap_or(0);
            ui.horizontal_wrapped(|ui| {
                if count == 0 {
                    ui.label(
                        RichText::new("Use Copy on a box of tiles to make a pattern.")
                            .size(crate::theme::text::BODY)
                            .color(theme::TEXT_MUTED),
                    );
                }
                for index in 0..count {
                    if crate::theme::kit::selectable_label(ui, self.xf.x.tiles.pattern == index, format!("Pattern {}", index + 1)).clicked()
                    {
                        self.xf.x.tiles.pattern = index;
                    }
                }
            });
        }
        if let Some(scenes) =
            sources.iter().find(|s| s["id"].as_i64() == Some(self.xf.x.tiles.source) && s["kind"].as_str() == Some("scenes"))
        {
            ui.horizontal_wrapped(|ui| {
                for scene in scenes["scenes"].as_array().into_iter().flatten() {
                    let id: i64 = scene["id"].as_i64().unwrap_or(0);
                    let name: &str = scene["path"].as_str().and_then(|p| p.rsplit('/').next()).unwrap_or("scene");
                    if crate::theme::kit::selectable_label(ui, self.xf.x.tiles.scene_tile == id, name).clicked() {
                        self.xf.x.tiles.scene_tile = id;
                        self.xf.paint = true;
                    }
                }
            });
        } else {
            self.xf.x.tiles.scene_tile = -1;
        }
    }

    fn tile_change(&self, acts: &mut Vec<Act>, action: &str, value: Value) {
        let at: (i64, i64) = self.xf.x.tiles.chosen.unwrap_or((-1, -1));
        acts.push(Act::Call("tileset_edit", json!([self.sel, action, self.xf.x.tiles.source, [at.0, at.1], value]), Rk::Mut));
    }

    fn tile_set_page(&mut self, ui: &mut egui::Ui, info: &Value, acts: &mut Vec<Act>) {
        let project: PathBuf = self.project().unwrap_or_default();
        ui.horizontal_wrapped(|ui| {
            for (label, action, key) in [
                ("+ Collision layer", "add_physics", "physics"),
                ("+ Navigation layer", "add_navigation", "navigation"),
                ("+ Shadow layer", "add_occlusion", "occlusion"),
            ] {
                if crate::theme::btn_any(ui, format!("{label} ({})", info[key].as_i64().unwrap_or(0))).clicked() {
                    self.tile_change(acts, action, Value::Null);
                }
            }
            if crate::theme::btn(ui, "+ Terrain set").clicked() {
                self.tile_change(acts, "add_terrain_set", Value::Null);
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (title, extensions, action, hint) in [
                ("Add a tile picture ▾", &["png", "jpg", "jpeg", "webp", "svg"][..], "add_atlas", "Another sheet of tiles"),
                ("Add a scene tile ▾", &["tscn", "scn"][..], "add_scene", "A whole scene placed like a tile"),
            ] {
                crate::theme::kit::menu_button(ui, title, |ui| {
                    egui::ScrollArea::vertical().max_height(240.0).min_scrolled_height(240.0).show(ui, |ui| {
                        for file in super::scene_ops::project_files(&project, extensions) {
                            if crate::ui::menu::item(ui, "", &file).clicked() {
                                self.tile_change(acts, action, json!(file));
                                ui.close();
                            }
                        }
                    });
                })
                .response
                .on_hover_text(hint);
            }
            if crate::theme::btn_any(ui, eframe::egui::RichText::new("Remove this source").color(crate::theme::DANGER)).clicked() {
                self.tile_change(acts, "remove_source", Value::Null);
                self.xf.x.tiles.started = false;
            }
        });
        for (set_at, set) in info["terrain_sets"].as_array().into_iter().flatten().enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("Terrain set {}", set_at + 1)).color(theme::TEXT_SECONDARY));
                let mode: i64 = set["mode"].as_i64().unwrap_or(0);
                let names: [&str; 3] = ["Corners and sides", "Corners", "Sides"];
                crate::theme::kit::ComboBox::from_id_salt(("terrain_mode", set_at)).selected_text(names[(mode as usize).min(2)]).show_ui(
                    ui,
                    |ui| {
                        for (index, name) in names.iter().enumerate() {
                            if crate::theme::kit::selectable_label(ui, mode == index as i64, *name).clicked() {
                                self.tile_change(acts, "terrain_mode", json!([set_at, index]));
                            }
                        }
                    },
                );
                for (terrain_at, terrain) in set["terrains"].as_array().into_iter().flatten().enumerate() {
                    let channel = |index: usize| terrain["color"][index].as_f64().unwrap_or(0.5) as f32;
                    let mut color: [f32; 3] = [channel(0), channel(1), channel(2)];
                    if crate::theme::kit::color_edit_button_rgb(ui, &mut color).changed() {
                        self.tile_change(acts, "terrain_color", json!([set_at, terrain_at, color[0], color[1], color[2]]));
                    }
                    let current: String = terrain["name"].as_str().unwrap_or("").to_string();
                    let id: egui::Id = egui::Id::unique(("terrain_name", set_at, terrain_at));
                    let mut name: String = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| current.clone());
                    let field = ui.add(crate::theme::kit::TextEdit::singleline(&mut name).desired_width(90.0));
                    if !field.has_focus() && !field.lost_focus() {
                        name = current.clone();
                    }
                    if field.lost_focus() && name != current {
                        self.tile_change(acts, "terrain_name", json!([set_at, terrain_at, name]));
                    }
                    ui.data_mut(|d| d.insert_temp(id, name));
                }
                if crate::theme::small(ui, "+ terrain").clicked() {
                    self.tile_change(acts, "add_terrain", json!(set_at));
                }
            });
        }
        let texture: Option<egui::TextureHandle> = self.xf.ttex.as_ref().map(|t| t.1.clone());
        let Some(texture) = texture else { return };
        let grid: (i64, i64) = (info["grid"][0].as_i64().unwrap_or(1).max(1), info["grid"][1].as_i64().unwrap_or(1).max(1));
        ui.horizontal_top(|ui| {
            let room: egui::Vec2 = vec2((ui.available_width() * 0.45).clamp(160.0, 460.0), 220.0);
            let natural: egui::Vec2 = texture.size_vec2();
            let size: egui::Vec2 = natural * (room.x / natural.x).min(room.y / natural.y).min(6.0);
            let (sheet, picked) = crate::theme::kit::hand_drawn(ui, size, Sense::click(), "Tile sheet");
            ui.painter().image(texture.id(), sheet, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), crate::theme::NO_TINT);
            let cell: egui::Vec2 = vec2(size.x / grid.0 as f32, size.y / grid.1 as f32);
            if let Some(at) = self.xf.x.tiles.chosen {
                let marked: Rect = Rect::from_min_size(sheet.min + vec2(at.0 as f32 * cell.x, at.1 as f32 * cell.y), cell);
                ui.painter().rect_stroke(marked, 0.0, Stroke::new(2.0, theme::ACCENT), StrokeKind::Inside);
            }
            if let Some(pointer) = picked.interact_pointer_pos().filter(|_| picked.clicked()) {
                let at: (i64, i64) = (
                    (((pointer.x - sheet.left()) / cell.x) as i64).clamp(0, grid.0 - 1),
                    (((pointer.y - sheet.top()) / cell.y) as i64).clamp(0, grid.1 - 1),
                );
                self.xf.x.tiles.chosen = Some(at);
                self.xf.x.tiles.points.clear();
                self.xf.poll_at = None;
            }
            ui.vertical(|ui| {
                egui::ScrollArea::vertical()
                    .id_salt("tile_data")
                    .max_height(220.0)
                    .show(ui, |ui| self.tile_data_form(ui, info, &texture, grid, acts));
            });
        });
    }

    fn tile_data_form(&mut self, ui: &mut egui::Ui, info: &Value, texture: &egui::TextureHandle, grid: (i64, i64), acts: &mut Vec<Act>) {
        let data: &Value = &info["data"];
        let Some(chosen) = self
            .xf
            .x
            .tiles
            .chosen
            .filter(|at| !data.is_null() && data["coords"][0].as_i64() == Some(at.0) && data["coords"][1].as_i64() == Some(at.1))
        else {
            ui.label(RichText::new("Click a tile on the sheet to set it up.").size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
            return;
        };
        let tile: (f32, f32) = (info["tile"][0].as_f64().unwrap_or(16.0) as f32, info["tile"][1].as_f64().unwrap_or(16.0) as f32);
        for layer in 0..info["physics"].as_i64().unwrap_or(0) {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("Collision {}", layer + 1));
                for (label, shape) in [("None", "none"), ("Full", "full"), ("Bottom half", "half"), ("Slope", "slope")] {
                    if crate::theme::small(ui, label).clicked() {
                        self.tile_change(acts, "collision", json!([layer, shape]));
                    }
                }
                let enough = self.xf.x.tiles.points.len() > 2;
                if crate::theme::enabled_group(ui, enough, "Draw at least three points", |ui| {
                    crate::theme::small(ui, "Use the drawn shape")
                })
                .inner
                .clicked()
                {
                    let points: Vec<[f32; 2]> = self.xf.x.tiles.points.iter().map(|p| [p.0, p.1]).collect();
                    self.tile_change(acts, "collision", json!([layer, "points", points]));
                    self.xf.x.tiles.points.clear();
                }
            });
        }
        if info["physics"].as_i64().unwrap_or(0) > 0 {
            let side: f32 = 120.0;
            let (board, drawn) =
                crate::theme::kit::hand_drawn(ui, vec2(side, side * tile.1 / tile.0.max(1.0)), Sense::click(), "Tile board");
            let uv: Rect = Rect::from_min_max(
                pos2(chosen.0 as f32 / grid.0 as f32, chosen.1 as f32 / grid.1 as f32),
                pos2((chosen.0 + 1) as f32 / grid.0 as f32, (chosen.1 + 1) as f32 / grid.1 as f32),
            );
            ui.painter().image(texture.id(), board, uv, crate::theme::NO_TINT);
            let place =
                |p: (f32, f32)| pos2(board.center().x + p.0 / tile.0 * board.width(), board.center().y + p.1 / tile.1 * board.height());
            for shape in data["shapes"].as_array().into_iter().flatten() {
                let outline: Vec<Pos2> = shape["points"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|p| place((p[0].as_f64().unwrap_or(0.0) as f32, p[1].as_f64().unwrap_or(0.0) as f32)))
                    .collect();
                if outline.len() > 2 {
                    ui.painter().add(egui::Shape::closed_line(outline, Stroke::new(1.8, crate::theme::GROUP_4)));
                }
            }
            let own: Vec<Pos2> = self.xf.x.tiles.points.iter().map(|p| place(*p)).collect();
            for point in &own {
                ui.painter().circle_filled(*point, 3.0, theme::ACCENT);
            }
            if own.len() > 1 {
                ui.painter().add(egui::Shape::line(own, Stroke::new(1.5, theme::ACCENT)));
            }
            if let Some(pointer) = drawn.interact_pointer_pos().filter(|_| drawn.clicked()) {
                let x: f32 = ((pointer.x - board.center().x) / board.width() * tile.0).round().clamp(-tile.0 * 0.5, tile.0 * 0.5);
                let y: f32 = ((pointer.y - board.center().y) / board.height() * tile.1).round().clamp(-tile.1 * 0.5, tile.1 * 0.5);
                self.xf.x.tiles.points.push((x, y));
            }
        }
        for (key, label, action) in [("navigation", "Walkable", "navigation"), ("occlusion", "Casts shadows", "occlusion")] {
            for (layer, on) in data[key].as_array().into_iter().flatten().enumerate() {
                let mut ticked: bool = on.as_bool() == Some(true);
                if crate::theme::kit::checkbox(ui, &mut ticked, format!("{label} (layer {})", layer + 1)).changed() {
                    self.tile_change(acts, action, json!([layer, ticked]));
                }
            }
        }
        let sets: Vec<Value> = info["terrain_sets"].as_array().cloned().unwrap_or_default();
        if !sets.is_empty() {
            let now_set: i64 = data["terrain_set"].as_i64().unwrap_or(-1);
            let now: i64 = data["terrain"].as_i64().unwrap_or(-1);
            ui.horizontal_wrapped(|ui| {
                ui.label("Terrain");
                if crate::theme::kit::selectable_label(ui, now_set < 0, "none").clicked() {
                    self.tile_change(acts, "terrain", json!([-1, -1]));
                }
                for (set_at, set) in sets.iter().enumerate() {
                    for (terrain_at, terrain) in set["terrains"].as_array().into_iter().flatten().enumerate() {
                        if crate::theme::kit::selectable_label(
                            ui,
                            now_set == set_at as i64 && now == terrain_at as i64,
                            terrain["name"].as_str().unwrap_or("?"),
                        )
                        .clicked()
                        {
                            self.tile_change(acts, "terrain", json!([set_at, terrain_at]));
                        }
                    }
                }
            });
            if now_set >= 0 && now >= 0 {
                ui.label(RichText::new("Neighbours that count as this terrain:").size(crate::theme::text::SMALL).color(theme::TEXT_MUTED));
                egui::Grid::new("terrain_bits").spacing([2.0, 2.0]).show(ui, |ui| {
                    for (index, bit) in data["bits"].as_array().into_iter().flatten().enumerate() {
                        let value: i64 = bit.as_i64().unwrap_or(-2);
                        if value == -2 {
                            ui.add_sized([26.0, 20.0], egui::Label::new(""));
                        } else {
                            let on: bool = value == now;
                            if ui.add_sized([26.0, 20.0], crate::theme::kit::Button::selectable(on, if on { "■" } else { "·" })).clicked()
                            {
                                let next: i64 = if on { -1 } else { now };
                                self.tile_change(acts, "bit", json!([index, next]));
                            }
                        }
                        if index % 3 == 2 {
                            ui.end_row();
                        }
                    }
                });
            }
        }
        let mut chance: f64 = data["probability"].as_f64().unwrap_or(1.0);
        ui.horizontal(|ui| {
            ui.label("Chance when picked at random");
            if ui.add(crate::theme::kit::DragValue::new(&mut chance).range(0.0..=1000.0).speed(0.02)).changed() {
                self.tile_change(acts, "probability", json!(chance));
            }
        });
    }

    pub(super) fn poll_handles(&mut self, is3d: bool) {
        let wanted: bool = is3d && !self.playing && !self.xf.nav.cinematic && has_handles(&self.sel_class());
        if !wanted {
            if !self.xf.x.handles.list.is_null() {
                self.xf.x.handles.list = Value::Null;
                self.xf.x.handles.adding = false;
            }
            return;
        }
        let busy: bool = self.view_drag.is_some() || self.xf.nav.is_busy();
        let wait: u128 = if busy { 120 } else { 500 };
        if self.xf.x.handles.asked_at.is_none_or(|at| at.elapsed().as_millis() >= wait) {
            self.xf.x.handles.asked_at = Some(Instant::now());
            let selected: String = self.sel.clone();
            self.call("handles", json!([selected]), Rk::Handles);
        }
    }

    pub(super) fn handle_under(&self, x: f32, y: f32, reach: f32) -> Option<String> {
        if self.xf.x.handles.list["path"].as_str() != Some(self.sel.as_str()) {
            return None;
        }
        self.xf.x.handles.list["handles"].as_array()?.iter().find_map(|handle| {
            let (hx, hy): (f32, f32) = (handle["x"].as_f64()? as f32, handle["y"].as_f64()? as f32);
            if (hx - x).abs() <= reach && (hy - y).abs() <= reach { handle["id"].as_str().map(String::from) } else { None }
        })
    }

    pub(super) fn draw_handles(&self, painter: &egui::Painter, to_screen: &dyn Fn(f32, f32) -> Pos2) {
        if self.xf.x.handles.list["path"].as_str() != Some(self.sel.as_str()) {
            return;
        }
        for handle in self.xf.x.handles.list["handles"].as_array().into_iter().flatten() {
            let at: Pos2 = to_screen(handle["x"].as_f64().unwrap_or(0.0) as f32, handle["y"].as_f64().unwrap_or(0.0) as f32);
            let active: bool = self.xf.x.handles.active.as_deref() == handle["id"].as_str();
            let square: Rect = Rect::from_center_size(at, vec2(9.0, 9.0));
            painter.rect_filled(square, 2.0, if active { theme::ACCENT } else { theme::TEXT });
            painter.rect_stroke(square, 2.0, Stroke::new(1.2, theme::ACCENT), StrokeKind::Outside);
        }
    }

    pub(super) fn bake_cards(&self, ui: &mut egui::Ui, acts: &mut Vec<Act>, class: &str) {
        let label: Option<(&str, &str)> = match class {
            "OccluderInstance3D" => Some(("Bake the occluder", "Builds a hidden shape that stops things behind walls being drawn")),
            "LightmapGI" => Some(("Bake the lightmap", "Stores the scene's still lighting in textures. This can take a while.")),
            "VoxelGI" => Some(("Bake the voxel lighting", "Stores bounced light for this box")),
            other if other.starts_with("CSG") => Some(("Make a mesh from this shape", "Adds an ordinary mesh node next to the CSG shape")),
            _ => None,
        };
        if let Some((title, tip)) = label {
            super::traits_card::card(ui, "Bake", super::kinds::Glyph::Sphere, |ui| {
                if crate::theme::btn_any(ui, title).on_hover_text(tip).clicked() {
                    acts.push(Act::Call("bake", json!([self.sel.clone()]), Rk::Toast));
                }
            });
        }
        if class == "Path3D" {
            super::traits_card::card(ui, "Path points", super::kinds::Glyph::Path, |ui| {
                let mut adding: bool = self.xf.x.handles.adding;
                if crate::theme::kit::checkbox(ui, &mut adding, "Click in the view to add points").changed() {
                    acts.push(Act::PathAdding(adding));
                }
            });
        }
    }
}
