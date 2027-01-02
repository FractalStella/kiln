//! Dragging layers in the list: where the pointer would put them, what shows meanwhile, and the drop.
use egui::{CursorIcon, Id as WidgetId, LayerId, Order, Painter, Pos2, Rect, Stroke, StrokeKind, Ui, pos2, vec2};
use kiln_base::text::count;
use kiln_controls::keyboard;
use kiln_controls::list::ghost;
use kiln_controls::list::row::INDENT;
use kiln_layers::{Layers, Place};
use kiln_look::Icon;
use kiln_look::colours::{DOCK, TEXT, faded};
use kiln_look::sizes::{ROW_TALL, SELECTED_EDGE, gap};
use kiln_look::states::{DropEdge, drop_line};
use kiln_nodes::id::Id;
use kiln_work::pointer::Pointer;

/// A layer in the list: its row, and where what is at its level begins at the left.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Listed {
    pub id: Id,
    pub rect: Rect,
    pub level: f32,
}

/// Where the dragged layers go: next to this layer, or into it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Landing {
    pub to: Id,
    pub place: Place,
}

/// The part of the row of a folder, at its top and at its bottom, where things land beside it and not in it.
const FOLDER_EDGE: f32 = 0.25;
/// The dot at the start of the line, which says at what level things land.
const DOT: f32 = 3.0;
/// How much of the dragged rows is hidden, of 255.
const FADE: u8 = 150;
/// How far the list scrolls in a frame while the pointer is at its end.
const SCROLL: f32 = 8.0;

/// The folder that this layer, or folder, is the lowest thing of.
fn ends(layers: &Layers, id: Id) -> Option<Id> {
    let folder = layers.get(id)?.folder?;
    let lowest = |id: Id| layers.with_inside(id).first().map(|layer| layer.id);
    (lowest(folder) == lowest(id)).then_some(folder)
}

/// Where things land that are dropped here. The upper half of a layer is over it and the lower half under it; a folder takes
/// them in, but for its edges. Under the last thing in a folder, further to the left is out of that folder.
pub(crate) fn landing(layers: &Layers, rows: &[Listed], is_folded: impl Fn(Id) -> bool, at: Pos2) -> Option<Landing> {
    // Above the list is the top row, and under it the last one.
    let row = rows.iter().find(|row| at.y < row.rect.bottom()).or(rows.last())?;
    let down = (at.y - row.rect.top()) / row.rect.height();
    let is_folder = layers.get(row.id)?.is_folder();
    let place = match (is_folder, is_folded(row.id)) {
        (true, _) if down < FOLDER_EDGE => Place::Above,
        (true, true) if down > 1.0 - FOLDER_EDGE => Place::Below,
        (true, _) => Place::Into,
        (false, _) if down < 0.5 => Place::Above,
        (false, _) => Place::Below,
    };
    let (mut to, mut level) = (row.id, row.level);
    if place == Place::Below {
        while at.x < level
            && let Some(folder) = ends(layers, to)
        {
            (to, level) = (folder, level - INDENT);
        }
    }
    Some(Landing { to, place })
}

/// Shows where the layers land that are dragged with the one in `held`, and gives the drop in the frame in which the button goes
/// up. Call it after the rows, in what scrolls them. `dragged` are all that go along, the topmost first.
pub(crate) fn drop(
    ui: &mut Ui,
    layers: &Layers,
    rows: &[Listed],
    dragged: &[Id],
    is_folded: impl Fn(Id) -> bool,
    held: &mut bool,
) -> Option<Landing> {
    let ctx = ui.ctx().clone();
    if keyboard::pressed(&ctx, egui::Key::Escape) {
        *held = false;
        return None;
    }
    let pointer = Pointer::of(&ctx).pos;
    let goes_along = |id: Id| dragged.iter().any(|own| *own == id || layers.is_inside(id, *own));
    let lands = pointer.and_then(|at| landing(layers, rows, is_folded, at)).filter(|landing| !goes_along(landing.to));
    ctx.set_cursor_icon(CursorIcon::Grabbing);
    for row in rows.iter().filter(|row| goes_along(row.id)) {
        ui.painter().rect_filled(row.rect, 0.0, faded(DOCK, FADE));
    }
    if let Some(landing) = lands {
        show(ui.painter(), layers, rows, landing);
    }
    if let (Some(at), Some(first)) = (pointer, dragged.first().and_then(|id| layers.get(*id))) {
        let name = if dragged.len() > 1 { count(dragged.len(), "layer") } else { first.name.clone() };
        let over = ctx.layer_painter(LayerId::new(Order::Tooltip, WidgetId::unique("paint_dragged_layer")));
        ghost(&over, at, if first.is_folder() { Icon::Folder } else { Icon::Layers }, TEXT, &name);
    }
    if let Some(at) = pointer {
        let (seen, edge) = (ui.clip_rect(), ROW_TALL / 2.0);
        if at.y < seen.top() + edge {
            ui.scroll_with_delta(vec2(0.0, SCROLL));
        } else if at.y > seen.bottom() - edge {
            ui.scroll_with_delta(vec2(0.0, -SCROLL));
        }
    }
    if ctx.input(|i| i.pointer.any_down()) {
        ctx.request_repaint();
        return None;
    }
    *held = false;
    // When the button went up while the list was out of sight, nobody knows where that was.
    lands.filter(|_| ctx.input(|i| i.pointer.any_released()))
}

/// The line where things land, and the folder that takes them.
fn show(p: &Painter, layers: &Layers, rows: &[Listed], Landing { to, place }: Landing) {
    let row_of = |id: Id| rows.iter().find(|row| row.id == id);
    let into = if place == Place::Into { Some(to) } else { layers.get(to).and_then(|layer| layer.folder) };
    if let Some(row) = into.and_then(row_of) {
        p.rect_stroke(row.rect.with_min_x(row.level), gap::S, Stroke::new(SELECTED_EDGE, TEXT), StrokeKind::Inside);
    }
    let (row, edge) = match place {
        Place::Into => return,
        Place::Above => (row_of(to), DropEdge::Above),
        // Under all that is in the folder, but at the level of the folder.
        Place::Below => (rows.iter().rev().find(|row| row.id == to || layers.is_inside(row.id, to)), DropEdge::Below),
    };
    let (Some(row), Some(level)) = (row, row_of(to).map(|row| row.level)) else { return };
    // Inside the row: at the ends of the list a line beside it would be cut off.
    let area = row.rect.with_min_x(level + gap::S).shrink2(vec2(0.0, gap::S));
    drop_line(p, area, edge);
    let y = if edge == DropEdge::Above { area.top() - gap::S / 2.0 } else { area.bottom() + gap::S / 2.0 };
    p.circle_filled(pos2(area.left(), y), DOT, TEXT);
}
