use super::expr::{self, V, Vars};
use super::model::*;

pub fn interpolate(text: &str, vars: &Vars) -> String {
    let c: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < c.len() {
        if c[i] == '{' && c.get(i + 1).is_some_and(|d| d.is_ascii_alphabetic() || *d == '_') {
            let mut j = i + 1;
            while j < c.len() && (c[j].is_ascii_alphanumeric() || c[j] == '_') {
                j += 1;
            }
            if c.get(j) == Some(&'}') {
                let k: String = c[i + 1..j].iter().collect();
                if let Some(v) = vars.get(&k) {
                    out.push_str(&v.display());
                }
                i = j + 1;
                continue;
            }
        }
        out.push(c[i]);
        i += 1;
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub enum TagVal {
    Flag,
    Val(String),
}
fn scan_tags(c: &[char]) -> Vec<(usize, usize, bool, String, Option<String>)> {
    let mut out = vec![];
    let mut i = 0;
    while i < c.len() {
        if c[i] == '[' {
            let mut j = i + 1;
            let close = c.get(j) == Some(&'/');
            if close {
                j += 1;
            }
            if c.get(j).is_some_and(|d| d.is_ascii_alphabetic() || *d == '_') {
                let s = j;
                while j < c.len() && (c[j].is_ascii_alphanumeric() || c[j] == '_') {
                    j += 1;
                }
                let name: String = c[s..j].iter().collect();
                if c.get(j) == Some(&']') {
                    out.push((i, j + 1, close, name, None));
                    i = j + 1;
                    continue;
                }
                if c.get(j) == Some(&'=') {
                    let vs = j + 1;
                    let mut k = vs;
                    while k < c.len() && c[k] != ']' {
                        k += 1;
                    }
                    if k < c.len() {
                        out.push((i, k + 1, close, name, Some(c[vs..k].iter().collect())));
                        i = k + 1;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }
    out
}
pub fn parse_tags(text: &str, extra: &str) -> (String, Vec<(String, TagVal)>) {
    let mut tags: Vec<(String, TagVal)> = vec![];
    let put = |tags: &mut Vec<(String, TagVal)>, k: String, v: TagVal| {
        if let Some(e) = tags.iter_mut().find(|(n, _)| *n == k) {
            e.1 = v;
        } else {
            tags.push((k, v));
        }
    };
    for part in extra.split(',') {
        let mut kv = part.splitn(2, '=');
        let k = kv.next().unwrap_or("").trim().to_string();
        if k.is_empty() {
            continue;
        }
        let v = kv.next().map(|s| s.trim().to_string());
        put(&mut tags, k, v.map(TagVal::Val).unwrap_or(TagVal::Flag));
    }
    let c: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut at = 0;
    for (s, e, close, name, val) in scan_tags(&c) {
        if !close {
            put(
                &mut tags,
                name.clone(),
                match val {
                    Some(v) if !v.is_empty() => TagVal::Val(v),
                    _ => TagVal::Flag,
                },
            );
        }
        if !BBCODE.contains(&name.as_str()) {
            out.extend(&c[at..s]);
            at = e;
        }
    }
    out.extend(&c[at..]);
    (out, tags)
}

pub fn tokens(text: &str) -> Vec<String> {
    let c: Vec<char> = text.chars().collect();
    let mut out = vec![];
    let mut i = 0;
    while i < c.len() {
        if c[i] == '[' {
            if let Some(k) = c[i..].iter().position(|x| *x == ']') {
                out.push(c[i..=i + k].iter().collect());
                i += k + 1;
                continue;
            }
        }
        out.push(c[i].to_string());
        i += 1;
    }
    out
}
fn is_tag_tok(t: &str) -> bool {
    t.len() >= 2 && t.starts_with('[') && t.ends_with(']')
}
pub fn visible_len(text: &str) -> usize {
    tokens(text).iter().filter(|t| !is_tag_tok(t)).count()
}
pub fn type_prefix(text: &str, shown: usize) -> String {
    let (mut out, mut vis) = (String::new(), 0);
    for t in tokens(text) {
        out.push_str(&t);
        if !is_tag_tok(&t) {
            vis += 1;
            if vis >= shown {
                break;
            }
        }
    }
    out
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub color: Option<String>,
}
pub fn spans(text: &str) -> Vec<Span> {
    let c: Vec<char> = text.chars().collect();
    let mut out: Vec<Span> = vec![];
    let mut at = 0;
    let (mut b, mut i, mut u, mut s) = (0i32, 0i32, 0i32, 0i32);
    let mut colors: Vec<String> = vec![];
    let mut push = |txt: String, b: i32, i: i32, u: i32, s: i32, colors: &Vec<String>| {
        if !txt.is_empty() {
            out.push(Span { text: txt, bold: b > 0, italic: i > 0, underline: u > 0, strike: s > 0, color: colors.last().cloned() });
        }
    };
    for (st, en, close, name, val) in scan_tags(&c) {
        push(c[at..st].iter().collect(), b, i, u, s, &colors);
        at = en;
        let d = if close { -1 } else { 1 };
        match name.as_str() {
            "b" => b = (b + d).max(0),
            "i" => i = (i + d).max(0),
            "u" => u = (u + d).max(0),
            "s" => s = (s + d).max(0),
            "color" => {
                if close {
                    colors.pop();
                } else {
                    colors.push(val.unwrap_or_default());
                }
            }
            _ => {}
        }
    }
    push(c[at..].iter().collect(), b, i, u, s, &colors);
    out
}
/// What the player reads of `text`: its words without the marks.
pub fn plain(text: &str) -> String {
    spans(text).into_iter().map(|s| s.text).collect()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Idle,
    Line,
    Choice,
    Wait,
}
#[derive(Clone, Debug)]
pub enum Event {
    Started,
    Line {
        speaker: Option<Character>,
        expression: String,
        text: String,
        tags: Vec<(String, TagVal)>,
    },
    #[cfg_attr(not(test), allow(dead_code))]
    Choices(Vec<String>),
    Call(String, #[allow(dead_code)] Vec<V>),
    Wait(#[allow(dead_code)] f64),
    Vars,
    Finished,
}
#[derive(Clone)]
pub struct Runner {
    pub taken: std::collections::HashSet<String>,
    pub vars: Vars,
    pub state: State,
    pub graph: String,
    pub node: String,
    visible: Vec<usize>,
    pub events: Vec<Event>,
    pub log: Vec<String>,
    rng: u64,
}
fn splitmix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}
impl Runner {
    pub fn new(d: &Dialogue, seed: u64) -> Runner {
        let mut r = Runner {
            taken: Default::default(),
            vars: Vars::default(),
            state: State::Idle,
            graph: String::new(),
            node: String::new(),
            visible: vec![],
            events: vec![],
            log: vec![],
            rng: splitmix(seed) | 1,
        };
        r.reset(d);
        r
    }
    fn rand(&mut self) -> f64 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn reset(&mut self, d: &Dialogue) {
        self.taken.clear();
        self.vars.clear();
        for v in &d.variables {
            self.vars.set(&v.name, v.default_value());
        }
        self.state = State::Idle;
        self.graph.clear();
        self.node.clear();
        self.log.push("Variables are what they start as".into());
        self.events.push(Event::Vars);
    }
    fn ev(&mut self, e: &str) -> Option<V> {
        match expr::eval(e, &self.vars) {
            Ok(v) => Some(v),
            Err(m) => {
                self.log.push(format!("! expression \"{e}\": {m}"));
                None
            }
        }
    }
    pub fn start(&mut self, d: &Dialogue, key: &str, node: &str) {
        let Some(g) = d.graph(key) else {
            self.log.push(format!("! unknown conversation {key}"));
            return;
        };
        self.graph = g.id.clone();
        self.node = if node.is_empty() { g.start.clone() } else { node.to_string() };
        self.events.push(Event::Started);
        self.run(d);
    }
    pub fn advance(&mut self, d: &Dialogue) {
        if self.state != State::Line && self.state != State::Wait {
            return;
        }
        let next = d.graph(&self.graph).and_then(|g| g.node(&self.node)).map(|n| n.next.clone()).unwrap_or_default();
        self.node = next;
        self.run(d);
    }
    pub fn choose(&mut self, d: &Dialogue, i: usize) {
        if self.state != State::Choice {
            return;
        }
        let Some(&oi) = self.visible.get(i) else { return };
        let option = d.graph(&self.graph).and_then(|g| g.node(&self.node)).and_then(|n| n.options.get(oi)).cloned().unwrap_or_default();
        if option.once {
            self.taken.insert(format!("{}#{oi}", self.node));
        }
        self.node = option.next;
        self.run(d);
    }
    pub fn choice_follows(&self, d: &Dialogue) -> bool {
        self.state == State::Line
            && d.graph(&self.graph).and_then(|g| g.node(&self.node).and_then(|n| g.node(&n.next))).is_some_and(|n| n.ty == Ty::Choice)
    }
    pub fn finish(&mut self) {
        self.state = State::Idle;
        self.events.push(Event::Finished);
        self.log.push("The end".into());
    }
    fn coerce(&self, d: &Dialogue, name: &str, v: V) -> V {
        let Some(var) = d.variables.iter().find(|x| x.name == name) else { return v };
        match (var.ty.as_str(), &v) {
            ("int", V::Float(f)) => V::Int(*f as i64),
            ("int", V::Bool(b)) => V::Int(*b as i64),
            ("int", V::Null) => V::Int(0),
            ("float", V::Int(i)) => V::Float(*i as f64),
            ("float", V::Null) => V::Float(0.0),
            ("bool", o) => V::Bool(o.truthy()),
            ("string", V::Null) => V::Str(String::new()),
            ("string", o) if !matches!(o, V::Str(_)) => V::Str(o.display()),
            _ => v,
        }
    }
    fn run(&mut self, d: &Dialogue) {
        for _ in 0..10000 {
            let Some(g) = d.graph(&self.graph) else { return self.finish() };
            let Some(n) = g.node(&self.node) else { return self.finish() };
            match n.ty {
                Ty::Start => self.node = n.next.clone(),
                Ty::Comment => {
                    self.node.clear();
                }
                Ty::Line => {
                    let ch = d.character(&n.speaker).cloned();
                    let (text, mut tags) = parse_tags(&interpolate(&n.text, &self.vars), &n.tags);
                    let side = TagVal::Val(if n.side.is_empty() { "left".into() } else { n.side.clone() });
                    if let Some(e) = tags.iter_mut().find(|(k, _)| k == "side") {
                        e.1 = side;
                    } else {
                        tags.push(("side".into(), side));
                    }
                    self.state = State::Line;
                    self.events.push(Event::Line {
                        speaker: ch,
                        expression: if n.expression.is_empty() { "neutral".into() } else { n.expression.clone() },
                        text,
                        tags,
                    });
                    return;
                }
                Ty::Choice => {
                    let mut vis = vec![];
                    let opts = n.options.clone();
                    for (i, o) in opts.iter().enumerate() {
                        if o.once && self.taken.contains(&format!("{}#{i}", n.id)) {
                            continue;
                        }
                        if o.cond.trim().is_empty() || self.ev(&o.cond).is_some_and(|v| v.truthy()) {
                            vis.push(i);
                        }
                    }
                    self.visible = vis;
                    self.state = State::Choice;
                    if self.visible.is_empty() {
                        self.log.push("(choice had no visible options)".into());
                        return self.finish();
                    }
                    let shown = self.visible.iter().map(|&i| interpolate(&opts[i].text, &self.vars)).collect();
                    self.events.push(Event::Choices(shown));
                    return;
                }
                Ty::Condition => {
                    let t = self.ev(&n.expr).is_some_and(|v| v.truthy());
                    self.node = if t { n.t.clone() } else { n.f.clone() };
                }
                // Not filled in yet: the ink of the game skips these too.
                Ty::Set if n.variable.is_empty() => self.node = n.next.clone(),
                Ty::Call if n.func.is_empty() => self.node = n.next.clone(),
                Ty::Set => {
                    let val = self.ev(&n.value).unwrap_or(V::Null);
                    let cur = self.vars.get(&n.variable).cloned().unwrap_or(V::Int(0));
                    let res = match n.op.as_str() {
                        "+=" => expr::add(&cur, &val),
                        "-=" => expr::sub(&cur, &val),
                        _ => Ok(val.clone()),
                    };
                    match res {
                        Ok(r) => {
                            let r = self.coerce(d, &n.variable, r);
                            self.log.push(format!("{} {} {}  ->  {}", n.variable, n.op, val.json(), r.json()));
                            self.vars.set(&n.variable, r);
                        }
                        Err(e) => self.log.push(format!("! set {}: {e}", n.variable)),
                    }
                    self.events.push(Event::Vars);
                    self.node = n.next.clone();
                }
                Ty::Call => {
                    let args: Vec<V> = n.args.iter().map(|a| self.ev(a).unwrap_or(V::Null)).collect();
                    self.log.push(format!("f {}({})", n.func, args.iter().map(|a| a.json()).collect::<Vec<_>>().join(", ")));
                    self.events.push(Event::Call(n.func.clone(), args));
                    self.node = n.next.clone();
                }
                Ty::Jump => {
                    let Some(t) = d.graph(&n.graph) else {
                        self.log.push("! jump target missing".into());
                        return self.finish();
                    };
                    self.log.push(format!("-> {}", t.name));
                    self.graph = t.id.clone();
                    self.node = if n.node.is_empty() { t.start.clone() } else { n.node.clone() };
                }
                Ty::Random => {
                    let w = |o: &Out| o.weight.max(0.0);
                    let tot: f64 = n.outs.iter().map(w).sum();
                    let mut r = self.rand() * tot;
                    let mut pick = n.outs.first();
                    for o in &n.outs {
                        r -= w(o);
                        if r <= 0.0 {
                            pick = Some(o);
                            break;
                        }
                    }
                    self.node = pick.map(|o| o.next.clone()).unwrap_or_default();
                }
                Ty::Wait => {
                    self.state = State::Wait;
                    self.events.push(Event::Wait(n.seconds.max(0.0)));
                    return;
                }
                Ty::End => return self.finish(),
            }
        }
        self.log.push("! stopped: too many steps (loop without a line?)".into());
        self.finish();
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/story/tabs/dialogue/runner/tests.rs"]
mod tests;
