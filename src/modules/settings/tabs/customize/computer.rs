//! Settings' "This computer" page: who you are here, which your commits, cards and files carry.
use crate::team::{self, Member};
use crate::theme;
use eframe::egui::{self, RichText};
use std::sync::mpsc;

#[derive(Default)]
pub(super) struct Computer {
    fetching: Option<mpsc::Receiver<anyhow::Result<Member>>>,
    error: String,
    /// The GitHub login Kiln is signed in with, read again after each sign-in or sign-out.
    login: Option<(u64, Option<String>)>,
}

impl Computer {
    /// Marks `person` as you, adding them to the list if they are not in it.
    fn be(&mut self, person: Member) {
        let mut list = team::load();
        list.recognise(Some(person));
        self.error = team::keep_me(&list).err().map(|e| format!("{e:#}")).unwrap_or_default();
    }

    fn connect(&mut self, ctx: &egui::Context) {
        let token = crate::modules::git::tabs::projects::net::load().token;
        if token.is_empty() {
            crate::github_login::ask_then("Sign in to add yourself from GitHub.", "computer_connect");
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.fetching = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(crate::modules::git::tabs::projects::remote::my_profile(&token));
            ctx.request_repaint();
        });
    }

    fn poll(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.fetching else { return };
        let Ok(done) = rx.try_recv() else {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
            return;
        };
        self.fetching = None;
        match done {
            Ok(me) => {
                crate::modules::notify(crate::modules::Level::Success, format!("Connected to GitHub as {}", me.name));
                self.be(me);
            }
            Err(e) => {
                if !crate::github_login::ask_if_auth(&format!("{e:#}")) {
                    self.error = format!("{e:#}");
                }
            }
        }
    }

    pub(super) fn ui(&mut self, ui: &mut egui::Ui) {
        let generation = crate::github_login::generation();
        if self.login.as_ref().is_none_or(|l| l.0 != generation) {
            let cfg = crate::modules::git::tabs::projects::net::load();
            self.login = Some((generation, (!cfg.token.is_empty()).then_some(cfg.login)));
        }
        self.poll(ui.ctx());
        let ready = crate::github_login::ready("computer_connect");
        let signed_in = self.login.as_ref().and_then(|l| l.1.clone());
        let me = team::load().mine().map(|m| m.name.clone());
        let busy = self.fetching.is_some();
        let (mut connect, mut change, mut from_git) = (ready, false, false);
        theme::section(ui, "You");
        theme::kit::form_row(ui, "Your name", "Cards, commits and files with this name count as yours", |ui| match &me {
            Some(name) => {
                ui.label(name);
            }
            None => {
                ui.label(RichText::new("Not set").color(theme::TEXT_MUTED));
                from_git = theme::quiet_button(ui, "Use my git name", "Uses the name and e-mail your commits already have").clicked();
            }
        });
        theme::kit::form_row(ui, "GitHub account", "The account Kiln is signed in with", |ui| {
            theme::enabled_group(ui, !busy, "Asking GitHub…", |ui| match &signed_in {
                None => {
                    connect |= theme::btn(ui, "Connect GitHub")
                        .on_hover_text("Fills in your own name, e-mail and handle, and marks that person as you")
                        .clicked();
                }
                Some(login) => {
                    let shown = if login.is_empty() { "Signed in".to_string() } else { format!("@{login}") };
                    ui.label(shown);
                    if me.is_none() {
                        connect |= theme::btn(ui, "Add me from GitHub")
                            .on_hover_text("Fills in your own name, e-mail and handle, and marks that person as you")
                            .clicked();
                    }
                    change = theme::quiet_button(ui, "Change GitHub account", "Sign in to GitHub as someone else").clicked();
                }
            });
            if busy {
                ui.spinner();
            }
        });
        if !self.error.is_empty() {
            ui.colored_label(theme::DANGER, &self.error);
        }
        if change {
            crate::github_login::ask("Sign in with the GitHub account you want to use");
        }
        if connect {
            self.connect(ui.ctx());
        }
        if from_git {
            match team::from_git() {
                Some(person) => self.be(person),
                None => self.error = "Git has no name set on this computer. In Team, press 'Add person', then 'This is me'".into(),
            }
        }
    }
}
