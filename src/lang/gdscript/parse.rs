use super::{ast::*, lex::*};

type R<X> = Result<X, Diag>;

pub struct P {
    toks: Vec<Tok>,
    i: usize,
    style: Style,
    last_line: u32,
    base_var: bool,
    no_null: bool,
    lost: Vec<String>,
    generics: Vec<String>,
    inline_lambdas: usize,
    keep_layout: bool,
}

impl P {
    pub fn new_expr(src: &str, style: Style) -> Option<Expr> {
        let toks = lex(src, style).ok()?;
        let mut p = P {
            toks,
            i: 0,
            style,
            last_line: 0,
            base_var: false,
            no_null: false,
            lost: vec![],
            generics: vec![],
            inline_lambdas: 0,
            keep_layout: false,
        };
        let e = p.expr().ok()?;
        if matches!(p.t(), T::Eof | T::Nl) { Some(e) } else { None }
    }
}

const MODS: &[&str] = &[
    "public",
    "private",
    "protected",
    "internal",
    "static",
    "override",
    "virtual",
    "partial",
    "readonly",
    "async",
    "new",
    "abstract",
    "sealed",
    "extern",
    "unsafe",
    "volatile",
    "const",
];

pub fn parse_keeping_layout(src: &str, style: Style) -> Result<Script, Diag> {
    parse_with(src, style, true)
}

pub fn parse(src: &str, style: Style) -> Result<Script, Diag> {
    parse_with(src, style, false)
}

fn parse_with(src: &str, style: Style, keep_layout: bool) -> Result<Script, Diag> {
    let toks = lex(src, style)?;
    let mut p = P {
        toks,
        i: 0,
        style,
        last_line: 0,
        base_var: false,
        no_null: false,
        lost: vec![],
        generics: vec![],
        inline_lambdas: 0,
        keep_layout,
    };
    match style {
        Style::Gd => p.gd_script(),
        Style::Cs => p.cs_script(),
    }
}

pub fn norm_ty(s: &str) -> String {
    match s {
        "string" => "String".into(),
        "double" | "single" | "Single" | "Double" | "float64" => "float".into(),
        "long" | "short" | "byte" | "uint" | "ulong" | "int32" | "int64" => "int".into(),
        "object" => "Variant".into(),
        "List" => "Array".into(),
        "Boolean" => "bool".into(),
        o => o.to_string(),
    }
}

impl P {
    fn t(&self) -> &T {
        &self.toks[self.i].t
    }
    fn at(&self, n: usize) -> &T {
        &self.toks[(self.i + n).min(self.toks.len() - 1)].t
    }
    fn tok(&self) -> &Tok {
        &self.toks[self.i]
    }
    fn next(&mut self) -> Tok {
        let t = self.toks[self.i].clone();
        self.last_line = t.line;
        if self.i + 1 < self.toks.len() {
            self.i += 1;
        }
        t
    }
    fn err<X>(&self, m: impl Into<String>) -> R<X> {
        let k = self.tok();
        if self.i > 0 && k.line > self.toks[self.i - 1].line && !matches!(self.toks[self.i - 1].t, T::Nl | T::Indent | T::Dedent) {
            let p = &self.toks[self.i - 1];
            return Err(Diag { line: p.line, col: p.end, end: p.end + 1, msg: m.into(), warn: false, code: None, faded: false });
        }
        Err(Diag { line: k.line, col: k.col, end: k.end.max(k.col + 1), msg: m.into(), warn: false, code: None, faded: false })
    }
    fn is_op(&self, s: &str) -> bool {
        matches!(self.t(), T::Op(o) if o == s)
    }
    fn is_op_at(&self, n: usize, s: &str) -> bool {
        matches!(self.at(n), T::Op(o) if o == s)
    }
    fn eat_op(&mut self, s: &str) -> bool {
        if self.is_op(s) {
            self.next();
            true
        } else {
            false
        }
    }
    fn expect_op(&mut self, s: &str) -> R<()> {
        if self.eat_op(s) { Ok(()) } else { self.err(format!("Expected '{s}'")) }
    }
    fn is_id(&self, s: &str) -> bool {
        matches!(self.t(), T::Id(o) if o == s)
    }
    fn is_id_at(&self, n: usize, s: &str) -> bool {
        matches!(self.at(n), T::Id(o) if o == s)
    }
    fn eat_id(&mut self, s: &str) -> bool {
        if self.is_id(s) {
            self.next();
            true
        } else {
            false
        }
    }
    fn eat_inferred(&mut self) -> bool {
        if self.is_op(":=") {
            self.next();
            true
        } else if self.is_op(":") && self.is_op_at(1, "=") {
            self.next();
            self.next();
            true
        } else {
            false
        }
    }
    fn extends_target(&mut self) -> R<String> {
        if let T::Str(path) = self.t().clone() {
            self.next();
            let mut text = path;
            while self.is_op(".") {
                self.next();
                let (n, _) = self.ident()?;
                text.push('.');
                text.push_str(&n);
            }
            Ok(text)
        } else {
            self.ty()
        }
    }
    fn is_rest_marker(&self) -> bool {
        self.is_op(".") && self.is_op_at(1, ".")
    }
    fn pattern(&mut self) -> R<Expr> {
        if self.is_id("_") || (self.style == Style::Cs && self.is_id("default")) {
            self.next();
            return Ok(Expr::Wildcard);
        }
        if self.is_id("var") {
            self.next();
            let (name, position) = self.ident()?;
            return Ok(Expr::Bind(name, position));
        }
        if self.is_rest_marker() {
            self.next();
            self.next();
            return Ok(Expr::Rest);
        }
        if self.is_op("[") {
            self.next();
            let mut items: Vec<Expr> = vec![];
            self.skip_comments();
            while !self.is_op("]") {
                items.push(self.pattern()?);
                self.skip_comments();
                if !self.eat_op(",") {
                    break;
                }
                self.skip_comments();
            }
            self.expect_op("]")?;
            return Ok(Expr::Array(items));
        }
        if self.is_op("{") {
            self.next();
            let mut pairs: Vec<(Expr, Expr)> = vec![];
            self.skip_comments();
            while !self.is_op("}") {
                if self.is_rest_marker() {
                    self.next();
                    self.next();
                    pairs.push((Expr::Rest, Expr::Rest));
                } else {
                    let key: Expr = self.expr()?;
                    let value: Expr = if self.eat_op(":") { self.pattern()? } else { Expr::Wildcard };
                    pairs.push((key, value));
                }
                self.skip_comments();
                if !self.eat_op(",") {
                    break;
                }
                self.skip_comments();
            }
            self.expect_op("}")?;
            return Ok(Expr::Dict(pairs));
        }
        self.expr()
    }
    fn slash_touches(&self) -> bool {
        let slash = self.tok();
        let before = &self.toks[self.i.saturating_sub(1)];
        let after = &self.toks[(self.i + 1).min(self.toks.len() - 1)];
        before.end == slash.col && after.col == slash.end && after.line == slash.line
    }
    fn skip_comments(&mut self) {
        while let T::Comment(c) = self.t().clone() {
            self.lost.push(c);
            self.next();
        }
    }
    fn lost_items(&mut self, items: &mut Vec<Item>) {
        let at = items.len().saturating_sub(1);
        for (k, c) in std::mem::take(&mut self.lost).into_iter().enumerate() {
            items.insert(at + k, Item::Comment(c));
        }
    }
    fn ident(&mut self) -> R<(String, Pos)> {
        if let T::Id(s) = self.t().clone() {
            if s == "base" {
                self.base_var = true;
            }
            let k = self.next();
            Ok((s, Pos { line: k.line, col: k.col }))
        } else {
            self.err("Expected a name")
        }
    }
    fn skip_nl(&mut self) {
        while matches!(self.t(), T::Nl) {
            self.next();
        }
    }
    fn trail(&mut self) -> Option<String> {
        if let T::Comment(c) = self.t().clone() {
            if !self.tok().own {
                self.next();
                return Some(c);
            }
        }
        None
    }

    fn ty(&mut self) -> R<String> {
        let (mut n, _) = if self.style == Style::Cs
            && let T::Str(path) = self.t().clone()
        {
            let k = self.next();
            (path, Pos { line: k.line, col: k.col })
        } else {
            self.ident()?
        };
        while self.is_op(".") {
            self.next();
            let (m, _) = self.ident()?;
            n = format!("{n}.{m}");
        }
        let n = if self.style == Style::Cs { norm_ty(&n) } else { n };
        if self.generics.contains(&n) {
            while self.eat_op("?") {}
            if self.is_op("[") && self.is_op_at(1, "]") {
                self.next();
                self.next();
                return Ok("Array".into());
            }
            return Ok("Variant".into());
        }
        let close = if self.style == Style::Cs { Some(("<", ">")) } else { Some(("[", "]")) };
        if let Some((o, c)) = close {
            if self.is_op(o) && !(self.style == Style::Cs && self.is_op_at(1, "]")) {
                self.next();
                let mut args = vec![];
                loop {
                    args.push(self.ty()?);
                    if !self.eat_op(",") {
                        break;
                    }
                }
                if !self.eat_op(c) {
                    return self.err(format!("Expected '{c}'"));
                }
                return Ok(format!("{n}[{}]", args.join(", ")));
            }
        }
        if self.style == Style::Cs && matches!(n.as_str(), "Array" | "Dictionary") && self.is_op("[") && matches!(self.at(1), T::Id(_)) {
            self.next();
            let mut args = vec![];
            loop {
                args.push(self.ty()?);
                if !self.eat_op(",") {
                    break;
                }
            }
            self.expect_op("]")?;
            return Ok(format!("{n}[{}]", args.join(", ")));
        }
        if self.style == Style::Cs && self.is_op("[") && self.is_op_at(1, "]") {
            self.next();
            self.next();
            return Ok(if n == "byte" { "PackedByteArray".into() } else { format!("Array[{n}]") });
        }
        if self.style == Style::Cs && !self.no_null && self.is_op("?") && !matches!(self.at(1), T::Op(_)) {
            self.next();
        }
        Ok(n)
    }

    // ---------- expressions
    fn prec(&self) -> Option<(u8, String, bool)> {
        let s = match self.t() {
            T::Op(o) => o.clone(),
            T::Id(o) if matches!(o.as_str(), "and" | "or" | "in" | "is" | "as") => o.clone(),
            T::Id(o) if o == "not" && self.is_id_at(1, "in") => "not in".into(),
            _ => return None,
        };
        let (p, r) = match s.as_str() {
            "or" | "||" => (1, false),
            "and" | "&&" => (2, false),
            "==" | "!=" | "<" | ">" | "<=" | ">=" | "in" | "not in" | "is" | "as" => (4, false),
            "|" => (5, false),
            "^" => (6, false),
            "&" => (7, false),
            "<<" | ">>" => (8, false),
            "+" | "-" => (9, false),
            "*" | "/" | "%" => (10, false),
            "**" => (12, true),
            _ => return None,
        };
        Some((
            p,
            match s.as_str() {
                "&&" => "and".into(),
                "||" => "or".into(),
                o => o.to_string(),
            },
            r,
        ))
    }
    pub fn expr(&mut self) -> R<Expr> {
        let e = self.bin(1)?;
        if self.style == Style::Cs && self.is_op("?") {
            self.next();
            let a = self.expr()?;
            self.expect_op(":")?;
            let b = self.expr()?;
            return Ok(Expr::Ternary(Box::new(e), Box::new(a), Box::new(b)));
        }
        if self.style == Style::Gd && self.is_id("if") && !(self.i > 0 && matches!(self.toks[self.i - 1].t, T::Dedent)) {
            self.next();
            let c = self.bin(1)?;
            if !self.eat_id("else") {
                return self.err("Expected 'else' in the conditional expression");
            }
            let b = self.expr()?;
            return Ok(Expr::Ternary(Box::new(c), Box::new(e), Box::new(b)));
        }
        Ok(e)
    }
    fn bin(&mut self, min: u8) -> R<Expr> {
        let mut l = self.unary()?;
        while let Some((p, op, right)) = self.prec() {
            if p < min {
                break;
            }
            if op == "not in" {
                self.next();
                self.next();
            } else {
                self.next();
            }
            if op == "is" && self.is_id("not") {
                self.next();
                let t = self.ty()?;
                l = Expr::Unary("not".into(), Box::new(Expr::Is(Box::new(l), t)));
                continue;
            }
            if op == "as" || op == "is" {
                self.no_null = true;
                let t = self.ty();
                self.no_null = false;
                let t = t?;
                l = if op == "as" { Expr::As(Box::new(l), t) } else { Expr::Is(Box::new(l), t) };
                continue;
            }
            let r = self.bin(if right { p } else { p + 1 })?;
            l = Expr::Binary(Box::new(l), op, Box::new(r));
        }
        Ok(l)
    }
    fn unary(&mut self) -> R<Expr> {
        if self.is_id("not") && !self.is_id_at(1, "in") || self.is_op("!") {
            self.next();
            let e = self.bin(4)?;
            return Ok(Expr::Unary("not".into(), Box::new(e)));
        }
        if self.is_id("await") {
            self.next();
            let e = self.bin(3)?;
            return Ok(Expr::Await(Box::new(e)));
        }
        if self.is_op("-") || self.is_op("+") || self.is_op("~") {
            let o = if let T::Op(o) = self.next().t { o } else { String::new() };
            let e = self.bin(11)?;
            return Ok(Expr::Unary(o, Box::new(e)));
        }
        self.postfix()
    }
    fn args(&mut self, close: &str) -> R<Vec<Expr>> {
        let mut v = vec![];
        while !self.is_op(close) {
            if matches!(self.t(), T::Eof) {
                return self.err(format!("Expected '{close}'"));
            }
            if matches!(self.t(), T::Comment(_)) {
                self.skip_comments();
                continue;
            }
            if self.style == Style::Cs && ((self.is_id("ref") || self.is_id("out")) && matches!(self.at(1), T::Id(_))) {
                let word = if self.eat_id("ref") {
                    "ref"
                } else {
                    self.next();
                    "out"
                };
                if word == "out" && !matches!(self.at(1), T::Op(o) if o == "," || o == ")" || o == "." || o == "[") {
                    let ty = self.ty()?;
                    let (declared, at) = self.ident()?;
                    v.push(Expr::Unary(format!("outdecl:{ty}"), Box::new(Expr::Ident(declared, at))));
                } else {
                    let target = self.expr()?;
                    v.push(Expr::Unary(word.to_string(), Box::new(target)));
                }
            } else {
                v.push(self.expr()?);
            }
            if !self.eat_op(",") {
                break;
            }
        }
        self.expect_op(close)?;
        Ok(v)
    }
    fn spread(&self, from: u32, made: Expr) -> Expr {
        let closed = self.toks[self.i.saturating_sub(1)].line;
        if self.keep_layout && closed > from { Expr::Multi(Box::new(made)) } else { made }
    }
    fn postfix(&mut self) -> R<Expr> {
        let opened = self.tok().line;
        let literal = self.is_op("[") || self.is_op("{");
        let mut e = self.primary()?;
        if literal && matches!(e, Expr::Array(_) | Expr::Dict(_)) {
            e = self.spread(opened, e);
        }
        loop {
            if self.is_op(".") {
                self.next();
                let (n, p) = self.ident()?;
                e = Expr::Member(Box::new(e), n, p);
            } else if self.is_op("(") {
                let from = self.next().line;
                let a = self.args(")")?;
                e = self.spread(from, Expr::Call(Box::new(e), a));
            } else if self.is_op("[") {
                self.next();
                let i = self.expr()?;
                self.expect_op("]")?;
                e = Expr::Index(Box::new(e), Box::new(i));
            } else if self.style == Style::Cs && self.is_op("<") {
                let save = self.i;
                self.next();
                let mut tys = vec![];
                let mut ok = true;
                loop {
                    match self.ty() {
                        Ok(t) => tys.push(t),
                        Err(_) => {
                            ok = false;
                            break;
                        }
                    }
                    if !self.eat_op(",") {
                        break;
                    }
                }
                if ok && self.eat_op(">") && self.is_op("(") {
                    self.next();
                    let a = self.args(")")?;
                    let name = match &e {
                        Expr::Ident(n, _) | Expr::Member(_, n, _) => n.clone(),
                        _ => String::new(),
                    };
                    let call = Expr::Call(Box::new(e), a);
                    e = if (name.starts_with("Get")
                        || name.starts_with("Find")
                        || name == "Load"
                        || name == "Instantiate"
                        || name == "Duplicate")
                        && tys.len() == 1
                    {
                        Expr::As(Box::new(call), tys.remove(0))
                    } else {
                        call
                    };
                } else {
                    self.i = save;
                    break;
                }
            } else if self.style == Style::Cs && (self.is_op("++") || self.is_op("--")) && false {
                break;
            } else {
                break;
            }
        }
        Ok(e)
    }
    fn lambda_params_cs(&mut self) -> R<Vec<Param>> {
        let mut ps = vec![];
        self.expect_op("(")?;
        while !self.is_op(")") {
            let save = self.i;
            let (a, _) = self.ident()?;
            if self.eat_inferred() {
                let default = Some(self.expr()?);
                ps.push(Param { name: a, ty: Some(":=".into()), default });
            } else if self.eat_op("=") {
                let default = Some(self.expr()?);
                ps.push(Param { name: a, ty: None, default });
            } else if self.is_op(",") || self.is_op(")") {
                ps.push(Param { name: a, ty: None, default: None });
            } else {
                self.i = save;
                let t = self.ty()?;
                let rest = self.eat_op("...");
                let (n, _) = self.ident()?;
                let default = if self.eat_op("=") { Some(self.expr()?) } else { None };
                ps.push(Param { name: if rest { format!("...{n}") } else { n }, ty: Some(t), default });
            }
            if !self.eat_op(",") {
                break;
            }
        }
        self.expect_op(")")?;
        Ok(ps)
    }
    fn cs_lambda_body(&mut self) -> R<Vec<Stmt>> {
        if self.is_op("{") {
            self.cs_block()
        } else {
            let line = self.tok().line;
            let e = self.expr()?;
            Ok(vec![Stmt { kind: SK::Return(Some(e)), line, trail: None }])
        }
    }
    fn primary(&mut self) -> R<Expr> {
        let k = self.tok().clone();
        match k.t.clone() {
            T::Num(n) => {
                self.next();
                Ok(Expr::Num(n))
            }
            T::Str(s) => {
                self.next();
                self.string(s, k.line)
            }
            T::Op(o) if o == "(" => {
                if self.style == Style::Cs {
                    let mut d = 0;
                    let mut j = self.i;
                    loop {
                        match &self.toks[j].t {
                            T::Op(x) if x == "(" => d += 1,
                            T::Op(x) if x == ")" => {
                                d -= 1;
                                if d == 0 {
                                    break;
                                }
                            }
                            T::Eof => break,
                            _ => {}
                        }
                        j += 1;
                    }
                    if matches!(self.toks.get(j + 1).map(|t| &t.t), Some(T::Op(x)) if x == "=>") {
                        let ps = self.lambda_params_cs()?;
                        self.expect_op("=>")?;
                        let b = self.cs_lambda_body()?;
                        return Ok(Expr::Lambda(ps, b));
                    }
                    if let (T::Id(t), true) = (self.at(1).clone(), self.is_op_at(2, ")")) {
                        if matches!(t.as_str(), "int" | "float" | "double" | "string" | "bool" | "long")
                            && !matches!(self.at(3), T::Op(x) if matches!(x.as_str(), ")" | "," | ";" | "." | "+" | "-" | "*" | "/" | "?" | "=" | "<" | ">" | "]"))
                        {
                            self.next();
                            self.next();
                            self.next();
                            let e = self.unary()?;
                            return Ok(Expr::Call(Box::new(Expr::Ident(norm_ty(&t), Pos::default())), vec![e]));
                        }
                    }
                }
                self.next();
                let e = self.expr()?;
                self.expect_op(")")?;
                Ok(e)
            }
            T::Op(o) if o == "[" => {
                self.next();
                let v = self.args("]")?;
                Ok(Expr::Array(v))
            }
            T::Op(o) if o == "{" => {
                self.next();
                let mut v = vec![];
                loop {
                    self.skip_comments();
                    if self.is_op("}") {
                        break;
                    }
                    let key = self.expr()?;
                    let kv = if self.eat_op(":") {
                        let val = self.expr()?;
                        (key, val)
                    } else if self.eat_op("=") {
                        let val = self.expr()?;
                        (
                            match key {
                                Expr::Ident(n, _) => Expr::Str(format!("\"{n}\"")),
                                o => o,
                            },
                            val,
                        )
                    } else {
                        return self.err("Expected ':' in the dictionary");
                    };
                    v.push(kv);
                    if !self.eat_op(",") {
                        break;
                    }
                }
                self.skip_comments();
                self.expect_op("}")?;
                Ok(Expr::Dict(v))
            }
            T::Op(o) if o.starts_with('$') => {
                let first = self.next();
                let mut path = o;
                while self.is_op("/") && self.tok().line == first.line && (self.style == Style::Gd || self.slash_touches()) {
                    let next = self.toks[(self.i + 1).min(self.toks.len() - 1)].clone();
                    let percent = matches!(&next.t, T::Op(o) if o == "%");
                    if !percent && !matches!(next.t, T::Str(_) | T::Id(_)) {
                        break;
                    }
                    self.next();
                    let prefix = if percent && self.eat_op("%") { "%" } else { "" };
                    let part = self.next();
                    if let T::Str(text) | T::Id(text) = part.t {
                        let text = format!("{prefix}{}", text.trim_matches(['"', '\'']));
                        if path.ends_with(['"', '\'']) {
                            let quote = path.pop().unwrap_or('"');
                            path = format!("{path}/{text}{quote}");
                        } else {
                            path = format!("{path}/{text}");
                        }
                    }
                }
                Ok(Expr::NodePath(path))
            }
            T::Op(o) if o == "%" => {
                self.next();
                let (mut n, p) = if let T::Str(text) = self.t().clone() {
                    let k = self.next();
                    (text.trim_matches(|c| c == '"' || c == '\'').to_string(), Pos { line: k.line, col: k.col })
                } else {
                    self.ident()?
                };
                let at = (p.line,);
                while self.is_op("/") && self.tok().line == at.0 && (self.style == Style::Gd || self.slash_touches()) {
                    let next = &self.toks[(self.i + 1).min(self.toks.len() - 1)];
                    if !matches!(next.t, T::Str(_) | T::Id(_)) && !matches!(&next.t, T::Op(o) if o == "%") {
                        break;
                    }
                    self.next();
                    let prefix = if self.eat_op("%") { "%" } else { "" };
                    let part = match self.t().clone() {
                        T::Str(text) => {
                            self.next();
                            text.trim_matches(['"', '\'']).to_string()
                        }
                        _ => self.ident()?.0,
                    };
                    n = format!("{n}/{prefix}{part}");
                }
                Ok(Expr::Unique(n))
            }
            T::Op(o) if o == "." && matches!(self.at(1), T::Id(_)) => {
                self.next();
                let (n, p) = self.ident()?;
                Ok(Expr::Member(Box::new(Expr::Null), n, p))
            }
            T::Id(id) => {
                if self.style == Style::Cs && matches!(self.at(1), T::Op(x) if x == "=>") {
                    self.next();
                    self.next();
                    let b = self.cs_lambda_body()?;
                    return Ok(Expr::Lambda(vec![Param { name: id, ty: None, default: None }], b));
                }
                match id.as_str() {
                    "true" | "True" => {
                        self.next();
                        Ok(Expr::Bool(true))
                    }
                    "false" | "False" => {
                        self.next();
                        Ok(Expr::Bool(false))
                    }
                    "null" | "null_" => {
                        self.next();
                        Ok(Expr::Null)
                    }
                    "self" | "this" => {
                        self.next();
                        Ok(Expr::SelfE)
                    }
                    "super" => {
                        self.next();
                        Ok(Expr::Super)
                    }
                    "base" if !self.base_var => {
                        self.next();
                        Ok(Expr::Super)
                    }
                    "func" if self.style == Style::Gd => {
                        self.next();
                        if matches!(self.t(), T::Id(_)) {
                            self.next();
                        }
                        self.expect_op("(")?;
                        let ps = self.params(")")?;
                        if self.eat_op("->") {
                            self.ty()?;
                        }
                        self.expect_op(":")?;
                        if matches!(self.t(), T::Nl) || (matches!(self.t(), T::Comment(_)) && matches!(self.at(1), T::Nl)) {
                            let mut body: Vec<Stmt> = vec![];
                            while let T::Comment(c) = self.t().clone() {
                                body.push(Stmt { kind: SK::Comment(c), line: self.tok().line, trail: None });
                                self.next();
                            }
                            self.next();
                            while let T::Comment(c) = self.t().clone()
                                && matches!(self.at(1), T::Nl)
                            {
                                body.push(Stmt { kind: SK::Comment(c), line: self.tok().line, trail: None });
                                self.next();
                                self.next();
                            }
                            if !matches!(self.t(), T::Indent) {
                                return self.err("Expected an indented block");
                            }
                            self.next();
                            body.append(&mut self.gd_stmts()?);
                            return Ok(Expr::Lambda(ps, body));
                        }
                        let mut body = vec![];
                        self.inline_lambdas += 1;
                        loop {
                            let line = self.tok().line;
                            if self.is_id("if") {
                                self.next();
                                let c = self.expr()?;
                                self.expect_op(":")?;
                                let line_in = self.tok().line;
                                let inner = self.gd_simple()?;
                                body.push(Stmt {
                                    kind: SK::If(vec![(c, vec![Stmt { kind: inner, line: line_in, trail: None }])], None),
                                    line,
                                    trail: None,
                                });
                                break;
                            }
                            let s = self.gd_simple()?;
                            body.push(Stmt { kind: s, line, trail: None });
                            if self.inline_lambdas < 2 && self.is_op(";") && !matches!(self.at(1), T::Nl | T::Eof | T::Op(_)) {
                                self.next();
                            } else {
                                break;
                            }
                        }
                        self.inline_lambdas -= 1;
                        Ok(Expr::Lambda(ps, body))
                    }
                    "new" if self.style == Style::Cs => {
                        self.next();
                        if self.is_op("(") {
                            self.next();
                            let a = self.args(")")?;
                            return Ok(Expr::Call(Box::new(Expr::Ident("new".into(), Pos::default())), a));
                        }
                        let t = self.ty()?;
                        if self.is_op("(") {
                            self.next();
                            let a = self.args(")")?;
                            if t == "Array" || t.starts_with("Array[") {
                                return Ok(Expr::Array(vec![]));
                            }
                            if t.starts_with("Dictionary") {
                                return Ok(Expr::Dict(vec![]));
                            }
                            let at = Pos { line: k.line, col: k.col };
                            if super::names::BUILTIN_TYPES.contains(&t.as_str()) || matches!(t.as_str(), "int" | "float" | "bool") {
                                return Ok(Expr::Call(Box::new(Expr::Ident(t, at)), a));
                            }
                            return Ok(Expr::Call(Box::new(Expr::Member(Box::new(Expr::Ident(t, at)), "new".into(), at)), a));
                        }
                        if self.is_op("{") {
                            self.next();
                            let v = self.args("}")?;
                            return Ok(Expr::Array(v));
                        }
                        self.err("Expected '(' after new")
                    }
                    _ => {
                        self.next();
                        Ok(Expr::Ident(id, Pos { line: k.line, col: k.col }))
                    }
                }
            }
            _ => self.err("Expected an expression"),
        }
    }
    fn string(&mut self, s: String, line: u32) -> R<Expr> {
        if self.style == Style::Cs && s.starts_with("$\"") {
            let body = &s[2..s.len() - 1];
            let mut fmt = String::from("\"");
            let mut args = vec![];
            let cs: Vec<char> = body.chars().collect();
            let mut i = 0;
            while i < cs.len() {
                if cs[i] == '{' && i + 1 < cs.len() && cs[i + 1] == '{' {
                    fmt.push('{');
                    i += 2;
                } else if cs[i] == '{' {
                    let mut j = i + 1;
                    while j < cs.len() && cs[j] != '}' {
                        j += 1;
                    }
                    let whole: String = cs[i + 1..j].iter().collect();
                    let (inner, spec) = split_format(&whole);
                    let mut sub = P {
                        toks: lex(&inner, Style::Cs)?,
                        i: 0,
                        style: Style::Cs,
                        last_line: 0,
                        base_var: false,
                        no_null: false,
                        lost: vec![],
                        generics: self.generics.clone(),
                        inline_lambdas: 0,
                        keep_layout: false,
                    };
                    let e = sub.expr().map_err(|d| Diag { line, col: d.col, ..d })?;
                    args.push(e);
                    fmt.push_str(&spec);
                    i = j + 1;
                } else {
                    if cs[i] == '%' {
                        fmt.push_str("%%");
                    } else {
                        fmt.push(cs[i]);
                    }
                    i += 1;
                }
            }
            fmt.push('"');
            return Ok(if args.is_empty() {
                Expr::Str(fmt)
            } else {
                Expr::Binary(Box::new(Expr::Str(fmt)), "%".into(), Box::new(Expr::Array(args)))
            });
        }
        if self.style == Style::Cs && s.starts_with("@\"") {
            return Ok(Expr::Str(format!("r{}", &s[1..])));
        }
        Ok(Expr::Str(s))
    }
    fn params(&mut self, close: &str) -> R<Vec<Param>> {
        let mut ps = vec![];
        while !self.is_op(close) {
            self.skip_comments();
            if self.is_op(close) {
                break;
            }
            let by_reference = self.style == Style::Cs
                && (self.is_id("ref") || self.is_id("out") || self.is_id("in"))
                && matches!(self.at(1), T::Id(_))
                && matches!(self.at(2), T::Id(_) | T::Op(_))
                && !matches!(self.at(2), T::Op(o) if o == "," || o == ")" || o == "=")
                && self.next().t != T::Id("in".into());
            let (name, ty) = if self.style == Style::Gd {
                let rest = self.eat_op("...");
                let (n, _) = self.ident()?;
                let n = if rest { format!("...{n}") } else { n };
                let ty = if self.is_op(":=") {
                    self.next();
                    Some(":=".to_string())
                } else if self.eat_op(":") {
                    Some(self.ty()?)
                } else {
                    None
                };
                (n, ty)
            } else if self.is_op("...") {
                self.next();
                let (n, _) = self.ident()?;
                (format!("...{n}"), None)
            } else {
                let save = self.i;
                let (a, _) = self.ident()?;
                if self.eat_inferred() {
                    (a, Some(":=".to_string()))
                } else if self.is_op(",") || self.is_op(")") || self.is_op("=") {
                    (a, None)
                } else {
                    self.i = save;
                    let t = self.ty()?;
                    let rest = self.eat_op("...");
                    let (n, _) = self.ident()?;
                    (if rest { format!("...{n}") } else { n }, Some(t))
                }
            };
            let default = if ty.as_deref() == Some(":=") {
                Some(self.expr()?)
            } else if self.eat_op("=") {
                Some(self.expr()?)
            } else if self.is_op(":") && self.is_op_at(1, "=") && self.style == Style::Gd {
                self.next();
                self.next();
                Some(self.expr()?)
            } else {
                None
            };
            let name = if by_reference { format!("&{name}") } else { name };
            ps.push(Param { name, ty, default });
            if !self.eat_op(",") {
                break;
            }
        }
        self.expect_op(close)?;
        Ok(ps)
    }

    // ---------- GDScript style
    fn annot(&mut self) -> R<Annot> {
        self.expect_op("@")?;
        let (name, _) = self.ident()?;
        let args = if self.is_op("(") {
            self.next();
            self.args(")")?
        } else {
            vec![]
        };
        Ok(Annot { name, args })
    }
    fn gd_script(&mut self) -> R<Script> {
        let mut items = vec![];
        self.gd_items(&mut items, false)?;
        Ok(Script { items })
    }
    fn gd_items(&mut self, items: &mut Vec<Item>, inner: bool) -> R<()> {
        let mut any = false;
        loop {
            self.lost_items(items);
            while matches!(self.t(), T::Nl) {
                self.next();
            }
            if matches!(self.t(), T::Eof) {
                break;
            }
            if inner && matches!(self.t(), T::Dedent) {
                self.next();
                break;
            }
            if matches!(self.t(), T::Dedent) {
                self.next();
                continue;
            }
            let line = self.tok().line;
            if any && line > self.last_line + 1 && !matches!(items.last(), Some(Item::Blank)) {
                items.push(Item::Blank);
            }
            any = true;
            if let T::Comment(c) = self.t().clone() {
                self.next();
                items.push(Item::Comment(c));
                continue;
            }
            let mut annots = vec![];
            while self.is_op("@") {
                annots.push(self.annot()?);
                if annots.last().is_some_and(|a| {
                    matches!(
                        a.name.as_str(),
                        "export_group" | "export_subgroup" | "export_category" | "warning_ignore_start" | "warning_ignore_restore"
                    )
                }) {
                    items.push(Item::Annot(annots.pop().unwrap()));
                    break;
                }
                while matches!(self.t(), T::Nl) {
                    if matches!(self.at(1), T::Id(_) | T::Op(_)) {
                        self.next();
                    } else {
                        break;
                    }
                }
                if annots.last().is_some_and(|a| a.name == "tool") {
                    items.push(Item::Tool);
                    annots.pop();
                } else if annots.last().is_some_and(|a| a.name == "icon" || a.name == "static_unload" || a.name == "abstract")
                    && !matches!(self.t(), T::Id(w) if matches!(w.as_str(), "var" | "func" | "class" | "static"))
                {
                    items.push(Item::Annot(annots.pop().unwrap()));
                }
            }
            if annots.is_empty() && !matches!(self.t(), T::Id(_)) {
                if matches!(self.t(), T::Nl) {
                    continue;
                }
                if matches!(self.t(), T::Str(_)) {
                    self.next();
                    continue;
                }
                return self.err("Unexpected token");
            }
            let T::Id(w) = self.t().clone() else {
                if annots.is_empty() {
                    return self.err("Unexpected token");
                } else {
                    return self.err("Expected a declaration after the annotation");
                }
            };
            match w.as_str() {
                "pass" => {
                    self.next();
                    self.gd_end()?;
                }
                "extends" => {
                    self.next();
                    let t = self.extends_target()?;
                    items.push(Item::Extends(t));
                    self.gd_end()?;
                }
                "class_name" => {
                    self.next();
                    let (n, _) = self.ident()?;
                    if self.eat_op(",") {
                        self.next();
                    }
                    items.push(Item::ClassName(n));
                    if self.is_id("extends") {
                        self.next();
                        let t = self.ty()?;
                        items.push(Item::Extends(t));
                    }
                    self.gd_end()?;
                }
                "signal" => {
                    self.next();
                    let (name, p) = self.ident()?;
                    let params = if self.eat_op("(") { self.params(")")? } else { vec![] };
                    items.push(Item::Signal(Sig { name, params, line: p.line, col: p.col }));
                    self.gd_end()?;
                }
                "enum" => {
                    let l = self.tok().line;
                    self.next();
                    let name = if let T::Id(n) = self.t().clone() {
                        self.next();
                        Some(n)
                    } else {
                        None
                    };
                    self.expect_op("{")?;
                    let mut it = vec![];
                    loop {
                        while matches!(self.t(), T::Comment(_)) {
                            self.next();
                        }
                        if self.is_op("}") {
                            break;
                        }
                        let (n, _) = self.ident()?;
                        let v = if self.eat_op("=") { Some(self.expr()?) } else { None };
                        it.push((n, v));
                        if !self.eat_op(",") {
                            break;
                        }
                    }
                    while matches!(self.t(), T::Comment(_)) {
                        self.next();
                    }
                    self.expect_op("}")?;
                    items.push(Item::Enum(EnumDecl { name, items: it, line: l }));
                    self.gd_end()?;
                }
                "class" => {
                    let l = self.tok().line;
                    self.next();
                    let (name, _) = self.ident()?;
                    let extends = if self.eat_id("extends") { Some(self.extends_target()?) } else { None };
                    self.expect_op(":")?;
                    let mut sub = vec![];
                    if let Some(mark) = annots.iter().find(|a| a.name == "abstract") {
                        items.push(Item::Annot(mark.clone()));
                    }
                    if self.is_id("pass") {
                        self.next();
                    }
                    while matches!(self.t(), T::Id(w) if matches!(w.as_str(), "var" | "const" | "func" | "static")) {
                        let is_static = self.eat_id("static");
                        if self.is_id("func") {
                            sub.push(Item::Func(self.gd_func(is_static, vec![])?));
                        } else {
                            sub.push(Item::Var(self.gd_var(vec![], is_static)?));
                        }
                        while self.eat_op(";") {}
                    }
                    while let T::Nl | T::Comment(_) = self.t() {
                        if let T::Comment(c) = self.t().clone() {
                            sub.push(Item::Comment(c));
                        }
                        self.next();
                    }
                    if matches!(self.t(), T::Indent) {
                        self.next();
                        self.gd_items(&mut sub, true)?;
                    }
                    items.push(Item::Inner(Inner { name, extends, items: sub, line: l }));
                }
                "var" | "const" | "static" => {
                    let is_static = w == "static";
                    if is_static {
                        self.next();
                        if self.is_id("func") {
                            let f = self.gd_func(true, annots)?;
                            items.push(Item::Func(f));
                            continue;
                        }
                    }
                    let d = self.gd_var(annots, is_static)?;
                    items.push(Item::Var(d));
                }
                "func" => {
                    let f = self.gd_func(false, annots)?;
                    items.push(Item::Func(f));
                }
                _ => return self.err(format!("Unexpected '{w}' at the top level")),
            }
        }
        self.lost_items(items);
        Ok(())
    }
    fn gd_end(&mut self) -> R<()> {
        if let Some(c) = self.trail() {
            let _ = c;
        }
        if self.is_op(";") {
            self.next();
            if matches!(self.t(), T::Nl) {
                self.next();
            }
            return Ok(());
        }
        if self.i > 0 && matches!(self.toks[self.i - 1].t, T::Dedent) {
            return Ok(());
        }
        if matches!(self.t(), T::Nl) {
            self.next();
            Ok(())
        } else if matches!(self.t(), T::Eof | T::Dedent) {
            Ok(())
        } else {
            self.err("Unexpected token at the end of the line")
        }
    }
    fn gd_var(&mut self, annots: Vec<Annot>, is_static: bool) -> R<VarDecl> {
        let k = self.tok().clone();
        let kind = if self.eat_id("const") {
            VarKind::Const
        } else if self.eat_id("var") {
            if is_static { VarKind::StaticVar } else { VarKind::Var }
        } else {
            return self.err("Expected 'var' or 'const'");
        };
        let (name, p) = self.ident()?;
        let mut ty = None;
        let mut init = None;
        let mut acc = vec![];
        let mut block = false;
        if self.eat_inferred() {
            init = Some(self.expr()?);
            ty = Some(":=".into());
        } else {
            if self.is_op(":")
                && (matches!(self.at(1), T::Nl | T::Comment(_)) || matches!(self.at(1), T::Id(w) if w == "get" || w == "set"))
            {
            } else if self.eat_op(":") {
                ty = Some(self.ty()?);
            }
            if self.eat_op("=") {
                init = Some(self.expr()?);
            }
        }
        if self.is_op(":") {
            self.next();
            block = self.gd_accessors(&mut acc)?;
        }
        let onready = annots.iter().any(|a| a.name == "onready");
        let annots = annots.into_iter().filter(|a| a.name != "onready").collect();
        let trail = self.trail();
        if !block {
            self.gd_end()?;
        }
        let _ = k;
        Ok(VarDecl { mods: vec![], name, ty, init, kind, annots, onready, line: p.line, col: p.col, trail, acc })
    }
    fn gd_accessors(&mut self, acc: &mut Vec<Accessor>) -> R<bool> {
        let block = matches!(self.t(), T::Nl | T::Comment(_));
        if block {
            while matches!(self.t(), T::Comment(_)) {
                self.next();
            }
            if matches!(self.t(), T::Nl) {
                self.next();
            }
            while matches!(self.t(), T::Nl | T::Comment(_)) {
                self.next();
            }
            if !matches!(self.t(), T::Indent) {
                return self.err("Expected the get and set of the property");
            }
            self.next();
        }
        loop {
            while matches!(self.t(), T::Nl | T::Comment(_)) {
                self.next();
            }
            if block && matches!(self.t(), T::Dedent) {
                self.next();
                break;
            }
            if matches!(self.t(), T::Eof) {
                break;
            }
            let kind = match self.t().clone() {
                T::Id(w) if w == "get" || w == "set" => {
                    self.next();
                    w
                }
                _ => return self.err("Expected 'get' or 'set'"),
            };
            self.skip_comments();
            let mut param = None;
            if kind == "set" && self.eat_op("(") {
                let (n, _) = self.ident()?;
                param = Some(n);
                self.expect_op(")")?;
            }
            if self.eat_op("=") {
                let (f, _) = self.ident()?;
                acc.push(Accessor { kind, param, body: vec![], func: Some(f) });
                self.eat_op(",");
                if !block && matches!(self.t(), T::Nl | T::Eof) {
                    if matches!(self.t(), T::Nl) {
                        self.next();
                    }
                    break;
                }
                if !block && !matches!(self.t(), T::Id(w) if w == "get" || w == "set") {
                    break;
                }
                continue;
            }
            if self.is_op("(") {
                self.next();
                self.expect_op(")")?;
            }
            self.expect_op(":")?;
            let body = self.gd_body()?;
            acc.push(Accessor { kind, param, body, func: None });
            if !block {
                break;
            }
        }
        Ok(block)
    }
    fn gd_func(&mut self, is_static: bool, annots: Vec<Annot>) -> R<Func> {
        self.next();
        let (name, p) = self.ident()?;
        self.expect_op("(")?;
        let params = self.params(")")?;
        let ret = if self.eat_op("->") { Some(self.ty()?) } else { None };
        let body = if self.eat_op(":") {
            self.gd_body()?
        } else if annots.iter().any(|annotation| annotation.name == "abstract") {
            self.eat_op(";");
            vec![]
        } else {
            return self.err("Expected ':'");
        };
        Ok(Func { mods: vec![], name, params, ret, body, is_static, annots, line: p.line, end_line: self.last_line, col: p.col })
    }
    fn gd_body(&mut self) -> R<Vec<Stmt>> {
        let mut above: Vec<Stmt> = vec![];
        if let T::Comment(c) = self.t().clone()
            && !self.tok().own
        {
            above.push(Stmt { kind: SK::Head(c), line: self.tok().line, trail: None });
            self.next();
        }
        if matches!(self.t(), T::Nl) {
            self.next();
            while let T::Comment(c) = self.t().clone() {
                above.push(Stmt { kind: SK::Comment(c), line: self.tok().line, trail: None });
                self.next();
                if matches!(self.t(), T::Nl) {
                    self.next();
                }
            }
            if !matches!(self.t(), T::Indent) {
                return self.err("Expected an indented block");
            }
            self.next();
            let mut body = above;
            body.append(&mut self.gd_stmts()?);
            return Ok(body);
        }
        let mut v = vec![];
        loop {
            let line = self.tok().line;
            let k = self.gd_simple()?;
            let trail = self.trail();
            self.gd_end()?;
            v.push(Stmt { kind: k, line, trail });
            if !(self.i > 0 && matches!(self.toks[self.i - 1].t, T::Op(ref o) if o == ";"))
                || matches!(self.t(), T::Nl | T::Eof | T::Dedent)
            {
                break;
            }
        }
        Ok(v)
    }
    fn gd_stmts(&mut self) -> R<Vec<Stmt>> {
        let mut v: Vec<Stmt> = vec![];
        let mut any = false;
        loop {
            while matches!(self.t(), T::Nl) || self.is_op(";") {
                self.next();
            }
            if matches!(self.t(), T::Eof) {
                break;
            }
            if matches!(self.t(), T::Dedent) {
                self.next();
                break;
            }
            let line = self.tok().line;
            if any && line > self.last_line + 1 && !matches!(v.last().map(|s| &s.kind), Some(SK::Blank)) {
                v.push(Stmt { kind: SK::Blank, line, trail: None });
            }
            any = true;
            if let T::Comment(c) = self.t().clone() {
                self.next();
                v.push(Stmt { kind: SK::Comment(c), line, trail: None });
                continue;
            }
            if self.is_op("@") {
                let a = self.annot()?;
                v.push(Stmt { kind: SK::Annot(a), line, trail: None });
                while matches!(self.t(), T::Nl) {
                    self.next();
                }
                continue;
            }
            let outer = std::mem::take(&mut self.lost);
            let s = self.gd_stmt()?;
            for c in std::mem::replace(&mut self.lost, outer) {
                v.push(Stmt { kind: SK::Comment(c), line, trail: None });
            }
            v.push(s);
        }
        Ok(v)
    }
    fn gd_stmt(&mut self) -> R<Stmt> {
        let line = self.tok().line;
        let T::Id(w) = self.t().clone() else {
            let k = self.gd_simple()?;
            let trail = self.trail();
            self.gd_end()?;
            return Ok(Stmt { kind: k, line, trail });
        };
        let kind = match w.as_str() {
            "if" => {
                self.next();
                let c = self.expr()?;
                self.expect_op(":")?;
                let b = self.gd_body()?;
                let mut arms = vec![(c, b)];
                let mut els = None;
                loop {
                    while matches!(self.t(), T::Comment(_)) && matches!(self.at(1), T::Id(x) if x == "elif" || x == "else") {
                        self.next();
                        self.skip_nl();
                    }
                    if self.is_id("elif") {
                        self.next();
                        let c = self.expr()?;
                        self.expect_op(":")?;
                        let b = self.gd_body()?;
                        arms.push((c, b));
                    } else if self.is_id("else") {
                        self.next();
                        self.expect_op(":")?;
                        els = Some(self.gd_body()?);
                        break;
                    } else {
                        break;
                    }
                }
                SK::If(arms, els)
            }
            "while" => {
                self.next();
                let c = self.expr()?;
                self.expect_op(":")?;
                SK::While(c, self.gd_body()?)
            }
            "for" => {
                self.next();
                let (n, _) = self.ident()?;
                let ty = if self.eat_op(":") { Some(self.ty()?) } else { None };
                if !self.eat_id("in") {
                    return self.err("Expected 'in'");
                }
                let it = self.expr()?;
                self.expect_op(":")?;
                SK::For(n, ty, it, self.gd_body()?)
            }
            "match" => {
                self.next();
                let e = self.expr()?;
                self.expect_op(":")?;
                while matches!(self.t(), T::Nl | T::Comment(_)) {
                    self.next();
                }
                if !matches!(self.t(), T::Indent) {
                    return self.err("Expected the match arms");
                }
                self.next();
                let mut arms = vec![];
                loop {
                    while matches!(self.t(), T::Nl | T::Comment(_)) {
                        self.next();
                    }
                    while self.is_op("@") {
                        let _ = self.annot()?;
                        while matches!(self.t(), T::Nl | T::Comment(_)) {
                            self.next();
                        }
                    }
                    if matches!(self.t(), T::Dedent) {
                        self.next();
                        break;
                    }
                    if matches!(self.t(), T::Eof) {
                        break;
                    }
                    if self.is_id("pass") && matches!(self.at(1), T::Nl | T::Dedent | T::Eof) {
                        self.next();
                        continue;
                    }
                    let mut pats = vec![];
                    loop {
                        pats.push(self.pattern()?);
                        if !self.eat_op(",") {
                            break;
                        }
                    }
                    if self.is_id("when") {
                        self.next();
                        let guard = self.expr()?;
                        if let Some(last) = pats.pop() {
                            pats.push(Expr::Binary(Box::new(last), "when".to_string(), Box::new(guard)));
                        }
                    }
                    self.expect_op(":")?;
                    let b = self.gd_body()?;
                    arms.push((pats, b));
                }
                SK::Match(e, arms)
            }
            "var" | "const" => {
                let d = self.gd_var(vec![], false)?;
                return Ok(Stmt { kind: SK::Var(d), line, trail: None });
            }
            _ => {
                let k = self.gd_simple()?;
                let trail = self.trail();
                self.gd_end()?;
                return Ok(Stmt { kind: k, line, trail });
            }
        };
        Ok(Stmt { kind, line, trail: None })
    }
    fn gd_simple(&mut self) -> R<SK> {
        if self.is_id("return") {
            self.next();
            if matches!(self.t(), T::Nl | T::Comment(_) | T::Eof) || self.is_op(")") || self.is_op(",") {
                return Ok(SK::Return(None));
            }
            return Ok(SK::Return(Some(self.expr()?)));
        }
        if self.eat_id("pass") {
            return Ok(SK::Pass);
        }
        if self.eat_id("break") {
            return Ok(SK::Break);
        }
        if self.eat_id("continue") {
            return Ok(SK::Continue);
        }
        if self.eat_id("breakpoint") {
            return Ok(SK::Breakpoint);
        }
        if self.is_id("assert") && self.is_op_at(1, "(") {
            self.next();
            self.next();
            return Ok(SK::Assert(self.args(")")?));
        }
        if self.is_id("var") || self.is_id("const") {
            let d = self.gd_var_inline()?;
            return Ok(SK::Var(d));
        }
        let e = self.expr()?;
        if let T::Op(o) = self.t().clone() {
            if matches!(o.as_str(), "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "**=" | "&=" | "|=" | "^=" | "<<=" | ">>=") {
                self.next();
                let v = self.expr()?;
                return Ok(SK::Assign(e, o, v));
            }
        }
        Ok(SK::Expr(e))
    }
    fn gd_var_inline(&mut self) -> R<VarDecl> {
        let kind = if self.eat_id("const") {
            VarKind::Const
        } else {
            self.next();
            VarKind::Var
        };
        let (name, p) = self.ident()?;
        let mut ty = None;
        let mut init = None;
        if self.eat_inferred() {
            init = Some(self.expr()?);
            ty = Some(":=".into());
        } else {
            if self.eat_op(":") {
                ty = Some(self.ty()?);
            }
            if self.eat_op("=") {
                init = Some(self.expr()?);
            }
        }
        Ok(VarDecl {
            mods: vec![],
            name,
            ty,
            init,
            kind,
            annots: vec![],
            onready: false,
            line: p.line,
            col: p.col,
            trail: None,
            acc: vec![],
        })
    }

    // ---------- C#-like style
    fn cs_script(&mut self) -> R<Script> {
        let mut items = vec![];
        loop {
            while let T::Comment(c) = self.t().clone() {
                self.next();
                items.push(Item::Comment(c));
            }
            if matches!(self.t(), T::Eof) {
                break;
            }
            if self.is_id("using") {
                while !self.is_op(";") && !matches!(self.t(), T::Eof) {
                    self.next();
                }
                self.next();
                continue;
            }
            if self.is_id("namespace") {
                self.next();
                while !self.is_op("{") && !self.is_op(";") {
                    self.next();
                }
                if self.eat_op("{") {
                    continue;
                }
                self.next();
                continue;
            }
            if self.is_op("}") {
                self.next();
                continue;
            }
            let annots = self.cs_attrs()?;
            self.cs_mods();
            if self.is_id("class") {
                self.cs_class(&mut items, annots)?;
            } else {
                return self.err("Expected a class");
            }
        }
        Ok(Script { items })
    }
    fn cs_attrs(&mut self) -> R<Vec<Annot>> {
        let mut out = vec![];
        while self.is_op("[") {
            self.next();
            loop {
                let (name, _) = self.ident()?;
                let mut args = vec![];
                if self.eat_op("(") {
                    args = self.args(")")?;
                }
                out.push(cs_attr(&name, args));
                if !self.eat_op(",") {
                    break;
                }
            }
            self.expect_op("]")?;
        }
        Ok(out)
    }
    fn cs_mods(&mut self) -> (bool, bool, Vec<String>) {
        let (mut st, mut cn, mut kept) = (false, false, vec![]);
        while let T::Id(w) = self.t().clone() {
            if MODS.contains(&w.as_str()) && !(w == "new" && self.is_op_at(1, "(")) {
                if w == "static" {
                    st = true;
                } else if w == "const" {
                    cn = true;
                } else if w != "partial" {
                    kept.push(w.clone());
                }
                self.next();
            } else {
                break;
            }
        }
        (st, cn, kept)
    }
    fn generic_method_names(&self) -> Option<Vec<String>> {
        let mut angle = None;
        for k in 0..24 {
            match self.at(k) {
                T::Op(o) if o == "(" || o == ";" || o == "{" || o == "=" => {
                    let start = angle?;
                    if !matches!(self.at(k.checked_sub(1)?), T::Op(o) if o == ">") {
                        return None;
                    }
                    if !matches!(self.at(k), T::Op(o) if o == "(") {
                        return None;
                    }
                    let mut names = vec![];
                    for j in start + 1..k - 1 {
                        if let T::Id(n) = self.at(j) {
                            names.push(n.clone());
                        }
                    }
                    return Some(names);
                }
                T::Op(o) if o == "<" => angle = Some(k),
                T::Eof => return None,
                _ => {}
            }
        }
        None
    }
    fn type_parameters(&mut self) -> R<usize> {
        let kept = self.generics.len();
        if self.eat_op("<") {
            loop {
                let (name, _) = self.ident()?;
                self.generics.push(name);
                if !self.eat_op(",") {
                    break;
                }
            }
            self.expect_op(">")?;
        }
        Ok(kept)
    }
    fn skip_constraints(&mut self) {
        if self.is_id("where") {
            while !self.is_op("{") && !self.is_op("=>") && !self.is_op(";") && !matches!(self.t(), T::Eof) {
                self.next();
            }
        }
    }
    fn cs_class(&mut self, items: &mut Vec<Item>, annots: Vec<Annot>) -> R<()> {
        self.next();
        let (name, _) = self.ident()?;
        let outer_generics = self.type_parameters()?;
        let nested = !items.is_empty() && false;
        let _ = nested;
        let mut extends = None;
        if self.eat_op(":") {
            extends = Some(self.ty()?);
            while self.eat_op(",") {
                self.ty()?;
            }
        }
        self.skip_constraints();
        self.expect_op("{")?;
        items.push(Item::CsName(name.clone()));
        for a in &annots {
            if a.name == "tool" {
                items.push(Item::Tool);
            }
            if a.name == "global_class" {
                items.push(Item::ClassName(name.clone()));
            }
        }
        if let Some(e) = extends {
            items.push(Item::Extends(e));
        }
        self.cs_members(items, true)?;
        self.generics.truncate(outer_generics);
        Ok(())
    }
    fn cs_members(&mut self, items: &mut Vec<Item>, top: bool) -> R<()> {
        let mut any = false;
        loop {
            self.lost_items(items);
            if self.is_op("}") {
                self.next();
                break;
            }
            if matches!(self.t(), T::Eof) {
                break;
            }
            if let T::Comment(c) = self.t().clone() {
                let l = self.tok().line;
                if any && l > self.last_line + 1 {
                    items.push(Item::Blank);
                }
                self.next();
                items.push(Item::Comment(c));
                any = true;
                continue;
            }
            if self.eat_op(";") {
                continue;
            }
            let line = self.tok().line;
            if any && line > self.last_line + 1 && !matches!(items.last(), Some(Item::Blank)) {
                items.push(Item::Blank);
            }
            any = true;
            let mut annots = self.cs_attrs()?;
            let (is_static, is_const, mods) = self.cs_mods();
            if annots.iter().any(|a| a.name == "tool") {
                annots.retain(|a| a.name != "tool");
                items.push(Item::Tool);
            }
            let lone: Vec<Annot> = annots
                .iter()
                .filter(|a| {
                    matches!(
                        a.name.as_str(),
                        "export_group"
                            | "export_subgroup"
                            | "export_category"
                            | "warning_ignore_start"
                            | "warning_ignore_restore"
                            | "icon"
                            | "static_unload"
                    )
                })
                .cloned()
                .collect();
            if !lone.is_empty() {
                annots.retain(|a| !lone.contains(a));
                for a in lone {
                    items.push(Item::Annot(a));
                }
                if annots.is_empty() && !matches!(self.t(), T::Id(_)) {
                    continue;
                }
            }
            if self.is_id("class") {
                if let Some(mark) = annots.iter().find(|a| a.name == "abstract") {
                    items.push(Item::Annot(mark.clone()));
                }
                let l = self.tok().line;
                self.next();
                let (name, _) = self.ident()?;
                let outer_generics = self.type_parameters()?;
                let extends = if self.eat_op(":") { Some(self.ty()?) } else { None };
                self.skip_constraints();
                self.expect_op("{")?;
                let mut sub = vec![];
                self.cs_members(&mut sub, false)?;
                self.generics.truncate(outer_generics);
                items.push(Item::Inner(Inner { name, extends, items: sub, line: l }));
                continue;
            }
            if self.is_id("enum") {
                let l = self.tok().line;
                self.next();
                let name = if let T::Id(n) = self.t().clone() {
                    self.next();
                    Some(n)
                } else {
                    None
                };
                self.expect_op("{")?;
                let mut it = vec![];
                loop {
                    while matches!(self.t(), T::Comment(_)) {
                        self.next();
                    }
                    if self.is_op("}") {
                        break;
                    }
                    let (n, _) = self.ident()?;
                    let v = if self.eat_op("=") { Some(self.expr()?) } else { None };
                    it.push((n, v));
                    if !self.eat_op(",") {
                        break;
                    }
                }
                self.expect_op("}")?;
                items.push(Item::Enum(EnumDecl { name, items: it, line: l }));
                continue;
            }
            if self.is_id("signal") {
                self.next();
                let (name, p) = self.ident()?;
                let params = if self.eat_op("(") { self.params(")")? } else { vec![] };
                self.eat_op(";");
                items.push(Item::Signal(Sig { name, params, line: p.line, col: p.col }));
                continue;
            }
            if self.is_id("event") {
                self.next();
                let kind = self.ty()?;
                let (name, p) = self.ident()?;
                self.eat_op(";");
                let declared = items.iter().any(
                    |i| matches!(i, Item::Signal(s) if s.name == name || kind.strip_suffix("EventHandler").unwrap_or(&kind) == s.name),
                );
                if !declared {
                    let params = generic_arguments(&kind, "Action")
                        .into_iter()
                        .enumerate()
                        .map(|(k, ty)| signal_param(format!("value{k}"), ty))
                        .collect();
                    items.push(Item::Signal(Sig { name, params, line: p.line, col: p.col }));
                }
                continue;
            }
            if self.is_id("delegate") {
                self.next();
                self.ty()?;
                let (name, p) = self.ident()?;
                self.expect_op("(")?;
                let params = self.params(")")?;
                self.eat_op(";");
                let name = name.strip_suffix("EventHandler").unwrap_or(&name).to_string();
                items.push(Item::Signal(Sig { name, params, line: p.line, col: p.col }));
                continue;
            }
            if top && false {
                return self.err("Unexpected");
            }
            let method_generics = self.generics.len();
            if let Some(names) = self.generic_method_names() {
                self.generics.extend(names);
            }
            let declared = if self.is_id("void") {
                self.next();
                "void".to_string()
            } else {
                self.ty()?
            };
            let (mut name, p) = self.ident()?;
            let mut overloaded = None;
            if name == "operator"
                && let T::Op(token) = self.t().clone()
            {
                self.next();
                overloaded = Some(token);
            }
            self.type_parameters()?;
            if self.is_op("(") {
                self.next();
                let params = self.params(")")?;
                self.skip_constraints();
                if let Some(token) = &overloaded {
                    let Some(found) = super::lower::OPERATORS.iter().find(|o| o.0 == token) else {
                        return self.err(format!("The operator {token} cannot be overloaded"));
                    };
                    name = if params.len() == 1 { found.2.to_string() } else { found.1.to_string() };
                }
                let body = if self.opens_block() {
                    self.cs_block()?
                } else if self.eat_op("=>") {
                    let l = self.tok().line;
                    let e = self.expr()?;
                    self.eat_op(";");
                    vec![Stmt { kind: if declared == "void" { SK::Expr(e) } else { SK::Return(Some(e)) }, line: l, trail: None }]
                } else {
                    self.eat_op(";");
                    vec![]
                };
                let declared = match generic_arguments(&declared, "Task").pop() {
                    Some(inner) => inner,
                    None if declared == "Task" => "void".to_string(),
                    None => declared,
                };
                let ret = match declared.as_str() {
                    "var" => None,
                    "void" if returns_a_value(&body) => None,
                    _ => Some(declared),
                };
                self.generics.truncate(method_generics);
                items.push(Item::Func(Func {
                    mods: mods.clone(),
                    name,
                    params,
                    ret,
                    body,
                    is_static,
                    annots,
                    line: p.line,
                    end_line: self.last_line,
                    col: p.col,
                }));
                continue;
            }
            let mut init = None;
            let inferred = self.eat_inferred();
            if inferred || self.eat_op("=") {
                init = Some(self.expr()?);
            }
            let mut acc = vec![];
            if self.is_op("{") {
                self.cs_accessors(&mut acc)?;
                if self.eat_op("=") {
                    init = Some(self.expr()?);
                }
            }
            self.eat_op(";");
            let onready = annots.iter().any(|a| a.name == "onready");
            let annots = annots.into_iter().filter(|a| a.name != "onready").collect();
            let ty = if inferred { Some(":=".to_string()) } else { Some(declared).filter(|t| t != "var" && t != "void") };
            items.push(Item::Var(VarDecl {
                mods: mods.clone(),
                name,
                ty,
                init,
                kind: if is_const {
                    VarKind::Const
                } else if is_static {
                    VarKind::StaticVar
                } else {
                    VarKind::Var
                },
                annots,
                onready,
                line: p.line,
                col: p.col,
                trail: None,
                acc,
            }));
        }
        let _ = top;
        self.lost_items(items);
        Ok(())
    }
    fn cs_accessors(&mut self, acc: &mut Vec<Accessor>) -> R<()> {
        self.expect_op("{")?;
        loop {
            self.skip_comments();
            if self.eat_op("}") {
                break;
            }
            if matches!(self.t(), T::Eof) {
                return self.err("Expected '}'");
            }
            while self.is_id("public") || self.is_id("private") || self.is_id("protected") {
                self.next();
            }
            let kind = match self.t().clone() {
                T::Id(w) if w == "get" || w == "set" => {
                    self.next();
                    w
                }
                _ => return self.err("Expected 'get' or 'set'"),
            };
            self.skip_comments();
            let mut param = None;
            if kind == "set" && self.eat_op("(") {
                let (n, _) = self.ident()?;
                param = Some(n).filter(|n| n != "value");
                self.expect_op(")")?;
            }
            if self.is_op("{") {
                let body = self.cs_block()?;
                acc.push(Accessor { kind, param, body, func: None });
            } else if self.eat_op("=>") {
                let l = self.tok().line;
                let e = self.expr()?;
                self.eat_op(";");
                let st = if kind == "get" { SK::Return(Some(e)) } else { SK::Expr(e) };
                acc.push(Accessor { kind, param, body: vec![Stmt { kind: st, line: l, trail: None }], func: None });
            } else if self.eat_op("=") {
                let (f, _) = self.ident()?;
                self.eat_op(";");
                acc.push(Accessor { kind, param, body: vec![], func: Some(f) });
            } else {
                self.eat_op(";");
            }
        }
        Ok(())
    }
    fn cs_block(&mut self) -> R<Vec<Stmt>> {
        let mut v: Vec<Stmt> = vec![];
        if let T::Comment(c) = self.t().clone()
            && !self.tok().own
        {
            v.push(Stmt { kind: SK::Head(c), line: self.tok().line, trail: None });
            self.next();
        }
        self.expect_op("{")?;
        let mut any = false;
        loop {
            if self.is_op("}") {
                self.next();
                break;
            }
            if matches!(self.t(), T::Eof) {
                return self.err("Expected '}'");
            }
            if self.eat_op(";") {
                continue;
            }
            let line = self.tok().line;
            if any && line > self.last_line + 1 && !matches!(v.last().map(|s| &s.kind), Some(SK::Blank)) {
                v.push(Stmt { kind: SK::Blank, line, trail: None });
            }
            any = true;
            if let T::Comment(c) = self.t().clone() {
                let own = self.tok().own;
                self.next();
                if !own && v.is_empty() {
                    v.push(Stmt { kind: SK::Head(c), line, trail: None });
                } else if own {
                    v.push(Stmt { kind: SK::Comment(c), line, trail: None });
                } else if let Some(l) = v.last_mut() {
                    l.trail = Some(c);
                }
                continue;
            }
            if self.is_op("[") && matches!(self.at(1), T::Id(w) if !matches!(w.as_str(), "true" | "false" | "null" | "this")) {
                for a in self.cs_attrs()? {
                    v.push(Stmt { kind: SK::Annot(a), line, trail: None });
                }
                continue;
            }
            let outer = std::mem::take(&mut self.lost);
            let s = self.cs_stmt()?;
            for c in std::mem::replace(&mut self.lost, outer) {
                v.push(Stmt { kind: SK::Comment(c), line, trail: None });
            }
            v.push(s);
        }
        Ok(v)
    }
    fn opens_block(&self) -> bool {
        self.is_op("{") || (matches!(self.t(), T::Comment(_)) && !self.tok().own && self.is_op_at(1, "{"))
    }
    fn cs_body(&mut self) -> R<Vec<Stmt>> {
        if self.opens_block() {
            self.cs_block()
        } else {
            let s = self.cs_stmt()?;
            Ok(vec![s])
        }
    }
    fn looks_like_decl(&mut self) -> bool {
        let kept = self.base_var;
        let found = self.reads_like_decl();
        self.base_var = kept;
        found
    }
    fn reads_like_decl(&mut self) -> bool {
        if !matches!(self.t(), T::Id(_)) {
            return false;
        }
        if self.is_id("return") || self.is_id("await") || self.is_id("new") {
            return false;
        }
        let save = self.i;
        let ok = self.ty().is_ok()
            && matches!(self.t(), T::Id(w) if w != "in" && w != "is" && w != "as")
            && matches!(self.at(1), T::Op(o) if o == "=" || o == ";" || o == ":=");
        self.i = save;
        ok
    }
    fn cs_stmt(&mut self) -> R<Stmt> {
        let line = self.tok().line;
        let kind = if let T::Id(w) = self.t().clone() {
            match w.as_str() {
                "if" => {
                    self.next();
                    self.expect_op("(")?;
                    let c = self.expr()?;
                    self.expect_op(")")?;
                    let b = self.cs_body()?;
                    let mut arms = vec![(c, b)];
                    let mut els = None;
                    while self.is_id("else") {
                        self.next();
                        if self.is_id("if") {
                            self.next();
                            self.expect_op("(")?;
                            let c = self.expr()?;
                            self.expect_op(")")?;
                            let b = self.cs_body()?;
                            arms.push((c, b));
                        } else {
                            els = Some(self.cs_body()?);
                            break;
                        }
                    }
                    SK::If(arms, els)
                }
                "while" => {
                    self.next();
                    self.expect_op("(")?;
                    let c = self.expr()?;
                    self.expect_op(")")?;
                    SK::While(c, self.cs_body()?)
                }
                "foreach" => {
                    self.next();
                    self.expect_op("(")?;
                    let t = if self.is_id("var") {
                        self.next();
                        None
                    } else {
                        Some(self.ty()?)
                    };
                    let (n, _) = self.ident()?;
                    if !self.eat_id("in") {
                        return self.err("Expected 'in'");
                    }
                    let it = self.expr()?;
                    self.expect_op(")")?;
                    SK::For(n, t, it, self.cs_body()?)
                }
                "for" => {
                    self.next();
                    self.expect_op("(")?;
                    let from = (self.i, self.last_line);
                    match self.cs_counting_head() {
                        Some((n, range)) => SK::For(n, None, range, self.cs_body()?),
                        None => {
                            (self.i, self.last_line) = from;
                            self.cs_general_for(line)?
                        }
                    }
                }
                "switch" => {
                    self.next();
                    self.expect_op("(")?;
                    let e = self.expr()?;
                    self.expect_op(")")?;
                    self.expect_op("{")?;
                    let mut arms: Vec<(Vec<Expr>, Vec<Stmt>)> = vec![];
                    loop {
                        while let T::Comment(_) = self.t() {
                            self.next();
                        }
                        if self.is_op("}") {
                            self.next();
                            break;
                        }
                        let mut pats = vec![];
                        loop {
                            if self.eat_id("case") {
                                let found = self.pattern()?;
                                if self.eat_id("when") {
                                    let guard = self.expr()?;
                                    pats.push(Expr::Binary(Box::new(found), "when".to_string(), Box::new(guard)));
                                } else {
                                    pats.push(found);
                                }
                                self.expect_op(":")?;
                            } else if self.eat_id("default") {
                                self.expect_op(":")?;
                                pats.push(Expr::Wildcard);
                            } else {
                                break;
                            }
                            if !(self.is_id("case") || self.is_id("default")) {
                                break;
                            }
                        }
                        if pats.is_empty() {
                            return self.err("Expected 'case' or 'default'");
                        }
                        let mut body = vec![];
                        while !(self.is_id("case") || self.is_id("default") || self.is_op("}")) {
                            if matches!(self.t(), T::Eof) {
                                return self.err("Expected '}'");
                            }
                            if let T::Comment(text) = self.t().clone() {
                                let line = self.tok().line;
                                self.next();
                                body.push(Stmt { kind: SK::Comment(text), line, trail: None });
                                continue;
                            }
                            if self.is_op("{") {
                                body.extend(self.cs_block()?);
                            } else {
                                body.push(self.cs_stmt()?);
                            }
                        }
                        if matches!(body.last().map(|s| &s.kind), Some(SK::Break)) {
                            body.pop();
                        }
                        arms.push((pats, body));
                    }
                    SK::Match(e, arms)
                }
                "return" => {
                    self.next();
                    if self.is_op(";") {
                        self.next();
                        SK::Return(None)
                    } else {
                        let e = self.expr()?;
                        self.expect_op(";")?;
                        SK::Return(Some(e))
                    }
                }
                "break" => {
                    self.next();
                    self.expect_op(";")?;
                    SK::Break
                }
                "continue" => {
                    self.next();
                    self.expect_op(";")?;
                    SK::Continue
                }
                _ => self.cs_simple()?,
            }
        } else {
            self.cs_simple()?
        };
        let trail = if let T::Comment(c) = self.t().clone() {
            if !self.tok().own && self.tok().line == self.last_line {
                self.next();
                Some(c)
            } else {
                None
            }
        } else {
            None
        };
        Ok(Stmt { kind, line, trail })
    }
    fn cs_counting_head(&mut self) -> Option<(String, Expr)> {
        if self.is_id("var") {
            self.next();
        } else {
            self.ty().ok()?;
        }
        let (n, _) = self.ident().ok()?;
        self.expect_op("=").ok()?;
        let a = self.expr().ok()?;
        self.expect_op(";").ok()?;
        let (cn, _) = self.ident().ok()?;
        let cmp = if let T::Op(o) = self.next().t { o } else { return None };
        let b = self.expr().ok()?;
        self.expect_op(";").ok()?;
        let (sn, _) = self.ident().ok()?;
        let step_ok = self.eat_op("++")
            || (self.eat_op("+=") && matches!(self.t(), T::Num(x) if x == "1") && {
                self.next();
                true
            });
        if cn != n || sn != n || !step_ok || !(cmp == "<" || cmp == "<=") || !self.eat_op(")") {
            return None;
        }
        let hi = if cmp == "<=" { Expr::Binary(Box::new(b), "+".into(), Box::new(Expr::Num("1".into()))) } else { b };
        let args = if matches!(&a, Expr::Num(z) if z == "0") { vec![hi] } else { vec![a, hi] };
        Some((n, Expr::Call(Box::new(Expr::Ident("range".into(), Pos::default())), args)))
    }
    fn cs_step(&mut self) -> R<SK> {
        let by_one = |o: &str| if o == "++" { "+=".to_string() } else { "-=".to_string() };
        if self.is_op("++") || self.is_op("--") {
            let o = by_one(if self.is_op("++") { "++" } else { "--" });
            self.next();
            let e = self.expr()?;
            return Ok(SK::Assign(e, o, Expr::Num("1".into())));
        }
        let e = self.expr()?;
        if self.is_op("++") || self.is_op("--") {
            let o = by_one(if self.is_op("++") { "++" } else { "--" });
            self.next();
            return Ok(SK::Assign(e, o, Expr::Num("1".into())));
        }
        if let T::Op(o) = self.t().clone()
            && matches!(o.as_str(), "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "**=" | "&=" | "|=" | "^=" | "<<=" | ">>=")
        {
            self.next();
            let v = self.expr()?;
            return Ok(SK::Assign(e, o, v));
        }
        Ok(SK::Expr(e))
    }
    fn cs_general_for(&mut self, line: u32) -> R<SK> {
        let start = if self.eat_op(";") { None } else { Some(Stmt { kind: self.cs_simple()?, line, trail: None }) };
        let condition = if self.is_op(";") { Expr::Bool(true) } else { self.expr()? };
        self.expect_op(";")?;
        let step = if self.is_op(")") { None } else { Some(Stmt { kind: self.cs_step()?, line, trail: None }) };
        self.expect_op(")")?;
        let mut body = self.cs_body()?;
        if let Some(step) = step {
            step_before_continue(&mut body, &step);
            if !matches!(body.last().map(|s| &s.kind), Some(SK::Break | SK::Continue | SK::Return(_))) {
                body.push(step);
            }
        }
        if body.is_empty() {
            body.push(Stmt { kind: SK::Pass, line, trail: None });
        }
        let repeat = Stmt { kind: SK::While(condition, body), line, trail: None };
        match start {
            Some(start) => Ok(SK::If(vec![(Expr::Bool(true), vec![start, repeat])], None)),
            None => Ok(repeat.kind),
        }
    }
    fn cs_simple(&mut self) -> R<SK> {
        if self.is_id("var") || self.is_id("const") || self.looks_like_decl() {
            let is_const = self.eat_id("const");
            let ty = if self.is_id("var") {
                self.next();
                None
            } else {
                Some(self.ty()?)
            };
            let (name, p) = self.ident()?;
            let inferred = self.eat_inferred();
            let ty = if inferred { Some(":=".to_string()) } else { ty };
            let init = if inferred || self.eat_op("=") { Some(self.expr()?) } else { None };
            self.expect_op(";")?;
            return Ok(SK::Var(VarDecl {
                mods: vec![],
                name,
                ty,
                init,
                kind: if is_const { VarKind::Const } else { VarKind::Var },
                annots: vec![],
                onready: false,
                line: p.line,
                col: p.col,
                trail: None,
                acc: vec![],
            }));
        }
        if self.is_op("++") || self.is_op("--") {
            let o = if self.is_op("++") { "+=" } else { "-=" };
            self.next();
            let e = self.expr()?;
            self.expect_op(";")?;
            return Ok(SK::Assign(e, o.into(), Expr::Num("1".into())));
        }
        let e = self.expr()?;
        if self.is_op("++") || self.is_op("--") {
            let o = if self.is_op("++") { "+=" } else { "-=" };
            self.next();
            self.expect_op(";")?;
            return Ok(SK::Assign(e, o.into(), Expr::Num("1".into())));
        }
        if let T::Op(o) = self.t().clone() {
            if matches!(o.as_str(), "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "**=" | "&=" | "|=" | "^=" | "<<=" | ">>=") {
                self.next();
                let v = self.expr()?;
                self.expect_op(";")?;
                return Ok(SK::Assign(e, o, v));
            }
        }
        self.expect_op(";")?;
        Ok(SK::Expr(e))
    }
}

fn step_before_continue(body: &mut Vec<Stmt>, step: &Stmt) {
    let mut at = 0;
    while at < body.len() {
        match &mut body[at].kind {
            SK::Continue => {
                body.insert(at, step.clone());
                at += 1;
            }
            SK::If(arms, otherwise) => {
                for (_, inner) in arms.iter_mut() {
                    step_before_continue(inner, step);
                }
                if let Some(inner) = otherwise {
                    step_before_continue(inner, step);
                }
            }
            SK::Match(_, arms) => {
                for (_, inner) in arms.iter_mut() {
                    step_before_continue(inner, step);
                }
            }
            _ => {}
        }
        at += 1;
    }
}

fn returns_a_value(body: &[Stmt]) -> bool {
    body.iter().any(|s| match &s.kind {
        SK::Return(value) => value.as_ref().is_some_and(|v| !matches!(v, Expr::Call(..))),
        SK::If(arms, otherwise) => arms.iter().any(|(_, b)| returns_a_value(b)) || otherwise.as_ref().is_some_and(|b| returns_a_value(b)),
        SK::While(_, b) | SK::For(_, _, _, b) => returns_a_value(b),
        SK::Match(_, arms) => arms.iter().any(|(_, b)| returns_a_value(b)),
        _ => false,
    })
}

fn signal_param(name: String, ty: String) -> Param {
    Param { name, ty: Some(ty), default: None }
}

fn generic_arguments(ty: &str, of: &str) -> Vec<String> {
    let Some(inner) = ty.strip_prefix(of).and_then(|r| r.strip_prefix('<').or_else(|| r.strip_prefix('['))) else { return vec![] };
    let inner = &inner[..inner.len().saturating_sub(1)];
    let (mut out, mut depth, mut from) = (vec![], 0i32, 0usize);
    for (k, c) in inner.char_indices() {
        match c {
            '<' | '[' => depth += 1,
            '>' | ']' => depth -= 1,
            ',' if depth == 0 => {
                out.push(inner[from..k].trim().to_string());
                from = k + 1;
            }
            _ => {}
        }
    }
    if !inner[from..].trim().is_empty() {
        out.push(inner[from..].trim().to_string());
    }
    out
}

pub fn split_format(inside: &str) -> (String, String) {
    let (mut depth, mut question, mut cut) = (0i32, 0i32, None);
    let mut quoted = false;
    for (k, c) in inside.char_indices() {
        match c {
            '"' => quoted = !quoted,
            _ if quoted => {}
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            '?' => question += 1,
            ':' if depth == 0 && question > 0 => question -= 1,
            ':' | ',' if depth == 0 => {
                cut = Some(k);
                break;
            }
            _ => {}
        }
    }
    let Some(at) = cut else { return (inside.to_string(), "%s".to_string()) };
    let (value, rest) = (inside[..at].trim().to_string(), &inside[at..]);
    let (width, format) = match rest.strip_prefix(',') {
        Some(r) => match r.split_once(':') {
            Some((w, f)) => (w.trim().parse::<i32>().ok(), f.trim()),
            None => (r.trim().parse::<i32>().ok(), ""),
        },
        None => (None, rest[1..].trim()),
    };
    let width = width.map(|w| w.to_string()).unwrap_or_default();
    let mut letters = format.chars();
    let kind = letters.next();
    let digits: Option<usize> = letters.as_str().parse().ok();
    let zeros = |t: &str| t.chars().all(|c| c == '0');
    let spec = match kind {
        None => format!("%{width}s"),
        Some('F' | 'f' | 'N' | 'n') => format!("%{width}.{}f", digits.unwrap_or(2)),
        Some('D' | 'd') => match digits {
            Some(n) => format!("%0{n}d"),
            None => format!("%{width}d"),
        },
        Some('X') => digits.map_or(format!("%{width}X"), |n| format!("%0{n}X")),
        Some('x') => digits.map_or(format!("%{width}x"), |n| format!("%0{n}x")),
        Some('0') => match format.split_once('.') {
            Some((whole, part)) if zeros(whole) && zeros(part) => format!("%{width}.{}f", part.len()),
            None if zeros(format) => format!("%0{}d", format.len()),
            _ => "%s".to_string(),
        },
        _ => "%s".to_string(),
    };
    (value, spec)
}

fn cs_attr(name: &str, args: Vec<Expr>) -> Annot {
    let snake = super::names::to_snake(name);
    match name {
        "Export" => {
            let hint = args.first().and_then(|a| if let Expr::Member(_, h, _) = a { Some(h.clone()) } else { None });
            let hs = args.get(1).and_then(|a| if let Expr::Str(s) = a { Some(s.trim_matches('"').to_string()) } else { None });
            match (hint.as_deref(), hs) {
                (Some("Range"), Some(h)) => Annot {
                    name: "export_range".into(),
                    args: h
                        .split(',')
                        .filter(|x| !x.trim().is_empty())
                        .map(|x| {
                            if x.trim().parse::<f64>().is_ok() {
                                Expr::Num(x.trim().into())
                            } else {
                                Expr::Str(format!("\"{}\"", x.trim()))
                            }
                        })
                        .collect(),
                },
                (Some("Enum"), Some(h)) => {
                    Annot { name: "export_enum".into(), args: h.split(',').map(|x| Expr::Str(format!("\"{}\"", x.trim()))).collect() }
                }
                (Some("File"), _) => Annot { name: "export_file".into(), args: vec![] },
                (Some("Dir"), _) => Annot { name: "export_dir".into(), args: vec![] },
                (Some("MultilineText"), _) => Annot { name: "export_multiline".into(), args: vec![] },
                _ => Annot { name: "export".into(), args: vec![] },
            }
        }
        "Tool" => Annot { name: "tool".into(), args },
        "GlobalClass" => Annot { name: "global_class".into(), args },
        "Signal" => Annot { name: "signal".into(), args },
        "Onready" | "OnReady" => Annot { name: "onready".into(), args },
        _ => Annot { name: snake, args },
    }
}
