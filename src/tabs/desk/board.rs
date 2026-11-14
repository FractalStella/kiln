//! Board: columns of task cards. Drag cards between columns, give them labels, a due date, an owner and a checklist; a list view
//! sorts and filters everything; export as CSV.
use crate::{tabs::{fd, office::{csv::write_csv, md}, Tab, TabCtx}, theme};
use eframe::egui::{self, vec2, Color32, Rect};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)] #[serde(default)]
struct Card { title: String, text: String, labels: Vec<usize>, due: String, who: String, /** 0 low, 1 normal, 2 high */ priority: u8, checks: Vec<(bool, String)> }
#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)] #[serde(default)]
struct Column { name: String, cards: Vec<Card> }
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)] #[serde(default)]
struct Doc { columns: Vec<Column>, labels: Vec<(String, [u8; 3])> }
impl Default for Doc { fn default() -> Self { Doc { columns: ["Backlog", "Doing", "Review", "Done"].iter().map(|n| Column { name: n.to_string(), cards: vec![] }).collect(),
    labels: vec![("Art".into(), [214, 96, 150]), ("Code".into(), [92, 160, 232]), ("Audio".into(), [150, 204, 110]), ("Writing".into(), [232, 180, 80]), ("Bug".into(), [232, 92, 80])] } } }
const PRIORITY: [&str; 3] = ["Low", "Normal", "High"];

pub struct Board { doc: Doc, seen: Doc, rev: u64, sel: Option<(usize, usize)>, drag: Option<(usize, usize)>, filter: String, list: bool, sort: (usize, bool), new_check: String, todo: Vec<&'static str> }
pub fn new() -> Box<dyn Tab> { Box::new(Board::fresh()) }
impl Board {
    fn fresh() -> Board { Board { doc: Doc::default(), seen: Doc::default(), rev: 0, sel: None, drag: None, filter: String::new(), list: false, sort: (0, false), new_check: String::new(), todo: vec![] } }
    fn matches(&self, c: &Card) -> bool { let f = self.filter.trim().to_lowercase(); f.is_empty() || c.title.to_lowercase().contains(&f) || c.who.to_lowercase().contains(&f) || c.text.to_lowercase().contains(&f) || c.labels.iter().any(|l| self.doc.labels.get(*l).is_some_and(|x| x.0.to_lowercase().contains(&f))) }
    /// Take a card out and put it into `col` before position `at`.
    fn move_card(&mut self, from: (usize, usize), col: usize, at: usize) {
        if from.0 >= self.doc.columns.len() || col >= self.doc.columns.len() || from.1 >= self.doc.columns[from.0].cards.len() { return; }
        let card = self.doc.columns[from.0].cards.remove(from.1); let at = if from.0 == col && at > from.1 { at - 1 } else { at }.min(self.doc.columns[col].cards.len());
        self.doc.columns[col].cards.insert(at, card); self.sel = Some((col, at));
    }
    fn csv(&self) -> String {
        let mut rows = vec![["Title", "Column", "Due", "Owner", "Priority", "Labels", "Checklist", "Notes"].iter().map(|s| s.to_string()).collect::<Vec<_>>()];
        for col in &self.doc.columns { for c in &col.cards { rows.push(vec![c.title.clone(), col.name.clone(), c.due.clone(), c.who.clone(), PRIORITY[(c.priority as usize).min(2)].to_string(),
            c.labels.iter().filter_map(|l| self.doc.labels.get(*l).map(|x| x.0.clone())).collect::<Vec<_>>().join(" "), format!("{}/{}", c.checks.iter().filter(|k| k.0).count(), c.checks.len()), c.text.clone()]); } }
        write_csv(&rows)
    }
    fn run(&mut self, what: &str) {
        match what {
            "column" => self.doc.columns.push(Column { name: "New column".into(), cards: vec![] }),
            "card" => { let c = self.sel.map_or(0, |s| s.0).min(self.doc.columns.len().saturating_sub(1)); if let Some(col) = self.doc.columns.get_mut(c) { col.cards.push(Card { title: "New card".into(), priority: 1, ..Card::default() }); self.sel = Some((c, col.cards.len() - 1)); } }
            "delete" => { if let Some((c, i)) = self.sel.take() { if self.doc.columns.get(c).is_some_and(|x| i < x.cards.len()) { self.doc.columns[c].cards.remove(i); } } }
            "csv" => { let bytes = self.csv().into_bytes(); fd::save_bytes(|| rfd::FileDialog::new().set_title("Export every card as CSV").add_filter("CSV", &["csv"]).set_file_name("board.csv"), bytes); }
            _ => {}
        }
    }
    fn card_ui(&self, ui: &mut egui::Ui, c: &Card, selected: bool, today: &str) -> egui::Response {
        let r = egui::Frame::new().fill(if selected { theme::CARD_SEL } else { theme::INK2 }).corner_radius(6.0).inner_margin(egui::Margin::symmetric(9, 7)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            if !c.labels.is_empty() { ui.horizontal_wrapped(|ui| { for l in &c.labels { if let Some((n, col)) = self.doc.labels.get(*l) { let (r, _) = ui.allocate_exact_size(vec2(30.0, 5.0), egui::Sense::hover()); ui.painter().rect_filled(r, 2.5, Color32::from_rgb(col[0], col[1], col[2])); let _ = n; } } }); }
            ui.label(egui::RichText::new(if c.title.is_empty() { "Untitled" } else { &c.title }).color(theme::BONE));
            let done = c.checks.iter().filter(|k| k.0).count(); let mut bits: Vec<(String, Color32)> = vec![];
            if !c.due.is_empty() { bits.push((c.due.clone(), if super::is_date(&c.due) && c.due.as_str() < today { theme::EMBER_HI } else { theme::BONE3 })); }
            if !c.checks.is_empty() { bits.push((format!("{done}/{}", c.checks.len()), if done == c.checks.len() { theme::MOSS } else { theme::BONE3 })); }
            if !c.who.is_empty() { bits.push((c.who.clone(), theme::BONE3)); } if c.priority == 2 { bits.push(("High".into(), theme::EMBER_HI)); }
            if !bits.is_empty() { ui.horizontal_wrapped(|ui| { for (t, col) in bits { ui.label(egui::RichText::new(t).small().color(col)); } }); }
        }).response;
        ui.interact(r.rect, ui.scope_id().with(("card", c as *const Card as usize)), egui::Sense::click_and_drag())
    }
}
impl Tab for Board {
    fn id(&self) -> &'static str { "board" }
    fn title(&self) -> &'static str { "BOARD" }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        // cards sent from other modules (Playtest reports) land in the first column
        for (kind, payload) in crate::tabs::mailbox::take("board") { if kind != "card" { continue; } let Ok(v) = serde_json::from_str::<serde_json::Value>(&payload) else { continue };
            let label = v["label"].as_str().unwrap_or(""); let labels: Vec<usize> = self.doc.labels.iter().position(|l| !label.is_empty() && l.0 == label).into_iter().collect();
            if self.doc.columns.is_empty() { self.doc.columns.push(Column { name: "Backlog".into(), cards: vec![] }); }
            self.doc.columns[0].cards.push(Card { title: v["title"].as_str().unwrap_or("Card").to_string(), text: v["text"].as_str().unwrap_or("").to_string(), labels, priority: v["priority"].as_u64().unwrap_or(1).min(2) as u8, ..Card::default() }); }
        let (y, m, d) = super::today(); let today = format!("{y:04}-{m:02}-{d:02}");
        if let Some((c, i)) = self.sel { if !self.doc.columns.get(c).is_some_and(|x| i < x.cards.len()) { self.sel = None; } }
        egui::Panel::top("board_top").frame(theme::bar_card()).show(ui, |ui| { ui.horizontal_wrapped(|ui| {
            if ui.button("+ Card").on_hover_text("New card in the selected card's column").clicked() { self.todo.push("card"); }
            if ui.button("+ Column").clicked() { self.todo.push("column"); }
            ui.separator(); ui.selectable_value(&mut self.list, false, "Board"); ui.selectable_value(&mut self.list, true, "List");
            ui.separator(); ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("Filter: text, owner or label").desired_width(190.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if ui.button("Export CSV…").clicked() { self.todo.push("csv"); } let n: usize = self.doc.columns.iter().map(|c| c.cards.len()).sum(); ui.label(egui::RichText::new(format!("{n} {}", if n == 1 { "card" } else { "cards" })).color(theme::BONE3)); });
        }); });
        if let Some((ci, i)) = self.sel {
            egui::Panel::right("board_card").default_size(300.0).size_range(240.0..=440.0).frame(theme::card()).show(ui, |ui| theme::fixed_panel(ui, |ui| { egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let labels = self.doc.labels.clone(); let c = &mut self.doc.columns[ci].cards[i]; let soft = |t: &str| egui::RichText::new(t).color(theme::BONE2);
                ui.add(egui::TextEdit::singleline(&mut c.title).hint_text("Card title").desired_width(f32::INFINITY).font(egui::FontId::new(15.0, theme::semibold())));
                ui.add_space(4.0); ui.label(soft("Notes (Markdown)")); ui.add(egui::TextEdit::multiline(&mut c.text).desired_width(f32::INFINITY).desired_rows(5));
                if !c.text.trim().is_empty() { md::show(ui, &md::parse(&c.text), &md::Look { size: 13.0, ink: theme::BONE, soft: theme::LINE, accent: theme::EMBER_HI, panel: theme::INK3 }); ui.spacing_mut().item_spacing = vec2(7.0, 6.0); }
                ui.horizontal(|ui| { ui.label(soft("Due")); let ok = c.due.is_empty() || super::is_date(&c.due); ui.add(egui::TextEdit::singleline(&mut c.due).hint_text("2026-12-31").desired_width(96.0).text_color(if ok { theme::BONE } else { theme::EMBER_HI })); ui.label(soft("Owner")); ui.add(egui::TextEdit::singleline(&mut c.who).desired_width(f32::INFINITY)); });
                ui.horizontal(|ui| { ui.label(soft("Priority")); for (k, p) in PRIORITY.iter().enumerate() { ui.selectable_value(&mut c.priority, k as u8, *p); } });
                ui.label(soft("Labels")); ui.horizontal_wrapped(|ui| { for (k, (n, col)) in labels.iter().enumerate() { let on = c.labels.contains(&k); if ui.selectable_label(on, egui::RichText::new(n).color(Color32::from_rgb(col[0], col[1], col[2]))).clicked() { if on { c.labels.retain(|x| *x != k); } else { c.labels.push(k); } } } });
                ui.add_space(4.0); ui.label(soft("Checklist")); let mut drop = None;
                for (k, (done, text)) in c.checks.iter_mut().enumerate() { ui.horizontal(|ui| { ui.checkbox(done, ""); if ui.small_button("×").clicked() { drop = Some(k); } ui.add(egui::TextEdit::singleline(text).desired_width(f32::INFINITY)); }); }
                if let Some(k) = drop { c.checks.remove(k); }
                ui.horizontal(|ui| { let e = ui.add(egui::TextEdit::singleline(&mut self.new_check).hint_text("Add a step, then Enter").desired_width(f32::INFINITY)); if e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !self.new_check.trim().is_empty() { c.checks.push((false, std::mem::take(&mut self.new_check))); e.request_focus(); } });
                ui.add_space(8.0); ui.horizontal(|ui| { if ui.button("Delete card").clicked() { self.todo.push("delete"); } if ui.button("Close").clicked() { self.sel = None; } });
            }); }));
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::INK0).inner_margin(egui::Margin::same(10))).show(ui, |ui| {
            if self.list {
                let mut rows: Vec<(usize, usize)> = self.doc.columns.iter().enumerate().flat_map(|(c, col)| (0..col.cards.len()).map(move |i| (c, i))).filter(|(c, i)| self.matches(&self.doc.columns[*c].cards[*i])).collect();
                let key = |s: &Board, (c, i): (usize, usize), k: usize| -> String { let x = &s.doc.columns[c].cards[i]; match k { 0 => x.title.to_lowercase(), 1 => format!("{c:04}"), 2 => if x.due.is_empty() { "9999".into() } else { x.due.clone() }, 3 => x.who.to_lowercase(), _ => (2 - x.priority.min(2)).to_string() } };
                rows.sort_by(|a, b| { let o = key(self, *a, self.sort.0).cmp(&key(self, *b, self.sort.0)); if self.sort.1 { o.reverse() } else { o } });
                let mut pick = None;
                egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| { egui::Grid::new("board_list").striped(true).min_col_width(90.0).spacing(vec2(18.0, 7.0)).show(ui, |ui| {
                    for (k, h) in ["Title", "Column", "Due", "Owner", "Priority"].iter().enumerate() { if ui.selectable_label(self.sort.0 == k, egui::RichText::new(format!("{h}{}", if self.sort.0 == k { if self.sort.1 { " ↓" } else { " ↑" } } else { "" })).color(theme::BONE2)).clicked() { self.sort = (k, self.sort.0 == k && !self.sort.1); } }
                    ui.end_row();
                    for (c, i) in rows { let x = &self.doc.columns[c].cards[i]; if ui.selectable_label(self.sel == Some((c, i)), &x.title).clicked() { pick = Some((c, i)); }
                        ui.label(&self.doc.columns[c].name); ui.label(egui::RichText::new(&x.due).color(if super::is_date(&x.due) && x.due.as_str() < today.as_str() { theme::EMBER_HI } else { theme::BONE2 })); ui.label(&x.who); ui.label(PRIORITY[(x.priority as usize).min(2)]); ui.end_row(); }
                }); });
                if let Some(p) = pick { self.sel = Some(p); }
                return;
            }
            let pointer = ui.input(|i| i.pointer.interact_pos()); let released = ui.input(|i| i.pointer.any_released());
            let (mut zones, mut pick, mut drag_from, mut del_col): (Vec<(Rect, Vec<f32>)>, Option<(usize, usize)>, Option<(usize, usize)>, Option<usize>) = (vec![], None, None, None);
            egui::ScrollArea::horizontal().auto_shrink([false, false]).show(ui, |ui| { ui.horizontal_top(|ui| {
                for ci in 0..self.doc.columns.len() {
                    let out = egui::Frame::new().fill(theme::INK1).corner_radius(8.0).inner_margin(egui::Margin::same(8)).show(ui, |ui| { ui.set_width(250.0); ui.set_min_height(ui.available_height() - 16.0); let mut ys = vec![]; ui.vertical(|ui| {
                        ui.horizontal(|ui| { let n = self.doc.columns[ci].cards.len(); ui.add(egui::TextEdit::singleline(&mut self.doc.columns[ci].name).desired_width(170.0).frame(egui::Frame::NONE).font(egui::FontId::new(13.5, theme::semibold())));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if n == 0 && self.doc.columns.len() > 1 && ui.small_button("×").on_hover_text("Remove this empty column").clicked() { del_col = Some(ci); } ui.label(egui::RichText::new(n.to_string()).color(theme::BONE3)); }); });
                        egui::ScrollArea::vertical().id_salt(("board_col", ci)).auto_shrink([false, false]).show(ui, |ui| {
                            for i in 0..self.doc.columns[ci].cards.len() { let c = &self.doc.columns[ci].cards[i]; if !self.matches(c) { continue; }
                                let r = self.card_ui(ui, c, self.sel == Some((ci, i)), &today); ys.push(r.rect.center().y); if r.clicked() { pick = Some((ci, i)); } if r.drag_started() { drag_from = Some((ci, i)); } ui.add_space(2.0); }
                        });
                    }); ys });
                    zones.push((out.response.rect, out.inner));
                }
            }); });
            if let Some(c) = del_col { self.doc.columns.remove(c); self.sel = None; }
            if let Some(p) = pick { self.sel = Some(p); } if let Some(d) = drag_from { self.drag = Some(d); }
            if let (Some(from), Some(pos)) = (self.drag, pointer) {
                if let Some(c) = self.doc.columns.get(from.0).and_then(|x| x.cards.get(from.1)) { let g = ui.painter().layout_no_wrap(c.title.clone(), egui::FontId::proportional(13.0), theme::BONE); let r = Rect::from_min_size(pos + vec2(10.0, 6.0), g.size() + vec2(16.0, 10.0)); let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("board_drag"))); p.rect_filled(r, 5.0, theme::CARD_SEL); p.galley(r.min + vec2(8.0, 5.0), g, theme::BONE); }
                if released { if let Some((col, (_, ys))) = zones.iter().enumerate().find(|(_, z)| z.0.x_range().contains(pos.x)) { let shown = ys.iter().filter(|y| **y < pos.y).count();
                    // position among the cards that are showing -> position in the full column
                    let vis: Vec<usize> = (0..self.doc.columns[col].cards.len()).filter(|i| self.matches(&self.doc.columns[col].cards[*i])).collect(); let at = vis.get(shown).copied().unwrap_or(self.doc.columns[col].cards.len()); self.move_card(from, col, at); } }
            }
            if released { self.drag = None; }
        });
        for t in std::mem::take(&mut self.todo) { self.run(t); }
        if self.doc != self.seen { self.rev += 1; self.seen = self.doc.clone(); }
    }
    fn help(&self) -> &'static str { "Drag a card to another column, or up and down inside one\nClick a card to edit it on the right: notes in Markdown, due date (year-month-day), owner, priority, labels, checklist\nList shows every card in a table; click a heading to sort\nFilter matches the title, notes, owner and label names\nA due date in the past shows in orange" }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> { if self.doc == Doc::default() { vec![] } else { vec![("board.json".to_string(), serde_json::to_vec(&self.doc).unwrap_or_default())] } }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) { self.doc = e.get("board.json").and_then(|b| crate::project::parse(b)).unwrap_or_default(); self.seen = self.doc.clone(); self.rev += 1; self.sel = None; }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool { let rev = self.rev + 1; *self = Board { rev, ..Board::fresh() }; true }
    fn revision(&self) -> Option<u64> { Some(self.rev) }
    fn commands(&self) -> Vec<(String, String)> { [("New card", "card"), ("New column", "column"), ("Export cards as CSV", "csv")].iter().map(|(l, i)| (l.to_string(), i.to_string())).collect() }
    fn run_command(&mut self, id: &str) { if let Some(t) = ["card", "column", "csv"].iter().find(|t| **t == id) { self.todo.push(t); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn cards_move_and_export() {
        let mut b = Board::fresh(); for t in ["a", "b", "c"] { b.run("card"); let s = b.sel.unwrap(); b.doc.columns[s.0].cards[s.1].title = t.into(); }
        b.move_card((0, 0), 0, 3); assert_eq!(b.doc.columns[0].cards.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), vec!["b", "c", "a"]);
        b.move_card((0, 1), 2, 0); assert_eq!(b.doc.columns[2].cards[0].title, "c"); assert_eq!(b.sel, Some((2, 0)));
        b.doc.columns[2].cards[0].labels = vec![4]; b.doc.columns[2].cards[0].checks = vec![(true, "x".into()), (false, "y, z".into())];
        let csv = b.csv(); assert!(csv.contains("c,Review,,,Normal,Bug,1/2,")); b.filter = "bug".into(); assert!(b.matches(&b.doc.columns[2].cards[0]) && !b.matches(&b.doc.columns[0].cards[0]));
        b.run("delete"); assert!(b.doc.columns[2].cards.is_empty());
    }
}
