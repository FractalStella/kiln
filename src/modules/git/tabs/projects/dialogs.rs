//! Git Tracker's dialogs: a new project, a clone, the accounts, a collaborator.
use super::*;
use crate::ui::menu;

impl Projects {
    pub(super) fn windows(&mut self, ctx: &egui::Context) {
        if let Some(p) = self.current().cloned() {
            let slug = net::github_slug(&p.remote);
            self.invite_window(ctx, slug.clone());
            self.branch_windows(ctx, &p.path);
            if self.commit.confirm_window(ctx) {
                self.refresh_selected();
            }
            if self.tools.open && self.tools.show(ctx, &p.path, &p.branch, slug.as_deref(), &mut self.cfg) {
                self.refresh_selected();
            }
        }
        self.add_menu(ctx);
        if let Some(f) = &mut self.new {
            let err = core::valid_name(&f.name)
                .err()
                .map(|e| e.to_string())
                .or_else(|| self.root.join(&f.name).exists().then(|| "That folder already exists".to_string()));
            let answer = Dialog::new("New project")
                .main("Create")
                .tip("Make the folder, starter files and a git repository")
                .room(theme::ROW_H)
                .show(ctx, |ui, buttons| {
                    ui.add(crate::theme::kit::TextEdit::singleline(&mut f.name).hint_text("Project name").desired_width(f32::INFINITY));
                    crate::theme::kit::ComboBox::from_id_salt("proj_tpl")
                        .selected_text(core::TEMPLATES[f.template].1)
                        .width(300.0)
                        .show_ui(ui, |ui| {
                            for (i, t) in core::TEMPLATES.iter().enumerate() {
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
                });
            if answer == Answer::Main {
                let dest = self.root.join(&f.name);
                let t = core::TEMPLATES[f.template].0;
                match core::scaffold(&dest, t) {
                    Ok(_) => {
                        notify(Level::Success, format!("Created {}", f.name));
                        self.sel = Some(dest);
                        self.new = None;
                        self.refresh();
                    }
                    Err(e) => notify(Level::Error, format!("{e:#}")),
                }
            } else if answer == Answer::Cancel {
                self.new = None;
            }
        }
        if self.clone.is_some() {
            let mut pick: Option<(String, String)> = None;
            let busy = self.job.is_some();
            let mut form = Dialog::new("Clone a repository")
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
                        crate::theme::note(
                            ui,
                            crate::theme::Tone::Teal,
                            "Sign in to GitHub (☰) to pick from your repositories, or paste an https URL.",
                        );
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
                                let exists = self.root.join(net::repo_name(&r.url)).exists();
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
                                    pick = Some((r.url.clone(), net::repo_name(&r.url)));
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
                    ui.add(
                        crate::theme::kit::TextEdit::singleline(&mut f.url)
                            .hint_text("https://github.com/user/repo")
                            .desired_width(f32::INFINITY),
                    );
                    if f.name.is_empty() && !f.url.is_empty() {
                        f.name = net::repo_name(&f.url);
                    }
                    ui.horizontal(|ui| {
                        ui.label("Folder");
                        let hint = "Named after the repository";
                        ui.add(crate::theme::kit::TextEdit::singleline(&mut f.name).hint_text(hint).desired_width(f32::INFINITY));
                    });
                    let err = if !net::clone_ok(&f.url) {
                        Some("Paste an https:// URL".to_string())
                    } else {
                        core::valid_name(&f.name)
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
                    self.spawn("Cloning…", After::Cloned(d2), move |log| net::clone_logged(&url, &dest, log).map(|_| "Cloned".into()));
                }
            } else if answer == Answer::Cancel {
                self.clone = None;
            }
        }
        if self.account.is_some() {
            let answer = Dialog::new("GitHub account").main("Sign out").destroys().cancel("Close").show(ctx, |ui, _| {
                ui.label(format!("Signed in as {}", self.cfg.login));
            });
            if answer == Answer::Main {
                self.cfg.token.clear();
                self.cfg.login.clear();
                net::save(&self.cfg);
                crate::github_login::signed_out();
                self.repos_rx = None;
                self.repos = None;
                self.cloud.clear();
                self.sel_cloud = None;
            }
            if !answer.waiting() {
                self.account = None;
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
                net::save(&self.cfg);
                self.key_edit = None;
            } else if answer == Answer::Cancel {
                self.key_edit = None;
            } else if matches!(answer, Answer::Other(_)) {
                open_url("https://itch.io/user/settings/api-keys");
            }
        }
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

    pub(super) fn invite_window(&mut self, ctx: &egui::Context, slug: Option<String>) {
        let Some(mut name) = self.invite.take() else { return };
        let Some(slug) = slug else { return };
        let busy = self.job.is_some();
        let answer = Dialog::new("Add a collaborator").main("Send invitation").show(ctx, |ui, buttons| {
            ui.label(egui::RichText::new(format!("They will be able to push to {slug}.")).color(theme::TEXT_SECONDARY));
            ui.add(crate::theme::kit::TextEdit::singleline(&mut name).hint_text("Their GitHub username").desired_width(f32::INFINITY));
            buttons.off_when(name.trim().is_empty() || busy, "Type a username, or wait for the running task");
        });
        if answer == Answer::Main {
            let (token, who) = (self.cfg.token.clone(), name.trim().to_string());
            self.spawn("Sending the invitation…", After::None, move |_| {
                let done = remote::add_collaborator(&token, &slug, &who)?;
                let mut team = crate::team::load();
                let login = who.trim_start_matches('@').to_string();
                team.add(crate::team::Member { name: login.clone(), github: format!("@{login}"), ..Default::default() });
                crate::team::store(&team)?;
                Ok::<_, anyhow::Error>(done)
            });
        } else if answer.waiting() {
            self.invite = Some(name);
        }
    }
}
