//! The Issues panel: what is open on GitHub. Writing one is in the Git commands dialog.
use super::*;

impl Projects {
    pub(super) fn issues_panel(&mut self, ui: &mut egui::Ui) {
        if self.cfg.token.is_empty() {
            crate::github_login::sign_in_note(ui, "Sign in to see issues and pull requests.");
            return;
        }
        // Read when the panel is first seen, so nobody waits for GitHub who does not look at it.
        if !self.issues_asked {
            self.issues_asked = true;
            self.load_issues();
        }
        if theme::quiet_button(ui, "Write to GitHub…", "New issue or pull request, comment, review or close one").clicked() {
            self.tools.open_at(tools::Page::GitHub);
        }
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match &self.issues {
            None => {
                ui.label(egui::RichText::new("Loading…").color(theme::TEXT_MUTED));
            }
            Some(Err(e)) => {
                ui.label(egui::RichText::new(format!("{e:#}")).color(crate::theme::DANGER));
            }
            Some(Ok(v)) => {
                if v.is_empty() {
                    crate::theme::empty_note(ui, "empty", "Nothing open", "");
                }
                for i in v {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new(if i.pr { "PR" } else { "Issue" }).color(if i.pr {
                            crate::theme::GROUP_7
                        } else {
                            crate::theme::SUCCESS
                        }));
                        if crate::theme::kit::link(ui, format!("#{} {}", i.number, i.title)).clicked() {
                            self.acts.push(Act::Url(i.url.clone()));
                        }
                        ui.label(egui::RichText::new(&i.user).color(theme::TEXT_MUTED));
                    });
                }
            }
        });
    }

    fn load_issues(&mut self) {
        let Some(slug) = self.current().and_then(|p| github::github_slug(&p.remote)) else { return };
        let (tx, rx) = mpsc::channel();
        let t = self.cfg.token.clone();
        let ctx = crate::ui::files::ctx();
        self.issues_rx = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(github::issues(&t, &slug));
            if let Some(c) = ctx {
                c.request_repaint();
            }
        });
    }
}
