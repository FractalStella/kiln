use super::*;

const LAYER: Action = Action::new("layer", "New layer").keys(Modifiers::COMMAND, Key::L);
const PENCIL: Action = Action::new("pencil", "Pencil").keys(Modifiers::NONE, Key::B).not_in_palette();

fn press(ctx: &Context, key: Key, mods: Modifiers, f: impl FnOnce(&mut InputState) -> bool) -> bool {
    let ev = egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: mods };
    let mut out = None;
    let mut f = Some(f);
    let _ = ctx.run_ui(egui::RawInput { events: vec![ev], ..Default::default() }, |ui| {
        if let Some(f) = f.take() {
            out = Some(ui.ctx().input_mut(f));
        }
    });
    out.unwrap_or(false)
}

#[test]
fn tooltip_and_keys() {
    let ctx = Context::default();
    assert!(LAYER.tooltip(&ctx).starts_with("New layer (") && LAYER.tooltip(&ctx).ends_with("L)"));
    assert_eq!(Action::new("x", "Export").tooltip(&ctx), "Export");
    assert!(!PENCIL.in_palette && PENCIL.mouse.is_none());
}

#[test]
fn plain_keys_wait_while_typing() {
    let ctx = Context::default();
    assert!(press(&ctx, Key::B, Modifiers::NONE, |i| PENCIL.pressed(i, false)));
    assert!(!press(&ctx, Key::B, Modifiers::NONE, |i| PENCIL.pressed(i, true)), "typing b in a text field");
    assert!(press(&ctx, Key::L, Modifiers::COMMAND, |i| LAYER.pressed(i, true)), "Ctrl keys still work while typing");
}

#[test]
fn ctrl_a_selects_the_text_of_a_field_first() {
    const ALL: Action = Action::new("all", "Select all").keys(Modifiers::COMMAND, Key::A);
    let ctx = Context::default();
    assert!(press(&ctx, Key::A, Modifiers::COMMAND, |i| ALL.pressed(i, false)));
    assert!(!press(&ctx, Key::A, Modifiers::COMMAND, |i| ALL.pressed(i, true)));
}

#[test]
fn deleting_keys_belong_to_the_field_being_typed_in() {
    const FILL: Action = Action::new("fill", "Fill").keys(Modifiers::ALT, Key::Backspace);
    let ctx = Context::default();
    assert!(press(&ctx, Key::Backspace, Modifiers::ALT, |i| FILL.pressed(i, false)));
    assert!(!press(&ctx, Key::Backspace, Modifiers::ALT, |i| FILL.pressed(i, true)), "Alt+Backspace deletes a word");
}
