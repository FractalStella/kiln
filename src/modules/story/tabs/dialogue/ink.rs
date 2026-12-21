use super::expr::{self, Ex, V};
use super::model::*;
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
fn lit(v: &V) -> String {
    match v {
        V::Null => "0".into(),
        V::Bool(b) => b.to_string(),
        V::Int(i) => i.to_string(),
        V::Float(f) => num(*f),
        V::Str(s) => {
            format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('{', "\\{").replace('}', "\\}").replace('\n', " "))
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
                "str" => format!("\"{{{}}}\"", at(0)),
                o => {
                    notes.push(format!("{o}() has no ink equivalent, written as 0"));
                    "0".into()
                }
            }
        }
    }
}
fn expr_ink(src: &str, notes: &mut Vec<String>) -> String {
    match expr::parse(src) {
        Ok(e) => {
            let s = ex(&e, notes);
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
fn tag(s: &str) -> String {
    s.replace('#', "").replace('\n', " ").trim().to_string()
}

struct Names {
    knot: HashMap<String, String>,
    stitch: HashMap<(String, String), String>,
}

pub fn to_ink(d: &Dialogue, name: &str, first: &str) -> String {
    let mut used: HashSet<String> = HashSet::new();
    let mut declared: Vec<String> = d.variables.iter().map(|v| v.name.clone()).collect();
    for v in &declared {
        used.insert(v.clone());
    }
    let mut funcs: Vec<(String, usize, Vec<String>)> = d.functions.iter().map(|f| (f.name.clone(), f.args.len(), f.args.clone())).collect();
    for g in &d.graphs {
        for n in g.nodes.iter().filter(|n| n.ty == Ty::Call && !n.func.is_empty()) {
            if !funcs.iter().any(|f| f.0 == n.func) {
                funcs.push((n.func.clone(), n.args.len(), vec![]));
            }
        }
    }
    let fname: HashMap<String, String> = funcs.iter().map(|f| (f.0.clone(), uniq(ident(&f.0), &mut used))).collect();
    let mut extra: Vec<String> = vec![];
    for g in &d.graphs {
        for n in &g.nodes {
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
                if !declared.contains(&v) && !extra.contains(&v) {
                    extra.push(v);
                }
            }
        }
    }
    for v in &extra {
        used.insert(v.clone());
    }
    declared.extend(extra.iter().cloned());
    let vars: HashSet<String> = declared.iter().cloned().collect();
    let mut nm = Names { knot: HashMap::new(), stitch: HashMap::new() };
    for g in &d.graphs {
        nm.knot.insert(g.id.clone(), uniq(ident(&g.name), &mut used));
    }
    let mut heads_of: HashMap<String, Vec<String>> = HashMap::new();
    let ext: HashSet<(String, String)> = d
        .graphs
        .iter()
        .flat_map(|g| g.nodes.iter())
        .filter(|n| n.ty == Ty::Jump && !n.node.is_empty())
        .filter_map(|n| d.graph(&n.graph).map(|t| (t.id.clone(), n.node.clone())))
        .collect();
    for g in &d.graphs {
        let hs = heads(g, &ext);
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
            return o;
        }
    }

    for g in &d.graphs {
        let k = &nm.knot[&g.id];
        o += &format!("=== {k} ===\n// Conversation: {}\n", g.name.replace('\n', " "));
        for c in g.nodes.iter().filter(|n| n.ty == Ty::Comment) {
            for l in c.text.lines() {
                o += &format!("// Note: {l}\n");
            }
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
    o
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
fn heads(g: &Graph, ext: &HashSet<(String, String)>) -> Vec<String> {
    let flow: Vec<&Node> = g.nodes.iter().filter(|n| n.ty != Ty::Comment).collect();
    let mut indeg: HashMap<&str, usize> = HashMap::new();
    let mut forced: HashSet<String> = HashSet::new();
    for n in &flow {
        for (_, t) in n.targets() {
            *indeg.entry(t).or_default() += 1;
            if matches!(n.ty, Ty::Choice | Ty::Condition | Ty::Random) || t == n.id {
                forced.insert(t.to_string());
            }
        }
    }
    let is_head = |id: &str, forced: &HashSet<String>| {
        id == g.start || forced.contains(id) || indeg.get(id).copied().unwrap_or(0) != 1 || ext.contains(&(g.id.clone(), id.to_string()))
    };
    let mut out = vec![g.start.clone()];
    let mut done: HashSet<String> = HashSet::new();
    let mut i = 0;
    let mut extra: Vec<String> = vec![];
    loop {
        while i < out.len() {
            let mut cur = out[i].clone();
            i += 1;
            loop {
                if !done.insert(cur.clone()) {
                    break;
                }
                let Some(n) = g.node(&cur) else { break };
                let ts: Vec<String> = n.targets().map(|(_, t)| t.to_string()).filter(|t| g.node(t).is_some()).collect();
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
                extra.push(n.id.clone());
                out.push(n.id.clone());
            }
            None => break,
        }
    }
    out
}
fn target(d: &Dialogue, g: &Graph, t: &str, nm: &Names) -> String {
    if t.is_empty() || g.node(t).is_none() {
        return "END".into();
    }
    match nm.stitch.get(&(g.id.clone(), t.to_string())) {
        Some(s) => format!("{}.{}", nm.knot[&g.id], s),
        None => {
            let _ = d;
            nm.knot[&g.id].clone()
        }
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
        let next = |o: &mut String, t: &str| -> Option<String> {
            if !t.is_empty() && g.node(t).is_some() && !nm.stitch.contains_key(&(g.id.clone(), t.to_string())) && t != g.start {
                Some(t.to_string())
            } else {
                *o += &format!("-> {}\n", target(d, g, t, nm));
                None
            }
        };
        let follow = match n.ty {
            Ty::Start => next(o, &n.next),
            Ty::Line => {
                let who = d.character(&n.speaker).map(|c| c.name.clone()).unwrap_or_default();
                let mut tags: Vec<String> = vec![];
                if !n.expression.is_empty() && n.expression != "neutral" {
                    tags.push(format!("expression:{}", tag(&n.expression)));
                }
                if !n.side.is_empty() && n.side != "left" {
                    tags.push(format!("side:{}", tag(&n.side)));
                }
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
                let tg: String = tags.iter().map(|t| format!(" #{t}")).collect();
                let mut lines: Vec<&str> = n.text.lines().collect();
                if lines.is_empty() {
                    lines.push("");
                }
                for (i, l) in lines.iter().enumerate() {
                    let body = text(l, vars, false);
                    let l = if i == 0 && !who.is_empty() {
                        format!("{}: {body}", text(&who, vars, false))
                    } else if body.trim().is_empty() {
                        "…".into()
                    } else {
                        body
                    };
                    *o += &format!("{l}{}\n", if i == 0 { tg.as_str() } else { "" });
                }
                next(o, &n.next)
            }
            Ty::Choice => {
                for op in &n.options {
                    let cond = if op.cond.trim().is_empty() { String::new() } else { format!("{{{}}} ", expr_ink(&op.cond, &mut notes)) };
                    let t = if op.text.trim().is_empty() { "…".to_string() } else { text(&op.text, vars, true) };
                    *o += &format!("{} {cond}[{t}] -> {}\n", if op.once { "*" } else { "+" }, target(d, g, &op.next, nm));
                }
                // Kiln's ink export writes a closing "+ -> END", conversation names in comments, Random as a shuffle and "x = x + 5" for "+="; the reader undoes each.
                *o += "+ -> END // fallback: Kiln ends the conversation when no option is available\n";
                None
            }
            Ty::Condition => {
                let c = expr_ink(&n.expr, &mut notes);
                *o += &format!("{{ {c}:\n    -> {}\n- else:\n    -> {}\n}}\n", target(d, g, &n.t, nm), target(d, g, &n.f, nm));
                None
            }
            Ty::Set => {
                let v = expr_ink(&n.value, &mut notes);
                let var = if n.variable.is_empty() {
                    notes.push("Set without a variable".into());
                    String::new()
                } else {
                    n.variable.clone()
                };
                if !var.is_empty() {
                    *o += &match n.op.as_str() {
                        "+=" => format!("~ {var} = {var} + {v}\n"),
                        "-=" => format!("~ {var} = {var} - {v}\n"),
                        _ => format!("~ {var} = {v}\n"),
                    };
                }
                next(o, &n.next)
            }
            Ty::Call => {
                if n.func.is_empty() {
                    notes.push("Call without a function".into());
                } else {
                    let a: Vec<String> = n.args.iter().map(|s| expr_ink(s, &mut notes)).collect();
                    *o += &format!("~ {}({})\n", fname[&n.func], a.join(", "));
                }
                next(o, &n.next)
            }
            Ty::Jump => {
                match d.graph(&n.graph) {
                    Some(t) => {
                        let s = if n.node.is_empty() { None } else { nm.stitch.get(&(t.id.clone(), n.node.clone())) };
                        *o += &format!("-> {}{}\n", nm.knot[&t.id], s.map(|s| format!(".{s}")).unwrap_or_default());
                    }
                    None => *o += "-> END // Jump to a missing conversation\n",
                }
                None
            }
            Ty::Random => {
                let outs: Vec<&Out> = n.outs.iter().collect();
                if outs.is_empty() {
                    *o += "-> END\n";
                } else {
                    let frac = outs.iter().any(|x| x.weight.fract() != 0.0);
                    let w: Vec<i64> = outs.iter().map(|x| (x.weight.max(0.0) * if frac { 100.0 } else { 1.0 }).round() as i64).collect();
                    let tot: i64 = w.iter().sum();
                    if tot <= 0 {
                        *o += &format!("-> {}\n", target(d, g, &outs[0].next, nm));
                    } else {
                        let r = format!("roll_{}", ident(&n.id));
                        *o += &format!("~ temp {r} = RANDOM(1, {tot})\n{{\n");
                        let mut acc = 0;
                        let live: Vec<usize> = (0..outs.len()).filter(|i| w[*i] > 0).collect();
                        for (k, &i) in live.iter().enumerate() {
                            acc += w[i];
                            if k + 1 == live.len() {
                                *o += &format!("- else:\n    -> {}\n", target(d, g, &outs[i].next, nm));
                            } else {
                                *o += &format!("- {r} <= {acc}:\n    -> {}\n", target(d, g, &outs[i].next, nm));
                            }
                        }
                        *o += "}\n";
                    }
                }
                None
            }
            Ty::Wait => {
                *o += &format!(
                    "// Wait {} s (ink has no pause; the tag goes with the next line)\n#wait:{}\n",
                    num_text(n.seconds),
                    num_text(n.seconds)
                );
                next(o, &n.next)
            }
            Ty::End => {
                *o += "-> END\n";
                None
            }
            Ty::Comment => {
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
