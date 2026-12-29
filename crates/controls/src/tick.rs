//! On or off, and one of a few: a box with a tick, or a ring with a dot, and the words beside it.
use crate::tip::{Words, word_methods};
use egui::{
    Align2, Color32, FontId, Painter, Rect, Response, Role, Sense, Stroke, StrokeKind, TextStyle, Ui, Vec2, WidgetInfo, pos2, vec2,
};
use kiln_look::colours::*;
use kiln_look::sizes::{BADGE, BORDER, gap};
use kiln_look::{Icon, State, states};
use std::borrow::Cow;

/// How far a box is filled in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mark {
    Off,
    On,
    /// On for some of the things it stands for.
    Some,
}

/// The corner of a tick box.
const CORNER: f32 = 3.0;

/// A setting that is on or off. A click turns it over; `changed` says so.
#[must_use = "call `show`"]
pub struct Tick<'a> {
    on: &'a mut bool,
    name: Cow<'a, str>,
    words: Words<'a>,
    some: bool,
    bare: bool,
}
word_methods!(Tick<'a>);

impl<'a> Tick<'a> {
    pub fn new(on: &'a mut bool, name: impl Into<Cow<'a, str>>) -> Self {
        Tick { on, name: name.into(), words: Words::default(), some: false, bare: false }
    }
    /// It stands for several things and is on for only some of them.
    pub fn some(mut self, some: bool) -> Self {
        self.some = some;
        self
    }
    /// The box alone, where its name already stands beside it.
    pub fn bare(mut self) -> Self {
        self.bare = true;
        self
    }
    pub fn show(self, ui: &mut Ui) -> Response {
        let Tick { on, name, words, some, bare } = self;
        words.around(ui, "", |ui| {
            marked(ui, &name, bare, false, |resp| {
                if resp.clicked() {
                    *on = !*on;
                    resp.mark_changed();
                }
                match *on {
                    _ if some => Mark::Some,
                    true => Mark::On,
                    false => Mark::Off,
                }
            })
        })
    }
}

/// One of a few: a click puts `this` in `current`; `changed` says so.
#[must_use = "call `show`"]
pub struct Round<'a, V> {
    current: &'a mut V,
    this: V,
    name: Cow<'a, str>,
    words: Words<'a>,
}
word_methods!(Round<'a, V>);

impl<'a, V: PartialEq> Round<'a, V> {
    pub fn new(current: &'a mut V, this: V, name: impl Into<Cow<'a, str>>) -> Self {
        Round { current, this, name: name.into(), words: Words::default() }
    }
    pub fn show(self, ui: &mut Ui) -> Response {
        let Round { current, this, name, words } = self;
        words.around(ui, "", |ui| {
            marked(ui, &name, false, true, |resp| {
                if resp.clicked() && *current != this {
                    *current = this;
                    resp.mark_changed();
                    return Mark::On;
                }
                if *current == this { Mark::On } else { Mark::Off }
            })
        })
    }
}

/// A mark with its words, which wrap where the room ends. `clicked` changes the value on a click and says what to show.
fn marked(ui: &mut Ui, name: &str, bare: bool, round: bool, clicked: impl FnOnce(&mut Response) -> Mark) -> Response {
    let side = ui.spacing().icon_width;
    let line = ui.spacing().interact_size.y;
    let beside = side + gap::S;
    let font: FontId = TextStyle::Body.resolve(ui.style());
    let room = if ui.layout().main_wrap() { ui.max_rect().width() } else { ui.available_width() };
    let words = (!bare).then(|| ui.painter().layout(name.to_owned(), font, Color32::PLACEHOLDER, (room - beside).max(side)));
    let size = match &words {
        Some(words) => vec2(beside + words.size().x, line.max(words.size().y)),
        // Easier to hit as wide as its row is high.
        None => Vec2::splat(line.max(side)),
    };
    let mut resp = ui.allocate_exact_size(size, Sense::click()).1;
    let mark = clicked(&mut resp);
    let role = if round { Role::RadioButton } else { Role::CheckBox };
    resp.widget_info(|| match mark {
        Mark::Some => WidgetInfo::labeled(role, ui.is_enabled(), name),
        _ => WidgetInfo::selected(role, ui.is_enabled(), mark == Mark::On, name),
    });
    let state = State::of(&resp, false);
    let (rect, p) = (resp.rect, ui.painter());
    let at = Align2::LEFT_CENTER.align_size_within_rect(Vec2::splat(side), Rect::from_min_size(rect.min, vec2(side, rect.height())));
    draw(p, at, round, mark, state);
    if let Some(words) = words {
        let ink = if state == State::Off { TEXT_MUTED } else { TEXT };
        p.galley(pos2(rect.left() + beside, rect.center().y - words.size().y / 2.0), words, ink);
    }
    states::focus_ring(ui, &resp);
    resp
}

/// Draws the box alone, or with `round` the ring of one of several, for a row that lays out its own words.
pub fn draw(p: &Painter, rect: Rect, round: bool, mark: Mark, state: State) {
    let corner = if round { rect.width() / 2.0 } else { CORNER };
    if mark == Mark::Off {
        p.rect_filled(rect, corner, state.control_fill());
        // The fill alone is nearly invisible on a bar or in a menu.
        p.rect_stroke(rect, corner, Stroke::new(BORDER, faded(TEXT_MUTED, 130)), StrokeKind::Inside);
        return;
    }
    p.rect_filled(rect, corner, ACCENT_FILL);
    match (round, mark) {
        (true, _) => {
            p.circle_filled(rect.center(), rect.width() * 0.2, TEXT_ON_ACCENT);
        }
        (_, Mark::Some) => Icon::Minus.draw_sized(p, rect.center(), TEXT_ON_ACCENT, BADGE),
        _ => Icon::Check.draw_sized(p, rect.center(), TEXT_ON_ACCENT, BADGE),
    }
}
