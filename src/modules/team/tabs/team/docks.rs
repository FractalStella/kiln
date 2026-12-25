//! Team's panels on the shared dock host: the chosen person, who is free, and who can open the project.
use super::table::AVATAR_SMALL;
use super::{BLOCKED, TeamTab};
use crate::modules::git::tabs::projects::remote;
use crate::team::Member;
use crate::theme::{self, size};
use crate::ui::dock::PanelTab;
use crate::ui::dock::host::{Content, Host};
use crate::ui::dock::tree::{Axis, Drop, Node, Side, Tree};
use eframe::egui::{self, Align, Layout, RichText};

pub(super) const PERSON: &str = "person";
pub(super) const WHO: &str = "who";
pub(super) const ACCESS: &str = "access";
/// The panels under the list start tall enough for a heading and a few people.
const UNDER_H: f32 = 260.0;
/// Who is free needs the width of its days; the access list the rest.
const WHO_SHARE: f32 = 0.64;

pub(super) fn panels(person: &str) -> [(&str, PanelTab<'_>); 3] {
    [
        (PERSON, PanelTab { glyph: "user", name: person, colour: theme::GROUP_3 }),
        (WHO, PanelTab { glyph: "calendar", name: "Who is free", colour: theme::GROUP_3 }),
        (ACCESS, PanelTab { glyph: "git", name: "Can open the project", colour: theme::GROUP_3 }),
    ]
}

pub(super) fn host<'a>(panels: &'a [(&'a str, PanelTab<'a>)]) -> Host<'a> {
    Host { module: "team", panels, column: size::DOCK_MEDIUM, row: size::DOCK_BOTTOM, fixed: 0.0 }
}

pub(super) fn default_tree() -> Tree {
    let mut t = Tree::default();
    t.set_edge(Side::Right, Node::tabs(&[PERSON]), size::DOCK_SIDE.default);
    let under = vec![(WHO_SHARE, Node::tabs(&[WHO])), (1.0 - WHO_SHARE, Node::tabs(&[ACCESS]))];
    t.set_edge(Side::Bottom, Node::Split { axis: Axis::Row, kids: under }, UNDER_H);
    t
}

/// Where a hidden panel comes back when the place it had is gone: beside its neighbour under the list, else at its edge.
pub(super) fn home(t: &Tree, panel: &str) -> Drop {
    match panel {
        PERSON => Drop::Edge(Side::Right),
        WHO if t.docked(ACCESS) => Drop::beside(ACCESS, Side::Left),
        ACCESS if t.docked(WHO) => Drop::beside(WHO, Side::Right),
        _ => Drop::Edge(Side::Bottom),
    }
}

pub(super) struct Panels<'a> {
    pub tab: &'a mut TeamTab,
    /// The sides with nothing to show now, by `Side` as a number.
    pub away: [bool; 4],
}

impl Content for Panels<'_> {
    fn body(&mut self, ui: &mut egui::Ui, panel: &str) {
        egui::Frame::NONE.inner_margin(egui::Margin::same(size::INSET as i8)).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).id_salt(("team", panel)).show(ui, |ui| match panel {
                PERSON => {
                    let readable = self.tab.blocked.is_none();
                    theme::enabled_group(ui, readable, BLOCKED, |ui| self.tab.person_page(ui));
                }
                WHO => self.tab.free_page(ui),
                _ => self.tab.access_list(ui),
            });
        });
    }
    fn shows(&self, panel: &str) -> bool {
        self.tab.relevant(panel)
    }
    fn hides(&self, side: Side) -> bool {
        self.away[side as usize]
    }
}

/// Less room than this shows nothing of the note but its dots.
const LEAST_NOTE: f32 = size::ROW * 1.5;

/// A button that adds people, grey while the list cannot be read. True when it was pressed.
fn adds(ui: &mut egui::Ui, readable: bool, button: impl FnOnce(&mut egui::Ui) -> egui::Response) -> bool {
    theme::enabled_group(ui, readable, BLOCKED, button).inner.clicked()
}

/// One row of the access list: who, and what stands at the right.
fn person_row(ui: &mut egui::Ui, m: &Member, name: &str, note: &str, end: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        crate::ui::avatar::show(ui, AVATAR_SMALL, &m.name, m.colour);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            end(ui);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let shown = ui.add(egui::Label::new(name).truncate());
                if note.is_empty() {
                    return;
                }
                shown.on_hover_text(note);
                if ui.available_width() >= LEAST_NOTE {
                    ui.add(egui::Label::new(RichText::new(note).color(theme::TEXT_MUTED)).truncate());
                }
            });
        });
    });
}

impl TeamTab {
    /// Whether a panel has anything to say now: an empty one takes no room.
    pub(super) fn relevant(&self, panel: &str) -> bool {
        match panel {
            PERSON => self.shown_person().is_some(),
            WHO => self.work.folder.is_some() && !self.team.members.is_empty(),
            _ => self.slug().is_some() || !self.not_brought().is_empty(),
        }
    }

    /// People from the earlier list who are not in this one.
    pub(super) fn not_brought(&self) -> Vec<&Member> {
        self.earlier.iter().filter(|p| self.team.find(p).is_none()).collect()
    }

    fn access_list(&mut self, ui: &mut egui::Ui) {
        // It shares its edge with Who is free, so it can be on screen with nothing to list.
        if !self.relevant(ACCESS) {
            theme::empty_note(ui, "git", "Nobody to add", "A project on GitHub lists who can open it here");
            return;
        }
        let mut join: Vec<Member> = Vec::new();
        let readable = self.blocked.is_none();
        if let Some(slug) = self.slug() {
            let busy = self.fetching.is_some();
            let mut ask = false;
            let line = egui::vec2(ui.available_width(), size::ROW);
            // The button first, so a long name is cut and never pushes it out of the panel.
            ui.allocate_ui_with_layout(line, Layout::right_to_left(Align::Center), |ui| {
                if busy {
                    ui.spinner();
                } else if self.access.is_some() {
                    ask = theme::icon_btn(ui, "refresh", "Ask GitHub again who can open it").clicked();
                } else {
                    ask = theme::btn(ui, "Ask GitHub who can open it").clicked();
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(egui::Label::new(RichText::new(slug).color(theme::TEXT_SECONDARY)).truncate());
                });
            });
            if ask {
                self.ask_github(ui.ctx());
            }
            if let Some(remote::People { list: people, only_committed }) = &self.access {
                if *only_committed {
                    let say = "GitHub shows who can open the project only to those who may push. These people committed to it.";
                    theme::note(ui, theme::Tone::Gold, say);
                }
                if people.is_empty() {
                    ui.label(RichText::new("GitHub lists nobody.").color(theme::TEXT_MUTED));
                }
                for p in people {
                    let here = self.team.find(p).map(|i| &self.team.members[i]);
                    let note = here.map_or("Not in the team", |m| m.name.as_str());
                    person_row(ui, here.unwrap_or(p), &p.github, note, |ui| {
                        if here.is_some() {
                            ui.label(RichText::new("In the team").color(theme::TEXT_MUTED));
                        } else if adds(ui, readable, |ui| theme::btn(ui, "Add to team")) {
                            join.push(p.clone());
                        }
                    });
                }
                let whom = if *only_committed { "Everyone in this list" } else { "Everyone with access to this repository" };
                if people.iter().filter(|p| self.team.find(p).is_none()).count() > 1
                    && adds(ui, readable, |ui| theme::quiet_button(ui, "Add everyone", whom))
                {
                    join.extend(people.iter().cloned());
                }
            }
        }
        let earlier = self.not_brought();
        if !earlier.is_empty() {
            theme::section(ui, "Worked with before");
            for p in &earlier {
                person_row(ui, p, &p.name, &p.role, |ui| {
                    if adds(ui, readable, |ui| theme::btn(ui, "Add to team")) {
                        join.push((*p).clone());
                    }
                });
            }
            let bring = |ui: &mut egui::Ui| theme::quiet_button(ui, "Bring my earlier list", "Copies the people you saved before");
            if earlier.len() > 1 && adds(ui, readable, bring) {
                join.extend(earlier.iter().map(|p| (*p).clone()));
            }
        }
        for p in join {
            self.team.add(p);
        }
    }
}
