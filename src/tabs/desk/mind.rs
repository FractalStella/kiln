//! Mind: an endless canvas of notes and shapes joined by arrows. Works as a mind map (Tab adds a child, Enter a sibling, Tidy lays the
//! tree out), a flowchart, or a loose board of ideas. Exports SVG and a Markdown outline.
use crate::{tabs::{fd, office::md::esc, Tab, TabCtx}, theme};
use eframe::egui::{self, pos2, vec2, Color32, Pos2, Rect, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)] #[serde(default)]
struct Item { id: u32, x: f32, y: f32, w: f32, h: f32, text: String, /** 0 note, 1 box, 2 ellipse, 3 diamond, 4 text only */ kind: u8, color: u8 }
#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)] #[serde(default)]
struct Link { a: u32, b: u32 }
#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)] #[serde(default)]
struct Doc { items: Vec<Item>, links: Vec<Link>, next: u32 }
const KINDS: [&str; 5] = ["Note", "Box", "Ellipse", "Diamond", "Text"];
const COLORS: [[u8; 3]; 7] = [[58, 60, 66], [176, 122, 40], [168, 72, 60], [70, 128, 84], [56, 110, 168], [122, 84, 164], [150, 150, 156]];
fn rgb(c: u8) -> Color32 { let c = COLORS[(c as usize).min(COLORS.len() - 1)]; Color32::from_rgb(c[0], c[1], c[2]) }

impl Doc {
    fn at(&self, id: u32) -> Option<usize> { self.items.iter().position(|i| i.id == id) }
    fn add(&mut self, x: f32, y: f32, kind: u8, text: &str) -> u32 { self.next += 1; let (w, h) = if kind == 3 { (170.0, 100.0) } else { (160.0, 64.0) }; self.items.push(Item { id: self.next, x, y, w, h, text: text.to_string(), kind, color: if kind == 0 { 1 } else { 0 } }); self.next }
    fn children(&self, id: u32) -> Vec<u32> { self.links.iter().filter(|l| l.a == id).map(|l| l.b).collect() }
    fn parent(&self, id: u32) -> Option<u32> { self.links.iter().find(|l| l.b == id).map(|l| l.a) }
    fn roots(&self) -> Vec<u32> { self.items.iter().map(|i| i.id).filter(|id| self.parent(*id).is_none()).collect() }
    fn remove(&mut self, id: u32) { self.items.retain(|i| i.id != id); self.links.retain(|l| l.a != id && l.b != id); }
    /// Lay every tree out left to right: depth sets the column, leaves stack downwards, a parent sits beside the middle of its children.
    fn tidy(&mut self) {
        fn place(d: &mut Doc, id: u32, depth: usize, y: &mut f32, seen: &mut HashSet<u32>, x0: f32) -> f32 {
            if !seen.insert(id) { return *y; } let kids: Vec<u32> = d.children(id).into_iter().filter(|k| !seen.contains(k)).collect(); let Some(i) = d.at(id) else { return *y }; let h = d.items[i].h;
            let mid = if kids.is_empty() { let m = *y + h * 0.5; *y += h + 22.0; m } else { let ys: Vec<f32> = kids.iter().map(|k| place(d, *k, depth + 1, y, seen, x0)).collect(); (ys[0] + ys[ys.len() - 1]) * 0.5 };
            d.items[i].x = x0 + depth as f32 * 230.0; d.items[i].y = mid - h * 0.5; mid
        }
        let (mut y, mut seen) = (self.items.iter().map(|i| i.y).fold(f32::INFINITY, f32::min), HashSet::new()); if !y.is_finite() { return; } let x0 = self.items.iter().map(|i| i.x).fold(f32::INFINITY, f32::min);
        for r in self.roots() { place(self, r, 0, &mut y, &mut seen, x0); y += 26.0; }
    }
    fn outline(&self) -> String {
        fn walk(d: &Doc, id: u32, depth: usize, seen: &mut HashSet<u32>, out: &mut String) { if !seen.insert(id) { return; } if let Some(i) = d.at(id) { out.push_str(&format!("{}- {}\n", "  ".repeat(depth), d.items[i].text.replace('\n', " "))); } let mut kids = d.children(id); kids.sort_by(|a, b| d.at(*a).map(|i| d.items[i].y).partial_cmp(&d.at(*b).map(|i| d.items[i].y)).unwrap_or(std::cmp::Ordering::Equal)); for k in kids { walk(d, k, depth + 1, seen, out); } }
        let (mut out, mut seen) = (String::new(), HashSet::new()); for r in self.roots() { walk(self, r, 0, &mut seen, &mut out); } out
    }
    fn from_outline(text: &str) -> Doc {
        let mut d = Doc::default(); let mut stack: Vec<(usize, u32)> = vec![];
        for line in text.lines() { let t = line.trim(); if t.is_empty() { continue; } let depth = (line.len() - line.trim_start().len()) / 2; let t = t.trim_start_matches(['-', '*', '+', '#']).trim(); if t.is_empty() { continue; }
            while stack.last().is_some_and(|s| s.0 >= depth) { stack.pop(); } let id = d.add(0.0, 0.0, if stack.is_empty() { 1 } else { 0 }, t); if let Some(p) = stack.last() { d.links.push(Link { a: p.1, b: id }); } stack.push((depth, id)); }
        d.tidy(); d
    }
    fn svg(&self) -> String {
        if self.items.is_empty() { return String::new(); }
        let (x0, y0, x1, y1) = self.items.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |b, i| (b.0.min(i.x), b.1.min(i.y), b.2.max(i.x + i.w), b.3.max(i.y + i.h)));
        let mut s = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{} {} {} {}\" font-family=\"Helvetica,Arial,sans-serif\" font-size=\"14\">\n<rect x=\"{}\" y=\"{}\" width=\"100%\" height=\"100%\" fill=\"#18191c\"/>\n", x0 - 30.0, y0 - 30.0, x1 - x0 + 60.0, y1 - y0 + 60.0, x0 - 30.0, y0 - 30.0);
        for l in &self.links { if let (Some(a), Some(b)) = (self.at(l.a), self.at(l.b)) { let (a, b) = (&self.items[a], &self.items[b]); s += &format!("<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"#8a8d96\" stroke-width=\"2\"/>\n", a.x + a.w * 0.5, a.y + a.h * 0.5, b.x + b.w * 0.5, b.y + b.h * 0.5); } }
        for i in &self.items { let c = COLORS[(i.color as usize).min(COLORS.len() - 1)]; let fill = format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]); let (cx, cy) = (i.x + i.w * 0.5, i.y + i.h * 0.5);
            s += &match i.kind { 2 => format!("<ellipse cx=\"{cx}\" cy=\"{cy}\" rx=\"{}\" ry=\"{}\" fill=\"{fill}\"/>\n", i.w * 0.5, i.h * 0.5), 3 => format!("<polygon points=\"{cx},{} {},{cy} {cx},{} {},{cy}\" fill=\"{fill}\"/>\n", i.y, i.x + i.w, i.y + i.h, i.x), 4 => String::new(), k => format!("<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" fill=\"{fill}\"/>\n", i.x, i.y, i.w, i.h, if k == 0 { 10 } else { 2 }) };
            let lines: Vec<&str> = i.text.lines().collect(); for (k, t) in lines.iter().enumerate() { s += &format!("<text x=\"{cx}\" y=\"{}\" text-anchor=\"middle\" fill=\"#ecedf0\">{}</text>\n", cy + 5.0 + (k as f32 - (lines.len() as f32 - 1.0) * 0.5) * 18.0, esc(t)); } }
        s + "</svg>\n"
    }
}

pub struct Mind { doc: Doc, seen: Doc, rev: u64, pan: Vec2, zoom: f32, sel: Option<u32>, editing: Option<u32>, linking: bool, focus: bool, todo: Vec<&'static str> }
pub fn new() -> Box<dyn Tab> { Box::new(Mind::fresh()) }
impl Mind {
    fn fresh() -> Mind { Mind { doc: Doc::default(), seen: Doc::default(), rev: 0, pan: vec2(80.0, 80.0), zoom: 1.0, sel: None, editing: None, linking: false, focus: false, todo: vec![] } }
    fn edit(&mut self, id: u32) { self.sel = Some(id); self.editing = Some(id); self.focus = true; }
    /// Miro-style floating bars on the canvas: shapes on the left edge, the selected item's style just above it, zoom bottom right.
    fn floating(&mut self, ctx: &egui::Context, canvas: Rect, sel_rect: Option<Rect>) {
        if canvas.width() < 10.0 { return; }
        let bar = |ui: &mut egui::Ui, add: &mut dyn FnMut(&mut egui::Ui)| { egui::Frame::new().fill(theme::INK1).stroke(egui::Stroke::new(1.0, theme::LINE)).corner_radius(10.0).inner_margin(egui::Margin::same(5)).shadow(egui::Shadow { offset: [0, 2], blur: 10, spread: 0, color: Color32::from_black_alpha(90) }).show(ui, |ui| add(ui)); };
        // shape tools: each paints what it adds
        egui::Area::new(egui::Id::unique("mind_tools")).order(egui::Order::Middle).pivot(egui::Align2::LEFT_CENTER).fixed_pos(canvas.left_center() + vec2(12.0, 0.0)).show(ctx, |ui| bar(ui, &mut |ui| { ui.vertical(|ui| { ui.spacing_mut().item_spacing.y = 2.0;
            for (k, id) in ["note", "box", "ellipse", "diamond", "text"].iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(vec2(36.0, 34.0), egui::Sense::click()); let p = ui.painter(); if resp.hovered() { p.rect_filled(r, 6.0, theme::INK3); }
                let c = if resp.hovered() { Color32::WHITE } else { theme::BONE2 }; let ir = Rect::from_center_size(r.center(), vec2(20.0, 15.0)); let st = egui::Stroke::new(1.6, c);
                match k { 0 => { p.rect_filled(ir, 3.0, rgb(1)); } 1 => { p.rect_stroke(ir, 1.5, st, egui::StrokeKind::Middle); } 2 => { p.add(egui::Shape::ellipse_stroke(ir.center(), ir.size() * 0.5, st)); }
                    3 => { p.add(egui::Shape::closed_line(vec![ir.center_top() - vec2(0.0, 2.0), ir.right_center() + vec2(1.0, 0.0), ir.center_bottom() + vec2(0.0, 2.0), ir.left_center() - vec2(1.0, 0.0)], st)); }
                    _ => { p.text(r.center(), egui::Align2::CENTER_CENTER, "T", egui::FontId::new(18.0, theme::semibold()), c); } }
                if resp.on_hover_text(["Sticky note", "Box", "Ellipse", "Diamond (a decision)", "Text, no shape"][k]).clicked() { self.todo.push(id); }
            }
            ui.separator();
            let (r, resp) = ui.allocate_exact_size(vec2(36.0, 34.0), egui::Sense::click()); let p = ui.painter(); let on = self.linking;
            if on { p.rect_filled(r, 6.0, theme::EMBER.gamma_multiply(0.16)); p.rect_stroke(r, 6.0, egui::Stroke::new(1.0, theme::EMBER), egui::StrokeKind::Inside); } else if resp.hovered() { p.rect_filled(r, 6.0, theme::INK3); }
            let c = if on { theme::EMBER_HI } else if resp.hovered() { Color32::WHITE } else { theme::BONE2 }; let (a, b) = (r.center() + vec2(-9.0, 7.0), r.center() + vec2(9.0, -7.0)); p.line_segment([a, b], egui::Stroke::new(1.6, c));
            let d = (b - a).normalized(); let n = vec2(-d.y, d.x) * 4.0; p.add(egui::Shape::convex_polygon(vec![b, b - d * 8.0 + n, b - d * 8.0 - n], c, egui::Stroke::NONE));
            if resp.on_hover_text(if self.sel.is_some() { "Connect: then click the item to join this one to" } else { "Connect: select an item first" }).clicked() && self.sel.is_some() { self.linking = !self.linking; }
        }); }));
        // the selected item's bar, above it (below it near the top edge)
        if let (Some(r), Some(i)) = (sel_rect, self.sel.and_then(|s| self.doc.at(s))) { if self.editing.is_none() && canvas.intersects(r) {
            let above = r.min.y - 54.0 > canvas.min.y; let at = if above { r.center_top() - vec2(0.0, 12.0) } else { r.center_bottom() + vec2(0.0, 12.0) };
            egui::Area::new(egui::Id::unique("mind_item_bar")).order(egui::Order::Middle).pivot(if above { egui::Align2::CENTER_BOTTOM } else { egui::Align2::CENTER_TOP }).fixed_pos(at).constrain_to(canvas).show(ctx, |ui| bar(ui, &mut |ui| { ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 4.0;
                for c in 0..COLORS.len() as u8 { let (r, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::click()); ui.painter().circle_filled(r.center(), 8.0, rgb(c)); if self.doc.items[i].color == c { ui.painter().circle_stroke(r.center(), 9.5, egui::Stroke::new(1.5, theme::BONE)); } if resp.on_hover_text("Colour").clicked() { self.doc.items[i].color = c; } }
                ui.separator();
                egui::ComboBox::from_id_salt("mind_kind").width(78.0).selected_text(KINDS[(self.doc.items[i].kind as usize).min(4)]).show_ui(ui, |ui| { for (k, n) in KINDS.iter().enumerate() { ui.selectable_value(&mut self.doc.items[i].kind, k as u8, *n); } }).response.on_hover_text("Shape");
                ui.separator();
                if ui.add(egui::Button::new("+ Child").frame_when_inactive(false)).on_hover_text("Tab").clicked() { self.todo.push("child"); }
                if ui.add(egui::Button::new("+ Sibling").frame_when_inactive(false)).on_hover_text("Enter").clicked() { self.todo.push("sibling"); }
                if ui.add(egui::Button::new(egui::RichText::new("Delete").color(theme::DANGER)).frame_when_inactive(false)).on_hover_text("Delete key").clicked() { self.todo.push("delete"); }
            }); }));
        } }
        // zoom, bottom right
        let mut zoom = None;
        egui::Area::new(egui::Id::unique("mind_zoom")).order(egui::Order::Middle).pivot(egui::Align2::RIGHT_BOTTOM).fixed_pos(canvas.right_bottom() - vec2(12.0, 12.0)).show(ctx, |ui| bar(ui, &mut |ui| { ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 2.0;
            let zb = |ui: &mut egui::Ui, t: &str, tip: &str| ui.add(egui::Button::new(t).frame_when_inactive(false).min_size(vec2(26.0, 24.0))).on_hover_text(tip).clicked();
            if zb(ui, "−", "Zoom out") { zoom = Some(self.zoom / 1.2); }
            if zb(ui, &format!("{:.0}%", self.zoom * 100.0), "Back to 100%") { zoom = Some(1.0); }
            if zb(ui, "+", "Zoom in") { zoom = Some(self.zoom * 1.2); }
        }); }));
        // zoom about the middle of the view, so what you look at stays put
        if let Some(z) = zoom { let z = z.clamp(0.2, 3.0); let c = canvas.size() * 0.5; self.pan = c - (c - self.pan) * (z / self.zoom); self.zoom = z; }
    }
    fn run(&mut self, what: &str, centre: Pos2) {
        match what {
            "note" | "box" | "ellipse" | "diamond" | "text" => { let k = ["note", "box", "ellipse", "diamond", "text"].iter().position(|x| *x == what).unwrap_or(0) as u8; let id = self.doc.add(centre.x - 80.0, centre.y - 32.0, k, ""); self.edit(id); }
            "child" | "sibling" => { let Some(s) = self.sel else { return }; let parent = if what == "child" { Some(s) } else { self.doc.parent(s) }; let Some(i) = self.doc.at(s) else { return }; let it = self.doc.items[i].clone();
                let (x, y) = match parent { Some(p) if what == "child" => { let n = self.doc.children(p).len() as f32; (it.x + 230.0, it.y + n * (it.h + 22.0)) } _ => (it.x, it.y + it.h + 22.0) };
                let id = self.doc.add(x, y, 0, ""); if let Some(p) = parent { self.doc.links.push(Link { a: p, b: id }); } self.edit(id); }
            "delete" => { if let Some(s) = self.sel.take() { self.doc.remove(s); self.editing = None; } }
            "tidy" => self.doc.tidy(),
            "svg" => { let bytes = self.doc.svg().into_bytes(); fd::save_bytes(|| rfd::FileDialog::new().set_title("Export the canvas as SVG").add_filter("SVG", &["svg"]).set_file_name("mind.svg"), bytes); }
            "md" => { let bytes = self.doc.outline().into_bytes(); fd::save_bytes(|| rfd::FileDialog::new().set_title("Export as a Markdown outline").add_filter("Markdown", &["md"]).set_file_name("outline.md"), bytes); }
            "import" => fd::pick("mind_md", || rfd::FileDialog::new().set_title("Open a Markdown outline as a mind map").add_filter("Text", &["md", "markdown", "txt"])),
            _ => {}
        }
    }
}
impl Tab for Mind {
    fn id(&self) -> &'static str { "mind" }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        let it = |id: u32, x: f32, y: f32, t: &str, kind: u8, color: u8| Item { id, x, y, w: 170.0, h: 54.0, text: t.into(), kind, color };
        self.doc.items = vec![it(1, 420.0, 40.0, "The storm night", 1, 0), it(2, 160.0, 170.0, "Stay at the bar", 0, 1), it(3, 680.0, 170.0, "Walk Mira home", 0, 2), it(4, 40.0, 310.0, "Talk about Hal", 0, 1), it(5, 290.0, 310.0, "Play cards", 0, 1),
            it(6, 560.0, 310.0, "Share the umbrella", 0, 2), it(7, 800.0, 310.0, "Take the long way", 3, 2), it(8, 300.0, 450.0, "Friendship ending", 2, 3), it(9, 680.0, 450.0, "Romance ending", 2, 4)];
        self.doc.links = [(1, 2), (1, 3), (2, 4), (2, 5), (3, 6), (3, 7), (4, 8), (5, 8), (6, 9), (7, 9)].iter().map(|(a, b)| Link { a: *a, b: *b }).collect(); self.doc.next = 10; self.sel = Some(3);
    }
    fn title(&self) -> &'static str { "MIND" }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        if let Some(p) = fd::take("mind_md") { if let Ok(t) = std::fs::read_to_string(&p) { self.doc = Doc::from_outline(&t); self.sel = None; self.editing = None; } }
        // top bar (Miro): a short hint on the left; Tidy, ⋯ and Export (the one primary) on the right. Shapes live on the canvas itself.
        theme::top_bar(ui, "mind", |ui| {
            ui.label(egui::RichText::new(if self.linking { "Connect: click the item to join to (click a joined pair again to remove the arrow, Esc cancels)" } else { "Double-click to type · Tab adds a child · Enter a sibling · drag the background to move, scroll to zoom" }).color(if self.linking { theme::EMBER_HI } else { theme::BONE3 }));
        }, |ui| {
            let r = theme::primary_button(ui, "export", "Export", "The canvas as an SVG picture, or the trees as a Markdown outline");
            egui::Popup::menu(&r).show(|ui| { ui.set_min_width(240.0);
                if ui.button("SVG picture (.svg)").on_hover_text("Opens in browsers, Inkscape, Figma").clicked() { self.todo.push("svg"); ui.close(); }
                if ui.button("Markdown outline (.md)").on_hover_text("Each tree as an indented list").clicked() { self.todo.push("md"); ui.close(); } });
            theme::more_menu(ui, "More", |ui| { if ui.button("Import a Markdown outline…").on_hover_text("An indented list becomes a mind map (replaces the canvas)").clicked() { self.todo.push("import"); ui.close(); } });
            if theme::quiet_button(ui, "Tidy", "Lay the trees out neatly, left to right").clicked() { self.todo.push("tidy"); }
        });
        let mut centre = pos2(0.0, 0.0); let mut canvas = Rect::NOTHING; let mut sel_rect: Option<Rect> = None;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::INK0)).show(ui, |ui| {
            let (rect, bg) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag()); let p = ui.painter_at(rect); canvas = rect;
            if bg.hovered() { let (scroll, at) = ui.input(|i| (i.smooth_scroll_delta.y, i.pointer.hover_pos())); if scroll != 0.0 { if let Some(at) = at { let z = (self.zoom * (1.0 + scroll * 0.002)).clamp(0.2, 3.0); let w = (at - rect.min - self.pan) / self.zoom; self.pan = at - rect.min - w * z; self.zoom = z; } } }
            if bg.dragged() { self.pan += bg.drag_delta(); } if bg.clicked() { self.sel = None; self.editing = None; self.linking = false; }
            let (z, org) = (self.zoom, rect.min + self.pan); let to = |x: f32, y: f32| pos2(org.x + x * z, org.y + y * z); centre = ((rect.center() - org) / z).to_pos2();
            if self.doc.items.is_empty() { p.text(rect.center(), egui::Align2::CENTER_CENTER, "Pick a sticky note or a shape in the toolbar on the left.\nTab adds a child, Enter a sibling. Drag the background to move around, scroll to zoom.", egui::FontId::proportional(14.0), theme::BONE3); }
            for l in &self.doc.links { if let (Some(a), Some(b)) = (self.doc.at(l.a), self.doc.at(l.b)) { let (a, b) = (&self.doc.items[a], &self.doc.items[b]); let (pa, pb) = (to(a.x + a.w * 0.5, a.y + a.h * 0.5), to(b.x + b.w * 0.5, b.y + b.h * 0.5));
                p.line_segment([pa, pb], egui::Stroke::new(1.6, theme::BONE3)); let d = (pb - pa).normalized(); let tip = pb - d * ((b.w * d.x.abs()).min(b.h * d.y.abs().max(0.0001) * 99.0).min(b.w.max(b.h)) * 0.5 * z).min((pb - pa).length() * 0.6); let n = vec2(-d.y, d.x) * 5.0; p.add(egui::Shape::convex_polygon(vec![tip, tip - d * 11.0 + n, tip - d * 11.0 - n], theme::BONE3, egui::Stroke::NONE)); } }
            let (mut click, mut dbl, mut moved): (Option<u32>, Option<u32>, Option<(usize, Vec2)>) = (None, None, None);
            for (k, it) in self.doc.items.iter().enumerate() {
                let r = Rect::from_min_size(to(it.x, it.y), vec2(it.w, it.h) * z); if !r.intersects(rect) { continue; }
                let resp = ui.interact(r, ui.scope_id().with(("mind", it.id)), egui::Sense::click_and_drag()); let fill = rgb(it.color);
                match it.kind { 2 => { p.add(egui::Shape::ellipse_filled(r.center(), r.size() * 0.5, fill)); } 3 => { p.add(egui::Shape::convex_polygon(vec![r.center_top(), r.right_center(), r.center_bottom(), r.left_center()], fill, egui::Stroke::NONE)); } 4 => {} k => { p.rect_filled(r, if k == 0 { 10.0 * z } else { 2.0 }, fill); } }
                if self.sel == Some(it.id) { sel_rect = Some(r); p.rect_stroke(r.expand(3.0), 6.0, egui::Stroke::new(1.5, theme::EMBER_HI), egui::StrokeKind::Outside); }
                if self.editing != Some(it.id) { let g = p.layout(if it.text.is_empty() { "…".to_string() } else { it.text.clone() }, egui::FontId::proportional(14.0 * z), theme::BONE, (r.width() - 14.0 * z).max(20.0)); p.galley(r.center() - g.size() * 0.5, g, theme::BONE); }
                if resp.dragged() { moved = Some((k, resp.drag_delta() / z)); } if resp.clicked() { click = Some(it.id); } if resp.double_clicked() { dbl = Some(it.id); }
            }
            if let Some((k, d)) = moved { self.doc.items[k].x += d.x; self.doc.items[k].y += d.y; }
            if let Some(id) = click { match (self.linking, self.sel) { (true, Some(a)) if a != id => { let n = self.doc.links.len(); self.doc.links.retain(|l| !((l.a == a && l.b == id) || (l.a == id && l.b == a))); if self.doc.links.len() == n { self.doc.links.push(Link { a, b: id }); } self.linking = false; } _ => { if self.editing != Some(id) { self.editing = None; } self.sel = Some(id); } } }
            if let Some(id) = dbl { self.edit(id); }
            if let Some(i) = self.editing.and_then(|e| self.doc.at(e)) { let it = &mut self.doc.items[i]; let r = Rect::from_min_size(to(it.x, it.y), vec2(it.w, it.h) * z).shrink(5.0);
                let e = ui.put(r, egui::TextEdit::multiline(&mut it.text).frame(egui::Frame::NONE).font(egui::FontId::proportional(14.0 * z))); if std::mem::take(&mut self.focus) { e.request_focus(); }
                let lines = it.text.lines().count().max(1) as f32; it.h = it.h.max(28.0 + lines * 19.0); if ui.input(|i| i.key_pressed(egui::Key::Escape)) { self.editing = None; } }
            else if ui.ctx().memory(|m| m.focused().is_none()) && self.sel.is_some() { let (tab, enter, del) = ui.input(|i| (i.key_pressed(egui::Key::Tab), i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Delete))); if tab { self.todo.push("child"); } else if enter { self.todo.push("sibling"); } else if del { self.todo.push("delete"); } }
        });
        if self.linking && ui.input(|i| i.key_pressed(egui::Key::Escape)) { self.linking = false; }
        self.floating(ui.ctx(), canvas, sel_rect);
        for t in std::mem::take(&mut self.todo) { self.run(t, centre); }
        if self.doc != self.seen { self.rev += 1; self.seen = self.doc.clone(); }
    }
    fn help(&self) -> &'static str { "Drag the background to move around, scroll to zoom\nDrag an item to move it; double-click to type in it; Esc finishes typing\nTab - add a child of the selected item      Enter - add a sibling      Delete - remove it\nShapes: the toolbar on the left edge of the canvas. The selected item gets a small bar above it: colour, shape, + Child, + Sibling, Delete\nConnect (arrow at the bottom of the left toolbar): select an item, press it, click another one (again to remove the arrow)\nTidy lays every tree out left to right; zoom sits bottom right\nExport (top right): SVG or a Markdown outline; ⋯ opens an outline as a mind map" }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> { if self.doc == Doc::default() { vec![] } else { vec![("mind.json".to_string(), serde_json::to_vec(&self.doc).unwrap_or_default())] } }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) { self.doc = e.get("mind.json").and_then(|b| crate::project::parse(b)).unwrap_or_default(); self.seen = self.doc.clone(); self.rev += 1; self.sel = None; self.editing = None; }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool { let rev = self.rev + 1; *self = Mind { rev, ..Mind::fresh() }; true }
    fn revision(&self) -> Option<u64> { Some(self.rev) }
    fn commands(&self) -> Vec<(String, String)> { [("Add a note", "note"), ("Tidy the layout", "tidy"), ("Export canvas as SVG", "svg"), ("Export Markdown outline", "md"), ("Import Markdown outline", "import")].iter().map(|(l, i)| (l.to_string(), i.to_string())).collect() }
    fn run_command(&mut self, id: &str) { if let Some(t) = ["note", "tidy", "svg", "md", "import"].iter().find(|t| **t == id) { self.todo.push(t); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn outline_round_trip_and_layout() {
        let src = "- Game\n  - Art\n    - Sprites\n  - Code\n- Later\n"; let d = Doc::from_outline(src); assert_eq!((d.items.len(), d.links.len()), (5, 3)); assert_eq!(d.outline(), src);
        let at = |t: &str| d.items.iter().find(|i| i.text == t).unwrap(); assert!(at("Art").x > at("Game").x && at("Sprites").x > at("Art").x); assert!(at("Code").y > at("Art").y && at("Later").y > at("Code").y);
        let mid = (at("Art").y + at("Code").y + at("Code").h) * 0.5; assert!((at("Game").y + at("Game").h * 0.5 - mid).abs() < 1.0);
        let svg = d.svg(); assert!(svg.starts_with("<svg") && svg.matches("<line").count() == 3 && svg.contains(">Sprites</text>"));
        let mut m = Mind::fresh(); m.run("note", pos2(0.0, 0.0)); m.run("child", pos2(0.0, 0.0)); m.run("sibling", pos2(0.0, 0.0)); assert_eq!((m.doc.items.len(), m.doc.links.len()), (3, 2)); m.run("delete", pos2(0.0, 0.0)); assert_eq!((m.doc.items.len(), m.doc.links.len()), (2, 1));
    }
}
