//! The filter: a small card under its button. Pinned it is a panel, so the board changes in view.
use super::*;
use crate::theme::size;
use eframe::egui::Ui;

/// Two chips beside each other.
const COLUMNS: usize = 2;

#[derive(Clone, PartialEq, Default)]
pub(super) struct Quick {
    pub overdue: bool,
    pub soon: bool,
    pub high: bool,
    pub blocked: bool,
    pub hide_done: bool,
    pub who: String,
    pub kinds: u8,
}
pub(super) struct Flt {
    pub text: String,
    pub q: Quick,
    pub today: String,
    pub soon: String,
}
pub(super) fn shows(f: &Flt, bd: &Bd, col: &Column, c: &Card, blocked: &HashSet<u32>) -> bool {
    !c.archived && matches(f, bd, col, c, blocked)
}
// The search and the filters alone, so the Archive can use them too.
fn matches(f: &Flt, bd: &Bd, col: &Column, c: &Card, blocked: &HashSet<u32>) -> bool {
    let t = &f.text;
    if !t.is_empty()
        && !(c.title.to_lowercase().contains(t)
            || c.who.to_lowercase().contains(t)
            || c.text.to_lowercase().contains(t)
            || key(bd, c.id).to_lowercase() == *t
            || label_text(bd, c).to_lowercase().contains(t))
    {
        return false;
    }
    let q = &f.q;
    let open = col.state < 3;
    let dated = crate::util::time::is_date(&c.due);
    !(q.overdue && !(open && dated && c.due < f.today)
        || q.soon && !(open && dated && c.due >= f.today && c.due <= f.soon)
        || q.high && c.priority < 3
        || q.blocked && !blocked.contains(&c.id)
        || q.hide_done && !open
        || !q.who.is_empty() && !c.who.eq_ignore_ascii_case(&q.who)
        || q.kinds != 0 && q.kinds & (1 << c.kind.min(7)) == 0)
}
// Archived cards the search and filters let through, and how many they hide.
pub(super) fn archived_rows<'a>(f: &Flt, bd: &'a Bd) -> (Vec<(&'a Column, &'a Card)>, usize) {
    let blocked = blocked_set(bd);
    let all: Vec<(&Column, &Card)> =
        bd.columns.iter().flat_map(|col| col.cards.iter().filter(|c| c.archived).map(move |c| (col, c))).collect();
    let n = all.len();
    let rows: Vec<_> = all.into_iter().filter(|(col, c)| matches(f, bd, col, c, &blocked)).collect();
    let hidden = n - rows.len();
    (rows, hidden)
}
// Why a column (or lane cell) shows nothing although it holds cards.
pub(super) fn hidden_note(f: &Flt, bd: &Bd, col: &Column, lane: Option<(u8, &str)>, blocked: &HashSet<u32>) -> Option<String> {
    let here = col.cards.iter().filter(|c| !c.archived && lane.is_none_or(|(g, v)| lane_val(c, g) == v));
    let (shown, hidden) = here.fold((0, 0), |(s, h), c| if shows(f, bd, col, c, blocked) { (s + 1, h) } else { (s, h + 1) });
    if shown > 0 || hidden == 0 {
        return None;
    }
    if lane.is_some() {
        return Some(format!("{hidden} hidden"));
    }
    let mine = crate::team::load().mine().is_some_and(|m| m.name.eq_ignore_ascii_case(&f.q.who));
    Some(if mine { format!("None of yours ({hidden} hidden)") } else { format!("{hidden} hidden by filters") })
}

/// How many tests are on.
pub(super) fn count(q: &Quick) -> usize {
    let tests = [q.overdue, q.soon, q.high, q.blocked, q.hide_done, !q.who.is_empty(), q.kinds != 0];
    tests.iter().filter(|on| **on).count()
}

/// Chips in two columns of one width: `chip` draws number `i`, as wide as it is told.
fn chips(ui: &mut Ui, n: usize, mut chip: impl FnMut(&mut Ui, usize, f32)) {
    let width = (ui.available_width() - size::GAP_S * (COLUMNS - 1) as f32) / COLUMNS as f32;
    for row in (0..n).step_by(COLUMNS) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = size::GAP_S;
            for i in row..(row + COLUMNS).min(n) {
                chip(ui, i, width);
            }
        });
    }
}

impl Board {
    /// The cards of board `b` that its view shows now.
    pub(super) fn showing(&self, b: usize) -> Vec<u32> {
        let f = &self.flt();
        let bd = &self.doc.boards[b];
        if self.view == View::Archive {
            return archived_rows(f, bd).0.into_iter().map(|(_, c)| c.id).collect();
        }
        let blocked = blocked_set(bd);
        let (start, weeks) = crate::ui::date::page(self.month);
        let month = ymd(start)..ymd(start + weeks * 7);
        let in_view = |col: &Column, c: &Card| match self.view {
            View::Board => !col.folded && !self.folded_lanes.contains(&columns::lane_key(b, self.group, &lane_val(c, self.group))),
            View::Calendar => calendar_days(&c.start, &c.due).iter().any(|day| month.contains(day)),
            View::List | View::Roadmap | View::Archive => true,
        };
        let cards = bd.columns.iter().flat_map(|col| col.cards.iter().map(move |c| (col, c)));
        cards.filter(|&(col, c)| shows(f, bd, col, c, &blocked) && in_view(col, c)).map(|(_, c)| c.id).collect()
    }

    pub(super) fn filter_rows(&mut self, ui: &mut Ui) {
        let Some(bd) = self.doc.boards.get(self.active) else { return };
        let q = &mut self.quick;
        ui.spacing_mut().item_spacing.y = size::GAP_S;
        theme::section(ui, "Show only");
        let mut tests = [
            (&mut q.overdue, "Overdue", "Its due date has passed and it is not done"),
            (&mut q.soon, "Due soon", "Due in the next 7 days"),
            (&mut q.high, "High and urgent", "Of high or urgent priority"),
            (&mut q.blocked, "Blocked", "Held up by a card that is not done"),
            (&mut q.hide_done, "Hide done cards", "Hides the cards in done columns"),
        ];
        chips(ui, tests.len(), |ui, i, width| {
            let (on, name, tip) = &mut tests[i];
            if ui.add(theme::kit::Button::new(*name).selected(**on).wide(width)).on_hover_text(*tip).clicked() {
                **on = !**on;
            }
        });
        theme::section(ui, "Owner");
        ui.spacing_mut().combo_width = ui.available_width();
        if let Some(who) = fields::owner(ui, &fields::owners(bd), Some(&q.who), "Anyone", "") {
            q.who = who;
        }
        theme::section(ui, "Type");
        let names = bd.kind_names();
        chips(ui, names.len(), |ui, i, width| {
            let bit = 1 << i;
            let face = (marks::atom(move |p, r| paint_kind(p, r, i as u8)), names[i].as_str());
            if ui.add(theme::kit::Button::new(face).selected(q.kinds & bit != 0).wide(width)).clicked() {
                q.kinds ^= bit;
            }
        });
        ui.add_space(size::GAP_S);
        let on = count(q) > 0;
        if theme::btn_if(ui, on, "Clear filters").on_disabled_hover_text("No filters are on").clicked() {
            *q = Quick::default();
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/board/tabs/board/filter/tests.rs"]
mod tests;
