//! What Forge puts in Kiln's own top bar: its menus in the ☰ (`Tab::menus`), Play in the middle (`Tab::bar_middle`) and
//! Export at the end (`Tab::bar_end`). Forge has no bar of its own.
use super::*;
use crate::ui::menu;
use eframe::egui::vec2;

/// Play and Stop are the same width, so nothing beside them moves when the game starts.
const PLAY_W: f32 = 72.0;

impl Engine {
    /// Whether a game is open in a running engine: only then do Forge's menus and Export have something to act on.
    fn in_game(&self) -> bool {
        self.host.as_ref().is_some_and(|h| h.is_ready()) && !self.xf.x.start_open && self.proj.is_some()
    }

    pub(super) fn menus_ui(&mut self, ui: &mut egui::Ui) {
        if !self.in_game() {
            return;
        }
        let mut acts: Vec<Act> = vec![];
        self.menu_rows(ui, &mut acts);
        for act in acts {
            self.run(act);
        }
    }

    /// Forge's rows in Edit (`Tab::edit_items`).
    pub(super) fn edit_rows(&mut self, ui: &mut egui::Ui) {
        if !self.in_game() {
            return;
        }
        let mut acts: Vec<Act> = vec![];
        ui.separator();
        self.menu_edit_more(ui, &mut acts);
        ui.separator();
        // In Edit, where most programs keep project-wide replace (user, 2026-12-10).
        if menu::item(ui, "search", "Find and replace in the project…")
            .on_hover_text("Search every script, scene and text file; replace across all of them")
            .clicked()
        {
            acts.push(Act::FindInFiles);
            ui.close();
        }
        for act in acts {
            self.run(act);
        }
    }

    /// Undo and Redo of the open game, file moves and deletes included. The History panel lists every step.
    /// False while a script is in the middle: there the keys belong to its text.
    pub(super) fn undo_or_redo(&mut self, redo: bool) -> bool {
        if self.center != 0 {
            return false;
        }
        if self.in_game() {
            self.run(if redo { Act::RedoAny } else { Act::UndoAny });
        }
        true
    }

    pub(super) fn next_step(&self, redo: bool) -> UndoNext {
        if self.center != 0 {
            return UndoNext::Unknown;
        }
        let any = if redo { self.can_redo_any() } else { self.can_undo_any() };
        if !self.in_game() || !any {
            return UndoNext::Nothing;
        }
        UndoNext::Step(if redo { self.redo_label() } else { self.undo_label() })
    }

    fn menu_rows(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let project: PathBuf = self.project().unwrap_or_default();
        let unsaved = self.scene.as_ref().is_some_and(|scene| scene.dirty);
        menu::named(ui, "play_scene", "Scene", |ui| {
            menu::sub(ui, "plus", "New scene", |ui| library::new_scene_menu(ui, &project, acts));
            if menu::item_if(ui, unsaved, "save", "Save  Ctrl+S").on_disabled_hover_text("Nothing to save").clicked() {
                self.call("save", json!([]), Rk::Saved(false));
                ui.close();
            }
            self.menu_scene_more(ui, acts);
        });
        menu::named(ui, "box", "Project", |ui| self.menu_project_more(ui, acts));
        menu::named(ui, "bug", "Debug", |ui| {
            if menu::item(ui, "refresh", "Restart the engine").on_hover_text("Reloads every script and autoload").clicked() {
                self.crash = Crash::default();
                self.stop();
                ui.close();
            }
            self.menu_debug_more(ui, acts);
        });
        menu::named(ui, "docks", "View", |ui| {
            self.windows_menu(ui);
            // One switch for the 2D and 3D views (user, 2026-12-21).
            if menu::tick(ui, self.xf.nav.tool, "Run @tool scripts").on_hover_text(TOOL_SCRIPTS_TIP).clicked() {
                self.xf.nav.tool = !self.xf.nav.tool;
            }
            self.menu_editor_more(ui, acts);
            ui.separator();
            if menu::item(ui, "gear", "Editor settings...").clicked() {
                self.xf.x.ep.open = true;
                ui.close();
            }
        });
        menu::named(ui, "help", "Help", |ui| self.menu_help_more(ui, acts));
    }

    /// Play, and the buttons of a running game beside it: always there, so none of them moves when the game starts.
    pub(super) fn play_buttons(&mut self, ui: &mut egui::Ui) {
        if self.host.is_none() || self.xf.x.start_open || self.proj.is_none() {
            return;
        }
        let ready = self.host.as_ref().is_some_and(|h| h.is_ready());
        theme::enabled_group(ui, ready, "The engine is still starting", |ui| {
            ui.spacing_mut().item_spacing.x = theme::size::GAP_S;
            if self.playing {
                if theme::btn_icon_wide(ui, "stop", "Stop", PLAY_W).on_hover_text("Stop the game (Esc)").clicked() {
                    self.stop_playing();
                }
            } else if theme::btn_icon_wide(ui, "play", "Play", PLAY_W)
                .on_hover_text(keymap::KEYS.tip("Play the game: the project's main scene", "play"))
                .clicked()
            {
                self.play(None);
            }
            let key = |id: &str| keymap::KEYS.label(id);
            let scene = self.scene.as_ref().map(|s| s.path.clone()).filter(|_| !self.playing);
            theme::enabled_group(ui, scene.is_some(), "Open a scene, with no game running", |ui| {
                let tip = "Play only the scene that is open";
                if theme::tool_button(ui, "play_scene", false, "Play scene", &key("play_scene"), tip).clicked() {
                    self.play(scene.clone());
                }
            });
            theme::enabled_group(ui, self.playing, "No game is running", |ui| {
                let (glyph, name, tip) =
                    if self.xf.paused_game { ("play", "Resume", "Carry on") } else { ("pause", "Pause", "Freeze the game") };
                if theme::tool_button(ui, glyph, self.xf.paused_game, name, &key("pause"), tip).clicked() {
                    self.toggle_pause();
                }
                if theme::tool_button(ui, "step_frame", false, "Step", &key("step"), "Run one frame").clicked() {
                    self.step_game();
                }
            });
        });
    }

    /// The end of the top bar: Export opens the page with the budget, the profiles and the builds.
    pub(super) fn export_button(&mut self, ui: &mut egui::Ui) {
        if self.in_game() && crate::ui::export_card::page_button(ui, self.xf.station == forge::Station::Fire, "Budget, profiles and builds")
        {
            self.apply_workspace(workspaces::WORKSPACE_SHIP);
        }
    }

    /// Shows one, two or four 3D views.
    pub(super) fn set_split(&mut self, count: u8) {
        self.xf.nav.quad = count == 4;
        self.xf.nav.two = count == 2;
        if count == 1 {
            self.xf.nav.quad_view = 0;
        }
        self.sent_size = (0, 0);
    }
}

pub(super) const TRANSPORT_BUTTON: f32 = 40.0;
const TOOL_SCRIPTS_TIP: &str = "Scripts marked @tool run in the scene view like in the Godot editor (Engine.is_editor_hint() is true). Other scripts stay switched off. Turn off if a tool script misbehaves.";
pub(super) const DEBUG_STEPS: [(&str, &str, &str, &str); 4] = [
    ("play", "Continue", "F5", "continue"),
    ("step_into", "Step into", "F11", "step"),
    ("step_over", "Step over", "F10", "next"),
    ("step_out", "Step out", "Shift+F11", "out"),
];

pub(super) fn transport_button(ui: &mut egui::Ui, glyph: &str, label: &str, tip: &str, primary: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(TRANSPORT_BUTTON, 28.0), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
    let on = ui.is_enabled();
    let fill = if !on {
        theme::DOCK
    } else if glyph == "play" || glyph == "stop" {
        let base = if glyph == "play" { theme::PLAY } else { theme::STOP };
        if resp.hovered() { base.gamma_multiply(1.25) } else { base }
    } else if primary {
        theme::look::State::of(&resp, false).control_fill()
    } else if resp.hovered() {
        theme::CONTROL
    } else {
        theme::DOCK
    };
    ui.painter().rect_filled(rect, 6.0, fill);
    theme::glyph(
        ui.painter(),
        glyph,
        rect.center(),
        if !on {
            theme::TEXT_MUTED
        } else if primary || glyph == "play" || glyph == "stop" {
            crate::theme::TEXT
        } else {
            match glyph {
                "play_scene" => theme::SUCCESS,
                "pause" => theme::TOOL,
                _ => theme::TEXT,
            }
        },
    );
    resp.on_hover_text(tip)
}
