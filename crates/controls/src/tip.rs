//! What stands in the tooltip of a control, whether it can be used and why not: the same for every control. When a
//! tooltip opens is egui's to decide: after a moment, never over an open menu, nor right after a click.
use egui::{FontId, Response, RichText, Sense, Ui, vec2};
use kiln_look::colours::{TEXT, TEXT_MUTED, TEXT_SECONDARY};
use kiln_look::sizes::{CONTROL, text};
use kiln_look::{fonts, keys};
use std::borrow::Cow;

/// The widest a tooltip grows before its text wraps.
const WIDEST: f32 = 320.0;

/// The words around a control, filled in by the methods every control has.
#[derive(Default)]
pub(crate) struct Words<'a> {
    pub off: bool,
    pub why: Cow<'a, str>,
    pub tip: Cow<'a, str>,
    pub keys: Cow<'a, str>,
}

/// The methods that are the same on every control with a `words` field.
macro_rules! word_methods {
    ($control:ident<$($life:lifetime),+ $(, $kind:ident)*>) => {
        impl<$($life,)+ $($kind,)*> $control<$($life,)+ $($kind,)*> {
            /// Greyed, and deaf to the mouse and the keyboard, unless `on`.
            pub fn on_if(mut self, on: bool) -> Self {
                self.words.off = !on;
                self
            }
            /// What the tooltip says while it is off: what to do first.
            pub fn why_off(mut self, why: impl Into<std::borrow::Cow<'a, str>>) -> Self {
                self.words.why = why.into();
                self
            }
            /// What it does, for its tooltip, when its name does not say enough.
            pub fn tip(mut self, tip: impl Into<std::borrow::Cow<'a, str>>) -> Self {
                self.words.tip = tip.into();
                self
            }
        }
    };
}
pub(crate) use word_methods;

impl Words<'_> {
    /// Draws the control, greyed when it is off, and gives it its tooltip. `title` is the name, for a control that does
    /// not show it.
    pub fn around(self, ui: &mut Ui, title: &str, draw: impl FnOnce(&mut Ui) -> Response) -> Response {
        // Not in a `Ui` of its own: in a row that wraps, that would get only what is left of the line.
        let resp = ui.add_enabled(!self.off, draw);
        self.on(resp, title)
    }

    /// Only the tooltip.
    pub fn on(&self, resp: Response, title: &str) -> Response {
        let shown = |why: &str| {
            let (title, keys, tip, why) = (title.to_owned(), self.keys.to_string(), self.tip.to_string(), why.to_owned());
            move |ui: &mut Ui| card(ui, &title, &keys, &tip, &why)
        };
        let anything = !(title.is_empty() && self.tip.is_empty());
        match (resp.enabled(), self.why.is_empty()) {
            (true, _) if anything => resp.on_hover_ui(shown("")),
            (false, why) if anything || !why => resp.on_disabled_hover_ui(shown(&self.why)),
            _ => resp,
        }
    }
}

/// What a tooltip holds: a name with its keys, what it does, and why it is off. Empty parts are left out.
pub fn card(ui: &mut Ui, title: &str, keys: &str, tip: &str, why: &str) {
    ui.set_max_width(WIDEST);
    if !title.is_empty() {
        ui.horizontal(|ui| {
            ui.label(RichText::new(title).font(FontId::new(text::BODY, fonts::medium())).color(TEXT));
            if !keys.is_empty() {
                let (r, _) = ui.allocate_exact_size(vec2(keys::width(ui.painter(), keys), CONTROL), Sense::hover());
                keys::draw(ui.painter(), r.right_center(), keys, TEXT_MUTED);
            }
        });
    }
    if !tip.is_empty() {
        ui.label(RichText::new(tip).color(TEXT_SECONDARY));
    }
    if !why.is_empty() {
        ui.label(RichText::new(why).color(TEXT));
    }
}

/// A tooltip with a title and a sentence, for something that is not a control of the kit.
pub fn titled(resp: Response, title: &str, about: &str) -> Response {
    resp.on_hover_ui(|ui| card(ui, title, "", about, ""))
}

/// Draws what `add` draws, all of it greyed when not `on`; pointing at it says `why`. For a part of a panel.
pub fn group_on_if<R>(ui: &mut Ui, on: bool, why: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let shown = ui.add_enabled_ui(on, add);
    if !on {
        ui.interact(shown.response.rect, shown.response.id.with("why_off"), Sense::hover()).on_hover_text(why);
    }
    shown.inner
}
