//! Git Tracker's dialogs: a new project, a clone, publishing, the itch.io key, a collaborator.
use super::*;
use crate::ui::menu;
use anyhow::Context as _;

const EXAMPLE_FOLDER: &str = "their-game";

impl Projects {
    pub(super) fn windows(&mut self, ctx: &egui::Context) {
        if let Some(p) = self.current().cloned() {
            let slug = github::github_slug(&p.remote);
            self.invite_window(ctx, &p.path, slug.clone());
            self.publish_window(ctx, &p);
            self.branch_windows(ctx);
            self.commit.confirm_window(ctx);
            if self.tools.open && self.tools.show(ctx, &p, slug.as_deref(), &mut self.cfg, &mut self.commit) {
                self.shown = None;
            }
            if std::mem::take(&mut self.tools.posted) {
                self.forget_issues();
            }
        }
        self.add_menu(ctx);
        let busy = self.job.is_some();
        let creating = self.job.as_ref().is_some_and(|j| matches!(j.after, After::Created(_)));
        if let Some(f) = &mut self.new {
            let err = folder::valid_name(&f.name)
                .err()
                .map(|e| e.to_string())
                // It is there as soon as Create is pressed.
                .or_else(|| (!busy && self.root.join(&f.name).exists()).then(|| "That folder already exists".to_string()));
            let answer = Dialog::new("New project")
                .main("Create")
                .tip("Make the folder, starter files and a git repository")
                .room(theme::ROW_H)
                .show(ctx, |ui, buttons| {
                    ui.add(crate::theme::kit::TextEdit::singleline(&mut f.name).hint_text("Project name").desired_width(f32::INFINITY));
                    crate::theme::kit::ComboBox::from_id_salt("proj_tpl")
                        .selected_text(folder::TEMPLATES[f.template].1)
                        .width(300.0)
                        .show_ui(ui, |ui| {
                            for (i, t) in folder::TEMPLATES.iter().enumerate() {
                                crate::theme::kit::selectable_value(ui, &mut f.template, i, t.1);
                            }
                        });
                    ui.label(
                        egui::RichText::new(format!("Goes in {}", self.root.display()))
                            .color(theme::TEXT_MUTED)
                            .size(crate::theme::text::BODY),
                    );
                    if let Some(e) = &err {
                        if !f.name.is_empty() {
                            buttons.error(e.clone());
                        }
                        buttons.off_when(true, e.clone());
                    }
                    if creating {
                        ui.label(egui::RichText::new("Creating the project…").color(theme::TEXT_MUTED));
                    }
                    buttons.off_when(busy, if creating { "The project is being created" } else { "Wait for the running task" });
                });
            if answer == Answer::Main {
                let dest = self.root.join(&f.name);
                let (t, said) = (folder::TEMPLATES[f.template].0, format!("Created {}", f.name));
                self.spawn("Creating the project…", After::Created(dest.clone()), move |_| folder::scaffold(&dest, t).map(|_| said));
            } else if answer == Answer::Cancel {
                self.new = None;
            }
        }
        if self.clone.is_some() {
            let mut pick: Option<(String, String)> = None;
            let mut form = Dialog::new("Clone from Git")
                .main("Clone")
                .tip("Download the repository into your projects folder")
                .wide()
                .room(theme::ROW_H);
            if !self.cfg.token.is_empty() {
                // Room for the list of repositories, which only comes when signed in.
                form = form.height(crate::theme::size::CARD_H);
            }
            let answer = form.show(ctx, |ui, buttons| {
                match &self.repos {
                    _ if self.cfg.token.is_empty() => {
                        crate::github_login::sign_in_note(ui, "Sign in to pick from your repositories, or type an address.");
                    }
                    None => {
                        ui.label(egui::RichText::new("Loading your repositories…").color(theme::TEXT_MUTED));
                    }
                    Some(Err(e)) => {
                        ui.label(egui::RichText::new(format!("{e:#}")).color(crate::theme::DANGER));
                    }
                    Some(Ok(v)) => {
                        egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                            for r in v {
                                let exists = self.root.join(git_address::repo_name(&r.url)).exists();
                                let txt = format!("{}{}  {}", r.full, if r.private { "  (private)" } else { "" }, r.updated);
                                if ui
                                    .add_enabled(
                                        !exists,
                                        crate::theme::kit::Button::new(egui::RichText::new(txt).color(theme::TEXT)).frame(false),
                                    )
                                    .on_disabled_hover_text("A folder with that name is already there")
                                    .on_hover_text(if r.desc.is_empty() { "" } else { &r.desc })
                                    .clicked()
                                {
                                    pick = Some((r.url.clone(), git_address::repo_name(&r.url)));
                                }
                            }
                        });
                    }
                }
                if let Some(f) = &mut self.clone {
                    if let Some((u, n)) = pick {
                        f.url = u;
                        f.name = n;
                    }
                    ui.horizontal(|ui| {
                        ui.label("Address");
                        ui.add(
                            crate::theme::kit::TextEdit::singleline(&mut f.url)
                                .hint_text(git_address::CLONE_HINT)
                                .desired_width(f32::INFINITY),
                        );
                    });
                    if f.name.is_empty() && !f.url.is_empty() {
                        f.name = git_address::repo_name(&f.url);
                    }
                    ui.horizontal(|ui| {
                        ui.label("Folder");
                        let hint = EXAMPLE_FOLDER;
                        ui.add(crate::theme::kit::TextEdit::singleline(&mut f.name).hint_text(hint).desired_width(f32::INFINITY));
                    });
                    let (lead, folder) = if f.name.is_empty() { ("For example", EXAMPLE_FOLDER) } else { ("Goes in", f.name.as_str()) };
                    let goes = format!("{lead} {}", self.root.join(folder).display());
                    ui.add(egui::Label::new(egui::RichText::new(goes).color(theme::TEXT_MUTED)).wrap());
                    let err = if !git_address::clone_ok(&f.url) {
                        Some(git_address::CLONE_RULE.to_string())
                    } else {
                        folder::valid_name(&f.name)
                            .err()
                            .map(|e| e.to_string())
                            .or_else(|| self.root.join(&f.name).exists().then(|| "That folder already exists".to_string()))
                    };
                    if let Some(e) = err.as_ref().filter(|_| !f.url.is_empty()) {
                        buttons.error(e.clone());
                    }
                    buttons.off_when(err.is_some(), err.unwrap_or_default());
                    buttons.off_when(busy, "Wait for the running task");
                }
            });
            if answer == Answer::Main {
                if let Some(f) = &self.clone {
                    let (url, dest) = (f.url.clone(), self.root.join(&f.name));
                    let d2 = dest.clone();
                    self.spawn("Cloning…", After::Cloned(d2), move |log| {
                        git_address::clone_logged(&url, &dest, log).map(|_| "Cloned".into())
                    });
                }
            } else if answer == Answer::Cancel {
                self.clone = None;
            }
        }
        if let Some(k) = &mut self.key_edit {
            let answer = Dialog::new("itch.io API key").main("Save").other("Open the page", "Opens itch.io, where you make the key").show(
                ctx,
                |ui, _| {
                    crate::theme::note(
                        ui,
                        crate::theme::Tone::Teal,
                        "Make a key at itch.io > Settings > API keys. Kiln uses it with butler to upload builds.",
                    );
                    ui.add(crate::theme::kit::TextEdit::singleline(k).password(true).desired_width(f32::INFINITY));
                },
            );
            if answer == Answer::Main {
                self.cfg.itch_key = k.trim().to_string();
                accounts::save(&self.cfg);
                self.key_edit = None;
            } else if answer == Answer::Cancel {
                self.key_edit = None;
            } else if matches!(answer, Answer::Other(_)) {
                open_url("https://itch.io/user/settings/api-keys");
            }
        }
    }

    /// Asks who may see the project before it goes to GitHub.
    pub(super) fn publish_window(&mut self, ctx: &egui::Context, p: &Project) {
        // Nothing left to publish: the project may have changed while the sign-in window was open.
        if !self.publish || !p.is_git || p.larger.is_some() || !p.remote.is_empty() {
            self.publish = false;
            return;
        }
        let busy = self.commit.busy();
        let dialog = Dialog::new("Publish to GitHub").main("Publish").tip("Make the repository on GitHub and send your commits");
        let answer = dialog.show(ctx, |ui, buttons| {
            ui.label(format!("Makes the repository {} on GitHub and sends your commits.", p.name()));
            ui.label(egui::RichText::new("Who can see it").color(theme::TEXT_SECONDARY));
            let choices = [(true, "Private", "Only people you add can see it"), (false, "Public", "Everyone on the internet can see it")];
            theme::segmented(ui, &mut self.private, &choices);
            let say = if self.private { choices[0].2 } else { choices[1].2 };
            ui.label(egui::RichText::new(say).color(theme::TEXT_MUTED));
            buttons.off_when(busy, "Wait for the running task");
            buttons.off_when(!p.started, "Make a first commit first: there is nothing to send yet");
        });
        if answer == Answer::Main {
            self.acts.push(Act::Publish(self.private));
            // Done in the next frame, with what the panels ask for.
            ctx.request_repaint();
        }
        self.publish = answer.waiting();
    }

    /// The menu of "Add project" in the middle of an empty screen, the same one as behind the + of the list.
    fn add_menu(&mut self, ctx: &egui::Context) {
        let Some((at, fresh)) = self.add_at.take() else { return };
        let mut picked = false;
        let area = menu::at_point(ctx, egui::Id::unique("git_add_project"), at, "Add project", |ui| picked = self.add_rows(ui));
        // The click that opened it is not one beside it.
        let beside = |i: &egui::InputState| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !area.contains(p));
        if !picked && (fresh || !(ctx.input(beside) || theme::esc_pressed(ctx))) {
            self.add_at = Some((at, false));
        }
    }

    pub(super) fn invite_window(&mut self, ctx: &egui::Context, project: &Path, slug: Option<String>) {
        let Some(mut name) = self.invite.take() else { return };
        let Some(slug) = slug else { return };
        let busy = self.job.is_some();
        let answer = Dialog::new("Add a collaborator").main("Send invitation").show(ctx, |ui, buttons| {
            ui.label(egui::RichText::new(format!("They will be able to push to {slug}.")).color(theme::TEXT_SECONDARY));
            ui.add(crate::theme::kit::TextEdit::singleline(&mut name).hint_text("Their GitHub username").desired_width(f32::INFINITY));
            buttons.off_when(name.trim().is_empty() || busy, "Type a username, or wait for the running task");
        });
        if answer == Answer::Main {
            let (token, who, project) = (self.cfg.token.clone(), name.trim().to_string(), project.to_path_buf());
            self.spawn("Sending the invitation…", After::None, move |_| {
                let done = github::add_collaborator(&token, &slug, &who)?;
                let login = who.trim_start_matches('@').to_string();
                let person = crate::team::Member { name: login.clone(), github: format!("@{login}"), ..Default::default() };
                crate::team::add_to(&project, person).context("The invitation was sent, but Team could not add them")?;
                Ok::<_, anyhow::Error>(done)
            });
        } else if answer.waiting() {
            self.invite = Some(name);
        }
    }
}
