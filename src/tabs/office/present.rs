//! Present: slides written in Markdown, a presenter view, and export as one self-contained web page.
use super::md;
use crate::{tabs::{fd, Tab, TabCtx}, theme};
use eframe::egui::{self, pos2, vec2, Color32, Rect};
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

pub struct Present { deck: Deck, seen: Deck, rev: u64, cur: usize, play: bool, todo: Vec<&'static str>, /** scroll the strip to the current slide */ reveal: bool }
pub fn new() -> Box<dyn Tab> { Box::new(Present { deck: Deck::default(), seen: Deck::default(), rev: 0, cur: 0, play: false, todo: vec![], reveal: false }) }
/// Slide actions, shared by the ⋯ menu and a thumbnail's right-click menu (`at` is that slide, already made current).
fn slide_menu(ui: &mut egui::Ui, todo: &mut Vec<&'static str>, at: usize, n: usize) {
    let mut item = |ui: &mut egui::Ui, on: bool, t: &str, id: &'static str| { if ui.add_enabled(on, egui::Button::new(t)).clicked() { todo.push(id); ui.close(); } };
    item(ui, true, "New slide after this one", "add"); item(ui, true, "Duplicate slide", "dup");
    ui.separator(); item(ui, at > 0, "Move earlier", "up"); item(ui, at + 1 < n, "Move later", "down");
    ui.separator(); item(ui, n > 1, "Delete slide", "del");
}

/// The biggest 16:9 box that fits in `r`, centred.
fn fit(r: Rect) -> Rect { let w = r.width().min(r.height() * 16.0 / 9.0); Rect::from_center_size(r.center(), vec2(w, w * 9.0 / 16.0)) }
fn draw(ui: &mut egui::Ui, rect: Rect, s: &Slide, theme: u8) {
    let t = THEMES[(theme as usize).min(THEMES.len() - 1)]; let k = rect.width() / 960.0; ui.painter().rect_filled(rect, 4.0 * k.min(1.0), rgb(t.1));
    let centred = s.layout != 1; let look = md::Look { size: if s.layout == 0 { 34.0 } else { 26.0 } * k, ink: rgb(t.2), soft: rgb(t.3), accent: rgb(t.4), panel: rgb(t.3).gamma_multiply(0.25) };
    let inner = rect.shrink2(vec2(70.0 * k, 50.0 * k)); let layout = egui::Layout::top_down(if centred { egui::Align::Center } else { egui::Align::Min });
    // a child that does not take space in the parent: drawing a slide never moves the caller's layout (the strip stacks them)
    { let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(layout));
        ui.set_clip_rect(rect.intersect(ui.clip_rect())); if centred { ui.add_space(inner.height() * if s.layout == 0 { 0.28 } else { 0.16 }); }
        md::show(ui, &md::parse(&s.text), &look);
    }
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
        let (n, cur) = (self.deck.slides.len(), self.cur);
        // top bar (Keynote): + Slide on the left; Play (the one primary) right-most, Export beside it, slide tools in ⋯
        let mut add = false;
        theme::top_bar(ui, "present", |ui| {
            if theme::icon_text_button(ui, "plus", "Slide", false, "New slide after this one").clicked() { add = true; }
            ui.add_space(8.0); ui.label(egui::RichText::new(format!("Slide {} of {n}", cur + 1)).color(theme::BONE3));
        }, |ui| {
            if theme::primary_button(ui, "play", "Play", "Present full screen (F5). Arrow keys, Space or a click move on, Esc ends").clicked() { self.todo.push("play"); }
            if theme::quiet_button(ui, "Export…", "One web page with every slide: opens in any browser, arrow keys move, F goes full screen, printing gives one slide per page").clicked() { self.todo.push("html"); }
            theme::more_menu(ui, "Slide", |ui| { slide_menu(ui, &mut self.todo, cur, n); });
        });
        if add { self.todo.push("add"); }
        // slide navigator (Keynote): numbered thumbnails, right-click for slide actions, arrow keys move between slides
        egui::Panel::left("present_left").default_size(180.0).size_range(140.0..=280.0).frame(theme::card()).show(ui, |ui| theme::fixed_panel(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let w = ui.available_width() - 26.0; let mut pick = None;
                for (i, s) in self.deck.slides.iter().enumerate() {
                    let (row, resp) = ui.allocate_exact_size(vec2(w + 22.0, w * 9.0 / 16.0), egui::Sense::click()); let r = Rect::from_min_size(row.min + vec2(22.0, 0.0), vec2(w, w * 9.0 / 16.0)); draw(ui, r, s, self.deck.theme);
                    ui.painter().rect_stroke(r, 3.0, egui::Stroke::new(if i == cur { 2.5 } else { 1.0 }, if i == cur { theme::EMBER } else { theme::LINE }), egui::StrokeKind::Outside);
                    ui.painter().text(pos2(row.min.x + 14.0, row.min.y + 2.0), egui::Align2::RIGHT_TOP, i + 1, egui::FontId::new(11.5, theme::semibold()), if i == cur { theme::BONE } else { theme::BONE3 });
                    if resp.clicked() || resp.secondary_clicked() { pick = Some(i); }
                    resp.context_menu(|ui| { slide_menu(ui, &mut self.todo, i, n); });
                    if i == cur && std::mem::take(&mut self.reveal) { ui.scroll_to_rect(row, None); }
                    ui.add_space(10.0);
                }
                if ui.add(egui::Button::new(egui::RichText::new("+  New slide").color(theme::BONE2)).frame_when_inactive(false).min_size(vec2(w + 22.0, 28.0))).clicked() { self.cur = n - 1; self.todo.push("add"); }
                if let Some(i) = pick { self.cur = i; }
            });
        }));
        if ctx.memory(|m| m.focused().is_none()) { let (up, down) = ctx.input(|i| (i.key_pressed(egui::Key::ArrowUp) || i.key_pressed(egui::Key::PageUp), i.key_pressed(egui::Key::ArrowDown) || i.key_pressed(egui::Key::PageDown)));
            if up && self.cur > 0 { self.cur -= 1; self.reveal = true; } if down && self.cur + 1 < n { self.cur += 1; self.reveal = true; } }
        // format inspector (Keynote's right sidebar): what is on this slide, its layout, the deck's theme
        egui::Panel::right("present_inspector").default_size((ui.available_width() * 0.24).clamp(240.0, 340.0)).size_range(220.0..=440.0).frame(theme::card()).show(ui, |ui| theme::fixed_panel(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let s = &mut self.deck.slides[self.cur];
                theme::section(ui, "Slide text");
                egui::Frame::new().fill(theme::INK0).corner_radius(6.0).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                    ui.add(egui::TextEdit::multiline(&mut s.text).frame(egui::Frame::NONE).desired_width(f32::INFINITY).desired_rows(9).font(egui::FontId::monospace(13.0)).hint_text("# Heading\n\n- point\n- point")); });
                ui.label(egui::RichText::new("# heading   - point   **bold**   *italic*").small().color(theme::BONE3));
                theme::section(ui, "Layout");
                theme::segmented(ui, &mut s.layout, &[(0, "Title", "Big centred title, for the first slide or a new part"), (1, "Content", "Heading and points, left aligned"), (2, "Centred", "Everything centred")]);
                theme::section(ui, "Theme (whole deck)");
                ui.horizontal_wrapped(|ui| { ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    for (i, t) in THEMES.iter().enumerate() { let on = self.deck.theme as usize == i;
                        let (r, resp) = ui.allocate_exact_size(vec2(92.0, 62.0), egui::Sense::click()); let sw = Rect::from_min_size(r.min, vec2(r.width(), 44.0)); let p = ui.painter();
                        p.rect_filled(sw, 5.0, rgb(t.1)); p.text(sw.min + vec2(8.0, 7.0), egui::Align2::LEFT_TOP, "Aa", egui::FontId::new(15.0, theme::semibold()), rgb(t.2)); p.rect_filled(Rect::from_min_size(sw.min + vec2(8.0, 30.0), vec2(26.0, 4.0)), 2.0, rgb(t.4));
                        p.rect_stroke(sw, 5.0, egui::Stroke::new(if on { 2.0 } else { 1.0 }, if on { theme::EMBER } else if resp.hovered() { theme::BONE3 } else { theme::LINE }), egui::StrokeKind::Outside);
                        p.text(pos2(r.min.x + 2.0, r.max.y), egui::Align2::LEFT_BOTTOM, t.0, egui::FontId::proportional(12.0), if on { theme::BONE } else { theme::BONE2 });
                        if resp.on_hover_text("Colours of every slide").clicked() { self.deck.theme = i as u8; } } });
            });
        }));
        // presenter notes under the slide, as in Keynote
        egui::Panel::bottom("present_notes").default_size(120.0).size_range(70.0..=360.0).resizable(true).frame(theme::card()).show(ui, |ui| {
            ui.horizontal(|ui| { ui.label(egui::RichText::new("PRESENTER NOTES").size(10.0).extra_letter_spacing(1.4).color(theme::BONE3)); ui.label(egui::RichText::new("only you see these").small().color(theme::BONE3)); });
            egui::ScrollArea::vertical().id_salt("present_notes").auto_shrink([false, false]).show(ui, |ui| { ui.add(egui::TextEdit::multiline(&mut self.deck.slides[self.cur].notes).frame(egui::Frame::NONE).desired_width(f32::INFINITY).desired_rows(3).hint_text("What to say on this slide")); });
        });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::INK0)).show(ui, |ui| { let r = fit(ui.max_rect().shrink(24.0)); ui.painter().rect_filled(r.translate(vec2(0.0, 3.0)).expand(1.0), 5.0, Color32::from_black_alpha(90)); draw(ui, r, &self.deck.slides[self.cur], self.deck.theme); });
        for t in std::mem::take(&mut self.todo) { self.run(t, &ctx); }
        if self.deck != self.seen { self.rev += 1; self.seen = self.deck.clone(); }
    }
    fn help(&self) -> &'static str { "Slides on the left (right-click one to duplicate, move or delete it; Up / Down pick the slide), the slide in the middle, its text, layout and the deck theme on the right\nEach slide is Markdown: # heading, - points, **bold**, *italic*. Presenter notes go under the slide\nPlay (F5) - present full screen      Right / Space / click - next      Left - back      Esc - stop\nExport gives one web page that plays in any browser and prints one slide per page" }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        let sl = |t: &str, l: u8| Slide { text: t.into(), notes: String::new(), layout: l };
        self.deck = Deck { slides: vec![sl("# Ferry Lights\n\nA visual novel pitch", 0), sl("# The hook\n\n- One night ferry, five passengers\n- You run the snack bar\n- Gifts open their stories", 1), sl("# Scope\n\n- Three endings\n- About two hours\n- Ships in spring", 1), sl("## Thank you\n\nQuestions?", 2)], theme: 0 };
        self.deck.slides[1].notes = "Mention the demo build.".into(); self.cur = 1;
    }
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
        let ctx = egui::Context::default(); let mut p = Present { deck: Deck::default(), seen: Deck::default(), rev: 0, cur: 0, play: false, todo: vec![], reveal: false };
        p.run("add", &ctx); assert_eq!((p.deck.slides.len(), p.cur), (2, 1)); p.run("up", &ctx); assert_eq!(p.cur, 0); assert!(p.deck.slides[0].text.starts_with("# Heading"));
        p.run("dup", &ctx); p.run("del", &ctx); p.run("del", &ctx); p.run("del", &ctx); assert_eq!(p.deck.slides.len(), 1);
        let h = p.html(); assert!(h.contains("<section class=\"l") && h.contains("<h1>") && h.contains("ArrowRight"));
        let r = fit(Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(1000.0, 400.0))); assert!((r.height() - 400.0).abs() < 0.01 && (r.width() - 400.0 * 16.0 / 9.0).abs() < 0.01);
    }
}
