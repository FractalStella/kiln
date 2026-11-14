//! Scribe: a document editor. The text is Markdown; the page on the right shows it laid out, with the page header and footer.
//! Exports Markdown and a print-ready HTML page (print it to PDF from any browser; the header and footer repeat on every sheet).
use super::md;
use crate::{tabs::{fd, notify, Level, Tab, TabCtx}, theme};
use eframe::egui::{self, vec2, Color32};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)] #[serde(default)]
struct Doc { title: String, header: String, footer: String, text: String, page_numbers: bool }
pub struct Scribe { doc: Doc, seen: Doc, rev: u64, /** 0 write, 1 both, 2 read */ view: u8, /** selection in characters */ sel: Option<std::ops::Range<usize>>, todo: Vec<&'static str> }
pub fn new() -> Box<dyn Tab> { Box::new(Scribe { doc: Doc::default(), seen: Doc::default(), rev: 0, view: 1, sel: None, todo: vec![] }) }

fn byte_at(s: &str, ch: usize) -> usize { s.char_indices().nth(ch).map_or(s.len(), |(i, _)| i) }
impl Scribe {
    /// Put `pre` and `post` around the selection (or at the cursor).
    fn wrap(&mut self, pre: &str, post: &str) {
        let n = self.doc.text.chars().count(); let r = self.sel.clone().unwrap_or(n..n); let (a, b) = (byte_at(&self.doc.text, r.start), byte_at(&self.doc.text, r.end));
        self.doc.text.insert_str(b, post); self.doc.text.insert_str(a, pre);
    }
    /// Start the cursor's line with `prefix`, replacing a heading mark that is already there.
    fn line_prefix(&mut self, prefix: &str) {
        let n = self.doc.text.chars().count(); let at = byte_at(&self.doc.text, self.sel.clone().map_or(n, |r| r.start)); let start = self.doc.text[..at].rfind('\n').map_or(0, |i| i + 1);
        let rest = &self.doc.text[start..]; let old = if prefix.starts_with('#') { rest.bytes().take_while(|b| *b == b'#').count() } else { 0 }; let old = if old > 0 && rest[old..].starts_with(' ') { old + 1 } else { 0 };
        self.doc.text.replace_range(start..start + old, prefix);
    }
    fn html(&self) -> String {
        let d = &self.doc; let title = if d.title.trim().is_empty() { "Document" } else { d.title.trim() };
        format!("<!doctype html><html><head><meta charset=\"utf-8\"><title>{t}</title><style>\nbody{{font:12pt/1.55 Georgia,serif;color:#1c1c1c;max-width:42em;margin:3em auto;padding:0 1.5em}}\nh1,h2,h3,h4{{font-family:Helvetica,Arial,sans-serif;line-height:1.2}}\npre,code{{background:#f0efec;font-size:.9em}}pre{{padding:.8em;overflow:auto}}blockquote{{border-left:3px solid #bbb;margin-left:0;padding-left:1em;color:#555}}\n.hd,.ft{{color:#777;font:9pt Helvetica,Arial,sans-serif}}.hd{{border-bottom:1px solid #ccc;padding-bottom:.4em;margin-bottom:2em}}.ft{{border-top:1px solid #ccc;padding-top:.4em;margin-top:2em}}\n@media print{{body{{margin:0 auto}}.hd{{position:fixed;top:0;left:0;right:0}}.ft{{position:fixed;bottom:0;left:0;right:0}}main{{margin:3em 0}}}}\n</style></head><body>\n{hd}<main>\n{body}</main>\n{ft}</body></html>\n",
            t = md::esc(title), hd = if d.header.trim().is_empty() { String::new() } else { format!("<div class=\"hd\">{}</div>\n", md::esc(d.header.trim())) }, body = md::to_html(&md::parse(&d.text)),
            ft = if d.footer.trim().is_empty() { String::new() } else { format!("<div class=\"ft\">{}</div>\n", md::esc(d.footer.trim())) })
    }
    fn file_name(&self, ext: &str) -> String { let n: String = self.doc.title.trim().chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' { c } else { '_' }).collect(); format!("{}.{ext}", if n.is_empty() { "document" } else { &n }) }
    fn run(&mut self, what: &str) {
        match what {
            "h1" => self.line_prefix("# "), "h2" => self.line_prefix("## "), "h3" => self.line_prefix("### "), "list" => self.line_prefix("- "), "num" => self.line_prefix("1. "), "quote" => self.line_prefix("> "),
            "bold" => self.wrap("**", "**"), "italic" => self.wrap("*", "*"), "code" => self.wrap("`", "`"),
            "md" => { let (name, bytes) = (self.file_name("md"), self.doc.text.clone().into_bytes()); fd::save_bytes(move || rfd::FileDialog::new().set_title("Export Markdown").add_filter("Markdown", &["md"]).set_file_name(name), bytes); }
            "html" => { let (name, bytes) = (self.file_name("html"), self.html().into_bytes()); fd::save_bytes(move || rfd::FileDialog::new().set_title("Export HTML (print it to PDF from a browser)").add_filter("Web page", &["html"]).set_file_name(name), bytes); }
            "import" => fd::pick("scribe_md", || rfd::FileDialog::new().set_title("Open a Markdown or text file").add_filter("Text", &["md", "markdown", "txt"])),
            _ => {}
        }
    }
    fn load_text(&mut self, p: &std::path::Path) -> bool {
        match std::fs::read_to_string(p) { Ok(t) => { self.doc.text = t; self.doc.title = p.file_stem().map_or_else(String::new, |s| s.to_string_lossy().to_string()); true } Err(e) => { notify(Level::Error, format!("Could not read {}: {e}", p.display())); false } }
    }
    fn page(&self, ui: &mut egui::Ui) {
        let (paper, ink, soft) = (Color32::from_rgb(254, 240, 226), Color32::from_rgb(33, 26, 25), Color32::from_rgb(146, 138, 130));
        egui::ScrollArea::vertical().id_salt("scribe_page").auto_shrink([false, false]).show(ui, |ui| {
            let w = ui.available_width().min(760.0); let side = ((ui.available_width() - w) * 0.5).max(0.0);
            ui.horizontal_top(|ui| { ui.add_space(side); ui.vertical(|ui| { ui.set_width(w); ui.add_space(8.0);
                egui::Frame::new().fill(paper).corner_radius(3.0).inner_margin(egui::Margin::symmetric(48, 36)).show(ui, |ui| {
                    ui.set_width(w - 96.0); ui.set_min_height(560.0);
                    let small = |ui: &mut egui::Ui, t: &str| { ui.label(egui::RichText::new(t).size(11.0).color(soft)); };
                    if !self.doc.header.trim().is_empty() { small(ui, self.doc.header.trim()); ui.add_space(4.0); let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), egui::Sense::hover()); ui.painter().rect_filled(r, 0.0, Color32::from_rgb(217, 205, 193)); ui.add_space(14.0); }
                    md::show(ui, &md::parse(&self.doc.text), &md::Look { size: 15.0, ink, soft, accent: Color32::from_rgb(196, 84, 24), panel: Color32::from_rgb(240, 226, 213) });
                    if !self.doc.footer.trim().is_empty() || self.doc.page_numbers { ui.add_space(18.0); let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), egui::Sense::hover()); ui.painter().rect_filled(r, 0.0, Color32::from_rgb(217, 205, 193)); ui.add_space(4.0);
                        ui.horizontal(|ui| { small(ui, self.doc.footer.trim()); if self.doc.page_numbers { ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| small(ui, "1")); } }); }
                });
                ui.add_space(16.0); }); });
        });
    }
}
impl Tab for Scribe {
    fn id(&self) -> &'static str { "scribe" }
    fn title(&self) -> &'static str { "SCRIBE" }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        if let Some(p) = fd::take("scribe_md") { self.load_text(&p); }
        egui::Panel::top("scribe_top").frame(theme::bar_card()).show(ui, |ui| { ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.doc.title).hint_text("Untitled document").desired_width(200.0).font(egui::FontId::new(14.0, theme::semibold())));
            ui.separator();
            for (label, id, tip) in [("H1", "h1", "Big heading"), ("H2", "h2", "Heading"), ("H3", "h3", "Small heading"), ("B", "bold", "Bold"), ("I", "italic", "Italic"), ("List", "list", "Bulleted list"), ("1. 2.", "num", "Numbered list"), ("Quote", "quote", "Quote"), ("Code", "code", "Code")] { if ui.button(label).on_hover_text(tip).clicked() { self.todo.push(id); } }
            ui.separator();
            for (i, label) in ["Write", "Both", "Read"].iter().enumerate() { ui.selectable_value(&mut self.view, i as u8, *label); }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.menu_button("Export", |ui| { if ui.button("Markdown (.md)").clicked() { self.todo.push("md"); ui.close(); } if ui.button("Web page (.html), for printing or PDF").clicked() { self.todo.push("html"); ui.close(); } });
                if ui.button("Import…").on_hover_text("Open a Markdown or text file into this document").clicked() { self.todo.push("import"); }
                let words = self.doc.text.split_whitespace().count(); ui.label(egui::RichText::new(format!("{words} {}", if words == 1 { "word" } else { "words" })).color(theme::BONE3));
            });
        }); });
        egui::Panel::left("scribe_left").default_size(210.0).size_range(160.0..=340.0).frame(theme::card()).show(ui, |ui| theme::fixed_panel(ui, |ui| {
            let head = |ui: &mut egui::Ui, t: &str| { ui.label(egui::RichText::new(t).font(egui::FontId::new(13.0, theme::semibold())).color(theme::BONE)); ui.add_space(2.0); };
            head(ui, "Page");
            ui.label(egui::RichText::new("Header").color(theme::BONE2)); ui.add(egui::TextEdit::singleline(&mut self.doc.header).hint_text("Top of every page").desired_width(f32::INFINITY));
            ui.label(egui::RichText::new("Footer").color(theme::BONE2)); ui.add(egui::TextEdit::singleline(&mut self.doc.footer).hint_text("Bottom of every page").desired_width(f32::INFINITY));
            ui.checkbox(&mut self.doc.page_numbers, "Page number in the footer");
            ui.add_space(10.0); head(ui, "Outline");
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let heads: Vec<(u8, String)> = md::parse(&self.doc.text).into_iter().filter_map(|b| if let md::Block::Heading(l, t) = b { Some((l, t)) } else { None }).collect();
                if heads.is_empty() { ui.label(egui::RichText::new("Headings show up here. Start a line with # for one.").small().color(theme::BONE3)); }
                for (l, t) in heads { ui.horizontal(|ui| { ui.add_space((l.saturating_sub(1)) as f32 * 10.0); ui.label(egui::RichText::new(t).color(if l == 1 { theme::BONE } else { theme::BONE2 })); }); }
            });
        }));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::INK0)).show(ui, |ui| {
            let editor = |ui: &mut egui::Ui, s: &mut Self| {
                egui::ScrollArea::vertical().id_salt("scribe_edit").auto_shrink([false, false]).show(ui, |ui| {
                    egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 12)).show(ui, |ui| {
                        let out = egui::TextEdit::multiline(&mut s.doc.text).desired_width(f32::INFINITY).desired_rows(28).frame(egui::Frame::NONE).font(egui::FontId::monospace(13.5)).hint_text("Start writing.\n\n# Heading\n**bold**, *italic*, `code`\n- a list").show(ui);
                        if let Some(r) = out.cursor_range { let r = r.as_sorted_char_range(); s.sel = Some(r.start.0..r.end.0); }
                    });
                });
            };
            match self.view { 0 => editor(ui, self), 2 => self.page(ui), _ => { ui.columns(2, |c| { editor(&mut c[0], self); self.page(&mut c[1]); }); } }
        });
        for t in std::mem::take(&mut self.todo) { self.run(t); }
        if self.doc != self.seen { self.rev += 1; self.seen = self.doc.clone(); }
    }
    fn help(&self) -> &'static str { "Write in Markdown on the left; the page on the right shows the result\n# Heading   ## Smaller heading   **bold**   *italic*   `code`   - list   1. numbered   > quote   --- line\nThe buttons in the top bar add these marks at the cursor or around the selection\nPage header and footer are set in the left panel and repeat on every printed page\nExport: Markdown, or a web page that prints cleanly (print it to PDF from a browser)" }
    fn open_path(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool { if p.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "md" | "markdown" | "txt")) { self.load_text(p) } else { false } }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> { if self.doc == Doc::default() { vec![] } else { vec![("doc.json".to_string(), serde_json::to_vec(&self.doc).unwrap_or_default())] } }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) { self.doc = e.get("doc.json").and_then(|b| crate::project::parse(b)).unwrap_or_default(); self.seen = self.doc.clone(); self.rev += 1; self.sel = None; }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool { self.doc = Doc::default(); self.seen = Doc::default(); self.rev += 1; self.sel = None; true }
    fn revision(&self) -> Option<u64> { Some(self.rev) }
    fn commands(&self) -> Vec<(String, String)> { [("Export document as Markdown", "md"), ("Export document as a web page", "html"), ("Import a Markdown or text file", "import")].iter().map(|(l, i)| (l.to_string(), i.to_string())).collect() }
    fn run_command(&mut self, id: &str) { if let Some(t) = ["md", "html", "import"].iter().find(|t| **t == id) { self.todo.push(t); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn marks_go_where_the_cursor_is() {
        let mut s = Scribe { doc: Doc { text: "héllo world\nsecond".into(), ..Doc::default() }, seen: Doc::default(), rev: 0, view: 1, sel: Some(6..11), todo: vec![] };
        s.wrap("**", "**"); assert_eq!(s.doc.text, "héllo **world**\nsecond");
        s.sel = Some(18..18); s.line_prefix("# "); assert_eq!(s.doc.text, "héllo **world**\n# second"); s.line_prefix("## "); assert_eq!(s.doc.text, "héllo **world**\n## second");
        s.doc.header = "Draft <1>".into(); let h = s.html(); assert!(h.contains("<h2>second</h2>") && h.contains("Draft &lt;1&gt;") && h.contains("<b>world</b>"));
    }
}
