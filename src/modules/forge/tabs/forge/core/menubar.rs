use super::*;
use eframe::egui::{Rect, pos2, vec2};

#[derive(Default)]
pub(super) struct BarCmds {
    pub save: bool,
    pub restart: bool,
    pub layout: Option<String>,
    pub workspace: Option<usize>,
}

impl Engine {
    pub(super) fn menubar(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>, cmds: &mut BarCmds, compact: bool) {
        if compact {
            crate::theme::kit::menu_button(ui, "Menu", |ui| self.menus(ui, acts, cmds));
        } else {
            self.menus(ui, acts, cmds);
        }
    }

    fn menus(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>, cmds: &mut BarCmds) {
        let project: PathBuf = self.project().unwrap_or_default();
        let (dirty, has_scene) = self.scene.as_ref().map_or((false, false), |scene| (scene.dirty, true));

        let layout_now: docking::Layout = self.xf.x.layout.clone();
        let layouts_now: std::collections::BTreeMap<String, docking::Layout> = self.xf.x.layouts.clone();
        crate::theme::kit::menu_button(ui, "File", |ui| {
            crate::theme::kit::menu_button(ui, "New scene", |ui| library::new_scene_menu(ui, &project, acts));
            if ui
                .add_enabled(has_scene && dirty, crate::theme::kit::Button::new("Save").shortcut_text("Ctrl+S"))
                .on_disabled_hover_text("Nothing to save")
                .clicked()
            {
                cmds.save = true;
                ui.close();
            }
            self.menu_scene_more(ui, acts);
        });
        crate::theme::kit::menu_button(ui, "Edit", |ui| {
            let undo_ok: bool = self.can_undo_any();
            let redo_ok: bool = self.can_redo_any();
            let (undo_name, redo_name) = (self.undo_label(), self.redo_label());
            if ui
                .add_enabled(
                    undo_ok,
                    crate::theme::kit::Button::new(if undo_name.is_empty() { "Undo".to_string() } else { format!("Undo {undo_name}") })
                        .shortcut_text("Ctrl+Z"),
                )
                .on_disabled_hover_text("Nothing to undo yet")
                .on_hover_text("Undo, including file moves and deletes")
                .clicked()
            {
                acts.push(Act::UndoAny);
                ui.close();
            }
            if ui
                .add_enabled(
                    redo_ok,
                    crate::theme::kit::Button::new(if redo_name.is_empty() { "Redo".to_string() } else { format!("Redo {redo_name}") })
                        .shortcut_text("Ctrl+Shift+Z"),
                )
                .on_disabled_hover_text("Nothing to redo")
                .clicked()
            {
                acts.push(Act::RedoAny);
                ui.close();
            }
            crate::theme::kit::menu_button(ui, "History", |ui| {
                let rows = self.history_rows();
                if rows.is_empty() {
                    ui.label("Nothing to undo yet");
                }
                for (index, (_, name)) in rows.iter().enumerate().take(30) {
                    if crate::theme::btn_any(ui, format!("{} · {}", index + 1, name))
                        .on_hover_text("Undo this and everything after it")
                        .clicked()
                    {
                        for _ in 0..=index {
                            acts.push(Act::UndoAny);
                        }
                        ui.close();
                    }
                }
            });
            self.menu_edit_more(ui, acts);
            ui.separator();
            // In Edit, where most programs keep project-wide replace (user, 2026-12-10).
            if theme::menu_item(ui, "Find and replace in the project…")
                .on_hover_text("Search every script, scene and text file; replace across all of them")
                .clicked()
            {
                acts.push(Act::FindInFiles);
                ui.close();
            }
        });
        // Project settings and Export live on the bar's Settings and Ship buttons (user, 2026-12-10).
        crate::theme::kit::menu_button(ui, "Project", |ui| {
            self.menu_project_more(ui, acts);
        });
        crate::theme::kit::menu_button(ui, "Debug", |ui| {
            if theme::menu_item(ui, "Restart the engine").on_hover_text("Reloads every script and autoload").clicked() {
                cmds.restart = true;
                ui.close();
            }
            self.menu_debug_more(ui, acts);
        });
        crate::theme::kit::menu_button(ui, "Editor", |ui| {
            if theme::menu_item(ui, "Editor settings...").clicked() {
                self.xf.x.ep.open = true;
                ui.close();
            }
            let bottom_now: Option<Bottom> = self.show_bottom.then_some(self.bottom);
            if let Some(chosen) = docking::windows_menu(ui, &layout_now, &layouts_now, bottom_now) {
                cmds.layout = Some(chosen);
            }
            self.split_menu(ui);
            // Was in the Stage's View menu (user, 2026-12-21); one switch for the 2D and 3D views.
            if ui
                .add(crate::theme::kit::Button::selectable(self.xf.nav.tool, "Run @tool scripts"))
                .on_hover_text(TOOL_SCRIPTS_TIP)
                .clicked()
            {
                self.xf.nav.tool = !self.xf.nav.tool;
            }
            self.menu_editor_more(ui, acts);
        });
        crate::theme::kit::menu_button(ui, "Help", |ui| {
            if theme::menu_item(ui, "Help and shortcuts...").clicked() {
                cmds.layout = Some("help".into());
                ui.close();
            }
            self.menu_help_more(ui, acts);
        });
    }

    pub(super) fn transport(&mut self, ui: &mut egui::Ui, ready: bool, cmds: &mut Transport, compact: bool) {
        crate::theme::enabled_group(ui, ready, "The engine is still starting", |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let white: Color32 = crate::theme::TEXT;
            if self.playing {
                if play_chip(ui, "stop", "Stop", "Stop the game (Esc)", theme::STOP, white, compact).clicked() {
                    cmds.stop = true;
                }
                let paused = self.xf.paused_game;
                let (glyph, label, tip) =
                    if paused { ("play", "Resume", "Carry on (F7)") } else { ("pause", "Pause", "Freeze the game (F7)") };
                if play_chip(ui, glyph, label, tip, theme::CONTROL, if paused { theme::SUCCESS } else { theme::WARNING }, compact).clicked()
                {
                    cmds.pause = true;
                }
                if play_chip(ui, "step_frame", "Step", "Run one frame (F8)", theme::CONTROL, theme::TEXT, compact).clicked() {
                    cmds.step = true;
                }
                // The running game is on the bar's Game tab (user, 2026-12-21).
            } else {
                if play_chip(ui, "play", "Play", "Play the game: the project's main scene (F5)", theme::PLAY, white, compact).clicked() {
                    cmds.play = true;
                }
                if play_chip(
                    ui,
                    "play_scene",
                    "Play scene",
                    "Play only the scene that is open (F6)",
                    theme::PLAY.gamma_multiply(0.45),
                    crate::theme::TEXT_SECONDARY,
                    compact,
                )
                .clicked()
                {
                    cmds.play_scene = true;
                }
            }
        });
    }

    /// Editor › Split the 3D view: one, two or four views (was in the Stage's View menu, user 2026-12-21).
    fn split_menu(&mut self, ui: &mut egui::Ui) {
        crate::theme::kit::menu_button(ui, "Split the 3D view", |ui| {
            let now: u8 = if self.xf.nav.quad {
                4
            } else if self.xf.nav.two {
                2
            } else {
                1
            };
            for (count, name, keys) in [(1u8, "One view", ""), (2, "Two views", "two_views"), (4, "Four views", "four_views")] {
                let shortcut: String = if keys.is_empty() { String::new() } else { keymap::binding(&self.xf.x.settings, keys) };
                if ui.add(crate::theme::kit::Button::selectable(now == count, name).shortcut_text(shortcut)).clicked() && now != count {
                    self.set_split(count);
                    ui.close();
                }
            }
        });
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

    pub(super) fn centred(&self, row: Rect, width: f32) -> Rect {
        Rect::from_center_size(row.center(), vec2(width, row.height()))
    }
}

#[derive(Default)]
pub(super) struct Transport {
    pub stop: bool,
    pub step: bool,
    pub pause: bool,
    pub play: bool,
    pub play_scene: bool,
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
        if resp.hovered() { theme::ACCENT } else { theme::ACCENT_FILL }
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
                "pause" => theme::WARNING,
                _ => theme::TEXT,
            }
        },
    );
    resp.on_hover_text(tip)
}

pub(super) fn play_chip(
    ui: &mut egui::Ui,
    glyph_id: &str,
    label: &str,
    tip: &str,
    fill: Color32,
    fg: Color32,
    compact: bool,
) -> egui::Response {
    let on: bool = ui.is_enabled();
    let galley = ui.painter().layout_no_wrap(label.to_string(), egui::FontId::proportional(crate::theme::text::BODY), fg);
    let (rect, resp) = ui.allocate_exact_size(vec2(if compact { 34.0 } else { galley.size().x + 40.0 }, 28.0), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, label));
    let shade: Color32 = if !on {
        theme::DOCK
    } else if resp.hovered() {
        fill.gamma_multiply(1.25)
    } else {
        fill
    };
    ui.painter().rect_filled(rect, 6.0, shade);
    if compact {
        theme::glyph(ui.painter(), glyph_id, rect.center(), if on { fg } else { theme::TEXT_MUTED });
    } else {
        theme::glyph(ui.painter(), glyph_id, pos2(rect.left() + 15.0, rect.center().y), if on { fg } else { theme::TEXT_MUTED });
        ui.painter().galley(
            pos2(rect.left() + 28.0, rect.center().y - galley.size().y / 2.0),
            galley,
            if on { fg } else { theme::TEXT_MUTED },
        );
    }
    resp.on_hover_text(tip)
}
