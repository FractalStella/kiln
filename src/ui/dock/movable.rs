//! The one way to make a panel movable: its tab drags it to the left, right or bottom edge, or out into a floating
//! panel, and it keeps its place between runs. Every module's docks go through `movable`, never their own copy.
use super::{Edge, PanelSpec, Parts, show, side_panel};
use crate::ui::window::StillPanel as _;

use crate::theme::{self, size};
use eframe::egui::{self, Pos2, Rect, pos2, vec2};
use serde::{Deserialize, Serialize};

/// Where a panel is now.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Place {
    Docked(Edge),
    Floating([f32; 2]),
}

fn place_id(id: &str) -> egui::Id {
    egui::Id::unique(("dock_place", id))
}

/// Where the panel `id` sits; `home` until it is moved.
pub fn place(ctx: &egui::Context, id: &str, home: Edge) -> Place {
    ctx.data_mut(|d| d.get_persisted::<Place>(place_id(id))).unwrap_or(Place::Docked(home))
}

pub fn set_place(ctx: &egui::Context, id: &str, to: Place) {
    ctx.data_mut(|d| d.insert_persisted(place_id(id), to));
}

/// The strips of `area` a panel docks to when dropped on them; anywhere else it floats.
pub fn zones(area: Rect) -> [(Edge, Rect); 3] {
    let wide = (area.width() * 0.22).clamp(70.0, 360.0);
    let tall = (area.height() * 0.3).clamp(60.0, 300.0);
    [
        (Edge::Left, Rect::from_min_max(area.left_top(), pos2(area.left() + wide, area.bottom()))),
        (Edge::Right, Rect::from_min_max(pos2(area.right() - wide, area.top()), area.right_bottom())),
        (Edge::Bottom, Rect::from_min_max(pos2(area.left() + wide, area.bottom() - tall), pos2(area.right() - wide, area.bottom()))),
    ]
}

/// The edge a drop at `p` docks to, or None to float.
pub fn zone_at(area: Rect, p: Pos2) -> Option<Edge> {
    zones(area).into_iter().find(|(_, r)| r.contains(p)).map(|(e, _)| e)
}

/// The size of a floating panel: by the edge the panel calls home, so it keeps one size wherever it is dragged.
pub fn float_size(dock: size::DockSize, edge: Edge) -> egui::Vec2 {
    match edge {
        Edge::Bottom => vec2(dock.default.max(480.0), dock.default + 80.0),
        _ => vec2(dock.default.max(240.0), 380.0),
    }
}

/// Keeps a floating panel's top-left inside `area` so its header stays reachable.
pub fn clamp_float(pos: Pos2, area: Rect) -> Pos2 {
    pos2(pos.x.clamp(area.left(), (area.right() - 120.0).max(area.left())), pos.y.clamp(area.top(), (area.bottom() - 40.0).max(area.top())))
}

/// What the tab of the panel `spec_id` did this frame, written by `dock::show` for `host`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabDrag {
    pub dragged: bool,
    pub stopped: bool,
    pub delta: egui::Vec2,
    /// Which tab of the panel it was.
    pub index: usize,
}

pub(super) fn drag_key(spec_id: &str) -> egui::Id {
    egui::Id::unique(("dock_tab_drag", spec_id))
}

/// `host` around one `dock::show` with the given spec: the usual way to make a panel movable.
pub fn movable<R>(
    ui: &mut egui::Ui,
    id: &str,
    home: Edge,
    dock: size::DockSize,
    spec: &PanelSpec,
    parts: Parts<'_>,
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    let spec_id = spec.id;
    host(ui, id, spec_id, home, dock, |ui| {
        let out = show(ui, spec, parts, body);
        if let Some(i) = out.picked {
            super::set_active(ui.ctx(), spec_id, i);
        }
        out.inner
    })
    .flatten()
}

/// Puts whatever `content` draws (it must end in one `dock::show` whose spec id is `spec_id`) where the panel `id` was
/// left: docked at an edge, or floating. Its tab drags it: the zone it would dock to lights up, and letting go outside
/// every zone floats it.
pub fn host<R>(
    ui: &mut egui::Ui,
    id: &str,
    spec_id: &str,
    home: Edge,
    dock: size::DockSize,
    content: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    host_many(ui, id, &[spec_id], home, dock, content)
}

/// `host` for a column of several `dock::show` panels: a drag on any of their tabs moves the whole column.
pub fn host_many<R>(
    ui: &mut egui::Ui,
    id: &str,
    spec_ids: &[&str],
    home: Edge,
    dock: size::DockSize,
    content: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    let ctx = ui.ctx().clone();
    let at = place(&ctx, id, home);
    let area = ctx.content_rect();
    let inner = match at {
        Place::Docked(edge) => side_panel(id, edge, dock).frame(theme::flush_dock()).show_still(ui, content).inner,
        Place::Floating(pos) => float_area(&ctx, id, egui::Order::Foreground, pos2(pos[0], pos[1]), float_size(dock, home), content),
    };
    let tab = spec_ids
        .iter()
        .filter_map(|sid| ctx.data(|d| d.get_temp::<Option<TabDrag>>(drag_key(sid))).flatten())
        .find(|t| t.dragged || t.stopped);
    if let Some(tab) = tab {
        let pointer = ctx.pointer_latest_pos();
        if tab.dragged {
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            if let Some(p) = pointer {
                let over = zone_at(area, p);
                let lit = zones(area).into_iter().find(|(e, _)| Some(*e) == over).map(|(_, r)| r);
                let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique(("dock_drop", id))));
                match lit {
                    Some(r) => {
                        painter.rect_filled(r, 6.0, theme::a(theme::TEXT_SECONDARY, 48));
                    }
                    None => {
                        let r = Rect::from_min_size(clamp_float(p - vec2(60.0, 14.0), area), float_size(dock, home));
                        painter.rect_stroke(r, 6.0, egui::Stroke::new(2.0, theme::TEXT_SECONDARY), egui::StrokeKind::Inside);
                    }
                }
            }
            if let Place::Floating(pos) = at {
                set_place(&ctx, id, Place::Floating([pos[0] + tab.delta.x, pos[1] + tab.delta.y]));
            }
        }
        if tab.stopped
            && let Some(p) = pointer
        {
            match zone_at(area, p) {
                Some(edge) => set_place(&ctx, id, Place::Docked(edge)),
                None => {
                    let to = match at {
                        Place::Floating(pos) => pos,
                        Place::Docked(_) => {
                            let q = clamp_float(p - vec2(60.0, 14.0), area);
                            [q.x, q.y]
                        }
                    };
                    set_place(&ctx, id, Place::Floating(to));
                }
            }
        }
    }
    Some(inner)
}

/// Draws `content` in a floating panel with its top-left at `pos` (kept on screen): a shadowed frame of `size`. `order` is
/// `Foreground` for a panel the user floated, `Middle` for one that windows open over.
pub fn float_area<R>(
    ctx: &egui::Context,
    id: &str,
    order: egui::Order,
    pos: Pos2,
    size: egui::Vec2,
    content: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    egui::Area::new(egui::Id::unique(("dock_float", id)))
        .order(order)
        .fixed_pos(clamp_float(pos, ctx.content_rect()))
        .show(ctx, |ui| {
            theme::flush_dock()
                .shadow(theme::card_shadow())
                .show(ui, |ui| {
                    ui.set_min_size(size);
                    ui.set_max_size(size);
                    content(ui)
                })
                .inner
        })
        .inner
}

/// What the tab (or strip icon) stored under `key` did this frame.
pub fn tab_drag(ctx: &egui::Context, key: &str) -> Option<TabDrag> {
    ctx.data(|d| d.get_temp::<Option<TabDrag>>(drag_key(key))).flatten()
}
