//! One list body for every list of brushes, colours, sounds: the same three views (tiles, names, a sample beside the name),
//! the same chosen look and the same view button, each list keeping its own choice between runs. A list draws its
//! previews; this decides where a cell, its preview and its name sit.
use crate::menu::Item;
use crate::{Button, by_hand};
use egui::{Align, Color32, FontId, Painter, Pos2, Rect, Response, Sense, TextureHandle, Ui, Vec2, pos2, text::LayoutJob, vec2};
use kiln_look::colours::*;
use kiln_look::sizes::{ICON, ROW, ROW_TALL, gap, text};
use kiln_look::{Icon, State, states};

/// How a list shows its items.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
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
    pub fn icon(self) -> Icon {
        match self {
            ListMode::Tiles => Icon::Grid,
            ListMode::Names => Icon::RowsCompact,
            ListMode::Strokes => Icon::RowsLarge,
        }
    }

    /// Its name in the menu.
    pub fn label(self) -> &'static str {
        match self {
            ListMode::Tiles => "Tiles",
            ListMode::Names => "Names",
            ListMode::Strokes => "Stroke list",
        }
    }

    /// What it shows.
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

/// The button that shows the view in use and opens the menu of the three. The list keeps `mode`, in its own settings.
pub fn mode_button(ui: &mut Ui, mode: &mut ListMode) -> Response {
    let now = *mode;
    let mut out = Button::icon(now.icon(), format!("View: {}", now.label())).menu(ui, |ui| {
        for one in ListMode::ALL {
            Item::new(one.label()).tip(one.tip()).choose(ui, mode, one);
        }
    });
    if *mode != now {
        out.response.mark_changed();
    }
    out.response
}

/// The cells of a list in `room` wide: how many columns and how big a cell is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cells {
    pub cols: usize,
    pub cell: Vec2,
}

/// Lays `mode`'s cells out across `room` points with `gap` between them.
pub fn cells(mode: ListMode, room: f32, gap: f32) -> Cells {
    match mode {
        ListMode::Tiles => {
            let cols = (((room + gap) / (TILE_MIN_W + gap)).floor() as usize).max(1);
            let w = (room - gap * (cols - 1) as f32) / cols as f32;
            Cells { cols, cell: vec2(w.max(0.0), TILE_PREVIEW[1] as f32 + TILE_NAME_H + gap) }
        }
        ListMode::Names => Cells { cols: 1, cell: vec2(room.max(0.0), ROW) },
        ListMode::Strokes => Cells { cols: 1, cell: vec2(room.max(0.0), ROW_TALL) },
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

/// Places the parts of the cell `rect`.
pub fn parts(mode: ListMode, rect: Rect) -> Parts {
    let inset = gap::S;
    let end = pos2(rect.right() - gap::M - ICON / 2.0, rect.center().y);
    match mode {
        ListMode::Tiles => {
            let preview = Rect::from_min_size(rect.min + vec2(inset, inset), vec2(rect.width() - 2.0 * inset, TILE_PREVIEW[1] as f32));
            let y = preview.bottom() + TILE_NAME_H / 2.0 + inset / 2.0;
            Parts { preview: Some(preview), name_at: pos2(rect.left() + gap::M, y), trailing: pos2(end.x, y) }
        }
        ListMode::Names => Parts { preview: None, name_at: pos2(rect.left() + gap::M, rect.center().y), trailing: end },
        ListMode::Strokes => {
            let (w, h) = ((STROKE_PREVIEW[0] as f32).min(rect.width() * STROKE_SHARE), STROKE_PREVIEW[1] as f32);
            let preview = Rect::from_min_size(pos2(rect.left() + inset, rect.center().y - h / 2.0), vec2(w, h));
            Parts { preview: Some(preview), name_at: pos2(preview.right() + gap::L, rect.center().y), trailing: end }
        }
    }
}

/// The ground of a cell: a tile in the grid, a row in the lists.
pub fn ground(p: &Painter, mode: ListMode, rect: Rect, state: State) {
    match mode {
        ListMode::Tiles => states::tile(p, rect, state, Color32::TRANSPARENT),
        ListMode::Names | ListMode::Strokes => states::row(p, rect, state),
    }
}

/// A picture tile: the picture over its whole name, which wraps to a second line instead of being cut.
pub const PICTURE_TILE: Vec2 = vec2(104.0, 122.0);
/// A wide one, for pictures with the shape of a screen.
pub const WIDE_TILE: Vec2 = vec2(178.0, 126.0);
/// The room for the name.
const NAME_H: f32 = 34.0;

/// One picture tile. `picture` is None while it is still being drawn. Click to choose; it also reports drags.
pub fn picture_tile(ui: &mut Ui, name: &str, picture: Option<&TextureHandle>, selected: bool) -> Response {
    drawn_tile(ui, name, PICTURE_TILE, selected, |p, well| {
        if let Some(picture) = picture {
            show_preview(p, well, picture);
        }
    })
}

/// A tile of any size whose picture `draw` draws, in the room it gets.
pub fn drawn_tile(ui: &mut Ui, name: &str, size: Vec2, selected: bool, draw: impl FnOnce(&Painter, Rect)) -> Response {
    let resp = by_hand::area_chosen(ui, size, Sense::click_and_drag(), name, selected);
    let rect = resp.rect;
    let p = ui.painter();
    states::tile(p, rect, State::of(&resp, selected), CONTROL);
    states::focus_ring(ui, &resp);
    let above = Rect::from_min_size(rect.min, vec2(rect.width(), rect.height() - NAME_H));
    if ui.is_rect_visible(rect) {
        draw(p, above.shrink(gap::S));
    }
    let font = FontId::proportional(text::SMALL);
    let mut text = LayoutJob::simple(name.to_string(), font, TEXT, rect.width() - 2.0 * gap::S);
    text.halign = Align::Center;
    text.wrap.max_rows = 2;
    let text = p.layout_job(text);
    let is_cut = text.elided;
    let at = pos2(rect.center().x, above.bottom() + ((NAME_H - text.size().y) / 2.0).max(0.0));
    p.galley(at, text, TEXT);
    if is_cut { resp.on_hover_text(name) } else { resp }
}

/// `picture` shrunk to fit `well`, its shape kept; a picture smaller than the well keeps its size.
pub fn fitted(picture: Vec2, well: Vec2) -> Vec2 {
    picture * (well.x / picture.x.max(1.0)).min(well.y / picture.y.max(1.0)).min(1.0)
}

/// Draws a preview texture centred in `well`, at its own size, shrunk to fit the well when it is bigger.
pub fn show_preview(p: &Painter, well: Rect, tex: &TextureHandle) {
    let s = tex.resolution_vec2();
    let img = Rect::from_center_size(well.center(), fitted(s, well.size()));
    p.image(tex.id(), img, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), NO_TINT);
}
