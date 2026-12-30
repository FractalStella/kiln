//! The modules on Home: the pinned ones, the others, and those that the user hid.
use crate::arranged::PINS;
use crate::home::{Home, heading};
use crate::tile::{Tile, free, grid};
use egui::{Context, CursorIcon, Id, Key, LayerId, Modifiers, Order, PointerButton, Rect, Response, RichText, Ui, vec2};
use kiln_base::text::count;
use kiln_controls::menu::{self, Item};
use kiln_controls::section::Fold;
use kiln_controls::{Button, keyboard, tip};
use kiln_look::colours::TEXT_MUTED;
use kiln_look::sizes::gap;
use kiln_look::{Icon, State};
use kiln_window::{Kind, Request, Requests};
use std::path::PathBuf;

/// The least width of a pinned module and of the others.
const PINNED: f32 = 150.0;
const OTHER: f32 = 140.0;
/// The most modules in one row.
const ACROSS: usize = 7;
/// How many recent files the menu of a module shows.
const FILES: usize = 6;
/// The keys of the pinned modules, with Ctrl.
const KEYS: [Key; PINS] = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6];

impl Home {
    pub(crate) fn modules(&mut self, ui: &mut Ui, kinds: &[&'static Kind], kiln: &mut Requests) {
        let arranged = self.arranged();
        let pins = arranged.pinned(kinds);
        let (hidden, there): (Vec<_>, Vec<_>) = kinds.iter().copied().partition(|kind| arranged.is_hidden(kind.id));
        let others: Vec<_> = there.iter().copied().filter(|kind| pins.iter().all(|pin| pin.id != kind.id)).collect();
        pins_by_key(ui.ctx(), &pins, kiln);
        // With the keyboard nowhere, the arrow down goes to the first module. The arrows go on from there.
        let mut goes_in = ui.memory(|m| m.focused().is_none()) && keyboard::pressed(ui.ctx(), Key::ArrowDown);
        let mut goes_to = |resp: &Response| {
            if std::mem::take(&mut goes_in) {
                resp.request_focus();
            }
        };
        let mut lands = None;
        let has_pins = arranged.has_row(kinds);
        if has_pins {
            heading(ui, "Pinned");
            let places = grid(ui, (pins.len() + 1).min(PINS), PINNED, PINS);
            let pointer = ui.input(|i| i.pointer.interact_pos()).filter(|_| self.dragged.is_some());
            for (i, rect) in places.into_iter().enumerate() {
                let is_over = pointer.is_some_and(|at| rect.contains(at));
                if is_over {
                    lands = Some(i);
                }
                match pins.get(i) {
                    Some(kind) => goes_to(&self.module(ui, rect, kind, Some(i), is_over, kinds, kiln)),
                    None => free(ui.painter(), rect, is_over),
                }
            }
            ui.add_space(gap::L);
        }
        if !others.is_empty() {
            heading(ui, if has_pins { "More modules" } else { "Modules" });
            for (kind, rect) in others.iter().zip(grid(ui, others.len(), OTHER, ACROSS)) {
                goes_to(&self.module(ui, rect, kind, None, false, kinds, kiln));
            }
            ui.add_space(gap::L);
        }
        if there.is_empty() {
            ui.label(RichText::new("Every module is hidden. Open the list below to put one back").color(TEXT_MUTED));
            ui.add_space(gap::M);
        }
        if !hidden.is_empty() {
            Fold::new(format!("Hidden modules ({})", hidden.len())).id("kiln_home_hidden").plain().show(ui, |ui| {
                ui.label(RichText::new("A click puts a module back on Home").color(TEXT_MUTED));
                ui.horizontal_wrapped(|ui| {
                    for kind in hidden {
                        if Button::new(kind.name).with_icon(kind.icon).tip("Puts it back on Home").show(ui).clicked() {
                            self.arrange(kiln, |arranged| arranged.show(kind.id));
                        }
                    }
                });
            });
            ui.add_space(gap::L);
        }
        self.drag(ui.ctx(), kinds, lands, kiln);
    }

    /// Draws one module and does what a click on it or its menu asks. `pin`: its place among the pinned ones.
    #[expect(clippy::too_many_arguments, reason = "each says one thing about the tile")]
    fn module(
        &mut self,
        ui: &Ui,
        rect: Rect,
        kind: &'static Kind,
        pin: Option<usize>,
        is_over: bool,
        kinds: &[&'static Kind],
        kiln: &mut Requests,
    ) -> Response {
        let about = self.about(kind, kiln);
        let number = pin.map_or(String::new(), |i| (i + 1).to_string());
        let keys = pin.map_or(String::new(), |_| format!("Ctrl+{number}"));
        let tile = Tile { kind, name: kind.name, about: about.as_deref(), keys: &number };
        let resp = tile.show(ui, rect, ui.scope_id().with(("module", kind.id)));
        if is_over && self.dragged != Some(kind.id) {
            kiln_look::states::tile_edge(ui.painter(), rect, State::Selected);
        }
        if resp.clicked() {
            kiln.ask(Request::Show(kind.id));
        }
        if resp.drag_started_by(PointerButton::Primary) && self.arranged().has_row(kinds) {
            self.dragged = Some(kind.id);
        }
        menu::right_click(&resp, |ui| {
            if Item::new("Open").icon(kind.icon).keys(&*keys).show(ui).clicked() {
                kiln.ask(Request::Show(kind.id));
            }
            if let Some(place) = pin {
                let last = self.arranged().pinned(kinds).len() - 1;
                for (name, icon, to, why) in [
                    ("Move left", Icon::Left, place.checked_sub(1), "It is the first one"),
                    ("Move right", Icon::Right, (place < last).then_some(place + 1), "It is the last one"),
                ] {
                    if Item::new(name).icon(icon).on_if(to.is_some()).why_off(why).show(ui).clicked() {
                        self.arrange(kiln, |arranged| arranged.pin(kind.id, to.unwrap_or(place), kinds));
                    }
                }
                if Item::new("Unpin").icon(Icon::Unpin).show(ui).clicked() {
                    self.arrange(kiln, |arranged| arranged.unpin(kind.id, kinds));
                }
            } else {
                let has_room = self.arranged().pinned(kinds).len() < PINS;
                let why = "All six places are taken. Drag it onto one of them to take its place";
                if Item::new("Pin").icon(Icon::Pin).on_if(has_room).why_off(why).show(ui).clicked() {
                    self.arrange(kiln, |arranged| arranged.pin(kind.id, PINS, kinds));
                }
            }
            if Item::new("Hide from Home")
                .icon(Icon::EyeOff)
                .tip("It stays in the search and in a list below the modules")
                .show(ui)
                .clicked()
            {
                self.arrange(kiln, |arranged| arranged.hide(kind.id, kinds));
            }
            let recent: Vec<PathBuf> = kiln.recent.iter().filter(|file| kind.opens(file)).take(FILES).cloned().collect();
            if !recent.is_empty() {
                ui.separator();
            }
            for file in recent {
                let name = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                if Item::new(name).icon(Icon::History).tip(file.display().to_string()).show(ui).clicked() {
                    kiln.ask(Request::Open(file));
                }
            }
        });
        resp.on_hover_ui(|ui| tip::card(ui, kind.name, &keys, kind.about, ""))
    }

    /// The line under the name of a module: how many files it has in the project. None for one that can have none.
    fn about(&self, kind: &Kind, kiln: &Requests) -> Option<String> {
        kiln.project?;
        kind.files?;
        let Some(files) = &self.files else { return Some(String::new()) };
        Some(files.counts.get(kind.id).map_or("Not used yet".into(), |n| count(*n, "file")))
    }

    /// Draws the module that is dragged under the pointer, and pins it where it is let go.
    fn drag(&mut self, ctx: &Context, kinds: &[&'static Kind], lands: Option<usize>, kiln: &mut Requests) {
        let Some(kind) = self.dragged.and_then(|id| kinds.iter().copied().find(|kind| kind.id == id)) else { return };
        let (is_down, at) = ctx.input(|i| (i.pointer.primary_down(), i.pointer.interact_pos()));
        if !is_down || keyboard::pressed(ctx, Key::Escape) {
            self.dragged = None;
            if let Some(place) = lands.filter(|_| !is_down) {
                self.arrange(kiln, |arranged| arranged.pin(kind.id, place, kinds));
            }
            return;
        }
        if let Some(at) = at {
            let p = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::unique("kiln_home_drag")));
            let rect = Rect::from_min_size(at + vec2(gap::M, gap::M), vec2(PINNED, crate::tile::HIGH));
            Tile { kind, name: kind.name, about: None, keys: "" }.draw(&p, rect, State::Pressed);
            ctx.set_cursor_icon(CursorIcon::Grabbing);
        }
    }
}

/// Opens a pinned module with Ctrl and its number.
fn pins_by_key(ctx: &Context, pins: &[&'static Kind], kiln: &mut Requests) {
    if keyboard::is_taken(ctx) || ctx.memory(|m| m.top_modal_layer().is_some()) {
        return;
    }
    for (kind, key) in pins.iter().zip(KEYS) {
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, key)) {
            kiln.ask(Request::Show(kind.id));
        }
    }
}
