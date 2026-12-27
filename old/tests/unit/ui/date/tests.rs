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

/// What is set when a card with `words` in its field closes, `last` being the events of its last frame.
fn closed_with(words: &str, last: Vec<Event>) -> Vec<Option<String>> {
    let ctx = egui::Context::default();
    let open = Some(words.to_string());
    let mut set = vec![];
    for (drawn, events) in [(open.clone(), vec![]), (open, last), (None, vec![]), (None, vec![])] {
        theme::run_headless(&ctx, egui::RawInput { events, ..Default::default() }, |ui| {
            set.push(typed_at_close(ui, egui::Id::unique("typed"), drawn.clone(), "2026-12-23"));
        });
    }
    set
}

#[test]
fn a_typed_date_counts_when_the_card_closes() {
    let new = "2026-12-24".to_string();
    assert_eq!(closed_with(&new, vec![]), [None, None, Some(new.clone()), None]);
    let esc = Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
    assert_eq!(closed_with(&new, vec![esc]), vec![None; 4], "Esc drops it");
    for words in ["2026-12-23", "2026-02-31", "2026-1", ""] {
        assert_eq!(closed_with(words, vec![]), vec![None; 4], "{words}");
    }
}

#[test]
fn a_span_takes_one_date_as_that_day_and_puts_two_in_order() {
    assert_eq!(span("2026-11-05", ""), span("", "2026-11-05"));
    assert_eq!(span("2026-11-09", "2026-11-05").map(|(a, z)| z - a), Some(4));
    assert_eq!(span("soon", ""), None);
}

#[test]
fn days_of_the_week_start_on_monday() {
    let day = crate::util::time::days("2026-12-24").unwrap();
    assert_eq!(weekday(day), 3);
    assert_eq!(long(day), "Thursday 24 December");
}
