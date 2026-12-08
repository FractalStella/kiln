use crate::util::time::{civil, days};
use std::{cell::RefCell, collections::HashMap};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Unit {
    Plain,
    Percent,
    Money(char),
    Date,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Val {
    Num(f64, Unit),
    Text(String),
    Bool(bool),
    Empty,
}

pub type Fail = &'static str;
const MONEY: [char; 6] = ['$', '€', '£', '¥', '₩', '₹'];
const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const WEEKDAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

pub fn plain(v: f64) -> String {
    if !v.is_finite() {
        "#DIV".into()
    } else if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        let s = format!("{v:.6}");
        let s = s.trim_end_matches('0').trim_end_matches('.');
        if s == "-0" { "0".into() } else { s.to_string() }
    }
}

fn thousands(whole: &str) -> String {
    let mut out = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub fn show(v: &Val) -> String {
    match v {
        Val::Num(n, _) if !n.is_finite() => "#DIV".into(),
        Val::Num(n, Unit::Plain) => plain(*n),
        Val::Num(n, Unit::Percent) => format!("{}%", plain((n * 1e8).round() / 1e6)),
        Val::Num(n, Unit::Money(sign)) => {
            let text = format!("{:.2}", n.abs());
            let (whole, cents) = text.split_once('.').unwrap_or((&text, "00"));
            format!("{}{sign}{}.{cents}", if *n < 0.0 && text != "0.00" { "-" } else { "" }, thousands(whole))
        }
        Val::Num(n, Unit::Date) => {
            let (y, m, d) = civil(n.floor() as i64);
            format!("{y:04}-{m:02}-{d:02}")
        }
        Val::Text(t) => t.clone(),
        Val::Bool(b) => {
            if *b {
                "TRUE".into()
            } else {
                "FALSE".into()
            }
        }
        Val::Empty => String::new(),
    }
}

fn date(text: &str) -> Option<i64> {
    let parts: Vec<&str> = text.split(['-', '/']).collect();
    if parts.len() != 3 || parts.iter().any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    let n: Vec<u32> = parts.iter().filter_map(|p| p.parse().ok()).collect();
    if n.len() != 3 {
        return None;
    }
    let (y, m, d) = if parts[0].len() == 4 {
        (n[0], n[1], n[2])
    } else if parts[2].len() == 4 && text.contains('/') {
        if n[1] > 12 { (n[2], n[0], n[1]) } else { (n[2], n[1], n[0]) }
    } else {
        return None;
    };
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    days(&format!("{y:04}-{m:02}-{d:02}")).filter(|k| civil(*k).2 == d)
}

fn number_text(text: &str) -> Option<f64> {
    if text.is_empty()
        || !text.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'.' | b',' | b'-' | b'+' | b'e' | b'E'))
        || !text.bytes().any(|b| b.is_ascii_digit())
    {
        return None;
    }
    let commas = text.matches(',').count();
    if commas == 0 {
        return text.parse().ok();
    }
    let whole = text.split('.').next().unwrap_or("");
    let groups: Vec<&str> = whole.trim_start_matches(['-', '+']).split(',').collect();
    let grouped = groups.len() > 1
        && !groups[0].is_empty()
        && groups[0].len() <= 3
        && !groups[0].starts_with('0')
        && groups[1..].iter().all(|g| g.len() == 3);
    if grouped {
        text.replace(',', "").parse().ok()
    } else if commas == 1 && !text.contains('.') {
        text.replace(',', ".").parse().ok()
    } else {
        None
    }
}

pub fn literal(raw: &str) -> Val {
    let t = raw.trim();
    if t.is_empty() {
        return Val::Empty;
    }
    if t.eq_ignore_ascii_case("true") {
        return Val::Bool(true);
    }
    if t.eq_ignore_ascii_case("false") {
        return Val::Bool(false);
    }
    if let Some(d) = date(t) {
        return Val::Num(d as f64, Unit::Date);
    }
    if let Some(n) = t.strip_suffix('%')
        && let Some(n) = number_text(n.trim())
    {
        return Val::Num(n / 100.0, Unit::Percent);
    }
    for sign in MONEY {
        let (negative, body) = match t.strip_prefix('-') {
            Some(rest) => (true, rest.trim()),
            None => (false, t),
        };
        if let Some(rest) = body.strip_prefix(sign).or_else(|| body.strip_suffix(sign))
            && let Some(n) = number_text(rest.trim())
        {
            return Val::Num(if negative { -n } else { n }, Unit::Money(sign));
        }
    }
    match number_text(t) {
        Some(n) => Val::Num(n, Unit::Plain),
        None => Val::Text(raw.to_string()),
    }
}

pub type Area = ((usize, usize), (usize, usize));

#[derive(Clone, Copy, Debug, PartialEq)]
struct CellRef {
    row: usize,
    col: usize,
    abs_row: bool,
    abs_col: bool,
}

fn cell_ref(word: &str) -> Option<CellRef> {
    let b = word.as_bytes();
    let mut i = 0;
    let abs_col = b.first() == Some(&b'$');
    if abs_col {
        i += 1;
    }
    let from = i;
    while i < b.len() && b[i].is_ascii_alphabetic() {
        i += 1;
    }
    if i == from || i - from > 3 {
        return None;
    }
    let col = b[from..i].iter().fold(0usize, |a, c| a * 26 + (c.to_ascii_uppercase() - b'A') as usize + 1) - 1;
    let abs_row = b.get(i) == Some(&b'$');
    if abs_row {
        i += 1;
    }
    if i >= b.len() || !b[i..].iter().all(u8::is_ascii_digit) {
        return None;
    }
    let row: usize = word[i..].parse().ok()?;
    if row == 0 || row > 1_000_000 {
        return None;
    }
    Some(CellRef { row: row - 1, col, abs_row, abs_col })
}

pub fn column_name(mut i: usize) -> String {
    let mut s = String::new();
    loop {
        s.insert(0, (b'A' + (i % 26) as u8) as char);
        if i < 26 {
            break;
        }
        i = i / 26 - 1;
    }
    s
}
pub fn name_of(row: usize, col: usize) -> String {
    format!("{}{}", column_name(col), row + 1)
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    Str(String),
    Word(String),
    Op(&'static str),
}

fn lex(formula: &str) -> Result<Vec<(Tok, usize, usize)>, Fail> {
    let c: Vec<char> = formula.chars().collect();
    let mut out = vec![];
    let mut i = 0;
    while i < c.len() {
        let at = i;
        let ch = c[i];
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        if ch.is_ascii_digit() || ch == '.' {
            while i < c.len() && (c[i].is_ascii_digit() || c[i] == '.') {
                i += 1;
            }
            let t: String = c[at..i].iter().collect();
            out.push((Tok::Num(t.parse().map_err(|_| "SYNTAX")?), at, i));
            continue;
        }
        if ch == '"' {
            i += 1;
            let mut s = String::new();
            loop {
                match c.get(i) {
                    None => return Err("SYNTAX"),
                    Some('"') if c.get(i + 1) == Some(&'"') => {
                        s.push('"');
                        i += 2;
                    }
                    Some('"') => {
                        i += 1;
                        break;
                    }
                    Some(x) => {
                        s.push(*x);
                        i += 1;
                    }
                }
            }
            out.push((Tok::Str(s), at, i));
            continue;
        }
        if ch.is_alphabetic() || ch == '$' || ch == '_' {
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '$' || c[i] == '_') {
                i += 1;
            }
            out.push((Tok::Word(c[at..i].iter().collect()), at, i));
            continue;
        }
        let two: String = c[i..(i + 2).min(c.len())].iter().collect();
        let op = ["<=", ">=", "<>"]
            .into_iter()
            .find(|o| *o == two)
            .or_else(|| ["+", "-", "*", "/", "^", "&", "=", "<", ">", "(", ")", ",", ";", ":", "%"].into_iter().find(|o| o.starts_with(ch)))
            .ok_or("SYNTAX")?;
        i += op.len();
        out.push((Tok::Op(op), at, i));
    }
    Ok(out)
}

pub fn references(raw: &str) -> Vec<Area> {
    let Some(formula) = raw.strip_prefix('=') else { return vec![] };
    let Ok(t) = lex(formula) else { return vec![] };
    let mut out = vec![];
    let mut i = 0;
    while i < t.len() {
        if let Tok::Word(w) = &t[i].0
            && let Some(a) = cell_ref(w)
        {
            if let (Some((Tok::Op(":"), ..)), Some((Tok::Word(z), ..))) = (t.get(i + 1), t.get(i + 2))
                && let Some(z) = cell_ref(z)
            {
                out.push(((a.row.min(z.row), a.col.min(z.col)), (a.row.max(z.row), a.col.max(z.col))));
                i += 3;
                continue;
            }
            out.push(((a.row, a.col), (a.row, a.col)));
        }
        i += 1;
    }
    out
}

pub fn shifted(raw: &str, rows: i64, cols: i64) -> String {
    let Some(formula) = raw.strip_prefix('=') else { return raw.to_string() };
    let Ok(tokens) = lex(formula) else { return raw.to_string() };
    let c: Vec<char> = formula.chars().collect();
    let mut out = String::from("=");
    let mut done = 0;
    for (t, from, to) in tokens {
        let Tok::Word(w) = t else { continue };
        let Some(r) = cell_ref(&w) else { continue };
        let row = if r.abs_row { r.row as i64 } else { r.row as i64 + rows };
        let col = if r.abs_col { r.col as i64 } else { r.col as i64 + cols };
        out.extend(&c[done..from]);
        done = to;
        if row < 0 || col < 0 {
            out.push_str("#REF");
        } else {
            out.push_str(&format!(
                "{}{}{}{}",
                if r.abs_col { "$" } else { "" },
                column_name(col as usize),
                if r.abs_row { "$" } else { "" },
                row + 1
            ));
        }
    }
    out.extend(&c[done..]);
    out
}

pub fn wants_reference(before_cursor: &str) -> bool {
    before_cursor.starts_with('=') && before_cursor.trim_end().ends_with(['=', '+', '-', '*', '/', '^', '&', '(', ',', ';', ':', '<', '>'])
}

pub fn extend(source: &[String], more: usize, down: bool) -> Vec<String> {
    let n = source.len();
    if n == 0 {
        return vec![String::new(); more];
    }
    let copy = |k: usize| {
        let src = (n + k) % n;
        let steps = (n + k - src) as i64;
        let (dr, dc) = if down { (steps, 0) } else { (0, steps) };
        shifted(&source[src], dr, dc)
    };
    if source.iter().any(|s| s.starts_with('=')) {
        return (0..more).map(copy).collect();
    }
    let values: Vec<Val> = source.iter().map(|s| literal(s)).collect();
    if let Some(numbers) = values.iter().map(|v| if let Val::Num(x, u) = v { Some((*x, *u)) } else { None }).collect::<Option<Vec<_>>>()
        && numbers.iter().all(|x| x.1 == numbers[0].1)
    {
        let step = if n > 1 {
            (numbers[n - 1].0 - numbers[0].0) / (n - 1) as f64
        } else if numbers[0].1 == Unit::Date {
            1.0
        } else {
            0.0
        };
        if n == 1 && step == 0.0 {
            return (0..more).map(copy).collect();
        }
        return (1..=more).map(|k| show(&Val::Num(numbers[n - 1].0 + step * k as f64, numbers[0].1))).collect();
    }
    for list in [&MONTHS[..], &WEEKDAYS[..]] {
        for short in [false, true] {
            let find = |s: &str| {
                list.iter().position(|m| if short { m[..3].eq_ignore_ascii_case(s.trim()) } else { m.eq_ignore_ascii_case(s.trim()) })
            };
            if let Some(at) = source.iter().map(|s| find(s)).collect::<Option<Vec<_>>>() {
                let step = if n > 1 { (at[1] + list.len() - at[0]) % list.len() } else { 1 };
                return (1..=more)
                    .map(|k| {
                        let m = list[(at[n - 1] + step * k) % list.len()];
                        if short { m[..3].to_string() } else { m.to_string() }
                    })
                    .collect();
            }
        }
    }
    let split = |s: &str| {
        let digits = s.chars().rev().take_while(char::is_ascii_digit).count();
        (digits > 0)
            .then(|| (s[..s.len() - digits].to_string(), s[s.len() - digits..].parse::<i64>().ok()))
            .and_then(|(a, b)| b.map(|b| (a, b)))
    };
    if let Some(parts) = source.iter().map(|s| split(s)).collect::<Option<Vec<_>>>()
        && parts.iter().all(|p| p.0 == parts[0].0)
    {
        let step = if n > 1 { parts[1].1 - parts[0].1 } else { 1 };
        return (1..=more).map(|k| format!("{}{}", parts[0].0, parts[n - 1].1 + step * k as i64)).collect();
    }
    (0..more).map(copy).collect()
}

fn add_unit(a: Unit, b: Unit, subtract: bool) -> Result<Unit, Fail> {
    use Unit::*;
    Ok(match (a, b) {
        (x, y) if x == y => {
            if x == Date {
                if subtract { Plain } else { return Err("UNIT") }
            } else {
                x
            }
        }
        (Money(_), Money(_)) => return Err("UNIT"),
        (Date, Plain) => Date,
        (Plain, Date) if !subtract => Date,
        (Date, _) | (_, Date) => return Err("UNIT"),
        (Money(s), _) | (_, Money(s)) => Money(s),
        (Percent, Plain) | (Plain, Percent) => Plain,
        _ => Plain,
    })
}

fn number(v: &Val) -> Result<(f64, Unit), Fail> {
    match v {
        Val::Num(n, u) => Ok((*n, *u)),
        Val::Bool(b) => Ok((*b as i64 as f64, Unit::Plain)),
        Val::Empty => Ok((0.0, Unit::Plain)),
        Val::Text(_) => Err("TEXT"),
    }
}
fn truth(v: &Val) -> Result<bool, Fail> {
    Ok(number(v)?.0 != 0.0)
}

enum Arg {
    One(Val),
    Many(Vec<Vec<Val>>),
}
impl Arg {
    fn flat(&self) -> Vec<Val> {
        match self {
            Arg::One(v) => vec![v.clone()],
            Arg::Many(rows) => rows.iter().flatten().cloned().collect(),
        }
    }
    fn one(&self) -> Result<Val, Fail> {
        match self {
            Arg::One(v) => Ok(v.clone()),
            Arg::Many(r) if r.len() == 1 && r[0].len() == 1 => Ok(r[0][0].clone()),
            _ => Err("RANGE"),
        }
    }
}

fn total(values: &[(f64, Unit)]) -> Result<(f64, Unit), Fail> {
    let mut unit = None;
    let mut sum = 0.0;
    for (v, u) in values {
        sum += v;
        unit = Some(match unit {
            None => *u,
            Some(Unit::Date) if *u == Unit::Date => Unit::Date,
            Some(a) => add_unit(a, *u, false)?,
        });
    }
    Ok((sum, unit.unwrap_or(Unit::Plain)))
}

fn same(a: &Val, b: &Val) -> bool {
    match (a, b) {
        (Val::Text(x), Val::Text(y)) => x.trim().eq_ignore_ascii_case(y.trim()),
        (Val::Num(x, _), Val::Num(y, _)) => (x - y).abs() < 1e-9,
        _ => a == b,
    }
}

fn passes(v: &Val, test: &Val) -> bool {
    let Val::Text(t) = test else { return same(v, test) };
    for op in ["<=", ">=", "<>", "<", ">", "="] {
        if let Some(rest) = t.strip_prefix(op) {
            let want = literal(rest);
            return match (op, v, &want) {
                ("=", ..) => same(v, &want),
                ("<>", ..) => !same(v, &want),
                (_, Val::Num(a, _), Val::Num(b, _)) => match op {
                    "<=" => a <= b,
                    ">=" => a >= b,
                    "<" => a < b,
                    _ => a > b,
                },
                _ => false,
            };
        }
    }
    same(v, &literal(t))
}

pub struct Book<'a> {
    rows: &'a [Vec<String>],
    seen: RefCell<HashMap<(usize, usize), Option<Result<Val, Fail>>>>,
}

impl<'a> Book<'a> {
    pub fn new(rows: &'a [Vec<String>]) -> Self {
        Book { rows, seen: RefCell::default() }
    }
    pub fn raw(&self, r: usize, c: usize) -> &str {
        self.rows.get(r).and_then(|x| x.get(c)).map_or("", String::as_str)
    }
    pub fn value(&self, r: usize, c: usize) -> Result<Val, Fail> {
        self.at(r, c, 0)
    }
    fn at(&self, r: usize, c: usize, depth: u16) -> Result<Val, Fail> {
        let raw = self.raw(r, c);
        let Some(formula) = raw.strip_prefix('=') else { return Ok(literal(raw)) };
        match self.seen.borrow().get(&(r, c)) {
            Some(Some(done)) => return done.clone(),
            Some(None) => return Err("LOOP"),
            None => {}
        }
        if depth > 200 {
            return Err("LOOP");
        }
        self.seen.borrow_mut().insert((r, c), None);
        let result = lex(formula).and_then(|tokens| {
            let mut p = Parse { t: tokens, i: 0, book: self, depth: depth + 1, nest: 0 };
            let v = p.expr()?;
            if p.i < p.t.len() { Err("SYNTAX") } else { Ok(v) }
        });
        self.seen.borrow_mut().insert((r, c), Some(result.clone()));
        result
    }
    pub fn shown(&self, r: usize, c: usize) -> String {
        let raw = self.raw(r, c);
        if !raw.starts_with('=') {
            return raw.to_string();
        }
        match self.value(r, c) {
            Ok(v) => show(&v),
            Err(e) => format!("#{e}"),
        }
    }
}

struct Parse<'a, 'b> {
    t: Vec<(Tok, usize, usize)>,
    i: usize,
    book: &'a Book<'b>,
    depth: u16,
    nest: u16,
}
impl Parse<'_, '_> {
    fn peek(&self) -> Option<&Tok> {
        self.t.get(self.i).map(|x| &x.0)
    }
    fn eat(&mut self, op: &str) -> bool {
        let hit = matches!(self.peek(), Some(Tok::Op(o)) if *o == op);
        if hit {
            self.i += 1;
        }
        hit
    }
    fn expr(&mut self) -> Result<Val, Fail> {
        self.nest += 1;
        if self.nest > 60 {
            return Err("SYNTAX");
        }
        let mut left = self.joined()?;
        while let Some(op) = ["=", "<>", "<=", ">=", "<", ">"].into_iter().find(|o| self.eat(o)) {
            let right = self.joined()?;
            let order = match (&left, &right) {
                (Val::Text(a), Val::Text(b)) => a.to_lowercase().cmp(&b.to_lowercase()),
                _ => number(&left)?.0.total_cmp(&number(&right)?.0),
            };
            left = Val::Bool(match op {
                "=" => order.is_eq(),
                "<>" => !order.is_eq(),
                "<=" => order.is_le(),
                ">=" => order.is_ge(),
                "<" => order.is_lt(),
                _ => order.is_gt(),
            });
        }
        self.nest -= 1;
        Ok(left)
    }
    fn joined(&mut self) -> Result<Val, Fail> {
        let mut v = self.sum()?;
        while self.eat("&") {
            let r = self.sum()?;
            v = Val::Text(show(&v) + &show(&r));
        }
        Ok(v)
    }
    fn sum(&mut self) -> Result<Val, Fail> {
        let mut v = self.product()?;
        loop {
            let minus = if self.eat("+") {
                false
            } else if self.eat("-") {
                true
            } else {
                return Ok(v);
            };
            let (a, au) = number(&v)?;
            let (b, bu) = number(&self.product()?)?;
            v = Val::Num(if minus { a - b } else { a + b }, add_unit(au, bu, minus)?);
        }
    }
    fn product(&mut self) -> Result<Val, Fail> {
        let mut v = self.power()?;
        loop {
            let divide = if self.eat("*") {
                false
            } else if self.eat("/") {
                true
            } else {
                return Ok(v);
            };
            let (a, au) = number(&v)?;
            let (b, bu) = number(&self.power()?)?;
            if divide && b == 0.0 {
                return Err("DIV");
            }
            let unit = match (au, bu) {
                (Unit::Money(x), Unit::Money(y)) => {
                    if divide && x == y {
                        Unit::Plain
                    } else {
                        return Err("UNIT");
                    }
                }
                (Unit::Money(s), _) => Unit::Money(s),
                (_, Unit::Money(s)) => {
                    if divide {
                        return Err("UNIT");
                    } else {
                        Unit::Money(s)
                    }
                }
                (Unit::Percent, Unit::Percent) if !divide => Unit::Percent,
                _ => Unit::Plain,
            };
            v = Val::Num(if divide { a / b } else { a * b }, unit);
        }
    }
    fn power(&mut self) -> Result<Val, Fail> {
        let mut v = self.unary()?;
        while self.eat("^") {
            let (a, _) = number(&v)?;
            let (b, _) = number(&self.unary()?)?;
            v = Val::Num(a.powf(b), Unit::Plain);
        }
        Ok(v)
    }
    fn unary(&mut self) -> Result<Val, Fail> {
        if self.eat("-") {
            self.nest += 1;
            if self.nest > 60 {
                return Err("SYNTAX");
            }
            let (n, u) = number(&self.unary()?)?;
            self.nest -= 1;
            return Ok(Val::Num(-n, u));
        }
        let v = self.atom()?;
        if self.eat("%") {
            return Ok(Val::Num(number(&v)?.0 / 100.0, Unit::Percent));
        }
        Ok(v)
    }
    fn atom(&mut self) -> Result<Val, Fail> {
        let Some(token) = self.peek().cloned() else { return Err("SYNTAX") };
        self.i += 1;
        match token {
            Tok::Num(n) => Ok(Val::Num(n, Unit::Plain)),
            Tok::Str(s) => Ok(Val::Text(s)),
            Tok::Op("(") => {
                let v = self.expr()?;
                if self.eat(")") { Ok(v) } else { Err("SYNTAX") }
            }
            Tok::Word(w) => {
                if self.eat("(") {
                    return self.call(&w.to_ascii_uppercase());
                }
                if w.eq_ignore_ascii_case("true") {
                    return Ok(Val::Bool(true));
                }
                if w.eq_ignore_ascii_case("false") {
                    return Ok(Val::Bool(false));
                }
                let r = cell_ref(&w).ok_or("NAME")?;
                self.book.at(r.row, r.col, self.depth)
            }
            Tok::Op(_) => Err("SYNTAX"),
        }
    }
    fn argument(&mut self) -> Result<Arg, Fail> {
        if let (Some((Tok::Word(a), ..)), Some((Tok::Op(":"), ..)), Some((Tok::Word(z), ..))) =
            (self.t.get(self.i), self.t.get(self.i + 1), self.t.get(self.i + 2))
            && let (Some(a), Some(z)) = (cell_ref(a), cell_ref(z))
        {
            self.i += 3;
            let last_row = a.row.max(z.row).min(self.book.rows.len().saturating_sub(1));
            let width = self.book.rows.iter().map(Vec::len).max().unwrap_or(0);
            let last_col = a.col.max(z.col).min(width.saturating_sub(1));
            let mut rows = vec![];
            for r in a.row.min(z.row)..=last_row {
                let mut row = vec![];
                for c in a.col.min(z.col)..=last_col {
                    row.push(self.book.at(r, c, self.depth)?);
                }
                rows.push(row);
            }
            return Ok(Arg::Many(rows));
        }
        Ok(Arg::One(self.expr()?))
    }
    fn call(&mut self, name: &str) -> Result<Val, Fail> {
        let mut args = vec![];
        if !self.eat(")") {
            loop {
                args.push(self.argument()?);
                if self.eat(",") || self.eat(";") {
                    continue;
                }
                if self.eat(")") {
                    break;
                }
                return Err("SYNTAX");
            }
        }
        let all: Vec<Val> = args.iter().flat_map(Arg::flat).collect();
        let numbers: Vec<(f64, Unit)> = all.iter().filter_map(|v| if let Val::Num(n, u) = v { Some((*n, *u)) } else { None }).collect();
        let arg = |k: usize| args.get(k).ok_or("ARGS").and_then(Arg::one);
        let num = |k: usize| arg(k).and_then(|v| number(&v));
        let text = |k: usize| arg(k).map(|v| show(&v));
        let plain_num = |n: f64| Ok(Val::Num(n, Unit::Plain));
        match name {
            "SUM" => total(&numbers).map(|(n, u)| Val::Num(n, u)),
            "AVG" | "AVERAGE" => {
                if numbers.is_empty() {
                    return Err("EMPTY");
                }
                if numbers.iter().all(|x| x.1 == Unit::Date) {
                    return Ok(Val::Num((numbers.iter().map(|x| x.0).sum::<f64>() / numbers.len() as f64).floor(), Unit::Date));
                }
                let (s, u) = total(&numbers)?;
                Ok(Val::Num(s / numbers.len() as f64, u))
            }
            "MIN" | "MAX" => numbers
                .iter()
                .copied()
                .reduce(|a, b| if (name == "MIN") == (b.0 < a.0) { b } else { a })
                .map(|(n, u)| Val::Num(n, u))
                .ok_or("EMPTY"),
            "MEDIAN" => {
                let mut v = numbers.clone();
                v.sort_by(|a, b| a.0.total_cmp(&b.0));
                if v.is_empty() {
                    return Err("EMPTY");
                }
                let m = v.len() / 2;
                Ok(Val::Num(if v.len() % 2 == 1 { v[m].0 } else { (v[m - 1].0 + v[m].0) / 2.0 }, v[m].1))
            }
            "PRODUCT" => plain_num(numbers.iter().map(|x| x.0).product()),
            "COUNT" => plain_num(numbers.len() as f64),
            "COUNTA" => plain_num(all.iter().filter(|v| **v != Val::Empty).count() as f64),
            "COUNTBLANK" => plain_num(all.iter().filter(|v| **v == Val::Empty).count() as f64),
            "ABS" => num(0).map(|(n, u)| Val::Num(n.abs(), u)),
            "INT" => num(0).map(|(n, u)| Val::Num(n.floor(), u)),
            "SQRT" => num(0).and_then(|(n, _)| if n < 0.0 { Err("NUM") } else { plain_num(n.sqrt()) }),
            "POW" | "POWER" => plain_num(num(0)?.0.powf(num(1)?.0)),
            "MOD" => {
                let (a, b) = (num(0)?.0, num(1)?.0);
                if b == 0.0 { Err("DIV") } else { plain_num(a - b * (a / b).floor()) }
            }
            "ROUND" | "ROUNDUP" | "ROUNDDOWN" => {
                let (n, u) = num(0)?;
                let places = if args.len() > 1 { num(1)?.0.clamp(-12.0, 12.0) } else { 0.0 };
                let k = 10f64.powf(places);
                let x = n * k;
                Ok(Val::Num(
                    match name {
                        "ROUND" => x.round(),
                        "ROUNDUP" => x.abs().ceil().copysign(x),
                        _ => x.trunc(),
                    } / k,
                    u,
                ))
            }
            "IF" => {
                if truth(&arg(0)?)? {
                    arg(1)
                } else if args.len() > 2 {
                    arg(2)
                } else {
                    Ok(Val::Bool(false))
                }
            }
            "AND" => all.iter().try_fold(true, |a, v| Ok::<bool, Fail>(a && truth(v)?)).map(Val::Bool),
            "OR" => all.iter().try_fold(false, |a, v| Ok::<bool, Fail>(a || truth(v)?)).map(Val::Bool),
            "NOT" => Ok(Val::Bool(!truth(&arg(0)?)?)),
            "CONCAT" | "CONCATENATE" => Ok(Val::Text(all.iter().map(show).collect())),
            "LEN" => plain_num(text(0)?.chars().count() as f64),
            "UPPER" => text(0).map(|t| Val::Text(t.to_uppercase())),
            "LOWER" => text(0).map(|t| Val::Text(t.to_lowercase())),
            "TRIM" => text(0).map(|t| Val::Text(t.split_whitespace().collect::<Vec<_>>().join(" "))),
            "LEFT" | "RIGHT" => {
                let t: Vec<char> = text(0)?.chars().collect();
                let n = if args.len() > 1 { num(1)?.0.max(0.0) as usize } else { 1 }.min(t.len());
                Ok(Val::Text(if name == "LEFT" { t[..n].iter().collect() } else { t[t.len() - n..].iter().collect() }))
            }
            "COUNTIF" | "SUMIF" | "AVERAGEIF" => {
                let looked = args.first().ok_or("ARGS")?.flat();
                let test = arg(1)?;
                let summed = args.get(2).map_or_else(|| looked.clone(), Arg::flat);
                let hits: Vec<usize> = (0..looked.len()).filter(|k| passes(&looked[*k], &test)).collect();
                if name == "COUNTIF" {
                    return plain_num(hits.len() as f64);
                }
                let picked: Vec<(f64, Unit)> = hits
                    .iter()
                    .filter_map(|k| match summed.get(*k) {
                        Some(Val::Num(n, u)) => Some((*n, *u)),
                        _ => None,
                    })
                    .collect();
                let (s, u) = total(&picked)?;
                if name == "SUMIF" {
                    Ok(Val::Num(s, u))
                } else if picked.is_empty() {
                    Err("EMPTY")
                } else {
                    Ok(Val::Num(s / picked.len() as f64, u))
                }
            }
            "VLOOKUP" => {
                let want = arg(0)?;
                let Some(Arg::Many(table)) = args.get(1) else { return Err("RANGE") };
                let column = num(2)?.0 as usize;
                table
                    .iter()
                    .find(|row| row.first().is_some_and(|v| same(v, &want)))
                    .ok_or("N/A")
                    .and_then(|row| row.get(column.wrapping_sub(1)).cloned().ok_or("REF"))
            }
            "TODAY" => {
                let (y, m, d) = crate::util::time::today();
                Ok(Val::Num(days(&format!("{y:04}-{m:02}-{d:02}")).unwrap_or(0) as f64, Unit::Date))
            }
            _ => Err("NAME"),
        }
    }
}

pub const FUNCTIONS: [(&str, &str); 18] = [
    ("SUM", "SUM(A1:A9)"),
    ("AVERAGE", "AVERAGE(A1:A9)"),
    ("MIN", "MIN(A1:A9)"),
    ("MAX", "MAX(A1:A9)"),
    ("COUNT", "COUNT(A1:A9)"),
    ("COUNTA", "COUNTA(A1:A9)"),
    ("MEDIAN", "MEDIAN(A1:A9)"),
    ("IF", "IF(A1>0, \"yes\", \"no\")"),
    ("AND", "AND(A1>0, B1>0)"),
    ("OR", "OR(A1>0, B1>0)"),
    ("ROUND", "ROUND(A1, 2)"),
    ("SUMIF", "SUMIF(A1:A9, \">5\", B1:B9)"),
    ("COUNTIF", "COUNTIF(A1:A9, \"done\")"),
    ("AVERAGEIF", "AVERAGEIF(A1:A9, \">0\")"),
    ("VLOOKUP", "VLOOKUP(\"sword\", A1:C9, 2)"),
    ("CONCAT", "CONCAT(A1, \" \", B1)"),
    ("LEN", "LEN(A1)"),
    ("TODAY", "TODAY()"),
];

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/database/tabs/database/formula/tests.rs"]
mod tests;
