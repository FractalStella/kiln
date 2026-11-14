//! Present: slides written in Markdown, a presenter view, and export as one self-contained web page.
use super::md;
use crate::{tabs::{fd, Tab, TabCtx}, theme};
use eframe::egui::{self, vec2, Color32, Rect};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)] #[serde(default)]
struct Slide { text: String, notes: String, /** 0 title, 1 content, 2 centred */ layout: u8 }
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)] #[serde(default)]
struct Deck { slides: Vec<Slide>, theme: u8 }
impl Default for Deck { fn default() -> Self { Deck { slides: vec![Slide { text: "# Title\n\nSubtitle".into(), notes: String::new(), layout: 0 }], theme: 0 } } }
const LAYOUTS: [&str; 3] = ["Title", "Content", "Centred"];
/// name, background, text, quiet text, accent
const THEMES: [(&str, [u8; 3], [u8; 3], [u8; 3], [u8; 3]); 4] = [("Graphite", [24, 25, 28], [236, 237, 240], [120, 124, 132], [240, 108, 38]), ("Paper", [247, 246, 242], [28, 28, 30], [150, 150, 156], [196, 84, 24]),
    ("Ocean", [14, 34, 52], [230, 240, 248], [110, 140, 165], [92, 200, 230]), ("Forest", [20, 38, 30], [232, 240, 232], [110, 140, 120], [150, 214, 120])];
fn rgb(c: [u8; 3]) -> Color32 { Color32::from_rgb(c[0], c[1], c[2]) }
fn hex(c: [u8; 3]) -> String { format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]) }

pub struct Present { deck: Deck, seen: Deck, rev: u64, cur: usize, play: bool, todo: Vec<&'static str> }
pub fn new() -> Box<dyn Tab> { Box::new(Present { deck: Deck::default(), seen: Deck::default(), rev: 0, cur: 0, play: false, todo: vec![] }) }

/// The biggest 16:9 box that fits in `r`, centred.
fn fit(r: Rect) -> Rect { let w = r.width().min(r.height() * 16.0 / 9.0); Rect::from_center_size(r.center(), vec2(w, w * 9.0 / 16.0)) }
fn draw(ui: &mut egui::Ui, rect: Rect, s: &Slide, theme: u8) {
    let t = THEMES[(theme as usize).min(THEMES.len() - 1)]; let k = rect.width() / 960.0; ui.painter().rect_filled(rect, 4.0 * k.min(1.0), rgb(t.1));
    let centred = s.layout != 1; let look = md::Look { size: if s.layout == 0 { 34.0 } else { 26.0 } * k, ink: rgb(t.2), soft: rgb(t.3), accent: rgb(t.4), panel: rgb(t.3).gamma_multiply(0.25) };
    let inner = rect.shrink2(vec2(70.0 * k, 50.0 * k)); let layout = egui::Layout::top_down(if centred { egui::Align::Center } else { egui::Align::Min });
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner).layout(layout), |ui| {
        ui.set_clip_rect(rect.intersect(ui.clip_rect())); if centred { ui.add_space(inner.height() * if s.layout == 0 { 0.28 } else { 0.16 }); }
        md::show(ui, &md::parse(&s.text), &look);
    });
}
impl Present {
    fn html(&self) -> String {
        let t = THEMES[(self.deck.theme as usize).min(THEMES.len() - 1)];
        let slides: String = self.deck.slides.iter().map(|s| format!("<section class=\"l{}\">\n{}</section>\n", s.layout, md::to_html(&md::parse(&s.text)))).collect();
        format!("<!doctype html><html><head><meta charset=\"utf-8\"><title>Slides</title><style>\nhtml,body{{margin:0;height:100%;background:#000}}\nsection{{display:none;box-sizing:border-box;width:100vw;height:100vh;padding:6vh 8vw;background:{bg};color:{ink};font:3.4vh/1.45 Helvetica,Arial,sans-serif;overflow:hidden}}\nsection.on{{display:block}}section.l0,section.l2{{text-align:center}}section.l0{{padding-top:30vh;font-size:4.4vh}}section.l2{{padding-top:18vh}}\nh1{{font-size:2em;margin:.2em 0}}h2{{font-size:1.5em}}li::marker{{color:{ac}}}code,pre{{background:rgba(128,128,128,.25)}}section.l0 ul,section.l2 ul{{display:inline-block;text-align:left}}\n@media print{{section{{display:block;page-break-after:always}}}}\n</style></head><body>\n{slides}<script>\nconst s=[...document.querySelectorAll('section')];let i=0;const go=n=>{{i=Math.max(0,Math.min(s.length-1,n));s.forEach((e,k)=>e.classList.toggle('on',k===i))}};go(0);\naddEventListener('keydown',e=>{{if(['ArrowRight','PageDown',' ','Enter'].includes(e.key))go(i+1);if(['ArrowLeft','PageUp','Backspace'].includes(e.key))go(i-1);if(e.key==='f')document.documentElement.requestFullscreen()}});addEventListener('click',()=>go(i+1));\n</script></body></html>\n", bg = hex(t.1), ink = hex(t.2), ac = hex(t.4))
    }
    fn run(&mut self, what: &str, ctx: &egui::Context) {
        let n = self.deck.slides.len(); let c = self.cur.min(n.saturating_sub(1));
        match what {
            "add" => { self.deck.slides.insert((c + 1).min(n), Slide { text: "# Heading\n\n- First point".into(), notes: String::new(), layout: 1 }); self.cur = (c + 1).min(n); }
            "dup" if n > 0 => { let s = self.deck.slides[c].clone(); self.deck.slides.insert(c + 1, s); self.cur = c + 1; }
            "del" if n > 1 => { self.deck.slides.remove(c); self.cur = c.min(n - 2); }
            "up" if c > 0 => { self.deck.slides.swap(c, c - 1); self.cur = c - 1; }
            "down" if c + 1 < n => { self.deck.slides.swap(c, c + 1); self.cur = c + 1; }
            "play" => { self.play = true; ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true)); }
            "stop" => { self.play = false; ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false)); }
            "html" => { let bytes = self.html().into_bytes(); fd::save_bytes(|| rfd::FileDialog::new().set_title("Export slides as a web page").add_filter("Web page", &["html"]).set_file_name("slides.html"), bytes); }
            _ => {}
        }
    }
}
impl Tab for Present {
    fn id(&self) -> &'static str { "present" }
    fn title(&self) -> &'static str { "PRESENT" }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        let ctx = ui.ctx().clone(); if self.deck.slides.is_empty() { self.deck.slides.push(Slide::default()); } self.cur = self.cur.min(self.deck.slides.len() - 1);
        if self.play {
            let (next, prev, stop) = ctx.input(|i| (i.key_pressed(egui::Key::ArrowRight) || i.key_pressed(egui::Key::Space) || i.key_pressed(egui::Key::PageDown) || i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::PageUp), i.key_pressed(egui::Key::Escape)));
            egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::BLACK)).show(ui, |ui| {
                let all = ui.max_rect(); let click = ui.allocate_rect(all, egui::Sense::click()).clicked(); draw(ui, fit(all), &self.deck.slides[self.cur], self.deck.theme);
                ui.painter().text(all.right_bottom() - vec2(12.0, 8.0), egui::Align2::RIGHT_BOTTOM, format!("{} / {}", self.cur + 1, self.deck.slides.len()), egui::FontId::proportional(12.0), Color32::from_gray(110));
                if (next || click) && self.cur + 1 < self.deck.slides.len() { self.cur += 1; } if prev && self.cur > 0 { self.cur -= 1; }
            });
            if stop { self.run("stop", &ctx); }
            return;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::F5)) { self.todo.push("play"); }
        egui::Panel::top("present_top").frame(theme::bar_card()).show(ui, |ui| { ui.horizontal_wrapped(|ui| {
            for (label, id, tip) in [("+ Slide", "add", "New slide after this one"), ("Duplicate", "dup", "Copy this slide"), ("Delete", "del", "Remove this slide"), ("Earlier", "up", "Move this slide one place earlier"), ("Later", "down", "Move this slide one place later")] { if ui.button(label).on_hover_text(tip).clicked() { self.todo.push(id); } }
            ui.separator();
            let s = &mut self.deck.slides[self.cur];
            egui::ComboBox::from_id_salt("present_layout").width(90.0).selected_text(LAYOUTS[(s.layout as usize).min(2)]).show_ui(ui, |ui| { for (i, l) in LAYOUTS.iter().enumerate() { ui.selectable_value(&mut s.layout, i as u8, *l); } }).response.on_hover_text("Layout of this slide");
            egui::ComboBox::from_id_salt("present_theme").width(90.0).selected_text(THEMES[(self.deck.theme as usize).min(THEMES.len() - 1)].0).show_ui(ui, |ui| { for (i, t) in THEMES.iter().enumerate() { ui.selectable_value(&mut self.deck.theme, i as u8, t.0); } }).response.on_hover_text("Colours of the whole deck");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(egui::Button::new(egui::RichText::new("Present").color(theme::INK0)).fill(theme::EMBER)).on_hover_text("F5. Arrow keys or a click move on, Esc ends").clicked() { self.todo.push("play"); }
                if ui.button("Export…").on_hover_text("One web page with every slide: opens in any browser, arrow keys move, F goes full screen, printing gives one slide per page").clicked() { self.todo.push("html"); }
            });
        }); });
        egui::Panel::left("present_left").default_size(190.0).size_range(140.0..=300.0).frame(theme::card()).show(ui, |ui| theme::fixed_panel(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let w = ui.available_width() - 4.0; let mut pick = None;
                for (i, s) in self.deck.slides.iter().enumerate() {
                    let (r, resp) = ui.allocate_exact_size(vec2(w, w * 9.0 / 16.0), egui::Sense::click()); draw(ui, r, s, self.deck.theme);
                    ui.painter().rect_stroke(r, 3.0, egui::Stroke::new(if i == self.cur { 2.0 } else { 1.0 }, if i == self.cur { theme::EMBER_HI } else { theme::LINE }), egui::StrokeKind::Outside);
                    ui.painter().text(r.left_bottom() + vec2(5.0, -4.0), egui::Align2::LEFT_BOTTOM, i + 1, egui::FontId::proportional(10.5), theme::BONE3);
                    if resp.clicked() { pick = Some(i); } ui.add_space(8.0);
                }
                if let Some(i) = pick { self.cur = i; }
            });
        }));
        egui::Panel::bottom("present_edit").default_size(210.0).size_range(110.0..=460.0).resizable(true).frame(theme::card()).show(ui, |ui| {
            let s = &mut self.deck.slides[self.cur];
            ui.columns(2, |c| {
                c[0].label(egui::RichText::new("Slide text (Markdown)").color(theme::BONE2));
                egui::ScrollArea::vertical().id_salt("present_text").show(&mut c[0], |ui| { ui.add(egui::TextEdit::multiline(&mut s.text).desired_width(f32::INFINITY).desired_rows(8).font(egui::FontId::monospace(13.0)).hint_text("# Heading\n\n- point\n- point")); });
                c[1].label(egui::RichText::new("Speaker notes (not shown on the slide)").color(theme::BONE2));
                egui::ScrollArea::vertical().id_salt("present_notes").show(&mut c[1], |ui| { ui.add(egui::TextEdit::multiline(&mut s.notes).desired_width(f32::INFINITY).desired_rows(8)); });
            });
        });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::INK0)).show(ui, |ui| { let r = fit(ui.max_rect().shrink(18.0)); draw(ui, r, &self.deck.slides[self.cur], self.deck.theme); });
        for t in std::mem::take(&mut self.todo) { self.run(t, &ctx); }
        if self.deck != self.seen { self.rev += 1; self.seen = self.deck.clone(); }
    }
    fn help(&self) -> &'static str { "Each slide is Markdown: # heading, - points, **bold**, *italic*\nF5 - present (full screen)      Right / Space / click - next      Left - back      Esc - stop\nLayout is per slide, colours are for the whole deck\nExport gives one web page that plays in any browser and prints one slide per page" }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> { if self.deck == Deck::default() { vec![] } else { vec![("deck.json".to_string(), serde_json::to_vec(&self.deck).unwrap_or_default())] } }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) { self.deck = e.get("deck.json").and_then(|b| crate::project::parse(b)).unwrap_or_default(); self.seen = self.deck.clone(); self.rev += 1; self.cur = 0; }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool { self.deck = Deck::default(); self.seen = Deck::default(); self.rev += 1; self.cur = 0; self.play = false; true }
    fn revision(&self) -> Option<u64> { Some(self.rev) }
    fn commands(&self) -> Vec<(String, String)> { [("New slide", "add"), ("Duplicate slide", "dup"), ("Delete slide", "del"), ("Start presenting", "play"), ("Export slides as a web page", "html")].iter().map(|(l, i)| (l.to_string(), i.to_string())).collect() }
    fn run_command(&mut self, id: &str) { if let Some(t) = ["add", "dup", "del", "play", "html"].iter().find(|t| **t == id) { self.todo.push(t); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn slides_can_be_added_moved_and_exported() {
        let ctx = egui::Context::default(); let mut p = Present { deck: Deck::default(), seen: Deck::default(), rev: 0, cur: 0, play: false, todo: vec![] };
        p.run("add", &ctx); assert_eq!((p.deck.slides.len(), p.cur), (2, 1)); p.run("up", &ctx); assert_eq!(p.cur, 0); assert!(p.deck.slides[0].text.starts_with("# Heading"));
        p.run("dup", &ctx); p.run("del", &ctx); p.run("del", &ctx); p.run("del", &ctx); assert_eq!(p.deck.slides.len(), 1);
        let h = p.html(); assert!(h.contains("<section class=\"l") && h.contains("<h1>") && h.contains("ArrowRight"));
        let r = fit(Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(1000.0, 400.0))); assert!((r.height() - 400.0).abs() < 0.01 && (r.width() - 400.0 * 16.0 / 9.0).abs() < 0.01);
    }
}
