//! The Sets panel: what the grid shows, what the font covers (character sets, extra characters, ligatures) and the
//! accented letters that can be built.
use super::grid::Show;
use super::*;
use crate::ui::tree_list::{Part, Row};
use theme::size;

/// Half the width of the dot that stands for a mark.
pub(super) const DOT_R: f32 = 3.5;

/// One row that picks what the grid shows. A mark has its `dot`.
fn pick(ui: &mut egui::Ui, name: &str, dot: Option<Color32>, count: usize, on: bool) -> bool {
    let row = Row::new(egui::Id::unique(("font_show", name)), name).selected(on);
    let shown = row.show(ui, |ui, part| match (part, dot) {
        (Part::Picture, Some(ink)) => {
            let (at, _) = ui.allocate_exact_size(egui::Vec2::splat(size::ICON), Sense::hover());
            ui.painter().circle_filled(at.center(), DOT_R, ink);
        }
        (Part::Marks, _) => {
            ui.label(egui::RichText::new(count.to_string()).small().color(theme::TEXT_MUTED));
        }
        _ => {}
    });
    shown.row.clicked()
}

impl FontTab {
    pub(super) fn sets_panel(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().id_salt("font_sets").auto_shrink([false, false]).show(ui, |ui| {
            self.show_rows(ui);
            self.cover_rows(ui);
            self.ligature_rows(ui);
            self.accent_rows(ui);
        });
    }

    fn show_rows(&mut self, ui: &mut egui::Ui) {
        if pick(ui, "All", None, self.list.len(), self.show == Show::All) {
            self.show = Show::All;
        }
        let mut chosen = None;
        for (name, chars) in &self.sections {
            let on = matches!(&self.show, Show::Set(n) if n == name);
            if pick(ui, name, None, chars.len(), on) {
                chosen = Some(Show::Set(name.clone()));
            }
        }
        if let Some(s) = chosen {
            self.show = s;
        }
        theme::section(ui, "Marked");
        for mark in marks::Mark::ALL {
            let count = self.list.iter().filter(|c| self.mark(**c) == Some(mark)).count();
            if pick(ui, mark.name(), Some(mark.ink()), count, self.show == Show::Marked(mark)) {
                self.show = Show::Marked(mark);
            }
        }
        let empty = self.list.len() - self.drawn(&self.list);
        if pick(ui, "Empty", Some(theme::TEXT_MUTED.gamma_multiply(0.6)), empty, self.show == Show::Missing) {
            self.show = Show::Missing;
        }
    }

    fn cover_rows(&mut self, ui: &mut egui::Ui) {
        theme::section(ui, "Character sets");
        let mut bulk: Option<(&str, bool)> = None;
        let mut groups: Vec<&str> = vec![];
        for s in chars::SETS {
            if !groups.contains(&s.group) {
                groups.push(s.group);
            }
        }
        for (gi, group) in groups.iter().enumerate() {
            let in_group: Vec<&chars::Set> = chars::SETS.iter().filter(|x| x.group == *group).collect();
            let on = in_group.iter().filter(|x| self.doc.sets.iter().any(|y| y == x.id)).count();
            let fold = theme::kit::Fold::new(format!("{group}  {on}/{}", in_group.len()));
            fold.id_salt(("font_group", gi)).default_open(gi == 0).plain().show(ui, |ui| {
                ui.horizontal(|ui| {
                    if theme::small(ui, "Tick all").clicked() {
                        bulk = Some((group, true));
                    }
                    if theme::small(ui, "None").clicked() {
                        bulk = Some((group, false));
                    }
                });
                for s in &in_group {
                    let mut on = self.doc.sets.iter().any(|x| x == s.id);
                    let label = format!("{}  {}", s.short(), s.chars.chars().count());
                    if theme::kit::checkbox(ui, &mut on, label).on_hover_text(format!("{}\n{}", s.name, s.chars)).changed() {
                        if on {
                            self.doc.sets.push(s.id.to_string());
                        } else {
                            self.doc.sets.retain(|x| x != s.id);
                        }
                    }
                }
            });
        }
        if let Some((g, on)) = bulk {
            for s in chars::SETS.iter().filter(|s| s.group == g) {
                self.doc.sets.retain(|x| x != s.id);
                if on {
                    self.doc.sets.push(s.id.to_string());
                }
            }
        }
        ui.add_space(size::GAP_S);
        ui.label(egui::RichText::new("Extra characters").color(theme::TEXT_SECONDARY));
        ui.add(theme::kit::TextEdit::singleline(&mut self.doc.custom).hint_text("Type or paste any others").desired_width(f32::INFINITY))
            .on_hover_text("Anything not covered above: other alphabets, more emoji, game icons mapped to a character");
    }

    fn ligature_rows(&mut self, ui: &mut egui::Ui) {
        theme::section(ui, "Ligatures");
        ui.horizontal_wrapped(|ui| {
            let r = ui.add(theme::kit::TextEdit::singleline(&mut self.lig_new).hint_text("fi").desired_width(56.0));
            let enter = theme::submitted(ui, &r);
            let tip = "Letters that become one drawing when typed together, like fi or ->";
            if theme::btn(ui, "Add").on_hover_text(tip).clicked() || enter {
                let t = std::mem::take(&mut self.lig_new);
                if !t.trim().is_empty() {
                    self.add_lig(&t);
                }
            }
            if theme::btn(ui, "Common").on_hover_text("Add ff, fi, fl, ffi and ffl").clicked() {
                let keep = self.sel;
                for t in ["ff", "fi", "fl", "ffi", "ffl"] {
                    self.add_lig(t);
                }
                self.sel = keep;
            }
        });
        let mut drop = None;
        ui.horizontal_wrapped(|ui| {
            for (i, l) in self.doc.ligs.iter().enumerate() {
                let done = self.masks.contains_key(&l.cp);
                let text = egui::RichText::new(&l.seq).color(if done { theme::TEXT } else { theme::TEXT_MUTED });
                if theme::kit::selectable_label(ui, self.sel == l.cp, text)
                    .on_hover_text(if done { "Drawn. Click to edit" } else { "Not drawn yet. Click to draw it" })
                    .clicked()
                {
                    self.sel = l.cp;
                    self.view = View::Draw;
                }
                if theme::icon_btn(ui, "delete", "Remove this ligature and its drawing").clicked() {
                    drop = Some(i);
                }
                ui.add_space(size::GAP_S);
            }
        });
        if let Some(i) = drop {
            let l = self.doc.ligs.remove(i);
            self.doc.forget(l.cp);
            if self.masks.contains_key(&l.cp) {
                self.checkpoint(&[l.cp]);
                self.set_mask(l.cp, None);
            }
        }
    }

    fn accent_rows(&mut self, ui: &mut egui::Ui) {
        let accented = self.list.iter().filter(|c| !self.masks.contains_key(c) && chars::decompose(**c).is_some()).count();
        if accented == 0 {
            return;
        }
        theme::section(ui, "Accents");
        let n = self.buildable();
        if n == 0 {
            let how = "With Accent marks on, é, ñ and ü are built from your letters.";
            ui.label(egui::RichText::new(how).small().color(theme::TEXT_MUTED));
        } else if theme::btn(ui, &crate::util::text::pl(format!("Build {n} accented letter(s)")))
            .on_hover_text("Puts accented letters together from the letters and marks you drew")
            .clicked()
        {
            self.todo.push("accents");
        }
    }
}
