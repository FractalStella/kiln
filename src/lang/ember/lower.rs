use super::ast::*;
use std::collections::HashMap;

pub const OPERATORS: &[(&str, &str, &str)] = &[
    ("+", "op_add", "op_plus"),
    ("-", "op_subtract", "op_negate"),
    ("*", "op_multiply", "op_multiply"),
    ("/", "op_divide", "op_divide"),
    ("%", "op_modulo", "op_modulo"),
    ("==", "op_equals", "op_equals"),
    ("!=", "op_not_equals", "op_not_equals"),
    ("<", "op_less", "op_less"),
    (">", "op_greater", "op_greater"),
    ("<=", "op_less_or_equal", "op_less_or_equal"),
    (">=", "op_greater_or_equal", "op_greater_or_equal"),
    ("!", "op_not", "op_not"),
];

#[derive(Default)]
struct Known {
    top: String,
    operators: HashMap<(String, String, usize), String>,
    returns: HashMap<String, String>,
    methods: HashMap<String, Vec<String>>,
}

struct Lower<'a> {
    known: &'a Known,
    class: String,
    scope: Vec<(String, String)>,
    fresh: usize,
}

fn gather(items: &[Item], class: &str, known: &mut Known) {
    known.methods.entry(class.to_string()).or_default();
    for item in items {
        match item {
            Item::Func(f) => {
                known.methods.entry(class.to_string()).or_default().push(f.name.clone());
                if let Some(ret) = f.ret.as_ref().filter(|r| *r != "void") {
                    known.returns.insert(f.name.clone(), ret.clone());
                }
                if let Some((token, _, _)) = OPERATORS.iter().find(|o| o.1 == f.name || o.2 == f.name) {
                    known.operators.insert((class.to_string(), token.to_string(), f.params.len()), f.name.clone());
                }
            }
            Item::Inner(i) => gather(&i.items, &i.name, known),
            _ => {}
        }
    }
}

fn each(e: &mut Expr, visit: &mut dyn FnMut(&mut Expr)) {
    match e {
        Expr::Member(a, _, _) | Expr::Unary(_, a) | Expr::As(a, _) | Expr::Is(a, _) | Expr::Await(a) => each(a, visit),
        Expr::Call(c, args) => {
            each(c, visit);
            args.iter_mut().for_each(|a| each(a, visit));
        }
        Expr::Index(a, b) | Expr::Binary(a, _, b) => {
            each(a, visit);
            each(b, visit);
        }
        Expr::Ternary(a, b, c) => {
            each(a, visit);
            each(b, visit);
            each(c, visit);
        }
        Expr::Array(v) => v.iter_mut().for_each(|a| each(a, visit)),
        Expr::Dict(v) => v.iter_mut().for_each(|(a, b)| {
            each(a, visit);
            each(b, visit);
        }),
        Expr::Multi(inner) => each(inner, visit),
        _ => {}
    }
    visit(e);
}

fn each_in(body: &mut [Stmt], visit: &mut dyn FnMut(&mut Expr)) {
    for s in body {
        match &mut s.kind {
            SK::Expr(e) | SK::Return(Some(e)) => each(e, visit),
            SK::Var(d) => {
                if let Some(e) = &mut d.init {
                    each(e, visit);
                }
            }
            SK::Assign(a, _, b) => {
                each(a, visit);
                each(b, visit);
            }
            SK::If(arms, otherwise) => {
                for (c, b) in arms {
                    each(c, visit);
                    each_in(b, visit);
                }
                if let Some(b) = otherwise {
                    each_in(b, visit);
                }
            }
            SK::While(c, b) | SK::For(_, _, c, b) => {
                each(c, visit);
                each_in(b, visit);
            }
            SK::Match(c, arms) => {
                each(c, visit);
                arms.iter_mut().for_each(|(_, b)| each_in(b, visit));
            }
            SK::Assert(v) => v.iter_mut().for_each(|e| each(e, visit)),
            _ => {}
        }
    }
}

fn name(n: &str) -> Expr {
    Expr::Ident(n.to_string(), Pos::default())
}

fn plain_var(var: &str, ty: Option<String>, init: Option<Expr>, line: u32) -> Stmt {
    let declared = VarDecl {
        mods: vec![],
        name: var.to_string(),
        ty,
        init,
        kind: VarKind::Var,
        annots: vec![],
        onready: false,
        line,
        col: 0,
        trail: None,
        acc: vec![],
    };
    Stmt { kind: SK::Var(declared), line, trail: None }
}

impl Lower<'_> {
    fn type_of(&self, e: &Expr) -> Option<String> {
        match e {
            Expr::Ident(n, _) => self.scope.iter().rev().find(|s| s.0 == *n).map(|s| s.1.clone()),
            Expr::SelfE => Some(self.class.clone()),
            Expr::Member(base, n, _) if matches!(**base, Expr::SelfE) => self.type_of(&name(n)),
            Expr::Call(callee, _) => match &**callee {
                Expr::Member(base, n, _) if n == "new" || n == "New" => match &**base {
                    Expr::Ident(c, _) => Some(c.clone()),
                    _ => None,
                },
                Expr::Ident(n, _) | Expr::Member(_, n, _) => self.known.returns.get(n).cloned(),
                _ => None,
            },
            Expr::As(_, t) => Some(t.clone()),
            _ => None,
        }
    }

    fn operator(&self, owners: &[Option<String>], token: &str, arity: usize) -> Option<Expr> {
        owners.iter().flatten().find_map(|class| {
            let method = self.known.operators.get(&(class.clone(), token.to_string(), arity))?;
            Some(if *class == self.known.top && self.class == self.known.top {
                name(method)
            } else {
                Expr::Member(Box::new(name(class)), method.clone(), Pos::default())
            })
        })
    }

    fn own_classes(&self, e: &mut Expr) {
        let Expr::Call(callee, _) = e else { return };
        match &mut **callee {
            Expr::Ident(class, _) if *class != self.known.top && self.known.methods.contains_key(class.as_str()) => {
                let class = class.clone();
                **callee = Expr::Member(Box::new(name(&class)), "new".into(), Pos::default());
            }
            Expr::Member(base, method, _) => {
                if let Expr::Ident(class, _) = &**base
                    && self.known.methods.get(class).is_some_and(|m| m.contains(method))
                {
                    *method = super::names::to_snake(method);
                }
            }
            _ => {}
        }
    }

    fn overloads(&self, e: &mut Expr) {
        self.own_classes(e);
        if self.known.operators.is_empty() {
            return;
        }
        let made = match e {
            Expr::Binary(a, op, b) => self
                .operator(&[self.type_of(a), self.type_of(b)], op, 2)
                .map(|f| Expr::Call(Box::new(f), vec![(**a).clone(), (**b).clone()])),
            Expr::Unary(op, a) => self.operator(&[self.type_of(a)], op, 1).map(|f| Expr::Call(Box::new(f), vec![(**a).clone()])),
            _ => None,
        };
        if let Some(call) = made {
            *e = call;
        }
    }

    fn lift(&mut self, e: &mut Expr, before: &mut Vec<Stmt>, after: &mut Vec<Stmt>, line: u32) {
        let mut found: Vec<(String, String, Expr)> = vec![];
        let fresh = &mut self.fresh;
        each(e, &mut |x| {
            let Expr::Unary(kind, target) = x else { return };
            if !matches!(kind.as_str(), "ref" | "out") && !kind.starts_with("outdecl") {
                return;
            }
            let box_name = format!("__ref{fresh}");
            *fresh += 1;
            found.push((box_name.clone(), kind.clone(), (**target).clone()));
            *x = name(&box_name);
        });
        for (box_name, kind, target) in found {
            if let Some(ty) = kind.strip_prefix("outdecl")
                && let Expr::Ident(declared, _) = &target
            {
                let ty = Some(ty.trim_start_matches(':').to_string()).filter(|t| !t.is_empty() && t != "var");
                if let Some(t) = &ty {
                    self.scope.push((declared.clone(), t.clone()));
                }
                before.push(plain_var(declared, ty, None, line));
            }
            before.push(plain_var(&box_name, None, Some(Expr::Array(vec![target.clone()])), line));
            let back = Expr::Index(Box::new(name(&box_name)), Box::new(Expr::Num("0".into())));
            after.push(Stmt { kind: SK::Assign(target, "=".into(), back), line, trail: None });
        }
    }

    fn body(&mut self, body: &mut Vec<Stmt>) {
        let mark = self.scope.len();
        let mut made: Vec<Stmt> = vec![];
        for mut s in std::mem::take(body) {
            let line = s.line;
            let (mut before, mut after) = (vec![], vec![]);
            match &mut s.kind {
                SK::Expr(e) | SK::Return(Some(e)) => {
                    each(e, &mut |x| self.overloads(x));
                    self.lift(e, &mut before, &mut after, line);
                }
                SK::Var(d) => {
                    if let Some(e) = &mut d.init {
                        each(e, &mut |x| self.overloads(x));
                        self.lift(e, &mut before, &mut after, line);
                    }
                    let ty = d.ty.clone().filter(|t| t != ":=" && t != "var").or_else(|| d.init.as_ref().and_then(|i| self.type_of(i)));
                    if let Some(t) = ty {
                        self.scope.push((d.name.clone(), t));
                    }
                }
                SK::Assign(target, op, value) => {
                    each(target, &mut |x| self.overloads(x));
                    each(value, &mut |x| self.overloads(x));
                    self.lift(value, &mut before, &mut after, line);
                    if let Some(token) = op.strip_suffix('=').filter(|t| !t.is_empty())
                        && let Some(f) = self.operator(&[self.type_of(target), self.type_of(value)], token, 2)
                    {
                        *value = Expr::Call(Box::new(f), vec![target.clone(), value.clone()]);
                        *op = "=".into();
                    }
                }
                SK::If(arms, otherwise) => {
                    for (k, (c, b)) in arms.iter_mut().enumerate() {
                        each(c, &mut |x| self.overloads(x));
                        if k == 0 {
                            self.lift(c, &mut before, &mut after, line);
                            if !after.is_empty() {
                                let held = format!("__held{}", self.fresh);
                                self.fresh += 1;
                                let condition = std::mem::replace(c, name(&held));
                                after.insert(0, plain_var(&held, None, Some(condition), line));
                            }
                        }
                        self.body(b);
                    }
                    if let Some(b) = otherwise {
                        self.body(b);
                    }
                }
                SK::While(c, b) => {
                    each(c, &mut |x| self.overloads(x));
                    let (mut pre, mut post) = (vec![], vec![]);
                    self.lift(c, &mut pre, &mut post, line);
                    self.body(b);
                    if !post.is_empty() {
                        let held = format!("__held{}", self.fresh);
                        self.fresh += 1;
                        let condition = std::mem::replace(c, Expr::Bool(true));
                        let mut inside = pre;
                        inside.push(plain_var(&held, None, Some(condition), line));
                        inside.append(&mut post);
                        let stop = Stmt { kind: SK::Break, line, trail: None };
                        let not = Expr::Unary("not".into(), Box::new(name(&held)));
                        inside.push(Stmt { kind: SK::If(vec![(not, vec![stop])], None), line, trail: None });
                        inside.append(b);
                        *b = inside;
                    }
                }
                SK::For(_, _, over, b) => {
                    each(over, &mut |x| self.overloads(x));
                    self.body(b);
                }
                SK::Match(value, arms) => {
                    each(value, &mut |x| self.overloads(x));
                    arms.iter_mut().for_each(|(_, b)| self.body(b));
                }
                _ => {}
            }
            made.append(&mut before);
            match (&mut s.kind, after.is_empty()) {
                (SK::If(..), false) => {
                    made.append(&mut after);
                    made.push(s);
                }
                (SK::Return(Some(e)), false) => {
                    let held = format!("__held{}", self.fresh);
                    self.fresh += 1;
                    let value = std::mem::replace(e, name(&held));
                    made.push(plain_var(&held, None, Some(value), line));
                    made.append(&mut after);
                    made.push(s);
                }
                _ => {
                    made.push(s);
                    made.append(&mut after);
                }
            }
        }
        *body = made;
        self.scope.truncate(mark);
    }

    fn items(&mut self, items: &mut [Item]) {
        let mark = self.scope.len();
        for item in items.iter() {
            if let Item::Var(v) = item
                && let Some(t) = v.ty.clone().filter(|t| t != ":=" && t != "var").or_else(|| v.init.as_ref().and_then(|i| self.type_of(i)))
            {
                self.scope.push((v.name.clone(), t));
            }
        }
        for item in items.iter_mut() {
            match item {
                Item::Func(f) => {
                    let held = self.scope.len();
                    let mut boxed = vec![];
                    for p in &mut f.params {
                        if let Some(plain) = p.name.strip_prefix('&') {
                            p.name = plain.to_string();
                            p.ty = Some("Array".into());
                            boxed.push(p.name.clone());
                        }
                        if let Some(t) = p.ty.clone().filter(|t| t != ":=") {
                            self.scope.push((p.name.clone(), t));
                        }
                    }
                    self.body(&mut f.body);
                    if !boxed.is_empty() {
                        each_in(&mut f.body, &mut |x| {
                            if matches!(x, Expr::Ident(n, _) if boxed.contains(n)) {
                                *x = Expr::Index(Box::new(x.clone()), Box::new(Expr::Num("0".into())));
                            }
                        });
                    }
                    self.scope.truncate(held);
                }
                Item::Inner(i) => {
                    let outer = std::mem::replace(&mut self.class, i.name.clone());
                    self.items(&mut i.items);
                    self.class = outer;
                }
                _ => {}
            }
        }
        self.scope.truncate(mark);
    }
}

pub fn lower(script: &mut Script) {
    let top = script.items.iter().find_map(|i| if let Item::CsName(n) = i { Some(n.clone()) } else { None }).unwrap_or_default();
    let mut known = Known { top: top.clone(), ..Default::default() };
    gather(&script.items, &top, &mut known);
    let mut pass = Lower { known: &known, class: top, scope: vec![], fresh: 0 };
    pass.items(&mut script.items);
}
