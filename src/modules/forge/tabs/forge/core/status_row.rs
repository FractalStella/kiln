//! Forge's status bar: facts about the open scene, what Kiln is working on and, when asked for, the statistics. Nothing
//! here is a control except the problem count, which opens the list.
use super::*;

/// How many nodes a branch of the scene tree holds, itself included.
fn count_nodes(node: &Value) -> usize {
    1 + node["k"].as_array().map_or(0, |children| children.iter().map(count_nodes).sum())
}

impl Engine {
    pub(super) fn status_row(&mut self, ui: &mut egui::Ui) {
        let nodes = self.scene.as_ref().filter(|s| !s.tree.is_null()).map(|s| count_nodes(&s.tree));
        let picked = if self.xf.multi.is_empty() { usize::from(!self.sel.is_empty()) } else { self.xf.multi.len() };
        let problems = self.error_count();
        let playing = self.playing;
        let stats = self.xf.stats.then(|| (self.xf.stats_val.clone(), self.xf.x.latency_ms));
        let mut open_problems = false;
        theme::status_bar(
            ui,
            "forge_status",
            |ui| {
                if let Some(nodes) = nodes {
                    theme::fact(ui, "nodes", crate::util::text::pl(format!("{nodes} node(s)")));
                    theme::fact(ui, "picked", format!("{picked} selected"));
                }
                if problems > 0 {
                    let text = crate::util::text::pl(format!("{problems} error(s)"));
                    let link = theme::quiet_button(ui, &text, "Open the list of problems");
                    open_problems = link.clicked();
                }
                if playing {
                    theme::hint(ui, "Esc stops the game");
                }
                let work = crate::modules::work_now();
                if let Some(first) = work.first() {
                    let more = if work.len() > 1 { format!("{first} and {} more", work.len() - 1) } else { first.clone() };
                    theme::hint(ui, &more).on_hover_text(work.join("\n"));
                    ui.ctx().request_repaint_after(Duration::from_millis(250));
                }
            },
            |ui| {
                let Some((stats, lag)) = &stats else { return };
                let whole = |key: &str| stats[key].as_i64().unwrap_or(0);
                theme::fact(ui, "fps", format!("{} fps", whole("fps")));
                theme::fact(ui, "draws", format!("{} draws", whole("draw")));
                theme::fact(ui, "objects", crate::util::text::pl(format!("{} object(s)", whole("objects"))));
                theme::fact(ui, "memory", format!("{:.0} MB", stats["mem"].as_f64().unwrap_or(0.0) / (1024.0 * 1024.0)));
                // Before the first camera move there is no measured lag, only the time since the engine started.
                if *lag < 1000.0 {
                    theme::fact(ui, "lag", format!("camera lag {lag:.0} ms"));
                }
                ui.ctx().request_repaint_after(Duration::from_millis(500));
            },
        );
        if open_problems {
            self.open_tool(Bottom::Problems);
        }
    }
}
