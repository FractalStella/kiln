//! The one menu: drop-downs, submenus and right-click menus, and every row in them. Each row has the same columns: an
//! icon or a mark, the name, key caps or › at the right. A menu opens under its button, never covers Kiln's top bar, and
//! scrolls when it is taller than its room.
//!
//! - Open one: [`crate::Button::menu`], [`under`] anything else, or [`right_click`] (Shift+F10 and the menu key too).
//! - Fill it with [`Item`]s: something to do, [`Item::tick`] (on or off), [`Item::round`] (one of several), [`Item::sub`]
//!   (a submenu); or [`find`], a long list with a search field.
mod find;
mod item;
mod place;

pub use find::{Found, find, keep, kept};
pub use item::Item;
pub use place::area;

use egui::containers::menu::{MenuConfig, MenuState, SubMenu, find_menu_root, is_in_menu};
use egui::{
    Area, Context, Id, InnerResponse, InputState, Key, Layout, Modifiers, Order, Popup, PopupCloseBehavior, Pos2, Rect, RectAlign,
    Response, RichText, SetOpenCommand, Ui,
};
use kiln_look::colours::TEXT;

/// The widest a property row or a heading grows inside a menu.
pub(crate) const MENU_WIDEST: f32 = 320.0;

/// A menu opened by a click on a control.
#[must_use = "call `show`"]
pub struct Menu<'a> {
    button: &'a Response,
    id: Id,
    stays: bool,
    beside: bool,
    switch_to: bool,
    /// Where the open menu of a bar of menus is remembered.
    bar: Option<Id>,
}

/// The menu of `button`, under it.
pub fn under(button: &Response) -> Menu<'_> {
    Menu { button, id: Popup::default_response_id(button), stays: false, beside: false, switch_to: false, bar: None }
}

impl Menu<'_> {
    /// A click inside keeps it open, so several settings can be changed in a row; what acts calls `ui.close()`.
    pub fn stays_open(mut self) -> Self {
        self.stays = true;
        self
    }

    /// Opens at the right of the button instead of under it.
    pub fn beside(mut self) -> Self {
        self.beside = true;
        self
    }

    /// Its own id, for a menu that something else opens too.
    pub fn id(mut self, id: Id) -> Self {
        self.id = id;
        self
    }

    /// In an `egui::MenuBar`, moving to the next button while a menu is open opens that one.
    fn in_bar(mut self, ui: &Ui) -> Self {
        let root = find_menu_root(ui);
        if !root.info.tags.contains(MenuConfig::MENU_CONFIG_TAG) {
            return self;
        }
        let key = root.unique_id.with("kiln_open_menu");
        if self.button.hovered() && !self.button.clicked() {
            let open: Option<Id> = ui.data(|d| d.get_temp(key));
            self.switch_to = open.is_some_and(|open| open != self.id && Popup::is_id_open(ui.ctx(), open));
        }
        self.bar = Some(key);
        self
    }

    /// Draws it while it is open.
    pub fn show<R>(self, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
        let ctx = &self.button.ctx;
        let (area, anchor) = (place::area(ctx), self.button.rect);
        let (aligns, height): (&[RectAlign], f32) = if self.beside {
            (&[RectAlign::RIGHT_START, RectAlign::RIGHT_END, RectAlign::LEFT_START, RectAlign::LEFT_END], place::beside(area, anchor))
        } else {
            let (below, height) = place::under(area, anchor, place::full_height(ctx, self.id));
            let aligns: &[RectAlign] =
                if below { &[RectAlign::BOTTOM_START, RectAlign::BOTTOM_END] } else { &[RectAlign::TOP_START, RectAlign::TOP_END] };
            (aligns, height)
        };
        let close = if self.stays { PopupCloseBehavior::CloseOnClickOutside } else { PopupCloseBehavior::CloseOnClick };
        let mut popup = Popup::menu(self.button).id(self.id).close_behavior(close).style(place::style);
        popup = popup.align(aligns[0]).align_alternatives(&aligns[1..]);
        if self.switch_to {
            popup = popup.open_memory(Some(SetOpenCommand::Bool(true)));
        }
        let id = self.id;
        let out = popup.show(|ui| place::body(ui, id, height, add));
        // egui leaves a menu open when a click outside closes one of its submenus: it only sees a click while no
        // submenu is open.
        if pressed_on_background(ctx) && Popup::is_id_open(ctx, id) {
            Popup::close_id(ctx, id);
        }
        if let Some(bar) = self.bar.filter(|_| out.is_some()) {
            ctx.data_mut(|d| d.insert_temp(bar, id));
        }
        out.map(|out| out.inner)
    }
}

/// Whether the pointer was pressed on the plain background in this frame, outside every window and menu.
fn pressed_on_background(ctx: &Context) -> bool {
    let at = ctx.input(|i| i.pointer.interact_pos().filter(|_| i.pointer.primary_pressed()));
    at.and_then(|at| ctx.layer_id_at(at)).is_some_and(|layer| layer.order == Order::Background)
}

/// A small card of settings under `button` that clicks inside keep open.
pub fn card<R>(ui: &Ui, button: &Response, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    opened_by(ui, button, true, add)
}

/// The menu a click on `button` opens; `stays` when clicks inside keep it open. In a menu it opens beside it, as a
/// submenu: egui has one menu open at a time, so another one would close the first.
pub(crate) fn opened_by<R>(ui: &Ui, button: &Response, stays: bool, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    if is_in_menu(ui) {
        // In a card that stays, picking closes only the list it was picked from; egui would close the card too.
        let in_card = matches!(MenuConfig::find(ui).close_behavior, PopupCloseBehavior::CloseOnClickOutside);
        let outside = stays || in_card;
        let close = if outside { PopupCloseBehavior::CloseOnClickOutside } else { PopupCloseBehavior::CloseOnClick };
        let menu = SubMenu::new().config(MenuConfig::new().close_behavior(close).style(place::style));
        // Only in the next frame: in this one, the card would take the click for one outside, as no list is open over it.
        let picked = button.id.with("kiln_picked");
        if ui.data_mut(|d| d.remove_temp::<bool>(picked)).is_some() {
            MenuState::from_ui(ui, |card, _| card.open_item = None);
        }
        let shown = submenu(ui, button, menu, add)?;
        if in_card && !stays && was_picked_in(&shown.response) {
            ui.data_mut(|d| d.insert_temp(picked, true));
            ui.ctx().request_repaint();
        }
        Some(shown.inner)
    } else {
        let menu = under(button).in_bar(ui);
        if stays { menu.stays_open() } else { menu }.show(add)
    }
}

/// Whether this menu was clicked in this frame, and not a menu that it opened.
fn was_picked_in(menu: &Response) -> bool {
    let clicked = menu.ctx.input(|i| i.pointer.any_click().then(|| i.pointer.interact_pos()).flatten());
    clicked.is_some_and(|at| menu.interact_rect.contains(at)) && MenuState::is_deepest_open_sub_menu(&menu.ctx, menu.id)
}

/// Draws a submenu beside the row that opens it.
fn submenu<R>(ui: &Ui, row: &Response, menu: SubMenu, add: impl FnOnce(&mut Ui) -> R) -> Option<InnerResponse<R>> {
    let height = place::beside(place::area(&row.ctx), row.rect);
    let id = SubMenu::id_from_widget_id(row.id);
    menu.show(ui, row, |ui| place::body(ui, id, height, add))
}

/// The id of the menu of a right click on `resp`. Its own: a drop-down opens its list under egui's id for the same
/// control, and with one id a right click opened both.
fn right_click_id(resp: &Response) -> Id {
    Popup::default_response_id(resp).with("right_click")
}

/// Whether `resp` has a menu open: the one a click opens, or the one a right click opens.
pub fn is_open_on(resp: &Response) -> bool {
    [Popup::default_response_id(resp), right_click_id(resp)].into_iter().any(|id| Popup::is_id_open(&resp.ctx, id))
}

/// The menu of a right click on `resp`, at the pointer.
pub fn right_click<R>(resp: &Response, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    context(resp, Popup::context_menu(resp), add)
}

/// [`right_click`] for a tab: the menu opens under it, so it never covers the tab it is about.
pub fn right_click_under<R>(resp: &Response, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    context(resp, Popup::context_menu(resp).anchor(resp), add)
}

/// Draws the menu of a right click where `popup` says.
fn context<R>(resp: &Response, popup: Popup<'_>, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    let id = right_click_id(resp);
    // With no room below the pointer egui moves the menu up; no taller than its area, it stays under the top bar.
    let height = place::area(&resp.ctx).height();
    // Shift+F10 and the menu key open it as well, under the control that has the keyboard.
    let (by_key, ctx) = (id.with("by_key"), &resp.ctx);
    let asks = |i: &mut InputState| i.consume_key(Modifiers::SHIFT, Key::F10) || i.consume_key(Modifiers::NONE, Key::Menu);
    if resp.has_focus() && ctx.input_mut(asks) {
        ctx.data_mut(|data| data.insert_temp(by_key, true));
        Popup::open_id(ctx, id);
    } else if resp.secondary_clicked() {
        ctx.data_mut(|data| data.insert_temp(by_key, false));
    }
    let popup = if ctx.data(|data| data.get_temp(by_key)).unwrap_or(false) { popup.anchor(resp) } else { popup };
    let popup = popup.id(id).style(place::style).align(RectAlign::BOTTOM_START).align_alternatives(&[RectAlign::BOTTOM_END]);
    popup.show(|ui| place::body(ui, id, height, add)).map(|out| out.inner)
}

/// A menu that a key opens at a point of the window (Add, Merge), with no button to hang from. It is drawn while it is
/// called; the answer says when to stop: Esc, or a press outside it.
pub fn at_point<R>(ctx: &Context, id: Id, at: Pos2, title: &str, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    let area = place::area(ctx);
    Area::new(id).fixed_pos(at).constrain_to(area).order(Order::Foreground).layout(Layout::top_down_justified(egui::Align::Min)).show(
        ctx,
        |ui| {
            place::style(ui.style_mut());
            let rows = |ui: &mut Ui| {
                ui.label(RichText::new(title).strong().color(TEXT));
                add(ui)
            };
            egui::Frame::popup(ui.style()).show(ui, |ui| place::body(ui, id, area.height(), rows)).inner
        },
    )
}

/// Whether what [`at_point`] drew in `shown` should close: Esc, also while its search field has the keyboard, or a press
/// outside it.
pub fn leaves(ctx: &Context, shown: Rect) -> bool {
    let outside = ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|at| !shown.contains(at)));
    let escaped = !Popup::is_any_open(ctx) && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    outside || escaped
}
