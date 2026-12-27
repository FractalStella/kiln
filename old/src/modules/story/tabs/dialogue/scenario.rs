//! What a test run of Story does (`Tab::test_scenario`).
use super::*;

impl DialogueTab {
    pub(super) fn scenario(&mut self, cx: &mut TabCtx) {
        let mut report: Vec<String> = vec![];
        if let Ok(w) = crate::dev_env("KILN_DLG_WINDOW") {
            if let Some((a, b)) = w.split_once('x') {
                if let (Ok(a), Ok(b)) = (a.parse::<f32>(), b.parse::<f32>()) {
                    self.want_size = Some(vec2(a, b));
                }
            }
        }
        self.load_sample(cx);
        let mut r = Runner::new(&self.d, 99);
        r.start(&self.d, "Sample: The Gatekeeper", "");
        r.advance(&self.d);
        r.choose(&self.d, 0);
        let lines = r.events.iter().filter(|e| matches!(e, Event::Line { .. })).count();
        r.advance(&self.d);
        assert_eq!(r.vars.get("gold"), Some(&expr::V::Int(5)), "bribe should cost 5 gold");
        report.push(crate::util::text::pl(format!(
            "playtest ok ({lines} line(s), gold={})",
            r.vars.get("gold").map(|v| v.display()).unwrap_or_default()
        )));
        let files = self.files("story").unwrap_or_else(|e| panic!("{e:#}"));
        let game = files.iter().find(|f| f.0.ends_with(crate::formats::dialogue::GAME_EXT)).map(|f| f.1.len()).unwrap_or(0);
        report.push(crate::util::text::pl(format!("export {} file(s) ({} byte story)", files.len(), game)));
        if let Ok(dir) = crate::dev_env("KILN_DLG_EXPORT") {
            match addon::write_dir(Path::new(&dir), &files) {
                Ok(_) => report.push(format!("wrote addon to {dir}")),
                Err(e) => report.push(format!("export failed: {e}")),
            }
        }
        let before = self.d.clone();
        let js = serde_json::to_vec(&self.json_doc()).unwrap_or_default();
        let ok =
            self.import_json(&js).is_ok() && self.d.graphs.len() == before.graphs.len() && self.d.graphs[0].nodes == before.graphs[0].nodes;
        report.push(format!("json roundtrip {}", if ok { "ok" } else { "FAILED" }));
        if let Some(n) = crate::dev_env("KILN_DLG_STRESS").ok().and_then(|s| s.parse::<usize>().ok()) {
            let mut g = Graph::new("Stress");
            let mut prev = g.start.clone();
            let spk = self.d.characters[0].id.clone();
            for i in 0..n {
                let mut nd = Node::new(
                    if i % 7 == 3 { Ty::Choice } else { Ty::Line },
                    300.0 + (i % 30) as f32 * 290.0,
                    40.0 + (i / 30) as f32 * 190.0,
                );
                nd.speaker = spk.clone();
                nd.text = crate::util::text::pl(format!("Stress line number {i} with some word(s) to wrap onto several rows of text."));
                let id = nd.id.clone();
                if let Some(p) = g.node_mut(&prev) {
                    let pid = p.port_id(0);
                    p.set_port(&pid, &id);
                }
                g.nodes.push(nd);
                prev = id;
            }
            self.gid = g.id.clone();
            self.d.graphs.push(g);
            self.cv.open_next = false;
            if crate::dev_env("KILN_DLG_FITALL").is_ok() {
                self.cv.view.fit();
            } else {
                self.cv.view.full_size(pos2(4350.0, 950.0));
            }
            self.mark_struct();
            report.push(crate::util::text::pl(format!("stress graph {n} node(s)")));
        } else {
            if let Some(gi) = self.gi() {
                if let Some(n) = self.d.graphs[gi].nodes.iter().find(|n| n.ty == Ty::Choice) {
                    self.sel = n.id.clone();
                }
            }
            self.panels.want = Some(docks::PLAY);
            self.start_test(false);
            self.advance();
            self.advance();
            self.stage.shown = 1e9;
        }
        self.test_result = format!("scenario: {}", report.join(" | "));
    }
}
