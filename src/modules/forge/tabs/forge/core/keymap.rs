use super::*;
use eframe::egui::{Key, Modifiers};

pub const COMMANDS: [(&str, &str, &str); 38] = [
    ("save", "Save", "Ctrl+S"),
    ("save_as", "Save the scene as", "Ctrl+Shift+S"),
    ("save_all", "Save everything", "Ctrl+Alt+S"),
    ("undo", "Undo", "Ctrl+Z"),
    ("redo", "Redo", "Ctrl+Shift+Z"),
    ("new_scene", "New scene", "Ctrl+N"),
    ("close_scene", "Close the scene tab", "Ctrl+W"),
    ("reopen_scene", "Reopen the closed scene", "Ctrl+Shift+T"),
    ("next_tab", "Next scene tab", "Ctrl+Tab"),
    ("prev_tab", "Previous scene tab", "Ctrl+Shift+Tab"),
    ("duplicate", "Duplicate the selection", "Ctrl+D"),
    ("group", "Put the selection in a group node", "Ctrl+G"),
    ("delete", "Delete the selection", "Delete"),
    ("rename", "Rename the node", "F2"),
    ("add_node", "Add a node", "Ctrl+A"),
    ("instance_scene", "Place a scene", "Ctrl+Shift+A"),
    ("play", "Play the project", "F5"),
    ("play_scene", "Play this scene", "F6"),
    ("stop", "Stop the game", "F8"),
    ("quick_open", "Quick open a scene", "Ctrl+Shift+O"),
    ("quick_script", "Quick open a script", "Ctrl+Alt+O"),
    ("quick_resource", "Quick open any file", "Shift+Alt+O"),
    ("library", "Show the Library", "Ctrl+O"),
    ("drawer", "Library drawer", "Ctrl+Space"),
    ("maximize", "Maximise the view", "Shift+Space"),
    ("focus_mode", "Focus mode", "Ctrl+Shift+F11"),
    ("settings", "Stage settings", "Ctrl+Comma"),
    ("snap_floor", "Snap the selection to the floor", "PageDown"),
    ("screen_2d", "Main screen: 2D", "Ctrl+F1"),
    ("screen_3d", "Main screen: 3D", "Ctrl+F2"),
    ("screen_script", "Main screen: Script", "Ctrl+F3"),
    ("screen_game", "Main screen: Game", "Ctrl+F4"),
    ("project_find", "Find and replace in the project", "Ctrl+Shift+R"),
    ("lock", "Lock the selection", "Ctrl+L"),
    ("unlock", "Unlock the selection", "Ctrl+Shift+L"),
    ("ruler", "Ruler", "M"),
    ("two_views", "Two views", "Ctrl+Alt+2"),
    ("four_views", "Four views", "Ctrl+Alt+4"),
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Combo {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub key: Key,
}

pub fn parse(text: &str) -> Option<Combo> {
    let mut out: Combo = Combo { ctrl: false, shift: false, alt: false, key: Key::Escape };
    let mut found: bool = false;
    for part in text.split('+').map(str::trim) {
        match part {
            "Ctrl" => out.ctrl = true,
            "Shift" => out.shift = true,
            "Alt" => out.alt = true,
            name => {
                out.key = Key::from_name(name)?;
                found = true;
            }
        }
    }
    found.then_some(out)
}

pub fn describe(modifiers: Modifiers, key: Key) -> String {
    let mut out: String = String::new();
    for (held, name) in [(modifiers.command || modifiers.ctrl, "Ctrl+"), (modifiers.shift, "Shift+"), (modifiers.alt, "Alt+")] {
        if held {
            out.push_str(name);
        }
    }
    out.push_str(key.name());
    out
}

pub fn binding(settings: &settings::Settings, id: &str) -> String {
    if let Some(chosen) = settings.keys.get(&format!("cmd:{id}")) {
        return chosen.clone();
    }
    COMMANDS.iter().find(|entry| entry.0 == id).map(|entry| entry.2.to_string()).unwrap_or_default()
}

fn matches(combo: Combo, modifiers: Modifiers, key: Key) -> bool {
    combo.key == key && combo.ctrl == (modifiers.command || modifiers.ctrl) && combo.shift == modifiers.shift && combo.alt == modifiers.alt
}

pub fn pressed(settings: &settings::Settings, ctx: &egui::Context) -> Vec<&'static str> {
    let events: Vec<(Key, Modifiers)> = ctx.input(|input| {
        input
            .events
            .iter()
            .filter_map(|event| match event {
                egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } => Some((*key, *modifiers)),
                _ => None,
            })
            .collect()
    });
    let mut out: Vec<&'static str> = vec![];
    for (key, modifiers) in events {
        let hit: Option<&'static str> = COMMANDS
            .iter()
            .find(|entry| parse(&binding(settings, entry.0)).is_some_and(|combo| matches(combo, modifiers, key)))
            .map(|entry| entry.0);
        match hit {
            Some(id) => out.push(id),
            None => {
                if matches(Combo { ctrl: true, shift: false, alt: false, key: Key::Y }, modifiers, key) {
                    out.push("redo");
                } else if matches(Combo { ctrl: false, shift: false, alt: true, key: Key::O }, modifiers, key) {
                    out.push("quick_script");
                }
            }
        }
    }
    out
}

impl Engine {
    pub(super) fn quiet_command(&mut self, id: &str, acts: &mut Vec<Act>) {
        let in_scene: bool = self.center == 0 && self.scene.is_some();
        let targets: Vec<String> = self.arrange_targets();
        let parent: String = if self.sel.is_empty() { ".".into() } else { self.sel.clone() };
        let current: String = self.scene.as_ref().map(|s| s.path.clone()).unwrap_or_default();
        let dirty: bool = self.scene.as_ref().is_some_and(|s| s.dirty);
        match id {
            "save" => {
                if self.scene.as_ref().is_some_and(|s| s.dirty || self.center == 0) {
                    self.call("save", json!([]), Rk::Saved(false));
                }
                self.save_changed_scripts();
            }
            "save_as" if in_scene => self.ops_cmd(scene_ops::Cmd::Ask(scene_ops::Ask::Text {
                title: "Save scene as".into(),
                text: current,
                kind: scene_ops::Tk::SaveAs,
            })),
            "save_all" => self.ops_cmd(scene_ops::Cmd::SaveAll),
            "undo" if self.center == 0 => acts.push(Act::UndoAny),
            "redo" if self.center == 0 => acts.push(Act::RedoAny),
            "new_scene" => {
                if let Some(project) = self.project() {
                    let flat3d: bool = self.scene.as_ref().is_some_and(|s| s.is3d);
                    self.dlg = Some(Dlg::NewScene { dir: project, name: "new_scene".into(), root: if flat3d { 1 } else { 0 } });
                }
            }
            "close_scene" if self.center == 0 && dirty && self.xf.x.ep.prefs.confirm_discard => self.ops_cmd(scene_ops::Cmd::Close),
            "close_scene" if self.center == 0 => {
                if let Some(index) = self.xf.tabs.iter().position(|tab| *tab == current) {
                    let closed: String = self.xf.tabs.remove(index);
                    self.xf.x.closed_scenes.push(closed);
                    if dirty {
                        self.call("save", json!([]), Rk::Saved(false));
                    }
                    if let Some(next) = self.xf.tabs.last().cloned() {
                        acts.push(Act::OpenScene(next));
                    }
                }
            }
            "reopen_scene" => {
                if let Some(scene) = self.xf.x.closed_scenes.pop() {
                    acts.push(Act::OpenScene(scene));
                }
            }
            "next_tab" | "prev_tab" if self.xf.tabs.len() > 1 => {
                let count: usize = self.xf.tabs.len();
                let at: usize = self.xf.tabs.iter().position(|tab| *tab == current).unwrap_or(0);
                let next: usize = if id == "prev_tab" { (at + count - 1) % count } else { (at + 1) % count };
                acts.push(Act::OpenScene(self.xf.tabs[next].clone()));
            }
            "duplicate" if in_scene => {
                for target in &targets {
                    acts.push(Act::Call("dup", json!([target]), Rk::Mut));
                }
            }
            "group" if in_scene && !targets.is_empty() => acts.push(Act::Call("group", json!([targets]), Rk::Mut)),
            "delete" if std::mem::take(&mut self.xf.x.dope.owns_delete) => {}
            "delete" if in_scene && !targets.is_empty() => {
                for target in &targets {
                    acts.push(Act::Call("delete", json!([target]), Rk::Mut));
                }
                acts.push(Act::Select(".".into()));
            }
            "rename" if in_scene && !self.sel.is_empty() && self.sel != "." => acts.push(Act::StartRename(self.sel.clone())),
            "add_node" if in_scene => acts.push(Act::Dlg(Dlg::AddNode { parent, q: String::new(), name: String::new() })),
            "instance_scene" if in_scene => {
                let list: Vec<String> =
                    self.project().map(|p| panels::scenes_in(&p)).unwrap_or_default().into_iter().filter(|s| *s != current).collect();
                acts.push(Act::Dlg(Dlg::Instance { parent, q: String::new(), list }));
            }
            "play" => self.play(None),
            "play_scene" if !current.is_empty() => self.play(Some(current)),
            "stop" => {
                if self.playing {
                    acts.push(Act::Call("stop", Value::Null, Rk::Quiet));
                    self.game_host = None;
                    self.playing = false;
                    self.remote = Value::Null;
                }
            }
            "quick_open" => self.ops_cmd(scene_ops::Cmd::Quick(0)),
            "quick_script" => self.ops_cmd(scene_ops::Cmd::Quick(1)),
            "quick_resource" => self.ops_cmd(scene_ops::Cmd::Quick(2)),
            "library" => {
                self.xf.lib_tab = 1;
                self.bottom = Bottom::Library;
                self.show_bottom = true;
                self.xf.x.drawer = true;
            }
            "drawer" => {
                if self.xf.station == forge::Station::Stage && !self.playing {
                    self.xf.x.drawer = !self.xf.x.drawer;
                    self.xf.x.drawer_dragged = false;
                } else {
                    self.show_bottom = !(self.show_bottom && self.bottom == Bottom::Library);
                    self.bottom = Bottom::Library;
                }
            }
            "maximize" => {
                if self.playing && self.xf.x.game.maximized {
                    self.xf.x.game.maximized = false;
                    self.xf.x.game.focused_once = false;
                } else {
                    self.xf.maximized = !self.xf.maximized;
                }
            }
            "focus_mode" => self.xf.x.zen = !self.xf.x.zen,
            "settings" => self.xf.x.settings_open = true,
            "snap_floor" if in_scene && !targets.is_empty() => acts.push(Act::Call("floor", json!([targets]), Rk::Mut)),
            "screen_2d" => self.main_screen(main_screen::Screen::Flat),
            "screen_3d" => self.main_screen(main_screen::Screen::Space),
            "screen_script" => self.main_screen(main_screen::Screen::Script),
            "screen_game" => self.main_screen(main_screen::Screen::Game),
            "project_find" => acts.push(Act::FindReplace),
            "lock" | "unlock" if in_scene => {
                for target in &targets {
                    acts.push(Act::Call("lock", json!([target, id == "lock"]), Rk::Mut));
                }
            }
            "ruler" if in_scene => {
                self.xf.x.arrange.ruler_on = !self.xf.x.arrange.ruler_on;
                self.xf.x.arrange.ruler = None;
            }
            "two_views" | "four_views" => {
                let wanted_four: bool = id == "four_views";
                let on: bool = if wanted_four { self.xf.nav.quad } else { self.xf.nav.two };
                self.xf.nav.quad = wanted_four && !on;
                self.xf.nav.two = !wanted_four && !on;
                if on {
                    self.xf.nav.quad_view = 0;
                }
                self.sent_size = (0, 0);
            }
            _ => {}
        }
    }

    pub(super) fn command_keys_page(&mut self, ui: &mut egui::Ui, waiting: &mut Option<String>) {
        theme::grid("command_keys").num_columns(3).show(ui, |ui| {
            for (id, label, _) in COMMANDS {
                let tag: String = format!("cmd:{id}");
                ui.label(label);
                let listening: bool = waiting.as_deref() == Some(tag.as_str());
                let shown: String = if listening { "press the keys...".to_string() } else { binding(&self.xf.x.settings, id) };
                if ui
                    .add(crate::theme::kit::Button::new(shown).min_size(egui::vec2(150.0, theme::ROW_H - 4.0)))
                    .on_hover_text("Click, then press the new keys. Esc cancels")
                    .clicked()
                {
                    *waiting = Some(tag.clone());
                }
                let clash: bool =
                    COMMANDS.iter().any(|other| other.0 != id && binding(&self.xf.x.settings, other.0) == binding(&self.xf.x.settings, id));
                ui.horizontal(|ui| {
                    if self.xf.x.settings.keys.contains_key(&tag) && theme::sbtn(ui, "reset").clicked() {
                        self.xf.x.settings.keys.remove(&tag);
                    }
                    if clash {
                        ui.label(egui::RichText::new("used twice").size(crate::theme::text::SMALL).color(theme::ACCENT));
                    }
                });
                ui.end_row();
            }
        });
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/core/keymap/tests.rs"]
mod tests;
