//! The one drop-down: a control that shows what is picked now, and opens the list of what else can be.
use crate::menu::{self, Item};
use crate::tip::{Words, word_methods};
use crate::{steady, text};
use egui::{Color32, InnerResponse, Painter, Rect, Response, Role, Sense, TextStyle, Ui, Vec2, WidgetInfo, pos2, vec2};
use kiln_look::colours::{TEXT, TEXT_MUTED};
use kiln_look::sizes::{BADGE, ICON, gap};
use kiln_look::{Icon, State, states};
use std::borrow::Cow;

/// The room before the text and after the arrow, and the least the text keeps.
const PAD: f32 = gap::M;
const TEXT_LEAST: f32 = 14.0;

type Drawing<'a> = Box<dyn 'a + FnOnce(&Painter, Rect)>;

/// ```ignore
/// DropDown::of(ui, "Blend", &mut blend, &[(Blend::Normal, "Normal"), (Blend::Multiply, "Multiply")]);
/// DropDown::new("Person", &person).show(ui, |ui| for person in people { ... Item::round(...) });
/// ```
#[must_use = "call `show`"]
pub struct DropDown<'a> {
    name: Cow<'a, str>,
    shown: Cow<'a, str>,
    words: Words<'a>,
    mark: Option<Drawing<'a>>,
    width: Option<f32>,
    ink: Option<Color32>,
}
word_methods!(DropDown<'a>);

impl<'a> DropDown<'a> {
    /// `name` is what it sets, for screen readers; `shown` is what is picked now.
    pub fn new(name: impl Into<Cow<'a, str>>, shown: impl Into<Cow<'a, str>>) -> Self {
        DropDown { name: name.into(), shown: shown.into(), words: Words::default(), mark: None, width: None, ink: None }
    }
    /// An icon before what is picked, in the colour of its kind.
    pub fn icon(self, icon: Icon, colour: Color32) -> Self {
        self.drawn(move |p, at| icon.draw(p, at.center(), colour))
    }
    /// A mark of the screen's own in the square of the icon (a colour, a person).
    pub fn drawn(mut self, draw: impl 'a + FnOnce(&Painter, Rect)) -> Self {
        self.mark = Some(Box::new(draw));
        self
    }
    /// Exactly this wide. Without it, as wide as its place says or as the longest choice it has shown.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }
    /// What it shows in another colour: muted for "nothing", red for what is wrong.
    pub fn ink(mut self, ink: Color32) -> Self {
        self.ink = Some(ink);
        self
    }

    /// Draws it; `add` fills its list. A click on a row closes the list.
    pub fn show<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<Option<R>> {
        let resp = self.closed(ui);
        let least = resp.rect.width();
        let inner = menu::opened_by(ui, &resp, false, |ui| {
            ui.set_min_width(least);
            add(ui)
        });
        InnerResponse::new(inner, resp)
    }

    /// [`DropDown::show`] with a card that stays open while it is used (a search field, a calendar).
    pub fn show_that_stays<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<Option<R>> {
        let resp = self.closed(ui);
        InnerResponse::new(menu::card(ui, &resp, add), resp)
    }

    /// One of a few values, each with its name. `changed` says that another was picked.
    pub fn of<V: PartialEq + Copy>(ui: &mut Ui, name: &'a str, value: &mut V, list: &[(V, &'a str)]) -> Response {
        Self::new(name, "").pick(ui, value, list)
    }

    /// [`DropDown::of`] for one with a tooltip or a width: it shows the name of `value`.
    pub fn pick<V: PartialEq + Copy>(mut self, ui: &mut Ui, value: &mut V, list: &[(V, &'a str)]) -> Response {
        self.shown = list.iter().find(|(v, _)| v == value).map_or("", |(_, name)| *name).into();
        let mut out = self.show(ui, |ui| {
            let mut changed = false;
            for (this, name) in list {
                changed |= Item::new(*name).choose(ui, value, *this).changed();
            }
            changed
        });
        if out.inner == Some(true) {
            out.response.mark_changed();
        }
        out.response
    }

    /// The control itself.
    fn closed(self, ui: &mut Ui) -> Response {
        let DropDown { name, shown, words, mark, width, ink } = self;
        words.around(ui, "", |ui| {
            let font = TextStyle::Body.resolve(ui.style());
            let mark_w = if mark.is_some() { ICON + gap::S } else { 0.0 };
            let around = 2.0 * PAD + mark_w + gap::S + BADGE;
            let key = ui.next_auto_id().with("choice_width");
            let place = ui.spacing().combo_width;
            let wide = width.unwrap_or_else(|| {
                let own = place.max(around + text::width(ui.painter(), &shown, font.clone()));
                steady::width(ui, key, own).min(ui.available_width()).max(around + TEXT_LEAST)
            });
            let resp = ui.allocate_exact_size(vec2(wide, ui.spacing().interact_size.y), Sense::click()).1;
            if width.is_none() {
                steady::keep(ui, key, wide, place);
            }
            resp.widget_info(|| {
                let mut info = WidgetInfo::labeled(Role::ComboBox, ui.is_enabled(), &*name);
                info.current_text_value = Some(shown.to_string());
                info
            });
            let (rect, state) = (resp.rect, State::of(&resp, false));
            let p = ui.painter();
            states::control(p, rect, state);
            states::focus_ring(ui, &resp);
            let square = Rect::from_center_size(pos2(rect.left() + PAD + ICON / 2.0, rect.center().y), Vec2::splat(ICON));
            if let Some(mark) = mark {
                mark(p, square);
            }
            let ink = if state == State::Off { TEXT_MUTED } else { ink.unwrap_or(TEXT) };
            let label = text::one_line(p, &shown, font, ink, rect.width() - around);
            let cut = label.elided;
            p.galley(pos2(rect.left() + PAD + mark_w, rect.center().y - label.size().y / 2.0), label, ink);
            let arrow = if state == State::Off { TEXT_MUTED } else { TEXT };
            Icon::Down.draw_sized(p, pos2(rect.right() - PAD - BADGE / 2.0, rect.center().y), arrow, BADGE);
            if cut { resp.on_hover_text(&*shown) } else { resp }
        })
    }
}
