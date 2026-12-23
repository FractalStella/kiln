//! The one help window (F1; docs/design.md, Shortcuts): what the keys do, in every module and in the one on screen,
//! searchable and changed in place, then what else there is to know about the module. The shell opens it.
use super::actions::Action;
use super::key_list::KeyList;
use super::keymap;
use super::shortcuts_window::{KeyEditor, fixed_row, mouse_row};
use crate::theme;
use crate::theme::kit;
use crate::ui::window;

pub const TITLE: &str = "Help and shortcuts";

const WIDTH: f32 = 720.0;
const MAX_WIDTH: f32 = 900.0;
const MIN_WIDTH: f32 = 560.0;
/// Room kept between the window and the edges of the screen.
const EDGE: f32 = 32.0;
/// Room taken by the title, the search row and the frame; the list gets the rest of the window.
const LIST_CHROME_H: f32 = 160.0;
const LIST_MIN_H: f32 = 120.0;
const SEARCH_W: f32 = 260.0;

/// The keys that do the same everywhere: what `keymap::RESERVED` calls them, and the name of the row.
const EVERYWHERE: &[(&str, &str)] = &[
    ("the command palette", "Find a module, a file or a command"),
    ("undo", "Undo"),
    ("redo", "Redo"),
    ("save", "Save"),
    ("save as", "Save as"),
    ("open", "Open a file"),
    ("new file", "New file"),
    ("copy", "Copy"),
    ("cut", "Cut"),
    ("paste", "Paste"),
    ("cancel", "Cancel, or leave a field"),
    ("the next open module", "Next open module"),
    ("the module before", "Module before"),
    ("close", "Close the module"),
    ("the dock", "Move the module into its own window, or back"),
    ("settings", "Preferences"),
    ("messages", "Messages"),
    ("help", "This window"),
    ("the developer overlay", "Timings and counters"),
];

/// Fixed too, but answered by egui or only sometimes, so not kept from modules by `keymap::RESERVED`.
const ALSO_EVERYWHERE: &[(&str, &str)] =
    &[("Back to the Kiln tab", "Alt+Left"), ("Larger interface", "Ctrl+Num +"), ("Smaller interface", "Ctrl+-")];

const ABOUT_KILN: &[&str] = &[
    "Undo and redo belong to each module: they act in the one you are looking at. Opening or creating a project clears \
     the undo history.",
    "Right-click a module's tab, or click its small window button, to move it into its own window, for example on a second \
     screen. Keys pressed there act on that module. Dock back, or closing that window, puts it back. Its file, Save and \
     unsaved changes stay its own.",
    "Projects save themselves every 2 minutes while there are unsaved changes. After a crash the work is offered back on \
     the next start. A dot in the window title means unsaved changes.",
    "Drop files on the window: a Kiln file opens in its module, anything else in the module that can use it.",
    "On the Kiln tab, click a module's brick to open it and right-click it for its recent files. The empty cell adds a \
     module. Going back to the Kiln tab leaves the module's work open.",
];

/// A module as the window lists it.
pub struct Page {
    /// The module's id.
    pub id: &'static str,
    pub title: &'static str,
    pub lists: Vec<&'static KeyList>,
}

/// What the module picker shows.
#[derive(Clone, Copy, PartialEq, Default)]
enum Pick {
    /// The module on screen, or none on the Kiln tab.
    #[default]
    Here,
    Module(&'static str),
    All,
}

#[derive(Default)]
pub struct HelpWindow {
    pub open: bool,
    pick: Pick,
    filter: String,
    editor: KeyEditor,
}

impl HelpWindow {
    /// Call while it is not open: the next F1 starts afresh.
    pub fn closed(&mut self) {
        self.editor.stop();
        self.pick = Pick::Here;
        self.filter.clear();
    }

    /// Draws the window; call it while `open`. `here` is the module on screen; `about` has a title and a text for each of its tabs.
    pub fn show(&mut self, ctx: &egui::Context, pages: &[Page], here: Option<&'static str>, about: &[(&str, String)]) {
        let all: Vec<&'static KeyList> = pages.iter().flat_map(|p| p.lists.iter().copied()).collect();
        self.editor.listen(ctx, &all);
        let recording = super::shortcuts_window::recording(ctx);
        let screen = ctx.content_rect().size();
        let mut open = true;
        window::Window::new(TITLE)
            .open(&mut open)
            .default_width(WIDTH.min(screen.x - EDGE))
            .min_width(MIN_WIDTH.min(screen.x - EDGE))
            .max_width(MAX_WIDTH)
            .max_height((screen.y - 2.0 * EDGE).max(LIST_MIN_H))
            .resizable(true)
            .collapsible(false)
            .show(ctx, |ui| {
                theme::dialog_look(ui);
                self.bar(ui, pages, here);
                self.editor.refusal(ui);
                let height = (screen.y - LIST_CHROME_H).max(LIST_MIN_H);
                egui::ScrollArea::vertical().max_height(height).auto_shrink([false, true]).show(ui, |ui| self.body(ui, pages, here, about));
            });
        self.open = open && (recording || !theme::pressed_outside_windows(ctx));
    }

    /// The search field, the module picker, and the button that puts back the default keys.
    fn bar(&mut self, ui: &mut egui::Ui, pages: &[Page], here: Option<&'static str>) {
        let shown = self.shown(pages, here);
        ui.horizontal(|ui| {
            ui.add(
                kit::TextEdit::search(&mut self.filter, "Find an action or a key")
                    .id(egui::Id::unique("help_filter"))
                    .desired_width(SEARCH_W),
            );
            let name = match (self.pick, shown.as_slice()) {
                (Pick::All, _) => "All modules",
                (_, [page]) => page.title,
                _ => "Everywhere",
            };
            let current = match self.pick {
                Pick::Here => here.map_or(Pick::Here, Pick::Module),
                other => other,
            };
            let mut pick = current;
            kit::ComboBox::from_id_salt("help_module").selected_text(name).show_ui(ui, |ui| {
                kit::selectable_value(ui, &mut pick, Pick::All, "All modules");
                for page in pages {
                    kit::selectable_value(ui, &mut pick, Pick::Module(page.id), page.title);
                }
            });
            if pick != current {
                self.pick = pick;
                self.editor.stop();
            }
            let lists = || shown.iter().flat_map(|p| p.lists.iter());
            let changed = lists().any(|l| keymap::any_changed(l.id));
            let tip = format!("Put back every default key: {name}");
            if theme::icon_btn_if(ui, changed, "undo", &tip).clicked() {
                lists().for_each(|l| keymap::reset_tab(l.id));
                self.editor.stop();
            }
        });
    }

    /// The modules the picker stands on.
    fn shown<'a>(&self, pages: &'a [Page], here: Option<&'static str>) -> Vec<&'a Page> {
        let only = match self.pick {
            Pick::All => return pages.iter().collect(),
            Pick::Module(id) => Some(id),
            Pick::Here => here,
        };
        pages.iter().filter(|p| Some(p.id) == only).collect()
    }

    fn body(&mut self, ui: &mut egui::Ui, pages: &[Page], here: Option<&'static str>, about: &[(&str, String)]) {
        let needle = self.filter.trim().to_lowercase();
        let shown = self.shown(pages, here);
        let mut found = everywhere(ui, &needle, shown.is_empty());
        let several = shown.len() > 1;
        for page in &shown {
            for list in &page.lists {
                for (group, actions) in list.groups {
                    let rows: Vec<&'static Action> = actions.iter().filter(|a| fits(list, group, a, &needle)).collect();
                    if rows.is_empty() {
                        continue;
                    }
                    found = true;
                    if several || page.lists.len() > 1 {
                        theme::section(ui, &format!("{}: {group}", list.title));
                    } else {
                        theme::section(ui, group);
                    }
                    for action in rows {
                        match action.mouse {
                            Some(gesture) => mouse_row(ui, action.label, gesture),
                            None => self.editor.row(ui, list, action),
                        }
                    }
                }
            }
        }
        if !needle.is_empty() {
            if !found {
                theme::empty_note(ui, "search", "Nothing found", "Try another word, or pick All modules.");
            }
            return;
        }
        if self.pick == Pick::Here || here.map(Pick::Module) == Some(self.pick) {
            for (title, text) in about.iter().filter(|(_, text)| !text.is_empty()) {
                if kit::fold(ui, ("help_about", title), &format!("About {title}"), false) {
                    paragraphs(ui, text.lines());
                }
            }
        }
        if kit::fold(ui, "help_about_kiln", "About Kiln", false) {
            paragraphs(ui, ABOUT_KILN.iter().copied());
        }
    }
}

/// The keys that do the same in every module. Folded away under a module's own, open on the Kiln tab and in a search.
/// Returns whether any fits the search.
fn everywhere(ui: &mut egui::Ui, needle: &str, open: bool) -> bool {
    let fixed = EVERYWHERE.iter().map(|(what, name)| (*name, keymap::reserved_label(what).unwrap_or_default()));
    let more = ALSO_EVERYWHERE.iter().map(|(name, keys)| (*name, keys.to_string()));
    let rows: Vec<(&str, String)> = fixed.chain(more).filter(|(name, keys)| matches(needle, &[name, keys])).collect();
    if rows.is_empty() {
        return false;
    }
    if needle.is_empty() {
        if !kit::fold(ui, ("help_everywhere", open), "Everywhere", open) {
            return true;
        }
    } else {
        theme::section(ui, "Everywhere");
    }
    for (name, keys) in rows {
        fixed_row(ui, name, &keys);
    }
    true
}

fn paragraphs<'a>(ui: &mut egui::Ui, texts: impl Iterator<Item = &'a str>) {
    for text in texts {
        ui.add(egui::Label::new(egui::RichText::new(text).color(theme::TEXT_SECONDARY)).wrap());
        ui.add_space(theme::SPACE_S);
    }
}

fn fits(list: &KeyList, group: &str, action: &Action, needle: &str) -> bool {
    let keys = keymap::keys_label(list.id, action).unwrap_or_default();
    matches(needle, &[action.label, &keys, action.mouse.unwrap_or_default(), group])
}

/// Every word of `needle` (lower case) stands in one of the texts.
fn matches(needle: &str, texts: &[&str]) -> bool {
    needle.split_whitespace().all(|word| texts.iter().any(|t| t.to_lowercase().contains(word)))
}

#[cfg(test)]
#[path = "../../tests/unit/ui/help/tests.rs"]
mod tests;
