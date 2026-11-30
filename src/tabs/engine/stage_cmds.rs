use super::*;

pub(super) fn list(settings: &super::settings::Settings) -> Vec<(String, String)> {
    let entries: [(&str, &str); 27] = [
        ("Stage: add a node", "add_part"),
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
        ("Stage: add a script to the selected node", "script_part"),
        ("Stage: show the profiler", "profiler"),
    ];
    let mut out: Vec<(String, String)> = entries.iter().map(|(label, id)| (label.to_string(), id.to_string())).collect();
    out.extend(
        super::keymap::COMMANDS
            .iter()
            .map(|(id, label, _)| (format!("{label}   {}", super::keymap::binding(settings, id)), format!("key:{id}"))),
    );
    let more: [(&str, &str); 18] = [
        ("Panel: Library", "panel:library"),
        ("Asset library", "assets"),
        ("Panel: Output", "panel:output"),
        ("Panel: Problems", "panel:problems"),
        ("Panel: Debugger", "panel:debug"),
        ("Panel: Animation", "panel:anim"),
        ("Panel: Tiles", "panel:tiles"),
        ("Panel: Frames", "panel:frames"),
        ("Panel: Audio mixer", "panel:audio"),
        ("Panel: Version control", "panel:git"),
        ("Panel: Profiler", "profiler"),
        ("View: one view", "views:1"),
        ("View: cinematic preview", "views:cinematic"),
        ("View: camera preview", "views:preview"),
        ("View: smart snap (2D)", "views:smart"),
        ("View: surface snap (3D)", "views:surface"),
        ("Arrange: transform the selection", "views:transform"),
        ("Arrange: snap settings", "views:snap"),
    ];
    out.extend(more.iter().map(|(label, id)| (label.to_string(), id.to_string())));
    out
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

    pub(super) fn run_commands(&mut self, acts: &mut Vec<Act>) {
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
                "script_part" => {
                    let attach = self.selected_part_attach();
                    self.open_new_script(Some(attach));
                }
                "profiler" => {
                    self.xf.station = forge::Station::Stage;
                    self.show_bottom = true;
                    self.bottom = Bottom::Profiler;
                }
                "settings" => self.xf.x.settings_open = true,
                "help" => self.xf.x.help_open = true,
                "poly" => {
                    self.xf.x.poly.on = !self.xf.x.poly.on;
                    self.xf.x.poly.for_sel.clear();
                }
                "pseudoloc" => self.xf.x.pseudoloc = !self.xf.x.pseudoloc,
                "assets" => self.xf.x.assets.open = true,
                "views:1" => {
                    self.xf.nav.quad = false;
                    self.xf.nav.two = false;
                    self.xf.nav.quad_view = 0;
                    self.sent_size = (0, 0);
                }
                "views:cinematic" => self.xf.nav.cinematic = !self.xf.nav.cinematic,
                "views:preview" => self.xf.nav.preview = !self.xf.nav.preview,
                "views:smart" => self.xf.x.arrange.smart = !self.xf.x.arrange.smart,
                "views:surface" => self.xf.x.arrange.surface = !self.xf.x.arrange.surface,
                "views:transform" => self.xf.x.arrange.transform = Some([0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0]),
                "views:snap" => self.xf.x.arrange.snap_open = true,
                other => {
                    if let Some(command) = other.strip_prefix("key:") {
                        self.engine_command(command, acts);
                    }
                    if let Some(panel) = other.strip_prefix("panel:") {
                        self.xf.station = forge::Station::Stage;
                        self.show_bottom = true;
                        self.bottom = match panel {
                            "output" => Bottom::Output,
                            "problems" => Bottom::Problems,
                            "debug" => Bottom::Debug,
                            "anim" => Bottom::Anim,
                            "tiles" => Bottom::Tiles,
                            "frames" => Bottom::Frames,
                            "audio" => Bottom::Audio,
                            "git" => Bottom::Git,
                            _ => Bottom::Library,
                        };
                    }
                    if let Some(name) = other.strip_prefix("go:") {
                        self.xf.station = station_named(name);
                    }
                }
            }
        }
    }
}
