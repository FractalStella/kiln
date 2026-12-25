//! Notes' panels on the shared dock host (crate::ui::dock::host): the notes and tags at the left, the open note's links,
//! outline and properties at the right.
use super::{Note, NoteDrag, Notes, actions, links, tags};
use crate::formats::md;
use crate::theme::{self, kit, size, text};
use crate::ui::dock::PanelTab;
use crate::ui::dock::host::{self, Content, Host};
use crate::ui::dock::tree::{Axis, Drop, Node, Side, Tree};
use crate::ui::{menu, tree_list};
use eframe::egui::{self, Sense, vec2};
use std::collections::BTreeMap;

pub(super) const NOTES: &str = "notes";
const TAGS: &str = "tags";
const LINKS: &str = "links";
const OUTLINE: &str = "outline";
pub(super) const PROPERTIES: &str = "properties";
const PANELS: [(&str, PanelTab<'static>); 5] = [
    (NOTES, PanelTab { glyph: "note", name: "Notes", colour: theme::GROUP_2 }),
    (TAGS, PanelTab { glyph: "tag", name: "Tags", colour: theme::GROUP_4 }),
    (LINKS, PanelTab { glyph: "link", name: "Links", colour: theme::GROUP_6 }),
    (OUTLINE, PanelTab { glyph: "heading", name: "Outline", colour: theme::GROUP_6 }),
    (PROPERTIES, PanelTab { glyph: "gear", name: "Properties", colour: theme::GROUP_5 }),
];
pub(super) const HOST: Host<'static> =
    Host { module: actions::TAB, panels: &PANELS, column: size::DOCK_MEDIUM, row: size::DOCK_BOTTOM, fixed: 0.0 };
/// The links and outline get most of the right column, the properties the rest.
const LINKS_SHARE: f32 = 0.6;
/// What the list needs to be usable: the search field and three rows.
const LEAST_LIST: f32 = size::CONTROL + size::GAP_S + size::ROW * 3.0 + size::INSET * 2.0;

/// Notes and tags in one dock at the left, links and outline above properties at the right.
pub(super) fn default_tree() -> Tree {
    let mut t = Tree::default();
    t.set_edge(Side::Left, Node::tabs(&[NOTES, TAGS]), size::DOCK_MEDIUM.default);
    let kids = vec![(LINKS_SHARE, Node::tabs(&[LINKS, OUTLINE])), (1.0 - LINKS_SHARE, Node::tabs(&[PROPERTIES]))];
    t.set_edge(Side::Right, Node::Split { axis: Axis::Column, kids }, size::DOCK_SIDE.default);
    t
}

/// Where a hidden panel comes back when the place it had is gone: a tab with its neighbour, else at its edge.
fn home(t: &Tree, panel: &str) -> Drop {
    let family: &[&str] = match panel {
        NOTES | TAGS => &[NOTES, TAGS],
        LINKS | OUTLINE => &[LINKS, OUTLINE],
        _ => &[PROPERTIES],
    };
    if let Some(other) = family.iter().find(|p| **p != panel && t.docked(p)) {
        return Drop::Into(other.to_string());
    }
    match panel {
        NOTES | TAGS => Drop::Edge(Side::Left),
        PROPERTIES => [LINKS, OUTLINE].iter().find(|p| t.docked(p)).map_or(Drop::Edge(Side::Right), |p| Drop::beside(p, Side::Bottom)),
        _ if t.docked(PROPERTIES) => Drop::beside(PROPERTIES, Side::Top),
        _ => Drop::Edge(Side::Right),
    }
}

/// A layout saved before there was an Outline gets it as a tab beside Links.
pub(super) fn adopt_outline(ctx: &egui::Context) {
    HOST.adopt(ctx, default_tree, OUTLINE, |t| home(t, OUTLINE));
}

/// The module menu's panels.
pub(super) fn panel_rows(ui: &mut egui::Ui) {
    menu::sub(ui, "docks", "Panels", |ui| {
        HOST.show_rows(ui, default_tree, home, |_| "");
        ui.separator();
        HOST.reset_row(ui, default_tree);
    });
}

/// Brings a panel in front wherever it is, shut or folded.
pub(super) fn bring(ctx: &egui::Context, panel: &str) {
    HOST.bring(ctx, default_tree, panel, |t| home(t, panel));
}

impl Content for Notes {
    fn body(&mut self, ui: &mut egui::Ui, panel: &str) {
        egui::Frame::NONE.inner_margin(egui::Margin::same(size::INSET as i8)).show(ui, |ui| match panel {
            NOTES => self.list_panel(ui),
            TAGS => self.tags_panel(ui),
            LINKS => self.links_panel(ui),
            OUTLINE => self.outline_panel(ui),
            _ => self.properties_panel(ui),
        });
    }
    fn least_body(&self, panel: &str) -> f32 {
        if panel == NOTES { LEAST_LIST } else { host::LEAST_BODY }
    }
}

/// A heading of the list or of a panel's section, with a count at its right.
fn heading(ui: &mut egui::Ui, words: &str, count: usize) -> egui::Response {
    ui.add_space(size::GAP_M);
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(words).size(text::SMALL).color(theme::TEXT_MUTED));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(count.to_string()).size(text::SMALL).color(theme::TEXT_MUTED));
        });
    })
    .response
}

/// The line around a row or heading a dragged note would be dropped on.
fn drop_mark(ui: &egui::Ui, rect: egui::Rect) {
    ui.painter().rect_stroke(rect, theme::look::ROUND, egui::Stroke::new(1.5, theme::ACCENT), egui::StrokeKind::Inside);
}

impl Notes {
    fn list_panel(&mut self, ui: &mut egui::Ui) {
        let top = vec2(ui.available_width(), size::CONTROL);
        ui.allocate_ui_with_layout(top, egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // Where the new note goes is said before it is made.
            let folder = self.doc.notes.get(self.cur).map_or("", |n| n.folder.trim());
            let tip = if folder.is_empty() {
                actions::tip(&actions::NEW)
            } else {
                format!("{}: it goes in {folder}", actions::tip(&actions::NEW))
            };
            if theme::icon_btn(ui, "plus", &tip).clicked() {
                self.todo.push(actions::NEW.id);
            }
            let tip = format!("{}: a group for notes. Drag notes onto it", actions::tip(&actions::NEW_FOLDER));
            if theme::icon_btn(ui, "folder", &tip).clicked() {
                self.todo.push(actions::NEW_FOLDER.id);
            }
            let room = vec2(ui.available_width(), size::CONTROL);
            ui.add_sized(room, kit::TextEdit::search(&mut self.search, "Search notes"));
        });
        ui.add_space(size::GAP_S);
        if let Some(t) = self.tag.clone()
            && ui
                .add(kit::Button::selectable(true, format!("#{t}  \u{d7}")))
                .on_hover_text("Only notes with this tag show. Click to show all")
                .clicked()
        {
            self.tag = None;
        }
        self.new_folder_field(ui);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.tree(ui));
    }

    /// The name of a folder being made. Leaving the field keeps what was typed; Esc drops it.
    fn new_folder_field(&mut self, ui: &mut egui::Ui) {
        let Some(mut name) = self.new_folder.take() else { return };
        let e = ui.add(
            kit::TextEdit::singleline(&mut name)
                .id(egui::Id::unique("notes_new_folder"))
                .hint_text("Folder name, then Enter")
                .desired_width(f32::INFINITY),
        );
        if e.lost_focus() {
            if !theme::esc_pressed(ui.ctx()) {
                self.add_folder(&name);
            }
            return;
        }
        if !e.has_focus() {
            e.request_focus();
        }
        self.new_folder = Some(name);
    }

    fn tree(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 0.0;
        if self.doc.notes.is_empty() && self.doc.folders.is_empty() {
            return;
        }
        let shown = self.shown();
        let needle = self.search.trim().to_lowercase();
        let filtering = !needle.is_empty() || self.tag.is_some();
        let mut moved: Option<(usize, String)> = None;
        let mut gone: Option<String> = None;
        let pinned: Vec<usize> = shown.iter().copied().filter(|i| self.doc.notes[*i].pinned).collect();
        if !pinned.is_empty() {
            heading(ui, "Pinned", pinned.len());
            for i in &pinned {
                self.note_row(ui, *i, 0, &needle);
            }
        }
        if !self.doc.notes.is_empty() {
            let from_folder = egui::DragAndDrop::payload::<NoteDrag>(ui.ctx())
                .is_some_and(|d| self.doc.notes.get(d.0).is_some_and(|n| !n.folder.trim().is_empty()));
            let (words, count) = if from_folder {
                ("Move out of folders", self.doc.notes.len())
            } else if filtering {
                ("Found", shown.len())
            } else {
                ("All notes", self.doc.notes.len())
            };
            let r = heading(ui, words, count);
            if from_folder {
                if r.dnd_hover_payload::<NoteDrag>().is_some() {
                    drop_mark(ui, r.rect);
                }
                if let Some(d) = r.dnd_release_payload::<NoteDrag>() {
                    moved = Some((d.0, String::new()));
                }
            }
        }
        for folder in self.all_folders() {
            let inside: Vec<usize> =
                shown.iter().copied().filter(|i| !self.doc.notes[*i].pinned && self.doc.notes[*i].folder.trim() == folder).collect();
            if inside.is_empty() && filtering {
                continue;
            }
            let id = egui::Id::unique(("notes_folder", &folder));
            let mut open = ui.data_mut(|d| d.get_persisted::<bool>(id)).unwrap_or(true);
            let shown_row = tree_list::Row::new(id, &folder).fold(Some(open), "Fold the folder").show(ui, |ui, part| match part {
                tree_list::Part::Picture => {
                    let (r, _) = ui.allocate_exact_size(egui::Vec2::splat(size::ICON), Sense::hover());
                    theme::glyph(ui.painter(), "folder", r.center(), theme::TEXT_MUTED);
                }
                tree_list::Part::Marks => {
                    ui.label(egui::RichText::new(inside.len().to_string()).size(text::SMALL).color(theme::TEXT_MUTED));
                }
                tree_list::Part::Eye | tree_list::Part::Name => {}
            });
            let r = shown_row.row;
            if shown_row.fold_clicked || r.clicked() {
                open = !open;
                ui.data_mut(|d| d.insert_persisted(id, open));
            }
            if r.dnd_hover_payload::<NoteDrag>().is_some() {
                drop_mark(ui, r.rect);
            }
            if let Some(d) = r.dnd_release_payload::<NoteDrag>() {
                moved = Some((d.0, folder.clone()));
            }
            menu::right_click(&r, |ui| {
                if menu::item(ui, "plus", "New note in this folder").clicked() {
                    self.new_in = Some(folder.clone());
                    self.todo.push(actions::NEW.id);
                    ui.data_mut(|d| d.insert_persisted(id, true));
                    ui.close();
                }
                // Not red: nothing is lost.
                if menu::thing(ui, "delete", theme::TOOL, "Remove folder").on_hover_text("Its notes are kept").clicked() {
                    gone = Some(folder.clone());
                    ui.close();
                }
            });
            if open {
                for i in &inside {
                    self.note_row(ui, *i, 1, &needle);
                }
                if inside.is_empty() {
                    ui.label(egui::RichText::new("Drag notes here").size(text::SMALL).color(theme::TEXT_MUTED));
                }
            }
        }
        let loose = |n: &Note| !n.pinned && n.folder.trim().is_empty();
        let loose: Vec<usize> = shown.iter().copied().filter(|i| loose(&self.doc.notes[*i])).collect();
        for i in loose {
            self.note_row(ui, i, 0, &needle);
        }
        if let Some((i, to)) = moved
            && let Some(n) = self.doc.notes.get_mut(i)
        {
            n.folder = to;
        }
        if let Some(g) = gone {
            self.doc.folders.retain(|x| *x != g);
            for n in &mut self.doc.notes {
                if n.folder.trim() == g {
                    n.folder.clear();
                }
            }
        }
    }

    fn note_row(&mut self, ui: &mut egui::Ui, i: usize, depth: usize, needle: &str) {
        let Some(n) = self.doc.notes.get(i) else { return };
        let title = if n.title.trim().is_empty() { "Untitled".to_string() } else { n.title.clone() };
        let row = tree_list::Row::new(egui::Id::unique(("notes_row", i)), &title)
            .depth(depth)
            .fold(None, "")
            .selected(i == self.cur)
            .show(ui, |_, _| {})
            .row;
        row.dnd_set_drag_payload(NoteDrag(i));
        if (row.clicked() || row.secondary_clicked()) && self.cur != i {
            self.cur = i;
            self.end_naming();
        }
        menu::right_click(&row, |ui| self.note_menu(ui, i));
        if !needle.is_empty()
            && let Some((line, at)) = self.doc.notes.get(i).and_then(|n| super::format::snippet(&n.text, needle))
        {
            let font = egui::FontId::proportional(text::SMALL);
            let plain = egui::TextFormat { font_id: font.clone(), color: theme::TEXT_MUTED, ..Default::default() };
            let hit = egui::TextFormat { color: theme::TEXT, background: theme::TEXT_SELECTION, ..plain.clone() };
            let mut job = egui::text::LayoutJob::default();
            job.append(&line[..at.start], 0.0, plain.clone());
            job.append(&line[at.clone()], 0.0, hit);
            job.append(&line[at.end..], 0.0, plain);
            ui.label(job);
        }
    }

    fn note_menu(&mut self, ui: &mut egui::Ui, i: usize) {
        let folders = self.all_folders();
        let Some(n) = self.doc.notes.get_mut(i) else { return };
        if actions::row(ui, "rename", &actions::RENAME).clicked() {
            self.cur = i;
            self.todo.push(actions::RENAME.id);
            ui.close();
        }
        if menu::item(ui, "pin", if n.pinned { "Unpin" } else { "Pin to the top" }).clicked() {
            n.pinned = !n.pinned;
            ui.close();
        }
        if !folders.is_empty() {
            menu::sub(ui, "folder", "Move to folder", |ui| {
                if menu::item(ui, "none", "No folder").clicked() {
                    n.folder.clear();
                    ui.close();
                }
                for f in &folders {
                    if menu::item(ui, "", f).clicked() {
                        n.folder = f.clone();
                        ui.close();
                    }
                }
            });
        }
        if actions::row(ui, "delete", &actions::DELETE).clicked() {
            self.cur = i;
            self.todo.push(actions::DELETE.id);
            ui.close();
        }
    }

    fn tags_panel(&mut self, ui: &mut egui::Ui) {
        let mut all: BTreeMap<String, usize> = BTreeMap::new();
        for t in self.index().tags.iter().flatten() {
            *all.entry(t.clone()).or_default() += 1;
        }
        if all.is_empty() {
            theme::empty_note(ui, "tag", "No tags yet", "Write #word anywhere in a note");
            return;
        }
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (t, n) in &all {
                    let on = self.tag.as_ref() == Some(t);
                    let words = egui::RichText::new(format!("#{t}  {n}")).size(text::SMALL);
                    if ui.add(kit::Button::selectable(on, words)).on_hover_text("Show only the notes with this tag").clicked() {
                        self.tag = if on { None } else { Some(t.clone()) };
                        if !on {
                            bring(ui.ctx(), NOTES);
                        }
                    }
                }
            });
        });
    }

    fn links_panel(&mut self, ui: &mut egui::Ui) {
        let Some(n) = self.doc.notes.get(self.cur) else { return };
        let out = links(&n.text);
        let back: Vec<(usize, String)> = self.backlinks(self.cur).into_iter().map(|i| (i, self.doc.notes[i].title.clone())).collect();
        let mut open = None;
        let mut go = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            heading(ui, "Links in this note", out.len());
            if out.is_empty() {
                ui.label(egui::RichText::new("Write [[Another note]] to link to it.").size(text::SMALL).color(theme::TEXT_MUTED));
            }
            for (k, l) in out.iter().enumerate() {
                let kind = if self.find(l).is_some() { "Note" } else { "Not written yet" };
                if link_row(ui, ("notes_out", k), l, kind).clicked() {
                    go = Some(l.clone());
                }
            }
            heading(ui, "Mentioned in", back.len());
            if back.is_empty() {
                ui.label(egui::RichText::new("No other note links here yet.").size(text::SMALL).color(theme::TEXT_MUTED));
            }
            for (k, (i, t)) in back.iter().enumerate() {
                let title = if t.trim().is_empty() { "Untitled" } else { t };
                // By place, not by name: two notes may share one.
                if link_row(ui, ("notes_back", k), title, "Note").clicked() {
                    open = Some(*i);
                }
            }
        });
        if go.is_some() {
            self.go = go;
        }
        if let Some(i) = open {
            self.cur = i;
            self.end_naming();
        }
    }

    /// The headings of the open note, each indented by its level; a click goes there.
    fn outline_panel(&mut self, ui: &mut egui::Ui) {
        let Some(n) = self.doc.notes.get(self.cur) else { return };
        let heads = md::headings(&n.text);
        if heads.is_empty() {
            theme::empty_note(ui, "heading", "No headings", "Start a line with # to make one");
            return;
        }
        let top = heads.iter().map(|h| h.level).min().unwrap_or(1);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (k, h) in heads.iter().enumerate() {
                let row = tree_list::Row::new(egui::Id::unique(("notes_head", k)), &h.words)
                    .depth(usize::from(h.level - top))
                    .fold(None, "")
                    .show(ui, |_, _| {})
                    .row;
                if row.clicked() {
                    self.jump = Some(k);
                }
            }
        });
    }

    /// The open note's name, which F2 and a new note put the caret in.
    pub(super) fn name_field(&mut self, ui: &mut egui::Ui) {
        let Some(n) = self.doc.notes.get_mut(self.cur) else { return };
        let before = (n.id, n.title.clone());
        let out = kit::TextEdit::singleline(&mut n.title)
            .id(egui::Id::unique("notes_title"))
            .hint_text("Untitled")
            .desired_width(f32::INFINITY)
            .show(ui);
        if std::mem::take(&mut self.focus_name) {
            // All of it selected, so that typing replaces "New note".
            let mut state = out.state;
            let at = |i| egui::text::CCursor::new(egui::text::CharIndex(i));
            state.cursor.set_char_range(Some(egui::text::CCursorRange::two(at(0), at(n.title.chars().count()))));
            state.store(ui.ctx(), out.response.id);
            out.response.request_focus();
        }
        let lost = out.response.lost_focus();
        if (out.response.has_focus() || out.response.changed()) && self.renaming.as_ref().is_none_or(|r| r.0 != before.0) {
            self.finish_rename();
            self.renaming = Some(before);
        }
        if lost {
            self.naming = false;
            self.finish_rename();
        }
    }

    fn properties_panel(&mut self, ui: &mut egui::Ui) {
        if self.doc.notes.is_empty() {
            return;
        }
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            kit::prop_row(ui, "Name", "What the list shows and [[links]] point at", |ui| self.name_field(ui));
            if let Some(name) = self.doc.notes.get(self.cur).map(|n| n.title.clone())
                && !name.trim().is_empty()
                && self.doc.notes.iter().filter(|n| super::same_name(&n.title, &name)).count() > 1
            {
                let words = "Another note has this name. A link opens the first one.";
                ui.label(egui::RichText::new(words).size(text::SMALL).color(theme::TEXT_MUTED));
            }
            let Some(n) = self.doc.notes.get_mut(self.cur) else { return };
            kit::prop_row(ui, "Folder", "", |ui| {
                ui.add(kit::TextEdit::singleline(&mut n.folder).hint_text("None").desired_width(f32::INFINITY));
            });
            kit::prop_row(ui, "Pinned", "Keeps the note at the top of the list", |ui| {
                kit::checkbox(ui, &mut n.pinned, "").on_hover_text("Pinned to the top");
            });
            let mine = tags(&n.text);
            if !mine.is_empty() {
                kit::prop_row(ui, "Tags", "", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for t in mine {
                            let words = egui::RichText::new(format!("#{t}")).size(text::SMALL);
                            if ui.add(kit::Button::new(words)).on_hover_text("Show only the notes with this tag").clicked() {
                                self.tag = Some(t);
                                bring(ui.ctx(), NOTES);
                            }
                        }
                    });
                });
            }
        });
    }
}

/// A note that is linked: its icon, its name and what it is.
fn link_row(ui: &mut egui::Ui, id: (&str, usize), name: &str, kind: &str) -> egui::Response {
    tree_list::Row::new(egui::Id::unique(id), name)
        .show(ui, |ui, part| match part {
            tree_list::Part::Picture => {
                let (r, _) = ui.allocate_exact_size(egui::Vec2::splat(size::ICON), Sense::hover());
                theme::glyph(ui.painter(), "note", r.center(), theme::TEXT_MUTED);
            }
            tree_list::Part::Marks => {
                ui.label(egui::RichText::new(kind).size(text::SMALL).color(theme::TEXT_MUTED));
            }
            tree_list::Part::Eye | tree_list::Part::Name => {}
        })
        .row
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/notes/tabs/notes/docks/tests.rs"]
mod tests;
