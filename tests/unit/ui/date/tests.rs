use super::*;
use eframe::egui::{Event, PointerButton, Pos2, Rect, pos2};

#[test]
fn a_date_reads_day_first_and_names_another_year() {
    assert_eq!(short("2026-12-03", "2026-11-20"), "3 Dec");
    assert_eq!(short("2027-01-09", "2026-12-23"), "9 Jan 2027");
    assert_eq!(short("next week", "2026-12-23"), "next week");
    assert_eq!(shift("2026-12-30", 3), "2027-01-02");
}

#[test]
fn a_month_shows_only_the_weeks_it_needs() {
    for (month, monday, weeks) in [
        // Starts on a Monday and has 28 days.
        ((2027, 2), "2027-02-01", 4),
        ((2026, 12), "2026-11-30", 5),
        ((2026, 8), "2026-07-27", 6),
    ] {
        let (start, n) = page(month);
        assert_eq!((ymd(start).as_str(), n), (monday, weeks), "{month:?}");
        assert!(n <= WEEKS);
    }
    assert_eq!((month_after((2026, 12)), month_before((2027, 1))), ((2027, 1), (2026, 12)));
}

/// Clicks at `at` in the page of December 2026, drawn at the corner of the window.
fn click(ctx: &egui::Context, at: Pos2) -> Option<String> {
    let button = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Default::default() };
    let mut picked = None;
    for events in [vec![Event::PointerMoved(at)], vec![button(true)], vec![button(false)]] {
        let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 400.0)));
        theme::run_headless(ctx, egui::RawInput { screen_rect, events, ..Default::default() }, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            picked = picked.take().or(month(ui, &mut (2026, 12), "2026-12-23", "2026-12-20"));
        });
    }
    picked
}

#[test]
fn a_click_on_a_day_picks_it() {
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    // The fourth column, from the first row of days down.
    let x = 3.5 * DAY;
    let picks: Vec<String> = (0..8).filter_map(|row| click(&ctx, pos2(x, size::ROW + size::CONTROL + (row as f32 + 0.5) * DAY))).collect();
    assert_eq!(picks.first().map(String::as_str), Some("2026-12-03"));
    assert_eq!(picks.len(), WEEKS as usize);
    assert!(picks.windows(2).all(|w| w[1] == shift(&w[0], 7)), "a week further for each row: {picks:?}");
}
