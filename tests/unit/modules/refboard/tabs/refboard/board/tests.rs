use super::super::coming::New;
use super::*;

const SCREEN: Rect = Rect { min: Pos2::ZERO, max: pos2(1000.0, 700.0) };

fn frame(b: &mut RefBoard, ctx: &egui::Context, events: Vec<egui::Event>) {
    let input = egui::RawInput { screen_rect: Some(SCREEN), events, ..Default::default() };
    theme::run_headless(ctx, input, |ui| b.board_ui(ui));
}

fn button(at: Pos2, button: PointerButton, pressed: bool) -> egui::Event {
    egui::Event::PointerButton { pos: at, button, pressed, modifiers: egui::Modifiers::NONE }
}

/// Drags with `with` from one place on the screen to another.
fn drag(b: &mut RefBoard, ctx: &egui::Context, with: PointerButton, from: Pos2, to: Pos2) {
    frame(b, ctx, vec![egui::Event::PointerMoved(from)]);
    frame(b, ctx, vec![button(from, with, true)]);
    for k in 1..=4 {
        frame(b, ctx, vec![egui::Event::PointerMoved(from + (to - from) * (k as f32 / 4.0))]);
    }
    frame(b, ctx, vec![button(to, with, false)]);
}

fn board() -> (RefBoard, egui::Context) {
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    let mut b = RefBoard::fresh();
    let png = crate::imgfmt::png(200, 100, &vec![200; 200 * 100 * 4], image::ExtendedColorType::Rgba8).unwrap();
    b.place(New::read(png, String::new(), String::new()).into_iter().collect(), Some(pos2(200.0, 200.0)));
    (b.pan, b.zoom) = (Vec2::ZERO, 1.0);
    b.todo.clear();
    (b, ctx)
}

#[test]
fn only_the_left_button_moves_a_picture_and_the_middle_one_moves_the_board() {
    let (mut b, ctx) = board();
    let start = b.doc.clone();
    let (from, to) = (pos2(200.0, 200.0), pos2(260.0, 230.0));
    let org = |b: &RefBoard| b.view.unwrap().min;
    frame(&mut b, &ctx, vec![]);
    let (from, to) = (from + org(&b).to_vec2(), to + org(&b).to_vec2());
    drag(&mut b, &ctx, PointerButton::Secondary, from, to);
    assert_eq!((b.doc.clone(), b.pan), (start.clone(), Vec2::ZERO));
    drag(&mut b, &ctx, PointerButton::Middle, from, to);
    assert_eq!(b.doc, start);
    assert!((b.pan - vec2(60.0, 30.0)).length() < 10.0, "{:?}", b.pan);
    b.pan = Vec2::ZERO;
    drag(&mut b, &ctx, PointerButton::Primary, from, to);
    assert!((b.doc.items[0].x - start.items[0].x - 60.0).abs() < 10.0);
    assert_eq!(b.pan, Vec2::ZERO);
}

#[test]
fn a_corner_follows_the_pointer_however_the_item_is_turned() {
    for angle in [0.0, 45.0, 180.0, 250.0] {
        let mut it = Item { w: 200, h: 100, x: 30.0, y: 40.0, angle, ..Item::default() };
        let r = it.rect();
        let held = turned(r.min, r.center(), angle);
        let to = held + (it.corner() - held) * 1.5;
        it.pull_corner(to);
        assert!((it.corner() - to).length() < 0.05, "{angle}: {:?} is not {to:?}", it.corner());
        assert!((turned(it.rect().min, it.rect().center(), angle) - held).length() < 0.05, "{angle}: the other corner moved");
    }
}

#[test]
fn the_eyedropper_sees_what_the_screen_shows() {
    let ctx = egui::Context::default();
    let mut b = RefBoard::fresh();
    let new = |rgba: [u8; 4]| {
        let png = crate::imgfmt::png(1, 1, &rgba, image::ExtendedColorType::Rgba8).unwrap();
        New::read(png, String::new(), String::new()).unwrap()
    };
    for rgba in [[200, 100, 50, 255], [9, 9, 9, 0]] {
        b.place(vec![new(rgba)], Some(Pos2::ZERO));
    }
    let mut seen = |b: &mut RefBoard| {
        let start = std::time::Instant::now();
        loop {
            b.pictures.receive(&ctx, &b.doc.items);
            if let Some(c) = b.colour_at(&ctx, Pos2::ZERO) {
                return c;
            }
            assert!(start.elapsed().as_secs() < 20, "no colour came");
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    };
    assert_eq!(seen(&mut b), [200, 100, 50], "through the clear picture on top");
    b.doc.items[0].grey = true;
    assert_eq!(seen(&mut b), [124, 124, 124]);
}
