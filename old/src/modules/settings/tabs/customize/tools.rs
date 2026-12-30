//! What is left of Settings' storage: the page "Extra tools" (C#, language servers, Blender). The rest is in crates/preferences.

impl Storage {
    fn blender_row(&mut self, ui: &mut egui::Ui) {
        use crate::platform::blender::{self, get};
        let ours = get::installed().is_some();
        let about = "An optional free program, not part of Kiln. USD and Alembic files, .blend figures and normal map baking need it.";
        kit::setting_row(ui, "Blender", about, |ui| {
            ui.horizontal_wrapped(|ui| {
                let status = match blender::ready_version() {
                    Some(version) if ours => format!("{version}, downloaded by Kiln"),
                    Some(version) => format!("{version}, your own copy"),
                    None => "Not set up".to_string(),
                };
                ui.label(RichText::new(status).color(theme::TEXT_MUTED));
                if theme::btn(ui, "Set up Blender…").clicked() {
                    blender::ui::ask("Using Blender features");
                }
                if ours {
                    if theme::btn_any(ui, theme::danger("Remove downloaded Blender…")).clicked() {
                        self.remove_blender = true;
                    }
                }
            });
        });
    }

    fn csharp_row(&mut self, ui: &mut egui::Ui) {
        use crate::csharp::install::{self, Job};
        let Some(data) = crate::shell::data_dir(cfg!(test)) else { return };
        let setup = crate::csharp::Setup::at(&data);
        let job = install::job();
        let working = matches!(job, Job::Working(_));
        if self.csharp_busy && !working {
            self.csharp_busy = false;
            let ctx = ui.ctx().clone();
            self.refresh(&ctx);
        }
        let parts = setup.parts();
        let have = parts.iter().filter(|p| p.1).count();
        if let Some(file) = crate::ui::files::take("csharp_pack") {
            let wake = ui.ctx().clone();
            install::start(setup.clone(), Some(file), move || wake.request_repaint());
            self.csharp_busy = true;
        }
        let about = "An extra download, not part of Kiln: game scripts in real C#, with completion and error checking. About 1 GB. C# games cannot be exported to the web.";
        kit::setting_row(ui, "C# for Forge", about, |ui| {
            ui.horizontal_wrapped(|ui| {
                let status = if setup.ready() {
                    "Installed"
                } else if have > 0 {
                    "Partly installed"
                } else {
                    "Not installed"
                };
                ui.label(RichText::new(status).color(theme::TEXT_MUTED));
                if !install::supported() {
                    return;
                }
                if !setup.ready() && !working {
                    let tip = format!(
                        "The C# engine from Kiln's download page, the .NET SDK ({} MB, from Microsoft) and the C# checker ({} MB, from nuget.org)",
                        install::SDK_MB,
                        install::ROSLYN_MB
                    );
                    if theme::btn(ui, "Download C#").on_hover_text(tip).clicked() {
                        let wake = ui.ctx().clone();
                        install::start(setup.clone(), None, move || wake.request_repaint());
                        self.csharp_busy = true;
                    }
                    if theme::btn(ui, "Install from a file…").on_hover_text("Use a Kiln C# package you already have").clicked() {
                        crate::ui::files::pick("csharp_pack", || crate::ui::files::Dialog::new().add_filter("Kiln C# package", &["gz"]));
                    }
                }
                if have > 0 && !working && theme::btn_any(ui, theme::danger("Remove C#…")).clicked() {
                    self.remove_csharp = true;
                }
            });
        });
        // What is going on stands under the row, across the page.
        if have > 0 && !setup.ready() {
            for (name, there) in parts {
                let state = format!("{name}: {}", if there { "ready" } else { "not yet" });
                ui.label(RichText::new(state).color(if there { theme::TEXT_SECONDARY } else { theme::TEXT_MUTED }));
            }
        }
        match &job {
            Job::Working(step) => {
                ui.add(theme::look::progress(install::fraction()).text(step.clone()));
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
            }
            Job::Failed(why) => {
                ui.add(egui::Label::new(RichText::new(why).color(theme::WARNING)).wrap());
            }
            _ => {}
        }
        if !install::supported() {
            ui.add(egui::Label::new(RichText::new("C# support is made for 64-bit Windows and Linux.").color(theme::TEXT_MUTED)).wrap());
        }
    }

    /// One row for each language server Kiln can download for the code editor.
    fn server_rows(ui: &mut egui::Ui) {
        use crate::lang::servers;
        for (spec, download) in servers::SPECS.iter().filter_map(|s| Some((s, s.download?))) {
            let about = format!("An extra download, not part of Kiln: completion and error checking for {} in Code.", spec.name);
            kit::setting_row(ui, &format!("{} language server", spec.name), &about, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let working = servers::installing(spec);
                    let had = servers::version(spec);
                    let (status, button) = match had {
                        _ if working => ("Downloading…", None),
                        Some(servers::Version::Older) => ("Installed, an older version", Some("Update")),
                        Some(servers::Version::Unknown) => ("Installed, version unknown", Some("Update")),
                        None if servers::find(spec).is_none() => ("Not installed", Some("Download")),
                        _ => ("Installed", None),
                    };
                    ui.label(RichText::new(status).color(theme::TEXT_MUTED));
                    let Some(button) = button else { return };
                    let program = download.binary.trim_end_matches(".exe");
                    let tip = format!("{program} {}, from github.com", download.version);
                    if theme::btn(ui, &format!("{button} {program}")).on_hover_text(tip).clicked() {
                        let wake = ui.ctx().clone();
                        servers::start_install(spec, move |done| {
                            match done {
                                Ok(_) if had.is_some() => {
                                    // The old one may be running.
                                    let done = format!("The {} language server is updated. Code uses it after Kiln restarts", spec.name);
                                    notify(Level::Success, done);
                                }
                                Ok(_) => notify(Level::Success, format!("The {} language server is ready", spec.name)),
                                Err(e) => notify(Level::Error, format!("Could not get the {} language server: {e:#}", spec.name)),
                            }
                            wake.request_repaint();
                        });
                    }
                });
            });
        }
    }

    fn csharp_confirm(&mut self, ctx: &egui::Context) {
        if !self.remove_csharp {
            return;
        }
        let Some(data) = crate::shell::data_dir(cfg!(test)) else { return };
        let what = "The C# engine, the .NET SDK and the checker that Kiln installed are deleted. Your games and scripts stay. C# games will not run until you add C# again.";
        let answer = dialog::confirm(ctx, "Remove C#?", what, "Remove C#");
        if answer == Answer::Main {
            match crate::csharp::install::remove(&crate::csharp::Setup::at(&data)) {
                Ok(()) => notify(Level::Success, "C# was removed"),
                Err(e) => notify(Level::Error, format!("{e:#}")),
            }
            self.refresh(ctx);
        }
        if !answer.waiting() {
            self.remove_csharp = false;
        }
    }

    fn blender_confirm(&mut self, ctx: &egui::Context) {
        if !self.remove_blender {
            return;
        }
        let what = "The Blender that Kiln downloaded is deleted. A copy you installed yourself stays.";
        let answer = dialog::confirm(ctx, "Remove Blender?", what, "Remove Blender");
        if answer == Answer::Main {
            match crate::platform::blender::get::remove() {
                Ok(()) => notify(Level::Success, "The downloaded Blender was removed"),
                Err(e) => notify(Level::Error, format!("{e:#}")),
            }
        }
        self.remove_blender = answer.waiting();
    }

    /// The "Extra tools" page: optional programs Kiln can use.
    pub(super) fn tools_ui(&mut self, ui: &mut egui::Ui) {
        self.csharp_row(ui);
        Self::server_rows(ui);
        self.blender_row(ui);
        self.csharp_confirm(ui.ctx());
        self.blender_confirm(ui.ctx());
    }
}
