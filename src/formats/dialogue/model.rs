use super::expr::V;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};

/// What a story's game file says it is, as its first key (docs/file-formats.md 2.12).
pub const KIND: &str = "story/ink";
/// The same for a .kdlg, the game file before Ink. Story still takes it in.
pub const OLD_KIND: &str = "story/dialogue";
pub const VERSION: u32 = 1;
/// Story's graph export (File > Export graphs), read back by Import.
pub const GRAPHS_KIND: &str = "story/graphs";

static COUNTER: AtomicU64 = AtomicU64::new(1);
fn b36(mut n: u64) -> String {
    if n == 0 {
        return "0".into();
    }
    let mut s = vec![];
    while n > 0 {
        s.push(b"0123456789abcdefghijklmnopqrstuvwxyz"[(n % 36) as usize]);
        n /= 36;
    }
    s.reverse();
    String::from_utf8(s).unwrap()
}
pub fn uid(prefix: &str) -> String {
    let c = COUNTER.fetch_add(1, Ordering::Relaxed);
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
    let mut x = t ^ c.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 30;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    format!("{prefix}{}{}", b36(c), &format!("{:0>3}", b36(x % 46656))[..3])
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Ty {
    #[default]
    Start,
    Line,
    Choice,
    Condition,
    Set,
    Call,
    Jump,
    Random,
    Wait,
    End,
    Comment,
}
pub const ADD_ORDER: [Ty; 10] =
    [Ty::Line, Ty::Choice, Ty::Condition, Ty::Set, Ty::Call, Ty::Jump, Ty::Random, Ty::Wait, Ty::End, Ty::Comment];
impl Ty {
    pub fn label(self) -> &'static str {
        match self {
            Ty::Start => "Start",
            Ty::Line => "Line",
            Ty::Choice => "Choice",
            Ty::Condition => "If",
            Ty::Set => "Set var",
            Ty::Call => "Call",
            Ty::Jump => "Jump",
            Ty::Random => "Random",
            Ty::Wait => "Wait",
            Ty::End => "End",
            Ty::Comment => "Note",
        }
    }
    pub fn desc(self) -> &'static str {
        match self {
            Ty::Start => "Where this conversation begins.",
            Ty::Line => "A character says something.",
            Ty::Choice => "Player picks one option.",
            Ty::Condition => "Branch on an expression.",
            Ty::Set => "Change a variable.",
            Ty::Call => "Call a custom function in your game.",
            Ty::Jump => "Go to another conversation.",
            Ty::Random => "Pick a branch by weight.",
            Ty::Wait => "Pause for some seconds.",
            Ty::End => "Finish the dialogue.",
            Ty::Comment => "A note for yourself (not exported to flow).",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Ty::Start => "start",
            Ty::Line => "line",
            Ty::Choice => "choice",
            Ty::Condition => "condition",
            Ty::Set => "set",
            Ty::Call => "call",
            Ty::Jump => "jump",
            Ty::Random => "random",
            Ty::Wait => "wait",
            Ty::End => "end",
            Ty::Comment => "comment",
        }
    }
    pub fn has_input(self) -> bool {
        self != Ty::Start && self != Ty::Comment
    }
}
pub const BBCODE: &[&str] = &[
    "b",
    "i",
    "u",
    "s",
    "code",
    "color",
    "bgcolor",
    "fgcolor",
    "font_size",
    "outline_size",
    "outline_color",
    "center",
    "left",
    "right",
    "fill",
    "url",
    "img",
    "wave",
    "shake",
    "tornado",
    "rainbow",
    "fade",
    "pulse",
    "table",
    "cell",
    "ul",
    "ol",
    "lb",
    "rb",
    "indent",
    "font",
    "hint",
    "p",
];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Opt {
    pub text: String,
    pub cond: String,
    pub next: String,
    pub once: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Group {
    pub name: String,
    pub members: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colour: Option<u8>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Out {
    pub weight: f64,
    pub next: String,
}
impl Default for Out {
    fn default() -> Self {
        Out { weight: 1.0, next: String::new() }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Node {
    pub id: String,
    #[serde(rename = "type")]
    pub ty: Ty,
    pub x: f32,
    pub y: f32,
    pub next: String,
    pub speaker: String,
    pub expression: String,
    pub text: String,
    pub side: String,
    pub tags: String,
    pub options: Vec<Opt>,
    pub expr: String,
    pub t: String,
    pub f: String,
    pub variable: String,
    pub op: String,
    pub value: String,
    #[serde(rename = "fn")]
    pub func: String,
    pub args: Vec<String>,
    pub graph: String,
    pub node: String,
    pub outs: Vec<Out>,
    pub seconds: f64,
    pub bends: BTreeMap<String, Vec<[f32; 2]>>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub parent: String,
}
impl Default for Node {
    fn default() -> Self {
        Node {
            id: String::new(),
            ty: Ty::Start,
            x: 0.0,
            y: 0.0,
            next: String::new(),
            speaker: String::new(),
            expression: "neutral".into(),
            text: String::new(),
            side: "left".into(),
            tags: String::new(),
            options: vec![],
            expr: String::new(),
            t: String::new(),
            f: String::new(),
            variable: String::new(),
            op: "=".into(),
            value: String::new(),
            func: String::new(),
            args: vec![],
            graph: String::new(),
            node: String::new(),
            outs: vec![],
            seconds: 1.0,
            bends: BTreeMap::new(),
            parent: String::new(),
        }
    }
}
impl Node {
    pub fn new(ty: Ty, x: f32, y: f32) -> Node {
        let mut n = Node { id: uid("n"), ty, x, y, ..Default::default() };
        match ty {
            Ty::Choice => {
                n.options =
                    vec![Opt { text: "Option 1".into(), ..Default::default() }, Opt { text: "Option 2".into(), ..Default::default() }]
            }
            Ty::Condition => n.expr = "true".into(),
            Ty::Set => n.value = "1".into(),
            Ty::Random => n.outs = vec![Out::default(), Out::default()],
            Ty::Comment => n.text = "Note…".into(),
            _ => {}
        }
        n
    }
    pub fn port_count(&self) -> usize {
        match self.ty {
            Ty::Start | Ty::Line | Ty::Set | Ty::Call | Ty::Wait => 1,
            Ty::Condition => 2,
            Ty::Choice => self.options.len(),
            Ty::Random => self.outs.len(),
            _ => 0,
        }
    }
    pub fn port_target(&self, port: &str) -> &str {
        match port {
            "next" => &self.next,
            "t" => &self.t,
            "f" => &self.f,
            p => {
                let i: usize = p[1..].parse().unwrap_or(usize::MAX);
                if p.starts_with('o') {
                    self.options.get(i).map(|o| o.next.as_str()).unwrap_or("")
                } else {
                    self.outs.get(i).map(|o| o.next.as_str()).unwrap_or("")
                }
            }
        }
    }
    pub fn set_port(&mut self, port: &str, v: &str) {
        match port {
            "next" => self.next = v.into(),
            "t" => self.t = v.into(),
            "f" => self.f = v.into(),
            p => {
                let i: usize = p[1..].parse().unwrap_or(usize::MAX);
                if p.starts_with('o') {
                    if let Some(o) = self.options.get_mut(i) {
                        o.next = v.into();
                    }
                } else if let Some(o) = self.outs.get_mut(i) {
                    o.next = v.into();
                }
            }
        }
    }
    pub fn targets(&self) -> impl Iterator<Item = (usize, &str)> + '_ {
        (0..self.port_count()).filter_map(move |i| {
            let t = match self.ty {
                Ty::Condition => {
                    if i == 0 {
                        &self.t
                    } else {
                        &self.f
                    }
                }
                Ty::Choice => &self.options[i].next,
                Ty::Random => &self.outs[i].next,
                _ => &self.next,
            };
            if t.is_empty() { None } else { Some((i, t.as_str())) }
        })
    }
    pub fn port_id(&self, i: usize) -> String {
        match self.ty {
            Ty::Condition => {
                if i == 0 {
                    "t".into()
                } else {
                    "f".into()
                }
            }
            Ty::Choice => format!("o{i}"),
            Ty::Random => format!("r{i}"),
            _ => "next".into(),
        }
    }
}
pub fn num_text(f: f64) -> String {
    if f.fract() == 0.0 && f.abs() < 1e15 { format!("{}", f as i64) } else { f.to_string() }
}
fn num_json(f: f64) -> Value {
    if f.fract() == 0.0 && f.abs() < 9e15 { json!(f as i64) } else { json!(f) }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Graph {
    pub id: String,
    pub name: String,
    pub start: String,
    pub nodes: Vec<Node>,
    pub groups: Vec<Group>,
}
impl Graph {
    pub fn new(name: &str) -> Graph {
        let s = Node::new(Ty::Start, 40.0, 60.0);
        Graph { id: uid("g"), name: name.into(), start: s.id.clone(), nodes: vec![s], groups: vec![] }
    }
    pub fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }
    pub fn node_mut(&mut self, id: &str) -> Option<&mut Node> {
        self.nodes.iter_mut().find(|n| n.id == id)
    }
    pub fn remove_node(&mut self, id: &str) {
        if self.node(id).is_none_or(|n| n.ty == Ty::Start) {
            return;
        }
        for m in &mut self.nodes {
            for i in 0..m.port_count() {
                let p = m.port_id(i);
                if m.port_target(&p) == id {
                    m.set_port(&p, "");
                }
            }
        }
        self.nodes.retain(|n| n.id != id);
        for g in &mut self.groups {
            g.members.retain(|x| x != id);
        }
        self.groups.retain(|g| !g.members.is_empty());
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Portrait {
    pub name: String,
    pub tex: Option<u32>,
}
impl Default for Portrait {
    fn default() -> Self {
        Portrait { name: "neutral".into(), tex: None }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Character {
    pub id: String,
    pub name: String,
    pub color: String,
    pub portraits: Vec<Portrait>,
}
impl Character {
    pub fn new(name: &str, color: &str) -> Character {
        Character { id: uid("c"), name: name.into(), color: color.into(), portraits: vec![Portrait::default()] }
    }
    /// Gives a mood its picture: in the slot of that name, else in the only slot while that is empty, else in a new one.
    pub fn set_portrait(&mut self, mood: &str, tex: u32) {
        let lone = self.portraits.len() == 1 && self.portraits[0].tex.is_none();
        match self.portraits.iter().position(|p| p.name == mood).or(lone.then_some(0)) {
            Some(i) => self.portraits[i] = Portrait { name: mood.into(), tex: Some(tex) },
            None => self.portraits.push(Portrait { name: mood.into(), tex: Some(tex) }),
        }
    }
}
/// `theme::GROUPS` for characters: those that follow each other are far apart on the colour wheel.
const COLOUR_ORDER: [usize; 8] = [0, 3, 6, 1, 4, 7, 2, 5];
fn de_default<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::String(s) => s,
        Value::Null => String::new(),
        o => o.to_string(),
    })
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Var {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: String,
    #[serde(deserialize_with = "de_default")]
    pub default: String,
}
impl Default for Var {
    fn default() -> Self {
        Var { name: String::new(), ty: "int".into(), default: "0".into() }
    }
}
impl Var {
    pub fn default_value(&self) -> V {
        match self.ty.as_str() {
            "int" => V::Int(self.default.trim().parse::<f64>().map(|f| f as i64).unwrap_or(0)),
            "float" => V::Float(self.default.trim().parse().unwrap_or(0.0)),
            "bool" => V::Bool(self.default == "true"),
            _ => V::Str(self.default.clone()),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Func {
    pub name: String,
    pub args: Vec<String>,
    pub description: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Dialogue {
    pub characters: Vec<Character>,
    pub graphs: Vec<Graph>,
    pub functions: Vec<Func>,
    pub variables: Vec<Var>,
}
impl Dialogue {
    pub fn drop_broken_links(&mut self) -> usize {
        let mut dropped = 0;
        for g in &mut self.graphs {
            let ids: std::collections::HashSet<String> = g.nodes.iter().map(|n| n.id.clone()).collect();
            for n in &mut g.nodes {
                for i in 0..n.port_count() {
                    let p = n.port_id(i);
                    let to = n.port_target(&p).to_string();
                    if !to.is_empty() && !ids.contains(&to) {
                        n.set_port(&p, "");
                        dropped += 1;
                    }
                }
            }
            if g.node(&g.start).is_none()
                && let Some(s) = g.nodes.iter().find(|n| n.ty == Ty::Start)
            {
                g.start = s.id.clone();
            }
            for grp in &mut g.groups {
                grp.members.retain(|m| ids.contains(m));
            }
            g.groups.retain(|grp| !grp.members.is_empty());
        }
        dropped
    }
    pub fn graph(&self, key: &str) -> Option<&Graph> {
        self.graphs.iter().find(|g| g.id == key || g.name == key)
    }
    pub fn character(&self, id: &str) -> Option<&Character> {
        if id.is_empty() { None } else { self.characters.iter().find(|c| c.id == id || c.name == id) }
    }
    /// The colour of the next new character's name: the one the fewest characters have, so names stay easy to tell
    /// apart. From the theme's groups, which all read well on Kiln's dark panels.
    pub fn next_colour(&self) -> String {
        let of = |i: usize| {
            let [r, g, b, _] = crate::theme::GROUPS[i].to_array();
            crate::util::color::rgb_hex([r, g, b])
        };
        let taken = |c: &str| self.characters.iter().filter(|x| x.color.eq_ignore_ascii_case(c)).count();
        COLOUR_ORDER.map(of).into_iter().min_by_key(|c| taken(c)).unwrap_or_default()
    }
    pub fn var_names(&self) -> Vec<String> {
        self.variables.iter().map(|v| v.name.clone()).collect()
    }
}

/// `s` with every run of anything but ASCII letters, digits, `_` and `-` as one `_`, none at the ends: the names Story's
/// exports use in games. "" when nothing is left.
pub fn plain_name(s: &str) -> String {
    crate::util::text::only(s, "_", |c| c.is_ascii_alphanumeric() || c == '_' || c == '-').trim_matches('_').to_string()
}
pub fn slug_s(s: &str) -> String {
    let name = plain_name(s).to_lowercase();
    if name.is_empty() { "x".into() } else { name }
}
/// Where the export keeps each portrait, by character and portrait. Names that look the same as file names get a number.
pub fn portrait_paths(d: &Dialogue) -> Vec<Vec<String>> {
    let mut used = std::collections::HashSet::new();
    let mut path = |ch: &Character, p: &Portrait| {
        let base = format!("{}_{}", slug_s(&ch.name), slug_s(&p.name));
        let mut name = base.clone();
        let mut k = 2;
        while !used.insert(name.clone()) {
            name = format!("{base}_{k}");
            k += 1;
        }
        format!("portraits/{name}.png")
    };
    d.characters.iter().map(|c| c.portraits.iter().map(|p| path(c, p)).collect()).collect()
}

fn node_data(n: &Node) -> Value {
    let mut m = Map::new();
    m.insert("id".into(), json!(n.id));
    m.insert("type".into(), json!(n.ty.name()));
    match n.ty {
        Ty::Start => {
            m.insert("next".into(), json!(n.next));
        }
        Ty::Line => {
            for (k, v) in [
                ("speaker", &n.speaker),
                ("expression", &n.expression),
                ("text", &n.text),
                ("side", &n.side),
                ("tags", &n.tags),
                ("next", &n.next),
            ] {
                m.insert(k.into(), json!(v));
            }
        }
        Ty::Choice => {
            m.insert(
                "options".into(),
                Value::Array(n.options.iter().map(|o| json!({"text": o.text, "cond": o.cond, "next": o.next, "once": o.once})).collect()),
            );
        }
        Ty::Condition => {
            m.insert("expr".into(), json!(n.expr));
            m.insert("t".into(), json!(n.t));
            m.insert("f".into(), json!(n.f));
        }
        Ty::Set => {
            m.insert("next".into(), json!(n.next));
            m.insert("variable".into(), json!(n.variable));
            m.insert("op".into(), json!(n.op));
            m.insert("value".into(), json!(n.value));
        }
        Ty::Call => {
            m.insert("next".into(), json!(n.next));
            m.insert("fn".into(), json!(n.func));
            m.insert("args".into(), json!(n.args));
        }
        Ty::Jump => {
            m.insert("graph".into(), json!(n.graph));
            m.insert("node".into(), json!(n.node));
        }
        Ty::Random => {
            m.insert(
                "outs".into(),
                Value::Array(
                    n.outs
                        .iter()
                        .map(|o| {
                            let mut e = Map::new();
                            e.insert("weight".into(), num_json(o.weight));
                            e.insert("next".into(), json!(o.next));
                            Value::Object(e)
                        })
                        .collect(),
                ),
            );
        }
        Ty::Wait => {
            m.insert("next".into(), json!(n.next));
            m.insert("seconds".into(), num_json(n.seconds));
        }
        Ty::End | Ty::Comment => {}
    }
    Value::Object(m)
}
/// The story as its game file holds it beside the ink: what the ink cannot say (who the characters are), and the nodes, for
/// what reads stories without playing them (Forge, and Story when it takes the file in).
pub fn story_data(d: &Dialogue, name: &str, has_image: &dyn Fn(u32) -> bool) -> Value {
    let chars: Vec<Value> = d
        .characters
        .iter()
        .zip(portrait_paths(d))
        .map(|(c, paths)| {
            let mut ports = Map::new();
            for (p, path) in c.portraits.iter().zip(paths) {
                if p.tex.is_some_and(has_image) {
                    ports.insert(p.name.clone(), json!(path));
                }
            }
            json!({"id": c.id, "name": c.name, "color": c.color, "portraits": Value::Object(ports)})
        })
        .collect();
    let vars: Vec<Value> = d
        .variables
        .iter()
        .map(|v| {
            let dv = match v.default_value() {
                V::Int(i) => json!(i),
                V::Float(f) => num_json(f),
                V::Bool(b) => json!(b),
                V::Str(s) => json!(s),
                V::Null => Value::Null,
            };
            json!({"name": v.name, "type": v.ty, "default": dv})
        })
        .collect();
    let funcs: Vec<Value> = d.functions.iter().map(|f| json!({"name": f.name, "args": f.args, "description": f.description})).collect();
    let graphs: Vec<Value> = d
        .graphs
        .iter()
        .map(|g| {
            let mut nodes = Map::new();
            for n in g.nodes.iter().filter(|n| n.ty != Ty::Comment) {
                nodes.insert(n.id.clone(), node_data(n));
            }
            json!({"id": g.id, "name": g.name, "start": g.start, "nodes": Value::Object(nodes)})
        })
        .collect();
    json!({"name": name, "characters": chars, "variables": vars, "functions": funcs, "graphs": graphs})
}
#[derive(Clone, Copy)]
pub struct Face<'a> {
    pub bg: &'a str,
    pub skin: &'a str,
    pub hair: &'a str,
    pub mood: &'a str,
    pub helmet: bool,
    pub beard: bool,
}
fn hex(c: &str) -> [u8; 4] {
    crate::util::color::parse_hex(c).unwrap_or([0, 0, 0, 255])
}
pub fn face_pixels(o: &Face) -> Vec<u8> {
    let mut px = vec![0u8; 32 * 32 * 4];
    let mut fill = |c: &str, x: usize, y: usize, w: usize, h: usize| {
        let col = hex(c);
        for yy in y..(y + h).min(32) {
            for xx in x..(x + w).min(32) {
                px[(yy * 32 + xx) * 4..][..4].copy_from_slice(&col);
            }
        }
    };
    fill(o.bg, 0, 0, 32, 32);
    fill(o.skin, 8, 6, 16, 20);
    fill(o.skin, 10, 26, 12, 6);
    fill(o.hair, 7, 3, 18, 6);
    fill(o.hair, 6, 6, 3, 10);
    fill(o.hair, 23, 6, 3, 10);
    if o.helmet {
        fill("#8a8f99", 6, 2, 20, 6);
        fill("#8a8f99", 14, 8, 4, 8);
        fill("#c9ccd4", 8, 3, 16, 1);
    }
    fill("#ffffff", 11, 14, 4, 3);
    fill("#ffffff", 17, 14, 4, 3);
    let ey = if o.mood == "happy" { 15 } else { 14 };
    fill("#1d1a15", 12, ey, 2, 2);
    fill("#1d1a15", 18, ey, 2, 2);
    if o.mood == "angry" {
        fill("#1d1a15", 10, 12, 5, 1);
        fill("#1d1a15", 17, 12, 5, 1);
        fill("#1d1a15", 14, 12, 2, 2);
        fill("#1d1a15", 16, 12, 2, 1);
    } else {
        fill("#1d1a15", 10, 12, 4, 1);
        fill("#1d1a15", 18, 12, 4, 1);
    }
    let mouth = if o.mood == "angry" { "#7a1f1f" } else { "#8a3b3b" };
    match o.mood {
        "happy" => {
            fill(mouth, 12, 21, 8, 1);
            fill(mouth, 11, 20, 1, 1);
            fill(mouth, 20, 20, 1, 1);
            fill(mouth, 13, 22, 6, 1);
        }
        "angry" => {
            fill(mouth, 12, 22, 8, 1);
            fill(mouth, 11, 23, 1, 1);
            fill(mouth, 20, 23, 1, 1);
        }
        "surprised" => fill(mouth, 14, 21, 4, 3),
        _ => fill(mouth, 13, 22, 6, 1),
    }
    if o.beard {
        fill(o.hair, 9, 22, 14, 4);
        fill(o.hair, 12, 24, 8, 3);
        fill(if o.mood == "happy" { "#8a3b3b" } else { "#1d1a15" }, 14, 22, 4, 1);
    }
    px
}
pub fn make_sample(d: &mut Dialogue, add_image: &mut dyn FnMut(&str, Vec<u8>) -> u32) -> String {
    let mut portraits = |who: &str, moods: [&str; 3], face: Face| -> Vec<Portrait> {
        let picture = |m: &str| face_pixels(&Face { mood: m, ..face });
        moods.iter().map(|m| Portrait { name: m.to_string(), tex: Some(add_image(&format!("{who}_{m}"), picture(m))) }).collect()
    };
    let mut brom = Character::new("Brom", &d.next_colour());
    let face = Face { bg: "#3b3f4a", skin: "#d9a679", hair: "#5a3a1e", mood: "", helmet: true, beard: true };
    brom.portraits = portraits("brom", ["neutral", "angry", "happy"], face);
    let bid = brom.id.clone();
    d.characters.push(brom);
    let mut mira = Character::new("Mira", &d.next_colour());
    let face = Face { bg: "#4a3b2f", skin: "#f0c8a0", hair: "#a8441a", mood: "", helmet: false, beard: false };
    mira.portraits = portraits("mira", ["neutral", "happy", "surprised"], face);
    let mid = mira.id.clone();
    d.characters.push(mira);
    for (n, t, def) in [("gold", "int", "10"), ("has_pass", "bool", "false"), ("trust", "int", "0")] {
        if !d.variables.iter().any(|v| v.name == n) {
            d.variables.push(Var { name: n.into(), ty: t.into(), default: def.into() });
        }
    }
    for (n, a, desc) in [
        ("play_sound", vec!["name"], "Play a sound effect"),
        ("give_item", vec!["item"], "Add an item to the inventory"),
        ("start_quest", vec!["id"], "Begin a quest"),
    ] {
        if !d.functions.iter().any(|f| f.name == n) {
            d.functions.push(Func { name: n.into(), args: a.into_iter().map(String::from).collect(), description: desc.into() });
        }
    }
    let mut g = Graph::new("Sample: The Gatekeeper");
    let mut m = Graph::new("Sample: Market");
    fn add(g: &mut Graph, ty: Ty, x: f32, y: f32, f: impl FnOnce(&mut Node)) -> String {
        let mut n = Node::new(ty, x, y);
        f(&mut n);
        let id = n.id.clone();
        g.nodes.push(n);
        id
    }
    let line = |sp: &str, ex: &str, tx: &str| {
        let (sp, ex, tx) = (sp.to_string(), ex.to_string(), tx.to_string());
        move |n: &mut Node| {
            n.speaker = sp;
            n.expression = ex;
            n.text = tx;
        }
    };
    let s = g.nodes[0].id.clone();
    g.nodes[0].y = 240.0;
    let l1 = add(&mut g, Ty::Line, 330.0, 240.0, line(&bid, "angry", "Halt! None pass the gate without a [b]pass[/b]."));
    let ch = add(&mut g, Ty::Choice, 620.0, 240.0, |n| {
        n.options = [("Show the pass", "has_pass"), ("Bribe him ({gold} gold)", "gold >= 5"), ("Sweet-talk him", ""), ("Leave", "")]
            .iter()
            .map(|(t, c)| Opt { text: t.to_string(), cond: c.to_string(), next: String::new(), once: false })
            .collect()
    });
    let show_l = add(&mut g, Ty::Line, 940.0, 40.0, line(&bid, "happy", "Ah, a proper pass. Welcome to the city!"));
    let bribe = add(&mut g, Ty::Set, 940.0, 240.0, |n| {
        n.variable = "gold".into();
        n.op = "-=".into();
        n.value = "5".into();
    });
    let snd = add(&mut g, Ty::Call, 1230.0, 240.0, |n| {
        n.func = "play_sound".into();
        n.args = vec!["\"coins\"".into()];
    });
    let bribe_l = add(&mut g, Ty::Line, 1520.0, 240.0, line(&bid, "neutral", "I saw nothing. You have {gold} gold left. Go on."));
    let rnd = add(&mut g, Ty::Random, 940.0, 440.0, |n| {
        n.outs = vec![Out { weight: 1.0, next: String::new() }, Out { weight: 2.0, next: String::new() }]
    });
    let charm = add(&mut g, Ty::Line, 1230.0, 440.0, line(&bid, "happy", "Ha! You have a silver tongue. [shake]Fine[/shake], in you go."));
    let trust = add(&mut g, Ty::Set, 1520.0, 440.0, |n| {
        n.variable = "trust".into();
        n.op = "+=".into();
        n.value = "1".into();
    });
    let rude = add(&mut g, Ty::Line, 1230.0, 640.0, line(&bid, "angry", "Flattery gets you nowhere!"));
    let cond = add(&mut g, Ty::Condition, 1810.0, 340.0, |n| n.expr = "trust >= 1 or gold < 5".into());
    let give = add(&mut g, Ty::Call, 2100.0, 40.0, |n| {
        n.func = "give_item".into();
        n.args = vec!["\"city_map\"".into()];
    });
    let mid_graph = m.id.clone();
    let to_m = add(&mut g, Ty::Jump, 2390.0, 40.0, |n| n.graph = mid_graph);
    let bye = add(&mut g, Ty::Line, 2100.0, 640.0, line(&bid, "neutral", "Move along, then."));
    let end = add(&mut g, Ty::End, 2390.0, 640.0, |_| {});
    add(&mut g, Ty::Comment, 330.0, 440.0, |n| {
        n.text = "Branches: show pass / bribe / sweet-talk (random) / leave.\nConditions use variables: gold, has_pass, trust.".into()
    });
    let w = |g: &mut Graph, id: &str, port: &str, to: &str| g.node_mut(id).unwrap().set_port(port, to);
    w(&mut g, &s, "next", &l1);
    w(&mut g, &l1, "next", &ch);
    for (i, t) in [&show_l, &bribe, &rnd, &bye].iter().enumerate() {
        w(&mut g, &ch, &format!("o{i}"), t);
    }
    for (a, b) in [
        (&show_l, &give),
        (&bribe, &snd),
        (&snd, &bribe_l),
        (&bribe_l, &cond),
        (&charm, &trust),
        (&trust, &cond),
        (&rude, &bye),
        (&give, &to_m),
        (&bye, &end),
    ] {
        w(&mut g, a, "next", b);
    }
    w(&mut g, &rnd, "r0", &charm);
    w(&mut g, &rnd, "r1", &rude);
    w(&mut g, &cond, "t", &give);
    w(&mut g, &cond, "f", &bye);
    let m0 = m.nodes[0].id.clone();
    let m1 =
        add(&mut m, Ty::Line, 300.0, 60.0, line(&mid, "surprised", "Oh! A traveller from beyond the gate. You have {gold} gold, yes?"));
    let m2 = add(&mut m, Ty::Line, 600.0, 60.0, line(&mid, "happy", "Everything here is half price for friends of Brom."));
    let m3 = add(&mut m, Ty::End, 900.0, 60.0, |_| {});
    w(&mut m, &m0, "next", &m1);
    w(&mut m, &m1, "next", &m2);
    w(&mut m, &m2, "next", &m3);
    let gid = g.id.clone();
    d.graphs.push(g);
    d.graphs.push(m);
    gid
}

pub fn dock(g: &mut Graph, height_of: &dyn Fn(&Node) -> f32) -> bool {
    let mut moved = false;
    for _ in 0..8 {
        let mut again = false;
        for i in 0..g.nodes.len() {
            if g.nodes[i].parent.is_empty() {
                continue;
            }
            let id = g.nodes[i].id.clone();
            let parent = g.nodes[i].parent.clone();
            let spot = g
                .nodes
                .iter()
                .find(|p| p.id == parent && p.id != id && p.targets().any(|(_, t)| t == id))
                .map(|p| (p.x, p.y + height_of(p) + DOCK_GAP));
            let earlier = g.nodes[..i].iter().any(|o| o.parent == parent && !parent.is_empty());
            match spot.filter(|_| !earlier) {
                Some((x, y)) => {
                    if (g.nodes[i].x - x).abs() > 0.5 || (g.nodes[i].y - y).abs() > 0.5 {
                        g.nodes[i].x = x;
                        g.nodes[i].y = y;
                        again = true;
                        moved = true;
                    }
                }
                None => {
                    g.nodes[i].parent.clear();
                    moved = true;
                }
            }
        }
        if !again {
            break;
        }
    }
    moved
}
pub const DOCK_GAP: f32 = 10.0;
pub fn children(g: &Graph, id: &str) -> Vec<String> {
    let mut out = vec![];
    let mut at = id.to_string();
    for _ in 0..16 {
        let Some(next) = g.nodes.iter().find(|n| n.parent == at) else { break };
        if out.contains(&next.id) {
            break;
        }
        out.push(next.id.clone());
        at = next.id.clone();
    }
    out
}
pub fn asked_by<'a>(d: &'a Dialogue, g: &'a Graph, id: &str) -> Option<(Option<&'a Character>, &'a Node)> {
    let mut at = id.to_string();
    for _ in 0..8 {
        let before = g.nodes.iter().find(|n| n.targets().any(|(_, t)| t == at))?;
        if before.ty == Ty::Line {
            return Some((d.character(&before.speaker), before));
        }
        at = before.id.clone();
    }
    None
}

/// Lays the conversation out in columns by distance from Start, with a gap between every node (`size_of` is width, height).
pub fn auto_layout(g: &mut Graph, size_of: &dyn Fn(&Node) -> (f32, f32)) {
    const GAP_X: f32 = 46.0;
    const GAP_Y: f32 = 28.0;
    let mut depth: std::collections::HashMap<String, i32> = std::collections::HashMap::new();
    let mut q = std::collections::VecDeque::new();
    depth.insert(g.start.clone(), 0);
    q.push_back(g.start.clone());
    while let Some(id) = q.pop_front() {
        let Some(n) = g.node(&id) else { continue };
        let d = depth[&id];
        let ts: Vec<String> = n.targets().map(|(_, t)| t.to_string()).collect();
        for t in ts {
            if g.node(&t).is_some() && !depth.contains_key(&t) {
                depth.insert(t.clone(), d + 1);
                q.push_back(t);
            }
        }
    }
    let mut max_d = depth.values().copied().max().unwrap_or(0).max(0);
    let mut cols: BTreeMap<i32, Vec<usize>> = BTreeMap::new();
    for (i, n) in g.nodes.iter().enumerate() {
        // Docked nodes move with the node above them, not into a column of their own.
        if n.ty == Ty::Comment || !n.parent.is_empty() {
            continue;
        }
        let d = depth.get(&n.id).copied().unwrap_or_else(|| {
            max_d += 1;
            max_d
        });
        cols.entry(d).or_default().push(i);
    }
    let (mut x, mut bottom) = (40.0f32, 40.0f32);
    for ns in cols.into_values() {
        let (mut y, mut wide) = (40.0f32, 0.0f32);
        for i in ns {
            let (w, h) = size_of(&g.nodes[i]);
            (g.nodes[i].x, g.nodes[i].y) = (x, y);
            wide = wide.max(w);
            y += h;
            for child in children(g, &g.nodes[i].id) {
                if let Some(c) = g.node_mut(&child) {
                    let (w, h) = size_of(c);
                    (c.x, c.y) = (x, y + DOCK_GAP);
                    wide = wide.max(w);
                    y += DOCK_GAP + h;
                }
            }
            bottom = bottom.max(y);
            y += GAP_Y;
        }
        x += wide + GAP_X;
    }
    let mut y = bottom + GAP_Y;
    for n in g.nodes.iter_mut().filter(|n| n.ty == Ty::Comment && n.parent.is_empty()) {
        (n.x, n.y) = (40.0, y);
        y += size_of(n).1 + GAP_Y;
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/formats/dialogue/model/tests.rs"]
mod tests;
