use super::expr::{self, Vars, V};
use super::model::*;

pub fn interpolate(text: &str, vars: &Vars) -> String {
    let c: Vec<char> = text.chars().collect(); let mut out = String::new(); let mut i = 0;
    while i < c.len() {
        if c[i] == '{' && c.get(i + 1).is_some_and(|d| d.is_ascii_alphabetic() || *d == '_') {
            let mut j = i + 1; while j < c.len() && (c[j].is_ascii_alphanumeric() || c[j] == '_') { j += 1; }
            if c.get(j) == Some(&'}') { let k: String = c[i + 1..j].iter().collect(); if let Some(v) = vars.get(&k) { out.push_str(&v.display()); } i = j + 1; continue; }
        }
        out.push(c[i]); i += 1;
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub enum TagVal { Flag, Val(String) }
fn scan_tags(c: &[char]) -> Vec<(usize, usize, bool, String, Option<String>)> {
    let mut out = vec![]; let mut i = 0;
    while i < c.len() {
        if c[i] == '[' {
            let mut j = i + 1; let close = c.get(j) == Some(&'/'); if close { j += 1; }
            if c.get(j).is_some_and(|d| d.is_ascii_alphabetic() || *d == '_') {
                let s = j; while j < c.len() && (c[j].is_ascii_alphanumeric() || c[j] == '_') { j += 1; }
                let name: String = c[s..j].iter().collect();
                if c.get(j) == Some(&']') { out.push((i, j + 1, close, name, None)); i = j + 1; continue; }
                if c.get(j) == Some(&'=') { let vs = j + 1; let mut k = vs; while k < c.len() && c[k] != ']' { k += 1; } if k < c.len() { out.push((i, k + 1, close, name, Some(c[vs..k].iter().collect()))); i = k + 1; continue; } }
            }
        }
        i += 1;
    }
    out
}
pub fn parse_tags(text: &str, extra: &str) -> (String, Vec<(String, TagVal)>) {
    let mut tags: Vec<(String, TagVal)> = vec![];
    let put = |tags: &mut Vec<(String, TagVal)>, k: String, v: TagVal| { if let Some(e) = tags.iter_mut().find(|(n, _)| *n == k) { e.1 = v; } else { tags.push((k, v)); } };
    for part in extra.split(',') { let mut kv = part.splitn(2, '='); let k = kv.next().unwrap_or("").trim().to_string(); if k.is_empty() { continue; } let v = kv.next().map(|s| s.trim().to_string()); put(&mut tags, k, v.map(TagVal::Val).unwrap_or(TagVal::Flag)); }
    let c: Vec<char> = text.chars().collect(); let mut out = String::new(); let mut at = 0;
    for (s, e, close, name, val) in scan_tags(&c) {
        if !close { put(&mut tags, name.clone(), match val { Some(v) if !v.is_empty() => TagVal::Val(v), _ => TagVal::Flag }); }
        if !BBCODE.contains(&name.as_str()) { out.extend(&c[at..s]); at = e; }
    }
    out.extend(&c[at..]); (out, tags)
}

pub fn tokens(text: &str) -> Vec<String> {
    let c: Vec<char> = text.chars().collect(); let mut out = vec![]; let mut i = 0;
    while i < c.len() {
        if c[i] == '[' { if let Some(k) = c[i..].iter().position(|x| *x == ']') { out.push(c[i..=i + k].iter().collect()); i += k + 1; continue; } }
        out.push(c[i].to_string()); i += 1;
    }
    out
}
fn is_tag_tok(t: &str) -> bool { t.len() >= 2 && t.starts_with('[') && t.ends_with(']') }
pub fn visible_len(text: &str) -> usize { tokens(text).iter().filter(|t| !is_tag_tok(t)).count() }
pub fn type_prefix(text: &str, shown: usize) -> String {
    let (mut out, mut vis) = (String::new(), 0);
    for t in tokens(text) { out.push_str(&t); if !is_tag_tok(&t) { vis += 1; if vis >= shown { break; } } }
    out
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Span { pub text: String, pub bold: bool, pub italic: bool, pub underline: bool, pub strike: bool, pub color: Option<String> }
pub fn spans(text: &str) -> Vec<Span> {
    let c: Vec<char> = text.chars().collect(); let mut out: Vec<Span> = vec![]; let mut at = 0;
    let (mut b, mut i, mut u, mut s) = (0i32, 0i32, 0i32, 0i32); let mut colors: Vec<String> = vec![];
    let mut push = |txt: String, b: i32, i: i32, u: i32, s: i32, colors: &Vec<String>| { if !txt.is_empty() { out.push(Span { text: txt, bold: b > 0, italic: i > 0, underline: u > 0, strike: s > 0, color: colors.last().cloned() }); } };
    for (st, en, close, name, val) in scan_tags(&c) {
        push(c[at..st].iter().collect(), b, i, u, s, &colors); at = en;
        let d = if close { -1 } else { 1 };
        match name.as_str() { "b" => b = (b + d).max(0), "i" => i = (i + d).max(0), "u" => u = (u + d).max(0), "s" => s = (s + d).max(0), "color" => { if close { colors.pop(); } else { colors.push(val.unwrap_or_default()); } } _ => {} }
    }
    push(c[at..].iter().collect(), b, i, u, s, &colors); out
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State { Idle, Line, Choice, Wait }
#[derive(Clone, Debug)]
pub enum Event {
    Started,
    Line { speaker: Option<Character>, expression: String, text: String, tags: Vec<(String, TagVal)> },
    #[cfg_attr(not(test), allow(dead_code))] Choices(Vec<String>), Call(String, #[allow(dead_code)] Vec<V>), Wait(#[allow(dead_code)] f64), Vars, Finished,
}
#[derive(Clone)]
pub struct Runner {
    pub taken: std::collections::HashSet<String>,
    pub vars: Vars, pub state: State, pub graph: String, pub node: String,
    visible: Vec<usize>, pub events: Vec<Event>, pub log: Vec<String>, rng: u64,
}
fn splitmix(mut z: u64) -> u64 { z = z.wrapping_add(0x9E37_79B9_7F4A_7C15); z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9); z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB); z ^ (z >> 31) }
impl Runner {
    pub fn new(d: &Dialogue, seed: u64) -> Runner { let mut r = Runner { taken: Default::default(), vars: Vars::default(), state: State::Idle, graph: String::new(), node: String::new(), visible: vec![], events: vec![], log: vec![], rng: splitmix(seed) | 1 }; r.reset(d); r }
    fn rand(&mut self) -> f64 { self.rng ^= self.rng << 13; self.rng ^= self.rng >> 7; self.rng ^= self.rng << 17; (self.rng >> 11) as f64 / (1u64 << 53) as f64 }
    pub fn reset(&mut self, d: &Dialogue) {
        self.taken.clear(); self.vars.clear(); for v in &d.variables { self.vars.set(&v.name, v.default_value()); }
        self.state = State::Idle; self.graph.clear(); self.node.clear(); self.log.push("- reset -".into()); self.events.push(Event::Vars);
    }
    fn ev(&mut self, e: &str) -> Option<V> { match expr::eval(e, &self.vars) { Ok(v) => Some(v), Err(m) => { self.log.push(format!("! expression \"{e}\": {m}")); None } } }
    pub fn start(&mut self, d: &Dialogue, key: &str, node: &str) {
        let Some(g) = d.graph(key) else { self.log.push(format!("! unknown conversation {key}")); return };
        self.graph = g.id.clone(); self.node = if node.is_empty() { g.start.clone() } else { node.to_string() }; self.events.push(Event::Started); self.run(d);
    }
    pub fn advance(&mut self, d: &Dialogue) {
        if self.state != State::Line && self.state != State::Wait { return; }
        let next = d.graph(&self.graph).and_then(|g| g.node(&self.node)).map(|n| n.next.clone()).unwrap_or_default(); self.node = next; self.run(d);
    }
    pub fn choose(&mut self, d: &Dialogue, i: usize) {
        if self.state != State::Choice { return; }
        let Some(&oi) = self.visible.get(i) else { return };
        let option = d.graph(&self.graph).and_then(|g| g.node(&self.node)).and_then(|n| n.options.get(oi)).cloned().unwrap_or_default(); if option.once { self.taken.insert(format!("{}#{oi}", self.node)); } self.node = option.next; self.run(d);
    }
    pub fn choice_follows(&self, d: &Dialogue) -> bool { self.state == State::Line && d.graph(&self.graph).and_then(|g| g.node(&self.node).and_then(|n| g.node(&n.next))).is_some_and(|n| n.ty == Ty::Choice) }
    pub fn finish(&mut self) { self.state = State::Idle; self.events.push(Event::Finished); self.log.push("- end -".into()); }
    fn coerce(&self, d: &Dialogue, name: &str, v: V) -> V {
        let Some(var) = d.variables.iter().find(|x| x.name == name) else { return v };
        match (var.ty.as_str(), &v) {
            ("int", V::Float(f)) => V::Int(*f as i64), ("int", V::Bool(b)) => V::Int(*b as i64), ("int", V::Null) => V::Int(0),
            ("float", V::Int(i)) => V::Float(*i as f64), ("float", V::Null) => V::Float(0.0),
            ("bool", o) => V::Bool(o.truthy()), ("string", V::Null) => V::Str(String::new()), ("string", o) if !matches!(o, V::Str(_)) => V::Str(o.display()),
            _ => v,
        }
    }
    fn run(&mut self, d: &Dialogue) {
        for _ in 0..10000 {
            let Some(g) = d.graph(&self.graph) else { return self.finish() };
            let Some(n) = g.node(&self.node) else { return self.finish() };
            match n.ty {
                Ty::Start => self.node = n.next.clone(),
                Ty::Comment => { self.node.clear(); }
                Ty::Line => {
                    let ch = d.character(&n.speaker).cloned(); let (text, mut tags) = parse_tags(&interpolate(&n.text, &self.vars), &n.tags);
                    let side = TagVal::Val(if n.side.is_empty() { "left".into() } else { n.side.clone() });
                    if let Some(e) = tags.iter_mut().find(|(k, _)| k == "side") { e.1 = side; } else { tags.push(("side".into(), side)); }
                    self.state = State::Line; self.events.push(Event::Line { speaker: ch, expression: if n.expression.is_empty() { "neutral".into() } else { n.expression.clone() }, text, tags }); return;
                }
                Ty::Choice => {
                    let mut vis = vec![]; let opts = n.options.clone();
                    for (i, o) in opts.iter().enumerate() { if o.once && self.taken.contains(&format!("{}#{i}", n.id)) { continue; } if o.cond.is_empty() || self.ev(&o.cond).is_some_and(|v| v.truthy()) { vis.push(i); } }
                    self.visible = vis; self.state = State::Choice;
                    if self.visible.is_empty() { self.log.push("(choice had no visible options)".into()); return self.finish(); }
                    let shown = self.visible.iter().map(|&i| interpolate(&opts[i].text, &self.vars)).collect(); self.events.push(Event::Choices(shown)); return;
                }
                Ty::Condition => { let t = self.ev(&n.expr).is_some_and(|v| v.truthy()); self.node = if t { n.t.clone() } else { n.f.clone() }; }
                Ty::Set => {
                    let val = self.ev(&n.value).unwrap_or(V::Null); let cur = self.vars.get(&n.variable).cloned().unwrap_or(V::Int(0));
                    let res = match n.op.as_str() { "+=" => expr::add(&cur, &val), "-=" => expr::sub(&cur, &val), _ => Ok(val.clone()) };
                    match res { Ok(r) => { let r = self.coerce(d, &n.variable, r); self.log.push(format!("{} {} {}  ->  {}", n.variable, n.op, val.json(), r.json())); self.vars.set(&n.variable, r); } Err(e) => self.log.push(format!("! set {}: {e}", n.variable)) }
                    self.events.push(Event::Vars); self.node = n.next.clone();
                }
                Ty::Call => {
                    let args: Vec<V> = n.args.iter().map(|a| self.ev(a).unwrap_or(V::Null)).collect();
                    self.log.push(format!("f {}({})", n.func, args.iter().map(|a| a.json()).collect::<Vec<_>>().join(", "))); self.events.push(Event::Call(n.func.clone(), args)); self.node = n.next.clone();
                }
                Ty::Jump => {
                    let Some(t) = d.graph(&n.graph) else { self.log.push("! jump target missing".into()); return self.finish() };
                    self.log.push(format!("-> {}", t.name)); self.graph = t.id.clone(); self.node = if n.node.is_empty() { t.start.clone() } else { n.node.clone() };
                }
                Ty::Random => {
                    let w = |o: &Out| o.weight.max(0.0); let tot: f64 = n.outs.iter().map(w).sum(); let mut r = self.rand() * tot; let mut pick = n.outs.first();
                    for o in &n.outs { r -= w(o); if r <= 0.0 { pick = Some(o); break; } }
                    self.node = pick.map(|o| o.next.clone()).unwrap_or_default();
                }
                Ty::Wait => { self.state = State::Wait; self.events.push(Event::Wait(n.seconds.max(0.0))); return; }
                Ty::End => return self.finish(),
            }
        }
        self.log.push("! stopped: too many steps (loop without a line?)".into()); self.finish();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Dialogue { let mut d = Dialogue::default(); let mut n = 0; make_sample(&mut d, &mut |_, _| { n += 1; n }); d }
    fn line_text(r: &mut Runner) -> String { let mut t = String::new(); for e in r.events.drain(..) { if let Event::Line { text, .. } = e { t = text; } } t }
    #[test] fn once_only_options_disappear_after_being_picked() {
        let mut d = Dialogue::default(); let mut g = Graph::new("g"); let mut line = Node::new(Ty::Line, 0.0, 0.0); line.text = "Well?".into(); let mut c = Node::new(Ty::Choice, 0.0, 0.0);
        c.options[0].once = true; c.options[0].next = line.id.clone(); c.options[1].next = line.id.clone(); line.next = c.id.clone(); g.nodes[0].next = line.id.clone(); g.nodes.push(line); g.nodes.push(c); d.graphs.push(g);
        let mut r = Runner::new(&d, 3); r.start(&d, "g", ""); assert!(r.choice_follows(&d)); r.advance(&d);
        let shown = |r: &mut Runner| r.events.drain(..).rev().find_map(|e| if let Event::Choices(c) = e { Some(c) } else { None }).unwrap();
        assert_eq!(shown(&mut r), ["Option 1", "Option 2"]); r.choose(&d, 0); r.advance(&d); assert_eq!(shown(&mut r), ["Option 2"]); r.choose(&d, 0); r.advance(&d); assert_eq!(shown(&mut r), ["Option 2"]);
        r.reset(&d); r.start(&d, "g", ""); r.advance(&d); assert_eq!(shown(&mut r).len(), 2);
    }
    #[test] fn interpolation() { let v = Vars(vec![("gold".into(), V::Int(7)), ("f".into(), V::Float(2.0))]); assert_eq!(interpolate("You have {gold} gold, {f}{nope}!", &v), "You have 7 gold, 2.0!"); assert_eq!(interpolate("{ gold } {1x}", &v), "{ gold } {1x}"); }
    #[test] fn tags() {
        let (t, tags) = parse_tags("Hi [b]there[/b] [mood=sad]friend[shake]", "x=1, flag"); assert_eq!(t, "Hi [b]there[/b] friend[shake]");
        assert!(tags.contains(&("mood".into(), TagVal::Val("sad".into())))); assert!(tags.contains(&("x".into(), TagVal::Val("1".into())))); assert!(tags.contains(&("flag".into(), TagVal::Flag))); assert!(tags.contains(&("b".into(), TagVal::Flag)));
        assert_eq!(parse_tags("a [ b] [1x] [x", "").0, "a [ b] [1x] [x");
    }
    #[test] fn typewriter() {
        let s = "[b]Hi[/b] you"; assert_eq!(visible_len(s), 6); assert_eq!(type_prefix(s, 1), "[b]H"); assert_eq!(type_prefix(s, 2), "[b]Hi"); assert_eq!(type_prefix(s, 3), "[b]Hi[/b] "); assert_eq!(type_prefix(s, 99), s);
        assert_eq!(tokens("a[b"), vec!["a", "[", "b"]);
    }
    #[test] fn bbcode_spans() {
        let sp = spans("a[b]b[i]c[/i][/b][color=red]d[/color][wave]e"); assert_eq!(sp.len(), 5);
        assert!(!sp[0].bold && sp[1].bold && !sp[1].italic && sp[2].bold && sp[2].italic && sp[3].color.as_deref() == Some("red") && sp[4].color.is_none() && sp[4].text == "e");
    }
    #[test] fn sample_playthrough_bribe() {
        let d = sample(); let mut r = Runner::new(&d, 7); r.start(&d, "Sample: The Gatekeeper", ""); assert_eq!(r.state, State::Line); assert!(line_text(&mut r).contains("Halt!"));
        r.advance(&d); assert_eq!(r.state, State::Choice);
        let ev = r.events.drain(..).find_map(|e| if let Event::Choices(c) = e { Some(c) } else { None }).unwrap(); assert_eq!(ev, vec!["Bribe him (10 gold)", "Sweet-talk him", "Leave"], "has_pass is false so the first option is hidden");
        r.choose(&d, 0); assert_eq!(r.state, State::Line); assert_eq!(line_text(&mut r), "I saw nothing. You have 5 gold left. Go on."); assert_eq!(r.vars.get("gold"), Some(&V::Int(5)));
        r.advance(&d);
        assert_eq!(line_text(&mut r), "Move along, then."); r.advance(&d); assert_eq!(r.state, State::Idle);
        assert!(r.log.iter().any(|l| l.contains("f play_sound(\"coins\")")));
    }
    #[test] fn sample_playthrough_pass_and_jump() {
        let d = sample(); let mut r = Runner::new(&d, 1); r.vars.set("has_pass", V::Bool(true)); r.start(&d, &d.graphs[0].id.clone(), ""); r.advance(&d); r.choose(&d, 0);
        assert!(line_text(&mut r).contains("proper pass")); r.advance(&d);
        assert_eq!(line_text(&mut r), "Oh! A traveller from beyond the gate. You have 10 gold, yes?"); r.advance(&d); r.advance(&d); assert_eq!(r.state, State::Idle);
    }
    #[test] fn random_respects_weights() {
        let d = sample(); let mut charm = 0; for seed in 1..400u64 { let mut r = Runner::new(&d, seed * 7919); r.start(&d, "Sample: The Gatekeeper", ""); r.advance(&d); r.choose(&d, 1); if line_text_any(&mut r).contains("silver tongue") { charm += 1; } }
        assert!((80..190).contains(&charm), "weight 1:2 should give about a third, got {charm}/399");
    }
    fn line_text_any(r: &mut Runner) -> String { line_text(r) }
    #[test] fn loops_are_stopped() {
        let mut d = Dialogue::default(); let mut g = Graph::new("loop"); let mut c = Node::new(Ty::Condition, 0.0, 0.0); c.t = c.id.clone(); c.f = c.id.clone(); g.nodes[0].next = c.id.clone(); g.nodes.push(c); d.graphs.push(g);
        let mut r = Runner::new(&d, 1); r.start(&d, "loop", ""); assert_eq!(r.state, State::Idle); assert!(r.log.iter().any(|l| l.contains("too many steps")));
    }
    #[test] fn bad_expression_is_logged_not_fatal() {
        let mut d = Dialogue::default(); let mut g = Graph::new("g"); let mut c = Node::new(Ty::Condition, 0.0, 0.0); c.expr = "nope >".into(); let id = c.id.clone(); g.nodes[0].next = id; g.nodes.push(c); d.graphs.push(g);
        let mut r = Runner::new(&d, 1); r.start(&d, "g", ""); assert!(r.log.iter().any(|l| l.contains("expression"))); assert_eq!(r.state, State::Idle);
    }
    #[test] fn wait_and_set_ops() {
        let mut d = Dialogue::default(); d.variables.push(Var { name: "n".into(), ty: "int".into(), default: "3".into() }); let mut g = Graph::new("g");
        let mut s = Node::new(Ty::Set, 0.0, 0.0); s.variable = "n".into(); s.op = "+=".into(); s.value = "7 / 2".into(); let mut w = Node::new(Ty::Wait, 0.0, 0.0); w.seconds = 2.0;
        s.next = w.id.clone(); g.nodes[0].next = s.id.clone(); g.nodes.push(s); g.nodes.push(w); d.graphs.push(g);
        let mut r = Runner::new(&d, 1); r.start(&d, "g", ""); assert_eq!(r.state, State::Wait); assert_eq!(r.vars.get("n"), Some(&V::Int(6)), "7/2 is integer division like Godot"); r.advance(&d); assert_eq!(r.state, State::Idle);
    }
}
