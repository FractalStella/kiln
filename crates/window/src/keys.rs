//! The keys: Kiln's own first, then those of the module. The same in Kiln's window and in a module's own.
use crate::module::Request;
use crate::open::OpenId;
use crate::window::KilnWindow;
use egui::{Context, Key, Modifiers};
use kiln_commands::{Fixed, hear, keys::is_recording};
use kiln_controls::keyboard;

/// A window: that of this open file, or Kiln's own.
pub(crate) type Where = Option<OpenId>;

/// What a key does in every window. Undo and Redo are in [`EDITS`]; fullscreen is heard in `KilnWindow::start`.
const DOES: &[(Fixed, Request)] = &[
    (Fixed::Save, Request::Save),
    (Fixed::SaveAs, Request::SaveAs),
    (Fixed::Open, Request::ChooseFile),
    (Fixed::Close, Request::Close),
    (Fixed::OwnWindow, Request::OwnWindow),
    (Fixed::Settings, Request::Settings),
];
/// A field that is typed in has these for its own text.
const EDITS: &[(Fixed, Request)] = &[(Fixed::Undo, Request::Undo), (Fixed::Redo, Request::Redo)];

impl KilnWindow {
    /// Hears the keys of a window and does what they say.
    pub(crate) fn keys(&mut self, ctx: &Context, place: Where) {
        let here = place.or_else(|| self.open.shown().filter(|opened| !opened.away).map(|opened| opened.id));
        let keeps = here.and_then(|id| self.open.get(id)).is_some_and(|opened| opened.broke.is_none() && opened.module.keeps_keys(ctx));
        if keeps || is_recording(ctx) || self.is_busy(ctx) {
            return;
        }
        // These three close what they opened. Over the page Messages and the search, nothing else is heard.
        if Fixed::Search.pressed(ctx) {
            if self.search.take().is_none() {
                self.run(Request::Search, ctx, here);
            }
            return;
        }
        if Fixed::Messages.pressed(ctx) {
            if !std::mem::take(&mut self.page_of_messages) {
                self.run(Request::Messages, ctx, here);
            }
            return;
        }
        if Fixed::Help.pressed(ctx) {
            if self.help.take().is_none() {
                self.run(Request::Help, ctx, here);
            }
            return;
        }
        if self.over == place && (self.search.is_some() || self.page_of_messages) {
            return;
        }
        for (key, request) in DOES {
            if key.pressed(ctx) {
                self.run(request.clone(), ctx, here);
            }
        }
        if !keyboard::is_taken(ctx) {
            for (key, request) in EDITS {
                if key.pressed(ctx) {
                    self.run(request.clone(), ctx, here);
                }
            }
        }
        if Fixed::New.pressed(ctx)
            && let Some(kind) = here.and_then(|id| self.open.get(id)).map(|opened| opened.kind)
            && kind.files.is_some()
        {
            self.run(Request::New(kind.id), ctx, here);
        }
        for (key, by) in [(Fixed::NextModule, 1), (Fixed::ModuleBefore, -1)] {
            if key.pressed(ctx) {
                self.next_module(by, ctx);
            }
        }
        let Some(kind) = here.and_then(|id| self.open.get(id)).filter(|opened| Some(opened.id) == here).map(|opened| opened.kind) else {
            return;
        };
        for action in hear::heard(ctx, kind.actions) {
            let Some(id) = here else { return };
            self.ask_module(id, ctx, |module, kiln| {
                if module.now(action.id).off.is_none() {
                    module.run(action, kiln);
                }
            });
        }
    }

    /// Alt+Left leads Home when the module did not use it.
    pub(crate) fn keys_left_over(&mut self, ctx: &Context) {
        if self.open.shown().is_none() || self.is_busy(ctx) || keyboard::is_taken(ctx) || is_recording(ctx) {
            return;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::ALT, Key::ArrowLeft)) {
            self.show_tab(None, ctx);
        }
    }

    /// Shows the open module `by` places further, with Home before the first.
    fn next_module(&mut self, by: i32, ctx: &Context) {
        let open = self.remembered.order.open.clone();
        let at = self.open.shown().and_then(|opened| open.iter().position(|id| id == opened.kind.id)).map_or(0, |at| at as i32 + 1);
        match (at + by).rem_euclid(open.len() as i32 + 1) {
            0 => self.show_tab(None, ctx),
            next => {
                self.show_kind(&open[next as usize - 1], ctx);
            }
        }
    }
}
