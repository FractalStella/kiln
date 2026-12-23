//! The people as a table across the work area: who they are, what they are doing and their last commit.
use super::{TeamTab, person::work_of};
use crate::team::Member;
use crate::theme::{self, size, text};
use eframe::egui::{self, Align2, FontId, Pos2, Sense, pos2, vec2};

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

/// Up to two first letters of a name.
pub(super) fn initials(name: &str) -> String {
    name.split_whitespace().filter_map(|w| w.chars().next()).take(2).collect::<String>().to_uppercase()
}

/// Where each column starts and how wide it is in a row `w` wide: the person, one or two columns of words, the count.
pub(super) fn columns(w: f32) -> Vec<(f32, f32)> {
    let count = COUNT_W.min(w.max(0.0));
    let rest = (w - count).max(0.0);
    let shares: &[f32] = if w < NARROW { &[0.42, 0.58] } else { &[0.3, 0.37, 0.33] };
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

fn paint_avatar(p: &egui::Painter, at: Pos2, d: f32, name: &str, c: [u8; 3]) {
    p.circle_filled(at, d / 2.0, egui::Color32::from_rgb(c[0], c[1], c[2]));
    let size = if d >= AVATAR_LARGE { text::HEADING } else { text::SMALL };
    p.text(at, Align2::CENTER_CENTER, initials(name), FontId::new(size, theme::semibold()), theme::PAPER_TEXT);
}

pub(super) fn avatar(ui: &mut egui::Ui, d: f32, name: &str, colour: [u8; 3]) {
    let (r, _) = ui.allocate_exact_size(vec2(d, d), Sense::hover());
    paint_avatar(ui.painter(), r.center(), d, name, colour);
}

/// One line of text from `at` (its left middle), cut to `width`.
fn line(p: &egui::Painter, at: Pos2, width: f32, words: &str, size: f32, ink: egui::Color32) {
    let first = words.lines().next().unwrap_or("");
    let mut job = egui::text::LayoutJob::simple_singleline(first.to_owned(), FontId::proportional(size), ink);
    job.wrap = egui::text::TextWrapping::truncate_at_width((width - size::GAP_M).max(0.0));
    let shown = p.layout_job(job);
    p.galley(pos2(at.x, at.y - shown.size().y / 2.0), shown, ink);
}

/// What a row says after the person: its columns of words as (upper, lower) line, and the count.
type Cells = ([(String, String); 2], String);

impl TeamTab {
    fn cells(&self, m: &Member, now: i64) -> Cells {
        if self.work.folder.is_none() {
            return ([(m.email.clone(), m.github.clone()), (m.notes.clone(), String::new())], String::new());
        }
        let (cards, commits) = work_of(&self.work.data, m);
        let doing = cards.iter().find(|t| t.state == 2).or_else(|| cards.first()).map_or_else(Default::default, |t| {
            let due = if t.due.is_empty() { t.column.clone() } else { format!("Due {}", t.due) };
            (t.title.clone(), due)
        });
        let last = commits.first().map_or_else(Default::default, |c| (c.summary.clone(), crate::util::time::ago(c.at, now)));
        let count = crate::util::text::pl(format!("{} card(s)", cards.len()));
        ([doing, last], count)
    }

    pub(super) fn table(&mut self, ui: &mut egui::Ui) {
        if self.team.members.is_empty() && self.draft.is_none() {
            theme::empty_note(
                ui,
                "team",
                "Nobody here yet",
                "Add yourself and your teammates so cards, commits and files show whose work they are.",
            );
            ui.vertical_centered(|ui| {
                if theme::btn(ui, "Set yourself up in Settings").clicked() {
                    crate::modules::mailbox::send(crate::modules::settings::ShowThisComputer);
                    crate::modules::request_tab("customize");
                }
            });
            return;
        }
        let heads = if self.work.folder.is_some() { ["Doing now", "Last commit", "Cards"] } else { ["E-mail and GitHub", "Notes", ""] };
        let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), size::ROW), Sense::hover());
        let cols = columns(head.width() - size::INSET * 2.0);
        let left = head.left() + size::INSET;
        let words = cols.len() - 2;
        let titles = std::iter::once("Person").chain(heads[..words].iter().copied()).chain([heads[2]]);
        for ((x, w), title) in cols.iter().zip(titles) {
            line(ui.painter(), pos2(left + x, head.center().y), *w, title, text::SMALL, theme::TEXT_MUTED);
        }
        let now = crate::util::time::unix_now();
        let mut chosen = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let rows = self.team.members.iter().chain(self.draft.as_ref()).enumerate();
            for (k, m) in rows {
                let drafted = k == self.team.members.len();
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
                paint_avatar(p, pos2(x + AVATAR_ROW / 2.0, mid), AVATAR_ROW, &m.name, m.colour);
                let text_x = x + AVATAR_ROW + size::GAP_M;
                let room = w - AVATAR_ROW - size::GAP_M;
                let you = !m.name.trim().is_empty() && m.name == self.team.me;
                let under: Vec<&str> = [m.role.as_str(), if you { "you" } else { "" }].into_iter().filter(|s| !s.is_empty()).collect();
                line(p, pos2(text_x, up), room, name, text::BODY, theme::TEXT);
                line(p, pos2(text_x, down), room, &under.join(", "), text::SMALL, theme::TEXT_MUTED);
                let (said, count) = self.cells(m, now);
                for ((x, w), (top, bottom)) in cols[1..=words].iter().zip(&said) {
                    line(p, pos2(left + x, up), *w, top, text::BODY, theme::TEXT);
                    line(p, pos2(left + x, down), *w, bottom, text::SMALL, theme::TEXT_MUTED);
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
                    theme::fact(ui, "cards", crate::util::text::pl(format!("{} open card(s)", self.work.data.tasks.len())));
                }
            },
        );
    }
}
