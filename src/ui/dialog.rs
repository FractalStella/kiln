//! The one dialog: Kiln asks something and waits for the answer. A title strip, the content, then Cancel and the filled
//! main button at the right. It dims and blocks what is behind it, hears the keyboard alone (`keys`), starts in its
//! first field, can be moved by its title, and never resizes itself (`ui::window`).
//!
//! Esc is Cancel. Enter is the main button, unless a button or a block of text has the focus, or the main button
//! destroys something: that takes a click, or Tab and Enter.
//!
//! ```ignore
//! match Dialog::new("Rename canvas").main("Rename").show(ctx, |ui, buttons| {
//!     ui.add(kit::TextEdit::singleline(&mut name));
//!     buttons.off_when(name.is_empty(), "Type a name first");
//! }) {
//!     Answer::Waiting => keep_it_open(),
//!     Answer::Main => rename(name),
//!     _ => {}
//! }
//! ```
//!
//! For a yes or no use `confirm`, for one line of text `ask_text`. What stays open while the user works is not a
//! dialog: that is a dock panel or a pop-out.
use crate::theme::{self, kit, size};
use crate::ui::menu;
use crate::ui::window::{self, Window};
use eframe::egui::{self, Align, Align2, Context, Id, LayerId, Layout, Order, Pos2, Response, Ui};

pub mod keys;

/// The width of a dialog with a list or a picture in it. The others are `theme::MODAL_W`.
const WIDE: f32 = 640.0;
/// Frames in which the first field may take the keyboard: egui measures a new window with everything in it disabled. A
/// field that shows up later, behind a choice, does not take the keyboard from where the user is.
const OPENING: u64 = 4;
/// How dark the rest of Kiln gets behind a dialog.
const DIM: u8 = 120;

/// What the user did with a dialog in this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// Nothing yet: show it again.
    Waiting,
    /// Cancel or Esc.
    Cancel,
    Main,
    /// One of the `other` buttons, by its place.
    Other(usize),
}

impl Answer {
    pub fn waiting(self) -> bool {
        self == Self::Waiting
    }
}

struct Main {
    icon: &'static str,
    label: String,
    tip: String,
    destroys: bool,
}

/// The buttons under a dialog. The content may change them while it is drawn, for what depends on it.
pub struct Buttons {
    main: Option<Main>,
    off: Option<String>,
    cancel: String,
    stay: Option<String>,
    others: Vec<(String, String)>,
    /// Each with its name, its tip and why it is greyed.
    more: Vec<(String, String, Option<String>)>,
    choices_off: Option<String>,
    error: String,
    picked: Option<Answer>,
}

impl Buttons {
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

    pub fn main(&mut self, label: impl Into<String>) {
        let label = label.into();
        match &mut self.main {
            Some(main) => main.label = label,
            None => self.main = Some(Main { icon: "", label, tip: String::new(), destroys: false }),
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

    pub fn other(&mut self, label: impl Into<String>, tip: impl Into<String>) {
        self.others.push((label.into(), tip.into()));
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

    fn show(self, ui: &mut Ui) -> Answer {
        let mut answer = self.picked.unwrap_or(Answer::Waiting);
        window::footer_block(ui, |ui| {
            if !self.error.is_empty() {
                theme::note(ui, theme::Tone::Rust, &self.error);
            }
            ui.horizontal(|ui| {
                let off = self.choices_off.as_deref();
                theme::enabled_group(ui, off.is_none(), off.unwrap_or_default(), |ui| {
                    for (i, (label, tip)) in self.others.iter().enumerate() {
                        if choice(ui, label, tip).clicked() {
                            answer = Answer::Other(i);
                        }
                    }
                });
                if !self.more.is_empty() {
                    let button = choice(ui, "More ▾", "");
                    menu::of(&button).show(|ui| {
                        for (i, (label, tip, off)) in self.more.iter().enumerate() {
                            let row = |ui: &mut Ui| menu::item(ui, "", label).on_hover_text(tip);
                            if theme::enabled_group(ui, off.is_none(), off.as_deref().unwrap_or_default(), row).inner.clicked() {
                                answer = Answer::Other(self.others.len() + i);
                            }
                        }
                    });
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(main) = &self.main
                        && main.show(ui, self.off.as_deref())
                    {
                        answer = Answer::Main;
                    }
                    if !self.cancel.is_empty() {
                        let button = |ui: &mut Ui| choice(ui, &format!("{}  Esc", self.cancel), "");
                        let resp = theme::enabled_group(ui, self.stay.is_none(), self.stay.as_deref().unwrap_or_default(), button).inner;
                        if resp.clicked() {
                            answer = Answer::Cancel;
                        }
                    }
                });
            });
        });
        if answer.waiting() && enter(ui) {
            if self.main.as_ref().is_some_and(|main| !main.destroys) && self.off.is_none() {
                answer = Answer::Main;
            }
        }
        answer
    }
}

impl Main {
    fn show(&self, ui: &mut Ui, off: Option<&str>) -> bool {
        let button = |ui: &mut Ui| {
            if self.destroys {
                theme::danger_button(ui, self.icon, &self.label, &self.tip)
            } else {
                theme::primary_button_steady(ui, self.icon, &self.label, &self.tip)
            }
        };
        theme::enabled_group(ui, off.is_none(), off.unwrap_or_default(), button).inner.clicked()
    }
}

/// A button beside the filled one. It has a fill and an edge at rest, since it often stands alone, and the icon of its
/// action however long its label is.
fn choice(ui: &mut Ui, label: &str, tip: &str) -> Response {
    let resp = theme::btn_icon(ui, theme::action_icon(label), label);
    if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}

/// Whether Enter was pressed for the dialog. A button with the focus is pressed by Enter itself, and a block of text
/// takes it as a new line; a field of one line lets go of the focus and leaves the key.
fn enter(ui: &Ui) -> bool {
    let ctx = ui.ctx();
    let focused = ctx.memory(|m| m.focused()).and_then(|id| ctx.read_response(id));
    let taken = focused.is_some_and(|r| r.layer_id == ui.layer_id()) || egui::Popup::is_any_open(ctx);
    !taken && theme::enter_ctx(ctx)
}

/// What is known of an open dialog. Forgotten when it closes, so it opens in the middle again.
#[derive(Clone, Copy, Default)]
struct Opened {
    /// The first and the last frame it was drawn in.
    first: u64,
    last: u64,
    /// From this frame its first field takes the keyboard. None once it has.
    focus: Option<u64>,
}

#[must_use = "You should call .show()"]
pub struct Dialog {
    title: String,
    id: Id,
    at: Option<Pos2>,
    width: f32,
    height: Option<f32>,
    room: f32,
    buttons: Buttons,
}

impl Dialog {
    /// The title is the dialog's id too: one that changes while it is open needs `id`.
    pub fn new(title: impl Into<String>) -> Self {
        let title = title.into();
        let id = Id::unique(("kiln_dialog", &title));
        let buttons = Buttons {
            main: None,
            off: None,
            cancel: "Cancel".into(),
            stay: None,
            others: Vec::new(),
            more: Vec::new(),
            choices_off: None,
            error: String::new(),
            picked: None,
        };
        Self { title, id, at: None, width: theme::MODAL_W, height: None, room: 0.0, buttons }
    }

    pub fn id(mut self, id: &str) -> Self {
        self.id = Id::unique(("kiln_dialog", id));
        self
    }

    /// The filled button: a verb that says what happens.
    pub fn main(mut self, label: impl Into<String>) -> Self {
        self.buttons.main(label);
        self
    }

    /// The main button's icon, when its label does not lead to the right one.
    pub fn icon(mut self, icon: &'static str) -> Self {
        if let Some(main) = &mut self.buttons.main {
            main.icon = icon;
        }
        self
    }

    pub fn tip(mut self, tip: impl Into<String>) -> Self {
        if let Some(main) = &mut self.buttons.main {
            main.tip = tip.into();
        }
        self
    }

    /// The main button removes something for good: it is red, and Enter alone does not press it.
    pub fn destroys(mut self) -> Self {
        if let Some(main) = &mut self.buttons.main {
            main.destroys = true;
        }
        self
    }

    /// Another word for Cancel ("Later", "Not now"), or an empty one for no such button (`Buttons::cancel`).
    pub fn cancel(mut self, label: impl Into<String>) -> Self {
        self.buttons.cancel(label);
        self
    }

    /// One more button, at the left ("Don't save"). The first is `Answer::Other(0)`.
    pub fn other(mut self, label: impl Into<String>, tip: impl Into<String>) -> Self {
        self.buttons.other(label, tip);
        self
    }

    /// One more choice under "More" (`Buttons::more`).
    pub fn more(mut self, label: impl Into<String>, tip: impl Into<String>, off: Option<&str>) -> Self {
        self.buttons.more(label, tip, off);
        self
    }

    /// For a list or a picture beside the text.
    pub fn wide(self) -> Self {
        self.width(WIDE)
    }

    /// Only for a content with a width of its own; the others keep to the two widths.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// For one whose pages or lists change while it is open.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// With its top left corner here instead of in the middle: for one about a thing on the screen, beside that thing.
    pub fn at(mut self, at: Pos2) -> Self {
        self.at = Some(at);
        self
    }

    /// Extra height for a message that shows up later.
    pub fn room(mut self, height: f32) -> Self {
        self.room = height;
        self
    }

    pub fn show(self, ctx: &Context, add: impl FnOnce(&mut Ui, &mut Buttons)) -> Answer {
        let Self { title, id, at, width, height, room, mut buttons } = self;
        let layer = LayerId::new(Order::Foreground, id);
        let frame = ctx.cumulative_frame_nr();
        let last = ctx.data(|d| d.get_temp::<Opened>(id)).filter(|o| frame <= o.last + 1);
        let mut opened = last.unwrap_or(Opened { first: frame, focus: Some(frame), ..Default::default() });
        opened.last = frame;
        if last.is_none() {
            // What had the keyboard is behind the dialog now.
            ctx.memory_mut(|m| m.focused().into_iter().for_each(|f| m.surrender_focus(f)));
        }
        let on_top = opened.first < frame && ctx.memory(|m| m.top_modal_layer()) == Some(layer);
        ctx.memory_mut(|m| m.set_modal_layer(layer));
        dim(ctx, id);
        block_pointer(ctx, layer);

        let menu_was_open = egui::Popup::is_any_open(ctx);
        let mut window = Window::new(title)
            .id(id)
            .order(Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .default_width(theme::fit_width(ctx, width))
            .min_width(theme::fit_width(ctx, width))
            .room(room)
            .pivot(if at.is_some() { Align2::LEFT_TOP } else { Align2::CENTER_CENTER })
            // Another size of Kiln puts one that was moved back in the middle.
            .current_pos(at.unwrap_or_else(|| ctx.content_rect().center()));
        if let Some(height) = height {
            window = window.default_height(height);
        }
        let opening = opened.focus.is_some_and(|from| (from..from + OPENING).contains(&frame));
        // The click that opened it is still there in its first frame, and egui takes the keyboard from a field for a click
        // elsewhere.
        let clicked = ctx.input(|i| i.pointer.any_click() || i.pointer.any_pressed());
        if opening && clicked {
            ctx.request_repaint();
        }
        let seeks_focus = opening && !clicked;
        ctx.data_mut(|d| d.insert_temp(first_field_key(), seeks_focus.then_some(layer)));
        let mut stay = false;
        let tall = height.is_some();
        let answer = keys::for_dialog(ctx, on_top, || {
            let shown = window.show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = size::GAP_M;
                // Content that fills the room must end above the buttons, which are pinned over the bottom of the view.
                if tall {
                    ui.set_max_height((ui.available_height() - ui.spacing().interact_size.y - 2.0 * size::GAP_M).max(0.0));
                }
                add(ui, &mut buttons);
                stay = buttons.stay.is_some();
                buttons.show(ui)
            });
            let Some(shown) = shown else { return Answer::Waiting };
            let answer = shown.inner.unwrap_or(Answer::Waiting);
            let esc =
                answer.waiting() && !stay && !menu_was_open && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
            if esc { Answer::Cancel } else { answer }
        });
        if !answer.waiting() {
            // Still there in the next frame: the answer was refused, or the next question of the same kind came up.
            opened.focus = Some(frame + 1);
        } else if seeks_focus && ctx.data(|d| d.get_temp::<Option<LayerId>>(first_field_key())).flatten().is_none() {
            opened.focus = None;
        }
        ctx.data_mut(|d| {
            d.remove_temp::<Option<LayerId>>(first_field_key());
            d.insert_temp(id, opened);
        });
        answer
    }
}

/// Darkens the rest of Kiln behind a dialog: after the windows and under every dialog, since a layer without an area is
/// drawn last of its order.
pub(crate) fn dim(ctx: &Context, id: Id) {
    let dim = ctx.layer_painter(LayerId::new(Order::Middle, id.with("dim")));
    dim.rect_filled(ctx.content_rect(), 0.0, theme::a(theme::SHADOW, DIM));
}

/// Takes every click and drag beside the dialog. The modal layer alone keeps only the keyboard from what is behind: egui
/// still gives a click to the topmost control under the pointer. Drawn first, so the dialog's own controls win.
fn block_pointer(ctx: &Context, layer: LayerId) {
    let id = layer.id.with("behind");
    let ui = Ui::new(ctx.clone(), id, egui::UiBuilder::new().layer_id(layer).max_rect(ctx.content_rect()));
    ui.interact(ctx.content_rect(), id.with("pointer"), egui::Sense::CLICK | egui::Sense::DRAG);
}

fn first_field_key() -> Id {
    Id::unique("kiln_dialog_first_field")
}

/// Called by every text field of the kit: the first one of a dialog that just opened takes the keyboard. The text of a
/// `line` is selected, so typing replaces the name that was filled in.
pub fn first_field(resp: &Response, line: bool) {
    let ctx = &resp.ctx;
    if resp.enabled() && ctx.data(|d| d.get_temp::<Option<LayerId>>(first_field_key())).flatten() == Some(resp.layer_id) {
        ctx.data_mut(|d| d.insert_temp(first_field_key(), None::<LayerId>));
        if line {
            kit::focus_all(ctx, resp.id);
        } else {
            resp.request_focus();
        }
    }
}

/// Asks before something that cannot be undone. `question` names the thing and says what is lost; `verb` is the red
/// button. Call it every frame until it answers.
pub fn confirm(ctx: &Context, title: &str, question: impl Into<egui::WidgetText>, verb: &str) -> Answer {
    Dialog::new(title).main(verb).destroys().show(ctx, |ui, _| {
        ui.label(question);
    })
}

/// Asks for one line of text, a name most often. `verb` is the main button, off while the line is empty.
pub fn ask_text(ctx: &Context, title: &str, text: &mut String, hint: &str, verb: &str) -> Answer {
    Dialog::new(title).main(verb).show(ctx, |ui, buttons| {
        ui.add(kit::TextEdit::singleline(text).hint_text(hint).desired_width(f32::INFINITY));
        buttons.off_when(text.trim().is_empty(), "Type a name first");
    })
}

#[cfg(test)]
#[path = "../../tests/unit/ui/dialog.rs"]
mod tests;
