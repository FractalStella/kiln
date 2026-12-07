use crate::theme;
use eframe::egui::{self, Color32};

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Heading(u8, String),
    Para(String),
    Bullet(u8, String),
    Numbered(u8, String, String),
    Quote(String),
    Code(String),
    Rule,
    Task(u8, bool, String),
    Table(Vec<Vec<String>>),
    Image(String, String),
}

pub fn parse(src: &str) -> Vec<Block> {
    let (mut out, mut para, mut code): (Vec<Block>, String, Option<String>) = (vec![], String::new(), None);
    fn flush(para: &mut String, out: &mut Vec<Block>) {
        if !para.is_empty() {
            out.push(Block::Para(std::mem::take(para)));
        }
    }
    let lines: Vec<&str> = src.lines().collect();
    let mut at = 0;
    while at < lines.len() {
        let line = lines[at];
        at += 1;
        let t = line.trim();
        if code.is_some() {
            if t.starts_with("```") {
                out.push(Block::Code(code.take().unwrap_or_default()));
            } else if let Some(c) = &mut code {
                if !c.is_empty() {
                    c.push('\n');
                }
                c.push_str(line);
            }
            continue;
        }
        let indent = ((line.len() - line.trim_start().len()) / 2).min(4) as u8;
        if t.starts_with("```") {
            flush(&mut para, &mut out);
            code = Some(String::new());
            continue;
        }
        if t.is_empty() {
            flush(&mut para, &mut out);
            continue;
        }
        if t.contains('|') && lines.get(at).is_some_and(|n| is_divider(n)) {
            flush(&mut para, &mut out);
            let mut rows = vec![cells(t)];
            at += 1;
            while at < lines.len() && lines[at].contains('|') && !lines[at].trim().is_empty() {
                rows.push(cells(lines[at]));
                at += 1;
            }
            let wide = rows[0].len();
            for r in &mut rows {
                r.resize(wide, String::new());
            }
            out.push(Block::Table(rows));
            continue;
        }
        if let Some((done, rest)) = task(t) {
            flush(&mut para, &mut out);
            out.push(Block::Task(indent, done, rest.to_string()));
            continue;
        }
        if let Some((alt, src)) = t.strip_prefix("![").and_then(|r| r.strip_suffix(')')).and_then(|r| r.split_once("](")) {
            flush(&mut para, &mut out);
            out.push(Block::Image(alt.to_string(), src.to_string()));
            continue;
        }
        let hashes = t.bytes().take_while(|b| *b == b'#').count();
        let digits = t.bytes().take_while(|b| b.is_ascii_digit()).count();
        let block = if (1..=6).contains(&hashes) && t[hashes..].starts_with(' ') {
            Some(Block::Heading(hashes as u8, t[hashes..].trim().to_string()))
        } else if t.len() >= 3 && (t.bytes().all(|b| b == b'-') || t.bytes().all(|b| b == b'*')) {
            Some(Block::Rule)
        } else if let Some(r) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")).or_else(|| t.strip_prefix("+ ")) {
            Some(Block::Bullet(indent, r.trim().to_string()))
        } else if t == ">" || t.starts_with("> ") {
            Some(Block::Quote(t[1..].trim().to_string()))
        } else if (1..9).contains(&digits) && t[digits..].starts_with(". ") {
            Some(Block::Numbered(indent, t[..digits].to_string(), t[digits + 2..].trim().to_string()))
        } else {
            None
        };
        match block {
            Some(b) => {
                flush(&mut para, &mut out);
                out.push(b);
            }
            None => {
                if !para.is_empty() {
                    para.push(' ');
                }
                para.push_str(t);
            }
        }
    }
    if let Some(c) = code {
        out.push(Block::Code(c));
    }
    flush(&mut para, &mut out);
    out
}
fn is_divider(l: &str) -> bool {
    let t = l.trim();
    t.contains('-') && t.contains('|') && t.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ' | '\t'))
}
fn cells(l: &str) -> Vec<String> {
    let t = l.trim();
    let t = t.strip_prefix('|').unwrap_or(t);
    let t = t.strip_suffix('|').unwrap_or(t);
    t.split('|').map(|c| c.trim().to_string()).collect()
}
fn task(t: &str) -> Option<(bool, &str)> {
    let t = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")).or_else(|| t.strip_prefix("+ ")).unwrap_or(t);
    for (mark, done) in [("[ ]", false), ("[]", false), ("[x]", true), ("[X]", true)] {
        if let Some(r) = t.strip_prefix(mark)
            && (r.is_empty() || r.starts_with(' '))
        {
            return Some((done, r.trim()));
        }
    }
    None
}
pub fn toggle_task(src: &str, nth: usize) -> String {
    let (mut seen, mut code) = (0usize, false);
    src.split('\n')
        .map(|line| {
            let t = line.trim();
            if t.starts_with("```") {
                code = !code;
                return line.to_string();
            }
            let Some((done, _)) = (!code).then(|| task(t)).flatten() else { return line.to_string() };
            seen += 1;
            if seen - 1 != nth {
                return line.to_string();
            }
            let open = line.find('[').unwrap_or(0);
            let close = open + line[open..].find(']').unwrap_or(0);
            format!("{}[{}]{}", &line[..open], if done { " " } else { "x" }, &line[close + 1..])
        })
        .collect::<Vec<_>>()
        .join("\n")
}
pub fn spans(text: &str) -> Vec<(String, u8)> {
    let c: Vec<char> = text.chars().collect();
    let (mut out, mut cur, mut f, mut i) = (vec![], String::new(), 0u8, 0);
    while i < c.len() {
        let step = if c[i] == '`' {
            Some((4, 1))
        } else if f & 4 != 0 {
            None
        } else if c[i] == '*' && c.get(i + 1) == Some(&'*') {
            Some((1, 2))
        } else if c[i] == '*' {
            Some((2, 1))
        } else {
            None
        };
        match step {
            Some((bit, n)) => {
                if !cur.is_empty() {
                    out.push((std::mem::take(&mut cur), f));
                }
                f ^= bit;
                i += n;
            }
            None => {
                cur.push(c[i]);
                i += 1;
            }
        }
    }
    if !cur.is_empty() {
        out.push((cur, f));
    }
    out
}

#[derive(Clone, Copy)]
pub struct Look {
    pub size: f32,
    pub ink: Color32,
    pub soft: Color32,
    pub accent: Color32,
    pub panel: Color32,
}
fn job(text: &str, size: f32, strong: bool, slanted: bool, k: &Look, width: f32) -> egui::text::LayoutJob {
    let mut j = egui::text::LayoutJob::default();
    j.wrap.max_width = width;
    for (t, f) in spans(text) {
        let family = if f & 4 != 0 {
            egui::FontFamily::Monospace
        } else if strong || f & 1 != 0 {
            theme::semibold()
        } else {
            egui::FontFamily::Proportional
        };
        j.append(
            &t,
            0.0,
            egui::TextFormat {
                font_id: egui::FontId::new(size, family),
                color: k.ink,
                italics: slanted || f & 2 != 0,
                background: if f & 4 != 0 { k.panel } else { Color32::TRANSPARENT },
                ..Default::default()
            },
        );
    }
    j
}
const HEAD: [f32; 6] = [2.0, 1.55, 1.25, 1.1, 1.0, 1.0];
pub fn show(ui: &mut egui::Ui, blocks: &[Block], k: &Look) {
    show_rich(ui, blocks, k, &mut |_| None);
}
pub fn show_rich(
    ui: &mut egui::Ui,
    blocks: &[Block],
    k: &Look,
    picture: &mut dyn FnMut(&str) -> Option<egui::TextureHandle>,
) -> Option<usize> {
    let (mut clicked, mut tasks, mut tables) = (None, 0usize, 0usize);
    let s = k.size;
    ui.spacing_mut().item_spacing = egui::vec2(s * 0.4, 0.0);
    for b in blocks {
        match b {
            Block::Heading(l, t) => {
                let hs = s * HEAD[(*l as usize).clamp(1, 6) - 1];
                ui.add_space(hs * 0.3);
                let w = ui.available_width();
                ui.label(job(t, hs, true, false, k, w));
                ui.add_space(hs * 0.25);
            }
            Block::Para(t) => {
                let w = ui.available_width();
                ui.label(job(t, s, false, false, k, w));
                ui.add_space(s * 0.6);
            }
            Block::Bullet(ind, t) => {
                ui.horizontal_top(|ui| {
                    ui.add_space(s * (0.3 + 1.3 * *ind as f32));
                    ui.label(egui::RichText::new("•").size(s).color(k.accent));
                    let w = ui.available_width();
                    ui.label(job(t, s, false, false, k, w));
                });
                ui.add_space(s * 0.3);
            }
            Block::Numbered(ind, n, t) => {
                ui.horizontal_top(|ui| {
                    ui.add_space(s * (0.3 + 1.3 * *ind as f32));
                    ui.label(egui::RichText::new(format!("{n}.")).size(s).color(k.accent));
                    let w = ui.available_width();
                    ui.label(job(t, s, false, false, k, w));
                });
                ui.add_space(s * 0.3);
            }
            Block::Quote(t) => {
                egui::Frame::new().fill(k.panel).inner_margin(egui::Margin::symmetric((s * 0.8) as i8, (s * 0.4) as i8)).show(ui, |ui| {
                    let w = ui.available_width();
                    ui.label(job(t, s, false, true, k, w));
                });
                ui.add_space(s * 0.6);
            }
            Block::Code(t) => {
                egui::Frame::new().fill(k.panel).corner_radius(4.0).inner_margin(egui::Margin::same((s * 0.6) as i8)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(egui::RichText::new(t).monospace().size(s * 0.9).color(k.ink));
                });
                ui.add_space(s * 0.6);
            }
            Block::Task(ind, done, t) => {
                let nth = tasks;
                tasks += 1;
                ui.horizontal_top(|ui| {
                    ui.add_space(s * (0.3 + 1.3 * *ind as f32));
                    let mut on = *done;
                    if ui.checkbox(&mut on, "").changed() {
                        clicked = Some(nth);
                    }
                    let w = ui.available_width();
                    let mut j = job(t, s, false, false, k, w);
                    if *done {
                        for f in &mut j.sections {
                            f.format.strikethrough = egui::Stroke::new(1.0, k.ink.gamma_multiply(0.6));
                            f.format.color = k.ink.gamma_multiply(0.6);
                        }
                    }
                    ui.label(j);
                });
                ui.add_space(s * 0.3);
            }
            Block::Table(rows) => {
                tables += 1;
                let cols = rows.first().map_or(0, Vec::len).max(1);
                let w = ((ui.available_width() - 16.0) / cols as f32 - 14.0).clamp(40.0, 320.0);
                egui::Frame::new().stroke(egui::Stroke::new(1.0, k.soft)).corner_radius(4.0).inner_margin(egui::Margin::same(6)).show(
                    ui,
                    |ui| {
                        egui::ScrollArea::horizontal().id_salt(("md_table_scroll", tables)).show(ui, |ui| {
                            egui::Grid::new(("md_table", tables)).striped(true).spacing(egui::vec2(14.0, 6.0)).max_col_width(w).show(
                                ui,
                                |ui| {
                                    for (r, row) in rows.iter().enumerate() {
                                        for c in row {
                                            ui.label(job(c, s, r == 0, false, k, w));
                                        }
                                        ui.end_row();
                                    }
                                },
                            );
                        });
                    },
                );
                ui.add_space(s * 0.6);
            }
            Block::Image(alt, src) => {
                match picture(src) {
                    Some(t) => {
                        let sz = t.size_vec2();
                        let w = ui.available_width().min(sz.x);
                        ui.add(egui::Image::new(&t).fit_to_exact_size(egui::vec2(w, w * sz.y / sz.x.max(1.0))).corner_radius(4.0))
                            .on_hover_text(alt.as_str());
                    }
                    None => {
                        ui.label(egui::RichText::new(format!("[picture: {alt}]")).size(s * 0.9).color(k.ink.gamma_multiply(0.6)));
                    }
                }
                ui.add_space(s * 0.6);
            }
            Block::Rule => {
                ui.add_space(s * 0.4);
                let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
                ui.painter().rect_filled(r, 0.0, k.soft);
                ui.add_space(s * 0.8);
            }
        }
    }
    clicked
}

pub use crate::util::text::xml_text as esc;
fn inline_html(t: &str) -> String {
    spans(t)
        .into_iter()
        .map(|(t, f)| {
            let mut s = esc(&t);
            if f & 4 != 0 {
                s = format!("<code>{s}</code>");
            }
            if f & 2 != 0 {
                s = format!("<i>{s}</i>");
            }
            if f & 1 != 0 {
                s = format!("<b>{s}</b>");
            }
            s
        })
        .collect()
}
pub fn to_html(blocks: &[Block]) -> String {
    let (mut o, mut list) = (String::new(), "");
    for b in blocks {
        let want = match b {
            Block::Bullet(..) => "ul",
            Block::Numbered(..) => "ol",
            _ => "",
        };
        if want != list {
            if !list.is_empty() {
                o += &format!("</{list}>\n");
            }
            if !want.is_empty() {
                o += &format!("<{want}>\n");
            }
            list = want;
        }
        o += &match b {
            Block::Heading(l, t) => format!("<h{l}>{}</h{l}>\n", inline_html(t)),
            Block::Para(t) => format!("<p>{}</p>\n", inline_html(t)),
            Block::Bullet(i, t) => format!("<li style=\"margin-left:{}em\">{}</li>\n", *i as f32 * 1.5, inline_html(t)),
            Block::Numbered(i, n, t) => format!("<li value=\"{n}\" style=\"margin-left:{}em\">{}</li>\n", *i as f32 * 1.5, inline_html(t)),
            Block::Quote(t) => format!("<blockquote>{}</blockquote>\n", inline_html(t)),
            Block::Code(t) => format!("<pre>{}</pre>\n", esc(t)),
            Block::Rule => "<hr>\n".to_string(),
            Block::Task(i, done, t) => format!(
                "<p style=\"margin-left:{}em\">{} {}</p>\n",
                *i as f32 * 1.5,
                if *done { "&#9745;" } else { "&#9744;" },
                inline_html(t)
            ),
            Block::Table(rows) => format!(
                "<table>\n{}</table>\n",
                rows.iter()
                    .enumerate()
                    .map(|(r, row)| {
                        let tag = if r == 0 { "th" } else { "td" };
                        format!("<tr>{}</tr>\n", row.iter().map(|c| format!("<{tag}>{}</{tag}>", inline_html(c))).collect::<String>())
                    })
                    .collect::<String>()
            ),
            Block::Image(alt, src) => {
                format!("<p><img src=\"{}\" alt=\"{}\"></p>\n", esc(src).replace('"', "&quot;"), esc(alt).replace('"', "&quot;"))
            }
        };
    }
    if !list.is_empty() {
        o += &format!("</{list}>\n");
    }
    o
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/office/md/tests.rs"]
mod tests;

/// Markdown headings and bullets as an indented `- ` outline (headings are levels, bullets sit under their heading, plain lines are leaves).
pub fn md_to_outline(text: &str) -> String {
    let (mut out, mut level) = (String::new(), 0usize);
    for line in text.lines() {
        let t = line.trim_end();
        let tt = t.trim_start();
        if tt.is_empty() {
            continue;
        }
        if let Some(h) = tt.strip_prefix('#') {
            let n = 1 + h.chars().take_while(|c| *c == '#').count();
            let title = h.trim_start_matches('#').trim();
            if title.is_empty() {
                continue;
            }
            level = n;
            out += &format!("{}- {title}\n", "  ".repeat(n - 1));
        } else if tt.starts_with(['-', '*', '+']) {
            let indent = (t.len() - tt.len()) / 2;
            out += &format!("{}- {}\n", "  ".repeat(level + indent), tt.trim_start_matches(['-', '*', '+']).trim());
        } else {
            out += &format!("{}- {tt}\n", "  ".repeat(level));
        }
    }
    out
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/office/md/outline_tests.rs"]
mod outline_tests;
