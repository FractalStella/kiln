//! The one panel frame (docs/design.md, Redesign system; docs/design/paint-ui/redesign/System.png). A panel is data, a
//! `PanelSpec`; the dock host draws its frame: a header with tabs, menu and fold, optional control rows, the body that
//! fills the rest, and an optional footer. No panel builds its own header, sizes or menu.
use crate::theme::{self, size};
use eframe::egui::{self, Color32, FontFamily, FontId, Rect, Sense, Stroke, StrokeKind, pos2, vec2};

/// One tab in a panel header: its icon, in the colour of its group, and its name.
#[derive(Clone, Copy, Debug)]
pub struct PanelTab<'a> {
    pub glyph: &'a str,
    pub name: &'a str,
    pub colour: Color32,
}

/// What a panel shows; the dock host turns it into a frame.
#[derive(Clone, Copy, Debug)]
pub struct PanelSpec<'a> {
    /// Unique per panel: keys the fold state and the tab ids.
    pub id: &'a str,
    pub tabs: &'a [PanelTab<'a>],
    pub active: usize,
    /// A "more" menu at the right of the header.
    pub menu: bool,
    /// A fold button at the right of the header: a folded panel shows only its header.
    pub fold: bool,
    /// 22 px control rows under the header (dropdowns, bar sliders, icon toggles).
    pub control_rows: usize,
    /// A 30 px footer: create actions left, Delete right.
    pub footer: bool,
}

/// Where every part of a panel goes inside its frame.
#[derive(Clone, Debug, PartialEq)]
pub struct PanelRects {
    pub header: Rect,
    pub tabs: Vec<Rect>,
    pub menu: Option<Rect>,
    pub fold: Option<Rect>,
    pub controls: Option<Rect>,
    pub body: Rect,
    pub footer: Option<Rect>,
}

/// The width of a tab whose name measures `text_w`: the icon, a gap, the name, a gap each side.
pub fn tab_width(text_w: f32) -> f32 {
    size::GAP_S + size::ICON + size::GAP_S + text_w + size::GAP_S
}

/// The height of a folded panel: its header and the dark gap under it.
pub fn folded_height() -> f32 {
    size::HEADER + size::SPLIT
}

/// The smallest height that shows every fixed part of a panel and one body row.
pub fn min_height(spec: &PanelSpec) -> f32 {
    let controls = control_height(spec.control_rows);
    let footer = if spec.footer { size::FOOTER } else { size::INSET };
    size::HEADER + size::GAP_S + controls + size::ROW + footer
}

fn control_height(rows: usize) -> f32 {
    if rows == 0 { 0.0 } else { rows as f32 * (size::CONTROL + size::GAP_S) }
}

/// Lays a panel out in `frame`; `text_widths` are the measured tab names. Pure, so it is tested without a window.
pub fn layout(frame: Rect, spec: &PanelSpec, text_widths: &[f32], folded: bool) -> PanelRects {
    let header = Rect::from_min_size(frame.min, vec2(frame.width(), size::HEADER.min(frame.height().max(0.0))));
    let mut right = frame.right() - size::INSET;
    let mut button = |on: bool| {
        on.then(|| {
            let r = Rect::from_min_size(
                pos2(right - size::CONTROL, header.center().y - size::CONTROL / 2.0),
                vec2(size::CONTROL, size::CONTROL),
            );
            right -= size::CONTROL + size::GAP_S;
            r
        })
    };
    let fold = button(spec.fold);
    let menu = button(spec.menu);
    let limit = right.max(frame.left() + size::INSET);
    let mut left = frame.left() + size::INSET;
    let tabs = spec
        .tabs
        .iter()
        .enumerate()
        .map(|(i, _)| {
            let w = tab_width(text_widths.get(i).copied().unwrap_or(0.0)).min((limit - left).max(0.0));
            let r = Rect::from_min_size(pos2(left, header.top()), vec2(w, header.height()));
            left = (left + w + size::GAP_M).min(limit);
            r
        })
        .collect();
    let (l, r) = (frame.left() + size::INSET, (frame.right() - size::INSET).max(frame.left() + size::INSET));
    if folded {
        let body = Rect::from_min_max(pos2(l, header.bottom()), pos2(r, header.bottom()));
        return PanelRects { header, tabs, menu, fold, controls: None, body, footer: None };
    }
    let mut top = header.bottom() + size::GAP_S;
    let controls = (spec.control_rows > 0).then(|| {
        let c = Rect::from_min_max(pos2(l, top), pos2(r, top + control_height(spec.control_rows) - size::GAP_S));
        top = c.bottom() + size::GAP_S;
        c
    });
    let footer = spec.footer.then(|| {
        let at = (frame.bottom() - size::FOOTER).max(top);
        Rect::from_min_max(pos2(l, at), pos2(r, frame.bottom().max(at)))
    });
    let bottom = footer.map_or(frame.bottom() - size::INSET, |f| f.top()).max(top);
    PanelRects { header, tabs, menu, fold, controls, body: Rect::from_min_max(pos2(l, top), pos2(r, bottom)), footer }
}

fn fold_id(id: &str) -> egui::Id {
    egui::Id::unique(("dock_panel_folded", id))
}

/// Whether the panel `id` is folded; kept between runs.
pub fn folded(ctx: &egui::Context, id: &str) -> bool {
    ctx.data_mut(|d| d.get_persisted(fold_id(id))).unwrap_or(false)
}

pub fn set_folded(ctx: &egui::Context, id: &str, on: bool) {
    ctx.data_mut(|d| d.insert_persisted(fold_id(id), on));
}

/// The parts of a panel drawn by the panel itself, each in the rectangle the frame gives it.
#[derive(Default)]
pub struct Parts<'b> {
    pub menu: Option<&'b mut dyn FnMut(&mut egui::Ui)>,
    pub controls: Option<&'b mut dyn FnMut(&mut egui::Ui)>,
    pub footer: Option<&'b mut dyn FnMut(&mut egui::Ui)>,
}

/// What happened in a panel's frame this frame.
pub struct PanelOut<R> {
    /// The body's result; None while folded.
    pub inner: Option<R>,
    /// A tab that was clicked.
    pub picked: Option<usize>,
    /// The tab under a drag, if any: the host moves the dock with it.
    pub drag: Option<egui::Response>,
    pub folded: bool,
    /// The whole frame, for the host's drop targets.
    pub frame: Rect,
}

fn tab_font(on: bool) -> FontId {
    FontId::new(theme::text::PANEL, if on { theme::semibold() } else { FontFamily::Proportional })
}

/// Draws the frame of `spec` over the rest of `ui` (use it in a `theme::flush_dock` frame) and the body inside it;
/// the body fills its rectangle, so a list in it grows with the panel.
pub fn show<R>(ui: &mut egui::Ui, spec: &PanelSpec, parts: Parts<'_>, body: impl FnOnce(&mut egui::Ui) -> R) -> PanelOut<R> {
    let frame = ui.available_rect_before_wrap();
    let ctx = ui.ctx().clone();
    let mut is_folded = spec.fold && folded(&ctx, spec.id);
    let widths: Vec<f32> =
        spec.tabs.iter().map(|t| ui.painter().layout_no_wrap(t.name.to_string(), tab_font(true), theme::TEXT).size().x).collect();
    let rects = layout(frame, spec, &widths, is_folded);
    ui.painter().rect_filled(rects.header, 0.0, theme::chrome(theme::PANEL_HEADER));
    let mut picked = None;
    let mut drag = None;
    for (i, (tab, r)) in spec.tabs.iter().zip(&rects.tabs).enumerate() {
        if r.width() <= 0.0 {
            continue;
        }
        let resp = ui.interact(*r, ui.scope_id().with((spec.id, "tab", i)), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, i == spec.active, tab.name));
        let on = i == spec.active;
        let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        if resp.hovered() && !on {
            p.rect_filled(r.shrink2(vec2(0.0, size::GAP_S)), size::GAP_S, theme::HOVER);
        }
        theme::glyph(&p, tab.glyph, pos2(r.left() + size::GAP_S + size::ICON / 2.0, r.center().y), tab.colour);
        let text = if on || resp.hovered() { theme::TEXT } else { theme::TEXT_SECONDARY };
        p.text(pos2(r.left() + size::GAP_S * 2.0 + size::ICON, r.center().y), egui::Align2::LEFT_CENTER, tab.name, tab_font(on), text);
        if on {
            let line = Rect::from_min_max(
                pos2(r.left() + size::GAP_S, r.bottom() - size::TAB_UNDERLINE),
                pos2(r.right() - size::GAP_S, r.bottom()),
            );
            p.rect_filled(line, 0.0, theme::ACCENT);
        }
        if resp.has_focus() {
            p.rect_stroke(*r, size::GAP_S, Stroke::new(size::SPLIT, theme::TEXT_SECONDARY), StrokeKind::Inside);
        }
        if resp.clicked() {
            picked = Some(i);
        }
        let resp = resp.on_hover_cursor(egui::CursorIcon::Grab);
        let resp = theme::steady_tip(resp, |ui| {
            ui.label(format!("{}: drag the tab to move this panel", tab.name));
        });
        if resp.dragged() || resp.drag_stopped() || (on && drag.is_none()) {
            drag = Some(resp);
        }
    }
    let name = spec.tabs.get(spec.active).map_or("panel", |t| t.name);
    if let (Some(r), Some(menu)) = (rects.menu, parts.menu) {
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r));
        theme::icon_menu(&mut child, "menu", &format!("{name}: panel menu"), |ui| menu(ui));
    }
    if let Some(r) = rects.fold {
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r));
        let (icon, tip) = if is_folded { ("down", format!("Unfold {name}")) } else { ("up", format!("Fold {name} to its header")) };
        if theme::icon_btn(&mut child, icon, &tip).clicked() {
            is_folded = !is_folded;
            set_folded(&ctx, spec.id, is_folded);
        }
    }
    let mut inner = None;
    if !is_folded {
        if let (Some(r), Some(controls)) = (rects.controls, parts.controls) {
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Center)));
            child.set_clip_rect(r.intersect(ui.clip_rect()));
            controls(&mut child);
        }
        if let (Some(r), Some(footer)) = (rects.footer, parts.footer) {
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Center)));
            child.set_clip_rect(r.intersect(ui.clip_rect()));
            footer(&mut child);
        }
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rects.body).layout(*ui.layout()));
        child.set_clip_rect(rects.body.intersect(ui.clip_rect()));
        inner = Some(theme::fixed_panel(&mut child, body));
    }
    let spacing = std::mem::take(&mut ui.spacing_mut().item_spacing);
    ui.advance_cursor_after_rect(frame);
    ui.spacing_mut().item_spacing = spacing;
    PanelOut { inner, picked, drag, folded: is_folded, frame }
}

#[cfg(test)]
#[path = "../../tests/unit/ui/dock/tests.rs"]
mod tests;
