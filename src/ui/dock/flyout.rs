//! A tool column grouped by family (QA-0185, docs/design/paint-ui/redesign/Tools.png): one button per group shows the
//! group's last tool, its icon in the group colour, the current tool in ember. Press and hold, or right-click, opens
//! the group's flyout: every tool with its icon and keys.
use crate::theme::{self, size};
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, StrokeKind, pos2, vec2};

/// Seconds a press must last to open the flyout instead of picking the shown tool.
pub const HOLD: f64 = 0.35;

/// One tool in a group: its name and its keys as `actions::keys` writes them.
pub struct Item {
    pub name: String,
    pub keys: String,
    pub hint: String,
}

/// The tool a group's button shows: the lit one, else the one used last, else the first.
pub fn shown(lit: Option<usize>, last: Option<usize>, len: usize) -> usize {
    lit.or(last).filter(|i| *i < len).unwrap_or(0)
}

/// Whether a press that started at `start` and is still down at `now` has been held long enough to open the flyout.
pub fn held(start: Option<f64>, now: f64) -> bool {
    start.is_some_and(|s| now - s >= HOLD)
}

fn last_id(column: &str) -> egui::Id {
    egui::Id::unique(("tool_group_last", column))
}

/// The tool each group of `column` showed last, kept between runs.
pub fn last(ctx: &egui::Context, column: &str, group: usize) -> Option<usize> {
    ctx.data_mut(|d| d.get_persisted::<Vec<usize>>(last_id(column))).and_then(|v| v.get(group).copied())
}

pub fn set_last(ctx: &egui::Context, column: &str, group: usize, item: usize) {
    ctx.data_mut(|d| {
        let v = d.get_persisted_mut_or_default::<Vec<usize>>(last_id(column));
        if v.len() <= group {
            v.resize(group + 1, 0);
        }
        v[group] = item;
    });
}

/// A tool button's tip: the name with its keys as caps, then what it does. Every button that picks a tool, a brush or
/// an action (tool column, pinned brushes, Quick access) shows this one tip.
pub fn tip(ui: &mut egui::Ui, name: &str, keys: &str, hint: &str) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(name).strong().color(theme::TEXT));
        let w = theme::keycaps_width(ui.painter(), keys);
        let (r, _) = ui.allocate_exact_size(vec2(w, size::CONTROL), Sense::hover());
        theme::keycaps(ui.painter(), r.right_center(), keys, theme::TEXT_MUTED);
    });
    if !hint.is_empty() {
        ui.label(egui::RichText::new(hint).small().color(theme::TEXT_SECONDARY));
    }
}

/// Draws one group button and its flyout. `icon` draws item `i` centred on a point in a colour. Returns the picked
/// item and the button's response. `drag` is the tip line that explains dragging the button, for a column that
/// reorders its buttons; only then does the button sense drags, since a long press on a group would otherwise also
/// start a drag (egui counts a still press past its click time as one).
pub fn group(
    ui: &mut egui::Ui,
    column: &str,
    n: usize,
    colour: Color32,
    items: &[Item],
    lit: Option<usize>,
    drag: Option<&str>,
    icon: &mut dyn FnMut(&egui::Painter, usize, Pos2, Color32),
) -> (Option<usize>, egui::Response) {
    let ctx = ui.ctx().clone();
    let at = shown(lit, last(&ctx, column, n), items.len());
    let sense = if drag.is_some() { Sense::click_and_drag() } else { Sense::click() };
    let (rect, resp) = ui.allocate_exact_size(vec2(size::TOOL_BUTTON, size::TOOL_BUTTON), sense);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, lit.is_some(), &items[at].name));
    let popup = egui::Popup::default_response_id(&resp);
    let open = egui::Popup::is_id_open(&ctx, popup);
    let now = ctx.input(|i| i.time);
    let start = ctx.input(|i| i.pointer.press_start_time());
    let long = resp.is_pointer_button_down_on() && items.len() > 1 && held(start, now);
    if resp.is_pointer_button_down_on() && !open {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(HOLD));
    }
    let p = ui.painter();
    let on = lit.is_some();
    if on {
        p.rect_filled(rect, size::GAP_S, theme::a(theme::ACCENT, 30));
        p.rect_stroke(rect, size::GAP_S, Stroke::new(1.0, theme::a(theme::ACCENT, 110)), StrokeKind::Inside);
    } else if resp.hovered() || open {
        p.rect_filled(rect, size::GAP_S, theme::HOVER);
    }
    icon(p, at, rect.center(), if on { theme::ACCENT } else { colour });
    if items.len() > 1 {
        let c = rect.right_bottom() - vec2(size::GAP_S, size::GAP_S);
        let mark = vec![c, c - vec2(size::GAP_S, 0.0), c - vec2(0.0, size::GAP_S)];
        p.add(egui::Shape::convex_polygon(mark, theme::TEXT_SECONDARY, Stroke::NONE));
    }
    if resp.has_focus() {
        p.rect_stroke(rect, size::GAP_S, Stroke::new(size::SPLIT, theme::TEXT_SECONDARY), StrokeKind::Inside);
    }
    let resp = theme::steady_tip(resp, |ui| {
        let it = &items[at];
        tip(ui, &it.name, &it.keys, &it.hint);
        if items.len() > 1 {
            ui.label(egui::RichText::new("Hold or right-click for the whole group").small().color(theme::TEXT_MUTED));
        }
        if let Some(d) = drag {
            ui.label(egui::RichText::new(d).small().color(theme::TEXT_MUTED));
        }
    });
    let mut picked = None;
    let swallow = egui::Id::unique(("tool_group_swallow", column, n));
    if long && !open {
        egui::Popup::open_id(&ctx, popup);
        ctx.data_mut(|d| d.insert_temp(swallow, true));
    }
    let swallowed = ctx.data(|d| d.get_temp::<bool>(swallow)).unwrap_or(false);
    if resp.clicked() && !swallowed {
        picked = Some(at);
    }
    if swallowed && !resp.is_pointer_button_down_on() {
        ctx.data_mut(|d| d.remove::<bool>(swallow));
    }
    let cmd = if resp.secondary_clicked() && items.len() > 1 {
        Some(egui::SetOpenCommand::Bool(true))
    } else if picked.is_some() {
        Some(egui::SetOpenCommand::Bool(false))
    } else {
        None
    };
    egui::Popup::menu(&resp)
        .open_memory(cmd)
        .align(egui::RectAlign::RIGHT_START)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            for (i, it) in items.iter().enumerate() {
                if flyout_row(ui, it, i == at, &mut |p, c, col| icon(p, i, c, col), colour).clicked() {
                    picked = Some(i);
                    ui.close();
                }
            }
        });
    if let Some(i) = picked {
        set_last(&ctx, column, n, i);
    }
    (picked, resp)
}

fn flyout_row(
    ui: &mut egui::Ui,
    it: &Item,
    current: bool,
    icon: &mut dyn FnMut(&egui::Painter, Pos2, Color32),
    colour: Color32,
) -> egui::Response {
    let keys_w = theme::keycaps_width(ui.painter(), &it.keys);
    let (r, resp) = ui.allocate_exact_size(row_size(keys_w).size(), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, current, &it.name));
    let p = ui.painter();
    if resp.hovered() || current {
        p.rect_filled(r, size::GAP_S, if resp.hovered() { theme::HOVER } else { theme::a(theme::ACCENT, 24) });
    }
    icon(p, pos2(r.left() + size::GAP_M + size::ICON / 2.0, r.center().y), if current { theme::ACCENT } else { colour });
    p.text(
        pos2(r.left() + size::GAP_M * 2.0 + size::ICON, r.center().y),
        egui::Align2::LEFT_CENTER,
        &it.name,
        egui::FontId::proportional(theme::text::BODY),
        theme::TEXT,
    );
    theme::keycaps(p, r.right_center() - vec2(size::GAP_M, 0.0), &it.keys, theme::TEXT_MUTED);
    if resp.has_focus() {
        p.rect_stroke(r, size::GAP_S, Stroke::new(size::SPLIT, theme::TEXT_SECONDARY), StrokeKind::Inside);
    }
    resp.on_hover_text(&it.hint)
}

/// The rect a flyout row takes: as wide as the widest of a card's share and its content.
pub fn row_size(keys_w: f32) -> Rect {
    Rect::from_min_size(Pos2::ZERO, vec2((size::CARD_W * 0.7).max(size::ICON + keys_w + 4.0 * size::GAP_M), size::ROW))
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/dock/flyout.rs"]
mod tests;
