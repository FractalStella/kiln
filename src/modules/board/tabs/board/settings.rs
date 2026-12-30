//! Board settings: its name, labels, columns, types and priorities.
use super::*;

const NO_LIMIT: &str = "no limit";

impl Board {
    pub(super) fn settings_window(&mut self, ctx: &egui::Context) {
        let Some(k) = self.settings.filter(|k| *k < self.doc.boards.len()) else {
            self.settings = None;
            return;
        };
        // Asked in the settings' place, so there is never one question over another.
        if self.confirm_del == Some(k) {
            let board = &self.doc.boards[k];
            let page = match board.share.id.as_str() {
                "" => "",
                id if self.shares.follows(id) => " Its public page goes too, and its link stops working.",
                _ => " Its public page stays: it was shared from another file or computer.",
            };
            let question = format!("Delete the board “{}” and its cards?{page}", board.name);
            match dialog::confirm(ctx, "Delete board", question, "Delete") {
                Answer::Waiting => {}
                Answer::Main => {
                    self.delete_board(k);
                    self.settings = None;
                    self.confirm_del = None;
                }
                _ => self.confirm_del = None,
            }
            return;
        }
        let mut del_label = None;
        let n_boards = self.doc.boards.len();
        // No main button: Enter in a field ends that field, not the settings. Every change is kept at once.
        let form = Dialog::new("Board settings").cancel("Done").width(SETTINGS_W);
        let answer = form.show(ctx, |ui, buttons| {
            if n_boards > 1 {
                buttons.other("Delete board…", "Delete this board and its cards");
            }
            let bd = &mut self.doc.boards[k];
            egui::Grid::new("board_settings").num_columns(2).spacing(vec2(10.0, 8.0)).show(ui, |ui| {
                ui.label("Name");
                ui.add(crate::theme::kit::TextEdit::singleline(&mut bd.name).desired_width(220.0));
                ui.end_row();
                ui.label("Key");
                ui.horizontal(|ui| {
                    let mut kk = bd.key.clone();
                    if ui.add(crate::theme::kit::TextEdit::singleline(&mut kk).desired_width(70.0)).changed() {
                        bd.key = kk.chars().filter(|c| c.is_ascii_alphanumeric()).take(cards::KEY_MOST).collect::<String>().to_uppercase();
                        if bd.key.is_empty() {
                            bd.key = "K".into();
                        }
                    }
                    ui.label(egui::RichText::new(format!("cards read {}-1, {}-2 …", bd.key, bd.key)).small().color(theme::TEXT_MUTED));
                });
                ui.end_row();
                ui.label("Icon");
                fields::board_icon(ui, bd);
                ui.end_row();
                ui.label("Colour");
                colour::choice(ui, &PALETTE, &mut bd.color);
                ui.end_row();
                if !bd.link.is_empty() {
                    ui.label("Live file");
                    ui.add_sized(
                        vec2(220.0, 0.0),
                        egui::Label::new(egui::RichText::new(bd.link.as_str()).small().color(theme::TEXT_MUTED)).wrap(),
                    );
                    ui.end_row();
                }
            });
            ui.separator();
            ui.label(
                egui::RichText::new("Labels")
                    .font(egui::FontId::new(crate::theme::text::SMALL, theme::semibold()))
                    .color(theme::TEXT_MUTED),
            );
            for (n, (name, col)) in bd.labels.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    crate::ui::colour::button(ui, col).on_hover_text("Pick any colour");
                    ui.add(crate::theme::kit::TextEdit::singleline(name).desired_width(200.0));
                    if crate::theme::icon_btn(ui, "delete", "Delete this label from every card").clicked() {
                        del_label = Some(n);
                    }
                });
            }
            ui.horizontal(|ui| {
                let e = ui.add(
                    crate::theme::kit::TextEdit::singleline(&mut self.new_label).hint_text("New label, then Enter").desired_width(200.0),
                );
                if theme::submitted(ui, &e) {
                    let n = std::mem::take(&mut self.new_label);
                    Board::add_label(bd, &n);
                }
            });
            ui.separator();
            ui.label(
                egui::RichText::new("Columns")
                    .font(egui::FontId::new(crate::theme::text::SMALL, theme::semibold()))
                    .color(theme::TEXT_MUTED),
            );
            let mut col_op: Option<(usize, i8)> = None;
            egui::Grid::new("board_cols").num_columns(6).spacing(vec2(8.0, 4.0)).show(ui, |ui| {
                let n_cols = bd.columns.len();
                for (ci, col) in bd.columns.iter_mut().enumerate() {
                    // A fixed size: a grid squeezes a field that only asks for a width down to one letter.
                    let size = vec2(130.0, ui.spacing().interact_size.y);
                    ui.add_sized(size, crate::theme::kit::TextEdit::singleline(&mut col.name));
                    crate::theme::kit::ComboBox::from_id_salt(("bcolstate", ci))
                        .selected_text(STATES[(col.state as usize).min(4)])
                        .width(100.0)
                        .show_ui(ui, |ui| {
                            for (s, t) in STATES.iter().enumerate() {
                                crate::theme::kit::selectable_value(ui, &mut col.state, s as u8, *t);
                            }
                        });
                    ui.add(
                        crate::theme::kit::DragValue::new(&mut col.wip)
                            .range(0..=MOST_WIP)
                            .custom_formatter(|v, _| if v == 0.0 { NO_LIMIT.into() } else { crate::util::text::pl(format!("{v} card(s)")) })
                            .custom_parser(limit),
                    )
                    .on_hover_text("WIP limit: the most cards this column should hold (0 = no limit)");
                    crate::ui::colour::button(ui, &mut col.color).on_hover_text("Pick any colour");
                    ui.horizontal(|ui| {
                        if ci > 0 && crate::theme::icon_btn(ui, "left", "Move left").clicked() {
                            col_op = Some((ci, -1));
                        }
                        if ci + 1 < n_cols && crate::theme::icon_btn(ui, "right", "Move right").clicked() {
                            col_op = Some((ci, 1));
                        }
                    });
                    if n_cols > 1 && crate::theme::icon_btn(ui, "delete", "Delete column (cards move to its neighbour)").clicked() {
                        col_op = Some((ci, 0));
                    }
                    ui.end_row();
                }
            });
            if crate::theme::btn(ui, "Add column").clicked() {
                bd.columns.push(Column::default());
            }
            match col_op {
                Some((ci, 0)) => bd.remove_column(ci),
                Some((ci, d)) => {
                    let to = (ci as i64 + d as i64) as usize;
                    bd.columns.swap(ci, to);
                }
                None => {}
            }
            ui.separator();
            ui.label(
                egui::RichText::new("Types").font(egui::FontId::new(crate::theme::text::SMALL, theme::semibold())).color(theme::TEXT_MUTED),
            );
            for k in 0..KINDS.len() {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(15.0, 15.0), egui::Sense::hover());
                    paint_kind(ui.painter(), r, k as u8);
                    own_name(ui, &mut bd.kinds, k, KINDS[k].0);
                });
            }
            ui.separator();
            ui.label(
                egui::RichText::new("Priorities")
                    .font(egui::FontId::new(crate::theme::text::SMALL, theme::semibold()))
                    .color(theme::TEXT_MUTED),
            );
            for p in (0..PRIORITY.len()).rev() {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), egui::Sense::hover());
                    paint_prio(ui.painter(), r, p as u8);
                    own_name(ui, &mut bd.prios, p, PRIORITY[p]);
                });
            }
        });
        if let Some(l) = del_label {
            self.doc.boards[k].remove_label(l);
        }
        match answer {
            Answer::Waiting => {}
            Answer::Other(_) => self.confirm_del = Some(k),
            _ => self.settings = None,
        }
    }
}

/// The field of a board's own name for type or priority `k`, `usual` while it has none. The list grows only when one is
/// typed: drawing must not change the board, or it is unsaved and undo finds a new step each time.
fn own_name(ui: &mut egui::Ui, names: &mut Vec<String>, k: usize, usual: &str) {
    let mut name = names.get(k).cloned().unwrap_or_default();
    if ui.add(crate::theme::kit::TextEdit::singleline(&mut name).hint_text(usual).desired_width(200.0)).changed() {
        if names.len() <= k {
            names.resize(k + 1, String::new());
        }
        names[k] = name;
    }
}

/// Wide enough for a column's name, state, limit, colour and buttons on one line.
pub(super) const SETTINGS_W: f32 = 490.0;

/// The limit of a column as it is typed: "3", "1 card", "3 cards", or nothing for no limit.
fn limit(typed: &str) -> Option<f64> {
    let typed = typed.trim();
    if typed.is_empty() || typed == NO_LIMIT {
        return Some(0.0);
    }
    typed.trim_end_matches('s').trim_end_matches("card").trim_end().parse().ok()
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/board/tabs/board/settings/tests.rs"]
mod tests;
