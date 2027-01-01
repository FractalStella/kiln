//! The one help window: a list of pages at the left (the keys, then short topics about the module on the screen and about
//! Kiln), and the one that was picked beside it. One search covers both. Keys are only shown here; the settings change them.
use crate::action::{Action, ActionList};
use crate::fixed;
use crate::keys::Keys;
use egui::{Align, Align2, Context, Label, Layout, Popup, Pos2, RichText, ScrollArea, Sense, Ui, vec2};
use kiln_controls::list::row::Row;
use kiln_controls::{Button, DropDown, Field, Fold, Window, message, section, window};
use kiln_look::colours::*;
use kiln_look::sizes::{CONTROL, ROW, gap, text};
use kiln_look::{Icon, keys};

const WIDTH: f32 = 880.0;
/// The list of pages.
const LIST: f32 = 190.0;
/// The keys of a topic, before what they do.
const TOPIC_KEYS: f32 = 210.0;
/// How high it opens, when Kiln's window has the room.
const HEIGHT: f32 = 640.0;
const LEAST_H: f32 = 120.0;
const SEARCH_W: f32 = 260.0;

/// Something to know beyond the keys.
#[derive(Clone, Debug, PartialEq)]
pub struct Topic {
    pub title: &'static str,
    pub text: &'static str,
    /// What the keys or the mouse do, and which.
    pub keys: Vec<(&'static str, &'static str)>,
}

impl Topic {
    /// Reads topics from a file of a module: a line `# Title`, one or two sentences on one line, and lines such as
    /// `[Space+drag] Move the view` for what has no action.
    pub fn read(file: &'static str) -> Vec<Topic> {
        let mut topics: Vec<Topic> = Vec::new();
        for line in file.lines().map(str::trim).filter(|line| !line.is_empty()) {
            if let Some(title) = line.strip_prefix("# ") {
                topics.push(Topic { title, text: "", keys: Vec::new() });
            } else if let Some(topic) = topics.last_mut() {
                // The keys may be brackets themselves ("[[ ]] Brush size"), so the last "] " counts.
                match line.strip_prefix('[').and_then(|line| line.rsplit_once("] ")) {
                    Some((keys, what)) => topic.keys.push((what, keys)),
                    None => topic.text = line,
                }
            }
        }
        topics
    }
}

/// What there is to know about a module, or about Kiln itself.
#[derive(Clone, Debug)]
pub struct Chapter {
    /// The id of the module.
    pub id: &'static str,
    pub title: &'static str,
    /// One line on what it is for, or "".
    pub about: &'static str,
    /// The help has a button that opens it.
    pub opens: bool,
    pub lists: Vec<&'static ActionList>,
    pub topics: Vec<Topic>,
}

/// Which page shows.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Page {
    #[default]
    Keys,
    /// Of this chapter, the topic at this place; 0 is what it is for.
    Topic(&'static str, usize),
}

/// The open window.
#[derive(Clone, Debug)]
pub struct Help {
    /// The module it is about; None for all.
    module: Option<&'static str>,
    page: Page,
    typed: String,
}

/// What the user wants after the window was drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum After {
    Close,
    /// Change keys in the settings: those of this module, or of all.
    ChangeKeys(Option<&'static str>),
    /// Show the module with this id.
    Open(&'static str),
}

/// A topic as the list shows it.
struct Listed<'a> {
    page: Page,
    chapter: &'static str,
    title: String,
    text: &'static str,
    keys: &'a [(&'static str, &'static str)],
}

impl Help {
    /// Opens it on a module, or on all of Kiln.
    pub fn about(module: Option<&'static str>) -> Self {
        Help { module, page: Page::Keys, typed: String::new() }
    }

    /// Draws it. `kiln` is about Kiln itself, `modules` about each module. `can_change`: there is a page where keys change.
    pub fn show(&mut self, ctx: &Context, kiln: &Chapter, modules: &[Chapter], can_change: bool) -> Option<After> {
        let screen = ctx.content_rect().size();
        let (mut open, mut change, mut show) = (true, false, None);
        let window = Window::new("Help and shortcuts").open(&mut open).pivot(Align2::CENTER_CENTER);
        let window = window
            .default_pos(ctx.content_rect().center())
            .default_width(window::fit_width(ctx, WIDTH))
            .default_height(HEIGHT.min(screen.y - 2.0 * gap::XL));
        let had_menu = Popup::is_any_open(ctx);
        let shown = window.show(ctx, |ui| {
            change = self.bar(ui, modules, can_change);
            ui.add_space(gap::M);
            show = self.pages(ui, kiln, modules, ui.available_height().max(LEAST_H));
        });
        // A press beside it closes it, but not one that only closes a menu, or picks in one that reaches out of it.
        let beside = |at: Pos2| shown.as_ref().is_some_and(|window| !window.response.rect.contains(at));
        let left = !had_menu && ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(beside));
        if let Some(module) = show {
            return Some(After::Open(module));
        }
        if change { Some(After::ChangeKeys(self.module)) } else { (!open || left).then_some(After::Close) }
    }

    /// The search, the choice of a module, and the way to where keys change. True when that was pressed.
    fn bar(&mut self, ui: &mut Ui, modules: &[Chapter], can_change: bool) -> bool {
        ui.horizontal_wrapped(|ui| {
            Field::search(&mut self.typed, "Find an action, a key or a topic").width(SEARCH_W.min(ui.available_width())).show(ui);
            if pick_module(ui, &mut self.module, modules) {
                self.page = Page::Keys;
            }
            let change = Button::new("Change keys…").with_icon(Icon::Keyboard).tip("Opens the settings, on Keys");
            change.on_if(can_change).why_off("This Kiln has no settings yet").show(ui).clicked()
        })
        .inner
    }

    /// The list of pages, and the page. Gives the module that its button opens.
    fn pages(&mut self, ui: &mut Ui, kiln: &Chapter, modules: &[Chapter], height: f32) -> Option<&'static str> {
        let typed = self.typed.trim().to_lowercase();
        let of: Vec<&Chapter> = modules.iter().filter(|m| self.module.is_none_or(|id| id == m.id)).collect();
        let topics: Vec<Listed> = of.iter().copied().chain([kiln]).flat_map(listed).filter(|topic| topic.has(&typed)).collect();
        let keys = Keys::of(ui.ctx());
        let has_keys = typed.is_empty()
            || everywhere(&keys, &typed).next().is_some()
            || of.iter().any(|m| m.lists.iter().any(|list| rows(list, &keys, &typed).next().is_some()));
        if !has_keys && topics.is_empty() {
            message::empty_note(ui, Icon::Search, "Nothing found", try_else(self.module));
            return None;
        }
        // A search shows the first page it finds something on, when there is nothing on this one.
        let is_there = |page: Page| if page == Page::Keys { has_keys } else { topics.iter().any(|topic| topic.page == page) };
        if !is_there(self.page) {
            self.page = if has_keys { Page::Keys } else { topics[0].page };
        }
        let mut opens = None;
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(vec2(LIST, height), Layout::top_down(Align::Min), |ui| {
                ScrollArea::vertical().id_salt("pages").max_height(height).auto_shrink(false).show(ui, |ui| {
                    if has_keys {
                        self.page_row(ui, Page::Keys, "Shortcuts");
                    }
                    for (i, topic) in topics.iter().enumerate() {
                        if i == 0 || topics[i - 1].chapter != topic.chapter {
                            section::heading(ui, topic.chapter);
                        }
                        self.page_row(ui, topic.page, &topic.title);
                    }
                });
            });
            ui.separator();
            ui.vertical(|ui| {
                // Each page keeps its own place.
                let scroll = ScrollArea::vertical().id_salt(format!("{:?}", self.page)).max_height(height).auto_shrink(false);
                scroll.show(ui, |ui| match topics.iter().find(|topic| topic.page == self.page) {
                    Some(topic) => {
                        topic.show(ui);
                        // What a module is for comes with the way to it.
                        if let Page::Topic(id, 0) = topic.page
                            && of.iter().any(|chapter| chapter.id == id && chapter.opens)
                            && Button::new(format!("Open {}", topic.chapter)).show(ui).clicked()
                        {
                            opens = Some(id);
                        }
                    }
                    None => show_keys(ui, &of, &keys, &typed),
                });
            });
        });
        opens
    }

    fn page_row(&mut self, ui: &mut Ui, page: Page, name: &str) {
        let id = ui.scope_id().with(format!("{page:?}"));
        if Row::new(id, name).selected(self.page == page).show(ui, |_, _| ()).row.clicked() {
            self.page = page;
        }
    }
}

/// The choice of a module, or of all. True when it changed.
pub(crate) fn pick_module(ui: &mut Ui, module: &mut Option<&'static str>, modules: &[Chapter]) -> bool {
    let all = [(None, "All modules")].into_iter().chain(modules.iter().map(|m| (Some(m.id), m.title)));
    DropDown::of(ui, "Module", module, &all.collect::<Vec<_>>()).changed()
}

/// What to do when a search in a module, or in all, finds nothing.
pub(crate) fn try_else(module: Option<&str>) -> &'static str {
    if module.is_some() { "Try another word, or pick All modules." } else { "Try another word." }
}

/// The topics of a chapter.
fn listed(chapter: &Chapter) -> Vec<Listed<'_>> {
    let Chapter { id, title, about, topics, .. } = chapter;
    let about = (!about.is_empty()).then(|| Listed {
        page: Page::Topic(id, 0),
        chapter: title,
        title: format!("About {title}"),
        text: about,
        keys: &[],
    });
    let rest = topics.iter().enumerate().map(|(i, topic)| Listed {
        page: Page::Topic(id, i + 1),
        chapter: title,
        title: topic.title.to_owned(),
        text: topic.text,
        keys: &topic.keys,
    });
    about.into_iter().chain(rest).collect()
}

impl Listed<'_> {
    /// Whether a search finds it.
    fn has(&self, typed: &str) -> bool {
        let keys = self.keys.iter().flat_map(|(what, keys)| [*what, *keys]);
        has_words(typed, &[self.chapter, &self.title, self.text].into_iter().chain(keys).collect::<Vec<_>>())
    }

    fn show(&self, ui: &mut Ui) {
        ui.add(Label::new(RichText::new(&self.title).size(text::HEADING).color(TEXT)).wrap());
        ui.add_space(gap::S);
        ui.add(Label::new(RichText::new(self.text).color(TEXT_SECONDARY)).wrap());
        ui.add_space(gap::L);
        for (what, keys) in self.keys {
            line(ui, keys, "", what);
        }
    }
}

/// The keys of these modules, and those that are the same everywhere.
fn show_keys(ui: &mut Ui, modules: &[&Chapter], keys: &Keys, typed: &str) {
    // Folded over the keys of one module.
    show_everywhere(ui, keys, typed, modules.len() != 1, |ui, action| {
        line(ui, &keys.shown(fixed::LIST, action), "", action.name);
    });
    let several = modules.iter().map(|m| m.lists.len()).sum::<usize>() > 1;
    for list in modules.iter().flat_map(|m| m.lists.iter()) {
        groups(ui, list, several, rows(list, keys, typed), |ui, action| {
            line(ui, &keys.shown(list.id, action), action.mouse.unwrap_or_default(), action.name);
        });
    }
}

/// The keys that are the same in all of Kiln, in a fold that also opens over what was searched. False when nothing was found.
pub(crate) fn show_everywhere(
    ui: &mut Ui,
    keys: &Keys,
    typed: &str,
    starts_open: bool,
    mut draw: impl FnMut(&mut Ui, &'static Action),
) -> bool {
    let shared: Vec<_> = everywhere(keys, typed).collect();
    if shared.is_empty() {
        return false;
    }
    let open = starts_open || !typed.is_empty();
    Fold::new("Everywhere").id(("everywhere", open)).starts_open(open).show(ui, |ui| {
        for action in shared {
            draw(ui, action);
        }
    });
    true
}

/// The actions of a list that a search finds, each with the name of its group.
pub(crate) fn rows<'a>(list: &'a ActionList, keys: &'a Keys, typed: &'a str) -> impl Iterator<Item = (&'static str, &'static Action)> + 'a {
    let all = list.groups.iter().flat_map(|(group, actions)| actions.iter().map(move |action| (*group, action)));
    all.filter(move |(group, action)| {
        has_words(typed, &[action.name, &keys.shown(list.id, action), action.mouse.unwrap_or_default(), group, list.title])
    })
}

/// Draws actions under the headings of their groups. With `several` lists the headings name the list too.
pub(crate) fn groups(
    ui: &mut Ui,
    list: &ActionList,
    several: bool,
    rows: impl Iterator<Item = (&'static str, &'static Action)>,
    mut draw: impl FnMut(&mut Ui, &'static Action),
) {
    let mut last = None;
    for (group, action) in rows {
        if last.replace(group) != Some(group) {
            section::heading(ui, &if several { format!("{}: {group}", list.title) } else { group.to_owned() });
        }
        draw(ui, action);
    }
}

/// What a search finds of the keys that are the same in all of Kiln.
fn everywhere(keys: &Keys, typed: &str) -> impl Iterator<Item = &'static Action> {
    fixed::everywhere().filter(move |action| has_words(typed, &[action.name, &keys.shown(fixed::LIST, action)]))
}

/// Whether every word that was typed (in small letters) is in one of the texts.
pub(crate) fn has_words(typed: &str, texts: &[&str]) -> bool {
    typed.split_whitespace().all(|word| texts.iter().any(|text| text.to_lowercase().contains(word)))
}

/// Keys, as caps where all of them are keys and in words where not, then what the mouse does for the same, in a column; then
/// what they do.
fn line(ui: &mut Ui, keys: &str, mouse: &str, what: &str) {
    let words = |ui: &mut Ui, words: &str, colour| ui.add(Label::new(RichText::new(words).color(colour)).wrap());
    ui.horizontal_top(|ui| {
        let column = ui.allocate_ui_with_layout(vec2(TOPIC_KEYS, 0.0), Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_size(vec2(TOPIC_KEYS, CONTROL));
            if keys::are_keys(keys) {
                let (rect, resp) = ui.allocate_exact_size(vec2(keys::width(ui.painter(), keys), CONTROL), Sense::hover());
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, keys));
                keys::draw(ui.painter(), rect.right_center(), keys, TEXT_SECONDARY);
            } else if !keys.is_empty() {
                words(ui, keys, TEXT_SECONDARY);
            }
            match (keys, mouse) {
                ("", "") => _ = words(ui, "No keys", TEXT_MUTED),
                (_, "") => {}
                ("", mouse) => _ = words(ui, mouse, TEXT_SECONDARY),
                (_, mouse) => _ = words(ui, &format!("or {mouse}"), TEXT_SECONDARY),
            }
        });
        // Many keys may be wider than the column; what they do follows them then.
        ui.add_space((TOPIC_KEYS - column.response.rect.width()).max(0.0));
        ui.allocate_ui_with_layout(vec2(ui.available_width(), ROW), Layout::left_to_right(Align::Center), |ui| {
            words(ui, what, TEXT);
        });
    });
}
