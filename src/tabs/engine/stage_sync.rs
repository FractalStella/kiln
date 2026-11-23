use super::*;

impl Engine {
    pub(super) fn sync_stage(&mut self) {
        let ready: bool = self.host.as_ref().is_some_and(|host| host.is_ready());
        if !ready {
            return;
        }
        let playing: bool = self.playing;
        if !playing {
            self.xf.paused_game = false;
        }
        if self.xf.stats && self.xf.stats_at.elapsed() > Duration::from_millis(500) {
            self.xf.stats_at = Instant::now();
            self.call("stats", Value::Null, Rk::Stats);
        }
        if let Some(host) = self.host.as_mut() {
            host.set_live(playing);
        }
        let wanted: nav::HostView = self.xf.nav.wanted();
        if self.xf.nav.sent.as_ref() != Some(&wanted) {
            let args: Value = json!([{
                "ortho": wanted.ortho,
                "shade": wanted.shade,
                "grid": wanted.grid,
                "gizmos": wanted.gizmos,
                "env": wanted.scene_env,
                "look": wanted.look,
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
