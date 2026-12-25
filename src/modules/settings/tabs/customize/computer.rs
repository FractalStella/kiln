//! Settings' "This computer" page: who you are here, which your commits, cards and files carry.
use crate::github_login::{self, Question};
use crate::modules::git::tabs::projects::remote;
use crate::team::{self, Member};
use crate::theme;
use eframe::egui::{self, RichText};

/// The sign-in that "Connect GitHub" waits for.
const CONNECT: &str = "computer_connect";

#[derive(Default)]
pub(super) struct Computer {
    github: Question<Member>,
    error: String,
}

impl Computer {
    fn be(&mut self, person: anyhow::Result<Member>) -> Option<String> {
        let done = person.and_then(team::be);
        self.error = done.as_ref().err().map(|e| format!("{e:#}")).unwrap_or_default();
        done.ok()
    }

    pub(super) fn ui(&mut self, ui: &mut egui::Ui) {
        if let Some(name) = self.github.answer().and_then(|me| self.be(me)) {
            crate::modules::notify(crate::modules::Level::Success, format!("Connected to GitHub as {name}"));
        }
        let signed_in = github_login::who();
        let me = team::load().mine().map(|m| m.name.clone());
        let busy = self.github.busy();
        let (mut connect, mut from_git) = (github_login::ready(CONNECT), false);
        theme::section(ui, "You");
        theme::kit::setting_row(ui, "Your name", "Cards, commits and files with this name count as yours", |ui| {
            ui.horizontal_wrapped(|ui| match &me {
                Some(name) => {
                    ui.label(name);
                }
                None => {
                    ui.label(RichText::new("Not set").color(theme::TEXT_MUTED));
                    from_git = theme::quiet_button(ui, "Use my git name", "Uses the name and e-mail your commits already have").clicked();
                }
            });
        });
        theme::kit::setting_row(ui, "GitHub account", "The account Kiln is signed in with", |ui| {
            theme::enabled_group(ui, !busy, "Asking GitHub…", |ui| {
                ui.horizontal_wrapped(|ui| match &signed_in {
                    None => {
                        connect |= theme::btn(ui, "Connect GitHub")
                            .on_hover_text("Fills in your own name, e-mail and handle, and marks that person as you")
                            .clicked();
                    }
                    Some(login) => {
                        ui.label(if login.is_empty() { "Signed in" } else { login.as_str() });
                        if me.is_none() {
                            connect |= theme::btn(ui, "Add me from GitHub")
                                .on_hover_text("Fills in your own name, e-mail and handle, and marks that person as you")
                                .clicked();
                        }
                        if theme::quiet_button(ui, "Account…", "See who is signed in, or sign out to use another account").clicked() {
                            github_login::account();
                        }
                    }
                })
            });
            if busy {
                ui.spinner();
            }
        });
        if !self.error.is_empty() {
            ui.colored_label(theme::DANGER, &self.error);
        }
        if connect {
            self.github.ask(ui.ctx(), ("Sign in to add yourself from GitHub.", CONNECT), remote::my_profile);
        }
        if from_git {
            match team::from_git() {
                Some(person) => {
                    self.be(Ok(person));
                }
                None => self.error = "Git has no name set on this computer. In Team, press 'Add person', then 'This is me'".into(),
            }
        }
    }
}
