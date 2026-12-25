//! The Branches panel: the one place to make, switch, merge, rename and delete branches, with the tags and the changes
//! stored for later under them.
use super::*;
use crate::project::repo::shelf;
use crate::ui::dialog::{ask_text, confirm};
use crate::ui::{menu, tree_list};

/// What the panel is asking about.
pub(super) enum Ask {
    NewBranch(String),
    Rename { from: String, to: String },
    DeleteBranch(String),
    NewTag { name: String, note: String },
    DeleteTag(String),
    DropStash(vcs::Stash),
}

/// A section's name with an add button at its end. True when that was pressed.
/// `off` says why nothing can be added.
fn head(ui: &mut egui::Ui, title: &str, add: &str, off: Option<&str>) -> bool {
    ui.horizontal(|ui| {
        theme::section(ui, title);
        let end = egui::Layout::right_to_left(egui::Align::Center);
        ui.with_layout(end, |ui| {
            !add.is_empty() && theme::icon_btn_if(ui, off.is_none(), "plus", add).on_disabled_hover_text(off.unwrap_or_default()).clicked()
        })
        .inner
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
    let said = p.waiting();
    if said.is_empty() { "current".into() } else { said.join(", ") }
}

impl Projects {
    pub(super) fn branches_panel(&mut self, ui: &mut egui::Ui, p: &Project) {
        let mut ask = None;
        let mut acts = vec![];
        let too_wide = p.too_wide();
        let busy = self.commit.busy().then_some(commit::BUSY);
        let off = too_wide.as_deref().or(busy);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if head(ui, "Branches", "New branch", off) {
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
                        let button = |ui: &mut egui::Ui| theme::quiet_button(ui, "Switch", "Work on this branch");
                        switch = theme::enabled_group(ui, off.is_none(), off.unwrap_or_default(), button).inner.clicked();
                    }
                };
                row(ui, "git", "git", name, *current, marks, |ui| branch_menu(ui, p, name, *current, (off, busy), &mut ask, &mut acts));
                if switch {
                    acts.push(Act::Checkout(name.clone()));
                }
            }
            ui.add_space(size::GAP_L);
            if head(ui, "Tags", "Tag the last commit", busy) {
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
                        if asking(ui, busy, "delete", "Delete tag…") {
                            ask = Some(Ask::DeleteTag(name.clone()));
                        }
                    },
                );
            }
            if self.repo.stashes.is_empty() {
                return;
            }
            ui.add_space(size::GAP_L);
            head(ui, "Stored for later", "", None);
            for stash in &self.repo.stashes {
                let (mut back, mut back_too) = (false, false);
                let tip = "Put these changes back in your files (git stash pop)";
                let marks = |ui: &mut egui::Ui| {
                    let button = |ui: &mut egui::Ui| theme::quiet_button(ui, "Get back", tip);
                    back = theme::enabled_group(ui, busy.is_none(), busy.unwrap_or_default(), button).inner.clicked();
                };
                // Two may have the same note, so its id is part of the row.
                row(ui, &format!("stash {}", stash.id), "archive", &stash.name, false, marks, |ui| {
                    let row = menu::item_if(ui, busy.is_none(), "undo", "Get back").on_hover_text(tip);
                    if row.on_disabled_hover_text(busy.unwrap_or_default()).clicked() {
                        back_too = true;
                        ui.close();
                    }
                    if asking(ui, busy, "delete", "Delete for good…") {
                        ask = Some(Ask::DropStash(stash.clone()));
                    }
                });
                if back || back_too {
                    acts.push(Act::GetBack(stash.id.clone()));
                }
            }
        });
        self.acts.extend(acts);
        if ask.is_some() {
            self.ask = ask;
        }
    }

    /// The question the panel asked, until it is answered.
    pub(super) fn branch_windows(&mut self, ctx: &egui::Context) {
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
            Ask::DropStash(stash) => {
                let lost = undone(&format!("The changes saved in “{}” are lost.", stash.name));
                confirm(ctx, "Delete the stored changes?", lost, "Delete changes")
            }
        };
        if answer.waiting() || answer == Answer::Main && !self.commit.free() {
            self.ask = Some(ask);
            return;
        }
        if answer != Answer::Main {
            return;
        }
        let name = match &ask {
            Ask::NewBranch(_) => "Making a branch",
            Ask::Rename { .. } => "Renaming a branch",
            Ask::DeleteBranch(_) => "Deleting a branch",
            Ask::NewTag { .. } => "Adding a tag",
            Ask::DeleteTag(_) => "Deleting a tag",
            Ask::DropStash(_) => "Deleting stored changes",
        };
        self.commit.run(name, move |p| match &ask {
            Ask::NewBranch(name) => net::new_branch(p, name.trim()).map(|_| format!("On {}", name.trim())),
            Ask::Rename { from, to } => vcs::branch_rename(p, from, to.trim()).map(|_| format!("Renamed to {}", to.trim())),
            Ask::DeleteBranch(name) => vcs::branch_delete(p, name).map(|_| format!("Deleted {name}")),
            Ask::NewTag { name, note } => vcs::tag_create(p, name.trim(), note).map(|_| format!("Tagged {}", name.trim())),
            Ask::DeleteTag(name) => vcs::tag_delete(p, name).map(|_| format!("Deleted {name}")),
            Ask::DropStash(stash) => vcs::stash_drop(p, &stash.id).map(|_| "Deleted the stored changes".into()),
        });
    }
}

/// Merges a branch into the one you are on, and says how it went.
pub(super) fn merge(path: &Path, branch: &str) -> anyhow::Result<String> {
    match vcs::merge(path, branch)? {
        vcs::Merged::UpToDate => Ok("Already up to date".to_string()),
        vcs::Merged::FastForward => Ok(format!("Moved up to {branch}")),
        vcs::Merged::Merged(hash) => Ok(format!("Merged {branch} ({hash})")),
        vcs::Merged::Conflicts(files) => {
            let aside = if shelf::filled(path) { ". Your uncommitted work comes back when you finish or cancel the merge" } else { "" };
            anyhow::bail!("Both branches changed {}. Choose what to keep in Changes{aside}", files.join(", "))
        }
    }
}

/// A row that opens a question, greyed while a task runs.
fn asking(ui: &mut egui::Ui, busy: Option<&str>, icon: &str, label: &str) -> bool {
    let clicked = menu::item_if(ui, busy.is_none(), icon, label).on_disabled_hover_text(busy.unwrap_or_default()).clicked();
    if clicked {
        ui.close();
    }
    clicked
}

/// `off` says why the branch cannot be used now, `busy` why it cannot be renamed or deleted.
fn branch_menu(
    ui: &mut egui::Ui,
    p: &Project,
    name: &str,
    current: bool,
    (off, busy): (Option<&str>, Option<&str>),
    ask: &mut Option<Ask>,
    acts: &mut Vec<Act>,
) {
    if !current {
        let mut row = |ui: &mut egui::Ui, icon: &str, label: &str, tip: &str, act: Act| {
            let row = menu::item_if(ui, off.is_none(), icon, label).on_hover_text(tip);
            if row.on_disabled_hover_text(off.unwrap_or_default()).clicked() {
                acts.push(act);
                ui.close();
            }
        };
        row(ui, "git", "Switch to it", "Work on this branch", Act::Checkout(name.to_string()));
        let tip = "Bring its commits into the branch you are on";
        row(ui, "merge", &format!("Merge into {}", p.branch), tip, Act::Merge(name.to_string()));
        let tip = "Put your own commits on top of this branch (git rebase). Only for commits you have not pushed";
        row(ui, "up", &format!("Rebase {} onto it", p.branch), tip, Act::Rebase(name.to_string()));
        ui.separator();
    }
    if asking(ui, busy, "rename", "Rename…") {
        *ask = Some(Ask::Rename { from: name.to_string(), to: name.to_string() });
    }
    if !current && asking(ui, busy, "delete", "Delete branch…") {
        *ask = Some(Ask::DeleteBranch(name.to_string()));
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/git/tabs/projects/branches_ui/tests.rs"]
mod tests;
