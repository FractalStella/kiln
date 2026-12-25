use super::ast::*;

thread_local! { static DEPTH: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }

#[derive(Default)]
struct W {
    out: String,
    ind: usize,
}
impl W {
    /// A comment at the end of the last line written.
    fn head(&mut self, text: &str) {
        let end = self.out.trim_end_matches('\n').len();
        if end == 0 {
            self.line(&format!("#{text}"), &None);
            return;
        }
        self.out.insert_str(end, &format!("  #{text}"));
    }
    fn line(&mut self, s: &str, trail: &Option<String>) {
        for _ in 0..self.ind {
            self.out.push('\t');
        }
        self.out.push_str(s);
        if let Some(t) = trail {
            self.out.push_str("  #");
            self.out.push_str(t.trim_start());
        }
        self.out.push('\n');
    }
}

fn prec(op: &str) -> u8 {
    match op {
        "or" => 1,
        "and" => 2,
        "==" | "!=" | "<" | ">" | "<=" | ">=" | "in" | "not in" => 4,
        "|" => 5,
        "^" => 6,
        "&" => 7,
        "<<" | ">>" => 8,
        "+" | "-" => 9,
        "*" | "/" | "%" => 10,
        "**" => 12,
        _ => 4,
    }
}
fn eprec(e: &Expr) -> u8 {
    match e {
        Expr::Binary(_, o, _) => prec(o),
        Expr::Ternary(..) | Expr::Lambda(..) => 0,
        Expr::Unary(o, _) => {
            if o == "not" {
                3
            } else {
                11
            }
        }
        Expr::Await(_) => 3,
        Expr::As(..) | Expr::Is(..) => 4,
        _ => 20,
    }
}

fn spread_out(inner: &Expr) -> String {
    let flat = ex(inner, 0);
    let (parts, head, close): (Vec<String>, String, &str) = match inner {
        Expr::Array(v) if flat.starts_with('[') => {
            let depth = DEPTH.with(|c| c.get());
            DEPTH.with(|c| c.set(depth + 1));
            let parts = v.iter().map(|x| ex(x, 0)).collect();
            DEPTH.with(|c| c.set(depth));
            (parts, "[".into(), "]")
        }
        Expr::Dict(v) if flat.starts_with('{') => {
            let depth = DEPTH.with(|c| c.get());
            DEPTH.with(|c| c.set(depth + 1));
            let parts = v
                .iter()
                .map(
                    |(k, x)| {
                        if matches!((k, x), (Expr::Rest, Expr::Rest)) { "..".to_string() } else { format!("{}: {}", ex(k, 0), ex(x, 0)) }
                    },
                )
                .collect();
            DEPTH.with(|c| c.set(depth));
            (parts, "{".into(), "}")
        }
        Expr::Call(_, args) if flat.ends_with(')') && !args.is_empty() => {
            let depth = DEPTH.with(|c| c.get());
            DEPTH.with(|c| c.set(depth + 1));
            let parts: Vec<String> = args.iter().map(|x| ex(x, 0)).collect();
            DEPTH.with(|c| c.set(depth));
            let tail = format!("{})", parts.join(", "));
            match flat.strip_suffix(&tail) {
                Some(head) => (parts, head.to_string(), ")"),
                None => return flat,
            }
        }
        _ => return flat,
    };
    if parts.is_empty() || parts.iter().any(|p| p.contains('\n') && p.trim_start().starts_with("func")) {
        return flat;
    }
    let depth = DEPTH.with(|c| c.get());
    let inside = "\t".repeat(depth + 1);
    let trailing = if close == ")" { "" } else { "," };
    let lines: Vec<String> = parts.iter().map(|p| format!("{inside}{p}")).collect();
    format!("{head}\n{}{trailing}\n{}{close}", lines.join(",\n"), "\t".repeat(depth))
}

fn ex(e: &Expr, min: u8) -> String {
    let s = match e {
        Expr::Multi(inner) => spread_out(inner),
        Expr::Num(n) => n.clone(),
        Expr::Str(s) => s.clone(),
        Expr::Bool(b) => b.to_string(),
        Expr::Null => "null".into(),
        Expr::SelfE => "self".into(),
        Expr::Super => "super".into(),
        Expr::Wildcard => "_".into(),
        Expr::Bind(name, _) => format!("var {name}"),
        Expr::Rest => "..".into(),
        Expr::Ident(n, _) => n.clone(),
        Expr::NodePath(p) => p.clone(),
        Expr::Unique(n) => format!("%{n}"),
        Expr::Member(b, n, _) => {
            if matches!(&**b, Expr::Ident(x, _) if x.is_empty()) {
                n.clone()
            } else {
                format!("{}.{}", ex(b, 20), n)
            }
        }
        Expr::Call(c, a) => format!("{}({})", ex(c, 20), a.iter().map(|x| ex(x, 0)).collect::<Vec<_>>().join(", ")),
        Expr::Index(a, i) => format!("{}[{}]", ex(a, 20), ex(i, 0)),
        Expr::Unary(o, a) => {
            if o == "not" {
                format!("not {}", ex(a, 4))
            } else {
                let inner = ex(a, 11);
                if inner.starts_with(['+', '-']) { format!("{o}({inner})") } else { format!("{o}{inner}") }
            }
        }
        Expr::Binary(a, o, b) => {
            let p = prec(o);
            let right = o == "**";
            format!("{} {} {}", ex(a, if right { p + 1 } else { p }), o, ex(b, if right { p } else { p + 1 }))
        }
        Expr::Ternary(c, a, b) => {
            format!("{} if {} else {}", ex(a, 1), ex(c, 1), ex(b, 0))
        }
        Expr::Array(v) => format!("[{}]", v.iter().map(|x| ex(x, 0)).collect::<Vec<_>>().join(", ")),
        Expr::Dict(v) => {
            if v.is_empty() {
                "{}".into()
            } else {
                let entry = |(k, x): &(Expr, Expr)| {
                    if matches!((k, x), (Expr::Rest, Expr::Rest)) { "..".to_string() } else { format!("{}: {}", ex(k, 0), ex(x, 0)) }
                };
                format!("{{ {} }}", v.iter().map(entry).collect::<Vec<_>>().join(", "))
            }
        }
        Expr::Lambda(ps, body) => {
            let pp: Vec<String> = ps.iter().map(param).collect();
            let simple = body.iter().all(|s| matches!(s.kind, SK::Return(_) | SK::Expr(_) | SK::Assign(..) | SK::Pass | SK::Var(_)))
                && (body.len() < 2 || !body.iter().any(|s| matches!(&s.kind, SK::Var(v) if matches!(v.init, Some(Expr::Lambda(..))))));
            if simple {
                let b: Vec<String> = body.iter().map(inline_stmt).collect();
                format!("func({}): {}", pp.join(", "), b.join("; "))
            } else {
                let d = DEPTH.with(|c| c.get());
                let mut t = W { out: String::new(), ind: d + 1 };
                gd_stmts(&mut t, body);
                DEPTH.with(|c| c.set(d));
                format!("func({}):\n{}", pp.join(", "), t.out.trim_end_matches('\n'))
            }
        }
        Expr::As(a, t) => format!("{} as {}", ex(a, 4), t),
        Expr::Is(a, t) => format!("{} is {}", ex(a, 4), t),
        Expr::Await(a) => format!("await {}", ex(a, 3)),
    };
    if eprec(e) < min { format!("({s})") } else { s }
}
fn param(p: &Param) -> String {
    let d = p.default.as_ref().map(|d| format!(" = {}", ex(d, 0))).unwrap_or_default();
    match &p.ty {
        Some(t) if t == ":=" => format!("{} := {}", p.name, d.trim_start_matches(" = ")),
        Some(t) => format!("{}: {}{}", p.name, t, d),
        None => format!("{}{}", p.name, d),
    }
}
fn inline_stmt(s: &Stmt) -> String {
    match &s.kind {
        SK::Return(Some(e)) => format!("return {}", ex(e, 0)),
        SK::Return(None) => "return".into(),
        SK::Expr(e) => ex(e, 0),
        SK::Assign(a, o, b) => format!("{} {} {}", ex(a, 0), o, ex(b, 0)),
        SK::Pass => "pass".into(),
        SK::Var(d) => gd_var(d),
        _ => "pass".into(),
    }
}

pub fn gd(s: &Script) -> String {
    let mut w = W::default();
    let mut items = s.items.clone();
    let first = |i: &Item| {
        matches!(i, Item::Tool) || matches!(i, Item::Annot(a) if matches!(a.name.as_str(), "icon" | "static_unload" | "abstract"))
    };
    if let Some(declared) = items.iter().position(|i| matches!(i, Item::Extends(_) | Item::ClassName(_)))
        && items.iter().skip(declared).any(first)
    {
        let moved: Vec<Item> = items.iter().filter(|i| first(i)).cloned().collect();
        items.retain(|i| !first(i));
        for (k, item) in moved.into_iter().enumerate() {
            items.insert(k, item);
        }
    }
    gd_items(&mut w, &items);
    w.out
}

fn annots(a: &[Annot]) -> String {
    a.iter()
        .map(|x| {
            if x.args.is_empty() {
                format!("@{} ", x.name)
            } else {
                format!("@{}({}) ", x.name, x.args.iter().map(|e| ex(e, 0)).collect::<Vec<_>>().join(", "))
            }
        })
        .collect()
}
fn gd_var(v: &VarDecl) -> String {
    let kw = match v.kind {
        VarKind::Const => "const",
        VarKind::Var => "var",
        VarKind::StaticVar => "static var",
    };
    let (ty, init) = (v.ty.clone(), v.init.as_ref().map(|e| ex(e, 0)));
    let tail = match (ty.as_deref(), init) {
        (Some(":="), Some(i)) => format!(" := {i}"),
        (Some(t), Some(i)) => format!(": {t} = {i}"),
        (Some(t), None) => format!(": {t}"),
        (None, Some(i)) => format!(" = {i}"),
        (None, None) => String::new(),
    };
    format!("{}{}{} {}{}", annots(&v.annots), if v.onready { "@onready " } else { "" }, kw, v.name, tail).replace("  ", " ")
}
fn gd_items(w: &mut W, items: &[Item]) {
    for it in items {
        DEPTH.with(|c| c.set(w.ind));
        match it {
            Item::Blank => {
                w.out.push('\n');
            }
            Item::Comment(c) => w.line(&format!("#{c}"), &None),
            Item::Tool => w.line("@tool", &None),
            Item::Annot(a) => w.line(annots(std::slice::from_ref(a)).trim_end(), &None),
            Item::Extends(t) => w.line(&format!("extends {t}"), &None),
            Item::ClassName(n) => w.line(&format!("class_name {n}"), &None),
            Item::Var(v) => {
                if v.acc.is_empty() {
                    w.line(&gd_var(v), &v.trail);
                } else {
                    w.line(&format!("{}:", gd_var(v)), &v.trail);
                    w.ind += 1;
                    let fns: Vec<String> = v.acc.iter().filter_map(|a| a.func.as_ref().map(|f| format!("{} = {f}", a.kind))).collect();
                    if !fns.is_empty() {
                        w.line(&fns.join(", "), &None);
                    }
                    for a in v.acc.iter().filter(|a| a.func.is_none()) {
                        w.line(
                            &if a.kind == "set" {
                                format!("set({}):", a.param.clone().unwrap_or_else(|| "value".into()))
                            } else {
                                "get:".to_string()
                            },
                            &None,
                        );
                        w.ind += 1;
                        gd_stmts(w, &a.body);
                        w.ind -= 1;
                    }
                    w.ind -= 1;
                }
            }
            Item::Signal(s) => {
                w.line(
                    &if s.params.is_empty() {
                        format!("signal {}", s.name)
                    } else {
                        format!("signal {}({})", s.name, s.params.iter().map(param).collect::<Vec<_>>().join(", "))
                    },
                    &None,
                );
            }
            Item::Enum(e) => {
                w.line(
                    &format!(
                        "enum {}{{ {} }}",
                        e.name.as_ref().map(|n| format!("{n} ")).unwrap_or_default(),
                        e.items
                            .iter()
                            .map(|(n, v)| v.as_ref().map(|x| format!("{n} = {}", ex(x, 0))).unwrap_or_else(|| n.clone()))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                    &None,
                );
            }
            Item::Func(f) => {
                let head = format!(
                    "{}{}func {}({}){}:",
                    annots(&f.annots),
                    if f.is_static { "static " } else { "" },
                    f.name,
                    f.params.iter().map(param).collect::<Vec<_>>().join(", "),
                    f.ret.as_ref().map(|r| format!(" -> {r}")).unwrap_or_default()
                );
                let bodyless = f.body.is_empty() && f.annots.iter().any(|a| a.name == "abstract");
                if bodyless {
                    w.line(head.trim_end_matches(':'), &None);
                } else {
                    w.line(&head, &None);
                    w.ind += 1;
                    gd_stmts(w, &f.body);
                    w.ind -= 1;
                }
            }
            Item::Inner(i) => {
                w.line(&format!("class {}{}:", i.name, i.extends.as_ref().map(|e| format!(" extends {e}")).unwrap_or_default()), &None);
                w.ind += 1;
                if i.items.is_empty() {
                    w.line("pass", &None);
                } else {
                    gd_items(w, &i.items);
                }
                w.ind -= 1;
            }
        }
    }
}
fn gd_stmts(w: &mut W, body: &[Stmt]) {
    if body.iter().all(|s| matches!(s.kind, SK::Comment(_) | SK::Blank)) {
        for s in body {
            gd_stmt(w, s);
        }
        w.line("pass", &None);
        return;
    }
    for s in body {
        gd_stmt(w, s);
    }
}
fn gd_stmt(w: &mut W, s: &Stmt) {
    DEPTH.with(|c| c.set(w.ind));
    let t = &s.trail;
    match &s.kind {
        SK::Blank => {
            w.out.push('\n');
        }
        SK::Comment(c) => w.line(&format!("#{c}"), &None),
        SK::Head(c) => w.head(c),
        SK::Expr(e) => w.line(&ex(e, 0), t),
        SK::Var(v) => w.line(&gd_var(v), t),
        SK::Assign(a, o, b) => w.line(&format!("{} {} {}", ex(a, 0), o, ex(b, 0)), t),
        SK::If(arms, els) => {
            for (i, (c, b)) in arms.iter().enumerate() {
                w.line(&format!("{} {}:", if i == 0 { "if" } else { "elif" }, ex(c, 0)), if i == 0 { t } else { &None });
                w.ind += 1;
                gd_stmts(w, b);
                w.ind -= 1;
            }
            if let Some(b) = els {
                w.line("else:", &None);
                w.ind += 1;
                gd_stmts(w, b);
                w.ind -= 1;
            }
        }
        SK::While(c, b) => {
            w.line(&format!("while {}:", ex(c, 0)), t);
            w.ind += 1;
            gd_stmts(w, b);
            w.ind -= 1;
        }
        SK::For(n, ty, it, b) => {
            w.line(
                &format!("for {}{} in {}:", n, ty.as_ref().filter(|x| *x != ":=").map(|x| format!(": {x}")).unwrap_or_default(), ex(it, 0)),
                t,
            );
            w.ind += 1;
            gd_stmts(w, b);
            w.ind -= 1;
        }
        SK::Match(e, arms) => {
            w.line(&format!("match {}:", ex(e, 0)), t);
            w.ind += 1;
            if arms.is_empty() {
                w.line("pass", &None);
            }
            for (p, b) in arms {
                w.line(&format!("{}:", p.iter().map(|x| ex(x, 0)).collect::<Vec<_>>().join(", ")), &None);
                w.ind += 1;
                gd_stmts(w, b);
                w.ind -= 1;
            }
            w.ind -= 1;
        }
        SK::Return(e) => w.line(&e.as_ref().map(|x| format!("return {}", ex(x, 0))).unwrap_or_else(|| "return".into()), t),
        SK::Annot(a) => w.line(annots(std::slice::from_ref(a)).trim_end(), &None),
        SK::Break => w.line("break", t),
        SK::Continue => w.line("continue", t),
        SK::Pass => w.line("pass", t),
        SK::Breakpoint => w.line("breakpoint", t),
        SK::Assert(a) => w.line(&format!("assert({})", a.iter().map(|x| ex(x, 0)).collect::<Vec<_>>().join(", ")), t),
    }
}
