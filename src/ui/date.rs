//! Dates kept as YYYY-MM-DD text: how they are shown, and the one field to pick them with (docs/architecture.md, "Shared
//! pieces"). The field opens a month of days with the quick picks beside it, where a date can be typed too.
use crate::theme::{self, look, size};
use crate::ui::menu;
use crate::util::time::{civil, days, is_date, ymd};
use eframe::egui::{self, Align2, Atom, Atoms, FontId, Response, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, vec2};

pub const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
/// The days of a week, which starts on Monday.
const WEEKDAYS: [&str; 7] = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];
/// The picks beside the month, with how many days from today they are.
const QUICK: [(&str, i64); 5] = [("Today", 0), ("Tomorrow", 1), ("In a week", 7), ("In two weeks", 14), ("In a month", 30)];
/// A square to click for each day.
const DAY: f32 = size::ROW;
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
    let (_, m, d) = civil(day);
    format!("{} {d} {}", WEEKDAYS_FULL[weekday(day)], MONTHS_FULL[(m as usize).clamp(1, 12) - 1])
}

/// The first and last day number something with a `start` and a `due` date runs over; one date alone is that day.
pub fn span(start: &str, due: &str) -> Option<(i64, i64)> {
    match (days(start), days(due)) {
        (Some(a), Some(z)) => Some((a.min(z), a.max(z))),
        (Some(a), None) => Some((a, a)),
        (None, Some(z)) => Some((z, z)),
        _ => None,
    }
}

pub fn today() -> String {
    let (y, m, d) = crate::util::time::today();
    format!("{y:04}-{m:02}-{d:02}")
}

/// `n` days after `date`.
pub fn shift(date: &str, n: i64) -> String {
    ymd(days(date).unwrap_or(0) + n)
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

pub fn month_before((y, m): (i32, u32)) -> (i32, u32) {
    if m == 1 { (y - 1, 12) } else { (y, m - 1) }
}

pub fn month_after((y, m): (i32, u32)) -> (i32, u32) {
    if m == 12 { (y + 1, 1) } else { (y, m + 1) }
}

/// "Dec 2026".
pub fn month_name((y, m): (i32, u32)) -> String {
    format!("{} {y}", MONTHS[(m as usize).clamp(1, 12) - 1])
}

/// The day number of the Monday a month's page starts on, and how many weeks the page needs.
pub fn page(month: (i32, u32)) -> (i64, i64) {
    let first = |(y, m): (i32, u32)| days(&format!("{y:04}-{m:02}-01")).unwrap_or(0);
    let start = first(month) - (first(month) + 3).rem_euclid(7);
    (start, (first(month_after(month)) - start + 6) / 7)
}

/// A date as a drop-down: `empty` stands in it while there is none. Changed when a date was picked, typed or cleared.
pub fn field(ui: &mut Ui, date: &mut String, empty: &str) -> Response {
    let today = today();
    let shown = match (date.is_empty(), is_date(date)) {
        (true, _) => RichText::new(empty).color(theme::TEXT_MUTED),
        (_, true) => RichText::new(short(date, &today)),
        // From an imported file.
        (_, false) => RichText::new(date.as_str()).color(theme::DANGER),
    };
    let icon = Atom::paint(Vec2::splat(size::BADGE), |ui, args| {
        theme::glyph_sized(ui.painter(), "calendar", args.rect.center(), args.fallback_text_color, size::BADGE);
    });
    let (mut picked, mut typed) = (None, None);
    let mut resp = menu::drop_down(ui, Atoms::new((icon, shown)), |ui| {
        let (new, words) = card(ui, date, &today);
        picked = new;
        typed = Some(words);
    });
    let picked = picked.or_else(|| typed_at_close(ui, resp.id.with("typed"), typed, date));
    if let Some(new) = picked {
        *date = new;
        resp.mark_changed();
    }
    resp
}

/// The date left in the field when the card closed; Esc drops it. `drawn` is what stands in the field while the card is
/// open. A click outside closes the card without drawing it again, so the words are kept under `id` for the next frame.
fn typed_at_close(ui: &Ui, id: egui::Id, drawn: Option<String>, date: &str) -> Option<String> {
    let dropped = theme::esc_pressed(ui.ctx());
    if let Some(words) = drawn {
        menu::keep(ui, id, if dropped { String::new() } else { words });
        return None;
    }
    let (words, old) = menu::kept(ui, id, String::new);
    (!old && !dropped && is_real(&words) && words != date).then_some(words)
}

/// A full date that is in the calendar.
fn is_real(words: &str) -> bool {
    is_date(words) && days(words).is_some()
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
        let (y, m, _) = civil(days(date).or(days(today)).unwrap_or(0));
        Open { month: (y, m), typed: if is_date(date) { date.to_string() } else { String::new() } }
    });
    let (mut picked, mut left) = (None, None);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = size::GAP_L;
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            picked = month(ui, &mut open.month, date, today);
        });
        ui.allocate_ui_with_layout(vec2(BESIDE, 0.0), egui::Layout::top_down_justified(egui::Align::Min), |ui| {
            for (name, n) in QUICK {
                if menu::item(ui, "", name).clicked() {
                    picked = Some(shift(today, n));
                }
            }
            if menu::item(ui, "none", "No date").clicked() {
                picked = Some(String::new());
            }
            let real = open.typed.is_empty() || is_real(&open.typed);
            let field = theme::kit::TextEdit::singleline(&mut open.typed)
                .hint_text("YYYY-MM-DD")
                .desired_width(BESIDE)
                .text_color(if real { theme::TEXT } else { theme::DANGER });
            let typed = ui.add(field);
            if !is_real(&open.typed) || theme::esc_pressed(ui.ctx()) {
                return;
            }
            if theme::submitted(ui, &typed) {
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
    ui.allocate_ui_with_layout(vec2(wide, size::ROW), egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if theme::icon_btn(ui, "right", "The month after").clicked() {
            *shown = month_after(*shown);
        }
        if theme::icon_btn(ui, "left", "The month before").clicked() {
            *shown = month_before(*shown);
        }
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            let font = FontId::new(theme::text::BODY, theme::semibold());
            ui.label(RichText::new(month_name(*shown)).font(font).color(theme::TEXT));
        });
    });
    ui.horizontal(|ui| {
        for name in WEEKDAYS {
            let (r, _) = ui.allocate_exact_size(vec2(DAY, size::ICON), Sense::hover());
            let font = FontId::proportional(theme::text::SMALL);
            ui.painter().text(r.center(), Align2::CENTER_CENTER, name, font, theme::TEXT_MUTED);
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
                let (r, resp) = theme::kit::hand_drawn_selected(ui, Vec2::splat(DAY), Sense::click(), &this, on);
                let p = ui.painter();
                look::choice(p, r, look::State::of(&resp, on));
                if this == today {
                    p.rect_stroke(r, look::ROUND, Stroke::new(theme::BORDER_WIDTH, theme::ACCENT), StrokeKind::Inside);
                }
                theme::focus_ring(ui, &resp);
                let (_, m, d) = civil(n);
                let ink = if m == shown.1 { theme::TEXT } else { theme::TEXT_MUTED };
                ui.painter().text(r.center(), Align2::CENTER_CENTER, d.to_string(), FontId::proportional(theme::text::BODY), ink);
                if resp.clicked() {
                    picked = Some(this);
                }
            }
        });
    }
    picked
}

#[cfg(test)]
#[path = "../../tests/unit/ui/date/tests.rs"]
mod tests;
