//! The keys: Kiln's own first, then those of the big canvas and of the module. The same in every window.
use crate::module::Request;
use crate::views::Where;
use crate::window::{KilnWindow, Page, Who};
use egui::{Context, Event};
use kiln_commands::search::Search;
use kiln_commands::{Fixed, hear, keys::is_recording};
use kiln_controls::keyboard;

/// What a key does in every window. Undo and Redo are in [`EDITS`]; fullscreen and the size of the
/// interface are heard in `KilnWindow::start`.
const DOES: &[(Fixed, Request)] = &[
    (Fixed::Home, Request::Home),
    (Fixed::Save, Request::Save),
    (Fixed::Open, Request::ChooseFile),
    (Fixed::Close, Request::Close),
    (Fixed::NewView, Request::NewView),
    (Fixed::Settings, Request::Settings),
];
/// A field that is typed in has these for its own text.
const EDITS: &[(Fixed, Request)] = &[(Fixed::Undo, Request::Undo), (Fixed::Redo, Request::Redo)];

impl KilnWindow {
    /// Hears the keys of a window and does what they say.
    pub(crate) fn keys(&mut self, ctx: &Context, place: Where) {
        let here = self.here(place);
        let module = if let Some(Who::Module(id)) = here { Some(id) } else { None };
        let keeps = module.zip(self.open.as_ref()).and_then(|(id, open)| open.modules.peek(id, |module| module.keeps_keys(ctx)));
        if keeps == Some(true) || is_recording(ctx) || self.is_busy(ctx) {
            return;
        }
        // These three close what they opened. Over the page Messages and the search, nothing else is heard.
        if Fixed::Search.pressed(ctx) {
            if self.search.take().is_none() {
                self.run(Request::Search, ctx, place);
            }
            return;
        }
        if Fixed::Messages.pressed(ctx) {
            if !std::mem::take(&mut self.page_of_messages) {
                self.run(Request::Messages, ctx, place);
            }
            return;
        }
        if Fixed::Help.pressed(ctx) {
            if self.help.take().is_none() {
                self.run(Request::Help, ctx, place);
            }
            return;
        }
        if self.over == place && (self.search.is_some() || self.page_of_messages) {
            return;
        }
        if place.is_none()
            && self.page == Page::Home
            && !keyboard::is_taken(ctx)
            && let Some(typed) = typed(ctx)
        {
            self.search = Some(Search::with(typed));
            self.over = place;
            return;
        }
        for (key, request) in DOES {
            if key.pressed(ctx) {
                self.run(request.clone(), ctx, place);
            }
        }
        if !keyboard::is_taken(ctx) {
            for (key, request) in EDITS {
                if key.pressed(ctx) {
                    self.run(request.clone(), ctx, place);
                }
            }
        }
        if Fixed::New.pressed(ctx)
            && let Some(kind) = module.and_then(|id| self.kind(id))
            && kind.files.is_some()
        {
            self.run(Request::New(kind.id), ctx, place);
        }
        if let Some(Who::Screen(id)) = here {
            for action in hear::heard(ctx, self.lists(id)) {
                self.act(Who::Screen(id), action, ctx, place);
            }
        }
        if !self.shows_canvas(place) || self.open.is_none() {
            return;
        }
        // In a canvas a key is first for what is drawn there, and else for the board.
        let board = &self.views[self.at(place)].board;
        let mut all = vec![(Who::Board, board.hears())];
        if let Some(id) = module {
            all.insert(if board.works_in().is_some() { 0 } else { 1 }, (Who::Module(id), self.lists(id)));
        }
        for (who, lists) in all {
            for action in hear::heard_if(ctx, lists, |action| self.now(who, action.id, place).off.is_none()) {
                self.act(who, action, ctx, place);
            }
        }
    }
}

/// Takes what was typed on Home, which begins a search. Not Space or a sign: those can be keys.
fn typed(ctx: &Context) -> Option<String> {
    ctx.input_mut(|i| {
        let text = |event: &Event| if let Event::Text(text) = event { Some(text.clone()) } else { None };
        let typed: String = i.events.iter().filter_map(text).collect();
        let begins = typed.starts_with(char::is_alphanumeric);
        if begins {
            i.events.retain(|event| text(event).is_none());
        }
        begins.then_some(typed)
    })
}
