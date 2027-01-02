//! Who hears the keyboard. While a dialog is open, keys and typed text are taken out of the frame's input before any
//! screen is drawn and given to the top dialog alone. Without a dialog, Esc belongs to the top window that can close.
//! A screen asks here for the keys that mean something to it.
use egui::{Context, Event, Id, Key, LayerId, Modifiers, Popup, Response, TextEdit, Ui, ViewportId};
use std::collections::HashMap;

/// Whether `key` was pressed for a screen, not for the text field, menu or dialog that had the keyboard when this frame
/// began. The key is then taken: nothing else hears it.
pub fn pressed(ctx: &Context, key: Key) -> bool {
    !is_taken(ctx) && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key))
}

/// [`pressed`] for the panel under the pointer: Delete in one of two lists.
pub fn pressed_over(ui: &Ui, key: Key) -> bool {
    ui.rect_contains_pointer(ui.max_rect()) && pressed(ui.ctx(), key)
}

/// Whether a text field or a menu has the keys, or had them when this frame began: Tab, Enter and Esc take the focus from
/// a field before anything draws, so asking egui alone would give those keys to the screen as well.
pub fn is_taken(ctx: &Context) -> bool {
    with(ctx, |open| open.typing || open.menu) || ctx.text_edit_focused() || Popup::is_any_open(ctx)
}

/// Whether Enter ended the typing in this field.
pub fn submitted(field: &Response) -> bool {
    field.lost_focus() && field.ctx.input(|i| i.key_pressed(Key::Enter))
}

/// [`submitted`] for a field with a button of its own inside a dialog: the dialog's main button does not hear it then.
pub fn submitted_here(field: &Response) -> bool {
    field.lost_focus() && field.ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter))
}

/// Gives the text field `id` the keyboard with its text selected from letter `keep` on, so typing replaces that part.
pub fn select_from(ctx: &Context, id: Id, keep: usize) {
    let mut state = TextEdit::load_state(ctx, id).unwrap_or_default();
    // egui keeps a cursor inside the text it finds.
    let part = egui::text::CCursorRange::two(egui::text::CCursor::new(keep), egui::text::CCursor::new(usize::MAX));
    state.cursor.set_char_range(Some(part));
    state.store(ctx, id);
    ctx.memory_mut(|m| m.request_focus(id));
}

/// Says that `id`, a control that is no [`crate::Field`], is one the user types in: while it has the keyboard, no screen
/// hears the keys.
pub fn types_in(ctx: &Context, id: Id) {
    if TextEdit::load_state(ctx, id).is_none() {
        TextEdit::store_state(ctx, id, Default::default());
    }
}

/// What one of Kiln's windows on the desktop has open.
#[derive(Default)]
struct Open {
    /// The last frame a dialog was drawn in.
    dialog: Option<u64>,
    /// This pass's keys, held back for the dialog.
    held: Option<Vec<Event>>,
    /// Keys that no dialog took, because the top one had just closed, and their frame: they are heard in the next one.
    late: Option<(u64, Vec<Event>)>,
    /// This pass's keys hold some of `late`, which wait only once.
    again: bool,
    /// The windows Esc can close, as drawn in this pass.
    windows: Vec<LayerId>,
    /// The same in the pass before.
    before: Vec<LayerId>,
    /// A text field had the keyboard at the end of the pass before.
    typing: bool,
    /// A menu or drop-down was open at the end of the pass before.
    menu: bool,
}

/// The same for each window on the desktop.
#[derive(Default)]
struct Keys(HashMap<ViewportId, Open>);

/// Whether an event comes from the keyboard.
fn is_key(event: &Event) -> bool {
    matches!(event, Event::Key { .. } | Event::Text(_) | Event::Copy | Event::Cut | Event::Paste(_) | Event::PasteImage(_) | Event::Ime(_))
}

/// Puts `keys` in place of the keys of this pass and answers with those.
fn swap(ctx: &Context, keys: Vec<Event>) -> Vec<Event> {
    ctx.input_mut(|i| {
        let (out, mut rest): (Vec<_>, Vec<_>) = std::mem::take(&mut i.events).into_iter().partition(is_key);
        rest.extend(keys);
        i.events = rest;
        out
    })
}

impl egui::Plugin for Keys {
    fn debug_name(&self) -> &'static str {
        "kiln_keyboard"
    }

    fn on_begin_pass(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx();
        let open = self.0.entry(ctx.viewport_id()).or_default();
        open.before = std::mem::take(&mut open.windows);
        let frame = ctx.cumulative_frame_nr();
        // A frame may have several passes: the others of theirs still belong to the closed dialog.
        let late = open.late.take_if(|(at, _)| *at < frame).filter(|(at, _)| at + 1 == frame);
        open.again = late.is_some();
        if let Some((_, keys)) = late {
            ctx.input_mut(|i| drop(i.events.splice(0..0, keys)));
        }
        // A dialog not drawn in the frame before is gone.
        let blocked = open.dialog.is_some_and(|f| f + 1 >= frame);
        open.held = blocked.then(|| swap(ctx, Vec::new()));
    }

    fn on_end_pass(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx();
        let open = self.0.entry(ctx.viewport_id()).or_default();
        open.typing = ctx.text_edit_focused();
        open.menu = Popup::is_any_open(ctx);
        let mut missed = open.held.take().unwrap_or_default();
        // A key held down since the answer must not answer the next question.
        missed.retain(|e| !matches!(e, Event::Key { repeat: true, .. }));
        if !missed.is_empty() && !open.again {
            open.late = Some((ctx.cumulative_frame_nr(), missed));
            ctx.request_repaint();
        }
    }
}

/// Runs `change` with what this window has open. egui starts to tell us about its passes the first time.
fn with<R>(ctx: &Context, change: impl FnOnce(&mut Open) -> R) -> R {
    let id = ctx.viewport_id();
    let plugin = ctx.plugin_or_default::<Keys>();
    let mut keys = plugin.lock();
    change(keys.0.entry(id).or_default())
}

/// Runs `add` with the keys the dialog may hear: this pass's when it is `on_top`, else none. A dialog that opens in
/// this frame is not on top yet: the Enter that opened it must not answer it.
pub(crate) fn for_dialog<R>(ctx: &Context, on_top: bool, add: impl FnOnce() -> R) -> R {
    let frame = ctx.cumulative_frame_nr();
    let held = with(ctx, |open| {
        open.dialog = Some(frame);
        on_top.then(|| open.held.take()).flatten()
    });
    let behind = swap(ctx, held.unwrap_or_default());
    let out = add();
    swap(ctx, behind);
    out
}

/// Whether Esc was pressed for the window drawn on `layer`: it is the top one of those that can close, no menu is open
/// and the user was not typing in a field: there Esc only leaves the field. Call it once in every pass that draws the
/// window, after its content.
pub(crate) fn esc_closes(ctx: &Context, layer: LayerId, menu_was_open: bool) -> bool {
    let (shown, typing) = with(ctx, |open| {
        open.windows.push(layer);
        (open.before.clone(), open.typing)
    });
    let top = ctx.memory(|m| m.layer_ids().filter(|l| shown.contains(l)).last());
    top == Some(layer) && !menu_was_open && !typing && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
}
