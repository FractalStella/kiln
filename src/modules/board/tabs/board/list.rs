//! The List view, one row for each card, and the Archive.
use super::*;
use crate::theme::size;
use eframe::egui::{Align2, FontId, Layout, Sense, UiBuilder};

/// The columns and their widths. Title takes the room that is left, at least its width here.
const COLUMNS: [(&str, f32); 12] = [
    ("Key", 64.0),
    ("Type", 72.0),
    ("Title", 200.0),
    ("Status", 112.0),
    ("Priority", 84.0),
    ("Owner", 120.0),
    ("Est.", 40.0),
    ("Start", 72.0),
    ("Due", 72.0),
    ("Labels", 130.0),
    ("Progress", 72.0),
    ("Waits for", 120.0),
];
const TITLE: usize = 2;
/// The columns the list can be sorted by come first.
const SORTED: usize = 9;
/// The thin bar of a checklist.
const PROGRESS_H: f32 = 6.0;

/// Where each column starts and how wide it is in a table `room` wide: the same for the headings and every row.
pub(super) fn places(room: f32) -> Vec<(f32, f32)> {
    let fixed = COLUMNS.iter().map(|c| c.1).sum::<f32>() - COLUMNS[TITLE].1 + size::GAP_M * (COLUMNS.len() + 1) as f32;
    let mut x = size::GAP_M;
    let mut out = vec![];
    for (k, (_, w)) in COLUMNS.iter().enumerate() {
        let w = if k == TITLE { w.max(room - fixed) } else { *w };
        out.push((x, w));
        x += w + size::GAP_M;
    }
    out
}

fn sort_key((ci, c): &(usize, &Card), by: usize) -> String {
    let or = |s: &str, empty: &str| if s.is_empty() { empty.to_string() } else { s.to_lowercase() };
    match by {
        0 => format!("{:08}", c.id),
        1 => c.kind.to_string(),
        2 => c.title.to_lowercase(),
        3 => format!("{ci:04}"),
        4 => (9 - c.priority.min(9)).to_string(),
        5 => or(&c.who, "~"),
        6 => format!("{:08}", c.points),
        7 => or(&c.start, "9999"),
        _ => or(&c.due, "9999"),
    }
}

impl Board {
    pub(super) fn list_view(&mut self, ui: &mut egui::Ui, b: usize, pane: usize, f: &Flt, acts: &mut Vec<Act>) {
        let bd = &self.doc.boards[b];
        let bl = &blocked_set(bd);
        let mut rows: Vec<(usize, &Card)> = bd
            .columns
            .iter()
            .enumerate()
            .flat_map(|(ci, col)| col.cards.iter().filter(move |c| shows(f, bd, col, c, bl)).map(move |c| (ci, c)))
            .collect();
        let (by, down) = self.sort;
        rows.sort_by(|x, y| {
            let o = sort_key(x, by).cmp(&sort_key(y, by));
            if down { o.reverse() } else { o }
        });
        let mut sort = self.sort;
        crate::theme::bars_beside(ui);
        egui::ScrollArea::horizontal().id_salt(("board_list", pane, b)).auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            // The bar of the rows takes its room beside them, so the headings leave it free too.
            let bar = ui.spacing().scroll.allocated_width();
            let places = places(ui.available_width() - bar);
            let wide = places.last().map_or(0.0, |(x, w)| x + w + size::GAP_M);
            let (head, _) = ui.allocate_exact_size(vec2(wide + bar, size::ROW), Sense::hover());
            ui.painter().rect_filled(head, 0.0, theme::BAR);
            for (k, ((name, _), at)) in COLUMNS.iter().zip(&places).enumerate() {
                let cell = place(head, *at);
                if k >= SORTED {
                    text(ui.painter(), cell, name, theme::TEXT_SECONDARY);
                    continue;
                }
                let on = sort.0 == k;
                let area = cell.expand2(vec2(size::GAP_S, 0.0));
                let mut heading = ui.new_child(UiBuilder::new().id_salt(("heading", k)).max_rect(area));
                let (_, resp) = theme::kit::hand_drawn_selected(&mut heading, area.size(), Sense::click(), name, on);
                let resp = resp.on_hover_text("Sort by this. Click again to turn it round");
                if resp.hovered() {
                    theme::look::choice(ui.painter(), resp.rect, theme::look::State::Hover);
                }
                theme::focus_ring(ui, &resp);
                let end = text(ui.painter(), cell, name, if on { theme::TEXT } else { theme::TEXT_SECONDARY }).right();
                if on {
                    let arrow = pos2(end + size::GAP_S + size::BADGE / 2.0, cell.center().y);
                    theme::glyph_sized(ui.painter(), if sort.1 { "down" } else { "up" }, arrow, theme::TEXT, size::BADGE);
                }
                if resp.clicked() {
                    sort = (k, on && !sort.1);
                }
            }
            let area = egui::ScrollArea::vertical().id_salt("rows").max_width(wide + bar).auto_shrink([false, false]);
            area.show_rows(ui, size::ROW, rows.len(), |ui, seen| {
                for (ci, c) in &rows[seen] {
                    let col = &bd.columns[*ci];
                    let picked = self.pb == b && self.picked.contains(&c.id);
                    let (r, resp) = theme::kit::hand_drawn_selected(ui, vec2(wide, size::ROW), Sense::click(), &c.title, picked);
                    theme::look::row(ui.painter(), r, theme::look::State::of(&resp, picked));
                    theme::focus_ring(ui, &resp);
                    list_row(ui, r, &places, bd, col, c, &f.today);
                    if resp.clicked() {
                        let order = rows.iter().map(|r| r.1.id).collect();
                        acts.push(Act::Pick(b, c.id, ui.input(|i| i.modifiers), order));
                    }
                    if resp.secondary_clicked() {
                        acts.push(Act::PickIfNot(b, c.id));
                    }
                    let one = card::alone(self.pb == b, &self.picked, c.id);
                    crate::ui::menu::right_click(&resp, |ui| card_menu(ui, &self.doc.boards, b, one, acts));
                }
            });
        });
        self.sort = sort;
    }

    pub(super) fn archive_view(&mut self, ui: &mut egui::Ui, b: usize, pane: usize, f: &Flt, acts: &mut Vec<Act>) {
        let bd = &self.doc.boards[b];
        let (rows, hidden) = archived_rows(f, bd);
        if rows.is_empty() {
            let (title, body) = if hidden > 0 {
                ("No match", "No archived card matches the search and filters.")
            } else {
                ("No archived cards", "Right-click a card to archive it.")
            };
            theme::empty_note(ui, "archive", title, body);
            return;
        }
        egui::ScrollArea::vertical().id_salt(("board_arch", pane, b)).auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new(("board_arch_grid", pane, b)).striped(true).spacing(vec2(size::GAP_L, size::GAP_S)).show(ui, |ui| {
                for (col, c) in rows {
                    ui.label(egui::RichText::new(key(bd, c.id)).color(theme::TEXT_MUTED));
                    kind_badge(ui, bd, c);
                    ui.label(&c.title);
                    ui.label(egui::RichText::new(&col.name).color(theme::TEXT_SECONDARY));
                    if theme::btn(ui, "Restore").clicked() {
                        acts.push(Act::PickIfNot(b, c.id));
                        acts.push(Act::Each(Edit::Archive(false)));
                    }
                    if theme::btn_any(ui, egui::RichText::new("Delete").color(theme::DANGER)).clicked() {
                        acts.push(Act::PickIfNot(b, c.id));
                        acts.push(Act::Cmd(actions::DELETE.id));
                    }
                    ui.end_row();
                }
            });
        });
    }
}

fn place(row: Rect, (x, w): (f32, f32)) -> Rect {
    Rect::from_min_size(pos2(row.left() + x, row.top()), vec2(w, row.height()))
}

/// `words` in `cell`, cut to its width; gives where they stand.
fn text(p: &egui::Painter, cell: Rect, words: &str, ink: Color32) -> Rect {
    let font = FontId::proportional(theme::text::BODY);
    let shown = theme::elide(p, words, &font, cell.width(), false);
    p.text(cell.left_center(), Align2::LEFT_CENTER, shown, font, ink)
}

/// `text` after a mark `mark` wide.
fn text_after(p: &egui::Painter, cell: Rect, mark: f32, words: &str, ink: Color32) {
    text(p, Rect::from_min_max(pos2(cell.left() + mark + size::GAP_S, cell.top()), cell.max), words, ink);
}

fn list_row(ui: &mut egui::Ui, r: Rect, places: &[(f32, f32)], bd: &Bd, col: &Column, c: &Card, today: &str) {
    let cell = |k: usize| place(r, places[k]);
    let done = col.state >= 3;
    // The square a mark is drawn in, at the start of its cell.
    let mark = |k: usize, side: f32| {
        let at = cell(k).left_center();
        Rect::from_min_size(pos2(at.x, at.y - side / 2.0), vec2(side, side))
    };
    let p = ui.painter();
    text(p, cell(0), &key(bd, c.id), theme::TEXT_MUTED);
    if c.icon.is_empty() {
        paint_kind(p, mark(1, size::ICON), c.kind);
    } else {
        marks::paint_icon(p, mark(1, size::ICON), &c.icon, theme::TEXT_SECONDARY);
    }
    text_after(p, cell(1), size::ICON, &bd.kind_name(c.kind), theme::TEXT_SECONDARY);
    let title = if c.title.is_empty() { "Untitled" } else { &c.title };
    let at = text(p, cell(TITLE), title, if done { theme::TEXT_MUTED } else { theme::TEXT });
    if done {
        p.hline(at.x_range(), at.center().y, Stroke::new(1.0, theme::TEXT_MUTED));
    }
    bars::dot(p, mark(3, size::GAP_M), col.color);
    text_after(p, cell(3), size::GAP_M, &col.name, theme::TEXT);
    paint_prio(p, mark(4, 14.0), c.priority);
    text_after(p, cell(4), 14.0, &bd.prio_name(c.priority), theme::TEXT);
    if !c.who.is_empty() {
        paint_avatar(p, mark(5, AVATAR).center(), &c.who);
        text_after(p, cell(5), AVATAR, &c.who, theme::TEXT);
    }
    if c.points > 0 {
        text(p, cell(6), &c.points.to_string(), theme::TEXT);
    }
    text(p, cell(7), &short_date(&c.start, today), theme::TEXT_MUTED);
    text(p, cell(8), &short_date(&c.due, today), due_ink(&c.due, today, done));
    let mut labels = cell(9);
    for (name, colour) in c.labels.iter().filter_map(|l| bd.labels.get(*l)) {
        if labels.width() <= size::GAP_M {
            break;
        }
        labels.min.x = text(p, labels, name, rgb(*colour)).right() + size::GAP_S;
    }
    text(p, cell(11), &roadmap::waits_for(bd, c.id).unwrap_or_default(), theme::DANGER);
    if !c.checks.is_empty() {
        let part = c.checks.iter().filter(|k| k.0).count() as f32 / c.checks.len() as f32;
        let at = Rect::from_center_size(cell(10).center(), vec2(cell(10).width(), PROGRESS_H));
        // A child of its own, so that the row's cursor stays at the end of the row.
        let mut bar = ui.new_child(UiBuilder::new().max_rect(at).layout(Layout::left_to_right(egui::Align::Center)));
        bar.add(theme::look::progress(part).desired_width(at.width()).desired_height(PROGRESS_H));
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/board/tabs/board/list/tests.rs"]
mod tests;
