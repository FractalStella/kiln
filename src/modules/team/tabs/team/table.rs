//! The people as a table across the work area: who they are, what they are doing and their last commit.
use super::{
    TeamTab, free,
    person::{is_card, late, work_of},
};
use crate::team::Member;
use crate::theme::{self, size, text};
use crate::ui::avatar;
use eframe::egui::{self, FontId, Pos2, Sense, pos2, vec2};

pub(super) const AVATAR_SMALL: f32 = size::ICON + size::GAP_S;
pub(super) const AVATAR_LARGE: f32 = size::TOOL_BUTTON + size::GAP_L * 2.0;
const AVATAR_ROW: f32 = size::ROW_TALL - size::GAP_S;
/// Two lines of text and the air around them.
const ROW_H: f32 = size::ROW_TALL + size::GAP_M;
/// Half the distance between the middles of a row's two lines.
const HALF_LINE: f32 = 8.0;
/// The last column, a count of cards.
const COUNT_W: f32 = 70.0;
/// Under this width the table has no room for a third column of words.
const NARROW: f32 = 560.0;

/// Where each column starts and how wide it is in a row `w` wide: the person, the columns of words, the count. With
/// `dated` (a project, so there are cards) there is a Today column, and a narrow row keeps it before the last commit.
pub(super) fn columns(w: f32, dated: bool) -> Vec<(f32, f32)> {
    let count = COUNT_W.min(w.max(0.0));
    let rest = (w - count).max(0.0);
    let shares: &[f32] = match (dated, w < NARROW) {
        (true, false) => &[0.27, 0.3, 0.18, 0.25],
        (true, true) => &[0.36, 0.42, 0.22],
        (false, false) => &[0.3, 0.37, 0.33],
        (false, true) => &[0.42, 0.58],
    };
    let mut at = 0.0;
    let mut out: Vec<(f32, f32)> = shares
        .iter()
        .map(|s| {
            let column = (at, rest * s);
            at += column.1;
            column
        })
        .collect();
    out.push((rest, count));
    out
}

/// One line of text from `at` (its left middle), cut to `width`.
pub(super) fn line(p: &egui::Painter, at: Pos2, width: f32, words: &str, size: f32, ink: egui::Color32) {
    let first = words.lines().next().unwrap_or("");
    let mut job = egui::text::LayoutJob::simple_singleline(first.to_owned(), FontId::proportional(size), ink);
    job.wrap = egui::text::TextWrapping::truncate_at_width((width - size::GAP_M).max(0.0));
    let shown = p.layout_job(job);
    p.galley(pos2(at.x, at.y - shown.size().y / 2.0), shown, ink);
}

/// One column of a row after the person.
enum Cell {
    /// An upper and a lower line, and the lower one's colour.
    Words(String, String, egui::Color32),
    /// Whether no card of theirs is dated today; None while the cards are being read.
    Today(Option<bool>),
}

impl TeamTab {
    /// The columns after the person in their order, and the count.
    fn cells(&self, m: &Member, now: i64) -> (Vec<Cell>, String) {
        if self.work.folder.is_none() {
            let said = vec![
                Cell::Words(m.email.clone(), m.github.clone(), theme::TEXT_MUTED),
                Cell::Words(m.notes.clone(), String::new(), theme::TEXT_MUTED),
            ];
            return (said, String::new());
        }
        let (cards, commits) = work_of(&self.work.data, m);
        let doing = cards.iter().find(|t| t.state == 2).or_else(|| cards.first()).map_or_else(
            || Cell::Words(String::new(), String::new(), theme::TEXT_MUTED),
            |t| {
                let (due, ink) = if let Some(late) = late(t) {
                    (late, theme::DANGER)
                } else if t.due.is_empty() {
                    (t.column.clone(), theme::TEXT_MUTED)
                } else {
                    (format!("Due {}", crate::ui::date::short(&t.due, &crate::ui::date::today())), theme::TEXT_MUTED)
                };
                Cell::Words(t.title.clone(), due, ink)
            },
        );
        let today = self.cards_read().then(|| free::is_free(&free::busy(&cards), free::today()));
        let (summary, ago) = commits.first().map_or_else(Default::default, |c| (c.summary.clone(), crate::util::time::ago(c.at, now)));
        let count = crate::util::text::pl(format!("{} card(s)", cards.len()));
        (vec![doing, Cell::Today(today), Cell::Words(summary, ago, theme::TEXT_MUTED)], count)
    }

    pub(super) fn table(&mut self, ui: &mut egui::Ui) {
        if let (Some(why), Some(file)) = (&self.blocked, &self.from) {
            let area = ui.available_rect_before_wrap();
            let say = format!(
                "Repair {}, or restore an older version of it. Nothing can be changed here until then, so nothing in it is lost.",
                file.display()
            );
            theme::state_card(ui, area, theme::StateKind::Error, "", "The team list could not be read", &say, &[], "", why);
            return;
        }
        if self.team.members.is_empty() && self.draft.is_none() {
            let area = ui.available_rect_before_wrap();
            let say = "Add yourself and your teammates so cards, commits and files show whose work they are.";
            // Said with the people icon: the plain empty state draws an inbox.
            let kind = theme::StateKind::EmptyPart;
            let buttons = ["Set yourself up in Settings"];
            if theme::state_card(ui, area, kind, "team", "Nobody here yet", say, &buttons, "", "").is_some() {
                crate::modules::settings::open(crate::modules::settings::Page::Computer);
            }
            return;
        }
        let dated = self.work.folder.is_some();
        let heads: &[&str] = if dated { &["Doing now", "Today", "Last commit"] } else { &["E-mail and GitHub", "Notes"] };
        let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), size::ROW), Sense::hover());
        let cols = columns(head.width() - size::INSET * 2.0, dated);
        let left = head.left() + size::INSET;
        let words = cols.len() - 2;
        let count_head = if dated { "Cards" } else { "" };
        let titles = std::iter::once("Person").chain(heads.iter().copied().take(words)).chain([count_head]);
        for ((x, w), title) in cols.iter().zip(titles) {
            line(ui.painter(), pos2(left + x, head.center().y), *w, title, text::SMALL, theme::TEXT_MUTED);
        }
        let now = crate::util::time::unix_now();
        let mut chosen = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            // The one being added always shows: the search is for those who are in the list.
            let drafted_at = self.team.members.len();
            let rows = self.team.members.iter().chain(self.draft.as_ref()).enumerate();
            let rows: Vec<_> = rows.filter(|(k, m)| *k == drafted_at || self.found(m)).collect();
            if rows.is_empty() {
                ui.add_space(size::GAP_M);
                ui.vertical_centered(|ui| ui.label(egui::RichText::new("Nobody by that name").color(theme::TEXT_MUTED)));
            }
            for (k, m) in rows {
                let drafted = k == drafted_at;
                let selected = if self.draft.is_some() { drafted } else { k == self.sel };
                let name = if m.name.trim().is_empty() { "New person" } else { m.name.as_str() };
                let at = vec2(ui.available_width(), ROW_H);
                let (r, resp) = theme::kit::hand_drawn_selected(ui, at, Sense::click(), name, selected);
                if resp.clicked() && !drafted {
                    chosen = Some(k);
                }
                if !ui.is_rect_visible(r) {
                    continue;
                }
                let p = ui.painter();
                theme::look::row(p, r, theme::look::State::row(selected, resp.hovered()));
                let (mid, up, down) = (r.center().y, r.center().y - HALF_LINE, r.center().y + HALF_LINE);
                let (x, w) = (left + cols[0].0, cols[0].1);
                avatar::paint(p, pos2(x + AVATAR_ROW / 2.0, mid), AVATAR_ROW, &m.name, m.colour);
                let text_x = x + AVATAR_ROW + size::GAP_M;
                let room = w - AVATAR_ROW - size::GAP_M;
                let you = self.me_at() == Some(k);
                let under: Vec<&str> = [m.role.as_str(), if you { "you" } else { "" }].into_iter().filter(|s| !s.is_empty()).collect();
                line(p, pos2(text_x, up), room, name, text::BODY, theme::TEXT);
                line(p, pos2(text_x, down), room, &under.join(", "), text::SMALL, theme::TEXT_MUTED);
                let (said, count) = self.cells(m, now);
                for ((x, w), cell) in cols[1..=words].iter().zip(&said) {
                    match cell {
                        Cell::Words(top, bottom, ink) => {
                            line(p, pos2(left + x, up), *w, top, text::BODY, theme::TEXT);
                            line(p, pos2(left + x, down), *w, bottom, text::SMALL, *ink);
                        }
                        Cell::Today(Some(free)) => {
                            let (ink, words) = if *free { (theme::SUCCESS, "Free today") } else { (theme::TEXT_MUTED, "Not free today") };
                            p.circle_filled(pos2(left + x + size::GAP_S, mid), size::GAP_S, ink);
                            let at = pos2(left + x + size::GAP_S * 2.0 + size::GAP_M, mid);
                            line(p, at, *w - size::GAP_S * 2.0 - size::GAP_M, words, text::BODY, theme::TEXT);
                        }
                        Cell::Today(None) => {}
                    }
                }
                let (x, w) = cols[cols.len() - 1];
                line(p, pos2(left + x, mid), w, &count, text::BODY, theme::TEXT_SECONDARY);
            }
        });
        if let Some(k) = chosen {
            self.choose(k);
        }
    }

    pub(super) fn status_bar(&self, ui: &mut egui::Ui) {
        let linked = self.team.members.iter().filter(|m| !m.github.trim().is_empty()).count();
        theme::status_bar(
            ui,
            "team",
            |ui| {
                theme::fact(ui, "github", format!("{linked} linked to GitHub"));
                if !self.error.is_empty() {
                    theme::fact_ink(ui, "error", &self.error, theme::DANGER);
                }
            },
            |ui| {
                if self.work.folder.is_some() {
                    let open = self.work.data.tasks.iter().filter(|t| is_card(t)).count();
                    theme::fact(ui, "cards", crate::util::text::pl(format!("{open} open card(s)")));
                }
            },
        );
    }
}
