//! One row of a menu.
use super::submenu;
use crate::tick::Mark as Tick;
use crate::tip::{Words, word_methods};
use crate::{by_hand, text, tick};
use egui::containers::menu::{MenuState, SubMenu};
use egui::{Color32, FontId, InnerResponse, Painter, Rect, Response, Sense, Ui, UiStack, Vec2, pos2, vec2};
use kiln_look::colours::*;
use kiln_look::sizes::{
    MENU_ROW, gap,
    text::{BODY, SMALL},
};
use kiln_look::{Icon, State, keys, states};
use std::borrow::Cow;

/// A row's icon or mark: smaller than elsewhere, so a long menu stays light.
const MARK: f32 = 14.0;
/// The middle of the column of icons, and where names start.
const MARK_X: f32 = 13.0;
const NAME_X: f32 = 26.0;
/// The › of a submenu, and the room it takes.
const ARROW: f32 = 10.0;
const ARROW_W: f32 = 14.0;
/// A longer name is cut with … and shown whole in its tooltip.
const NAME_WIDEST: f32 = 320.0;

type Drawing<'a> = Box<dyn 'a + FnOnce(&Painter, Rect)>;

/// What stands in a row's column of icons.
enum Mark<'a> {
    None,
    /// An action, in the colour of its words.
    Icon(Icon),
    /// A thing, in the colour of its kind.
    Thing(Icon, Color32),
    Drawn(Drawing<'a>),
    Tick(bool),
    Round(bool),
}

/// ```ignore
/// if Item::new("Duplicate").icon(Icon::Duplicate).keys("Ctrl+D").on_if(any).show(ui).clicked() { duplicate() }
/// Item::tick(&mut grid, "Show grid").show(ui);
/// ```
#[must_use = "call `show`"]
pub struct Item<'a> {
    name: Cow<'a, str>,
    mark: Mark<'a>,
    words: Words<'a>,
    note: Cow<'a, str>,
    removes: bool,
    switches: Option<&'a mut bool>,
}
word_methods!(Item<'a>);

impl<'a> Item<'a> {
    /// Something to do.
    pub fn new(name: impl Into<Cow<'a, str>>) -> Self {
        Item { name: name.into(), mark: Mark::None, words: Words::default(), note: "".into(), removes: false, switches: None }
    }
    /// A setting that is on or off. A click turns it over; `changed` says so.
    pub fn tick(on: &'a mut bool, name: impl Into<Cow<'a, str>>) -> Self {
        Item { mark: Mark::Tick(*on), switches: Some(on), ..Self::new(name) }
    }
    /// One of several, `picked` or not.
    pub fn round(picked: bool, name: impl Into<Cow<'a, str>>) -> Self {
        Item { mark: Mark::Round(picked), ..Self::new(name) }
    }
    /// The icon of the action, the same one everywhere.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.mark = Mark::Icon(icon);
        self
    }
    /// The icon of a thing (a card, a node, a kind of file) in the colour of its kind.
    pub fn thing(mut self, icon: Icon, colour: Color32) -> Self {
        self.mark = Mark::Thing(icon, colour);
        self
    }
    /// What the screen draws itself in the square of the icon.
    pub fn drawn(mut self, draw: impl 'a + FnOnce(&Painter, Rect)) -> Self {
        self.mark = Mark::Drawn(Box::new(draw));
        self
    }
    /// Its shortcut, as key caps at the right.
    pub fn keys(mut self, keys: impl Into<Cow<'a, str>>) -> Self {
        self.words.keys = keys.into();
        self
    }
    /// A quiet word at the right, such as how many there are. Not beside keys.
    pub fn note(mut self, note: impl Into<Cow<'a, str>>) -> Self {
        self.note = note.into();
        self
    }
    /// It removes something: red.
    pub fn removes(mut self) -> Self {
        self.removes = true;
        self
    }

    /// Draws it.
    pub fn show(self, ui: &mut Ui) -> Response {
        self.row(ui, false)
    }

    /// Draws it with the submenu it opens beside it.
    pub fn sub<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<Option<R>> {
        let resp = self.row(ui, true);
        InnerResponse::new(submenu(ui, &resp, SubMenu::new(), add).map(|shown| shown.inner), resp)
    }

    /// Draws one that writes `this` in `current` when it is clicked, one of several.
    pub fn choose<V: PartialEq>(self, ui: &mut Ui, current: &mut V, this: V) -> Response {
        let mark = Mark::Round(*current == this);
        let mut resp = Item { mark, ..self }.show(ui);
        if resp.clicked() && *current != this {
            *current = this;
            resp.mark_changed();
        }
        resp
    }

    /// The row, with a › when it opens a submenu.
    fn row(mut self, ui: &mut Ui, opens: bool) -> Response {
        let words = std::mem::take(&mut self.words);
        let keys = words.keys.clone();
        words.around(ui, "", |ui| self.drawn_row(ui, &keys, opens))
    }

    /// Draws the columns of the row.
    fn drawn_row(self, ui: &mut Ui, keys: &str, opens: bool) -> Response {
        let name = text::one_line(ui.painter(), &self.name, FontId::proportional(BODY), Color32::PLACEHOLDER, NAME_WIDEST);
        let note = text::one_line(ui.painter(), &self.note, FontId::proportional(SMALL), Color32::PLACEHOLDER, NAME_WIDEST);
        let right = match (opens, keys.is_empty()) {
            (true, _) => ARROW_W,
            (_, true) if self.note.is_empty() => 0.0,
            (_, true) => gap::L + note.size().x,
            _ => gap::L + keys::width(ui.painter(), keys),
        };
        let size = vec2(NAME_X + name.size().x + right + gap::M, MENU_ROW);
        let mut resp = match self.mark {
            Mark::Tick(on) | Mark::Round(on) => by_hand::area_chosen(ui, size, Sense::click(), &self.name, on),
            _ => by_hand::area(ui, size, Sense::click(), &self.name),
        };
        if let Some(on) = self.switches
            && resp.clicked()
        {
            *on = !*on;
            resp.mark_changed();
        }
        // The whole row of the menu, not only the width of its text.
        let rect = resp.rect;
        if !ui.is_rect_visible(rect) {
            return resp;
        }
        let on = resp.enabled();
        let hot = on && (resp.hovered() || (opens && is_submenu_open(ui, &resp)));
        let p = ui.painter();
        states::row(p, rect, if on && resp.is_pointer_button_down_on() { State::Pressed } else { State::row(false, hot) });
        let quiet = match (on, hot) {
            (false, _) => TEXT_MUTED,
            (_, true) => TEXT,
            _ => TEXT_SECONDARY,
        };
        let at = pos2(rect.left() + MARK_X, rect.center().y);
        let square = Rect::from_center_size(at, Vec2::splat(MARK));
        let state = if on { State::Rest } else { State::Off };
        match self.mark {
            Mark::None => {}
            Mark::Icon(icon) => {
                let ink = if self.removes && on { DANGER } else { quiet };
                icon.draw_sized(p, at, if on { icon.ink(ink) } else { ink }, MARK);
            }
            Mark::Thing(icon, colour) => icon.draw_sized(p, at, if on { colour } else { TEXT_MUTED }, MARK),
            Mark::Drawn(draw) => draw(p, square),
            Mark::Tick(on) => tick::draw(p, square, false, if on { Tick::On } else { Tick::Off }, state),
            Mark::Round(on) => tick::draw(p, square, true, if on { Tick::On } else { Tick::Off }, state),
        }
        // Red text on the hover fill is only just readable: there the red icon alone keeps the warning.
        let ink = match (on, self.removes && !hot) {
            (false, _) => TEXT_MUTED,
            (_, true) => DANGER,
            _ => TEXT,
        };
        let cut = name.elided;
        p.galley(pos2(rect.left() + NAME_X, rect.center().y - name.size().y / 2.0), name, ink);
        if opens {
            Icon::Right.draw_sized(p, pos2(rect.right() - gap::M, rect.center().y), quiet, ARROW);
        } else if !keys.is_empty() {
            keys::draw(p, pos2(rect.right() - gap::M, rect.center().y), keys, if hot { TEXT_SECONDARY } else { TEXT_MUTED });
        } else {
            p.galley(pos2(rect.right() - gap::M - note.size().x, rect.center().y - note.size().y / 2.0), note, TEXT_MUTED);
        }
        states::focus_ring(ui, &resp);
        if cut { resp.on_hover_text(&*self.name) } else { resp }
    }
}

/// Whether the submenu of this row is the open one.
fn is_submenu_open(ui: &Ui, row: &Response) -> bool {
    MenuState::from_ui(ui, |state, _: &UiStack| state.open_item == Some(SubMenu::id_from_widget_id(row.id)))
}
