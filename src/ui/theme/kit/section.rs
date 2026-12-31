//! What splits a panel or a page into parts: the section heading, the group that folds under one, and the cards of a
//! page. A heading is a BAR band across the panel, so it never floats.

use super::hand_drawn;
use crate::theme::{
    BAR, BORDER_WIDTH, HOVER, SELECTED, SELECTED_EDGE, TEXT, TEXT_SECONDARY, elide, focus_ring, glyph, not_reworked_corner, semibold, size,
    text,
};
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Layout, Margin, Painter, Pos2, Rect, Response, RichText, Sense, Stroke, Ui, UiKind,
    WidgetText, collapsing_header::CollapsingState, containers::menu::is_in_menu, pos2, vec2,
};

/// A section heading's height and the room around it.
const SECTION_H: f32 = 26.0;
const SECTION_ABOVE: f32 = 6.0;
const SECTION_BELOW: f32 = 4.0;
/// The height a `section_row` takes with the room around it.
pub const SECTION_ROW: f32 = SECTION_ABOVE + SECTION_H + SECTION_BELOW;
/// The widest a section heading grows inside a menu (the File menu's width, so the heading fills it, never more).
pub const MENU_SECTION_MAX_W: f32 = 320.0;
/// The corner of a card and of a group.
const CARD_ROUND: u8 = 4;

/// The heading's font: the body size of where it stands (`theme::chrome_scale`), semibold.
fn heading_font(ui: &Ui) -> FontId {
    FontId::new(egui::TextStyle::Body.resolve(ui.style()).size, semibold())
}

/// How much of a heading `Fold::head_with` gives to what stands at its end: a button of a few words in a menu's heading.
const HEAD_END_PART: f32 = 0.6;

/// The room for a heading. A menu's available width is the whole screen: a full-width heading would stretch it.
fn heading_width(ui: &Ui) -> f32 {
    if is_in_menu(ui) { ui.available_width().min(MENU_SECTION_MAX_W) } else { ui.available_width() }
}

/// The band behind a heading: past the body's inset to the panel's edges, never past what the panel shows.
fn band(ui: &Ui, rect: Rect, fill: Color32) {
    let inset = if is_in_menu(ui) { 0.0 } else { size::INSET };
    ui.painter().rect_filled(rect.expand2(vec2(inset, 0.0)).intersect(ui.clip_rect()), 0.0, fill);
}

/// A section heading in a dock or popover (owner 2026-12-16: no inset card, no accent mark).
pub fn section(ui: &mut Ui, title: &str) {
    let font = heading_font(ui);
    if ui.layout().is_horizontal() {
        ui.add(egui::Label::new(RichText::new(title).font(font).color(TEXT_SECONDARY)).truncate());
        return;
    }
    ui.add_space(SECTION_ABOVE);
    let (rect, _) = ui.allocate_exact_size(vec2(heading_width(ui), SECTION_H), Sense::hover());
    band(ui, rect, BAR);
    let shown = elide(ui.painter(), title, &font, rect.width(), false);
    ui.painter().text(rect.left_center(), Align2::LEFT_CENTER, shown, font, TEXT);
    ui.add_space(SECTION_BELOW);
}

/// A section heading that also holds controls (buttons at its right): the same row, room and band as `section`. `add`
/// lays the row out from the left; `section_title` writes the title in the heading's font. Returns the row's response,
/// which `sense` decides.
pub fn section_row(ui: &mut Ui, sense: Sense, add: impl FnOnce(&mut Ui)) -> Response {
    ui.add_space(SECTION_ABOVE);
    let (rect, resp) = ui.allocate_exact_size(vec2(heading_width(ui), SECTION_H), sense);
    band(ui, rect, if resp.hovered() && sense.senses_click() { HOVER } else { BAR });
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(Layout::left_to_right(Align::Center)));
    add(&mut child);
    ui.add_space(SECTION_BELOW);
    resp
}

/// A section heading's title inside `section_row`. Not selectable, so a click on the words reaches the row.
pub fn section_title(ui: &mut Ui, title: &str) {
    let font = heading_font(ui);
    ui.add(egui::Label::new(RichText::new(title).font(font).color(TEXT)).selectable(false).truncate());
}

/// A fold arrow and its words, for a row the caller lays out itself. Clicking either folds.
pub fn disclosure(ui: &mut Ui, open: bool, text: RichText) -> Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = size::GAP_S;
        let (at, arrow) = hand_drawn(ui, vec2(size::ICON, size::CONTROL), Sense::click(), "Fold");
        let words = ui.add(egui::Label::new(text).sense(Sense::click()));
        let hot = arrow.hovered() || words.hovered();
        glyph(ui.painter(), fold_arrow(open), at.center(), if hot { TEXT } else { TEXT_SECONDARY });
        arrow.union(words)
    })
    .inner
}

pub(in crate::ui::theme) fn fold_arrow(open: bool) -> &'static str {
    if open { "down" } else { "right" }
}

type PaintIcon<'a> = Box<dyn 'a + FnOnce(&Painter, Pos2)>;

/// A heading that folds what comes under it. Whether it is open is remembered under its id. At the top level it is a
/// section band; inside another one, or `plain`, it is a quiet row and its body is set in.
#[must_use]
pub struct Fold<'a> {
    title: WidgetText,
    id: egui::IdSalt,
    default_open: bool,
    unfold: bool,
    plain: bool,
    reveal: bool,
    help: &'a str,
    room_right: f32,
    icon: Option<PaintIcon<'a>>,
}

pub struct FoldResponse<R> {
    pub header_response: Response,
    /// What the body gave back; None while it is folded.
    pub body_returned: Option<R>,
}

impl<'a> Fold<'a> {
    /// The title is also its id: give an `id_salt` when the title changes or stands twice in one place.
    pub fn new(title: impl Into<WidgetText>) -> Self {
        let title = title.into();
        let id = egui::IdSalt::new(title.text());
        Fold { title, id, default_open: false, unfold: false, plain: false, reveal: false, help: "", room_right: 0.0, icon: None }
    }
    pub fn id_salt(mut self, id_salt: impl egui::AsIdSalt) -> Self {
        self.id = egui::IdSalt::new(id_salt);
        self
    }
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }
    /// Opens it in this frame when `now`, for a button elsewhere that leads to it. It can be folded again after.
    pub fn unfold(mut self, now: bool) -> Self {
        self.unfold = now;
        self
    }
    /// A quiet row instead of a band: for a tree, or a few rare settings inside a group.
    pub fn plain(mut self) -> Self {
        self.plain = true;
        self
    }
    /// Scrolls what a click opened into view, for a fold near the foot of a long page. With only the heading (`head`,
    /// `head_with`), the heading goes to the top.
    pub fn reveal(mut self) -> Self {
        self.reveal = true;
        self
    }
    pub fn help(mut self, help: &'a str) -> Self {
        self.help = help;
        self
    }
    /// Keeps the title off this much of the right end, where the caller puts buttons over the heading.
    pub fn room_right(mut self, width: f32) -> Self {
        self.room_right = width;
        self
    }
    pub fn icon(self, id: &'a str, tint: Color32) -> Self {
        self.icon_with(move |p, at| glyph(p, id, at, tint))
    }
    /// An icon the theme does not have: `paint` draws it around the point it is given.
    pub fn icon_with(mut self, paint: impl 'a + FnOnce(&Painter, Pos2)) -> Self {
        self.icon = Some(Box::new(paint));
        self
    }

    /// Whether it stands inside another fold: that one is the section, this one a part of it.
    fn quiet(&self, ui: &Ui) -> bool {
        self.plain || ui.stack().iter().any(|s| s.kind() == Some(UiKind::Collapsible))
    }

    fn header(self, ui: &mut Ui) -> (CollapsingState, Response) {
        let quiet = self.quiet(ui);
        let id = ui.make_persistent_id(self.id);
        let mut state = CollapsingState::load_with_default_open(ui.ctx(), id, self.default_open);
        if self.unfold {
            state.set_open(true);
            state.store(ui.ctx());
        }
        if !quiet {
            ui.add_space(SECTION_ABOVE);
        }
        let height = if quiet { size::CONTROL } else { SECTION_H };
        let (rect, resp) = ui.allocate_exact_size(vec2(heading_width(ui), height), Sense::click());
        if resp.clicked() {
            state.toggle(ui);
            state.store(ui.ctx());
        }
        let open = state.is_open();
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), open, self.title.text()));
        let resp = super::finish(ui, resp);
        match (quiet, resp.hovered()) {
            (_, true) => band(ui, rect, HOVER),
            (false, false) => band(ui, rect, BAR),
            (true, false) => {}
        }
        focus_ring(ui, &resp);
        let ink = if quiet && !resp.hovered() { TEXT_SECONDARY } else { TEXT };
        let place = |left: f32| pos2(left + size::ICON / 2.0, rect.center().y);
        let mut left = rect.left();
        glyph(ui.painter(), fold_arrow(open), place(left), ink);
        left += size::ICON + size::GAP_S;
        if let Some(paint) = self.icon {
            paint(ui.painter(), place(left));
            left += size::ICON + size::GAP_S;
        }
        let font = if quiet { egui::TextStyle::Body.resolve(ui.style()) } else { heading_font(ui) };
        let room = (rect.right() - self.room_right - left).max(0.0);
        let title = self.title.into_galley(ui, Some(egui::TextWrapMode::Truncate), room, font);
        ui.painter().galley(pos2(left, rect.center().y - title.size().y / 2.0), title, ink);
        let resp = if self.help.is_empty() { resp } else { resp.on_hover_text(self.help) };
        if !quiet {
            ui.add_space(SECTION_BELOW);
        }
        (state, resp)
    }

    /// Only the heading. True while it is open: the caller draws the body.
    pub fn head(self, ui: &mut Ui) -> bool {
        self.only_header(ui).0
    }

    fn only_header(self, ui: &mut Ui) -> (bool, Response) {
        let reveal = self.reveal;
        let (state, resp) = self.header(ui);
        if reveal && resp.clicked() && state.is_open() {
            resp.scroll_to_me(Some(Align::TOP));
        }
        (state.is_open(), resp)
    }

    /// `head` with what `add` draws, from the right, over the end of the heading. The title keeps the rest.
    pub fn head_with(self, ui: &mut Ui, add: impl FnOnce(&mut Ui)) -> bool {
        let width = heading_width(ui) * HEAD_END_PART;
        let (open, resp) = self.room_right(width).only_header(ui);
        add(&mut heading_end(ui, resp.rect, width));
        open
    }

    pub fn show<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> FoldResponse<R> {
        let quiet = self.quiet(ui);
        let reveal = self.reveal;
        let (mut state, header_response) = self.header(ui);
        let body = state.show_body_unindented(ui, |ui| {
            if !quiet {
                return add(ui);
            }
            let rect = ui.available_rect_before_wrap();
            let inner = Rect::from_min_max(pos2(rect.left() + size::ICON, rect.top()), rect.max);
            ui.scope_builder(egui::UiBuilder::new().max_rect(inner), add).inner
        });
        if reveal {
            // The body grows over several frames: follow it until it is all there.
            let following = header_response.id.with("reveal");
            if header_response.clicked() {
                ui.data_mut(|d| d.insert_temp(following, state.is_open()));
            }
            if let Some(body) = &body
                && ui.data(|d| d.get_temp::<bool>(following)).unwrap_or(false)
            {
                ui.scroll_to_rect(header_response.rect.union(body.response.rect), None);
                if state.openness(ui.ctx()) < 1.0 {
                    ui.ctx().request_repaint();
                } else {
                    ui.data_mut(|d| d.insert_temp(following, false));
                }
            }
        }
        FoldResponse { header_response, body_returned: body.map(|b| b.inner) }
    }
}

/// The last `width` of a heading, to draw buttons over it from the right (`Fold::room_right`).
pub fn heading_end(ui: &mut Ui, heading: Rect, width: f32) -> Ui {
    let end = Rect::from_min_max(pos2(heading.right() - width, heading.top()), heading.max);
    ui.new_child(egui::UiBuilder::new().max_rect(end).layout(Layout::right_to_left(Align::Center)))
}

/// `Fold::head` in one call: `if kit::fold(ui, "bones", "Bones", true) { ... }`.
pub fn fold(ui: &mut Ui, id_salt: impl egui::AsIdSalt, title: &str, default_open: bool) -> bool {
    Fold::new(title).id_salt(id_salt).default_open(default_open).head(ui)
}

/// The frame of a few controls that belong together: a list entry, an option.
pub fn group_frame() -> Frame {
    Frame::NONE.fill(BAR).corner_radius(CARD_ROUND).inner_margin(Margin::same(size::GAP_M as i8))
}

/// A few controls that belong together, on a ground of their own, as wide as the panel.
pub fn group<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let out = group_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui)
    });
    out.inner
}

fn card_frame() -> Frame {
    Frame::NONE.fill(BAR).corner_radius(CARD_ROUND).inner_margin(Margin::same(size::GAP_L as i8))
}

fn card_title(ui: &mut Ui, title: &str) -> Response {
    ui.add(egui::Label::new(RichText::new(title).font(FontId::new(text::HEADING, semibold())).color(TEXT)).selectable(false).truncate())
}

/// A part of a page: an icon and a title (`help` is its tooltip) above what `add` draws.
pub fn section_card<R>(ui: &mut Ui, title: &str, help: &str, icon: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let out = card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (at, _) = ui.allocate_exact_size(vec2(size::ICON, size::CONTROL), Sense::hover());
            glyph(ui.painter(), icon, at.center(), TEXT_SECONDARY);
            let title = card_title(ui, title);
            if !help.is_empty() {
                title.on_hover_text(help);
            }
        });
        add(ui)
    });
    out.inner
}

/// A `section_card` that folds away. The caller keeps `open`.
pub fn section_card_fold<R>(
    ui: &mut Ui,
    open: &mut bool,
    title: &str,
    help: &str,
    icon: &str,
    add: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    let out = card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        let (rect, resp) = hand_drawn(ui, vec2(ui.available_width(), size::CONTROL), Sense::click(), title);
        focus_ring(ui, &resp);
        let ink = if resp.hovered() { TEXT } else { TEXT_SECONDARY };
        let mut row = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(Layout::left_to_right(Align::Center)));
        for id in [fold_arrow(*open), icon] {
            let (at, _) = row.allocate_exact_size(vec2(size::ICON, size::CONTROL), Sense::hover());
            glyph(row.painter(), id, at.center(), ink);
        }
        card_title(&mut row, title);
        let resp = if help.is_empty() { resp } else { resp.on_hover_text(help) };
        if resp.clicked() {
            *open = !*open;
        }
        open.then(|| add(ui))
    });
    out.inner
}

/// One thing of a list of cards: its icon at the left, what `add` draws beside it. `chosen` gives it the outline of a
/// chosen tile, `not_reworked` the red corner of something not reworked yet.
pub fn item_card<R>(ui: &mut Ui, icon: &str, tint: Color32, chosen: bool, not_reworked: bool, add: impl FnOnce(&mut Ui) -> R) -> R {
    let (fill, edge) = if chosen { (SELECTED, SELECTED_EDGE) } else { (BAR, Color32::TRANSPARENT) };
    let out = group_frame().fill(fill).stroke(Stroke::new(BORDER_WIDTH, edge)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_top(|ui| {
            let (at, _) = ui.allocate_exact_size(vec2(size::CONTROL, size::CONTROL), Sense::hover());
            glyph(ui.painter(), icon, at.center(), tint);
            ui.vertical(|ui| {
                ui.set_width(ui.available_width());
                add(ui)
            })
            .inner
        })
        .inner
    });
    if not_reworked {
        not_reworked_corner(ui.painter(), out.response.rect);
    }
    out.inner
}

#[cfg(test)]
#[path = "../../../../tests/unit/ui/theme/section_tests.rs"]
mod tests;
