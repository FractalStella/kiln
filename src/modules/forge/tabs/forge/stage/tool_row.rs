//! The second row above the scene: the tools at the left, how the scene is shown at the right, one of each. The same
//! row stands above a running game, so playing changes the view and not the tools. It never wraps: with less room the
//! labels fold into icons (`theme::folding_bar`). The tools of the selected node are in pick_tools.rs.
use super::stage_overlay::TOOL_KEYS;
use super::*;
use crate::theme::{End, kit::MenuButton};
use crate::ui::menu;
use eframe::egui::{RichText, pos2, vec2};

/// The tools of the scene by `xf.tool`: icon, name, what it does.
const TOOLS: [(&str, &str, &str); 5] = [
    ("select", "Select", "Click a node to pick it, drag to pick several"),
    ("move", "Move", "Drag the picked nodes"),
    ("rotate", "Rotate", "Turn the picked nodes"),
    ("scale", "Scale", "Resize the picked nodes"),
    ("rect", "Rect", "Resize a screen node by its edges"),
];
/// The tools of a running game by `xf.x.game.mode`; the first hands the keyboard and mouse to the game.
pub(super) const GAME_TOOLS: [&str; 5] = ["Play", "Select", "Move", "Rotate", "Scale"];

/// How much of the row is folded away: labels out, then the menus as icons.
const FOLDS: usize = 3;

/// A drop-down of the row: its name and what it is set to, or only its icon when the row is folded.
fn drop_down(ui: &mut egui::Ui, small: bool, icon: &str, label: &str, tip: &str, add: impl FnOnce(&mut egui::Ui)) -> egui::Response {
    if small {
        return menu::icon(ui, icon, tip, add);
    }
    MenuButton::new(format!("{label}  ▾")).stays_open().ui(ui, add).0.on_hover_text(tip)
}

impl Engine {
    /// The row above the scene, or above the Game tab with `game`: the same tools in the same places. What does not
    /// work on a running game is greyed there, and the game's own switch and menu join the row.
    pub(super) fn tool_row(&mut self, ui: &mut egui::Ui, game: bool, acts: &mut Vec<Act>) {
        let scene3 = self.scene.as_ref().is_some_and(|s| s.is3d);
        let flat = if game { self.xf.mode2d || !scene3 } else { self.main_screen_now() == Some(main_screen::Screen::Flat) };
        let playing = self.playing;
        let content = (game, playing, flat, self.xf.nav.shade, self.xf.local, self.through());
        let why = "Only for the scene: open its tab";
        self.arrange_sync();
        theme::tool_strip(ui, "forge_tools", |ui| {
            theme::folding_bar(ui, "forge_tools", content, theme::size::BAR, FOLDS, |ui, end, fold| match end {
                End::Left => {
                    if game {
                        let idle = "These work on a running game: press Play first";
                        theme::enabled_group(ui, playing, idle, |ui| self.game_tools(ui));
                        theme::enabled_group(ui, false, why, |ui| self.scene_only_tools(ui));
                    } else {
                        self.scene_tools(ui);
                        self.scene_only_tools(ui);
                    }
                    ui.separator();
                    theme::enabled_group(ui, !game, why, |ui| self.placing(ui, flat, fold));
                    if game {
                        ui.separator();
                        theme::enabled_group(ui, playing, "No game is running", |ui| self.game_input(ui));
                    }
                    if !game {
                        self.pick_tools(ui, fold, acts);
                    }
                }
                End::Right => {
                    theme::enabled_group(ui, !game, why, |ui| self.main_screen_switcher(ui, flat));
                    if game {
                        let tip = "Speed, screen shape, the free camera and where the game shows";
                        drop_down(ui, fold > 1, "gauge", "Game", tip, |ui| self.game_menu(ui, acts));
                    }
                    self.show_menu(ui, game, !flat, fold > 1);
                    if !flat {
                        theme::enabled_group(ui, !game, why, |ui| {
                            self.shading_menu(ui, fold > 1);
                            self.camera_menu(ui, fold > 1);
                        });
                    }
                }
            });
        });
    }

    /// The tools for the selected node. The row keeps the same room for them whatever is selected, and they use what
    /// is free up to its right end too, so that nothing moves with the selection.
    fn pick_tools(&mut self, ui: &mut egui::Ui, fold: usize, acts: &mut Vec<Act>) {
        ui.separator();
        let least = if fold + 1 < FOLDS { pick_tools::LEAST_ROOM } else { pick_tools::LEAST_ROOM_SMALL };
        let (kept, _) = ui.allocate_exact_size(vec2(least, ui.available_height()), egui::Sense::hover());
        let end = pos2(ui.max_rect().right().max(kept.right()), kept.bottom());
        self.pick_bar(ui, egui::Rect::from_min_max(kept.min, end), acts);
    }

    fn game_tools(&mut self, ui: &mut egui::Ui) {
        let own_window = self.game_host.is_some();
        for (index, (glyph, name, _)) in TOOLS.iter().enumerate().take(GAME_TOOLS.len() - 1) {
            let mode = index as u8 + 1;
            let tip = match mode {
                1 => "Click a part of the running game to pick it",
                2 => "Drag the picked node",
                3 => "Drag sideways to turn the picked node",
                _ => "Drag sideways to resize the picked node",
            };
            // The game's own process only takes picks; a node is then changed in Properties.
            theme::enabled_group(ui, mode == 1 || !own_window, "Pick a node with Select, then change it in Properties", |ui| {
                if theme::tool_button(ui, glyph, self.xf.x.game.mode == mode, name, "", tip).clicked() {
                    self.xf.x.game.mode = mode;
                }
            });
        }
    }

    /// Who has the keyboard and mouse: the game, or the tools.
    fn game_input(&mut self, ui: &mut egui::Ui) {
        let mut to_game = self.xf.x.game.mode == 0;
        let tip = "Give the game the input: keyboard, mouse and gamepad go to it";
        if theme::icon_toggle(ui, &mut to_game, "keyboard", tip).changed() {
            self.xf.x.game.mode = if to_game { 0 } else { 1 };
        }
    }

    fn scene_tools(&mut self, ui: &mut egui::Ui) {
        for index in 0..GAME_TOOLS.len() - 1 {
            self.scene_tool(ui, index);
        }
    }

    fn scene_tool(&mut self, ui: &mut egui::Ui, index: usize) {
        let (glyph, name, tip) = TOOLS[index];
        let on = self.xf.tool == index as u8 && !self.holds_pick_tool();
        if theme::tool_button(ui, glyph, on, name, &keymap::KEYS.label(TOOL_KEYS[index]), tip).clicked() {
            self.xf.tool = index as u8;
            self.drop_pick_tool();
        }
    }

    /// The tools that a running game has not: Rect and the ruler.
    fn scene_only_tools(&mut self, ui: &mut egui::Ui) {
        self.scene_tool(ui, TOOLS.len() - 1);
        let on = self.xf.x.arrange.ruler_on;
        if theme::tool_button(ui, "measure", on, "Ruler", &keymap::KEYS.label("ruler"), "Drag in the view to measure").clicked() {
            self.xf.x.arrange.ruler_on = !on;
            self.xf.x.arrange.ruler = None;
        }
    }

    /// Whose axes and pivot the tools use, and what they snap to.
    fn placing(&mut self, ui: &mut egui::Ui, flat: bool, fold: usize) {
        let (glyph, name) = if self.xf.local { ("axes", "Local") } else { ("globe", "Global") };
        let tip = "Whose axes and which point the tools turn and move around";
        drop_down(ui, fold > 1, glyph, name, tip, |ui| {
            theme::section(ui, "Axes");
            menu::value(ui, &mut self.xf.local, true, &keymap::KEYS.row("Local: the node's own", "local"));
            menu::value(ui, &mut self.xf.local, false, "Global: the world's");
            theme::section(ui, "Turn and resize around");
            let own = &mut self.xf.x.arrange.own_origins;
            menu::value(ui, own, false, "The middle of the selection");
            menu::value(ui, own, true, "Each node's own pivot");
        });
        let tip = keymap::KEYS.tip("Snap to steps. Hold Ctrl to flip it while dragging", "snap");
        theme::icon_toggle(ui, &mut self.xf.snap, "snap", &tip);
        let steps = if flat {
            format!("{} px  {}°", self.xf.step, self.xf.x.arrange.rot_step)
        } else {
            format!("{} m  {}°", self.xf.step, self.xf.x.arrange.rot_step)
        };
        let resp = drop_down(ui, fold > 0, "snap_edges", &steps, "Snap steps, and what else a dragged node snaps to", |ui| {
            self.snap_rows(ui, flat);
        });
        // The command for it does nothing where the button is greyed (the Game tab).
        if std::mem::take(&mut self.xf.x.arrange.snap_open) && ui.is_enabled() {
            egui::Popup::open_id(ui.ctx(), egui::Popup::default_response_id(&resp));
        }
    }

    fn snap_rows(&mut self, ui: &mut egui::Ui, flat: bool) {
        let arrange = &mut self.xf.x.arrange;
        theme::kit::prop_row(ui, "Move by", "", |ui| {
            let unit = if flat { " px" } else { " m" };
            ui.add(theme::kit::DragValue::new(&mut self.xf.step).range(0.01..=1000.0).speed(0.1).suffix(unit));
        });
        theme::kit::prop_row(ui, "Turn by", "", |ui| {
            ui.add(theme::kit::DragValue::new(&mut arrange.rot_step).range(0.1..=180.0).speed(0.5).suffix("°"));
        });
        theme::kit::prop_row(ui, "Resize by", "", |ui| {
            ui.add(theme::kit::DragValue::new(&mut arrange.scale_step).range(0.01..=10.0).speed(0.01));
        });
        ui.separator();
        if flat {
            menu::check(ui, &mut arrange.smart, "Smart snap").on_hover_text("Line up with the edges and middles of other nodes");
        } else {
            menu::check(ui, &mut arrange.surface, "Surface snap").on_hover_text("A dragged node sticks to whatever is under the pointer");
        }
    }

    /// Whether the view looks through a camera of the scene.
    pub(super) fn through(&self) -> bool {
        !self.xf.nav.look_through.is_empty()
    }

    /// How 3D objects are drawn: the common modes, and Godot's debug views in a submenu.
    fn shading_menu(&mut self, ui: &mut egui::Ui, small: bool) {
        let now = nav::SHADING_NAMES.get(self.xf.nav.shade as usize).copied().unwrap_or("Shaded");
        drop_down(ui, small, "opacity", now, "How 3D objects are drawn", |ui| {
            for (index, name) in nav::SHADING_NAMES.iter().enumerate().take(nav::BASIC_SHADING) {
                menu::value(ui, &mut self.xf.nav.shade, index as u8, name);
            }
            menu::sub(ui, "bug", "Debug views", |ui| {
                for (index, name) in nav::SHADING_NAMES.iter().enumerate().skip(nav::BASIC_SHADING) {
                    menu::value(ui, &mut self.xf.nav.shade, index as u8, name);
                }
            });
        });
    }

    /// What is drawn over the scene or the running game.
    fn show_menu(&mut self, ui: &mut egui::Ui, game: bool, is3d: bool, small: bool) {
        // Recorded heat and the running game name scenes by their res:// path.
        let scene: String = match self.scene.as_ref().map(|s| s.path.clone()) {
            Some(path) if path.starts_with("res://") => path,
            Some(path) => format!("res://{path}"),
            None => String::new(),
        };
        let tip = "What is drawn over the scene. Drop a node here to follow it with the play heat";
        let resp = drop_down(ui, small, "eye", "Show", tip, |ui| {
            theme::enabled_group(ui, !game, "Only in the scene", |ui| {
                menu::check(ui, &mut self.xf.nav.grid, "Grid");
                if !is3d {
                    // One switch for the rulers and their guides: turning it off removes the guides (user, 2026-12-21).
                    let rulers = menu::check(ui, &mut self.xf.nav.rulers, "Rulers");
                    if rulers.on_hover_text("At the view's edges; drag from them to make guides. Off removes the guides").changed()
                        && !self.xf.nav.rulers
                    {
                        self.xf.nav.guides.clear();
                    }
                }
            });
            menu::check(ui, &mut self.xf.stats, "Statistics")
                .on_hover_text("Frames per second, draw calls, objects and memory, in the status bar");
            ui.separator();
            self.gizmos_menu(ui, is3d);
            menu::sub(ui, "chart", "Play heat", |ui| self.heat_rows(ui, &scene))
                .response
                .on_hover_text("Where the player went, stopped and died while you played");
            let language = menu::sub(ui, "globe", "Language", |ui| self.language_rows(ui));
            // The list is asked for once, when the submenu opens: languages may have been added since.
            let opened = language.inner.is_some();
            let key = language.response.id.with("was_open");
            let was_open = ui.data_mut(|d| std::mem::replace(d.get_temp_mut_or_default::<bool>(key), opened));
            if opened && !was_open {
                self.call("locales", Value::Null, Rk::Locales);
            }
            language.response.on_hover_text("Preview the scene in another language");
        });
        if let Some(drop) = resp.dnd_release_payload::<super::types::NodeDrop>()
            && !scene.is_empty()
        {
            let path: String = if drop.path.is_empty() { ".".to_string() } else { drop.path.clone() };
            self.xf.x.play_heat.set_follow(&scene, &path);
            self.xf.x.play_heat.show = true;
            notify(Level::Info, format!("Play heat now follows {}", drop.name));
        }
    }

    /// Play heat: where the followed node went, stopped and died while you played.
    fn heat_rows(&mut self, ui: &mut egui::Ui, scene: &str) {
        let following: Option<String> = self.xf.x.play_heat.follow.get(scene).cloned();
        crate::ui::menu::check(ui, &mut self.xf.x.play_heat.show, "Show the play heat");
        let followed: String = match following.as_deref() {
            Some(".") => "Following the scene root".to_string(),
            Some(path) => format!("Following {}", path.rsplit('/').next().unwrap_or(path)),
            None => "Following the player group".to_string(),
        };
        ui.label(RichText::new(followed).size(crate::theme::text::SMALL).color(theme::TEXT_MUTED));
        if crate::ui::menu::item_if(ui, !scene.is_empty(), "clear", "Clear this scene's heat").clicked() {
            self.xf.x.play_heat.clear(&scene);
            ui.close();
        }
    }

    /// The preview language: off, pseudo-language (long accented text to find layout problems) or one of the game's
    /// languages, in one list (user, 2026-12-21).
    fn language_rows(&mut self, ui: &mut egui::Ui) {
        let locales: Vec<String> = self.xf.x.locales.clone();
        // (pseudo-language, locale)
        let mut chosen: Option<(bool, String)> = None;
        let off: bool = !self.xf.x.pseudoloc && self.xf.x.preview_locale.is_empty();
        if crate::ui::menu::choice(ui, off, "Off").clicked() {
            chosen = Some((false, String::new()));
            ui.close();
        }
        if crate::ui::menu::choice(ui, self.xf.x.pseudoloc, "Pseudo-language")
            .on_hover_text("Longer, accented text to find words that do not fit")
            .clicked()
        {
            chosen = Some((true, String::new()));
            ui.close();
        }
        for locale in &locales {
            if crate::ui::menu::choice(ui, !self.xf.x.pseudoloc && self.xf.x.preview_locale == *locale, &locale).clicked() {
                chosen = Some((false, locale.clone()));
                ui.close();
            }
        }
        if let Some((pseudo, locale)) = chosen {
            self.xf.x.pseudoloc = pseudo;
            if locale != self.xf.x.preview_locale {
                self.call("preview_locale", json!([locale]), Rk::Quiet);
                self.xf.x.preview_locale = locale;
            }
        }
    }

    /// The 3D camera: projection, how many views, how it moves, the preview light and the saved views. The game
    /// camera's view is the Game tab; a selected camera previews itself in a corner (user, 2026-12-21).
    fn camera_menu(&mut self, ui: &mut egui::Ui, small: bool) {
        let current_cam: [f32; 6] = self.cam3;
        let mut recall: Option<[f32; 6]> = None;
        let mut remove: Option<usize> = None;
        let mut save_view: bool = false;
        let fly_before: (f32, bool) = (self.xf.x.settings.fly_speed, self.xf.x.settings.inertia);
        let rename_id = egui::Id::unique("forge_view_rename");
        let mut renaming: Option<usize> = ui.ctx().data(|d| d.get_temp(rename_id));
        let through = self.through();
        let now = match (through, self.xf.nav.ortho) {
            (true, _) => "Through camera",
            (_, true) => "Flat view",
            _ => "Perspective",
        };
        drop_down(ui, small, "camera", now, "Projection, views, fly speed and preview light", |ui| {
            for (ortho, name) in [(false, "Perspective"), (true, "Flat view")] {
                if menu::choice(ui, !through && self.xf.nav.ortho == ortho, name).clicked() {
                    self.xf.nav.ortho = ortho;
                    self.xf.nav.look_through.clear();
                }
            }
            if through {
                menu::choice(ui, true, &format!("Through {}", self.xf.nav.look_through));
            }
            crate::theme::section(ui, "Views");
            let views = if self.xf.nav.quad {
                4
            } else if self.xf.nav.two {
                2
            } else {
                1
            };
            for (count, name) in [(1, "One view"), (2, "Two views"), (4, "Four views")] {
                if menu::choice(ui, views == count, name).clicked() {
                    self.set_split(count);
                }
            }
            crate::theme::section(ui, "Moving");
            ui.add(crate::theme::kit::Slider::new(&mut self.xf.x.settings.fly_speed, 0.1..=10.0).text("Fly speed").suffix("×"))
                .on_hover_text("How fast the camera moves while you hold the right mouse button");
            crate::ui::menu::check(ui, &mut self.xf.x.settings.inertia, "Smooth fly")
                .on_hover_text("Flying (hold the right mouse button, WASD) eases in and out instead of starting and stopping at once");
            crate::theme::section(ui, "Preview light");
            crate::ui::menu::check(ui, &mut self.xf.nav.scene_env, "Use this scene's own sky and light")
                .on_hover_text("Off: a preview sun and sky light the scene while you look around");
            if !self.xf.nav.scene_env {
                let mut pitch: f32 = self.xf.nav.sun[0].to_degrees();
                let mut yaw: f32 = self.xf.nav.sun[1].to_degrees();
                ui.add(crate::theme::kit::Slider::new(&mut pitch, -90.0..=90.0).text("Sun up and down").suffix("°"));
                ui.add(crate::theme::kit::Slider::new(&mut yaw, -180.0..=180.0).text("Sun around").suffix("°"));
                ui.add(crate::theme::kit::Slider::new(&mut self.xf.nav.sun[2], 0.0..=4.0).text("Sun brightness"));
                self.xf.nav.sun[0] = pitch.to_radians();
                self.xf.nav.sun[1] = yaw.to_radians();
            }
            crate::theme::section(ui, "Saved views");
            if crate::ui::menu::item(ui, "save", "Save this view").clicked() {
                save_view = true;
            }
            for (index, (name, cam)) in self.xf.nav.bookmarks.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    if renaming == Some(index) {
                        let edit = ui.add(crate::theme::kit::TextEdit::singleline(name).desired_width(130.0));
                        edit.request_focus();
                        if edit.lost_focus() {
                            renaming = None;
                        }
                    } else {
                        let pick = crate::theme::btn_any(ui, name.as_str()).on_hover_text("Go to this view; double-click to rename it");
                        if pick.double_clicked() {
                            renaming = Some(index);
                        } else if pick.clicked() {
                            recall = Some(*cam);
                            ui.close();
                        }
                    }
                    if crate::theme::icon_btn(ui, "delete", "Forget this view").clicked() {
                        remove = Some(index);
                    }
                });
            }
        });
        ui.ctx().data_mut(|d| match renaming {
            Some(index) => {
                d.insert_temp(rename_id, index);
            }
            None => d.remove::<usize>(rename_id),
        });
        if fly_before != (self.xf.x.settings.fly_speed, self.xf.x.settings.inertia) {
            super::settings::save(&self.xf.x.settings);
            self.xf.nav.fly_speed = self.xf.x.settings.fly_speed;
            self.xf.nav.inertia = self.xf.x.settings.inertia;
        }
        if save_view {
            let name: String = format!("View {}", self.xf.nav.bookmarks.len() + 1);
            self.xf.nav.bookmarks.push((name, current_cam));
        }
        if let Some(index) = remove {
            self.xf.nav.bookmarks.remove(index);
        }
        if let Some(cam) = recall {
            self.cam3 = cam;
            self.send_cams();
        }
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/stage/tool_row/tests.rs"]
mod tests;
