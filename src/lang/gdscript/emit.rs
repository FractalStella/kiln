use super::ast::*;

thread_local! { static DEPTH: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }

struct W {
    out: String,
    map: Vec<u32>,
    ind: usize,
    src: u32,
    tab: &'static str,
}
impl W {
    fn head(&mut self, text: &str, c: &str) {
        let written = self.out.trim_end_matches('\n');
        let mut end = written.len();
        if c == "//" && written.rsplit('\n').next().is_some_and(|l| l.trim() == "{") {
            end = written.rfind('\n').unwrap_or(0);
        }
        if written[..end].is_empty() {
            self.line(&format!("{c}{text}"), &None, c);
            return;
        }
        let gap = if c == "//" { "  // " } else { "  #" };
        let body = if c == "//" { text.trim_start() } else { text };
        self.out.insert_str(end, &format!("{gap}{body}"));
    }
    fn line(&mut self, s: &str, trail: &Option<String>, c: &str) {
        for _ in 0..self.ind {
            self.out.push_str(self.tab);
        }
        self.out.push_str(s);
        if let Some(t) = trail {
            self.out.push_str("  ");
            self.out.push_str(c);
            if c == "//" {
                self.out.push(' ');
            }
            self.out.push_str(t.trim_start());
        }
        self.out.push('\n');
        self.map.push(self.src);
        for _ in 0..s.matches('\n').count() {
            self.map.push(self.src);
        }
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

pub struct Ctx {
    pub style: Style,
}

fn spread_out(inner: &Expr, st: Style) -> String {
    let flat = ex(inner, 0, st);
    let (parts, head, close): (Vec<String>, String, &str) = match inner {
        Expr::Array(v) if flat.starts_with('[') => {
            let depth = DEPTH.with(|c| c.get());
            DEPTH.with(|c| c.set(depth + 1));
            let parts = v.iter().map(|x| ex(x, 0, st)).collect();
            DEPTH.with(|c| c.set(depth));
            (parts, "[".into(), "]")
        }
        Expr::Dict(v) if flat.starts_with('{') => {
            let depth = DEPTH.with(|c| c.get());
            DEPTH.with(|c| c.set(depth + 1));
            let parts = v
                .iter()
                .map(|(k, x)| {
                    if matches!((k, x), (Expr::Rest, Expr::Rest)) {
                        "..".to_string()
                    } else {
                        format!("{}: {}", ex(k, 0, st), ex(x, 0, st))
                    }
                })
                .collect();
            DEPTH.with(|c| c.set(depth));
            (parts, "{".into(), "}")
        }
        Expr::Call(_, args) if flat.ends_with(')') && !args.is_empty() => {
            let depth = DEPTH.with(|c| c.get());
            DEPTH.with(|c| c.set(depth + 1));
            let parts: Vec<String> = args.iter().map(|x| ex(x, 0, st)).collect();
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
    let unit = if st == Style::Gd { "\t" } else { "    " };
    let depth = DEPTH.with(|c| c.get());
    let inside = unit.repeat(depth + 1);
    let trailing = if close == ")" { "" } else { "," };
    let lines: Vec<String> = parts.iter().map(|p| format!("{inside}{p}")).collect();
    format!("{head}\n{}{trailing}\n{}{close}", lines.join(",\n"), unit.repeat(depth))
}

fn ex(e: &Expr, min: u8, st: Style) -> String {
    let s = match e {
        Expr::Multi(inner) => spread_out(inner, st),
        Expr::Num(n) => n.clone(),
        Expr::Str(s) => s.clone(),
        Expr::Bool(b) => b.to_string(),
        Expr::Null => "null".into(),
        Expr::SelfE => {
            if st == Style::Gd {
                "self".into()
            } else {
                "this".into()
            }
        }
        Expr::Super => {
            if st == Style::Gd {
                "super".into()
            } else {
                "base".into()
            }
        }
        Expr::Wildcard => {
            if st == Style::Gd {
                "_".into()
            } else {
                "default".into()
            }
        }
        Expr::Bind(name, _) => format!("var {name}"),
        Expr::Rest => "..".into(),
        Expr::Ident(n, _) => n.clone(),
        Expr::NodePath(p) => {
            if st == Style::Cs && (p.starts_with("$\"") || p.starts_with("$'")) {
                format!("GetNode({})", &p[1..])
            } else {
                p.clone()
            }
        }
        Expr::Unique(n) => format!("%{n}"),
        Expr::Member(b, n, _) => {
            if matches!(&**b, Expr::Ident(x, _) if x.is_empty()) {
                n.clone()
            } else {
                format!("{}.{}", ex(b, 20, st), n)
            }
        }
        Expr::Call(c, a) => match &**c {
            Expr::Member(b, n, _)
                if st == Style::Cs && n == "new" && matches!(&**b, Expr::Ident(x, _) if x.starts_with(|ch: char| ch.is_uppercase())) =>
            {
                format!("new {}({})", ex(b, 20, st), a.iter().map(|x| ex(x, 0, st)).collect::<Vec<_>>().join(", "))
            }
            _ => format!("{}({})", ex(c, 20, st), a.iter().map(|x| ex(x, 0, st)).collect::<Vec<_>>().join(", ")),
        },
        Expr::Index(a, i) => format!("{}[{}]", ex(a, 20, st), ex(i, 0, st)),
        Expr::Unary(o, a) => {
            if o == "not" {
                format!("{}{}", if st == Style::Gd { "not " } else { "!" }, ex(a, 4, st))
            } else {
                let inner = ex(a, 11, st);
                if inner.starts_with(['+', '-']) { format!("{o}({inner})") } else { format!("{o}{inner}") }
            }
        }
        Expr::Binary(a, o, b) => {
            let p = prec(o);
            let right = o == "**";
            let op = if st == Style::Cs {
                match o.as_str() {
                    "and" => "&&",
                    "or" => "||",
                    x => x,
                }
            } else {
                o.as_str()
            };
            format!("{} {} {}", ex(a, if right { p + 1 } else { p }, st), op, ex(b, if right { p } else { p + 1 }, st))
        }
        Expr::Ternary(c, a, b) => {
            if st == Style::Gd {
                format!("{} if {} else {}", ex(a, 1, st), ex(c, 1, st), ex(b, 0, st))
            } else {
                format!("{} ? {} : {}", ex(c, 1, st), ex(a, 1, st), ex(b, 0, st))
            }
        }
        Expr::Array(v) => format!("[{}]", v.iter().map(|x| ex(x, 0, st)).collect::<Vec<_>>().join(", ")),
        Expr::Dict(v) => {
            if v.is_empty() {
                "{}".into()
            } else {
                let entry = |(k, x): &(Expr, Expr)| {
                    if matches!((k, x), (Expr::Rest, Expr::Rest)) {
                        "..".to_string()
                    } else {
                        format!("{}: {}", ex(k, 0, st), ex(x, 0, st))
                    }
                };
                format!("{{ {} }}", v.iter().map(entry).collect::<Vec<_>>().join(", "))
            }
        }
        Expr::Lambda(ps, body) => {
            let pp: Vec<String> = ps.iter().map(|p| param(p, st)).collect();
            let simple = body.iter().all(|s| matches!(s.kind, SK::Return(_) | SK::Expr(_) | SK::Assign(..) | SK::Pass | SK::Var(_)))
                && (body.len() < 2 || !body.iter().any(|s| matches!(&s.kind, SK::Var(v) if matches!(v.init, Some(Expr::Lambda(..))))));
            if st == Style::Gd {
                if simple {
                    let b: Vec<String> = body.iter().map(|s| inline_stmt(s, st)).collect();
                    format!("func({}): {}", pp.join(", "), b.join("; "))
                } else {
                    let d = DEPTH.with(|c| c.get());
                    let mut t = W { out: String::new(), map: vec![], ind: d + 1, src: 0, tab: "\t" };
                    gd_stmts(&mut t, body);
                    DEPTH.with(|c| c.set(d));
                    format!("func({}):\n{}", pp.join(", "), t.out.trim_end_matches('\n'))
                }
            } else if simple && body.len() == 1 {
                if let SK::Return(Some(e)) = &body[0].kind {
                    let made = ex(e, 0, st);
                    if made.starts_with('{') {
                        format!("({}) => ({made})", pp.join(", "))
                    } else {
                        format!("({}) => {made}", pp.join(", "))
                    }
                } else {
                    format!("({}) => {{ {}; }}", pp.join(", "), inline_stmt(&body[0], st))
                }
            } else if simple {
                format!(
                    "({}) => {{ {} }}",
                    pp.join(", "),
                    body.iter().map(|s| format!("{};", inline_stmt(s, st))).collect::<Vec<_>>().join(" ")
                )
            } else {
                let d = DEPTH.with(|c| c.get());
                let mut t = W { out: String::new(), map: vec![], ind: d + 1, src: 0, tab: "    " };
                cs_stmts(&mut t, body);
                DEPTH.with(|c| c.set(d));
                format!("({}) => {{\n{}\n{}}}", pp.join(", "), t.out.trim_end_matches('\n'), "    ".repeat(d))
            }
        }
        Expr::As(a, t) => format!("{} as {}", ex(a, 4, st), t),
        Expr::Is(a, t) => format!("{} is {}", ex(a, 4, st), t),
        Expr::Await(a) => format!("await {}", ex(a, 3, st)),
    };
    if eprec(e) < min { format!("({s})") } else { s }
}
fn cty(t: &str) -> String {
    t.replace('[', "<").replace(']', ">")
}
fn param(p: &Param, st: Style) -> String {
    let d = p.default.as_ref().map(|d| format!(" = {}", ex(d, 0, st))).unwrap_or_default();
    match (&p.ty, st) {
        (Some(t), Style::Gd) if t == ":=" => format!("{} := {}", p.name, d.trim_start_matches(" = ")),
        (Some(t), Style::Cs) if t == ":=" => format!("{} := {}", p.name, d.trim_start_matches(" = ")),
        (Some(t), Style::Gd) => format!("{}: {}{}", p.name, t, d),
        (Some(t), Style::Cs) => format!("{} {}{}", cty(t), p.name, d),
        (None, _) => format!("{}{}", p.name, d),
    }
}
fn cs_value(v: &VarDecl) -> String {
    let sign = if v.ty.as_deref() == Some(":=") { ":=" } else { "=" };
    v.init.as_ref().map(|e| format!(" {sign} {}", ex(e, 0, Style::Cs))).unwrap_or_default()
}
fn cs_type(v: &VarDecl) -> String {
    v.ty.as_ref().filter(|t| *t != ":=").map(|t| cty(t)).unwrap_or_else(|| "var".into())
}
fn cs_local(v: &VarDecl) -> String {
    let kw = if v.kind == VarKind::Const { "const " } else { "" };
    format!("{kw}{} {}{}", cs_type(v), v.name, cs_value(v))
}
fn inline_stmt(s: &Stmt, st: Style) -> String {
    match &s.kind {
        SK::Return(Some(e)) => format!("return {}", ex(e, 0, st)),
        SK::Return(None) => "return".into(),
        SK::Expr(e) => ex(e, 0, st),
        SK::Assign(a, o, b) => format!("{} {} {}", ex(a, 0, st), o, ex(b, 0, st)),
        SK::Pass => "pass".into(),
        SK::Var(d) => {
            if st == Style::Gd {
                gd_var(d)
            } else {
                cs_local(d)
            }
        }
        _ => "pass".into(),
    }
}

// ---------------- GDScript
pub fn gd(s: &Script) -> (String, Vec<u32>) {
    let mut w = W { out: String::new(), map: vec![], ind: 0, src: 0, tab: "\t" };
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
    (w.out, w.map)
}

fn annots(a: &[Annot]) -> String {
    a.iter()
        .map(|x| {
            if x.args.is_empty() {
                format!("@{} ", x.name)
            } else {
                format!("@{}({}) ", x.name, x.args.iter().map(|e| ex(e, 0, Style::Gd)).collect::<Vec<_>>().join(", "))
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
    let (ty, init) = (v.ty.clone(), v.init.as_ref().map(|e| ex(e, 0, Style::Gd)));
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
    let mut first = true;
    for it in items {
        DEPTH.with(|c| c.set(w.ind));
        match it {
            Item::Blank => {
                w.out.push('\n');
                w.map.push(w.src);
            }
            Item::Comment(c) => w.line(&format!("#{c}"), &None, "#"),
            Item::CsName(_) => {}
            Item::Tool => w.line("@tool", &None, "#"),
            Item::Annot(a) => w.line(annots(std::slice::from_ref(a)).trim_end(), &None, "#"),
            Item::Extends(t) => w.line(&format!("extends {t}"), &None, "#"),
            Item::ClassName(n) => w.line(&format!("class_name {n}"), &None, "#"),
            Item::Var(v) => {
                w.src = v.line;
                if v.acc.is_empty() {
                    w.line(&gd_var(v), &v.trail, "#");
                } else {
                    w.line(&format!("{}:", gd_var(v)), &v.trail, "#");
                    w.ind += 1;
                    let fns: Vec<String> = v.acc.iter().filter_map(|a| a.func.as_ref().map(|f| format!("{} = {f}", a.kind))).collect();
                    if !fns.is_empty() {
                        w.line(&fns.join(", "), &None, "#");
                    }
                    for a in v.acc.iter().filter(|a| a.func.is_none()) {
                        w.line(
                            &if a.kind == "set" {
                                format!("set({}):", a.param.clone().unwrap_or_else(|| "value".into()))
                            } else {
                                "get:".to_string()
                            },
                            &None,
                            "#",
                        );
                        w.ind += 1;
                        gd_stmts(w, &a.body);
                        w.ind -= 1;
                    }
                    w.ind -= 1;
                }
            }
            Item::Signal(s) => {
                w.src = s.line;
                w.line(
                    &if s.params.is_empty() {
                        format!("signal {}", s.name)
                    } else {
                        format!("signal {}({})", s.name, s.params.iter().map(|p| param(p, Style::Gd)).collect::<Vec<_>>().join(", "))
                    },
                    &None,
                    "#",
                );
            }
            Item::Enum(e) => {
                w.src = e.line;
                w.line(
                    &format!(
                        "enum {}{{ {} }}",
                        e.name.as_ref().map(|n| format!("{n} ")).unwrap_or_default(),
                        e.items
                            .iter()
                            .map(|(n, v)| v.as_ref().map(|x| format!("{n} = {}", ex(x, 0, Style::Gd))).unwrap_or_else(|| n.clone()))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                    &None,
                    "#",
                );
            }
            Item::Func(f) => {
                w.src = f.line;
                let head = format!(
                    "{}{}func {}({}){}:",
                    annots(&f.annots),
                    if f.is_static { "static " } else { "" },
                    f.name,
                    f.params.iter().map(|p| param(p, Style::Gd)).collect::<Vec<_>>().join(", "),
                    f.ret.as_ref().map(|r| format!(" -> {r}")).unwrap_or_default()
                );
                let bodyless = f.body.is_empty() && f.annots.iter().any(|a| a.name == "abstract");
                if bodyless {
                    w.line(head.trim_end_matches(':'), &None, "#");
                } else {
                    w.line(&head, &None, "#");
                    w.ind += 1;
                    gd_stmts(w, &f.body);
                    w.ind -= 1;
                }
            }
            Item::Inner(i) => {
                w.src = i.line;
                w.line(
                    &format!("class {}{}:", i.name, i.extends.as_ref().map(|e| format!(" extends {e}")).unwrap_or_default()),
                    &None,
                    "#",
                );
                w.ind += 1;
                if i.items.is_empty() {
                    w.line("pass", &None, "#");
                } else {
                    gd_items(w, &i.items);
                }
                w.ind -= 1;
            }
        }
        first = false;
    }
    let _ = first;
}
fn gd_stmts(w: &mut W, body: &[Stmt]) {
    if body.iter().all(|s| matches!(s.kind, SK::Comment(_) | SK::Blank)) {
        for s in body {
            gd_stmt(w, s);
        }
        w.line("pass", &None, "#");
        return;
    }
    for s in body {
        gd_stmt(w, s);
    }
}
fn gd_stmt(w: &mut W, s: &Stmt) {
    DEPTH.with(|c| c.set(w.ind));
    w.src = s.line;
    let t = &s.trail;
    match &s.kind {
        SK::Blank => {
            w.out.push('\n');
            w.map.push(s.line);
        }
        SK::Comment(c) => w.line(&format!("#{c}"), &None, "#"),
        SK::Head(c) => w.head(c, "#"),
        SK::Expr(e) => w.line(&ex(e, 0, Style::Gd), t, "#"),
        SK::Var(v) => w.line(&gd_var(v), t, "#"),
        SK::Assign(a, o, b) => w.line(&format!("{} {} {}", ex(a, 0, Style::Gd), o, ex(b, 0, Style::Gd)), t, "#"),
        SK::If(arms, els) => {
            for (i, (c, b)) in arms.iter().enumerate() {
                w.line(&format!("{} {}:", if i == 0 { "if" } else { "elif" }, ex(c, 0, Style::Gd)), if i == 0 { t } else { &None }, "#");
                w.ind += 1;
                gd_stmts(w, b);
                w.ind -= 1;
            }
            if let Some(b) = els {
                w.line("else:", &None, "#");
                w.ind += 1;
                gd_stmts(w, b);
                w.ind -= 1;
            }
        }
        SK::While(c, b) => {
            w.line(&format!("while {}:", ex(c, 0, Style::Gd)), t, "#");
            w.ind += 1;
            gd_stmts(w, b);
            w.ind -= 1;
        }
        SK::For(n, ty, it, b) => {
            w.line(
                &format!(
                    "for {}{} in {}:",
                    n,
                    ty.as_ref().filter(|x| *x != ":=").map(|x| format!(": {x}")).unwrap_or_default(),
                    ex(it, 0, Style::Gd)
                ),
                t,
                "#",
            );
            w.ind += 1;
            gd_stmts(w, b);
            w.ind -= 1;
        }
        SK::Match(e, arms) => {
            w.line(&format!("match {}:", ex(e, 0, Style::Gd)), t, "#");
            w.ind += 1;
            if arms.is_empty() {
                w.line("pass", &None, "#");
            }
            for (p, b) in arms {
                w.line(&format!("{}:", p.iter().map(|x| ex(x, 0, Style::Gd)).collect::<Vec<_>>().join(", ")), &None, "#");
                w.ind += 1;
                gd_stmts(w, b);
                w.ind -= 1;
            }
            w.ind -= 1;
        }
        SK::Return(e) => w.line(&e.as_ref().map(|x| format!("return {}", ex(x, 0, Style::Gd))).unwrap_or_else(|| "return".into()), t, "#"),
        SK::Annot(a) => w.line(annots(std::slice::from_ref(a)).trim_end(), &None, "#"),
        SK::Break => w.line("break", t, "#"),
        SK::Continue => w.line("continue", t, "#"),
        SK::Pass => w.line("pass", t, "#"),
        SK::Breakpoint => w.line("breakpoint", t, "#"),
        SK::Assert(a) => w.line(&format!("assert({})", a.iter().map(|x| ex(x, 0, Style::Gd)).collect::<Vec<_>>().join(", ")), t, "#"),
    }
}

// ---------------- C#-like
pub fn cs(s: &Script, class_hint: &str) -> (String, Vec<u32>) {
    let mut w = W { out: String::new(), map: vec![], ind: 0, src: 0, tab: "    " };
    let (mut tool, mut cname, mut ext, mut csname) = (false, None, None, None);
    for it in &s.items {
        match it {
            Item::Tool => tool = true,
            Item::ClassName(n) => cname = Some(n.clone()),
            Item::CsName(n) => csname = Some(n.clone()),
            Item::Extends(e) => ext = Some(e.clone()),
            _ => {}
        }
    }
    w.line("using Godot;", &None, "//");
    w.out.push('\n');
    w.map.push(0);
    if tool {
        w.line("[Tool]", &None, "//");
    }
    if cname.is_some() {
        w.line("[GlobalClass]", &None, "//");
    }
    w.line(
        &format!(
            "public partial class {}{}",
            cname.clone().or(csname).unwrap_or_else(|| class_hint.to_string()),
            ext.map(|e| format!(" : {e}")).unwrap_or_default()
        ),
        &None,
        "//",
    );
    w.line("{", &None, "//");
    w.ind += 1;
    let rest: Vec<Item> =
        s.items.iter().filter(|i| !matches!(i, Item::Tool | Item::ClassName(_) | Item::CsName(_) | Item::Extends(_))).cloned().collect();
    cs_items(&mut w, &rest);
    w.ind -= 1;
    w.line("}", &None, "//");
    (w.out, w.map)
}
fn cs_attrs(a: &[Annot], onready: bool) -> String {
    let mut parts = vec![];
    for x in a {
        let n = &x.name;
        match n.as_str() {
            "export" => parts.push("Export".to_string()),
            "export_range" if x.args.iter().all(|e| matches!(e, Expr::Num(_) | Expr::Str(_) | Expr::Unary(..))) => parts.push(format!(
                "Export(PropertyHint.Range, \"{}\")",
                x.args.iter().map(|e| ex(e, 0, Style::Cs).trim_matches('"').to_string()).collect::<Vec<_>>().join(",")
            )),
            "export_enum" => parts.push(format!(
                "Export(PropertyHint.Enum, \"{}\")",
                x.args.iter().map(|e| ex(e, 0, Style::Cs).trim_matches('"').to_string()).collect::<Vec<_>>().join(",")
            )),
            "export_file" => parts.push("Export(PropertyHint.File)".into()),
            "export_dir" => parts.push("Export(PropertyHint.Dir)".into()),
            "export_multiline" => parts.push("Export(PropertyHint.MultilineText)".into()),
            o => parts.push(format!(
                "{}{}",
                super::names::to_pascal(o),
                if x.args.is_empty() {
                    String::new()
                } else {
                    format!("({})", x.args.iter().map(|e| ex(e, 0, Style::Cs)).collect::<Vec<_>>().join(", "))
                }
            )),
        }
    }
    if onready {
        parts.push("Onready".into());
    }
    if parts.is_empty() { String::new() } else { format!("[{}] ", parts.join(", ")) }
}
fn cs_items(w: &mut W, items: &[Item]) {
    for it in items {
        DEPTH.with(|c| c.set(w.ind));
        match it {
            Item::Blank => {
                w.out.push('\n');
                w.map.push(w.src);
            }
            Item::Comment(c) => w.line(&format!("//{c}"), &None, "//"),
            Item::Annot(a) => w.line(cs_attrs(std::slice::from_ref(a), false).trim(), &None, "//"),
            Item::Var(v) if !v.acc.is_empty() => {
                w.src = v.line;
                let ty = v.ty.clone().filter(|t| t != ":=").map(|t| cty(&t)).unwrap_or_else(|| "var".into());
                w.line(
                    &format!(
                        "{}{}{}{} {}",
                        cs_attrs(&v.annots, v.onready),
                        cs_head(&v.mods),
                        if v.kind == VarKind::StaticVar { "static " } else { "" },
                        ty,
                        v.name
                    ),
                    &v.trail,
                    "//",
                );
                w.line("{", &None, "//");
                w.ind += 1;
                for a in &v.acc {
                    if let Some(f) = &a.func {
                        w.line(&format!("{} = {f};", a.kind), &None, "//");
                        continue;
                    }
                    w.line(
                        &if a.kind == "set" {
                            match &a.param {
                                Some(p) => format!("set({p})"),
                                None => "set".to_string(),
                            }
                        } else {
                            "get".to_string()
                        },
                        &None,
                        "//",
                    );
                    w.line("{", &None, "//");
                    w.ind += 1;
                    cs_stmts(w, &a.body);
                    w.ind -= 1;
                    w.line("}", &None, "//");
                }
                w.ind -= 1;
                w.line(
                    &match &v.init {
                        Some(e) => format!("}} = {};", ex(e, 0, Style::Cs)),
                        None => "}".to_string(),
                    },
                    &None,
                    "//",
                );
            }
            Item::Var(v) => {
                w.src = v.line;
                let kw = format!(
                    "{}{}",
                    cs_head(&v.mods),
                    match v.kind {
                        VarKind::Const => "const ",
                        VarKind::StaticVar => "static ",
                        VarKind::Var => "",
                    }
                );
                w.line(&format!("{}{}{} {}{};", cs_attrs(&v.annots, v.onready), kw, cs_type(v), v.name, cs_value(v)), &v.trail, "//");
            }
            Item::Signal(s) => {
                w.src = s.line;
                w.line(
                    &format!("signal {}({});", s.name, s.params.iter().map(|p| param(p, Style::Cs)).collect::<Vec<_>>().join(", ")),
                    &None,
                    "//",
                );
            }
            Item::Enum(e) => {
                w.src = e.line;
                w.line(
                    &format!(
                        "enum {} {{ {} }}",
                        e.name.clone().unwrap_or_default(),
                        e.items
                            .iter()
                            .map(|(n, v)| v.as_ref().map(|x| format!("{n} = {}", ex(x, 0, Style::Cs))).unwrap_or_else(|| n.clone()))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                    &None,
                    "//",
                );
            }
            Item::Func(f) => {
                w.src = f.line;
                w.line(
                    &format!(
                        "{}{}{}{} {}({})",
                        cs_attrs(&f.annots, false),
                        cs_head(&f.mods),
                        if f.is_static { "static " } else { "" },
                        f.ret.as_deref().map(cty).unwrap_or_else(|| "var".into()),
                        f.name,
                        f.params.iter().map(|p| param(p, Style::Cs)).collect::<Vec<_>>().join(", ")
                    ),
                    &None,
                    "//",
                );
                w.line("{", &None, "//");
                w.ind += 1;
                cs_stmts(w, &f.body);
                w.ind -= 1;
                w.line("}", &None, "//");
            }
            Item::Inner(i) => {
                w.src = i.line;
                w.line(&format!("class {}{}", i.name, i.extends.as_ref().map(|e| format!(" : {e}")).unwrap_or_default()), &None, "//");
                w.line("{", &None, "//");
                w.ind += 1;
                cs_items(w, &i.items);
                w.ind -= 1;
                w.line("}", &None, "//");
            }
            Item::Tool | Item::ClassName(_) | Item::CsName(_) | Item::Extends(_) => {}
        }
    }
}
fn cs_head(mods: &[String]) -> String {
    let access = mods.iter().any(|m| matches!(m.as_str(), "public" | "private" | "protected" | "internal"));
    let mut out = if access { String::new() } else { "public ".to_string() };
    for m in mods {
        out.push_str(m);
        out.push(' ');
    }
    out
}
fn cs_stmts(w: &mut W, body: &[Stmt]) {
    for s in body {
        cs_stmt(w, s);
    }
}
fn cs_stmt(w: &mut W, s: &Stmt) {
    DEPTH.with(|c| c.set(w.ind));
    w.src = s.line;
    let t = &s.trail;
    let st = Style::Cs;
    match &s.kind {
        SK::Blank => {
            w.out.push('\n');
            w.map.push(s.line);
        }
        SK::Comment(c) => w.line(&format!("//{c}"), &None, "//"),
        SK::Head(c) => w.head(c, "//"),
        SK::Expr(e) => w.line(&format!("{};", ex(e, 0, st)), t, "//"),
        SK::Var(v) => w.line(&format!("{};", cs_local(v)), t, "//"),
        SK::Assign(a, o, b) => w.line(&format!("{} {} {};", ex(a, 0, st), o, ex(b, 0, st)), t, "//"),
        SK::If(arms, els) => {
            for (i, (c, b)) in arms.iter().enumerate() {
                w.line(&format!("{}if ({})", if i == 0 { "" } else { "else " }, ex(c, 0, st)), if i == 0 { t } else { &None }, "//");
                w.line("{", &None, "//");
                w.ind += 1;
                cs_stmts(w, b);
                w.ind -= 1;
                w.line("}", &None, "//");
            }
            if let Some(b) = els {
                w.line("else", &None, "//");
                w.line("{", &None, "//");
                w.ind += 1;
                cs_stmts(w, b);
                w.ind -= 1;
                w.line("}", &None, "//");
            }
        }
        SK::While(c, b) => {
            w.line(&format!("while ({})", ex(c, 0, st)), t, "//");
            w.line("{", &None, "//");
            w.ind += 1;
            cs_stmts(w, b);
            w.ind -= 1;
            w.line("}", &None, "//");
        }
        SK::For(n, ty, it, b) => {
            let head = if let Expr::Call(c, a) = it {
                if matches!(&**c, Expr::Ident(r, _) if r == "range") && (a.len() == 1 || a.len() == 2) && ty.is_none() {
                    let (lo, hi) = if a.len() == 1 { ("0".to_string(), ex(&a[0], 0, st)) } else { (ex(&a[0], 0, st), ex(&a[1], 0, st)) };
                    Some(format!("for (int {n} = {lo}; {n} < {hi}; {n}++)"))
                } else {
                    None
                }
            } else {
                None
            };
            w.line(
                &head.unwrap_or_else(|| {
                    format!(
                        "foreach ({} {} in {})",
                        ty.clone().filter(|x| x != ":=").map(|x| cty(&x)).unwrap_or_else(|| "var".into()),
                        n,
                        ex(it, 0, st)
                    )
                }),
                t,
                "//",
            );
            w.line("{", &None, "//");
            w.ind += 1;
            cs_stmts(w, b);
            w.ind -= 1;
            w.line("}", &None, "//");
        }
        SK::Match(e, arms) => {
            w.line(&format!("switch ({})", ex(e, 0, st)), t, "//");
            w.line("{", &None, "//");
            w.ind += 1;
            for (p, b) in arms {
                for (i, x) in p.iter().enumerate() {
                    let last = i + 1 == p.len();
                    let _ = last;
                    if matches!(x, Expr::Wildcard) {
                        w.line("default:", &None, "//");
                    } else {
                        w.line(&format!("case {}:", ex(x, 0, st)), &None, "//");
                    }
                }
                w.ind += 1;
                cs_stmts(w, b);
                if !matches!(b.last().map(|x| &x.kind), Some(SK::Return(_)) | Some(SK::Continue)) {
                    w.line("break;", &None, "//");
                }
                w.ind -= 1;
            }
            w.ind -= 1;
            w.line("}", &None, "//");
        }
        SK::Return(e) => w.line(&e.as_ref().map(|x| format!("return {};", ex(x, 0, st))).unwrap_or_else(|| "return;".into()), t, "//"),
        SK::Annot(a) => w.line(cs_attrs(std::slice::from_ref(a), false).trim(), &None, "//"),
        SK::Break => w.line("break;", t, "//"),
        SK::Continue => w.line("continue;", t, "//"),
        SK::Pass => {
            if let Some(note) = t {
                w.line(&format!("// {}", note.trim_start().trim_start_matches('#').trim_start()), &None, "//")
            }
        }
        SK::Breakpoint => w.line("breakpoint;", t, "//"),
        SK::Assert(a) => w.line(&format!("assert({});", a.iter().map(|x| ex(x, 0, st)).collect::<Vec<_>>().join(", ")), t, "//"),
    }
}
