//! Story's panels on the shared dock host (crate::ui::dock::host): the conversations and characters over Properties at
//! the right, and a row under the canvas for the play test, the ink text and what conversations share.
use super::*;
use crate::theme::{self, kit, size, text};
use crate::ui::dock::PanelTab;
use crate::ui::dock::host::{self, Content, Host};
use crate::ui::dock::tree::{Axis, Drop, Node, Side, Tree};
use crate::ui::{menu, tree_list, usage};

const CONVERSATIONS: &str = "conversations";
const CHARACTERS: &str = "characters";
pub(super) const PROPERTIES: &str = "properties";
pub(super) const PLAY: &str = "play";
pub(super) const INK: &str = "ink";
const VARIABLES: &str = "variables";
const FUNCTIONS: &str = "functions";

const PANELS: [(&str, PanelTab<'static>); 7] = [
    (CONVERSATIONS, PanelTab { glyph: "dialogue", name: "Conversations", colour: theme::GROUP_2 }),
    (CHARACTERS, PanelTab { glyph: "user", name: "Characters", colour: theme::GROUP_4 }),
    (PROPERTIES, PanelTab { glyph: "gear", name: "Properties", colour: theme::GROUP_2 }),
    (PLAY, PanelTab { glyph: "play", name: "Play test", colour: theme::GROUP_1 }),
    (INK, PanelTab { glyph: "text", name: "Ink text", colour: theme::GROUP_2 }),
    (VARIABLES, PanelTab { glyph: "key", name: "Variables", colour: theme::GROUP_3 }),
    (FUNCTIONS, PanelTab { glyph: "curve", name: "Functions", colour: theme::GROUP_5 }),
];
/// The panels that share a dock from the start.
const LISTS: [&str; 2] = [CONVERSATIONS, CHARACTERS];
const UNDER: [&str; 4] = [PLAY, INK, VARIABLES, FUNCTIONS];

/// The row under the canvas: a scene with its answers, or a page of text.
const ROW: size::DockSize = size::DockSize { default: 240.0, min: 170.0, max: 480.0 };
const HOST: Host<'static> = Host { module: "dialogue", panels: &PANELS, column: size::DOCK_MEDIUM, row: ROW, fixed: 0.0 };
/// The lists get a little less of the right column than Properties.
const LISTS_SHARE: f32 = 0.42;
/// What a list needs to be usable: the search field and three rows.
const LEAST_LIST: f32 = size::CONTROL + size::GAP_S + size::ROW * 3.0 + size::INSET * 2.0;

fn default_tree() -> Tree {
    let mut t = Tree::default();
    let kids = vec![(LISTS_SHARE, Node::tabs(&LISTS)), (1.0 - LISTS_SHARE, Node::tabs(&[PROPERTIES]))];
    t.set_edge(Side::Right, Node::Split { axis: Axis::Column, kids }, size::DOCK_SIDE.default);
    // Only its tabs until one is asked for: the canvas gets the room.
    let under = Node::Tabs { tabs: UNDER.map(String::from).to_vec(), active: 0, folded: true };
    t.set_edge(Side::Bottom, under, ROW.default);
    t
}

/// Where a hidden panel comes back when the place it had is gone: with the panels it started with, else at their edge.
fn home(t: &Tree, panel: &str) -> Drop {
    let first_docked = |of: &[&str]| of.iter().find(|p| **p != panel && t.docked(p)).map(|p| p.to_string());
    if UNDER.contains(&panel) {
        return first_docked(&UNDER).map_or(Drop::Edge(Side::Bottom), Drop::Into);
    }
    if panel == PROPERTIES {
        return first_docked(&LISTS).map_or(Drop::Edge(Side::Right), |p| Drop::beside(&p, Side::Bottom));
    }
    if let Some(other) = first_docked(&LISTS) {
        return Drop::Into(other);
    }
    if t.docked(PROPERTIES) { Drop::beside(PROPERTIES, Side::Top) } else { Drop::Edge(Side::Right) }
}

/// What the Panels menu says about a panel.
fn tip(panel: &str) -> &'static str {
    match panel {
        CONVERSATIONS => "The conversations of this story",
        CHARACTERS => "Names, colours and portraits",
        PROPERTIES => "The settings of the selected node",
        PLAY => "Plays the conversation as the player sees it",
        INK => "The whole story as ink text: the graph follows it, and it follows the graph",
        VARIABLES => "What the story remembers, and what each one starts as",
        FUNCTIONS => "What Call nodes run in your game",
        _ => "",
    }
}

#[derive(Default)]
pub(super) struct State {
    /// A panel to show in front at the next frame.
    pub want: Option<&'static str>,
    /// Whether the play test and the ink text were on screen at the last frame.
    pub play_test: bool,
    pub ink: bool,
    find_conversation: String,
    find_character: String,
}

/// What the docks draw: each panel's body.
struct Bodies<'s, 'c, 'g> {
    story: &'s mut DialogueTab,
    cx: &'c mut TabCtx<'g>,
}

impl Content for Bodies<'_, '_, '_> {
    fn body(&mut self, ui: &mut egui::Ui, panel: &str) {
        let (story, cx) = (&mut *self.story, &mut *self.cx);
        egui::Frame::NONE.inner_margin(egui::Margin::same(size::INSET as i8)).show(ui, |ui| match panel {
            CONVERSATIONS => story.conversations_panel(ui),
            CHARACTERS => story.characters_panel(ui, cx),
            PLAY => {
                story.panels.play_test = true;
                story.playtest(ui);
            }
            INK => {
                story.panels.ink = true;
                story.ink_editor(ui);
            }
            VARIABLES => story.variables_panel(ui),
            FUNCTIONS => story.functions_panel(ui),
            _ => {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| story.properties(ui));
            }
        });
    }
    fn least_body(&self, panel: &str) -> f32 {
        match panel {
            CONVERSATIONS | CHARACTERS => LEAST_LIST,
            PLAY | INK => ROW.min - size::HEADER,
            _ => host::LEAST_BODY,
        }
    }
}

impl DialogueTab {
    /// The panels around the canvas, which goes in what is left.
    pub(super) fn docks_ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        if let Some(panel) = self.panels.want.take() {
            HOST.bring(ui.ctx(), default_tree, panel, |t| home(t, panel));
        }
        self.panels.play_test = false;
        self.panels.ink = false;
        HOST.show(ui, default_tree, false, &mut Bodies { story: &mut *self, cx });
        if !self.panels.ink {
            self.finish_ink();
        }
    }

    /// The module menu's panels.
    pub(super) fn panel_rows(&self, ui: &mut egui::Ui) {
        menu::sub(ui, "docks", "Panels", |ui| {
            HOST.show_rows(ui, default_tree, home, tip);
            ui.separator();
            HOST.reset_row(ui, default_tree);
        });
    }

    /// Puts Properties in front of the tabs it shares a dock with. A panel the user shut stays shut, and the play test
    /// stays in front.
    pub(super) fn show_properties(&self, ctx: &egui::Context) {
        let mut tree = HOST.load(ctx, default_tree);
        let Some(Node::Tabs { tabs, active, folded: false }) = tree.group_mut(PROPERTIES) else { return };
        let Some(at) = tabs.iter().position(|p| p == PROPERTIES) else { return };
        if *active == at || tabs.get(*active).is_some_and(|p| p == PLAY) {
            return;
        }
        *active = at;
        host::write(ctx, HOST.module, &tree);
    }

    fn conversations_panel(&mut self, ui: &mut egui::Ui) {
        if list_head(ui, &mut self.panels.find_conversation, "Search the conversations", "New conversation") {
            self.ask_new_graph();
        }
        let (mut pick, mut rename, mut delete) = (None, None, None);
        let list = egui::ScrollArea::vertical().auto_shrink([false, false]);
        list.show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for g in self.d.graphs.iter().filter(|g| found(&g.name, &self.panels.find_conversation)) {
                let row = tree_list::Row::new(egui::Id::unique(("story_conversation", &g.id)), &g.name).selected(g.id == self.gid);
                let draw = |ui: &mut egui::Ui, part| match part {
                    tree_list::Part::Picture => {
                        let (r, _) = ui.allocate_exact_size(egui::Vec2::splat(size::ICON), egui::Sense::hover());
                        theme::glyph(ui.painter(), "dialogue", r.center(), theme::TEXT_SECONDARY);
                    }
                    tree_list::Part::Marks => mark(ui, crate::pl(format!("{} node(s)", g.nodes.len()))),
                    tree_list::Part::Eye | tree_list::Part::Name => {}
                };
                let row = usage::as_one("Conversation row", || row.show(ui, draw)).row;
                if row.clicked() {
                    pick = Some(g.id.clone());
                }
                if row.double_clicked() {
                    rename = Some(g.id.clone());
                }
                menu::right_click(&row, |ui| {
                    if menu::item(ui, "rename", "Rename…").clicked() {
                        rename = Some(g.id.clone());
                        ui.close();
                    }
                    if menu::item(ui, "delete", "Delete conversation").clicked() {
                        delete = Some(g.id.clone());
                        ui.close();
                    }
                });
            }
        });
        if let Some(id) = pick.or(rename.clone()).or(delete.clone())
            && id != self.gid
        {
            self.gid = id;
            self.sel.clear();
            self.cv.open_next = true;
            self.runner = None;
            self.stage = Stage::default();
        }
        if rename.is_some() {
            self.ask_rename_graph();
        }
        if delete.is_some()
            && let Some(gi) = self.gi()
        {
            self.d.graphs.remove(gi);
            self.fix_refs();
            self.mark_struct();
            self.commit_now();
        }
    }

    /// The characters, and the settings of the chosen one under them.
    fn characters_panel(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        if list_head(ui, &mut self.panels.find_character, "Search the characters", "New character") {
            self.prompt = Some(Prompt {
                kind: PromptKind::NewChar,
                title: "New character",
                text: format!("Character {}", self.d.characters.len() + 1),
            });
        }
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let mut pick = None;
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for c in self.d.characters.iter().filter(|c| found(&c.name, &self.panels.find_character)) {
                    let row = tree_list::Row::new(egui::Id::unique(("story_character", &c.id)), &c.name).selected(c.id == self.charid);
                    let draw = |ui: &mut egui::Ui, part| match part {
                        tree_list::Part::Picture => {
                            let (r, _) = ui.allocate_exact_size(egui::Vec2::splat(size::ICON), egui::Sense::hover());
                            let ink = canvas::hex_color(&c.color).unwrap_or(TEXT);
                            ui.painter().circle_filled(r.center(), size::ICON / 3.0, ink);
                        }
                        tree_list::Part::Marks => {
                            let n = c.portraits.iter().filter(|p| p.tex.is_some()).count();
                            if n > 0 {
                                mark(ui, crate::pl(format!("{n} portrait(s)")));
                            }
                        }
                        tree_list::Part::Eye | tree_list::Part::Name => {}
                    };
                    if usage::as_one("Character row", || row.show(ui, draw)).row.clicked() {
                        pick = Some(c.id.clone());
                    }
                }
            });
            if let Some(id) = pick {
                self.charid = id;
            }
            match self.d.characters.iter().position(|c| c.id == self.charid) {
                Some(ci) => self.character_ui(ui, ci, cx),
                None => theme::empty_note(ui, "user", "No characters yet", ""),
            }
        });
    }
}

/// The top of a list: a search field and the button that adds one. True when that was pressed.
fn list_head(ui: &mut egui::Ui, find: &mut String, hint: &'static str, add: &str) -> bool {
    let room = vec2(ui.available_width(), size::CONTROL);
    let row = ui.allocate_ui_with_layout(room, egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let pressed = theme::icon_btn(ui, "plus", add).clicked();
        ui.add_sized(vec2(ui.available_width(), size::CONTROL), kit::TextEdit::search(find, hint));
        pressed
    });
    ui.add_space(size::GAP_S);
    row.inner
}

fn mark(ui: &mut egui::Ui, words: String) {
    ui.label(RichText::new(words).size(text::SMALL).color(theme::TEXT_MUTED));
}

fn found(name: &str, search: &str) -> bool {
    name.to_lowercase().contains(&search.trim().to_lowercase())
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/story/tabs/dialogue/docks/tests.rs"]
mod tests;
