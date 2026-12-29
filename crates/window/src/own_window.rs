//! A module in a window of its own: the same code draws it, under a short bar.
use crate::keys::Where;
use crate::module::Request;
use crate::open::OpenId;
use crate::window::{KilnWindow, LEAST};
use egui::{Context, Id, Rect, UiBuilder, ViewportBuilder, ViewportId};
use kiln_look::colours::BACKGROUND;
use kiln_look::see_through;
use kiln_look::sizes::TOP_BAR;

/// The size of one that was never open before.
const SIZE: [f32; 2] = [1200.0, 800.0];

/// The window of an open file.
pub(crate) fn viewport(id: OpenId) -> ViewportId {
    ViewportId(Id::unique(("kiln_own_window", id)))
}

impl KilnWindow {
    /// Gives an open file a window of its own.
    pub(crate) fn move_out(&mut self, id: OpenId) {
        if let Some(opened) = self.open.get_mut(id) {
            opened.away = true;
        }
    }

    /// Closes its window and shows it in Kiln's.
    pub(crate) fn move_back(&mut self, id: OpenId) {
        if let Some(opened) = self.open.get_mut(id) {
            opened.away = false;
            self.open.show(Some(id));
        }
    }

    /// Draws every module that has a window of its own.
    pub(crate) fn own_windows(&mut self, ctx: &Context) {
        let away: Vec<_> =
            self.open.all().iter().filter(|opened| opened.away).map(|opened| (opened.id, opened.kind, opened.name())).collect();
        for (id, kind, name) in away {
            let size = self.remembered.sizes.get(kind.id).copied().unwrap_or(SIZE);
            let builder = ViewportBuilder::default()
                .with_title(format!("{name} - {}", self.program.name()))
                .with_inner_size(size)
                .with_min_inner_size(LEAST);
            ctx.show_viewport_immediate(viewport(id), builder, |ui, _| {
                let ctx = ui.ctx().clone();
                let place: Where = Some(id);
                self.dropped(&ctx, place);
                self.keys(&ctx, place);
                let (bar, below) = ui.max_rect().split_top_bottom_at_y(ui.max_rect().top() + TOP_BAR);
                self.own_bar(ui, bar, id);
                let mut inside = ui.new_child(UiBuilder::new().max_rect(below).id_salt("kiln_content"));
                inside.set_clip_rect(below);
                inside.painter().rect_filled(below, 0.0, see_through::fill(&ctx, BACKGROUND));
                self.show_module(&mut inside, below, id);
                self.over(&ctx, place);
                self.note_size(&ctx, kind.id);
                if ctx.input(|i| i.viewport().close_requested()) {
                    self.run(Request::OwnWindow, &ctx, place);
                }
            });
        }
    }

    /// Remembers how large the user made a window. Not while it fills the screen.
    fn note_size(&mut self, ctx: &Context, kind: &str) {
        let (inner, fills) = ctx.input(|i| {
            let view = i.viewport();
            (view.inner_rect, view.fullscreen == Some(true) || view.maximized == Some(true) || view.minimized == Some(true))
        });
        let size = inner.map(|rect: Rect| rect.size().round()).filter(|size| !fills && size.x >= LEAST.x && size.y >= LEAST.y);
        if let Some(size) = size {
            self.remembered.sizes.insert(kind.into(), size.into());
        }
    }
}
