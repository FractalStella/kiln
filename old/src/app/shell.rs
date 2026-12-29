// What is left of Kiln's old window. The rest is in `crates/window/` (bar, tabs, files, unsaved work, messages) and
// `crates/kiln/` (start, crash reports, the window's place). These parts wait for Home, the settings, the wallpapers and the
// counting of what is used, and `window_input.rs` for the pens and drops of `crates/system/`.
mod home_screen;
mod linked;
mod modules;
mod prefs;
mod projects_ui;
mod renumber;
mod tab_table;
mod usage_question;
mod window_input;

impl Shell {
    // From `new`: what is started with the window.
    fn start_the_rest(&mut self, cc: &eframe::CreationContext<'_>) {
        crate::wallpaper::apply_look(&cc.egui_ctx);
        crate::ui::usage::start(data_dir.as_deref().filter(|_| counted), prefs.usage == Some(true));
        crate::ui::usage::set_kiln_windows(&usage_question::KILN_WINDOWS);
        crate::ui::usage::install(&cc.egui_ctx);
                theme::set_density(&cc.egui_ctx, prefs.density);
                crate::sfx::play::set_volume(1.0 - prefs.volume_down);
                crate::sfx::play::set_muted(prefs.muted);
        crate::platform::session_end::watch(cc);
        crate::platform::tablet::watch(cc);
        crate::update::cleanup();
        crate::update::set_channel(s.prefs.update_channel);
        if s.data_dir.is_some() && !crate::update::is_dev_build() {
            crate::update::check(&cc.egui_ctx);
        }
        let updated = s.data_dir.is_some() && !cfg!(test) && s.ws.active().is_some_and(pinned_version::asks_first);
        if updated {
            s.ws.current = None;
            notify(Level::Info, format!("Kiln {} is new here: pick a project to open", crate::update::VERSION));
        }
    }

    // From `on_exit`.
    fn stop_the_rest(&mut self) {
        crate::ui::usage::save();
        crate::auto_export::wait();
        if let Some(root) = self.ws.current.clone() {
            let _ = crate::auto_export::keep_godot_ids(&root);
        }
        crate::update::relaunch_if_requested();
    }

    // From `frame_ui`: the wallpaper behind everything, and Home's overview, which goes on while a module is open.
    fn behind_everything(&mut self, ctx: &egui::Context) {
        let (group, key): (&str, String) = match self.module {
            None => ("home", "home".to_string()),
            Some(m) => (m.group, if m.id == "engine" { crate::wallpaper::context() } else { m.id.to_string() }),
        };
        let module = self.module.map_or("home", |m| m.id);
        let holes = crate::wallpaper::take_holes();
        let dims = crate::wallpaper::take_dims();
        crate::wallpaper::paint_base(ctx);
        let behind = ctx.layer_painter(egui::LayerId::background());
        let picture = crate::wallpaper::draw_builtin_behind(&behind, ctx, group, module, &key, &holes, &dims);
        let cfg = crate::wallpaper::config();
        crate::backdrop::choose(&cfg.pattern, cfg.pattern_strength);
        theme::set_see_through(ctx, picture);
        self.home.overview.relaxed = self.module.is_some();
        if self.module.is_some() {
            let jam = self.ws.active().map_or_else(String::new, |p| p.about.jam.clone());
            let folder = self.ws.current.clone();
            self.home.overview.tick(folder.as_deref(), &jam, ctx);
        }
    }
}

/// Shows or hides every control's name over it (palette or Settings > Updates, betas only), for checking names by eye.
fn toggle_control_names() {
    notify(
        Level::Info,
        if crate::ui::usage::toggle_names() {
            "Control names shown over every control (red outline: no name)"
        } else {
            "Control names hidden"
        },
    );
}

/// The button of an update of Kiln that waits, loads or is ready. With none there is nothing here. It is quiet: the
/// filled button of the top bar is the module's Export.
fn update_ui(ui: &mut egui::Ui) {
    use crate::update::{self, State};
    let ctx = ui.ctx().clone();
    match update::state() {
        State::Available { ver, notes, .. } => {
            let flag = egui::Id::unique("update_window_open");
            if crate::theme::btn(ui, &format!("Update to {ver}")).on_hover_text("See what is new before you install").clicked() {
                ctx.data_mut(|d| d.insert_temp(flag, true));
            }
            if ctx.data(|d| d.get_temp::<bool>(flag)).unwrap_or(false) {
                let kind = update::Channel::of(&ver);
                let title = if kind == update::Channel::Stable {
                    format!("Kiln {ver} is ready")
                } else {
                    format!("Kiln {ver} ({}) is ready", kind.label().to_lowercase())
                };
                let failed = update::install_error();
                let mut form = Dialog::new(title).main("Install update").cancel("Later");
                if failed.is_some() {
                    form = form.other("Open releases page", "Download it by hand");
                }
                let answer = form.show(&ctx, |ui, buttons| {
                    ui.label(
                        egui::RichText::new(format!("You have {}. Nothing is downloaded until you press Install update.", update::VERSION))
                            .color(theme::TEXT_SECONDARY),
                    );
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                        for line in notes.lines() {
                            let t = line.trim();
                            if t.is_empty() {
                                ui.add_space(4.0);
                            } else if let Some(h) = t.strip_prefix("**").and_then(|x| x.strip_suffix("**")) {
                                ui.label(egui::RichText::new(h).strong().color(theme::TEXT));
                            } else {
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(t.trim_start_matches("- "))
                                            .size(crate::theme::text::BODY)
                                            .color(theme::TEXT_SECONDARY),
                                    )
                                    .wrap(),
                                );
                            }
                        }
                    });
                    if let Some(why) = &failed {
                        buttons.error(format!("The last try failed: {why}."));
                    }
                });
                match answer {
                    Answer::Waiting => {}
                    Answer::Other(_) => {
                        if crate::open_target::open_target(&format!("https://github.com/{}/releases", update::REPO)).is_err() {
                            crate::modules::notify(crate::modules::Level::Warn, "Couldn't open the releases page");
                        }
                    }
                    Answer::Main | Answer::Cancel => {
                        ctx.data_mut(|d| d.insert_temp(flag, false));
                        if answer == Answer::Main {
                            update::install(&ctx);
                        }
                    }
                }
            }
        }
        State::Downloading { .. } => {
            ui.add(crate::theme::look::progress(update::progress()).desired_width(112.0).text("Downloading"));
        }
        State::Ready { ver } => {
            if crate::theme::btn(ui, "Restart to update")
                .on_hover_text(format!("{ver} is installed; it starts after a restart (you will be asked to save first)"))
                .clicked()
            {
                update::request_relaunch();
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        State::Idle | State::Checking | State::UpToDate | State::Failed(_) => {}
    }
}

static UPDATE_LATER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The toast's height plus gap: other toasts stack above it.
pub(super) const UPDATE_TOAST_LIFT: f32 = 104.0;

pub(super) fn update_toast_wanted() -> bool {
    use crate::update::State;
    !UPDATE_LATER.load(std::sync::atomic::Ordering::Relaxed)
        && matches!(crate::update::state(), State::Available { .. } | State::Ready { .. })
}

/// A card at the bottom right, never modal: "Later" hides it until the next launch. No network, no card.
pub(super) fn update_toast(ctx: &egui::Context) {
    use crate::update::{self, State};
    if !update_toast_wanted() {
        return;
    }
    let st = update::state();
    let (ver, ready) = match &st {
        State::Available { ver, .. } => (ver.clone(), false),
        State::Ready { ver } => (ver.clone(), true),
        _ => return,
    };
    let (what, why) = if ready {
        ("Restart to update", "Installed. Kiln asks you to save first.")
    } else {
        ("Install update", "Nothing is downloaded until you press Install update.")
    };
    let (mut later, mut go) = (false, false);
    egui::Area::new(egui::Id::unique("kiln_update_toast"))
        .anchor(egui::Align2::RIGHT_BOTTOM, vec2(-16.0, -16.0))
        .order(egui::Order::Foreground)
        .interactable(true)
        .show(ctx, |ui| {
            let width = (ctx.content_rect().width() - 32.0).clamp(220.0, 340.0);
            egui::Frame::new()
                .fill(theme::DOCK)
                .stroke(egui::Stroke::new(1.0, theme::SEPARATOR))
                .corner_radius(8.0)
                .inner_margin(egui::Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(width - 24.0);
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(20.0, 20.0), egui::Sense::hover());
                        theme::glyph(ui.painter(), "import", r.center(), theme::SUCCESS);
                        ui.label(egui::RichText::new(format!("Kiln {ver} is ready")).strong().color(theme::TEXT));
                    });
                    ui.add(egui::Label::new(egui::RichText::new(why).color(theme::TEXT_SECONDARY)).wrap());
                    ui.add_space(4.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if theme::btn(ui, what).clicked() {
                            go = true;
                        }
                        if theme::btn(ui, "Later").clicked() {
                            later = true;
                        }
                    });
                });
        });
    if later {
        UPDATE_LATER.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    if go {
        if ready {
            update::request_relaunch();
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else {
            update::install(ctx);
        }
    }
}

#[cfg(all(test, feature = "m-engine"))]
#[path = "../../tests/unit/app/shell/dogfood/dogfood.rs"]
pub(crate) mod dogfood;
#[cfg(test)]
#[path = "../../tests/unit/app/shell/audit.rs"]
mod audit;
#[cfg(test)]
#[path = "../../tests/unit/app/shell/tutorial.rs"]
mod tutorial;
