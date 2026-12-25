use super::model::*;
use std::collections::HashMap;

#[derive(Clone, Debug)]
struct Row {
    at: usize,
    text: String,
}

type Loose = Vec<(String, String)>;

struct Builder<'a> {
    d: &'a mut Dialogue,
    graph: Graph,
    rows: Vec<Row>,
    i: usize,
    labels: HashMap<String, String>,
    jumps: Vec<(String, String, String, usize)>,
    errors: &'a mut Vec<String>,
    waits: Vec<f64>,
    /// Tags on rows of their own: ink gives them to the line that comes next.
    tags_above: Vec<String>,
    /// Names of gathers, `- (name)`, waiting for the node they lead to.
    gathers: Vec<String>,
}

fn strip_comments(source: &str) -> Vec<Row> {
    let mut out = vec![];
    let mut block = false;
    for (n, line) in source.lines().enumerate() {
        let c: Vec<char> = line.chars().collect();
        let mut kept = String::new();
        let mut i = 0;
        while i < c.len() {
            if block {
                if c[i] == '*' && c.get(i + 1) == Some(&'/') {
                    block = false;
                    i += 2;
                } else {
                    i += 1;
                }
                continue;
            }
            if c[i] == '\\' && i + 1 < c.len() {
                kept.push(c[i]);
                kept.push(c[i + 1]);
                i += 2;
                continue;
            }
            if c[i] == '/' && c.get(i + 1) == Some(&'/') {
                break;
            }
            if c[i] == '/' && c.get(i + 1) == Some(&'*') {
                block = true;
                i += 2;
                continue;
            }
            kept.push(c[i]);
            i += 1;
        }
        let t = kept.trim();
        if !t.is_empty() {
            out.push(Row { at: n + 1, text: t.to_string() });
        }
    }
    out
}

fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            if let Some(n) = it.next() {
                out.push(n);
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn find_plain(s: &str, needle: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(k) = s[from..].find(needle) {
        let at = from + k;
        if s[..at].chars().rev().take_while(|c| *c == '\\').count() % 2 == 0 {
            return Some(at);
        }
        from = at + needle.len();
    }
    None
}

/// What stands before the first tag of a row, and its tags.
fn split_tags(row: &str) -> (&str, Vec<String>) {
    let Some(k) = find_plain(row, "#") else { return (row, vec![]) };
    let mut tags = vec![];
    let mut rest = &row[k + 1..];
    while let Some(j) = find_plain(rest, "#") {
        tags.push(rest[..j].trim().to_string());
        rest = &rest[j + 1..];
    }
    tags.push(rest.trim().to_string());
    tags.retain(|t| !t.is_empty());
    (&row[..k], tags)
}

/// Whether a row is only tags. `#wait:` is a node of its own.
fn only_tags(row: &str) -> bool {
    row.starts_with('#') && !row.starts_with("#wait:") && find_plain(row, "->").is_none()
}

/// Whether a row is something said, not a divert, a choice or logic.
fn is_said(row: &str) -> bool {
    marks(row).0 == 0
        && !row.starts_with(['=', '~', '}'])
        && !row.starts_with("->")
        && !row.starts_with("#wait:")
        && !(row.starts_with('{') && row.ends_with(':'))
}

/// Whether `Name: text` is read as this name speaking. A speaker with any other name needs a `#speaker:` tag.
pub fn reads_as_name(name: &str) -> bool {
    !name.is_empty()
        && name.split_whitespace().count() <= 3
        && name.chars().all(|c| c.is_alphanumeric() || matches!(c, ' ' | '\'' | '-' | '.' | '_'))
}

/// The name in a gather's `(name)`, and what comes after it.
fn gather_name(rest: &str) -> Option<(&str, &str)> {
    let (name, after) = rest.strip_prefix('(')?.split_once(')')?;
    let name = name.trim();
    (!name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_')).then(|| (name, after.trim_start()))
}

fn take_braced(s: &str) -> Option<(String, &str)> {
    let rest = s.strip_prefix('{')?;
    let mut depth = 1;
    for (k, c) in rest.char_indices() {
        if c == '{' {
            depth += 1;
        }
        if c == '}' {
            depth -= 1;
            if depth == 0 {
                return Some((rest[..k].trim().to_string(), rest[k + 1..].trim_start()));
            }
        }
    }
    None
}

fn marks(s: &str) -> (usize, char, &str) {
    let first = s.chars().next().unwrap_or(' ');
    if !matches!(first, '*' | '+' | '-') {
        return (0, ' ', s);
    }
    if first == '-' && s.starts_with("->") {
        return (0, ' ', s);
    }
    let mut depth = 0;
    let mut rest = s;
    while let Some(next) = rest.strip_prefix(first) {
        if first == '-' && next.starts_with('>') {
            break;
        }
        depth += 1;
        rest = next.trim_start();
    }
    (depth, first, rest)
}

fn inline_logic(s: &str) -> bool {
    let mut rest = s;
    while let Some(a) = find_plain(rest, "{") {
        let Some(b) = rest[a..].find('}') else { return true };
        let inner = &rest[a + 1..a + b];
        if inner.is_empty() || !inner.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return true;
        }
        rest = &rest[a + b + 1..];
    }
    find_plain(s, "<>").is_some() || find_plain(s, "->->").is_some() || s.starts_with("<-")
}

impl Builder<'_> {
    fn fail(&mut self, at: usize, what: &str) {
        self.errors.push(format!("Line {at}: {what}"));
    }
    fn push(&mut self, node: Node) -> String {
        let id = node.id.clone();
        for name in self.gathers.drain(..) {
            self.labels.insert(name, id.clone());
        }
        self.graph.nodes.push(node);
        id
    }
    fn link(&mut self, loose: &mut Loose, to: &str) {
        for (id, port) in loose.drain(..) {
            if let Some(n) = self.graph.node_mut(&id) {
                n.set_port(&port, to);
            }
        }
    }

    fn speaker(&mut self, name: &str) -> String {
        // The ink written for a game names the speaker by id.
        if let Some(c) = self.d.characters.iter().find(|c| c.id == name || c.name.eq_ignore_ascii_case(name)) {
            return c.id.clone();
        }
        let c = Character::new(name, &self.d.next_colour());
        let id = c.id.clone();
        self.d.characters.push(c);
        id
    }

    fn speaker_is(&self, id: &str, name: &str) -> bool {
        self.d.characters.iter().any(|c| c.id == id && c.name.eq_ignore_ascii_case(name))
    }

    fn line_node(&mut self, raw: &str) -> Node {
        let (body, own) = split_tags(raw);
        let body = body.trim_end();
        let mut parts = std::mem::take(&mut self.tags_above);
        parts.extend(own);
        let mut n = Node::new(Ty::Line, 0.0, 0.0);
        let mut tags = vec![];
        let mut tagged = None;
        for t in parts {
            let (k, v) = match t.split_once(':') {
                Some((k, v)) => (k.trim().to_string(), Some(v.trim().to_string())),
                None => (t, None),
            };
            match (k.to_ascii_lowercase().as_str(), v) {
                ("speaker", Some(v)) => tagged = Some(unescape(&v)).filter(|v| !v.is_empty()),
                ("expression", Some(v)) => n.expression = v,
                ("side", Some(v)) => n.side = v,
                (_, Some(v)) => tags.push(format!("{k}={v}")),
                (_, None) => tags.push(k),
            }
        }
        let mut said = body;
        let named = find_plain(body, ": ").map(|k| (unescape(&body[..k]), &body[k + 2..])).filter(|(name, _)| reads_as_name(name));
        match (tagged, named) {
            // The tag says who speaks, so a colon in the text is only a colon, unless the name is said twice.
            (Some(who), named) => {
                n.speaker = self.speaker(&who);
                if let Some((_, text)) = named.filter(|(name, _)| self.speaker_is(&n.speaker, name)) {
                    said = text;
                }
            }
            (None, Some((name, text))) => {
                n.speaker = self.speaker(&name);
                said = text;
            }
            (None, None) => {}
        }
        n.text = if said == "…" { String::new() } else { unescape(said) };
        n.tags = tags.join(", ");
        if let Some(c) = self.d.characters.iter_mut().find(|c| c.id == n.speaker)
            && !c.portraits.iter().any(|p| p.name == n.expression)
        {
            c.portraits.push(Portrait { name: n.expression.clone(), tex: None });
        }
        n
    }

    fn divert(&mut self, target: &str, at: usize, port: (String, String)) {
        if target == "END" || target == "DONE" || target.is_empty() {
            if let Some(n) = self.graph.node_mut(&port.0) {
                n.set_port(&port.1, "");
            }
            return;
        }
        if target.contains('(') {
            self.fail(at, "diverts with arguments are not supported");
            return;
        }
        self.jumps.push((port.0, port.1, target.to_string(), at));
    }

    fn block(&mut self, depth: usize) -> (Option<String>, Loose, Option<(String, usize)>) {
        let mut entry: Option<String> = None;
        let mut loose: Loose = vec![];
        let mut direct: Option<(String, usize)> = None;
        let mut ended = false;
        while self.i < self.rows.len() {
            let row = self.rows[self.i].clone();
            let t = row.text.as_str();
            if t.starts_with('=') || t == "}" || t.starts_with("- else:") {
                break;
            }
            let (level, mark, rest) = marks(t);
            if level > 0 && (level < depth || (level == depth && depth > 0)) {
                break;
            }
            if mark == '-' && level > 0 {
                let rest = match gather_name(rest) {
                    Some((name, after)) => {
                        self.gathers.push(name.to_string());
                        after
                    }
                    None => rest,
                };
                if rest.is_empty() {
                    self.i += 1;
                } else {
                    self.rows[self.i].text = rest.to_string();
                }
                ended = false;
                continue;
            }
            let start: Option<String>;
            let mut open: Loose = vec![];
            if matches!(mark, '*' | '+') && level > 0 {
                let (node, ends) = self.choices(level);
                start = Some(node);
                open = ends;
            } else if let Some(target) = t.strip_prefix("->") {
                self.i += 1;
                // No node stands here for a gather's name to lead to: a divert to it is told as a mistake.
                self.gathers.clear();
                let target = target.trim();
                if entry.is_none() && loose.is_empty() && !ended {
                    direct = Some((target.to_string(), row.at));
                } else {
                    for port in std::mem::take(&mut loose) {
                        self.divert(target, row.at, port);
                    }
                }
                ended = true;
                continue;
            } else if let Some(code) = t.strip_prefix('~') {
                self.i += 1;
                match self.statement(code.trim(), row.at) {
                    Some((s, o)) => {
                        start = Some(s);
                        open = o;
                    }
                    None => continue,
                }
            } else if t.starts_with('{') && t.ends_with(':') {
                let (s, o) = self.condition();
                start = Some(s);
                open = o;
            } else if let Some(wait) = t.strip_prefix("#wait:") {
                self.i += 1;
                let mut n = Node::new(Ty::Wait, 0.0, 0.0);
                n.seconds = wait.trim().parse().unwrap_or(1.0);
                self.waits.push(n.seconds);
                let id = self.push(n);
                start = Some(id.clone());
                open = vec![(id, "next".into())];
            } else {
                self.i += 1;
                if only_tags(t) && self.rows.get(self.i).is_some_and(|next| is_said(&next.text)) {
                    self.tags_above.extend(split_tags(t).1);
                    continue;
                }
                if inline_logic(t) {
                    self.fail(row.at, "this inline ink (alternatives, glue, tunnels or logic inside a line) has no Story node");
                    continue;
                }
                let (words, divert) = match find_plain(t, "->") {
                    Some(k) => (t[..k].trim_end(), Some(t[k + 2..].trim())),
                    None => (t, None),
                };
                let n = self.line_node(words);
                let id = self.push(n);
                start = Some(id.clone());
                match divert {
                    Some(target) => self.divert(target, row.at, (id, "next".into())),
                    None => open = vec![(id, "next".into())],
                }
            }
            let Some(start) = start else { continue };
            if ended {
                self.fail(row.at, "this can never be reached: it comes after a divert");
            }
            if entry.is_none() {
                entry = Some(start.clone());
            }
            self.link(&mut loose, &start);
            ended = open.is_empty();
            loose = open;
        }
        (entry, loose, direct)
    }

    fn choices(&mut self, depth: usize) -> (String, Loose) {
        let mut choice = Node::new(Ty::Choice, 0.0, 0.0);
        choice.options.clear();
        let id = self.push(choice);
        let mut open: Loose = vec![];
        while self.i < self.rows.len() {
            let row = self.rows[self.i].clone();
            let (level, mark, mut rest) = marks(&row.text);
            if level != depth || !matches!(mark, '*' | '+') {
                break;
            }
            self.i += 1;
            self.gathers.clear();
            if rest.starts_with('(') {
                self.fail(row.at, "choice labels like (name) are not supported");
            }
            let mut conds = vec![];
            while let Some((c, after)) = take_braced(rest) {
                conds.push(c);
                rest = after;
            }
            let (words, divert) = match find_plain(rest, "->") {
                Some(k) => (rest[..k].trim(), Some(rest[k + 2..].trim().to_string())),
                None => (rest.trim(), None),
            };
            if words.is_empty() {
                if divert.as_deref().is_none_or(|d| d == "END" || d == "DONE") {
                    continue;
                }
                self.fail(row.at, "fallback choices (no text) are only supported as “+ -> END”");
                continue;
            }
            let (shown, echo) = match (find_plain(words, "["), find_plain(words, "]")) {
                (Some(a), Some(b)) if a < b => {
                    let (before, inside, after) = (&words[..a], &words[a + 1..b], &words[b + 1..]);
                    (
                        format!("{}{}", split_tags(before).0, split_tags(inside).0),
                        if split_tags(after).0.trim().is_empty() { String::new() } else { format!("{before}{after}").trim().to_string() },
                    )
                }
                _ => (split_tags(words).0.to_string(), words.to_string()),
            };
            if inline_logic(&shown) || inline_logic(&echo) {
                self.fail(row.at, "inline ink logic in a choice has no Story node");
            }
            let option = Opt {
                text: if shown.trim() == "…" { String::new() } else { unescape(shown.trim()) },
                cond: conds.iter().map(|c| if conds.len() > 1 { format!("({c})") } else { c.clone() }).collect::<Vec<_>>().join(" and "),
                once: mark == '*',
                next: String::new(),
            };
            let port = {
                let n = self.graph.node_mut(&id).expect("choice just added");
                n.options.push(option);
                (id.clone(), format!("o{}", n.options.len() - 1))
            };
            let echoed = (!echo.is_empty()).then(|| {
                let n = self.line_node(&echo);
                self.push(n)
            });
            let mut tail: Loose = vec![port];
            if let Some(e) = &echoed {
                self.link(&mut tail, e);
                tail = vec![(e.clone(), "next".into())];
            }
            if let Some(target) = divert {
                for p in tail.drain(..) {
                    self.divert(&target, row.at, p);
                }
                let (extra, _, _) = self.block(depth);
                if extra.is_some() {
                    self.fail(row.at, "text under a choice that already diverts can never be reached");
                }
                continue;
            }
            let (body, mut ends, direct) = self.block(depth);
            if let Some(body) = body {
                self.link(&mut tail, &body);
                open.append(&mut ends);
            } else if let Some((target, at)) = direct {
                for p in tail.drain(..) {
                    self.divert(&target, at, p);
                }
            } else {
                open.append(&mut tail);
            }
        }
        (id, open)
    }

    fn statement(&mut self, code: &str, at: usize) -> Option<(String, Loose)> {
        if let Some(rest) = code.strip_prefix("temp ")
            && let Some((name, value)) = rest.split_once('=')
            && let Some(max) =
                value.trim().strip_prefix("RANDOM(1,").and_then(|v| v.strip_suffix(')')).and_then(|v| v.trim().parse::<i64>().ok())
        {
            return self.random(name.trim(), max, at);
        }
        if code.starts_with("temp ") || code.starts_with("return") {
            self.fail(at, "temporary variables and functions are not supported");
            return None;
        }
        let mut n;
        if let Some(name) = code.strip_suffix("++").or_else(|| code.strip_suffix("--")) {
            n = Node::new(Ty::Set, 0.0, 0.0);
            n.variable = name.trim().into();
            n.op = if code.ends_with("++") { "+=".into() } else { "-=".into() };
            n.value = "1".into();
        } else if let Some((left, right)) =
            code.split_once("+=").map(|(a, b)| (a, ("+=", b))).or_else(|| code.split_once("-=").map(|(a, b)| (a, ("-=", b)))).or_else(
                || {
                    code.split_once('=')
                        .filter(|(a, b)| !b.starts_with('=') && a.trim().chars().all(|c| c.is_alphanumeric() || c == '_'))
                        .map(|(a, b)| (a, ("=", b)))
                },
            )
        {
            n = Node::new(Ty::Set, 0.0, 0.0);
            n.variable = left.trim().into();
            n.op = right.0.into();
            n.value = right.1.trim().into();
            for (sign, op) in [(" + ", "+="), (" - ", "-=")] {
                if n.op == "="
                    && let Some(v) = n.value.strip_prefix(&format!("{}{sign}", n.variable))
                {
                    n.value = v.to_string();
                    n.op = op.into();
                }
            }
        } else if let Some((name, args)) = code.strip_suffix(')').and_then(|c| c.split_once('(')) {
            n = Node::new(Ty::Call, 0.0, 0.0);
            n.func = name.trim().into();
            let mut depth = 0;
            let mut quoted = false;
            let mut cur = String::new();
            n.args = vec![];
            for c in args.chars() {
                match c {
                    '"' => quoted = !quoted,
                    '(' if !quoted => depth += 1,
                    ')' if !quoted => depth -= 1,
                    ',' if !quoted && depth == 0 => {
                        n.args.push(cur.trim().to_string());
                        cur.clear();
                        continue;
                    }
                    _ => {}
                }
                cur.push(c);
            }
            if !cur.trim().is_empty() {
                n.args.push(cur.trim().to_string());
            }
        } else {
            self.fail(at, "this ~ line is not an assignment or a function call");
            return None;
        }
        let id = self.push(n);
        Some((id.clone(), vec![(id, "next".into())]))
    }

    fn random(&mut self, name: &str, max: i64, at: usize) -> Option<(String, Loose)> {
        if self.rows.get(self.i).is_none_or(|r| r.text != "{") {
            self.fail(at, "a random roll must be followed by its { } branches");
            return None;
        }
        self.i += 1;
        let mut n = Node::new(Ty::Random, 0.0, 0.0);
        n.outs.clear();
        let id = self.push(n);
        let mut covered = 0;
        let mut open = vec![];
        while self.i < self.rows.len() {
            let row = self.rows[self.i].clone();
            self.i += 1;
            if row.text == "}" {
                return Some((id, open));
            }
            let upto = if row.text == "- else:" {
                Some(max)
            } else {
                row.text.strip_prefix(&format!("- {name} <=")).and_then(|r| r.trim_end_matches(':').trim().parse().ok())
            };
            let Some(upto) = upto else {
                self.fail(row.at, "unexpected line inside a random roll");
                continue;
            };
            let port = {
                let node = self.graph.node_mut(&id).expect("random just added");
                node.outs.push(Out { weight: (upto - covered).max(0) as f64, next: String::new() });
                (id.clone(), format!("r{}", node.outs.len() - 1))
            };
            covered = upto;
            self.branch(port, row.at, &mut open);
        }
        self.fail(at, "this { is never closed");
        Some((id, open))
    }

    fn branch(&mut self, port: (String, String), at: usize, open: &mut Loose) {
        let (body, mut ends, direct) = self.block(0);
        match (body, direct) {
            (Some(b), _) => {
                self.link(&mut vec![port], &b);
                open.append(&mut ends);
            }
            (None, Some((target, at))) => self.divert(&target, at, port),
            (None, None) => {
                let _ = at;
                open.push(port);
            }
        }
    }

    fn condition(&mut self) -> (String, Loose) {
        let head = self.rows[self.i].clone();
        self.i += 1;
        let mut n = Node::new(Ty::Condition, 0.0, 0.0);
        n.expr = head.text.trim_start_matches('{').trim_end_matches(':').trim().to_string();
        let id = self.push(n);
        let mut open = vec![];
        self.branch((id.clone(), "t".into()), head.at, &mut open);
        if self.rows.get(self.i).is_some_and(|r| r.text.starts_with("- else:")) {
            let rest = self.rows[self.i].text.trim_start_matches("- else:").trim().to_string();
            if rest.is_empty() {
                self.i += 1;
            } else {
                self.rows[self.i].text = rest;
            }
            self.branch((id.clone(), "f".into()), head.at, &mut open);
        } else {
            open.push((id.clone(), "f".into()));
        }
        if self.rows.get(self.i).is_some_and(|r| r.text == "}") {
            self.i += 1;
        } else {
            self.fail(head.at, "only “{ condition: … - else: … }” blocks are supported");
            while self.i < self.rows.len() && self.rows[self.i].text != "}" && !self.rows[self.i].text.starts_with('=') {
                self.i += 1;
            }
            self.i += 1;
        }
        (id, open)
    }
}

pub fn from_ink(source: &str, keep: &Dialogue) -> Result<Dialogue, Vec<String>> {
    let mut errors = vec![];
    let mut titles: HashMap<String, String> = HashMap::new();
    let mut knot = String::new();
    for line in source.lines().map(str::trim) {
        if line.starts_with("==") && !line.contains("function ") {
            knot = line.trim_matches(['=', ' ']).to_string();
        } else if let Some(name) = line.strip_prefix("// Conversation: ") {
            titles.insert(knot.clone(), name.to_string());
        }
    }
    let rows = strip_comments(source);
    let mut d = Dialogue { characters: keep.characters.clone(), graphs: vec![], functions: keep.functions.clone(), variables: vec![] };
    let mut first_target = None;
    let mut sections: Vec<(String, Vec<(Option<String>, Vec<Row>)>)> = vec![];
    let mut top: Vec<Row> = vec![];
    let mut skipping = false;
    for row in rows {
        let t = row.text.clone();
        if t.starts_with("==") {
            let name = t.trim_matches(['=', ' ']).to_string();
            skipping = name.starts_with("function ");
            if !skipping {
                sections.push((name, vec![(None, vec![])]));
            }
            continue;
        }
        if skipping {
            continue;
        }
        if let Some(name) = t.strip_prefix('=') {
            if let Some(s) = sections.last_mut() {
                s.1.push((Some(name.trim().to_string()), vec![]));
            } else {
                errors.push(format!("Line {}: a stitch needs a knot above it", row.at));
            }
            continue;
        }
        if let Some(rest) = t.strip_prefix("VAR ") {
            match rest.split_once('=') {
                Some((name, value)) => {
                    let v = value.trim();
                    let (ty, default) = if v == "true" || v == "false" {
                        ("bool", v.to_string())
                    } else if v.starts_with('"') {
                        ("string", unescape(v[1..].strip_suffix('"').unwrap_or(&v[1..])))
                    } else if v.parse::<i64>().is_ok() {
                        ("int", v.to_string())
                    } else if v.parse::<f64>().is_ok() {
                        ("float", v.to_string())
                    } else {
                        errors.push(format!("Line {}: the starting value of a VAR must be a number, text or true/false", row.at));
                        continue;
                    };
                    d.variables.push(Var { name: name.trim().into(), ty: ty.into(), default });
                }
                None => errors.push(format!("Line {}: VAR needs a starting value", row.at)),
            }
            continue;
        }
        if let Some(rest) = t.strip_prefix("EXTERNAL ") {
            if let Some((name, args)) = rest.trim_end_matches(')').split_once('(')
                && !d.functions.iter().any(|f| f.name == name.trim())
            {
                d.functions.push(Func {
                    name: name.trim().into(),
                    args: args.split(',').map(|a| a.trim().trim_start_matches("p_").to_string()).filter(|a| !a.is_empty()).collect(),
                    description: String::new(),
                });
            }
            continue;
        }
        if ["INCLUDE ", "LIST ", "CONST "].iter().any(|k| t.starts_with(k)) {
            errors.push(format!("Line {}: {} is not supported", row.at, t.split(' ').next().unwrap_or("")));
            continue;
        }
        match sections.last_mut() {
            Some(s) => s.1.last_mut().expect("every knot has a part").1.push(row),
            None => top.push(row),
        }
    }
    // Tags above the first divert are about the whole file (title, author): no line of the story has them.
    let said: Vec<&Row> = top.iter().filter(|r| !only_tags(&r.text)).collect();
    if let [only] = said[..]
        && let Some(target) = only.text.strip_prefix("->")
    {
        first_target = Some(target.trim().to_string());
    } else if !said.is_empty() {
        sections.insert(0, ("start".to_string(), vec![(None, top)]));
    }

    let mut knots: HashMap<String, (String, String)> = HashMap::new();
    let mut stitches: HashMap<String, String> = HashMap::new();
    let mut pending: Vec<(String, String, String, String, usize, String)> = vec![];
    for (name, parts) in sections {
        let title = titles.get(&name).cloned().unwrap_or_else(|| name.clone());
        let mut graph = Graph::new(&title);
        // Two conversations may have one name: each keeps its own, in order.
        if let Some(old) = keep.graphs.iter().find(|g| g.name == title && d.graphs.iter().all(|made| made.id != g.id)) {
            graph.id = old.id.clone();
            graph.groups = old.groups.clone();
        }
        let start = graph.start.clone();
        let gid = graph.id.clone();
        let mut b = Builder {
            d: &mut d,
            graph,
            rows: vec![],
            i: 0,
            labels: HashMap::new(),
            jumps: vec![],
            errors: &mut errors,
            waits: vec![],
            tags_above: vec![],
            gathers: vec![],
        };
        let mut flow: Loose = vec![(start.clone(), "next".into())];
        let mut first_direct = None;
        for (index, (stitch, rows)) in parts.into_iter().enumerate() {
            b.rows = rows;
            b.i = 0;
            b.gathers.clear();
            // A knot with nothing before its first stitch begins at that stitch.
            let begins = index == 0 || (index == 1 && first_direct.is_none() && !flow.is_empty());
            let (entry, _ends, direct) = b.block(0);
            if b.i < b.rows.len() {
                let at = b.rows[b.i].at;
                b.fail(at, "this line does not fit here");
            }
            if let (Some(label), Some(entry)) = (&stitch, &entry) {
                b.labels.insert(label.clone(), entry.clone());
            }
            if let (Some(label), None, Some((target, at))) = (&stitch, &entry, &direct) {
                b.fail(*at, &format!("stitch “{label}” only diverts to {target}; put some text in it"));
            }
            if begins {
                match entry {
                    Some(e) => b.link(&mut flow, &e),
                    None => first_direct = direct,
                }
            }
        }
        if let Some((target, at)) = first_direct {
            for port in std::mem::take(&mut flow) {
                b.divert(&target, at, port);
            }
        }
        let graph = b.graph;
        let labels = b.labels;
        for (node, port, target, at) in b.jumps {
            pending.push((gid.clone(), node, port, target, at, name.clone()));
        }
        knots.insert(name.clone(), (gid.clone(), start));
        for (label, id) in labels {
            stitches.insert(format!("{name}.{label}"), id);
        }
        d.graphs.push(graph);
    }

    for (gid, node, port, target, at, knot) in pending {
        let found: Option<(String, String)> = if let Some(id) = stitches.get(&format!("{knot}.{target}")) {
            Some((gid.clone(), id.clone()))
        } else if let Some(id) = stitches.get(&target) {
            let k = target.split('.').next().unwrap_or("");
            knots.get(k).map(|x| (x.0.clone(), id.clone()))
        } else {
            knots.get(&target).map(|(g, s)| (g.clone(), s.clone()))
        };
        let Some((to_graph, to_node)) = found else {
            errors.push(format!("Line {at}: there is nothing called “{target}”"));
            continue;
        };
        let Some(g) = d.graphs.iter().position(|g| g.id == gid) else { continue };
        let is_start = knots.values().any(|k| k.0 == to_graph && k.1 == to_node);
        if to_graph == gid {
            let to = if is_start {
                d.graphs[g].node(&to_node).map(|n| n.next.clone()).filter(|n| !n.is_empty()).unwrap_or(to_node)
            } else {
                to_node
            };
            if let Some(n) = d.graphs[g].node_mut(&node) {
                n.set_port(&port, &to);
            }
        } else {
            let wanted = if is_start { String::new() } else { to_node };
            let existing =
                d.graphs[g].nodes.iter().find(|n| n.ty == Ty::Jump && n.graph == to_graph && n.node == wanted).map(|n| n.id.clone());
            let jump = existing.unwrap_or_else(|| {
                let mut j = Node::new(Ty::Jump, 0.0, 0.0);
                j.graph = to_graph.clone();
                j.node = wanted;
                let id = j.id.clone();
                d.graphs[g].nodes.push(j);
                id
            });
            if let Some(n) = d.graphs[g].node_mut(&node) {
                n.set_port(&port, &jump);
            }
        }
    }
    if let Some(target) = first_target
        && let Some(k) = knots.get(&target)
        && let Some(at) = d.graphs.iter().position(|g| g.id == k.0)
    {
        let g = d.graphs.remove(at);
        d.graphs.insert(0, g);
    }
    if d.graphs.is_empty() && errors.is_empty() {
        errors.push("There is no ink here to read".into());
    }
    if errors.is_empty() {
        Ok(d)
    } else {
        errors.truncate(30);
        Err(errors)
    }
}

fn likeness(n: &Node) -> String {
    format!(
        "{:?}|{}|{}|{}|{}|{}",
        n.ty,
        n.text,
        n.expr,
        n.variable,
        n.value,
        n.options.iter().map(|o| o.text.as_str()).collect::<Vec<_>>().join("/")
    )
}

pub fn keep_places(new: &mut Graph, old: &Graph) -> bool {
    let mut free: Vec<&Node> = old.nodes.iter().collect();
    let mut all = true;
    let mut renamed: HashMap<String, String> = HashMap::new();
    for n in &mut new.nodes {
        match free.iter().position(|o| likeness(o) == likeness(n)) {
            Some(k) => {
                let o = free.remove(k);
                n.x = o.x;
                n.y = o.y;
                renamed.insert(o.id.clone(), n.id.clone());
            }
            None => all = false,
        }
    }
    for group in &mut new.groups {
        group.members = group.members.iter().filter_map(|m| renamed.get(m).cloned()).collect();
    }
    new.groups.retain(|g| !g.members.is_empty());
    all
}
