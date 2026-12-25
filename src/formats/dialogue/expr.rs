use anyhow::Context as _;
use std::fmt::Write;

#[derive(Clone, Debug, PartialEq)]
pub enum V {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
}

impl V {
    pub fn truthy(&self) -> bool {
        match self {
            V::Null => false,
            V::Bool(b) => *b,
            V::Int(i) => *i != 0,
            V::Float(f) => *f != 0.0,
            V::Str(s) => !s.is_empty(),
        }
    }
    fn num(&self) -> Option<f64> {
        match self {
            V::Int(i) => Some(*i as f64),
            V::Float(f) => Some(*f),
            V::Bool(b) => Some(*b as u8 as f64),
            _ => None,
        }
    }
    fn is_num(&self) -> bool {
        matches!(self, V::Int(_) | V::Float(_))
    }
    pub fn display(&self) -> String {
        match self {
            V::Null => "null".into(),
            V::Bool(b) => b.to_string(),
            V::Int(i) => i.to_string(),
            V::Float(f) => fmt_float(*f),
            V::Str(s) => s.clone(),
        }
    }
    pub fn json(&self) -> String {
        match self {
            V::Str(s) => serde_json::to_string(s).unwrap_or_default(),
            o => o.display(),
        }
    }
}
pub fn fmt_float(f: f64) -> String {
    if f.is_finite() && f.fract() == 0.0 && f.abs() < 1e15 { format!("{f:.1}") } else { f.to_string() }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Vars(pub Vec<(String, V)>);
impl Vars {
    pub fn get(&self, k: &str) -> Option<&V> {
        self.0.iter().find(|(n, _)| n == k).map(|(_, v)| v)
    }
    pub fn set(&mut self, k: &str, v: V) {
        if let Some(e) = self.0.iter_mut().find(|(n, _)| n == k) {
            e.1 = v;
        } else {
            self.0.push((k.to_string(), v));
        }
    }
    pub fn clear(&mut self) {
        self.0.clear();
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(V),
    Str(String),
    Id(String),
    Op(&'static str),
}

fn lex(src: &str) -> anyhow::Result<Vec<Tok>> {
    let c: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut out = vec![];
    while i < c.len() {
        let ch = c[i];
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        if ch.is_ascii_digit() || (ch == '.' && c.get(i + 1).is_some_and(|d| d.is_ascii_digit())) {
            let s = i;
            let mut float = false;
            while i < c.len()
                && (c[i].is_ascii_digit()
                    || (c[i] == '.' && !float && {
                        float = true;
                        true
                    }))
            {
                i += 1;
            }
            if i < c.len() && (c[i] == 'e' || c[i] == 'E') && c.get(i + 1).is_some_and(|d| d.is_ascii_digit() || *d == '-' || *d == '+') {
                float = true;
                i += 2;
                while i < c.len() && c[i].is_ascii_digit() {
                    i += 1;
                }
            }
            let t: String = c[s..i].iter().collect();
            out.push(Tok::Num(if float {
                V::Float(t.parse().map_err(|_| anyhow::anyhow!("bad number {t}"))?)
            } else {
                t.parse::<i64>().map(V::Int).or_else(|_| t.parse::<f64>().map(V::Float)).map_err(|_| anyhow::anyhow!("bad number {t}"))?
            }));
            continue;
        }
        if ch == '"' || ch == '\'' {
            let q = ch;
            i += 1;
            let mut s = String::new();
            loop {
                let Some(&d) = c.get(i) else { return Err(anyhow::anyhow!("unterminated string")) };
                i += 1;
                if d == q {
                    break;
                }
                if d == '\\' {
                    let Some(&e) = c.get(i) else { return Err(anyhow::anyhow!("unterminated string")) };
                    i += 1;
                    s.push(match e {
                        'n' => '\n',
                        't' => '\t',
                        o => o,
                    });
                } else {
                    s.push(d);
                }
            }
            out.push(Tok::Str(s));
            continue;
        }
        if ch.is_alphabetic() || ch == '_' {
            let s = i;
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') {
                i += 1;
            }
            out.push(Tok::Id(c[s..i].iter().collect()));
            continue;
        }
        let two: String = c[i..(i + 2).min(c.len())].iter().collect();
        let op = match two.as_str() {
            "==" => Some("=="),
            "!=" => Some("!="),
            "<=" => Some("<="),
            ">=" => Some(">="),
            "&&" => Some("&&"),
            "||" => Some("||"),
            _ => None,
        };
        if let Some(o) = op {
            out.push(Tok::Op(o));
            i += 2;
            continue;
        }
        let o = match ch {
            '+' => "+",
            '-' => "-",
            '*' => "*",
            '/' => "/",
            '%' => "%",
            '(' => "(",
            ')' => ")",
            ',' => ",",
            '<' => "<",
            '>' => ">",
            '!' => "!",
            _ => return Err(anyhow::anyhow!("unexpected '{ch}'")),
        };
        out.push(Tok::Op(o));
        i += 1;
    }
    Ok(out)
}

#[derive(Clone, Debug)]
pub enum Ex {
    Lit(V),
    Var(String),
    Neg(Box<Ex>),
    Not(Box<Ex>),
    Bin(&'static str, Box<Ex>, Box<Ex>),
    Call(String, Vec<Ex>),
}

struct P {
    t: Vec<Tok>,
    i: usize,
}
impl P {
    fn peek(&self) -> Option<&Tok> {
        self.t.get(self.i)
    }
    fn eat_op(&mut self, o: &str) -> bool {
        if matches!(self.peek(), Some(Tok::Op(x)) if *x == o) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn eat_word(&mut self, w: &str) -> bool {
        if matches!(self.peek(), Some(Tok::Id(x)) if x == w) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn or(&mut self) -> anyhow::Result<Ex> {
        let mut l = self.and()?;
        while self.eat_op("||") || self.eat_word("or") {
            let r = self.and()?;
            l = Ex::Bin("||", l.into(), r.into());
        }
        Ok(l)
    }
    fn and(&mut self) -> anyhow::Result<Ex> {
        let mut l = self.not()?;
        while self.eat_op("&&") || self.eat_word("and") {
            let r = self.not()?;
            l = Ex::Bin("&&", l.into(), r.into());
        }
        Ok(l)
    }
    fn not(&mut self) -> anyhow::Result<Ex> {
        if self.eat_op("!") || self.eat_word("not") {
            return Ok(Ex::Not(self.not()?.into()));
        }
        self.cmp()
    }
    fn cmp(&mut self) -> anyhow::Result<Ex> {
        let mut l = self.add()?;
        loop {
            let mut hit = None;
            for o in ["==", "!=", "<=", ">=", "<", ">"] {
                if self.eat_op(o) {
                    hit = Some(o);
                    break;
                }
            }
            let Some(o) = hit else { break };
            let r = self.add()?;
            l = Ex::Bin(o, l.into(), r.into());
        }
        Ok(l)
    }
    fn add(&mut self) -> anyhow::Result<Ex> {
        let mut l = self.mul()?;
        loop {
            let o = if self.eat_op("+") {
                "+"
            } else if self.eat_op("-") {
                "-"
            } else {
                break;
            };
            let r = self.mul()?;
            l = Ex::Bin(o, l.into(), r.into());
        }
        Ok(l)
    }
    fn mul(&mut self) -> anyhow::Result<Ex> {
        let mut l = self.unary()?;
        loop {
            let o = if self.eat_op("*") {
                "*"
            } else if self.eat_op("/") {
                "/"
            } else if self.eat_op("%") {
                "%"
            } else {
                break;
            };
            let r = self.unary()?;
            l = Ex::Bin(o, l.into(), r.into());
        }
        Ok(l)
    }
    fn unary(&mut self) -> anyhow::Result<Ex> {
        if self.eat_op("-") {
            return Ok(Ex::Neg(self.unary()?.into()));
        }
        if self.eat_op("+") {
            return self.unary();
        }
        if self.eat_op("!") || self.eat_word("not") {
            return Ok(Ex::Not(self.unary()?.into()));
        }
        self.primary()
    }
    fn primary(&mut self) -> anyhow::Result<Ex> {
        let t = self.t.get(self.i).cloned().context("unexpected end of expression")?;
        self.i += 1;
        match t {
            Tok::Num(v) => Ok(Ex::Lit(v)),
            Tok::Str(s) => Ok(Ex::Lit(V::Str(s))),
            Tok::Id(n) => match n.as_str() {
                "true" => Ok(Ex::Lit(V::Bool(true))),
                "false" => Ok(Ex::Lit(V::Bool(false))),
                "null" => Ok(Ex::Lit(V::Null)),
                _ if self.eat_op("(") => {
                    let mut a = vec![];
                    if !self.eat_op(")") {
                        loop {
                            a.push(self.or()?);
                            if self.eat_op(")") {
                                break;
                            }
                            if !self.eat_op(",") {
                                return Err(anyhow::anyhow!("expected ',' or ')'"));
                            }
                        }
                    }
                    Ok(Ex::Call(n, a))
                }
                _ => Ok(Ex::Var(n)),
            },
            Tok::Op("(") => {
                let e = self.or()?;
                if !self.eat_op(")") {
                    return Err(anyhow::anyhow!("missing ')'"));
                }
                Ok(e)
            }
            Tok::Op(o) => Err(anyhow::anyhow!("unexpected '{o}'")),
        }
    }
}

pub fn parse(src: &str) -> anyhow::Result<Ex> {
    if src.trim().is_empty() {
        return Err(anyhow::anyhow!("empty"));
    }
    let mut p = P { t: lex(src)?, i: 0 };
    let e = p.or()?;
    if let Some(t) = p.peek() {
        return Err(match t {
            Tok::Id(s) => anyhow::anyhow!("unexpected '{s}'"),
            Tok::Op(o) => anyhow::anyhow!("unexpected '{o}'"),
            Tok::Num(_) => anyhow::anyhow!("unexpected number"),
            Tok::Str(_) => anyhow::anyhow!("unexpected string"),
        });
    }
    Ok(e)
}
const FUNCS: &[&str] = &["abs", "min", "max", "clamp", "floor", "ceil", "round", "int", "float", "str"];
fn walk(e: &Ex, names: &[String], bad: &mut Option<String>) {
    match e {
        Ex::Lit(_) => {}
        Ex::Var(n) => {
            if !names.iter().any(|x| x == n) && bad.is_none() {
                *bad = Some(format!("unknown variable '{n}'"));
            }
        }
        Ex::Neg(a) | Ex::Not(a) => walk(a, names, bad),
        Ex::Bin(_, a, b) => {
            walk(a, names, bad);
            walk(b, names, bad);
        }
        Ex::Call(f, a) => {
            if !FUNCS.contains(&f.as_str()) && bad.is_none() {
                *bad = Some(if f == "len" { NO_LEN.to_string() } else { format!("unknown function '{f}'") });
            }
            for x in a {
                walk(x, names, bad);
            }
        }
    }
}
pub fn check(src: &str, names: &[String]) -> String {
    match parse(src) {
        Err(e) => format!("{e:#}"),
        Ok(ex) => {
            let mut bad = None;
            walk(&ex, names, &mut bad);
            bad.unwrap_or_default()
        }
    }
}
pub fn check_typed(src: &str, vars: &Vars) -> String {
    let names: Vec<String> = vars.0.iter().map(|v| v.0.clone()).collect();
    let m = check(src, &names);
    if !m.is_empty() {
        return m;
    }
    match eval(src, vars) {
        Err(e) if e.to_string().contains(GODOT) => format!("{e:#}"),
        _ => String::new(),
    }
}
const GODOT: &str = "in Godot";
const NO_LEN: &str = "len() does not work in Godot's expressions";
fn kind(v: &V) -> &'static str {
    match v {
        V::Null => "null",
        V::Bool(_) => "a bool",
        V::Int(_) | V::Float(_) => "a number",
        V::Str(_) => "text",
    }
}

pub fn add(a: &V, b: &V) -> anyhow::Result<V> {
    Ok(match (a, b) {
        (V::Str(x), V::Str(y)) => {
            let mut s = x.clone();
            let _ = write!(s, "{y}");
            V::Str(s)
        }
        (V::Str(_), _) | (_, V::Str(_)) => {
            return Err(anyhow::anyhow!(
                "cannot add {} and {} {GODOT}: wrap the other one in str(), e.g. \"Gold: \" + str(gold)",
                kind(a),
                kind(b)
            ));
        }
        (V::Int(x), V::Int(y)) => V::Int(x.checked_add(*y).context("integer overflow")?),
        _ if a.is_num() && b.is_num() => V::Float(a.num().unwrap() + b.num().unwrap()),
        _ => return Err(anyhow::anyhow!("cannot add {} and {} {GODOT}: use int() to turn a bool into a number", kind(a), kind(b))),
    })
}
pub fn sub(a: &V, b: &V) -> anyhow::Result<V> {
    Ok(match (a, b) {
        (V::Int(x), V::Int(y)) => V::Int(x.checked_sub(*y).context("integer overflow")?),
        _ if a.is_num() && b.is_num() => V::Float(a.num().unwrap() - b.num().unwrap()),
        _ => return Err(anyhow::anyhow!("cannot subtract {} and {} {GODOT}", kind(a), kind(b))),
    })
}
fn eq_ok(a: &V, b: &V) -> anyhow::Result<()> {
    if matches!(a, V::Null) || matches!(b, V::Null) || kind(a) == kind(b) {
        return Ok(());
    }
    Err(anyhow::anyhow!("cannot compare {} with {} {GODOT}: convert one side first, e.g. str(x), int(x) or x == true", kind(a), kind(b)))
}
fn eq(a: &V, b: &V) -> bool {
    match (a, b) {
        (V::Str(x), V::Str(y)) => x == y,
        (V::Null, V::Null) => true,
        (V::Bool(x), V::Bool(y)) => x == y,
        _ => match (a.num(), b.num()) {
            (Some(x), Some(y)) => x == y,
            _ => false,
        },
    }
}
fn bin(op: &str, a: V, b: V) -> anyhow::Result<V> {
    let nums = |a: &V, b: &V| -> anyhow::Result<(f64, f64)> {
        if a.is_num() && b.is_num() {
            Ok((a.num().unwrap(), b.num().unwrap()))
        } else {
            Err(anyhow::anyhow!("'{op}' needs numbers, got {} and {} {GODOT}", kind(a), kind(b)))
        }
    };
    Ok(match op {
        "+" => add(&a, &b)?,
        "-" => sub(&a, &b)?,
        "*" => match (&a, &b) {
            (V::Int(x), V::Int(y)) => V::Int(x.checked_mul(*y).context("integer overflow")?),
            _ => {
                let (x, y) = nums(&a, &b)?;
                V::Float(x * y)
            }
        },
        "/" => match (&a, &b) {
            (V::Int(_), V::Int(0)) => return Err(anyhow::anyhow!("division by zero")),
            (V::Int(x), V::Int(y)) => V::Int(x.checked_div(*y).context("integer overflow")?),
            _ => {
                let (x, y) = nums(&a, &b)?;
                V::Float(x / y)
            }
        },
        "%" => match (&a, &b) {
            (V::Int(_), V::Int(0)) => return Err(anyhow::anyhow!("division by zero")),
            (V::Int(x), V::Int(y)) => V::Int(x.checked_rem(*y).context("integer overflow")?),
            _ => return Err(anyhow::anyhow!("'%' needs two whole numbers {GODOT}: use int() on both sides")),
        },
        "==" => {
            eq_ok(&a, &b)?;
            V::Bool(eq(&a, &b))
        }
        "!=" => {
            eq_ok(&a, &b)?;
            V::Bool(!eq(&a, &b))
        }
        "<" | ">" | "<=" | ">=" => {
            let ord = match (&a, &b) {
                (V::Str(x), V::Str(y)) => x.cmp(y) as i32 as f64,
                (V::Bool(x), V::Bool(y)) => x.cmp(y) as i32 as f64,
                _ => {
                    let (x, y) = nums(&a, &b)?;
                    if x < y {
                        -1.0
                    } else if x > y {
                        1.0
                    } else {
                        0.0
                    }
                }
            };
            V::Bool(match op {
                "<" => ord < 0.0,
                ">" => ord > 0.0,
                "<=" => ord <= 0.0,
                _ => ord >= 0.0,
            })
        }
        _ => return Err(anyhow::anyhow!("bad operator {op}")),
    })
}
fn call(f: &str, a: &[V]) -> anyhow::Result<V> {
    let n = |i: usize| -> anyhow::Result<f64> {
        a.get(i).filter(|v| v.is_num()).and_then(|v| v.num()).with_context(|| format!("{f}() needs a number argument {GODOT}"))
    };
    let keep_int = a.iter().all(|v| matches!(v, V::Int(_)));
    let wrap = |x: f64| if keep_int { V::Int(x as i64) } else { V::Float(x) };
    Ok(match f {
        "abs" => wrap(n(0)?.abs()),
        "min" => wrap(n(0)?.min(n(1)?)),
        "max" => wrap(n(0)?.max(n(1)?)),
        "clamp" => wrap(n(0)?.max(n(1)?).min(n(2)?.max(n(1)?))),
        "floor" => V::Int(n(0)?.floor() as i64),
        "ceil" => V::Int(n(0)?.ceil() as i64),
        "round" => V::Int(n(0)?.round() as i64),
        "int" => match a.first() {
            Some(V::Str(s)) => V::Int(s.trim().parse::<f64>().unwrap_or(0.0) as i64),
            Some(V::Bool(b)) => V::Int(*b as i64),
            _ => V::Int(n(0)? as i64),
        },
        "float" => match a.first() {
            Some(V::Str(s)) => V::Float(s.trim().parse().unwrap_or(0.0)),
            Some(V::Bool(b)) => V::Float(*b as u8 as f64),
            _ => V::Float(n(0)?),
        },
        "str" => V::Str(a.first().map(|v| v.display()).unwrap_or_default()),
        "len" => return Err(anyhow::anyhow!(NO_LEN)),
        _ => return Err(anyhow::anyhow!("unknown function '{f}'")),
    })
}
pub fn eval_ex(e: &Ex, vars: &Vars) -> anyhow::Result<V> {
    Ok(match e {
        Ex::Lit(v) => v.clone(),
        Ex::Var(n) => vars.get(n).cloned().with_context(|| format!("unknown variable '{n}'"))?,
        Ex::Neg(a) => match eval_ex(a, vars)? {
            V::Int(i) => V::Int(i.checked_neg().context("integer overflow")?),
            V::Float(f) => V::Float(-f),
            o => return Err(anyhow::anyhow!("cannot negate {} {GODOT}", kind(&o))),
        },
        Ex::Not(a) => V::Bool(!eval_ex(a, vars)?.truthy()),
        Ex::Bin("&&", a, b) => {
            let (x, y) = (eval_ex(a, vars)?, eval_ex(b, vars)?);
            V::Bool(x.truthy() && y.truthy())
        }
        Ex::Bin("||", a, b) => {
            let (x, y) = (eval_ex(a, vars)?, eval_ex(b, vars)?);
            V::Bool(x.truthy() || y.truthy())
        }
        Ex::Bin(op, a, b) => bin(op, eval_ex(a, vars)?, eval_ex(b, vars)?)?,
        Ex::Call(f, a) => {
            let args: anyhow::Result<Vec<V>> = a.iter().map(|x| eval_ex(x, vars)).collect();
            call(f, &args?)?
        }
    })
}
pub fn eval(src: &str, vars: &Vars) -> anyhow::Result<V> {
    eval_ex(&parse(src)?, vars)
}

#[cfg(test)]
#[path = "../../../tests/unit/formats/dialogue/expr/tests.rs"]
mod tests;
