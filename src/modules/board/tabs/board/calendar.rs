//! The Calendar view: a month of days, each with the cards that start or are due on it.
use super::*;
use crate::theme::size;
use eframe::egui::{Align2, FontId, Sense};

/// The row of weekday names.
const NAMES_H: f32 = 18.0;
const DAY_MIN: egui::Vec2 = vec2(90.0, 86.0);
/// The number of the day stands above its cards.
const NUMBER_H: f32 = 23.0;
const CARD_H: f32 = 17.0;
const CARD_STEP: f32 = 19.0;
/// The mark of a card in a day: the stripe of its column, then its type.
const MARK_W: f32 = 22.0;

/// The Monday a month's page starts on and how many weeks it needs, from the days its first and the next month's
/// first fall on.
pub(super) fn page(first: i64, next: i64) -> (i64, i64) {
    let start = first - (first + 3).rem_euclid(7);
    (start, (next - start + 6) / 7)
}

fn next_month((y, m): (i32, u32)) -> (i32, u32) {
    if m == 12 { (y + 1, 1) } else { (y, m + 1) }
}

fn first_of((y, m): (i32, u32)) -> i64 {
    days(&format!("{y:04}-{m:02}-01")).unwrap_or(0)
}

impl Board {
    fn month_row(&mut self, ui: &mut egui::Ui) {
        let (y, m) = self.month;
        ui.horizontal(|ui| {
            if theme::icon_btn(ui, "left", "The month before").clicked() {
                self.month = if m == 1 { (y - 1, 12) } else { (y, m - 1) };
            }
            if theme::icon_btn(ui, "right", "The month after").clicked() {
                self.month = next_month(self.month);
            }
            if theme::btn(ui, "Today").clicked() {
                let (ty, tm, _) = crate::util::time::today();
                self.month = (ty, tm);
            }
            let title = format!("{} {y}", MONTHS[(m as usize).clamp(1, 12) - 1]);
            ui.label(egui::RichText::new(title).font(FontId::new(theme::text::HEADING, theme::semibold())));
        });
    }

    pub(super) fn calendar_view(&mut self, ui: &mut egui::Ui, b: usize, pane: usize, f: &Flt, acts: &mut Vec<Act>, zones: &mut Vec<Zone>) {
        self.month_row(ui);
        let month = self.month.1;
        let (start, weeks) = page(first_of(self.month), first_of(next_month(self.month)));
        let bd = &self.doc.boards[b];
        let bl = blocked_set(bd);
        let mut by_day: HashMap<String, Vec<(&Column, &Card)>> = HashMap::new();
        for col in &bd.columns {
            for c in col.cards.iter().filter(|c| shows(f, bd, col, c, &bl)) {
                for day in calendar_days(&c.start, &c.due) {
                    by_day.entry(day).or_default().push((col, c));
                }
            }
        }
        let gap = size::GAP_S;
        let mut order = vec![];
        egui::ScrollArea::both().id_salt(("board_cal", pane, b)).auto_shrink([false, false]).show(ui, |ui| {
            let room = ui.available_size();
            let day = vec2(
                ((room.x - 6.0 * gap) / 7.0).floor().max(DAY_MIN.x),
                ((room.y - NAMES_H - (weeks - 1) as f32 * gap) / weeks as f32).floor().max(DAY_MIN.y),
            );
            let whole = vec2(7.0 * day.x + 6.0 * gap, NAMES_H + weeks as f32 * day.y + (weeks - 1) as f32 * gap);
            let (all, _) = ui.allocate_exact_size(whole, Sense::hover());
            let left = |d: i64| all.left() + d as f32 * (day.x + gap);
            for (d, name) in ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"].iter().enumerate() {
                let at = pos2(left(d as i64) + size::GAP_M, all.top() + NAMES_H / 2.0);
                ui.painter().text(at, Align2::LEFT_CENTER, name, FontId::proportional(theme::text::SMALL), theme::TEXT_MUTED);
            }
            for n in 0..weeks * 7 {
                let (wk, d) = (n / 7, n % 7);
                let date = ymd(start + n);
                let inside = date[5..7].parse::<u32>().ok() == Some(month);
                let r = Rect::from_min_size(pos2(left(d), all.top() + NAMES_H + wk as f32 * (day.y + gap)), day);
                let p = ui.painter();
                p.rect_filled(r, theme::look::ROUND, if inside { theme::CONTROL } else { theme::BAR });
                if date == f.today {
                    p.rect_stroke(r, theme::look::ROUND, Stroke::new(1.5, theme::ACCENT), egui::StrokeKind::Inside);
                }
                p.text(
                    r.min + vec2(size::GAP_M, size::GAP_S),
                    Align2::LEFT_TOP,
                    date[8..10].trim_start_matches('0'),
                    FontId::new(theme::text::BODY, theme::semibold()),
                    if inside { theme::TEXT_SECONDARY } else { theme::TEXT_MUTED },
                );
                let list = by_day.get(&date).map_or(&[][..], Vec::as_slice);
                let fit = ((day.y - NUMBER_H - gap) / CARD_STEP).floor().max(1.0) as usize;
                for (k, (col, c)) in list.iter().enumerate().take(fit) {
                    let top = r.top() + NUMBER_H + k as f32 * CARD_STEP;
                    let rr = Rect::from_min_size(pos2(r.left() + gap, top), vec2(day.x - 2.0 * gap, CARD_H));
                    if k + 1 == fit && list.len() > fit {
                        let more = format!("+{} more", list.len() - k);
                        let at = rr.left_center() + vec2(gap, 0.0);
                        ui.painter().text(at, Align2::LEFT_CENTER, more, FontId::proportional(theme::text::SMALL), theme::TEXT_MUTED);
                        break;
                    }
                    let resp = ui.interact(rr, egui::Id::unique(("bcal", pane, b, c.id, n)), Sense::click_and_drag());
                    let picked = self.pb == b && self.picked.contains(&c.id);
                    let resp = theme::kit::name_selected(ui, resp, &c.title, picked);
                    let p = ui.painter();
                    // At rest a card has the fill of its day: its stripe and its type set it off.
                    theme::look::tile(p, rr, theme::look::State::row(picked, resp.hovered()), theme::CONTROL);
                    p.rect_filled(Rect::from_min_size(rr.min, vec2(3.0, rr.height())), 1.5, rgb(col.color));
                    paint_kind(p, Rect::from_center_size(rr.left_center() + vec2(12.0, 0.0), vec2(12.0, 12.0)), c.kind);
                    let starts = c.start == date && c.start != c.due;
                    let named = if starts { format!("Starts: {}", c.title) } else { c.title.clone() };
                    let font = FontId::proportional(theme::text::BODY);
                    let shown = theme::elide(p, &named, &font, rr.width() - MARK_W - gap, false);
                    let ink = if col.state >= 3 { theme::TEXT_MUTED } else { theme::TEXT };
                    p.text(rr.left_center() + vec2(MARK_W, 0.0), Align2::LEFT_CENTER, shown, font, ink);
                    order.push(c.id);
                    let resp = resp.on_hover_text(format!("{}  {}\n{}", key(bd, c.id), c.title, col.name));
                    if resp.clicked() {
                        acts.push(Act::Pick(b, c.id, ui.input(|i| i.modifiers), vec![]));
                    }
                    if resp.drag_started() {
                        acts.push(Act::Drag(b, c.id));
                    }
                    if resp.secondary_clicked() {
                        acts.push(Act::PickIfNot(b, c.id));
                    }
                    crate::ui::menu::right_click(&resp, |ui| card_menu(ui, &self.doc.boards, b, acts));
                }
                zones.push(Zone { b, col: 0, lane: None, day: Some(date), rect: r.intersect(ui.clip_rect()), cards: vec![] });
            }
        });
        for a in acts.iter_mut() {
            if let Act::Pick(_, _, _, o) = a
                && o.is_empty()
            {
                *o = order.clone();
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/board/tabs/board/calendar/tests.rs"]
mod tests;
