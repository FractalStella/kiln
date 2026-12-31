use super::*;

/// Boards and templates keep a setting by its key, so no form may have one twice.
#[test]
fn every_setting_has_a_key_of_its_own() {
    let picture = Picture { hist: [[1; 256]; 4], size: [64.0; 2], brush: [[0; 3], [255; 3]] };
    let ctx = egui::Context::default();
    for kind in adjust::ADJUSTMENTS.into_iter().chain(adjust::CORRECTIONS).chain(adjust::FILTERS) {
        let mut keys = vec![];
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
            keys.clear();
            form_by(ui, kind, &mut Params::default(), &picture, &mut |_, row, _| {
                if let Row::Set(key) = row {
                    keys.push(key);
                }
            });
        });
        let all = keys.len();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), all, "{}", kind.name());
        assert!(all > 0 || kind == Kind::Invert, "{}", kind.name());
    }
}
