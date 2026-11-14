//! Board: columns of task cards. Drag cards between columns, give them labels, a due date, an owner and a checklist; a list view
//! sorts and filters everything; export as CSV.
use crate::{tabs::{fd, notify, office::{csv::write_csv, md}, Level, Tab, TabCtx}, theme};
use eframe::egui::{self, vec2, Color32, Rect};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::Arc};

#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)] #[serde(default)]
struct Card { title: String, text: String, labels: Vec<usize>, due: String, who: String, /** 0 low, 1 normal, 2 high */ priority: u8, checks: Vec<(bool, String)>, /** pictures, by id (saved as img/ID.png) */ images: Vec<u32> }
#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)] #[serde(default)]
struct Column { name: String, cards: Vec<Card> }
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)] #[serde(default)]
struct Doc { columns: Vec<Column>, labels: Vec<(String, [u8; 3])>, next_img: u32 }
impl Default for Doc { fn default() -> Self { Doc { columns: ["Backlog", "Doing", "Review", "Done"].iter().map(|n| Column { name: n.to_string(), cards: vec![] }).collect(),
    labels: vec![("Art".into(), [214, 96, 150]), ("Code".into(), [92, 160, 232]), ("Audio".into(), [150, 204, 110]), ("Writing".into(), [232, 180, 80]), ("Bug".into(), [232, 92, 80])], next_img: 0 } } }
const PRIORITY: [&str; 3] = ["Low", "Normal", "High"];
const LABEL_COLS: [[u8; 3]; 8] = [[214, 96, 150], [92, 160, 232], [150, 204, 110], [232, 180, 80], [232, 92, 80], [150, 118, 180], [72, 150, 170], [200, 122, 80]];
struct Img { png: Arc<Vec<u8>>, rgba: Arc<Vec<u8>>, w: u32, h: u32, tex: Option<egui::TextureHandle> }

pub struct Board { doc: Doc, seen: Doc, rev: u64, sel: Option<(usize, usize)>, /** more cards picked with Ctrl / Shift (includes `sel`) */ multi: Vec<(usize, usize)>, drag: Option<(usize, usize)>, filter: String, list: bool, sort: (usize, bool), new_check: String, new_label: String,
    bulk_who: String, bulk_due: String, imgs: HashMap<u32, Img>, view: Option<u32>, todo: Vec<&'static str> }
pub fn new() -> Box<dyn Tab> { Box::new(Board::fresh()) }
impl Board {
    fn fresh() -> Board { Board { doc: Doc::default(), seen: Doc::default(), rev: 0, sel: None, drag: None, filter: String::new(), list: false, sort: (0, false), new_check: String::new(), new_label: String::new(), bulk_who: String::new(), bulk_due: String::new(), multi: vec![], imgs: HashMap::new(), view: None, todo: vec![] } }
    fn picked(&self, p: (usize, usize)) -> bool { self.sel == Some(p) || self.multi.contains(&p) }
    /// A click on a card: alone picks it; Ctrl adds or removes it; Shift picks the run from the last picked card (in `order`).
    fn click(&mut self, p: (usize, usize), m: egui::Modifiers, order: &[(usize, usize)]) {
        if m.command { if self.multi.is_empty() { if let Some(s) = self.sel { self.multi.push(s); } } if let Some(k) = self.multi.iter().position(|q| *q == p) { self.multi.remove(k); self.sel = self.multi.last().copied(); } else { self.multi.push(p); self.sel = Some(p); } }
        else if m.shift { if let (Some(a), Some(b)) = (self.sel.and_then(|s| order.iter().position(|q| *q == s)), order.iter().position(|q| *q == p)) { let (lo, hi) = (a.min(b), a.max(b)); for q in &order[lo..=hi] { if !self.multi.contains(q) { self.multi.push(*q); } } if let Some(s) = self.sel { if !self.multi.contains(&s) { self.multi.insert(0, s); } } self.sel = Some(p); } else { self.sel = Some(p); self.multi.clear(); } }
        else { self.sel = Some(p); self.multi.clear(); }
        if self.multi.len() == 1 { self.sel = self.multi.pop(); }
    }
    fn add_label(&mut self, name: &str) -> Option<usize> { let n = name.trim(); if n.is_empty() { return None; } if let Some(k) = self.doc.labels.iter().position(|l| l.0.eq_ignore_ascii_case(n)) { return Some(k); } let c = LABEL_COLS[self.doc.labels.len() % LABEL_COLS.len()]; self.doc.labels.push((n.to_string(), c)); Some(self.doc.labels.len() - 1) }
    fn add_image(&mut self, w: u32, h: u32, rgba: Vec<u8>) {
        let Some((c, i)) = self.sel.filter(|_| self.multi.is_empty()) else { notify(Level::Info, "Pick one card first, then paste or add its picture"); return };
        self.doc.next_img += 1; let id = self.doc.next_img; let png = crate::project::png(w, h, &rgba, image::ExtendedColorType::Rgba8).unwrap_or_default();
        self.imgs.insert(id, Img { png: Arc::new(png), rgba: Arc::new(rgba), w, h, tex: None }); if let Some(card) = self.doc.columns.get_mut(c).and_then(|x| x.cards.get_mut(i)) { card.images.push(id); }
    }
    fn tex(&mut self, ctx: &egui::Context, id: u32) -> Option<egui::TextureHandle> { let s = self.imgs.get_mut(&id)?; Some(s.tex.get_or_insert_with(|| ctx.load_texture(format!("board_{id}"), egui::ColorImage::from_rgba_unmultiplied([s.w as usize, s.h as usize], &s.rgba), egui::TextureOptions::LINEAR)).clone()) }
    fn all_picked(&self) -> Vec<(usize, usize)> { let mut v = self.multi.clone(); if let Some(s) = self.sel { if !v.contains(&s) { v.push(s); } } v.retain(|(c, i)| self.doc.columns.get(*c).is_some_and(|x| *i < x.cards.len())); v }
    fn matches(&self, c: &Card) -> bool { let f = self.filter.trim().to_lowercase(); f.is_empty() || c.title.to_lowercase().contains(&f) || c.who.to_lowercase().contains(&f) || c.text.to_lowercase().contains(&f) || c.labels.iter().any(|l| self.doc.labels.get(*l).is_some_and(|x| x.0.to_lowercase().contains(&f))) }
    /// Take a card out and put it into `col` before position `at`.
    fn move_card(&mut self, from: (usize, usize), col: usize, at: usize) {
        if from.0 >= self.doc.columns.len() || col >= self.doc.columns.len() || from.1 >= self.doc.columns[from.0].cards.len() { return; }
        self.multi.clear(); let card = self.doc.columns[from.0].cards.remove(from.1); let at = if from.0 == col && at > from.1 { at - 1 } else { at }.min(self.doc.columns[col].cards.len());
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
            "delete" => { let mut all = self.all_picked(); all.sort(); for (c, i) in all.into_iter().rev() { let card = self.doc.columns[c].cards.remove(i); for id in card.images { self.imgs.remove(&id); } } self.sel = None; self.multi.clear(); }
            "paste" => match arboard::Clipboard::new().and_then(|mut c| c.get_image()) { Ok(i) => { let (w, h) = (i.width as u32, i.height as u32); self.add_image(w, h, i.bytes.into_owned()); } Err(_) => notify(Level::Info, "There is no picture on the clipboard") },
            "image" => fd::pick_many("board_imgs", || rfd::FileDialog::new().set_title("Pictures for this card").add_filter("Pictures", &["png", "jpg", "jpeg", "webp"])),
            "selall" => { let all: Vec<(usize, usize)> = self.doc.columns.iter().enumerate().flat_map(|(c, col)| (0..col.cards.len()).map(move |i| (c, i))).filter(|(c, i)| self.matches(&self.doc.columns[*c].cards[*i])).collect(); self.sel = all.last().copied(); self.multi = if all.len() > 1 { all } else { vec![] }; }
            "csv" => { let bytes = self.csv().into_bytes(); fd::save_bytes(|| rfd::FileDialog::new().set_title("Export every card as CSV").add_filter("CSV", &["csv"]).set_file_name("board.csv"), bytes); }
            _ => {}
        }
    }
    fn card_panel(&mut self, ui: &mut egui::Ui, ci: usize, i: usize) {
            egui::Panel::right("board_card").default_size(300.0).size_range(240.0..=440.0).frame(theme::card()).show(ui, |ui| theme::fixed_panel(ui, |ui| { egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let labels = self.doc.labels.clone(); let mut add_new = false; let c = &mut self.doc.columns[ci].cards[i]; let soft = |t: &str| egui::RichText::new(t).color(theme::BONE2);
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
                ui.horizontal(|ui| { let e = ui.add(egui::TextEdit::singleline(&mut self.new_label).hint_text("New label").desired_width(120.0)); if (e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) || ui.small_button("+").clicked() { add_new = true; } });
                ui.add_space(4.0); ui.horizontal(|ui| { ui.label(soft("Pictures")); if ui.small_button("Add…").clicked() { self.todo.push("image"); } if ui.small_button("Paste").on_hover_text("A picture from the clipboard (Ctrl+V)").clicked() { self.todo.push("paste"); } });
                let imgs = c.images.clone(); let mut gone = None; ui.horizontal_wrapped(|ui| { for id in imgs { if let Some(t) = self.imgs.get(&id).and_then(|m| m.tex.clone()) { let sz = t.size_vec2(); let h = 90.0; let r = ui.add(egui::Image::new(&t).fit_to_exact_size(vec2(h * sz.x / sz.y.max(1.0), h).min(vec2(ui.available_width(), h))).sense(egui::Sense::click())).on_hover_text("Click to view, right-click to remove");
                    if r.clicked() { self.view = Some(id); } if r.secondary_clicked() { gone = Some(id); } } } });
                if let Some(id) = gone { c.images.retain(|x| *x != id); self.imgs.remove(&id); }
                ui.add_space(8.0); ui.horizontal(|ui| { if ui.button("Delete card").clicked() { self.todo.push("delete"); } if ui.button("Close").clicked() { self.sel = None; } });
                if add_new { let n = std::mem::take(&mut self.new_label); if let Some(k) = self.add_label(&n) { let c = &mut self.doc.columns[ci].cards[i]; if !c.labels.contains(&k) { c.labels.push(k); } } }
            }); }));
    }
    /// Several cards picked: label, re-prioritise, assign, date, move or delete them together.
    fn bulk_panel(&mut self, ui: &mut egui::Ui) {
        egui::Panel::right("board_bulk").default_size(300.0).size_range(240.0..=440.0).frame(theme::card()).show(ui, |ui| theme::fixed_panel(ui, |ui| { egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let all = self.all_picked(); let soft = |t: &str| egui::RichText::new(t).color(theme::BONE2); let n = all.len();
            ui.label(egui::RichText::new(format!("{n} CARDS PICKED")).font(egui::FontId::new(12.0, theme::logo_font())).color(theme::BONE3));
            ui.label(egui::RichText::new("Ctrl+click adds or removes a card, Shift+click picks a run, Ctrl+A picks every card showing").small().color(theme::BONE3));
            ui.add_space(6.0); ui.label(soft("Labels (click: on for all, again: off for all)")); let labels = self.doc.labels.clone(); let mut toggle = None;
            ui.horizontal_wrapped(|ui| { for (k, (nm, col)) in labels.iter().enumerate() { let have = all.iter().filter(|(c, i)| self.doc.columns[*c].cards[*i].labels.contains(&k)).count(); let txt = if have > 0 && have < n { format!("{nm} ({have})") } else { nm.clone() };
                if ui.selectable_label(have == n, egui::RichText::new(txt).color(Color32::from_rgb(col[0], col[1], col[2]))).clicked() { toggle = Some((k, have == n)); } } });
            let mut add_new = false; ui.horizontal(|ui| { let e = ui.add(egui::TextEdit::singleline(&mut self.new_label).hint_text("New label for all").desired_width(140.0)); if (e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) || ui.small_button("+").clicked() { add_new = true; } });
            if add_new { let nm = std::mem::take(&mut self.new_label); if let Some(k) = self.add_label(&nm) { toggle = Some((k, false)); } }
            if let Some((k, off)) = toggle { for (c, i) in &all { let l = &mut self.doc.columns[*c].cards[*i].labels; if off { l.retain(|x| *x != k); } else if !l.contains(&k) { l.push(k); } } }
            ui.add_space(6.0); ui.horizontal(|ui| { ui.label(soft("Priority")); for (k, p) in PRIORITY.iter().enumerate() { let on = all.iter().all(|(c, i)| self.doc.columns[*c].cards[*i].priority == k as u8); if ui.selectable_label(on, *p).clicked() { for (c, i) in &all { self.doc.columns[*c].cards[*i].priority = k as u8; } } } });
            ui.horizontal(|ui| { ui.label(soft("Owner")); ui.add(egui::TextEdit::singleline(&mut self.bulk_who).desired_width(120.0)); if ui.small_button("Set").clicked() { for (c, i) in &all { self.doc.columns[*c].cards[*i].who = self.bulk_who.clone(); } } });
            ui.horizontal(|ui| { ui.label(soft("Due")); let ok = self.bulk_due.is_empty() || super::is_date(&self.bulk_due); ui.add(egui::TextEdit::singleline(&mut self.bulk_due).hint_text("2026-12-31").desired_width(96.0).text_color(if ok { theme::BONE } else { theme::EMBER_HI })); if ui.add_enabled(ok, egui::Button::new("Set").small()).clicked() { for (c, i) in &all { self.doc.columns[*c].cards[*i].due = self.bulk_due.clone(); } } });
            ui.add_space(6.0); let mut to = None; ui.horizontal_wrapped(|ui| { ui.label(soft("Move to")); for (k, col) in self.doc.columns.iter().enumerate() { if ui.small_button(&col.name).clicked() { to = Some(k); } } });
            if let Some(k) = to { let mut pick = all.clone(); pick.sort(); let mut moved = vec![]; for (c, i) in pick.into_iter().rev() { moved.push(self.doc.columns[c].cards.remove(i)); } moved.reverse(); let start = self.doc.columns[k].cards.len(); let m = moved.len(); self.doc.columns[k].cards.extend(moved); self.multi = (start..start + m).map(|i| (k, i)).collect(); self.sel = self.multi.last().copied(); }
            ui.add_space(10.0); ui.horizontal(|ui| { if ui.button(egui::RichText::new(format!("Delete {n} cards")).color(theme::DANGER)).clicked() { self.todo.push("delete"); } if ui.button("Clear").on_hover_text("Esc").clicked() { self.multi.clear(); self.sel = None; } });
        }); }));
    }
    fn card_ui(&self, ui: &mut egui::Ui, c: &Card, selected: bool, today: &str) -> egui::Response {
        let r = egui::Frame::new().fill(if selected { theme::CARD_SEL } else { theme::INK2 }).corner_radius(6.0).inner_margin(egui::Margin::symmetric(9, 7)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            if !c.labels.is_empty() { ui.horizontal_wrapped(|ui| { for l in &c.labels { if let Some((n, col)) = self.doc.labels.get(*l) { let (r, _) = ui.allocate_exact_size(vec2(30.0, 5.0), egui::Sense::hover()); ui.painter().rect_filled(r, 2.5, Color32::from_rgb(col[0], col[1], col[2])); let _ = n; } } }); }
            if let Some(t) = c.images.first().and_then(|id| self.imgs.get(id)).and_then(|m| m.tex.as_ref()) { let sz = t.size_vec2(); let w = ui.available_width(); let h = (w * sz.y / sz.x.max(1.0)).min(110.0); ui.add(egui::Image::new(t).fit_to_exact_size(vec2(w, h)).maintain_aspect_ratio(true).corner_radius(4.0)); }
            ui.label(egui::RichText::new(if c.title.is_empty() { "Untitled" } else { &c.title }).color(theme::BONE));
            let done = c.checks.iter().filter(|k| k.0).count(); let mut bits: Vec<(String, Color32)> = vec![];
            if !c.due.is_empty() { bits.push((c.due.clone(), if super::is_date(&c.due) && c.due.as_str() < today { theme::EMBER_HI } else { theme::BONE3 })); }
            if !c.checks.is_empty() { bits.push((format!("{done}/{}", c.checks.len()), if done == c.checks.len() { theme::MOSS } else { theme::BONE3 })); }
            if c.images.len() > 1 { bits.push((format!("{} pictures", c.images.len()), theme::BONE3)); }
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
        let ctx = ui.ctx().clone();
        if let Some(ps) = fd::take_many("board_imgs") { for p in ps { match std::fs::read(&p).ok().and_then(|b| crate::project::decode_rgba(&b)) { Some((w, h, px)) => self.add_image(w, h, px), None => notify(Level::Warn, format!("Couldn't read {}", p.display())) } } }
        let ids: Vec<u32> = self.imgs.keys().copied().collect(); for id in ids { self.tex(&ctx, id); }
        // pictures: Ctrl+V (when not typing), a pasted picture event, or files dropped on the window, go on the picked card
        let (paste_img, paste_key, drops) = ctx.input(|i| (i.events.iter().any(|e| matches!(e, egui::Event::PasteImage(_))), i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))) || i.modifiers.command && i.key_pressed(egui::Key::V), i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect::<Vec<_>>()));
        if self.sel.is_some() && self.multi.is_empty() && (paste_img || paste_key && ctx.memory(|m| m.focused().is_none())) { if arboard::Clipboard::new().and_then(|mut c| c.get_image()).is_ok() { self.todo.push("paste"); } }
        let _ = drops;
        if ctx.memory(|m| m.focused().is_none()) { ctx.input_mut(|i| { if i.consume_key(egui::Modifiers::COMMAND, egui::Key::A) { self.todo.push("selall"); } if i.key_pressed(egui::Key::Escape) { self.sel = None; self.multi.clear(); } if i.key_pressed(egui::Key::Delete) && !self.multi.is_empty() { self.todo.push("delete"); } }); }
        let (y, m, d) = super::today(); let today = format!("{y:04}-{m:02}-{d:02}");
        if let Some((c, i)) = self.sel { if !self.doc.columns.get(c).is_some_and(|x| i < x.cards.len()) { self.sel = None; } }
        self.multi = self.all_picked().into_iter().filter(|p| self.multi.contains(p)).collect();
        if self.multi.len() > 1 { self.bulk_panel(ui); }
        else if let Some((ci, i)) = self.sel { self.card_panel(ui, ci, i); }
        if let Some(id) = self.view { let mut open = true; if let Some(t) = self.imgs.get(&id).and_then(|m| m.tex.clone()) { egui::Window::new("Picture").open(&mut open).collapsible(false).resizable(true).default_size(vec2(720.0, 520.0)).show(&ctx, |ui| { ui.add(egui::Image::new(&t).shrink_to_fit()); }); } else { open = false; } if !open { self.view = None; } }
        egui::Panel::top("board_top").frame(theme::bar_card()).show(ui, |ui| { ui.horizontal_wrapped(|ui| {
            if ui.button("+ Card").on_hover_text("New card in the selected card's column").clicked() { self.todo.push("card"); }
            if ui.button("+ Column").clicked() { self.todo.push("column"); }
            ui.separator(); ui.selectable_value(&mut self.list, false, "Board"); ui.selectable_value(&mut self.list, true, "List");
            ui.separator(); ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("Filter: text, owner or label").desired_width(190.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if ui.button("Export CSV…").clicked() { self.todo.push("csv"); } let n: usize = self.doc.columns.iter().map(|c| c.cards.len()).sum(); ui.label(egui::RichText::new(format!("{n} {}", if n == 1 { "card" } else { "cards" })).color(theme::BONE3)); });
        }); });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::INK0).inner_margin(egui::Margin::same(10))).show(ui, |ui| {
            if self.list {
                let mut rows: Vec<(usize, usize)> = self.doc.columns.iter().enumerate().flat_map(|(c, col)| (0..col.cards.len()).map(move |i| (c, i))).filter(|(c, i)| self.matches(&self.doc.columns[*c].cards[*i])).collect();
                let key = |s: &Board, (c, i): (usize, usize), k: usize| -> String { let x = &s.doc.columns[c].cards[i]; match k { 0 => x.title.to_lowercase(), 1 => format!("{c:04}"), 2 => if x.due.is_empty() { "9999".into() } else { x.due.clone() }, 3 => x.who.to_lowercase(), _ => (2 - x.priority.min(2)).to_string() } };
                rows.sort_by(|a, b| { let o = key(self, *a, self.sort.0).cmp(&key(self, *b, self.sort.0)); if self.sort.1 { o.reverse() } else { o } });
                let mut pick = None;
                egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| { egui::Grid::new("board_list").striped(true).min_col_width(90.0).spacing(vec2(18.0, 7.0)).show(ui, |ui| {
                    for (k, h) in ["Title", "Column", "Labels", "Due", "Owner", "Priority"].iter().enumerate() { if k == 2 { ui.label(egui::RichText::new(*h).color(theme::BONE2)); continue; } let k = if k > 2 { k - 1 } else { k }; if ui.selectable_label(self.sort.0 == k, egui::RichText::new(format!("{h}{}", if self.sort.0 == k { if self.sort.1 { " ↓" } else { " ↑" } } else { "" })).color(theme::BONE2)).clicked() { self.sort = (k, self.sort.0 == k && !self.sort.1); } }
                    ui.end_row();
                    for &(c, i) in &rows { let x = &self.doc.columns[c].cards[i]; if ui.selectable_label(self.picked((c, i)), &x.title).clicked() { pick = Some((c, i)); }
                        ui.label(&self.doc.columns[c].name);
                        ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 4.0; for l in &x.labels { if let Some((n, col)) = self.doc.labels.get(*l) { egui::Frame::new().fill(Color32::from_rgb(col[0], col[1], col[2]).gamma_multiply(0.28)).corner_radius(4.0).inner_margin(egui::Margin::symmetric(5, 1)).show(ui, |ui| { ui.label(egui::RichText::new(n).small().color(Color32::from_rgb(col[0], col[1], col[2]))); }); } } }); ui.label(egui::RichText::new(&x.due).color(if super::is_date(&x.due) && x.due.as_str() < today.as_str() { theme::EMBER_HI } else { theme::BONE2 })); ui.label(&x.who); ui.label(PRIORITY[(x.priority as usize).min(2)]); ui.end_row(); }
                }); });
                if let Some(p) = pick { let m = ui.input(|i| i.modifiers); self.click(p, m, &rows); }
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
                                let r = self.card_ui(ui, c, self.picked((ci, i)), &today); ys.push(r.rect.center().y); if r.clicked() { pick = Some((ci, i)); } if r.drag_started() { drag_from = Some((ci, i)); } ui.add_space(2.0); }
                        });
                    }); ys });
                    zones.push((out.response.rect, out.inner));
                }
            }); });
            if let Some(c) = del_col { self.doc.columns.remove(c); self.sel = None; }
            if let Some(p) = pick { let m = ui.input(|i| i.modifiers); let order: Vec<(usize, usize)> = self.doc.columns.iter().enumerate().flat_map(|(c, col)| (0..col.cards.len()).map(move |i| (c, i))).filter(|(c, i)| self.matches(&self.doc.columns[*c].cards[*i])).collect(); self.click(p, m, &order); } if let Some(d) = drag_from { self.drag = Some(d); }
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
    fn help(&self) -> &'static str { "Drag a card to another column, or up and down inside one\nCtrl+click picks more cards, Shift+click a run, Ctrl+A every card showing; then label, move or delete them together on the right\nPictures: paste with Ctrl+V, drop files on the window, or Add… in the card; click one to view it, right-click to remove\nClick a card to edit it on the right: notes in Markdown, due date (year-month-day), owner, priority, labels, checklist\nList shows every card in a table; click a heading to sort\nFilter matches the title, notes, owner and label names\nA due date in the past shows in orange" }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> { if self.doc == Doc::default() { return vec![]; } let mut v = vec![("board.json".to_string(), serde_json::to_vec(&self.doc).unwrap_or_default())];
        for col in &self.doc.columns { for c in &col.cards { for id in &c.images { if let Some(m) = self.imgs.get(id) { v.push((format!("img/{id}.png"), (*m.png).clone())); } } } } v }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) { self.doc = e.get("board.json").and_then(|b| crate::project::parse(b)).unwrap_or_default(); self.seen = self.doc.clone(); self.rev += 1; self.sel = None; self.multi.clear(); self.imgs.clear();
        for col in &self.doc.columns { for c in &col.cards { for id in &c.images { if let Some((w, h, px)) = e.get(&format!("img/{id}.png")).and_then(|b| crate::project::decode_rgba(b)) { self.imgs.insert(*id, Img { png: Arc::new(e[&format!("img/{id}.png")].clone()), rgba: Arc::new(px), w, h, tex: None }); } } } } }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool { let rev = self.rev + 1; *self = Board { rev, ..Board::fresh() }; true }
    fn revision(&self) -> Option<u64> { Some(self.rev) }
    fn open_path_active(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool {
        if self.sel.is_none() || !self.multi.is_empty() || !p.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg" | "webp")) { return false; }
        match std::fs::read(p).ok().and_then(|b| crate::project::decode_rgba(&b)) { Some((w, h, px)) => { self.add_image(w, h, px); true } None => false }
    }
    fn commands(&self) -> Vec<(String, String)> { [("New card", "card"), ("New column", "column"), ("Export cards as CSV", "csv")].iter().map(|(l, i)| (l.to_string(), i.to_string())).collect() }
    fn run_command(&mut self, id: &str) { if let Some(t) = ["card", "column", "csv"].iter().find(|t| **t == id) { self.todo.push(t); } }
}

#[cfg(test)]
impl Board { fn save_entries_test(&self) -> Vec<String> { let mut v = vec!["board.json".to_string()]; for col in &self.doc.columns { for c in &col.cards { for id in &c.images { if self.imgs.contains_key(id) { v.push(format!("img/{id}.png")); } } } } v } }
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
        // pick several and label them together; delete them together
        let mut b = Board::fresh(); for _ in 0..4 { b.run("card"); } let order: Vec<(usize, usize)> = (0..4).map(|i| (0, i)).collect(); b.click((0, 0), egui::Modifiers::NONE, &order); b.click((0, 2), egui::Modifiers::SHIFT, &order); assert_eq!(b.all_picked().len(), 3);
        b.click((0, 1), egui::Modifiers::COMMAND, &order); assert_eq!(b.all_picked().len(), 2); b.add_image(2, 2, vec![255; 16]); assert!(b.imgs.is_empty(), "no picture while several are picked");
        b.run("delete"); assert_eq!(b.doc.columns[0].cards.len(), 2); b.sel = Some((0, 0)); b.add_image(2, 2, vec![255; 16]); assert_eq!(b.doc.columns[0].cards[0].images.len(), 1); assert_eq!(b.save_entries_test().len(), 2);
    }
}
