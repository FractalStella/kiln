use serde::{Deserialize, Serialize};
use std::sync::Arc;

fn no(b: &bool) -> bool {
    !*b
}
fn zero8(v: &i8) -> bool {
    *v == 0
}
fn zerou(v: &u8) -> bool {
    *v == 0
}
fn zerof(v: &f32) -> bool {
    *v == 0.0
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub enum Font {
    #[default]
    Sans,
    Serif,
    Display,
    Mono,
}
impl Font {
    pub const ALL: [Font; 4] = [Font::Sans, Font::Serif, Font::Display, Font::Mono];
    pub fn label(self) -> &'static str {
        match self {
            Font::Sans => "Inter",
            Font::Serif => "Serif",
            Font::Display => "Chakra Petch",
            Font::Mono => "JetBrains Mono",
        }
    }
    pub fn office_name(self) -> &'static str {
        match self {
            Font::Sans => "Inter",
            Font::Serif => "Georgia",
            Font::Display => "Chakra Petch",
            Font::Mono => "JetBrains Mono",
        }
    }
    pub fn from_name(n: &str) -> Font {
        let n = n.to_ascii_lowercase();
        if ["mono", "courier", "consol", "code", "menlo"].iter().any(|k| n.contains(k)) {
            Font::Mono
        } else if n.contains("chakra") || n.contains("display") {
            Font::Display
        } else if ["serif", "times", "georgia", "garamond", "cambria", "book", "roman", "palatino", "libre baskerville", "merriweather"]
            .iter()
            .any(|k| n.contains(k))
            && !n.contains("sans")
        {
            Font::Serif
        } else {
            Font::Sans
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Style {
    #[serde(skip_serializing_if = "no")]
    pub bold: bool,
    #[serde(skip_serializing_if = "no")]
    pub italic: bool,
    #[serde(skip_serializing_if = "no")]
    pub underline: bool,
    #[serde(skip_serializing_if = "no")]
    pub strike: bool,
    #[serde(skip_serializing_if = "zero8")]
    pub script: i8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<Font>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub face: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub highlight: Option<[u8; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct Run {
    pub text: String,
    #[serde(flatten)]
    pub style: Style,
}
impl Run {
    pub fn new(t: impl Into<String>, style: Style) -> Run {
        Run { text: t.into(), style }
    }
    pub fn plain(t: impl Into<String>) -> Run {
        Run::new(t, Style::default())
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub enum Kind {
    Title,
    Subtitle,
    H1,
    H2,
    H3,
    #[default]
    Body,
    Quote,
    Code,
}
impl Kind {
    pub const ALL: [Kind; 8] = [Kind::Body, Kind::Title, Kind::Subtitle, Kind::H1, Kind::H2, Kind::H3, Kind::Quote, Kind::Code];
    pub fn label(self) -> &'static str {
        match self {
            Kind::Title => "Title",
            Kind::Subtitle => "Subtitle",
            Kind::H1 => "Heading 1",
            Kind::H2 => "Heading 2",
            Kind::H3 => "Heading 3",
            Kind::Body => "Normal text",
            Kind::Quote => "Quote",
            Kind::Code => "Code",
        }
    }
    pub fn level(self) -> u8 {
        match self {
            Kind::Title => 1,
            Kind::H1 => 1,
            Kind::H2 => 2,
            Kind::H3 => 3,
            _ => 0,
        }
    }
    pub fn heading(l: u8) -> Kind {
        match l {
            0 => Kind::Body,
            1 => Kind::H1,
            2 => Kind::H2,
            _ => Kind::H3,
        }
    }
}
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum ListKind {
    Bullet,
    Number,
    Check,
}
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Para {
    pub kind: Kind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub list: Option<ListKind>,
    #[serde(skip_serializing_if = "zerou")]
    pub level: u8,
    #[serde(skip_serializing_if = "no")]
    pub checked: bool,
    pub align: Align,
    #[serde(skip_serializing_if = "zerof")]
    pub spacing: f32,
    #[serde(skip_serializing_if = "zerof")]
    pub indent: f32,
    #[serde(skip_serializing_if = "zerof")]
    pub first: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<f32>,
    #[serde(skip_serializing_if = "no")]
    pub page_break: bool,
    pub runs: Vec<Run>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Table {
    pub rows: Vec<Vec<Para>>,
    pub widths: Vec<f32>,
    pub header: bool,
}
impl Table {
    pub fn new(rows: usize, cols: usize) -> Table {
        Table { rows: vec![vec![Para::default(); cols.max(1)]; rows.max(1)], widths: vec![1.0; cols.max(1)], header: false }
    }
    pub fn cols(&self) -> usize {
        self.widths.len().max(self.rows.iter().map(|r| r.len()).max().unwrap_or(0)).max(1)
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Image {
    #[serde(with = "b64")]
    pub data: Arc<Vec<u8>>,
    pub w: f32,
    pub h: f32,
    pub align: Align,
    pub alt: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Block {
    Para(Para),
    Table(Table),
    Image(Image),
    Rule,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub enum Paper {
    #[default]
    A4,
    Letter,
    Legal,
    A5,
}
impl Paper {
    pub const ALL: [Paper; 4] = [Paper::A4, Paper::Letter, Paper::Legal, Paper::A5];
    pub fn label(self) -> &'static str {
        match self {
            Paper::A4 => "A4 (21 x 29.7 cm)",
            Paper::Letter => "Letter (8.5 x 11 in)",
            Paper::Legal => "Legal (8.5 x 14 in)",
            Paper::A5 => "A5 (14.8 x 21 cm)",
        }
    }
    pub fn size(self) -> (f32, f32) {
        match self {
            Paper::A4 => (595.28, 841.89),
            Paper::Letter => (612.0, 792.0),
            Paper::Legal => (612.0, 1008.0),
            Paper::A5 => (419.53, 595.28),
        }
    }
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Page {
    pub paper: Paper,
    pub landscape: bool,
    pub margins: [f32; 4],
}
impl Default for Page {
    fn default() -> Self {
        Page { paper: Paper::A4, landscape: false, margins: [72.0; 4] }
    }
}
impl Page {
    pub fn size(&self) -> (f32, f32) {
        let (w, h) = self.paper.size();
        if self.landscape { (h, w) } else { (w, h) }
    }
    pub fn content_w(&self) -> f32 {
        (self.size().0 - self.margins[1] - self.margins[3]).max(72.0)
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Doc {
    pub version: u32,
    pub title: String,
    pub header: String,
    pub footer: String,
    pub page_numbers: bool,
    pub page: Page,
    pub blocks: Vec<Block>,
    #[serde(skip_serializing)]
    pub text: String,
}
impl Default for Doc {
    fn default() -> Self {
        Doc {
            version: 2,
            title: String::new(),
            header: String::new(),
            footer: String::new(),
            page_numbers: false,
            page: Page::default(),
            blocks: vec![Block::Para(Para::default())],
            text: String::new(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash, Default)]
pub struct Pid {
    pub block: usize,
    pub cell: Option<(usize, usize)>,
}
impl Pid {
    pub fn top(block: usize) -> Pid {
        Pid { block, cell: None }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash, Default)]
pub struct Pos {
    pub p: Pid,
    pub off: usize,
}
impl Pos {
    pub fn new(block: usize, off: usize) -> Pos {
        Pos { p: Pid::top(block), off }
    }
}

#[derive(Debug, PartialEq)]
pub enum Join {
    Moved(Pos),
    Atom(usize),
    Nothing,
}

pub fn byte_of(s: &str, ch: usize) -> usize {
    s.char_indices().nth(ch).map_or(s.len(), |(i, _)| i)
}

impl Para {
    pub fn new(kind: Kind, text: &str) -> Para {
        Para { kind, runs: if text.is_empty() { vec![] } else { vec![Run::plain(text)] }, ..Default::default() }
    }
    pub fn text(&self) -> String {
        self.runs.iter().map(|r| r.text.as_str()).collect()
    }
    pub fn len(&self) -> usize {
        self.runs.iter().map(|r| r.text.chars().count()).sum()
    }
    pub fn is_empty(&self) -> bool {
        self.runs.iter().all(|r| r.text.is_empty())
    }
    pub fn props(&self) -> Para {
        Para { runs: vec![], ..self.clone() }
    }
    pub fn split_at(&mut self, off: usize) -> usize {
        let mut at = 0;
        for i in 0..self.runs.len() {
            let n = self.runs[i].text.chars().count();
            if off <= at {
                return i;
            }
            if off < at + n {
                let b = byte_of(&self.runs[i].text, off - at);
                let tail = self.runs[i].text.split_off(b);
                let st = self.runs[i].style.clone();
                self.runs.insert(i + 1, Run::new(tail, st));
                return i + 1;
            }
            at += n;
        }
        self.runs.len()
    }
    pub fn normalize(&mut self) {
        self.runs.retain(|r| !r.text.is_empty());
        let mut i = 1;
        while i < self.runs.len() {
            if self.runs[i].style == self.runs[i - 1].style {
                let t = self.runs.remove(i).text;
                self.runs[i - 1].text.push_str(&t);
            } else {
                i += 1;
            }
        }
    }
    pub fn insert(&mut self, off: usize, text: &str, style: Style) {
        if text.is_empty() {
            return;
        }
        let i = self.split_at(off.min(self.len()));
        self.runs.insert(i, Run::new(text, style));
        self.normalize();
    }
    pub fn insert_runs(&mut self, off: usize, runs: Vec<Run>) {
        let i = self.split_at(off.min(self.len()));
        for (k, r) in runs.into_iter().enumerate() {
            self.runs.insert(i + k, r);
        }
        self.normalize();
    }
    pub fn delete(&mut self, a: usize, b: usize) {
        let n = self.len();
        let (a, b) = (a.min(n), b.min(n));
        if a >= b {
            return;
        }
        let i = self.split_at(a);
        let j = self.split_at(b);
        self.runs.drain(i..j);
        self.normalize();
    }
    pub fn slice(&self, a: usize, b: usize) -> Vec<Run> {
        let mut c = self.clone();
        let n = c.len();
        c.delete(b.min(n), n);
        c.delete(0, a);
        c.runs
    }
    pub fn style_at(&self, off: usize) -> Style {
        let mut at = 0;
        let mut last = None;
        for r in &self.runs {
            let n = r.text.chars().count();
            if n == 0 {
                continue;
            }
            if off == 0 {
                return r.style.clone();
            }
            if off <= at + n {
                let mut s = r.style.clone();
                if off == at + n && s.link.is_some() {
                    s.link = None;
                }
                return s;
            }
            at += n;
            last = Some(r);
        }
        last.map(|r| {
            let mut s = r.style.clone();
            s.link = None;
            s
        })
        .unwrap_or_default()
    }
    pub fn format(&mut self, a: usize, b: usize, f: &dyn Fn(&mut Style)) {
        if a >= b {
            return;
        }
        let i = self.split_at(a);
        let j = self.split_at(b);
        for r in &mut self.runs[i..j] {
            f(&mut r.style);
        }
        self.normalize();
    }
    pub fn all(&self, a: usize, b: usize, pred: &dyn Fn(&Style) -> bool) -> Option<bool> {
        if a >= b {
            return None;
        }
        let mut at = 0;
        let mut any = false;
        for r in &self.runs {
            let n = r.text.chars().count();
            if at < b && at + n > a && n > 0 {
                any = true;
                if !pred(&r.style) {
                    return Some(false);
                }
            }
            at += n;
        }
        any.then_some(true)
    }
    pub fn word_at(&self, off: usize) -> (usize, usize) {
        let c: Vec<char> = self.text().chars().collect();
        let cls = |ch: char| {
            if ch.is_alphanumeric() || ch == '_' || ch == '\'' {
                1
            } else if ch.is_whitespace() {
                0
            } else {
                2
            }
        };
        let off = off.min(c.len());
        let k = if off < c.len() {
            cls(c[off])
        } else if off > 0 {
            cls(c[off - 1])
        } else {
            return (0, 0);
        };
        let (mut a, mut b) = (off, off);
        while a > 0 && cls(c[a - 1]) == k {
            a -= 1;
        }
        while b < c.len() && cls(c[b]) == k {
            b += 1;
        }
        (a, b)
    }
}

impl Doc {
    pub fn para(&self, id: Pid) -> Option<&Para> {
        match (self.blocks.get(id.block)?, id.cell) {
            (Block::Para(p), None) => Some(p),
            (Block::Table(t), Some((r, c))) => t.rows.get(r)?.get(c),
            _ => None,
        }
    }
    pub fn para_mut(&mut self, id: Pid) -> Option<&mut Para> {
        match (self.blocks.get_mut(id.block)?, id.cell) {
            (Block::Para(p), None) => Some(p),
            (Block::Table(t), Some((r, c))) => t.rows.get_mut(r)?.get_mut(c),
            _ => None,
        }
    }
    pub fn len_of(&self, id: Pid) -> usize {
        self.para(id).map_or(0, |p| p.len())
    }
    pub fn is_para(&self, block: usize) -> bool {
        matches!(self.blocks.get(block), Some(Block::Para(_)))
    }
    pub fn normalize(&mut self) {
        if self.blocks.is_empty() {
            self.blocks.push(Block::Para(Para::default()));
        }
        let mut i = 0;
        while i < self.blocks.len() {
            match &mut self.blocks[i] {
                Block::Para(p) => {
                    p.normalize();
                    p.level = p.level.min(8);
                }
                Block::Table(t) => {
                    if t.rows.is_empty() {
                        t.rows.push(vec![Para::default()]);
                    }
                    let cols = t.cols();
                    for r in &mut t.rows {
                        r.resize(cols, Para::default());
                        for c in r.iter_mut() {
                            c.normalize();
                        }
                    }
                    t.widths.resize(cols, 1.0);
                    for w in &mut t.widths {
                        if !(*w > 0.01) {
                            *w = 1.0;
                        }
                    }
                }
                _ => {}
            }
            if !self.is_para(i) && !self.is_para(i + 1) {
                self.blocks.insert(i + 1, Block::Para(Para::default()));
            }
            i += 1;
        }
    }
    pub fn start(&self) -> Pos {
        let b = self.blocks.iter().position(|b| matches!(b, Block::Para(_))).unwrap_or(0);
        Pos::new(b, 0)
    }
    pub fn end(&self) -> Pos {
        let b = self.blocks.iter().rposition(|b| matches!(b, Block::Para(_))).unwrap_or(0);
        Pos::new(b, self.len_of(Pid::top(b)))
    }
    pub fn clamp(&self, p: Pos) -> Pos {
        if self.para(p.p).is_some() {
            return Pos { p: p.p, off: p.off.min(self.len_of(p.p)) };
        }
        let b = p.p.block.min(self.blocks.len().saturating_sub(1));
        if let Some(Block::Table(_)) = self.blocks.get(b) {
            return Pos { p: Pid { block: b, cell: Some((0, 0)) }, off: 0 };
        }
        let b = (b..self.blocks.len()).find(|&i| self.is_para(i)).or_else(|| (0..b).rev().find(|&i| self.is_para(i))).unwrap_or(0);
        Pos::new(b, 0)
    }

    pub fn paras_in(&self, a: Pos, b: Pos) -> Vec<Pid> {
        let (a, b) = if a <= b { (a, b) } else { (b, a) };
        if a.p == b.p {
            return vec![a.p];
        }
        if let (Some((r0, c0)), Some((r1, c1))) = (a.p.cell, b.p.cell)
            && a.p.block == b.p.block
        {
            let mut v = vec![];
            for r in r0.min(r1)..=r0.max(r1) {
                for c in c0.min(c1)..=c0.max(c1) {
                    v.push(Pid { block: a.p.block, cell: Some((r, c)) });
                }
            }
            return v;
        }
        let mut v = vec![];
        for i in a.p.block..=b.p.block.min(self.blocks.len().saturating_sub(1)) {
            match &self.blocks[i] {
                Block::Para(_) => v.push(Pid::top(i)),
                Block::Table(t) => {
                    for (r, row) in t.rows.iter().enumerate() {
                        for c in 0..row.len() {
                            v.push(Pid { block: i, cell: Some((r, c)) });
                        }
                    }
                }
                _ => {}
            }
        }
        v
    }
    pub fn spans(&self, a: Pos, b: Pos) -> Vec<(Pid, usize, usize)> {
        let (a, b) = if a <= b { (a, b) } else { (b, a) };
        let cells = a.p != b.p && a.p.cell.is_some();
        self.paras_in(a, b)
            .into_iter()
            .map(|id| {
                let n = self.len_of(id);
                if cells { (id, 0, n) } else { (id, if id == a.p { a.off.min(n) } else { 0 }, if id == b.p { b.off.min(n) } else { n }) }
            })
            .collect()
    }
    pub fn format(&mut self, a: Pos, b: Pos, f: &dyn Fn(&mut Style)) {
        for (id, s, e) in self.spans(a, b) {
            if let Some(p) = self.para_mut(id) {
                p.format(s, e, f);
            }
        }
    }
    pub fn all(&self, a: Pos, b: Pos, pred: &dyn Fn(&Style) -> bool) -> bool {
        let mut any = false;
        for (id, s, e) in self.spans(a, b) {
            if let Some(r) = self.para(id).and_then(|p| p.all(s, e, pred)) {
                any = true;
                if !r {
                    return false;
                }
            }
        }
        any || self.para(a.p).is_some_and(|p| pred(&p.style_at(a.off)))
    }
    pub fn set_paras(&mut self, a: Pos, b: Pos, f: &dyn Fn(&mut Para)) {
        for id in self.paras_in(a, b) {
            if let Some(p) = self.para_mut(id) {
                f(p);
            }
        }
    }

    pub fn delete(&mut self, a: Pos, b: Pos) -> Pos {
        let (a, b) = if a <= b { (a, b) } else { (b, a) };
        if a.p == b.p {
            if let Some(p) = self.para_mut(a.p) {
                p.delete(a.off, b.off);
            }
            return a;
        }
        if a.p.cell.is_some() || b.p.cell.is_some() {
            if a.p.cell.is_some() && b.p.cell.is_some() && a.p.block == b.p.block {
                for (id, _, _) in self.spans(a, b) {
                    if let Some(p) = self.para_mut(id) {
                        p.runs.clear();
                    }
                }
                return Pos { p: a.p, off: 0 };
            }
            return a;
        }
        let tail = self.para(b.p).map(|p| p.slice(b.off, p.len())).unwrap_or_default();
        if let Some(p) = self.para_mut(a.p) {
            let n = p.len();
            p.delete(a.off, n);
            p.runs.extend(tail);
            p.normalize();
        }
        self.blocks.drain(a.p.block + 1..=b.p.block.min(self.blocks.len() - 1));
        self.normalize();
        a
    }
    pub fn split(&mut self, pos: Pos) -> Pos {
        if pos.p.cell.is_some() {
            let st = self.para(pos.p).map(|p| p.style_at(pos.off)).unwrap_or_default();
            if let Some(p) = self.para_mut(pos.p) {
                p.insert(pos.off, "\n", st);
            }
            return Pos { p: pos.p, off: pos.off + 1 };
        }
        let Some(p) = self.para_mut(pos.p) else { return pos };
        let tail = p.slice(pos.off, p.len());
        let n = p.len();
        let at_end = pos.off >= n;
        p.delete(pos.off, n);
        let mut np = p.props();
        np.runs = tail;
        np.page_break = false;
        np.checked = false;
        if at_end && (np.kind.level() > 0 || np.kind == Kind::Subtitle) {
            np = Para { kind: Kind::Body, ..Default::default() };
        }
        self.blocks.insert(pos.p.block + 1, Block::Para(np));
        Pos::new(pos.p.block + 1, 0)
    }
    pub fn insert_text(&mut self, pos: Pos, text: &str, style: &Style) -> Pos {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        if pos.p.cell.is_some() {
            if let Some(p) = self.para_mut(pos.p) {
                p.insert(pos.off, &text, style.clone());
            }
            return Pos { p: pos.p, off: pos.off + text.chars().count() };
        }
        let mut pos = pos;
        for (i, line) in text.split('\n').enumerate() {
            if i > 0 {
                pos = self.split(pos);
            }
            if let Some(p) = self.para_mut(pos.p) {
                p.insert(pos.off, line, style.clone());
                pos.off += line.chars().count();
            }
        }
        pos
    }
    pub fn join_back(&mut self, id: Pid) -> Join {
        if id.cell.is_some() {
            return Join::Nothing;
        }
        let Some(p) = self.para_mut(id) else { return Join::Nothing };
        if p.list.is_some() {
            if p.level > 0 {
                p.level -= 1;
            } else {
                p.list = None;
            }
            return Join::Moved(Pos { p: id, off: 0 });
        }
        if p.page_break {
            p.page_break = false;
            return Join::Moved(Pos { p: id, off: 0 });
        }
        if p.indent > 0.0 || p.first != 0.0 {
            p.indent = 0.0;
            p.first = 0.0;
            return Join::Moved(Pos { p: id, off: 0 });
        }
        if id.block == 0 {
            return Join::Nothing;
        }
        if !self.is_para(id.block - 1) {
            return Join::Atom(id.block - 1);
        }
        self.merge_into_prev(id.block)
    }
    pub fn join_forward(&mut self, id: Pid) -> Join {
        if id.cell.is_some() || id.block + 1 >= self.blocks.len() {
            return Join::Nothing;
        }
        if !self.is_para(id.block + 1) {
            return Join::Atom(id.block + 1);
        }
        self.merge_into_prev(id.block + 1)
    }
    fn merge_into_prev(&mut self, block: usize) -> Join {
        let Block::Para(cur) = self.blocks.remove(block) else { return Join::Nothing };
        let Some(Block::Para(prev)) = self.blocks.get_mut(block - 1) else { return Join::Nothing };
        let off = prev.len();
        if prev.is_empty() {
            let pb = prev.page_break;
            *prev = Para { page_break: pb, ..cur };
        } else {
            prev.runs.extend(cur.runs);
            prev.normalize();
        }
        self.normalize();
        Join::Moved(Pos::new(block - 1, off))
    }
    pub fn remove_block(&mut self, block: usize) -> Pos {
        if block < self.blocks.len() {
            self.blocks.remove(block);
        }
        self.normalize();
        self.clamp(Pos::new(block.min(self.blocks.len() - 1), 0))
    }
    pub fn insert_block(&mut self, pos: Pos, b: Block) -> Pos {
        let pos = Pos { p: Pid::top(pos.p.block), off: if pos.p.cell.is_some() { self.len_of(Pid::top(pos.p.block)) } else { pos.off } };
        if pos.p.cell.is_some() || !self.is_para(pos.p.block) {
            self.blocks.insert(pos.p.block + 1, b);
            self.normalize();
            return Pos::new(pos.p.block + 2, 0);
        }
        let empty = self.para(pos.p).is_some_and(|p| p.is_empty());
        if empty {
            self.blocks.insert(pos.p.block, b);
            self.normalize();
            return self.clamp(Pos::new(pos.p.block + 1, 0));
        }
        let after = if pos.off == 0 {
            self.blocks.insert(pos.p.block, b);
            pos.p.block + 1
        } else {
            let n = self.split(pos);
            self.blocks.insert(n.p.block, b);
            n.p.block + 1
        };
        self.normalize();
        self.clamp(Pos::new(after, 0))
    }

    pub fn copy(&self, a: Pos, b: Pos) -> Vec<Block> {
        let (a, b) = if a <= b { (a, b) } else { (b, a) };
        if a.p == b.p {
            return self
                .para(a.p)
                .map(|p| {
                    let mut q = p.props();
                    q.runs = p.slice(a.off, b.off);
                    q.page_break = false;
                    vec![Block::Para(q)]
                })
                .unwrap_or_default();
        }
        if a.p.cell.is_some() {
            return self.spans(a, b).into_iter().filter_map(|(id, _, _)| self.para(id).cloned().map(Block::Para)).collect();
        }
        let mut out = vec![];
        for i in a.p.block..=b.p.block.min(self.blocks.len() - 1) {
            match &self.blocks[i] {
                Block::Para(p) => {
                    let (s, e) = (if i == a.p.block { a.off } else { 0 }, if i == b.p.block { b.off } else { p.len() });
                    let mut q = p.props();
                    q.runs = p.slice(s, e);
                    out.push(Block::Para(q));
                }
                o => out.push(o.clone()),
            }
        }
        out
    }
    pub fn insert_blocks(&mut self, pos: Pos, mut frag: Vec<Block>) -> Pos {
        if frag.is_empty() {
            return pos;
        }
        if pos.p.cell.is_some() {
            let t = plain_of(&frag);
            return self.insert_text(pos, &t, &self.para(pos.p).map(|p| p.style_at(pos.off)).unwrap_or_default());
        }
        if frag.len() == 1
            && let Block::Para(p) = &frag[0]
        {
            let n = p.len();
            let runs = p.runs.clone();
            if let Some(t) = self.para_mut(pos.p) {
                if t.is_empty() {
                    let pb = t.page_break;
                    *t = Para { page_break: pb, ..p.clone() };
                } else {
                    t.insert_runs(pos.off, runs);
                }
            }
            return Pos { p: pos.p, off: pos.off + n };
        }
        let right = self.split(pos);
        let left = pos.p.block;
        let first = if let Block::Para(_) = frag[0] { Some(frag.remove(0)) } else { None };
        let last = if let Some(Block::Para(_)) = frag.last() { frag.pop() } else { None };
        if let (Some(Block::Para(f)), Some(Block::Para(lp))) = (&first, self.blocks.get_mut(left)) {
            if lp.is_empty() {
                let pb = lp.page_break;
                *lp = Para { page_break: pb, ..f.clone() };
            } else {
                lp.runs.extend(f.runs.clone());
                lp.normalize();
            }
        }
        let mid = frag.len();
        for (k, b) in frag.into_iter().enumerate() {
            self.blocks.insert(right.p.block + k, b);
        }
        let rb = right.p.block + mid;
        let mut off = 0;
        if let Some(Block::Para(l)) = last {
            off = l.len();
            if let Some(Block::Para(rp)) = self.blocks.get_mut(rb) {
                let tail = std::mem::take(&mut rp.runs);
                let keep = rp.is_empty() && tail.is_empty();
                *rp = Para { runs: l.runs.clone(), ..if keep { l.clone() } else { rp.props() } };
                rp.runs.extend(tail);
                rp.normalize();
            }
        }
        self.normalize();
        self.clamp(Pos::new(rb, off))
    }
    pub fn plain(&self, a: Pos, b: Pos) -> String {
        plain_of(&self.copy(a, b))
    }
    pub fn all_text(&self) -> String {
        plain_of(&self.blocks)
    }
    pub fn find_all(&self, needle: &str, case: bool) -> Vec<(Pid, usize, usize)> {
        if needle.is_empty() {
            return vec![];
        }
        let low = |s: &str| if case { s.to_string() } else { s.to_lowercase() };
        let n: Vec<char> = low(needle).chars().collect();
        let mut out = vec![];
        let mut scan = |id: Pid, p: &Para| {
            let t: Vec<char> = low(&p.text()).chars().collect();
            if t.len() != p.len() {
                return;
            }
            let mut i = 0;
            while i + n.len() <= t.len() {
                if t[i..i + n.len()] == n[..] {
                    out.push((id, i, i + n.len()));
                    i += n.len();
                } else {
                    i += 1;
                }
            }
        };
        for (b, bl) in self.blocks.iter().enumerate() {
            match bl {
                Block::Para(p) => scan(Pid::top(b), p),
                Block::Table(t) => {
                    for (r, row) in t.rows.iter().enumerate() {
                        for (c, p) in row.iter().enumerate() {
                            scan(Pid { block: b, cell: Some((r, c)) }, p);
                        }
                    }
                }
                _ => {}
            }
        }
        out
    }
    pub fn headings(&self) -> Vec<(u8, String, usize)> {
        self.blocks
            .iter()
            .enumerate()
            .filter_map(|(i, b)| match b {
                Block::Para(p) if p.kind.level() > 0 && !p.is_empty() => {
                    Some((if p.kind == Kind::Title { 1 } else { p.kind.level() }, p.text(), i))
                }
                _ => None,
            })
            .collect()
    }
    pub fn word_count(&self) -> (usize, usize) {
        let t = self.all_text();
        (t.split_whitespace().count(), t.chars().filter(|c| *c != '\n').count())
    }
}

pub fn plain_of(blocks: &[Block]) -> String {
    let mut out: Vec<String> = vec![];
    for b in blocks {
        match b {
            Block::Para(p) => out.push(p.text()),
            Block::Table(t) => {
                for r in &t.rows {
                    out.push(r.iter().map(|c| c.text().replace('\n', " ")).collect::<Vec<_>>().join("\t"));
                }
            }
            Block::Rule => out.push(String::new()),
            Block::Image(i) => out.push(if i.alt.is_empty() { String::new() } else { format!("[{}]", i.alt) }),
        }
    }
    out.join("\n")
}

pub mod b64 {
    use serde::{Deserialize, Deserializer, Serializer};
    use std::sync::Arc;
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    pub fn encode(d: &[u8]) -> String {
        let mut o = String::with_capacity(d.len().div_ceil(3) * 4);
        for c in d.chunks(3) {
            let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
            for k in 0..4 {
                if k <= c.len() {
                    o.push(T[(n >> (18 - 6 * k) & 63) as usize] as char);
                } else {
                    o.push('=');
                }
            }
        }
        o
    }
    pub fn decode(s: &str) -> Vec<u8> {
        let mut o = Vec::with_capacity(s.len() * 3 / 4);
        let (mut acc, mut bits) = (0u32, 0);
        for b in s.bytes() {
            let v = match b {
                b'A'..=b'Z' => b - b'A',
                b'a'..=b'z' => b - b'a' + 26,
                b'0'..=b'9' => b - b'0' + 52,
                b'+' | b'-' => 62,
                b'/' | b'_' => 63,
                _ => continue,
            } as u32;
            acc = acc << 6 | v;
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                o.push((acc >> bits) as u8);
                acc &= (1 << bits) - 1;
            }
        }
        o
    }
    pub fn serialize<S: Serializer>(d: &Arc<Vec<u8>>, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&encode(d))
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Arc<Vec<u8>>, D::Error> {
        Ok(Arc::new(decode(&String::deserialize(d)?)))
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/scribe/tabs/scribe/rich/doc/tests.rs"]
mod tests;
