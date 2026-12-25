//! What an edit of the ink text changes in the story. The text cannot hold everything a conversation has (notes, bends,
//! places, ids, a function's own name), so the nodes it still says the same of stay as they are.
use super::canvas::{BESIDE, BRANCH_STEP, node_h, node_rect, node_w};
use super::ink::{self, expr_ink, function_names, landing, rolls, to_ink};
use super::model::*;
use crate::formats::dialogue::ink_read::from_ink;
use eframe::egui;
use std::collections::{HashMap, HashSet};

/// The story after an edit of its ink text. `base` is the story the text was written from.
pub fn read_edit(base: &Dialogue, source: &str) -> Result<Dialogue, Vec<String>> {
    let base = &own_titles(base);
    let mut new = read(source, base)?;
    let was = read(&to_ink(base, "", ""), base).unwrap_or_default();
    follow_rename(base, &mut new);
    let same: HashSet<String> = new
        .graphs
        .iter()
        .filter(|g| was.graphs.iter().any(|w| w.id == g.id && w.name == g.name && shape(&was, w) == shape(&new, g)))
        .map(|g| g.id.clone())
        .collect();
    join_lines(base, &mut new);

    let text = Text::new(base);
    let mut pairs: HashMap<&str, HashMap<String, Pair>> = HashMap::new();
    let mut kept_id: HashMap<String, String> = HashMap::new();
    for g in &new.graphs {
        let Some(old) = base.graphs.iter().find(|o| o.id == g.id) else { continue };
        let own = pair_up(base, old, &new, g, &text);
        kept_id.extend(own.iter().map(|(id, pair)| (pair.new.clone(), id.clone())));
        pairs.insert(&old.id, own);
    }
    let mut out = Dialogue {
        characters: characters(base, &was, &new),
        functions: functions(base, &new, &text),
        variables: variables(base, &new),
        graphs: vec![],
    };
    for old in &base.graphs {
        match new.graphs.iter().find(|g| g.id == old.id) {
            Some(g) if same.contains(&g.id) => out.graphs.push(old.clone()),
            Some(g) => out.graphs.push(blend(base, old, &new, g, &pairs[old.id.as_str()], &kept_id, &text)),
            None => {}
        }
    }
    for g in new.graphs.iter().filter(|g| !base.graphs.iter().any(|o| o.id == g.id)) {
        let mut g = g.clone();
        for n in &mut g.nodes {
            text.give_back(n);
            if let Some(id) = kept_id.get(&n.node) {
                n.node = id.clone();
            }
        }
        auto_layout(&mut g, &|n| (node_w(n.ty), node_h(n)));
        out.graphs.push(g);
    }
    out.drop_broken_links();
    Ok(out)
}

/// `now` with what the edit of the text changed: `edited` is what `read_edit` made of `base`. The story may have changed
/// on the canvas since `base`, and keeps that wherever the text says nothing new. `edited` gets the ids of the characters
/// that the canvas has too.
pub fn bring_over(base: &Dialogue, now: &Dialogue, edited: &mut Dialogue) -> Dialogue {
    let (base, now) = (&own_titles(base), &own_titles(now));
    same_characters(base, now, edited);
    let mut out = Dialogue {
        characters: now.characters.clone(),
        graphs: merged(&base.graphs, &now.graphs, &edited.graphs, |g| &g.id, merge_graph),
        functions: merged(&base.functions, &now.functions, &edited.functions, |f| &f.name, pick),
        variables: merged(&base.variables, &now.variables, &edited.variables, |v| &v.name, pick),
    };
    for c in &edited.characters {
        let known = base.characters.iter().find(|b| b.id == c.id);
        if let Some(own) = out.characters.iter_mut().find(|o| o.id == c.id) {
            let known = known.map_or(&[][..], |b| b.portraits.as_slice());
            add_portraits(own, c, known);
        } else if known.is_none() || out.graphs.iter().flat_map(|g| &g.nodes).any(|n| n.speaker == c.id) {
            out.characters.push(c.clone());
        }
    }
    out.drop_broken_links();
    out
}

/// A character that came both in the text and on the canvas is one: the lines of the text get the canvas's.
fn same_characters(base: &Dialogue, now: &Dialogue, edited: &mut Dialogue) {
    let name = |c: &Character| c.name.trim().to_lowercase();
    for c in &mut edited.characters {
        if base.characters.iter().chain(&now.characters).any(|b| b.id == c.id) {
            continue;
        }
        let Some(own) = now.characters.iter().find(|o| name(o) == name(c)) else { continue };
        for n in edited.graphs.iter_mut().flat_map(|g| &mut g.nodes).filter(|n| n.speaker == c.id) {
            n.speaker = own.id.clone();
        }
        c.id = own.id.clone();
    }
}

/// What the text made of a value when it changed it, else the value as it is now.
fn pick<T: PartialEq + Clone>(base: &T, now: &T, edited: &T) -> T {
    if edited == base { now.clone() } else { edited.clone() }
}

/// A list of things that `key` tells apart, in the order they have now, then what the text brought.
fn merged<T: PartialEq + Clone>(base: &[T], now: &[T], edited: &[T], key: fn(&T) -> &String, both: fn(&T, &T, &T) -> T) -> Vec<T> {
    let of = |list: &[T], one: &T| list.iter().position(|x| key(x) == key(one));
    let mut out: Vec<T> = now
        .iter()
        .filter_map(|n| match (of(base, n), of(edited, n)) {
            (Some(b), Some(e)) => Some(both(&base[b], n, &edited[e])),
            (Some(_), None) => None,
            (None, _) => Some(n.clone()),
        })
        .collect();
    // What went on the canvas comes back only when the text changed it.
    let come = |e: &&T| of(now, e).is_none() && of(base, e).is_none_or(|b| base[b] != **e);
    out.extend(edited.iter().filter(come).cloned());
    out
}

/// The same for the options and the branches of a node, which have no name of their own: `rows_of` tells which is which.
/// They stand as the text has them when it brought, took out or moved some, else as they are now.
fn merged_rows<T: PartialEq + Clone>(base: &[T], now: &[T], edited: &[T], alike: fn(&T, &T) -> bool, both: fn(&T, &T, &T) -> T) -> Vec<T> {
    let (in_now, in_edited) = (rows_of(base, now, alike), rows_of(base, edited, alike));
    let row = |b: usize| {
        let of = |rows: &[Option<usize>]| rows.iter().position(|r| *r == Some(b));
        match (of(&in_now), of(&in_edited)) {
            (Some(n), Some(e)) => Some(both(&base[b], &now[n], &edited[e])),
            (None, Some(e)) if edited[e] != base[b] => Some(edited[e].clone()),
            _ => None,
        }
    };
    let as_before = in_edited.iter().copied().eq((0..base.len()).map(Some));
    let (first, then) = if as_before { ((now, &in_now), (edited, &in_edited)) } else { ((edited, &in_edited), (now, &in_now)) };
    let mut out: Vec<T> = first.0.iter().zip(first.1).filter_map(|(own, b)| b.map_or_else(|| Some(own.clone()), row)).collect();
    let rest = then.0.iter().zip(then.1).filter(|(_, b)| b.is_none() || !first.1.contains(b));
    out.extend(rest.filter_map(|(own, b)| b.map_or_else(|| Some(own.clone()), row)));
    out
}

/// The row of `base` that each of `rows` was: one that says the same, else one that is `alike`, else the one in its place.
fn rows_of<T: PartialEq>(base: &[T], rows: &[T], alike: fn(&T, &T) -> bool) -> Vec<Option<usize>> {
    let mut out: Vec<Option<usize>> = vec![None; rows.len()];
    let looks: [(fn(&T, &T) -> bool, bool); 5] = [(T::eq, true), (T::eq, false), (alike, true), (alike, false), (|_, _| true, true)];
    for (fits, in_place) in looks {
        for (i, row) in rows.iter().enumerate() {
            if out[i].is_none() {
                out[i] = (0..base.len()).find(|b| (!in_place || *b == i) && !out.contains(&Some(*b)) && fits(&base[*b], row));
            }
        }
    }
    out
}

fn merge_graph(base: &Graph, now: &Graph, edited: &Graph) -> Graph {
    let mut out = Graph {
        id: now.id.clone(),
        name: pick(&base.name, &now.name, &edited.name),
        start: now.start.clone(),
        nodes: merged(&base.nodes, &now.nodes, &edited.nodes, |n| &n.id, merge_node),
        groups: now.groups.clone(),
    };
    let ids: HashSet<String> = out.nodes.iter().map(|n| n.id.clone()).collect();
    for n in out.nodes.iter_mut().filter(|n| !ids.contains(&n.parent)) {
        n.parent.clear();
    }
    if now.nodes != base.nodes {
        // The canvas may have something else by now where the new nodes were put.
        let first_fresh = out.nodes.iter().position(|n| now.node(&n.id).is_none()).unwrap_or(out.nodes.len());
        for i in first_fresh..out.nodes.len() {
            move_clear(&mut out, i);
        }
    }
    out
}

fn merge_node(base: &Node, now: &Node, edited: &Node) -> Node {
    let mut bends = now.bends.clone();
    for port in base.bends.keys().chain(edited.bends.keys()) {
        match edited.bends.get(port) {
            to if to == base.bends.get(port) => {}
            Some(to) => {
                bends.insert(port.clone(), to.clone());
            }
            None => {
                bends.remove(port);
            }
        }
    }
    // Every field by name, so that a new one cannot be forgotten.
    macro_rules! node {
        ($($field:ident)*; $($made:ident: $with:expr),*) => {
            Node { $($field: pick(&base.$field, &now.$field, &edited.$field),)* $($made: $with),* }
        };
    }
    node!(
        id ty x y next speaker expression text side tags expr t f variable op value func args graph node seconds parent;
        options: merged_rows(&base.options, &now.options, &edited.options, |a, b| a.text == b.text, merge_option),
        outs: merged_rows(&base.outs, &now.outs, &edited.outs, |a, b| a.next == b.next, merge_out),
        bends: bends
    )
}

fn merge_option(base: &Opt, now: &Opt, edited: &Opt) -> Opt {
    Opt {
        text: pick(&base.text, &now.text, &edited.text),
        cond: pick(&base.cond, &now.cond, &edited.cond),
        next: pick(&base.next, &now.next, &edited.next),
        once: pick(&base.once, &now.once, &edited.once),
    }
}

fn merge_out(base: &Out, now: &Out, edited: &Out) -> Out {
    Out { weight: pick(&base.weight, &now.weight, &edited.weight), next: pick(&base.next, &now.next, &edited.next) }
}

/// `d` with a name of its own for each conversation, as its ink text has them.
fn own_titles(d: &Dialogue) -> Dialogue {
    let mut d = d.clone();
    let titles = ink::titles(&d);
    for (g, title) in d.graphs.iter_mut().zip(titles) {
        g.name = title;
    }
    d
}

/// Reads ink that Kiln wrote for the characters of `keep`.
fn read(source: &str, keep: &Dialogue) -> Result<Dialogue, Vec<String>> {
    let mut d = from_ink(source, keep)?;
    // The reader takes only a short name before a colon for a speaker; these are known to be speakers.
    let long: Vec<&Character> = keep.characters.iter().filter(|c| !reads_as_speaker(&c.name)).collect();
    for n in d.graphs.iter_mut().flat_map(|g| &mut g.nodes).filter(|n| n.ty == Ty::Line && n.speaker.is_empty()) {
        for c in &long {
            if let Some(said) = n.text.strip_prefix(c.name.trim()).and_then(|t| t.strip_prefix(": ")) {
                (n.speaker, n.text) = (c.id.clone(), said_words(said));
                break;
            }
        }
    }
    Ok(d)
}

fn reads_as_speaker(name: &str) -> bool {
    let plain = |c: char| c.is_alphanumeric() || matches!(c, ' ' | '\'' | '-' | '.' | '_');
    name.split_whitespace().count() <= 3 && name.chars().all(plain)
}

/// A conversation that has another title now is still the same one, when it is the only one that went and came.
fn follow_rename(base: &Dialogue, new: &mut Dialogue) {
    let mut gone = base.graphs.iter().filter(|o| !new.graphs.iter().any(|g| g.id == o.id));
    let mut come = new.graphs.iter().filter(|g| !base.graphs.iter().any(|o| o.id == g.id));
    let (Some(old), None, Some(fresh), None) = (gone.next(), gone.next(), come.next(), come.next()) else { return };
    let (from, to) = (fresh.id.clone(), old.id.clone());
    for g in &mut new.graphs {
        if g.id == from {
            g.id = to.clone();
        }
        for n in g.nodes.iter_mut().filter(|n| n.graph == from) {
            n.graph = to.clone();
        }
    }
}

/// The nodes of a conversation without what differs each time ink is read: the places in the list stand for the ids.
fn shape(d: &Dialogue, g: &Graph) -> Vec<Node> {
    let place = |g: &Graph, id: &str| g.nodes.iter().position(|n| n.id == id).map_or(String::new(), |i| i.to_string());
    let one = |n: &Node| {
        let mut n = n.clone();
        n.id = place(g, &n.id);
        n.speaker = speaker(d, &n);
        for port in ports(&n) {
            let to = place(g, n.port_target(&port));
            n.set_port(&port, &to);
        }
        if let Some(to) = d.graphs.iter().find(|t| t.id == n.graph) {
            n.node = place(to, &n.node);
            n.graph = to.name.clone();
        }
        n
    };
    g.nodes.iter().map(one).collect()
}

fn ports(n: &Node) -> Vec<String> {
    (0..n.port_count()).map(|i| n.port_id(i)).collect()
}

fn speaker(d: &Dialogue, n: &Node) -> String {
    d.character(&n.speaker).map_or(String::new(), |c| c.name.trim().to_lowercase())
}

/// The words of one line as ink gives them back: it has no empty lines.
fn said_words(line: &str) -> String {
    let line = line.trim();
    if line == "…" { String::new() } else { line.to_string() }
}

fn said(text: &str) -> Vec<String> {
    text.lines().map(said_words).collect()
}

/// What the ink text calls things that have another name in the story, or another form.
struct Text {
    functions: HashMap<String, String>,
    /// Ink's form of each expression in the story, and the story's own.
    expressions: HashMap<String, String>,
}

impl Text {
    fn new(d: &Dialogue) -> Text {
        let mut expressions = HashMap::new();
        for n in d.graphs.iter().flat_map(|g| &g.nodes) {
            for source in [&n.expr, &n.value].into_iter().chain(&n.args).chain(n.options.iter().map(|o| &o.cond)) {
                let mut notes = vec![];
                let ink = expr_ink(source, &mut notes);
                if notes.is_empty() {
                    expressions.entry(ink::operand(&ink)).or_insert_with(|| source.clone());
                    expressions.entry(ink).or_insert_with(|| source.clone());
                }
            }
        }
        Text { functions: function_names(d), expressions }
    }

    fn own_name(&self, function: &str) -> Option<&String> {
        self.functions.iter().find(|(_, ink)| *ink == function).map(|(own, _)| own)
    }

    /// Puts the story's own names and forms in a node that was read from ink.
    fn give_back(&self, n: &mut Node) {
        if let Some(own) = self.own_name(&n.func) {
            n.func = own.clone();
        }
        for e in [&mut n.expr, &mut n.value].into_iter().chain(&mut n.args).chain(n.options.iter_mut().map(|o| &mut o.cond)) {
            *e = self.expressions.get(e.as_str()).cloned().unwrap_or_else(|| own_calls(e));
        }
    }

    /// What the ink text says of a node, links aside. `ours`: a node of the story, not one read from ink.
    fn says(&self, d: &Dialogue, n: &Node, ours: bool) -> String {
        let expression = |e: &str| if ours { expr_ink(e, &mut vec![]) } else { e.trim().to_string() };
        let or = |s: &str, usual: &str| if s.is_empty() { usual.to_string() } else { ink::tag(s) };
        let what = match n.ty {
            Ty::Line => {
                let tags = n.tags.split(',').map(|t| t.splitn(2, '=').map(ink::tag).collect::<Vec<_>>().join("="));
                let tags: Vec<String> = tags.filter(|t| !t.is_empty() && !t.starts_with('=')).collect();
                let look = [or(&n.expression, "neutral"), or(&n.side, "left"), tags.join(",")];
                format!("{}|{}|{}", speaker(d, n), look.join("|"), said(&n.text).join("\n"))
            }
            Ty::Choice => {
                let one = |o: &Opt| {
                    let cond = if o.cond.trim().is_empty() { String::new() } else { expression(&o.cond) };
                    format!("{}|{cond}|{}", said_words(&o.text), o.once)
                };
                n.options.iter().map(one).collect::<Vec<_>>().join("\n")
            }
            Ty::Condition => expression(&n.expr),
            Ty::Set => {
                let value = if ours { ink::set_value(n, &mut vec![]) } else { n.value.trim().to_string() };
                let step = |sign: &str| value.strip_prefix(&format!("{} {sign} ", n.variable)).filter(|_| n.op == "=").map(str::to_string);
                // The reader takes "x = x + 1" for "x += 1".
                let (op, value) = match (step("+"), step("-")) {
                    (Some(v), _) => ("+=", v),
                    (_, Some(v)) => ("-=", v),
                    _ => (n.op.as_str(), value),
                };
                format!("{}|{op}|{value}", n.variable)
            }
            Ty::Call => {
                let name = if ours { self.functions.get(&n.func).unwrap_or(&n.func) } else { &n.func };
                format!("{name}|{}", n.args.iter().map(|a| expression(a)).collect::<Vec<_>>().join("|"))
            }
            Ty::Jump => {
                let to = d.graph(&n.graph);
                let node = to.and_then(|g| g.node(&n.node)).filter(|t| t.ty != Ty::Jump);
                format!("{}|{}", to.map_or("", |g| g.name.as_str()), node.map_or(String::new(), |t| self.says(d, t, ours)))
            }
            Ty::Random => {
                let rolls = rolls(n);
                let all: i64 = rolls.iter().map(|r| r.1).sum();
                rolls.iter().map(|r| format!("{:.3}", r.1 as f64 / all as f64)).collect::<Vec<_>>().join("|")
            }
            Ty::Wait => num_text(n.seconds),
            Ty::Start | Ty::End | Ty::Comment => String::new(),
        };
        format!("{:?}|{what}", n.ty)
    }
}

/// An expression typed in ink, with Kiln's names for the functions both have.
fn own_calls(ink: &str) -> String {
    const NAMES: [(&str, &str); 6] =
        [("MAX", "max"), ("MIN", "min"), ("INT", "int"), ("FLOAT", "float"), ("FLOOR", "floor"), ("CEILING", "ceil")];
    let (mut out, mut word, mut quoted) = (String::new(), String::new(), false);
    for c in ink.chars() {
        if !quoted && (c.is_alphanumeric() || c == '_') {
            word.push(c);
            continue;
        }
        let own = NAMES.iter().find(|(name, _)| c == '(' && *name == word).map(|n| n.1);
        out += own.unwrap_or(&word);
        word.clear();
        quoted ^= c == '"';
        out.push(c);
    }
    out + &word
}

/// A line of several rows comes back as a node for each: joins them again, also when one of the rows was edited.
fn join_lines(now: &Dialogue, new: &mut Dialogue) {
    let who = |d: &Dialogue, n: &Node| (speaker(d, n), n.expression.clone(), n.side.clone());
    for old in &now.graphs {
        let Some(gi) = new.graphs.iter().position(|g| g.id == old.id) else { continue };
        let long = old.nodes.iter().filter(|n| n.ty == Ty::Line && n.text.lines().count() > 1);
        let long: Vec<(&Node, Vec<String>)> = long.map(|n| (n, said(&n.text))).collect();
        let mut joined: HashSet<&str> = HashSet::new();
        for edited in [0, 1] {
            for (n, rows) in &long {
                if joined.contains(n.id.as_str()) {
                    continue;
                }
                let g = &new.graphs[gi];
                let found = g.nodes.iter().find_map(|first| {
                    let run = run_of(g, first, rows.len())?;
                    let alike = run.iter().all(|r| who(new, r) == who(now, n)) && run[1..].iter().all(|r| r.tags.is_empty());
                    let other = run.iter().zip(rows).filter(|(r, row)| said_words(&r.text) != **row).count();
                    (alike && other == edited).then(|| run.iter().map(|r| r.id.clone()).collect::<Vec<_>>())
                });
                let Some(run) = found else { continue };
                joined.insert(&n.id);
                let text = run.iter().filter_map(|id| g.node(id)).map(|r| r.text.as_str()).collect::<Vec<_>>().join("\n");
                let text = if edited == 0 { n.text.clone() } else { text };
                let next = run.last().and_then(|id| g.node(id)).map_or(String::new(), |r| r.next.clone());
                let g = &mut new.graphs[gi];
                g.nodes.retain(|r| r.id == run[0] || !run.contains(&r.id));
                if let Some(first) = g.node_mut(&run[0]) {
                    (first.text, first.next) = (text, next);
                }
            }
        }
    }
}

/// `count` lines that follow each other, from `first`, with no other way into the later ones.
fn run_of<'a>(g: &'a Graph, first: &'a Node, count: usize) -> Option<Vec<&'a Node>> {
    let mut run = vec![first];
    while run.len() < count {
        let next = g.node(&run.last()?.next)?;
        let ways_in = g.nodes.iter().flat_map(|n| n.targets()).filter(|(_, to)| *to == next.id).count();
        if ways_in != 1 || run.iter().any(|r| r.id == next.id) {
            return None;
        }
        run.push(next);
    }
    run.iter().all(|n| n.ty == Ty::Line).then_some(run)
}

/// The node read from ink that stands for one of the story.
struct Pair {
    new: String,
    /// The text says of it what it said before.
    exact: bool,
}

/// Which node of `g` stands for which node of `old`: first those the text says the same of, then the others of a kind
/// in their order.
fn pair_up(now: &Dialogue, old: &Graph, new: &Dialogue, g: &Graph, text: &Text) -> HashMap<String, Pair> {
    let mut out = HashMap::from([(old.start.clone(), Pair { new: g.start.clone(), exact: true })]);
    let written = |n: &&Node| n.ty != Ty::Start && landing(now, old, &n.id).is_some_and(|l| l.id == n.id);
    let mut olds: Vec<(&Node, String)> = old.nodes.iter().filter(written).map(|n| (n, text.says(now, n, true))).collect();
    let mut rest = vec![];
    for n in g.nodes.iter().filter(|n| n.id != g.start) {
        let says = text.says(new, n, false);
        match olds.iter().position(|o| o.1 == says) {
            Some(i) => {
                out.insert(olds.remove(i).0.id.clone(), Pair { new: n.id.clone(), exact: true });
            }
            None => rest.push(n),
        }
    }
    // A jump is only its target: with another one it is another jump.
    for n in rest.into_iter().filter(|n| n.ty != Ty::Jump) {
        if let Some(i) = olds.iter().position(|o| o.0.ty == n.ty) {
            out.insert(olds.remove(i).0.id.clone(), Pair { new: n.id.clone(), exact: false });
        }
    }
    out
}

/// One conversation that the text changed.
fn blend(
    now: &Dialogue,
    old: &Graph,
    new: &Dialogue,
    g: &Graph,
    pairs: &HashMap<String, Pair>,
    kept_id: &HashMap<String, String>,
    text: &Text,
) -> Graph {
    let id_of = |id: &str| kept_id.get(id).cloned().unwrap_or_else(|| id.to_string());
    let mut out = Graph { nodes: vec![], name: g.name.clone(), ..old.clone() };
    let mut spare: Vec<&Node> = vec![];
    for o in &old.nodes {
        let Some((pair, n)) = pairs.get(&o.id).and_then(|p| Some((p, g.node(&p.new)?))) else {
            let unwritten = landing(now, old, &o.id).is_none_or(|l| l.id != o.id);
            if o.ty == Ty::Comment {
                out.nodes.push(o.clone());
            } else if unwritten || o.ty == Ty::Jump {
                spare.push(o);
            }
            continue;
        };
        let mut kept = if pair.exact {
            o.clone()
        } else {
            let mut kept = Node { id: o.id.clone(), x: o.x, y: o.y, parent: o.parent.clone(), bends: o.bends.clone(), ..n.clone() };
            text.give_back(&mut kept);
            kept
        };
        // A branch that is never taken is not in the text.
        let written: Vec<usize> =
            if pair.exact && o.ty == Ty::Random { rolls(o).iter().map(|r| r.0).collect() } else { (0..n.port_count()).collect() };
        for (i, new_port) in written.into_iter().zip(ports(n)) {
            let port = kept.port_id(i);
            let to = n.port_target(&new_port);
            let before = if i < o.port_count() { o.port_target(&port) } else { "" };
            let same = match (landing(now, old, before), g.node(to)) {
                (None, None) => true,
                (Some(a), Some(b)) => a.id == id_of(&b.id) || a.ty == Ty::Jump && text.says(now, a, true) == text.says(new, b, false),
                _ => false,
            };
            let to = if same { before.to_string() } else { id_of(to) };
            kept.set_port(&port, &to);
            if !same {
                kept.bends.remove(&port);
            }
        }
        let has = ports(&kept);
        kept.bends.retain(|port, _| has.contains(port));
        out.nodes.push(kept);
    }
    // What the text leaves out (an end, a step that is not filled in, a second jump to one place) stays while something
    // leads to it, or when nothing ever did.
    loop {
        let wanted = |s: &&Node| {
            let led = |g: &Graph| g.nodes.iter().any(|n| n.targets().any(|(_, to)| to == s.id));
            led(&out) || !led(old)
        };
        let Some(i) = spare.iter().position(wanted) else { break };
        out.nodes.push(spare.remove(i).clone());
    }
    out.nodes.sort_by_key(|n| old.nodes.iter().position(|o| o.id == n.id));
    let first_fresh = out.nodes.len();
    for n in g.nodes.iter().filter(|n| !kept_id.contains_key(&n.id)) {
        let mut n = n.clone();
        text.give_back(&mut n);
        for port in ports(&n) {
            let to = id_of(n.port_target(&port));
            n.set_port(&port, &to);
        }
        out.nodes.push(n);
    }
    for n in out.nodes.iter_mut().filter(|n| n.ty == Ty::Jump) {
        n.node = id_of(&n.node);
    }
    let ids: HashSet<String> = out.nodes.iter().map(|n| n.id.clone()).collect();
    for n in out.nodes.iter_mut().filter(|n| !ids.contains(&n.parent)) {
        n.parent.clear();
    }
    if first_fresh <= 1 {
        auto_layout(&mut out, &|n| (node_w(n.ty), node_h(n)));
    } else {
        for i in first_fresh..out.nodes.len() {
            place(&mut out, i);
        }
    }
    out
}

/// Puts the new node `at` to the right of the node that leads to it, or under everything, clear of the ones before it in
/// the list. Those after it have no place yet.
fn place(g: &mut Graph, at: usize) {
    let id = g.nodes[at].id.clone();
    let before = &g.nodes[..at];
    let from = before.iter().find_map(|n| n.targets().find(|(_, to)| *to == id).map(|(port, _)| (n, port)));
    let (x, y) = match from {
        Some((n, port)) => (n.x + node_w(n.ty) + BESIDE, n.y + port as f32 * BRANCH_STEP),
        None => {
            let left = before.iter().map(|n| n.x).fold(f32::INFINITY, f32::min);
            let foot = before.iter().map(|n| n.y + node_h(n)).fold(f32::NEG_INFINITY, f32::max);
            (left, foot + BESIDE)
        }
    };
    let n = &mut g.nodes[at];
    (n.x, n.y) = (x, y);
    move_clear(g, at);
}

/// Moves the node `at` down until it is clear of the ones before it in the list.
fn move_clear(g: &mut Graph, at: usize) {
    let others: Vec<egui::Rect> = g.nodes[..at].iter().map(node_rect).collect();
    let n = &mut g.nodes[at];
    while let Some(other) = others.iter().find(|r| r.intersects(node_rect(n))) {
        // Past the edge: rectangles that touch count as meeting.
        n.y = other.bottom() + BESIDE;
    }
}

/// The characters of the story, and those and the moods that the edit brought.
fn characters(now: &Dialogue, was: &Dialogue, new: &Dialogue) -> Vec<Character> {
    let mut out = now.characters.clone();
    for c in &new.characters {
        let Some(own) = out.iter_mut().find(|o| o.id == c.id) else {
            out.push(c.clone());
            continue;
        };
        let known = was.characters.iter().find(|w| w.id == c.id).map_or(&[][..], |w| w.portraits.as_slice());
        add_portraits(own, c, known);
    }
    out
}

/// Gives `own` the moods of `from` that are not `known`.
fn add_portraits(own: &mut Character, from: &Character, known: &[Portrait]) {
    for p in &from.portraits {
        if !own.portraits.iter().chain(known).any(|k| k.name == p.name) {
            own.portraits.push(p.clone());
        }
    }
}

fn functions(now: &Dialogue, new: &Dialogue, text: &Text) -> Vec<Func> {
    let mut out = now.functions.clone();
    let added = new.functions.iter().filter(|f| text.own_name(&f.name).is_none() && !now.functions.iter().any(|o| o.name == f.name));
    out.extend(added.cloned());
    out
}

fn variables(base: &Dialogue, new: &Dialogue) -> Vec<Var> {
    let own = |name: &str| base.variables.iter().find(|v| v.name == name);
    // The text declares every variable that is used, also those the story does not.
    let undeclared = ink::undeclared(base);
    let mut out: Vec<Var> = vec![];
    for v in new.variables.iter().filter(|v| own(&v.name).is_some() || !undeclared.contains(&v.name)) {
        let same = own(&v.name).filter(|o| ink::lit(&o.default_value()) == ink::lit(&v.default_value()));
        out.push(same.unwrap_or(v).clone());
    }
    out
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/story/tabs/dialogue/ink_merge/tests.rs"]
mod tests;
