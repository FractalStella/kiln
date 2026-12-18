//! One list body for every list dock (card 224): the same three views (Tiles, Names, Stroke list), the same plain
//! selected look and the same view button, each dock keeping its own choice between runs. A dock supplies its items and
//! draws their previews; this module decides where a cell, its preview and its name sit, so no list draws its own rows.
use crate::theme::{self, size};
use eframe::egui::{self, Pos2, Rect, pos2, vec2};
use serde::{Deserialize, Serialize};

/// How a list shows its items.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ListMode {
    /// A grid of cells, each a big preview over the name.
    Tiles,
    /// One row per item, the name only: the most items in the least room.
    Names,
    /// One row per item, a stroke-sized preview beside the name.
    #[default]
    Strokes,
}

impl ListMode {
    pub const ALL: [ListMode; 3] = [ListMode::Tiles, ListMode::Names, ListMode::Strokes];

    /// The icon of the view button and of this view's menu entry.
    pub fn glyph(self) -> &'static str {
        match self {
            ListMode::Tiles => "grid",
            ListMode::Names => "rows_compact",
            ListMode::Strokes => "rows_large",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ListMode::Tiles => "Tiles",
            ListMode::Names => "Names",
            ListMode::Strokes => "Stroke list",
        }
    }

    pub fn tip(self) -> &'static str {
        match self {
            ListMode::Tiles => "Big previews in a grid",
            ListMode::Names => "Names only, the most items in view",
            ListMode::Strokes => "A sample stroke beside each name",
        }
    }

    /// Whether this view draws a preview.
    pub fn previews(self) -> bool {
        self != ListMode::Names
    }

    /// The pixels a preview of this view is drawn at, and the largest brush or stroke size it draws (bigger ones are
    /// drawn at this size so the sample fits). `None` for Names.
    pub fn preview(self) -> Option<([usize; 2], f32)> {
        match self {
            ListMode::Tiles => Some((TILE_PREVIEW, TILE_SIZE_MAX)),
            ListMode::Names => None,
            ListMode::Strokes => Some((STROKE_PREVIEW, STROKE_SIZE_MAX)),
        }
    }
}

/// A tile's preview in pixels; its width follows the tile, so the texture is only the most it needs.
const TILE_PREVIEW: [usize; 2] = [224, 44];
const TILE_SIZE_MAX: f32 = 32.0;
const STROKE_PREVIEW: [usize; 2] = [120, 24];
const STROKE_SIZE_MAX: f32 = 16.0;
/// The narrowest a tile gets before the grid drops a column (a design size).
const TILE_MIN_W: f32 = 200.0;
/// The name's line under a tile's preview.
const TILE_NAME_H: f32 = 24.0;
/// How much of a stroke row its preview may take.
const STROKE_SHARE: f32 = 0.45;
/// The corner of a cell's selected or hovered fill.
const ROUND: f32 = 4.0;

fn mode_id(dock: &str) -> egui::Id {
    egui::Id::unique(("list_view_mode", dock))
}

/// The view `dock` shows, kept between runs.
pub fn mode(ctx: &egui::Context, dock: &str) -> ListMode {
    ctx.data_mut(|d| d.get_persisted::<ListMode>(mode_id(dock))).unwrap_or_default()
}

pub fn set_mode(ctx: &egui::Context, dock: &str, mode: ListMode) {
    ctx.data_mut(|d| d.insert_persisted(mode_id(dock), mode));
}

/// The view button: the current view's icon, opening a menu of the three. Returns the view in use.
pub fn mode_button(ui: &mut egui::Ui, dock: &str) -> ListMode {
    let ctx = ui.ctx().clone();
    let now = mode(&ctx, dock);
    let mut pick = now;
    theme::icon_menu(ui, now.glyph(), &format!("View: {}", now.label()), |ui| {
        for m in ListMode::ALL {
            if theme::icon_text_button(ui, m.glyph(), m.label(), m == now, m.tip()).clicked() {
                pick = m;
                ui.close();
            }
        }
    });
    if pick != now {
        set_mode(&ctx, dock, pick);
    }
    pick
}

/// The cells of a list in `room` wide: how many columns and how big a cell is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cells {
    pub cols: usize,
    pub cell: egui::Vec2,
}

/// Lays `mode`'s cells out across `room` points with `gap` between them. Pure.
pub fn cells(mode: ListMode, room: f32, gap: f32) -> Cells {
    match mode {
        ListMode::Tiles => {
            let cols = (((room + gap) / (TILE_MIN_W + gap)).floor() as usize).max(1);
            let w = (room - gap * (cols - 1) as f32) / cols as f32;
            Cells { cols, cell: vec2(w.max(0.0), TILE_PREVIEW[1] as f32 + TILE_NAME_H + gap) }
        }
        ListMode::Names => Cells { cols: 1, cell: vec2(room.max(0.0), size::ROW) },
        ListMode::Strokes => Cells { cols: 1, cell: vec2(room.max(0.0), size::ROW_TALL) },
    }
}

/// Where a cell's parts sit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Parts {
    /// The preview's rectangle, none in Names.
    pub preview: Option<Rect>,
    /// The left of the name, vertically centred on `name_y`.
    pub name_at: Pos2,
    /// The middle of the cell's trailing icon (a star), where the name has to stop short of.
    pub trailing: Pos2,
}

/// Places the parts of the cell `rect`. Pure.
pub fn parts(mode: ListMode, rect: Rect) -> Parts {
    let inset = size::GAP_S;
    let end = pos2(rect.right() - size::INSET - size::ICON / 2.0, rect.center().y);
    match mode {
        ListMode::Tiles => {
            let preview = Rect::from_min_size(rect.min + vec2(inset, inset), vec2(rect.width() - 2.0 * inset, TILE_PREVIEW[1] as f32));
            let y = preview.bottom() + TILE_NAME_H / 2.0 + inset / 2.0;
            Parts { preview: Some(preview), name_at: pos2(rect.left() + size::INSET, y), trailing: pos2(end.x, y) }
        }
        ListMode::Names => Parts { preview: None, name_at: pos2(rect.left() + size::INSET, rect.center().y), trailing: end },
        ListMode::Strokes => {
            let (w, h) = ((STROKE_PREVIEW[0] as f32).min(rect.width() * STROKE_SHARE), STROKE_PREVIEW[1] as f32);
            let preview = Rect::from_min_size(pos2(rect.left() + inset, rect.center().y - h / 2.0), vec2(w, h));
            Parts { preview: Some(preview), name_at: pos2(preview.right() + size::GAP_L, rect.center().y), trailing: end }
        }
    }
}

/// The cell's plain look: nothing at rest, a quiet fill under the pointer, the selected fill when it is the one in use.
/// No card behind each item and no dark well behind a preview: the preview draws on the panel.
pub fn backdrop(p: &egui::Painter, rect: Rect, selected: bool, hovered: bool) {
    if selected {
        p.rect_filled(rect, ROUND, theme::SELECTED);
        // The design guide's selected row: the fill plus an edge, so it still reads next to the hover fill.
        p.rect_filled(Rect::from_min_size(rect.min, vec2(size::SELECTED_EDGE, rect.height())), 0.0, theme::TEXT_SECONDARY);
    } else if hovered {
        p.rect_filled(rect, ROUND, theme::HOVER);
    }
}

/// `picture` shrunk to fit `well`, its shape kept; a picture smaller than the well keeps its size. Pure.
pub fn fitted(picture: egui::Vec2, well: egui::Vec2) -> egui::Vec2 {
    picture * (well.x / picture.x.max(1.0)).min(well.y / picture.y.max(1.0)).min(1.0)
}

/// Draws a preview texture centred in `well`, at its own size, shrunk to fit the well when it is bigger.
pub fn show_preview(p: &egui::Painter, well: Rect, tex: &egui::TextureHandle) {
    let s = tex.size_vec2();
    let img = Rect::from_center_size(well.center(), fitted(s, well.size()));
    p.image(tex.id(), img, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), theme::NO_TINT);
}

#[cfg(test)]
#[path = "../../tests/unit/ui/list_view/tests.rs"]
mod tests;
