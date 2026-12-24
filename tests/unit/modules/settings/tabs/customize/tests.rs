use super::*;
use eframe::egui::vec2;

/// Kiln's smallest window, and the same at 150% interface size.
const SCREENS: [egui::Vec2; 2] = [vec2(1024.0, 700.0), vec2(1024.0 / 1.5, 700.0 / 1.5)];

/// Lays `page` out as Settings does on a screen of `size`, and gives how far it went past its column's right edge.
fn overflow(size: egui::Vec2, page: Page) -> f32 {
    let ctx = egui::Context::default();
    ctx.set_fonts(theme::fonts(true));
    theme::apply(&ctx);
    let mut tab = Customize {
        page,
        search: String::new(),
        look: Default::default(),
        keys: Default::default(),
        storage: Default::default(),
        computer: Default::default(),
        privacy: Default::default(),
        about: Default::default(),
    };
    let list = if size.x >= LIST_FROM { LIST_W } else { 0.0 };
    let room = egui::Rect::from_min_max(egui::pos2(list, 0.0), egui::pos2(size.x, size.y));
    let span = column_in(room);
    let mut past = 0.0;
    // The first frames measure text and what stands beside a slider.
    for _ in 0..4 {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        let _ = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(room));
            past = column(&mut child, span, |ui| {
                tab.page(ui);
                ui.min_rect().right() - span.max
            });
        });
    }
    past
}

#[test]
fn every_page_fits_a_small_window_without_scrolling_sideways() {
    for size in SCREENS {
        for page in Page::ALL {
            let past = overflow(size, page);
            assert!(past <= 1.0, "{} is {past} points too wide at {size:?}", page.name());
        }
    }
}
