use super::*;

/// The fields X and Y side by side, as the inspector draws them.
struct Fields {
    ctx: egui::Context,
    at: [f64; 2],
}

impl Fields {
    fn frame(&mut self, events: Vec<egui::Event>) {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 100.0))), events, ..Default::default() };
        let at = &mut self.at;
        crate::theme::run_headless(&self.ctx, input, |ui| {
            ui.horizontal(|ui| {
                for (i, value) in at.iter_mut().enumerate() {
                    spin(ui, egui::Id::unique(("field", i)), value, None, 0.0, 3, "", None, 80.0);
                }
            });
        });
    }

    fn key(&mut self, key: egui::Key) {
        for pressed in [true, false] {
            self.frame(vec![egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() }]);
        }
    }
}

#[test]
fn tab_goes_from_one_number_to_the_next_ready_to_type() {
    let mut fields = Fields { ctx: egui::Context::default(), at: [1.0, 2.0] };
    fields.frame(vec![]);
    fields.key(egui::Key::Tab);
    fields.frame(vec![egui::Event::Text("460".into())]);
    fields.key(egui::Key::Tab);
    fields.frame(vec![egui::Event::Text("180".into())]);
    fields.key(egui::Key::Enter);
    assert_eq!(fields.at, [460.0, 180.0]);
}
