// Markdown: parse to blocks, inline spans, tasks, HTML and outlines. Drawing it is ui/markdown.rs.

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
        if let Some((alt, src)) = html_img(t) {
            flush(&mut para, &mut out);
            out.push(Block::Image(alt, src));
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
/// A heading of a text: its level (1 to 6), its words without marks, and the character where its line ends.
#[derive(Clone, Debug, PartialEq)]
pub struct Heading {
    pub level: u8,
    pub words: String,
    pub end: usize,
}

/// The headings of `src` in order, the ones `parse` draws: a `#` line inside fenced code is not one.
pub fn headings(src: &str) -> Vec<Heading> {
    let (mut out, mut code, mut at) = (vec![], false, 0);
    for line in src.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let end = at + line.chars().count();
        // The line break, and the `\r` before it where the text has them.
        at = end + 1 + usize::from(src.contains("\r\n"));
        let t = line.trim();
        if t.starts_with("```") {
            code = !code;
            continue;
        }
        let hashes = t.bytes().take_while(|b| *b == b'#').count();
        if !code && (1..=6).contains(&hashes) && t[hashes..].starts_with(' ') {
            let words = linked_spans(t[hashes..].trim()).into_iter().map(|(run, ..)| run).collect();
            out.push(Heading { level: hashes as u8, words, end });
        }
    }
    out
}

/// Where a link leads: to the note of its name (`[[name]]`), or to a web page (`[words](https://…)`).
#[derive(Clone, Debug, PartialEq)]
pub enum Link {
    Note,
    Web(String),
}

/// Where the links of `text` stand: the bytes of the whole link, the words it shows, and where it leads.
/// What is written inside code, a block or between backticks, is no link.
fn links(text: &str) -> Vec<(std::ops::Range<usize>, &str, Link)> {
    let (mut out, mut start, mut fenced) = (vec![], 0, false);
    for line in text.split_inclusive('\n') {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        } else if !fenced {
            let (mut at, mut code) = (0, false);
            while let Some(found) = line[at..].find(['`', '[']) {
                at += found;
                let rest = &line[at..];
                let link = if code { None } else { note_link(rest).or_else(|| web_link(rest).filter(|_| !line[..at].ends_with('!'))) };
                if let Some((long, words, to)) = link {
                    if !words.is_empty() {
                        out.push((start + at..start + at + long, words, to));
                    }
                    at += long;
                } else {
                    code ^= rest.starts_with('`');
                    at += 1;
                }
            }
        }
        start += line.len();
    }
    out
}

/// The `[[name]]` that `rest` starts with: its length, and the name without spaces around it.
fn note_link(rest: &str) -> Option<(usize, &str, Link)> {
    let (name, _) = rest.strip_prefix("[[")?.split_once("]]")?;
    Some(("[[".len() + name.len() + "]]".len(), name.trim(), Link::Note))
}

/// The `[words](address)` that `rest` starts with. Only web addresses: a note must not start programs or open files.
fn web_link(rest: &str) -> Option<(usize, &str, Link)> {
    let (words, after) = rest.strip_prefix('[')?.split_once("](")?;
    // An address may hold brackets of its own, in pairs.
    let mut open = 0;
    let end = after.find(|c: char| {
        open += i32::from(c == '(') - i32::from(c == ')');
        open < 0
    })?;
    let address = &after[..end];
    let host = address.strip_prefix("https://").or_else(|| address.strip_prefix("http://"))?;
    let plain = !words.contains(['[', ']', '`']) && !host.is_empty() && !address.contains(char::is_whitespace);
    plain.then(|| ("[".len() + words.len() + "](".len() + address.len() + ")".len(), words.trim(), Link::Web(address.to_string())))
}

/// Where the `[[name]]` links of `text` stand: the bytes of the whole link, and the name without spaces around it.
pub fn wiki_links(text: &str) -> Vec<(std::ops::Range<usize>, &str)> {
    links(text).into_iter().filter(|l| l.2 == Link::Note).map(|(at, name, _)| (at, name)).collect()
}

/// `spans` that also tells links apart: the run of a link is the words it shows, with where it leads. A link written
/// inside code stays as typed.
pub fn linked_spans(text: &str) -> Vec<(String, u8, Option<Link>)> {
    // The two marks stand in for the brackets, so bold and italics still pair up across a link.
    const OPEN: char = '\u{1}';
    const CLOSE: char = '\u{2}';
    let (mut marked, mut from, mut leads) = (String::new(), 0, vec![]);
    for (at, words, to) in links(text) {
        marked.push_str(&text[from..at.start]);
        marked.push(OPEN);
        marked.push_str(words);
        marked.push(CLOSE);
        from = at.end;
        leads.push(to);
    }
    marked.push_str(&text[from..]);
    let mut leads = leads.into_iter();
    let (mut out, mut link) = (vec![], None);
    for (run, style) in spans(&marked) {
        let mut piece = String::new();
        let mut put = |piece: &mut String, link: &Option<Link>| {
            if !piece.is_empty() {
                out.push((std::mem::take(piece), style, link.clone()));
            }
        };
        for c in run.chars() {
            if c == OPEN || c == CLOSE {
                put(&mut piece, &link);
                link = if c == OPEN { leads.next() } else { None };
            } else {
                piece.push(c);
            }
        }
        put(&mut piece, &link);
    }
    out
}

/// The `#tags` written in `text`: where each stands, with its `#`, and its word. A tag is a word that starts with `#`
/// and holds letters, digits, `-` or `_`, not digits alone.
pub fn tag_marks(text: &str) -> Vec<(std::ops::Range<usize>, &str)> {
    let cut = |c: char| c.is_whitespace() || matches!(c, ',' | '.' | ';' | '(' | ')');
    let mut at = 0;
    let mut out = vec![];
    for piece in text.split_inclusive(cut) {
        let word = piece.trim_end_matches(cut);
        if let Some(tag) = word.strip_prefix('#')
            && !tag.is_empty()
            && tag.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_')
            && !tag.chars().all(|c| c.is_ascii_digit())
        {
            out.push((at..at + word.len(), tag));
        }
        at += piece.len();
    }
    out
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

/// A line that is one HTML `<img src=".." alt="..">` tag (what GitHub and chat apps paste for a picture).
fn html_img(t: &str) -> Option<(String, String)> {
    let inner = t.strip_prefix("<img")?.strip_suffix('>')?.trim_end_matches('/');
    if !inner.starts_with(char::is_whitespace) || inner.contains('<') {
        return None;
    }
    // First match wins; a src URL that itself contains " alt=" is not supported.
    let attr = |name: &str| {
        let at = inner.find(&format!(" {name}="))? + name.len() + 2;
        let rest = &inner[at..];
        let q = rest.chars().next().filter(|c| *c == '"' || *c == '\'')?;
        rest[1..].split(q).next().map(str::to_string)
    };
    Some((attr("alt").unwrap_or_default(), attr("src")?))
}

#[cfg(test)]
#[path = "../../tests/unit/formats/md/tests.rs"]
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
#[path = "../../tests/unit/formats/md/outline_tests.rs"]
mod outline_tests;
