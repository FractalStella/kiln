use super::*;

pub(super) fn list() -> Vec<(String, String)> {
    let entries: [(&str, &str); 27] = [
        ("Stage: add a part", "add_part"),
        ("Stage: new scene", "new_scene"),
        ("Stage: play", "play"),
        ("Stage: stop", "stop"),
        ("Stage: pause or resume", "pause"),
        ("Stage: step one frame", "step"),
        ("Stage: frame the selection", "frame"),
        ("Stage: show or hide the grid", "grid"),
        ("Stage: show or hide gizmos", "gizmos"),
        ("Stage: perspective or orthographic", "ortho"),
        ("Stage: maximise the view", "maximize"),
        ("Stage: show statistics", "stats"),
        ("Go to the Forge", "go:forge"),
        ("Go to Cast", "go:cast"),
        ("Go to Moments", "go:moments"),
        ("Go to Flow", "go:flow"),
        ("Go to the Ledger", "go:ledger"),
        ("Go to Fire", "go:fire"),
        ("Go to the Anvil", "go:anvil"),
        ("Systems: clear the project cache", "clear_cache"),
        ("Stage: preview pseudo-language text", "pseudoloc"),
        ("Stage: settings and shortcuts", "settings"),
        ("Stage: help and shortcuts", "help"),
        ("Stage: edit the points of a shape", "poly"),
        ("Code: new script", "new_script"),
        ("Stage: add a script to the selected part", "script_part"),
        ("Stage: show the profiler", "profiler"),
    ];
    entries.iter().map(|(label, id)| (label.to_string(), id.to_string())).collect()
}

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
        if let Some(g) = &mut self.game_host { g.gpause(next); } else { self.call("pause", json!([next]), Rk::Quiet); }
    }

    pub(super) fn step_game(&mut self) {
        self.xf.paused_game = true;
        if let Some(g) = &mut self.game_host { g.gpause(false); self.xf.x.step_until = Some(Instant::now() + Duration::from_millis(20)); } else { self.call("step", Value::Null, Rk::Quiet); }
    }

    pub(super) fn run_commands(&mut self) {
        let commands: Vec<String> = std::mem::take(&mut self.xf.cmds);
        for id in commands {
            let is3d: bool = self.scene.as_ref().is_some_and(|scene| scene.is3d);
            match id.as_str() {
                "add_part" => {
                    self.xf.station = forge::Station::Stage;
                    let parent: String = if self.sel.is_empty() { ".".into() } else { self.sel.clone() };
                    self.dlg = Some(Dlg::AddNode { parent, q: String::new(), name: String::new() });
                }
                "new_scene" => {
                    if let Some(dir) = self.project() {
                        self.xf.station = forge::Station::Stage;
                        self.dlg = Some(Dlg::NewScene { dir, name: "new_scene".into(), root: if is3d { 1 } else { 0 } });
                    }
                }
                "play" => self.play(None),
                "stop" => {
                    self.call("stop", Value::Null, Rk::Quiet);
                    self.playing = false;
                    self.remote = Value::Null;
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
                "maximize" => self.xf.maximized = !self.xf.maximized,
                "stats" => self.xf.stats = !self.xf.stats,
                "clear_cache" => self.dlg = Some(Dlg::ClearCache),
                "new_script" => self.open_new_script(None),
                "script_part" => { let attach = self.selected_part_attach(); self.open_new_script(Some(attach)); }
                "profiler" => { self.xf.station = forge::Station::Stage; self.show_bottom = true; self.bottom = Bottom::Profiler; }
                "settings" => self.xf.x.settings_open = true,
                "help" => self.xf.x.help_open = true,
                "poly" => { self.xf.x.poly.on = !self.xf.x.poly.on; self.xf.x.poly.for_sel.clear(); }
                "pseudoloc" => self.xf.x.pseudoloc = !self.xf.x.pseudoloc,
                other => {
                    if let Some(name) = other.strip_prefix("go:") {
                        self.xf.station = station_named(name);
                    }
                }
            }
        }
    }
}
