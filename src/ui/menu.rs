//! The one menu (docs/architecture.md, "Shared pieces"): drop-downs, submenus and right-click menus, and every row in
//! them. Each row has the same columns: an icon or a mark, the name, key caps or › at the right. A menu opens under its
//! button, never covers the top bar, and scrolls when it is taller than its room.
//!
//! - Open one: `of(&button).show(..)`, `more`, `icon`, `named`, `field`, `drop_down`, or `right_click`. `kit::menu_button` and the list of
//!   `kit::ComboBox` use the same container.
//! - Fill it: `item`, `item_if`, `check` (on or off), `choice` and `value` (one of several), `sub` (a submenu), `find` (a
//!   long list with a search field). `told`, `sub_told` and `find_told` say beside each name what it does, for a list
//!   whose names a beginner cannot know (the owner asked for it for Paint's nodes, 2026-12-29); elsewhere the tooltip does.
//!
//! The caller names each icon; none is guessed from the label. A name the user typed gets the icon of its kind, or "".
use crate::theme::{ACCENT, DANGER, SPACE_L, SPACE_M, SPACE_XS, TEXT, TEXT_MUTED, TEXT_SECONDARY, glyph_sized, look, size};
use eframe::egui::{
    self, Color32, FontId, Id, Popup, PopupCloseBehavior, Rect, RectAlign, Response, Stroke, StrokeKind, Ui, UiStack,
    containers::menu::{MenuConfig, MenuState, SubMenu, find_menu_root, is_in_menu, menu_style},
    pos2, vec2,
};

/// A row's icon: smaller than `size::ICON`, so a long menu stays light (owner, 2026-12-22).
const ICON: f32 = 14.0;
/// The middle of the icon column, and where names start.
const ICON_X: f32 = 13.0;
const TEXT_X: f32 = 26.0;
/// Room at the right for a submenu's ›.
const ARROW_W: f32 = 14.0;
/// A longer name is cut with … and shown whole in its tooltip.
const NAME_MAX_W: f32 = 320.0;
/// The least width of a menu.
const MIN_W: f32 = 160.0;
/// Side of a `badge`.
const BADGE: f32 = 14.0;
/// Room kept between a menu and the window's edge.
const EDGE: f32 = 4.0;
/// The search field of `find`, its list before that scrolls, and the most lines it draws.
const FIND_W: f32 = 240.0;
const FIND_H: f32 = 12.0 * size::MENU_ROW;
const FIND_MOST: usize = 100;
/// A row that says what it does: where that starts, and how wide the row is. A group's rows fit beside the menu
/// in a window 1024 wide.
const TOLD_X: f32 = 190.0;
const TOLD_W: f32 = 384.0;
/// A menu is never lower than this, however little room there is.
const LEAST_H: f32 = 80.0;

/// What stands in a row's icon column.
#[derive(Clone, Copy)]
enum Mark<'a> {
    Icon(&'a str, Option<Color32>),
    /// A box with a tick when on.
    Check(bool),
    /// A ring with a dot when picked.
    Choice(bool),
}

/// One row. `text` may end in a shortcut ("Duplicate  Ctrl+D"), drawn as key caps at the right.
fn row(ui: &mut Ui, mark: Mark, text: &str, submenu: bool) -> Response {
    row_told(ui, mark, text, "", submenu)
}

/// `row` that says what it does, `what`, beside its name; "" when it does not.
fn row_told(ui: &mut Ui, mark: Mark, text: &str, what: &str, submenu: bool) -> Response {
    let (name, keys) = crate::theme::split_keys(text);
    let own = crate::ui::key_list::shown(keys);
    let keys = own.as_deref().unwrap_or(keys);
    let mut job = egui::text::LayoutJob::simple_singleline(
        name.to_string(),
        FontId::proportional(crate::theme::text::BODY),
        Color32::PLACEHOLDER, // the state decides, once the row is placed
    );
    let widest = if what.is_empty() { NAME_MAX_W } else { TOLD_X - TEXT_X - SPACE_M };
    job.wrap = egui::text::TextWrapping::truncate_at_width(widest);
    let gal = ui.painter().layout_job(job);
    let right = if submenu {
        ARROW_W
    } else if keys.is_empty() {
        0.0
    } else {
        SPACE_L + crate::theme::keycaps_width(ui.painter(), keys)
    };
    let wide = if what.is_empty() { TEXT_X + gal.size().x + right + SPACE_M } else { TOLD_W };
    let wanted = vec2(wide, size::MENU_ROW);
    let click = egui::Sense::click();
    let resp = match mark {
        Mark::Icon(..) => crate::theme::kit::hand_drawn(ui, wanted, click, name).1,
        Mark::Check(on) | Mark::Choice(on) => crate::theme::kit::hand_drawn_selected(ui, wanted, click, name, on).1,
    };
    // The whole row of the menu, not only the width of its text.
    let rect = resp.rect;
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let on = ui.is_enabled();
    let hot = on && (resp.hovered() || (submenu && submenu_open(ui, &resp)));
    let p = ui.painter();
    look::row(p, rect, if on && resp.is_pointer_button_down_on() { look::State::Pressed } else { look::State::row(false, hot) });
    let at = pos2(rect.left() + ICON_X, rect.center().y);
    let quiet = if hot { TEXT } else { TEXT_SECONDARY };
    let removes = matches!(mark, Mark::Icon(id, None) if id == "delete" || crate::theme::destroys(name));
    match mark {
        Mark::Icon("", _) => {}
        Mark::Icon(id, tint) => {
            let ink = tint.unwrap_or(if removes { DANGER } else { quiet });
            glyph_sized(p, id, at, if on { ink } else { TEXT_MUTED }, ICON);
        }
        Mark::Check(ticked) => {
            let line = Stroke::new(1.0, if ticked && on { ACCENT } else { TEXT_MUTED });
            p.rect_stroke(Rect::from_center_size(at, vec2(12.0, 12.0)), 2.0, line, StrokeKind::Inside);
            if ticked {
                glyph_sized(p, "check", at, if on { ACCENT } else { TEXT_MUTED }, 10.0);
            }
        }
        Mark::Choice(picked) => {
            let ink = if picked && on { ACCENT } else { TEXT_MUTED };
            p.circle_stroke(at, 5.5, Stroke::new(1.0, ink));
            if picked {
                p.circle_filled(at, 3.0, ink);
            }
        }
    }
    // Red text on the hover fill is only just readable: there the red icon alone keeps the warning.
    let ink = match (on, removes && !hot) {
        (false, _) => TEXT_MUTED,
        (_, true) => DANGER,
        _ => TEXT,
    };
    let cut = gal.elided;
    p.galley(pos2(rect.left() + TEXT_X, rect.center().y - gal.size().y / 2.0), gal, ink);
    if !what.is_empty() {
        let shade = if hot { TEXT_SECONDARY } else { TEXT_MUTED };
        let small = FontId::proportional(crate::theme::text::SMALL);
        let left = rect.left() + TOLD_X;
        let at = pos2(left, rect.center().y);
        crate::theme::text_fit(p, at, egui::Align2::LEFT_CENTER, what, small, shade, rect.right() - left - right - SPACE_M, false);
    }
    if submenu {
        glyph_sized(p, "right", pos2(rect.right() - SPACE_M, rect.center().y), if on { quiet } else { TEXT_MUTED }, 10.0);
    } else if !keys.is_empty() {
        let caps = if hot { TEXT_SECONDARY } else { TEXT_MUTED };
        crate::theme::keycaps(p, pos2(rect.right() - SPACE_M, rect.center().y), keys, caps);
    }
    crate::theme::focus_ring(ui, &resp);
    if cut { resp.on_hover_text(name) } else { resp }
}

/// A row that does something. `icon` is the action's, the same one everywhere, or "" to leave the column empty.
pub fn item(ui: &mut Ui, icon: &str, text: &str) -> Response {
    row(ui, Mark::Icon(icon, None), text, false)
}

/// `item` that says beside its name what it does.
pub fn told(ui: &mut Ui, icon: &str, text: &str, what: &str) -> Response {
    row_told(ui, Mark::Icon(icon, None), text, what, false)
}

/// `item`, greyed when it does not apply now. Its `on_disabled_hover_text` says why.
pub fn item_if(ui: &mut Ui, applies: bool, icon: &str, text: &str) -> Response {
    ui.add_enabled(applies, |ui: &mut Ui| item(ui, icon, text))
}

/// A row that stands for a thing (a card, a node, a kind of file): its icon takes the colour of its kind.
pub fn thing(ui: &mut Ui, icon: &str, tint: Color32, text: &str) -> Response {
    row(ui, Mark::Icon(icon, Some(tint)), text, false)
}

/// `thing` with a badge of its own instead of an icon: `draw` gets the square of the icon column.
pub fn badge(ui: &mut Ui, text: &str, draw: impl FnOnce(&egui::Painter, Rect)) -> Response {
    let resp = item(ui, "", text);
    draw(ui.painter(), Rect::from_center_size(pos2(resp.rect.left() + ICON_X, resp.rect.center().y), vec2(BADGE, BADGE)));
    resp
}

/// A setting that is on or off. Flips `on` when clicked.
pub fn check(ui: &mut Ui, on: &mut bool, text: &str) -> Response {
    let mut resp = tick(ui, *on, text);
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    resp
}

/// `check` for a setting kept elsewhere: shows `on`, and the caller changes it when clicked.
pub fn tick(ui: &mut Ui, on: bool, text: &str) -> Response {
    row(ui, Mark::Check(on), text, false)
}

/// One of several, `picked` or not.
pub fn choice(ui: &mut Ui, picked: bool, text: &str) -> Response {
    row(ui, Mark::Choice(picked), text, false)
}

/// `choice` that writes `this` into `current` when clicked.
pub fn value<V: PartialEq>(ui: &mut Ui, current: &mut V, this: V, text: &str) -> Response {
    let mut resp = choice(ui, *current == this, text);
    if resp.clicked() && *current != this {
        *current = this;
        resp.mark_changed();
    }
    resp
}

/// A row that opens a submenu beside it. A click in the submenu closes the menu when it does in the menu around it.
pub fn sub<R>(ui: &mut Ui, icon: &str, text: &str, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<Option<R>> {
    let resp = row(ui, Mark::Icon(icon, None), text, true);
    let inner = beside(ui, &resp, SubMenu::new(), add);
    egui::InnerResponse::new(inner, resp)
}

/// `sub` that says beside its name what is in it.
pub fn sub_told<R>(ui: &mut Ui, icon: &str, text: &str, what: &str, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<Option<R>> {
    let resp = row_told(ui, Mark::Icon(icon, None), text, what, true);
    let inner = beside(ui, &resp, SubMenu::new(), add);
    egui::InnerResponse::new(inner, resp)
}

/// A submenu that a click inside does not close.
fn staying() -> SubMenu {
    SubMenu::new().config(MenuConfig::new().close_behavior(PopupCloseBehavior::CloseOnClickOutside).style(style))
}

fn beside<R>(ui: &Ui, resp: &Response, menu: SubMenu, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    let height = beside_height(work_area(&resp.ctx), resp.rect);
    let id = SubMenu::id_from_widget_id(resp.id);
    // It goes a frame after its row said `done`: in the same one, the menu around it takes the click for one outside.
    let closing = id.with("done");
    if ui.data_mut(|d| d.remove_temp::<bool>(closing)).is_some() {
        MenuState::from_ui(ui, |state, _: &UiStack| state.open_item = None);
        return None;
    }
    let out = menu.show(ui, resp, |ui| body(ui, id, height, add)).map(|r| r.inner);
    if take_done(&resp.ctx) {
        ui.data_mut(|d| d.insert_temp(closing, true));
        ui.request_repaint();
    }
    out
}

fn done_id() -> Id {
    Id::unique("kiln_menu_done")
}

/// Closes the menu this row is in and leaves the menu around it open, where `ui.close()` closes both.
pub fn done(ui: &Ui) {
    ui.data_mut(|d| d.insert_temp(done_id(), true));
}

/// Whether a row said `done`: the innermost menu asks first.
fn take_done(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| d.remove_temp::<bool>(done_id())).is_some()
}

/// A small card of settings under `button` that clicks inside keep open. In a menu it opens beside it, as a submenu:
/// egui has one popup open at a time, so another one would close the menu.
pub fn card<R>(ui: &Ui, button: &Response, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    if is_in_menu(ui) { beside(ui, button, staying(), add) } else { of(button).stays_open().show(add).map(|r| r.inner) }
}

fn submenu_open(ui: &Ui, resp: &Response) -> bool {
    MenuState::from_ui(ui, |state, _: &UiStack| state.open_item == Some(SubMenu::id_from_widget_id(resp.id)))
}

/// A menu opened by a click on `button`.
#[must_use = "call `show`"]
pub struct Menu<'a> {
    button: &'a Response,
    id: Id,
    stays: bool,
    beside: bool,
    switch_to: bool,
    double: bool,
}

pub fn of(button: &Response) -> Menu<'_> {
    Menu { button, id: Popup::default_response_id(button), stays: false, beside: false, switch_to: false, double: false }
}

impl Menu<'_> {
    /// A click inside keeps it open, so several settings can be changed in a row; rows that act call `ui.close()`.
    pub fn stays_open(mut self) -> Self {
        self.stays = true;
        self
    }

    /// Opens at the right of the button instead of under it.
    pub fn beside(mut self) -> Self {
        self.beside = true;
        self
    }

    /// Opens with a double click: one click does something else.
    pub fn on_double_click(mut self) -> Self {
        self.double = true;
        self
    }

    /// Its own id, for a menu something else opens too.
    pub fn id(mut self, id: Id) -> Self {
        self.id = id;
        self
    }

    pub fn show<R>(self, add: impl FnOnce(&mut Ui) -> R) -> Option<egui::InnerResponse<R>> {
        let ctx = &self.button.ctx;
        let (area, anchor) = (work_area(ctx), self.button.rect);
        let (aligns, height): (&[RectAlign], f32) = if self.beside {
            (&[RectAlign::RIGHT_START, RectAlign::RIGHT_END, RectAlign::LEFT_START, RectAlign::LEFT_END], beside_height(area, anchor))
        } else {
            let (below, height) = place(area, anchor, full_height(ctx, self.id));
            let aligns: &[RectAlign] =
                if below { &[RectAlign::BOTTOM_START, RectAlign::BOTTOM_END] } else { &[RectAlign::TOP_START, RectAlign::TOP_END] };
            (aligns, height)
        };
        let close = if self.stays { PopupCloseBehavior::CloseOnClickOutside } else { PopupCloseBehavior::CloseOnClick };
        let mut popup = Popup::menu(self.button).id(self.id).close_behavior(close).style(style);
        popup = popup.align(aligns[0]).align_alternatives(&aligns[1..]);
        if self.switch_to {
            popup = popup.open_memory(Some(egui::SetOpenCommand::Bool(true)));
        } else if self.double {
            popup = popup.open_memory(self.button.double_clicked().then_some(egui::SetOpenCommand::Bool(true)));
        }
        let id = self.id;
        let out = popup.show(|ui| body(ui, id, height, add));
        // egui leaves a menu open when a click outside closes one of its submenus: it only sees a click while no
        // submenu is open (QA-0261).
        if take_done(ctx) || crate::theme::pressed_outside_windows(ctx) && Popup::is_id_open(ctx, id) {
            Popup::close_id(ctx, id);
        }
        out
    }
}

/// The id of the menu of a right click on `resp`. Its own: a drop-down or a tool group opens its list under egui's id
/// for the same control, and with one id a right click opened both.
fn right_click_id(resp: &Response) -> Id {
    Popup::default_response_id(resp).with("right_click")
}

/// Whether `resp` has a menu open: the one a click opens, or the one a right click opens.
pub fn open_on(resp: &Response) -> bool {
    [Popup::default_response_id(resp), right_click_id(resp)].into_iter().any(|id| Popup::is_id_open(&resp.ctx, id))
}

/// The menu of a right click on `resp`, at the pointer.
pub fn right_click<R>(resp: &Response, add: impl FnOnce(&mut Ui) -> R) -> Option<egui::InnerResponse<R>> {
    context(resp, Popup::context_menu(resp), add)
}

/// `right_click` on a thing of a list that is in a menu itself (Paint's canvases): egui has one popup open at a time, so
/// there it is a submenu at the pointer. It goes when the pointer moves on to something else of the list.
pub fn right_click_in<R>(ui: &Ui, resp: &Response, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    if !is_in_menu(ui) {
        return right_click(resp, add).map(|r| r.inner);
    }
    let id = right_click_id(resp);
    if resp.secondary_clicked()
        && let Some(at) = resp.interact_pointer_pos()
    {
        let menu = SubMenu::id_from_widget_id(id);
        MenuState::mark_shown(ui.ctx(), menu);
        MenuState::from_ui(ui, |state, _: &UiStack| state.open_item = Some(menu));
        ui.data_mut(|d| d.insert_temp(id, at));
    }
    let at: egui::Pos2 = ui.data(|d| d.get_temp(id))?;
    let mut point = resp.clone();
    point.id = id;
    point.rect = Rect::from_min_size(at, egui::Vec2::ZERO);
    point.interact_rect = point.rect;
    let out = beside(ui, &point, staying(), add);
    if out.is_none() {
        ui.data_mut(|d| d.remove_temp::<egui::Pos2>(id));
    }
    out
}

/// `right_click` for a tab: the menu opens under it, so it never covers the tab it is about.
pub fn right_click_under<R>(resp: &Response, add: impl FnOnce(&mut Ui) -> R) -> Option<egui::InnerResponse<R>> {
    context(resp, Popup::context_menu(resp).anchor(resp), add)
}

fn context<R>(resp: &Response, popup: Popup<'_>, add: impl FnOnce(&mut Ui) -> R) -> Option<egui::InnerResponse<R>> {
    let id = right_click_id(resp);
    // With no room below the pointer egui moves the menu up; no taller than the work area, it stays under the top bar.
    let height = work_area(&resp.ctx).height();
    popup
        .id(id)
        .style(style)
        .align(RectAlign::BOTTOM_START)
        .align_alternatives(&[RectAlign::BOTTOM_END])
        .show(|ui| body(ui, id, height, add))
}

/// A menu a key opens at a point of the window (Add, Merge, Insert key), with no button to hang from. It is shown while
/// it is called: the caller closes it, on a choice, Esc or a press outside the returned rectangle.
pub fn at_point(ctx: &egui::Context, id: Id, at: egui::Pos2, title: &str, add: impl FnOnce(&mut Ui)) -> Rect {
    let area = work_area(ctx);
    let shown = egui::Area::new(id)
        .fixed_pos(at)
        .constrain_to(area)
        .order(egui::Order::Foreground)
        .layout(egui::Layout::top_down_justified(egui::Align::Min))
        .show(ctx, |ui| {
            style(ui.style_mut());
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                body(ui, id, area.height(), |ui| {
                    ui.label(egui::RichText::new(title).strong());
                    add(ui);
                });
            });
        });
    shown.response.rect
}

/// What `kit::menu_button` does once its button is drawn: a menu under it. In an `egui::MenuBar`, moving to the next
/// button while a menu is open opens that one.
pub(super) fn under_button<R>(ui: &Ui, button: &Response, stays: bool, add: impl FnOnce(&mut Ui) -> R) -> Option<egui::InnerResponse<R>> {
    let mut menu = of(button);
    menu.stays = stays;
    let root = find_menu_root(ui);
    let in_bar = !is_in_menu(ui) && root.info.tags.contains(MenuConfig::MENU_CONFIG_TAG);
    let open_key = root.unique_id.with("kiln_open_menu");
    let id = menu.id;
    if in_bar && button.hovered() && !button.clicked() {
        let open: Option<Id> = ui.data(|d| d.get_temp(open_key));
        menu.switch_to = open.is_some_and(|o| o != id && Popup::is_id_open(ui.ctx(), o));
    }
    let out = menu.show(add);
    if in_bar && out.is_some() {
        ui.data_mut(|d| d.insert_temp(open_key, id));
    }
    out
}

/// The ☰ of a panel or bar, for what is needed rarely.
pub fn more(ui: &mut Ui, tip: &str, add: impl FnOnce(&mut Ui)) {
    let button = crate::theme::tool_button(ui, "menu", false, if tip.is_empty() { "More" } else { tip }, "", "");
    of(&button).stays_open().show(add);
}

/// An icon button that opens a menu, beside it when it is in a menu itself.
pub fn icon(ui: &mut Ui, id: &str, tip: &str, add: impl FnOnce(&mut Ui)) -> Response {
    let button = crate::theme::icon_btn(ui, id, tip);
    card(ui, &button, add);
    button
}

/// A menu with its icon and name on a bar (View, World, Camera). Inside a menu (the ☰, where `Tab::menus` draws) it is
/// a submenu.
pub fn named(ui: &mut Ui, icon: &str, text: &str, add: impl FnOnce(&mut Ui)) -> Response {
    if is_in_menu(ui) {
        return sub(ui, icon, text, add).response;
    }
    let button = crate::theme::icon_text_button(ui, icon, text, false, &format!("{text} menu"));
    of(&button).stays_open().show(add);
    button
}

/// `named` for a bar's button that shows what is picked now (a view, a size) or the ways of one tool: an arrow after
/// the text, and a `tip` that says what it does. With no `text` it is the icon alone.
pub fn pick(ui: &mut Ui, icon: &str, text: &str, selected: bool, tip: &str, add: impl FnOnce(&mut Ui)) -> Response {
    let label = if text.is_empty() { String::new() } else { format!("{text} ▾") };
    let button = crate::theme::icon_text_button(ui, icon, &label, selected, tip);
    card(ui, &button, add);
    button
}

/// A drop-down the width of its panel whose list holds more than plain choices (submenus, actions, a search field).
/// A plain list of choices is `kit::ComboBox`.
pub fn field(ui: &mut Ui, text: &str, add: impl FnOnce(&mut Ui)) -> Response {
    let width = ui.available_width().max(60.0);
    let button = crate::theme::kit::Button::new(egui::RichText::new(text).size(crate::theme::text::BODY));
    under_wide(ui, button.fill(crate::theme::BAR).corner_radius(2.0), width, None, add)
}

/// `field` in the value column of a property row, for a value with a mark of its own before its name (a colour, a
/// person, an icon): `(mark, name)`. It looks like the drop-downs around it.
pub fn drop_down<'a>(ui: &mut Ui, value: impl egui::IntoAtoms<'a>, add: impl FnOnce(&mut Ui)) -> Response {
    let width = ui.spacing().combo_width;
    under_wide(ui, crate::theme::kit::Button::new(value), width, None, add)
}

/// `drop_down` in a bar, `width` wide. The list is open under `id`, so picking in it something the button then shows does
/// not close it.
pub fn drop_down_in_bar<'a>(ui: &mut Ui, id: Id, value: impl egui::IntoAtoms<'a>, width: f32, add: impl FnOnce(&mut Ui)) -> Response {
    under_wide(ui, crate::theme::kit::Button::new(value), width, Some(id), add)
}

/// A button `width` wide with the arrow of a list, and the menu under it at least as wide.
fn under_wide(ui: &mut Ui, button: crate::theme::kit::Button<'_>, width: f32, id: Option<Id>, add: impl FnOnce(&mut Ui)) -> Response {
    let button = button.right_text(crate::theme::kit::arrow()).min_size(vec2(width, size::CONTROL)).truncate();
    // A long value is cut at `width` too: it would push what stands after it out of the row.
    let button = crate::theme::at_most(ui, width, |ui| ui.add(button));
    let menu = of(&button).stays_open();
    let menu = if let Some(id) = id { menu.id(id) } else { menu };
    menu.show(|ui| {
        ui.set_min_width(width);
        add(ui)
    });
    button
}

/// What a menu remembers while it is open, under `id`: made by `first` each time it opens, which the answer says too.
/// Give it back with `keep`.
pub fn kept<T: Clone + Send + Sync + 'static>(ui: &Ui, id: Id, first: impl FnOnce() -> T) -> (T, bool) {
    let now = ui.ctx().cumulative_pass_nr();
    let last: Option<(T, u64)> = ui.data(|d| d.get_temp(id));
    match last.filter(|(_, seen)| seen + 1 >= now) {
        Some((value, _)) => (value, false),
        None => (first(), true),
    }
}

pub fn keep<T: Clone + Send + Sync + 'static>(ui: &Ui, id: Id, value: T) {
    let now = ui.ctx().cumulative_pass_nr();
    ui.data_mut(|d| d.insert_temp(id, (value, now)));
}

/// What was picked in `find`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// One of the names, by its place in the list.
    Row(usize),
    /// The words themselves, for a name that is not in the list.
    Typed(String),
}

/// A long list to pick from, inside a menu that stays open: a search field that has the keys at once, then a line for
/// each name with those words. `row` draws the line of name `i` (`item`, `badge`...). `typed` says what is done with
/// words that are not in the list ("Add"), or "" when only the list counts. Enter takes the
/// line with exactly that name; else it adds the words where that can be done, and takes the first line where not. The
/// caller closes the menu.
pub fn find(
    ui: &mut Ui,
    hint: &str,
    typed: &str,
    names: &[impl AsRef<str>],
    mut row: impl FnMut(&mut Ui, usize) -> Response,
) -> Option<Found> {
    let draw = |ui: &mut Ui, at: Shown| if let Shown::Row(i) = at { Some(row(ui, i)) } else { None };
    finding(ui, (hint, typed), names, (FIND_W, false), draw)
}

/// What `find_told` asks for.
pub enum Shown {
    /// The line of the name at this place.
    Row(usize),
    /// What stands there while nothing is typed: the names in groups.
    Rest,
}

/// `find` over `told` rows, with groups in place of the whole list until something is typed. The place of the one picked.
pub fn find_told(
    ui: &mut Ui,
    hint: &str,
    names: &[impl AsRef<str>],
    draw: impl FnMut(&mut Ui, Shown) -> Option<Response>,
) -> Option<usize> {
    // The rows keep their width beside the list's scroll bar.
    let bar = TOLD_W - crate::theme::beside_scrollbar(ui, TOLD_W, 0.0);
    match finding(ui, (hint, ""), names, (TOLD_W + bar, true), draw)? {
        Found::Row(i) => Some(i),
        Found::Typed(_) => None,
    }
}

/// `find` and `find_told`, `width` wide; with `grouped` the caller draws what stands there while nothing is typed.
fn finding(
    ui: &mut Ui,
    (hint, typed): (&str, &str),
    names: &[impl AsRef<str>],
    (width, grouped): (f32, bool),
    mut draw: impl FnMut(&mut Ui, Shown) -> Option<Response>,
) -> Option<Found> {
    // Cap the width first: the menu sizes itself to its contents, and the field and rows would otherwise take
    // whatever width the menu had last frame, so the menu grew every frame (QA, 2026-12-29).
    ui.set_max_width(width);
    let id = ui.scope_id().with("find");
    let (mut words, fresh) = kept(ui, id, String::new);
    let search = crate::theme::kit::TextEdit::search(&mut words, hint.to_string()).id(id.with("words")).desired_width(width);
    let field = ui.add(search);
    if fresh {
        field.request_focus();
    }
    let hits = matching(names, &words);
    let new = words.trim();
    let new = (!typed.is_empty() && !new.is_empty() && !names.iter().any(|n| own_name(n.as_ref()) == new.to_lowercase())).then_some(new);
    let mut found = None;
    if grouped && words.trim().is_empty() {
        draw(ui, Shown::Rest);
        keep(ui, id, words);
        return None;
    }
    // The bar floats over the right edge (menus have no content margin): rows stop short of it.
    let rows = crate::theme::beside_scrollbar(ui, width, 0.0);
    egui::ScrollArea::vertical().id_salt("found").auto_shrink([false, true]).max_height(FIND_H).show(ui, |ui| {
        ui.set_max_width(rows);
        for i in hits.iter().copied().take(FIND_MOST) {
            if draw(ui, Shown::Row(i)).is_some_and(|r| r.clicked()) {
                found = Some(Found::Row(i));
            }
        }
        if hits.len() > FIND_MOST {
            ui.label(egui::RichText::new(format!("{} more: type a part of the name", hits.len() - FIND_MOST)).color(TEXT_MUTED));
        }
        if hits.is_empty() && new.is_none() {
            ui.label(egui::RichText::new("Nothing found").color(TEXT_MUTED));
        }
    });
    if let Some(new) = new
        && item(ui, "plus", &format!("{typed} “{new}”")).clicked()
    {
        found = Some(Found::Typed(new.to_string()));
    }
    if crate::theme::submitted(ui, &field) {
        found = entered(names, &words, !typed.is_empty());
    }
    keep(ui, id, words);
    found
}

/// What Enter picks for `words`; `adds` when a new name can be added. Pure.
fn entered(names: &[impl AsRef<str>], words: &str, adds: bool) -> Option<Found> {
    let words = words.trim();
    if words.is_empty() {
        return None;
    }
    let exact = names.iter().position(|n| own_name(n.as_ref()) == words.to_lowercase());
    match exact {
        Some(i) => Some(Found::Row(i)),
        None if adds => Some(Found::Typed(words.to_string())),
        None => matching(names, words).first().map(|i| Found::Row(*i)),
    }
}

/// Between a name and the other words it is found by, in a name of `find`.
pub const ALSO: char = '\n';

fn own_name(name: &str) -> String {
    name.split(ALSO).next().unwrap_or(name).trim().to_lowercase()
}

/// The places in `names` of those with every one of the words, in their order; those that have them only in their other
/// words (`ALSO`) come last. Pure.
fn matching(names: &[impl AsRef<str>], words: &str) -> Vec<usize> {
    let words = words.to_lowercase();
    let has_all = |name: &str| {
        let name = name.to_lowercase();
        words.split_whitespace().all(|w| name.contains(w))
    };
    let mut hits: Vec<usize> = (0..names.len()).filter(|i| has_all(names[*i].as_ref())).collect();
    hits.sort_by_key(|i| !has_all(&own_name(names[*i].as_ref())));
    hits
}

/// How everything in a menu is spaced, plain controls (a slider, a field) included.
pub(super) fn style(style: &mut egui::Style) {
    menu_style(style);
    style.spacing.button_padding = vec2(SPACE_M, 0.0);
    style.spacing.interact_size.y = size::MENU_ROW;
    style.spacing.item_spacing.y = SPACE_XS;
    // Over the rows: a bar with a column of its own slides in, and the menu widens while it opens.
    style.spacing.scroll.floating = true;
    style.spacing.scroll.floating_allocated_width = 0.0;
    // Exception to docs/design.md rule 7 (a list keeps a margin for its bar): menus are short and their rows keep equal
    // margins, so the thin bar floats over the edge inset (its text sits clear). Lists that need a clear edge (the canvas
    // list, Find) keep their own room. Ask the owner to record this exception in the guide.
    style.spacing.scroll.bar_width = size::GAP_S;
    style.spacing.scroll.floating_width = size::GAP_S;
    style.spacing.scroll.bar_inner_margin = 0.0;
    style.spacing.scroll.bar_outer_margin = 0.0;
    style.spacing.scroll.content_margin = egui::Margin::ZERO;
}

/// The rows, scrolling when they are taller than `height`. Remembers their full height for `place`.
fn body<R>(ui: &mut Ui, id: Id, height: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let around = egui::Frame::popup(ui.style()).total_margin().sum().y;
    // egui gives a new popup 400 points at most, whatever room there is.
    ui.set_max_height((height - around).max(LEAST_H));
    let out = egui::ScrollArea::vertical().id_salt("menu").max_height((height - around).max(LEAST_H)).show(ui, |ui| {
        ui.set_min_width(MIN_W);
        add(ui)
    });
    ui.data_mut(|d| d.insert_temp(id.with("full_height"), out.content_size.y + around));
    out.inner
}

fn full_height(ctx: &egui::Context, id: Id) -> f32 {
    ctx.data(|d| d.get_temp(id.with("full_height"))).unwrap_or(0.0)
}

/// Where menus may be: the window, without the top bar in Kiln's main window.
pub fn work_area(ctx: &egui::Context) -> Rect {
    let mut area = ctx.content_rect().shrink(EDGE);
    if ctx.viewport_id() == egui::ViewportId::ROOT {
        area.min.y = ctx.content_rect().top() + size::TOP_BAR;
    }
    area
}

/// Whether a menu `wanted` high opens below `anchor` or above it, and the height it may take there. Pure.
fn place(area: Rect, anchor: Rect, wanted: f32) -> (bool, f32) {
    let (below, above) = (area.bottom() - anchor.bottom(), anchor.top() - area.top());
    if wanted <= below || below >= above { (true, below) } else { (false, above) }
}

/// The height a menu beside `anchor` may take: down from its top or up from its bottom, whichever is more. Pure.
fn beside_height(area: Rect, anchor: Rect) -> f32 {
    (area.bottom() - anchor.top()).max(anchor.bottom() - area.top()).min(area.height())
}

#[cfg(test)]
#[path = "../../tests/unit/ui/menu/tests.rs"]
mod tests;
