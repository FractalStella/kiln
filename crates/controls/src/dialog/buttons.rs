//! The buttons under a dialog.
use super::Answer;
use crate::menu::Item;
use crate::{Button, message, window};
use egui::{Align, Context, Key, Layout, Popup, Ui};
use kiln_look::Icon;
use kiln_look::colours::DANGER;

/// The main button.
#[derive(Default)]
pub(super) struct Main {
    pub icon: Option<Icon>,
    label: String,
    pub tip: String,
    pub destroys: bool,
}

/// The buttons under a dialog. The content may change them while it is drawn, for what depends on it.
#[derive(Default)]
pub struct Buttons {
    main: Option<Main>,
    off: Option<String>,
    cancel: String,
    stay: Option<String>,
    /// Each with its name, its tip and whether it removes something.
    others: Vec<(String, String, bool)>,
    /// Each with its name, its tip and why it is greyed.
    more: Vec<(String, String, Option<String>)>,
    choices_off: Option<String>,
    error: String,
    picked: Option<Answer>,
}

impl Buttons {
    /// Only Cancel.
    pub(super) fn new() -> Self {
        Buttons { cancel: "Cancel".into(), ..Buttons::default() }
    }

    /// Changes the main button, when there is one.
    pub(super) fn change_main(&mut self, change: impl FnOnce(&mut Main)) {
        if let Some(main) = &mut self.main {
            change(main);
        }
    }

    /// Whether the dialog cannot be left now.
    pub(super) fn stays(&self) -> bool {
        self.stay.is_some()
    }

    /// Greys the main button out and says `why` when `off`.
    pub fn off_when(&mut self, off: bool, why: impl Into<String>) {
        if off {
            self.off = Some(why.into());
        }
    }

    /// Answers without a button, like a double click on a row of a list.
    pub fn pick(&mut self, answer: Answer) {
        self.picked = Some(answer);
    }

    /// What went wrong, right above the buttons. Give the dialog `room` for it.
    pub fn error(&mut self, text: impl Into<String>) {
        self.error = text.into();
    }

    /// The words of the main button; there is one from now on.
    pub fn main(&mut self, label: impl Into<String>) {
        let label = label.into();
        match &mut self.main {
            Some(main) => main.label = label,
            None => self.main = Some(Main { label, ..Main::default() }),
        }
    }

    /// No main button: nothing to agree to right now.
    pub fn no_main(&mut self) {
        self.main = None;
    }

    /// Another word for Cancel. Empty: no such button, for a dialog that keeps every change at once. Esc still closes it.
    pub fn cancel(&mut self, label: impl Into<String>) {
        self.cancel = label.into();
    }

    /// Cannot be left right now, by Cancel or Esc, and says `why`.
    pub fn stay_while(&mut self, busy: bool, why: impl Into<String>) {
        if busy {
            self.stay = Some(why.into());
        }
    }

    /// One more button, at the left.
    pub fn other(&mut self, label: impl Into<String>, tip: impl Into<String>) {
        self.others.push((label.into(), tip.into(), false));
    }

    /// [`other`](Self::other) for one that removes something for good: it is red.
    pub fn other_destroys(&mut self, label: impl Into<String>, tip: impl Into<String>) {
        self.others.push((label.into(), tip.into(), true));
    }

    /// A choice that is needed rarely, in the "More" menu after the `other` buttons. It answers `Answer::Other`, counted
    /// on from them. `off` greys it and says why.
    pub fn more(&mut self, label: impl Into<String>, tip: impl Into<String>, off: Option<&str>) {
        self.more.push((label.into(), tip.into(), off.map(Into::into)));
    }

    /// Greys the `other` buttons out and says `why` when `off`.
    pub fn choices_off_when(&mut self, off: bool, why: impl Into<String>) {
        if off {
            self.choices_off = Some(why.into());
        }
    }

    /// Draws them, at the foot of the dialog.
    pub(super) fn show(self, ui: &mut Ui) -> Answer {
        let picked = self.picked.unwrap_or(Answer::Waiting);
        let clicked = window::footer_block(ui, |ui| {
            if !self.error.is_empty() {
                message::note(ui, DANGER, &self.error);
            }
            ui.horizontal(|ui| {
                let left = self.choices(ui);
                // Laid out from the right end: the main button, then Cancel before it.
                let right = ui.with_layout(Layout::right_to_left(Align::Center), |ui| self.ends(ui)).inner;
                left.or(right)
            })
            .inner
        });
        let by_enter = || {
            let main = self.main.as_ref().is_some_and(|main| !main.destroys) && self.off.is_none();
            (main && enter(ui)).then_some(Answer::Main)
        };
        if picked.waiting() { clicked.or_else(by_enter).unwrap_or(picked) } else { picked }
    }

    /// The other buttons and "More", at the left.
    fn choices(&self, ui: &mut Ui) -> Option<Answer> {
        let mut answer = None;
        let off = self.choices_off.as_deref();
        for (i, (label, tip, destroys)) in self.others.iter().enumerate() {
            let button = if *destroys { Button::quiet(label).removes() } else { Button::quiet(label) };
            if button.tip(tip).on_if(off.is_none()).why_off(off.unwrap_or_default()).show(ui).clicked() {
                answer = Some(Answer::Other(i));
            }
        }
        if !self.more.is_empty() {
            Button::quiet("More").menu(ui, |ui| {
                for (i, (label, tip, off)) in self.more.iter().enumerate() {
                    if Item::new(label).tip(tip).on_if(off.is_none()).why_off(off.as_deref().unwrap_or_default()).show(ui).clicked() {
                        answer = Some(Answer::Other(self.others.len() + i));
                    }
                }
            });
        }
        answer
    }

    /// The main button and Cancel, from the right.
    fn ends(&self, ui: &mut Ui) -> Option<Answer> {
        let mut answer = None;
        if let Some(main) = &self.main {
            let mut button = Button::main(&main.label).tip(&main.tip).steady();
            button = if let Some(icon) = main.icon { button.with_icon(icon) } else { button };
            button = if main.destroys { button.removes() } else { button };
            if button.on_if(self.off.is_none()).why_off(self.off.as_deref().unwrap_or_default()).show(ui).clicked() {
                answer = Some(Answer::Main);
            }
        }
        if !self.cancel.is_empty() {
            let button = Button::quiet(&self.cancel).keys("Esc").on_if(!self.stays()).why_off(self.stay.as_deref().unwrap_or_default());
            if button.show(ui).clicked() {
                answer = Some(Answer::Cancel);
            }
        }
        answer
    }
}

/// Whether Enter was pressed for the dialog. A button with the focus is pressed by Enter itself, and a block of text
/// takes it as a new line; a field of one line lets go of the focus and leaves the key.
fn enter(ui: &Ui) -> bool {
    let ctx: &Context = ui.ctx();
    let focused = ctx.memory(|m| m.focused()).and_then(|id| ctx.read_response(id));
    let taken = focused.is_some_and(|r| r.layer_id == ui.layer_id()) || Popup::is_any_open(ctx);
    !taken && ctx.input(|i| i.key_pressed(Key::Enter))
}
