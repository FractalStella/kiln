use super::*;
#[test]
fn slot_math() {
    assert_eq!(slot_index(0, 3, 3), 2);
    assert_eq!(slot_index(2, 0, 3), 0);
    assert_eq!(slot_index(1, 1, 3), 1);
    assert_eq!(slot_index(1, 2, 3), 1);
    assert_eq!(slot_index(0, 2, 3), 1);
}
#[test]
fn drag_in_dropdown() {
    let ctx = egui::Context::default();
    let anims: Vec<(u32, String)> = vec![(1, "one".into()), (2, "two".into()), (3, "three".into())];
    let mut rows: Vec<egui::Rect> = vec![];
    let mut got = None;
    let mut t = 0.0;
    let mut frame = |ev: Vec<egui::Event>, rows: &mut Vec<egui::Rect>, got: &mut Option<(u32, usize)>| {
        t += 0.1;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))),
            time: Some(t),
            events: ev,
            ..Default::default()
        };
        let _ = crate::theme::run_headless(&ctx, input, |ui| {
            egui::ComboBox::from_id_salt("anim")
                .width(120.0)
                .selected_text("one")
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .show_ui(ui, |ui| {
                    let (_, d) = clip_list(ui, &anims, Some(1));
                    if d.is_some() {
                        *got = d;
                    }
                    rows.clear();
                    rows.push(ui.min_rect());
                });
        });
    };
    let mv = |p: egui::Pos2| egui::Event::PointerMoved(p);
    let btn = |p: egui::Pos2, pressed| egui::Event::PointerButton {
        pos: p,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    frame(vec![], &mut rows, &mut got);
    frame(vec![mv(egui::pos2(30.0, 12.0)), btn(egui::pos2(30.0, 12.0), true)], &mut rows, &mut got);
    frame(vec![btn(egui::pos2(30.0, 12.0), false)], &mut rows, &mut got);
    frame(vec![], &mut rows, &mut got);
    let list = *rows.first().expect("dropdown opened");
    let row_h = list.height() / 3.0;
    let a = egui::pos2(list.center().x, list.min.y + row_h * 0.5);
    let b = egui::pos2(list.center().x, list.min.y + row_h * 2.8);
    frame(vec![mv(a)], &mut rows, &mut got);
    frame(vec![btn(a, true)], &mut rows, &mut got);
    for k in 1..=8 {
        let p = a + (b - a) * (k as f32 / 8.0);
        frame(vec![mv(p)], &mut rows, &mut got);
    }
    frame(vec![btn(b, false)], &mut rows, &mut got);
    frame(vec![], &mut rows, &mut got);
    assert_eq!(got, Some((1, 3)), "dropping clip 1 on the lower half of the third row = gap after it");
    assert_eq!(slot_index(0, 3, 3), 2);
}
