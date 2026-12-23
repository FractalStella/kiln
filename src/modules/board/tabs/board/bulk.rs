//! The panel for several picked cards: one row for each thing that can be set on all of them.
use super::*;
use crate::theme::kit::prop_row;
use crate::theme::size;
use crate::ui::{date, menu};
use eframe::egui::{Atoms, RichText};

/// The estimates most teams count in.
const POINTS: [u32; 7] = [0, 1, 2, 3, 5, 8, 13];

/// What all `cards` have in common, None when they differ.
fn same<T: PartialEq>(cards: &[&Card], of: impl Fn(&Card) -> T) -> Option<T> {
    let mut all = cards.iter().map(|c| of(c));
    let first = all.next()?;
    all.all(|x| x == first).then_some(first)
}

fn points_name(points: u32) -> String {
    match points {
        0 => "None".to_string(),
        1 => "1 point".to_string(),
        n => crate::util::text::pl(format!("{n} point(s)")),
    }
}

impl Board {
    pub(super) fn bulk_panel(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let ids = self.picked_ids();
        egui::ScrollArea::vertical().id_salt("board_bulk").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = size::GAP_S;
            self.bulk_rows(ui, &ids, acts);
        });
    }

    fn bulk_rows(&self, ui: &mut egui::Ui, ids: &[u32], acts: &mut Vec<Act>) {
        let b = self.pb;
        let Some(bd) = self.doc.boards.get(b) else { return };
        let cards: Vec<&Card> = ids.iter().filter_map(|id| card(bd, *id)).collect();
        let n = cards.len();
        card::ends(
            ui,
            size::ROW,
            |ui| {
                if theme::icon_btn(ui, "close", "Let go of the cards (Esc)").clicked() {
                    acts.push(Act::Cmd("close"));
                }
            },
            |ui| {
                let font = egui::FontId::new(theme::text::HEADING, theme::semibold());
                ui.label(RichText::new(crate::util::text::pl(format!("{n} card(s)"))).font(font));
            },
        );
        prop_row(ui, "Status", "", |ui| {
            let columns: Vec<usize> = ids.iter().filter_map(|id| find(bd, *id)).map(|(ci, _)| ci).collect();
            let now = columns.first().copied().filter(|first| columns.iter().all(|c| c == first));
            if let Some(col) = fields::status(ui, bd, now) {
                acts.push(Act::Status(col));
            }
        });
        prop_row(ui, "Owner", "", |ui| {
            let now = same(&cards, |c| c.who.clone());
            if let Some(who) = fields::owner(ui, &fields::owners(bd), now.as_deref(), "Nobody", "Use") {
                acts.push(Act::Each(Edit::Who(who)));
            }
        });
        prop_row(ui, "Priority", "", |ui| {
            if let Some(p) = fields::priority(ui, &bd.prio_names(), same(&cards, |c| c.priority)) {
                acts.push(Act::Each(Edit::Prio(p)));
            }
        });
        prop_row(ui, "Due", "", |ui| {
            let now = same(&cards, |c| c.due.clone());
            let empty = if now.is_some() { "No date" } else { "Several" };
            let mut due = now.unwrap_or_default();
            if date::field(ui, &mut due, empty).changed() {
                acts.push(Act::Each(Edit::Due(due)));
            }
        });
        prop_row(ui, "Estimate", "", |ui| {
            let now = same(&cards, |c| c.points);
            menu::drop_down(ui, Atoms::new(now.map_or("Several".to_string(), points_name)), |ui| {
                for p in POINTS {
                    if menu::choice(ui, now == Some(p), &points_name(p)).clicked() {
                        acts.push(Act::Each(Edit::Points(p)));
                        ui.close();
                    }
                }
            });
        });
        prop_row(ui, "Type", "", |ui| {
            if let Some(k) = fields::kind(ui, &bd.kind_names(), same(&cards, |c| c.kind)) {
                acts.push(Act::Each(Edit::Kind(k)));
            }
        });
        prop_row(ui, "Part of", "", |ui| {
            if let Some(p) = fields::parent(ui, &fields::parents(bd, ids), same(&cards, |c| c.parent)) {
                acts.push(Act::Each(Edit::Parent(p)));
            }
        });
        theme::section(ui, "Labels");
        for (k, (name, _)) in bd.labels.iter().enumerate() {
            let have = cards.iter().filter(|c| c.labels.contains(&k)).count();
            let some = have > 0 && have < n;
            let words = if some { format!("{name} (on {have})") } else { name.clone() };
            let mut on = have == n;
            if ui.add(theme::kit::Checkbox::new(&mut on, words).indeterminate(some)).changed() {
                acts.push(Act::Each(Edit::Label(k, have != n)));
            }
        }
        if self.doc.boards.len() > 1 {
            theme::section(ui, "Move to board");
            for (k, o) in self.doc.boards.iter().enumerate().filter(|(k, _)| *k != b) {
                let colour = o.color;
                let face = (marks::atom(move |p, r| bars::dot(p, r, colour)), o.name.as_str());
                if ui.add(theme::kit::Button::new(face)).clicked() {
                    acts.push(Act::Move { b, ids: ids.to_vec(), to: k, col: 0, before: None, lane: None });
                }
            }
        }
        ui.add_space(size::GAP_M);
        ui.horizontal_wrapped(|ui| {
            if theme::btn(ui, "Duplicate").clicked() {
                acts.push(Act::Cmd(actions::DUPLICATE.id));
            }
            if theme::btn(ui, "Archive").clicked() {
                acts.push(Act::Each(Edit::Archive(true)));
            }
            if theme::btn(ui, &crate::util::text::pl(format!("Delete {n} card(s)"))).clicked() {
                acts.push(Act::Cmd(actions::DELETE.id));
            }
        });
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/board/tabs/board/bulk/tests.rs"]
mod tests;
