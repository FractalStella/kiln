//! The one kind of tab. The open tab is lighter than its strip, joined to what it opens and has one orange line on top.
//! A dock draws its panel headers with [`plate`]; a row of panels without a dock uses [`panels`], an open file, canvas,
//! board or scene uses [`document`], both inside a [`strip`]. Views inside one panel are not tabs: they are
//! `choice::row`.
use crate::scroll::bars_beside;
use crate::{by_hand, text as words};
use egui::scroll_area::ScrollBarVisibility;
use egui::{
    Align, Align2, Color32, CornerRadius, FontFamily, FontId, Galley, Layout, Painter, Pos2, Rect, Response, ScrollArea, Sense, Stroke,
    StrokeKind, Ui, UiBuilder, pos2, vec2,
};
use kiln_look::colours::*;
use kiln_look::sizes::{FOCUS_RING, HEADER, ICON, TAB_LINE, gap, text};
use kiln_look::{Icon, State, fonts, see_through, states};

/// A longer document name is cut short with an ellipsis; the tab's tooltip has it whole.
const NAME_MAX: f32 = 160.0;
/// The square a document tab's icon (or thumbnail) is drawn in.
const PICTURE: f32 = ICON + gap::S;
/// The dot after the name of a document with unsaved changes.
const DOT: f32 = 6.0;
/// The corners of the open tab.
const ROUND: u8 = 4;

/// What the open tab opens: its fill is that thing's colour, so the two are one shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Joins {
    Panel,
    Document,
}

impl Joins {
    /// The colour of what the tab opens.
    pub fn colour(self) -> Color32 {
        match self {
            Joins::Panel => DOCK,
            Joins::Document => BAR,
        }
    }
}

/// The font of a tab's name.
pub fn font(open: bool) -> FontId {
    FontId::new(text::BODY, if open { fonts::medium() } else { FontFamily::Proportional })
}

/// The colour of a tab's name.
pub fn ink(open: bool, hovered: bool) -> Color32 {
    if open || hovered { TEXT } else { TEXT_SECONDARY }
}

/// The shape behind a tab's content, in every strip of Kiln.
pub fn plate(p: &Painter, r: Rect, open: bool, resp: &Response, joins: Joins) {
    if open {
        p.rect_filled(r, CornerRadius { nw: ROUND, ne: ROUND, sw: 0, se: 0 }, joins.colour());
        let line = Rect::from_min_size(r.min, vec2(r.width(), TAB_LINE));
        p.rect_filled(line, 0.0, ACCENT);
    } else if resp.hovered() {
        states::choice(p, r.shrink2(vec2(0.0, gap::S)), State::Hover);
    }
    if resp.has_focus() {
        p.rect_stroke(r, ROUND, Stroke::new(FOCUS_RING, TEXT), StrokeKind::Inside);
    }
}

/// The number after a tab's name, in a pill. Nothing for zero.
pub struct Count(Option<std::sync::Arc<Galley>>);

impl Count {
    /// Lays out `count`, for what is measured before it is drawn.
    pub fn new(p: &Painter, count: usize) -> Self {
        let words = if count > 99 { "99+".to_string() } else { count.to_string() };
        Count((count > 0).then(|| p.layout_no_wrap(words, FontId::proportional(text::SMALL), Color32::PLACEHOLDER)))
    }

    /// The room it takes after the name, with the gap before it.
    pub fn width(&self) -> f32 {
        self.0.as_ref().map_or(0.0, |words| gap::S + words.size().x + gap::M)
    }

    /// Draws it after a name that ends at `at`; `alert` when it counts errors.
    pub fn draw(self, p: &Painter, at: Pos2, alert: bool) {
        let width = self.width() - gap::S;
        let Some(words) = self.0 else { return };
        let pill = Rect::from_min_size(pos2(at.x + gap::S, at.y - ICON / 2.0), vec2(width, ICON));
        p.rect_filled(pill, gap::S, if alert { DANGER } else { CONTROL });
        p.galley(pill.center() - words.size() / 2.0, words, if alert { BACKGROUND } else { TEXT_SECONDARY });
    }
}

/// The bar tabs stand on, over the full width left in `ui`; what comes next is joined to it.
pub fn strip<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let rect = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), HEADER));
    ui.painter().rect_filled(rect, 0.0, see_through::fill(ui.ctx(), PANEL_HEADER));
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::left_to_right(Align::Center)));
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    child.spacing_mut().item_spacing.x = gap::S;
    let out = add(&mut child);
    let spacing = std::mem::take(&mut ui.spacing_mut().item_spacing);
    ui.advance_cursor_after_rect(rect);
    ui.spacing_mut().item_spacing = spacing;
    out
}

/// Tabs that do not all fit scroll sideways (the wheel does it). No bar: the strip has no room for one.
pub fn scroll<R>(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let area = ScrollArea::horizontal().id_salt(id).auto_shrink([true, false]).scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden);
    ui.scope(|ui| {
        // Without the margin a list keeps for its bar, which would push away what comes after the tabs.
        bars_beside(ui);
        area.show(ui, |ui| ui.horizontal(add).inner).inner
    })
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
pub fn panels(ui: &mut Ui, tabs: &[Panel], active: usize) -> Option<usize> {
    scroll(ui, "panels", |ui| panel_row(ui, tabs, active))
}

/// The tabs of [`panels`], one after the other.
fn panel_row(ui: &mut Ui, tabs: &[Panel], active: usize) -> Option<usize> {
    let mut picked = None;
    for (i, tab) in tabs.iter().enumerate() {
        let count = Count::new(ui.painter(), tab.count);
        let name_w = words::width(ui.painter(), tab.name, font(true));
        let w = gap::L * 2.0 + name_w + count.width();
        let resp = by_hand::area_chosen(ui, vec2(w, HEADER), Sense::click(), tab.name, i == active);
        let r = resp.rect;
        let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        let on = i == active;
        plate(&p, r, on, &resp, Joins::Panel);
        let at = pos2(r.left() + gap::L, r.center().y);
        p.text(at, Align2::LEFT_CENTER, tab.name, font(on), ink(on, resp.hovered()));
        count.draw(&p, pos2(at.x + name_w, at.y), tab.alert);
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
    /// The tooltip of the button that moves it into its own window, or back; `None` for one that has no such button.
    pub window: Option<&'a str>,
}

/// What was done to a [`document`] tab.
pub struct DocumentOut {
    /// The tab itself, for its tooltip, menu and dragging.
    pub tab: Response,
    /// The × or a middle click asked to close it.
    pub closed: bool,
    /// The button for its own window was clicked.
    pub window: bool,
}

/// How wide a document tab is. Room for its buttons is kept on every tab that has them, so no tab moves when the pointer
/// or the open tab does.
pub fn document_width(p: &Painter, doc: &Document) -> f32 {
    let name = words::width(p, doc.name, font(true)).min(NAME_MAX);
    let dot = if doc.unsaved { gap::S + DOT } else { 0.0 };
    let buttons = [doc.window, doc.close].iter().flatten().count() as f32 * (gap::S + ICON);
    gap::M + PICTURE + gap::S + name + dot + buttons + gap::M
}

/// One document tab; `picture` draws the icon or thumbnail at its start into the given square.
pub fn document(ui: &mut Ui, doc: &Document, picture: impl FnOnce(&Painter, Rect)) -> DocumentOut {
    let text = words::cut_middle(ui.painter(), doc.name, &font(true), NAME_MAX);
    let w = document_width(ui.painter(), doc);
    let tab = by_hand::area_chosen(ui, vec2(w, HEADER), Sense::click_and_drag(), doc.name, doc.open);
    let r = tab.rect;
    let mut right = r.right() - gap::M;
    let mut buttons = Vec::new();
    for (tip, icon, id) in [(doc.close, Icon::Close, "close"), (doc.window, Icon::PopOut, "window")] {
        let Some(tip) = tip else { continue };
        let at = Rect::from_center_size(pos2(right - ICON / 2.0, r.center().y), vec2(ICON, ICON));
        right = at.left() - gap::S;
        // Easier to hit than the icon is big.
        let resp = by_hand::at(ui, at.expand(gap::S / 2.0), tab.id.with(id), Sense::click(), tip).on_hover_text(tip);
        buttons.push((at, icon, resp));
    }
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
    let square = Rect::from_min_size(pos2(r.left() + gap::M, r.center().y - PICTURE / 2.0), vec2(PICTURE, PICTURE));
    picture(&p, square);
    let at = pos2(square.right() + gap::S, r.center().y);
    let name = p.text(at, Align2::LEFT_CENTER, text, font(doc.open), ink(doc.open, hovered));
    if doc.unsaved {
        p.circle_filled(pos2(name.right() + gap::S + DOT / 2.0, r.center().y), DOT / 2.0, ACCENT);
    }
    let mut out = DocumentOut { closed: doc.close.is_some() && tab.middle_clicked(), window: false, tab };
    for (at, icon, resp) in buttons {
        if doc.open || hovered || resp.has_focus() {
            if resp.hovered() {
                states::choice(&p, at, State::Hover);
            }
            icon.draw(&p, at.center(), ink(false, resp.hovered()));
        }
        let pressed = if icon == Icon::Close { &mut out.closed } else { &mut out.window };
        *pressed |= resp.clicked();
    }
    out
}

/// Lets the user drag the tabs of a strip to another place, and draws a line where the dragged one lands. When it is let
/// go: which one it was, and the one it goes in front of, None for the end.
pub fn dragged<K: Clone + PartialEq>(ui: &Ui, tabs: &[(K, Response)]) -> Option<(K, Option<K>)> {
    let (moved, resp) = tabs.iter().find(|(_, resp)| resp.dragged() || resp.drag_stopped())?;
    let at = ui.input(|i| i.pointer.latest_pos())?.x;
    let next = tabs.iter().find(|(_, resp)| at < resp.rect.center().x);
    // Beside itself it stays where it is.
    let from = tabs.iter().position(|(key, _)| key == moved)?;
    let to = next.map_or(tabs.len(), |(next, _)| tabs.iter().position(|(key, _)| key == next).unwrap_or_default());
    if to == from || to == from + 1 {
        return None;
    }
    match (resp.drag_stopped(), next) {
        (true, next) => return Some((moved.clone(), next.map(|(key, _)| key.clone()))),
        (false, Some((_, next))) => states::drop_line(ui.painter(), next.rect, states::DropEdge::Left),
        (false, None) => states::drop_line(ui.painter(), tabs.last()?.1.rect, states::DropEdge::Right),
    }
    None
}

/// The usual picture of a document tab: an icon, quieter than the name.
pub fn icon(icon: Icon) -> impl FnOnce(&Painter, Rect) {
    move |p, r| icon.draw(p, r.center(), TEXT_SECONDARY)
}
