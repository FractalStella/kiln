//! The one panel frame (docs/design.md, Redesign system; docs/design/paint-ui/redesign/System.png). A panel is data, a
//! `PanelSpec`; the dock host draws its frame: a header with tabs, menu and fold, optional control rows, the body that
//! fills the rest, and an optional footer. No panel builds its own header, sizes or menu.
pub mod adaptive;
pub mod flyout;
pub mod host;
pub mod movable;
pub mod popout;
pub mod tree;
pub mod workspace;

use crate::theme::{self, SPACE_XS, size};
use crate::ui::tabs;
use eframe::egui::{self, Color32, FontId, Rect, Sense, Stroke, StrokeKind, pos2, vec2};

/// One tab in a panel header: its name; its icon, in the colour of its group, shows where only icons fit.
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

/// The width of a tab whose name measures `text_w`: the name and a gap each side.
pub fn tab_width(text_w: f32) -> f32 {
    size::GAP_L + text_w + size::GAP_L
}

/// The width of a tab that shows only its icon (a header too narrow for every name).
pub fn icon_tab_width() -> f32 {
    size::GAP_S + size::ICON + size::GAP_S
}

/// The width a count badge adds after a tab name whose count measures `count_w` (zero for no count).
pub fn count_width(count_w: f32) -> f32 {
    if count_w <= 0.0 { 0.0 } else { size::GAP_S + count_w + size::GAP_M }
}

/// The height of a folded panel: its header and the dark gap under it.
pub fn folded_height() -> f32 {
    size::HEADER + size::SPLIT
}

/// The height of an open panel whose body is `body` tall.
pub fn open_height(body: f32) -> f32 {
    folded_height() + size::GAP_S + body + size::INSET
}

/// The part of a floating header that moves it: all but its `buttons` at the right, whose presses are their own. Sense
/// it with `Sense::click_and_drag`: one that senses only drags starts on the press, so a mere click near a window edge
/// would dock the panel there.
fn grab_area(header: Rect, buttons: usize) -> Rect {
    let taken = size::INSET + buttons as f32 * (size::CONTROL + size::GAP_S);
    header.with_max_x((header.right() - taken).max(header.left()))
}

/// Whether a header is being moved: egui also calls a long press without a move a drag, and that must not pick it up.
fn moves(r: &egui::Response) -> bool {
    r.dragged() && r.drag_delta() != egui::Vec2::ZERO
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
    let named = |i: usize| tab_width(text_widths.get(i).copied().unwrap_or(0.0));
    let all: f32 = (0..spec.tabs.len()).map(|i| named(i) + size::GAP_M).sum::<f32>() - size::GAP_M;
    // When the names do not all fit, their gaps tighten first. Still too wide, the tabs that are not showing keep only
    // their icon (the tip names them), so no name is cut off at the header's end.
    let tight = |i: usize| named(i) - 2.0 * (size::GAP_L - size::GAP_M);
    let gap = if all > limit - left { SPACE_XS } else { size::GAP_M };
    let compact = all > limit - left && (0..spec.tabs.len()).map(|i| tight(i) + gap).sum::<f32>() - gap > limit - left;
    let squeeze = all > limit - left && !compact;
    let tabs = spec
        .tabs
        .iter()
        .enumerate()
        .map(|(i, _)| {
            let want = match (compact, squeeze) {
                (true, _) if i != spec.active => icon_tab_width(),
                (_, true) => tight(i),
                _ => named(i),
            };
            let room = (limit - left).max(0.0);
            // A tab that does not fit whole is left out rather than cut through (the current one always shows).
            let w = if want <= room || i == spec.active { want.min(room) } else { 0.0 };
            let r = Rect::from_min_size(pos2(left, header.top()), vec2(w, header.height()));
            left = (left + w + gap).min(limit);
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
    /// A pin in place of the fold (a floating card): pinned, the card stays open.
    pub pin: Option<&'b mut bool>,
    /// A count shown after each tab's name (problems, changes); zero or missing shows none.
    pub counts: &'b [usize],
}

/// The edge of the work area a dock sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Edge {
    Left,
    Right,
    Bottom,
}

/// The one way to make a docked side panel: its size and drag range come from a `size::DOCK_*` token, never from numbers.
pub fn side_panel(id: &str, edge: Edge, dock: size::DockSize) -> egui::Panel {
    let panel = match edge {
        Edge::Left => egui::Panel::left(id),
        Edge::Right => egui::Panel::right(id),
        Edge::Bottom => egui::Panel::bottom(id),
    };
    panel.default_size(dock.default).size_range(dock.min..=dock.max)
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

/// Draws the frame of `spec` over the rest of `ui` (use it in a `theme::flush_dock` frame) and the body inside it;
/// the body fills its rectangle, so a list in it grows with the panel.
pub fn show<R>(ui: &mut egui::Ui, spec: &PanelSpec, parts: Parts<'_>, body: impl FnOnce(&mut egui::Ui) -> R) -> PanelOut<R> {
    let frame = ui.available_rect_before_wrap();
    let ctx = ui.ctx().clone();
    let mut is_folded = spec.fold && parts.pin.is_none() && folded(&ctx, spec.id);
    let count_font = FontId::proportional(theme::text::SMALL);
    let count_text =
        |i: usize| parts.counts.get(i).copied().filter(|n| *n > 0).map(|n| if n > 99 { "99+".to_string() } else { n.to_string() });
    let count_w = |i: usize| count_text(i).map_or(0.0, |t| ui.painter().layout_no_wrap(t, count_font.clone(), theme::TEXT).size().x);
    let widths: Vec<f32> = spec
        .tabs
        .iter()
        .enumerate()
        .map(|(i, t)| ui.painter().layout_no_wrap(t.name.to_string(), tabs::font(true), theme::TEXT).size().x + count_width(count_w(i)))
        .collect();
    let rects = layout(frame, spec, &widths, is_folded);
    #[cfg(test)]
    {
        let mut items: Vec<(&'static str, Rect)> = rects.tabs.iter().filter(|r| r.width() > 0.0).map(|r| ("tab", *r)).collect();
        items.extend(rects.menu.map(|r| ("menu", r)));
        items.extend(rects.fold.map(|r| ("fold", r)));
        theme::bars::probe("header", spec.id, rects.header, items);
    }
    ui.painter().rect_filled(rects.header, 0.0, theme::chrome(theme::PANEL_HEADER));
    let mut picked = None;
    let mut drag = None;
    let mut drag_index = 0;
    for (i, (tab, r)) in spec.tabs.iter().zip(&rects.tabs).enumerate() {
        if r.width() <= 0.0 {
            continue;
        }
        let resp = ui.interact(*r, ui.scope_id().with((spec.id, "tab", i)), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, i == spec.active, tab.name));
        let on = i == spec.active;
        let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        tabs::plate(&p, *r, on, &resp, tabs::Joins::Panel);
        if r.width() <= icon_tab_width() + 0.5 && !on {
            // A header too narrow for every name: an icon-only tab, the name in its tip.
            theme::glyph(&p, tab.glyph, r.center(), tab.colour);
            if resp.clicked() {
                picked = Some(i);
            }
            let resp = crate::ui::tip::steady_at(resp.on_hover_cursor(egui::CursorIcon::Grab), egui::RectAlign::TOP_START, |ui| {
                ui.label(tab.name);
            });
            if resp.dragged() || resp.drag_stopped() {
                drag = Some(resp);
                drag_index = i;
            }
            continue;
        }
        // A squeezed tab is narrower than its name and two full gaps.
        let count = count_text(i);
        let pad = if count.is_some() {
            size::GAP_L
        } else {
            let name_w = p.layout_no_wrap(tab.name.to_string(), tabs::font(on), tabs::ink(on, resp.hovered())).size().x;
            ((r.width() - name_w) / 2.0).clamp(size::GAP_S, size::GAP_L)
        };
        let at = pos2(r.left() + pad, r.center().y);
        let name = p.text(at, egui::Align2::LEFT_CENTER, tab.name, tabs::font(on), tabs::ink(on, resp.hovered()));
        if let Some(n) = count {
            let galley = p.layout_no_wrap(n, count_font.clone(), theme::TEXT_SECONDARY);
            let pill = Rect::from_min_size(
                pos2(name.right() + size::GAP_S, r.center().y - size::ICON / 2.0),
                vec2(galley.size().x + size::GAP_M, size::ICON),
            );
            p.rect_filled(pill, size::GAP_S, theme::CONTROL);
            p.galley(pill.center() - galley.size() / 2.0, galley, theme::TEXT_SECONDARY);
        }
        if resp.clicked() {
            picked = Some(i);
        }
        let resp = resp.on_hover_cursor(egui::CursorIcon::Grab);
        if resp.dragged() || resp.drag_stopped() || (on && drag.is_none()) {
            drag = Some(resp);
            drag_index = i;
        }
    }
    let name = spec.tabs.get(spec.active).map_or("panel", |t| t.name);
    if let (Some(r), Some(menu)) = (rects.menu, parts.menu) {
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r));
        crate::ui::menu::icon(&mut child, "menu", &format!("{name}: panel menu"), |ui| menu(ui));
    }
    if let (Some(r), Some(pin)) = (rects.fold, parts.pin) {
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r));
        let tip = if *pin { format!("Unpin {name}: it closes when you click elsewhere") } else { format!("Pin {name} open") };
        theme::icon_toggle(&mut child, pin, "anchor", &tip);
    } else if let Some(r) = rects.fold {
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
    let tab = drag.as_ref().map(|d| movable::TabDrag {
        dragged: d.dragged(),
        stopped: d.drag_stopped(),
        delta: d.drag_delta(),
        index: drag_index,
    });
    ctx.data_mut(|d| d.insert_temp(movable::drag_key(spec.id), tab));
    PanelOut { inner, picked, drag, folded: is_folded, frame }
}

/// What a tool bar's Cancel and Apply did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pending {
    Apply,
    Cancel,
}

/// A tool bar, always in the same order (docs/design/paint-ui/redesign/README.md): the tool badge, its main values,
/// its switches, then Cancel and Apply while something is pending (Esc cancels, Enter applies).
pub fn tool_bar(
    ui: &mut egui::Ui,
    badge: PanelTab,
    pending: bool,
    values: impl FnOnce(&mut egui::Ui),
    switches: impl FnOnce(&mut egui::Ui),
) -> Option<Pending> {
    let glyph = badge.glyph;
    tool_bar_drawn(ui, badge.name, badge.colour, |p, c, col| theme::glyph(p, glyph, c, col), pending, values, switches, |_| {})
}

/// `tool_bar` for a module that draws its own tool icons: `icon` paints the badge at a point in a colour. `view` is what
/// always stands at the bar's end (the zoom), laid out from the end. Esc and Enter are taken from the frame's keys while something is pending, so nothing else handles them twice.
pub fn tool_bar_drawn(
    ui: &mut egui::Ui,
    name: &str,
    colour: Color32,
    icon: impl FnOnce(&egui::Painter, egui::Pos2, Color32),
    pending: bool,
    values: impl FnOnce(&mut egui::Ui),
    switches: impl FnOnce(&mut egui::Ui),
    view: impl FnOnce(&mut egui::Ui),
) -> Option<Pending> {
    let out = std::cell::Cell::new(None);
    let left = |ui: &mut egui::Ui| {
        let (r, _) = ui.allocate_exact_size(vec2(size::ICON, size::CONTROL), Sense::hover());
        icon(ui.painter(), r.center(), colour);
        ui.label(egui::RichText::new(name).font(tabs::font(true)).color(theme::TEXT));
        ui.add_space(size::GAP_L - size::GAP_S);
        values(ui);
        ui.add_space(size::GAP_L - size::GAP_S);
        switches(ui);
    };
    let right = |ui: &mut egui::Ui| {
        // The view stands still at the end; Apply is before it, and Cancel before that.
        view(ui);
        if !pending {
            return;
        }
        if theme::btn_icon(ui, "apply", "Apply  Enter").clicked() {
            out.set(Some(Pending::Apply));
        }
        if theme::btn_icon(ui, "close", "Cancel  Esc").clicked() {
            out.set(Some(Pending::Cancel));
        }
    };
    let slots = theme::Slots { left: Some(Box::new(left)), centre: None, right: Some(Box::new(right)) };
    let at = ui.cursor().min;
    let width = ui.available_width();
    theme::bar(ui, &format!("tool_bar_{name}"), size::BAR, slots);
    keep_height(ui, at, width);
    let mut out = out.get();
    if pending && out.is_none() && !ui.ctx().egui_wants_keyboard_input() {
        out = ui.input_mut(|i| {
            if i.consume_key(egui::Modifiers::NONE, egui::Key::Escape) {
                Some(Pending::Cancel)
            } else if i.consume_key(egui::Modifiers::NONE, egui::Key::Enter) {
                Some(Pending::Apply)
            } else {
                None
            }
        });
    }
    out
}

/// The bar stays as tall as its tallest tool made it at this width, so the work under it does not move when a tool needs
/// one line and the next one two.
fn keep_height(ui: &mut egui::Ui, at: egui::Pos2, width: f32) {
    let key = ui.scope_id().with("tool_bar_height");
    let used = ui.min_rect().bottom() - at.y;
    let (for_width, tallest) = ui.data(|d| d.get_temp::<(f32, f32)>(key)).unwrap_or((width, 0.0));
    let tallest = if for_width == width { tallest.max(used) } else { used };
    ui.data_mut(|d| d.insert_temp(key, (width, tallest)));
    if tallest > used {
        ui.advance_cursor_after_rect(Rect::from_min_size(at, vec2(width, tallest)));
    }
}

fn active_id(id: &str) -> egui::Id {
    egui::Id::unique(("dock_active_tab", id))
}

/// The active tab of a tabbed dock, kept between runs; never past its last tab.
pub fn active(ctx: &egui::Context, id: &str, tabs: usize) -> usize {
    ctx.data_mut(|d| d.get_persisted::<usize>(active_id(id))).unwrap_or(0).min(tabs.saturating_sub(1))
}

pub fn set_active(ctx: &egui::Context, id: &str, tab: usize) {
    ctx.data_mut(|d| d.insert_persisted(active_id(id), tab));
}

/// The rectangles of an icon strip's buttons from the top of `strip`, one TOOL_BUTTON square each.
pub fn strip_slots(strip: Rect, n: usize) -> Vec<Rect> {
    let x = strip.center().x - size::TOOL_BUTTON / 2.0;
    (0..n)
        .map(|i| {
            let y = strip.top() + size::GAP_S + i as f32 * (size::TOOL_BUTTON + size::GAP_S);
            Rect::from_min_size(pos2(x, y), vec2(size::TOOL_BUTTON, size::TOOL_BUTTON))
        })
        .collect()
}

/// The key under which `movable::tab_drag` finds what strip `id`'s icon `i` did: drag an icon to move its dock.
pub fn strip_tab_id(id: &str, i: usize) -> String {
    format!("{id}#{i}")
}

/// An icon strip (a dock closed to its icons): one button per panel in its group colour. Gives the clicked panel and
/// every button's rectangle, to anchor the card it opens.
pub fn icon_strip(ui: &mut egui::Ui, id: &str, tabs: &[PanelTab], open: Option<usize>) -> (Option<usize>, Vec<Rect>) {
    let strip = ui.available_rect_before_wrap();
    let slots = strip_slots(strip, tabs.len());
    let mut clicked = None;
    for (i, (tab, r)) in tabs.iter().zip(&slots).enumerate() {
        let resp = ui.interact(*r, ui.scope_id().with((id, "strip", i)), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open == Some(i), tab.name));
        let p = ui.painter();
        if open == Some(i) {
            theme::look::choice(p, *r, theme::look::State::Selected);
            let edge =
                Rect::from_min_max(pos2(r.left(), r.top() + size::GAP_S), pos2(r.left() + size::SELECTED_EDGE, r.bottom() - size::GAP_S));
            p.rect_filled(edge, 0.0, theme::ACCENT);
        } else if resp.hovered() {
            theme::look::choice(p, *r, theme::look::State::Hover);
        }
        theme::glyph(p, tab.glyph, r.center(), tab.colour);
        if resp.has_focus() {
            p.rect_stroke(*r, size::GAP_S, Stroke::new(size::SPLIT, theme::TEXT_SECONDARY), StrokeKind::Inside);
        }
        let resp = crate::ui::tip::steady_at(resp, egui::RectAlign::TOP_START, |ui| {
            ui.label(tab.name);
        });
        if resp.clicked() {
            clicked = Some(i);
        }
        let tab = movable::TabDrag { dragged: resp.dragged(), stopped: resp.drag_stopped(), delta: resp.drag_delta(), index: i };
        ui.ctx().data_mut(|d| d.insert_temp(movable::drag_key(&strip_tab_id(id, i)), Some(tab)));
    }
    let spacing = std::mem::take(&mut ui.spacing_mut().item_spacing);
    ui.advance_cursor_after_rect(strip);
    ui.spacing_mut().item_spacing = spacing;
    (clicked, slots)
}

/// Where a card opened from `anchor` goes: beside the strip, toward the work area, inside `screen`.
pub fn card_rect(anchor: Rect, strip_on_left: bool, screen: Rect) -> Rect {
    let w = size::CARD_W.min(screen.width());
    let h = size::CARD_H.min(screen.height());
    let x = if strip_on_left { anchor.right() + size::GAP_S } else { anchor.left() - size::GAP_S - w };
    let x = x.clamp(screen.left(), (screen.right() - w).max(screen.left()));
    let y = anchor.top().clamp(screen.top(), (screen.bottom() - h).max(screen.top()));
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}

/// Which card an icon strip has open, and whether it is pinned.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CardState {
    pub open: Option<usize>,
    pub pinned: bool,
}

impl CardState {
    /// A click on strip button `i`: opens its card, or closes it when it is the one open.
    pub fn toggle(&mut self, i: usize) {
        if self.open == Some(i) {
            *self = Self::default();
        } else {
            self.open = Some(i);
        }
    }
}

fn card_id(id: &str) -> egui::Id {
    egui::Id::unique(("dock_card", id))
}

pub fn card_state(ctx: &egui::Context, id: &str) -> CardState {
    ctx.data(|d| d.get_temp(card_id(id))).unwrap_or_default()
}

pub fn set_card_state(ctx: &egui::Context, id: &str, state: CardState) {
    ctx.data_mut(|d| d.insert_temp(card_id(id), state));
}

/// A panel floating as a card at `rect` above the work area, framed like a docked panel with a pin. An unpinned card
/// closes on Esc or a click outside it and `keep` (its strip); the answer says whether it is still open.
pub fn card(
    ctx: &egui::Context,
    id: &str,
    rect: Rect,
    keep: Rect,
    tab: PanelTab,
    pinned: &mut bool,
    body: impl FnOnce(&mut egui::Ui),
) -> bool {
    let tabs = [tab];
    let spec = PanelSpec { id, tabs: &tabs, active: 0, menu: false, fold: true, control_rows: 0, footer: false };
    let frame = egui::Frame::new().fill(theme::DOCK).shadow(theme::card().shadow).corner_radius(size::GAP_S);
    let area = egui::Area::new(card_id(id).with("area")).order(egui::Order::Foreground).fixed_pos(rect.min).show(ctx, |ui| {
        frame.show(ui, |ui| {
            ui.set_min_size(rect.size());
            ui.set_max_size(rect.size());
            show(ui, &spec, Parts { pin: Some(pinned), ..Default::default() }, body);
        });
    });
    if *pinned {
        return true;
    }
    !dismissed(ctx, card_id(id), area.response.rect, keep)
}

/// Whether Esc, or a press outside `inside` and `keep`, closes a card this frame. A press while one of egui's own
/// popups is open (the list of a drop-down inside the card) only closes that popup: egui keeps one popup open at a
/// time, so the card `id` cannot be one of them and has to tell those presses apart itself. The Esc that closes the
/// card is taken, so it does not also clear a selection; a dialog over the card has the keys and presses to itself.
fn dismissed(ctx: &egui::Context, id: egui::Id, inside: Rect, keep: Rect) -> bool {
    let list_open = egui::Popup::is_any_open(ctx);
    // The list may already have closed on this Esc: what counts is whether it was open the frame before.
    let key = id.with("list_was_open");
    let list_was_open = ctx.data_mut(|d| std::mem::replace(d.get_temp_mut_or_default::<bool>(key), list_open));
    if ctx.memory(|m| m.top_modal_layer()).is_some() {
        return false;
    }
    let esc = !list_open && !list_was_open && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    let away = !list_open
        && ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !inside.contains(p) && !keep.contains(p)));
    esc || away
}

/// A drop-down panel under `anchor` (a tool bar button), like Procreate's brush settings: framed like a floating
/// dock, opaque like every floating window (docs/design.md), above the work area. Esc or a press outside it and the
/// button closes it. The answer says whether it is still open, and where it was drawn. `width` is the body's width,
/// `inset` the margin around it, `room` the height kept free for rows that show up later.
/// Modules use `popout::Popout`, which can be pinned.
pub(crate) fn drop_panel(
    ctx: &egui::Context,
    id: &str,
    anchor: Rect,
    width: f32,
    inset: egui::Margin,
    room: f32,
    body: impl FnOnce(&mut egui::Ui),
) -> (bool, Rect) {
    let frame = egui::Frame::new()
        .fill(theme::DOCK)
        .stroke(Stroke::new(theme::BORDER_WIDTH, theme::SEPARATOR))
        .shadow(theme::card_shadow())
        .corner_radius(size::GAP_S);
    let area = egui::Area::new(card_id(id).with("drop"))
        .order(egui::Order::Foreground)
        .fixed_pos(anchor.left_bottom() + vec2(0.0, size::GAP_S))
        .constrain(true)
        .show(ctx, |ui| {
            theme::chrome_scale(ui.style_mut());
            frame.show(ui, |ui| {
                crate::ui::window::still(ui, card_id(id), inset, room, |ui| {
                    ui.set_width(width);
                    body(ui);
                });
            });
        });
    let rect = area.response.rect;
    (!dismissed(ctx, card_id(id), rect, anchor), rect)
}

#[cfg(test)]
#[path = "../../tests/unit/ui/dock/tests.rs"]
mod tests;
