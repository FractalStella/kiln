//! The one help window (F1; docs/design.md, Shortcuts): a list of pages at the left (the shortcuts, then short topics
//! about the module on screen and about Kiln) and the picked one beside it. One search covers both. The shell opens it.
//! Keys are only shown here; Settings > Keys changes them.
pub mod topics;

use super::actions::Action;
use super::key_list::KeyList;
use super::keymap;
use super::shortcuts_window::{fixed_row, mouse_row};
use crate::theme;
use crate::theme::kit;
use crate::ui::window;

pub const TITLE: &str = "Help and shortcuts";

const WIDTH: f32 = 880.0;
const MAX_WIDTH: f32 = 1040.0;
const MIN_WIDTH: f32 = 720.0;
/// The list of pages.
const LIST_W: f32 = 190.0;
/// Column for the key caps of a topic.
const TOPIC_KEYS_W: f32 = 210.0;
/// The tallest the two panes grow.
const PANE_MAX_H: f32 = 560.0;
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
    ("the dock", "Move the module into its own window, or back (Code and Forge: search)"),
    ("fullscreen", "Fullscreen, or back"),
    ("settings", "Settings"),
    ("messages", "Messages"),
    ("help", "This window"),
    ("the developer overlay", "Timings and counters"),
];

/// Fixed too, but answered by egui or only sometimes, so not kept from modules by `keymap::RESERVED`.
const ALSO_EVERYWHERE: &[(&str, &str)] =
    &[("Back to the Kiln tab", "Alt+Left"), ("Larger interface", "Ctrl+Num +"), ("Smaller interface", "Ctrl+-")];

/// A module as the window lists it.
pub struct Page {
    /// The module's id.
    pub id: &'static str,
    pub title: &'static str,
    pub lists: Vec<&'static KeyList>,
    pub tabs: Vec<Tab>,
}

/// One tab of a module: its topics are found by its id.
pub struct Tab {
    pub id: &'static str,
    pub title: &'static str,
    /// One line on what it is for; empty for none.
    pub blurb: &'static str,
}

/// A topic as the window lists it.
struct Entry<'a> {
    /// The topic file's id and the place in it; 0 is the tab's blurb.
    at: (&'static str, usize),
    /// The heading it stands under in the list.
    section: &'a str,
    title: String,
    text: &'static str,
    keys: &'static [(&'static str, &'static str)],
}

/// The page shown beside the list.
#[derive(Clone, Copy, PartialEq, Default)]
enum Sel {
    #[default]
    Shortcuts,
    Topic(&'static str, usize),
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
    pick: Pick,
    sel: Sel,
    filter: String,
}

/// What the window wants once it was drawn.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum After {
    Stay,
    Close,
    /// Close, and change keys in Settings: those of this module, or of all.
    ChangeKeys(Option<&'static str>),
}

impl HelpWindow {
    /// Draws the window. `here` is the module on screen.
    pub fn show(&mut self, ctx: &egui::Context, pages: &[Page], here: Option<&'static str>) -> After {
        let screen = ctx.content_rect().size();
        let mut open = true;
        let mut after = After::Stay;
        window::Window::new(TITLE)
            .open(&mut open)
            // In the middle, not egui's top left corner, which is over the top bar.
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .default_width(WIDTH.min(screen.x - EDGE))
            .min_width(MIN_WIDTH.min(screen.x - EDGE))
            .max_width(MAX_WIDTH)
            .max_height((screen.y - 2.0 * EDGE).max(LIST_MIN_H))
            .resizable(true)
            .collapsible(false)
            .show(ctx, |ui| {
                theme::dialog_look(ui);
                if self.bar(ui, pages, here) {
                    after = After::ChangeKeys(match self.pick {
                        Pick::All => None,
                        Pick::Module(id) => Some(id),
                        Pick::Here => here,
                    });
                }
                let height = (screen.y - LIST_CHROME_H).clamp(LIST_MIN_H, PANE_MAX_H);
                self.body(ui, pages, here, height);
            });
        if after == After::Stay && (!open || theme::pressed_outside_windows(ctx)) { After::Close } else { after }
    }

    /// The search field, the module picker, and the button to where keys are changed. True when that was pressed.
    fn bar(&mut self, ui: &mut egui::Ui, pages: &[Page], here: Option<&'static str>) -> bool {
        let shown = self.shown(pages, here);
        ui.horizontal(|ui| {
            ui.add(
                kit::TextEdit::search(&mut self.filter, "Find an action, a key or a topic")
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
                self.sel = Sel::Shortcuts;
            }
            theme::btn_icon(ui, "keyboard", "Change keys…").on_hover_text("Opens Settings > Keys").clicked()
        })
        .inner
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

    /// The list of pages at the left, the picked page at the right.
    fn body(&mut self, ui: &mut egui::Ui, pages: &[Page], here: Option<&'static str>, height: f32) {
        let needle = self.filter.trim().to_lowercase();
        let shown = self.shown(pages, here);
        let entries: Vec<Entry> = entries(&shown).into_iter().filter(|e| found(e, &needle)).collect();
        let keys = needle.is_empty() || any_keys(&shown, &needle);
        if !keys && entries.is_empty() {
            theme::empty_note(ui, "search", "Nothing found", "Try another word, or pick All modules.");
            return;
        }
        // A search shows the first page that has a hit, when the picked one has none.
        let there = match self.sel {
            Sel::Shortcuts => keys,
            Sel::Topic(id, i) => entries.iter().any(|e| e.at == (id, i)),
        };
        if !there {
            self.sel = match entries.first() {
                Some(e) if !keys => Sel::Topic(e.at.0, e.at.1),
                _ => Sel::Shortcuts,
            };
        }
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(LIST_W, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                egui::ScrollArea::vertical().id_salt("help_pages").max_height(height).auto_shrink(false).show(ui, |ui| {
                    if keys {
                        kit::selectable_value(ui, &mut self.sel, Sel::Shortcuts, "Shortcuts");
                    }
                    let mut section = "";
                    for e in &entries {
                        if e.section != section {
                            section = e.section;
                            theme::section(ui, section);
                        }
                        kit::selectable_value(ui, &mut self.sel, Sel::Topic(e.at.0, e.at.1), e.title.as_str());
                    }
                });
            });
            ui.separator();
            ui.vertical(|ui| {
                let area = egui::ScrollArea::vertical().id_salt(("help_page", self.page_salt())).max_height(height).auto_shrink(false);
                area.show(ui, |ui| match self.sel {
                    Sel::Shortcuts => self.shortcuts(ui, &shown, &needle),
                    Sel::Topic(id, i) => {
                        if let Some(e) = entries.iter().find(|e| e.at == (id, i)) {
                            topic(ui, e);
                        }
                    }
                });
            });
        });
    }

    /// Each page keeps its own place in the scroll.
    fn page_salt(&self) -> (&'static str, usize) {
        match self.sel {
            Sel::Shortcuts => ("", 0),
            Sel::Topic(id, i) => (id, i),
        }
    }

    fn shortcuts(&mut self, ui: &mut egui::Ui, shown: &[&Page], needle: &str) {
        everywhere(ui, needle, shown.is_empty());
        let several = shown.len() > 1;
        for page in shown {
            for list in &page.lists {
                for (group, actions) in list.groups {
                    let rows: Vec<&'static Action> = actions.iter().filter(|a| fits(list, group, a, needle)).collect();
                    if rows.is_empty() {
                        continue;
                    }
                    if several || page.lists.len() > 1 {
                        theme::section(ui, &format!("{}: {group}", list.title));
                    } else {
                        theme::section(ui, group);
                    }
                    for action in rows {
                        if action.mouse.is_none() || action.code_keys().is_some() {
                            fixed_row(ui, action.label, &keymap::keys_label(list.id, action).unwrap_or_default());
                        }
                        if let Some(gesture) = action.mouse {
                            mouse_row(ui, action.label, gesture);
                        }
                    }
                }
            }
        }
    }
}

/// The topics of the shown modules, then those about Kiln.
fn entries<'a>(shown: &[&'a Page]) -> Vec<Entry<'a>> {
    let several = shown.iter().map(|p| p.tabs.len()).sum::<usize>() > 1;
    let mut all = Vec::new();
    let of = |id: &'static str, section: &'a str| {
        topics::of(id).iter().enumerate().map(move |(i, t)| Entry {
            at: (id, i + 1),
            section,
            title: t.title.to_string(),
            text: t.text,
            keys: &t.keys,
        })
    };
    for page in shown {
        for tab in &page.tabs {
            let section = if several { tab.title } else { page.title };
            if !tab.blurb.is_empty() {
                all.push(Entry { at: (tab.id, 0), section, title: format!("About {}", tab.title), text: tab.blurb, keys: &[] });
            }
            all.extend(of(tab.id, section));
        }
    }
    all.extend(of("kiln", "Kiln"));
    all
}

/// Whether a search finds the topic.
fn found(e: &Entry, needle: &str) -> bool {
    let mut texts = vec![e.section, e.title.as_str(), e.text];
    texts.extend(e.keys.iter().flat_map(|(what, keys)| [*what, *keys]));
    matches(needle, &texts)
}

/// Whether a search finds any row of the shortcuts page.
fn any_keys(shown: &[&Page], needle: &str) -> bool {
    let listed = shown
        .iter()
        .flat_map(|p| p.lists.iter())
        .any(|list| list.groups.iter().any(|(group, actions)| actions.iter().any(|a| fits(list, group, a, needle))));
    listed || !everywhere_rows(needle).is_empty()
}

/// One topic: its title, what there is to know, and its keys.
fn topic(ui: &mut egui::Ui, e: &Entry) {
    ui.add(egui::Label::new(egui::RichText::new(&e.title).size(theme::text::HEADING)).wrap());
    ui.add_space(theme::SPACE_S);
    ui.add(egui::Label::new(egui::RichText::new(e.text).color(theme::TEXT_SECONDARY)).wrap());
    ui.add_space(theme::SPACE_L);
    for (what, keys) in e.keys {
        topic_key(ui, what, keys);
    }
}

/// The keys as caps where every part is a key, else in words. "R / O / L" are alternatives, each in its own caps with
/// a slash between, so they do not read as one chord.
fn topic_key(ui: &mut egui::Ui, what: &str, keys: &str) {
    let caps = keys.split(" / ").all(theme::is_shortcut);
    ui.horizontal_top(|ui| {
        let column = ui.allocate_ui_with_layout(egui::vec2(TOPIC_KEYS_W, 0.0), egui::Layout::left_to_right(egui::Align::Min), |ui| {
            ui.set_min_width(TOPIC_KEYS_W);
            if !caps {
                ui.add(egui::Label::new(egui::RichText::new(keys).color(theme::TEXT_SECONDARY)).wrap());
                return;
            }
            ui.spacing_mut().item_spacing.x = theme::SPACE_XS;
            for (i, chord) in keys.split(" / ").enumerate() {
                if i > 0 {
                    ui.label(egui::RichText::new("/").color(theme::TEXT_SECONDARY));
                }
                let width = theme::keycaps_width(ui.painter(), chord);
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, theme::ROW_H - theme::SPACE_XS), egui::Sense::hover());
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, chord));
                theme::keycaps(ui.painter(), rect.right_center(), chord, theme::TEXT_SECONDARY);
            }
        });
        // A long row of keys may be wider than the column; what they do then follows it.
        ui.add_space((TOPIC_KEYS_W - column.response.rect.width()).max(0.0));
        ui.add(egui::Label::new(what).wrap());
    });
}

/// The keys that do the same in every module. Folded away under a module's own, open on the Kiln tab and in a search.
fn everywhere(ui: &mut egui::Ui, needle: &str, open: bool) {
    let rows = everywhere_rows(needle);
    if rows.is_empty() {
        return;
    }
    if needle.is_empty() {
        if !kit::fold(ui, ("help_everywhere", open), "Everywhere", open) {
            return;
        }
    } else {
        theme::section(ui, "Everywhere");
    }
    for (name, keys) in rows {
        fixed_row(ui, name, &keys);
    }
}

fn everywhere_rows(needle: &str) -> Vec<(&'static str, String)> {
    let fixed = EVERYWHERE.iter().map(|(what, name)| (*name, keymap::reserved_label(what).unwrap_or_default()));
    let more = ALSO_EVERYWHERE.iter().map(|(name, keys)| (*name, keys.to_string()));
    fixed.chain(more).filter(|(name, keys)| matches(needle, &[name, keys])).collect()
}

pub(crate) fn fits(list: &KeyList, group: &str, action: &Action, needle: &str) -> bool {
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
