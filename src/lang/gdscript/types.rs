use super::{ast::*, ide::*};

const PRIMS: &[&str] = &[
    "int",
    "float",
    "bool",
    "String",
    "StringName",
    "NodePath",
    "Vector2",
    "Vector2i",
    "Vector3",
    "Vector3i",
    "Vector4",
    "Color",
    "Rect2",
    "Transform2D",
    "Transform3D",
    "Basis",
    "Quaternion",
    "Array",
    "Dictionary",
    "Callable",
    "Signal",
    "Variant",
    "void",
];

fn base_of(t: &str) -> &str {
    t.split('[').next().unwrap_or(t)
}

pub fn assignable(db: &Db, to: &str, from: &str) -> Option<bool> {
    let (to, from) = (base_of(to), base_of(from));
    if to == from || to == "Variant" || from == "Variant" || from.starts_with("class:") || to.starts_with("class:") {
        return Some(true);
    }
    if to == "float" && from == "int" {
        return Some(true);
    }
    if (to == "String" && from == "StringName") || (to == "StringName" && from == "String") || (to == "NodePath" && from == "String") {
        return Some(true);
    }
    let tp = PRIMS.contains(&to);
    let fp = PRIMS.contains(&from);
    if tp && fp {
        return Some(super::conversions::can_convert_strict(from, to));
    }
    if tp != fp {
        let class_known = |c: &str| db.parents.contains_key(c) || db.user_classes.contains_key(c);
        if (tp && class_known(from)) || (fp && class_known(to)) {
            return Some(false);
        }
        return None;
    }
    if !(db.parents.contains_key(to) || db.user_classes.contains_key(to))
        || !(db.parents.contains_key(from) || db.user_classes.contains_key(from))
    {
        return None;
    }
    Some(db.chain(from).iter().any(|c| c == to) || db.chain(to).iter().any(|c| c == from))
}

fn facts(e: &Expr, truth: bool, out: &mut Vec<(String, String)>) {
    match e {
        Expr::Is(what, class) if truth => match &**what {
            Expr::Ident(name, _) => out.push((name.clone(), class.clone())),
            Expr::Member(base, name, _)
                if matches!(&**base, Expr::SelfE) || matches!(&**base, Expr::Ident(b, _) if b == "self" || b == "this") =>
            {
                out.push((name.clone(), class.clone()))
            }
            _ => {}
        },
        Expr::Unary(op, inner) if op == "not" || op == "!" => facts(inner, !truth, out),
        Expr::Binary(a, op, b) if (op == "and" && truth) || (op == "or" && !truth) => {
            facts(a, truth, out);
            facts(b, truth, out);
        }
        _ => {}
    }
}
fn leaves(body: &[Stmt]) -> bool {
    body.iter()
        .rev()
        .find(|s| !matches!(s.kind, SK::Comment(..) | SK::Head(..)))
        .is_some_and(|s| matches!(s.kind, SK::Return(..) | SK::Break | SK::Continue))
}

struct C<'a> {
    out: Vec<Diag>,
    sc: Scope<'a>,
    funcs: Vec<&'a Func>,
    ret: Option<String>,
    db: &'a Db,
    in_lambda: usize,
}

impl C<'_> {
    fn ty(&self, e: &Expr) -> Option<String> {
        self.sc.expr_type(e)
    }
    fn pos(e: &Expr) -> Option<(u32, u32, u32)> {
        match e {
            Expr::Ident(n, p) => Some((p.line, p.col, p.col + n.chars().count() as u32)),
            Expr::Member(_, n, p) => Some((p.line, p.col, p.col + n.chars().count() as u32)),
            Expr::Call(c, _) => Self::pos(c),
            Expr::Binary(a, _, _) | Expr::Index(a, _) | Expr::As(a, _) => Self::pos(a),
            _ => None,
        }
    }
    fn mismatch(&mut self, line: u32, at: Option<(u32, u32, u32)>, msg: String) {
        let (l, c, e) = at.unwrap_or((line, 0, 60));
        self.out.push(Diag { line: l, col: c, end: e, msg, warn: false, code: None, faded: false });
    }
    fn member_check(&mut self, base: &Expr, name: &str, position: &Pos, is_call: bool) {
        let Some(base_type) = self.ty(base) else { return };
        let class: &str = base_type.as_str();
        if class.starts_with("class:") || PRIMS.contains(&base_of(class)) || !self.db.loaded(class) || !self.db.parents.contains_key(class)
        {
            return;
        }
        let snake: String = if self.sc.style == Style::Cs { super::names::to_snake(name) } else { name.to_string() };
        let on_self: bool =
            matches!(base, Expr::SelfE) || matches!(base, Expr::Ident(identifier, _) if identifier == "self" || identifier == "this");
        if on_self && self.sc.syms.members.iter().any(|member| member.name == name || member.name == snake) {
            return;
        }
        if self.db.has_member(class, &snake) || self.db.has_member(class, name) || matches!(base_of(&snake), "name" | "script" | "owner") {
            return;
        }
        let end: u32 = position.col + name.chars().count() as u32;
        let diagnostic: Diag = if is_call {
            Diag::coded(
                super::warnings::Code::UnsafeMethodAccess,
                position.line,
                position.col,
                end,
                super::warnings::unsafe_method(name, class),
            )
        } else {
            Diag::coded(
                super::warnings::Code::UnsafePropertyAccess,
                position.line,
                position.col,
                end,
                super::warnings::unsafe_property(name, class),
            )
        };
        self.out.push(diagnostic);
    }
    fn wrong_argument(&mut self, line: u32, arg: &Expr, function: &str, index: usize, wanted: &str) {
        let Some(given) = self.ty(arg) else { return };
        if assignable(self.db, wanted, &given) == Some(false) {
            let pos = Self::pos(arg);
            self.mismatch(
                line,
                pos,
                format!(
                    "Invalid argument for \"{function}()\" function: argument {} should be \"{wanted}\" but is \"{given}\".",
                    index + 1
                ),
            );
        }
    }
    fn engine_call_check(&mut self, callee: &Expr, args: &[Expr], line: u32) {
        let (class, name): (String, &str) = match callee {
            Expr::Member(base, name, _) => match self.ty(base) {
                Some(t) => (t, name.as_str()),
                None => return,
            },
            Expr::Ident(name, _) if !self.funcs.iter().any(|f| f.name == *name) && self.sc.find_local(name).is_none() => {
                (self.sc.syms.extends.clone(), name.as_str())
            }
            _ => return,
        };
        let snake: String = if self.sc.style == Style::Cs { super::names::to_snake(name) } else { name.to_string() };
        if let Some(element) = class.strip_prefix("Array[").and_then(|x| x.strip_suffix(']')) {
            let at = match snake.as_str() {
                "append" | "push_back" | "push_front" | "has" | "erase" | "count" | "find" | "rfind" | "fill" | "bsearch" => 0,
                "insert" => 1,
                _ => return,
            };
            if let Some(arg) = args.get(at) {
                self.wrong_argument(line, arg, &snake, at, &element.to_string());
            }
            return;
        }
        if class.starts_with("class:") || PRIMS.contains(&base_of(&class)) || !self.db.loaded(&class) {
            return;
        }
        let Some((_, method)) = self.db.method(&class, &snake) else { return };
        for (index, (arg, spec)) in args.iter().zip(method.args.iter()).enumerate() {
            let wanted = spec.split_once(':').map_or("", |(_, t)| t.trim());
            if wanted.is_empty() || wanted == "Variant" || wanted.contains('.') {
                continue;
            }
            self.wrong_argument(line, arg, &snake, index, wanted);
        }
    }
    fn narrow(&mut self, cond: &Expr, truth: bool, line: u32) {
        let mut found = vec![];
        facts(cond, truth, &mut found);
        for (name, class) in found {
            self.sc.locals.push(Sym { name, kind: SymKind::Local, ty: Some(class), line, col: 0, detail: String::new() });
        }
    }
    fn expr(&mut self, e: &Expr, line: u32) {
        match e {
            Expr::Call(c, args) => {
                if let Expr::Ident(n, _) = &**c {
                    if let Some(f) = self.funcs.iter().find(|f| f.name == *n).copied() {
                        for (a, p) in args.iter().zip(f.params.iter().filter(|parameter| !parameter.name.starts_with("..."))) {
                            if let (Some(pt), Some(at)) = (p.ty.as_ref().filter(|t| *t != ":="), self.ty(a)) {
                                if assignable(self.db, pt, &at) == Some(false) {
                                    let pos = Self::pos(a);
                                    self.mismatch(line, pos, format!("Argument '{}' of '{}' expects {pt} but gets {at}", p.name, f.name));
                                }
                            }
                        }
                    }
                }
                self.engine_call_check(c, args, line);
                if let Expr::Member(base, name, position) = &**c {
                    self.expr(base, line);
                    self.member_check(base, name, position, true);
                } else {
                    self.expr(c, line);
                }
                for a in args {
                    self.expr(a, line);
                }
            }
            Expr::Binary(a, op, b) => {
                self.expr(a, line);
                let held = self.sc.locals.len();
                if op == "and" {
                    self.narrow(a, true, line);
                } else if op == "or" {
                    self.narrow(a, false, line);
                }
                self.expr(b, line);
                self.sc.locals.truncate(held);
                if matches!(op.as_str(), "+" | "-" | "*" | "/" | "%") {
                    if let (Some(x), Some(y)) = (self.ty(a), self.ty(b)) {
                        let num = |t: &str| matches!(t, "int" | "float");
                        let bad = (op == "+" && ((x == "String" && num(&y)) || (num(&x) && y == "String")))
                            || (op != "+" && ((x == "String" && op != "%") && num(&y) || (num(&x) && y == "String")))
                            || ((x == "bool" || y == "bool") && num(&x) != num(&y) && (num(&x) || num(&y)));
                        if bad {
                            let pos = Self::pos(a);
                            self.mismatch(line, pos, format!("Cannot use '{op}' between {x} and {y}"));
                        }
                    }
                }
            }
            Expr::Member(b, n, p) => {
                self.expr(b, line);
                self.member_check(b, n, p, false);
            }
            Expr::Index(a, b) => {
                self.expr(a, line);
                self.expr(b, line);
            }
            Expr::Unary(_, a) | Expr::As(a, _) | Expr::Is(a, _) | Expr::Await(a) => self.expr(a, line),
            Expr::Ternary(a, b, c) => {
                self.expr(a, line);
                self.expr(b, line);
                self.expr(c, line);
            }
            Expr::Array(v) => {
                for x in v {
                    self.expr(x, line);
                }
            }
            Expr::Dict(v) => {
                for (k, x) in v {
                    self.expr(k, line);
                    self.expr(x, line);
                }
            }
            Expr::Lambda(ps, b) => {
                let n0 = self.sc.locals.len();
                let saved = self.ret.take();
                self.in_lambda += 1;
                for p in ps {
                    self.sc.locals.push(Sym {
                        name: p.name.clone(),
                        kind: SymKind::Param,
                        ty: p.ty.clone(),
                        line,
                        col: 0,
                        detail: String::new(),
                    });
                }
                self.stmts(b);
                self.in_lambda -= 1;
                self.ret = saved;
                self.sc.locals.truncate(n0);
            }
            _ => {}
        }
    }
    fn stmts(&mut self, v: &[Stmt]) {
        let n0 = self.sc.locals.len();
        for s in v {
            match &s.kind {
                SK::Expr(e) => self.expr(e, s.line),
                SK::Var(d) => {
                    if let Some(i) = &d.init {
                        self.expr(i, s.line);
                        if let (Some(t), Some(it)) = (d.ty.as_ref().filter(|t| *t != ":="), self.ty(i)) {
                            if assignable(self.db, t, &it) == Some(false) {
                                let pos = Self::pos(i).or(Some((d.line, d.col, d.col + d.name.len() as u32)));
                                self.mismatch(s.line, pos, format!("Cannot put a {it} into '{}' which is {t}", d.name));
                            }
                        }
                    }
                    let ty = match d.ty.as_deref() {
                        Some(":=") => d.init.as_ref().and_then(|i| self.ty(i)),
                        Some(declared) => Some(declared.to_string()),
                        None => None,
                    };
                    self.sc.locals.push(Sym {
                        name: d.name.clone(),
                        kind: SymKind::Local,
                        ty,
                        line: d.line,
                        col: d.col,
                        detail: String::new(),
                    });
                }
                SK::Assign(a, op, b) => {
                    self.expr(a, s.line);
                    self.expr(b, s.line);
                    if let (Expr::Index(holder, key), "=") = (a, op.as_str()) {
                        if let Some((key_type, _)) = self.ty(holder).as_deref().and_then(super::ide::dict_types) {
                            if let Some(given) = self.ty(key) {
                                if assignable(self.db, &key_type, &given) == Some(false) {
                                    let pos = Self::pos(key);
                                    self.mismatch(
                                        s.line,
                                        pos,
                                        format!("Invalid index type \"{given}\" for a dictionary of keys \"{key_type}\"."),
                                    );
                                }
                            }
                        }
                    }
                    if op == "=" {
                        if let (Some(x), Some(y)) = (self.ty(a), self.ty(b)) {
                            if !matches!(a, Expr::Member(..) | Expr::Index(..)) || x != "float" {
                                if assignable(self.db, &x, &y) == Some(false) {
                                    let pos = Self::pos(b).or_else(|| Self::pos(a));
                                    self.mismatch(s.line, pos, format!("Cannot assign a {y} to something that is {x}"));
                                }
                            }
                        }
                    }
                }
                SK::If(arms, els) => {
                    let before = self.sc.locals.len();
                    for (c, b) in arms {
                        self.expr(c, s.line);
                        let m = self.sc.locals.len();
                        self.narrow(c, true, s.line);
                        self.stmts(b);
                        self.sc.locals.truncate(m);
                        self.narrow(c, false, s.line);
                    }
                    if let Some(b) = els {
                        let m = self.sc.locals.len();
                        self.stmts(b);
                        self.sc.locals.truncate(m);
                    }
                    self.sc.locals.truncate(before);
                    if els.is_none() && !arms.is_empty() && arms.iter().all(|(_, b)| leaves(b)) {
                        for (c, _) in arms {
                            self.narrow(c, false, s.line);
                        }
                    }
                }
                SK::While(c, b) => {
                    self.expr(c, s.line);
                    let m = self.sc.locals.len();
                    self.narrow(c, true, s.line);
                    self.stmts(b);
                    self.sc.locals.truncate(m);
                }
                SK::For(n, t, it, b) => {
                    self.expr(it, s.line);
                    let m = self.sc.locals.len();
                    let ty = t.clone().or_else(|| {
                        if let Expr::Call(c, _) = it {
                            if matches!(&**c, Expr::Ident(r, _) if r == "range") { Some("int".into()) } else { None }
                        } else {
                            None
                        }
                    });
                    self.sc.locals.push(Sym { name: n.clone(), kind: SymKind::Local, ty, line: s.line, col: 0, detail: String::new() });
                    self.stmts(b);
                    self.sc.locals.truncate(m);
                }
                SK::Match(e, arms) => {
                    self.expr(e, s.line);
                    for (_, b) in arms {
                        let m = self.sc.locals.len();
                        self.stmts(b);
                        self.sc.locals.truncate(m);
                    }
                }
                SK::Return(e) => {
                    if let Some(x) = e {
                        self.expr(x, s.line);
                    }
                    if self.in_lambda == 0 {
                        if let Some(r) = self.ret.clone() {
                            match (e, r.as_str()) {
                                (Some(x), "void") => {
                                    if self.ty(x).is_some_and(|t| !t.is_empty() && t != "void" && t != "Variant") {
                                        self.mismatch(s.line, None, "A function declared '-> void' cannot return a value".into());
                                    }
                                }
                                (None, "void") => {}
                                (None, other) if other != "Variant" => {
                                    self.mismatch(s.line, None, format!("This function must return a {other}"))
                                }
                                (Some(x), other) => {
                                    if let Some(t) = self.ty(x) {
                                        if assignable(self.db, other, &t) == Some(false) {
                                            let pos = Self::pos(x);
                                            self.mismatch(s.line, pos, format!("Returns a {t} but the function says {other}"));
                                        }
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
                SK::Assert(a) => {
                    for e in a {
                        self.expr(e, s.line);
                    }
                }
                _ => {}
            }
        }
        self.sc.locals.truncate(n0);
    }
}

pub fn check(script: &Script, style: Style, syms: &Syms, db: &Db) -> Vec<Diag> {
    let funcs: Vec<&Func> = script.items.iter().filter_map(|i| if let Item::Func(f) = i { Some(f) } else { None }).collect();
    let mut c = C { out: vec![], sc: Scope { syms, locals: vec![], db, style }, funcs, ret: None, db, in_lambda: 0 };
    fn visit(items: &[Item], c: &mut C) {
        for it in items {
            match it {
                Item::Var(v) => {
                    if let (Some(t), Some(i)) = (v.ty.as_ref().filter(|t| *t != ":="), &v.init) {
                        if let Some(it2) = c.ty(i) {
                            if assignable(c.db, t, &it2) == Some(false) {
                                c.out.push(Diag {
                                    line: v.line,
                                    col: v.col,
                                    end: v.col + v.name.len() as u32,
                                    msg: format!("Cannot put a {it2} into '{}' which is {t}", v.name),
                                    warn: false,
                                    code: None,
                                    faded: false,
                                });
                            }
                        }
                    }
                }
                Item::Func(f) => {
                    c.sc.locals.clear();
                    for p in &f.params {
                        c.sc.locals.push(Sym {
                            name: p.name.clone(),
                            kind: SymKind::Param,
                            ty: p.ty.clone().filter(|t| t != ":="),
                            line: f.line,
                            col: 0,
                            detail: String::new(),
                        });
                    }
                    c.ret = f.ret.clone().filter(|r| r != ":=");
                    c.stmts(&f.body);
                    c.ret = None;
                }
                Item::Inner(i) => visit(&i.items, c),
                _ => {}
            }
        }
    }
    visit(&script.items, &mut c);
    c.out
}

#[cfg(test)]
#[path = "../../../tests/unit/lang/gdscript/types/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../tests/unit/lang/gdscript/types/kit_scan.rs"]
mod kit_scan;
