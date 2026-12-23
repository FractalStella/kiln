//! The Branches panel: the one place to make, switch, merge, rename and delete branches, with the tags and the changes
//! stored for later under them.
use super::*;
use crate::ui::dialog::{ask_text, confirm};
use crate::ui::{menu, tree_list};

/// What the panel is asking about.
pub(super) enum Ask {
    NewBranch(String),
    Rename { from: String, to: String },
    DeleteBranch(String),
    NewTag { name: String, note: String },
    DeleteTag(String),
    DropStash(usize, String),
}

/// A stash as `vcs::stash_list` names it, "0: On main: note": its place, and what to show.
pub(super) fn stash_parts(listed: &str) -> (usize, &str) {
    let (place, name) = listed.split_once(": ").unwrap_or(("0", listed));
    (place.parse().unwrap_or(0), name)
}

/// A section's name with an add button at its end. True when that was pressed.
fn head(ui: &mut egui::Ui, title: &str, add: &str) -> bool {
    ui.horizontal(|ui| {
        theme::section(ui, title);
        let end = egui::Layout::right_to_left(egui::Align::Center);
        ui.with_layout(end, |ui| !add.is_empty() && theme::icon_btn(ui, "plus", add).clicked()).inner
    })
    .inner
}

/// Below this a row keeps its width for the name: what `marks` offers is in the row's menu too.
const ROOM_FOR_MARKS: f32 = 200.0;

/// A row with a menu, behind its dots and a right click. `marks` draws what stands before the dots, given the room.
fn row(
    ui: &mut egui::Ui,
    kind: &str,
    icon: &str,
    name: &str,
    current: bool,
    marks: impl FnOnce(&mut egui::Ui),
    mut rows: impl FnMut(&mut egui::Ui),
) {
    let row = tree_list::Row::new(ui.scope_id().with((kind, name)), name).height(size::ROW).selected(current);
    let mut marks = Some(marks).filter(|_| ui.available_width() >= ROOM_FOR_MARKS);
    let shown = row.show(ui, |ui, part| match part {
        tree_list::Part::Picture => {
            let (r, _) = ui.allocate_exact_size(egui::Vec2::splat(size::ICON), egui::Sense::hover());
            theme::glyph(ui.painter(), icon, r.center(), theme::TEXT_SECONDARY);
        }
        tree_list::Part::Marks => {
            menu::icon(ui, "dots", &format!("More for {name}"), &mut rows);
            if let Some(marks) = marks.take() {
                marks(ui);
            }
        }
        tree_list::Part::Eye | tree_list::Part::Name => {}
    });
    menu::right_click(&shown.row.on_hover_text(name), rows);
}

/// "2 to push, 1 to pull", or that it is the current one.
fn standing(p: &Project) -> String {
    let parts = [(p.ahead, "to push"), (p.behind, "to pull")];
    let said: Vec<String> = parts.iter().filter(|(n, _)| *n > 0).map(|(n, what)| format!("{n} {what}")).collect();
    if said.is_empty() { "current".into() } else { said.join(", ") }
}

impl Projects {
    pub(super) fn branches_panel(&mut self, ui: &mut egui::Ui, p: &Project) {
        let mut ask = None;
        let mut acts = vec![];
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if head(ui, "Branches", "New branch") {
                ask = Some(Ask::NewBranch(String::new()));
            }
            if self.repo.branches.is_empty() {
                let note = if self.reading.is_some() { "Loading…" } else { "None before the first commit" };
                ui.label(egui::RichText::new(note).color(theme::TEXT_MUTED));
            }
            for (name, current) in &self.repo.branches {
                let mut switch = false;
                let marks = |ui: &mut egui::Ui| {
                    if *current {
                        ui.label(egui::RichText::new(standing(p)).size(theme::text::SMALL).color(theme::TEXT_MUTED));
                    } else {
                        switch = theme::quiet_button(ui, "Switch", "Work on this branch").clicked();
                    }
                };
                row(ui, "git", "git", name, *current, marks, |ui| branch_menu(ui, p, name, *current, &mut ask, &mut acts));
                if switch {
                    acts.push(Act::Checkout(name.clone()));
                }
            }
            ui.add_space(size::GAP_L);
            if head(ui, "Tags", "Tag the last commit") {
                ask = Some(Ask::NewTag { name: String::new(), note: String::new() });
            }
            for name in &self.repo.tags {
                row(
                    ui,
                    "tag",
                    "tag",
                    name,
                    false,
                    |_| {},
                    |ui| {
                        if menu::item(ui, "delete", "Delete tag…").clicked() {
                            ask = Some(Ask::DeleteTag(name.clone()));
                            ui.close();
                        }
                    },
                );
            }
            if self.repo.stashes.is_empty() {
                return;
            }
            ui.add_space(size::GAP_L);
            head(ui, "Stored for later", "");
            for listed in &self.repo.stashes {
                let (place, name) = stash_parts(listed);
                let (mut back, mut back_too) = (false, false);
                let tip = "Put these changes back in your files (git stash pop)";
                let marks = |ui: &mut egui::Ui| {
                    back = theme::quiet_button(ui, "Get back", tip).clicked();
                };
                // Two may have the same note, so its place is part of the row.
                row(ui, &format!("stash {place}"), "archive", name, false, marks, |ui| {
                    if menu::item(ui, "undo", "Get back").on_hover_text(tip).clicked() {
                        back_too = true;
                        ui.close();
                    }
                    if menu::item(ui, "delete", "Delete for good…").clicked() {
                        ask = Some(Ask::DropStash(place, name.to_string()));
                        ui.close();
                    }
                });
                if back || back_too {
                    acts.push(Act::GetBack(place));
                }
            }
        });
        self.acts.extend(acts);
        if ask.is_some() {
            self.ask = ask;
        }
    }

    /// The question the panel asked, until it is answered.
    pub(super) fn branch_windows(&mut self, ctx: &egui::Context, path: &Path) {
        let Some(mut ask) = self.ask.take() else { return };
        let undone = |text: &str| format!("{text}\nThis cannot be undone.");
        let answer = match &mut ask {
            Ask::NewBranch(name) => ask_text(ctx, "New branch", name, "new-branch", "Make and switch"),
            Ask::Rename { from, to } => ask_text(ctx, &format!("Rename {from}"), to, "new-name", "Rename"),
            Ask::NewTag { name, note } => Dialog::new("Tag the last commit").main("Add tag").show(ctx, |ui, buttons| {
                ui.add(theme::kit::TextEdit::singleline(name).hint_text("v1.0").desired_width(f32::INFINITY));
                ui.add(theme::kit::TextEdit::singleline(note).hint_text("Note (optional)").desired_width(f32::INFINITY));
                buttons.off_when(name.trim().is_empty(), "Type a name first");
            }),
            Ask::DeleteBranch(name) => {
                let lost = undone("Commits that are only on this branch can be lost.");
                confirm(ctx, &format!("Delete branch {name}?"), lost, "Delete branch")
            }
            Ask::DeleteTag(name) => {
                confirm(ctx, &format!("Delete tag {name}?"), undone("The commit stays; only the tag goes."), "Delete tag")
            }
            Ask::DropStash(_, name) => {
                confirm(ctx, "Delete the stored changes?", undone(&format!("The changes saved in “{name}” are lost.")), "Delete changes")
            }
        };
        if answer.waiting() {
            self.ask = Some(ask);
            return;
        }
        if answer != Answer::Main {
            return;
        }
        let done = match &ask {
            Ask::NewBranch(name) => net::new_branch(path, name.trim()).map(|_| format!("On {}", name.trim())),
            Ask::Rename { from, to } => vcs::branch_rename(path, from, to.trim()).map(|_| format!("Renamed to {}", to.trim())),
            Ask::DeleteBranch(name) => vcs::branch_delete(path, name).map(|_| format!("Deleted {name}")),
            Ask::NewTag { name, note } => vcs::tag_create(path, name.trim(), note).map(|_| format!("Tagged {}", name.trim())),
            Ask::DeleteTag(name) => vcs::tag_delete(path, name).map(|_| format!("Deleted {name}")),
            Ask::DropStash(place, _) => vcs::stash_drop(path, *place).map(|_| "Deleted the stored changes".into()),
        };
        self.said(done);
    }

    pub(super) fn merge_branch(&mut self, path: &Path, branch: &str) {
        let done = vcs::merge(path, branch).and_then(|merged| match merged {
            vcs::Merged::UpToDate => Ok("Already up to date".to_string()),
            vcs::Merged::FastForward => Ok(format!("Moved up to {branch}")),
            vcs::Merged::Merged(hash) => Ok(format!("Merged {branch} ({hash})")),
            vcs::Merged::Conflicts(files) => {
                self.want = Some(docks::CHANGES);
                anyhow::bail!("Both branches changed {}. Choose what to keep in Changes", files.join(", "))
            }
        });
        self.said(done);
    }
}

fn branch_menu(ui: &mut egui::Ui, p: &Project, name: &str, current: bool, ask: &mut Option<Ask>, acts: &mut Vec<Act>) {
    if !current {
        if menu::item(ui, "git", "Switch to it").on_hover_text("Work on this branch").clicked() {
            acts.push(Act::Checkout(name.to_string()));
            ui.close();
        }
        if menu::item(ui, "merge", &format!("Merge into {}", p.branch))
            .on_hover_text("Bring its commits into the branch you are on")
            .clicked()
        {
            acts.push(Act::Merge(name.to_string()));
            ui.close();
        }
        let tip = "Put your own commits on top of this branch (git rebase). Only for commits you have not pushed";
        if menu::item(ui, "up", &format!("Rebase {} onto it", p.branch)).on_hover_text(tip).clicked() {
            acts.push(Act::Rebase(name.to_string()));
            ui.close();
        }
        ui.separator();
    }
    if menu::item(ui, "pencil", "Rename…").clicked() {
        *ask = Some(Ask::Rename { from: name.to_string(), to: name.to_string() });
        ui.close();
    }
    if !current && menu::item(ui, "delete", "Delete branch…").clicked() {
        *ask = Some(Ask::DeleteBranch(name.to_string()));
        ui.close();
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/git/tabs/projects/branches_ui/tests.rs"]
mod tests;
