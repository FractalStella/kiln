//! Dates kept as YYYY-MM-DD text: how they are shown, and the one field to pick them with. The field opens a month of days
//! with the quick picks beside it, where a date can be typed too.
use crate::menu::{self, Item};
use crate::{Button, DropDown, Field, by_hand, keyboard};
use egui::{Align, Align2, FontId, Id, Key, Layout, Response, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, vec2};
use kiln_base::time::{self, date_of_day, day_number, is_date, ymd};
use kiln_look::colours::*;
use kiln_look::sizes::{BORDER, ICON, ROUND, ROW, gap, text};
use kiln_look::{Icon, State, fonts, states};

/// The months, short.
pub const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
/// The days of a week, which starts on Monday.
const WEEKDAYS: [&str; 7] = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];
/// The picks beside the month, with how many days from today they are.
const QUICK: [(&str, i64); 5] = [("Today", 0), ("Tomorrow", 1), ("In a week", 7), ("In two weeks", 14), ("In a month", 30)];
/// A square to click for each day.
const DAY: f32 = ROW;
/// The column of quick picks.
const BESIDE: f32 = 5.0 * DAY;
/// The month always has room for the longest one, so nothing below it moves from month to month.
const WEEKS: i64 = 6;

/// The days of the week by name, from Monday, and the months in full.
pub const WEEKDAY_NAMES: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const WEEKDAYS_FULL: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const MONTHS_FULL: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// The day of the week of a day number, Monday being 0.
pub fn weekday(day: i64) -> usize {
    (day + 3).rem_euclid(7) as usize
}

/// "Thursday 24 December".
pub fn long(day: i64) -> String {
    let (_, m, d) = date_of_day(day);
    format!("{} {d} {}", WEEKDAYS_FULL[weekday(day)], MONTHS_FULL[(m as usize).clamp(1, 12) - 1])
}

/// The first and last day number something with a `start` and a `due` date runs over; one date alone is that day.
pub fn span(start: &str, due: &str) -> Option<(i64, i64)> {
    match (day_number(start), day_number(due)) {
        (Some(a), Some(z)) => Some((a.min(z), a.max(z))),
        (Some(a), None) => Some((a, a)),
        (None, Some(z)) => Some((z, z)),
        _ => None,
    }
}

/// Today.
pub fn today() -> String {
    let (y, m, d) = time::today();
    format!("{y:04}-{m:02}-{d:02}")
}

/// `n` days after `date`.
pub fn shift(date: &str, n: i64) -> String {
    ymd(day_number(date).unwrap_or(0) + n)
}

/// "23 Dec", with the year when it is not this one. Text that is no date stays as it is.
pub fn short(date: &str, today: &str) -> String {
    if !is_date(date) {
        return date.to_string();
    }
    let month = date[5..7].parse::<usize>().unwrap_or(1).clamp(1, 12);
    let day = date[8..10].trim_start_matches('0');
    let year = if today.starts_with(&date[..4]) { String::new() } else { format!(" {}", &date[..4]) };
    format!("{day} {}{year}", MONTHS[month - 1])
}

/// The month before.
pub fn month_before((y, m): (i32, u32)) -> (i32, u32) {
    if m == 1 { (y - 1, 12) } else { (y, m - 1) }
}

/// The month after.
pub fn month_after((y, m): (i32, u32)) -> (i32, u32) {
    if m == 12 { (y + 1, 1) } else { (y, m + 1) }
}

/// "Dec 2026".
pub fn month_name((y, m): (i32, u32)) -> String {
    format!("{} {y}", MONTHS[(m as usize).clamp(1, 12) - 1])
}

/// The day number of the Monday a month's page starts on, and how many weeks the page needs.
pub fn page(month: (i32, u32)) -> (i64, i64) {
    let first = |(y, m): (i32, u32)| day_number(&format!("{y:04}-{m:02}-01")).unwrap_or(0);
    let start = first(month) - (first(month) + 3).rem_euclid(7);
    (start, (first(month_after(month)) - start + 6) / 7)
}

/// A date as a drop-down: `name` says of what, `empty` stands in it while there is none. Changed when a date was picked, typed or cleared.
pub fn field(ui: &mut Ui, date: &mut String, name: &str, empty: &str) -> Response {
    let today = today();
    let (shown, ink) = match (date.is_empty(), is_date(date)) {
        (true, _) => (empty.to_owned(), TEXT_MUTED),
        (_, true) => (short(date, &today), TEXT),
        // From an imported file.
        (_, false) => (date.clone(), DANGER),
    };
    let out = DropDown::new(name, shown).ink(ink).icon(Icon::Calendar, ink).show_that_stays(ui, |ui| card(ui, date, &today));
    let mut resp = out.response;
    let (picked, typed) = out.inner.map_or((None, None), |(picked, words)| (picked, Some(words)));
    let picked = picked.or_else(|| typed_at_close(ui, resp.id.with("typed"), typed, date));
    if let Some(new) = picked {
        *date = new;
        resp.mark_changed();
    }
    resp
}

/// The date left in the field when the card closed; Esc drops it. `drawn` is what stands in the field while the card is
/// open. A click outside closes the card without drawing it again, so the words are kept under `id` for the next frame.
fn typed_at_close(ui: &Ui, id: Id, drawn: Option<String>, date: &str) -> Option<String> {
    let dropped = ui.input(|i| i.key_pressed(Key::Escape));
    if let Some(words) = drawn {
        menu::keep(ui, id, if dropped { String::new() } else { words });
        return None;
    }
    let (words, old) = menu::kept(ui, id, String::new);
    (!old && !dropped && is_real(&words) && words != date).then_some(words)
}

/// A full date that is in the calendar.
fn is_real(words: &str) -> bool {
    is_date(words) && day_number(words).is_some()
}

/// What the open card shows: its month, and the date being typed.
#[derive(Clone)]
struct Open {
    month: (i32, u32),
    typed: String,
}

/// Gives the date that was picked, and what stands in the field.
fn card(ui: &mut Ui, date: &str, today: &str) -> (Option<String>, String) {
    let id = ui.scope_id().with("date_card");
    let (mut open, _) = menu::kept(ui, id, || {
        let (y, m, _) = date_of_day(day_number(date).or(day_number(today)).unwrap_or(0));
        Open { month: (y, m), typed: if is_date(date) { date.to_string() } else { String::new() } }
    });
    let (mut picked, mut left) = (None, None);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap::L;
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            picked = month(ui, &mut open.month, date, today);
        });
        ui.allocate_ui_with_layout(vec2(BESIDE, 0.0), Layout::top_down_justified(Align::Min), |ui| {
            for (name, n) in QUICK {
                if Item::new(name).show(ui).clicked() {
                    picked = Some(shift(today, n));
                }
            }
            if Item::new("No date").icon(Icon::Nothing).show(ui).clicked() {
                picked = Some(String::new());
            }
            let real = open.typed.is_empty() || is_real(&open.typed);
            let typed = Field::line(&mut open.typed, "Date").hint("YYYY-MM-DD").width(BESIDE).wrong(!real).show(ui);
            if !is_real(&open.typed) || ui.input(|i| i.key_pressed(Key::Escape)) {
                return;
            }
            if keyboard::submitted(&typed) {
                picked = Some(open.typed.clone());
            } else if typed.lost_focus() && open.typed != date {
                left = Some(open.typed.clone());
            }
        });
    });
    let words = open.typed.clone();
    menu::keep(ui, id, open);
    if picked.is_some() {
        ui.close();
    }
    // Leaving the field sets the date too, but the card stays: the click may have been on one of its arrows.
    (picked.or(left), words)
}

/// The month's name with its arrows, and its days.
fn month(ui: &mut Ui, shown: &mut (i32, u32), date: &str, today: &str) -> Option<String> {
    let wide = DAY * WEEKDAYS.len() as f32;
    ui.allocate_ui_with_layout(vec2(wide, ROW), Layout::right_to_left(Align::Center), |ui| {
        if Button::icon(Icon::Right, "The month after").show(ui).clicked() {
            *shown = month_after(*shown);
        }
        if Button::icon(Icon::Left, "The month before").show(ui).clicked() {
            *shown = month_before(*shown);
        }
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            let font = FontId::new(text::BODY, fonts::medium());
            ui.label(RichText::new(month_name(*shown)).font(font).color(TEXT));
        });
    });
    ui.horizontal(|ui| {
        for name in WEEKDAYS {
            let (r, _) = ui.allocate_exact_size(vec2(DAY, ICON), Sense::hover());
            let font = FontId::proportional(text::SMALL);
            ui.painter().text(r.center(), Align2::CENTER_CENTER, name, font, TEXT_MUTED);
        }
    });
    let (start, _) = page(*shown);
    let mut picked = None;
    for week in 0..WEEKS {
        ui.horizontal(|ui| {
            for day in 0..WEEKDAYS.len() as i64 {
                let n = start + week * WEEKDAYS.len() as i64 + day;
                let this = ymd(n);
                let on = this == date;
                let resp = by_hand::area_chosen(ui, Vec2::splat(DAY), Sense::click(), &long(n), on);
                let r = resp.rect;
                let p = ui.painter();
                states::choice(p, r, State::of(&resp, on));
                if this == today {
                    p.rect_stroke(r, ROUND, Stroke::new(BORDER, ACCENT), StrokeKind::Inside);
                }
                states::focus_ring(ui, &resp);
                let (_, m, d) = date_of_day(n);
                let ink = if m == shown.1 { TEXT } else { TEXT_MUTED };
                ui.painter().text(r.center(), Align2::CENTER_CENTER, d.to_string(), FontId::proportional(text::BODY), ink);
                if resp.clicked() {
                    picked = Some(this);
                }
            }
        });
    }
    picked
}
