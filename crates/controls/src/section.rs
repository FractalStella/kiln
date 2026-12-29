//! What splits a panel or a page into parts: the section heading, the fold, and the cards of a page. A heading is a BAR
//! band across the panel, so it never floats.
use crate::button::fold_icon;
use crate::menu::MENU_WIDEST;
use crate::{by_hand, text as words};
use egui::collapsing_header::CollapsingState;
use egui::containers::menu::is_in_menu;
use egui::{
    Align, AsIdSalt, Color32, FontId, Frame, IdSalt, Label, Layout, Margin, Painter, Pos2, Rect, Response, RichText, Role, Sense, Stroke,
    TextStyle, Ui, UiBuilder, UiStackInfo, WidgetInfo, pos2, vec2,
};
use kiln_look::colours::*;
use kiln_look::sizes::{BORDER, CONTROL as HIGH, ICON, ROUND, gap, text};
use kiln_look::{Icon, fonts, states};
use std::borrow::Cow;

/// A heading's height and the room around it.
const HEIGHT: f32 = 26.0;
const ABOVE: f32 = 6.0;
const BELOW: f32 = 4.0;
/// The heading's font: the body size of where it stands .
fn heading_font(ui: &Ui) -> FontId {
    FontId::new(TextStyle::Body.resolve(ui.style()).size, fonts::medium())
}

/// The room for a heading. A menu's available width is the whole screen: a full-width heading would stretch it.
fn heading_width(ui: &Ui) -> f32 {
    if is_in_menu(ui) { ui.available_width().min(MENU_WIDEST) } else { ui.available_width() }
}

/// The band behind a heading: past the body's inset to the panel's edges, never past what the panel shows.
fn band(ui: &Ui, rect: Rect, fill: Color32) {
    let inset = if is_in_menu(ui) { 0.0 } else { gap::M };
    ui.painter().rect_filled(rect.expand2(vec2(inset, 0.0)).intersect(ui.clip_rect()), 0.0, fill);
}

/// The heading of a part of a panel. In a line of controls it is only its words.
pub fn heading(ui: &mut Ui, title: &str) {
    let font = heading_font(ui);
    if ui.layout().is_horizontal() {
        ui.add(Label::new(RichText::new(title).font(font).color(TEXT_SECONDARY)).truncate());
        return;
    }
    ui.add_space(ABOVE);
    let (rect, _) = ui.allocate_exact_size(vec2(heading_width(ui), HEIGHT), Sense::hover());
    band(ui, rect, BAR);
    let title = words::one_line(ui.painter(), title, font, TEXT, rect.width());
    ui.painter().galley(pos2(rect.left(), rect.center().y - title.size().y / 2.0), title, TEXT);
    ui.add_space(BELOW);
}

/// A heading that also holds controls (buttons at its right): the same row, room and band. `add` lays the row out from the
/// left and starts with [`title`]. `sense` says whether the row itself can be clicked.
pub fn heading_with(ui: &mut Ui, sense: Sense, add: impl FnOnce(&mut Ui)) -> Response {
    ui.add_space(ABOVE);
    let (rect, resp) = ui.allocate_exact_size(vec2(heading_width(ui), HEIGHT), sense);
    band(ui, rect, if resp.hovered() && sense.senses_click() { HOVER } else { BAR });
    add(&mut ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::left_to_right(Align::Center))));
    ui.add_space(BELOW);
    resp
}

/// The title inside [`heading_with`]. A click on the words reaches the row.
pub fn title(ui: &mut Ui, title: &str) {
    let font = heading_font(ui);
    ui.add(Label::new(RichText::new(title).font(font).color(TEXT)).selectable(false).truncate());
}

/// A fold arrow and its words, for a row the caller lays out itself. Clicking either folds.
pub fn folds(ui: &mut Ui, open: bool, text: RichText) -> Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap::S;
        let arrow = by_hand::area(ui, vec2(ICON, HIGH), Sense::click(), if open { "Fold" } else { "Unfold" });
        let words = ui.add(Label::new(text).sense(Sense::click()));
        let hot = arrow.hovered() || words.hovered();
        fold_icon(open).draw(ui.painter(), arrow.rect.center(), if hot { TEXT } else { TEXT_SECONDARY });
        arrow.union(words)
    })
    .inner
}

type PaintIcon<'a> = Box<dyn 'a + FnOnce(&Painter, Pos2)>;

/// Marks the body of a [`Fold`] for the folds in it.
const BODY: &str = "kiln_fold_body";

/// A heading that folds what comes under it. Whether it is open is remembered under its id. At the top level it is a
/// section band; inside another one, or `plain`, it is a quiet row and its body is set in.
#[must_use = "call `show`"]
pub struct Fold<'a> {
    title: Cow<'a, str>,
    id: IdSalt,
    default_open: bool,
    unfold: bool,
    plain: bool,
    reveal: bool,
    tip: &'a str,
    icon: Option<PaintIcon<'a>>,
}

/// What a [`Fold`] drew.
pub struct Folded<R> {
    /// Its heading: click it to fold, right-click it for a menu.
    pub heading: Response,
    /// What the body gave back; None while it is folded.
    pub body: Option<R>,
}

impl<'a> Fold<'a> {
    /// The title is also its id: give an `id` when the title changes or stands twice in one place.
    pub fn new(title: impl Into<Cow<'a, str>>) -> Self {
        let title = title.into();
        let id = IdSalt::new(&*title);
        Fold { title, id, default_open: false, unfold: false, plain: false, reveal: false, tip: "", icon: None }
    }
    /// Its own id within this place.
    pub fn id(mut self, id: impl AsIdSalt) -> Self {
        self.id = IdSalt::new(id);
        self
    }
    /// Open until the user folds it.
    pub fn starts_open(mut self, open: bool) -> Self {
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
    /// Scrolls what a click opened into view, for a fold near the foot of a long page.
    pub fn reveal(mut self) -> Self {
        self.reveal = true;
        self
    }
    /// What is in it, for the tooltip of its heading.
    pub fn tip(mut self, tip: &'a str) -> Self {
        self.tip = tip;
        self
    }
    /// An icon before the title.
    pub fn icon(self, icon: Icon, colour: Color32) -> Self {
        self.icon_with(move |p, at| icon.draw(p, at, colour))
    }
    /// An icon the theme does not have: `paint` draws it around the point it is given.
    pub fn icon_with(mut self, paint: impl 'a + FnOnce(&Painter, Pos2)) -> Self {
        self.icon = Some(Box::new(paint));
        self
    }

    /// Whether it stands inside another fold: that one is the section, this one a part of it.
    fn quiet(&self, ui: &Ui) -> bool {
        // Not by egui's own kind of body: the inside of every window is one too.
        self.plain || ui.stack().iter().any(|part| part.tags().contains(BODY))
    }

    /// Draws the heading and folds on a click.
    fn header(self, ui: &mut Ui) -> (CollapsingState, Response) {
        let quiet = self.quiet(ui);
        let id = ui.make_persistent_id(self.id);
        let mut state = CollapsingState::load_with_default_open(ui.ctx(), id, self.default_open);
        if self.unfold {
            state.set_open(true);
            state.store(ui.ctx());
        }
        if !quiet {
            ui.add_space(ABOVE);
        }
        let height = if quiet { HIGH } else { HEIGHT };
        let (rect, resp) = ui.allocate_exact_size(vec2(heading_width(ui), height), Sense::click());
        if resp.clicked() {
            state.toggle(ui);
            state.store(ui.ctx());
        }
        let open = state.is_open();
        resp.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), open, &*self.title));
        match (quiet, resp.hovered()) {
            (_, true) => band(ui, rect, HOVER),
            (false, false) => band(ui, rect, BAR),
            (true, false) => {}
        }
        states::focus_ring(ui, &resp);
        let ink = if quiet && !resp.hovered() { TEXT_SECONDARY } else { TEXT };
        let place = |left: f32| pos2(left + ICON / 2.0, rect.center().y);
        let mut left = rect.left();
        fold_icon(open).draw(ui.painter(), place(left), ink);
        left += ICON + gap::S;
        if let Some(paint) = self.icon {
            paint(ui.painter(), place(left));
            left += ICON + gap::S;
        }
        let font = if quiet { TextStyle::Body.resolve(ui.style()) } else { heading_font(ui) };
        let room = (rect.right() - left).max(0.0);
        let title = words::one_line(ui.painter(), &self.title, font, ink, room);
        ui.painter().galley(pos2(left, rect.center().y - title.size().y / 2.0), title, ink);
        let resp = if self.tip.is_empty() { resp } else { resp.on_hover_text(self.tip) };
        if !quiet {
            ui.add_space(BELOW);
        }
        (state, resp)
    }

    /// Only the heading. True while it is open: the caller draws the body.
    pub fn head(self, ui: &mut Ui) -> bool {
        self.header(ui).0.is_open()
    }

    /// Draws the heading, and while it is open what `add` draws.
    pub fn show<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> Folded<R> {
        let quiet = self.quiet(ui);
        let reveal = self.reveal;
        let (mut state, heading) = self.header(ui);
        let body = state.show_body_unindented(ui, |ui| {
            let body = UiBuilder::new().ui_stack_info(UiStackInfo::default().with_tag(BODY));
            if !quiet {
                return ui.scope_builder(body, add).inner;
            }
            let rect = ui.available_rect_before_wrap();
            let inner = Rect::from_min_max(pos2(rect.left() + ICON, rect.top()), rect.max);
            ui.scope_builder(body.max_rect(inner), add).inner
        });
        if reveal {
            // The body grows over several frames: follow it until it is all there.
            let following = heading.id.with("reveal");
            if heading.clicked() {
                ui.data_mut(|d| d.insert_temp(following, state.is_open()));
            }
            if let Some(body) = &body
                && ui.data(|d| d.get_temp::<bool>(following)).unwrap_or(false)
            {
                ui.scroll_to_rect(heading.rect.union(body.response.rect), None);
                if state.openness(ui.ctx()) < 1.0 {
                    ui.ctx().request_repaint();
                } else {
                    ui.data_mut(|d| d.insert_temp(following, false));
                }
            }
        }
        Folded { heading, body: body.map(|b| b.inner) }
    }
}

/// The frame of a few controls that belong together: a list entry, an option.
pub fn group_frame() -> Frame {
    Frame::NONE.fill(BAR).corner_radius(ROUND).inner_margin(Margin::same(gap::M as i8))
}

/// A few controls that belong together, on a ground of their own, as wide as the panel.
pub fn group<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let out = group_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui)
    });
    out.inner
}

/// The frame of a part of a page.
fn card_frame() -> Frame {
    Frame::NONE.fill(BAR).corner_radius(ROUND).inner_margin(Margin::same(gap::L as i8))
}

/// The title of a card.
fn card_title(ui: &mut Ui, title: &str) -> Response {
    ui.add(Label::new(RichText::new(title).font(FontId::new(text::HEADING, fonts::medium())).color(TEXT)).selectable(false).truncate())
}

/// A part of a page: an icon and a title (`tip` is its tooltip) above what `add` draws.
pub fn card<R>(ui: &mut Ui, title: &str, tip: &str, icon: Icon, add: impl FnOnce(&mut Ui) -> R) -> R {
    let out = card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (at, _) = ui.allocate_exact_size(vec2(ICON, HIGH), Sense::hover());
            icon.draw(ui.painter(), at.center(), TEXT_SECONDARY);
            let title = card_title(ui, title);
            if !tip.is_empty() {
                title.on_hover_text(tip);
            }
        });
        add(ui)
    });
    out.inner
}

/// A [`card`] that folds away. The caller keeps `open`.
pub fn card_that_folds<R>(ui: &mut Ui, open: &mut bool, title: &str, tip: &str, icon: Icon, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    let out = card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        let resp = by_hand::area_chosen(ui, vec2(ui.available_width(), HIGH), Sense::click(), title, *open);
        states::focus_ring(ui, &resp);
        let ink = if resp.hovered() { TEXT } else { TEXT_SECONDARY };
        let mut row = ui.new_child(UiBuilder::new().max_rect(resp.rect).layout(Layout::left_to_right(Align::Center)));
        for icon in [fold_icon(*open), icon] {
            let (at, _) = row.allocate_exact_size(vec2(ICON, HIGH), Sense::hover());
            icon.draw(row.painter(), at.center(), ink);
        }
        card_title(&mut row, title);
        let resp = if tip.is_empty() { resp } else { resp.on_hover_text(tip) };
        if resp.clicked() {
            *open = !*open;
        }
        open.then(|| add(ui))
    });
    out.inner
}

/// One thing of a list of cards: its icon at the left, what `add` draws beside it. `chosen` outlines it.
pub fn item_card<R>(ui: &mut Ui, icon: Icon, colour: Color32, chosen: bool, add: impl FnOnce(&mut Ui) -> R) -> R {
    let (fill, edge) = if chosen { (SELECTED, SELECTED_EDGE) } else { (BAR, Color32::TRANSPARENT) };
    let out = group_frame().fill(fill).stroke(Stroke::new(BORDER, edge)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_top(|ui| {
            let (at, _) = ui.allocate_exact_size(vec2(HIGH, HIGH), Sense::hover());
            icon.draw(ui.painter(), at.center(), colour);
            ui.vertical(|ui| {
                ui.set_width(ui.available_width());
                add(ui)
            })
            .inner
        })
        .inner
    });
    out.inner
}
