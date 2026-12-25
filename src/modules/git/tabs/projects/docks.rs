//! Git Tracker's panels on the shared dock host (crate::ui::dock::host). The projects and branches stand at the left, the
//! changes with the commit form beside them, and the history with what GitHub and a release need along the bottom. What
//! changed in the selected file is the work itself, so it gets the room that is left.
use super::*;
use crate::ui::dock::PanelTab;
use crate::ui::dock::host::{self, Content, Host};
use crate::ui::dock::tree::{Axis, Drop, Node, Side, Tree};
use crate::ui::menu;

pub(super) const PROJECTS: &str = "projects";
pub(super) const BRANCHES: &str = "branches";
pub(super) const CHANGES: &str = "changes";
pub(super) const HISTORY: &str = "history";
pub(super) const ISSUES: &str = "issues";
pub(super) const RELEASE: &str = "release";
pub(super) const OUTPUT: &str = "output";

/// Every panel: its tab, the side it belongs to and what it is for (the Panels menu's tip).
const PANELS: [(&str, PanelTab<'static>, Side, &str); 7] = [
    (PROJECTS, tab("layers", "Projects", theme::GROUP_2), Side::Left, "Every project on this computer, and yours on GitHub"),
    (BRANCHES, tab("git", "Branches", theme::GROUP_4), Side::Left, "Branches, tags and the changes stored for later"),
    (CHANGES, tab("edit", "Changes", theme::GROUP_3), Side::Left, "The files you changed, and the commit"),
    (HISTORY, tab("history", "History", theme::GROUP_6), Side::Bottom, "The commits of every branch"),
    (ISSUES, tab("note", "Issues", theme::GROUP_7), Side::Bottom, "Open issues and pull requests on GitHub"),
    (RELEASE, tab("export", "Release", theme::GROUP_1), Side::Bottom, "Build, itch.io, stores, changelog"),
    (OUTPUT, tab("text", "Output", theme::GROUP_5), Side::Bottom, "What the last task printed"),
];

const TABS: [(&str, PanelTab<'static>); PANELS.len()] = {
    let mut out = [(PANELS[0].0, PANELS[0].1); PANELS.len()];
    let mut n = 0;
    while n < PANELS.len() {
        out[n] = (PANELS[n].0, PANELS[n].1);
        n += 1;
    }
    out
};

/// Two columns stand at the left. At their least, both fit beside the work in a window 1024 wide.
const COLUMN: size::DockSize = size::DockSize { default: 310.0, min: 160.0, max: 420.0 };
const ROW: size::DockSize = size::DockSize { default: 260.0, min: 150.0, max: 480.0 };
const HOST: Host<'static> = Host { module: "projects", panels: &TABS, column: COLUMN, row: ROW, fixed: 0.0 };
/// The files with their folders need more width than the branches.
const NAMES_SHARE: f32 = 0.42;
/// The commit form, and three files above it.
const LEAST_CHANGES: f32 = size::CONTROL * 8.0 + size::ROW * 3.0;
const LEAST_LIST: f32 = size::CONTROL + size::ROW * 3.0;

const fn tab(glyph: &'static str, name: &'static str, colour: Color32) -> PanelTab<'static> {
    PanelTab { glyph, name, colour }
}

fn default_tree() -> Tree {
    let mut t = Tree::default();
    let kids = vec![(NAMES_SHARE, Node::tabs(&[PROJECTS, BRANCHES])), (1.0 - NAMES_SHARE, Node::tabs(&[CHANGES]))];
    t.set_edge(Side::Left, Node::Split { axis: Axis::Row, kids }, COLUMN.default * 2.0);
    t.set_edge(Side::Bottom, Node::tabs(&[HISTORY, ISSUES, RELEASE, OUTPUT]), ROW.default);
    t
}

/// Where a hidden panel comes back when the place it had is gone: with another one of its side, or at that side. The
/// changes always get a column of their own.
fn home(t: &Tree, panel: &str) -> Drop {
    let side = PANELS.iter().find(|p| p.0 == panel).map_or(Side::Bottom, |p| p.2);
    let beside = PANELS.iter().find(|p| p.2 == side && p.0 != panel && p.0 != CHANGES && t.docked(p.0));
    match beside {
        Some(p) if panel != CHANGES => Drop::Into(p.0.to_string()),
        _ => Drop::Edge(side),
    }
}

impl Content for Projects {
    fn body(&mut self, ui: &mut egui::Ui, panel: &str) {
        egui::Frame::NONE.inner_margin(egui::Margin::same(size::INSET as i8)).show(ui, |ui| match panel {
            PROJECTS => self.list_panel(ui),
            OUTPUT => self.output_panel(ui),
            _ => self.project_panel(ui, panel),
        });
    }
    fn count(&self, panel: &str) -> usize {
        match panel {
            CHANGES if self.open_git().is_some() => self.commit.count().unwrap_or_default(),
            ISSUES => self.issues.as_ref().and_then(|i| i.as_ref().ok()).map_or(0, Vec::len),
            _ => 0,
        }
    }
    fn shows(&self, panel: &str) -> bool {
        match panel {
            // The project you work in is the only one, until all of them are asked for.
            PROJECTS => self.local.is_none() || self.everything,
            ISSUES => self.open_project().is_some_and(|p| github::github_slug(&p.remote).is_some()),
            RELEASE => self.open_project().is_some_and(|p| p.kind == Kind::Godot),
            OUTPUT => !self.log.is_empty(),
            HISTORY => self.open_project().is_some(),
            _ => true,
        }
    }
    /// Without a project the work area says how to get one, and the panels would only repeat that there is none. What
    /// a task printed stays: a clone runs before its project is here.
    fn hides(&self, side: Side) -> bool {
        self.open_project().is_none()
            && match side {
                Side::Left => self.list.is_empty() && self.cloud.is_empty(),
                Side::Bottom => self.log.is_empty(),
                _ => true,
            }
    }
    fn least_body(&self, panel: &str) -> f32 {
        match panel {
            CHANGES => LEAST_CHANGES,
            PROJECTS | BRANCHES => LEAST_LIST,
            _ => host::LEAST_BODY,
        }
    }
}

impl Projects {
    /// The panels around the selected file, which goes in what is left.
    pub(super) fn docks_ui(&mut self, ui: &mut egui::Ui) {
        if let Some(panel) = self.want.take() {
            HOST.bring(ui.ctx(), default_tree, panel, |t| home(t, panel));
        }
        HOST.show(ui, default_tree, false, self);
    }

    /// The Panels rows of the module's menu.
    pub(super) fn panel_rows(ui: &mut egui::Ui) {
        menu::sub(ui, "docks", "Panels", |ui| {
            HOST.show_rows(ui, default_tree, home, |panel| PANELS.iter().find(|p| p.0 == panel).map_or("", |p| p.3));
            ui.separator();
            HOST.reset_row(ui, default_tree);
        });
    }

    /// A panel about the selected project.
    fn project_panel(&mut self, ui: &mut egui::Ui, panel: &str) {
        let Some(p) = self.open_project().cloned() else {
            theme::empty_note(ui, "folder", "No project here", "");
            return;
        };
        // A game can be built before it is tracked.
        if panel == RELEASE {
            return self.release_panel(ui, &p);
        }
        if !p.is_git {
            if p.read {
                theme::empty_note(ui, "git", "Not tracked with git", "");
            } else {
                ui.label(egui::RichText::new("Loading…").color(theme::TEXT_MUTED));
            }
            return;
        }
        match panel {
            BRANCHES => self.branches_panel(ui, &p),
            CHANGES => self.commit.changes_panel(ui),
            HISTORY => self.history_panel(ui),
            _ => self.issues_panel(ui),
        }
    }

    fn output_panel(&mut self, ui: &mut egui::Ui) {
        let mut clear = false;
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(if self.job.is_some() { "Working…" } else { "Finished" }).color(theme::TEXT_MUTED));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                clear = self.job.is_none() && theme::quiet_button(ui, "Close", "Empty the output and hide it").clicked();
            });
        });
        egui::ScrollArea::vertical().stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
            for l in self.log.iter().rev().take(400).rev() {
                ui.label(egui::RichText::new(l).monospace().size(theme::text::BODY).color(theme::TEXT_SECONDARY));
            }
        });
        if clear {
            self.log.clear();
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/git/tabs/projects/docks/tests.rs"]
mod tests;
