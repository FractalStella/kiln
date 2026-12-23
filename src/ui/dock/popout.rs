//! A small card opened from a button that can be kept (docs/design.md, Popup): brush settings, a colour, a checker.
//! It hangs under its button and closes on Esc, on a press outside it and on a second click. Its pin, or a drag of its
//! header, turns it into a panel of the module's dock tree at that very place, and from there the dock host moves,
//! docks, folds and keeps it like any other panel. The button then closes it, or brings it back in view when it is
//! folded or behind another tab. A pinned panel stays on Esc: it is there to be kept.
//!
//! The panel is one of the module's `Host::panels`, and its `Content::body` draws the same rows, through `scrolled`.
//! Call `button` where the button is drawn, then `show` in the same frame.
use super::host::{self, Host};
use super::tree::{Drop, Tree};
use super::{PanelSpec, Parts};
use crate::theme::size;
use eframe::egui::{self, Margin, Rect, Sense, UiBuilder, vec2};

pub struct Popout<'a> {
    pub host: &'a Host<'a>,
    /// Its id in the host's panels.
    pub panel: &'a str,
    /// The card's width, and the panel's when it is pinned.
    pub width: f32,
}

/// The card a module has open: one at a time, as with menus.
#[derive(Clone, Debug, PartialEq)]
struct Card {
    panel: String,
    /// The button it hangs under.
    anchor: Rect,
    /// The pass the button was last drawn in: the card closes with it (another tool, another mode).
    seen: u64,
}

fn open_id(module: &str) -> egui::Id {
    egui::Id::unique(("popout_open", module))
}

impl Popout<'_> {
    fn card(&self, ctx: &egui::Context) -> Option<Card> {
        ctx.data(|d| d.get_temp::<Card>(open_id(self.host.module))).filter(|c| c.panel == self.panel)
    }

    fn close_card(&self, ctx: &egui::Context) {
        ctx.data_mut(|d| d.remove::<Card>(open_id(self.host.module)));
    }

    /// Whether it is open, as a card or as a panel: its button is lit then.
    pub fn is_open(&self, ctx: &egui::Context, default: impl FnOnce() -> Tree) -> bool {
        self.card(ctx).is_some() || self.host.load(ctx, default).shown(self.panel)
    }

    /// Wires the button `r` to it. `default` is the module's own dock tree, as for `Host::show`.
    pub fn button(&self, r: &egui::Response, default: impl Fn() -> Tree) {
        let ctx = &r.ctx;
        let mut open = self.card(ctx).is_some();
        if r.clicked() {
            let mut tree = self.host.load(ctx, &default);
            if open {
                self.close_card(ctx);
                open = false;
            } else if !tree.shown(self.panel) {
                open = true;
            } else if host::drawn(ctx, self.host.module, self.panel) {
                tree.hide(self.panel);
                host::write(ctx, self.host.module, &tree);
            } else {
                self.host.front(ctx, &default, self.panel);
            }
        }
        if open {
            // Read before data_mut: the context is locked inside it.
            let card = Card { panel: self.panel.to_string(), anchor: r.rect, seen: ctx.cumulative_pass_nr() };
            ctx.data_mut(|d| d.insert_temp(open_id(self.host.module), card));
        }
    }

    /// Draws the card while it is open; once pinned, the host draws `Content::body` instead.
    pub fn show(&self, ctx: &egui::Context, default: impl FnOnce() -> Tree, body: impl FnOnce(&mut egui::Ui)) {
        let Some(card) = self.card(ctx) else { return };
        let mut tree = self.host.load(ctx, default);
        // Its button went, or a saved layout that has the panel was picked meanwhile.
        if card.seen != ctx.cumulative_pass_nr() || tree.shown(self.panel) {
            self.close_card(ctx);
            return;
        }
        let id = format!("{}_popout_{}", self.host.module, self.panel);
        let tabs = [self.host.tab(self.panel)];
        let spec = PanelSpec { id: &id, tabs: &tabs, active: 0, menu: false, fold: true, control_rows: 0, footer: false };
        let width = crate::theme::fit_width(ctx, self.width);
        let (mut pinned, mut dragged) = (false, false);
        let (open, rect) = super::dropped(ctx, &id, card.anchor, width, |ui| {
            let spacing = std::mem::take(&mut ui.spacing_mut().item_spacing);
            let (head, _) = ui.allocate_exact_size(vec2(width, size::HEADER), Sense::hover());
            let mut header = ui.new_child(UiBuilder::new().max_rect(head));
            let out = super::show(&mut header, &spec, Parts { pin: Some(&mut pinned), ..Default::default() }, |_| ());
            dragged = out.drag.is_some_and(|d| d.dragged());
            // The same margins as a docked panel's body, so nothing in it moves when it is pinned.
            let inset = size::INSET as i8;
            let margin = Margin { left: inset, right: inset, top: size::GAP_S as i8, bottom: inset };
            egui::Frame::NONE.inner_margin(margin).show(ui, |ui| {
                ui.spacing_mut().item_spacing = spacing;
                body(ui);
            });
        });
        if pinned || dragged {
            let at = [rect.left(), rect.top(), rect.width(), rect.height()];
            tree.move_panel(self.panel, Drop::Float(at), self.host.column.default);
            host::write(ctx, self.host.module, &tree);
            if dragged {
                host::lift(ctx, self.host.module, self.panel, tree.floats.len() - 1, at);
            }
            ctx.request_repaint();
        }
        if pinned || dragged || !open {
            self.close_card(ctx);
        }
    }
}

/// The body of a pinned pop-out: the card's rows, scrolling when its dock is shorter than they are.
pub fn scrolled(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::ScrollArea::vertical().id_salt("popout").auto_shrink([false, false]).show(ui, add);
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/dock/popout.rs"]
mod tests;
