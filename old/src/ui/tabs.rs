//! The one kind of tab (docs/architecture.md, Shared pieces). The open tab is lighter than its strip, joined to what it
//! opens and has one orange line on top. `ui::dock` draws its panel headers with `plate`; a row of panels without a
//! dock uses `panel_tabs`, an open file, canvas, board or scene uses `document`, both inside a `strip`.
//! Views inside one panel are not tabs: they are `theme::segmented`.

use crate::theme::{self, size};
use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Painter, Rect, Response, Sense, Stroke, StrokeKind, pos2, vec2};

/// A longer document name is cut short with an ellipsis; the tab's tooltip has it whole.
const NAME_MAX: f32 = 160.0;
/// The square a document tab's icon (or thumbnail) is drawn in.
const PICTURE: f32 = size::ICON + size::GAP_S;
/// The dot after the name of a document with unsaved changes.
const DOT: f32 = 6.0;
const ROUND: u8 = 4;

/// What the open tab opens: its fill is that thing's colour, so the two are one shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Joins {
    Panel,
    Document,
}

impl Joins {
    pub fn colour(self) -> Color32 {
        match self {
            Joins::Panel => theme::DOCK,
            Joins::Document => theme::BAR,
        }
    }
}

/// The font of a tab's name.
pub fn font(open: bool) -> FontId {
    FontId::new(theme::text::BODY, if open { theme::semibold() } else { FontFamily::Proportional })
}

pub fn ink(open: bool, hovered: bool) -> Color32 {
    if open || hovered { theme::TEXT } else { theme::TEXT_SECONDARY }
}

/// The shape behind a tab's content, in every strip of Kiln.
pub fn plate(p: &Painter, r: Rect, open: bool, resp: &Response, joins: Joins) {
    if open {
        p.rect_filled(r, CornerRadius { nw: ROUND, ne: ROUND, sw: 0, se: 0 }, joins.colour());
        let line = Rect::from_min_size(r.min, vec2(r.width(), size::TAB_UNDERLINE));
        p.rect_filled(line, 0.0, theme::ACCENT);
    } else if resp.hovered() {
        theme::look::choice(p, r.shrink2(vec2(0.0, size::GAP_S)), theme::look::State::Hover);
    }
    if resp.has_focus() {
        p.rect_stroke(r, ROUND, Stroke::new(size::SPLIT, theme::TEXT_SECONDARY), StrokeKind::Inside);
    }
}

/// The bar tabs stand on, over the full width left in `ui`; what comes next is joined to it.
pub fn strip<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let rect = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), size::HEADER));
    ui.painter().rect_filled(rect, 0.0, theme::chrome(theme::PANEL_HEADER));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    child.spacing_mut().item_spacing.x = size::GAP_S;
    let out = add(&mut child);
    let spacing = std::mem::take(&mut ui.spacing_mut().item_spacing);
    ui.advance_cursor_after_rect(rect);
    ui.spacing_mut().item_spacing = spacing;
    out
}

/// Tabs that do not all fit scroll sideways (the wheel does it). No bar: the strip has no room for one.
pub fn scroll<R>(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    crate::theme::bars_beside(ui);
    egui::ScrollArea::horizontal()
        .id_salt(id)
        .auto_shrink([true, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(ui, |ui| ui.horizontal(add).inner)
        .inner
}

/// One tab of a row of panels that has no dock around it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Panel<'a> {
    pub name: &'a str,
    /// Shown in a pill after the name; zero shows none.
    pub count: usize,
    /// The count is of errors.
    pub alert: bool,
    pub tip: &'a str,
}

/// The tabs of a row of panels, `active` open. Gives the clicked one.
pub fn panel_tabs(ui: &mut egui::Ui, tabs: &[Panel], active: usize) -> Option<usize> {
    scroll(ui, "panel_tabs", |ui| panel_row(ui, tabs, active))
}

fn panel_row(ui: &mut egui::Ui, tabs: &[Panel], active: usize) -> Option<usize> {
    let mut picked = None;
    for (i, tab) in tabs.iter().enumerate() {
        let measure = |t: String, f: FontId| ui.painter().layout_no_wrap(t, f, theme::TEXT).size().x;
        let count = (tab.count > 0).then(|| if tab.count > 99 { "99+".to_string() } else { tab.count.to_string() });
        let count_font = FontId::proportional(theme::text::SMALL);
        let pill_w = count.as_ref().map_or(0.0, |c| measure(c.clone(), count_font.clone()) + size::GAP_M);
        let name_w = measure(tab.name.to_string(), font(true));
        let w = size::GAP_L * 2.0 + name_w + if count.is_some() { size::GAP_S + pill_w } else { 0.0 };
        let (r, resp) = theme::kit::hand_drawn_selected(ui, vec2(w, size::HEADER), Sense::click(), tab.name, i == active);
        let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        let on = i == active;
        plate(&p, r, on, &resp, Joins::Panel);
        let at = pos2(r.left() + size::GAP_L, r.center().y);
        p.text(at, egui::Align2::LEFT_CENTER, tab.name, font(on), ink(on, resp.hovered()));
        if let Some(c) = count {
            let pill = Rect::from_min_size(pos2(at.x + name_w + size::GAP_S, r.center().y - size::ICON / 2.0), vec2(pill_w, size::ICON));
            p.rect_filled(pill, size::GAP_S, if tab.alert { theme::DANGER } else { theme::CONTROL });
            let ink = if tab.alert { theme::BACKGROUND } else { theme::TEXT_SECONDARY };
            p.text(pill.center(), egui::Align2::CENTER_CENTER, c, count_font, ink);
        }
        let resp = if tab.tip.is_empty() { resp } else { resp.on_hover_text(tab.tip) };
        if resp.clicked() {
            picked = Some(i);
        }
    }
    picked
}

/// An open document.
#[derive(Clone, Copy, Debug, Default)]
pub struct Document<'a> {
    pub name: &'a str,
    pub open: bool,
    /// An orange dot after the name.
    pub unsaved: bool,
    /// The tooltip of the ×; `None` for a tab that cannot be closed now.
    pub close: Option<&'a str>,
}

pub struct DocumentOut {
    /// The tab itself, for its tooltip, menu and dragging.
    pub tab: Response,
    /// The × or a middle click asked to close it.
    pub closed: bool,
}

/// How wide a document tab is whose name measures `name_w`. Room for the × is kept on every tab that has one, so no
/// tab moves when the pointer or the open tab does.
pub fn document_width(name_w: f32, unsaved: bool, closable: bool) -> f32 {
    let dot = if unsaved { size::GAP_S + DOT } else { 0.0 };
    let close = if closable { size::GAP_S + size::ICON } else { 0.0 };
    size::GAP_M + PICTURE + size::GAP_S + name_w.min(NAME_MAX) + dot + close + size::GAP_M
}

/// One document tab; `picture` draws the icon or thumbnail at its start into the given square.
pub fn document(ui: &mut egui::Ui, doc: &Document, picture: impl FnOnce(&Painter, Rect)) -> DocumentOut {
    let text = theme::elide(ui.painter(), doc.name, &font(true), NAME_MAX, true);
    let name_w = ui.painter().layout_no_wrap(text.clone(), font(true), theme::TEXT).size().x;
    let w = document_width(name_w, doc.unsaved, doc.close.is_some());
    let (r, tab) = theme::kit::hand_drawn_selected(ui, vec2(w, size::HEADER), Sense::click_and_drag(), doc.name, doc.open);
    let close = doc.close.map(|tip| {
        let at = Rect::from_center_size(pos2(r.right() - size::GAP_M - size::ICON / 2.0, r.center().y), vec2(size::ICON, size::ICON));
        // Easier to hit than the × is big.
        let hit = at.expand(size::GAP_S / 2.0);
        let resp = theme::kit::name(ui, ui.interact(hit, tab.id.with("close"), Sense::click()), tip).on_hover_text(tip);
        (at, resp)
    });
    // A document that has just become the open one is scrolled into sight (opened from a tree or a search).
    // Remembered by name, since two can be open beside each other, with the pass that last drew it open: a tab that was
    // closed since then is a new one.
    if doc.open {
        let (seen, now) = (ui.scope_id().with(("open_document", doc.name)), ui.ctx().cumulative_pass_nr());
        let before = ui.data_mut(|d| {
            let before = d.get_temp::<u64>(seen);
            d.insert_temp(seen, now);
            before
        });
        if before.is_none_or(|last| last + 1 < now) {
            tab.scroll_to_me(None);
        }
    }
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    let hovered = ui.rect_contains_pointer(r);
    plate(&p, r, doc.open, &tab, Joins::Document);
    let square = Rect::from_min_size(pos2(r.left() + size::GAP_M, r.center().y - PICTURE / 2.0), vec2(PICTURE, PICTURE));
    picture(&p, square);
    let at = pos2(square.right() + size::GAP_S, r.center().y);
    let name = p.text(at, egui::Align2::LEFT_CENTER, text, font(doc.open), ink(doc.open, hovered));
    if doc.unsaved {
        p.circle_filled(pos2(name.right() + size::GAP_S + DOT / 2.0, r.center().y), DOT / 2.0, theme::ACCENT);
    }
    let mut closed = doc.close.is_some() && tab.middle_clicked();
    if let Some((at, resp)) = close {
        if doc.open || hovered {
            if resp.hovered() {
                theme::look::choice(&p, at, theme::look::State::Hover);
            }
            theme::glyph(&p, "close", at.center(), ink(false, resp.hovered()));
        }
        closed |= resp.clicked();
    }
    DocumentOut { tab, closed }
}

/// The usual picture of a document tab: an icon, quieter than the name.
pub fn icon(glyph: &'static str) -> impl FnOnce(&Painter, Rect) {
    move |p, r| theme::glyph(p, glyph, r.center(), theme::TEXT_SECONDARY)
}

#[cfg(test)]
#[path = "../../tests/unit/ui/tabs.rs"]
mod tests;
