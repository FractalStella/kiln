// What is left of Kiln's old window. The rest is in `crates/window/` (bar, tabs, files, unsaved work, messages) and
// `crates/kiln/` (start, crash reports, the window's place). These parts wait for Home, the settings, the wallpapers and the
// counting of what is used.
mod home_screen;
mod linked;
mod modules;
mod prefs;
mod projects_ui;
mod renumber;
mod tab_table;
mod usage_question;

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
        crate::update::set_channel(s.prefs.update_channel);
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

#[cfg(all(test, feature = "m-engine"))]
#[path = "../../tests/unit/app/shell/dogfood/dogfood.rs"]
pub(crate) mod dogfood;
#[cfg(test)]
#[path = "../../tests/unit/app/shell/audit.rs"]
mod audit;
#[cfg(test)]
#[path = "../../tests/unit/app/shell/tutorial.rs"]
mod tutorial;
