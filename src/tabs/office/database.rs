//! Database: tables of cells with formulas, sorting, filtering and CSV in and out. Several sheets per file.
use super::csv::{parse_csv, write_csv};
use crate::{tabs::{fd, notify, Level, Tab, TabCtx}, theme};
use eframe::egui::{self, vec2};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)] #[serde(default)]
pub struct Sheet { name: String, cols: Vec<String>, rows: Vec<Vec<String>> }
impl Default for Sheet { fn default() -> Self { Sheet { name: "Sheet 1".into(), cols: vec![String::new(); 6], rows: vec![vec![String::new(); 6]; 30] } } }
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)] #[serde(default)]
struct Book { sheets: Vec<Sheet> }
impl Default for Book { fn default() -> Self { Book { sheets: vec![Sheet::default()] } } }

/// A, B, ... Z, AA, AB ...
pub fn col_name(mut i: usize) -> String { let mut s = String::new(); loop { s.insert(0, (b'A' + (i % 26) as u8) as char); if i < 26 { break; } i = i / 26 - 1; } s }
impl Sheet {
    fn cell(&self, r: usize, c: usize) -> &str { self.rows.get(r).and_then(|x| x.get(c)).map_or("", |s| s.as_str()) }
    /// What a cell shows: its text, or the result of its formula.
    pub fn shown(&self, r: usize, c: usize) -> String { let raw = self.cell(r, c); match raw.strip_prefix('=') { Some(f) => match (Calc { s: f.as_bytes(), i: 0, sh: self, depth: 0 }).all() { Ok(v) => fmt(v), Err(e) => format!("#{e}") }, None => raw.to_string() } }
    fn number(&self, r: usize, c: usize, depth: u8) -> Result<Option<f64>, &'static str> {
        let raw = self.cell(r, c).trim(); if raw.is_empty() { return Ok(None); }
        match raw.strip_prefix('=') { Some(f) => { if depth > 24 { return Err("LOOP"); } (Calc { s: f.as_bytes(), i: 0, sh: self, depth: depth + 1 }).all().map(Some) } None => Ok(raw.replace(',', ".").parse::<f64>().ok()) }
    }
    fn fix(&mut self) { let n = self.cols.len().max(1); self.cols.resize(n, String::new()); for r in &mut self.rows { r.resize(n, String::new()); } }
}
pub fn fmt(v: f64) -> String { if !v.is_finite() { "#DIV".into() } else if v.fract() == 0.0 && v.abs() < 1e15 { format!("{}", v as i64) } else { let s = format!("{v:.6}"); s.trim_end_matches('0').trim_end_matches('.').to_string() } }

/// Formula reader: + - * / and brackets, numbers, cells (B3), and SUM / AVG / MIN / MAX / COUNT over cells and ranges (A1:C9).
struct Calc<'a> { s: &'a [u8], i: usize, sh: &'a Sheet, depth: u8 }
impl Calc<'_> {
    fn ws(&mut self) { while self.s.get(self.i).is_some_and(|b| b.is_ascii_whitespace()) { self.i += 1; } }
    fn eat(&mut self, b: u8) -> bool { self.ws(); if self.s.get(self.i) == Some(&b) { self.i += 1; true } else { false } }
    fn all(&mut self) -> Result<f64, &'static str> { let v = self.sum()?; self.ws(); if self.i < self.s.len() { Err("SYNTAX") } else { Ok(v) } }
    fn sum(&mut self) -> Result<f64, &'static str> { let mut v = self.product()?; loop { if self.eat(b'+') { v += self.product()?; } else if self.eat(b'-') { v -= self.product()?; } else { return Ok(v); } } }
    fn product(&mut self) -> Result<f64, &'static str> { let mut v = self.atom()?; loop { if self.eat(b'*') { v *= self.atom()?; } else if self.eat(b'/') { v /= self.atom()?; } else { return Ok(v); } } }
    fn word(&mut self) -> String { let a = self.i; while self.s.get(self.i).is_some_and(|b| b.is_ascii_alphanumeric()) { self.i += 1; } String::from_utf8_lossy(&self.s[a..self.i]).to_ascii_uppercase() }
    fn cell_ref(w: &str) -> Option<(usize, usize)> {
        let letters = w.bytes().take_while(|b| b.is_ascii_alphabetic()).count(); if letters == 0 || letters > 3 || letters == w.len() { return None; }
        let col = w[..letters].bytes().fold(0usize, |a, b| a * 26 + (b - b'A') as usize + 1) - 1; let row: usize = w[letters..].parse().ok()?; if row == 0 { None } else { Some((row - 1, col)) }
    }
    fn atom(&mut self) -> Result<f64, &'static str> {
        self.ws();
        if self.eat(b'(') { let v = self.sum()?; return if self.eat(b')') { Ok(v) } else { Err("SYNTAX") }; }
        if self.eat(b'-') { return Ok(-self.atom()?); }
        let Some(b) = self.s.get(self.i).copied() else { return Err("SYNTAX") };
        if b.is_ascii_digit() || b == b'.' { let a = self.i; while self.s.get(self.i).is_some_and(|b| b.is_ascii_digit() || *b == b'.') { self.i += 1; } return std::str::from_utf8(&self.s[a..self.i]).ok().and_then(|t| t.parse().ok()).ok_or("SYNTAX"); }
        let w = self.word(); if w.is_empty() { return Err("SYNTAX"); }
        if self.eat(b'(') {
            let mut vals: Vec<f64> = vec![];
            loop {
                self.ws(); let save = self.i; let first = self.word();
                match (Self::cell_ref(&first), self.eat(b':')) {
                    (Some(a), true) => { let b = Self::cell_ref(&self.word()).ok_or("REF")?; for r in a.0.min(b.0)..=a.0.max(b.0).min(self.sh.rows.len().saturating_sub(1)) { for c in a.1.min(b.1)..=a.1.max(b.1) { if let Some(v) = self.sh.number(r, c, self.depth)? { vals.push(v); } } } }
                    _ => { self.i = save; vals.push(self.sum()?); }
                }
                if self.eat(b',') || self.eat(b';') { continue; } if self.eat(b')') { break; } return Err("SYNTAX");
            }
            let n = vals.len() as f64;
            return match w.as_str() { "SUM" => Ok(vals.iter().sum()), "AVG" | "AVERAGE" => if vals.is_empty() { Err("EMPTY") } else { Ok(vals.iter().sum::<f64>() / n) }, "MIN" => vals.iter().copied().reduce(f64::min).ok_or("EMPTY"), "MAX" => vals.iter().copied().reduce(f64::max).ok_or("EMPTY"), "COUNT" => Ok(n), _ => Err("NAME") };
        }
        let (r, c) = Self::cell_ref(&w).ok_or("NAME")?; match self.sh.number(r, c, self.depth)? { Some(v) => Ok(v), None => if self.sh.cell(r, c).trim().is_empty() { Ok(0.0) } else { Err("TEXT") } }
    }
}

fn sheet_from_csv(name: &str, text: &str) -> Sheet {
    let first = text.lines().next().unwrap_or(""); let count = |c: char| first.matches(c).count(); let sep = if count('\t') > count(',') && count('\t') >= count(';') { '\t' } else if count(';') > count(',') { ';' } else { ',' };
    let mut rows = parse_csv(text, sep); let cols = if rows.is_empty() { vec![String::new(); 4] } else { rows.remove(0) }; let mut s = Sheet { name: name.to_string(), cols, rows };
    let w = s.rows.iter().map(|r| r.len()).max().unwrap_or(0).max(s.cols.len()); s.cols.resize(w, String::new()); s.fix(); s
}

pub struct Database { book: Book, seen: Book, rev: u64, sheet: usize, sel: (usize, usize), filter: String, focus: bool, todo: Vec<&'static str> }
pub fn new() -> Box<dyn Tab> { Box::new(Database::fresh()) }
impl Database {
    fn fresh() -> Database { Database { book: Book::default(), seen: Book::default(), rev: 0, sheet: 0, sel: (0, 0), filter: String::new(), focus: false, todo: vec![] } }
    fn sh(&mut self) -> &mut Sheet { let i = self.sheet.min(self.book.sheets.len() - 1); &mut self.book.sheets[i] }
    fn add_csv(&mut self, p: &std::path::Path) -> bool {
        match std::fs::read(p) {
            Ok(b) => { let s = sheet_from_csv(&p.file_stem().map_or_else(|| "Sheet".to_string(), |s| s.to_string_lossy().to_string()), &String::from_utf8_lossy(&b));
                if self.book == Book::default() { self.book.sheets[0] = s; self.sheet = 0; } else { self.book.sheets.push(s); self.sheet = self.book.sheets.len() - 1; } self.sel = (0, 0); true }
            Err(e) => { notify(Level::Error, format!("Could not read {}: {e}", p.display())); false }
        }
    }
    fn run(&mut self, what: &str) {
        let (r, c) = self.sel;
        match what {
            "row" => { let s = self.sh(); let n = s.cols.len(); let at = (r + 1).min(s.rows.len()); s.rows.insert(at, vec![String::new(); n]); self.sel.0 = at; }
            "col" => { let s = self.sh(); let at = (c + 1).min(s.cols.len()); s.cols.insert(at, String::new()); for row in &mut s.rows { row.insert(at.min(row.len()), String::new()); } self.sel.1 = at; }
            "delrow" => { let s = self.sh(); if s.rows.len() > 1 && r < s.rows.len() { s.rows.remove(r); } }
            "delcol" => { let s = self.sh(); if s.cols.len() > 1 && c < s.cols.len() { s.cols.remove(c); for row in &mut s.rows { if c < row.len() { row.remove(c); } } } }
            "az" | "za" => { let s = self.sh(); let key = |row: &Vec<String>| row.get(c).cloned().unwrap_or_default();
                s.rows.sort_by(|a, b| { let (x, y) = (key(a), key(b)); let o = match (x.trim().parse::<f64>(), y.trim().parse::<f64>()) { (Ok(p), Ok(q)) => p.total_cmp(&q), _ => x.to_lowercase().cmp(&y.to_lowercase()) }; // empty cells last either way
                    match (x.trim().is_empty(), y.trim().is_empty()) { (true, false) => std::cmp::Ordering::Greater, (false, true) => std::cmp::Ordering::Less, _ => if what == "za" { o.reverse() } else { o } } }); }
            "sheet" => { let n = self.book.sheets.len() + 1; self.book.sheets.push(Sheet { name: format!("Sheet {n}"), ..Sheet::default() }); self.sheet = n - 1; self.sel = (0, 0); }
            "delsheet" => { if self.book.sheets.len() > 1 { let i = self.sheet.min(self.book.sheets.len() - 1); self.book.sheets.remove(i); self.sheet = i.saturating_sub(1); self.sel = (0, 0); } }
            "import" => fd::pick("db_csv", || rfd::FileDialog::new().set_title("Open a CSV file as a new sheet").add_filter("Tables", &["csv", "tsv", "txt"])),
            "export" => { let s = self.sh().clone(); let mut rows = vec![s.cols.clone()]; rows.extend((0..s.rows.len()).map(|r| (0..s.cols.len()).map(|c| s.shown(r, c)).collect::<Vec<_>>())); while rows.len() > 1 && rows.last().is_some_and(|r| r.iter().all(|c| c.is_empty())) { rows.pop(); }
                let name = format!("{}.csv", s.name); fd::save_bytes(move || rfd::FileDialog::new().set_title("Export this sheet as CSV").add_filter("CSV", &["csv"]).set_file_name(name), write_csv(&rows).into_bytes()); }
            _ => {}
        }
    }
}
impl Tab for Database {
    fn id(&self) -> &'static str { "database" }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        let row = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        self.book.sheets = vec![Sheet { name: "Shop items".into(), cols: row(&["Item", "Kind", "Price", "Stock", "Value", "Unlocks"]), rows: vec![row(&["Silk ribbon", "Gift", "40", "6", "=C1*D1", "Mira, chapter 2"]), row(&["Old photograph", "Key item", "0", "1", "=C2*D2", "Hal's story"]),
            row(&["Red dress", "Outfit", "220", "1", "=C3*D3", "Gallery 4"]), row(&["Ferry ticket", "Key item", "15", "10", "=C4*D4", "Ending B"]), row(&["Whisky, 12 yr", "Gift", "65", "4", "=C5*D5", "Theo"]), row(&["Rain coat", "Outfit", "90", "2", "=C6*D6", "Gallery 2"]),
            row(&["Total", "", "", "=SUM(D1:D6)", "=SUM(E1:E6)", ""])] }];
    }
    fn title(&self) -> &'static str { "DATABASE" }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        if let Some(p) = fd::take("db_csv") { self.add_csv(&p); }
        if self.book.sheets.is_empty() { self.book.sheets.push(Sheet::default()); } self.sheet = self.sheet.min(self.book.sheets.len() - 1); self.sh().fix();
        let (nr, nc) = { let s = self.sh(); (s.rows.len(), s.cols.len()) }; self.sel = (self.sel.0.min(nr.saturating_sub(1)), self.sel.1.min(nc - 1)); let (r, c) = self.sel;
        // top bar (Numbers / Airtable): the sheets as tabs on the left; Export CSV (the one primary) right-most, Import beside it
        let multi = self.book.sheets.len() > 1; let mut pick_sheet = None; let mut new_sheet = false; let mut del_sheet = false;
        theme::top_bar(ui, "database", |ui| {
            for i in 0..self.book.sheets.len() { let on = i == self.sheet;
                let r = ui.add(egui::Button::new(egui::RichText::new(&self.book.sheets[i].name).font(egui::FontId::new(13.0, theme::semibold())).color(if on { theme::BONE } else { theme::BONE2 })).selected(on).frame_when_inactive(false).min_size(vec2(0.0, 28.0)))
                    .on_hover_text("Right-click to rename or delete");
                if r.clicked() || r.secondary_clicked() { pick_sheet = Some(i); }
                r.context_menu(|ui| { theme::section(ui, "Sheet name"); ui.add(egui::TextEdit::singleline(&mut self.book.sheets[i].name).desired_width(180.0));
                    ui.separator(); if ui.add_enabled(multi, egui::Button::new("Delete sheet")).on_disabled_hover_text("The last sheet can't be deleted").clicked() { del_sheet = true; ui.close(); } });
            }
            if theme::tool_button(ui, "plus", false, "New sheet", "", "").clicked() { new_sheet = true; }
        }, |ui| {
            if theme::primary_button(ui, "export", "Export CSV", "This sheet as a CSV file, with formulas turned into their results").clicked() { self.todo.push("export"); }
            if theme::quiet_button(ui, "Import CSV…", "Adds a CSV file as a new sheet. Dropping a .csv on the window works too").clicked() { self.todo.push("import"); }
            theme::more_menu(ui, "More", |ui| {
                let mut item = |ui: &mut egui::Ui, on: bool, t: &str, id: &'static str| { if ui.add_enabled(on, egui::Button::new(t)).clicked() { self.todo.push(id); ui.close(); } };
                item(ui, true, "Add a row under the selected one", "row"); item(ui, true, "Add a column right of the selected one", "col");
                item(ui, nr > 1, "Delete the selected row", "delrow"); item(ui, nc > 1, "Delete the selected column", "delcol");
                ui.separator(); item(ui, true, "New sheet", "sheet"); item(ui, multi, "Delete this sheet", "delsheet");
            });
        });
        if let Some(i) = pick_sheet { if i != self.sheet { self.sheet = i; self.sel = (0, 0); } } if new_sheet { self.todo.push("sheet"); } if del_sheet { self.todo.push("delsheet"); }
        // formula bar: which cell, its column's name, its value or formula; sort and filter on the right
        egui::Panel::top("db_formula").frame(egui::Frame::new().fill(theme::INK0).inner_margin(egui::Margin { left: 10, right: 10, top: 6, bottom: 4 })).show(ui, |ui| { ui.horizontal(|ui| {
            egui::Frame::new().fill(theme::INK2).corner_radius(5.0).inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| { ui.label(egui::RichText::new(format!("{}{}", col_name(c), r + 1)).monospace().color(theme::BONE)); });
            let focus = std::mem::take(&mut self.focus); let filter = &mut self.filter; let todo = &mut self.todo; let sel = &mut self.sel; let next_focus = &mut self.focus;
            let s = &mut self.book.sheets[self.sheet];
            ui.add(egui::TextEdit::singleline(&mut s.cols[c]).hint_text(format!("Column {} name", col_name(c))).desired_width(130.0)).on_hover_text("Name of the selected column (the header)");
            ui.label(egui::RichText::new("fx").italics().color(theme::BONE3));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add(egui::TextEdit::singleline(filter).hint_text("Filter rows").desired_width(140.0)).on_hover_text("Shows only the rows that contain this text");
                ui.menu_button("Sort ▾", |ui| { if ui.button(format!("Sort by {} A→Z, 1→9", col_name(c))).clicked() { todo.push("az"); ui.close(); } if ui.button(format!("Sort by {} Z→A, 9→1", col_name(c))).clicked() { todo.push("za"); ui.close(); } }).response.on_hover_text("Sort the rows by the selected column");
                let cell = &mut s.rows[r][c]; let e = ui.add(egui::TextEdit::singleline(cell).hint_text("Value, or a formula such as =SUM(A1:A9) or =B2*1.2").desired_width(ui.available_width()).font(egui::FontId::monospace(13.0)));
                if focus { e.request_focus(); }
                if e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) { if r + 1 >= nr { todo.push("row"); } else { sel.0 = r + 1; } *next_focus = true; }
            });
        }); });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::INK0).inner_margin(egui::Margin::same(6))).show(ui, |ui| {
            // arrow keys move the selection while no text field has the keyboard
            if ui.ctx().memory(|m| m.focused().is_none()) { let (dx, dy) = ui.input(|i| (i.key_pressed(egui::Key::ArrowRight) as i32 - i.key_pressed(egui::Key::ArrowLeft) as i32, i.key_pressed(egui::Key::ArrowDown) as i32 - i.key_pressed(egui::Key::ArrowUp) as i32));
                self.sel = ((r as i32 + dy).clamp(0, nr as i32 - 1) as usize, (c as i32 + dx).clamp(0, nc as i32 - 1) as usize); if ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::F2)) { self.focus = true; } }
            let s = self.sh().clone(); let f = self.filter.trim().to_lowercase();
            let rows: Vec<usize> = (0..nr).filter(|r| f.is_empty() || (0..nc).any(|c| s.shown(*r, c).to_lowercase().contains(&f))).collect();
            let (cw, ch, nw) = (126.0, 24.0, 46.0); ui.spacing_mut().item_spacing = vec2(1.0, 1.0); let font = egui::FontId::proportional(13.0); let mut pick = None; let todo = &mut self.todo; let sel = self.sel;
            // right-click menus, as in every spreadsheet
            let row_menu = |ui: &mut egui::Ui, todo: &mut Vec<&'static str>| { if ui.button("Insert row below").clicked() { todo.push("row"); ui.close(); } if ui.add_enabled(nr > 1, egui::Button::new("Delete row")).clicked() { todo.push("delrow"); ui.close(); } };
            let col_menu = |ui: &mut egui::Ui, todo: &mut Vec<&'static str>| { if ui.button("Sort A→Z, 1→9").clicked() { todo.push("az"); ui.close(); } if ui.button("Sort Z→A, 9→1").clicked() { todo.push("za"); ui.close(); } ui.separator();
                if ui.button("Insert column right").clicked() { todo.push("col"); ui.close(); } if ui.add_enabled(nc > 1, egui::Button::new("Delete column")).clicked() { todo.push("delcol"); ui.close(); } };
            egui::ScrollArea::both().auto_shrink([false, false]).show_rows(ui, ch, rows.len() + 2, |ui, range| {
                for i in range { ui.horizontal(|ui| {
                    let (nrect, nresp) = ui.allocate_exact_size(vec2(nw, ch), egui::Sense::click());
                    if i == 0 { for c in 0..nc { let (rect, resp) = ui.allocate_exact_size(vec2(cw, ch), egui::Sense::click()); ui.painter().rect_filled(rect, 0.0, theme::INK2);
                        ui.painter().with_clip_rect(rect).text(rect.left_center() + vec2(6.0, 0.0), egui::Align2::LEFT_CENTER, if s.cols[c].is_empty() { col_name(c) } else { format!("{}  {}", col_name(c), s.cols[c]) }, egui::FontId::new(12.5, theme::semibold()), if c == sel.1 { theme::EMBER_HI } else { theme::BONE2 });
                        if resp.clicked() || resp.secondary_clicked() { pick = Some((sel.0, c, false)); } resp.context_menu(|ui| col_menu(ui, todo)); }
                        let (rect, resp) = ui.allocate_exact_size(vec2(ch + 6.0, ch), egui::Sense::click()); ui.painter().rect_filled(rect, 0.0, if resp.hovered() { theme::INK3 } else { theme::INK1 }); ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "+", egui::FontId::proportional(15.0), theme::BONE2);
                        if resp.on_hover_text("Add a column at the end").clicked() { pick = Some((sel.0, nc - 1, false)); todo.push("col"); }
                        return; }
                    if i == rows.len() + 1 { let w = nc as f32 * (cw + 1.0) - 1.0; let (rect, resp) = ui.allocate_exact_size(vec2(w, ch), egui::Sense::click()); if resp.hovered() { ui.painter().rect_filled(rect, 0.0, theme::INK1); }
                        ui.painter().text(rect.left_center() + vec2(6.0, 0.0), egui::Align2::LEFT_CENTER, "+  New row", egui::FontId::proportional(13.0), if resp.hovered() { theme::BONE } else { theme::BONE3 });
                        if resp.clicked() { pick = Some((nr - 1, sel.1, false)); todo.push("row"); } return; }
                    let r = rows[i - 1]; ui.painter().text(nrect.right_center() - vec2(8.0, 0.0), egui::Align2::RIGHT_CENTER, r + 1, egui::FontId::proportional(11.5), if r == sel.0 { theme::EMBER_HI } else { theme::BONE3 });
                    if nresp.clicked() || nresp.secondary_clicked() { pick = Some((r, sel.1, false)); } nresp.context_menu(|ui| row_menu(ui, todo));
                    for c in 0..nc {
                        let (rect, resp) = ui.allocate_exact_size(vec2(cw, ch), egui::Sense::click()); let on = (r, c) == sel; let text = s.shown(r, c);
                        ui.painter().rect_filled(rect, 0.0, if on { theme::CARD_SEL } else if resp.hovered() { theme::CARD_HOVER } else { theme::INK1 });
                        let number = text.parse::<f64>().is_ok(); let col = if text.starts_with('#') && s.cell(r, c).starts_with('=') { theme::EMBER_HI } else { theme::BONE };
                        let p = ui.painter().with_clip_rect(rect.shrink2(vec2(4.0, 0.0))); if number { p.text(rect.right_center() - vec2(6.0, 0.0), egui::Align2::RIGHT_CENTER, text, font.clone(), col); } else { p.text(rect.left_center() + vec2(6.0, 0.0), egui::Align2::LEFT_CENTER, text, font.clone(), col); }
                        if on { ui.painter().rect_stroke(rect, 0.0, egui::Stroke::new(1.5, theme::EMBER_HI), egui::StrokeKind::Inside); }
                        if resp.clicked() || resp.double_clicked() { pick = Some((r, c, true)); } if resp.secondary_clicked() { pick = Some((r, c, false)); }
                        resp.context_menu(|ui| { row_menu(ui, todo); ui.separator(); col_menu(ui, todo); });
                    }
                }); }
            });
            if let Some((r, c, edit)) = pick { self.sel = (r, c); self.focus = edit; }
        });
        for t in std::mem::take(&mut self.todo) { self.run(t); }
        if self.book != self.seen { self.rev += 1; self.seen = self.book.clone(); }
    }
    fn help(&self) -> &'static str { "Sheets are the tabs in the top bar (+ adds one; right-click a tab to rename or delete it)\nClick a cell and type in the formula bar (fx); Enter goes to the next row. Right-click a cell, row number or column header for insert, delete and sort\nArrow keys move between cells when no text field is active; Enter or F2 starts typing\nFormulas start with = and use cell names: =A1+B2*2, =SUM(A1:A9), =AVG(B1:B5), also MIN, MAX, COUNT\nSort (formula bar) orders the rows by the selected column; Filter hides rows that do not contain the text\nExport CSV (top right) writes the current sheet; Import CSV adds a sheet (dropping a .csv works too)" }
    fn open_path(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool { if p.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "csv" | "tsv")) { self.add_csv(p) } else { false } }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> { if self.book == Book::default() { vec![] } else { vec![("book.json".to_string(), serde_json::to_vec(&self.book).unwrap_or_default())] } }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) { self.book = e.get("book.json").and_then(|b| crate::project::parse(b)).unwrap_or_default(); self.seen = self.book.clone(); self.rev += 1; self.sheet = 0; self.sel = (0, 0); }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool { let rev = self.rev + 1; *self = Database { rev, ..Database::fresh() }; true }
    fn revision(&self) -> Option<u64> { Some(self.rev) }
    fn commands(&self) -> Vec<(String, String)> { [("Add a row", "row"), ("Add a column", "col"), ("Import a CSV file", "import"), ("Export this sheet as CSV", "export"), ("New sheet", "sheet")].iter().map(|(l, i)| (l.to_string(), i.to_string())).collect() }
    fn run_command(&mut self, id: &str) { if let Some(t) = ["row", "col", "import", "export", "sheet"].iter().find(|t| **t == id) { self.todo.push(t); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn formulas_csv_and_sorting() {
        let mut s = sheet_from_csv("t", "name;price;qty\nnail;0,5;10\n\"bolt; big\";2;3\nnote;x;\n"); assert_eq!(s.cols, vec!["name", "price", "qty"]); assert_eq!(s.cell(1, 0), "bolt; big");
        s.rows.push(vec!["=SUM(B1:B3)".into(), "=B1*C1+B2*C2".into(), "=AVG(C1:C2) - (1+1)/4".into()]); s.rows.push(vec!["=A5".into(), "=A1+1".into(), "=NOPE(1)".into()]); s.rows.push(vec!["=A6".into(), "=1/0".into(), "=COUNT(A1:C3)".into()]);
        assert_eq!(s.shown(3, 0), "2.5"); assert_eq!(s.shown(3, 1), "11"); assert_eq!(s.shown(3, 2), "6"); assert_eq!(s.shown(4, 1), "#TEXT"); assert_eq!(s.shown(4, 2), "#NAME"); assert_eq!(s.shown(5, 0), "#LOOP"); assert_eq!(s.shown(5, 1), "#DIV"); assert_eq!(s.shown(5, 2), "4");
        assert_eq!((col_name(0), col_name(25), col_name(26), col_name(27)), ("A".into(), "Z".into(), "AA".into(), "AB".into()));
        let rows = vec![vec!["a,b".to_string(), "say \"hi\"".to_string()], vec!["1".to_string(), String::new()]]; assert_eq!(parse_csv(&write_csv(&rows), ','), rows);
        let mut d = Database::fresh(); d.book.sheets[0] = sheet_from_csv("t", "n\n10\n9\n\nb\n100\n"); d.sel = (0, 0); d.run("az"); assert_eq!(d.book.sheets[0].rows.iter().map(|r| r[0].as_str()).collect::<Vec<_>>(), vec!["9", "10", "100", "b", ""]);
        d.run("col"); d.run("row"); assert_eq!((d.book.sheets[0].cols.len(), d.book.sheets[0].rows.len(), d.sel), (2, 6, (1, 1))); d.run("delcol"); d.run("delrow"); assert_eq!((d.book.sheets[0].cols.len(), d.book.sheets[0].rows.len()), (1, 5));
    }
}
