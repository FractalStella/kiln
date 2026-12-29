//! The one button. What it is for decides its look; a screen never picks a button's colour or height.
use crate::menu;
use crate::tip::{Words, word_methods};
use crate::{by_hand, steady, text};
use egui::{Color32, CursorIcon, InnerResponse, Painter, Pos2, Rect, Response, Role, Sense, TextStyle, Ui, Vec2, WidgetInfo, pos2, vec2};
use kiln_look::colours::*;
use kiln_look::sizes::{BADGE, ICON, ICON_BUTTON, TOOL, TOOL_HEIGHT, gap};
use kiln_look::{Icon, State, keys, states};
use std::borrow::Cow;

/// Room between a button's edge and what is on it, and between its icon and its label.
const PAD: f32 = gap::M;
const ICON_GAP: f32 = gap::S;
/// The least room a label wraps in: with less it stays on one line.
const WRAP_LEAST: f32 = 80.0;
/// An icon button that stands in a row of a list.
const SMALL: Vec2 = vec2(20.0, 18.0);

/// What a button is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Job {
    /// It has a fill at rest.
    Plain,
    /// The one filled button of a screen or dialog.
    Main,
    /// Bare until hovered or chosen: bars, side actions, Cancel beside a main button.
    Quiet,
    /// A quiet one that is only an icon.
    Icon,
    /// A tool of a tool column or strip: the ember marks the one in use.
    Tool,
}

type Drawing<'a> = Box<dyn 'a + FnOnce(&Painter, Pos2, Color32)>;

/// What stands where the icon goes.
enum Mark<'a> {
    None,
    Icon(Icon),
    /// Drawn by the screen, in the room of an icon.
    Drawn(Drawing<'a>),
}

/// ```ignore
/// Button::main("Export").on_if(ready).show(ui);
/// Button::icon(Icon::Undo, "Undo").keys("Ctrl+Z").on_if(can_undo).show(ui);
/// ```
#[must_use = "call `show`"]
pub struct Button<'a> {
    job: Job,
    name: Cow<'a, str>,
    mark: Mark<'a>,
    words: Words<'a>,
    chosen: bool,
    switches: Option<&'a mut bool>,
    removes: bool,
    list: bool,
    least: f32,
    steady: bool,
    small: bool,
}
word_methods!(Button<'a>);

impl<'a> Button<'a> {
    fn of(job: Job, name: impl Into<Cow<'a, str>>, mark: Mark<'a>) -> Self {
        Button {
            job,
            name: name.into(),
            mark,
            words: Words::default(),
            chosen: false,
            switches: None,
            removes: false,
            list: false,
            least: 0.0,
            steady: false,
            small: false,
        }
    }
    /// The ordinary button of panels and dialogs.
    pub fn new(name: impl Into<Cow<'a, str>>) -> Self {
        Self::of(Job::Plain, name, Mark::None)
    }
    /// The main action: the one filled button of a screen or dialog.
    pub fn main(name: impl Into<Cow<'a, str>>) -> Self {
        Self::of(Job::Main, name, Mark::None)
    }
    /// What stands beside the main action, or in a bar: bare until the pointer is over it.
    pub fn quiet(name: impl Into<Cow<'a, str>>) -> Self {
        Self::of(Job::Quiet, name, Mark::None)
    }
    /// Only an icon. Its name shows in the tooltip.
    pub fn icon(icon: Icon, name: impl Into<Cow<'a, str>>) -> Self {
        Self::of(Job::Icon, name, Mark::Icon(icon))
    }
    /// A tool; `chosen` marks the one in use.
    pub fn tool(icon: Icon, name: impl Into<Cow<'a, str>>) -> Self {
        Self::of(Job::Tool, name, Mark::Icon(icon))
    }

    /// An icon before the name.
    pub fn with_icon(mut self, icon: Icon) -> Self {
        self.mark = Mark::Icon(icon);
        self
    }
    /// What the screen draws itself where the icon goes, for something that has no icon: `draw` gets the middle and
    /// the colour an icon would have.
    pub fn drawn(mut self, draw: impl 'a + FnOnce(&Painter, Pos2, Color32)) -> Self {
        self.mark = Mark::Drawn(Box::new(draw));
        self
    }
    /// Its shortcut ("Ctrl+D"), as key caps on the button or in the tooltip of an icon.
    pub fn keys(mut self, keys: impl Into<Cow<'a, str>>) -> Self {
        self.words.keys = keys.into();
        self
    }
    /// The one in use, of several.
    pub fn chosen(mut self, chosen: bool) -> Self {
        self.chosen = chosen;
        self
    }
    /// A click turns `on` over, and the button is lit while it is on. `changed` then says so.
    pub fn switches(mut self, on: &'a mut bool) -> Self {
        self.chosen = *on;
        self.switches = Some(on);
        self
    }
    /// It removes something: red. On the main button of a dialog, for good.
    pub fn removes(mut self) -> Self {
        self.removes = true;
        self
    }
    /// At least this wide, so buttons in a column are as wide as each other.
    pub fn width(mut self, least: f32) -> Self {
        self.least = least;
        self
    }
    /// As wide as the longest name it has shown, for one whose name changes: what stands beside it keeps its place.
    pub fn steady(mut self) -> Self {
        self.steady = true;
        self
    }
    /// An icon in a row of a list.
    pub fn small(mut self) -> Self {
        self.small = true;
        self
    }

    /// Draws it. `clicked` also says yes to Enter and Space.
    pub fn show(mut self, ui: &mut Ui) -> Response {
        let words = std::mem::take(&mut self.words);
        let keys = words.keys.clone();
        let name = self.name.clone();
        // A name that already stands on the button is not said again.
        let title = if matches!(self.job, Job::Icon | Job::Tool) { &*name } else { "" };
        words.around(ui, title, |ui| if title.is_empty() { self.labelled(ui, &keys) } else { self.bare(ui) })
    }

    /// Draws it with an arrow, and the menu that a click opens. The menu closes when something in it is clicked.
    pub fn menu<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<Option<R>> {
        self.opens(ui, false, add)
    }

    /// [`Button::menu`] that stays open, so several settings can be changed in a row. What acts calls `ui.close()`.
    pub fn menu_that_stays<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<Option<R>> {
        self.opens(ui, true, add)
    }

    /// The button with an arrow, and its menu.
    fn opens<R>(mut self, ui: &mut Ui, stays: bool, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<Option<R>> {
        self.list = !matches!(self.job, Job::Icon | Job::Tool);
        let resp = self.show(ui);
        let menu = menu::under(&resp).in_bar(ui);
        let inner = if stays { menu.stays_open() } else { menu }.show(add);
        InnerResponse::new(inner, resp)
    }

    /// The room for it, with its name, once a click has done what it does.
    fn area(&mut self, ui: &mut Ui, size: Vec2) -> Response {
        let Some(on) = &mut self.switches else {
            return if self.chosen || matches!(self.job, Job::Quiet | Job::Icon | Job::Tool) {
                by_hand::area_chosen(ui, size, Sense::click(), &self.name, self.chosen)
            } else {
                by_hand::area(ui, size, Sense::click(), &self.name)
            };
        };
        let mut resp = ui.allocate_exact_size(size, Sense::click()).1;
        if resp.clicked() {
            **on = !**on;
            resp.mark_changed();
        }
        self.chosen = **on;
        resp.widget_info(|| WidgetInfo::selected(Role::CheckBox, ui.is_enabled(), self.chosen, &*self.name));
        resp
    }

    /// One that is only an icon.
    fn bare(mut self, ui: &mut Ui) -> Response {
        let size = match self.job {
            _ if self.small => SMALL,
            Job::Tool => vec2(TOOL, TOOL_HEIGHT),
            _ => vec2(ICON_BUTTON, ui.spacing().interact_size.y),
        };
        let resp = self.area(ui, size);
        let state = State::of(&resp, self.chosen);
        states::choice(ui.painter(), resp.rect, state);
        states::focus_ring(ui, &resp);
        // A switch that is off is dimmer than a button, so a row of them shows at a glance which are on.
        let dim = self.switches.is_some() && state == State::Rest;
        let ink = if dim { TEXT_MUTED } else { state.tool_ink() };
        let ink = if self.removes && state != State::Off { DANGER } else { ink };
        self.mark.draw(ui.painter(), resp.rect.center(), ink);
        if resp.enabled() { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp }
    }

    /// One with its name on it: everything on one line, or the name on several where the room is short.
    fn labelled(mut self, ui: &mut Ui, keys: &str) -> Response {
        let font = TextStyle::Button.resolve(ui.style());
        let icon_w = if matches!(self.mark, Mark::None) { 0.0 } else { ICON + ICON_GAP };
        let arrow_w = if self.list { ICON_GAP + BADGE } else { 0.0 };
        let keys_w = if keys.is_empty() { 0.0 } else { gap::L + keys::width(ui.painter(), keys) };
        let around = icon_w + arrow_w + keys_w + 2.0 * PAD;
        // A row that wraps gives a whole new line to what does not fit.
        let room = if ui.layout().main_wrap() { ui.max_rect().width() } else { ui.available_width() } - around;
        let natural = text::width(ui.painter(), &self.name, font.clone());
        let wrap = if natural > room && room >= WRAP_LEAST { room } else { f32::INFINITY };
        let label = ui.painter().layout(self.name.to_string(), font, Color32::PLACEHOLDER, wrap);
        let content = around - 2.0 * PAD + label.size().x;
        let key = ui.next_auto_id().with("button_width");
        let own = (content + 2.0 * PAD).max(self.least);
        let wide = if self.steady { steady::width(ui, key, own) } else { own };
        let high = ui.spacing().interact_size.y.max(label.size().y + 2.0 * gap::XS);
        let resp = self.area(ui, vec2(wide, high));
        if self.steady {
            steady::keep(ui, key, own, 0.0);
        }
        let (rect, state) = (resp.rect, State::of(&resp, self.chosen));
        let p = ui.painter();
        match self.job {
            Job::Main if self.removes => states::danger(p, rect, state),
            Job::Main => states::main(p, rect, state),
            Job::Plain => states::control(p, rect, state),
            _ => states::choice(p, rect, state),
        }
        states::focus_ring(ui, &resp);
        let ink = match self.job {
            Job::Main if state != State::Off => TEXT_ON_ACCENT,
            Job::Plain if state == State::Rest => TEXT,
            // Red text on the hover fill is only just readable: there the red icon alone keeps the warning.
            Job::Quiet if self.removes && state == State::Rest => DANGER,
            _ => state.ink(),
        };
        let mark_ink = if self.removes && self.job != Job::Main && state != State::Off { DANGER } else { ink };
        let (mut x, y) = (rect.center().x - content / 2.0, rect.center().y);
        let end = x + content;
        self.mark.draw(p, pos2(x + ICON / 2.0, y), mark_ink);
        x += icon_w;
        let label_w = label.size().x;
        p.galley(pos2(x, y - label.size().y / 2.0), label, ink);
        if self.list {
            Icon::Down.draw_sized(p, pos2(x + label_w + ICON_GAP + BADGE / 2.0, y), ink, BADGE);
        }
        if !keys.is_empty() {
            // Not TEXT_MUTED: small muted text on the fill of a button is hard to read.
            keys::draw(p, pos2(end, y), keys, if state == State::Off { TEXT_MUTED } else { TEXT_SECONDARY });
        }
        resp
    }
}

impl Mark<'_> {
    /// Draws it around `centre`. What an icon does can colour it (delete is red, play green), but not on the main
    /// button.
    fn draw(self, p: &Painter, centre: Pos2, ink: Color32) {
        match self {
            Mark::None => {}
            Mark::Icon(icon) if [TEXT_ON_ACCENT, TEXT_MUTED].contains(&ink) => icon.draw(p, centre, ink),
            Mark::Icon(icon) => icon.draw(p, centre, icon.ink(ink)),
            Mark::Drawn(draw) => draw(p, centre, ink),
        }
    }
}

/// How wide a button with an icon and this name is, for a place that must stay when the button is not there.
pub fn width(ui: &Ui, name: &str) -> f32 {
    ICON + ICON_GAP + text::width(ui.painter(), name, TextStyle::Button.resolve(ui.style())) + 2.0 * PAD
}

/// Text that opens something, usually a page: coloured, underlined while the pointer is over it.
pub fn link(ui: &mut Ui, text: &str) -> Response {
    ui.link(text)
}

/// The eye of a thing in a list: shown or hidden. A click turns it over.
pub fn eye(ui: &mut Ui, shown: &mut bool, name: &str) -> Response {
    let icon = if *shown { Icon::Eye } else { Icon::EyeOff };
    let lit = *shown;
    let draw = move |p: &Painter, at: Pos2, ink: Color32| icon.draw(p, at, if lit && ink != TEXT { TEXT_SECONDARY } else { ink });
    let resp = Button::icon(icon, name).drawn(draw).small().chosen(false).show(ui);
    turn(resp, shown)
}

/// The lock of a thing in a list: a locked one cannot be picked or moved. A click turns it over.
pub fn lock(ui: &mut Ui, locked: &mut bool) -> Response {
    let (icon, on) = (if *locked { Icon::Lock } else { Icon::Unlock }, *locked);
    let draw = move |p: &Painter, at: Pos2, ink: Color32| icon.draw(p, at, if on { ACCENT } else { ink });
    let button = Button::icon(icon, if on { "Unlock" } else { "Lock" }).tip("Locked things cannot be picked or moved.");
    let resp = button.drawn(draw).small().show(ui);
    turn(resp, locked)
}

/// Turns `on` over when `resp` was clicked.
fn turn(mut resp: Response, on: &mut bool) -> Response {
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    resp
}

/// The arrow of something that folds: down while its content shows, right while it is shut.
pub(crate) fn fold_icon(open: bool) -> Icon {
    if open { Icon::Down } else { Icon::Right }
}

/// An icon with nothing to click, in the line of text or the row that is being laid out.
pub fn mark(ui: &mut Ui, icon: Icon, ink: Color32) -> Rect {
    let rect = ui.allocate_exact_size(Vec2::splat(ICON), Sense::hover()).0;
    icon.draw(ui.painter(), rect.center(), ink);
    rect
}
