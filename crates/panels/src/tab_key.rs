//! The Tab key, which hides the panels of every module and shows them again. It is decided when a frame begins: later the
//! first control that is drawn would have taken the key.
use egui::{Context, Event, FocusDirection, Id, Key, Ui, ViewportId};
use kiln_controls::keyboard;

/// Marks what is kept in egui's memory: whether the panels are hidden.
#[derive(Clone, Copy, Default)]
struct Hidden(bool);

/// The panels drawn last: the key is for them.
#[derive(Default)]
struct TabKey {
    window: ViewportId,
    pass: u64,
    /// Whether the module of these panels uses the key itself.
    is_taken: bool,
}

impl egui::Plugin for TabKey {
    fn debug_name(&self) -> &'static str {
        "kiln_tab_key"
    }

    fn on_begin_pass(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx();
        // In a frame without panels, Tab only goes from control to control.
        if self.is_taken || ctx.viewport_id() != self.window || self.pass + 1 < ctx.cumulative_pass_nr() {
            return;
        }
        let free = ctx.memory(|memory| memory.focused().is_none() && memory.top_modal_layer().is_none());
        // For egui, Tab with Shift is Tab too.
        let with_shift = |event: &Event| matches!(event, Event::Key { key: Key::Tab, pressed: true, modifiers, .. } if modifiers.shift);
        let shift = ctx.input(|i| i.events.iter().any(with_shift));
        if !free || !keyboard::pressed(ctx, Key::Tab) {
            return;
        }
        // egui moves the keyboard with the same key: to the first control with Shift, else nowhere.
        let to = if shift { FocusDirection::Next } else { FocusDirection::None };
        ctx.memory_mut(|memory| memory.move_focus(to));
        if !shift {
            hide(ctx, !hidden(ctx));
        }
    }
}

/// Says that panels are drawn now, and whether their module uses Tab itself. The answer says whether they are hidden.
pub(crate) fn drawn(ctx: &Context, is_taken: bool) -> bool {
    let plugin = ctx.plugin_or_default::<TabKey>();
    *plugin.lock() = TabKey { window: ctx.viewport_id(), pass: ctx.cumulative_pass_nr(), is_taken };
    are_hidden(ctx)
}

/// Whether the Tab key hid the panels.
fn hidden(ctx: &Context) -> bool {
    ctx.data(|data| data.get_temp::<Hidden>(Id::NULL)).unwrap_or_default().0
}

/// Whether the Tab key hid the panels, in every module but those that use the key themselves.
pub fn are_hidden(ctx: &Context) -> bool {
    hidden(ctx) && !ctx.plugin_or_default::<TabKey>().lock().is_taken
}

/// Hides the panels of every module, or shows them again.
pub fn hide(ctx: &Context, hidden: bool) {
    ctx.data_mut(|data| data.insert_temp(Id::NULL, Hidden(hidden)));
}
