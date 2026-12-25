use super::expr::{self, Ex, V};
use super::model::*;
use crate::formats::dialogue::ink_read::reads_as_name;
use std::collections::{HashMap, HashSet};

fn ident(s: &str) -> String {
    let mut t = slug_s(s).replace('-', "_");
    if t.starts_with(|c: char| c.is_ascii_digit()) {
        t.insert(0, 'n');
    }
    t
}
fn uniq(base: String, used: &mut HashSet<String>) -> String {
    let base = if base.is_empty() || base == "x" { "node".to_string() } else { base };
    let mut s = base.clone();
    let mut k = 2;
    while used.contains(&s) || RESERVED.contains(&s.as_str()) {
        s = format!("{base}_{k}");
        k += 1;
    }
    used.insert(s.clone());
    s
}
const RESERVED: &[&str] = &[
    "not", "and", "or", "true", "false", "temp", "return", "else", "function", "VAR", "CONST", "LIST", "INCLUDE", "EXTERNAL", "END",
    "DONE", "mod", "has", "hasnt",
];

fn num(f: f64) -> String {
    if f.fract() == 0.0 && f.abs() < 1e15 { format!("{}.0", f as i64) } else { f.to_string() }
}
pub(super) fn lit(v: &V) -> String {
    match v {
        V::Null => "0".into(),
        V::Bool(b) => b.to_string(),
        V::Int(i) => i.to_string(),
        V::Float(f) => num(*f),
        V::Str(s) => {
            format!(
                "\"{}\"",
                s.replace('\\', "\\\\")
                    .replace('"', "\\\"")
                    .replace('{', "\\{")
                    .replace('}', "\\}")
                    .replace("//", "/\\/")
                    .replace("/*", "/\\*")
                    .replace('\n', " ")
            )
        }
    }
}
fn ex(e: &Ex, notes: &mut Vec<String>) -> String {
    match e {
        Ex::Lit(v) => lit(v),
        Ex::Var(n) => n.clone(),
        Ex::Neg(a) => format!("-{}", ex(a, notes)),
        Ex::Not(a) => format!("not {}", ex(a, notes)),
        Ex::Bin(o, a, b) => format!(
            "({} {} {})",
            ex(a, notes),
            match *o {
                "&&" => "and",
                "||" => "or",
                o => o,
            },
            ex(b, notes)
        ),
        Ex::Call(f, a) => {
            let g: Vec<String> = a.iter().map(|x| ex(x, notes)).collect();
            let at = |i: usize| g.get(i).cloned().unwrap_or_else(|| "0".into());
            match f.as_str() {
                "abs" => format!("MAX({0}, -{0})", at(0)),
                "min" => format!("MIN({}, {})", at(0), at(1)),
                "max" => format!("MAX({}, {})", at(0), at(1)),
                "clamp" => format!("MIN(MAX({}, {}), {})", at(0), at(1), at(2)),
                "floor" => format!("INT(FLOOR({}))", at(0)),
                "ceil" => format!("INT(CEILING({}))", at(0)),
                "round" => format!("INT(FLOOR({} + 0.5))", at(0)),
                "int" => format!("INT({})", at(0)),
                "float" => format!("FLOAT({})", at(0)),
                // Not "{x}": the compiler cannot read such a text in the condition of a choice.
                "str" => format!("(\"\" + {})", at(0)),
                o => {
                    notes.push(format!("{o}() has no ink equivalent, written as 0"));
                    "0".into()
                }
            }
        }
    }
}
pub(super) fn expr_ink(src: &str, notes: &mut Vec<String>) -> String {
    expr_with(src, notes, |e| e)
}
fn expr_with(src: &str, notes: &mut Vec<String>, change: impl Fn(Ex) -> Ex) -> String {
    match expr::parse(src) {
        Ok(e) => {
            let s = ex(&change(e), notes);
            if s.starts_with('(') && s.ends_with(')') && expr::parse(&s[1..s.len() - 1]).is_ok() && balanced(&s[1..s.len() - 1]) {
                s[1..s.len() - 1].to_string()
            } else {
                s
            }
        }
        Err(m) => {
            notes.push(format!("could not read \"{src}\" ({m}), written as false"));
            "false".into()
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Text,
    Decimal,
    Other,
}
/// The kind of value of each variable that is a text or a decimal.
type Kinds = HashMap<String, Kind>;

fn kinds(d: &Dialogue) -> Kinds {
    let of = |v: &V| match v {
        V::Str(_) => Some(Kind::Text),
        V::Float(_) => Some(Kind::Decimal),
        _ => None,
    };
    d.variables.iter().filter_map(|v| Some((v.name.clone(), of(&v.default_value())?))).collect()
}
fn kind(e: &Ex, kinds: &Kinds) -> Kind {
    let any = |list: &[&Ex]| {
        let has = |k: Kind| list.iter().any(|e| kind(e, kinds) == k);
        if has(Kind::Text) {
            Kind::Text
        } else if has(Kind::Decimal) {
            Kind::Decimal
        } else {
            Kind::Other
        }
    };
    match e {
        Ex::Lit(V::Str(_)) => Kind::Text,
        Ex::Lit(V::Float(_)) => Kind::Decimal,
        Ex::Lit(_) | Ex::Not(_) => Kind::Other,
        Ex::Var(n) => kinds.get(n).copied().unwrap_or(Kind::Other),
        Ex::Neg(a) => kind(a, kinds),
        Ex::Bin(o, a, b) if matches!(*o, "+" | "-" | "*" | "/" | "%") => any(&[a, b]),
        Ex::Bin(..) => Kind::Other,
        Ex::Call(f, a) => match f.as_str() {
            "str" => Kind::Text,
            "float" => Kind::Decimal,
            "abs" | "min" | "max" | "clamp" => any(&a.iter().collect::<Vec<_>>()),
            _ => Kind::Other,
        },
    }
}
/// The same expression for the engine's Ink player: a text or a decimal is no answer to a question there, and it has no
/// FLOAT(). `asked`: the value is used as true or false.
fn for_player(e: Ex, asked: bool, kinds: &Kinds) -> Ex {
    let go = |e: Box<Ex>, asked: bool| Box::new(for_player(*e, asked, kinds));
    let e = match e {
        Ex::Neg(a) => Ex::Neg(go(a, false)),
        Ex::Not(a) => Ex::Not(go(a, true)),
        Ex::Bin(o, a, b) => {
            let asks = matches!(o, "&&" | "||");
            Ex::Bin(o, go(a, asks), go(b, asks))
        }
        Ex::Call(f, mut a) if f == "float" && a.len() == 1 => {
            Ex::Bin("*", Box::new(for_player(a.remove(0), false, kinds)), Box::new(Ex::Lit(V::Float(1.0))))
        }
        Ex::Call(f, a) => Ex::Call(f, a.into_iter().map(|x| for_player(x, false, kinds)).collect()),
        e => e,
    };
    let nothing = match kind(&e, kinds) {
        Kind::Text if asked => V::Str(String::new()),
        Kind::Decimal if asked => V::Float(0.0),
        _ => return e,
    };
    Ex::Bin("!=", Box::new(e), Box::new(Ex::Lit(nothing)))
}
fn balanced(s: &str) -> bool {
    let mut d = 0i32;
    for c in s.chars() {
        if c == '(' {
            d += 1;
        }
        if c == ')' {
            d -= 1;
            if d < 0 {
                return false;
            }
        }
    }
    d == 0
}
fn vars_in(e: &Ex, out: &mut Vec<String>) {
    match e {
        Ex::Var(n) => out.push(n.clone()),
        Ex::Neg(a) | Ex::Not(a) => vars_in(a, out),
        Ex::Bin(_, a, b) => {
            vars_in(a, out);
            vars_in(b, out);
        }
        Ex::Call(_, a) => {
            for x in a {
                vars_in(x, out)
            }
        }
        Ex::Lit(_) => {}
    }
}

fn text(s: &str, vars: &HashSet<String>, choice: bool) -> String {
    let c: Vec<char> = s.chars().collect();
    let mut o = String::new();
    let mut i = 0;
    while i < c.len() {
        let ch = c[i];
        if ch == '{' {
            let mut j = i + 1;
            while j < c.len() && (c[j].is_ascii_alphanumeric() || c[j] == '_') {
                j += 1;
            }
            if c.get(j) == Some(&'}') && j > i + 1 {
                let k: String = c[i + 1..j].iter().collect();
                if vars.contains(&k) {
                    o += &format!("{{{k}}}");
                    i = j + 1;
                    continue;
                }
            }
        }
        let two: String = c[i..(i + 2).min(c.len())].iter().collect();
        if matches!(two.as_str(), "//" | "/*" | "->" | "<-" | "<>") {
            o.push(ch);
            o.push('\\');
            o.push(c[i + 1]);
            i += 2;
            continue;
        }
        if matches!(ch, '{' | '}' | '#' | '|' | '\\')
            || (choice && matches!(ch, '[' | ']'))
            || (o.trim().is_empty() && matches!(ch, '*' | '+' | '-' | '=' | '~' | '('))
        {
            o.push('\\');
        }
        o.push(ch);
        i += 1;
    }
    o
}
pub(super) fn tag(s: &str) -> String {
    s.replace('#', "").replace('\n', " ").trim().to_string()
}

/// What stands for an empty line in a game: KilnDialogue takes [tags] it does not know out of the text.
const BLANK: &str = "[blank]";

#[derive(Default)]
struct Names {
    /// Written for a game: each line says its node and its speaker's id in tags, and has all its rows.
    game: bool,
    kinds: Kinds,
    knot: HashMap<String, String>,
    stitch: HashMap<(String, String), String>,
}

/// An expression in ink as a part of a larger one.
pub(super) fn operand(ink: &str) -> String {
    if ink.contains(' ') { format!("({ink})") } else { ink.to_string() }
}

/// What a Set node puts in its variable, or adds to it.
pub(super) fn set_value(n: &Node, notes: &mut Vec<String>) -> String {
    step_value(n, expr_ink(&n.value, notes))
}
fn step_value(n: &Node, value: String) -> String {
    if matches!(n.op.as_str(), "+=" | "-=") { operand(&value) } else { value }
}

/// The branches of a Random node that can be taken, each with its share of the roll.
pub(super) fn rolls(n: &Node) -> Vec<(usize, i64)> {
    let whole = n.outs.iter().all(|o| o.weight.fract() == 0.0);
    let share = |weight: f64| (weight.max(0.0) * if whole { 1.0 } else { 100.0 }).round() as i64;
    n.outs.iter().enumerate().map(|(i, o)| (i, share(o.weight))).filter(|r| r.1 > 0).collect()
}

/// The node of `g` that the ink text has for a way to `id`: past the steps that are not filled in, which it leaves out.
/// None is the end of the conversation.
pub(super) fn landing<'a>(d: &Dialogue, g: &'a Graph, id: &str) -> Option<&'a Node> {
    let mut n = g.node(id)?;
    // Each step at most once: a loop of empty steps goes nowhere.
    for _ in 0..g.nodes.len() {
        let next = match n.ty {
            Ty::End | Ty::Comment => return None,
            Ty::Jump if d.graph(&n.graph).is_none() => return None,
            Ty::Set if n.variable.is_empty() => &n.next,
            Ty::Call if n.func.is_empty() => &n.next,
            Ty::Random if rolls(n).is_empty() => &n.outs.first()?.next,
            _ => return Some(n),
        };
        n = g.node(next)?;
    }
    None
}

/// The title of each conversation in the ink text, where no two can be the same.
pub(super) fn titles(d: &Dialogue) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for g in &d.graphs {
        let name = g.name.replace('\n', " ");
        let later: Vec<&str> = d.graphs[out.len() + 1..].iter().map(|g| g.name.as_str()).collect();
        let title = if out.contains(&name) { super::free_name(&name, out.iter().map(String::as_str).chain(later)) } else { name };
        out.push(title);
    }
    out
}

/// The functions of the game: name, number of arguments and their names. Also those that only a Call node knows.
fn functions(d: &Dialogue) -> Vec<(String, usize, Vec<String>)> {
    let mut funcs: Vec<(String, usize, Vec<String>)> = d.functions.iter().map(|f| (f.name.clone(), f.args.len(), f.args.clone())).collect();
    for g in &d.graphs {
        for n in g.nodes.iter().filter(|n| n.ty == Ty::Call && !n.func.is_empty()) {
            if !funcs.iter().any(|f| f.0 == n.func) {
                funcs.push((n.func.clone(), n.args.len(), vec![]));
            }
        }
    }
    funcs
}

/// The name of each function in the ink text: its own when ink can read it.
pub(super) fn function_names(d: &Dialogue) -> HashMap<String, String> {
    let mut used: HashSet<String> = d.variables.iter().map(|v| v.name.clone()).collect();
    let reads = |s: &str| s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !s.starts_with(|c: char| c.is_ascii_digit());
    let name = |s: &str| if reads(s) { s.to_string() } else { ident(s) };
    functions(d).into_iter().map(|f| (f.0.clone(), uniq(name(&f.0), &mut used))).collect()
}

/// The variables that nodes use and the story does not declare.
pub(super) fn undeclared(d: &Dialogue) -> Vec<String> {
    let mut extra: Vec<String> = vec![];
    for n in d.graphs.iter().flat_map(|g| &g.nodes) {
        let mut srcs: Vec<&str> = vec![];
        match n.ty {
            Ty::Condition => srcs.push(&n.expr),
            Ty::Set => srcs.push(&n.value),
            Ty::Call => srcs.extend(n.args.iter().map(|s| s.as_str())),
            Ty::Choice => srcs.extend(n.options.iter().map(|o| o.cond.as_str())),
            _ => {}
        }
        let mut vs = vec![];
        for s in srcs {
            if let Ok(e) = expr::parse(s) {
                vars_in(&e, &mut vs);
            }
        }
        if n.ty == Ty::Set && !n.variable.is_empty() {
            vs.push(n.variable.clone());
        }
        for v in vs {
            if !d.variables.iter().any(|d| d.name == v) && !extra.contains(&v) {
                extra.push(v);
            }
        }
    }
    extra
}

/// The story as an ink script for people, starting with the conversation `first` when it has it.
pub fn to_ink(d: &Dialogue, name: &str, first: &str) -> String {
    write(d, name, first, false).0
}

pub struct GameInk {
    pub source: String,
    /// The knot of each conversation, by its id.
    pub knots: HashMap<String, String>,
    /// The name in the ink of each function, by its own.
    pub functions: HashMap<String, String>,
}

impl GameInk {
    /// The conversation that line `n` of the source belongs to.
    pub fn conversation_at<'a>(&self, d: &'a Dialogue, n: usize) -> Option<&'a Graph> {
        let knots = self.source.lines().take(n).filter_map(|l| l.strip_prefix("=== ")?.strip_suffix(" ==="));
        let knot = knots.last()?;
        d.graphs.iter().find(|g| self.knots.get(&g.id).is_some_and(|k| k == knot))
    }
}

/// The story as KilnDialogue plays it.
pub fn game_ink(d: &Dialogue, name: &str) -> GameInk {
    let (source, names) = write(d, name, "", true);
    GameInk { source, knots: names.knot, functions: function_names(d) }
}

fn write(d: &Dialogue, name: &str, first: &str, game: bool) -> (String, Names) {
    let mut declared: Vec<String> = d.variables.iter().map(|v| v.name.clone()).collect();
    let mut used: HashSet<String> = declared.iter().cloned().collect();
    let funcs = functions(d);
    let fname = function_names(d);
    used.extend(fname.values().cloned());
    let extra = undeclared(d);
    for v in &extra {
        used.insert(v.clone());
    }
    declared.extend(extra.iter().cloned());
    let vars: HashSet<String> = declared.iter().cloned().collect();
    let mut nm = Names { game, kinds: kinds(d), ..Default::default() };
    for g in &d.graphs {
        nm.knot.insert(g.id.clone(), uniq(ident(&g.name), &mut used));
    }
    let mut heads_of: HashMap<String, Vec<String>> = HashMap::new();
    let ext: HashSet<(String, String)> = d
        .graphs
        .iter()
        .flat_map(|g| g.nodes.iter())
        .filter(|n| n.ty == Ty::Jump)
        .filter_map(|n| d.graph(&n.graph).and_then(|t| Some((t.id.clone(), landing(d, t, &n.node)?.id.clone()))))
        .collect();
    for g in &d.graphs {
        let hs = heads(d, g, &ext);
        for h in hs.iter().skip(1) {
            let Some(n) = g.node(h) else { continue };
            let base = match n.ty {
                Ty::Line if !n.text.trim().is_empty() => ident(&runner_words(&n.text)),
                t => t.name().to_string(),
            };
            let s = uniq(base, &mut used);
            nm.stitch.insert((g.id.clone(), h.clone()), s);
        }
        heads_of.insert(g.id.clone(), hs);
    }

    let mut o = format!(
        "// {name}: exported from Kiln Story\n// + choices stay when a conversation loops back; * choices disappear once picked.\n// Lines read \"Name: text\"; expression, side and line tags travel as ink tags (#expression:angry).\n// Kiln BBCode ([b], [shake]...) is kept in the text for your game to read.\n\n"
    );
    for v in &d.variables {
        let val = match v.default_value() {
            V::Str(s) => lit(&V::Str(s)),
            x => lit(&x),
        };
        o += &format!("VAR {} = {}\n", v.name, val);
    }
    for v in &extra {
        o += &format!("VAR {v} = 0 // used in the story but not declared in Kiln\n");
    }
    let pnames = |f: &(String, usize, Vec<String>)| -> Vec<String> {
        (0..f.1).map(|i| format!("p_{}", f.2.get(i).map(|a| ident(a)).unwrap_or_else(|| format!("arg{i}")))).collect()
    };
    if !d.variables.is_empty() || !extra.is_empty() {
        o.push('\n');
    }
    for f in &funcs {
        o += &format!("EXTERNAL {}({})\n", fname[&f.0], pnames(f).join(", "));
    }
    if !funcs.is_empty() {
        o.push('\n');
    }
    let start = d.graphs.iter().find(|g| g.id == first).or(d.graphs.first());
    match start {
        Some(g) => o += &format!("-> {}\n\n", nm.knot[&g.id]),
        None => {
            o += "-> END\n";
            return (o, nm);
        }
    }

    for (g, title) in d.graphs.iter().zip(titles(d)) {
        let k = &nm.knot[&g.id];
        o += &format!("=== {k} ===\n// Conversation: {title}\n");
        for c in g.nodes.iter().filter(|n| n.ty == Ty::Comment) {
            for l in c.text.lines() {
                o += &format!("// Note: {l}\n");
            }
        }
        for n in &g.nodes {
            let missing = match n.ty {
                Ty::Set if n.variable.is_empty() => "Set without a variable",
                Ty::Call if n.func.is_empty() => "Call without a function",
                Ty::Jump if d.graph(&n.graph).is_none() => "Jump to a missing conversation",
                _ => continue,
            };
            o += &format!("// Kiln: {missing}\n");
        }
        let reach = reachable(g);
        for (i, h) in heads_of[&g.id].iter().enumerate() {
            if i > 0 {
                o += &format!("\n= {}\n", nm.stitch[&(g.id.clone(), h.clone())]);
                if !reach.contains(h) {
                    o += "// Not reachable from Start in Kiln\n";
                }
            }
            chain(d, g, h, &nm, &vars, &fname, &mut o);
        }
        o.push('\n');
    }
    for f in &funcs {
        o += &format!(
            "// Fallback so the story runs in Inky; bind {} in your game.\n=== function {}({}) ===\n~ return\n\n",
            f.0,
            fname[&f.0],
            pnames(f).join(", ")
        );
    }
    (o, nm)
}
fn runner_words(s: &str) -> String {
    let (t, _) = super::runner::parse_tags(s, "");
    t.split_whitespace().take(3).collect::<Vec<_>>().join(" ")
}
fn reachable(g: &Graph) -> HashSet<String> {
    let mut seen = HashSet::new();
    let mut st = vec![g.start.clone()];
    while let Some(id) = st.pop() {
        if !seen.insert(id.clone()) {
            continue;
        }
        if let Some(n) = g.node(&id) {
            for (_, t) in n.targets() {
                st.push(t.to_string());
            }
        }
    }
    seen
}
/// The nodes that get a stitch, in order: more than one way leads there, or a branch does. An end and a jump never do:
/// a divert says what they say, and a stitch with nothing else in it cannot be read back.
fn heads(d: &Dialogue, g: &Graph, ext: &HashSet<(String, String)>) -> Vec<String> {
    let written = |n: &&Node| n.ty != Ty::Jump && landing(d, g, &n.id).is_some_and(|l| l.id == n.id);
    let flow: Vec<&Node> = g.nodes.iter().filter(written).collect();
    let ways = |n: &Node| -> Vec<String> {
        let ends = n.targets().filter_map(|(_, t)| landing(d, g, t)).filter(|t| t.ty != Ty::Jump);
        ends.map(|t| t.id.clone()).collect()
    };
    let mut indeg: HashMap<String, usize> = HashMap::new();
    let mut forced: HashSet<String> = HashSet::new();
    for n in &flow {
        for t in ways(n) {
            *indeg.entry(t.clone()).or_default() += 1;
            if matches!(n.ty, Ty::Choice | Ty::Condition | Ty::Random) || t == n.id {
                forced.insert(t);
            }
        }
    }
    let is_head = |id: &str, forced: &HashSet<String>| {
        id == g.start || forced.contains(id) || indeg.get(id).copied().unwrap_or(0) != 1 || ext.contains(&(g.id.clone(), id.to_string()))
    };
    let mut out = vec![g.start.clone()];
    let mut done: HashSet<String> = HashSet::new();
    let mut i = 0;
    loop {
        while i < out.len() {
            let mut cur = out[i].clone();
            i += 1;
            loop {
                if !done.insert(cur.clone()) {
                    break;
                }
                let Some(n) = g.node(&cur) else { break };
                let ts = ways(n);
                let linear = matches!(n.ty, Ty::Start | Ty::Line | Ty::Set | Ty::Call | Ty::Wait);
                for t in &ts {
                    if (!linear || is_head(t, &forced)) && !out.contains(t) {
                        out.push(t.clone());
                    }
                }
                match ts.first() {
                    Some(t) if linear && !is_head(t, &forced) => cur = t.clone(),
                    _ => break,
                }
            }
        }
        match flow.iter().find(|n| n.ty != Ty::Start && !done.contains(&n.id)) {
            Some(n) => {
                forced.insert(n.id.clone());
                out.push(n.id.clone());
            }
            None => break,
        }
    }
    out
}
/// Where a divert goes for a way to `t`.
fn target(d: &Dialogue, g: &Graph, t: &str, nm: &Names) -> String {
    match landing(d, g, t) {
        None => "END".into(),
        Some(n) if n.ty == Ty::Jump => jump(d, n, nm),
        Some(n) => place(g, n, nm),
    }
}
fn place(g: &Graph, n: &Node, nm: &Names) -> String {
    let knot = &nm.knot[&g.id];
    nm.stitch.get(&(g.id.clone(), n.id.clone())).map_or_else(|| knot.clone(), |s| format!("{knot}.{s}"))
}
fn jump(d: &Dialogue, n: &Node, nm: &Names) -> String {
    let Some(to) = d.graph(&n.graph) else { return "END".into() };
    match landing(d, to, &n.node).filter(|t| t.ty != Ty::Jump) {
        Some(t) => place(to, t, nm),
        None => nm.knot[&to.id].clone(),
    }
}
fn chain(d: &Dialogue, g: &Graph, head: &str, nm: &Names, vars: &HashSet<String>, fname: &HashMap<String, String>, o: &mut String) {
    let mut cur = head.to_string();
    let mut guard = 0;
    loop {
        guard += 1;
        if guard > 10000 {
            *o += "-> END\n";
            return;
        }
        let Some(n) = g.node(&cur) else {
            *o += "-> END\n";
            return;
        };
        let mut notes: Vec<String> = vec![];
        let says = |source: &str, asked: bool, notes: &mut Vec<String>| {
            expr_with(source, notes, |e| if nm.game { for_player(e, asked, &nm.kinds) } else { e })
        };
        let node = if nm.game { format!(" #node:{}", tag(&n.id)) } else { String::new() };
        let next = |o: &mut String, t: &str| -> Option<String> {
            match landing(d, g, t) {
                Some(n) if n.id != g.start && !nm.stitch.contains_key(&(g.id.clone(), n.id.clone())) => Some(n.id.clone()),
                _ => {
                    *o += &format!("-> {}\n", target(d, g, t, nm));
                    None
                }
            }
        };
        let follow = match n.ty {
            Ty::Start => next(o, &n.next),
            Ty::Line => 'line: {
                let who = d.character(&n.speaker).map(|c| c.name.clone()).unwrap_or_default();
                // How they look goes with every row of the line, for each is a line of its own in ink.
                let mut look: Vec<String> = vec![];
                if !n.expression.is_empty() && n.expression != "neutral" {
                    look.push(format!("expression:{}", tag(&n.expression)));
                }
                if !n.side.is_empty() && n.side != "left" {
                    look.push(format!("side:{}", tag(&n.side)));
                }
                let mut tags: Vec<String> = vec![];
                for p in n.tags.split(',') {
                    let mut kv = p.splitn(2, '=');
                    let k = tag(kv.next().unwrap_or(""));
                    if k.is_empty() {
                        continue;
                    }
                    tags.push(match kv.next() {
                        Some(v) => format!("{k}:{}", tag(v)),
                        None => k,
                    });
                }
                let marks = |tags: &[String]| -> String { tags.iter().map(|t| format!(" #{t}")).collect() };
                if nm.game {
                    let rows: Vec<String> = n.text.lines().map(|l| text(l, vars, false)).collect();
                    let body = if n.text.trim().is_empty() { BLANK.to_string() } else { rows.join("[br]") };
                    let who = d.character(&n.speaker).map(|c| format!(" #speaker:{}", tag(&c.id))).unwrap_or_default();
                    *o += &format!("{body}{node}{who}{}{}\n", marks(&look), marks(&tags));
                    break 'line next(o, &n.next);
                }
                // "Name: text" is only read back as a speaker for a plain, short name.
                let by_tag = !who.is_empty() && !reads_as_name(&who);
                let mut lines: Vec<&str> = n.text.lines().collect();
                if lines.is_empty() {
                    lines.push("");
                }
                for (i, l) in lines.iter().enumerate() {
                    let body = text(l, vars, false);
                    let body = if body.trim().is_empty() { "…".to_string() } else { body };
                    let l = if who.is_empty() || by_tag {
                        // Ink has no narrator: a colon would make what stands before it a speaker.
                        body.replacen(": ", "\\: ", 1)
                    } else {
                        format!("{}: {body}", text(&who, vars, false))
                    };
                    let own = if i == 0 { marks(&tags) } else { String::new() };
                    let l = if by_tag { format!("{l} #speaker:{}", text(&who.replace('\n', " "), vars, false)) } else { l };
                    *o += &format!("{l}{}{own}\n", marks(&look));
                }
                next(o, &n.next)
            }
            Ty::Choice => {
                for op in &n.options {
                    let cond = if op.cond.trim().is_empty() { String::new() } else { format!("{{{}}} ", says(&op.cond, true, &mut notes)) };
                    let t = if op.text.trim().is_empty() { "…".to_string() } else { text(&op.text, vars, true) };
                    *o += &format!("{} {cond}[{t}{node}] -> {}\n", if op.once { "*" } else { "+" }, target(d, g, &op.next, nm));
                }
                // Kiln's ink export writes a closing "+ -> END", conversation names in comments, Random as a shuffle and "x = x + 5" for "+="; the reader undoes each.
                *o += "+ -> END // fallback: Kiln ends the conversation when no option is available\n";
                None
            }
            Ty::Condition => {
                let c = says(&n.expr, true, &mut notes);
                *o += &format!("{{ {c}:\n    -> {}\n- else:\n    -> {}\n}}\n", target(d, g, &n.t, nm), target(d, g, &n.f, nm));
                None
            }
            Ty::Set => {
                let (var, v) = (&n.variable, step_value(n, says(&n.value, false, &mut notes)));
                *o += &match n.op.as_str() {
                    "+=" => format!("~ {var} = {var} + {v}\n"),
                    "-=" => format!("~ {var} = {var} - {v}\n"),
                    _ => format!("~ {var} = {v}\n"),
                };
                next(o, &n.next)
            }
            Ty::Call => {
                let a: Vec<String> = n.args.iter().map(|s| says(s, false, &mut notes)).collect();
                *o += &format!("~ {}({})\n", fname[&n.func], a.join(", "));
                next(o, &n.next)
            }
            Ty::Jump => {
                *o += &format!("-> {}\n", jump(d, n, nm));
                None
            }
            Ty::Random => {
                let rolls = rolls(n);
                let all: i64 = rolls.iter().map(|r| r.1).sum();
                let r = format!("roll_{}", ident(&n.id));
                *o += &format!("~ temp {r} = RANDOM(1, {all})\n{{\n");
                let mut upto = 0;
                for (k, (i, share)) in rolls.iter().enumerate() {
                    upto += share;
                    let to = target(d, g, &n.outs[*i].next, nm);
                    *o +=
                        &if k + 1 == rolls.len() { format!("- else:\n    -> {to}\n") } else { format!("- {r} <= {upto}:\n    -> {to}\n") };
                }
                *o += "}\n";
                None
            }
            // A line of its own, so that what the story does after the wait waits too.
            Ty::Wait if nm.game => {
                *o += &format!("{BLANK}{node} #wait:{}\n", num_text(n.seconds));
                next(o, &n.next)
            }
            Ty::Wait => {
                *o += &format!(
                    "// Wait {} s (ink has no pause; the tag goes with the next line)\n#wait:{}\n",
                    num_text(n.seconds),
                    num_text(n.seconds)
                );
                next(o, &n.next)
            }
            Ty::End | Ty::Comment => {
                *o += "-> END\n";
                None
            }
        };
        for m in notes {
            *o += &format!("// Kiln: {m}\n");
        }
        match follow {
            Some(t) => cur = t,
            None => return,
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/story/tabs/dialogue/ink/tests.rs"]
mod tests;
