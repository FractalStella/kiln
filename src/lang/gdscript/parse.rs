use super::{ast::*, lex::*};

type R<X> = Result<X, Diag>;

pub struct P {
    toks: Vec<Tok>,
    i: usize,
    last_line: u32,
    lost: Vec<String>,
    inline_lambdas: usize,
    keep_layout: bool,
}

impl P {
    pub fn new_expr(src: &str) -> Option<Expr> {
        let toks = lex(src).ok()?;
        let mut p = P { toks, i: 0, last_line: 0, lost: vec![], inline_lambdas: 0, keep_layout: false };
        let e = p.expr().ok()?;
        if matches!(p.t(), T::Eof | T::Nl) { Some(e) } else { None }
    }
}

pub fn parse_keeping_layout(src: &str) -> Result<Script, Diag> {
    parse_with(src, true)
}

pub fn parse(src: &str) -> Result<Script, Diag> {
    parse_with(src, false)
}

fn parse_with(src: &str, keep_layout: bool) -> Result<Script, Diag> {
    let toks = lex(src)?;
    let mut p = P { toks, i: 0, last_line: 0, lost: vec![], inline_lambdas: 0, keep_layout };
    p.gd_script()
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
        if self.is_id("_") {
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
        let (mut n, _) = self.ident()?;
        while self.is_op(".") {
            self.next();
            let (m, _) = self.ident()?;
            n = format!("{n}.{m}");
        }
        if self.eat_op("[") {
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
        if self.is_id("if") && !(self.i > 0 && matches!(self.toks[self.i - 1].t, T::Dedent)) {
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
                let t = self.ty()?;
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
            v.push(self.expr()?);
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
            } else {
                break;
            }
        }
        Ok(e)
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
                Ok(Expr::Str(s))
            }
            T::Op(o) if o == "(" => {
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
                while self.is_op("/") && self.tok().line == first.line {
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
                while self.is_op("/") && self.tok().line == at.0 {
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
            T::Id(id) => match id.as_str() {
                "true" => {
                    self.next();
                    Ok(Expr::Bool(true))
                }
                "false" => {
                    self.next();
                    Ok(Expr::Bool(false))
                }
                "null" => {
                    self.next();
                    Ok(Expr::Null)
                }
                "self" => {
                    self.next();
                    Ok(Expr::SelfE)
                }
                "super" => {
                    self.next();
                    Ok(Expr::Super)
                }
                "func" => {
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
                _ => {
                    self.next();
                    Ok(Expr::Ident(id, Pos { line: k.line, col: k.col }))
                }
            },
            _ => self.err("Expected an expression"),
        }
    }
    fn params(&mut self, close: &str) -> R<Vec<Param>> {
        let mut ps = vec![];
        while !self.is_op(close) {
            self.skip_comments();
            if self.is_op(close) {
                break;
            }
            let rest = self.eat_op("...");
            let (name, _) = self.ident()?;
            let name = if rest { format!("...{name}") } else { name };
            let ty = if self.is_op(":=") {
                self.next();
                Some(":=".to_string())
            } else if self.eat_op(":") {
                Some(self.ty()?)
            } else {
                None
            };
            let default = if ty.as_deref() == Some(":=") {
                Some(self.expr()?)
            } else if self.eat_op("=") {
                Some(self.expr()?)
            } else if self.is_op(":") && self.is_op_at(1, "=") {
                self.next();
                self.next();
                Some(self.expr()?)
            } else {
                None
            };
            ps.push(Param { name, ty, default });
            if !self.eat_op(",") {
                break;
            }
        }
        self.expect_op(close)?;
        Ok(ps)
    }

    // ---------- statements and declarations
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
        Ok(VarDecl { name, ty, init, kind, annots, onready, line: p.line, col: p.col, trail, acc })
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
        Ok(Func { name, params, ret, body, is_static, annots, line: p.line, end_line: self.last_line, col: p.col })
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
        Ok(VarDecl { name, ty, init, kind, annots: vec![], onready: false, line: p.line, col: p.col, trail: None, acc: vec![] })
    }
}
