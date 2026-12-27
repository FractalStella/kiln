//! Settings' "Keys" page: the only place where keys are changed. The F1 window shows the same keys and leads here.
use crate::modules::key_lists;
use crate::suite;
use crate::theme::{self, kit};
use crate::ui::actions::Action;
use crate::ui::key_list::KeyList;
use crate::ui::shortcuts_window::KeyEditor;
use crate::ui::{help, keymap};
use eframe::egui;

const SEARCH_W: f32 = 260.0;

#[derive(Default)]
pub(super) struct Keys {
    /// The module whose keys are listed; None lists all.
    module: Option<&'static str>,
    filter: String,
    editor: KeyEditor,
}

/// A module with keys that can be changed.
struct Listed {
    id: &'static str,
    title: &'static str,
    lists: Vec<&'static KeyList>,
}

fn modules() -> Vec<Listed> {
    suite::MODULES
        .iter()
        .filter(|m| suite::built(m.id))
        .map(|m| Listed { id: m.id, title: m.title, lists: m.tabs.iter().flat_map(|t| key_lists::of(t)).copied().collect() })
        .filter(|m| !m.lists.is_empty())
        .collect()
}

/// Whether the action has keys to change: a gesture of the mouse alone has none.
fn has_keys(action: &Action) -> bool {
    action.mouse.is_none() || action.code_keys().is_some()
}

impl Keys {
    /// Lists the keys of `module` (all for None, or for a module without any).
    pub(super) fn of(&mut self, module: Option<&'static str>) {
        self.module = module.filter(|id| modules().iter().any(|m| m.id == *id));
        self.filter.clear();
        self.stop();
    }

    /// Stops waiting for keys.
    pub(super) fn stop(&mut self) {
        self.editor.stop();
    }

    pub(super) fn ui(&mut self, ui: &mut egui::Ui) {
        let all = modules();
        self.editor.listen(ui.ctx(), &all.iter().flat_map(|m| m.lists.iter().copied()).collect::<Vec<_>>());
        self.bar(ui, &all);
        self.editor.refusal(ui);
        let needle = self.filter.trim().to_lowercase();
        let shown: Vec<&Listed> = all.iter().filter(|m| self.module.is_none_or(|id| id == m.id)).collect();
        let several = shown.iter().map(|m| m.lists.len()).sum::<usize>() > 1;
        let mut any = false;
        for list in shown.iter().flat_map(|m| m.lists.iter().copied()) {
            for (group, actions) in list.groups {
                let rows: Vec<&'static Action> = actions.iter().filter(|a| has_keys(a) && help::fits(list, group, a, &needle)).collect();
                if rows.is_empty() {
                    continue;
                }
                any = true;
                if several {
                    theme::section(ui, &format!("{}: {group}", list.title));
                } else {
                    theme::section(ui, group);
                }
                for action in rows {
                    self.editor.row(ui, list, action);
                }
            }
        }
        if !any {
            theme::empty_note(ui, "search", "Nothing found", "Try another word, or pick All modules.");
        }
    }

    fn bar(&mut self, ui: &mut egui::Ui, all: &[Listed]) {
        ui.horizontal_wrapped(|ui| {
            ui.add(kit::TextEdit::search(&mut self.filter, "Find an action or a key").desired_width(SEARCH_W));
            let before = self.module;
            let name = all.iter().find(|m| Some(m.id) == before).map_or("All modules", |m| m.title);
            kit::ComboBox::from_id_salt("keys_module").selected_text(name).show_ui(ui, |ui| {
                kit::selectable_value(ui, &mut self.module, None, "All modules");
                for m in all {
                    kit::selectable_value(ui, &mut self.module, Some(m.id), m.title);
                }
            });
            if self.module != before {
                self.stop();
            }
            let lists = || all.iter().filter(|m| before.is_none_or(|id| id == m.id)).flat_map(|m| m.lists.iter());
            let changed = lists().any(|l| keymap::any_changed(l.id));
            if theme::icon_btn_if(ui, changed, "reset", &format!("Put back every default key: {name}")).clicked() {
                lists().for_each(|l| keymap::reset_tab(l.id));
                self.stop();
            }
        });
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/settings/tabs/customize/keys/tests.rs"]
mod tests;
