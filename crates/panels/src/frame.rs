//! The one frame of a panel, wherever it is: a header with tabs, a menu and an arrow that folds it (a pin on a card), and
//! under it what the module draws.
use crate::arrange::content_rect;
use crate::layout::Side;
use crate::panel::{Content, Panel};
use egui::{Align2, CursorIcon, Id, Layout, Rect, Response, Role, Sense, Ui, UiBuilder, pos2, vec2};
use kiln_controls::menu::{self, Item};
use kiln_controls::tabs::{self, Count, Joins};
use kiln_controls::{Button, button, by_hand, text, tip};
use kiln_look::colours::{DOCK, PANEL_HEADER};
use kiln_look::sizes::{HEADER, ICON, ICON_BUTTON, gap};
use kiln_look::{Icon, see_through};

/// Where a frame is, which decides its buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Docked,
    Floating,
    /// In a window of its own.
    Window,
    /// Opened from a button or an icon, until a press somewhere else.
    Card,
    /// A panel that shows although the others are out of sight.
    Kept,
}

/// A frame to draw.
pub(crate) struct Frame<'a> {
    pub id: Id,
    pub rect: Rect,
    pub kind: Kind,
    pub tabs: &'a [Panel],
    pub front: usize,
    pub shut: bool,
}

/// What the user takes hold of to move panels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Grab {
    Tab(usize),
    /// The empty part of the header: everything in the floating window.
    Header,
}

/// Where the menu of a panel sends it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Go {
    Edge(Side),
    Float,
    Window,
    Hide,
}

/// What the user did in a frame.
#[derive(Default)]
pub(crate) struct Did {
    pub picked: Option<usize>,
    /// The arrow was clicked.
    pub fold: bool,
    pub pinned: bool,
    pub grabbed: Option<Grab>,
    pub go: Option<Go>,
}

/// The width of a tab that shows only its icon.
const ICON_TAB: f32 = gap::S + ICON + gap::S;

/// Where the tabs go in the room from `left` to `right`; `names` are the widths of what is on them. When not all fit,
/// their gaps get smaller, then all but the front one show only their icon, then that one too, then the last ones are
/// left out: the menu has them.
fn tab_widths(room: f32, names: &[f32], front: usize) -> (Vec<f32>, f32) {
    let whole = |widths: &[f32], between: f32| widths.iter().sum::<f32>() + between * widths.len().saturating_sub(1) as f32;
    let roomy: Vec<f32> = names.iter().map(|name| name + 2.0 * gap::L).collect();
    if whole(&roomy, gap::M) <= room {
        return (roomy, gap::M);
    }
    let close: Vec<f32> = names.iter().map(|name| name + 2.0 * gap::M).collect();
    let icons: Vec<f32> = close.iter().enumerate().map(|(i, close)| if i == front { *close } else { ICON_TAB }).collect();
    if let Some(fits) = [close, icons].into_iter().find(|widths| whole(widths, gap::XS) <= room) {
        return (fits, gap::XS);
    }
    let fit = (((room + gap::XS) / (ICON_TAB + gap::XS)) as usize).max(1);
    // The one in front always shows.
    let last = if front < fit { fit } else { fit - 1 };
    let widths = (0..names.len()).map(|i| if i < last || i == front { ICON_TAB.min(room) } else { 0.0 }).collect();
    (widths, gap::XS)
}

impl Frame<'_> {
    /// Draws it, with what `content` has for the panel in front.
    pub fn show(self, ui: &mut Ui, content: &mut dyn Content) -> Did {
        let mut did = Did::default();
        let clip = self.rect.intersect(ui.clip_rect());
        let mut ui = ui.new_child(UiBuilder::new().id_salt(self.id).max_rect(self.rect).layout(Layout::top_down(egui::Align::Min)));
        ui.set_clip_rect(clip);
        ui.painter().rect_filled(self.rect, 0.0, see_through::fill(ui.ctx(), DOCK));
        let header = Rect::from_min_size(self.rect.min, vec2(self.rect.width(), HEADER));
        ui.painter().rect_filled(header, 0.0, see_through::fill(ui.ctx(), PANEL_HEADER));
        let buttons = match self.kind {
            Kind::Docked | Kind::Floating => 2.0,
            Kind::Window | Kind::Card => 1.0,
            Kind::Kept => 0.0,
        };
        let mut right = Rect::from_min_max(pos2(header.right() - gap::S - buttons * ICON_BUTTON, header.top()), header.max);
        right.max.x -= gap::S;
        // Before the tabs, so that they get their own presses.
        if matches!(self.kind, Kind::Floating | Kind::Card) {
            let empty = header.with_max_x(right.left());
            let resp = by_hand::at(&ui, empty, self.id.with("header"), Sense::click_and_drag(), "Move");
            if grabs(resp) {
                did.grabbed = Some(Grab::Header);
            }
        }
        let left_out = self.tabs(&mut ui, header.with_max_x(right.left() - gap::S).with_min_x(header.left() + gap::M), content, &mut did);
        let mut end = ui.new_child(UiBuilder::new().max_rect(right).layout(Layout::left_to_right(egui::Align::Center)));
        end.spacing_mut().item_spacing.x = 0.0;
        self.buttons(&mut end, left_out, content, &mut did);
        if !self.shut {
            let rect = content_rect(self.rect);
            let panel = self.tabs[self.front].id;
            let mut inner = ui.new_child(UiBuilder::new().id_salt(panel).max_rect(rect).layout(Layout::top_down(egui::Align::Min)));
            inner.set_clip_rect(rect.intersect(clip));
            content.panel(&mut inner, panel);
        }
        did
    }

    /// Draws the tabs. The answer says whether some had no room.
    fn tabs(&self, ui: &mut Ui, room: Rect, content: &dyn Content, did: &mut Did) -> bool {
        let names: Vec<f32> = self.tabs.iter().map(|tab| text::width(ui.painter(), tab.name, tabs::font(true))).collect();
        let counts: Vec<Count> = self.tabs.iter().map(|tab| Count::new(ui.painter(), content.count(tab.id))).collect();
        let wanted: Vec<f32> = names.iter().zip(&counts).map(|(name, count)| name + count.width()).collect();
        let (widths, between) = tab_widths(room.width(), &wanted, self.front);
        let left_out = widths.contains(&0.0);
        let mut left = room.left();
        for (i, ((tab, width), count)) in self.tabs.iter().zip(widths).zip(counts).enumerate().filter(|(_, ((_, width), _))| *width > 0.0) {
            let rect = Rect::from_min_size(pos2(left, room.top()), vec2(width, room.height()));
            left += width + between;
            let open = i == self.front;
            let resp = by_hand::at_chosen(ui, rect, self.id.with(("tab", tab.id)), Role::Tab, tab.name, open);
            let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
            tabs::plate(&p, rect, open, &resp, Joins::Panel);
            let named = width >= wanted[i] + 2.0 * gap::M - 0.5;
            if named {
                let at = pos2(rect.left() + (width - wanted[i]) / 2.0, rect.center().y);
                p.text(at, Align2::LEFT_CENTER, tab.name, tabs::font(open), tabs::ink(open, resp.hovered()));
                count.draw(&p, at + vec2(names[i], 0.0), false);
            } else {
                tab.icon.draw(&p, rect.center(), tab.colour);
            }
            if resp.clicked() {
                did.picked = Some(i);
            }
            let resp = if named && tab.tip.is_empty() { resp } else { tip::titled(resp, tab.name, tab.tip) };
            if grabs(resp) {
                did.grabbed = Some(Grab::Tab(i));
            }
        }
        left_out
    }

    /// The buttons at the end of the header.
    fn buttons(&self, ui: &mut Ui, left_out: bool, content: &mut dyn Content, did: &mut Did) {
        let front = &self.tabs[self.front];
        if matches!(self.kind, Kind::Docked | Kind::Floating | Kind::Window) {
            let resp = Button::icon(Icon::Menu, format!("Menu of {}", front.name)).show(ui);
            menu::under(&resp).show(|ui| {
                let before = ui.min_rect().height();
                content.menu(ui, front.id);
                if ui.min_rect().height() > before {
                    ui.separator();
                }
                if left_out {
                    for (i, tab) in self.tabs.iter().enumerate() {
                        if Item::round(i == self.front, tab.name).show(ui).clicked() {
                            did.picked = Some(i);
                        }
                    }
                    ui.separator();
                }
                did.go = places(ui, front.name, self.kind).or(did.go);
            });
        }
        if matches!(self.kind, Kind::Docked | Kind::Floating) {
            let name = format!("{} {}", if self.shut { "Unfold" } else { "Fold" }, front.name);
            did.fold = Button::icon(button::fold_icon(!self.shut), name).show(ui).clicked();
        }
        if self.kind == Kind::Card {
            let pin = Button::icon(Icon::Pin, format!("Keep {} open", front.name)).tip("It becomes a panel that you can move");
            did.pinned = pin.show(ui).clicked();
        }
    }
}

/// Whether the user began to drag what `resp` is about. egui also calls a long press without a move a drag, and that must
/// not take hold of anything.
fn grabs(resp: Response) -> bool {
    let moved = resp.dragged() && resp.drag_delta() != egui::Vec2::ZERO;
    resp.on_hover_cursor(CursorIcon::Grab);
    moved
}

/// The rows at the end of every panel's menu: where it goes.
fn places(ui: &mut Ui, name: &str, kind: Kind) -> Option<Go> {
    let drag = "Dragging its tab moves it too";
    let rows = [
        (Icon::Left, format!("Dock {name} at the left"), drag, Go::Edge(Side::Left)),
        (Icon::Right, format!("Dock {name} at the right"), drag, Go::Edge(Side::Right)),
        (Icon::Down, format!("Dock {name} at the bottom"), drag, Go::Edge(Side::Bottom)),
        (Icon::Docks, format!("Float {name}"), "Over the work, where you can drag it", Go::Float),
        (Icon::PopOut, format!("Open {name} in its own window"), "For another screen. Closing the window puts the panel back", Go::Window),
        (Icon::EyeOff, format!("Hide {name}"), "Show it again from the menu of panels", Go::Hide),
    ];
    let mut picked = None;
    for (icon, words, tip, go) in rows {
        if (go == Go::Window && kind == Kind::Window) || (go == Go::Float && kind == Kind::Floating) {
            continue;
        }
        if Item::new(words).icon(icon).tip(tip).show(ui).clicked() {
            picked = Some(go);
        }
    }
    picked
}
