//! Playtest: tester feedback and bugs in one list. Each report has a kind, severity and status, the build and tester, steps to
//! reproduce, notes and screenshots. Reports can be sent to the Board as cards and exported as Markdown or CSV.
use crate::{tabs::{fd, mailbox, notify, office::csv::write_csv, Level, Tab, TabCtx}, theme};
use eframe::egui::{self, vec2, Color32, Rect};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::Arc};

const KINDS: [&str; 4] = ["Bug", "Feedback", "Idea", "Crash"];
const SEVERITY: [&str; 4] = ["Low", "Normal", "High", "Blocker"];
const STATUS: [&str; 4] = ["New", "Confirmed", "Fixed", "Won't fix"];

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)] #[serde(default)]
struct Report { id: u32, title: String, kind: u8, severity: u8, status: u8, build: String, tester: String, steps: String, notes: String, shots: Vec<u32>, date: String, sent: bool }
impl Default for Report { fn default() -> Self { Report { id: 0, title: String::new(), kind: 0, severity: 1, status: 0, build: String::new(), tester: String::new(), steps: String::new(), notes: String::new(), shots: vec![], date: String::new(), sent: false } } }
#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)] #[serde(default)]
struct Doc { reports: Vec<Report>, next: u32, next_shot: u32 }
struct Shot { png: Arc<Vec<u8>>, rgba: Arc<Vec<u8>>, w: u32, h: u32, tex: Option<egui::TextureHandle> }

pub struct Playtest { doc: Doc, seen: Doc, rev: u64, shots: HashMap<u32, Shot>, sel: Option<u32>, filter: String, kind_f: Option<u8>, status_f: Option<u8>, view: Option<u32>, todo: Vec<&'static str> }
pub fn new() -> Box<dyn Tab> { Box::new(Playtest::fresh()) }
fn today() -> String { let (y, m, d) = crate::tabs::desk::today(); format!("{y:04}-{m:02}-{d:02}") }
fn sev_col(s: u8) -> Color32 { [theme::BONE3, theme::BONE2, theme::WARN, theme::DANGER][(s as usize).min(3)] }

impl Playtest {
    fn fresh() -> Playtest { Playtest { doc: Doc::default(), seen: Doc::default(), rev: 0, shots: HashMap::new(), sel: None, filter: String::new(), kind_f: None, status_f: None, view: None, todo: vec![] } }
    fn cur(&mut self) -> Option<&mut Report> { let id = self.sel?; self.doc.reports.iter_mut().find(|r| r.id == id) }
    fn shown(&self) -> Vec<usize> {
        let f = self.filter.trim().to_lowercase();
        (0..self.doc.reports.len()).filter(|k| { let r = &self.doc.reports[*k]; self.kind_f.is_none_or(|x| r.kind == x) && self.status_f.is_none_or(|x| r.status == x)
            && (f.is_empty() || r.title.to_lowercase().contains(&f) || r.notes.to_lowercase().contains(&f) || r.tester.to_lowercase().contains(&f) || r.build.to_lowercase().contains(&f)) }).collect()
    }
    fn add_shot(&mut self, w: u32, h: u32, rgba: Vec<u8>) {
        let Some(id) = self.sel else { notify(Level::Info, "Pick or add a report first, then add its screenshot"); return };
        self.doc.next_shot += 1; let n = self.doc.next_shot; let png = crate::project::png(w, h, &rgba, image::ExtendedColorType::Rgba8).unwrap_or_default();
        self.shots.insert(n, Shot { png: Arc::new(png), rgba: Arc::new(rgba), w, h, tex: None }); if let Some(r) = self.doc.reports.iter_mut().find(|r| r.id == id) { r.shots.push(n); }
    }
    fn add_shot_file(&mut self, p: &std::path::Path) -> bool { match std::fs::read(p).ok().and_then(|b| crate::project::decode_rgba(&b)) { Some((w, h, px)) => { self.add_shot(w, h, px); true } None => false } }
    fn markdown(&self) -> String {
        let mut o = String::from("# Playtest reports\n\n");
        for r in &self.doc.reports { o += &format!("## {} {}\n\n- Kind: {}\n- Severity: {}\n- Status: {}\n- Build: {}\n- Tester: {}\n- Date: {}\n\n", if r.title.is_empty() { "Untitled" } else { &r.title }, "", KINDS[r.kind as usize % 4], SEVERITY[r.severity as usize % 4], STATUS[r.status as usize % 4], r.build, r.tester, r.date);
            if !r.steps.trim().is_empty() { o += &format!("Steps to reproduce:\n\n{}\n\n", r.steps.trim()); } if !r.notes.trim().is_empty() { o += &format!("{}\n\n", r.notes.trim()); } }
        o
    }
    fn csv(&self) -> String { let mut rows = vec![["Title", "Kind", "Severity", "Status", "Build", "Tester", "Date", "Steps", "Notes", "Screenshots"].iter().map(|s| s.to_string()).collect::<Vec<_>>()];
        for r in &self.doc.reports { rows.push(vec![r.title.clone(), KINDS[r.kind as usize % 4].into(), SEVERITY[r.severity as usize % 4].into(), STATUS[r.status as usize % 4].into(), r.build.clone(), r.tester.clone(), r.date.clone(), r.steps.clone(), r.notes.clone(), r.shots.len().to_string()]); } write_csv(&rows) }
    /// Post a report to the Board, which turns it into a card in its first column.
    fn send(&mut self, k: usize) {
        let r = &self.doc.reports[k]; let text = format!("{}\n\n**Severity:** {}  **Build:** {}  **Tester:** {}\n\n{}{}", KINDS[r.kind as usize % 4], SEVERITY[r.severity as usize % 4], r.build, r.tester, if r.steps.trim().is_empty() { String::new() } else { format!("Steps:\n{}\n\n", r.steps.trim()) }, r.notes.trim());
        let label = if r.kind == 0 || r.kind == 3 { "Bug" } else { "" }; mailbox::post("board", "card", serde_json::json!({ "title": if r.title.is_empty() { "Playtest report" } else { r.title.as_str() }, "text": text, "label": label, "priority": if r.severity >= 2 { 2 } else { 1 } }).to_string());
        self.doc.reports[k].sent = true;
    }
    fn run(&mut self, what: &str) {
        match what {
            "new" => { self.doc.next += 1; let id = self.doc.next; self.doc.reports.insert(0, Report { id, title: "New report".into(), date: today(), ..Report::default() }); self.sel = Some(id); }
            "delete" => { if let Some(id) = self.sel.take() { if let Some(k) = self.doc.reports.iter().position(|r| r.id == id) { let r = self.doc.reports.remove(k); for s in r.shots { self.shots.remove(&s); } } } }
            "shot" => fd::pick_many("pt_shots", || rfd::FileDialog::new().set_title("Screenshots for this report").add_filter("Pictures", &["png", "jpg", "jpeg", "webp"])),
            "paste" => match arboard::Clipboard::new().and_then(|mut c| c.get_image()) { Ok(i) => { let (w, h) = (i.width as u32, i.height as u32); self.add_shot(w, h, i.bytes.into_owned()); } Err(_) => notify(Level::Info, "There is no picture on the clipboard") },
            "send" => { if let Some(id) = self.sel { if let Some(k) = self.doc.reports.iter().position(|r| r.id == id) { self.send(k); notify(Level::Success, "Sent to the Board as a card (open Kiln Board to see it)"); } } }
            "sendall" => { let ks: Vec<usize> = (0..self.doc.reports.len()).filter(|k| !self.doc.reports[*k].sent && self.doc.reports[*k].status < 2).collect(); let n = ks.len(); for k in ks { self.send(k); } notify(Level::Success, format!("Sent {n} open {} to the Board", if n == 1 { "report" } else { "reports" })); }
            "md" => { let b = self.markdown().into_bytes(); fd::save_bytes(|| rfd::FileDialog::new().set_title("Export reports as Markdown").add_filter("Markdown", &["md"]).set_file_name("playtest.md"), b); }
            "csv" => { let b = self.csv().into_bytes(); fd::save_bytes(|| rfd::FileDialog::new().set_title("Export reports as CSV").add_filter("CSV", &["csv"]).set_file_name("playtest.csv"), b); }
            _ => {}
        }
    }
    fn tex(&mut self, ctx: &egui::Context, id: u32) -> Option<egui::TextureHandle> { let s = self.shots.get_mut(&id)?; Some(s.tex.get_or_insert_with(|| ctx.load_texture(format!("pt_{id}"), egui::ColorImage::from_rgba_unmultiplied([s.w as usize, s.h as usize], &s.rgba), egui::TextureOptions::LINEAR)).clone()) }
}
impl Tab for Playtest {
    fn id(&self) -> &'static str { "playtest" }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        let r = |id: u32, t: &str, kind: u8, sev: u8, st: u8, tester: &str, steps: &str| Report { id, title: t.into(), kind, severity: sev, status: st, build: "0.4.2".into(), tester: tester.into(), steps: steps.into(), date: "2026-11-12".into(), ..Report::default() };
        self.doc.reports = vec![r(1, "Choice timer keeps running in the menu", 0, 2, 0, "Rae", "1. Reach the storm choice\n2. Open the menu\n3. The timer runs out behind it"), r(2, "Mira's blink loops twice on chapter start", 0, 1, 1, "Rae", "Load chapter 3 from the gallery"),
            r(3, "Text box covers the bar sign", 1, 0, 0, "Dee", "Bar scene, evening"), r(4, "Want a skip-seen-text option", 2, 1, 0, "Dee", ""), r(5, "Footsteps too loud on carpet", 1, 1, 2, "Kit", "Bedroom, walk to the window")];
        self.doc.next = 6; self.sel = Some(1);
    }
    fn title(&self) -> &'static str { "PLAYTEST" }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        let ctx = ui.ctx().clone();
        if let Some(ps) = fd::take_many("pt_shots") { for p in ps { self.add_shot_file(&p); } }
        egui::Panel::top("pt_top").frame(theme::bar_card()).show(ui, |ui| { ui.horizontal_wrapped(|ui| {
            if ui.add(egui::Button::new(egui::RichText::new("+ Report").strong().color(theme::INK0)).fill(theme::EMBER)).on_hover_text("Ctrl+N is the file; this adds one report").clicked() { self.todo.push("new"); }
            ui.separator(); ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("Search reports").desired_width(170.0));
            egui::ComboBox::from_id_salt("pt_kind").width(96.0).selected_text(self.kind_f.map_or("Any kind", |k| KINDS[k as usize])).show_ui(ui, |ui| { ui.selectable_value(&mut self.kind_f, None, "Any kind"); for (i, k) in KINDS.iter().enumerate() { ui.selectable_value(&mut self.kind_f, Some(i as u8), *k); } });
            egui::ComboBox::from_id_salt("pt_status").width(104.0).selected_text(self.status_f.map_or("Any status", |k| STATUS[k as usize])).show_ui(ui, |ui| { ui.selectable_value(&mut self.status_f, None, "Any status"); for (i, k) in STATUS.iter().enumerate() { ui.selectable_value(&mut self.status_f, Some(i as u8), *k); } });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.menu_button("Export", |ui| { if ui.button("Markdown…").clicked() { self.todo.push("md"); ui.close(); } if ui.button("CSV…").clicked() { self.todo.push("csv"); ui.close(); } });
                if ui.button("Send open reports to Board").on_hover_text("Every report that is New or Confirmed and not sent yet becomes a card").clicked() { self.todo.push("sendall"); }
                let open = self.doc.reports.iter().filter(|r| r.status < 2).count(); ui.label(egui::RichText::new(format!("{open} open · {} total", self.doc.reports.len())).color(theme::BONE3));
            });
        }); });
        egui::Panel::left("pt_list").default_size(340.0).size_range(260.0..=520.0).frame(theme::card()).show(ui, |ui| theme::fixed_panel(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let shown = self.shown(); if shown.is_empty() { ui.label(egui::RichText::new(if self.doc.reports.is_empty() { "No reports yet. Press + Report when a tester tells you something." } else { "No report matches the filters." }).color(theme::BONE3)); }
                for k in shown { let r = &self.doc.reports[k]; let on = self.sel == Some(r.id);
                    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), egui::Sense::click()); let p = ui.painter();
                    p.rect_filled(rect, 6.0, if on { theme::CARD_SEL } else if resp.hovered() { theme::INK2 } else { theme::INK1 }); p.rect_filled(Rect::from_min_size(rect.min + vec2(0.0, 8.0), vec2(3.0, rect.height() - 16.0)), 1.5, sev_col(r.severity));
                    let clip = p.with_clip_rect(rect.shrink(4.0)); clip.text(rect.min + vec2(14.0, 16.0), egui::Align2::LEFT_CENTER, if r.title.is_empty() { "Untitled" } else { &r.title }, egui::FontId::new(14.0, theme::semibold()), if r.status >= 2 { theme::BONE3 } else { theme::BONE });
                    clip.text(rect.min + vec2(14.0, 36.0), egui::Align2::LEFT_CENTER, format!("{} · {} · {}{}{}", KINDS[r.kind as usize % 4], STATUS[r.status as usize % 4], r.date, if r.shots.is_empty() { String::new() } else { format!(" · {} shot{}", r.shots.len(), if r.shots.len() == 1 { "" } else { "s" }) }, if r.sent { " · on Board" } else { "" }), egui::FontId::proportional(12.0), theme::BONE3);
                    if resp.clicked() { self.sel = Some(r.id); } ui.add_space(4.0); }
            });
        }));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::INK0).inner_margin(egui::Margin::same(16))).show(ui, |ui| {
            let Some(id) = self.sel.filter(|id| self.doc.reports.iter().any(|r| r.id == *id)) else { ui.centered_and_justified(|ui| { ui.label(egui::RichText::new("Pick a report on the left, or add one.").color(theme::BONE3)); }); return };
            let shots = self.doc.reports.iter().find(|r| r.id == id).map(|r| r.shots.clone()).unwrap_or_default();
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let Some(r) = self.cur() else { return }; let lab = |ui: &mut egui::Ui, t: &str| { ui.label(egui::RichText::new(t).color(theme::BONE2)); };
                ui.add(egui::TextEdit::singleline(&mut r.title).hint_text("What happened, in a few words").desired_width(f32::INFINITY).font(egui::FontId::new(18.0, theme::semibold())));
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    lab(ui, "Kind"); for (i, k) in KINDS.iter().enumerate() { ui.selectable_value(&mut r.kind, i as u8, *k); } ui.add_space(12.0);
                    lab(ui, "Severity"); egui::ComboBox::from_id_salt("pt_sev").width(90.0).selected_text(SEVERITY[r.severity as usize % 4]).show_ui(ui, |ui| { for (i, k) in SEVERITY.iter().enumerate() { ui.selectable_value(&mut r.severity, i as u8, *k); } });
                    lab(ui, "Status"); egui::ComboBox::from_id_salt("pt_st").width(100.0).selected_text(STATUS[r.status as usize % 4]).show_ui(ui, |ui| { for (i, k) in STATUS.iter().enumerate() { ui.selectable_value(&mut r.status, i as u8, *k); } });
                });
                ui.horizontal(|ui| { lab(ui, "Build"); ui.add(egui::TextEdit::singleline(&mut r.build).hint_text("0.3.1").desired_width(110.0)); lab(ui, "Tester"); ui.add(egui::TextEdit::singleline(&mut r.tester).desired_width(150.0)); lab(ui, "Date"); ui.add(egui::TextEdit::singleline(&mut r.date).desired_width(96.0)); });
                ui.add_space(8.0); lab(ui, "Steps to reproduce"); ui.add(egui::TextEdit::multiline(&mut r.steps).hint_text("1. Start a new game\n2. ...").desired_rows(4).desired_width(f32::INFINITY));
                ui.add_space(6.0); lab(ui, "Notes"); ui.add(egui::TextEdit::multiline(&mut r.notes).hint_text("What the tester said, what you think it is").desired_rows(4).desired_width(f32::INFINITY));
                ui.add_space(10.0);
                ui.horizontal(|ui| { lab(ui, "Screenshots"); if ui.button("Add…").clicked() { self.todo.push("shot"); } if ui.button("Paste").on_hover_text("A picture from the clipboard").clicked() { self.todo.push("paste"); } });
                let mut drop = None; ui.horizontal_wrapped(|ui| { for s in &shots { if let Some(t) = self.tex(&ui.ctx().clone(), *s) { let sz = t.size_vec2(); let h = 120.0; let r = ui.add(egui::Image::new(&t).fit_to_exact_size(vec2(sz.x / sz.y * h, h)).sense(egui::Sense::click())).on_hover_text("Click to view large; right-click to remove"); if r.clicked() { self.view = Some(*s); } r.context_menu(|ui| { if ui.button("Remove screenshot").clicked() { drop = Some(*s); ui.close(); } }); } } });
                if let Some(s) = drop { if let Some(r) = self.cur() { r.shots.retain(|x| *x != s); } self.shots.remove(&s); }
                ui.add_space(14.0);
                ui.horizontal(|ui| { if ui.button("Send to Board").on_hover_text("Becomes a card in the Board's first column").clicked() { self.todo.push("send"); } if ui.button(egui::RichText::new("Delete report").color(theme::DANGER)).clicked() { self.todo.push("delete"); } });
            });
        });
        if let Some(s) = self.view { let mut open = true; if let Some(t) = self.tex(&ctx, s) { egui::Window::new("Screenshot").open(&mut open).resizable(true).default_size([900.0, 560.0]).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(&ctx, |ui| { ui.add(egui::Image::new(&t).shrink_to_fit()); }); } if !open { self.view = None; } }
        if ctx.memory(|m| m.focused().is_none()) && ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))) || i.modifiers.command && i.key_pressed(egui::Key::V)) { self.todo.push("paste"); }
        for t in std::mem::take(&mut self.todo) { self.run(t); }
        if self.doc != self.seen { self.rev += 1; self.seen = self.doc.clone(); }
    }
    fn help(&self) -> &'static str { "+ Report adds a report; fill in what happened, how to make it happen again, and how bad it is\nScreenshots: Add, drop pictures on the window, or paste with Ctrl+V\nSend to Board turns a report into a card; Send open reports sends every new or confirmed one\nExport writes all reports as Markdown or CSV" }
    fn open_path_active(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool { if self.sel.is_some() && p.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg" | "webp")) { let ok = self.add_shot_file(p); if ok { self.rev += 1; } ok } else { false } }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> { if self.doc == Doc::default() { return vec![]; } let mut out = vec![("reports.json".to_string(), serde_json::to_vec(&self.doc).unwrap_or_default())]; for (id, s) in &self.shots { out.push((format!("shot/{id}.png"), s.png.to_vec())); } out }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let rev = self.rev + 1; *self = Playtest { rev, ..Playtest::fresh() }; self.doc = e.get("reports.json").and_then(|b| crate::project::parse(b)).unwrap_or_default();
        for r in &self.doc.reports { for s in &r.shots { if let Some((w, h, px)) = e.get(&format!("shot/{s}.png")).and_then(|b| crate::project::decode_rgba(b)) { self.shots.insert(*s, Shot { png: Arc::new(e[&format!("shot/{s}.png")].clone()), rgba: Arc::new(px), w, h, tex: None }); } } }
        self.seen = self.doc.clone();
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool { let rev = self.rev + 1; *self = Playtest { rev, ..Playtest::fresh() }; true }
    fn revision(&self) -> Option<u64> { Some(self.rev) }
    fn commands(&self) -> Vec<(String, String)> { [("Add a report", "new"), ("Send open reports to Board", "sendall"), ("Export reports as Markdown", "md"), ("Export reports as CSV", "csv")].iter().map(|(l, i)| (l.to_string(), i.to_string())).collect() }
    fn run_command(&mut self, id: &str) { if let Some(t) = ["new", "sendall", "md", "csv"].iter().find(|t| **t == id) { self.todo.push(t); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn reports_filter_export_and_reach_the_board() {
        let mut p = Playtest::fresh(); p.run("new"); p.run("new"); let a = p.doc.reports[0].id; p.sel = Some(a);
        { let r = p.cur().unwrap(); r.title = "Crash in shop".into(); r.kind = 3; r.severity = 3; r.steps = "Open shop".into(); }
        p.add_shot(1, 1, vec![9, 9, 9, 255]); assert_eq!(p.doc.reports[0].shots.len(), 1);
        p.kind_f = Some(3); assert_eq!(p.shown(), vec![0]); p.kind_f = None; p.filter = "shop".into(); assert_eq!(p.shown().len(), 1);
        assert!(p.markdown().contains("## Crash in shop") && p.markdown().contains("Steps to reproduce:\n\nOpen shop")); assert!(p.csv().starts_with("Title,Kind"));
        let _ = mailbox::take("board"); p.run("send"); let m = mailbox::take("board"); assert_eq!(m.len(), 1); let v: serde_json::Value = serde_json::from_str(&m[0].1).unwrap(); assert_eq!((v["title"].as_str(), v["label"].as_str(), v["priority"].as_u64()), (Some("Crash in shop"), Some("Bug"), Some(2)));
        assert!(p.doc.reports[0].sent); p.run("delete"); assert_eq!(p.doc.reports.len(), 1); assert!(p.shots.is_empty());
    }
}
