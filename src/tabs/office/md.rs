use crate::theme;
use eframe::egui::{self, Color32};

#[derive(Clone, Debug, PartialEq)]
pub enum Block { Heading(u8, String), Para(String),  Bullet(u8, String),  Numbered(u8, String, String), Quote(String), Code(String), Rule }

pub fn parse(src: &str) -> Vec<Block> {
    let (mut out, mut para, mut code): (Vec<Block>, String, Option<String>) = (vec![], String::new(), None);
    fn flush(para: &mut String, out: &mut Vec<Block>) { if !para.is_empty() { out.push(Block::Para(std::mem::take(para))); } }
    for line in src.lines() {
        let t = line.trim();
        if code.is_some() { if t.starts_with("```") { out.push(Block::Code(code.take().unwrap_or_default())); } else if let Some(c) = &mut code { if !c.is_empty() { c.push('\n'); } c.push_str(line); } continue; }
        let indent = ((line.len() - line.trim_start().len()) / 2).min(4) as u8;
        if t.starts_with("```") { flush(&mut para, &mut out); code = Some(String::new()); continue; }
        if t.is_empty() { flush(&mut para, &mut out); continue; }
        let hashes = t.bytes().take_while(|b| *b == b'#').count(); let digits = t.bytes().take_while(|b| b.is_ascii_digit()).count();
        let block = if (1..=6).contains(&hashes) && t[hashes..].starts_with(' ') { Some(Block::Heading(hashes as u8, t[hashes..].trim().to_string())) }
            else if t.len() >= 3 && (t.bytes().all(|b| b == b'-') || t.bytes().all(|b| b == b'*')) { Some(Block::Rule) }
            else if let Some(r) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")).or_else(|| t.strip_prefix("+ ")) { Some(Block::Bullet(indent, r.trim().to_string())) }
            else if t == ">" || t.starts_with("> ") { Some(Block::Quote(t[1..].trim().to_string())) }
            else if (1..9).contains(&digits) && t[digits..].starts_with(". ") { Some(Block::Numbered(indent, t[..digits].to_string(), t[digits + 2..].trim().to_string())) }
            else { None };
        match block { Some(b) => { flush(&mut para, &mut out); out.push(b); } None => { if !para.is_empty() { para.push(' '); } para.push_str(t); } }
    }
    if let Some(c) = code { out.push(Block::Code(c)); } flush(&mut para, &mut out);
    out
}
pub fn spans(text: &str) -> Vec<(String, u8)> {
    let c: Vec<char> = text.chars().collect(); let (mut out, mut cur, mut f, mut i) = (vec![], String::new(), 0u8, 0);
    while i < c.len() {
        let step = if c[i] == '`' { Some((4, 1)) } else if f & 4 != 0 { None } else if c[i] == '*' && c.get(i + 1) == Some(&'*') { Some((1, 2)) } else if c[i] == '*' { Some((2, 1)) } else { None };
        match step { Some((bit, n)) => { if !cur.is_empty() { out.push((std::mem::take(&mut cur), f)); } f ^= bit; i += n; } None => { cur.push(c[i]); i += 1; } }
    }
    if !cur.is_empty() { out.push((cur, f)); }
    out
}

#[derive(Clone, Copy)]
pub struct Look { pub size: f32, pub ink: Color32, pub soft: Color32, pub accent: Color32, pub panel: Color32 }
fn job(text: &str, size: f32, strong: bool, slanted: bool, k: &Look, width: f32) -> egui::text::LayoutJob {
    let mut j = egui::text::LayoutJob::default(); j.wrap.max_width = width;
    for (t, f) in spans(text) {
        let family = if f & 4 != 0 { egui::FontFamily::Monospace } else if strong || f & 1 != 0 { theme::semibold() } else { egui::FontFamily::Proportional };
        j.append(&t, 0.0, egui::TextFormat { font_id: egui::FontId::new(size, family), color: k.ink, italics: slanted || f & 2 != 0, background: if f & 4 != 0 { k.panel } else { Color32::TRANSPARENT }, ..Default::default() });
    }
    j
}
const HEAD: [f32; 6] = [2.0, 1.55, 1.25, 1.1, 1.0, 1.0];
pub fn show(ui: &mut egui::Ui, blocks: &[Block], k: &Look) {
    let s = k.size; ui.spacing_mut().item_spacing = egui::vec2(s * 0.4, 0.0);
    for b in blocks {
        match b {
            Block::Heading(l, t) => { let hs = s * HEAD[(*l as usize).clamp(1, 6) - 1]; ui.add_space(hs * 0.3); let w = ui.available_width(); ui.label(job(t, hs, true, false, k, w)); ui.add_space(hs * 0.25); }
            Block::Para(t) => { let w = ui.available_width(); ui.label(job(t, s, false, false, k, w)); ui.add_space(s * 0.6); }
            Block::Bullet(ind, t) => { ui.horizontal_top(|ui| { ui.add_space(s * (0.3 + 1.3 * *ind as f32)); ui.label(egui::RichText::new("•").size(s).color(k.accent)); let w = ui.available_width(); ui.label(job(t, s, false, false, k, w)); }); ui.add_space(s * 0.3); }
            Block::Numbered(ind, n, t) => { ui.horizontal_top(|ui| { ui.add_space(s * (0.3 + 1.3 * *ind as f32)); ui.label(egui::RichText::new(format!("{n}.")).size(s).color(k.accent)); let w = ui.available_width(); ui.label(job(t, s, false, false, k, w)); }); ui.add_space(s * 0.3); }
            Block::Quote(t) => { egui::Frame::new().fill(k.panel).inner_margin(egui::Margin::symmetric((s * 0.8) as i8, (s * 0.4) as i8)).show(ui, |ui| { let w = ui.available_width(); ui.label(job(t, s, false, true, k, w)); }); ui.add_space(s * 0.6); }
            Block::Code(t) => { egui::Frame::new().fill(k.panel).corner_radius(4.0).inner_margin(egui::Margin::same((s * 0.6) as i8)).show(ui, |ui| { ui.set_width(ui.available_width()); ui.label(egui::RichText::new(t).monospace().size(s * 0.9).color(k.ink)); }); ui.add_space(s * 0.6); }
            Block::Rule => { ui.add_space(s * 0.4); let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover()); ui.painter().rect_filled(r, 0.0, k.soft); ui.add_space(s * 0.8); }
        }
    }
}

pub fn esc(t: &str) -> String { t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;") }
fn inline_html(t: &str) -> String { spans(t).into_iter().map(|(t, f)| { let mut s = esc(&t); if f & 4 != 0 { s = format!("<code>{s}</code>"); } if f & 2 != 0 { s = format!("<i>{s}</i>"); } if f & 1 != 0 { s = format!("<b>{s}</b>"); } s }).collect() }
pub fn to_html(blocks: &[Block]) -> String {
    let (mut o, mut list) = (String::new(), "");
    for b in blocks {
        let want = match b { Block::Bullet(..) => "ul", Block::Numbered(..) => "ol", _ => "" };
        if want != list { if !list.is_empty() { o += &format!("</{list}>\n"); } if !want.is_empty() { o += &format!("<{want}>\n"); } list = want; }
        o += &match b {
            Block::Heading(l, t) => format!("<h{l}>{}</h{l}>\n", inline_html(t)), Block::Para(t) => format!("<p>{}</p>\n", inline_html(t)),
            Block::Bullet(i, t) => format!("<li style=\"margin-left:{}em\">{}</li>\n", *i as f32 * 1.5, inline_html(t)),
            Block::Numbered(i, n, t) => format!("<li value=\"{n}\" style=\"margin-left:{}em\">{}</li>\n", *i as f32 * 1.5, inline_html(t)),
            Block::Quote(t) => format!("<blockquote>{}</blockquote>\n", inline_html(t)), Block::Code(t) => format!("<pre>{}</pre>\n", esc(t)), Block::Rule => "<hr>\n".to_string(),
        };
    }
    if !list.is_empty() { o += &format!("</{list}>\n"); }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn reads_the_usual_markdown() {
        let b = parse("# Title\n\nSome **bold** text\nsame paragraph\n\n- one\n  - two\n1. first\n> said\n```\nlet x = 1;\n```\n---\n");
        assert_eq!(b, vec![Block::Heading(1, "Title".into()), Block::Para("Some **bold** text same paragraph".into()), Block::Bullet(0, "one".into()), Block::Bullet(1, "two".into()),
            Block::Numbered(0, "1".into(), "first".into()), Block::Quote("said".into()), Block::Code("let x = 1;".into()), Block::Rule]);
        assert_eq!(spans("a **b** *c* `d*e`"), vec![("a ".into(), 0), ("b".into(), 1), (" ".into(), 0), ("c".into(), 2), (" ".into(), 0), ("d*e".into(), 4)]);
        let h = to_html(&b); assert!(h.contains("<h1>Title</h1>") && h.contains("<b>bold</b>") && h.contains("<ul>") && h.contains("</ul>\n<ol>") && h.contains("<pre>let x = 1;</pre>"));
        assert_eq!(esc("<a&b>"), "&lt;a&amp;b&gt;");
    }
}

/// Markdown headings and bullets as an indented `- ` outline (headings are levels, bullets sit under their heading, plain lines are leaves).
pub fn md_to_outline(text: &str) -> String {
    let (mut out, mut level) = (String::new(), 0usize);
    for line in text.lines() {
        let t = line.trim_end(); let tt = t.trim_start(); if tt.is_empty() { continue; }
        if let Some(h) = tt.strip_prefix('#') { let n = 1 + h.chars().take_while(|c| *c == '#').count(); let title = h.trim_start_matches('#').trim(); if title.is_empty() { continue; } level = n; out += &format!("{}- {title}\n", "  ".repeat(n - 1)); }
        else if tt.starts_with(['-', '*', '+']) { let indent = (t.len() - tt.len()) / 2; out += &format!("{}- {}\n", "  ".repeat(level + indent), tt.trim_start_matches(['-', '*', '+']).trim()); }
        else { out += &format!("{}- {tt}\n", "  ".repeat(level)); }
    }
    out
}

#[cfg(test)]
mod outline_tests {
    use super::md_to_outline;
    #[test] fn headings_and_bullets_become_an_indented_outline() {
        let o = md_to_outline("# Game\n\n## Loop\n- Collect\n  - Embers\n- Avoid\n## Cast\nSmith\n");
        assert_eq!(o, "- Game\n  - Loop\n    - Collect\n      - Embers\n    - Avoid\n  - Cast\n    - Smith\n");
    }
}

