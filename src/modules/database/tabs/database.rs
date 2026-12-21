use crate::formats::csv::{parse_csv, write_csv};
use crate::{
    modules::{Level, Tab, TabCtx, notify},
    theme,
};
use eframe::egui::{self, vec2};
use formula::Area;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[path = "database/charts.rs"]
mod charts;
#[path = "database/formula.rs"]
pub mod formula;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Sheet {
    name: String,
    cols: Vec<String>,
    rows: Vec<Vec<String>>,
    charts: Vec<charts::Chart>,
}
impl Default for Sheet {
    fn default() -> Self {
        Sheet { name: "Sheet 1".into(), cols: vec![String::new(); 6], rows: vec![vec![String::new(); 6]; 30], charts: vec![] }
    }
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
struct Book {
    sheets: Vec<Sheet>,
}
impl Default for Book {
    fn default() -> Self {
        Book { sheets: vec![Sheet::default()] }
    }
}

pub fn col_name(mut i: usize) -> String {
    let mut s = String::new();
    loop {
        s.insert(0, (b'A' + (i % 26) as u8) as char);
        if i < 26 {
            break;
        }
        i = i / 26 - 1;
    }
    s
}
impl Sheet {
    fn cell(&self, r: usize, c: usize) -> &str {
        self.rows.get(r).and_then(|x| x.get(c)).map_or("", |s| s.as_str())
    }
    pub fn shown(&self, r: usize, c: usize) -> String {
        formula::Book::new(&self.rows).shown(r, c)
    }
    fn fix(&mut self) {
        let n = self.cols.len().max(1);
        self.cols.resize(n, String::new());
        for r in &mut self.rows {
            r.resize(n, String::new());
        }
    }
    fn all_shown(&self) -> Vec<Vec<String>> {
        let book = formula::Book::new(&self.rows);
        (0..self.rows.len()).map(|r| (0..self.cols.len()).map(|c| book.shown(r, c)).collect()).collect()
    }
    fn grow(&mut self, rows: usize, cols: usize) {
        while self.cols.len() < cols.min(200) {
            self.cols.push(String::new());
        }
        self.fix();
        while self.rows.len() < rows.min(100_000) {
            self.rows.push(vec![String::new(); self.cols.len()]);
        }
    }
    fn clear(&mut self, a: Area) {
        for r in a.0.0..=a.1.0 {
            for c in a.0.1..=a.1.1 {
                if let Some(cell) = self.rows.get_mut(r).and_then(|x| x.get_mut(c)) {
                    cell.clear();
                }
            }
        }
    }
    fn copy_text(&self, a: Area) -> String {
        (a.0.0..=a.1.0)
            .map(|r| (a.0.1..=a.1.1).map(|c| self.cell(r, c).replace(['\t', '\n'], " ")).collect::<Vec<_>>().join("\t"))
            .collect::<Vec<_>>()
            .join("\n")
    }
    fn paste(&mut self, at: (usize, usize), text: &str) -> Area {
        let lines: Vec<Vec<&str>> =
            text.trim_end_matches(['\n', '\r']).split('\n').map(|l| l.trim_end_matches('\r').split('\t').collect()).collect();
        let wide = lines.iter().map(Vec::len).max().unwrap_or(1);
        self.grow(at.0 + lines.len(), at.1 + wide);
        for (i, line) in lines.iter().enumerate() {
            for (k, v) in line.iter().enumerate() {
                if let Some(cell) = self.rows.get_mut(at.0 + i).and_then(|x| x.get_mut(at.1 + k)) {
                    *cell = v.to_string();
                }
            }
        }
        (at, ((at.0 + lines.len() - 1).min(self.rows.len() - 1), (at.1 + wide - 1).min(self.cols.len() - 1)))
    }
    fn fill(&mut self, from: Area, to: (usize, usize)) -> Area {
        let down = to.0.saturating_sub(from.1.0) >= to.1.saturating_sub(from.1.1);
        if down && to.0 > from.1.0 {
            for c in from.0.1..=from.1.1 {
                let source: Vec<String> = (from.0.0..=from.1.0).map(|r| self.cell(r, c).to_string()).collect();
                for (k, v) in formula::extend(&source, to.0 - from.1.0, true).into_iter().enumerate() {
                    if let Some(cell) = self.rows.get_mut(from.1.0 + 1 + k).and_then(|x| x.get_mut(c)) {
                        *cell = v;
                    }
                }
            }
            (from.0, (to.0.min(self.rows.len() - 1), from.1.1))
        } else if !down && to.1 > from.1.1 {
            for r in from.0.0..=from.1.0 {
                let source: Vec<String> = (from.0.1..=from.1.1).map(|c| self.cell(r, c).to_string()).collect();
                for (k, v) in formula::extend(&source, to.1 - from.1.1, false).into_iter().enumerate() {
                    if let Some(cell) = self.rows.get_mut(r).and_then(|x| x.get_mut(from.1.1 + 1 + k)) {
                        *cell = v;
                    }
                }
            }
            (from.0, (from.1.0, to.1.min(self.cols.len() - 1)))
        } else {
            from
        }
    }
}
pub fn fmt(v: f64) -> String {
    formula::plain(v)
}

fn caret_end(ctx: &egui::Context, id: egui::Id, text: &str) {
    let mut state = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
    let end = egui::text::CCursor::new(egui::text::CharIndex(text.chars().count()));
    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(end)));
    state.store(ctx, id);
}
fn area(a: (usize, usize), b: (usize, usize)) -> Area {
    ((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0), a.1.max(b.1)))
}
fn inside(a: Area, r: usize, c: usize) -> bool {
    r >= a.0.0 && r <= a.1.0 && c >= a.0.1 && c <= a.1.1
}

fn sheet_from_csv(name: &str, text: &str) -> Sheet {
    let first = text.lines().next().unwrap_or("");
    let count = |c: char| first.matches(c).count();
    let sep = if count('\t') > count(',') && count('\t') >= count(';') {
        '\t'
    } else if count(';') > count(',') {
        ';'
    } else {
        ','
    };
    let mut rows = parse_csv(text, sep);
    let cols = if rows.is_empty() { vec![String::new(); 4] } else { rows.remove(0) };
    let mut s = Sheet { name: name.to_string(), cols, rows, charts: vec![] };
    let w = s.rows.iter().map(|r| r.len()).max().unwrap_or(0).max(s.cols.len());
    s.cols.resize(w, String::new());
    s.fix();
    s
}

#[derive(Clone, Copy, PartialEq)]
enum Drag {
    Select,
    Fill(Area),
    Point((usize, usize)),
}
struct Edit {
    cell: (usize, usize),
    text: String,
    point: Option<(usize, usize)>,
    caret_to_end: bool,
    bar: bool,
    refocus: u8,
}

pub struct Database {
    book: Book,
    hist: crate::ui::history::History<Book>,
    rev: u64,
    sheet: usize,
    sel: (usize, usize),
    anchor: (usize, usize),
    edit: Option<Edit>,
    drag: Option<Drag>,
    filter: String,
    todo: Vec<&'static str>,
    reveal: bool,
}
pub fn new() -> Box<dyn Tab> {
    Box::new(Database::fresh())
}
impl Database {
    fn fresh() -> Database {
        Database {
            book: Book::default(),
            hist: crate::ui::history::History::new(Book::default(), 100),
            rev: 0,
            sheet: 0,
            sel: (0, 0),
            anchor: (0, 0),
            edit: None,
            drag: None,
            filter: String::new(),
            todo: vec![],
            reveal: false,
        }
    }
    fn selection(&self) -> Area {
        area(self.anchor, self.sel)
    }
    fn go(&mut self, to: (usize, usize), extend: bool) {
        self.sel = to;
        if !extend {
            self.anchor = to;
        }
        self.reveal = true;
    }
    fn begin(&mut self, text: Option<String>, bar: bool) {
        let cell = self.sel;
        let current = self.sh().cell(cell.0, cell.1).to_string();
        self.edit = Some(Edit { cell, text: text.unwrap_or(current), point: None, caret_to_end: true, bar, refocus: 0 });
        self.anchor = cell;
    }
    fn commit(&mut self) {
        if let Some(e) = self.edit.take() {
            let s = self.sh();
            s.grow(e.cell.0 + 1, e.cell.1 + 1);
            s.rows[e.cell.0][e.cell.1] = e.text;
        }
    }
    fn commit_and_move(&mut self, dr: i32, dc: i32) {
        let from = self.edit.as_ref().map_or(self.sel, |e| e.cell);
        self.commit();
        let (rows, cols) = {
            let s = self.sh();
            (s.rows.len(), s.cols.len())
        };
        if dr > 0 && from.0 + 1 >= rows {
            self.sh().grow(rows + 1, cols);
        }
        let rows = self.sh().rows.len();
        self.go(((from.0 as i32 + dr).clamp(0, rows as i32 - 1) as usize, (from.1 as i32 + dc).clamp(0, cols as i32 - 1) as usize), false);
    }
    fn sh(&mut self) -> &mut Sheet {
        let i = self.sheet.min(self.book.sheets.len() - 1);
        &mut self.book.sheets[i]
    }
    fn add_csv(&mut self, p: &std::path::Path) -> bool {
        match std::fs::read(p) {
            Ok(b) => {
                let s = sheet_from_csv(
                    &p.file_stem().map_or_else(|| "Sheet".to_string(), |s| s.to_string_lossy().to_string()),
                    &String::from_utf8_lossy(&b),
                );
                if self.book == Book::default() {
                    self.book.sheets[0] = s;
                    self.sheet = 0;
                } else {
                    self.book.sheets.push(s);
                    self.sheet = self.book.sheets.len() - 1;
                }
                self.sel = (0, 0);
                self.anchor = (0, 0);
                self.edit = None;
                true
            }
            Err(e) => {
                notify(Level::Error, format!("Could not read {}: {e}", p.display()));
                false
            }
        }
    }
    fn run(&mut self, what: &str) {
        let (r, c) = self.sel;
        let picked = self.selection();
        match what {
            "undo" => {
                if self.hist.step(&mut self.book, false) {
                    self.rev += 1;
                }
            }
            "redo" => {
                if self.hist.step(&mut self.book, true) {
                    self.rev += 1;
                }
            }
            "clear" => self.sh().clear(picked),
            "filldown" => {
                if picked.1.0 > picked.0.0 {
                    self.sh().fill((picked.0, (picked.0.0, picked.1.1)), (picked.1.0, picked.1.1));
                } else if r > 0 {
                    self.sh().fill(((r - 1, picked.0.1), (r - 1, picked.1.1)), (r, picked.1.1));
                }
            }
            "fillright" => {
                if picked.1.1 > picked.0.1 {
                    self.sh().fill((picked.0, (picked.1.0, picked.0.1)), (picked.0.0, picked.1.1));
                }
            }
            "selall" => {
                let (rows, cols) = {
                    let s = self.sh();
                    (s.rows.len(), s.cols.len())
                };
                self.anchor = (0, 0);
                self.sel = (rows - 1, cols - 1);
            }
            "chart" | "line" | "pie" => {
                let kind = match what {
                    "line" => 1,
                    "pie" => 2,
                    _ => 0,
                };
                let mut a = picked;
                if a.0 == a.1 {
                    let s = self.sh();
                    let last = (0..s.rows.len()).rev().find(|r| s.rows[*r].iter().any(|v| !v.is_empty())).unwrap_or(0);
                    let right = (0..s.cols.len()).rev().find(|c| s.rows.iter().any(|row| !row[*c].is_empty())).unwrap_or(0);
                    a = ((0, 0), (last, right));
                }
                self.sh().charts.push(charts::Chart { kind, area: a, title: String::new(), at: [0.0; 4] });
            }
            "row" => {
                let s = self.sh();
                let n = s.cols.len();
                let at = (r + 1).min(s.rows.len());
                s.rows.insert(at, vec![String::new(); n]);
                self.sel.0 = at;
            }
            "col" => {
                let s = self.sh();
                let at = (c + 1).min(s.cols.len());
                s.cols.insert(at, String::new());
                for row in &mut s.rows {
                    row.insert(at.min(row.len()), String::new());
                }
                self.sel.1 = at;
            }
            "delrow" => {
                let s = self.sh();
                if s.rows.len() > 1 && r < s.rows.len() {
                    s.rows.remove(r);
                }
            }
            "delcol" => {
                let s = self.sh();
                if s.cols.len() > 1 && c < s.cols.len() {
                    s.cols.remove(c);
                    for row in &mut s.rows {
                        if c < row.len() {
                            row.remove(c);
                        }
                    }
                }
            }
            "az" | "za" => {
                let s = self.sh();
                let key = |row: &Vec<String>| row.get(c).cloned().unwrap_or_default();
                s.rows.sort_by(|a, b| {
                    let (x, y) = (key(a), key(b));
                    let o = match (x.trim().parse::<f64>(), y.trim().parse::<f64>()) {
                        (Ok(p), Ok(q)) => p.total_cmp(&q),
                        _ => x.to_lowercase().cmp(&y.to_lowercase()),
                    };
                    match (x.trim().is_empty(), y.trim().is_empty()) {
                        (true, false) => std::cmp::Ordering::Greater,
                        (false, true) => std::cmp::Ordering::Less,
                        _ => {
                            if what == "za" {
                                o.reverse()
                            } else {
                                o
                            }
                        }
                    }
                });
            }
            "sheet" => {
                let n = self.book.sheets.len() + 1;
                self.book.sheets.push(Sheet { name: format!("Sheet {n}"), ..Sheet::default() });
                self.sheet = n - 1;
                self.sel = (0, 0);
                self.anchor = (0, 0);
            }
            "delsheet" => {
                if self.book.sheets.len() > 1 {
                    let i = self.sheet.min(self.book.sheets.len() - 1);
                    self.book.sheets.remove(i);
                    self.sheet = i.saturating_sub(1);
                    self.sel = (0, 0);
                }
            }
            "import" => crate::ui::files::pick("db_csv", || {
                crate::ui::files::Dialog::new().set_title("Open a CSV file as a new sheet").add_filter("Tables", &["csv", "tsv", "txt"])
            }),
            "export" => {
                let s = self.sh().clone();
                let mut rows = vec![s.cols.clone()];
                rows.extend((0..s.rows.len()).map(|r| (0..s.cols.len()).map(|c| s.shown(r, c)).collect::<Vec<_>>()));
                while rows.len() > 1 && rows.last().is_some_and(|r| r.iter().all(|c| c.is_empty())) {
                    rows.pop();
                }
                let name = format!("{}.csv", s.name);
                crate::ui::files::save_bytes(
                    move || {
                        crate::ui::files::Dialog::new()
                            .set_title("Export this sheet as CSV")
                            .add_filter("CSV", &["csv"])
                            .set_file_name(name)
                    },
                    write_csv(&rows).into_bytes(),
                );
            }
            _ => {}
        }
        if matches!(what, "delrow" | "delcol" | "delsheet" | "row" | "col" | "az" | "za") {
            self.anchor = self.sel;
        }
    }
    fn remember(&mut self) {
        if self.edit.is_none() && self.drag.is_none() && self.hist.changed(&self.book) {
            self.hist.record(&self.book);
            self.rev += 1;
        }
    }

    fn keys(&mut self, ctx: &egui::Context) {
        if self.edit.is_some() || ctx.text_edit_focused() {
            return;
        }
        let picked = self.selection();
        let (rows, cols) = {
            let s = self.sh();
            (s.rows.len(), s.cols.len())
        };
        let mut typed = None;
        let mut events = vec![];
        ctx.input(|i| {
            for e in &i.events {
                match e {
                    egui::Event::Text(t) if !i.modifiers.command => typed.get_or_insert_with(String::new).push_str(t),
                    egui::Event::Copy | egui::Event::Cut | egui::Event::Paste(_) => events.push(e.clone()),
                    _ => {}
                }
            }
        });
        for e in events {
            match e {
                egui::Event::Copy => {
                    let t = self.sh().copy_text(picked);
                    ctx.copy_text(t);
                }
                egui::Event::Cut => {
                    let t = self.sh().copy_text(picked);
                    ctx.copy_text(t);
                    self.sh().clear(picked);
                }
                egui::Event::Paste(t) => {
                    let a = self.sh().paste(picked.0, &t);
                    self.anchor = a.0;
                    self.sel = a.1;
                }
                _ => {}
            }
        }
        let (m, pressed) = ctx.input(|i| {
            (
                i.modifiers,
                [
                    egui::Key::ArrowUp,
                    egui::Key::ArrowDown,
                    egui::Key::ArrowLeft,
                    egui::Key::ArrowRight,
                    egui::Key::Enter,
                    egui::Key::Tab,
                    egui::Key::F2,
                    egui::Key::Delete,
                    egui::Key::Backspace,
                    egui::Key::Home,
                    egui::Key::End,
                ]
                .into_iter()
                .filter(|k| i.key_pressed(*k))
                .collect::<Vec<_>>(),
            )
        });
        if m.command {
            ctx.input(|i| {
                for (key, what) in [
                    (egui::Key::Z, if m.shift { "redo" } else { "undo" }),
                    (egui::Key::Y, "redo"),
                    (egui::Key::D, "filldown"),
                    (egui::Key::R, "fillright"),
                    (egui::Key::A, "selall"),
                ] {
                    if i.key_pressed(key) {
                        self.todo.push(what);
                    }
                }
                if i.key_pressed(egui::Key::Semicolon) {
                    typed = Some(formula::show(&formula::Val::Num(
                        {
                            let (y, mo, d) = crate::util::time::today();
                            crate::util::time::days(&format!("{y:04}-{mo:02}-{d:02}")).unwrap_or(0) as f64
                        },
                        formula::Unit::Date,
                    )));
                }
            });
        }
        for key in pressed {
            use egui::Key::*;
            let (r, c) = self.sel;
            let jump = |s: &Sheet, mut r: usize, mut c: usize, dr: i32, dc: i32| {
                let full = |r: usize, c: usize| !s.cell(r, c).is_empty();
                let step = |r: usize, c: usize| {
                    let (a, b) = (r as i32 + dr, c as i32 + dc);
                    (a >= 0 && b >= 0 && (a as usize) < s.rows.len() && (b as usize) < s.cols.len()).then_some((a as usize, b as usize))
                };
                let start = step(r, c).is_some_and(|(a, b)| full(r, c) && full(a, b));
                while let Some((a, b)) = step(r, c) {
                    if start && !full(a, b) {
                        break;
                    }
                    r = a;
                    c = b;
                    if !start && full(a, b) {
                        break;
                    }
                }
                (r, c)
            };
            let arrow = match key {
                ArrowUp => Some((-1, 0)),
                ArrowDown => Some((1, 0)),
                ArrowLeft => Some((0, -1)),
                ArrowRight => Some((0, 1)),
                _ => None,
            };
            if let Some((dr, dc)) = arrow {
                let to = if m.command {
                    jump(self.sh(), r, c, dr, dc)
                } else {
                    ((r as i32 + dr).clamp(0, rows as i32 - 1) as usize, (c as i32 + dc).clamp(0, cols as i32 - 1) as usize)
                };
                self.go(to, m.shift);
                continue;
            }
            match key {
                Enter => self.commit_and_move(if m.shift { -1 } else { 1 }, 0),
                Tab => self.commit_and_move(0, if m.shift { -1 } else { 1 }),
                F2 => self.begin(None, false),
                Delete | Backspace => self.todo.push("clear"),
                Home => self.go(if m.command { (0, 0) } else { (r, 0) }, m.shift),
                End => self.go(if m.command { (rows - 1, cols - 1) } else { (r, cols - 1) }, m.shift),
                _ => {}
            }
        }
        if let Some(t) = typed.filter(|t| !t.is_empty()) {
            // The cell editor appears in the same frame as the first key: it takes that frame's text here, or the letter is typed twice.
            ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Text(_))));
            self.begin(Some(t), false);
        }
    }
}
impl Database {
    fn view(&mut self, ui: &mut egui::Ui) {
        if let Some(p) = crate::ui::files::take("db_csv") {
            self.add_csv(&p);
        }
        if self.book.sheets.is_empty() {
            self.book.sheets.push(Sheet::default());
        }
        self.sheet = self.sheet.min(self.book.sheets.len() - 1);
        self.sh().fix();
        let (nr, nc) = {
            let s = self.sh();
            (s.rows.len(), s.cols.len())
        };
        self.sel = (self.sel.0.min(nr.saturating_sub(1)), self.sel.1.min(nc - 1));
        let (_r, _c) = self.sel;
        self.anchor = (self.anchor.0.min(nr.saturating_sub(1)), self.anchor.1.min(nc - 1));
        let multi = self.book.sheets.len() > 1;
        let mut pick_sheet = None;
        let mut new_sheet = false;
        let mut del_sheet = false;
        theme::top_bar(
            ui,
            "database",
            |ui| {
                for i in 0..self.book.sheets.len() {
                    let on = i == self.sheet;
                    let r = ui
                        .add(
                            crate::theme::kit::Button::new(
                                egui::RichText::new(&self.book.sheets[i].name)
                                    .font(egui::FontId::new(crate::theme::text::BODY, theme::semibold()))
                                    .color(if on { theme::TEXT } else { theme::TEXT_SECONDARY }),
                            )
                            .selected(on)
                            .frame_when_inactive(false)
                            .min_size(vec2(0.0, 28.0)),
                        )
                        .on_hover_text("Right-click to rename or delete");
                    if r.clicked() || r.secondary_clicked() {
                        pick_sheet = Some(i);
                    }
                    r.context_menu(|ui| {
                        theme::section(ui, "Sheet name");
                        ui.add(crate::theme::kit::TextEdit::singleline(&mut self.book.sheets[i].name).desired_width(180.0));
                        ui.separator();
                        if crate::theme::btn_if(ui, multi, crate::theme::danger("Delete sheet"))
                            .on_disabled_hover_text("The last sheet can't be deleted")
                            .clicked()
                        {
                            del_sheet = true;
                            ui.close();
                        }
                    });
                }
                if theme::tool_button(ui, "plus", false, "New sheet", "", "").clicked() {
                    new_sheet = true;
                }
            },
            |ui| {
                if theme::primary_button(
                    ui,
                    "export",
                    "Export",
                    "A CSV file. This sheet as a CSV file, with formulas turned into their results",
                )
                .clicked()
                {
                    self.todo.push("export");
                }
                if theme::quiet_button(ui, "Import CSV…", "Adds a CSV file as a new sheet. Dropping a .csv on the window works too")
                    .clicked()
                {
                    self.todo.push("import");
                }
                theme::more_menu(ui, "More", |ui| {
                    for (what, label) in [
                        ("undo", "Undo   Ctrl+Z"),
                        ("redo", "Redo   Ctrl+Y"),
                        ("filldown", "Fill down   Ctrl+D"),
                        ("fillright", "Fill right   Ctrl+R"),
                    ] {
                        if crate::theme::btn_any(ui, label).clicked() {
                            self.todo.push(what);
                            ui.close();
                        }
                    }
                    ui.separator();
                    let mut item = |ui: &mut egui::Ui, on: bool, t: &str, id: &'static str| {
                        if ui
                            .add_enabled(on, crate::theme::kit::Button::new(t))
                            .on_disabled_hover_text(match id {
                                "delrow" => "The last row has to stay",
                                "delcol" => "The last column has to stay",
                                _ => "The only sheet has to stay",
                            })
                            .clicked()
                        {
                            self.todo.push(id);
                            ui.close();
                        }
                    };
                    item(ui, true, "Add a row under the selected one", "row");
                    item(ui, true, "Add a column right of the selected one", "col");
                    item(ui, nr > 1, "Delete the selected row", "delrow");
                    item(ui, nc > 1, "Delete the selected column", "delcol");
                    ui.separator();
                    item(ui, true, "New sheet", "sheet");
                    item(ui, multi, "Delete this sheet", "delsheet");
                });
            },
        );
        if let Some(i) = pick_sheet {
            if i != self.sheet {
                self.commit();
                self.sheet = i;
                self.sel = (0, 0);
                self.anchor = (0, 0);
            }
        }
        if new_sheet {
            self.todo.push("sheet");
        }
        if del_sheet {
            self.todo.push("delsheet");
        }
        let editing = self.edit.is_some();
        if editing {
            let (esc, enter, back, tab, untab) = ui.ctx().input_mut(|i| {
                (
                    i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
                    i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
                    i.consume_key(egui::Modifiers::SHIFT, egui::Key::Enter),
                    i.consume_key(egui::Modifiers::NONE, egui::Key::Tab),
                    i.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab),
                )
            });
            let ctx = ui.ctx().clone();
            let drop_focus = || {
                if let Some(f) = ctx.memory(|m| m.focused()) {
                    ctx.memory_mut(|m| m.surrender_focus(f));
                }
            };
            if esc {
                self.edit = None;
                drop_focus();
            } else if enter || back {
                self.commit_and_move(if back { -1 } else { 1 }, 0);
                drop_focus();
            } else if tab || untab {
                self.commit_and_move(0, if untab { -1 } else { 1 });
                drop_focus();
            }
        } else {
            let ctx = ui.ctx().clone();
            self.keys(&ctx);
        }
        for t in std::mem::take(&mut self.todo) {
            self.run(t);
        }
        self.sheet = self.sheet.min(self.book.sheets.len() - 1);
        self.sh().fix();
        let (nr, nc) = {
            let s = self.sh();
            (s.rows.len(), s.cols.len())
        };
        self.sel = (self.sel.0.min(nr - 1), self.sel.1.min(nc - 1));
        self.anchor = (self.anchor.0.min(nr - 1), self.anchor.1.min(nc - 1));
        let (r, c) = self.sel;
        let bar_rect = egui::Panel::top("db_formula")
            .frame(egui::Frame::new().fill(theme::BACKGROUND).inner_margin(egui::Margin { left: 10, right: 10, top: 6, bottom: 4 }))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let picked = self.selection();
                    let label = if picked.0 == picked.1 {
                        formula::name_of(r, c)
                    } else {
                        format!("{}:{}", formula::name_of(picked.0.0, picked.0.1), formula::name_of(picked.1.0, picked.1.1))
                    };
                    egui::Frame::new().fill(theme::DOCK).corner_radius(5.0).inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| {
                        ui.label(egui::RichText::new(label).monospace().color(theme::TEXT));
                    });
                    let i = self.sheet;
                    ui.add(
                        crate::theme::kit::TextEdit::singleline(&mut self.book.sheets[i].cols[c])
                            .hint_text(format!("Column {} name", col_name(c)))
                            .desired_width(120.0),
                    )
                    .on_hover_text("Name of the selected column (the header)");
                    crate::theme::kit::menu_button(ui, "fx", |ui| {
                        ui.set_min_width(260.0);
                        egui::ScrollArea::vertical().max_height(300.0).min_scrolled_height(240.0).show(ui, |ui| {
                            for (name, example) in formula::FUNCTIONS {
                                if crate::theme::btn_any(ui, format!("{name}    {example}")).clicked() {
                                    self.begin(Some(format!("={name}(")), true);
                                    ui.close();
                                }
                            }
                        });
                    })
                    .response
                    .on_hover_text("Functions");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add(crate::theme::kit::TextEdit::singleline(&mut self.filter).hint_text("Filter rows").desired_width(110.0))
                            .on_hover_text("Shows only the rows that contain this text");
                        crate::theme::kit::menu_button(ui, "Sort ▾", |ui| {
                            if crate::theme::btn_any(ui, format!("Sort by {} A→Z, 1→9", col_name(c))).clicked() {
                                self.todo.push("az");
                                ui.close();
                            }
                            if crate::theme::btn_any(ui, format!("Sort by {} Z→A, 9→1", col_name(c))).clicked() {
                                self.todo.push("za");
                                ui.close();
                            }
                        })
                        .response
                        .on_hover_text("Sort the rows by the selected column");
                        crate::theme::kit::menu_button(ui, "Chart ▾", |ui| {
                            for (what, label) in [("chart", "Bar chart"), ("line", "Line chart"), ("pie", "Pie chart")] {
                                if crate::theme::btn_any(ui, label).clicked() {
                                    self.todo.push(what);
                                    ui.close();
                                }
                            }
                        })
                        .response
                        .on_hover_text("Chart the selected cells: names in the first column, headings in the first row");
                        if picked.0 != picked.1 {
                            let s = &self.book.sheets[i];
                            let book = formula::Book::new(&s.rows);
                            let numbers: Vec<(f64, formula::Unit)> = (picked.0.0..=picked.1.0)
                                .flat_map(|r| (picked.0.1..=picked.1.1).map(move |c| (r, c)))
                                .filter_map(|(r, c)| match book.value(r, c) {
                                    Ok(formula::Val::Num(n, u)) => Some((n, u)),
                                    _ => None,
                                })
                                .collect();
                            if !numbers.is_empty() && numbers.iter().all(|x| x.1 == numbers[0].1) && numbers[0].1 != formula::Unit::Date {
                                let sum: f64 = numbers.iter().map(|x| x.0).sum();
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Sum {}  ·  Average {}  ·  {}",
                                        formula::show(&formula::Val::Num(sum, numbers[0].1)),
                                        formula::show(&formula::Val::Num(sum / numbers.len() as f64, numbers[0].1)),
                                        numbers.len()
                                    ))
                                    .small()
                                    .color(theme::TEXT_SECONDARY),
                                );
                            }
                        }
                        let id = egui::Id::unique("db_bar");
                        let mut text = match &self.edit {
                            Some(e) => e.text.clone(),
                            None => self.book.sheets[i].cell(r, c).to_string(),
                        };
                        if let Some(e) = &mut self.edit
                            && e.bar
                            && e.refocus > 0
                        {
                            ui.memory_mut(|m| m.request_focus(id));
                            caret_end(ui.ctx(), id, &text);
                            ui.ctx().request_repaint();
                            if !ui.input(|i| i.pointer.any_down()) {
                                e.refocus -= 1;
                            }
                        }
                        let out = ui.add(
                            crate::theme::kit::TextEdit::singleline(&mut text)
                                .id(id)
                                .lock_focus(true)
                                .hint_text("Value, or a formula such as =SUM(A1:A9) or =B2*1.2")
                                .desired_width(ui.available_width().max(120.0))
                                .font(egui::FontId::monospace(crate::theme::text::BODY)),
                        );
                        if (out.gained_focus() || out.changed()) && self.edit.is_none() {
                            self.begin(Some(text.clone()), true);
                            if let Some(e) = &mut self.edit {
                                e.caret_to_end = false;
                            }
                        }
                        if let Some(e) = &mut self.edit {
                            if out.has_focus() {
                                e.bar = true;
                            }
                            if out.changed() {
                                e.text = text;
                                e.point = None;
                            }
                        }
                    });
                })
                .response
                .rect
            })
            .inner;
        let grid_rect = egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::BACKGROUND).inner_margin(egui::Margin::same(6)))
            .show(ui, |ui| {
                let s = self.sh().clone();
                let book = formula::Book::new(&s.rows);
                let f = self.filter.trim().to_lowercase();
                let sheet_at = self.sheet;
                let origin = std::cell::Cell::new(egui::Pos2::ZERO);
                let rows: Vec<usize> =
                    (0..nr).filter(|r| f.is_empty() || (0..nc).any(|c| book.shown(*r, c).to_lowercase().contains(&f))).collect();
                let (cw, ch, nw) = (126.0, 24.0, 46.0);
                ui.spacing_mut().item_spacing = vec2(1.0, 1.0);
                let font = egui::FontId::proportional(crate::theme::text::BODY);
                let (pressed, down, shift, pointer) =
                    ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down(), i.modifiers.shift, i.pointer.interact_pos()));
                let selection = self.selection();
                let sel = self.sel;
                let mut cells: Vec<((usize, usize), egui::Rect)> = vec![];
                let mut press = None;
                let mut twice = None;
                let mut menu_at = None;
                let todo = &mut self.todo;
                let row_menu = |ui: &mut egui::Ui, todo: &mut Vec<&'static str>| {
                    if crate::theme::btn(ui, "Insert row below").clicked() {
                        todo.push("row");
                        ui.close();
                    }
                    if crate::theme::btn_if(ui, nr > 1, crate::theme::danger("Delete row"))
                        .on_disabled_hover_text("The last row has to stay")
                        .clicked()
                    {
                        todo.push("delrow");
                        ui.close();
                    }
                };
                let col_menu = |ui: &mut egui::Ui, todo: &mut Vec<&'static str>| {
                    if crate::theme::btn(ui, "Sort A→Z, 1→9").clicked() {
                        todo.push("az");
                        ui.close();
                    }
                    if crate::theme::btn(ui, "Sort Z→A, 9→1").clicked() {
                        todo.push("za");
                        ui.close();
                    }
                    ui.separator();
                    if crate::theme::btn(ui, "Insert column right").clicked() {
                        todo.push("col");
                        ui.close();
                    }
                    if crate::theme::btn_if(ui, nc > 1, crate::theme::danger("Delete column"))
                        .on_disabled_hover_text("The last column has to stay")
                        .clicked()
                    {
                        todo.push("delcol");
                        ui.close();
                    }
                };
                let mut head_pick: Option<Area> = None;
                let mut add: Option<(&'static str, (usize, usize))> = None;
                let last_view = egui::Id::unique("db_rows_in_view");
                let mut area_scroll = egui::ScrollArea::both()
                    .auto_shrink([false, false])
                    .id_salt(("db_grid", self.sheet))
                    .scroll_source(egui::scroll_area::ScrollSource { drag: egui::scroll_area::DragScroll::Never, ..Default::default() });
                if std::mem::take(&mut self.reveal)
                    && let Some(at) = rows.iter().position(|x| *x == sel.0)
                    && let Some((from, to)) = ui.data(|d| d.get_temp::<(usize, usize)>(last_view))
                    && (at + 1 <= from || at + 3 >= to)
                {
                    let page = to.saturating_sub(from);
                    let first = if at + 1 <= from { at } else { (at + 4).saturating_sub(page) };
                    area_scroll = area_scroll.vertical_scroll_offset(first as f32 * (ch + 1.0));
                }
                area_scroll.show_rows(ui, ch, rows.len() + 2, |ui, range| {
                    ui.data_mut(|d| d.insert_temp(last_view, (range.start, range.end)));
                    origin.set(ui.cursor().min - vec2(0.0, range.start as f32 * (ch + 1.0)));
                    for i in range {
                        ui.horizontal(|ui| {
                            let (nrect, nresp) = crate::theme::kit::hand_drawn(ui, vec2(nw, ch), egui::Sense::click(), "Row number");
                            if i == 0 {
                                for c in 0..nc {
                                    let (rect, resp) =
                                        crate::theme::kit::hand_drawn(ui, vec2(cw, ch), egui::Sense::click(), "Column header");
                                    let on = c >= selection.0.1 && c <= selection.1.1;
                                    ui.painter().rect_filled(rect, 0.0, theme::DOCK);
                                    ui.painter().with_clip_rect(rect.intersect(ui.clip_rect())).text(
                                        rect.left_center() + vec2(6.0, 0.0),
                                        egui::Align2::LEFT_CENTER,
                                        if s.cols[c].is_empty() { col_name(c) } else { format!("{}  {}", col_name(c), s.cols[c]) },
                                        egui::FontId::new(crate::theme::text::BODY, theme::semibold()),
                                        if on { theme::ACCENT } else { theme::TEXT_SECONDARY },
                                    );
                                    if resp.clicked() {
                                        head_pick = Some(((0, if shift { sel.1 } else { c }), (nr - 1, c)));
                                    }
                                    if resp.secondary_clicked() {
                                        head_pick = Some(((sel.0, c), (sel.0, c)));
                                    }
                                    resp.context_menu(|ui| col_menu(ui, todo));
                                }
                                let (rect, resp) =
                                    crate::theme::kit::hand_drawn(ui, vec2(ch + 6.0, ch), egui::Sense::click(), "Add column");
                                ui.painter().rect_filled(rect, 0.0, if resp.hovered() { theme::CONTROL } else { theme::FIELD });
                                ui.painter().text(
                                    rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    "+",
                                    egui::FontId::proportional(crate::theme::text::ICON),
                                    theme::TEXT_SECONDARY,
                                );
                                if resp.on_hover_text("Add a column at the end").clicked() {
                                    add = Some(("col", (sel.0, nc - 1)));
                                }
                                return;
                            }
                            if i == rows.len() + 1 {
                                let w = nc as f32 * (cw + 1.0) - 1.0;
                                let (rect, resp) = crate::theme::kit::hand_drawn(ui, vec2(w, ch), egui::Sense::click(), "New row");
                                if resp.hovered() {
                                    ui.painter().rect_filled(rect, 0.0, theme::FIELD);
                                }
                                ui.painter().text(
                                    rect.left_center() + vec2(6.0, 0.0),
                                    egui::Align2::LEFT_CENTER,
                                    "+  New row",
                                    egui::FontId::proportional(crate::theme::text::BODY),
                                    if resp.hovered() { theme::TEXT } else { theme::TEXT_MUTED },
                                );
                                if resp.clicked() {
                                    add = Some(("row", (nr - 1, sel.1)));
                                }
                                return;
                            }
                            let r = rows[i - 1];
                            ui.painter().text(
                                nrect.right_center() - vec2(8.0, 0.0),
                                egui::Align2::RIGHT_CENTER,
                                r + 1,
                                egui::FontId::proportional(crate::theme::text::BODY),
                                if r >= selection.0.0 && r <= selection.1.0 { theme::ACCENT } else { theme::TEXT_MUTED },
                            );
                            if nresp.clicked() {
                                head_pick = Some(((if shift { sel.0 } else { r }, 0), (r, nc - 1)));
                            }
                            if nresp.secondary_clicked() {
                                head_pick = Some(((r, sel.1), (r, sel.1)));
                            }
                            nresp.context_menu(|ui| row_menu(ui, todo));
                            for c in 0..nc {
                                let (rect, resp) = crate::theme::kit::hand_drawn(ui, vec2(cw, ch), egui::Sense::click(), "Cell");
                                cells.push(((r, c), rect));
                                if !ui.is_rect_visible(rect) {
                                    continue;
                                }
                                let text = book.shown(r, c);
                                ui.painter().rect_filled(
                                    rect,
                                    0.0,
                                    if inside(selection, r, c) {
                                        theme::SELECTED
                                    } else if resp.hovered() {
                                        theme::CONTROL
                                    } else {
                                        theme::FIELD
                                    },
                                );
                                let number = matches!(book.value(r, c), Ok(formula::Val::Num(..)));
                                let col = if text.starts_with('#') && s.cell(r, c).starts_with('=') { theme::ACCENT } else { theme::TEXT };
                                let p = ui.painter().with_clip_rect(rect.shrink2(vec2(4.0, 0.0)).intersect(ui.clip_rect()));
                                if number {
                                    p.text(rect.right_center() - vec2(6.0, 0.0), egui::Align2::RIGHT_CENTER, text, font.clone(), col);
                                } else {
                                    p.text(rect.left_center() + vec2(6.0, 0.0), egui::Align2::LEFT_CENTER, text, font.clone(), col);
                                }
                                if (r, c) == sel {
                                    ui.painter().rect_stroke(rect, 0.0, egui::Stroke::new(1.5, theme::ACCENT), egui::StrokeKind::Inside);
                                }
                                if pressed && resp.is_pointer_button_down_on() {
                                    press = Some((r, c));
                                }
                                if resp.double_clicked() {
                                    twice = Some((r, c));
                                }
                                if resp.secondary_clicked() {
                                    menu_at = Some((r, c));
                                }
                                resp.context_menu(|ui| {
                                    for (what, label) in [
                                        ("clear", "Clear"),
                                        ("filldown", "Fill down"),
                                        ("fillright", "Fill right"),
                                        ("chart", "Chart these cells"),
                                    ] {
                                        if crate::theme::btn_any(ui, label).clicked() {
                                            todo.push(what);
                                            ui.close();
                                        }
                                    }
                                    ui.separator();
                                    row_menu(ui, todo);
                                    ui.separator();
                                    col_menu(ui, todo);
                                });
                            }
                        });
                    }
                });
                let over_chart = charts::float(ui, &mut self.book.sheets[sheet_at], origin.get(), (cw + 1.0, ch + 1.0), nw + 1.0);
                if pressed && pointer.is_some_and(|q| over_chart.iter().any(|r| r.contains(q) && ui.clip_rect().contains(q))) {
                    press = None;
                }
                #[cfg(test)]
                ui.data_mut(|d| d.insert_temp(egui::Id::unique("db_cells_for_tests"), cells.clone()));
                if let Some((a, b)) = head_pick {
                    self.commit();
                    self.anchor = a;
                    self.sel = b;
                }
                if let Some((what, at)) = add {
                    self.commit();
                    self.sel = at;
                    self.anchor = at;
                    self.todo.push(what);
                }
                if let Some(at) = menu_at
                    && !inside(selection, at.0, at.1)
                {
                    self.commit();
                    self.go(at, false);
                    self.reveal = false;
                }
                let clip = ui.clip_rect();
                let hover = pointer
                    .filter(|q| !over_chart.iter().any(|r| r.contains(*q)))
                    .and_then(|q| cells.iter().find(|x| x.1.contains(q) && clip.contains(q)).map(|x| x.0));
                let outline = |cells: &[((usize, usize), egui::Rect)], a: Area| {
                    cells.iter().filter(|x| inside(a, x.0.0, x.0.1)).map(|x| x.1).reduce(|a, b| a.union(b))
                };
                let selected_rect = outline(&cells, self.selection());
                let knob = selected_rect.map(|r| egui::Rect::from_center_size(r.right_bottom() - vec2(1.0, 1.0), vec2(8.0, 8.0)));
                let on_knob = knob.zip(pointer).is_some_and(|(k, q)| k.expand(3.0).contains(q) && clip.contains(q));
                if on_knob || matches!(self.drag, Some(Drag::Fill(_))) {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
                }
                if pressed && on_knob {
                    self.commit();
                    if let Some(f) = ui.ctx().memory(|m| m.focused()) {
                        ui.ctx().memory_mut(|m| m.surrender_focus(f));
                    }
                    self.anchor = self.sel.min(self.anchor);
                    self.drag = Some(Drag::Fill(self.selection()));
                } else if let Some(at) = press {
                    let pointing =
                        self.edit.as_ref().is_some_and(|e| e.cell != at && (e.point.is_some() || formula::wants_reference(&e.text)));
                    if pointing {
                        if let Some(e) = &mut self.edit {
                            let from = e.point.map_or(e.text.len(), |_| {
                                e.text.rfind(['=', '+', '-', '*', '/', '^', '&', '(', ',', ';', '<', '>']).map_or(e.text.len(), |k| k + 1)
                            });
                            e.text.truncate(from);
                            e.text.push_str(&formula::name_of(at.0, at.1));
                            e.point = Some(at);
                            e.caret_to_end = true;
                            e.refocus = 3;
                        }
                        self.drag = Some(Drag::Point(at));
                    } else if self.edit.as_ref().is_none_or(|e| e.cell != at) {
                        self.commit();
                        if let Some(f) = ui.ctx().memory(|m| m.focused()) {
                            ui.ctx().memory_mut(|m| m.surrender_focus(f));
                        }
                        if shift {
                            self.sel = at;
                        } else {
                            self.sel = at;
                            self.anchor = at;
                        }
                        self.drag = Some(Drag::Select);
                    }
                }
                if let Some(at) = hover
                    && down
                {
                    match self.drag {
                        Some(Drag::Select) => self.sel = at,
                        Some(Drag::Point(from)) if at != from => {
                            if let Some(e) = &mut self.edit {
                                let cut = e
                                    .text
                                    .rfind(['=', '+', '-', '*', '/', '^', '&', '(', ',', ';', '<', '>'])
                                    .map_or(e.text.len(), |k| k + 1);
                                e.text.truncate(cut);
                                let a = area(from, at);
                                e.text.push_str(&format!("{}:{}", formula::name_of(a.0.0, a.0.1), formula::name_of(a.1.0, a.1.1)));
                                e.caret_to_end = true;
                                e.refocus = 3;
                            }
                        }
                        _ => {}
                    }
                }
                if let Some(Drag::Fill(from)) = self.drag
                    && let Some(at) = hover
                    && let Some(rect) = outline(&cells, (from.0, (at.0.max(from.1.0), at.1.max(from.1.1))))
                {
                    ui.painter().with_clip_rect(clip).rect_stroke(
                        rect,
                        0.0,
                        egui::Stroke::new(1.5, theme::DECORATION),
                        egui::StrokeKind::Inside,
                    );
                }
                if !down {
                    if let Some(Drag::Fill(from)) = self.drag
                        && let Some(at) = hover
                    {
                        let done = self.sh().fill(from, at);
                        self.anchor = done.0;
                        self.sel = done.1;
                    }
                    self.drag = None;
                }
                if let Some(at) = twice
                    && self.edit.is_none()
                {
                    self.sel = at;
                    self.begin(None, false);
                }
                let painter = ui.painter().with_clip_rect(clip);
                let source = match &self.edit {
                    Some(e) => e.text.clone(),
                    None => self.book.sheets[self.sheet].cell(self.sel.0, self.sel.1).to_string(),
                };
                for (k, a) in formula::references(&source).into_iter().enumerate().take(24) {
                    let colour = [
                        theme::INFO,
                        theme::DECORATION,
                        crate::theme::GROUP_7,
                        theme::SUCCESS,
                        crate::theme::GROUP_6,
                        crate::theme::GROUP_1,
                    ][k % 6];
                    if let Some(rect) = outline(&cells, a) {
                        painter.rect_filled(rect, 0.0, colour.gamma_multiply(0.12));
                        painter.rect_stroke(rect, 0.0, egui::Stroke::new(1.5, colour), egui::StrokeKind::Inside);
                    }
                }
                if let Some(rect) = selected_rect
                    && self.selection().0 != self.selection().1
                {
                    painter.rect_stroke(rect, 0.0, egui::Stroke::new(1.0, theme::ACCENT), egui::StrokeKind::Inside);
                }
                if let Some(k) = knob {
                    painter.rect_filled(k, 1.0, theme::ACCENT);
                }
                if let Some(e) = &mut self.edit
                    && !e.bar
                    && let Some((_, rect)) = cells.iter().find(|x| x.0 == e.cell)
                {
                    let id = egui::Id::unique("db_cell_edit");
                    if !ui.memory(|m| m.has_focus(id)) {
                        ui.memory_mut(|m| m.request_focus(id));
                    }
                    if std::mem::take(&mut e.caret_to_end) || e.refocus > 0 {
                        caret_end(ui.ctx(), id, &e.text);
                    }
                    if e.refocus > 0 {
                        ui.ctx().request_repaint();
                        if !ui.input(|i| i.pointer.any_down()) {
                            e.refocus -= 1;
                        }
                    }
                    let wide = rect.width().max(
                        ui.painter()
                            .layout_no_wrap(e.text.clone(), egui::FontId::monospace(crate::theme::text::BODY), theme::TEXT)
                            .size()
                            .x
                            + 18.0,
                    );
                    if ui
                        .put(
                            egui::Rect::from_min_size(rect.min, vec2(wide, rect.height())),
                            crate::theme::kit::TextEdit::singleline(&mut e.text)
                                .id(id)
                                .lock_focus(true)
                                .font(egui::FontId::monospace(crate::theme::text::BODY))
                                .background_color(theme::BACKGROUND)
                                .margin(egui::Margin::symmetric(6, 3)),
                        )
                        .changed()
                    {
                        e.point = None;
                    }
                }
                ui.max_rect()
            })
            .inner;
        if self.edit.is_some()
            && ui.input(|i| {
                i.pointer.primary_pressed()
                    && i.pointer.interact_pos().is_some_and(|q| !grid_rect.contains(q) && !bar_rect.expand(8.0).contains(q))
            })
            && !egui::Popup::is_any_open(ui.ctx())
        {
            self.commit();
        }
        for t in std::mem::take(&mut self.todo) {
            self.run(t);
        }
        self.remember();
    }
}
impl Tab for Database {
    fn undo_step(&mut self, redo: bool) -> bool {
        self.todo.push(if redo { "redo" } else { "undo" });
        true
    }
    fn forge_files(&mut self, stem: &str, _cx: &mut TabCtx) -> Vec<crate::auto_export::ForgeFile> {
        if self.book == Book::default() {
            return vec![];
        }
        self.book
            .sheets
            .iter()
            .map(|s| {
                let names: Vec<String> =
                    s.cols.iter().enumerate().map(|(i, c)| if c.is_empty() { col_name(i) } else { c.clone() }).collect();
                let rows: Vec<serde_json::Value> = s
                    .all_shown()
                    .into_iter()
                    .filter(|r| r.iter().any(|c| !c.is_empty()))
                    .map(|r| serde_json::Value::Object(names.iter().cloned().zip(r.into_iter().map(serde_json::Value::String)).collect()))
                    .collect();
                let sheet: String =
                    s.name.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' { c } else { '_' }).collect();
                crate::auto_export::ForgeFile::new(
                    "docs",
                    format!("{stem} {sheet}.json"),
                    serde_json::to_vec_pretty(&rows).unwrap_or_default(),
                )
            })
            .collect()
    }
    fn id(&self) -> &'static str {
        "database"
    }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        let row = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        self.book.sheets = vec![Sheet {
            name: "Shop items".into(),
            cols: row(&["Item", "Kind", "Price", "Stock", "Value", "Unlocks"]),
            rows: vec![
                row(&["Silk ribbon", "Gift", "40", "6", "=C1*D1", "Mira, chapter 2"]),
                row(&["Old photograph", "Key item", "0", "1", "=C2*D2", "Hal's story"]),
                row(&["Red dress", "Outfit", "220", "1", "=C3*D3", "Gallery 4"]),
                row(&["Ferry ticket", "Key item", "15", "10", "=C4*D4", "Ending B"]),
                row(&["Whisky, 12 yr", "Gift", "65", "4", "=C5*D5", "Theo"]),
                row(&["Rain coat", "Outfit", "90", "2", "=C6*D6", "Gallery 2"]),
                row(&["Total", "", "", "=SUM(D1:D6)", "=SUM(E1:E6)", ""]),
            ],
            charts: vec![],
        }];
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        self.view(ui);
    }
    fn help(&self) -> &'static str {
        "Click a cell and type: Enter moves down, Tab moves right, Esc cancels, F2 edits what is there. Shift+arrows or dragging selects a range; Ctrl+C / X / V copy and paste tables, also to and from other spreadsheets\nWhile typing a formula (=...), click or drag over cells to write them in. The cells a formula uses are outlined in colour\nDrag the small square at the corner of the selection to carry numbers, dates, names, \"Level 1\" or formulas on. Ctrl+D fills down, Ctrl+R right, $A$1 keeps a reference still\nMoney ($ € £ ¥), percentages and dates are recognised and keep their unit; adding two currencies shows #UNIT\nFunctions: SUM AVERAGE MIN MAX COUNT COUNTA MEDIAN IF AND OR NOT ROUND ABS INT SQRT MOD POWER SUMIF COUNTIF AVERAGEIF VLOOKUP CONCAT LEN UPPER LOWER TRIM LEFT RIGHT TODAY\nChart: select the cells (names in the first column, headings in the first row) and press Chart\nCtrl+Z / Y undo and redo; Ctrl+; types today's date; Ctrl+arrows jump to the end of a block"
    }
    fn open_path(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool {
        if p.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "csv" | "tsv")) {
            self.add_csv(p)
        } else {
            false
        }
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        crate::modules::json_entry("book.json", &self.book, &Book::default())
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        self.book = e.get("book.json").and_then(|b| crate::project::parse(b)).unwrap_or_default();
        self.hist.sync(&self.book);
        self.hist.clear();
        self.edit = None;
        self.rev += 1;
        self.sheet = 0;
        self.sel = (0, 0);
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool {
        let rev = self.rev + 1;
        *self = Database { rev, ..Database::fresh() };
        true
    }
    fn revision(&self) -> Option<u64> {
        Some(self.rev)
    }
    fn commands(&self) -> Vec<(String, String)> {
        [
            ("Add a row", "row"),
            ("Add a column", "col"),
            ("Import a CSV file", "import"),
            ("Export this sheet as CSV", "export"),
            ("New sheet", "sheet"),
        ]
        .iter()
        .map(|(l, i)| (l.to_string(), i.to_string()))
        .collect()
    }
    fn run_command(&mut self, id: &str) {
        if let Some(t) = ["row", "col", "import", "export", "sheet"].iter().find(|t| **t == id) {
            self.todo.push(t);
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/database/tabs/database/tests.rs"]
mod tests;
