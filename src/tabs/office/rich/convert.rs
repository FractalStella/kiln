use super::super::md;
use super::doc::*;

pub fn inline(t: &str) -> Vec<Run> {
    let c: Vec<char> = t.chars().collect();
    let mut out: Vec<Run> = vec![];
    let mut st = Style::default();
    let mut cur = String::new();
    let mut i = 0;
    let flush = |cur: &mut String, out: &mut Vec<Run>, st: &Style| {
        if !cur.is_empty() {
            out.push(Run::new(std::mem::take(cur), st.clone()));
        }
    };
    while i < c.len() {
        let code = st.font == Some(Font::Mono);
        if c[i] == '`' {
            flush(&mut cur, &mut out, &st);
            st.font = if code { None } else { Some(Font::Mono) };
            i += 1;
            continue;
        }
        if code {
            cur.push(c[i]);
            i += 1;
            continue;
        }
        if c[i] == '\\' && i + 1 < c.len() {
            cur.push(c[i + 1]);
            i += 2;
            continue;
        }
        if c[i] == '*' && c.get(i + 1) == Some(&'*') {
            flush(&mut cur, &mut out, &st);
            st.bold = !st.bold;
            i += 2;
            continue;
        }
        if c[i] == '~' && c.get(i + 1) == Some(&'~') {
            flush(&mut cur, &mut out, &st);
            st.strike = !st.strike;
            i += 2;
            continue;
        }
        if c[i] == '*' || (c[i] == '_' && (i == 0 || !c[i - 1].is_alphanumeric())) || (c[i] == '_' && st.italic) {
            flush(&mut cur, &mut out, &st);
            st.italic = !st.italic;
            i += 1;
            continue;
        }
        if c[i] == '['
            && let Some(close) = (i + 1..c.len()).find(|&k| c[k] == ']')
            && c.get(close + 1) == Some(&'(')
            && let Some(end) = (close + 2..c.len()).find(|&k| c[k] == ')')
        {
            flush(&mut cur, &mut out, &st);
            let text: String = c[i + 1..close].iter().collect();
            let url: String = c[close + 2..end].iter().collect();
            for mut r in inline(&text) {
                r.style.link = Some(url.clone());
                r.style.bold |= st.bold;
                r.style.italic |= st.italic;
                out.push(r);
            }
            i = end + 1;
            continue;
        }
        cur.push(c[i]);
        i += 1;
    }
    flush(&mut cur, &mut out, &st);
    out
}
fn para(kind: Kind, t: &str) -> Para {
    Para { kind, runs: inline(t), ..Default::default() }
}

pub fn from_markdown(src: &str) -> Vec<Block> {
    let mut out = vec![];
    let lines: Vec<&str> = src.lines().collect();
    let mut i = 0;
    let mut chunk = String::new();
    let flush = |chunk: &mut String, out: &mut Vec<Block>| {
        if !chunk.is_empty() {
            for b in md::parse(chunk) {
                out.push(block(b));
            }
            chunk.clear();
        }
    };
    while i < lines.len() {
        let t = lines[i].trim();
        if t.starts_with('|') && lines.get(i + 1).is_some_and(|n| n.trim().starts_with('|') && n.contains("---")) {
            flush(&mut chunk, &mut out);
            let cells = |l: &str| l.trim().trim_matches('|').split('|').map(|c| para(Kind::Body, c.trim())).collect::<Vec<_>>();
            let mut tb = Table { rows: vec![cells(t)], widths: vec![], header: true };
            i += 2;
            while i < lines.len() && lines[i].trim().starts_with('|') {
                tb.rows.push(cells(lines[i]));
                i += 1;
            }
            tb.widths = vec![1.0; tb.cols()];
            out.push(Block::Table(tb));
            continue;
        }
        let ind = ((lines[i].len() - lines[i].trim_start().len()) / 2).min(8) as u8;
        if let Some(r) = t
            .strip_prefix("- [ ] ")
            .or(t.strip_prefix("* [ ] "))
            .map(|r| (r, false))
            .or(t.strip_prefix("- [x] ").or(t.strip_prefix("- [X] ")).map(|r| (r, true)))
        {
            flush(&mut chunk, &mut out);
            let mut p = para(Kind::Body, r.0);
            p.list = Some(ListKind::Check);
            p.checked = r.1;
            p.level = ind;
            out.push(Block::Para(p));
            i += 1;
            continue;
        }
        if t.starts_with("![") && t.ends_with(')') {
            flush(&mut chunk, &mut out);
            out.push(Block::Para(para(Kind::Body, t)));
            i += 1;
            continue;
        }
        chunk.push_str(lines[i]);
        chunk.push('\n');
        i += 1;
    }
    flush(&mut chunk, &mut out);
    out
}
fn block(b: md::Block) -> Block {
    Block::Para(match b {
        md::Block::Heading(l, t) => para(Kind::heading(l), &t),
        md::Block::Para(t) => para(Kind::Body, &t),
        md::Block::Quote(t) => para(Kind::Quote, &t),
        md::Block::Bullet(l, t) => Para { list: Some(ListKind::Bullet), level: l, ..para(Kind::Body, &t) },
        md::Block::Numbered(l, _, t) => Para { list: Some(ListKind::Number), level: l, ..para(Kind::Body, &t) },
        md::Block::Code(t) => {
            let mut p = Para::new(Kind::Code, &t);
            p.normalize();
            p
        }
        md::Block::Rule => return Block::Rule,
        md::Block::Task(l, done, t) => Para { list: Some(ListKind::Check), checked: done, level: l, ..para(Kind::Body, &t) },
        md::Block::Image(alt, src) => para(Kind::Body, &format!("![{alt}]({src})")),
        md::Block::Table(rows) => {
            let mut tb = Table {
                rows: rows.iter().map(|r| r.iter().map(|c| para(Kind::Body, c)).collect()).collect(),
                widths: vec![],
                header: true,
            };
            tb.widths = vec![1.0; tb.cols()];
            return Block::Table(tb);
        }
    })
}
pub fn from_text(t: &str) -> Vec<Block> {
    t.replace("\r\n", "\n").split('\n').map(|l| Block::Para(Para::new(Kind::Body, l))).collect()
}

fn md_runs(p: &Para) -> String {
    p.runs
        .iter()
        .map(|r| {
            let mut t =
                if r.style.font == Some(Font::Mono) { format!("`{}`", r.text) } else { r.text.replace('*', "\\*").replace('\n', "  \n") };
            let s = &r.style;
            let w = |t: String, m: &str| if t.trim().is_empty() { t } else { format!("{m}{t}{m}") };
            if s.italic {
                t = w(t, "*");
            }
            if s.bold {
                t = w(t, "**");
            }
            if s.strike {
                t = w(t, "~~");
            }
            if let Some(l) = &s.link {
                t = format!("[{t}]({l})");
            }
            t
        })
        .collect()
}
pub fn to_markdown(d: &Doc) -> String {
    let mut o = String::new();
    let mut prev_list = false;
    let mut num = [0usize; 9];
    for b in &d.blocks {
        let list = matches!(b, Block::Para(p) if p.list.is_some());
        if !o.is_empty() && !(list && prev_list) {
            o.push('\n');
        }
        match b {
            Block::Para(p) => {
                let t = md_runs(p);
                let ind = "  ".repeat(p.level as usize);
                if p.list.is_none() {
                    num = [0; 9];
                }
                o += &match (p.list, p.kind) {
                    (Some(ListKind::Bullet), _) => format!("{ind}- {t}\n"),
                    (Some(ListKind::Check), _) => format!("{ind}- [{}] {t}\n", if p.checked { "x" } else { " " }),
                    (Some(ListKind::Number), _) => {
                        let l = p.level as usize;
                        num[l] += 1;
                        for n in num.iter_mut().skip(l + 1) {
                            *n = 0;
                        }
                        format!("{ind}{}. {t}\n", num[l])
                    }
                    (_, Kind::Title) | (_, Kind::H1) => format!("# {t}\n"),
                    (_, Kind::H2) => format!("## {t}\n"),
                    (_, Kind::H3) => format!("### {t}\n"),
                    (_, Kind::Quote) => format!("> {t}\n"),
                    (_, Kind::Code) => format!("```\n{}\n```\n", p.text()),
                    (_, Kind::Subtitle) => format!("*{t}*\n"),
                    _ => format!("{t}\n"),
                };
            }
            Block::Table(t) => {
                for (i, r) in t.rows.iter().enumerate() {
                    o += &format!(
                        "| {} |\n",
                        r.iter().map(|c| md_runs(c).replace('|', "\\|").replace('\n', " ")).collect::<Vec<_>>().join(" | ")
                    );
                    if i == 0 {
                        o += &format!("|{}\n", "---|".repeat(r.len()));
                    }
                }
            }
            Block::Image(i) => o += &format!("![{}](data:image;base64,{})\n", i.alt, b64::encode(&i.data)),
            Block::Rule => o += "---\n",
        }
        prev_list = list;
    }
    o
}

pub use crate::util::xml_attr as esc;
fn hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}
pub fn runs_html(p: &Para) -> String {
    p.runs
        .iter()
        .map(|r| {
            let s = &r.style;
            let mut t = esc(&r.text).replace('\n', "<br>");
            let mut css = vec![];
            if let Some(f) = s.face.clone().or_else(|| s.font.map(|f| f.office_name().to_string())) {
                css.push(format!("font-family:'{}'", f.replace(['\'', '"', '<', ';'], "")));
            }
            if let Some(z) = s.size {
                css.push(format!("font-size:{z}pt"));
            }
            if let Some(c) = s.color {
                css.push(format!("color:{}", hex(c)));
            }
            if let Some(c) = s.highlight {
                css.push(format!("background:{}", hex(c)));
            }
            if !css.is_empty() {
                t = format!("<span style=\"{}\">{t}</span>", css.join(";"));
            }
            if s.script == 1 {
                t = format!("<sup>{t}</sup>");
            }
            if s.script == -1 {
                t = format!("<sub>{t}</sub>");
            }
            if s.strike {
                t = format!("<s>{t}</s>");
            }
            if s.underline {
                t = format!("<u>{t}</u>");
            }
            if s.italic {
                t = format!("<em>{t}</em>");
            }
            if s.bold {
                t = format!("<strong>{t}</strong>");
            }
            if let Some(l) = &s.link {
                t = format!("<a href=\"{}\">{t}</a>", esc(l));
            }
            t
        })
        .collect()
}
fn para_css(p: &Para) -> String {
    let mut c = vec![];
    match p.align {
        Align::Center => c.push("text-align:center".to_string()),
        Align::Right => c.push("text-align:right".into()),
        Align::Justify => c.push("text-align:justify".into()),
        _ => {}
    }
    if p.indent > 0.0 {
        c.push(format!("margin-left:{}pt", p.indent));
    }
    if p.first != 0.0 {
        c.push(format!("text-indent:{}pt", p.first));
    }
    if p.spacing > 0.0 {
        c.push(format!("line-height:{}", p.spacing * 1.2));
    }
    if p.page_break {
        c.push("break-before:page".into());
    }
    if c.is_empty() { String::new() } else { format!(" style=\"{}\"", c.join(";")) }
}
pub fn to_html(d: &Doc) -> String {
    let (pw, ph) = d.page.size();
    let m = d.page.margins;
    let mut body = String::new();
    let mut open: Vec<&str> = vec![];
    for b in &d.blocks {
        let (want, lvl) = match b {
            Block::Para(p) if p.list.is_some() => (if p.list == Some(ListKind::Number) { "ol" } else { "ul" }, p.level as usize + 1),
            _ => ("", 0),
        };
        while open.len() > lvl || (open.len() == lvl && lvl > 0 && open.last() != Some(&want)) {
            body += &format!("</{}>\n", open.pop().unwrap_or("ul"));
        }
        while open.len() < lvl {
            body += &format!("<{want}>\n");
            open.push(want);
        }
        match b {
            Block::Para(p) if p.list.is_some() => {
                body += &format!(
                    "<li{}>{}{}</li>\n",
                    para_css(p),
                    if p.list == Some(ListKind::Check) { if p.checked { "&#9745; " } else { "&#9744; " } } else { "" },
                    runs_html(p)
                )
            }
            Block::Para(p) => {
                let tag = match p.kind {
                    Kind::Title => "h1 class=\"title\"",
                    Kind::Subtitle => "p class=\"subtitle\"",
                    Kind::H1 => "h1",
                    Kind::H2 => "h2",
                    Kind::H3 => "h3",
                    Kind::Quote => "blockquote",
                    Kind::Code => "pre",
                    Kind::Body => "p",
                };
                let close = tag.split(' ').next().unwrap_or("p");
                let inner = if p.kind == Kind::Code {
                    esc(&p.text())
                } else if p.is_empty() {
                    "<br>".into()
                } else {
                    runs_html(p)
                };
                body += &format!("<{tag}{}>{inner}</{close}>\n", para_css(p));
            }
            Block::Table(t) => {
                body += "<table>\n";
                for (i, r) in t.rows.iter().enumerate() {
                    let c = if t.header && i == 0 { "th" } else { "td" };
                    body += &format!(
                        "<tr>{}</tr>\n",
                        r.iter().map(|p| format!("<{c}{}>{}</{c}>", para_css(p), runs_html(p))).collect::<String>()
                    );
                }
                body += "</table>\n";
            }
            Block::Image(im) => {
                let al = match im.align {
                    Align::Center => "margin:0 auto",
                    Align::Right => "margin-left:auto",
                    _ => "",
                };
                body += &format!(
                    "<img src=\"data:image;base64,{}\" alt=\"{}\" style=\"display:block;width:{}pt;height:{}pt;{al}\">\n",
                    b64::encode(&im.data),
                    esc(&im.alt),
                    im.w,
                    im.h
                );
            }
            Block::Rule => body += "<hr>\n",
        }
    }
    while let Some(t) = open.pop() {
        body += &format!("</{t}>\n");
    }
    let title = if d.title.trim().is_empty() { "Document".to_string() } else { esc(d.title.trim()) };
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>{title}</title><style>\n@page{{size:{pw}pt {ph}pt;margin:{}pt {}pt {}pt {}pt}}\nbody{{font:11pt/1.38 Inter,Helvetica,Arial,sans-serif;color:#1c1816;max-width:{}pt;margin:2em auto}}\nh1,h2,h3{{line-height:1.2}}h1.title{{font-size:26pt}}.subtitle{{font-size:15pt;color:#706862}}\npre{{background:#f2eee8;padding:.6em;font:10pt 'JetBrains Mono',monospace;white-space:pre-wrap}}blockquote{{border-left:3px solid #d6a078;margin-left:0;padding-left:1em;font-style:italic;color:#544c46}}\ntable{{border-collapse:collapse;width:100%}}td,th{{border:1px solid #c4bcb4;padding:4pt;vertical-align:top;text-align:left}}th{{background:#f2eee8}}\n.hd,.ft{{color:#706862;font-size:9pt}}\n</style></head><body>\n{}{body}{}</body></html>\n",
        m[0],
        m[1],
        m[2],
        m[3],
        pw - m[1] - m[3],
        if d.header.trim().is_empty() { String::new() } else { format!("<div class=\"hd\">{}</div>\n", esc(d.header.trim())) },
        if d.footer.trim().is_empty() { String::new() } else { format!("<div class=\"ft\">{}</div>\n", esc(d.footer.trim())) }
    )
}

#[cfg(test)]
#[path = "../../../../tests/unit/tabs/office/rich/convert/tests.rs"]
mod tests;
