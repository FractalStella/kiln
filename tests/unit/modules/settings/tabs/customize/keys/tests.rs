use super::*;
use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

/// A module with one list, the list, and an action of it with keys.
fn sample() -> (&'static str, &'static KeyList, &'static Action) {
    modules()
        .into_iter()
        .filter(|m| m.lists.len() == 1)
        .find_map(|m| {
            let list = m.lists[0];
            let action = list.actions().find(|a| has_keys(a) && !a.held && list.actions().filter(|b| b.label == a.label).count() == 1)?;
            Some((m.id, list, action))
        })
        .expect("a module with keys")
}

#[test]
fn a_key_is_changed_on_the_page() {
    let (module, list, action) = sample();
    let mut keys = Keys::default();
    keys.of(Some(module));
    let mut h = Harness::builder()
        .with_size(egui::vec2(760.0, 4000.0))
        .with_context_setup(|ctx| theme::apply(ctx))
        .allow_missing_glyphs()
        // As `modules::show_tab` draws a tab: it once hid every key from the page while it waited for one.
        .build_ui(move |ui| {
            let swapped = crate::ui::key_list::swap_in(ui.ctx(), &[]);
            keys.ui(ui);
            swapped.put_back(ui.ctx());
        });
    h.run_steps(4);
    h.get_by_label(&format!("Keys of {}", action.label)).click();
    h.run_steps(2);
    h.key_press(Key::F9);
    h.run_steps(3);
    assert_eq!(keymap::keys_label(list.id, action).as_deref(), Some("F9"));
    keymap::reset_tab(list.id);
}

#[test]
fn a_module_without_keys_lists_all() {
    let mut keys = Keys::default();
    keys.of(Some("customize"));
    assert!(keys.module.is_none());
}
