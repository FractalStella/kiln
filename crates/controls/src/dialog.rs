//! The one dialog: Kiln asks something and waits for the answer. A title strip, the content, then Cancel and the filled
//! main button at the right. It dims and blocks what is behind it, hears the keyboard alone (`crate::keyboard`), starts in its
//! first field, can be moved by its title, and never resizes itself (`crate::window`).
//!
//! Esc is Cancel. Enter is the main button, unless a button or a block of text has the focus, or the main button
//! destroys something: that takes a click, or Tab and Enter.
//!
//! ```ignore
//! match Dialog::new("Rename canvas").main("Rename").show(ctx, |ui, buttons| {
//!     Field::line(&mut name, "Name").show(ui);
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
mod buttons;

pub use buttons::Buttons;

use crate::window::fit_width;
use crate::{Field, Window, keyboard};
use egui::{Align2, Context, Id, Key, LayerId, Modifiers, Order, Popup, Pos2, Response, RichText, Sense, Ui, UiBuilder};
use kiln_look::Icon;
use kiln_look::colours::{SHADOW, TEXT_SECONDARY, faded};
use kiln_look::sizes::gap;

/// The width of a dialog, and of one with a list or a picture in it.
const WIDTH: f32 = 420.0;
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
    /// The main button, or Enter.
    Main,
    /// One of the `other` buttons, by its place.
    Other(usize),
}

impl Answer {
    /// Whether the dialog stays open.
    pub fn waiting(self) -> bool {
        self == Self::Waiting
    }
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

/// A question that waits for its answer.
#[must_use = "call `show`"]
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
        let buttons = Buttons::new();
        Self { title, id, at: None, width: WIDTH, height: None, room: 0.0, buttons }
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

    /// The icon of the main button.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.buttons.change_main(|main| main.icon = Some(icon));
        self
    }

    /// What the main button does, for its tooltip.
    pub fn tip(mut self, tip: impl Into<String>) -> Self {
        let tip = tip.into();
        self.buttons.change_main(|main| main.tip = tip);
        self
    }

    /// The main button removes something for good: it is red, and Enter alone does not press it. Give it an [`icon`](Self::icon)
    /// too: the bin when it deletes something.
    pub fn destroys(mut self) -> Self {
        self.buttons.change_main(|main| main.destroys = true);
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

    /// Draws it and says what the user did. Call it in every frame until it answers.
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

        let menu_was_open = Popup::is_any_open(ctx);
        let mut window = Window::new(title)
            .id(id)
            .order(Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .default_width(fit_width(ctx, width))
            .min_width(fit_width(ctx, width))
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
        let answer = keyboard::for_dialog(ctx, on_top, || {
            let shown = window.show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = gap::M;
                // Content that fills the room must end above the buttons, which are pinned over the bottom of the view.
                if tall {
                    ui.set_max_height((ui.available_height() - ui.spacing().interact_size.y - 2.0 * gap::M).max(0.0));
                }
                add(ui, &mut buttons);
                stay = buttons.stays();
                buttons.show(ui)
            });
            let Some(shown) = shown else { return Answer::Waiting };
            let answer = shown.inner.unwrap_or(Answer::Waiting);
            let esc = answer.waiting() && !stay && !menu_was_open && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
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
/// drawn last of its order. The search uses it too.
pub fn dim(ctx: &Context, id: Id) {
    let dim = ctx.layer_painter(LayerId::new(Order::Middle, id.with("dim")));
    dim.rect_filled(ctx.content_rect(), 0.0, faded(SHADOW, DIM));
}

/// Takes every click and drag beside the dialog. The modal layer alone keeps only the keyboard from what is behind: egui
/// still gives a click to the topmost control under the pointer. Drawn first, so the dialog's own controls win.
fn block_pointer(ctx: &Context, layer: LayerId) {
    let id = layer.id.with("behind");
    let ui = Ui::new(ctx.clone(), id, UiBuilder::new().layer_id(layer).max_rect(ctx.content_rect()));
    ui.interact(ctx.content_rect(), id.with("pointer"), Sense::CLICK | Sense::DRAG);
}

/// Where the dialog whose first field waits for the keyboard is kept.
fn first_field_key() -> Id {
    Id::unique("kiln_dialog_first_field")
}

/// Called by every text field: the first one of a dialog that just opened takes the keyboard. The text of a
/// `line` is selected, so typing replaces the name that was filled in.
pub(crate) fn first_field(resp: &Response, line: bool) {
    let ctx = &resp.ctx;
    if resp.enabled() && ctx.data(|d| d.get_temp::<Option<LayerId>>(first_field_key())).flatten() == Some(resp.layer_id) {
        ctx.data_mut(|d| d.insert_temp(first_field_key(), None::<LayerId>));
        if line {
            keyboard::select_from(ctx, resp.id, 0);
        } else {
            resp.request_focus();
        }
    }
}

/// Asks before something that cannot be undone. `question` names the thing and says what is lost; `verb` is the red
/// button, with `icon`: the bin when it deletes something. Call it every frame until it answers.
pub fn confirm(ctx: &Context, title: &str, question: &str, icon: Icon, verb: &str) -> Answer {
    Dialog::new(title).main(verb).icon(icon).destroys().show(ctx, |ui, _| {
        ui.label(RichText::new(question).color(TEXT_SECONDARY));
    })
}

/// Asks for one line of text, a name most often. `verb` is the main button, off while the line is empty.
pub fn ask_text(ctx: &Context, title: &str, text: &mut String, hint: &str, verb: &str) -> Answer {
    Dialog::new(title).main(verb).show(ctx, |ui, buttons| {
        Field::line(text, title).hint(hint).width(f32::INFINITY).show(ui);
        buttons.off_when(text.trim().is_empty(), "Type a name first");
    })
}
