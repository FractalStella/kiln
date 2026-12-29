//! The page of the settings where the user gives actions other keys: click the keys of an action, then press the new ones.
use crate::action::{Action, ActionList};
use crate::fixed;
use crate::help::{self, Chapter};
use crate::keys::{self, Keys, shown, shown_all};
use egui::{Align, Context, Event, Id, Key, KeyboardShortcut, Label, Layout, Modifiers, Rect, RichText, Sense, Ui, vec2};
use kiln_controls::dialog::{self, Answer};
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
    /// The list and the action whose last change did not work, and why.
    refused: Option<(&'static str, &'static str, String)>,
    /// Why putting all back did not work.
    failed: Option<String>,
    /// All keys that show are about to be put back: the question is open.
    asks: bool,
    /// The frame it was drawn in last.
    drawn: u64,
}

/// What the keys field of the row that waits covered in the last frame.
fn waiting_place() -> Id {
    Id::unique("kiln_keys_waiting_place")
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
        let frame = ui.ctx().cumulative_frame_nr();
        // The user went elsewhere: to another page, or to something else on this one.
        let place = ui.data(|d| d.get_temp::<Rect>(waiting_place()));
        let beside = ui.input(|i| i.pointer.any_pressed() && !i.pointer.interact_pos().zip(place).is_some_and(|(at, r)| r.contains(at)));
        if std::mem::replace(&mut self.drawn, frame) + 1 < frame || beside {
            self.waits = None;
        }
        self.listen(ui.ctx(), &keys, &with_keys);
        let before = self.module;
        let lists: Vec<&'static ActionList> =
            with_keys.iter().filter(|m| before.is_none_or(|id| id == m.id)).flat_map(|m| m.lists.iter().copied()).collect();
        let whose = with_keys.iter().find(|m| before == Some(m.id)).map_or("all modules", |m| m.title);
        ui.horizontal_wrapped(|ui| {
            Field::search(&mut self.typed, "Find an action or a key").width(SEARCH_W.min(ui.available_width())).show(ui);
            if help::pick_module(ui, &mut self.module, &with_keys) {
                self.waits = None;
            }
            let any = lists.iter().any(|list| keys.any_changed(list));
            let back = Button::icon(Icon::Reset, format!("Put back all keys of {whose}")).on_if(any).why_off("None was changed");
            if back.show(ui).clicked() {
                (self.waits, self.asks) = (None, true);
            }
        });
        if self.asks {
            let question = format!("Every key you gave to an action of {whose} goes back to the one it had.");
            match dialog::confirm(ui.ctx(), "Put back all keys", &question, Icon::Reset, "Put back") {
                Answer::Waiting => {}
                answer => {
                    self.asks = false;
                    if answer == Answer::Main {
                        self.failed =
                            keys.put_all_back(lists.iter().copied()).err().map(|why| format!("The keys could not be saved: {why}"));
                    }
                }
            }
        }
        if let Some(why) = &self.failed {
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
            message::empty_note(ui, Icon::Search, "Nothing found", help::try_else(self.module));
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
    fn give(&mut self, keys: &Keys, list: &'static str, action: &Action, new: KeyboardShortcut) {
        match fixed::of(&new) {
            Some(fixed) => self.refused = Some((list, action.id, format!("{} is “{}” in all of Kiln", shown(&new), fixed.name()))),
            None => self.keep(list, action, keys.give(list, action, Some(new))),
        }
    }

    /// Says when a choice could not be saved.
    fn keep(&mut self, list: &'static str, action: &Action, saved: Result<()>) {
        self.refused = saved.err().map(|why| (list, action.id, format!("Not saved: {why}")));
    }

    /// An action: its name, its keys, and what changes them.
    fn row(&mut self, ui: &mut Ui, keys: &Keys, list: &'static ActionList, action: &'static Action) {
        let own = shown_all(&keys.all(list.id, action));
        let width = KEYS.max(caps::width(ui.painter(), &own) + 2.0 * gap::M);
        // Beside the name, where there is always room: a line of its own would move the rows.
        let why = self.refused.as_ref().filter(|(l, a, _)| (*l, *a) == (list.id, action.id)).map(|(.., why)| why.clone());
        let name = |ui: &mut Ui, room: f32| {
            ui.allocate_ui_with_layout(vec2(room, ROW), Layout::left_to_right(Align::Center), |ui| {
                ui.set_min_width(room);
                ui.add(Label::new(RichText::new(action.name).color(TEXT)).truncate());
                if let Some(why) = &why {
                    ui.add(Label::new(RichText::new(why).color(WARNING)).truncate());
                }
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
            ui.data_mut(|d| d.insert_temp(waiting_place(), resp.rect));
            let font = egui::TextStyle::Small.resolve(ui.style());
            ui.painter().text(resp.rect.center(), egui::Align2::CENTER_CENTER, WAITS, font, TEXT);
        } else if own.is_empty() {
            let font = egui::TextStyle::Small.resolve(ui.style());
            ui.painter().text(resp.rect.right_center() - vec2(gap::M, 0.0), egui::Align2::RIGHT_CENTER, "None", font, TEXT_MUTED);
        } else {
            caps::draw(ui.painter(), resp.rect.right_center() - vec2(gap::M, 0.0), own, TEXT_SECONDARY);
        }
        let about = if waits { "Press the keys for this action" } else { "Click, then press the new keys" };
        if tip::titled(resp, action.name, about).clicked() {
            self.waits = if waits { None } else { this };
            self.refused = None;
        }
        let all = keys.all(list.id, action);
        // So that keys such as Alt+Tab, which the system takes, can be told without pressing them.
        let why_off = match all[..] {
            _ if action.held => "It runs while its key is down, whatever else is held",
            [_] => "",
            [] => "Give it a key first",
            _ => "It has several: press new keys instead",
        };
        let m = all.first().map(|now| now.modifiers).unwrap_or_default();
        let mut ticks = [m.command || m.ctrl, m.alt, m.shift];
        if !why_off.is_empty() {
            ticks = [false; 3];
        }
        let mut changed = false;
        for (on, name) in ticks.iter_mut().zip(["Ctrl", "Alt", "Shift"]) {
            let tick = Tick::new(on, name).tip(format!("Hold {name} with the key"));
            changed |= tick.on_if(why_off.is_empty()).why_off(why_off).show(ui).changed();
        }
        if let (true, [now]) = (changed, &all[..]) {
            let [command, alt, shift] = ticks;
            let modifiers = Modifiers { alt, shift, command, ..Modifiers::NONE };
            self.give(keys, list.id, action, KeyboardShortcut::new(modifiers, now.logical_key));
        }
        let remove = Button::icon(Icon::Delete, "Remove the keys").on_if(!all.is_empty()).why_off("It has none");
        if remove.show(ui).clicked() {
            self.keep(list.id, action, keys.give(list.id, action, None));
        }
        let back =
            Button::icon(Icon::Reset, "Put back its own keys").on_if(keys.is_changed(list.id, action)).why_off("They were not changed");
        if back.show(ui).clicked() {
            self.keep(list.id, action, keys.put_back(list.id, action));
        }
        let clashes: Vec<&str> = all.iter().flat_map(|own| keys.clashes(list, action, own)).map(|other| other.name).collect();
        if !clashes.is_empty() {
            let (rect, resp) = ui.allocate_exact_size(vec2(ROW, CONTROL), Sense::hover());
            Icon::Warning.draw(ui.painter(), rect.center(), WARNING);
            tip::titled(resp, "The same keys", &format!("They also run: {}", clashes.join(", ")));
        }
    }
}
