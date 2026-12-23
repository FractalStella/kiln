//! Forge's keys (`ui::key_list`), and what its commands do. A running game takes keys too, so Forge asks the list itself
//! which were pressed.
use super::*;
use crate::ui::actions::Action;
use crate::ui::key_list::{KeyList, Runs, was_pressed};
use eframe::egui::{Key, KeyboardShortcut, Modifiers as M};

const NONE: M = M::NONE;
const CTRL: M = M::COMMAND;
const SHIFT: M = M::SHIFT;
const CTRL_SHIFT: M = M::COMMAND.plus(M::SHIFT);
const CTRL_ALT: M = M::COMMAND.plus(M::ALT);

/// A command: `quiet_command` runs it, from its keys or the command palette.
const fn cmd(id: &'static str, label: &'static str, mods: M, key: Key) -> Action {
    Action::new(id, label).keys(mods, key)
}

/// A key that the view, the running game or the debugger looks for itself.
const fn own(id: &'static str, label: &'static str, mods: M, key: Key) -> Action {
    cmd(id, label, mods, key).not_in_palette()
}

const fn mouse(id: &'static str, label: &'static str, gesture: &'static str) -> Action {
    Action::gesture(id, label, gesture)
}

/// Commands on keys that are the same in every module: F1 lists them once, under Everywhere, and nobody changes them.
static FIXED: [Action; 6] = [
    cmd("save", "Save", CTRL, Key::S),
    cmd("save_as", "Save the scene as", CTRL_SHIFT, Key::S),
    cmd("undo", "Undo", CTRL, Key::Z),
    cmd("redo", "Redo", CTRL, Key::Y).also(&[KeyboardShortcut::new(CTRL_SHIFT, Key::Z)]),
    cmd("new_scene", "New scene", CTRL, Key::N),
    cmd("open_scene", "Open a scene", CTRL, Key::O),
];

pub static KEYS: KeyList = KeyList::new(
    "engine",
    "Forge",
    Runs::ByKeymap,
    &[
        (
            "Play",
            &[
                cmd("play", "Play the project, or go on after a breakpoint", NONE, Key::F5),
                cmd("play_scene", "Play this scene", NONE, Key::F6),
                own("pause", "Pause the game", NONE, Key::F7),
                Action::new("step", "Step one frame").not_in_palette(),
                cmd("stop", "Stop the game", NONE, Key::F8),
                own("step_over", "Step over", NONE, Key::F10),
                own("step_into", "Step into", NONE, Key::F11),
                own("step_out", "Step out", SHIFT, Key::F11),
            ],
        ),
        (
            "Scenes",
            &[
                cmd("save_all", "Save everything", CTRL_ALT, Key::S),
                cmd("quick_open", "Quick open a file", CTRL_SHIFT, Key::O),
                Action::new("close_scene", "Close the scene tab"),
                cmd("reopen_scene", "Reopen the closed scene", CTRL_SHIFT, Key::T),
                Action::new("next_tab", "Next scene tab"),
                Action::new("prev_tab", "Previous scene tab"),
                cmd("project_find", "Find and replace in the project", CTRL_SHIFT, Key::R),
            ],
        ),
        (
            "Nodes",
            &[
                cmd("add_node", "Add a node", CTRL, Key::A),
                cmd("instance_scene", "Place a scene", CTRL_SHIFT, Key::A),
                cmd("duplicate", "Duplicate the selection", CTRL, Key::D),
                cmd("group", "Put the selection in a group node", CTRL, Key::G),
                cmd("rename", "Rename the node or file", NONE, Key::F2),
                cmd("delete", "Delete the selection", NONE, Key::Delete).also(&[KeyboardShortcut::new(CTRL, Key::Backspace)]),
                cmd("lock", "Lock the selection", CTRL, Key::L),
                cmd("unlock", "Unlock the selection", CTRL_SHIFT, Key::L),
                cmd("snap_floor", "Snap the selection to the floor", NONE, Key::PageDown),
            ],
        ),
        (
            "Tools",
            &[
                own("tool_select", "Select tool", NONE, Key::Q),
                own("tool_move", "Move tool", NONE, Key::W),
                own("tool_rotate", "Rotate tool", NONE, Key::E),
                own("tool_scale", "Scale tool", NONE, Key::R),
                own("tool_rect", "Rect tool", NONE, Key::T),
                own("snap", "Snap to the grid", NONE, Key::Y),
                Action::new("vertex", "Snap to corners, while held").held(Key::V),
                own("local", "Local or global axes", NONE, Key::Z),
                own("poly", "Edit the points of a shape", NONE, Key::P),
                cmd("ruler", "Ruler", NONE, Key::M),
            ],
        ),
        (
            "View",
            &[
                own("frame", "Frame the selection", NONE, Key::F),
                own("ortho", "Perspective or orthographic", NONE, Key::Num5),
                own("view_front", "Front view, from behind with Ctrl", NONE, Key::Num1),
                own("view_right", "Right view, from the left with Ctrl", NONE, Key::Num3),
                own("view_top", "Top view, from below with Ctrl", NONE, Key::Num7),
                cmd("zoom_100", "Zoom the 2D view to 100%", CTRL, Key::Num1),
                cmd("two_views", "Two views", CTRL_ALT, Key::Num2),
                cmd("four_views", "Four views", CTRL_ALT, Key::Num4),
            ],
        ),
        (
            "Fly, with the right mouse button down",
            &[
                Action::new("fly_forward", "Forward").held(Key::W),
                Action::new("fly_back", "Back").held(Key::S),
                Action::new("fly_left", "Left").held(Key::A),
                Action::new("fly_right", "Right").held(Key::D),
                Action::new("fly_up", "Up").held(Key::E),
                Action::new("fly_down", "Down").held(Key::Q),
                mouse("fly_fast", "Faster", "Shift, or the wheel to change the speed"),
            ],
        ),
        (
            "Window",
            &[
                cmd("screen_2d", "Main screen: 2D", CTRL, Key::F1),
                cmd("screen_3d", "Main screen: 3D", CTRL, Key::F2),
                cmd("screen_script", "Open Code", CTRL, Key::F3),
                cmd("screen_game", "Main screen: Game", CTRL, Key::F4),
                Action::new("library", "Show the Library"),
                cmd("drawer", "Library drawer", CTRL, Key::Space),
                cmd("maximize", "Maximise the view", SHIFT, Key::Space),
                cmd("focus_mode", "Focus mode", CTRL_SHIFT, Key::F11),
                Action::new("settings", "Stage settings"),
                own("reference", "Reference: Ember, Kiln and Godot", SHIFT, Key::F1),
            ],
        ),
        (
            "Mouse",
            &[
                mouse("pick", "Pick", "Click, or drag a box to pick several"),
                mouse("under", "List the nodes under the pointer", "Alt+right click"),
                mouse("look", "Look and fly", "Hold the right mouse button"),
                mouse("orbit", "Orbit", "Alt+left drag; middle drag with Godot or Blender navigation"),
                mouse("pan", "Pan", "Space+left drag, or middle drag; Shift+middle drag with Godot or Blender navigation"),
                mouse("zoom", "Zoom", "Wheel, or Alt+right drag; Ctrl+middle drag with Blender navigation"),
            ],
        ),
    ],
);

/// The commands of the palette with their keys, "" for none.
pub fn commands() -> impl Iterator<Item = (&'static Action, String)> {
    let fixed = FIXED.iter().map(|a| (a, a.keys.map(|k| crate::ui::keymap::label(&k)).unwrap_or_default()));
    fixed.chain(KEYS.actions().filter(|a| a.in_palette).map(|a| (a, KEYS.label(a.id))))
}

/// The commands whose keys were pressed this frame.
pub fn pressed(ctx: &egui::Context) -> Vec<&'static str> {
    let fixed = FIXED.iter().filter(|a| a.keys.iter().chain(a.also).any(|k| was_pressed(ctx, k)));
    let own = KEYS.actions().filter(|a| a.in_palette && KEYS.pressed(ctx, a.id));
    fixed.chain(own).map(|a| a.id).collect()
}

/// Keys chosen in Forge's own settings window, before F1 changed them for every module ("cmd:play" or "tool_move", and
/// "Ctrl+F5"). A choice made since stays.
pub fn adopt(saved: &serde_json::Map<String, Value>) {
    use crate::ui::keymap;
    for (id, keys) in saved {
        let Some(action) = KEYS.find(id.strip_prefix("cmd:").unwrap_or(id)) else { continue };
        let Some(keys) = keys.as_str().and_then(keymap::from_text) else { continue };
        if !keymap::is_changed(KEYS.id, action) && keymap::reserved_for(&keys).is_none() {
            keymap::set(KEYS.id, action, Some(keys));
        }
    }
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
                self.save_code();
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
            "duplicate" if in_scene => self.node_edit(scene_ops::NodeEdit::Duplicate, acts),
            "group" if in_scene && !targets.is_empty() => acts.push(Act::Call("group", json!([targets]), Rk::Mut)),
            "delete" if std::mem::take(&mut self.xf.x.dope.owns_delete) => {}
            "delete" if in_scene => self.node_edit(scene_ops::NodeEdit::Delete, acts),
            "rename" if in_scene && !self.sel.is_empty() && self.sel != "." => acts.push(Act::StartRename(self.sel.clone())),
            "add_node" if in_scene => acts.push(Act::Dlg(Dlg::AddNode { parent, q: String::new(), name: String::new() })),
            "instance_scene" if in_scene => {
                let list: Vec<String> = self.project().map(|p| panels::scenes_in(&p)).unwrap_or_default();
                let list = self.placeable(list);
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
            "quick_open" => self.ops_cmd(scene_ops::Cmd::Quick),
            "open_scene" => {
                if let Some(project) = self.project() {
                    self.ops_cmd(scene_ops::Cmd::Ask(scene_ops::Ask::Pick {
                        title: "Open a scene".into(),
                        items: panels::scenes_in(&project),
                        q: String::new(),
                        kind: scene_ops::Pk::Quick,
                    }));
                } else {
                    notify(Level::Info, "Open a game first, then Ctrl+O opens its scenes");
                }
            }
            "zoom_100" if in_scene => self.zoom_full_size(),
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
            "screen_script" => self.show_code(),
            "screen_game" => self.main_screen(main_screen::Screen::Game),
            "project_find" => acts.push(Act::FindInFiles),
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
                let wanted: u8 = if id == "four_views" { 4 } else { 2 };
                let on: bool = if wanted == 4 { self.xf.nav.quad } else { self.xf.nav.two };
                self.set_split(if on { 1 } else { wanted });
            }
            _ => {}
        }
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/core/keymap/tests.rs"]
mod tests;
