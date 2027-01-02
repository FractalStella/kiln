//! Something new in a module: a document, an example, or a part of a document. The module can ask the user about it first.
use crate::module::{Answer, Kind, Loaded, New, Request};
use crate::views::Where;
use crate::window::KilnWindow;
use egui::Context;
use kiln_nodes::id::Id;
use kiln_work::board::Thing;

/// Something new that the user wants.
#[derive(Clone, Copy)]
pub(crate) struct Wanted {
    pub kind: &'static Kind,
    pub new: New,
    /// Where its corner goes on the board of the project, and in which group there.
    pub at: Option<([i32; 2], Option<Id>)>,
    /// The window it was asked for in.
    pub place: Where,
}

impl KilnWindow {
    /// Begins something new in a module of the open project: at once, or when the user said what the module has to know.
    pub(crate) fn begin(&mut self, wanted: Wanted, ctx: &Context) {
        let Some(open) = &mut self.open else { return };
        if !open.modules.start(wanted.kind, ctx) {
            return;
        }
        self.wanted = None;
        match open.ask(wanted.kind.id, |module, _| module.wants(wanted.new)) {
            Some(true) => {
                self.wanted = Some(wanted);
                ctx.request_repaint();
            }
            Some(false) => self.make(wanted, "", Box::new(()), ctx),
            None => {}
        }
        self.take_asks(ctx, wanted.place);
    }

    /// Begins a part of the document that the user is in.
    pub(crate) fn add_part(&mut self, id: &'static str, ctx: &Context, place: Where) {
        // A file without a project shows one canvas, and the new one would take its place.
        let Some((document, kind)) = self.document_here(place).filter(|_| self.alone().is_none()) else { return };
        if kind.parts.iter().any(|part| part.id == id) {
            self.begin(Wanted { kind, new: New::Part(id, document), at: None, place }, ctx);
        }
    }

    /// The document of the canvas that the user is in, and its kind of module.
    pub(crate) fn document_here(&self, place: Where) -> Option<(Id, &'static Kind)> {
        let canvas = self.views[self.at(place)].board.open().filter(|_| self.shows_canvas(place))?;
        Some((canvas.document, self.open.as_ref()?.kind_of(canvas.document)?))
    }

    /// Lets a module ask about something new, in the window where it was wanted.
    pub(crate) fn ask_wanted(&mut self, ctx: &Context, place: Where) {
        let Some(mut wanted) = self.wanted.take() else { return };
        if !self.views.iter().any(|view| Some(view.id) == wanted.place) {
            wanted.place = None;
        }
        let Some(open) = &mut self.open else { return };
        if wanted.place != place {
            self.wanted = Some(wanted);
            return;
        }
        match open.ask(wanted.kind.id, |module, kiln| module.asks(ctx, wanted.new, kiln)) {
            Some(Answer::Waits) => self.wanted = Some(wanted),
            Some(Answer::Yes { name, form }) => self.make(wanted, &name, form, ctx),
            Some(Answer::No) | None => {}
        }
        self.take_asks(ctx, place);
    }

    /// Makes it, and goes there.
    fn make(&mut self, Wanted { kind, new, at, place }: Wanted, name: &str, form: Loaded, ctx: &Context) {
        self.run(Request::Canvas, ctx, place);
        let Some(open) = &mut self.open else { return };
        match new {
            New::Document | New::Example => {
                let id = open.new_document(kind, at, new == New::Example, (name, form), ctx);
                self.enter_document(id, place, at.is_none());
            }
            New::Part(id, document) => {
                let Some(part) = kind.parts.iter().find(|part| part.id == id) else { return };
                if let Some(canvas) = open.new_part(document, part, at.map(|(at, _)| at), form) {
                    self.go_to(Thing::Item(canvas), place);
                }
            }
        }
    }
}
