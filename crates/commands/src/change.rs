//! The page of the settings where the user gives actions other keys: click the keys of an action, then press the new ones.
use crate::action::{Action, ActionList};
use crate::fixed;
use crate::help::{self, Chapter};
use crate::keys::{self, Keys, shown, shown_all};
use egui::{Align, Context, Event, Key, KeyboardShortcut, Label, Layout, Modifiers, RichText, Sense, Ui, vec2};
use kiln_controls::{Button, Field, Tick, by_hand, message, tip};
use kiln_look::colours::*;
use kiln_look::sizes::{CONTROL, ROW, gap};
use kiln_look::states::{self, State};
use kiln_look::{Icon, keys as caps};
use std::io::Result;

const SEARCH_W: f32 = 260.0;
/// The keys of an action. More than fit take room from its name.
const KEYS: f32 = 150.0;
/// The ticks and the buttons after the keys, so that all keys stand in one column.
const TOOLS: f32 = 240.0;
/// What stands in the keys while new ones are awaited.
const WAITS: &str = "Press keys, Esc cancels";

/// The page.
#[derive(Clone, Debug, Default)]
pub struct ChangeKeys {
    /// The module whose keys are listed; None for all.
    module: Option<&'static str>,
    typed: String,
    /// The list and the action that new keys are awaited for.
    waits: Option<(&'static str, &'static str)>,
    /// Why the last keys were not taken.
    refused: Option<String>,
}

impl ChangeKeys {
    /// Opened on the keys of a module, or on all.
    pub fn of(module: Option<&'static str>) -> Self {
        ChangeKeys { module, ..Self::default() }
    }

    /// Draws the page.
    pub fn show(&mut self, ui: &mut Ui, modules: &[Chapter]) {
        let keys = Keys::of(ui.ctx());
        let with_keys: Vec<Chapter> = modules.iter().filter(|m| !m.lists.is_empty()).cloned().collect();
        self.listen(ui.ctx(), &keys, &with_keys);
        let before = self.module;
        let lists: Vec<&'static ActionList> =
            with_keys.iter().filter(|m| before.is_none_or(|id| id == m.id)).flat_map(|m| m.lists.iter().copied()).collect();
        ui.horizontal_wrapped(|ui| {
            Field::search(&mut self.typed, "Find an action or a key").width(SEARCH_W.min(ui.available_width())).show(ui);
            if help::pick_module(ui, &mut self.module, &with_keys) {
                self.waits = None;
            }
            let any = lists.iter().any(|list| keys.any_changed(list));
            let back = Button::icon(Icon::Reset, "Put back all of these keys").on_if(any).why_off("None was changed");
            if back.show(ui).clicked() {
                self.waits = None;
                self.keep(keys.put_all_back(lists.iter().copied()));
            }
        });
        if let Some(why) = &self.refused {
            message::note(ui, WARNING, why);
        }
        let typed = self.typed.trim().to_lowercase();
        let several = lists.len() > 1;
        let mut any = false;
        for list in lists {
            let rows: Vec<_> = help::rows(list, &keys, &typed).filter(|(_, action)| action.takes_keys()).collect();
            any |= !rows.is_empty();
            help::groups(ui, list, several, rows.into_iter(), |ui, action| self.row(ui, &keys, list, action));
        }
        if !any {
            message::empty_note(ui, Icon::Search, "Nothing found", "Try another word, or pick All modules.");
        }
    }

    /// Takes the keys that were pressed for the action that waits.
    fn listen(&mut self, ctx: &Context, keys: &Keys, modules: &[Chapter]) {
        let Some((list, id)) = self.waits else { return };
        let known = modules.iter().flat_map(|m| m.lists.iter()).find(|l| l.id == list);
        let Some(action) = known.and_then(|list| list.actions().find(|action| action.id == id)) else {
            self.waits = None;
            return;
        };
        keys::record(ctx);
        let pressed = ctx.input_mut(|i| {
            let at = i.events.iter().position(|e| matches!(e, Event::Key { pressed: true, repeat: false, .. }))?;
            match i.events.remove(at) {
                Event::Key { key, modifiers, .. } => Some(KeyboardShortcut::new(modifiers, key)),
                _ => None,
            }
        });
        let Some(mut pressed) = pressed else { return };
        self.waits = None;
        if pressed.logical_key == Key::Escape {
            return;
        }
        if action.held {
            pressed.modifiers = Modifiers::NONE;
        }
        self.give(keys, list, action, pressed);
    }

    /// Gives an action these keys, unless they are Kiln's own.
    fn give(&mut self, keys: &Keys, list: &str, action: &Action, new: KeyboardShortcut) {
        match fixed::of(&new) {
            Some(fixed) => self.refused = Some(format!("{} is “{}” in all of Kiln. Choose other keys.", shown(&new), fixed.name())),
            None => self.keep(keys.give(list, action, Some(new))),
        }
    }

    /// Says when a choice could not be saved.
    fn keep(&mut self, saved: Result<()>) {
        self.refused = saved.err().map(|why| format!("The keys could not be saved: {why}"));
    }

    /// An action: its name, its keys, and what changes them.
    fn row(&mut self, ui: &mut Ui, keys: &Keys, list: &'static ActionList, action: &'static Action) {
        let own = shown_all(&keys.all(list.id, action));
        let width = KEYS.max(caps::width(ui.painter(), &own) + 2.0 * gap::M);
        let name = |ui: &mut Ui, room: f32| {
            ui.allocate_ui_with_layout(vec2(room, ROW), Layout::left_to_right(Align::Center), |ui| {
                ui.set_min_width(room);
                ui.add(Label::new(RichText::new(action.name).color(TEXT)).truncate());
            });
        };
        let room = ui.available_width() - width - TOOLS - 2.0 * ui.spacing().item_spacing.x;
        if room >= KEYS {
            ui.horizontal(|ui| {
                name(ui, room);
                self.keys(ui, keys, list, action, &own, width);
            });
        } else {
            name(ui, ui.available_width());
            ui.horizontal_wrapped(|ui| self.keys(ui, keys, list, action, &own, width));
        }
    }

    fn keys(&mut self, ui: &mut Ui, keys: &Keys, list: &'static ActionList, action: &'static Action, own: &str, width: f32) {
        let this = Some((list.id, action.id));
        let waits = self.waits == this;
        let resp = by_hand::area_chosen(ui, vec2(width, CONTROL), Sense::click(), &format!("Keys of {}", action.name), waits);
        states::control(ui.painter(), resp.rect, State::of(&resp, waits));
        states::focus_ring(ui, &resp);
        if waits {
            let font = egui::TextStyle::Small.resolve(ui.style());
            ui.painter().text(resp.rect.center(), egui::Align2::CENTER_CENTER, WAITS, font, TEXT);
        } else {
            caps::draw(ui.painter(), resp.rect.right_center() - vec2(gap::M, 0.0), own, TEXT_SECONDARY);
        }
        let about = if waits { "Press the keys for this action" } else { "Click, then press the new keys" };
        if tip::titled(resp, action.name, about).clicked() {
            self.waits = if waits { None } else { this };
            self.refused = None;
        }
        let first = keys.all(list.id, action).first().copied();
        // So that keys such as Alt+Tab, which the system takes, can be told without pressing them.
        if let Some(now) = first.filter(|_| !action.held) {
            let m = now.modifiers;
            let mut ticks = [m.command || m.ctrl, m.alt, m.shift];
            let mut changed = false;
            for (on, name) in ticks.iter_mut().zip(["Ctrl", "Alt", "Shift"]) {
                changed |= Tick::new(on, name).tip(format!("Hold {name} with the key")).show(ui).changed();
            }
            if changed {
                let [command, alt, shift] = ticks;
                let modifiers = Modifiers { alt, shift, command, ..Modifiers::NONE };
                self.give(keys, list.id, action, KeyboardShortcut::new(modifiers, now.logical_key));
            }
        }
        let remove = Button::icon(Icon::Delete, "Remove the keys").on_if(first.is_some()).why_off("It has none");
        if remove.show(ui).clicked() {
            self.keep(keys.give(list.id, action, None));
        }
        let back =
            Button::icon(Icon::Reset, "Put back its own keys").on_if(keys.is_changed(list.id, action)).why_off("They were not changed");
        if back.show(ui).clicked() {
            self.keep(keys.put_back(list.id, action));
        }
        let clashes: Vec<&str> =
            keys.all(list.id, action).iter().flat_map(|own| keys.clashes(list, action, own)).map(|other| other.name).collect();
        if !clashes.is_empty() {
            let (rect, resp) = ui.allocate_exact_size(vec2(ROW, CONTROL), Sense::hover());
            Icon::Warning.draw(ui.painter(), rect.center(), WARNING);
            tip::titled(resp, "The same keys", &format!("They also run: {}", clashes.join(", ")));
        }
    }
}
