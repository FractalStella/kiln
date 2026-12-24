//! Who is free: the days over which no open card of a person is dated. It is worked out from Board's start and due dates:
//! Kiln keeps no days off.
use super::TeamTab;
use super::person::cards_of;
use super::table::{AVATAR_SMALL, line};
use crate::overview::Task;
use crate::team::Member;
use crate::theme::{self, look, size, text};
use crate::ui::{avatar, date};
use eframe::egui::{self, Align2, FontId, Rect, Sense, pos2, vec2};

/// The days on show: four weeks.
pub(super) const DAYS: i64 = 28;
/// The narrowest a day may be with its name over it; below that the weeks stand one under the other.
const DAY_MIN: f32 = 26.0;
/// The widest the column of names gets.
const NAME_W: f32 = 130.0;
/// How thick the bar of a free stretch is, and the line of a day with a card.
const BAR_H: f32 = size::GAP_M;
const LINE_H: f32 = 2.0;

pub(super) fn today() -> i64 {
    crate::util::time::days(&date::today()).unwrap_or(0)
}

/// The stretches of days these cards are dated over.
pub(super) fn busy(cards: &[&Task]) -> Vec<(i64, i64)> {
    cards.iter().filter_map(|t| date::span(&t.start, &t.due)).collect()
}

pub(super) fn is_free(busy: &[(i64, i64)], day: i64) -> bool {
    !busy.iter().any(|(first, last)| (*first..=*last).contains(&day))
}

/// The stretches of free days among the `n` from `from`, each as (its first, past its last) counted from `from`.
pub(super) fn free_runs(busy: &[(i64, i64)], from: i64, n: i64) -> Vec<(i64, i64)> {
    let mut out: Vec<(i64, i64)> = Vec::new();
    for k in (0..n).filter(|k| is_free(busy, from + k)) {
        match out.last_mut() {
            Some(run) if run.1 == k => run.1 = k + 1,
            _ => out.push((k, k + 1)),
        }
    }
    out
}

/// How many days stand in one block `w` wide: two weeks where they fit, else one.
pub(super) fn per_block(w: f32) -> i64 {
    if w >= DAY_MIN * 14.0 { 14 } else { 7 }
}

impl TeamTab {
    /// Whether the project's cards have been read, so a day can be called free.
    pub(super) fn cards_read(&self) -> bool {
        self.work.folder.is_some() && !self.work.data.folder.as_os_str().is_empty()
    }

    fn busy_of(&self, m: &Member) -> Vec<(i64, i64)> {
        busy(&cards_of(&self.work.data, m))
    }

    pub(super) fn free_today(&self, day: i64) -> usize {
        self.team.members.iter().filter(|m| is_free(&self.busy_of(m), day)).count()
    }

    pub(super) fn free_page(&mut self, ui: &mut egui::Ui) {
        if self.team.members.is_empty() {
            theme::empty_note(ui, "calendar", "Nobody to show yet", "Add a person to see their days");
            return;
        }
        if !self.cards_read() {
            theme::empty_note(ui, "calendar", "Reading the cards", "Their dates say who is free");
            return;
        }
        let now = today();
        let from = now - date::weekday(now) as i64 + self.weeks_on * 7;
        ui.horizontal(|ui| {
            if theme::icon_btn(ui, "left", "The week before").clicked() {
                self.weeks_on -= 1;
            }
            let first = date::short(&crate::util::time::ymd(from), &date::today());
            ui.label(format!("Four weeks from {first}"));
            if theme::icon_btn(ui, "right", "The week after").clicked() {
                self.weeks_on += 1;
            }
            if self.weeks_on != 0 && theme::quiet_button(ui, "This week", "Back to today").clicked() {
                self.weeks_on = 0;
            }
        });
        let people: Vec<(&Member, Vec<(i64, i64)>)> =
            self.team.members.iter().filter(|m| self.found(m)).map(|m| (m, self.busy_of(m))).collect();
        let w = ui.available_width();
        let names = (w * 0.25).min(NAME_W).max(AVATAR_SMALL + size::GAP_M);
        let per = per_block((w - names).max(0.0));
        let day_w = (w - names).max(0.0) / per as f32;
        for block in 0..DAYS / per {
            let start = from + block * per;
            let (head, _) = ui.allocate_exact_size(vec2(w, size::ROW_TALL), Sense::hover());
            let p = ui.painter();
            for k in 0..per {
                let day = start + k;
                let r = Rect::from_min_size(pos2(head.left() + names + k as f32 * day_w, head.top()), vec2(day_w, head.height()));
                if day == now {
                    look::choice(p, r, look::State::Selected);
                }
                let at = |share: f32| pos2(r.center().x, r.top() + r.height() * share);
                let small = FontId::proportional(text::SMALL);
                p.text(at(0.3), Align2::CENTER_CENTER, date::WEEKDAY_NAMES[date::weekday(day)], small, theme::TEXT_MUTED);
                let number = crate::util::time::civil(day).2.to_string();
                p.text(at(0.72), Align2::CENTER_CENTER, number, FontId::proportional(text::BODY), theme::TEXT);
            }
            for (m, busy) in &people {
                let (row, _) = ui.allocate_exact_size(vec2(w, size::ROW), Sense::hover());
                let p = ui.painter();
                let mid = row.center().y;
                avatar::paint(p, pos2(row.left() + AVATAR_SMALL / 2.0, mid), AVATAR_SMALL, &m.name, m.colour);
                let name_at = pos2(row.left() + AVATAR_SMALL + size::GAP_M, mid);
                line(p, name_at, names - AVATAR_SMALL - size::GAP_M, &m.name, text::BODY, theme::TEXT);
                let x = |k: i64| row.left() + names + k as f32 * day_w;
                let [red, green, blue] = m.colour;
                for k in (0..per).filter(|k| !is_free(busy, start + k)) {
                    let r = Rect::from_x_y_ranges(x(k) + size::GAP_S..=x(k + 1) - size::GAP_S, mid - LINE_H / 2.0..=mid + LINE_H / 2.0);
                    p.rect_filled(r, 0.0, theme::SEPARATOR);
                }
                for (first, past) in free_runs(busy, start, per) {
                    let r = Rect::from_x_y_ranges(x(first) + size::GAP_S..=x(past) - size::GAP_S, mid - BAR_H / 2.0..=mid + BAR_H / 2.0);
                    p.rect_filled(r, BAR_H / 2.0, egui::Color32::from_rgb(red, green, blue));
                }
            }
            ui.add_space(size::GAP_M);
        }
        ui.horizontal_wrapped(|ui| {
            for (high, words) in [(BAR_H, "Free: no card dated that day"), (LINE_H, "A dated card")] {
                let (r, _) = ui.allocate_exact_size(vec2(size::ICON, size::ICON), Sense::hover());
                let mark = Rect::from_center_size(r.center(), vec2(size::ICON, high));
                ui.painter().rect_filled(mark, high / 2.0, theme::TEXT_MUTED);
                ui.label(egui::RichText::new(words).size(text::SMALL).color(theme::TEXT_MUTED));
            }
        });
    }
}
