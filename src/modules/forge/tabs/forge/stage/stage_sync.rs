use super::*;

impl Engine {
    pub(super) fn sync_stage(&mut self) {
        let ready: bool = self.host.as_ref().is_some_and(|host| host.is_ready());
        if !ready {
            return;
        }
        if !self.xf.x.proto_warned {
            self.xf.x.proto_warned = true;
            let got: u32 = self.host.as_ref().map_or(0, |host| host.proto());
            if got < super::host::HOST_PROTO {
                let msg: String = format!(
                    "The engine is out of date (version {got}, Kiln needs {}), so the game view stays empty. Download the latest engine from the Kiln releases page.",
                    super::host::HOST_PROTO
                );
                self.status = msg.clone();
                notify(Level::Error, msg);
            }
        }
        if !self.xf.x.settings_applied {
            self.xf.x.settings_applied = true;
            self.xf.x.settings = super::settings::load();
            self.apply_settings_to_stage();
        }
        self.sync_prefs();
        self.poly_sync();
        let playing: bool = self.playing;
        let want_dual: bool = self.game_active();
        if want_dual != self.xf.x.game.dual_sent {
            self.xf.x.game.dual_sent = want_dual;
            if want_dual && self.xf.x.settings.max_on_play {
                self.xf.x.game.maximized = true;
            }
            self.call("dual", json!([want_dual]), Rk::Quiet);
        }
        if !playing {
            self.xf.x.game.maximized = false;
        }
        if !playing {
            self.xf.paused_game = false;
            self.xf.x.step_until = None;
            // A built game debugged without Play stops while Kiln is not playing: keep its stop while it is connected.
            // With the game in Kiln's own engine (KILN_GAME_INPROC) the engine stays connected, so a stop never outlives Play.
            if !self.dbg_connected || inproc() {
                self.paused = None;
            }
        }
        self.watch_sync();
        let profiling: bool = self.profiler_active() && self.game_host.is_none();
        if (self.xf.stats || profiling) && self.xf.stats_at.elapsed() > Duration::from_millis(if profiling { 150 } else { 500 }) {
            self.xf.stats_at = Instant::now();
            self.call("stats", Value::Null, Rk::Stats);
        }
        if let Some(host) = self.host.as_mut() {
            host.set_live(playing);
        }
        if self.scene.as_ref().is_some_and(|scene| scene.can_undo || scene.can_redo)
            && (self.take_edits(2) || self.xf.x.history_at.elapsed() > super::actions::SAFETY_POLL)
        {
            self.xf.x.history_at = Instant::now();
            self.call("history", Value::Null, Rk::History);
        }
        if self.xf.x.pseudoloc != self.xf.x.pseudoloc_sent {
            self.xf.x.pseudoloc_sent = self.xf.x.pseudoloc;
            let on: bool = self.xf.x.pseudoloc;
            self.call("pseudoloc", json!([on]), Rk::Quiet);
        }
        if self.xf.x.guides_sent != self.xf.nav.guides {
            self.xf.x.guides_sent = self.xf.nav.guides.clone();
            let across: Vec<f32> = self.xf.nav.guides.iter().filter(|guide| guide.vertical).map(|guide| guide.at).collect();
            let down: Vec<f32> = self.xf.nav.guides.iter().filter(|guide| !guide.vertical).map(|guide| guide.at).collect();
            self.call("snap", json!([{"gx": across, "gy": down}]), Rk::Quiet);
        }
        let move_mode: u8 = crate::wallpaper::config().view_quality;
        if self.xf.x.move_mode_sent != Some(move_mode) {
            self.xf.x.move_mode_sent = Some(move_mode);
            self.call("view3", json!([{"move_mode": move_mode}]), Rk::Quiet);
        }
        let mut wanted: nav::HostView = self.xf.nav.wanted();
        if self.xf.nav.preview && !self.xf.nav.cinematic && self.xf.nav.look_through.is_empty() && !self.playing && !self.xf.mode2d {
            if self.sel_class() == "Camera3D" {
                wanted.pip = self.sel.clone();
            } else if let Some(path) = self.scene.as_ref().and_then(|s| first_camera(&s.tree)) {
                wanted.pip = path;
            }
        }
        if self.xf.nav.sent.as_ref() != Some(&wanted) {
            let args: Value = json!([{
                "ortho": wanted.ortho,
                "shade": wanted.shade,
                "grid": wanted.grid,
                "gizmos": wanted.gizmos,
                "env": wanted.scene_env,
                "look": wanted.look,
                "sun": wanted.sun,
                "quad": wanted.quad,
                "tool": wanted.tool,
                "quad_view": wanted.quad_view,
                "quad_persp": wanted.persp_saved,
                "two": wanted.two,
                "two_view": wanted.two_view,
                "side_shade": wanted.side_shade,
                "side_helpers": wanted.side_helpers,
                "cinematic": wanted.cinematic,
                "pip": wanted.pip,
            }]);
            self.xf.nav.sent = Some(wanted);
            self.call("view3", args, Rk::Quiet);
        }
        let selection: Vec<String> = self.selected_paths();
        if selection != self.xf.sel_sent {
            self.xf.sel_sent = selection.clone();
            self.call("select", json!([selection]), Rk::Quiet);
        }
    }

    pub(super) fn selected_paths(&self) -> Vec<String> {
        if !self.xf.multi.is_empty() {
            return self.xf.multi.clone();
        }
        if self.sel.is_empty() || self.sel == "." {
            return Vec::new();
        }
        vec![self.sel.clone()]
    }
}

fn first_camera(node: &Value) -> Option<String> {
    if node["c"].as_str() == Some("Camera3D") {
        return node["p"].as_str().map(String::from);
    }
    node["k"].as_array()?.iter().find_map(first_camera)
}
