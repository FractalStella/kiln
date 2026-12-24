//! What moving a panel needs: what its tab's drag did, and a floating panel kept on screen. The docking itself is
//! `dock::host`.
use crate::theme;
use eframe::egui::{self, Pos2, Rect, pos2};

/// Keeps a floating panel's top-left inside `area` so its header stays reachable.
pub fn clamp_float(pos: Pos2, area: Rect) -> Pos2 {
    pos2(pos.x.clamp(area.left(), (area.right() - 120.0).max(area.left())), pos.y.clamp(area.top(), (area.bottom() - 40.0).max(area.top())))
}

/// What the tab of the panel `spec_id` did this frame, written by `dock::show` for `dock::host`.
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
            theme::float_dock()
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
