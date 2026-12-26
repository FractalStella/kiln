use super::*;
use crate::theme::action_icon;
use crate::ui::search::{Command, Source};

/// What the one search (`ui::search`) holds that no command of the key list does: name and `run_commands` id. An id
/// that is also an action's shows that action's keys.
const ONLY_SEARCHED: [(&str, &str); 35] = [
    ("Packages", "packages"),
    ("Pause or resume the game", "pause"),
    ("Step one frame", "step"),
    ("Frame the selection", "frame"),
    ("Show or hide the grid", "grid"),
    ("Show or hide gizmos", "gizmos"),
    ("Perspective or orthographic", "ortho"),
    ("Show statistics", "stats"),
    ("Go to Overview", "go:forge"),
    ("Go to Cast", "go:cast"),
    ("Go to Moments", "go:moments"),
    ("Go to Flow", "go:flow"),
    ("Go to the Ledger", "go:ledger"),
    ("Go to Export", "go:fire"),
    ("Go to Game", "go:anvil"),
    ("Clear the project cache", "clear_cache"),
    ("Preview pseudo-language text", "pseudoloc"),
    ("Edit the points of a shape", "poly"),
    ("New script", "new_script"),
    ("Add a script to the selected node", "script_part"),
    ("Show the profiler", "profiler"),
    ("Assets panel", "panel:library"),
    ("Asset library", "assets"),
    ("Output panel", "panel:output"),
    ("Problems panel", "panel:problems"),
    ("Debugger panel", "panel:debug"),
    ("Animation panel", "panel:anim"),
    ("Tiles panel", "panel:tiles"),
    ("Frames panel", "panel:frames"),
    ("Audio panel", "panel:audio"),
    ("Changes panel", "panel:git"),
    ("One view", "views:1"),
    ("Smart snap (2D)", "views:smart"),
    ("Surface snap (3D)", "views:surface"),
    ("Snap settings", "views:snap"),
];

/// Before a page's name, in the id of the command that opens that page of Game settings.
const SETTINGS: &str = "settings:";

fn command(name: &str, id: &str, keys: &'static str) -> Command {
    Command { id: id.to_string(), name: name.to_string(), icon: action_icon(name), keys, words: "", tool: false, star: false }
}

/// Every command of Forge, listed without a tab being built. The key list's come first under their own names (the search
/// fills in their keys); the shared keys are written here, as they are in no list the search reads.
fn commands() -> Vec<Command> {
    let fixed = super::keymap::FIXED.iter().map(|(a, keys)| command(a.label, a.id, keys));
    let listed = super::keymap::KEYS.actions().filter(|a| a.in_palette).map(|a| command(a.label, a.id, ""));
    let settings = projset::Sub::ALL.into_iter().map(|page| Command {
        icon: page.icon(),
        words: page.words(),
        ..command(&format!("Game settings: {}", page.name()), &format!("{SETTINGS}{}", page.name()), "")
    });
    fixed.chain(listed).chain(ONLY_SEARCHED.iter().map(|(name, id)| command(name, id, ""))).chain(settings).collect()
}

pub(crate) static SOURCE: Source = Source { tab: "engine", list: commands, stars: None };

fn station_named(name: &str) -> forge::Station {
    match name {
        "cast" => forge::Station::Cast,
        "moments" => forge::Station::Moments,
        "flow" => forge::Station::Flow,
        "ledger" => forge::Station::Ledger,
        "fire" => forge::Station::Fire,
        "anvil" => forge::Station::Anvil,
        _ => forge::Station::Forge,
    }
}

impl Engine {
    pub(super) fn toggle_pause(&mut self) {
        let next: bool = !self.xf.paused_game;
        self.xf.paused_game = next;
        if let Some(g) = &mut self.game_host {
            g.gpause(next);
        } else {
            self.call("pause", json!([next]), Rk::Quiet);
        }
    }

    pub(super) fn step_game(&mut self) {
        self.xf.paused_game = true;
        if let Some(g) = &mut self.game_host {
            g.gpause(false);
            self.xf.x.step_until = Some(Instant::now() + Duration::from_millis(20));
        } else {
            self.call("step", Value::Null, Rk::Quiet);
        }
    }

    pub(super) fn run_commands(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        // Save and Play take the value that is being typed with them: it is handed over first.
        if !self.xf.cmds.is_empty() && super::panels::finish_typing(ctx) {
            return;
        }
        let commands: Vec<String> = std::mem::take(&mut self.xf.cmds);
        for id in commands {
            match id.as_str() {
                "packages" => acts.push(Act::Packages),
                "add_node" => {
                    self.xf.station = forge::Station::Stage;
                    let parent: String = if self.sel.is_empty() { ".".into() } else { self.sel.clone() };
                    self.dlg = Some(Dlg::AddNode { parent, q: String::new(), name: String::new() });
                }
                "new_scene" => {
                    if self.project().is_some() {
                        self.xf.station = forge::Station::Stage;
                        self.ask_new_scene();
                    }
                }
                "pause" => self.toggle_pause(),
                "step" => self.step_game(),
                "frame" => {
                    if !self.sel.is_empty() {
                        let selected: String = self.sel.clone();
                        self.call("focus", json!([selected]), Rk::Focus);
                    }
                }
                "grid" => self.xf.nav.grid = !self.xf.nav.grid,
                "gizmos" => self.xf.nav.gizmos = !self.xf.nav.gizmos,
                "ortho" => self.xf.nav.ortho = !self.xf.nav.ortho,
                "stats" => self.xf.stats = !self.xf.stats,
                "clear_cache" => self.dlg = Some(Dlg::ClearCache),
                "new_script" => self.open_new_script(None),
                "script_part" => {
                    let attach = self.selected_part_attach();
                    self.open_new_script(Some(attach));
                }
                "profiler" => {
                    self.xf.station = forge::Station::Stage;
                    self.open_tool(Bottom::Profiler);
                }
                "poly" => {
                    self.xf.x.poly.on = !self.xf.x.poly.on;
                    self.xf.x.poly.for_sel.clear();
                }
                "pseudoloc" => self.xf.x.pseudoloc = !self.xf.x.pseudoloc,
                "assets" => self.xf.x.assets.open = true,
                "views:1" => self.set_split(1),
                "views:smart" => self.xf.x.arrange.smart = !self.xf.x.arrange.smart,
                "views:surface" => self.xf.x.arrange.surface = !self.xf.x.arrange.surface,
                "views:snap" => self.xf.x.arrange.snap_open = true,
                other => {
                    if let Some(panel) = other.strip_prefix("panel:") {
                        self.open_bottom_panel(panel);
                    } else if let Some(name) = other.strip_prefix("go:") {
                        self.xf.station = station_named(name);
                    } else if let Some(page) = other.strip_prefix(SETTINGS) {
                        acts.extend(projset::Sub::ALL.into_iter().find(|p| p.name() == page).map(Act::ProjectPage));
                    } else {
                        // The tab strip's "+" asks with "key:" before the id.
                        self.quiet_command(other.strip_prefix("key:").unwrap_or(other), acts);
                    }
                }
            }
        }
    }
}

/// The bottom panels by command name, for the search and View › Windows.
pub(super) const BOTTOM_PANELS: [(&str, &str, Bottom); 9] = [
    ("library", "Assets", Bottom::Library),
    ("output", "Output", Bottom::Output),
    ("problems", "Problems", Bottom::Problems),
    ("debug", "Debugger", Bottom::Debug),
    ("anim", "Animation", Bottom::Anim),
    ("tiles", "Tiles", Bottom::Tiles),
    ("frames", "Frames", Bottom::Frames),
    ("audio", "Audio", Bottom::Audio),
    ("git", "Changes", Bottom::Git),
];

impl Engine {
    /// Shows one bottom panel (Output, Animation, Debugger...) on the Stage.
    pub(super) fn open_bottom_panel(&mut self, panel: &str) {
        self.xf.station = forge::Station::Stage;
        self.open_tool(BOTTOM_PANELS.iter().find(|entry| entry.0 == panel).map_or(Bottom::Library, |entry| entry.2));
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/stage/stage_cmds/tests.rs"]
mod tests;
