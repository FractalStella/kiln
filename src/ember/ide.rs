use super::{ast::*, lex::*, names, parse, parse_lenient};
use std::{cell::RefCell, collections::{HashMap, HashSet}};

#[derive(Clone, Debug, Default)]
pub struct Method { pub n: String, pub args: Vec<String>, pub r: String, pub stat: bool, pub virt: bool }
#[derive(Clone, Debug, Default)]
pub struct ClassInfo { pub parent: String, pub methods: Vec<Method>, pub props: Vec<(String, String)>, pub signals: Vec<(String, Vec<String>)>, pub consts: Vec<String> }

#[derive(Default)]
pub struct Db { pub info: HashMap<String, ClassInfo>, pub parents: HashMap<String, String>, pub needed: RefCell<Vec<String>>, pub user_classes: HashMap<String, String>, pub autoloads: HashSet<String> }

impl Db {
    pub fn new() -> Db { Db { parents: names::class_parents(), ..Default::default() } }
    pub fn want(&self, c: &str) { if !self.info.contains_key(c) && self.parents.contains_key(c) { let mut n = self.needed.borrow_mut(); if !n.iter().any(|x| x == c) { n.push(c.to_string()); } } }
    pub fn chain(&self, class: &str) -> Vec<String> { let mut v = vec![]; let mut c = class.to_string(); let mut guard = 0; loop { if c.is_empty() || guard > 40 { break; } v.push(c.clone()); guard += 1; c = self.parents.get(&c).cloned().or_else(|| self.user_classes.get(&c).cloned()).unwrap_or_default(); } v }
    pub fn method(&self, class: &str, name: &str) -> Option<(String, Method)> { for c in self.chain(class) { self.want(&c); if let Some(i) = self.info.get(&c) { if let Some(m) = i.methods.iter().find(|m| m.n == name) { return Some((c, m.clone())); } } } None }
    pub fn prop(&self, class: &str, name: &str) -> Option<(String, String)> { for c in self.chain(class) { self.want(&c); if let Some(i) = self.info.get(&c) { if let Some(p) = i.props.iter().find(|p| p.0 == name) { return Some((c, p.1.clone())); } } } None }
    pub fn has_member(&self, class: &str, name: &str) -> bool { for c in self.chain(class) { self.want(&c); if let Some(i) = self.info.get(&c) { if i.methods.iter().any(|m| m.n == name) || i.props.iter().any(|p| p.0 == name) || i.signals.iter().any(|s| s.0 == name) || i.consts.iter().any(|k| k == name) { return true; } } } false }
    pub fn loaded(&self, class: &str) -> bool { self.chain(class).iter().all(|c| self.info.contains_key(c) || (!self.parents.contains_key(c) && !self.user_classes.contains_key(c))) }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SymKind { Var, Const, Func, Signal, Enum, EnumVal, Class, Param, Local }

#[derive(Clone, Debug)]
pub struct Sym { pub name: String, pub kind: SymKind, pub ty: Option<String>, pub line: u32, pub col: u32, pub detail: String }

#[derive(Default, Debug)]
pub struct Syms { pub extends: String, pub class_name: Option<String>, pub members: Vec<Sym>, pub funcs: Vec<(String, u32, u32)> }

pub const BUILTIN_FUNCS: &[(&str, &str)] = &[("print", "print(...)"), ("prints", "prints(...)"), ("printt", "printt(...)"), ("print_rich", "print_rich(...)"), ("printerr", "printerr(...)"), ("push_error", "push_error(...)"), ("push_warning", "push_warning(...)"), ("range", "range(...) -> Array"), ("len", "len(var) -> int"), ("str", "str(...) -> String"), ("int", "int(x) -> int"), ("float", "float(x) -> float"), ("bool", "bool(x) -> bool"), ("preload", "preload(path)"), ("load", "load(path) -> Resource"), ("assert", "assert(cond, msg)"), ("abs", "abs(x)"), ("absf", "absf(x) -> float"), ("absi", "absi(x) -> int"), ("sign", "sign(x)"), ("min", "min(a, b)"), ("max", "max(a, b)"), ("clamp", "clamp(v, min, max)"), ("clampf", "clampf(v, min, max) -> float"), ("clampi", "clampi(v, min, max) -> int"), ("lerp", "lerp(from, to, weight)"), ("lerpf", "lerpf(from, to, weight) -> float"), ("lerp_angle", "lerp_angle(from, to, weight) -> float"), ("move_toward", "move_toward(from, to, delta) -> float"), ("sin", "sin(x) -> float"), ("cos", "cos(x) -> float"), ("tan", "tan(x) -> float"), ("atan2", "atan2(y, x) -> float"), ("sqrt", "sqrt(x) -> float"), ("pow", "pow(base, exp) -> float"), ("floor", "floor(x)"), ("ceil", "ceil(x)"), ("round", "round(x)"), ("floori", "floori(x) -> int"), ("ceili", "ceili(x) -> int"), ("roundi", "roundi(x) -> int"), ("snapped", "snapped(x, step)"), ("randf", "randf() -> float"), ("randi", "randi() -> int"), ("randf_range", "randf_range(from, to) -> float"), ("randi_range", "randi_range(from, to) -> int"), ("randomize", "randomize()"), ("deg_to_rad", "deg_to_rad(deg) -> float"), ("rad_to_deg", "rad_to_deg(rad) -> float"), ("wrapf", "wrapf(v, min, max) -> float"), ("wrapi", "wrapi(v, min, max) -> int"), ("smoothstep", "smoothstep(from, to, x) -> float"), ("remap", "remap(v, istart, istop, ostart, ostop) -> float"), ("is_instance_valid", "is_instance_valid(obj) -> bool"), ("is_equal_approx", "is_equal_approx(a, b) -> bool"), ("is_zero_approx", "is_zero_approx(x) -> bool"), ("typeof", "typeof(var) -> int"), ("type_string", "type_string(type) -> String"), ("var_to_str", "var_to_str(v) -> String"), ("str_to_var", "str_to_var(s) -> Variant"), ("error_string", "error_string(err) -> String"), ("hash", "hash(v) -> int"), ("inverse_lerp", "inverse_lerp(from, to, weight) -> float"), ("sinh", "sinh(x)"), ("log", "log(x)"), ("exp", "exp(x)"), ("fmod", "fmod(x, y)"), ("posmod", "posmod(x, y)"), ("seed", "seed(s)"), ("instance_from_id", "instance_from_id(id) -> Object"), ("convert", "convert(v, type)"), ("is_nan", "is_nan(x) -> bool"), ("is_inf", "is_inf(x) -> bool")];
pub const GLOBAL_CONSTS: &[&str] = &["PI", "TAU", "INF", "NAN", "null", "true", "false", "self", "super", "OK", "FAILED", "ERR_UNAVAILABLE", "KEY_ESCAPE", "KEY_SPACE", "KEY_ENTER", "KEY_TAB", "KEY_LEFT", "KEY_RIGHT", "KEY_UP", "KEY_DOWN", "MOUSE_BUTTON_LEFT", "MOUSE_BUTTON_RIGHT", "MOUSE_BUTTON_MIDDLE", "TYPE_INT", "TYPE_FLOAT", "TYPE_STRING", "TYPE_OBJECT", "TYPE_ARRAY", "TYPE_DICTIONARY", "TYPE_BOOL", "TYPE_NIL", "TYPE_VECTOR2", "TYPE_VECTOR3", "HORIZONTAL", "VERTICAL"];
pub const KEYWORDS_GD: &[&str] = &["if", "elif", "else", "for", "while", "match", "break", "continue", "pass", "return", "class", "class_name", "extends", "is", "in", "as", "self", "signal", "func", "static", "const", "enum", "var", "await", "yield", "assert", "breakpoint", "preload", "and", "or", "not", "true", "false", "null", "super", "void"];
pub const KEYWORDS_CS: &[&str] = &["if", "else", "for", "foreach", "while", "switch", "case", "default", "break", "continue", "return", "class", "new", "is", "in", "as", "this", "base", "signal", "static", "const", "enum", "var", "await", "public", "private", "override", "void", "int", "float", "bool", "string", "true", "false", "null", "using"];

pub fn symbols(s: &Script) -> Syms {
    let mut y = Syms { extends: "RefCounted".into(), ..Default::default() };
    fn walk(items: &[Item], y: &mut Syms, top: bool) {
        for it in items { match it {
            Item::Extends(e) if top => y.extends = e.clone(), Item::ClassName(n) if top => y.class_name = Some(n.clone()),
            Item::Var(v) => y.members.push(Sym { name: v.name.clone(), kind: if v.kind == VarKind::Const { SymKind::Const } else { SymKind::Var }, ty: v.ty.clone().filter(|t| t != ":="), line: v.line, col: v.col, detail: format!("{}{}", if v.kind == VarKind::Const { "const " } else { "var " }, v.ty.clone().filter(|t| t != ":=").map(|t| format!("{}: {}", v.name, t)).unwrap_or_else(|| v.name.clone())) }),
            Item::Func(f) => { y.funcs.push((f.name.clone(), f.line, f.end_line)); y.members.push(Sym { name: f.name.clone(), kind: SymKind::Func, ty: f.ret.clone(), line: f.line, col: f.col, detail: format!("func {}({}){}", f.name, f.params.iter().map(|p| match (&p.ty, &p.default) { (Some(t), _) => format!("{}: {}", p.name, t), _ => p.name.clone() }).collect::<Vec<_>>().join(", "), f.ret.as_ref().map(|r| format!(" -> {r}")).unwrap_or_default()) }); }
            Item::Signal(g) => y.members.push(Sym { name: g.name.clone(), kind: SymKind::Signal, ty: Some("Signal".into()), line: g.line, col: g.col, detail: format!("signal {}({})", g.name, g.params.iter().map(|p| p.name.clone()).collect::<Vec<_>>().join(", ")) }),
            Item::Enum(e) => { if let Some(n) = &e.name { y.members.push(Sym { name: n.clone(), kind: SymKind::Enum, ty: None, line: e.line, col: 0, detail: format!("enum {n}") }); } for (n, _) in &e.items { y.members.push(Sym { name: n.clone(), kind: SymKind::EnumVal, ty: Some("int".into()), line: e.line, col: 0, detail: format!("enum value {n}") }); } }
            Item::Inner(i) => { y.members.push(Sym { name: i.name.clone(), kind: SymKind::Class, ty: None, line: i.line, col: 0, detail: format!("class {}", i.name) }); walk(&i.items, y, false); }
            _ => {}
        } }
    }
    walk(&s.items, &mut y, true); y
}

fn lit_type(e: &Expr) -> Option<String> { Some(match e { Expr::Num(n) => if n.contains('.') || n.contains(['e', 'E']) && !n.starts_with("0x") { "float".into() } else { "int".into() }, Expr::Str(_) => "String".into(), Expr::Bool(_) => "bool".into(), Expr::Array(_) => "Array".into(), Expr::Dict(_) => "Dictionary".into(), Expr::NodePath(_) => "Node".into(), Expr::Call(c, _) => match &**c { Expr::Ident(n, _) if names::is_type(n) => n.clone(), _ => return None }, Expr::As(_, t) => t.clone(), _ => return None }) }

pub struct Scope<'a> { pub syms: &'a Syms, pub locals: Vec<Sym>, pub db: &'a Db, pub style: Style }

pub fn locals_at(s: &Script, line: u32) -> Vec<Sym> {
    let mut out = vec![];
    fn stmts(v: &[Stmt], upto: u32, out: &mut Vec<Sym>) { for st in v { if st.line > upto { break; } match &st.kind {
        SK::Var(d) => out.push(Sym { name: d.name.clone(), kind: SymKind::Local, ty: d.ty.clone().filter(|t| t != ":=").or_else(|| d.init.as_ref().and_then(lit_type)), line: d.line, col: d.col, detail: format!("var {}", d.name) }),
        SK::For(n, t, it, b) => { out.push(Sym { name: n.clone(), kind: SymKind::Local, ty: t.clone().or_else(|| if let Expr::Call(c, _) = it { if matches!(&**c, Expr::Ident(r, _) if r == "range") { Some("int".into()) } else { None } } else { None }), line: st.line, col: 0, detail: format!("for {n}") }); stmts(b, upto, out); }
        SK::If(arms, els) => { for (_, b) in arms { stmts(b, upto, out); } if let Some(b) = els { stmts(b, upto, out); } } SK::While(_, b) => stmts(b, upto, out),
        SK::Match(_, arms) => for (_, b) in arms { stmts(b, upto, out); }, _ => {} } } }
    fn items(its: &[Item], line: u32, out: &mut Vec<Sym>) { for it in its { match it { Item::Func(f) if f.line <= line && line <= f.end_line.max(f.line) => { for p in &f.params { out.push(Sym { name: p.name.clone(), kind: SymKind::Param, ty: p.ty.clone(), line: f.line, col: 0, detail: format!("param {}", p.name) }); } stmts(&f.body, line, out); } Item::Inner(i) => items(&i.items, line, out), _ => {} } } }
    items(&s.items, line, &mut out); out
}

fn base_name(style: Style, n: &str) -> String { if style == Style::Cs { names::to_snake(n) } else { n.to_string() } }

impl Scope<'_> {
    fn find_local(&self, n: &str) -> Option<&Sym> { self.locals.iter().rev().find(|s| s.name == n) }
    fn find_member(&self, n: &str) -> Option<&Sym> { self.syms.members.iter().find(|s| s.name == n || (self.style == Style::Cs && base_name(self.style, &s.name) == base_name(self.style, n))) }
    pub fn ident_type(&self, n: &str) -> Option<String> {
        if n == "self" || n == "this" { return Some(self.syms.class_name.clone().unwrap_or_else(|| self.syms.extends.clone())); }
        if let Some(l) = self.find_local(n) { return l.ty.clone(); }
        if let Some(m) = self.find_member(n) { return m.ty.clone(); }
        let sn = base_name(self.style, n);
        if let Some((_, t)) = self.db.prop(&self.syms.extends, &sn) { return Some(t); }
        if let Some((_, m)) = self.db.method(&self.syms.extends, &sn) { return Some(m.r); }
        if names::is_type(n) { return Some(format!("class:{n}")); }
        None
    }
    pub fn expr_type(&self, e: &Expr) -> Option<String> {
        match e {
            Expr::Ident(n, _) => self.ident_type(n), Expr::SelfE => self.ident_type("self"),
            Expr::Member(b, n, _) => { let bt = self.expr_type(b)?; let sn = base_name(self.style, n); if let Some(c) = bt.strip_prefix("class:") { if self.db.has_member(c, &sn) || true { return None.or_else(|| self.db.method(c, &sn).map(|m| m.1.r).filter(|r| !r.is_empty())).or_else(|| self.db.prop(c, &sn).map(|p| p.1)); } } self.db.prop(&bt, &sn).map(|p| p.1).or_else(|| self.db.method(&bt, &sn).map(|m| m.1.r)).or_else(|| vec2_field(&bt, &sn)) }
            Expr::Call(c, _) => match &**c { Expr::Ident(n, _) => { if let Some(m) = self.find_member(n) { return m.ty.clone(); } if names::is_type(n) { return Some(n.clone()); } if n == "get_node" || n == "get_node_or_null" { return Some("Node".into()); } self.db.method(&self.syms.extends, &base_name(self.style, n)).map(|m| m.1.r) } Expr::Member(b, n, _) => { let bt = self.expr_type(b)?; let sn = base_name(self.style, n); let c = bt.strip_prefix("class:").unwrap_or(&bt).to_string(); self.db.method(&c, &sn).map(|m| m.1.r).filter(|r| !r.is_empty()) } _ => None },
            Expr::As(_, t) => Some(t.clone()), Expr::NodePath(_) | Expr::Unique(_) => Some("Node".into()),
            Expr::Index(a, _) => { let t = self.expr_type(a)?; if let Some(x) = t.strip_prefix("Array[").and_then(|x| x.strip_suffix(']')) { return Some(x.to_string()); } if let Some(e) = packed_element(&t) { return Some(e.into()); } if t.starts_with("Vector") { Some("float".into()) } else { None } }
            o => lit_type(o),
        }
    }
}
fn vec2_field(t: &str, f: &str) -> Option<String> { match t { "Vector2" | "Vector3" | "Vector4" | "Color" | "Quaternion" if f.len() == 1 || matches!(f, "r" | "g" | "b" | "a") => Some("float".into()), "Vector2i" | "Vector3i" if f.len() == 1 => Some("int".into()), _ => None } }

// ---------------- lint
pub fn lint(src: &str, style: Style, db: &Db, extra: &[String]) -> Vec<Diag> {
    let mut out = vec![];
    let (mut script, syntax) = parse_lenient(src, style); out.extend(syntax.into_iter().take(6));
    if style == Style::Cs { names::cs_to_gd(&mut script); }
    let syms = symbols(&script); let known_extra: HashSet<&str> = extra.iter().map(|s| s.as_str()).collect();
    let mut seen: HashMap<String, u32> = HashMap::new();
    for m in &syms.members { if matches!(m.kind, SymKind::Var | SymKind::Const | SymKind::Func | SymKind::Signal) { if let Some(_l) = seen.insert(m.name.clone(), m.line) { out.push(Diag { line: m.line, col: m.col, end: m.col + m.name.len() as u32, msg: format!("'{}' is already declared in this script", m.name), warn: false }); } } }
    let consts: HashSet<&str> = syms.members.iter().filter(|m| m.kind == SymKind::Const).map(|m| m.name.as_str()).collect();
    let funcs: HashMap<&str, &Func> = script.items.iter().filter_map(|i| if let Item::Func(f) = i { Some((f.name.as_str(), f)) } else { None }).collect();
    struct L<'a> { out: &'a mut Vec<Diag>, syms: &'a Syms, db: &'a Db, locals: Vec<(String, u32, u32, bool, bool)>, consts: &'a HashSet<&'a str>, funcs: &'a HashMap<&'a str, &'a Func>, extra: &'a HashSet<&'a str>, style: Style, scope_depth: Vec<usize> }
    impl L<'_> {
        fn known(&self, n: &str) -> bool { self.locals.iter().any(|l| l.0 == n) || self.syms.members.iter().any(|m| m.name == n) || n.is_empty() || names::is_type(n) || BUILTIN_FUNCS.iter().any(|f| f.0 == n) || GLOBAL_CONSTS.contains(&n) || names::is_utility_function(n) || names::is_global_const(n) || self.db.has_member(&self.syms.extends, n) || self.db.user_classes.contains_key(n) || self.db.autoloads.contains(n) || self.extra.contains(n) || !self.db.loaded(&self.syms.extends) || self.syms.class_name.as_deref() == Some(n) }
        fn use_local(&mut self, n: &str) { if let Some(l) = self.locals.iter_mut().rev().find(|l| l.0 == n) { l.3 = true; } }
        fn expr(&mut self, e: &Expr) {
            match e {
                Expr::Ident(n, p) => { self.use_local(n); if !self.known(n) { self.out.push(Diag { line: p.line, col: p.col, end: p.col + n.chars().count() as u32, msg: format!("Unknown identifier '{n}'"), warn: true }); } }
                Expr::Member(b, _, _) => self.expr(b),
                Expr::Call(c, a) => { if let Expr::Ident(n, p) = &**c { if let Some(f) = self.funcs.get(n.as_str()) { let req = f.params.iter().filter(|x| x.default.is_none()).count(); if a.len() < req || a.len() > f.params.len() { self.out.push(Diag { line: p.line, col: p.col, end: p.col + n.len() as u32, msg: format!("'{}' takes {} argument{} but {} given", n, if req == f.params.len() { req.to_string() } else { format!("{req} to {}", f.params.len()) }, if f.params.len() == 1 { "" } else { "s" }, a.len()), warn: false }); } } } self.expr(c); for x in a { self.expr(x); } }
                Expr::Index(a, b) | Expr::Binary(a, _, b) => { self.expr(a); self.expr(b); } Expr::Unary(_, a) | Expr::As(a, _) | Expr::Is(a, _) | Expr::Await(a) => self.expr(a),
                Expr::Ternary(a, b, c) => { self.expr(a); self.expr(b); self.expr(c); } Expr::Array(v) => for x in v { self.expr(x); }, Expr::Dict(v) => for (k, x) in v { self.expr(k); self.expr(x); },
                Expr::Lambda(ps, b) => { let n0 = self.locals.len(); for p in ps { self.locals.push((p.name.clone(), 0, 0, true, true)); } self.stmts(b); self.locals.truncate(n0); }
                _ => {}
            }
        }
        fn pop_scope(&mut self, n0: usize) { while self.locals.len() > n0 { if let Some(l) = self.locals.pop() { if !l.3 && !l.0.starts_with('_') && l.2 > 0 { self.out.push(Diag { line: l.1, col: l.2 - 1, end: l.2 - 1 + l.0.chars().count() as u32, msg: format!("Unused {} '{}'", if l.4 { "parameter" } else { "variable" }, l.0), warn: true }); } } } }
        fn stmts(&mut self, v: &[Stmt]) {
            let n0 = self.locals.len(); let mut dead = false;
            for s in v {
                if dead && !matches!(s.kind, SK::Comment(_) | SK::Blank) { self.out.push(Diag { line: s.line, col: 0, end: 60, msg: "Unreachable code".into(), warn: true }); dead = false; }
                match &s.kind {
                    SK::Expr(e) => self.expr(e),
                    SK::Var(d) => { if let Some(i) = &d.init { self.expr(i); } if self.syms.members.iter().any(|m| m.name == d.name) { self.out.push(Diag { line: d.line, col: d.col, end: d.col + d.name.len() as u32, msg: format!("'{}' shadows a member of the script", d.name), warn: true }); } self.locals.push((d.name.clone(), d.line, d.col + 1, d.kind == VarKind::Const, false)); }
                    SK::Assign(a, _, b) => { if let Expr::Ident(n, p) = a { if self.consts.contains(n.as_str()) && !self.locals.iter().any(|l| &l.0 == n) { self.out.push(Diag { line: p.line, col: p.col, end: p.col + n.len() as u32, msg: format!("Cannot assign to the constant '{n}'"), warn: false }); } } self.expr(a); self.expr(b); }
                    SK::If(arms, els) => { for (c, b) in arms { self.expr(c); let m = self.locals.len(); self.stmts(b); self.pop_scope(m); } if let Some(b) = els { let m = self.locals.len(); self.stmts(b); self.pop_scope(m); } }
                    SK::While(c, b) => { self.expr(c); let m = self.locals.len(); self.stmts(b); self.pop_scope(m); }
                    SK::For(n, _, it, b) => { self.expr(it); let m = self.locals.len(); self.locals.push((n.clone(), s.line, 0, true, false)); self.stmts(b); self.pop_scope(m); }
                    SK::Match(e, arms) => { self.expr(e); for (p, b) in arms { let m = self.locals.len(); for x in p { if let Expr::Ident(n, _) = x { self.locals.push((n.clone(), s.line, 0, true, false)); } else { self.expr(x); } } self.stmts(b); self.pop_scope(m); } }
                    SK::Return(e) => { if let Some(x) = e { self.expr(x); } dead = true; } SK::Break | SK::Continue => dead = true, SK::Assert(a) => for e in a { self.expr(e); }, _ => {}
                }
            }
            self.pop_scope(n0);
        }
    }
    let mut l = L { out: &mut out, syms: &syms, db, locals: vec![], consts: &consts, funcs: &funcs, extra: &known_extra, style, scope_depth: vec![] }; let _ = &l.scope_depth;
    fn visit(items: &[Item], l: &mut L) {
        for it in items { match it {
            Item::Var(v) => { if let Some(i) = &v.init { l.expr(i); } for a in &v.acc { if a.func.is_some() { continue; } l.locals.clear(); l.locals.push((a.param.clone().unwrap_or_else(|| "value".into()), v.line, 0, true, true)); l.stmts(&a.body); } }
            Item::Func(f) => {
                l.locals.clear(); for p in &f.params { l.locals.push((p.name.clone(), f.line, 0, true, true)); if let Some(d) = &p.default { l.expr(d); } } l.stmts(&f.body);
                if let Some(r) = &f.ret { if r != "void" && !returns(&f.body) { l.out.push(Diag { line: f.line, col: f.col, end: f.col + f.name.len() as u32, msg: format!("'{}' should return a {} on every path", f.name, r), warn: true }); } }
                if l.style == Style::Gd && f.name.chars().any(|c| c.is_uppercase()) && !f.name.starts_with('_') { l.out.push(Diag { line: f.line, col: f.col, end: f.col + f.name.len() as u32, msg: format!("Function names should be snake_case: '{}'", names::to_snake(&f.name)), warn: true }); }
            }
            Item::Inner(i) => visit(&i.items, l), _ => {}
        } }
    }
    visit(&script.items, &mut l); let _ = l;
    out.extend(super::types::check(&script, style, &syms, db));
    out.sort_by_key(|d| (d.line, d.col)); out
}
fn returns(b: &[Stmt]) -> bool { match b.iter().rev().find(|s| !matches!(s.kind, SK::Comment(_) | SK::Blank)).map(|s| &s.kind) { Some(SK::Return(_)) => true, Some(SK::If(arms, Some(e))) => arms.iter().all(|(_, b)| returns(b)) && returns(e), Some(SK::Match(_, arms)) => arms.iter().any(|(p, _)| p.iter().any(|x| matches!(x, Expr::Wildcard))) && arms.iter().all(|(_, b)| returns(b)), Some(SK::While(Expr::Bool(true), _)) => true, Some(SK::Expr(Expr::Call(c, _))) => matches!(&**c, Expr::Ident(n, _) if n == "push_error") && false, _ => false } }

// ---------------- completion
#[derive(Clone, Debug)]
pub struct Item2 { pub label: String, pub insert: String, pub detail: String, pub kind: char }

fn word_back(line: &str, col: usize) -> (usize, String) { let cs: Vec<char> = line.chars().collect(); let mut i = col.min(cs.len()); let end = i; while i > 0 && (cs[i - 1].is_alphanumeric() || cs[i - 1] == '_') { i -= 1; } (i, cs[i..end].iter().collect()) }

fn receiver(line: &str, dot: usize) -> String {
    let cs: Vec<char> = line.chars().collect(); let mut i = dot; let mut depth = 0i32;
    while i > 0 { let c = cs[i - 1]; match c { ')' | ']' => depth += 1, '(' | '[' => { if depth == 0 { break; } depth -= 1; } c if depth > 0 => { let _ = c; } c if c.is_alphanumeric() || matches!(c, '_' | '.' | '$' | '"' | '/' | '%') => {} _ => break }
        i -= 1; }
    cs[i..dot].iter().collect()
}

pub fn complete(src: &str, style: Style, line: usize, col: usize, db: &Db, extra: &[String]) -> (usize, Vec<Item2>) {
    let lines: Vec<&str> = src.lines().collect(); let text = lines.get(line).copied().unwrap_or(""); let (start, prefix) = word_back(text, col);
    let cs: Vec<char> = text.chars().collect(); let blanked: String = src.lines().enumerate().map(|(i, l)| if i == line { "" } else { l }).collect::<Vec<_>>().join("\n");
    let (mut script, _) = parse_lenient(&blanked, style); if style == Style::Cs { names::cs_to_gd(&mut script); }
    let syms = symbols(&script); let locals = locals_at(&script, line as u32); let scope = Scope { syms: &syms, locals, db, style };
    let mut items: Vec<Item2> = vec![]; let pas = |n: &str| if style == Style::Cs { names::to_pascal(n) } else { n.to_string() };
    let push_members = |class: &str, only_static: bool, items: &mut Vec<Item2>| {
        for c in db.chain(class) { db.want(&c); if let Some(i) = db.info.get(&c) {
            for m in &i.methods { if only_static && !m.stat { continue; } items.push(Item2 { label: pas(&m.n), insert: format!("{}(", pas(&m.n)), detail: format!("{}({}){} · {}", m.n, m.args.join(", "), if m.r.is_empty() { String::new() } else { format!(" -> {}", m.r) }, c), kind: 'f' }); }
            if !only_static { for (p, t) in &i.props { items.push(Item2 { label: pas(p), insert: pas(p), detail: format!("{p}: {t} · {c}"), kind: 'p' }); } for (s, a) in &i.signals { items.push(Item2 { label: pas(s), insert: pas(s), detail: format!("signal {s}({}) · {c}", a.join(", ")), kind: 's' }); } }
            for k in &i.consts { items.push(Item2 { label: k.clone(), insert: k.clone(), detail: format!("constant · {c}"), kind: 'c' }); }
        } }
    };
    if start > 0 && cs.get(start - 1) == Some(&'.') {
        let recv = receiver(text, start - 1); let mut sub = parse::P::new_expr(&recv, style);
        let ty = sub.as_mut().and_then(|e| scope.expr_type(e)).or_else(|| if recv == "self" || recv == "this" { scope.ident_type("self") } else { None });
        if let Some(t) = ty { if let Some(c) = t.strip_prefix("class:") { push_members(c, true, &mut items); } else { push_members(&t, false, &mut items); if t == "Vector2" || t == "Vector3" || t == "Vector4" { for f in ["x", "y", "z", "w"].iter().take(match t.as_str() { "Vector2" => 2, "Vector3" => 3, _ => 4 }) { items.push(Item2 { label: pas(f), insert: pas(f), detail: format!("{f}: float"), kind: 'p' }); } } if t == "Color" { for f in ["r", "g", "b", "a"] { items.push(Item2 { label: pas(f), insert: pas(f), detail: format!("{f}: float"), kind: 'p' }); } } if t == "Array" || t.starts_with("Array[") { for m in ["append", "push_back", "pop_back", "pop_front", "size", "clear", "has", "find", "erase", "insert", "remove_at", "sort", "reverse", "shuffle", "map", "filter", "is_empty", "front", "back", "duplicate", "slice"] { items.push(Item2 { label: pas(m), insert: format!("{}(", pas(m)), detail: format!("Array.{m}()"), kind: 'f' }); } } if t == "String" { for m in ["length", "substr", "split", "to_upper", "to_lower", "begins_with", "ends_with", "find", "replace", "strip_edges", "is_empty", "to_int", "to_float", "format", "contains", "left", "right", "join", "capitalize", "trim_prefix", "trim_suffix"] { items.push(Item2 { label: pas(m), insert: format!("{}(", pas(m)), detail: format!("String.{m}()"), kind: 'f' }); } } if t == "Dictionary" { for m in ["has", "keys", "values", "get", "erase", "size", "clear", "is_empty", "merge", "duplicate", "get_or_add"] { items.push(Item2 { label: pas(m), insert: format!("{}(", pas(m)), detail: format!("Dictionary.{m}()"), kind: 'f' }); } } } }
        else if recv == "self" || recv == "this" { push_members(&syms.extends, false, &mut items); }
    } else {
        for l in &scope.locals { items.push(Item2 { label: l.name.clone(), insert: l.name.clone(), detail: format!("{} · local", l.ty.clone().unwrap_or_default()), kind: 'v' }); }
        for m in &syms.members { let (k, ins) = match m.kind { SymKind::Func => ('f', format!("{}(", m.name)), SymKind::Const | SymKind::EnumVal => ('c', m.name.clone()), SymKind::Signal => ('s', m.name.clone()), SymKind::Class | SymKind::Enum => ('t', m.name.clone()), _ => ('v', m.name.clone()) }; items.push(Item2 { label: m.name.clone(), insert: ins, detail: m.detail.clone(), kind: k }); }
        push_members(&syms.extends, false, &mut items);
        for (f, d) in BUILTIN_FUNCS { items.push(Item2 { label: pas(f), insert: format!("{}(", f), detail: d.to_string(), kind: 'f' }); }
        for k in if style == Style::Gd { KEYWORDS_GD } else { KEYWORDS_CS } { items.push(Item2 { label: k.to_string(), insert: k.to_string(), detail: "keyword".into(), kind: 'k' }); }
        if prefix.chars().next().is_some_and(|c| c.is_uppercase()) || prefix.len() >= 2 { for c in db.parents.keys() { items.push(Item2 { label: c.clone(), insert: c.clone(), detail: "class".into(), kind: 't' }); } for c in db.user_classes.keys() { items.push(Item2 { label: c.clone(), insert: c.clone(), detail: "script class".into(), kind: 't' }); } for t in names::BUILTIN_TYPES { items.push(Item2 { label: t.to_string(), insert: t.to_string(), detail: "type".into(), kind: 't' }); } }
        for a in &db.autoloads { items.push(Item2 { label: a.clone(), insert: a.clone(), detail: "autoload".into(), kind: 'v' }); } for e in extra { items.push(Item2 { label: e.clone(), insert: e.clone(), detail: "project".into(), kind: 't' }); }
        if text.trim().is_empty() || text.trim() == prefix { for v in ["_ready", "_process", "_physics_process", "_input", "_unhandled_input", "_enter_tree", "_exit_tree"] { let arg = if v.contains("process") { "delta: float" } else if v.contains("input") { "event: InputEvent" } else { "" }; let (ins, d) = if style == Style::Gd { (format!("func {v}({arg}) -> void:\n\t"), format!("override {v}")) } else { (format!("public override void {}({}) {{\n\t\n}}", names::to_pascal(v), arg.replace("delta: float", "float delta").replace("event: InputEvent", "InputEvent @event")), format!("override {v}")) }; items.push(Item2 { label: pas(v), insert: ins, detail: d, kind: 'm' }); } }
    }
    let pl = prefix.to_lowercase();
    let mut scored: Vec<(i32, Item2)> = items.into_iter().filter_map(|i| { let l = i.label.to_lowercase(); let s = if pl.is_empty() { 1 } else if l == pl { 100 } else if l.starts_with(&pl) { 50 - (l.len() as i32 - pl.len() as i32).min(30) } else if l.contains(&pl) { 20 } else if subseq(&pl, &l) { 8 } else { return None }; Some((s + if i.kind == 'v' { 3 } else { 0 }, i)) }).collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.label.cmp(&b.1.label))); let mut seen = HashSet::new(); let mut res = vec![];
    for (_, i) in scored { if seen.insert(i.label.clone()) { res.push(i); } if res.len() >= 60 { break; } }
    (start, res)
}
fn subseq(p: &str, s: &str) -> bool { let mut it = s.chars(); p.chars().all(|c| it.any(|x| x == c)) }

// ---------------- hover, definition, references, rename (token based)
#[derive(Clone, Debug, PartialEq)]
pub struct Sig2 { pub name: String, pub params: Vec<String>, pub ret: String, pub active: usize, pub owner: String }

pub fn signature(src: &str, style: Style, line: usize, col: usize, db: &Db) -> Option<Sig2> {
    let l = src.lines().nth(line)?; let cs: Vec<char> = l.chars().collect(); let mut i = col.min(cs.len()); let mut depth = 0i32; let mut commas = 0usize; let mut open = None;
    while i > 0 { i -= 1; match cs[i] { ')' | ']' | '}' => depth += 1, '(' | '[' | '{' => { if depth == 0 { if cs[i] == '(' { open = Some(i); break; } return None; } depth -= 1; } ',' if depth == 0 => commas += 1, '"' | '\'' => return None, _ => {} } }
    let open = open?; let (start, name) = word_back(l, open); if name.is_empty() || KEYWORDS_GD.contains(&name.as_str()) { return None; }
    let sn = base_name(style, &name); let after_dot = start > 0 && cs[start - 1] == '.';
    let (mut script, _) = parse_lenient(src, style); if style == Style::Cs { names::cs_to_gd(&mut script); } let syms = symbols(&script);
    if !after_dot { for it in &script.items { if let Item::Func(f) = it { if f.name == sn || f.name == name { return Some(Sig2 { name: f.name.clone(), params: f.params.iter().map(|p| match (&p.ty, &p.default) { (Some(t), _) if t != ":=" => format!("{}: {}", p.name, t), _ => p.name.clone() }).collect(), ret: f.ret.clone().unwrap_or_default(), active: commas, owner: String::new() }); } } } }
    let class = if after_dot { let scope = Scope { syms: &syms, locals: locals_at(&script, line as u32), db, style }; let recv = receiver(l, start - 1); parse::P::new_expr(&recv, style).and_then(|e| scope.expr_type(&e)).map(|t| t.strip_prefix("class:").unwrap_or(&t).to_string()) } else { Some(syms.extends.clone()) };
    if let Some(c) = class { if let Some((cl, m)) = db.method(&c, &sn) { return Some(Sig2 { name: m.n.clone(), params: m.args.clone(), ret: m.r.clone(), active: commas, owner: cl }); } }
    if !after_dot { if let Some((n, sig)) = BUILTIN_FUNCS.iter().find(|f| f.0 == name) { let inner = sig.split_once('(').map(|x| x.1).and_then(|x| x.rsplit_once(')')).map(|x| x.0).unwrap_or(""); return Some(Sig2 { name: n.to_string(), params: inner.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect(), ret: sig.split("->").nth(1).map(|x| x.trim().to_string()).unwrap_or_default(), active: commas, owner: String::new() }); } }
    None
}

pub fn word_at(src: &str, line: usize, col: usize) -> Option<(String, usize, usize)> { let l = src.lines().nth(line)?; let cs: Vec<char> = l.chars().collect(); let mut a = col.min(cs.len()); let mut b = a; while a > 0 && (cs[a - 1].is_alphanumeric() || cs[a - 1] == '_') { a -= 1; } while b < cs.len() && (cs[b].is_alphanumeric() || cs[b] == '_') { b += 1; } if a == b { None } else { Some((cs[a..b].iter().collect(), a, b)) } }

pub fn hover(src: &str, style: Style, line: usize, col: usize, db: &Db) -> Option<String> {
    let (w, a, _) = word_at(src, line, col)?; let (mut script, _) = parse_lenient(src, style); if style == Style::Cs { names::cs_to_gd(&mut script); }
    let syms = symbols(&script); let locals = locals_at(&script, line as u32); let sw = base_name(style, &w);
    let l = src.lines().nth(line)?; let after_dot = l.chars().take(a).last() == Some('.');
    if !after_dot { if let Some(s) = locals.iter().rev().find(|s| s.name == w) { return Some(format!("{}{}", s.detail, s.ty.as_ref().map(|t| format!(": {t}")).unwrap_or_default())); } if let Some(s) = syms.members.iter().find(|s| s.name == w || base_name(style, &s.name) == sw) { return Some(s.detail.clone()); } if let Some(f) = BUILTIN_FUNCS.iter().find(|f| f.0 == sw) { return Some(f.1.to_string()); } }
    let scope = Scope { syms: &syms, locals, db, style };
    let class = if after_dot { let recv = receiver(l, a - 1); parse::P::new_expr(&recv, style).and_then(|e| scope.expr_type(&e)).map(|t| t.strip_prefix("class:").unwrap_or(&t).to_string()) } else { Some(syms.extends.clone()) };
    if let Some(c) = class { if let Some((cl, m)) = db.method(&c, &sw) { return Some(format!("{}({}){}  ({})", m.n, m.args.join(", "), if m.r.is_empty() { String::new() } else { format!(" -> {}", m.r) }, cl)); } if let Some((cl, t)) = db.prop(&c, &sw) { return Some(format!("{sw}: {t}  ({cl})")); } }
    if names::is_type(&w) { let p = db.parents.get(&w).cloned().unwrap_or_default(); return Some(format!("class {w}{}", if p.is_empty() { String::new() } else { format!(" extends {p}") })); }
    None
}

pub fn tokens_of(src: &str, style: Style) -> Vec<Tok> { lex(src, style).unwrap_or_default() }

pub fn function_range(src: &str, style: Style, line: u32) -> Option<(u32, u32)> { let (mut s, _) = parse_lenient(src, style); if style == Style::Cs { names::cs_to_gd(&mut s); } fn find(items: &[Item], line: u32) -> Option<(u32, u32)> { for it in items { match it { Item::Func(f) if f.line <= line && line <= f.end_line => return Some((f.line, f.end_line)), Item::Inner(i) => if let Some(r) = find(&i.items, line) { return Some(r); }, _ => {} } } None } find(&s.items, line) }

/// All occurrences (line, col, len) of `name` as a plain identifier (not a member of another object), within an optional line range.
pub fn references(src: &str, style: Style, name: &str, range: Option<(u32, u32)>) -> Vec<(u32, u32, u32)> {
    let toks = tokens_of(src, style); let mut out = vec![]; let want = |n: &str| n == name || (style == Style::Cs && base_name(style, n) == base_name(style, name) && n.chars().next().is_some_and(|c| c.is_uppercase()) == name.chars().next().is_some_and(|c| c.is_uppercase()));
    for (i, t) in toks.iter().enumerate() { if let T::Id(n) = &t.t { if !want(n) { continue; } if let Some((a, b)) = range { if t.line < a || t.line > b { continue; } } let prev_dot = i > 0 && matches!(&toks[i - 1].t, T::Op(o) if o == ".") && !(i > 1 && matches!(&toks[i - 2].t, T::Id(s) if s == "self" || s == "this")); if prev_dot { continue; } out.push((t.line, t.col, (t.end - t.col).max(1))); } }
    out
}

pub fn definition(src: &str, style: Style, line: usize, col: usize) -> Option<(u32, u32)> {
    let (w, a, _) = word_at(src, line, col)?; let l = src.lines().nth(line)?; if l.chars().take(a).last() == Some('.') && !l.chars().take(a).collect::<String>().ends_with("self.") { return None; }
    let (mut script, _) = parse_lenient(src, style); if style == Style::Cs { names::cs_to_gd(&mut script); } let syms = symbols(&script); let sw = base_name(style, &w);
    let (cl, cn) = (line as u32, col as u32); let _ = cn;
    if let Some(r) = function_range(src, style, cl) { let toks = tokens_of(src, style); for (i, t) in toks.iter().enumerate() { if t.line < r.0 || t.line > r.1 { continue; } if let T::Id(n) = &t.t { if n == &w && i > 0 && matches!(&toks[i - 1].t, T::Id(k) if k == "var" || k == "const") { return Some((t.line, t.col)); } if n == &w && t.line == r.0 { return Some((t.line, t.col)); } } } let toks2 = tokens_of(src, style); for (i, t) in toks2.iter().enumerate() { if t.line > r.0 && t.line <= r.1 { if let (T::Id(n), true) = (&t.t, i > 0) { if n == &w && matches!(&toks2[i - 1].t, T::Id(k) if k == "for") { return Some((t.line, t.col)); } } } } }
    syms.members.iter().find(|m| m.name == w || base_name(style, &m.name) == sw).map(|m| (m.line, m.col))
}

#[derive(Clone, Debug, PartialEq)]
pub enum DocHit { Local(String), Ref(super::docs::Target) }

/// What the symbol under the cursor is in the reference: your own declaration (with its `##` comment), a Godot or Kiln class or member, an Ember keyword or annotation.
pub fn doc_hit(src: &str, style: Style, line: usize, col: usize, db: &Db) -> Option<DocHit> {
    use super::docs::{self, Target};
    let (w, a, _) = word_at(src, line, col)?; let l = src.lines().nth(line)?; let chars: Vec<char> = l.chars().collect(); let prev = if a > 0 { chars.get(a - 1).copied() } else { None };
    let d = docs::get(); let sw = base_name(style, &w);
    if matches!(prev, Some('@') | Some('[')) { if let Some(d) = d { let id = format!("annotation:{}", w.to_lowercase()); if d.entry(&id).is_some() { return Some(DocHit::Ref(Target::Entry(id))); } } }
    let after_dot = prev == Some('.');
    let (mut script, _) = parse_lenient(src, style); if style == Style::Cs { names::cs_to_gd(&mut script); }
    let syms = symbols(&script); let locals = locals_at(&script, line as u32);
    if !after_dot {
        if locals.iter().rev().any(|s| s.name == w) { return Some(DocHit::Local(String::new())); }
        if let Some(s) = syms.members.iter().find(|s| s.name == w || base_name(style, &s.name) == sw) { return Some(DocHit::Local(docs::doc_above(src, s.line as usize))); }
        let d = d?;
        if let Some((c, m)) = d.global(&sw) { return Some(DocHit::Ref(Target::Member(c.name.clone(), m.name.clone()))); }
        if let Some(e) = d.entry(&format!("kw:{sw}")).or_else(|| d.entry(&format!("kw:{w}"))) { return Some(DocHit::Ref(Target::Entry(e.id.clone()))); }
        if d.class(&w).is_some() { return Some(DocHit::Ref(Target::Class(w))); }
        let scope = Scope { syms: &syms, locals, db, style };
        if let Some(cl) = Some(syms.extends.clone()).filter(|c| !c.is_empty()) { let _ = &scope; if let Some((c, m)) = d.member(&cl, &sw) { return Some(DocHit::Ref(Target::Member(c.name.clone(), m.name.clone()))); } }
        return None;
    }
    let d = d?; let recv = receiver(l, a - 1); let scope = Scope { syms: &syms, locals, db, style };
    if d.class(recv.trim()).is_some_and(|c| c.origin == docs::Origin::Kiln) { return Some(DocHit::Ref(Target::Member(recv.trim().to_string(), sw))); }
    let class = parse::P::new_expr(&recv, style).and_then(|e| scope.expr_type(&e)).map(|t| t.strip_prefix("class:").unwrap_or(&t).to_string())?;
    if let Some((c, m)) = d.member(&class, &sw) { return Some(DocHit::Ref(Target::Member(c.name.clone(), m.name.clone()))); }
    if d.class(&class).is_some() { return Some(DocHit::Ref(Target::Class(class))); }
    None
}

/// One short paragraph for a tooltip.
pub fn doc_summary(hit: &DocHit) -> Option<String> {
    use super::docs::{self, Target};
    match hit {
        DocHit::Local(doc) => if doc.trim().is_empty() { None } else { Some(docs::tooltip(doc, "", false)) },
        DocHit::Ref(t) => { let d = docs::get()?; match t {
            Target::Class(c) => d.class(c).map(|c| docs::tooltip(if c.brief.is_empty() { &c.desc } else { &c.brief }, &c.name, false)).filter(|s| !s.is_empty()),
            Target::Member(c, m) => d.member(c, m).map(|(cl, m)| docs::tooltip(&m.doc, &cl.name, false)).filter(|s| !s.is_empty()),
            Target::Entry(id) => d.entry(id).map(|e| e.summary.clone()), Target::Url(_) => None } }
    }
}

#[cfg(test)]
mod sig_tests {
    use super::*;
    #[test] fn signature_for_project_and_builtin_calls() {
        let src = "extends Node\nfunc add(a: int, b: float = 1.0) -> float:\n\treturn a + b\nfunc _ready():\n\tvar x = add(1, \n\tpass\n\nfunc g():\n\tprint(len(\"a\"), 2)\n"; let db = Db::new();
        let s = signature(src, Style::Gd, 4, 16, &db).unwrap(); assert_eq!(s.name, "add"); assert_eq!(s.params, vec!["a: int", "b: float"]); assert_eq!(s.active, 1); assert_eq!(s.ret, "float");
        let s0 = signature(src, Style::Gd, 4, 13, &db).unwrap(); assert_eq!(s0.active, 0);
        let p = signature(src, Style::Gd, 8, 11, &db).unwrap(); assert_eq!(p.name, "len"); assert!(signature(src, Style::Gd, 3, 4, &db).is_none());
    }
}

fn packed_element(t: &str) -> Option<&'static str> {
    Some(match t { "PackedStringArray" => "String", "PackedByteArray" | "PackedInt32Array" | "PackedInt64Array" => "int", "PackedFloat32Array" | "PackedFloat64Array" => "float", "PackedVector2Array" => "Vector2", "PackedVector3Array" => "Vector3", "PackedVector4Array" => "Vector4", "PackedColorArray" => "Color", _ => return None })
}
