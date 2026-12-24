//! The Tiles tab: the tiles to paint with, and the setup of the tile set. The tools themselves are in the row above
//! the scene (`tool_row.rs`), and what they do in `tile_ed.rs`.
use super::tile_ed::TileTool;
use super::*;
use crate::theme::{Slots, size};
use eframe::egui::{Pos2, Rect, RichText, Sense, Stroke, StrokeKind, pos2, vec2};

/// How much a sheet of tiles is enlarged at most.
const MOST_ZOOM: f32 = 6.0;
/// The share of the width the sheet has beside the setup of a tile, and the least it is wide and high.
const SHEET_SHARE: f32 = 0.45;
const SHEET_LEAST: f32 = 160.0;

/// Draws the sheet as large as fits in `room`, with its grid and the `picked` tile lit; returns the tile clicked.
fn tile_sheet(
    ui: &mut egui::Ui,
    texture: &egui::TextureHandle,
    grid: (i64, i64),
    picked: Option<(i64, i64)>,
    room: egui::Vec2,
) -> Option<(i64, i64)> {
    let natural = texture.size_vec2();
    let area = natural * (room.x / natural.x).min(room.y / natural.y).min(MOST_ZOOM);
    let (rect, resp) = theme::kit::hand_drawn(ui, area, Sense::click(), "Tile sheet");
    let p = ui.painter();
    p.image(texture.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), theme::NO_TINT);
    let cell = vec2(area.x / grid.0 as f32, area.y / grid.1 as f32);
    let line = Stroke::new(theme::BORDER_WIDTH, theme::a(theme::TEXT, 50));
    for x in 0..=grid.0 {
        p.vline(rect.left() + x as f32 * cell.x, rect.y_range(), line);
    }
    for y in 0..=grid.1 {
        p.hline(rect.x_range(), rect.top() + y as f32 * cell.y, line);
    }
    if let Some(at) = picked {
        let marked = Rect::from_min_size(rect.min + vec2(at.0 as f32, at.1 as f32) * cell, cell);
        p.rect_stroke(marked, 0.0, Stroke::new(2.0, theme::ACCENT), StrokeKind::Inside);
    }
    let at = resp.interact_pointer_pos().filter(|_| resp.clicked())? - rect.min;
    Some((((at.x / cell.x) as i64).clamp(0, grid.0 - 1), ((at.y / cell.y) as i64).clamp(0, grid.1 - 1)))
}

impl Engine {
    pub(super) fn tiles_panel(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        if !super::kinds::is_a(&self.sel_class(), "TileMapLayer") {
            theme::empty_note(ui, "grid", "No tile layer selected", "Select a TileMapLayer node to paint on it.");
            return;
        }
        let info: Value = self.xf.tinfo.clone();
        if info.is_null() {
            ui.spinner();
            return;
        }
        if info["has_set"].as_bool() != Some(true) {
            self.first_tile_set(ui, acts);
            return;
        }
        if !self.xf.x.tiles.started {
            self.xf.x.tiles.started = true;
            self.xf.x.tiles.scene_tile = -1;
            self.xf.x.tiles.source = info["source"].as_i64().unwrap_or(-1);
        }
        self.tiles_bar(ui, &info);
        let setup = self.xf.x.tiles.setup;
        // Its own place for each page, so they do not share a scroll position.
        egui::ScrollArea::vertical().id_salt(("tiles_page", setup)).auto_shrink([false, false]).show_viewport(ui, |ui, view| {
            if setup {
                self.tile_set_page(ui, &info, acts);
            } else {
                self.tile_choices(ui, &info, view.height());
            }
        });
    }

    /// A layer without tiles: makes its first tile set from a picture.
    fn first_tile_set(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        theme::note(ui, theme::Tone::Teal, "This layer has no tiles yet. Pick a sprite sheet and the size of one tile.");
        ui.horizontal_wrapped(|ui| {
            self.img_combo(ui, "tile_img");
            ui.add(theme::kit::DragValue::new(&mut self.xf.tw.0).range(1..=512).prefix("w "));
            ui.add(theme::kit::DragValue::new(&mut self.xf.tw.1).range(1..=512).prefix("h "));
            if theme::primary_button(ui, "", "Make tile set", "Cut the picture into tiles").clicked() && !self.xf.pick_img.is_empty() {
                let args = json!([self.sel, self.xf.pick_img, self.xf.tw.0, self.xf.tw.1]);
                acts.push(Act::Call("tileset_make", args, Rk::Mut));
            }
        });
    }

    fn tiles_bar(&mut self, ui: &mut egui::Ui, info: &Value) {
        let this = std::cell::RefCell::new(self);
        let slots = Slots {
            left: Some(Box::new(|ui| {
                let this = &mut *this.borrow_mut();
                let pages =
                    [(false, "Paint", "The tiles to paint with"), (true, "Tile set", "Collision, terrain and other layers of each tile")];
                theme::segmented(ui, &mut this.xf.x.tiles.setup, &pages);
                this.source_picker(ui, info);
            })),
            right: Some(Box::new(|ui| {
                let this = &mut *this.borrow_mut();
                if !this.xf.x.tiles.setup {
                    let tip =
                        "A placed tile takes the right piece of the sheet's first row (16 tiles, one for each way its neighbours can lie)";
                    theme::kit::checkbox(ui, &mut this.xf.x.autotile, "Autotile").on_hover_text(tip);
                    let count = info["cells"].as_i64().unwrap_or(0);
                    theme::fact(ui, "tiles", crate::util::text::pl(format!("{count} tile(s) in this layer")));
                }
            })),
            centre: None,
        };
        theme::bar(ui, "forge_tiles_bar", size::BAR, slots);
    }

    /// Which sheet or scenes of the tile set show, when it has several.
    fn source_picker(&mut self, ui: &mut egui::Ui, info: &Value) {
        let sources: Vec<(i64, &str)> = info["sources"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|source| (source["id"].as_i64().unwrap_or(0), source["name"].as_str().unwrap_or("source")))
            .collect();
        if sources.len() < 2 {
            return;
        }
        let now = sources.iter().find(|source| source.0 == self.xf.x.tiles.source).map_or("source", |source| source.1);
        theme::kit::ComboBox::from_id_salt("tile_source").selected_text(now).show_ui(ui, |ui| {
            for (id, name) in &sources {
                if theme::kit::selectable_label(ui, self.xf.x.tiles.source == *id, *name).clicked() {
                    self.xf.x.tiles.source = *id;
                    self.xf.x.tiles.scene_tile = -1;
                    self.xf.x.tiles.chosen = None;
                    self.xf.poll_at = None;
                }
            }
        });
    }

    /// Paints with what was just chosen.
    fn paint_with_it(&mut self) {
        self.xf.paint = true;
        if !matches!(self.xf.x.tiles.tool, TileTool::Line | TileTool::Box | TileTool::Fill) {
            self.xf.x.tiles.tool = TileTool::Paint;
        }
    }

    /// What the tile tool in hand places: terrains, patterns, scenes, or the tiles of the sheet.
    fn tile_choices(&mut self, ui: &mut egui::Ui, info: &Value, height: f32) {
        let hint = |ui: &mut egui::Ui, text: &str| ui.label(RichText::new(text).color(theme::TEXT_MUTED));
        match self.xf.x.tiles.tool {
            TileTool::Terrain => {
                let sets = info["terrain_sets"].as_array().into_iter().flatten().enumerate();
                let terrains: Vec<(i64, i64, &str)> = sets
                    .flat_map(|(set_at, set)| {
                        let terrains = set["terrains"].as_array().into_iter().flatten().enumerate();
                        terrains.map(move |(at, terrain)| (set_at as i64, at as i64, terrain["name"].as_str().unwrap_or("Terrain")))
                    })
                    .collect();
                if terrains.is_empty() {
                    hint(ui, "Add a terrain on the Tile set page first.");
                }
                ui.horizontal_wrapped(|ui| {
                    let tiles = &mut self.xf.x.tiles;
                    for (set, terrain, name) in terrains {
                        if theme::kit::selectable_label(ui, (tiles.terrain_set, tiles.terrain) == (set, terrain), name).clicked() {
                            (tiles.terrain_set, tiles.terrain) = (set, terrain);
                        }
                    }
                });
            }
            TileTool::Stamp => {
                let count: i64 = info["patterns"].as_i64().unwrap_or(0);
                if count == 0 {
                    hint(ui, "Drag a box with Copy to make a pattern.");
                }
                ui.horizontal_wrapped(|ui| {
                    for index in 0..count {
                        theme::kit::selectable_value(ui, &mut self.xf.x.tiles.pattern, index, format!("Pattern {}", index + 1));
                    }
                });
            }
            _ => self.source_tiles(ui, info, height),
        }
    }

    /// The scenes or the sheet of the source that shows.
    fn source_tiles(&mut self, ui: &mut egui::Ui, info: &Value, height: f32) {
        let mut sources = info["sources"].as_array().into_iter().flatten();
        let source = sources.find(|source| source["id"].as_i64() == Some(self.xf.x.tiles.source));
        if let Some(source) = source.filter(|source| source["kind"].as_str() == Some("scenes")) {
            ui.horizontal_wrapped(|ui| {
                for scene in source["scenes"].as_array().into_iter().flatten() {
                    let id: i64 = scene["id"].as_i64().unwrap_or(0);
                    let name: &str = scene["path"].as_str().and_then(|p| p.rsplit('/').next()).unwrap_or("scene");
                    if theme::kit::selectable_label(ui, self.xf.x.tiles.scene_tile == id, name).clicked() {
                        self.xf.x.tiles.scene_tile = id;
                        self.paint_with_it();
                    }
                }
            });
            return;
        }
        self.xf.x.tiles.scene_tile = -1;
        let Some((texture, grid)) = self.tile_sheet_texture(ui.ctx()) else { return };
        if let Some(at) = tile_sheet(ui, &texture, grid, Some(self.xf.tsel), vec2(ui.available_width(), height.max(SHEET_LEAST))) {
            self.xf.tsel = at;
            self.paint_with_it();
        }
    }

    /// The picture of the source that shows, and how many tiles it has across and down.
    fn tile_sheet_texture(&mut self, ctx: &egui::Context) -> Option<(egui::TextureHandle, (i64, i64))> {
        let path: String = self.xf.tinfo["texture"].as_str().filter(|path| !path.is_empty())?.to_string();
        if self.xf.ttex.as_ref().is_none_or(|(of, _)| *of != path) {
            let picture = crate::imgfmt::open(self.project()?.join(path.trim_start_matches("res://"))).ok()?.to_rgba8();
            let area = [picture.width() as usize, picture.height() as usize];
            let texture = crate::ui::texture::upload(ctx, "tile_palette", area, picture.as_raw(), egui::TextureOptions::NEAREST);
            self.xf.ttex = Some((path, texture));
        }
        let count = |axis: usize| self.xf.tinfo["grid"][axis].as_i64().unwrap_or(1).max(1);
        Some((self.xf.ttex.as_ref()?.1.clone(), (count(0), count(1))))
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
                if theme::btn_any(ui, format!("{label} ({})", info[key].as_i64().unwrap_or(0))).clicked() {
                    self.tile_change(acts, action, Value::Null);
                }
            }
            if theme::btn(ui, "+ Terrain set").clicked() {
                self.tile_change(acts, "add_terrain_set", Value::Null);
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (title, extensions, action, hint) in [
                ("Add a tile picture ▾", &["png", "jpg", "jpeg", "webp", "svg"][..], "add_atlas", "Another sheet of tiles"),
                ("Add a scene tile ▾", &["tscn", "scn"][..], "add_scene", "A whole scene placed like a tile"),
            ] {
                theme::kit::menu_button(ui, title, |ui| {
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
            if theme::btn_any(ui, eframe::egui::RichText::new("Remove this source").color(theme::DANGER)).clicked() {
                self.tile_change(acts, "remove_source", Value::Null);
                self.xf.x.tiles.started = false;
            }
        });
        for (set_at, set) in info["terrain_sets"].as_array().into_iter().flatten().enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("Terrain set {}", set_at + 1)).color(theme::TEXT_SECONDARY));
                let mode: i64 = set["mode"].as_i64().unwrap_or(0);
                let names: [&str; 3] = ["Corners and sides", "Corners", "Sides"];
                theme::kit::ComboBox::from_id_salt(("terrain_mode", set_at)).selected_text(names[(mode as usize).min(2)]).show_ui(
                    ui,
                    |ui| {
                        for (index, name) in names.iter().enumerate() {
                            if theme::kit::selectable_label(ui, mode == index as i64, *name).clicked() {
                                self.tile_change(acts, "terrain_mode", json!([set_at, index]));
                            }
                        }
                    },
                );
                for (terrain_at, terrain) in set["terrains"].as_array().into_iter().flatten().enumerate() {
                    let channel = |index: usize| terrain["color"][index].as_f64().unwrap_or(0.5) as f32;
                    let mut color: [f32; 3] = [channel(0), channel(1), channel(2)];
                    if crate::ui::colour::button(ui, &mut color).changed() {
                        self.tile_change(acts, "terrain_color", json!([set_at, terrain_at, color[0], color[1], color[2]]));
                    }
                    let current: String = terrain["name"].as_str().unwrap_or("").to_string();
                    let id: egui::Id = egui::Id::unique(("terrain_name", set_at, terrain_at));
                    let mut name: String = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| current.clone());
                    let field = ui.add(theme::kit::TextEdit::singleline(&mut name).desired_width(90.0));
                    if !field.has_focus() && !field.lost_focus() {
                        name = current.clone();
                    }
                    if field.lost_focus() && name != current {
                        self.tile_change(acts, "terrain_name", json!([set_at, terrain_at, name]));
                    }
                    ui.data_mut(|d| d.insert_temp(id, name));
                }
                if theme::small(ui, "+ terrain").clicked() {
                    self.tile_change(acts, "add_terrain", json!(set_at));
                }
            });
        }
        let Some((texture, grid)) = self.tile_sheet_texture(ui.ctx()) else { return };
        ui.horizontal_top(|ui| {
            let room = vec2((ui.available_width() * SHEET_SHARE).max(SHEET_LEAST), SHEET_LEAST);
            if let Some(at) = tile_sheet(ui, &texture, grid, self.xf.x.tiles.chosen, room) {
                self.xf.x.tiles.chosen = Some(at);
                self.xf.x.tiles.points.clear();
                self.xf.poll_at = None;
            }
            ui.vertical(|ui| self.tile_data_form(ui, info, &texture, grid, acts));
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
            ui.label(RichText::new("Click a tile on the sheet to set it up.").size(theme::text::BODY).color(theme::TEXT_MUTED));
            return;
        };
        let tile: (f32, f32) = (info["tile"][0].as_f64().unwrap_or(16.0) as f32, info["tile"][1].as_f64().unwrap_or(16.0) as f32);
        for layer in 0..info["physics"].as_i64().unwrap_or(0) {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("Collision {}", layer + 1));
                for (label, shape) in [("None", "none"), ("Full", "full"), ("Bottom half", "half"), ("Slope", "slope")] {
                    if theme::small(ui, label).clicked() {
                        self.tile_change(acts, "collision", json!([layer, shape]));
                    }
                }
                let enough = self.xf.x.tiles.points.len() > 2;
                if theme::enabled_group(ui, enough, "Draw at least three points", |ui| theme::small(ui, "Use the drawn shape"))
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
            let (board, drawn) = theme::kit::hand_drawn(ui, vec2(side, side * tile.1 / tile.0.max(1.0)), Sense::click(), "Tile board");
            let uv: Rect = Rect::from_min_max(
                pos2(chosen.0 as f32 / grid.0 as f32, chosen.1 as f32 / grid.1 as f32),
                pos2((chosen.0 + 1) as f32 / grid.0 as f32, (chosen.1 + 1) as f32 / grid.1 as f32),
            );
            ui.painter().image(texture.id(), board, uv, theme::NO_TINT);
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
                    ui.painter().add(egui::Shape::closed_line(outline, Stroke::new(1.8, theme::GROUP_4)));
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
                if theme::kit::checkbox(ui, &mut ticked, format!("{label} (layer {})", layer + 1)).changed() {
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
                if theme::kit::selectable_label(ui, now_set < 0, "none").clicked() {
                    self.tile_change(acts, "terrain", json!([-1, -1]));
                }
                for (set_at, set) in sets.iter().enumerate() {
                    for (terrain_at, terrain) in set["terrains"].as_array().into_iter().flatten().enumerate() {
                        if theme::kit::selectable_label(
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
                ui.label(RichText::new("Neighbours that count as this terrain:").size(theme::text::SMALL).color(theme::TEXT_MUTED));
                egui::Grid::new("terrain_bits").spacing([2.0, 2.0]).show(ui, |ui| {
                    for (index, bit) in data["bits"].as_array().into_iter().flatten().enumerate() {
                        let value: i64 = bit.as_i64().unwrap_or(-2);
                        if value == -2 {
                            ui.add_sized([26.0, 20.0], egui::Label::new(""));
                        } else {
                            let on: bool = value == now;
                            if ui.add_sized([26.0, 20.0], theme::kit::Button::selectable(on, if on { "■" } else { "·" })).clicked() {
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
            if ui.add(theme::kit::DragValue::new(&mut chance).range(0.0..=1000.0).speed(0.02)).changed() {
                self.tile_change(acts, "probability", json!(chance));
            }
        });
    }
}
