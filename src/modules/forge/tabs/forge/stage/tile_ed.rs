use super::*;
use eframe::egui::{Pos2, Rect, Stroke, StrokeKind, vec2};

/// What the pointer does on a tile layer.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub enum TileTool {
    #[default]
    Paint,
    Line,
    Box,
    Fill,
    Erase,
    Pick,
    Terrain,
    Copy,
    Stamp,
}

/// The tile tools as the row above the scene shows them: icon, name, what it does.
pub const TOOLS: [(TileTool, &str, &str, &str); 9] = [
    (TileTool::Paint, "brush", "Paint", "Place the picked tile. Hold Shift to erase"),
    (TileTool::Line, "edge", "Line", "Drag a straight line of tiles"),
    (TileTool::Box, "box", "Box", "Drag a filled box of tiles"),
    (TileTool::Fill, "bucket", "Fill", "Replace every joined tile of the same kind"),
    (TileTool::Erase, "eraser", "Erase", "Take tiles away"),
    (TileTool::Pick, "nib", "Pick", "Click a tile in the view to paint with it"),
    (TileTool::Terrain, "sculpt", "Terrain", "Paint a terrain: the right edge tiles are chosen for you"),
    (TileTool::Copy, "copy", "Copy", "Drag a box to keep it as a pattern"),
    (TileTool::Stamp, "instance", "Stamp", "Place the picked pattern"),
];

#[derive(Default)]
pub struct Tiles {
    pub tool: TileTool,
    /// The Tiles tab shows the tile set's setup instead of the tiles to paint with.
    pub setup: bool,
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
    /// The tile layer all this was picked for.
    pub layer: String,
}

/// The dots in the 3D view that a node is shaped with.
pub struct Handles {
    pub list: Value,
    pub asked_at: Option<Instant>,
    pub active: Option<String>,
    /// Whether the bones of a skeleton, and how far a light or sound reaches, show theirs.
    pub bones: bool,
    pub range: bool,
}

impl Default for Handles {
    fn default() -> Self {
        Handles { list: Value::Null, asked_at: None, active: None, bones: true, range: true }
    }
}

impl Handles {
    fn shown_for(&self, class: &str) -> bool {
        match class {
            "Skeleton3D" => self.bones,
            "OmniLight3D" | "SpotLight3D" | "AudioStreamPlayer3D" => self.range,
            _ => matches!(class, "Path3D" | "CSGBox3D" | "CSGSphere3D" | "CSGCylinder3D" | "CollisionShape3D" | "NavigationObstacle3D"),
        }
    }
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

    /// Another tile layer is selected: it has tiles of its own, so nothing picked for the last one is placed on it.
    pub(super) fn tile_layer_sync(&mut self) {
        if self.xf.x.tiles.layer == self.sel || !super::kinds::is_a(&self.sel_class(), "TileMapLayer") {
            return;
        }
        let (tool, setup) = (self.xf.x.tiles.tool, self.xf.x.tiles.setup);
        self.xf.x.tiles = Tiles { tool, setup, layer: self.sel.clone(), source: -1, scene_tile: -1, ..Default::default() };
        (self.xf.tsel, self.xf.tinfo) = ((0, 0), Value::Null);
    }

    /// Whether a click or drag in the view goes to the tile tool.
    pub(super) fn painting_tiles(&self) -> bool {
        self.xf.paint && super::kinds::is_a(&self.sel_class(), "TileMapLayer")
    }

    fn tile_shape(&mut self, shape: &str, from: (f32, f32), to: (f32, f32), erase: bool) {
        let args: Value = self.tile_args(shape, from, to, erase);
        self.call("tile_shape", args, if shape == "pick" { Rk::TilePick } else { Rk::Mut });
    }

    /// One tile at a time, within the stroke that `tile_begin` opened.
    fn tile_dab(&mut self, at: (f32, f32), erase: bool) {
        let source: i64 = if self.xf.x.tiles.started { self.xf.x.tiles.source } else { -1 };
        let tile: (i64, i64) = self.xf.tsel;
        self.call("tile_paint", json!([self.sel, at.0, at.1, tile.0, tile.1, erase, self.xf.x.autotile, source]), Rk::Quiet);
    }

    pub(super) fn tile_press(&mut self, at: (f32, f32), shift: bool) {
        let (tool, scene) = (self.xf.x.tiles.tool, self.xf.x.tiles.scene_tile >= 0);
        let erase = shift || tool == TileTool::Erase;
        self.xf.x.tiles.from = Some(at);
        self.xf.x.tiles.to = at;
        match tool {
            TileTool::Paint | TileTool::Erase if !scene => {
                self.call("tile_begin", json!([self.sel]), Rk::Quiet);
                self.tile_dab(at, erase);
            }
            TileTool::Paint | TileTool::Erase => self.tile_shape("line", at, at, erase),
            TileTool::Fill => self.tile_shape("fill", at, at, erase),
            TileTool::Stamp => self.tile_shape("stamp", at, at, erase),
            TileTool::Pick => self.tile_shape("pick", at, at, erase),
            TileTool::Terrain => self.tile_shape("terrain", at, at, erase),
            // A shape is placed when it is let go.
            TileTool::Line | TileTool::Box | TileTool::Copy => {}
        }
    }

    pub(super) fn tile_move(&mut self, at: (f32, f32), shift: bool) {
        let (tool, scene) = (self.xf.x.tiles.tool, self.xf.x.tiles.scene_tile >= 0);
        let erase = shift || tool == TileTool::Erase;
        let before: (f32, f32) = std::mem::replace(&mut self.xf.x.tiles.to, at);
        match tool {
            TileTool::Paint | TileTool::Erase if !scene => self.tile_dab(at, erase),
            TileTool::Paint | TileTool::Erase => self.tile_shape("line", before, at, erase),
            TileTool::Terrain => self.tile_shape("terrain", before, at, erase),
            _ => {}
        }
    }

    pub(super) fn tile_release(&mut self, shift: bool) {
        let Some(from) = self.xf.x.tiles.from.take() else { return };
        let to: (f32, f32) = self.xf.x.tiles.to;
        match self.xf.x.tiles.tool {
            TileTool::Paint | TileTool::Erase if self.xf.x.tiles.scene_tile < 0 => self.call("tile_end", json!([self.sel]), Rk::Quiet),
            TileTool::Line => self.tile_shape("line", from, to, shift),
            TileTool::Box => self.tile_shape("rect", from, to, shift),
            TileTool::Copy => self.tile_shape("copy", from, to, shift),
            _ => {}
        }
        self.need_refresh = true;
    }

    pub(super) fn draw_tile_drag(&self, painter: &egui::Painter, to_screen: &dyn Fn(f32, f32) -> Pos2) {
        let Some(from) = self.xf.x.tiles.from else { return };
        let to: (f32, f32) = self.xf.x.tiles.to;
        let (a, b): (Pos2, Pos2) = (to_screen(from.0, from.1), to_screen(to.0, to.1));
        match self.xf.x.tiles.tool {
            TileTool::Line => {
                painter.line_segment([a, b], Stroke::new(2.0, theme::ACCENT));
            }
            TileTool::Box | TileTool::Copy => {
                let area: Rect = Rect::from_two_pos(a, b);
                painter.rect_filled(area, 0.0, theme::ACCENT.gamma_multiply(0.15));
                painter.rect_stroke(area, 0.0, Stroke::new(1.5, theme::ACCENT), StrokeKind::Inside);
            }
            _ => {}
        }
    }

    pub(super) fn poll_handles(&mut self, is3d: bool) {
        let wanted: bool = is3d && !self.playing && !self.xf.nav.cinematic && self.xf.x.handles.shown_for(&self.sel_class());
        if !wanted {
            if !self.xf.x.handles.list.is_null() {
                self.xf.x.handles.list = Value::Null;
            }
            return;
        }
        let busy: bool = self.view_drag.is_some() || self.xf.nav.is_busy();
        let wait: u128 = if busy { 120 } else { 500 };
        if self.xf.x.handles.asked_at.is_none_or(|at| at.elapsed().as_millis() >= wait) {
            self.xf.x.handles.asked_at = Some(Instant::now());
            // Which handles of a path show follows its tool.
            let shown = match self.xf.x.poly.tool {
                super::poly_edit::PointTool::Curve => "curve",
                super::poly_edit::PointTool::Tilt => "tilt",
                _ => "",
            };
            self.call("handles", json!([self.sel, shown]), Rk::Handles);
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
        let handles: &[Value] = self.xf.x.handles.list["handles"].as_array().map_or(&[], Vec::as_slice);
        let place = |handle: &Value, x: &str, y: &str| Some(to_screen(handle[x].as_f64()? as f32, handle[y].as_f64()? as f32));
        let line = Stroke::new(1.0, theme::ACCENT);
        // An obstacle has no lines of its own in the view. With a point behind the camera its outline would be wrong.
        let whole = handles.iter().enumerate().all(|(index, handle)| handle["id"].as_str() == Some(&format!("point:{index}")));
        if whole && self.sel_class() == "NavigationObstacle3D" {
            painter.add(egui::Shape::closed_line(handles.iter().filter_map(|handle| place(handle, "x", "y")).collect(), line));
        }
        for handle in handles {
            let Some(at) = place(handle, "x", "y") else { continue };
            if let Some(from) = place(handle, "fx", "fy") {
                painter.line_segment([from, at], line);
            }
            let active: bool = self.xf.x.handles.active.as_deref() == handle["id"].as_str();
            let square: Rect = Rect::from_center_size(at, vec2(9.0, 9.0));
            painter.rect_filled(square, 2.0, if active { theme::ACCENT } else { theme::TEXT });
            painter.rect_stroke(square, 2.0, Stroke::new(1.2, theme::ACCENT), StrokeKind::Outside);
        }
    }
}
